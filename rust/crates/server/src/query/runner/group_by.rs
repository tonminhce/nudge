use serde_json::Value;

use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::RelationType;
use crate::query::filter::Suffixes;
use crate::query::order::OrderByDirection;

use super::aggregate::aggregate_expression_with_field_expression;
use super::aggregate::aggregate_result_name;
use super::aggregate::physical_field;
use super::aggregate::Aggregate;
use super::base::compile_runner_filter;
use super::base::execute_json_rows;
use super::base::quoted_column;
use super::base::resolve_where_clauses;
use super::base::RunnerSchema;
use super::find_many::collect_filter_relation_joins;
use super::find_many::from_with_joins;
use super::find_many::RelationJoins;
use super::permissions::validate_filter_read;
use super::permissions::validate_named_read;
use super::rls::attach_relation_access_conditions;
use super::rls::attach_relation_join_access_conditions;
use super::rls::row_access_filter;
use super::rls::row_access_filter_with_alias;
use super::RunnerError;

pub const DEFAULT_NUMBER_OF_GROUPS_LIMIT: usize = 50;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Granularity {
    #[default]
    None,
    DayOfTheWeek,
    MonthOfTheYear,
    QuarterOfTheYear,
    Day,
    Week,
    Month,
    Quarter,
    Year,
}

