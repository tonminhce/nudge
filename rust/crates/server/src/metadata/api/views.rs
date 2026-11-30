use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde_json::{json, Map, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::events::gate::MetadataEventType;

use super::errors::GraphQlError;
use super::events::publish_metadata_event;
use super::handlers::trim_and_collapse_whitespaces;
use super::input::{optional_string, require_string};
use super::service::{
    format_timestamp, input_argument, inputs_argument, load_flat_maps, relation_type_of,
    resolve_applications, resolve_view_name, view_field_dto, view_filter_dto,
    view_filter_group_dto, view_sort_dto, OperationContext, ViewFieldRow, ViewFilterGroupRow,
    ViewFilterRow, ViewSortRow,
};

const VIEW_TYPES: &[&str] = &[
    "TABLE",
    "KANBAN",
    "CALENDAR",
    "LIST",
    "FIELDS_WIDGET",
    "TABLE_WIDGET",
    "KANBAN_WIDGET",
    "LIST_WIDGET",
    "CALENDAR_WIDGET",
];
const VIEW_KEYS: &[&str] = &["INDEX"];
const VIEW_VISIBILITIES: &[&str] = &["WORKSPACE", "UNLISTED"];
const OPEN_RECORD_IN: &[&str] = &["SIDE_PANEL", "RECORD_PAGE"];
const CALENDAR_LAYOUTS: &[&str] = &["DAY", "WEEK", "MONTH"];
const AGGREGATE_OPERATIONS: &[&str] = &[
    "MIN",
    "MAX",
    "AVG",
    "SUM",
    "COUNT",
    "COUNT_UNIQUE_VALUES",
    "COUNT_EMPTY",
    "COUNT_NOT_EMPTY",
    "COUNT_TRUE",
    "COUNT_FALSE",
    "PERCENTAGE_EMPTY",
    "PERCENTAGE_NOT_EMPTY",
];
const FILTER_OPERANDS: &[&str] = &[
    "IS",
    "IS_NOT_NULL",
    "IS_NOT",
    "LESS_THAN_OR_EQUAL",
    "GREATER_THAN_OR_EQUAL",
    "IS_BEFORE",
    "IS_AFTER",
    "CONTAINS",
    "DOES_NOT_CONTAIN",
    "IS_EMPTY",
    "IS_NOT_EMPTY",
    "IS_RELATIVE",
    "IS_IN_PAST",
    "IS_IN_FUTURE",
    "IS_TODAY",
    "VECTOR_SEARCH",
];
const SORT_DIRECTIONS: &[&str] = &["ASC", "DESC"];
const LOGICAL_OPERATORS: &[&str] = &["AND", "OR", "NOT"];
const GROUP_LOAD_LIMITS: &[i64] = &[8, 25, 50, 100];
const DEFAULT_GROUP_LOAD_LIMIT: i64 = 8;
const VIEW_GROUP_VISIBLE_OPTIONS_MAX: i64 = 40;
const DEFAULT_VIEW_FIELD_SIZE: i32 = 100;

const VIEW_NODE_COLUMNS: &str = concat!(
    "id, name, key::text AS key, \"objectMetadataId\" AS object_metadata_id, position, ",
    "type::text AS view_type, icon, visibility::text AS visibility, ",
    "\"isCompact\" AS is_compact, \"openRecordIn\"::text AS open_record_in, ",
    "\"kanbanAggregateOperation\"::text AS kanban_aggregate_operation, ",
    "\"kanbanAggregateOperationFieldMetadataId\" AS kanban_aggregate_operation_field_metadata_id, ",
    "\"anyFieldFilterValue\" AS any_field_filter_value, ",
    "\"calendarLayout\"::text AS calendar_layout, ",
    "\"calendarFieldMetadataId\" AS calendar_field_metadata_id, ",
    "\"calendarEndFieldMetadataId\" AS calendar_end_field_metadata_id, ",
    "\"mainGroupByFieldMetadataId\" AS main_group_by_field_metadata_id, ",
    "\"shouldHideEmptyGroups\" AS should_hide_empty_groups, ",
    "\"shouldDisplayGroupsAsTabs\" AS should_display_groups_as_tabs, ",
    "\"kanbanColumnWidth\" AS kanban_column_width, \"groupLoadLimit\" AS group_load_limit, ",
    "\"isActive\" AS is_active, \"universalIdentifier\" AS universal_identifier, ",
    "\"applicationId\" AS application_id, \"createdAt\" AS created_at, ",
    "\"updatedAt\" AS updated_at, \"createdByUserWorkspaceId\" AS created_by_user_workspace_id, ",
    "\"overrides\", ",
    "(SELECT application.\"universalIdentifier\" FROM core.\"application\" application ",
    "WHERE application.\"id\" = core.view.\"applicationId\") ",
    "AS application_universal_identifier, ",
    "(SELECT o.\"labelSingular\" FROM core.\"objectMetadata\" o ",
    "WHERE o.id = core.view.\"objectMetadataId\") AS object_label_singular, ",
    "(SELECT o.\"labelPlural\" FROM core.\"objectMetadata\" o ",
    "WHERE o.id = core.view.\"objectMetadataId\") AS object_label_plural"
);

const VIEW_FIELD_NODE_COLUMNS: &str = concat!(
    "id, \"fieldMetadataId\" AS field_metadata_id, \"viewId\" AS view_id, ",
    "\"isVisible\" AS is_visible, position, size, \"isActive\" AS is_active, ",
    "\"isCanonical\" AS is_canonical, ",
    "\"aggregateOperation\"::text AS aggregate_operation, ",
    "\"viewFieldGroupId\" AS view_field_group_id, ",
    "\"relationTargetFieldMetadataId\" AS relation_target_field_metadata_id"
);

const VIEW_FILTER_NODE_COLUMNS: &str = concat!(
    "id, \"fieldMetadataId\" AS field_metadata_id, operand::text AS operand, value, ",
    "\"viewFilterGroupId\" AS view_filter_group_id, ",
    "COALESCE(\"positionInViewFilterGroup\", 0) AS position, ",
    "\"subFieldName\" AS sub_field_name, \"viewId\" AS view_id, ",
    "\"relationTargetFieldMetadataId\" AS relation_target_field_metadata_id"
);

const VIEW_SORT_NODE_COLUMNS: &str = concat!(
    "id, \"fieldMetadataId\" AS field_metadata_id, direction::text AS direction, ",
    "\"viewId\" AS view_id, \"subFieldName\" AS sub_field_name, ",
    "\"relationTargetFieldMetadataId\" AS relation_target_field_metadata_id, ",
    "0::double precision AS position"
);

#[derive(sqlx::FromRow)]
struct ViewNodeRow {
    id: Uuid,
    name: String,
    key: Option<String>,
    object_metadata_id: Uuid,
    position: f64,
    view_type: String,
    icon: String,
    visibility: String,
    is_compact: bool,
    open_record_in: String,
    kanban_aggregate_operation: Option<String>,
    kanban_aggregate_operation_field_metadata_id: Option<Uuid>,
    any_field_filter_value: Option<String>,
    calendar_layout: Option<String>,
    calendar_field_metadata_id: Option<Uuid>,
    calendar_end_field_metadata_id: Option<Uuid>,
    main_group_by_field_metadata_id: Option<Uuid>,
    should_hide_empty_groups: bool,
    should_display_groups_as_tabs: bool,
    kanban_column_width: Option<i32>,
    group_load_limit: i32,
    is_active: bool,
    universal_identifier: Uuid,
    application_id: Uuid,
    created_by_user_workspace_id: Option<Uuid>,
    overrides: Option<Value>,
    application_universal_identifier: Option<Uuid>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    object_label_singular: Option<String>,
    object_label_plural: Option<String>,
}

fn uuid_text(value: Option<Uuid>) -> Value {
    value
        .map(|value| Value::String(value.to_string()))
        .unwrap_or(Value::Null)
}

fn view_node_dto(view: &ViewNodeRow) -> Value {
    json!({
        "id": view.id.to_string(),
        "name": resolve_view_name(
            &view.name,
            view.object_label_singular.as_deref(),
            view.object_label_plural.as_deref(),
        ),
        "key": view.key,
        "objectMetadataId": view.object_metadata_id.to_string(),
        "position": view.position,
        "type": view.view_type,
        "icon": view.icon,
        "visibility": view.visibility,
        "isCompact": view.is_compact,
        "openRecordIn": view.open_record_in,
        "kanbanAggregateOperation": view.kanban_aggregate_operation,
        "kanbanAggregateOperationFieldMetadataId":
            uuid_text(view.kanban_aggregate_operation_field_metadata_id),
        "anyFieldFilterValue": view.any_field_filter_value,
        "calendarLayout": view.calendar_layout,
        "calendarFieldMetadataId": uuid_text(view.calendar_field_metadata_id),
        "calendarEndFieldMetadataId": uuid_text(view.calendar_end_field_metadata_id),
        "mainGroupByFieldMetadataId": uuid_text(view.main_group_by_field_metadata_id),
        "shouldHideEmptyGroups": view.should_hide_empty_groups,
        "shouldDisplayGroupsAsTabs": view.should_display_groups_as_tabs,
        "kanbanColumnWidth": view.kanban_column_width,
        "groupLoadLimit": view.group_load_limit,
        "isActive": view.is_active,
        "universalIdentifier": view.universal_identifier.to_string(),
        "applicationId": view.application_id.to_string(),
        "applicationUniversalIdentifier": uuid_text(view.application_universal_identifier),
        "createdByUserWorkspaceId": uuid_text(view.created_by_user_workspace_id),
        "overrides": view.overrides,
        "createdAt": format_timestamp(view.created_at),
        "updatedAt": format_timestamp(view.updated_at),
    })
}

async fn view_node_dto_with_groups(
    ctx: &OperationContext<'_>,
    view: &ViewNodeRow,
) -> Result<Value, GraphQlError> {
    let groups: Vec<ViewGroupRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_GROUP_NODE_COLUMNS} FROM core.\"viewGroup\" WHERE \"workspaceId\" = $1 \
         AND \"viewId\" = $2 AND \"deletedAt\" IS NULL ORDER BY position, id"
    )))
    .bind(ctx.workspace_id)
    .bind(view.id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let mut dto = view_node_dto(view);
    dto["viewGroups"] = Value::Array(groups.iter().map(view_group_dto).collect());
    Ok(dto)
}

fn invalid_view_data(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message).with_sub_code("INVALID_VIEW_DATA")
}

pub(super) fn argument_text(ctx: &OperationContext<'_>, name: &str) -> Option<String> {
    ctx.selection
        .argument(name)
        .or_else(|| ctx.variables.get(name))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn input_of(ctx: &OperationContext<'_>) -> Map<String, Value> {
    input_argument(ctx.selection, ctx.variables)
        .as_object()
        .cloned()
        .unwrap_or_default()
}

fn inputs_of(ctx: &OperationContext<'_>) -> Result<Vec<Map<String, Value>>, GraphQlError> {
    let invalid = || GraphQlError::user_input("inputs must be an array of objects");
    let entries = inputs_argument(ctx.selection, ctx.variables);

    if entries.is_empty() {
        return Err(invalid());
    }

    entries
        .iter()
        .map(|entry| entry.as_object().cloned().ok_or_else(invalid))
        .collect()
}

fn merged_update(input: &Map<String, Value>) -> Map<String, Value> {
    let mut merged = input.clone();

    if let Some(Value::Object(update)) = input.get("update") {
        for (key, value) in update {
            merged.insert(key.clone(), value.clone());
        }
    }

    merged
}

fn optional_bool(input: &Map<String, Value>, field: &str) -> Result<Option<bool>, GraphQlError> {
    match input.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(GraphQlError::validation(format!(
            "Field \"{field}\" must be a boolean"
        ))),
    }
}

fn optional_number(input: &Map<String, Value>, field: &str) -> Result<Option<f64>, GraphQlError> {
    match input.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_f64()
            .map(Some)
            .ok_or_else(|| GraphQlError::validation(format!("Field \"{field}\" must be a number"))),
    }
}

fn optional_uuid(input: &Map<String, Value>, field: &str) -> Result<Option<Uuid>, GraphQlError> {
    let Some(raw) = optional_string(input, field)? else {
        return Ok(None);
    };
    let raw = raw.trim().to_string();
    if raw.is_empty() {
        return Ok(None);
    }

    Uuid::parse_str(&raw)
        .map(Some)
        .map_err(|_| GraphQlError::validation(format!("Field \"{field}\" must be a UUID")))
}

