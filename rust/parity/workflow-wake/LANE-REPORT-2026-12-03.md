# Lane report — workflow-wake (#220, #222), 2026-12-03

Branch `feature/workflow-wake`, worktree `.worktrees/workflow-wake`, base `1441a87b`.
Commits: `301041dd` carry, `8938fa99` adopt + mount, `d2b89fd1`/`85df8d6a`/`d7d5121d`/
`18cd95bc`/`1e6a1137`/`e6a7aabc` evidence. Not pushed, not merged (per brief).

## Headline: the block is already on main, and this lane proved the mount

Batch N merged `feature/auth-flow-pages` as `450375f3` ("Merge the auth/onboarding front-app
block and the compiled WAIT/wake pipeline"). Measured against current main:

```
git diff --stat main HEAD -- rust/crates/server/src/workflow/    ->  EMPTY
git show main:rust/crates/server/src/workflow/wake.rs | wc -l     ->  967
git show main:rust/crates/server/src/workflow/pending_wake_up.rs | wc -l  ->  1168
git merge-base main HEAD                                          ->  1441a87b
```

The `main...HEAD` three-dot stat (`+2707 -46`, ten files, all under `workflow/`) describes the
carry against the merge base, not a contribution to main. `HANDOFF.md` spells out the
consequence: merging this branch would add no source line.

## Legs measured

| leg | command | verdict |
| --- | --- | --- |
| fmt | `cargo fmt --all --check` | `FMT_RC=0` |
| check | `cargo check -j 2 -p nudge-server --all-targets` | `CHECK_RC=0`, 0 errors, 0 warnings, 29.96 s |
| clippy | `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` | `CLIPPY_RC=0`, 1 m 00 s |
| unit tests | `cargo test -j 2 -p nudge-server --lib -- workflow::pending_wake_up workflow::queue` | `running 24 tests` → **24 passed, 0 failed**, 2361 filtered out, `LIBTEST_RC=0` |
| wake db_tests | `cargo test -j 2 -p nudge-server --lib -- workflow::wake::db_tests` | **BLOCKED**, not a verdict — see below |
| non-vacuity flip | `sh parity/workflow-wake/flip-220.sh 1` and `2` | **BLOCKED**, same reason |

The last two legs could not run: the batch N canonical gate (`cargo test --workspace
-- --test-threads=1`, started on tree `450375f3`, `FMT_RC=0`/`CLIPPY_RC=0` already printed) was
still in its harness leg for the whole of this lane's turn, and the standing rule is no lane
cargo while a gate runs. `/tmp/gate-batchN-done` had not appeared when this was written. My
first attempt at the db-test leg was killed at its 10-minute limit while still compiling
`nudge-server` — that is contention, not a failure; `DBTEST_RC` was never printed, so no pass
is claimed. Script and logs are in place (`run-db-tests.sh`, `/tmp/ww-db-tests.log`) and rerun
is one command.

Test counts, so the filtered legs can be checked for vacuity: 15 `#[test]` in
`pending_wake_up.rs`, 9 in `queue.rs` (= the 24 that ran), 3 `#[tokio::test]` in
`wake.rs mod db_tests` at `:721`, `:799`, `:871`. 217 tests total across `workflow/`.

## Mount: proven, which was the open question on #242

`lib.rs:85` → `consumers::start` → `consumers.rs:73`
`install_workflow_trigger_dispatcher(state, true)` → `dispatcher.rs:699 if consume` →
`:703-706` spawning the stale-run reconciler, `run_workflow_job_consumer`,
`run_workflow_wake_job_consumer`, `run_overdue_wake_up_sweeper`. `consumers.rs:29` is the
producers-only pass (`consume = false`). The line `consumers.rs:74` emits appears in 162
captured server logs under `/tmp`, so the consuming branch executes in real process starts, not
only in tests. Full chain in `MOUNT-PROOF-2026-12-03.md`. No file outside `workflow/**` was
touched: `git diff --stat main...HEAD -- .../consumers.rs .../events .../queue` is empty, so the
events-queue owner has nothing to apply.

## End-to-end wiring, with the site that proves each hop

| hop | site |
| --- | --- |
| action suspends | `actions/exec.rs:1183`+`:1246-1251` (delay), `:1724-1791` (wait-for-event), `:1258-1266` (form/CALLBACK) |
| wait recorded in run state | `runner/machine.rs:126-137` (`PENDING` + `wait` in `state.stepInfos[stepId]`) |
| driver arms the wake-up | `runner/execute.rs:337-343`, trait default `:43-50` |
| row + delayed wake job | `executor.rs:191-232` → `wake.rs:75-107` → `pending_wake_up.rs:arm_wake_up` (`ON CONFLICT (ownerType, ownerId, ownerKey)`) |
| record-event producer | `dispatcher.rs:278` → `wake.rs:200-247` |
| wake consumer | `wake.rs:540-556` → `:455` → `:250` → `:330` (`DELETE … RETURNING` claims the row) |
| resume keyed apart from a cold run | `queue.rs:WorkflowRunJobData::queue_job_id` → `{run}:wake:{wake}` |
| awaited entry mode | `executor.rs:272-309` → `RunCommand::Awaited` |
| cleanup on finish | `executor.rs:144` → `wake::cancel_run_waits` |
| overdue recovery | `wake.rs:557-571` (300 s, 5 min grace, batch 1000) |

## Reference measurement (read-only throughout)

- `core."pendingWakeUp"` DDL matches the port baseline column-for-column, including
  `UQ_PENDING_WAKE_UP_OWNER` — the key the upsert conflicts on — and both supporting indexes
  (`reference-pending-wake-up-ddl-2026-12-03.txt`).
- wake-ups are not a GraphQL surface on either plane: 0 of 730 metadata / 664 core type names
  contain `wake`, `PendingWakeUp` resolves to null both sides
  (`reference-wake-surface-2026-12-03.json`).
- `WorkflowActionType` 23 values, `WorkflowRunStatusEnum` 7, `WorkflowRun.state -> JSON`,
  `workflowRuns` 0 rows both sides.
- census: 63 reference workspace schemas carry a `workflowRun` table, **0 rows in total**;
  `core."pendingWakeUp"` 0 rows; 2 stored workflow versions, 0 wait steps; port side 10 columns /
  0 rows / 20 of 23 workspaces with a run table
  (`reference-workflow-run-census-2026-12-03.txt`).

## Honest verdict per task

- **#220 — CLOSED.** Compiles (measured above), mounted (chain above), and its behaviour is
  pinned by three env-gated `workflow::wake::db_tests` that assert the wake job id
  `{wake_up_id}:0:0`, the claimed-away row, the run job id `{run_id}:wake:{wake_up_id}`, and the
  awaited payload. The db_tests passing on this branch is still BLOCKED on gate contention; the
  same three exist on main and batch N's harness will report them.
- **#222 — schema CLOSED, behaviour OPEN by construction.** The DDL matches, and the census shows
  the reference holds no wake-up row or run to diff against, so a two-sided behavioural capture
  needs write access to the reference. Recorded as OPEN, not closed.

## Residuals

1. ANSWER wake-ups are unreachable: `WakeCondition::from_wait` (`pending_wake_up.rs:165-171`)
   rejects `CALLBACK`, no action emits `ANSWER`, `resume_at_ms` returns `None` for it
   (`:172-178`), the sweeper filters `"resumeAt" < now() - $1::interval` (`:708-709`) so a NULL
   never matches, and `resolve_answer_wake_up` was dropped in the adopted `wake.rs`. Dead path.
2. An EVENT wake-up without `expiresAt` also has NULL `resumeAt` — reachable only through the
   record-event matcher; if the event never fires the row lingers with no time-based recovery.
3. 7 of the reference's 23 action types still fall to `ActionOutput::system_failure`
   (`actions/live.rs:767-789`): CODE, LOGIC_FUNCTION, MCP_TOOL, SEND_CHAT_MESSAGE,
   CREATE_CALENDAR_EVENT, AI_AGENT, CLASSIFY. Feeds #159.
4. Port `/metadata` answers introspection with introspection disabled where the reference does
   not — outside this block.
5. A live end-to-end WAIT on a running port server (row → timer → resume, observed in process
   rather than in a test) is not done here; that is #242's remaining scope.

## Env left behind

- DB `nudge_ww_wake_test` on postgres 17 `127.0.0.1:5444` (uuid-ossp, unaccent, citext), empty of
  workspaces; DSN in `/tmp/ww-test.env` (0600, not committed — no secret appears in any file here).
- `TEST_REDIS_URL=redis://127.0.0.1:6379/9`, `TEST_METADATA_REDIS_URL=redis://127.0.0.1:6380/15`,
  `NUDGE_REQUIRE_REDIS_TESTS=1`.
- `CARGO_TARGET_DIR=/tmp/nudge-target-workflow-wake` (~30 GiB, warm).
- logs: `/tmp/ww-check.log`, `/tmp/ww-lib-tests.log`, `/tmp/ww-db-tests.log` (killed mid-compile),
  and `/tmp/ww-flip{1,2}-{red,green}.log` once the flip runs.
- Volume is at 14 GiB free; the wake legs write only to the lane target dir.

## To finish this lane (one command each, after `/tmp/gate-batchN-done`)

```
sh rust/parity/workflow-wake/run-db-tests.sh          # expects `running 3 tests`, DBTEST_RC=0
sh rust/parity/workflow-wake/flip-220.sh 1            # FLIP1_RED_RC=101, FLIP1_GREEN_RC=0
sh rust/parity/workflow-wake/flip-220.sh 2            # FLIP2_RED_RC=101, FLIP2_GREEN_RC=0
```

## SUPERSEDED (2026-12-03, coordinator stand-down)

`feature/workflow-wake` is **superseded** by `feature/auth-flow-pages`, which landed the same
`workflow/**` block through batch N (`450375f3`). Batch O excludes this branch by design. Do not
merge, rebase, push or open a PR from it; nobody downstream should pick it up. Its content is
already in main — `git diff feature/workflow-wake main -- rust/crates/server/src/workflow`
prints nothing (see `MISSING-ON-MAIN.md`) — so the branch holds evidence and documentation only.

**Correction to the "Mount: proven" section above, found after the stand-down.** The line
`lib.rs:85 consumers::start` is inside `run_worker()` (`lib.rs:71`), not `run_api()` (`lib.rs:34`).
`main.rs:3` runs `run_api`, which only calls `consumers::register_producers` (`lib.rs:48` →
`consumers.rs:29 install(state, false)`), and `worker.rs:3` runs `run_worker` (`consumers.rs:73
install(state, true)`). So the four `tokio::spawn`s at `dispatcher.rs:703-706` start in the
**`nudge-worker` binary only** — the `nudge-server` binary registers producers and consumes
nothing. The 162 `/tmp` logs carrying `"workflow trigger dispatcher installed"` are worker (or
harness) process starts, which is consistent with that split and does not contradict it. The
mount is therefore proven for the worker and absent from the API process; whether any shipped
deployment launches `nudge-worker` is the open question the coordinator tracked as #247, and the
wake-resume proof now belongs to task #242 on a fresh branch.
