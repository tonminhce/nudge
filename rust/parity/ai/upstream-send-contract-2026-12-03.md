# Upstream send-contract — Twenty 2.61.0 `sendChatMessage` / `retryChatMessage`

Snapshot date: 2026-12-03. Reference root (all citations relative to it):
`/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-server/src/engine/metadata-modules/ai/`
Repo-wide shared constants cited from `/Users/tonminh-mac/Documents/GitHub/twenty-2610/packages/twenty-shared/src/`.

Files read on the request: `ai-chat/resolvers/agent-chat.resolver.ts` (95-265),
`ai-chat/services/agent-chat-member-message-sender.service.ts`,
`...-member-message-writer.service.ts`, `...-member-message-parts.service.ts`,
`...-member-message-replay.service.ts`, `ai-chat/services/agent-chat-turn-preflight.service.ts`,
`ai-chat/services/agent-chat-queue.service.ts`, `ai-history/enums/*`, `ai-chat/dtos/send-chat-message-result.dto.ts`,
plus everything those call by name inside `ai/` (`agent-chat-thread.service.ts`, `agent-chat.service.ts`,
`agent-chat-sharing.service.ts`, `agent-chat-streaming.service.ts`, `agent-chat-stream-claim.service.ts`,
`agent-chat-inbox-delivery.service.ts`, `agent-chat-thread-participant.service.ts`, `agent-chat-reply-policy.service.ts`,
`ai-history/services/agent-conversation-writer.service.ts`, `ai-history/utils/map-ui-message-parts-to-db-parts.util.ts`,
`ai-chat/utils/*`, `ai.exception.ts`).

---

## 1. GraphQL surface (resolver)

`@Mutation(() => SendChatMessageResultDTO) sendChatMessage` — `agent-chat.resolver.ts:128-203`.

Arg order and nullability, exactly as declared (`agent-chat.resolver.ts:129-163`):

| # | arg | type | nullable | resolver default |
|---|-----|------|----------|------------------|
| 1 | `threadId` | `UUIDScalarType` | no | — (`:130`) |
| 2 | `text` | `String` | no | — (`:131`) |
| 3 | `messageId` | `UUIDScalarType` | no | — (`:132`) |
| 4 | `browsingContext` | `GraphQLJSON` | yes | `?? null` (`:133-134`, `:182`) |
| 5 | `modelId` | `String` | yes | passed through raw (`:135-136`) |
| 6 | `fileAttachments` | `[FileAttachmentInput]` | yes | `?? undefined` (`:137-141`, `:171`) |
| 7 | `mentionedWorkspaceMemberIds` | `[UUIDScalarType]` | yes | `?? []` (`:142-146`, `:174`) |
| 8 | `channelId` | `UUIDScalarType` | yes | `?? undefined` (`:148-149`, `:167`); comment at `:147`: "First message only: null files the chat in no channel, omitted keeps its channel" |
| — | `userWorkspaceId` / `workspaceMemberId` / `workspace` | auth decorators | — | `:150-152` |
| 9 | `shouldAssistantReply` | `Boolean` | yes | `?? true` (`:153-154`, `:180`) |
| 10 | `isAssistantParticipant` | `Boolean` | yes | `?? true` (`:155-156`, `:179`) |
| 11 | `isAssistantMentioned` | `Boolean` | yes | `?? false` (`:157-158`, `:178`) |
| 12 | `recipientWorkspaceMemberIds` | `[UUIDScalarType]` | yes | `?? []` as `initialRecipientWorkspaceMemberIds` (`:159-163`, `:175`) |

Note the three-valued `channelId` distinction the resolver preserves: `null` and `undefined` are both
forwarded as-is into `target.channelId` (`:167`), and the sender tests them with `isDefined(target.channelId)`
(`agent-chat-member-message-sender.service.ts:93`, `:151`, `:167`). A Rust port must keep null ≠ absent.

Input DTO: `FileAttachmentInput { id: UUID!, filename: String! }` — `ai-chat/dtos/file-attachment.input.ts:5-12`.
`SendChatMessageResultDTO` references only `UUIDScalarType` (`ai-chat/dtos/send-chat-message-result.dto.ts:3`).

### ID validation

