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
use crate::workflow::pending_wake_up::OVERDUE_GRACE_INTERVAL;
use crate::workflow::pending_wake_up::OVERDUE_WAKE_UPS_BATCH_SIZE;
use crate::workflow::pending_wake_up::OWNER_TYPE_WORKFLOW_STEP;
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
pub const WORKFLOW_WAKE_SWEEP_INTERVAL_SECONDS: u64 = 300;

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

    filter.insert(String::from("id"), json!({ "eq": event.record_id.clone() }));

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
        object_metadata.name_singular.as_str(),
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

        if queue
            .enqueue(&job)
            .await
            .map_err(|error| error.to_string())?
        {
            scheduled += 1;
        }
    }

    Ok(scheduled)
}

pub async fn resolve_wake_job(state: &AppState, claimed: &ClaimedWorkflowWakeJob) -> WakeDispatch {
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
        Ok(None) => {
            return WakeDispatch::Completed(String::from("the wake-up is already resolved"))
        }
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
        let readable =
            match readable_event_record(state, workspace_id, record.application_id, &raw).await {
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
                    row.id, raw.event_name, RECORD_READ_MAX_ATTEMPTS
                ));
            }

            return WakeDispatch::ReadAgain {
                delay_ms: compute_pending_wake_up_retry_delay_ms(claimed.job.record_read_attempt),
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
        Ok(None) => {
            WakeDispatch::Completed(format!("wake-up {} was claimed before it rearmed", row.id))
        }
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

pub async fn run_overdue_wake_up_sweeper(state: AppState) {
    let mut interval =
        tokio::time::interval(Duration::from_secs(WORKFLOW_WAKE_SWEEP_INTERVAL_SECONDS));

    loop {
        interval.tick().await;

        if let Err(error) = sweep_overdue_wake_ups(&state).await {
            tracing::warn!(
                error = error.as_str(),
                WORKFLOW_WAKE_JOB_EVENT,
                "sweeping the overdue wake-ups failed, retrying next tick"
            );
        }
    }
}

pub async fn sweep_overdue_wake_ups(state: &AppState) -> Result<usize, String> {
    let rows = find_overdue_wake_ups(
        &state.core_pool,
        OVERDUE_GRACE_INTERVAL,
        OVERDUE_WAKE_UPS_BATCH_SIZE,
    )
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

        if queue
            .enqueue(&job)
            .await
            .map_err(|error| error.to_string())?
        {
            rescheduled += 1;
        }
    }

    Ok(rescheduled)
}

#[cfg(test)]
mod db_tests {
    use serde_json::json;

    use super::*;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use crate::workflow::dispatcher::WorkflowTriggerDispatcher;
    use crate::workflow::queue::WorkflowRunClaim;
    use crate::workflow::queue::WORKFLOW_WAKE_QUEUE_PREFIX;
    use crate::workflow::repository::build_workflow_run_state;
    use crate::workflow::repository::create_workflow_run;
    use crate::workflow::repository::persist_workflow_run_progress;
    use crate::workflow::repository::WorkflowRunProgress;
    use crate::workflow::repository::WorkflowRunRequest;
    use crate::workflow::runner::status::RUN_STATUS_RUNNING;
    use crate::workflow::runner::status::STEP_STATUS_PENDING;
    use crate::workflow::test_support::clear_queue;
    use crate::workflow::test_support::drop_workflow_workspace;
    use crate::workflow::test_support::insert_person;
    use crate::workflow::test_support::queued_job_ids;
    use crate::workflow::test_support::seed_workflow_version;
    use crate::workflow::test_support::seeded_workflow_workspace;
    use crate::workflow::test_support::update_event;
    use crate::workflow::test_support::WorkflowWorkspace;

    async fn wake_job_ids(workspace: &WorkflowWorkspace) -> Vec<String> {
        let mut connection = workspace
            .state
            .redis
            .get_multiplexed_async_connection()
            .await
            .expect("connecting the wake queue");
        let key = format!("{WORKFLOW_WAKE_QUEUE_PREFIX}:jobs");

        redis::cmd("HKEYS")
            .arg(key)
            .query_async::<Vec<String>>(&mut connection)
            .await
            .expect("reading the queued wake jobs")
    }

