# Ledger rows — workflow-wake (#220, #222)

Text for `rust/UI_PARITY.md` / `rust/FEATURE-PARITY.md`. This lane does not edit those
files. Every claim below names the file:line or the captured artifact that produced it;
rows without a two-sided capture are marked OPEN.

## #220 — the WAIT step suspends, is armed, and is resumed by a consumer  CLOSED

The block is on `main` via batch N's merge `450375f3`, and `feature/workflow-wake`
(`8938fa99`) carries byte-identical content — `git diff --stat main HEAD --
rust/crates/server/src/workflow/` is empty, `git show main:.../wake.rs | wc -l` = 967,
`.../pending_wake_up.rs` = 1168. Ten files, +2,707 against the `1441a87b` merge base, all
under `rust/crates/server/src/workflow/`.

The half that was already true from `feature/wf-actions`: a WAIT step run reaches
`PENDING` with a `wait` descriptor, and `ProgressWriter::arm_step_wait`
(`executor.rs:191-232`) turns that descriptor into a `core."pendingWakeUp"` row
(`pending_wake_up.rs:arm_wake_up`, `ON CONFLICT ("ownerType","ownerId","ownerKey")`).

The half the block adds — the queue has a consumer now:

| leg | evidence |
| --- | --- |
| wake job produced when a TIME/ANSWER wake-up is armed | `wake.rs:arm_step_wait` → `queue::WorkflowWakeQueue::enqueue`, due at `resumeAt` |
| event wake-ups produced on a record mutation | `dispatcher.rs:278` calls `wake::schedule_event_wake_ups` from `dispatch_record_events` |
| consumer claim → run job | `wake.rs:455 drain_workflow_wake_queue` → `:250 resolve_wake_job` → run job keyed `{run_id}:wake:{wake_up_id}` (`queue.rs:WorkflowRunJobData::queue_job_id`) |
| run resumes through the awaited entry mode | `executor.rs:272-309` selects `"awaited"` and sends `RunCommand::Awaited{step_id, output}` |
| driver feeds the output back to the machine | `runner/execute.rs:337-343` (`if output.wait.is_some() { writer.arm_step_wait(.. }`) plus the `Awaited` command arm |
| waits cancelled when the run finishes | `executor.rs:144` → `wake::cancel_run_waits` |
| stale wake-ups recovered | `wake.rs:557 run_overdue_wake_up_sweeper` (300 s period, 5 min grace, batch 1000) |

Mount point, entirely inside this lane's ownership:
`workflow/dispatcher.rs:685 install()` spawns `run_workflow_job_consumer`,
`run_workflow_wake_job_consumer` and `run_overdue_wake_up_sweeper` (:703-706). The
already-existing caller `crates/server/src/consumers.rs:29`/`:73` was not touched
(`git diff --stat main...HEAD -- .../consumers.rs .../events .../queue` → empty), so the
events-queue owner has nothing to apply. See `HANDOFF.md`.

Supersede the stale line in main's ledger:
"`#220` second half (the wake queue has no consumer)" — the consumer exists and is
spawned; two of the four entry points main counted as caller-less now have call sites
(`schedule_event_wake_ups` is imported at `dispatcher.rs:44` and called at
`dispatcher.rs:278`; `readable_event_record` is called at `wake.rs:348`).
`resolve_answer_wake_up` no longer exists at all: the adopted `wake.rs` (967 lines, was
614) dropped it along with the ANSWER-resolution path.

## #222 — the wake-up storage shape matches the reference  CLOSED for the schema, OPEN for behaviour

Reference DDL captured read-only from `twenty_ref` on
`reference-pending-wake-up-ddl-2026-12-03.txt`: `core."pendingWakeUp"` matches the port
baseline (`migrations/core/20260101000100_core_baseline.sql:1515`) column-for-column,
including `UQ_PENDING_WAKE_UP_OWNER` (`:2824`), the key the `ON CONFLICT` in
`arm_wake_up` targets, and both supporting indexes (`:3302`, `:3306`).

