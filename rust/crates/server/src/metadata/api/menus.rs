use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sqlx::FromRow;
use sqlx::PgPool;
use uuid::Uuid;

use super::errors::GraphQlError;
use super::events::publish_metadata_event;
use super::handlers::list_ordered_page_with_options;
use super::service::command_menu_item_dto;
use super::service::format_timestamp;
use super::service::CommandMenuItemRow;
use super::service::OperationContext;
use crate::events::gate::MetadataEventType;
use crate::permissions::current_user_workspace_permissions_for_auth;

const MAX_MENU_PAGE_SIZE: i64 = 1000;

const COMMAND_MENU_ITEM_COLUMNS: &str = concat!(
    "id, label, \"shortLabel\" AS short_label, icon, \"isPinned\" AS is_pinned, ",
    "\"availabilityType\"::text AS availability_type, ",
    "\"availabilityObjectMetadataId\" AS availability_object_metadata_id, ",
    "\"availabilityCoreObjectName\" AS availability_core_object_name, ",
    "\"engineComponentKey\" AS engine_component_key, ",
    "COALESCE(\"hotKeys\", ARRAY[]::text[]) AS hot_keys, payload, position, ",
    "\"isActive\" AS is_active, \"frontComponentId\" AS front_component_id, ",
    "\"workflowVersionId\" AS workflow_version_id, ",
    "\"coreWorkflowVersionId\" AS core_workflow_version_id, ",
    "\"navigationTargetObjectMetadataId\" AS navigation_target_object_metadata_id, ",
    "\"pageLayoutId\" AS page_layout_id, ",
    "\"conditionalAvailabilityExpression\" AS conditional_availability_expression, ",
    "\"isSystemSideEffect\" AS is_system_side_effect"
);

const COMMAND_MENU_ITEM_FILTER_FIELDS: &[(&str, &str, &str)] = &[
    ("id", "id", "uuid"),
    ("label", "label", "string"),
    ("isActive", "isActive", "boolean"),
    ("availabilityType", "availabilityType", "enum"),
    ("engineComponentKey", "engineComponentKey", "string"),
];

const AVAILABILITY_TYPES: &[&str] = &[
    "GLOBAL",
    "GLOBAL_OBJECT_CONTEXT",
    "RECORD_SELECTION",
    "FALLBACK",
];

const NAVIGATION_MENU_ITEM_COLUMNS: &str = concat!(
    "id, \"userWorkspaceId\" AS user_workspace_id, ",
    "\"targetRecordId\" AS target_record_id, ",
    "\"targetObjectMetadataId\" AS target_object_metadata_id, ",
    "\"viewId\" AS view_id, name, link, \"nativePageKey\" AS native_page_key, ",
    "\"builtInSectionKey\" AS built_in_section_key, icon, color, \"parentId\" AS parent_id, ",
    "\"pageLayoutId\" AS page_layout_id, \"agentChatChannelId\" AS agent_chat_channel_id, ",
    "\"workflowId\" AS workflow_id, \"agentId\" AS agent_id, position, ",
    "\"applicationId\" AS application_id, ",
    "\"universalIdentifier\" AS universal_identifier, type::text AS item_type, ",
    "\"isActive\" AS is_active, \"createdAt\" AS created_at, \"updatedAt\" AS updated_at"
);

const NAVIGATION_MENU_ITEM_FILTER_FIELDS: &[(&str, &str, &str)] = &[
    ("id", "id", "uuid"),
    ("isActive", "isActive", "boolean"),
    ("type", "type", "enum"),
    ("parentId", "parentId", "uuid"),
    ("targetObjectMetadataId", "targetObjectMetadataId", "uuid"),
    ("viewId", "viewId", "uuid"),
    ("userWorkspaceId", "userWorkspaceId", "uuid"),
];

const NAVIGATION_MENU_ITEM_TYPES: &[&str] = &[
    "VIEW",
    "FOLDER",
    "LINK",
    "OBJECT",
    "RECORD",
    "PAGE_LAYOUT",
    "AGENT_CHAT_CHANNEL",
    "NATIVE_PAGE",
    "WORKFLOW",
    "AGENT",
    "TAB",
    "SECTION",
];

