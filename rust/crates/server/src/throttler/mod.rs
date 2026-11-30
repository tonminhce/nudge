use redis::aio::MultiplexedConnection;
use redis::Script;
use serde_json::json;
use serde_json::Value;

pub const TOKEN_BUCKET_THROTTLE_KEY_PREFIX: &str = "token-bucket";
pub const TOKEN_BUCKETS_ALLOW_PARTIAL_ARG: &str = "1";
pub const TOKEN_BUCKETS_DENY_PARTIAL_ARG: &str = "0";
pub const ABSENT_SPENDER: &str = "-";
pub const SERVER_SCOPE: &str = "server";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CounterScope {
    PerWorkspace,
    CrossWorkspace,
}

pub const TRY_CONSUME_TOKEN_BUCKETS_SCRIPT: &str = r###"
local requestedCost = tonumber(ARGV[1])
local buckets = cjson.decode(ARGV[2])
local allowPartial = ARGV[3] == '1'

if #buckets ~= #KEYS then
  return redis.error_reply(
    'try-consume-token-buckets: ' .. #KEYS .. ' keys but ' .. #buckets .. ' bucket configs'
  )
end

local now = redis.call('TIME')
local nowMs = tonumber(now[1]) * 1000 + math.floor(tonumber(now[2]) / 1000)
local available = {}
local exhaustedIndex = 0
local retryAfterMs = 0
local admittedCost = requestedCost

for i = 1, #KEYS do
  local bucket = buckets[i]
  local state = redis.call('HMGET', KEYS[i], 't', 'ts')
  local tokens = tonumber(state[1])
  local lastRefillAt = tonumber(state[2])

  if tokens == nil or lastRefillAt == nil then
    tokens = bucket.burst
    lastRefillAt = nowMs
  end

  local elapsed = nowMs - lastRefillAt
  if elapsed < 0 then elapsed = 0 end

  local refilled = tokens + (elapsed * bucket.refill / bucket.windowMs)
  if refilled > bucket.burst then refilled = bucket.burst end
  available[i] = refilled

  local bucketAdmittedCost = math.floor(refilled)
  if bucketAdmittedCost > requestedCost then bucketAdmittedCost = requestedCost end
  if bucketAdmittedCost < admittedCost then admittedCost = bucketAdmittedCost end

  if bucketAdmittedCost < requestedCost then
    local bucketRetryAfterMs = math.ceil((requestedCost - refilled) * bucket.windowMs / bucket.refill)

    if exhaustedIndex == 0 then
      exhaustedIndex = i
    end

    if bucketRetryAfterMs > retryAfterMs then
      retryAfterMs = bucketRetryAfterMs
    end
  end
end

if not allowPartial and exhaustedIndex > 0 then
  admittedCost = 0
end

if admittedCost <= 0 then
  return { 0, exhaustedIndex, retryAfterMs }
end

for i = 1, #KEYS do
  local bucket = buckets[i]
  redis.call('HSET', KEYS[i], 't', tostring(available[i] - admittedCost), 'ts', tostring(nowMs))
  redis.call('PEXPIRE', KEYS[i], math.ceil(bucket.burst / bucket.refill * bucket.windowMs))
end

return { admittedCost, exhaustedIndex, retryAfterMs }
"###;

