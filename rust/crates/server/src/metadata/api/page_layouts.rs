use serde_json::json;
use serde_json::Value;
use sqlx::PgPool;
use std::collections::HashSet;
use uuid::Uuid;

use super::errors::GraphQlError;
use super::events::publish_metadata_event;
use super::handlers::trim_and_collapse_whitespaces;
use super::service::page_layout_dto;
use super::service::page_layout_tab_dto;
use super::service::page_layout_widget_dto;
use super::service::resolve_applications;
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

const WIDGET_CONFIGURATION_TYPES: &[&str] = &[
    "AGGREGATE_CHART",
    "PIE_CHART",
    "BAR_CHART",
    "LINE_CHART",
    "IFRAME",
    "STANDALONE_RICH_TEXT",
    "VIEW",
    "FIELD",
    "FIELDS",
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

fn unsupported_widget_configuration_type(configuration_type: &str) -> Option<&'static str> {
    match configuration_type {
        "VIEW" => Some("View"),
        "FIELDS" => Some("Fields"),
        "TIMELINE" => Some("Timeline"),
        "TASKS" => Some("Tasks"),
        "NOTES" => Some("Notes"),
        "FILES" => Some("Files"),
        "EMAILS" => Some("Emails"),
        "CALENDAR" => Some("Calendar"),
        "FIELD_RICH_TEXT" => Some("Field rich text"),
        "WORKFLOW" => Some("Workflow"),
        "WORKFLOW_VERSION" => Some("Workflow version"),
        "WORKFLOW_RUN" => Some("Workflow run"),
        _ => None,
    }
}

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    match ctx.selection.name.as_str() {
        "getPageLayout" if ctx.is_query => get_page_layout(ctx).await,
        "getPageLayoutTabs" if ctx.is_query => get_page_layout_tabs(ctx).await,
        "getPageLayoutTab" if ctx.is_query => get_page_layout_tab(ctx).await,
        "getPageLayoutWidgets" if ctx.is_query => get_page_layout_widgets(ctx).await,
        "getPageLayoutWidget" if ctx.is_query => get_page_layout_widget(ctx).await,
        "createPageLayout" if !ctx.is_query => create_page_layout(ctx).await,
        "createPageLayoutTab" if !ctx.is_query => create_page_layout_tab(ctx).await,
        "createPageLayoutWidget" if !ctx.is_query => create_page_layout_widget(ctx).await,
        "updatePageLayout" if !ctx.is_query => update_page_layout(ctx).await,
        "updatePageLayoutTab" if !ctx.is_query => update_page_layout_tab(ctx).await,
        "updatePageLayoutWidget" if !ctx.is_query => update_page_layout_widget(ctx).await,
        "updatePageLayoutWithTabsAndWidgets" if !ctx.is_query => {
            update_page_layout_with_tabs_and_widgets(ctx).await
        }
        "destroyPageLayout" if !ctx.is_query => destroy_page_layout(ctx).await,
        "destroyPageLayoutTab" if !ctx.is_query => destroy_page_layout_tab(ctx).await,
        "destroyPageLayoutWidget" if !ctx.is_query => destroy_page_layout_widget(ctx).await,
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

fn layout_id(value: &Value) -> Option<Uuid> {
    Uuid::parse_str(text_of(value).trim()).ok()
}

fn tab_id(value: &Value) -> Option<Uuid> {
    Uuid::parse_str(text_of(value).trim()).ok()
}

fn widget_id(value: &Value) -> Option<Uuid> {
    Uuid::parse_str(text_of(value).trim()).ok()
}

fn not_found(message: String, sub_code: &str) -> GraphQlError {
    GraphQlError::not_found(message)
        .with_rest_sub_code(sub_code)
        .with_user_friendly_message("An error occurred.")
}

fn layout_not_found(requested: &Value) -> GraphQlError {
    not_found(
        format!(
            "Page layout with ID \"{}\" not found",
            text_of(requested).trim()
        ),
        "PAGE_LAYOUT_NOT_FOUND",
    )
}

fn tab_not_found(requested: &Value) -> GraphQlError {
    not_found(
        format!(
            "Page layout tab with ID \"{}\" not found",
            text_of(requested).trim()
        ),
        "PAGE_LAYOUT_TAB_NOT_FOUND",
    )
}

fn widget_not_found(requested: &Value) -> GraphQlError {
    not_found(
        format!(
            "Page layout widget with ID \"{}\" not found",
            text_of(requested).trim()
        ),
        "PAGE_LAYOUT_WIDGET_NOT_FOUND",
    )
}

fn parent_layout_not_found() -> GraphQlError {
    not_found("Page layout not found".to_string(), "PAGE_LAYOUT_NOT_FOUND")
}

fn parent_tab_not_found() -> GraphQlError {
    not_found(
        "Page layout tab not found".to_string(),
        "PAGE_LAYOUT_TAB_NOT_FOUND",
    )
}

fn layout_to_update_not_found() -> GraphQlError {
    not_found(
        "Page layout to update not found".to_string(),
        "PAGE_LAYOUT_NOT_FOUND",
    )
}

fn layout_to_destroy_not_found() -> GraphQlError {
    not_found(
        "Page layout to destroy not found".to_string(),
        "PAGE_LAYOUT_NOT_FOUND",
    )
}

fn tab_to_update_not_found() -> GraphQlError {
    not_found(
        "Page layout tab to update not found".to_string(),
        "PAGE_LAYOUT_TAB_NOT_FOUND",
    )
}

fn tab_to_destroy_not_found() -> GraphQlError {
    not_found(
        "Page layout tab to destroy not found".to_string(),
        "PAGE_LAYOUT_TAB_NOT_FOUND",
    )
}

fn widget_to_destroy_not_found() -> GraphQlError {
    not_found(
        "Page layout widget to destroy not found".to_string(),
        "PAGE_LAYOUT_WIDGET_NOT_FOUND",
    )
}

fn invalid_layout_data(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message).with_extensions(json!({
        "subCode": "INVALID_PAGE_LAYOUT_DATA",
        "userFriendlyMessage": "Invalid page layout data.",
    }))
}