fn enum_value(
    input: &Map<String, Value>,
    field: &str,
    allowed: &[&str],
) -> Result<Option<String>, GraphQlError> {
    let Some(raw) = optional_string(input, field)? else {
        return Ok(None);
    };
    let raw = raw.trim().to_string();
    if raw.is_empty() {
        return Ok(None);
    }
    if !allowed.contains(&raw.as_str()) {
        return Err(invalid_view_data(format!(
            "Field \"{field}\" must be one of {}",
            allowed.join(", ")
        )));
    }

    Ok(Some(raw))
}

fn defaulted_enum(
    input: &Map<String, Value>,
    field: &str,
    allowed: &[&str],
    fallback: &str,
) -> Result<String, GraphQlError> {
    Ok(enum_value(input, field, allowed)?.unwrap_or_else(|| fallback.to_string()))
}

#[derive(sqlx::FromRow)]
struct ViewOwnerRow {
    object_metadata_id: Uuid,
    application_id: Uuid,
    main_group_by_field_metadata_id: Option<Uuid>,
    visibility: String,
    created_by_user_workspace_id: Option<Uuid>,
}

async fn view_owner(
    ctx: &OperationContext<'_>,
    view_id: Uuid,
) -> Result<ViewOwnerRow, GraphQlError> {
    sqlx::query_as(
        "SELECT \"objectMetadataId\" AS object_metadata_id, \"applicationId\" AS application_id, \
         \"mainGroupByFieldMetadataId\" AS main_group_by_field_metadata_id, \
         visibility::text AS visibility, \"createdByUserWorkspaceId\" AS created_by_user_workspace_id \
         FROM core.view WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(view_id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View not found"))
}

pub(super) async fn assert_view_visible(
    ctx: &OperationContext<'_>,
    view_id: Uuid,
) -> Result<(), GraphQlError> {
    let owner = view_owner(ctx, view_id).await?;
    let caller = ctx.auth.and_then(|auth| auth.user_workspace_id);
    if owner.visibility == "WORKSPACE"
        || (owner.visibility == "UNLISTED"
            && caller.is_some()
            && owner.created_by_user_workspace_id == caller)
    {
        Ok(())
    } else {
        Err(GraphQlError::not_found("View not found"))
    }
}

async fn load_view_node(ctx: &OperationContext<'_>, id: Uuid) -> Result<ViewNodeRow, GraphQlError> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_NODE_COLUMNS} FROM core.view WHERE id = $1 AND \"workspaceId\" = $2 \
         AND \"deletedAt\" IS NULL"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View not found"))
}

async fn resolve_child_id(
    ctx: &OperationContext<'_>,
    table: &str,
    input: &Map<String, Value>,
) -> Result<Uuid, GraphQlError> {
    if let Some(id) = optional_uuid(input, "id")? {
        return Ok(id);
    }
    if let Some(id) = optional_uuid_text(argument_text(ctx, "id"), "id")? {
        return Ok(id);
    }

    let universal_identifier = optional_uuid(input, "universalIdentifier")?.ok_or_else(|| {
        GraphQlError::user_input(format!(
            "The id or universalIdentifier of the {table} is required"
        ))
    })?;

    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT id FROM core.\"{table}\" WHERE \"universalIdentifier\" = $1 \
         AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(universal_identifier)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    row.map(|row| row.0)
        .ok_or_else(|| GraphQlError::not_found(format!("{table} not found")))
}

fn optional_uuid_text(raw: Option<String>, field: &str) -> Result<Option<Uuid>, GraphQlError> {
    match raw {
        None => Ok(None),
        Some(raw) if raw.trim().is_empty() => Ok(None),
        Some(raw) => Uuid::parse_str(raw.trim())
            .map(Some)
            .map_err(|_| GraphQlError::validation(format!("Field \"{field}\" must be a UUID"))),
    }
}

async fn field_on_object(
    ctx: &OperationContext<'_>,
    field_metadata_id: Uuid,
    object_metadata_id: Uuid,
) -> Result<bool, GraphQlError> {
    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    Ok(flat_maps
        .field_metadata_maps
        .find_by_id(&field_metadata_id.to_string())
        .map(|field| field.object_metadata_id == object_metadata_id)
        .unwrap_or(false))
}

struct ResolvedView {
    id: Uuid,
    universal_identifier: Uuid,
    name: String,
    object_metadata_id: Uuid,
    view_type: String,
    key: Option<String>,
    icon: String,
    position: f64,
    is_compact: bool,
    open_record_in: String,
    kanban_aggregate_operation: Option<String>,
    kanban_aggregate_operation_field_metadata_id: Option<Uuid>,
    any_field_filter_value: Option<String>,
    calendar_layout: Option<String>,
    calendar_field_metadata_id: Option<Uuid>,
    calendar_end_field_metadata_id: Option<Uuid>,
    visibility: String,
    main_group_by_field_metadata_id: Option<Uuid>,
    should_hide_empty_groups: bool,
    should_display_groups_as_tabs: bool,
    kanban_column_width: Option<i32>,
    group_load_limit: i64,
    is_active: bool,
    is_system_side_effect: bool,
    created_by_user_workspace_id: Option<Uuid>,
    application_id: Uuid,
}

fn compact_by_default(view_type: &str) -> bool {
    matches!(view_type, "LIST" | "LIST_WIDGET")
}

fn is_calendar(view_type: &str) -> bool {
    matches!(view_type, "CALENDAR" | "CALENDAR_WIDGET")
}

fn is_kanban(view_type: &str) -> bool {
    matches!(view_type, "KANBAN" | "KANBAN_WIDGET")
}

fn apply_view_input(
    view: &mut ResolvedView,
    input: &Map<String, Value>,
) -> Result<(), GraphQlError> {
    if let Some(name) = optional_string(input, "name")? {
        view.name = trim_and_collapse_whitespaces(&name);
    }
    if let Some(icon) = optional_string(input, "icon")? {
        view.icon = trim_and_collapse_whitespaces(&icon);
    }
    if let Some(view_type) = enum_value(input, "type", VIEW_TYPES)? {
        view.view_type = view_type;
    }
    if let Some(position) = optional_number(input, "position")? {
        view.position = position;
    }
    if let Some(is_compact) = optional_bool(input, "isCompact")? {
        view.is_compact = is_compact;
    }
    if let Some(open_record_in) = enum_value(input, "openRecordIn", OPEN_RECORD_IN)? {
        view.open_record_in = open_record_in;
    }
    if let Some(operation) = enum_value(input, "kanbanAggregateOperation", AGGREGATE_OPERATIONS)? {
        view.kanban_aggregate_operation = Some(operation);
    }
    if input.contains_key("kanbanAggregateOperationFieldMetadataId") {
        view.kanban_aggregate_operation_field_metadata_id =
            optional_uuid(input, "kanbanAggregateOperationFieldMetadataId")?;
    }
    if input.contains_key("anyFieldFilterValue") {
        view.any_field_filter_value = optional_string(input, "anyFieldFilterValue")?
            .map(|value| trim_and_collapse_whitespaces(&value));
    }
    if let Some(layout) = enum_value(input, "calendarLayout", CALENDAR_LAYOUTS)? {
        view.calendar_layout = Some(layout);
    }
    if input.contains_key("calendarFieldMetadataId") {
        view.calendar_field_metadata_id = optional_uuid(input, "calendarFieldMetadataId")?;
    }
    if input.contains_key("calendarEndFieldMetadataId") {
        view.calendar_end_field_metadata_id = optional_uuid(input, "calendarEndFieldMetadataId")?;
    }
    if input.contains_key("mainGroupByFieldMetadataId") {
        view.main_group_by_field_metadata_id = optional_uuid(input, "mainGroupByFieldMetadataId")?;
    }
    if let Some(visibility) = enum_value(input, "visibility", VIEW_VISIBILITIES)? {
        view.visibility = visibility;
    }
    if let Some(is_private) = optional_bool(input, "isPrivate")? {
        view.visibility = if is_private {
            "UNLISTED".to_string()
        } else {
            "WORKSPACE".to_string()
        };
    }
    if let Some(hide_empty) = optional_bool(input, "shouldHideEmptyGroups")? {
        view.should_hide_empty_groups = hide_empty;
    }
    if let Some(display_tabs) = optional_bool(input, "shouldDisplayGroupsAsTabs")? {
        view.should_display_groups_as_tabs = display_tabs;
    }
    if let Some(width) = optional_number(input, "kanbanColumnWidth")? {
        view.kanban_column_width = Some(width as i32);
    }
    if let Some(limit) = optional_number(input, "groupLoadLimit")? {
        view.group_load_limit = limit as i64;
    }
    if let Some(active) = optional_bool(input, "isActive")? {
        view.is_active = active;
    }

    Ok(())
}

async fn validate_view(
    ctx: &OperationContext<'_>,
    view: &ResolvedView,
) -> Result<(), GraphQlError> {
    if !GROUP_LOAD_LIMITS.contains(&view.group_load_limit) {
        return Err(invalid_view_data(format!(
            "Unsupported groupLoadLimit {}, expected one of {}",
            view.group_load_limit,
            GROUP_LOAD_LIMITS
                .iter()
                .map(|limit| limit.to_string())
                .collect::<Vec<String>>()
                .join(", ")
        )));
    }

    if is_calendar(&view.view_type)
        && (view.calendar_layout.is_none() || view.calendar_field_metadata_id.is_none())
    {
        return Err(invalid_view_data(
            "Calendar views require a calendar layout and a date field",
        ));
    }

    if let Some(field_id) = view.kanban_aggregate_operation_field_metadata_id {
        if !field_on_object(ctx, field_id, view.object_metadata_id).await? {
            return Err(invalid_view_data(
                "View kanban aggregate field metadata not found",
            ));
        }
    }

    if is_kanban(&view.view_type) {
        let Some(main_group_by) = view.main_group_by_field_metadata_id else {
            return Err(invalid_view_data(
                "Kanban view must have a main group by field",
            ));
        };
        let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;
        let Some(field) = flat_maps
            .field_metadata_maps
            .find_by_id(&main_group_by.to_string())
        else {
            return Err(invalid_view_data(
                "Kanban main group by field metadata not found",
            ));
        };
        let groups_by_relation =
            field.field_type.as_str() == "RELATION" && relation_type_of(field) == "MANY_TO_ONE";

        if field.field_type.as_str() != "SELECT" && !groups_by_relation {
            return Err(invalid_view_data(
                "Kanban main group by field must be a SELECT or a many-to-one relation field",
            ));
        }
        if field.object_metadata_id != view.object_metadata_id {
            return Err(invalid_view_data(
                "Kanban main group by field metadata not found",
            ));
        }
    }

    Ok(())
}

const VIEWS_PERMISSION_FLAG: &str = "VIEWS";

async fn caller_has_views_flag(ctx: &OperationContext<'_>) -> Result<bool, GraphQlError> {
    let Some(auth) = ctx.auth else {
        return Ok(true);
    };
    let principal_id = if auth.token_type == crate::auth::jwt_service::TokenType::ApiKey {
        auth.api_key_id
    } else {
        auth.user_workspace_id
    };
    let Some(principal_id) = principal_id else {
        return Ok(false);
    };
    let acl = crate::events::acl::load_permission_flag_acl(
        &ctx.state.core_pool,
        ctx.workspace_id,
        &[VIEWS_PERMISSION_FLAG],
    )
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(acl.allows(VIEWS_PERMISSION_FLAG, principal_id))
}

async fn assert_can_create_view(
    ctx: &OperationContext<'_>,
    is_private: bool,
) -> Result<(), GraphQlError> {
    if is_private {
        if ctx.auth.and_then(|auth| auth.user_workspace_id).is_none() {
            return Err(GraphQlError::forbidden(
                "You do not have permission to create workspace-level views",
            ));
        }

        return Ok(());
    }

    if !caller_has_views_flag(ctx).await? {
        return Err(GraphQlError::forbidden(
            "You do not have permission to create workspace-level views",
        ));
    }

    Ok(())
}

async fn assert_can_modify_view(
    ctx: &OperationContext<'_>,
    view_id: Option<Uuid>,
    next_visibility: Option<&str>,
) -> Result<(), GraphQlError> {
    let Some(view_id) = view_id else {
        return Ok(());
    };
    let owner = view_owner(ctx, view_id).await?;
    let caller = ctx.auth.and_then(|auth| auth.user_workspace_id);
    let is_own_unlisted_view = owner.visibility == "UNLISTED"
        && caller.is_some()
        && owner.created_by_user_workspace_id == caller;
    let is_staying_unlisted = next_visibility.unwrap_or(&owner.visibility) == "UNLISTED";

    if is_own_unlisted_view && is_staying_unlisted {
        return Ok(());
    }

    if !caller_has_views_flag(ctx).await? {
        return Err(GraphQlError::forbidden(
            "You do not have permission to modify this view",
        ));
    }

    Ok(())
}

