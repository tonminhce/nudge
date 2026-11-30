use std::collections::HashMap;

use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

use crate::events::gate::MetadataEventType;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::events::publish_metadata_event;
use crate::metadata::api::service::input_argument;
use crate::metadata::api::service::load_flat_maps;
use crate::metadata::api::service::OperationContext;
use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::FlatFieldMetadata;
use crate::permissions::current_user_workspace_permissions_for_auth;

const INVALID_VALIDATION_RULE_INPUT: &str = "INVALID_VALIDATION_RULE_INPUT";
const INVALID_VALIDATION_RULE_EXPRESSION: &str = "INVALID_VALIDATION_RULE_EXPRESSION";
const VALIDATION_RULE_NOT_FOUND: &str = "VALIDATION_RULE_NOT_FOUND";

#[derive(Debug, Clone, FromRow)]
struct ValidationRuleRow {
    id: Uuid,
    #[sqlx(rename = "objectMetadataId")]
    object_metadata_id: Uuid,
    #[sqlx(rename = "errorFieldMetadataId")]
    error_field_metadata_id: Option<Uuid>,
    name: String,
    description: Option<String>,
    icon: Option<String>,
    expression: String,
    bindings: Value,
    message: String,
    #[sqlx(rename = "isActive")]
    is_active: bool,
}

impl ValidationRuleRow {
    fn dto(&self) -> Value {
        json!({
            "id": self.id,
            "objectMetadataId": self.object_metadata_id,
            "errorFieldMetadataId": self.error_field_metadata_id,
            "name": self.name,
            "description": self.description,
            "icon": self.icon,
            "expression": self.expression,
            "message": self.message,
            "isActive": self.is_active,
        })
    }
}

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    validate_graphql_shape(ctx)?;
    match ctx.selection.name.as_str() {
        "validationRules" if ctx.is_query => list_for_object(ctx).await,
        "validationRulesReadingField" if ctx.is_query => list_reading_field(ctx).await,
        "createValidationRule" if !ctx.is_query => create(ctx).await,
        "updateValidationRule" if !ctx.is_query => update(ctx).await,
        "deleteValidationRule" if !ctx.is_query => delete(ctx).await,
        _ => Err(GraphQlError::validation(
            "Unsupported validation rule operation",
        )),
    }
}

fn validate_graphql_shape(ctx: &OperationContext<'_>) -> Result<(), GraphQlError> {
    let (arguments, input_fields) = match ctx.selection.name.as_str() {
        "validationRules" if ctx.is_query => (&["objectMetadataId"][..], None),
        "validationRulesReadingField" if ctx.is_query => (&["fieldMetadataId"][..], None),
        "createValidationRule" if !ctx.is_query => (
            &["input"][..],
            Some((
                "input",
                &[
                    "objectMetadataId",
                    "errorFieldMetadataId",
                    "name",
                    "description",
                    "icon",
                    "expression",
                    "message",
                    "isActive",
                ][..],
            )),
        ),
        "updateValidationRule" if !ctx.is_query => (
            &["input"][..],
            Some(("update input", &["id", "update"][..])),
        ),
        "deleteValidationRule" if !ctx.is_query => (&["id"][..], None),
        _ => return Ok(()),
    };

    for (name, _) in &ctx.selection.arguments {
        if !arguments.contains(&name.as_str()) {
            return Err(GraphQlError::validation(format!(
                "Unknown argument \"{name}\" on field \"{}\".",
                ctx.selection.name
            )));
        }
    }
    for required in arguments {
        if ctx.selection.argument(required).is_none() {
            return Err(GraphQlError::validation(format!(
                "Field \"{}\" argument \"{required}\" of type \"{}!\" is required, but it was not provided.",
                ctx.selection.name,
                match *required {
                    "objectMetadataId" | "fieldMetadataId" | "id" => "UUID",
                    _ => "CreateValidationRuleInput",
                }
            )));
        }
    }

    if let Some((argument, fields)) = input_fields {
        let input = input_argument(ctx.selection, ctx.variables);
        if let Some(input) = input.as_object() {
            for name in input.keys() {
                if !fields.contains(&name.as_str()) {
                    return Err(GraphQlError::validation(format!(
                        "Field \"{name}\" is not defined by type \"{}\".",
                        if argument == "input" {
                            if ctx.selection.name == "createValidationRule" {
                                "CreateValidationRuleInput"
                            } else {
                                "UpdateValidationRuleInput"
                            }
                        } else {
                            "UpdateValidationRuleInput"
                        }
                    )));
                }
            }
            if ctx.selection.name == "updateValidationRule" {
                if let Some(update) = input.get("update").and_then(Value::as_object) {
                    for name in update.keys() {
                        if ![
                            "errorFieldMetadataId",
                            "name",
                            "description",
                            "icon",
                            "expression",
                            "message",
                            "isActive",
                        ]
                        .contains(&name.as_str())
                        {
                            return Err(GraphQlError::validation(format!(
                                "Field \"{name}\" is not defined by type \"UpdateValidationRuleInputUpdates\"."
                            )));
                        }
                    }
                }
            }
        }
    }

    for field in &ctx.selection.selection {
        if ![
            "id",
            "objectMetadataId",
            "errorFieldMetadataId",
            "name",
            "description",
            "icon",
            "expression",
            "message",
            "isActive",
        ]
        .contains(&field.name.as_str())
        {
            return Err(GraphQlError::validation(format!(
                "Cannot query field \"{}\" on type \"ValidationRule\".",
                field.name
            )));
        }
        if !field.selection.is_empty() {
            return Err(GraphQlError::validation(format!(
                "Field \"{}\" must not have a selection since type \"{}\" has no subfields.",
                field.name,
                if field.name == "id"
                    || field.name == "objectMetadataId"
                    || field.name == "errorFieldMetadataId"
                {
                    "UUID"
                } else if field.name == "isActive" {
                    "Boolean"
                } else {
                    "String"
                }
            )));
        }
    }

    Ok(())
}

