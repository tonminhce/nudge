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
const MINUTES_IN_DAY: i64 = 1_440;
const MINUTES_IN_ALMOST_TWO_DAYS: i64 = 2_520;
const MINUTES_IN_MONTH: i64 = 43_200;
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
            _ => relative_distance_days(days_in_past, date, now),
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
    let milliseconds = (now - target).num_milliseconds();
    let distance = format_distance(
        milliseconds.abs(),
        target.date_naive(),
        now.date_naive(),
        true,
    );
    if milliseconds < 0 {
        format!("in {distance}")
    } else {
        format!("{distance} ago")
    }
}

fn relative_distance_in_zone(
    target: DateTime<Utc>,
    now: DateTime<Utc>,
    local_target: DateTime<Utc>,
    local_now: DateTime<Utc>,
) -> String {
    let milliseconds = (now - target).num_milliseconds();
    let days_in_past = (local_now.date_naive() - local_target.date_naive()).num_days();
    if days_in_past.abs() >= 1 && milliseconds.abs() >= MILLISECONDS_PER_DAY {
        return relative_distance_days(
            days_in_past,
            local_target.date_naive(),
            local_now.date_naive(),
        );
    }
    let distance = format_distance(
        milliseconds.abs(),
        local_target.date_naive(),
        local_now.date_naive(),
        false,
    );
    if milliseconds < 0 {
        format!("in {distance}")
    } else {
        format!("{distance} ago")
    }
}

fn relative_distance_days(days_in_past: i64, left: NaiveDate, right: NaiveDate) -> String {
    let distance = format_distance(
        days_in_past.abs() * MILLISECONDS_PER_DAY,
        left,
        right,
        false,
    );
    if days_in_past < 0 {
        format!("in {distance}")
    } else {
        format!("{distance} ago")
    }
}

fn whole_months_between(left: NaiveDate, right: NaiveDate) -> i64 {
    let (earlier, later) = if left <= right {
        (left, right)
    } else {
        (right, left)
    };
    let mut months = (later.year() as i64 - earlier.year() as i64) * 12
        + (later.month() as i64 - earlier.month() as i64);
    if (later.day() as i64) < (earlier.day() as i64) {
        months -= 1;
    }
    months.abs()
}

