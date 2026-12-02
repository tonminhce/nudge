use axum::extract::OriginalUri;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;
use serde_json::Value;

use super::json_response;
use super::nest_not_found;

pub(crate) fn forbidden_body() -> Value {
    json!({
        "message": "Forbidden resource",
        "error": "Forbidden",
        "statusCode": 403,
    })
}

fn forbidden_resource() -> Response {
    json_response(StatusCode::FORBIDDEN, &forbidden_body())
}

pub(crate) async fn credits_route(method: Method, OriginalUri(uri): OriginalUri) -> Response {
    if method == Method::GET {
        forbidden_resource()
    } else {
        nest_not_found(&method, uri.path())
    }
}

pub(crate) async fn charge_route(method: Method, OriginalUri(uri): OriginalUri) -> Response {
    if method == Method::POST {
        forbidden_resource()
    } else {
        nest_not_found(&method, uri.path())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::header::CACHE_CONTROL;
    use axum::http::header::CONTENT_TYPE;
    use axum::http::header::VARY;
    use serde_json::Value as Json;

    async fn read(response: Response) -> (u16, Json) {
        let status = response.status().as_u16();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn credits_and_charge_forbid_without_an_application_token() {
        let response = forbidden_resource();
        assert_eq!(
            response.headers()[CONTENT_TYPE],
            "application/json; charset=utf-8"
        );
        assert_eq!(response.headers()[VARY], "Origin");
        assert!(response.headers().get(CACHE_CONTROL).is_none());
        assert!(response.headers().get(axum::http::header::ALLOW).is_none());
        let (status, body) = read(response).await;
        assert_eq!(status, 403);
        assert_eq!(body, forbidden_body());
        assert_eq!(body["message"], "Forbidden resource");
        assert_eq!(body["error"], "Forbidden");
        assert_eq!(body["statusCode"], 403);
    }

    #[tokio::test]
    async fn method_mismatch_reports_the_nest_cannot_shape() {
        let (status, body) = read(nest_not_found(&Method::POST, "/app/billing/credits")).await;
        assert_eq!(status, 404);
        assert_eq!(body["message"], "Cannot POST /app/billing/credits");
        assert_eq!(body["error"], "Not Found");
        assert_eq!(body["statusCode"], 404);
    }
}
