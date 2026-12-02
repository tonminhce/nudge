use axum::extract::State;
use axum::http::header::ALLOW;
use axum::http::header::WWW_AUTHENTICATE;
use axum::http::HeaderMap;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;
use serde_json::Value;

use super::json_response_with;
use super::request_origin;
use super::OAUTH_SCOPES;
use crate::state::AppState;

fn resource_metadata(origin: &str) -> String {
    format!("{origin}/.well-known/oauth-protected-resource/mcp")
}

pub(crate) fn unauthorized_body() -> Value {
    json!({
        "statusCode": 401,
        "error": "UnauthorizedException",
        "messages": ["Unauthorized"],
    })
}

fn unauthorized_response(origin: &str) -> Response {
    let header = format!(
        "Bearer resource_metadata=\"{}\", scope=\"{}\"",
        resource_metadata(origin),
        OAUTH_SCOPES.join(" "),
    );
    json_response_with(
        StatusCode::UNAUTHORIZED,
        &unauthorized_body(),
        &[(WWW_AUTHENTICATE, HeaderValue::from_str(&header).unwrap())],
    )
}

pub(crate) fn method_not_allowed_body(method: &Method) -> Value {
    json!({
        "jsonrpc": "2.0",
        "error": {
            "code": -32600,
            "message": format!(
                "HTTP method {} is not allowed. This MCP endpoint only accepts POST requests.",
                method.as_str()
            ),
        },
        "id": Value::Null,
    })
}

fn method_not_allowed_response(method: &Method) -> Response {
    json_response_with(
        StatusCode::METHOD_NOT_ALLOWED,
        &method_not_allowed_body(method),
        &[(ALLOW, HeaderValue::from_static("POST"))],
    )
}

pub(crate) async fn route(
    State(state): State<AppState>,
    headers: HeaderMap,
    method: Method,
) -> Response {
    if method == Method::POST {
        let origin = request_origin(&headers, &state.config.server_url);
        unauthorized_response(&origin)
    } else {
        method_not_allowed_response(&method)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_without_credentials_challenges_with_the_mcp_resource_metadata() {
        let response = unauthorized_response("http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            response.headers()[WWW_AUTHENTICATE],
            "Bearer resource_metadata=\"http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost/.well-known/oauth-protected-resource/mcp\", scope=\"api profile\""
        );
        assert_eq!(
            response.headers()[axum::http::header::CONTENT_TYPE],
            "application/json; charset=utf-8"
        );
        let body = unauthorized_body();
        assert_eq!(body["statusCode"], 401);
        assert_eq!(body["error"], "UnauthorizedException");
        assert_eq!(body["messages"][0], "Unauthorized");
    }

    #[test]
    fn non_post_methods_are_rejected_with_a_jsonrpc_error_and_allow_header() {
        let response = method_not_allowed_response(&Method::GET);
        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(response.headers()[ALLOW], "POST");
        assert!(response.headers().get(WWW_AUTHENTICATE).is_none());
        let body = method_not_allowed_body(&Method::GET);
        assert_eq!(body["jsonrpc"], "2.0");
        assert_eq!(body["error"]["code"], -32600);
        assert_eq!(
            body["error"]["message"],
            "HTTP method GET is not allowed. This MCP endpoint only accepts POST requests."
        );
        assert!(body["id"].is_null());
    }
}
