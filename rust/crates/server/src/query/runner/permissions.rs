use std::collections::BTreeSet;
use std::collections::HashSet;

use serde_json::Map;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::permissions::assert_operation_allowed;
use crate::permissions::validate_operation_is_permitted_or_throw;
use crate::permissions::ObjectRecordsOperationType;
use crate::permissions::ObjectRecordsPermissions;
use crate::permissions::PermissionError;
use crate::permissions::RecordsAccessSource;
use crate::permissions::RoleRecordsPermissions;
use crate::query::filter::FilterKeyInfo;
use crate::query::filter::FilterSchema;
use crate::query::filter::Suffixes;
use crate::query::repository::quote_identifier;
use crate::query::repository::table_shape::ColumnShape;

use super::base::execute_json_rows;
use super::base::resolve_where_clauses;
use super::base::ObjectModel;
use super::base::RunnerSchema;
use super::rls::row_access_filter;
use super::rls::row_write_access_filter;
use super::RunnerError;

pub(crate) fn validate_group_by_read(
    schema: &RunnerSchema,
    model: &ObjectModel,
    definitions: &[super::group_by::GroupByDefinition],
    aggregates: &[super::aggregate::Aggregate],
) -> Result<(), RunnerError> {
    let field_names = definitions
        .iter()
        .map(|definition| definition.field_name.clone())
        .chain(
            aggregates
                .iter()
                .filter_map(|aggregate| aggregate.field_name.clone()),
        )
        .collect::<Vec<_>>();
    validate_named_read(schema, model, &field_names)?;

    for definition in definitions {
        let Some(target_field_name) = definition.relation_target_field_name.as_deref() else {
            continue;
        };
        let (_, _, target) =
            schema.relation(&model.object.name_singular, &definition.field_name)?;
        let target_model = schema.object(&target.object.name_singular)?;
        validate_named_read(schema, target_model, &[target_field_name.to_string()])?;
    }

    Ok(())
}

pub async fn accessible_record_ids(
    pool: &PgPool,
    schema: &RunnerSchema,
    object_name: &str,
    record_ids: &[Uuid],
    operation: ObjectRecordsOperationType,
) -> Result<HashSet<Uuid>, RunnerError> {
    if record_ids.is_empty() {
        return Ok(HashSet::new());
    }
    if schema.denies_company_overlays(object_name) {
        return Ok(HashSet::new());
    }
    let model = schema.object(object_name)?;
    let Some(permission_set) = schema.records_permissions() else {
        return Ok(HashSet::new());
    };
    let object_permission = permission_set.object(model.object.id);
    if !object_permission_allows_operation(object_permission, operation) {
        return Ok(HashSet::new());
    }
    let alias = object_name;
    let mut suffixes = Suffixes::new();
    let access = match operation {
        ObjectRecordsOperationType::Read => {
            row_access_filter(pool, schema, object_name, operation, &mut suffixes).await?
        }
        _ => row_write_access_filter(pool, schema, object_name, operation, &mut suffixes).await?,
    };
    let mut parameters = Map::new();
    parameters.insert(
        String::from("recordIds"),
        Value::Array(
            record_ids
                .iter()
                .map(|record_id| Value::String(record_id.to_string()))
                .collect(),
        ),
    );
    let quoted_alias = quote_identifier(alias)?;
    let mut predicates = vec![format!(
        "{quoted_alias}.{} = ANY(ARRAY[:...recordIds]::uuid[])",
        quote_identifier("id")?
    )];
    if model.shape.has_deleted_at_column {
        predicates.push(format!(
            "{quoted_alias}.{} IS NULL",
            quote_identifier("deletedAt")?
        ));
    }
    if let Some(access) = access {
        let condition = resolve_where_clauses(schema, object_name, alias, &access.clauses)?;
        if !condition.is_empty() {
            predicates.push(format!("({condition})"));
        }
        parameters.extend(access.params);
    }
    let sql = format!(
        "SELECT {quoted_alias}.{} AS id FROM {}.{} AS {quoted_alias} WHERE {}",
        quote_identifier("id")?,
        quote_identifier(&model.shape.schema_name)?,
        quote_identifier(&model.shape.table_name)?,
        predicates.join(" AND ")
    );
    let compiled = crate::query::compile::compile_named_parameters(&sql, &parameters)
        .map_err(|error| RunnerError::new(error.code(), error.message()))?;
    let rows = execute_json_rows(pool, &compiled.text, &compiled.values).await?;
    Ok(rows
        .iter()
        .filter_map(|row| row.get("id").and_then(Value::as_str))
        .filter_map(|id| Uuid::parse_str(id).ok())
        .collect())
}

