use std::collections::HashMap;

use serde_json::Map;
use serde_json::Value;
use sqlx::Executor;
use uuid::Uuid;

use crate::metadata::flat::FieldMetadataType;
use crate::query::compile::compile_named_parameters;
use crate::query::filter::Suffixes;
use crate::query::repository::build_column_result_alias;
use crate::query::repository::build_insert_execution;
use crate::query::repository::build_insert_rows;
use crate::query::repository::quote_identifier;
use crate::query::repository::table_shape::TableShape;
use crate::query::repository::QUERY_MAX_RECORDS;

use super::actors::inject_actor_fields_on_create;
use super::actors::ActorContext;
use super::base::compile_runner_filter;
use super::base::normalize_record_links;
use super::base::resolve_where_clauses;
use super::base::ObjectModel;
use super::base::RunnerSchema;
use super::files_field_sync::has_file_field_values;
use super::files_field_sync::sync_file_fields_on_create;
use super::mutation::MutationSnapshot;
use super::permissions::validate_write;
use super::position::override_position_on_records;
use super::relation_nested::resolve_relation_nested_queries_in_transaction;
use super::rls::requires_row_access;
use super::rls::validate_created_rows;
use super::snapshots::read_stored_records;
use super::snapshots::readable_stored_columns;
use super::RunnerError;

#[derive(Debug, Clone, Default)]
pub struct CreateArgs {
    pub records: Vec<Map<String, Value>>,
    pub upsert: bool,
    pub backfill_position_undefined: bool,
    pub actor: Option<ActorContext>,
}

#[derive(Debug)]
pub struct CreateManyEventSnapshots {
    pub ids: Vec<Uuid>,
    pub created_records: Vec<Value>,
    pub updated_snapshots: Vec<MutationSnapshot>,
    pub outbox: Option<crate::events::outbox::OutboxBatch>,
}

pub(crate) struct CreateManyExecution {
    pub(crate) ids: Vec<Uuid>,
    pub(crate) created_ids: Vec<Uuid>,
    pub(crate) updated_snapshots: Vec<MutationSnapshot>,
}

pub async fn create_many(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    args: &CreateArgs,
) -> Result<Vec<Uuid>, RunnerError> {
    let mut transaction = pool.begin().await.map_err(RunnerError::database)?;
    let execution =
        create_many_in_transaction(pool, &mut transaction, schema, object_name_singular, args)
            .await?;
    transaction.commit().await.map_err(RunnerError::database)?;
    Ok(execution.ids)
}

pub(crate) async fn create_many_in_transaction(
    pool: &sqlx::PgPool,
    transaction: &mut sqlx::PgConnection,
    schema: &RunnerSchema,
    object_name_singular: &str,
    args: &CreateArgs,
) -> Result<CreateManyExecution, RunnerError> {
    if args.records.len() > QUERY_MAX_RECORDS {
        return Err(RunnerError::too_many_records_to_update());
    }

    let model = schema.object(object_name_singular)?;
    crate::validation::record::validate_records_data(model, &args.records)
        .map_err(RunnerError::from)?;
    let alias = object_name_singular;
    let mut records = args.records.clone();

    for record in &mut records {
        crate::validation::record::normalize_record_data(model, record)?;
        normalize_record_links(model, record);
    }

    resolve_relation_nested_queries_in_transaction(
        pool,
        transaction,
        schema,
        object_name_singular,
        &mut records,
        args.actor.as_ref(),
    )
    .await?;

    for record in &records {
        validate_write(
            schema,
            model,
            crate::permissions::ObjectRecordsOperationType::Create,
            record,
            &[],
        )?;
    }

    for (index, record) in records.iter_mut().enumerate() {
        inject_actor_fields_on_create(model, record, args.actor.as_ref())?;
        record.insert(
            String::from("_positionFirstIndex"),
            Value::Number(index.into()),
        );
        record.insert(
            String::from("_positionLastIndex"),
            Value::Number(index.into()),
        );
    }

    override_position_on_records(
        pool,
        model,
        alias,
        &mut records,
        args.backfill_position_undefined,
    )
    .await?;

    if object_name_singular == "dashboard" {
        provision_dashboard_page_layouts(pool, model, &mut records).await?;
    }

    let validate_rls = requires_row_access(
        schema,
        object_name_singular,
        crate::permissions::ObjectRecordsOperationType::Create,
    )?;
    let recompute_access_groups = schema.requires_access_group_recompute(object_name_singular);
    let validate_rules = !schema
        .validation_rules_for_object(model.object.id)
        .is_empty();
    if recompute_access_groups {
        crate::permissions::access_group::lock_company_access_groups(transaction, schema)
            .await
            .map_err(|error| {
                RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string())
            })?;
    }
    if args.upsert {
        let mut ids = vec![None; records.len()];
        let mut pending = Vec::new();
        let mut created_ids = Vec::new();
        let mut updated_snapshots = Vec::new();

        for (index, record) in records.into_iter().enumerate() {
            if let Some((existing_id, snapshot)) = upsert_existing_record_in_transaction(
                pool,
                transaction,
                schema,
                model,
                &record,
                index,
                args.actor.as_ref(),
            )
            .await?
            {
                ids[index] = Some(existing_id);
                if let Some(snapshot) = snapshot {
                    updated_snapshots.push(snapshot);
                }
            } else {
                pending.push((index, record));
            }
        }

        if !pending.is_empty() {
            let mut records = pending
                .iter()
                .map(|(_, record)| record.clone())
                .collect::<Vec<_>>();
            if has_file_field_values(model, &records) {
                sync_file_fields_on_create(&mut *transaction, model, &mut records).await?;
            }
            let inserted = insert_records(&mut *transaction, &model.shape, &records).await?;
            if validate_rls {
                validate_created_rows(
                    &mut *transaction,
                    pool,
                    schema,
                    object_name_singular,
                    &inserted,
                )
                .await?;
            }
            if validate_rules {
                let input_index_by_record_id = pending
                    .iter()
                    .zip(&inserted)
                    .map(|((index, _), id)| (*id, *index))
                    .collect::<HashMap<_, _>>();
                crate::validation::rules::validate_written_records(
                    &mut *transaction,
                    schema,
                    model,
                    &inserted,
                    &HashMap::new(),
                    &input_index_by_record_id,
                )
                .await?;
            }
            for ((index, _), id) in pending.into_iter().zip(inserted) {
                ids[index] = Some(id);
                created_ids.push(id);
            }
        }

        let ids = ids
            .into_iter()
            .map(|id| id.ok_or_else(RunnerError::record_not_found))
            .collect::<Result<Vec<_>, _>>()?;
        if recompute_access_groups {
            crate::permissions::access_group::recompute_after_write(
                pool,
                transaction,
                schema,
                object_name_singular,
                &ids,
            )
            .await
            .map_err(|error| {
                RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string())
            })?;
        }
        return Ok(CreateManyExecution {
            ids,
            created_ids,
            updated_snapshots,
        });
    }

    if has_file_field_values(model, &records) {
        sync_file_fields_on_create(&mut *transaction, model, &mut records).await?;
    }
    let ids = insert_records(&mut *transaction, &model.shape, &records).await?;
    if validate_rls {
        validate_created_rows(&mut *transaction, pool, schema, object_name_singular, &ids).await?;
    }
    if validate_rules {
        let input_index_by_record_id = ids
            .iter()
            .enumerate()
            .map(|(index, id)| (*id, index))
            .collect::<HashMap<_, _>>();
        crate::validation::rules::validate_written_records(
            &mut *transaction,
            schema,
            model,
            &ids,
            &HashMap::new(),
            &input_index_by_record_id,
        )
        .await?;
    }
    if recompute_access_groups {
        crate::permissions::access_group::recompute_after_write(
            pool,
            transaction,
            schema,
            object_name_singular,
            &ids,
        )
        .await
        .map_err(|error| RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string()))?;
    }
    Ok(CreateManyExecution {
        created_ids: ids.clone(),
        ids,
        updated_snapshots: Vec::new(),
    })
}

