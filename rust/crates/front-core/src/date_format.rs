use chrono::DateTime;
use chrono::Datelike;
use chrono::Duration;
use chrono::NaiveDate;
use chrono::NaiveDateTime;
use chrono::Timelike;
use chrono::Utc;
use serde_json::Value;

const MONTH_ABBREVIATIONS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const MINUTES_IN_DAY: i64 = 1440;
const MINUTES_IN_ALMOST_TWO_DAYS: i64 = 2520;
const MINUTES_IN_MONTH: i64 = 43200;
const RELATIVE_THRESHOLD_SECONDS: i64 = 30;

pub fn local_offset_minutes() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        let now = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(js_sys::Date::now()));
        -now.get_timezone_offset() as i64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        0
    }
}

pub fn format_date_time(settings: Option<&Value>, value: &str, now_millis: i64) -> String {
    format_date_time_at(settings, value, now_millis, local_offset_minutes())
}

pub fn format_date(settings: Option<&Value>, value: &str, now_millis: i64) -> String {
    format_date_at(settings, value, now_millis, local_offset_minutes())
}

pub fn format_date_time_at(
    settings: Option<&Value>,
    value: &str,
    now_millis: i64,
    offset_minutes: i64,
) -> String {
    let Some(timestamp) = parse_timestamp(value) else {
        return value.to_string();
    };
    let Some(now) = DateTime::<Utc>::from_timestamp_millis(now_millis) else {
        return value.to_string();
    };
    if is_relative(settings) {
        return relative_distance(local(timestamp, offset_minutes), local(now, offset_minutes));
    }
    beautify_exact_date_time_at(local(timestamp, offset_minutes), local(now, offset_minutes))
}

pub fn format_date_at(
    settings: Option<&Value>,
    value: &str,
    now_millis: i64,
    offset_minutes: i64,
) -> String {
    let Some(date) = parse_date(value) else {
        return value.to_string();
    };
    let Some(now) = DateTime::<Utc>::from_timestamp_millis(now_millis) else {
        return value.to_string();
    };
    let today = local(now, offset_minutes).date_naive();
    if is_relative(settings) {
        return relative_date_distance(date, today);
    }
    beautify_exact_date_at(date, today)
}

fn beautify_exact_date_time_at(timestamp: DateTime<Utc>, now: DateTime<Utc>) -> String {
    if timestamp.date_naive() == now.date_naive() {
        return format!("{:02}:{:02}", timestamp.hour(), timestamp.minute());
    }
    format!(
        "{} {}, {} · {:02}:{:02}",
        MONTH_ABBREVIATIONS[(timestamp.month() - 1) as usize],
        timestamp.day(),
        timestamp.year(),
        timestamp.hour(),
        timestamp.minute()
    )
}

fn beautify_exact_date_at(date: NaiveDate, now: NaiveDate) -> String {
    if date == now {
        return String::from("Today");
    }
    format!(
        "{} {}, {}",
        MONTH_ABBREVIATIONS[(date.month() - 1) as usize],
        date.day(),
        date.year()
    )
}

pub fn beautify_past_date_relative_to_now(value: &str, now_millis: i64) -> String {
    let Some(timestamp) = parse_timestamp(value) else {
        return value.to_string();
    };
    let Some(now) = DateTime::<Utc>::from_timestamp_millis(now_millis) else {
        return value.to_string();
    };
    if (now - timestamp).num_seconds().abs() < RELATIVE_THRESHOLD_SECONDS {
        return String::from("now");
    }
    format_distance(timestamp, now, true)
}

fn relative_distance(target: DateTime<Utc>, now: DateTime<Utc>) -> String {
    if (now - target).num_days().abs() < 1 {
        return format_distance(target, now, false);
    }
    format_distance(start_of_day(target), start_of_day(now), false)
}

fn relative_date_distance(date: NaiveDate, now: NaiveDate) -> String {
    match (date - now).num_days() {
        0 => String::from("Today"),
        -1 => String::from("Yesterday"),
        1 => String::from("Tomorrow"),
        _ => format_distance(start_of_date(date), start_of_date(now), false),
    }
}

