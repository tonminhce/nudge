use std::time::Duration;

use chrono::Utc;
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use uuid::Uuid;

use crate::permissions::records_permissions_for_workflow_trigger;
use crate::query::entry::workspace_cache::cached_workspace;
use crate::query::runner::find_many;
use crate::query::runner::FindManyArgs;
use crate::state::AppState;
use crate::workflow::condition_service::resolve_application_role_id;
use crate::workflow::condition_service::ConditionPermissionContext;
use crate::workflow::dispatcher::WorkflowRecordEventBatch;
use crate::workflow::executor::WORKFLOW_RUN_POLL_INTERVAL_MS;
use crate::workflow::pending_wake_up::arm_wake_up;
use crate::workflow::pending_wake_up::build_default_wait_result;
use crate::workflow::pending_wake_up::build_pending_wake_up_event;
use crate::workflow::pending_wake_up::build_pending_wake_up_outcome;
use crate::workflow::pending_wake_up::claim_wake_up;
use crate::workflow::pending_wake_up::compute_pending_wake_up_retry_delay_ms;
use crate::workflow::pending_wake_up::does_event_match;
use crate::workflow::pending_wake_up::find_answer_wake_up;
use crate::workflow::pending_wake_up::find_event_wake_ups;
use crate::workflow::pending_wake_up::find_overdue_wake_ups;
use crate::workflow::pending_wake_up::find_wake_up;
use crate::workflow::pending_wake_up::owner_state_of;
use crate::workflow::pending_wake_up::pending_wake_up_delay_ms;
use crate::workflow::pending_wake_up::rearm_wake_up;
use crate::workflow::pending_wake_up::restrict_event_to_readable_record;
use crate::workflow::pending_wake_up::wake_up_is_overdue;
use crate::workflow::pending_wake_up::OwnerWaitingState;
use crate::workflow::pending_wake_up::PendingWakeUpRow;
use crate::workflow::pending_wake_up::WakeAnswer;
use crate::workflow::pending_wake_up::WakeCondition;
use crate::workflow::pending_wake_up::WakeEvent;
use crate::workflow::pending_wake_up::OWNER_TYPE_WORKFLOW_STEP;
use crate::workflow::pending_wake_up::OVERDUE_GRACE_INTERVAL;
use crate::workflow::pending_wake_up::OVERDUE_WAKE_UPS_BATCH_SIZE;
use crate::workflow::pending_wake_up::RECORD_READ_MAX_ATTEMPTS;
use crate::workflow::queue::AwaitedStepOutput;
use crate::workflow::queue::ClaimedWorkflowWakeJob;
use crate::workflow::queue::WorkflowRunJobData;
use crate::workflow::queue::WorkflowRunQueue;
use crate::workflow::queue::WorkflowWakeClaim;
use crate::workflow::queue::WorkflowWakeJobData;
use crate::workflow::queue::WorkflowWakeQueue;
use crate::workflow::repository::load_workflow_run;
use crate::workflow::repository::WorkflowRunRecord;
use crate::workflow::runner::machine::RunMachine;

pub const WORKFLOW_WAKE_JOB_EVENT: &str = "Workflow Wake Job";
pub const WORKFLOW_WAKE_CLAIMS_PER_TICK: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WakeDispatch {
    Completed(String),
    RetryLater { delay_ms: u64 },
    ReadAgain { delay_ms: u64 },
    Rescheduled { wake_up_id: Uuid, delay_ms: u64 },
    Requeued,
    Dropped(String),
}

fn parse_uuid(value: &str) -> Option<Uuid> {
    Uuid::parse_str(value).ok()
}

fn now_millis() -> i64 {
    Utc::now().timestamp_millis()
}

pub async fn arm_step_wait(
    state: &AppState,
    workspace_id: Uuid,
    workflow_run_id: Uuid,
    step_id: &str,
    wait: &Value,
) -> Result<Option<Uuid>, String> {
    let Some(condition) = WakeCondition::from_wait(wait) else {
        return Ok(None);
    };
    let row = arm_wake_up(
        &state.core_pool,
        workspace_id,
        workflow_run_id,
        step_id,
        &condition,
        None,
    )
    .await?;

    if let Some(resume_at_ms) = condition.resume_at_ms() {
        let queue = WorkflowWakeQueue::new(state.redis.clone());
        let job = WorkflowWakeJobData::new(workspace_id, row.id);
        let delay_ms = pending_wake_up_delay_ms(Some(resume_at_ms), now_millis());

        queue
            .enqueue_delayed(&job, delay_ms)
            .await
            .map_err(|error| error.to_string())?;
    }

    Ok(Some(row.id))
}