There is **no explicit UUID well-formedness or existence check in the resolver**. `threadId` and `messageId`
are validated only by the `UUIDScalarType` scalar (`agent-chat.resolver.ts:130`, `:132`). Semantics downstream:

- `messageId` is **client-chosen and acts as the idempotency key / primary key**. The resolver comment on the
  thread service says so: "The client picks a new chat's id, so its first message creates the thread"
  (`agent-chat-thread.service.ts:158`). A second send with the same `messageId` takes the replay branch
  (`agent-chat-member-message-sender.service.ts:109-114`, `:199-212`).
- `threadId` non-existence is resolved by *creating* the thread when missing
  (`createThreadIfMissing`, `agent-chat-member-message-sender.service.ts:96-107`;
  `agent-chat-thread.service.ts:160-189` — returns early if `threadRepository.existsBy(workspaceId, { id: threadId })`,
  and swallows a unique-violation race: `if (!isUniqueViolationError(error)) throw error; return;`
  at `agent-chat-thread.service.ts:182-188`). So a `threadId` that exists but is unreadable is *not* created
  again; a concurrent create race yields `undefined` participation and the sender falls back to
  `resolveAssistantParticipation` (`agent-chat-member-message-sender.service.ts:176-189`).
- Writability is checked separately and *after* the thread may have been created:
  `getWritableThread(threadAccess)` (`agent-chat-member-message-sender.service.ts:120-121`) →
  `sharingService.getThreadWithAccess({ operationType: 'update' })`
  (`agent-chat-thread.service.ts:414-419` → `agent-chat-sharing.service.ts:171-187`).

### Thread missing / not writable → same error, always

Every failure collapses to `throwAgentChatThreadNotFound()`
(`ai-chat/utils/throw-agent-chat-thread-not-found.util.ts:6-8`):
`AiException('Thread not found', AiExceptionCode.THREAD_NOT_FOUND)`,
userFriendlyMessage `Chat thread not found.` (`ai.exception.ts:70-71`).
Thrown from four distinct causes:

1. workspace-member resolution throws `AuthException` → mapped to Thread not found
   (`agent-chat-sharing.service.ts:768-783`).
2. caller lacks `PermissionFlagType.AI` → `throwAgentChatThreadNotFound()`
   (`agent-chat-sharing.service.ts:785-798`).
3. no `agentChatThread` row with that id → `thread ?? throwAgentChatThreadNotFound()`
   (`agent-chat-sharing.service.ts:220-232`).
4. permission engine does not grant `update` on the record (granted set size ≠ 1) →
   same throw (`agent-chat-sharing.service.ts:801-812`, invoked via
   `assertOperationAllowedForCallerOrThrow`, `:234-247`).

So: **not-writable and not-found are wire-indistinguishable** (code `THREAD_NOT_FOUND`, message
`Thread not found`). Also note the sender `return throwAgentChatThreadNotFound();` used as a *return
expression* typed `never` (`agent-chat-member-message-sender.service.ts:135`, `:148`).

### Return object, branch by branch

Resolver always returns exactly the five DTO keys, mapped from the service result
(`agent-chat.resolver.ts:194-202`):

```
messageId                                  = result.messageId
queued                                     = result.isQueued
streamId                                   = result.streamId
mentionedParticipantWorkspaceMemberIds     = result.delivery.deliveredMentionWorkspaceMemberIds
recipientParticipantWorkspaceMemberIds     = result.delivery.deliveredRecipientWorkspaceMemberIds
```

`turnId` is **not** exposed — it exists on the internal result type
(`agent-chat-member-message-sender.service.ts:378`, `:112`) and is used only for the Sentry tag
(`agent-chat.resolver.ts:185-192`).

| branch | source | messageId | queued | streamId | mentioned[]/recipient[] |
|--------|--------|-----------|--------|----------|--------------------------|
| assistant reply started (claim won) | `agent-chat-member-message-sender.service.ts:374-380` | persisted id | `false` | set | set (may be `[]`) |
| assistant reply suppressed (no reply) | `:269-279` | persisted id | `false` | **absent/undefined** | set |
| queued (backlog existed, or stream not claimed, or suspended run) | `:409-413` | persisted id | `true` | **absent/undefined** | set |
| replay of a stored message, turn RUNNING | `agent-chat-member-message-replay.service.ts:56-83` | `storedMessage.id` | `storedMessage.status === 'queued'` | `thread.activeStreamId` | set |
| replay, nothing to restart | `...replay.service.ts:85-93` | `storedMessage.id` | as stored | absent | set |
| replay, FAILED initial turn restarted | `...replay.service.ts:95-113` | `storedMessage.id` | as stored | `restartedTurn.streamId` | set |

