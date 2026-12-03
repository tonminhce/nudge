use serde_json::json;
use serde_json::Value;
use sqlx::FromRow;
use sqlx::PgPool;
use uuid::Uuid;

use super::errors::GraphQlError;
use super::service::assert_permission_flag;
use super::service::format_timestamp;
use super::service::load_flat_maps;
use super::service::OperationContext;

const TRACKED_COLLECTIONS: &[&str] = &[
    "objectMetadata",
    "fieldMetadata",
    "view",
    "viewField",
    "frontComponent",
    "logicFunction",
    "commandMenuItem",
    "navigationMenuItem",
    "pageLayout",
    "pageLayoutTab",
    "pageLayoutWidget",
    "role",
];

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    match ctx.selection.name.as_str() {
        "minimalMetadata" if ctx.is_query => minimal_metadata(ctx).await,
        "findManyApplications" if ctx.is_query => find_many_applications(ctx).await,
        "frontComponents" if ctx.is_query => front_components(ctx).await,
        "findManyLogicFunctions" if ctx.is_query => find_many_logic_functions(ctx).await,
        "myConnectedAccounts" if ctx.is_query => my_connected_accounts(ctx).await,
        "currentUserSessions" if ctx.is_query => current_user_sessions(ctx).await,
        _ => Err(GraphQlError::validation(format!(
            "Cannot query field \"{}\" on type.",
            ctx.selection.name
        ))),
    }
}

#[derive(Debug, FromRow)]
struct ViewSummaryRow {
    id: Uuid,
    view_type: String,
    key: Option<String>,
    object_metadata_id: Option<Uuid>,
}

#[derive(Debug, FromRow)]
struct ApplicationRow {
    id: Uuid,
    universal_identifier: Uuid,
    name: String,
    description: Option<String>,
    version: Option<String>,
    source_type: Option<String>,
    application_registration_id: Option<Uuid>,
    requested_role_id: Option<Uuid>,
    logo_file_id: Option<Uuid>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, FromRow)]
struct ApplicationRegistrationRow {
    id: Uuid,
    latest_available_version: Option<String>,
    source_type: Option<String>,
}

#[derive(Debug, FromRow)]
struct FrontComponentRow {
    id: Uuid,
    universal_identifier: Uuid,
    application_id: Option<Uuid>,
    name: String,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
    description: Option<String>,
    source_component_path: Option<String>,
    built_component_path: Option<String>,
    component_name: Option<String>,
    built_component_checksum: Option<String>,
    is_headless: bool,
    uses_sdk_client: bool,
    widget_availability: Option<Value>,
}

#[derive(Debug, FromRow)]
struct LogicFunctionRow {
    id: Uuid,
    universal_identifier: Uuid,
    application_id: Option<Uuid>,
    name: String,
    description: Option<String>,
    runtime: Option<String>,
    timeout_seconds: Option<i32>,
    execution_mode: Option<String>,
    source_handler_path: Option<String>,
    handler_name: Option<String>,
    cron_trigger_settings: Option<Value>,
    database_event_trigger_settings: Option<Value>,
    http_route_trigger_settings: Option<Value>,
    tool_trigger_settings: Option<Value>,
    workflow_action_trigger_settings: Option<Value>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, FromRow)]
struct ConnectedAccountRow {
    id: Uuid,
    handle: Option<String>,
    provider: Option<String>,
    auth_failed_at: Option<chrono::DateTime<chrono::Utc>>,
    auth_failed_reason: Option<String>,
    archived_at: Option<chrono::DateTime<chrono::Utc>>,
    scopes: Option<Vec<String>>,
    handle_aliases: Option<Vec<String>>,
    last_signed_in_at: Option<chrono::DateTime<chrono::Utc>>,
    user_workspace_id: Option<Uuid>,
    connection_provider_id: Option<Uuid>,
    application_id: Option<Uuid>,
    name: Option<String>,
    last_credentials_refreshed_at: Option<chrono::DateTime<chrono::Utc>>,
    connection_parameters: Option<Value>,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, FromRow)]
struct UserSessionRow {
    id: Uuid,
    workspace_id: Option<Uuid>,
    auth_provider: String,
    is_impersonating: bool,
    user_agent: Option<String>,
    ip_address: Option<String>,
    country: Option<String>,
    region: Option<String>,
    city: Option<String>,
    created_at: chrono::DateTime<chrono::Utc>,
    last_active_at: chrono::DateTime<chrono::Utc>,
    expires_at: chrono::DateTime<chrono::Utc>,
}

async fn current_user_sessions(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    let user_id = auth
        .user_id
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    let rows: Vec<UserSessionRow> = sqlx::query_as(sqlx::AssertSqlSafe(
        "SELECT id, \"workspaceId\" AS workspace_id, \"authProvider\" AS auth_provider, \
         \"isImpersonating\" AS is_impersonating, \"userAgent\" AS user_agent, \
         \"ipAddress\" AS ip_address, country, region, city, \
         \"createdAt\" AS created_at, \"lastActiveAt\" AS last_active_at, \
         \"expiresAt\" AS expires_at \
         FROM core.\"userSession\" \
         WHERE \"userId\" = $1 AND \"workspaceId\" = $2 AND \"revokedAt\" IS NULL \
         ORDER BY \"lastActiveAt\" DESC, id",
    ))
    .bind(user_id)
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(Value::Array(
        rows.iter()
            .enumerate()
            .map(|(index, row)| {
                json!({
                    "__typename": "UserSession",
                    "id": row.id.to_string(),
                    "workspaceId": row.workspace_id.map(|id| id.to_string()),
                    "authProvider": row.auth_provider,
                    "isImpersonating": row.is_impersonating,
                    "userAgent": row.user_agent,
                    "ipAddress": row.ip_address,
                    "country": row.country,
                    "region": row.region,
                    "city": row.city,
                    "createdAt": format_timestamp(row.created_at),
                    "lastActiveAt": format_timestamp(row.last_active_at),
                    "expiresAt": format_timestamp(row.expires_at),
                    "isCurrent": index == 0,
                })
            })
            .collect(),
    ))
}