fn invalid_tab_data(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message).with_extensions(json!({
        "subCode": "INVALID_PAGE_LAYOUT_TAB_DATA",
        "userFriendlyMessage": "Invalid page layout tab data.",
    }))
}

fn invalid_widget_data(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message).with_extensions(json!({
        "subCode": "INVALID_PAGE_LAYOUT_WIDGET_DATA",
        "userFriendlyMessage": "Invalid page layout widget data.",
    }))
}

fn text_of(value: &Value) -> String {
    match value {
        Value::String(raw) => raw.clone(),
        Value::Null => "null".to_string(),
        other => other.to_string(),
    }
}

fn validate_widget_configuration(configuration: &Value) -> Result<String, GraphQlError> {
    let Some(object) = configuration.as_object() else {
        return Err(invalid_widget_data("Invalid configuration: not an object"));
    };
    if object.is_empty() {
        return Err(invalid_widget_data("Invalid configuration: not an object"));
    }
    let Some(raw) = object.get("configurationType") else {
        return Err(invalid_widget_data(
            "Invalid configuration: missing configuration type",
        ));
    };
    let configuration_type = text_of(raw);
    if !WIDGET_CONFIGURATION_TYPES.contains(&configuration_type.as_str()) {
        return Err(invalid_widget_data(format!(
            "Invalid configuration type: {configuration_type}"
        )));
    }
    if let Some(label) = unsupported_widget_configuration_type(&configuration_type) {
        return Err(invalid_widget_data(format!(
            "{label} configuration is not supported yet"
        )));
    }
    Ok(configuration_type)
}