async fn provision_dashboard_page_layouts(
    pool: &sqlx::PgPool,
    model: &ObjectModel,
    records: &mut [Map<String, Value>],
) -> Result<(), RunnerError> {
    if !records.iter().any(|record| {
        !record
            .get("pageLayoutId")
            .is_some_and(|value| !value.is_null())
    }) {
        return Ok(());
    }

    let workspace_id = model.object.workspace_id;
    let application_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(RunnerError::database)?
    .ok_or_else(|| {
        RunnerError::new(
            "INTERNAL_SERVER_ERROR",
            "Could not find workspace custom application",
        )
    })?;

    for record in records.iter_mut() {
        if record
            .get("pageLayoutId")
            .is_some_and(|value| !value.is_null())
        {
            continue;
        }
        let layout_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"pageLayout\" \
             (id, \"universalIdentifier\", name, type, \"objectMetadataId\", \"workspaceId\", \
              \"applicationId\", \"isSystemSideEffect\", \"isFirstTabPinned\") \
             VALUES ($1, $1, 'Dashboard Layout', $2::core.\"pageLayout_type_enum\", NULL, $3, $4, \
              false, true)",
        )
        .bind(layout_id)
        .bind("DASHBOARD")
        .bind(workspace_id)
        .bind(application_id)
        .execute(pool)
        .await
        .map_err(RunnerError::database)?;
        sqlx::query(
            "INSERT INTO core.\"pageLayoutTab\" \
             (id, \"universalIdentifier\", title, position, \"pageLayoutId\", icon, \"layoutMode\", \
              \"workspaceId\", \"applicationId\", \"isActive\", \"isSystemSideEffect\") \
             VALUES ($1, $1, 'Tab 1', 0, $2, NULL, $3::core.\"pageLayoutTab_layoutmode_enum\", $4, \
              $5, true, false)",
        )
        .bind(Uuid::new_v4())
        .bind(layout_id)
        .bind("GRID")
        .bind(workspace_id)
        .bind(application_id)
        .execute(pool)
        .await
        .map_err(RunnerError::database)?;
        record.insert(
            String::from("pageLayoutId"),
            Value::String(layout_id.to_string()),
        );
    }

    Ok(())
}

pub async fn create_many_with_snapshots(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    args: &CreateArgs,
) -> Result<Vec<Value>, RunnerError> {
    let ids = create_many(pool, schema, object_name_singular, args).await?;
    let model = schema.object(object_name_singular)?;
    let columns = readable_stored_columns(schema, model);
    let records = read_stored_records(pool, model, &columns, &ids).await?;
    ids.into_iter()
        .map(|id| {
            records
                .get(&id)
                .cloned()
                .ok_or_else(RunnerError::record_not_found)
        })
        .collect()
}

pub async fn create_many_with_event_snapshots(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    args: &CreateArgs,
) -> Result<CreateManyEventSnapshots, RunnerError> {
    let mut transaction = pool.begin().await.map_err(RunnerError::database)?;
    let execution =
        create_many_in_transaction(pool, &mut transaction, schema, object_name_singular, args)
            .await?;
    let model = schema.object(object_name_singular)?;
    let columns = readable_stored_columns(schema, model);
    let created_records = if execution.created_ids.is_empty() {
        Vec::new()
    } else {
        let records =
            read_stored_records(&mut *transaction, model, &columns, &execution.created_ids).await?;
        execution
            .created_ids
            .iter()
            .map(|id| {
                records
                    .get(id)
                    .cloned()
                    .ok_or_else(RunnerError::record_not_found)
            })
            .collect::<Result<Vec<_>, _>>()?
    };
    let outbox = event_outbox_batch(model, args, &created_records, &execution.updated_snapshots);
    if let Some(outbox) = outbox.as_ref() {
        crate::events::outbox::insert(&mut transaction, outbox)
            .await
            .map_err(RunnerError::database)?;
    }
    transaction.commit().await.map_err(RunnerError::database)?;

    Ok(CreateManyEventSnapshots {
        ids: execution.ids,
        created_records,
        updated_snapshots: execution.updated_snapshots,
        outbox,
    })
}

fn event_outbox_batch(
    model: &ObjectModel,
    args: &CreateArgs,
    created_records: &[Value],
    updated_snapshots: &[MutationSnapshot],
) -> Option<crate::events::outbox::OutboxBatch> {
    let mut batches = Vec::new();
    if !created_records.is_empty() {
        let stored = created_records
            .iter()
            .filter_map(|record| {
                let record_id = record.get("id")?.as_str()?;
                Some(serde_json::json!({
                    "recordId": record_id,
                    "after": record,
                }))
            })
            .collect::<Vec<_>>();
        batches.extend(crate::events::outbox::record_batches(
            crate::events::outbox::MutationKind::Create,
            &model.object.name_singular,
            model.object.id,
            &stored,
        ));
    }
    if !updated_snapshots.is_empty() {
        let stored = updated_snapshots
            .iter()
            .filter_map(|snapshot| {
                let record_id = snapshot.before.get("id")?.as_str()?;
                Some(serde_json::json!({
                    "recordId": record_id,
                    "before": snapshot.before,
                    "after": snapshot.after,
                }))
            })
            .collect::<Vec<_>>();
        batches.extend(crate::events::outbox::record_batches(
            crate::events::outbox::MutationKind::Update,
            &model.object.name_singular,
            model.object.id,
            &stored,
        ));
    }
    if batches.is_empty() {
        return None;
    }
    Some(crate::events::outbox::OutboxBatch::new(
        model.object.workspace_id,
        args.actor.as_ref(),
        batches,
    ))
}

pub async fn create_one_with_snapshot(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    record: Map<String, Value>,
    upsert: bool,
    backfill_position_undefined: bool,
    actor: Option<&ActorContext>,
) -> Result<Value, RunnerError> {
    create_many_with_snapshots(
        pool,
        schema,
        object_name_singular,
        &CreateArgs {
            records: vec![record],
            upsert,
            backfill_position_undefined,
            actor: actor.cloned(),
        },
    )
    .await?
    .into_iter()
    .next()
    .ok_or_else(RunnerError::record_not_found)
}

pub async fn create_one(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    record: Map<String, Value>,
    upsert: bool,
    backfill_position_undefined: bool,
    actor: Option<&ActorContext>,
) -> Result<Uuid, RunnerError> {
    let args = CreateArgs {
        records: vec![record],
        upsert,
        backfill_position_undefined,
        actor: actor.cloned(),
    };

    create_many(pool, schema, object_name_singular, &args)
        .await?
        .into_iter()
        .next()
        .ok_or_else(RunnerError::record_not_found)
}

