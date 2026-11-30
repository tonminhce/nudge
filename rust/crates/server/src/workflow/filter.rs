use std::cmp::Ordering;

use chrono::DateTime;
use chrono::NaiveDate;
use chrono::Utc;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

pub const TRIGGER_STEP_ID: &str = "trigger";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepFilter {
    pub id: String,
    #[serde(rename = "type")]
    pub filter_type: String,
    pub step_output_key: String,
    pub operand: String,
    #[serde(default)]
    pub value: Value,
    pub step_filter_group_id: String,
    #[serde(default)]
    pub position_in_step_filter_group: Option<f64>,
    #[serde(default)]
    pub field_metadata_id: Option<String>,
    #[serde(default)]
    pub composite_field_sub_field_name: Option<String>,
    #[serde(default)]
    pub is_full_record: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepFilterGroup {
    pub id: String,
    #[serde(default)]
    pub parent_step_filter_group_id: Option<String>,
    pub logical_operator: String,
    #[serde(default)]
    pub position_in_step_filter_group: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilterError {
    pub message: String,
}

impl std::fmt::Display for FilterError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.message)
    }
}

impl std::error::Error for FilterError {}

fn is_variable_reference(value: &Value) -> bool {
    let Value::String(text) = value else {
        return false;
    };

    text.contains("{{") && text.contains("}}")
}

fn read_own_property<'a>(target: &'a Value, key: &str) -> Option<&'a Value> {
    target.as_object().and_then(|fields| fields.get(key))
}

fn read_path(context: &Value, path: &str) -> Option<Value> {
    let mut current = context;

    for segment in path.split('.') {
        if segment.is_empty() {
            return None;
        }
        current = read_own_property(current, segment)?;
    }

    Some(current.clone())
}

pub fn eval_from_context(input: &str, context: &Value) -> Option<Value> {
    let trimmed = input.trim();
    let inner = trimmed
        .strip_prefix("{{")
        .and_then(|value| value.strip_suffix("}}"))
        .map(|value| value.trim().to_string())?;

    if inner.is_empty() {
        return None;
    }

    if inner == "." || inner == "this" || inner == "@root" {
        return Some(context.clone());
    }

    let normalized = inner
        .strip_prefix("./")
        .or_else(|| inner.strip_prefix("this."))
        .or_else(|| inner.strip_prefix("@root."))
        .map(|value| value.to_string())
        .unwrap_or(inner.clone());

    if normalized.starts_with('@') {
        return None;
    }

    match normalized.as_str() {
        "true" => return Some(Value::Bool(true)),
        "false" => return Some(Value::Bool(false)),
        "null" => return Some(Value::Null),
        "undefined" => return None,
        _ => {}
    }

    if let Ok(number) = normalized.parse::<f64>() {
        if normalized
            .chars()
            .all(|character| character.is_ascii_digit() || character == '-' || character == '.')
        {
            return Some(Value::from(number));
        }
    }

    if normalized.len() > 1
        && ((normalized.starts_with('"') && normalized.ends_with('"'))
            || (normalized.starts_with('\'') && normalized.ends_with('\'')))
    {
        return Some(Value::String(
            normalized[1..normalized.len() - 1].to_string(),
        ));
    }

    read_path(context, normalized.as_str())
}

fn resolve_string(input: &str, context: &Value) -> Value {
    let mut resolved = String::new();
    let mut rest = input;

    while let Some(start) = rest.find("{{") {
        let Some(end) = rest[start..].find("}}") else {
            resolved.push_str(rest);
            return Value::String(resolved);
        };

        let token = &rest[start..start + end + 2];
        resolved.push_str(&rest[..start]);

        match eval_from_context(token, context) {
            Some(Value::String(text)) => resolved.push_str(text.as_str()),
            Some(Value::Null) | None => {}
            Some(value) => {
                resolved.push_str(serde_json::to_string(&value).unwrap_or_default().as_str())
            }
        }

        rest = &rest[start + end + 2..];
    }

    resolved.push_str(rest);

    Value::String(resolved)
}

