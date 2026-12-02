use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use axum::body::Body;
use axum::http::header::ACCEPT_RANGES;
use axum::http::header::CACHE_CONTROL;
use axum::http::header::CONTENT_LENGTH;
use axum::http::header::CONTENT_RANGE;
use axum::http::header::CONTENT_TYPE;
use axum::http::header::ETAG;
use axum::http::header::IF_MODIFIED_SINCE;
use axum::http::header::IF_NONE_MATCH;
use axum::http::header::IF_RANGE;
use axum::http::header::LAST_MODIFIED;
use axum::http::header::RANGE;
use axum::http::HeaderMap;
use axum::http::HeaderName;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::Response;
use axum::http::StatusCode;

use crate::routes::json_framing::streamed_without_length;

const CDN_CACHE_CONTROL: HeaderName = HeaderName::from_static("cdn-cache-control");
const CLOUDFLARE_CDN_CACHE_CONTROL: HeaderName =
    HeaderName::from_static("cloudflare-cdn-cache-control");
const X_CONTENT_TYPE_OPTIONS: HeaderName = HeaderName::from_static("x-content-type-options");
const X_FRAME_OPTIONS: HeaderName = HeaderName::from_static("x-frame-options");
const PERMISSIONS_POLICY: HeaderName = HeaderName::from_static("permissions-policy");
const CONTENT_SECURITY_POLICY: HeaderName = HeaderName::from_static("content-security-policy");

const ASSET_CACHE_CONTROL: &str = "public, max-age=0";
const RANGE_REFUSAL: &str = "\"Range Not Satisfiable\"";
const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

enum Plan {
    Whole,
    Part { start: u64, end: u64 },
    Unsatisfiable,
}

pub async fn serve(path: &str, method: &Method, headers: &HeaderMap) -> Option<Response<Body>> {
    serve_from(&frontend_directory(), path, method, headers).await
}

async fn serve_from(
    directory: &Path,
    path: &str,
    method: &Method,
    headers: &HeaderMap,
) -> Option<Response<Body>> {
    let relative = safe_frontend_path(path)?;
    let candidate = directory.join(&relative);
    let shell = !candidate.is_file();
    let file = if shell {
        directory.join("index.html")
    } else {
        candidate
    };
    let metadata = tokio::fs::metadata(&file).await.ok()?;
    let length = metadata.len();
    let modified = metadata
        .modified()
        .ok()
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_millis() as u64)?;
    let content_type = frontend_content_type(&file);
    let head = method == Method::HEAD;
    if shell {
        let bytes = tokio::fs::read(&file).await.ok()?;
        let mut response = Response::new(if head {
            streamed_without_length(Body::empty())
        } else {
            Body::from(bytes)
        });
        set_shell_headers(response.headers_mut(), content_type, length, !head);
        return Some(response);
    }
    let etag = static_etag(length, modified);
    let last_modified = http_date(modified);
    if answers_not_modified(headers, &etag, modified) {
        let mut response = Response::new(Body::empty());
        *response.status_mut() = StatusCode::NOT_MODIFIED;
        set_asset_validators(response.headers_mut(), &etag, &last_modified);
        return Some(response);
    }
    match range_plan(headers, length, &etag) {
        Plan::Whole => {
            let handle = tokio::fs::File::open(&file).await.ok()?;
            let mut response = Response::new(if head {
                Body::empty()
            } else {
                Body::from_stream(tokio_util::io::ReaderStream::new(handle))
            });
            let response_headers = response.headers_mut();
            response_headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
            response_headers.insert(CONTENT_LENGTH, HeaderValue::from(length));
            set_asset_validators(response_headers, &etag, &last_modified);
            Some(response)
        }
        Plan::Part { start, end } => {
            let bytes = tokio::fs::read(&file).await.ok()?;
            let slice = bytes[start as usize..=end as usize].to_vec();
            let size = slice.len() as u64;
            let mut response = Response::new(if head {
                Body::empty()
            } else {
                Body::from(slice)
            });
            *response.status_mut() = StatusCode::PARTIAL_CONTENT;
            let response_headers = response.headers_mut();
            response_headers.insert(
                CONTENT_RANGE,
                HeaderValue::from_str(&format!("bytes {start}-{end}/{length}")).ok()?,
            );
            response_headers.insert(CONTENT_LENGTH, HeaderValue::from(size));
            set_asset_leg(response_headers, content_type, &etag, &last_modified);
            Some(response)
        }
        Plan::Unsatisfiable => {
            let mut response = Response::new(if head {
                Body::empty()
            } else {
                Body::from(RANGE_REFUSAL)
            });
            *response.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
            let response_headers = response.headers_mut();
            response_headers.insert(
                CONTENT_RANGE,
                HeaderValue::from_str(&format!("bytes */{length}")).ok()?,
            );
            response_headers.insert(
                CONTENT_LENGTH,
                HeaderValue::from(RANGE_REFUSAL.len() as u64),
            );
            set_asset_leg(response_headers, content_type, &etag, &last_modified);
            Some(response)
        }
    }
}

