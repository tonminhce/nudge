# Ledger rows for the workflow section (2026-12-03, lane wf-recovery, #241)

Splice target: `rust/UI_PARITY.md`, as a subsection between `### Workflow action types, counted off the
dispatcher on main` and `### Ledger state written during the batch L gate`. The lane does not edit
`UI_PARITY.md` while a batch chain is in flight: the chain scripts append their own block to that file and
then run `git apply --index` against it (`/tmp/batchO3.sh:66-73` with `/tmp/billing-ledger.patch`), so a
lane insert shifts the staged patch's context lines and the batch's rows are lost silently.

Splice status: landed, and this file is no longer the copy that readers see. `61a9e22d` inserted the block
below into `rust/UI_PARITY.md` from this file at branch tip `d8f3bf78`; `bbe79488` then merged
`feature/wf-recovery-universe` with `-X ours` and `rust/UI_PARITY.md` restored to main's version, so main
carries one copy of these rows instead of two. After that merge changes go into main's copy directly — the
heading suffix recording the splice and the "not on main yet" provenance paragraph were replaced by a
landing note, and the block below was kept byte-equal to it.

---

### Stale workflow-run recovery: the sweep universe and the reference contract (2026-12-03, branch `feature/wf-recovery-universe`, source commit `b882bf1e`)

Provenance: the branch merged at `bbe79488`, so `workflow/repository.rs:760-797` carries the
universe-derived bound on main (`rust/crates/server/src/workflow/repository.rs`, md5
`ad47959ba8e487b1c9e19e612426bc1f`) and the block below is main's copy, not a lane insert. The legs
recorded here are lane legs, not gate evidence: they ran with `CARGO_INCREMENTAL=0
CARGO_PROFILE_DEV_DEBUG=0` against a lane-private target directory, and no canonical
`rust/tools/test-workspace.sh` leg has run on a tree containing this change — the batch P gate stopped at
its fmt leg on another lane's file, so the harness verdict for this tree is still outstanding. The nine
OPEN rows below are contract findings against the vendored upstream tree and stay open regardless.

