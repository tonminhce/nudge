# Workflow stale-run recovery: the workspace universe and the reference sweep (2026-12-03)

Branch `feature/wf-recovery-universe`, worktree `.worktrees/wf-recovery`, started off main `2c2d3354`,
re-based onto `4996db01` before the legs ran, merged into main as `bbe79488` during batch P. Nothing here
is pushed. Every number below came from an instrument run on this tree; the rc markers are read from the
log the leg wrote, never from a wrapper exit status.

## The defect the slice addresses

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

Measured, in `rust/parity/core-workflows/FLIP-WF-RECOVERY-2026-12-03.txt`: `FLIP_LINES=1`,
`FLIP_RED_RC=101` with `assertion \`left == right\` failed ... 2248 single-row pages for 2247 rows matching
"databaseSchema" IS NOT NULL AND "activationStatus" IN ('CREATED', 'ACTIVE') in core.workspace of database
nudge_cw_test_main` (`left: 2248`, `right: 2247`, panic at `repository.rs:786`), then `ARM_RESTORED=0` with
`RESTORE_MD5` equal to the branch blob `ad47959ba8e487b1c9e19e612426bc1f`, then `FLIP_GREEN_RC=0`. Both
sides report `running 1 test`, and `git status --porcelain` in the worktree is empty after the leg.

## Legs

Run on the rebased tree (merge-base `4996db01`, main's tip at the time; main is `bd128537` after batch P,
whose other lanes changed source under this test — the legs have not been re-run on that tree because
cargo belongs to the gate while a chain is in flight), one leg at a time through the leg helper
(`/tmp/wf-leg.sh`, index `/tmp/wf-fix-legs.log`, one log per leg at `/tmp/wf-leg-<label>.log`). Every rc
below is read from the marker the leg wrote into that index, never from a wrapper exit status, and every
test leg carries a `MATCHED <marker>=<n>` line parsed from its own `running N tests` output.

| leg | rc | free KiB after | tests | database rows before → after |
|---|---|---|---|---|
| `FMT_RC` | 0 | 5,015,440 | `cargo fmt --all -- --check`, compiles nothing | — |
| `CLIPPY_RC` | 0 | 6,295,696 | `-j 2 -p nudge-server --lib --tests -- -D warnings`, 0 warning/error lines, `Finished dev profile in 1m 09s` | — |
| `TEST_RC_used_1` | 0 | 18,550,296 | `running 1 test`; `1 passed; 0 failed; 2401 filtered out; 23.74s` | `nudge_cw_test_main` 2197 → 2198 |
| `TEST_RC_used_2` | 0 | 20,586,356 | `running 1 test`; `1 passed; 0 failed; 7.71s` | 2198 → 2199 |
| `TEST_RC_workflow_used` | 0 | 19,632,164 | `running 269 tests`; `269 passed; 0 failed; 2133 filtered out; 90.73s` | 2199 → 2246 |
| `TEST_RC_fresh_1` | 0 | 18,977,936 | `running 1 test`; 2.88s | `nudge_cw_fresh` 338 → 339 |
| `TEST_RC_fresh_2` | 0 | 18,958,936 | `running 1 test`; 0.66s | 339 → 340 |
| `TEST_RC_203wf` | 0 | 18,925,940 | `running 1 test`; 0.93s | `nudge_cw_203_wf` 44 → 45 |
| `TEST_RC_wf_fresh_1` | 0 | 18,896,644 | `running 1 test`; 0.71s | no `core` schema → 1 |
| `TEST_RC_wf_fresh_2` | 0 | 18,882,804 | `running 1 test`; 0.47s | 1 → 2 |
| `FLIP_LEG` | 0 | 18,587,992 | red then green, both `running 1 test` | 2246 → 2248 |

Two of these rows are the point of the exercise. `nudge_cw_test_main` passed twice in a row at ~2,200
provisioned workspaces, more than double the literal `1_000` that used to cap the walk, and the row count
moved under the legs as they ran — the whole `workflow::` slice adds 47 provisioned workspaces in one
run, which is the accumulation that made the original guard un-runnable on a retained database. The
`nudge_cw_wf_fresh` pair shows the other direction: the first leg bootstrapped the schema through
`migrate_core` and passed with `universe = 1`, so the derived bound is not tuned to large counts either.

