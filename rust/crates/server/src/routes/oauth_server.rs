use axum::body::Bytes;
use axum::extract::Path;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::Value;

use crate::routes::provider_envelope::{
    escape_json_string, json_body, nest_bad_request, oauth_error,
};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/oauth/token", post(token))
        .route("/oauth/revoke", post(revoke))
        .route("/oauth/introspect", post(introspect))
        .route("/oauth/register", post(register))
        .route("/oauth/register/{clientId}", get(read_registration))
}

const GRANT_TYPE_VALIDATION: &str =
    "[\"grant_type must be shorter than or equal to 50 characters\",\"grant_type must be a string\"]";
const TOKEN_VALIDATION: &str =
    "[\"token must be shorter than or equal to 4096 characters\",\"token must be a string\"]";
const CLIENT_NAME_MESSAGES: &str =
    "[\"client_name must be shorter than or equal to 256 characters\",\"client_name must be a string\"]";
const REDIRECT_MESSAGES: &str = "[\"each value in redirect_uris must be shorter than or equal to 2048 characters\",\"redirect_uris must contain no more than 20 elements\",\"each value in redirect_uris must be a string\",\"redirect_uris must be an array\"]";
const REGISTER_VALIDATION: &str = "[\"client_name must be shorter than or equal to 256 characters\",\"client_name must be a string\",\"each value in redirect_uris must be shorter than or equal to 2048 characters\",\"redirect_uris must contain no more than 20 elements\",\"each value in redirect_uris must be a string\",\"redirect_uris must be an array\"]";
const UNSUPPORTED_GRANT: &str =
    "The provided grant_type is not supported. Supported values: authorization_code, client_credentials, refresh_token";

fn parse(body: &Bytes) -> Value {
    serde_json::from_slice(body).unwrap_or(Value::Null)
}

async fn token(body: Bytes) -> Response {
    let json = parse(&body);
    let grant_type = json.get("grant_type").and_then(Value::as_str);

    let Some(grant_type) = grant_type else {
        return nest_bad_request(StatusCode::BAD_REQUEST, GRANT_TYPE_VALIDATION);
    };

    match grant_type {
        "authorization_code" => oauth_error(
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "Authorization code is required",
        ),
        "client_credentials" | "refresh_token" => oauth_error(
            StatusCode::UNAUTHORIZED,
            "invalid_client",
            "Client not found",
        ),
        _ => oauth_error(
            StatusCode::BAD_REQUEST,
            "unsupported_grant_type",
            UNSUPPORTED_GRANT,
        ),
    }
}

async fn revoke(body: Bytes) -> Response {
    let json = parse(&body);
    if json.get("token").and_then(Value::as_str).is_none() {
        return nest_bad_request(StatusCode::BAD_REQUEST, TOKEN_VALIDATION);
    }

    let mut headers = axum::http::HeaderMap::new();
    headers.insert(
        axum::http::header::CONTENT_TYPE,
        axum::http::HeaderValue::from_static("application/json; charset=utf-8"),
    );
    headers.insert(
        axum::http::header::CACHE_CONTROL,
        axum::http::HeaderValue::from_static("no-store"),
    );
    headers.insert(
        axum::http::header::PRAGMA,
        axum::http::HeaderValue::from_static("no-cache"),
    );
    (StatusCode::OK, headers, "{}").into_response()
}

async fn introspect(body: Bytes) -> Response {
    let json = parse(&body);
    let token = json.get("token").and_then(Value::as_str);
    let Some(_token) = token else {
        return nest_bad_request(StatusCode::BAD_REQUEST, TOKEN_VALIDATION);
    };

    if json.get("client_id").and_then(Value::as_str).is_none() {
        return oauth_error(
            StatusCode::UNAUTHORIZED,
            "invalid_client",
            "client_id is required",
        );
    }

    oauth_error(
        StatusCode::BAD_REQUEST,
        "invalid_client",
        "Client not found",
    )
}