pub fn resolve_input(value: &Value, context: &Value) -> Value {
    match value {
        Value::String(text) => {
            if !is_variable_reference(value) {
                return value.clone();
            }

            if text.trim() == *text && text.starts_with("{{") && text.ends_with("}}") {
                return eval_from_context(text, context).unwrap_or(Value::Null);
            }

            resolve_string(text, context)
        }
        Value::Array(values) => Value::Array(
            values
                .iter()
                .map(|value| resolve_input(value, context))
                .collect(),
        ),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, value)| (key.clone(), resolve_input(value, context)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn emptiness_operand(operand: &str) -> Option<&'static str> {
    match operand {
        "IS" => Some("IS_EMPTY"),
        "IS_NOT" => Some("IS_NOT_EMPTY"),
        "CONTAINS" => Some("IS_EMPTY"),
        "DOES_NOT_CONTAIN" => Some("IS_NOT_EMPTY"),
        _ => None,
    }
}

fn resolve_filter_value_and_operand(
    value: &Value,
    operand: &str,
    context: &Value,
) -> (Value, String) {
    let resolved = resolve_input(value, context);

    if !is_variable_reference(value) || !resolved.is_null() {
        return (resolved, operand.to_string());
    }

    (
        resolved,
        emptiness_operand(operand)
            .map(|operand| operand.to_string())
            .unwrap_or_else(|| operand.to_string()),
    )
}

fn is_not_empty_text_or_array(value: &Value) -> bool {
    match value {
        Value::String(text) => !text.is_empty(),
        Value::Array(values) => !values.is_empty(),
        _ => false,
    }
}

fn contains(left: &Value, right: &Value) -> bool {
    if let (Value::Array(left), Value::Array(right)) = (left, right) {
        return left
            .iter()
            .any(|item| right.iter().any(|candidate| candidate == item));
    }

    if let (Value::String(left), Value::String(right)) = (left, right) {
        return left.contains(right.as_str());
    }

    if let Value::Array(left) = left {
        return left.iter().any(|item| item == right);
    }

    if let Value::String(left) = left {
        if let Some(right) = right.as_str() {
            return left.contains(right);
        }
    }

    to_text(left).contains(&to_text(right))
}

fn to_text(value: &Value) -> String {
    match value {
        Value::Null => String::from("null"),
        Value::String(text) => text.clone(),
        Value::Bool(value) => String::from(if *value { "true" } else { "false" }),
        Value::Number(number) => number.to_string(),
        other => other.to_string(),
    }
}

fn to_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => text.trim().parse::<f64>().ok(),
        Value::Bool(value) => Some(if *value { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn parse_instant(value: &Value) -> Option<DateTime<Utc>> {
    match value {
        Value::String(text) => DateTime::parse_from_rfc3339(text)
            .ok()
            .map(|date_time| date_time.with_timezone(&Utc)),
        _ => None,
    }
}

fn parse_plain_date(value: &Value) -> Option<NaiveDate> {
    match value {
        Value::String(text) => NaiveDate::parse_from_str(text, "%Y-%m-%d").ok(),
        _ => None,
    }
}

fn evaluate_number_filter(left: &Value, right: &Value, operand: &str) -> Result<bool, FilterError> {
    let is_left_empty = matches!(left, Value::Null) || left.as_str() == Some("");

    match operand {
        "IS_EMPTY" => return Ok(is_left_empty),
        "IS_NOT_EMPTY" => return Ok(!is_left_empty),
        _ => {}
    }

    let Some(left_number) = to_number(left) else {
        return Ok(false);
    };
    let Some(right_number) = to_number(right) else {
        return Ok(false);
    };

    match operand {
        "GREATER_THAN_OR_EQUAL" => Ok(left_number >= right_number),
        "LESS_THAN_OR_EQUAL" => Ok(left_number <= right_number),
        "IS" => Ok(left_number == right_number),
        "IS_NOT" => Ok(left_number != right_number),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for number filter"),
        }),
    }
}

fn evaluate_text_and_array_filter(
    left: &Value,
    right: &Value,
    operand: &str,
) -> Result<bool, FilterError> {
    match operand {
        "CONTAINS" => Ok(contains(left, right)),
        "DOES_NOT_CONTAIN" => Ok(!contains(left, right)),
        "IS" => Ok(left == right),
        "IS_NOT" => Ok(left != right),
        "IS_EMPTY" => Ok(!is_not_empty_text_or_array(left)),
        "IS_NOT_EMPTY" => Ok(is_not_empty_text_or_array(left)),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for this filter type"),
        }),
    }
}