#[derive(Debug, Clone, FromRow)]
struct NavigationMenuItemRow {
    id: Uuid,
    user_workspace_id: Option<Uuid>,
    target_record_id: Option<Uuid>,
    target_object_metadata_id: Option<Uuid>,
    view_id: Option<Uuid>,
    name: Option<String>,
    link: Option<String>,
    native_page_key: Option<String>,
    built_in_section_key: Option<String>,
    icon: Option<String>,
    color: Option<String>,
    parent_id: Option<Uuid>,
    page_layout_id: Option<Uuid>,
    agent_chat_channel_id: Option<Uuid>,
    workflow_id: Option<Uuid>,
    agent_id: Option<Uuid>,
    position: f64,
    application_id: Uuid,
    universal_identifier: Uuid,
    item_type: String,
    is_active: bool,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

fn navigation_menu_item_dto(item: &NavigationMenuItemRow) -> Value {
    json!({
        "id": item.id.to_string(),
        "userWorkspaceId": item.user_workspace_id.map(|id| id.to_string()),
        "targetRecordId": item.target_record_id.map(|id| id.to_string()),
        "targetObjectMetadataId": item.target_object_metadata_id.map(|id| id.to_string()),
        "viewId": item.view_id.map(|id| id.to_string()),
        "name": item.name,
        "link": item.link,
        "nativePageKey": item.native_page_key,
        "builtInSectionKey": item.built_in_section_key,
        "icon": item.icon,
        "color": item.color,
        "parentId": item.parent_id.map(|id| id.to_string()),
        "folderId": item.parent_id.map(|id| id.to_string()),
        "pageLayoutId": item.page_layout_id.map(|id| id.to_string()),
        "agentChatChannelId": item.agent_chat_channel_id.map(|id| id.to_string()),
        "workflowId": item.workflow_id.map(|id| id.to_string()),
        "agentId": item.agent_id.map(|id| id.to_string()),
        "position": item.position,
        "applicationId": item.application_id.to_string(),
        "universalIdentifier": item.universal_identifier.to_string(),
        "type": item.item_type,
        "isActive": item.is_active,
        "createdAt": format_timestamp(item.created_at),
        "updatedAt": format_timestamp(item.updated_at),
    })
}

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    match ctx.selection.name.as_str() {
        "commandMenuItem" if ctx.is_query => get_command_menu_item(ctx).await,
        "createCommandMenuItem" if !ctx.is_query => create_command_menu_item(ctx).await,
        "updateCommandMenuItem" if !ctx.is_query => update_command_menu_item(ctx).await,
        "deleteCommandMenuItem" if !ctx.is_query => delete_command_menu_item(ctx).await,
        "resetCommandMenuItem" if !ctx.is_query => reset_command_menu_item(ctx).await,
        "navigationMenuItems" if ctx.is_query => list_navigation_menu_items(ctx).await,
        "navigationMenuItem" if ctx.is_query => get_navigation_menu_item(ctx).await,
        "createNavigationMenuItem" if !ctx.is_query => create_navigation_menu_item(ctx).await,
        "createManyNavigationMenuItems" if !ctx.is_query => {
            create_many_navigation_menu_items(ctx).await
        }
        "updateNavigationMenuItem" if !ctx.is_query => update_navigation_menu_item(ctx).await,
        "updateManyNavigationMenuItems" if !ctx.is_query => {
            update_many_navigation_menu_items(ctx).await
        }
        "deleteNavigationMenuItem" if !ctx.is_query => delete_navigation_menu_item(ctx).await,
        "deleteManyNavigationMenuItems" if !ctx.is_query => {
            delete_many_navigation_menu_items(ctx).await
        }
        _ => Err(GraphQlError::validation(format!(
            "Cannot query field \"{}\" on type.",
            ctx.selection.name
        ))),
    }
}

fn argument(ctx: &OperationContext<'_>, name: &str) -> Value {
    ctx.selection
        .argument(name)
        .cloned()
        .or_else(|| ctx.variables.get(name).cloned())
        .unwrap_or(Value::Null)
}

fn input_of(ctx: &OperationContext<'_>) -> Value {
    ctx.selection
        .argument("input")
        .cloned()
        .filter(Value::is_object)
        .or_else(|| ctx.variables.get("input").cloned().filter(Value::is_object))
        .unwrap_or_else(|| json!({}))
}

