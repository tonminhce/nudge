# wf-stale-2 — stale workflow-run reconciliation (#248)

Lane evidence only. Nothing on this page is a gate result: the legs were run from
`.worktrees/wf-stale-2` against a throwaway database and a private redis, never through
`rust/tools/test-workspace.sh`, and port 3040 was never touched.

Reference path root, abbreviated `REF` below:
`/Users/tonminh-mac/Documents/GitHub/twenty-v2.61.0/packages/twenty-server/src/modules/workflow/workflow-runner`

## Ledger row → upstream evidence → port site

| # | Divergence closed | Upstream read (file:line) | Port site (file:line) | Pin |
|---|---|---|---|---|
| 1 | sweep partitioned over the ACTIVE universe | `workflow-run-queue/cron/jobs/workflow-handle-staled-runs.cron.job.ts:59-70`, `:140-153`, `:29-33` | `workflow/recovery.rs:602-615` (`partition_of_page`), `:617-697` (`sweep_staled_runs_once`), `:44-49` + `:51-60` (cache keys), `:62-71` (partition maths), `workflow/repository.rs:570-589` (`active_workspace_ids`) | `workflow::recovery::tests::the_sweep_partitions_the_universe_the_way_the_reference_cron_does`, `workflow::recovery::db_tests::the_sweep_only_reaches_the_workspaces_inside_its_partition` |
| 2 | four existence probes run before anything is enqueued | `workflow-handle-staled-runs.cron.job.ts:106-138`, probe SQL `:155-207` | `workflow/recovery.rs:198-213` (`WorkspaceRecoveryProbe::any_matched`), `:229-266` (`probe_workspace`), `:583-600` (`check_and_handle_workspace`), `workflow/repository.rs:407-431` / `:506-530` | `workflow::recovery::db_tests::a_workspace_without_any_matching_run_is_never_enqueued` |
| 3 | `NOT_STARTED` compared as text, `ENQUEUED` with `enqueuedAt < threshold OR enqueuedAt IS NULL` | `workflow-run-queue/utils/get-staled-runs-find-options.util.ts:9-29` (`:10` carries the dropped-2.61-command reason), `cron.job.ts:160` | `workflow/repository.rs:349-356` (`staled_runs_where`), used by `:375-405`, `:407-431`, `:433-465` | `workflow::recovery::db_tests::a_not_started_run_is_matched_through_the_text_status_comparison` |
| 4 | threshold is one hour, not 120 s | `workflow-run-queue/constants/staled-runs-threshold.ts:1` (`60 * 60 * 1000`) | `workflow/recovery.rs:31`, consumed at `:239` and by `workflow/dispatcher.rs:46` | `workflow::recovery::tests::the_recovery_cadence_and_thresholds_are_the_reference_constants`, `workflow::recovery::db_tests::the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one` |
| 5 | stuck classes: STUCK_RUNNING / STUCK_STOPPING thresholds, three handlers, monitor-only flag-and-recheck | `cron.job.ts:171-197`; `workspace-services/workflow-handle-staled-runs.workspace-service.ts:130-150` (stuck stopping), `:152-255` (flag + recheck + false positive), `:257-302` (outcome table); `utils/get-stuck-running-runs-find-options.util.ts:9-19`, `utils/get-stuck-stopping-runs-find-options.util.ts:9-19`, `constants/stuck-running-runs-threshold.ts:1`, `constants/stuck-stopping-runs-threshold.ts:1`, `utils/get-stuck-running-runs-monitor-cache-key.util.ts:1-2` | `workflow/recovery.rs:32-33` (thresholds), `:48-49` + `:55-60` (monitor key), `:128-180` (flag map read/write), `:269-303` (`compute_stuck_running_run_outcome`), `:400-465` (stuck stopping), `:467-581` (stuck running monitor), `workflow/repository.rs:467-472` (`stuck_runs_where`) + `:474-504` / `:506-530`; `persist_workflow_run_progress` stamps `updatedAt` at `workflow/repository.rs:782` | `workflow::recovery::tests::the_stuck_running_outcome_follows_the_reference_step_state_table`, `workflow::recovery::db_tests::a_stuck_stopping_run_is_finalized_as_stopped`, `workflow::recovery::db_tests::a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized` |
| 6 | retention job | `cron/jobs/workflow-clean-workflow-runs.cron.job.ts:31-35`, `:57-105`, `:107-124`, `:141-170`; `jobs/workflow-clean-workflow-runs.job.ts:42` (BATCH_SIZE 200), `:65-101` (old runs), `:103-148` (excess per workflow); `utils/get-runs-to-clean-find-options.util.ts:9-19`; `constants/runs-to-clean-threshold.ts:1`, `constants/number-of-workflow-runs-to-keep.ts:1` | `workflow/recovery.rs:34-35`, `:40`, `:42`, `:46-47` (keys), `:699-719` (`clean_workspace_runs_if_needed`), `:721-762` (`clean_workspace_runs`), `:764-829` (`sweep_run_retention_once`), `:857-873`; `workflow/repository.rs:591-633` (`has_workflow_runs_to_clean`), `:635-665` (`delete_old_workflow_runs`), `:667-702` (`delete_excess_workflow_runs`) | `workflow::recovery::db_tests::retention_removes_old_runs_then_the_excess_of_each_workflow`, cadence pins inside `the_recovery_cadence_and_thresholds_are_the_reference_constants` |
| 7 | universe made deterministic deliberately (row 7 of the brief) | `workspace-service.ts:304-338` (`collectRuns` offset paging, `order: { createdAt: 'ASC', id: 'ASC' }`, `take: QUERY_MAX_RECORDS`) | `workflow/repository.rs:570-589` (workspace universe), `:375-405` (run page), `:474-504` (stuck page); `provisioned_workspace_ids` at `:549-568` left as it was | `workflow::recovery::db_tests::the_sweep_universe_holds_active_workspaces_and_pages_without_repeats` |
| 8 | in-flight dedupe before re-enqueue | `workspace-service.ts:58-78`; `utils/build-in-flight-workflow-run-ids.util.ts:6-29` | `workflow/queue.rs:217` (`run_id_of_job_id`), `:227` (pure `in_flight_workflow_run_ids`), `:277-300` (`queued_job_ids*`, `in_flight_workflow_run_ids()`); `workflow/recovery.rs:182-196` (`in_flight_run_ids`), applied at `:333-337` and `:510` / `:525` / `:547` | `workflow::recovery::db_tests::a_run_with_a_live_queue_job_is_left_for_its_job` |
| 9 | claim re-applies the full staled predicate and stamps both columns | `workspace-service.ts:85-116` (`chunk(lostRuns, QUERY_MAX_RECORDS)`, update where = staled options + `In(batch)`, set `status` and `enqueuedAt`, return `['id','coreWorkflowId']`) | `workflow/repository.rs:433-465` (`claim_staled_workflow_runs`), called from `workflow/recovery.rs:338-345` | `workflow::recovery::db_tests::the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given` |