fn evaluate_boolean_filter(
    left: &Value,
    right: &Value,
    operand: &str,
) -> Result<bool, FilterError> {
    let parse = |value: &Value| -> Option<bool> {
        match value {
            Value::Bool(value) => Some(*value),
            Value::String(text) => match text.as_str() {
                "true" | "TRUE" | "True" | "1" => Some(true),
                "false" | "FALSE" | "False" | "0" => Some(false),
                _ => None,
            },
            Value::Number(number) => number.as_f64().map(|number| number != 0.0),
            _ => None,
        }
    };

    match operand {
        "IS" => Ok(parse(left) == parse(right)),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for boolean filter"),
        }),
    }
}

fn evaluate_uuid_filter(left: &Value, right: &Value, operand: &str) -> Result<bool, FilterError> {
    match operand {
        "IS" => Ok(left == right),
        "IS_NOT" => Ok(left != right),
        "IS_EMPTY" => Ok(!left.as_str().is_some_and(|text| !text.is_empty())),
        "IS_NOT_EMPTY" => Ok(left.as_str().is_some_and(|text| !text.is_empty())),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for uuid filter"),
        }),
    }
}

fn evaluate_relation_filter(
    left: &Value,
    right: &Value,
    operand: &str,
) -> Result<bool, FilterError> {
    let identifier = |value: &Value| -> Value {
        value
            .as_object()
            .and_then(|fields| fields.get("id"))
            .cloned()
            .unwrap_or_else(|| value.clone())
    };

    let left = identifier(left);
    let right = identifier(right);

    match operand {
        "IS" => Ok(left == right),
        "IS_NOT" => Ok(left != right),
        "IS_EMPTY" => Ok(!left.as_str().is_some_and(|text| !text.is_empty())),
        "IS_NOT_EMPTY" => Ok(left.as_str().is_some_and(|text| !text.is_empty())),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for relation filter"),
        }),
    }
}

fn evaluate_date_filter(left: &Value, right: &Value, operand: &str) -> Result<bool, FilterError> {
    match operand {
        "IS_EMPTY" => {
            return Ok(matches!(left, Value::Null) || left.as_str() == Some(""));
        }
        "IS_NOT_EMPTY" => {
            return Ok(!matches!(left, Value::Null) && left.as_str() != Some(""));
        }
        _ => {}
    }

    let left_instant = parse_instant(left).or_else(|| {
        parse_plain_date(left)
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .map(|date_time| date_time.and_utc())
    });

    let Some(left_instant) = left_instant else {
        return Ok(false);
    };

    let right_instant = parse_instant(right).or_else(|| {
        parse_plain_date(right)
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .map(|date_time| date_time.and_utc())
    });

    match operand {
        "IS" => Ok(match right_instant {
            Some(right_instant) => left_instant.date_naive() == right_instant.date_naive(),
            None => false,
        }),
        "IS_IN_PAST" => Ok(left_instant < Utc::now()),
        "IS_IN_FUTURE" => Ok(left_instant > Utc::now()),
        "IS_TODAY" => Ok(left_instant.date_naive() == Utc::now().date_naive()),
        "IS_BEFORE" => Ok(match right_instant {
            Some(right_instant) => left_instant < right_instant,
            None => false,
        }),
        "IS_AFTER" => Ok(match right_instant {
            Some(right_instant) => left_instant > right_instant,
            None => false,
        }),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for date filter"),
        }),
    }
}

