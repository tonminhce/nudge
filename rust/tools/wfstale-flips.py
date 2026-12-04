import os
import pathlib
import subprocess
import sys

mode = sys.argv[1] if len(sys.argv) > 1 else "run"
# Markers must survive a kill: line buffering keeps each rc on disk the moment it is known.
sys.stdout.reconfigure(line_buffering=True)
here = pathlib.Path(__file__).resolve().parent
root = pathlib.Path(os.environ.get("WFSTALE_ROOT") or here.parent)
base_url = os.environ.get(
    "WFSTALE_BASE_URL", "postgres://postgres:postgres@127.0.0.1:5444/postgres"
)
db_name = os.environ.get("WFSTALE_DB_NAME", "")
redis_port = os.environ.get("WFSTALE_REDIS_PORT", "3047")
log_path = os.environ.get("WFSTALE_FLIP_LOG", "/tmp/wfstale-flips.log")
disk_floor = int(os.environ.get("WFSTALE_DISK_FLOOR_KIB", "8000000"))
db_url = base_url.rsplit("/", 1)[0] + "/" + db_name
rec = root / "crates/server/src/workflow/recovery.rs"
rep = root / "crates/server/src/workflow/repository.rs"
files = {"recovery.rs": rec, "repository.rs": rep}
env = dict(os.environ)
env.update(
    CARGO_INCREMENTAL="0",
    CARGO_PROFILE_DEV_DEBUG="0",
    NUDGE_TEST_DATABASE_URL=db_url,
    TEST_REDIS_URL=f"redis://127.0.0.1:{redis_port}",
    TEST_METADATA_REDIS_URL=f"redis://127.0.0.1:{redis_port}/15",
    NUDGE_REQUIRE_REDIS_TESTS="1",
)
T = "workflow::recovery::tests::"
D = "workflow::recovery::db_tests::"