impl Granularity {
    pub fn parse(value: &str) -> Option<Self> {
        let granularity = match value {
            "NONE" => Self::None,
            "DAY_OF_THE_WEEK" => Self::DayOfTheWeek,
            "MONTH_OF_THE_YEAR" => Self::MonthOfTheYear,
            "QUARTER_OF_THE_YEAR" => Self::QuarterOfTheYear,
            "DAY" => Self::Day,
            "WEEK" => Self::Week,
            "MONTH" => Self::Month,
            "QUARTER" => Self::Quarter,
            "YEAR" => Self::Year,
            _ => return None,
        };

        Some(granularity)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::DayOfTheWeek => "DAY_OF_THE_WEEK",
            Self::MonthOfTheYear => "MONTH_OF_THE_YEAR",
            Self::QuarterOfTheYear => "QUARTER_OF_THE_YEAR",
            Self::Day => "DAY",
            Self::Week => "WEEK",
            Self::Month => "MONTH",
            Self::Quarter => "QUARTER",
            Self::Year => "YEAR",
        }
    }

    pub fn sql_truncation(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Quarter => "quarter",
            Self::Year => "year",
            Self::None | Self::DayOfTheWeek | Self::MonthOfTheYear | Self::QuarterOfTheYear => {
                "day"
            }
        }
    }

    pub fn requires_timezone(self) -> bool {
        matches!(
            self,
            Self::Day | Self::Week | Self::Month | Self::Quarter | Self::Year
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupByDefinition {
    pub field_name: String,
    pub sub_field_name: Option<String>,
    pub relation_target_field_name: Option<String>,
    pub relation_target_sub_field_name: Option<String>,
    pub granularity: Granularity,
    pub week_start_day: Option<String>,
    pub should_unnest: Option<bool>,
    pub time_zone: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GroupByOrderTarget {
    Dimension(usize),
    Aggregate(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupByOrder {
    pub target: GroupByOrderTarget,
    pub direction: OrderByDirection,
}

#[derive(Debug, Clone)]
pub struct GroupByRow {
    pub group_key: Value,
    pub values: Vec<(String, Value)>,
    pub record_ids: Vec<uuid::Uuid>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "passes query execution parameters to group_by"
)]
pub async fn group_by(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    filter: Option<&Value>,
    with_deleted: bool,
    definitions: &[GroupByDefinition],
    aggregates: &[Aggregate],
    limit: Option<usize>,
    timezone: Option<&str>,
) -> Result<Vec<GroupByRow>, RunnerError> {
    group_by_internal(
        pool,
        schema,
        object_name_singular,
        filter,
        with_deleted,
        definitions,
        aggregates,
        limit,
        timezone,
        None,
        false,
    )
    .await
}

#[expect(
    clippy::too_many_arguments,
    reason = "passes GraphQL group-by ordering and optional record selection"
)]
pub async fn group_by_with_options(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    filter: Option<&Value>,
    with_deleted: bool,
    definitions: &[GroupByDefinition],
    aggregates: &[Aggregate],
    limit: Option<usize>,
    timezone: Option<&str>,
    order_by: &[GroupByOrder],
    include_record_ids: bool,
) -> Result<Vec<GroupByRow>, RunnerError> {
    group_by_internal(
        pool,
        schema,
        object_name_singular,
        filter,
        with_deleted,
        definitions,
        aggregates,
        limit,
        timezone,
        Some(order_by),
        include_record_ids,
    )
    .await
}

#[expect(
    clippy::too_many_arguments,
    reason = "passes SQL and optional per-group record query settings"
)]
async fn group_by_internal(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    filter: Option<&Value>,
    with_deleted: bool,
    definitions: &[GroupByDefinition],
    aggregates: &[Aggregate],
    limit: Option<usize>,
    timezone: Option<&str>,
    order_by: Option<&[GroupByOrder]>,
    include_record_ids: bool,
) -> Result<Vec<GroupByRow>, RunnerError> {
    let model = schema.object(object_name_singular)?;
    let alias = object_name_singular;
    validate_filter_read(schema, model, filter)?;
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
    let mut suffixes = Suffixes::new();
    let compiled_filter =
        compile_runner_filter(schema, object_name_singular, filter, &mut suffixes)?;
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

    let mut joins = RelationJoins::default();
    for definition in definitions {
        if definition.relation_target_field_name.is_some() {
            let (child_name, _) = add_group_by_relation_join(
                pool,
                schema,
                object_name_singular,
                alias,
                &definition.field_name,
                with_deleted,
                &mut suffixes,
                &mut joins,
                &mut parameter_map,
            )
            .await?;
            let child = schema.object(&child_name)?;
            let target_field_name = definition
                .relation_target_field_name
                .as_deref()
                .expect("relation target field checked");
            validate_named_read(
                schema,
                child,
                std::slice::from_ref(&target_field_name.to_string()),
            )?;
            validate_definition(
                pool,
                schema,
                model,
                definition,
                definition.time_zone.as_deref().or(timezone),
            )
            .await?;
        } else {
            validate_definition(
                pool,
                schema,
                model,
                definition,
                definition.time_zone.as_deref().or(timezone),
            )
            .await?;
        }
    }
    collect_filter_relation_joins(schema, object_name_singular, alias, filter, &mut joins)?;
    attach_relation_join_access_conditions(
        pool,
        schema,
        crate::permissions::ObjectRecordsOperationType::Read,
        &mut joins,
        &mut suffixes,
        &mut parameter_map,
    )
    .await?;
    let where_expression = resolve_where_clauses(schema, object_name_singular, alias, &clauses)?;
    let mut predicates = Vec::new();

    if !where_expression.is_empty() {
        predicates.push(where_expression);
    }

    if !with_deleted && model.shape.has_deleted_at_column {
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
    let mut expressions = Vec::new();

    for definition in definitions {
        let effective_timezone = definition.time_zone.as_deref().or(timezone);
        let (expression, mask_object_name, mask_alias, mask_field_name) =
            if let Some(target_field_name) = definition.relation_target_field_name.as_deref() {
                let (_, _, child) =
                    schema.relation(object_name_singular, &definition.field_name)?;
                let child_object_name = child.object.name_singular.clone();
                let child_alias = format!("{alias}_{}", definition.field_name);
                let child = schema.object(&child_object_name)?;
                let (column_name, field_type) = physical_field(
                    child,
                    target_field_name,
                    definition.relation_target_sub_field_name.as_deref(),
                )?;
                let column = quoted_column(&child_alias, &column_name)?;
                (
                    group_expression_for_column(
                        &column,
                        field_type,
                        definition,
                        effective_timezone,
                    )?,
                    child_object_name,
                    child_alias,
                    target_field_name.to_string(),
                )
            } else {
                (
                    group_expression(model, alias, definition, effective_timezone)?,
                    object_name_singular.to_string(),
                    alias.to_string(),
                    definition.field_name.clone(),
                )
            };
        let expression = crate::query::visibility::mask_channel_restricted_sql_expression(
            schema,
            &mask_object_name,
            &mask_alias,
            &mask_field_name,
            &expression,
            &mut parameter_map,
        )?;
        expressions.push(expression);
    }
    let from_sql = from_with_joins(model, alias, &joins)?;

    let mut select_parts = Vec::new();
    let group_key_aliases = expressions
        .iter()
        .enumerate()
        .map(|(index, _)| {
            let name = if index == 0 {
                String::from("groupKey")
            } else {
                format!("groupKey{index}")
            };
            super::base::column_result_alias(alias, &name)
        })
        .collect::<Vec<_>>();

    for (expression, result_alias) in expressions.iter().zip(&group_key_aliases) {
        select_parts.push(format!(
            "{expression} AS {}",
            crate::query::repository::quote_identifier(result_alias)?
        ));
    }

    for aggregate in aggregates {
        let name = aggregate_result_name(aggregate);
        let field_expression =
            if aggregate.operation == super::aggregate::AggregateOperation::TotalCount {
                None
            } else if let Some(field_name) = aggregate.field_name.as_deref() {
                let (column_name, _) =
                    physical_field(model, field_name, aggregate.sub_field_name.as_deref())?;
                let column = quoted_column(alias, &column_name)?;
                Some(
                    crate::query::visibility::mask_channel_restricted_sql_expression(
                        schema,
                        object_name_singular,
                        alias,
                        field_name,
                        &column,
                        &mut parameter_map,
                    )?,
                )
            } else {
                None
            };
        let expression = aggregate_expression_with_field_expression(
            model,
            alias,
            aggregate,
            field_expression.as_deref(),
        )?;
        select_parts.push(format!(
            "{expression} AS {}",
            crate::query::repository::quote_identifier(&super::base::column_result_alias(
                alias, &name
            ))?
        ));
    }

    let total_count_alias = super::base::column_result_alias(alias, "totalCount");
    select_parts.push(format!(
        "count(*)::bigint AS {}",
        crate::query::repository::quote_identifier(&total_count_alias)?
    ));
    let record_ids_alias = super::base::column_result_alias(alias, "recordIds");
    if include_record_ids {
        select_parts.push(format!(
            "jsonb_agg({}.{}::text) AS {}",
            crate::query::repository::quote_identifier(alias)?,
            crate::query::repository::quote_identifier("id")?,
            crate::query::repository::quote_identifier(&record_ids_alias)?
        ));
    }
    let group_by_sql = if expressions.is_empty() {
        String::new()
    } else {
        format!(" GROUP BY {}", expressions.join(", "))
    };
    let limit = limit.unwrap_or(DEFAULT_NUMBER_OF_GROUPS_LIMIT).max(1);
    let order_by_sql = if let Some(order_by) = order_by.filter(|order_by| !order_by.is_empty()) {
        order_by
            .iter()
            .map(|order| {
                let alias = match &order.target {
                    GroupByOrderTarget::Dimension(index) => group_key_aliases
                        .get(*index)
                        .cloned()
                        .ok_or_else(|| RunnerError::invalid_query("Unknown groupBy order field"))?,
                    GroupByOrderTarget::Aggregate(name) if name == "totalCount" => {
                        total_count_alias.clone()
                    }
                    GroupByOrderTarget::Aggregate(name) => aggregates
                        .iter()
                        .find(|aggregate| aggregate_result_name(aggregate) == *name)
                        .map(aggregate_result_name)
                        .map(|name| super::base::column_result_alias(alias, &name))
                        .ok_or_else(|| {
                            RunnerError::invalid_query("Unknown groupBy aggregate order field")
                        })?,
                };
                let (direction, nulls) = match order.direction {
                    OrderByDirection::AscNullsFirst => ("ASC", "NULLS FIRST"),
                    OrderByDirection::AscNullsLast => ("ASC", "NULLS LAST"),
                    OrderByDirection::DescNullsFirst => ("DESC", "NULLS FIRST"),
                    OrderByDirection::DescNullsLast => ("DESC", "NULLS LAST"),
                };

                Ok(format!(
                    "{} {direction} {nulls}",
                    crate::query::repository::quote_identifier(&alias)?
                ))
            })
            .collect::<Result<Vec<_>, RunnerError>>()?
            .join(", ")
    } else {
        let default_order_by_alias = group_key_aliases
            .first()
            .cloned()
            .unwrap_or_else(|| total_count_alias.clone());
        format!(
            "{} ASC NULLS LAST",
            crate::query::repository::quote_identifier(&default_order_by_alias)?
        )
    };
    let sql = format!(
        "SELECT {} FROM {from_sql}{where_sql}{group_by_sql} ORDER BY {order_by_sql} LIMIT {limit}",
        select_parts.join(", "),
    );
    let compiled_sql = crate::query::compile::compile_named_parameters(&sql, &parameter_map)
        .map_err(|error| RunnerError::new(error.code(), error.message()))?;
    let rows = execute_json_rows(pool, &compiled_sql.text, &compiled_sql.values).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let mut values = Vec::new();

            for aggregate in aggregates {
                let name = aggregate_result_name(aggregate);
                let alias = super::base::column_result_alias(alias, &name);
                values.push((
                    name,
                    super::base::coerce_aggregate_number(row.get(&alias).unwrap_or(&Value::Null)),
                ));
            }

            values.push((
                String::from("totalCount"),
                row.get(&total_count_alias).cloned().unwrap_or(Value::Null),
            ));

            let record_ids = row
                .get(&record_ids_alias)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter_map(|id| uuid::Uuid::parse_str(id).ok())
                .collect();

            GroupByRow {
                group_key: Value::Array(
                    group_key_aliases
                        .iter()
                        .map(|alias| row.get(alias).cloned().unwrap_or(Value::Null))
                        .collect(),
                ),
                values,
                record_ids,
            }
        })
        .collect())
}