fn format_distance(
    milliseconds: i64,
    left: NaiveDate,
    right: NaiveDate,
    include_seconds: bool,
) -> String {
    let seconds = milliseconds / 1_000;
    let minutes = (seconds as f64 / 60.0).round() as i64;
    if minutes < 2 {
        if include_seconds {
            if seconds < 5 {
                return String::from("less than 5 seconds");
            }
            if seconds < 10 {
                return String::from("less than 10 seconds");
            }
            if seconds < 20 {
                return String::from("less than 20 seconds");
            }
            if seconds < 40 {
                return String::from("half a minute");
            }
            if seconds < 60 {
                return String::from("less than a minute");
            }
            return String::from("1 minute");
        }
        if minutes < 1 {
            return String::from("less than a minute");
        }
        return String::from("1 minute");
    }
    if minutes < 45 {
        return format!("{minutes} minutes");
    }
    if minutes < 90 {
        return String::from("about 1 hour");
    }
    if minutes < MINUTES_IN_DAY {
        return format!("about {} hours", (minutes as f64 / 60.0).round() as i64);
    }
    if minutes < MINUTES_IN_ALMOST_TWO_DAYS {
        return String::from("1 day");
    }
    if minutes < MINUTES_IN_MONTH {
        return format!(
            "{} days",
            (minutes as f64 / MINUTES_IN_DAY as f64).round() as i64
        );
    }
    if minutes < MINUTES_IN_MONTH * 2 {
        let months = (minutes as f64 / MINUTES_IN_MONTH as f64).round() as i64;
        if months < 2 {
            return String::from("about 1 month");
        }
        return format!("about {months} months");
    }
    if whole_months_between(left, right) < 12 {
        return format!(
            "{} months",
            (minutes as f64 / MINUTES_IN_MONTH as f64).round() as i64
        );
    }
    let months = whole_months_between(left, right);
    let years = months / 12;
    let rest = months % 12;
    if rest < 3 {
        if years < 2 {
            return String::from("about 1 year");
        }
        return format!("about {years} years");
    }
    if rest < 9 {
        if years < 2 {
            return String::from("over 1 year");
        }
        return format!("over {years} years");
    }
    let almost = years + 1;
    if almost < 2 {
        String::from("almost 1 year")
    } else {
        format!("almost {almost} years")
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

    fn instant(text: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(text)
            .unwrap_or_else(|error| panic!("test instant {text}: {error}"))
            .with_timezone(&Utc)
    }

    #[test]
    fn the_relative_label_takes_no_viewer_timezone() {
        let now = "2026-12-03T11:18:17.975Z";
        let cases = [
            ("2026-12-03T06:18:17.975Z", "about 5 hours ago"),
            ("2026-12-02T05:18:17.975Z", "1 day ago"),
            ("2026-12-01T17:18:17.975Z", "2 days ago"),
            ("2026-11-26T11:18:17.975Z", "7 days ago"),
            ("2026-11-03T11:18:17.975Z", "about 1 month ago"),
        ];
        for (target, label) in cases {
            assert_eq!(
                relative_distance(instant(target), instant(now)),
                label,
                "label band at {target}"
            );
        }
    }

    const REFERENCE_ZONES: [(&str, i64); 4] = [
        ("UTC", 0),
        ("Asia_Tokyo", 540),
        ("Asia_Saigon", 420),
        ("America_Los_Angeles", -480),
    ];

    fn band_rows(source: &str) -> Vec<Value> {
        serde_json::from_str::<Value>(source).expect("reference band table json")["rows"]
            .as_array()
            .expect("reference band table rows")
            .clone()
    }

    fn band_documents() -> Vec<(String, Value)> {
        let legacy = serde_json::from_str::<Value>(include_str!(
            "../../../parity/relative-tz/reference-band-table.json"
        ))
        .expect("legacy band table json");
        let extended = serde_json::from_str::<Value>(include_str!(
            "../../../parity/relative-tz/reference-band-table-extended.json"
        ))
        .expect("extended band table json");
        let edges = serde_json::from_str::<Value>(include_str!(
            "../../../parity/relative-tz/reference-band-table-edge-bases.json"
        ))
        .expect("edge band tables json");
        let mut documents = vec![
            (String::from("legacy"), legacy),
            (String::from("extended"), extended),
        ];
        for entry in edges["tables"].as_array().expect("edge tables") {
            let base = entry["baseIso"].as_str().expect("edge baseIso").to_string();
            documents.push((format!("edge-bases:{base}"), entry.clone()));
        }
        documents
    }

    fn band_dump(table: &str, row: &Value, now: DateTime<Utc>) -> Value {
        let (target, text) = row_target(row);
        let settings = relative_settings();
        let mut zones = serde_json::Map::new();
        for (zone, offset) in REFERENCE_ZONES.iter() {
            zones.insert(
                String::from(*zone),
                Value::String(format_date_time_at(
                    Some(&settings),
                    text,
                    now.timestamp_millis(),
                    &viewer(*offset),
                )),
            );
        }
        json!({
            "table": table,
            "offset": row["offset"],
            "targetIso": text,
            "nowIso": now.to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
            "label": relative_distance(target, now),
            "fieldByZone": Value::Object(zones),
        })
    }

    fn row_millis(row: &Value) -> i64 {
        row["offsetMillis"].as_i64().expect("offsetMillis")
    }

    fn row_target(row: &Value) -> (DateTime<Utc>, &str) {
        let text = row["targetIso"].as_str().expect("targetIso");
        (instant(text), text)
    }

    fn row_offset(row: &Value) -> String {
        row["offset"].as_str().unwrap_or("?").to_string()
    }

    #[test]
    fn the_relative_label_matches_every_moving_anchor_reference_band() {
        let rows = band_rows(include_str!(
            "../../../parity/relative-tz/reference-band-table.json"
        ));
        assert!(
            rows.len() >= 37,
            "reference band rows measured: {}",
            rows.len()
        );
        for row in rows {
            let (target, _) = row_target(&row);
            let expected = row["labelPath"].as_str().expect("labelPath");
            assert_eq!(
                relative_distance(target, target + Duration::milliseconds(row_millis(&row))),
                expected,
                "label band at {}",
                row_offset(&row)
            );
        }
    }

    #[test]
    fn the_relative_label_matches_every_fixed_base_reference_band() {
        let table = serde_json::from_str::<Value>(include_str!(
            "../../../parity/relative-tz/reference-band-table-extended.json"
        ))
        .expect("extended band table json");
        let base = instant(table["baseIso"].as_str().expect("baseIso"));
        let rows = table["rows"].as_array().expect("extended rows").clone();
        assert!(
            rows.len() >= 74,
            "extended band rows measured: {}",
            rows.len()
        );
        for row in rows {
            let (target, _) = row_target(&row);
            assert_eq!(
                relative_distance(target, base),
                row["labelPath"].as_str().expect("labelPath"),
                "extended label band at {}",
                row_offset(&row)
            );
        }
    }

    #[test]
    fn the_field_display_bands_follow_the_viewer_zone_without_seconds_tiers() {
        let table = serde_json::from_str::<Value>(include_str!(
            "../../../parity/relative-tz/reference-band-table-extended.json"
        ))
        .expect("extended band table json");
        let base = instant(table["baseIso"].as_str().expect("baseIso"));
        let rows = table["rows"].as_array().expect("extended rows").clone();
        let mut scored = 0_usize;
        for row in rows.iter() {
            let (target, text) = row_target(row);
            let field = &row["relativeFieldDateByZone"];
            if field.is_null() {
                continue;
            }
            scored += 1;
            for (zone, offset) in REFERENCE_ZONES.iter() {
                assert_eq!(
                    format_date_time_at(
                        Some(&relative_settings()),
                        text,
                        base.timestamp_millis(),
                        &viewer(*offset)
                    ),
                    field[*zone].as_str().expect("zone field label"),
                    "field band at {} in {zone}",
                    row_offset(row)
                );
            }
            assert!(
                target <= base,
                "field band fixture must be in the past at {}",
                row_offset(row)
            );
        }
        assert!(scored >= 74, "field band rows scored: {scored}");
        let sub_minute = rows
            .iter()
            .find(|row| row_millis(row) < 60_000)
            .expect("sub-minute fixture");
        assert_eq!(
            format_date_time_at(
                Some(&relative_settings()),
                sub_minute["targetIso"].as_str().expect("targetIso"),
                base.timestamp_millis(),
                &GridTimezone::Utc
            ),
            "less than a minute ago",
            "the field display path keeps no seconds tiers"
        );
    }

    #[test]
    #[ignore]
    fn dumps_the_port_band_table_for_the_census() {
        let mut rows = Vec::new();
        for (name, table) in band_documents() {
            let entries = table["rows"].as_array().expect("band table rows").clone();
            let base = if name == "legacy" {
                None
            } else {
                Some(instant(
                    table["baseIso"]
                        .as_str()
                        .unwrap_or_else(|| panic!("baseIso missing from band table {name}")),
                ))
            };
            for row in entries {
                let now = match base {
                    Some(base) => base,
                    None => row_target(&row).0 + Duration::milliseconds(row_millis(&row)),
                };
                rows.push(band_dump(&name, &row, now));
            }
        }
        println!(
            "BAND_DUMP {}",
            json!({
                "generatedBy": "cargo test -j 2 -p nudge-front-core dumps_the_port_band_table -- --ignored --nocapture",
                "portColumns": "relative_distance for label, format_date_time_at at fixed offsets UTC 0 / Asia_Tokyo 540 / Asia_Saigon 420 / America_Los_Angeles -480 for fieldByZone",
                "rows": rows,
            })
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