async fn child_parent_view_id(
    ctx: &OperationContext<'_>,
    table: &str,
    child_id: Uuid,
) -> Result<Option<Uuid>, GraphQlError> {
    let row: Option<(Uuid,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT \"viewId\" FROM core.\"{table}\" WHERE id = $1 AND \"workspaceId\" = $2"
    )))
    .bind(child_id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(row.map(|row| row.0))
}

async fn parent_views_map(ctx: &OperationContext<'_>, view_id: Uuid) -> HashMap<String, Value> {
    let mut parents = HashMap::new();

    if let Ok(node) = load_view_node(ctx, view_id).await {
        parents.insert(view_id.to_string(), view_node_dto(&node));
    }

    parents
}

async fn publish_child_event(
    ctx: &OperationContext<'_>,
    metadata_name: &str,
    event_type: MetadataEventType,
    record_id: &str,
    parent_view_id: Uuid,
    before: Option<Value>,
    after: Option<Value>,
) {
    let parents = parent_views_map(ctx, parent_view_id).await;

    publish_metadata_event(
        ctx,
        metadata_name,
        event_type,
        record_id,
        before,
        after,
        Some(&parents),
    )
    .await;
}

async fn publish_child_event_by_id(
    ctx: &OperationContext<'_>,
    metadata_name: &str,
    event_type: MetadataEventType,
    record_id: &str,
    before: Option<Value>,
    after: Option<Value>,
) {
    let parent_view_id =
        match child_parent_view_id_from_event(event_type, before.as_ref(), after.as_ref()) {
            Some(view_id) => Some(view_id),
            None => match Uuid::parse_str(record_id) {
                Ok(child_id) => child_parent_view_id(ctx, metadata_name, child_id)
                    .await
                    .unwrap_or(None),
                Err(_) => None,
            },
        };
    let parents = match parent_view_id {
        Some(view_id) => parent_views_map(ctx, view_id).await,
        None => HashMap::new(),
    };

    publish_metadata_event(
        ctx,
        metadata_name,
        event_type,
        record_id,
        before,
        after,
        Some(&parents),
    )
    .await;
}

fn child_parent_view_id_from_event(
    event_type: MetadataEventType,
    before: Option<&Value>,
    after: Option<&Value>,
) -> Option<Uuid> {
    let record = match event_type {
        MetadataEventType::Created => after,
        MetadataEventType::Updated => after.or(before),
        MetadataEventType::Deleted => before,
    }?;
    Uuid::parse_str(record.get("viewId")?.as_str()?).ok()
}

pub async fn create_view(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let is_private = optional_bool(&input, "isPrivate")?.unwrap_or(false)
        || optional_string(&input, "visibility")?.as_deref() == Some("UNLISTED");
    assert_can_create_view(ctx, is_private).await?;
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let object_metadata_id = optional_uuid(&input, "objectMetadataId")?
        .ok_or_else(|| invalid_view_data("Object metadata not found"))?;
    let flat_maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;

    if flat_maps
        .object_metadata_maps
        .find_by_id(&object_metadata_id.to_string())
        .is_none()
    {
        return Err(invalid_view_data("Object metadata not found"));
    }
    let copy_from_view_id = optional_uuid(&input, "copyFromViewId")?;
    let copy_from_owner = if let Some(source_id) = copy_from_view_id {
        assert_view_visible(ctx, source_id).await?;
        let owner = view_owner(ctx, source_id).await?;
        if owner.object_metadata_id != object_metadata_id {
            return Err(GraphQlError::user_input(
                "A view can only copy settings from a view on the same object",
            ));
        }
        Some(owner)
    } else {
        None
    };

    let view_type = defaulted_enum(&input, "type", VIEW_TYPES, "TABLE")?;
    let is_system_side_effect = optional_bool(&input, "isSystemSideEffect")?.unwrap_or(false);
    let key = enum_value(&input, "key", VIEW_KEYS)?;

    if let Some(key) = &key {
        if !is_system_side_effect {
            return Err(invalid_view_data(format!(
                "The {key} view key is reserved for the engine-owned default view; remove the key from the view definition"
            )));
        }
        let existing: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM core.view WHERE \"objectMetadataId\" = $1 AND \"workspaceId\" = $2 \
             AND key::text = $3",
        )
        .bind(object_metadata_id)
        .bind(ctx.workspace_id)
        .bind(key)
        .fetch_optional(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

        if existing.is_some() {
            return Err(invalid_view_data(format!(
                "Object already has a view with the {key} key"
            )));
        }
    }

    let id = optional_uuid(&input, "id")?.unwrap_or_else(Uuid::new_v4);
    let universal_identifier = optional_uuid(&input, "universalIdentifier")?.unwrap_or(id);
    let already_exists: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.view WHERE \"universalIdentifier\" = $1 AND \"workspaceId\" = $2",
    )
    .bind(universal_identifier)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if already_exists.is_some() {
        return Err(invalid_view_data(
            "View with same universal identifier already exists",
        ));
    }

    let mut view = ResolvedView {
        id,
        universal_identifier,
        name: trim_and_collapse_whitespaces(&require_string(&input, "name")?),
        object_metadata_id,
        view_type: view_type.clone(),
        key,
        icon: trim_and_collapse_whitespaces(&require_string(&input, "icon")?),
        position: optional_number(&input, "position")?.unwrap_or(0.0),
        is_compact: optional_bool(&input, "isCompact")?
            .unwrap_or_else(|| compact_by_default(&view_type)),
        open_record_in: defaulted_enum(&input, "openRecordIn", OPEN_RECORD_IN, "SIDE_PANEL")?,
        kanban_aggregate_operation: enum_value(
            &input,
            "kanbanAggregateOperation",
            AGGREGATE_OPERATIONS,
        )?,
        kanban_aggregate_operation_field_metadata_id: optional_uuid(
            &input,
            "kanbanAggregateOperationFieldMetadataId",
        )?,
        any_field_filter_value: optional_string(&input, "anyFieldFilterValue")?
            .map(|value| trim_and_collapse_whitespaces(&value)),
        calendar_layout: enum_value(&input, "calendarLayout", CALENDAR_LAYOUTS)?,
        calendar_field_metadata_id: optional_uuid(&input, "calendarFieldMetadataId")?,
        calendar_end_field_metadata_id: optional_uuid(&input, "calendarEndFieldMetadataId")?,
        visibility: defaulted_enum(&input, "visibility", VIEW_VISIBILITIES, "WORKSPACE")?,
        main_group_by_field_metadata_id: optional_uuid(&input, "mainGroupByFieldMetadataId")?,
        should_hide_empty_groups: optional_bool(&input, "shouldHideEmptyGroups")?.unwrap_or(false),
        should_display_groups_as_tabs: optional_bool(&input, "shouldDisplayGroupsAsTabs")?
            .unwrap_or(false),
        kanban_column_width: optional_number(&input, "kanbanColumnWidth")?
            .map(|width| width as i32),
        group_load_limit: optional_number(&input, "groupLoadLimit")?
            .unwrap_or(DEFAULT_GROUP_LOAD_LIMIT as f64) as i64,
        is_active: true,
        is_system_side_effect,
        created_by_user_workspace_id: ctx.auth.and_then(|auth| auth.user_workspace_id),
        application_id: applications.custom_id,
    };

    apply_view_input(&mut view, &input)?;
    validate_view(ctx, &view).await?;

    let mut transaction = ctx
        .state
        .core_pool
        .begin()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let created = insert_view(ctx, &mut transaction, &view).await?;
    let mut copied = None;
    if let Some(source_id) = copy_from_view_id {
        let copy_groups = copy_from_owner.as_ref().is_some_and(|owner| {
            owner.main_group_by_field_metadata_id == view.main_group_by_field_metadata_id
        });
        copied = Some(
            copy_view_children(
                ctx,
                &mut transaction,
                source_id,
                created.id,
                created.application_id,
                copy_groups,
            )
            .await?,
        );
        if !copy_groups && view.main_group_by_field_metadata_id.is_some() {
            seed_view_groups(
                ctx,
                &mut transaction,
                &created,
                view.main_group_by_field_metadata_id,
            )
            .await?;
        }
    } else if view.main_group_by_field_metadata_id.is_some() {
        seed_view_groups(
            ctx,
            &mut transaction,
            &created,
            view.main_group_by_field_metadata_id,
        )
        .await?;
    }
    transaction
        .commit()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let created_dto = view_node_dto_with_groups(ctx, &created).await?;
    publish_metadata_event(
        ctx,
        "view",
        MetadataEventType::Created,
        &created.id.to_string(),
        None,
        Some(created_dto.clone()),
        None,
    )
    .await;
    if let Some(copied) = copied {
        publish_copied_view_events(ctx, copied).await;
    }

    Ok(created_dto)
}

async fn insert_view(
    ctx: &OperationContext<'_>,
    connection: &mut PgConnection,
    view: &ResolvedView,
) -> Result<ViewNodeRow, GraphQlError> {
    sqlx::query_as::<_, ViewNodeRow>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.view \
         (id, \"universalIdentifier\", name, \"objectMetadataId\", type, key, icon, position, \
          \"isCompact\", \"openRecordIn\", \"kanbanAggregateOperation\", \
          \"kanbanAggregateOperationFieldMetadataId\", \"workspaceId\", \"anyFieldFilterValue\", \
          \"calendarLayout\", \"calendarFieldMetadataId\", \"calendarEndFieldMetadataId\", \
          \"applicationId\", visibility, \"createdByUserWorkspaceId\", \
          \"mainGroupByFieldMetadataId\", \"shouldHideEmptyGroups\", overrides, \"isActive\", \
          \"isSystemSideEffect\", \"kanbanColumnWidth\", \"groupLoadLimit\", \
          \"shouldDisplayGroupsAsTabs\") \
         VALUES ($1, $2, $3, $4, $5::core.view_type_enum, $6::core.view_key_enum, $7, $8, $9, \
          $10::core.view_openrecordin_enum, $11::core.view_kanbanaggregateoperation_enum, $12, \
          $13, $14, $15::core.view_calendarlayout_enum, $16, $17, $18, \
          $19::core.view_visibility_enum, $20, $21, $22, NULL, $23, $24, $25, $26, $27) \
         RETURNING {VIEW_NODE_COLUMNS}"
    )))
    .bind(view.id)
    .bind(view.universal_identifier)
    .bind(&view.name)
    .bind(view.object_metadata_id)
    .bind(&view.view_type)
    .bind(view.key.as_deref())
    .bind(&view.icon)
    .bind(view.position)
    .bind(view.is_compact)
    .bind(&view.open_record_in)
    .bind(view.kanban_aggregate_operation.as_deref())
    .bind(view.kanban_aggregate_operation_field_metadata_id)
    .bind(ctx.workspace_id)
    .bind(view.any_field_filter_value.as_deref())
    .bind(view.calendar_layout.as_deref())
    .bind(view.calendar_field_metadata_id)
    .bind(view.calendar_end_field_metadata_id)
    .bind(view.application_id)
    .bind(&view.visibility)
    .bind(view.created_by_user_workspace_id)
    .bind(view.main_group_by_field_metadata_id)
    .bind(view.should_hide_empty_groups)
    .bind(view.is_active)
    .bind(view.is_system_side_effect)
    .bind(view.kanban_column_width)
    .bind(view.group_load_limit as i32)
    .bind(view.should_display_groups_as_tabs)
    .fetch_one(&mut *connection)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

