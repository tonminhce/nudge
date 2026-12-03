# Upstream thread contract — Twenty 2.61.0 AI chat threads
Evidence-only digest for the Rust port. All paths relative to `twenty-2610/packages/twenty-server/src/engine/` unless noted. Every claim carries a `file.ts:LINE` citation. Captured 2026-12-03.

Scope files:
- `metadata-modules/ai/ai-chat/resolvers/agent-chat.resolver.ts` (lines 55–126, 240–300 read)
- `metadata-modules/ai/ai-chat/services/agent-chat-thread.service.ts`
- `metadata-modules/ai/ai-chat/services/agent-chat-direct-message-identity.service.ts`
- `metadata-modules/ai/ai-chat/services/agent-chat-thread-lifecycle.service.ts`
- `metadata-modules/ai/ai-chat/services/agent-chat-sharing.service.ts`
- `metadata-modules/ai/ai-history/standard-objects/agent-chat-thread.workspace-entity.ts`
- `metadata-modules/ai/ai-chat/dtos/agent-chat-thread.dto.ts`, `.../agent-chat-thread-participant.dto.ts`
- directly imported helpers: `ai.exception.ts`, `ai-chat/utils/throw-*.util.ts`, `normalize-agent-chat-direct-message-pair-or-throw.util.ts`, `lock-agent-chat-channel-for-thread-write-or-throw.util.ts`, `get-cancel-channel.util.ts`, `ai-chat/services/agent-chat-queue.service.ts`, `agent-chat-channel-access.service.ts`, `ai-history/enums/agent-turn-status.enum.ts`, `ai-history/utils/build-release-stream-claim-query.util.ts`, `ai-history/utils/build-end-waiting-agent-turn-query.util.ts`, `src/utils/custom-exception.ts`, `metadata-modules/agent-chat-channel/utils/find-flat-agent-chat-channel-or-throw.util.ts`

## 0. Exception carrier shape (affects "subCode" requests)
`AiException extends CustomException<AiExceptionCode>`; constructor `(message, code, {userFriendlyMessage?})` — no separate subCode field; it carries `code`, `userFriendlyMessage` (lingui MessageDescriptor), optional `statusCode` (`ai.exception.ts:153-164`, `src/utils/custom-exception.ts:19-40`). Omitting `userFriendlyMessage` selects the per-code default (`ai.exception.ts:56-151`). Relevant verbatim defaults:
- `THREAD_NOT_FOUND` → `Chat thread not found.` (`ai.exception.ts:70-71`)
- `CHAT_CHANNEL_NOT_FOUND` → `Channel not found.` (`ai.exception.ts:90-91`)
- `CHAT_CHANNEL_BUSY` → `This channel is being changed. Try again in a moment.` (`ai.exception.ts:98-99`)
- `CHAT_UPGRADE_IN_PROGRESS` → `Chats are not available yet. Try again in a few minutes.` (`ai.exception.ts:94-95`)
- `INVALID_AGENT_INPUT` → `Invalid agent input.` (`ai.exception.ts:68-69`)
- `MESSAGE_NOT_FOUND` → `Chat message not found.` (`ai.exception.ts:110-111`)
Resolver gate: `requiredPermissionFlags: [PermissionFlagType.AI]`, oauthClient/application only with a user (`agent-chat.resolver.ts:59-63`), with `AiGraphqlApiExceptionInterceptor` (`agent-chat.resolver.ts:65`).

## 1. createThread (mutation `createChatThread`)
Entry: `createChatThread(workspaceMemberId, workspace, channelId?: string|null)` returns `AgentChatThreadDTO` and delegates with `channelId: channelId ?? undefined` (`agent-chat.resolver.ts:114-126`). `AgentChatThreadService.createThread` returns `.thread` of `createThreadWithParticipation` (`agent-chat-thread.service.ts:61-65`).

ChannelId validation (before insert), only when defined: `channelAccessService.assertChannelAccess` (`agent-chat-thread.service.ts:77-83`) → `findChannelOpenToRolesOrThrow`: unknown id → `AiException('Channel not found', CHAT_CHANNEL_NOT_FOUND)` (`agent-chat-channel-metadata.service.ts:62-79` via `find-flat-agent-chat-channel-or-throw.util.ts:23-28`); channel not open to caller roles → `AiException('Chat channel not found', CHAT_CHANNEL_NOT_FOUND)` (`agent-chat-channel-access.service.ts:90-112`; the role-refusal path calls `throwAgentChatChannelNotFound()` at `agent-chat-channel-access.service.ts:107-108`, defined `ai-chat/utils/throw-agent-chat-channel-not-found.util.ts:6-11`). Same code, two different verbatim messages.

