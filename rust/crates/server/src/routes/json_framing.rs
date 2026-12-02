use std::pin::Pin;
use std::task::Context;
use std::task::Poll;

use axum::body::Body;
use axum::body::Bytes;
use axum::extract::Request;
use axum::http::header::CONTENT_LENGTH;
use axum::http::header::CONTENT_TYPE;
use axum::http::HeaderMap;
use axum::http::Method;
use axum::http::Response;
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::Error;
use http_body::Body as _;
use http_body::Frame;
use http_body::SizeHint;

const BARE_JSON: &str = "application/json";
const RAW_PLANES: &[&str] = &["/graphql", "/metadata"];

pub async fn json_body_framing(request: Request, next: Next) -> Response<Body> {
    let head = request.method() == Method::HEAD;
    let path = request.uri().path().to_owned();
    let (mut parts, body) = next.run(request).await.into_parts();
    if !written_by_raw_transport(
        &path,
        parts.status,
        &parts.headers,
        body.size_hint().exact(),
    ) {
        return Response::from_parts(parts, body);
    }
    parts.headers.remove(CONTENT_LENGTH);
    let payload = if head { Body::empty() } else { body };
    Response::from_parts(parts, streamed_without_length(payload))
}

pub fn streamed_without_length(body: Body) -> Body {
    Body::from_stream(body.into_data_stream())
}

pub fn declared_empty_body() -> Body {
    Body::new(DeclaredEmpty {
        inner: Box::pin(Body::empty()),
    })
}

struct DeclaredEmpty {
    inner: Pin<Box<Body>>,
}

impl http_body::Body for DeclaredEmpty {
    type Data = Bytes;
    type Error = Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        Pin::into_inner(self).inner.as_mut().poll_frame(cx)
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(0)
    }
}

fn written_by_raw_transport(
    path: &str,
    status: StatusCode,
    headers: &HeaderMap,
    declared_length: Option<u64>,
) -> bool {
    if matches!(status, StatusCode::NO_CONTENT | StatusCode::NOT_MODIFIED) {
        return false;
    }
    match headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
    {
        Some(value) => value.eq_ignore_ascii_case(BARE_JSON),
        None => declared_length == Some(0) && on_raw_plane(path),
    }
}

