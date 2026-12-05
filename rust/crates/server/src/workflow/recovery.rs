use std::collections::BTreeMap;
use std::collections::HashSet;
use std::time::Duration;

use redis::Client;
use serde_json::Value;
use uuid::Uuid;

use crate::state::AppState;
use crate::workflow::actions::action_type::step_id_of;
use crate::workflow::dispatcher::WorkflowDispatchError;
use crate::workflow::dispatcher::WorkflowRunRecoveryOutcome;
use crate::workflow::dispatcher::WORKFLOW_DISPATCH_EVENT;
use crate::workflow::dispatcher::WORKFLOW_RUN_RECOVERY_BATCH;
use crate::workflow::queue::WorkflowRunJobData;
use crate::workflow::queue::WorkflowRunQueue;
use crate::workflow::repository;
use crate::workflow::runner::state::has_status;
use crate::workflow::runner::state::mark_running_steps_as_failed;
use crate::workflow::runner::state::step_infos_of;
use crate::workflow::runner::state::steps_of;
use crate::workflow::runner::state::workflow_has_running_steps;
use crate::workflow::runner::state::workflow_should_fail;
use crate::workflow::runner::state::workflow_should_keep_running;
use crate::workflow::runner::status::RUN_STATUS_COMPLETED;
use crate::workflow::runner::status::RUN_STATUS_FAILED;
use crate::workflow::runner::status::RUN_STATUS_RUNNING;
use crate::workflow::runner::status::RUN_STATUS_STOPPING;
use crate::workflow::runner::status::STEP_STATUS_PENDING;

pub const WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS: i64 = 60 * 60;
pub const WORKFLOW_STUCK_RUNNING_RUNS_THRESHOLD_SECONDS: i64 = 60 * 60;
pub const WORKFLOW_STUCK_STOPPING_RUNS_THRESHOLD_SECONDS: i64 = 60 * 60;
pub const WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS: i64 = 14;
pub const WORKFLOW_NUMBER_OF_RUNS_TO_KEEP: i64 = 1000;
pub const WORKFLOW_NUMBER_OF_PARTITIONS: i64 = 10;
pub const WORKFLOW_HANDLE_STALED_RUNS_CRON_INTERVAL_SECONDS: u64 = 10 * 60;
pub const WORKFLOW_CLEAN_WORKFLOW_RUNS_CRON_INTERVAL_SECONDS: u64 = 3 * 60 * 60;
pub const WORKFLOW_HANDLE_STALED_RUNS_WORKSPACE_BATCH_SIZE: usize = 50;
pub const WORKFLOW_CLEAN_WORKFLOW_RUNS_WORKSPACE_BATCH_SIZE: usize = 10;
pub const WORKFLOW_SWEEP_WORKSPACE_PAGE_SIZE: i64 = 500;
pub const WORKFLOW_RUN_DELETE_BATCH_SIZE: i64 = 200;
pub const WORKFLOW_RECOVERY_CACHE_PREFIX: &str = "nudge:module:workflow";
pub const WORKFLOW_HANDLE_STALED_RUNS_LAST_PARTITION_CACHE_KEY: &str =
    "workflow-handle-staled-runs:last-partition";
pub const WORKFLOW_CLEAN_WORKFLOW_RUNS_LAST_PARTITION_CACHE_KEY: &str =
    "workflow-clean-workflow-runs:last-partition";
pub const WORKFLOW_STUCK_RUNNING_RUNS_MONITOR_CACHE_KEY: &str =
    "workflow-stuck-running-runs-monitor";

pub fn last_partition_cache_key(job: &str) -> String {
    format!("{WORKFLOW_RECOVERY_CACHE_PREFIX}:{job}")
}

pub fn stuck_running_runs_monitor_cache_key(workspace_id: Uuid) -> String {
    format!(
        "{WORKFLOW_RECOVERY_CACHE_PREFIX}:{}:{workspace_id}",
        WORKFLOW_STUCK_RUNNING_RUNS_MONITOR_CACHE_KEY
    )
}

pub fn next_partition_value(last_partition: Option<i64>, partitions: i64) -> i64 {
    match last_partition {
        Some(last) if partitions > 0 => (last + 1).rem_euclid(partitions),
        _ => 0,
    }
}

pub fn selects_workspace_for_partition(index: i64, partitions: i64, partition: i64) -> bool {
    partitions > 0 && index.rem_euclid(partitions) == partition
}

async fn redis_connection(
    redis: Client,
) -> Result<redis::aio::MultiplexedConnection, WorkflowDispatchError> {
    redis
        .get_multiplexed_async_connection()
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))
}

pub async fn read_last_partition(redis: Client, cache_key: &str) -> Option<i64> {
    let mut connection = redis_connection(redis).await.ok()?;

    redis::cmd("GET")
        .arg(cache_key)
        .query_async::<Option<String>>(&mut connection)
        .await
        .ok()
        .flatten()
        .and_then(|value| value.parse::<i64>().ok())
}

pub async fn write_last_partition(
    redis: Client,
    cache_key: &str,
    partition: i64,
) -> Result<(), WorkflowDispatchError> {
    let mut connection = redis_connection(redis).await?;

    redis::cmd("SET")
        .arg(cache_key)
        .arg(partition.to_string())
        .query_async::<()>(&mut connection)
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;

    Ok(())
}

pub async fn get_and_increment_partition(
    redis: Client,
    cache_key: &str,
    partitions: i64,
) -> Result<i64, WorkflowDispatchError> {
    let last_partition = read_last_partition(redis.clone(), cache_key).await;

    write_last_partition(
        redis,
        cache_key,
        next_partition_value(last_partition, partitions),
    )
    .await?;

    Ok(next_partition_value(last_partition, partitions))
}

pub async fn read_flagged_stuck_running_runs(
    redis: Client,
    cache_key: &str,
) -> Result<BTreeMap<String, String>, WorkflowDispatchError> {
    let mut connection = redis_connection(redis).await?;
    let pairs = redis::cmd("HGETALL")
        .arg(cache_key)
        .query_async::<Vec<String>>(&mut connection)
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
    let mut flags = BTreeMap::new();
    let mut entries = pairs.into_iter();

    while let Some(run_id) = entries.next() {
        if let Some(detected_at) = entries.next() {
            flags.insert(run_id, detected_at);
        }
    }

    Ok(flags)
}

pub async fn write_flagged_stuck_running_runs(
    redis: Client,
    cache_key: &str,
    flags: &BTreeMap<String, String>,
) -> Result<(), WorkflowDispatchError> {
    let mut connection = redis_connection(redis).await?;

    redis::cmd("DEL")
        .arg(cache_key)
        .query_async::<i64>(&mut connection)
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;

    if !flags.is_empty() {
        let mut command = redis::cmd("HSET");

        command.arg(cache_key);

        for (run_id, detected_at) in flags {
            command.arg(run_id);
            command.arg(detected_at);
        }

        command
            .query_async::<i64>(&mut connection)
            .await
            .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
    }

    Ok(())
}