fn inputs_of(ctx: &OperationContext<'_>) -> Vec<Value> {
    for candidate in [
        ctx.selection.argument("inputs").cloned(),
        ctx.selection.argument("input").cloned(),
        ctx.variables.get("inputs").cloned(),
        ctx.variables.get("input").cloned(),
    ]
    .into_iter()
    .flatten()
    {
        match candidate {
            Value::Array(items) => return items,
            Value::Object(_) => return vec![candidate],
            _ => continue,
        }
    }
    Vec::new()
}

fn invalid_input(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message)
}

fn require_uuid(value: Option<&Value>, property: &str) -> Result<Uuid, GraphQlError> {
    value
        .and_then(Value::as_str)
        .and_then(|raw| Uuid::parse_str(raw.trim()).ok())
        .ok_or_else(|| invalid_input(format!("{property} must be a valid UUID")))
}

fn optional_uuid(
    object: &Map<String, Value>,
    property: &str,
) -> Result<Option<Option<Uuid>>, GraphQlError> {
    match object.get(property) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(value) => value
            .as_str()
            .and_then(|raw| Uuid::parse_str(raw.trim()).ok())
            .map(|parsed| Ok(Some(Some(parsed))))
            .unwrap_or_else(|| Err(invalid_input(format!("{property} must be a valid UUID")))),
    }
}

fn optional_string(
    object: &Map<String, Value>,
    property: &str,
) -> Result<Option<Option<String>>, GraphQlError> {
    match object.get(property) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(value)) => Ok(Some(Some(value.clone()))),
        Some(_) => Err(invalid_input(format!(
            "{property} must be a string or null"
        ))),
    }
}

fn optional_bool(
    object: &Map<String, Value>,
    property: &str,
) -> Result<Option<bool>, GraphQlError> {
    match object.get(property) {
        None => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(invalid_input(format!("{property} must be a boolean"))),
    }
}

fn optional_number(
    object: &Map<String, Value>,
    property: &str,
) -> Result<Option<f64>, GraphQlError> {
    match object.get(property) {
        None => Ok(None),
        Some(value) => value
            .as_f64()
            .map(Some)
            .ok_or_else(|| invalid_input(format!("{property} must be a number"))),
    }
}

fn validate_enum(
    raw: Option<&str>,
    allowed: &[&str],
    property: &str,
) -> Result<Option<String>, GraphQlError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    if allowed.contains(&raw) {
        Ok(Some(raw.to_string()))
    } else {
        Err(invalid_input(format!(
            "{property} must be one of {}",
            allowed.join(", ")
        )))
    }
}

async fn workspace_application_id(pool: &PgPool, workspace_id: Uuid) -> Result<Uuid, GraphQlError> {
    sqlx::query_scalar(sqlx::AssertSqlSafe(
        "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
    ))
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::internal("Workspace custom application not found"))
}

async fn assert_layouts_write(ctx: &OperationContext<'_>) -> Result<(), GraphQlError> {
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    let permissions = current_user_workspace_permissions_for_auth(ctx.state, auth)
        .await
        .map_err(GraphQlError::from)?;
    let allowed = permissions
        .as_ref()
        .and_then(|permissions| permissions.get("permissionFlags"))
        .and_then(Value::as_array)
        .is_some_and(|flags| flags.iter().any(|flag| flag.as_str() == Some("LAYOUTS")));
    if !allowed {
        return Err(
            GraphQlError::forbidden("User does not have permission.").with_extensions(json!({
                "subCode": "PERMISSION_DENIED",
                "userFriendlyMessage": "User does not have permission.",
            })),
        );
    }
    Ok(())
}

