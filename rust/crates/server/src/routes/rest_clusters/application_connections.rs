use axum::extract::OriginalUri;
use axum::extract::State;
use axum::http::header::AUTHORIZATION;
use axum::http::HeaderMap;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;

use crate::auth::middleware::parse_bearer_scheme;
use crate::routes::discovery::json_response;
use crate::routes::discovery::nest_not_found;
use crate::state::AppState;

pub(crate) async fn list_route(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    connections_route(&state, &method, &uri, &headers).await
}

pub(crate) async fn get_route(
    State(state): State<AppState>,
    method: Method,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    connections_route(&state, &method, &uri, &headers).await
}

async fn connections_route(
    state: &AppState,
    method: &Method,
    uri: &axum::http::Uri,
    headers: &HeaderMap,
) -> Response {
    if *method != Method::POST {
        return nest_not_found(method, uri.path());
    }

    let authenticated = match headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(parse_bearer_scheme)
    {
        Some(token) => state.jwt.verify(token).await.is_ok(),
        None => false,
    };

    caller_denied(authenticated)
}

fn caller_denied(authenticated: bool) -> Response {
    if authenticated {
        return json_response(
            StatusCode::FORBIDDEN,
            &json!({
                "message": "This endpoint is not available to this caller",
                "error": "Forbidden",
                "statusCode": 403,
            }),
        );
    }

    json_response(
        StatusCode::FORBIDDEN,
        &json!({
            "message": "Forbidden resource",
            "error": "Forbidden",
            "statusCode": 403,
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::header::CONTENT_TYPE;

    async fn body_of(response: Response) -> serde_json::Value {
        let bytes = axum::body::to_bytes(response.into_body(), 4_096)
            .await
            .expect("read body");

        serde_json::from_slice(&bytes).expect("json body")
    }

    #[tokio::test]
    async fn an_unauthenticated_caller_answers_the_measured_forbidden_resource() {
        let response = caller_denied(false);
        let body = body_of(response).await;

        assert_eq!(body["message"], "Forbidden resource");
        assert_eq!(body["error"], "Forbidden");
        assert_eq!(body["statusCode"], 403);
    }

    #[tokio::test]
    async fn an_authenticated_non_application_caller_is_denied_by_policy() {
        let response = caller_denied(true);
        let body = body_of(response).await;

        assert_eq!(
            body["message"],
            "This endpoint is not available to this caller"
        );
        assert_eq!(body["error"], "Forbidden");
        assert_eq!(body["statusCode"], 403);
    }

    #[tokio::test]
    async fn both_denials_match_the_measured_body_lengths() {
        let anonymous = body_of(caller_denied(false)).await.to_string();
        let caller = body_of(caller_denied(true)).await.to_string();

        assert_eq!(anonymous.len(), 69);
        assert_eq!(caller.len(), 96);
    }

    #[test]
    fn bearer_parsing_decides_the_authentication_branch() {
        let mut headers = HeaderMap::new();

        assert!(headers.get(AUTHORIZATION).is_none());
        assert_eq!(
            parse_bearer_scheme("Bearer abc.def.ghi"),
            Some("abc.def.ghi")
        );
        assert_eq!(
            parse_bearer_scheme("bearer abc.def.ghi"),
            Some("abc.def.ghi")
        );
        assert_eq!(parse_bearer_scheme("Bearer"), None);
        assert_eq!(parse_bearer_scheme("Token abc"), None);
        headers.insert(AUTHORIZATION, "Bearer abc.def.ghi".parse().expect("header"));
        assert_eq!(
            headers
                .get(AUTHORIZATION)
                .and_then(|value| value.to_str().ok())
                .and_then(parse_bearer_scheme),
            Some("abc.def.ghi")
        );
    }

    #[test]
    fn json_denials_carry_the_nest_content_type() {
        let response = caller_denied(false);

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response.headers()[CONTENT_TYPE],
            crate::routes::discovery::JSON_UTF8
        );
    }
}
