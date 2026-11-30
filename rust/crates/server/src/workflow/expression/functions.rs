use chrono::DateTime;
use chrono::Datelike;
use chrono::Duration;
use chrono::NaiveDate;
use chrono::Timelike;
use chrono::Utc;

use crate::metadata::flat::FieldMetadataType;

use super::fields::composite_type_emptiness_subfields;
use super::value::RuleValue;

pub const EXPRESSION_DATE_UNITS: &[&str] = &[
    "MINUTE", "HOUR", "DAY", "WEEK", "MONTH", "QUARTER", "YEAR",
];

pub const EXPRESSION_DATE_PARTS: &[&str] = &[
    "YEAR", "QUARTER", "MONTH", "WEEK", "DAY", "DAY_OF_WEEK", "HOUR", "MINUTE",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpressionDate {
    DateOnly(NaiveDate),
    DateTime(DateTime<Utc>),
}

impl ExpressionDate {
    pub fn is_date_only(&self) -> bool {
        matches!(self, Self::DateOnly(_))
    }

    pub fn to_utc(&self) -> DateTime<Utc> {
        match self {
            Self::DateOnly(date) => date
                .and_hms_opt(0, 0, 0)
                .expect("a midnight is a valid time")
                .and_utc(),
            Self::DateTime(date_time) => *date_time,
        }
    }

    pub fn is_in_supported_range(&self) -> bool {
        let year = self.to_utc().year();
        (1..=9999).contains(&year)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionError {
    pub message: String,
    pub code: &'static str,
}

impl FunctionError {
    fn new(message: impl Into<String>, code: &'static str) -> Self {
        Self {
            message: message.into(),
            code,
        }
    }
}

fn is_date_without_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

pub fn parse_expression_date(value: &RuleValue) -> Option<ExpressionDate> {
    let RuleValue::String(text) = value else {
        return None;
    };

    if is_date_without_time(text) {
        return NaiveDate::parse_from_str(text.as_str(), "%Y-%m-%d")
            .ok()
            .map(ExpressionDate::DateOnly);
    }

    DateTime::parse_from_rfc3339(text.as_str())
        .ok()
        .map(|date_time| ExpressionDate::DateTime(date_time.with_timezone(&Utc)))
}

pub fn format_expression_date(date: &ExpressionDate) -> String {
    match date {
        ExpressionDate::DateOnly(value) => value.format("%Y-%m-%d").to_string(),
        ExpressionDate::DateTime(value) => value.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(),
    }
}

fn truncate_toward_zero(value: f64) -> f64 {
    value.trunc() + 0.0
}

fn add_unit(date_time: DateTime<Utc>, unit: &str, amount: i64) -> Option<DateTime<Utc>> {
    Some(match unit {
        "MINUTE" => date_time.checked_add_signed(Duration::minutes(amount))?,
        "HOUR" => date_time.checked_add_signed(Duration::hours(amount))?,
        "DAY" => date_time.checked_add_signed(Duration::days(amount))?,
        "WEEK" => date_time.checked_add_signed(Duration::weeks(amount))?,
        "MONTH" => add_months(date_time, amount)?,
        "QUARTER" => add_months(date_time, amount.checked_mul(3)?)?,
        "YEAR" => add_months(date_time, amount.checked_mul(12)?)?,
        _ => return None,
    })
}

fn add_months(date_time: DateTime<Utc>, amount: i64) -> Option<DateTime<Utc>> {
    let total_months = date_time.year() as i64 * 12 + (date_time.month0() as i64) + amount;
    let year = total_months.div_euclid(12);
    let month = total_months.rem_euclid(12) as u32 + 1;

    if !(1..=9999).contains(&year) {
        return None;
    }

    let day = date_time.day();
    let mut candidate = NaiveDate::from_ymd_opt(year as i32, month, 1)?;
    let last_day = days_in_month(year as i32, month);
    candidate += Duration::days(day.min(last_day) as i64 - 1);

    candidate
        .and_hms_opt(
            date_time.hour(),
            date_time.minute(),
            date_time.second(),
        )
        .map(|value| value.and_utc())
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };

    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("a month start is a valid date");
    let next = NaiveDate::from_ymd_opt(next_year, next_month, 1).expect("a month start is a valid date");

    (next - first).num_days() as u32
}

fn period_start(date_time: DateTime<Utc>, unit: &str) -> Option<DateTime<Utc>> {
    let date = date_time.date_naive();
    let start = match unit {
        "MINUTE" => date.and_hms_opt(date_time.hour(), date_time.minute(), 0)?,
        "HOUR" => date.and_hms_opt(date_time.hour(), 0, 0)?,
        "DAY" => date.and_hms_opt(0, 0, 0)?,
        "WEEK" => {
            let iso_day = date.weekday().number_from_monday() as i64;
            let offset = (iso_day - 1).rem_euclid(7);
            (date - Duration::days(offset)).and_hms_opt(0, 0, 0)?
        }
        "MONTH" => NaiveDate::from_ymd_opt(date.year(), date.month(), 1)?.and_hms_opt(0, 0, 0)?,
        "QUARTER" => {
            let first_month = (date.month() - 1) / 3 * 3 + 1;
            NaiveDate::from_ymd_opt(date.year(), first_month, 1)?.and_hms_opt(0, 0, 0)?
        }
        "YEAR" => NaiveDate::from_ymd_opt(date.year(), 1, 1)?.and_hms_opt(0, 0, 0)?,
        _ => return None,
    };

    Some(start.and_utc())
}

fn next_period_start(date_time: DateTime<Utc>, unit: &str) -> Option<DateTime<Utc>> {
    let start = period_start(date_time, unit)?;
    add_unit(start, unit, 1)
}

fn count_calendar_months(from: NaiveDate, to: NaiveDate) -> i64 {
    let months = (to.year() as i64 - from.year() as i64) * 12 + (to.month() as i64 - from.month() as i64);

    if months > 0 && to.day() < from.day() {
        return months - 1;
    }
    if months < 0 && to.day() > from.day() {
        return months + 1;
    }
    months
}

fn assert_date_unit(unit: &RuleValue) -> Result<String, FunctionError> {
    let unit = unit.as_str().unwrap_or_default();

    if EXPRESSION_DATE_UNITS.contains(&unit) {
        return Ok(unit.to_string());
    }

    Err(FunctionError::new(
        format!(
            "\"{unit}\" is not a date unit: use 'MINUTE', 'HOUR', 'DAY', 'WEEK', 'MONTH', 'QUARTER' or 'YEAR'"
        ),
        "INVALID_DATE_UNIT",
    ))
}

fn assert_date_part(part: &RuleValue) -> Result<String, FunctionError> {
    let part = part.as_str().unwrap_or_default();

    if EXPRESSION_DATE_PARTS.contains(&part) {
        return Ok(part.to_string());
    }

    Err(FunctionError::new(
        format!(
            "\"{part}\" is not a date part: use 'YEAR', 'QUARTER', 'MONTH', 'WEEK', 'DAY', 'DAY_OF_WEEK', 'HOUR' or 'MINUTE'"
        ),
        "INVALID_DATE_PART",
    ))
}

pub fn is_validation_rule_value_empty(value: &RuleValue) -> bool {
    match value {
        RuleValue::Undefined | RuleValue::Null => return true,
        RuleValue::String(text) => return text.is_empty(),
        RuleValue::Array(values) => return values.is_empty(),
        RuleValue::Placeholder(_) => return true,
        RuleValue::Object {
            fields,
            composite_type,
        } => {
            if *composite_type == Some(FieldMetadataType::RichText) {
                return !fields
                    .get("markdown")
                    .and_then(RuleValue::as_str)
                    .is_some_and(|markdown| !markdown.trim().is_empty());
            }

            let subfield_values = match composite_type
                .as_ref()
                .and_then(composite_type_emptiness_subfields)
            {
                Some(names) => names
                    .iter()
                    .map(|name| {
                        fields
                            .get(*name)
                            .cloned()
                            .unwrap_or(RuleValue::Undefined)
                    })
                    .collect::<Vec<_>>(),
                None => fields.values().cloned().collect::<Vec<_>>(),
            };

            return subfield_values
                .iter()
                .all(is_validation_rule_value_empty);
        }
        _ => {}
    }

    false
}

pub fn compute_expression_date_difference(
    from: &RuleValue,
    to: &RuleValue,
    unit: &RuleValue,
) -> Result<RuleValue, FunctionError> {
    let unit = assert_date_unit(unit)?;

    let (Some(start), Some(end)) = (parse_expression_date(from), parse_expression_date(to)) else {
        return Ok(RuleValue::Null);
    };

    let start = start.to_utc();
    let end = end.to_utc();

    let value = match unit.as_str() {
        "MINUTE" => truncate_toward_zero(
            (end.timestamp_millis() - start.timestamp_millis()) as f64 / 60_000.0,
        ),
        "HOUR" => truncate_toward_zero(
            (end.timestamp_millis() - start.timestamp_millis()) as f64 / 3_600_000.0,
        ),
        "DAY" => {
            let days = (end.date_naive() - start.date_naive()).num_days();
            days as f64
        }
        "WEEK" => {
            let days = (end.date_naive() - start.date_naive()).num_days();
            truncate_toward_zero(days as f64 / 7.0)
        }
        "MONTH" => truncate_toward_zero(
            count_calendar_months(start.date_naive(), end.date_naive()) as f64,
        ),
        "QUARTER" => truncate_toward_zero(
            count_calendar_months(start.date_naive(), end.date_naive()) as f64 / 3.0,
        ),
        "YEAR" => truncate_toward_zero(
            count_calendar_months(start.date_naive(), end.date_naive()) as f64 / 12.0,
        ),
        _ => return Ok(RuleValue::Null),
    };

    Ok(RuleValue::Number(value))
}

pub fn add_to_expression_date(
    value: &RuleValue,
    amount: &RuleValue,
    unit: &RuleValue,
) -> Result<RuleValue, FunctionError> {
    let unit = assert_date_unit(unit)?;

    let Some(expression_date) = parse_expression_date(value) else {
        return Ok(RuleValue::Null);
    };

    if !expression_date.is_in_supported_range() {
        return Ok(RuleValue::Null);
    }

    let Some(amount) = amount.as_f64() else {
        return Ok(RuleValue::Null);
    };

    if !amount.is_finite() {
        return Ok(RuleValue::Null);
    }

    let amount = truncate_toward_zero(amount) as i64;
    let start = expression_date.to_utc();

    let Some(result) = add_unit(start, unit.as_str(), amount) else {
        return Ok(RuleValue::Null);
    };

    let result = if expression_date.is_date_only() && unit != "MINUTE" && unit != "HOUR" {
        ExpressionDate::DateOnly(result.date_naive())
    } else {
        ExpressionDate::DateTime(result)
    };

    if !result.is_in_supported_range() {
        return Ok(RuleValue::Null);
    }

    Ok(RuleValue::String(format_expression_date(&result)))
}

pub fn truncate_expression_date(
    value: &RuleValue,
    unit: &RuleValue,
) -> Result<RuleValue, FunctionError> {
    let unit = assert_date_unit(unit)?;

    let Some(expression_date) = parse_expression_date(value) else {
        return Ok(RuleValue::Null);
    };

    let Some(start) = period_start(expression_date.to_utc(), unit.as_str()) else {
        return Ok(RuleValue::Null);
    };

    let result = if expression_date.is_date_only() {
        ExpressionDate::DateOnly(start.date_naive())
    } else {
        ExpressionDate::DateTime(start)
    };

    Ok(RuleValue::String(format_expression_date(&result)))
}

pub fn get_expression_date_part(
    value: &RuleValue,
    part: &RuleValue,
) -> Result<RuleValue, FunctionError> {
    let part = assert_date_part(part)?;

    let Some(expression_date) = parse_expression_date(value) else {
        return Ok(RuleValue::Null);
    };

    let date_time = expression_date.to_utc();

    let number = match part.as_str() {
        "YEAR" => date_time.year() as f64,
        "QUARTER" => ((date_time.month() - 1) / 3 + 1) as f64,
        "MONTH" => date_time.month() as f64,
        "WEEK" => date_time.iso_week().week() as f64,
        "DAY" => date_time.day() as f64,
        "DAY_OF_WEEK" => date_time.weekday().number_from_monday() as f64,
        "HOUR" => date_time.hour() as f64,
        "MINUTE" => date_time.minute() as f64,
        _ => return Ok(RuleValue::Null),
    };

    Ok(RuleValue::Number(number))
}

pub fn is_validation_rule_date_in_relative_range(
    value: &RuleValue,
    direction: &RuleValue,
    amount: &RuleValue,
    unit: &RuleValue,
    now: DateTime<Utc>,
) -> bool {
    let Some(text) = value.as_str() else {
        return false;
    };

    let direction_text = direction.as_str().unwrap_or_default();
    if direction_text != "THIS" && amount.as_f64().is_none() {
        return false;
    }

    let Some(unit_text) = unit.as_str() else {
        return false;
    };

    if !EXPRESSION_DATE_UNITS.contains(&unit_text) {
        return false;
    }

    let instant = DateTime::parse_from_rfc3339(text)
        .ok()
        .map(|date_time| date_time.with_timezone(&Utc))
        .or_else(|| {
            NaiveDate::parse_from_str(text, "%Y-%m-%d")
                .ok()
                .and_then(|date| date.and_hms_opt(0, 0, 0))
                .map(|date_time| date_time.and_utc())
        });

    let Some(instant) = instant else {
        return false;
    };

    let (start, end) = match direction_text {
        "THIS" => {
            let Some(start) = period_start(now, unit_text) else {
                return false;
            };
            let Some(end) = next_period_start(now, unit_text) else {
                return false;
            };
            (start, end)
        }
        "NEXT" => {
            let Some(start) = next_period_start(now, unit_text) else {
                return false;
            };
            let Some(end) = add_unit(start, unit_text, amount.as_f64().unwrap_or(0.0) as i64) else {
                return false;
            };
            (start, end)
        }
        "PAST" => {
            let Some(start_of_period) = period_start(now, unit_text) else {
                return false;
            };
            let Some(start) = add_unit(
                start_of_period,
                unit_text,
                -(amount.as_f64().unwrap_or(0.0) as i64),
            ) else {
                return false;
            };
            (start, start_of_period)
        }
        _ => return false,
    };

    instant >= start && instant < end
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(value: &str) -> RuleValue {
        RuleValue::String(value.to_string())
    }

    #[test]
    fn a_date_only_string_parses_as_a_plain_date() {
        let parsed = parse_expression_date(&string("2026-01-15")).expect("the date parses");
        assert_eq!(parsed, ExpressionDate::DateOnly(NaiveDate::from_ymd_opt(2026, 1, 15).unwrap()));
        assert_eq!(format_expression_date(&parsed), "2026-01-15");
    }

    #[test]
    fn an_instant_parses_and_formats_with_three_fraction_digits() {
        let parsed =
            parse_expression_date(&string("2026-01-15T10:20:30.123Z")).expect("the date parses");
        assert_eq!(
            format_expression_date(&parsed),
            "2026-01-15T10:20:30.123Z"
        );
    }

    #[test]
    fn the_difference_counts_whole_calendar_months() {
        let value = compute_expression_date_difference(
            &string("2026-01-15"),
            &string("2026-03-14"),
            &string("MONTH"),
        )
        .expect("the unit is valid");
        assert_eq!(value, RuleValue::Number(1.0));
    }

    #[test]
    fn adding_a_month_keeps_the_calendar() {
        let value = add_to_expression_date(
            &string("2026-01-31"),
            &RuleValue::Number(1.0),
            &string("MONTH"),
        )
        .expect("the unit is valid");
        assert_eq!(value, RuleValue::String(String::from("2026-02-28")));
    }

    #[test]
    fn truncating_a_quarter_starts_at_its_first_month() {
        let value = truncate_expression_date(&string("2026-05-15T10:20:30.000Z"), &string("QUARTER"))
            .expect("the unit is valid");
        assert_eq!(value, RuleValue::String(String::from("2026-04-01T00:00:00.000Z")));
    }

    #[test]
    fn the_week_part_is_the_iso_week_number() {
        let value = get_expression_date_part(&string("2026-01-15"), &string("WEEK"))
            .expect("the part is valid");
        assert_eq!(value, RuleValue::Number(3.0));
    }

    #[test]
    fn an_unknown_unit_is_refused_with_the_upstream_message() {
        let error = compute_expression_date_difference(
            &string("2026-01-15"),
            &string("2026-03-14"),
            &string("FORTNIGHT"),
        )
        .expect_err("the unit is invalid");
        assert_eq!(error.code, "INVALID_DATE_UNIT");
    }
}
