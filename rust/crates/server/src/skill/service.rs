use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sqlx::PgPool;
use std::cmp::Ordering;
use uuid::Uuid;

use crate::events::gate::MetadataEventType;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::events::publish_metadata_event;
use crate::metadata::api::service::input_argument;
use crate::metadata::api::service::resolve_applications;
use crate::metadata::api::service::OperationContext;
use crate::metadata::builders::FlatEntityValidationError;

use super::access;
use super::entity::SkillRow;
use super::errors;
use super::inputs;
use super::overrides;
use super::validators;

const SELECT_PREFIX: &str = concat!(
    "SELECT s.id, s.\"universalIdentifier\", s.\"applicationId\", s.\"workspaceId\", s.name, ",
    "s.label, s.icon, s.description, s.content, s.\"isActive\", s.\"isSystem\", ",
    "s.overrides, s.\"createdAt\", s.\"updatedAt\", ",
    "a.\"universalIdentifier\" AS \"applicationUniversalIdentifier\" ",
    "FROM core.skill s LEFT JOIN core.application a ON a.id = s.\"applicationId\" WHERE "
);

fn row_error(error: sqlx::Error) -> GraphQlError {
    GraphQlError::internal(error.to_string())
}

fn input_object(ctx: &OperationContext<'_>) -> Map<String, Value> {
    input_argument(ctx.selection, ctx.variables)
        .as_object()
        .cloned()
        .unwrap_or_default()
}

fn root_argument(ctx: &OperationContext<'_>, name: &str) -> Option<Value> {
    ctx.selection
        .argument(name)
        .cloned()
        .or_else(|| ctx.variables.get(name).cloned())
}

fn root_uuid(ctx: &OperationContext<'_>) -> Result<Uuid, GraphQlError> {
    let Some(value) = root_argument(ctx, "id").filter(|value| !value.is_null()) else {
        return Err(GraphQlError::missing_argument("id", "UUID"));
    };

    match &value {
        Value::String(text) => Uuid::parse_str(text).map_err(|_| errors::invalid_uuid(&value)),
        _ => Err(errors::uuid_must_be_a_string()),
    }
}

pub fn locale_compare(left: &str, right: &str) -> Ordering {
    let left = left.to_lowercase();
    let right = right.to_lowercase();

    left.cmp(&right).then_with(|| left.len().cmp(&right.len()))
}

pub async fn list_rows(pool: &PgPool, workspace_id: Uuid) -> Result<Vec<SkillRow>, GraphQlError> {
    sqlx::query_as::<_, SkillRow>(sqlx::AssertSqlSafe(format!(
        "{SELECT_PREFIX}s.\"workspaceId\" = $1"
    )))
    .bind(workspace_id)
    .fetch_all(pool)
    .await
    .map_err(row_error)
}

pub async fn row_by_id(
    pool: &PgPool,
    workspace_id: Uuid,
    id: Uuid,
) -> Result<Option<SkillRow>, GraphQlError> {
    sqlx::query_as::<_, SkillRow>(sqlx::AssertSqlSafe(format!(
        "{SELECT_PREFIX}s.\"workspaceId\" = $1 AND s.id = $2"
    )))
    .bind(workspace_id)
    .bind(id)
    .fetch_optional(pool)
    .await
    .map_err(row_error)
}

pub async fn taken_names(
    pool: &PgPool,
    workspace_id: Uuid,
    exclude_universal_identifier: Option<Uuid>,
) -> Result<Vec<String>, GraphQlError> {
    let rows = sqlx::query_as::<_, (Uuid, Uuid, String)>(sqlx::AssertSqlSafe(
        "SELECT id, \"universalIdentifier\", name FROM core.skill WHERE \"workspaceId\" = $1",
    ))
    .bind(workspace_id)
    .fetch_all(pool)
    .await
    .map_err(row_error)?;

    Ok(rows
        .into_iter()
        .filter(|(_, universal_identifier, _)| {
            exclude_universal_identifier != Some(*universal_identifier)
        })
        .map(|(_, _, name)| name)
        .collect())
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_row(
    pool: &PgPool,
    workspace_id: Uuid,
    application_id: Uuid,
    id: Uuid,
    universal_identifier: Uuid,
    input: &inputs::CreateSkillInput,
) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(
        "INSERT INTO core.skill (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \
         name, label, icon, description, content, \"isActive\", \"isSystem\", overrides, \
         \"createdAt\", \"updatedAt\") \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, true, false, NULL, now(), now())",
    ))
    .bind(id)
    .bind(universal_identifier)
    .bind(application_id)
    .bind(workspace_id)
    .bind(&input.name)
    .bind(&input.label)
    .bind(&input.icon)
    .bind(&input.description)
    .bind(&input.content)
    .execute(pool)
    .await
    .map_err(row_error)?;

    Ok(())
}

fn text_column(
    columns: &Map<String, Value>,
    property: &str,
    current: Option<&str>,
) -> Option<String> {
    match columns.get(property) {
        None => current.map(str::to_string),
        Some(Value::String(value)) => Some(value.clone()),
        Some(_) => None,
    }
}

