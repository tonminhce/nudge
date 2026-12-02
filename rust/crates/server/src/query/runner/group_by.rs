use chrono::Timelike;
use serde_json::json;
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
use super::permissions::validate_group_by_read;
use super::permissions::validate_named_read;
use super::rls::attach_relation_access_conditions;
use super::rls::attach_relation_join_access_conditions;
use super::rls::row_access_filter;
use super::rls::row_access_filter_with_alias;
use super::RunnerError;

pub const DEFAULT_NUMBER_OF_GROUPS_LIMIT: usize = 50;
pub const DEFAULT_RECORDS_PER_GROUP_LIMIT: usize = 10;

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

struct GroupByProjection<'a> {
    object_alias: &'a str,
    aggregates: &'a [Aggregate],
    group_key_aliases: &'a [String],
    total_count_alias: &'a str,
    record_ids_alias: &'a str,
}

#[derive(sqlx::FromRow)]
struct GroupByViewRow {
    object_metadata_id: uuid::Uuid,
    visibility: String,
    created_by_user_workspace_id: Option<uuid::Uuid>,
    any_field_filter_value: Option<String>,
}

#[derive(sqlx::FromRow)]
struct GroupByViewFilterRow {
    id: uuid::Uuid,
    field_metadata_id: uuid::Uuid,
    operand: String,
    value: Value,
    view_filter_group_id: Option<uuid::Uuid>,
    position: f64,
    sub_field_name: Option<String>,
    relation_target_field_metadata_id: Option<uuid::Uuid>,
}

#[derive(sqlx::FromRow)]
struct GroupByViewFilterGroupRow {
    id: uuid::Uuid,
    parent_view_filter_group_id: Option<uuid::Uuid>,
    logical_operator: String,
    position: f64,
}

