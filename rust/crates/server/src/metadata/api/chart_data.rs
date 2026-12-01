#![allow(dead_code)]

use chrono::Datelike;
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sha2::Digest;
use sha2::Sha256;
use uuid::Uuid;

use super::errors::GraphQlError;
use super::service::input_argument;
use super::service::load_flat_maps;
use super::service::OperationContext;
use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::FlatFieldMetadata;
use crate::metadata::flat::FlatObjectMetadata;
use crate::permissions::records_permissions_for_auth;
use crate::query::runner::group_by;
use crate::query::runner::Aggregate;
use crate::query::runner::AggregateOperation;
use crate::query::runner::Granularity;
use crate::query::runner::GroupByDefinition;
use crate::query::runner::GroupByRow;
use crate::query::runner::RunnerSchema;

const MAX_GROUPS: usize = 100;

const AGGREGATE_OPERATIONS: &str = "MIN, MAX, AVG, SUM, COUNT, COUNT_UNIQUE_VALUES, COUNT_EMPTY, \
    COUNT_NOT_EMPTY, COUNT_TRUE, COUNT_FALSE, PERCENTAGE_EMPTY, PERCENTAGE_NOT_EMPTY";

const MONTHS_LONG: [&str; 12] = [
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

const MONTHS_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone, Copy)]
enum Chart {
    Bar,
    Pie,
    Line,
}

impl Chart {
    fn configuration_type(self) -> &'static str {
        match self {
            Self::Bar => "BAR_CHART",
            Self::Pie => "PIE_CHART",
            Self::Line => "LINE_CHART",
        }
    }

    fn dimension_key(self) -> &'static str {
        match self {
            Self::Pie => "groupByFieldMetadataId",
            Self::Bar | Self::Line => "primaryAxisGroupByFieldMetadataId",
        }
    }

    fn typename(self) -> &'static str {
        match self {
            Self::Bar => "BarChartData",
            Self::Pie => "PieChartData",
            Self::Line => "LineChartData",
        }
    }
}

pub async fn dispatch(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    match ctx.selection.name.as_str() {
        "barChartData" => build(ctx, Chart::Bar).await,
        "pieChartData" => build(ctx, Chart::Pie).await,
        "lineChartData" => build(ctx, Chart::Line).await,
        other => Err(GraphQlError::validation(format!(
            "Cannot query field \"{other}\" on type."
        ))),
    }
}

fn uuid_argument(input: &Value) -> Result<Uuid, GraphQlError> {
    let raw = input
        .get("objectMetadataId")
        .and_then(Value::as_str)
        .unwrap_or_default();

    Uuid::parse_str(raw).map_err(|_| {
        GraphQlError::validation(format!("Invalid UUID: '{raw}'"))
            .with_extensions(json!({"value": raw}))
    })
}

struct Resolved {
    aggregate_field: FlatFieldMetadata,
    dimension_field: FlatFieldMetadata,
    operation: AggregateOperation,
    operation_label: &'static str,
    granularity: Granularity,
    timezone: String,
    layout: &'static str,
    group_mode: &'static str,
}

const LAYOUT_VALUES: [&str; 2] = ["VERTICAL", "HORIZONTAL"];

const GROUP_MODE_VALUES: [&str; 2] = ["STACKED", "GROUPED"];

fn listed(
    values: &'static [&'static str],
    value: &Value,
    key: &str,
    messages: &mut Vec<String>,
) -> Option<&'static str> {
    let found = values
        .iter()
        .copied()
        .find(|allowed| value.as_str() == Some(*allowed));
    if found.is_none() {
        messages.push(format!(
            "{key} must be one of the following values: {}",
            values.join(", ")
        ));
    }

    found
}