fn invalid_input(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message).with_extensions(json!({
        "subCode": INVALID_VALIDATION_RULE_INPUT,
        "userFriendlyMessage": "Invalid validation rule input.",
    }))
}

fn expression_error(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message).with_extensions(json!({
        "subCode": INVALID_VALIDATION_RULE_EXPRESSION,
        "userFriendlyMessage": "Invalid validation rule expression.",
    }))
}

fn not_found() -> GraphQlError {
    GraphQlError::not_found("Validation rule not found").with_extensions(json!({
        "subCode": VALIDATION_RULE_NOT_FOUND,
        "userFriendlyMessage": "Validation rule not found.",
    }))
}

async fn assert_write_access(ctx: &OperationContext<'_>) -> Result<(), GraphQlError> {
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
        .is_some_and(|flags| flags.iter().any(|flag| flag.as_str() == Some("DATA_MODEL")));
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

fn required_uuid(value: Option<&Value>, property: &str) -> Result<Uuid, GraphQlError> {
    value
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(|| invalid_input(format!("{property} must be a valid UUID")))
}

fn required_string(
    object: &Map<String, Value>,
    property: &str,
    non_empty: bool,
) -> Result<String, GraphQlError> {
    let value = object
        .get(property)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid_input(format!("{property} must be a string")))?;
    if non_empty && value.is_empty() {
        return Err(invalid_input(format!("{property} must not be empty")));
    }
    Ok(value.to_string())
}