pub async fn merge_group_by_view_filter(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name: &str,
    view_id: &str,
    filter: Option<Value>,
) -> Result<Option<Value>, RunnerError> {
    let view_id = uuid::Uuid::parse_str(view_id)
        .map_err(|_| RunnerError::invalid_query("viewId must be a UUID"))?;
    let model = schema.object(object_name)?;
    let view = sqlx::query_as::<_, GroupByViewRow>(
        "SELECT \"objectMetadataId\" AS object_metadata_id, visibility::text AS visibility, \
         \"createdByUserWorkspaceId\" AS created_by_user_workspace_id, \
         \"anyFieldFilterValue\" AS any_field_filter_value \
         FROM core.\"view\" WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(view_id)
    .bind(model.object.workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(RunnerError::database)?
    .ok_or_else(|| RunnerError::invalid_query("viewId was not found"))?;
    if view.object_metadata_id != model.object.id
        || (view.visibility != "WORKSPACE"
            && !(view.visibility == "UNLISTED"
                && schema.user_workspace_id().is_some()
                && view.created_by_user_workspace_id == schema.user_workspace_id()))
    {
        return Err(RunnerError::permission_denied(
            "The requested view is not available to this user",
        ));
    }

    let filters = sqlx::query_as::<_, GroupByViewFilterRow>(
        "SELECT id, \"fieldMetadataId\" AS field_metadata_id, operand::text AS operand, value, \
         \"viewFilterGroupId\" AS view_filter_group_id, \
         COALESCE(\"positionInViewFilterGroup\", 0)::double precision AS position, \
         \"subFieldName\" AS sub_field_name, \
         \"relationTargetFieldMetadataId\" AS relation_target_field_metadata_id \
         FROM core.\"viewFilter\" WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 \
         AND \"deletedAt\" IS NULL ORDER BY COALESCE(\"positionInViewFilterGroup\", 0), id",
    )
    .bind(view_id)
    .bind(model.object.workspace_id)
    .fetch_all(pool)
    .await
    .map_err(RunnerError::database)?;
    let groups = sqlx::query_as::<_, GroupByViewFilterGroupRow>(
        "SELECT id, \"parentViewFilterGroupId\" AS parent_view_filter_group_id, \
         \"logicalOperator\"::text AS logical_operator, \
         COALESCE(\"positionInViewFilterGroup\", 0)::double precision AS position \
         FROM core.\"viewFilterGroup\" WHERE \"viewId\" = $1 AND \"workspaceId\" = $2 \
         AND \"deletedAt\" IS NULL ORDER BY COALESCE(\"positionInViewFilterGroup\", 0), id",
    )
    .bind(view_id)
    .bind(model.object.workspace_id)
    .fetch_all(pool)
    .await
    .map_err(RunnerError::database)?;

    let mapped_filters = filters
        .iter()
        .map(|filter| {
            Ok((
                filter.id,
                filter.view_filter_group_id,
                filter.position,
                build_group_by_view_filter(schema, model, filter)?,
            ))
        })
        .collect::<Result<Vec<_>, RunnerError>>()?;
    let mut visited = std::collections::HashSet::new();
    let mut view_filters = mapped_filters
        .iter()
        .filter(|(_, group_id, _, _)| group_id.is_none())
        .map(|(_, _, _, filter)| filter.clone())
        .collect::<Vec<_>>();
    let roots = groups
        .iter()
        .filter(|group| group.parent_view_filter_group_id.is_none())
        .collect::<Vec<_>>();
    for root in roots {
        view_filters.push(build_group_by_view_filter_group(
            root.id,
            &groups,
            &mapped_filters,
            &mut visited,
        )?);
    }
    if visited.len() != groups.len() {
        return Err(RunnerError::invalid_query(
            "view filter groups contain unresolved or cyclic parents",
        ));
    }
    if mapped_filters.iter().any(|(_, group_id, _, _)| {
        group_id.is_some_and(|id| !groups.iter().any(|group| group.id == id))
    }) {
        return Err(RunnerError::invalid_query(
            "view filters contain an unresolved filter group",
        ));
    }

    let mut view_filters = view_filters;
    if let Some(filter_value) = view.any_field_filter_value.as_deref() {
        if !filter_value.is_empty() {
            if let Some(filter) = build_any_field_view_filter(schema, model, filter_value) {
                view_filters.push(filter);
            }
        }
    }
    let view_filter = combine_view_filter_values(view_filters);
    Ok(combine_view_filter_values(
        [filter, view_filter].into_iter().flatten().collect(),
    ))
}

fn build_group_by_view_filter(
    schema: &RunnerSchema,
    model: &super::base::ObjectModel,
    filter: &GroupByViewFilterRow,
) -> Result<Value, RunnerError> {
    let field = schema
        .field_metadata(filter.field_metadata_id)
        .filter(|field| field.object_metadata_id == model.object.id)
        .ok_or_else(|| RunnerError::invalid_query("view filter field was not found"))?;
    let value = view_filter_value(field.field_type, &filter.operand, &filter.value)?;
    let direct = view_filter_expression(&field.name, filter.sub_field_name.as_deref(), value);
    let Some(target_field_id) = filter.relation_target_field_metadata_id else {
        if matches!(
            field.field_type,
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation
        ) {
            return Err(RunnerError::invalid_query(
                "relation view filters require a target field",
            ));
        }
        return Ok(complete_view_filter_expression(
            &filter.operand,
            direct,
            view_filter_expression(
                &field.name,
                filter.sub_field_name.as_deref(),
                json!({"is": "NULL"}),
            ),
        ));
    };
    if !matches!(
        field.field_type,
        FieldMetadataType::Relation | FieldMetadataType::MorphRelation
    ) {
        return Err(RunnerError::invalid_query(
            "relation target view filter is attached to a non-relation field",
        ));
    }
    let (_, _, target) = schema.relation(&model.object.name_singular, &field.name)?;
    let target_field = schema
        .field_metadata(target_field_id)
        .filter(|target_field| target_field.object_metadata_id == target.object.id)
        .ok_or_else(|| RunnerError::invalid_query("view filter target field was not found"))?;
    let target_value = view_filter_value(target_field.field_type, &filter.operand, &filter.value)?;
    let relation_filter = json!({
        field.name.clone(): view_filter_expression(
            &target_field.name,
            filter.sub_field_name.as_deref(),
            target_value,
        )
    });
    let null_relation_filter = json!({
        field.name.clone(): view_filter_expression(
            &target_field.name,
            filter.sub_field_name.as_deref(),
            json!({"is": "NULL"}),
        )
    });
    Ok(complete_view_filter_expression(
        &filter.operand,
        relation_filter,
        null_relation_filter,
    ))
}

fn complete_view_filter_expression(
    operand: &str,
    expression: Value,
    null_expression: Value,
) -> Value {
    match operand {
        "DOES_NOT_CONTAIN" => json!({"not": expression}),
        "IS_NOT" => json!({
            "or": [
                expression,
                null_expression
            ]
        }),
        _ => expression,
    }
}

fn view_filter_expression(field_name: &str, sub_field_name: Option<&str>, value: Value) -> Value {
    if let Some(conditions) = value.get("and").and_then(Value::as_array) {
        return json!({
            "and": conditions
                .iter()
                .map(|condition| view_filter_expression(field_name, sub_field_name, condition.clone()))
                .collect::<Vec<_>>()
        });
    }
    let value = match sub_field_name {
        Some(sub_field_name) => json!({sub_field_name: value}),
        None => value,
    };
    json!({field_name: value})
}

fn build_any_field_view_filter(
    schema: &RunnerSchema,
    model: &super::base::ObjectModel,
    filter_value: &str,
) -> Option<Value> {
    let filter_value = filter_value.trim();
    if filter_value.is_empty() {
        return None;
    }
    let mut filters = Vec::new();
    for field in model.fields_by_name.values() {
        if schema.is_field_unreadable(model.object.id, field.id) {
            continue;
        }
        match field.field_type {
            FieldMetadataType::Text => filters.push(json!({
                field.name.clone(): {"ilike": format!("%{filter_value}%")}
            })),
            FieldMetadataType::Number | FieldMetadataType::Numeric | FieldMetadataType::Rating => {
                if let Ok(value) = serde_json::from_str::<Value>(filter_value) {
                    if value.is_number() {
                        filters.push(json!({field.name.clone(): {"eq": value}}));
                    }
                }
            }
            FieldMetadataType::Boolean => {
                if let Ok(value) = filter_value.parse::<bool>() {
                    filters.push(json!({field.name.clone(): {"eq": value}}));
                }
            }
            FieldMetadataType::Array | FieldMetadataType::MultiSelect | FieldMetadataType::Select => {
                let values = field
                    .options
                    .as_ref()
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(|option| {
                        let value = option.get("value")?.as_str()?;
                        let label = option.get("label").and_then(Value::as_str).unwrap_or(value);
                        (label.to_lowercase().contains(&filter_value.to_lowercase())
                            || value.to_lowercase().contains(&filter_value.to_lowercase()))
                        .then(|| Value::String(value.to_string()))
                    })
                    .collect::<Vec<_>>();
                if !values.is_empty() {
                    filters.push(json!({field.name.clone(): {"containsAny": values}}));
                }
                if field.field_type == FieldMetadataType::Array {
                    filters.push(json!({
                        field.name.clone(): {"containsAny": [filter_value]}
                    }));
                }
            }
            FieldMetadataType::Currency => {
                if let Ok(amount) = filter_value.parse::<f64>() {
                    if amount.is_finite() {
                        filters.push(json!({
                            field.name.clone(): {
                                "amountMicros": {"eq": (amount * 1_000_000.0).round() as i64}
                            }
                        }));
                    }
                }
            }
            field_type
                if crate::workspace_migrations::column_defs::composite_types::is_composite_field_metadata_type(
                    crate::workspace_migrations::runner::ddl_field_type(field_type),
                ) =>
            {
                for column in model.shape.columns.iter().filter(|column| {
                    column.composite_parent_field_name.as_deref() == Some(field.name.as_str())
                        && column.field_metadata_type == FieldMetadataType::Text
                }) {
                    let sub_field_name = column
                        .column_name
                        .strip_prefix(&field.name)
                        .map(super::base::lowercase_first)
                        .unwrap_or_else(|| column.column_name.clone());
                    filters.push(json!({
                        field.name.clone(): {
                            sub_field_name: {"ilike": format!("%{filter_value}%")}
                        }
                    }));
                }
            }
            _ => {}
        }
    }

    (!filters.is_empty()).then(|| json!({"or": filters}))
}

fn view_filter_value(
    field_type: FieldMetadataType,
    operand: &str,
    value: &Value,
) -> Result<Value, RunnerError> {
    if operand == "IS_EMPTY" {
        return Ok(
            if matches!(
                field_type,
                FieldMetadataType::Array | FieldMetadataType::MultiSelect
            ) {
                json!({"isEmptyArray": true})
            } else {
                json!({"is": "NULL"})
            },
        );
    }
    if operand == "IS_NOT_EMPTY" {
        return Ok(
            if matches!(
                field_type,
                FieldMetadataType::Array | FieldMetadataType::MultiSelect
            ) {
                json!({"isEmptyArray": false})
            } else {
                json!({"is": "NOT_NULL"})
            },
        );
    }
    if operand == "IS_NOT_NULL" {
        return Ok(json!({"is": "NOT_NULL"}));
    }
    if operand == "IS_RELATIVE" {
        if !matches!(
            field_type,
            FieldMetadataType::Date | FieldMetadataType::DateTime
        ) {
            return Err(RunnerError::invalid_query(
                "relative view filters require a date field",
            ));
        }
        return crate::query::runner::rls::resolve_relative_date_filter(
            value,
            field_type == FieldMetadataType::DateTime,
        );
    }
    if matches!(operand, "IS_IN_PAST" | "IS_IN_FUTURE" | "IS_TODAY") {
        return view_filter_relative_now(field_type, operand);
    }
    let string_value = value
        .as_str()
        .map(str::to_string)
        .unwrap_or_else(|| value.to_string());
    let scalar_value = match field_type {
        FieldMetadataType::Boolean => Value::Bool(string_value.parse().map_err(|_| {
            RunnerError::invalid_query("view filter contains an invalid boolean value")
        })?),
        FieldMetadataType::Number | FieldMetadataType::Numeric | FieldMetadataType::Rating => {
            serde_json::from_str::<Value>(&string_value)
                .map_err(|_| RunnerError::invalid_query("view filter contains an invalid number"))?
        }
        FieldMetadataType::Array | FieldMetadataType::MultiSelect => {
            serde_json::from_str::<Value>(&string_value)
                .unwrap_or_else(|_| Value::Array(vec![Value::String(string_value.clone())]))
        }
        _ => Value::String(string_value.clone()),
    };
    if field_type == FieldMetadataType::DateTime && operand == "IS" {
        let date = view_filter_date_value(&string_value)?;
        let start = date
            .and_hms_opt(0, 0, 0)
            .ok_or_else(|| RunnerError::invalid_query("view filter date is invalid"))?
            .and_utc();
        let end = date
            .succ_opt()
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .ok_or_else(|| RunnerError::invalid_query("view filter date is invalid"))?
            .and_utc();
        return Ok(json!({
            "and": [
                {"gte": start.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)},
                {"lt": end.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)}
            ]
        }));
    }
    let operator = match operand {
        "IS" => "eq",
        "IS_NOT" => "neq",
        "CONTAINS"
            if matches!(
                field_type,
                FieldMetadataType::Array | FieldMetadataType::MultiSelect
            ) =>
        {
            "containsAny"
        }
        "CONTAINS" => "ilike",
        "DOES_NOT_CONTAIN" => "ilike",
        "LESS_THAN_OR_EQUAL" => "lte",
        "GREATER_THAN_OR_EQUAL" => "gte",
        "IS_BEFORE" => "lt",
        "IS_AFTER" => "gte",
        _ => {
            return Err(RunnerError::invalid_query(
                "view filter operand is unsupported",
            ))
        }
    };
    let operator_value =
        if operator == "ilike" && matches!(operand, "CONTAINS" | "DOES_NOT_CONTAIN") {
            Value::String(format!("%{string_value}%"))
        } else {
            scalar_value
        };
    Ok(json!({operator: operator_value}))
}

