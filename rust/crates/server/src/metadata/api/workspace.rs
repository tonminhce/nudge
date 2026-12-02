use chrono::{DateTime, Utc};
use serde_json::json;
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

use super::errors::GraphQlError;
use super::service::format_timestamp;
use super::service::OperationContext;
use super::views;
use crate::file::FileUrlSigner;

const BILLING_ENTITLEMENTS: &[(&str, bool)] = &[
    ("SSO", false),
    ("CUSTOM_DOMAIN", false),
    ("RLS", false),
    ("RECORD_SHARING", false),
    ("AUDIT_LOGS", false),
    ("USAGE_LIMIT", false),
    ("VALIDATION_RULES", false),
    ("CUSTOM_ROLES", true),
];

#[derive(FromRow)]
struct WorkspaceRow {
    id: Uuid,
    display_name: Option<String>,
    logo_file_id: Option<Uuid>,
    invite_hash: Option<String>,
    deleted_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    allow_impersonation: bool,
    is_public_invite_link_enabled: bool,
    is_campaign_click_tracking_enabled: bool,
    is_campaign_open_tracking_enabled: bool,
    workspace_discoverability: String,
    trash_retention_days: i32,
    event_log_retention_days: i32,
    activation_status: String,
    metadata_version: i32,
    database_schema: Option<String>,
    subdomain: String,
    custom_domain: Option<String>,
    is_google_auth_enabled: bool,
    is_google_auth_bypass_enabled: bool,
    is_two_factor_authentication_enforced: bool,
    is_password_auth_enabled: bool,
    is_password_auth_bypass_enabled: bool,
    is_microsoft_auth_enabled: bool,
    is_microsoft_auth_bypass_enabled: bool,
    is_custom_domain_enabled: bool,
    is_internal_messages_import_enabled: bool,
    allowed_embedding_origins: Vec<String>,
    iframe_media_permissions: Value,
    editable_profile_fields: Option<Vec<String>>,
    ai_chat_model_tier: String,
    ai_agent_model_tier: String,
    is_auto_model_selection_enabled: bool,
    ai_model_id_by_tier: Value,
    ai_evaluation_model_id: Option<String>,
    ai_chat_direct_message_assistant_mode: String,
    ai_chat_inbox_assistant_mode: String,
    ai_chat_assistant_profile: Value,
    ai_additional_instructions: Option<String>,
    is_internal_import_enabled: bool,
    workspace_custom_application_id: Uuid,
    default_role_id: Option<Uuid>,
}

const WORKSPACE_SELECT: &str = concat!(
    "id, \"displayName\" AS display_name, \"logoFileId\" AS logo_file_id, ",
    "\"inviteHash\" AS invite_hash, \"deletedAt\" AS deleted_at, ",
    "\"createdAt\" AS created_at, \"updatedAt\" AS updated_at, ",
    "\"allowImpersonation\" AS allow_impersonation, ",
    "\"isPublicInviteLinkEnabled\" AS is_public_invite_link_enabled, ",
    "\"isCampaignClickTrackingEnabled\" AS is_campaign_click_tracking_enabled, ",
    "\"isCampaignOpenTrackingEnabled\" AS is_campaign_open_tracking_enabled, ",
    "\"workspaceDiscoverability\"::text AS workspace_discoverability, ",
    "\"trashRetentionDays\" AS trash_retention_days, ",
    "\"eventLogRetentionDays\" AS event_log_retention_days, ",
    "\"activationStatus\"::text AS activation_status, ",
    "\"metadataVersion\" AS metadata_version, \"databaseSchema\" AS database_schema, ",
    "subdomain, \"customDomain\" AS custom_domain, ",
    "\"isGoogleAuthEnabled\" AS is_google_auth_enabled, ",
    "\"isGoogleAuthBypassEnabled\" AS is_google_auth_bypass_enabled, ",
    "\"isTwoFactorAuthenticationEnforced\" AS is_two_factor_authentication_enforced, ",
    "\"isPasswordAuthEnabled\" AS is_password_auth_enabled, ",
    "\"isPasswordAuthBypassEnabled\" AS is_password_auth_bypass_enabled, ",
    "\"isMicrosoftAuthEnabled\" AS is_microsoft_auth_enabled, ",
    "\"isMicrosoftAuthBypassEnabled\" AS is_microsoft_auth_bypass_enabled, ",
    "\"isCustomDomainEnabled\" AS is_custom_domain_enabled, ",
    "\"isInternalMessagesImportEnabled\" AS is_internal_messages_import_enabled, ",
    "\"allowedEmbeddingOrigins\" AS allowed_embedding_origins, ",
    "\"iframeMediaPermissions\" AS iframe_media_permissions, ",
    "\"editableProfileFields\" AS editable_profile_fields, ",
    "\"aiChatModelTier\" AS ai_chat_model_tier, \"aiAgentModelTier\" AS ai_agent_model_tier, ",
    "\"isAutoModelSelectionEnabled\" AS is_auto_model_selection_enabled, ",
    "\"aiModelIdByTier\" AS ai_model_id_by_tier, ",
    "\"aiEvaluationModelId\" AS ai_evaluation_model_id, ",
    "\"aiChatDirectMessageAssistantMode\" AS ai_chat_direct_message_assistant_mode, ",
    "\"aiChatInboxAssistantMode\" AS ai_chat_inbox_assistant_mode, ",
    "\"aiChatAssistantProfile\" AS ai_chat_assistant_profile, ",
    "\"aiAdditionalInstructions\" AS ai_additional_instructions, ",
    "\"isInternalImportEnabled\" AS is_internal_import_enabled, ",
    "\"workspaceCustomApplicationId\" AS workspace_custom_application_id, ",
    "\"defaultRoleId\" AS default_role_id",
);