`DTO.nullable` flags: `messageId: String!|null` (`send-chat-message-result.dto.ts:8-9`, comment: "null when a
retried turn was opened by the agent, without a user message"), `queued: Boolean!` non-null (`:11-12`),
`streamId`, `mentionedParticipantWorkspaceMemberIds`, `recipientParticipantWorkspaceMemberIds` all nullable
(`:14-23`). When the service omits `streamId`, GraphQL serializes it as `null`, and the two id arrays are
always present because `delivery` is initialised to two empty arrays
(`agent-chat-member-message-writer.service.ts:143-146`).

---

## 2. `sendChatMessage` — exact write order

Reads first (`agent-chat-member-message-sender.service.ts`):

1. **READ** feature flag `IS_AI_CHAT_INBOX_ENABLED` — `:80-83`.
2. **READ** file rows for attachments — `agent-chat-member-message-parts.service.ts:50-56`:
   `FileEntity` where `id IN (...)` AND `path LIKE 'agent-chat/%'` AND `status = 'UPLOADED'`.
   Literal sources: `FileFolder.AgentChat = 'agent-chat'`
   (`twenty-shared/src/types/FileFolder.ts:4`), `FILE_STATUS.UPLOADED = 'UPLOADED'`
   (`src/engine/core-modules/file/types/file-status.type.ts:5`).
   Prepared message = `{ id: message.id, text, parts }` (`...parts.service.ts:32-34`); with no attachments
   `parts = [{ type: 'text', text }]` (`:44-48`); otherwise one extra
   `{ type:'file', fileId, filename, mediaType: file.mimeType, url: '' }` per attachment (`:76-83`)
   — note `url` is the empty string, not a real URL.
3. **WRITE 1** `agentChatThread` insert, only when the row is missing —
   `agent-chat-member-message-sender.service.ts:96-107` → `agent-chat-thread.service.ts:160-189`
   (`createThreadWithParticipation`, `:67+`; initial participation is *not* applied here:
   `shouldApplyAssistantParticipation: false`, `:104`).
4. **READ** dedupe probe `findMemberMessage` — `:109-114` →
   `agent-chat.service.ts:251-270`: `agentMessage` where `id`, `threadId`, `role = 'user'`,
   `senderWorkspaceMemberId = actor`.
5. **READ** `hasMessages` — `:115-119` → `agent-chat.service.ts:232-249`:
   exists `agentMessage` `threadId = t AND role != 'system'` (+ `id != excluded` and
   `turnId IS NULL OR turnId != excluded.turnId` when the stored message has a turn, `:244-247`).
6. **READ/permission** `getWritableThread` — `:120-121` (see §1).
7. Direct-message gate `:122-164` (reads + validation; rewrites recipients at `:158-163`).
8. **WRITE 2** `moveOwnThreadToChannel` when `isInitialMessage && !isUndefined(target.channelId)` —
   `:166-173` → `agent-chat-thread.service.ts:671`.
9. Participation resolution `:175-189` (may **WRITE** assistant participation only inside the later transaction).
10. Replay short-circuit `:199-212` — when the message already exists, **no new message row is written**.
11. Reply policy `:215-218` (`agent-chat-reply-policy.service.ts:29-49`: returns `true` unconditionally when
    `!isInboxEnabled && !isDirectMessage`, `:37-39`).
12. Preflight when a reply will be generated `:220-226`.
13. **WRITE 3** thread restore if `thread.deletedAt` is set — `:228-235`
    (`restoreDirectMessageThread` → `threadRepository.restore(...)` + `RESTORED` record event,
    `agent-chat-thread.service.ts:258-275`; `restoreThread` → `restoreThreadWithAccess`, `:277-295`).
14. Stream reaping `:237-245`; on an interrupted stream it only nulls the **in-memory** copy
    (`thread.activeStreamId = null`, `:244`) — no DDL here.

Then one of two write shapes.

### 2a. Non-queued write (`placement = COMPLETED` or `RUNNING`)

`agent-chat-member-message-writer.service.ts:40-184`. The text part of index 0 gets
`providerMetadata = buildAgentChatAssistantReplyProviderMetadata(assistantReplyContext)`
(`:65-78`), i.e. `{ twenty: { assistantReplyContext: { isAssistantMentioned, isDirectAssistantChat,
isStructuredRequestContinuation } } }` (`ai-chat/utils/build-agent-chat-assistant-reply-provider-metadata.util.ts:12-21`).

Single transaction `conversationWriterService.runInTransaction({ workspaceId, threadId, work })`
(`...writer.service.ts:80-83`; `ai-history/services/agent-conversation-writer.service.ts:29-39`). Inside it, in order:

1. `resolveMentionInTransaction({ threadId, workspaceMemberId, workspaceId, scope })` — `:84-87` →
   `agent-chat-thread-participant.service.ts:283-302`: mention-resolution guard (`:289`), a advisory
   `PARTICIPANT_LOCK_QUERY` raw statement (`:293-295`), then the raw mention-resolution update (`:296-301`).
2. `persistAssistantParticipation(...)` inside the same scope, only `if (isDefined(participation))` — `:89-98`.
3. Message rows — `if (placement !== QUEUED)` → `agentChatService.addMessage({...})` (`:100-114`) →
   `agent-chat.service.ts:96-142`:
   - **WRITE a) `agentTurn` insert** (`insertTurn`, `agent-conversation-writer.service.ts:87-128`):
     `id = randomUUID()`, `threadId`, `agentId = null`,
     `status = AgentTurnStatus.RUNNING` (placement RUNNING) **or** `COMPLETED` (placement COMPLETED)
     — chosen at `...writer.service.ts:109-112`; `startedAt = now`,
     `endedAt = isAgentTurnStatusFinal(status) ? now : null` (`agent-conversation-writer.service.ts:110`),
     `createdBy = getMessageSenderActor(...)` (only added when defined, `:111`).
   - **WRITE b) `agentMessage` insert** (`insertMessage`, `:183-231`):
     `id` (client `messageId` or `randomUUID()`, `:210`), `threadId`, `turnId`, `role = 'user'`,
     `agentId = null`, `processedAt = (processedAt ?? new Date()).toISOString()`,
     plus `senderWorkspaceMemberId` / `senderApplicationId` **only when defined** (`:226-229`).
     **`status` is NOT written on this path** — the column keeps its schema default; the row is therefore
     never literally `'sent'` here, whereas the queued path writes `'queued'` explicitly.
   - **WRITE c) `agentMessagePart` insert** (`:233-240`) from
     `mapUIMessagePartsToDBParts(parts, messageId)`
     (`ai-history/utils/map-ui-message-parts-to-db-parts.util.ts:11-99`): every part gets
     `messageId`, `orderIndex = index`, `type`; `text` → `textContent` + `providerMetadata ?? null` (`:24-29`);
     `file` → `fileFilename`, `fileId` (`:36-45`); `data-compaction`, `data-code-execution`,
     `data-thread-title` are dropped entirely (`:66-73`); dangling tool parts are finalised first (`:15`).
   - `addMessage` returns `{ id, threadId, turnId, role, agentId: null, processedAt: iso, ...senderValues }`
     (`agent-chat.service.ts:133-141`) — this is where `result.turnId` comes from
     (`agent-chat-member-message-sender.service.ts:363`, `assertIsDefinedOrThrow(persistedMessage.turnId)`).