#[derive(Debug, Clone, Copy)]
pub struct TokenBucketConfig {
    pub burst: u64,
    pub refill_per_window: u64,
    pub window_ms: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct SpeedBucketOutcome {
    pub admitted_count: u64,
    pub exhausted_bucket_position: u64,
    pub retry_after_ms: u64,
}

impl SpeedBucketOutcome {
    pub fn admitted(&self) -> bool {
        self.exhausted_bucket_position == 0
    }
}

pub fn build_speed_bucket_key(
    counter_scope: CounterScope,
    workspace_id: &str,
    resource_type: &str,
    operation_type: &str,
    spender_type: &str,
    spender_id: Option<&str>,
    window_seconds: u64,
) -> String {
    let scope = match counter_scope {
        CounterScope::CrossWorkspace => SERVER_SCOPE,
        CounterScope::PerWorkspace => workspace_id,
    };

    format!(
        "{{{scope}}}:speed:{resource_type}:{operation_type}:{spender_type}:{spender}:{window_seconds}",
        spender = spender_id
            .filter(|value| !value.is_empty())
            .unwrap_or(ABSENT_SPENDER),
    )
}

pub fn throttled_cache_key(key: &str) -> String {
    format!("{}:{}", TOKEN_BUCKET_THROTTLE_KEY_PREFIX, key)
}

pub fn bucket_configs_json(buckets: &[TokenBucketConfig]) -> String {
    let payload: Vec<Value> = buckets
        .iter()
        .map(|bucket| {
            json!({
                "burst": bucket.burst,
                "refill": bucket.refill_per_window,
                "windowMs": bucket.window_ms,
            })
        })
        .collect();

    Value::Array(payload).to_string()
}

pub async fn try_consume_token_buckets(
    connection: &mut MultiplexedConnection,
    keys: &[String],
    tokens_to_consume: u64,
    buckets_json: &str,
    allow_partial: bool,
) -> Result<SpeedBucketOutcome, redis::RedisError> {
    let script = Script::new(TRY_CONSUME_TOKEN_BUCKETS_SCRIPT);
    let mut invocation = script.arg(tokens_to_consume);
    invocation.arg(buckets_json);
    invocation.arg(if allow_partial {
        TOKEN_BUCKETS_ALLOW_PARTIAL_ARG
    } else {
        TOKEN_BUCKETS_DENY_PARTIAL_ARG
    });

    for key in keys {
        invocation.key(key);
    }

    let results: Vec<u64> = invocation.invoke_async(connection).await?;

    let [admitted_count, exhausted_bucket_position, retry_after_ms] = parse_outcome(&results)
        .ok_or_else(|| {
            redis::RedisError::from((
                redis::ErrorKind::TypeError,
                "unexpected throttler script outcome",
            ))
        })?;

    Ok(SpeedBucketOutcome {
        admitted_count,
        exhausted_bucket_position,
        retry_after_ms,
    })
}

fn parse_outcome(results: &[u64]) -> Option<[u64; 3]> {
    if results.len() != 3 {
        return None;
    }

    Some([results[0], results[1], results[2]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_bucket_key_uses_absent_spender_marker() {
        assert_eq!(
            build_speed_bucket_key(
                CounterScope::PerWorkspace,
                "workspace-1",
                "API",
                "API_REQUEST",
                "apiKey",
                None,
                1,
            ),
            "{workspace-1}:speed:API:API_REQUEST:apiKey:-:1"
        );
    }

    #[test]
    fn speed_bucket_key_carries_the_spender_id_when_present() {
        assert_eq!(
            build_speed_bucket_key(
                CounterScope::PerWorkspace,
                "workspace-1",
                "API",
                "API_REQUEST",
                "application",
                Some("app-uid"),
                60,
            ),
            "{workspace-1}:speed:API:API_REQUEST:application:app-uid:60"
        );
    }

    #[test]
    fn empty_spender_id_falls_back_to_the_absent_marker() {
        assert_eq!(
            build_speed_bucket_key(
                CounterScope::PerWorkspace,
                "workspace-1",
                "API",
                "API_REQUEST",
                "apiKey",
                Some(""),
                60,
            ),
            "{workspace-1}:speed:API:API_REQUEST:apiKey:-:60"
        );
    }

    #[test]
    fn cross_workspace_buckets_scope_to_the_server_tag() {
        assert_eq!(
            build_speed_bucket_key(
                CounterScope::CrossWorkspace,
                "workspace-1",
                "API",
                "API_REQUEST",
                "application",
                Some("app-uid"),
                60,
            ),
            "{server}:speed:API:API_REQUEST:application:app-uid:60"
        );
    }

    #[test]
    fn cache_key_carries_the_token_bucket_prefix() {
        assert_eq!(throttled_cache_key("bucket"), "token-bucket:bucket");
    }

    #[test]
    fn bucket_configs_match_the_upstream_shape() {
        assert_eq!(
            bucket_configs_json(&[TokenBucketConfig {
                burst: 60,
                refill_per_window: 60,
                window_ms: 60_000,
            }]),
            "[{\"burst\":60,\"refill\":60,\"windowMs\":60000}]"
        );
    }

    #[test]
    fn bucket_configs_keep_every_bucket_in_order() {
        assert_eq!(
            bucket_configs_json(&[
                TokenBucketConfig {
                    burst: 100,
                    refill_per_window: 100,
                    window_ms: 1_000,
                },
                TokenBucketConfig {
                    burst: 100,
                    refill_per_window: 100,
                    window_ms: 60_000,
                },
            ]),
            "[{\"burst\":100,\"refill\":100,\"windowMs\":1000},{\"burst\":100,\"refill\":100,\"windowMs\":60000}]"
        );
    }

    #[test]
    fn parse_outcome_requires_the_three_upstream_positions() {
        assert_eq!(parse_outcome(&[3, 0, 0]), Some([3u64, 0u64, 0u64]));
        assert_eq!(parse_outcome(&[3, 0]), None);
        assert_eq!(parse_outcome(&[]), None);
    }

    #[test]
    fn outcome_is_admitted_only_without_an_exhausted_bucket() {
        assert!(SpeedBucketOutcome {
            admitted_count: 2,
            exhausted_bucket_position: 0,
            retry_after_ms: 0,
        }
        .admitted());
        assert!(!SpeedBucketOutcome {
            admitted_count: 1,
            exhausted_bucket_position: 1,
            retry_after_ms: 500,
        }
        .admitted());
    }

    #[test]
    fn partial_arg_matches_the_upstream_script_arguments() {
        assert_eq!(TOKEN_BUCKETS_ALLOW_PARTIAL_ARG, "1");
        assert_eq!(TOKEN_BUCKETS_DENY_PARTIAL_ARG, "0");
        assert!(TRY_CONSUME_TOKEN_BUCKETS_SCRIPT.contains("local allowPartial = ARGV[3] == '1'"));
        assert!(TRY_CONSUME_TOKEN_BUCKETS_SCRIPT
            .contains("return { admittedCost, exhaustedIndex, retryAfterMs }"));
    }
}
