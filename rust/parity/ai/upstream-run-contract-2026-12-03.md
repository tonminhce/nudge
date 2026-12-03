# Upstream run contract — `runAgent` / `generate` / `stopGenerate`

Source: pinned Twenty checkout `twenty-2610` (tag `twenty/v2.61.0`, HEAD `ff9f69022fc`
"chore: bump version to 2.61.0 (#30737)"). Every citation is `file.ts:LINE` relative to
`twenty-2610/packages/`. Read-only evidence pass, 2026-12-03.

---

## 0. Entry point (GraphQL surface)

`twenty-server/src/engine/metadata-modules/ai/ai-agent-execution/resolvers/agent-run.resolver.ts`

| Aspect | Evidence |
|---|---|
| Guards | `AccessPolicyGuard({ userSession: {standard: true, impersonated: true, playground: true, workspaceAgnostic: false}, apiKey: true, oauthClient: true, application: true })` — `agent-run.resolver.ts:34-49`; `requiredPermissionFlags: [PermissionFlagType.AI]` — `:47` |
| Interceptor | `@UseInterceptors(AiGraphqlApiExceptionInterceptor)` — `:50` |
| Exception filters | `UsageLimitGraphqlApiExceptionFilter`, `BillingGraphqlApiExceptionFilter`, `AuthGraphqlApiExceptionFilter` — `:51-55` |
| Validation | `@UsePipes(ResolverValidationPipe)` — `:56`; class is `@MetadataResolver()` — `:57` |
| Mutations | `runAgent` → `RunAgentResultDTO` — `:64-84` (delegates `AgentRunService.run` `:76-83`); `generate` → `GenerateResultDTO` — `:86-106` (delegates `AiGenerateService.generate` `:98-105`); `stopGenerate` → `Boolean` — `:108-125` (delegates `AiGenerateService.stop` `:117-122`, returns literal `true` `:124`) |

Auth principals injected: `workspace`, `userWorkspaceId ?? null`, `callerApplication`,
`callerApiKey`, `workspaceMemberId ?? null` — `agent-run.resolver.ts:67-74`, `:90-96`, `:111-115`.
Note `stopGenerate` does **not** receive `userWorkspaceId` or `callerApiKey` — `:112-115`.

---

## 1. `runAgent`

Implementation: `ai-agent-execution/services/agent-run.service.ts`, method `run` — `agent-run.service.ts:117-305`.
The resolver also registers this service as caller handler `'AGENT_API_RUN'` in `onModuleInit` — `:113-115`.

### 1.1 Input validation — mutual exclusion of `prompt` / `messages` / `input`

Called first, before any row is touched: `agent-run.service.ts:132-136`.

`ai-agent-execution/utils/resolve-run-agent-messages-or-throw.util.ts`:

- `:23-28` — `[input, prompt, messages].filter(isDefined).length !== 1` → `AiException('Provide exactly one of input, prompt or messages', INVALID_AGENT_INPUT)`. Header comment `:13` "GraphQL cannot express XOR".
- `:30-39` — `prompt` branch: `isNonEmptyString(prompt)` else `AiException('prompt must not be empty', INVALID_AGENT_INPUT)`; returns `[{ role: 'user', content: prompt }]`.
- `:41-50` — `messages` branch: `isNonEmptyArray(messages)` else `AiException('messages must not be empty', INVALID_AGENT_INPUT)`; returns `messages` unchanged (no per-message content check).
- `:52-62` — `input` branch: requires `isNonEmptyArray(input)` **and** `input.every(hasRunAgentMessageContentOrAttachments)` else `AiException('input must hold messages with content or attachments', INVALID_AGENT_INPUT)`.

DTO-level class-validator constraints (applied earlier by `ResolverValidationPipe`):

| Field | Constraints | Evidence |
|---|---|---|
| `agentUniversalIdentifier` | `@IsUUID()`, required | `ai-agent-execution/dtos/run-agent.input.ts:25-27` |
| `prompt` | optional, `@IsString() @IsNotEmpty()`, deprecated "Use input instead." | `:29-33` |
| `messages` | optional, `@IsArray() @ArrayNotEmpty() @ArrayMaxSize(100)`, nested `RunAgentMessageInputDTO`, deprecated | `:40-50` |
| `input` | optional, same array constraints, not deprecated | `:52-59` |
| `thread` | optional nested `RunAgentThreadInputDTO` | `:71-75`; `key` required non-empty string, `title` optional non-empty — `dtos/run-agent-thread.input.ts:8-17` |
| `additionalInstructions` | optional non-empty string | `run-agent.input.ts:61-65` |
| `responseFormat` | optional `GraphQLJSON` typed `AgentResponseFormat` | `:67-69` |
| `runAsWorkspaceMemberId` | optional `@IsUUID()` | `:35-38` |
| `waitForCompletion` | optional `@IsBoolean()` | `:77-80` |
| message shape | `role` `@IsEnum(RunAgentMessageRole)`, `content` `@IsString()` (**`@IsNotEmpty()` deliberately commented out** — TODO for Slack empty assistant turns), `attachments` `@ArrayMaxSize(MAX_RUN_AGENT_MESSAGE_ATTACHMENTS)` = 10 | `dtos/run-agent-message.input.ts:20-41`; `constants/max-run-agent-message-attachments.constant.ts:1` |

### 1.2 Further validation, in execution order

