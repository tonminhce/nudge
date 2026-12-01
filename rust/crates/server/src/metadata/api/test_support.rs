use serde_json::Value;
use uuid::Uuid;

use super::service::OperationContext;
use crate::auth::jwt_service::TokenType;
use crate::auth::middleware::AuthContext;
use crate::metadata::api::graphql::parse_request;
use crate::metadata::api::graphql::select_operation;
use crate::metadata::api::graphql::GraphqlRequestBody;
use crate::metadata::api::graphql::OperationKind;
use crate::metadata::api::handlers::dispatch;
use crate::state::AppState;

pub(crate) const FIXTURE_PASSWORD: &str = "fixture-password";

pub(crate) struct Fixture {
    pub state: AppState,
    pub workspace_id: Uuid,
    pub auth: AuthContext,
    pub application_id: Uuid,
    pub object_id: Uuid,
    pub field_id: Uuid,
    pub email: String,
    pub origin: String,
}

pub(crate) async fn fixture() -> Option<Fixture> {
    let url = std::env::var("NUDGE_TEST_DATABASE_URL").ok()?;
    let seeded = crate::query::runner::test_support::seeded_workspace(&url)
        .await
        .expect("seeded workspace");
    let pool = &seeded.state.core_pool;
    let application_id: Uuid = sqlx::query_scalar(
        "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
    )
    .bind(seeded.workspace_id)
    .fetch_one(pool)
    .await
    .expect("workspace application id");
    let role_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM core.role WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2",
    )
    .bind(seeded.workspace_id)
    .bind(
        Uuid::parse_str(crate::standard_application::STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER)
            .expect("admin role universal id"),
    )
    .fetch_one(pool)
    .await
    .expect("admin role");
    sqlx::query(
        "UPDATE core.role SET \"canUpdateAllSettings\" = true, \"canAccessAllTools\" = true \
             WHERE id = $1",
    )
    .bind(role_id)
    .execute(pool)
    .await
    .expect("promote admin role");
    let user_id = Uuid::new_v4();
    let email = format!("bs-{}@example.test", user_id.simple());
    let password_hash =
        crate::auth::crypto::hash_password(FIXTURE_PASSWORD).expect("hashed fixture password");
    sqlx::query(
            "INSERT INTO core.user (id, email, \"passwordHash\", \"isEmailVerified\")              VALUES ($1, $2, $3, true)",
        )
        .bind(user_id)
        .bind(&email)
        .bind(&password_hash)
            .execute(pool)
            .await
            .expect("insert user");
    let user_workspace_id: Uuid = sqlx::query_scalar(
        "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
    )
    .bind(user_id)
    .bind(seeded.workspace_id)
    .fetch_one(pool)
    .await
    .expect("insert user workspace");
    sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(seeded.workspace_id)
        .bind(role_id)
        .bind(user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(pool)
        .await
        .expect("insert role target");
    for key in ["LAYOUTS", "ROLES", "DATA_MODEL", "WORKSPACE_MEMBERS"] {
        let flag_id = Uuid::new_v4();
        sqlx::query(
                "INSERT INTO core.\"permissionFlag\" \
                 (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", key, label, \"permissionType\") \
                 VALUES ($1, $1, $2, $3, $4, $4, 'SETTINGS')",
            )
            .bind(flag_id)
            .bind(application_id)
            .bind(seeded.workspace_id)
            .bind(key)
            .execute(pool)
            .await
            .expect("insert permission flag");
    }
    let object_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 AND \"nameSingular\" = 'company'",
        )
        .bind(seeded.workspace_id)
        .fetch_one(pool)
        .await
        .expect("company object");
    let field_id: Uuid = sqlx::query_scalar(
            "SELECT f.id FROM core.\"fieldMetadata\" f WHERE f.\"workspaceId\" = $1 AND f.\"objectMetadataId\" = $2 AND f.name = 'name'",
        )
        .bind(seeded.workspace_id)
        .bind(object_id)
        .fetch_one(pool)
        .await
        .expect("company name field");
    seeded
        .state
        .permission_cache
        .invalidate_workspace(seeded.workspace_id);
    let auth = AuthContext {
        token_type: TokenType::Access,
        user_id: Some(user_id),
        workspace_id: Some(seeded.workspace_id),
        user_workspace_id: Some(user_workspace_id),
        workspace_member_id: Some(user_workspace_id),
        api_key_id: None,
        api_key_name: None,
        agent_id: None,
        auth_provider: None,
        application: None,
        is_impersonating: false,
    };
    let subdomain = format!("ws-{}", &seeded.workspace_id.simple().to_string()[..8]);
    sqlx::query("UPDATE core.workspace SET subdomain = $2 WHERE id = $1")
        .bind(seeded.workspace_id)
        .bind(&subdomain)
        .execute(&seeded.state.core_pool)
        .await
        .expect("workspace subdomain");
    Some(Fixture {
        state: seeded.state,
        workspace_id: seeded.workspace_id,
        auth,
        application_id,
        object_id,
        field_id,
        email,
        origin: format!("http://{subdomain}.localhost:3000"),
    })
}

pub(crate) async fn run(fx: &Fixture, query: &str, variables: Value) -> (Value, Vec<String>) {
    let request = parse_request(GraphqlRequestBody {
        query: Some(query.to_string()),
        operation_name: None,
        variables: Some(variables),
        extensions: None,
    })
    .expect("parse request");
    let selected = select_operation(&request).expect("select operation");
    let ctx = OperationContext {
        state: &fx.state,
        workspace_id: fx.workspace_id,
        auth: Some(&fx.auth),
        selection: &selected.field,
        variables: &request.variables,
        is_query: selected.kind == OperationKind::Query,
    };
    let payload =
        if crate::metadata::api::handlers::is_public_metadata_root_field(&selected.field.name) {
            crate::metadata::api::handlers::dispatch_public(
                &fx.state,
                &selected.field,
                &request.variables,
            )
            .await
        } else {
            dispatch(&ctx).await
        };
    let codes = payload
        .errors
        .iter()
        .map(|error| error.code.to_string())
        .collect();
    (payload.data.unwrap_or(Value::Null), codes)
}