After the transaction, outside it:

4. Inbox delivery **WRITE** block, only `if (isDefined(participation) && isDefined(addressing))` —
   `...writer.service.ts:148-162`; `initialRecipientWorkspaceMemberIds` are passed only when
   `participation.isInitialMessage || conversationType === 'direct_message'`, else `[]` (`:149-160`).
5. **EVENT publish**, skipped for `QUEUED` — `...writer.service.ts:164-176`:
   `RUNNING` → `{ type: 'message-persisted', messageId }`, `COMPLETED` → `{ type: 'message-added', messageId }`.
6. `notifyThreadActivityUpdated({ threadId, workspaceMemberId, workspaceId, text })` — `:178-181` →
   `agent-chat-thread.service.ts:421-448`, which **re-runs `getWritableThread`** (`:432-436`) before
   recording activity, so an unauthorised member fails here too.

`RUNNING` placement is reached only through `claimAndStartStream`'s callback
(`agent-chat-member-message-sender.service.ts:353-382`); the `streamId` itself is generated
client-side-of-claim by `generateId()` from the `ai` package
(`agent-chat-stream-claim.service.ts:31`) and is **not** a DB row — it is the Redis/SSE channel id, and
`enqueueStreamJob` is a queue push (`agent-chat-member-message-sender.service.ts:365-372`).
If the claim callback returns `null`/throws, the claim is released with `shouldFlush: true` and a
`turnError` (`agent-chat-stream-claim.service.ts:40-53`).