fn view_filter_date_value(value: &str) -> Result<chrono::NaiveDate, RunnerError> {
    if let Ok(date) = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d") {
        return Ok(date);
    }
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|instant| instant.date_naive())
        .map_err(|_| RunnerError::invalid_query("view filter date is invalid"))
}

fn view_filter_relative_now(
    field_type: FieldMetadataType,
    operand: &str,
) -> Result<Value, RunnerError> {
    if !matches!(
        field_type,
        FieldMetadataType::Date | FieldMetadataType::DateTime
    ) {
        return Err(RunnerError::invalid_query(
            "date-relative view filters require a date field",
        ));
    }
    let now = chrono::Utc::now();
    if field_type == FieldMetadataType::Date {
        let today = now.date_naive();
        return Ok(match operand {
            "IS_IN_PAST" => json!({"lt": today.to_string()}),
            "IS_IN_FUTURE" => json!({"gte": today.to_string()}),
            "IS_TODAY" => json!({"eq": today.to_string()}),
            _ => {
                return Err(RunnerError::invalid_query(
                    "date-relative view filter is invalid",
                ))
            }
        });
    }
    let now = now
        .with_second(0)
        .and_then(|now| now.with_nanosecond(0))
        .ok_or_else(|| RunnerError::invalid_query("view filter instant is invalid"))?;
    let now_string = now.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    match operand {
        "IS_IN_PAST" => Ok(json!({"lt": now_string})),
        "IS_IN_FUTURE" => Ok(json!({"gt": now_string})),
        "IS_TODAY" => {
            let date = now.date_naive();
            let start = date
                .and_hms_opt(0, 0, 0)
                .ok_or_else(|| RunnerError::invalid_query("view filter date is invalid"))?
                .and_utc();
            let end = date
                .succ_opt()
                .and_then(|date| date.and_hms_opt(0, 0, 0))
                .ok_or_else(|| RunnerError::invalid_query("view filter date is invalid"))?
                .and_utc();
            Ok(json!({
                "and": [
                    {"gte": start.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)},
                    {"lt": end.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)}
                ]
            }))
        }
        _ => Err(RunnerError::invalid_query(
            "date-relative view filter is invalid",
        )),
    }
}

