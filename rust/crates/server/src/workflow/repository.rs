#![allow(dead_code)]

use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sha2::Digest;
use sha2::Sha256;
use sqlx::PgPool;
use uuid::Uuid;

use super::runner::status::RUN_STATUS_COMPLETED;
use super::runner::status::RUN_STATUS_FAILED;
use super::runner::status::RUN_STATUS_NOT_STARTED;
use super::runner::status::RUN_STATUS_STOPPED;
use super::trigger::WorkflowTriggerDefinition;
use super::trigger::WorkflowTriggerType;

pub const WORKFLOW_VERSION_STATUS_ACTIVE: &str = "ACTIVE";
pub const WORKFLOW_RUN_STATUS_ENQUEUED: &str = "ENQUEUED";
pub const WORKFLOW_RUN_STATUS_FAILED: &str = "FAILED";
pub const WORKFLOW_RUN_CREATED_BY_SOURCE_WORKFLOW: &str = "WORKFLOW";
pub const WORKFLOW_RUN_DEFAULT_NAME: &str = "Workflow";
pub const STEP_STATUS_NOT_STARTED: &str = "NOT_STARTED";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowError {
    Database(String),
    InvalidTrigger(String),
}

impl std::fmt::Display for WorkflowError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(message) => write!(formatter, "WORKFLOW_DATABASE_ERROR: {message}"),
            Self::InvalidTrigger(message) => {
                write!(formatter, "WORKFLOW_INVALID_TRIGGER: {message}")
            }
        }
    }
}