async fn minimal_metadata(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;
    let object_metadata_items: Vec<Value> = maps
        .object_metadata_maps
        .by_universal_identifier
        .values()
        .map(|object| {
            json!({
                "__typename": "MinimalObjectMetadata",
                "id": object.id.to_string(),
                "nameSingular": object.name_singular,
                "namePlural": object.name_plural,
                "labelSingular": object.label_singular,
                "labelPlural": object.label_plural,
                "icon": object.icon,
                "color": object.color,
                "isActive": object.is_active,
                "isSystem": object.is_system,
                "isRemote": object.is_remote,
            })
        })
        .collect();

    let views: Vec<Value> = sqlx::query_as::<_, ViewSummaryRow>(sqlx::AssertSqlSafe(
        "SELECT id, type::text AS view_type, key::text AS key, \
         \"objectMetadataId\" AS object_metadata_id \
         FROM core.\"view\" WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL \
         ORDER BY \"createdAt\", id",
    ))
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .iter()
    .map(|view| {
        json!({
            "__typename": "MinimalView",
            "id": view.id.to_string(),
            "type": view.view_type,
            "key": view.key,
            "objectMetadataId": view.object_metadata_id.map(|id| id.to_string()),
        })
    })
    .collect();

    let collection_hashes = super::events::current_collection_hashes(
        &ctx.state.redis,
        ctx.workspace_id,
        TRACKED_COLLECTIONS,
    )
    .await;

    Ok(json!({
        "__typename": "MinimalMetadata",
        "objectMetadataItems": object_metadata_items,
        "views": views,
        "collectionHashes": collection_hashes,
    }))
}

async fn find_many_applications(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "APPLICATIONS").await?;
    let rows: Vec<ApplicationRow> = sqlx::query_as(sqlx::AssertSqlSafe(
        "SELECT id, \"universalIdentifier\" AS universal_identifier, name, description, \
         version, \"sourceType\"::text AS source_type, \
         \"applicationRegistrationId\" AS application_registration_id, \
         \"requestedRoleId\" AS requested_role_id, \"logoFileId\" AS logo_file_id, \
         \"createdAt\" AS created_at, \"updatedAt\" AS updated_at \
         FROM core.application WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL \
         ORDER BY \"createdAt\", id",
    ))
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let mut nodes = Vec::with_capacity(rows.len());
    for row in &rows {
        let registration = match row.application_registration_id {
            Some(registration_id) => {
                sqlx::query_as::<_, ApplicationRegistrationRow>(sqlx::AssertSqlSafe(
                    "SELECT id, \"latestAvailableVersion\" AS latest_available_version, \
                     \"sourceType\"::text AS source_type FROM core.\"applicationRegistration\" \
                     WHERE id = $1",
                ))
                .bind(registration_id)
                .fetch_optional(&ctx.state.core_pool)
                .await
                .map_err(|error| GraphQlError::internal(error.to_string()))?
                .map(|registration| {
                    json!({
                        "id": registration.id.to_string(),
                        "latestAvailableVersion": registration.latest_available_version,
                        "sourceType": registration.source_type,
                    })
                })
            }
            None => None,
        };
        nodes.push(json!({
            "__typename": "Application",
            "id": row.id.to_string(),
            "universalIdentifier": row.universal_identifier.to_string(),
            "name": row.name,
            "description": row.description,
            "logoUrl": Value::Null,
            "version": row.version,
            "sourceType": row.source_type,
            "applicationRegistrationId": row.application_registration_id.map(|id| id.to_string()),
            "applicationRegistration": registration,
            "requestedRoleId": row.requested_role_id.map(|id| id.to_string()),
            "grantRoleId": Value::Null,
            "logoFileId": row.logo_file_id.map(|id| id.to_string()),
            "createdAt": format_timestamp(row.created_at),
            "updatedAt": format_timestamp(row.updated_at),
        }));
    }
    Ok(Value::Array(nodes))
}

async fn front_components(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let rows: Vec<FrontComponentRow> = sqlx::query_as(sqlx::AssertSqlSafe(
        "SELECT id, \"universalIdentifier\" AS universal_identifier, \
         \"applicationId\" AS application_id, name, \"createdAt\" AS created_at, \
         \"updatedAt\" AS updated_at, description, \"sourceComponentPath\" AS source_component_path, \
         \"builtComponentPath\" AS built_component_path, \"componentName\" AS component_name, \
         \"builtComponentChecksum\" AS built_component_checksum, \
         \"isHeadless\" AS is_headless, \"usesSdkClient\" AS uses_sdk_client, \
         \"widgetAvailability\" AS widget_availability \
         FROM core.\"frontComponent\" WHERE \"workspaceId\" = $1 ORDER BY \"createdAt\", id",
    ))
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(Value::Array(
        rows.iter()
            .map(|row| {
                json!({
                    "__typename": "FrontComponent",
                    "id": row.id.to_string(),
                    "universalIdentifier": row.universal_identifier.to_string(),
                    "applicationId": row.application_id.map(|id| id.to_string()),
                    "name": row.name,
                    "createdAt": format_timestamp(row.created_at),
                    "updatedAt": format_timestamp(row.updated_at),
                    "description": row.description,
                    "sourceComponentPath": row.source_component_path,
                    "builtComponentPath": row.built_component_path,
                    "componentName": row.component_name,
                    "builtComponentChecksum": row.built_component_checksum,
                    "isHeadless": row.is_headless,
                    "usesSdkClient": row.uses_sdk_client,
                    "widgetAvailability": row.widget_availability,
                    "frontComponentSharedDependenciesChecksum": Value::Null,
                })
            })
            .collect(),
    ))
}

