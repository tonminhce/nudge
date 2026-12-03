# Ledger rows for the workflow section (2026-12-03, lane wf-recovery, #241)

Splice target: `rust/UI_PARITY.md` on main, after the subsection
`### Workflow action types, counted off the dispatcher on main` (main `2c2d3354` line 9272) and before
`### Ledger state written during the batch L gate` (line 9321). The lane does not edit `UI_PARITY.md`
while a batch chain is in flight: `/tmp/batchO3.sh:66-73` appends its own batch block to that file and
then runs `git apply --index /tmp/billing-ledger.patch` against it, so a lane insert shifts the staged
patch's context lines and the billing rows are lost silently.

---

### Stale workflow-run recovery: the sweep universe and the reference contract (2026-12-03, branch `feature/wf-recovery-universe`, tip `b882bf1e`)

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

Reproduction of the non-vacuity proof: `bash rust/parity/core-workflows/flip-wf-recovery.sh` flips one
character of the product predicate at `repository.rs:415` (`id > $2` to `id >= $2`), which stops the
cursor advancing, and restores byte-exact by `cmp`. Markers `FLIP_RED_RC` / `ARM_RESTORED` /
`FLIP_GREEN_RC`, contract in `rust/parity/core-workflows/WF-RECOVERY-UNIVERSE-2026-12-03.md`.

Lane legs on this tree (`/tmp/wf-fix-legs.log`, one log per leg under `/tmp/wf-leg-*.log`):
`FMT_RC=0`. These legs run with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` against
`CARGO_TARGET_DIR=/tmp/nudge-target-core-workflows`, so they are **lane legs, not gate evidence** — the
artifact profile differs from the canonical gate build. The clippy leg, the recovery-test legs, the
`workflow::` slice and the flip are held until the batch N gate releases the volume; the batch verdict
for this branch belongs to the batch P gate run.

OPEN rows, all measured against the upstream tree
(`/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-server/src/modules/workflow/workflow-runner/workflow-run-queue/`),
none of them closable by a port-side run alone:

1. **The sweep is not partitioned.** Reference runs a `*/10 * * * *` cron over 10 workspace partitions,
   one partition per tick, chosen by a cached counter
   (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:29`, `:31`, `:32`, `:41-54`, `:69`). The port
   sweeps **every** provisioned workspace every 60 s in pages of 500
   (`rust/crates/server/src/workflow/dispatcher.rs:50`, `:51`, `:626-681`). Cost per tick grows with the
   workspace count, which is exactly the accumulation this test guards.
2. **The port enqueues, the reference probes first.** The reference runs four existence probes per
   workspace and only enqueues a job on `workflowQueue` when at least one matches
   (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:7-39`, `jobs/workflow-handle-staled-runs.job.ts:12-30`).
   The port calls `reconcile_stale_runs` for every workspace unconditionally
   (`rust/crates/server/src/workflow/dispatcher.rs:659-674`).
3. **Two predicate branches are missing.** Reference: `"status"::text = 'NOT_STARTED' OR ("status" =
   'ENQUEUED' AND ("enqueuedAt" < $threshold OR "enqueuedAt" IS NULL))`
   (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:61`, mirrored in
   `utils/get-staled-runs-find-options.util.ts:11-30`). Port: `status = ENQUEUED AND "endedAt" IS NULL AND
   "enqueuedAt" < now() - make_interval(secs => $2)` (`rust/crates/server/src/workflow/repository.rs:387-394`)
   — no `NOT_STARTED` branch even though the constant exists (`workflow/runner/status.rs:6`), and the
   strict comparison drops rows with `enqueuedAt IS NULL`. A run in either of those states is never
   recovered.
4. **Threshold differs 30x.** `WORKFLOW_RUN_STALE_AFTER_SECONDS = 120`
   (`rust/crates/server/src/workflow/dispatcher.rs:48`) versus
   `STALED_RUNS_THRESHOLD_MS = 60 * 60 * 1000`
   (`constants/staled-runs-threshold.ts:1`). No capture exists of which one the reference's
   operator-visible behaviour depends on; needs a two-sided run before either side is called correct.
5. **The stuck classes are absent.** Reference separates `STUCK_RUNNING_RUNS_THRESHOLD_MS`
   (`constants/stuck-running-runs-threshold.ts:1`) and `STUCK_STOPPING_RUNS_THRESHOLD_MS`
   (`constants/stuck-stopping-runs-threshold.ts:1`), probes four classes before enqueuing
   (`cron/jobs/workflow-handle-staled-runs.cron.job.ts:7-18`) and its worker runs three handlers
   (`jobs/workflow-handle-staled-runs.job.ts:22-32`): staled → re-enqueue, stuck-stopping →
   `status = STOPPED` (`workspace-services/workflow-handle-staled-runs.workspace-service.ts:141`),
   stuck-running → re-checked then derived to `FAILED` or `COMPLETED` from the step states
   (`:195-199`, `:270-301`). `grep -rni stuck rust/crates` returns 0 hits: the port has one class,
   ENQUEUED-too-long → re-enqueue (`rust/crates/server/src/workflow/dispatcher.rs:563-579`).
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