fn grid_position_of(position: Option<&Value>) -> Value {
    let grid = position
        .filter(|value| value.get("layoutMode").and_then(Value::as_str) == Some("GRID"))
        .map(|value| {
            json!({
                "row": value.get("row").cloned().unwrap_or(Value::Null),
                "column": value.get("column").cloned().unwrap_or(Value::Null),
                "rowSpan": value.get("rowSpan").cloned().unwrap_or(Value::Null),
                "columnSpan": value.get("columnSpan").cloned().unwrap_or(Value::Null),
            })
        });
    grid.unwrap_or_else(|| json!({"row": 0, "column": 0, "rowSpan": 1, "columnSpan": 12}))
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
         THEN 0 ELSE COALESCE((position->>'row')::int, (\"gridPosition\"->>'row')::int, 0) END, \
         CASE WHEN position->>'layoutMode' = 'VERTICAL_LIST' \
         THEN 0 ELSE COALESCE((position->>'column')::int, (\"gridPosition\"->>'column')::int, 0) END, id"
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
    let requested = argument(ctx, "id");
    let Some(id) = layout_id(&requested) else {
        return Err(layout_not_found(&requested));
    };
    let pool = &ctx.state.core_pool;
    let layout = fetch_layout(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(|| layout_not_found(&requested))?;
    layout_node(pool, ctx.workspace_id, &layout).await
}

async fn get_page_layout_tabs(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let Some(layout_id) = layout_id(&argument(ctx, "pageLayoutId")) else {
        return Ok(Value::Array(Vec::new()));
    };
    let pool = &ctx.state.core_pool;
    let tabs = tabs_of_layout(pool, ctx.workspace_id, layout_id).await?;
    let tab_ids: Vec<Uuid> = tabs.iter().map(|tab| tab.id).collect();
    let widgets = widgets_of_tabs(pool, ctx.workspace_id, &tab_ids).await?;
    Ok(Value::Array(
        tabs.iter().map(|tab| tab_node(tab, &widgets)).collect(),
    ))
}

async fn get_page_layout_tab(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let requested = argument(ctx, "id");
    let Some(id) = tab_id(&requested) else {
        return Err(tab_not_found(&requested));
    };
    let pool = &ctx.state.core_pool;
    let tab = fetch_tab(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(|| tab_not_found(&requested))?;
    let widgets = widgets_of_tabs(pool, ctx.workspace_id, &[tab.id]).await?;
    Ok(tab_node(&tab, &widgets))
}

async fn get_page_layout_widgets(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let Some(tab_id) = tab_id(&argument(ctx, "pageLayoutTabId")) else {
        return Ok(Value::Array(Vec::new()));
    };
    let pool = &ctx.state.core_pool;
    let widgets = widgets_of_tabs(pool, ctx.workspace_id, &[tab_id]).await?;
    Ok(Value::Array(
        widgets.iter().map(page_layout_widget_dto).collect(),
    ))
}

async fn get_page_layout_widget(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let requested = argument(ctx, "id");
    let Some(id) = widget_id(&requested) else {
        return Err(widget_not_found(&requested));
    };
    let pool = &ctx.state.core_pool;
    let widget = fetch_widget(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(|| widget_not_found(&requested))?;
    Ok(page_layout_widget_dto(&widget))
}

async fn create_page_layout(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let input = input_of(ctx);
    let name = trim_and_collapse_whitespaces(
        input
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or_default(),
    );
    if name.is_empty() {
        return Err(invalid_layout_data("Page layout name is required"));
    }
    let layout_type = validate_enum(
        input.get("type").and_then(Value::as_str),
        PAGE_LAYOUT_TYPES,
        "type",
    )?
    .unwrap_or_else(|| "RECORD_PAGE".to_string());
    let object_metadata_id = match input.get("objectMetadataId") {
        None | Some(Value::Null) => None,
        Some(value) => Some(require_uuid(value, "objectMetadataId")?),
    };
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let pool = &ctx.state.core_pool;
    let id = Uuid::new_v4();
    let created = sqlx::query_as::<_, PageLayoutRow>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"pageLayout\" \
         (id, \"universalIdentifier\", name, type, \"objectMetadataId\", \"workspaceId\", \
          \"applicationId\", \"isSystemSideEffect\", \"isFirstTabPinned\") \
         VALUES ($1, $2, $3, $4::core.\"pageLayout_type_enum\", $5, $6, $7, false, true) \
         RETURNING {LAYOUT_COLUMNS}"
    )))
    .bind(id)
    .bind(id)
    .bind(&name)
    .bind(&layout_type)
    .bind(object_metadata_id)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .fetch_one(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let node = layout_node(pool, ctx.workspace_id, &created).await?;
    publish_metadata_event(
        ctx,
        "pageLayout",
        MetadataEventType::Created,
        &created.id.to_string(),
        None,
        Some(node.clone()),
        None,
    )
    .await;
    Ok(node)
}

async fn create_page_layout_tab(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let input = input_of(ctx);
    let Some(raw_title) = input.get("title").and_then(Value::as_str) else {
        return Err(invalid_tab_data("Page layout tab title is required"));
    };
    let title = trim_and_collapse_whitespaces(raw_title);
    let Some(raw_layout_id) = input.get("pageLayoutId").filter(|value| !value.is_null()) else {
        return Err(invalid_tab_data("Page layout ID is required"));
    };
    let page_layout_id = require_uuid(raw_layout_id, "pageLayoutId")?;
    let position = input.get("position").and_then(Value::as_f64).unwrap_or(0.0);
    let layout_mode = validate_enum(
        input.get("layoutMode").and_then(Value::as_str),
        LAYOUT_MODES,
        "layoutMode",
    )?
    .unwrap_or_else(|| "GRID".to_string());
    let pool = &ctx.state.core_pool;
    if fetch_layout(pool, ctx.workspace_id, page_layout_id)
        .await?
        .is_none()
    {
        return Err(parent_layout_not_found());
    }
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let id = Uuid::new_v4();
    let created = sqlx::query_as::<_, PageLayoutTabRow>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"pageLayoutTab\" \
         (id, \"universalIdentifier\", title, position, \"pageLayoutId\", icon, \"layoutMode\", \
          \"workspaceId\", \"applicationId\", \"isActive\", \"isSystemSideEffect\") \
         VALUES ($1, $2, $3, $4, $5, NULL, $6::core.\"pageLayoutTab_layoutmode_enum\", $7, $8, \
          true, false) RETURNING {TAB_COLUMNS}"
    )))
    .bind(id)
    .bind(id)
    .bind(&title)
    .bind(position)
    .bind(page_layout_id)
    .bind(&layout_mode)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .fetch_one(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let widgets = widgets_of_tabs(pool, ctx.workspace_id, &[created.id]).await?;
    let node = tab_node(&created, &widgets);
    publish_metadata_event(
        ctx,
        "pageLayoutTab",
        MetadataEventType::Created,
        &created.id.to_string(),
        None,
        Some(node.clone()),
        None,
    )
    .await;
    Ok(node)
}

async fn create_page_layout_widget(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let input = input_of(ctx);
    let Some(raw_tab_id) = input
        .get("pageLayoutTabId")
        .filter(|value| !value.is_null())
    else {
        return Err(invalid_widget_data("Page layout tab ID is required"));
    };
    let page_layout_tab_id = require_uuid(raw_tab_id, "pageLayoutTabId")?;
    let Some(raw_title) = input.get("title").and_then(Value::as_str) else {
        return Err(invalid_widget_data("Page layout widget title is required"));
    };
    let title = trim_and_collapse_whitespaces(raw_title);
    let Some(raw_type) = input.get("type").and_then(Value::as_str) else {
        return Err(invalid_widget_data("Page layout widget type is required"));
    };
    let widget_type = validate_enum(Some(raw_type), WIDGET_TYPES, "type")?
        .ok_or_else(|| invalid_widget_data("Page layout widget type is required"))?;
    let object_metadata_id = match input.get("objectMetadataId") {
        None | Some(Value::Null) => None,
        Some(value) => Some(require_uuid(value, "objectMetadataId")?),
    };
    let Some(configuration) = input.get("configuration").filter(|value| !value.is_null()) else {
        return Err(invalid_widget_data("Invalid configuration: not an object"));
    };
    validate_widget_configuration(configuration)?;
    let position = input
        .get("position")
        .filter(|value| !value.is_null())
        .cloned();
    let grid_position = grid_position_of(position.as_ref());
    let pool = &ctx.state.core_pool;
    if fetch_tab(pool, ctx.workspace_id, page_layout_tab_id)
        .await?
        .is_none()
    {
        return Err(parent_tab_not_found());
    }
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let id = Uuid::new_v4();
    let created = sqlx::query_as::<_, PageLayoutWidgetRow>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"pageLayoutWidget\" \
         (id, \"universalIdentifier\", \"pageLayoutTabId\", title, type, \"objectMetadataId\", \
          position, \"gridPosition\", configuration, \"conditionalDisplay\", \
          \"conditionalAvailabilityExpression\", \"workspaceId\", \"applicationId\", \"isActive\", \
          \"isSystemSideEffect\") \
         VALUES ($1, $2, $3, $4, $5::core.\"pageLayoutWidget_type_enum\", $6, $7, $8, $9, NULL, \
          NULL, $10, $11, true, false) RETURNING {WIDGET_COLUMNS}"
    )))
    .bind(id)
    .bind(id)
    .bind(page_layout_tab_id)
    .bind(&title)
    .bind(&widget_type)
    .bind(object_metadata_id)
    .bind(&position)
    .bind(&grid_position)
    .bind(configuration)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .fetch_one(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let node = page_layout_widget_dto(&created);
    publish_metadata_event(
        ctx,
        "pageLayoutWidget",
        MetadataEventType::Created,
        &created.id.to_string(),
        None,
        Some(node.clone()),
        None,
    )
    .await;
    Ok(node)
}