async fn fetch_command_menu_item(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
) -> Result<Option<CommandMenuItemRow>, GraphQlError> {
    sqlx::query_as::<_, CommandMenuItemRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {COMMAND_MENU_ITEM_COLUMNS} FROM core.\"commandMenuItem\" \
         WHERE id = $1 AND \"workspaceId\" = $2"
    )))
    .bind(id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

fn command_menu_item_not_found() -> GraphQlError {
    GraphQlError::not_found("Command menu item not found").with_extensions(json!({
        "subCode": "COMMAND_MENU_ITEM_NOT_FOUND",
        "userFriendlyMessage": "Command menu item not found.",
    }))
}

async fn get_command_menu_item(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = require_uuid(Some(&argument(ctx, "id")), "id")?;
    let item = fetch_command_menu_item(&ctx.state.core_pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(command_menu_item_not_found)?;
    Ok(command_menu_item_dto(&item))
}

async fn create_command_menu_item(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let input = input_of(ctx);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("input must be an object"))?;
    let pool = &ctx.state.core_pool;

    let engine_component_key = input
        .get("engineComponentKey")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            GraphQlError::user_input("Invalid command menu item input").with_extensions(json!({
                "subCode": "INVALID_COMMAND_MENU_ITEM_INPUT",
            }))
        })?
        .to_string();
    let label = input
        .get("label")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            GraphQlError::user_input("Invalid command menu item input").with_extensions(json!({
                "subCode": "INVALID_COMMAND_MENU_ITEM_INPUT",
            }))
        })?
        .to_string();
    let short_label = optional_string(input, "shortLabel")?.flatten();
    let icon = optional_string(input, "icon")?.flatten();
    let is_pinned = optional_bool(input, "isPinned")?.unwrap_or(false);
    let availability_type = validate_enum(
        input.get("availabilityType").and_then(Value::as_str),
        AVAILABILITY_TYPES,
        "availabilityType",
    )?
    .unwrap_or_else(|| "GLOBAL".to_string());
    let availability_object_metadata_id =
        optional_uuid(input, "availabilityObjectMetadataId")?.flatten();
    let availability_core_object_name =
        optional_string(input, "availabilityCoreObjectName")?.flatten();
    let navigation_target_object_metadata_id =
        optional_uuid(input, "navigationTargetObjectMetadataId")?.flatten();
    let page_layout_id = optional_uuid(input, "pageLayoutId")?.flatten();
    let front_component_id = optional_uuid(input, "frontComponentId")?.flatten();
    let workflow_version_id = optional_uuid(input, "workflowVersionId")?.flatten();
    let core_workflow_version_id = optional_uuid(input, "coreWorkflowVersionId")?.flatten();
    let conditional_availability_expression =
        optional_string(input, "conditionalAvailabilityExpression")?.flatten();
    let conditional_pinned_expression =
        optional_string(input, "conditionalPinnedExpression")?.flatten();
    let is_active = optional_bool(input, "isActive")?.unwrap_or(true);
    let position = optional_number(input, "position")?.unwrap_or(0.0);
    let payload = input
        .get("payload")
        .cloned()
        .filter(|value| !value.is_null());
    let hot_keys: Vec<String> = input
        .get("hotKeys")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    if workflow_version_id.is_none()
        && core_workflow_version_id.is_none()
        && front_component_id.is_none()
    {
        return Err(
            GraphQlError::user_input("A workflow or front component is required")
                .with_extensions(json!({"subCode": "WORKFLOW_OR_FRONT_COMPONENT_REQUIRED"})),
        );
    }

    let id = match input.get("id") {
        Some(value) => require_uuid(Some(value), "id")?,
        None => Uuid::new_v4(),
    };
    let application_id = workspace_application_id(pool, ctx.workspace_id).await?;

    let row = sqlx::query_as::<_, CommandMenuItemRow>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"commandMenuItem\" \
         (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", label, \
          \"shortLabel\", icon, \"isPinned\", \"availabilityType\", \
          \"availabilityObjectMetadataId\", \"availabilityCoreObjectName\", \
          \"engineComponentKey\", \"hotKeys\", payload, position, \"isActive\", \
          \"frontComponentId\", \"workflowVersionId\", \"coreWorkflowVersionId\", \
          \"navigationTargetObjectMetadataId\", \"pageLayoutId\", \
          \"conditionalAvailabilityExpression\", \"conditionalPinnedExpression\", \
          \"isSystemSideEffect\") \
         VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8::core.\"commandMenuItem_availabilitytype_enum\", \
          $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, false) \
         RETURNING {COMMAND_MENU_ITEM_COLUMNS}"
    )))
    .bind(id)
    .bind(application_id)
    .bind(ctx.workspace_id)
    .bind(&label)
    .bind(&short_label)
    .bind(&icon)
    .bind(is_pinned)
    .bind(&availability_type)
    .bind(availability_object_metadata_id)
    .bind(&availability_core_object_name)
    .bind(&engine_component_key)
    .bind(&hot_keys)
    .bind(&payload)
    .bind(position)
    .bind(is_active)
    .bind(front_component_id)
    .bind(workflow_version_id)
    .bind(core_workflow_version_id)
    .bind(navigation_target_object_metadata_id)
    .bind(page_layout_id)
    .bind(&conditional_availability_expression)
    .bind(&conditional_pinned_expression)
    .fetch_one(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let dto = command_menu_item_dto(&row);
    publish_metadata_event(
        ctx,
        "commandMenuItem",
        MetadataEventType::Created,
        &row.id.to_string(),
        None,
        Some(dto.clone()),
        None,
    )
    .await;
    Ok(dto)
}

