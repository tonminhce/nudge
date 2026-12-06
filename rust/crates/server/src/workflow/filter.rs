use std::cmp::Ordering;

use chrono::DateTime;
use chrono::Datelike;
use chrono::NaiveDate;
use chrono::Timelike;
use chrono::Utc;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

use crate::workflow::variable;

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

fn resolve_input(value: &Value, context: &Value) -> Option<Value> {
    variable::resolve::resolve_input(value, context)
        .as_json()
        .cloned()
}

fn is_defined(value: Option<&Value>) -> bool {
    matches!(
        value,
        Some(
            Value::Number(_)
                | Value::String(_)
                | Value::Bool(_)
                | Value::Array(_)
                | Value::Object(_)
        )
    )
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
) -> (Option<Value>, String) {
    let resolved = variable::resolve::resolve_input(value, context);
    let switches_to_emptiness = variable::resolve::is_variable_reference(value)
        && matches!(resolved.as_json(), Some(Value::Null));
    let resolved_value = resolved.as_json().cloned();

    if !switches_to_emptiness {
        return (resolved_value, operand.to_string());
    }

    (
        resolved_value,
        emptiness_operand(operand)
            .map(|operand| operand.to_string())
            .unwrap_or_else(|| operand.to_string()),
    )
}

fn is_not_empty_text_or_array(value: Option<&Value>) -> bool {
    match value {
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Array(values)) => !values.is_empty(),
        _ => false,
    }
}

fn is_non_empty_string(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::String(text)) if !text.is_empty())
}

fn js_string(value: Option<&Value>) -> String {
    match value {
        None => String::from("undefined"),
        Some(value) => variable::value::js_to_string(value),
    }
}

fn js_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(flag)) => {
            if *flag {
                1.0
            } else {
                0.0
            }
        }
        Some(Value::Number(number)) => number.as_f64().unwrap_or(f64::NAN),
        Some(Value::String(text)) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return 0.0;
            }

            trimmed.parse::<f64>().unwrap_or(f64::NAN)
        }
        Some(Value::Array(values)) => match values.len() {
            0 => 0.0,
            1 => js_number(values.first()),
            _ => f64::NAN,
        },
        Some(Value::Object(_)) => f64::NAN,
    }
}

fn parse_json(value: &str) -> Option<Value> {
    if value.is_empty() {
        return None;
    }

    match serde_json::from_str::<Value>(format!("[{value}]").as_str()) {
        Ok(Value::Array(values)) => values.into_iter().next(),
        _ => None,
    }
}

fn js_is_equal(left: Option<&Value>, right: Option<&Value>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

fn js_strict_eq(left: Option<&Value>, right: Option<&Value>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(Value::Array(_)), Some(_)) | (Some(Value::Object(_)), Some(_)) => false,
        (Some(_), Some(Value::Array(_))) | (Some(_), Some(Value::Object(_))) => false,
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

fn to_primitive(value: Option<&Value>) -> Option<Value> {
    match value {
        Some(Value::Array(values)) => Some(Value::String(
            values
                .iter()
                .map(|entry| js_string(Some(entry)))
                .collect::<Vec<_>>()
                .join(","),
        )),
        Some(Value::Object(_)) => Some(Value::String(String::from("[object Object]"))),
        other => other.cloned(),
    }
}

fn js_number_of_text(text: &str) -> f64 {
    js_number(Some(&Value::String(text.to_string())))
}

fn js_loose_eq(left: Option<&Value>, right: Option<&Value>) -> bool {
    let left = to_primitive(left);
    let right = to_primitive(right);

    match (left.as_ref(), right.as_ref()) {
        (None | Some(Value::Null), None | Some(Value::Null)) => return true,
        (None | Some(Value::Null), Some(_)) | (Some(_), None | Some(Value::Null)) => return false,
        _ => {}
    }

    match (left.as_ref(), right.as_ref()) {
        (Some(Value::Bool(flag)), Some(Value::Bool(other))) => flag == other,
        (Some(Value::Number(left)), Some(Value::Number(right))) => left.as_f64() == right.as_f64(),
        (Some(Value::String(left)), Some(Value::String(right))) => left == right,
        (Some(Value::Number(left)), Some(Value::String(right))) => {
            left.as_f64().unwrap_or(f64::NAN) == js_number_of_text(right)
        }
        (Some(Value::String(left)), Some(Value::Number(right))) => {
            js_number_of_text(left) == right.as_f64().unwrap_or(f64::NAN)
        }
        (Some(Value::Bool(flag)), Some(other)) => js_number(Some(other)) == f64::from(*flag),
        (Some(other), Some(Value::Bool(flag))) => js_number(Some(other)) == f64::from(*flag),
        _ => false,
    }
}

fn contains(left: Option<&Value>, right: Option<&Value>) -> bool {
    if let (Some(Value::Array(left)), Some(Value::Array(right))) = (left, right) {
        return left
            .iter()
            .any(|item| right.iter().any(|candidate| candidate == item));
    }

    if let Some(Value::String(right_text)) = right {
        let parsed = parse_json(right_text.as_str());

        match left {
            Some(Value::Array(left)) => {
                return match parsed {
                    Some(Value::Array(options)) => options.iter().any(|item| left.contains(item)),
                    _ => left.iter().any(|item| Some(item) == right),
                }
            }
            Some(Value::String(left)) => {
                return match parsed {
                    Some(Value::Array(options)) => options.iter().any(|item| {
                        let text = js_string(Some(item));
                        left.contains(text.as_str())
                    }),
                    _ => left.contains(right_text.as_str()),
                }
            }
            _ => {}
        }
    }

    js_string(left).contains(js_string(right).as_str())
}

fn is_null_equivalent_text(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Null) => true,
        Some(Value::String(text)) => text.is_empty(),
        _ => false,
    }
}

fn is_null_equivalent_array(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Array(values)) => values.is_empty(),
        Some(Value::Null) => true,
        _ => false,
    }
}

fn default_null_equivalent_value(
    value: Option<&Value>,
    field_metadata_type: &str,
    key: Option<&str>,
) -> Option<Value> {
    let text = || is_null_equivalent_text(value).then(|| Value::String(String::new()));
    let array = || is_null_equivalent_array(value).then(|| Value::Array(Vec::new()));

    match field_metadata_type {
        "TEXT" => text(),
        "MULTI_SELECT" | "ARRAY" => array(),
        "ACTOR" => match key {
            Some("name") => text(),
            _ => None,
        },
        "ADDRESS" => match key {
            Some("addressStreet1")
            | Some("addressStreet2")
            | Some("addressCity")
            | Some("addressState")
            | Some("addressPostcode")
            | Some("addressCountry") => text(),
            _ => None,
        },
        "EMAILS" => match key {
            Some("primaryEmail") => text(),
            Some("additionalEmails") => array(),
            _ => None,
        },
        "LINKS" => match key {
            Some("primaryLinkUrl") | Some("primaryLinkLabel") => text(),
            Some("secondaryLinks") => array(),
            _ => None,
        },
        "PHONES" => match key {
            Some("primaryPhoneNumber")
            | Some("primaryPhoneCountryCode")
            | Some("primaryPhoneCallingCode") => text(),
            Some("additionalPhones") => array(),
            _ => None,
        },
        "RICH_TEXT" => match key {
            Some("markdown") => text(),
            _ => None,
        },
        "FULL_NAME" => match key {
            Some("firstName") | Some("lastName") => text(),
            _ => None,
        },
        _ => None,
    }
}