async fn in_flight_run_ids(queue: &WorkflowRunQueue, workspace_id: Uuid) -> HashSet<String> {
    match queue.in_flight_workflow_run_ids().await {
        Ok(run_ids) => run_ids,
        Err(error) => {
            tracing::warn!(
                workspace_id = %workspace_id,
                error = error.to_string().as_str(),
                WORKFLOW_DISPATCH_EVENT,
                "reading the in-flight workflow jobs failed, the queue key dedupe still applies"
            );

            HashSet::new()
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkspaceRecoveryProbe {
    pub has_staled_runs: bool,
    pub has_stuck_stopping_runs: bool,
    pub has_stuck_running_runs: bool,
    pub has_flagged_stuck_running_runs: bool,
}

impl WorkspaceRecoveryProbe {
    pub fn any_matched(&self) -> bool {
        self.has_staled_runs
            || self.has_stuck_stopping_runs
            || self.has_stuck_running_runs
            || self.has_flagged_stuck_running_runs
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StuckRunningMonitorOutcome {
    pub runs_stuck: usize,
    pub runs_flagged: usize,
    pub false_positives: usize,
    pub flags_written: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkflowRunRetentionOutcome {
    pub old_runs_deleted: usize,
    pub excess_runs_deleted: usize,
}

pub async fn probe_workspace(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<WorkspaceRecoveryProbe, WorkflowDispatchError> {
    let pool = &state.core_pool;

    Ok(WorkspaceRecoveryProbe {
        has_staled_runs: repository::has_staled_workflow_runs(
            pool,
            workspace_id,
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
        )
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?,
        has_stuck_stopping_runs: repository::has_stuck_workflow_runs(
            pool,
            workspace_id,
            RUN_STATUS_STOPPING,
            WORKFLOW_STUCK_STOPPING_RUNS_THRESHOLD_SECONDS,
        )
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?,
        has_stuck_running_runs: repository::has_stuck_workflow_runs(
            pool,
            workspace_id,
            RUN_STATUS_RUNNING,
            WORKFLOW_STUCK_RUNNING_RUNS_THRESHOLD_SECONDS,
        )
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?,
        has_flagged_stuck_running_runs: !read_flagged_stuck_running_runs(
            state.redis.clone(),
            stuck_running_runs_monitor_cache_key(workspace_id).as_str(),
        )
        .await
        .unwrap_or_default()
        .is_empty(),
    })
}

pub fn compute_stuck_running_run_outcome(status: &str, state: &Value) -> Option<&'static str> {
    if status != RUN_STATUS_RUNNING {
        return None;
    }

    let has_step_infos = state.get("stepInfos").and_then(Value::as_object).is_some();
    let has_steps = state
        .get("flow")
        .and_then(|flow| flow.get("steps"))
        .and_then(Value::as_array)
        .is_some();
    let infos = step_infos_of(state);
    let steps = steps_of(state);

    if !has_step_infos || !has_steps || workflow_has_running_steps(&infos, &steps) {
        return Some(RUN_STATUS_FAILED);
    }

    if workflow_should_fail(&infos, &steps) {
        return Some(RUN_STATUS_FAILED);
    }

    if steps
        .iter()
        .any(|step| has_status(&infos, step_id_of(step), STEP_STATUS_PENDING))
    {
        return None;
    }

    if workflow_should_keep_running(&infos, &steps) {
        return Some(RUN_STATUS_FAILED);
    }

    Some(RUN_STATUS_COMPLETED)
}

pub async fn handle_staled_runs_for_workspace(
    state: &AppState,
    queue: &WorkflowRunQueue,
    workspace_id: Uuid,
    older_than_seconds: i64,
) -> Result<WorkflowRunRecoveryOutcome, WorkflowDispatchError> {
    let mut outcome = WorkflowRunRecoveryOutcome::default();
    let mut after_run_id = None;

    loop {
        let staled_run_ids = repository::stale_workflow_run_ids(
            &state.core_pool,
            workspace_id,
            older_than_seconds,
            after_run_id,
            WORKFLOW_RUN_RECOVERY_BATCH,
        )
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
        let page_is_full = staled_run_ids.len() as i64 >= WORKFLOW_RUN_RECOVERY_BATCH;

        if let Some(last_run_id) = staled_run_ids.last() {
            after_run_id = Some(*last_run_id);
        }

        outcome.runs_stale += staled_run_ids.len();

        if !staled_run_ids.is_empty() {
            let in_flight = in_flight_run_ids(queue, workspace_id).await;
            let lost_run_ids = staled_run_ids
                .into_iter()
                .filter(|run_id| !in_flight.contains(run_id.to_string().as_str()))
                .collect::<Vec<_>>();
            let claimed_run_ids = repository::claim_staled_workflow_runs(
                &state.core_pool,
                workspace_id,
                older_than_seconds,
                lost_run_ids.as_slice(),
            )
            .await
            .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;

            for workflow_run_id in claimed_run_ids {
                let job = WorkflowRunJobData {
                    workspace_id: workspace_id.to_string(),
                    workflow_run_id: workflow_run_id.to_string(),
                    awaited_step_output: None,
                };

                match queue.enqueue(&job).await {
                    Ok(true) => outcome.jobs_requeued += 1,
                    Ok(false) => {}
                    Err(error) => {
                        let message = error.to_string();

                        repository::fail_workflow_run(
                            &state.core_pool,
                            workspace_id,
                            workflow_run_id,
                            message.as_str(),
                        )
                        .await
                        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
                        outcome.runs_failed += 1;
                        tracing::error!(
                            workspace_id = %workspace_id,
                            workflow_run_id = %workflow_run_id,
                            error = message.as_str(),
                            WORKFLOW_DISPATCH_EVENT,
                            "the stale workflow run could not be requeued, the run is marked failed"
                        );
                    }
                }
            }
        }

        if !page_is_full {
            break;
        }
    }

    if outcome.jobs_requeued > 0 || outcome.runs_failed > 0 {
        tracing::info!(
            workspace_id = %workspace_id,
            runs_stale = outcome.runs_stale,
            jobs_requeued = outcome.jobs_requeued,
            runs_failed = outcome.runs_failed,
            WORKFLOW_DISPATCH_EVENT,
            "stale workflow runs were reconciled"
        );
    }

    Ok(outcome)
}

pub async fn handle_stuck_stopping_runs_for_workspace(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<usize, WorkflowDispatchError> {
    let mut finalized = 0_usize;
    let mut after_run_id = None;

    loop {
        let run_ids = repository::stuck_workflow_run_ids(
            &state.core_pool,
            workspace_id,
            RUN_STATUS_STOPPING,
            WORKFLOW_STUCK_STOPPING_RUNS_THRESHOLD_SECONDS,
            after_run_id,
            WORKFLOW_RUN_RECOVERY_BATCH,
        )
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
        let page_is_full = run_ids.len() as i64 >= WORKFLOW_RUN_RECOVERY_BATCH;

        if let Some(last_run_id) = run_ids.last() {
            after_run_id = Some(*last_run_id);
        }

        for workflow_run_id in run_ids {
            let Some(record) =
                repository::load_workflow_run(&state.core_pool, workspace_id, workflow_run_id)
                    .await
                    .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?
            else {
                continue;
            };

            let infos = step_infos_of(&record.state);
            let marked = mark_running_steps_as_failed(&infos);
            let mut next_state = record.state.clone();

            if let Some(object) = next_state.as_object_mut() {
                object.insert(String::from("stepInfos"), Value::Object(marked));
            }

            repository::stop_workflow_run(
                &state.core_pool,
                workspace_id,
                workflow_run_id,
                &next_state,
                &record.step_logs,
            )
            .await
            .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
            finalized += 1;
            tracing::warn!(
                workspace_id = %workspace_id,
                workflow_run_id = %workflow_run_id,
                WORKFLOW_DISPATCH_EVENT,
                "a stuck stopping workflow run was finalized as STOPPED"
            );
        }

        if !page_is_full {
            break;
        }
    }

    Ok(finalized)
}

pub async fn handle_stuck_running_runs_for_workspace(
    state: &AppState,
    queue: &WorkflowRunQueue,
    workspace_id: Uuid,
) -> Result<StuckRunningMonitorOutcome, WorkflowDispatchError> {
    let cache_key = stuck_running_runs_monitor_cache_key(workspace_id);
    let flagged = read_flagged_stuck_running_runs(state.redis.clone(), cache_key.as_str()).await?;
    let mut stuck_run_ids = Vec::new();
    let mut after_run_id = None;

    loop {
        let page = repository::stuck_workflow_run_ids(
            &state.core_pool,
            workspace_id,
            RUN_STATUS_RUNNING,
            WORKFLOW_STUCK_RUNNING_RUNS_THRESHOLD_SECONDS,
            after_run_id,
            WORKFLOW_RUN_RECOVERY_BATCH,
        )
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
        let page_is_full = page.len() as i64 >= WORKFLOW_RUN_RECOVERY_BATCH;

        if let Some(last_run_id) = page.last() {
            after_run_id = Some(*last_run_id);
        }

        stuck_run_ids.extend(page);

        if !page_is_full {
            break;
        }
    }

    let mut outcome = StuckRunningMonitorOutcome {
        runs_stuck: stuck_run_ids.len(),
        ..StuckRunningMonitorOutcome::default()
    };

    if stuck_run_ids.is_empty() && flagged.is_empty() {
        return Ok(outcome);
    }

    let in_flight = in_flight_run_ids(queue, workspace_id).await;
    let mut still_flagged: BTreeMap<String, String> = BTreeMap::new();

    for (workflow_run_id, detected_at) in flagged.iter() {
        let Ok(run_id) = Uuid::parse_str(workflow_run_id) else {
            continue;
        };
        let record = repository::load_workflow_run(&state.core_pool, workspace_id, run_id)
            .await
            .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;

        let Some(record) = record else {
            continue;
        };

        if record.status != RUN_STATUS_RUNNING || in_flight.contains(workflow_run_id.as_str()) {
            outcome.false_positives += 1;
            tracing::warn!(
                workspace_id = %workspace_id,
                workflow_run_id = workflow_run_id.as_str(),
                detected_at = detected_at.as_str(),
                status = record.status.as_str(),
                WORKFLOW_DISPATCH_EVENT,
                "a flagged stuck running workflow run was a false positive"
            );

            continue;
        }

        still_flagged.insert(workflow_run_id.clone(), detected_at.clone());
    }

    let detected_at = chrono::Utc::now().to_rfc3339();

    for workflow_run_id in stuck_run_ids {
        let run_id = workflow_run_id.to_string();

        if flagged.contains_key(run_id.as_str()) || in_flight.contains(run_id.as_str()) {
            continue;
        }

        let Some(record) =
            repository::load_workflow_run(&state.core_pool, workspace_id, workflow_run_id)
                .await
                .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?
        else {
            continue;
        };

        let Some(expected_outcome) =
            compute_stuck_running_run_outcome(record.status.as_str(), &record.state)
        else {
            continue;
        };

        still_flagged.insert(run_id.clone(), detected_at.clone());
        outcome.runs_flagged += 1;
        tracing::warn!(
            workspace_id = %workspace_id,
            workflow_run_id = run_id.as_str(),
            expected_outcome,
            WORKFLOW_DISPATCH_EVENT,
            "a workflow run is stuck in RUNNING without a queue job"
        );
    }

    write_flagged_stuck_running_runs(state.redis.clone(), cache_key.as_str(), &still_flagged)
        .await?;
    outcome.flags_written = still_flagged.len();

    Ok(outcome)
}

pub async fn check_and_handle_workspace(
    state: &AppState,
    queue: &WorkflowRunQueue,
    workspace_id: Uuid,
    older_than_seconds: i64,
) -> Result<bool, WorkflowDispatchError> {
    let probe = probe_workspace(state, workspace_id).await?;

    if !probe.any_matched() {
        return Ok(false);
    }

    handle_staled_runs_for_workspace(state, queue, workspace_id, older_than_seconds).await?;
    handle_stuck_stopping_runs_for_workspace(state, workspace_id).await?;
    handle_stuck_running_runs_for_workspace(state, queue, workspace_id).await?;

    Ok(true)
}

pub fn partition_of_page(
    global_index: i64,
    page: &[Uuid],
    partitions: i64,
    partition: i64,
) -> Vec<Uuid> {
    page.iter()
        .enumerate()
        .filter(|(index, _)| {
            selects_workspace_for_partition(global_index + *index as i64, partitions, partition)
        })
        .map(|(_, workspace_id)| *workspace_id)
        .collect()
}

pub async fn sweep_staled_runs_once(
    state: AppState,
    queue: WorkflowRunQueue,
    partitions: i64,
    older_than_seconds: i64,
) -> Result<usize, WorkflowDispatchError> {
    let cache_key = last_partition_cache_key(WORKFLOW_HANDLE_STALED_RUNS_LAST_PARTITION_CACHE_KEY);
    let partition =
        get_and_increment_partition(state.redis.clone(), cache_key.as_str(), partitions).await?;
    let mut handled = 0_usize;
    let mut after_workspace_id = None;
    let mut global_index = 0_i64;

    loop {
        let workspace_ids = match repository::active_workspace_ids(
            &state.core_pool,
            after_workspace_id,
            WORKFLOW_SWEEP_WORKSPACE_PAGE_SIZE,
        )
        .await
        {
            Ok(workspace_ids) => workspace_ids,
            Err(error) => {
                tracing::warn!(
                    error = error.to_string().as_str(),
                    WORKFLOW_DISPATCH_EVENT,
                    "listing the active workspaces for workflow run recovery failed, retrying next tick"
                );

                return Ok(handled);
            }
        };
        let page_is_full = workspace_ids.len() as i64 >= WORKFLOW_SWEEP_WORKSPACE_PAGE_SIZE;

        if let Some(last_workspace_id) = workspace_ids.last() {
            after_workspace_id = Some(*last_workspace_id);
        }

        for batch in partition_of_page(
            global_index,
            workspace_ids.as_slice(),
            partitions,
            partition,
        )
        .chunks(WORKFLOW_HANDLE_STALED_RUNS_WORKSPACE_BATCH_SIZE)
        {
            for workspace_id in batch {
                match check_and_handle_workspace(&state, &queue, *workspace_id, older_than_seconds)
                    .await
                {
                    Ok(true) => handled += 1,
                    Ok(false) => {}
                    Err(error) => {
                        tracing::warn!(
                            workspace_id = %workspace_id,
                            error_kind = error.log_kind(),
                            WORKFLOW_DISPATCH_EVENT,
                            "recovering the workflow runs of a workspace failed"
                        );
                    }
                }
            }
        }

        global_index += WORKFLOW_SWEEP_WORKSPACE_PAGE_SIZE;

        if !page_is_full {
            break;
        }
    }

    tracing::info!(
        partition,
        partitions,
        handled,
        WORKFLOW_DISPATCH_EVENT,
        "the stale workflow run sweep completed"
    );

    Ok(handled)
}

pub async fn clean_workspace_runs_if_needed(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<bool, WorkflowDispatchError> {
    let should_clean = repository::has_workflow_runs_to_clean(
        &state.core_pool,
        workspace_id,
        WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS,
        WORKFLOW_NUMBER_OF_RUNS_TO_KEEP,
    )
    .await
    .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;

    if !should_clean {
        return Ok(false);
    }

    clean_workspace_runs(state, workspace_id).await?;

    Ok(true)
}

pub async fn clean_workspace_runs(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<WorkflowRunRetentionOutcome, WorkflowDispatchError> {
    let mut outcome = WorkflowRunRetentionOutcome::default();

    loop {
        let deleted = repository::delete_old_workflow_runs(
            &state.core_pool,
            workspace_id,
            WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS,
            WORKFLOW_RUN_DELETE_BATCH_SIZE,
        )
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;

        outcome.old_runs_deleted += deleted;

        if deleted == 0 {
            break;
        }
    }

    loop {
        let deleted = repository::delete_excess_workflow_runs(
            &state.core_pool,
            workspace_id,
            WORKFLOW_NUMBER_OF_RUNS_TO_KEEP,
            WORKFLOW_RUN_DELETE_BATCH_SIZE,
        )
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;

        outcome.excess_runs_deleted += deleted;

        if deleted == 0 {
            break;
        }
    }

    Ok(outcome)
}

pub async fn sweep_run_retention_once(
    state: AppState,
    partitions: i64,
) -> Result<usize, WorkflowDispatchError> {
    let cache_key = last_partition_cache_key(WORKFLOW_CLEAN_WORKFLOW_RUNS_LAST_PARTITION_CACHE_KEY);
    let partition =
        get_and_increment_partition(state.redis.clone(), cache_key.as_str(), partitions).await?;
    let mut cleaned = 0_usize;
    let mut after_workspace_id = None;
    let mut global_index = 0_i64;

    loop {
        let workspace_ids = repository::active_workspace_ids(
            &state.core_pool,
            after_workspace_id,
            WORKFLOW_SWEEP_WORKSPACE_PAGE_SIZE,
        )
        .await
        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
        let page_is_full = workspace_ids.len() as i64 >= WORKFLOW_SWEEP_WORKSPACE_PAGE_SIZE;

        if let Some(last_workspace_id) = workspace_ids.last() {
            after_workspace_id = Some(*last_workspace_id);
        }

        for batch in partition_of_page(
            global_index,
            workspace_ids.as_slice(),
            partitions,
            partition,
        )
        .chunks(WORKFLOW_CLEAN_WORKFLOW_RUNS_WORKSPACE_BATCH_SIZE)
        {
            for workspace_id in batch {
                match clean_workspace_runs_if_needed(&state, *workspace_id).await {
                    Ok(true) => cleaned += 1,
                    Ok(false) => {}
                    Err(error) => {
                        tracing::warn!(
                            workspace_id = %workspace_id,
                            error_kind = error.log_kind(),
                            WORKFLOW_DISPATCH_EVENT,
                            "cleaning the workflow runs of a workspace failed"
                        );
                    }
                }
            }
        }

        global_index += WORKFLOW_SWEEP_WORKSPACE_PAGE_SIZE;

        if !page_is_full {
            break;
        }
    }

    tracing::info!(
        partition,
        partitions,
        cleaned,
        WORKFLOW_DISPATCH_EVENT,
        "the workflow run retention sweep completed"
    );

    Ok(cleaned)
}

pub async fn run_stale_run_reconciler(
    state: AppState,
    queue: WorkflowRunQueue,
    partitions: i64,
    older_than_seconds: i64,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(
        WORKFLOW_HANDLE_STALED_RUNS_CRON_INTERVAL_SECONDS,
    ));

    loop {
        interval.tick().await;

        if let Err(error) =
            sweep_staled_runs_once(state.clone(), queue.clone(), partitions, older_than_seconds)
                .await
        {
            tracing::warn!(
                error_kind = error.log_kind(),
                WORKFLOW_DISPATCH_EVENT,
                "the stale workflow run sweep failed, retrying next tick"
            );
        }
    }
}

pub async fn run_workflow_run_retention_sweeper(state: AppState, partitions: i64) {
    let mut interval = tokio::time::interval(Duration::from_secs(
        WORKFLOW_CLEAN_WORKFLOW_RUNS_CRON_INTERVAL_SECONDS,
    ));

    loop {
        interval.tick().await;

        if let Err(error) = sweep_run_retention_once(state.clone(), partitions).await {
            tracing::warn!(
                error_kind = error.log_kind(),
                WORKFLOW_DISPATCH_EVENT,
                "the workflow run retention sweep failed, retrying next tick"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::workflow::runner::status::RUN_STATUS_ENQUEUED;
    use crate::workflow::runner::status::STEP_STATUS_FAILED;
    use crate::workflow::runner::status::STEP_STATUS_NOT_STARTED;
    use crate::workflow::runner::status::STEP_STATUS_RUNNING;
    use crate::workflow::runner::status::STEP_STATUS_SUCCESS;

    use super::*;

    fn run_state(steps: &[Value], infos: &[(&str, &str)]) -> Value {
        let infos = infos
            .iter()
            .map(|(step_id, status)| (step_id.to_string(), json!({ "status": status })))
            .collect::<serde_json::Map<String, Value>>();

        json!({ "flow": { "steps": steps }, "stepInfos": infos })
    }

    fn plain_step(step_id: &str) -> Value {
        json!({ "id": step_id, "type": "CODE" })
    }

    #[test]
    fn the_sweep_partitions_the_universe_the_way_the_reference_cron_does() {
        assert_eq!(next_partition_value(None, WORKFLOW_NUMBER_OF_PARTITIONS), 0);
        assert_eq!(next_partition_value(Some(0), 10), 1);
        assert_eq!(next_partition_value(Some(8), 10), 9);
        assert_eq!(next_partition_value(Some(9), 10), 0);
        assert_eq!(next_partition_value(Some(4), 0), 0);

        assert!(selects_workspace_for_partition(0, 10, 0));
        assert!(selects_workspace_for_partition(10, 10, 0));
        assert!(!selects_workspace_for_partition(3, 10, 0));
        assert!(!selects_workspace_for_partition(0, 0, 0));

        let universe = (0_u128..23).map(Uuid::from_u128).collect::<Vec<Uuid>>();
        let mut visited = Vec::new();

        for partition in 0..WORKFLOW_NUMBER_OF_PARTITIONS {
            visited.extend(partition_of_page(
                0,
                universe.as_slice(),
                WORKFLOW_NUMBER_OF_PARTITIONS,
                partition,
            ));
        }

        assert_eq!(visited.len(), universe.len());
        assert_eq!(
            visited.into_iter().collect::<HashSet<Uuid>>().len(),
            universe.len(),
            "every workspace is swept exactly once across a full cycle of partitions"
        );

        let second_page = (23_u128..40).map(Uuid::from_u128).collect::<Vec<Uuid>>();
        let picked = partition_of_page(23, second_page.as_slice(), 10, 4);
        let expected = second_page
            .iter()
            .enumerate()
            .filter(|(index, _)| (23 + *index as i64) % 10 == 4)
            .map(|(_, workspace_id)| *workspace_id)
            .collect::<Vec<Uuid>>();

        assert_eq!(picked, expected);
        assert!(!picked.is_empty());
    }

    #[test]
    fn the_recovery_cadence_and_thresholds_are_the_reference_constants() {
        assert_eq!(WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS, 60 * 60);
        assert_eq!(WORKFLOW_STUCK_RUNNING_RUNS_THRESHOLD_SECONDS, 60 * 60);
        assert_eq!(WORKFLOW_STUCK_STOPPING_RUNS_THRESHOLD_SECONDS, 60 * 60);
        assert_eq!(WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS, 14);
        assert_eq!(WORKFLOW_NUMBER_OF_RUNS_TO_KEEP, 1000);
        assert_eq!(WORKFLOW_NUMBER_OF_PARTITIONS, 10);
        assert_eq!(WORKFLOW_HANDLE_STALED_RUNS_CRON_INTERVAL_SECONDS, 10 * 60);
        assert_eq!(
            WORKFLOW_CLEAN_WORKFLOW_RUNS_CRON_INTERVAL_SECONDS,
            3 * 60 * 60
        );
        assert_eq!(WORKFLOW_HANDLE_STALED_RUNS_WORKSPACE_BATCH_SIZE, 50);
        assert_eq!(WORKFLOW_CLEAN_WORKFLOW_RUNS_WORKSPACE_BATCH_SIZE, 10);
        assert_eq!(WORKFLOW_RUN_DELETE_BATCH_SIZE, 200);
    }

    #[test]
    fn the_recovery_cache_keys_carry_the_reference_job_names() {
        let workspace_id = Uuid::from_u128(7);

        assert_eq!(
            last_partition_cache_key(WORKFLOW_HANDLE_STALED_RUNS_LAST_PARTITION_CACHE_KEY),
            "nudge:module:workflow:workflow-handle-staled-runs:last-partition"
        );
        assert_eq!(
            last_partition_cache_key(WORKFLOW_CLEAN_WORKFLOW_RUNS_LAST_PARTITION_CACHE_KEY),
            "nudge:module:workflow:workflow-clean-workflow-runs:last-partition"
        );
        assert_eq!(
            stuck_running_runs_monitor_cache_key(workspace_id),
            format!("nudge:module:workflow:workflow-stuck-running-runs-monitor:{workspace_id}")
        );
        assert_ne!(
            last_partition_cache_key(WORKFLOW_HANDLE_STALED_RUNS_LAST_PARTITION_CACHE_KEY),
            last_partition_cache_key(WORKFLOW_CLEAN_WORKFLOW_RUNS_LAST_PARTITION_CACHE_KEY)
        );
    }

    #[test]
    fn the_stuck_running_outcome_follows_the_reference_step_state_table() {
        assert_eq!(
            compute_stuck_running_run_outcome(RUN_STATUS_ENQUEUED, &json!({})),
            None
        );
        assert_eq!(
            compute_stuck_running_run_outcome(
                RUN_STATUS_COMPLETED,
                &run_state(&[plain_step("a")], &[("a", STEP_STATUS_SUCCESS)])
            ),
            None
        );
        assert_eq!(
            compute_stuck_running_run_outcome(RUN_STATUS_RUNNING, &json!({})),
            Some(RUN_STATUS_FAILED)
        );
        assert_eq!(
            compute_stuck_running_run_outcome(
                RUN_STATUS_RUNNING,
                &json!({ "flow": { "steps": [plain_step("a")] } })
            ),
            Some(RUN_STATUS_FAILED)
        );
        assert_eq!(
            compute_stuck_running_run_outcome(
                RUN_STATUS_RUNNING,
                &run_state(&[plain_step("a")], &[("a", STEP_STATUS_RUNNING)])
            ),
            Some(RUN_STATUS_FAILED)
        );
        assert_eq!(
            compute_stuck_running_run_outcome(
                RUN_STATUS_RUNNING,
                &run_state(&[plain_step("a")], &[("a", STEP_STATUS_FAILED)])
            ),
            Some(RUN_STATUS_FAILED)
        );
        assert_eq!(
            compute_stuck_running_run_outcome(
                RUN_STATUS_RUNNING,
                &run_state(
                    &[plain_step("a"), plain_step("b")],
                    &[("a", STEP_STATUS_SUCCESS), ("b", STEP_STATUS_PENDING)]
                )
            ),
            None
        );

        let unfinished_child = run_state(
            &[
                json!({ "id": "a", "type": "CODE", "nextStepIds": ["b"] }),
                plain_step("b"),
            ],
            &[("a", STEP_STATUS_SUCCESS), ("b", STEP_STATUS_NOT_STARTED)],
        );

        assert_eq!(
            compute_stuck_running_run_outcome(RUN_STATUS_RUNNING, &unfinished_child),
            Some(RUN_STATUS_FAILED)
        );
        assert_eq!(
            compute_stuck_running_run_outcome(
                RUN_STATUS_RUNNING,
                &run_state(
                    &[
                        json!({ "id": "a", "type": "CODE", "nextStepIds": ["b"] }),
                        plain_step("b"),
                    ],
                    &[("a", STEP_STATUS_SUCCESS), ("b", STEP_STATUS_SUCCESS)]
                )
            ),
            Some(RUN_STATUS_COMPLETED)
        );
    }
}

#[cfg(test)]
mod db_tests {
    use serde_json::json;
    use serde_json::Value;

    use crate::query::runner::test_support::DB_TEST_LOCK;
    use crate::workflow::queue::in_flight_workflow_run_ids;
    use crate::workflow::runner::status::RUN_STATUS_ENQUEUED;
    use crate::workflow::runner::status::RUN_STATUS_NOT_STARTED;
    use crate::workflow::runner::status::RUN_STATUS_STOPPED;
    use crate::workflow::runner::status::STEP_STATUS_RUNNING;
    use crate::workflow::test_support::drop_workflow_workspace;
    use crate::workflow::test_support::queued_job_ids;
    use crate::workflow::test_support::seeded_workflow_workspace;
    use crate::workflow::test_support::WorkflowWorkspace;

    use super::*;

    fn run_table(workspace: &WorkflowWorkspace) -> String {
        format!(
            "{}.\"workflowRun\"",
            repository::workflow_run_table(workspace.schema_name())
        )
    }

    async fn set_activation(workspace: &WorkflowWorkspace, activation: &str) {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE core.\"workspace\" SET \"activationStatus\" = '{activation}' WHERE id = $1"
        )))
        .bind(workspace.workspace_id())
        .execute(workspace.pool())
        .await
        .expect("setting the workspace activation status");
    }

    async fn insert_run(
        workspace: &WorkflowWorkspace,
        run_id: Uuid,
        status: &str,
        state: &Value,
        workflow_id: Option<Uuid>,
    ) {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {} (id, name, status, \"createdBySource\", \"createdByName\", \
             \"createdByContext\", \"updatedBySource\", \"updatedByName\", \"updatedByContext\", \
             state, \"coreWorkflowId\", position) \
             VALUES ($1, 'recovery run', $2::text::{}, 'WORKFLOW', 'recovery run', '{{}}'::jsonb, \
             'WORKFLOW', 'recovery run', '{{}}'::jsonb, $3::jsonb, $4, 1)",
            run_table(workspace),
            repository::workflow_run_enum_type(workspace.schema_name(), "status")
        )))
        .bind(run_id)
        .bind(status)
        .bind(state)
        .bind(workflow_id)
        .execute(workspace.pool())
        .await
        .expect("inserting a workflow run row");
    }

    async fn age_run_column(workspace: &WorkflowWorkspace, run_id: Uuid, column: &str, age: i64) {
        let table = run_table(workspace);

        if column == "createdAt" {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE {table} SET \"createdAt\" = now() - make_interval(days => $2::int) \
                 WHERE id = $1"
            )))
            .bind(run_id)
            .bind(age as i32)
            .execute(workspace.pool())
            .await
            .expect("aging a workflow run creation day");

            return;
        }

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE {table} SET \"{column}\" = now() - \
             make_interval(secs => $2::double precision) WHERE id = $1",
            column = column
        )))
        .bind(run_id)
        .bind(age as f64)
        .execute(workspace.pool())
        .await
        .expect("aging a workflow run column");
    }

    async fn enqueued_age_secs(workspace: &WorkflowWorkspace, run_id: Uuid) -> Option<i64> {
        let age = sqlx::query_scalar::<_, Option<i64>>(sqlx::AssertSqlSafe(format!(
            "SELECT EXTRACT(EPOCH FROM (now() - \"enqueuedAt\"))::bigint FROM {} WHERE id = $1",
            run_table(workspace)
        )))
        .bind(run_id)
        .fetch_optional(workspace.pool())
        .await
        .expect("reading the enqueue age of a workflow run");

        age.flatten()
    }

    async fn read_run(workspace: &WorkflowWorkspace, run_id: Uuid) -> (String, bool, bool) {
        sqlx::query_as::<_, (String, bool, bool)>(sqlx::AssertSqlSafe(format!(
            "SELECT status::text, \"enqueuedAt\" IS NOT NULL, \"endedAt\" IS NOT NULL \
             FROM {} WHERE id = $1",
            run_table(workspace)
        )))
        .bind(run_id)
        .fetch_one(workspace.pool())
        .await
        .expect("reading a workflow run row")
    }

    async fn present_run_ids(workspace: &WorkflowWorkspace, ids: &[Uuid]) -> HashSet<Uuid> {
        sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(format!(
            "SELECT id FROM {} WHERE id = ANY($1::uuid[])",
            run_table(workspace)
        )))
        .bind(ids)
        .fetch_all(workspace.pool())
        .await
        .expect("reading which workflow runs are present")
        .into_iter()
        .collect::<HashSet<Uuid>>()
    }

    async fn active_index_of(workspace: &WorkflowWorkspace, workspace_id: Uuid) -> i64 {
        let mut after = None;
        let mut index = 0_i64;

        loop {
            let ids = repository::active_workspace_ids(workspace.pool(), after, 500)
                .await
                .expect("listing the active workspaces");

            if let Some(offset) = ids.iter().position(|id| *id == workspace_id) {
                return index + offset as i64;
            }

            if ids.is_empty() {
                panic!("the seeded workspace is not part of the active workspace universe");
            }

            index += ids.len() as i64;
            after = ids.last().copied();
        }
    }

    async fn prime_partition(workspace: &WorkflowWorkspace, cache_key: &str, target: i64) {
        write_last_partition(
            workspace.state.redis.clone(),
            cache_key,
            (target - 1).rem_euclid(WORKFLOW_NUMBER_OF_PARTITIONS),
        )
        .await
        .expect("priming the sweep partition");
    }

    fn running_state() -> Value {
        json!({
            "flow": { "steps": [{ "id": "a", "type": "CODE" }] },
            "stepInfos": { "a": { "status": STEP_STATUS_RUNNING } }
        })
    }

    #[tokio::test]
    async fn the_sweep_only_reaches_the_workspaces_inside_its_partition() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let workspace_id = workspace.workspace_id();
        let cache_key =
            last_partition_cache_key(WORKFLOW_HANDLE_STALED_RUNS_LAST_PARTITION_CACHE_KEY);
        let queue = WorkflowRunQueue::new(workspace.state.redis.clone());
        let run_id = Uuid::new_v4();

        set_activation(&workspace, "ACTIVE").await;
        insert_run(
            &workspace,
            run_id,
            RUN_STATUS_ENQUEUED,
            &running_state(),
            None,
        )
        .await;
        age_run_column(
            &workspace,
            run_id,
            "enqueuedAt",
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS + 600,
        )
        .await;

        let index = active_index_of(&workspace, workspace_id).await;
        let jobs_key = run_id.to_string();

        prime_partition(
            &workspace,
            cache_key.as_str(),
            (index + 1) % WORKFLOW_NUMBER_OF_PARTITIONS,
        )
        .await;
        sweep_staled_runs_once(
            workspace.state.clone(),
            queue.clone(),
            WORKFLOW_NUMBER_OF_PARTITIONS,
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
        )
        .await
        .expect("the miss sweep");

        assert!(
            !queued_job_ids(&workspace)
                .await
                .iter()
                .any(|job| job == &jobs_key),
            "a workspace outside the swept partition must not be visited"
        );
        assert!(
            enqueued_age_secs(&workspace, run_id).await.unwrap_or(0)
                > WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
            "the missed partition must not claim the run"
        );

        prime_partition(
            &workspace,
            cache_key.as_str(),
            index % WORKFLOW_NUMBER_OF_PARTITIONS,
        )
        .await;
        let handled = sweep_staled_runs_once(
            workspace.state.clone(),
            queue.clone(),
            WORKFLOW_NUMBER_OF_PARTITIONS,
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
        )
        .await
        .expect("the hit sweep");

        assert_eq!(
            active_index_of(&workspace, workspace_id).await,
            index,
            "the active workspace universe moved while the sweep was running"
        );
        assert!(handled >= 1);
        assert!(queued_job_ids(&workspace)
            .await
            .iter()
            .any(|job| job == &jobs_key));
        assert_eq!(
            read_last_partition(workspace.state.redis.clone(), cache_key.as_str()).await,
            Some(index % WORKFLOW_NUMBER_OF_PARTITIONS)
        );

        set_activation(&workspace, "CREATED").await;
        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_workspace_without_any_matching_run_is_never_enqueued() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let queue = WorkflowRunQueue::new(workspace.state.redis.clone());
        let run_id = Uuid::new_v4();
        let jobs_key = run_id.to_string();

        insert_run(
            &workspace,
            run_id,
            RUN_STATUS_ENQUEUED,
            &running_state(),
            None,
        )
        .await;
        age_run_column(&workspace, run_id, "enqueuedAt", 0).await;

        let probe = probe_workspace(&workspace.state, workspace.workspace_id())
            .await
            .expect("probing a clean workspace");

        assert_eq!(probe, WorkspaceRecoveryProbe::default());
        assert!(!probe.any_matched());
        assert!(
            !check_and_handle_workspace(
                &workspace.state,
                &queue,
                workspace.workspace_id(),
                WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS
            )
            .await
            .expect("checking a clean workspace"),
            "a workspace whose four probes all miss must not be enqueued"
        );
        assert!(!queued_job_ids(&workspace)
            .await
            .iter()
            .any(|job| job == &jobs_key));

        age_run_column(
            &workspace,
            run_id,
            "enqueuedAt",
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS + 600,
        )
        .await;
        let probe = probe_workspace(&workspace.state, workspace.workspace_id())
            .await
            .expect("probing a stale workspace");

        assert!(probe.has_staled_runs);
        assert!(probe.any_matched());
        assert!(check_and_handle_workspace(
            &workspace.state,
            &queue,
            workspace.workspace_id(),
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS
        )
        .await
        .expect("checking a stale workspace"));
        assert!(queued_job_ids(&workspace)
            .await
            .iter()
            .any(|job| job == &jobs_key));

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn an_enqueued_run_without_an_enqueue_time_is_matched() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let run_id = Uuid::new_v4();

        insert_run(
            &workspace,
            run_id,
            RUN_STATUS_ENQUEUED,
            &running_state(),
            None,
        )
        .await;

        assert!(
            repository::has_staled_workflow_runs(
                workspace.pool(),
                workspace.workspace_id(),
                WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS
            )
            .await
            .expect("probing a run without an enqueue time"),
            "the reference takes an enqueued run whose enqueue time is missing"
        );

        let claimed = repository::claim_staled_workflow_runs(
            workspace.pool(),
            workspace.workspace_id(),
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
            &[run_id],
        )
        .await
        .expect("claiming a run without an enqueue time");
        let (status, enqueued_at, ended) = read_run(&workspace, run_id).await;

        assert_eq!(claimed, vec![run_id]);
        assert_eq!(status, RUN_STATUS_ENQUEUED);
        assert!(enqueued_at, "the claim stamps the enqueue time it needs");
        assert!(!ended);
        assert!(
            enqueued_age_secs(&workspace, run_id)
                .await
                .is_some_and(|age| age < 60),
            "a stamped enqueue cannot look staled to the next sweep"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_schema_held_by_another_session_answers_instead_of_blocking_the_leg() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let run_id = Uuid::new_v4();

        insert_run(
            &workspace,
            run_id,
            RUN_STATUS_RUNNING,
            &running_state(),
            None,
        )
        .await;

        let mut holder = workspace
            .pool()
            .begin()
            .await
            .expect("opening a second session over the workflow schema");

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT id FROM {} LIMIT 1",
            run_table(&workspace)
        )))
        .fetch_all(&mut *holder)
        .await
        .expect("reading the run table from the second session");

        let started = std::time::Instant::now();
        let dropped = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            drop_workflow_workspace(&workspace),
        )
        .await
        .expect("the drop must answer inside its deadline instead of waiting for the holder");
        let waited = started.elapsed();

        assert!(
            !dropped,
            "the drop cannot remove a schema a second session still holds: {waited:?}"
        );
        assert!(
            waited <= std::time::Duration::from_secs(25),
            "the bounded drop must not spend the leg waiting: {waited:?}"
        );

        holder.commit().await.expect("releasing the second session");

        assert!(
            drop_workflow_workspace(&workspace).await,
            "the same schema drops once the second session releases it"
        );

        let survived: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_namespace WHERE nspname = $1)")
                .bind(workspace.schema_name())
                .fetch_one(workspace.pool())
                .await
                .expect("asking whether the released workflow schema survived");

        assert!(
            !survived,
            "the released workflow schema is gone from pg_namespace: {waited:?}"
        );
    }

    #[tokio::test]
    async fn a_not_started_run_is_matched_through_the_text_status_comparison() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let run_id = Uuid::new_v4();

        insert_run(
            &workspace,
            run_id,
            RUN_STATUS_NOT_STARTED,
            &running_state(),
            None,
        )
        .await;

        assert!(repository::has_staled_workflow_runs(
            workspace.pool(),
            workspace.workspace_id(),
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS
        )
        .await
        .expect("probing for a not started run"));

        let found = repository::stale_workflow_run_ids(
            workspace.pool(),
            workspace.workspace_id(),
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
            None,
            WORKFLOW_RUN_RECOVERY_BATCH,
        )
        .await
        .expect("listing the staled runs");

        assert_eq!(found, vec![run_id]);

        let claimed = repository::claim_staled_workflow_runs(
            workspace.pool(),
            workspace.workspace_id(),
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
            found.as_slice(),
        )
        .await
        .expect("claiming the staled runs");

        assert_eq!(claimed, vec![run_id]);

        let (status, enqueued, ended) = read_run(&workspace, run_id).await;

        assert_eq!(status, RUN_STATUS_ENQUEUED);
        assert!(enqueued, "the claim must stamp the enqueue time");
        assert!(!ended);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn the_hour_threshold_leaves_a_recent_run_and_takes_an_older_one() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let run_id = Uuid::new_v4();

        assert_eq!(WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS, 3_600);

        insert_run(
            &workspace,
            run_id,
            RUN_STATUS_ENQUEUED,
            &running_state(),
            None,
        )
        .await;
        age_run_column(&workspace, run_id, "enqueuedAt", 1_800).await;

        assert!(
            !repository::has_staled_workflow_runs(
                workspace.pool(),
                workspace.workspace_id(),
                WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS
            )
            .await
            .expect("probing a thirty minute old run"),
            "a run enqueued half an hour ago is inside the reference threshold"
        );
        assert_eq!(
            repository::stale_workflow_run_ids(
                workspace.pool(),
                workspace.workspace_id(),
                WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
                None,
                WORKFLOW_RUN_RECOVERY_BATCH,
            )
            .await
            .expect("listing runs at the hour threshold"),
            Vec::<Uuid>::new()
        );
        assert_eq!(
            repository::stale_workflow_run_ids(
                workspace.pool(),
                workspace.workspace_id(),
                1_800 - 60,
                None,
                WORKFLOW_RUN_RECOVERY_BATCH,
            )
            .await
            .expect("listing runs at a shorter threshold"),
            vec![run_id]
        );

        age_run_column(&workspace, run_id, "enqueuedAt", 7_200).await;

        assert!(repository::has_staled_workflow_runs(
            workspace.pool(),
            workspace.workspace_id(),
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS
        )
        .await
        .expect("probing a two hour old run"));

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_stuck_stopping_run_is_finalized_as_stopped() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let run_id = Uuid::new_v4();

        insert_run(
            &workspace,
            run_id,
            RUN_STATUS_STOPPING,
            &running_state(),
            None,
        )
        .await;
        age_run_column(
            &workspace,
            run_id,
            "updatedAt",
            WORKFLOW_STUCK_STOPPING_RUNS_THRESHOLD_SECONDS + 600,
        )
        .await;

        assert!(repository::has_stuck_workflow_runs(
            workspace.pool(),
            workspace.workspace_id(),
            RUN_STATUS_STOPPING,
            WORKFLOW_STUCK_STOPPING_RUNS_THRESHOLD_SECONDS
        )
        .await
        .expect("probing for stuck stopping runs"));

        let finalized =
            handle_stuck_stopping_runs_for_workspace(&workspace.state, workspace.workspace_id())
                .await
                .expect("finalizing stuck stopping runs");
        let (status, _, ended) = read_run(&workspace, run_id).await;
        let still_stuck = repository::stuck_workflow_run_ids(
            workspace.pool(),
            workspace.workspace_id(),
            RUN_STATUS_STOPPING,
            WORKFLOW_STUCK_STOPPING_RUNS_THRESHOLD_SECONDS,
            None,
            WORKFLOW_RUN_RECOVERY_BATCH,
        )
        .await
        .expect("listing stuck stopping runs after the sweep");

        assert_eq!(finalized, 1);
        assert_eq!(status, RUN_STATUS_STOPPED);
        assert!(ended);
        assert_eq!(still_stuck, Vec::<Uuid>::new());

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_stuck_running_run_is_flagged_and_rechecked_instead_of_finalized() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let workspace_id = workspace.workspace_id();
        let queue = WorkflowRunQueue::new(workspace.state.redis.clone());
        let run_id = Uuid::new_v4();
        let cache_key = stuck_running_runs_monitor_cache_key(workspace_id);

        insert_run(
            &workspace,
            run_id,
            RUN_STATUS_RUNNING,
            &running_state(),
            None,
        )
        .await;
        age_run_column(
            &workspace,
            run_id,
            "updatedAt",
            WORKFLOW_STUCK_RUNNING_RUNS_THRESHOLD_SECONDS + 600,
        )
        .await;

        let first = handle_stuck_running_runs_for_workspace(&workspace.state, &queue, workspace_id)
            .await
            .expect("the first stuck running sweep");
        let (status, _, ended) = read_run(&workspace, run_id).await;
        let flags =
            read_flagged_stuck_running_runs(workspace.state.redis.clone(), cache_key.as_str())
                .await
                .expect("reading the stuck running flags");

        assert_eq!(first.runs_stuck, 1);
        assert_eq!(first.runs_flagged, 1);
        assert_eq!(first.false_positives, 0);
        assert_eq!(first.flags_written, 1);
        assert_eq!(
            status, RUN_STATUS_RUNNING,
            "the reference only monitors stuck running runs, it never finalizes them"
        );
        assert!(!ended);
        assert!(flags.contains_key(run_id.to_string().as_str()));

        let probe = probe_workspace(&workspace.state, workspace_id)
            .await
            .expect("probing a flagged workspace");

        assert!(probe.has_stuck_running_runs);
        assert!(probe.has_flagged_stuck_running_runs);

        age_run_column(&workspace, run_id, "updatedAt", 0).await;
        let probe = probe_workspace(&workspace.state, workspace_id)
            .await
            .expect("probing a workspace whose run is no longer stuck");

        assert!(
            !probe.has_stuck_running_runs,
            "a freshly updated run is inside the stuck running threshold"
        );
        assert!(
            probe.has_flagged_stuck_running_runs && probe.any_matched(),
            "the fourth probe keeps a flagged workspace inside the sweep"
        );

        let job = WorkflowRunJobData {
            workspace_id: workspace_id.to_string(),
            workflow_run_id: run_id.to_string(),
            awaited_step_output: None,
        };

        assert!(queue.enqueue(&job).await.expect("queueing a job"));

        let second =
            handle_stuck_running_runs_for_workspace(&workspace.state, &queue, workspace_id)
                .await
                .expect("the second stuck running sweep");
        let flags =
            read_flagged_stuck_running_runs(workspace.state.redis.clone(), cache_key.as_str())
                .await
                .expect("reading the stuck running flags again");

        assert_eq!(
            second.false_positives, 1,
            "a flagged run that got a queue job of its own disproves the flag"
        );
        assert_eq!(second.flags_written, 0);
        assert!(flags.is_empty());

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn retention_removes_old_runs_then_the_excess_of_each_workflow() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let workspace_id = workspace.workspace_id();
        let shared_workflow = Uuid::new_v4();
        let ancient = Uuid::new_v4();
        let kept = Uuid::new_v4();
        let excess = Uuid::new_v4();
        let workflow_less = Uuid::new_v4();
        let fixture = [ancient, kept, excess, workflow_less];

        for (run_id, workflow_id) in [
            (ancient, Some(shared_workflow)),
            (kept, Some(shared_workflow)),
            (excess, Some(shared_workflow)),
            (workflow_less, None),
        ] {
            insert_run(
                &workspace,
                run_id,
                RUN_STATUS_COMPLETED,
                &running_state(),
                workflow_id,
            )
            .await;
        }

        age_run_column(
            &workspace,
            ancient,
            "createdAt",
            WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS + 6,
        )
        .await;
        age_run_column(&workspace, excess, "createdAt", 6).await;
        age_run_column(&workspace, workflow_less, "createdAt", 12).await;

        assert!(repository::has_workflow_runs_to_clean(
            workspace.pool(),
            workspace_id,
            WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS,
            WORKFLOW_NUMBER_OF_RUNS_TO_KEEP
        )
        .await
        .expect("probing for runs to clean"));

        let deleted_old = repository::delete_old_workflow_runs(
            workspace.pool(),
            workspace_id,
            WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS,
            WORKFLOW_RUN_DELETE_BATCH_SIZE,
        )
        .await
        .expect("deleting the old runs");

        assert_eq!(deleted_old, 1);
        assert_eq!(
            present_run_ids(&workspace, &fixture).await,
            HashSet::from([kept, excess, workflow_less])
        );
        assert_eq!(
            repository::delete_old_workflow_runs(
                workspace.pool(),
                workspace_id,
                WORKFLOW_RUNS_TO_CLEAN_THRESHOLD_DAYS,
                WORKFLOW_RUN_DELETE_BATCH_SIZE,
            )
            .await
            .expect("deleting a second batch of old runs"),
            0
        );

        assert!(
            !repository::has_workflow_runs_to_clean(workspace.pool(), workspace_id, 14, 3)
                .await
                .expect("probing the retention gate at an equal count"),
            "the reference gate fires on a count strictly above the retained number"
        );
        assert!(
            repository::has_workflow_runs_to_clean(workspace.pool(), workspace_id, 14, 2)
                .await
                .expect("probing the retention gate above the retained count")
        );

        let deleted_excess = repository::delete_excess_workflow_runs(
            workspace.pool(),
            workspace_id,
            1,
            WORKFLOW_RUN_DELETE_BATCH_SIZE,
        )
        .await
        .expect("deleting the excess runs of each workflow");

        assert_eq!(deleted_excess, 1);
        assert_eq!(
            present_run_ids(&workspace, &fixture).await,
            HashSet::from([kept, workflow_less]),
            "the newest run of each workflow and every workflow-less run are kept"
        );

        let outcome = clean_workspace_runs(&workspace.state, workspace_id)
            .await
            .expect("running the retention job with the reference thresholds");

        assert_eq!(
            outcome,
            WorkflowRunRetentionOutcome::default(),
            "the reference thresholds leave a small set of recent runs alone"
        );
        assert_eq!(
            present_run_ids(&workspace, &[kept, workflow_less]).await,
            HashSet::from([kept, workflow_less])
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn the_sweep_universe_holds_active_workspaces_and_pages_without_repeats() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let workspace_id = workspace.workspace_id();
        let mut extras = Vec::new();

        for _ in 0..2 {
            let extra_id = Uuid::new_v4();
            let stem = extra_id.simple().to_string();

            sqlx::query(
                "INSERT INTO core.\"workspace\" (id, \"displayName\", \"inviteHash\", \
                 \"activationStatus\", subdomain, \"workspaceCustomApplicationId\", \
                 \"databaseSchema\", \"defaultRoleId\") \
                 SELECT $1, 'Universe Extra', $2, 'ACTIVE', $3, \
                        \"workspaceCustomApplicationId\", $4, \"defaultRoleId\" \
                 FROM core.\"workspace\" WHERE id = $5",
            )
            .bind(extra_id)
            .bind(Uuid::new_v4().to_string())
            .bind(format!("universe-{stem}"))
            .bind(format!("ws_universe_{stem}"))
            .bind(workspace_id)
            .execute(workspace.pool())
            .await
            .expect("seeding an active workspace beside the fixture");
            extras.push(extra_id);
        }

        set_activation(&workspace, "ACTIVE").await;
        let active = repository::active_workspace_ids(workspace.pool(), None, 500)
            .await
            .expect("listing the active workspaces");

        assert!(active.contains(&workspace_id));

        set_activation(&workspace, "CREATED").await;
        let created = repository::active_workspace_ids(workspace.pool(), None, 500)
            .await
            .expect("listing the workspaces of a created workspace");

        assert!(
            !created.contains(&workspace_id),
            "the reference cron sweeps activationStatus ACTIVE only"
        );

        set_activation(&workspace, "INACTIVE").await;
        let inactive = repository::active_workspace_ids(workspace.pool(), None, 500)
            .await
            .expect("listing the workspaces of an inactive workspace");

        assert!(!inactive.contains(&workspace_id));

        set_activation(&workspace, "ACTIVE").await;
        let mut paged = Vec::new();
        let mut after = None;

        for _ in 0..24 {
            let page = repository::active_workspace_ids(workspace.pool(), after, 1)
                .await
                .expect("paging the active workspaces one row at a time");
            let Some(next) = page.first().copied() else {
                break;
            };
            paged.push(next);
            after = Some(next);
        }

        assert!(paged.len() > 1);
        assert!(paged.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(
            paged.clone().into_iter().collect::<HashSet<Uuid>>().len(),
            paged.len(),
            "the id cursor must never revisit a workspace"
        );
        assert_eq!(
            paged.first().copied(),
            active.first().copied(),
            "the paged walk starts from the same workspace as the single query"
        );

        for extra_id in extras {
            sqlx::query("DELETE FROM core.\"workspace\" WHERE id = $1")
                .bind(extra_id)
                .execute(workspace.pool())
                .await
                .expect("removing the seeded active workspace");
        }

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_run_with_a_live_queue_job_is_left_for_its_job() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let workspace_id = workspace.workspace_id();
        let queue = WorkflowRunQueue::new(workspace.state.redis.clone());
        let run_id = Uuid::new_v4();
        let wake_run_id = Uuid::new_v4();
        let wake_id = Uuid::new_v4();
        let not_a_run_id = Uuid::new_v4();

        assert_eq!(
            in_flight_workflow_run_ids(&[
                run_id.to_string(),
                format!("{wake_run_id}:wake:{wake_id}"),
                format!("{not_a_run_id}-suffix"),
                String::from("plain"),
                String::new(),
            ]),
            HashSet::from([wake_run_id.to_string(), run_id.to_string()])
        );

        let job = WorkflowRunJobData {
            workspace_id: workspace_id.to_string(),
            workflow_run_id: run_id.to_string(),
            awaited_step_output: None,
        };

        assert!(queue.enqueue(&job).await.expect("queueing the live job"));

        let live = queue
            .in_flight_workflow_run_ids()
            .await
            .expect("reading the in-flight run ids");

        assert!(live.contains(run_id.to_string().as_str()));

        insert_run(
            &workspace,
            run_id,
            RUN_STATUS_ENQUEUED,
            &running_state(),
            None,
        )
        .await;
        age_run_column(
            &workspace,
            run_id,
            "enqueuedAt",
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS + 600,
        )
        .await;

        let lost_run_id = Uuid::new_v4();

        insert_run(
            &workspace,
            lost_run_id,
            RUN_STATUS_ENQUEUED,
            &running_state(),
            None,
        )
        .await;
        age_run_column(
            &workspace,
            lost_run_id,
            "enqueuedAt",
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS + 600,
        )
        .await;

        let outcome = handle_staled_runs_for_workspace(
            &workspace.state,
            &queue,
            workspace_id,
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
        )
        .await
        .expect("reconciling a run whose job is still live");
        let age_after = enqueued_age_secs(&workspace, run_id).await;
        let lost_age_after = enqueued_age_secs(&workspace, lost_run_id).await;
        let jobs = queued_job_ids(&workspace).await;
        let live_key = run_id.to_string();
        let lost_key = lost_run_id.to_string();

        assert_eq!(outcome.runs_stale, 2);
        assert_eq!(
            outcome.jobs_requeued, 1,
            "only the run without a queue job is the sweep's to recover"
        );
        assert_eq!(outcome.runs_failed, 0);
        assert!(
            jobs.iter().any(|job| job == &live_key),
            "the run that already had a job keeps its own job"
        );
        assert!(jobs.iter().any(|job| job == &lost_key));
        assert!(
            age_after.unwrap_or(0) > WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
            "the deduped run must keep the enqueue time it already had"
        );
        assert!(
            lost_age_after.unwrap_or(i64::MAX) < 60,
            "the recovered run must be re-stamped with a fresh enqueue time"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn the_claim_reapplies_the_staled_predicate_to_the_batch_it_was_given() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let workspace_id = workspace.workspace_id();
        let stale_enqueued = Uuid::new_v4();
        let fresh_enqueued = Uuid::new_v4();
        let not_started = Uuid::new_v4();

        insert_run(
            &workspace,
            stale_enqueued,
            RUN_STATUS_ENQUEUED,
            &running_state(),
            None,
        )
        .await;
        insert_run(
            &workspace,
            fresh_enqueued,
            RUN_STATUS_ENQUEUED,
            &running_state(),
            None,
        )
        .await;
        age_run_column(&workspace, fresh_enqueued, "enqueuedAt", 0).await;
        insert_run(
            &workspace,
            not_started,
            RUN_STATUS_NOT_STARTED,
            &running_state(),
            None,
        )
        .await;
        age_run_column(&workspace, stale_enqueued, "enqueuedAt", 7_200).await;
        age_run_column(&workspace, not_started, "createdAt", 3).await;

        assert_eq!(
            repository::claim_staled_workflow_runs(workspace.pool(), workspace_id, 3_600, &[])
                .await
                .expect("claiming an empty batch"),
            Vec::<Uuid>::new()
        );

        let claimed = repository::claim_staled_workflow_runs(
            workspace.pool(),
            workspace_id,
            WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
            &[fresh_enqueued, stale_enqueued, not_started, Uuid::new_v4()],
        )
        .await
        .expect("claiming a mixed batch");
        let fresh_age = enqueued_age_secs(&workspace, fresh_enqueued).await;

        assert_eq!(
            claimed,
            vec![stale_enqueued, not_started],
            "the reference re-applies the whole staled predicate inside the update"
        );
        assert!(
            fresh_age.unwrap_or(i64::MAX) < 60,
            "a run that stopped matching the predicate keeps its own enqueue time"
        );

        let (stale_status, stale_enqueued_at, stale_ended) =
            read_run(&workspace, stale_enqueued).await;
        let (not_started_status, not_started_enqueued_at, not_started_ended) =
            read_run(&workspace, not_started).await;

        assert_eq!(stale_status, RUN_STATUS_ENQUEUED);
        assert!(stale_enqueued_at);
        assert!(!stale_ended);
        assert_eq!(not_started_status, RUN_STATUS_ENQUEUED);
        assert!(not_started_enqueued_at);
        assert!(!not_started_ended);

        assert_eq!(
            repository::claim_staled_workflow_runs(
                workspace.pool(),
                workspace_id,
                WORKFLOW_STALED_RUNS_THRESHOLD_SECONDS,
                &[stale_enqueued, not_started],
            )
            .await
            .expect("claiming the same batch twice"),
            Vec::<Uuid>::new(),
            "a claimed run no longer matches the staled predicate"
        );

        drop_workflow_workspace(&workspace).await;
    }
}
