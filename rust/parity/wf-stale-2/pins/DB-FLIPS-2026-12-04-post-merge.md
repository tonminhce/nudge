# Flip proof after the batch-Y merge — the 21 stale-run recovery pins (`feature/wf-stale-2`, #248)

Source log: `raw-db-flip-merge-cycle.log` (markers extracted to `raw-db-flip-merge-markers.log`). The
cycle started at `2026-12-04T03:26:22Z` on the merge commit `eda907dd` (batch Y `375821ff` folded in) and
finished `2026-12-04T03:57:21Z` (last write to the cycle log); the only commit that landed mid-run is
`bf469d1f`, which is doc-only
(`git diff --numstat eda907dd..bf469d1f -- '*.rs'` lists 0 files), so every anchor `file:line` below
describes the pushed tip unchanged. Unlike `DB-FLIPS-2026-12-04.md`, this run cleared the brief's
8,000,000 KiB floor: `DISK_AVAIL_KIB=22470868`.
Driver: `rust/tools/wfstale-flips.sh` (lane-owned, never the
canonical gate; port 3040 is untouched, own `CARGO_TARGET_DIR`, own database, own redis).

```
ANCHOR_CHECK=ok flips=21 legs=35
DISK_AVAIL_KIB=22470868 floor=8000000 at=2026-12-04T03:26:22Z
DB_READY=1
REDIS_READY=1
REDIS_PORT=3049 owner=lane
ANCHOR_CHECK=ok flips=21 legs=35
BASELINE_RC=0
BASELINE_RESULT=test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 2578 filtered out; finished in 5.19s
FINAL_RC=0
FINAL_COMPILE_ERRORS=0
FINAL_RESULT=test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 2578 filtered out; finished in 5.20s
FINAL_FAILED=none
DROP_LANE_DB=db_name=nudge_wf_stale_2_89913 container=local
```
Counting note: the driver emits `FLIP_RED_RC[<flip>]` and `FLIP_GREEN_RC[<flip>]` twice per flip (once from the leg runner with its variants, once in the per-flip summary), so a marker log shows 42 red and 42 green lines for 21 flips. The leg count is the `legs=` in ANCHOR_CHECK.


Every `RED` line below is a cargo exit 101 carrying a named `... FAILED` leg with
`COMPILE_ERRORS=0`, so the red is an assertion diff and not a build break. `RESTORE` is the
pair `cmp -s` against the pre-flip copy plus `git diff --numstat` for the file; both must be
clean/zero before the GREEN leg is run. Panic sites are as cargo reported them inside that
flip window, i.e. against the flipped file — every anchor here preserves line count.