#[derive(FromRow)]
struct ApplicationRow {
    id: Uuid,
    universal_identifier: Uuid,
    name: String,
    description: Option<String>,
    version: Option<String>,
    logo_file_id: Option<Uuid>,
    package_json_checksum: Option<String>,
    package_json_file_id: Option<Uuid>,
    yarn_lock_checksum: Option<String>,
    yarn_lock_file_id: Option<Uuid>,
    available_packages: Value,
    application_registration_id: Option<Uuid>,
    can_be_uninstalled: bool,
    auto_upgrade: bool,
    created_at: DateTime<Utc>,
    requested_role_id: Option<Uuid>,
    settings_custom_tab_front_component_id: Option<Uuid>,
    health_check_logic_function_id: Option<Uuid>,
    is_user_health_check_enabled: bool,
}

const APPLICATION_SELECT: &str = concat!(
    "id, \"universalIdentifier\" AS universal_identifier, name, description, version, ",
    "\"logoFileId\" AS logo_file_id, \"packageJsonChecksum\" AS package_json_checksum, ",
    "\"packageJsonFileId\" AS package_json_file_id, ",
    "\"yarnLockChecksum\" AS yarn_lock_checksum, \"yarnLockFileId\" AS yarn_lock_file_id, ",
    "\"availablePackages\" AS available_packages, ",
    "\"applicationRegistrationId\" AS application_registration_id, ",
    "\"canBeUninstalled\" AS can_be_uninstalled, \"autoUpgrade\" AS auto_upgrade, ",
    "\"createdAt\" AS created_at, \"requestedRoleId\" AS requested_role_id, ",
    "\"settingsCustomTabFrontComponentId\" AS settings_custom_tab_front_component_id, ",
    "\"healthCheckLogicFunctionId\" AS health_check_logic_function_id, ",
    "\"isUserHealthCheckEnabled\" AS is_user_health_check_enabled",
);

fn application_dto(row: &ApplicationRow) -> Value {
    json!({
        "__typename": "Application",
        "id": row.id.to_string(),
        "universalIdentifier": row.universal_identifier.to_string(),
        "name": row.name,
        "description": row.description,
        "version": row.version,
        "logoFileId": row.logo_file_id.map(|id| id.to_string()),
        "packageJsonChecksum": row.package_json_checksum,
        "packageJsonFileId": row.package_json_file_id.map(|id| id.to_string()),
        "yarnLockChecksum": row.yarn_lock_checksum,
        "yarnLockFileId": row.yarn_lock_file_id.map(|id| id.to_string()),
        "availablePackages": row.available_packages,
        "applicationRegistrationId": row.application_registration_id.map(|id| id.to_string()),
        "canBeUninstalled": row.can_be_uninstalled,
        "autoUpgrade": row.auto_upgrade,
        "createdAt": format_timestamp(row.created_at),
        "requestedRoleId": row.requested_role_id.map(|id| id.to_string()),
        "settingsCustomTabFrontComponentId": row.settings_custom_tab_front_component_id.map(|id| id.to_string()),
        "healthCheckLogicFunctionId": row.health_check_logic_function_id.map(|id| id.to_string()),
        "runHealthCheckOnUserPreferences": row.is_user_health_check_enabled,
        "objects": [],
        "logoUrl": Value::Null,
        "grantRoleId": Value::Null,
        "defaultRoleId": Value::Null,
        "isUninstallBlockedByOtherWorkspaceInstallations": false,
    })
}