fn build_group_by_view_filter_group(
    group_id: uuid::Uuid,
    groups: &[GroupByViewFilterGroupRow],
    filters: &[(uuid::Uuid, Option<uuid::Uuid>, f64, Value)],
    visited: &mut std::collections::HashSet<uuid::Uuid>,
) -> Result<Value, RunnerError> {
    if !visited.insert(group_id) {
        return Err(RunnerError::invalid_query(
            "view filter groups contain a cycle",
        ));
    }
    let group = groups
        .iter()
        .find(|group| group.id == group_id)
        .ok_or_else(|| RunnerError::invalid_query("view filter group was not found"))?;
    let mut children = filters
        .iter()
        .filter(|(_, parent, _, _)| *parent == Some(group_id))
        .collect::<Vec<_>>();
    children.sort_by(|left, right| left.2.total_cmp(&right.2).then(left.0.cmp(&right.0)));
    let mut values = children
        .into_iter()
        .map(|(_, _, _, filter)| filter.clone())
        .collect::<Vec<_>>();
    let mut child_groups = groups
        .iter()
        .filter(|child| child.parent_view_filter_group_id == Some(group_id))
        .collect::<Vec<_>>();
    child_groups.sort_by(|left, right| {
        left.position
            .total_cmp(&right.position)
            .then(left.id.cmp(&right.id))
    });
    for child in child_groups {
        values.push(build_group_by_view_filter_group(
            child.id, groups, filters, visited,
        )?);
    }
    let operator = match group.logical_operator.as_str() {
        "AND" => "and",
        "OR" => "or",
        _ => {
            return Err(RunnerError::invalid_query(
                "view filter group operator is invalid",
            ))
        }
    };
    Ok(json!({operator: values}))
}