async fn seed_view_groups(
    ctx: &OperationContext<'_>,
    connection: &mut PgConnection,
    created: &ViewNodeRow,
    main_group_by: Option<Uuid>,
) -> Result<(), GraphQlError> {
    let Some(main_group_by) = main_group_by else {
        return Ok(());
    };
    let field: Option<(bool,)> = sqlx::query_as(
        "SELECT \"isNullable\" AS is_nullable FROM core.\"fieldMetadata\" WHERE id = $1 \
         AND \"workspaceId\" = $2",
    )
    .bind(main_group_by)
    .bind(ctx.workspace_id)
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let Some((is_nullable,)) = field else {
        return Err(invalid_view_data(
            "Kanban main group by field metadata not found",
        ));
    };

    let options: Vec<(String,)> = sqlx::query_as(
        "SELECT value FROM core.\"fieldMetadataOption\" WHERE \"fieldMetadataId\" = $1 \
         AND \"workspaceId\" = $2 AND \"isActive\" = true ORDER BY \"position\", id",
    )
    .bind(main_group_by)
    .bind(ctx.workspace_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let mut values = options
        .into_iter()
        .map(|option| option.0)
        .collect::<Vec<String>>();

    if is_nullable {
        values.push(String::new());
    }

    for (position, field_value) in values.into_iter().enumerate() {
        let id = Uuid::new_v4();
        let position = position as i64;

        sqlx::query(
            "INSERT INTO core.\"viewGroup\" \
             (id, \"universalIdentifier\", \"isVisible\", \"fieldValue\", position, \"viewId\", \
              \"workspaceId\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(id)
        .bind(id)
        .bind(position < VIEW_GROUP_VISIBLE_OPTIONS_MAX)
        .bind(&field_value)
        .bind(position as f64)
        .bind(created.id)
        .bind(ctx.workspace_id)
        .bind(created.application_id)
        .execute(&mut *connection)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    }

    Ok(())
}

struct CopiedViewChildren {
    fields: Vec<ViewFieldRow>,
    field_groups: Vec<ViewFieldGroupRow>,
    filters: Vec<ViewFilterRow>,
    filter_groups: Vec<ViewFilterGroupRow>,
    sorts: Vec<ViewSortRow>,
    groups: Vec<ViewGroupRow>,
}

async fn copy_view_children(
    ctx: &OperationContext<'_>,
    connection: &mut PgConnection,
    source_view_id: Uuid,
    target_view_id: Uuid,
    application_id: Uuid,
    copy_groups: bool,
) -> Result<CopiedViewChildren, GraphQlError> {
    let source_field_groups = sqlx::query_as::<_, ViewFieldGroupRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_FIELD_GROUP_NODE_COLUMNS} FROM core.\"viewFieldGroup\" \
             WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
             ORDER BY position, id"
    )))
    .bind(source_view_id)
    .bind(ctx.workspace_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let field_group_ids = source_field_groups
        .iter()
        .map(|group| (group.id, Uuid::new_v4()))
        .collect::<HashMap<_, _>>();
    let mut field_groups = Vec::with_capacity(source_field_groups.len());
    for group in source_field_groups {
        let id = field_group_ids[&group.id];
        let row = sqlx::query_as::<_, ViewFieldGroupRow>(sqlx::AssertSqlSafe(format!(
            "INSERT INTO core.\"viewFieldGroup\" \
             (id, \"universalIdentifier\", name, position, \"isVisible\", \"viewId\", \
              \"workspaceId\", \"applicationId\", \"isActive\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
             RETURNING {VIEW_FIELD_GROUP_NODE_COLUMNS}"
        )))
        .bind(id)
        .bind(id)
        .bind(&group.name)
        .bind(group.position)
        .bind(group.is_visible)
        .bind(target_view_id)
        .bind(ctx.workspace_id)
        .bind(application_id)
        .bind(group.is_active)
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        field_groups.push(row);
    }

    let source_fields = sqlx::query_as::<_, ViewFieldRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_FIELD_NODE_COLUMNS} FROM core.\"viewField\" \
         WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
         AND \"isActive\" = true ORDER BY position, id"
    )))
    .bind(source_view_id)
    .bind(ctx.workspace_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let mut fields = Vec::with_capacity(source_fields.len());
    for field in source_fields {
        let id = Uuid::new_v4();
        let view_field_group_id = field
            .view_field_group_id
            .and_then(|group_id| field_group_ids.get(&group_id).copied());
        let row = sqlx::query_as::<_, ViewFieldRow>(sqlx::AssertSqlSafe(format!(
            "INSERT INTO core.\"viewField\" \
             (id, \"universalIdentifier\", \"fieldMetadataId\", \"isVisible\", size, \
              position, \"aggregateOperation\", \"viewId\", \"workspaceId\", \
              \"applicationId\", \"isCanonical\", \"relationTargetFieldMetadataId\", \
              \"viewFieldGroupId\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7::core.\"viewField_aggregateoperation_enum\", \
              $8, $9, $10, $11, $12, $13) RETURNING {VIEW_FIELD_NODE_COLUMNS}"
        )))
        .bind(id)
        .bind(id)
        .bind(field.field_metadata_id)
        .bind(field.is_visible)
        .bind(field.size)
        .bind(field.position)
        .bind(field.aggregate_operation.as_deref())
        .bind(target_view_id)
        .bind(ctx.workspace_id)
        .bind(application_id)
        .bind(field.is_canonical)
        .bind(field.relation_target_field_metadata_id)
        .bind(view_field_group_id)
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        fields.push(row);
    }

    let source_filter_groups = sqlx::query_as::<_, ViewFilterGroupRow>(
        "SELECT id, \"parentViewFilterGroupId\" AS parent_view_filter_group_id, \
         \"logicalOperator\"::text AS logical_operator, \
         \"positionInViewFilterGroup\" AS position, \"viewId\" AS view_id \
         FROM core.\"viewFilterGroup\" WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 \
         AND \"deletedAt\" IS NULL ORDER BY \"positionInViewFilterGroup\", id",
    )
    .bind(source_view_id)
    .bind(ctx.workspace_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let filter_group_ids = source_filter_groups
        .iter()
        .map(|group| (group.id, Uuid::new_v4()))
        .collect::<HashMap<_, _>>();
    let mut filter_groups = Vec::with_capacity(source_filter_groups.len());
    for group in source_filter_groups {
        let id = filter_group_ids[&group.id];
        let parent_id = group
            .parent_view_filter_group_id
            .and_then(|parent_id| filter_group_ids.get(&parent_id).copied());
        let row = sqlx::query_as::<_, ViewFilterGroupRow>(sqlx::AssertSqlSafe(format!(
            "INSERT INTO core.\"viewFilterGroup\" \
             (id, \"universalIdentifier\", \"parentViewFilterGroupId\", \"logicalOperator\", \
              \"positionInViewFilterGroup\", \"viewId\", \"workspaceId\", \"applicationId\") \
             VALUES ($1, $2, $3, $4::core.\"viewFilterGroup_logicaloperator_enum\", $5, $6, $7, $8) \
             {VIEW_FILTER_GROUP_RETURNING}"
        )))
        .bind(id)
        .bind(id)
        .bind(parent_id)
        .bind(&group.logical_operator)
        .bind(group.position)
        .bind(target_view_id)
        .bind(ctx.workspace_id)
        .bind(application_id)
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        filter_groups.push(row);
    }

    let source_filters = sqlx::query_as::<_, ViewFilterRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_FILTER_NODE_COLUMNS} FROM core.\"viewFilter\" \
         WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
         ORDER BY \"positionInViewFilterGroup\", id"
    )))
    .bind(source_view_id)
    .bind(ctx.workspace_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let mut filters = Vec::with_capacity(source_filters.len());
    for filter in source_filters {
        let id = Uuid::new_v4();
        let view_filter_group_id = filter
            .view_filter_group_id
            .and_then(|group_id| filter_group_ids.get(&group_id).copied());
        let row = sqlx::query_as::<_, ViewFilterRow>(sqlx::AssertSqlSafe(format!(
            "INSERT INTO core.\"viewFilter\" \
             (id, \"universalIdentifier\", \"fieldMetadataId\", operand, value, \
              \"viewFilterGroupId\", \"positionInViewFilterGroup\", \"subFieldName\", \
              \"viewId\", \"workspaceId\", \"applicationId\", \
              \"relationTargetFieldMetadataId\") \
             VALUES ($1, $2, $3, $4::core.\"viewFilter_operand_enum\", $5::jsonb, $6, $7, $8, \
              $9, $10, $11, $12) RETURNING {VIEW_FILTER_NODE_COLUMNS}"
        )))
        .bind(id)
        .bind(id)
        .bind(filter.field_metadata_id)
        .bind(&filter.operand)
        .bind(&filter.value)
        .bind(view_filter_group_id)
        .bind(filter.position)
        .bind(filter.sub_field_name.as_deref())
        .bind(target_view_id)
        .bind(ctx.workspace_id)
        .bind(application_id)
        .bind(filter.relation_target_field_metadata_id)
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        filters.push(row);
    }

    let source_sorts = sqlx::query_as::<_, ViewSortRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_SORT_NODE_COLUMNS} FROM core.\"viewSort\" \
         WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
         ORDER BY id"
    )))
    .bind(source_view_id)
    .bind(ctx.workspace_id)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let mut sorts = Vec::with_capacity(source_sorts.len());
    for sort in source_sorts {
        let id = Uuid::new_v4();
        let row = sqlx::query_as::<_, ViewSortRow>(sqlx::AssertSqlSafe(format!(
            "INSERT INTO core.\"viewSort\" \
             (id, \"universalIdentifier\", \"fieldMetadataId\", direction, \"viewId\", \
              \"workspaceId\", \"applicationId\", \"subFieldName\", \
              \"relationTargetFieldMetadataId\") \
             VALUES ($1, $2, $3, $4::core.\"viewSort_direction_enum\", $5, $6, $7, $8, $9) \
             RETURNING {VIEW_SORT_NODE_COLUMNS}"
        )))
        .bind(id)
        .bind(id)
        .bind(sort.field_metadata_id)
        .bind(&sort.direction)
        .bind(target_view_id)
        .bind(ctx.workspace_id)
        .bind(application_id)
        .bind(sort.sub_field_name.as_deref())
        .bind(sort.relation_target_field_metadata_id)
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        sorts.push(row);
    }

    let mut groups = Vec::new();
    if copy_groups {
        let source_groups = sqlx::query_as::<_, ViewGroupRow>(sqlx::AssertSqlSafe(format!(
            "SELECT {VIEW_GROUP_NODE_COLUMNS} FROM core.\"viewGroup\" \
             WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
             ORDER BY position, id"
        )))
        .bind(source_view_id)
        .bind(ctx.workspace_id)
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        for group in source_groups {
            let id = Uuid::new_v4();
            let row = sqlx::query_as::<_, ViewGroupRow>(sqlx::AssertSqlSafe(format!(
                "INSERT INTO core.\"viewGroup\" \
                 (id, \"universalIdentifier\", \"isVisible\", \"fieldValue\", position, \
                  \"viewId\", \"workspaceId\", \"applicationId\") \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                 RETURNING {VIEW_GROUP_NODE_COLUMNS}"
            )))
            .bind(id)
            .bind(id)
            .bind(group.is_visible)
            .bind(&group.field_value)
            .bind(group.position)
            .bind(target_view_id)
            .bind(ctx.workspace_id)
            .bind(application_id)
            .fetch_one(&mut *connection)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;
            groups.push(row);
        }
    }

    Ok(CopiedViewChildren {
        fields,
        field_groups,
        filters,
        filter_groups,
        sorts,
        groups,
    })
}

async fn publish_copied_view_events(ctx: &OperationContext<'_>, copied: CopiedViewChildren) {
    for row in copied.field_groups {
        publish_child_event(
            ctx,
            "viewFieldGroup",
            MetadataEventType::Created,
            &row.id.to_string(),
            row.view_id,
            None,
            Some(view_field_group_dto(&row)),
        )
        .await;
    }
    for row in copied.fields {
        publish_child_event(
            ctx,
            "viewField",
            MetadataEventType::Created,
            &row.id.to_string(),
            row.view_id,
            None,
            Some(view_field_dto(&row)),
        )
        .await;
    }
    for row in copied.filter_groups {
        publish_child_event(
            ctx,
            "viewFilterGroup",
            MetadataEventType::Created,
            &row.id.to_string(),
            row.view_id,
            None,
            Some(view_filter_group_dto(&row)),
        )
        .await;
    }
    for row in copied.filters {
        publish_child_event(
            ctx,
            "viewFilter",
            MetadataEventType::Created,
            &row.id.to_string(),
            row.view_id,
            None,
            Some(view_filter_dto(&row)),
        )
        .await;
    }
    for row in copied.sorts {
        publish_child_event(
            ctx,
            "viewSort",
            MetadataEventType::Created,
            &row.id.to_string(),
            row.view_id,
            None,
            Some(view_sort_dto(&row)),
        )
        .await;
    }
    for row in copied.groups {
        publish_child_event(
            ctx,
            "viewGroup",
            MetadataEventType::Created,
            &row.id.to_string(),
            row.view_id,
            None,
            Some(view_group_dto(&row)),
        )
        .await;
    }
}

fn resolve_view_id(
    ctx: &OperationContext<'_>,
    input: &Map<String, Value>,
) -> Result<Uuid, GraphQlError> {
    optional_uuid(input, "id")?
        .or(optional_uuid_text(argument_text(ctx, "id"), "id")?)
        .ok_or_else(|| GraphQlError::user_input("The id of the view is required"))
}

