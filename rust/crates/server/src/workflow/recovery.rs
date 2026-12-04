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

        if still_flagged.contains_key(run_id.as_str()) || in_flight.contains(run_id.as_str()) {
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
