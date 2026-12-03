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
use axum::http::HeaderMap;
use axum::http::Uri;
use axum::http::{Method, StatusCode};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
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

    Router::new()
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
        .layer(middleware::from_fn(cors::cors_headers))
        .layer(middleware::from_fn(server_signature::powered_by_header))
        .with_state(state)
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
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "message": format!("Cannot {} {}", method, uri.path()),
            "error": "Not Found",
            "statusCode": 404,
        })),
    )
        .into_response()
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
    use axum::http::header::ALLOW;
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
    async fn a_write_method_outside_the_graphql_plane_is_still_refused() {
        let app = Router::new()
            .route("/healthz", get(echo_method))
            .with_state(());
        let response = app
            .oneshot(
                Request::builder()
                    .method(Method::PUT)
                    .uri("/healthz")
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("serving the request");
        assert_eq!(
            response.status(),
            StatusCode::METHOD_NOT_ALLOWED,
            "the graphql relay stays on its own plane"
        );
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