pub async fn update_view(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_view_id(ctx, &input)?;
    let next_visibility = match optional_bool(&input, "isPrivate")? {
        Some(true) => Some(String::from("UNLISTED")),
        Some(false) => Some(String::from("WORKSPACE")),
        None => enum_value(&input, "visibility", VIEW_VISIBILITIES)?,
    };
    assert_can_modify_view(ctx, Some(id), next_visibility.as_deref()).await?;
    let current = load_view_node(ctx, id).await?;
    let previous_visibility = current.visibility.clone();
    let before = view_node_dto_with_groups(ctx, &current).await?;
    let previous_group_field = current.main_group_by_field_metadata_id;
    let mut view = ResolvedView {
        id: current.id,
        universal_identifier: current.universal_identifier,
        name: current.name,
        object_metadata_id: current.object_metadata_id,
        view_type: current.view_type,
        key: current.key,
        icon: current.icon,
        position: current.position,
        is_compact: current.is_compact,
        open_record_in: current.open_record_in,
        kanban_aggregate_operation: current.kanban_aggregate_operation,
        kanban_aggregate_operation_field_metadata_id: current
            .kanban_aggregate_operation_field_metadata_id,
        any_field_filter_value: current.any_field_filter_value,
        calendar_layout: current.calendar_layout,
        calendar_field_metadata_id: current.calendar_field_metadata_id,
        calendar_end_field_metadata_id: current.calendar_end_field_metadata_id,
        visibility: current.visibility,
        main_group_by_field_metadata_id: current.main_group_by_field_metadata_id,
        should_hide_empty_groups: current.should_hide_empty_groups,
        should_display_groups_as_tabs: current.should_display_groups_as_tabs,
        kanban_column_width: current.kanban_column_width,
        group_load_limit: current.group_load_limit as i64,
        is_active: current.is_active,
        is_system_side_effect: false,
        created_by_user_workspace_id: current.created_by_user_workspace_id,
        application_id: current.application_id,
    };

    apply_view_input(&mut view, &input)?;
    if previous_visibility != "UNLISTED" && view.visibility == "UNLISTED" {
        view.created_by_user_workspace_id = Some(
            ctx.auth
                .and_then(|auth| auth.user_workspace_id)
                .ok_or_else(|| {
                    GraphQlError::forbidden("Only workspace members can create private views")
                })?,
        );
    }
    validate_view(ctx, &view).await?;

    let mut transaction = ctx
        .state
        .core_pool
        .begin()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let updated = sqlx::query_as::<_, ViewNodeRow>(sqlx::AssertSqlSafe(format!(
        "UPDATE core.view SET name = $3, type = $4::core.view_type_enum, icon = $5, \
         position = $6, \"isCompact\" = $7, \"openRecordIn\" = $8::core.view_openrecordin_enum, \
         \"kanbanAggregateOperation\" = $9::core.view_kanbanaggregateoperation_enum, \
         \"kanbanAggregateOperationFieldMetadataId\" = $10, \
         \"anyFieldFilterValue\" = $11, \"calendarLayout\" = $12::core.view_calendarlayout_enum, \
         \"calendarFieldMetadataId\" = $13, \"calendarEndFieldMetadataId\" = $14, \
         \"mainGroupByFieldMetadataId\" = $15, \"shouldHideEmptyGroups\" = $16, \
         \"shouldDisplayGroupsAsTabs\" = $17, \"kanbanColumnWidth\" = $18, \
         \"groupLoadLimit\" = $19, visibility = $20::core.view_visibility_enum, \
         \"createdByUserWorkspaceId\" = $21, \"isActive\" = $22, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
         RETURNING {VIEW_NODE_COLUMNS}"
    )))
    .bind(view.id)
    .bind(ctx.workspace_id)
    .bind(&view.name)
    .bind(&view.view_type)
    .bind(&view.icon)
    .bind(view.position)
    .bind(view.is_compact)
    .bind(&view.open_record_in)
    .bind(view.kanban_aggregate_operation.as_deref())
    .bind(view.kanban_aggregate_operation_field_metadata_id)
    .bind(view.any_field_filter_value.as_deref())
    .bind(view.calendar_layout.as_deref())
    .bind(view.calendar_field_metadata_id)
    .bind(view.calendar_end_field_metadata_id)
    .bind(view.main_group_by_field_metadata_id)
    .bind(view.should_hide_empty_groups)
    .bind(view.should_display_groups_as_tabs)
    .bind(view.kanban_column_width)
    .bind(view.group_load_limit as i32)
    .bind(&view.visibility)
    .bind(view.created_by_user_workspace_id)
    .bind(view.is_active)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View not found"))?;

    if previous_group_field != view.main_group_by_field_metadata_id {
        sqlx::query(
            "DELETE FROM core.\"viewGroup\" WHERE \"viewId\" = $1 AND \"workspaceId\" = $2",
        )
        .bind(updated.id)
        .bind(ctx.workspace_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        if view.main_group_by_field_metadata_id.is_some() {
            seed_view_groups(
                ctx,
                &mut transaction,
                &updated,
                view.main_group_by_field_metadata_id,
            )
            .await?;
        }
    }
    transaction
        .commit()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let updated_dto = view_node_dto_with_groups(ctx, &updated).await?;

    publish_metadata_event(
        ctx,
        "view",
        MetadataEventType::Updated,
        &updated.id.to_string(),
        Some(before),
        Some(updated_dto.clone()),
        None,
    )
    .await;

    Ok(updated_dto)
}

pub async fn destroy_view(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_view_id(ctx, &input)?;
    assert_can_modify_view(ctx, Some(id), None).await?;
    let owner = view_owner(ctx, id).await?;
    let node = load_view_node(ctx, id).await?;
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;

    let siblings: (i64,) = sqlx::query_as(
        "SELECT count(*) FROM core.view WHERE \"workspaceId\" = $1 \
         AND \"objectMetadataId\" = $2 AND id <> $3",
    )
    .bind(ctx.workspace_id)
    .bind(owner.object_metadata_id)
    .bind(id)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let object_still_exists: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"objectMetadata\" WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(owner.object_metadata_id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if object_still_exists.is_some() && siblings.0 == 0 {
        return Err(invalid_view_data(
            "Cannot delete the only view for this object",
        ));
    }

    if owner.application_id != applications.custom_id {
        sqlx::query(
            "UPDATE core.view SET \"isActive\" = false, \"updatedAt\" = now() WHERE id = $1 \
             AND \"workspaceId\" = $2",
        )
        .bind(id)
        .bind(ctx.workspace_id)
        .execute(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

        return Ok(Value::Bool(true));
    }

    let deleted = sqlx::query("DELETE FROM core.view WHERE id = $1 AND \"workspaceId\" = $2")
        .bind(id)
        .bind(ctx.workspace_id)
        .execute(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if deleted.rows_affected() > 0 {
        publish_metadata_event(
            ctx,
            "view",
            MetadataEventType::Deleted,
            &id.to_string(),
            Some(view_node_dto(&node)),
            None,
            None,
        )
        .await;
    }

    Ok(Value::Bool(deleted.rows_affected() > 0))
}

pub async fn create_many_view_fields(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let mut created = Vec::new();

    for entry in inputs_of(ctx)? {
        created.push(create_view_field(ctx, &entry).await?);
    }

    Ok(Value::Array(created))
}

pub async fn create_one_view_field(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);

    create_view_field(ctx, &input).await
}

async fn create_view_field(
    ctx: &OperationContext<'_>,
    input: &Map<String, Value>,
) -> Result<Value, GraphQlError> {
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let view_id = optional_uuid(input, "viewId")?
        .ok_or_else(|| GraphQlError::user_input("viewId is required"))?;
    assert_can_modify_view(ctx, Some(view_id), None).await?;
    let owner = view_owner(ctx, view_id).await?;
    let field_metadata_id = optional_uuid(input, "fieldMetadataId")?
        .ok_or_else(|| GraphQlError::user_input("fieldMetadataId is required"))?;

    if !field_on_object(ctx, field_metadata_id, owner.object_metadata_id).await? {
        return Err(GraphQlError::user_input(format!(
            "Field {field_metadata_id} not found on the view object"
        )));
    }

    let is_canonical = optional_bool(input, "isCanonical")?.unwrap_or(true);
    let duplicate: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"viewField\" WHERE \"fieldMetadataId\" = $1 AND \"viewId\" = $2 \
         AND \"deletedAt\" IS NULL AND \"isCanonical\" = true",
    )
    .bind(field_metadata_id)
    .bind(view_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if is_canonical && duplicate.is_some() {
        return Err(GraphQlError::conflict(
            "A canonical view field already exists for this field and view",
        ));
    }

    let position = match optional_number(input, "position")? {
        Some(position) => position,
        None => next_view_field_position(ctx, view_id).await?,
    };
    let id = optional_uuid(input, "id")?.unwrap_or_else(Uuid::new_v4);
    let row: ViewFieldRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"viewField\" \
         (id, \"universalIdentifier\", \"fieldMetadataId\", \"isVisible\", size, position, \
          \"aggregateOperation\", \"viewId\", \"workspaceId\", \"applicationId\", \"isCanonical\", \
          \"relationTargetFieldMetadataId\", \"viewFieldGroupId\") \
         VALUES ($1, $2, $3, $4, $5, $6, $7::core.\"viewField_aggregateoperation_enum\", $8, $9, \
          $10, $11, $12, $13) \
         RETURNING {VIEW_FIELD_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(id)
    .bind(field_metadata_id)
    .bind(optional_bool(input, "isVisible")?.unwrap_or(true))
    .bind(optional_number(input, "size")?.unwrap_or(DEFAULT_VIEW_FIELD_SIZE as f64) as i32)
    .bind(position)
    .bind(enum_value(
        input,
        "aggregateOperation",
        AGGREGATE_OPERATIONS,
    )?)
    .bind(view_id)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .bind(is_canonical)
    .bind(optional_uuid(input, "relationTargetFieldMetadataId")?)
    .bind(optional_uuid(input, "viewFieldGroupId")?)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    publish_child_event_by_id(
        ctx,
        "viewField",
        MetadataEventType::Created,
        &row.id.to_string(),
        None,
        Some(view_field_dto(&row)),
    )
    .await;

    Ok(view_field_dto(&row))
}

async fn next_view_field_position(
    ctx: &OperationContext<'_>,
    view_id: Uuid,
) -> Result<f64, GraphQlError> {
    let last: (Option<f64>,) = sqlx::query_as(
        "SELECT max(position) FROM core.\"viewField\" WHERE \"viewId\" = $1 \
         AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(view_id)
    .bind(ctx.workspace_id)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(last.0.map(|last| last + 1.0).unwrap_or(0.0))
}

pub async fn update_view_field(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewField", &input).await?;
    assert_can_modify_view(ctx, child_parent_view_id(ctx, "viewField", id).await?, None).await?;
    let current = load_view_field(ctx, id).await?;
    let before = Some(view_field_dto(&current));
    let effective = merged_update(&input);
    let mut row = ViewFieldUpdate {
        is_visible: current.is_visible,
        size: current.size,
        position: current.position,
        aggregate_operation: current.aggregate_operation,
        is_active: current.is_active,
        view_field_group_id: current.view_field_group_id,
        relation_target_field_metadata_id: current.relation_target_field_metadata_id,
    };

    if let Some(value) = optional_bool(&effective, "isVisible")? {
        row.is_visible = value;
    }
    if let Some(value) = optional_number(&effective, "size")? {
        row.size = value as i32;
    }
    if let Some(value) = optional_number(&effective, "position")? {
        row.position = value;
    }
    if let Some(value) = enum_value(&effective, "aggregateOperation", AGGREGATE_OPERATIONS)? {
        row.aggregate_operation = Some(value);
    }
    if let Some(value) = optional_bool(&effective, "isActive")? {
        row.is_active = value;
    }
    if effective.contains_key("viewFieldGroupId") {
        row.view_field_group_id = optional_uuid(&effective, "viewFieldGroupId")?;
    }
    if effective.contains_key("relationTargetFieldMetadataId") {
        row.relation_target_field_metadata_id =
            optional_uuid(&effective, "relationTargetFieldMetadataId")?;
    }

    let updated = sqlx::query_as::<_, ViewFieldRow>(sqlx::AssertSqlSafe(format!(
        "UPDATE core.\"viewField\" SET \"isVisible\" = $3, size = $4, position = $5, \
         \"aggregateOperation\" = $6::core.\"viewField_aggregateoperation_enum\", \
         \"isActive\" = $7, \"viewFieldGroupId\" = $8, \
         \"relationTargetFieldMetadataId\" = $9, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 \
         AND \"deletedAt\" IS NULL RETURNING {VIEW_FIELD_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .bind(row.is_visible)
    .bind(row.size)
    .bind(row.position)
    .bind(row.aggregate_operation.as_deref())
    .bind(row.is_active)
    .bind(row.view_field_group_id)
    .bind(row.relation_target_field_metadata_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View field not found"))?;

    publish_child_event_by_id(
        ctx,
        "viewField",
        MetadataEventType::Updated,
        &updated.id.to_string(),
        before,
        Some(view_field_dto(&updated)),
    )
    .await;

    Ok(view_field_dto(&updated))
}

struct ViewFieldUpdate {
    is_visible: bool,
    size: i32,
    position: f64,
    aggregate_operation: Option<String>,
    is_active: bool,
    view_field_group_id: Option<Uuid>,
    relation_target_field_metadata_id: Option<Uuid>,
}

async fn load_view_field(
    ctx: &OperationContext<'_>,
    id: Uuid,
) -> Result<ViewFieldRow, GraphQlError> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_FIELD_NODE_COLUMNS} FROM core.\"viewField\" WHERE id = $1 \
         AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View field not found"))
}

pub async fn destroy_view_field(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewField", &input).await?;
    assert_can_modify_view(ctx, child_parent_view_id(ctx, "viewField", id).await?, None).await?;
    let row: Option<ViewFieldRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "DELETE FROM core.\"viewField\" WHERE id = $1 AND \"workspaceId\" = $2 RETURNING \
         {VIEW_FIELD_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let Some(row) = row else {
        return Err(GraphQlError::not_found("View field not found"));
    };

    publish_child_event_by_id(
        ctx,
        "viewField",
        MetadataEventType::Deleted,
        &row.id.to_string(),
        Some(view_field_dto(&row)),
        None,
    )
    .await;

    Ok(view_field_dto(&row))
}

pub async fn create_view_filter(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let view_id = optional_uuid(&input, "viewId")?
        .ok_or_else(|| GraphQlError::user_input("viewId is required"))?;
    assert_can_modify_view(ctx, Some(view_id), None).await?;
    let owner = view_owner(ctx, view_id).await?;
    let field_metadata_id = optional_uuid(&input, "fieldMetadataId")?
        .ok_or_else(|| GraphQlError::user_input("fieldMetadataId is required"))?;

    if !field_on_object(ctx, field_metadata_id, owner.object_metadata_id).await? {
        return Err(GraphQlError::user_input(format!(
            "Field {field_metadata_id} not found on the view object"
        )));
    }

    let value = input
        .get("value")
        .cloned()
        .ok_or_else(|| GraphQlError::user_input("value is required"))?;
    let group_id = optional_uuid(&input, "viewFilterGroupId")?;
    let position = match optional_number(&input, "positionInViewFilterGroup")? {
        Some(position) => Some(position),
        None => Some(next_filter_position(ctx, view_id, group_id).await?),
    };
    let id = optional_uuid(&input, "id")?.unwrap_or_else(Uuid::new_v4);
    let row: ViewFilterRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"viewFilter\" \
         (id, \"universalIdentifier\", \"fieldMetadataId\", operand, value, \"viewFilterGroupId\", \
          \"positionInViewFilterGroup\", \"subFieldName\", \"viewId\", \"workspaceId\", \
          \"applicationId\", \"relationTargetFieldMetadataId\") \
         VALUES ($1, $2, $3, $4::core.\"viewFilter_operand_enum\", $5::jsonb, $6, $7, $8, $9, \
          $10, $11, $12) \
         RETURNING {VIEW_FILTER_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(id)
    .bind(field_metadata_id)
    .bind(defaulted_enum(
        &input,
        "operand",
        FILTER_OPERANDS,
        "CONTAINS",
    )?)
    .bind(value)
    .bind(group_id)
    .bind(position)
    .bind(optional_string(&input, "subFieldName")?)
    .bind(view_id)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .bind(optional_uuid(&input, "relationTargetFieldMetadataId")?)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    publish_child_event_by_id(
        ctx,
        "viewFilter",
        MetadataEventType::Created,
        &row.id.to_string(),
        None,
        Some(view_filter_dto(&row)),
    )
    .await;

    Ok(view_filter_dto(&row))
}

async fn next_filter_position(
    ctx: &OperationContext<'_>,
    view_id: Uuid,
    group_id: Option<Uuid>,
) -> Result<f64, GraphQlError> {
    let (sql, bound) = match group_id {
        Some(group_id) => (
            "SELECT GREATEST(count(*), COALESCE(max(\"positionInViewFilterGroup\"), -1) + 1) \
             FROM core.\"viewFilter\" WHERE \"viewFilterGroupId\" = $1 AND \"workspaceId\" = $2",
            group_id,
        ),
        None => (
            "SELECT GREATEST(count(*), COALESCE(max(\"positionInViewFilterGroup\"), -1) + 1) \
             FROM core.\"viewFilter\" WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 \
             AND \"viewFilterGroupId\" IS NULL",
            view_id,
        ),
    };
    let next: (f64,) = sqlx::query_as(sql)
        .bind(bound)
        .bind(ctx.workspace_id)
        .fetch_one(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    Ok(next.0)
}

pub async fn update_view_filter(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewFilter", &input).await?;
    assert_can_modify_view(
        ctx,
        child_parent_view_id(ctx, "viewFilter", id).await?,
        None,
    )
    .await?;
    let current = load_view_filter(ctx, id).await?;
    let before = Some(view_filter_dto(&current));
    let payload = merged_update(&input);
    let mut update = ViewFilterUpdate {
        field_metadata_id: current.field_metadata_id,
        operand: current.operand,
        value: current.value,
        sub_field_name: current.sub_field_name,
        relation_target_field_metadata_id: current.relation_target_field_metadata_id,
        view_filter_group_id: current.view_filter_group_id,
        position: Some(current.position),
    };

    if let Some(value) = optional_uuid(&payload, "fieldMetadataId")? {
        update.field_metadata_id = value;
    }
    if let Some(value) = enum_value(&payload, "operand", FILTER_OPERANDS)? {
        update.operand = value;
    }
    if let Some(value) = payload.get("value") {
        update.value = value.clone();
    }
    if payload.contains_key("subFieldName") {
        update.sub_field_name = optional_string(&payload, "subFieldName")?;
    }
    if payload.contains_key("relationTargetFieldMetadataId") {
        update.relation_target_field_metadata_id =
            optional_uuid(&payload, "relationTargetFieldMetadataId")?;
    }
    if payload.contains_key("viewFilterGroupId") {
        update.view_filter_group_id = optional_uuid(&payload, "viewFilterGroupId")?;
    }
    if payload.contains_key("positionInViewFilterGroup") {
        update.position = optional_number(&payload, "positionInViewFilterGroup")?;
    }

    let row: ViewFilterRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE core.\"viewFilter\" SET \"fieldMetadataId\" = $3, \
         operand = $4::core.\"viewFilter_operand_enum\", value = $5::jsonb, \
         \"subFieldName\" = $6, \"relationTargetFieldMetadataId\" = $7, \
         \"viewFilterGroupId\" = $8, \"positionInViewFilterGroup\" = $9, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
         RETURNING {VIEW_FILTER_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .bind(update.field_metadata_id)
    .bind(&update.operand)
    .bind(update.value)
    .bind(&update.sub_field_name)
    .bind(update.relation_target_field_metadata_id)
    .bind(update.view_filter_group_id)
    .bind(update.position)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View filter not found"))?;

    publish_child_event_by_id(
        ctx,
        "viewFilter",
        MetadataEventType::Updated,
        &row.id.to_string(),
        before,
        Some(view_filter_dto(&row)),
    )
    .await;

    Ok(view_filter_dto(&row))
}

struct ViewFilterUpdate {
    field_metadata_id: Uuid,
    operand: String,
    value: Value,
    sub_field_name: Option<String>,
    relation_target_field_metadata_id: Option<Uuid>,
    view_filter_group_id: Option<Uuid>,
    position: Option<f64>,
}

async fn load_view_filter(
    ctx: &OperationContext<'_>,
    id: Uuid,
) -> Result<ViewFilterRow, GraphQlError> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_FILTER_NODE_COLUMNS} FROM core.\"viewFilter\" WHERE id = $1 \
         AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View filter not found"))
}

