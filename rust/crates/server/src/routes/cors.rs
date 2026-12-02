use axum::body::Body;
use axum::extract::Request;
use axum::http::header::ACCESS_CONTROL_ALLOW_CREDENTIALS;
use axum::http::header::ACCESS_CONTROL_ALLOW_HEADERS;
use axum::http::header::ACCESS_CONTROL_ALLOW_METHODS;
use axum::http::header::ACCESS_CONTROL_ALLOW_ORIGIN;
use axum::http::header::ACCESS_CONTROL_EXPOSE_HEADERS;
use axum::http::header::ACCESS_CONTROL_REQUEST_HEADERS;
use axum::http::header::CONTENT_LENGTH;
use axum::http::header::ORIGIN;
use axum::http::header::VARY;
use axum::http::HeaderMap;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::Response;
use axum::http::StatusCode;
use axum::middleware::Next;

use crate::routes::json_framing::declared_empty_body;

const REFLECTED_ORIGIN_PREFIXES: &[&str] = &["/graphql", "/metadata"];
const PREFLIGHT_ALLOW_METHODS: &str = "GET,HEAD,PUT,PATCH,POST,DELETE";
const EXPOSED_HEADERS: &str = "WWW-Authenticate";
const WILDCARD_ORIGIN: &str = "*";

pub async fn cors_headers(request: Request, next: Next) -> Response<Body> {
    if request.method() == Method::OPTIONS {
        return preflight_response(request.headers());
    }
    let origin = request.headers().get(ORIGIN).cloned();
    let path = request.uri().path().to_owned();
    let mut response = next.run(request).await;
    let allow_origin = match origin {
        Some(value)
            if REFLECTED_ORIGIN_PREFIXES
                .iter()
                .any(|prefix| path.starts_with(prefix)) =>
        {
            value
        }
        _ => HeaderValue::from_static(WILDCARD_ORIGIN),
    };
    let headers = response.headers_mut();
    headers.insert(ACCESS_CONTROL_ALLOW_ORIGIN, allow_origin);
    headers.insert(
        ACCESS_CONTROL_ALLOW_CREDENTIALS,
        HeaderValue::from_static("true"),
    );
    headers.insert(
        ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static(EXPOSED_HEADERS),
    );
    let vary = vary_with_origin(headers.get(VARY));
    headers.insert(VARY, vary);
    response
}

fn preflight_response(request_headers: &HeaderMap) -> Response<Body> {
    let requested = request_headers
        .get(ACCESS_CONTROL_REQUEST_HEADERS)
        .cloned()
        .filter(|value| !value.is_empty());
    let mut response = Response::new(declared_empty_body());
    *response.status_mut() = StatusCode::NO_CONTENT;
    let headers = response.headers_mut();
    headers.insert(CONTENT_LENGTH, HeaderValue::from_static("0"));
    headers.insert(
        ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static(WILDCARD_ORIGIN),
    );
    headers.insert(
        ACCESS_CONTROL_ALLOW_CREDENTIALS,
        HeaderValue::from_static("true"),
    );
    headers.insert(
        ACCESS_CONTROL_ALLOW_METHODS,
        HeaderValue::from_static(PREFLIGHT_ALLOW_METHODS),
    );
    headers.insert(
        ACCESS_CONTROL_EXPOSE_HEADERS,
        HeaderValue::from_static(EXPOSED_HEADERS),
    );
    headers.insert(
        VARY,
        HeaderValue::from_static("Origin, Access-Control-Request-Headers"),
    );
    if let Some(value) = requested {
        headers.insert(ACCESS_CONTROL_ALLOW_HEADERS, value);
    }
    response
}

fn vary_with_origin(existing: Option<&HeaderValue>) -> HeaderValue {
    let mut tokens = vec!["Origin".to_string()];
    if let Some(value) = existing {
        for token in value.to_str().unwrap_or_default().split(',') {
            let token = token.trim();
            if !token.is_empty() && !token.eq_ignore_ascii_case("origin") {
                tokens.push(token.to_string());
            }
        }
    }
    HeaderValue::from_str(&tokens.join(", ")).unwrap_or_else(|_| HeaderValue::from_static("Origin"))
}

#[cfg(test)]
mod tests {
    use axum::routing::get;
    use axum::Router;
    use http_body::Body as _;
    use tower::ServiceExt;

    use super::*;

    fn app() -> Router {
        Router::new()
            .route("/healthz", get(|| async { "ok" }))
            .route("/graphql", get(|| async { "ok" }))
            .route("/metadata", get(|| async { "ok" }))
            .route("/people", get(|| async { "ok" }))
            .layer(axum::middleware::from_fn(cors_headers))
    }