What this slice changes, one file, test module only:
`rust/crates/server/src/workflow/repository.rs:760-797`.
`only_a_stale_open_run_is_offered_for_recovery` guarded its keyset walk with the literal
`assert!(pages < 1_000)` while the retained harness database held 2,193 rows matching the sweep's own
predicate (`"databaseSchema" IS NOT NULL AND "activationStatus"::text IN ('CREATED','ACTIVE')`;
2,197 when this branch's legs started). The ceiling is now derived from the universe the query reports
— `provisioned_workspace_ids(pool, None, i64::MAX)` at `:760`, `while pages <= universe` at `:772`,
`assert_eq!(pages, universe, ...)` at `:786`, `assert_eq!(walked, all_workspaces, ...)` at `:792` — and
both failure messages name the page count, the row count, the predicate text and `current_database()`.
The guard is tighter than the one it replaces: a walk that terminates early now fails too. No
assertion was deleted and no bound was relaxed. The rejected alternative is recorded so nobody retries
it: an upper **id** bound excludes nothing because workspace ids are `Uuid::new_v4()`
(`rust/crates/server/src/auth/workspace_membership.rs:96`), so a concurrent insert lands below any
captured maximum.

Reproduction of the non-vacuity proof: `bash rust/parity/core-workflows/flip-wf-recovery.sh` inserts one
character into the product predicate at `repository.rs:415` (`id > $2` to `id >= $2`), which stops the
cursor advancing, and restores byte-exact by `cmp`; the script exits `FLIP_NOT_APPLIED` rather than
reporting a false green. Markers `FLIP_RED_RC` / `ARM_RESTORED` /
`FLIP_GREEN_RC`, contract in `rust/parity/core-workflows/WF-RECOVERY-UNIVERSE-2026-12-03.md`.

Lane legs on this tree (`/tmp/wf-fix-legs.log`, one log per leg under `/tmp/wf-leg-*.log`), run after the
branch was rebased onto main `4996db01`: `FMT_RC=0`, `CLIPPY_RC=0`, `TEST_RC_used_1=0`, `TEST_RC_used_2=0`,
`TEST_RC_workflow_used=0` (269 tests), `TEST_RC_fresh_1=0`, `TEST_RC_fresh_2=0`, `TEST_RC_203wf=0`,
`TEST_RC_wf_fresh_1=0`, `TEST_RC_wf_fresh_2=0`, `FLIP_LEG=0` carrying `FLIP_RED_RC=101` then
`FLIP_GREEN_RC=0`. All of them run with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` against
`CARGO_TARGET_DIR=/tmp/nudge-target-core-workflows`, so they are **lane legs, not gate evidence** — the
artifact profile differs from the canonical gate build. The retained-database case passed twice at 2,197
and 2,198 provisioned rows, and the `workflow::` slice pushed that database to 2,246 in a single run, which
is the accumulation the fix now absorbs. The canonical `test-workspace.sh` leg for this branch belongs to
the batch P gate run.

Vacuity caveat for anyone re-running these legs: `seeded_workflow_workspace` bails with `?` on
`test_redis_url()` (`rust/crates/server/src/workflow/test_support.rs:33`), which returns `None` for an
unset **or blank** `TEST_REDIS_URL` unless `NUDGE_REQUIRE_REDIS_TESTS` is set
(`rust/crates/server/src/test_support.rs:4-18`). Without that env a filtered `workflow::` leg reports ok
for tests that never ran. The legs here set `NUDGE_REQUIRE_REDIS_TESTS=1` and stamp a
`MATCHED <marker>=<n>` line read from the log's own `running N tests`, so a 0-match leg is labelled
`VACUOUS` instead of passing.

OPEN rows, all measured against the upstream tree
(`/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-server/src/modules/workflow/workflow-runner/workflow-run-queue/`),
none of them closable by a port-side run alone:

1. **The sweep is not partitioned and enumerates a different universe.** Reference runs a `*/10 * * * *`
   cron (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:29`) over `NUMBER_OF_PARTITIONS = 10`
   (`:32`), one partition per tick taken from a cached counter (`:67`, `:140-153`), and its workspace
   list is `activationStatus: ACTIVE` only, ordered by `id ASC` (`:59-65`, `:68-70`). The port sweeps
   **every** workspace with `activationStatus IN ('CREATED','ACTIVE')` every 60 s in pages of 500
   (`rust/crates/server/src/workflow/dispatcher.rs:50` interval, `:51` 500 workspaces per tick, `:49` 50
   runs per page, `:626-681` the walk, `:636` the listing call) — so it also sweeps
   not-yet-active tenants and its per-tick cost grows with the workspace count, which is exactly the
   accumulation this test guards.
2. **The port enqueues, the reference probes first.** The reference batches its partition
   (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:74-84`), then runs four existence probes per
   workspace (`checkAndEnqueue` `:106-138`, probes `:155-208`) and enqueues a job on `workflowQueue` only
   when at least one matches (`:125`). The port calls `reconcile_stale_runs` for every workspace on every
   tick with no existence check first (walk `rust/crates/server/src/workflow/dispatcher.rs:653-676`, call
   at `:661`).
3. **Two predicate branches are missing.** Reference: `"status"::text = 'NOT_STARTED' OR ("status" =
   'ENQUEUED' AND ("enqueuedAt" < $threshold OR "enqueuedAt" IS NULL))`
   (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:160`, mirrored in
   `utils/get-staled-runs-find-options.util.ts:11-29`). Port: `status = ENQUEUED AND "endedAt" IS NULL AND
   "enqueuedAt" < now() - make_interval(secs => $2)` (`rust/crates/server/src/workflow/repository.rs:387-394`)
   — no `NOT_STARTED` branch even though the constant exists (`workflow/runner/status.rs:6`), and the
   strict comparison drops rows with `enqueuedAt IS NULL`. A run in either of those states is never
   recovered. The upstream comments scope how much this matters: `NOT_STARTED` is kept for "old rows and
   dev seeding" and is compared as text because workspaces that ran the dropped 2.61 command lack the enum
   value (`utils/get-staled-runs-find-options.util.ts:9-10`) — so the missing branch is a legacy-row gap,
   not a live-state gap, and no capture proves either side's reachability.