async fn update_command_menu_item(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let input = input_of(ctx);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("input must be an object"))?;
    let id = require_uuid(input.get("id"), "id")?;
    let pool = &ctx.state.core_pool;
    let existing = fetch_command_menu_item(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(command_menu_item_not_found)?;

    let label = match input.get("label").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => value.to_string(),
        Some(_) => return Err(invalid_input("label must not be empty")),
        None => existing.label.clone(),
    };
    let short_label = match optional_string(input, "shortLabel")? {
        Some(value) => value,
        None => existing.short_label.clone(),
    };
    let icon = match optional_string(input, "icon")? {
        Some(value) => value,
        None => existing.icon.clone(),
    };
    let is_pinned = optional_bool(input, "isPinned")?.unwrap_or(existing.is_pinned);
    let availability_type = validate_enum(
        input.get("availabilityType").and_then(Value::as_str),
        AVAILABILITY_TYPES,
        "availabilityType",
    )?
    .unwrap_or(existing.availability_type.clone());
    let availability_object_metadata_id =
        match optional_uuid(input, "availabilityObjectMetadataId")? {
            Some(value) => value,
            None => existing.availability_object_metadata_id,
        };
    let availability_core_object_name = match optional_string(input, "availabilityCoreObjectName")?
    {
        Some(value) => value,
        None => existing.availability_core_object_name.clone(),
    };
    let engine_component_key = match input.get("engineComponentKey").and_then(Value::as_str) {
        Some(value) if !value.is_empty() => value.to_string(),
        Some(_) => return Err(invalid_input("engineComponentKey must not be empty")),
        None => existing.engine_component_key.clone(),
    };
    let navigation_target_object_metadata_id =
        match optional_uuid(input, "navigationTargetObjectMetadataId")? {
            Some(value) => value,
            None => existing.navigation_target_object_metadata_id,
        };
    let page_layout_id = match optional_uuid(input, "pageLayoutId")? {
        Some(value) => value,
        None => existing.page_layout_id,
    };
    let conditional_availability_expression =
        match optional_string(input, "conditionalAvailabilityExpression")? {
            Some(value) => value,
            None => existing.conditional_availability_expression.clone(),
        };
    let position = optional_number(input, "position")?.unwrap_or(existing.position);
    let is_active = optional_bool(input, "isActive")?.unwrap_or(existing.is_active);
    let hot_keys: Option<Vec<String>> =
        input.get("hotKeys").and_then(Value::as_array).map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        });

    let row = sqlx::query_as::<_, CommandMenuItemRow>(sqlx::AssertSqlSafe(format!(
        "UPDATE core.\"commandMenuItem\" SET label = $2, \"shortLabel\" = $3, icon = $4, \
         \"isPinned\" = $5, \"availabilityType\" = $6::core.\"commandMenuItem_availabilitytype_enum\", \
         \"availabilityObjectMetadataId\" = $7, \"availabilityCoreObjectName\" = $8, \
         \"engineComponentKey\" = $9, \"navigationTargetObjectMetadataId\" = $10, \
         \"pageLayoutId\" = $11, \"conditionalAvailabilityExpression\" = $12, position = $13, \
         \"isActive\" = $14, \
         \"hotKeys\" = COALESCE($15, \"hotKeys\"), \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $16 RETURNING {COMMAND_MENU_ITEM_COLUMNS}"
    )))
    .bind(id)
    .bind(&label)
    .bind(&short_label)
    .bind(&icon)
    .bind(is_pinned)
    .bind(&availability_type)
    .bind(availability_object_metadata_id)
    .bind(&availability_core_object_name)
    .bind(&engine_component_key)
    .bind(navigation_target_object_metadata_id)
    .bind(page_layout_id)
    .bind(&conditional_availability_expression)
    .bind(position)
    .bind(is_active)
    .bind(&hot_keys)
    .bind(ctx.workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(command_menu_item_not_found)?;

    let dto = command_menu_item_dto(&row);
    publish_metadata_event(
        ctx,
        "commandMenuItem",
        MetadataEventType::Updated,
        &row.id.to_string(),
        Some(command_menu_item_dto(&existing)),
        Some(dto.clone()),
        None,
    )
    .await;
    Ok(dto)
}

