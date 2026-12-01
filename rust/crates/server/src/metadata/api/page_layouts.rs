use serde_json::json;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use super::errors::GraphQlError;
use super::events::publish_metadata_event;
use super::service::page_layout_dto;
use super::service::page_layout_tab_dto;
use super::service::page_layout_widget_dto;
use super::service::OperationContext;
use super::service::PageLayoutRow;
use super::service::PageLayoutTabRow;
use super::service::PageLayoutWidgetRow;
use crate::events::gate::MetadataEventType;
use crate::permissions::current_user_workspace_permissions_for_auth;

const LAYOUT_COLUMNS: &str = concat!(
    "id, name, type::text AS layout_type, ",
    "\"objectMetadataId\" AS object_metadata_id, ",
    "\"universalIdentifier\" AS universal_identifier, ",
    "\"applicationId\" AS application_id, ",
    "\"defaultTabToFocusOnMobileAndSidePanelId\" ",
    "AS default_tab_to_focus_on_mobile_and_side_panel_id, ",
    "\"isSystemSideEffect\" AS is_system_side_effect, ",
    "\"isFirstTabPinned\" AS is_first_tab_pinned, ",
    "\"createdAt\" AS created_at, \"updatedAt\" AS updated_at, ",
    "\"deletedAt\" AS deleted_at"
);

const TAB_COLUMNS: &str = concat!(
    "id, title, icon, position, \"layoutMode\"::text AS layout_mode, ",
    "\"pageLayoutId\" AS page_layout_id, ",
    "\"universalIdentifier\" AS universal_identifier, ",
    "\"applicationId\" AS application_id, ",
    "\"isActive\" AS is_active, \"isSystemSideEffect\" AS is_system_side_effect, ",
    "\"createdAt\" AS created_at, \"updatedAt\" AS updated_at"
);

const WIDGET_COLUMNS: &str = concat!(
    "id, title, type::text AS widget_type, ",
    "\"objectMetadataId\" AS object_metadata_id, ",
    "\"universalIdentifier\" AS universal_identifier, ",
    "\"applicationId\" AS application_id, ",
    "\"gridPosition\" AS grid_position, position, configuration, ",
    "\"conditionalDisplay\" AS conditional_display, ",
    "\"conditionalAvailabilityExpression\" AS conditional_availability_expression, ",
    "\"pageLayoutTabId\" AS page_layout_tab_id, ",
    "\"isActive\" AS is_active, \"isSystemSideEffect\" AS is_system_side_effect, ",
    "\"createdAt\" AS created_at, \"updatedAt\" AS updated_at, ",
    "\"deletedAt\" AS deleted_at"
);

const PAGE_LAYOUT_TYPES: &[&str] = &[
    "RECORD_PAGE",
    "RECORD_FORM",
    "RECORD_INDEX",
    "DASHBOARD",
    "STANDALONE_PAGE",
];

const LAYOUT_MODES: &[&str] = &["GRID", "VERTICAL_LIST", "CANVAS"];