| # | Check | Exception | Evidence |
|---|---|---|---|
| 1 | `thread` present but `thread.key.trim()` empty | `AiException('thread.key must not be empty', INVALID_AGENT_INPUT)` | `agent-run.service.ts:138-143` |
| 2 | `thread` present and any message has `role !== 'user'` | `AiException('A conversation already holds its replies, so only user messages can be sent to it', INVALID_AGENT_INPUT)` | `:147-155` |
| 3 | `responseFormat` zod-parsed with `agentResponseFormatSchema.nullish()` via `parseAgentInputOrThrow` (label `'response format'`) | `AiException(\`Invalid ${label}: ${issues...}\`, INVALID_AGENT_INPUT)` — issues joined `path.join('.'): message` | `:157-161`; `utils/parse-agent-input-or-throw.util.ts:20-31` |
| 4 | agent row exists by `universalIdentifier` | `AiException(\`Agent ${uid} not found\`, AGENT_NOT_FOUND)` | `:163-168`, `:343-352` |
| 5 | caller can reach the agent's application (`operation: 'trigger'`) | `AiException(\`Agent ${uid} belongs to another application\`, RUN_AGENT_NOT_ALLOWED)` | `:356-368` |
| 6 | `agent.isActive` | `AiException(\`Agent ${uid} is archived\`, AGENT_IS_INACTIVE)` | `:170-175` |
| 7 | `applicationLookupService.findById` returns a row | **`NotFoundException`** (Nest built-in, *not* `AiException`): `Application ${applicationId} not found for agent ${uid}` | `:177-186` |
| 8 | `runAsWorkspaceMemberId` without application token | `AiException('Running an agent as a workspace member requires an application access token', RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED)` | `:188-193`, `:635-644` |
| 9 | user-scoped app token whose member ≠ `runAsWorkspaceMemberId` | `AiException('An application token issued for a user can only run an agent as that user', RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED)` | `:646-654` |
| 10 | `thread` used without an application access token | `AiException('Continuing a conversation requires an application access token', RUN_AGENT_NOT_ALLOWED)` | `:374-388` |
| 11 | conversation already suspended | `agentRunSuspensionService.assertConversationNotSuspended` | `:233-238` |
| 12 | response format `type === 'json'` without `schema.properties` | `AiException('This agent has no output fields. Add at least one output field to its response format.', INVALID_AGENT_INPUT, { userFriendlyMessage: msg\`This agent has no output fields. Add at least one output field to its response format.\` })` | `:240-242`; `utils/assert-agent-response-format-has-output-fields-or-throw.util.ts:13-24` |
| 13 | at the turn: no messages and no prior messages | `AiException('Provide at least one message to run an agent', INVALID_AGENT_INPUT)` | `services/agent-run-turn.service.ts:136-141` |
| 14 | workspace row missing at turn start | `AiException(\`Workspace ${workspaceId} not found\`, WORKSPACE_NOT_FOUND)` | `agent-run-turn.service.ts:172-177` |

### 1.3 `threadId` derivation

- New conversation (no `thread`): `threadId = randomUUID()` — `agent-run.service.ts:195-201`.
- Existing conversation: `buildAgentRunThreadId` = `v5(\`${applicationId}:${agentId}:${threadKey}\`, AGENT_RUN_THREAD_ID_NAMESPACE)` — `:196-200`; `utils/build-agent-run-thread-id.util.ts:5-14`. Comment `agent-run.service.ts:373` — keyed by caller so one application cannot reach another's conversation with a shared agent.

### 1.4 Rows created and their order

`runAgent` is **asynchronous by construction**: `AgentRunnerService.start` only enqueues a job —
`ai-agent-execution/services/agent-runner.service.ts:144-153` (`messageQueueService.add(RUN_AGENT_JOB_NAME, {...input, turnId: input.turnId ?? randomUUID()}, scope)`), job name `'RunAgentJob'` —
`constants/run-agent-job-name.constant.ts:1`. No DB row is written in the resolver call itself.

The worker path (`runStarted` — `agent-runner.service.ts:217`) writes rows in this order:

1. **`agentChatThread`** — upserted if absent, inside `claimThread`:
   `ai-agent-execution/services/agent-run-conversation.service.ts:62-73`
   (`scope.upsert({ name: 'agentChatThread', values: { id: threadId, title }, conflictPaths: ['id'] })`).
   Existing thread → dead stream reaped first (`:50-53`); a live `activeStreamId` makes the claim
   fail and the whole run is treated as busy (`:56-61`). Stream claim taken at `:75-79`.
   Claim id generated with `generateId()` (`agent-runner.service.ts:766`) and the whole run executes
   inside `turnStreamService.runClaimed` (`agent-runner.service.ts:778-782`,
   `ai-chat/services/agent-turn-stream.service.ts:179-239`).
2. **`agentTurn`** — `insertTurn` with `status: AgentTurnStatus.RUNNING` —
   `agent-run-conversation.service.ts:119-127`; writer at
   `ai-history/services/agent-conversation-writer.service.ts:87-128` sets
   `threadId, agentId, status, startedAt: now, endedAt: isAgentTurnStatusFinal(status) ? now : null`
   (`:104-112`), `turnId = id ?? randomUUID()` (`:114`). Comment
   `agent-run-conversation.service.ts:82-83`: the turn is written *before* the agent runs.
3. **`agentMessage` (queued takeover)** — `UPDATE agentMessage SET status = SENT, turnId, processedAt`
   for rows in `status = QUEUED` (optionally restricted to `queuedMessageIds`) —
   `agent-run-conversation.service.ts:129-143`. If `requiresQueuedMessages` and nothing was taken,
   the just-inserted `agentTurn` row is **deleted** and `null` returned (`:145-149`).
4. **`agentMessage` + `agentMessagePart` (prompt)** — one `insertMessage` per input message —
   `agent-run-conversation.service.ts:153-175`; role mapping `assistant` → `AgentMessageRole.ASSISTANT`,
   else `USER`; `agentId: null`; `senderUserWorkspaceId` / `senderApplicationId` nulled for assistant
   messages (`:161-170`). Parts built by `buildMessageParts`: `{type:'text', text}` only when content
   is a non-empty string, then one `{type:'file', mediaType:'', filename, url:'', fileId}` per
   attachment — `:186-203`. `insertTurn` + all `insertMessage` calls share **one transaction**
   (`:115` `runInTransaction`). Message and its parts are written together so a saved message is
   complete — `agent-conversation-writer.service.ts:179-182`.
5. **`agentMessage` + `agentMessagePart` (assistant reply)** — `upsertAssistantMessage` during/after
   streaming; parts inserted at `agent-conversation-writer.service.ts:80-82`
   (`scope.insert({ name: 'agentMessagePart', values: dbParts })`). Call sites:
   `ai-chat/services/agent-turn-stream.service.ts:513-520` (throttled checkpoints, interval
   `AGENT_CHAT_CHECKPOINT_INTERVAL_MS`, `:496-527`) and `:660-667` (final save).
6. Without a conversation (`thread` absent → job runs with `conversation` set, but the in-request
   path passes `conversation: null`) — only `agentTurn` is inserted, with `threadId: null` —
   `agent-runner.service.ts:1280-1315` (`status: AgentTurnStatus.RUNNING` at `:1309`).

### 1.5 Status values written at each step

`AgentTurnStatus` — `ai-history/enums/agent-turn-status.enum.ts:3-9`:
`RUNNING='running'`, `WAITING_FOR_INPUT='waiting_for_input'`, `COMPLETED='completed'`,
`CANCELLED='cancelled'`, `FAILED='failed'`. Final set = `completed|cancelled|failed` —
`ai-history/utils/is-agent-turn-status-final.util.ts:3-5`.

