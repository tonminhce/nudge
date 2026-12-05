use serde_json::json;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::query::runner::test_support::SeededWorkspace;
use crate::state::AppState;
use crate::workflow::dispatcher::WORKFLOW_DISPATCH_EVENT;
use crate::workflow::repository::workflow_run_table;

pub(crate) struct WorkflowWorkspace {
    pub seeded: SeededWorkspace,
    pub state: AppState,
    pub application_id: Uuid,
    pub person_object_id: Uuid,
    pub company_object_id: Uuid,
}

impl WorkflowWorkspace {
    pub(crate) fn workspace_id(&self) -> Uuid {
        self.seeded.workspace_id
    }

    pub(crate) fn schema_name(&self) -> &str {
        self.seeded.schema_name.as_str()
    }

    pub(crate) fn pool(&self) -> &PgPool {
        &self.seeded.state.core_pool
    }
}

pub(crate) async fn seeded_workflow_workspace(url: &str) -> Option<WorkflowWorkspace> {
    let redis_url = crate::test_support::test_redis_url()?;
    let seeded = crate::query::runner::test_support::seeded_workspace(url)
        .await
        .expect("seeded workflow workspace");

    let mut config = crate::query::runner::test_support::test_config(url.to_string());
    config.redis_url = redis_url;
    config.app_secret = String::from("workflow-db-test-secret");

    let state = AppState::connect(&config)
        .await
        .expect("workflow db test state");

    let has_run_table: bool = sqlx::query_scalar(
        "SELECT to_regclass($1) IS NOT NULL FROM core.\"workspace\" WHERE id = $2",
    )
    .bind(format!(
        "{}.\"workflowRun\"",
        workflow_run_table(&seeded.schema_name)
    ))
    .bind(seeded.workspace_id)
    .fetch_one(&seeded.state.core_pool)
    .await
    .expect("checking the seeded workflow run table");

    assert!(
        has_run_table,
        "the standard object seed must create the workflow run table"
    );

    let application_id: Uuid = sqlx::query_scalar(
        "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
    )
    .bind(seeded.workspace_id)
    .fetch_one(&seeded.state.core_pool)
    .await
    .expect("reading the custom application of the workspace");

    let custom_application_role_id = insert_full_access_role(
        &seeded.state.core_pool,
        seeded.workspace_id,
        application_id,
        "Workspace Custom Application",
    )
    .await;

    sqlx::query("UPDATE core.\"application\" SET \"requestedRoleId\" = $2 WHERE id = $1")
        .bind(application_id)
        .bind(custom_application_role_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("pointing the custom application at its own role");

    let person_object_id = object_id(&seeded.state.core_pool, seeded.workspace_id, "person").await;
    let company_object_id =
        object_id(&seeded.state.core_pool, seeded.workspace_id, "company").await;

    Some(WorkflowWorkspace {
        seeded,
        state,
        application_id,
        person_object_id,
        company_object_id,
    })
}

pub(crate) async fn insert_full_access_role(
    pool: &PgPool,
    workspace_id: Uuid,
    application_id: Uuid,
    label: &str,
) -> Uuid {
    let role_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO core.\"role\" \
         (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\", \
          \"canUpdateAllSettings\", \"canAccessAllTools\", \"canAccessAllAgentChatChannels\", \
          \"canReadAllObjectRecords\", \"canCreateAllObjectRecords\", \"canUpdateAllObjectRecords\", \
          \"canSoftDeleteAllObjectRecords\", \"canDestroyAllObjectRecords\") \
         VALUES ($1, $2, $3, $4, $5, true, true, true, true, true, true, true, true)",
    )
    .bind(role_id)
    .bind(Uuid::new_v4())
    .bind(label)
    .bind(application_id)
    .bind(workspace_id)
    .execute(pool)
    .await
    .unwrap_or_else(|error| panic!("inserting the {label} role: {error}"));

    role_id
}

pub(crate) async fn object_id(pool: &PgPool, workspace_id: Uuid, name_singular: &str) -> Uuid {
    sqlx::query_scalar(
        "SELECT id FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 AND \"nameSingular\" = $2",
    )
    .bind(workspace_id)
    .bind(name_singular)
    .fetch_one(pool)
    .await
    .unwrap_or_else(|error| panic!("reading the {name_singular} object metadata: {error}"))
}