fn on_raw_plane(path: &str) -> bool {
    RAW_PLANES
        .iter()
        .any(|prefix| path == *prefix || path.starts_with(&format!("{prefix}/")))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::header::CONTENT_TYPE;
    use axum::http::header::ETAG;
    use axum::http::header::TRANSFER_ENCODING;
    use axum::http::HeaderName;
    use axum::http::HeaderValue;
    use axum::http::Method;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use axum::routing::any;
    use axum::Json;
    use axum::Router;
    use serde_json::json;
    use tower::ServiceExt;

    use super::*;

    const CHARSET_JSON: &str = "application/json; charset=utf-8";

    fn bare_leg() -> Response<Body> {
        let (mut parts, payload) = Json(json!({"errors": [{"message": "Unauthorized"}]}))
            .into_response()
            .into_parts();
        parts
            .headers
            .insert(CONTENT_TYPE, HeaderValue::from_static(BARE_JSON));
        Response::from_parts(parts, payload)
    }

    fn framework_leg() -> Response<Body> {
        let (mut parts, payload) = Json(json!({"status": "ok"})).into_response().into_parts();
        parts
            .headers
            .insert(CONTENT_TYPE, HeaderValue::from_static(CHARSET_JSON));
        parts
            .headers
            .insert(CONTENT_LENGTH, HeaderValue::from_static("15"));
        parts
            .headers
            .insert(ETAG, HeaderValue::from_static("W/\"10-aa\""));
        Response::from_parts(parts, payload)
    }

    fn app() -> Router {
        Router::new()
            .route("/graphql", any(|| async { bare_leg() }))
            .route("/graphql/nope", any(|| async { bare_leg() }))
            .route(
                "/rest/people",
                any(|| async { (StatusCode::FORBIDDEN, bare_leg()) }),
            )
            .route("/healthz", any(|| async { framework_leg() }))
            .route(
                "/metadata",
                any(|| async { (StatusCode::METHOD_NOT_ALLOWED, framework_leg()) }),
            )
            .route(
                "/metadata/nope",
                any(|| async { (StatusCode::NOT_FOUND, Body::empty()) }),
            )
            .route("/people", any(|| async { framework_leg() }))
            .layer(axum::middleware::from_fn(json_body_framing))
    }

    async fn leg(path: &str, method: Method) -> Response<Body> {
        app()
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
    async fn a_leg_written_without_the_serializer_gives_up_its_length() {
        for path in ["/graphql", "/graphql/nope", "/rest/people"] {
            let response = leg(path, Method::GET).await;
            assert_eq!(
                response.headers().get(CONTENT_LENGTH),
                None,
                "leg {path}: headers {:?}",
                response.headers()
            );
            assert_eq!(
                response.headers().get(TRANSFER_ENCODING),
                None,
                "leg {path}: the transport writes the encoding, not this layer"
            );
            assert_eq!(
                response.body().size_hint().exact(),
                None,
                "leg {path}: only an unmeasurable body is streamed by the transport"
            );
            let bytes = axum::body::to_bytes(response.into_body(), 512)
                .await
                .expect("readable body");
            assert_eq!(
                String::from_utf8_lossy(&bytes),
                serde_json::to_string(&json!({"errors": [{"message": "Unauthorized"}]}))
                    .expect("serialisable"),
                "leg {path} keeps the payload the reference sends"
            );
        }
    }

    #[tokio::test]
    async fn an_unmatched_path_on_a_raw_plane_keeps_its_empty_body_streamed() {
        let response = leg("/metadata/nope", Method::POST).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(response.headers().get(CONTENT_LENGTH).is_none());
        assert_eq!(response.body().size_hint().exact(), None);
        assert!(response
            .headers()
            .get(HeaderName::from_static("content-type"))
            .is_none());
    }

    #[tokio::test]
    async fn a_head_leg_on_a_raw_plane_declares_neither_length_nor_encoding() {
        let response = leg("/graphql", Method::HEAD).await;
        assert_eq!(
            response.headers().get(CONTENT_LENGTH),
            None,
            "the reference never declares a length for a head refusal"
        );
        assert_eq!(
            response.headers().get(TRANSFER_ENCODING),
            None,
            "a head answer carries no body to chunk"
        );
        let bytes = axum::body::to_bytes(response.into_body(), 512)
            .await
            .expect("readable body");
        assert!(bytes.is_empty(), "a head answer carries no payload");
    }

    #[tokio::test]
    async fn a_leg_serialised_by_the_framework_keeps_its_declared_length() {
        for (path, status) in [
            ("/healthz", StatusCode::OK),
            ("/metadata", StatusCode::METHOD_NOT_ALLOWED),
            ("/people", StatusCode::OK),
        ] {
            let response = leg(path, Method::GET).await;
            assert_eq!(response.status(), status, "leg {path}");
            assert_eq!(
                response.headers().get(CONTENT_LENGTH),
                Some(&HeaderValue::from_static("15")),
                "leg {path}"
            );
            assert_eq!(
                response.headers().get(TRANSFER_ENCODING),
                None,
                "leg {path}"
            );
            assert_eq!(response.body().size_hint().exact(), Some(15));
            assert_eq!(
                response.headers().get(ETAG),
                Some(&HeaderValue::from_static("W/\"10-aa\"")),
                "leg {path} keeps its validators"
            );
            let bytes = axum::body::to_bytes(response.into_body(), 512)
                .await
                .expect("readable body");
            assert_eq!(
                bytes.len(),
                15,
                "leg {path} declares the payload it carries"
            );
        }
    }
}
