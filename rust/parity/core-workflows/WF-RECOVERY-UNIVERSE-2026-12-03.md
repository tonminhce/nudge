# Workflow stale-run recovery: the workspace universe and the reference sweep (2026-12-03)

Branch `feature/wf-recovery-universe`, worktree `.worktrees/wf-recovery`, base main `2c2d3354`.
Nothing here is pushed. Every number below came from an instrument run on this tree; the rc markers
are read from the log the leg wrote, never from a wrapper exit status.

## The defect that was closed

`workflow::repository::db_tests::only_a_stale_open_run_is_offered_for_recovery` walked
`provisioned_workspace_ids` (repository.rs:406) one row per page and then asserted
`assert!(pages < 1_000, "the workspace walk terminates on its own cursor")`. The bound was a literal
unrelated to the data, so the test passed only while the harness database held fewer than 1,000
provisioned workspaces. Rows in `core.workspace` matching the query predicate accumulate across every
run against a retained database:

```sql
select count(*) from core."workspace"
 where "databaseSchema" is not null
   and "activationStatus"::text in ('CREATED','ACTIVE')
```

Measured on `nudge_cw_test_main`: 2,193 provisioned rows when the red first appeared, 2,197 when this
fix's legs started — the same binary was green alone on a fresh database in 0.99 s and red alone on the
reused one. So the failure was the test's own state assumption, not the code under test.

## The fix

The ceiling is now derived from the universe the query itself reports (repository.rs:760-797):

- the full listing is taken with `limit = i64::MAX` and its length becomes `universe` (:760-763);
- the walk runs `while pages <= universe` (:772) and stops on its own empty page;
- `assert_eq!(pages, universe, ...)` (:786) replaces the magic-number guard and is strictly tighter —
  a walk that terminates early now fails too, which the old `assert!(pages < 1_000)` allowed;
- `assert_eq!(walked, all_workspaces, ...)` (:792) keeps its meaning;
- both failure messages name the detected cause: page count, row count, the predicate text
  `"databaseSchema" IS NOT NULL AND "activationStatus" IN ('CREATED', 'ACTIVE')`, and
  `current_database()` from the live connection (:764-767, :789-796).

No assertion was deleted and no bound was loosened. The alternative — freezing the universe with an
upper id bound — was measured and rejected: workspace ids are `Uuid::new_v4()`
(`crates/server/src/auth/workspace_membership.rs:96`), so a concurrent insert can land below any
captured maximum and an id ceiling excludes nothing.

## Non-vacuity

`bash rust/parity/core-workflows/flip-wf-recovery.sh` inserts one character into the product SQL
(repository.rs:415, `id > $2` to `id >= $2`), which makes the keyset cursor stop advancing. Expected:
the walk returns the same row per page, `pages` reaches `universe + 1`, and the red names pages, rows,
the predicate and the database. Restore is a byte-exact `cmp` of the snapshot, then green.

## Legs

Held at the time of writing: `/tmp/gate-batchN-done` does not exist yet, so no cargo leg of this
branch has run since the batch N gate took the volume. Markers to be filled by the leg helper
(`/tmp/wf-leg.sh`, index `/tmp/wf-fix-legs.log`, one log per leg at `/tmp/wf-leg-<label>.log`):
`FMT_RC`, `CLIPPY_RC`, `TEST_RC_used_1`, `TEST_RC_used_2`, `TEST_RC_workflow_used`,
`TEST_RC_fresh_1`, `TEST_RC_fresh_2`, `TEST_RC_mid`, `TEST_RC_203wf`, `TEST_RC_wf_fresh_1`,
`TEST_RC_wf_fresh_2`, `TEST_RC_flip_red`, `RESTORE_CMP_RC`, `TEST_RC_flip_green`. Each leg stamps its
own rc and the `running N tests` / `test result:` lines are grepped out of its log because
`cargo test -p nudge-server --lib -- <filter>` exits 0 when the filter matches nothing.

These are **lane legs, not gate evidence**: they run with
`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` against `CARGO_TARGET_DIR=/tmp/nudge-target-core-workflows`,
a different artifact profile than the canonical harness. Clippy is `-j 2 -p nudge-server --lib --tests
-- -D warnings`. Nothing is deleted to make room and no database is dropped by this lane.

The twice-on-a-retained-database requirement is proven with filtered `workflow::` legs run back to
back against the same already-used scratch databases (`nudge_cw_test_main` twice, `nudge_cw_wf_fresh`
twice), not with `bash rust/tools/test-workspace.sh`. That script cannot be used from a lane while the
batch chain may start: it claims port 3040 and the harness's own port check happens at
`rust/tools/test-workspace.sh:147`, after its build, so a prebuilt lane binary can steal the port from
the canonical gate.

## The reference sweep, counted off the upstream tree

Read from `/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-server/src/modules/workflow/workflow-runner/workflow-run-queue/`.
These are the rows the recovery test's guard was protecting, and the port is not at parity with them:

| aspect | reference | port today |
|---|---|---|
| cadence + enumeration | cron `*/10 * * * *` (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:29`) over `NUMBER_OF_PARTITIONS = 10` (`:32`), one partition per tick from a cached counter (`:67`, `:140-153`), and the list is `activationStatus: ACTIVE` ordered by id (`:61`, `:64`, `:68-70`) | in-process loop every 60 s over every `CREATED`-or-`ACTIVE` workspace, 500 per tick and 50 runs per page (`rust/crates/server/src/workflow/dispatcher.rs:50`, `:51`, `:49`, `:626-681`) |
| per-workspace work | batched existence probes first (`checkAndEnqueue` `:106-138`, probes `:155-208`), and a per-workspace job is enqueued on `workflowQueue` only when one matches (`:125`, `jobs/workflow-handle-staled-runs.job.ts:22-32`) | `reconcile_stale_runs` is called for every workspace on every tick (`dispatcher.rs:653-676`, call at `:661`) |
| stale predicate | `"status"::text = 'NOT_STARTED' OR ("status" = 'ENQUEUED' AND ("enqueuedAt" < $threshold OR "enqueuedAt" IS NULL))` (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:160`, `utils/get-staled-runs-find-options.util.ts:11-29`) | `status = ENQUEUED AND "endedAt" IS NULL AND "enqueuedAt" < now() - make_interval(secs => $2)` (`rust/crates/server/src/workflow/repository.rs:387-394`) |
| threshold | `STALED_RUNS_THRESHOLD_MS = 60 * 60 * 1000` (`constants/staled-runs-threshold.ts:1`) | `WORKFLOW_RUN_STALE_AFTER_SECONDS = 120` (`dispatcher.rs:48`) |
| other run classes | `STUCK_RUNNING_RUNS_THRESHOLD_MS` (`constants/stuck-running-runs-threshold.ts:1`), `STUCK_STOPPING_RUNS_THRESHOLD_MS` (`constants/stuck-stopping-runs-threshold.ts:1`) | no counterpart — `grep -rni stuck rust/crates` returns nothing |
| retention | `workflow-clean-workflow-runs` cron, `RUNS_TO_CLEAN_THRESHOLD_DAYS = 14`, `NUMBER_OF_WORKFLOW_RUNS_TO_KEEP = 1000` (`constants/runs-to-clean-threshold.ts:1`, `constants/number-of-workflow-runs-to-keep.ts:1`) | only a UI lower-bound flag `isRunCountLowerBound` over `RUNS_TO_KEEP = 1000` (`rust/crates/server/src/workflow/core_list.rs:24`, `:1104`); no deletion job |

`RUN_STATUS_NOT_STARTED` exists in the port (`rust/crates/server/src/workflow/runner/status.rs:6`, under
`#![allow(dead_code)]` at `:1`) but the recovery query never matches it, so a run left at `NOT_STARTED` is
invisible to the sweep. Upstream keeps that branch narrowly: its own comment says production no longer
creates `NOT_STARTED` runs and the text comparison exists for workspaces that ran the dropped 2.61 command
(`utils/get-staled-runs-find-options.util.ts:9-10`), so this is a legacy-row gap rather than a live-state
gap. The stuck-running side is monitoring only — the reference flags those runs in cache and logs what it
*would* have done, it does not finalize them
(`workspace-services/workflow-handle-staled-runs.workspace-service.ts:152-255`).

## Scratch databases, counted off the server on 5444

`count(*)` of `core.workspace` where `"databaseSchema" IS NOT NULL AND "activationStatus"::text IN
('CREATED','ACTIVE')` — the exact predicate the walk uses. This is the number `universe` must equal for
each leg.

| database | provisioned rows | role in the proof |
|---|---|---|
| `nudge_cw_test_main` | 2,197 | the red case: the retained DB where the literal `1_000` guard failed; two back-to-back recovery legs here are the twice-on-a-used-database case |
| `nudge_cw_fresh` | 338 | a migrated DB from an earlier harness run, used before the universe fix landed |
| `nudge_cw_203_wf` | 44 | the `#203` lane's DB — note the retained name is `nudge_cw_203_wf`, not `nudge_cw_wf` (that database does not exist) |
| `nudge_cw_203_rerun` | 1 | a single-workspace DB kept for cross-checking |
| `nudge_cw_gate_fresh` | 1 | a gate-created DB kept for cross-checking |
| `nudge_cw_wf_fresh` | no `core` schema yet | created empty by this lane; the first leg there also pays the `migrate_core` bootstrap (`query/runner/test_support.rs:97-99`), so leg 1 and leg 2 run against genuinely different row counts and must both be green |

None of these are dropped by this lane. The original red was measured at 2,193 rows; the count grows by
whatever each suite's fixtures leave behind, so a ceiling that merely exceeds today's count only defers
the same failure — which is why the bound is derived instead of raised.

## Why a second server on its own port is not available to a lane

The obvious isolation for `bash rust/tools/test-workspace.sh` (run the harness twice with your own
`NODE_PORT`) is blocked by a fixture literal, not by the script: `auth_config()` in
`rust/crates/server/src/metadata/api/handlers.rs:5837-5841` hardcodes `node_port: 3040` and
`server_url: "http://127.0.0.1:3040"`; only `redis_url` reads an env var
(`NUDGE_TEST_REDIS_URL`). That file belongs to the metadata/api plane, so this lane neither edits it nor
spins a second server — the retained-database property is proven at the test level instead.

## Ledger rows

The open tasks this investigation produced live in `rust/parity/core-workflows/LEDGER-ROWS.md`, not in
`rust/UI_PARITY.md`: the automated batch chain appends its own block to that file and then applies a
staged patch against it, so a concurrent hand-append would collide. Nine rows, none claimed closed.
