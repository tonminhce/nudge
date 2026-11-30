use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use axum::http::header::HeaderName;
use axum::http::header::HeaderValue;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::Json;
use serde_json::json;
use serde_json::Value;

use crate::metadata::api::errors::GraphQlError;

use super::RateLimitError;
use super::RATE_LIMITED;
use super::USER_FRIENDLY_MESSAGE;

pub const RETRY_AFTER_HEADER: &str = "retry-after";
pub const RATE_LIMIT_LIMIT_HEADER: &str = "x-ratelimit-limit";
pub const RATE_LIMIT_REMAINING_HEADER: &str = "x-ratelimit-remaining";
pub const RATE_LIMIT_RESET_HEADER: &str = "x-ratelimit-reset";
pub const SERVICE_UNAVAILABLE: &str = "SERVICE_UNAVAILABLE";
pub const UNAVAILABLE_MESSAGE: &str =
    "The rate limit service is temporarily unavailable, please retry.";

pub fn retry_after_seconds(retry_after_ms: u64) -> u64 {
    retry_after_ms.div_ceil(1_000).max(1)
}

pub fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

pub fn scope_json(error: &RateLimitError) -> Value {
    json!({
        "spenderType": error.exhausted.spender_type.as_str(),
        "spenderId": error.exhausted.spender_id,
        "operationType": error.exhausted.operation_type,
    })
}

pub fn graphql_extensions(error: &RateLimitError) -> Value {
    json!({
        "subCode": RATE_LIMITED,
        "userFriendlyMessage": USER_FRIENDLY_MESSAGE,
        "limitKind": error.exhausted.limit_kind,
        "exhaustedKind": error.exhausted.exhausted_kind,
        "limit": error.exhausted.limit_value,
        "remaining": error.exhausted.remaining,
        "periodCount": error.exhausted.period_count,
        "periodUnit": error.exhausted.period_unit,
        "retryAfterMs": error.exhausted.retry_after_ms,
        "scope": scope_json(error),
    })
}

pub fn graphql_error(error: &RateLimitError) -> GraphQlError {
    GraphQlError::new(error.message.clone(), RATE_LIMITED)
        .with_extensions(graphql_extensions(error))
}

pub fn graphql_denial_response(error: &RateLimitError) -> Response {
    let payload = json!({
        "errors": [graphql_error(error).to_json()],
    });

    (StatusCode::OK, Json(payload)).into_response()
}

pub fn rest_body(error: &RateLimitError, retry_after_seconds: u64) -> Value {
    json!({
        "statusCode": StatusCode::TOO_MANY_REQUESTS.as_u16(),
        "error": RATE_LIMITED,
        "messages": [error.message.clone()],
        "limitKind": error.exhausted.limit_kind,
        "exhaustedKind": error.exhausted.exhausted_kind,
        "scope": scope_json(error),
        "limit": error.exhausted.limit_value,
        "remaining": error.exhausted.remaining,
        "periodCount": error.exhausted.period_count,
        "periodUnit": error.exhausted.period_unit,
        "retryAfterSeconds": retry_after_seconds,
    })
}

pub fn rest_denial_response(error: &RateLimitError) -> Response {
    let retry_after = retry_after_seconds(error.exhausted.retry_after_ms);
    let reset = unix_seconds() + retry_after;

    let headers = [
        (
            HeaderName::from_static(RETRY_AFTER_HEADER),
            HeaderValue::from(retry_after),
        ),
        (
            HeaderName::from_static(RATE_LIMIT_LIMIT_HEADER),
            HeaderValue::from(error.exhausted.limit_value),
        ),
        (
            HeaderName::from_static(RATE_LIMIT_REMAINING_HEADER),
            HeaderValue::from(error.exhausted.remaining),
        ),
        (
            HeaderName::from_static(RATE_LIMIT_RESET_HEADER),
            HeaderValue::from(reset),
        ),
    ];

    (
        StatusCode::TOO_MANY_REQUESTS,
        headers,
        Json(rest_body(error, retry_after)),
    )
        .into_response()
}

pub fn graphql_unavailable_response() -> Response {
    let error = GraphQlError::new(UNAVAILABLE_MESSAGE.to_string(), SERVICE_UNAVAILABLE);
    let payload = json!({
        "errors": [error.to_json()],
    });

    (StatusCode::SERVICE_UNAVAILABLE, Json(payload)).into_response()
}