    async fn clear_wake_queue(workspace: &WorkflowWorkspace) {
        let mut connection = workspace
            .state
            .redis
            .get_multiplexed_async_connection()
            .await
            .expect("connecting the wake queue");

        for suffix in ["jobs", "due", "attempts", "leases"] {
            let _: i64 = redis::cmd("DEL")
                .arg(format!("{WORKFLOW_WAKE_QUEUE_PREFIX}:{suffix}"))
                .query_async(&mut connection)
                .await
                .expect("clearing the wake queue");
        }
    }

    async fn seed_waiting_run(workspace: &WorkflowWorkspace, name: &str) -> Uuid {
        let steps = json!([{ "id": "step-1", "type": "WAIT" }]);
        let (workflow_id, version_id) =
            seed_workflow_version(workspace, name, "ACTIVE", None, steps.clone()).await;
        let trigger = json!({ "type": "MANUAL", "settings": {} });
        let run_id = Uuid::new_v4();
        let creation = create_workflow_run(
            workspace.pool(),
            &WorkflowRunRequest {
                workspace_id: workspace.workspace_id(),
                core_workflow_id: workflow_id,
                core_workflow_version_id: version_id,
                application_id: workspace.application_id,
                workflow_name: Some(name.to_string()),
                trigger: trigger.clone(),
                steps: steps.clone(),
                trigger_payload: json!({}),
                workflow_run_id: run_id,
            },
        )
        .await
        .expect("creating the run of the waiting workflow");

        assert!(creation.created, "the run id must not collide");

        let mut state = build_workflow_run_state(&trigger, &steps, &json!({}), None);
        state["stepInfos"]["step-1"]["status"] = json!(STEP_STATUS_PENDING);

        persist_workflow_run_progress(
            workspace.pool(),
            workspace.workspace_id(),
            run_id,
            &WorkflowRunProgress {
                status: String::from(RUN_STATUS_RUNNING),
                state,
                step_logs: json!([]),
                finished: false,
            },
        )
        .await
        .expect("moving the run onto its waiting step");

        run_id
    }

    fn person_batch(workspace: &WorkflowWorkspace, events: Vec<Value>) -> WorkflowRecordEventBatch {
        WorkflowRecordEventBatch::new(
            workspace.workspace_id(),
            workspace.person_object_id,
            "person",
            "updated",
            events,
        )
    }

    #[tokio::test]
    async fn a_time_wait_queues_a_wake_job_and_the_consumer_resumes_the_run() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let run_id = seed_waiting_run(&workspace, "Wait for a date").await;

        clear_queue(&workspace).await;
        clear_wake_queue(&workspace).await;

        let wake_up_id = arm_step_wait(
            &workspace.state,
            workspace.workspace_id(),
            run_id,
            "step-1",
            &json!({ "type": "TIME", "resumeAt": "2020-01-01T00:00:00.000Z" }),
        )
        .await
        .expect("arming the time wait")
        .expect("a TIME wait is a wake-able condition");

        assert_eq!(
            wake_job_ids(&workspace).await,
            vec![format!("{wake_up_id}:0:0")],
            "the past resume time must enqueue the wake job with no delay"
        );

        let wake_queue = WorkflowWakeQueue::new(workspace.state.redis.clone());
        let dispatches = drain_workflow_wake_queue(&workspace.state, &wake_queue)
            .await
            .expect("draining the wake queue");

        assert!(
            matches!(&dispatches[..], [WakeDispatch::Completed(_)]),
            "{dispatches:?}"
        );
        assert!(
            find_wake_up(
                &workspace.state.core_pool,
                workspace.workspace_id(),
                wake_up_id
            )
            .await
            .expect("reading the wake-up after the consumer ran")
            .is_none(),
            "the consumer claims the wake-up row away"
        );
        assert_eq!(
            queued_job_ids(&workspace).await,
            vec![format!("{run_id}:wake:{wake_up_id}")],
            "the resumed run is keyed apart from a cold run of the same id"
        );

        let run_queue = WorkflowRunQueue::new(workspace.state.redis.clone());
        let claimed = match run_queue
            .claim("lease-1")
            .await
            .expect("claiming the run job")
        {
            WorkflowRunClaim::Job(claimed) => claimed,
            claim => panic!("the wake consumer must queue the run, got {claim:?}"),
        };
        let awaited = claimed
            .job
            .awaited_step_output
            .expect("the run job carries the output of the awaited step");

        assert_eq!(awaited.step_id, "step-1");
        assert_eq!(awaited.wake_up_id, wake_up_id.to_string());
        assert_eq!(awaited.action_output, json!({ "success": true }));

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn the_overdue_sweeper_requeues_a_wake_job_the_consumer_resumes() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let run_id = seed_waiting_run(&workspace, "Sweep an overdue wait").await;