pub(crate) async fn field_id(
    pool: &PgPool,
    workspace_id: Uuid,
    object_id: Uuid,
    name: &str,
) -> Uuid {
    sqlx::query_scalar(
        "SELECT id FROM core.\"fieldMetadata\" \
         WHERE \"workspaceId\" = $1 AND \"objectMetadataId\" = $2 AND name = $3",
    )
    .bind(workspace_id)
    .bind(object_id)
    .bind(name)
    .fetch_one(pool)
    .await
    .unwrap_or_else(|error| panic!("reading the {name} field metadata: {error}"))
}

pub(crate) async fn seed_workflow_version(
    workspace: &WorkflowWorkspace,
    name: &str,
    status: &str,
    trigger_settings: Option<Value>,
    steps: Value,
) -> (Uuid, Uuid) {
    let workflow_id = Uuid::new_v4();
    let version_id = Uuid::new_v4();
    let next_step_ids = steps
        .as_array()
        .map(|steps| {
            steps
                .iter()
                .filter_map(|step| step.get("id").and_then(Value::as_str))
                .take(1)
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let triggers = match trigger_settings {
        Some(settings) => json!([
            { "name": "Manual", "type": "MANUAL", "settings": {} },
            { "name": name, "type": "DATABASE_EVENT", "settings": settings, "nextStepIds": next_step_ids }
        ]),
        None => json!([{ "name": "Manual", "type": "MANUAL", "settings": {} }]),
    };

    sqlx::query(
        "INSERT INTO core.workflow (id, \"universalIdentifier\", name, \"applicationId\", \"workspaceId\") \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(workflow_id)
    .bind(Uuid::new_v4())
    .bind(name)
    .bind(workspace.application_id)
    .bind(workspace.workspace_id())
    .execute(workspace.pool())
    .await
    .expect("inserting the workflow");

    sqlx::query(
        "INSERT INTO core.\"workflowVersion\" \
         (id, \"universalIdentifier\", \"workspaceId\", \"applicationId\", \"coreWorkflowId\", \
          status, triggers, steps) \
         VALUES ($1, $2, $3, $4, $5, $6::core.\"workflowVersion_status_enum\", $7::jsonb, $8::jsonb)",
    )
    .bind(version_id)
    .bind(Uuid::new_v4())
    .bind(workspace.workspace_id())
    .bind(workspace.application_id)
    .bind(workflow_id)
    .bind(status)
    .bind(triggers)
    .bind(steps)
    .execute(workspace.pool())
    .await
    .expect("inserting the workflow version");

    (workflow_id, version_id)
}

pub(crate) fn database_event_settings(event_name: &str) -> Value {
    json!({ "eventName": event_name })
}

pub(crate) fn record_event(event_id: &str, record_id: &str, after: Value) -> Value {
    json!({
        "eventId": event_id,
        "recordId": record_id,
        "userId": Value::Null,
        "workspaceMemberId": Value::Null,
        "properties": { "after": after },
    })
}

pub(crate) fn update_event(event_id: &str, record_id: &str, updated_fields: &[&str]) -> Value {
    let mut event = record_event(
        event_id,
        record_id,
        json!({ "jobTitle": "CEO", "city": "London" }),
    );

    event["properties"]["updatedFields"] = json!(updated_fields);
    event["properties"]["before"] = json!({ "jobTitle": "CTO", "city": "Paris" });

    event
}

#[derive(Debug, PartialEq)]
pub(crate) struct RunRow {
    pub name: Option<String>,
    pub status: String,
    pub state: Value,
    pub enqueued_at: bool,
    pub ended_at: bool,
    pub created_by_source: String,
    pub created_by_context: Value,
    pub core_workflow_version_id: Option<Uuid>,
}

pub(crate) async fn run_rows(workspace: &WorkflowWorkspace) -> Vec<RunRow> {
    let table = format!(
        "{}.\"workflowRun\"",
        workflow_run_table(workspace.schema_name())
    );
    let rows = sqlx::query_as::<_, (Option<String>, String, Value, Option<chrono::DateTime<chrono::Utc>>, Option<chrono::DateTime<chrono::Utc>>, String, Value, Option<Uuid>)>(
        sqlx::AssertSqlSafe(format!(
            "SELECT name, status::text, state, \"enqueuedAt\", \"endedAt\", \"createdBySource\"::text, \
             \"createdByContext\", \"coreWorkflowVersionId\" FROM {table} ORDER BY \"createdAt\" ASC, id ASC"
        )),
    )
    .fetch_all(workspace.pool())
    .await
    .expect("reading the workflow run rows");

    rows.into_iter()
        .map(
            |(
                name,
                status,
                state,
                enqueued_at,
                ended_at,
                created_by_source,
                created_by_context,
                version_id,
            )| RunRow {
                name,
                status,
                state,
                enqueued_at: enqueued_at.is_some(),
                ended_at: ended_at.is_some(),
                created_by_source,
                created_by_context,
                core_workflow_version_id: version_id,
            },
        )
        .collect()
}

pub(crate) async fn queued_job_ids(workspace: &WorkflowWorkspace) -> Vec<String> {
    let mut connection = workspace
        .state
        .redis
        .get_multiplexed_async_connection()
        .await
        .expect("connecting the workflow queue");
    let key = format!("{}:jobs", crate::workflow::queue::WORKFLOW_RUN_QUEUE_PREFIX);
    let ids = redis::cmd("HKEYS")
        .arg(key)
        .query_async::<Vec<String>>(&mut connection)
        .await
        .expect("reading the queued workflow jobs");

    ids
}

pub(crate) async fn clear_queue(workspace: &WorkflowWorkspace) {
    let mut connection = workspace
        .state
        .redis
        .get_multiplexed_async_connection()
        .await
        .expect("connecting the workflow queue");
    let prefix = crate::workflow::queue::WORKFLOW_RUN_QUEUE_PREFIX;

    for suffix in ["jobs", "due", "attempts", "leases"] {
        let _: i64 = redis::cmd("DEL")
            .arg(format!("{prefix}:{suffix}"))
            .query_async(&mut connection)
            .await
            .expect("clearing the workflow queue");
    }
}

pub(crate) async fn insert_role(workspace: &WorkflowWorkspace, label: &str) -> Uuid {
    insert_full_access_role(
        workspace.pool(),
        workspace.workspace_id(),
        workspace.application_id,
        label,
    )
    .await
}

pub(crate) async fn hide_company_field(
    workspace: &WorkflowWorkspace,
    role_id: Uuid,
    field_name: &str,
) {
    hide_object_field(workspace, role_id, workspace.company_object_id, field_name).await;
}

pub(crate) async fn hide_object_field(
    workspace: &WorkflowWorkspace,
    role_id: Uuid,
    object_metadata_id: Uuid,
    field_name: &str,
) {
    insert_field_read_mask(workspace, role_id, object_metadata_id, field_name, None).await;
}

pub(crate) async fn hide_object_field_for_rule(
    workspace: &WorkflowWorkspace,
    role_id: Uuid,
    rule_id: Uuid,
    object_metadata_id: Uuid,
    field_name: &str,
) {
    insert_field_read_mask(
        workspace,
        role_id,
        object_metadata_id,
        field_name,
        Some(rule_id),
    )
    .await;
}

async fn insert_field_read_mask(
    workspace: &WorkflowWorkspace,
    role_id: Uuid,
    object_metadata_id: Uuid,
    field_name: &str,
    rule_id: Option<Uuid>,
) {
    let hidden_field_id = field_id(
        workspace.pool(),
        workspace.workspace_id(),
        object_metadata_id,
        field_name,
    )
    .await;

    sqlx::query(
        "INSERT INTO core.\"fieldPermission\" \
         (id, \"universalIdentifier\", \"roleId\", \"objectMetadataId\", \"fieldMetadataId\", \
          \"canReadFieldValue\", \"workspaceId\", \"applicationId\", \"rowLevelPermissionRuleId\") \
         VALUES ($1, $2, $3, $4, $5, false, $6, $7, $8)",
    )
    .bind(Uuid::new_v4())
    .bind(Uuid::new_v4())
    .bind(role_id)
    .bind(object_metadata_id)
    .bind(hidden_field_id)
    .bind(workspace.workspace_id())
    .bind(workspace.application_id)
    .bind(rule_id)
    .execute(workspace.pool())
    .await
    .unwrap_or_else(|error| panic!("hiding the {field_name} field from the role: {error}"));
}

pub(crate) async fn insert_row_level_read_rule(
    workspace: &WorkflowWorkspace,
    role_id: Uuid,
    object_metadata_id: Uuid,
    predicate_field_name: &str,
    operand: &str,
    predicate_value: &str,
) -> Uuid {
    let rule_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO core.\"rowLevelPermissionRule\" \
         (id, \"universalIdentifier\", \"workspaceId\", \"applicationId\", \"roleId\", \
          \"objectMetadataId\", \"canReadRecords\") \
         VALUES ($1, $2, $3, $4, $5, $6, true)",
    )
    .bind(rule_id)
    .bind(Uuid::new_v4())
    .bind(workspace.workspace_id())
    .bind(workspace.application_id)
    .bind(role_id)
    .bind(object_metadata_id)
    .execute(workspace.pool())
    .await
    .unwrap_or_else(|error| panic!("inserting the row level read rule: {error}"));

    let predicate_field_id = field_id(
        workspace.pool(),
        workspace.workspace_id(),
        object_metadata_id,
        predicate_field_name,
    )
    .await;

    sqlx::query(
        "INSERT INTO core.\"rowLevelPermissionPredicate\" \
         (id, \"universalIdentifier\", \"workspaceId\", \"applicationId\", \"roleId\", \
          \"objectMetadataId\", \"fieldMetadataId\", operand, value, \
          \"rowLevelPermissionRuleId\") \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8::core.\"rowLevelPermissionPredicate_operand_enum\", $9::jsonb, $10)",
    )
    .bind(Uuid::new_v4())
    .bind(Uuid::new_v4())
    .bind(workspace.workspace_id())
    .bind(workspace.application_id)
    .bind(role_id)
    .bind(object_metadata_id)
    .bind(predicate_field_id)
    .bind(operand)
    .bind(json!(predicate_value))
    .bind(rule_id)
    .execute(workspace.pool())
    .await
    .unwrap_or_else(|error| panic!("inserting the row level predicate: {error}"));

    rule_id
}

pub(crate) async fn request_application_role(workspace: &WorkflowWorkspace, role_id: Uuid) {
    sqlx::query("UPDATE core.application SET \"requestedRoleId\" = $2 WHERE id = $1")
        .bind(workspace.application_id)
        .bind(role_id)
        .execute(workspace.pool())
        .await
        .expect("pointing the application at the restricted role");
}

pub(crate) async fn insert_company<'e, E>(executor: E, schema_name: &str, id: Uuid, name: &str)
where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    let table = format!("\"{}\".\"company\"", schema_name);

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO {table} (id, name) VALUES ($1, $2)"
    )))
    .bind(id)
    .bind(name)
    .execute(executor)
    .await
    .expect("inserting the company record");
}