| Write | Effect | Evidence |
|---|---|---|
| `insertTurn(... RUNNING)` | row created already `running`, `startedAt = now`, `endedAt = NULL` | `agent-conversation-writer.service.ts:87-128` |
| `markRunning` | `UPDATE agentTurn SET status='running', startedAt=COALESCE(startedAt, now()), endedAt=NULL, error=NULL, modelId=COALESCE($2, modelId)`, and re-stamps `createdBy*` **only** when the row still has the default SYSTEM creator (`isDefaultCreator` predicate `:74`), plus `isBuiltInAssistant` merge into `createdByContext`; guarded by the stream claim `EXISTS(agentChatThread WHERE id=$9 AND "activeStreamId"=$10)` | `ai-history/services/agent-turn-recorder.service.ts:56-107` (`:77-90` SQL, `:89` claim guard) |
| `finish` | `UPDATE agentTurn SET status=$2, error=$3::jsonb, endedAt=$4, modelId=COALESCE($5, modelId), updatedAt=now()`, same claim guard; `endedAt` set only when the target status is final (`isAgentTurnStatusFinal`) | `agent-turn-recorder.service.ts:110-150` (`:141`) |
| `recordUsage` | accumulates `inputTokens, outputTokens, cacheReadTokens, cacheCreationTokens, inputCredits, outputCredits` on `agentTurn` **and** the matching `total*` columns on `agentChatThread` in one CTE statement; deliberately **not** claim-guarded and failures only `logger.warn` | `agent-turn-recorder.service.ts:154-207` (comment `:152-153`, summing-in-Postgres comment `:168`) |
| `endWaitingTurn` | `status ∈ {completed, cancelled}` for the turn holding the question | `agent-turn-recorder.service.ts:210-225` |
| `releaseStreamClaim` | releases `activeStreamId`, optionally ending the running turn with `cancelled` or `failed` | `agent-turn-recorder.service.ts:228-258` |
| Turn outcome mapping | `mapAgentChatTurnOutcomeToTurnStatus(outcome)` then `turnRecorderService.finish(...)` | `agent-turn-stream.service.ts:621-629`, `:643`, `:714` |
| Interrupt / shutdown | `AGENT_TURN_INTERRUPTED_ERROR = { code: STREAM_INTERRUPTED, message: 'The response was interrupted before it could finish.' }` written as the turn `error` — `agent-runner.service.ts:320-324`, `:623-628`; retry only re-runs a turn in `running` (`:319`), and a turn already `waiting_for_input` is left alone (`:328`) | `ai-history/constants/agent-turn-interrupted-error.constant.ts:4-7` |

### 1.6 Synchronous vs fire-and-forget result

Both shapes come from `buildRunAgentResult` — `agent-run.service.ts:481-497`:
`{ threadId, runId, status, result = null, error = null, success: status !== 'FAILED' }`.

- **Fire-and-forget** — `waitForCompletion === false` (`isDefined && !value`, so an *absent* flag is
  NOT this branch): returns immediately with `status: 'RUNNING'`, `result: null`, `error: null`,
  `success: true` — `agent-run.service.ts:291-293`.
- **Synchronous (default / `waitForCompletion: true`)** — `agentRunSettlementService.waitFor({ runId,
  timeoutMs: RUN_AGENT_MAX_WAIT_MS })`, and the settled run is spread over the base; a `null`
  settlement (timeout) falls back to `status: 'RUNNING'` — `agent-run.service.ts:295-304`.
  `RUN_AGENT_MAX_WAIT_MS = 15 * 60_000` (900 000 ms) — `constants/run-agent-max-wait-ms.constant.ts:2`.
- `runId` is **generated in the resolver call** (`randomUUID()`, `agent-run.service.ts:257`) and reused
  as the job's `turnId` (`:283`) — so the API's `runId` *is* the `agentTurn.id`.
- The `status` domain is `'COMPLETED' | 'SUSPENDED' | 'FAILED' | 'RUNNING'` —
  `twenty-shared/src/application/runAgentType.ts:52`, with semantics in comments `:50-51`.

Settlement transport (`ai-agent-execution/services/agent-run-settlement.service.ts`):
key `agent-run-settled:${runId}` — `:12`; `publish` = Redis `MULTI` `SET key payload EX
RUN_AGENT_SETTLED_RUN_TTL_SECONDS` + `PUBLISH key payload` — `:36-41`;
`RUN_AGENT_SETTLED_RUN_TTL_SECONDS = 3_600` — `constants/run-agent-settled-run-ttl-seconds.constant.ts:1`;
`waitFor` registers a waiter, subscribes, reads the stored settlement after subscribing, and
re-reads every `RUN_AGENT_SETTLED_RUN_RECONCILE_INTERVAL_MS = 10_000` —
`agent-run-settlement.service.ts:60-88`, `constants/run-agent-settled-run-reconcile-interval-ms.constant.ts:2`;
timeout resolves `null` (`:57`), Redis is treated as best-effort (comments `:44`, warns `:69-73`, `:79-83`).

How the settlement is produced — handler callbacks on `AgentRunService`:
`onSuspended` → `{status:'SUSPENDED'}` — `agent-run.service.ts:425-430`;
`onOutcome` → `COMPLETED` carries `outcome.result`, anything else `FAILED` carries `outcome.error` —
`:432-443`; `onCallerGone` → `FAILED` with `outcome.error` or
`'The agent or the key that started this run is gone'` — `:446-460`.
`publishSettledRun` zod-parses the caller ref, **returns silently when `runId` is absent**
(`:471-473`), and defaults `result: null, error: null` (`:477`). Ref schema
`runId: z.string().optional()`, `agentId`, `runAsWorkspaceMemberId`, `requestUserWorkspaceId`,
`createdBy` — `:78-91`.

`waitForCompletion` remote contract note: `// false returns as soon as the run starts, with RUNNING;
its reply lands in the thread` — `runAgentType.ts:24-25`.

### 1.7 The run spec handed to the runner