fn bar_axes(configuration: &Value, messages: &mut Vec<String>) -> (&'static str, &'static str) {
    let group_mode = match configuration.get("groupMode") {
        None | Some(Value::Null) => "GROUPED",
        Some(value) => {
            listed(&GROUP_MODE_VALUES, value, "groupMode", messages).unwrap_or("GROUPED")
        }
    };
    let layout = match configuration.get("layout") {
        None | Some(Value::Null) => {
            messages.push("layout should not be empty".to_string());
            messages.push(format!(
                "layout must be one of the following values: {}",
                LAYOUT_VALUES.join(", ")
            ));
            "VERTICAL"
        }
        Some(value) => listed(&LAYOUT_VALUES, value, "layout", messages).unwrap_or("VERTICAL"),
    };

    (layout, group_mode)
}

fn parse_configuration(
    configuration: &Value,
    chart: Chart,
    fields: &[&FlatFieldMetadata],
) -> Result<Resolved, GraphQlError> {
    let mut messages: Vec<String> = Vec::new();

    let configuration_type = configuration
        .get("configurationType")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if configuration_type != chart.configuration_type() {
        messages.push(format!(
            "configurationType must be one of the following values: {}",
            chart.configuration_type()
        ));
    }

    let aggregate_id = read_uuid_field(configuration, "aggregateFieldMetadataId", &mut messages);

    let operation_text = configuration
        .get("aggregateOperation")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (operation, operation_label) = match aggregate_operation(operation_text) {
        Some(value) => value,
        None => {
            messages.push(format!(
                "aggregateOperation must be one of the following values: {AGGREGATE_OPERATIONS}"
            ));
            (AggregateOperation::TotalCount, "Count all")
        }
    };

    let dimension_id = read_uuid_field(configuration, chart.dimension_key(), &mut messages);
    let (layout, group_mode) = match chart {
        Chart::Bar => bar_axes(configuration, &mut messages),
        Chart::Pie | Chart::Line => ("VERTICAL", "GROUPED"),
    };

    if !messages.is_empty() {
        return Err(GraphQlError::user_input(messages.join(", ")));
    }

    let aggregate_id = aggregate_id.expect("validated aggregate id");
    let dimension_id = dimension_id.expect("validated dimension id");

    let aggregate_field = find_field(fields, aggregate_id)?;
    let dimension_field = find_field(fields, dimension_id)?;

    let granularity = configuration
        .get("primaryAxisDateGranularity")
        .and_then(Value::as_str)
        .and_then(Granularity::parse)
        .unwrap_or(Granularity::None);
    let timezone = configuration
        .get("dateGroupingTz")
        .and_then(Value::as_str)
        .unwrap_or("UTC")
        .to_string();

    Ok(Resolved {
        aggregate_field,
        dimension_field,
        operation,
        operation_label,
        granularity,
        timezone,
        layout,
        group_mode,
    })
}

fn read_uuid_field(configuration: &Value, key: &str, messages: &mut Vec<String>) -> Option<Uuid> {
    match configuration.get(key) {
        None | Some(Value::Null) => {
            messages.push(format!("{key} should not be empty"));
            messages.push(format!("{key} must be a UUID"));
            None
        }
        Some(Value::String(text)) => match Uuid::parse_str(text) {
            Ok(parsed) => Some(parsed),
            Err(_) => {
                messages.push(format!("{key} must be a UUID"));
                None
            }
        },
        Some(_) => {
            messages.push(format!("{key} must be a UUID"));
            None
        }
    }
}

fn find_field(fields: &[&FlatFieldMetadata], id: Uuid) -> Result<FlatFieldMetadata, GraphQlError> {
    fields
        .iter()
        .copied()
        .find(|field| field.id == id)
        .cloned()
        .ok_or_else(|| GraphQlError::not_found(format!("Field metadata not found: {id}")))
}

