use std::collections::BTreeSet;

use serde_json::Map;
use serde_json::Value;
use sqlx::Column;
use sqlx::PgConnection;
use sqlx::Row;
use uuid::Uuid;

use crate::query::filter::Suffixes;
use crate::query::repository::build_column_result_alias;
use crate::query::repository::build_mutation_statement;
use crate::query::repository::quote_identifier;
use crate::query::repository::MutationKind;
use crate::query::repository::MutationStatementState;
use crate::query::repository::MutationWhereClause;

use super::actors::inject_updated_by_on_update;
use super::actors::ActorContext;
use super::base::compile_runner_filter;
use super::base::normalize_record_links;
use super::base::resolve_where_clauses;
use super::base::ObjectModel;
use super::base::RunnerSchema;
use super::files_field_sync::file_field_snapshot_columns;
use super::files_field_sync::has_file_field_update;
use super::files_field_sync::has_file_fields;
use super::files_field_sync::release_file_fields_on_destroy;
use super::files_field_sync::sync_file_fields_on_update;
use super::permissions::field_id;
use super::permissions::validate_filter_read;
use super::permissions::validate_write;
use super::relation_nested::resolve_relation_nested_queries;
use super::relation_nested::resolve_relation_nested_queries_in_transaction;
use super::rls::assert_locked_fields_were_unlocked;
use super::rls::attach_relation_access_conditions;
use super::rls::row_locked_field_filter;
use super::rls::row_write_access_filter;
use super::rls::validate_updated_rows;
use super::snapshots::read_stored_records;
use super::snapshots::readable_stored_columns;
use super::snapshots::snapshot_from_stored_row;
use super::snapshots::stored_column_names;
use super::RunnerError;
use crate::query::repository::table_shape::ColumnShape;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilteredMutationKind {
    Update,
    SoftDelete,
    Destroy,
    Restore,
}

impl FilteredMutationKind {
    pub fn repository_kind(self) -> MutationKind {
        match self {
            Self::Update => MutationKind::Update,
            Self::SoftDelete => MutationKind::SoftDelete,
            Self::Destroy => MutationKind::Delete,
            Self::Restore => MutationKind::Restore,
        }
    }

    pub fn outbox_kind(self) -> crate::events::outbox::MutationKind {
        match self {
            Self::Update => crate::events::outbox::MutationKind::Update,
            Self::SoftDelete => crate::events::outbox::MutationKind::SoftDelete,
            Self::Destroy => crate::events::outbox::MutationKind::Delete,
            Self::Restore => crate::events::outbox::MutationKind::Restore,
        }
    }

