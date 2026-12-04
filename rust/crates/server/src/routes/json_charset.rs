use axum::body::Body;
use axum::extract::Request;
use axum::http::header::CONTENT_TYPE;
use axum::http::StatusCode;
use axum::http::{HeaderValue, Response};
use axum::middleware::Next;

pub(crate) const CHARSET_JSON: &str = "application/json; charset=utf-8";
const BARE_JSON: &str = "application/json";

#[derive(Clone, Copy)]
pub(crate) struct BareContentType;

pub(crate) fn mark_bare_content_type(mut response: Response<Body>) -> Response<Body> {
    response.extensions_mut().insert(BareContentType);
    response
}

fn graphql_plane(path: &str) -> bool {
    path == "/graphql" || path.starts_with("/graphql/")
}

fn keeps_bare_content_type(path: &str, status: StatusCode) -> bool {
    path.strip_prefix("/rest/").is_some_and(|tail| {
        !tail.is_empty() && matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN)
    })
}

fn carries_charset_json(response: &Response<Body>) -> bool {
    response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case(CHARSET_JSON))
}

pub async fn json_content_charset(request: Request, next: Next) -> Response<Body> {
    let path = request.uri().path().to_owned();
    let mut response = next.run(request).await;
    if graphql_plane(&path) {
        if carries_charset_json(&response) {
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static(BARE_JSON));
        }
        return response;
    }
    if keeps_bare_content_type(&path, response.status())
        || response.extensions().get::<BareContentType>().is_some()
    {
        return response;
    }
    let bare = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case(BARE_JSON));
    if bare {
        response
            .headers_mut()
            .insert(CONTENT_TYPE, HeaderValue::from_static(CHARSET_JSON));
    }
    response
}

#[cfg(test)]
mod tests {
    use axum::http::Method;
    use axum::response::IntoResponse;
    use axum::routing::get;
    use axum::Json;
    use axum::Router;
    use serde_json::json;
    use tower::ServiceExt;

    use super::*;

    fn app() -> Router {
        let payload = || async { Json(json!({ "ok": true })) };
        let refusal = || async { (StatusCode::FORBIDDEN, Json(json!({ "ok": true }))) };
        let marked = || async {
            mark_bare_content_type(
                (
                    StatusCode::OK,
                    [(CONTENT_TYPE, BARE_JSON)],
                    Json(json!({ "ok": true })),
                )
                    .into_response(),
            )
        };
        let stamped = || async {
            (
                StatusCode::OK,
                [(CONTENT_TYPE, CHARSET_JSON)],
                Json(json!({ "ok": true })),
            )
                .into_response()
        };
        Router::new()
            .route("/healthz", get(payload))
            .route("/graphql", get(payload))
            .route("/graphql/nope", get(payload))
            .route("/graphql/stamped", get(stamped))
            .route("/graphql/nested/stamped", get(stamped))
            .route("/metadata", get(payload))
            .route("/metadata/stamped", get(stamped))
            .route("/metadata/rejection", get(marked))
            .route("/rest", get(payload))
            .route("/rest/", get(payload))
            .route("/rest/people", get(refusal))
            .route("/rest/companies", get(payload))
            .route("/people", get(payload))
            .layer(axum::middleware::from_fn(json_content_charset))
    }

    async fn content_type(path: &str) -> String {
        let response = app()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri(path)
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("serving the request");
        response.headers()[CONTENT_TYPE]
            .to_str()
            .expect("readable header")
            .to_owned()
    }

    #[tokio::test]
    async fn the_graphql_plane_and_the_rest_authorisation_refusal_keep_a_bare_content_type() {
        for path in ["/graphql", "/graphql/nope", "/rest/people"] {
            assert_eq!(content_type(path).await, BARE_JSON, "leg {path}");
        }
    }

    #[tokio::test]
    async fn the_graphql_plane_answers_the_bare_content_type_even_when_its_writer_stamps_a_charset()
    {
        for path in ["/graphql/stamped", "/graphql/nested/stamped"] {
            assert_eq!(
                content_type(path).await,
                BARE_JSON,
                "leg {path}: the reference answers the core plane with bare application/json on every leg, \
                 so a core response whose writer stamped the utf-8 charset must be rewritten here"
            );
        }
        assert_eq!(
            content_type("/metadata/stamped").await,
            CHARSET_JSON,
            "the reference answers a metadata success with the utf-8 charset, so the core rule must stay plane scoped"
        );
    }

    #[tokio::test]
    async fn a_marked_writer_leg_keeps_the_bare_content_type() {
        assert_eq!(
            content_type("/metadata/rejection").await,
            BARE_JSON,
            "the reference answers a rejected metadata credential with bare application/json, so a writer that marks its answer must not be rewritten here"
        );
    }

    #[tokio::test]
    async fn every_other_json_leg_carries_the_utf8_charset() {
        for path in [
            "/healthz",
            "/metadata",
            "/people",
            "/rest",
            "/rest/",
            "/rest/companies",
        ] {
            assert_eq!(content_type(path).await, CHARSET_JSON, "leg {path}");
        }
    }
}