pub(crate) async fn set_company_position(
    workspace: &WorkflowWorkspace,
    company_id: Uuid,
    position: f64,
) {
    let table = format!("\"{}\".\"company\"", workspace.schema_name());

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "UPDATE {table} SET position = $2 WHERE id = $1"
    )))
    .bind(company_id)
    .bind(position)
    .execute(workspace.pool())
    .await
    .expect("setting the company position");
}

pub(crate) async fn insert_person<'e, E>(
    executor: E,
    schema_name: &str,
    id: Uuid,
    job_title: &str,
    company_id: Option<Uuid>,
) where
    E: sqlx::Executor<'e, Database = sqlx::Postgres>,
{
    let table = format!("\"{}\".\"person\"", schema_name);

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO {table} (id, \"jobTitle\", \"companyId\") VALUES ($1, $2, $3)"
    )))
    .bind(id)
    .bind(job_title)
    .bind(company_id)
    .execute(executor)
    .await
    .expect("inserting the person record");
}

pub(crate) async fn deny_company_read(workspace: &WorkflowWorkspace, role_id: Uuid) {
    deny_object_read(workspace, role_id, workspace.company_object_id).await;
}

pub(crate) async fn deny_object_read(
    workspace: &WorkflowWorkspace,
    role_id: Uuid,
    object_metadata_id: Uuid,
) {
    sqlx::query(
        "INSERT INTO core.\"objectPermission\" \
         (id, \"universalIdentifier\", \"roleId\", \"objectMetadataId\", \"workspaceId\", \
          \"applicationId\", \"canReadObjectRecords\") \
         VALUES ($1, $2, $3, $4, $5, $6, false)",
    )
    .bind(Uuid::new_v4())
    .bind(Uuid::new_v4())
    .bind(role_id)
    .bind(object_metadata_id)
    .bind(workspace.workspace_id())
    .bind(workspace.application_id)
    .execute(workspace.pool())
    .await
    .unwrap_or_else(|error| panic!("denying the object read to the role: {error}"));
}

