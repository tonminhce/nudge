use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use chrono::DateTime;
use chrono::Utc;
use serde_json::Value;
use uuid::Uuid;

use super::error::{AuthError, AuthResult};
use super::jwt_service::TokenType;
use crate::state::AppState;

type ApplicationAuthorizationStatus = (Option<DateTime<Utc>>, Option<DateTime<Utc>>);

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub token_type: TokenType,
    pub user_id: Option<Uuid>,
    pub workspace_id: Option<Uuid>,
    pub user_workspace_id: Option<Uuid>,
    pub workspace_member_id: Option<Uuid>,
    pub application_id: Option<Uuid>,
    pub api_key_id: Option<Uuid>,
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
                application_id: uuid_claim(payload, "applicationId"),
                api_key_id: uuid_claim(payload, "jti"),
                agent_id: uuid_claim(payload, "agentId"),
                auth_provider: None,
                is_impersonating: false,
            })
        }
        TokenType::ApplicationAccess => {
            let workspace_id = uuid_claim(payload, "workspaceId")
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;
            let application_id = uuid_claim(payload, "sub")
                .or_else(|| uuid_claim(payload, "applicationId"))
                .ok_or_else(|| AuthError::invalid_jwt_token_type("Unsupported token type"))?;

            Ok(AuthContext {
                token_type,
                user_id: uuid_claim(payload, "userId"),
                workspace_id: Some(workspace_id),
                user_workspace_id: uuid_claim(payload, "userWorkspaceId"),
                workspace_member_id: None,
                application_id: Some(application_id),
                api_key_id: None,
                agent_id: uuid_claim(payload, "agentId"),
                auth_provider: string_claim(payload, "authProvider"),
                is_impersonating: false,
            })
        }
        TokenType::WorkspaceAgnostic => Ok(AuthContext {
            token_type,
            user_id: uuid_claim(payload, "userId").or_else(|| uuid_claim(payload, "sub")),
            workspace_id: None,
            user_workspace_id: None,
            workspace_member_id: None,
            application_id: uuid_claim(payload, "applicationId"),
            api_key_id: None,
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
                application_id: uuid_claim(payload, "applicationId"),
                api_key_id: None,
                agent_id: uuid_claim(payload, "agentId"),
                auth_provider: string_claim(payload, "authProvider"),
                is_impersonating: payload
                    .get("isImpersonating")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            })
        }
        _ => Err(AuthError::invalid_jwt_token_type("Unsupported token type")),
    }
}

pub(crate) async fn validate_application_access_token(
    pool: &sqlx::PgPool,
    payload: &Value,
    auth: &AuthContext,
) -> AuthResult<()> {
    if auth.token_type != TokenType::ApplicationAccess {
        return Ok(());
    }
    let Some(workspace_id) = auth.workspace_id else {
        return Err(AuthError::unauthenticated("Application token is invalid."));
    };
    let Some(application_id) = auth.application_id else {
        return Err(AuthError::unauthenticated("Application token is invalid."));
    };
    let application_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM core.application \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL)",
    )
    .bind(application_id)
    .bind(workspace_id)
    .fetch_one(pool)
    .await?;
    if !application_exists {
        return Err(AuthError::unauthenticated("Application token is invalid."));
    }

    let Some(authorization_claim) = payload.get("applicationAuthorizationId") else {
        return Ok(());
    };
    let Some(authorization_raw) = authorization_claim.as_str() else {
        return Err(AuthError::unauthenticated(
            "Application authorization is invalid.",
        ));
    };
    let authorization_id = Uuid::parse_str(authorization_raw)
        .map_err(|_| AuthError::unauthenticated("Application authorization is invalid."))?;
    let authorization: Option<ApplicationAuthorizationStatus> = sqlx::query_as(
        "SELECT \"lastAuthorizedAt\", \"revokedAt\" FROM core.\"applicationAuthorization\" \
         WHERE id = $1 AND \"applicationId\" = $2 AND \"workspaceId\" = $3",
    )
    .bind(authorization_id)
    .bind(application_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await?;
    let Some((last_authorized_at, revoked_at)) = authorization else {
        return Err(AuthError::unauthenticated(
            "Application authorization is invalid.",
        ));
    };
    if revoked_at.is_some()
        || last_authorized_at.is_some_and(|authorized_at| {
            payload
                .get("iat")
                .and_then(Value::as_i64)
                .is_none_or(|issued_at| issued_at < authorized_at.timestamp())
        })
    {
        return Err(AuthError::unauthenticated(
            "Application authorization is invalid.",
        ));
    }

    Ok(())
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

            let context = parse_payload(&payload)?;
            validate_application_access_token(&state.core_pool, &payload, &context).await?;

            if context.token_type == TokenType::ApiKey {
                super::api_keys::validate_api_key_for_auth(
                    state,
                    context.workspace_id,
                    context.api_key_id,
                )
                .await?;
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
    fn application_id_claim_is_preserved_for_workspace_and_application_tokens() {
        let application_id = Uuid::new_v4();
        let workspace_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();

        let workspace_auth = parse_payload(&json!({
            "type": "ACCESS",
            "userId": user_id,
            "workspaceId": workspace_id,
            "applicationId": application_id
        }))
        .expect("workspace auth context");
        assert_eq!(workspace_auth.application_id, Some(application_id));

        let application_auth = parse_payload(&json!({
            "type": "APPLICATION_ACCESS",
            "sub": application_id,
            "workspaceId": workspace_id,
            "agentId": Uuid::new_v4(),
            "userId": user_id,
            "userWorkspaceId": Uuid::new_v4()
        }))
        .expect("application auth context");
        assert_eq!(application_auth.application_id, Some(application_id));
        assert_eq!(application_auth.token_type, TokenType::ApplicationAccess);
        assert_eq!(application_auth.user_id, Some(user_id));
    }
}