4. **Threshold differs 30x.** `WORKFLOW_RUN_STALE_AFTER_SECONDS = 120`
   (`rust/crates/server/src/workflow/dispatcher.rs:48`) versus
   `STALED_RUNS_THRESHOLD_MS = 60 * 60 * 1000`
   (`constants/staled-runs-threshold.ts:1`). No capture exists of which one the reference's
   operator-visible behaviour depends on; needs a two-sided run before either side is called correct.
5. **The stuck classes are absent.** Reference separates `STUCK_RUNNING_RUNS_THRESHOLD_MS`
   (`constants/stuck-running-runs-threshold.ts:1`) and `STUCK_STOPPING_RUNS_THRESHOLD_MS`
   (`constants/stuck-stopping-runs-threshold.ts:1`), both also `60 * 60 * 1000`, probes four classes
   before enqueuing (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:107-119`, methods `:155-208`) and
   its worker runs three handlers (`jobs/workflow-handle-staled-runs.job.ts:22-32`): staled → re-enqueue,
   stuck-stopping → `status = STOPPED` (`workspace-services/workflow-handle-staled-runs.workspace-service.ts:141`),
   stuck-running → flagged in cache and re-checked on every sweep, with the outcome derived from the step
   states (`:155-254`, `:257-302`) and a false-positive log when the run self-recovers (`:198-200`).
   `grep -rni stuck rust/crates` returns 0 hits: the port has one class, ENQUEUED-too-long → re-enqueue
   (`reconcile_stale_runs` at `rust/crates/server/src/workflow/dispatcher.rs:539`, claim at `:573`).
6. **No retention job.** Reference has a `workflow-clean-workflow-runs` cron with
   `RUNS_TO_CLEAN_THRESHOLD_DAYS = 14` (`constants/runs-to-clean-threshold.ts:1`) and
   `NUMBER_OF_WORKFLOW_RUNS_TO_KEEP = 1000` (`constants/number-of-workflow-runs-to-keep.ts:1`), itself
   partitioned 10 ways (`cron/jobs/workflow-clean-workflow-runs.cron.job.ts:34`). The port's only
   counterpart is the UI lower-bound flag `isRunCountLowerBound` over `RUNS_TO_KEEP = 1000`
   (`rust/crates/server/src/workflow/core_list.rs:24`, `:1104`) — nothing deletes or archives runs.
7. **Residual of this slice's own fix.** `assert_eq!(pages, universe)` compares a listing at `:760` with a
   walk at `:772`, so a writer that provisions a workspace between the two makes the test red. Within the
   canonical harness that cannot happen (`--test-threads=1`, one process, `DB_TEST_LOCK`), but rows grew
   2,193 → 2,197 across this lane's own runs because several lanes share `nudge_cw_test_main`. A fully
   deterministic universe needs the sweep predicate scoped to a marker the fixture sets, which would
   change the SQL `dispatcher.rs:636` depends on — deliberately not done here.
8. **No in-flight dedupe.** Before touching anything, the reference reads the live queue
   (`messageQueueService.getInFlightJobs<RunWorkflowJobData>()` → `buildInFlightWorkflowRunIds`) and
   skips every staled run that still has an in-flight job
   (`workspace-services/workflow-handle-staled-runs.workspace-service.ts:69-74`, helper in
   `utils/build-in-flight-workflow-run-ids.util.ts`). `grep -rni -E 'in_flight|inflight' rust/crates/server/src/workflow`
   returns 0 hits, so a port run whose job is merely slow — not lost — is enqueued a second time. That
   is a duplicate-execution path, and it is invisible to the harness unless a test asserts on it.
9. **The claim is weaker than the reference's.** The reference claims each lost run with a conditional
   update that re-applies the full staled predicate plus the id batch
   (`...workspace-service.ts:95-105`, and its own comment at `:85`: "a run goes to the sweep whose
   conditional update claims it first"), setting both `status` and `enqueuedAt`. The port's claim is
   `UPDATE {table} SET "enqueuedAt" = now() WHERE id = $1 AND "endedAt" IS NULL`
   (`rust/crates/server/src/workflow/repository.rs:353-355`) — no status re-check, so two overlapping
   sweeps (or a sweep and a completing worker) can both claim the same run and enqueue it twice.
