use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use super::error::{AuthError, AuthResult};
use super::jwt_service::TokenType;
use crate::state::AppState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplicationIdentity {
    pub application_id: Uuid,
    pub application_authorization_id: Option<Uuid>,
    pub universal_identifier: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub token_type: TokenType,
    pub user_id: Option<Uuid>,
    pub workspace_id: Option<Uuid>,
    pub user_workspace_id: Option<Uuid>,
    pub workspace_member_id: Option<Uuid>,
    pub api_key_id: Option<Uuid>,
    pub api_key_name: Option<String>,
    pub agent_id: Option<Uuid>,
    pub auth_provider: Option<String>,
    pub application: Option<ApplicationIdentity>,
    pub is_impersonating: bool,
}

fn uuid_claim(payload: &Value, key: &str) -> AuthResult<Option<Uuid>> {
    let Some(raw) = payload.get(key) else {
        return Ok(None);
    };
    if raw.is_null() {
        return Ok(None);
    }
    let Some(text) = raw.as_str() else {
        return Err(AuthError::invalid_jwt_token_type("Invalid token"));
    };
    Uuid::parse_str(text)
        .map(Some)
        .map_err(|_| AuthError::invalid_jwt_token_type("Invalid token"))
}

fn first_uuid_claim(payload: &Value, keys: &[&str]) -> AuthResult<Option<Uuid>> {
    for key in keys {
        if let Some(id) = uuid_claim(payload, key)? {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

fn string_claim(payload: &Value, key: &str) -> Option<String> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .map(|raw| raw.to_string())
}

fn parsed_token_type(payload: &Value) -> AuthResult<TokenType> {
    let Some(raw) = string_claim(payload, "type") else {
        return Err(AuthError::unauthenticated("Token invalid."));
    };

    TokenType::parse(&raw).ok_or_else(|| AuthError::invalid_jwt_token_type("Invalid token"))
}

fn parse_payload(payload: &Value) -> AuthResult<AuthContext> {
    let token_type = parsed_token_type(payload)?;

    match token_type {
        TokenType::ApiKey => {
            let workspace_id = first_uuid_claim(payload, &["workspaceId", "sub"])?
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Invalid token type"))?;

            Ok(AuthContext {
                token_type,
                user_id: None,
                workspace_id: Some(workspace_id),
                user_workspace_id: None,
                workspace_member_id: None,
                api_key_id: uuid_claim(payload, "jti")?,
                api_key_name: None,
                agent_id: uuid_claim(payload, "agentId")?,
                auth_provider: None,
                application: None,
                is_impersonating: false,
            })
        }
        TokenType::WorkspaceAgnostic => Ok(AuthContext {
            token_type,
            user_id: first_uuid_claim(payload, &["userId", "sub"])?,
            workspace_id: None,
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: uuid_claim(payload, "agentId")?,
            auth_provider: string_claim(payload, "authProvider"),
            application: None,
            is_impersonating: false,
        }),
        TokenType::Access | TokenType::Playground => {
            let user_id = first_uuid_claim(payload, &["userId", "sub"])?
                .ok_or_else(|| AuthError::user_not_found("User not found"))?;

            let workspace_id = uuid_claim(payload, "workspaceId")?
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Invalid token type"))?;

            Ok(AuthContext {
                token_type,
                user_id: Some(user_id),
                workspace_id: Some(workspace_id),
                user_workspace_id: uuid_claim(payload, "userWorkspaceId")?,
                workspace_member_id: uuid_claim(payload, "workspaceMemberId")?,
                api_key_id: None,
                api_key_name: None,
                agent_id: uuid_claim(payload, "agentId")?,
                auth_provider: string_claim(payload, "authProvider"),
                application: None,
                is_impersonating: payload
                    .get("isImpersonating")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            })
        }
        TokenType::Application => {
            let application_id = first_uuid_claim(payload, &["sub", "applicationId"])?
                .ok_or_else(|| AuthError::application_not_found())?;

            let workspace_id = uuid_claim(payload, "workspaceId")?
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Invalid token type"))?;

            let application_authorization_id = match payload.get("applicationAuthorizationId") {
                None => None,
                Some(raw) => Some(
                    raw.as_str()
                        .and_then(|claim| Uuid::parse_str(claim).ok())
                        .ok_or_else(|| {
                            AuthError::unauthenticated("Application authorization was revoked")
                        })?,
                ),
            };

            Ok(AuthContext {
                token_type,
                user_id: uuid_claim(payload, "userId")?,
                workspace_id: Some(workspace_id),
                user_workspace_id: uuid_claim(payload, "userWorkspaceId")?,
                workspace_member_id: None,
                api_key_id: None,
                api_key_name: None,
                agent_id: uuid_claim(payload, "agentId")?,
                auth_provider: None,
                application: Some(ApplicationIdentity {
                    application_id,
                    application_authorization_id,
                    universal_identifier: None,
                    name: None,
                }),
                is_impersonating: false,
            })
        }
        _ => Err(AuthError::invalid_jwt_token_type("Invalid token")),
    }
}

pub(crate) async fn resolve_application_identity(
    state: &AppState,
    context: &mut AuthContext,
    issued_at: Option<i64>,
) -> AuthResult<()> {
    let Some(application) = context.application.as_ref() else {
        return Ok(());
    };

    let workspace_id = context
        .workspace_id
        .ok_or_else(|| AuthError::unauthenticated("Workspace not found"))?;

    let Some((universal_identifier, application_name)) =
        fetch_application_identity(&state.core_pool, application.application_id, workspace_id)
            .await?
    else {
        return Err(AuthError::application_not_found());
    };

    if let Some(authorization_id) = application.application_authorization_id {
        assert_application_authorization_active(
            &state.core_pool,
            authorization_id,
            application.application_id,
            workspace_id,
            issued_at,
        )
        .await?;
    }

    if let Some(application) = context.application.as_mut() {
        application.universal_identifier = universal_identifier;
        application.name = application_name;
    }

    let has_full_user_pair = drop_partial_application_user_claims(context);

    if has_full_user_pair {
        resolve_application_user_context(&state.core_pool, context).await?;
    }

    Ok(())
}

fn drop_partial_application_user_claims(context: &mut AuthContext) -> bool {
    let has_user = context.user_id.is_some();
    let has_user_workspace = context.user_workspace_id.is_some();

    if has_user != has_user_workspace {
        context.user_id = None;
        context.user_workspace_id = None;
    }

    has_user && has_user_workspace
}

async fn fetch_application_identity(
    pool: &sqlx::PgPool,
    application_id: Uuid,
    workspace_id: Uuid,
) -> AuthResult<Option<(Option<String>, Option<String>)>> {
    let row: Option<(Uuid, Option<String>)> = sqlx::query_as(
        "SELECT \"universalIdentifier\", name FROM core.application \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(application_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|(universal_identifier, name)| (Some(universal_identifier.to_string()), name)))
}

type AuthorizationTimestamps = (Option<DateTime<Utc>>, Option<DateTime<Utc>>);

async fn assert_application_authorization_active(
    pool: &sqlx::PgPool,
    authorization_id: Uuid,
    application_id: Uuid,
    workspace_id: Uuid,
    issued_at: Option<i64>,
) -> AuthResult<()> {
    let row: Option<AuthorizationTimestamps> = sqlx::query_as(
        "SELECT \"lastAuthorizedAt\", \"revokedAt\" FROM core.\"applicationAuthorization\" \
         WHERE id = $1 AND \"applicationId\" = $2 AND \"workspaceId\" = $3",
    )
    .bind(authorization_id)
    .bind(application_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await?;

    let authorized = row
        .map(|(last_authorized_at, revoked_at)| {
            is_application_token_covered_by_authorization(last_authorized_at, revoked_at, issued_at)
        })
        .unwrap_or(false);

    if !authorized {
        return Err(AuthError::unauthenticated(
            "Application authorization was revoked",
        ));
    }

    Ok(())
}

fn is_application_token_covered_by_authorization(
    last_authorized_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
    issued_at: Option<i64>,
) -> bool {
    if revoked_at.is_some() {
        return false;
    }

    let Some(last_authorized_at) = last_authorized_at else {
        return true;
    };

    issued_at.is_some_and(|issued_at| issued_at >= last_authorized_at.timestamp())
}

async fn resolve_application_user_context(
    pool: &sqlx::PgPool,
    context: &mut AuthContext,
) -> AuthResult<()> {
    let user_id = context
        .user_id
        .ok_or_else(|| AuthError::user_not_found("User or user workspace not found"))?;
    let user_workspace_id = context
        .user_workspace_id
        .ok_or_else(|| AuthError::user_not_found("User or user workspace not found"))?;
    let workspace_id = context
        .workspace_id
        .ok_or_else(|| AuthError::workspace_not_found("Workspace not found"))?;

    let user_exists = fetch_user_exists(pool, user_id).await?;
    let user_workspace_workspace_id =
        fetch_user_workspace_workspace_id(pool, user_workspace_id).await?;

    if !user_exists || !user_workspace_workspace_id.is_some_and(|found| found == workspace_id) {
        return Err(AuthError::user_not_found(
            "User or user workspace not found",
        ));
    }

    let activation_status: Option<(String,)> = sqlx::query_as(
        "SELECT \"activationStatus\"::text FROM core.\"workspace\" \
         WHERE id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(pool)
    .await?;

    let Some((activation_status,)) = activation_status else {
        return Err(AuthError::workspace_not_found("Workspace not found"));
    };

    if activation_status == "PENDING_CREATION" || activation_status == "ONGOING_CREATION" {
        return Ok(());
    }

    let member_id = fetch_workspace_member_id(pool, workspace_id, user_id).await?;

    let Some(member_id) = member_id else {
        return Err(AuthError::forbidden(
            "User is not a member of the workspace",
        ));
    };

    context.workspace_member_id = Some(member_id);

    Ok(())
}

async fn fetch_user_exists(pool: &sqlx::PgPool, user_id: Uuid) -> AuthResult<bool> {
    let row: Option<(Uuid,)> =
        sqlx::query_as("SELECT id FROM core.\"user\" WHERE id = $1 AND \"deletedAt\" IS NULL")
            .bind(user_id)
            .fetch_optional(pool)
            .await?;

    Ok(row.is_some())
}

async fn fetch_user_workspace_workspace_id(
    pool: &sqlx::PgPool,
    user_workspace_id: Uuid,
) -> AuthResult<Option<Uuid>> {
    let row: Option<(Uuid,)> = sqlx::query_as(
        "SELECT \"workspaceId\" FROM core.\"userWorkspace\" \
         WHERE id = $1 AND \"deletedAt\" IS NULL",
    )
    .bind(user_workspace_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|(workspace_id,)| workspace_id))
}

async fn fetch_workspace_member_id(
    pool: &sqlx::PgPool,
    workspace_id: Uuid,
    user_id: Uuid,
) -> AuthResult<Option<Uuid>> {
    let table = format!(
        "{}.\"workspaceMember\"",
        nudge_core::ids::workspace_schema_name(&workspace_id)
    );

    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM {table} WHERE \"userId\" = $1 AND \"deletedAt\" IS NULL"
    )))
    .bind(user_id)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|(member_id,)| member_id))
}

