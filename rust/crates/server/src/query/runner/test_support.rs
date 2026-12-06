use serde_json::Value;
use uuid::Uuid;

use crate::state::AppState;
use nudge_core::NodeEnv;

pub(crate) static DB_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(crate) struct SeededWorkspace {
    pub state: AppState,
    pub workspace_id: Uuid,
    pub schema_name: String,
}

pub(crate) fn test_config(pg_database_url: String) -> nudge_core::Config {
    nudge_core::Config {
        node_env: NodeEnv::Test,
        node_port: 3996,
        server_url: "http://localhost:3996".to_string(),
        pg_database_url,
        pg_pool_max_connections: 4,
        redis_url: std::env::var("TEST_REDIS_URL")
            .unwrap_or_else(|_| "redis://127.0.0.1:6397".to_string()),
        redis_cache_prefix: String::new(),
        app_secret: "integration-test-secret".to_string(),
        encryption_key: None,
        fallback_encryption_key: std::env::var("APP_SECRET").ok(),
        access_token_expires_in_secs: 1800,
        refresh_token_expires_in_secs: 3600,
        login_token_expires_in_secs: 900,
        workspace_agnostic_token_expires_in_secs: 1800,
        refresh_token_reuse_grace_period_secs: 60,
        frontend_url: "http://localhost:3996".to_string(),
        auth_cookie_same_site: "lax".to_string(),
        auth_cookie_allowed_origins: String::new(),
        session_absolute_lifetime_secs: 3600,
        session_idle_timeout_secs: 3600,
        is_cloudflare_geolocation_enabled: false,
        workspace_schema_ddl_locked: false,
        search_ilike_fallback_timeout_ms: 2000,
        allow_requests_to_twenty_icons: true,
        file_token_expires_in_secs: 86400,
        storage_local_path: ".local-storage".into(),
        api_rate_limiting_short_ttl_in_ms: 1000,
        api_rate_limiting_short_limit: 100,
        api_rate_limiting_long_ttl_in_ms: 60000,
        api_rate_limiting_long_limit: 100,
        application_api_rate_limiting_ttl_in_ms: 60_000,
        application_api_rate_limiting_limit: 500,
    }
}

pub(crate) async fn insert_rows(
    state: &AppState,
    shape: &crate::query::repository::table_shape::TableShape,
    sql: &str,
    parameters: &serde_json::Map<String, Value>,
    column_names: &[String],
) -> Vec<Uuid> {
    let compiled =
        crate::query::compile::compile_named_parameters(sql, parameters).expect("compiled insert");
    let mut query = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(compiled.text.to_owned()));

    for (index, value) in compiled.values.iter().enumerate() {
        let column_name = &column_names[index % column_names.len()];
        let column_type = shape
            .column(column_name)
            .map(|column| column.field_metadata_type)
            .unwrap_or(crate::metadata::flat::FieldMetadataType::Text);

        if matches!(
            column_type,
            crate::metadata::flat::FieldMetadataType::Uuid
                | crate::metadata::flat::FieldMetadataType::Relation
                | crate::metadata::flat::FieldMetadataType::MorphRelation
        ) {
            let value = value
                .as_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .expect("uuid insert value");
            query = query.bind(value);
        } else {
            query = query.bind(value.as_str().expect("text insert value").to_string());
        }
    }

    query
        .fetch_all(&state.core_pool)
        .await
        .expect("insert executes")
}