async fn delete_command_menu_item(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let id = require_uuid(Some(&argument(ctx, "id")), "id")?;
    let pool = &ctx.state.core_pool;
    let existing = fetch_command_menu_item(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(command_menu_item_not_found)?;
    sqlx::query(sqlx::AssertSqlSafe(
        "DELETE FROM core.\"commandMenuItem\" WHERE id = $1 AND \"workspaceId\" = $2",
    ))
    .bind(id)
    .bind(ctx.workspace_id)
    .execute(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let dto = command_menu_item_dto(&existing);
    publish_metadata_event(
        ctx,
        "commandMenuItem",
        MetadataEventType::Deleted,
        &existing.id.to_string(),
        Some(dto.clone()),
        None,
        None,
    )
    .await;
    Ok(dto)
}

async fn reset_command_menu_item(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let id = require_uuid(Some(&argument(ctx, "id")), "id")?;
    let pool = &ctx.state.core_pool;
    fetch_command_menu_item(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(command_menu_item_not_found)?;
    let row = sqlx::query_as::<_, CommandMenuItemRow>(sqlx::AssertSqlSafe(format!(
        "UPDATE core.\"commandMenuItem\" SET \"overrides\" = NULL, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 RETURNING {COMMAND_MENU_ITEM_COLUMNS}"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(command_menu_item_not_found)?;
    let dto = command_menu_item_dto(&row);
    publish_metadata_event(
        ctx,
        "commandMenuItem",
        MetadataEventType::Updated,
        &row.id.to_string(),
        None,
        Some(dto.clone()),
        None,
    )
    .await;
    Ok(dto)
}

async fn list_navigation_menu_items(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    list_ordered_page_with_options(
        ctx,
        "navigationMenuItem",
        NAVIGATION_MENU_ITEM_COLUMNS,
        NAVIGATION_MENU_ITEM_FILTER_FIELDS,
        MAX_MENU_PAGE_SIZE,
        navigation_menu_item_dto,
        false,
    )
    .await
}

async fn fetch_navigation_menu_item(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
) -> Result<Option<NavigationMenuItemRow>, GraphQlError> {
    sqlx::query_as::<_, NavigationMenuItemRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {NAVIGATION_MENU_ITEM_COLUMNS} FROM core.\"navigationMenuItem\" \
         WHERE id = $1 AND \"workspaceId\" = $2"
    )))
    .bind(id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

fn navigation_menu_item_not_found() -> GraphQlError {
    GraphQlError::not_found("Navigation menu item not found").with_extensions(json!({
        "subCode": "NAVIGATION_MENU_ITEM_NOT_FOUND",
        "userFriendlyMessage": "Navigation menu item not found.",
    }))
}

async fn get_navigation_menu_item(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = require_uuid(Some(&argument(ctx, "id")), "id")?;
    let item = fetch_navigation_menu_item(&ctx.state.core_pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(navigation_menu_item_not_found)?;
    Ok(navigation_menu_item_dto(&item))
}

async fn insert_navigation_menu_item(
    ctx: &OperationContext<'_>,
    input: &Map<String, Value>,
) -> Result<Value, GraphQlError> {
    let pool = &ctx.state.core_pool;
    let item_type = validate_enum(
        input.get("type").and_then(Value::as_str),
        NAVIGATION_MENU_ITEM_TYPES,
        "type",
    )?
    .ok_or_else(|| {
        GraphQlError::user_input("Invalid navigation menu item input").with_extensions(json!({
            "subCode": "INVALID_NAVIGATION_MENU_ITEM_INPUT",
        }))
    })?;
    let id = match input.get("id") {
        Some(value) => require_uuid(Some(value), "id")?,
        None => Uuid::new_v4(),
    };
    let application_id = workspace_application_id(pool, ctx.workspace_id).await?;
    let user_workspace_id = optional_uuid(input, "userWorkspaceId")?.flatten();
    let target_record_id = optional_uuid(input, "targetRecordId")?.flatten();
    let target_object_metadata_id = optional_uuid(input, "targetObjectMetadataId")?.flatten();
    let view_id = optional_uuid(input, "viewId")?.flatten();
    let name = optional_string(input, "name")?.flatten();
    let link = optional_string(input, "link")?.flatten();
    let native_page_key = optional_string(input, "nativePageKey")?.flatten();
    let built_in_section_key = optional_string(input, "builtInSectionKey")?.flatten();
    let icon = optional_string(input, "icon")?.flatten();
    let color = optional_string(input, "color")?.flatten();
    let parent_id = optional_uuid(input, "parentId")?.flatten();
    let folder_id = optional_uuid(input, "folderId")?.flatten();
    if parent_id.is_some() && folder_id.is_some() {
        return Err(
            GraphQlError::user_input("Invalid navigation menu item input")
                .with_extensions(json!({"subCode": "INVALID_NAVIGATION_MENU_ITEM_INPUT"})),
        );
    }
    let parent_id = parent_id.or(folder_id);
    let page_layout_id = optional_uuid(input, "pageLayoutId")?.flatten();
    let agent_chat_channel_id = optional_uuid(input, "agentChatChannelId")?.flatten();
    let workflow_id = optional_uuid(input, "workflowId")?.flatten();
    let agent_id = optional_uuid(input, "agentId")?.flatten();
    let position = optional_number(input, "position")?.unwrap_or(0.0);
    let is_active = optional_bool(input, "isActive")?.unwrap_or(true);

    let row = sqlx::query_as::<_, NavigationMenuItemRow>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"navigationMenuItem\" \
         (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \"userWorkspaceId\", \
          \"targetRecordId\", \"targetObjectMetadataId\", \"viewId\", name, link, \
          \"nativePageKey\", \"builtInSectionKey\", icon, color, \"parentId\", \"pageLayoutId\", \
          \"agentChatChannelId\", \"workflowId\", \"agentId\", position, \"isActive\", \
          \"type\") \
         VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, \
          $17, $18, $19, $20, $21::core.\"navigationMenuItem_type_enum\") \
         RETURNING {NAVIGATION_MENU_ITEM_COLUMNS}"
    )))
    .bind(id)
    .bind(application_id)
    .bind(ctx.workspace_id)
    .bind(user_workspace_id)
    .bind(target_record_id)
    .bind(target_object_metadata_id)
    .bind(view_id)
    .bind(&name)
    .bind(&link)
    .bind(&native_page_key)
    .bind(&built_in_section_key)
    .bind(&icon)
    .bind(&color)
    .bind(parent_id)
    .bind(page_layout_id)
    .bind(agent_chat_channel_id)
    .bind(workflow_id)
    .bind(agent_id)
    .bind(position)
    .bind(is_active)
    .bind(&item_type)
    .fetch_one(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let dto = navigation_menu_item_dto(&row);
    publish_metadata_event(
        ctx,
        "navigationMenuItem",
        MetadataEventType::Created,
        &row.id.to_string(),
        None,
        Some(dto.clone()),
        None,
    )
    .await;
    Ok(dto)
}

async fn create_navigation_menu_item(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("input must be an object"))?;
    insert_navigation_menu_item(ctx, input).await
}

async fn create_many_navigation_menu_items(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let inputs = inputs_of(ctx);
    if inputs.is_empty() {
        return Err(invalid_input("inputs must contain at least one element"));
    }
    let mut nodes = Vec::new();
    for input in &inputs {
        let Some(object) = input.as_object() else {
            return Err(invalid_input("each input must be an object"));
        };
        nodes.push(insert_navigation_menu_item(ctx, object).await?);
    }
    Ok(Value::Array(nodes))
}

async fn update_navigation_menu_item_input(
    ctx: &OperationContext<'_>,
    input: &Map<String, Value>,
) -> Result<Value, GraphQlError> {
    let pool = &ctx.state.core_pool;
    let id = require_uuid(input.get("id"), "id")?;
    let update = input
        .get("update")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_input("update is required"))?;
    let existing = fetch_navigation_menu_item(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(navigation_menu_item_not_found)?;

    let name = match optional_string(update, "name")? {
        Some(value) => value,
        None => existing.name.clone(),
    };
    let link = match optional_string(update, "link")? {
        Some(value) => value,
        None => existing.link.clone(),
    };
    let icon = match optional_string(update, "icon")? {
        Some(value) => value,
        None => existing.icon.clone(),
    };
    let color = match optional_string(update, "color")? {
        Some(value) => value,
        None => existing.color.clone(),
    };
    let parent_id = match optional_uuid(update, "parentId")? {
        Some(value) => value,
        None => existing.parent_id,
    };
    let folder_id = match optional_uuid(update, "folderId")? {
        Some(value) => value,
        None => existing.parent_id,
    };
    if update.contains_key("parentId") && update.contains_key("folderId") {
        return Err(
            GraphQlError::user_input("Invalid navigation menu item input")
                .with_extensions(json!({"subCode": "INVALID_NAVIGATION_MENU_ITEM_INPUT"})),
        );
    }
    let parent_id = parent_id.or(folder_id);
    let page_layout_id = match optional_uuid(update, "pageLayoutId")? {
        Some(value) => value,
        None => existing.page_layout_id,
    };
    let position = optional_number(update, "position")?.unwrap_or(existing.position);
    let is_active = optional_bool(update, "isActive")?.unwrap_or(existing.is_active);

    let row = sqlx::query_as::<_, NavigationMenuItemRow>(sqlx::AssertSqlSafe(format!(
        "UPDATE core.\"navigationMenuItem\" SET name = $2, link = $3, icon = $4, color = $5, \
         \"parentId\" = $6, \"pageLayoutId\" = $7, position = $8, \"isActive\" = $9, \
         \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $10 RETURNING {NAVIGATION_MENU_ITEM_COLUMNS}"
    )))
    .bind(id)
    .bind(&name)
    .bind(&link)
    .bind(&icon)
    .bind(&color)
    .bind(parent_id)
    .bind(page_layout_id)
    .bind(position)
    .bind(is_active)
    .bind(ctx.workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(navigation_menu_item_not_found)?;

    let dto = navigation_menu_item_dto(&row);
    publish_metadata_event(
        ctx,
        "navigationMenuItem",
        MetadataEventType::Updated,
        &row.id.to_string(),
        Some(navigation_menu_item_dto(&existing)),
        Some(dto.clone()),
        None,
    )
    .await;
    Ok(dto)
}

async fn update_navigation_menu_item(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("input must be an object"))?;
    update_navigation_menu_item_input(ctx, input).await
}

async fn update_many_navigation_menu_items(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let inputs = inputs_of(ctx);
    if inputs.is_empty() {
        return Err(invalid_input("inputs must contain at least one element"));
    }
    let mut nodes = Vec::new();
    for input in &inputs {
        let Some(object) = input.as_object() else {
            return Err(invalid_input("each input must be an object"));
        };
        nodes.push(update_navigation_menu_item_input(ctx, object).await?);
    }
    Ok(Value::Array(nodes))
}

async fn delete_navigation_menu_item(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = require_uuid(Some(&argument(ctx, "id")), "id")?;
    delete_one_navigation_menu_item(ctx, id).await
}

async fn delete_one_navigation_menu_item(
    ctx: &OperationContext<'_>,
    id: Uuid,
) -> Result<Value, GraphQlError> {
    let pool = &ctx.state.core_pool;
    let existing = fetch_navigation_menu_item(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(navigation_menu_item_not_found)?;
    sqlx::query(sqlx::AssertSqlSafe(
        "DELETE FROM core.\"navigationMenuItem\" WHERE id = $1 AND \"workspaceId\" = $2",
    ))
    .bind(id)
    .bind(ctx.workspace_id)
    .execute(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let dto = navigation_menu_item_dto(&existing);
    publish_metadata_event(
        ctx,
        "navigationMenuItem",
        MetadataEventType::Deleted,
        &existing.id.to_string(),
        Some(dto.clone()),
        None,
        None,
    )
    .await;
    Ok(dto)
}

async fn delete_many_navigation_menu_items(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let ids_value = ctx
        .selection
        .argument("ids")
        .cloned()
        .or_else(|| ctx.variables.get("ids").cloned())
        .unwrap_or(Value::Null);
    let ids = ids_value
        .as_array()
        .ok_or_else(|| invalid_input("ids must be an array"))?;
    if ids.is_empty() {
        return Err(invalid_input("ids must contain at least one element"));
    }
    let mut nodes = Vec::new();
    for id in ids {
        let id = require_uuid(Some(id), "ids[]")?;
        nodes.push(delete_one_navigation_menu_item(ctx, id).await?);
    }
    Ok(Value::Array(nodes))
}
