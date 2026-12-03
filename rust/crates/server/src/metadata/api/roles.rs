use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sqlx::FromRow;
use sqlx::PgPool;
use uuid::Uuid;

use super::errors::GraphQlError;
use super::service::assert_permission_flag;
use super::service::format_timestamp;
use super::service::OperationContext;
use crate::permissions::current_user_workspace_permissions_for_auth;

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    match ctx.selection.name.as_str() {
        "getRoles" if ctx.is_query => get_roles(ctx).await,
        "getRole" if ctx.is_query => get_role(ctx).await,
        "getPermissionFlags" if ctx.is_query => get_permission_flags(ctx).await,
        "accessGroupPropagationProgress" if ctx.is_query => {
            access_group_propagation_progress(ctx).await
        }
        "createOneRole" if !ctx.is_query => create_one_role(ctx).await,
        "updateOneRole" if !ctx.is_query => update_one_role(ctx).await,
        "deleteOneRole" if !ctx.is_query => delete_one_role(ctx).await,
        "updateWorkspaceMemberRole" if !ctx.is_query => update_workspace_member_role(ctx).await,
        "upsertObjectPermissions" if !ctx.is_query => upsert_object_permissions(ctx).await,
        "upsertFieldPermissions" if !ctx.is_query => upsert_field_permissions(ctx).await,
        "upsertPermissionFlags" if !ctx.is_query => upsert_permission_flags(ctx).await,
        "upsertRowLevelPermissionRules" if !ctx.is_query => {
            upsert_row_level_permission_rules(ctx).await
        }
        "updateWorkspaceMemberSettings" if !ctx.is_query => {
            update_workspace_member_settings(ctx).await
        }
        _ => Err(GraphQlError::validation(format!(
            "Cannot query field \"{}\" on type.",
            ctx.selection.name
        ))),
    }
}

fn invalid_input(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message)
}

fn arg_object(ctx: &OperationContext<'_>, names: &[&str]) -> Value {
    for name in names {
        if let Some(value) = ctx.selection.argument(name) {
            if value.is_object() {
                return value.clone();
            }
        }
        if let Some(value) = ctx.variables.get(*name) {
            if value.is_object() {
                return value.clone();
            }
        }
    }
    json!({})
}

fn arg_value(ctx: &OperationContext<'_>, names: &[&str]) -> Value {
    for name in names {
        if let Some(value) = ctx.selection.argument(name) {
            return value.clone();
        }
        if let Some(value) = ctx.variables.get(*name) {
            return value.clone();
        }
    }
    Value::Null
}

fn require_uuid(value: Option<&Value>, property: &str) -> Result<Uuid, GraphQlError> {
    value
        .and_then(Value::as_str)
        .and_then(|raw| Uuid::parse_str(raw.trim()).ok())
        .ok_or_else(|| invalid_input(format!("{property} must be a valid UUID")))
}

