use serde_json::Value;

use crate::query::filter::Suffixes;

use super::base::compile_runner_filter;
use super::base::execute_json_rows;
use super::base::resolve_where_clauses;
use super::base::RunnerSchema;
use super::base::Selection;
use super::find_many::NestedRelationSelection;
use super::format_result_rows;
use super::permissions::validate_filter_read;
use super::permissions::validate_read;
use super::rls::attach_relation_access_conditions;
use super::rls::row_access_filter;
use super::RunnerError;

#[derive(Debug, Clone, Default)]
pub struct FindOneArgs {
    pub filter: Option<Value>,
    pub with_deleted: bool,
    pub selected_field_names: Vec<String>,
}

pub async fn find_one(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    args: &FindOneArgs,
    nested: &[NestedRelationSelection],
) -> Result<Option<Value>, RunnerError> {
    let Some(filter) = args.filter.as_ref() else {
        return Err(RunnerError::missing_filter());
    };

    let model = schema.object(object_name_singular)?;
    let alias = object_name_singular;
    validate_filter_read(schema, model, Some(filter))?;
    let mut suffixes = Suffixes::new();
    let compiled_filter =
        compile_runner_filter(schema, object_name_singular, Some(filter), &mut suffixes)?;
    let mut parameter_map = serde_json::Map::new();
    let mut clauses;

    if let Some(compiled_filter) = compiled_filter {
        clauses = compiled_filter.clauses;
        parameter_map.extend(compiled_filter.params);
    } else {
        clauses = Vec::new();
    }
    if let Some(access) = row_access_filter(
        pool,
        schema,
        object_name_singular,
        crate::permissions::ObjectRecordsOperationType::Read,
        &mut suffixes,
    )
    .await?
    {
        clauses.extend(access.clauses);
        parameter_map.extend(access.params);
    }
    attach_relation_access_conditions(
        pool,
        schema,
        object_name_singular,
        crate::permissions::ObjectRecordsOperationType::Read,
        &mut clauses,
        &mut suffixes,
        &mut parameter_map,
    )
    .await?;
    let where_expression = resolve_where_clauses(schema, object_name_singular, alias, &clauses)?;
    let mut predicates = Vec::new();

    if !where_expression.is_empty() {
        predicates.push(where_expression);
    }

    if !args.with_deleted && model.shape.has_deleted_at_column {
        predicates.push(format!(
            "{}.{} IS NULL",
            crate::query::repository::quote_identifier(alias)?,
            crate::query::repository::quote_identifier("deletedAt")?
        ));
    }

    let where_sql = if predicates.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", predicates.join(" AND "))
    };
    let mut selected_field_names = Vec::new();
    let mut injected_field_names = Vec::new();
    let needs_channel_visibility_scan = args.selected_field_names.iter().any(|field_name| {
        crate::query::visibility::is_channel_restricted_field(object_name_singular, field_name)
    });
    if needs_channel_visibility_scan
        && !args
            .selected_field_names
            .iter()
            .any(|field_name| field_name == "id")
    {
        selected_field_names.push(String::from("id"));
        injected_field_names.push(String::from("id"));
    }
    for field_name in &args.selected_field_names {
        if let Some(relation) = model.shape.relation(field_name) {
            if let Some(join_column) = relation.join_column_name.as_ref() {
                if !args.selected_field_names.contains(join_column)
                    && !selected_field_names.contains(join_column)
                {
                    selected_field_names.push(join_column.clone());
                }
            }
        } else {
            selected_field_names.push(field_name.clone());
        }
    }
    let columns =
        schema.select_read_columns(model, &Selection::from_fields(selected_field_names))?;
    validate_read(schema, model, &columns)?;
    let mapped_columns = columns
        .into_iter()
        .map(|column| {
            let result_alias = super::base::column_result_alias(alias, &column.column_name);
            (column, result_alias.clone(), result_alias)
        })
        .collect::<Vec<_>>();
    let select_sql = super::base::render_select_list(alias, &mapped_columns, &[])?;
    let sql = format!(
        "SELECT {select_sql} FROM {}.{} AS {}{where_sql} ORDER BY {}.{} ASC NULLS LAST LIMIT 2",
        crate::query::repository::quote_identifier(&model.shape.schema_name)?,
        crate::query::repository::quote_identifier(&model.shape.table_name)?,
        crate::query::repository::quote_identifier(alias)?,
        crate::query::repository::quote_identifier(alias)?,
        crate::query::repository::quote_identifier("id")?
    );
    let compiled_sql = crate::query::compile::compile_named_parameters(&sql, &parameter_map)
        .map_err(|error| RunnerError::new(error.code(), error.message()))?;
    let raw_rows = execute_json_rows(pool, &compiled_sql.text, &compiled_sql.values).await?;
    let mut records = format_result_rows(model, &mapped_columns, &raw_rows)?;
    super::base::project_requested_join_columns(
        model,
        &mut records,
        &mapped_columns,
        &args.selected_field_names,
    );

    if records.len() > 1 {
        return Err(RunnerError::invalid_query(
            "the findOne filter resolved more than one record",
        ));
    }

    if !nested.is_empty() {
        super::nested::load_nested_relations(
            pool,
            schema,
            object_name_singular,
            &mut records,
            nested,
        )
        .await?;
    }
    crate::query::visibility::apply_record_channel_visibility(
        pool,
        schema,
        object_name_singular,
        &mut records,
    )
    .await?;

    for record in &mut records {
        if let Some(entries) = record.as_object_mut() {
            for field_name in &injected_field_names {
                entries.remove(field_name);
            }
        }
    }

    Ok(records.into_iter().next())
}
