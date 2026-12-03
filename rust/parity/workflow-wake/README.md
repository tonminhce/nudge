# Workflow WAIT / wake-up pipeline

Lane `feature/workflow-wake` (tasks #220, #222). The block was carried from
`feature/auth-flow-pages` and is documented here because the source carries no comments.

## The lifecycle of a waiting step

1. **An action suspends.** Three builders answer `ActionOutput::suspended(wait)`:
   `delay_action_output` (`actions/exec.rs:1183`, the `resumeAt` is stamped at `:1246-1251`),
   `wait_for_event_action_output` (`actions/exec.rs:1724-1791`), and `form_action_output`
   (`actions/exec.rs:1258-1266`), whose wait carries `type: "CALLBACK"`.
   `ActionOutput::wait` is the field the rest of the pipeline keys on
   (`runner/machine.rs:69`).
2. **The run state records the wait.** `ActionOutput::step_info_patch` writes
   `status: PENDING` plus the `wait` object into `state.stepInfos[stepId]`
   (`runner/machine.rs:126-137`). A step is therefore *waiting* when its stepInfo is
   `PENDING` and carries a `wait` payload; a `PENDING` stepInfo **with an error** means the
   step is waiting on its own retry, not on a wake-up — that is the distinction
   `owner_state_of` encodes (`pending_wake_up.rs:493-538`).
3. **The driver arms the wake-up.** After the step write, `drive()` calls
   `writer.arm_step_wait(machine, step_id, output)` when `output.wait.is_some()`
   (`runner/execute.rs:337-343`). The trait method defaults to a no-op
   (`runner/execute.rs:43-50`) so every other writer stays untouched.
4. **`ProgressWriter::arm_step_wait`** (`executor.rs:191-232`) calls `wake::arm_step_wait`,
   then re-reads the run and, if it already reached a terminal status, cancels the step's
   wake-ups. Without that second half a run cancelled while its last step was suspending
   would leave a row that wakes a dead run.
5. **`wake::arm_step_wait`** (`wake.rs:75-107`) turns the wait JSON into a `WakeCondition`
   (`WakeCondition::from_wait` rejects the `CALLBACK` type — a form callback is not a stored
   condition), inserts one `core."pendingWakeUp"` row keyed by
   `(ownerType = WORKFLOW_STEP, ownerId = workflowRunId, ownerKey = stepId)`, and — only when
   the condition has a resolvable instant (`TIME.resumeAt`, or an `EVENT.expiresAt`) — puts a
   delayed job on the wake queue.
6. **The consumer resumes.** `run_workflow_wake_job_consumer` (`wake.rs:540-556`) ticks every
   `WORKFLOW_RUN_POLL_INTERVAL_MS` (200 ms, `executor.rs:29`) and drains up to
   `WORKFLOW_WAKE_CLAIMS_PER_TICK` (4, `wake.rs:54`) jobs. `resolve_wake_job` (`wake.rs:250`)
   reads the row, checks the owner state, then `resolve_waiting_step` (`wake.rs:330`) builds
   the outcome, **claims the row away with a `DELETE … RETURNING`** so a second job cannot
   resume the same step, and enqueues a `WorkflowRunJobData` carrying `awaitedStepOutput`
   (`wake.rs:330-451`).
7. **The run job keyed apart from a cold run.** A wake resume is queued under
   `{runId}:wake:{wakeUpId}` (`queue.rs` `WorkflowRunJobData::queue_job_id`) instead of the
   bare `runId`, so the resume job does not collide with the receipt of the run's original
   job. `execute_claimed_run` picks entry mode `awaited` when the job carries that field and
   runs `RunCommand::Awaited { step_id, output }` (`executor.rs:272-309`).
8. **Cleanup.** When a run finishes, `cancel_run_waits` deletes its remaining wake-ups
   (`executor.rs:144`). Event-driven wakes are scheduled from the record-event dispatch
   (`dispatcher.rs:278` → `wake.rs:200-247`). A sweeper re-queues rows whose `resumeAt` slipped
   more than `OVERDUE_GRACE_INTERVAL` behind (`dispatcher.rs:706`, `wake.rs`
   `run_overdue_wake_up_sweeper`, 300 s period).

## Storage

`core."pendingWakeUp"` (columns `workspaceId, id, ownerType, ownerId, ownerKey, condition,
eventName, resumeAt, createdAt, payload`). `condition` and `payload` are `jsonb`, `resumeAt` is
`timestamptz`. The unique key `(ownerType, ownerId, ownerKey)` is what the upsert in
`arm_wake_up` conflicts on; `(workspaceId, eventName)` and `(resumeAt)` are the two indexes the
event lookup and the overdue sweep rely on. The port's baseline migration and the live reference
agree on all of it — see `reference-pending-wake-up-ddl-2026-12-03.txt`.

The split follows the reference: the wake-up row is global (`core."pendingWakeUp"`, keyed by
`workspaceId`), while the run it belongs to lives in the workspace schema
(`"<schema>"."workflowRun"`, which is why `repository.rs` builds the table name from
`workflow_run_table(schema)`).

Wake-ups are **not** a GraphQL surface on either side: no type on the reference's `/metadata`
(730 types) or core `/graphql` (664 types) contains `wake`, and `PendingWakeUp` resolves to
nothing on both. `reference-wake-surface-2026-12-03.json`,
`wait-contract-2026-12-03.json`.

## Dispatch inventory that the wake path depends on

`WorkflowActionType` on the reference enum lists 23 values and the port's
`actions/action_type.rs:8-32` matches them name for name. The live dispatcher
(`actions/live.rs:767-789`) handles 16 of them; the rest fall to
`ActionOutput::system_failure` with `"{TYPE} action execution is not available in this build"`
(`actions/live.rs:785-788`, `actions/live.rs:43`). See `LEDGER-ROWS.md`.

## What was already on main before this block

`RunCommand::Awaited` and the `PENDING` stepInfo round-trip already existed
(`runner/execute.rs:62`, `runner/execute.rs:120`, pinned by `runner/tests.rs:803+`); main's
`delay_action_output` only stamped a `resumeAt` and no consumer ever read it. The block adds the
persisted wake-up row, the queue, the consumer, the event matcher, the sweeper, and the
`WAIT_FOR_EVENT` settings contract.
