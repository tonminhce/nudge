use axum::http::StatusCode;
use axum::response::Response;
use serde_json::json;
use uuid::Uuid;

use crate::routes::discovery::json_response;
use crate::state::AppState;
use crate::throttler::TokenBucketConfig;
use crate::throttler::bucket_configs_json;
use crate::throttler::throttled_cache_key;
use crate::throttler::try_consume_token_buckets;

use super::APP_BILLING_THROTTLE_LIMIT;
use super::APP_BILLING_THROTTLE_TTL_MS;

pub const CREDITS_BUCKET: &str = "credits";
pub const CHARGE_BUCKET: &str = "charge";
const THROTTLE_SCRIPT_NAME: &str = "throttler:try-consume-token-buckets";
const TOKENS_PER_REQUEST: u64 = 1;

pub fn throttle_key(workspace_id: Uuid, application_id: Uuid, bucket: &str) -> String {
    format!("{workspace_id}-{application_id}-app-billing-{bucket}")
}

pub fn bucket_configs() -> Vec<TokenBucketConfig> {
    vec![TokenBucketConfig {
        burst: APP_BILLING_THROTTLE_LIMIT,
        refill_per_window: APP_BILLING_THROTTLE_LIMIT,
        window_ms: APP_BILLING_THROTTLE_TTL_MS,
    }]
}

fn limit_reached_message() -> String {
    format!("Limit reached ({APP_BILLING_THROTTLE_LIMIT} tokens per {APP_BILLING_THROTTLE_TTL_MS} ms)")
}

fn script_failure(reason: &str) -> Response {
    tracing::error!(reason, "app billing throttler script failed");
    json_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        &json!(format!(
            "Cache script \"{THROTTLE_SCRIPT_NAME}\" failed: {reason}"
        )),
    )
}

pub(crate) async fn throttle_or_throw(
    state: &AppState,
    workspace_id: Uuid,
    application_id: Uuid,
    bucket: &str,
) -> Result<(), Response> {
    let key = throttled_cache_key(&throttle_key(workspace_id, application_id, bucket));
    let configs = bucket_configs_json(&bucket_configs());
    let mut connection = match state.redis.get_multiplexed_async_connection().await {
        Ok(connection) => connection,
        Err(error) => return Err(script_failure(&error.to_string())),
    };
    let outcome = match try_consume_token_buckets(
        &mut connection,
        std::slice::from_ref(&key),
        TOKENS_PER_REQUEST,
        &configs,
        false,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(error) => return Err(script_failure(&error.to_string())),
    };

    if outcome.admitted() && outcome.admitted_count == TOKENS_PER_REQUEST {
        return Ok(());
    }

    Err(json_response(
        StatusCode::INTERNAL_SERVER_ERROR,
        &json!(limit_reached_message()),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_throttle_key_names_the_billing_bucket_of_each_route() {
        let workspace_id = Uuid::parse_str("6f1a9d3e-2b4c-4d5e-8f70-112233445566").expect("uuid");
        let application_id = Uuid::parse_str("7a2b0e4f-3c5d-4e6f-9081-223344556677").expect("uuid");

        assert_eq!(
            throttle_key(workspace_id, application_id, CREDITS_BUCKET),
            "6f1a9d3e-2b4c-4d5e-8f70-112233445566-7a2b0e4f-3c5d-4e6f-9081-223344556677-app-billing-credits"
        );
        assert_eq!(
            throttle_key(workspace_id, application_id, CHARGE_BUCKET),
            "6f1a9d3e-2b4c-4d5e-8f70-112233445566-7a2b0e4f-3c5d-4e6f-9081-223344556677-app-billing-charge"
        );
    }

    #[test]
    fn the_bucket_carries_the_measured_capacity_and_window() {
        assert_eq!(
            bucket_configs_json(&bucket_configs()),
            "[{\"burst\":1000,\"refill\":1000,\"windowMs\":60000}]"
        );
    }

    #[tokio::test]
    async fn a_denied_bucket_answers_the_measured_nest_string_body() {
        let response = json_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            &json!(limit_reached_message()),
        );

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            response.headers()[axum::http::header::CONTENT_TYPE],
            "application/json; charset=utf-8"
        );
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("read body")
            .to_vec();

        assert_eq!(
            String::from_utf8(bytes).expect("utf8 body"),
            "\"Limit reached (1000 tokens per 60000 ms)\""
        );
    }
}
