#![allow(dead_code)]

use std::collections::BTreeSet;

use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::jwt_service::TokenType;
use crate::auth::middleware::AuthContext;

use super::error::PermissionError;
use super::error::PermissionErrorCode;
use super::model::PermissionPrincipalKind;

#[derive(Debug, Clone)]
pub struct PermissionsContext {
    pub workspace_id: Option<Uuid>,
    pub principal_kind: PermissionPrincipalKind,
    pub user_id: Option<Uuid>,
    pub user_workspace_id: Option<Uuid>,
    pub workspace_member_id: Option<Uuid>,
    pub api_key_id: Option<Uuid>,
    pub agent_id: Option<Uuid>,
    pub application_id: Option<Uuid>,
    pub main_role_ids: Vec<Uuid>,
    pub limiting_role_ids: Vec<Uuid>,
    pub is_system: bool,
}

enum ApplicationPrincipalRole {
    Granted(Uuid),
    OAuthOnlyWithoutRole,
    Unresolvable,
}

impl PermissionsContext {
    pub fn system(workspace_id: Option<Uuid>) -> Self {
        Self {
            workspace_id,
            principal_kind: PermissionPrincipalKind::System,
            user_id: None,
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            agent_id: None,
            application_id: None,
            main_role_ids: Vec::new(),
            limiting_role_ids: Vec::new(),
            is_system: true,
        }
    }

    pub fn from_auth_context(auth: &AuthContext) -> Self {
        let principal_kind = if auth.token_type == TokenType::ApiKey {
            PermissionPrincipalKind::ApiKey
        } else if auth.token_type == TokenType::Application
            && auth.user_id.is_none()
            && auth.user_workspace_id.is_none()
            && auth.agent_id.is_some()
        {
            PermissionPrincipalKind::Agent
        } else if auth.token_type == TokenType::Application
            && auth.user_id.is_none()
            && auth.user_workspace_id.is_none()
        {
            PermissionPrincipalKind::Application
        } else {
            PermissionPrincipalKind::WorkspaceMember
        };
        Self {
            workspace_id: auth.workspace_id,
            principal_kind,
            user_id: auth.user_id,
            user_workspace_id: auth.user_workspace_id,
            workspace_member_id: auth.workspace_member_id,
            api_key_id: auth.api_key_id,
            agent_id: auth.agent_id,
            application_id: auth
                .application
                .as_ref()
                .map(|application| application.application_id),
            main_role_ids: Vec::new(),
            limiting_role_ids: Vec::new(),
            is_system: false,
        }
    }

    pub async fn load(pool: &PgPool, auth: &AuthContext) -> Result<Self, PermissionError> {
        let mut context = Self::from_auth_context(auth);
        let Some(workspace_id) = context.workspace_id else {
            return Err(PermissionError::new(
                PermissionErrorCode::NoAuthenticationContext,
                "No valid authentication context found",
            ));
        };

        if context.principal_kind == PermissionPrincipalKind::WorkspaceMember
            && context.workspace_member_id.is_none()
        {
            let Some(user_id) = context.user_id else {
                return Err(PermissionError::new(
                    PermissionErrorCode::NoAuthenticationContext,
                    "No valid authentication context found",
                ));
            };
            let member: Option<(Uuid,)> = sqlx::query_as(
                "SELECT id FROM core.\"userWorkspace\" \
                 WHERE \"userId\" = $1 AND \"workspaceId\" = $2",
            )
            .bind(user_id)
            .bind(workspace_id)
            .fetch_optional(pool)
            .await
            .map_err(database_error)?;
            context.user_workspace_id = member.map(|(id,)| id);
            if context.user_workspace_id.is_none() {
                return Err(PermissionError::new(
                    PermissionErrorCode::UserWorkspaceNotFound,
                    "User workspace not found",
                ));
            }
        }

        if context.principal_kind == PermissionPrincipalKind::WorkspaceMember
            && workspace_is_pending_activation(pool, workspace_id).await?
        {
            context.main_role_ids = Vec::new();
            context.limiting_role_ids = Vec::new();
            return Ok(context);
        }

        match context.principal_kind {
            PermissionPrincipalKind::WorkspaceMember => {
                context.main_role_ids = load_principal_role_ids(
                    pool,
                    MEMBER_ROLE_TARGET_QUERY,
                    workspace_id,
                    context.user_workspace_id,
                )
                .await?;
                apply_agent_limiting(pool, workspace_id, &mut context).await?;
                apply_application_principal(pool, &mut context, workspace_id).await?;
            }
            PermissionPrincipalKind::ApiKey => {
                context.main_role_ids = load_principal_role_ids(
                    pool,
                    API_KEY_ROLE_TARGET_QUERY,
                    workspace_id,
                    context.api_key_id,
                )
                .await?;
                apply_agent_limiting(pool, workspace_id, &mut context).await?;
                apply_application_principal(pool, &mut context, workspace_id).await?;
            }
            PermissionPrincipalKind::Agent => {
                context.main_role_ids = load_principal_role_ids(
                    pool,
                    AGENT_ROLE_TARGET_QUERY,
                    workspace_id,
                    context.agent_id,
                )
                .await?;
                if context.main_role_ids.is_empty() {
                    return Err(denied("the acting agent has no roles"));
                }
                apply_application_principal(pool, &mut context, workspace_id).await?;
            }
            PermissionPrincipalKind::Application => {
                let Some(application_id) = context.application_id else {
                    return Err(PermissionError::new(
                        PermissionErrorCode::NoAuthenticationContext,
                        "No valid authentication context found",
                    ));
                };
                match resolve_application_principal_role(pool, application_id, workspace_id).await?
                {
                    ApplicationPrincipalRole::Granted(role_id) => {
                        context.main_role_ids = vec![role_id];
                    }
                    ApplicationPrincipalRole::OAuthOnlyWithoutRole
                    | ApplicationPrincipalRole::Unresolvable => {
                        return Err(denied("the application has no granted role"));
                    }
                }
            }
            PermissionPrincipalKind::System | PermissionPrincipalKind::Webhook => {}
        }
        Ok(context)
    }