fn optional_bool(object: &Map<String, Value>, property: &str, default: bool) -> bool {
    object
        .get(property)
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

fn json_bool_opt(object: &Map<String, Value>, property: &str) -> Option<bool> {
    match object.get(property) {
        None | Some(Value::Null) => None,
        Some(Value::Bool(value)) => Some(*value),
        Some(_) => None,
    }
}

fn optional_string_field(object: &Map<String, Value>, property: &str) -> Option<Option<String>> {
    match object.get(property) {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(value)) => Some(Some(value.clone())),
        Some(_) => Some(None),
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

#[derive(Debug, FromRow)]
struct RoleFullRow {
    id: Uuid,
    universal_identifier: Uuid,
    application_id: Uuid,
    label: String,
    description: Option<String>,
    icon: Option<String>,
    is_editable: bool,
    can_be_assigned_to_users: bool,
    can_be_assigned_to_agents: bool,
    can_be_assigned_to_api_keys: bool,
    can_update_all_settings: bool,
    can_access_all_tools: bool,
    can_access_all_agent_chat_channels: bool,
    can_read_all_object_records: bool,
    can_update_all_object_records: bool,
    can_soft_delete_all_object_records: bool,
    can_destroy_all_object_records: bool,
    can_create_all_object_records: bool,
    created_at: chrono::DateTime<chrono::Utc>,
    updated_at: chrono::DateTime<chrono::Utc>,
}

const ROLE_SELECT: &str = concat!(
    "id, \"universalIdentifier\" AS universal_identifier, ",
    "\"applicationId\" AS application_id, label, description, icon, ",
    "\"isEditable\" AS is_editable, \"canBeAssignedToUsers\" AS can_be_assigned_to_users, ",
    "\"canBeAssignedToAgents\" AS can_be_assigned_to_agents, ",
    "\"canBeAssignedToApiKeys\" AS can_be_assigned_to_api_keys, ",
    "\"canUpdateAllSettings\" AS can_update_all_settings, ",
    "\"canAccessAllTools\" AS can_access_all_tools, ",
    "\"canAccessAllAgentChatChannels\" AS can_access_all_agent_chat_channels, ",
    "\"canReadAllObjectRecords\" AS can_read_all_object_records, ",
    "\"canUpdateAllObjectRecords\" AS can_update_all_object_records, ",
    "\"canSoftDeleteAllObjectRecords\" AS can_soft_delete_all_object_records, ",
    "\"canDestroyAllObjectRecords\" AS can_destroy_all_object_records, ",
    "\"canCreateAllObjectRecords\" AS can_create_all_object_records, ",
    "\"createdAt\" AS created_at, \"updatedAt\" AS updated_at"
);

#[derive(Debug, FromRow)]
struct ObjectPermissionRow {
    id: Uuid,
    role_id: Uuid,
    object_metadata_id: Uuid,
    can_read: Option<bool>,
    can_update: Option<bool>,
    can_soft_delete: Option<bool>,
    can_destroy: Option<bool>,
    can_create: Option<bool>,
}

#[derive(Debug, FromRow)]
struct FieldPermissionRow {
    id: Uuid,
    role_id: Uuid,
    object_metadata_id: Uuid,
    field_metadata_id: Uuid,
    can_read: Option<bool>,
    can_update: Option<bool>,
    predicate_group_id: Option<Uuid>,
}

#[derive(Debug, FromRow)]
struct PermissionFlagLinkRow {
    id: Uuid,
    role_id: Uuid,
    key: String,
}

#[derive(Debug, FromRow)]
struct RuleRow {
    id: Uuid,
    role_id: Uuid,
    object_metadata_id: Uuid,
    can_read: bool,
    can_create: bool,
    can_update: bool,
    can_soft_delete: bool,
    can_destroy: bool,
}

#[derive(Debug, FromRow)]
struct MemberRow {
    role_id: Uuid,
    id: Uuid,
    user_id: Uuid,
    user_email: Option<String>,
    first_name: Option<String>,
    last_name: Option<String>,
    avatar_url: Option<String>,
}

fn object_permission_dto(row: &ObjectPermissionRow) -> Value {
    json!({
        "__typename": "ObjectPermission",
        "id": row.id.to_string(),
        "roleId": row.role_id.to_string(),
        "objectMetadataId": row.object_metadata_id.to_string(),
        "canReadObjectRecords": row.can_read,
        "canUpdateObjectRecords": row.can_update,
        "canSoftDeleteObjectRecords": row.can_soft_delete,
        "canDestroyObjectRecords": row.can_destroy,
        "canCreateObjectRecords": row.can_create,
        "unreadableFields": [],
        "uneditableFields": [],
    })
}

fn field_permission_dto(row: &FieldPermissionRow) -> Value {
    json!({
        "__typename": "FieldPermission",
        "id": row.id.to_string(),
        "roleId": row.role_id.to_string(),
        "objectMetadataId": row.object_metadata_id.to_string(),
        "fieldMetadataId": row.field_metadata_id.to_string(),
        "canReadFieldValue": row.can_read,
        "canUpdateFieldValue": row.can_update,
        "rowLevelPermissionPredicateGroupId": row.predicate_group_id.map(|id| id.to_string()),
    })
}

fn flag_dto(row: &PermissionFlagLinkRow) -> Value {
    json!({
        "__typename": "RolePermissionFlag",
        "id": row.id.to_string(),
        "roleId": row.role_id.to_string(),
        "flag": row.key,
    })
}

fn rule_dto(row: &RuleRow) -> Value {
    json!({
        "__typename": "RowLevelPermissionRule",
        "id": row.id.to_string(),
        "roleId": row.role_id.to_string(),
        "objectMetadataId": row.object_metadata_id.to_string(),
        "canReadRecords": row.can_read,
        "canCreateRecords": row.can_create,
        "canUpdateRecords": row.can_update,
        "canSoftDeleteRecords": row.can_soft_delete,
        "canDestroyRecords": row.can_destroy,
    })
}

fn member_dto(row: &MemberRow) -> Value {
    json!({
        "id": row.id.to_string(),
        "userId": row.user_id.to_string(),
        "userEmail": row.user_email.clone().unwrap_or_default(),
        "name": {
            "firstName": row.first_name.clone().unwrap_or_default(),
            "lastName": row.last_name.clone().unwrap_or_default(),
        },
        "avatarUrl": row.avatar_url.clone().unwrap_or_default(),
    })
}

async fn load_children(
    pool: &PgPool,
    workspace_id: Uuid,
) -> Result<
    (
        std::collections::HashMap<Uuid, Vec<ObjectPermissionRow>>,
        std::collections::HashMap<Uuid, Vec<FieldPermissionRow>>,
        std::collections::HashMap<Uuid, Vec<PermissionFlagLinkRow>>,
        std::collections::HashMap<Uuid, Vec<RuleRow>>,
        std::collections::HashMap<Uuid, Vec<MemberRow>>,
    ),
    GraphQlError,
> {
    let object_rows: Vec<ObjectPermissionRow> = sqlx::query_as(sqlx::AssertSqlSafe(
        "SELECT id, \"roleId\" AS role_id, \"objectMetadataId\" AS object_metadata_id, \
         \"canReadObjectRecords\" AS can_read, \"canUpdateObjectRecords\" AS can_update, \
         \"canSoftDeleteObjectRecords\" AS can_soft_delete, \
         \"canDestroyObjectRecords\" AS can_destroy, \"canCreateObjectRecords\" AS can_create \
         FROM core.\"objectPermission\" WHERE \"workspaceId\" = $1",
    ))
    .bind(workspace_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let field_rows: Vec<FieldPermissionRow> = sqlx::query_as(sqlx::AssertSqlSafe(
        "SELECT id, \"roleId\" AS role_id, \"objectMetadataId\" AS object_metadata_id, \
         \"fieldMetadataId\" AS field_metadata_id, \"canReadFieldValue\" AS can_read, \
         \"canUpdateFieldValue\" AS can_update, \
         \"rowLevelPermissionPredicateGroupId\" AS predicate_group_id \
         FROM core.\"fieldPermission\" WHERE \"workspaceId\" = $1",
    ))
    .bind(workspace_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let flag_rows: Vec<PermissionFlagLinkRow> = sqlx::query_as(sqlx::AssertSqlSafe(
        "SELECT rpf.id, rpf.\"roleId\" AS role_id, pf.key \
         FROM core.\"rolePermissionFlag\" rpf \
         JOIN core.\"permissionFlag\" pf ON pf.id = rpf.\"permissionFlagId\" \
         WHERE rpf.\"workspaceId\" = $1",
    ))
    .bind(workspace_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let rule_rows: Vec<RuleRow> = sqlx::query_as(sqlx::AssertSqlSafe(
        "SELECT id, \"roleId\" AS role_id, \"objectMetadataId\" AS object_metadata_id, \
         \"canReadRecords\" AS can_read, \"canCreateRecords\" AS can_create, \
         \"canUpdateRecords\" AS can_update, \"canSoftDeleteRecords\" AS can_soft_delete, \
         \"canDestroyRecords\" AS can_destroy \
         FROM core.\"rowLevelPermissionRule\" WHERE \"workspaceId\" = $1",
    ))
    .bind(workspace_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let workspace_schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let member_rows: Vec<MemberRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT rt.\"roleId\" AS role_id, wm.id, wm.\"userId\" AS user_id, \
         wm.\"userEmail\" AS user_email, wm.\"nameFirstName\" AS first_name, \
         wm.\"nameLastName\" AS last_name, wm.\"avatarUrl\" AS avatar_url \
         FROM core.\"roleTarget\" rt \
         JOIN core.\"userWorkspace\" uw ON uw.id = rt.\"userWorkspaceId\" \
         JOIN \"{workspace_schema}\".\"workspaceMember\" wm ON wm.\"userId\" = uw.\"userId\" \
         WHERE rt.\"workspaceId\" = $1 AND rt.\"userWorkspaceId\" IS NOT NULL \
         AND rt.\"isSystemSideEffect\" = false AND wm.\"deletedAt\" IS NULL \
         ORDER BY rt.\"createdAt\", rt.id",
    )))
    .bind(workspace_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let group = |rows: Vec<ObjectPermissionRow>| {
        let mut map: std::collections::HashMap<Uuid, Vec<ObjectPermissionRow>> = Default::default();
        for row in rows {
            map.entry(row.role_id).or_default().push(row);
        }
        map
    };
    let objects = group(object_rows);
    let mut fields: std::collections::HashMap<Uuid, Vec<FieldPermissionRow>> = Default::default();
    for row in field_rows {
        fields.entry(row.role_id).or_default().push(row);
    }
    let mut flags: std::collections::HashMap<Uuid, Vec<PermissionFlagLinkRow>> = Default::default();
    for row in flag_rows {
        flags.entry(row.role_id).or_default().push(row);
    }
    let mut rules: std::collections::HashMap<Uuid, Vec<RuleRow>> = Default::default();
    for row in rule_rows {
        rules.entry(row.role_id).or_default().push(row);
    }
    let mut members: std::collections::HashMap<Uuid, Vec<MemberRow>> = Default::default();
    for row in member_rows {
        members.entry(row.role_id).or_default().push(row);
    }
    Ok((objects, fields, flags, rules, members))
}

fn role_node(
    role: &RoleFullRow,
    objects: &[ObjectPermissionRow],
    fields: &[FieldPermissionRow],
    flags: &[PermissionFlagLinkRow],
    rules: &[RuleRow],
    members: &[MemberRow],
) -> Value {
    json!({
        "__typename": "Role",
        "id": role.id.to_string(),
        "universalIdentifier": role.universal_identifier.to_string(),
        "applicationId": role.application_id.to_string(),
        "label": role.label,
        "description": role.description,
        "icon": role.icon,
        "isEditable": role.is_editable,
        "canBeAssignedToUsers": role.can_be_assigned_to_users,
        "canBeAssignedToAgents": role.can_be_assigned_to_agents,
        "canBeAssignedToApiKeys": role.can_be_assigned_to_api_keys,
        "canUpdateAllSettings": role.can_update_all_settings,
        "canAccessAllTools": role.can_access_all_tools,
        "canAccessAllAgentChatChannels": role.can_access_all_agent_chat_channels,
        "canReadAllObjectRecords": role.can_read_all_object_records,
        "canUpdateAllObjectRecords": role.can_update_all_object_records,
        "canSoftDeleteAllObjectRecords": role.can_soft_delete_all_object_records,
        "canDestroyAllObjectRecords": role.can_destroy_all_object_records,
        "canCreateAllObjectRecords": role.can_create_all_object_records,
        "createdAt": format_timestamp(role.created_at),
        "updatedAt": format_timestamp(role.updated_at),
        "objectPermissions": objects.iter().map(object_permission_dto).collect::<Vec<_>>(),
        "fieldPermissions": fields.iter().map(field_permission_dto).collect::<Vec<_>>(),
        "permissionFlags": flags.iter().map(flag_dto).collect::<Vec<_>>(),
        "rowLevelPermissionRules": rules.iter().map(rule_dto).collect::<Vec<_>>(),
        "workspaceMembers": members.iter().map(member_dto).collect::<Vec<_>>(),
    })
}

async fn load_role(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
) -> Result<Option<RoleFullRow>, GraphQlError> {
    sqlx::query_as::<_, RoleFullRow>(sqlx::AssertSqlSafe(format!(
        "SELECT {ROLE_SELECT} FROM core.role WHERE id = $1 AND \"workspaceId\" = $2"
    )))
    .bind(id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))
}

fn role_not_found() -> GraphQlError {
    GraphQlError::not_found("Role not found").with_extensions(json!({
        "subCode": "ROLE_NOT_FOUND",
        "userFriendlyMessage": "Role not found.",
    }))
}

pub(super) async fn role_node_by_id(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
) -> Result<Option<Value>, GraphQlError> {
    let Some(role) = load_role(pool, workspace_id, id).await? else {
        return Ok(None);
    };
    let (objects, fields, flags, rules, members) = load_children(pool, workspace_id).await?;
    Ok(Some(role_node(
        &role,
        objects.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
        fields.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
        flags.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
        rules.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
        members.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
    )))
}

async fn get_roles(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let pool = &ctx.state.core_pool;
    let roles: Vec<RoleFullRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT {ROLE_SELECT} FROM core.role WHERE \"workspaceId\" = $1 ORDER BY \"createdAt\", id"
    )))
    .bind(ctx.workspace_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let (objects, fields, flags, rules, members) = load_children(pool, ctx.workspace_id).await?;
    Ok(Value::Array(
        roles
            .iter()
            .map(|role| {
                role_node(
                    role,
                    objects.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
                    fields.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
                    flags.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
                    rules.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
                    members.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
                )
            })
            .collect(),
    ))
}

async fn get_role(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let id = require_uuid(Some(&arg_value(ctx, &["id"])), "id")?;
    let pool = &ctx.state.core_pool;
    let role = load_role(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(role_not_found)?;
    let (objects, fields, flags, rules, members) = load_children(pool, ctx.workspace_id).await?;
    Ok(role_node(
        &role,
        objects.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
        fields.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
        flags.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
        rules.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
        members.get(&role.id).map(Vec::as_slice).unwrap_or_default(),
    ))
}

async fn get_permission_flags(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let rows: Vec<(Uuid, String, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, key, \"permissionType\"::text, \"applicationId\" FROM core.\"permissionFlag\" \
         WHERE \"workspaceId\" = $1 ORDER BY key",
    )
    .bind(ctx.workspace_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(Value::Array(
        rows.into_iter()
            .map(|(id, key, permission_type, application_id)| {
                json!({
                    "id": id.to_string(),
                    "universalIdentifier": id.to_string(),
                    "key": key,
                    "permissionType": permission_type,
                    "applicationId": application_id.map(|value| value.to_string()),
                })
            })
            .collect(),
    ))
}

async fn access_group_propagation_progress(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    Ok(json!({
        "totalRecordCount": 0,
        "remainingRecordCount": 0,
        "isInProgress": false,
    }))
}

async fn create_one_role(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let input = arg_object(ctx, &["createRoleInput", "input"]);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("createRoleInput must be an object"))?;
    let label = input
        .get("label")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| invalid_input("label is required"))?
        .to_string();
    let pool = &ctx.state.core_pool;
    let application_id = workspace_application_id(pool, ctx.workspace_id).await?;
    let id = match input.get("id") {
        Some(value) => require_uuid(Some(value), "id")?,
        None => Uuid::new_v4(),
    };
    let description = input
        .get("description")
        .and_then(Value::as_str)
        .map(str::to_string);
    let icon = input
        .get("icon")
        .and_then(Value::as_str)
        .map(str::to_string);
    let row = sqlx::query_as::<_, RoleFullRow>(sqlx::AssertSqlSafe(format!(
        "INSERT INTO core.role \
         (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", label, description, \
          icon, \"isEditable\", \"canBeAssignedToUsers\", \"canBeAssignedToAgents\", \
          \"canBeAssignedToApiKeys\", \"canUpdateAllSettings\", \"canAccessAllTools\", \
          \"canAccessAllAgentChatChannels\", \"canReadAllObjectRecords\", \
          \"canUpdateAllObjectRecords\", \"canSoftDeleteAllObjectRecords\", \
          \"canDestroyAllObjectRecords\", \"canCreateAllObjectRecords\") \
         VALUES ($1, $1, $2, $3, $4, $5, $6, true, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) \
         RETURNING {ROLE_SELECT}"
    )))
    .bind(id)
    .bind(application_id)
    .bind(ctx.workspace_id)
    .bind(&label)
    .bind(&description)
    .bind(&icon)
    .bind(optional_bool(input, "canBeAssignedToUsers", true))
    .bind(optional_bool(input, "canBeAssignedToAgents", false))
    .bind(optional_bool(input, "canBeAssignedToApiKeys", false))
    .bind(optional_bool(input, "canUpdateAllSettings", false))
    .bind(optional_bool(input, "canAccessAllTools", false))
    .bind(optional_bool(input, "canAccessAllAgentChatChannels", false))
    .bind(optional_bool(input, "canReadAllObjectRecords", false))
    .bind(optional_bool(input, "canUpdateAllObjectRecords", false))
    .bind(optional_bool(input, "canSoftDeleteAllObjectRecords", false))
    .bind(optional_bool(input, "canDestroyAllObjectRecords", false))
    .bind(optional_bool(input, "canCreateAllObjectRecords", false))
    .fetch_one(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    ctx.state
        .permission_cache
        .invalidate_workspace(ctx.workspace_id);
    let (objects, fields, flags, rules, members) = load_children(pool, ctx.workspace_id).await?;
    Ok(role_node(
        &row,
        objects.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
        fields.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
        flags.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
        rules.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
        members.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
    ))
}

async fn update_one_role(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let input = arg_object(ctx, &["updateRoleInput", "input"]);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("updateRoleInput must be an object"))?;
    let id = require_uuid(input.get("id"), "id")?;
    let update = input
        .get("update")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let pool = &ctx.state.core_pool;
    let existing = load_role(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(role_not_found)?;
    if !existing.is_editable {
        return Err(
            GraphQlError::forbidden("The default role cannot be updated")
                .with_extensions(json!({"subCode": "DEFAULT_ROLE_CANNOT_BE_UPDATED"})),
        );
    }

    let label = match update.get("label").and_then(Value::as_str) {
        Some(value) if !value.trim().is_empty() => value.to_string(),
        Some(_) => return Err(invalid_input("label must not be empty")),
        None => existing.label.clone(),
    };
    let description = match optional_string_field(&update, "description") {
        Some(value) => value,
        None => existing.description.clone(),
    };
    let icon = match optional_string_field(&update, "icon") {
        Some(value) => value,
        None => existing.icon.clone(),
    };
    let row = sqlx::query_as::<_, RoleFullRow>(sqlx::AssertSqlSafe(format!(
        "UPDATE core.role SET label = $2, description = $3, icon = $4, \
         \"canBeAssignedToUsers\" = $5, \"canBeAssignedToAgents\" = $6, \
         \"canBeAssignedToApiKeys\" = $7, \"canUpdateAllSettings\" = $8, \
         \"canAccessAllTools\" = $9, \"canAccessAllAgentChatChannels\" = $10, \
         \"canReadAllObjectRecords\" = $11, \"canUpdateAllObjectRecords\" = $12, \
         \"canSoftDeleteAllObjectRecords\" = $13, \"canDestroyAllObjectRecords\" = $14, \
         \"canCreateAllObjectRecords\" = $15, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $16 RETURNING {ROLE_SELECT}"
    )))
    .bind(id)
    .bind(&label)
    .bind(&description)
    .bind(&icon)
    .bind(optional_bool(
        &update,
        "canBeAssignedToUsers",
        existing.can_be_assigned_to_users,
    ))
    .bind(optional_bool(
        &update,
        "canBeAssignedToAgents",
        existing.can_be_assigned_to_agents,
    ))
    .bind(optional_bool(
        &update,
        "canBeAssignedToApiKeys",
        existing.can_be_assigned_to_api_keys,
    ))
    .bind(optional_bool(
        &update,
        "canUpdateAllSettings",
        existing.can_update_all_settings,
    ))
    .bind(optional_bool(
        &update,
        "canAccessAllTools",
        existing.can_access_all_tools,
    ))
    .bind(optional_bool(
        &update,
        "canAccessAllAgentChatChannels",
        existing.can_access_all_agent_chat_channels,
    ))
    .bind(optional_bool(
        &update,
        "canReadAllObjectRecords",
        existing.can_read_all_object_records,
    ))
    .bind(optional_bool(
        &update,
        "canUpdateAllObjectRecords",
        existing.can_update_all_object_records,
    ))
    .bind(optional_bool(
        &update,
        "canSoftDeleteAllObjectRecords",
        existing.can_soft_delete_all_object_records,
    ))
    .bind(optional_bool(
        &update,
        "canDestroyAllObjectRecords",
        existing.can_destroy_all_object_records,
    ))
    .bind(optional_bool(
        &update,
        "canCreateAllObjectRecords",
        existing.can_create_all_object_records,
    ))
    .bind(ctx.workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(role_not_found)?;

    ctx.state
        .permission_cache
        .invalidate_workspace(ctx.workspace_id);
    let (objects, fields, flags, rules, members) = load_children(pool, ctx.workspace_id).await?;
    Ok(role_node(
        &row,
        objects.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
        fields.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
        flags.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
        rules.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
        members.get(&row.id).map(Vec::as_slice).unwrap_or_default(),
    ))
}

async fn delete_one_role(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let role_id = require_uuid(Some(&arg_value(ctx, &["roleId"])), "roleId")?;
    let pool = &ctx.state.core_pool;
    let existing = load_role(pool, ctx.workspace_id, role_id)
        .await?
        .ok_or_else(role_not_found)?;
    if !existing.is_editable {
        return Err(
            GraphQlError::forbidden("The default role cannot be deleted")
                .with_extensions(json!({"subCode": "DEFAULT_ROLE_CANNOT_BE_DELETED"})),
        );
    }
    for statement in [
        "DELETE FROM core.\"rowLevelPermissionPredicate\" WHERE \"roleId\" = $1",
        "DELETE FROM core.\"rowLevelPermissionPredicateGroup\" WHERE \"roleId\" = $1",
        "DELETE FROM core.\"rowLevelPermissionRule\" WHERE \"roleId\" = $1",
        "DELETE FROM core.\"fieldPermission\" WHERE \"roleId\" = $1",
        "DELETE FROM core.\"objectPermission\" WHERE \"roleId\" = $1",
        "DELETE FROM core.\"rolePermissionFlag\" WHERE \"roleId\" = $1",
        "DELETE FROM core.\"roleTarget\" WHERE \"roleId\" = $1",
        "DELETE FROM core.role WHERE id = $1",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(statement))
            .bind(role_id)
            .execute(pool)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;
    }
    ctx.state
        .permission_cache
        .invalidate_workspace(ctx.workspace_id);
    Ok(Value::String(existing.id.to_string()))
}

async fn update_workspace_member_role(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let workspace_member_id = require_uuid(
        Some(&arg_value(ctx, &["workspaceMemberId"])),
        "workspaceMemberId",
    )?;
    let role_id = require_uuid(Some(&arg_value(ctx, &["roleId"])), "roleId")?;
    let pool = &ctx.state.core_pool;
    load_role(pool, ctx.workspace_id, role_id)
        .await?
        .ok_or_else(role_not_found)?;
    let updated = sqlx::query(sqlx::AssertSqlSafe(
        "UPDATE core.\"roleTarget\" SET \"roleId\" = $2, \"updatedAt\" = now() \
         WHERE \"workspaceId\" = $3 AND \"userWorkspaceId\" = $1 AND \"isSystemSideEffect\" = false",
    ))
    .bind(workspace_member_id)
    .bind(role_id)
    .bind(ctx.workspace_id)
    .execute(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    if updated.rows_affected() == 0 {
        let application_id = workspace_application_id(pool, ctx.workspace_id).await?;
        let id = Uuid::new_v4();
        sqlx::query(sqlx::AssertSqlSafe(
            "INSERT INTO core.\"roleTarget\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \"roleId\", \
              \"userWorkspaceId\", \"isSystemSideEffect\") \
             VALUES ($1, $1, $2, $3, $4, $5, false)",
        ))
        .bind(id)
        .bind(application_id)
        .bind(ctx.workspace_id)
        .bind(role_id)
        .bind(workspace_member_id)
        .execute(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    }
    ctx.state
        .permission_cache
        .invalidate_workspace(ctx.workspace_id);
    Ok(json!({ "id": workspace_member_id.to_string() }))
}

async fn upsert_object_permissions(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let input = arg_object(ctx, &["upsertObjectPermissionsInput", "input"]);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("upsertObjectPermissionsInput must be an object"))?;
    let role_id = require_uuid(input.get("roleId"), "roleId")?;
    let permissions = input
        .get("objectPermissions")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty())
        .ok_or_else(|| invalid_input("objectPermissions must contain at least one element"))?
        .clone();
    let pool = &ctx.state.core_pool;
    load_role(pool, ctx.workspace_id, role_id)
        .await?
        .ok_or_else(role_not_found)?;
    let application_id = workspace_application_id(pool, ctx.workspace_id).await?;
    let mut nodes = Vec::new();
    for permission in &permissions {
        let Some(object) = permission.as_object() else {
            return Err(invalid_input("each object permission must be an object"));
        };
        let object_metadata_id = require_uuid(object.get("objectMetadataId"), "objectMetadataId")?;
        let id = Uuid::new_v4();
        let row = sqlx::query_as::<_, ObjectPermissionRow>(sqlx::AssertSqlSafe(
            "INSERT INTO core.\"objectPermission\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \"roleId\", \
              \"objectMetadataId\", \"canReadObjectRecords\", \"canUpdateObjectRecords\", \
              \"canSoftDeleteObjectRecords\", \"canDestroyObjectRecords\", \"canCreateObjectRecords\") \
             VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (\"objectMetadataId\", \"roleId\") DO UPDATE SET \
              \"canReadObjectRecords\" = $6, \"canUpdateObjectRecords\" = $7, \
              \"canSoftDeleteObjectRecords\" = $8, \"canDestroyObjectRecords\" = $9, \
              \"canCreateObjectRecords\" = $10, \"updatedAt\" = now() \
             RETURNING id, \"roleId\" AS role_id, \"objectMetadataId\" AS object_metadata_id, \
              \"canReadObjectRecords\" AS can_read, \"canUpdateObjectRecords\" AS can_update, \
              \"canSoftDeleteObjectRecords\" AS can_soft_delete, \
              \"canDestroyObjectRecords\" AS can_destroy, \"canCreateObjectRecords\" AS can_create",
        ))
        .bind(id)
        .bind(application_id)
        .bind(ctx.workspace_id)
        .bind(role_id)
        .bind(object_metadata_id)
        .bind(json_bool_opt(object, "canReadObjectRecords"))
        .bind(json_bool_opt(object, "canUpdateObjectRecords"))
        .bind(json_bool_opt(object, "canSoftDeleteObjectRecords"))
        .bind(json_bool_opt(object, "canDestroyObjectRecords"))
        .bind(json_bool_opt(object, "canCreateObjectRecords"))
        .fetch_one(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        nodes.push(object_permission_dto(&row));
    }
    ctx.state
        .permission_cache
        .invalidate_workspace(ctx.workspace_id);
    Ok(Value::Array(nodes))
}

async fn upsert_field_permissions(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let input = arg_object(ctx, &["upsertFieldPermissionsInput", "input"]);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("upsertFieldPermissionsInput must be an object"))?;
    let role_id = require_uuid(input.get("roleId"), "roleId")?;
    let permissions = input
        .get("fieldPermissions")
        .and_then(Value::as_array)
        .ok_or_else(|| invalid_input("fieldPermissions must be an array"))?
        .clone();
    let pool = &ctx.state.core_pool;
    load_role(pool, ctx.workspace_id, role_id)
        .await?
        .ok_or_else(role_not_found)?;
    let application_id = workspace_application_id(pool, ctx.workspace_id).await?;
    let mut nodes = Vec::new();
    for permission in &permissions {
        let Some(object) = permission.as_object() else {
            return Err(invalid_input("each field permission must be an object"));
        };
        let object_metadata_id = require_uuid(object.get("objectMetadataId"), "objectMetadataId")?;
        let field_metadata_id = require_uuid(object.get("fieldMetadataId"), "fieldMetadataId")?;
        let predicate_group_id = match object.get("rowLevelPermissionPredicateGroupId") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_uuid(
                Some(value),
                "rowLevelPermissionPredicateGroupId",
            )?),
        };
        let can_read = json_bool_opt(object, "canReadFieldValue");
        let can_update = json_bool_opt(object, "canUpdateFieldValue");
        let existing_id: Option<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(
            "SELECT id FROM core.\"fieldPermission\" WHERE \"workspaceId\" = $1 AND \"roleId\" = $2 \
             AND \"fieldMetadataId\" = $3 AND ((\"rowLevelPermissionPredicateGroupId\" IS NULL AND $4::uuid IS NULL) \
             OR \"rowLevelPermissionPredicateGroupId\" = $4)",
        ))
        .bind(ctx.workspace_id)
        .bind(role_id)
        .bind(field_metadata_id)
        .bind(predicate_group_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        let id = match existing_id {
            Some(existing_id) => {
                sqlx::query(sqlx::AssertSqlSafe(
                    "UPDATE core.\"fieldPermission\" SET \"canReadFieldValue\" = $2, \
                     \"canUpdateFieldValue\" = $3, \"objectMetadataId\" = $4, \"updatedAt\" = now() \
                     WHERE id = $1",
                ))
                .bind(existing_id)
                .bind(can_read)
                .bind(can_update)
                .bind(object_metadata_id)
                .execute(pool)
                .await
                .map_err(|error| GraphQlError::internal(error.to_string()))?;
                existing_id
            }
            None => {
                let new_id = Uuid::new_v4();
                sqlx::query(sqlx::AssertSqlSafe(
                    "INSERT INTO core.\"fieldPermission\" \
                     (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \"roleId\", \
                      \"objectMetadataId\", \"fieldMetadataId\", \"canReadFieldValue\", \
                      \"canUpdateFieldValue\", \"rowLevelPermissionPredicateGroupId\") \
                     VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8, $9)",
                ))
                .bind(new_id)
                .bind(application_id)
                .bind(ctx.workspace_id)
                .bind(role_id)
                .bind(object_metadata_id)
                .bind(field_metadata_id)
                .bind(can_read)
                .bind(can_update)
                .bind(predicate_group_id)
                .execute(pool)
                .await
                .map_err(|error| GraphQlError::internal(error.to_string()))?;
                new_id
            }
        };
        let row = sqlx::query_as::<_, ObjectFieldPermRead>(sqlx::AssertSqlSafe(
            "SELECT id, \"roleId\" AS role_id, \"objectMetadataId\" AS object_metadata_id, \
             \"fieldMetadataId\" AS field_metadata_id, \"canReadFieldValue\" AS can_read, \
             \"canUpdateFieldValue\" AS can_update, \
             \"rowLevelPermissionPredicateGroupId\" AS predicate_group_id \
             FROM core.\"fieldPermission\" WHERE id = $1",
        ))
        .bind(id)
        .fetch_one(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        nodes.push(field_permission_dto_from_read(&row));
    }
    ctx.state
        .permission_cache
        .invalidate_workspace(ctx.workspace_id);
    Ok(Value::Array(nodes))
}

#[derive(Debug, FromRow)]
struct ObjectFieldPermRead {
    id: Uuid,
    role_id: Uuid,
    object_metadata_id: Uuid,
    field_metadata_id: Uuid,
    can_read: Option<bool>,
    can_update: Option<bool>,
    predicate_group_id: Option<Uuid>,
}

fn field_permission_dto_from_read(row: &ObjectFieldPermRead) -> Value {
    json!({
        "__typename": "FieldPermission",
        "id": row.id.to_string(),
        "roleId": row.role_id.to_string(),
        "objectMetadataId": row.object_metadata_id.to_string(),
        "fieldMetadataId": row.field_metadata_id.to_string(),
        "canReadFieldValue": row.can_read,
        "canUpdateFieldValue": row.can_update,
        "rowLevelPermissionPredicateGroupId": row.predicate_group_id.map(|id| id.to_string()),
    })
}

async fn upsert_permission_flags(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let input = arg_object(ctx, &["upsertPermissionFlagsInput", "input"]);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("upsertPermissionFlagsInput must be an object"))?;
    let role_id = require_uuid(input.get("roleId"), "roleId")?;
    let keys = input
        .get("permissionFlagKeys")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let pool = &ctx.state.core_pool;
    load_role(pool, ctx.workspace_id, role_id)
        .await?
        .ok_or_else(role_not_found)?;
    let application_id = workspace_application_id(pool, ctx.workspace_id).await?;
    sqlx::query(sqlx::AssertSqlSafe(
        "DELETE FROM core.\"rolePermissionFlag\" WHERE \"roleId\" = $1 AND \"workspaceId\" = $2",
    ))
    .bind(role_id)
    .bind(ctx.workspace_id)
    .execute(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let mut nodes = Vec::new();
    for key in &keys {
        let Some(key) = key.as_str() else {
            return Err(invalid_input("permissionFlagKeys must be strings"));
        };
        let flag_id: Option<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(
            "SELECT id FROM core.\"permissionFlag\" WHERE \"workspaceId\" = $1 AND key = $2",
        ))
        .bind(ctx.workspace_id)
        .bind(key)
        .fetch_optional(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        let Some(flag_id) = flag_id else {
            return Err(
                GraphQlError::user_input(format!("Unknown permission flag \"{key}\""))
                    .with_extensions(json!({"subCode": "INVALID_SETTING"})),
            );
        };
        let id = Uuid::new_v4();
        sqlx::query(sqlx::AssertSqlSafe(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \"roleId\", \
              \"permissionFlagId\") \
             VALUES ($1, $1, $2, $3, $4, $5) \
             ON CONFLICT (\"permissionFlagId\", \"roleId\") DO NOTHING",
        ))
        .bind(id)
        .bind(application_id)
        .bind(ctx.workspace_id)
        .bind(role_id)
        .bind(flag_id)
        .execute(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        nodes.push(json!({
            "__typename": "RolePermissionFlag",
            "id": id.to_string(),
            "roleId": role_id.to_string(),
            "flag": key,
        }));
    }
    ctx.state
        .permission_cache
        .invalidate_workspace(ctx.workspace_id);
    Ok(Value::Array(nodes))
}

#[derive(Debug, FromRow)]
struct PredicateRead {
    id: Uuid,
    field_metadata_id: Uuid,
    relation_field_metadata_id: Option<Uuid>,
    object_metadata_id: Uuid,
    operand: String,
    sub_field_name: Option<String>,
    workspace_member_field_metadata_id: Option<Uuid>,
    workspace_member_sub_field_name: Option<String>,
    workspace_member_relation_field_metadata_id: Option<Uuid>,
    row_level_permission_predicate_group_id: Option<Uuid>,
    position: Option<f64>,
    role_id: Uuid,
    value: Option<Value>,
    row_level_permission_rule_id: Option<Uuid>,
}

#[derive(Debug, FromRow)]
struct GroupRead {
    id: Uuid,
    parent_group_id: Option<Uuid>,
    logical_operator: String,
    position: Option<f64>,
    can_read: bool,
    can_update: bool,
    can_soft_delete: bool,
    can_destroy: bool,
    role_id: Uuid,
    object_metadata_id: Uuid,
    row_level_permission_rule_id: Option<Uuid>,
}

const PREDICATE_RETURN: &str = "id, \"fieldMetadataId\" AS field_metadata_id, \
    \"relationFieldMetadataId\" AS relation_field_metadata_id, \
    \"objectMetadataId\" AS object_metadata_id, operand::text AS operand, \
    \"subFieldName\" AS sub_field_name, \
    \"workspaceMemberFieldMetadataId\" AS workspace_member_field_metadata_id, \
    \"workspaceMemberSubFieldName\" AS workspace_member_sub_field_name, \
    \"workspaceMemberRelationFieldMetadataId\" AS workspace_member_relation_field_metadata_id, \
    \"rowLevelPermissionPredicateGroupId\" AS row_level_permission_predicate_group_id, \
    \"positionInRowLevelPermissionPredicateGroup\" AS position, \"roleId\" AS role_id, value, \
    \"rowLevelPermissionRuleId\" AS row_level_permission_rule_id";

const GROUP_RETURN: &str = "id, \"parentRowLevelPermissionPredicateGroupId\" AS parent_group_id, \
    \"logicalOperator\"::text AS logical_operator, \
    \"positionInRowLevelPermissionPredicateGroup\" AS position, \"canReadRecords\" AS can_read, \
    \"canUpdateRecords\" AS can_update, \"canSoftDeleteRecords\" AS can_soft_delete, \
    \"canDestroyRecords\" AS can_destroy, \"roleId\" AS role_id, \
    \"objectMetadataId\" AS object_metadata_id, \
    \"rowLevelPermissionRuleId\" AS row_level_permission_rule_id";

const PREDICATE_OPERANDS: &[&str] = &[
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

fn predicate_dto(row: &PredicateRead) -> Value {
    json!({
        "__typename": "RowLevelPermissionPredicate",
        "id": row.id.to_string(),
        "fieldMetadataId": row.field_metadata_id.to_string(),
        "relationFieldMetadataId": row.relation_field_metadata_id.map(|id| id.to_string()),
        "objectMetadataId": row.object_metadata_id.to_string(),
        "operand": row.operand,
        "subFieldName": row.sub_field_name,
        "workspaceMemberFieldMetadataId": row.workspace_member_field_metadata_id.map(|id| id.to_string()),
        "workspaceMemberSubFieldName": row.workspace_member_sub_field_name,
        "workspaceMemberRelationFieldMetadataId": row.workspace_member_relation_field_metadata_id.map(|id| id.to_string()),
        "rowLevelPermissionPredicateGroupId": row.row_level_permission_predicate_group_id.map(|id| id.to_string()),
        "positionInRowLevelPermissionPredicateGroup": row.position,
        "roleId": row.role_id.to_string(),
        "value": row.value,
        "rowLevelPermissionRuleId": row.row_level_permission_rule_id.map(|id| id.to_string()),
    })
}

fn group_dto(row: &GroupRead) -> Value {
    json!({
        "__typename": "RowLevelPermissionPredicateGroup",
        "id": row.id.to_string(),
        "parentRowLevelPermissionPredicateGroupId": row.parent_group_id.map(|id| id.to_string()),
        "logicalOperator": row.logical_operator,
        "positionInRowLevelPermissionPredicateGroup": row.position,
        "canReadRecords": row.can_read,
        "canUpdateRecords": row.can_update,
        "canSoftDeleteRecords": row.can_soft_delete,
        "canDestroyRecords": row.can_destroy,
        "roleId": row.role_id.to_string(),
        "objectMetadataId": row.object_metadata_id.to_string(),
        "rowLevelPermissionRuleId": row.row_level_permission_rule_id.map(|id| id.to_string()),
    })
}

#[allow(clippy::too_many_arguments)]
async fn insert_predicates(
    pool: &PgPool,
    workspace_id: Uuid,
    application_id: Uuid,
    role_id: Uuid,
    object_metadata_id: Uuid,
    rule_id: Uuid,
    group_id: Option<Uuid>,
    predicates: &[Value],
    nodes: &mut Vec<Value>,
) -> Result<(), GraphQlError> {
    for predicate in predicates {
        let Some(object) = predicate.as_object() else {
            return Err(invalid_input("each predicate must be an object"));
        };
        let field_metadata_id = require_uuid(object.get("fieldMetadataId"), "fieldMetadataId")?;
        let operand = object
            .get("operand")
            .and_then(Value::as_str)
            .filter(|value| PREDICATE_OPERANDS.contains(value))
            .ok_or_else(|| invalid_input("operand is invalid"))?;
        let id = Uuid::new_v4();
        let relation_field_metadata_id = match object.get("relationFieldMetadataId") {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_uuid(Some(value), "relationFieldMetadataId")?),
        };
        let workspace_member_field_metadata_id = match object.get("workspaceMemberFieldMetadataId")
        {
            None | Some(Value::Null) => None,
            Some(value) => Some(require_uuid(Some(value), "workspaceMemberFieldMetadataId")?),
        };
        let workspace_member_relation_field_metadata_id =
            match object.get("workspaceMemberRelationFieldMetadataId") {
                None | Some(Value::Null) => None,
                Some(value) => Some(require_uuid(
                    Some(value),
                    "workspaceMemberRelationFieldMetadataId",
                )?),
            };
        let row = sqlx::query_as::<_, PredicateRead>(sqlx::AssertSqlSafe(format!(
            "INSERT INTO core.\"rowLevelPermissionPredicate\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \"roleId\", \
              \"objectMetadataId\", \"fieldMetadataId\", \"relationFieldMetadataId\", operand, value, \
              \"subFieldName\", \"workspaceMemberFieldMetadataId\", \"workspaceMemberSubFieldName\", \
              \"workspaceMemberRelationFieldMetadataId\", \
              \"rowLevelPermissionPredicateGroupId\", \"rowLevelPermissionRuleId\", \
              \"positionInRowLevelPermissionPredicateGroup\") \
             VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8::core.\"rowLevelPermissionPredicate_operand_enum\", \
              $9, $10, $11, $12, $13, $14, $15, $16) RETURNING {PREDICATE_RETURN}"
        )))
        .bind(id)
        .bind(application_id)
        .bind(workspace_id)
        .bind(role_id)
        .bind(object_metadata_id)
        .bind(field_metadata_id)
        .bind(relation_field_metadata_id)
        .bind(operand)
        .bind(object.get("value").cloned())
        .bind(object.get("subFieldName").and_then(Value::as_str))
        .bind(workspace_member_field_metadata_id)
        .bind(object.get("workspaceMemberSubFieldName").and_then(Value::as_str))
        .bind(workspace_member_relation_field_metadata_id)
        .bind(group_id)
        .bind(if group_id.is_some() { None } else { Some(rule_id) })
        .bind(object.get("position").and_then(Value::as_f64))
        .fetch_one(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        nodes.push(predicate_dto(&row));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn insert_group_tree(
    pool: &PgPool,
    workspace_id: Uuid,
    application_id: Uuid,
    role_id: Uuid,
    object_metadata_id: Uuid,
    rule_id: Uuid,
    parent_group_id: Option<Uuid>,
    groups: &[Value],
    predicate_nodes: &mut Vec<Value>,
    group_nodes: &mut Vec<Value>,
) -> Result<(), GraphQlError> {
    let mut stack: Vec<(Option<Uuid>, Vec<Value>)> = vec![(parent_group_id, groups.to_vec())];
    while let Some((parent_group_id, level)) = stack.pop() {
        for group in &level {
            let Some(object) = group.as_object() else {
                return Err(invalid_input("each predicate group must be an object"));
            };
            let logical_operator = object
                .get("logicalOperator")
                .and_then(Value::as_str)
                .filter(|value| *value == "AND" || *value == "OR")
                .ok_or_else(|| invalid_input("logicalOperator must be AND or OR"))?;
            let id = Uuid::new_v4();
            let row = sqlx::query_as::<_, GroupRead>(sqlx::AssertSqlSafe(format!(
                "INSERT INTO core.\"rowLevelPermissionPredicateGroup\" \
                 (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \"roleId\", \
                  \"objectMetadataId\", \"parentRowLevelPermissionPredicateGroupId\", \
                  \"logicalOperator\", \"rowLevelPermissionRuleId\", \"canReadRecords\", \
                  \"canUpdateRecords\", \"canSoftDeleteRecords\", \"canDestroyRecords\", \"canCreateRecords\", \
                  \"positionInRowLevelPermissionPredicateGroup\") \
                 VALUES ($1, $1, $2, $3, $4, $5, $6, $7::core.\"rowLevelPermissionPredicateGroup_logicaloperator_enum\", \
                  $8, $9, $10, $11, $12, false, $13) RETURNING {GROUP_RETURN}"
            )))
            .bind(id)
            .bind(application_id)
            .bind(workspace_id)
            .bind(role_id)
            .bind(object_metadata_id)
            .bind(parent_group_id)
            .bind(logical_operator)
            .bind(if parent_group_id.is_none() {
                Some(rule_id)
            } else {
                None
            })
            .bind(optional_bool(object, "canReadRecords", true))
            .bind(optional_bool(object, "canUpdateRecords", false))
            .bind(optional_bool(object, "canSoftDeleteRecords", false))
            .bind(optional_bool(object, "canDestroyRecords", false))
            .bind(object.get("position").and_then(Value::as_f64))
            .fetch_one(pool)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;
            let group_id = row.id;
            group_nodes.push(group_dto(&row));
            if let Some(predicates) = object.get("predicates").and_then(Value::as_array) {
                insert_predicates(
                    pool,
                    workspace_id,
                    application_id,
                    role_id,
                    object_metadata_id,
                    rule_id,
                    Some(group_id),
                    predicates,
                    predicate_nodes,
                )
                .await?;
            }
            if let Some(children) = object.get("predicateGroups").and_then(Value::as_array) {
                if !children.is_empty() {
                    stack.push((Some(group_id), children.clone()));
                }
            }
        }
    }
    Ok(())
}

async fn upsert_row_level_permission_rules(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    assert_permission_flag(ctx, "ROLES").await?;
    let input = arg_object(ctx, &["input"]);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("input must be an object"))?;
    let role_id = require_uuid(input.get("roleId"), "roleId")?;
    let object_metadata_id = require_uuid(input.get("objectMetadataId"), "objectMetadataId")?;
    let rules = input
        .get("rules")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let pool = &ctx.state.core_pool;
    load_role(pool, ctx.workspace_id, role_id)
        .await?
        .ok_or_else(role_not_found)?;
    let application_id = workspace_application_id(pool, ctx.workspace_id).await?;

    let existing_rule_ids: Vec<Uuid> = sqlx::query_scalar(sqlx::AssertSqlSafe(
        "SELECT id FROM core.\"rowLevelPermissionRule\" WHERE \"workspaceId\" = $1 AND \"roleId\" = $2 \
         AND \"objectMetadataId\" = $3",
    ))
    .bind(ctx.workspace_id)
    .bind(role_id)
    .bind(object_metadata_id)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let requested_ids: Vec<Uuid> = rules
        .iter()
        .filter_map(|rule| {
            rule.get("id")
                .and_then(Value::as_str)
                .and_then(|raw| Uuid::parse_str(raw).ok())
        })
        .collect();
    let stale: Vec<Uuid> = existing_rule_ids
        .iter()
        .filter(|id| !requested_ids.contains(id))
        .copied()
        .collect();
    for stale_id in &stale {
        for statement in [
            "DELETE FROM core.\"rowLevelPermissionPredicate\" WHERE \"rowLevelPermissionRuleId\" = $1",
            "DELETE FROM core.\"rowLevelPermissionPredicateGroup\" WHERE \"rowLevelPermissionRuleId\" = $1",
            "DELETE FROM core.\"fieldPermission\" WHERE \"rowLevelPermissionRuleId\" = $1",
            "DELETE FROM core.\"rowLevelPermissionRule\" WHERE id = $1",
        ] {
            sqlx::query(sqlx::AssertSqlSafe(statement))
                .bind(stale_id)
                .execute(pool)
                .await
                .map_err(|error| GraphQlError::internal(error.to_string()))?;
        }
    }

    let mut rule_nodes = Vec::new();
    let mut predicate_nodes = Vec::new();
    let mut group_nodes = Vec::new();
    for rule in &rules {
        let Some(object) = rule.as_object() else {
            return Err(invalid_input("each rule must be an object"));
        };
        let id = match object.get("id") {
            Some(value) if !value.is_null() => require_uuid(Some(value), "rules[].id")?,
            _ => Uuid::new_v4(),
        };
        let row = sqlx::query_as::<_, RuleRow>(sqlx::AssertSqlSafe(
            "INSERT INTO core.\"rowLevelPermissionRule\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \"roleId\", \
              \"objectMetadataId\", \"canReadRecords\", \"canCreateRecords\", \"canUpdateRecords\", \
              \"canSoftDeleteRecords\", \"canDestroyRecords\") \
             VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
             ON CONFLICT (id) DO UPDATE SET \"canReadRecords\" = $6, \"canCreateRecords\" = $7, \
              \"canUpdateRecords\" = $8, \"canSoftDeleteRecords\" = $9, \"canDestroyRecords\" = $10, \
              \"updatedAt\" = now() \
             RETURNING id, \"roleId\" AS role_id, \"objectMetadataId\" AS object_metadata_id, \
              \"canReadRecords\" AS can_read, \"canCreateRecords\" AS can_create, \
              \"canUpdateRecords\" AS can_update, \"canSoftDeleteRecords\" AS can_soft_delete, \
              \"canDestroyRecords\" AS can_destroy",
        ))
        .bind(id)
        .bind(application_id)
        .bind(ctx.workspace_id)
        .bind(role_id)
        .bind(object_metadata_id)
        .bind(optional_bool(object, "canReadRecords", false))
        .bind(optional_bool(object, "canCreateRecords", false))
        .bind(optional_bool(object, "canUpdateRecords", false))
        .bind(optional_bool(object, "canSoftDeleteRecords", false))
        .bind(optional_bool(object, "canDestroyRecords", false))
        .fetch_one(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;

        for statement in [
            "DELETE FROM core.\"rowLevelPermissionPredicate\" WHERE \"rowLevelPermissionRuleId\" = $1",
            "DELETE FROM core.\"rowLevelPermissionPredicateGroup\" WHERE \"rowLevelPermissionRuleId\" = $1",
        ] {
            sqlx::query(sqlx::AssertSqlSafe(statement))
                .bind(id)
                .execute(pool)
                .await
                .map_err(|error| GraphQlError::internal(error.to_string()))?;
        }
        if let Some(predicates) = object.get("predicates").and_then(Value::as_array) {
            insert_predicates(
                pool,
                ctx.workspace_id,
                application_id,
                role_id,
                object_metadata_id,
                id,
                None,
                predicates,
                &mut predicate_nodes,
            )
            .await?;
        }
        if let Some(groups) = object.get("predicateGroups").and_then(Value::as_array) {
            insert_group_tree(
                pool,
                ctx.workspace_id,
                application_id,
                role_id,
                object_metadata_id,
                id,
                None,
                groups,
                &mut predicate_nodes,
                &mut group_nodes,
            )
            .await?;
        }
        rule_nodes.push(rule_dto(&row));
    }
    ctx.state
        .permission_cache
        .invalidate_workspace(ctx.workspace_id);
    Ok(json!({
        "rules": rule_nodes,
        "predicates": predicate_nodes,
        "predicateGroups": group_nodes,
    }))
}

async fn update_workspace_member_settings(
    ctx: &OperationContext<'_>,
) -> Result<Value, GraphQlError> {
    let input = arg_object(ctx, &["input"]);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("input must be an object"))?;
    let workspace_member_id = require_uuid(input.get("workspaceMemberId"), "workspaceMemberId")?;
    let update = input
        .get("update")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let pool = &ctx.state.core_pool;
    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"userWorkspace\" WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(workspace_member_id)
    .bind(ctx.workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let existing = existing.ok_or_else(|| GraphQlError::not_found("Workspace member not found"))?;
    let is_self = ctx.auth.and_then(|auth| auth.user_workspace_id) == Some(workspace_member_id);
    if !is_self {
        let permissions = current_user_workspace_permissions_for_auth(
            ctx.state,
            ctx.auth
                .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?,
        )
        .await
        .map_err(GraphQlError::from)?;
        let allowed = permissions
            .as_ref()
            .and_then(|permissions| permissions.get("permissionFlags"))
            .and_then(Value::as_array)
            .is_some_and(|flags| {
                flags
                    .iter()
                    .any(|flag| flag.as_str() == Some("WORKSPACE_MEMBERS"))
            });
        if !allowed {
            return Err(GraphQlError::forbidden("User does not have permission.").with_extensions(
                json!({"subCode": "PERMISSION_DENIED", "userFriendlyMessage": "User does not have permission."}),
            ));
        }
    }
    let mut sets = Vec::new();
    let mut params: Vec<(String, Value)> = Vec::new();
    for column in ["locale", "defaultAvatarUrl", "inboxNotificationLevel"] {
        if let Some(Some(value)) = optional_string_field(&update, column) {
            sets.push(format!("\"{column}\" = ${}", sets.len() + 2));
            params.push((column.to_string(), Value::String(value)));
        }
    }
    if let Some(value) = update
        .get("isInboxNotificationPreviewEnabled")
        .and_then(Value::as_bool)
    {
        sets.push(format!(
            "\"isInboxNotificationPreviewEnabled\" = ${}",
            sets.len() + 2
        ));
        params.push((
            "isInboxNotificationPreviewEnabled".to_string(),
            Value::Bool(value),
        ));
    }
    if !sets.is_empty() {
        let sql = format!(
            "UPDATE core.\"userWorkspace\" SET {} , \"updatedAt\" = now() WHERE id = $1",
            sets.join(", ")
        );
        let mut query = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(existing.0);
        for (_, value) in &params {
            query = match value {
                Value::String(raw) => query.bind(raw.clone()),
                Value::Bool(flag) => query.bind(*flag),
                _ => query,
            };
        }
        query
            .execute(pool)
            .await
            .map_err(|error| GraphQlError::internal(error.to_string()))?;
    }
    Ok(Value::Bool(true))
}

#[cfg(test)]
mod surface_tests {
    use super::*;
    use crate::metadata::api::test_support::fixture;
    use crate::metadata::api::test_support::run;
    use crate::metadata::api::test_support::Fixture;

    async fn insert_page_layout(fx: &Fixture) -> (Uuid, Uuid, Uuid) {
        let layout_id = Uuid::new_v4();
        let tab_id = Uuid::new_v4();
        let widget_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"pageLayout\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", name, type, \"objectMetadataId\") \
             VALUES ($1, $1, $2, $3, 'Record page', 'RECORD_PAGE', $4)",
        )
        .bind(layout_id)
        .bind(fx.application_id)
        .bind(fx.workspace_id)
        .bind(fx.object_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert layout");
        sqlx::query(
            "INSERT INTO core.\"pageLayoutTab\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", title, \"pageLayoutId\", position, \"layoutMode\") \
             VALUES ($1, $1, $2, $3, 'Overview', $4, 0, 'GRID')",
        )
        .bind(tab_id)
        .bind(fx.application_id)
        .bind(fx.workspace_id)
        .bind(layout_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert tab");
        sqlx::query(
            "INSERT INTO core.\"pageLayoutWidget\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", title, type, \"pageLayoutTabId\", \"gridPosition\", configuration) \
             VALUES ($1, $1, $2, $3, 'Files', 'FIELDS', $4, '{}'::jsonb, '{\"fieldNames\":[]}'::jsonb)",
        )
        .bind(widget_id)
        .bind(fx.application_id)
        .bind(fx.workspace_id)
        .bind(tab_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert widget");
        (layout_id, tab_id, widget_id)
    }

    #[tokio::test]
    async fn page_layout_reads_and_updates_round_trip() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (layout_id, tab_id, widget_id) = insert_page_layout(&fx).await;

        let (data, codes) = run(
            &fx,
            "query { getPageLayout(id: $id) { id name type objectMetadataId tabs { id title widgets { id type } } } }",
            json!({ "id": layout_id.to_string() }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let layout = &data["getPageLayout"];
        assert_eq!(layout["name"], "Record page");
        assert_eq!(layout["type"], "RECORD_PAGE");
        assert_eq!(layout["tabs"][0]["widgets"][0]["type"], "FIELDS");

        let (data, codes) = run(
            &fx,
            "query($id: UUID!) { getPageLayoutTab(id: $id) { id title layoutMode } }",
            json!({ "id": tab_id.to_string() }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["getPageLayoutTab"]["title"], "Overview");

        let (data, codes) = run(
            &fx,
            "query($id: UUID!) { getPageLayoutWidget(id: $id) { id title type } }",
            json!({ "id": widget_id.to_string() }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["getPageLayoutWidget"]["type"], "FIELDS");

        let (data, codes) = run(
            &fx,
            "mutation($id: UUID!, $input: JSON!) { updatePageLayout(id: $id, input: $input) { id name type } }",
            json!({ "id": layout_id.to_string(), "input": { "name": "Renamed" } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["updatePageLayout"]["name"], "Renamed");

        let (data, codes) = run(
            &fx,
            "mutation($id: UUID!, $input: JSON!) { updatePageLayoutTab(id: $id, input: $input) { id title } }",
            json!({ "id": tab_id.to_string(), "input": { "title": "Details" } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["updatePageLayoutTab"]["title"], "Details");

        let (data, codes) = run(
            &fx,
            "mutation($id: UUID!, $input: JSON!) { updatePageLayoutWidget(id: $id, input: $input) { id isActive } }",
            json!({ "id": widget_id.to_string(), "input": { "isActive": false } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["updatePageLayoutWidget"]["isActive"], false);

        let (data, codes) = run(
            &fx,
            "mutation($id: UUID!, $input: JSON!) { updatePageLayoutWithTabsAndWidgets(id: $id, input: $input) { id name tabs { id title } } }",
            json!({ "id": layout_id.to_string(), "input": { "name": "Bulk", "type": "RECORD_PAGE", "isFirstTabPinned": true, "tabs": [{ "id": tab_id.to_string(), "title": "Pinned", "position": 0, "widgets": [] }] } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["updatePageLayoutWithTabsAndWidgets"]["name"], "Bulk");
        assert_eq!(
            data["updatePageLayoutWithTabsAndWidgets"]["tabs"][0]["title"],
            "Pinned"
        );

        let (data, codes) = run(
            &fx,
            "query($id: String!) { getPageLayout(id: $id) { id } }",
            json!({ "id": Uuid::new_v4().to_string() }),
        )
        .await;
        assert_eq!(codes, vec!["NOT_FOUND".to_string()]);
        assert_eq!(data, json!({ "getPageLayout": Value::Null }));
    }

    #[tokio::test]
    async fn bulk_page_layout_save_reconciles_draft_rows_and_orders_by_position() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (layout_id, tab_id, widget_id) = insert_page_layout(&fx).await;
        let draft_tab_id = Uuid::new_v4();
        let draft_widget_id = Uuid::new_v4();
        let selection = "id name tabs { id title position widgets { id gridPosition { row column rowSpan \
                         columnSpan } position { __typename layoutMode row column index rowSpan columnSpan } } }";

        let (data, codes) = run(
            &fx,
            &format!(
                "mutation($id: UUID!, $input: JSON!) {{ updatePageLayoutWithTabsAndWidgets(id: $id, \
                 input: $input) {{ {selection} }} }}"
            ),
            json!({
                "id": layout_id.to_string(),
                "input": {
                    "name": "Draft board",
                    "type": "RECORD_PAGE",
                    "tabs": [
                        {
                            "id": tab_id.to_string(),
                            "title": "Overview",
                            "position": 0,
                            "layoutMode": "GRID",
                            "widgets": [
                                {
                                    "id": widget_id.to_string(),
                                    "pageLayoutTabId": tab_id.to_string(),
                                    "title": "Files",
                                    "type": "FILES",
                                    "configuration": { "fieldNames": [] },
                                    "position": { "layoutMode": "GRID", "row": 3, "column": 2,
                                                  "rowSpan": 4, "columnSpan": 4 }
                                },
                                {
                                    "id": draft_widget_id.to_string(),
                                    "pageLayoutTabId": tab_id.to_string(),
                                    "title": "Draft iframe",
                                    "type": "IFRAME",
                                    "configuration": { "configurationType": "IFRAME",
                                                       "url": "https://example.test" },
                                    "position": { "layoutMode": "GRID", "row": 0, "column": 6,
                                                  "rowSpan": 2, "columnSpan": 6 }
                                }
                            ]
                        },
                        {
                            "id": draft_tab_id.to_string(),
                            "title": "Draft tab",
                            "position": 1,
                            "layoutMode": "VERTICAL_LIST",
                            "widgets": []
                        }
                    ]
                }
            }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let layout = &data["updatePageLayoutWithTabsAndWidgets"];
        assert_eq!(layout["name"], "Draft board");
        assert_eq!(layout["tabs"].as_array().map(Vec::len), Some(2));
        let widgets = layout["tabs"][0]["widgets"].as_array().expect("widgets");
        assert_eq!(widgets.len(), 2);
        assert_eq!(
            widgets[0]["id"],
            json!(draft_widget_id.to_string()),
            "the grid rows sort on position, which the stale gridPosition column no longer carries"
        );
        assert_eq!(
            widgets[0]["position"]["__typename"],
            "PageLayoutWidgetGridPosition"
        );
        assert_eq!(widgets[0]["position"]["column"], 6);
        assert_eq!(widgets[0]["gridPosition"]["rowSpan"], 2);
        assert_eq!(widgets[0]["gridPosition"]["columnSpan"], 6);
        assert_eq!(widgets[1]["position"]["row"], 3);
        assert_eq!(widgets[1]["position"]["column"], 2);
        assert_eq!(
            widgets[1]["gridPosition"],
            json!({ "row": Value::Null, "column": Value::Null, "rowSpan": Value::Null, "columnSpan": Value::Null }),
            "the update path leaves the deprecated column alone, as the reference does"
        );
        assert_eq!(layout["tabs"][1]["id"], json!(draft_tab_id.to_string()));
        assert_eq!(layout["tabs"][1]["position"], 1);

        let (data, codes) = run(
            &fx,
            "query($id: UUID!) { getPageLayoutTab(id: $id) { id title layoutMode isActive \
             applicationId isSystemSideEffect } }",
            json!({ "id": draft_tab_id.to_string() }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["getPageLayoutTab"]["layoutMode"], "VERTICAL_LIST");
        assert_eq!(data["getPageLayoutTab"]["isActive"], true);
        assert_eq!(
            data["getPageLayoutTab"]["applicationId"],
            json!(fx.application_id.to_string())
        );

        let (data, codes) = run(
            &fx,
            &format!(
                "mutation($id: UUID!, $input: JSON!) {{ updatePageLayoutWithTabsAndWidgets(id: $id, \
                 input: $input) {{ {selection} }} }}"
            ),
            json!({
                "id": layout_id.to_string(),
                "input": {
                    "name": "Draft board",
                    "type": "RECORD_PAGE",
                    "tabs": [
                        {
                            "id": tab_id.to_string(),
                            "title": "Overview",
                            "position": 0,
                            "layoutMode": "GRID",
                            "widgets": [
                                {
                                    "id": widget_id.to_string(),
                                    "pageLayoutTabId": tab_id.to_string(),
                                    "title": "Files",
                                    "type": "FILES",
                                    "configuration": { "configurationType": "FILES" },
                                    "position": { "layoutMode": "GRID", "row": 3, "column": 2,
                                                  "rowSpan": 4, "columnSpan": 4 }
                                }
                            ]
                        }
                    ]
                }
            }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let layout = &data["updatePageLayoutWithTabsAndWidgets"];
        assert_eq!(layout["tabs"].as_array().map(Vec::len), Some(1));
        assert_eq!(
            layout["tabs"][0]["widgets"].as_array().map(Vec::len),
            Some(1)
        );

        let (data, codes) = run(
            &fx,
            "query($id: UUID!) { getPageLayoutWidget(id: $id) { id } }",
            json!({ "id": draft_widget_id.to_string() }),
        )
        .await;
        assert_eq!(codes, vec!["NOT_FOUND".to_string()]);
        assert_eq!(data, Value::Null);
    }

    #[tokio::test]
    async fn command_menu_item_crud_round_trip() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (data, codes) = run(
            &fx,
            "mutation($input: JSON!) { createCommandMenuItem(input: $input) { id label engineComponentKey isPinned } }",
            json!({ "input": { "label": "Run flow", "engineComponentKey": "TRIGGER_WORKFLOW_VERSION", "workflowVersionId": Uuid::new_v4().to_string(), "isPinned": true } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let id = data["createCommandMenuItem"]["id"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(data["createCommandMenuItem"]["label"], "Run flow");
        assert_eq!(data["createCommandMenuItem"]["isPinned"], true);

        let (data, codes) = run(
            &fx,
            "query($id: UUID!) { commandMenuItem(id: $id) { id label } }",
            json!({ "id": id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["commandMenuItem"]["label"], "Run flow");

        let (data, codes) = run(
            &fx,
            "mutation($input: JSON!) { updateCommandMenuItem(input: $input) { id label } }",
            json!({ "input": { "id": id, "label": "Renamed flow" } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["updateCommandMenuItem"]["label"], "Renamed flow");

        let (_data, codes) = run(
            &fx,
            "mutation($id: UUID!) { deleteCommandMenuItem(id: $id) { id } }",
            json!({ "id": id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let (_, codes) = run(
            &fx,
            "query($id: UUID!) { commandMenuItem(id: $id) { id } }",
            json!({ "id": id }),
        )
        .await;
        assert_eq!(codes, vec!["NOT_FOUND".to_string()]);

        let (_, codes) = run(
            &fx,
            "mutation($input: JSON!) { createCommandMenuItem(input: $input) { id } }",
            json!({ "input": { "label": "No target", "engineComponentKey": "TRIGGER_WORKFLOW_VERSION" } }),
        )
        .await;
        assert_eq!(codes, vec!["BAD_USER_INPUT".to_string()]);
    }

    #[tokio::test]
    async fn navigation_menu_item_crud_round_trip() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (data, codes) = run(
            &fx,
            "mutation($input: JSON!) { createNavigationMenuItem(input: $input) { id name type link position } }",
            json!({ "input": { "type": "LINK", "name": "Docs", "link": "https://example.test", "position": 1.0 } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let id = data["createNavigationMenuItem"]["id"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(data["createNavigationMenuItem"]["type"], "LINK");

        let (data, codes) = run(
            &fx,
            "query($id: UUID!) { navigationMenuItem(id: $id) { id name } }",
            json!({ "id": id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["navigationMenuItem"]["name"], "Docs");

        let (data, codes) = run(
            &fx,
            "query { navigationMenuItems { id type name } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert!(data["navigationMenuItems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == id.as_str()));

        let (data, codes) = run(
            &fx,
            "mutation($input: JSON!) { updateNavigationMenuItem(input: $input) { id name } }",
            json!({ "input": { "id": id, "update": { "name": "Wiki" } } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["updateNavigationMenuItem"]["name"], "Wiki");

        let (data, codes) = run(
            &fx,
            "mutation($inputs: JSON!) { createManyNavigationMenuItems(inputs: $inputs) { id type } }",
            json!({ "inputs": [{ "type": "LINK", "link": "https://a.test" }, { "type": "FOLDER", "name": "F" }] }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(
            data["createManyNavigationMenuItems"]
                .as_array()
                .unwrap()
                .len(),
            2
        );

        let (_, codes) = run(
            &fx,
            "mutation($input: JSON!) { createNavigationMenuItem(input: $input) { id } }",
            json!({ "input": { "name": "No type" } }),
        )
        .await;
        assert_eq!(codes, vec!["BAD_USER_INPUT".to_string()]);

        let (data, codes) = run(
            &fx,
            "mutation($ids: JSON!) { deleteManyNavigationMenuItems(ids: $ids) { id } }",
            json!({ "ids": [id] }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(
            data["deleteManyNavigationMenuItems"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn role_reads_and_writes_round_trip() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (data, codes) = run(&fx, "query { getRoles { id label isEditable } }", json!({})).await;
        assert!(codes.is_empty(), "{codes:?}");
        assert!(!data["getRoles"].as_array().unwrap().is_empty());

        let (data, codes) = run(&fx, "query { getPermissionFlags { id key } }", json!({})).await;
        assert!(codes.is_empty(), "{codes:?}");
        assert!(data["getPermissionFlags"]
            .as_array()
            .unwrap()
            .iter()
            .any(|flag| flag["key"] == "LAYOUTS"));

        let (data, codes) = run(
            &fx,
            "mutation($createRoleInput: JSON!) { createOneRole(createRoleInput: $createRoleInput) { id label isEditable canUpdateAllSettings } }",
            json!({ "createRoleInput": { "label": "Editor", "canUpdateAllSettings": false } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let role_id = data["createOneRole"]["id"].as_str().unwrap().to_string();
        assert_eq!(data["createOneRole"]["label"], "Editor");

        let (data, codes) = run(
            &fx,
            "query($id: UUID!) { getRole(id: $id) { id label } }",
            json!({ "id": role_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["getRole"]["label"], "Editor");

        let (data, codes) = run(
            &fx,
            "mutation($updateRoleInput: JSON!) { updateOneRole(updateRoleInput: $updateRoleInput) { id label } }",
            json!({ "updateRoleInput": { "id": role_id, "update": { "label": "Editor v2" } } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["updateOneRole"]["label"], "Editor v2");

        let (data, codes) = run(
            &fx,
            "mutation($roleId: UUID!) { deleteOneRole(roleId: $roleId) }",
            json!({ "roleId": role_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["deleteOneRole"], json!(role_id.clone()));

        let (_, codes) = run(
            &fx,
            "query($id: UUID!) { getRole(id: $id) { id } }",
            json!({ "id": role_id }),
        )
        .await;
        assert_eq!(codes, vec!["NOT_FOUND".to_string()]);
    }

    #[tokio::test]
    async fn permission_upserts_write_engine_visible_rows() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (data, codes) = run(
            &fx,
            "mutation($createRoleInput: JSON!) { createOneRole(createRoleInput: $createRoleInput) { id } }",
            json!({ "createRoleInput": { "label": "Scoped" } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let role_id = data["createOneRole"]["id"].as_str().unwrap().to_string();

        let (data, codes) = run(
            &fx,
            "mutation($input: JSON!) { upsertObjectPermissions(upsertObjectPermissionsInput: $input) { id roleId objectMetadataId canReadObjectRecords } }",
            json!({ "input": { "roleId": role_id, "objectPermissions": [{ "objectMetadataId": fx.object_id.to_string(), "canReadObjectRecords": true, "canUpdateObjectRecords": false }] } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(
            data["upsertObjectPermissions"][0]["canReadObjectRecords"],
            true
        );

        let (data, codes) = run(
            &fx,
            "mutation($input: JSON!) { upsertFieldPermissions(upsertFieldPermissionsInput: $input) { id fieldMetadataId canUpdateFieldValue } }",
            json!({ "input": { "roleId": role_id, "fieldPermissions": [{ "objectMetadataId": fx.object_id.to_string(), "fieldMetadataId": fx.field_id.to_string(), "canUpdateFieldValue": false }] } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(
            data["upsertFieldPermissions"][0]["canUpdateFieldValue"],
            false
        );

        let (_data, codes) = run(
            &fx,
            "mutation($input: JSON!) { upsertPermissionFlags(upsertPermissionFlagsInput: $input) { id roleId flag } }",
            json!({ "input": { "roleId": role_id, "permissionFlagKeys": ["SECURITY"] } }),
        )
        .await;
        assert_eq!(codes, vec!["BAD_USER_INPUT".to_string()]);

        let (data, codes) = run(
            &fx,
            "mutation($input: JSON!) { upsertPermissionFlags(upsertPermissionFlagsInput: $input) { id roleId flag } }",
            json!({ "input": { "roleId": role_id, "permissionFlagKeys": ["LAYOUTS"] } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["upsertPermissionFlags"][0]["flag"], "LAYOUTS");

        let (data, codes) = run(
            &fx,
            "mutation($input: JSON!) { upsertRowLevelPermissionRules(input: $input) { rules { id canReadRecords } predicates { id operand } } }",
            json!({ "input": { "roleId": role_id, "objectMetadataId": fx.object_id.to_string(), "rules": [{ "canReadRecords": true, "predicates": [{ "fieldMetadataId": fx.field_id.to_string(), "operand": "IS_NOT_NULL" }] }] } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(
            data["upsertRowLevelPermissionRules"]["rules"][0]["canReadRecords"],
            true
        );
        assert_eq!(
            data["upsertRowLevelPermissionRules"]["predicates"][0]["operand"],
            "IS_NOT_NULL"
        );

        let (data, codes) = run(
            &fx,
            "query($id: UUID!) { getRole(id: $id) { id objectPermissions { objectMetadataId canReadObjectRecords } fieldPermissions { fieldMetadataId } permissionFlags { flag } rowLevelPermissionRules { id } } }",
            json!({ "id": role_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let role = &data["getRole"];
        assert_eq!(role["objectPermissions"][0]["canReadObjectRecords"], true);
        assert_eq!(role["fieldPermissions"].as_array().unwrap().len(), 1);
        assert_eq!(role["permissionFlags"][0]["flag"], "LAYOUTS");
        assert_eq!(role["rowLevelPermissionRules"].as_array().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn member_role_assignment_and_settings_round_trip() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (data, codes) = run(
            &fx,
            "mutation($createRoleInput: JSON!) { createOneRole(createRoleInput: $createRoleInput) { id } }",
            json!({ "createRoleInput": { "label": "Assignable" } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let role_id = data["createOneRole"]["id"].as_str().unwrap().to_string();

        let (data, codes) = run(
            &fx,
            "mutation($workspaceMemberId: UUID!, $roleId: UUID!) { updateWorkspaceMemberRole(workspaceMemberId: $workspaceMemberId, roleId: $roleId) { id } }",
            json!({ "workspaceMemberId": fx.auth.user_workspace_id.unwrap().to_string(), "roleId": role_id }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(
            data["updateWorkspaceMemberRole"]["id"],
            json!(fx.auth.user_workspace_id.unwrap().to_string())
        );

        let (data, codes) = run(
            &fx,
            "mutation($input: JSON!) { updateWorkspaceMemberSettings(input: $input) }",
            json!({ "input": { "workspaceMemberId": fx.auth.user_workspace_id.unwrap().to_string(), "update": { "locale": "fr_FR" } } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        assert_eq!(data["updateWorkspaceMemberSettings"], true);
        let locale: String =
            sqlx::query_scalar("SELECT locale FROM core.\"userWorkspace\" WHERE id = $1")
                .bind(fx.auth.user_workspace_id.unwrap())
                .fetch_one(&fx.state.core_pool)
                .await
                .expect("read locale");
        assert_eq!(locale, "fr_FR");
    }

    #[tokio::test]
    async fn role_workspace_members_match_the_reference_verified_rows() {
        let Some(fx) = fixture().await else {
            return;
        };
        let (data, codes) = run(
            &fx,
            "mutation($createRoleInput: JSON!) { createOneRole(createRoleInput: $createRoleInput) { id } }",
            json!({ "createRoleInput": { "label": "Visible" } }),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let role_id: Uuid = data["createOneRole"]["id"]
            .as_str()
            .unwrap()
            .parse()
            .expect("created role id");

        let user_id = Uuid::new_v4();
        let email = format!("role-member-{user_id}@example.test");
        sqlx::query(
            "INSERT INTO core.\"user\" (id, email, \"passwordHash\", \"isEmailVerified\") \
             VALUES ($1, $2, 'hash', true)",
        )
        .bind(user_id)
        .bind(&email)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert user");

        let user_workspace_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"userWorkspace\" (id, \"userId\", \"workspaceId\", locale) \
             VALUES ($1, $2, $3, 'en')",
        )
        .bind(user_workspace_id)
        .bind(user_id)
        .bind(fx.workspace_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert user workspace");

        let workspace_member_id = Uuid::new_v4();
        let workspace_schema = nudge_core::ids::workspace_schema_name(&fx.workspace_id);
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO \"{workspace_schema}\".\"workspaceMember\" \
             (id, \"userId\", \"userEmail\", \"nameFirstName\", \"nameLastName\", \"avatarUrl\") \
             VALUES ($1, $2, $3, 'Parity', 'Probe', 'https://files.example/avatar.png')"
        )))
        .bind(workspace_member_id)
        .bind(user_id)
        .bind(&email)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert workspace member");

        let null_user_id = Uuid::new_v4();
        let null_email = format!("role-member-null-{null_user_id}@example.test");
        sqlx::query(
            "INSERT INTO core.\"user\" (id, email, \"passwordHash\", \"isEmailVerified\") \
             VALUES ($1, $2, 'hash', true)",
        )
        .bind(null_user_id)
        .bind(&null_email)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert null-avatar user");
        let null_user_workspace_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"userWorkspace\" (id, \"userId\", \"workspaceId\", locale) \
             VALUES ($1, $2, $3, 'en')",
        )
        .bind(null_user_workspace_id)
        .bind(null_user_id)
        .bind(fx.workspace_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert null-avatar user workspace");
        let null_member_id = Uuid::new_v4();
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO \"{workspace_schema}\".\"workspaceMember\" \
             (id, \"userId\", \"userEmail\", \"nameFirstName\", \"nameLastName\") \
             VALUES ($1, $2, $3, NULL, NULL)"
        )))
        .bind(null_member_id)
        .bind(null_user_id)
        .bind(&null_email)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert null-avatar workspace member");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (id, \"universalIdentifier\", \"workspaceId\", \"roleId\", \"userWorkspaceId\", \
              \"applicationId\") \
             VALUES ($1, $1, $2, $3, $4, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(fx.workspace_id)
        .bind(role_id)
        .bind(null_user_workspace_id)
        .bind(fx.application_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert null-avatar role target");

        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (id, \"universalIdentifier\", \"workspaceId\", \"roleId\", \"userWorkspaceId\", \
              \"applicationId\") \
             VALUES ($1, $1, $2, $3, $4, $5)",
        )
        .bind(Uuid::new_v4())
        .bind(fx.workspace_id)
        .bind(role_id)
        .bind(user_workspace_id)
        .bind(fx.application_id)
        .execute(&fx.state.core_pool)
        .await
        .expect("insert role target");

        let (data, codes) = run(
            &fx,
            "query { getRoles { id label workspaceMembers { id userId userEmail name { firstName lastName } avatarUrl } } }",
            json!({}),
        )
        .await;
        assert!(codes.is_empty(), "{codes:?}");
        let role = data["getRoles"]
            .as_array()
            .expect("roles array")
            .iter()
            .find(|role| role["id"] == json!(role_id.to_string()))
            .expect("created role");
        let members = role["workspaceMembers"]
            .as_array()
            .expect("workspace members array");
        let member = members
            .iter()
            .find(|m| m["id"] == json!(workspace_member_id.to_string()))
            .expect("fixture member row");
        assert_eq!(
            member,
            &json!({
                "id": workspace_member_id.to_string(),
                "userId": user_id.to_string(),
                "userEmail": email,
                "name": { "firstName": "Parity", "lastName": "Probe" },
                "avatarUrl": "https://files.example/avatar.png",
            })
        );
        let null_member = members
            .iter()
            .find(|m| m["id"] == json!(null_member_id.to_string()))
            .expect("null-avatar member row");
        assert_eq!(
            null_member,
            &json!({
                "id": null_member_id.to_string(),
                "userId": null_user_id.to_string(),
                "userEmail": null_email,
                "name": { "firstName": "", "lastName": "" },
                "avatarUrl": "",
            })
        );
    }
}