pub(crate) fn parse_bearer_scheme(header: &str) -> Option<&str> {
    let (scheme, token) = header.split_once(' ')?;

    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }

    let token = token.trim();

    (!token.is_empty()).then_some(token)
}

impl FromRequestParts<AppState> for AuthContext {
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> AuthResult<Self> {
        if let Some(context) = parts.extensions.get::<AuthContext>() {
            return Ok(context.clone());
        }

        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok());

        let bearer_token = header.and_then(parse_bearer_scheme);

        if let Some(token) = bearer_token {
            if token.starts_with(super::session::USER_SESSION_TOKEN_PREFIX) {
                return Err(AuthError::unauthenticated(
                    "Session tokens are only accepted from the session cookie",
                ));
            }

            let payload = state.jwt.verify(token).await?;

            let mut context = parse_payload(&payload)?;

            if context.token_type == TokenType::ApiKey {
                let api_key_name = super::api_keys::validate_api_key_for_auth(
                    state,
                    context.workspace_id,
                    context.api_key_id,
                )
                .await?;

                context.api_key_name = api_key_name;
            }

            if context.token_type == TokenType::Application {
                let issued_at = payload.get("iat").and_then(Value::as_i64);

                resolve_application_identity(state, &mut context, issued_at).await?;
            }

            return Ok(context);
        }