fn combine_view_filter_values(values: Vec<Value>) -> Option<Value> {
    match values.len() {
        0 => None,
        1 => values.into_iter().next(),
        _ => Some(json!({"and": values})),
    }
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
        0,
        DEFAULT_RECORDS_PER_GROUP_LIMIT,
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
    offset_for_records: usize,
    records_per_group: usize,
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
        offset_for_records,
        records_per_group,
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
    offset_for_records: usize,
    records_per_group: usize,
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
    validate_group_by_read(schema, model, definitions, aggregates)?;
    super::permissions::validate_order_read(schema, model, record_order_by)?;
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
    for (index, definition) in definitions.iter().enumerate() {
        let (source_alias, column_name, field_type) = if let Some(target_field_name) =
            definition.relation_target_field_name.as_deref()
        {
            let (_, _, target) = schema.relation(object_name_singular, &definition.field_name)?;
            let source_object_name = target.object.name_singular.clone();
            let source_alias = format!("{alias}_{}", definition.field_name);
            let target_model = schema.object(&source_object_name)?;
            let (column_name, field_type) = physical_field(
                target_model,
                target_field_name,
                definition.relation_target_sub_field_name.as_deref(),
            )?;
            (source_alias, column_name, field_type)
        } else {
            let (column_name, field_type) = physical_field(
                model,
                &definition.field_name,
                definition.sub_field_name.as_deref(),
            )?;
            (alias.to_string(), column_name, field_type)
        };
        if definition.relation_target_field_name.is_some() {
            let _ = add_group_by_relation_join(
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
        }
        if should_unnest_group_by_field(field_type, definition) {
            add_group_by_unnest_join(
                &mut joins,
                &source_alias,
                index,
                &quoted_column(&source_alias, &column_name)?,
            )?;
        }
        validate_definition(
            pool,
            schema,
            model,
            definition,
            definition.time_zone.as_deref().or(timezone),
        )
        .await?;
    }
    collect_filter_relation_joins(schema, object_name_singular, alias, filter, &mut joins)?;
    let mut record_orders = if include_record_ids {
        parse_order_by(
            schema,
            object_name_singular,
            alias,
            record_order_by,
            &mut joins,
        )?
    } else {
        Vec::new()
    };
    if include_record_ids {
        mask_channel_visibility_order_expressions(
            schema,
            object_name_singular,
            alias,
            &mut record_orders,
            &mut parameter_map,
        )?;
        if !record_orders
            .iter()
            .any(|order| order.spec.path.len() == 1 && order.spec.path[0] == "id")
        {
            record_orders.push(id_order(model, alias)?);
        }
    }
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

    for (index, definition) in definitions.iter().enumerate() {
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
                let group_expression = if should_unnest_group_by_field(field_type, definition) {
                    format!(
                        "({})::text",
                        quoted_column(&group_by_unnest_alias(&child_alias, index), "value")?
                    )
                } else {
                    group_expression_for_column(
                        &column,
                        field_type,
                        definition,
                        effective_timezone,
                    )?
                };
                (
                    group_expression,
                    child_object_name,
                    child_alias,
                    target_field_name.to_string(),
                )
            } else {
                let (_, field_type) = physical_field(
                    model,
                    &definition.field_name,
                    definition.sub_field_name.as_deref(),
                )?;
                let group_expression = if should_unnest_group_by_field(field_type, definition) {
                    format!(
                        "({})::text",
                        quoted_column(&group_by_unnest_alias(alias, index), "value")?
                    )
                } else {
                    group_expression(model, alias, definition, effective_timezone)?
                };
                (
                    group_expression,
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
    let ranked_dimension_aliases = group_key_aliases.clone();
    let output_dimension_expressions = if include_record_ids {
        ranked_dimension_aliases
            .iter()
            .map(|name| quoted_column(alias, name))
            .collect::<Result<Vec<_>, _>>()?
    } else {
        expressions.clone()
    };
    let mut select_parts = Vec::new();

    for (expression, result_alias) in output_dimension_expressions.iter().zip(&group_key_aliases) {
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
        let record_order_sql = record_orders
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
            .join(", ");
        let dimension_projection = expressions
            .iter()
            .zip(&ranked_dimension_aliases)
            .map(|(expression, result_alias)| {
                Ok(format!(
                    "{expression} AS {}",
                    crate::query::repository::quote_identifier(result_alias)?
                ))
            })
            .collect::<Result<Vec<_>, RunnerError>>()?;
        let partition_by = if expressions.is_empty() {
            String::new()
        } else {
            format!("PARTITION BY {} ", expressions.join(", "))
        };
        let record_rank_alias = "__groupByRecordRank";
        let page_end = offset_for_records.saturating_add(records_per_group);
        let aggregate_order = format!(
            " ORDER BY {}.{}",
            crate::query::repository::quote_identifier(alias)?,
            crate::query::repository::quote_identifier(record_rank_alias)?
        );
        select_parts.push(format!(
            "jsonb_agg({}.{}::text{aggregate_order}) FILTER (WHERE {}.{} > {offset_for_records} AND {}.{} <= {page_end}) AS {}",
            crate::query::repository::quote_identifier(alias)?,
            crate::query::repository::quote_identifier("id")?,
            crate::query::repository::quote_identifier(alias)?,
            crate::query::repository::quote_identifier(record_rank_alias)?,
            crate::query::repository::quote_identifier(alias)?,
            crate::query::repository::quote_identifier(record_rank_alias)?,
            crate::query::repository::quote_identifier(&record_ids_alias)?
        ));
        let ranked_cte = format!(
            "WITH {} AS (SELECT {}.*{}{}, ROW_NUMBER() OVER ({partition_by}ORDER BY {record_order_sql}) AS {} FROM {from_sql}{where_sql}) ",
            crate::query::repository::quote_identifier("rankedGroupByRecords")?,
            crate::query::repository::quote_identifier(alias)?,
            if dimension_projection.is_empty() { "" } else { ", " },
            dimension_projection.join(", "),
            crate::query::repository::quote_identifier(record_rank_alias)?
        );
        let rank_from_sql = format!(
            "FROM {} AS {}",
            crate::query::repository::quote_identifier("rankedGroupByRecords")?,
            crate::query::repository::quote_identifier(alias)?
        );
        let group_by_sql = if output_dimension_expressions.is_empty() {
            String::new()
        } else {
            format!(" GROUP BY {}", output_dimension_expressions.join(", "))
        };
        let limit = limit
            .filter(|limit| *limit > 0)
            .unwrap_or(DEFAULT_NUMBER_OF_GROUPS_LIMIT);
        let group_order_sql = group_by_sql_order(
            order_by,
            &output_dimension_expressions,
            definitions,
            &total_count_alias,
            aggregates,
            alias,
        )?;
        let sql = format!(
            "{ranked_cte}SELECT {} {rank_from_sql}{group_by_sql} ORDER BY {group_order_sql} LIMIT {limit}",
            select_parts.join(", "),
        );
        return execute_group_by_rows(
            pool,
            GroupByProjection {
                object_alias: alias,
                aggregates,
                group_key_aliases: &group_key_aliases,
                total_count_alias: &total_count_alias,
                record_ids_alias: &record_ids_alias,
            },
            &parameter_map,
            &sql,
        )
        .await;
    }

    let group_by_sql = if expressions.is_empty() {
        String::new()
    } else {
        format!(" GROUP BY {}", expressions.join(", "))
    };
    let limit = limit
        .filter(|limit| *limit > 0)
        .unwrap_or(DEFAULT_NUMBER_OF_GROUPS_LIMIT);
    let order_by_sql = group_by_sql_order(
        order_by,
        &output_dimension_expressions,
        definitions,
        &total_count_alias,
        aggregates,
        alias,
    )?;
    let sql = format!(
        "SELECT {} FROM {from_sql}{where_sql}{group_by_sql} ORDER BY {order_by_sql} LIMIT {limit}",
        select_parts.join(", "),
    );
    execute_group_by_rows(
        pool,
        GroupByProjection {
            object_alias: alias,
            aggregates,
            group_key_aliases: &group_key_aliases,
            total_count_alias: &total_count_alias,
            record_ids_alias: &record_ids_alias,
        },
        &parameter_map,
        &sql,
    )
    .await
}

fn group_by_sql_order(
    order_by: Option<&[GroupByOrder]>,
    dimension_expressions: &[String],
    definitions: &[GroupByDefinition],
    total_count_alias: &str,
    aggregates: &[Aggregate],
    object_alias: &str,
) -> Result<String, RunnerError> {
    if let Some(order_by) = order_by.filter(|order_by| !order_by.is_empty()) {
        return order_by
            .iter()
            .map(|order| {
                let (alias, dimension) = match &order.target {
                    GroupByOrderTarget::Dimension(index) => (
                        dimension_expressions.get(*index).cloned().ok_or_else(|| {
                            RunnerError::invalid_query("Unknown groupBy order field")
                        })?,
                        definitions.get(*index),
                    ),
                    GroupByOrderTarget::Aggregate(name) if name == "totalCount" => {
                        (total_count_alias.to_string(), None)
                    }
                    GroupByOrderTarget::Aggregate(name) => (
                        aggregates
                            .iter()
                            .find(|aggregate| aggregate_result_name(aggregate) == *name)
                            .map(aggregate_result_name)
                            .map(|name| super::base::column_result_alias(object_alias, &name))
                            .ok_or_else(|| {
                                RunnerError::invalid_query("Unknown groupBy aggregate order field")
                            })?,
                        None,
                    ),
                };
                let (direction, nulls) = match order.direction {
                    OrderByDirection::AscNullsFirst => ("ASC", "NULLS FIRST"),
                    OrderByDirection::AscNullsLast => ("ASC", "NULLS LAST"),
                    OrderByDirection::DescNullsFirst => ("DESC", "NULLS FIRST"),
                    OrderByDirection::DescNullsLast => ("DESC", "NULLS LAST"),
                };

                let expression = if let Some(definition) = dimension {
                    group_by_dimension_order_expression(&alias, definition)?
                } else {
                    crate::query::repository::quote_identifier(&alias)?
                };
                Ok(format!("{expression} {direction} {nulls}"))
            })
            .collect::<Result<Vec<_>, RunnerError>>()
            .map(|orders| orders.join(", "));
    }

    let default_order_by_alias = dimension_expressions
        .first()
        .map(String::as_str)
        .unwrap_or(total_count_alias);
    let default_definition = definitions.first();
    let default_expression = if let Some(definition) = default_definition {
        group_by_dimension_order_expression(default_order_by_alias, definition)?
    } else {
        crate::query::repository::quote_identifier(default_order_by_alias)?
    };
    let mut default_orders = vec![format!("{default_expression} ASC NULLS LAST")];
    for (index, expression) in dimension_expressions.iter().enumerate().skip(1) {
        let expression = if let Some(definition) = definitions.get(index) {
            group_by_dimension_order_expression(expression, definition)?
        } else {
            expression.clone()
        };
        default_orders.push(format!("{expression} ASC NULLS LAST"));
    }
    Ok(default_orders.join(", "))
}

fn group_by_dimension_order_expression(
    expression: &str,
    definition: &GroupByDefinition,
) -> Result<String, RunnerError> {
    Ok(dimension_order_expression(definition, expression))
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
        Granularity::QuarterOfTheYear => {
            const QUARTERS: [&str; 4] = ["Q1", "Q2", "Q3", "Q4"];
            let arms = QUARTERS
                .iter()
                .enumerate()
                .map(|(index, quarter)| format!("WHEN '{quarter}' THEN {}", index + 1))
                .collect::<Vec<_>>()
                .join(" ");

            format!("CASE {expression} {arms} END")
        }
        _ => expression.to_string(),
    }
}

async fn execute_group_by_rows(
    pool: &sqlx::PgPool,
    projection: GroupByProjection<'_>,
    parameters: &serde_json::Map<String, Value>,
    sql: &str,
) -> Result<Vec<GroupByRow>, RunnerError> {
    let compiled_sql = crate::query::compile::compile_named_parameters(sql, parameters)
        .map_err(|error| RunnerError::new(error.code(), error.message()))?;
    let rows = execute_json_rows(pool, &compiled_sql.text, &compiled_sql.values).await?;
    Ok(rows
        .into_iter()
        .map(|row| {
            let values = projection
                .aggregates
                .iter()
                .map(|aggregate| {
                    let name = aggregate_result_name(aggregate);
                    let result_alias =
                        super::base::column_result_alias(projection.object_alias, &name);
                    (
                        name,
                        super::base::coerce_aggregate_number(
                            row.get(&result_alias).unwrap_or(&Value::Null),
                        ),
                    )
                })
                .chain(std::iter::once((
                    String::from("totalCount"),
                    row.get(projection.total_count_alias)
                        .cloned()
                        .unwrap_or(Value::Null),
                )))
                .collect();
            let record_ids = row
                .get(projection.record_ids_alias)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter_map(|id| uuid::Uuid::parse_str(id).ok())
                .collect();

            GroupByRow {
                group_key: Value::Array(
                    projection
                        .group_key_aliases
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

fn should_unnest_group_by_field(
    field_type: FieldMetadataType,
    definition: &GroupByDefinition,
) -> bool {
    matches!(
        field_type,
        FieldMetadataType::Array | FieldMetadataType::MultiSelect
    ) && definition
        .should_unnest
        .unwrap_or(field_type == FieldMetadataType::MultiSelect)
}

fn group_by_unnest_alias(parent_alias: &str, index: usize) -> String {
    format!("{parent_alias}_groupByUnnest{index}")
}

fn add_group_by_unnest_join(
    joins: &mut RelationJoins,
    parent_alias: &str,
    index: usize,
    column: &str,
) -> Result<(), RunnerError> {
    let unnest_alias = group_by_unnest_alias(parent_alias, index);
    let join = format!(
        "CROSS JOIN LATERAL UNNEST(CASE WHEN CARDINALITY({column}) > 0 THEN {column} ELSE ARRAY[{column}[1]] END) AS {}({})",
        crate::query::repository::quote_identifier(&unnest_alias)?,
        crate::query::repository::quote_identifier("value")?
    );
    joins.add(unnest_alias, join);
    Ok(())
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

    #[test]
    fn date_group_dimensions_use_chronological_sort_keys() {
        let weekday = group_by_dimension_order_expression(
            "weekdayKey",
            &GroupByDefinition {
                granularity: Granularity::DayOfTheWeek,
                ..Default::default()
            },
        )
        .expect("weekday order expression");
        let month = group_by_dimension_order_expression(
            "monthKey",
            &GroupByDefinition {
                granularity: Granularity::MonthOfTheYear,
                ..Default::default()
            },
        )
        .expect("month order expression");
        let sunday = group_by_dimension_order_expression(
            "sundayKey",
            &GroupByDefinition {
                granularity: Granularity::DayOfTheWeek,
                week_start_day: Some(String::from("SUNDAY")),
                ..Default::default()
            },
        )
        .expect("Sunday-first order expression");
        let quarter = group_by_dimension_order_expression(
            "quarterKey",
            &GroupByDefinition {
                granularity: Granularity::QuarterOfTheYear,
                ..Default::default()
            },
        )
        .expect("quarter order expression");

        assert!(weekday.contains("WHEN 'Monday' THEN 1"));
        assert!(weekday.contains("WHEN 'Sunday' THEN 7"));
        assert!(sunday.contains("WHEN 'Sunday' THEN 1"));
        assert!(sunday.contains("WHEN 'Monday' THEN 2"));
        assert!(month.contains("WHEN 'January' THEN 1"));
        assert!(month.contains("WHEN 'December' THEN 12"));
        assert!(quarter.contains("WHEN 'Q1' THEN 1"));
        assert!(quarter.contains("WHEN 'Q4' THEN 4"));
    }

    #[test]
    fn view_date_filters_keep_relative_and_date_only_ranges() {
        let relative = view_filter_value(
            FieldMetadataType::DateTime,
            "IS_RELATIVE",
            &json!("PAST_1_DAY;;UTC"),
        )
        .expect("relative view filter");
        let relative = view_filter_expression("createdAt", None, relative);
        assert_eq!(relative["and"].as_array().map(Vec::len), Some(2));

        let date_time = view_filter_value(
            FieldMetadataType::DateTime,
            "IS",
            &json!("2026-11-30T14:23:10.000Z"),
        )
        .expect("date-time view equality");
        let date_time = view_filter_expression("createdAt", None, date_time);
        assert_eq!(date_time["and"].as_array().map(Vec::len), Some(2));

        let date = view_filter_value(FieldMetadataType::Date, "IS_TODAY", &Value::Null)
            .expect("date view equality");
        assert!(date.get("eq").is_some());
        assert!(view_filter_value(FieldMetadataType::Text, "IS_TODAY", &Value::Null).is_err());
    }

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
            0,
            raw_people.len(),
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
            0,
            raw_people.len(),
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
            0,
            raw_people.len(),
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
            0,
            raw_people.len(),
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
            0,
            DEFAULT_RECORDS_PER_GROUP_LIMIT,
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