async fn find_many_logic_functions(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let rows: Vec<LogicFunctionRow> = sqlx::query_as(sqlx::AssertSqlSafe(
        "SELECT id, \"universalIdentifier\" AS universal_identifier, \
         \"applicationId\" AS application_id, name, description, runtime, \
         \"timeoutSeconds\" AS timeout_seconds, \"executionMode\"::text AS execution_mode, \
         \"sourceHandlerPath\" AS source_handler_path, \"handlerName\" AS handler_name, \
         \"cronTriggerSettings\" AS cron_trigger_settings, \
         \"databaseEventTriggerSettings\" AS database_event_trigger_settings, \
         \"httpRouteTriggerSettings\" AS http_route_trigger_settings, \
         \"toolTriggerSettings\" AS tool_trigger_settings, \
         \"workflowActionTriggerSettings\" AS workflow_action_trigger_settings, \
         \"createdAt\" AS created_at, \"updatedAt\" AS updated_at \
         FROM core.\"logicFunction\" WHERE \"workspaceId\" = $1 AND \"deletedAt\" IS NULL \
         ORDER BY \"createdAt\", id",
    ))
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(Value::Array(
        rows.iter()
            .map(|row| {
                json!({
                    "__typename": "LogicFunction",
                    "id": row.id.to_string(),
                    "universalIdentifier": row.universal_identifier.to_string(),
                    "applicationId": row.application_id.map(|id| id.to_string()),
                    "name": row.name,
                    "description": row.description,
                    "runtime": row.runtime,
                    "timeoutSeconds": row.timeout_seconds,
                    "executionMode": row.execution_mode,
                    "sourceHandlerPath": row.source_handler_path,
                    "handlerName": row.handler_name,
                    "cronTriggerSettings": row.cron_trigger_settings,
                    "databaseEventTriggerSettings": row.database_event_trigger_settings,
                    "httpRouteTriggerSettings": row.http_route_trigger_settings,
                    "toolTriggerSettings": row.tool_trigger_settings,
                    "workflowActionTriggerSettings": row.workflow_action_trigger_settings,
                    "createdAt": format_timestamp(row.created_at),
                    "updatedAt": format_timestamp(row.updated_at),
                })
            })
            .collect(),
    ))
}

