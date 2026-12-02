use axum::extract::OriginalUri;
use axum::http::HeaderMap;
use axum::http::HeaderName;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use serde_json::json;

use crate::routes::discovery::env_optional;
use crate::routes::discovery::json_response;
use crate::routes::discovery::nest_not_found;

const CLOUDFLARE_WEBHOOK_SECRET: &str = "CLOUDFLARE_WEBHOOK_SECRET";
const CF_WEBHOOK_AUTH: HeaderName = HeaderName::from_static("cf-webhook-auth");

fn secret_matches(secret: &str, presented: Option<&str>) -> bool {
    let Some(presented) = presented.filter(|value| !value.is_empty()) else {
        return false;
    };
    let presented = presented.as_bytes();
    let expected = secret.as_bytes();

    if presented.len() != expected.len() {
        return false;
    }

    let mut difference = 0u8;
    for (observed, wanted) in presented.iter().zip(expected) {
        difference |= observed ^ wanted;
    }

    difference == 0
}

pub(crate) async fn custom_hostname_webhooks_route(
    method: Method,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Response {
    if method != Method::POST {
        return nest_not_found(&method, uri.path());
    }

    webhook_response(env_optional(CLOUDFLARE_WEBHOOK_SECRET).as_deref(), &headers)
}

fn webhook_response(secret: Option<&str>, headers: &HeaderMap) -> Response {
    let Some(secret) = secret else {
        return json_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            &json!({
                "message": "CLOUDFLARE_WEBHOOK_SECRET is not configured",
                "error": "Internal Server Error",
                "statusCode": 500,
            }),
        );
    };

    if !secret_matches(
        secret,
        headers
            .get(&CF_WEBHOOK_AUTH)
            .and_then(|value| value.to_str().ok()),
    ) {
        return json_response(
            StatusCode::FORBIDDEN,
            &json!({
                "message": "Forbidden resource",
                "error": "Forbidden",
                "statusCode": 403,
            }),
        );
    }

    (StatusCode::OK, Vec::new()).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::header::HeaderValue;
    use axum::http::header::CONTENT_TYPE;
    use axum::http::Uri;

    #[test]
    fn secret_compare_requires_equal_length_and_equal_bytes() {
        assert!(secret_matches("s3cr3t", Some("s3cr3t")));
        assert!(!secret_matches("s3cr3t", Some("s3cr3u")));
        assert!(!secret_matches("s3cr3t", Some("s3cr3")));
        assert!(!secret_matches("s3cr3t", Some("s3cr3tx")));
        assert!(!secret_matches("s3cr3t", Some("")));
        assert!(!secret_matches("s3cr3t", None));
    }

    #[tokio::test]
    async fn an_unconfigured_secret_answers_the_measured_500_body() {
        let response = webhook_response(None, &HeaderMap::new());

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let headers = response.headers().clone();
        assert_eq!(headers[CONTENT_TYPE], crate::routes::discovery::JSON_UTF8);
        let body = to_bytes(response.into_body(), 4_096).await.expect("body");

        assert_eq!(body.len(), 106);
        assert_eq!(
            String::from_utf8_lossy(&body),
            r#"{"message":"CLOUDFLARE_WEBHOOK_SECRET is not configured","error":"Internal Server Error","statusCode":500}"#
        );
    }

    #[tokio::test]
    async fn a_configured_secret_still_denies_a_mismatched_header() {
        for headers in [
            HeaderMap::new(),
            {
                let mut headers = HeaderMap::new();
                headers.insert(CF_WEBHOOK_AUTH.clone(), HeaderValue::from_static("wrong"));
                headers
            },
            {
                let mut headers = HeaderMap::new();
                headers.insert(CF_WEBHOOK_AUTH.clone(), HeaderValue::from_static(""));
                headers
            },
        ] {
            let response = webhook_response(Some("the-secret"), &headers);
            let status = response.status();
            let body = to_bytes(response.into_body(), 4_096).await.expect("body");

            assert_eq!(status, StatusCode::FORBIDDEN);
            assert_eq!(body.len(), 69);
        }
    }

    #[tokio::test]
    async fn a_matching_header_answers_an_empty_two_hundred() {
        let mut headers = HeaderMap::new();
        headers.insert(
            CF_WEBHOOK_AUTH.clone(),
            HeaderValue::from_static("the-secret"),
        );

        let response = webhook_response(Some("the-secret"), &headers);

        assert_eq!(response.status(), StatusCode::OK);
        assert!(to_bytes(response.into_body(), 4_096)
            .await
            .expect("body")
            .is_empty());
    }

    #[tokio::test]
    async fn a_get_answers_the_nest_not_found_shape() {
        let response = custom_hostname_webhooks_route(
            Method::GET,
            HeaderMap::new(),
            OriginalUri(Uri::from_static("/cloudflare/custom-hostname-webhooks")),
        )
        .await;

        let body = to_bytes(response.into_body(), 4_096).await.expect("body");

        assert_eq!(body.len(), 98);
    }
}