### 2b. Queued write (`placement = QUEUED`)

`agent-chat-member-message-writer.service.ts:117-140`, inside the same transaction:

- **`agentMessage` insert** with the exact object literal:
  `{ id: message.id ?? randomUUID(), threadId, turnId: null, role: 'user', agentId: null,
  status: 'queued', senderWorkspaceMemberId: actor.workspaceMemberId,
  senderApplicationId: resolveMessageSenderApplicationId(actor) }`.
  `resolveMessageSenderApplicationId` returns `null` unless the ambient auth context is a *user*
  context whose `workspace.id`/`userWorkspaceId` match the actor, else `context.application?.id ?? null`
  (`ai-chat/utils/resolve-message-sender-application-id.util.ts:13-26`).
- **`agentMessagePart` insert** for the same parts, including the index-0 `providerMetadata`.
- No `agentTurn` row (`turnId: null`), and **no `message-added`/`message-persisted` event** (`:164`).

### 2c. queued → sent transition

Only in `AgentChatQueueService.promoteQueuedMessage` — `agent-chat-queue.service.ts:95-135`, one transaction:

1. insert `agentTurn` `{ threadId, agentId: null, status: AgentTurnStatus.RUNNING }` (`:108-114`);
2. update `agentMessage` `where { id: messageId, threadId, status: 'queued' }` →
   `{ status: 'sent', processedAt: new Date().toISOString(), turnId: savedTurnId }` (`:116-124`);
3. if `updatedMessageCount === 0` → **delete the `agentTurn` row just inserted and return `null`** (`:126-130`).

So the observable `queued: true` in the response corresponds to a row that is `'queued'` *at write time* and
flips to `'sent'` (with `turnId` filled) when the queue drains. Related queue reads: `hasQueuedMessages`
= exists `agentMessage{threadId, status:'queued'}` (`:19-30`), `getQueuedMessages` ordered `createdAt ASC`
with `parts`, `parts.file` relations (`:32-47`), `findQueuedMessage` (`:49-59`), `deleteQueuedMessage`
(`:61-93`, selects `threadId`, deletes only `status:'queued'`, returns `deletedMessageCount > 0`).

---

## 3. Exceptions on the send path (verbatim)

`AiException(message, code, { userFriendlyMessage? })` — `ai.exception.ts:153-163`; when the third argument is
omitted the friendly text is derived from the code by `getAiExceptionUserFriendlyMessage` (`ai.exception.ts:56-151`).
`AiExceptionCode` has no `subCode` field anywhere on this path (`ai.exception.ts:8-54`).