    pub fn permission_operation(self) -> crate::permissions::ObjectRecordsOperationType {
        match self {
            Self::Update => crate::permissions::ObjectRecordsOperationType::Update,
            Self::SoftDelete | Self::Restore => {
                crate::permissions::ObjectRecordsOperationType::SoftDelete
            }
            Self::Destroy => crate::permissions::ObjectRecordsOperationType::Destroy,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MutationSnapshot {
    pub before: Value,
    pub after: Option<Value>,
}

#[derive(Debug)]
pub struct MutationExecution {
    pub records: Vec<Value>,
    pub snapshots: Vec<MutationSnapshot>,
    pub outbox: Option<crate::events::outbox::OutboxBatch>,
}

#[allow(clippy::too_many_arguments)]
pub async fn run_mutation(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<Vec<Value>, RunnerError> {
    Ok(run_mutation_inner(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
        false,
        false,
        None,
        None,
    )
    .await?
    .records)
}

#[allow(clippy::too_many_arguments)]
pub async fn run_mutation_execution(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<MutationExecution, RunnerError> {
    run_mutation_inner(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
        true,
        true,
        None,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn run_mutation_one_execution(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<MutationExecution, RunnerError> {
    let execution = run_mutation_execution(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
    )
    .await?;
    if execution.snapshots.is_empty() {
        return Err(RunnerError::record_not_found());
    }
    Ok(execution)
}

#[allow(clippy::too_many_arguments)]
pub async fn run_mutation_with_snapshots(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<Vec<MutationSnapshot>, RunnerError> {
    Ok(run_mutation_execution(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
    )
    .await?
    .snapshots)
}

#[allow(clippy::too_many_arguments)]
pub async fn run_mutation_one_snapshot_with_outbox(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<(MutationSnapshot, Option<crate::events::outbox::OutboxBatch>), RunnerError> {
    let mut execution = run_mutation_one_execution(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
    )
    .await?;
    let snapshot = execution
        .snapshots
        .pop()
        .ok_or_else(RunnerError::record_not_found)?;
    Ok((snapshot, execution.outbox))
}

#[allow(clippy::too_many_arguments)]
pub async fn run_mutation_in_transaction(
    pool: &sqlx::PgPool,
    transaction: &mut PgConnection,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
    capture_snapshots: bool,
    input_index: Option<usize>,
) -> Result<MutationExecution, RunnerError> {
    run_mutation_inner(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
        capture_snapshots,
        true,
        input_index,
        Some(transaction),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn run_mutation_in_transaction_quiet(
    pool: &sqlx::PgPool,
    transaction: &mut PgConnection,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
    capture_snapshots: bool,
    input_index: Option<usize>,
) -> Result<MutationExecution, RunnerError> {
    run_mutation_inner(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
        capture_snapshots,
        false,
        input_index,
        Some(transaction),
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn run_mutation_inner(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
    capture_snapshots: bool,
    emit_events: bool,
    input_index: Option<usize>,
    mut caller_transaction: Option<&mut PgConnection>,
) -> Result<MutationExecution, RunnerError> {
    let model = schema.object(object_name_singular)?;
    if kind == FilteredMutationKind::Update {
        if let Some(data) = data.as_ref().and_then(Value::as_object) {
            crate::validation::record::validate_record_data(model, data)
                .map_err(RunnerError::from)?;
        }
    }
    let validate_rules = kind == FilteredMutationKind::Update
        && !schema
            .validation_rules_for_object(model.object.id)
            .is_empty();
    let recompute_access_groups = caller_transaction.is_none()
        && schema.requires_access_group_recompute(object_name_singular);
    let has_nested_relation_create = kind == FilteredMutationKind::Update
        && data
            .as_ref()
            .and_then(Value::as_object)
            .is_some_and(|record| {
                record.iter().any(|(key, value)| {
                    model.shape.relation(key).is_some()
                        && value.get("create").is_some_and(|create| !create.is_null())
                })
            });
    let mut owned_transaction = if caller_transaction.is_none()
        && (validate_rules || recompute_access_groups || has_nested_relation_create)
    {
        Some(pool.begin().await.map_err(RunnerError::database)?)
    } else {
        None
    };
    if recompute_access_groups {
        if let Some(transaction) = owned_transaction.as_mut() {
            crate::permissions::access_group::lock_company_access_groups(transaction, schema)
                .await
                .map_err(|error| {
                    RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string())
                })?;
        }
    }
    let alias = object_name_singular;
    validate_filter_read(schema, model, filter.as_ref())?;
    let mut suffixes = Suffixes::new();
    let compiled_filter =
        compile_runner_filter(schema, object_name_singular, filter.as_ref(), &mut suffixes)?;
    let mut parameter_map = serde_json::Map::new();
    let mut clauses;

    if let Some(compiled_filter) = compiled_filter {
        clauses = compiled_filter.clauses;
        parameter_map.extend(compiled_filter.params);
    } else {
        clauses = Vec::new();
    }
    attach_relation_access_conditions(
        pool,
        schema,
        object_name_singular,
        kind.permission_operation(),
        &mut clauses,
        &mut suffixes,
        &mut parameter_map,
    )
    .await?;

    let mut user_where = resolve_where_clauses(schema, object_name_singular, alias, &clauses)?;
    let where_clauses = if user_where.is_empty() {
        Vec::new()
    } else {
        if !user_where.starts_with('(') {
            user_where = format!("({user_where})");
        }

        vec![MutationWhereClause::and(user_where.clone())]
    };
    let mut set_columns = Map::new();

    if let Some(data) = data.as_ref().and_then(Value::as_object) {
        set_columns = data.clone();
    }

    if kind == FilteredMutationKind::Update {
        crate::validation::record::normalize_record_data(model, &mut set_columns)?;
        normalize_record_links(model, &mut set_columns);

        if !set_columns.is_empty() {
            let mut relation_records = vec![set_columns];
            if let Some(transaction) = caller_transaction.as_deref_mut() {
                resolve_relation_nested_queries_in_transaction(
                    pool,
                    transaction,
                    schema,
                    object_name_singular,
                    &mut relation_records,
                    actor,
                )
                .await?;
            } else if let Some(transaction) = owned_transaction.as_mut() {
                resolve_relation_nested_queries_in_transaction(
                    pool,
                    transaction,
                    schema,
                    object_name_singular,
                    &mut relation_records,
                    actor,
                )
                .await?;
            } else {
                resolve_relation_nested_queries(
                    pool,
                    schema,
                    object_name_singular,
                    &mut relation_records,
                    actor,
                )
                .await?;
            }
            set_columns = relation_records.swap_remove(0);
        }

        inject_updated_by_on_update(model, &mut set_columns, actor)?;
    }

    let mut expanded_columns = if kind == FilteredMutationKind::Update {
        crate::query::repository::expand_record_columns(&model.shape, &set_columns)
            .map_err(RunnerError::from_repository)?
    } else {
        Vec::new()
    };
    let mut record_columns = expanded_columns.iter().cloned().collect::<Map<_, _>>();
    let file_sync_required =
        kind == FilteredMutationKind::Update && has_file_field_update(model, &record_columns);
    let destroy_release_required = kind == FilteredMutationKind::Destroy && has_file_fields(model);
    let snapshot_columns = capture_snapshots.then(|| readable_stored_columns(schema, model));
    let returning_columns = if let Some(columns) = &snapshot_columns {
        stored_column_names(columns)
    } else if returning_columns.is_empty() {
        vec![String::from("id")]
    } else {
        returning_columns
    };
    let return_id = returning_columns.iter().any(|column| column == "id");
    validate_write(
        schema,
        model,
        kind.permission_operation(),
        &record_columns,
        &returning_columns,
    )?;
    let updated_field_ids = if kind == FilteredMutationKind::Update {
        record_columns
            .keys()
            .filter_map(|name| field_id(model, name))
            .collect::<BTreeSet<_>>()
    } else {
        BTreeSet::new()
    };
    let access = row_write_access_filter(
        pool,
        schema,
        object_name_singular,
        kind.permission_operation(),
        &mut suffixes,
    )
    .await?;
    let update_access = if kind == FilteredMutationKind::Update {
        access.clone()
    } else {
        None
    };
    let field_lock = if kind == FilteredMutationKind::Update {
        row_locked_field_filter(
            pool,
            schema,
            object_name_singular,
            &updated_field_ids,
            &mut suffixes,
        )
        .await?
    } else {
        None
    };
    let mut row_access_conditions = Vec::new();
    if let Some(access) = access {
        let condition =
            resolve_where_clauses(schema, object_name_singular, alias, &access.clauses)?;
        row_access_conditions.push(condition);
        parameter_map.extend(access.params);
    }
    let validate_update = update_access.is_some();
    let mut returning_columns = returning_columns;
    if (validate_update || recompute_access_groups || validate_rules) && !return_id {
        returning_columns.push(String::from("id"));
    }
    if owned_transaction.is_none()
        && caller_transaction.is_none()
        && (validate_update
            || capture_snapshots
            || recompute_access_groups
            || validate_rules
            || file_sync_required
            || destroy_release_required)
    {
        let mut transaction = pool.begin().await.map_err(RunnerError::database)?;
        if recompute_access_groups {
            crate::permissions::access_group::lock_company_access_groups(&mut transaction, schema)
                .await
                .map_err(|error| {
                    RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string())
                })?;
        }
        owned_transaction = Some(transaction);
    }
    let mut connection: Option<&mut PgConnection> =
        match (&mut owned_transaction, caller_transaction) {
            (Some(transaction), _) => Some(&mut **transaction),
            (None, Some(transaction)) => Some(transaction),
            (None, None) => None,
        };
    let mut where_clauses = where_clauses;
    let mut parameter_map = parameter_map;
    let mut snapshots = Vec::new();
    let mut snapshots_filled = false;
    let mut outbox: Option<crate::events::outbox::OutboxBatch> = None;
    let mut validation_before_records = std::collections::HashMap::new();
    if let Some(transaction) = connection.as_mut() {
        let access_condition = row_access_conditions.first().cloned().unwrap_or_default();
        let ids = lock_update_candidates(
            transaction,
            model,
            alias,
            &user_where,
            &access_condition,
            &parameter_map,
            kind,
            with_deleted,
        )
        .await?;
        if let Some(field_lock) = field_lock.as_ref() {
            assert_locked_fields_were_unlocked(
                &mut **transaction,
                schema,
                object_name_singular,
                &ids,
                field_lock,
            )
            .await?;
        }
        if file_sync_required {
            let columns = file_field_snapshot_columns(model);
            let previous_records =
                read_stored_records(&mut **transaction, model, &columns, &ids).await?;
            sync_file_fields_on_update(
                transaction,
                model,
                &ids,
                &previous_records,
                &mut record_columns,
            )
            .await?;
        }
        if destroy_release_required {
            let columns = file_field_snapshot_columns(model);
            let destroyed_records =
                read_stored_records(&mut **transaction, model, &columns, &ids).await?;
            release_file_fields_on_destroy(transaction, model, &destroyed_records).await?;
        }
        if capture_snapshots {
            let columns = snapshot_columns.as_ref().expect("snapshot columns");
            let before = read_stored_records(&mut **transaction, model, columns, &ids).await?;
            snapshots = ids
                .iter()
                .filter_map(|id| {
                    before.get(id).cloned().map(|before| MutationSnapshot {
                        before,
                        after: None,
                    })
                })
                .collect();
        }
        if validate_rules {
            validation_before_records =
                read_stored_records(&mut **transaction, model, &model.shape.columns, &ids).await?;
        }
        if validate_update || capture_snapshots || validate_rules {
            let mut id_parameters = Map::new();
            id_parameters.insert(
                String::from("rlsIds"),
                Value::Array(ids.iter().map(|id| Value::String(id.to_string())).collect()),
            );
            where_clauses = vec![MutationWhereClause::and(format!(
                "{}.{} = ANY(ARRAY[:...rlsIds]::uuid[])",
                quote_identifier(alias)?,
                quote_identifier("id")?
            ))];
            row_access_conditions.clear();
            parameter_map = id_parameters;
        }
    }
    expanded_columns = if kind == FilteredMutationKind::Update {
        crate::query::repository::expand_record_columns(&model.shape, &record_columns)
            .map_err(RunnerError::from_repository)?
    } else {
        Vec::new()
    };
    let set_columns = expanded_columns.clone();
    let state = MutationStatementState {
        alias,
        shape: &model.shape,
        kind: kind.repository_kind(),
        set_columns: set_columns.into_iter().collect(),
        where_clauses,
        where_parameters: parameter_map,
        row_access_conditions,
        include_deleted: with_deleted,
        returning_columns,
    };
    let statement = build_mutation_statement(&state).map_err(RunnerError::from_repository)?;
    let mut statement_sql = statement.sql;

    if let Some(columns) = snapshot_columns.as_ref() {
        for column in columns.iter().filter(|column| {
            matches!(
                column.field_metadata_type,
                crate::metadata::flat::FieldMetadataType::Select
                    | crate::metadata::flat::FieldMetadataType::TsVector
                    | crate::metadata::flat::FieldMetadataType::MultiSelect
                    | crate::metadata::flat::FieldMetadataType::Numeric
            )
        }) {
            let suffix = if column.field_metadata_type
                == crate::metadata::flat::FieldMetadataType::MultiSelect
            {
                "::text[]"
            } else {
                "::text"
            };
            let expression = format!(
                "{}{suffix}",
                quote_identifier(alias)? + "." + &quote_identifier(&column.column_name)?
            );
            let returned = format!(
                "{}.{}",
                quote_identifier(alias)?,
                quote_identifier(&column.column_name)?
            );
            statement_sql = statement_sql.replace(&returned, &expression);
        }
    }

    let set_column_names = expanded_columns
        .iter()
        .map(|(column_name, _)| column_name.clone())
        .collect::<Vec<_>>();
    statement_sql = crate::query::repository::cast_set_parameters(
        &statement_sql,
        &model.shape,
        &set_column_names,
    )
    .map_err(RunnerError::from_repository)?;

    let statement = crate::query::repository::MutationStatement {
        sql: statement_sql,
        parameters: statement.parameters,
    };
    let compiled_statement = statement
        .compile()
        .map_err(|error| RunnerError::new(error.code(), error.message()))?;
    let mut query = sqlx::query(sqlx::AssertSqlSafe(compiled_statement.text.to_owned()));

    for value in &compiled_statement.values {
        query = super::base::bind_json_value(query, value)?;
    }

    let rows = if let Some(transaction) = connection.as_mut() {
        let rows = query
            .fetch_all(&mut **transaction)
            .await
            .map_err(RunnerError::database)?;
        let id_alias = build_column_result_alias(alias, "id");
        let ids = rows
            .iter()
            .map(|row| row.try_get::<Uuid, _>(id_alias.as_str()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(RunnerError::database)?;
        if validate_rules {
            let input_index_by_record_id = input_index
                .map(|input_index| {
                    ids.iter()
                        .map(|id| (*id, input_index))
                        .collect::<std::collections::HashMap<_, _>>()
                })
                .unwrap_or_default();
            crate::validation::rules::validate_written_records(
                transaction,
                schema,
                model,
                &ids,
                &validation_before_records,
                &input_index_by_record_id,
            )
            .await?;
        }
        if let Some(update_access) = update_access.as_ref() {
            validate_updated_rows(
                &mut **transaction,
                schema,
                object_name_singular,
                &ids,
                update_access,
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
            .map_err(|error| {
                RunnerError::new("ACCESS_GROUP_RECOMPUTE_FAILED", error.to_string())
            })?;
        }
        if capture_snapshots {
            let columns = snapshot_columns.as_ref().expect("snapshot columns");
            let after = after_images(&rows, model, columns)?;
            if kind != FilteredMutationKind::Destroy {
                for snapshot in &mut snapshots {
                    let id = snapshot
                        .before
                        .get("id")
                        .and_then(Value::as_str)
                        .and_then(|id| Uuid::parse_str(id).ok());
                    snapshot.after = id.and_then(|id| after.get(&id).cloned());
                }
            }
            snapshots_filled = true;
            let stored = snapshots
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
            let batches = crate::events::outbox::record_batches(
                kind.outbox_kind(),
                object_name_singular,
                model.object.id,
                &stored,
            );
            if emit_events && !batches.is_empty() {
                let batch = crate::events::outbox::OutboxBatch::new(
                    model.object.workspace_id,
                    actor,
                    batches,
                );
                crate::events::outbox::insert(transaction, &batch)
                    .await
                    .map_err(RunnerError::database)?;
                outbox = Some(batch);
            }
        }
        rows
    } else {
        query.fetch_all(pool).await.map_err(RunnerError::database)?
    };
    if let Some(transaction) = owned_transaction {
        transaction.commit().await.map_err(RunnerError::database)?;
    }
    if capture_snapshots && !snapshots_filled {
        let columns = snapshot_columns.as_ref().expect("snapshot columns");
        let after = rows
            .iter()
            .map(|row| snapshot_from_stored_row(row, model, columns))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter_map(|record| {
                let id = record
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| Uuid::parse_str(id).ok())?;
                Some((id, record))
            })
            .collect::<std::collections::HashMap<_, _>>();
        if kind != FilteredMutationKind::Destroy {
            for snapshot in &mut snapshots {
                let id = snapshot
                    .before
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| Uuid::parse_str(id).ok());
                snapshot.after = id.and_then(|id| after.get(&id).cloned());
            }
        }
    }
    let mut results = Vec::with_capacity(rows.len());
    let id_alias = build_column_result_alias(alias, "id");

    for row in rows {
        let mut record = Map::new();

        for column in row.columns() {
            if (validate_update || recompute_access_groups)
                && !return_id
                && column.name() == id_alias
            {
                continue;
            }
            let value = super::base::json_cell(&row, column.name())?;
            record.insert(column.name().to_string(), value);
        }

        results.push(Value::Object(record));
    }

    Ok(MutationExecution {
        records: results,
        snapshots,
        outbox,
    })
}

fn after_images(
    rows: &[sqlx::postgres::PgRow],
    model: &ObjectModel,
    columns: &[ColumnShape],
) -> Result<std::collections::HashMap<Uuid, Value>, RunnerError> {
    rows.iter()
        .map(|row| snapshot_from_stored_row(row, model, columns))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter_map(|record| {
            let id = record
                .get("id")
                .and_then(Value::as_str)
                .and_then(|id| Uuid::parse_str(id).ok())?;
            Some((id, record))
        })
        .map(Ok)
        .collect()
}

#[allow(clippy::too_many_arguments)]
async fn lock_update_candidates(
    transaction: &mut PgConnection,
    model: &ObjectModel,
    alias: &str,
    user_where: &str,
    access_condition: &str,
    parameters: &Map<String, Value>,
    kind: FilteredMutationKind,
    with_deleted: bool,
) -> Result<Vec<Uuid>, RunnerError> {
    let mut predicates = Vec::new();
    if !user_where.is_empty() {
        predicates.push(format!("({user_where})"));
    }
    if !access_condition.is_empty() {
        predicates.push(format!("({access_condition})"));
    }
    if kind == FilteredMutationKind::SoftDelete && !with_deleted {
        predicates.push(format!(
            "{}.{} IS NULL",
            quote_identifier(alias)?,
            quote_identifier("deletedAt")?
        ));
    }
    let filter_expression = if predicates.is_empty() {
        String::new()
    } else {
        format!(" WHERE {}", predicates.join(" AND "))
    };
    let alias_sql = quote_identifier(alias)?;
    let sql = format!(
        "SELECT {alias_sql}.{} FROM {}.{} AS {alias_sql}{filter_expression} ORDER BY {alias_sql}.{} FOR UPDATE OF {alias_sql}",
        quote_identifier("id")?,
        quote_identifier(&model.shape.schema_name)?,
        quote_identifier(&model.shape.table_name)?,
        quote_identifier("id")?,
    );
    let compiled = crate::query::compile::compile_named_parameters(&sql, parameters)
        .map_err(|error| RunnerError::new(error.code(), error.message()))?;
    let mut query = sqlx::query(sqlx::AssertSqlSafe(compiled.text.to_owned()));
    for value in &compiled.values {
        query = super::base::bind_json_value(query, value)?;
    }
    let rows = query
        .fetch_all(&mut *transaction)
        .await
        .map_err(RunnerError::database)?;
    rows.iter()
        .map(|row| row.try_get::<Uuid, _>(0))
        .collect::<Result<Vec<_>, _>>()
        .map_err(RunnerError::database)
}

#[allow(clippy::too_many_arguments)]
pub async fn run_mutation_one(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<Value, RunnerError> {
    let results = run_mutation(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
    )
    .await?;

    results
        .into_iter()
        .next()
        .ok_or_else(RunnerError::record_not_found)
}

#[allow(clippy::too_many_arguments)]
pub async fn run_mutation_one_with_snapshot(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<MutationSnapshot, RunnerError> {
    run_mutation_with_snapshots(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
    )
    .await?
    .into_iter()
    .next()
    .ok_or_else(RunnerError::record_not_found)
}

#[allow(clippy::too_many_arguments)]
pub async fn require_filtered_mutation(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<usize, RunnerError> {
    if filter
        .as_ref()
        .and_then(Value::as_object)
        .is_none_or(|filter| filter.is_empty())
    {
        return Err(RunnerError::new(
            "INVALID_ARGS_FILTER",
            "A filtered mutation requires a non-empty filter",
        ));
    }

    let results = run_mutation(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
    )
    .await?;

    Ok(results.len())
}

#[allow(clippy::too_many_arguments)]
pub async fn require_filtered_mutation_execution(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<MutationExecution, RunnerError> {
    if filter
        .as_ref()
        .and_then(Value::as_object)
        .is_none_or(|filter| filter.is_empty())
    {
        return Err(RunnerError::new(
            "INVALID_ARGS_FILTER",
            "A filtered mutation requires a non-empty filter",
        ));
    }

    run_mutation_execution(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn require_filtered_mutation_with_snapshots(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    kind: FilteredMutationKind,
    filter: Option<Value>,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
    returning_columns: Vec<String>,
) -> Result<Vec<MutationSnapshot>, RunnerError> {
    if filter
        .as_ref()
        .and_then(Value::as_object)
        .is_none_or(|filter| filter.is_empty())
    {
        return Err(RunnerError::new(
            "INVALID_ARGS_FILTER",
            "A filtered mutation requires a non-empty filter",
        ));
    }

    run_mutation_with_snapshots(
        pool,
        schema,
        object_name_singular,
        kind,
        filter,
        data,
        actor,
        with_deleted,
        returning_columns,
    )
    .await
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::metadata::flat::FieldMetadataType;
    use crate::metadata::flat::FlatEntityMaps;
    use crate::metadata::flat::FlatFieldMetadata;
    use crate::metadata::flat::FlatObjectMetadata;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use serde_json::json;

    #[tokio::test]
    async fn update_rejects_and_rolls_back_rows_that_lose_access() -> Result<(), RunnerError> {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return Ok(());
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(2)
            .connect(&url)
            .await
            .map_err(RunnerError::database)?;
        let workspace_id = Uuid::new_v4();
        let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
        let schema_sql = quote_identifier(&schema_name)?;
        let table_sql = format!("{schema_sql}.{}", quote_identifier("item")?);
        let object_id = Uuid::new_v4();
        let id_field = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type: FieldMetadataType::Uuid,
            name: String::from("id"),
            label: String::from("id"),
            ..Default::default()
        };
        let job_title_field = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            name: String::from("jobTitle"),
            label: String::from("job title"),
            ..Default::default()
        };
        let mut fields = FlatEntityMaps::default();

        for field in [&id_field, &job_title_field] {
            fields.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }

        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            name_singular: String::from("item"),
            name_plural: String::from("items"),
            label_singular: String::from("item"),
            label_plural: String::from("items"),
            target_table_name: Some(String::from("item")),
            field_ids: vec![id_field.id.to_string(), job_title_field.id.to_string()],
            ..Default::default()
        };
        let rule = crate::permissions::RowLevelRecordsPermissions {
            rule_id: Uuid::new_v4().to_string(),
            can_update_records: true,
            predicates: vec![json!({
                "id": Uuid::new_v4().to_string(),
                "fieldMetadataId": job_title_field.id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "operand": "IS",
                "value": "Engineer"
            })],
            ..Default::default()
        };
        let mut permissions = crate::permissions::RoleRecordsPermissions {
            objects: [(object_id.to_string(), Default::default())]
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let object_permission = permissions
            .objects
            .get_mut(&object_id.to_string())
            .expect("object permission");
        object_permission.object_metadata_id = object_id.to_string();
        object_permission.row_level_records_permissions = Some(vec![rule]);
        let schema = RunnerSchema::build_with_permissions(
            &workspace_id,
            &[object],
            &fields,
            &FlatEntityMaps::default(),
            permissions,
            None,
        )?;

        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema_sql}")))
            .execute(&pool)
            .await
            .map_err(RunnerError::database)?;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "CREATE TABLE {table_sql} (id uuid PRIMARY KEY, \"jobTitle\" text NOT NULL)"
        )))
        .execute(&pool)
        .await
        .map_err(RunnerError::database)?;
        let record_id = Uuid::new_v4();
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {table_sql} (id, \"jobTitle\") VALUES ($1, 'Engineer')"
        )))
        .bind(record_id)
        .execute(&pool)
        .await
        .map_err(RunnerError::database)?;
        let filter = json!({ "id": { "eq": record_id.to_string() } });
        let rejected = run_mutation_one(
            &pool,
            &schema,
            "item",
            FilteredMutationKind::Update,
            Some(filter.clone()),
            Some(json!({ "jobTitle": "Manager" })),
            None,
            false,
            vec![String::from("jobTitle")],
        )
        .await;
        let allowed = run_mutation_one(
            &pool,
            &schema,
            "item",
            FilteredMutationKind::Update,
            Some(filter),
            Some(json!({ "jobTitle": "Engineer" })),
            None,
            false,
            vec![String::from("jobTitle")],
        )
        .await;
        let stored_title = sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(format!(
            "SELECT \"jobTitle\" FROM {table_sql} WHERE id = $1"
        )))
        .bind(record_id)
        .fetch_one(&pool)
        .await
        .map_err(RunnerError::database)?;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA {schema_sql} CASCADE"
        )))
        .execute(&pool)
        .await
        .map_err(RunnerError::database)?;

        let rejected = rejected.expect_err("access-losing update must fail");
        assert_eq!(rejected.code(), "RECORD_DOES_NOT_SATISFY_RLS");
        assert_eq!(
            rejected.message(),
            "Updated record does not satisfy row-level security constraints of your current role"
        );
        assert_eq!(stored_title, "Engineer");
        assert_eq!(
            allowed?,
            json!({ "item_jobTitle": "Engineer" }),
            "internal id must not leak into mutation results"
        );
        Ok(())
    }

    #[tokio::test]
    async fn update_denies_locked_rows_before_writing_and_keeps_valid_moves(
    ) -> Result<(), RunnerError> {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return Ok(());
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(2)
            .connect(&url)
            .await
            .map_err(RunnerError::database)?;
        let workspace_id = Uuid::new_v4();
        let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
        let schema_sql = quote_identifier(&schema_name)?;
        let table_sql = format!("{schema_sql}.{}", quote_identifier("task")?);
        let object_id = Uuid::new_v4();
        let stage_field = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type: FieldMetadataType::Text,
            name: String::from("stage"),
            label: String::from("stage"),
            ..Default::default()
        };
        let title_field = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type: FieldMetadataType::Text,
            name: String::from("title"),
            label: String::from("title"),
            ..Default::default()
        };
        let fields = vec![
            FlatFieldMetadata {
                id: Uuid::new_v4(),
                object_metadata_id: object_id,
                field_type: FieldMetadataType::Uuid,
                name: String::from("id"),
                label: String::from("id"),
                ..Default::default()
            },
            stage_field.clone(),
            title_field.clone(),
        ];
        let mut field_maps = FlatEntityMaps::default();
        for field in &fields {
            field_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            name_singular: String::from("task"),
            name_plural: String::from("tasks"),
            label_singular: String::from("task"),
            label_plural: String::from("tasks"),
            target_table_name: Some(String::from("task")),
            field_ids: fields.iter().map(|field| field.id.to_string()).collect(),
            ..Default::default()
        };
        let stage_rule =
            |value: &str, uneditable: Vec<Uuid>| crate::permissions::RowLevelRecordsPermissions {
                rule_id: Uuid::new_v4().to_string(),
                can_update_records: true,
                predicates: vec![json!({
                    "id": Uuid::new_v4().to_string(),
                    "fieldMetadataId": stage_field.id.to_string(),
                    "objectMetadataId": object_id.to_string(),
                    "operand": "IS",
                    "value": value
                })],
                uneditable_fields: uneditable.iter().map(|id| id.to_string()).collect(),
                ..Default::default()
            };
        let title_rule = || crate::permissions::RowLevelRecordsPermissions {
            rule_id: Uuid::new_v4().to_string(),
            can_update_records: true,
            predicates: vec![json!({
                "id": Uuid::new_v4().to_string(),
                "fieldMetadataId": title_field.id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "operand": "IS",
                "value": "shared"
            })],
            ..Default::default()
        };
        let mut permissions = crate::permissions::RoleRecordsPermissions {
            objects: [(object_id.to_string(), Default::default())]
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let object_permission = permissions
            .objects
            .get_mut(&object_id.to_string())
            .expect("object permission");
        object_permission.object_metadata_id = object_id.to_string();
        object_permission.row_level_records_permissions = Some(vec![
            stage_rule("CLOSED", vec![stage_field.id]),
            stage_rule("OPEN", Vec::new()),
            stage_rule("IN_PROGRESS", Vec::new()),
            title_rule(),
        ]);
        let schema = RunnerSchema::build_with_permissions(
            &workspace_id,
            &[object],
            &field_maps,
            &FlatEntityMaps::default(),
            permissions,
            None,
        )?;

        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA {schema_sql}")))
            .execute(&pool)
            .await
            .map_err(RunnerError::database)?;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "CREATE TABLE {table_sql} (id uuid PRIMARY KEY, stage text NOT NULL, title text NOT NULL)"
        )))
        .execute(&pool)
        .await
        .map_err(RunnerError::database)?;
        let locked_row = Uuid::new_v4();
        let movable_row = Uuid::new_v4();
        let closing_row = Uuid::new_v4();
        let overlap_row = Uuid::new_v4();
        for (id, stage, title) in [
            (locked_row, "CLOSED", "before"),
            (movable_row, "OPEN", "before"),
            (closing_row, "OPEN", "before"),
            (overlap_row, "CLOSED", "shared"),
        ] {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "INSERT INTO {table_sql} (id, stage, title) VALUES ($1, $2, $3)"
            )))
            .bind(id)
            .bind(stage)
            .bind(title)
            .execute(&pool)
            .await
            .map_err(RunnerError::database)?;
        }

        async fn stored_stage_and_title(
            pool: &sqlx::PgPool,
            table_sql: &str,
            id: Uuid,
        ) -> Result<(String, String), RunnerError> {
            sqlx::query_as::<_, (String, String)>(sqlx::AssertSqlSafe(format!(
                "SELECT stage, title FROM {table_sql} WHERE id = $1"
            )))
            .bind(id)
            .fetch_one(pool)
            .await
            .map_err(RunnerError::database)
        }

        let locked_move = run_mutation_one(
            &pool,
            &schema,
            "task",
            FilteredMutationKind::Update,
            Some(json!({ "id": { "eq": locked_row.to_string() } })),
            Some(json!({ "stage": "IN_PROGRESS" })),
            None,
            false,
            vec![String::from("stage")],
        )
        .await;
        let bulk_move = run_mutation_one(
            &pool,
            &schema,
            "task",
            FilteredMutationKind::Update,
            Some(json!({ "id": { "in": [movable_row.to_string(), locked_row.to_string()] } })),
            Some(json!({ "stage": "IN_PROGRESS" })),
            None,
            false,
            vec![String::from("stage")],
        )
        .await;
        let unfiltered_bulk = run_mutation(
            &pool,
            &schema,
            "task",
            FilteredMutationKind::Update,
            None,
            Some(json!({ "stage": "IN_PROGRESS" })),
            None,
            false,
            vec![String::from("stage")],
        )
        .await;
        let stored_locked_after_denials =
            stored_stage_and_title(&pool, &table_sql, locked_row).await?;
        let stored_movable_after_denials =
            stored_stage_and_title(&pool, &table_sql, movable_row).await?;
        let other_field = run_mutation_one(
            &pool,
            &schema,
            "task",
            FilteredMutationKind::Update,
            Some(json!({ "id": { "eq": locked_row.to_string() } })),
            Some(json!({ "title": "after" })),
            None,
            false,
            vec![String::from("title")],
        )
        .await;
        let moved = run_mutation_one(
            &pool,
            &schema,
            "task",
            FilteredMutationKind::Update,
            Some(json!({ "id": { "eq": movable_row.to_string() } })),
            Some(json!({ "stage": "IN_PROGRESS" })),
            None,
            false,
            vec![String::from("stage")],
        )
        .await;
        let closing = run_mutation_one(
            &pool,
            &schema,
            "task",
            FilteredMutationKind::Update,
            Some(json!({ "id": { "eq": closing_row.to_string() } })),
            Some(json!({ "stage": "CLOSED" })),
            None,
            false,
            vec![String::from("stage")],
        )
        .await;
        let overlapped = run_mutation_one(
            &pool,
            &schema,
            "task",
            FilteredMutationKind::Update,
            Some(json!({ "id": { "eq": overlap_row.to_string() } })),
            Some(json!({ "stage": "IN_PROGRESS" })),
            None,
            false,
            vec![String::from("stage")],
        )
        .await;
        let stored_movable = stored_stage_and_title(&pool, &table_sql, movable_row).await?;
        let stored_closing = stored_stage_and_title(&pool, &table_sql, closing_row).await?;
        let stored_overlap = stored_stage_and_title(&pool, &table_sql, overlap_row).await?;
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA {schema_sql} CASCADE"
        )))
        .execute(&pool)
        .await
        .map_err(RunnerError::database)?;

        let locked_move = locked_move.expect_err("a locked stage move must not apply");
        assert_eq!(
            locked_move.code(),
            "PERMISSION_DENIED",
            "a locked row must be reported as a permission failure"
        );
        let bulk_move = bulk_move.expect_err("a bulk update must not skip the locked row");
        assert_eq!(bulk_move.code(), "PERMISSION_DENIED");
        let unfiltered_bulk =
            unfiltered_bulk.expect_err("an unfiltered bulk update must not skip the locked row");
        assert_eq!(unfiltered_bulk.code(), "PERMISSION_DENIED");
        assert_eq!(
            stored_locked_after_denials,
            (String::from("CLOSED"), String::from("before")),
            "the denied row keeps both columns"
        );
        assert_eq!(
            stored_movable_after_denials,
            (String::from("OPEN"), String::from("before")),
            "a bulk update containing a locked row must not partially apply"
        );
        assert_eq!(
            other_field?,
            json!({ "task_title": "after" }),
            "fields outside the rule list stay editable"
        );
        assert_eq!(
            moved?,
            json!({ "task_stage": "IN_PROGRESS" }),
            "rows matched by rules without the field stay movable"
        );
        assert_eq!(
            closing?,
            json!({ "task_stage": "CLOSED" }),
            "the before image decides field authorization"
        );
        assert_eq!(
            stored_movable,
            (String::from("IN_PROGRESS"), String::from("before")),
            "the row matched by a rule without the field moves"
        );
        assert_eq!(
            stored_closing,
            (String::from("CLOSED"), String::from("before")),
            "a valid move into a locked stage is persisted"
        );
        assert_eq!(
            overlapped?,
            json!({ "task_stage": "IN_PROGRESS" }),
            "every matching rule must restrict the field before the write is denied"
        );
        assert_eq!(
            stored_overlap,
            (String::from("IN_PROGRESS"), String::from("shared")),
            "the overlapping row moves despite the locking rule"
        );
        Ok(())
    }
}