async fn my_connected_accounts(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    let caller_workspace_id = auth.user_workspace_id;
    let rows: Vec<ConnectedAccountRow> = sqlx::query_as(sqlx::AssertSqlSafe(
        "SELECT id, handle, provider, \"authFailedAt\" AS auth_failed_at, \
         \"authFailedReason\" AS auth_failed_reason, \"archivedAt\" AS archived_at, \
         scopes, \"handleAliases\" AS handle_aliases, \
         \"lastSignedInAt\" AS last_signed_in_at, \
         \"userWorkspaceId\" AS user_workspace_id, \
         \"connectionProviderId\" AS connection_provider_id, \
         \"applicationId\" AS application_id, name, \
         \"lastCredentialsRefreshedAt\" AS last_credentials_refreshed_at, \
         \"connectionParameters\" AS connection_parameters, \
         \"createdAt\" AS created_at, \"updatedAt\" AS updated_at \
         FROM core.\"connectedAccount\" WHERE \"workspaceId\" = $1 \
         AND (\"userWorkspaceId\" = $2 OR \"archivedAt\" IS NULL) \
         ORDER BY CASE WHEN \"userWorkspaceId\" = $2 THEN 0 ELSE 1 END, \"createdAt\", id",
    ))
    .bind(ctx.workspace_id)
    .bind(caller_workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(Value::Array(
        rows.iter()
            .map(|row| {
                let scope = match caller_workspace_id {
                    Some(caller) if row.user_workspace_id == Some(caller) => "USER",
                    _ => "WORKSPACE",
                };
                json!({
                    "__typename": "ConnectedAccountPublicDTO",
                    "id": row.id.to_string(),
                    "handle": row.handle,
                    "provider": row.provider,
                    "scope": scope,
                    "visibility": scope,
                    "userWorkspaceId": row.user_workspace_id.map(|id| id.to_string()),
                    "createdAt": format_timestamp(row.created_at),
                    "updatedAt": format_timestamp(row.updated_at),
                    "name": row.name,
                    "applicationId": row.application_id.map(|id| id.to_string()),
                    "connectionProviderId": row.connection_provider_id.map(|id| id.to_string()),
                    "archivedAt": row.archived_at.map(format_timestamp),
                    "authFailedAt": row.auth_failed_at.map(format_timestamp),
                    "authFailedReason": row.auth_failed_reason,
                    "lastCredentialsRefreshedAt": row.last_credentials_refreshed_at.map(format_timestamp),
                    "lastSignedInAt": row.last_signed_in_at.map(format_timestamp),
                    "handleAliases": row.handle_aliases.clone().unwrap_or_default(),
                    "scopes": row.scopes.clone().unwrap_or_default(),
                    "connectionParameters": row.connection_parameters.clone(),
                })
            })
            .collect(),
    ))
}

pub async fn workspace_id_from_origin(pool: &PgPool, origin: &str) -> Result<Uuid, GraphQlError> {
    let (subdomain, custom_domain) = super::handlers::workspace_labels_from_origin(origin);
    let row: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.workspace \
         WHERE (subdomain = $1 AND $1 IS NOT NULL) OR (\"customDomain\" = $2 AND $2 IS NOT NULL) \
         LIMIT 1",
    )
    .bind(&subdomain)
    .bind(&custom_domain)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    row.map(|(workspace_id,)| workspace_id)
        .ok_or_else(|| GraphQlError::not_found("Workspace not found"))
}

#[cfg(test)]
mod collection_tests {
    use super::*;
    use crate::metadata::api::test_support::fixture;
    use crate::metadata::api::test_support::run;
    use crate::metadata::api::test_support::Fixture;

    async fn seed_collections(fx: &Fixture) -> (Uuid, Uuid) {
        let application_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.application \
             (id, \"universalIdentifier\", name, description, version, \"sourceType\", \
              \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $1, 'Seed App', 'Seeded', '1.0.0', 'LOCAL', '', $2)",
        )
        .bind(application_id)
        .bind(fx.workspace_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert application");

        let front_component_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"frontComponent\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", name, \
              \"sourceComponentPath\", \"builtComponentPath\", \"componentName\", \
              \"builtComponentChecksum\", \"isHeadless\") \
             VALUES ($1, $1, $2, $3, 'Seed Front', 'seed.tsx', 'seed.js', 'SeedFront', \
              'checksum', false)",
        )
        .bind(front_component_id)
        .bind(application_id)
        .bind(fx.workspace_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert front component");

        let logic_function_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"logicFunction\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", name, \
              \"sourceHandlerPath\", \"handlerName\", \"builtHandlerPath\", \"executionMode\") \
             VALUES ($1, $1, $2, $3, 'Seed Logic', 'seed.ts', 'seedHandler', 'seed.js', 'PREBUILT')",
        )
        .bind(logic_function_id)
        .bind(application_id)
        .bind(fx.workspace_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert logic function");

        let connected_account_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"connectedAccount\" \
             (id, handle, provider, \"userWorkspaceId\", \"workspaceId\", scope) \
             VALUES ($1, 'seed@imap', 'IMAP', $2, $3, 'USER')",
        )
        .bind(connected_account_id)
        .bind(fx.auth.user_workspace_id.unwrap())
        .bind(fx.workspace_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert connected account");

        (application_id, connected_account_id)
    }

    #[tokio::test]
    async fn collection_roots_match_the_reference_selection_shape() {
        let Some(fx) = fixture().await else {
            return;
        };
        seed_collections(&fx).await;

        let (data, codes) = run(
            &fx,
            "query { minimalMetadata { objectMetadataItems { id nameSingular namePlural labelSingular labelPlural icon color isActive isSystem isRemote } views { id type key objectMetadataId } collectionHashes { collectionName hash } } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let items = data["minimalMetadata"]["objectMetadataItems"]
            .as_array()
            .unwrap();
        assert!(!items.is_empty());
        let company = items
            .iter()
            .find(|item| item["nameSingular"] == "company")
            .expect("company object metadata item");
        assert!(company["id"].is_string());
        assert!(company["isActive"].is_boolean());
        assert!(data["minimalMetadata"]["views"].is_array());
        assert!(data["minimalMetadata"]["collectionHashes"].is_array());

        let (data, codes) = run(
            &fx,
            "query { findManyApplications { id name description logoUrl version universalIdentifier applicationRegistrationId requestedRoleId grantRoleId } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let applications = data["findManyApplications"].as_array().unwrap();
        assert!(applications
            .iter()
            .any(|application| application["name"] == "Seed App"));

        let (data, codes) = run(
            &fx,
            "query { frontComponents { id name applicationId isHeadless usesSdkClient widgetAvailability } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert!(data["frontComponents"]
            .as_array()
            .unwrap()
            .iter()
            .any(|component| component["name"] == "Seed Front"));

        let (data, codes) = run(
            &fx,
            "query { findManyLogicFunctions { id name description runtime timeoutSeconds executionMode sourceHandlerPath handlerName applicationId universalIdentifier } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert!(data["findManyLogicFunctions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|function| function["name"] == "Seed Logic"));

        let (data, codes) = run(
            &fx,
            "query { myConnectedAccounts { id handle provider scope userWorkspaceId name connectionParameters } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let accounts = data["myConnectedAccounts"].as_array().unwrap();
        assert!(accounts
            .iter()
            .any(|account| account["handle"] == "seed@imap"));
        assert!(accounts
            .iter()
            .all(|account| account["accessToken"] == Value::Null));
    }

    #[tokio::test]
    async fn public_auth_and_analytics_roots_answer_the_reference_shape() {
        let Some(fx) = fixture().await else {
            return;
        };

        let (data, codes) = run(
            &fx,
            "query($email: String!) { checkUserExists(email: $email) { exists availableWorkspacesCount isEmailVerified } }",
            json!({ "email": fx.email }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["checkUserExists"]["exists"], true);
        assert_eq!(data["checkUserExists"]["availableWorkspacesCount"], 1);
        assert_eq!(data["checkUserExists"]["isEmailVerified"], true);

        let (data, codes) = run(
            &fx,
            "query($email: String!) { checkUserExists(email: $email) { exists availableWorkspacesCount isEmailVerified } }",
            json!({ "email": "missing@example.test" }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["checkUserExists"]["exists"], false);
        assert_eq!(data["checkUserExists"]["availableWorkspacesCount"], 0);

        let (data, codes) = run(
            &fx,
            "mutation($type: AnalyticsType!) { trackAnalytics(type: $type, name: \"Sign in\") { success } }",
            json!({ "type": "PAGEVIEW" }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["trackAnalytics"]["success"], true);

        let (_, codes) = run(
            &fx,
            "mutation($type: AnalyticsType!) { trackAnalytics(type: $type) { success } }",
            json!({ "type": "NOPE" }),
        )
        .await;
        assert_eq!(codes, vec!["BAD_USER_INPUT".to_string()]);

        let (data, codes) = run(
            &fx,
            "mutation { trackAnalytics(type: TRACK, event: \"record-drawer-opened\") { success } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["trackAnalytics"]["success"], true);

        let (_, codes) = run(
            &fx,
            "mutation { trackAnalytics(type: TRACK, name: \"drawer\") { success } }",
            json!({}),
        )
        .await;
        assert_eq!(codes, vec!["BAD_USER_INPUT".to_string()]);

        let (_, codes) = run(
            &fx,
            "mutation { trackAnalytics(type: PAGEVIEW, name: \"\") { success } }",
            json!({}),
        )
        .await;
        assert_eq!(codes, vec!["BAD_USER_INPUT".to_string()]);

        let (_, codes) = run(
            &fx,
            "mutation($email: String!, $password: String!, $origin: String!) { getLoginTokenFromCredentials(email: $email, password: $password, origin: $origin) { loginToken { token expiresAt } } }",
            json!({ "email": fx.email, "password": "wrong-password", "origin": fx.origin }),
        )
        .await;
        assert_eq!(codes, vec!["FORBIDDEN".to_string()]);

        let (data, codes) = run(
            &fx,
            "mutation($email: String!, $password: String!, $origin: String!) { getLoginTokenFromCredentials(email: $email, password: $password, origin: $origin) { loginToken { token expiresAt } } }",
            json!({ "email": fx.email, "password": crate::metadata::api::test_support::FIXTURE_PASSWORD, "origin": fx.origin }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert!(data["getLoginTokenFromCredentials"]["loginToken"]["token"].is_string());
        assert!(data["getLoginTokenFromCredentials"]["loginToken"]["expiresAt"].is_string());

        let (_, codes) = run(
            &fx,
            "mutation($email: String!, $password: String!, $origin: String!) { getLoginTokenFromCredentials(email: $email, password: $password, origin: $origin) { loginToken { token expiresAt } } }",
            json!({ "email": "missing@example.test", "password": "wrong-password", "origin": fx.origin }),
        )
        .await;
        assert_eq!(codes, vec!["UNAUTHENTICATED".to_string()]);
    }

    #[tokio::test]
    async fn current_user_sessions_return_the_reference_user_session_shape() {
        let Some(fx) = fixture().await else {
            return;
        };
        let user_id = fx.auth.user_id.expect("fixture user");
        let now = chrono::Utc::now();

        async fn seed_session(
            pool: &sqlx::PgPool,
            owner: Uuid,
            workspace_id: Uuid,
            agent: &str,
            back: chrono::Duration,
            revoked: bool,
            now: chrono::DateTime<chrono::Utc>,
        ) {
            sqlx::query(
                "INSERT INTO core.\"userSession\" \
                 (id, \"tokenHash\", \"userId\", \"workspaceId\", \"authProvider\", \
                  \"isImpersonating\", \"userAgent\", \"ipAddress\", country, region, city, \
                  \"expiresAt\", \"lastActiveAt\", \"revokedAt\") \
                 VALUES ($1, $2, $3, $4, 'Password', false, $5, '10.0.0.1', \
                         'US', 'CA', 'SF', $6, $7, $8)",
            )
            .bind(Uuid::new_v4())
            .bind(format!("hash-{agent}-{}", Uuid::new_v4().simple()))
            .bind(owner)
            .bind(workspace_id)
            .bind(agent)
            .bind(now + chrono::Duration::days(1))
            .bind(now - back)
            .bind(if revoked {
                Some(now)
            } else {
                None::<chrono::DateTime<chrono::Utc>>
            })
            .execute(pool)
            .await
            .expect("insert session");
        }

        let pool = &fx.state.core_pool;
        seed_session(
            pool,
            user_id,
            fx.workspace_id,
            "UA-old",
            chrono::Duration::hours(2),
            false,
            now,
        )
        .await;
        seed_session(
            pool,
            user_id,
            fx.workspace_id,
            "UA-new",
            chrono::Duration::zero(),
            false,
            now,
        )
        .await;
        seed_session(
            pool,
            user_id,
            fx.workspace_id,
            "UA-gone",
            chrono::Duration::zero(),
            true,
            now,
        )
        .await;

        let other_user = Uuid::new_v4();
        sqlx::query("INSERT INTO core.user (id, email, \"passwordHash\", \"isEmailVerified\") VALUES ($1, $2, 'x', true)")
            .bind(other_user)
            .bind(format!("other-{}@example.test", other_user.simple()))
            .execute(pool)
            .await
            .expect("insert other user");
        seed_session(
            pool,
            other_user,
            fx.workspace_id,
            "UA-other",
            chrono::Duration::zero(),
            false,
            now,
        )
        .await;

        let (data, codes) = run(
            &fx,
            "query { currentUserSessions { __typename id isCurrent authProvider isImpersonating userAgent ipAddress country region city workspaceId createdAt lastActiveAt expiresAt } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let sessions = data["currentUserSessions"]
            .as_array()
            .expect("sessions array");
        assert_eq!(
            sessions.len(),
            2,
            "revoked and other-user rows are filtered out"
        );

        assert_eq!(sessions[0]["__typename"], "UserSession");
        assert_eq!(sessions[0]["userAgent"], "UA-new");
        assert_eq!(sessions[0]["isCurrent"], true);
        assert_eq!(sessions[1]["userAgent"], "UA-old");
        assert_eq!(sessions[1]["isCurrent"], false);
        assert_eq!(sessions[0]["authProvider"], "Password");
        assert_eq!(sessions[0]["isImpersonating"], false);
        assert_eq!(sessions[0]["country"], "US");
        assert_eq!(sessions[0]["workspaceId"], fx.workspace_id.to_string());
        assert!(sessions[0]["id"].is_string());
        assert!(sessions[0]["createdAt"].is_string());
        assert!(sessions[0]["expiresAt"].is_string());
    }
}

#[cfg(test)]
mod parity_capture {
    use super::*;
    use crate::metadata::api::test_support::fixture;
    use crate::metadata::api::test_support::run;
    use crate::metadata::api::test_support::Fixture;

    fn reference_operations() -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/backend/reference-people-operations.json");
        let raw = std::fs::read_to_string(&path).expect("reference operations file");
        serde_json::from_str(&raw).expect("reference operations json")
    }

    fn shape_of(value: &Value) -> Value {
        match value {
            Value::Object(map) => {
                let mut shape = serde_json::Map::new();
                for (key, child) in map {
                    shape.insert(key.clone(), shape_of(child));
                }
                Value::Object(shape)
            }
            Value::Array(items) => match items.first() {
                Some(first) => Value::Array(vec![shape_of(first)]),
                None => Value::Array(Vec::new()),
            },
            Value::String(_) => Value::String("string".to_string()),
            Value::Number(_) => Value::String("number".to_string()),
            Value::Bool(_) => Value::String("boolean".to_string()),
            Value::Null => Value::String("null".to_string()),
        }
    }

    fn nudge_endpoint(operation_name: &str) -> &'static str {
        match operation_name {
            "FindOneWorkspaceMember" => "/graphql (record entry, singular find-one root)",
            _ => "/metadata",
        }
    }

    fn local_variant(operation_name: &str, fx: &Fixture) -> Option<(Value, &'static str)> {
        match operation_name {
            "GetPublicWorkspaceDataByDomain" => Some((json!({ "origin": fx.origin }), "origin")),
            "GetLoginTokenFromCredentials" => Some((
                json!({
                    "email": fx.email,
                    "password": crate::metadata::api::test_support::FIXTURE_PASSWORD,
                    "origin": fx.origin,
                }),
                "email",
            )),
            _ => None,
        }
    }

    #[tokio::test]
    async fn reference_people_operations_answer_on_the_metadata_api() {
        let Some(fx) = fixture().await else {
            return;
        };
        let operations = reference_operations();
        let mut captured = Vec::new();
        for (name, operation) in operations["operations"].as_object().expect("operations") {
            let query = operation["query"].as_str().expect("query text").to_string();
            let variables = operation["variables"].clone();
            let (data, codes) = run(&fx, &query, variables.clone()).await;
            let mut entry = json!({
                "operationName": name,
                "referenceEndpoint": operation["endpoint"],
                "nudgeEndpoint": nudge_endpoint(name),
                "query": query,
                "variables": variables,
                "responseShape": shape_of(&data),
                "errorCodes": codes,
            });
            if let Some(local) = local_variant(name, &fx) {
                let (local_variables, _) = local;
                let (local_data, local_codes) = run(&fx, &query, local_variables.clone()).await;
                entry["localVariant"] = json!({
                    "variables": local_variables,
                    "responseShape": shape_of(&local_data),
                    "errorCodes": local_codes,
                });
            }
            captured.push(entry);
        }
        let captured = json!({
            "source": "nudge metadata api (in-process dispatch)",
            "referenceOperations": operations["referenceVersion"],
            "operations": captured,
        });
        let Some(directory) = std::env::var_os("NUDGE_BACKEND_SURFACE_CAPTURE_DIR") else {
            return;
        };
        let directory = std::path::PathBuf::from(directory);
        std::fs::create_dir_all(&directory).expect("capture directory");
        let path = directory.join("after-people-operations.json");
        std::fs::write(
            &path,
            serde_json::to_string_pretty(&captured).expect("capture json"),
        )
        .expect("write capture");
        assert!(path.exists());
    }

    #[test]
    fn every_ported_root_is_routed_by_the_metadata_api() {
        for root in [
            "minimalMetadata",
            "findManyApplications",
            "frontComponents",
            "findManyLogicFunctions",
            "myConnectedAccounts",
            "checkUserExists",
            "getLoginTokenFromCredentials",
            "trackAnalytics",
            "getPageLayouts",
            "getPageLayout",
            "getPageLayoutTabs",
            "getPageLayoutTab",
            "getPageLayoutWidgets",
            "getPageLayoutWidget",
            "updatePageLayout",
            "updatePageLayoutTab",
            "updatePageLayoutWidget",
            "updatePageLayoutWithTabsAndWidgets",
            "createPageLayout",
            "createPageLayoutTab",
            "createPageLayoutWidget",
            "destroyPageLayout",
            "destroyPageLayoutTab",
            "destroyPageLayoutWidget",
            "commandMenuItems",
            "commandMenuItem",
            "createCommandMenuItem",
            "updateCommandMenuItem",
            "deleteCommandMenuItem",
            "resetCommandMenuItem",
            "navigationMenuItems",
            "navigationMenuItem",
            "createNavigationMenuItem",
            "createManyNavigationMenuItems",
            "updateNavigationMenuItem",
            "updateManyNavigationMenuItems",
            "deleteNavigationMenuItem",
            "deleteManyNavigationMenuItems",
            "getRoles",
            "getRole",
            "getPermissionFlags",
            "accessGroupPropagationProgress",
            "createOneRole",
            "updateOneRole",
            "deleteOneRole",
            "updateWorkspaceMemberRole",
            "upsertObjectPermissions",
            "upsertFieldPermissions",
            "upsertPermissionFlags",
            "upsertRowLevelPermissionRules",
            "updateWorkspaceMemberSettings",
        ] {
            assert!(
                crate::metadata::api::is_metadata_root_field(root),
                "{root} must be a metadata root field"
            );
        }
        for root in [
            "checkUserExists",
            "getLoginTokenFromCredentials",
            "trackAnalytics",
            "getPublicWorkspaceDataByDomain",
            "getAuthTokensFromLoginToken",
        ] {
            assert!(
                crate::metadata::api::handlers::is_public_metadata_root_field(root),
                "{root} must be a public metadata root field"
            );
        }
    }
}

#[cfg(test)]
mod reference_root_tests {
    use super::*;
    use crate::metadata::api::test_support::fixture;
    use crate::metadata::api::test_support::run;
    use crate::metadata::api::test_support::Fixture;

    async fn seed_record_page_layout(fx: &Fixture, layout_type: &str) -> Uuid {
        let layout_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"pageLayout\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", name, type, \
              \"objectMetadataId\") \
             VALUES ($1, $1, $2, $3, 'Reference layout', $4::core.\"pageLayout_type_enum\", $5)",
        )
        .bind(layout_id)
        .bind(fx.application_id)
        .bind(fx.workspace_id)
        .bind(layout_type)
        .bind(fx.object_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert typed page layout");
        layout_id
    }

    #[tokio::test]
    async fn get_page_layouts_answers_both_reference_operations_by_page_layout_type() {
        let Some(fx) = fixture().await else {
            return;
        };
        seed_record_page_layout(&fx, "RECORD_PAGE").await;
        seed_record_page_layout(&fx, "RECORD_FORM").await;

        for (layout_type, operation_name) in [
            ("RECORD_PAGE", "FindAllRecordPageLayouts"),
            ("RECORD_FORM", "FindAllRecordFormPageLayouts"),
        ] {
            let (data, codes) = run(
                &fx,
                "query($pageLayoutType: PageLayoutType) { getPageLayouts(pageLayoutType: $pageLayoutType) { __typename id name type objectMetadataId tabs { __typename id title widgets { __typename id type } } } }",
                json!({ "pageLayoutType": layout_type }),
            )
            .await;
            assert!(codes.is_empty(), "{codes:?}");
            let layouts = data["getPageLayouts"].as_array().expect("layout array");
            assert!(
                layouts.iter().all(|layout| layout["type"] == layout_type),
                "{operation_name} only returns {layout_type} layouts"
            );
            assert!(!layouts.is_empty(), "{operation_name} returns layouts");
            assert_eq!(layouts[0]["__typename"], "PageLayout");
        }

        let (data, codes) = run(&fx, "query { getPageLayouts { id name type } }", json!({})).await;
        assert!(codes.is_empty(), "{codes:?}");
        let layouts = data["getPageLayouts"].as_array().expect("layout array");
        let seeded_types = layouts
            .iter()
            .filter(|layout| layout["name"] == "Reference layout")
            .map(|layout| layout["type"].clone())
            .collect::<Vec<_>>();
        assert_eq!(
            seeded_types,
            vec![json!("RECORD_PAGE"), json!("RECORD_FORM")]
        );
    }

    #[tokio::test]
    async fn page_layout_create_operations_return_the_reference_nodes() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (data, codes) = run(
            &fx,
            "mutation($input: CreatePageLayoutInput!){ createPageLayout(input:$input){ id name type objectMetadataId isFirstTabPinned universalIdentifier applicationId tabs{ id } } }",
            json!({ "input": { "name": "  My   Dashboard  ", "type": "DASHBOARD" } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["createPageLayout"]["name"], "My Dashboard");
        assert_eq!(data["createPageLayout"]["type"], "DASHBOARD");
        assert_eq!(data["createPageLayout"]["isFirstTabPinned"], true);
        assert_eq!(data["createPageLayout"]["objectMetadataId"], Value::Null);
        assert_eq!(data["createPageLayout"]["tabs"], json!([]));
        let layout_id = data["createPageLayout"]["id"].as_str().expect("layout id");
        assert_eq!(
            data["createPageLayout"]["universalIdentifier"].as_str(),
            Some(layout_id)
        );
        assert_ne!(
            data["createPageLayout"]["applicationId"],
            Value::Null,
            "the reference stamps the owning application"
        );

        let (data, codes) = run(
            &fx,
            "mutation($input: CreatePageLayoutTabInput!){ createPageLayoutTab(input:$input){ id title position layoutMode pageLayoutId isActive widgets{ id } universalIdentifier applicationId } }",
            json!({ "input": { "title": "  Tab   1 ", "pageLayoutId": layout_id } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let tab = &data["createPageLayoutTab"];
        assert_eq!(tab["title"], "Tab 1");
        assert_eq!(tab["position"], 0);
        assert_eq!(tab["layoutMode"], "GRID");
        assert_eq!(tab["isActive"], true);
        assert_eq!(tab["pageLayoutId"], layout_id);
        assert_eq!(tab["widgets"], json!([]));
        assert_eq!(tab["universalIdentifier"], tab["id"]);
        let tab_id = tab["id"].as_str().expect("tab id");

        let (data, codes) = run(
            &fx,
            "mutation($input: CreatePageLayoutWidgetInput!){ createPageLayoutWidget(input:$input){ id title type objectMetadataId position configuration isActive universalIdentifier pageLayoutTabId } }",
            json!({ "input": {
                "pageLayoutTabId": tab_id,
                "title": "  Pipeline   Graph ",
                "type": "GRAPH",
                "objectMetadataId": fx.object_id.to_string(),
                "position": { "layoutMode": "GRID", "row": 1, "column": 2, "rowSpan": 3, "columnSpan": 4 },
                "configuration": { "configurationType": "AGGREGATE_CHART", "maxDecimalScale": 2 }
            } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let widget = &data["createPageLayoutWidget"];
        assert_eq!(widget["title"], "Pipeline Graph");
        assert_eq!(widget["type"], "GRAPH");
        assert_eq!(widget["isActive"], true);
        assert_eq!(widget["pageLayoutTabId"], tab_id);
        assert_eq!(widget["universalIdentifier"], widget["id"]);
        assert_eq!(
            widget["position"],
            json!({ "__typename": "PageLayoutWidgetGridPosition", "layoutMode": "GRID",
                    "row": 1, "column": 2, "rowSpan": 3, "columnSpan": 4 })
        );
        assert_eq!(
            widget["configuration"],
            json!({ "configurationType": "AGGREGATE_CHART", "maxDecimalScale": 2 })
        );
        let widget_id = widget["id"].as_str().expect("widget id");

        let grid_position: String = sqlx::query_scalar(
            "SELECT \"gridPosition\"::text FROM core.\"pageLayoutWidget\" WHERE id = $1",
        )
        .bind(Uuid::parse_str(widget_id).expect("widget uuid"))
        .fetch_one(&fx.state.core_pool)
        .await
        .expect("stored grid position");
        assert_eq!(
            serde_json::from_str::<Value>(&grid_position).expect("grid position json"),
            json!({ "row": 1, "column": 2, "rowSpan": 3, "columnSpan": 4 })
        );

        let (data, codes) = run(
            &fx,
            "query($id: String!){ getPageLayout(id:$id){ id tabs{ id widgets{ id type } } } }",
            json!({ "id": layout_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(
            data["getPageLayout"]["tabs"][0]["widgets"][0]["type"],
            "GRAPH"
        );
    }

    #[tokio::test]
    async fn page_layout_destroy_operations_hard_delete_and_answer_true() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (data, codes) = run(
            &fx,
            "mutation($input: CreatePageLayoutInput!){ createPageLayout(input:$input){ id tabs{ id widgets{ id } } } }",
            json!({ "input": { "name": "Temporary", "type": "DASHBOARD", "objectMetadataId": fx.object_id.to_string() } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let layout_id = data["createPageLayout"]["id"].as_str().expect("layout id");

        let (data, codes) = run(
            &fx,
            "mutation($input: CreatePageLayoutTabInput!){ createPageLayoutTab(input:$input){ id widgets{ id } } }",
            json!({ "input": { "title": "Tab 1", "pageLayoutId": layout_id, "layoutMode": "VERTICAL_LIST" } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let tab_id = data["createPageLayoutTab"]["id"].as_str().expect("tab id");

        let (data, codes) = run(
            &fx,
            "mutation($input: CreatePageLayoutWidgetInput!){ createPageLayoutWidget(input:$input){ id } }",
            json!({ "input": {
                "pageLayoutTabId": tab_id,
                "title": "Notes",
                "type": "STANDALONE_RICH_TEXT",
                "configuration": { "configurationType": "STANDALONE_RICH_TEXT", "content": null }
            } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let widget_id = data["createPageLayoutWidget"]["id"]
            .as_str()
            .expect("widget id");

        let (data, codes) = run(
            &fx,
            "mutation($id: String!){ destroyPageLayoutWidget(id:$id) }",
            json!({ "id": widget_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["destroyPageLayoutWidget"], true);
        let (data, codes) = run(
            &fx,
            "mutation($id: String!){ destroyPageLayoutWidget(id:$id) }",
            json!({ "id": widget_id }),
        )
        .await;
        assert_eq!(codes, vec!["NOT_FOUND".to_string()], "{codes:?}");
        assert_eq!(data, Value::Null);

        let (data, codes) = run(
            &fx,
            "mutation($id: String!){ destroyPageLayoutTab(id:$id) }",
            json!({ "id": tab_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["destroyPageLayoutTab"], true);

        let (data, codes) = run(
            &fx,
            "mutation($id: String!){ destroyPageLayout(id:$id) }",
            json!({ "id": layout_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["destroyPageLayout"], true);
        for (root, id, partial_data) in [
            (
                "getPageLayout",
                layout_id,
                json!({ "getPageLayout": Value::Null }),
            ),
            ("getPageLayoutTab", tab_id, Value::Null),
            ("getPageLayoutWidget", widget_id, Value::Null),
        ] {
            let (data, codes) = run(
                &fx,
                &format!("query($id: String!){{ {root}(id:$id){{ id }} }}"),
                json!({ "id": id }),
            )
            .await;
            assert_eq!(codes, vec!["NOT_FOUND".to_string()], "{root}: {codes:?}");
            assert_eq!(data, partial_data, "{root} must be gone");
        }

        let rows: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM core.\"pageLayoutTab\" WHERE \"pageLayoutId\" = $1",
        )
        .bind(Uuid::parse_str(layout_id).expect("layout uuid"))
        .fetch_one(&fx.state.core_pool)
        .await
        .expect("cascade count");
        assert_eq!(rows, 0, "the reference deletes tabs with the layout");
    }

    #[tokio::test]
    async fn page_layout_create_operations_answer_the_reference_error_codes() {
        let Some(fx) = fixture().await else {
            return;
        };
        let missing_name = run(
            &fx,
            "mutation($input: CreatePageLayoutInput!){ createPageLayout(input:$input){ id } }",
            json!({ "input": { "name": "   " } }),
        )
        .await;
        assert_eq!(missing_name.1, vec!["BAD_USER_INPUT".to_string()]);

        let bad_layout_type = run(
            &fx,
            "mutation($input: CreatePageLayoutInput!){ createPageLayout(input:$input){ id } }",
            json!({ "input": { "name": "x", "type": "NOT_A_TYPE" } }),
        )
        .await;
        assert_eq!(
            bad_layout_type.1,
            vec!["BAD_USER_INPUT".to_string()],
            "a type outside the reference enum is rejected before the insert"
        );

        let orphan_tab = run(
            &fx,
            "mutation($input: CreatePageLayoutTabInput!){ createPageLayoutTab(input:$input){ id } }",
            json!({ "input": { "title": "Tab", "pageLayoutId": Uuid::new_v4().to_string() } }),
        )
        .await;
        assert_eq!(orphan_tab.1, vec!["NOT_FOUND".to_string()]);

        let orphan_widget = run(
            &fx,
            "mutation($input: CreatePageLayoutWidgetInput!){ createPageLayoutWidget(input:$input){ id } }",
            json!({ "input": {
                "pageLayoutTabId": Uuid::new_v4().to_string(),
                "title": "Widget",
                "type": "GRAPH",
                "configuration": { "configurationType": "AGGREGATE_CHART" }
            } }),
        )
        .await;
        assert_eq!(orphan_widget.1, vec!["NOT_FOUND".to_string()]);

        let (layout_data, codes) = run(
            &fx,
            "mutation($input: CreatePageLayoutInput!){ createPageLayout(input:$input){ id tabs{ id } } }",
            json!({ "input": { "name": "Config gate", "type": "DASHBOARD" } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let layout_id = layout_data["createPageLayout"]["id"]
            .as_str()
            .expect("layout id");
        let (tab_data, codes) = run(
            &fx,
            "mutation($input: CreatePageLayoutTabInput!){ createPageLayoutTab(input:$input){ id } }",
            json!({ "input": { "title": "Tab", "pageLayoutId": layout_id } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let tab_id = tab_data["createPageLayoutTab"]["id"]
            .as_str()
            .expect("tab id");
        for configuration in [
            json!(null),
            json!([]),
            json!({}),
            json!({ "title": "x" }),
            json!({ "configurationType": "NOT_A_TYPE" }),
            json!({ "configurationType": "VIEW" }),
            json!({ "configurationType": "WORKFLOW" }),
        ] {
            let (data, codes) = run(
                &fx,
                "mutation($input: CreatePageLayoutWidgetInput!){ createPageLayoutWidget(input:$input){ id } }",
                json!({ "input": {
                    "pageLayoutTabId": tab_id,
                    "title": "Widget",
                    "type": "GRAPH",
                    "configuration": configuration
                } }),
            )
            .await;
            assert_eq!(
                codes,
                vec!["BAD_USER_INPUT".to_string()],
                "{configuration} must be rejected"
            );
            assert_eq!(data, Value::Null, "{configuration} must not persist");
        }
        let (widgets, codes) = run(
            &fx,
            "query($pageLayoutTabId: String!){ getPageLayoutWidgets(pageLayoutTabId:$pageLayoutTabId){ id } }",
            json!({ "pageLayoutTabId": tab_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(widgets["getPageLayoutWidgets"], json!([]));
        let (destroyed, codes) = run(
            &fx,
            "mutation($id: String!){ destroyPageLayout(id:$id) }",
            json!({ "id": layout_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(destroyed["destroyPageLayout"], true);
    }

    #[tokio::test]
    async fn command_menu_items_follow_the_reference_array_selection() {
        let Some(fx) = fixture().await else {
            return;
        };
        let workflow_version_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"commandMenuItem\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", label, \
              \"engineComponentKey\", \"workflowVersionId\", \"availabilityType\", position, \
              \"isActive\") \
             VALUES ($1, $1, $2, $3, 'Reference command', 'TRIGGER_WORKFLOW_VERSION', $4, \
              'GLOBAL', 0, true)",
        )
        .bind(Uuid::new_v4())
        .bind(fx.application_id)
        .bind(fx.workspace_id)
        .bind(workflow_version_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert command menu item");

        let (data, codes) = run(
            &fx,
            "query { commandMenuItems { __typename id label engineComponentKey universalIdentifier isPinned position isActive availabilityType } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let items = data["commandMenuItems"].as_array().expect("array response");
        let seeded = items
            .iter()
            .find(|item| item["label"] == "Reference command")
            .expect("seeded command menu item");
        assert_eq!(seeded["__typename"], "CommandMenuItem");
        assert!(seeded["universalIdentifier"].is_string());

        let (data, codes) = run(
            &fx,
            "query { commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { id label } } totalCount } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert!(data["commandMenuItems"]["edges"].is_array());
        assert!(data["commandMenuItems"]["totalCount"].is_number());
    }

    #[tokio::test]
    async fn navigation_menu_items_follow_the_reference_array_selection() {
        let Some(fx) = fixture().await else {
            return;
        };
        sqlx::query(
            "INSERT INTO core.\"navigationMenuItem\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", type, name, link, \
              position, \"isActive\") \
             VALUES ($1, $1, $2, $3, 'LINK'::core.\"navigationMenuItem_type_enum\", 'Reference nav', \
              'https://example.test', 0, true)",
        )
        .bind(Uuid::new_v4())
        .bind(fx.application_id)
        .bind(fx.workspace_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert navigation menu item");

        let (data, codes) = run(
            &fx,
            "query { navigationMenuItems { __typename id type name link position isActive applicationId } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let items = data["navigationMenuItems"]
            .as_array()
            .expect("array response");
        assert!(items
            .iter()
            .any(|item| item["name"] == "Reference nav" && item["type"] == "LINK"));

        let (data, codes) = run(
            &fx,
            "query { navigationMenuItems(paging: { first: 500 }, filter: {}) { edges { node { id } } totalCount } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert!(data["navigationMenuItems"]["edges"].is_array());
    }
}