| flip | anchor site | legs selected | RED | red FAILED | COMPILE | RESTORE | GREEN |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `p1-sweep-partition-modulus` | `recovery.rs:623` | `the_sweep_only_reaches_the_workspaces_inside_its_partition` | 101 | `the_sweep_only_reaches_the_workspaces_inside_its_partition` | 0 | clean / 0 / yes | 0 |
| `p2-partition-modulus-pure` | `recovery.rs:70` | `the_sweep_partitions_the_universe_the_way_the_reference_cron_does` | 101 | `the_sweep_partitions_the_universe_the_way_the_reference_cron_does` | 0 | clean / 0 / yes | 0 |
| `p3-staled-threshold` | `repository.rs:395` | `the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one`, `a_workspace_without_any_matching_run_is_never_enqueued` | 101 | `the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one` | 0 | clean / 0 / yes | 0 |
| `p4-cache-key-name` | `recovery.rs:44` | `the_recovery_cache_keys_carry_the_reference_job_names` | 101 | `the_recovery_cache_keys_carry_the_reference_job_names` | 0 | clean / 0 / yes | 0 |
| `p5-outcome-status-guard` | `recovery.rs:270` | `the_stuck_running_outcome_follows_the_reference_step_state_table` | 101 | `the_stuck_running_outcome_follows_the_reference_step_state_table` | 0 | clean / 0 / yes | 0 |
| `p6-outcome-pending-branch` | `recovery.rs:293` | `the_stuck_running_outcome_follows_the_reference_step_state_table` | 101 | `the_stuck_running_outcome_follows_the_reference_step_state_table` | 0 | clean / 0 / yes | 0 |
| `d1-active-universe` | `repository.rs:578` | `the_sweep_universe_holds_active_workspaces_and_pages_without_repeats` | 101 | `the_sweep_universe_holds_active_workspaces_and_pages_without_repeats` | 0 | clean / 0 / yes | 0 |
| `d2-keyset-cursor` | `repository.rs:578` | `the_sweep_universe_holds_active_workspaces_and_pages_without_repeats` | 101 | `the_sweep_universe_holds_active_workspaces_and_pages_without_repeats` | 0 | clean / 0 / yes | 0 |
| `d3-staled-text-branch` | `repository.rs:351` | `a_not_started_run_is_matched_through_the_text_status_comparison`, `the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given` | 101 | `a_not_started_run_is_matched_through_the_text_status_comparison`, `the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given` | 0 | clean / 0 / yes | 0 |
| `d4-enqueued-comparator` | `repository.rs:353` | `the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one`, `the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given` | 101 | `the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given`, `the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one` | 0 | clean / 0 / yes | 0 |
| `d5-enqueued-null-leg` | `repository.rs:354` | `a_not_started_run_is_matched_through_the_text_status_comparison`, `the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one`, `an_enqueued_run_without_an_enqueue_time_is_matched` | 101 | `an_enqueued_run_without_an_enqueue_time_is_matched` | 0 | clean / 0 / yes | 0 |
| `d6-claim-predicate` | `repository.rs:450` | `the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given` | 101 | `the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given` | 0 | clean / 0 / yes | 0 |
| `d7-claim-enqueuedat-stamp` | `repository.rs:453` | `a_run_with_a_live_queue_job_is_left_for_its_job`, `the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given`, `an_enqueued_run_without_an_enqueue_time_is_matched` | 101 | `a_run_with_a_live_queue_job_is_left_for_its_job`, `an_enqueued_run_without_an_enqueue_time_is_matched`, `the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given` | 0 | clean / 0 / yes | 0 |
| `d8-stuck-updated-comparator` | `repository.rs:470` | `a_stuck_stopping_run_is_finalized_as_stopped`, `a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized` | 101 | `a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized`, `a_stuck_stopping_run_is_finalized_as_stopped` | 0 | clean / 0 / yes | 0 |
| `d9-retention-strict-count` | `repository.rs:632` | `retention_removes_old_runs_then_the_excess_of_each_workflow` | 101 | `retention_removes_old_runs_then_the_excess_of_each_workflow` | 0 | clean / 0 / yes | 0 |
| `d10-probe-gate-inverted` | `recovery.rs:591` | `a_workspace_without_any_matching_run_is_never_enqueued`, `the_sweep_only_reaches_the_workspaces_inside_its_partition`, `the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one`, `a_stuck_stopping_run_is_finalized_as_stopped` | 101 | `a_workspace_without_any_matching_run_is_never_enqueued`, `the_sweep_only_reaches_the_workspaces_inside_its_partition` | 0 | clean / 0 / yes | 0 |
| `d11-in-flight-dedupe` | `recovery.rs:336` | `a_run_with_a_live_queue_job_is_left_for_its_job` | 101 | `a_run_with_a_live_queue_job_is_left_for_its_job` | 0 | clean / 0 / yes | 0 |
| `d12-stuck-monitor-early-return` | `recovery.rs:506` | `a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized` | 101 | `a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized` | 0 | clean / 0 / yes | 0 |
| `d13-retention-threshold-days` | `recovery.rs:34` | `the_recovery_cadence_and_thresholds_are_the_reference_constants`, `retention_removes_old_runs_then_the_excess_of_each_workflow` | 101 | `the_recovery_cadence_and_thresholds_are_the_reference_constants` | 0 | clean / 0 / yes | 0 |
| `d14-probe-never-matches` | `repository.rs:425` | `the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one`, `the_sweep_only_reaches_the_workspaces_inside_its_partition`, `a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized` | 101 | `the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one`, `the_sweep_only_reaches_the_workspaces_inside_its_partition` | 0 | clean / 0 / yes | 0 |
| `d15-retention-exists-decode` | `repository.rs:605` | `retention_removes_old_runs_then_the_excess_of_each_workflow` | 101 | `retention_removes_old_runs_then_the_excess_of_each_workflow` | 0 | clean / 0 / yes | 0 |

## Panic sites behind each red

* `p1-sweep-partition-modulus` → `recovery.rs:1311`
* `p2-partition-modulus-pure` → `recovery.rs:909`
* `p3-staled-threshold` → `recovery.rs:1547`
* `p4-cache-key-name` → `recovery.rs:967`
* `p5-outcome-status-guard` → `recovery.rs:998`
* `p6-outcome-pending-branch` → `recovery.rs:1023`
* `d1-active-universe` → `recovery.rs:1913`
* `d2-keyset-cursor` → `recovery.rs:1941`
* `d3-staled-text-branch` → `recovery.rs:1474`, `recovery.rs:2136`
* `d4-enqueued-comparator` → `recovery.rs:2136`, `recovery.rs:1537`
* `d5-enqueued-null-leg` → `recovery.rs:1419`
* `d6-claim-predicate` → `recovery.rs:2136`
* `d7-claim-enqueuedat-stamp` → `recovery.rs:2069`, `recovery.rs:1442`, `recovery.rs:2155`
* `d8-stuck-updated-comparator` → `recovery.rs:1684`, `recovery.rs:1612`
* `d9-retention-strict-count` → `recovery.rs:1821`
* `d10-probe-gate-inverted` → `recovery.rs:1354`, `recovery.rs:1311`
* `d11-in-flight-dedupe` → `recovery.rs:2055`
* `d12-stuck-monitor-early-return` → `recovery.rs:1685`
* `d13-retention-threshold-days` → `recovery.rs:950`
* `d14-probe-never-matches` → `recovery.rs:1574`, `recovery.rs:1311`
* `d15-retention-exists-decode` → `recovery.rs:1793`

## Reproduce

```sh
cd .worktrees/wf-stale-2
CARGO_TARGET_DIR=/tmp/nudge-target-wf-stale-2 \
  WFSTALE_DISK_FLOOR_KIB=8000000 WFSTALE_REDIS_PORT=3049 \
  WFSTALE_FLIP_LOG=/tmp/wfstale-flips-merge.log bash rust/tools/wfstale-flips.sh
```

## Cross-check against the pre-merge cycle

`DB-FLIPS-2026-12-04.md` was produced on `d86afced` (before batch Y). Comparing the two tables
column-by-column: the `flip | anchor site` pairs are **identical** and the `RED | GREEN` pairs are
**identical** for all 21 flips — i.e. folding `375821ff` moved no anchor off its line and changed no
verdict. What differs is only the surrounding leg census: the filtered-out count in `BASELINE_RESULT`
went `2576` → `2578` because main added two `metadata::api` tests, which this filter never runs.