Inside `AgentChatSharingService.createThread` (`agent-chat-sharing.service.ts:426-540`), in order:
1. `getAuthContextOrThrow` — AuthException mapped to `AiException('Thread not found', THREAD_NOT_FOUND)`, missing AI flag likewise (`:441`, `:768-798`, `throw-agent-chat-thread-not-found.util.ts:6-8`).
2. Thread + participant object metadata; missing participant field → `AiException('Chats are not available until this workspace finishes upgrading', CHAT_UPGRADE_IN_PROGRESS)` (`:442-445`, `:108-127`, `:133-149`, `:938-950`).
3. `validateThreadCreationIsPermitted` with `updatedColumns: isDefined(title) ? ['title'] : []` (`:447-450`, `:542-560`).
4. In one transaction under system auth context, `{lite: true}` (`:452`, `:537-538`): advisory shared-lock on the channel deletion lock, failure → `AiException('Chat channel is busy', CHAT_CHANNEL_BUSY)`; channel vanished → `AiException('Channel not found', CHAT_CHANNEL_NOT_FOUND)` (`:454-461`, `lock-agent-chat-channel-for-thread-write-or-throw.util.ts:22-37`, `throw-agent-chat-channel-busy.util.ts:6-11`); then grant locks (`:462-466`).
5. INSERT columns written — exactly these (`:472-479`): `id` = caller-supplied `args.id` else `randomUUID()`; `title` = `args.title ?? null`; `workspaceMemberId` = caller's (from auth context); `channelId` only included when defined (else DB default `null`, entity `channelId: string|null` per `ai/ai-history/standard-objects/agent-chat-thread.workspace-entity.ts:25`). All other entity columns (`conversationType`, `isAssistantParticipant`, counters, `activeStreamId`, …) are untouched — defaults per entity declaration (`agent-chat-thread.workspace-entity.ts:21-46`) plus BaseWorkspaceEntity `id/createdAt/updatedAt/deletedAt/archivedAt` (`:12`, `:21`).
6. Privacy + sharing: record marked private (`:480-486`), shares wiped then one OWNER share inserted at `RecordShareAccessLevel.FULL` (`:487-507`); channel rule grants replaced only if `channelId` (`:508-514`).
7. `setUpCreatedThreadsInboxState` (`:515-523`, impl `:643-718`): stamps `lastActivityAt = now-ISO` only where it `IsNull()` (`:672-675`); inserts creator participant row `lastReadAt: setUpAt`, `archivedAt: isArchived ? setUpAt : null`, `isSubscribed` with defaults `isArchived = false`, `isSubscribed = true` (`:649-650`, `:682-692`); participant rows made private and owner-shared (`:697-715`).
8. Reload via `findOne({where:{id: threadId}})`; missing → `throwAgentChatThreadNotFound()` (`:525-528`); `validateThread` hook runs last, before commit (`:530-533`).