async fn insert_records<'e, E>(
    executor: E,
    shape: &TableShape,
    records: &[Map<String, Value>],
) -> Result<Vec<Uuid>, RunnerError>
where
    E: Executor<'e, Database = sqlx::Postgres>,
{
    let rows = build_insert_rows(shape, records).map_err(RunnerError::from_repository)?;
    let execution = build_insert_execution(shape, &rows, &["id".to_string()], false)
        .map_err(RunnerError::from_repository)?;
    let compiled = compile_named_parameters(&execution.sql, &rows.parameters)
        .map_err(|error| RunnerError::new(error.code(), error.message()))?;

    if compiled.values.len() != execution.columns.len() {
        return Err(RunnerError::invalid_parameter());
    }

    let mut query = sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(compiled.text.to_owned()));

    for (column_name, value) in execution.columns.iter().zip(compiled.values.iter()) {
        query = bind_insert_value(query, shape, column_name, value)?;
    }

    query
        .fetch_all(executor)
        .await
        .map_err(RunnerError::database)
}

fn bind_insert_value<'q>(
    query: sqlx::query::QueryScalar<'q, sqlx::Postgres, Uuid, sqlx::postgres::PgArguments>,
    shape: &TableShape,
    column_name: &str,
    value: &'q Value,
) -> Result<
    sqlx::query::QueryScalar<'q, sqlx::Postgres, Uuid, sqlx::postgres::PgArguments>,
    RunnerError,
> {
    let column = shape.column(column_name);
    let field_type = column
        .map(|column| column.field_metadata_type)
        .unwrap_or(FieldMetadataType::Text);

    if matches!(
        field_type,
        FieldMetadataType::Uuid | FieldMetadataType::Relation | FieldMetadataType::MorphRelation
    ) || column_name.ends_with("WorkspaceMemberId")
    {
        if let Some(text) = value.as_str() {
            let parsed = Uuid::parse_str(text).map_err(|_| RunnerError::invalid_parameter())?;
            return Ok(query.bind(parsed));
        }
    }

    if matches!(
        field_type,
        FieldMetadataType::RawJson | FieldMetadataType::Files
    ) {
        if column.is_some_and(|column| column.composite_parent_field_name.is_some()) {
            return Ok(query.bind(value));
        }

        return Ok(query.bind(super::base::raw_json_text(value)));
    }

    match value {
        Value::Null => Ok(query.bind(Option::<String>::None)),
        Value::Bool(value) => Ok(query.bind(*value)),
        Value::Number(value) => {
            if let Some(value) = value.as_i64() {
                Ok(query.bind(value))
            } else if let Some(value) = value.as_u64() {
                Ok(query.bind(i64::try_from(value).map_err(|_| RunnerError::invalid_parameter())?))
            } else {
                Ok(query.bind(value.as_f64().unwrap_or_default()))
            }
        }
        Value::String(value) => Ok(query.bind(value.as_str())),
        Value::Array(items) => {
            let items = items
                .iter()
                .map(|item| item.as_str().unwrap_or_default().to_string())
                .collect::<Vec<_>>();
            Ok(query.bind(items))
        }
        Value::Object(_) => Ok(query.bind(value.to_string())),
    }
}

async fn upsert_existing_record_in_transaction(
    pool: &sqlx::PgPool,
    transaction: &mut sqlx::PgConnection,
    schema: &RunnerSchema,
    model: &ObjectModel,
    record: &Map<String, Value>,
    input_index: usize,
    actor: Option<&ActorContext>,
) -> Result<Option<(Uuid, Option<MutationSnapshot>)>, RunnerError> {
    let alias = model.object.name_singular.as_str();
    let unique_filters = unique_record_filters(model, record)?;

    if unique_filters.is_empty() {
        return Ok(None);
    }

    let mut filter = Map::new();

    if unique_filters.len() == 1 {
        filter = unique_filters
            .into_iter()
            .next()
            .expect("one unique filter");
    } else {
        filter.insert(
            String::from("or"),
            Value::Array(unique_filters.into_iter().map(Value::Object).collect()),
        );
    }

    let mut suffixes = Suffixes::new();
    let filter_value = Value::Object(filter.clone());
    let compiled_filter = compile_runner_filter(
        schema,
        model.object.name_singular.as_str(),
        Some(&filter_value),
        &mut suffixes,
    )?;
    let Some(compiled_filter) = compiled_filter else {
        return Ok(None);
    };
    let mut parameter_map = serde_json::Map::new();
    parameter_map.extend(compiled_filter.params);
    let where_expression = resolve_where_clauses(
        schema,
        model.object.name_singular.as_str(),
        alias,
        &compiled_filter.clauses,
    )?;
    let mut predicates = vec![where_expression];

    if model.shape.has_deleted_at_column {
        predicates.push(format!(
            "{}.{} IS NULL",
            quote_identifier(alias)?,
            quote_identifier("deletedAt")?
        ));
    }

    let sql = format!(
        "SELECT {}.{} AS {} FROM {}.{} AS {} WHERE {} LIMIT 2",
        quote_identifier(alias)?,
        quote_identifier("id")?,
        quote_identifier(&build_column_result_alias(alias, "id"))?,
        quote_identifier(&model.shape.schema_name)?,
        quote_identifier(&model.shape.table_name)?,
        quote_identifier(alias)?,
        predicates.join(" AND ")
    );
    let compiled_sql = compile_named_parameters(&sql, &parameter_map)
        .map_err(|error| RunnerError::new(error.code(), error.message()))?;
    let mut query =
        sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(compiled_sql.text.to_owned()));

    for value in &compiled_sql.values {
        query = bind_scalar_value(query, value)?;
    }

    let existing = query
        .fetch_all(&mut *transaction)
        .await
        .map_err(RunnerError::database)?;

    if existing.len() > 1 {
        return Err(RunnerError::new(
            "UPSERT_MULTIPLE_MATCHING_RECORDS_CONFLICT",
            "Multiple existing records match the upsert criteria",
        ));
    }

    let Some(existing_id) = existing.into_iter().next() else {
        return Ok(None);
    };

    let mut update_data = record.clone();

    if model.shape.has_deleted_at_column {
        update_data.insert(String::from("deletedAt"), Value::Null);
    }

    update_data.remove("createdBy");
    update_data.remove("updatedBy");
    let snapshots = super::mutation::run_mutation_in_transaction_quiet(
        pool,
        transaction,
        schema,
        model.object.name_singular.as_str(),
        super::mutation::FilteredMutationKind::Update,
        Some(value_object_for_id(existing_id)),
        Some(Value::Object(update_data)),
        actor,
        false,
        vec![String::from("id")],
        true,
        Some(input_index),
    )
    .await?
    .snapshots;

    Ok(Some((existing_id, snapshots.into_iter().next())))
}

fn bind_scalar_value<'q>(
    query: sqlx::query::QueryScalar<'q, sqlx::Postgres, Uuid, sqlx::postgres::PgArguments>,
    value: &'q Value,
) -> Result<
    sqlx::query::QueryScalar<'q, sqlx::Postgres, Uuid, sqlx::postgres::PgArguments>,
    RunnerError,