fn object_permission_allows_operation(
    permission: Option<&ObjectRecordsPermissions>,
    operation: ObjectRecordsOperationType,
) -> bool {
    permission.is_some_and(|permission| {
        permission.access_source(operation.enforced()) != RecordsAccessSource::Denied
    })
}

pub(crate) fn validate_read(
    schema: &RunnerSchema,
    model: &ObjectModel,
    columns: &[ColumnShape],
) -> Result<(), RunnerError> {
    if schema.denies_company_overlays(&model.object.name_singular) {
        return Err(RunnerError::permission_denied(
            "Entity performing the request does not have permission",
        ));
    }
    let Some(permissions) = schema.records_permissions() else {
        return Ok(());
    };
    assert_operation_allowed(
        permissions,
        model.object.id,
        ObjectRecordsOperationType::Read,
    )
    .map_err(permission_error)?;
    if schema.masks_unreadable_fields() {
        return Ok(());
    }
    let selected = columns
        .iter()
        .map(|column| column.field_metadata_id)
        .collect::<BTreeSet<_>>();
    validate_selected(permissions, model, &selected)
}

pub(crate) fn validate_named_read(
    schema: &RunnerSchema,
    model: &ObjectModel,
    field_names: &[String],
) -> Result<(), RunnerError> {
    if schema.denies_company_overlays(&model.object.name_singular) {
        return Err(RunnerError::permission_denied(
            "Entity performing the request does not have permission",
        ));
    }
    let Some(permissions) = schema.records_permissions() else {
        return Ok(());
    };
    assert_operation_allowed(
        permissions,
        model.object.id,
        ObjectRecordsOperationType::Read,
    )
    .map_err(permission_error)?;
    if schema.masks_unreadable_fields() {
        let unreadable = unreadable_fields(permissions, model.object.id);
        for name in field_names {
            let Some(field_metadata_id) = field_id(model, name) else {
                continue;
            };
            if unreadable.contains(&field_metadata_id)
                && !crate::query::visibility::is_channel_restricted_field(
                    &model.object.name_singular,
                    name,
                )
            {
                return Err(RunnerError::permission_denied(
                    "Entity performing the request does not have permission",
                ));
            }
        }
        return Ok(());
    }
    let selected = field_names
        .iter()
        .filter_map(|name| field_id(model, name))
        .collect::<BTreeSet<_>>();
    validate_selected(permissions, model, &selected)
}

pub(crate) fn validate_filter_read(
    schema: &RunnerSchema,
    model: &ObjectModel,
    filter: Option<&Value>,
) -> Result<(), RunnerError> {
    validate_filter_value(schema, model, filter, 0)
}

pub(crate) fn validate_order_read(
    schema: &RunnerSchema,
    model: &ObjectModel,
    order_by: Option<&Value>,
) -> Result<(), RunnerError> {
    validate_filter_value(schema, model, order_by, 0)
}

