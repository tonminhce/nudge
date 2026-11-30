use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use serde_json::Value;
use uuid::Uuid;

use super::error::{AuthError, AuthResult};
use super::jwt_service::TokenType;
use crate::state::AppState;

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub token_type: TokenType,
    pub user_id: Option<Uuid>,
    pub workspace_id: Option<Uuid>,
    pub user_workspace_id: Option<Uuid>,
    pub workspace_member_id: Option<Uuid>,
    pub api_key_id: Option<Uuid>,
    pub application_id: Option<Uuid>,
    pub application_authorization_id: Option<Uuid>,
    pub application_source_type: Option<String>,
    pub agent_id: Option<Uuid>,
    pub auth_provider: Option<String>,
    pub is_impersonating: bool,
}

fn uuid_claim(payload: &Value, key: &str) -> Option<Uuid> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .and_then(|raw| Uuid::parse_str(raw).ok())
}

fn string_claim(payload: &Value, key: &str) -> Option<String> {
    payload
        .get(key)
        .and_then(Value::as_str)
        .map(|raw| raw.to_string())
}

fn parse_payload(payload: &Value) -> AuthResult<AuthContext> {
    let token_type = string_claim(payload, "type")
        .and_then(|raw| TokenType::parse(&raw))
        .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;

    match token_type {
        TokenType::ApiKey => {
            let workspace_id = uuid_claim(payload, "workspaceId")
                .or_else(|| uuid_claim(payload, "sub"))
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;

            Ok(AuthContext {
                token_type,
                user_id: None,
                workspace_id: Some(workspace_id),
                user_workspace_id: None,
                workspace_member_id: None,
                api_key_id: uuid_claim(payload, "jti"),
                application_id: None,
                application_authorization_id: None,
                application_source_type: None,
                agent_id: uuid_claim(payload, "agentId"),
                auth_provider: None,
                is_impersonating: false,
            })
        }
        TokenType::WorkspaceAgnostic => Ok(AuthContext {
            token_type,
            user_id: uuid_claim(payload, "userId").or_else(|| uuid_claim(payload, "sub")),
            workspace_id: None,
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            application_id: None,
            application_authorization_id: None,
            application_source_type: None,
            agent_id: uuid_claim(payload, "agentId"),
            auth_provider: string_claim(payload, "authProvider"),
            is_impersonating: false,
        }),
        TokenType::Access | TokenType::Playground => {
            let user_id = uuid_claim(payload, "userId")
                .or_else(|| uuid_claim(payload, "sub"))
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;

            let workspace_id = uuid_claim(payload, "workspaceId")
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;

            Ok(AuthContext {
                token_type,
                user_id: Some(user_id),
                workspace_id: Some(workspace_id),
                user_workspace_id: uuid_claim(payload, "userWorkspaceId"),
                workspace_member_id: uuid_claim(payload, "workspaceMemberId"),
                api_key_id: None,
                application_id: None,
                application_authorization_id: None,
                application_source_type: None,
                agent_id: uuid_claim(payload, "agentId"),
                auth_provider: string_claim(payload, "authProvider"),
                is_impersonating: payload
                    .get("isImpersonating")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            })
        }
        TokenType::ApplicationAccess => {
            let application_id = uuid_claim(payload, "applicationId")
                .or_else(|| uuid_claim(payload, "sub"))
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;
            let workspace_id = uuid_claim(payload, "workspaceId")
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;
            let user_id = uuid_claim(payload, "userId");
            let user_workspace_id = uuid_claim(payload, "userWorkspaceId");
            if user_id.is_some() != user_workspace_id.is_some() {
                return Err(AuthError::unauthenticated(
                    "User or user workspace not found",
                ));
            }

            Ok(AuthContext {
                token_type,
                user_id,
                workspace_id: Some(workspace_id),
                user_workspace_id,
                workspace_member_id: None,
                api_key_id: None,
                application_id: Some(application_id),
                application_authorization_id: uuid_claim(payload, "applicationAuthorizationId"),
                application_source_type: None,
                agent_id: uuid_claim(payload, "agentId"),
                auth_provider: string_claim(payload, "authProvider"),
                is_impersonating: false,
            })
        }
        _ => Err(AuthError::invalid_jwt_token_type("Unsupported token type")),
    }
}

impl FromRequestParts<AppState> for AuthContext {
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> AuthResult<Self> {
        let header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok());

        let bearer_token = header
            .and_then(|header| header.strip_prefix("Bearer "))
            .filter(|token| !token.is_empty());