impl std::error::Error for WorkflowError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveWorkflowTrigger {
    pub core_workflow_id: Uuid,
    pub core_workflow_version_id: Uuid,
    pub workflow_name: Option<String>,
    pub application_id: Uuid,
    pub trigger: WorkflowTriggerDefinition,
    pub steps: Option<Value>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct ActiveWorkflowVersionRow {
    core_workflow_id: Uuid,
    core_workflow_version_id: Uuid,
    workflow_name: Option<String>,
    application_id: Uuid,
    triggers: Option<Value>,
    steps: Option<Value>,
}

pub async fn load_active_workflow_triggers(
    pool: &PgPool,
    workspace_id: Uuid,
) -> Result<Vec<ActiveWorkflowTrigger>, WorkflowError> {
    let rows = sqlx::query_as::<_, ActiveWorkflowVersionRow>(
        "SELECT wv.\"coreWorkflowId\" AS core_workflow_id, \
                wv.id AS core_workflow_version_id, \
                w.name AS workflow_name, \
                wv.\"applicationId\" AS application_id, \
                wv.triggers AS triggers, \
                wv.steps AS steps \
         FROM core.\"workflowVersion\" wv \
         JOIN core.workflow w ON w.id = wv.\"coreWorkflowId\" \
         WHERE wv.\"workspaceId\" = $1 AND wv.status = $2::core.\"workflowVersion_status_enum\"",
    )
    .bind(workspace_id)
    .bind(WORKFLOW_VERSION_STATUS_ACTIVE)
    .fetch_all(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    let mut triggers = Vec::new();

    for row in rows {
        let Some(trigger) = first_database_event_trigger(row.triggers.as_ref()) else {
            continue;
        };

        triggers.push(ActiveWorkflowTrigger {
            core_workflow_id: row.core_workflow_id,
            core_workflow_version_id: row.core_workflow_version_id,
            workflow_name: row.workflow_name,
            application_id: row.application_id,
            trigger,
            steps: row.steps,
        });
    }

    Ok(triggers)
}

pub fn first_database_event_trigger(triggers: Option<&Value>) -> Option<WorkflowTriggerDefinition> {
    let triggers = triggers?.as_array()?;

    for trigger in triggers {
        let Some(trigger) = trigger.as_object() else {
            continue;
        };

        let trigger_type = trigger
            .get("type")
            .and_then(Value::as_str)
            .and_then(WorkflowTriggerType::parse);

        if trigger_type != Some(WorkflowTriggerType::DatabaseEvent) {
            continue;
        }

        let name = trigger
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();

        let settings = trigger.get("settings").cloned().unwrap_or(Value::Null);
        let next_step_ids = trigger
            .get("nextStepIds")
            .and_then(Value::as_array)
            .map(|step_ids| {
                step_ids
                    .iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        return Some(WorkflowTriggerDefinition {
            name,
            trigger_type: WorkflowTriggerType::DatabaseEvent,
            settings,
            next_step_ids,
            raw: Value::Object(trigger.clone()),
        });
    }

    None
}

pub fn build_workflow_run_state(
    trigger: &Value,
    steps: &Value,
    trigger_payload: &Value,
    error: Option<&str>,
) -> Value {
    let mut step_infos = Map::new();
    step_infos.insert(
        String::from("trigger"),
        json!({ "status": STEP_STATUS_NOT_STARTED, "result": trigger_payload }),
    );

    if let Some(steps) = steps.as_array() {
        for step in steps {
            let Some(step_id) = step.get("id").and_then(Value::as_str) else {
                continue;
            };
            step_infos.insert(
                step_id.to_string(),
                json!({ "status": STEP_STATUS_NOT_STARTED }),
            );
        }
    }

    let mut state = Map::new();
    state.insert(
        String::from("flow"),
        json!({ "trigger": trigger, "steps": steps }),
    );
    state.insert(String::from("stepInfos"), Value::Object(step_infos));

    if let Some(error) = error {
        state.insert(
            String::from("workflowRunError"),
            Value::String(error.to_string()),
        );
    }

    Value::Object(state)
}

pub fn workflow_run_id_for_event(workflow_version_id: Uuid, event_id: &str) -> Uuid {
    let mut hasher = Sha256::new();
    hasher.update(workflow_version_id.as_bytes());
    hasher.update(b"\x1f");
    hasher.update(event_id.as_bytes());

    let digest = hasher.finalize();
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x80;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    Uuid::from_bytes(bytes)
}

pub fn workflow_run_name(workflow_name: Option<&str>, previous_run_count: i64) -> String {
    let name = workflow_name
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
        .unwrap_or(WORKFLOW_RUN_DEFAULT_NAME);

    format!("#{} - {}", previous_run_count + 1, name)
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowRunRequest {
    pub workspace_id: Uuid,
    pub core_workflow_id: Uuid,
    pub core_workflow_version_id: Uuid,
    pub application_id: Uuid,
    pub workflow_name: Option<String>,
    pub trigger: Value,
    pub steps: Value,
    pub trigger_payload: Value,
    pub workflow_run_id: Uuid,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowRunCreation {
    pub workflow_run_id: Uuid,
    pub created: bool,
}

pub fn workflow_run_table(schema_name: &str) -> String {
    format!("\"{}\"", schema_name.replace('"', "\"\""))
}

pub fn workflow_run_enum_type(schema_name: &str, column: &str) -> String {
    format!(
        "{}.\"workflowRun_{column}_enum\"",
        workflow_run_table(schema_name)
    )
}

pub async fn create_workflow_run(
    pool: &PgPool,
    request: &WorkflowRunRequest,
) -> Result<WorkflowRunCreation, WorkflowError> {
    let schema_name = nudge_core::ids::workspace_schema_name(&request.workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let status_type = workflow_run_enum_type(&schema_name, "status");
    let created_source_type = workflow_run_enum_type(&schema_name, "createdBySource");
    let updated_source_type = workflow_run_enum_type(&schema_name, "updatedBySource");

    let previous_run_count = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} WHERE \"coreWorkflowId\" = $1"
    )))
    .bind(request.core_workflow_id)
    .fetch_one(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    let position = sqlx::query_scalar::<_, Option<f64>>(sqlx::AssertSqlSafe(format!(
        "SELECT min(\"position\")::double precision FROM {table}"
    )))
    .fetch_one(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?
    .unwrap_or(1.0)
        - 1.0;

    let state = build_workflow_run_state(
        &request.trigger,
        &request.steps,
        &request.trigger_payload,
        None,
    );

    let actor_name = request
        .workflow_name
        .as_deref()
        .map(|name| name.trim())
        .filter(|name| !name.is_empty())
        .unwrap_or(WORKFLOW_RUN_DEFAULT_NAME)
        .to_string();
    let actor_context = json!({ "applicationId": request.application_id.to_string() });

    let insert = sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO {table} (id, name, \"enqueuedAt\", status, \
                \"createdBySource\", \"createdByName\", \"createdByContext\", \
                \"updatedBySource\", \"updatedByName\", \"updatedByContext\", \
                state, \"coreWorkflowId\", \"coreWorkflowVersionId\", position) \
         VALUES ($1, $2, now(), $3::text::{status_type}, $4::text::{created_source_type}, $5, $6::jsonb, \
                $7::text::{updated_source_type}, $5, $6::jsonb, $8::jsonb, $9, $10, $11) \
         ON CONFLICT (id) DO NOTHING"
    )))
    .bind(request.workflow_run_id)
    .bind(workflow_run_name(
        request.workflow_name.as_deref(),
        previous_run_count,
    ))
    .bind(WORKFLOW_RUN_STATUS_ENQUEUED)
    .bind(WORKFLOW_RUN_CREATED_BY_SOURCE_WORKFLOW)
    .bind(&actor_name)
    .bind(&actor_context)
    .bind(WORKFLOW_RUN_CREATED_BY_SOURCE_WORKFLOW)
    .bind(state)
    .bind(request.core_workflow_id)
    .bind(request.core_workflow_version_id)
    .bind(position)
    .execute(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(WorkflowRunCreation {
        workflow_run_id: request.workflow_run_id,
        created: insert.rows_affected() > 0,
    })
}

pub async fn fail_workflow_run(
    pool: &PgPool,
    workspace_id: Uuid,
    workflow_run_id: Uuid,
    error_message: &str,
) -> Result<(), WorkflowError> {
    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let status_type = workflow_run_enum_type(&schema_name, "status");

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE {table} SET status = $1::text::{status_type}, \"endedAt\" = now(), \
                state = jsonb_set(state, '{{workflowRunError}}', to_jsonb($2::text)) \
         WHERE id = $3"
    )))
    .bind(WORKFLOW_RUN_STATUS_FAILED)
    .bind(error_message)
    .bind(workflow_run_id)
    .execute(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(())
}

pub fn staled_runs_where(status_type: &str) -> String {
    format!(
        "(\"status\"::text = $3 \
         OR (\"status\" = $1::text::{status_type} \
             AND (\"enqueuedAt\" < now() - make_interval(secs => $2::double precision) \
                  OR \"enqueuedAt\" IS NULL)))"
    )
}

pub async fn workflow_run_table_exists(
    pool: &PgPool,
    workspace_id: Uuid,
) -> Result<bool, WorkflowError> {
    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);

    let registered: bool = sqlx::query_scalar(
        "SELECT to_regclass(format('\"%s\".\"workflowRun\"', $1::text)) IS NOT NULL",
    )
    .bind(schema_name.as_str())
    .fetch_one(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(registered)
}

pub async fn stale_workflow_run_ids(
    pool: &PgPool,
    workspace_id: Uuid,
    older_than_seconds: i64,
    after_run_id: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Uuid>, WorkflowError> {
    if !workflow_run_table_exists(pool, workspace_id).await? {
        return Ok(Vec::new());
    }

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let where_clause = staled_runs_where(&workflow_run_enum_type(&schema_name, "status"));

    let ids = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM {table} WHERE {where_clause} \
         AND ($4::uuid IS NULL OR id > $4) \
         ORDER BY id ASC LIMIT $5"
    )))
    .bind(WORKFLOW_RUN_STATUS_ENQUEUED)
    .bind(older_than_seconds as f64)
    .bind(RUN_STATUS_NOT_STARTED)
    .bind(after_run_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(ids)
}

pub async fn has_staled_workflow_runs(
    pool: &PgPool,
    workspace_id: Uuid,
    older_than_seconds: i64,
) -> Result<bool, WorkflowError> {
    if !workflow_run_table_exists(pool, workspace_id).await? {
        return Ok(false);
    }

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let where_clause = staled_runs_where(&workflow_run_enum_type(&schema_name, "status"));

    let found: Option<i32> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT 1 FROM {table} WHERE {where_clause} LIMIT 1"
    )))
    .bind(WORKFLOW_RUN_STATUS_ENQUEUED)
    .bind(older_than_seconds as f64)
    .bind(RUN_STATUS_NOT_STARTED)
    .fetch_optional(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(found.is_some())
}