pub(crate) fn validate_write(
    schema: &RunnerSchema,
    model: &ObjectModel,
    operation: ObjectRecordsOperationType,
    data: &Map<String, Value>,
    returning_fields: &[String],
) -> Result<(), RunnerError> {
    if schema.denies_company_overlays(&model.object.name_singular) {
        return Err(RunnerError::permission_denied(
            "Entity performing the request does not have permission",
        ));
    }
    let Some(permissions) = schema.records_permissions() else {
        return Ok(());
    };
    assert_operation_allowed(permissions, model.object.id, operation).map_err(permission_error)?;
    let updated = data
        .keys()
        .filter_map(|name| field_id(model, name))
        .collect::<BTreeSet<_>>();
    let selected = if schema.masks_unreadable_fields() {
        BTreeSet::new()
    } else {
        returning_fields
            .iter()
            .filter_map(|name| field_id(model, name))
            .collect::<BTreeSet<_>>()
    };
    let fields = model.fields_by_name.values().cloned().collect::<Vec<_>>();
    validate_operation_is_permitted_or_throw(
        permissions,
        &model.object,
        &fields,
        operation,
        &selected,
        &updated,
        &BTreeSet::new(),
    )
    .map_err(permission_error)
}

fn validate_selected(
    permissions: &RoleRecordsPermissions,
    model: &ObjectModel,
    selected: &BTreeSet<Uuid>,
) -> Result<(), RunnerError> {
    let fields = model.fields_by_name.values().cloned().collect::<Vec<_>>();
    validate_operation_is_permitted_or_throw(
        permissions,
        &model.object,
        &fields,
        ObjectRecordsOperationType::Read,
        selected,
        &BTreeSet::new(),
        &BTreeSet::new(),
    )
    .map_err(permission_error)
}

fn unreadable_fields(
    permissions: &RoleRecordsPermissions,
    object_metadata_id: Uuid,
) -> BTreeSet<Uuid> {
    permissions
        .object(object_metadata_id)
        .map(|object| {
            object
                .unreadable_fields
                .iter()
                .filter_map(|id| Uuid::parse_str(id).ok())
                .collect()
        })
        .unwrap_or_default()
}