pub(crate) async fn insert_application(workspace: &WorkflowWorkspace, name: &str) -> Uuid {
    let application_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO core.application \
         (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
         VALUES ($1, $2, $3, 'LOCAL', 'INSTALLED', '', $4)",
    )
    .bind(application_id)
    .bind(Uuid::new_v4())
    .bind(name)
    .bind(workspace.workspace_id())
    .execute(workspace.pool())
    .await
    .unwrap_or_else(|error| panic!("inserting the application: {error}"));

    application_id
}

pub(crate) async fn set_application_source_type(
    workspace: &WorkflowWorkspace,
    application_id: Uuid,
    source_type: &str,
) {
    sqlx::query("UPDATE core.application SET \"sourceType\" = $2 WHERE id = $1")
        .bind(application_id)
        .bind(source_type)
        .execute(workspace.pool())
        .await
        .unwrap_or_else(|error| panic!("setting the application source type: {error}"));
}

pub(crate) async fn grant_application_role(
    workspace: &WorkflowWorkspace,
    application_id: Uuid,
    role_id: Uuid,
) {
    sqlx::query(
        "INSERT INTO core.\"roleTarget\" \
         (\"workspaceId\", \"roleId\", \"universalIdentifier\", \"applicationId\", \
          \"targetApplicationId\") \
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(workspace.workspace_id())
    .bind(role_id)
    .bind(Uuid::new_v4())
    .bind(workspace.application_id)
    .bind(application_id)
    .execute(workspace.pool())
    .await
    .unwrap_or_else(|error| panic!("granting the role to the application: {error}"));
}

pub(crate) async fn set_application_roles(
    workspace: &WorkflowWorkspace,
    application_id: Uuid,
    requested_role_id: Option<Uuid>,
    default_role_id: Option<Uuid>,
) {
    sqlx::query("UPDATE core.application SET \"requestedRoleId\" = $2, \"defaultRoleId\" = $3 WHERE id = $1")
        .bind(application_id)
        .bind(requested_role_id)
        .bind(default_role_id)
        .execute(workspace.pool())
        .await
        .unwrap_or_else(|error| panic!("setting the application roles: {error}"));
}

pub(crate) const WORKFLOW_DROP_LOCK_TIMEOUT: &str = "3s";
pub(crate) const WORKFLOW_DROP_ATTEMPTS: u8 = 3;
pub(crate) const WORKFLOW_DROP_ATTEMPT_DEADLINE_SECONDS: u64 = 8;

async fn blocking_sessions(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT pid || ' ' || coalesce(state, 'unknown') || ' ' || \
                coalesce((now() - xact_start)::interval(0)::text, 'no-transaction') || ' ' || \
                coalesce(left(query, 160), '') \
         FROM pg_stat_activity \
         WHERE datname = current_database() AND pid <> pg_backend_pid() \
         AND (state = 'idle in transaction' OR wait_event_type = 'Lock') \
         ORDER BY xact_start NULLS LAST LIMIT 5",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default()
}

pub(crate) async fn drop_workflow_workspace(workspace: &WorkflowWorkspace) -> bool {
    let schema = workspace.schema_name().to_string();
    let statement = format!("DROP SCHEMA IF EXISTS \"{schema}\" CASCADE");
    let deadline = std::time::Duration::from_secs(WORKFLOW_DROP_ATTEMPT_DEADLINE_SECONDS);

    for attempt in 1..=WORKFLOW_DROP_ATTEMPTS {
        if attempt > 1 {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }

        let dropped = tokio::time::timeout(deadline, async {
            let mut transaction = match workspace.pool().begin().await {
                Ok(transaction) => transaction,
                Err(_) => return None,
            };

            sqlx::query(sqlx::AssertSqlSafe(format!(
                "SET LOCAL lock_timeout = '{WORKFLOW_DROP_LOCK_TIMEOUT}'"
            )))
            .execute(&mut *transaction)
            .await
            .ok()?;

            sqlx::query(sqlx::AssertSqlSafe(statement.as_str()))
                .execute(&mut *transaction)
                .await
                .ok()?;

            let exists = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM pg_namespace WHERE nspname = $1)",
            )
            .bind(schema.as_str())
            .fetch_one(&mut *transaction)
            .await
            .ok()?;

            if exists {
                return None;
            }

            transaction.commit().await.ok()?;

            Some(true)
        })
        .await
        .unwrap_or(None);

        if dropped.unwrap_or_default() {
            return true;
        }
    }

    let blockers = blocking_sessions(workspace.pool()).await;

    tracing::warn!(
        schema = schema.as_str(),
        attempts = WORKFLOW_DROP_ATTEMPTS,
        blockers = ?blockers,
        WORKFLOW_DISPATCH_EVENT,
        "the workflow workspace schema could not be dropped inside the bounded lock wait"
    );

    false
}