fn parse_instant(value: Option<&Value>) -> Option<DateTime<Utc>> {
    let text = js_string(value);

    DateTime::parse_from_rfc3339(text.as_str())
        .ok()
        .map(|date_time| date_time.with_timezone(&Utc))
}

fn parse_plain_date(value: Option<&Value>) -> Option<NaiveDate> {
    let text = js_string(value);

    NaiveDate::parse_from_str(text.as_str(), "%Y-%m-%d").ok()
}

fn parse_date_operand(value: Option<&Value>) -> Option<DateTime<Utc>> {
    parse_instant(value).or_else(|| {
        parse_plain_date(value)
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .map(|date_time| date_time.and_utc())
    })
}

fn evaluate_number_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    let is_left_empty =
        !is_defined(left) || matches!(left, Some(Value::String(text)) if text.is_empty());
    let left_number = js_number(left);
    let right_number = js_number(right);

    match operand {
        "GREATER_THAN_OR_EQUAL" => Ok(!is_left_empty && left_number >= right_number),
        "LESS_THAN_OR_EQUAL" => Ok(!is_left_empty && left_number <= right_number),
        "IS_EMPTY" => Ok(is_left_empty),
        "IS_NOT_EMPTY" => Ok(!is_left_empty),
        "IS" => Ok(!is_left_empty && left_number == right_number),
        "IS_NOT" => Ok(is_left_empty || left_number != right_number),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for number filter"),
        }),
    }
}

fn parse_rating_rank(value: Option<&Value>) -> Option<f64> {
    match value {
        Some(Value::Number(number)) => number.as_f64().filter(|number| number.is_finite()),
        Some(Value::String(text)) if !text.is_empty() => {
            if let Some(rank) = text.strip_prefix("RATING_") {
                if !rank.is_empty() && rank.chars().all(|character| character.is_ascii_digit()) {
                    return rank.parse::<f64>().ok();
                }
            }

            let number = js_number_of_text(text.as_str());
            number.is_finite().then_some(number)
        }
        _ => None,
    }
}

fn evaluate_rating_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    let left_rank = parse_rating_rank(left);
    let right_rank = parse_rating_rank(right);
    let ranks = left_rank.zip(right_rank);

    match operand {
        "IS" => Ok(left_rank.is_some() && left_rank == right_rank),
        "IS_NOT" => Ok(left_rank.is_none() || left_rank != right_rank),
        "GREATER_THAN_OR_EQUAL" => Ok(ranks.is_some_and(|(left, right)| left >= right)),
        "LESS_THAN_OR_EQUAL" => Ok(ranks.is_some_and(|(left, right)| left <= right)),
        "IS_EMPTY" => Ok(left_rank.is_none()),
        "IS_NOT_EMPTY" => Ok(left_rank.is_some()),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for rating filter"),
        }),
    }
}

fn parse_raw_json_operand(value: Option<&Value>) -> Option<Value> {
    match value {
        Some(Value::String(text)) if text.trim() == "null" => None,
        Some(Value::String(text)) => match parse_json(text.as_str()) {
            Some(Value::Null) | None => Some(Value::String(text.to_string())),
            Some(parsed) => Some(parsed),
        },
        other => other.cloned(),
    }
}

fn evaluate_raw_json_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    let json_value = parse_raw_json_operand(left);
    let is_empty = !is_defined(json_value.as_ref())
        || matches!(&json_value, Some(Value::String(text)) if text.is_empty());
    let search_text = match right {
        None | Some(Value::Null) => String::new(),
        Some(value) => js_string(Some(value)),
    };
    let serialized = match &json_value {
        Some(value) => serde_json::to_string(value).unwrap_or_default(),
        None => String::from("undefined"),
    };
    let contains_search = !is_empty
        && serialized
            .to_lowercase()
            .contains(search_text.to_lowercase().as_str());

    match operand {
        "CONTAINS" => Ok(contains_search),
        "DOES_NOT_CONTAIN" => Ok(!contains_search),
        "IS_EMPTY" => Ok(is_empty),
        "IS_NOT_EMPTY" => Ok(!is_empty),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for raw JSON filter"),
        }),
    }
}

fn evaluate_text_and_array_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
    field_metadata_type: &str,
    composite_field_sub_field_name: Option<&str>,
) -> Result<bool, FilterError> {
    let null_equivalent =
        default_null_equivalent_value(right, field_metadata_type, composite_field_sub_field_name)
            .is_some();

    match operand {
        "CONTAINS" => {
            Ok(contains(left, right) || (null_equivalent && !is_not_empty_text_or_array(left)))
        }
        "DOES_NOT_CONTAIN" => {
            Ok(!contains(left, right) || (null_equivalent && is_not_empty_text_or_array(left)))
        }
        "IS" => Ok(js_is_equal(left, right)),
        "IS_NOT" => Ok(!js_is_equal(left, right)),
        "IS_EMPTY" => Ok(!is_not_empty_text_or_array(left)),
        "IS_NOT_EMPTY" => Ok(is_not_empty_text_or_array(left)),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for this filter type"),
        }),
    }
}

fn parse_boolean_from_string_value(value: Option<&Value>) -> Option<Value> {
    match value {
        Some(Value::String(text)) if text == "true" => Some(Value::Bool(true)),
        Some(Value::String(text)) if text == "false" => Some(Value::Bool(false)),
        other => other.cloned(),
    }
}

fn evaluate_boolean_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    let left = parse_boolean_from_string_value(left);
    let right = parse_boolean_from_string_value(right);

    match operand {
        "IS" => Ok(js_strict_eq(left.as_ref(), right.as_ref())),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for boolean filter"),
        }),
    }
}

fn evaluate_uuid_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    match operand {
        "IS" => Ok(js_strict_eq(left, right)),
        "IS_NOT" => Ok(!js_strict_eq(left, right)),
        "IS_EMPTY" => Ok(!is_non_empty_string(left)),
        "IS_NOT_EMPTY" => Ok(is_non_empty_string(left)),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for uuid filter"),
        }),
    }
}

fn relation_identifier(value: Option<&Value>) -> Option<&Value> {
    match value {
        Some(Value::Object(fields)) => fields.get("id").or(value),
        other => other,
    }
}

fn evaluate_relation_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    let left = relation_identifier(left);
    let right = relation_identifier(right);

    match operand {
        "IS" => Ok(js_strict_eq(left, right)),
        "IS_NOT" => Ok(!js_strict_eq(left, right)),
        "IS_EMPTY" => Ok(!is_non_empty_string(left)),
        "IS_NOT_EMPTY" => Ok(is_non_empty_string(left)),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for relation filter"),
        }),
    }
}

fn evaluate_currency_code_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    match operand {
        "IS" => Ok(contains(left, right)),
        "IS_NOT" => Ok(!contains(left, right)),
        "IS_EMPTY" => Ok(!is_non_empty_string(left)),
        "IS_NOT_EMPTY" => Ok(is_non_empty_string(left)),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for currency filter"),
        }),
    }
}

const RELATIVE_DATE_UNITS: [&str; 8] = [
    "SECOND", "MINUTE", "HOUR", "DAY", "WEEK", "MONTH", "QUARTER", "YEAR",
];