## Deliberate deviations from the reference

* Workspace universe and run pages use a keyset cursor (`WHERE ($n::uuid IS NULL OR id > $n)
  ORDER BY id ASC LIMIT`) instead of the reference's offset paging
  (`workspace-service.ts:328-331`). An existing cursor test in `workflow/repository.rs`
  depends on the id cursor, and offset paging over a mutating set is the behaviour the brief
  asked to make deterministic. Ordering is `id ASC`, not the reference's
  `createdAt ASC, id ASC`.
* `ORDER BY id ASC` is added inside the `delete_old_workflow_runs` subselect
  (`repository.rs:654`) and `ORDER BY rn ASC` inside `runs_to_delete` (`repository.rs:689`).
  The reference has `LIMIT` with no `ORDER BY` there
  (`workflow-clean-workflow-runs.job.ts:83`, `:128`), so its choice of rows is arbitrary;
  the port makes it stable so a partial delete is reproducible.
* The reference enqueues one queue job per workspace and does the four-part work inside the
  job consumer; the port runs the whole per-workspace path inline in the sweep
  (`recovery.rs:663-678`). No second queue hop exists in this port to carry it.
* The reference fans a batch of workspaces out with `Promise.allSettled`
  (`cron.job.ts:84-99`) and runs each workspace's four probes with `Promise.all`
  (`cron.job.ts:107-117`); the port awaits both levels sequentially under `cargo -j 2` so a
  lane leg cannot be timed out by its own concurrency.