    fn request(method: Method, path: &str, headers: &[(&str, &str)]) -> Request {
        let mut builder = Request::builder().method(method).uri(path);
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        builder.body(Body::empty()).expect("request builds")
    }

    #[tokio::test]
    async fn graphql_plane_legs_reflect_the_request_origin() {
        for path in ["/graphql", "/metadata"] {
            let response = app()
                .oneshot(request(
                    Method::GET,
                    path,
                    &[("origin", "http://localhost:3000")],
                ))
                .await
                .expect("serving the request");
            assert_eq!(
                response.headers()[ACCESS_CONTROL_ALLOW_ORIGIN],
                "http://localhost:3000"
            );
            assert_eq!(response.headers()[ACCESS_CONTROL_ALLOW_CREDENTIALS], "true");
            assert_eq!(
                response.headers()[ACCESS_CONTROL_EXPOSE_HEADERS],
                "WWW-Authenticate"
            );
            assert_eq!(response.headers()[VARY], "Origin");
        }
    }

    #[tokio::test]
    async fn other_legs_answer_with_a_wildcard_origin() {
        for path in ["/healthz", "/people"] {
            let response = app()
                .oneshot(request(
                    Method::GET,
                    path,
                    &[("origin", "https://evil.example")],
                ))
                .await
                .expect("serving the request");
            assert_eq!(response.headers()[ACCESS_CONTROL_ALLOW_ORIGIN], "*");
            assert_eq!(response.headers()[ACCESS_CONTROL_ALLOW_CREDENTIALS], "true");
        }
    }

    #[tokio::test]
    async fn a_leg_without_an_origin_still_gets_the_wildcard_and_credentials() {
        let response = app()
            .oneshot(request(Method::GET, "/healthz", &[]))
            .await
            .expect("serving the request");
        assert_eq!(response.headers()[ACCESS_CONTROL_ALLOW_ORIGIN], "*");
        assert_eq!(response.headers()[VARY], "Origin");
    }

    #[tokio::test]
    async fn preflight_answers_204_with_the_reference_header_set() {
        let response = app()
            .oneshot(request(
                Method::OPTIONS,
                "/app/billing",
                &[
                    ("origin", "http://localhost:3000"),
                    ("access-control-request-method", "POST"),
                    (
                        "access-control-request-headers",
                        "authorization, content-type, apollo-require-preflight",
                    ),
                ],
            ))
            .await
            .expect("serving the request");
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert_eq!(response.headers()[ACCESS_CONTROL_ALLOW_ORIGIN], "*");
        assert_eq!(response.headers()[ACCESS_CONTROL_ALLOW_CREDENTIALS], "true");
        assert_eq!(
            response.headers()[ACCESS_CONTROL_ALLOW_METHODS],
            "GET,HEAD,PUT,PATCH,POST,DELETE"
        );
        assert_eq!(
            response.headers()[ACCESS_CONTROL_ALLOW_HEADERS],
            "authorization, content-type, apollo-require-preflight"
        );
        assert_eq!(
            response.headers()[VARY],
            "Origin, Access-Control-Request-Headers"
        );
        assert_eq!(
            response.headers()[CONTENT_LENGTH],
            "0",
            "the reference declares the empty preflight body at zero rather than omitting it"
        );
        assert_eq!(
            response.body().size_hint().exact(),
            Some(0),
            "the transport only copies a declared length from a body it can measure"
        );
        assert!(
            !response.body().is_end_stream(),
            "a body that reports itself finished loses its declared length on the wire"
        );
    }

    #[tokio::test]
    async fn a_preflight_without_requested_headers_omits_the_allow_headers_entry() {
        let response = app()
            .oneshot(request(
                Method::OPTIONS,
                "/graphql",
                &[("access-control-request-method", "POST")],
            ))
            .await
            .expect("serving the request");
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
        assert!(response
            .headers()
            .get(ACCESS_CONTROL_ALLOW_HEADERS)
            .is_none());
    }

    #[tokio::test]
    async fn a_compressed_leg_keeps_accept_encoding_after_origin() {
        let mut inner = app();
        inner = inner.route(
            "/client-config",
            get(|| async {
                let mut response = Response::new(Body::from("cfg"));
                response
                    .headers_mut()
                    .insert(VARY, HeaderValue::from_static("accept-encoding"));
                response
            }),
        );
        inner = inner.layer(axum::middleware::from_fn(cors_headers));
        let response = inner
            .oneshot(request(Method::GET, "/client-config", &[]))
            .await
            .expect("serving the request");
        assert_eq!(response.headers()[VARY], "Origin, accept-encoding");
    }
}
