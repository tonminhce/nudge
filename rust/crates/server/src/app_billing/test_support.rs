use std::sync::Arc;

use redis::Client;
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

use crate::auth::jwt_service::JwtService;
use crate::auth::signing_keys::SigningKeyManager;
use crate::events::EventStreamRegistry;
use crate::metadata::cache::WorkspaceFlatMapsCache;
use crate::permissions::PermissionCache;
use crate::query::runner::test_support::seeded_workspace;
use crate::query::runner::test_support::test_config;
use crate::query::runner::test_support::SeededWorkspace;
use crate::state::AppState;

const PLACEHOLDER_DATABASE: &str =
    "postgres://postgres:postgres@127.0.0.1:5432/nudge_app_billing_test";

pub(crate) struct SeededBilling {
    pub seeded: SeededWorkspace,
    pub application_id: Uuid,
}

impl SeededBilling {
    pub(crate) fn state(&self) -> &AppState {
        &self.seeded.state
    }
}

pub(crate) fn test_database_url() -> Option<String> {
    std::env::var("NUDGE_TEST_DATABASE_URL").ok()
}

pub(crate) fn test_redis_url() -> Option<String> {
    std::env::var("TEST_REDIS_URL")
        .ok()
        .or_else(|| std::env::var("TEST_METADATA_REDIS_URL").ok())
}

pub(crate) fn redis_only_state(redis_url: &str) -> AppState {
    let mut config = test_config(PLACEHOLDER_DATABASE.to_string());
    config.redis_url = redis_url.to_string();

    let pool = PgPoolOptions::new()
        .connect_lazy(PLACEHOLDER_DATABASE)
        .expect("the lazy postgres pool");
    let signing_keys = Arc::new(SigningKeyManager::new(
        pool.clone(),
        vec!["app-billing-test-secret".to_string()],
    ));
    let jwt = Arc::new(JwtService::new(
        "app-billing-test-secret".to_string(),
        signing_keys.clone(),
    ));

    AppState {
        config: Arc::new(config),
        core_pool: pool,
        redis: Client::open(redis_url).expect("opening the test Redis client"),
        signing_keys,
        jwt,
        metadata_cache: Arc::new(WorkspaceFlatMapsCache::new()),
        permission_cache: Arc::new(PermissionCache::new()),
        event_streams: EventStreamRegistry::default(),
    }
}

pub(crate) async fn seeded_billing(database_url: &str, redis_url: &str) -> Option<SeededBilling> {
    let mut seeded = seeded_workspace(database_url).await?;
    seeded.state.redis = Client::open(redis_url).expect("opening the test Redis client");
    let application_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM core.\"application\" WHERE \"workspaceId\" = $1 ORDER BY \"createdAt\" ASC",
    )
    .bind(seeded.workspace_id)
    .fetch_one(&seeded.state.core_pool)
    .await
    .expect("the seeded application");

    Some(SeededBilling {
        seeded,
        application_id,
    })
}

pub(crate) fn seeded_principal(seeded: &SeededBilling) -> super::Principal {
    super::Principal {
        workspace_id: seeded.seeded.workspace_id,
        application_id: seeded.application_id,
        user_workspace_id: None,
    }
}

pub(crate) async fn insert_app_limit(
    seeded: &SeededBilling,
    operation_type: &str,
    spender_type: &str,
    spender_id: &str,
    unit: &str,
    period_unit: &str,
    limit_value: i64,
) {
    sqlx::query(
        "INSERT INTO core.\"usageLimit\" \
         (\"workspaceId\", \"resourceType\", \"operationType\", \"spenderType\", \"spenderId\", \
          \"limitKind\", \"periodCount\", \"limitValue\", \"periodUnit\", unit) \
         VALUES ($1, 'APP', $2, $3, $4, 'quota', 1, $5, $6, $7)",
    )
    .bind(seeded.seeded.workspace_id)
    .bind(operation_type)
    .bind(spender_type)
    .bind(spender_id)
    .bind(limit_value)
    .bind(period_unit)
    .bind(unit)
    .execute(&seeded.state().core_pool)
    .await
    .expect("insert an app quota limit");
}

pub(crate) async fn set_activation_status(seeded: &SeededBilling, status: &str) {
    sqlx::query("UPDATE core.\"workspace\" SET \"activationStatus\" = $2::core.\"workspace_activationStatus_enum\" WHERE id = $1")
        .bind(seeded.seeded.workspace_id)
        .bind(status)
        .execute(&seeded.state().core_pool)
        .await
        .expect("suspend the seeded workspace");
}

pub(crate) async fn insert_user_workspace(seeded: &SeededBilling, label: &str) -> Uuid {
    let user_id = Uuid::new_v4();
    let user_workspace_id = Uuid::new_v4();

    sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
        .bind(user_id)
        .bind(format!("{label}-{}@nudge.test", user_id.simple()))
        .execute(&seeded.state().core_pool)
        .await
        .expect("insert a user");

    sqlx::query(
        "INSERT INTO core.\"userWorkspace\" (id, \"userId\", \"workspaceId\") VALUES ($1, $2, $3)",
    )
    .bind(user_workspace_id)
    .bind(user_id)
    .bind(seeded.seeded.workspace_id)
    .execute(&seeded.state().core_pool)
    .await
    .expect("insert a user workspace");

    user_workspace_id
}

pub(crate) async fn set_billing_operations(
    seeded: &SeededBilling,
    application_id: Uuid,
    operations: &str,
) {
    sqlx::query("UPDATE core.\"application\" SET billing = $2::jsonb WHERE id = $1")
        .bind(application_id)
        .bind(operations)
        .execute(&seeded.state().core_pool)
        .await
        .expect("write the declared billable operations");
}