pub fn group_expression(
    model: &super::base::ObjectModel,
    alias: &str,
    definition: &GroupByDefinition,
    timezone: Option<&str>,
) -> Result<String, RunnerError> {
    let (column_name, field_type) = match definition.sub_field_name.as_deref() {
        Some(sub_field_name) => {
            physical_field(model, &definition.field_name, Some(sub_field_name))?
        }
        None => model
            .shape
            .relation(&definition.field_name)
            .and_then(|relation| relation.join_column_name.as_deref())
            .and_then(|join_column| model.shape.column(join_column))
            .map(|column| (column.column_name.clone(), column.field_metadata_type))
            .map_or_else(|| physical_field(model, &definition.field_name, None), Ok)?,
    };
    let column = quoted_column(alias, &column_name)?;

    group_expression_for_column(&column, field_type, definition, timezone)
}

fn group_expression_for_column(
    column: &str,
    field_type: FieldMetadataType,
    definition: &GroupByDefinition,
    timezone: Option<&str>,
) -> Result<String, RunnerError> {
    if matches!(
        field_type,
        FieldMetadataType::Array | FieldMetadataType::MultiSelect
    ) && definition
        .should_unnest
        .unwrap_or(field_type == FieldMetadataType::MultiSelect)
    {
        return Ok(format!(
            "UNNEST(CASE WHEN CARDINALITY({column}) > 0 THEN {column} ELSE ARRAY[{column}[1]] END)::text"
        ));
    }

    if !matches!(
        field_type,
        FieldMetadataType::Date | FieldMetadataType::DateTime
    ) {
        return Ok(column.to_string());
    }

    match definition.granularity {
        Granularity::DayOfTheWeek => Ok(format!("TRIM(TO_CHAR({column}, 'TMDay'))")),
        Granularity::MonthOfTheYear => Ok(format!("TRIM(TO_CHAR({column}, 'TMMonth'))")),
        Granularity::QuarterOfTheYear => Ok(format!("TRIM(TO_CHAR({column}, '\"Q\"Q'))")),
        Granularity::None => Ok(column.to_string()),
        Granularity::Day
        | Granularity::Week
        | Granularity::Month
        | Granularity::Quarter
        | Granularity::Year => {
            let timezone = definition
                .time_zone
                .as_deref()
                .or(timezone)
                .ok_or_else(|| {
                    RunnerError::new(
                        "MISSING_TIMEZONE_FOR_DATE_GROUP_BY",
                        "A timezone is required for this date group by",
                    )
                })?;
            let truncated_column = if field_type == FieldMetadataType::DateTime {
                format!("{column} AT TIME ZONE '{}'", timezone.replace('\'', "''"))
            } else {
                column.to_string()
            };
            if definition.granularity == Granularity::Week {
                let (shift_days, shift_direction) = match definition.week_start_day.as_deref() {
                    Some("SUNDAY") => (1, "-"),
                    Some("SATURDAY") => (2, "-"),
                    Some("MONDAY") | None => (0, "-"),
                    _ => {
                        return Err(RunnerError::invalid_query(
                            "The weekStartDay groupBy value is invalid",
                        ))
                    }
                };
                let shifted = if shift_days == 0 {
                    format!("DATE_TRUNC('week', {truncated_column})")
                } else {
                    format!(
                        "(DATE_TRUNC('week', {truncated_column} + interval '{shift_days} days') {shift_direction} interval '{shift_days} days')"
                    )
                };

                return Ok(format!("TO_CHAR({shifted}, 'YYYY-MM-DD')"));
            }

            let shifted = truncated_column;

            Ok(format!(
                "TO_CHAR(DATE_TRUNC('{}', {shifted}), 'YYYY-MM-DD')",
                definition.granularity.sql_truncation()
            ))
        }
    }
}