* Port `WORKFLOW_RUN_RECOVERY_BATCH = 50` (`dispatcher.rs`) versus the reference
  `QUERY_MAX_RECORDS = 200` (`workspace-service.ts:94`, `:329`). A claim batch therefore
  covers one port page.
* `fail_workflow_run` (`repository.rs:324`) does not bump `updatedAt`; only
  `persist_workflow_run_progress` (`:782`) does, which is what the stuck predicates read.
* The gate and the predicate take their hour from different places: `probe_workspace` reads the
  constant directly (`recovery.rs:239`) while the scan and the claim use the `older_than_seconds`
  argument threaded from `sweep_staled_runs_once` (`recovery.rs:318`, `:341`, supplied at
  `dispatcher.rs:541`). They cannot disagree in production because `dispatcher.rs:46` aliases that
  same constant, and every lane test passes `WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS` as the
  argument. The reference reads `STALED_RUNS_THRESHOLD_MS` at both sites too
  (`cron.job.ts:157`, `utils/get-staled-runs-find-options.util.ts:13`), so a single source is the
  reference shape — recorded here because a future configurable threshold would have to be threaded
  into the probe as well, otherwise a workspace could pass the gate and match no rows, or fail the
  gate while rows are eligible.
* The three hour thresholds are one number in the reference (`constants/staled-runs-threshold.ts:1`,
  `constants/stuck-running-runs-threshold.ts:1`, `constants/stuck-stopping-runs-threshold.ts:1`, each
  `60 * 60 * 1000`) and three separate constants in the port (`recovery.rs:31-33`, pinned together by
  `the_recovery_cadence_and_thresholds_are_the_reference_constants`), so changing the class a sweep
  tolerates cannot silently move the other two.
* The flagged-runs leg of the probe swallows a redis failure: `recovery.rs:259-265` ends in
  `unwrap_or_default()`, so an unreachable cache reads as "nothing flagged" and the other three
  legs can still trigger the workspace. The reference lets the cache error reject that workspace
  and reports it (`cron.job.ts:84-99`), because for it the probes only decide whether to enqueue.
  Kept as-is deliberately — in the port the same call decides whether recovery runs at all, and a
  cache outage should not stop a stuck run from being finalised. Worth a second look if the
  flag map ever becomes load-bearing for correctness rather than for repeat warnings.
* `partition_of_page` (`recovery.rs:602-615`) applies the modulus to `global_index + local_index`,
  where `global_index` grows by `WORKFLOW_SWEEP_WORKSPACE_PAGE_SIZE` after each page
  (`recovery.rs:681`), so the port partitions the same positional set the reference filters with
  `index % NUMBER_OF_PARTITIONS === partition` over its one unpaginated list
  (`cron.job.ts:60-71`). Because the selection is positional rather than id-derived, a workspace
  provisioned or deactivated mid-walk shifts the indices of every later page in both implementations
  — the reference has the same property, so it is not a divergence, but it is why the partition
  counter is per-job cache state and not derived from the id.