# Every anchor is the exact current source text; a flip that matches twice or not
# at all is refused so the reported rc cannot come from an unintended edit.
flips = [
    ("p1-sweep-partition-modulus", "recovery.rs",
     """    let cache_key = last_partition_cache_key(WORKFLOW_HANDLE_STALED_RUNS_LAST_PARTITION_CACHE_KEY);
    let partition =
        get_and_increment_partition(state.redis.clone(), cache_key.as_str(), partitions).await?;""",
     """    let cache_key = last_partition_cache_key(WORKFLOW_HANDLE_STALED_RUNS_LAST_PARTITION_CACHE_KEY);
    let partition =
        get_and_increment_partition(state.redis.clone(), cache_key.as_str(), 1).await?;"""),
    ("p2-partition-modulus-pure", "recovery.rs",
     "    partitions > 0 && index.rem_euclid(partitions) == partition",
     "    partitions > 0 && index.rem_euclid(partitions + 1) == partition"),
    ("p3-staled-threshold", "repository.rs",
     """    .bind(WORKFLOW_RUN_STATUS_ENQUEUED)
    .bind(older_than_seconds as f64)
    .bind(RUN_STATUS_NOT_STARTED)
    .bind(after_run_id)""",
     """    .bind(WORKFLOW_RUN_STATUS_ENQUEUED)
    .bind(2.0)
    .bind(RUN_STATUS_NOT_STARTED)
    .bind(after_run_id)"""),
    ("p4-cache-key-name", "recovery.rs",
     '''pub const WORKFLOW_HANDLE_STALED_RUNS_LAST_PARTITION_CACHE_KEY: &str =
    "workflow-handle-staled-runs:last-partition";''',
     '''pub const WORKFLOW_HANDLE_STALED_RUNS_LAST_PARTITION_CACHE_KEY: &str =
    "workflow-handle-staled-runs:last-partition-renamed";'''),
    ("p5-outcome-status-guard", "recovery.rs",
     "    if status != RUN_STATUS_RUNNING {",
     "    if status != RUN_STATUS_FAILED {"),
    ("p6-outcome-pending-branch", "recovery.rs",
     "        .any(|step| has_status(&infos, step_id_of(step), STEP_STATUS_PENDING))",
     '        .any(|step| has_status(&infos, step_id_of(step), "queued"))'),
    ("d1-active-universe", "repository.rs",
     '''         AND \\"activationStatus\\"::text = 'ACTIVE' \\
         AND ($2::uuid IS NULL OR id > $2) \\''',
     '''         AND \\"activationStatus\\"::text IN ('ACTIVE', 'CREATED') \\
         AND ($2::uuid IS NULL OR id > $2) \\'''),
    ("d2-keyset-cursor", "repository.rs",
     '''         AND \\"activationStatus\\"::text = 'ACTIVE' \\
         AND ($2::uuid IS NULL OR id > $2) \\''',
     '''         AND \\"activationStatus\\"::text = 'ACTIVE' \\
         AND ($2::uuid IS NULL OR id >= $2) \\'''),
    ("d3-staled-text-branch", "repository.rs",
     '''        "(\\"status\\"::text = $3 \\''',
     '''        "(1 = 0 \\'''),
    ("d4-enqueued-comparator", "repository.rs",
     '''             AND (\\"enqueuedAt\\" < now() - make_interval(secs => $2::double precision) \\''',
     '''             AND (\\"enqueuedAt\\" > now() - make_interval(secs => $2::double precision) \\'''),
    ("d5-enqueued-null-leg", "repository.rs",
     '''                  OR \\"enqueuedAt\\" IS NULL)))"''',
     '''                  OR 1 = 0)))"'''),
    ("d6-claim-predicate", "repository.rs",
     "    let where_clause = staled_runs_where(status_type.as_str());",
     '    let where_clause = "1 = 1".to_string();'),
    ("d7-claim-enqueuedat-stamp", "repository.rs",
     '''        "UPDATE {table} SET status = $1::text::{status_type}, \\"enqueuedAt\\" = now() \\''',
     '''        "UPDATE {table} SET status = $1::text::{status_type}, \\"enqueuedAt\\" = \\"enqueuedAt\\" \\'''),
    ("d8-stuck-updated-comparator", "repository.rs",
     '''         AND \\"updatedAt\\" < now() - make_interval(secs => $2::double precision)"''',
     '''         AND \\"createdAt\\" < now() - make_interval(secs => $2::double precision)"'''),
    ("d9-retention-strict-count", "repository.rs",
     "    Ok(ended_count > runs_to_keep)",
     "    Ok(ended_count >= runs_to_keep)"),
    ("d10-probe-gate-inverted", "recovery.rs",
     "    if !probe.any_matched() {",
     "    if probe.any_matched() {"),
    ("d11-in-flight-dedupe", "recovery.rs",
     "                .filter(|run_id| !in_flight.contains(run_id.to_string().as_str()))",
     "                .filter(|run_id| in_flight.contains(run_id.to_string().as_str()))"),
    ("d12-stuck-monitor-early-return", "recovery.rs",
     "    if stuck_run_ids.is_empty() && flagged.is_empty() {",
     "    if true {"),
    ("d13-retention-threshold-days", "recovery.rs",
     "pub const WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS: i64 = 14;",
     "pub const WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS: i64 = 13;"),
    ("d14-probe-never-matches", "repository.rs",
     """    .bind(RUN_STATUS_NOT_STARTED)
    .fetch_optional(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(found.is_some())""",
     """    .bind(RUN_STATUS_NOT_STARTED)
    .fetch_optional(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(false)"""),
    ("d15-retention-exists-decode", "repository.rs",
     "    let old_exists: Option<i32> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(",
     "    let old_exists: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("),
]