        clear_queue(&workspace).await;
        clear_wake_queue(&workspace).await;

        let wake_up_id = arm_step_wait(
            &workspace.state,
            workspace.workspace_id(),
            run_id,
            "step-1",
            &json!({ "type": "TIME", "resumeAt": "2020-01-01T00:00:00.000Z" }),
        )
        .await
        .expect("arming the time wait")
        .expect("a TIME wait is a wake-able condition");

        clear_wake_queue(&workspace).await;

        let rescheduled = sweep_overdue_wake_ups(&workspace.state)
            .await
            .expect("sweeping the overdue wake-ups");

        assert!(rescheduled >= 1, "{rescheduled} wake-ups rescheduled");

        let ids = wake_job_ids(&workspace).await;

        assert!(
            ids.contains(&format!("overdue-pending-wake-up-{wake_up_id}")),
            "{ids:?}"
        );

        let wake_queue = WorkflowWakeQueue::new(workspace.state.redis.clone());
        let dispatches = drain_workflow_wake_queue(&workspace.state, &wake_queue)
            .await
            .expect("draining the wake queue");

        assert!(
            dispatches
                .iter()
                .any(|dispatch| matches!(dispatch, WakeDispatch::Completed(_))),
            "{dispatches:?}"
        );
        assert!(
            find_wake_up(
                &workspace.state.core_pool,
                workspace.workspace_id(),
                wake_up_id
            )
            .await
            .expect("reading the wake-up after the sweep")
            .is_none(),
            "the swept wake-up row is claimed away"
        );
        assert!(
            queued_job_ids(&workspace)
                .await
                .contains(&format!("{run_id}:wake:{wake_up_id}")),
            "the swept run waits for its resume job"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_record_event_matching_an_event_wait_resumes_the_run_with_the_record() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let run_id = seed_waiting_run(&workspace, "Wait for a person update").await;
        let person_id = Uuid::new_v4();

        clear_queue(&workspace).await;
        clear_wake_queue(&workspace).await;

        let wake_up_id = arm_step_wait(
            &workspace.state,
            workspace.workspace_id(),
            run_id,
            "step-1",
            &json!({ "type": "EVENT", "eventName": "person.updated" }),
        )
        .await
        .expect("arming the event wait")
        .expect("an EVENT wait is a wake-able condition");

        assert!(
            wake_job_ids(&workspace).await.is_empty(),
            "an event wait with no expiry queues nothing until its event arrives"
        );

        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            person_id,
            "CEO",
            None,
        )
        .await;

        let batch = person_batch(
            &workspace,
            vec![update_event(
                "event-1",
                person_id.to_string().as_str(),
                &["jobTitle"],
            )],
        );
        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());

        dispatcher
            .dispatch_record_events(&batch)
            .await
            .expect("dispatching the person updated batch");

        assert_eq!(
            wake_job_ids(&workspace).await,
            vec![format!("{wake_up_id}:0:0")],
            "the matching record event must schedule the wake-up"
        );

        let wake_queue = WorkflowWakeQueue::new(workspace.state.redis.clone());
        let dispatches = drain_workflow_wake_queue(&workspace.state, &wake_queue)
            .await
            .expect("draining the wake queue");

        assert!(
            matches!(&dispatches[..], [WakeDispatch::Completed(_)]),
            "{dispatches:?}"
        );

        let run_queue = WorkflowRunQueue::new(workspace.state.redis.clone());
        let claimed = match run_queue
            .claim("lease-1")
            .await
            .expect("claiming the run job")
        {
            WorkflowRunClaim::Job(claimed) => claimed,
            claim => panic!("the event must queue the resume job, got {claim:?}"),
        };
        let awaited = claimed
            .job
            .awaited_step_output
            .expect("the run job carries the output of the awaited step");

        assert_eq!(awaited.step_id, "step-1");
        assert_eq!(awaited.wake_up_id, wake_up_id.to_string());
        assert_eq!(awaited.action_output["hasTimedOut"], json!(false));
        assert_eq!(awaited.action_output["eventName"], json!("person.updated"));
        assert_eq!(
            awaited.action_output["recordId"],
            json!(person_id.to_string())
        );
        assert_eq!(awaited.action_output["record"]["jobTitle"], json!("CEO"));

        drop_workflow_workspace(&workspace).await;
    }
}