pub async fn destroy_view_filter(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewFilter", &input).await?;
    assert_can_modify_view(
        ctx,
        child_parent_view_id(ctx, "viewFilter", id).await?,
        None,
    )
    .await?;
    let row: Option<ViewFilterRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "DELETE FROM core.\"viewFilter\" WHERE id = $1 AND \"workspaceId\" = $2 RETURNING \
         {VIEW_FILTER_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let Some(row) = row else {
        return Err(GraphQlError::not_found("View filter not found"));
    };

    publish_child_event_by_id(
        ctx,
        "viewFilter",
        MetadataEventType::Deleted,
        &row.id.to_string(),
        Some(view_filter_dto(&row)),
        None,
    )
    .await;

    Ok(view_filter_dto(&row))
}

pub async fn replace_view_filters(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let view_id = optional_uuid(&input, "viewId")?
        .ok_or_else(|| GraphQlError::user_input("viewId is required"))?;
    assert_can_modify_view(ctx, Some(view_id), None).await?;
    let owner = view_owner(ctx, view_id).await?;
    let filters = input
        .get("filters")
        .and_then(Value::as_array)
        .ok_or_else(|| GraphQlError::user_input("filters is required"))?;
    let mut prepared = Vec::with_capacity(filters.len());
    for (position, filter) in filters.iter().enumerate() {
        let filter = filter
            .as_object()
            .ok_or_else(|| GraphQlError::user_input("Each filter must be an object"))?;
        let field_metadata_id = optional_uuid(filter, "fieldMetadataId")?
            .ok_or_else(|| GraphQlError::user_input("fieldMetadataId is required"))?;
        if !field_on_object(ctx, field_metadata_id, owner.object_metadata_id).await? {
            return Err(GraphQlError::user_input(format!(
                "Field {field_metadata_id} not found on the view object"
            )));
        }
        let view_filter_group_id = optional_uuid(filter, "viewFilterGroupId")?;
        if let Some(group_id) = view_filter_group_id {
            let belongs_to_view: Option<(Uuid,)> = sqlx::query_as(
                "SELECT id FROM core.\"viewFilterGroup\" WHERE id = $1 AND \"viewId\" = $2 \
                 AND \"workspaceId\" = $3 AND \"deletedAt\" IS NULL",
            )
            .bind(group_id)
            .bind(view_id)
            .bind(ctx.workspace_id)
            .fetch_optional(&ctx.state.core_pool)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;
            if belongs_to_view.is_none() {
                return Err(GraphQlError::user_input(
                    "The filter group does not belong to the view",
                ));
            }
        }
        prepared.push((
            optional_uuid(filter, "id")?.unwrap_or_else(Uuid::new_v4),
            field_metadata_id,
            defaulted_enum(filter, "operand", FILTER_OPERANDS, "CONTAINS")?,
            filter.get("value").cloned().unwrap_or(Value::Null),
            view_filter_group_id,
            optional_number(filter, "positionInViewFilterGroup")?.unwrap_or(position as f64),
            optional_string(filter, "subFieldName")?,
            optional_uuid(filter, "relationTargetFieldMetadataId")?,
        ));
    }

    let mut transaction = ctx
        .state
        .core_pool
        .begin()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let before = sqlx::query_as::<_, ViewFilterRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_FILTER_NODE_COLUMNS} FROM core.\"viewFilter\" \
         WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(view_id)
    .bind(ctx.workspace_id)
    .fetch_all(&mut *transaction)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    sqlx::query("DELETE FROM core.\"viewFilter\" WHERE \"viewId\" = $1 AND \"workspaceId\" = $2")
        .bind(view_id)
        .bind(ctx.workspace_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let mut created = Vec::with_capacity(prepared.len());
    for (
        id,
        field_metadata_id,
        operand,
        value,
        group_id,
        position,
        sub_field_name,
        relation_target_field_metadata_id,
    ) in prepared
    {
        let row = sqlx::query_as::<_, ViewFilterRow>(sqlx::AssertSqlSafe(format!(
            "INSERT INTO core.\"viewFilter\" \
             (id, \"universalIdentifier\", \"fieldMetadataId\", operand, value, \
              \"viewFilterGroupId\", \"positionInViewFilterGroup\", \"subFieldName\", \
              \"viewId\", \"workspaceId\", \"applicationId\", \
              \"relationTargetFieldMetadataId\") \
             VALUES ($1, $2, $3, $4::core.\"viewFilter_operand_enum\", $5::jsonb, $6, $7, $8, \
              $9, $10, $11, $12) RETURNING {VIEW_FILTER_NODE_COLUMNS}"
        )))
        .bind(id)
        .bind(id)
        .bind(field_metadata_id)
        .bind(&operand)
        .bind(value)
        .bind(group_id)
        .bind(position)
        .bind(sub_field_name.as_deref())
        .bind(view_id)
        .bind(ctx.workspace_id)
        .bind(applications.custom_id)
        .bind(relation_target_field_metadata_id)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        created.push(row);
    }
    transaction
        .commit()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    for row in before {
        publish_child_event(
            ctx,
            "viewFilter",
            MetadataEventType::Deleted,
            &row.id.to_string(),
            view_id,
            Some(view_filter_dto(&row)),
            None,
        )
        .await;
    }
    let response = created.iter().map(view_filter_dto).collect::<Vec<_>>();
    for row in created {
        publish_child_event(
            ctx,
            "viewFilter",
            MetadataEventType::Created,
            &row.id.to_string(),
            view_id,
            None,
            Some(view_filter_dto(&row)),
        )
        .await;
    }
    Ok(Value::Array(response))
}