async fn workspace_applications(
    ctx: &OperationContext<'_>,
) -> Result<Vec<ApplicationRow>, GraphQlError> {
    let rows: Vec<ApplicationRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {APPLICATION_SELECT} FROM core.application \
         WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL ORDER BY \"createdAt\", id"
    )))
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(rows)
}

async fn workspace_views(ctx: &OperationContext<'_>) -> Result<Vec<Value>, GraphQlError> {
    let mut sql = format!(
        "SELECT {} FROM core.view WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL",
        views::VIEW_NODE_COLUMNS,
    );
    let user_workspace_id = ctx.auth.and_then(|auth| auth.user_workspace_id);
    if user_workspace_id.is_some() {
        sql.push_str(
            " AND (visibility::text = 'WORKSPACE' OR (visibility::text = 'UNLISTED' \
             AND \"createdByUserWorkspaceId\" = $2))",
        );
    } else {
        sql.push_str(" AND visibility::text = 'WORKSPACE'");
    }
    let mut query =
        sqlx::query_as::<_, views::ViewNodeRow>(sqlx::AssertSqlSafe(sql)).bind(ctx.workspace_id);
    if let Some(user_workspace_id) = user_workspace_id {
        query = query.bind(user_workspace_id);
    }
    let rows = query
        .fetch_all(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let mut nodes = Vec::with_capacity(rows.len());
    for row in &rows {
        nodes.push(views::view_node_dto_with_groups(ctx, row).await?);
    }
    Ok(nodes)
}

async fn workspace_logo(
    ctx: &OperationContext<'_>,
    logo_file_id: Option<Uuid>,
    workspace_id: Uuid,
) -> Result<String, GraphQlError> {
    let Some(file_id) = logo_file_id else {
        return Ok(String::new());
    };
    let signer = FileUrlSigner::new(
        ctx.state.jwt.clone(),
        ctx.state.config.server_url.clone(),
        ctx.state.config.file_token_expires_in_secs,
    );
    signer
        .signed_url(file_id, workspace_id)
        .await
        .map_err(|error| GraphQlError::from_auth_error(&error))
}

async fn can_read_invite_hash(
    ctx: &OperationContext<'_>,
    activation_status: &str,
) -> Result<bool, GraphQlError> {
    if matches!(activation_status, "PENDING_CREATION" | "ONGOING_CREATION") {
        return Ok(true);
    }
    let Some(auth) = ctx.auth else {
        return Ok(false);
    };
    let permissions =
        crate::permissions::current_user_workspace_permissions_for_auth(ctx.state, auth)
            .await
            .map_err(GraphQlError::from)?;
    Ok(permissions
        .as_ref()
        .and_then(|permissions| permissions.get("permissionFlags"))
        .and_then(Value::as_array)
        .is_some_and(|flags| {
            flags
                .iter()
                .any(|flag| flag.as_str() == Some("WORKSPACE_MEMBERS"))
        }))
}

pub(super) async fn current_workspace_dto(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let row: WorkspaceRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {WORKSPACE_SELECT} FROM core.workspace WHERE id = $1"
    )))
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("Workspace not found"))?;

    let members_count: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM core.\"userWorkspace\" WHERE \"workspaceId\" = $1 \
         AND \"deletedAt\" IS NULL",
    )
    .bind(ctx.workspace_id)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let applications = workspace_applications(ctx).await?;
    let custom_application = applications
        .iter()
        .find(|application| application.id == row.workspace_custom_application_id);
    let installed_applications = applications.iter().map(application_dto).collect::<Vec<_>>();

    let default_role = match row.default_role_id {
        Some(role_id) => {
            super::roles::role_node_by_id(&ctx.state.core_pool, ctx.workspace_id, role_id).await?
        }
        None => None,
    };

    let views = workspace_views(ctx).await?;
    let logo = workspace_logo(ctx, row.logo_file_id, row.id).await?;
    let invite_hash = if can_read_invite_hash(ctx, &row.activation_status).await? {
        row.invite_hash.clone()
    } else {
        None
    };
    let subdomain_url = format!("{}/", ctx.state.config.server_url);
    let custom_url = match (row.custom_domain.as_deref(), row.is_custom_domain_enabled) {
        (Some(domain), true) => json!(format!("https://{domain}")),
        _ => Value::Null,
    };

    let mut dto = serde_json::Map::new();
    dto.insert("__typename".to_string(), json!("Workspace"));
    dto.insert("id".to_string(), json!(row.id.to_string()));
    dto.insert("displayName".to_string(), json!(row.display_name));
    dto.insert("logo".to_string(), json!(logo));
    dto.insert(
        "logoFileId".to_string(),
        json!(row.logo_file_id.map(|id| id.to_string())),
    );
    dto.insert("inviteHash".to_string(), json!(invite_hash));
    dto.insert(
        "deletedAt".to_string(),
        json!(row.deleted_at.map(format_timestamp)),
    );
    dto.insert(
        "createdAt".to_string(),
        json!(format_timestamp(row.created_at)),
    );
    dto.insert(
        "updatedAt".to_string(),
        json!(format_timestamp(row.updated_at)),
    );
    dto.insert(
        "allowImpersonation".to_string(),
        json!(row.allow_impersonation),
    );
    dto.insert(
        "isPublicInviteLinkEnabled".to_string(),
        json!(row.is_public_invite_link_enabled),
    );
    dto.insert(
        "isCampaignClickTrackingEnabled".to_string(),
        json!(row.is_campaign_click_tracking_enabled),
    );
    dto.insert(
        "isCampaignOpenTrackingEnabled".to_string(),
        json!(row.is_campaign_open_tracking_enabled),
    );
    dto.insert(
        "workspaceDiscoverability".to_string(),
        json!(row.workspace_discoverability),
    );
    dto.insert(
        "trashRetentionDays".to_string(),
        json!(row.trash_retention_days),
    );
    dto.insert(
        "eventLogRetentionDays".to_string(),
        json!(row.event_log_retention_days),
    );
    dto.insert("workspaceMembersCount".to_string(), json!(members_count.0));
    dto.insert("activationStatus".to_string(), json!(row.activation_status));
    dto.insert("views".to_string(), json!(views));
    dto.insert("viewFields".to_string(), Value::Null);
    dto.insert("viewFilters".to_string(), Value::Null);
    dto.insert("viewFilterGroups".to_string(), Value::Null);
    dto.insert("viewGroups".to_string(), Value::Null);
    dto.insert("viewSorts".to_string(), Value::Null);
    dto.insert("metadataVersion".to_string(), json!(row.metadata_version));
    dto.insert("databaseSchema".to_string(), json!(row.database_schema));
    dto.insert("subdomain".to_string(), json!(row.subdomain));
    dto.insert("customDomain".to_string(), json!(row.custom_domain));
    dto.insert(
        "isGoogleAuthEnabled".to_string(),
        json!(row.is_google_auth_enabled && crate::auth::sso::config::is_google_auth_enabled()),
    );
    dto.insert(
        "isGoogleAuthBypassEnabled".to_string(),
        json!(row.is_google_auth_bypass_enabled),
    );
    dto.insert(
        "isTwoFactorAuthenticationEnforced".to_string(),
        json!(row.is_two_factor_authentication_enforced),
    );
    dto.insert(
        "isPasswordAuthEnabled".to_string(),
        json!(row.is_password_auth_enabled),
    );
    dto.insert(
        "isPasswordAuthBypassEnabled".to_string(),
        json!(row.is_password_auth_bypass_enabled),
    );
    dto.insert(
        "isMicrosoftAuthEnabled".to_string(),
        json!(
            row.is_microsoft_auth_enabled && crate::auth::sso::config::is_microsoft_auth_enabled()
        ),
    );
    dto.insert(
        "isMicrosoftAuthBypassEnabled".to_string(),
        json!(row.is_microsoft_auth_bypass_enabled),
    );
    dto.insert(
        "isCustomDomainEnabled".to_string(),
        json!(row.is_custom_domain_enabled),
    );
    dto.insert(
        "isInternalMessagesImportEnabled".to_string(),
        json!(row.is_internal_messages_import_enabled),
    );
    dto.insert(
        "allowedEmbeddingOrigins".to_string(),
        json!(row.allowed_embedding_origins),
    );
    dto.insert(
        "iframeMediaPermissions".to_string(),
        json!(row.iframe_media_permissions),
    );
    dto.insert(
        "editableProfileFields".to_string(),
        json!(row.editable_profile_fields),
    );
    dto.insert("defaultRole".to_string(), json!(default_role));
    dto.insert("aiChatModelTier".to_string(), json!(row.ai_chat_model_tier));
    dto.insert(
        "aiAgentModelTier".to_string(),
        json!(row.ai_agent_model_tier),
    );
    dto.insert(
        "isAutoModelSelectionEnabled".to_string(),
        json!(row.is_auto_model_selection_enabled),
    );
    dto.insert(
        "aiModelIdByTier".to_string(),
        json!(row.ai_model_id_by_tier),
    );
    dto.insert(
        "aiEvaluationModelId".to_string(),
        json!(row.ai_evaluation_model_id),
    );
    dto.insert(
        "aiChatDirectMessageAssistantMode".to_string(),
        json!(row.ai_chat_direct_message_assistant_mode),
    );
    dto.insert(
        "aiChatInboxAssistantMode".to_string(),
        json!(row.ai_chat_inbox_assistant_mode),
    );
    dto.insert(
        "aiChatAssistantProfile".to_string(),
        json!(row.ai_chat_assistant_profile),
    );
    dto.insert(
        "aiAdditionalInstructions".to_string(),
        json!(row.ai_additional_instructions),
    );
    dto.insert(
        "workspaceCustomApplication".to_string(),
        json!(custom_application.map(application_dto)),
    );
    dto.insert("featureFlags".to_string(), json!([]));
    dto.insert(
        "isInternalImportEnabled".to_string(),
        json!(row.is_internal_import_enabled),
    );
    dto.insert("aiDataPolicy".to_string(), Value::Null);
    dto.insert("billingSubscriptions".to_string(), json!([]));
    dto.insert(
        "installedApplications".to_string(),
        json!(installed_applications),
    );
    dto.insert("currentBillingSubscription".to_string(), Value::Null);
    dto.insert("isTrialAvailable".to_string(), json!(false));
    dto.insert("billingCustomer".to_string(), Value::Null);
    dto.insert(
        "billingEntitlements".to_string(),
        json!(BILLING_ENTITLEMENTS
            .iter()
            .map(|(key, value)| json!({
                "__typename": "BillingEntitlement",
                "key": key,
                "value": value,
            }))
            .collect::<Vec<_>>()),
    );
    dto.insert("hasValidSignedEnterpriseKey".to_string(), json!(false));
    dto.insert("hasValidEnterpriseValidityToken".to_string(), json!(false));
    dto.insert(
        "workspaceUrls".to_string(),
        json!({
            "__typename": "WorkspaceUrls",
            "customUrl": custom_url,
            "subdomainUrl": subdomain_url,
        }),
    );
    dto.insert(
        "workspaceCustomApplicationId".to_string(),
        json!(row.workspace_custom_application_id.to_string()),
    );

    Ok(Value::Object(dto))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::graphql::FieldSelection;
    use super::super::graphql::OperationKind;
    use super::super::selection::validate;

    fn field(name: &str, selection: Vec<FieldSelection>) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 9,
            arguments: Vec::new(),
            selection,
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    fn current_user(current_workspace: Vec<FieldSelection>) -> FieldSelection {
        field(
            "currentUser",
            vec![field("currentWorkspace", current_workspace)],
        )
    }

    #[test]
    fn the_current_workspace_selection_accepts_the_reference_fields() {
        let outcome = validate(
            &current_user(vec![
                field("id", Vec::new()),
                field("displayName", Vec::new()),
                field("workspaceMembersCount", Vec::new()),
                field("workspaceDiscoverability", Vec::new()),
                field("createdAt", Vec::new()),
                field("workspaceUrls", vec![field("subdomainUrl", Vec::new())]),
                field("defaultRole", vec![field("label", Vec::new())]),
                field(
                    "billingEntitlements",
                    vec![field("key", Vec::new()), field("value", Vec::new())],
                ),
            ]),
            OperationKind::Query,
            "",
            &json!({}),
            &[],
        );

        assert!(
            outcome.errors.is_empty(),
            "the reference selection is accepted: {:?}",
            outcome.errors
        );
    }

    #[test]
    fn the_current_workspace_selection_rejects_what_the_reference_rejects() {
        let outcome = validate(
            &current_user(vec![field("bogusZzz", Vec::new())]),
            OperationKind::Query,
            "",
            &json!({}),
            &[],
        );

        assert_eq!(outcome.errors.len(), 1);
        assert_eq!(
            outcome.errors[0].message,
            "Cannot query field \"bogusZzz\" on type \"Workspace\"."
        );

        let outcome = validate(
            &current_user(vec![field(
                "workspaceDiscoverability",
                vec![field("x", Vec::new())],
            )]),
            OperationKind::Query,
            "",
            &json!({}),
            &[],
        );

        assert_eq!(outcome.errors.len(), 1);
        assert_eq!(
            outcome.errors[0].message,
            "Field \"workspaceDiscoverability\" must not have a selection since type \
             \"WorkspaceDiscoverability!\" has no subfields."
        );
    }
}