fn optional_nullable_string(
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

fn validate_field_references(
    maps: &crate::metadata::flat::FlatWorkspaceMaps,
    object_id: Uuid,
    error_field_id: Option<Uuid>,
) -> Result<(), GraphQlError> {
    if !maps
        .object_metadata_maps
        .by_universal_identifier
        .values()
        .any(|object| object.id == object_id)
    {
        return Err(GraphQlError::not_found("Object metadata not found")
            .with_sub_code("OBJECT_METADATA_NOT_FOUND"));
    }
    if let Some(field_id) = error_field_id {
        let Some(field) = maps
            .field_metadata_maps
            .by_universal_identifier
            .values()
            .find(|field| field.id == field_id)
        else {
            return Err(GraphQlError::not_found("Field metadata not found")
                .with_sub_code("FIELD_METADATA_NOT_FOUND"));
        };
        if field.object_metadata_id != object_id {
            return Err(invalid_input(
                "errorFieldMetadataId must reference a field on the same object",
            ));
        }
    }
    Ok(())
}

async fn list_for_object(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let object_id = required_uuid(
        ctx.selection.argument("objectMetadataId"),
        "objectMetadataId",
    )?;
    let maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;
    validate_field_references(&maps, object_id, None)?;
    let rows = sqlx::query_as::<_, ValidationRuleRow>(sqlx::AssertSqlSafe(
        "SELECT id, \"objectMetadataId\", \"errorFieldMetadataId\", name, description, icon, \
         expression, bindings, message, \"isActive\" \
         FROM core.\"validationRule\" WHERE \"workspaceId\" = $1 AND \"objectMetadataId\" = $2 \
         ORDER BY \"createdAt\", id",
    ))
    .bind(ctx.workspace_id)
    .bind(object_id)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(Value::Array(
        rows.iter().map(ValidationRuleRow::dto).collect(),
    ))
}

async fn list_reading_field(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    let field_id = required_uuid(ctx.selection.argument("fieldMetadataId"), "fieldMetadataId")?;
    let maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;
    let field = maps
        .field_metadata_maps
        .by_universal_identifier
        .values()
        .find(|field| field.id == field_id)
        .ok_or_else(|| GraphQlError::not_found("Field metadata not found"))?;
    let mut field_ids = vec![field.universal_identifier.clone()];
    if matches!(
        field.field_type,
        FieldMetadataType::Relation | FieldMetadataType::MorphRelation
    ) {
        if let Some(target_id) = field.relation_target_field_metadata_id {
            if let Some(target) = maps
                .field_metadata_maps
                .by_universal_identifier
                .values()
                .find(|field| field.id == target_id)
            {
                field_ids.push(target.universal_identifier.clone());
            }
        }
        if field.field_type == FieldMetadataType::MorphRelation {
            if let Some(morph_id) = field.morph_id {
                field_ids.extend(
                    maps.field_metadata_maps
                        .by_universal_identifier
                        .values()
                        .filter(|candidate| candidate.morph_id == Some(morph_id))
                        .map(|candidate| candidate.universal_identifier.clone()),
                );
            }
        }
    }
    let rows = sqlx::query_as::<_, ValidationRuleRow>(sqlx::AssertSqlSafe(
        "SELECT id, \"objectMetadataId\", \"errorFieldMetadataId\", name, description, icon, \
         expression, bindings, message, \"isActive\" \
         FROM core.\"validationRule\" WHERE \"workspaceId\" = $1 AND \"isActive\" = true \
         AND EXISTS (SELECT 1 FROM jsonb_each_text(bindings) AS binding(key, field_identifier) \
                     WHERE binding.field_identifier = ANY($2::text[])) \
         ORDER BY \"createdAt\", id",
    ))
    .bind(ctx.workspace_id)
    .bind(field_ids)
    .fetch_all(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(Value::Array(
        rows.iter().map(ValidationRuleRow::dto).collect(),
    ))
}

async fn create(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_write_access(ctx).await?;
    let input = input_argument(ctx.selection, ctx.variables);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("input is required"))?;
    let object_id = required_uuid(input.get("objectMetadataId"), "objectMetadataId")?;
    let error_field_id = match input.get("errorFieldMetadataId") {
        Some(Value::Null) | None => None,
        value => Some(required_uuid(value, "errorFieldMetadataId")?),
    };
    let name = required_string(input, "name", true)?.trim().to_string();
    if name.is_empty() {
        return Err(invalid_input("name must not be empty"));
    }
    let expression = required_string(input, "expression", false)?;
    let message = required_string(input, "message", false)?.trim().to_string();
    if message.is_empty() {
        return Err(invalid_input("message must not be empty"));
    }
    let description = optional_nullable_string(input, "description")?.flatten();
    let icon = optional_nullable_string(input, "icon")?.flatten();
    let is_active = match input.get("isActive") {
        None => true,
        Some(Value::Bool(value)) => *value,
        Some(_) => return Err(invalid_input("isActive must be a boolean")),
    };
    let maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;
    validate_field_references(&maps, object_id, error_field_id)?;
    let bindings = if is_active {
        compile_validation_rule_expression(&maps, object_id, &expression)?
    } else {
        json!({})
    };
    let id = Uuid::new_v4();
    let application_id: Uuid = sqlx::query_scalar(sqlx::AssertSqlSafe(
        "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
    ))
    .bind(ctx.workspace_id)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let row = sqlx::query_as::<_, ValidationRuleRow>(sqlx::AssertSqlSafe(
        "INSERT INTO core.\"validationRule\" \
         (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \"objectMetadataId\", \
          \"errorFieldMetadataId\", name, description, icon, expression, bindings, message, \"isActive\") \
         VALUES ($1, $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
         RETURNING id, \"objectMetadataId\", \"errorFieldMetadataId\", name, description, icon, \
          expression, bindings, message, \"isActive\"",
    ))
    .bind(id)
    .bind(application_id)
    .bind(ctx.workspace_id)
    .bind(object_id)
    .bind(error_field_id)
    .bind(&name)
    .bind(description)
    .bind(icon)
    .bind(&expression)
    .bind(bindings)
    .bind(&message)
    .bind(is_active)
    .fetch_one(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    publish_metadata_event(
        ctx,
        "validationRule",
        MetadataEventType::Created,
        &row.id.to_string(),
        None,
        Some(row.dto()),
        None,
    )
    .await;
    Ok(row.dto())
}

async fn update(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_write_access(ctx).await?;
    let input = input_argument(ctx.selection, ctx.variables);
    let input = input
        .as_object()
        .ok_or_else(|| invalid_input("input is required"))?;
    let id = required_uuid(input.get("id"), "id")?;
    let update = input
        .get("update")
        .and_then(Value::as_object)
        .ok_or_else(|| invalid_input("update is required"))?;
    let existing = find_by_id(ctx, id).await?;
    let maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;
    let error_field_id = match update.get("errorFieldMetadataId") {
        None => existing.error_field_metadata_id,
        Some(Value::Null) => None,
        value => Some(required_uuid(value, "errorFieldMetadataId")?),
    };
    validate_field_references(&maps, existing.object_metadata_id, error_field_id)?;
    let name = update
        .get("name")
        .map(|_| required_string(update, "name", false))
        .transpose()?
        .map(|value| value.trim().to_string())
        .unwrap_or(existing.name.clone());
    if name.trim().is_empty() {
        return Err(invalid_input("name must not be empty"));
    }
    let expression = update
        .get("expression")
        .map(|_| required_string(update, "expression", false))
        .transpose()?
        .unwrap_or(existing.expression.clone());
    let message = update
        .get("message")
        .map(|_| required_string(update, "message", false))
        .transpose()?
        .map(|value| value.trim().to_string())
        .unwrap_or(existing.message.clone());
    if message.trim().is_empty() {
        return Err(invalid_input("message must not be empty"));
    }
    let description =
        optional_nullable_string(update, "description")?.unwrap_or(existing.description.clone());
    let icon = optional_nullable_string(update, "icon")?.unwrap_or(existing.icon.clone());
    let is_active = update
        .get("isActive")
        .map(|value| {
            value
                .as_bool()
                .ok_or_else(|| invalid_input("isActive must be a boolean"))
        })
        .transpose()?
        .unwrap_or(existing.is_active);
    let expression_changed = expression != existing.expression;
    let bindings = if is_active && (expression_changed || !existing.is_active) {
        compile_validation_rule_expression(&maps, existing.object_metadata_id, &expression)?
    } else if expression_changed && !is_active {
        json!({})
    } else {
        existing.bindings.clone()
    };
    let before = existing.dto();
    let row = sqlx::query_as::<_, ValidationRuleRow>(sqlx::AssertSqlSafe(
        "UPDATE core.\"validationRule\" SET \"errorFieldMetadataId\" = $3, name = $4, \
         description = $5, icon = $6, expression = $7, bindings = $8, message = $9, \
         \"isActive\" = $10, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 \
         RETURNING id, \"objectMetadataId\", \"errorFieldMetadataId\", name, description, icon, \
          expression, bindings, message, \"isActive\"",
    ))
    .bind(id)
    .bind(ctx.workspace_id)
    .bind(error_field_id)
    .bind(&name)
    .bind(description)
    .bind(icon)
    .bind(&expression)
    .bind(bindings)
    .bind(&message)
    .bind(is_active)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(not_found)?;
    publish_metadata_event(
        ctx,
        "validationRule",
        MetadataEventType::Updated,
        &row.id.to_string(),
        Some(before),
        Some(row.dto()),
        None,
    )
    .await;
    Ok(row.dto())
}

async fn delete(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_write_access(ctx).await?;
    let id = required_uuid(ctx.selection.argument("id"), "id")?;
    let existing = find_by_id(ctx, id).await?;
    sqlx::query(sqlx::AssertSqlSafe(
        "DELETE FROM core.\"validationRule\" WHERE id = $1 AND \"workspaceId\" = $2",
    ))
    .bind(id)
    .bind(ctx.workspace_id)
    .execute(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let dto = existing.dto();
    publish_metadata_event(
        ctx,
        "validationRule",
        MetadataEventType::Deleted,
        &existing.id.to_string(),
        Some(dto.clone()),
        None,
        None,
    )
    .await;
    Ok(dto)
}

fn compile_validation_rule_expression(
    maps: &crate::metadata::flat::FlatWorkspaceMaps,
    object_id: Uuid,
    source: &str,
) -> Result<Value, GraphQlError> {
    if source.trim().is_empty() {
        return Err(expression_error("Expression is empty"));
    }
    if source.len() > 2000 {
        return Err(expression_error(
            "Expression is longer than 2000 characters",
        ));
    }
    if let Some(path) = spaced_member_dot_path(source) {
        return Err(expression_error(format!(
            "Write {path} without spaces around the dot"
        )));
    }
    let expression = RuleExpressionParser::new(source).and_then(RuleExpressionParser::parse)?;
    let object = maps
        .object_metadata_maps
        .by_universal_identifier
        .values()
        .find(|object| object.id == object_id)
        .ok_or_else(|| GraphQlError::not_found("Object metadata not found"))?;
    let fields = object
        .field_ids
        .iter()
        .filter_map(|id| maps.field_metadata_maps.find_by_id(id))
        .collect::<Vec<_>>();
    let mut bindings = Map::new();
    let mut paths = Vec::new();
    let mut functions = Vec::new();
    expression.collect(&mut paths, &mut functions);
    validate_function_calls(&functions)?;
    let field_types = fields
        .iter()
        .map(|field| (field.name.clone(), field.field_type))
        .collect::<HashMap<_, _>>();
    let mut field_types = field_types;
    for relation_field in &fields {
        if !matches!(
            relation_field.field_type,
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation
        ) {
            continue;
        }
        let Some(target_object_id) = relation_field.relation_target_object_metadata_id else {
            continue;
        };
        let Some(target_object) = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .find(|target_object| target_object.id == target_object_id)
        else {
            continue;
        };
        for target_field in &target_object.field_ids {
            if let Some(target_field) = maps.field_metadata_maps.find_by_id(target_field) {
                let path = format!("{}.{}", relation_field.name, target_field.name);
                field_types.insert(path, target_field.field_type);
            }
        }
    }
    if !expression_has_boolean_result(&expression, &field_types) {
        return Err(expression_error("Expression did not return true or false"));
    }

    for path_segments in paths {
        let path = path_segments.join(".");
        let Some((root_name, segments)) = path_segments.split_first() else {
            return Err(expression_error(format!("\"{path}\" is not a value")));
        };
        if root_name == "now" {
            if !segments.is_empty() {
                return Err(expression_error(format!("\"{path}\" is not a value")));
            }
            continue;
        }
        if root_name == "previous" {
            let Some((field_name, subfields)) = segments.split_first() else {
                return Err(expression_error(format!("\"{path}\" is not a value")));
            };
            let Some(field) = fields.iter().find(|field| field.name == *field_name) else {
                return Err(expression_error(format!("Unknown field \"{field_name}\"")));
            };
            if matches!(
                field.field_type,
                FieldMetadataType::Relation | FieldMetadataType::MorphRelation
            ) {
                return Err(expression_error(format!(
                    "\"{path}\" reads a relation, but previous values only cover this record's own fields"
                )));
            }
            validate_composite_path(field, subfields, &path)?;
            bindings.insert(
                format!("previous.{field_name}"),
                Value::String(field.universal_identifier.clone()),
            );
            continue;
        }

        let Some(field) = fields.iter().find(|field| field.name == *root_name) else {
            return Err(expression_error(format!("Unknown field \"{root_name}\"")));
        };
        if !matches!(
            field.field_type,
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation
        ) {
            validate_composite_path(field, segments, &path)?;
            bindings.insert(
                root_name.clone(),
                Value::String(field.universal_identifier.clone()),
            );
            continue;
        }
        if field.field_type == FieldMetadataType::MorphRelation
            || field
                .settings
                .as_ref()
                .and_then(|settings| settings.get("relationType"))
                .and_then(Value::as_str)
                != Some("MANY_TO_ONE")
        {
            return Err(expression_error(format!(
                "\"{root_name}\" is not a to-one relation"
            )));
        }
        let Some((target_name, target_subfields)) = segments.split_first() else {
            bindings.insert(
                root_name.clone(),
                Value::String(field.universal_identifier.clone()),
            );
            continue;
        };
        let Some(target_object_id) = field.relation_target_object_metadata_id else {
            return Err(expression_error(format!(
                "Unknown field \"{target_name}\" on \"{root_name}\""
            )));
        };
        let target_object = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .find(|target_object| target_object.id == target_object_id)
            .ok_or_else(|| {
                expression_error(format!(
                    "Unknown field \"{target_name}\" on \"{root_name}\""
                ))
            })?;
        let target_fields = target_object
            .field_ids
            .iter()
            .filter_map(|id| maps.field_metadata_maps.find_by_id(id))
            .collect::<Vec<_>>();
        let Some(target_field) = target_fields
            .iter()
            .find(|field| field.name == *target_name)
        else {
            return Err(expression_error(format!(
                "Unknown field \"{target_name}\" on \"{root_name}\""
            )));
        };
        if matches!(
            target_field.field_type,
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation
        ) {
            return Err(expression_error(format!(
                "\"{path}\" goes more than one relation deep"
            )));
        }
        validate_composite_path(target_field, target_subfields, &path)?;
        bindings.insert(
            root_name.clone(),
            Value::String(field.universal_identifier.clone()),
        );
        bindings.insert(
            format!("{root_name}.{target_name}"),
            Value::String(target_field.universal_identifier.clone()),
        );
    }
    Ok(Value::Object(bindings))
}

fn validate_composite_path(
    field: &FlatFieldMetadata,
    subfields: &[String],
    path: &str,
) -> Result<(), GraphQlError> {
    if subfields.is_empty() {
        return Ok(());
    }
    if !field.field_type.is_composite() || subfields.len() > 1 {
        return Err(expression_error(format!(
            "\"{path}\" goes deeper than the field \"{}\" allows",
            field.name
        )));
    }
    let allowed = composite_subfields(field.field_type);
    if !allowed.contains(&subfields[0].as_str()) {
        return Err(expression_error(format!(
            "\"{}\" is not a subfield of \"{}\"",
            subfields[0], field.name
        )));
    }
    Ok(())
}

fn spaced_member_dot_path(source: &str) -> Option<String> {
    let chars = source.chars().collect::<Vec<_>>();
    for index in 0..chars.len() {
        if chars[index] != '.' {
            continue;
        }
        let mut left_end = index;
        while left_end > 0 && chars[left_end - 1].is_whitespace() {
            left_end -= 1;
        }
        let mut right_start = index + 1;
        while right_start < chars.len() && chars[right_start].is_whitespace() {
            right_start += 1;
        }
        if left_end == index && right_start == index + 1 {
            continue;
        }
        let left_char = left_end
            .checked_sub(1)
            .and_then(|offset| chars.get(offset))?;
        let right_char = chars.get(right_start)?;
        if (!left_char.is_ascii_alphanumeric() && *left_char != '_')
            || (!right_char.is_ascii_alphanumeric() && *right_char != '_')
            || (left_char.is_ascii_digit() && right_char.is_ascii_digit())
        {
            continue;
        }
        let start = (0..left_end)
            .rev()
            .find(|offset| !(chars[*offset].is_ascii_alphanumeric() || chars[*offset] == '_'))
            .map(|offset| offset + 1)
            .unwrap_or(0);
        let end = (right_start..chars.len())
            .find(|offset| !(chars[*offset].is_ascii_alphanumeric() || chars[*offset] == '_'))
            .unwrap_or(chars.len());
        let left = chars[start..left_end].iter().collect::<String>();
        let right = chars[right_start..end].iter().collect::<String>();
        return Some(format!("{left}.{right}"));
    }
    None
}

fn composite_subfields(field_type: FieldMetadataType) -> &'static [&'static str] {
    match field_type {
        FieldMetadataType::Actor => &["source", "workspaceMemberId", "name", "context"],
        FieldMetadataType::Address => &[
            "addressStreet1",
            "addressStreet2",
            "addressCity",
            "addressPostcode",
            "addressState",
            "addressCountry",
            "addressLat",
            "addressLng",
        ],
        FieldMetadataType::Currency => &["amountMicros", "currencyCode"],
        FieldMetadataType::Emails => &["primaryEmail", "additionalEmails"],
        FieldMetadataType::FullName => &["firstName", "lastName"],
        FieldMetadataType::Links => &["primaryLinkLabel", "primaryLinkUrl", "secondaryLinks"],
        FieldMetadataType::Phones => &[
            "primaryPhoneNumber",
            "primaryPhoneCountryCode",
            "primaryPhoneCallingCode",
            "additionalPhones",
        ],
        FieldMetadataType::RichText => &["blocknote", "markdown", "tiptap"],
        _ => &[],
    }
}

fn expression_has_boolean_result(
    expression: &RuleExpression,
    field_types: &HashMap<String, FieldMetadataType>,
) -> bool {
    match expression {
        RuleExpression::Boolean(_) => true,
        RuleExpression::Path(path) if path.len() == 1 => {
            field_types.get(&path[0]) == Some(&FieldMetadataType::Boolean)
        }
        RuleExpression::Path(path) if path.len() == 2 && path[0] == "previous" => {
            field_types.get(&path[1]) == Some(&FieldMetadataType::Boolean)
        }
        RuleExpression::Path(path) if path.len() == 2 => {
            field_types.get(&format!("{}.{}", path[0], path[1]))
                == Some(&FieldMetadataType::Boolean)
        }
        RuleExpression::Unary(operator, _) => matches!(operator.as_str(), "not" | "!"),
        RuleExpression::Binary(operator, _, _) => matches!(
            operator.as_str(),
            "and" | "or" | "==" | "!=" | "<" | "<=" | ">" | ">=" | "in"
        ),
        RuleExpression::Call(name, arguments) if name == "if" && arguments.len() == 3 => {
            expression_has_boolean_result(&arguments[2], field_types)
        }
        RuleExpression::Call(name, _) => matches!(
            name.as_str(),
            "isDefined" | "isEmpty" | "isNonEmptyString" | "includes" | "isInRelativeDateRange"
        ),
        _ => false,
    }
}

fn validate_function_calls(functions: &[(String, usize)]) -> Result<(), GraphQlError> {
    for (name, count) in functions {
        let arity = match name.as_str() {
            "isDefined" | "isEmpty" | "isNonEmptyString" | "arrayLength" => 1,
            "includes" | "dateTrunc" | "datePart" => 2,
            "dateDiff" | "dateAdd" => 3,
            "isInRelativeDateRange" => 4,
            _ => return Err(expression_error(format!("Unknown field \"{name}\""))),
        };
        if *count != arity {
            return Err(expression_error(format!(
                "{name} takes {arity} argument(s), but got {count}"
            )));
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
enum RuleExpression {
    Boolean(bool),
    Path(Vec<String>),
    Literal,
    Array(Vec<RuleExpression>),
    Unary(String, Box<RuleExpression>),
    Binary(String, Box<RuleExpression>, Box<RuleExpression>),
    Call(String, Vec<RuleExpression>),
}

impl RuleExpression {
    fn collect(&self, paths: &mut Vec<Vec<String>>, functions: &mut Vec<(String, usize)>) {
        match self {
            Self::Path(path) => paths.push(path.clone()),
            Self::Array(items) => {
                for item in items {
                    item.collect(paths, functions);
                }
            }
            Self::Unary(_, item) => item.collect(paths, functions),
            Self::Binary(_, left, right) => {
                left.collect(paths, functions);
                right.collect(paths, functions);
            }
            Self::Call(name, arguments) => {
                functions.push((name.clone(), arguments.len()));
                for argument in arguments {
                    argument.collect(paths, functions);
                }
            }
            Self::Boolean(_) | Self::Literal => {}
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum RuleToken {
    Identifier(String),
    Number,
    String,
    Operator(String),
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Comma,
    Dot,
    End,
}

struct RuleExpressionParser {
    tokens: Vec<RuleToken>,
    index: usize,
}

impl RuleExpressionParser {
    fn new(source: &str) -> Result<Self, GraphQlError> {
        Ok(Self {
            tokens: lex_rule_expression(source)?,
            index: 0,
        })
    }

    fn parse(mut self) -> Result<RuleExpression, GraphQlError> {
        let expression = self.expression(0)?;
        if self.peek() != &RuleToken::End {
            if matches!(self.peek(), RuleToken::LeftBracket) {
                return Err(expression_error(
                    "Bracket access is not supported, use dot access instead",
                ));
            }
            return Err(expression_error("Unexpected token in expression"));
        }
        Ok(expression)
    }

    fn expression(&mut self, minimum: u8) -> Result<RuleExpression, GraphQlError> {
        let mut left = self.prefix()?;
        while let Some((operator, precedence)) = self.infix() {
            if precedence < minimum {
                break;
            }
            self.index += 1;
            let right = self.expression(precedence + 1)?;
            left = RuleExpression::Binary(operator, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn prefix(&mut self) -> Result<RuleExpression, GraphQlError> {
        let token = self.advance();
        match token {
            RuleToken::Identifier(name) if name == "true" => Ok(RuleExpression::Boolean(true)),
            RuleToken::Identifier(name) if name == "false" => Ok(RuleExpression::Boolean(false)),
            RuleToken::Identifier(name) => self.identifier(name),
            RuleToken::Number | RuleToken::String => Ok(RuleExpression::Literal),
            RuleToken::Operator(operator)
                if matches!(operator.as_str(), "!" | "+" | "-" | "not") =>
            {
                Ok(RuleExpression::Unary(
                    operator,
                    Box::new(self.expression(8)?),
                ))
            }
            RuleToken::LeftParen => {
                let expression = self.expression(0)?;
                self.expect(RuleToken::RightParen)?;
                Ok(expression)
            }
            RuleToken::LeftBracket => self.array(),
            _ => Err(expression_error("Expression is incomplete")),
        }
    }

    fn identifier(&mut self, name: String) -> Result<RuleExpression, GraphQlError> {
        if self.peek() == &RuleToken::LeftParen {
            self.index += 1;
            let mut arguments = Vec::new();
            if self.peek() != &RuleToken::RightParen {
                loop {
                    arguments.push(self.expression(0)?);
                    if self.peek() != &RuleToken::Comma {
                        break;
                    }
                    self.index += 1;
                }
            }
            self.expect(RuleToken::RightParen)?;
            return Ok(RuleExpression::Call(name, arguments));
        }
        let mut path = vec![name];
        while self.peek() == &RuleToken::Dot {
            self.index += 1;
            match self.advance() {
                RuleToken::Identifier(segment) => path.push(segment),
                _ => return Err(expression_error("Expression is incomplete")),
            }
        }
        Ok(RuleExpression::Path(path))
    }

    fn array(&mut self) -> Result<RuleExpression, GraphQlError> {
        let mut items = Vec::new();
        if self.peek() != &RuleToken::RightBracket {
            loop {
                items.push(self.expression(0)?);
                if self.peek() != &RuleToken::Comma {
                    break;
                }
                self.index += 1;
            }
        }
        self.expect(RuleToken::RightBracket)?;
        Ok(RuleExpression::Array(items))
    }

    fn infix(&self) -> Option<(String, u8)> {
        let RuleToken::Operator(operator) = self.peek() else {
            return None;
        };
        let precedence = match operator.as_str() {
            "or" => 1,
            "and" => 2,
            "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" => 3,
            "+" | "-" | "||" => 4,
            "*" | "/" | "%" => 5,
            _ => return None,
        };
        Some((operator.clone(), precedence))
    }

    fn expect(&mut self, expected: RuleToken) -> Result<(), GraphQlError> {
        if self.advance() == expected {
            Ok(())
        } else {
            Err(expression_error("Expression is incomplete"))
        }
    }

    fn peek(&self) -> &RuleToken {
        self.tokens.get(self.index).unwrap_or(&RuleToken::End)
    }

    fn advance(&mut self) -> RuleToken {
        let token = self.peek().clone();
        if token != RuleToken::End {
            self.index += 1;
        }
        token
    }
}

fn lex_rule_expression(source: &str) -> Result<Vec<RuleToken>, GraphQlError> {
    let chars = source.chars().collect::<Vec<_>>();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        if matches!(ch, '\'' | '"') {
            let quote = ch;
            index += 1;
            let mut closed = false;
            while index < chars.len() {
                if chars[index] == '\\' {
                    index += 2;
                    continue;
                }
                if chars[index] == quote {
                    closed = true;
                    index += 1;
                    break;
                }
                index += 1;
            }
            if !closed {
                return Err(expression_error(
                    "A text value is missing its closing quote",
                ));
            }
            tokens.push(RuleToken::String);
            continue;
        }
        if ch.is_ascii_digit()
            || (ch == '.' && chars.get(index + 1).is_some_and(char::is_ascii_digit))
        {
            index += 1;
            while index < chars.len()
                && (chars[index].is_ascii_digit() || matches!(chars[index], '.' | 'e' | 'E'))
            {
                index += 1;
            }
            tokens.push(RuleToken::Number);
            continue;
        }
        if ch.is_ascii_alphabetic() || matches!(ch, '_' | '$') {
            let start = index;
            index += 1;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || matches!(chars[index], '_' | '$'))
            {
                index += 1;
            }
            let name = chars[start..index].iter().collect::<String>();
            if matches!(name.as_str(), "and" | "or" | "not" | "in") {
                tokens.push(RuleToken::Operator(name));
            } else {
                tokens.push(RuleToken::Identifier(name));
            }
            continue;
        }
        if index + 1 < chars.len() {
            let pair = format!("{}{}", chars[index], chars[index + 1]);
            if matches!(pair.as_str(), "==" | "!=" | "<=" | ">=" | "||") {
                tokens.push(RuleToken::Operator(pair));
                index += 2;
                continue;
            }
        }
        tokens.push(match ch {
            '(' => RuleToken::LeftParen,
            ')' => RuleToken::RightParen,
            '[' => RuleToken::LeftBracket,
            ']' => RuleToken::RightBracket,
            ',' => RuleToken::Comma,
            '.' => RuleToken::Dot,
            '+' | '-' | '*' | '/' | '%' | '<' | '>' | '!' | '=' | '?' | '^' => {
                RuleToken::Operator(ch.to_string())
            }
            _ => return Err(expression_error(format!("Unexpected \"{ch}\""))),
        });
        index += 1;
    }
    tokens.push(RuleToken::End);
    Ok(tokens)
}

async fn find_by_id(
    ctx: &OperationContext<'_>,
    id: Uuid,
) -> Result<ValidationRuleRow, GraphQlError> {
    sqlx::query_as::<_, ValidationRuleRow>(sqlx::AssertSqlSafe(
        "SELECT id, \"objectMetadataId\", \"errorFieldMetadataId\", name, description, icon, \
         expression, bindings, message, \"isActive\", \"createdAt\", \"updatedAt\" \
         FROM core.\"validationRule\" WHERE \"workspaceId\" = $1 AND id = $2",
    ))
    .bind(ctx.workspace_id)
    .bind(id)
    .fetch_optional(&ctx.state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(not_found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::flat::FlatEntityMaps;
    use crate::metadata::flat::FlatObjectMetadata;

    fn expression_maps() -> (crate::metadata::flat::FlatWorkspaceMaps, Uuid) {
        let workspace_id = Uuid::new_v4();
        let application_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let name_id = Uuid::new_v4();
        let stage_id = Uuid::new_v4();
        let amount_id = Uuid::new_v4();
        let mut fields = FlatEntityMaps::default();
        for (id, name, universal_identifier, field_type) in [
            (name_id, "name", "name-universal", FieldMetadataType::Text),
            (
                stage_id,
                "stage",
                "stage-universal",
                FieldMetadataType::Select,
            ),
            (
                amount_id,
                "amount",
                "amount-universal",
                FieldMetadataType::Currency,
            ),
        ] {
            fields.add(
                id.to_string(),
                FlatFieldMetadata {
                    id,
                    universal_identifier: universal_identifier.to_string(),
                    application_id,
                    workspace_id,
                    object_metadata_id: object_id,
                    field_type,
                    name: name.to_string(),
                    label: name.to_string(),
                    ..Default::default()
                },
                universal_identifier,
                application_id.to_string(),
            );
        }
        let mut objects = FlatEntityMaps::default();
        objects.add(
            object_id.to_string(),
            FlatObjectMetadata {
                id: object_id,
                universal_identifier: "object-universal".to_string(),
                application_id,
                workspace_id,
                name_singular: "opportunity".to_string(),
                name_plural: "opportunities".to_string(),
                field_ids: vec![
                    name_id.to_string(),
                    stage_id.to_string(),
                    amount_id.to_string(),
                ],
                ..Default::default()
            },
            "object-universal",
            application_id.to_string(),
        );
        (
            crate::metadata::flat::FlatWorkspaceMaps {
                object_metadata_maps: objects,
                field_metadata_maps: fields,
                ..Default::default()
            },
            object_id,
        )
    }

    #[test]
    fn active_rule_compilation_binds_each_field_and_previous_path() {
        let (maps, object_id) = expression_maps();
        let bindings = compile_validation_rule_expression(
            &maps,
            object_id,
            "stage in [\"WON\", \"LOST\"] and previous.name != name and now != \"\"",
        )
        .expect("compile valid active rule");
        assert_eq!(bindings["stage"], "stage-universal");
        assert_eq!(bindings["previous.name"], "name-universal");
        assert_eq!(bindings["name"], "name-universal");
        assert!(bindings.get("now").is_none());
    }

    #[test]
    fn active_rule_compilation_rejects_unknown_paths_bad_subfields_and_non_boolean_results() {
        let (maps, object_id) = expression_maps();
        for (expression, expected) in [
            ("missingField == 1", "Unknown field \"missingField\""),
            (
                "amount.unknown > 0",
                "\"unknown\" is not a subfield of \"amount\"",
            ),
            ("name", "Expression did not return true or false"),
            ("random() > 1", "Unknown field \"random\""),
            ("upper(name, name) == \"X\"", "Unknown field \"upper\""),
            ("min(1, 2) == 1", "Unknown field \"min\""),
        ] {
            let error = compile_validation_rule_expression(&maps, object_id, expression)
                .expect_err("invalid active expression");
            assert_eq!(error.message, expected, "{expression}");
            assert_eq!(error.code, "BAD_USER_INPUT");
            assert_eq!(
                error.extensions["subCode"],
                INVALID_VALIDATION_RULE_EXPRESSION
            );
        }
    }

    #[test]
    fn active_rule_compilation_accepts_prefix_not_and_only_registered_functions() {
        let (maps, object_id) = expression_maps();
        let negated = compile_validation_rule_expression(&maps, object_id, "not isDefined(name)")
            .expect("compile prefix not expression");
        assert_eq!(negated["name"], "name-universal");

        for expression in [
            "isDefined(name)",
            "isEmpty(name)",
            "isNonEmptyString(name)",
            "includes(name, \"WON\")",
            "arrayLength([\"WON\"]) == 1",
            "dateDiff(\"2026-01-01\", \"2026-01-02\", \"DAY\") > 0",
            "dateAdd(\"2026-01-01\", 1, \"DAY\") == \"2026-01-02\"",
            "dateTrunc(\"2026-01-01\", \"DAY\") == \"2026-01-01\"",
            "datePart(\"2026-01-01\", \"YEAR\") == 2026",
            "isInRelativeDateRange(\"2026-01-01\", \"PAST\", 30, \"DAY\")",
        ] {
            compile_validation_rule_expression(&maps, object_id, expression)
                .unwrap_or_else(|error| panic!("{expression}: {}", error.message));
        }
    }
}