fn aggregate_operation(value: &str) -> Option<(AggregateOperation, &'static str)> {
    Some(match value {
        "COUNT" => (AggregateOperation::TotalCount, "Count all"),
        "COUNT_UNIQUE_VALUES" => (
            AggregateOperation::CountUniqueValues,
            "Count of unique values",
        ),
        "COUNT_EMPTY" => (AggregateOperation::CountEmpty, "Count of empty values"),
        "COUNT_NOT_EMPTY" => (
            AggregateOperation::CountNotEmpty,
            "Count of non-empty values",
        ),
        "COUNT_TRUE" => (AggregateOperation::CountTrue, "Count of true values"),
        "COUNT_FALSE" => (AggregateOperation::CountFalse, "Count of false values"),
        "PERCENTAGE_EMPTY" => (
            AggregateOperation::PercentageEmpty,
            "Percentage of empty values",
        ),
        "PERCENTAGE_NOT_EMPTY" => (
            AggregateOperation::PercentageNotEmpty,
            "Percentage of non-empty values",
        ),
        "MIN" => (AggregateOperation::Min, "Min"),
        "MAX" => (AggregateOperation::Max, "Max"),
        "AVG" => (AggregateOperation::Average, "Average"),
        "SUM" => (AggregateOperation::Sum, "Sum"),
        _ => return None,
    })
}

fn series_prefix(object_id: Uuid, configuration: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("{object_id}:{configuration}").as_bytes());
    let digest = hasher.finalize();
    let hex = hex::encode(digest);

    hex.get(..16).unwrap_or(&hex).to_string()
}

async fn build(ctx: &OperationContext<'_>, chart: Chart) -> Result<Value, GraphQlError> {
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;

    let input = input_argument(ctx.selection, ctx.variables);
    let object_id = uuid_argument(&input)?;
    let configuration = input
        .get("configuration")
        .filter(|value| value.is_object())
        .ok_or_else(|| {
            GraphQlError::user_input("nested property configuration must be either object or array")
        })?
        .clone();

    let maps = load_flat_maps(ctx.state, ctx.workspace_id).await?;
    let objects: Vec<FlatObjectMetadata> = maps
        .object_metadata_maps
        .by_universal_identifier
        .values()
        .cloned()
        .collect();
    let object = objects
        .iter()
        .find(|object| object.id == object_id)
        .cloned()
        .ok_or_else(|| {
            GraphQlError::not_found(format!("Object metadata not found: {object_id}"))
        })?;

    let fields: Vec<FlatFieldMetadata> = maps
        .field_metadata_maps
        .by_universal_identifier
        .values()
        .filter(|field| field.object_metadata_id == object.id && field.is_active)
        .cloned()
        .collect();
    let field_refs: Vec<&FlatFieldMetadata> = fields.iter().collect();
    let resolved = parse_configuration(&configuration, chart, &field_refs)?;

    let permissions = records_permissions_for_auth(ctx.state, auth)
        .await
        .map_err(GraphQlError::from)?
        .unwrap_or_default();
    let schema = RunnerSchema::build_for_rest_with_permissions(
        &ctx.workspace_id,
        &objects,
        &maps.field_metadata_maps,
        &maps.index_metadata_maps,
        permissions,
        auth.workspace_member_id,
    )
    .map_err(|error| GraphQlError::internal(error.message()))?;

    let definition = GroupByDefinition {
        field_name: resolved.dimension_field.name.clone(),
        sub_field_name: composite_sub_field(resolved.dimension_field.field_type),
        relation_target_field_name: None,
        relation_target_sub_field_name: None,
        granularity: resolved.granularity,
        week_start_day: None,
        should_unnest: None,
        time_zone: Some(resolved.timezone.clone()),
    };
    let aggregate = Aggregate {
        operation: resolved.operation,
        field_name: Some(resolved.aggregate_field.name.clone()),
        sub_field_name: composite_sub_field(resolved.aggregate_field.field_type),
    };

    let rows = group_by(
        &ctx.state.core_pool,
        &schema,
        &object.name_singular,
        None,
        false,
        std::slice::from_ref(&definition),
        std::slice::from_ref(&aggregate),
        Some(MAX_GROUPS + 1),
        Some(resolved.timezone.as_str()),
    )
    .await
    .map_err(|error| GraphQlError::internal(error.message()))?;

    let is_date = matches!(
        resolved.dimension_field.field_type,
        FieldMetadataType::Date | FieldMetadataType::DateTime
    );
    let mut entries = rows
        .into_iter()
        .map(|row| {
            group_entry(
                &row,
                &resolved.dimension_field,
                resolved.granularity,
                is_date,
            )
        })
        .collect::<Vec<_>>();
    entries.sort_by_cached_key(sort_key);

    let has_too_many_groups = entries.len() > MAX_GROUPS;
    entries.truncate(MAX_GROUPS);

    Ok(render(
        chart,
        object_id,
        &configuration,
        &resolved,
        &entries,
        is_date,
        has_too_many_groups,
    ))
}

