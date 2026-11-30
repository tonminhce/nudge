use chrono::DateTime;
use chrono::Datelike;
use chrono::NaiveDate;
use chrono::NaiveDateTime;
use chrono::Timelike;
use chrono::Utc;
use serde_json::Value;

const MONTH_ABBREVIATIONS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const MILLISECONDS_PER_DAY: i64 = 86_400_000;

pub fn format_date_time(settings: Option<&Value>, value: &str, now_millis: i64) -> String {
    let Some(timestamp) = parse_timestamp(value) else {
        return value.to_string();
    };
    let now = DateTime::<Utc>::from_timestamp_millis(now_millis).unwrap_or(timestamp);
    if is_relative(settings) {
        return relative_distance(timestamp, now);
    }
    format!(
        "{} {}, {} {:02}:{:02}",
        MONTH_ABBREVIATIONS[(timestamp.month() - 1) as usize],
        timestamp.day(),
        timestamp.year(),
        timestamp.hour(),
        timestamp.minute()
    )
}

pub fn format_date(settings: Option<&Value>, value: &str, now_millis: i64) -> String {
    let Some(date) = parse_date(value) else {
        return value.to_string();
    };
    let now = DateTime::<Utc>::from_timestamp_millis(now_millis)
        .map(|now| now.date_naive())
        .unwrap_or_else(|| date);
    if is_relative(settings) {
        let days_in_past = (now - date).num_days();
        return match days_in_past {
            0 => String::from("Today"),
            1 => String::from("Yesterday"),
            -1 => String::from("Tomorrow"),
            _ => relative_distance_days(days_in_past),
        };
    }
    format!(
        "{} {}, {}",
        MONTH_ABBREVIATIONS[(date.month() - 1) as usize],
        date.day(),
        date.year()
    )
}

pub fn relative_distance(target: DateTime<Utc>, now: DateTime<Utc>) -> String {
    let days_in_past = (now.date_naive() - target.date_naive()).num_days();
    if days_in_past.abs() >= 1 {
        return relative_distance_days(days_in_past);
    }
    let milliseconds = (now - target).num_milliseconds();
    let distance = format_distance(milliseconds.abs());
    if milliseconds < 0 {
        format!("in {distance}")
    } else {
        format!("{distance} ago")
    }
}

fn relative_distance_days(days_in_past: i64) -> String {
    let distance = format_distance(days_in_past.abs() * MILLISECONDS_PER_DAY);
    if days_in_past < 0 {
        format!("in {distance}")
    } else {
        format!("{distance} ago")
    }
}

fn format_distance(milliseconds: i64) -> String {
    let minutes = (milliseconds as f64 / 60_000.0).round() as i64;
    if minutes < 1 {
        return String::from("less than a minute");
    }
    if minutes < 2 {
        return String::from("1 minute");
    }
    if minutes < 45 {
        return format!("{minutes} minutes");
    }
    if minutes < 90 {
        return String::from("about 1 hour");
    }
    let hours = (minutes as f64 / 60.0).round() as i64;
    if hours < 24 {
        return format!("about {hours} hours");
    }
    let days = (hours as f64 / 24.0).round() as i64;
    if days <= 1 {
        return String::from("1 day");
    }
    if days < 30 {
        return format!("{days} days");
    }
    if days < 365 {
        let months = (days as f64 / 30.0).round() as i64;
        return if months <= 1 {
            String::from("about 1 month")
        } else {
            format!("about {months} months")
        };
    }
    let years = (days as f64 / 365.0).round() as i64;
    if years <= 1 {
        String::from("about 1 year")
    } else {
        format!("about {years} years")
    }
}

fn is_relative(settings: Option<&Value>) -> bool {
    settings
        .and_then(|settings| settings.get("displayFormat"))
        .and_then(|display_format| display_format.as_str())
        == Some("RELATIVE")
}

fn parse_timestamp(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|timestamp| timestamp.with_timezone(&Utc))
        .or_else(|| {
            NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S")
                .ok()
                .map(|timestamp| timestamp.and_utc())
        })
}

fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn relative_settings() -> Value {
        json!({ "displayFormat": "RELATIVE" })
    }

    fn now_millis() -> i64 {
        DateTime::parse_from_rfc3339("2026-11-30T15:58:46.641Z")
            .expect("timestamp")
            .timestamp_millis()
    }

    #[test]
    fn formats_a_relative_date_time_like_the_reference_grid() {
        let value = "2026-11-28T15:58:46.641Z";
        let formatted = format_date_time(Some(&relative_settings()), value, now_millis());
        assert_eq!(formatted, "2 days ago");
    }

    #[test]
    fn formats_a_relative_date_time_below_one_day_with_the_exact_distance() {
        let value = "2026-11-30T15:53:46.641Z";
        let formatted = format_date_time(Some(&relative_settings()), value, now_millis());
        assert_eq!(formatted, "5 minutes ago");
    }

    #[test]
    fn formats_a_relative_date_time_below_one_minute() {
        let value = "2026-11-30T15:58:36.641Z";
        let formatted = format_date_time(Some(&relative_settings()), value, now_millis());
        assert_eq!(formatted, "less than a minute ago");
    }

    #[test]
    fn formats_a_relative_date_time_around_one_hour() {
        let value = "2026-11-30T14:58:46.641Z";
        let formatted = format_date_time(Some(&relative_settings()), value, now_millis());
        assert_eq!(formatted, "about 1 hour ago");
    }

    #[test]
    fn formats_a_relative_date_time_of_thirty_hours_as_one_day() {
        let value = "2026-11-29T09:58:46.641Z";
        let formatted = format_date_time(Some(&relative_settings()), value, now_millis());
        assert_eq!(formatted, "1 day ago");
    }

    #[test]
    fn formats_an_absolute_date_time_without_relative_settings() {
        let value = "2026-11-30T15:58:46.641Z";
        let formatted = format_date_time(None, value, now_millis());
        assert_eq!(formatted, "Nov 30, 2026 15:58");
    }

    #[test]
    fn formats_a_date_without_relative_settings() {
        let value = "2026-11-30";
        let formatted = format_date(None, value, now_millis());
        assert_eq!(formatted, "Nov 30, 2026");
    }

    #[test]
    fn formats_a_relative_date_as_today() {
        let value = "2026-11-30";
        let formatted = format_date(Some(&relative_settings()), value, now_millis());
        assert_eq!(formatted, "Today");
    }

    #[test]
    fn formats_a_relative_date_as_yesterday() {
        let value = "2026-11-29";
        let formatted = format_date(Some(&relative_settings()), value, now_millis());
        assert_eq!(formatted, "Yesterday");
    }

    #[test]
    fn keeps_an_unparsable_value_untouched() {
        let value = "not a date";
        assert_eq!(format_date_time(None, value, now_millis()), "not a date");
        assert_eq!(format_date(None, value, now_millis()), "not a date");
    }
}