pub(crate) async fn seeded_workspace(url: &str) -> Option<SeededWorkspace> {
    let state = AppState::connect(&test_config(url.to_string()))
        .await
        .expect("aggregate db test state");

    crate::workspace_migrations::ddl::test_support::migrate_core(url)
        .await
        .expect("aggregate core migrations");

    let workspace_id = Uuid::new_v4();
    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let application_id = Uuid::new_v4();
    let role_id = Uuid::new_v4();
    let mut fixture = state.core_pool.begin().await.expect("aggregate fixture");

    sqlx::query(
        "INSERT INTO core.\"workspace\" \
         (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
          \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
         VALUES ($1, 'Aggregate Parity', $2, 'PENDING_CREATION', $3, $4, true, $5)",
    )
    .bind(workspace_id)
    .bind(Uuid::new_v4())
    .bind(format!(
        "aggregate-{}",
        &workspace_id.simple().to_string()[..8]
    ))
    .bind(application_id)
    .bind(&schema_name)
    .execute(&mut *fixture)
    .await
    .expect("insert aggregate workspace");

    sqlx::query(
        "INSERT INTO core.\"application\" \
         (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
         VALUES ($1, $2, 'Aggregate Application', 'LOCAL', 'INSTALLED', '', $3)",
    )
    .bind(application_id)
    .bind(Uuid::new_v4())
    .bind(workspace_id)
    .execute(&mut *fixture)
    .await
    .expect("insert aggregate application");

    sqlx::query(
        "INSERT INTO core.\"role\" \
         (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
         VALUES ($1, $2, 'Member', $3, $4)",
    )
    .bind(role_id)
    .bind(Uuid::new_v4())
    .bind(application_id)
    .bind(workspace_id)
    .execute(&mut *fixture)
    .await
    .expect("insert aggregate role");

    sqlx::query(
        "INSERT INTO core.\"role\" \
         (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
         VALUES ($1, $2, 'Admin', $3, $4)",
    )
    .bind(Uuid::new_v4())
    .bind(
        Uuid::parse_str(crate::standard_application::STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER)
            .expect("standard admin role identifier"),
    )
    .bind(application_id)
    .bind(workspace_id)
    .execute(&mut *fixture)
    .await
    .expect("insert aggregate admin role");

    sqlx::query(
        "UPDATE core.\"workspace\" SET \"activationStatus\" = 'CREATED', \
            \"defaultRoleId\" = $2 WHERE id = $1",
    )
    .bind(workspace_id)
    .bind(role_id)
    .execute(&mut *fixture)
    .await
    .expect("activate aggregate workspace");

    fixture.commit().await.expect("commit aggregate fixture");

    sqlx::query(sqlx::AssertSqlSafe(format!(
        "CREATE SCHEMA \"{schema_name}\""
    )))
    .execute(&state.core_pool)
    .await
    .expect("create aggregate schema");

    let outcome = crate::standard_objects::seed_standard_objects(&state, workspace_id)
        .await
        .expect("seed aggregate standard objects");
    assert!(outcome.seeded);

    Some(SeededWorkspace {
        state,
        workspace_id,
        schema_name,
    })
}

pub(crate) fn record(json: &str) -> serde_json::Map<String, Value> {
    serde_json::from_str::<Value>(json)
        .expect("record json")
        .as_object()
        .expect("record object")
        .clone()
}

pub(crate) async fn runner_schema(seeded: &SeededWorkspace) -> crate::query::runner::RunnerSchema {
    let maps = crate::metadata::flat::load_workspace_flat_maps(
        &seeded.state.core_pool,
        seeded.workspace_id,
    )
    .await
    .expect("load aggregate flat maps");
    let objects = maps
        .object_metadata_maps
        .by_universal_identifier
        .values()
        .cloned()
        .collect::<Vec<_>>();

    crate::query::runner::RunnerSchema::build_with_validation_rules(
        &seeded.workspace_id,
        &objects,
        &maps.field_metadata_maps,
        &maps.index_metadata_maps,
        crate::query::runner::RunnerValidationMetadata {
            validation_rules: &maps.validation_rules,
            field_options: &maps.field_metadata_option_maps,
            workspace_custom_application_universal_identifier: maps
                .workspace_custom_application_universal_identifier
                .as_deref(),
        },
    )
    .expect("build aggregate schema")
}

pub(crate) const QUERY_DROP_LOCK_TIMEOUT: &str = "3s";
pub(crate) const QUERY_DROP_ATTEMPTS: u8 = 3;
pub(crate) const QUERY_DROP_ATTEMPT_DEADLINE_SECONDS: u64 = 8;

async fn blocking_sessions(pool: &sqlx::PgPool) -> Vec<String> {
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

pub(crate) async fn drop_workspace(seeded: &SeededWorkspace) {
    let schema = seeded.schema_name.clone();
    let deadline = std::time::Duration::from_secs(QUERY_DROP_ATTEMPT_DEADLINE_SECONDS);

    for attempt in 1..=QUERY_DROP_ATTEMPTS {
        if attempt > 1 {
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }

        let dropped = tokio::time::timeout(deadline, async {
            let mut transaction = match seeded.state.core_pool.begin().await {
                Ok(transaction) => transaction,
                Err(_) => return None,
            };

            sqlx::query(sqlx::AssertSqlSafe(format!(
                "SET LOCAL lock_timeout = '{QUERY_DROP_LOCK_TIMEOUT}'"
            )))
            .execute(&mut *transaction)
            .await
            .ok()?;

            sqlx::query(sqlx::AssertSqlSafe(format!(
                "DROP SCHEMA IF EXISTS \"{schema}\" CASCADE"
            )))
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
            return;
        }
    }

    let blockers = blocking_sessions(&seeded.state.core_pool).await;

    tracing::warn!(
        schema = schema.as_str(),
        attempts = QUERY_DROP_ATTEMPTS,
        blockers = ?blockers,
        "the aggregate workspace schema could not be dropped inside the bounded lock wait"
    );
}