fn composite_sub_field(field_type: FieldMetadataType) -> Option<String> {
    match field_type {
        FieldMetadataType::FullName => Some("firstName".to_string()),
        FieldMetadataType::Currency => Some("value".to_string()),
        FieldMetadataType::Number | FieldMetadataType::Date | FieldMetadataType::DateTime => None,
        _ => None,
    }
}

struct Entry {
    raw: Value,
    label: String,
    measure: Value,
}

fn group_entry(
    row: &GroupByRow,
    dimension: &FlatFieldMetadata,
    granularity: Granularity,
    is_date: bool,
) -> Entry {
    let raw = row
        .group_key
        .as_array()
        .and_then(|keys| keys.first())
        .cloned();
    let measure = row
        .values
        .first()
        .map(|(_, value)| value.clone())
        .unwrap_or(Value::Null);
    let label = format_dimension(raw.as_ref(), dimension, granularity, is_date);

    Entry {
        raw: raw.unwrap_or(Value::Null),
        label,
        measure,
    }
}

fn sort_key(entry: &Entry) -> (u8, String) {
    match &entry.raw {
        Value::Null => (1, String::new()),
        other => (0, other.as_str().unwrap_or_default().to_string()),
    }
}

fn format_dimension(
    raw: Option<&Value>,
    dimension: &FlatFieldMetadata,
    granularity: Granularity,
    is_date: bool,
) -> String {
    match raw {
        None | Some(Value::Null) => String::from("Not Set"),
        Some(Value::String(text)) if text.is_empty() => String::from("Not Set"),
        Some(Value::String(text)) if is_date => date_label(text, granularity),
        Some(Value::String(text)) => option_or_text(dimension, text),
        Some(other) => other.to_string(),
    }
}

fn option_or_text(dimension: &FlatFieldMetadata, text: &str) -> String {
    if !matches!(
        dimension.field_type,
        FieldMetadataType::Select | FieldMetadataType::MultiSelect
    ) {
        return text.to_string();
    }

    dimension
        .options
        .as_ref()
        .and_then(Value::as_object)
        .and_then(|options| {
            options.values().find_map(|option| {
                let option = option.as_object()?;
                (option.get("value").and_then(Value::as_str) == Some(text))
                    .then(|| {
                        option
                            .get("label")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    })
                    .flatten()
            })
        })
        .unwrap_or_else(|| text.to_string())
}

fn date_label(raw: &str, granularity: Granularity) -> String {
    if matches!(
        granularity,
        Granularity::MonthOfTheYear | Granularity::DayOfTheWeek | Granularity::QuarterOfTheYear
    ) {
        return raw.to_string();
    }

    let Ok(date) = chrono::NaiveDate::parse_from_str(raw, "%Y-%m-%d") else {
        return raw.to_string();
    };
    let month = (date.month0() as usize).min(11);

    match granularity {
        Granularity::Month => format!("{} {}", MONTHS_LONG[month], date.year()),
        Granularity::Quarter => format!("Q{} {}", (month / 3) + 1, date.year()),
        Granularity::Year => format!("{}", date.year()),
        _ => format!("{} {}, {}", MONTHS_SHORT[month], date.day(), date.year()),
    }
}