* The in-flight set has one source in the port and two in the reference. The port reads the keys of
  its own job hash (`queue.rs:283-294`, `HKEYS` of `<prefix>:jobs`) and takes the part of each key
  before a `:` when it parses as a UUID (`queue.rs:217-225`). The reference unions
  `job.data.workflowRunId` with the first capture of `/^<uuid>-/i` on `job.id`
  (`utils/build-in-flight-workflow-run-ids.util.ts:14-25`) over whatever its driver reports as
  in-flight. The single port source covers both reference legs because a run job's id IS its run id
  (`queue.rs:131-133`, pinned at `queue.rs:785-793`) and a wake-bearing job's id is
  `<run>:wake:<wake_up_id>` (`queue.rs:135-140`, pinned at `queue.rs:796-808`), so the `:` split
  recovers the run and a run parked on a wake-up is protected from a second job the same way the
  reference's `data.workflowRunId` leg protects it. Two cosmetic differences: the separator is `:`
  not `-`, and `Uuid::parse_str` also accepts the 32-hex form the reference regex rejects. Neither
  is reachable from ids the port writes, so no pin distinguishes them.
* A refused enqueue terminalises the run: `handle_staled_runs_for_workspace` calls
  `fail_workflow_run` when `queue.enqueue` errors (`recovery.rs:357-376`). The reference has no
  such branch — the claim already stamped `ENQUEUED`/`enqueuedAt`, so a rejected
  `messageQueueService.add` (`workspace-service.ts:118-127`, no `catch`) rejects the job, the queue
  retries it, and the row only turns stale again an hour later. This is pre-existing port
  behaviour carried over from the old `dispatcher.rs` reconcile path, and `dispatcher.rs:2358`
  (`a_stale_run_with_a_refused_job_is_marked_failed`) pins it, so the lane kept the contract rather
  than changing a pinned behaviour as a side effect. Recorded as the row 9 residual.
* Row 5, second loop, tests the ORIGINAL flag map: `recovery.rs:547` reads `flagged.contains_key`
  because `workspace-service.ts:220` reads `flaggedRuns[workflowRunId]`, not the re-check result.
  The two forms only differ for a run that is simultaneously in `stuck_run_ids` and disproven in the
  same sweep, which needs the row to change status between the two queries — no pin distinguishes
  them on a single-threaded fixture, so this is fidelity to the reference text rather than a fix.
* Row 5 error tolerance is NOT ported. The lane propagates a failed `load_workflow_run` with `?`
  (`recovery.rs:517-519`, `:551-557`), so one unreadable run aborts that workspace's monitor leg and
  `write_flagged_stuck_running_runs` never runs — the flag map keeps its previous contents. The
  reference catches per run (`workspace-service.ts:209-215`, `:246-251`), retains a flagged run it
  could not re-check, drops a run whose outcome could not be computed, and writes the map anyway.
  Left open: matching it needs a per-run error channel through the repository leg, and no leg on a
  healthy database can tell the two apart.
* `detected_at` is taken once per sweep (`recovery.rs:542`); the reference stamps
  `new Date().toISOString()` for each run it flags (`workspace-service.ts:236`). Every run flagged
  by one port sweep therefore shares a timestamp.
* The reference compares the staled threshold as a bound `timestamptz`
  (`cron.job.ts:160`, `"enqueuedAt" < $3` with a JS `Date`); the port computes the cutoff in
  SQL with `make_interval(secs => $2::double precision)` (`repository.rs:353`). Same predicate
  shape, different place for the arithmetic.
* The two sweeps handle a failed workspace listing differently: the staled sweep warns and returns
  the work already done (`recovery.rs:638-647`), the retention sweep propagates
  (`recovery.rs:775-782`). Neither is observable from a pin on a healthy database; the asymmetry is
  inherited from the order the two legs were written in and is worth flattening if the integrator
  prefers one policy.

## Defects the lane's own leg tests caught

The first `workflow::recovery` run was 5 passed / 9 failed, and every failure was in code this
lane had just written, not in the pin:

* Both exists-probes decoded `SELECT 1` into `Option<i64>`. Postgres types that literal as
  INT4, so sqlx refused the row (`repository.rs:407-431`, `:506-530` now decode `Option<i32>`).
