pub mod billing;
pub mod client_config;
pub mod mcp;
pub mod open_api;
pub mod well_known;

use axum::extract::OriginalUri;
use axum::extract::State;
use axum::http::header::CACHE_CONTROL;
use axum::http::header::CONTENT_TYPE;
use axum::http::header::VARY;
use axum::http::HeaderMap;
use axum::http::HeaderName;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::any;
use axum::Router;
use serde_json::Value;

use crate::state::AppState;

pub(crate) const APP_VERSION: &str = "v2.61.0";
pub(crate) const SOFTWARE_VERSION: &str = "2.61.0";
pub(crate) const JSON_UTF8: &str = "application/json; charset=utf-8";
pub(crate) const LINKSET_JSON: &str =
    "application/linkset+json; profile=\"https://www.rfc-editor.org/info/rfc9727\"; charset=utf-8";
pub(crate) const CACHE_ONE_HOUR: &str = "public, max-age=3600";
pub(crate) const VARY_ORIGIN: &str = "Origin";
pub(crate) const MCP_PROTOCOL_VERSION: &str = "2025-06-18";
pub(crate) const OAUTH_SCOPES: [&str; 2] = ["api", "profile"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/client-config", any(client_config_route))
        .route("/open-api/core", any(open_api_core_route))
        .route("/open-api/metadata", any(open_api_metadata_route))
        .route("/app/billing/credits", any(billing::credits_route))
        .route("/app/billing/charge", any(billing::charge_route))
        .route("/mcp", any(mcp::route))
        .route("/.well-known/api-catalog", any(api_catalog_route))
        .route("/.well-known/mcp/server-card.json", any(server_card_route))
        .route(
            "/.well-known/oauth-authorization-server",
            any(authorization_server_route),
        )
        .route(
            "/.well-known/oauth-protected-resource",
            any(protected_resource_route),
        )
        .route(
            "/.well-known/oauth-protected-resource/mcp",
            any(protected_resource_mcp_route),
        )
}

pub(crate) async fn gate<F, Fut>(method: &Method, path: &str, allowed: Method, serve: F) -> Response
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Response>,
{
    if method == allowed {
        serve().await
    } else {
        nest_not_found(method, path)
    }
}

async fn client_config_route(
    State(state): State<AppState>,
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::GET, move || {
        client_config::client_config(State(state))
    })
    .await
}

async fn open_api_core_route(
    State(state): State<AppState>,
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::GET, move || {
        open_api::core(State(state))
    })
    .await
}

async fn open_api_metadata_route(
    State(state): State<AppState>,
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::GET, move || {
        open_api::metadata(State(state))
    })
    .await
}

async fn api_catalog_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::GET, move || {
        well_known::api_catalog(State(state), headers)
    })
    .await
}

async fn server_card_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::GET, move || {
        well_known::server_card(State(state), headers)
    })
    .await
}

async fn authorization_server_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::GET, move || {
        well_known::authorization_server(State(state), headers)
    })
    .await
}

async fn protected_resource_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::GET, move || {
        well_known::protected_resource(State(state), headers)
    })
    .await
}

async fn protected_resource_mcp_route(
    State(state): State<AppState>,
    headers: HeaderMap,
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::GET, move || {
        well_known::protected_resource_mcp(State(state), headers)
    })
    .await
}

pub(crate) fn env_optional(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub(crate) fn env_flag_or(key: &str, default: bool) -> bool {
    match env_optional(key) {
        Some(value) => value == "true" || value == "1",
        None => default,
    }
}

pub(crate) fn env_number<T>(key: &str, default: T) -> T
where
    T: std::str::FromStr,
{
    env_optional(key)
        .and_then(|value| value.parse::<T>().ok())
        .unwrap_or(default)
}

pub(crate) fn request_origin(headers: &HeaderMap, configured: &str) -> String {
    let configured = configured.trim_end_matches('/');
    let Some(host) = headers
        .get(axum::http::header::HOST)
        .and_then(|value| value.to_str().ok())
        .filter(|host| !host.is_empty())
    else {
        return configured.to_string();
    };
    let scheme = headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|proto| !proto.is_empty())
        .unwrap_or("http")
        .to_ascii_lowercase();
    format!("{scheme}://{host}")
}

pub(crate) fn json_response(status: StatusCode, document: &Value) -> Response {
    response(
        status,
        serde_json::to_vec(document).unwrap_or_default(),
        JSON_UTF8,
        None,
        &[],
    )
}

pub(crate) fn cached_json_response(status: StatusCode, document: &Value) -> Response {
    response(
        status,
        serde_json::to_vec(document).unwrap_or_default(),
        JSON_UTF8,
        Some(CACHE_ONE_HOUR),
        &[],
    )
}

pub(crate) fn pretty_json_response(status: StatusCode, document: &Value) -> Response {
    response(
        status,
        serde_json::to_vec_pretty(document).unwrap_or_default(),
        LINKSET_JSON,
        Some(CACHE_ONE_HOUR),
        &[],
    )
}

pub(crate) fn json_response_with(
    status: StatusCode,
    document: &Value,
    extra: &[(HeaderName, HeaderValue)],
) -> Response {
    response(
        status,
        serde_json::to_vec(document).unwrap_or_default(),
        JSON_UTF8,
        None,
        extra,
    )
}

fn response(
    status: StatusCode,
    body: Vec<u8>,
    content_type: &'static str,
    cache_control: Option<&'static str>,
    extra: &[(HeaderName, HeaderValue)],
) -> Response {
    let mut response = (status, body).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    headers.insert(VARY, HeaderValue::from_static(VARY_ORIGIN));
    if let Some(cache_control) = cache_control {
        headers.insert(CACHE_CONTROL, HeaderValue::from_static(cache_control));
    }
    for (name, value) in extra {
        headers.insert(name.clone(), value.clone());
    }
    response
}

pub(crate) fn nest_not_found(method: &Method, path: &str) -> Response {
    json_response(
        StatusCode::NOT_FOUND,
        &serde_json::json!({
            "message": format!("Cannot {} {}", method, path),
            "error": "Not Found",
            "statusCode": 404,
        }),
    )
}
