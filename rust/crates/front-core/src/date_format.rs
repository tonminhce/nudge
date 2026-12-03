use chrono::DateTime;
use chrono::Datelike;
use chrono::Duration;
use chrono::NaiveDate;
use chrono::NaiveDateTime;
use chrono::Timelike;
use chrono::Utc;
use serde_json::Value;
use std::cell::RefCell;

const MONTH_ABBREVIATIONS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

const MILLISECONDS_PER_DAY: i64 = 86_400_000;
const SYSTEM_TIMEZONE: &str = "system";

#[cfg(target_arch = "wasm32")]
mod browser {
    use std::cell::RefCell;

    use wasm_bindgen::prelude::*;

    thread_local! {
        static FORMAT_CACHE: RefCell<Option<(String, js_sys::Object)>> =
            const { RefCell::new(None) };
        static DETECTED_ZONE: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
    }

    fn intl_date_time_format(pairs: &[(&str, &str)]) -> Option<js_sys::Object> {
        let namespace = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("Intl")).ok()?;
        let constructor = js_sys::Reflect::get(&namespace, &JsValue::from_str("DateTimeFormat"))
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()?;
        let argv = js_sys::Array::new();
        if !pairs.is_empty() {
            let options = js_sys::Object::new();
            for (key, value) in pairs {
                let _ = js_sys::Reflect::set(
                    &options,
                    &JsValue::from_str(key),
                    &JsValue::from_str(value),
                );
            }
            argv.push(&options.into());
        }
        js_sys::Reflect::construct(&constructor, &argv)
            .ok()?
            .dyn_into::<js_sys::Object>()
            .ok()
    }

    fn part_text(parts: &js_sys::Array, kind: &str) -> Option<String> {
        for part in parts.iter() {
            let part_type = js_sys::Reflect::get(&part, &JsValue::from_str("type"))
                .ok()?
                .as_string()?;
            if part_type == kind {
                return js_sys::Reflect::get(&part, &JsValue::from_str("value"))
                    .ok()?
                    .as_string();
            }
        }
        None
    }

    fn format_to_parts(formatter: &js_sys::Object, millis: i64) -> Option<js_sys::Array> {
        let method = js_sys::Reflect::get(formatter, &JsValue::from_str("formatToParts"))
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()?;
        let instant = js_sys::Date::new(&JsValue::from_f64(millis as f64));
        method
            .call1(formatter, &instant)
            .ok()?
            .dyn_into::<js_sys::Array>()
            .ok()
    }

    fn cached_formatter(zone: &str) -> Option<js_sys::Object> {
        FORMAT_CACHE.with(|cache| {
            let mut cache = cache.borrow_mut();
            if let Some((cached_zone, formatter)) = cache.as_ref() {
                if cached_zone == zone {
                    return Some(formatter.clone());
                }
            }
            let formatter =
                intl_date_time_format(&[("timeZone", zone), ("timeZoneName", "longOffset")])?;
            *cache = Some((zone.to_string(), formatter.clone()));
            Some(formatter)
        })
    }

    pub fn timezone_offset(zone: &str, millis: i64) -> Option<i64> {
        let formatter = cached_formatter(zone)?;
        let parts = format_to_parts(&formatter, millis)?;
        let label = part_text(&parts, "timeZoneName")?;
        super::gmt_offset_minutes(&label)
    }

    pub fn detected_timezone() -> Option<String> {
        DETECTED_ZONE.with(|cache| {
            let resolved = cache.borrow().clone();
            if let Some(resolved) = resolved {
                return resolved;
            }
            let detected = resolve_detected_timezone();
            *cache.borrow_mut() = Some(detected.clone());
            detected
        })
    }

    fn resolve_detected_timezone() -> Option<String> {
        let formatter = intl_date_time_format(&[])?;
        let method = js_sys::Reflect::get(&formatter, &JsValue::from_str("resolvedOptions"))
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()?;
        let options = method.call0(&formatter).ok()?;
        js_sys::Reflect::get(&options, &JsValue::from_str("timeZone"))
            .ok()?
            .as_string()
    }

    pub fn offset_minutes() -> i64 {
        let now = js_sys::Date::new(&JsValue::from_f64(js_sys::Date::now()));
        -(now.get_timezone_offset() as i64)
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod browser {
    pub fn timezone_offset(_zone: &str, _millis: i64) -> Option<i64> {
        None
    }

    pub fn detected_timezone() -> Option<String> {
        None
    }

    pub fn offset_minutes() -> i64 {
        0
    }
}

thread_local! {
    static USER_TIMEZONE: RefCell<Option<String>> = const { RefCell::new(None) };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GridTimezone {
    Utc,
    OffsetMinutes(i64),
    Iana(String),
}

impl GridTimezone {
    pub fn viewer() -> Self {
        if let Some(zone) = user_timezone() {
            return Self::Iana(zone);
        }
        browser::detected_timezone()
            .map(Self::Iana)
            .unwrap_or_else(|| Self::OffsetMinutes(browser::offset_minutes()))
    }

    pub fn offset_minutes(&self, millis: i64) -> i64 {
        match self {
            Self::Utc => 0,
            Self::OffsetMinutes(offset) => *offset,
            Self::Iana(zone) => {
                browser::timezone_offset(zone, millis).unwrap_or_else(browser::offset_minutes)
            }
        }
    }

    fn wall_clock(&self, timestamp: DateTime<Utc>) -> DateTime<Utc> {
        timestamp + Duration::minutes(self.offset_minutes(timestamp.timestamp_millis()))
    }
}

pub fn set_user_timezone(timezone: Option<&str>) {
    let normalized = timezone
        .map(str::trim)
        .filter(|zone| !zone.is_empty() && *zone != SYSTEM_TIMEZONE)
        .map(String::from);
    USER_TIMEZONE.with(|cell| cell.replace(normalized));
}

pub fn user_timezone() -> Option<String> {
    USER_TIMEZONE.with(|cell| cell.borrow().clone())
}

pub fn format_date_time(settings: Option<&Value>, value: &str, now_millis: i64) -> String {
    format_date_time_at(settings, value, now_millis, &GridTimezone::viewer())
}

pub fn format_date_time_at(
    settings: Option<&Value>,
    value: &str,
    now_millis: i64,
    timezone: &GridTimezone,
) -> String {
    let Some(timestamp) = parse_timestamp(value) else {
        return value.to_string();
    };
    let now = DateTime::<Utc>::from_timestamp_millis(now_millis).unwrap_or(timestamp);
    let local_target = timezone.wall_clock(timestamp);
    let local_now = timezone.wall_clock(now);
    if is_relative(settings) {
        return relative_distance_in_zone(timestamp, now, local_target, local_now);
    }
    format!(
        "{} {}, {} {:02}:{:02}",
        MONTH_ABBREVIATIONS[(local_target.month() - 1) as usize],
        local_target.day(),
        local_target.year(),
        local_target.hour(),
        local_target.minute()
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

pub fn relative_distance(
    target: DateTime<Utc>,
    now: DateTime<Utc>,
    timezone: &GridTimezone,
) -> String {
    let local_target = timezone.wall_clock(target);
    let local_now = timezone.wall_clock(now);
    relative_distance_in_zone(target, now, local_target, local_now)
}

fn relative_distance_in_zone(
    target: DateTime<Utc>,
    now: DateTime<Utc>,
    local_target: DateTime<Utc>,
    local_now: DateTime<Utc>,
) -> String {
    let days_in_past = (local_now.date_naive() - local_target.date_naive()).num_days();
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

pub fn gmt_offset_minutes(label: &str) -> Option<i64> {
    let rest = label.strip_prefix("GMT")?;
    if rest.is_empty() {
        return Some(0);
    }
    let (sign, digits) = rest.split_at(1);
    let sign = match sign {
        "+" => 1,
        "-" => -1,
        _ => return None,
    };
    let mut parts = digits.split(':');
    let hours: i64 = parts.next()?.parse().ok()?;
    let minutes: i64 = match parts.next() {
        Some(value) => value.parse().ok()?,
        None => 0,
    };
    if hours > 14 || minutes > 59 {
        return None;
    }
    Some(sign * (hours * 60 + minutes))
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

    fn viewer(offset_minutes: i64) -> GridTimezone {
        GridTimezone::OffsetMinutes(offset_minutes)
    }

    fn stamp(text: &str) -> i64 {
        DateTime::parse_from_rfc3339(text)
            .unwrap_or_else(|error| panic!("test timestamp {text}: {error}"))
            .timestamp_millis()
    }

    fn instant(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap_or_else(|error| panic!("test instant {text}: {error}"))
            .with_timezone(&Utc)
    }

    #[test]
    fn the_clock_time_follows_the_viewer_timezone() {
        let value = "2026-11-30T15:58:46.641Z";
        let now = stamp("2026-11-30T15:58:46.641Z");
        assert_eq!(
            format_date_time_at(None, value, now, &viewer(420)),
            "Nov 30, 2026 22:58"
        );
        assert_eq!(
            format_date_time_at(None, value, now, &viewer(-300)),
            "Nov 30, 2026 10:58"
        );
        assert_eq!(
            format_date_time_at(None, value, now, &GridTimezone::Utc),
            "Nov 30, 2026 15:58"
        );
    }

    #[test]
    fn the_viewer_timezone_moves_a_timestamp_onto_the_next_day() {
        let value = "2026-11-30T20:00:00Z";
        let now = stamp("2026-11-30T21:00:00Z");
        assert_eq!(
            format_date_time_at(None, value, now, &GridTimezone::Utc),
            "Nov 30, 2026 20:00"
        );
        assert_eq!(
            format_date_time_at(None, value, now, &viewer(420)),
            "Dec 1, 2026 03:00"
        );
        assert_eq!(
            format_date_time_at(None, value, now, &viewer(-300)),
            "Nov 30, 2026 15:00"
        );
    }

    #[test]
    fn the_viewer_timezone_moves_the_relative_day_boundary() {
        let value = "2026-11-28T16:44:12.635Z";
        let now = stamp("2026-11-30T17:30:00Z");
        assert_eq!(
            format_date_time_at(Some(&relative_settings()), value, now, &GridTimezone::Utc),
            "2 days ago"
        );
        assert_eq!(
            format_date_time_at(Some(&relative_settings()), value, now, &viewer(420)),
            "3 days ago"
        );
    }

    #[test]
    fn an_east_viewer_timezone_shortens_the_relative_distance_day_bucket() {
        let target = instant("2026-11-28T22:00:00Z");
        let now = instant("2026-11-30T16:00:00Z");
        assert_eq!(
            relative_distance(target, now, &GridTimezone::Utc),
            "2 days ago"
        );
        assert_eq!(relative_distance(target, now, &viewer(420)), "1 day ago");
        assert_eq!(relative_distance(target, now, &viewer(-300)), "2 days ago");
    }

    #[test]
    fn a_west_viewer_timezone_lengthens_the_relative_distance_day_bucket() {
        let target = instant("2026-11-28T02:00:00Z");
        let now = instant("2026-11-30T06:00:00Z");
        assert_eq!(
            relative_distance(target, now, &GridTimezone::Utc),
            "2 days ago"
        );
        assert_eq!(relative_distance(target, now, &viewer(-300)), "3 days ago");
        assert_eq!(relative_distance(target, now, &viewer(420)), "2 days ago");
    }

    #[test]
    fn a_viewer_timezone_keeps_a_sub_day_relative_distance_in_hours() {
        let target = instant("2026-11-29T20:00:00Z");
        let now = instant("2026-11-30T01:00:00Z");
        assert_eq!(
            relative_distance(target, now, &GridTimezone::Utc),
            "1 day ago"
        );
        assert_eq!(
            relative_distance(target, now, &viewer(420)),
            "about 5 hours ago"
        );
        assert_eq!(
            relative_distance(target, now, &viewer(-300)),
            "about 5 hours ago"
        );
    }

    #[test]
    fn a_date_cell_never_moves_with_the_viewer_timezone() {
        let now = stamp("2026-11-30T20:00:00Z");
        assert_eq!(format_date(None, "2026-11-30", now), "Nov 30, 2026");
        assert_eq!(
            format_date(Some(&relative_settings()), "2026-11-30", now),
            "Today"
        );
        assert_eq!(
            format_date_time_at(None, "2026-11-30T20:00:00Z", now, &viewer(420)),
            "Dec 1, 2026 03:00"
        );
    }

    #[test]
    fn offset_labels_parse_to_minutes() {
        assert_eq!(gmt_offset_minutes("GMT"), Some(0));
        assert_eq!(gmt_offset_minutes("GMT+07:00"), Some(420));
        assert_eq!(gmt_offset_minutes("GMT+05:30"), Some(330));
        assert_eq!(gmt_offset_minutes("GMT-05:30"), Some(-330));
        assert_eq!(gmt_offset_minutes("GMT+0530"), None);
        assert_eq!(gmt_offset_minutes("GMT Standard Time"), None);
        assert_eq!(gmt_offset_minutes("UTC"), None);
    }

    #[test]
    fn the_user_timezone_wins_over_the_browser() {
        set_user_timezone(Some("Asia/Tokyo"));
        assert_eq!(user_timezone().as_deref(), Some("Asia/Tokyo"));
        assert_eq!(
            GridTimezone::viewer(),
            GridTimezone::Iana(String::from("Asia/Tokyo"))
        );
        set_user_timezone(Some("system"));
        assert_eq!(user_timezone(), None);
        assert_ne!(
            GridTimezone::viewer(),
            GridTimezone::Iana(String::from("Asia/Tokyo"))
        );
        set_user_timezone(Some("  "));
        assert_eq!(user_timezone(), None);
        set_user_timezone(Some(" America/New_York "));
        assert_eq!(user_timezone().as_deref(), Some("America/New_York"));
        set_user_timezone(None);
        assert_eq!(user_timezone(), None);
    }
}