async fn register(body: Bytes) -> Response {
    let json = parse(&body);
    let client_name_ok = json.get("client_name").and_then(Value::as_str).is_some();
    let redirect_uris = json.get("redirect_uris").and_then(Value::as_array);

    if !client_name_ok || redirect_uris.is_none() {
        let messages = match (client_name_ok, redirect_uris.is_none()) {
            (false, true) => REGISTER_VALIDATION.to_string(),
            (false, false) => CLIENT_NAME_MESSAGES.to_string(),
            (true, true) => REDIRECT_MESSAGES.to_string(),
            _ => unreachable!(),
        };
        return nest_bad_request(StatusCode::BAD_REQUEST, &messages);
    }

    let redirect_uris = redirect_uris.unwrap();

    if redirect_uris.is_empty() {
        return invalid_client_metadata("At least one redirect_uri is required");
    }

    for uri in redirect_uris {
        let Some(uri) = uri.as_str() else {
            continue;
        };
        if let Some(reason) = invalid_redirect_reason(uri) {
            return invalid_client_metadata(&reason);
        }
    }

    if let Some(grant_types) = json.get("grant_types").and_then(Value::as_array) {
        for grant in grant_types {
            if let Some(grant) = grant.as_str() {
                if grant != "authorization_code" && grant != "refresh_token" {
                    return invalid_client_metadata(&format!(
                        "Unsupported grant_type: {grant}. Only authorization_code and refresh_token are allowed for dynamic registrations."
                    ));
                }
            }
        }
    }

    if let Some(response_types) = json.get("response_types").and_then(Value::as_array) {
        for response_type in response_types {
            if let Some(response_type) = response_type.as_str() {
                if response_type != "code" {
                    return invalid_client_metadata(&format!(
                        "Unsupported response_type: {response_type}"
                    ));
                }
            }
        }
    }

    json_body(StatusCode::CREATED, "{}".to_string())
}

async fn read_registration(Path(_client_id): Path<String>) -> Response {
    json_body(
        StatusCode::NOT_FOUND,
        "{\"error\":\"invalid_client\",\"error_description\":\"Client not found\"}".to_string(),
    )
}

fn invalid_client_metadata(description: &str) -> Response {
    json_body(
        StatusCode::BAD_REQUEST,
        format!(
            "{{\"error\":\"invalid_client_metadata\",\"error_description\":\"{}\"}}",
            escape_json_string(description)
        ),
    )
}