const WIDGET_TYPES: &[&str] = &[
    "VIEW",
    "IFRAME",
    "FIELD",
    "FIELDS",
    "GRAPH",
    "STANDALONE_RICH_TEXT",
    "TIMELINE",
    "TASKS",
    "NOTES",
    "FILES",
    "EMAILS",
    "CALENDAR",
    "FIELD_RICH_TEXT",
    "WORKFLOW",
    "WORKFLOW_VERSION",
    "WORKFLOW_RUN",
    "FRONT_COMPONENT",
    "RECORD_TABLE",
    "EMAIL_THREAD",
    "CALL_RECORDING_SUMMARY",
    "CALL_RECORDING_TRANSCRIPT",
    "MESSAGE_CAMPAIGN_BODY",
    "MESSAGE_CAMPAIGN_DETAILS",
    "FORM_FIELD",
    "CHAT_THREADS",
    "CHAT",
];

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    match ctx.selection.name.as_str() {
        "getPageLayout" if ctx.is_query => get_page_layout(ctx).await,
        "getPageLayoutTabs" if ctx.is_query => get_page_layout_tabs(ctx).await,
        "getPageLayoutTab" if ctx.is_query => get_page_layout_tab(ctx).await,
        "getPageLayoutWidgets" if ctx.is_query => get_page_layout_widgets(ctx).await,
        "getPageLayoutWidget" if ctx.is_query => get_page_layout_widget(ctx).await,
        "updatePageLayout" if !ctx.is_query => update_page_layout(ctx).await,
        "updatePageLayoutTab" if !ctx.is_query => update_page_layout_tab(ctx).await,
        "updatePageLayoutWidget" if !ctx.is_query => update_page_layout_widget(ctx).await,
        "updatePageLayoutWithTabsAndWidgets" if !ctx.is_query => {
            update_page_layout_with_tabs_and_widgets(ctx).await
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

fn require_uuid(value: &Value, property: &str) -> Result<Uuid, GraphQlError> {
    value
        .as_str()
        .and_then(|raw| Uuid::parse_str(raw.trim()).ok())
        .ok_or_else(|| invalid_input(format!("{property} must be a valid UUID")))
}

fn invalid_input(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message)
}

fn layout_not_found() -> GraphQlError {
    GraphQlError::not_found("Page layout not found")
        .with_sub_code("PAGE_LAYOUT_NOT_FOUND")
        .with_extensions(json!({
            "subCode": "PAGE_LAYOUT_NOT_FOUND",
            "userFriendlyMessage": "Page layout not found.",
        }))
}

fn tab_not_found() -> GraphQlError {
    GraphQlError::not_found("Page layout tab not found").with_extensions(json!({
        "subCode": "PAGE_LAYOUT_TAB_NOT_FOUND",
        "userFriendlyMessage": "Page layout tab not found.",
    }))
}

fn widget_not_found() -> GraphQlError {
    GraphQlError::not_found("Page layout widget not found").with_extensions(json!({
        "subCode": "PAGE_LAYOUT_WIDGET_NOT_FOUND",
        "userFriendlyMessage": "Page layout widget not found.",
    }))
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

async fn fetch_layout(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
) -> Result<Option<PageLayoutRow>, GraphQlError> {
    sqlx::query_as::<_, PageLayoutRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {LAYOUT_COLUMNS} FROM core.\"pageLayout\" \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

async fn fetch_tab(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
) -> Result<Option<PageLayoutTabRow>, GraphQlError> {
    sqlx::query_as::<_, PageLayoutTabRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {TAB_COLUMNS} FROM core.\"pageLayoutTab\" \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

async fn fetch_widget(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
) -> Result<Option<PageLayoutWidgetRow>, GraphQlError> {
    sqlx::query_as::<_, PageLayoutWidgetRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {WIDGET_COLUMNS} FROM core.\"pageLayoutWidget\" \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

async fn tabs_of_layout(
    pool: &PgPool,
    workspace_id: Uuid,
    layout_id: Uuid,
) -> Result<Vec<PageLayoutTabRow>, GraphQlError> {
    sqlx::query_as::<_, PageLayoutTabRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {TAB_COLUMNS} FROM core.\"pageLayoutTab\" \
         WHERE \"workspaceId\" = $1 AND \"pageLayoutId\" = $2 AND \"deletedAt\" IS NULL \
         ORDER BY position, id"
    )))
    .bind(workspace_id)
    .bind(layout_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

async fn widgets_of_tabs(
    pool: &PgPool,
    workspace_id: Uuid,
    tab_ids: &[Uuid],
) -> Result<Vec<PageLayoutWidgetRow>, GraphQlError> {
    if tab_ids.is_empty() {
        return Ok(Vec::new());
    }
    sqlx::query_as::<_, PageLayoutWidgetRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {WIDGET_COLUMNS} FROM core.\"pageLayoutWidget\" \
         WHERE \"workspaceId\" = $1 AND \"pageLayoutTabId\" = ANY($2) AND \"deletedAt\" IS NULL \
         ORDER BY \
         CASE WHEN position->>'layoutMode' = 'VERTICAL_LIST' \
         THEN COALESCE((position->>'index')::int, 0) ELSE 0 END, \
         CASE WHEN position->>'layoutMode' = 'VERTICAL_LIST' \
         THEN 0 ELSE COALESCE((\"gridPosition\"->>'row')::int, 0) END, \
         CASE WHEN position->>'layoutMode' = 'VERTICAL_LIST' \
         THEN 0 ELSE COALESCE((\"gridPosition\"->>'column')::int, 0) END, id"
    )))
    .bind(workspace_id)
    .bind(tab_ids)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

fn widgets_for_tab(widgets: &[PageLayoutWidgetRow], tab_id: Uuid) -> Vec<Value> {
    widgets
        .iter()
        .filter(|widget| widget.page_layout_tab_id == tab_id)
        .map(page_layout_widget_dto)
        .collect()
}

async fn layout_node(
    pool: &PgPool,
    workspace_id: Uuid,
    layout: &PageLayoutRow,
) -> Result<Value, GraphQlError> {
    let tabs = tabs_of_layout(pool, workspace_id, layout.id).await?;
    let tab_ids: Vec<Uuid> = tabs.iter().map(|tab| tab.id).collect();
    let widgets = widgets_of_tabs(pool, workspace_id, &tab_ids).await?;
    let mut node = page_layout_dto(layout);
    let tab_nodes: Vec<Value> = tabs
        .iter()
        .map(|tab| {
            let mut tab_node = page_layout_tab_dto(tab);
            if let Some(slot) = tab_node.get_mut("widgets") {
                *slot = Value::Array(widgets_for_tab(&widgets, tab.id));
            }
            tab_node
        })
        .collect();
    if let Some(slot) = node.get_mut("tabs") {
        *slot = Value::Array(tab_nodes);
    }
    Ok(node)
}

fn tab_node(tab: &PageLayoutTabRow, widgets: &[PageLayoutWidgetRow]) -> Value {
    let mut node = page_layout_tab_dto(tab);
    if let Some(slot) = node.get_mut("widgets") {
        *slot = Value::Array(widgets_for_tab(widgets, tab.id));
    }
    node
}

async fn get_page_layout(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = require_uuid(&argument(ctx, "id"), "id")?;
    let pool = &ctx.state.core_pool;
    let layout = fetch_layout(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(layout_not_found)?;
    layout_node(pool, ctx.workspace_id, &layout).await
}

async fn get_page_layout_tabs(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let layout_id = require_uuid(&argument(ctx, "pageLayoutId"), "pageLayoutId")?;
    let pool = &ctx.state.core_pool;
    fetch_layout(pool, ctx.workspace_id, layout_id)
        .await?
        .ok_or_else(layout_not_found)?;
    let tabs = tabs_of_layout(pool, ctx.workspace_id, layout_id).await?;
    let tab_ids: Vec<Uuid> = tabs.iter().map(|tab| tab.id).collect();
    let widgets = widgets_of_tabs(pool, ctx.workspace_id, &tab_ids).await?;
    Ok(Value::Array(
        tabs.iter().map(|tab| tab_node(tab, &widgets)).collect(),
    ))
}

async fn get_page_layout_tab(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = require_uuid(&argument(ctx, "id"), "id")?;
    let pool = &ctx.state.core_pool;
    let tab = fetch_tab(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(tab_not_found)?;
    let widgets = widgets_of_tabs(pool, ctx.workspace_id, &[tab.id]).await?;
    Ok(tab_node(&tab, &widgets))
}

async fn get_page_layout_widgets(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let tab_id = require_uuid(&argument(ctx, "pageLayoutTabId"), "pageLayoutTabId")?;
    let pool = &ctx.state.core_pool;
    fetch_tab(pool, ctx.workspace_id, tab_id)
        .await?
        .ok_or_else(tab_not_found)?;
    let widgets = widgets_of_tabs(pool, ctx.workspace_id, &[tab_id]).await?;
    Ok(Value::Array(
        widgets.iter().map(page_layout_widget_dto).collect(),
    ))
}

async fn get_page_layout_widget(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let id = require_uuid(&argument(ctx, "id"), "id")?;
    let pool = &ctx.state.core_pool;
    let widget = fetch_widget(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(widget_not_found)?;
    Ok(page_layout_widget_dto(&widget))
}

async fn update_page_layout(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let id = require_uuid(&argument(ctx, "id"), "id")?;
    let input = input_of(ctx);
    let pool = &ctx.state.core_pool;
    let existing = fetch_layout(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(layout_not_found)?;

    let name = match input.get("name").and_then(Value::as_str) {
        Some(name) => name.to_string(),
        None => existing.name.clone(),
    };
    let layout_type = match input.get("type").and_then(Value::as_str) {
        Some(raw) => validate_enum(Some(raw), PAGE_LAYOUT_TYPES, "type")?
            .unwrap_or(existing.layout_type.clone()),
        None => existing.layout_type.clone(),
    };
    let object_metadata_id = match input.get("objectMetadataId") {
        None => existing.object_metadata_id,
        Some(Value::Null) => None,
        Some(value) => Some(require_uuid(value, "objectMetadataId")?),
    };

    let updated = sqlx::query_as::<_, PageLayoutRow>(sqlx::AssertSqlSafe(format!(
        "UPDATE core.\"pageLayout\" SET name = $2, type = $3::core.\"pageLayout_type_enum\", \
         \"objectMetadataId\" = $4, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $5 AND \"deletedAt\" IS NULL RETURNING {LAYOUT_COLUMNS}"
    )))
    .bind(id)
    .bind(&name)
    .bind(&layout_type)
    .bind(object_metadata_id)
    .bind(ctx.workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(layout_not_found)?;

    let node = layout_node(pool, ctx.workspace_id, &updated).await?;
    publish_metadata_event(
        ctx,
        "pageLayout",
        MetadataEventType::Updated,
        &updated.id.to_string(),
        Some(page_layout_dto(&existing)),
        Some(node.clone()),
        None,
    )
    .await;
    Ok(node)
}

async fn update_page_layout_tab(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let id = require_uuid(&argument(ctx, "id"), "id")?;
    let input = input_of(ctx);
    let pool = &ctx.state.core_pool;
    let existing = fetch_tab(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(tab_not_found)?;

    let title = match input.get("title").and_then(Value::as_str) {
        Some(title) => title.to_string(),
        None => existing.title.clone(),
    };
    let position = match input.get("position").and_then(Value::as_f64) {
        Some(position) => position,
        None => existing.position,
    };
    let icon = match input.get("icon") {
        None => existing.icon.clone(),
        Some(Value::Null) => None,
        Some(value) => value.as_str().map(str::to_string),
    };
    let layout_mode = match input.get("layoutMode").and_then(Value::as_str) {
        Some(raw) => validate_enum(Some(raw), LAYOUT_MODES, "layoutMode")?
            .unwrap_or(existing.layout_mode.clone()),
        None => existing.layout_mode.clone(),
    };

    let updated = sqlx::query_as::<_, PageLayoutTabRow>(sqlx::AssertSqlSafe(format!(
        "UPDATE core.\"pageLayoutTab\" SET title = $2, position = $3, icon = $4, \
         \"layoutMode\" = $5::core.\"pageLayoutTab_layoutmode_enum\", \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $6 AND \"deletedAt\" IS NULL RETURNING {TAB_COLUMNS}"
    )))
    .bind(id)
    .bind(&title)
    .bind(position)
    .bind(&icon)
    .bind(&layout_mode)
    .bind(ctx.workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(tab_not_found)?;

    let widgets = widgets_of_tabs(pool, ctx.workspace_id, &[updated.id]).await?;
    let node = tab_node(&updated, &widgets);
    publish_metadata_event(
        ctx,
        "pageLayoutTab",
        MetadataEventType::Updated,
        &updated.id.to_string(),
        Some(page_layout_tab_dto(&existing)),
        Some(node.clone()),
        None,
    )
    .await;
    Ok(node)
}

async fn apply_widget_update(
    ctx: &OperationContext<'_>,
    id: Uuid,
    input: &Value,
    existing: &PageLayoutWidgetRow,
) -> Result<PageLayoutWidgetRow, GraphQlError> {
    let pool = &ctx.state.core_pool;
    let title = match input.get("title").and_then(Value::as_str) {
        Some(title) => title.to_string(),
        None => existing.title.clone(),
    };
    let widget_type = match input.get("type").and_then(Value::as_str) {
        Some(raw) => {
            validate_enum(Some(raw), WIDGET_TYPES, "type")?.unwrap_or(existing.widget_type.clone())
        }
        None => existing.widget_type.clone(),
    };
    let object_metadata_id = match input.get("objectMetadataId") {
        None => existing.object_metadata_id,
        Some(Value::Null) => None,
        Some(value) => Some(require_uuid(value, "objectMetadataId")?),
    };
    let page_layout_tab_id = match input.get("pageLayoutTabId") {
        Some(value) => require_uuid(value, "pageLayoutTabId")?,
        None => existing.page_layout_tab_id,
    };
    let position = match input.get("position") {
        None => existing.position.clone(),
        Some(Value::Null) => None,
        Some(value) => Some(value.clone()),
    };
    let configuration = match input.get("configuration") {
        Some(value) if value.is_object() => value.clone(),
        _ => existing.configuration.clone(),
    };
    let conditional_display = match input.get("conditionalDisplay") {
        None => existing.conditional_display.clone(),
        Some(Value::Null) => None,
        Some(value) => Some(value.clone()),
    };
    let conditional_availability_expression = match input.get("conditionalAvailabilityExpression") {
        None => existing.conditional_availability_expression.clone(),
        Some(Value::Null) => None,
        Some(value) => value.as_str().map(str::to_string),
    };
    let is_active = match input.get("isActive").and_then(Value::as_bool) {
        Some(is_active) => is_active,
        None => existing.is_active,
    };

    sqlx::query(sqlx::AssertSqlSafe(
        "UPDATE core.\"pageLayoutWidget\" SET title = $2, \
         type = $3::core.\"pageLayoutWidget_type_enum\", \"objectMetadataId\" = $4, \
         \"pageLayoutTabId\" = $5, position = $6, configuration = $7, \
         \"conditionalDisplay\" = $8, \"conditionalAvailabilityExpression\" = $9, \
         \"isActive\" = $10, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $11 AND \"deletedAt\" IS NULL",
    ))
    .bind(id)
    .bind(&title)
    .bind(&widget_type)
    .bind(object_metadata_id)
    .bind(page_layout_tab_id)
    .bind(&position)
    .bind(&configuration)
    .bind(&conditional_display)
    .bind(&conditional_availability_expression)
    .bind(is_active)
    .bind(ctx.workspace_id)
    .execute(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    fetch_widget(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(widget_not_found)
}

async fn update_page_layout_widget(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let id = require_uuid(&argument(ctx, "id"), "id")?;
    let input = input_of(ctx);
    let pool = &ctx.state.core_pool;
    let existing = fetch_widget(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(widget_not_found)?;
    let updated = apply_widget_update(ctx, id, &input, &existing).await?;
    let node = page_layout_widget_dto(&updated);
    publish_metadata_event(
        ctx,
        "pageLayoutWidget",
        MetadataEventType::Updated,
        &updated.id.to_string(),
        Some(page_layout_widget_dto(&existing)),
        Some(node.clone()),
        None,
    )
    .await;
    Ok(node)
}

async fn update_page_layout_with_tabs_and_widgets(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let id = require_uuid(&argument(ctx, "id"), "id")?;
    let input = input_of(ctx);
    let pool = &ctx.state.core_pool;
    let existing = fetch_layout(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(layout_not_found)?;

    let name = match input.get("name").and_then(Value::as_str) {
        Some(name) if !name.is_empty() => name.to_string(),
        Some(_) => return Err(invalid_input("name must not be empty")),
        None => existing.name.clone(),
    };
    let layout_type = match input.get("type").and_then(Value::as_str) {
        Some(raw) => {
            validate_enum(Some(raw), PAGE_LAYOUT_TYPES, "type")?
                .ok_or_else(|| invalid_input("type must be one of RECORD_PAGE, RECORD_FORM, RECORD_INDEX, DASHBOARD, STANDALONE_PAGE"))?
        }
        None => existing.layout_type.clone(),
    };
    let object_metadata_id = match input.get("objectMetadataId") {
        None => existing.object_metadata_id,
        Some(Value::Null) => None,
        Some(value) => Some(require_uuid(value, "objectMetadataId")?),
    };
    let is_first_tab_pinned = match input.get("isFirstTabPinned").and_then(Value::as_bool) {
        Some(value) => value,
        None => existing.is_first_tab_pinned,
    };

    sqlx::query(sqlx::AssertSqlSafe(
        "UPDATE core.\"pageLayout\" SET name = $2, type = $3::core.\"pageLayout_type_enum\", \
         \"objectMetadataId\" = $4, \"isFirstTabPinned\" = $5, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $6 AND \"deletedAt\" IS NULL",
    ))
    .bind(id)
    .bind(&name)
    .bind(&layout_type)
    .bind(object_metadata_id)
    .bind(is_first_tab_pinned)
    .bind(ctx.workspace_id)
    .execute(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let tabs = input.get("tabs").and_then(Value::as_array).cloned();
    let tabs = match tabs {
        Some(tabs) if !tabs.is_empty() => tabs,
        Some(_) => return Err(invalid_input("tabs must contain at least one element")),
        None => return Err(invalid_input("tabs is required")),
    };

    for tab in &tabs {
        let Some(tab_object) = tab.as_object() else {
            return Err(invalid_input("each tab must be an object"));
        };
        let tab_id = require_uuid(tab_object.get("id").unwrap_or(&Value::Null), "tabs[].id")?;
        let tab_existing = fetch_tab(pool, ctx.workspace_id, tab_id)
            .await?
            .ok_or_else(tab_not_found)?;
        let title = match tab_object.get("title").and_then(Value::as_str) {
            Some(title) if !title.is_empty() => title.to_string(),
            Some(_) => return Err(invalid_input("tabs[].title must not be empty")),
            None => tab_existing.title.clone(),
        };
        let position = match tab_object.get("position").and_then(Value::as_f64) {
            Some(position) => position,
            None => tab_existing.position,
        };
        let icon = match tab_object.get("icon") {
            None => tab_existing.icon.clone(),
            Some(Value::Null) => None,
            Some(value) => value.as_str().map(str::to_string),
        };
        let layout_mode = match tab_object.get("layoutMode").and_then(Value::as_str) {
            Some(raw) => validate_enum(Some(raw), LAYOUT_MODES, "tabs[].layoutMode")?
                .unwrap_or(tab_existing.layout_mode.clone()),
            None => tab_existing.layout_mode.clone(),
        };
        sqlx::query(sqlx::AssertSqlSafe(
            "UPDATE core.\"pageLayoutTab\" SET title = $2, position = $3, icon = $4, \
             \"layoutMode\" = $5::core.\"pageLayoutTab_layoutmode_enum\", \"updatedAt\" = now() \
             WHERE id = $1 AND \"workspaceId\" = $6 AND \"deletedAt\" IS NULL",
        ))
        .bind(tab_id)
        .bind(&title)
        .bind(position)
        .bind(&icon)
        .bind(&layout_mode)
        .bind(ctx.workspace_id)
        .execute(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

        if let Some(widgets) = tab_object.get("widgets").and_then(Value::as_array) {
            for widget in widgets {
                let Some(widget_object) = widget.as_object() else {
                    return Err(invalid_input("each widget must be an object"));
                };
                let widget_id = require_uuid(
                    widget_object.get("id").unwrap_or(&Value::Null),
                    "tabs[].widgets[].id",
                )?;
                let widget_existing = fetch_widget(pool, ctx.workspace_id, widget_id)
                    .await?
                    .ok_or_else(widget_not_found)?;
                apply_widget_update(ctx, widget_id, widget, &widget_existing).await?;
            }
        }
    }

    let updated = fetch_layout(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(layout_not_found)?;
    let node = layout_node(pool, ctx.workspace_id, &updated).await?;
    publish_metadata_event(
        ctx,
        "pageLayout",
        MetadataEventType::Updated,
        &updated.id.to_string(),
        Some(page_layout_dto(&existing)),
        Some(node.clone()),
        None,
    )
    .await;
    Ok(node)
}