async fn validate_definition(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    model: &super::base::ObjectModel,
    definition: &GroupByDefinition,
    timezone: Option<&str>,
) -> Result<(), RunnerError> {
    let field_type =
        if let Some(target_field_name) = definition.relation_target_field_name.as_deref() {
            let (_, _, target) =
                schema.relation(&model.object.name_singular, &definition.field_name)?;
            physical_field(
                target,
                target_field_name,
                definition.relation_target_sub_field_name.as_deref(),
            )?
            .1
        } else {
            group_by_field_type(model, definition)?
        };

    if field_type != FieldMetadataType::DateTime || !definition.granularity.requires_timezone() {
        return Ok(());
    }

    let Some(timezone) = timezone else {
        return Err(RunnerError::new(
            "MISSING_TIMEZONE_FOR_DATE_GROUP_BY",
            "A timezone is required for this date group by",
        ));
    };

    let valid =
        sqlx::query_scalar::<_, i32>("SELECT 1 FROM pg_timezone_names WHERE name = $1 LIMIT 1")
            .bind(timezone)
            .fetch_optional(pool)
            .await
            .map_err(RunnerError::database)?;

    if valid.is_none() {
        return Err(RunnerError::new(
            "INVALID_TIMEZONE",
            format!("Invalid timezone: {timezone}"),
        ));
    }

    Ok(())
}