        if let Some(token) = bearer_token {
            if token.starts_with(super::session::USER_SESSION_TOKEN_PREFIX) {
                return Err(AuthError::unauthenticated(
                    "Session tokens are only accepted from the session cookie",
                ));
            }

            let payload = state.jwt.verify(token).await?;

            let mut context = parse_payload(&payload)?;

            if context.token_type == TokenType::ApiKey {
                super::api_keys::validate_api_key_for_auth(
                    state,
                    context.workspace_id,
                    context.api_key_id,
                )
                .await?;
            }

            if context.token_type == TokenType::ApplicationAccess {
                let application_id = context
                    .application_id
                    .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;
                let workspace_id = context
                    .workspace_id
                    .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;
                let source_type = sqlx::query_scalar::<_, String>(
                    "SELECT \"sourceType\"::text FROM core.application \
                     WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
                )
                .bind(application_id)
                .bind(workspace_id)
                .fetch_optional(&state.core_pool)
                .await
                .map_err(|_| AuthError::unauthenticated("Application not found"))?
                .ok_or_else(|| AuthError::unauthenticated("Application not found"))?;
                context.application_source_type = Some(source_type);

                match (context.user_id, context.user_workspace_id) {
                    (Some(user_id), Some(user_workspace_id)) => {
                        let user_context_exists = sqlx::query_scalar::<_, bool>(
                            "SELECT EXISTS (SELECT 1 FROM core.\"userWorkspace\" \
                             WHERE id = $1 AND \"userId\" = $2 AND \"workspaceId\" = $3 \
                             AND \"deletedAt\" IS NULL)",
                        )
                        .bind(user_workspace_id)
                        .bind(user_id)
                        .bind(workspace_id)
                        .fetch_one(&state.core_pool)
                        .await
                        .map_err(|_| {
                            AuthError::unauthenticated(
                                "User does not have access to this workspace",
                            )
                        })?;
                        if !user_context_exists {
                            return Err(AuthError::unauthenticated(
                                "User does not have access to this workspace",
                            ));
                        }

                        if let Some(authorization_id) = context.application_authorization_id {
                            let authorization = sqlx::query_as::<
                                _,
                                (
                                    Option<chrono::DateTime<chrono::Utc>>,
                                    Option<chrono::DateTime<chrono::Utc>>,
                                ),
                            >(
                                "SELECT \"lastAuthorizedAt\", \"revokedAt\" \
                                 FROM core.\"applicationAuthorization\" \
                                 WHERE id = $1 AND \"applicationId\" = $2 \
                                 AND \"workspaceId\" = $3 AND \"userId\" = $4 \
                                 AND \"userWorkspaceId\" = $5",
                            )
                            .bind(authorization_id)
                            .bind(application_id)
                            .bind(workspace_id)
                            .bind(user_id)
                            .bind(user_workspace_id)
                            .fetch_optional(&state.core_pool)
                            .await
                            .map_err(|_| {
                                AuthError::unauthenticated("Application authorization was revoked")
                            })?
                            .ok_or_else(|| {
                                AuthError::unauthenticated("Application authorization was revoked")
                            })?;
                            let token_issued_at = payload.get("iat").and_then(Value::as_i64);
                            if authorization.1.is_some()
                                || authorization.0.is_some_and(|last_authorized_at| {
                                    token_issued_at.is_none_or(|issued_at| {
                                        issued_at < last_authorized_at.timestamp()
                                    })
                                })
                            {
                                return Err(AuthError::unauthenticated(
                                    "Application authorization was revoked",
                                ));
                            }
                        }

                        let activation_status = sqlx::query_scalar::<_, String>(
                            "SELECT \"activationStatus\"::text FROM core.workspace WHERE id = $1",
                        )
                        .bind(workspace_id)
                        .fetch_optional(&state.core_pool)
                        .await
                        .map_err(|_| AuthError::unauthenticated("Workspace not found"))?
                        .ok_or_else(|| AuthError::unauthenticated("Workspace not found"))?;
                        if !matches!(
                            activation_status.as_str(),
                            "PENDING_CREATION" | "ONGOING_CREATION"
                        ) {
                            let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
                            let member_id = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(
                                format!(
                                    "SELECT id FROM \"{schema_name}\".\"workspaceMember\" \
                                     WHERE \"userId\" = $1 AND \"deletedAt\" IS NULL"
                                ),
                            ))
                            .bind(user_id)
                            .fetch_optional(&state.core_pool)
                            .await
                            .map_err(|_| {
                                AuthError::unauthenticated("User is not a member of the workspace")
                            })?;
                            context.workspace_member_id = member_id;
                            if member_id.is_none() {
                                return Err(AuthError::unauthenticated(
                                    "User is not a member of the workspace",
                                ));
                            }
                        }
                    }
                    (None, None) => {}
                    _ => {
                        return Err(AuthError::unauthenticated(
                            "User or user workspace not found",
                        ));
                    }
                }
            }

            return Ok(context);
        }

        if header.is_some() {
            return Err(AuthError::unauthenticated(
                "Authorization header must use the Bearer scheme",
            ));
        }

        if let Some(session_token) =
            super::session::extract_session_token(&parts.headers, &state.config)
        {
            let resolved = super::session::resolve_session(state, &session_token).await?;

            return parse_payload(&resolved.payload);
        }

        Err(AuthError::unauthenticated("Missing authorization header"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn application_access_claims_retain_the_scope_and_optional_user_context() {
        let application_id = Uuid::new_v4();
        let workspace_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let user_workspace_id = Uuid::new_v4();
        let application_authorization_id = Uuid::new_v4();
        let context = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "applicationId": application_id,
            "workspaceId": workspace_id,
            "userId": user_id,
            "userWorkspaceId": user_workspace_id,
            "applicationAuthorizationId": application_authorization_id
        }))
        .expect("application access context");

        assert_eq!(context.token_type, TokenType::ApplicationAccess);
        assert_eq!(context.application_id, Some(application_id));
        assert_eq!(context.workspace_id, Some(workspace_id));
        assert_eq!(context.user_id, Some(user_id));
        assert_eq!(context.user_workspace_id, Some(user_workspace_id));
        assert_eq!(
            context.application_authorization_id,
            Some(application_authorization_id)
        );
    }

    #[test]
    fn application_access_rejects_partial_user_context() {
        let error = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "applicationId": Uuid::new_v4(),
            "workspaceId": Uuid::new_v4(),
            "userId": Uuid::new_v4()
        }))
        .expect_err("application user context must be complete");

        assert_eq!(error.code, "UNAUTHENTICATED");
    }
}