        if let Some(session_token) =
            super::session::extract_session_token(&parts.headers, &state.config)
        {
            let resolved = super::session::resolve_session(state, &session_token).await?;

            return parse_payload(&resolved.payload);
        }

        Err(AuthError::missing_authentication_token())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_application_payload_resolves_the_principal_claims() {
        let application_id = Uuid::new_v4();
        let workspace_id = Uuid::new_v4();
        let authorization_id = Uuid::new_v4();

        let context = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "sub": application_id,
            "workspaceId": workspace_id,
            "applicationAuthorizationId": authorization_id,
        }))
        .expect("parsing the application payload");

        assert_eq!(context.token_type, TokenType::Application);
        assert_eq!(context.user_id, None);
        assert_eq!(context.workspace_id, Some(workspace_id));
        assert_eq!(context.api_key_id, None);

        let application = context.application.expect("the application identity");
        assert_eq!(application.application_id, application_id);
        assert_eq!(
            application.application_authorization_id,
            Some(authorization_id)
        );
        assert_eq!(application.universal_identifier, None);
    }

    #[test]
    fn the_application_payload_falls_back_to_the_application_id_claim() {
        let application_id = Uuid::new_v4();
        let workspace_id = Uuid::new_v4();

        let context = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "applicationId": application_id,
            "workspaceId": workspace_id,
        }))
        .expect("parsing the application payload");

        assert_eq!(
            context
                .application
                .expect("the application identity")
                .application_id,
            application_id
        );
    }

    #[test]
    fn the_application_payload_requires_the_principal_claims() {
        let application_id = Uuid::new_v4();

        let error = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "workspaceId": Uuid::new_v4(),
        }))
        .expect_err("a payload without a principal");

        assert_eq!(error.code, "APPLICATION_NOT_FOUND");
        assert_eq!(error.messages, vec!["Application not found".to_string()]);

        let error = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "sub": application_id,
        }))
        .expect_err("a payload without a workspace");

        assert_eq!(error.code, "INVALID_JWT_TOKEN_TYPE");
    }

    #[test]
    fn an_unknown_type_claim_is_the_reference_invalid_token() {
        for raw in ["MYSTERY", "REFRESH", "LOGIN", "FILE"] {
            let error = parse_payload(&json!({
                "type": raw,
                "sub": Uuid::new_v4(),
                "workspaceId": Uuid::new_v4(),
            }))
            .expect_err("a token type the guard does not serve");

            assert_eq!(error.code, "INVALID_JWT_TOKEN_TYPE");
            assert_eq!(error.messages, vec!["Invalid token".to_string()]);
        }
    }

    #[test]
    fn a_payload_without_a_type_claim_is_the_reference_token_invalid() {
        let error = parse_payload(&json!({ "sub": Uuid::new_v4() })).expect_err("no type claim");

        assert_eq!(error.code, "UNAUTHENTICATED");
        assert_eq!(error.messages, vec!["Token invalid.".to_string()]);
    }

    #[test]
    fn an_access_payload_without_a_user_is_the_reference_user_not_found() {
        let error = parse_payload(&json!({
            "type": "ACCESS",
            "workspaceId": Uuid::new_v4(),
        }))
        .expect_err("a payload without a user");

        assert_eq!(error.code, "USER_NOT_FOUND");
        assert_eq!(error.messages, vec!["User not found".to_string()]);
    }

    #[test]
    fn an_access_payload_without_a_workspace_is_the_reference_invalid_token_type() {
        let error = parse_payload(&json!({
            "type": "ACCESS",
            "sub": Uuid::new_v4(),
        }))
        .expect_err("a payload without a workspace");

        assert_eq!(error.code, "INVALID_JWT_TOKEN_TYPE");
        assert_eq!(error.messages, vec!["Invalid token type".to_string()]);
    }

    #[test]
    fn a_revoked_authorization_never_covers_the_token() {
        assert!(!is_application_token_covered_by_authorization(
            None,
            Some(Utc::now()),
            Some(Utc::now().timestamp()),
        ));
    }

    #[test]
    fn a_grant_without_a_last_authorization_covers_any_token() {
        assert!(is_application_token_covered_by_authorization(
            None,
            None,
            Some(Utc::now().timestamp()),
        ));
    }

    #[test]
    fn a_token_issued_before_the_last_authorization_is_not_covered() {
        let last_authorized_at = Utc::now() - chrono::Duration::seconds(60);

        assert!(!is_application_token_covered_by_authorization(
            Some(last_authorized_at),
            None,
            Some((last_authorized_at - chrono::Duration::seconds(1)).timestamp()),
        ));
    }

    #[test]
    fn a_token_issued_at_or_after_the_last_authorization_is_covered() {
        let last_authorized_at = Utc::now() - chrono::Duration::seconds(60);

        assert!(is_application_token_covered_by_authorization(
            Some(last_authorized_at),
            None,
            Some(last_authorized_at.timestamp()),
        ));
        assert!(is_application_token_covered_by_authorization(
            Some(last_authorized_at),
            None,
            Some(Utc::now().timestamp()),
        ));
    }

    #[test]
    fn a_token_without_an_issued_at_claim_is_not_covered() {
        let last_authorized_at = Utc::now() - chrono::Duration::seconds(60);

        assert!(!is_application_token_covered_by_authorization(
            Some(last_authorized_at),
            None,
            None,
        ));
    }

    #[test]
    fn a_malformed_application_authorization_id_is_rejected_not_silently_dropped() {
        let error = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "sub": Uuid::new_v4(),
            "workspaceId": Uuid::new_v4(),
            "applicationAuthorizationId": "not-a-uuid",
        }))
        .expect_err("a malformed authorization id");

        assert_eq!(error.status, 401);
        assert_eq!(error.code, "UNAUTHENTICATED");
        assert_eq!(error.messages[0], "Application authorization was revoked");

        let application_id = Uuid::new_v4();
        let context = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "sub": application_id,
            "workspaceId": Uuid::new_v4(),
            "applicationAuthorizationId": Uuid::new_v4().to_string(),
        }))
        .expect("a well-formed authorization id");

        assert!(context
            .application
            .expect("the application identity")
            .application_authorization_id
            .is_some());
    }

    #[test]
    fn partial_application_user_claims_fall_back_to_the_application_context() {
        let mut user_only = AuthContext {
            token_type: TokenType::Application,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };

        assert!(!drop_partial_application_user_claims(&mut user_only));
        assert_eq!(user_only.user_id, None);
        assert_eq!(user_only.user_workspace_id, None);

        let mut workspace_only = AuthContext {
            user_id: None,
            user_workspace_id: Some(Uuid::new_v4()),
            ..user_only.clone()
        };

        assert!(!drop_partial_application_user_claims(&mut workspace_only));
        assert_eq!(workspace_only.user_id, None);
        assert_eq!(workspace_only.user_workspace_id, None);

        let user_id = Uuid::new_v4();
        let user_workspace_id = Uuid::new_v4();
        let mut full_pair = AuthContext {
            user_id: Some(user_id),
            user_workspace_id: Some(user_workspace_id),
            ..user_only.clone()
        };

        assert!(drop_partial_application_user_claims(&mut full_pair));
        assert_eq!(full_pair.user_id, Some(user_id));
        assert_eq!(full_pair.user_workspace_id, Some(user_workspace_id));

        let mut without_claims = AuthContext {
            user_id: None,
            user_workspace_id: None,
            ..user_only
        };

        assert!(!drop_partial_application_user_claims(&mut without_claims));
        assert_eq!(without_claims.user_id, None);
        assert_eq!(without_claims.user_workspace_id, None);
    }

    #[test]
    fn a_malformed_present_agent_id_claim_is_rejected_not_dropped() {
        for agent_id in [Value::from("not-a-uuid"), Value::from(12345)] {
            let error = parse_payload(&json!({
                "type": "ACCESS",
                "userId": Uuid::new_v4(),
                "userWorkspaceId": Uuid::new_v4(),
                "workspaceId": Uuid::new_v4(),
                "agentId": agent_id,
            }))
            .expect_err("a malformed agentId claim");

            assert_eq!(error.status, 403);
            assert_eq!(error.code, "INVALID_JWT_TOKEN_TYPE");
            assert_eq!(error.messages[0], "Invalid token");
        }

        let context = parse_payload(&json!({
            "type": "ACCESS",
            "userId": Uuid::new_v4(),
            "userWorkspaceId": Uuid::new_v4(),
            "workspaceId": Uuid::new_v4(),
            "agentId": Uuid::new_v4(),
        }))
        .expect("a well-formed agentId claim");

        assert!(context.agent_id.is_some());
    }

    #[test]
    fn a_malformed_application_user_claim_is_rejected_not_silently_dropped() {
        let error = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "sub": Uuid::new_v4(),
            "workspaceId": Uuid::new_v4(),
            "userId": "not-a-uuid",
        }))
        .expect_err("a malformed userId claim");

        assert_eq!(error.status, 403);
        assert_eq!(error.code, "INVALID_JWT_TOKEN_TYPE");
        assert_eq!(error.messages[0], "Invalid token");

        let null_user_id = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "sub": Uuid::new_v4(),
            "workspaceId": Uuid::new_v4(),
            "userId": null,
        }))
        .expect("a null userId claim counts as absent");

        assert_eq!(null_user_id.user_id, None);
    }

    #[tokio::test]
    async fn the_application_identity_resolves_only_within_its_workspace() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let pool = sqlx::PgPool::connect(&database_url)
            .await
            .expect("connecting the isolated test database");

        let workspace_id = Uuid::new_v4();
        let other_workspace_id = Uuid::new_v4();
        let application_id = Uuid::new_v4();
        let universal_identifier = Uuid::new_v4();

        let mut fixture = pool
            .begin()
            .await
            .expect("beginning the identity fixture transaction");

        for workspace in [workspace_id, other_workspace_id] {
            sqlx::query(
                "INSERT INTO core.\"workspace\" \
                 (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
                  \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
                 VALUES ($1, 'Rate Limit Auth', $2, 'PENDING_CREATION', $3, $4, true, $5)",
            )
            .bind(workspace)
            .bind(Uuid::new_v4())
            .bind(format!("rate-limit-{}", workspace.simple()))
            .bind(application_id)
            .bind(nudge_core::ids::workspace_schema_name(&workspace))
            .execute(&mut *fixture)
            .await
            .expect("inserting the test workspace");
        }

        sqlx::query(
            "INSERT INTO core.application \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $2, 'Rate Limit Application', 'LOCAL', 'INSTALLED', '', $3)",
        )
        .bind(application_id)
        .bind(universal_identifier)
        .bind(workspace_id)
        .execute(&mut *fixture)
        .await
        .expect("inserting the test application");

        fixture
            .commit()
            .await
            .expect("committing the identity fixture transaction");

        let resolved = fetch_application_identity(&pool, application_id, workspace_id)
            .await
            .expect("resolving the application identity");

        assert_eq!(
            resolved,
            Some((
                Some(universal_identifier.to_string()),
                Some("Rate Limit Application".to_string())
            ))
        );

        let foreign = fetch_application_identity(&pool, application_id, other_workspace_id)
            .await
            .expect("resolving a foreign workspace identity");

        assert_eq!(foreign, None);

        pool.close().await;
    }

    #[tokio::test]
    async fn the_application_authorization_gates_the_access_token() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let pool = sqlx::PgPool::connect(&database_url)
            .await
            .expect("connecting the isolated test database");

        let workspace_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let user_workspace_id = Uuid::new_v4();
        let active_application_id = Uuid::new_v4();
        let rotated_application_id = Uuid::new_v4();
        let revoked_application_id = Uuid::new_v4();

        let mut fixture = pool
            .begin()
            .await
            .expect("beginning the authorization fixture transaction");

        sqlx::query(
            "INSERT INTO core.\"workspace\" \
             (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
              \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
             VALUES ($1, 'Rate Limit Auth', $2, 'PENDING_CREATION', $3, $4, true, $5)",
        )
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(format!("rate-limit-auth-{}", workspace_id.simple()))
        .bind(active_application_id)
        .bind(nudge_core::ids::workspace_schema_name(&workspace_id))
        .execute(&mut *fixture)
        .await
        .expect("inserting the test workspace");

        for application_id in [
            active_application_id,
            rotated_application_id,
            revoked_application_id,
        ] {
            sqlx::query(
                "INSERT INTO core.application \
                 (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
                 VALUES ($1, $2, 'Rate Limit Authorization', 'LOCAL', 'INSTALLED', '', $3)",
            )
            .bind(application_id)
            .bind(Uuid::new_v4())
            .bind(workspace_id)
            .execute(&mut *fixture)
            .await
            .expect("inserting the fixture application");
        }

        fixture
            .commit()
            .await
            .expect("committing the authorization fixture transaction");

        sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("rate-limit-{}@example.test", user_id.simple()))
            .execute(&pool)
            .await
            .expect("inserting the authorization user");

        sqlx::query(
            "INSERT INTO core.\"userWorkspace\" (id, \"userId\", \"workspaceId\") \
             VALUES ($1, $2, $3)",
        )
        .bind(user_workspace_id)
        .bind(user_id)
        .bind(workspace_id)
        .execute(&pool)
        .await
        .expect("inserting the authorization user workspace");

        let issued_at = Utc::now().timestamp();
        let active = Uuid::new_v4();
        let rotated = Uuid::new_v4();
        let revoked = Uuid::new_v4();

        for (authorization_id, last_authorized_at, revoked_at, application_id) in [
            (active, None, None, active_application_id),
            (
                rotated,
                Some(Utc::now() - chrono::Duration::seconds(60)),
                None,
                rotated_application_id,
            ),
            (revoked, None, Some(Utc::now()), revoked_application_id),
        ] {
            sqlx::query(
                "INSERT INTO core.\"applicationAuthorization\" \
                 (id, \"userId\", \"workspaceId\", \"applicationId\", \"userWorkspaceId\", \
                  \"lastAuthorizedAt\", \"lastUsedAt\", \"revokedAt\") \
                 VALUES ($1, $2, $3, $4, $5, $6, now(), $7)",
            )
            .bind(authorization_id)
            .bind(user_id)
            .bind(workspace_id)
            .bind(application_id)
            .bind(user_workspace_id)
            .bind(last_authorized_at)
            .bind(revoked_at)
            .execute(&pool)
            .await
            .expect("inserting the test authorization");
        }

        assert_application_authorization_active(
            &pool,
            active,
            active_application_id,
            workspace_id,
            Some(issued_at),
        )
        .await
        .expect("an active authorization");

        assert_application_authorization_active(
            &pool,
            rotated,
            rotated_application_id,
            workspace_id,
            Some((Utc::now() - chrono::Duration::seconds(120)).timestamp()),
        )
        .await
        .expect_err("a token issued before the re-authorization");

        assert_application_authorization_active(
            &pool,
            rotated,
            rotated_application_id,
            workspace_id,
            Some(issued_at),
        )
        .await
        .expect("a token issued after the re-authorization");

        let error = assert_application_authorization_active(
            &pool,
            revoked,
            revoked_application_id,
            workspace_id,
            Some(issued_at),
        )
        .await
        .expect_err("a revoked authorization");

        assert_eq!(error.status, 401);
        assert_eq!(error.code, "UNAUTHENTICATED");
        assert_eq!(error.messages[0], "Application authorization was revoked");

        let error = assert_application_authorization_active(
            &pool,
            Uuid::new_v4(),
            active_application_id,
            workspace_id,
            Some(issued_at),
        )
        .await
        .expect_err("an unknown authorization");

        assert_eq!(error.messages[0], "Application authorization was revoked");

        pool.close().await;
    }

    async fn seed_member_fixture(pool: &sqlx::PgPool, workspace_id: Uuid) -> (Uuid, Uuid, Uuid) {
        let application_id = Uuid::new_v4();

        let mut fixture = pool
            .begin()
            .await
            .expect("beginning the member fixture transaction");

        sqlx::query(
            "INSERT INTO core.\"workspace\" \
             (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
              \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
             VALUES ($1, 'Rate Limit Auth', $2, 'PENDING_CREATION', $3, $4, true, $5)",
        )
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(format!("rate-limit-members-{}", workspace_id.simple()))
        .bind(application_id)
        .bind(nudge_core::ids::workspace_schema_name(&workspace_id))
        .execute(&mut *fixture)
        .await
        .expect("inserting the member workspace");

        sqlx::query(
            "INSERT INTO core.\"application\" \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $2, 'Rate Limit Members', 'LOCAL', 'INSTALLED', '', $3)",
        )
        .bind(application_id)
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .execute(&mut *fixture)
        .await
        .expect("inserting the member application");

        fixture
            .commit()
            .await
            .expect("committing the member fixture transaction");

        let role_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Member', $3, $4)",
        )
        .bind(role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(pool)
        .await
        .expect("inserting the member role");

        sqlx::query(
            "UPDATE core.\"workspace\" \
             SET \"defaultRoleId\" = $1, \"activationStatus\" = 'ACTIVE' \
             WHERE id = $2",
        )
        .bind(role_id)
        .bind(workspace_id)
        .execute(pool)
        .await
        .expect("onboarding the member workspace");

        let schema = nudge_core::ids::workspace_schema_name(&workspace_id);

        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema}")))
            .execute(pool)
            .await
            .expect("creating the member schema");

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "CREATE TABLE {schema}.\"workspaceMember\" \
             (id uuid PRIMARY KEY, \"userId\" uuid, \"deletedAt\" timestamptz)"
        )))
        .execute(pool)
        .await
        .expect("creating the member table");

        let user_id = Uuid::new_v4();

        sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("rate-limit-{}@example.test", user_id.simple()))
            .execute(pool)
            .await
            .expect("inserting the member user");

        let user_workspace_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_one(pool)
        .await
        .expect("inserting the member user workspace");

        let member_id: Uuid = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {schema}.\"workspaceMember\" (id, \"userId\") \
             VALUES ($1, $2) RETURNING id"
        )))
        .bind(Uuid::new_v4())
        .bind(user_id)
        .fetch_one(pool)
        .await
        .expect("inserting the workspace member");

        (user_id, user_workspace_id, member_id)
    }

    fn application_user_context(
        workspace_id: Uuid,
        user_id: Uuid,
        user_workspace_id: Uuid,
    ) -> AuthContext {
        AuthContext {
            token_type: TokenType::Application,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    #[tokio::test]
    async fn the_application_user_context_resolves_the_workspace_member() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let pool = sqlx::PgPool::connect(&database_url)
            .await
            .expect("connecting the isolated test database");

        let workspace_id = Uuid::new_v4();
        let (user_id, user_workspace_id, member_id) =
            seed_member_fixture(&pool, workspace_id).await;

        let mut context = application_user_context(workspace_id, user_id, user_workspace_id);

        resolve_application_user_context(&pool, &mut context)
            .await
            .expect("resolving the member");

        assert_eq!(context.workspace_member_id, Some(member_id));

        pool.close().await;
    }

    #[tokio::test]
    async fn an_application_user_context_without_a_live_member_is_rejected() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let pool = sqlx::PgPool::connect(&database_url)
            .await
            .expect("connecting the isolated test database");

        let workspace_id = Uuid::new_v4();
        let (user_id, user_workspace_id, member_id) =
            seed_member_fixture(&pool, workspace_id).await;
        let schema = nudge_core::ids::workspace_schema_name(&workspace_id);

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DELETE FROM {schema}.\"workspaceMember\" WHERE id = $1"
        )))
        .bind(member_id)
        .execute(&pool)
        .await
        .expect("removing the live member");

        let mut context = application_user_context(workspace_id, user_id, user_workspace_id);

        let error = resolve_application_user_context(&pool, &mut context)
            .await
            .expect_err("a workspace without a live member");

        assert_eq!(error.status, 403);
        assert_eq!(error.code, "FORBIDDEN_EXCEPTION");
        assert_eq!(error.messages[0], "User is not a member of the workspace");

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {schema}.\"workspaceMember\" (id, \"userId\", \"deletedAt\") \
             VALUES ($1, $2, $3)"
        )))
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(Utc::now())
        .execute(&pool)
        .await
        .expect("soft-deleting the member");

        let mut context = application_user_context(workspace_id, user_id, user_workspace_id);

        let error = resolve_application_user_context(&pool, &mut context)
            .await
            .expect_err("a soft-deleted member");

        assert_eq!(error.status, 403);
        assert_eq!(error.code, "FORBIDDEN_EXCEPTION");
        assert_eq!(error.messages[0], "User is not a member of the workspace");

        sqlx::query("UPDATE core.\"userWorkspace\" SET \"deletedAt\" = $2 WHERE id = $1")
            .bind(user_workspace_id)
            .bind(Utc::now())
            .execute(&pool)
            .await
            .expect("soft-deleting the user workspace");

        let mut context = application_user_context(workspace_id, user_id, user_workspace_id);

        let error = resolve_application_user_context(&pool, &mut context)
            .await
            .expect_err("a deleted user workspace");

        assert_eq!(error.status, 401);
        assert_eq!(error.code, "USER_NOT_FOUND");
        assert_eq!(error.messages[0], "User or user workspace not found");

        pool.close().await;
    }

    #[tokio::test]
    async fn a_pending_creation_workspace_skips_member_resolution() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        crate::workspace_migrations::ddl::test_support::migrate_core(&database_url)
            .await
            .expect("running isolated core migrations");

        let pool = sqlx::PgPool::connect(&database_url)
            .await
            .expect("connecting the isolated test database");

        let workspace_id = Uuid::new_v4();
        let fixture_application_id = Uuid::new_v4();

        let mut fixture = pool
            .begin()
            .await
            .expect("beginning the pending fixture transaction");

        sqlx::query(
            "INSERT INTO core.\"workspace\" \
             (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
              \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
             VALUES ($1, 'Rate Limit Auth', $2, 'PENDING_CREATION', $3, $4, true, $5)",
        )
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(format!("rate-limit-pending-{}", workspace_id.simple()))
        .bind(fixture_application_id)
        .bind(nudge_core::ids::workspace_schema_name(&workspace_id))
        .execute(&mut *fixture)
        .await
        .expect("inserting the pending workspace");

        sqlx::query(
            "INSERT INTO core.application \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $2, 'Rate Limit Pending', 'LOCAL', 'INSTALLED', '', $3)",
        )
        .bind(fixture_application_id)
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .execute(&mut *fixture)
        .await
        .expect("inserting the pending application");

        fixture
            .commit()
            .await
            .expect("committing the pending fixture transaction");

        let user_id = Uuid::new_v4();

        sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("rate-limit-{}@example.test", user_id.simple()))
            .execute(&pool)
            .await
            .expect("inserting the pending user");

        let user_workspace_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_one(&pool)
        .await
        .expect("inserting the pending user workspace");

        let mut context = application_user_context(workspace_id, user_id, user_workspace_id);

        resolve_application_user_context(&pool, &mut context)
            .await
            .expect("a pending creation workspace skips member resolution");

        assert_eq!(context.workspace_member_id, None);

        pool.close().await;
    }

    #[test]
    fn a_credential_less_request_is_the_missing_authentication_token_guard() {
        let error = AuthError::missing_authentication_token();

        assert_eq!(error.status, 403);
        assert_eq!(error.code, "FORBIDDEN_EXCEPTION");
        assert_eq!(error.messages[0], "Missing authentication token");
        assert!(error.is_missing_authentication_token());
        assert!(!AuthError::unauthenticated("Token invalid.").is_missing_authentication_token());
    }

    #[test]
    fn the_bearer_scheme_is_case_insensitive_like_the_upstream_extractor() {
        assert_eq!(parse_bearer_scheme("Bearer token"), Some("token"));
        assert_eq!(parse_bearer_scheme("bearer token"), Some("token"));
        assert_eq!(parse_bearer_scheme("BEARER  token "), Some("token"));
        assert_eq!(parse_bearer_scheme("Bearer"), None);
        assert_eq!(parse_bearer_scheme("Bearer "), None);
        assert_eq!(parse_bearer_scheme("Basic dXNlcjpwYXNz"), None);
    }
}