#[expect(
    clippy::too_many_arguments,
    reason = "threads the join target, soft-delete and SQL parameter state to the relation join"
)]
async fn add_group_by_relation_join(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    parent_object_name: &str,
    parent_alias: &str,
    relation_field_name: &str,
    with_deleted: bool,
    suffixes: &mut Suffixes,
    joins: &mut RelationJoins,
    parameters: &mut serde_json::Map<String, Value>,
) -> Result<(String, String), RunnerError> {
    let (_, relation, target) = schema.relation(parent_object_name, relation_field_name)?;
    if relation.relation_type != RelationType::ManyToOne {
        return Err(RunnerError::invalid_query(
            "GroupBy nested relation fields require a many-to-one relation",
        ));
    }
    let join_column = relation
        .join_column_name
        .as_deref()
        .ok_or_else(|| RunnerError::invalid_query("GroupBy relation field has no join column"))?;
    let target_alias = format!("{parent_alias}_{relation_field_name}");
    let mut conditions = vec![format!(
        "{}.{} = {}.{}",
        crate::query::repository::quote_identifier(parent_alias)?,
        crate::query::repository::quote_identifier(join_column)?,
        crate::query::repository::quote_identifier(&target_alias)?,
        crate::query::repository::quote_identifier("id")?
    )];
    if !with_deleted && target.shape.has_deleted_at_column {
        conditions.push(format!(
            "{}.{} IS NULL",
            crate::query::repository::quote_identifier(&target_alias)?,
            crate::query::repository::quote_identifier("deletedAt")?
        ));
    }
    if let Some(access) = row_access_filter_with_alias(
        pool,
        schema,
        &target.object.name_singular,
        crate::permissions::ObjectRecordsOperationType::Read,
        &target_alias,
        suffixes,
        true,
    )
    .await?
    {
        let access_expression = resolve_where_clauses(
            schema,
            &target.object.name_singular,
            &target_alias,
            &access.clauses,
        )?;
        if !access_expression.is_empty() {
            conditions.push(format!("({access_expression})"));
        }
        parameters.extend(access.params);
    }
    let join_sql = format!(
        "LEFT JOIN {}.{} AS {} ON {}",
        crate::query::repository::quote_identifier(&target.shape.schema_name)?,
        crate::query::repository::quote_identifier(&target.shape.table_name)?,
        crate::query::repository::quote_identifier(&target_alias)?,
        conditions.join(" AND ")
    );
    joins.add(target_alias.clone(), join_sql);

    Ok((target.object.name_singular.clone(), target_alias))
}

fn group_by_field_type(
    model: &super::base::ObjectModel,
    definition: &GroupByDefinition,
) -> Result<FieldMetadataType, RunnerError> {
    if let Some(sub_field_name) = definition.sub_field_name.as_deref() {
        return physical_field(model, &definition.field_name, Some(sub_field_name))
            .map(|(_, field_type)| field_type);
    }

    model
        .shape
        .relation(&definition.field_name)
        .and_then(|relation| relation.join_column_name.as_deref())
        .and_then(|join_column| model.shape.column(join_column))
        .map(|column| column.field_metadata_type)
        .map_or_else(
            || {
                physical_field(model, &definition.field_name, None)
                    .map(|(_, field_type)| field_type)
            },
            Ok,
        )
}