pub async fn cancel_run_waits(
    state: &AppState,
    workspace_id: Uuid,
    workflow_run_id: Uuid,
) -> Result<usize, String> {
    crate::workflow::pending_wake_up::cancel_run_waits(
        &state.core_pool,
        workspace_id,
        workflow_run_id,
    )
    .await
}

fn event_name_parts(event_name: &str) -> Option<(&str, &str)> {
    let (object_name, action) = event_name.split_once('.')?;

    if object_name.is_empty() || action.is_empty() {
        return None;
    }

    Some((object_name, action))
}

pub async fn readable_event_record(
    state: &AppState,
    workspace_id: Uuid,
    application_id: Option<Uuid>,
    event: &WakeEvent,
) -> Result<Option<Value>, String> {
    let Some((object_name, action)) = event_name_parts(event.event_name.as_str()) else {
        return Ok(None);
    };
    let Some(application_id) = application_id else {
        return Ok(None);
    };
    let cached = cached_workspace(state, workspace_id)
        .await
        .map_err(|error| error.message)?;
    let maps = cached.maps();
    let Some(object_metadata) = maps
        .object_metadata_maps
        .by_universal_identifier
        .values()
        .find(|object| object.name_singular == object_name)
    else {
        return Err(format!(
            "the {object_name} object is missing from the workspace metadata"
        ));
    };
    let role_id = resolve_application_role_id(&state.core_pool, workspace_id, application_id)
        .await
        .map_err(|error| error.to_string())?;
    let Some(role_id) = role_id else {
        return Ok(None);
    };
    let permissions =
        records_permissions_for_workflow_trigger(state, workspace_id, role_id, application_id)
            .await
            .map_err(|error| error.to_string())?;
    let context = ConditionPermissionContext::build(maps, workspace_id, permissions)
        .map_err(|error| error.to_string())?;
    let reads_a_deleted_record = matches!(action, "deleted" | "destroyed");
    let mut filter = Map::new();

    filter.insert(
        String::from("id"),
        json!({ "eq": event.record_id.clone() }),
    );

    if reads_a_deleted_record {
        filter.insert(String::from("deletedAt"), json!({ "is": "NOT_NULL" }));
    }

    let args = FindManyArgs {
        filter: Some(Value::Object(filter)),
        first: Some(1),
        with_deleted: reads_a_deleted_record,
        should_bypass_query_max_records: true,
        ..FindManyArgs::default()
    };
    let page = find_many(
        &state.core_pool,
        &context.schema,
        object_name,
        &args,
        false,
        &[],
    )
    .await
    .map_err(|error| error.to_string())?;

    Ok(page.records.into_iter().next())
}

pub async fn schedule_event_wake_ups(
    state: &AppState,
    batch: &WorkflowRecordEventBatch,
) -> Result<usize, String> {
    let event_name = batch.event_name();
    let rows = find_event_wake_ups(&state.core_pool, batch.workspace_id, event_name.as_str())
        .await
        .map_err(|error| error.to_string())?;

    if rows.is_empty() {
        return Ok(0);
    }

    let queue = WorkflowWakeQueue::new(state.redis.clone());
    let now_ms = now_millis();
    let mut scheduled = 0_usize;

    for row in rows {
        if wake_up_is_overdue(&row, now_ms) {
            continue;
        }

        let Some(condition @ WakeCondition::Event { .. }) = row.parsed_condition() else {
            continue;
        };
        let Some(matched) = batch
            .events
            .iter()
            .find(|event| does_event_match(&condition, event))
        else {
            continue;
        };
        let event = build_pending_wake_up_event(event_name.as_str(), matched);
        let job = WorkflowWakeJobData {
            event: Some(event.to_json()),
            ..WorkflowWakeJobData::new(batch.workspace_id, row.id)
        };

        if queue.enqueue(&job).await.map_err(|error| error.to_string())? {
            scheduled += 1;
        }
    }

    Ok(scheduled)
}