pub async fn claim_staled_workflow_runs(
    pool: &PgPool,
    workspace_id: Uuid,
    older_than_seconds: i64,
    run_ids: &[Uuid],
) -> Result<Vec<Uuid>, WorkflowError> {
    if run_ids.is_empty() {
        return Ok(Vec::new());
    }

    if !workflow_run_table_exists(pool, workspace_id).await? {
        return Ok(Vec::new());
    }

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let status_type = workflow_run_enum_type(&schema_name, "status");
    let where_clause = staled_runs_where(status_type.as_str());

    let ids = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(format!(
        "UPDATE {table} SET status = $1::text::{status_type}, \"enqueuedAt\" = now() \
         WHERE {where_clause} AND id = ANY($4::uuid[]) RETURNING id"
    )))
    .bind(WORKFLOW_RUN_STATUS_ENQUEUED)
    .bind(older_than_seconds as f64)
    .bind(RUN_STATUS_NOT_STARTED)
    .bind(run_ids)
    .fetch_all(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(ids)
}

pub fn stuck_runs_where(status_type: &str) -> String {
    format!(
        "\"status\" = $1::text::{status_type} \
         AND \"updatedAt\" < now() - make_interval(secs => $2::double precision)"
    )
}

pub async fn stuck_workflow_run_ids(
    pool: &PgPool,
    workspace_id: Uuid,
    status: &str,
    older_than_seconds: i64,
    after_run_id: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Uuid>, WorkflowError> {
    if !workflow_run_table_exists(pool, workspace_id).await? {
        return Ok(Vec::new());
    }

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let where_clause = stuck_runs_where(&workflow_run_enum_type(&schema_name, "status"));

    let ids = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM {table} WHERE {where_clause} \
         AND ($3::uuid IS NULL OR id > $3) \
         ORDER BY id ASC LIMIT $4"
    )))
    .bind(status)
    .bind(older_than_seconds as f64)
    .bind(after_run_id)
    .bind(limit)
    .fetch_all(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(ids)
}