async fn mutate_view_filter_group(
    ctx: &OperationContext<'_>,
    sql: String,
    id: Uuid,
    logical_operator: Option<&String>,
    event_type: MetadataEventType,
    before: Option<Value>,
) -> Result<Value, GraphQlError> {
    let mut query = sqlx::query_as::<_, ViewFilterGroupRow>(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(id)
        .bind(ctx.workspace_id);

    if let Some(logical_operator) = logical_operator {
        query = query.bind(logical_operator);
    }

    let row = query
        .fetch_optional(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?
        .ok_or_else(|| GraphQlError::not_found("View filter group not found"))?;

    publish_child_event_by_id(
        ctx,
        "viewFilterGroup",
        event_type,
        &row.id.to_string(),
        before,
        Some(view_filter_group_dto(&row)),
    )
    .await;

    Ok(view_filter_group_dto(&row))
}

const VIEW_FILTER_GROUP_RETURNING: &str = concat!(
    "RETURNING id, \"parentViewFilterGroupId\" AS parent_view_filter_group_id, ",
    "\"logicalOperator\"::text AS logical_operator, ",
    "\"positionInViewFilterGroup\" AS position, \"viewId\" AS view_id"
);

pub async fn create_view_filter_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let view_id = optional_uuid(&input, "viewId")?
        .ok_or_else(|| GraphQlError::user_input("viewId is required"))?;
    assert_can_modify_view(ctx, Some(view_id), None).await?;
    let _ = view_owner(ctx, view_id).await?;
    let id = optional_uuid(&input, "id")?.unwrap_or_else(Uuid::new_v4);

    let row: ViewFilterGroupRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"viewFilterGroup\" \
         (id, \"universalIdentifier\", \"parentViewFilterGroupId\", \"logicalOperator\", \
          \"positionInViewFilterGroup\", \"viewId\", \"workspaceId\", \"applicationId\") \
         VALUES ($1, $2, $3, $4::core.\"viewFilterGroup_logicaloperator_enum\", $5, $6, $7, $8) \
         {VIEW_FILTER_GROUP_RETURNING}"
    )))
    .bind(id)
    .bind(id)
    .bind(optional_uuid(&input, "parentViewFilterGroupId")?)
    .bind(defaulted_enum(
        &input,
        "logicalOperator",
        LOGICAL_OPERATORS,
        "AND",
    )?)
    .bind(optional_number(&input, "positionInViewFilterGroup")?)
    .bind(view_id)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    publish_child_event_by_id(
        ctx,
        "viewFilterGroup",
        MetadataEventType::Created,
        &row.id.to_string(),
        None,
        Some(view_filter_group_dto(&row)),
    )
    .await;

    Ok(view_filter_group_dto(&row))
}

pub async fn update_view_filter_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewFilterGroup", &input).await?;
    assert_can_modify_view(
        ctx,
        child_parent_view_id(ctx, "viewFilterGroup", id).await?,
        None,
    )
    .await?;
    let before = sqlx::query_as::<_, ViewFilterGroupRow>(
        "SELECT id, \"parentViewFilterGroupId\" AS parent_view_filter_group_id, \
         \"logicalOperator\"::text AS logical_operator, \
         \"positionInViewFilterGroup\" AS position, \"viewId\" AS view_id \
         FROM core.\"viewFilterGroup\" WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .map(|row| view_filter_group_dto(&row));
    let logical_operator = enum_value(&input, "logicalOperator", LOGICAL_OPERATORS)?;
    let sql = match &logical_operator {
        Some(_) => format!(
            "UPDATE core.\"viewFilterGroup\" SET \
             \"logicalOperator\" = $3::core.\"viewFilterGroup_logicaloperator_enum\", \
             \"updatedAt\" = now() WHERE id = $1 AND \"workspaceId\" = $2 \
             {VIEW_FILTER_GROUP_RETURNING}"
        ),
        None => format!(
            "UPDATE core.\"viewFilterGroup\" SET \"updatedAt\" = now() WHERE id = $1 \
             AND \"workspaceId\" = $2 {VIEW_FILTER_GROUP_RETURNING}"
        ),
    };

    mutate_view_filter_group(
        ctx,
        sql,
        id,
        logical_operator.as_ref(),
        MetadataEventType::Updated,
        before,
    )
    .await
}

pub async fn destroy_view_filter_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewFilterGroup", &input).await?;
    assert_can_modify_view(
        ctx,
        child_parent_view_id(ctx, "viewFilterGroup", id).await?,
        None,
    )
    .await?;
    let before = sqlx::query_as::<_, ViewFilterGroupRow>(
        "SELECT id, \"parentViewFilterGroupId\" AS parent_view_filter_group_id, \
         \"logicalOperator\"::text AS logical_operator, \
         \"positionInViewFilterGroup\" AS position, \"viewId\" AS view_id \
         FROM core.\"viewFilterGroup\" WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .map(|row| view_filter_group_dto(&row));
    let deleted =
        sqlx::query("DELETE FROM core.\"viewFilterGroup\" WHERE id = $1 AND \"workspaceId\" = $2")
            .bind(id)
            .bind(ctx.workspace_id)
            .execute(&ctx.state.core_pool)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if deleted.rows_affected() > 0 {
        publish_child_event_by_id(
            ctx,
            "viewFilterGroup",
            MetadataEventType::Deleted,
            &id.to_string(),
            before,
            None,
        )
        .await;
    }

    Ok(Value::Bool(deleted.rows_affected() > 0))
}

pub async fn create_view_sort(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let view_id = optional_uuid(&input, "viewId")?
        .ok_or_else(|| GraphQlError::user_input("viewId is required"))?;
    assert_can_modify_view(ctx, Some(view_id), None).await?;
    let owner = view_owner(ctx, view_id).await?;
    let field_metadata_id = optional_uuid(&input, "fieldMetadataId")?
        .ok_or_else(|| GraphQlError::user_input("fieldMetadataId is required"))?;

    if !field_on_object(ctx, field_metadata_id, owner.object_metadata_id).await? {
        return Err(GraphQlError::user_input(format!(
            "Field {field_metadata_id} not found on the view object"
        )));
    }

    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"viewSort\" WHERE \"fieldMetadataId\" = $1 AND \"viewId\" = $2 \
         AND \"deletedAt\" IS NULL",
    )
    .bind(field_metadata_id)
    .bind(view_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if existing.is_some() {
        return Err(GraphQlError::conflict(
            "A view sort already exists for this field and view",
        ));
    }

    let id = optional_uuid(&input, "id")?.unwrap_or_else(Uuid::new_v4);
    let row: ViewSortRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"viewSort\" \
         (id, \"universalIdentifier\", \"fieldMetadataId\", direction, \"viewId\", \"workspaceId\", \
          \"applicationId\", \"subFieldName\", \"relationTargetFieldMetadataId\") \
         VALUES ($1, $2, $3, $4::core.\"viewSort_direction_enum\", $5, $6, $7, $8, $9) \
         RETURNING {VIEW_SORT_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(id)
    .bind(field_metadata_id)
    .bind(defaulted_enum(&input, "direction", SORT_DIRECTIONS, "ASC")?)
    .bind(view_id)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .bind(optional_string(&input, "subFieldName")?)
    .bind(optional_uuid(&input, "relationTargetFieldMetadataId")?)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    publish_child_event_by_id(
        ctx,
        "viewSort",
        MetadataEventType::Created,
        &row.id.to_string(),
        None,
        Some(view_sort_dto(&row)),
    )
    .await;

    Ok(view_sort_dto(&row))
}

pub async fn update_view_sort(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewSort", &input).await?;
    assert_can_modify_view(ctx, child_parent_view_id(ctx, "viewSort", id).await?, None).await?;
    let before = sqlx::query_as::<_, ViewSortRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_SORT_NODE_COLUMNS} FROM core.\"viewSort\" WHERE id = $1 \
         AND \"workspaceId\" = $2"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .map(|row| view_sort_dto(&row));
    let payload = merged_update(&input);
    let direction = enum_value(&payload, "direction", SORT_DIRECTIONS)?;
    let sql = match &direction {
        Some(_) => format!(
            "UPDATE core.\"viewSort\" SET direction = $3::core.\"viewSort_direction_enum\", \
             \"updatedAt\" = now() WHERE id = $1 AND \"workspaceId\" = $2 \
             RETURNING {VIEW_SORT_NODE_COLUMNS}"
        ),
        None => format!(
            "UPDATE core.\"viewSort\" SET \"updatedAt\" = now() WHERE id = $1 \
             AND \"workspaceId\" = $2 RETURNING {VIEW_SORT_NODE_COLUMNS}"
        ),
    };
    let mut query = sqlx::query_as::<_, ViewSortRow>(sqlx::AssertSqlSafe(sql.to_owned()))
        .bind(id)
        .bind(ctx.workspace_id);

    if let Some(direction) = &direction {
        query = query.bind(direction);
    }

    let row = query
        .fetch_optional(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?
        .ok_or_else(|| GraphQlError::not_found("View sort not found"))?;

    publish_child_event_by_id(
        ctx,
        "viewSort",
        MetadataEventType::Updated,
        &row.id.to_string(),
        before,
        Some(view_sort_dto(&row)),
    )
    .await;

    Ok(view_sort_dto(&row))
}

pub async fn destroy_view_sort(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewSort", &input).await?;
    assert_can_modify_view(ctx, child_parent_view_id(ctx, "viewSort", id).await?, None).await?;
    let before = sqlx::query_as::<_, ViewSortRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_SORT_NODE_COLUMNS} FROM core.\"viewSort\" WHERE id = $1 \
         AND \"workspaceId\" = $2"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .map(|row| view_sort_dto(&row));
    let deleted =
        sqlx::query("DELETE FROM core.\"viewSort\" WHERE id = $1 AND \"workspaceId\" = $2")
            .bind(id)
            .bind(ctx.workspace_id)
            .execute(&ctx.state.core_pool)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;

    if deleted.rows_affected() > 0 {
        publish_child_event_by_id(
            ctx,
            "viewSort",
            MetadataEventType::Deleted,
            &id.to_string(),
            before,
            None,
        )
        .await;
    }

    Ok(Value::Bool(deleted.rows_affected() > 0))
}