    pub fn role_ids(&self) -> BTreeSet<Uuid> {
        self.main_role_ids
            .iter()
            .chain(self.limiting_role_ids.iter())
            .copied()
            .collect()
    }
}

const MEMBER_ROLE_TARGET_QUERY: &str = "SELECT \"roleId\" FROM core.\"roleTarget\" \
     WHERE \"workspaceId\" = $1 AND \"userWorkspaceId\" = $2";

const API_KEY_ROLE_TARGET_QUERY: &str = "SELECT \"roleId\" FROM core.\"roleTarget\" \
     WHERE \"workspaceId\" = $1 AND \"apiKeyId\" = $2";

const AGENT_ROLE_TARGET_QUERY: &str = "SELECT \"roleId\" FROM core.\"roleTarget\" \
     WHERE \"workspaceId\" = $1 AND \"agentId\" = $2";

fn denied(message: impl Into<String>) -> PermissionError {
    PermissionError::denied(message)
}

async fn load_principal_role_ids(
    pool: &PgPool,
    query: &'static str,
    workspace_id: Uuid,
    principal_id: Option<Uuid>,
) -> Result<Vec<Uuid>, PermissionError> {
    let Some(principal_id) = principal_id else {
        return Err(PermissionError::new(
            PermissionErrorCode::NoAuthenticationContext,
            "No valid authentication context found",
        ));
    };
    let rows: Vec<(Uuid,)> = sqlx::query_as(query)
        .bind(workspace_id)
        .bind(principal_id)
        .fetch_all(pool)
        .await
        .map_err(database_error)?;
    Ok(rows.into_iter().map(|(id,)| id).collect())
}

async fn apply_agent_limiting(
    pool: &PgPool,
    workspace_id: Uuid,
    context: &mut PermissionsContext,
) -> Result<(), PermissionError> {
    let Some(agent_id) = context.agent_id else {
        return Ok(());
    };
    let role_ids =
        load_principal_role_ids(pool, AGENT_ROLE_TARGET_QUERY, workspace_id, Some(agent_id))
            .await?;
    if role_ids.is_empty() {
        return Err(denied("the limiting agent has no roles"));
    }
    context.limiting_role_ids.extend(role_ids);
    Ok(())
}

async fn apply_application_principal(
    pool: &PgPool,
    context: &mut PermissionsContext,
    workspace_id: Uuid,
) -> Result<(), PermissionError> {
    let Some(application_id) = context.application_id else {
        return Ok(());
    };
    match resolve_application_principal_role(pool, application_id, workspace_id).await? {
        ApplicationPrincipalRole::Granted(role_id) => {
            if context.main_role_ids.contains(&role_id) {
                context.main_role_ids = vec![role_id];
            } else {
                context.limiting_role_ids.push(role_id);
            }
        }
        ApplicationPrincipalRole::OAuthOnlyWithoutRole => {
            if context.principal_kind != PermissionPrincipalKind::WorkspaceMember {
                return Err(denied("the application has no granted role"));
            }
        }
        ApplicationPrincipalRole::Unresolvable => {
            return Err(denied("the application has no granted role"));
        }
    }
    Ok(())
}

fn database_error(error: sqlx::Error) -> PermissionError {
    PermissionError::new(
        PermissionErrorCode::RecordPermissionQueryFailed,
        error.to_string(),
    )
}