> {
    match value {
        Value::Null => Ok(query.bind(Option::<String>::None)),
        Value::Bool(value) => Ok(query.bind(*value)),
        Value::Number(value) => {
            if let Some(value) = value.as_i64() {
                Ok(query.bind(value))
            } else if let Some(value) = value.as_u64() {
                Ok(query.bind(i64::try_from(value).map_err(|_| RunnerError::invalid_parameter())?))
            } else {
                Ok(query.bind(value.as_f64().unwrap_or_default()))
            }
        }
        Value::String(value) => Ok(query.bind(value.as_str())),
        Value::Array(items) => Ok(query.bind(
            items
                .iter()
                .map(|item| item.as_str().unwrap_or_default().to_string())
                .collect::<Vec<_>>(),
        )),
        Value::Object(_) => Ok(query.bind(value.to_string())),
    }
}

fn unique_record_filters(
    model: &ObjectModel,
    record: &Map<String, Value>,
) -> Result<Vec<Map<String, Value>>, RunnerError> {
    let mut filters = Vec::new();

    for group in &model.unique_field_groups {
        let mut filter = Map::new();
        let mut complete = true;

        for unique_field in group {
            let value = if let Some(sub_field_name) = &unique_field.sub_field_name {
                record
                    .get(&unique_field.field_name)
                    .and_then(Value::as_object)
                    .and_then(|object| object.get(sub_field_name))
            } else {
                record.get(&unique_field.field_name)
            };

            let Some(value) = value else {
                complete = false;
                break;
            };

            if value.is_null() {
                complete = false;
                break;
            }

            let operator_value = if unique_field.sub_field_name.is_some() {
                let mut sub_object = Map::new();
                let mut operator = Map::new();
                operator.insert(String::from("eq"), value.clone());
                sub_object.insert(
                    unique_field
                        .sub_field_name
                        .clone()
                        .expect("sub field checked"),
                    Value::Object(operator),
                );
                Value::Object(sub_object)
            } else {
                let mut operator = Map::new();
                operator.insert(String::from("eq"), value.clone());
                Value::Object(operator)
            };
            filter.insert(unique_field.field_name.clone(), operator_value);
        }

        if complete {
            filters.push(filter);
        }
    }

    Ok(filters)
}