pub async fn has_stuck_workflow_runs(
    pool: &PgPool,
    workspace_id: Uuid,
    status: &str,
    older_than_seconds: i64,
) -> Result<bool, WorkflowError> {
    if !workflow_run_table_exists(pool, workspace_id).await? {
        return Ok(false);
    }

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let where_clause = stuck_runs_where(&workflow_run_enum_type(&schema_name, "status"));

    let found: Option<i32> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT 1 FROM {table} WHERE {where_clause} LIMIT 1"
    )))
    .bind(status)
    .bind(older_than_seconds as f64)
    .fetch_optional(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(found.is_some())
}

pub async fn stop_workflow_run(
    pool: &PgPool,
    workspace_id: Uuid,
    workflow_run_id: Uuid,
    state: &Value,
    step_logs: &Value,
) -> Result<(), WorkflowError> {
    let progress = WorkflowRunProgress {
        status: RUN_STATUS_STOPPED.to_string(),
        state: state.clone(),
        step_logs: step_logs.clone(),
        finished: true,
    };

    persist_workflow_run_progress(pool, workspace_id, workflow_run_id, &progress).await
}

pub async fn provisioned_workspace_ids(
    pool: &PgPool,
    after_workspace_id: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Uuid>, WorkflowError> {
    let ids = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM core.\"workspace\" \
         WHERE \"databaseSchema\" IS NOT NULL \
         AND \"activationStatus\"::text IN ('CREATED', 'ACTIVE') \
         AND ($2::uuid IS NULL OR id > $2) \
         ORDER BY id ASC LIMIT $1",
    )
    .bind(limit)
    .bind(after_workspace_id)
    .fetch_all(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(ids)
}

pub async fn active_workspace_ids(
    pool: &PgPool,
    after_workspace_id: Option<Uuid>,
    limit: i64,
) -> Result<Vec<Uuid>, WorkflowError> {
    let ids = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM core.\"workspace\" \
         WHERE \"databaseSchema\" IS NOT NULL \
         AND \"activationStatus\"::text = 'ACTIVE' \
         AND ($2::uuid IS NULL OR id > $2) \
         ORDER BY id ASC LIMIT $1",
    )
    .bind(limit)
    .bind(after_workspace_id)
    .fetch_all(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(ids)
}

pub async fn has_workflow_runs_to_clean(
    pool: &PgPool,
    workspace_id: Uuid,
    threshold_days: i64,
    runs_to_keep: i64,
) -> Result<bool, WorkflowError> {
    if !workflow_run_table_exists(pool, workspace_id).await? {
        return Ok(false);
    }

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let status_type = workflow_run_enum_type(&schema_name, "status");

    let old_exists: Option<i64> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT 1 FROM {table} \
         WHERE status IN ($1::text::{status_type}, $2::text::{status_type}) \
         AND \"createdAt\" < now() - make_interval(days => $3::int) \
         LIMIT 1"
    )))
    .bind(RUN_STATUS_COMPLETED)
    .bind(RUN_STATUS_FAILED)
    .bind(threshold_days as i32)
    .fetch_optional(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    if old_exists.is_some() {
        return Ok(true);
    }

    let ended_count: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} \
         WHERE status IN ($1::text::{status_type}, $2::text::{status_type})"
    )))
    .bind(RUN_STATUS_COMPLETED)
    .bind(RUN_STATUS_FAILED)
    .fetch_one(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(ended_count > runs_to_keep)
}

pub async fn delete_old_workflow_runs(
    pool: &PgPool,
    workspace_id: Uuid,
    threshold_days: i64,
    batch_size: i64,
) -> Result<usize, WorkflowError> {
    if !workflow_run_table_exists(pool, workspace_id).await? {
        return Ok(0);
    }

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let status_type = workflow_run_enum_type(&schema_name, "status");

    let ids = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(format!(
        "DELETE FROM {table} WHERE id IN ( \
            SELECT id FROM {table} \
            WHERE status IN ($1::text::{status_type}, $2::text::{status_type}) \
            AND \"createdAt\" < now() - make_interval(days => $3::int) \
            ORDER BY id ASC LIMIT $4) RETURNING id"
    )))
    .bind(RUN_STATUS_COMPLETED)
    .bind(RUN_STATUS_FAILED)
    .bind(threshold_days as i32)
    .bind(batch_size)
    .fetch_all(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(ids.len())
}