async fn workspace_is_pending_activation(
    pool: &PgPool,
    workspace_id: Uuid,
) -> Result<bool, PermissionError> {
    let row: Option<(String,)> =
        sqlx::query_as("SELECT \"activationStatus\"::text FROM core.\"workspace\" WHERE id = $1")
            .bind(workspace_id)
            .fetch_optional(pool)
            .await
            .map_err(database_error)?;

    Ok(row.is_some_and(|(status,)| status == "PENDING_CREATION" || status == "ONGOING_CREATION"))
}

async fn resolve_application_principal_role(
    pool: &PgPool,
    application_id: Uuid,
    workspace_id: Uuid,
) -> Result<ApplicationPrincipalRole, PermissionError> {
    let application: Option<(String, Option<Uuid>)> = sqlx::query_as(
        "SELECT \"sourceType\", \"requestedRoleId\" FROM core.application \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(application_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(database_error)?;

    let Some((source_type, requested_role_id)) = application else {
        return Ok(ApplicationPrincipalRole::Unresolvable);
    };

    if source_type == "oauth-only" {
        return Ok(match requested_role_id {
            Some(role_id) => ApplicationPrincipalRole::Granted(role_id),
            None => ApplicationPrincipalRole::OAuthOnlyWithoutRole,
        });
    }

    let Some(requested_role_id) = requested_role_id else {
        return Ok(ApplicationPrincipalRole::Unresolvable);
    };

    let workspace: Option<(Option<Uuid>,)> = sqlx::query_as(
        "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(database_error)?;

    if workspace.is_some_and(|(custom_application_id,)| {
        custom_application_id
            .is_some_and(|custom_application_id| custom_application_id == application_id)
    }) {
        return Ok(ApplicationPrincipalRole::Granted(requested_role_id));
    }

    let grant: Option<(Uuid,)> = sqlx::query_as(
        "SELECT \"roleId\" FROM core.\"roleTarget\" \
         WHERE \"workspaceId\" = $1 AND \"targetApplicationId\" = $2 \
         LIMIT 1",
    )
    .bind(workspace_id)
    .bind(application_id)
    .fetch_optional(pool)
    .await
    .map_err(database_error)?;

    Ok(ApplicationPrincipalRole::Granted(
        grant.map(|(role_id,)| role_id).unwrap_or(requested_role_id),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::middleware::AuthContext;

    fn auth(token_type: TokenType) -> AuthContext {
        AuthContext {
            token_type,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id: Some(Uuid::new_v4()),
            workspace_member_id: Some(Uuid::new_v4()),
            api_key_id: Some(Uuid::new_v4()),
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    fn own_name_application() -> AuthContext {
        let mut auth_context = auth(TokenType::Application);
        auth_context.user_id = None;
        auth_context.user_workspace_id = None;
        auth_context.workspace_member_id = None;
        auth_context.api_key_id = None;
        auth_context.application = Some(crate::auth::middleware::ApplicationIdentity {
            application_id: Uuid::new_v4(),
            application_authorization_id: None,
            universal_identifier: None,
            name: None,
        });
        auth_context
    }

    #[test]
    fn auth_contexts_resolve_the_expected_principal_kind() {
        let member = PermissionsContext::from_auth_context(&auth(TokenType::Access));
        assert_eq!(
            member.principal_kind,
            PermissionPrincipalKind::WorkspaceMember
        );
        let api_key = PermissionsContext::from_auth_context(&auth(TokenType::ApiKey));
        assert_eq!(api_key.principal_kind, PermissionPrincipalKind::ApiKey);

        let mut member_with_agent = auth(TokenType::Access);
        member_with_agent.agent_id = Some(Uuid::new_v4());
        let member_with_agent = PermissionsContext::from_auth_context(&member_with_agent);
        assert_eq!(
            member_with_agent.principal_kind,
            PermissionPrincipalKind::WorkspaceMember
        );
        assert!(member_with_agent.agent_id.is_some());

        let own_name = PermissionsContext::from_auth_context(&own_name_application());
        assert_eq!(
            own_name.principal_kind,
            PermissionPrincipalKind::Application
        );

        let mut own_name_agent = own_name_application();
        own_name_agent.agent_id = Some(Uuid::new_v4());
        let own_name_agent = PermissionsContext::from_auth_context(&own_name_agent);
        assert_eq!(
            own_name_agent.principal_kind,
            PermissionPrincipalKind::Agent
        );

        let acting_for_user = auth(TokenType::Application);
        let acting_for_user = PermissionsContext::from_auth_context(&acting_for_user);
        assert_eq!(
            acting_for_user.principal_kind,
            PermissionPrincipalKind::WorkspaceMember
        );
    }

    #[test]
    fn system_context_short_circuits_role_resolution() {
        let context = PermissionsContext::system(Some(Uuid::new_v4()));
        assert!(context.is_system);
        assert!(context.role_ids().is_empty());
    }
}