| throw site | class | message (literal) | code | userFriendlyMessage (literal) |
|---|---|---|---|---|
| `agent-chat-member-message-parts.service.ts:70-73` | `AiException` | `` `Attachment ${id} is not an uploaded ${FileFolder.AgentChat} file in this workspace` `` → renders `Attachment <uuid> is not an uploaded agent-chat file in this workspace` | `INVALID_AGENT_INPUT` | `Invalid agent input.` (`ai.exception.ts:68-69`) |
| `agent-chat-member-message-sender.service.ts:152-155` | `AiException` | `'Direct messages do not support files or channels'` (wrapped in `doNotTranslate`) | `INVALID_AGENT_INPUT` | `Invalid agent input.` |
| `agent-chat-member-message-sender.service.ts:135` and `:148` (via `throw-agent-chat-thread-not-found.util.ts:7`) | `AiException` | `'Thread not found'` | `THREAD_NOT_FOUND` | `Chat thread not found.` (`ai.exception.ts:70-71`) |
| `agent-chat-sharing.service.ts:775`, `:797`, `:231`, `:810` (same util) | `AiException` | `'Thread not found'` | `THREAD_NOT_FOUND` | `Chat thread not found.` |
| `agent-chat-member-message-sender.service.ts:327-330` | `AiException` | `'The conversation is waiting on an answer; answer it before sending a message'` | `THREAD_AWAITING_ANSWER` | `This conversation is waiting on an earlier request. Send your message once it is answered or done.` (`ai.exception.ts:142-143`) |
| `agent-conversation-writer.service.ts:253-256` | `AiException` | `'The conversation is waiting for an answer to an earlier question'` | `THREAD_AWAITING_ANSWER` | same as above — **two different internal strings share one code/friendly text** |
| `agent-chat-turn-preflight.service.ts:92-95` | `AiException` | `'No AI models are available. Configure at least one AI provider.'` | `API_KEY_NOT_CONFIGURED` | `API key is not configured.` (`ai.exception.ts:118-119`) |
| `agent-chat-sharing.service.ts:122-125` (reached from `agent-chat-thread-participant.service.ts:289`) | `AiException` | `'Chats are not available until this workspace finishes upgrading'` | `CHAT_UPGRADE_IN_PROGRESS` | `Chats are not available yet. Try again in a few minutes.` (`ai.exception.ts:94-95`) |
| `agent-chat-turn-preflight.service.ts:98-104` → `validateModelAvailabilityOrThrow`; friendly text registered at `ai.exception.ts:146-147` | `AiException` | (throw site not read — outside the listed files) | `MODEL_NOT_ALLOWED_BY_DATA_POLICY` | `No AI model meets this workspace's privacy settings.` |
| `agent-chat-turn-preflight.service.ts:75` | `assertIsDefinedOrThrow(workspace, WorkspaceNotFoundDefaultError)` | n/a | n/a | not an `AiException` — `src/engine/core-modules/workspace/workspace.exception` |
| `agent-chat-turn-preflight.service.ts:114-118` → `aiBillingService.assertAiExecutionAllowed({ operationType: UsageOperationType.AI_CHAT_TOKEN, spenders: { userWorkspaceId } })` | billing exception | not read (outside `ai-chat`) | — | — |
| `agent-chat-assistant-policy.service.ts:87` (`CHAT_RECIPIENTS_CANNOT_REPLY`, reachable through recipient validation requested at `agent-chat-member-message-sender.service.ts:90-95`, `:105`) | `AiException` | not read | `CHAT_RECIPIENTS_CANNOT_REPLY` | `` `None of the people you picked can reply in this chat. Add ${AGENT_CHAT_ASSISTANT_NAME} or someone who can reply.` `` (`ai.exception.ts:144-145`) with `AGENT_CHAT_ASSISTANT_NAME = 'Ada'` (`twenty-shared/src/ai/constants/agent-chat-assistant-name.const.ts:1`) → "…Add Ada or someone who can reply." |
| `agent-chat-stream-claim.service.ts:71` | re-throws the original error after releasing the claim | — | — | claim failure never swallows the cause |

Non-`AiException` generic throws inside the parts mapper: `new Error('Expected file part')`
(`map-ui-message-parts-to-db-parts.util.ts:38`) and
`` new Error(`Unsupported part type: ${type}`) `` (`:90-92`).

---

## 4. `retryChatMessage`

`@Mutation(() => SendChatMessageResultDTO) retryChatMessage` — `agent-chat.resolver.ts:205-242`.

Args: `threadId: UUID!` (`:207`), `modelId: String, nullable` (`:208-209`), then auth
`userWorkspaceId` / `workspaceMemberId` / `workspace` (`:210-212`). **No `messageId` argument.**

Preflight — `agent-chat-turn-preflight.service.ts:35-59`, and the order is significant:

1. `assertModelAvailable({ modelId, workspace })` **first** (`:48`, impl `:84-105`): empty registry →
   `API_KEY_NOT_CONFIGURED`; then `validateModelAvailabilityOrThrow` with
   `getChatModelId({ requestedModelId: modelId, workspace })` and the effective data policy (`:98-104`).
2. `threadService.getWritableThread({ threadId, workspaceMemberId, workspaceId })` (`:50-54`) →
   `THREAD_NOT_FOUND` family (§1).
3. `assertAiExecutionAllowed({ userWorkspaceId, workspace })` (`:56`, impl `:107-119`).
4. returns the thread (the resolver discards it, `agent-chat.resolver.ts:214-220`).

This is the **opposite order from `sendChatMessage`**, where the thread is created/writability-checked
(`agent-chat-member-message-sender.service.ts:96-121`) long before the model check (`:220-226`).

Body — `agent-chat-streaming.service.ts:111-209`:

1. `getWritableThread` again (`:127-131`).
2. `if (isNonEmptyString(thread.activeStreamId)) throw this.noFailedTurnToRetry();` (`:132-134`).
3. `findLatestTurn`; `if (latestTurn?.status !== AgentTurnStatus.FAILED) throw this.noFailedTurnToRetry();`
   (`:136-143`); `turnId = latestTurn.id` (`:145`).
4. `actorService.authorizeRetry({ workspaceId, threadId, turnId, userWorkspaceId })` → `{ message }`
   (`:147-152`).
5. `streamClaimService.claimAndStartStream({ threadId, workspaceId, modelId, startStream })` (`:154-202`),
   and inside the claim callback, in order:
   - re-read latest turn; if `claimedTurn?.id !== turnId || claimedTurn.status !== 'failed'` →
     `noFailedTurnToRetry()` (`:160-170`);
   - `turnRecorderService.markRunning({ workspaceId, turnId, streamClaim: { threadId, streamId } })`;
     falsy → `noFailedTurnToRetry()` (`:172-180`);
   - `agentChatService.deleteAssistantMessagesForTurn({ threadId, turnId, workspaceId })` (`:182-186`) —
     the retry deletes its own prior assistant output;
   - `enqueueStreamJob({ threadId, workspaceId, workspaceMemberId, streamId, userWorkspaceId, modelId,
     turnId, messageId: message?.id, browsingContext })` (`:188-198`);
   - returns `{ streamId, messageId: message?.id ?? null, turnId }` (`:200`).
6. `if (!isDefined(started)) throw this.noFailedTurnToRetry();` (`:204-206`) — claim lost.

Exception: `noFailedTurnToRetry()` — `agent-chat-streaming.service.ts:452-457`:
`AiException('There is no failed turn to retry on this thread', AiExceptionCode.NO_FAILED_TURN_TO_RETRY)`,
userFriendlyMessage `There is no failed message to retry.` (`ai.exception.ts:130-131`).

Returned shape — `agent-chat.resolver.ts:237-241`:

```
{ messageId: result.messageId, queued: false, streamId: result.streamId }
```

`queued` is a **hard-coded `false`** (`:239`) and the two participant arrays are **never set** (`undefined` →
serialized `null`) even though the sender path always populates them. `messageId` may be `null` (`:200`,
DTO comment `send-chat-message-result.dto.ts:7-9`). `tagAiChatStreamScope` is called **unconditionally**
(`agent-chat.resolver.ts:230-235`) versus guarded by `isDefined(streamId) && isDefined(turnId)` on send (`:185`).

---

## 5. Enum literals (lower-case DB values)

```ts
AgentMessageRole    { SYSTEM='system', USER='user', ASSISTANT='assistant' }        // ai-history/enums/agent-message-role.enum.ts:1-5
AgentMessageStatus  { QUEUED='queued', SENT='sent' }                               // ai-history/enums/agent-message-status.enum.ts:1-4
AgentTurnStatus     { RUNNING='running', WAITING_FOR_INPUT='waiting_for_input',
                      COMPLETED='completed', CANCELLED='cancelled', FAILED='failed' } // ai-history/enums/agent-turn-status.enum.ts:3-9
AgentChatMemberMessagePlacement { QUEUED='queued', RUNNING='running', COMPLETED='completed' } // ai-chat/enums/agent-chat-member-message-placement.enum.ts:1-5
```