fn format_distance(later: DateTime<Utc>, earlier: DateTime<Utc>, include_seconds: bool) -> String {
    let comparison = later.cmp(&earlier);
    let (chrono_later, chrono_earlier) = if comparison.is_gt() {
        (later, earlier)
    } else {
        (earlier, later)
    };
    let seconds = (chrono_later - chrono_earlier).num_seconds();
    let minutes = round(seconds as f64 / 60.0);
    let months = difference_in_months(chrono_earlier, chrono_later);
    let distance = if minutes < 2 {
        if include_seconds {
            if seconds < 5 {
                Distance::LessThanXSeconds(5)
            } else if seconds < 10 {
                Distance::LessThanXSeconds(10)
            } else if seconds < 20 {
                Distance::LessThanXSeconds(20)
            } else if seconds < 40 {
                Distance::HalfAMinute
            } else if seconds < 60 {
                Distance::LessThanXMinutes(1)
            } else {
                Distance::XMinutes(1)
            }
        } else if minutes == 0 {
            Distance::LessThanXMinutes(1)
        } else {
            Distance::XMinutes(minutes)
        }
    } else if minutes < 45 {
        Distance::XMinutes(minutes)
    } else if minutes < 90 {
        Distance::AboutXHours(1)
    } else if minutes < MINUTES_IN_DAY {
        Distance::AboutXHours(round(minutes as f64 / 60.0))
    } else if minutes < MINUTES_IN_ALMOST_TWO_DAYS {
        Distance::XDays(1)
    } else if minutes < MINUTES_IN_MONTH {
        Distance::XDays(round(minutes as f64 / MINUTES_IN_DAY as f64))
    } else if minutes < MINUTES_IN_MONTH * 2 {
        Distance::AboutXMonths(round(minutes as f64 / MINUTES_IN_MONTH as f64))
    } else if months < 12 {
        Distance::XMonths(round(minutes as f64 / MINUTES_IN_MONTH as f64))
    } else {
        let months_since_start_of_year = months % 12;
        let years = months / 12;
        if months_since_start_of_year < 3 {
            Distance::AboutXYears(years)
        } else if months_since_start_of_year < 9 {
            Distance::OverXYears(years)
        } else {
            Distance::AlmostXYears(years + 1)
        }
    };
    let text = distance.text();
    if comparison.is_gt() {
        format!("in {text}")
    } else {
        format!("{text} ago")
    }
}

enum Distance {
    LessThanXSeconds(i64),
    HalfAMinute,
    LessThanXMinutes(i64),
    XMinutes(i64),
    AboutXHours(i64),
    XDays(i64),
    AboutXMonths(i64),
    XMonths(i64),
    AboutXYears(i64),
    OverXYears(i64),
    AlmostXYears(i64),
}

impl Distance {
    fn text(&self) -> String {
        match self {
            Distance::LessThanXSeconds(count) => qualified("less than", "second", *count),
            Distance::HalfAMinute => String::from("half a minute"),
            Distance::LessThanXMinutes(count) => qualified("less than", "minute", *count),
            Distance::XMinutes(count) => count_units("minute", *count),
            Distance::AboutXHours(count) => qualified("about", "hour", *count),
            Distance::XDays(count) => count_units("day", *count),
            Distance::AboutXMonths(count) => qualified("about", "month", *count),
            Distance::XMonths(count) => count_units("month", *count),
            Distance::AboutXYears(count) => qualified("about", "year", *count),
            Distance::OverXYears(count) => qualified("over", "year", *count),
            Distance::AlmostXYears(count) => qualified("almost", "year", *count),
        }
    }
}

fn count_units(unit: &str, count: i64) -> String {
    if count == 1 {
        format!("1 {unit}")
    } else {
        format!("{count} {unit}s")
    }
}

fn qualified(prefix: &str, unit: &str, count: i64) -> String {
    if count == 1 {
        format!("{prefix} 1 {unit}")
    } else {
        format!("{prefix} {count} {unit}s")
    }
}

fn difference_in_months(earlier: DateTime<Utc>, later: DateTime<Utc>) -> i64 {
    let mut months = (later.year() as i64 - earlier.year() as i64) * 12 + later.month() as i64
        - earlier.month() as i64;
    if later.day() < earlier.day() {
        months -= 1;
    }
    months
}