fn evaluate_select_filter(left: &Value, right: &Value, operand: &str) -> Result<bool, FilterError> {
    let options = |value: &Value| -> Vec<String> {
        match value {
            Value::Array(values) => values
                .iter()
                .filter_map(|value| value.as_str().map(|text| text.to_string()))
                .collect(),
            Value::String(text) => match serde_json::from_str::<Value>(text) {
                Ok(Value::Array(values)) => values
                    .iter()
                    .filter_map(|value| value.as_str().map(|text| text.to_string()))
                    .collect(),
                _ => vec![text.clone()],
            },
            _ => Vec::new(),
        }
    };

    let matches_option = |options: &[String]| -> bool {
        let left_text = left.as_str().map(|text| text.to_string());

        if let Value::Array(values) = left {
            return values.iter().any(|value| {
                value
                    .as_str()
                    .is_some_and(|text| options.iter().any(|option| option == text))
            }) || (values.is_empty() && options.iter().any(|option| option.is_empty()));
        }

        match left_text {
            Some(text) => options.iter().any(|option| option == &text),
            None => options.iter().any(|option| option.is_empty()),
        }
    };

    let options = options(right);

    match operand {
        "IS" => Ok(matches_option(options.as_slice())),
        "IS_NOT" => Ok(!matches_option(options.as_slice())),
        "IS_EMPTY" => Ok(!is_not_empty_text_or_array(left)),
        "IS_NOT_EMPTY" => Ok(is_not_empty_text_or_array(left)),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for select filter"),
        }),
    }
}

fn evaluate_default_filter(
    left: &Value,
    right: &Value,
    operand: &str,
) -> Result<bool, FilterError> {
    match operand {
        "IS" => Ok(left == right),
        "IS_NOT" => Ok(left != right),
        "IS_EMPTY" => Ok(!is_not_empty_text_or_array(left)),
        "IS_NOT_EMPTY" => Ok(is_not_empty_text_or_array(left)),
        "CONTAINS" => Ok(contains(left, right)),
        "DOES_NOT_CONTAIN" => Ok(!contains(left, right)),
        "GREATER_THAN_OR_EQUAL" => {
            Ok(to_number(left).unwrap_or(f64::NAN) >= to_number(right).unwrap_or(f64::NAN))
        }
        "LESS_THAN_OR_EQUAL" => {
            Ok(to_number(left).unwrap_or(f64::NAN) <= to_number(right).unwrap_or(f64::NAN))
        }
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for this filter type"),
        }),
    }
}

fn evaluate_filter(
    filter_type: &str,
    composite_field_sub_field_name: Option<&str>,
    left: &Value,
    right: &Value,
    operand: &str,
) -> Result<bool, FilterError> {
    match filter_type {
        "NUMBER" | "NUMERIC" | "number" => evaluate_number_filter(left, right, operand),
        "DATE" | "DATE_TIME" => evaluate_date_filter(left, right, operand),
        "TEXT" | "MULTI_SELECT" | "FULL_NAME" | "EMAILS" | "PHONES" | "ADDRESS" | "LINKS"
        | "ARRAY" | "array" => evaluate_text_and_array_filter(left, right, operand),
        "RAW_JSON" => evaluate_default_filter(left, right, operand),
        "SELECT" => evaluate_select_filter(left, right, operand),
        "BOOLEAN" | "boolean" => evaluate_boolean_filter(left, right, operand),
        "UUID" => evaluate_uuid_filter(left, right, operand),
        "RATING" => evaluate_number_filter(left, right, operand),
        "RELATION" => evaluate_relation_filter(left, right, operand),
        "CURRENCY" => {
            if composite_field_sub_field_name == Some("currencyCode") {
                evaluate_text_and_array_filter(left, right, operand)
            } else {
                evaluate_number_filter(left, right, operand)
            }
        }
        "ACTOR" => match composite_field_sub_field_name {
            Some("source") => evaluate_select_filter(left, right, operand),
            Some("workspaceMemberId") => evaluate_relation_filter(left, right, operand),
            _ => evaluate_text_and_array_filter(left, right, operand),
        },
        _ => evaluate_default_filter(left, right, operand),
    }
}