fn bool_column(columns: &Map<String, Value>, property: &str, current: bool) -> bool {
    columns
        .get(property)
        .and_then(Value::as_bool)
        .unwrap_or(current)
}

pub async fn apply_update(
    pool: &PgPool,
    workspace_id: Uuid,
    existing: &SkillRow,
    columns: &Map<String, Value>,
    next_overrides: Option<&Value>,
) -> Result<SkillRow, GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(
        "UPDATE core.skill SET name = $3, label = $4, icon = $5, description = $6, content = $7, \
         \"isActive\" = $8, overrides = $9, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2",
    ))
    .bind(existing.id)
    .bind(workspace_id)
    .bind(text_column(columns, "name", Some(&existing.name)))
    .bind(text_column(columns, "label", Some(&existing.label)))
    .bind(text_column(columns, "icon", existing.icon.as_deref()))
    .bind(text_column(
        columns,
        "description",
        existing.description.as_deref(),
    ))
    .bind(text_column(columns, "content", Some(&existing.content)))
    .bind(bool_column(columns, "isActive", existing.is_active))
    .bind(next_overrides.cloned())
    .execute(pool)
    .await
    .map_err(row_error)?;

    row_by_id(pool, workspace_id, existing.id)
        .await?
        .ok_or_else(errors::not_found)
}

pub async fn delete_row(pool: &PgPool, workspace_id: Uuid, id: Uuid) -> Result<(), GraphQlError> {
    sqlx::query(sqlx::AssertSqlSafe(
        "DELETE FROM core.skill WHERE id = $1 AND \"workspaceId\" = $2",
    ))
    .bind(id)
    .bind(workspace_id)
    .execute(pool)
    .await
    .map_err(row_error)?;

    Ok(())
}

pub async fn skills(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    access::assert_read_access(ctx).await?;
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let mut dtos: Vec<Value> = list_rows(&ctx.state.core_pool, ctx.workspace_id)
        .await?
        .iter()
        .map(|row| row.dto(applications.custom_id))
        .collect();

    dtos.sort_by(|left, right| {
        locale_compare(
            left.get("label")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            right
                .get("label")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        )
    });

    Ok(Value::Array(dtos))
}

pub async fn skill(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    access::assert_read_access(ctx).await?;
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let id = root_uuid(ctx)?;
    let row = row_by_id(&ctx.state.core_pool, ctx.workspace_id, id).await?;

    Ok(row
        .map(|row| row.dto(applications.custom_id))
        .unwrap_or(Value::Null))
}

