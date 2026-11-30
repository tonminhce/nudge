use redis::aio::MultiplexedConnection;
use serde_json::{json, Map, Value};

pub use crate::throttler::throttled_cache_key;
pub use crate::throttler::SpeedBucketOutcome;

use crate::throttler::bucket_configs_json;
use crate::throttler::build_speed_bucket_key;
use crate::throttler::try_consume_token_buckets;
use crate::throttler::CounterScope;
use crate::throttler::TokenBucketConfig;

pub const WEBHOOK_CALL_RATE_LIMITING_TTL_IN_MS: u64 = 60_000;
pub const WEBHOOK_CALL_RATE_LIMITING_LIMIT: u64 = 60;

pub fn webhook_speed_bucket_key(workspace_id: &str) -> String {
    build_speed_bucket_key(
        CounterScope::PerWorkspace,
        workspace_id,
        "WEBHOOK",
        "WEBHOOK_CALL",
        "workspace",
        None,
        WEBHOOK_CALL_RATE_LIMITING_TTL_IN_MS.div_ceil(1_000),
    )
}

pub fn bucket_config_json(window_ms: u64, limit: u64) -> String {
    bucket_configs_json(&[TokenBucketConfig {
        burst: limit,
        refill_per_window: limit,
        window_ms,
    }])
}

pub async fn admit_webhook_event(
    connection: &mut MultiplexedConnection,
    workspace_id: &str,
    requested: u64,
) -> Result<SpeedBucketOutcome, redis::RedisError> {
    if requested == 0 {
        return Ok(SpeedBucketOutcome {
            admitted_count: 0,
            exhausted_bucket_position: 0,
            retry_after_ms: 0,
        });
    }

    try_consume_token_buckets(
        connection,
        &[throttled_cache_key(&webhook_speed_bucket_key(workspace_id))],
        requested,
        &bucket_config_json(
            WEBHOOK_CALL_RATE_LIMITING_TTL_IN_MS,
            WEBHOOK_CALL_RATE_LIMITING_LIMIT,
        ),
        true,
    )
    .await
}

pub async fn admit_webhook_event_count(
    connection: &mut MultiplexedConnection,
    workspace_id: &str,
    requested: u64,
) -> Result<u64, redis::RedisError> {
    Ok(admit_webhook_event(connection, workspace_id, requested)
        .await?
        .admitted_count)
}

pub fn slice_admitted_events<T>(events: Vec<T>, admitted_count: u64) -> Vec<T> {
    events.into_iter().take(admitted_count as usize).collect()
}

pub fn build_webhook_response_event_properties(
    url: &str,
    webhook_id: &str,
    event_name: &str,
    success: bool,
    status: Option<u16>,
    error: Option<&str>,
) -> Value {
    let mut properties = Map::new();

    if success {
        if let Some(status) = status {
            properties.insert("status".to_string(), json!(status));
        }

        properties.insert("success".to_string(), json!(success));
    } else {
        properties.insert("success".to_string(), json!(success));
    }

    properties.insert("url".to_string(), json!(url));
    properties.insert("webhookId".to_string(), json!(webhook_id));
    properties.insert("eventName".to_string(), json!(event_name));

    if !success {
        if let Some(status) = status {
            properties.insert("status".to_string(), json!(status));
        }

        if let Some(error) = error {
            properties.insert("error".to_string(), json!(error));
        }
    }

    Value::Object(properties)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_bucket_key_uses_absent_spender_marker() {
        assert_eq!(
            webhook_speed_bucket_key("7c9e6679-7425-40de-944b-e07fc1f90ae7"),
            "{7c9e6679-7425-40de-944b-e07fc1f90ae7}:speed:WEBHOOK:WEBHOOK_CALL:workspace:-:60"
        );
    }

    #[test]
    fn cache_key_carries_token_bucket_prefix() {
        assert_eq!(
            throttled_cache_key("bucket"),
            "token-bucket:bucket".to_string()
        );
    }

    #[test]
    fn bucket_config_matches_upstream_shape() {
        assert_eq!(
            bucket_config_json(60_000, 60),
            "[{\"burst\":60,\"refill\":60,\"windowMs\":60000}]"
        );
    }

    #[test]
    fn slice_admitted_keeps_prefix_of_events() {
        let events: Vec<u32> = (0..25).collect();
        let admitted = slice_admitted_events(events, 3);

        assert_eq!(admitted, vec![0, 1, 2]);
    }

    #[test]
    fn webhook_response_properties_follow_upstream_shape() {
        let properties = build_webhook_response_event_properties(
            "https://example.com/hook",
            "webhook-1",
            "person.created",
            false,
            Some(500),
            None,
        );

        assert_eq!(
            serde_json::to_string(&properties).unwrap(),
            "{\"success\":false,\"url\":\"https://example.com/hook\",\"webhookId\":\"webhook-1\",\"eventName\":\"person.created\",\"status\":500}"
        );
    }

    #[test]
    fn webhook_response_success_variant_leads_with_status() {
        let properties = build_webhook_response_event_properties(
            "https://example.com/hook",
            "webhook-1",
            "person.created",
            true,
            Some(204),
            None,
        );

        assert_eq!(
            serde_json::to_string(&properties).unwrap(),
            "{\"status\":204,\"success\":true,\"url\":\"https://example.com/hook\",\"webhookId\":\"webhook-1\",\"eventName\":\"person.created\"}"
        );
    }

    #[test]
    fn webhook_response_error_variant_carries_message_and_no_status() {
        let properties = build_webhook_response_event_properties(
            "https://example.com/hook",
            "webhook-1",
            "person.created",
            false,
            None,
            Some("timeout"),
        );

        assert_eq!(
            serde_json::to_string(&properties).unwrap(),
            "{\"success\":false,\"url\":\"https://example.com/hook\",\"webhookId\":\"webhook-1\",\"eventName\":\"person.created\",\"error\":\"timeout\"}"
        );
    }
}