pub async fn delete_excess_workflow_runs(
    pool: &PgPool,
    workspace_id: Uuid,
    runs_to_keep: i64,
    batch_size: i64,
) -> Result<usize, WorkflowError> {
    if !workflow_run_table_exists(pool, workspace_id).await? {
        return Ok(0);
    }

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let status_type = workflow_run_enum_type(&schema_name, "status");

    let ids = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(format!(
        "WITH ranked_runs AS ( \
            SELECT id, ROW_NUMBER() OVER ( \
                PARTITION BY \"coreWorkflowId\", CASE WHEN \"coreWorkflowId\" IS NULL THEN id END \
                ORDER BY \"createdAt\" DESC) AS rn \
            FROM {table} \
            WHERE status IN ($1::text::{status_type}, $2::text::{status_type}) \
         ), runs_to_delete AS ( \
            SELECT id FROM ranked_runs WHERE rn > $3 ORDER BY rn ASC LIMIT $4 \
         ) \
         DELETE FROM {table} WHERE id IN (SELECT id FROM runs_to_delete) RETURNING id"
    )))
    .bind(RUN_STATUS_COMPLETED)
    .bind(RUN_STATUS_FAILED)
    .bind(runs_to_keep)
    .bind(batch_size)
    .fetch_all(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(ids.len())
}