* `stuck_workflow_run_ids` numbered its keyset placeholder and `LIMIT` as `$4`/`$5` while only
  three binds preceded them, so Postgres tried to cast bigint to uuid (`repository.rs:474-504`).
* `make_interval` has no `days => bigint` or `days => double precision` overload — `days` is
  `int` only, while `secs` is `double precision`. Read from the live server at 5444:
  `select proargtypes::regtype[] from pg_proc where proname='make_interval'` returns
  `{integer,integer,integer,integer,integer,integer,"double precision"}` for
  (years, months, weeks, days, hours, mins, secs); `select pg_typeof(1)` returns `integer`;
  `select pg_typeof(extract(epoch from now())::bigint)` returns `bigint`. The two retention sites
  and the test helper now cast to `::int` and bind `i32`, and the `secs` sites bind `f64`
  (`repository.rs:608`, `:653`, `recovery.rs:1122-1149`), matching the sibling idiom at
  `workflow/core_list.rs:1054`.
* `a_run_with_a_live_queue_job_is_left_for_its_job` inserted one run id twice and hit
  `workflowRun_pkey`; the duplicate fixture write is gone (`recovery.rs` db_tests).

## Still open

* Two-sided behavioural capture against the live reference (`:3001`) is owed for every row, with
  the reason `reference_unreachable`: reference queue job names and payloads, the partition counter
  actually advancing in the workflow cache namespace, the flag map keys written by the monitor, and
  the retention delete counts. The reference app was unreachable for the whole lane
  (`curl` rc 7; re-checked `2026-12-04T01:18:59Z` → `http_code=000`, rc 7), so none of it was
  measured and no one-sided number stands in for it.
* Row 3's motivating condition — a workspace whose `workflowRun_status_enum` lacks the
  `NOT_STARTED` label — is not reproducible here: the fixture workspaces are provisioned from
  the current baseline, which carries the label. The text comparison is ported and pinned
  behaviourally; the missing-label case itself is unmeasured.
* Row 6's `SentryCronMonitor` decorators and the `MetricsKeys.WorkflowRunStuckRunning*`
  counters (`workspace-service.ts:202-205`, `:242-245`) have no port equivalent; the port
  emits `tracing::warn!` with the same content (`recovery.rs:527-534`, `:567-573`).
* Row 4's 120 s default in `dispatcher.rs` is now an alias of the hour constant; the live
  sweep interval on the reference deployment (cron `*/10 * * * *` at `cron.job.ts:29`) has not
  been compared against the port's tick loop.

## How the flip evidence is produced

`rust/tools/wfstale-flips.sh` is the prelude: it checks for `cargo python3 redis-cli createdb
dropdb df`, runs `rust/tools/wfstale-flips.py check`, then refuses to go further below
`WFSTALE_DISK_FLOOR_KIB` (default 8,000,000 KiB; the cycle behind `pins/DB-FLIPS-2026-12-04.md` set
3,000,000 because the batch gate in the main worktree held the rest of the volume), creates one
throwaway database on the existing postgres at port
5444, and starts its own private redis. The port scan begins at `WFSTALE_REDIS_PORT` (default 3049)
and walks up to ten ports, printing `REDIS_PORT_BUSY=<n>` for each live redis and
`REDIS_PORT_FOREIGN=<n> probe=…` for a listener that answers `redis-cli ping` with anything other than
`PONG` — an HTTP port replies `Error: Protocol error, got "H" as reply type byte`, which is a nonzero
exit and therefore read as "free" by an exit-code test, so `redis-server` then silently fails to bind
and every redis leg comes back `Multiplexed connection driver unexpectedly terminated- IoError`. The
scan refuses to run at all (`REDIS_PORT_FREE_FOUND=0`, exit 6) rather than adopting a redis it did not
start — 3047 and
3048 were measured occupied by another lane's pair at `2026-12-04T01:06:36Z`, and the shared `:6380`
is known to produce cross-claim reds. The `.py` driver holds the flip table and runs the legs: 21
flips, each a literal single-occurrence replacement across `recovery.rs` / `repository.rs`, mapped to
35 test legs. It exits before any build when an anchor does not match exactly once, refuses to flip
anything unless the unflipped `workflow::recovery` baseline exits 0, restores each file from the
bytes it read, proves the restore two ways (`cmp -s` against a side copy and `git diff --numstat`
against the committed tree), and re-runs the same legs from the restored state.