fn round(value: f64) -> i64 {
    value.round() as i64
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

fn local(timestamp: DateTime<Utc>, offset_minutes: i64) -> DateTime<Utc> {
    timestamp + Duration::minutes(offset_minutes)
}

fn start_of_day(timestamp: DateTime<Utc>) -> DateTime<Utc> {
    start_of_date(timestamp.date_naive())
}

fn start_of_date(date: NaiveDate) -> DateTime<Utc> {
    date.and_hms_opt(0, 0, 0).unwrap_or_default().and_utc()
}

#[cfg(test)]
mod tests {
    use super::beautify_past_date_relative_to_now;
    use super::format_date;
    use super::format_date_at;
    use super::format_date_time;
    use super::format_date_time_at;
    use super::format_distance;
    use super::is_relative;
    use super::parse_timestamp;
    use chrono::DateTime;
    use chrono::Utc;
    use serde_json::json;

    const RELATIVE: &str = "RELATIVE";
    const HO_CHI_MINH: i64 = 420;

    fn stamp(text: &str) -> i64 {
        DateTime::parse_from_rfc3339(text)
            .unwrap_or_else(|error| panic!("test timestamp {text}: {error}"))
            .with_timezone(&Utc)
            .timestamp_millis()
    }

    fn settings(display_format: &str) -> serde_json::Value {
        json!({ "displayFormat": display_format })
    }

    fn relative(value: &str, now_millis: i64, offset_minutes: i64) -> String {
        format_date_time_at(Some(&settings(RELATIVE)), value, now_millis, offset_minutes)
    }

    fn distance(value: &str, now_millis: i64) -> String {
        beautify_past_date_relative_to_now(value, now_millis)
    }

    fn instant(text: &str) -> DateTime<Utc> {
        parse_timestamp(text).unwrap_or_else(|| panic!("test timestamp {text}"))
    }

    #[test]
    fn a_today_timestamp_renders_only_the_clock_time() {
        assert_eq!(
            format_date_time_at(
                None,
                "2026-11-30T15:58:00Z",
                stamp("2026-11-30T15:59:00Z"),
                0
            ),
            "15:58"
        );
    }

    #[test]
    fn an_earlier_day_renders_the_date_and_the_clock_time() {
        assert_eq!(
            format_date_time_at(
                None,
                "2026-11-28T15:08:00Z",
                stamp("2026-11-30T15:58:00Z"),
                0
            ),
            "Nov 28, 2026 · 15:08"
        );
    }

    #[test]
    fn the_clock_time_follows_the_local_timezone() {
        let now = stamp("2026-11-30T15:58:00Z");
        assert_eq!(
            format_date_time_at(None, "2026-11-30T15:58:00Z", now, HO_CHI_MINH),
            "22:58"
        );
        assert_eq!(
            format_date_time_at(
                None,
                "2026-11-30T22:10:00Z",
                stamp("2026-11-30T22:30:00Z"),
                -420
            ),
            "15:10"
        );
    }

    #[test]
    fn the_local_timezone_moves_a_timestamp_onto_the_next_day() {
        assert_eq!(
            format_date_time_at(
                None,
                "2026-12-31T22:10:00Z",
                stamp("2027-01-01T05:00:00Z"),
                HO_CHI_MINH
            ),
            "05:10"
        );
        assert_eq!(
            format_date_time_at(
                None,
                "2026-12-31T22:10:00Z",
                stamp("2027-01-01T05:00:00Z"),
                0
            ),
            "Dec 31, 2026 · 22:10"
        );
    }

    #[test]
    fn a_date_without_a_time_never_shifts_with_the_timezone() {
        let now = stamp("2026-11-30T15:58:00Z");
        assert_eq!(format_date_at(None, "2026-11-28", now, 0), "Nov 28, 2026");
        assert_eq!(
            format_date_at(None, "2026-11-28", now, HO_CHI_MINH),
            "Nov 28, 2026"
        );
    }

    #[test]
    fn a_today_date_renders_the_literal_today() {
        assert_eq!(
            format_date_at(None, "2026-11-30", stamp("2026-11-30T15:58:00Z"), 0),
            "Today"
        );
        assert_eq!(
            format_date_at(
                None,
                "2026-11-30",
                stamp("2026-11-29T18:00:00Z"),
                HO_CHI_MINH
            ),
            "Today"
        );
    }

    #[test]
    fn a_recent_timestamp_renders_the_literal_now() {
        let now = stamp("2026-11-30T16:00:00Z");
        assert_eq!(distance("2026-11-30T15:59:56Z", now), "now");
        assert_eq!(distance("2026-11-30T15:59:35Z", now), "now");
    }

    #[test]
    fn the_second_tiers_follow_the_date_fns_thresholds() {
        let now = instant("2026-11-30T16:00:00Z");
        assert_eq!(
            format_distance(instant("2026-11-30T15:59:56Z"), now, true),
            "less than 5 seconds ago"
        );
        assert_eq!(
            format_distance(instant("2026-11-30T15:59:52Z"), now, true),
            "less than 10 seconds ago"
        );
        assert_eq!(
            format_distance(instant("2026-11-30T15:59:42Z"), now, true),
            "less than 20 seconds ago"
        );
        assert_eq!(
            format_distance(instant("2026-11-30T15:59:25Z"), now, true),
            "half a minute ago"
        );
        assert_eq!(
            format_distance(instant("2026-11-30T15:59:20Z"), now, true),
            "less than 1 minute ago"
        );
        assert_eq!(
            format_distance(instant("2026-11-30T15:59:00Z"), now, true),
            "1 minute ago"
        );
    }

    #[test]
    fn the_minute_and_hour_tiers_follow_the_date_fns_thresholds() {
        let now = stamp("2026-11-30T16:00:00Z");
        assert_eq!(distance("2026-11-30T15:16:00Z", now), "44 minutes ago");
        assert_eq!(distance("2026-11-30T15:15:00Z", now), "about 1 hour ago");
        assert_eq!(distance("2026-11-30T14:35:00Z", now), "about 1 hour ago");
        assert_eq!(distance("2026-11-30T05:00:00Z", now), "about 11 hours ago");
    }

    #[test]
    fn the_day_month_and_year_tiers_follow_the_date_fns_thresholds() {
        let now = stamp("2026-11-30T16:00:00Z");
        assert_eq!(distance("2026-11-29T14:00:00Z", now), "1 day ago");
        assert_eq!(distance("2026-11-28T16:44:12.635072Z", now), "2 days ago");
        assert_eq!(distance("2026-11-15T16:00:00Z", now), "15 days ago");
        assert_eq!(distance("2026-10-20T16:00:00Z", now), "about 1 month ago");
        assert_eq!(distance("2026-09-25T16:00:00Z", now), "2 months ago");
        assert_eq!(distance("2025-11-15T16:00:00Z", now), "about 1 year ago");
        assert_eq!(distance("2025-06-15T16:00:00Z", now), "over 1 year ago");
        assert_eq!(distance("2025-02-15T16:00:00Z", now), "almost 2 years ago");
    }

    #[test]
    fn the_relative_grid_path_truncates_to_the_local_start_of_day() {
        let now = stamp("2026-11-30T17:20:38.544Z");
        let created = "2026-11-28T16:44:12.635072Z";
        assert_eq!(relative(created, now, 0), "2 days ago");
        assert_eq!(relative(created, now, HO_CHI_MINH), "3 days ago");
    }

    #[test]
    fn a_relative_distance_within_one_day_uses_the_elapsed_time() {
        assert_eq!(
            relative("2026-11-29T20:00:00Z", stamp("2026-11-30T16:00:00Z"), 0),
            "about 20 hours ago"
        );
        assert_eq!(
            relative("2026-11-30T15:59:00Z", stamp("2026-11-30T16:00:00Z"), 0),
            "1 minute ago"
        );
        assert_eq!(
            relative("2026-11-30T15:59:45Z", stamp("2026-11-30T16:00:00Z"), 0),
            "less than 1 minute ago"
        );
    }

    #[test]
    fn the_relative_date_column_names_the_calendar_days() {
        let now = stamp("2026-11-30T16:00:00Z");
        assert_eq!(
            format_date(Some(&settings(RELATIVE)), "2026-11-30", now),
            "Today"
        );
        assert_eq!(
            format_date_at(Some(&settings(RELATIVE)), "2026-11-29", now, 0),
            "Yesterday"
        );
        assert_eq!(
            format_date_at(Some(&settings(RELATIVE)), "2026-12-01", now, 0),
            "Tomorrow"
        );
        assert_eq!(
            format_date_at(Some(&settings(RELATIVE)), "2026-11-15", now, 0),
            "15 days ago"
        );
    }

    #[test]
    fn the_display_format_selects_between_the_exact_and_relative_forms() {
        let now = stamp("2026-11-30T16:00:00Z");
        let created = "2026-11-28T16:44:12.635072Z";
        assert_eq!(
            format_date_time(Some(&settings(RELATIVE)), created, now),
            relative(created, now, 0)
        );
        assert_eq!(
            format_date_time(Some(&settings("FULL_DATE")), created, now),
            "Nov 28, 2026 · 16:44"
        );
        assert_eq!(format_date_time(None, created, now), "Nov 28, 2026 · 16:44");
    }

    #[test]
    fn only_the_relative_display_format_is_relative() {
        assert!(is_relative(Some(&settings(RELATIVE))));
        assert!(!is_relative(Some(&settings("FULL_DATE"))));
        assert!(!is_relative(Some(&json!({ "mode": "ADVANCED" }))));
        assert!(!is_relative(None));
    }

    #[test]
    fn an_unparsable_value_passes_through_unchanged() {
        let now = stamp("2026-11-30T16:00:00Z");
        assert_eq!(
            format_date_time(Some(&settings(RELATIVE)), "not-a-date", now),
            "not-a-date"
        );
        assert_eq!(format_date(None, "not-a-date", now), "not-a-date");
    }
}