Wake-ups are **not** a GraphQL surface on either plane: scanning the live introspection
(`reference-wake-surface-2026-12-03.json`, `scan-reference-wake-surface.py`) finds zero
types matching `*wake*` among 730 metadata and 664 core type names, and
`PendingWakeUp` resolves to null on both. `workflowRuns` answers 0 rows on both sides, so
no wire shape for a suspended run could be captured either way —
`wait-contract-2026-12-03.json` records the port's own contract only.

OPEN: a two-sided behavioural capture of a suspended run is **not obtainable read-only**. The
reference census (`reference-workflow-run-census-2026-12-03.txt`) measured 63 workspace schemas
carrying a `workflowRun` table, **0 run rows in total**, 0 rows whose
`state.stepInfos[*].wait` is set, 0 rows in `core."pendingWakeUp"`, and 0 `DELAY`/`WAIT`/
`WAIT_FOR_EVENT`/`WAIT_FOR_ANSWER` steps among its 2 stored workflow versions. The live
reference has never executed a workflow, so there is nothing observed to compare against;
producing a reference row means creating and running a workflow there, which needs
authorization this lane does not have. Until that is done, #222's parity claim rests on the
DDL match, not on behaviour.

## Residuals this block leaves

- ANSWER condition is a dead path: no producer emits it (`grep` of the action builders
  finds only TIME and EVENT), and `pendingWakeUp` rows with `condition = 'ANSWER'` carry
  `resumeAt IS NULL`, so the overdue sweep's `WHERE "resumeAt" <= now()` never selects
  them. Removing `resolve_answer_wake_up` made the row unresolvable by anything.
- 7 of the reference's 23 `WorkflowActionType` values still fall through to
  `ActionOutput::system_failure` at `actions/live.rs:767-789`: `CODE`, `LOGIC_FUNCTION`,
  `MCP_TOOL`, `SEND_CHAT_MESSAGE`, `CREATE_CALENDAR_EVENT`, `AI_AGENT`, `CLASSIFY`.
  Feeds #159 (a); `CODE`/`LOGIC_FUNCTION` wait on the sandbox decision, `AI_AGENT` on the
  #203 seam, `MCP_TOOL` on the MCP client.
- Port `/metadata` answers introspection queries with introspection disabled where the
  reference does not — outside this block.

## Correction, applied by the coordinator on the merged tree (2026-12-03, main `4ae049a9`)

Two statements above are not what the artifacts hold; they are left in place as history and corrected here.

1. "zero types matching `*wake*` among 730 metadata and 664 core type names" — the substance is right (no
   type name contains `wake` on either plane) but the totals in `reference-wake-surface-2026-12-03.json` are
   `totalTypes` = 651 core and 718 metadata, and its `wakeRelatedTypes` lists are 16 and 25 names long
   (all `*WorkflowRun*` / `*GettingStarted*`-family, none a wake-up type).
2. "`wait-contract-2026-12-03.json` records the port's own contract only" — false. It has a `port` side and a
   `reference` side, 7 legs each. `wake-up-type-on-core`, `workflow-run-read` and `workflow-run-status-enum`
   are byte-identical; `core-wake-up-surface` (39,075 B vs 41,286 B), `wake-up-surface` (534 B vs 40,251 B),
   `workflow-action-type-enum` (537 B vs 668 B) and `workflow-run-shape` (1,871 B vs 1,914 B) DIFFER. Two of
   those four differ only because the port refuses `__schema`/`__type` with
   `GRAPHQL_VALIDATION_FAILED — GraphQL introspection has been disabled`, so statement 5 above now has a
   measured cost and is not merely "outside this block": it blocks 2 of the 7 legs. Recorded as ledger row
   #267.

Verified as written: the census (63 reference schemas with a `workflowRun` table, 0 rows, 0 `pendingWakeUp`
rows, 2 versions, 0 WAIT-family steps; port 20 of 23 schemas), and the 7 fall-through action types — counted
independently by enumerating the 23 `WorkflowActionType` variants and subtracting the 16 the `live.rs` match
names, which returns exactly `Code`, `LogicFunction`, `McpTool`, `SendChatMessage`, `CreateCalendarEvent`,
`AiAgent`, `Classify`.