fn frontend_directory() -> PathBuf {
    std::env::var("NUDGE_FRONTEND_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("crates/front-app/dist"))
}

fn set_asset_leg(
    headers: &mut HeaderMap,
    content_type: &'static str,
    etag: &str,
    last_modified: &str,
) {
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    set_asset_validators(headers, etag, last_modified);
}

fn set_asset_validators(headers: &mut HeaderMap, etag: &str, last_modified: &str) {
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(ASSET_CACHE_CONTROL));
    headers.insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if let Ok(value) = HeaderValue::from_str(last_modified) {
        headers.insert(LAST_MODIFIED, value);
    }
    if let Ok(value) = HeaderValue::from_str(etag) {
        headers.insert(ETAG, value);
    }
}

fn set_shell_headers(
    headers: &mut HeaderMap,
    content_type: &'static str,
    length: u64,
    declare_length: bool,
) {
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(CDN_CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        CLOUDFLARE_CDN_CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static("SAMEORIGIN"));
    headers.insert(
        PERMISSIONS_POLICY,
        HeaderValue::from_static("microphone=(self), camera=(self)"),
    );
    headers.insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(
            "frame-ancestors 'self'; object-src 'none'; base-uri 'self'; manifest-src 'self'",
        ),
    );
    if declare_length {
        headers.insert(CONTENT_LENGTH, HeaderValue::from(length));
    }
}

fn static_etag(length: u64, modified: u64) -> String {
    format!("W/\"{length:x}-{modified:x}\"")
}

fn answers_not_modified(headers: &HeaderMap, etag: &str, modified: u64) -> bool {
    if let Some(value) = headers.get(IF_NONE_MATCH) {
        let text = value.to_str().unwrap_or_default();
        return text.trim() == "*"
            || text
                .split(',')
                .any(|entry| entity_tag(entry.trim()) == entity_tag(etag));
    }
    if let Some(value) = headers.get(IF_MODIFIED_SINCE) {
        if let Some(since) = parse_http_date(value.to_str().unwrap_or_default()) {
            return modified <= since;
        }
    }
    false
}

fn entity_tag(value: &str) -> &str {
    value.strip_prefix("W/").unwrap_or(value).trim_matches('"')
}

fn range_plan(headers: &HeaderMap, length: u64, etag: &str) -> Plan {
    let Some(value) = headers.get(RANGE) else {
        return Plan::Whole;
    };
    if let Some(if_range) = headers.get(IF_RANGE) {
        if entity_tag(if_range.to_str().unwrap_or_default()) != entity_tag(etag) {
            return Plan::Whole;
        }
    }
    let Some(spec) = value
        .to_str()
        .ok()
        .and_then(|text| text.strip_prefix("bytes="))
    else {
        return Plan::Whole;
    };
    if spec.is_empty() || spec.contains(',') {
        return Plan::Whole;
    }
    if length == 0 {
        return Plan::Unsatisfiable;
    }
    let (first, last) = spec.split_once('-').unwrap_or((spec, ""));
    let first = first.trim();
    let last = last.trim();
    if first.is_empty() {
        let Ok(count) = last.parse::<u64>() else {
            return Plan::Whole;
        };
        if count == 0 {
            return Plan::Unsatisfiable;
        }
        return Plan::Part {
            start: length.saturating_sub(count),
            end: length - 1,
        };
    }
    let Ok(start) = first.parse::<u64>() else {
        return Plan::Whole;
    };
    if start >= length {
        return Plan::Unsatisfiable;
    }
    let end = if last.is_empty() {
        length - 1
    } else {
        let Ok(declared) = last.parse::<u64>() else {
            return Plan::Whole;
        };
        declared.min(length - 1)
    };
    if start > end {
        return Plan::Unsatisfiable;
    }
    Plan::Part { start, end }
}

pub fn safe_frontend_path(path: &str) -> Option<PathBuf> {
    let relative = Path::new(path.trim_start_matches('/'));
    if relative
        .components()
        .any(|component| matches!(component, Component::ParentDir | Component::RootDir))
    {
        return None;
    }
    Some(relative.to_path_buf())
}