pub async fn resolve_answer_wake_up(
    state: &AppState,
    workspace_id: Uuid,
    thread_id: &str,
    tool_call_id: &str,
    answer: &WakeAnswer,
) -> Result<Option<Uuid>, String> {
    let Some(row) =
        find_answer_wake_up(&state.core_pool, workspace_id, thread_id, tool_call_id).await?
    else {
        return Ok(None);
    };
    let queue = WorkflowWakeQueue::new(state.redis.clone());
    let job = WorkflowWakeJobData {
        answer: Some(answer.to_json()),
        ..WorkflowWakeJobData::new(workspace_id, row.id)
    };

    queue.enqueue(&job).await.map_err(|error| error.to_string())?;

    Ok(Some(row.id))
}

pub async fn resolve_wake_job(
    state: &AppState,
    claimed: &ClaimedWorkflowWakeJob,
) -> WakeDispatch {
    let Some(workspace_id) = parse_uuid(claimed.job.workspace_id.as_str()) else {
        return WakeDispatch::Dropped(format!(
            "wake job {} carries a workspace id that is not a uuid",
            claimed.id
        ));
    };
    let Some(wake_up_id) = parse_uuid(claimed.job.wake_up_id.as_str()) else {
        return WakeDispatch::Dropped(format!(
            "wake job {} carries a wake-up id that is not a uuid",
            claimed.id
        ));
    };
    let row = match find_wake_up(&state.core_pool, workspace_id, wake_up_id).await {
        Ok(Some(row)) => row,
        Ok(None) => return WakeDispatch::Completed(String::from("the wake-up is already resolved")),
        Err(error) => {
            tracing::warn!(
                wake_up_id = %wake_up_id,
                error = error.as_str(),
                WORKFLOW_WAKE_JOB_EVENT,
                "reading the wake-up failed, the job goes back to the queue"
            );

            return WakeDispatch::Requeued;
        }
    };
    let Some(condition) = row.parsed_condition() else {
        return WakeDispatch::Dropped(format!(
            "wake-up {} carries a condition that cannot be parsed",
            row.id
        ));
    };
    let record = match load_workflow_run(&state.core_pool, workspace_id, row.owner_id).await {
        Ok(Some(record)) => record,
        Ok(None) => {
            let _ = claim_wake_up(&state.core_pool, workspace_id, row.id).await;

            return WakeDispatch::Completed(format!(
                "run {} behind wake-up {} no longer exists",
                row.owner_id, row.id
            ));
        }
        Err(error) => {
            tracing::warn!(
                wake_up_id = %row.id,
                error = error.to_string().as_str(),
                WORKFLOW_WAKE_JOB_EVENT,
                "reading the waiting run failed, the job goes back to the queue"
            );

            return WakeDispatch::Requeued;
        }
    };
    let machine = RunMachine::new(
        row.owner_id.to_string(),
        record.status.clone(),
        record.state.clone(),
    );

    match owner_state_of(&machine, row.owner_key.as_str()) {
        OwnerWaitingState::NotReady => WakeDispatch::RetryLater {
            delay_ms: compute_pending_wake_up_retry_delay_ms(claimed.job.attempt),
        },
        OwnerWaitingState::Gone => {
            let _ = claim_wake_up(&state.core_pool, workspace_id, row.id).await;

            WakeDispatch::Completed(format!(
                "run {} stopped waiting on step {}",
                row.owner_id, row.owner_key
            ))
        }
        OwnerWaitingState::Waiting => {
            resolve_waiting_step(state, workspace_id, claimed, &row, &condition, &record).await
        }
    }
}

