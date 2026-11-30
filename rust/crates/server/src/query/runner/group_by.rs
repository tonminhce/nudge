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
use super::find_many::id_order;
use super::find_many::mask_channel_visibility_order_expressions;
use super::find_many::parse_order_by;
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
        None,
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
    record_order_by: Option<&Value>,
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
        record_order_by,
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
    record_order_by: Option<&Value>,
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
    let record_order_sql = if include_record_ids {
        let mut record_orders = parse_order_by(
            schema,
            object_name_singular,
            alias,
            record_order_by,
            &mut joins,
        )?;
        mask_channel_visibility_order_expressions(
            schema,
            object_name_singular,
            alias,
            &mut record_orders,
            &mut parameter_map,
        )?;
        record_orders.push(id_order(model, alias)?);
        record_orders
            .iter()
            .map(|order| {
                format!(
                    "{} {} {}",
                    order.expression,
                    order.order.order.as_str(),
                    order.order.nulls.as_str()
                )
            })
            .collect::<Vec<_>>()
            .join(", ")
    } else {
        String::new()
    };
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
            "jsonb_agg({}.{}::text ORDER BY {record_order_sql}) AS {}",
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
                let term = match &order.target {
                    GroupByOrderTarget::Dimension(index) => {
                        let expression = expressions.get(*index).ok_or_else(|| {
                            RunnerError::invalid_query("Unknown groupBy order field")
                        })?;
                        dimension_order_expression(&definitions[*index], expression)
                    }
                    GroupByOrderTarget::Aggregate(name) if name == "totalCount" => {
                        crate::query::repository::quote_identifier(&total_count_alias)?
                    }
                    GroupByOrderTarget::Aggregate(name) => {
                        let alias = aggregates
                            .iter()
                            .find(|aggregate| aggregate_result_name(aggregate) == *name)
                            .map(aggregate_result_name)
                            .map(|name| super::base::column_result_alias(alias, &name))
                            .ok_or_else(|| {
                                RunnerError::invalid_query("Unknown groupBy aggregate order field")
                            })?;
                        crate::query::repository::quote_identifier(&alias)?
                    }
                };
                let (direction, nulls) = match order.direction {
                    OrderByDirection::AscNullsFirst => ("ASC", "NULLS FIRST"),
                    OrderByDirection::AscNullsLast => ("ASC", "NULLS LAST"),
                    OrderByDirection::DescNullsFirst => ("DESC", "NULLS FIRST"),
                    OrderByDirection::DescNullsLast => ("DESC", "NULLS LAST"),
                };

                Ok(format!("{term} {direction} {nulls}"))
            })
            .collect::<Result<Vec<_>, RunnerError>>()?
            .join(", ")
    } else {
        let default_term = expressions
            .first()
            .map(|expression| dimension_order_expression(&definitions[0], expression))
            .map(Ok)
            .unwrap_or_else(|| crate::query::repository::quote_identifier(&total_count_alias))?;
        format!("{default_term} ASC NULLS LAST")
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

fn dimension_order_expression(definition: &GroupByDefinition, expression: &str) -> String {
    match definition.granularity {
        Granularity::DayOfTheWeek => {
            const DAYS: [&str; 7] = [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ];
            let start = match definition.week_start_day.as_deref() {
                Some("SUNDAY") => 6,
                Some("SATURDAY") => 5,
                _ => 0,
            };
            let arms = (0..7)
                .map(|offset| format!("WHEN '{}' THEN {}", DAYS[(start + offset) % 7], offset + 1))
                .collect::<Vec<_>>()
                .join(" ");

            format!("CASE {expression} {arms} END")
        }
        Granularity::MonthOfTheYear => {
            const MONTHS: [&str; 12] = [
                "January",
                "February",
                "March",
                "April",
                "May",
                "June",
                "July",
                "August",
                "September",
                "October",
                "November",
                "December",
            ];
            let arms = MONTHS
                .iter()
                .enumerate()
                .map(|(index, month)| format!("WHEN '{month}' THEN {}", index + 1))
                .collect::<Vec<_>>()
                .join(" ");

            format!("CASE {expression} {arms} END")
        }
        _ => expression.to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn definition(granularity: Granularity, week_start_day: Option<&str>) -> GroupByDefinition {
        GroupByDefinition {
            field_name: String::from("createdAt"),
            granularity,
            week_start_day: week_start_day.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn day_and_month_dimension_orders_follow_the_calendar() {
        let expression = "TRIM(TO_CHAR(\"person\".\"createdAt\", 'TMDay'))";

        assert_eq!(
            dimension_order_expression(&definition(Granularity::DayOfTheWeek, None), expression),
            "CASE TRIM(TO_CHAR(\"person\".\"createdAt\", 'TMDay')) WHEN 'Monday' THEN 1 WHEN 'Tuesday' THEN 2 WHEN 'Wednesday' THEN 3 WHEN 'Thursday' THEN 4 WHEN 'Friday' THEN 5 WHEN 'Saturday' THEN 6 WHEN 'Sunday' THEN 7 END"
        );
        assert_eq!(
            dimension_order_expression(
                &definition(Granularity::DayOfTheWeek, Some("SUNDAY")),
                expression
            ),
            "CASE TRIM(TO_CHAR(\"person\".\"createdAt\", 'TMDay')) WHEN 'Sunday' THEN 1 WHEN 'Monday' THEN 2 WHEN 'Tuesday' THEN 3 WHEN 'Wednesday' THEN 4 WHEN 'Thursday' THEN 5 WHEN 'Friday' THEN 6 WHEN 'Saturday' THEN 7 END"
        );
        assert_eq!(
            dimension_order_expression(
                &definition(Granularity::DayOfTheWeek, Some("SATURDAY")),
                expression
            ),
            "CASE TRIM(TO_CHAR(\"person\".\"createdAt\", 'TMDay')) WHEN 'Saturday' THEN 1 WHEN 'Sunday' THEN 2 WHEN 'Monday' THEN 3 WHEN 'Tuesday' THEN 4 WHEN 'Wednesday' THEN 5 WHEN 'Thursday' THEN 6 WHEN 'Friday' THEN 7 END"
        );

        let month_expression = "TRIM(TO_CHAR(\"person\".\"createdAt\", 'TMMonth'))";

        assert_eq!(
            dimension_order_expression(
                &definition(Granularity::MonthOfTheYear, None),
                month_expression
            ),
            "CASE TRIM(TO_CHAR(\"person\".\"createdAt\", 'TMMonth')) WHEN 'January' THEN 1 WHEN 'February' THEN 2 WHEN 'March' THEN 3 WHEN 'April' THEN 4 WHEN 'May' THEN 5 WHEN 'June' THEN 6 WHEN 'July' THEN 7 WHEN 'August' THEN 8 WHEN 'September' THEN 9 WHEN 'October' THEN 10 WHEN 'November' THEN 11 WHEN 'December' THEN 12 END"
        );

        assert_eq!(
            dimension_order_expression(&definition(Granularity::Month, None), month_expression),
            month_expression
        );
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::query::repository::build_insert_rows;
    use crate::query::repository::build_insert_statement;
    use crate::query::repository::quote_identifier;
    use crate::query::runner::test_support;
    use crate::query::runner::test_support::insert_rows;
    use serde_json::json;
    use uuid::Uuid;

    async fn ids_in_order(
        pool: &sqlx::PgPool,
        shape: &crate::query::repository::table_shape::TableShape,
        order_by: &str,
    ) -> Vec<Uuid> {
        let sql = format!(
            "SELECT id FROM {}.{} ORDER BY {order_by}",
            quote_identifier(&shape.schema_name).expect("quoted schema"),
            quote_identifier(&shape.table_name).expect("quoted table"),
        );

        sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(sql))
            .fetch_all(pool)
            .await
            .expect("person ids in the requested order")
    }

    #[tokio::test]
    async fn group_by_record_ids_rank_by_the_record_order_before_the_page_cut() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("group by database tests require the isolated workspace test database");

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded group by ordering workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let person_shape = schema.object("person").expect("person").shape.clone();
        let raw_people = (1..=12)
            .map(|index| {
                format!(r#"{{"name": {{"firstName": "p{index:02}"}}, "jobTitle": "Eng"}}"#)
            })
            .collect::<Vec<_>>();
        let rows = build_insert_rows(
            &person_shape,
            &raw_people
                .iter()
                .map(|record| test_support::record(record))
                .collect::<Vec<_>>(),
        )
        .expect("person rows");
        let insert_sql = build_insert_statement(
            &person_shape,
            &rows.column_names,
            &rows.rows,
            &["id".to_string()],
            false,
        )
        .expect("person insert statement");
        assert_eq!(
            insert_rows(
                &seeded.state,
                &person_shape,
                &insert_sql,
                &rows.parameters,
                &rows.column_names,
            )
            .await
            .len(),
            12,
            "twelve people share one group"
        );
        let definitions = [GroupByDefinition {
            field_name: String::from("jobTitle"),
            sub_field_name: None,
            relation_target_field_name: None,
            relation_target_sub_field_name: None,
            granularity: Granularity::None,
            week_start_day: None,
            should_unnest: None,
            time_zone: None,
        }];

        let descending = group_by_with_options(
            &seeded.state.core_pool,
            &schema,
            "person",
            None,
            false,
            &definitions,
            &[],
            None,
            None,
            &[],
            true,
            Some(&json!({"name": {"firstName": "DescNullsLast"}})),
        )
        .await
        .expect("group by ordered by record field");
        assert_eq!(descending.len(), 1, "one jobTitle group");
        assert_eq!(
            descending[0].record_ids,
            ids_in_order(
                &seeded.state.core_pool,
                &person_shape,
                "\"nameFirstName\" DESC",
            )
            .await,
            "the published ids follow orderByForRecords, not insertion order"
        );

        let ascending = group_by_with_options(
            &seeded.state.core_pool,
            &schema,
            "person",
            None,
            false,
            &definitions,
            &[],
            None,
            None,
            &[],
            true,
            Some(&json!({"name": {"firstName": "AscNullsLast"}})),
        )
        .await
        .expect("group by ordered ascending by record field");
        assert_eq!(
            ascending[0].record_ids,
            ids_in_order(
                &seeded.state.core_pool,
                &person_shape,
                "\"nameFirstName\" ASC",
            )
            .await,
            "the direction is honoured"
        );

        let first = group_by_with_options(
            &seeded.state.core_pool,
            &schema,
            "person",
            None,
            false,
            &definitions,
            &[],
            None,
            None,
            &[],
            true,
            None,
        )
        .await
        .expect("group by without a record order");
        let second = group_by_with_options(
            &seeded.state.core_pool,
            &schema,
            "person",
            None,
            false,
            &definitions,
            &[],
            None,
            None,
            &[],
            true,
            None,
        )
        .await
        .expect("repeated group by without a record order");
        assert_eq!(
            first[0].record_ids,
            ids_in_order(&seeded.state.core_pool, &person_shape, "\"id\" ASC").await,
            "an unordered record list still ranks by the id tie-breaker"
        );
        assert_eq!(
            first[0].record_ids, second[0].record_ids,
            "the ranking is stable across calls, so an offset cannot repeat or drop a record"
        );
        assert_eq!(first[0].record_ids.len(), 12);

        test_support::drop_workspace(&seeded).await;
    }

    fn created_at_definition(granularity: Granularity) -> GroupByDefinition {
        GroupByDefinition {
            field_name: String::from("createdAt"),
            granularity,
            time_zone: Some(String::from("UTC")),
            ..Default::default()
        }
    }

    async fn group_keys(
        seeded: &test_support::SeededWorkspace,
        schema: &crate::query::runner::RunnerSchema,
        definition: GroupByDefinition,
        order_by: &[GroupByOrder],
    ) -> Vec<Value> {
        group_by_with_options(
            &seeded.state.core_pool,
            schema,
            "person",
            None,
            false,
            &[definition],
            &[],
            None,
            None,
            order_by,
            false,
            None,
        )
        .await
        .expect("chronological group rows")
        .into_iter()
        .map(|row| row.group_key)
        .collect()
    }

    #[tokio::test]
    async fn group_by_orders_day_of_week_and_month_of_year_chronologically() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("group by database tests require the isolated workspace test database");

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded chronological workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let person_shape = schema.object("person").expect("person").shape.clone();
        let raw_people = [
            r#"{"name": {"firstName": "w0"}}"#,
            r#"{"name": {"firstName": "w1"}}"#,
            r#"{"name": {"firstName": "w2"}}"#,
            r#"{"name": {"firstName": "w3"}}"#,
        ];
        let rows = build_insert_rows(
            &person_shape,
            &raw_people
                .iter()
                .map(|record| test_support::record(record))
                .collect::<Vec<_>>(),
        )
        .expect("person rows");
        let insert_sql = build_insert_statement(
            &person_shape,
            &rows.column_names,
            &rows.rows,
            &["id".to_string()],
            false,
        )
        .expect("person insert statement");

        assert_eq!(
            insert_rows(
                &seeded.state,
                &person_shape,
                &insert_sql,
                &rows.parameters,
                &rows.column_names,
            )
            .await
            .len(),
            4
        );

        for (name, created_at) in [
            ("w0", "2026-01-07"),
            ("w1", "2026-01-05"),
            ("w2", "2026-01-09"),
            ("w3", "2026-02-10"),
        ] {
            sqlx::query(sqlx::AssertSqlSafe(format!(
                "UPDATE {}.{} SET \"createdAt\" = '{created_at}T12:00:00Z'::timestamptz \
                 WHERE \"nameFirstName\" = '{name}'",
                quote_identifier(&person_shape.schema_name).expect("schema"),
                quote_identifier(&person_shape.table_name).expect("table"),
            )))
            .execute(&seeded.state.core_pool)
            .await
            .expect("createdAt update");
        }

        let days = group_keys(
            &seeded,
            &schema,
            created_at_definition(Granularity::DayOfTheWeek),
            &[],
        )
        .await;

        assert_eq!(
            days,
            vec![
                json!(["Monday"]),
                json!(["Tuesday"]),
                json!(["Wednesday"]),
                json!(["Friday"])
            ],
            "an unordered day-of-the-week group still follows the calendar, not the alphabet"
        );

        let descending = group_keys(
            &seeded,
            &schema,
            created_at_definition(Granularity::DayOfTheWeek),
            &[GroupByOrder {
                target: GroupByOrderTarget::Dimension(0),
                direction: OrderByDirection::DescNullsLast,
            }],
        )
        .await;

        assert_eq!(
            descending,
            vec![
                json!(["Friday"]),
                json!(["Wednesday"]),
                json!(["Tuesday"]),
                json!(["Monday"])
            ],
            "an explicit day-of-the-week order reverses the calendar"
        );

        let months = group_keys(
            &seeded,
            &schema,
            created_at_definition(Granularity::MonthOfTheYear),
            &[],
        )
        .await;

        assert_eq!(months, vec![json!(["January"]), json!(["February"])]);

        test_support::drop_workspace(&seeded).await;
    }
}
