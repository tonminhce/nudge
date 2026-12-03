use std::collections::BTreeMap;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::OnceLock;

use serde_json::json;
use serde_json::Value;
use sha2::Digest;
use sha2::Sha256;
use uuid::Uuid;

use crate::metadata::api::service::load_flat_maps;
use crate::metadata::flat::FlatObjectMetadata;
use crate::metadata::flat::FlatWorkspaceMaps;
use crate::permissions::records_permissions_for_workflow_trigger;
use crate::state::AppState;

use super::condition::DatabaseEventTriggerMatch;
use super::condition_service::resolve_application_role_id;
use super::condition_service::ConditionPermissionContext;
use super::condition_service::WorkflowTriggerConditionService;
use super::executor::run_workflow_job_consumer;
use super::expression::fields::ValidationRuleBindings;
use super::filter::evaluate_step_filters;
use super::filter::StepFilter;
use super::filter::StepFilterGroup;
use super::filter::TRIGGER_STEP_ID;
use super::queue::WorkflowRunJobData;
use super::queue::WorkflowRunQueue;
use super::repository::create_workflow_run;
use super::repository::fail_workflow_run;
use super::repository::load_active_workflow_triggers;
use super::repository::mark_workflow_run_requeued;
use super::repository::provisioned_workspace_ids;
use super::repository::stale_enqueued_workflow_run_ids;
use super::repository::workflow_run_id_for_event;
use super::repository::workflow_run_trigger_settings;
use super::repository::ActiveWorkflowTrigger;
use super::repository::WorkflowRunRequest;
use super::trigger::compute_trigger_event_names_matching_event;
use super::trigger::DatabaseEventTriggerSettings;
use super::wake::run_overdue_wake_up_sweeper;
use super::wake::run_workflow_wake_job_consumer;
use super::wake::schedule_event_wake_ups;
use super::wake::WORKFLOW_WAKE_JOB_EVENT;

pub const WORKFLOW_DISPATCH_EVENT: &str = "Workflow Trigger Dispatch";
pub const WORKFLOW_RUN_STALE_AFTER_SECONDS: i64 = 120;
pub const WORKFLOW_RUN_RECOVERY_BATCH: i64 = 50;
pub const WORKFLOW_RUN_RECOVERY_INTERVAL_SECONDS: u64 = 60;
pub const WORKFLOW_RUN_RECOVERY_WORKSPACES: i64 = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowDispatchError {
    InvalidEventName(String),
    Metadata(String),
    Database(String),
}

impl std::fmt::Display for WorkflowDispatchError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidEventName(value) => {
                write!(
                    formatter,
                    "INVALID_EVENT_NAME: {value} is not a database event"
                )
            }
            Self::Metadata(message) => {
                write!(formatter, "WORKFLOW_METADATA_NOT_FOUND: {message}")
            }
            Self::Database(message) => {
                write!(formatter, "WORKFLOW_RUN_CREATION_FAILED: {message}")
            }
        }
    }
}

impl WorkflowDispatchError {
    pub fn log_kind(&self) -> &'static str {
        match self {
            Self::InvalidEventName(_) => "invalid_event_name",
            Self::Metadata(_) => "metadata",
            Self::Database(_) => "database",
        }
    }
}

impl std::error::Error for WorkflowDispatchError {}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowRecordEventBatch {
    pub workspace_id: Uuid,
    pub object_metadata_id: Uuid,
    pub object_name_singular: String,
    pub action: String,
    pub events: Vec<Value>,
}

impl WorkflowRecordEventBatch {
    pub fn new(
        workspace_id: Uuid,
        object_metadata_id: Uuid,
        object_name_singular: &str,
        action: &str,
        events: Vec<Value>,
    ) -> Self {
        Self {
            workspace_id,
            object_metadata_id,
            object_name_singular: object_name_singular.to_string(),
            action: action.to_string(),
            events,
        }
    }