`agent-run.service.ts:259-289`: `caller.type = 'AGENT_API_RUN'`; `spec` = `agentId`, `title`
(`thread.title` if non-empty else `agent.label`, `:244`), `baseSystemPrompt:
AGENT_RUN_BASE_SYSTEM_PROMPT`, `instructions: additionalInstructions ?? null` (stored with the run,
comment `:274-275`), `responseFormat` only when defined (`:276`),
`capabilities: { canAskHumans: false }` (comment `:277` — "the call returns before anyone could
answer, so the run can wait but not ask"), `toolLoadingStrategy: 'lazy'` — `:281`;
`prompt = { messages, senderUserWorkspaceId: memberUserWorkspaceId, senderApplicationId:
callerApplication?.id ?? null }` — `:284-288`.

`claimThreadForMember` failures are swallowed into a `logger.warn` — `:397-422`.

---

## 2. The step loop

`ai-agent-execution/services/agent-step-loop.service.ts`.

### 2.1 Constants

| Name | Value | Evidence |
|---|---|---|
| `AGENT_CONFIG.MAX_STEPS` | **`300`** | `ai-agent/constants/agent-config.const.ts:1-3` |
| `AGENT_RUN_MAX_CONTINUATIONS` | **`50`** | `services/agent-runner.service.ts:79` (file-local `const`) |
| `RUN_AGENT_MAX_WAIT_MS` | `15 * 60_000` (900 000 ms) | `constants/run-agent-max-wait-ms.constant.ts:2` |
| `RUN_AGENT_SETTLED_RUN_TTL_SECONDS` | `3_600` | `constants/run-agent-settled-run-ttl-seconds.constant.ts:1` |
| `RUN_AGENT_SETTLED_RUN_RECONCILE_INTERVAL_MS` | `10_000` | `constants/run-agent-settled-run-reconcile-interval-ms.constant.ts:2` |
| `STOP_REQUEST_TTL_SECONDS` | `3600` | `ai-chat/services/agent-run-stop.service.ts:6` |
| `MAX_RUN_AGENT_MESSAGE_ATTACHMENTS` | `10` | `constants/max-run-agent-message-attachments.constant.ts:1` |
| `DOLLAR_TO_CREDIT_MULTIPLIER` | `1_000_000` ($0.000_001 = 1 credit) | `ai-billing/constants/dollar-to-credit-multiplier.ts:1-2` |
| `INTERNAL_CREDITS_PER_DISPLAY_CREDIT` | `1_000_000` | `twenty-shared/src/constants/InternalCreditsPerDisplayCredit.ts:1` |
| `streamRetries` for background agent runs | `2` | `services/agent-run-turn.service.ts:232` |

### 2.2 `stopWhen` — the four termination conditions

`agent-step-loop.service.ts:279-286`, passed to `streamText` (`:270`):

```
stopWhen: async (step) =>
  isDefined(stopReason) ||                                     // :280  credits exhausted
  endsOnPausingToolCall({ steps: step.steps,                   // :281-284 a pausing tool call ended the step
                          offeredToolNames: offeredPausingToolNames }) ||
  (await isStepCount(AGENT_CONFIG.MAX_STEPS)(step)) ||          // :285  300 steps reached
  (await (shouldStopAfterStep?.(step) ?? false))                // :286  caller-supplied condition
```

`stopReason` is a closure variable initialised to `null` (`:177`) and set at most once
(`stopReason ??= stepDebit.stopReason`, `:354`); `getStopReason()` exposes it (`:408`).

### 2.3 How a pausing tool call ends a step

`ai-agent-execution/pausing-tools/utils/ends-on-pausing-tool-call.util.ts:9-23`: inspects **only the
last step** — `steps[steps.length - 1]?.toolResults.some(...)`, `?? false` when there are no steps.
Two branches (`:19-22`): with `offeredToolNames`, a result qualifies when the tool name is in the
offered list **and** `isAwaitingPausingToolOutput(output)`; without it, when
`findAwaitingPausingTool({ toolName, toolOutput })` is defined. Header comments `:6-8` state it is
read synchronously after the run (not the SDK's `hasToolCall`), that a refused/failing pausing call
has no awaiting result so the model reads its error and continues, and that an offered pausing tool
may be resolved by something other than an answer (a wait).

The same predicate is reused after the loop to compute `isPaused` —
`agent-run-turn.service.ts:289-292` — and a credit stop overrides it:
`isPaused: isPaused && !isDefined(stopReason)` (`:380`, comment `:379` "out of credits fails the
execution even if it asked something").

### 2.4 How the credit stop reason is produced

- Per step, in `onStepEnd` — `agent-step-loop.service.ts:332-365`:
  `aiBillingService.decrementAndCheckAvailableCredits({ modelId, billingInput: { usage: step.usage },
  workspaceId, operationType, spenders })` (`:345-352`);
  `stopReason ??= stepDebit.stopReason` (`:354`); `userCreditsUsedMicro += stepDebit.userCreditsUsedMicro` (`:355`).
- Type: `StepDebitResult.stopReason = Exclude<ExhaustedKind, 'limit'> | null` —
  `ai-billing/types/step-debit-result.type.ts:4`;
  `ExhaustedKind = 'limit' | 'workspaceAllowance' | 'userAllowance'` —
  `core-modules/usage-limit/types/exhausted-kind.type.ts:1`.
  **The credit stop reason is therefore exactly `'workspaceAllowance' | 'userAllowance' | null`.**
- Once set, `stopWhen` terminates the loop on the next evaluation (`:280`).
- User-allowance crossing notification: `notifyUserCreditsCrossing` fires when
  `debit.userAllowanceExhaustedUntil` is defined and `debit.userCreditsUsedMicro > 0`
  (`:195-205`), with `isFallingBackToWorkspaceCredits: debit.stopReason === null` (`:202`);
  also re-checked after `recordStepsUsage` unless `stopReason === 'userAllowance'` (`:222-224`).
- Error text: `AGENT_RUN_OUT_OF_CREDITS_ERROR = 'Agent stopped: no more available credits.'` —
  `constants/agent-run-out-of-credits-error.constant.ts:1-2`.
- Stop error text: `AGENT_RUN_STOPPED_ERROR = 'The run was stopped'` —
  `constants/agent-run-stopped-error.constant.ts:1`; used at `agent-runner.service.ts:672` and `:1204`.
- Stream-level classification of the same values: `getTurnWithoutTextReason` returns
  `'user-cancelled' | 'stream-error' | 'user-credits-exhausted' (userAllowance) |
  'credits-exhausted' (workspaceAllowance) | 'empty-completion'` —
  `ai-chat/services/agent-turn-stream.service.ts:134-160`.

### 2.5 Where the outcome is decided (`settleTurn`)

`agent-runner.service.ts:1368-1474`:

| Condition | Outcome | Evidence |
|---|---|---|
| `!stopReason && !isPaused` | `{ status: 'COMPLETED', result: execution.result }` | `:1387-1389` |
| credit stop or pause but no stream / no caller | `{ status: 'FAILED', error: AGENT_RUN_OUT_OF_CREDITS_ERROR }` | `:1392-1394` (comment `:1391`) |
| suspended successfully (`!stopReason && !hasPausedTooOften && condition` and `suspend()` recorded) | `{ status: 'SUSPENDED' }` | `:1407-1444` |
| pause could not be kept, `stopReason` defined | `FAILED` + `AGENT_RUN_OUT_OF_CREDITS_ERROR` | `:1454-1459` |
| `continuationCount >= AGENT_RUN_MAX_CONTINUATIONS` (50) | `FAILED` + `` `Agent stopped: it paused more than ${50} times in one run.` `` | `:1400`, `:1461-1466` |
| otherwise (record failure) | `FAILED` + `'Agent paused to wait but its conversation could not be recorded.'` or `'Agent asked a question that could not be recorded.'` | `:1468-1473` |
| aborted (`isAborted`) before settling | `FAILED` + `AGENT_RUN_STOPPED_ERROR` | `:1198-1206` |

Wait condition: `{ type: 'ANSWER', threadId }` when awaiting an answer, else the tool's own
`wait.condition` — `:1401-1404`. `continuationCount = suspension ? suspension.continuationCount + 1 : 0`
— `:1397-1399`. Suspension persists `{ caller, runSpec: spec, summary, continuationCount }` — `:1414-1419`.
A caller found `GONE` after the pause is saved cancels the pending wake-up (`:1424-1436`).
`tryRecording` swallows record failures into `null` + `logger.error` — `:1477-1490`.

Other loop plumbing worth mirroring: `prepareStep` sorts message keys and injects the cache
breakpoint (`:291-301`), `onStepEnd` pushes into `finishedSteps` (`:333`), `onAbort` records usage
(`:366`), `repairToolCall` delegates to `ai-agent/utils/repair-tool-call.util` (`:367-387`),
`isExpectedLoopEnd` treats `AbortError`, `AiExceptionCode.STREAM_INTERRUPTED` and
`NoOutputGeneratedError` as non-reportable (`:134-138`, `:390-404`).

---

## 3. `generate`

Implementation: `ai-agent-execution/services/ai-generate.service.ts`, method `generate` — `:53-178`.

### 3.1 Validation

| # | Check | Exception | Evidence |
|---|---|---|---|
| 1 | `input` array: `@IsArray() @ArrayNotEmpty() @ArrayMaxSize(100)`, nested message DTOs — **required** (no `prompt`/`messages` alternatives) | class-validator | `dtos/generate.input.ts:23-29` |
| 2 | messages resolved through the same util with only the `input` branch | `'input must hold messages with content or attachments'` / `INVALID_AGENT_INPUT` | `ai-generate.service.ts:68`; `resolve-run-agent-messages-or-throw.util.ts:52-62` |
| 3 | `responseFormat` + `scope` parsed by `generateJsonFieldsSchema` | `'Invalid input: ...'` / `INVALID_AGENT_INPUT` | `:69-72`; `parse-agent-input-or-throw.util.ts:20-31` (label defaults `'input'`) |
| 4 | output fields present for a JSON format | `'This agent has no output fields. Add at least one output field to its response format.'` / `INVALID_AGENT_INPUT` | `:76`; `assert-agent-response-format-has-output-fields-or-throw.util.ts:13-24` |
| 5 | calling application must have a default role | `AiException('ai.generate needs a default role on the application; declare one with defineApplicationRole()', RUN_AGENT_NOT_ALLOWED)` | `:80-93` (comment `:78-79`) |
| 6 | `runId` supplied but caller has neither member session nor application token | `AiException('runId needs a workspace member session or an application access token', INVALID_AGENT_INPUT)` | `:95-102`; `utils/resolve-own-agent-run-stream-channel-id-or-throw.util.ts:5-20`; `utils/resolve-agent-run-stream-owner-or-throw.util.ts:33-36` |
| 7 | `runId` already used by an existing turn | `AiException(\`Run ${runId} already exists; pass a new runId\`, INVALID_AGENT_INPUT)` | `:36-40`, `:220-227` (pre-check) and `:160-162` (unique-violation fallback via `isUniqueViolationError`) |

`modelId` and `instructions` are `@IsOptional() @IsString() @IsNotEmpty()` — `dtos/generate.input.ts:31-41`.
`runId` is `@IsOptional() @IsUUID()` — `:51-54`.

### 3.2 Run rows

`generate` runs **in-request**, with no conversation: `agentRunnerService.runInRequest` passes
`conversation: null, caller: null` — `agent-runner.service.ts:168-173`. Consequently the only rows
written at open time are the `agentTurn` (`threadId: null`, `status: 'running'`,
`createdBy: executionContext.turnCreatedBy`) — `agent-runner.service.ts:1280-1315` (writer
`agent-conversation-writer.service.ts:87-128`). No `agentChatThread` row and **no prompt
`agentMessage`/`agentMessagePart` rows** are created for a generate run. Usage still lands on the
turn through `recordUsage` (`agent-turn-recorder.service.ts:154-207`; its thread-total `UPDATE`
matches no row because `threadId` is `null`, `:162-163`).

`turnId` (hence `runId`) = `input.runId ?? randomUUID()` — `ai-generate.service.ts:140`;
`runInRequest` returns `runId: turnId` — `agent-runner.service.ts:182`, `:206`.

Inline spec — `ai-generate.service.ts:122-139`: `agentId: null`,
`inlineConfig.instructions: input.instructions ?? ''`, `modelId: input.modelId ??
AUTO_SELECT_WORKSPACE_DEFAULT_MODEL_ID`, `modelConfiguration: null`,
`scope: jsonFields.scope ?? null`, `applicationId: callerApplication?.id ??
workspace.workspaceCustomApplicationId` (comment `:129`),
`promptCacheKey: \`ai-generate:${callerApplication?.id ?? workspace.id}\`` (`:132`),
`title: 'Generate'` (`:134`), `baseSystemPrompt: AGENT_RUN_BASE_SYSTEM_PROMPT` (`:135`),
`instructions: null` (`:136`), `responseFormat` (`:137`), `capabilities: { canAskHumans: false }` (`:138`).

Stop parity: the work is wrapped in `agentRunStopService.runStoppable` **only** when a
`streamChannelId` was resolved — `:150-158` (comment `:150` "only a followed run has an id its caller
knows before it ends, so only it can be stopped").

Errors thrown inside the run are converted into an outcome rather than propagated —
`agent-runner.service.ts:192-203` (`status: 'FAILED'`, `error: error.message ?? String(error)`).

### 3.3 Text extraction — `readGeneratedOutputOrThrow`

`ai-generate.service.ts:167-170` with `isJsonResponse: responseFormat?.type === 'json'`;
implementation `utils/read-generated-output-or-throw.util.ts:14-43`:

- `outcome.status === 'FAILED'` → `{ text: null, object: null, error: outcome.error }` — `:21-23`.
- `status !== 'COMPLETED'` or result not a plain object →
  `AiException(\`A run without a conversation ended ${outcome.status} without a result\`, AGENT_EXECUTION_FAILED)` — `:25-30`.
- JSON response → `{ text: null, object: outcome.result, error: null }` — `:32-34`.
- Text response → requires `isString(outcome.result.response)`, else
  `AiException('A completed text run returned no text', AGENT_EXECUTION_FAILED)` — `:36-41`;
  returns `{ text: outcome.result.response, object: null, error: null }` — `:43`.

The non-JSON result object is built as `{ response: text }` in the first place —
`agent-run-turn.service.ts:297`.

### 3.4 `GenerateResultDTO` fields

`dtos/generate-result.dto.ts:10-27` implements `twenty-shared/src/application/generateType.ts:3-12`:

| Field | GraphQL type | Notes |
|---|---|---|
| `success` | `Boolean` (non-null) | `:11-12`; computed as `!isDefined(output.error)` — `ai-generate.service.ts:174` |
| `text` | `String`, nullable | `:14-15`; populated only for a text response format |
| `object` | `GraphQLJSON`, nullable | `:17-18`; populated only for `responseFormat.type === 'json'` |
| `error` | `String`, nullable | `:20-21` |
| `runId` | `UUIDScalarType` (non-null) | `:23-24`; `// the run's recorded turn, with its model, usage and credits` — `generateType.ts:8-9` |
| `usage` | `AiRunUsageDTO` (non-null) | `:26-27` |

### 3.5 `AiRunUsage` — names, types, units

- GraphQL object: `@ObjectType('AiRunUsage')` with `inputTokens: Int` and `outputTokens: Int` —
  `dtos/ai-run-usage.dto.ts:5-12`.
- Shared contract: `AiRunUsage = { inputTokens: number; outputTokens: number }` —
  `twenty-shared/src/application/aiRunUsageType.ts:1-4`.
- Produced by `AgentTurnRecorderService.findUsageOrThrow` — `agent-turn-recorder.service.ts:260-283`:
  selects only `['inputTokens','outputTokens']` from `agentTurn` where `id = turnId`, throws
  `AiException(\`Turn ${turnId} not found\`, AGENT_EXECUTION_FAILED)` when absent (`:272-277`),
  and returns each with `?? 0` (`:280-281`).
- **No unit conversion is applied on this path.** The values are raw token counts accumulated on the
  turn (`recordUsage` `:172-177`) and include the steps that finished before a failure
  (`generateType.ts:10-11`). Callers wanting credits use separate fields, both micro/integer-scaled:
  `convertDollarsToCreditsMicro(d) = Math.round(d * 1_000_000)` —
  `ai-billing/utils/convert-dollars-to-credits-micro.util.ts:3-4` (used at
  `agent-run-turn.service.ts:384`), and `toDisplayCredits(c) = c / 1_000_000` —
  `core-modules/usage/utils/to-display-credits.util.ts:3-4` (used only for streamed message metadata,
  `agent-turn-stream.service.ts:816-817`).
- Turn summary cost block: `{ totalCostInDollars, creditsUsedMicro }`, zeroed at start —
  `utils/build-started-agent-run-summary.util.ts:8`, `utils/build-agent-run-summary.util.ts:24`.
  `totalCostInDollars = calculateStepsCost(modelId, steps) + nativeWebSearchCallCount *
  NATIVE_WEB_SEARCH_COST_PER_CALL_DOLLARS` — `agent-run-turn.service.ts:368-371`.

---

## 4. `stopGenerate`

`ai-generate.service.ts:181-200` (`stop`), returning `Promise<void>`; the resolver returns the
constant `true` regardless — `agent-run.resolver.ts:117-124`.

### 4.1 State it checks

Nothing about the run's own state. It only derives the caller-scoped channel id:
`resolveOwnAgentRunStreamChannelIdOrThrow({ callerApplication, callerWorkspaceMemberId:
requestWorkspaceMemberId ?? null, runId })` — `ai-generate.service.ts:192-199`.
Owner resolution order — `utils/resolve-agent-run-stream-owner-or-throw.util.ts:18-31`:
`callerApplication` → `{ kind: 'application', applicationId, workspaceMemberId }`, else
`callerWorkspaceMemberId` → `{ kind: 'workspaceMember', workspaceMemberId }`, else throw
`AiException('runId needs a workspace member session or an application access token',
INVALID_AGENT_INPUT)` — `:33-36` (comment `:10`: an API key has neither, so its channels would be
shared by every key). Channel id = `v5(\`${serializeOwner(owner)}:${runId}\`,
AGENT_RUN_STREAM_CHANNEL_ID_NAMESPACE)` — `utils/build-agent-run-stream-channel-id.util.ts:21-31`,
with `APPLICATION_ONLY_CALLER = 'application'` (`:7`) and
`WORKSPACE_MEMBER_OWNER_PREFIX = 'workspaceMember'` (`:10`, comment `:9`).

### 4.2 What it writes / publishes

`AgentRunStopService.requestStop` — `ai-chat/services/agent-run-stop.service.ts:35-46`:

1. `SET agent-run-stop-request:${workspaceId}:${streamChannelId} = '1' EX 3600` — `:39-44`, key
   builder `:21-26`, TTL `:6`. Comment `:38`: "kept as well as published, since a caller can stop a
   run before the run starts listening".
2. `PUBLISH agent-run-stop:${workspaceId}:${streamChannelId} 'stop'` — `:45`, channel builder `:28-33`.

It does **not** touch `agentTurn` rows and does not publish a chat event. The turn is ended later by
the running worker: `runStoppable` subscribes first, then reads the key so "a stop is either kept or
heard" — `:57-71` — aborts the `AbortSignal` (`:59`, `:70`) and unsubscribes in `finally` (`:74-76`).
An aborted run surfaces as `FAILED` + `AGENT_RUN_STOPPED_ERROR` —
`agent-runner.service.ts:1204` (and `:672`). For a claimed conversation the abort reason is an
`AiException('The response was interrupted before it could finish.', STREAM_INTERRUPTED)` —
`ai-chat/services/agent-turn-stream.service.ts:211-222`, re-thrown at `:347-349`.

### 4.3 Already-finished run

Returns success — an idempotent no-op. `requestStop` writes a key nobody reads and publishes to a
channel with no subscriber; `stop` resolves and the resolver returns `true`.
The design intent is stated verbatim at `ai-generate.service.ts:180`:
`// answers the same whether or not the run exists or still runs, so it tells nothing about other callers' runs`.

### 4.4 Exact error for an unknown `runId`

**There is none for a runId that does not exist.** The only failure available to `stopGenerate` is the
ownership/principal error: `AiException('runId needs a workspace member session or an application
access token', AiExceptionCode.INVALID_AGENT_INPUT)` —
`resolve-agent-run-stream-owner-or-throw.util.ts:33-36` — plus the `@IsUUID()` shape rejection from
`dtos/stop-generate.input.ts:9-11`. An unknown, already-finished, or another caller's `runId` all
produce the same `true` (`ai-generate.service.ts:180-181`, `agent-run.resolver.ts:117-124`).

---

## 5. Provider seam (LLM call surface)

`generate`/`runAgent` never import a provider SDK directly. The seam is three layers deep:

1. **Model resolution** — `ai-agent-execution/services/agent-turn.service.ts:80-162`, all through
   `AiModelRegistryService` / `AiModelConfigService` / `WorkspaceAiDataPolicyService`:
   `getEffectiveAiDataPolicy(workspace)` — `:90-93`; `isContentRecordingAllowed(workspace)` —
   `:94-97`; `validateModelAvailabilityOrThrow({ modelId, aiDataPolicy })` — `:99-102`;
   `resolveModelForAgent({ modelId }, { ...workspace, effectiveAiDataPolicy: aiDataPolicy })` —
   `:104-107`; `getEffectiveModelConfig(registeredModel.modelId)` — `:108-110`;
   `getNativeModelCapabilities(registeredModel.sdkPackage)` — `:111-113`;
   `getReasoningProviderOptions(registeredModel, { shouldIncludeReasoningSummary })` — `:147-150`.
2. **The registered-model record** — `interface RegisteredAiModel` —
   `ai-models/services/ai-model-registry.service.ts:57-65`:
   `modelId: string; sdkPackage: AiSdkPackage; model: LanguageModel; supportsReasoning?: boolean;
   effort?: AiModelEffort; providerName?: string; modelsDevName?: string`.
   Registry surface used elsewhere: `getModel(modelId): RegisteredAiModel | undefined` — `:508`;
   `getAvailableModels(): RegisteredAiModel[]` — `:515`; `getModelConfig(modelId)` — `:521`;
   `findDefaultModelForTier` — `:572`; `getEffectiveModelConfig` — `:682`;
   `validateModelAvailabilityOrThrow` — `:772`; `getAdminFilteredModels` — `:821`.
   The ported seam to reproduce is `model: LanguageModel` (AI SDK v5 `LanguageModel` union) plus
   `sdkPackage`-driven provider options.
3. **The actual call** — `AgentStepLoopService.start(...)` returns `AgentStepLoop` —
   `services/agent-step-loop.service.ts:122-127`, i.e.
   `{ stream: ReturnType<typeof streamText<ToolSet, Context, AgentStepLoopOutput>>,
   getStopReason: () => StepDebitResult['stopReason'], getFinishedSteps: () => StepResult<ToolSet>[] }`,
   built from `streamText<ToolSet, Context, AgentStepLoopOutput>({ model: modelWithFileDelivery,
   instructions: [systemMessage, ...contextMessages], messages, tools, toolChoice, output, abortSignal,
   streamRetries, stopWhen, providerOptions, experimental_download, prepareStep, onChunk, onError,
   onToolExecutionEnd, onStepEnd, onAbort, repairToolCall })` — `:270-388`.
   Input record `AgentStepLoopInput` — `:92-120`. `AgentTurn = AgentStepLoop & { isContentRecordingAllowed,
   registeredModel, modelConfig, toolset }` — `agent-turn.service.ts:61-66`.
   The file-delivery wrapper around the model is
   `agentFilePartService.createFileDelivery({ model: registeredModel.model, modelConfig, modelId,
   workspaceId, operationType, spenders })` returning `{ model, prepareFileParts, downloadFiles }` —
   `agent-step-loop.service.ts:182-193`.
   The one non-streaming call is the follow-up structured-output request:
   `generateText({ instructions: STRUCTURED_OUTPUT_SYSTEM_PROMPT, model: registeredModel.model, prompt,
   output, abortSignal, providerOptions, ...telemetry })` — `agent-run-turn.service.ts:313-335`.
   Billing hooks on the seam: `decrementAndCheckAvailableCredits` (`agent-step-loop.service.ts:346`),
   `recordStepsUsage` (`:215-220`), `calculateAndBillUsage` (`agent-run-turn.service.ts:345-351`),
   `assertAiExecutionAllowed` (`agent-run-turn.service.ts:148-152`), `calculateStepsCost` (`:370`).

Streaming/UI seam: `AgentTurnStreamService.streamTurn` consumes `{ startTurn, completeTurn }` —
`ai-chat/services/agent-turn-stream.service.ts:97-116`; `AgentTurnStreamSource` =
`Pick<AgentTurn,'modelConfig'> & { parts: ReadableStream<TextStreamPart<ToolSet>>, getStreamError?,
pendingWrites? }` — `:72-77`; `AgentTurnCompletion` = `{ modelId, stopReason, isWaiting?, isAborted?,
usage? }` — `:88-95`; the assistant message id is deterministic
`uuidv5(claim?.streamId ?? turnId, ASSISTANT_MESSAGE_ID_NAMESPACE)` with namespace
`'0b9c2a3d-4e5f-4a1b-8c2d-3e4f5a6b7c8d'` — `:66`, `:402-406`. End event published per turn:
`credits-exhausted` when `stopReason === 'workspaceAllowance'`, else `message-persisted` (thread) or
`run-finished` (channel without a thread) — `:362-377`.
`AgentChatStreamingService` (the chat-side entry, not the `runAgent` API) queues
`STREAM_AGENT_CHAT_JOB_NAME` — `ai-chat/services/agent-chat-streaming.service.ts:332-359`, claims
threads via `streamClaimService.claimAndStartStream` (`:79-83`), retries only a latest turn in
`AgentTurnStatus.FAILED` (`:141-143`, `:160-180`) and otherwise raises
`AiException('There is no failed turn to retry on this thread', NO_FAILED_TURN_TO_RETRY)` — `:452-457`.

---

## 6. Exception model

`ai/ai.exception.ts`. `AiException extends CustomException<AiExceptionCode>` with constructor
`(message, code, { userFriendlyMessage? })`; when no descriptor is passed it is looked up per code —
`:153-163`. Base `CustomException` carries `code`, `userFriendlyMessage: MessageDescriptor`,
`statusCode?: number` — `src/utils/custom-exception.ts:19-40`. **There is no `subCode` field on
`AiException`.** GraphQL `extensions.subCode` is asserted only in
`ai/utils/__tests__/ai-graphql-api-exception-handler.util.spec.ts:34,58,72` and is not set by
`aiGraphqlApiExceptionHandler`; treat its origin as unverified (see §6.2).

Codes in play (`ai.exception.ts:8-54`): `AGENT_NOT_FOUND :9`, `AGENT_IS_INACTIVE :12`,
`AGENT_EXECUTION_FAILED :13`, `INVALID_AGENT_INPUT :14`, `WORKSPACE_NOT_FOUND :17`,
`MESSAGE_NOT_FOUND :35`, `INVALID_TOOL_CALL_OUTPUT :36`,
`RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED :42`, `RUN_AS_WORKSPACE_MEMBER_NOT_FOUND :43`,
`RUN_AGENT_NOT_ALLOWED :44`, `NO_FAILED_TURN_TO_RETRY :45`, `STREAM_INTERRUPTED :46`,
`THREAD_AWAITING_ANSWER :51`, `MODEL_NOT_ALLOWED_BY_DATA_POLICY :53`.

Default `userFriendlyMessage` (verbatim, `msg\`...\``) for these:
`Agent not found.` `:59`; `This agent is archived.` `:65`; `Agent execution failed.` `:67`;
`Invalid agent input.` `:69`; `Workspace not found.` `:75`; `Chat message not found.` `:111`;
`Invalid answer for this request.` `:113`; `This action is not available for your request.`
`:125` and `:129` (shared by both `RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED` and `RUN_AGENT_NOT_ALLOWED`);
`Workspace member not found.` `:127`; `There is no failed message to retry.` `:131`;
`The response was interrupted before it could finish.` `:133`;
`This conversation is waiting on an earlier request. Send your message once it is answered or done.`
`:143`; `No AI model meets this workspace's privacy settings.` `:147`.
Only one call site in this flow overrides it — `assert-agent-response-format-has-output-fields-or-throw.util.ts:21`.

### 6.2 GraphQL mapping — `ai/utils/ai-graphql-api-exception-handler.util.ts:15-74`

| GraphQL class | `AiExceptionCode`s | Evidence |
|---|---|---|
| `NotFoundError` | `AGENT_NOT_FOUND`, `THREAD_NOT_FOUND`, `RECORD_NOT_FOUND`, `WORKSPACE_NOT_FOUND`, `MESSAGE_NOT_FOUND`, `TOOL_CALL_NOT_FOUND`, `ROLE_NOT_FOUND`, `RUN_AS_WORKSPACE_MEMBER_NOT_FOUND`, `EVALUATION_MODEL_NOT_FOUND`, `CHAT_CHANNEL_NOT_FOUND` | `:18-28` |
| `UserInputError` | `CONTEXT_WINDOW_EXCEEDED`, `INVALID_AGENT_INPUT`, `INVALID_CHAT_THREAD_SNOOZE_TIME`, `INVALID_CHAT_MESSAGE_REACTION_EMOJI`, `INVALID_TOOL_CALL_OUTPUT`, `TOOL_CALL_NOT_PENDING`, `EVALUATION_QUESTION_UNSUPPORTED`, `INVALID_EVALUATION_REQUEST`, `CHAT_THREAD_ASSIGNEE_CANNOT_REPLY`, `CHAT_THREAD_NOT_IN_CHANNEL`, `CHAT_THREAD_CANNOT_LEAVE_CHANNEL`, `INVALID_CHAT_CHANNEL_*`, `CHAT_RECIPIENTS_CANNOT_REPLY` | `:29-45` |
| `ConflictError` | `AGENT_ALREADY_EXISTS`, `NO_FAILED_TURN_TO_RETRY`, `CHAT_CHANNELS_UNAVAILABLE`, `CHAT_UPGRADE_IN_PROGRESS`, `THREAD_AWAITING_ANSWER`, `CHAT_THREAD_ASSIGNEE_CANNOT_UNSUBSCRIBE`, `CHAT_CHANNEL_NOT_EMPTY`, `CHAT_CHANNEL_BUSY` | `:46-54` |
| `ForbiddenError` | `AGENT_IS_STANDARD`, `AGENT_IS_INACTIVE`, `ROLE_CANNOT_BE_ASSIGNED_TO_AGENTS`, `RUN_AS_WORKSPACE_MEMBER_NOT_ALLOWED`, `RUN_AGENT_NOT_ALLOWED`, `TOOL_CALL_RESOLUTION_FORBIDDEN`, `CHAT_CHANNEL_IS_STANDARD`, `MODEL_NOT_ALLOWED_BY_DATA_POLICY` | `:55-63` |
| `InternalServerError` | `AGENT_EXECUTION_FAILED`, `API_KEY_NOT_CONFIGURED`, `STREAM_INTERRUPTED` | `:64-67` |
| fall-through | non-`AiException` re-thrown unchanged (`:74`) — so the `NotFoundException` from `agent-run.service.ts:183` is *not* remapped | `:68-74` |

Non-`AiException` failures reachable from `runAgent`: `NotFoundException` —
`agent-run.service.ts:183-185`; `ApiKeyException` handled inside `getWaitingState` (mapped to `'GONE'`,
other errors re-thrown) — `:583-594`; `RUN_AS_WORKSPACE_MEMBER_NOT_FOUND` → `'GONE'` — `:611-619`.

---

## 7. Port-facing invariants (short list)

1. `runId === agentTurn.id`, and it is minted by the API call (`agent-run.service.ts:257`, `:283`).
2. `runAgent` never writes rows synchronously — the queue handoff is the boundary
   (`agent-runner.service.ts:144-153`).
3. Turn rows are created already `running`, before the model is called
   (`agent-run-conversation.service.ts:82-83`, `:119-127`).
4. `waitForCompletion` is tri-state: absent ⇒ wait; `false` ⇒ return `RUNNING`; `true` ⇒ wait
   (`agent-run.service.ts:291-304`).
5. A timed-out synchronous wait returns `RUNNING`, not an error (`agent-run.service.ts:303`).
6. `success === (status !== 'FAILED')` (`agent-run.service.ts:495`).
7. Step-loop limits: `MAX_STEPS = 300`, `AGENT_RUN_MAX_CONTINUATIONS = 50`, credit reasons
   `'workspaceAllowance' | 'userAllowance'`.
8. `AiRunUsage` = raw `inputTokens` / `outputTokens`, `?? 0`, never converted
   (`agent-turn-recorder.service.ts:279-282`).
9. `stopGenerate` is fire-and-forget Redis set+publish and always answers `true`
   (`agent-run-stop.service.ts:35-46`, `agent-run.resolver.ts:124`).
10. `generate` without an application default role is refused before any row exists
    (`ai-generate.service.ts:80-93`).