pub async fn create(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    access::assert_write_access(ctx).await?;
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let pool = &ctx.state.core_pool;
    let input = inputs::parse_create(&input_object(ctx))?;
    let id = input.id.unwrap_or_else(Uuid::new_v4);
    let universal_identifier = Uuid::new_v4();
    let mut failures = validators::required_property_errors(&input.label, &input.content);

    failures.extend(validators::name_uniqueness_errors(
        &input.name,
        taken_names(pool, ctx.workspace_id, None).await?,
    ));

    if !failures.is_empty() {
        return Err(errors::migration_failure(
            "Multiple validation errors occurred while creating skill",
            validators::create_failure(universal_identifier, &input.name, failures),
        ));
    }

    insert_row(
        pool,
        ctx.workspace_id,
        applications.custom_id,
        id,
        universal_identifier,
        &input,
    )
    .await?;

    let row = row_by_id(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(errors::not_found)?;
    let dto = row.dto(applications.custom_id);

    publish_metadata_event(
        ctx,
        "skill",
        MetadataEventType::Created,
        &id.to_string(),
        None,
        Some(dto.clone()),
        None,
    )
    .await;

    Ok(dto)
}

pub async fn update(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    access::assert_write_access(ctx).await?;
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let pool = &ctx.state.core_pool;
    let input = inputs::parse_update(&input_object(ctx))?;
    let existing = row_by_id(pool, ctx.workspace_id, input.id)
        .await?
        .ok_or_else(errors::not_found)?;
    let custom = applications.custom_universal_identifier.as_str();
    let owner = existing.owner_universal_identifier();
    let should_override = owner.as_deref() != Some(custom);

    if should_override
        && input
            .name
            .as_deref()
            .is_some_and(|name| name != existing.name)
    {
        return Err(errors::rename_refused());
    }

    let mut updates = input.editable.clone();

    if !should_override {
        if let Some(name) = &input.name {
            updates.insert("name".to_string(), json!(name));
        }
    }

    let dispatch = if should_override {
        overrides::dispatch_update(
            &existing.column_values(),
            existing.overrides.as_ref(),
            custom,
            custom,
            owner.as_deref(),
            &updates,
        )
    } else {
        overrides::OverrideDispatch {
            overrides: existing.overrides.clone(),
            columns: updates,
        }
    };
    let failures = update_failures(
        pool,
        ctx.workspace_id,
        &existing,
        owner.as_deref(),
        should_override,
        &dispatch,
    )
    .await?;

    if !failures.is_empty() {
        return Err(errors::migration_failure(
            "Multiple validation errors occurred while updating skill",
            validators::update_failure(existing.universal_identifier, failures),
        ));
    }

    let before = existing.dto(applications.custom_id);
    let updated = apply_update(
        pool,
        ctx.workspace_id,
        &existing,
        &dispatch.columns,
        dispatch.overrides.as_ref(),
    )
    .await?;
    let dto = updated.dto(applications.custom_id);

    publish_metadata_event(
        ctx,
        "skill",
        MetadataEventType::Updated,
        &updated.id.to_string(),
        Some(before),
        Some(dto.clone()),
        None,
    )
    .await;

    Ok(dto)
}

fn effective_required_errors(
    next_overrides: Option<&Value>,
    owner: Option<&str>,
    existing: &SkillRow,
) -> Vec<FlatEntityValidationError> {
    let label =
        overrides::effective_property(next_overrides, owner, "label", &json!(existing.label))
            .as_str()
            .unwrap_or_default()
            .to_string();
    let content =
        overrides::effective_property(next_overrides, owner, "content", &json!(existing.content))
            .as_str()
            .unwrap_or_default()
            .to_string();

    validators::required_property_errors(&label, &content)
}

async fn update_failures(
    pool: &PgPool,
    workspace_id: Uuid,
    existing: &SkillRow,
    owner: Option<&str>,
    should_override: bool,
    dispatch: &overrides::OverrideDispatch,
) -> Result<Vec<FlatEntityValidationError>, GraphQlError> {
    let mut failures = Vec::new();

    if should_override && dispatch.overrides.as_ref() != existing.overrides.as_ref() {
        failures.extend(effective_required_errors(
            dispatch.overrides.as_ref(),
            owner,
            existing,
        ));
    }

    for property in ["label", "content"] {
        let Some(value) = dispatch.columns.get(property) else {
            continue;
        };
        let current = json!(if property == "label" {
            existing.label.clone()
        } else {
            existing.content.clone()
        });

        if value == &current {
            continue;
        }

        let text = value.as_str().unwrap_or_default();

        failures.extend(if property == "label" {
            validators::label_error(text)
        } else {
            validators::content_error(text)
        });
    }

    if let Some(Value::String(name)) = dispatch.columns.get("name") {
        if name != &existing.name {
            failures.extend(validators::name_uniqueness_errors(
                name,
                taken_names(pool, workspace_id, Some(existing.universal_identifier)).await?,
            ));
        }
    }

    Ok(failures)
}

pub async fn remove(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    access::assert_write_access(ctx).await?;
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let pool = &ctx.state.core_pool;
    let id = root_uuid(ctx)?;
    let existing = row_by_id(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(errors::not_found)?;

    if existing.application_id != applications.custom_id {
        return Err(errors::is_standard("Cannot delete standard skill"));
    }

    let dto = existing.dto(applications.custom_id);

    delete_row(pool, ctx.workspace_id, id).await?;

    publish_metadata_event(
        ctx,
        "skill",
        MetadataEventType::Deleted,
        &id.to_string(),
        Some(dto.clone()),
        None,
        None,
    )
    .await;

    Ok(dto)
}

pub async fn set_active(
    ctx: &OperationContext<'_>,
    is_active: bool,
) -> Result<Value, GraphQlError> {
    access::assert_write_access(ctx).await?;
    let applications = resolve_applications(ctx.state, ctx.workspace_id).await?;
    let pool = &ctx.state.core_pool;
    let id = root_uuid(ctx)?;
    let existing = row_by_id(pool, ctx.workspace_id, id)
        .await?
        .ok_or_else(errors::not_found)?;
    let custom = applications.custom_universal_identifier.as_str();
    let owner = existing.owner_universal_identifier();
    let should_override = owner.as_deref() != Some(custom);
    let mut updates = Map::new();

    updates.insert("isActive".to_string(), json!(is_active));

    let dispatch = if should_override {
        overrides::dispatch_update(
            &existing.column_values(),
            existing.overrides.as_ref(),
            custom,
            custom,
            owner.as_deref(),
            &updates,
        )
    } else {
        overrides::OverrideDispatch {
            overrides: existing.overrides.clone(),
            columns: updates,
        }
    };
    let mut failures = Vec::new();

    if should_override && dispatch.overrides.as_ref() != existing.overrides.as_ref() {
        failures.extend(effective_required_errors(
            dispatch.overrides.as_ref(),
            owner.as_deref(),
            &existing,
        ));
    }

    if !failures.is_empty() {
        let verb = if is_active {
            "activating"
        } else {
            "deactivating"
        };

        return Err(errors::migration_failure(
            &format!("Multiple validation errors occurred while {verb} skill"),
            validators::update_failure(existing.universal_identifier, failures),
        ));
    }

    let before = existing.dto(applications.custom_id);
    let updated = apply_update(
        pool,
        ctx.workspace_id,
        &existing,
        &dispatch.columns,
        dispatch.overrides.as_ref(),
    )
    .await?;
    let dto = updated.dto(applications.custom_id);

    publish_metadata_event(
        ctx,
        "skill",
        MetadataEventType::Updated,
        &updated.id.to_string(),
        Some(before),
        Some(dto.clone()),
        None,
    )
    .await;

    Ok(dto)
}