Markers, one set per flip: `ANCHOR_CHECK=ok flips=21 legs=35`, `DISK_AVAIL_KIB`, `DB_READY`,
`REDIS_READY`, `REDIS_PORT=<n> owner=lane`, `BASELINE_RC` / `BASELINE_COMPILE_ERRORS` /
`BASELINE_RESULT` / `BASELINE_FAILED`, `FLIP_APPLIED`, `FLIP_RED_RC[flip]` with
`FLIP_RED_RC_DISK_KIB`, `_COMPILE_ERRORS`, `_RESULT`, `_FAILED`, `_SELECTED` variants,
`CMP_RESTORED[flip]=clean`, `RESTORED_DIFF_LINES[flip]=0`, `ARM_RESTORED=<flip> yes`,
`FLIP_GREEN_RC[flip]` and its variants, `FINAL_RC` and its variants, `CLEAN_AFTER[<file>]`,
`DROP_LANE_DB`.
Alarms, any of which invalidates the run: `ANCHOR_ALARM` / `ANCHOR_GUARD_TRIPPED`,
`DISK_GUARD_TRIPPED` (also `=mid_run after=<flip>`), `BASELINE_NOT_GREEN`,
`NON_VACUITY_ALARM=<flip>` when a flip stayed green, `GREEN_ALARM=<flip>` when the restored tree
went red, `COMPILE_ALARM=<flip>` when a leg failed to build rather than failing an assertion,
`RESTORE_ALARM=<flip>` (also fired by a non-zero `cmp` or any diff line against the committed tree).

Artifacts kept here, so a ledger row can cite a file rather than a chat log:

* `pins/PURE-FLIPS-2026-12-04.md` — the DB-free legs (`p2`, `p4`, `p5`, `p6`, `d13`'s pure leg,
  `p-mount`), with `raw-pure-flip-markers.log` and `raw-pure-flip-legs.log` beside it.
* `pins/DB-FLIPS-2026-12-04.md` — all 21 anchors against a real database: anchor `file:line`, legs
  selected, the failing leg names per flip, `RED`/`GREEN`/`COMPILE`/`RESTORE` columns, and the panic
  site cargo printed inside each flip window. Verbatim driver output in
  `pins/raw-db-flip-markers.log`, full cycle (cargo included) in `pins/raw-db-flip-cycle.log`.
* `pins/DB-FLIPS-2026-12-04-post-merge.md` — the same 21 anchors re-measured after `375821ff` was folded
  in (`eda907dd`, run `03:26:22Z`–`03:57:21Z`, floor 8,000,000 KiB), with
  `pins/raw-db-flip-merge-markers.log` and `pins/raw-db-flip-merge-cycle.log`. Anchor lines and
  `RED`/`GREEN` values are identical to the pre-merge table; the cross-check is in that file.
* `pins/raw-base-pin-green.log` — the base-green snapshot the module ran from.

`NON_VACUITY_ALARM` is the marker worth reading: it fires when a flipped product line leaves every
listed leg green, i.e. the pin does not test what it claims. `d10-probe-gate-inverted` produced one in the first full cycle (`/tmp/wfstale-flips-full2.log`,
`02:13Z`–`02:43Z`) — the flip inverts the early return in `check_and_handle_workspace` (`recovery.rs:591`), and
the two legs it was mapped to call the repository probes directly, so they never reach that function.
The anchor was sound and the mapping was not; the fix was to point it at the legs whose call path goes
through it, which is what `pins/DB-FLIPS-2026-12-04.md` records.
