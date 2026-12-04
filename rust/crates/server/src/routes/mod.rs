pub mod connection_provider;
pub mod cors;
pub mod discovery;
pub mod frontend_assets;
pub mod health;
pub mod json_charset;
pub mod json_etag;
pub mod json_framing;
pub mod oauth_server;
pub mod provider_envelope;
pub mod provider_webhooks;
pub mod rest_app;
pub mod rest_clusters;
pub mod server_signature;

use axum::extract::OriginalUri;
use axum::extract::Request;
use axum::http::header::CONTENT_TYPE;
use axum::http::header::ETAG;
use axum::http::HeaderMap;
use axum::http::HeaderValue;
use axum::http::Uri;
use axum::http::{Method, StatusCode};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use http_body::Body as _;
use serde_json::json;
use tower::ServiceExt;

use crate::auth;
use crate::state::AppState;

const API_PREFIXES: &[&str] = &[
    "/app",
    "/application-registration-claim",
    "/auth",
    "/file",
    "/graphql",
    "/metadata",
    "/rest",
];

pub fn router(state: AppState) -> Router {
    let auth_routes = auth::routes::router();
    let graphql_routes =
        crate::query::entry::graphql::router().layer(middleware::from_fn_with_state(
            state.clone(),
            crate::api_rate_limit::middleware::graphql_rate_limit,
        ));
    let graphql_endpoint = graphql_routes.clone().with_state(state.clone());
    let forwarded = graphql_endpoint.clone();

    let planes = Router::new()
        .route("/healthz", get(health::healthz))
        .merge(auth_routes)
        .merge(connection_provider::router())
        .merge(oauth_server::router())
        .merge(provider_webhooks::router())
        .nest("/metadata", crate::metadata::api::router())
        .nest(
            "/graphql",
            graphql_routes.fallback(move |request: Request| {
                let inner = forwarded.clone();
                async move { forward_to_graphql(inner, request).await }
            }),
        )
        .merge(
            crate::rest_metadata::router().layer(middleware::from_fn_with_state(
                state.clone(),
                crate::api_rate_limit::middleware::rest_rate_limit,
            )),
        )
        .nest(
            "/rest",
            crate::query::entry::rest::router().layer(middleware::from_fn_with_state(
                state.clone(),
                crate::api_rate_limit::middleware::rest_rate_limit,
            )),
        )
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth::csrf::cookie_session_csrf,
        ))
        .fallback(not_found_fallback)
        .merge(discovery::routes())
        .merge(crate::file::router())
        .merge(rest_clusters::routes())
        .merge(rest_app::routes())
        .layer(middleware::from_fn(json_charset::json_content_charset))
        .layer(middleware::from_fn(json_etag::json_entity_tag))
        .layer(middleware::from_fn(json_framing::json_body_framing))
        .with_state(state);

    Router::new()
        .fallback_service(planes)
        .layer(middleware::from_fn(method_mismatch_as_not_found))
        .layer(middleware::from_fn(cors::cors_headers))
        .layer(middleware::from_fn(server_signature::powered_by_header))
}

fn cannot_route_response(method: &Method, path: &str) -> Response {
    let bytes = serde_json::to_vec(&json!({
        "message": format!("Cannot {} {}", method, path),
        "error": "Not Found",
        "statusCode": 404,
    }))
    .expect("the envelope serialises");
    let tag = json_etag::entity_tag(&bytes);
    let mut response = (
        StatusCode::NOT_FOUND,
        [(
            CONTENT_TYPE,
            HeaderValue::from_static(json_charset::CHARSET_JSON),
        )],
        bytes,
    )
        .into_response();
    response.headers_mut().insert(
        ETAG,
        HeaderValue::from_str(&tag).expect("the tag is header-safe"),
    );
    response
}

fn answered_without_a_body(response: &Response) -> bool {
    response.status() == StatusCode::METHOD_NOT_ALLOWED
        && !response.headers().contains_key(CONTENT_TYPE)
        && response.body().size_hint().exact() == Some(0)
}