fn formatted_to_raw_lookup(entries: &[Entry], is_date: bool) -> Value {
    if !is_date {
        return json!({});
    }

    let mut lookup = Map::new();
    for entry in entries {
        if let Value::String(raw) = &entry.raw {
            lookup.insert(entry.label.clone(), json!(raw));
        }
    }
    Value::Object(lookup)
}

fn display_bool(configuration: &Value, key: &str, default: bool) -> bool {
    configuration
        .get("displaySettings")
        .and_then(|settings| settings.get(key))
        .and_then(Value::as_bool)
        .unwrap_or(default)
}

fn render(
    chart: Chart,
    object_id: Uuid,
    configuration: &Value,
    resolved: &Resolved,
    entries: &[Entry],
    is_date: bool,
    has_too_many_groups: bool,
) -> Value {
    let axis_label = format!(
        "{} of {}",
        resolved.operation_label, resolved.aggregate_field.label
    );
    let dimension_label = resolved.dimension_field.label.clone();
    let measure_key = resolved.aggregate_field.name.clone();
    let aggregate_key = if resolved.aggregate_field.name == resolved.dimension_field.name {
        format!("{measure_key}-aggregate")
    } else {
        measure_key.clone()
    };
    let measure_label = resolved.aggregate_field.label.clone();
    let show_legend = display_bool(configuration, "showLegend", true);
    let show_data_labels = display_bool(configuration, "showDataLabels", false);
    let lookup = formatted_to_raw_lookup(entries, is_date);

    match chart {
        Chart::Pie => json!({
            "__typename": "PieChartData",
            "data": entries.iter().map(|entry| json!({
                "__typename": "PieChartDataItem",
                "key": entry.label,
                "value": entry.measure,
            })).collect::<Vec<_>>(),
            "showLegend": show_legend,
            "showDataLabels": show_data_labels,
            "showCenterMetric": display_bool(configuration, "showCenterMetric", true),
            "hasTooManyGroups": has_too_many_groups,
            "formattedToRawLookup": lookup,
        }),
        Chart::Bar => json!({
            "__typename": "BarChartData",
            "data": entries.iter().map(|entry| {
                let mut row = Map::new();
                row.insert(
                    resolved.dimension_field.name.clone(),
                    json!(entry.label),
                );
                row.insert(aggregate_key.clone(), entry.measure.clone());
                Value::Object(row)
            }).collect::<Vec<_>>(),
            "indexBy": resolved.dimension_field.name.clone(),
            "keys": [aggregate_key.clone()],
            "series": [{
                "__typename": "BarChartSeries",
                "key": aggregate_key,
                "label": measure_label,
            }],
            "xAxisLabel": dimension_label,
            "yAxisLabel": axis_label,
            "showLegend": show_legend,
            "showDataLabels": show_data_labels,
            "layout": resolved.layout,
            "groupMode": resolved.group_mode,
            "formattedToRawLookup": lookup,
            "hasTooManyGroups": has_too_many_groups,
        }),
        Chart::Line => json!({
            "__typename": "LineChartData",
            "series": [{
                "__typename": "LineChartSeries",
                "key": format!("lc_{}:{}", series_prefix(object_id, configuration), measure_key),
                "label": measure_label,
                "data": entries.iter().map(|entry| json!({
                    "__typename": "LineChartDataPoint",
                    "x": entry.label,
                    "y": entry.measure,
                })).collect::<Vec<_>>(),
            }],
            "xAxisLabel": dimension_label,
            "yAxisLabel": axis_label,
            "showLegend": show_legend,
            "showDataLabels": show_data_labels,
            "formattedToRawLookup": lookup,
            "hasTooManyGroups": has_too_many_groups,
        }),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn date_labels_match_the_reference_granularity_formats() {
        assert_eq!(
            date_label("2026-11-01", Granularity::Month),
            "November 2026"
        );
        assert_eq!(date_label("2026-10-01", Granularity::Quarter), "Q4 2026");
        assert_eq!(date_label("2026-01-01", Granularity::Year), "2026");
        assert_eq!(date_label("2026-11-05", Granularity::Day), "Nov 5, 2026");
        assert_eq!(date_label("Monday", Granularity::DayOfTheWeek), "Monday");
        assert_eq!(
            date_label("January", Granularity::MonthOfTheYear),
            "January"
        );
    }

    #[test]
    fn line_series_prefix_matches_the_reference_hash() {
        let object_id = Uuid::parse_str("28e267a8-4be9-43e4-9556-aa3fe4a6f171").expect("uuid");
        let configuration = json!({
            "configurationType": "LINE_CHART",
            "aggregateFieldMetadataId": "88f86df9-3174-4311-8296-7de8b39c9b6d",
            "aggregateOperation": "COUNT",
            "primaryAxisGroupByFieldMetadataId": "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "primaryAxisDateGranularity": "MONTH",
        });
        assert_eq!(series_prefix(object_id, &configuration), "2e9cdb0304be2c03");
    }

    #[test]
    fn aggregate_operations_map_to_the_runner_and_reference_labels() {
        assert_eq!(
            aggregate_operation("COUNT"),
            Some((AggregateOperation::TotalCount, "Count all"))
        );
        assert_eq!(
            aggregate_operation("AVG"),
            Some((AggregateOperation::Average, "Average"))
        );
        assert_eq!(aggregate_operation("BOGUS"), None);
    }

    fn field(id: &str, name: &str, label: &str) -> FlatFieldMetadata {
        FlatFieldMetadata {
            id: Uuid::parse_str(id).expect("uuid"),
            name: name.to_string(),
            label: label.to_string(),
            is_active: true,
            ..FlatFieldMetadata::default()
        }
    }

    #[test]
    fn bar_validation_follows_the_reference_message_order() {
        let aggregate = field("88f86df9-3174-4311-8296-7de8b39c9b6d", "name", "Name");
        let dimension = field(
            "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "createdAt",
            "Creation date",
        );
        let fields: Vec<&FlatFieldMetadata> = vec![&aggregate, &dimension];
        let configuration = json!({
            "configurationType": "WRONG",
            "aggregateOperation": "BOGUS",
            "aggregateFieldMetadataId": null,
            "primaryAxisGroupByFieldMetadataId": "zzz",
            "layout": "DIAG",
            "groupMode": "SIDEWAYS",
        });
        let error = match parse_configuration(&configuration, Chart::Bar, &fields) {
            Ok(_) => panic!("every axis field is invalid"),
            Err(error) => error,
        };
        assert_eq!(
            error.message,
            format!(
                "configurationType must be one of the following values: BAR_CHART, \
                 aggregateFieldMetadataId should not be empty, aggregateFieldMetadataId must be a UUID, \
                 aggregateOperation must be one of the following values: {AGGREGATE_OPERATIONS}, \
                 primaryAxisGroupByFieldMetadataId must be a UUID, \
                 groupMode must be one of the following values: STACKED, GROUPED, \
                 layout must be one of the following values: VERTICAL, HORIZONTAL"
            )
        );
    }

    #[test]
    fn bar_requires_layout_and_leaves_group_mode_optional() {
        let aggregate = field("88f86df9-3174-4311-8296-7de8b39c9b6d", "name", "Name");
        let dimension = field(
            "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "createdAt",
            "Creation date",
        );
        let fields: Vec<&FlatFieldMetadata> = vec![&aggregate, &dimension];
        let missing = json!({
            "configurationType": "BAR_CHART",
            "aggregateOperation": "COUNT",
            "aggregateFieldMetadataId": "88f86df9-3174-4311-8296-7de8b39c9b6d",
            "primaryAxisGroupByFieldMetadataId": "4a3594db-61ce-4742-bdea-25b44f5dde7b",
        });
        let error = match parse_configuration(&missing, Chart::Bar, &fields) {
            Ok(_) => panic!("layout is required"),
            Err(error) => error,
        };
        assert_eq!(
            error.message,
            "layout should not be empty, layout must be one of the following values: VERTICAL, HORIZONTAL"
        );

        let layout_only = json!({
            "configurationType": "BAR_CHART",
            "aggregateOperation": "COUNT",
            "aggregateFieldMetadataId": "88f86df9-3174-4311-8296-7de8b39c9b6d",
            "primaryAxisGroupByFieldMetadataId": "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "layout": "HORIZONTAL",
        });
        let resolved = parse_configuration(&layout_only, Chart::Bar, &fields).expect("valid bar");
        assert_eq!(resolved.layout, "HORIZONTAL");
        assert_eq!(resolved.group_mode, "GROUPED");
    }

    #[test]
    fn pie_and_line_ignore_the_bar_axis_fields() {
        let aggregate = field("88f86df9-3174-4311-8296-7de8b39c9b6d", "name", "Name");
        let dimension = field(
            "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "createdAt",
            "Creation date",
        );
        let fields: Vec<&FlatFieldMetadata> = vec![&aggregate, &dimension];
        let configuration = json!({
            "configurationType": "PIE_CHART",
            "aggregateOperation": "COUNT",
            "aggregateFieldMetadataId": "88f86df9-3174-4311-8296-7de8b39c9b6d",
            "groupByFieldMetadataId": "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "layout": "DIAGONAL",
        });
        let resolved =
            parse_configuration(&configuration, Chart::Pie, &fields).expect("pie ignores layout");
        assert_eq!(resolved.layout, "VERTICAL");
    }

    #[test]
    fn bar_reuses_the_dimension_name_with_an_aggregate_suffix_when_fields_match() {
        let created = field(
            "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "createdAt",
            "Creation date",
        );
        let fields: Vec<&FlatFieldMetadata> = vec![&created];
        let configuration = json!({
            "configurationType": "BAR_CHART",
            "aggregateOperation": "COUNT",
            "aggregateFieldMetadataId": "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "primaryAxisGroupByFieldMetadataId": "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "layout": "VERTICAL",
            "groupMode": "STACKED",
        });
        let resolved = parse_configuration(&configuration, Chart::Bar, &fields).expect("valid bar");
        let entries = vec![Entry {
            raw: json!("2026-11-28"),
            label: String::from("Nov 28, 2026"),
            measure: json!(1),
        }];
        let rendered = render(
            Chart::Bar,
            Uuid::parse_str("28e267a8-4be9-43e4-9556-aa3fe4a6f171").expect("uuid"),
            &configuration,
            &resolved,
            &entries,
            true,
            false,
        );
        assert_eq!(rendered["keys"], json!(["createdAt-aggregate"]));
        assert_eq!(rendered["series"][0]["key"], json!("createdAt-aggregate"));
        assert_eq!(
            rendered["data"][0],
            json!({ "createdAt": "Nov 28, 2026", "createdAt-aggregate": 1 })
        );
        assert_eq!(rendered["groupMode"], json!("STACKED"));

        let other = field("88f86df9-3174-4311-8296-7de8b39c9b6d", "name", "Name");
        let both: Vec<&FlatFieldMetadata> = vec![&other, &created];
        let split = json!({
            "configurationType": "BAR_CHART",
            "aggregateOperation": "COUNT",
            "aggregateFieldMetadataId": "88f86df9-3174-4311-8296-7de8b39c9b6d",
            "primaryAxisGroupByFieldMetadataId": "4a3594db-61ce-4742-bdea-25b44f5dde7b",
            "layout": "VERTICAL",
        });
        let resolved = parse_configuration(&split, Chart::Bar, &both).expect("distinct fields");
        let rendered = render(
            Chart::Bar,
            Uuid::parse_str("28e267a8-4be9-43e4-9556-aa3fe4a6f171").expect("uuid"),
            &split,
            &resolved,
            &entries,
            true,
            false,
        );
        assert_eq!(rendered["keys"], json!(["name"]));
        assert_eq!(rendered["groupMode"], json!("GROUPED"));
    }
}