async fn resolve_waiting_step(
    state: &AppState,
    workspace_id: Uuid,
    claimed: &ClaimedWorkflowWakeJob,
    row: &PendingWakeUpRow,
    condition: &WakeCondition,
    record: &WorkflowRunRecord,
) -> WakeDispatch {
    let mut event: Option<WakeEvent> = None;

    if claimed.job.event.is_some() {
        let Some(raw) = claimed.job.event.as_ref().and_then(WakeEvent::from_json) else {
            return WakeDispatch::Dropped(format!(
                "wake-up {} carries an event the resolver cannot read",
                row.id
            ));
        };
        let readable = match readable_event_record(
            state,
            workspace_id,
            record.application_id,
            &raw,
        )
        .await
        {
            Ok(readable) => readable,
            Err(error) => {
                tracing::warn!(
                    wake_up_id = %row.id,
                    error = error.as_str(),
                    WORKFLOW_WAKE_JOB_EVENT,
                    "the event record of the wake-up could not be read"
                );

                None
            }
        };

        let Some(readable) = readable else {
            if claimed.job.record_read_attempt >= RECORD_READ_MAX_ATTEMPTS {
                return WakeDispatch::Dropped(format!(
                    "wake-up {} keeps waiting: its {} record stayed unreadable after {} reads",
                    row.id,
                    raw.event_name,
                    RECORD_READ_MAX_ATTEMPTS
                ));
            }

            return WakeDispatch::ReadAgain {
                delay_ms: compute_pending_wake_up_retry_delay_ms(
                    claimed.job.record_read_attempt,
                ),
            };
        };

        event = Some(restrict_event_to_readable_record(&raw, &readable));
    }

    let answer = claimed.job.answer.as_ref().and_then(WakeAnswer::from_json);

    if matches!(condition, WakeCondition::Answer { .. }) && answer.is_none() {
        return reschedule_answer_wait(state, workspace_id, row).await;
    }

    let outcome = build_pending_wake_up_outcome(condition, event, answer);
    let wait_result = build_default_wait_result(&outcome);
    let claimed_row = match claim_wake_up(&state.core_pool, workspace_id, row.id).await {
        Ok(Some(claimed_row)) => claimed_row,
        Ok(None) => {
            return WakeDispatch::Completed(format!(
                "wake-up {} was resolved by another job",
                row.id
            ))
        }
        Err(error) => return WakeDispatch::Dropped(error),
    };
    let queue = WorkflowRunQueue::new(state.redis.clone());
    let job = WorkflowRunJobData {
        workspace_id: workspace_id.to_string(),
        workflow_run_id: claimed_row.owner_id.to_string(),
        awaited_step_output: Some(AwaitedStepOutput {
            step_id: claimed_row.owner_key.clone(),
            wake_up_id: claimed_row.id.to_string(),
            action_output: wait_result,
        }),
    };

    match queue.enqueue(&job).await {
        Ok(true) => WakeDispatch::Completed(format!(
            "step {} of run {} resumed with its wait result",
            claimed_row.owner_key, claimed_row.owner_id
        )),
        Ok(false) => WakeDispatch::Completed(format!(
            "run {} already has a job resuming step {}",
            claimed_row.owner_id, claimed_row.owner_key
        )),
        Err(error) => WakeDispatch::Dropped(error.to_string()),
    }
}

async fn reschedule_answer_wait(
    state: &AppState,
    workspace_id: Uuid,
    row: &PendingWakeUpRow,
) -> WakeDispatch {
    let Some(expires_at) = row.resume_at else {
        return WakeDispatch::Dropped(format!(
            "wake-up {} waits for an answer with no expiry to rearm it",
            row.id
        ));
    };

    if expires_at <= Utc::now() {
        let _ = claim_wake_up(&state.core_pool, workspace_id, row.id).await;

        return WakeDispatch::Completed(format!(
            "wake-up {} timed out waiting for its answer",
            row.id
        ));
    }

    let delay_ms = pending_wake_up_delay_ms(Some(expires_at.timestamp_millis()), now_millis());

    match rearm_wake_up(&state.core_pool, workspace_id, row.id, &expires_at).await {
        Ok(Some(next_id)) => WakeDispatch::Rescheduled {
            wake_up_id: next_id,
            delay_ms,
        },
        Ok(None) => WakeDispatch::Completed(format!(
            "wake-up {} was claimed before it rearmed",
            row.id
        )),
        Err(error) => WakeDispatch::Dropped(error),
    }
}

