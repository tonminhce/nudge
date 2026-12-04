# #248 / #301 flip-proof for the DB-free pins

Generated from `/tmp/wfstale-pure-flips.log` at HEAD `79a6c9b4` (`79a6c9b4e13cc16f8b2b2b5f7133d7aab41b1582`), run finished PURE_FLIP_DONE=1 at=2026-12-04T01:57:59Z DISK_AFTER_KIB=6182244.
Nothing in this table is typed by hand: every rc comes from a marker line written by the runner, and the anchors come from `rust/tools/wfstale-flips.py` itself.

## What the run is

`/tmp/wfstale-pure-flips.py` reuses the driver's own anchor table (it execs `wfstale-flips.py` up to `bodies = {` and pulls `flips`/`tests`), filters it to legs under `workflow::recovery::tests::` (pure, no DB, no port), then per flip: exact-match-once anchor check, write the flipped file, run the filtered leg, restore from the side copy, prove the restore with `cmp -s` plus `git diff --numstat` = 0 lines, re-run the leg. `p-mount` is not in the driver table and is handled separately because its anchor is the spawn line in `dispatcher.rs`.

## Flip table

| leg | anchor site | red rc | red FAILED | red compile errors | restore | green rc |
|---|---|---|---|---|---|---|
| `p2-partition-modulus-pure` | `recovery.rs` `recovery.rs:70` | `101` | `the_sweep_partitions_the_universe_the_way_the_reference_cron_does` | `0` | `p2-partition-modulus-pure=yes` | `0` |
| `p4-cache-key-name` | `recovery.rs` `recovery.rs:44` | `101` | `the_recovery_cache_keys_carry_the_reference_job_names` | `0` | `p4-cache-key-name=yes` | `0` |
| `p5-outcome-status-guard` | `recovery.rs` `recovery.rs:270` | `101` | `the_stuck_running_outcome_follows_the_reference_step_state_table` | `0` | `p5-outcome-status-guard=yes` | `0` |
| `p6-outcome-pending-branch` | `recovery.rs` `recovery.rs:293` | `101` | `the_stuck_running_outcome_follows_the_reference_step_state_table` | `0` | `p6-outcome-pending-branch=yes` | `0` |
| `d13-retention-threshold-days` | `recovery.rs` `recovery.rs:34` | `101` | `the_recovery_cadence_and_thresholds_are_the_reference_constants` | `0` | `d13-retention-threshold-days=yes` | `0` |
| `p-mount` | `recovery.rs` `dispatcher.rs:575` | `101` | `the_consume_mount_spawns_both_recovery_loops` | `0` | `cmp clean (no ARM line emitted for p-mount)` | `0` |

`ARM_RESTORED=yes` means `CMP_RESTORED=clean` **and** `RESTORED_DIFF_LINES=0` for that flip, so the green leg ran on byte-identical source. `CLEAN_AFTER='yes'` at the end of the run and `git status --porcelain` empty after it confirm nothing was left flipped.

## Independent base-green snapshot

Before any flip, the same five pins were run green on the unmutated tree (`raw-base-pin-green.log`): `PIN_TEST_RC=0`, `test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 2579 filtered out`, 40.30s, head `eb47d712`. That is the leg a red flip is compared against, so a `101` here is an assertion failure on a test that was green minutes earlier on the same source.

## Raw markers

