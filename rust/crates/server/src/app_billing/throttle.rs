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

#[cfg(test)]
mod redis_tests {
    use super::*;
    use crate::app_billing::test_support::redis_only_state;
    use crate::app_billing::test_support::test_redis_url;
    use crate::app_billing::APP_BILLING_THROTTLE_TTL_MS;
    use crate::state::AppState;

    fn state() -> Option<AppState> {
        let redis_url = test_redis_url()?;

        Some(redis_only_state(&redis_url))
    }

    async fn connection(state: &AppState) -> redis::aio::MultiplexedConnection {
        state
            .redis
            .get_multiplexed_async_connection()
            .await
            .expect("the test redis answers")
    }

    async fn server_time_ms(state: &AppState) -> i64 {
        let (seconds, micros): (i64, i64) = redis::cmd("TIME")
            .query_async(&mut connection(state).await)
            .await
            .expect("the test redis clock");

        seconds * 1000 + micros / 1000
    }

    async fn stored_tokens(state: &AppState, key: &str) -> Option<String> {
        redis::Cmd::hget(throttled_cache_key(key), "t")
            .query_async(&mut connection(state).await)
            .await
            .expect("reading the bucket")
    }

    async fn drop_bucket(state: &AppState, key: &str) {
        let _: u64 = redis::Cmd::del(throttled_cache_key(key))
            .query_async(&mut connection(state).await)
            .await
            .expect("dropping the bucket");
    }

    #[tokio::test]
    async fn a_fresh_bucket_starts_at_the_measured_capacity_and_consumes_one_token() {
        let Some(state) = state() else { return; };
        let (workspace_id, application_id) = (Uuid::new_v4(), Uuid::new_v4());
        let key = throttle_key(workspace_id, application_id, CREDITS_BUCKET);

        throttle_or_throw(&state, workspace_id, application_id, CREDITS_BUCKET)
            .await
            .expect("the first request of a fresh bucket is admitted");

        let stored = stored_tokens(&state, &key).await.expect("the bucket hash");
        let tokens: f64 = stored.parse().expect("a numeric token count");

        assert!(
            (APP_BILLING_THROTTLE_LIMIT as f64 - 1.0 - tokens).abs() < 1.0,
            "the fresh bucket starts at the {APP_BILLING_THROTTLE_LIMIT}-token burst: {stored}"
        );

        let ttl: i64 = redis::Cmd::pexpire(throttled_cache_key(&key))
            .query_async(&mut connection(&state).await)
            .await
            .expect("reading the bucket ttl");

        assert!(ttl > 0 && ttl <= APP_BILLING_THROTTLE_TTL_MS as i64);
        drop_bucket(&state, &key).await;
    }

    #[tokio::test]
    async fn an_emptied_bucket_answers_the_denial_at_the_boundary() {
        let Some(state) = state() else { return; };
        let (workspace_id, application_id) = (Uuid::new_v4(), Uuid::new_v4());
        let key = throttle_key(workspace_id, application_id, CREDITS_BUCKET);
        let physical = throttled_cache_key(&key);
        let _: u64 = redis::Cmd::hset(&physical, "t", "0")
            .hset(&physical, "ts", server_time_ms(&state).await.to_string())
            .query_async(&mut connection(&state).await)
            .await
            .expect("emptying the bucket");

        let denial = throttle_or_throw(&state, workspace_id, application_id, CREDITS_BUCKET)
            .await
            .expect_err("an emptied bucket refuses");

        assert_eq!(denial.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = axum::body::to_bytes(denial.into_body(), usize::MAX)
            .await
            .expect("read body")
            .to_vec();

        assert_eq!(
            String::from_utf8(bytes).expect("utf8 body"),
            "\"Limit reached (1000 tokens per 60000 ms)\""
        );
        drop_bucket(&state, &key).await;
    }

    #[tokio::test]
    async fn an_emptied_credits_bucket_leaves_the_charge_bucket_open() {
        let Some(state) = state() else { return; };
        let (workspace_id, application_id) = (Uuid::new_v4(), Uuid::new_v4());
        let credits = throttle_key(workspace_id, application_id, CREDITS_BUCKET);
        let charge = throttle_key(workspace_id, application_id, CHARGE_BUCKET);
        let physical = throttled_cache_key(&credits);
        let now_ms = server_time_ms(&state).await;
        let _: u64 = redis::Cmd::hset(&physical, "t", "0")
            .hset(&physical, "ts", now_ms.to_string())
            .query_async(&mut connection(&state).await)
            .await
            .expect("emptying the credits bucket");

        assert!(
            throttle_or_throw(&state, workspace_id, application_id, CREDITS_BUCKET)
                .await
                .is_err(),
            "the credits bucket was emptied"
        );
        throttle_or_throw(&state, workspace_id, application_id, CHARGE_BUCKET)
            .await
            .expect("the charge route carries its own bucket");
        assert!(stored_tokens(&state, &credits)
            .await
            .is_some_and(|tokens| tokens == "0"));

        let charge_tokens: f64 = stored_tokens(&state, &charge)
            .await
            .expect("the charge bucket exists")
            .parse()
            .expect("a numeric token count");

        assert!(charge_tokens > 998.0, "the charge bucket kept its own burst: {charge_tokens}");

        drop_bucket(&state, &credits).await;
        drop_bucket(&state, &charge).await;
    }

    #[tokio::test]
    async fn a_denied_leg_still_leaves_the_principal_checks_intact() {
        let Some(state) = state() else { return; };
        let (workspace_id, application_id) = (Uuid::new_v4(), Uuid::new_v4());
        let key = throttle_key(workspace_id, application_id, CHARGE_BUCKET);
        let physical = throttled_cache_key(&key);
        let now_ms = server_time_ms(&state).await;
        let _: u64 = redis::Cmd::hset(&physical, "t", "1")
            .hset(&physical, "ts", now_ms.to_string())
            .query_async(&mut connection(&state).await)
            .await
            .expect("seeding a single token");

        throttle_or_throw(&state, workspace_id, application_id, CHARGE_BUCKET)
            .await
            .expect("the remaining token is admitted");
        assert!(
            throttle_or_throw(&state, workspace_id, application_id, CHARGE_BUCKET)
                .await
                .is_err(),
            "the request after the last token is refused"
        );

        drop_bucket(&state, &key).await;
    }
}