fn validate_filter_value(
    schema: &RunnerSchema,
    model: &ObjectModel,
    value: Option<&Value>,
    relation_depth: usize,
) -> Result<(), RunnerError> {
    let Some(value) = value else {
        return Ok(());
    };
    match value {
        Value::Object(fields) => {
            for (name, child) in fields {
                if matches!(name.as_str(), "and" | "or" | "not") {
                    validate_filter_value(schema, model, Some(child), relation_depth)?;
                    continue;
                }
                if let Some(column) = model.shape.column(name) {
                    if matches!(
                        column.field_metadata_type,
                        crate::metadata::flat::FieldMetadataType::Relation
                            | crate::metadata::flat::FieldMetadataType::MorphRelation
                    ) {
                        let relation_name = &column.field_name;
                        if let Ok((_, _, target)) =
                            schema.relation(&model.object.name_singular, relation_name)
                        {
                            validate_relation_filter_access(schema, &target.object.name_singular)?;
                        } else {
                            return Err(RunnerError::permission_denied(
                                "Entity performing the request does not have permission to filter by this relation",
                            ));
                        }
                    }
                }
                if let Some(FilterKeyInfo::Relation { child_object, .. }) =
                    schema.lookup(&model.object.name_singular, name)
                {
                    if schema.records_permissions().is_some_and(|permissions| {
                        field_id(model, name).is_some_and(|field_id| {
                            unreadable_fields(permissions, model.object.id).contains(&field_id)
                        })
                    }) {
                        return Err(RunnerError::permission_denied(
                            "Entity performing the request does not have permission",
                        ));
                    }
                    validate_relation_filter_access(schema, &child_object)?;
                    if relation_depth >= crate::query::filter::MAX_RELATION_FILTER_DEPTH {
                        return Err(RunnerError::invalid_query(
                            "Relation filter nesting is too deep",
                        ));
                    }
                    let child_model = schema.object(&child_object)?;
                    validate_filter_value(schema, child_model, Some(child), relation_depth + 1)?;
                    continue;
                }

                if let Some(permissions) = schema.records_permissions() {
                    if field_id(model, name).is_some_and(|field_id| {
                        unreadable_fields(permissions, model.object.id).contains(&field_id)
                    }) {
                        return Err(RunnerError::permission_denied(
                            "Entity performing the request does not have permission",
                        ));
                    }
                }
                validate_filter_value(schema, model, Some(child), relation_depth)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                validate_filter_value(schema, model, Some(item), relation_depth)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn validate_relation_filter_access(
    schema: &RunnerSchema,
    child_object_name: &str,
) -> Result<(), RunnerError> {
    let Some(permissions) = schema.records_permissions() else {
        return Ok(());
    };
    let child = schema.object(child_object_name)?;
    if schema.denies_company_overlays(&child.object.name_singular) {
        return Err(RunnerError::permission_denied(
            "Entity performing the request does not have permission to filter by this relation",
        ));
    }
    let Some(child_permissions) = permissions.object(child.object.id) else {
        return Err(RunnerError::permission_denied(
            "Entity performing the request does not have permission to filter by this relation",
        ));
    };
    if !child_permissions.can_read_all_records {
        return Err(RunnerError::permission_denied(
            "Relation filters require read access to all records of the related object",
        ));
    }

    Ok(())
}

pub(crate) fn field_id(model: &ObjectModel, name: &str) -> Option<Uuid> {
    model
        .fields_by_name
        .get(name)
        .map(|field| field.id)
        .or_else(|| {
            model
                .shape
                .column(name)
                .map(|column| column.field_metadata_id)
        })
}

fn permission_error(error: PermissionError) -> RunnerError {
    match error.code.as_str() {
        "RECORD_NOT_EDITABLE" => RunnerError::record_not_editable(),
        "PERMISSION_DENIED" if error.message.starts_with("Entity performing the request") => {
            RunnerError::permission_denied(error.message)
        }
        "PERMISSION_DENIED" => RunnerError::permission_denied(format!(
            "Entity performing the request does not have permission: {}",
            error.message
        )),
        _ => RunnerError::permission_denied(error.message),
    }
}

#[cfg(test)]
mod access_tests {
    use super::*;
    use crate::permissions::ObjectRecordsPermissions;

    #[test]
    fn missing_object_permission_grants_deny_access_before_filters_are_built() {
        let object_id = Uuid::new_v4();
        let read = ObjectRecordsOperationType::Read;
        let update = ObjectRecordsOperationType::Update;
        let destroy = ObjectRecordsOperationType::Destroy;

        assert!(!object_permission_allows_operation(None, read));
        assert!(!object_permission_allows_operation(None, update));
        assert!(!object_permission_allows_operation(None, destroy));
        assert!(!object_permission_allows_operation(
            Some(&ObjectRecordsPermissions::default()),
            read
        ));

        let permission = ObjectRecordsPermissions {
            object_metadata_id: object_id.to_string(),
            can_read_all_records: true,
            ..Default::default()
        };
        assert!(object_permission_allows_operation(Some(&permission), read));
        assert!(!object_permission_allows_operation(
            Some(&permission),
            update
        ));
        assert!(!object_permission_allows_operation(
            Some(&permission),
            destroy
        ));

        let row_scoped_permission = ObjectRecordsPermissions {
            row_level_records_permissions: Some(vec![
                crate::permissions::RowLevelRecordsPermissions {
                    can_read_records: true,
                    can_update_records: true,
                    can_destroy_records: true,
                    ..Default::default()
                },
            ]),
            ..Default::default()
        };
        assert!(object_permission_allows_operation(
            Some(&row_scoped_permission),
            read
        ));
        assert!(object_permission_allows_operation(
            Some(&row_scoped_permission),
            update
        ));
        assert!(object_permission_allows_operation(
            Some(&row_scoped_permission),
            destroy
        ));
    }
}