pub fn rest_unavailable_response() -> Response {
    let body = json!({
        "statusCode": StatusCode::SERVICE_UNAVAILABLE.as_u16(),
        "error": SERVICE_UNAVAILABLE,
        "messages": [UNAVAILABLE_MESSAGE],
    });

    (StatusCode::SERVICE_UNAVAILABLE, Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api_rate_limit::ExhaustedScope;
    use crate::api_rate_limit::SpenderType;

    fn error(retry_after_ms: u64) -> RateLimitError {
        RateLimitError {
            message: "Rate limit exceeded for apiKey: 100 requests per 1s.".to_string(),
            exhausted: ExhaustedScope {
                limit_kind: "speed",
                exhausted_kind: "limit",
                spender_type: SpenderType::ApiKey,
                spender_id: Some("key-1".to_string()),
                operation_type: "API_REQUEST",
                limit_value: 100,
                burst_value: 100,
                remaining: 0,
                period_count: 1,
                period_unit: "second",
                retry_after_ms,
                is_default: true,
            },
        }
    }

    #[test]
    fn retry_after_rounds_up_to_whole_seconds() {
        assert_eq!(retry_after_seconds(1), 1);
        assert_eq!(retry_after_seconds(1_000), 1);
        assert_eq!(retry_after_seconds(1_001), 2);
        assert_eq!(retry_after_seconds(2_500), 3);
    }

    #[test]
    fn retry_after_never_answers_zero() {
        assert_eq!(retry_after_seconds(0), 1);
    }

    #[test]
    fn the_graphql_extensions_name_the_exhausted_scope() {
        let extensions = graphql_error(&error(1_500)).to_json();

        assert_eq!(extensions["extensions"]["code"], "RATE_LIMITED");
        assert_eq!(extensions["extensions"]["subCode"], "RATE_LIMITED");
        assert_eq!(extensions["extensions"]["limitKind"], "speed");
        assert_eq!(extensions["extensions"]["exhaustedKind"], "limit");
        assert_eq!(extensions["extensions"]["limit"], 100);
        assert_eq!(extensions["extensions"]["remaining"], 0);
        assert_eq!(extensions["extensions"]["periodCount"], 1);
        assert_eq!(extensions["extensions"]["periodUnit"], "second");
        assert_eq!(extensions["extensions"]["retryAfterMs"], 1_500);
        assert_eq!(extensions["extensions"]["scope"]["spenderType"], "apiKey");
        assert_eq!(extensions["extensions"]["scope"]["spenderId"], "key-1");
        assert_eq!(
            extensions["extensions"]["scope"]["operationType"],
            "API_REQUEST"
        );
        assert_eq!(
            extensions["extensions"]["userFriendlyMessage"],
            "Rate limit reached. Please try again later."
        );
    }

    #[test]
    fn the_graphql_denial_answers_two_hundred_with_the_error_in_the_body() {
        let response = graphql_denial_response(&error(1_000));

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[test]
    fn the_rest_body_follows_the_upstream_shape() {
        let body = rest_body(&error(1_000), 1);

        assert_eq!(body["statusCode"], 429);
        assert_eq!(body["error"], "RATE_LIMITED");
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        assert_eq!(body["limitKind"], "speed");
        assert_eq!(body["exhaustedKind"], "limit");
        assert_eq!(body["limit"], 100);
        assert_eq!(body["remaining"], 0);
        assert_eq!(body["periodCount"], 1);
        assert_eq!(body["periodUnit"], "second");
        assert_eq!(body["retryAfterSeconds"], 1);
        assert_eq!(body["scope"]["spenderType"], "apiKey");
    }

    #[test]
    fn the_rest_denial_answers_the_rate_limit_headers() {
        let response = rest_denial_response(&error(1_000));
        let headers = response.headers();

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(headers.get(RETRY_AFTER_HEADER).unwrap(), "1");
        assert_eq!(headers.get(RATE_LIMIT_LIMIT_HEADER).unwrap(), "100");
        assert_eq!(headers.get(RATE_LIMIT_REMAINING_HEADER).unwrap(), "0");
        assert!(
            headers
                .get(RATE_LIMIT_RESET_HEADER)
                .unwrap()
                .to_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
                > 0
        );
    }
}
