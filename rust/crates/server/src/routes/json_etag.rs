use axum::body::Body;
use axum::extract::Request;
use axum::http::header::CONTENT_TYPE;
use axum::http::header::ETAG;
use axum::http::header::IF_NONE_MATCH;
use axum::http::HeaderMap;
use axum::http::HeaderName;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::Response;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::IntoResponse;
use base64::Engine;
use http_body::Body as _;
use sha1::Digest;
use sha1::Sha1;

const UNTAGGED_PREFIXES: &[&str] = &["/graphql", "/metadata"];
const MAX_TAGGED_BODY_BYTES: u64 = 4 * 1024 * 1024;
const CHARSET_PARAMETER: &str = "charset=";
const STREAMED_SHELL_MARKERS: &[&str] = &["cdn-cache-control", "cloudflare-cdn-cache-control"];

pub async fn json_entity_tag(request: Request, next: Next) -> Response<Body> {
    let conditional = matches!(request.method(), &Method::GET | &Method::HEAD)
        .then(|| request.headers().get(IF_NONE_MATCH).cloned())
        .flatten();
    let path = request.uri().path().to_owned();
    let response = next.run(request).await;
    if !is_taggable(&path, response.headers()) {
        return response;
    }
    let Some(size) = response.body().size_hint().exact() else {
        return response;
    };
    if size == 0 || size > MAX_TAGGED_BODY_BYTES {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let bytes = match axum::body::to_bytes(body, MAX_TAGGED_BODY_BYTES as usize).await {
        Ok(bytes) => bytes,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let tag = entity_tag(&bytes);
    let Ok(value) = HeaderValue::from_str(&tag) else {
        return Response::from_parts(parts, Body::from(bytes));
    };
    if condition_matches(conditional.as_ref(), &tag) {
        parts.status = StatusCode::NOT_MODIFIED;
        parts.headers.remove(CONTENT_TYPE);
        parts.headers.insert(ETAG, value);
        return Response::from_parts(parts, Body::empty());
    }
    parts.headers.insert(ETAG, value);
    Response::from_parts(parts, Body::from(bytes))
}

fn is_taggable(path: &str, headers: &HeaderMap) -> bool {
    if headers.contains_key(ETAG) {
        return false;
    }
    if UNTAGGED_PREFIXES
        .iter()
        .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}/")))
    {
        return false;
    }
    if STREAMED_SHELL_MARKERS
        .iter()
        .copied()
        .any(|marker| headers.contains_key(HeaderName::from_static(marker)))
    {
        return false;
    }
    let Some(value) = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    value.split(';').skip(1).any(|parameter| {
        parameter
            .trim()
            .to_ascii_lowercase()
            .starts_with(CHARSET_PARAMETER)
    })
}

pub(crate) fn entity_tag(bytes: &[u8]) -> String {
    let digest = base64::engine::general_purpose::STANDARD
        .encode(Sha1::digest(bytes))
        .trim_end_matches('=')
        .to_owned();
    format!("W/\"{:x}-{digest}\"", bytes.len())
}

fn condition_matches(condition: Option<&HeaderValue>, tag: &str) -> bool {
    let Some(condition) = condition else {
        return false;
    };
    let Ok(condition) = condition.to_str() else {
        return false;
    };
    if condition.trim() == "*" {
        return true;
    }
    condition
        .split(',')
        .map(str::trim)
        .any(|candidate| opaque_tag(candidate) == opaque_tag(tag))
}

fn opaque_tag(value: &str) -> &str {
    let value = value.trim();
    let value = value
        .strip_prefix("W/")
        .or_else(|| value.strip_prefix("w/"))
        .unwrap_or(value);
    value.trim_matches('"')
}

#[cfg(test)]
mod tests {
    use axum::http::header::CACHE_CONTROL;
    use axum::http::header::CONTENT_LENGTH;
    use axum::http::HeaderName;
    use axum::response::IntoResponse;
    use axum::routing::get;
    use axum::Json;
    use axum::Router;
    use serde_json::json;
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;

    const CHARSET_JSON: &str = "application/json; charset=utf-8";
    const BARE_JSON: &str = "application/json";
    const LINKSET_JSON: &str =
        "application/linkset+json; profile=\"https://www.rfc-editor.org/info/rfc9727\"; charset=utf-8";

    fn served(
        body: Value,
        content_type: &'static str,
        extra: &[(&'static str, &'static str)],
    ) -> Response<Body> {
        let (mut parts, payload) = Json(body).into_response().into_parts();
        parts
            .headers
            .insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
        for (name, value) in extra {
            parts.headers.insert(
                HeaderName::from_static(name),
                HeaderValue::from_static(value),
            );
        }
        Response::from_parts(parts, payload)
    }

    fn app(body: Value, extra: Vec<(&'static str, &'static str)>) -> Router {
        let health_body = body.clone();
        let graphql_body = body.clone();
        let metadata_body = body.clone();
        let rest_body = body.clone();
        let shell_body = body.clone();
        let catalog_body = body.clone();
        let streamed_body = body.clone();
        Router::new()
            .route(
                "/healthz",
                get(move || {
                    let body = health_body.clone();
                    let headers = extra.clone();
                    async move { served(body, CHARSET_JSON, &headers) }
                }),
            )
            .route(
                "/graphql",
                get(move || {
                    let body = graphql_body.clone();
                    async move { served(body, CHARSET_JSON, &[]) }
                }),
            )
            .route(
                "/metadata",
                get(move || {
                    let body = metadata_body.clone();
                    async move { served(body, CHARSET_JSON, &[]) }
                }),
            )
            .route(
                "/rest/people",
                get(move || {
                    let body = rest_body.clone();
                    async move { served(body, BARE_JSON, &[]) }
                }),
            )
            .route(
                "/shell",
                get(move || {
                    let body = shell_body.clone();
                    async move { served(body, "text/html; charset=utf-8", &[]) }
                }),
            )
            .route(
                "/api-catalog",
                get(move || {
                    let body = catalog_body.clone();
                    async move {
                        served(
                            body,
                            LINKSET_JSON,
                            &[("cache-control", "public, max-age=3600")],
                        )
                    }
                }),
            )
            .route(
                "/static-shell",
                get(move || {
                    let body = streamed_body.clone();
                    async move {
                        served(
                            body,
                            "text/html; charset=utf-8",
                            &[
                                ("cache-control", "no-store"),
                                ("cdn-cache-control", "no-store"),
                                ("cloudflare-cdn-cache-control", "no-store"),
                            ],
                        )
                    }
                }),
            )
            .layer(axum::middleware::from_fn(json_entity_tag))
    }

    async fn tag(path: &str, body: Value) -> Option<HeaderValue> {
        let response = app(body, Vec::new())
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(path)
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("serving the request");
        response.headers().get(ETAG).cloned()
    }

    #[tokio::test]
    async fn the_tag_is_the_hex_length_over_the_sha1_of_the_exact_bytes() {
        let body = json!({"status":"ok","info":{},"error":{},"details":{}});
        let value = tag("/healthz", body.clone()).await.expect("etag set");
        let raw = serde_json::to_vec(&body).expect("serialisable");
        let digest = base64::engine::general_purpose::STANDARD
            .encode(Sha1::digest(&raw))
            .trim_end_matches('=')
            .to_owned();
        assert_eq!(
            value.to_str().expect("readable tag"),
            format!("W/\"{:x}-{digest}\"", raw.len()),
            "the reference hashes the serialized payload, not a resource name"
        );
    }

    #[tokio::test]
    async fn the_graphql_planes_keep_their_body_without_a_tag() {
        for path in ["/graphql", "/metadata"] {
            assert!(
                tag(path, json!({"data": {"__typename": "Query"}}))
                    .await
                    .is_none(),
                "{path} carries the charset yet the reference validator never tags it"
            );
        }
    }

    #[tokio::test]
    async fn a_leg_written_without_a_charset_parameter_carries_no_tag() {
        assert!(
            tag(
                "/rest/people",
                json!({"errors": [{"message": "Missing token"}]})
            )
            .await
            .is_none(),
            "the raw refusal writers skip the validator, so the reference leaves them untagged"
        );
    }

    fn weak_tag(bytes: &[u8]) -> String {
        let digest = base64::engine::general_purpose::STANDARD
            .encode(Sha1::digest(bytes))
            .trim_end_matches('=')
            .to_owned();
        format!("W/\"{:x}-{digest}\"", bytes.len())
    }

    #[tokio::test]
    async fn an_html_leg_with_a_charset_parameter_carries_the_weak_tag() {
        let body = json!({"detail": "the unsubscription token is not valid"});
        let value = tag("/shell", body.clone())
            .await
            .expect("the html leg is tagged");
        let raw = serde_json::to_vec(&body).expect("serialisable");
        assert_eq!(
            value.to_str().expect("readable tag"),
            weak_tag(&raw),
            "the reference tags its charset-bearing text/html leg, measured as GET \
             /emailing/unsubscribe 400 over 685 bytes with ETag W/\"2ad-IfyMsx4P6aJ0dGwzCJxbQOtCE4g\""
        );
    }

    #[tokio::test]
    async fn a_linkset_leg_with_a_charset_parameter_carries_the_weak_tag() {
        let body = json!({"linkset": [{"anchor": "http://127.0.0.1:3001/rest"}]});
        let value = tag("/api-catalog", body.clone())
            .await
            .expect("the linkset leg is tagged");
        let raw = serde_json::to_vec(&body).expect("serialisable");
        assert_eq!(
            value.to_str().expect("readable tag"),
            weak_tag(&raw),
            "the reference tags its application/linkset+json leg, measured as GET \
             /.well-known/api-catalog 200 over 1745 bytes with ETag \
             W/\"6d1-QXeE2yAG06+oKYz1P4TgLkMiFyI\""
        );
    }

    #[tokio::test]
    async fn the_streamed_shell_leg_stays_untagged() {
        assert!(
            tag("/static-shell", json!({"markup": "<!doctype html>"}))
                .await
                .is_none(),
            "the reference streams the shell document instead of writing it, measured as GET \
             /nope-frontend-xyz 200 over 103235 bytes carrying CDN-Cache-Control and \
             Cloudflare-CDN-Cache-Control with no ETag"
        );
    }

    #[tokio::test]
    async fn a_matching_condition_answers_304_without_the_payload_headers() {
        let body = json!({"status":"ok","info":{},"error":{},"details":{}});
        let value = tag("/healthz", body.clone())
            .await
            .expect("etag set")
            .to_str()
            .expect("readable tag")
            .to_owned();
        let response = app(
            body,
            vec![("cache-control", "no-cache, no-store, must-revalidate")],
        )
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/healthz")
                .header(
                    IF_NONE_MATCH,
                    HeaderValue::from_str(&value).expect("readable"),
                )
                .body(Body::empty())
                .expect("request builds"),
        )
        .await
        .expect("serving the request");
        assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
        assert_eq!(response.headers()[ETAG], value);
        assert_eq!(
            response.headers()[CACHE_CONTROL],
            "no-cache, no-store, must-revalidate",
            "the cache directives survive the not-modified answer"
        );
        assert!(
            response.headers().get(CONTENT_TYPE).is_none(),
            "headers: {:?}",
            response.headers()
        );
        assert_eq!(
            response.headers().get(CONTENT_LENGTH),
            Some(&HeaderValue::from_static("0")),
            "the router re-declares the emptied body at the top level, and hyper drops \
             the field while encoding a 304, which the live leg measures"
        );
        let bytes = axum::body::to_bytes(response.into_body(), 512)
            .await
            .expect("readable body");
        assert!(bytes.is_empty(), "a 304 carries no payload");
    }

    #[tokio::test]
    async fn a_strong_or_wildcard_condition_still_answers_304() {
        let body = json!({"status":"ok"});
        let value = tag("/healthz", body.clone())
            .await
            .expect("etag set")
            .to_str()
            .expect("readable tag")
            .to_owned();
        let opaque = opaque_tag(&value).to_owned();
        for condition in [
            "*".to_string(),
            format!("\"{opaque}\""),
            format!("W/\"0-0\", \"{opaque}\""),
        ] {
            let response = app(body.clone(), Vec::new())
                .oneshot(
                    Request::builder()
                        .method(Method::GET)
                        .uri("/healthz")
                        .header(
                            IF_NONE_MATCH,
                            HeaderValue::from_str(&condition).expect("readable"),
                        )
                        .body(Body::empty())
                        .expect("request builds"),
                )
                .await
                .expect("serving the request");
            assert_eq!(
                response.status(),
                StatusCode::NOT_MODIFIED,
                "{condition} matches weakly against {value}"
            );
        }
    }

    #[tokio::test]
    async fn a_stale_condition_keeps_the_full_payload() {
        let body = json!({"status":"ok"});
        let response = app(body.clone(), Vec::new())
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/healthz")
                    .header(IF_NONE_MATCH, "W/\"1-aa\"")
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("serving the request");
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.headers().contains_key(ETAG));
        let bytes = axum::body::to_bytes(response.into_body(), 512)
            .await
            .expect("readable body");
        assert_eq!(
            String::from_utf8_lossy(&bytes),
            serde_json::to_string(&body).expect("serialisable")
        );
    }

    #[tokio::test]
    async fn a_write_method_never_answers_304() {
        let body = json!({"message":"Cannot POST /auth/nope"});
        let value = tag("/healthz", body.clone())
            .await
            .expect("etag set")
            .to_str()
            .expect("readable tag")
            .to_owned();
        let response = app(body, Vec::new())
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/healthz")
                    .header(
                        IF_NONE_MATCH,
                        HeaderValue::from_str(&value).expect("readable"),
                    )
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("serving the request");
        assert_eq!(
            response.status(),
            StatusCode::METHOD_NOT_ALLOWED,
            "the fixture only registers GET, and a write never short-circuits"
        );
    }
}