Post-insert, back in the thread service: assistant participation reconciled (default `shouldApplyAssistantParticipation = true`; the returned object's `isAssistantParticipant` is overwritten in memory at `agent-chat-thread.service.ts:474-477`), then `emitParticipantCreated` **first, so the thread never shows unread to its owner** (`:119-124`), then `emitThreadCreated` record event (`:126-129`). Returned value: `AgentChatThreadWorkspaceEntity` (`:63`).

## 2. openDirectMessage / directMessageIdentityService.open
Mutation returns `UUIDScalarType` (thread id string, not the thread object) (`agent-chat.resolver.ts:100-112`).

`open` (`agent-chat-direct-message-identity.service.ts:38-80`):
1. `normalizeAgentChatDirectMessagePairOrThrow`: both ids must be valid UUIDs else `AiException('Direct messages require two valid workspace member IDs', INVALID_AGENT_INPUT)`; ids lowercased and **sorted**, equal → `AiException('Direct messages require two different workspace members', INVALID_AGENT_INPUT)` (`:47`, impl `normalize-agent-chat-direct-message-pair-or-throw.util.ts:15-40`).
2. Reads `flatWorkspaceMemberMaps` + `featureFlagsMap`; `!IS_AI_CHAT_INBOX_ENABLED` → `throwAgentChatThreadNotFound()` (`:51-59`).
3. Member availability: each member must exist, be undeleted, and have a userWorkspaceId, else `throwAgentChatThreadNotFound()` (`:61`, `:188-213`).
4. `getOrCreate` (`:63-67`, impl `:82-166`): re-normalizes (`:90`); second flag gate `IS_AGENT_CHAT_DIRECT_MESSAGE_IDENTITY_ENABLED` else `AiException('Direct messages are unavailable until this workspace finishes upgrading', CHAT_UPGRADE_IN_PROGRESS)` (`:92-94`, `:168-186`).
   - **Lookup predicate = the normalized pair columns only** — `where: pair` (`directMessageFirstWorkspaceMemberId`, `directMessageSecondWorkspaceMemberId`); `conversationType` is *not* in the lookup filter (`:96-99`).
   - Create (race-safe): transaction, insert `{conversationType: DIRECT_MESSAGE ('DIRECT_MESSAGE', twenty-shared/src/ai/types/AgentChatThreadConversationType.ts:1-3), ...pair, isAssistantParticipant: false}` with `onConflictDoNothing` (`:112-128`), then `makeConversationRecordsPrivateToPair` for object `agentChatThread` (`:137-148`).
   - Conflict (no identifier returned) → re-lookup by pair; still missing → `throwAgentChatThreadNotFound()` (`:156-165`).
5. Reload the thread `findOneOrFail` and, if `deletedAt` is set, `restoreDirectMessageThread` (restore where id+conversationType=DIRECT_MESSAGE + RESTORED record event) (`:68-77`; `agent-chat-thread.service.ts:258-275`).
6. Returns the thread id string (`:79`).

## 3. getWritableThread / getReadableThread
- `getWritableThread` → `sharingService.getThreadWithAccess({operationType: 'update'})` (`agent-chat-thread.service.ts:414-419`); `findWritableThread` converts `AiExceptionCode.THREAD_NOT_FOUND` into `null`, rethrows others (`:400-412`).
- `getReadableThread` → same with `operationType: 'read'` (`agent-chat-sharing.service.ts:167-169`).
- Predicate chain in `getThreadWithAccess` (`:171-187`): (a) auth context resolves and caller holds the AI permission flag (`:768-798`); (b) row exists by `id` — no `deletedAt` filter (`:220-232`); (c) record-permission check `filterGrantedRecordIds` for the operation inside the caller workspace context; `grantedThreadIds.size !== 1` fails (`:801-831`).
- Every failure throws the *same* hidden-permission error: `AiException('Thread not found', THREAD_NOT_FOUND)`, userFriendly `Chat thread not found.` (`throw-agent-chat-thread-not-found.util.ts:6-8`, `ai.exception.ts:70-71`). Soft-deleted threads are readable if grants still resolve.

## 4. stopStreamIfAny + cancelStream + closePendingQuestion
`stopAgentChatStream` mutation: `getWritableThread` → `stopStreamIfAny` → returns `true` (`agent-chat.resolver.ts:244-260`).

`stopStreamIfAny` (`agent-chat-thread-lifecycle.service.ts:90-119`), exact order:
1. No-op unless `isNonEmptyString(thread.activeStreamId)` (`:97-99`).
2. `cancelStream` publishes Redis `PUBLISH ai-stream:cancel:<threadId>:<streamId>` payload `'cancel'` (`:101-104`, `:34-44`; channel format `get-cancel-channel.util.ts:1-2`).
3. `turnRecorderService.releaseStreamClaim` with `endRunningTurn: {status: AgentTurnStatus.CANCELLED}` — literal `'cancelled'` (`:106-111`; enum `ai-history/enums/agent-turn-status.enum.ts:3-9`: running / waiting_for_input / completed / cancelled / failed). SQL is a CAS: clears `agentChatThread.activeStreamId = NULL, updatedAt = now()` **only WHERE activeStreamId = streamId**, then ends the thread's `status = 'running'` agentTurn to `'cancelled'` with `error` jsonb (`build-release-stream-claim-query.util.ts:12-20`; call `agent-turn-recorder.service.ts:228-258`).
4. Only if the CAS released something (`isReleased`), publish `emitThreadUpdated({workspaceId, threadBefore})` record event (`:113-118`). Nothing else is published; pending questions are untouched here.

`closePendingQuestion` (`:124-168`; param `turnStatus: AgentTurnStatus.COMPLETED | AgentTurnStatus.CANCELLED` — literals `'completed'`/`'cancelled'`, `:135`):
1. Claim = guarded UPDATE: `WHERE id=threadId AND pendingQuestionMessageId=messageId AND activeStreamId = ($ ?? IS NULL)`, `SET pendingQuestionMessageId = null` (`:137-145`). Zero affected rows → silent return (`:147-149`).
2. `closeOpenToolParts` for the message (pausing-tool parts in `pending`/`running` get closed) (`:151-155`; `close-open-tool-parts.util.ts:21-39`).
3. `endWaitingTurn` sets the turn linked to the message to `turnStatus`, `endedAt/updatedAt = now()`, only `WHERE turn.status = 'waiting_for_input'` (`:157-161`; `agent-turn-recorder.service.ts:210-225`; `build-end-waiting-agent-turn-query.util.ts:10-12`).
4. Last: `emitPendingQuestionCleared({workspaceId, threadId, messageId})` — deliberately ordered so listeners see closed calls and the ended turn (`:163-167`, comment `:121-123`).

`stopDeletedThreads` runs `stopStreamIfAny` awaited per thread, then fire-and-forget sandbox release (`:65-88`, `:46-62`).

## 5. deleteQueuedChatMessage (resolver `agent-chat.resolver.ts:262-300`)
1. `agentChatQueueService.findQueuedMessage` — status check baked into the lookup: `where {id, status: AgentMessageStatus.QUEUED}` (`:269-272`; `agent-chat-queue.service.ts:49-59`; `QUEUED = 'queued'` `ai-history/enums/agent-message-status.enum.ts:2`). Not found → `AiException('Queued message not found', AiExceptionCode.MESSAGE_NOT_FOUND)` (`agent-chat.resolver.ts:274-279`; userFriendly `Chat message not found.` `ai.exception.ts:110-111`).
2. `threadService.getWritableThread(message.threadId…)` (`:281-285`) — failure is again `THREAD_NOT_FOUND` (§3).
3. `deleteQueuedMessage` re-checks QUEUED and deletes `WHERE id AND threadId AND status='queued'` inside a conversation-writer transaction; returns `deletedMessageCount > 0` (`:286-289`; `agent-chat-queue.service.ts:61-93`). **A message that left the queue mid-flight does NOT throw — it returns `false`**; the throw only happens when the initial `findQueuedMessage` misses.
4. If deleted: publish `event: {type: 'queue-updated'}` to the thread via `eventPublisherService` (`:291-297`). Return value: the boolean (`:299`).

## 6. AgentChatThreadDTO (declared decorator surface)
`@ObjectType('AgentChatThread')` (`ai-chat/dtos/agent-chat-thread.dto.ts:3`). Nullability below is the GraphQL effect of the decorators (bare `@Field()` = default scalar `String`, non-null):
| field | graphql type | nullable | cite |
|---|---|---|---|
| id | ID | no | :5-6 |
| title | String | **yes** | :8-9 |
| isAssistantParticipant | Boolean | no | :11-12 |
| totalCacheReadTokens | Int | no | :14-15 |
| totalInputTokens | Int | no | :17-18 |
| totalOutputTokens | Int | no | :20-21 |
| contextWindowTokens | Int | **yes** (`number \| null`) | :23-24 |
| conversationSize | Int | no | :26-27 |
| totalInputCredits | Float | no | :30-31 |
| totalOutputCredits | Float | no | :33-34 |
| createdAt | `@Field()` default scalar (TS Date) | no | :36-37 |
| updatedAt | `@Field()` default scalar (TS Date) | no | :39-40 |
| deletedAt | Date | **yes** | :42-43 |
Credits are converted to display units by the resolver, not here (`:29`). Stored entity types differ: `totalInputCredits`/`totalOutputCredits`/`totalCacheReadTokens`/`totalCacheCreationTokens` are strings on the entity (`agent-chat-thread.workspace-entity.ts:37-44`) while the DTO exposes Int/Float numbers; `totalCacheCreationTokens` is entity-only (absent from the DTO).

Sibling `@ObjectType('AgentChatThreadParticipant')` (`ai-chat/dtos/agent-chat-thread-participant.dto.ts:5-34`): `id: UUID!`(:7-8), `threadId: UUID!`(:10-11), `lastReadAt: Date?`(:13-14), `archivedAt: Date?`(:16-17), `snoozedUntil: Date?`(:19-20), `isSubscribed: Boolean!`(:22-23), `lastMentionedAt: Date?`(:25-26), `mentionsResolvedAt: Date?`(:28-29), `updatedAt: Date!`(:32-33).

## 7. Port surprises (top 3)
1. Every permission failure on thread access is deliberately laundered into `AiException('Thread not found', THREAD_NOT_FOUND)` — auth-context failure, missing AI flag, missing row, and missing record grant all throw the identical error (`agent-chat-sharing.service.ts:775`, `:797`, `:231`, `:810`). A Rust port must not invent FORBIDDEN errors here.
2. Direct-message identity is the sorted-lowercased UUID pair columns alone — the existing-thread lookup does not filter `conversationType` (`agent-chat-direct-message-identity.service.ts:96-99`), while creation stamps `DIRECT_MESSAGE` + `isAssistantParticipant: false` with `onConflictDoNothing` (`:120-128`), and **two independent feature flags** gate the flow (`:57-59`, `:176-185`).
3. `stopStreamIfAny` is a compare-and-swap on `activeStreamId` whose record event fires only if the CAS won (`agent-chat-thread-lifecycle.service.ts:106-118`), and `deleteQueuedChatMessage` returns `false` (no error) when the message raced out of the `queued` status after the initial check (`agent-chat.resolver.ts:291-299`, `agent-chat-queue.service.ts:73-93`).