Only `AgentTurnStatus` is `registerEnumType`'d for GraphQL (`agent-turn-status.enum.ts:1`, `:11`);
role, status and placement are TS-only. `AgentChatMemberMessagePlacement.QUEUED ===
AgentMessageStatus.QUEUED === 'queued'`, but placement values are never persisted — placement selects the
write strategy (`agent-chat-member-message-writer.service.ts:100`, `:110`, `:164`, `:170`).

---

## 6. No-op / queue-only upstream, yet observable on the wire

- **`turnId` is computed but never returned.** The DTO has no `turnId` field
  (`send-chat-message-result.dto.ts:5-24`) while both service branches produce it
  (`agent-chat-member-message-sender.service.ts:378`; `agent-chat-streaming.service.ts:125`, `:200`).
- **`tagAiChatStreamScope` is Sentry-only** (`ai-chat/utils/tag-ai-chat-stream-scope.util.ts:1-20`,
  `Sentry.getCurrentScope().setTags`), and is *skipped* on send when `streamId`/`turnId` are missing
  (`agent-chat.resolver.ts:185-192`) — zero response impact, so a port may drop it.
- **Queued sends emit no per-message event**: `placement === QUEUED` skips `message-added` /
  `message-persisted` (`agent-chat-member-message-writer.service.ts:164-176`) and instead publishes
  `{ type: 'queue-updated' }` (`agent-chat-member-message-sender.service.ts:404-407`). The client learns the
  message exists only from the mutation result plus the queue snapshot.
- **`queued: true` is a snapshot, not a final state**: the sender calls `flushNextQueuedMessage` right before
  returning (`agent-chat-member-message-sender.service.ts:394-402`), so the row can be `'sent'` with a
  `turnId` by the time the client reads the subscription, while the mutation said `queued: true`.
- **Delivery failures are swallowed into empty arrays**: `deliverMessageToInboxes` wraps both mention and
  recipient delivery in `try/catch` + `logger.warn`
  (`agent-chat-inbox-delivery.service.ts:44-58`, `:69-83`), so the mutation succeeds and the response fields
  are `[]`.
- **`recipientParticipantWorkspaceMemberIds` is an intersection, not the input**: mentions are delivered
  first, already-delivered ids are removed from the recipient list before delivery (`:60-67`), and the
  returned recipients are the deduped request filtered by what was actually delivered (`:86-98`). A member
  who is both mentioned and a recipient therefore appears **only** in the mention array.
- **`delivery` is silently skipped unless both `participation` and `addressing` are defined**
  (`agent-chat-member-message-writer.service.ts:148`), and `addressing` is passed only when
  `isInboxEnabled || isDirectMessage` (`agent-chat-member-message-sender.service.ts:247-260`) — otherwise the
  arrays come back empty and the sender runs a second, later delivery pass with
  `initialRecipientWorkspaceMemberIds: []` (`:282-291`).
- **Inbox flag is the master switch for reply generation**: with `IS_AI_CHAT_INBOX_ENABLED` off and a
  non-DM thread, `shouldGenerateAssistantReply` returns `true` unconditionally
  (`agent-chat-reply-policy.service.ts:37-39`), which means the queue-only branch is unreachable and
  `queued` is effectively always `false` for that workspace.
- **Direct-message re-addressing overwrites client input**: `initialRecipientWorkspaceMemberIds` is replaced
  by the thread's two pair members minus the sender
  (`agent-chat-member-message-sender.service.ts:158-163`), so the response recipients may differ from the
  requested ones.
- **A `deletedAt` thread is transparently restored mid-send** (`:228-235`), so a send against a soft-deleted
  thread is a *successful* mutation with a side write, not an error.
- **`data-thread-title` / `data-compaction` / `data-code-execution` parts are dropped on persist**
  (`map-ui-message-parts-to-db-parts.util.ts:66-73`) — streamed-only, never in the history rows.
- **`thread.activeStreamId = null` after reaping is an in-memory mutation only**
  (`agent-chat-member-message-sender.service.ts:243-245`); the persisted column is untouched on this path.
