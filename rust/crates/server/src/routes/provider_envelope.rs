use axum::http::header::{CONTENT_TYPE, LOCATION};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

pub const JSON_CONTENT_TYPE: &str = "application/json; charset=utf-8";
pub const TEXT_PLAIN_CONTENT_TYPE: &str = "text/plain; charset=utf-8";

pub fn json_body(status: StatusCode, body: String) -> Response {
    (
        status,
        [(CONTENT_TYPE, HeaderValue::from_static(JSON_CONTENT_TYPE))],
        body,
    )
        .into_response()
}

pub fn custom_error(status: StatusCode, code: &str, message: &str) -> Response {
    let escaped = escape_json_string(message);
    json_body(
        status,
        format!(
            "{{\"statusCode\":{},\"error\":\"Error\",\"messages\":[\"{escaped}\"],\"code\":\"{code}\"}}",
            status.as_u16()
        ),
    )
}

pub fn nest_bad_request(status: StatusCode, message_field: &str) -> Response {
    json_body(
        status,
        format!(
            "{{\"message\":{message_field},\"error\":\"Bad Request\",\"statusCode\":{}}}",
            status.as_u16()
        ),
    )
}

pub fn oauth_error(status: StatusCode, error: &str, description: &str) -> Response {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(JSON_CONTENT_TYPE));
    headers.insert(
        axum::http::header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    headers.insert(
        axum::http::header::PRAGMA,
        HeaderValue::from_static("no-cache"),
    );
    let body = format!(
        "{{\"error\":\"{error}\",\"error_description\":\"{}\"}}",
        escape_json_string(description)
    );
    (status, headers, body).into_response()
}

pub fn express_redirect(frontend_base: &str, target: &str) -> Response {
    let url = format!(
        "{}/{}",
        frontend_base.trim_end_matches('/'),
        target.trim_start_matches('/')
    );
    let body = format!("Found. Redirecting to {url}");
    let mut headers = HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static(TEXT_PLAIN_CONTENT_TYPE),
    );
    if let Ok(value) = HeaderValue::from_str(&url) {
        headers.insert(LOCATION, value);
    }
    (StatusCode::FOUND, headers, body).into_response()
}

pub fn frontend_base() -> String {
    std::env::var("FRONTEND_URL")
        .ok()
        .filter(|value| !value.is_empty())
        .or_else(|| {
            std::env::var("SERVER_URL")
                .ok()
                .filter(|value| !value.is_empty())
        })
        .unwrap_or_else(|| "http://localhost:3000".to_string())
}

pub fn form_encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'*' | b'-' | b'.' | b'_' => {
                out.push(*byte as char)
            }
            b' ' => out.push('+'),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

pub fn error_redirect(frontend_base: &str, path: &str, message: &str) -> Response {
    express_redirect(
        frontend_base,
        &format!("{path}?errorMessage={}", form_encode(message)),
    )
}

pub fn escape_json_string(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}