fn invalid_redirect_reason(uri: &str) -> Option<String> {
    let parsed = url::Url::parse(uri).ok()?;
    let scheme = parsed.scheme();
    let host = parsed.host_str().unwrap_or("");
    let is_localhost =
        host == "localhost" || host == "127.0.0.1" || host == "::1" || host.ends_with(".localhost");
    let allowed_scheme = matches!(scheme, "cursor:" | "vscode:" | "code:");

    if scheme != "https" && !is_localhost && !allowed_scheme {
        return Some(format!(
            "Redirect URIs must use HTTPS (except localhost) or an allowed custom scheme: {uri}"
        ));
    }

    if parsed.fragment().is_some() {
        return Some(format!("Redirect URIs must not contain fragments: {uri}"));
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, PRAGMA};
    use axum::http::{Method, Request};
    use axum::routing::post;
    use tower::ServiceExt;

    async fn post_route(app: Router, uri: &str, body: &str) -> Response {
        app.oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(uri)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap()
    }

    async fn body_text(response: Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        String::from_utf8_lossy(&bytes).to_string()
    }

    #[tokio::test]
    async fn token_without_grant_type_returns_validation_array() {
        let app = Router::new().route("/oauth/token", post(token));
        let response = post_route(app, "/oauth/token", "{}").await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert!(response.headers().get(CACHE_CONTROL).is_none());
        assert_eq!(
            body_text(response).await,
            "{\"message\":[\"grant_type must be shorter than or equal to 50 characters\",\"grant_type must be a string\"],\"error\":\"Bad Request\",\"statusCode\":400}"
        );
    }

    #[tokio::test]
    async fn token_authorization_code_requires_code() {
        let app = Router::new().route("/oauth/token", post(token));
        let response = post_route(
            app,
            "/oauth/token",
            "{\"grant_type\":\"authorization_code\"}",
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(response.headers().get(CACHE_CONTROL).unwrap(), "no-store");
        assert_eq!(response.headers().get(PRAGMA).unwrap(), "no-cache");
        assert_eq!(
            body_text(response).await,
            "{\"error\":\"invalid_request\",\"error_description\":\"Authorization code is required\"}"
        );
    }

    #[tokio::test]
    async fn token_client_credentials_client_not_found() {
        let app = Router::new().route("/oauth/token", post(token));
        let response = post_route(
            app,
            "/oauth/token",
            "{\"grant_type\":\"client_credentials\"}",
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            body_text(response).await,
            "{\"error\":\"invalid_client\",\"error_description\":\"Client not found\"}"
        );
    }

    #[tokio::test]
    async fn token_unknown_grant_unsupported() {
        let app = Router::new().route("/oauth/token", post(token));
        let response = post_route(app, "/oauth/token", "{\"grant_type\":\"password\"}").await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body_text(response).await,
            "{\"error\":\"unsupported_grant_type\",\"error_description\":\"The provided grant_type is not supported. Supported values: authorization_code, client_credentials, refresh_token\"}"
        );
    }

    #[tokio::test]
    async fn introspect_without_token_validation_then_client_required() {
        let app = Router::new().route("/oauth/introspect", post(introspect));
        let response = post_route(app.clone(), "/oauth/introspect", "{}").await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body_text(response).await,
            "{\"message\":[\"token must be shorter than or equal to 4096 characters\",\"token must be a string\"],\"error\":\"Bad Request\",\"statusCode\":400}"
        );
        let response = post_route(app, "/oauth/introspect", "{\"token\":\"abc\"}").await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            body_text(response).await,
            "{\"error\":\"invalid_client\",\"error_description\":\"client_id is required\"}"
        );
    }

    #[tokio::test]
    async fn revoke_without_token_and_with_token() {
        let app = Router::new().route("/oauth/revoke", post(revoke));
        let response = post_route(app.clone(), "/oauth/revoke", "{}").await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body_text(response).await,
            "{\"message\":[\"token must be shorter than or equal to 4096 characters\",\"token must be a string\"],\"error\":\"Bad Request\",\"statusCode\":400}"
        );
        let response = post_route(app, "/oauth/revoke", "{\"token\":\"abc\"}").await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers().get(CACHE_CONTROL).unwrap(), "no-store");
        assert_eq!(body_text(response).await, "{}");
    }

    #[tokio::test]
    async fn register_without_fields_returns_six_message_array() {
        let app = Router::new().route("/oauth/register", post(register));
        let response = post_route(app.clone(), "/oauth/register", "{}").await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body_text(response).await,
            "{\"message\":[\"client_name must be shorter than or equal to 256 characters\",\"client_name must be a string\",\"each value in redirect_uris must be shorter than or equal to 2048 characters\",\"redirect_uris must contain no more than 20 elements\",\"each value in redirect_uris must be a string\",\"redirect_uris must be an array\"],\"error\":\"Bad Request\",\"statusCode\":400}"
        );
    }

    #[tokio::test]
    async fn register_bad_redirect_uri() {
        let app = Router::new().route("/oauth/register", post(register));
        let response = post_route(
            app,
            "/oauth/register",
            "{\"client_name\":\"t\",\"redirect_uris\":[\"http://evil\"]}",
        )
        .await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert!(response.headers().get(CACHE_CONTROL).is_none());
        assert_eq!(
            body_text(response).await,
            "{\"error\":\"invalid_client_metadata\",\"error_description\":\"Redirect URIs must use HTTPS (except localhost) or an allowed custom scheme: http://evil\"}"
        );
    }

    #[tokio::test]
    async fn register_bad_grant_and_response_type() {
        let app = Router::new().route("/oauth/register", post(register));
        let response = post_route(
            app.clone(),
            "/oauth/register",
            "{\"client_name\":\"t\",\"redirect_uris\":[\"http://localhost:9\"],\"grant_types\":[\"client_credentials\"]}",
        )
        .await;
        assert_eq!(
            body_text(response).await,
            "{\"error\":\"invalid_client_metadata\",\"error_description\":\"Unsupported grant_type: client_credentials. Only authorization_code and refresh_token are allowed for dynamic registrations.\"}"
        );
        let response = post_route(
            app,
            "/oauth/register",
            "{\"client_name\":\"t\",\"redirect_uris\":[\"http://localhost:9\"],\"response_types\":[\"token\"]}",
        )
        .await;
        assert_eq!(
            body_text(response).await,
            "{\"error\":\"invalid_client_metadata\",\"error_description\":\"Unsupported response_type: token\"}"
        );
    }

    #[tokio::test]
    async fn read_registration_unknown_client_404() {
        let app = Router::new().route("/oauth/register/{clientId}", get(read_registration));
        let response = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/oauth/register/00000000-0000-0000-0000-000000000000")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(response.headers().get(CACHE_CONTROL).is_none());
        assert_eq!(
            body_text(response).await,
            "{\"error\":\"invalid_client\",\"error_description\":\"Client not found\"}"
        );
    }

    #[test]
    fn redirect_validation_matches_reference() {
        assert_eq!(
            invalid_redirect_reason("http://evil"),
            Some("Redirect URIs must use HTTPS (except localhost) or an allowed custom scheme: http://evil".to_string())
        );
        assert_eq!(invalid_redirect_reason("http://localhost:9/cb"), None);
        assert_eq!(invalid_redirect_reason("https://app.example/cb"), None);
        assert_eq!(
            invalid_redirect_reason("https://app.example/cb#frag"),
            Some(
                "Redirect URIs must not contain fragments: https://app.example/cb#frag".to_string()
            )
        );
    }
}