tests = {
    "p1-sweep-partition-modulus": [D + "the_sweep_only_reaches_the_workspaces_inside_its_partition"],
    "p2-partition-modulus-pure": [T + "the_sweep_partitions_the_universe_the_way_the_reference_cron_does"],
    "p3-staled-threshold": [D + "the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one",
                            D + "a_workspace_without_any_matching_run_is_never_enqueued"],
    "p4-cache-key-name": [T + "the_recovery_cache_keys_carry_the_reference_job_names"],
    "p5-outcome-status-guard": [T + "the_stuck_running_outcome_follows_the_reference_step_state_table"],
    "p6-outcome-pending-branch": [T + "the_stuck_running_outcome_follows_the_reference_step_state_table"],
    "d1-active-universe": [D + "the_sweep_universe_holds_active_workspaces_and_pages_without_repeats"],
    "d2-keyset-cursor": [D + "the_sweep_universe_holds_active_workspaces_and_pages_without_repeats"],
    "d3-staled-text-branch": [D + "a_not_started_run_is_matched_through_the_text_status_comparison",
                              D + "the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given"],
    "d4-enqueued-comparator": [D + "the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one",
                               D + "the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given"],
    "d5-enqueued-null-leg": [D + "a_not_started_run_is_matched_through_the_text_status_comparison",
                             D + "the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one",
                             D + "an_enqueued_run_without_an_enqueue_time_is_matched"],
    "d6-claim-predicate": [D + "the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given"],
    "d7-claim-enqueuedat-stamp": [D + "a_run_with_a_live_queue_job_is_left_for_its_job",
                                  D + "the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given",
                                  D + "an_enqueued_run_without_an_enqueue_time_is_matched"],
    "d8-stuck-updated-comparator": [D + "a_stuck_stopping_run_is_finalized_as_stopped",
                                    D + "a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized"],
    "d9-retention-strict-count": [D + "retention_removes_old_runs_then_the_excess_of_each_workflow"],
    "d10-probe-gate-inverted": [D + "a_workspace_without_any_matching_run_is_never_enqueued",
                                D + "the_sweep_only_reaches_the_workspaces_inside_its_partition",
                                D + "the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one",
                                D + "a_stuck_stopping_run_is_finalized_as_stopped"],
    "d11-in-flight-dedupe": [D + "a_run_with_a_live_queue_job_is_left_for_its_job"],
    "d12-stuck-monitor-early-return": [D + "a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized"],
    "d13-retention-threshold-days": [T + "the_recovery_cadence_and_thresholds_are_the_reference_constants",
                                     D + "retention_removes_old_runs_then_the_excess_of_each_workflow"],
    "d14-probe-never-matches": [D + "the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one",
                                D + "the_sweep_only_reaches_the_workspaces_inside_its_partition",
                                D + "a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized"],
    "d15-retention-exists-decode": [
        D + "retention_removes_old_runs_then_the_excess_of_each_workflow"],
}

bodies = {name: path.read_text() for name, path in files.items()}
anchor_alarms = 0
for flip_id, name, old, _new in flips:
    hits = bodies[name].count(old)
    if hits != 1:
        print(f"ANCHOR_ALARM flip={flip_id} file={name} hits={hits}")
        anchor_alarms += 1
print(f"ANCHOR_CHECK={'ok' if not anchor_alarms else 'alarms_' + str(anchor_alarms)} flips={len(flips)} legs={sum(len(v) for v in tests.values())}")
if mode == "check":
    sys.exit(0 if not anchor_alarms else 7)
if anchor_alarms:
    print(f"ANCHOR_GUARD_TRIPPED={anchor_alarms} refusing to build: an edited anchor proves nothing")
    sys.exit(7)

def disk_now():
    out = subprocess.run(["df", "-k", "/System/Volumes/Data"], capture_output=True, text=True).stdout
    return out.splitlines()[-1].split()[3]

def cargo_leg(args, exact, handle):
    command = ["cargo", "test", "-j", "2", "-p", "nudge-server", "--lib", "--", "--test-threads=1"]
    if exact:
        command.append("--exact")
    command.extend(args)
    mark = os.path.getsize(handle.name)
    result = subprocess.run(command, cwd=str(root), env=env,
                            stdout=handle, stderr=subprocess.STDOUT)
    handle.flush()
    with open(handle.name) as reader:
        reader.seek(mark)
        window = reader.read().splitlines()
    compile_errors = sum(1 for line in window if line.startswith("error[E") or "could not compile" in line)
    results = [line for line in window if line.startswith("test result:")]
    failed = [line.split()[1] for line in window if line.endswith(" ... FAILED")]
    return result.returncode, compile_errors, results, failed


