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
use super::relation_nested::resolve_relation_nested_queries;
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
}

struct CreateManyExecution {
    ids: Vec<Uuid>,
    created_ids: Vec<Uuid>,
    updated_snapshots: Vec<MutationSnapshot>,
}

pub async fn create_many(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    args: &CreateArgs,
) -> Result<Vec<Uuid>, RunnerError> {
    Ok(
        create_many_execution(pool, schema, object_name_singular, args)
            .await?
            .ids,
    )
}

async fn create_many_execution(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    args: &CreateArgs,
) -> Result<CreateManyExecution, RunnerError> {
    if args.records.len() > QUERY_MAX_RECORDS {
        return Err(RunnerError::too_many_records_to_update());
    }

    let model = schema.object(object_name_singular)?;
    let alias = object_name_singular;
    let mut records = args.records.clone();

    for record in &mut records {
        normalize_record_links(model, record);
    }

    resolve_relation_nested_queries(
        pool,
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

    let validate_rls = requires_row_access(
        schema,
        object_name_singular,
        crate::permissions::ObjectRecordsOperationType::Create,
    )?;
    let recompute_access_groups = schema.requires_access_group_recompute(object_name_singular);
    if args.upsert {
        let mut ids = vec![None; records.len()];
        let mut pending = Vec::new();
        let mut created_ids = Vec::new();
        let mut updated_snapshots = Vec::new();

        for (index, record) in records.into_iter().enumerate() {
            if let Some((existing_id, snapshot)) =
                upsert_existing_record(pool, schema, model, alias, &record, args.actor.as_ref())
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
            let sync_files = has_file_field_values(model, &records);
            let inserted = if validate_rls || recompute_access_groups || sync_files {
                let mut transaction = pool.begin().await.map_err(RunnerError::database)?;
                if recompute_access_groups {
                    crate::permissions::access_group::lock_company_access_groups(
                        &mut transaction,
                        schema,
                    )
                    .await
                    .map_err(|error| {
                        RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string())
                    })?;
                }
                if sync_files {
                    sync_file_fields_on_create(&mut transaction, model, &mut records).await?;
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
                if recompute_access_groups {
                    crate::permissions::access_group::recompute_after_write(
                        pool,
                        &mut transaction,
                        schema,
                        object_name_singular,
                        &inserted,
                    )
                    .await
                    .map_err(|error| {
                        RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string())
                    })?;
                }
                transaction.commit().await.map_err(RunnerError::database)?;
                inserted
            } else {
                insert_records(pool, &model.shape, &records).await?
            };
            for ((index, _), id) in pending.into_iter().zip(inserted) {
                ids[index] = Some(id);
                created_ids.push(id);
            }
        }

        let ids = ids
            .into_iter()
            .map(|id| id.ok_or_else(RunnerError::record_not_found))
            .collect::<Result<Vec<_>, _>>()?;

        return Ok(CreateManyExecution {
            ids,
            created_ids,
            updated_snapshots,
        });
    }

    let sync_files = has_file_field_values(model, &records);
    let ids = if validate_rls || recompute_access_groups || sync_files {
        let mut transaction = pool.begin().await.map_err(RunnerError::database)?;
        if recompute_access_groups {
            crate::permissions::access_group::lock_company_access_groups(&mut transaction, schema)
                .await
                .map_err(|error| {
                    RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string())
                })?;
        }
        if sync_files {
            sync_file_fields_on_create(&mut transaction, model, &mut records).await?;
        }
        let ids = insert_records(&mut *transaction, &model.shape, &records).await?;
        if validate_rls {
            validate_created_rows(&mut *transaction, pool, schema, object_name_singular, &ids)
                .await?;
        }
        if recompute_access_groups {
            crate::permissions::access_group::recompute_after_write(
                pool,
                &mut transaction,
                schema,
                object_name_singular,
                &ids,
            )
            .await
            .map_err(|error| {
                RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string())
            })?;
        }
        transaction.commit().await.map_err(RunnerError::database)?;
        ids
    } else {
        insert_records(pool, &model.shape, &records).await?
    };

    Ok(CreateManyExecution {
        created_ids: ids.clone(),
        ids,
        updated_snapshots: Vec::new(),
    })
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
    let execution = create_many_execution(pool, schema, object_name_singular, args).await?;
    let model = schema.object(object_name_singular)?;
    let created_records = if execution.created_ids.is_empty() {
        Vec::new()
    } else {
        let columns = readable_stored_columns(schema, model);
        let records = read_stored_records(pool, model, &columns, &execution.created_ids).await?;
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

    Ok(CreateManyEventSnapshots {
        ids: execution.ids,
        created_records,
        updated_snapshots: execution.updated_snapshots,
    })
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
    let field_type = shape
        .column(column_name)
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

    if matches!(field_type, FieldMetadataType::RawJson) {
        return Ok(query.bind(value));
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

async fn upsert_existing_record(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    model: &ObjectModel,
    alias: &str,
    record: &Map<String, Value>,
    actor: Option<&ActorContext>,
) -> Result<Option<(Uuid, Option<MutationSnapshot>)>, RunnerError> {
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

    let existing = query.fetch_all(pool).await.map_err(RunnerError::database)?;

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
    let snapshots = super::mutation::run_mutation_with_snapshots(
        pool,
        schema,
        model.object.name_singular.as_str(),
        super::mutation::FilteredMutationKind::Update,
        Some(value_object_for_id(existing_id)),
        Some(Value::Object(update_data)),
        actor,
        false,
        vec![String::from("id")],
    )
    .await?;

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
}