pub fn frontend_content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("json") => "application/json",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn http_date(milliseconds: u64) -> String {
    let seconds = (milliseconds / 1_000) as i64;
    let days = seconds.div_euclid(86_400);
    let clock = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{}, {day:02} {} {year:04} {:02}:{:02}:{:02} GMT",
        WEEKDAYS[(days.rem_euclid(7) + 4).rem_euclid(7) as usize],
        MONTHS[(month - 1) as usize],
        clock / 3_600,
        (clock % 3_600) / 60,
        clock % 60,
    )
}

fn parse_http_date(value: &str) -> Option<u64> {
    let fields: Vec<&str> = value.split_whitespace().collect();
    if fields.len() < 5 {
        return None;
    }
    let day: i64 = fields[1].parse().ok()?;
    let month = MONTHS
        .iter()
        .position(|name| name.eq_ignore_ascii_case(fields[2]))? as i64
        + 1;
    let year: i64 = fields[3].parse().ok()?;
    let clock: Vec<&str> = fields[4].split(':').collect();
    if clock.len() != 3 {
        return None;
    }
    let hours: i64 = clock[0].parse().ok()?;
    let minutes: i64 = clock[1].parse().ok()?;
    let seconds: i64 = clock[2].parse().ok()?;
    Some(
        (days_from_civil(year, month, day) * 86_400 + hours * 3_600 + minutes * 60 + seconds)
            as u64
            * 1_000,
    )
}

fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = (year - era * 400) as u64;
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp as u64 + 2) / 5 + day as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn header_map(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in pairs {
            headers.insert(
                HeaderName::from_lowercase(name.to_lowercase().as_bytes()).expect("header name"),
                HeaderValue::from_str(value).expect("header value"),
            );
        }
        headers
    }

    fn served(path: &str, method: Method, headers: &HeaderMap, directory: &Path) -> Response<Body> {
        tokio::runtime::Runtime::new()
            .expect("runtime")
            .block_on(serve_from(directory, path, &method, headers))
            .expect("a frontend answer")
    }

    fn value(response: &Response<Body>, name: HeaderName) -> String {
        response
            .headers()
            .get(name)
            .map(|value| value.to_str().expect("readable header").to_owned())
            .unwrap_or_default()
    }

    fn body_of(response: Response<Body>) -> Vec<u8> {
        tokio::runtime::Runtime::new()
            .expect("runtime")
            .block_on(axum::body::to_bytes(response.into_body(), 4_096))
            .expect("readable body")
            .to_vec()
    }

    struct Fixture {
        directory: PathBuf,
        asset: PathBuf,
    }

    fn fixture() -> Fixture {
        let directory = std::env::temp_dir().join(format!("nudge-assets-{}", uuid::Uuid::new_v4()));
        let assets = directory.join("assets");
        fs::create_dir_all(&assets).expect("fixture directory");
        fs::write(directory.join("index.html"), b"<!doctype html><shell/>").expect("shell written");
        let asset = assets.join("app.js");
        fs::write(&asset, b"0123456789").expect("asset written");
        Fixture { directory, asset }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.directory);
        }
    }

    #[test]
    fn frontend_paths_reject_parent_traversal() {
        assert!(safe_frontend_path("/../Cargo.toml").is_none());
        assert!(safe_frontend_path("/assets/../../Cargo.toml").is_none());
        assert_eq!(
            safe_frontend_path("/assets/app.js"),
            Some(PathBuf::from("assets/app.js"))
        );
    }

    #[test]
    fn frontend_content_types_match_the_served_reference() {
        assert_eq!(
            frontend_content_type(Path::new("index.html")),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            frontend_content_type(Path::new("app.js")),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(
            frontend_content_type(Path::new("app.wasm")),
            "application/wasm"
        );
    }

    #[test]
    fn a_static_etag_is_the_size_and_modified_time_in_hex() {
        assert_eq!(
            static_etag(1_270, 0x01a2_0483_d3b0),
            "W/\"4f6-1a20483d3b0\""
        );
    }

    #[test]
    fn an_http_date_matches_the_served_format() {
        assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
        assert_eq!(http_date(0x01a2_0483_d3b0), "Sun, 22 Nov 2026 18:27:58 GMT");
        assert_eq!(
            parse_http_date("Sun, 22 Nov 2026 18:27:58 GMT"),
            Some(0x01a2_0483_d3b0)
        );
        assert!(http_date(1_795_999_999_999).ends_with("GMT"));
        assert_eq!(parse_http_date("not a date"), None);
    }

    #[test]
    fn a_fresh_validator_conditional_answers_not_modified() {
        let etag = static_etag(1_270, 0x01a2_0483_d3b0);
        assert!(answers_not_modified(
            &header_map(&[("if-none-match", etag.as_str())]),
            &etag,
            0x01a2_0483_d3b0
        ));
        assert!(answers_not_modified(
            &header_map(&[("if-none-match", "*")]),
            &etag,
            1
        ));
        assert!(!answers_not_modified(
            &header_map(&[("if-none-match", "W/\"1-1, W/\"other\"")]),
            &etag,
            0x01a2_0483_d3b0
        ));
        assert!(answers_not_modified(
            &header_map(&[("if-modified-since", "Sun, 22 Nov 2026 18:27:58 GMT")]),
            &etag,
            0x01a2_0483_d3b0
        ));
        assert!(!answers_not_modified(
            &header_map(&[("if-modified-since", "Sun, 22 Nov 2026 18:27:57 GMT")]),
            &etag,
            0x01a2_0483_d3b0
        ));
        assert!(!answers_not_modified(&HeaderMap::new(), &etag, 1));
    }

    #[test]
    fn a_range_plan_covers_the_single_range_forms() {
        let etag = static_etag(1_270, 1);
        assert!(matches!(
            range_plan(&header_map(&[]), 1_270, &etag),
            Plan::Whole
        ));
        assert!(matches!(
            range_plan(&header_map(&[("range", "bytes=0-9")]), 1_270, &etag),
            Plan::Part { start: 0, end: 9 }
        ));
        assert!(matches!(
            range_plan(&header_map(&[("range", "bytes=1269-")]), 1_270, &etag),
            Plan::Part {
                start: 1_269,
                end: 1_269
            }
        ));
        assert!(matches!(
            range_plan(&header_map(&[("range", "bytes=-5")]), 1_270, &etag),
            Plan::Part {
                start: 1_265,
                end: 1_269
            }
        ));
        assert!(matches!(
            range_plan(&header_map(&[("range", "bytes=10-999999")]), 1_270, &etag),
            Plan::Part {
                start: 10,
                end: 1_269
            }
        ));
        assert!(matches!(
            range_plan(&header_map(&[("range", "bytes=5000-")]), 1_270, &etag),
            Plan::Unsatisfiable
        ));
        assert!(matches!(
            range_plan(&header_map(&[("range", "bytes=0-9,20-29")]), 1_270, &etag),
            Plan::Whole
        ));
        assert!(matches!(
            range_plan(
                &header_map(&[("range", "bytes=0-9"), ("if-range", "W/\"other\"")]),
                1_270,
                &etag
            ),
            Plan::Whole
        ));
        assert!(matches!(
            range_plan(
                &header_map(&[("range", "bytes=0-9"), ("if-range", etag.as_str())]),
                1_270,
                &etag
            ),
            Plan::Part { start: 0, end: 9 }
        ));
    }

    #[test]
    fn an_unmatched_frontend_leg_serves_the_shell_with_the_reference_headers() {
        let fixture = fixture();
        let shell = std::fs::read(fixture.directory.join("index.html")).expect("shell readable");
        let response = served(
            "/orders",
            Method::GET,
            &HeaderMap::new(),
            &fixture.directory,
        );
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            value(&response, CONTENT_TYPE.clone()),
            "text/html; charset=utf-8"
        );
        assert_eq!(value(&response, CACHE_CONTROL.clone()), "no-store");
        assert_eq!(value(&response, CDN_CACHE_CONTROL.clone()), "no-store");
        assert_eq!(
            value(&response, CLOUDFLARE_CDN_CACHE_CONTROL.clone()),
            "no-store"
        );
        assert_eq!(value(&response, X_CONTENT_TYPE_OPTIONS.clone()), "nosniff");
        assert_eq!(value(&response, X_FRAME_OPTIONS.clone()), "SAMEORIGIN");
        assert_eq!(
            value(&response, PERMISSIONS_POLICY.clone()),
            "microphone=(self), camera=(self)"
        );
        assert_eq!(
            value(&response, CONTENT_SECURITY_POLICY.clone()),
            "frame-ancestors 'self'; object-src 'none'; base-uri 'self'; manifest-src 'self'"
        );
        assert_eq!(
            value(&response, CONTENT_LENGTH.clone()),
            shell.len().to_string()
        );
    }

    #[test]
    fn an_asset_leg_carries_the_static_validator_set() {
        let fixture = fixture();
        let metadata = fs::metadata(&fixture.asset).expect("asset metadata");
        let modified = metadata
            .modified()
            .expect("modified time")
            .duration_since(UNIX_EPOCH)
            .expect("after epoch")
            .as_millis() as u64;
        let response = served(
            "/assets/app.js",
            Method::GET,
            &HeaderMap::new(),
            &fixture.directory,
        );
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            value(&response, CONTENT_TYPE.clone()),
            "text/javascript; charset=utf-8"
        );
        assert_eq!(value(&response, CACHE_CONTROL.clone()), "public, max-age=0");
        assert_eq!(value(&response, ACCEPT_RANGES.clone()), "bytes");
        assert_eq!(
            value(&response, ETAG.clone()),
            static_etag(metadata.len(), modified)
        );
        assert_eq!(value(&response, LAST_MODIFIED.clone()), http_date(modified));
        assert_eq!(value(&response, CONTENT_LENGTH.clone()), "10");
    }

    #[test]
    fn an_asset_honours_a_fresh_validator_with_an_empty_body() {
        let fixture = fixture();
        let modified = fs::metadata(&fixture.asset)
            .expect("asset metadata")
            .modified()
            .expect("mtime")
            .duration_since(UNIX_EPOCH)
            .expect("after epoch")
            .as_millis() as u64;
        let etag = static_etag(10, modified);
        let response = served(
            "/assets/app.js",
            Method::GET,
            &header_map(&[("if-none-match", etag.as_str())]),
            &fixture.directory,
        );
        assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(value(&response, ETAG.clone()), etag);
        assert_eq!(value(&response, ACCEPT_RANGES.clone()), "bytes");
        assert_eq!(value(&response, CACHE_CONTROL.clone()), "public, max-age=0");
        assert_eq!(value(&response, CONTENT_LENGTH.clone()), "");
        assert_eq!(value(&response, CONTENT_TYPE.clone()), "");
    }

    #[test]
    fn an_asset_serves_a_single_range_and_refuses_an_impossible_one() {
        let fixture = fixture();
        let partial = served(
            "/assets/app.js",
            Method::GET,
            &header_map(&[("range", "bytes=2-4")]),
            &fixture.directory,
        );
        assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(value(&partial, CONTENT_RANGE.clone()), "bytes 2-4/10");
        assert_eq!(value(&partial, CONTENT_LENGTH.clone()), "3");
        assert_eq!(
            String::from_utf8(body_of(partial)).expect("utf8 body"),
            "234"
        );
        let refusal = served(
            "/assets/app.js",
            Method::GET,
            &header_map(&[("range", "bytes=99-")]),
            &fixture.directory,
        );
        assert_eq!(refusal.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(value(&refusal, CONTENT_RANGE.clone()), "bytes */10");
        assert_eq!(value(&refusal, CONTENT_LENGTH.clone()), "23");
        assert_eq!(
            String::from_utf8(body_of(refusal)).expect("utf8 body"),
            "\"Range Not Satisfiable\""
        );
    }

    #[test]
    fn a_head_leg_keeps_the_asset_length_and_drops_the_shell_one() {
        let fixture = fixture();
        let shell = served(
            "/orders",
            Method::HEAD,
            &HeaderMap::new(),
            &fixture.directory,
        );
        assert_eq!(shell.status(), StatusCode::OK);
        assert_eq!(
            value(&shell, CONTENT_TYPE.clone()),
            "text/html; charset=utf-8"
        );
        assert_eq!(
            value(&shell, CONTENT_LENGTH.clone()),
            "",
            "the reference writes no bytes for a head shell leg and declares no length either"
        );
        let asset = served(
            "/assets/app.js",
            Method::HEAD,
            &HeaderMap::new(),
            &fixture.directory,
        );
        assert_eq!(value(&asset, CONTENT_LENGTH.clone()), "10");
        let modified = fs::metadata(&fixture.asset)
            .expect("asset metadata")
            .modified()
            .expect("mtime")
            .duration_since(UNIX_EPOCH)
            .expect("after epoch")
            .as_millis() as u64;
        assert_eq!(value(&asset, ETAG.clone()), static_etag(10, modified));
        assert!(body_of(shell).is_empty());
        assert!(body_of(asset).is_empty());
    }

    #[test]
    fn a_missing_frontend_directory_answers_nothing() {
        let missing = std::env::temp_dir().join(format!("nudge-absent-{}", uuid::Uuid::new_v4()));
        let response = tokio::runtime::Runtime::new()
            .expect("runtime")
            .block_on(serve_from(
                &missing,
                "/orders",
                &Method::GET,
                &HeaderMap::new(),
            ));
        assert!(response.is_none());
    }
}