pub fn workflow_run_trigger_settings(
    trigger: &WorkflowTriggerDefinition,
) -> Result<super::trigger::DatabaseEventTriggerSettings, WorkflowError> {
    trigger.database_event_settings().ok_or_else(|| {
        WorkflowError::InvalidTrigger(String::from("The trigger is not a database event trigger"))
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowRunRecord {
    pub id: Uuid,
    pub status: String,
    pub state: Value,
    pub step_logs: Value,
    pub has_started_at: bool,
    pub has_ended_at: bool,
    pub core_workflow_version_id: Option<Uuid>,
    pub application_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowRunProgress {
    pub status: String,
    pub state: Value,
    pub step_logs: Value,
    pub finished: bool,
}

pub async fn load_workflow_run(
    pool: &PgPool,
    workspace_id: Uuid,
    workflow_run_id: Uuid,
) -> Result<Option<WorkflowRunRecord>, WorkflowError> {
    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));

    let row = sqlx::query_as::<
        _,
        (
            Uuid,
            String,
            Value,
            Option<Value>,
            Option<chrono::DateTime<chrono::Utc>>,
            Option<chrono::DateTime<chrono::Utc>>,
            Option<Uuid>,
            Option<Uuid>,
        ),
    >(sqlx::AssertSqlSafe(format!(
        "SELECT r.id, r.status::text, r.state, r.\"stepLogs\", r.\"startedAt\", r.\"endedAt\", \
                    r.\"coreWorkflowVersionId\", v.\"applicationId\" \
             FROM {table} r \
             LEFT JOIN core.\"workflowVersion\" v ON v.id = r.\"coreWorkflowVersionId\" \
             WHERE r.id = $1"
    )))
    .bind(workflow_run_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?;

    let Some((id, status, state, step_logs, started_at, ended_at, version_id, application_id)) =
        row
    else {
        return Ok(None);
    };

    Ok(Some(WorkflowRunRecord {
        id,
        status,
        state,
        step_logs: step_logs.unwrap_or(Value::Null),
        has_started_at: started_at.is_some(),
        has_ended_at: ended_at.is_some(),
        core_workflow_version_id: version_id,
        application_id,
    }))
}

pub async fn persist_workflow_run_progress(
    pool: &PgPool,
    workspace_id: Uuid,
    workflow_run_id: Uuid,
    progress: &WorkflowRunProgress,
) -> Result<(), WorkflowError> {
    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));
    let status_type = workflow_run_enum_type(&schema_name, "status");

    let sql = if progress.finished {
        format!(
            "UPDATE {table} SET status = $1::text::{status_type}, state = $2::jsonb, \
                    \"stepLogs\" = $3::jsonb, \"startedAt\" = COALESCE(\"startedAt\", now()), \
                    \"endedAt\" = COALESCE(\"endedAt\", now()), \"updatedAt\" = now() \
             WHERE id = $4"
        )
    } else {
        format!(
            "UPDATE {table} SET status = $1::text::{status_type}, state = $2::jsonb, \
                    \"stepLogs\" = $3::jsonb, \"startedAt\" = COALESCE(\"startedAt\", now()), \
                    \"updatedAt\" = now() \
             WHERE id = $4"
        )
    };

    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(progress.status.as_str())
        .bind(&progress.state)
        .bind(&progress.step_logs)
        .bind(workflow_run_id)
        .execute(pool)
        .await
        .map_err(|error| WorkflowError::Database(error.to_string()))?;

    Ok(())
}

pub async fn reload_workflow_run_status(
    pool: &PgPool,
    workspace_id: Uuid,
    workflow_run_id: Uuid,
) -> Result<Option<String>, WorkflowError> {
    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("{}.\"workflowRun\"", workflow_run_table(&schema_name));

    let status = sqlx::query_scalar::<_, Option<String>>(sqlx::AssertSqlSafe(format!(
        "SELECT status::text FROM {table} WHERE id = $1"
    )))
    .bind(workflow_run_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| WorkflowError::Database(error.to_string()))?
    .flatten();

    Ok(status)
}

#[cfg(test)]
mod db_tests {
    use serde_json::json;

    use super::*;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use crate::workflow::test_support::database_event_settings;
    use crate::workflow::test_support::drop_workflow_workspace;
    use crate::workflow::test_support::run_rows;
    use crate::workflow::test_support::seed_workflow_version;
    use crate::workflow::test_support::seeded_workflow_workspace;
    use crate::workflow::test_support::WorkflowWorkspace;

    fn request(
        workspace: &WorkflowWorkspace,
        version: (Uuid, Uuid),
        event_id: &str,
    ) -> WorkflowRunRequest {
        WorkflowRunRequest {
            workspace_id: workspace.workspace_id(),
            core_workflow_id: version.0,
            core_workflow_version_id: version.1,
            application_id: workspace.application_id,
            workflow_name: Some(String::from("Enrich people")),
            trigger: json!({
                "name": "Person created",
                "type": "DATABASE_EVENT",
                "settings": database_event_settings("person.created"),
                "nextStepIds": ["step-1"],
            }),
            steps: json!([{ "id": "step-1" }, { "id": "step-2" }]),
            trigger_payload: json!({ "eventId": event_id, "recordId": "record-1" }),
            workflow_run_id: workflow_run_id_for_event(version.1, event_id),
        }
    }

    #[tokio::test]
    async fn only_active_versions_with_a_database_event_trigger_are_loaded() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let active = seed_workflow_version(
            &workspace,
            "person created",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([{ "id": "step-1" }]),
        )
        .await;
        seed_workflow_version(
            &workspace,
            "person updated",
            "DRAFT",
            Some(database_event_settings("person.updated")),
            json!([]),
        )
        .await;
        seed_workflow_version(&workspace, "manual only", "ACTIVE", None, json!([])).await;

        let triggers = load_active_workflow_triggers(workspace.pool(), workspace.workspace_id())
            .await
            .expect("loading the workflow triggers");

        assert_eq!(triggers.len(), 1);
        assert_eq!(triggers[0].core_workflow_id, active.0);
        assert_eq!(triggers[0].core_workflow_version_id, active.1);
        assert_eq!(triggers[0].workflow_name.as_deref(), Some("person created"));
        assert_eq!(triggers[0].application_id, workspace.application_id);
        assert_eq!(triggers[0].trigger.name, "person created");
        assert_eq!(triggers[0].trigger.settings["eventName"], "person.created");
        assert_eq!(triggers[0].steps, Some(json!([{ "id": "step-1" }])));

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn the_run_row_carries_the_trigger_snapshot_and_the_run_number() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let version = seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([{ "id": "step-1" }, { "id": "step-2" }]),
        )
        .await;

        let first = create_workflow_run(workspace.pool(), &request(&workspace, version, "event-1"))
            .await
            .expect("creating the first run");
        let second =
            create_workflow_run(workspace.pool(), &request(&workspace, version, "event-2"))
                .await
                .expect("creating the second run");

        assert!(first.created);
        assert!(second.created);

        let rows = run_rows(&workspace).await;

        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].status, WORKFLOW_RUN_STATUS_ENQUEUED);
        assert_eq!(rows[0].name.as_deref(), Some("#1 - Enrich people"));
        assert_eq!(rows[1].name.as_deref(), Some("#2 - Enrich people"));
        assert_eq!(
            rows[0].created_by_source,
            WORKFLOW_RUN_CREATED_BY_SOURCE_WORKFLOW
        );
        assert_eq!(
            rows[0].created_by_context,
            json!({ "applicationId": workspace.application_id.to_string() }),
            "the run acts through the application owning its workflow"
        );
        assert!(rows[0].enqueued_at);
        assert!(!rows[0].ended_at);
        assert_eq!(rows[0].core_workflow_version_id, Some(version.1));
        assert_eq!(
            rows[0].state["flow"]["trigger"]["settings"]["eventName"],
            "person.created"
        );
        assert_eq!(
            rows[0].state["flow"]["trigger"]["nextStepIds"],
            json!(["step-1"]),
            "the run snapshot stores the trigger the runner walks"
        );
        assert_eq!(
            rows[0].state["flow"]["steps"].as_array().map(Vec::len),
            Some(2)
        );
        assert_eq!(
            rows[0].state["stepInfos"]["trigger"]["result"]["eventId"],
            "event-1"
        );
        assert_eq!(
            rows[0].state["stepInfos"]["step-2"]["status"],
            "NOT_STARTED"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn only_a_stale_open_run_is_offered_for_recovery() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let version = seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        let enqueued =
            create_workflow_run(workspace.pool(), &request(&workspace, version, "event-1"))
                .await
                .expect("creating the open run");
        let ended = create_workflow_run(workspace.pool(), &request(&workspace, version, "event-2"))
            .await
            .expect("creating the ended run");

        fail_workflow_run(
            workspace.pool(),
            workspace.workspace_id(),
            ended.workflow_run_id,
            "dropped",
        )
        .await
        .expect("failing the ended run");

        assert_eq!(
            stale_workflow_run_ids(workspace.pool(), workspace.workspace_id(), 120, None, 50)
                .await
                .expect("reading the fresh runs"),
            Vec::<Uuid>::new()
        );
        let all_workspaces = provisioned_workspace_ids(workspace.pool(), None, i64::MAX)
            .await
            .expect("listing the provisioned workspaces");
        let universe = all_workspaces.len();
        let database = sqlx::query_scalar::<_, String>("SELECT current_database()")
            .fetch_one(workspace.pool())
            .await
            .expect("reading the harness database name");
        let mut cursor = None;
        let mut walked = Vec::new();
        let mut pages = 0;

        while pages <= universe {
            let page = provisioned_workspace_ids(workspace.pool(), cursor, 1)
                .await
                .expect("walking one workspace page");

            if page.is_empty() {
                break;
            }

            pages += 1;
            cursor = page.last().copied();
            walked.extend(page);
        }

        assert_eq!(
            pages, universe,
            "the workspace walk must terminate on its own cursor: {pages} single-row pages for \
             {universe} rows matching \"databaseSchema\" IS NOT NULL AND \"activationStatus\" \
             IN ('CREATED', 'ACTIVE') in core.workspace of database {database}"
        );
        assert_eq!(
            walked, all_workspaces,
            "the keyset cursor visits every provisioned workspace once, in id order, over \
             {universe} rows of database {database}"
        );
        assert!(
            walked.contains(&workspace.workspace_id()),
            "the sweep reaches a workspace created after the ones already provisioned"
        );
        assert_eq!(
            stale_workflow_run_ids(workspace.pool(), workspace.workspace_id(), 0, None, 50)
                .await
                .expect("reading the open runs"),
            vec![enqueued.workflow_run_id]
        );
        assert_eq!(
            stale_workflow_run_ids(
                workspace.pool(),
                workspace.workspace_id(),
                0,
                Some(enqueued.workflow_run_id),
                50,
            )
            .await
            .expect("reading the runs after the cursor"),
            Vec::<Uuid>::new(),
            "a run already behind the cursor is offered once"
        );
        assert_eq!(
            stale_workflow_run_ids(workspace.pool(), Uuid::new_v4(), 0, None, 50)
                .await
                .expect("reading the runs of a workspace without the table"),
            Vec::<Uuid>::new()
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn the_same_event_reopens_no_second_run() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let version = seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;
        let shared = request(&workspace, version, "event-1");

        let first = create_workflow_run(workspace.pool(), &shared)
            .await
            .expect("creating the run");
        let replay = create_workflow_run(workspace.pool(), &shared)
            .await
            .expect("replaying the run");

        assert!(first.created);
        assert!(!replay.created);
        assert_eq!(replay.workflow_run_id, first.workflow_run_id);
        assert_eq!(run_rows(&workspace).await.len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_failed_run_ends_with_its_error_in_the_state() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let version = seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;
        let creation =
            create_workflow_run(workspace.pool(), &request(&workspace, version, "event-1"))
                .await
                .expect("creating the run");

        fail_workflow_run(
            workspace.pool(),
            workspace.workspace_id(),
            creation.workflow_run_id,
            "the queue refused the job",
        )
        .await
        .expect("failing the run");

        let rows = run_rows(&workspace).await;

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, WORKFLOW_RUN_STATUS_FAILED);
        assert!(rows[0].ended_at);
        assert_eq!(
            rows[0].state["workflowRunError"],
            "the queue refused the job"
        );
        assert_eq!(
            rows[0].state["stepInfos"]["trigger"]["status"],
            "NOT_STARTED"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_missing_run_table_is_reported_as_a_database_error() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let version = seed_workflow_version(
            &workspace,
            "Enrich people",
            "ACTIVE",
            Some(database_event_settings("person.created")),
            json!([]),
        )
        .await;

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP TABLE \"{}\".\"workflowRun\" CASCADE",
            workspace.schema_name()
        )))
        .execute(workspace.pool())
        .await
        .expect("dropping the run table of the test schema");

        let missing =
            create_workflow_run(workspace.pool(), &request(&workspace, version, "event-1")).await;

        assert!(matches!(missing, Err(WorkflowError::Database(_))));

        drop_workflow_workspace(&workspace).await;
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_the_first_database_event_trigger_is_kept() {
        let triggers = json!([
            { "name": "Manual", "type": "MANUAL", "settings": {} },
            { "name": "On create", "type": "DATABASE_EVENT", "settings": { "eventName": "person.created" }, "nextStepIds": ["step-1"] },
            { "name": "Cron", "type": "CRON", "settings": { "pattern": "* * * * *" } }
        ]);

        let trigger = first_database_event_trigger(Some(&triggers)).expect("a trigger is found");
        assert_eq!(trigger.name, "On create");
        assert_eq!(trigger.trigger_type, WorkflowTriggerType::DatabaseEvent);
        assert_eq!(trigger.next_step_ids, vec![String::from("step-1")]);
        assert_eq!(
            trigger.raw,
            json!({
                "name": "On create",
                "type": "DATABASE_EVENT",
                "settings": { "eventName": "person.created" },
                "nextStepIds": ["step-1"],
            }),
            "the whole trigger is snapshotted so the runner can walk its steps"
        );
    }

    #[test]
    fn a_version_without_a_database_event_trigger_is_skipped() {
        let triggers = json!([{ "name": "Manual", "type": "MANUAL", "settings": {} }]);
        assert!(first_database_event_trigger(Some(&triggers)).is_none());
        assert!(first_database_event_trigger(None).is_none());
    }

    #[test]
    fn the_run_state_carries_the_flow_the_trigger_payload_and_the_steps() {
        let state = build_workflow_run_state(
            &json!({ "type": "DATABASE_EVENT", "settings": { "eventName": "person.created" } }),
            &json!([{ "id": "step-1" }, { "id": "step-2" }]),
            &json!({ "recordId": "record-1" }),
            None,
        );

        assert_eq!(
            state["flow"]["trigger"]["settings"]["eventName"],
            "person.created"
        );
        assert_eq!(state["flow"]["steps"].as_array().map(Vec::len), Some(2));
        assert_eq!(
            state["stepInfos"]["trigger"],
            json!({ "status": "NOT_STARTED", "result": { "recordId": "record-1" } })
        );
        assert_eq!(state["stepInfos"]["step-1"]["status"], "NOT_STARTED");
        assert_eq!(state["stepInfos"]["step-2"]["status"], "NOT_STARTED");
        assert!(state.get("workflowRunError").is_none());
    }

    #[test]
    fn a_failed_run_keeps_its_error_in_the_state() {
        let state = build_workflow_run_state(&json!({}), &json!([]), &json!({}), Some("boom"));
        assert_eq!(state["workflowRunError"], "boom");
    }

    #[test]
    fn the_run_id_is_derived_from_the_version_and_the_event() {
        let version_id = Uuid::new_v4();
        let first = workflow_run_id_for_event(version_id, "event-1");
        let second = workflow_run_id_for_event(version_id, "event-1");
        let other_event = workflow_run_id_for_event(version_id, "event-2");
        let other_version = workflow_run_id_for_event(Uuid::new_v4(), "event-1");

        assert_eq!(first, second);
        assert_ne!(first, other_event);
        assert_ne!(first, other_version);
    }

    #[test]
    fn the_run_name_counts_the_previous_runs_of_the_workflow() {
        assert_eq!(
            workflow_run_name(Some("Onboarding"), 0),
            String::from("#1 - Onboarding")
        );
        assert_eq!(
            workflow_run_name(Some("Onboarding"), 4),
            String::from("#5 - Onboarding")
        );
        assert_eq!(workflow_run_name(None, 0), String::from("#1 - Workflow"));
    }
}