```
HEAD=8a6d5bd2
PURE_FLIPS=p2-partition-modulus-pure,p4-cache-key-name,p5-outcome-status-guard,p6-outcome-pending-branch
PARTIAL_FLIPS=d13-retention-threshold-days
DISK_BEFORE_KIB=6190060 floor=3000000
FLIP_APPLIED=p2-partition-modulus-pure legs=1
FLIP_RED_RC[p2-partition-modulus-pure]=101
FLIP_RED_RESULT[p2-partition-modulus-pure]=test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_RED_FAILED[p2-partition-modulus-pure]=workflow::recovery::tests::the_sweep_partitions_the_universe_the_way_the_reference_cron_does
FLIP_RED_COMPILE_ERRORS[p2-partition-modulus-pure]=0
CMP_RESTORED[p2-partition-modulus-pure]=clean
RESTORED_DIFF_LINES[p2-partition-modulus-pure]=0
ARM_RESTORED=p2-partition-modulus-pure=yes
FLIP_GREEN_RC[p2-partition-modulus-pure]=0
FLIP_GREEN_RESULT[p2-partition-modulus-pure]=test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_GREEN_COMPILE_ERRORS[p2-partition-modulus-pure]=0
SELECTED[p2-partition-modulus-pure]=the_sweep_partitions_the_universe_the_way_the_reference_cron_does
FLIP_APPLIED=p4-cache-key-name legs=1
FLIP_RED_RC[p4-cache-key-name]=101
FLIP_RED_RESULT[p4-cache-key-name]=test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_RED_FAILED[p4-cache-key-name]=workflow::recovery::tests::the_recovery_cache_keys_carry_the_reference_job_names
FLIP_RED_COMPILE_ERRORS[p4-cache-key-name]=0
CMP_RESTORED[p4-cache-key-name]=clean
RESTORED_DIFF_LINES[p4-cache-key-name]=0
ARM_RESTORED=p4-cache-key-name=yes
FLIP_GREEN_RC[p4-cache-key-name]=0
FLIP_GREEN_RESULT[p4-cache-key-name]=test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_GREEN_COMPILE_ERRORS[p4-cache-key-name]=0
SELECTED[p4-cache-key-name]=the_recovery_cache_keys_carry_the_reference_job_names
FLIP_APPLIED=p5-outcome-status-guard legs=1
FLIP_RED_RC[p5-outcome-status-guard]=101
FLIP_RED_RESULT[p5-outcome-status-guard]=test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_RED_FAILED[p5-outcome-status-guard]=workflow::recovery::tests::the_stuck_running_outcome_follows_the_reference_step_state_table
FLIP_RED_COMPILE_ERRORS[p5-outcome-status-guard]=0
CMP_RESTORED[p5-outcome-status-guard]=clean
RESTORED_DIFF_LINES[p5-outcome-status-guard]=0
ARM_RESTORED=p5-outcome-status-guard=yes
FLIP_GREEN_RC[p5-outcome-status-guard]=0
FLIP_GREEN_RESULT[p5-outcome-status-guard]=test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_GREEN_COMPILE_ERRORS[p5-outcome-status-guard]=0
SELECTED[p5-outcome-status-guard]=the_stuck_running_outcome_follows_the_reference_step_state_table
FLIP_APPLIED=p6-outcome-pending-branch legs=1
FLIP_RED_RC[p6-outcome-pending-branch]=101
FLIP_RED_RESULT[p6-outcome-pending-branch]=test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_RED_FAILED[p6-outcome-pending-branch]=workflow::recovery::tests::the_stuck_running_outcome_follows_the_reference_step_state_table
FLIP_RED_COMPILE_ERRORS[p6-outcome-pending-branch]=0
CMP_RESTORED[p6-outcome-pending-branch]=clean
RESTORED_DIFF_LINES[p6-outcome-pending-branch]=0
ARM_RESTORED=p6-outcome-pending-branch=yes
FLIP_GREEN_RC[p6-outcome-pending-branch]=0
FLIP_GREEN_RESULT[p6-outcome-pending-branch]=test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_GREEN_COMPILE_ERRORS[p6-outcome-pending-branch]=0
SELECTED[p6-outcome-pending-branch]=the_stuck_running_outcome_follows_the_reference_step_state_table
FLIP_APPLIED=d13-retention-threshold-days legs=1
FLIP_RED_RC[d13-retention-threshold-days]=101
FLIP_RED_RESULT[d13-retention-threshold-days]=test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_RED_FAILED[d13-retention-threshold-days]=workflow::recovery::tests::the_recovery_cadence_and_thresholds_are_the_reference_constants
FLIP_RED_COMPILE_ERRORS[d13-retention-threshold-days]=0
CMP_RESTORED[d13-retention-threshold-days]=clean
RESTORED_DIFF_LINES[d13-retention-threshold-days]=0
ARM_RESTORED=d13-retention-threshold-days=yes
FLIP_GREEN_RC[d13-retention-threshold-days]=0
FLIP_GREEN_RESULT[d13-retention-threshold-days]=test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_GREEN_COMPILE_ERRORS[d13-retention-threshold-days]=0
SELECTED[d13-retention-threshold-days]=the_recovery_cadence_and_thresholds_are_the_reference_constants
ANCHOR_HITS[p-mount]=1
FLIP_APPLIED=p-mount legs=1
FLIP_RED_RC[p-mount]=101
FLIP_RED_RESULT[p-mount]=test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_RED_FAILED[p-mount]=workflow::dispatcher::tests::the_consume_mount_spawns_both_recovery_loops
FLIP_RED_COMPILE_ERRORS[p-mount]=0
CMP_RESTORED[p-mount]=clean
FLIP_GREEN_RC[p-mount]=0
FLIP_GREEN_RESULT[p-mount]=test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2583 filtered out; finished in 0.00s
FLIP_GREEN_COMPILE_ERRORS[p-mount]=0
CLEAN_AFTER='yes'
DISK_AFTER_KIB=6182244
PURE_FLIP_DONE=1 at=2026-12-04T01:57:59Z
WRAPPER_RC=0
```

## Not pinned by this run, and why

* The 15 flips whose legs are all `db_tests::` (`p1`, `p3`, `d1`-`d12`, `d14`) need a Postgres copy plus redis and a rebuild per leg. Disk read 6182244 KiB, under the 8,000,000 KiB floor in `wfstale-flips.sh:12`, so the 42-leg cycle has not been run. Recorded as an open leg, not as a pass.
* `d13-retention-threshold-days` maps to one pure leg and one `db_tests::` leg; only the pure leg was flipped here, so the retention **behaviour** leg is still unproven even though the constant is.
* `repository.rs`'s SQL-shape decisions (`staled_runs_where`, the claim statement, the probe selects) are string builders over a pool; every pin that reaches them is a `db_tests::` leg (`d3`, `d6`, `d7`, `d14`), so they fall in the same open bucket.
* `clean_workspace_runs_if_needed` (`recovery.rs:699-719`) takes `&AppState` and calls `repository::has_workflow_runs_to_clean`, so it has no pure pin; its gate is reached only through `recovery.rs:798` inside the retention db_test.