#[derive(Debug, Clone, PartialEq, Eq)]
enum RelativeAmount {
    Absent,
    Nullish,
    Value(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RelativeDateFilter {
    direction: &'static str,
    unit: &'static str,
    amount: RelativeAmount,
    first_day_of_week: i64,
}

fn start_of_day(value: DateTime<Utc>) -> DateTime<Utc> {
    match value.date_naive().and_hms_opt(0, 0, 0) {
        Some(start) => start.and_utc(),
        None => value,
    }
}

fn add_months(value: DateTime<Utc>, months: i64) -> DateTime<Utc> {
    let amount = chrono::Months::new(months.unsigned_abs().min(u64::from(u32::MAX)) as u32);
    if months >= 0 {
        value.checked_add_months(amount).unwrap_or(value)
    } else {
        value.checked_sub_months(amount).unwrap_or(value)
    }
}

fn iso_day_of_week(value: DateTime<Utc>) -> i64 {
    i64::from(value.weekday().num_days_from_monday()) + 1
}

fn period_start(now: DateTime<Utc>, unit: &str, first_day_of_week: i64) -> DateTime<Utc> {
    match unit {
        "SECOND" => now.with_nanosecond(0).unwrap_or(now),
        "MINUTE" => now
            .with_second(0)
            .and_then(|value| value.with_nanosecond(0))
            .unwrap_or(now),
        "HOUR" => now
            .with_minute(0)
            .and_then(|value| value.with_second(0))
            .and_then(|value| value.with_nanosecond(0))
            .unwrap_or(now),
        "DAY" => start_of_day(now),
        "WEEK" => {
            let shift = (iso_day_of_week(now) - first_day_of_week + 7) % 7;
            start_of_day(now) - chrono::Duration::days(shift)
        }
        "MONTH" => start_of_day(now) - chrono::Duration::days(i64::from(now.day0())),
        "QUARTER" => {
            let month_start = start_of_day(now) - chrono::Duration::days(i64::from(now.day0()));
            let quarter_month = (now.month0() / 3) * 3 + 1;
            month_start.with_month(quarter_month).unwrap_or(month_start)
        }
        "YEAR" => start_of_day(now) - chrono::Duration::days(i64::from(now.ordinal0())),
        _ => now,
    }
}

fn next_period_start(now: DateTime<Utc>, unit: &str, first_day_of_week: i64) -> DateTime<Utc> {
    let start = period_start(now, unit, first_day_of_week);
    match unit {
        "SECOND" => start + chrono::Duration::seconds(1),
        "MINUTE" => start + chrono::Duration::minutes(1),
        "HOUR" => start + chrono::Duration::hours(1),
        "DAY" => start + chrono::Duration::days(1),
        "WEEK" => start + chrono::Duration::weeks(1),
        "MONTH" => add_months(start, 1),
        "QUARTER" => add_months(start, 3),
        "YEAR" => add_months(start, 12),
        _ => start,
    }
}

fn shift_units(value: DateTime<Utc>, unit: &str, signed_amount: i64) -> DateTime<Utc> {
    match unit {
        "SECOND" => value + chrono::Duration::seconds(signed_amount),
        "MINUTE" => value + chrono::Duration::minutes(signed_amount),
        "HOUR" => value + chrono::Duration::hours(signed_amount),
        "DAY" => value + chrono::Duration::days(signed_amount),
        "WEEK" => value + chrono::Duration::weeks(signed_amount),
        "MONTH" => add_months(value, signed_amount),
        "QUARTER" => add_months(value, signed_amount * 3),
        "YEAR" => add_months(value, signed_amount * 12),
        _ => value,
    }
}

fn relative_direction(raw: Option<&Value>) -> Option<&'static str> {
    match raw {
        Some(Value::String(text)) => match text.as_str() {
            "NEXT" => Some("NEXT"),
            "THIS" => Some("THIS"),
            "PAST" => Some("PAST"),
            _ => None,
        },
        _ => None,
    }
}

fn relative_unit(raw: Option<&Value>) -> Option<&'static str> {
    match raw {
        Some(Value::String(text)) => RELATIVE_DATE_UNITS
            .into_iter()
            .find(|unit| *unit == text.as_str()),
        _ => None,
    }
}

fn relative_amount(raw: Option<&Value>) -> Option<RelativeAmount> {
    match raw {
        None => Some(RelativeAmount::Absent),
        Some(Value::Null) => Some(RelativeAmount::Nullish),
        Some(value) => {
            let number = js_number(Some(value));
            if number.is_finite() && number.fract() == 0.0 && number > 0.0 {
                Some(RelativeAmount::Value(number as i64))
            } else {
                None
            }
        }
    }
}

fn relative_first_day_of_week(raw: Option<&Value>) -> Option<i64> {
    match raw {
        None | Some(Value::Null) => Some(1),
        Some(Value::String(text)) => match text.as_str() {
            "MONDAY" => Some(1),
            "SATURDAY" => Some(6),
            "SUNDAY" => Some(7),
            _ => None,
        },
        Some(_) => None,
    }
}

fn parse_relative_date_filter(text: &str) -> Option<RelativeDateFilter> {
    let object = parse_json(text)?.as_object().cloned()?;
    let direction = relative_direction(object.get("direction"))?;
    let unit = relative_unit(object.get("unit"))?;
    let amount = relative_amount(object.get("amount"))?;
    let first_day_of_week = relative_first_day_of_week(object.get("firstDayOfTheWeek"))?;
    if !matches!(
        object.get("timezone"),
        None | Some(Value::Null) | Some(Value::String(_))
    ) {
        return None;
    }
    if matches!(amount, RelativeAmount::Absent) && direction != "THIS" {
        return None;
    }
    Some(RelativeDateFilter {
        direction,
        unit,
        amount,
        first_day_of_week,
    })
}

fn relative_window(
    now: DateTime<Utc>,
    filter: &RelativeDateFilter,
) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    let amount = match &filter.amount {
        RelativeAmount::Value(amount) => *amount,
        RelativeAmount::Absent | RelativeAmount::Nullish => {
            if filter.direction == "THIS" {
                0
            } else {
                return None;
            }
        }
    };
    let start = match filter.direction {
        "NEXT" => next_period_start(now, filter.unit, filter.first_day_of_week),
        _ => period_start(now, filter.unit, filter.first_day_of_week),
    };
    let end = match filter.direction {
        "NEXT" => shift_units(start, filter.unit, amount),
        "PAST" => start,
        _ => next_period_start(now, filter.unit, filter.first_day_of_week),
    };
    let start = match filter.direction {
        "PAST" => shift_units(start, filter.unit, -amount),
        _ => start,
    };
    Some((start, end))
}

fn evaluate_relative_date_filter(left: DateTime<Utc>, right: Option<&Value>) -> bool {
    let Some(filter) = parse_relative_date_filter(&js_string(right)) else {
        return false;
    };
    match relative_window(Utc::now(), &filter) {
        Some((start, end)) => left >= start && left < end,
        None => false,
    }
}

fn evaluate_date_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    let is_left_empty =
        !is_defined(left) || matches!(left, Some(Value::String(text)) if text.is_empty());

    match operand {
        "IS_EMPTY" => return Ok(is_left_empty),
        "IS_NOT_EMPTY" => return Ok(!is_left_empty),
        _ => {}
    }

    let Some(left_instant) = parse_date_operand(left) else {
        return Ok(false);
    };

    let right_instant = parse_date_operand(right);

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
        "IS_RELATIVE" => Ok(evaluate_relative_date_filter(left_instant, right)),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for date filter"),
        }),
    }
}