These are **lane legs, not gate evidence**: they run with
`CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` against `CARGO_TARGET_DIR=/tmp/nudge-target-core-workflows`,
a different artifact profile than the canonical harness, and they never run `bash
rust/tools/test-workspace.sh` (port 3040 belongs to the batch chain's harness — the mutex at
`rust/tools/test-workspace.sh:147` fires only after its build, so a lane's prebuilt binary can steal it).
Nothing was deleted to make room and no database was dropped by this lane.

The twice-on-a-retained-database requirement is proven with filtered `workflow::` legs run back to
back against the same already-used scratch databases (`nudge_cw_test_main` twice, `nudge_cw_wf_fresh`
twice), not with `bash rust/tools/test-workspace.sh`. That script cannot be used from a lane while the
batch chain may start: it claims port 3040 and the harness's own port check happens at
`rust/tools/test-workspace.sh:147`, after its build, so a prebuilt lane binary can steal the port from
the canonical gate. A single test leg needs no server: `workflow/test_support.rs:32-44` builds the state
in-process (`test_config(url)` then `AppState::connect`) and the file carries no HTTP client or port
reference.

### The vacuous-ok trap these legs must clear

`seeded_workflow_workspace` opens with `let redis_url = crate::test_support::test_redis_url()?;`
(`rust/crates/server/src/workflow/test_support.rs:33`), and `test_redis_url()` returns `None` both when
`TEST_REDIS_URL` is unset and when it is blank (`rust/crates/server/src/test_support.rs:4-10`, `:12-18`);
it panics only when `NUDGE_REQUIRE_REDIS_TESTS` is also set. A test that early-returns on that `None`
reports **ok**, so a filtered `workflow::` leg with the redis env missing prints a healthy-looking
`test result: ok` for work that never ran, and the ok-count does not reveal it. Every leg here therefore:

- exports `TEST_REDIS_URL=redis://127.0.0.1:6379/9` and
  `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15` (db index kept `<= 15`; above that ~62 suites fail
  as env noise) and refuses to start when either value is unset, blank, or over index 15;
- sets `NUDGE_REQUIRE_REDIS_TESTS=1` so a lost redis env becomes a panic instead of a silent skip;
- stamps `MATCHED <marker>=<n>` read from the log's own `running N tests` line, and writes
  `VACUOUS <marker> matched 0 tests, rc 0 is not a pass` when n is 0 — because
  `cargo test -p nudge-server --lib -- <filter>` exits 0 when the filter matches nothing;
- surfaces the first `test … ... ok|FAILED|ignored` lines beside each marker, so the log shows which test
  produced the verdict rather than only a count.

Database names were measured off `pg_database` rather than off a report: there is no `nudge_cw_wf` on the
5444 server (`select count(*) from pg_database where datname = 'nudge_cw_wf'` → `0`). The lane's scratch
set is `nudge_cw_test_main`, `nudge_cw_fresh`, `nudge_cw_203_wf`, `nudge_cw_203_rerun`,
`nudge_cw_gate_fresh`, `nudge_cw_wf_fresh`.

For the record, the same accumulation the test guards is visible at the server level: the 5444 instance
holds 164 databases, 161 of them `nudge%` and 83 named `nudge_workspace_test_<pid>` from past harness
runs — 35 GB of database bytes. That is what a retained test universe turns into across a batch chain.
This lane drops none of them.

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

The open tasks this investigation produced were written to `rust/parity/core-workflows/LEDGER-ROWS.md`
rather than straight into `rust/UI_PARITY.md`, because the batch chain appends its own block to that file
and stages a patch against it, so a hand-append made while the chain is in flight collides. Nine rows, none
claimed closed. `61a9e22d` spliced the block into `rust/UI_PARITY.md` on main from the branch tip
`d8f3bf78`, and batch P merged this branch as `bbe79488` keeping main's copy of that file, so the ledger now
exists once on main; later edits go to main's copy, with `LEDGER-ROWS.md` held byte-equal to it.