pub async fn method_mismatch_as_not_found(request: Request, next: middleware::Next) -> Response {
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let response = next.run(request).await;
    if !answered_without_a_body(&response) {
        return response;
    }
    cannot_route_response(&method, &path)
}

async fn forward_to_graphql(inner: Router, request: Request) -> Response {
    let (mut parts, body) = request.into_parts();
    if parts.method != Method::GET {
        parts.method = Method::POST;
    }
    let target = match parts.uri.query() {
        Some(query) => format!("/?{query}"),
        None => "/".to_string(),
    };
    if let Ok(uri) = target.parse::<Uri>() {
        parts.uri = uri;
    }
    inner
        .oneshot(Request::from_parts(parts, body))
        .await
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn not_found_fallback(
    method: Method,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    if !owns_api_path(uri.path()) && matches!(method, Method::GET | Method::HEAD) {
        if let Some(response) = frontend_assets::serve(uri.path(), &method, &headers).await {
            return response;
        }
    }
    cannot_route_response(&method, uri.path())
}

fn owns_api_path(path: &str) -> bool {
    API_PREFIXES.iter().any(|prefix| {
        path == *prefix
            || path
                .strip_prefix(prefix)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::header::ACCESS_CONTROL_ALLOW_METHODS;
    use axum::http::header::ALLOW;
    use axum::http::header::CONTENT_LENGTH;
    use axum::http::header::CONTENT_TYPE;
    use axum::http::header::ETAG;
    use axum::routing::any;

    use super::*;

    async fn echo_method(method: Method) -> String {
        method.as_str().to_owned()
    }

    async fn echo_relayed_method(mut request: Request) -> String {
        if !matches!(request.method(), &Method::GET | &Method::HEAD) {
            *request.method_mut() = Method::POST;
        }
        echo_method(request.method().clone()).await
    }

    #[tokio::test]
    async fn every_method_reaches_the_graphql_endpoint_without_a_method_declaration() {
        let endpoint = Router::new()
            .route("/", any(echo_relayed_method))
            .with_state(());
        let forwarded = endpoint.clone();
        let app = Router::new().nest(
            "/graphql",
            endpoint.fallback(move |request: Request| {
                let inner = forwarded.clone();
                async move { forward_to_graphql(inner, request).await }
            }),
        );
        let cases = [
            ("/graphql", Method::GET, "GET"),
            ("/graphql", Method::POST, "POST"),
            ("/graphql", Method::PUT, "POST"),
            ("/graphql", Method::DELETE, "POST"),
            ("/graphql", Method::PATCH, "POST"),
            ("/graphql/nope", Method::GET, "GET"),
            ("/graphql/nope", Method::POST, "POST"),
            ("/graphql/nope", Method::PUT, "POST"),
        ];
        for (path, method, expected) in cases {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method.clone())
                        .uri(path)
                        .body(Body::empty())
                        .expect("request builds"),
                )
                .await
                .expect("serving the request");
            assert_eq!(
                response.status(),
                StatusCode::OK,
                "{method} {path} reaches the endpoint instead of a method refusal"
            );
            assert!(
                response.headers().get(ALLOW).is_none(),
                "{method} {path} carries no method declaration, as the reference plane does not"
            );
            let body = axum::body::to_bytes(response.into_body(), 128)
                .await
                .expect("readable body");
            assert_eq!(
                String::from_utf8_lossy(&body),
                expected,
                "{method} {path} carried to the endpoint as {expected}"
            );
        }
    }

    #[tokio::test]
    async fn a_write_method_outside_the_graphql_plane_answers_the_not_found_envelope() {
        let app = live_app();
        let response = live_leg(&app, Method::PUT, "/healthz").await;
        assert_eq!(
            response.status(),
            StatusCode::NOT_FOUND,
            "the live router answers the reference's 404 for a write outside its plane, measured as \
             PUT /healthz 404 over 70 bytes rather than axum's 405"
        );
        assert!(
            response.headers().get(ALLOW).is_none(),
            "the measured leg carries no method declaration, headers: {:?}",
            response.headers()
        );
        let bytes = axum::body::to_bytes(response.into_body(), 512)
            .await
            .expect("readable body");
        assert_eq!(
            String::from_utf8_lossy(&bytes),
            "{\"message\":\"Cannot PUT /healthz\",\"error\":\"Not Found\",\"statusCode\":404}",
            "the write never reaches the graphql endpoint, which would have echoed POST"
        );
    }

    fn live_app() -> Router {
        crate::routes::router(crate::app_billing::test_support::redis_only_state(
            "redis://127.0.0.1:6399",
        ))
    }

    async fn live_leg(app: &Router, method: Method, path: &str) -> Response {
        app.clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri(path)
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("serving the request")
    }

    #[tokio::test]
    async fn a_method_mismatch_on_a_live_route_answers_the_not_found_envelope() {
        let app = live_app();
        for (method, path, body, value) in [
            (
                Method::POST,
                "/healthz",
                "{\"message\":\"Cannot POST /healthz\",\"error\":\"Not Found\",\"statusCode\":404}",
                "W/\"47-H2iUXXJ/sN/6ZIsErGshXAHUOVs\"",
            ),
            (
                Method::PUT,
                "/healthz",
                "{\"message\":\"Cannot PUT /healthz\",\"error\":\"Not Found\",\"statusCode\":404}",
                "W/\"46-WgVdFOiLf2cwNX7F+fjtyST1E3A\"",
            ),
            (
                Method::DELETE,
                "/healthz",
                "{\"message\":\"Cannot DELETE /healthz\",\"error\":\"Not Found\",\"statusCode\":404}",
                "W/\"49-furdN0GoeaBuoJY/OlXCtphcq9M\"",
            ),
            (
                Method::POST,
                "/auth/apps/authorize",
                "{\"message\":\"Cannot POST /auth/apps/authorize\",\"error\":\"Not Found\",\"statusCode\":404}",
                "W/\"53-y7Zqy9KZUw9MhlxIy9onsnJvoPY\"",
            ),
            (
                Method::GET,
                "/oauth/introspect",
                "{\"message\":\"Cannot GET /oauth/introspect\",\"error\":\"Not Found\",\"statusCode\":404}",
                "W/\"4f-HlLLg6o6WjX7tXkk+Y7rkOM0Rb8\"",
            ),
        ] {
            let response = live_leg(&app, method.clone(), path).await;
            assert_eq!(
                response.status(),
                StatusCode::NOT_FOUND,
                "{method} {path} answers the reference's not-found shape, measured on \
                 127.0.0.1:3001 as a 404 rather than axum's 405"
            );
            assert!(
                response.headers().get(ALLOW).is_none(),
                "{method} {path} carries no method declaration, headers: {:?}",
                response.headers()
            );
            assert_eq!(
                response.headers()[CONTENT_TYPE],
                "application/json; charset=utf-8",
                "{method} {path} carries the writer's charset"
            );
            assert_eq!(
                response.headers()[ETAG],
                value,
                "{method} {path} carries the reference tag over the same bytes"
            );
            let bytes = axum::body::to_bytes(response.into_body(), 512)
                .await
                .expect("readable body");
            assert_eq!(
                String::from_utf8_lossy(&bytes),
                body,
                "{method} {path} carries the singular message envelope"
            );
        }
    }

    #[tokio::test]
    async fn a_live_preflight_leg_carries_no_method_declaration() {
        let app = live_app();
        let response = live_leg(&app, Method::OPTIONS, "/healthz").await;
        assert_eq!(
            response.status(),
            StatusCode::NO_CONTENT,
            "the preflight answers 204 as the reference does"
        );
        assert_eq!(
            response.headers()[ACCESS_CONTROL_ALLOW_METHODS],
            "GET,HEAD,PUT,PATCH,POST,DELETE",
            "the preflight keeps its CORS method list"
        );
        assert!(
            response.headers().get(ALLOW).is_none(),
            "the reference's OPTIONS /healthz 204 over 0 bytes carries access-control-allow-methods \
             but no allow, headers: {:?}",
            response.headers()
        );
    }

    #[tokio::test]
    async fn a_handler_answered_refusal_keeps_its_own_status_and_declaration() {
        let app = live_app();
        let response = live_leg(&app, Method::GET, "/mcp").await;
        assert_eq!(
            response.status(),
            StatusCode::METHOD_NOT_ALLOWED,
            "the mcp handler writes its own refusal, so the relayed not-found rewrite leaves it alone"
        );
        assert_eq!(
            response.headers()[ALLOW],
            "POST",
            "the handler declares the method it accepts"
        );
        assert_eq!(
            response.headers()[CONTENT_TYPE],
            "application/json; charset=utf-8",
            "the refusal keeps its JSON framing"
        );
    }

    #[tokio::test]
    async fn a_head_leg_on_a_registered_route_keeps_the_tag_of_its_get_body() {
        let app = live_app();
        let get = live_leg(&app, Method::GET, "/healthz").await;
        let head = live_leg(&app, Method::HEAD, "/healthz").await;
        assert_eq!(
            head.status(),
            StatusCode::OK,
            "the live router answers a head leg on a route the get method declares"
        );
        assert_eq!(
            head.headers().get(ETAG),
            get.headers().get(ETAG),
            "a head leg carries the tag of the body its get leg answers, headers: {:?}",
            head.headers()
        );
        assert_eq!(
            head.headers().get(CONTENT_LENGTH),
            get.headers().get(CONTENT_LENGTH),
            "the declared length names the get body while the bytes stay withheld"
        );
        let bytes = axum::body::to_bytes(head.into_body(), 512)
            .await
            .expect("readable body");
        assert!(bytes.is_empty(), "a head leg answers without a body");
    }

    #[tokio::test]
    async fn the_ai_mount_leaves_the_unauthenticated_frame_of_the_reference_alone() {
        const MISSING_CREDENTIAL: &str = concat!(
            "{\"statusCode\":403,\"messages\":[\"Missing authentication token\"],",
            "\"error\":\"FORBIDDEN_EXCEPTION\"}"
        );
        let app = live_app();
        for method in [Method::POST, Method::GET] {
            let response = live_leg(&app, method.clone(), "/rest/ai/generate-text").await;
            assert_eq!(
                response.status(),
                StatusCode::FORBIDDEN,
                "{method} /rest/ai/generate-text without a credential stays at 403, the status the \
                 reference answers on the same request"
            );
            assert_eq!(
                response.headers()[CONTENT_TYPE],
                "application/json",
                "{method} /rest/ai/generate-text keeps the bare content type the reference sends \
                 for this refusal, headers: {:?}",
                response.headers()
            );
            let bytes = axum::body::to_bytes(response.into_body(), 512)
                .await
                .expect("readable body");
            assert_eq!(
                String::from_utf8_lossy(&bytes),
                MISSING_CREDENTIAL,
                "{method} /rest/ai/generate-text answers the 92-byte credential refusal measured \
                 on 127.0.0.1:3001 — the mount registers the route in front of the record \
                 dispatcher, so a mount that resolved the caller itself would replace this frame"
            );
        }
    }

    #[test]
    fn unmatched_api_paths_stay_outside_the_frontend_fallback() {
        for path in [
            "/graphql",
            "/graphql/nope",
            "/metadata",
            "/metadata/people",
            "/rest",
            "/rest/people",
            "/rest/ai/generate-text",
            "/auth/nope",
            "/app/billing",
            "/file/x",
            "/application-registration-claim",
            "/application-registration-claim/github/callback",
        ] {
            assert!(owns_api_path(path), "{path} is an api path");
        }
        for path in [
            "/people",
            "/api/nope",
            "/nope-xyz",
            "/assets/app.js",
            "/regular",
            "/application-registration-claimx",
        ] {
            assert!(!owns_api_path(path), "{path} is a frontend path");
        }
    }
}