async fn destroy_page_layout(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let requested = argument(ctx, "id");
    let Some(id) = layout_id(&requested) else {
        return Err(layout_to_destroy_not_found());
    };
    let pool = &ctx.state.core_pool;
    let existing = fetch_layout(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(layout_to_destroy_not_found)?;
    sqlx::query("DELETE FROM core.\"pageLayout\" WHERE id = $1 AND \"workspaceId\" = $2")
        .bind(id)
        .bind(ctx.workspace_id)
        .execute(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    publish_metadata_event(
        ctx,
        "pageLayout",
        MetadataEventType::Deleted,
        &id.to_string(),
        Some(page_layout_dto(&existing)),
        None,
        None,
    )
    .await;
    Ok(json!(true))
}

async fn destroy_page_layout_tab(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let requested = argument(ctx, "id");
    let Some(id) = tab_id(&requested) else {
        return Err(tab_to_destroy_not_found());
    };
    let pool = &ctx.state.core_pool;
    let existing = fetch_tab(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(tab_to_destroy_not_found)?;
    sqlx::query("DELETE FROM core.\"pageLayoutTab\" WHERE id = $1 AND \"workspaceId\" = $2")
        .bind(id)
        .bind(ctx.workspace_id)
        .execute(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    publish_metadata_event(
        ctx,
        "pageLayoutTab",
        MetadataEventType::Deleted,
        &id.to_string(),
        Some(page_layout_tab_dto(&existing)),
        None,
        None,
    )
    .await;
    Ok(json!(true))
}

async fn destroy_page_layout_widget(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let requested = argument(ctx, "id");
    let Some(id) = widget_id(&requested) else {
        return Err(widget_to_destroy_not_found());
    };
    let pool = &ctx.state.core_pool;
    let existing = fetch_widget(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(widget_to_destroy_not_found)?;
    sqlx::query("DELETE FROM core.\"pageLayoutWidget\" WHERE id = $1 AND \"workspaceId\" = $2")
        .bind(id)
        .bind(ctx.workspace_id)
        .execute(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    publish_metadata_event(
        ctx,
        "pageLayoutWidget",
        MetadataEventType::Deleted,
        &id.to_string(),
        Some(page_layout_widget_dto(&existing)),
        None,
        None,
    )
    .await;
    Ok(json!(true))
}

async fn update_page_layout(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let requested = argument(ctx, "id");
    let Some(id) = layout_id(&requested) else {
        return Err(layout_to_update_not_found());
    };
    let input = input_of(ctx);
    let pool = &ctx.state.core_pool;
    let existing = fetch_layout(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(layout_to_update_not_found)?;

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
    .ok_or_else(layout_to_update_not_found)?;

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
    let requested = argument(ctx, "id");
    let Some(id) = tab_id(&requested) else {
        return Err(tab_to_update_not_found());
    };
    let input = input_of(ctx);
    let pool = &ctx.state.core_pool;
    let existing = fetch_tab(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(tab_to_update_not_found)?;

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
    .ok_or_else(tab_to_update_not_found)?;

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
        .ok_or_else(|| widget_not_found(&json!(id.to_string())))
}

async fn update_page_layout_widget(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let requested = argument(ctx, "id");
    let Some(id) = widget_id(&requested) else {
        return Err(widget_not_found(&requested));
    };
    let input = input_of(ctx);
    let pool = &ctx.state.core_pool;
    let existing = fetch_widget(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(|| widget_not_found(&requested))?;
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

async fn insert_layout_tab(
    ctx: &OperationContext<'_>,
    layout_id: Uuid,
    id: Uuid,
    application_id: Uuid,
    input: &Value,
) -> Result<(), GraphQlError> {
    let title = match input.get("title").and_then(Value::as_str) {
        Some(title) if !title.trim().is_empty() => trim_and_collapse_whitespaces(title),
        _ => return Err(invalid_tab_data("Page layout tab title is required")),
    };
    let position = input.get("position").and_then(Value::as_f64).unwrap_or(0.0);
    let icon = input
        .get("icon")
        .and_then(Value::as_str)
        .map(str::to_string);
    let layout_mode = validate_enum(
        input.get("layoutMode").and_then(Value::as_str),
        LAYOUT_MODES,
        "tabs[].layoutMode",
    )?
    .unwrap_or_else(|| "GRID".to_string());
    sqlx::query(sqlx::AssertSqlSafe(
        "INSERT INTO core.\"pageLayoutTab\" \
         (id, \"universalIdentifier\", title, position, \"pageLayoutId\", icon, \"layoutMode\", \
          \"workspaceId\", \"applicationId\", \"isActive\", \"isSystemSideEffect\") \
         VALUES ($1, $2, $3, $4, $5, $6, $7::core.\"pageLayoutTab_layoutmode_enum\", $8, $9, \
          true, false)",
    ))
    .bind(id)
    .bind(id)
    .bind(&title)
    .bind(position)
    .bind(layout_id)
    .bind(&icon)
    .bind(&layout_mode)
    .bind(ctx.workspace_id)
    .bind(application_id)
    .execute(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(())
}

async fn insert_layout_widget(
    ctx: &OperationContext<'_>,
    tab_id: Uuid,
    id: Uuid,
    application_id: Uuid,
    input: &Value,
) -> Result<(), GraphQlError> {
    let title = match input.get("title").and_then(Value::as_str) {
        Some(title) if !title.trim().is_empty() => trim_and_collapse_whitespaces(title),
        _ => return Err(invalid_widget_data("Page layout widget title is required")),
    };
    let raw_type = match input.get("type").and_then(Value::as_str) {
        Some(raw) => raw,
        None => return Err(invalid_widget_data("Page layout widget type is required")),
    };
    let widget_type = validate_enum(Some(raw_type), WIDGET_TYPES, "tabs[].widgets[].type")?
        .ok_or_else(|| invalid_widget_data("Page layout widget type is required"))?;
    let object_metadata_id = match input.get("objectMetadataId") {
        None | Some(Value::Null) => None,
        Some(value) => Some(require_uuid(value, "objectMetadataId")?),
    };
    let configuration = match input.get("configuration") {
        Some(value) if value.is_object() => value.clone(),
        _ => return Err(invalid_widget_data("Invalid configuration: not an object")),
    };
    validate_widget_configuration(&configuration)?;
    let position = input
        .get("position")
        .filter(|value| !value.is_null())
        .cloned();
    let grid_position = grid_position_of(position.as_ref());
    let conditional_display = input
        .get("conditionalDisplay")
        .filter(|value| !value.is_null())
        .cloned();
    let conditional_availability_expression = input
        .get("conditionalAvailabilityExpression")
        .and_then(Value::as_str)
        .map(str::to_string);
    sqlx::query(sqlx::AssertSqlSafe(
        "INSERT INTO core.\"pageLayoutWidget\" \
         (id, \"universalIdentifier\", \"pageLayoutTabId\", title, type, \"objectMetadataId\", \
          position, \"gridPosition\", configuration, \"conditionalDisplay\", \
          \"conditionalAvailabilityExpression\", \"workspaceId\", \"applicationId\", \"isActive\", \
          \"isSystemSideEffect\") \
         VALUES ($1, $2, $3, $4, $5::core.\"pageLayoutWidget_type_enum\", $6, $7, $8, $9, $10, \
          $11, $12, $13, true, false)",
    ))
    .bind(id)
    .bind(id)
    .bind(tab_id)
    .bind(&title)
    .bind(&widget_type)
    .bind(object_metadata_id)
    .bind(&position)
    .bind(&grid_position)
    .bind(&configuration)
    .bind(&conditional_display)
    .bind(&conditional_availability_expression)
    .bind(ctx.workspace_id)
    .bind(application_id)
    .execute(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(())
}

async fn remove_layout_tab(
    ctx: &OperationContext<'_>,
    tab: &PageLayoutTabRow,
    workspace_custom_application_id: Uuid,
) -> Result<(), GraphQlError> {
    let pool = &ctx.state.core_pool;
    if tab.application_id == workspace_custom_application_id && !tab.is_system_side_effect {
        sqlx::query("DELETE FROM core.\"pageLayoutTab\" WHERE id = $1 AND \"workspaceId\" = $2")
            .bind(tab.id)
            .bind(ctx.workspace_id)
            .execute(pool)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;
        return Ok(());
    }
    sqlx::query(
        "UPDATE core.\"pageLayoutTab\" SET \"isActive\" = false, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(tab.id)
    .bind(ctx.workspace_id)
    .execute(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(())
}

async fn remove_layout_widget(
    ctx: &OperationContext<'_>,
    widget: &PageLayoutWidgetRow,
    workspace_custom_application_id: Uuid,
) -> Result<(), GraphQlError> {
    let pool = &ctx.state.core_pool;
    if widget.application_id == workspace_custom_application_id && !widget.is_system_side_effect {
        sqlx::query("DELETE FROM core.\"pageLayoutWidget\" WHERE id = $1 AND \"workspaceId\" = $2")
            .bind(widget.id)
            .bind(ctx.workspace_id)
            .execute(pool)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;
        return Ok(());
    }
    sqlx::query(
        "UPDATE core.\"pageLayoutWidget\" SET \"isActive\" = false, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(widget.id)
    .bind(ctx.workspace_id)
    .execute(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(())
}

async fn update_page_layout_with_tabs_and_widgets(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    assert_layouts_write(ctx).await?;
    let requested = argument(ctx, "id");
    let Some(id) = layout_id(&requested) else {
        return Err(layout_not_found(&requested));
    };
    let input = input_of(ctx);
    let pool = &ctx.state.core_pool;
    let existing = fetch_layout(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(|| layout_not_found(&requested))?;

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

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let existing_tabs = tabs_of_layout(pool, ctx.workspace_id, id).await?;
    let existing_tab_ids: Vec<Uuid> = existing_tabs.iter().map(|tab| tab.id).collect();
    let existing_widgets = widgets_of_tabs(pool, ctx.workspace_id, &existing_tab_ids).await?;
    let mut submitted_tab_ids: HashSet<Uuid> = HashSet::new();
    let mut submitted_widget_ids: HashSet<Uuid> = HashSet::new();

    for tab in &tabs {
        let Some(tab_object) = tab.as_object() else {
            return Err(invalid_input("each tab must be an object"));
        };
        let tab_id = require_uuid(tab_object.get("id").unwrap_or(&Value::Null), "tabs[].id")?;
        submitted_tab_ids.insert(tab_id);
        let current = fetch_tab(pool, ctx.workspace_id, tab_id).await?;
        let layout_mode = match tab_object.get("layoutMode").and_then(Value::as_str) {
            Some(raw) => validate_enum(Some(raw), LAYOUT_MODES, "tabs[].layoutMode")?,
            None => None,
        };
        match &current {
            Some(tab_existing) => {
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
                let layout_mode = layout_mode.unwrap_or(tab_existing.layout_mode.clone());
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
            }
            None => {
                insert_layout_tab(ctx, id, tab_id, applications.custom_id, tab).await?;
            }
        }

        if let Some(widgets) = tab_object.get("widgets").and_then(Value::as_array) {
            for widget in widgets {
                if widget.as_object().is_none() {
                    return Err(invalid_input("each widget must be an object"));
                }
                let widget_id = require_uuid(
                    widget.get("id").unwrap_or(&Value::Null),
                    "tabs[].widgets[].id",
                )?;
                submitted_widget_ids.insert(widget_id);
                let widget_existing = fetch_widget(pool, ctx.workspace_id, widget_id).await?;
                match &widget_existing {
                    Some(existing) => {
                        apply_widget_update(ctx, widget_id, widget, existing).await?;
                    }
                    None => {
                        insert_layout_widget(
                            ctx,
                            tab_id,
                            widget_id,
                            applications.custom_id,
                            widget,
                        )
                        .await?;
                    }
                }
            }
        }
    }

    for tab in &existing_tabs {
        if !submitted_tab_ids.contains(&tab.id) {
            remove_layout_tab(ctx, tab, applications.custom_id).await?;
        }
    }
    for widget in &existing_widgets {
        if submitted_widget_ids.contains(&widget.id) {
            continue;
        }
        if !submitted_tab_ids.contains(&widget.page_layout_tab_id) {
            continue;
        }
        remove_layout_widget(ctx, widget, applications.custom_id).await?;
    }

    let updated = fetch_layout(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(|| layout_not_found(&requested))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::api::errors::{BAD_USER_INPUT, NOT_FOUND};

    fn graphql_extension_keys(error: &GraphQlError) -> Vec<String> {
        let mut keys: Vec<String> = error.to_json()["extensions"]
            .as_object()
            .expect("the extensions are an object")
            .keys()
            .cloned()
            .collect();

        keys.sort();
        keys
    }

    #[test]
    fn read_root_not_found_errors_carry_the_reference_envelope() {
        for (error, sub_code) in [
            (
                layout_not_found(&json!("not-a-uuid")),
                "PAGE_LAYOUT_NOT_FOUND",
            ),
            (tab_not_found(&json!("abc")), "PAGE_LAYOUT_TAB_NOT_FOUND"),
            (
                widget_not_found(&json!("not-a-uuid")),
                "PAGE_LAYOUT_WIDGET_NOT_FOUND",
            ),
        ] {
            assert_eq!(error.code, NOT_FOUND, "{sub_code}");
            assert_eq!(error.extensions["subCode"], sub_code, "{sub_code}");

            let payload = error.to_json();

            assert_eq!(
                graphql_extension_keys(&error),
                ["code", "userFriendlyMessage"]
            );
            assert_eq!(payload["extensions"]["subCode"], Value::Null);
            assert_eq!(payload["extensions"]["code"], NOT_FOUND);
            assert_eq!(
                payload["extensions"]["userFriendlyMessage"],
                "An error occurred."
            );
        }

        assert_eq!(
            layout_not_found(&json!("  not-a-uuid  ")).message,
            "Page layout with ID \"not-a-uuid\" not found"
        );
        assert_eq!(
            tab_not_found(&json!(null)).message,
            "Page layout tab with ID \"null\" not found"
        );
        assert_eq!(
            widget_not_found(&json!("abc")).message,
            "Page layout widget with ID \"abc\" not found"
        );
    }

    #[test]
    fn read_root_ids_stay_opaque_strings_like_the_reference() {
        let uuid = "11111111-1111-1111-1111-111111111111";

        assert_eq!(layout_id(&json!(uuid)), Uuid::parse_str(uuid).ok());
        assert_eq!(
            tab_id(&json!(format!("  {uuid} "))),
            Uuid::parse_str(uuid).ok()
        );
        assert_eq!(widget_id(&json!(uuid)), Uuid::parse_str(uuid).ok());

        for requested in [json!("not-a-uuid"), json!("abc"), json!(null), json!(42)] {
            assert_eq!(layout_id(&requested), None, "{requested}");
            assert_eq!(tab_id(&requested), None, "{requested}");
            assert_eq!(widget_id(&requested), None, "{requested}");
        }
    }

    #[test]
    fn write_root_not_found_messages_come_from_the_upstream_utils() {
        for (error, message, sub_code) in [
            (
                parent_layout_not_found(),
                "Page layout not found",
                "PAGE_LAYOUT_NOT_FOUND",
            ),
            (
                parent_tab_not_found(),
                "Page layout tab not found",
                "PAGE_LAYOUT_TAB_NOT_FOUND",
            ),
            (
                layout_to_update_not_found(),
                "Page layout to update not found",
                "PAGE_LAYOUT_NOT_FOUND",
            ),
            (
                layout_to_destroy_not_found(),
                "Page layout to destroy not found",
                "PAGE_LAYOUT_NOT_FOUND",
            ),
            (
                tab_to_update_not_found(),
                "Page layout tab to update not found",
                "PAGE_LAYOUT_TAB_NOT_FOUND",
            ),
            (
                tab_to_destroy_not_found(),
                "Page layout tab to destroy not found",
                "PAGE_LAYOUT_TAB_NOT_FOUND",
            ),
            (
                widget_to_destroy_not_found(),
                "Page layout widget to destroy not found",
                "PAGE_LAYOUT_WIDGET_NOT_FOUND",
            ),
        ] {
            assert_eq!(error.message, message);
            assert_eq!(error.code, NOT_FOUND, "{message}");
            assert_eq!(error.extensions["subCode"], sub_code, "{message}");
            assert_eq!(
                graphql_extension_keys(&error),
                ["code", "userFriendlyMessage"]
            );
        }
    }

    #[test]
    fn widget_configuration_rejects_the_cases_the_reference_rejects() {
        for (configuration, message) in [
            (json!("chart"), "Invalid configuration: not an object"),
            (json!([]), "Invalid configuration: not an object"),
            (json!(null), "Invalid configuration: not an object"),
            (json!(42), "Invalid configuration: not an object"),
            (json!({}), "Invalid configuration: not an object"),
            (
                json!({ "title": "t" }),
                "Invalid configuration: missing configuration type",
            ),
            (
                json!({ "configurationType": "NOT_A_TYPE" }),
                "Invalid configuration type: NOT_A_TYPE",
            ),
            (
                json!({ "configurationType": null }),
                "Invalid configuration type: null",
            ),
            (
                json!({ "configurationType": "VIEW" }),
                "View configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "FIELDS" }),
                "Fields configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "TIMELINE" }),
                "Timeline configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "TASKS" }),
                "Tasks configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "NOTES" }),
                "Notes configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "FILES" }),
                "Files configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "EMAILS" }),
                "Emails configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "CALENDAR" }),
                "Calendar configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "FIELD_RICH_TEXT" }),
                "Field rich text configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "WORKFLOW" }),
                "Workflow configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "WORKFLOW_VERSION" }),
                "Workflow version configuration is not supported yet",
            ),
            (
                json!({ "configurationType": "WORKFLOW_RUN" }),
                "Workflow run configuration is not supported yet",
            ),
        ] {
            let error = validate_widget_configuration(&configuration)
                .err()
                .unwrap_or_else(|| panic!("{configuration} must be rejected"));
            assert_eq!(error.message, message, "{configuration}");
            assert_eq!(error.code, BAD_USER_INPUT, "{configuration}");
            assert_eq!(
                error.extensions["subCode"], "INVALID_PAGE_LAYOUT_WIDGET_DATA",
                "{configuration}"
            );
        }
    }

    #[test]
    fn widget_configuration_accepts_the_types_the_reference_validates() {
        for configuration_type in [
            "AGGREGATE_CHART",
            "PIE_CHART",
            "BAR_CHART",
            "LINE_CHART",
            "IFRAME",
            "STANDALONE_RICH_TEXT",
            "FIELD",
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
        ] {
            let configuration =
                json!({ "configurationType": configuration_type, "maxDecimalScale": 2 });
            assert_eq!(
                validate_widget_configuration(&configuration)
                    .ok()
                    .as_deref(),
                Some(configuration_type),
                "{configuration_type}"
            );
        }
    }

    #[test]
    fn grid_position_follows_the_reference_legacy_default() {
        assert_eq!(
            grid_position_of(None),
            json!({ "row": 0, "column": 0, "rowSpan": 1, "columnSpan": 12 })
        );
        assert_eq!(
            grid_position_of(Some(&json!({ "layoutMode": "VERTICAL_LIST" }))),
            json!({ "row": 0, "column": 0, "rowSpan": 1, "columnSpan": 12 })
        );
        assert_eq!(
            grid_position_of(Some(
                &json!({ "layoutMode": "GRID", "row": 3, "column": 4 })
            )),
            json!({ "row": 3, "column": 4, "rowSpan": null, "columnSpan": null })
        );
        assert_eq!(
            grid_position_of(Some(&json!({
                "layoutMode": "GRID",
                "row": 1,
                "column": 2,
                "rowSpan": 3,
                "columnSpan": 4
            }))),
            json!({ "row": 1, "column": 2, "rowSpan": 3, "columnSpan": 4 })
        );
    }
}