    pub fn event_name(&self) -> String {
        format!("{}.{}", self.object_name_singular, self.action)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkflowDispatchOutcome {
    pub triggers_listening: usize,
    pub events_matching: usize,
    pub runs_created: usize,
    pub runs_reused: usize,
    pub jobs_enqueued: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WorkflowRunRecoveryOutcome {
    pub runs_stale: usize,
    pub jobs_requeued: usize,
    pub runs_failed: usize,
}

pub fn event_id_of(event: &Value) -> String {
    event
        .get("eventId")
        .and_then(Value::as_str)
        .filter(|event_id| !event_id.is_empty())
        .map(String::from)
        .unwrap_or_else(|| Uuid::new_v4().to_string())
}

fn canonical_json(value: &Value) -> String {
    match value {
        Value::Object(map) => {
            let mut entries = map.iter().collect::<Vec<_>>();
            entries.sort_by_key(|(key, _)| *key);
            entries
                .iter()
                .map(|(key, value)| format!("\"{key}\":{}", canonical_json(value)))
                .collect::<Vec<_>>()
                .join(",")
        }
        Value::Array(items) => items
            .iter()
            .map(canonical_json)
            .collect::<Vec<_>>()
            .join(","),
        other => other.to_string(),
    }
}

pub fn event_dispatch_id(event: &Value, action: &str) -> String {
    match event
        .get("eventId")
        .and_then(Value::as_str)
        .filter(|event_id| !event_id.is_empty())
    {
        Some(event_id) => format!("event:{event_id}"),
        None => {
            let mut hasher = Sha256::new();
            hasher.update(action.as_bytes());
            hasher.update(b"\x1f");
            hasher.update(canonical_json(event).as_bytes());
            let fingerprint = hasher
                .finalize()
                .iter()
                .take(8)
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();

            format!("record:{action}:{fingerprint}")
        }
    }
}

pub fn trigger_listens_to_event(
    settings: &DatabaseEventTriggerSettings,
    matching_names: &[String],
) -> bool {
    matching_names
        .iter()
        .any(|name| name == settings.event_name.as_str())
}

pub fn parse_step_filters(
    settings: &DatabaseEventTriggerSettings,
) -> (Vec<StepFilter>, Vec<StepFilterGroup>) {
    let Some(filter) = settings.filter.as_ref() else {
        return (Vec::new(), Vec::new());
    };

    let step_filters = filter
        .step_filters
        .iter()
        .filter_map(|value| serde_json::from_value::<StepFilter>(value.clone()).ok())
        .collect::<Vec<_>>();
    let step_filter_groups = filter
        .step_filter_groups
        .iter()
        .filter_map(|value| serde_json::from_value::<StepFilterGroup>(value.clone()).ok())
        .collect::<Vec<_>>();

    (step_filters, step_filter_groups)
}

pub fn parse_condition_bindings(
    settings: &DatabaseEventTriggerSettings,
) -> Option<ValidationRuleBindings> {
    settings.condition_bindings.as_ref().and_then(|bindings| {
        serde_json::from_value::<BTreeMap<String, String>>(bindings.clone()).ok()
    })
}

pub fn event_matches_trigger_filter(
    settings: &DatabaseEventTriggerSettings,
    event: &Value,
) -> Result<bool, String> {
    let (step_filters, step_filter_groups) = parse_step_filters(settings);

    if step_filters.is_empty() && step_filter_groups.is_empty() {
        return Ok(true);
    }

    let context = json!({ TRIGGER_STEP_ID: event });

    evaluate_step_filters(&step_filters, &step_filter_groups, &context)
        .map_err(|error| error.message)
}

fn object_metadata_for_batch(
    maps: &FlatWorkspaceMaps,
    object_metadata_id: Uuid,
) -> Result<&FlatObjectMetadata, WorkflowDispatchError> {
    maps.object_metadata_maps
        .find_by_id(object_metadata_id.to_string().as_str())
        .ok_or_else(|| {
            WorkflowDispatchError::Metadata(format!(
                "object metadata {object_metadata_id} is not in the workspace metadata"
            ))
        })
}

pub struct WorkflowTriggerDispatcher {
    state: AppState,
    queue: WorkflowRunQueue,
}

impl WorkflowTriggerDispatcher {
    pub fn new(state: AppState) -> Self {
        let queue = WorkflowRunQueue::new(state.redis.clone());

        Self { state, queue }
    }

    pub async fn dispatch_record_events(
        &self,
        batch: &WorkflowRecordEventBatch,
    ) -> Result<WorkflowDispatchOutcome, WorkflowDispatchError> {
        let event_name = batch.event_name();
        let matching_names = compute_trigger_event_names_matching_event(&event_name)
            .map_err(WorkflowDispatchError::InvalidEventName)?;

        if let Err(error) = schedule_event_wake_ups(&self.state, batch).await {
            tracing::warn!(
                workspace_id = %batch.workspace_id,
                event_name = event_name.as_str(),
                error = error.as_str(),
                WORKFLOW_WAKE_JOB_EVENT,
                "scheduling the workflow wake-ups of a record event failed"
            );
        }

        let triggers = load_active_workflow_triggers(&self.state.core_pool, batch.workspace_id)
            .await
            .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
        let listening = triggers
            .iter()
            .filter(|trigger| {
                workflow_run_trigger_settings(&trigger.trigger)
                    .ok()
                    .is_some_and(|settings| trigger_listens_to_event(&settings, &matching_names))
            })
            .count();

        if listening == 0 {
            return Ok(WorkflowDispatchOutcome::default());
        }

        let maps = load_flat_maps(&self.state, batch.workspace_id)
            .await
            .map_err(|error| WorkflowDispatchError::Metadata(error.message))?;
        let object_metadata = object_metadata_for_batch(&maps, batch.object_metadata_id)?;
        let mut permissions_by_application = HashMap::new();
        let mut outcome = WorkflowDispatchOutcome {
            triggers_listening: listening,
            ..WorkflowDispatchOutcome::default()
        };

        for trigger in &triggers {
            let settings = match workflow_run_trigger_settings(&trigger.trigger) {
                Ok(settings) => settings,
                Err(_) => continue,
            };

            if !trigger_listens_to_event(&settings, &matching_names) {
                continue;
            }

            let matched = self
                .matching_events(
                    batch,
                    object_metadata,
                    &maps,
                    trigger,
                    &settings,
                    &mut permissions_by_application,
                )
                .await?;

            outcome.events_matching += matched.events.len();

            for event in &matched.events {
                match event_matches_trigger_filter(&settings, event) {
                    Ok(true) => {}
                    Ok(false) => continue,
                    Err(error_message) => {
                        tracing::warn!(
                            workspace_id = %batch.workspace_id,
                            workflow_id = %trigger.core_workflow_id,
                            "the trigger filter failed to evaluate, dropping the event"
                        );
                        tracing::debug!(
                            workspace_id = %batch.workspace_id,
                            workflow_id = %trigger.core_workflow_id,
                            error = error_message.as_str(),
                            WORKFLOW_DISPATCH_EVENT,
                            "workflow trigger filter error"
                        );
                        continue;
                    }
                }

                self.open_run(batch, trigger, event, &mut outcome).await?;
            }
        }

        Ok(outcome)
    }

    async fn matching_events(
        &self,
        batch: &WorkflowRecordEventBatch,
        object_metadata: &FlatObjectMetadata,
        maps: &FlatWorkspaceMaps,
        trigger: &ActiveWorkflowTrigger,
        settings: &DatabaseEventTriggerSettings,
        permissions_by_application: &mut HashMap<Uuid, Arc<ConditionPermissionContext>>,
    ) -> Result<DatabaseEventTriggerMatch, WorkflowDispatchError> {
        let context = match permissions_by_application.get(&trigger.application_id) {
            Some(context) => Arc::clone(context),
            None => {
                let role_id = resolve_application_role_id(
                    &self.state.core_pool,
                    batch.workspace_id,
                    trigger.application_id,
                )
                .await
                .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
                let Some(role_id) = role_id else {
                    tracing::warn!(
                        workspace_id = %batch.workspace_id,
                        workflow_id = %trigger.core_workflow_id,
                        application_id = %trigger.application_id,
                        WORKFLOW_DISPATCH_EVENT,
                        "the application behind the trigger has no role, no event can be read"
                    );
                    return Ok(DatabaseEventTriggerMatch {
                        events: Vec::new(),
                        condition_error_message: None,
                    });
                };
                let permissions = records_permissions_for_workflow_trigger(
                    &self.state,
                    batch.workspace_id,
                    role_id,
                    trigger.application_id,
                )
                .await
                .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
                let context = Arc::new(
                    ConditionPermissionContext::build(maps, batch.workspace_id, permissions)
                        .map_err(WorkflowDispatchError::Database)?,
                );
                permissions_by_application.insert(trigger.application_id, Arc::clone(&context));
                context
            }
        };
        let condition_bindings = parse_condition_bindings(settings);
        let service = WorkflowTriggerConditionService {
            pool: &self.state.core_pool,
            maps,
            context: context.as_ref(),
            object_metadata,
        };
        let readable = service
            .readable_events(batch.events.clone(), batch.action.as_str())
            .await;

        if readable.is_empty() {
            return Ok(DatabaseEventTriggerMatch {
                events: Vec::new(),
                condition_error_message: None,
            });
        }

        let matched = service
            .filter_matching_events(
                readable,
                batch.event_name().as_str(),
                settings.watched_fields(),
                settings.condition.as_deref(),
                condition_bindings.as_ref(),
            )
            .await;

        if let Some(error_message) = matched.condition_error_message.as_deref() {
            tracing::warn!(
                workspace_id = %batch.workspace_id,
                workflow_id = %trigger.core_workflow_id,
                error = error_message,
                WORKFLOW_DISPATCH_EVENT,
                "the trigger condition failed to evaluate, dropping the batch for this workflow"
            );
        }

        Ok(matched)
    }

    async fn open_run(
        &self,
        batch: &WorkflowRecordEventBatch,
        trigger: &ActiveWorkflowTrigger,
        event: &Value,
        outcome: &mut WorkflowDispatchOutcome,
    ) -> Result<(), WorkflowDispatchError> {
        let mut payload = event.clone();

        if let Some(object) = payload.as_object_mut() {
            object.insert(String::from("eventId"), Value::String(event_id_of(event)));
        }

        let workflow_run_id = workflow_run_id_for_event(
            trigger.core_workflow_version_id,
            event_dispatch_id(event, batch.action.as_str()).as_str(),
        );
        let request = WorkflowRunRequest {
            workspace_id: batch.workspace_id,
            core_workflow_id: trigger.core_workflow_id,
            core_workflow_version_id: trigger.core_workflow_version_id,
            application_id: trigger.application_id,
            workflow_name: trigger.workflow_name.clone(),
            trigger: trigger.trigger.raw.clone(),
            steps: trigger
                .steps
                .clone()
                .unwrap_or_else(|| Value::Array(Vec::new())),
            trigger_payload: payload,
            workflow_run_id,
        };
        let creation = create_workflow_run(&self.state.core_pool, &request)
            .await
            .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;

        if !creation.created {
            outcome.runs_reused += 1;
            return Ok(());
        }

        outcome.runs_created += 1;
        let job = WorkflowRunJobData {
            workspace_id: batch.workspace_id.to_string(),
            workflow_run_id: workflow_run_id.to_string(),
            awaited_step_output: None,
        };

        let enqueued = match self.queue.enqueue(&job).await {
            Ok(enqueued) => enqueued,
            Err(error) => {
                let message = error.to_string();

                fail_workflow_run(
                    &self.state.core_pool,
                    batch.workspace_id,
                    workflow_run_id,
                    message.as_str(),
                )
                .await
                .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
                tracing::error!(
                    workspace_id = %batch.workspace_id,
                    workflow_run_id = %workflow_run_id,
                    error = message.as_str(),
                    WORKFLOW_DISPATCH_EVENT,
                    "the workflow run job was refused, the run is marked failed"
                );
                return Ok(());
            }
        };

        if enqueued {
            outcome.jobs_enqueued += 1;
        } else {
            tracing::debug!(
                workspace_id = %batch.workspace_id,
                workflow_run_id = %workflow_run_id,
                WORKFLOW_DISPATCH_EVENT,
                "the workflow run job was already queued"
            );
        }

        Ok(())
    }

    pub async fn reconcile_stale_runs(
        &self,
        workspace_id: Uuid,
        older_than_seconds: i64,
    ) -> Result<WorkflowRunRecoveryOutcome, WorkflowDispatchError> {
        let mut outcome = WorkflowRunRecoveryOutcome::default();
        let mut after_run_id = None;

        loop {
            let workflow_run_ids = stale_enqueued_workflow_run_ids(
                &self.state.core_pool,
                workspace_id,
                older_than_seconds,
                after_run_id,
                WORKFLOW_RUN_RECOVERY_BATCH,
            )
            .await
            .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
            let page_is_full = workflow_run_ids.len() as i64 >= WORKFLOW_RUN_RECOVERY_BATCH;

            if let Some(last_run_id) = workflow_run_ids.last() {
                after_run_id = Some(*last_run_id);
            }

            for workflow_run_id in workflow_run_ids {
                outcome.runs_stale += 1;
                let job = WorkflowRunJobData {
                    workspace_id: workspace_id.to_string(),
                    workflow_run_id: workflow_run_id.to_string(),
                    awaited_step_output: None,
                };

                match self.queue.enqueue(&job).await {
                    Ok(true) => {
                        mark_workflow_run_requeued(
                            &self.state.core_pool,
                            workspace_id,
                            workflow_run_id,
                        )
                        .await
                        .map_err(|error| WorkflowDispatchError::Database(error.to_string()))?;
                        outcome.jobs_requeued += 1;
                    }
                    Ok(false) => {}
                    Err(error) => {
                        let message = error.to_string();

                        fail_workflow_run(
                            &self.state.core_pool,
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
}

pub async fn run_stale_run_reconciler(dispatcher: Arc<WorkflowTriggerDispatcher>) {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(
        WORKFLOW_RUN_RECOVERY_INTERVAL_SECONDS,
    ));

    loop {
        interval.tick().await;
        let mut after_workspace_id = None;

        loop {
            let workspace_ids = match provisioned_workspace_ids(
                &dispatcher.state.core_pool,
                after_workspace_id,
                WORKFLOW_RUN_RECOVERY_WORKSPACES,
            )
            .await
            {
                Ok(workspace_ids) => workspace_ids,
                Err(error) => {
                    tracing::warn!(
                        error = error.to_string().as_str(),
                        WORKFLOW_DISPATCH_EVENT,
                        "listing the workspaces for workflow run recovery failed, retrying next tick"
                    );
                    break;
                }
            };
            let page_is_full = workspace_ids.len() as i64 >= WORKFLOW_RUN_RECOVERY_WORKSPACES;

            if let Some(last_workspace_id) = workspace_ids.last() {
                after_workspace_id = Some(*last_workspace_id);
            }

            for workspace_id in workspace_ids {
                match dispatcher
                    .reconcile_stale_runs(workspace_id, WORKFLOW_RUN_STALE_AFTER_SECONDS)
                    .await
                {
                    Ok(_) => {}
                    Err(error) => {
                        tracing::warn!(
                            workspace_id = %workspace_id,
                            error_kind = error.log_kind(),
                            WORKFLOW_DISPATCH_EVENT,
                            "reconciling the stale workflow runs failed, retrying next tick"
                        );
                    }
                }
            }

            if !page_is_full {
                break;
            }
        }
    }
}

static WORKFLOW_DISPATCHER: OnceLock<Arc<WorkflowTriggerDispatcher>> = OnceLock::new();

pub fn install(state: AppState, consume: bool) -> bool {
    if tokio::runtime::Handle::try_current().is_err() {
        return false;
    }

    let consumer_state = state.clone();

    if WORKFLOW_DISPATCHER
        .set(Arc::new(WorkflowTriggerDispatcher::new(state)))
        .is_err()
    {
        return false;
    }

    if consume {
        if let Some(dispatcher) = WORKFLOW_DISPATCHER.get() {
            let wake_state = dispatcher.state.clone();

            tokio::spawn(run_stale_run_reconciler(dispatcher.clone()));
            tokio::spawn(run_workflow_job_consumer(consumer_state));
            tokio::spawn(run_workflow_wake_job_consumer(wake_state.clone()));
            tokio::spawn(run_overdue_wake_up_sweeper(wake_state));
        }
    }

    true
}

pub fn dispatcher() -> Option<&'static WorkflowTriggerDispatcher> {
    WORKFLOW_DISPATCHER.get().map(Arc::as_ref)
}

pub fn is_installed() -> bool {
    WORKFLOW_DISPATCHER.get().is_some()
}

pub fn spawn_record_event_batch(
    workspace_id: Uuid,
    object_metadata_id: Uuid,
    object_name_singular: &str,
    action: &str,
    events: Vec<Value>,
) -> bool {
    let Some(dispatcher) = dispatcher() else {
        return false;
    };

    if tokio::runtime::Handle::try_current().is_err() {
        return false;
    }

    let batch = WorkflowRecordEventBatch::new(
        workspace_id,
        object_metadata_id,
        object_name_singular,
        action,
        events,
    );

    tokio::spawn(async move {
        match dispatcher.dispatch_record_events(&batch).await {
            Ok(outcome) => {
                if outcome.runs_created > 0 {
                    tracing::info!(
                        workspace_id = %batch.workspace_id,
                        event = batch.event_name(),
                        triggers_listening = outcome.triggers_listening,
                        events_matching = outcome.events_matching,
                        runs_created = outcome.runs_created,
                        runs_reused = outcome.runs_reused,
                        jobs_enqueued = outcome.jobs_enqueued,
                        WORKFLOW_DISPATCH_EVENT,
                        "workflow runs opened for the event batch"
                    );
                }
            }
            Err(error) => {
                tracing::error!(
                    workspace_id = %batch.workspace_id,
                    event_name = batch.event_name(),
                    error_kind = error.log_kind(),
                    WORKFLOW_DISPATCH_EVENT,
                    "dispatching the workflow trigger batch failed, dropping the batch"
                );
            }
        }
    });

    true
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn settings(event_name: &str) -> DatabaseEventTriggerSettings {
        DatabaseEventTriggerSettings {
            event_name: event_name.to_string(),
            fields: None,
            filter: None,
            condition: None,
            condition_bindings: None,
        }
    }

    #[test]
    fn a_batch_name_is_the_object_and_the_action() {
        let batch = WorkflowRecordEventBatch::new(
            Uuid::new_v4(),
            Uuid::new_v4(),
            "person",
            "created",
            Vec::new(),
        );

        assert_eq!(batch.event_name(), "person.created");
    }

    #[test]
    fn an_exact_or_wildcard_trigger_name_listens_to_the_event() {
        let names = compute_trigger_event_names_matching_event("person.created").unwrap();

        assert!(trigger_listens_to_event(
            &settings("person.created"),
            &names
        ));
        assert!(trigger_listens_to_event(&settings("*.created"), &names));
        assert!(trigger_listens_to_event(&settings("person.*"), &names));
        assert!(trigger_listens_to_event(&settings("*.*"), &names));
        assert!(!trigger_listens_to_event(
            &settings("company.created"),
            &names
        ));
        assert!(!trigger_listens_to_event(
            &settings("person.deleted"),
            &names
        ));
    }

    #[test]
    fn the_producer_event_id_names_the_dispatch() {
        assert_eq!(
            event_dispatch_id(
                &json!({ "eventId": "event-1", "recordId": "record-1" }),
                "updated"
            ),
            String::from("event:event-1")
        );
        assert_eq!(
            event_id_of(&json!({ "eventId": "event-1" })),
            String::from("event-1")
        );
        assert_eq!(
            event_id_of(&json!({ "eventId": "", "recordId": "record-1" })).len(),
            36,
            "an empty event id is replaced by a generated one"
        );
    }

    #[test]
    fn an_event_without_an_identifier_is_named_by_its_action_and_content() {
        let madrid = json!({
            "recordId": "record-1",
            "properties": { "after": { "city": "Madrid" }, "updatedFields": ["city"] },
        });
        let reordered = json!({
            "properties": { "updatedFields": ["city"], "after": { "city": "Madrid" } },
            "recordId": "record-1",
        });

        assert_eq!(
            event_dispatch_id(&madrid, "updated"),
            event_dispatch_id(&reordered, "updated"),
            "the key order of one event does not rename it"
        );
        assert_ne!(
            event_dispatch_id(&madrid, "updated"),
            event_dispatch_id(
                &json!({
                    "recordId": "record-1",
                    "properties": { "after": { "city": "Berlin" }, "updatedFields": ["city"] },
                }),
                "updated"
            ),
            "a different value on the same record is a different event"
        );
        assert_ne!(
            event_dispatch_id(&madrid, "updated"),
            event_dispatch_id(&madrid, "deleted"),
            "the same content under another action is a different event"
        );
        assert_ne!(
            event_dispatch_id(&madrid, "updated"),
            event_dispatch_id(
                &json!({ "recordId": "record-2", "properties": { "after": { "city": "Madrid" } } }),
                "updated"
            ),
            "the same content on another record is a different event"
        );
    }

    #[test]
    fn an_event_without_an_identifier_gets_a_fresh_snapshot_id() {
        let first = event_id_of(&json!({ "recordId": "record-1" }));
        let second = event_id_of(&json!({ "recordId": "record-1" }));

        assert_ne!(
            first, second,
            "the run snapshot of one identifier-less event carries a fresh id"
        );
        assert!(
            Uuid::parse_str(first.as_str()).is_ok(),
            "the generated identifier is a uuid"
        );
    }

    #[test]
    fn a_trigger_without_filters_accepts_every_event() {
        assert_eq!(
            event_matches_trigger_filter(&settings("person.created"), &json!({ "recordId": "1" })),
            Ok(true)
        );
    }

    #[test]
    fn the_step_filters_read_the_event_under_the_trigger_step_id() {
        let mut trigger = settings("person.created");
        trigger.filter = Some(super::super::trigger::DatabaseEventTriggerFilter {
            step_filters: vec![json!({
                "id": "filter-1",
                "type": "TEXT",
                "stepOutputKey": "{{ trigger.properties.after.name.firstName }}",
                "operand": "IS",
                "value": "Ada",
                "stepFilterGroupId": "group-1"
            })],
            step_filter_groups: vec![json!({
                "id": "group-1",
                "logicalOperator": "AND"
            })],
        });

        assert_eq!(
            event_matches_trigger_filter(
                &trigger,
                &json!({ "recordId": "person-1", "properties": { "after": { "name": { "firstName": "Ada" } } } })
            ),
            Ok(true)
        );
        assert_eq!(
            event_matches_trigger_filter(
                &trigger,
                &json!({ "recordId": "person-2", "properties": { "after": { "name": { "firstName": "Grace" } } } })
            ),
            Ok(false)
        );
        assert_eq!(
            event_matches_trigger_filter(&trigger, &json!({ "recordId": "person-3" })),
            Ok(false)
        );
    }

    #[test]
    fn a_malformed_step_filter_is_dropped_before_evaluation() {
        let mut trigger = settings("person.created");
        trigger.filter = Some(super::super::trigger::DatabaseEventTriggerFilter {
            step_filters: vec![json!({ "id": "filter-1" })],
            step_filter_groups: Vec::new(),
        });

        assert_eq!(event_matches_trigger_filter(&trigger, &json!({})), Ok(true));
    }

    #[test]
    fn the_condition_bindings_are_read_as_a_path_map() {
        let mut trigger = settings("person.created");
        trigger.condition_bindings = Some(json!({ "name.firstName": "uid-first-name" }));

        assert_eq!(
            parse_condition_bindings(&trigger),
            Some(BTreeMap::from([(
                String::from("name.firstName"),
                String::from("uid-first-name")
            )]))
        );

        trigger.condition_bindings = Some(json!(["not-a-map"]));
        assert_eq!(parse_condition_bindings(&trigger), None);
    }

    #[test]
    fn every_error_kind_is_distinguishable_in_the_logs() {
        assert_eq!(
            WorkflowDispatchError::InvalidEventName(String::from("person.flew")).log_kind(),
            "invalid_event_name"
        );
        assert_eq!(
            WorkflowDispatchError::Metadata(String::from("gone")).log_kind(),
            "metadata"
        );
        assert_eq!(
            WorkflowDispatchError::Database(String::from("down")).log_kind(),
            "database"
        );
    }
}

#[cfg(test)]
mod db_tests {
    use serde_json::json;

    use super::*;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use crate::workflow::repository::WORKFLOW_RUN_STATUS_ENQUEUED;
    use crate::workflow::repository::WORKFLOW_RUN_STATUS_FAILED;
    use crate::workflow::test_support::clear_queue;
    use crate::workflow::test_support::database_event_settings;
    use crate::workflow::test_support::deny_company_read;
    use crate::workflow::test_support::deny_object_read;
    use crate::workflow::test_support::drop_workflow_workspace;
    use crate::workflow::test_support::hide_company_field;
    use crate::workflow::test_support::hide_object_field;
    use crate::workflow::test_support::hide_object_field_for_rule;
    use crate::workflow::test_support::insert_company;
    use crate::workflow::test_support::insert_person;
    use crate::workflow::test_support::insert_role;
    use crate::workflow::test_support::insert_row_level_read_rule;
    use crate::workflow::test_support::queued_job_ids;
    use crate::workflow::test_support::record_event;
    use crate::workflow::test_support::request_application_role;
    use crate::workflow::test_support::run_rows;
    use crate::workflow::test_support::seed_workflow_version;
    use crate::workflow::test_support::seeded_workflow_workspace;
    use crate::workflow::test_support::set_application_roles;
    use crate::workflow::test_support::set_company_position;
    use crate::workflow::test_support::update_event;
    use crate::workflow::test_support::WorkflowWorkspace;

    fn batch(
        workspace: &WorkflowWorkspace,
        action: &str,
        events: Vec<Value>,
    ) -> WorkflowRecordEventBatch {
        WorkflowRecordEventBatch::new(
            workspace.workspace_id(),
            workspace.person_object_id,
            "person",
            action,
            events,
        )
    }

    fn created(event_id: &str, first_name: &str) -> Value {
        record_event(
            event_id,
            format!("person-{event_id}").as_str(),
            json!({ "name": { "firstName": first_name, "lastName": "Lovelace" } }),
        )
    }

    #[tokio::test]
    async fn a_person_created_event_opens_a_run_and_queues_its_job() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let (_, version_id) = seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([{ "id": "step-1" }]),
        )
        .await;

        clear_queue(&workspace).await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let events = batch(&workspace, "created", vec![created("event-1", "Ada")]);

        let outcome = dispatcher
            .dispatch_record_events(&events)
            .await
            .expect("dispatching the person created batch");

        assert_eq!(outcome.triggers_listening, 1);
        assert_eq!(outcome.events_matching, 1);
        assert_eq!(outcome.runs_created, 1);
        assert_eq!(outcome.runs_reused, 0);
        assert_eq!(outcome.jobs_enqueued, 1);

        let rows = run_rows(&workspace).await;

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, WORKFLOW_RUN_STATUS_ENQUEUED);
        assert_eq!(rows[0].name.as_deref(), Some("#1 - Enrich people"));
        assert_eq!(rows[0].core_workflow_version_id, Some(version_id));
        assert_eq!(rows[0].state["flow"]["trigger"]["type"], "DATABASE_EVENT");
        assert_eq!(
            rows[0].state["flow"]["trigger"]["settings"]["eventName"],
            "person.created"
        );
        assert_eq!(
            rows[0].state["flow"]["trigger"]["nextStepIds"],
            json!(["step-1"]),
            "the run snapshot keeps the whole trigger, so the runner can walk its steps"
        );
        assert_eq!(
            rows[0].state["flow"]["steps"].as_array().map(Vec::len),
            Some(1)
        );
        assert_eq!(
            rows[0].state["stepInfos"]["trigger"]["result"]["eventId"],
            "event-1"
        );
        assert_eq!(
            queued_job_ids(&workspace).await,
            vec![workflow_run_id_for_event(version_id, "event:event-1").to_string()]
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_replayed_event_reuses_the_run_and_queues_no_second_job() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let events = batch(&workspace, "created", vec![created("event-1", "Ada")]);

        dispatcher
            .dispatch_record_events(&events)
            .await
            .expect("dispatching the first batch");
        let replay = dispatcher
            .dispatch_record_events(&events)
            .await
            .expect("dispatching the same batch again");

        assert_eq!(replay.runs_created, 0);
        assert_eq!(replay.runs_reused, 1);
        assert_eq!(replay.jobs_enqueued, 0);
        assert_eq!(run_rows(&workspace).await.len(), 1);
        assert_eq!(queued_job_ids(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_trigger_filter_that_rejects_the_event_creates_no_run() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let mut settings = database_event_settings("person.created");

        settings["filter"] = json!({
            "stepFilters": [{
                "id": "filter-1",
                "type": "TEXT",
                "stepOutputKey": "{{ trigger.properties.after.name.firstName }}",
                "operand": "IS",
                "value": "Ada",
                "stepFilterGroupId": "group-1"
            }],
            "stepFilterGroups": [{ "id": "group-1", "logicalOperator": "AND" }]
        });

        seed_workflow_version(&workspace, "Only Ada", "ACTIVE", Some(settings), json!([])).await;

        clear_queue(&workspace).await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());

        let rejected = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![created("event-1", "Grace")],
            ))
            .await
            .expect("dispatching the rejected batch");

        assert_eq!(rejected.events_matching, 1);
        assert_eq!(rejected.runs_created, 0);
        assert!(run_rows(&workspace).await.is_empty());

        let accepted = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![created("event-2", "Ada")],
            ))
            .await
            .expect("dispatching the accepted batch");

        assert_eq!(accepted.runs_created, 1);
        assert_eq!(run_rows(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn an_update_trigger_waits_for_a_watched_field() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let mut settings = database_event_settings("person.updated");

        settings["fields"] = json!(["jobTitle"]);

        seed_workflow_version(
            &workspace,
            "Title changed",
            "ACTIVE",
            Some(settings),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let events = vec![
            update_event("event-1", "person-1", &["city"]),
            update_event("event-2", "person-2", &["jobTitle"]),
        ];

        let outcome = dispatcher
            .dispatch_record_events(&batch(&workspace, "updated", events))
            .await
            .expect("dispatching the person updated batch");

        assert_eq!(outcome.triggers_listening, 1);
        assert_eq!(outcome.events_matching, 1);
        assert_eq!(outcome.runs_created, 1);

        let rows = run_rows(&workspace).await;

        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0].state["stepInfos"]["trigger"]["result"]["eventId"],
            "event-2"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_wildcard_trigger_ignores_an_action_it_does_not_watch() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        seed_workflow_version(
            &workspace,
            "Any create",
            "ACTIVE",
            Some(database_event_settings("*.created")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());

        let deleted = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "deleted",
                vec![created("event-1", "Ada")],
            ))
            .await
            .expect("dispatching the person deleted batch");

        assert_eq!(deleted, WorkflowDispatchOutcome::default());

        let created = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![created("event-2", "Ada")],
            ))
            .await
            .expect("dispatching the person created batch");

        assert_eq!(created.triggers_listening, 1);
        assert_eq!(created.runs_created, 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_condition_only_reads_a_committed_related_record() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let mut settings = database_event_settings("person.created");

        settings["condition"] = json!("company.name == 'Acme'");

        seed_workflow_version(
            &workspace,
            "Acme people",
            "ACTIVE",
            Some(settings),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let company_id = Uuid::new_v4();
        let person_id = Uuid::new_v4();
        let event = |event_id: &str| {
            record_event(
                event_id,
                person_id.simple().to_string().as_str(),
                json!({ "companyId": company_id.to_string(), "jobTitle": "CEO" }),
            )
        };

        let mut pending = workspace
            .pool()
            .begin()
            .await
            .expect("starting the rolled back transaction");
        insert_company(&mut *pending, workspace.schema_name(), company_id, "Acme").await;
        insert_person(
            &mut *pending,
            workspace.schema_name(),
            person_id,
            "CEO",
            Some(company_id),
        )
        .await;
        pending.rollback().await.expect("rolling the records back");

        let rolled_back = dispatcher
            .dispatch_record_events(&batch(&workspace, "created", vec![event("event-1")]))
            .await
            .expect("dispatching against the rolled back records");

        assert_eq!(rolled_back.events_matching, 0);
        assert_eq!(rolled_back.runs_created, 0);
        assert!(run_rows(&workspace).await.is_empty());

        let mut committed = workspace
            .pool()
            .begin()
            .await
            .expect("starting the committed transaction");
        insert_company(&mut *committed, workspace.schema_name(), company_id, "Acme").await;
        insert_person(
            &mut *committed,
            workspace.schema_name(),
            person_id,
            "CEO",
            Some(company_id),
        )
        .await;
        committed.commit().await.expect("committing the records");

        let matched = dispatcher
            .dispatch_record_events(&batch(&workspace, "created", vec![event("event-2")]))
            .await
            .expect("dispatching against the committed records");

        assert_eq!(matched.events_matching, 1);
        assert_eq!(matched.runs_created, 1);
        assert_eq!(run_rows(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_condition_reading_a_restricted_field_matches_no_event() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let mut settings = database_event_settings("person.created");

        settings["condition"] = json!("company.position > 5");

        seed_workflow_version(
            &workspace,
            "Big companies",
            "ACTIVE",
            Some(settings),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let company_id = Uuid::new_v4();
        let person_id = Uuid::new_v4();

        insert_company(
            workspace.pool(),
            workspace.schema_name(),
            company_id,
            "Acme",
        )
        .await;
        set_company_position(&workspace, company_id, 10.0).await;
        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            person_id,
            "CEO",
            Some(company_id),
        )
        .await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let event = record_event(
            "event-1",
            person_id.simple().to_string().as_str(),
            json!({ "companyId": company_id.to_string(), "jobTitle": "CEO" }),
        );

        let readable = dispatcher
            .dispatch_record_events(&batch(&workspace, "created", vec![event.clone()]))
            .await
            .expect("dispatching with the system permissions");

        assert_eq!(readable.runs_created, 1);

        let role_id = insert_role(&workspace, "No company position").await;

        hide_company_field(&workspace, role_id, "position").await;
        request_application_role(&workspace, role_id).await;
        workspace
            .state
            .permission_cache
            .invalidate_workspace(workspace.workspace_id());

        let restricted = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let outcome = restricted
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![record_event(
                    "event-2",
                    person_id.simple().to_string().as_str(),
                    json!({ "companyId": company_id.to_string(), "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching with the restricted application role");

        assert_eq!(outcome.events_matching, 0);
        assert_eq!(outcome.runs_created, 0);
        assert_eq!(run_rows(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_draft_version_never_opens_a_run() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        seed_workflow_version(
            &workspace,
            "Unpublished",
            "DRAFT",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let outcome = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![created("event-1", "Ada")],
            ))
            .await
            .expect("dispatching against a draft version");

        assert_eq!(outcome, WorkflowDispatchOutcome::default());
        assert!(run_rows(&workspace).await.is_empty());
        assert!(queued_job_ids(&workspace).await.is_empty());

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_refused_job_marks_the_created_run_failed() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let (_, version_id) = seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        let mut config = crate::query::runner::test_support::test_config(url.to_string());

        config.redis_url = String::from("redis://127.0.0.1:1");

        let unreachable = AppState::connect(&config)
            .await
            .expect("state without a reachable redis");
        let dispatcher = WorkflowTriggerDispatcher::new(unreachable);
        let outcome = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![created("event-1", "Ada")],
            ))
            .await
            .expect("dispatching with an unreachable queue");

        assert_eq!(outcome.runs_created, 1);
        assert_eq!(outcome.jobs_enqueued, 0);

        let rows = run_rows(&workspace).await;

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, WORKFLOW_RUN_STATUS_FAILED);
        assert!(rows[0].ended_at);
        assert_eq!(rows[0].core_workflow_version_id, Some(version_id));
        assert!(rows[0].state["workflowRunError"].is_string());

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn an_unknown_object_metadata_is_reported_as_a_metadata_error() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let orphan = WorkflowRecordEventBatch::new(
            workspace.workspace_id(),
            Uuid::new_v4(),
            "person",
            "created",
            vec![created("event-1", "Ada")],
        );

        let error = dispatcher
            .dispatch_record_events(&orphan)
            .await
            .expect_err("the object metadata is not in the workspace");

        assert_eq!(error.log_kind(), "metadata");
        assert!(run_rows(&workspace).await.is_empty());

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_condition_on_an_unreadable_related_object_creates_no_run() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let mut settings = database_event_settings("person.created");

        settings["condition"] = json!("company.name == 'Acme'");

        seed_workflow_version(
            &workspace,
            "Acme people",
            "ACTIVE",
            Some(settings),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let company_id = Uuid::new_v4();
        let person_id = Uuid::new_v4();

        insert_company(
            workspace.pool(),
            workspace.schema_name(),
            company_id,
            "Acme",
        )
        .await;
        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            person_id,
            "CEO",
            Some(company_id),
        )
        .await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let event = record_event(
            "event-1",
            person_id.simple().to_string().as_str(),
            json!({ "companyId": company_id.to_string(), "jobTitle": "CEO" }),
        );

        let readable = dispatcher
            .dispatch_record_events(&batch(&workspace, "created", vec![event.clone()]))
            .await
            .expect("dispatching with the readable company");

        assert_eq!(readable.events_matching, 1);
        assert_eq!(readable.runs_created, 1);

        let role_id = insert_role(&workspace, "No company read").await;

        deny_company_read(&workspace, role_id).await;
        request_application_role(&workspace, role_id).await;
        workspace
            .state
            .permission_cache
            .invalidate_workspace(workspace.workspace_id());
        clear_queue(&workspace).await;

        let denied = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![record_event(
                    "event-2",
                    person_id.simple().to_string().as_str(),
                    json!({ "companyId": company_id.to_string(), "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching with the unreadable company");

        assert_eq!(denied.events_matching, 0);
        assert_eq!(denied.runs_created, 0);
        assert_eq!(run_rows(&workspace).await.len(), 1);
        assert!(queued_job_ids(&workspace).await.is_empty());

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn an_application_denied_the_trigger_object_opens_no_run() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        seed_workflow_version(
            &workspace,
            "Track people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let person_id = Uuid::new_v4();

        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            person_id,
            "CEO",
            None,
        )
        .await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let open = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![record_event(
                    "event-1",
                    person_id.simple().to_string().as_str(),
                    json!({ "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching with the role the application requests");

        assert_eq!(open.runs_created, 1);

        let role_id = insert_role(&workspace, "No person read").await;

        deny_object_read(&workspace, role_id, workspace.person_object_id).await;
        request_application_role(&workspace, role_id).await;
        workspace
            .state
            .permission_cache
            .invalidate_workspace(workspace.workspace_id());
        clear_queue(&workspace).await;

        let denied = WorkflowTriggerDispatcher::new(workspace.state.clone())
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![record_event(
                    "event-2",
                    person_id.simple().to_string().as_str(),
                    json!({ "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching with the person read denied");

        assert_eq!(denied.events_matching, 0);
        assert_eq!(denied.runs_created, 0);
        assert_eq!(run_rows(&workspace).await.len(), 1);
        assert!(queued_job_ids(&workspace).await.is_empty());

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn an_application_without_a_role_opens_no_run() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        seed_workflow_version(
            &workspace,
            "Track people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let person_id = Uuid::new_v4();
        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());

        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            person_id,
            "CEO",
            None,
        )
        .await;

        let open = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![record_event(
                    "event-1",
                    person_id.simple().to_string().as_str(),
                    json!({ "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching while the application requests a role");

        assert_eq!(open.runs_created, 1);

        let stored_default = insert_role(&workspace, "Stored default").await;

        set_application_roles(
            &workspace,
            workspace.application_id,
            None,
            Some(stored_default),
        )
        .await;
        workspace
            .state
            .permission_cache
            .invalidate_workspace(workspace.workspace_id());
        clear_queue(&workspace).await;

        let unresolved = WorkflowTriggerDispatcher::new(workspace.state.clone())
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![record_event(
                    "event-2",
                    person_id.simple().to_string().as_str(),
                    json!({ "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching with no requested role");

        assert_eq!(unresolved.events_matching, 0);
        assert_eq!(unresolved.runs_created, 0);
        assert_eq!(run_rows(&workspace).await.len(), 1);
        assert!(queued_job_ids(&workspace).await.is_empty());

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_person_hidden_by_a_row_level_rule_never_opens_a_run() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        seed_workflow_version(
            &workspace,
            "Track people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let executive_id = Uuid::new_v4();
        let sales_id = Uuid::new_v4();
        let role_id = insert_role(&workspace, "Only executives").await;

        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            executive_id,
            "CEO",
            None,
        )
        .await;
        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            sales_id,
            "Sales",
            None,
        )
        .await;
        deny_object_read(&workspace, role_id, workspace.person_object_id).await;
        insert_row_level_read_rule(
            &workspace,
            role_id,
            workspace.person_object_id,
            "jobTitle",
            "IS",
            "CEO",
        )
        .await;
        request_application_role(&workspace, role_id).await;
        workspace
            .state
            .permission_cache
            .invalidate_workspace(workspace.workspace_id());

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let hidden = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![record_event(
                    "event-1",
                    sales_id.simple().to_string().as_str(),
                    json!({ "jobTitle": "Sales" }),
                )],
            ))
            .await
            .expect("dispatching a person outside the rule");

        assert_eq!(hidden.events_matching, 0);
        assert_eq!(hidden.runs_created, 0);
        assert!(run_rows(&workspace).await.is_empty());

        let visible = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![record_event(
                    "event-2",
                    executive_id.simple().to_string().as_str(),
                    json!({ "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching a person inside the rule");

        assert_eq!(visible.runs_created, 1);
        assert_eq!(run_rows(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_destroyed_person_opens_a_run_for_a_full_access_application() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        seed_workflow_version(
            &workspace,
            "Track deleted people",
            "ACTIVE",
            Some(database_event_settings("person.destroyed")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let record_id = Uuid::new_v4();
        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let outcome = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "destroyed",
                vec![record_event(
                    "event-1",
                    record_id.simple().to_string().as_str(),
                    json!({ "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching a destroyed person");

        assert_eq!(outcome.events_matching, 1);
        assert_eq!(outcome.runs_created, 1);
        assert_eq!(run_rows(&workspace).await.len(), 1);
        assert_eq!(queued_job_ids(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_destroyed_person_of_a_ruled_application_never_opens_a_run() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        seed_workflow_version(
            &workspace,
            "Track deleted people",
            "ACTIVE",
            Some(database_event_settings("person.destroyed")),
            json!([]),
        )
        .await;
        seed_workflow_version(
            &workspace,
            "Track new people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let executive_id = Uuid::new_v4();
        let role_id = insert_role(&workspace, "Only executives").await;

        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            executive_id,
            "CEO",
            None,
        )
        .await;
        deny_object_read(&workspace, role_id, workspace.person_object_id).await;
        insert_row_level_read_rule(
            &workspace,
            role_id,
            workspace.person_object_id,
            "jobTitle",
            "IS",
            "CEO",
        )
        .await;
        request_application_role(&workspace, role_id).await;
        workspace
            .state
            .permission_cache
            .invalidate_workspace(workspace.workspace_id());

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let destroyed = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "destroyed",
                vec![record_event(
                    "event-1",
                    executive_id.simple().to_string().as_str(),
                    json!({ "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching a destroyed person inside the rule");

        assert_eq!(destroyed.events_matching, 0);
        assert_eq!(destroyed.runs_created, 0);
        assert!(run_rows(&workspace).await.is_empty());

        let created = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![record_event(
                    "event-2",
                    executive_id.simple().to_string().as_str(),
                    json!({ "jobTitle": "CEO" }),
                )],
            ))
            .await
            .expect("dispatching a created person inside the rule");

        assert_eq!(created.runs_created, 1);
        assert_eq!(run_rows(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_hidden_source_field_never_reaches_the_run_snapshot() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let mut settings = database_event_settings("person.updated");

        settings["fields"] = json!(["jobTitle", "city"]);

        seed_workflow_version(
            &workspace,
            "Title or city",
            "ACTIVE",
            Some(settings),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let person_id = Uuid::new_v4();

        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            person_id,
            "CEO",
            None,
        )
        .await;

        let record_id = person_id.simple().to_string();
        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let open = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "updated",
                vec![update_event("event-1", &record_id, &["jobTitle", "city"])],
            ))
            .await
            .expect("dispatching with the field readable");

        assert_eq!(open.runs_created, 1);

        let rows = run_rows(&workspace).await;

        assert_eq!(
            rows[0].state["stepInfos"]["trigger"]["result"]["properties"]["after"]["jobTitle"],
            "CEO"
        );

        let role_id = insert_role(&workspace, "No person title").await;

        hide_object_field(&workspace, role_id, workspace.person_object_id, "jobTitle").await;
        request_application_role(&workspace, role_id).await;
        workspace
            .state
            .permission_cache
            .invalidate_workspace(workspace.workspace_id());
        clear_queue(&workspace).await;

        let restricted = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let only_hidden = restricted
            .dispatch_record_events(&batch(
                &workspace,
                "updated",
                vec![update_event("event-2", &record_id, &["jobTitle"])],
            ))
            .await
            .expect("dispatching an update that only touches the hidden field");

        assert_eq!(only_hidden.events_matching, 0);
        assert_eq!(only_hidden.runs_created, 0);
        assert_eq!(run_rows(&workspace).await.len(), 1);

        let mixed = restricted
            .dispatch_record_events(&batch(
                &workspace,
                "updated",
                vec![update_event("event-3", &record_id, &["jobTitle", "city"])],
            ))
            .await
            .expect("dispatching an update that also touches a readable field");

        assert_eq!(mixed.runs_created, 1);

        let rows = run_rows(&workspace).await;
        let result = &rows[1].state["stepInfos"]["trigger"]["result"];

        assert_eq!(result["eventId"], "event-3");
        assert_eq!(result["properties"]["updatedFields"], json!(["city"]));
        assert_eq!(
            result["properties"]["after"].get("jobTitle"),
            None,
            "the hidden field never reaches the stored trigger payload"
        );
        assert_eq!(
            result["properties"]["before"].get("jobTitle"),
            None,
            "the hidden field never reaches the stored previous record"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_condition_reading_a_field_hidden_by_a_row_level_rule_matches_no_event() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let mut settings = database_event_settings("person.created");

        settings["condition"] = json!("company.position > 5");

        seed_workflow_version(
            &workspace,
            "Big companies",
            "ACTIVE",
            Some(settings),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let company_id = Uuid::new_v4();
        let person_id = Uuid::new_v4();

        insert_company(
            workspace.pool(),
            workspace.schema_name(),
            company_id,
            "Acme",
        )
        .await;
        set_company_position(&workspace, company_id, 10.0).await;
        insert_person(
            workspace.pool(),
            workspace.schema_name(),
            person_id,
            "CEO",
            Some(company_id),
        )
        .await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let event = |event_id: &str| {
            record_event(
                event_id,
                person_id.simple().to_string().as_str(),
                json!({ "companyId": company_id.to_string(), "jobTitle": "CEO" }),
            )
        };
        let open = dispatcher
            .dispatch_record_events(&batch(&workspace, "created", vec![event("event-1")]))
            .await
            .expect("dispatching with the position readable");

        assert_eq!(open.runs_created, 1);

        let role_id = insert_role(&workspace, "Rule hides the position").await;
        let rule_id = insert_row_level_read_rule(
            &workspace,
            role_id,
            workspace.company_object_id,
            "name",
            "CONTAINS",
            "Acme",
        )
        .await;

        hide_object_field_for_rule(
            &workspace,
            role_id,
            rule_id,
            workspace.company_object_id,
            "position",
        )
        .await;
        request_application_role(&workspace, role_id).await;
        workspace
            .state
            .permission_cache
            .invalidate_workspace(workspace.workspace_id());
        clear_queue(&workspace).await;

        let masked = WorkflowTriggerDispatcher::new(workspace.state.clone())
            .dispatch_record_events(&batch(&workspace, "created", vec![event("event-2")]))
            .await
            .expect("dispatching with the position hidden only by the rule");

        assert_eq!(masked.events_matching, 0);
        assert_eq!(masked.runs_created, 0);
        assert_eq!(run_rows(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn successive_updates_without_an_event_id_open_their_own_runs() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        seed_workflow_version(
            &workspace,
            "Track people",
            "ACTIVE",
            Some(database_event_settings("person.updated")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let record_id = Uuid::new_v4().simple().to_string();
        let update = |city: &str| {
            json!({
                "recordId": record_id,
                "userId": Value::Null,
                "workspaceMemberId": Value::Null,
                "properties": {
                    "after": { "city": city, "jobTitle": "CEO" },
                    "before": { "city": "Paris", "jobTitle": "CEO" },
                    "updatedFields": ["city"],
                },
            })
        };
        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());

        let london = dispatcher
            .dispatch_record_events(&batch(&workspace, "updated", vec![update("London")]))
            .await
            .expect("dispatching the first update");
        let madrid = dispatcher
            .dispatch_record_events(&batch(&workspace, "updated", vec![update("Madrid")]))
            .await
            .expect("dispatching the second update");
        let replay = dispatcher
            .dispatch_record_events(&batch(&workspace, "updated", vec![update("Madrid")]))
            .await
            .expect("replaying the second update");

        assert_eq!(london.runs_created, 1);
        assert_eq!(london.jobs_enqueued, 1);
        assert_eq!(madrid.runs_created, 1);
        assert_eq!(madrid.jobs_enqueued, 1);
        assert_eq!(replay.runs_created, 0);
        assert_eq!(replay.runs_reused, 1);
        assert_eq!(replay.jobs_enqueued, 0);
        assert_eq!(run_rows(&workspace).await.len(), 2);
        assert_eq!(queued_job_ids(&workspace).await.len(), 2);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_stale_enqueued_run_is_requeued_and_a_fresh_one_is_left_alone() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());
        let outcome = dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![created("event-1", "Ada")],
            ))
            .await
            .expect("dispatching the created event");
        let run = run_rows(&workspace)
            .await
            .into_iter()
            .next()
            .expect("the created run");
        let fresh = dispatcher
            .reconcile_stale_runs(workspace.workspace_id(), WORKFLOW_RUN_STALE_AFTER_SECONDS)
            .await
            .expect("reconciling the fresh run");

        assert_eq!(outcome.jobs_enqueued, 1);
        assert_eq!(run.status, WORKFLOW_RUN_STATUS_ENQUEUED);
        assert_eq!(fresh, WorkflowRunRecoveryOutcome::default());

        clear_queue(&workspace).await;

        let recovered = dispatcher
            .reconcile_stale_runs(workspace.workspace_id(), 0)
            .await
            .expect("reconciling the stale run");
        let again = dispatcher
            .reconcile_stale_runs(workspace.workspace_id(), 0)
            .await
            .expect("reconciling the recovered run twice");
        let recovered_row = run_rows(&workspace)
            .await
            .into_iter()
            .next()
            .expect("the recovered run");

        assert_eq!(recovered.runs_stale, 1);
        assert_eq!(recovered.jobs_requeued, 1);
        assert_eq!(recovered.runs_failed, 0);
        assert_eq!(again.runs_stale, 1);
        assert_eq!(again.jobs_requeued, 0);
        assert_eq!(again.runs_failed, 0);
        assert_eq!(recovered_row.status, WORKFLOW_RUN_STATUS_ENQUEUED);
        assert!(!recovered_row.ended_at);
        assert_eq!(queued_job_ids(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_stale_run_with_a_refused_job_is_marked_failed() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");

        seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        clear_queue(&workspace).await;

        let dispatcher = WorkflowTriggerDispatcher::new(workspace.state.clone());

        dispatcher
            .dispatch_record_events(&batch(
                &workspace,
                "created",
                vec![created("event-1", "Ada")],
            ))
            .await
            .expect("dispatching the created event");
        clear_queue(&workspace).await;

        let mut config = crate::query::runner::test_support::test_config(url.to_string());

        config.redis_url = String::from("redis://127.0.0.1:1");

        let unreachable = AppState::connect(&config)
            .await
            .expect("state without a reachable redis");
        let broken = WorkflowTriggerDispatcher::new(unreachable);
        let outcome = broken
            .reconcile_stale_runs(workspace.workspace_id(), 0)
            .await
            .expect("reconciling with an unreachable queue");
        let run = run_rows(&workspace)
            .await
            .into_iter()
            .next()
            .expect("the reconciled run");

        assert_eq!(outcome.runs_stale, 1);
        assert_eq!(outcome.jobs_requeued, 0);
        assert_eq!(outcome.runs_failed, 1);
        assert_eq!(run.status, WORKFLOW_RUN_STATUS_FAILED);
        assert!(run.ended_at);
        assert!(run.state["workflowRunError"].is_string());

        drop_workflow_workspace(&workspace).await;
    }
}