pub async fn drain_workflow_wake_queue(
    state: &AppState,
    queue: &WorkflowWakeQueue,
) -> Result<Vec<WakeDispatch>, String> {
    let mut dispatches = Vec::new();

    for _ in 0..WORKFLOW_WAKE_CLAIMS_PER_TICK {
        let lease_token = Uuid::new_v4().to_string();
        let claimed = match queue.claim(lease_token.as_str()).await {
            Ok(WorkflowWakeClaim::Job(claimed)) => claimed,
            Ok(WorkflowWakeClaim::Empty) => break,
            Ok(WorkflowWakeClaim::Exhausted {
                wake_up_id,
                attempts,
            }) => {
                tracing::warn!(
                    wake_up_id = wake_up_id.as_str(),
                    attempts,
                    WORKFLOW_WAKE_JOB_EVENT,
                    "the wake job ran out of queue attempts"
                );

                continue;
            }
            Err(error) => return Err(error.to_string()),
        };
        let dispatch = resolve_wake_job(state, &claimed).await;

        apply_wake_dispatch(queue, &claimed, &dispatch).await;
        dispatches.push(dispatch);
    }

    Ok(dispatches)
}

async fn apply_wake_dispatch(
    queue: &WorkflowWakeQueue,
    claimed: &ClaimedWorkflowWakeJob,
    dispatch: &WakeDispatch,
) {
    match dispatch {
        WakeDispatch::Completed(outcome) => {
            let _ = queue.finish(claimed, outcome.as_str()).await;
        }
        WakeDispatch::Dropped(message) => {
            tracing::warn!(
                job_id = claimed.id.as_str(),
                message = message.as_str(),
                WORKFLOW_WAKE_JOB_EVENT,
                "the wake job gave up on its wake-up"
            );
            let _ = queue.finish(claimed, "dropped").await;
        }
        WakeDispatch::Requeued => {
            let _ = queue.release(claimed, true).await;
        }
        WakeDispatch::RetryLater { delay_ms } => {
            let _ = queue.finish(claimed, "owner-not-ready").await;
            let mut rearm = claimed.job.clone();
            rearm.attempt = rearm.attempt.saturating_add(1);

            let _ = queue.enqueue_delayed(&rearm, *delay_ms).await;
        }
        WakeDispatch::ReadAgain { delay_ms } => {
            let _ = queue.finish(claimed, "record-not-readable").await;
            let mut rearm = claimed.job.clone();
            rearm.record_read_attempt = rearm.record_read_attempt.saturating_add(1);

            let _ = queue.enqueue_delayed(&rearm, *delay_ms).await;
        }
        WakeDispatch::Rescheduled {
            wake_up_id,
            delay_ms,
        } => {
            let _ = queue.finish(claimed, "rearmed").await;
            let Ok(workspace_id) = Uuid::parse_str(claimed.job.workspace_id.as_str()) else {
                return;
            };
            let rearm = WorkflowWakeJobData::new(workspace_id, *wake_up_id);

            let _ = queue.enqueue_delayed(&rearm, *delay_ms).await;
        }
    }
}

pub async fn run_workflow_wake_job_consumer(state: AppState) {
    let queue = WorkflowWakeQueue::new(state.redis.clone());
    let mut interval = tokio::time::interval(Duration::from_millis(WORKFLOW_RUN_POLL_INTERVAL_MS));

    loop {
        interval.tick().await;

        if let Err(error) = drain_workflow_wake_queue(&state, &queue).await {
            tracing::warn!(
                error = error.as_str(),
                WORKFLOW_WAKE_JOB_EVENT,
                "draining the workflow wake queue failed, retrying next tick"
            );
        }
    }
}

pub async fn sweep_overdue_wake_ups(state: &AppState) -> Result<usize, String> {
    let rows = find_overdue_wake_ups(&state.core_pool, OVERDUE_GRACE_INTERVAL, OVERDUE_WAKE_UPS_BATCH_SIZE)
        .await
        .map_err(|error| error.to_string())?;
    let queue = WorkflowWakeQueue::new(state.redis.clone());
    let mut rescheduled = 0_usize;

    for row in rows {
        if row.owner_type != OWNER_TYPE_WORKFLOW_STEP {
            continue;
        }

        let job = WorkflowWakeJobData {
            dedup_id: Some(format!("overdue-pending-wake-up-{}", row.id)),
            ..WorkflowWakeJobData::new(row.workspace_id, row.id)
        };

        if queue.enqueue(&job).await.map_err(|error| error.to_string())? {
            rescheduled += 1;
        }
    }

    Ok(rescheduled)
}