struct ResolvedFilter<'a> {
    filter: &'a StepFilter,
    operand: String,
    left_operand: Value,
    right_operand: Value,
}

fn evaluate_filter_group(
    group_id: &str,
    groups: &[StepFilterGroup],
    filters: &[ResolvedFilter<'_>],
) -> Result<bool, FilterError> {
    let Some(group) = groups.iter().find(|group| group.id == group_id) else {
        return Err(FilterError {
            message: format!("Filter group with id {group_id} not found"),
        });
    };

    let mut child_groups = groups
        .iter()
        .filter(|candidate| candidate.parent_step_filter_group_id.as_deref() == Some(group_id))
        .collect::<Vec<_>>();

    child_groups.sort_by(|left, right| {
        left.position_in_step_filter_group
            .unwrap_or(0.0)
            .partial_cmp(&right.position_in_step_filter_group.unwrap_or(0.0))
            .unwrap_or(Ordering::Equal)
    });

    let mut results = filters
        .iter()
        .filter(|filter| filter.filter.step_filter_group_id == group_id)
        .map(|filter| {
            evaluate_filter(
                filter.filter.filter_type.as_str(),
                filter.filter.composite_field_sub_field_name.as_deref(),
                &filter.left_operand,
                &filter.right_operand,
                filter.operand.as_str(),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;

    results.extend(
        child_groups
            .iter()
            .map(|child| evaluate_filter_group(child.id.as_str(), groups, filters))
            .collect::<Result<Vec<_>, _>>()?,
    );

    if results.is_empty() {
        return Ok(true);
    }

    match group.logical_operator.as_str() {
        "AND" => Ok(results.iter().all(|result| *result)),
        "OR" => Ok(results.iter().any(|result| *result)),
        other => Err(FilterError {
            message: format!("Unknown logical operator: {other}"),
        }),
    }
}

pub fn evaluate_step_filters(
    step_filters: &[StepFilter],
    step_filter_groups: &[StepFilterGroup],
    context: &Value,
) -> Result<bool, FilterError> {
    if step_filter_groups.is_empty() && step_filters.is_empty() {
        return Ok(true);
    }

    let mut resolved = Vec::with_capacity(step_filters.len());

    for filter in step_filters {
        let (right_operand, operand) =
            resolve_filter_value_and_operand(&filter.value, filter.operand.as_str(), context);

        resolved.push(ResolvedFilter {
            filter,
            operand,
            left_operand: resolve_input(&Value::String(filter.step_output_key.clone()), context),
            right_operand,
        });
    }

    if !step_filter_groups.is_empty() {
        let group_ids = step_filter_groups
            .iter()
            .map(|group| group.id.as_str())
            .collect::<std::collections::BTreeSet<_>>();

        for filter in step_filters {
            if !group_ids.contains(filter.step_filter_group_id.as_str()) {
                return Err(FilterError {
                    message: format!(
                        "Filter group with id {} not found",
                        filter.step_filter_group_id
                    ),
                });
            }
        }
    }

    let root_groups = step_filter_groups
        .iter()
        .filter(|group| group.parent_step_filter_group_id.is_none())
        .collect::<Vec<_>>();

    if root_groups.is_empty() && !step_filters.is_empty() {
        let mut results = Vec::with_capacity(resolved.len());

        for filter in resolved.iter() {
            results.push(evaluate_filter(
                filter.filter.filter_type.as_str(),
                filter.filter.composite_field_sub_field_name.as_deref(),
                &filter.left_operand,
                &filter.right_operand,
                filter.operand.as_str(),
            )?);
        }

        return Ok(results.iter().all(|result| *result));
    }

    let mut results = Vec::with_capacity(root_groups.len());

    for group in root_groups {
        results.push(evaluate_filter_group(
            group.id.as_str(),
            step_filter_groups,
            &resolved,
        )?);
    }

    Ok(results.iter().all(|result| *result))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn filter(operand: &str, filter_type: &str, key: &str, value: Value) -> StepFilter {
        StepFilter {
            id: String::from("filter-1"),
            filter_type: filter_type.to_string(),
            step_output_key: key.to_string(),
            operand: operand.to_string(),
            value,
            step_filter_group_id: String::from("group-1"),
            position_in_step_filter_group: None,
            field_metadata_id: None,
            composite_field_sub_field_name: None,
            is_full_record: None,
        }
    }

    fn group() -> StepFilterGroup {
        StepFilterGroup {
            id: String::from("group-1"),
            parent_step_filter_group_id: None,
            logical_operator: String::from("AND"),
            position_in_step_filter_group: None,
        }
    }

    fn context() -> Value {
        json!({
            "trigger": {
                "recordId": "record-1",
                "properties": { "after": { "name": "Acme", "employees": 500 } }
            }
        })
    }

    #[test]
    fn a_variable_reference_keeps_its_type() {
        let resolved = resolve_input(&json!("{{trigger.recordId}}"), &context());
        assert_eq!(resolved, json!("record-1"));
    }

    #[test]
    fn a_nested_variable_reference_reads_the_record() {
        let resolved = resolve_input(&json!("{{trigger.properties.after.employees}}"), &context());
        assert_eq!(resolved, json!(500));
    }

    #[test]
    fn a_template_around_a_variable_is_stringified() {
        let resolved = resolve_input(&json!("id-{{trigger.recordId}}"), &context());
        assert_eq!(resolved, json!("id-record-1"));
    }

    #[test]
    fn a_missing_path_resolves_to_null() {
        let resolved = resolve_input(&json!("{{trigger.properties.after.nope}}"), &context());
        assert_eq!(resolved, json!(null));
    }

    #[test]
    fn an_is_filter_compares_the_trigger_value() {
        let filters = vec![filter(
            "IS",
            "TEXT",
            "{{trigger.properties.after.name}}",
            json!("Acme"),
        )];

        assert!(evaluate_step_filters(&filters, &[group()], &context()).expect("the filter runs"));
    }

    #[test]
    fn a_filter_that_does_not_match_rejects_the_event() {
        let filters = vec![filter(
            "IS",
            "TEXT",
            "{{trigger.properties.after.name}}",
            json!("Other"),
        )];

        assert!(!evaluate_step_filters(&filters, &[group()], &context()).expect("the filter runs"));
    }

    #[test]
    fn a_number_filter_compares_numerically() {
        let filters = vec![filter(
            "GREATER_THAN_OR_EQUAL",
            "NUMBER",
            "{{trigger.properties.after.employees}}",
            json!(100),
        )];

        assert!(evaluate_step_filters(&filters, &[group()], &context()).expect("the filter runs"));
    }

    #[test]
    fn an_or_group_accepts_one_matching_filter() {
        let mut first = filter(
            "IS",
            "TEXT",
            "{{trigger.properties.after.name}}",
            json!("Other"),
        );
        first.id = String::from("filter-1");
        let mut second = filter(
            "IS",
            "TEXT",
            "{{trigger.properties.after.name}}",
            json!("Acme"),
        );
        second.id = String::from("filter-2");

        let mut or_group = group();
        or_group.logical_operator = String::from("OR");

        assert!(
            evaluate_step_filters(&[first, second], &[or_group], &context())
                .expect("the filter runs")
        );
    }

    #[test]
    fn an_unknown_group_is_refused() {
        let mut orphan = filter("IS", "TEXT", "{{trigger.recordId}}", json!("record-1"));
        orphan.step_filter_group_id = String::from("group-missing");

        let error = evaluate_step_filters(&[orphan], &[group()], &context())
            .expect_err("the filter is refused");
        assert!(error.message.contains("group-missing"));
    }
}