fn evaluate_select_filter(
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    let options = |value: Option<&Value>| -> Vec<String> {
        match value {
            Some(Value::Array(values)) => values
                .iter()
                .filter_map(|value| value.as_str().map(|text| text.to_string()))
                .collect(),
            Some(Value::String(text)) => match serde_json::from_str::<Value>(text) {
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
        let non_empty = options
            .iter()
            .filter(|option| !option.is_empty())
            .cloned()
            .collect::<Vec<_>>();
        let has_empty_option = non_empty.len() != options.len();

        if let Some(Value::Array(values)) = left {
            return values.iter().any(|value| {
                value
                    .as_str()
                    .is_some_and(|text| non_empty.iter().any(|option| option == text))
            }) || (has_empty_option && values.is_empty());
        }

        match left.and_then(Value::as_str) {
            Some(text) => non_empty.iter().any(|option| option == text),
            None => has_empty_option,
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
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
    filter_type: &str,
) -> Result<bool, FilterError> {
    match operand {
        "IS" => Ok(js_loose_eq(left, right)),
        "IS_NOT" => Ok(!js_loose_eq(left, right)),
        "IS_EMPTY" => Ok(!is_not_empty_text_or_array(left)),
        "IS_NOT_EMPTY" => Ok(is_not_empty_text_or_array(left)),
        "CONTAINS" => Ok(contains(left, right)),
        "DOES_NOT_CONTAIN" => Ok(!contains(left, right)),
        "GREATER_THAN_OR_EQUAL" => Ok(js_number(left) >= js_number(right)),
        "LESS_THAN_OR_EQUAL" => Ok(js_number(left) <= js_number(right)),
        _ => Err(FilterError {
            message: format!("Operand {operand} not supported for {filter_type} filter type"),
        }),
    }
}

fn evaluate_filter(
    filter_type: &str,
    composite_field_sub_field_name: Option<&str>,
    left: Option<&Value>,
    right: Option<&Value>,
    operand: &str,
) -> Result<bool, FilterError> {
    match filter_type {
        "NUMBER" | "NUMERIC" | "number" => evaluate_number_filter(left, right, operand),
        "DATE" | "DATE_TIME" => evaluate_date_filter(left, right, operand),
        "TEXT" | "MULTI_SELECT" | "FULL_NAME" | "EMAILS" | "PHONES" | "ADDRESS" | "LINKS"
        | "ARRAY" | "array" => evaluate_text_and_array_filter(
            left,
            right,
            operand,
            filter_type,
            composite_field_sub_field_name,
        ),
        "RAW_JSON" => evaluate_raw_json_filter(left, right, operand),
        "SELECT" => evaluate_select_filter(left, right, operand),
        "BOOLEAN" | "boolean" => evaluate_boolean_filter(left, right, operand),
        "UUID" => evaluate_uuid_filter(left, right, operand),
        "RATING" => evaluate_rating_filter(left, right, operand),
        "RELATION" => evaluate_relation_filter(left, right, operand),
        "CURRENCY" => {
            if composite_field_sub_field_name == Some("currencyCode") {
                evaluate_currency_code_filter(left, right, operand)
            } else {
                evaluate_number_filter(left, right, operand)
            }
        }
        "ACTOR" => match composite_field_sub_field_name {
            Some("source") => evaluate_select_filter(left, right, operand),
            Some("workspaceMemberId") => evaluate_relation_filter(left, right, operand),
            _ => evaluate_text_and_array_filter(
                left,
                right,
                operand,
                "TEXT",
                composite_field_sub_field_name,
            ),
        },
        _ => evaluate_default_filter(left, right, operand, filter_type),
    }
}

struct ResolvedFilter<'a> {
    filter: &'a StepFilter,
    operand: String,
    left_operand: Option<Value>,
    right_operand: Option<Value>,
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
                filter.left_operand.as_ref(),
                filter.right_operand.as_ref(),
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
                filter.left_operand.as_ref(),
                filter.right_operand.as_ref(),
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
        assert_eq!(resolved, Some(json!("record-1")));
    }

    #[test]
    fn a_nested_variable_reference_reads_the_record() {
        let resolved = resolve_input(&json!("{{trigger.properties.after.employees}}"), &context());
        assert_eq!(resolved, Some(json!(500)));
    }

    #[test]
    fn a_template_around_a_variable_is_stringified() {
        let resolved = resolve_input(&json!("id-{{trigger.recordId}}"), &context());
        assert_eq!(resolved, Some(json!("id-record-1")));
    }

    #[test]
    fn a_missing_path_reaches_the_filter_undefined() {
        let resolved = resolve_input(&json!("{{trigger.properties.after.nope}}"), &context());
        assert_eq!(resolved, None);
        assert!(
            !is_defined(resolved.as_ref()),
            "the reference answers undefined for an unresolved reference, which is not the json null a literal null reaches the filter as"
        );
    }

    fn reference_capture() -> Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../parity/workflow/handlebars/resolveInput.ref-2026-12-05.json"
        );
        let raw = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("reference capture at {path}: {error}"));

        serde_json::from_str(&raw).expect("the reference capture is json")
    }

    fn matrix_context() -> Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../parity/workflow/resolver-matrix.json"
        );
        let raw = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("resolver matrix at {path}: {error}"));
        let matrix: Value = serde_json::from_str(&raw).expect("the matrix is json");

        matrix
            .get("context")
            .cloned()
            .expect("the matrix carries its context")
    }

    fn sort_keys(value: &Value) -> Value {
        match value {
            Value::Object(fields) => {
                let mut entries = fields
                    .iter()
                    .map(|(key, entry)| (key.clone(), sort_keys(entry)))
                    .collect::<Vec<(String, Value)>>();

                entries.sort_by(|left, right| left.0.cmp(&right.0));

                Value::Object(entries.into_iter().collect())
            }
            Value::Array(values) => Value::Array(values.iter().map(sort_keys).collect()),
            other => other.clone(),
        }
    }

    fn surface(value: Option<&Value>) -> String {
        match value {
            None => String::from("undefined"),
            Some(value) => sort_keys(value).to_string(),
        }
    }

    fn answer(row: &Value, field: &str) -> Option<RefAnswer> {
        let state = row.get(field)?;

        if state.is_null() {
            return None;
        }

        match state.get("state").and_then(Value::as_str) {
            Some("undefined") => Some(RefAnswer::Undefined),
            Some("json") => Some(RefAnswer::Json(
                state
                    .get("value")
                    .unwrap_or_else(|| panic!("{field} carries no value"))
                    .clone(),
            )),
            other => panic!("{field} state is {other:?}"),
        }
    }

    #[derive(Debug, PartialEq)]
    enum RefAnswer {
        Undefined,
        Json(Value),
    }

    fn assert_answer(
        row: &Value,
        field: &str,
        actual: variable::value::VariableValue,
        label: &str,
    ) {
        let input = row.get("input").cloned().unwrap_or(Value::Null);
        let id = row.get("id").and_then(Value::as_str).unwrap_or_default();
        let expected = answer(row, field)
            .unwrap_or_else(|| panic!("{id} carries no {field} leg in the reference capture"));

        match expected {
            RefAnswer::Undefined => assert!(
                actual.is_undefined(),
                "{id} {label} for {input}: the reference says undefined, the port answers {actual:?}"
            ),
            RefAnswer::Json(value) => {
                let port = sort_keys(&actual.as_json().cloned().unwrap_or(Value::Null));

                assert_eq!(
                    port, value,
                    "{id} {label} for {input}: the port answers {port}"
                );
            }
        }
    }

    #[test]
    fn the_step_filter_resolver_answers_the_reference_matrix() {
        let capture = reference_capture();
        let context = matrix_context();
        let rows = capture
            .get("rows")
            .and_then(Value::as_array)
            .expect("the capture carries rows");
        let mut checked = 0_usize;

        for row in rows {
            let input = row
                .get("input")
                .cloned()
                .unwrap_or_else(|| panic!("a matrix row has no input"));
            let id = row
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let resolved = variable::resolve::resolve_input(&input, &context);

            assert_answer(row, "resolved", resolved, "resolveInput");
            assert_eq!(
                variable::resolve::is_variable_reference(&input),
                row.get("isReference").and_then(Value::as_bool) == Some(true),
                "{id} isVariableReference for {input}"
            );
            let expected_surface = answer(row, "resolved")
                .map(|expected| match expected {
                    RefAnswer::Undefined => None,
                    RefAnswer::Json(value) => Some(value),
                })
                .unwrap_or_else(|| panic!("{id} carries no resolved leg in the reference capture"));

            assert_eq!(
                surface(resolve_input(&input, &context).as_ref()),
                surface(expected_surface.as_ref()),
                "{id} step-filter surface for {input}: the filter seam must not collapse undefined into null"
            );

            if let Value::String(text) = &input {
                assert_answer(
                    row,
                    "eval",
                    variable::path::eval_from_context(text, &context),
                    "evalFromContext",
                );

                let rendered = variable::resolve::resolve_string_template(text, &context);
                let expected = answer(row, "template").unwrap_or_else(|| {
                    panic!("{id} carries no template leg in the reference capture")
                });

                match expected {
                    RefAnswer::Undefined => {
                        assert_eq!(rendered, "undefined", "{id} template for {text}")
                    }
                    RefAnswer::Json(value) => {
                        let reference_text = value.as_str().unwrap_or_else(|| {
                            panic!("{id} template reference answer is not a string: {value}")
                        });
                        let comparable = |text: &str| -> Value {
                            match serde_json::from_str::<Value>(text) {
                                Ok(parsed @ (Value::Object(_) | Value::Array(_))) => {
                                    sort_keys(&parsed)
                                }
                                _ => Value::String(text.to_string()),
                            }
                        };

                        assert_eq!(
                            comparable(rendered.as_str()),
                            comparable(reference_text),
                            "{id} template for {text}"
                        );
                    }
                }
            }

            let (pair_value, switched) = resolve_filter_value_and_operand(&input, "IS", &context);

            assert_eq!(
                surface(pair_value.as_ref()),
                surface(expected_surface.as_ref()),
                "{id} value slot of the operand pair for {input}"
            );
            assert_eq!(
                switched == "IS_EMPTY",
                row.get("operandSwitch").and_then(Value::as_bool) == Some(true),
                "{id} emptiness operand switch for {input}: the reference switches on a resolved null only"
            );

            checked += 6;

            if matches!(input, Value::String(_)) {
                checked += 2;
            }
        }

        assert!(
            rows.len() >= 40,
            "the reference capture carries {} rows, not the 48 the resolver matrix declares",
            rows.len()
        );
        println!(
            "RESOLVER_MATRIX MATCHED={checked} ROWS={} STRINGS={}",
            rows.len(),
            rows.iter()
                .filter(|row| matches!(row.get("input"), Some(Value::String(_))))
                .count()
        );
    }

    #[test]
    fn the_emptiness_operand_table_matches_the_reference() {
        let context = matrix_context();
        let capture = reference_capture();
        let rows = capture
            .get("rows")
            .and_then(Value::as_array)
            .expect("the capture carries rows");
        let null_row = rows
            .iter()
            .find(|row| row.get("id").and_then(Value::as_str) == Some("R16"))
            .expect(
                "the reference capture carries the row whose reference answer is a resolved null",
            );
        let undefined_row = rows
            .iter()
            .find(|row| {
                row.get("resolved")
                    .and_then(|state| state.get("state"))
                    .and_then(Value::as_str)
                    == Some("undefined")
                    && row.get("isReference").and_then(Value::as_bool) == Some(true)
            })
            .expect("the reference capture carries a variable reference the reference resolves to undefined");

        let mapping = [
            ("IS", "IS_EMPTY"),
            ("IS_NOT", "IS_NOT_EMPTY"),
            ("CONTAINS", "IS_EMPTY"),
            ("DOES_NOT_CONTAIN", "IS_NOT_EMPTY"),
            ("BEFORE", "BEFORE"),
            ("IN", "IN"),
        ];

        let null_id = null_row
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let null_input = null_row
            .get("input")
            .cloned()
            .unwrap_or_else(|| panic!("{null_id} carries no input"));
        let undefined_id = undefined_row
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let undefined_input = undefined_row
            .get("input")
            .cloned()
            .unwrap_or_else(|| panic!("{undefined_id} carries no input"));

        for (operand, expected) in mapping {
            assert_eq!(
                resolve_filter_value_and_operand(&null_input, operand, &context).1,
                expected,
                "a resolved null turns {operand} into the reference's emptiness operand"
            );

            assert_eq!(
                resolve_filter_value_and_operand(&undefined_input, operand, &context).1,
                operand,
                "the reference compares the resolved value with !== null, so an undefined answer keeps {operand}"
            );
        }

        println!(
            "OPERAND_TABLE MATCHED={} NULL={null_id} UNDEFINED={undefined_id}",
            mapping.len() * 2,
        );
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

    fn reference_definitions() -> Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../parity/workflow/definitions/ref-workflowVersion-2026-12-05.json"
        );
        let raw = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("reference definitions at {path}: {error}"));

        serde_json::from_str(&raw).expect("the reference definitions capture is json")
    }

    fn reference_steps() -> Vec<Value> {
        let versions = reference_definitions()
            .get("versions")
            .and_then(Value::as_array)
            .expect("the definitions capture carries versions")
            .clone();

        assert!(
            versions.len() > 1,
            "the reference capture holds {} workflowVersion rows, so the definition legs would not be two-authored",
            versions.len()
        );

        let steps = versions
            .iter()
            .flat_map(|version| {
                version
                    .get("steps")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>();

        assert!(
            !steps.is_empty(),
            "the reference capture carries no authored steps, so the definition legs would be vacuous"
        );

        steps
    }

    fn tokens_inside(value: &Value) -> Vec<String> {
        let mut found = Vec::new();

        match value {
            Value::String(text) => {
                for (_, _, token) in variable::resolve::find_variable_tokens(text) {
                    found.push(
                        token
                            .trim_start_matches("{{")
                            .trim_end_matches("}}")
                            .trim()
                            .to_string(),
                    );
                }
            }
            Value::Array(items) => {
                for item in items {
                    found.extend(tokens_inside(item));
                }
            }
            Value::Object(fields) => {
                for item in fields.values() {
                    found.extend(tokens_inside(item));
                }
            }
            _ => {}
        }

        found
    }

    fn planted(segs: &[&str]) -> String {
        format!("resolved-{}", segs.join("-"))
    }

    #[test]
    fn the_port_accepts_the_step_definitions_the_reference_ships() {
        use crate::workflow::actions::settings::{
            validate_steps_params, WORKFLOW_ACTION_TYPE_NAMES,
        };
        use std::collections::BTreeSet;

        let steps = reference_steps();
        let step_ids = steps
            .iter()
            .filter_map(|step| step.get("id").and_then(Value::as_str))
            .collect::<BTreeSet<_>>();

        let mut unknown_types = Vec::new();
        for step in &steps {
            match step.get("type").and_then(Value::as_str) {
                Some(name) if WORKFLOW_ACTION_TYPE_NAMES.contains(&name) => {}
                other => unknown_types.push(format!("{other:?}")),
            }
        }
        assert!(
            unknown_types.is_empty(),
            "the reference authors step types the port does not know: {unknown_types:?}"
        );

        let mut roots: BTreeSet<String> = BTreeSet::new();
        for step in &steps {
            for token in tokens_inside(step) {
                roots.insert(token.split('.').next().unwrap_or_default().to_string());
            }
        }
        let unbacked = roots
            .iter()
            .filter(|root| **root != TRIGGER_STEP_ID && !step_ids.contains(root.as_str()))
            .cloned()
            .collect::<Vec<_>>();
        assert!(
            unbacked.is_empty(),
            "a reference template root addresses no step of its own version: {unbacked:?}"
        );

        let issues = validate_steps_params(&Value::Array(steps.clone()));
        let shown = issues
            .iter()
            .take(5)
            .map(|issue| {
                format!(
                    "{}@{}: {}",
                    issue.code,
                    issue.step_id.clone().unwrap_or_default(),
                    issue.message
                )
            })
            .collect::<Vec<_>>()
            .join(" | ");
        assert!(
            issues.is_empty(),
            "the port rejects the reference's own authored definitions ({} issues): {shown}",
            issues.len()
        );
    }

    #[test]
    fn the_reference_shipped_templates_resolve_through_the_run_context_seam() {
        use crate::workflow::actions::exec::{resolve_step_input, run_context};
        use crate::workflow::runner::machine::RunMachine;
        use serde_json::Map;
        use std::collections::BTreeSet;

        let steps = reference_steps();
        let mut tokens = BTreeSet::new();
        for step in &steps {
            tokens.extend(tokens_inside(step));
        }
        assert!(
            tokens.len() > 5,
            "the reference definitions carry only {} template paths",
            tokens.len()
        );

        let mut infos = Map::new();
        for token in &tokens {
            let segs = token.split('.').collect::<Vec<_>>();
            let root = segs[0].to_string();
            let entry = infos
                .entry(root)
                .or_insert_with(|| json!({ "status": "success", "result": {} }));
            let mut node = entry
                .get_mut("result")
                .and_then(Value::as_object_mut)
                .expect("a step info carries a result object");
            for seg in &segs[1..segs.len() - 1] {
                node = node
                    .entry((*seg).to_string())
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .expect("an intermediate path segment is an object");
            }
            node.insert(
                (*segs.last().expect("a template path has a leaf")).to_string(),
                json!(planted(&segs)),
            );
        }

        let machine = RunMachine::new(
            "run-ref-definitions",
            "RUNNING",
            json!({ "steps": steps, "stepInfos": infos }),
        );
        let context = run_context(&machine);

        let roots = tokens
            .iter()
            .map(|token| token.split('.').next().unwrap_or_default())
            .collect::<BTreeSet<_>>();
        for root in &roots {
            assert!(
                context.get(*root).is_some(),
                "the run context does not key the reference's template root {root}, so the \
                 reference's own bare-uuid templates cannot resolve"
            );
        }

        let order = steps
            .iter()
            .filter_map(|step| step.get("id").and_then(Value::as_str))
            .collect::<Vec<_>>();
        let mut forward = Vec::new();
        for step in &steps {
            let Some(here) = step.get("id").and_then(Value::as_str) else {
                continue;
            };
            for token in tokens_inside(&step.get("settings").cloned().unwrap_or(Value::Null)) {
                let root = token.split('.').next().unwrap_or_default();
                if let Some(there) = order.iter().position(|id| *id == root) {
                    let index = order.iter().position(|id| *id == here).unwrap_or(0);
                    if there > index {
                        forward.push(format!("{here} -> {token}"));
                    }
                }
            }
        }
        assert!(
            forward.is_empty(),
            "the reference templates address a step that has not run yet, which the port's \
             context cannot carry: {forward:?}"
        );

        let mut checked = 0_usize;
        for token in &tokens {
            let segs = token.split('.').collect::<Vec<_>>();
            let answer = planted(&segs);
            let template = format!("{{{{{token}}}}}");

            assert_eq!(
                resolve_input(&json!(template), &context),
                Some(json!(answer)),
                "the reference path {token} does not resolve through the port's run context"
            );
            assert_eq!(
                resolve_input(&json!(format!("ref-{template}-end")), &context),
                Some(json!(format!("ref-{answer}-end"))),
                "the reference path {token} does not render inside surrounding text"
            );
            checked += 1;
        }
        assert_eq!(
            checked,
            tokens.len(),
            "a reference template was skipped by the resolution legs"
        );

        let mut inputs_checked = 0_usize;
        let mut leftovers = Vec::new();
        for step in &steps {
            let raw = step
                .get("settings")
                .and_then(|settings| settings.get("input"))
                .cloned()
                .unwrap_or(Value::Null);
            if tokens_inside(&raw).is_empty() {
                continue;
            }
            inputs_checked += 1;
            let unresolved = tokens_inside(&resolve_step_input(step, &context));
            if !unresolved.is_empty() {
                leftovers.push(format!(
                    "{}:{}",
                    step.get("id").and_then(Value::as_str).unwrap_or_default(),
                    unresolved.join(",")
                ));
            }
        }
        assert!(
            inputs_checked > 0,
            "no reference step carries a template inside settings.input, so the resolution legs \
             never reached a real step payload"
        );
        assert!(
            leftovers.is_empty(),
            "the port leaves an unresolved reference in the reference's own step input: {leftovers:?}"
        );

        assert_eq!(
            resolve_input(
                &json!("{{00000000-0000-0000-0000-000000000000.field}}"),
                &context
            ),
            None,
            "a step root that never produced a result must not resolve"
        );
    }

    /// The WF-17 leg was measured by executing both planes on one input matrix; these pins read that
    /// artifact so the agreement cannot rot into a source-read claim again.
    fn wf17_artifact(name: &str) -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/workflow/handlebars")
            .join(name);
        let text = std::fs::read_to_string(&path).unwrap_or_else(|error| {
            panic!(
                "{} must be tracked for the WF-17 pins: {error}",
                path.display()
            )
        });
        serde_json::from_str(&text)
            .unwrap_or_else(|error| panic!("{} is not valid JSON: {error}", path.display()))
    }

    /// One answer in the same shape the differ uses, so a Rust-side re-read cannot disagree with the
    /// published verdict: an absent `fallback` key is `null`, a throw is compared on the fact of it, and
    /// a field the artifact emits as a bare scalar (`replaced`, `isVariableReference`) is its own answer.
    fn wf17_answer(row: &Value, field: &str) -> Value {
        let Some(payload) = row.get(field) else {
            return json!({ "state": "absent" });
        };
        match payload.get("state").and_then(Value::as_str) {
            Some("error") => json!({ "state": "error" }),
            Some("json") => {
                let mut value = payload.get("value").cloned().unwrap_or(Value::Null);
                if let Some(object) = value.as_object_mut() {
                    if matches!(field, "parse" | "roundtrip" | "reparsed") {
                        object.entry("fallback").or_insert(Value::Null);
                    }
                }
                json!({ "state": "json", "value": value })
            }
            _ => payload.clone(),
        }
    }

    #[test]
    fn the_template_variable_family_still_agrees_with_the_reference_bundle() {
        let reference = wf17_artifact("template-family.ref-2026-12-06.json");
        let port = wf17_artifact("template-family.port-2026-12-06.json");
        let fields = [
            "parse",
            "format",
            "roundtrip",
            "replaced",
            "malformed",
            "matches",
            "isVariableReference",
        ];

        let mut compared = 0_usize;
        let mut differing = Vec::new();
        for side in ["templateRows", "formatRows"] {
            let fields = if side == "templateRows" {
                fields.as_slice()
            } else {
                ["formatted", "reparsed"].as_slice()
            };
            let port_rows = port[side]
                .as_array()
                .unwrap_or_else(|| panic!("the port artifact carries no {side} array"));
            for case in reference[side]
                .as_array()
                .unwrap_or_else(|| panic!("the reference artifact carries no {side} array"))
            {
                let id = case["id"].as_str().unwrap_or_default().to_string();
                let port_row = port_rows
                    .iter()
                    .find(|row| row.get("id").and_then(Value::as_str) == Some(id.as_str()))
                    .unwrap_or_else(|| panic!("{id} is missing from the port artifact"));
                for &field in fields {
                    compared += 1;
                    if wf17_answer(case, field) != wf17_answer(port_row, field) {
                        differing.push(format!("{id}.{field}"));
                    }
                }
            }
        }

        assert!(
            compared >= 350,
            "the template family must stay wide enough to prove the syntax, saw {compared} checks"
        );
        assert!(
            differing.is_empty(),
            "the port's template-variable handling diverged from the reference bundle at {differing:?}"
        );
        println!("WF17_TEMPLATE_CHECKS={compared} DIVERGENT=0");
    }

    #[test]
    fn the_step_filter_sweep_divergences_stay_inside_the_ledgered_mechanisms() {
        let verdict = wf17_artifact("template-family.verdict-2026-12-06.json");
        let allowed = [
            "nothing-resolves-to-null",
            "undefined-in-answer",
            "operand-accepted-by-port-only",
            "operand-supported-by-reference-only",
        ];

        let mechanisms = verdict["mechanisms"]
            .as_object()
            .expect("the verdict artifact names its mechanisms");
        for (name, bucket) in mechanisms {
            assert!(
                allowed.contains(&name.as_str()),
                "the sweep found an unledgered divergence family {name} ({bucket}), so a WF row is \
                 missing or the artifact was hand-edited"
            );
        }

        let groups = verdict["byGroup"]
            .as_object()
            .expect("the verdict artifact buckets its cases by group");
        for (group, bucket) in groups {
            if group.starts_with("template:") || group == "format" {
                assert_eq!(
                    bucket["divergent"].as_i64(),
                    Some(0),
                    "WF-23 claims the {group} group is measured equal, the artifact now reads {bucket}"
                );
            }
        }

        for type_name in ["TEXT", "ARRAY", "BOOLEAN"] {
            for row in verdict["divergences"]
                .as_array()
                .expect("the verdict artifact lists its divergences")
            {
                let id = row["id"].as_str().unwrap_or_default();
                if id
                    .strip_prefix("S-")
                    .is_some_and(|rest| rest.split('-').next() == Some(type_name))
                {
                    panic!(
                        "{id} diverged: WF-27 closes the operand contract for {type_name} on all 60 \
                         sweep legs, so a new divergence there is a regression, not a known family"
                    );
                }
            }
        }

        println!(
            "WF17_MECHANISMS={} DIVERGENT={}",
            mechanisms.len(),
            verdict["counts"]["divergent"].as_i64().unwrap_or(-1)
        );
    }

    #[test]
    fn the_relative_date_sweep_legs_are_measured_equal_on_both_planes() {
        let verdict = wf17_artifact("template-family.verdict-2026-12-06.json");
        let port = wf17_artifact("template-family.port-2026-12-06.json");
        let reference = wf17_artifact("template-family.ref-2026-12-06.json");
        let is_relative = |id: &str| id.starts_with("S-DATE_TIME-IS_RELATIVE-");

        let accepting = |artifact: &Value| -> usize {
            artifact["decisionRows"]
                .as_array()
                .expect("an oracle artifact carries its decisionRows")
                .iter()
                .filter(|row| is_relative(row["id"].as_str().unwrap_or_default()))
                .filter(|row| {
                    row["answer"]["state"].as_str() == Some("json")
                        && row["answer"]["value"].as_bool() == Some(true)
                })
                .count()
        };
        let port_accepting = accepting(&port);

        assert_eq!(
            port_accepting,
            accepting(&reference),
            "both planes must accept the same relative-date legs, so the fixture discriminates"
        );
        assert!(
            port_accepting > 0,
            "every relative leg answering false would agree by accident, not by parity"
        );

        let stamp = |artifact: &Value| {
            DateTime::parse_from_rfc3339(
                artifact["capturedAt"]
                    .as_str()
                    .expect("an oracle artifact stamps its capture"),
            )
            .expect("the capture stamp is rfc3339")
        };
        let apart = (stamp(&port) - stamp(&reference)).num_seconds().abs();
        assert!(
            apart < 900,
            "a relative window moves with the clock, so the two halves must come from one run: {apart}s apart"
        );

        let relative = verdict["cases"]
            .as_array()
            .expect("the verdict artifact lists its cases")
            .iter()
            .filter(|case| is_relative(case["id"].as_str().unwrap_or_default()))
            .collect::<Vec<_>>();
        let divergent = relative
            .iter()
            .filter(|case| !case["agree"].as_bool().unwrap_or(false))
            .count();

        assert!(
            relative.len() >= 24,
            "WF-26 rests on the reference's own relative-date spellings living in the tracked matrix, \
             which now holds {} such legs",
            relative.len()
        );
        println!(
            "WF26_RELATIVE_LEGS={} DIVERGENT={} ACCEPTING={} STAMP_GAP_S={}",
            relative.len(),
            divergent,
            port_accepting,
            apart
        );
        assert_eq!(
            divergent, 0,
            "WF-26 closed on the two-sided sweep, so a relative-date divergence is a regression"
        );
        assert_eq!(
            verdict["counts"]["divergent"].as_i64(),
            Some(0),
            "the step-filter sweep family is measured equal end to end, the artifact reads {:?}",
            verdict["counts"]
        );
    }

    fn relative_date_capture() -> Value {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../parity/workflow/ref-source/ref-relative-date-window.json"
        );
        let raw = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("relative-date capture at {path}: {error}"));

        serde_json::from_str(&raw).expect("the relative-date capture is json")
    }

    fn reference_instant(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap_or_else(|error| panic!("the reference instant {text}: {error}"))
            .with_timezone(&Utc)
    }

    #[test]
    fn the_relative_date_window_replays_the_reference_table() {
        let capture = relative_date_capture();
        let rows = capture
            .get("windowRows")
            .and_then(Value::as_array)
            .expect("the capture carries windowRows");

        assert_eq!(
            rows.len(),
            456,
            "the tracked window table holds 456 rows, so a shorter one means the capture was truncated"
        );

        let mut windows = 0usize;
        let mut refusals = 0usize;
        let mut wrong: Vec<String> = Vec::new();

        for row in rows {
            let id = row.get("id").and_then(Value::as_str).unwrap_or("?");
            let given = row
                .get("filter")
                .and_then(Value::as_object)
                .expect("a window row carries its filter object");
            let filter = RelativeDateFilter {
                direction: relative_direction(given.get("direction"))
                    .expect("the table only holds the three directions"),
                unit: relative_unit(given.get("unit"))
                    .expect("the table only holds the eight units"),
                amount: relative_amount(given.get("amount"))
                    .expect("the table only holds real amounts"),
                first_day_of_week: relative_first_day_of_week(given.get("firstDayOfTheWeek"))
                    .expect("the table only holds the three week anchors"),
            };
            let now = reference_instant(
                row.get("now")
                    .and_then(Value::as_str)
                    .expect("a window row has a now"),
            );
            let out = row
                .get("out")
                .and_then(Value::as_object)
                .expect("a window row carries its out");
            let port = relative_window(now, &filter);

            if let Some(message) = out.get("throw").and_then(Value::as_str) {
                refusals += 1;
                if port.is_some() {
                    wrong.push(format!(
                        "{id}: the reference throws \"{message}\", the port built a window"
                    ));
                }
                continue;
            }

            windows += 1;
            let Some((port_start, port_end)) = port else {
                wrong.push(format!(
                    "{id}: the reference window is {}..{}, the port has none",
                    out.get("start").and_then(Value::as_str).unwrap_or("?"),
                    out.get("end").and_then(Value::as_str).unwrap_or("?"),
                ));
                continue;
            };

            let want_start = reference_instant(
                out.get("start")
                    .and_then(Value::as_str)
                    .expect("a window start"),
            );
            let want_end = reference_instant(
                out.get("end")
                    .and_then(Value::as_str)
                    .expect("a window end"),
            );
            if want_start != port_start || want_end != port_end {
                let render = |value: DateTime<Utc>| {
                    value.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
                };
                wrong.push(format!(
                    "{id}: the reference window is {}..{}, the port's is {}..{}",
                    out.get("start").and_then(Value::as_str).unwrap_or("?"),
                    out.get("end").and_then(Value::as_str).unwrap_or("?"),
                    render(port_start),
                    render(port_end),
                ));
            }
        }

        println!(
            "RELATIVE_WINDOW rows={} windows={} refusals={} mismatched={}",
            rows.len(),
            windows,
            refusals,
            wrong.len()
        );
        assert!(
            windows > 0 && refusals > 0,
            "the table has to carry both a windowed and a refused leg or the verdict is vacuous"
        );
        assert!(
            wrong.is_empty(),
            "the port's relative-date windows diverge from the reference table in {} rows:{}",
            wrong.len(),
            wrong
                .iter()
                .take(12)
                .map(|entry| format!("\n  {entry}"))
                .collect::<String>()
        );
    }

    #[test]
    fn the_relative_date_parser_replays_the_reference_schema_rows() {
        let capture = relative_date_capture();
        let rows = capture
            .get("evaluatorRows")
            .and_then(Value::as_array)
            .expect("the capture carries evaluatorRows");

        assert_eq!(
            rows.len(),
            37,
            "the tracked schema table holds 37 rows, so a shorter one means the capture was truncated"
        );

        let mut accepted = 0usize;
        let mut rejected = 0usize;
        let mut wrong: Vec<String> = Vec::new();

        for row in rows {
            let input = row
                .get("input")
                .and_then(Value::as_str)
                .expect("a schema row carries its input text");
            let port = parse_relative_date_filter(input);
            let Some(reference) = row
                .get("parsed")
                .filter(|value| !value.is_null())
                .and_then(Value::as_object)
            else {
                rejected += 1;
                if port.is_some() {
                    wrong.push(format!(
                        "{input}: the reference refuses it, the port parsed it"
                    ));
                }
                continue;
            };

            accepted += 1;
            let Some(filter) = port else {
                wrong.push(format!(
                    "{input}: the reference parsed it, the port refused"
                ));
                continue;
            };

            let want_direction = reference
                .get("direction")
                .and_then(Value::as_str)
                .unwrap_or("?");
            let want_unit = reference.get("unit").and_then(Value::as_str).unwrap_or("?");
            if filter.direction != want_direction || filter.unit != want_unit {
                wrong.push(format!(
                    "{input}: the reference normalizes to {want_direction} {want_unit}, the port to {} {}",
                    filter.direction, filter.unit
                ));
            }

            match reference.get("amount") {
                None if filter.amount != RelativeAmount::Absent => wrong.push(format!(
                    "{input}: the reference leaves the amount out, the port holds {:?}",
                    filter.amount
                )),
                Some(Value::Null) if filter.amount != RelativeAmount::Nullish => {
                    wrong.push(format!(
                        "{input}: the reference keeps a json null amount, the port holds {:?}",
                        filter.amount
                    ))
                }
                Some(Value::Null) | None => {}
                Some(number) => {
                    let want = number.as_f64().unwrap_or(f64::NAN) as i64;
                    if filter.amount != RelativeAmount::Value(want) {
                        wrong.push(format!(
                            "{input}: the reference coerces the amount to {want}, the port holds {:?}",
                            filter.amount
                        ));
                    }
                }
            }

            let want_anchor = match reference.get("firstDayOfTheWeek").and_then(Value::as_str) {
                Some("SATURDAY") => 6,
                Some("SUNDAY") => 7,
                _ => 1,
            };
            if filter.first_day_of_week != want_anchor {
                wrong.push(format!(
                    "{input}: the reference week anchor is {want_anchor}, the port's is {}",
                    filter.first_day_of_week
                ));
            }

            // The boolean legs run on the live clock, but both dates sit a century outside every
            // window this table can build, so their answers hold for decades either way.
            for (key, date) in [
                ("answerFarPast", "2001-01-01T00:00:00Z"),
                ("answerDistantFuture", "2099-01-01T00:00:00Z"),
            ] {
                let want = row
                    .get(key)
                    .and_then(Value::as_bool)
                    .expect("a boolean leg");
                let got = evaluate_relative_date_filter(
                    reference_instant(date),
                    Some(&Value::String(input.to_string())),
                );
                if got != want {
                    wrong.push(format!(
                        "{input} against {date}: the reference says {want}, the port says {got}"
                    ));
                }
            }
        }

        println!(
            "RELATIVE_PARSE rows={} accepted={} rejected={} mismatched={}",
            rows.len(),
            accepted,
            rejected,
            wrong.len()
        );
        assert!(
            accepted > 0 && rejected > 0,
            "the schema table has to carry both an accepting and a refusing leg or the verdict is vacuous"
        );
        assert!(
            wrong.is_empty(),
            "the port's relative-date parsing diverges from the reference schema in {} rows:{}",
            wrong.len(),
            wrong
                .iter()
                .take(12)
                .map(|entry| format!("\n  {entry}"))
                .collect::<String>()
        );
    }
}