def run_legs(flip_id, label, filters, handle):
    code, compile_errors, results, failed = cargo_leg(filters, True, handle)
    print(f"{label}[{flip_id}]={code}")
    print(f"{label}_DISK_KIB[{flip_id}]={disk_now()}")
    print(f"{label}_COMPILE_ERRORS[{flip_id}]={compile_errors}")
    for line in results:
        print(f"{label}_RESULT[{flip_id}]={line}")
    print(f"{label}_FAILED[{flip_id}]={','.join(failed) or 'none'}")
    print(f"{label}_SELECTED[{flip_id}]={','.join(name.rsplit('::', 1)[-1] for name in filters)}")
    return code, compile_errors


with open(log_path, "a") as handle:
    baseline, baseline_errors, baseline_results, baseline_failed = cargo_leg(
        ["workflow::recovery"], False, handle)
    print(f"BASELINE_RC={baseline}")
    print(f"BASELINE_COMPILE_ERRORS={baseline_errors}")
    for line in baseline_results:
        print(f"BASELINE_RESULT={line}")
    print(f"BASELINE_FAILED={','.join(baseline_failed) or 'none'}")
    if baseline != 0:
        print("BASELINE_NOT_GREEN=1 aborting the flip cycle: red flips prove nothing")
        sys.exit(2)

    originals = {name: path.read_text() for name, path in files.items()}
    side = {
        name: pathlib.Path(f"/tmp/wfstale-orig-{os.getpid()}-{name}")
        for name in files
    }
    for name, path in files.items():
        side[name].write_text(originals[name])

    def restored_lines(name):
        out = subprocess.run(
            ["git", "diff", "--numstat", "--", f"crates/server/src/workflow/{name}"],
            cwd=str(root.parent), capture_output=True, text=True).stdout.split()
        if not out:
            return 0
        try:
            return int(out[0]) + int(out[1])
        except ValueError:
            return -1

    for flip_id, name, old, new in flips:
        files[name].write_text(originals[name].replace(old, new, 1))
        print(f"FLIP_APPLIED={flip_id}")
        red, red_errors = run_legs(flip_id, "FLIP_RED_RC", tests[flip_id], handle)

        files[name].write_text(originals[name])
        cmp_rc = subprocess.run(["cmp", "-s", str(files[name]), str(side[name])]).returncode
        print(f"CMP_RESTORED[{flip_id}]={'clean' if cmp_rc == 0 else 'MISMATCH'}")
        diff_lines = restored_lines(name)
        print(f"RESTORED_DIFF_LINES[{flip_id}]={diff_lines}")
        restored = cmp_rc == 0 and diff_lines == 0
        print(f"ARM_RESTORED={flip_id} {'yes' if restored else 'NO'}")
        if not restored:
            print(f"RESTORE_ALARM={flip_id}")
            break

        green, green_errors = run_legs(flip_id, "FLIP_GREEN_RC", tests[flip_id], handle)
        print(f"FLIP_RED_RC[{flip_id}]={red}")
        print(f"FLIP_GREEN_RC[{flip_id}]={green}")
        if red_errors or green_errors:
            print(f"COMPILE_ALARM={flip_id} red={red_errors} green={green_errors}")
        if red == 0:
            print(f"NON_VACUITY_ALARM={flip_id}")
        if green != 0:
            print(f"GREEN_ALARM={flip_id}")
        if int(disk_now()) < disk_floor:
            print(f"DISK_GUARD_TRIPPED=mid_run after={flip_id} stopping the flip cycle")
            break

    final_rc, final_errors, final_results, final_failed = cargo_leg(
        ["workflow::recovery"], False, handle)
    print(f"FINAL_RC={final_rc}")
    print(f"FINAL_COMPILE_ERRORS={final_errors}")
    for line in final_results:
        print(f"FINAL_RESULT={line}")
    print(f"FINAL_FAILED={','.join(final_failed) or 'none'}")
    for name, path in files.items():
        dirty = subprocess.run(
            ["git", "status", "--short", "--", str(path.relative_to(root.parent))],
            cwd=str(root.parent), capture_output=True, text=True).stdout.strip()
        print(f"CLEAN_AFTER[{name}]={'yes' if not dirty else dirty!r}")
        if side[name].exists():
            side[name].unlink()
    print(f"DROP_LANE_DB=db_name={db_name} container=local")