fn value_object_for_id(id: Uuid) -> Value {
    let mut filter = Map::new();
    let mut operator = Map::new();
    operator.insert(String::from("eq"), Value::String(id.to_string()));
    filter.insert(String::from("id"), Value::Object(operator));
    Value::Object(filter)
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::query::runner::find_many;
    use crate::query::runner::find_one;
    use crate::query::runner::find_one::FindOneArgs;
    use crate::query::runner::run_mutation_one;
    use crate::query::runner::test_support;
    use crate::query::runner::FilteredMutationKind;
    use serde_json::json;
    use sqlx::Row;

    #[tokio::test]
    async fn eventful_create_and_mutation_snapshots_capture_stored_before_and_after_values() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded snapshot workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let actor = ActorContext::manual(
            Some(Uuid::nil().to_string()),
            Some(String::from("Ada Lovelace")),
        );
        let created = create_many_with_snapshots(
            &seeded.state.core_pool,
            &schema,
            "person",
            &CreateArgs {
                records: vec![test_support::record(
                    r#"{"name": {"firstName": "Ada", "lastName": "Lovelace"}, "jobTitle": "Engineer"}"#,
                )],
                upsert: false,
                backfill_position_undefined: true,
                actor: Some(actor.clone()),
            },
        )
        .await
        .expect("created snapshot")
        .into_iter()
        .next()
        .expect("created record");
        let id = created["id"].as_str().expect("created id").to_string();
        assert_eq!(created["name"]["firstName"], json!("Ada"));
        assert_eq!(created["jobTitle"], json!("Engineer"));

        let updated = super::super::mutation::run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            super::super::FilteredMutationKind::Update,
            Some(value_object_for_id(uuid::Uuid::parse_str(&id).expect("id"))),
            Some(json!({"jobTitle": "Chief Engineer"})),
            Some(&actor),
            false,
            Vec::new(),
        )
        .await
        .expect("updated snapshot");
        assert_eq!(updated.before["jobTitle"], json!("Engineer"));
        assert_eq!(
            updated.after.as_ref().expect("after")["jobTitle"],
            json!("Chief Engineer")
        );
        let properties =
            crate::events::record_mutation_properties(&updated.before, updated.after.as_ref())
                .expect("update properties");
        assert_eq!(
            properties["updatedFields"],
            json!(["jobTitle", "updatedBy"])
        );

        let no_op = super::super::mutation::run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            super::super::FilteredMutationKind::Update,
            Some(value_object_for_id(uuid::Uuid::parse_str(&id).expect("id"))),
            Some(json!({"jobTitle": "Chief Engineer"})),
            Some(&actor),
            false,
            Vec::new(),
        )
        .await
        .expect("no-op snapshot");
        assert!(
            crate::events::record_mutation_properties(&no_op.before, no_op.after.as_ref())
                .is_none()
        );

        let deleted = super::super::mutation::run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            super::super::FilteredMutationKind::SoftDelete,
            Some(value_object_for_id(uuid::Uuid::parse_str(&id).expect("id"))),
            None,
            Some(&actor),
            false,
            Vec::new(),
        )
        .await
        .expect("deleted snapshot");
        assert!(deleted.before["deletedAt"].is_null());
        assert!(deleted.after.as_ref().expect("after")["deletedAt"].is_string());
        let properties =
            crate::events::record_mutation_properties(&deleted.before, deleted.after.as_ref())
                .expect("delete properties");
        assert_eq!(properties["updatedFields"], json!(["deletedAt"]));

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn create_update_delete_restore_and_upsert_follow_the_upstream_contracts() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded mutation workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let member_id = Uuid::nil().to_string();
        let actor =
            ActorContext::manual(Some(member_id.clone()), Some(String::from("Ada Lovelace")));

        let person_id = create_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(
                r#"{"name": {"firstName": "Ada", "lastName": "Lovelace"}, "jobTitle": "Engineer"}"#,
            ),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect("create person");

        let record = find_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": person_id.to_string()}})),
                selected_field_names: vec![
                    String::from("id"),
                    String::from("name"),
                    String::from("jobTitle"),
                    String::from("createdBy"),
                    String::from("updatedBy"),
                    String::from("position"),
                ],
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("find created person")
        .expect("created person exists");

        assert_eq!(record["jobTitle"], json!("Engineer"));
        assert_eq!(record["createdBy"]["source"], json!("MANUAL"));
        assert_eq!(record["createdBy"]["name"], json!("Ada Lovelace"));
        assert_eq!(record["createdBy"]["workspaceMemberId"], json!(member_id));
        assert_eq!(record["updatedBy"]["source"], json!("MANUAL"));
        assert!(record["position"].is_number());

        let updated = run_mutation_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Update,
            Some(value_object_for_id(person_id)),
            Some(json!({"jobTitle": "Chief Engineer"})),
            Some(&actor),
            false,
            vec![String::from("jobTitle")],
        )
        .await
        .expect("update person");
        assert!(updated.is_object());

        let updated_record = find_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": person_id.to_string()}})),
                selected_field_names: vec![String::from("jobTitle"), String::from("updatedBy")],
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("find updated person")
        .expect("updated person exists");
        assert_eq!(updated_record["jobTitle"], json!("Chief Engineer"));

        run_mutation_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::SoftDelete,
            Some(value_object_for_id(person_id)),
            None,
            Some(&actor),
            false,
            vec![String::from("deletedAt")],
        )
        .await
        .expect("soft delete person");

        let deleted = find_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": person_id.to_string()}})),
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("find soft deleted person excludes trashed rows");
        assert!(deleted.is_none());

        let trashed = find_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": person_id.to_string()}})),
                with_deleted: true,
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("find trashed person")
        .expect("trashed person exists");
        assert!(trashed["deletedAt"].is_string());

        run_mutation_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Restore,
            Some(value_object_for_id(person_id)),
            None,
            Some(&actor),
            true,
            vec![String::from("id")],
        )
        .await
        .expect("restore person");

        let restored = find_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": person_id.to_string()}})),
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("find restored person")
        .expect("restored person exists");
        assert_eq!(restored["jobTitle"], json!("Chief Engineer"));

        run_mutation_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Destroy,
            Some(value_object_for_id(person_id)),
            None,
            Some(&actor),
            true,
            vec![String::from("id")],
        )
        .await
        .expect("destroy person");

        let destroyed = find_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": person_id.to_string()}})),
                with_deleted: true,
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("find destroyed person");
        assert!(destroyed.is_none());

        let company_data = test_support::record(
            r#"{"name": "Upsert Inc", "domainName": {"primaryLinkUrl": "https://upsert.inc"}}"#,
        );
        let first_id = create_one(
            &seeded.state.core_pool,
            &schema,
            "company",
            company_data.clone(),
            true,
            false,
            Some(&actor),
        )
        .await
        .expect("upsert insert");
        let second_id = create_one(
            &seeded.state.core_pool,
            &schema,
            "company",
            company_data,
            true,
            false,
            Some(&actor),
        )
        .await
        .expect("upsert update");

        assert_eq!(first_id, second_id);

        let companies = find_many::find_many(
            &seeded.state.core_pool,
            &schema,
            "company",
            &find_many::FindManyArgs {
                filter: Some(json!({"name": {"eq": "Upsert Inc"}})),
                ..Default::default()
            },
            true,
            &[],
        )
        .await
        .expect("find upserted company");
        assert_eq!(companies.total_count, Some(1));

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn an_api_key_actor_persists_the_api_source_and_the_key_name() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded api key workspace");
        let schema = test_support::runner_schema(&seeded).await;

        let api_key_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"apiKey\" (id, name, \"expiresAt\", \"workspaceId\") \
             VALUES ($1, $2, now() + interval '1 hour', $3)",
        )
        .bind(api_key_id)
        .bind("Integration Key")
        .bind(seeded.workspace_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting the api key row");

        let mut auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::ApiKey,
            user_id: None,
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: Some(api_key_id),
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        auth.api_key_name = crate::auth::api_keys::validate_api_key_for_auth(
            &seeded.state,
            auth.workspace_id,
            auth.api_key_id,
        )
        .await
        .expect("validating the api key through the auth path");
        assert_eq!(auth.api_key_name.as_deref(), Some("Integration Key"));
        let actor = ActorContext::from_auth(&auth);

        let person_id = create_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(
                r#"{"name": {"firstName": "Key", "lastName": "Runner"}, "jobTitle": "Robot"}"#,
            ),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect("create person");

        let record = find_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": person_id.to_string()}})),
                selected_field_names: vec![String::from("createdBy")],
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("find created person")
        .expect("created person exists");

        assert_eq!(record["createdBy"]["source"], json!("API"));
        assert_eq!(record["createdBy"]["name"], json!("Integration Key"));
        assert_eq!(record["createdBy"]["workspaceMemberId"], json!(null));

        let updated = run_mutation_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Update,
            Some(value_object_for_id(person_id)),
            Some(json!({"jobTitle": "Senior Robot"})),
            Some(&actor),
            false,
            vec![String::from("jobTitle")],
        )
        .await
        .expect("update person");
        assert!(updated.is_object());

        let updated_record = find_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": person_id.to_string()}})),
                selected_field_names: vec![String::from("updatedBy")],
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("find updated person")
        .expect("updated person exists");

        assert_eq!(updated_record["updatedBy"]["source"], json!("API"));
        assert_eq!(
            updated_record["updatedBy"]["name"],
            json!("Integration Key")
        );
        assert_eq!(
            updated_record["updatedBy"]["workspaceMemberId"],
            json!(null)
        );

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn validation_rules_reject_create_and_update_writes_with_snapshot_details() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded validation-rule workspace");
        let maps = crate::metadata::flat::load_workspace_flat_maps(
            &seeded.state.core_pool,
            seeded.workspace_id,
        )
        .await
        .expect("load validation-rule metadata");
        let person = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .find(|object| object.name_singular == "person")
            .expect("person metadata");
        let job_title = maps
            .field_metadata_maps
            .by_universal_identifier
            .values()
            .find(|field| field.object_metadata_id == person.id && field.name == "jobTitle")
            .expect("jobTitle metadata");
        let blocked_rule_id = Uuid::new_v4();
        let no_change_rule_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"validationRule\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \
              \"objectMetadataId\", \"errorFieldMetadataId\", name, expression, bindings, \
              message, \"isActive\") \
             VALUES ($1, $2, $3, $4, $5, $6, 'Blocked title', \
                     'jobTitle != \"Blocked\"', $7, 'Job title must be approved', true)",
        )
        .bind(blocked_rule_id)
        .bind(Uuid::new_v4())
        .bind(person.application_id)
        .bind(seeded.workspace_id)
        .bind(person.id)
        .bind(job_title.id)
        .bind(json!({ "jobTitle": job_title.universal_identifier }))
        .execute(&seeded.state.core_pool)
        .await
        .expect("insert blocked-title validation rule");

        let mut schema = test_support::runner_schema(&seeded).await;
        assert_eq!(schema.validation_rules_for_object(person.id).len(), 1);
        let blocked_records = vec![
            test_support::record(
                r#"{"name":{"firstName":"Rule","lastName":"First"},"jobTitle":"Approved"}"#,
            ),
            test_support::record(
                r#"{"name":{"firstName":"Rule","lastName":"Second"},"jobTitle":"Blocked"}"#,
            ),
        ];
        let create_error = create_many(
            &seeded.state.core_pool,
            &schema,
            "person",
            &CreateArgs {
                records: blocked_records,
                backfill_position_undefined: true,
                ..Default::default()
            },
        )
        .await
        .expect_err("blocked validation rule must roll back the batch");

        assert_eq!(create_error.code(), "VALIDATION_RULE_VIOLATION");
        assert_eq!(create_error.message(), "Job title must be approved");
        assert_eq!(
            create_error.user_friendly_message(),
            Some("Job title must be approved")
        );
        let create_violations = create_error
            .extensions()
            .and_then(|extensions| extensions.get("validationRuleViolations"))
            .and_then(Value::as_array)
            .expect("create rule violations");
        assert_eq!(create_violations.len(), 1);
        assert_eq!(create_violations[0]["ruleId"], json!(blocked_rule_id));
        assert_eq!(create_violations[0]["fieldMetadataId"], json!(job_title.id));
        assert_eq!(create_violations[0]["inputIndex"], json!(1));

        let valid_record = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(
                r#"{"name":{"firstName":"Rule","lastName":"Update"},"jobTitle":"Approved"}"#,
            ),
            false,
            true,
            None,
        )
        .await
        .expect("valid rule-bound record");
        let record_id =
            Uuid::parse_str(valid_record["id"].as_str().expect("record id")).expect("record uuid");

        sqlx::query(
            "INSERT INTO core.\"validationRule\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \
              \"objectMetadataId\", \"errorFieldMetadataId\", name, expression, bindings, \
              message, \"isActive\") \
             VALUES ($1, $2, $3, $4, $5, $6, 'No unchanged title', \
                     'previous.jobTitle != jobTitle', $7, 'Change the job title', true)"
        )
        .bind(no_change_rule_id)
        .bind(Uuid::new_v4())
        .bind(person.application_id)
        .bind(seeded.workspace_id)
        .bind(person.id)
        .bind(job_title.id)
        .bind(json!({ "previous.jobTitle": job_title.universal_identifier, "jobTitle": job_title.universal_identifier }))
        .execute(&seeded.state.core_pool)
        .await
        .expect("insert previous-value validation rule");

        schema = test_support::runner_schema(&seeded).await;
        let update_error = super::super::mutation::run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Update,
            Some(value_object_for_id(record_id)),
            Some(json!({ "jobTitle": "Approved" })),
            None,
            false,
            Vec::new(),
        )
        .await
        .expect_err("previous-value rule must reject an unchanged update");
        assert_eq!(update_error.code(), "VALIDATION_RULE_VIOLATION");
        assert_eq!(update_error.message(), "Change the job title");
        let update_violations = update_error
            .extensions()
            .and_then(|extensions| extensions.get("validationRuleViolations"))
            .and_then(Value::as_array)
            .expect("update rule violations");
        assert_eq!(update_violations.len(), 1);
        assert_eq!(update_violations[0]["ruleId"], json!(no_change_rule_id));
        assert_eq!(
            update_violations[0]["recordId"],
            json!(record_id.to_string())
        );
        assert!(update_violations[0]["inputIndex"].is_null());

        let nested_company_name = format!("NestedRule{}", Uuid::new_v4().simple());
        let nested_error = super::super::mutation::run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Update,
            Some(value_object_for_id(record_id)),
            Some(json!({
                "jobTitle": "Blocked",
                "company": { "create": { "name": nested_company_name } }
            })),
            None,
            false,
            Vec::new(),
        )
        .await
        .expect_err("custom rule must roll back nested relation creation");
        assert_eq!(nested_error.code(), "VALIDATION_RULE_VIOLATION");
        let nested_companies = find_many::find_many(
            &seeded.state.core_pool,
            &schema,
            "company",
            &find_many::FindManyArgs {
                filter: Some(json!({ "name": { "eq": nested_company_name } })),
                selected_field_names: vec![String::from("id")],
                ..Default::default()
            },
            true,
            &[],
        )
        .await
        .expect("read nested test company");
        assert_eq!(nested_companies.total_count, Some(0));

        let person_model = schema.object("person").expect("person model");
        let persisted = crate::query::runner::snapshots::read_stored_records(
            &seeded.state.core_pool,
            person_model,
            &person_model.shape.columns,
            &[record_id],
        )
        .await
        .expect("load unchanged stored record");
        assert_eq!(persisted[&record_id]["jobTitle"], json!("Approved"));

        run_mutation_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Destroy,
            Some(value_object_for_id(record_id)),
            None,
            None,
            true,
            vec![String::from("id")],
        )
        .await
        .expect("destroy test-created validation record");
        sqlx::query("DELETE FROM core.\"validationRule\" WHERE id = ANY($1::uuid[])")
            .bind(vec![blocked_rule_id, no_change_rule_id])
            .execute(&seeded.state.core_pool)
            .await
            .expect("delete test-created validation rules");
        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn validation_rule_failure_rolls_back_an_existing_upsert() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded validation upsert workspace");
        let maps = crate::metadata::flat::load_workspace_flat_maps(
            &seeded.state.core_pool,
            seeded.workspace_id,
        )
        .await
        .expect("load validation upsert metadata");
        let company = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .find(|object| object.name_singular == "company")
            .expect("company metadata");
        let name_field = maps
            .field_metadata_maps
            .by_universal_identifier
            .values()
            .find(|field| field.object_metadata_id == company.id && field.name == "name")
            .expect("company name metadata");
        let rule_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"validationRule\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \
              \"objectMetadataId\", \"errorFieldMetadataId\", name, expression, bindings, \
              message, \"isActive\") \
             VALUES ($1, $2, $3, $4, $5, $6, 'Block company name', \
                     'name != ''Block upsert''', $7, 'Company name is blocked', true)",
        )
        .bind(rule_id)
        .bind(Uuid::new_v4())
        .bind(company.application_id)
        .bind(seeded.workspace_id)
        .bind(company.id)
        .bind(name_field.id)
        .bind(json!({ "name": name_field.universal_identifier }))
        .execute(&seeded.state.core_pool)
        .await
        .expect("insert upsert validation rule");

        let schema = test_support::runner_schema(&seeded).await;
        let domain = format!("https://{}.example.com", Uuid::new_v4().simple());
        let existing_id = create_one(
            &seeded.state.core_pool,
            &schema,
            "company",
            test_support::record(&format!(
                r#"{{"name":"Allowed upsert","domainName":{{"primaryLinkUrl":"{domain}"}}}}"#
            )),
            false,
            true,
            None,
        )
        .await
        .expect("create upsert target");

        let error = create_many(
            &seeded.state.core_pool,
            &schema,
            "company",
            &CreateArgs {
                records: vec![test_support::record(&format!(
                    r#"{{"name":"Block upsert","domainName":{{"primaryLinkUrl":"{domain}"}}}}"#
                ))],
                upsert: true,
                backfill_position_undefined: true,
                ..Default::default()
            },
        )
        .await
        .expect_err("upsert validation rule must reject and roll back");
        assert_eq!(error.code(), "VALIDATION_RULE_VIOLATION");
        let violations = error
            .extensions()
            .and_then(|extensions| extensions.get("validationRuleViolations"))
            .and_then(Value::as_array)
            .expect("upsert validation violations");
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0]["ruleId"], json!(rule_id));
        assert_eq!(violations[0]["inputIndex"], json!(0));

        let company_model = schema.object("company").expect("company model");
        let stored = crate::query::runner::snapshots::read_stored_records(
            &seeded.state.core_pool,
            company_model,
            &company_model.shape.columns,
            &[existing_id],
        )
        .await
        .expect("read unchanged upsert target");
        assert_eq!(stored[&existing_id]["name"], json!("Allowed upsert"));

        run_mutation_one(
            &seeded.state.core_pool,
            &schema,
            "company",
            FilteredMutationKind::Destroy,
            Some(value_object_for_id(existing_id)),
            None,
            None,
            true,
            vec![String::from("id")],
        )
        .await
        .expect("destroy test-created upsert target");
        sqlx::query("DELETE FROM core.\"validationRule\" WHERE id = $1")
            .bind(rule_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("delete test-created upsert rule");
        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn validation_rules_read_a_soft_deleted_relation_target_as_null() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded soft-deleted relation workspace");
        let maps = crate::metadata::flat::load_workspace_flat_maps(
            &seeded.state.core_pool,
            seeded.workspace_id,
        )
        .await
        .expect("load soft-deleted relation metadata");
        let person = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .find(|object| object.name_singular == "person")
            .expect("person metadata");
        let company_field = maps
            .field_metadata_maps
            .by_universal_identifier
            .values()
            .find(|field| field.object_metadata_id == person.id && field.name == "company")
            .expect("person company relation metadata");
        let rule_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"validationRule\" \
             (id, \"universalIdentifier\", \"applicationId\", \"workspaceId\", \
              \"objectMetadataId\", \"errorFieldMetadataId\", name, expression, bindings, \
              message, \"isActive\") \
             VALUES ($1, $2, $3, $4, $5, $6, 'Company must be live', \
                     'isDefined(company) && isDefined(company.name)', $7, \
                     'The company is no longer available', true)",
        )
        .bind(rule_id)
        .bind(Uuid::new_v4())
        .bind(person.application_id)
        .bind(seeded.workspace_id)
        .bind(person.id)
        .bind(company_field.id)
        .bind(json!({ "company": company_field.universal_identifier }))
        .execute(&seeded.state.core_pool)
        .await
        .expect("insert relation validation rule");

        let schema = test_support::runner_schema(&seeded).await;
        assert_eq!(
            schema.validation_rules_for_object(person.id).len(),
            1,
            "the relation rule must be attached to the person object"
        );
        assert!(
            schema
                .object("company")
                .expect("company model")
                .shape
                .has_deleted_at_column,
            "company must be soft-deletable for this rule to mean anything"
        );
        let company_name = format!("Live Relation {}", Uuid::new_v4().simple());
        let company_id = create_one(
            &seeded.state.core_pool,
            &schema,
            "company",
            test_support::record(&json!({ "name": company_name }).to_string()),
            false,
            true,
            None,
        )
        .await
        .expect("create relation target");

        let live_record = json!({
            "name": { "firstName": "Live", "lastName": "Relation" },
            "companyId": company_id.to_string(),
        });
        let live_person = create_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&live_record.to_string()),
            false,
            true,
            None,
        )
        .await
        .expect("person with a live company passes the rule");

        let soft_delete = sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE \"{}\".\"company\" SET \"deletedAt\" = now() WHERE id = $1",
            seeded.schema_name
        )))
        .bind(company_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("soft delete the relation target");
        assert_eq!(soft_delete.rows_affected(), 1);

        let company_model = schema.object("company").expect("company model");
        let mut connection = seeded
            .state
            .core_pool
            .acquire()
            .await
            .expect("soft deleted company connection");
        let stored = read_stored_records(
            &mut *connection,
            company_model,
            &company_model.shape.columns,
            &[company_id],
        )
        .await
        .expect("read the soft deleted company row");
        let stored_company = stored
            .get(&company_id)
            .expect("soft deleted company row is still stored");
        assert!(
            !stored_company["deletedAt"].is_null(),
            "raw snapshot of the deleted target: {stored_company}"
        );
        drop(connection);

        let dead_record = json!({
            "name": { "firstName": "Dead", "lastName": "Relation" },
            "companyId": company_id.to_string(),
        });
        let error = create_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&dead_record.to_string()),
            false,
            true,
            None,
        )
        .await
        .expect_err("a soft deleted target must read as an undefined relation");
        assert_eq!(error.code(), "VALIDATION_RULE_VIOLATION");
        assert_eq!(error.message(), "The company is no longer available");
        let violations = error
            .extensions()
            .and_then(|extensions| extensions.get("validationRuleViolations"))
            .and_then(Value::as_array)
            .expect("relation rule violations");
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0]["ruleId"], json!(rule_id));

        let people = find_many::find_many(
            &seeded.state.core_pool,
            &schema,
            "person",
            &find_many::FindManyArgs {
                filter: Some(json!({ "companyId": { "eq": company_id.to_string() } })),
                selected_field_names: vec![String::from("id")],
                ..Default::default()
            },
            true,
            &[],
        )
        .await
        .expect("read people linked to the deleted company");
        assert_eq!(people.total_count, Some(1));
        assert_eq!(people.records[0]["id"], json!(live_person.to_string()));

        run_mutation_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Destroy,
            Some(value_object_for_id(live_person)),
            None,
            None,
            true,
            vec![String::from("id")],
        )
        .await
        .expect("destroy test-created person");
        run_mutation_one(
            &seeded.state.core_pool,
            &schema,
            "company",
            FilteredMutationKind::Destroy,
            Some(value_object_for_id(company_id)),
            None,
            None,
            true,
            vec![String::from("id")],
        )
        .await
        .expect("destroy test-created company");
        sqlx::query("DELETE FROM core.\"validationRule\" WHERE id = $1")
            .bind(rule_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("delete test-created relation rule");
        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn creating_a_dashboard_provisions_the_upstream_layout_and_tab() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded dashboard layout workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let pool = &seeded.state.core_pool;

        let custom_application_id = sqlx::query_scalar::<_, Uuid>(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(pool)
        .await
        .expect("workspace custom application");
        let layouts_before = layout_count(pool).await;

        let created = create_many_with_snapshots(
            pool,
            &schema,
            "dashboard",
            &CreateArgs {
                records: vec![test_support::record(r#"{"title": "Revenue"}"#)],
                backfill_position_undefined: true,
                ..Default::default()
            },
        )
        .await
        .expect("created dashboard")
        .into_iter()
        .next()
        .expect("created dashboard record");
        let layout_id = Uuid::parse_str(
            created["pageLayoutId"]
                .as_str()
                .expect("provisioned pageLayoutId on the stored record"),
        )
        .expect("layout uuid");

        let layout_row = sqlx::query(
            "SELECT name, type::text AS type, \"objectMetadataId\", \"isFirstTabPinned\", \
             \"applicationId\", \
             \"universalIdentifier\", \"workspaceId\" \
             FROM core.\"pageLayout\" WHERE id = $1",
        )
        .bind(layout_id)
        .fetch_one(pool)
        .await
        .expect("provisioned layout row");
        assert_eq!(
            layout_row
                .try_get::<String, _>("name")
                .expect("layout name"),
            String::from("Dashboard Layout")
        );
        assert_eq!(
            layout_row
                .try_get::<String, _>("type")
                .expect("layout type"),
            String::from("DASHBOARD")
        );
        assert!(layout_row
            .try_get::<Option<Uuid>, _>("objectMetadataId")
            .expect("layout object")
            .is_none());
        assert!(layout_row
            .try_get::<bool, _>("isFirstTabPinned")
            .expect("layout pinned"));
        assert_eq!(
            layout_row
                .try_get::<Uuid, _>("applicationId")
                .expect("layout application"),
            custom_application_id
        );
        assert_eq!(
            layout_row
                .try_get::<Uuid, _>("universalIdentifier")
                .expect("layout universal identifier"),
            layout_id
        );
        assert_eq!(
            layout_row
                .try_get::<Uuid, _>("workspaceId")
                .expect("layout workspace"),
            seeded.workspace_id
        );

        let tab_rows = sqlx::query(
            "SELECT title, position, \"layoutMode\"::text AS \"layoutMode\", \"isActive\", \
             \"applicationId\" \
             FROM core.\"pageLayoutTab\" WHERE \"pageLayoutId\" = $1",
        )
        .bind(layout_id)
        .fetch_all(pool)
        .await
        .expect("provisioned tabs");
        assert_eq!(tab_rows.len(), 1);
        assert_eq!(
            tab_rows[0]
                .try_get::<String, _>("title")
                .expect("tab title"),
            String::from("Tab 1")
        );
        assert_eq!(
            tab_rows[0]
                .try_get::<f64, _>("position")
                .expect("tab position"),
            0.0
        );
        assert_eq!(
            tab_rows[0]
                .try_get::<String, _>("layoutMode")
                .expect("tab layout mode"),
            String::from("GRID")
        );
        assert!(tab_rows[0]
            .try_get::<bool, _>("isActive")
            .expect("tab active"));
        assert_eq!(
            tab_rows[0]
                .try_get::<Uuid, _>("applicationId")
                .expect("tab application"),
            custom_application_id
        );
        assert_eq!(layout_count(pool).await, layouts_before + 1);

        let supplied = create_many_with_snapshots(
            pool,
            &schema,
            "dashboard",
            &CreateArgs {
                records: vec![test_support::record(&format!(
                    r#"{{"title": "Pipeline", "pageLayoutId": "{layout_id}"}}"#
                ))],
                backfill_position_undefined: true,
                ..Default::default()
            },
        )
        .await
        .expect("created dashboard with an explicit layout")
        .into_iter()
        .next()
        .expect("explicit dashboard record");
        assert_eq!(supplied["pageLayoutId"], json!(layout_id.to_string()));
        assert_eq!(
            layout_count(pool).await,
            layouts_before + 1,
            "an explicit pageLayoutId must not provision another layout"
        );

        let person = create_many_with_snapshots(
            pool,
            &schema,
            "person",
            &CreateArgs {
                records: vec![test_support::record(
                    r#"{"name": {"firstName": "Ada", "lastName": "Lovelace"}}"#,
                )],
                backfill_position_undefined: true,
                ..Default::default()
            },
        )
        .await
        .expect("created person")
        .into_iter()
        .next()
        .expect("person record");
        assert!(
            person.get("pageLayoutId").is_none_or(Value::is_null),
            "only the dashboard object provisions a layout"
        );
        assert_eq!(layout_count(pool).await, layouts_before + 1);

        let batch = create_many_with_snapshots(
            pool,
            &schema,
            "dashboard",
            &CreateArgs {
                records: vec![
                    test_support::record(r#"{"title": "Ops"}"#),
                    test_support::record(r#"{"title": "Finance"}"#),
                ],
                backfill_position_undefined: true,
                ..Default::default()
            },
        )
        .await
        .expect("created dashboards");
        assert_eq!(batch.len(), 2);
        let batch_ids = batch
            .iter()
            .map(|record| {
                Uuid::parse_str(record["pageLayoutId"].as_str().expect("batch layout id"))
                    .expect("batch layout uuid")
            })
            .collect::<Vec<_>>();
        assert_ne!(batch_ids[0], batch_ids[1]);
        assert_eq!(layout_count(pool).await, layouts_before + 3);

        let stored = find_one(
            pool,
            &schema,
            "dashboard",
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": created["id"].as_str().expect("dashboard id")}})),
                selected_field_names: vec![
                    String::from("id"),
                    String::from("title"),
                    String::from("pageLayoutId"),
                ],
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("read dashboard back")
        .expect("stored dashboard");
        assert_eq!(stored["title"], json!("Revenue"));
        assert_eq!(stored["pageLayoutId"], json!(layout_id.to_string()));

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_bulk_upsert_create_leaves_one_owned_event_row_per_upstream_name() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded bulk upsert workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let actor = ActorContext::manual(
            Some(Uuid::nil().to_string()),
            Some(String::from("Ada Lovelace")),
        );
        let existing_domain = "owned.example";

        let seed = create_many_with_event_snapshots(
            &seeded.state.core_pool,
            &schema,
            "company",
            &CreateArgs {
                records: vec![test_support::record(&format!(
                    r#"{{"name":"Owned","domainName":{{"primaryLinkUrl":"{existing_domain}"}}}}"#
                ))],
                upsert: true,
                backfill_position_undefined: true,
                actor: Some(actor.clone()),
            },
        )
        .await
        .expect("seeding the upsert target");
        let seed_batch = seed.outbox.as_ref().expect("seed create batch");
        sqlx::query("DELETE FROM core.\"databaseEvent\" WHERE \"batchId\" = $1")
            .bind(seed_batch.batch_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("clearing the seed batch rows");

        let bulk = create_many_with_event_snapshots(
            &seeded.state.core_pool,
            &schema,
            "company",
            &CreateArgs {
                records: vec![
                    test_support::record(&format!(
                        r#"{{"name":"Owned renamed","domainName":{{"primaryLinkUrl":"{existing_domain}"}}}}"#
                    )),
                    test_support::record(
                        r#"{"name":"Fresh","domainName":{"primaryLinkUrl":"fresh.example"}}"#,
                    ),
                ],
                upsert: true,
                backfill_position_undefined: true,
                actor: Some(actor),
            },
        )
        .await
        .expect("bulk upsert create");
        let batch = bulk.outbox.as_ref().expect("bulk upsert outbox batch");

        let rows = sqlx::query(
            "SELECT \"batchId\", \"eventName\", action, status, jsonb_array_length(payload -> 'events') AS events \
             FROM core.\"databaseEvent\" WHERE \"workspaceId\" = $1 AND \"objectNameSingular\" = 'company' ORDER BY \"eventName\"",
        )
        .bind(seeded.workspace_id)
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("reading the outbox rows");

        let owners = rows
            .iter()
            .map(|row| row.get::<Uuid, _>("batchId"))
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(
            owners,
            std::collections::HashSet::from([batch.batch_id]),
            "the nested upsert write must stay silent so the create batch is the only owner of its rows"
        );
        let names = rows
            .iter()
            .map(|row| row.get::<String, _>("eventName"))
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            vec![
                String::from("company.created"),
                String::from("company.updated"),
                String::from("company.upserted")
            ],
            "one row per upstream name: the created record raises created+upserted, the matched one raises updated"
        );
        let widths = rows
            .iter()
            .map(|row| row.get::<i32, _>("events"))
            .collect::<Vec<_>>();
        assert_eq!(
            widths,
            vec![1, 1, 1],
            "each name carries only the records that actually changed"
        );
        let statuses = rows
            .iter()
            .map(|row| row.get::<String, _>("status"))
            .collect::<Vec<_>>();
        assert_eq!(
            statuses,
            vec![
                String::from("PENDING"),
                String::from("PENDING"),
                String::from("PENDING")
            ],
            "the runner leaves delivery to the entry layer that published the frame"
        );
        assert_eq!(
            bulk.updated_snapshots.len(),
            1,
            "the updated image reaches the same batch the entry layer marks"
        );

        sqlx::query("DELETE FROM core.\"databaseEvent\" WHERE \"batchId\" = $1")
            .bind(batch.batch_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("cleaning the bulk rows");
        test_support::drop_workspace(&seeded).await;
    }

    async fn layout_count(pool: &sqlx::PgPool) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM core.\"pageLayout\"")
            .fetch_one(pool)
            .await
            .expect("layout count")
    }
}