pub async fn replace_view_sorts(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let view_id = optional_uuid(&input, "viewId")?
        .ok_or_else(|| GraphQlError::user_input("viewId is required"))?;
    assert_can_modify_view(ctx, Some(view_id), None).await?;
    let owner = view_owner(ctx, view_id).await?;
    let sorts = input
        .get("sorts")
        .and_then(Value::as_array)
        .ok_or_else(|| GraphQlError::user_input("sorts is required"))?;
    let mut prepared = Vec::with_capacity(sorts.len());
    for sort in sorts {
        let sort = sort
            .as_object()
            .ok_or_else(|| GraphQlError::user_input("Each sort must be an object"))?;
        let field_metadata_id = optional_uuid(sort, "fieldMetadataId")?
            .ok_or_else(|| GraphQlError::user_input("fieldMetadataId is required"))?;
        if !field_on_object(ctx, field_metadata_id, owner.object_metadata_id).await? {
            return Err(GraphQlError::user_input(format!(
                "Field {field_metadata_id} not found on the view object"
            )));
        }
        prepared.push((
            optional_uuid(sort, "id")?.unwrap_or_else(Uuid::new_v4),
            field_metadata_id,
            defaulted_enum(sort, "direction", SORT_DIRECTIONS, "ASC")?,
            optional_string(sort, "subFieldName")?,
            optional_uuid(sort, "relationTargetFieldMetadataId")?,
        ));
    }

    let mut transaction = ctx
        .state
        .core_pool
        .begin()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let before = sqlx::query_as::<_, ViewSortRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_SORT_NODE_COLUMNS} FROM core.\"viewSort\" \
         WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(view_id)
    .bind(ctx.workspace_id)
    .fetch_all(&mut *transaction)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    sqlx::query("DELETE FROM core.\"viewSort\" WHERE \"viewId\" = $1 AND \"workspaceId\" = $2")
        .bind(view_id)
        .bind(ctx.workspace_id)
        .execute(&mut *transaction)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let mut created = Vec::with_capacity(prepared.len());
    for (id, field_metadata_id, direction, sub_field_name, relation_target_field_metadata_id) in
        prepared
    {
        let row = sqlx::query_as::<_, ViewSortRow>(sqlx::AssertSqlSafe(format!(
            "INSERT INTO core.\"viewSort\" \
             (id, \"universalIdentifier\", \"fieldMetadataId\", direction, \"viewId\", \
              \"workspaceId\", \"applicationId\", \"subFieldName\", \
              \"relationTargetFieldMetadataId\") \
             VALUES ($1, $2, $3, $4::core.\"viewSort_direction_enum\", $5, $6, $7, $8, $9) \
             RETURNING {VIEW_SORT_NODE_COLUMNS}"
        )))
        .bind(id)
        .bind(id)
        .bind(field_metadata_id)
        .bind(&direction)
        .bind(view_id)
        .bind(ctx.workspace_id)
        .bind(applications.custom_id)
        .bind(sub_field_name.as_deref())
        .bind(relation_target_field_metadata_id)
        .fetch_one(&mut *transaction)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        created.push(row);
    }
    transaction
        .commit()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

    for row in before {
        publish_child_event(
            ctx,
            "viewSort",
            MetadataEventType::Deleted,
            &row.id.to_string(),
            view_id,
            Some(view_sort_dto(&row)),
            None,
        )
        .await;
    }
    let response = created.iter().map(view_sort_dto).collect::<Vec<_>>();
    for row in created {
        publish_child_event(
            ctx,
            "viewSort",
            MetadataEventType::Created,
            &row.id.to_string(),
            view_id,
            None,
            Some(view_sort_dto(&row)),
        )
        .await;
    }
    Ok(Value::Array(response))
}

const VIEW_GROUP_NODE_COLUMNS: &str = concat!(
    "id, \"isVisible\" AS is_visible, \"fieldValue\" AS field_value, position, ",
    "\"viewId\" AS view_id"
);

const VIEW_FIELD_GROUP_NODE_COLUMNS: &str = concat!(
    "id, name, position, \"isVisible\" AS is_visible, \"viewId\" AS view_id, ",
    "\"isActive\" AS is_active"
);

#[derive(sqlx::FromRow)]
pub struct ViewGroupRow {
    pub id: Uuid,
    pub is_visible: bool,
    pub field_value: String,
    pub position: f64,
    pub view_id: Uuid,
}

#[derive(sqlx::FromRow)]
pub struct ViewFieldGroupRow {
    pub id: Uuid,
    pub name: String,
    pub position: f64,
    pub is_visible: bool,
    pub view_id: Uuid,
    pub is_active: bool,
}

pub(super) fn view_group_dto(group: &ViewGroupRow) -> Value {
    json!({
        "id": group.id.to_string(),
        "isVisible": group.is_visible,
        "fieldValue": group.field_value,
        "position": group.position,
        "viewId": group.view_id.to_string(),
    })
}

pub(super) fn view_field_group_dto(group: &ViewFieldGroupRow) -> Value {
    json!({
        "id": group.id.to_string(),
        "name": group.name,
        "position": group.position,
        "isVisible": group.is_visible,
        "viewId": group.view_id.to_string(),
        "isActive": group.is_active,
    })
}

pub async fn create_view_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);

    create_view_group_entry(ctx, &input).await
}

async fn create_view_group_entry(
    ctx: &OperationContext<'_>,
    input: &Map<String, Value>,
) -> Result<Value, GraphQlError> {
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let view_id = optional_uuid(input, "viewId")?
        .ok_or_else(|| GraphQlError::user_input("viewId is required"))?;
    let owner = view_owner(ctx, view_id).await?;
    assert_can_modify_view(ctx, Some(view_id), None).await?;
    if owner.main_group_by_field_metadata_id.is_none() {
        return Err(GraphQlError::user_input(
            "The associated view is not a grouped view: mainGroupByFieldMetadataId is missing.",
        )
        .with_sub_code("MISSING_MAIN_GROUP_BY_FIELD_METADATA_ID"));
    }
    let id = optional_uuid(input, "id")?.unwrap_or_else(Uuid::new_v4);

    let row: ViewGroupRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"viewGroup\" \
         (id, \"universalIdentifier\", \"isVisible\", \"fieldValue\", position, \"viewId\", \
          \"workspaceId\", \"applicationId\") \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING {VIEW_GROUP_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(id)
    .bind(optional_bool(input, "isVisible")?.unwrap_or(true))
    .bind(optional_string(input, "fieldValue")?.unwrap_or_default())
    .bind(optional_number(input, "position")?.unwrap_or(0.0))
    .bind(view_id)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    publish_child_event_by_id(
        ctx,
        "viewGroup",
        MetadataEventType::Created,
        &row.id.to_string(),
        None,
        Some(view_group_dto(&row)),
    )
    .await;

    Ok(view_group_dto(&row))
}

pub async fn create_many_view_groups(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let mut created = Vec::new();

    for entry in inputs_of(ctx)? {
        created.push(create_view_group_entry(ctx, &entry).await?);
    }

    Ok(Value::Array(created))
}

pub async fn update_view_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);

    update_view_group_entry(ctx, &input).await
}

async fn update_view_group_entry(
    ctx: &OperationContext<'_>,
    input: &Map<String, Value>,
) -> Result<Value, GraphQlError> {
    let id = resolve_child_id(ctx, "viewGroup", input).await?;
    assert_can_modify_view(ctx, child_parent_view_id(ctx, "viewGroup", id).await?, None).await?;
    let current: ViewGroupRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_GROUP_NODE_COLUMNS} FROM core.\"viewGroup\" WHERE id = $1 \
         AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View group not found"))?;
    let before = Some(view_group_dto(&current));
    let payload = merged_update(input);

    let mut is_visible = current.is_visible;
    let mut field_value = current.field_value;
    let mut position = current.position;

    if let Some(value) = optional_bool(&payload, "isVisible")? {
        is_visible = value;
    }
    if let Some(value) = optional_string(&payload, "fieldValue")? {
        field_value = value;
    }
    if let Some(value) = optional_number(&payload, "position")? {
        position = value;
    }

    let row: ViewGroupRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE core.\"viewGroup\" SET \"isVisible\" = $3, \"fieldValue\" = $4, position = $5, \
         \"updatedAt\" = now() WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
         RETURNING {VIEW_GROUP_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .bind(is_visible)
    .bind(&field_value)
    .bind(position)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View group not found"))?;

    publish_child_event_by_id(
        ctx,
        "viewGroup",
        MetadataEventType::Updated,
        &row.id.to_string(),
        before,
        Some(view_group_dto(&row)),
    )
    .await;

    Ok(view_group_dto(&row))
}

pub async fn update_many_view_groups(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let mut updated = Vec::new();

    for entry in inputs_of(ctx)? {
        updated.push(update_view_group_entry(ctx, &entry).await?);
    }

    Ok(Value::Array(updated))
}

pub async fn destroy_view_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewGroup", &input).await?;
    assert_can_modify_view(ctx, child_parent_view_id(ctx, "viewGroup", id).await?, None).await?;
    let row: Option<ViewGroupRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "DELETE FROM core.\"viewGroup\" WHERE id = $1 AND \"workspaceId\" = $2 RETURNING \
         {VIEW_GROUP_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let Some(row) = row else {
        return Err(GraphQlError::not_found("View group not found"));
    };

    publish_child_event_by_id(
        ctx,
        "viewGroup",
        MetadataEventType::Deleted,
        &row.id.to_string(),
        Some(view_group_dto(&row)),
        None,
    )
    .await;

    Ok(view_group_dto(&row))
}

pub async fn create_view_field_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);

    create_view_field_group_entry(ctx, &input).await
}

async fn create_view_field_group_entry(
    ctx: &OperationContext<'_>,
    input: &Map<String, Value>,
) -> Result<Value, GraphQlError> {
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let view_id = optional_uuid(input, "viewId")?
        .ok_or_else(|| GraphQlError::user_input("viewId is required"))?;
    assert_can_modify_view(ctx, Some(view_id), None).await?;
    let _ = view_owner(ctx, view_id).await?;
    let id = optional_uuid(input, "id")?.unwrap_or_else(Uuid::new_v4);

    let row: ViewFieldGroupRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.\"viewFieldGroup\" \
         (id, \"universalIdentifier\", name, position, \"isVisible\", \"viewId\", \"workspaceId\", \
          \"applicationId\", \"isActive\") \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, true) \
         RETURNING {VIEW_FIELD_GROUP_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(id)
    .bind(optional_string(input, "name")?.unwrap_or_default())
    .bind(optional_number(input, "position")?.unwrap_or(0.0))
    .bind(optional_bool(input, "isVisible")?.unwrap_or(true))
    .bind(view_id)
    .bind(ctx.workspace_id)
    .bind(applications.custom_id)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    publish_child_event_by_id(
        ctx,
        "viewFieldGroup",
        MetadataEventType::Created,
        &row.id.to_string(),
        None,
        Some(view_field_group_dto(&row)),
    )
    .await;

    Ok(view_field_group_dto(&row))
}

pub async fn create_many_view_field_groups(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let mut created = Vec::new();

    for entry in inputs_of(ctx)? {
        created.push(create_view_field_group_entry(ctx, &entry).await?);
    }

    Ok(Value::Array(created))
}

pub async fn update_view_field_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewFieldGroup", &input).await?;
    assert_can_modify_view(
        ctx,
        child_parent_view_id(ctx, "viewFieldGroup", id).await?,
        None,
    )
    .await?;
    let current: ViewFieldGroupRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {VIEW_FIELD_GROUP_NODE_COLUMNS} FROM core.\"viewFieldGroup\" WHERE id = $1 \
         AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View field group not found"))?;
    let payload = merged_update(&input);

    let mut name = current.name;
    let mut position = current.position;
    let mut is_visible = current.is_visible;

    if let Some(value) = optional_string(&payload, "name")? {
        name = value;
    }
    if let Some(value) = optional_number(&payload, "position")? {
        position = value;
    }
    if let Some(value) = optional_bool(&payload, "isVisible")? {
        is_visible = value;
    }

    let row: ViewFieldGroupRow = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "UPDATE core.\"viewFieldGroup\" SET name = $3, position = $4, \"isVisible\" = $5, \
         \"updatedAt\" = now() WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
         RETURNING {VIEW_FIELD_GROUP_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .bind(&name)
    .bind(position)
    .bind(is_visible)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("View field group not found"))?;

    publish_child_event_by_id(
        ctx,
        "viewFieldGroup",
        MetadataEventType::Updated,
        &row.id.to_string(),
        None,
        Some(view_field_group_dto(&row)),
    )
    .await;

    Ok(view_field_group_dto(&row))
}

pub async fn destroy_view_field_group(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let input = input_of(ctx);
    let id = resolve_child_id(ctx, "viewFieldGroup", &input).await?;
    assert_can_modify_view(
        ctx,
        child_parent_view_id(ctx, "viewFieldGroup", id).await?,
        None,
    )
    .await?;
    let row: Option<ViewFieldGroupRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "DELETE FROM core.\"viewFieldGroup\" WHERE id = $1 AND \"workspaceId\" = $2 RETURNING \
         {VIEW_FIELD_GROUP_NODE_COLUMNS}"
    )))
    .bind(id)
    .bind(ctx.workspace_id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let Some(row) = row else {
        return Err(GraphQlError::not_found("View field group not found"));
    };

    publish_child_event_by_id(
        ctx,
        "viewFieldGroup",
        MetadataEventType::Deleted,
        &row.id.to_string(),
        Some(view_field_group_dto(&row)),
        None,
    )
    .await;

    Ok(view_field_group_dto(&row))
}

#[cfg(test)]
mod event_routing_tests {
    use super::*;

    #[test]
    fn deleted_view_child_retains_parent_id_from_its_before_record() {
        let view_id = Uuid::new_v4();
        let before = json!({"id": Uuid::new_v4().to_string(), "viewId": view_id.to_string()});

        assert_eq!(
            child_parent_view_id_from_event(MetadataEventType::Deleted, Some(&before), None),
            Some(view_id)
        );
    }
}
