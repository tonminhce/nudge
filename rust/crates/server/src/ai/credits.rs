use chrono::{DateTime, Datelike, TimeZone, Utc};
use redis::Script;
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use super::errors;
use super::llm::TokenUsage;
use crate::metadata::api::errors::GraphQlError;

pub const INTERNAL_CREDITS_PER_DISPLAY_CREDIT: i64 = 1_000_000;
pub const DOLLAR_TO_CREDIT_MULTIPLIER: f64 = 1_000_000.0;
pub const TOKENS_PER_MILLION: f64 = 1_000_000.0;
pub const USAGE_LIMIT_NAMESPACE: &str = "engine:usage-limit";
pub const ABSENT_SPENDER: &str = "-";
pub const USER_CREDITS_FALLBACK_WORKSPACE: &str = "workspaceCredits";
pub const USER_CREDITS_FALLBACK_STOP: &str = "stop";
pub const ENV_USER_CREDITS_LIMIT: &str = "NUDGE_AI_USER_CREDITS_LIMIT";
pub const ENV_WORKSPACE_ALLOWANCE_MICRO: &str = "NUDGE_AI_WORKSPACE_ALLOWANCE_MICRO";
pub const ENV_USER_CREDITS_FALLBACK: &str = "NUDGE_AI_USER_CREDITS_FALLBACK";
pub const AI_RESOURCE_TYPE: &str = "AI";
pub const AI_CHAT_TOKEN_OPERATION: &str = "AI_CHAT_TOKEN";
pub const AI_WORKFLOW_TOKEN_OPERATION: &str = "AI_WORKFLOW_TOKEN";
pub const WEB_SEARCH_OPERATION: &str = "WEB_SEARCH";
pub const AI_WORKFLOW_WEB_SEARCH_OPERATION: &str = "AI_WORKFLOW_WEB_SEARCH";

const WARM_AND_CONSUME_COUNTERS_SCRIPT: &str = r#"
local amounts = cjson.decode(ARGV[1])
local warmValues = cjson.decode(ARGV[2])
local warmTtls = cjson.decode(ARGV[3])
local splits = cjson.decode(ARGV[4] or '[]')
local userLimits = cjson.decode(ARGV[5] or '[]')
local isUserCreditsFallbackEnabled = ARGV[6] == 'true'
local result = {}
local isSplitCold = false
local userShare = false

for i = 1, #KEYS do
  if warmValues[i] then
    redis.call('SET', KEYS[i], warmValues[i], 'NX', 'PX', warmTtls[i])
  end

  if splits[i] then
    local consumed = redis.call('GET', KEYS[i])

    if not consumed then
      isSplitCold = true
    elseif splits[i] == 'userCredits' then
      local share = amounts[i]

      if isUserCreditsFallbackEnabled then
        share = math.max(0, math.min(share, userLimits[i] - tonumber(consumed)))
      end

      userShare = math.min(userShare or share, share)
    end
  end
end

if isSplitCold then
  userShare = false
end

for i = 1, #KEYS do
  local amount = amounts[i]

  if splits[i] == 'userCredits' then
    amount = userShare
  elseif splits[i] == 'workspaceCredits' then
    amount = math.max(0, amounts[i] - (userShare or 0))
  end

  if not (splits[i] and isSplitCold) and redis.call('EXISTS', KEYS[i]) == 1 then
    result[i] = redis.call('INCRBY', KEYS[i], amount)

    if result[i] < 0 then
      redis.call('SET', KEYS[i], 0, 'KEEPTTL')
      result[i] = 0
    end
  else
    result[i] = false
  end
end

if userShare then
  result[#KEYS + 1] = userShare
end

return result
"#;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rates {
    pub input: f64,
    pub output: f64,
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelCost {
    pub model_id: &'static str,
    pub base: Rates,
    pub long_context: Option<(i64, Rates)>,
}

pub const MODEL_COSTS: &[ModelCost] = &[
    ModelCost {
        model_id: "openai/gpt-4o",
        base: Rates {
            input: 2.5,
            output: 10.0,
            cache_read: Some(1.25),
            cache_write: None,
        },
        long_context: None,
    },
    ModelCost {
        model_id: "openai/gpt-4o-mini",
        base: Rates {
            input: 0.15,
            output: 0.6,
            cache_read: Some(0.075),
            cache_write: None,
        },
        long_context: None,
    },
    ModelCost {
        model_id: "openai/gpt-4.1",
        base: Rates {
            input: 2.0,
            output: 8.0,
            cache_read: Some(0.5),
            cache_write: None,
        },
        long_context: None,
    },
    ModelCost {
        model_id: "openai/gpt-5.5",
        base: Rates {
            input: 5.0,
            output: 30.0,
            cache_read: Some(0.5),
            cache_write: None,
        },
        long_context: Some((
            272_000,
            Rates {
                input: 10.0,
                output: 45.0,
                cache_read: Some(1.0),
                cache_write: None,
            },
        )),
    },
    ModelCost {
        model_id: "anthropic/claude-sonnet-4-5",
        base: Rates {
            input: 3.0,
            output: 15.0,
            cache_read: Some(0.3),
            cache_write: Some(3.75),
        },
        long_context: None,
    },
    ModelCost {
        model_id: "anthropic/claude-haiku-4-5",
        base: Rates {
            input: 1.0,
            output: 5.0,
            cache_read: Some(0.1),
            cache_write: Some(1.25),
        },
        long_context: None,
    },
    ModelCost {
        model_id: "anthropic/claude-haiku-5-5",
        base: Rates {
            input: 0.1,
            output: 0.5,
            cache_read: Some(0.01),
            cache_write: Some(0.125),
        },
        long_context: Some((
            100_000,
            Rates {
                input: 0.5,
                output: 2.5,
                cache_read: Some(0.05),
                cache_write: Some(0.625),
            },
        )),
    },
    ModelCost {
        model_id: "google/gemini-2.5-flash",
        base: Rates {
            input: 0.3,
            output: 2.5,
            cache_read: Some(0.03),
            cache_write: None,
        },
        long_context: None,
    },
    ModelCost {
        model_id: "google/gemini-2.5-pro",
        base: Rates {
            input: 1.25,
            output: 10.0,
            cache_read: Some(0.125),
            cache_write: None,
        },
        long_context: Some((
            200_000,
            Rates {
                input: 2.5,
                output: 15.0,
                cache_read: Some(0.25),
                cache_write: None,
            },
        )),
    },
    ModelCost {
        model_id: "xai/grok-4.5",
        base: Rates {
            input: 2.0,
            output: 6.0,
            cache_read: Some(0.3),
            cache_write: None,
        },
        long_context: Some((
            200_000,
            Rates {
                input: 4.0,
                output: 12.0,
                cache_read: Some(0.6),
                cache_write: None,
            },
        )),
    },
];

#[cfg(test)]
pub fn composite_model_id(provider: &str, name: &str) -> String {
    let prefix = format!("{provider}/");

    if name.starts_with(&prefix) {
        name.to_string()
    } else {
        format!("{prefix}{name}")
    }
}

pub fn find_model_cost(model_id: &str) -> Option<&'static ModelCost> {
    MODEL_COSTS.iter().find(|cost| cost.model_id == model_id)
}

fn safe_number(value: i64) -> f64 {
    if value > 0 {
        value as f64
    } else {
        0.0
    }
}

pub fn cost_in_dollars(model: &ModelCost, usage: &TokenUsage) -> f64 {
    let raw_input = safe_number(usage.input_tokens);
    let raw_output = safe_number(usage.output_tokens);
    let cache_read = safe_number(usage.cache_read_tokens);
    let cache_write = safe_number(usage.cache_write_tokens);
    let reasoning = safe_number(usage.reasoning_tokens);
    let adjusted_input = (raw_input - cache_read - cache_write).max(0.0);
    let adjusted_output = (raw_output - reasoning).max(0.0);

    let rates = match model.long_context {
        Some((threshold, long)) if raw_input > threshold as f64 => long,
        _ => model.base,
    };

    let cached_rate = rates.cache_read.unwrap_or(rates.input);
    let cache_creation_rate = rates.cache_write.unwrap_or(rates.input);
    let input_cost = (adjusted_input / TOKENS_PER_MILLION) * rates.input
        + (cache_read / TOKENS_PER_MILLION) * cached_rate
        + (cache_write / TOKENS_PER_MILLION) * cache_creation_rate;
    let output_cost = (adjusted_output / TOKENS_PER_MILLION) * rates.output
        + (reasoning / TOKENS_PER_MILLION) * rates.output;

    input_cost + output_cost
}

pub fn convert_dollars_to_credits_micro(dollars: f64) -> i64 {
    if dollars.is_finite() {
        (dollars * DOLLAR_TO_CREDIT_MULTIPLIER).round() as i64
    } else {
        0
    }
}

pub fn credits_used_micro(model_id: &str, usage: &TokenUsage) -> Result<i64, GraphQlError> {
    let model = find_model_cost(model_id).ok_or_else(|| errors::unknown_model(model_id))?;
    Ok(convert_dollars_to_credits_micro(cost_in_dollars(
        model, usage,
    )))
}

pub fn to_display_credits(internal_credits: i64) -> f64 {
    internal_credits as f64 / INTERNAL_CREDITS_PER_DISPLAY_CREDIT as f64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterKind {
    WorkspaceAllowance,
    UserAllowance,
    Limit,
}

impl CounterKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WorkspaceAllowance => "workspaceAllowance",
            Self::UserAllowance => "userAllowance",
            Self::Limit => "limit",
        }
    }

    fn priority(self) -> u8 {
        match self {
            Self::WorkspaceAllowance => 0,
            Self::UserAllowance => 1,
            Self::Limit => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitKind {
    UserCredits,
    WorkspaceCredits,
}

impl SplitKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UserCredits => "userCredits",
            Self::WorkspaceCredits => "workspaceCredits",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopReason {
    WorkspaceAllowance,
    UserAllowance,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StepDebit {
    pub stop_reason: Option<StopReason>,
    pub user_credits_used_micro: i64,
    pub user_allowance_exhausted_until: Option<DateTime<Utc>>,
}

impl StepDebit {
    pub fn unmetered(user_credits_used_micro: i64) -> Self {
        Self {
            stop_reason: None,
            user_credits_used_micro,
            user_allowance_exhausted_until: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct QuotaCounter {
    pub kind: CounterKind,
    pub key: String,
    pub limit_value: i64,
    pub period_start: DateTime<Utc>,
    pub period_end: DateTime<Utc>,
    pub amount: i64,
    pub split: Option<SplitKind>,
    pub unit: String,
    pub operation: String,
    pub spender_type: String,
    pub spender_id: Option<String>,
    pub period_unit: String,
}

impl QuotaCounter {
    pub fn scope_extensions(&self, consumed: Option<i64>) -> Value {
        let remaining = consumed
            .map(|value| (self.limit_value - value).max(0))
            .unwrap_or(self.limit_value);

        json!({
            "limitKind": "quota",
            "exhaustedKind": self.kind.as_str(),
            "limit": self.limit_value,
            "unit": self.unit,
            "remaining": remaining,
            "periodCount": 1,
            "periodUnit": self.period_unit,
            "retryAfterMs": (self.period_end - Utc::now()).num_milliseconds().max(0),
            "scope": {
                "spenderType": self.spender_type,
                "spenderId": self.spender_id.clone().map(Value::from).unwrap_or(Value::Null),
                "operationType": self.operation,
            },
        })
    }
}

pub fn is_workspace_credit_limit(counter: &QuotaCounter) -> bool {
    counter.kind == CounterKind::Limit
        && counter.spender_type == "workspace"
        && counter.unit == "CREDIT"
}

pub fn calendar_week_period(now: DateTime<Utc>) -> (DateTime<Utc>, DateTime<Utc>) {
    let days_since_monday = now.weekday().num_days_from_monday() as i64;
    let aligned = now - chrono::Duration::days(days_since_monday);
    let start = aligned
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .map(|naive| Utc.from_utc_datetime(&naive))
        .unwrap_or_else(|| now);
    let end = start + chrono::Duration::days(7);

    (start, end)
}

pub fn allowance_counter_key(workspace_id: Uuid, period_start: DateTime<Utc>) -> String {
    format!(
        "{{{workspace_id}}}:quota-consumed:allowance:{}",
        period_start.timestamp_millis()
    )
}

pub struct QuotaKey<'a> {
    pub resource_type: &'a str,
    pub operations: &'a [&'a str],
    pub spender_type: &'a str,
    pub spender_id: Option<&'a str>,
    pub unit: &'a str,
    pub period_unit: &'a str,
    pub period_start: DateTime<Utc>,
}

pub fn quota_counter_key(workspace_id: Uuid, key: &QuotaKey<'_>) -> String {
    let resource_type = key.resource_type;
    let operations = key.operations;
    let spender_type = key.spender_type;
    let spender_id = key.spender_id;
    let unit = key.unit;
    let period_unit = key.period_unit;
    let period_start = key.period_start;
    let mut sorted: Vec<&str> = operations.to_vec();
    sorted.sort_unstable();
    let spender_segment = match spender_id {
        Some(id) if !id.is_empty() => id.to_string(),
        _ => ABSENT_SPENDER.to_string(),
    };

    format!(
        "{{{workspace_id}}}:quota-consumed:{resource_type}:{}:{spender_type}:{spender_segment}:{unit}:{period_unit}:{}",
        sorted.join("+"),
        period_start.timestamp_millis()
    )
}

pub fn physical_key(counter_key: &str) -> String {
    format!("{USAGE_LIMIT_NAMESPACE}:{counter_key}")
}

pub fn user_credits_fallback_from_env() -> &'static str {
    match std::env::var(ENV_USER_CREDITS_FALLBACK).ok().as_deref() {
        Some(USER_CREDITS_FALLBACK_STOP) => USER_CREDITS_FALLBACK_STOP,
        _ => USER_CREDITS_FALLBACK_WORKSPACE,
    }
}

pub fn is_stop_fallback() -> bool {
    user_credits_fallback_from_env() == USER_CREDITS_FALLBACK_STOP
}

fn env_positive_int(name: &str) -> Option<i64> {
    std::env::var(name)
        .ok()?
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0)
        .map(|value| value.round() as i64)
}

pub fn user_credits_limit_from_env() -> Option<i64> {
    env_positive_int(ENV_USER_CREDITS_LIMIT)
}

pub fn workspace_allowance_from_env() -> Option<i64> {
    env_positive_int(ENV_WORKSPACE_ALLOWANCE_MICRO)
}

struct LimitRow {
    resource_type: String,
    operation: String,
    spender_type: String,
    spender_id: Option<String>,
    unit: String,
    period_unit: String,
    limit_value: i64,
}

async fn stored_ai_limits(
    pool: &PgPool,
    workspace_id: Uuid,
) -> Result<Vec<LimitRow>, GraphQlError> {
    let rows = sqlx::query(
        "SELECT \"resourceType\", \"operationType\", \"spenderType\", \"spenderId\", \"unit\", \
         \"periodUnit\", \"periodCount\", \"limitValue\"::text AS limit_value \
         FROM core.\"usageLimit\" \
         WHERE \"workspaceId\" = $1 AND \"limitKind\" = 'quota' AND \"resourceType\" = 'AI' \
         ORDER BY \"createdAt\" ASC",
    )
    .bind(workspace_id)
    .fetch_all(pool)
    .await
    .map_err(internal)?;

    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let limit_value = row
                .try_get::<Option<String>, _>("limit_value")
                .ok()
                .flatten()
                .and_then(|text| text.trim().parse::<f64>().ok())
                .map(|value| value.round() as i64)?;
            let spender_id = row
                .try_get::<String, _>("spenderId")
                .unwrap_or_default()
                .trim()
                .to_string();
            let period_unit = row
                .try_get::<String, _>("periodUnit")
                .unwrap_or_else(|_| "week".to_string());

            Some(LimitRow {
                resource_type: row
                    .try_get::<String, _>("resourceType")
                    .unwrap_or_else(|_| AI_RESOURCE_TYPE.to_string()),
                operation: row
                    .try_get::<String, _>("operationType")
                    .unwrap_or_else(|_| AI_CHAT_TOKEN_OPERATION.to_string()),
                spender_type: row
                    .try_get::<String, _>("spenderType")
                    .unwrap_or_else(|_| "workspace".to_string()),
                unit: row
                    .try_get::<String, _>("unit")
                    .unwrap_or_else(|_| "CREDIT".to_string()),
                period_unit: if period_unit.is_empty() {
                    "week".to_string()
                } else {
                    period_unit
                },
                spender_id: (!spender_id.is_empty()).then_some(spender_id),
                limit_value,
            })
        })
        .collect())
}

pub struct DebitScope<'a> {
    pub workspace_id: Uuid,
    pub user_workspace_id: Option<&'a str>,
    pub now: DateTime<Utc>,
}

pub async fn build_counters(
    pool: &PgPool,
    scope: &DebitScope<'_>,
    credits_used_micro: i64,
) -> Result<Vec<QuotaCounter>, GraphQlError> {
    let (period_start, period_end) = calendar_week_period(scope.now);
    let mut counters: Vec<QuotaCounter> = Vec::new();

    for limit in stored_ai_limits(pool, scope.workspace_id).await? {
        if limit.limit_value <= 0 {
            continue;
        }
        if limit.operation != "ALL"
            && limit.operation != AI_CHAT_TOKEN_OPERATION
            && limit.operation != WEB_SEARCH_OPERATION
            && limit.operation != AI_WORKFLOW_TOKEN_OPERATION
            && limit.operation != AI_WORKFLOW_WEB_SEARCH_OPERATION
        {
            continue;
        }
        let is_workspace_credit = limit.spender_type == "workspace"
            && limit.unit == "CREDIT"
            && limit.spender_id.is_none();

        counters.push(QuotaCounter {
            kind: CounterKind::Limit,
            key: quota_counter_key(
                scope.workspace_id,
                &QuotaKey {
                    resource_type: &limit.resource_type,
                    operations: &[limit.operation.as_str()],
                    spender_type: &limit.spender_type,
                    spender_id: limit.spender_id.as_deref(),
                    unit: &limit.unit,
                    period_unit: &limit.period_unit,
                    period_start,
                },
            ),
            limit_value: limit.limit_value,
            period_start,
            period_end,
            amount: credits_used_micro,
            split: is_workspace_credit.then_some(SplitKind::WorkspaceCredits),
            unit: limit.unit,
            operation: limit.operation,
            spender_type: limit.spender_type,
            spender_id: limit.spender_id,
            period_unit: limit.period_unit,
        });
    }

    if let Some(limit_value) = user_credits_limit_from_env() {
        counters.push(QuotaCounter {
            kind: CounterKind::UserAllowance,
            key: quota_counter_key(
                scope.workspace_id,
                &QuotaKey {
                    resource_type: AI_RESOURCE_TYPE,
                    operations: &[AI_CHAT_TOKEN_OPERATION, WEB_SEARCH_OPERATION],
                    spender_type: "userWorkspace",
                    spender_id: scope.user_workspace_id,
                    unit: "USER_CREDIT",
                    period_unit: "week",
                    period_start,
                },
            ),
            limit_value,
            period_start,
            period_end,
            amount: credits_used_micro,
            split: Some(SplitKind::UserCredits),
            unit: "USER_CREDIT".to_string(),
            operation: AI_CHAT_TOKEN_OPERATION.to_string(),
            spender_type: "userWorkspace".to_string(),
            spender_id: scope.user_workspace_id.map(str::to_string),
            period_unit: "week".to_string(),
        });
    }

    if let Some(limit_value) = workspace_allowance_from_env() {
        counters.push(QuotaCounter {
            kind: CounterKind::WorkspaceAllowance,
            key: allowance_counter_key(scope.workspace_id, period_start),
            limit_value,
            period_start,
            period_end,
            amount: credits_used_micro,
            split: Some(SplitKind::WorkspaceCredits),
            unit: "CREDIT".to_string(),
            operation: "ALL".to_string(),
            spender_type: "workspace".to_string(),
            spender_id: None,
            period_unit: "allowancePeriod".to_string(),
        });
    }

    let has_user_allowance_debit = counters
        .iter()
        .any(|counter| counter.kind == CounterKind::UserAllowance && counter.amount > 0);

    if !has_user_allowance_debit {
        for counter in counters.iter_mut() {
            counter.split = None;
        }
    }

    counters.retain(|counter| counter.amount > 0);
    counters.sort_by_key(|counter| counter.kind.priority());

    Ok(counters)
}

struct DebitOutcome {
    consumed: Vec<Option<i64>>,
    user_share: Option<i64>,
}

fn internal(error: impl std::fmt::Display) -> GraphQlError {
    GraphQlError::internal(error.to_string())
}

async fn connection(
    client: &redis::Client,
) -> Result<redis::aio::MultiplexedConnection, GraphQlError> {
    client
        .get_multiplexed_async_connection()
        .await
        .map_err(internal)
}

async fn run_script(
    client: &redis::Client,
    counters: &[QuotaCounter],
    now: DateTime<Utc>,
    is_workspace_credits_fallback: bool,
) -> Result<DebitOutcome, GraphQlError> {
    let amounts: Vec<Value> = counters
        .iter()
        .map(|counter| json!(counter.amount))
        .collect();
    let warm_values: Vec<Value> = counters.iter().map(|_| json!(0_i64)).collect();
    let warm_ttls: Vec<Value> = counters
        .iter()
        .map(|counter| {
            let ttl = counter.period_end.timestamp_millis() - now.timestamp_millis();
            json!(ttl.max(1))
        })
        .collect();
    let splits: Vec<Value> = counters
        .iter()
        .map(|counter| match counter.split {
            Some(split) => json!(split.as_str()),
            None => json!(false),
        })
        .collect();
    let user_limits: Vec<Value> = counters
        .iter()
        .map(|counter| match counter.split {
            Some(SplitKind::UserCredits) => json!(counter.limit_value),
            _ => json!(false),
        })
        .collect();

    let mut conn = connection(client).await?;
    let values: Vec<Option<i64>> = Script::new(WARM_AND_CONSUME_COUNTERS_SCRIPT)
        .key(
            counters
                .iter()
                .map(|counter| physical_key(&counter.key))
                .collect::<Vec<String>>(),
        )
        .arg(serde_json::to_string(&amounts).map_err(internal)?)
        .arg(serde_json::to_string(&warm_values).map_err(internal)?)
        .arg(serde_json::to_string(&warm_ttls).map_err(internal)?)
        .arg(serde_json::to_string(&splits).map_err(internal)?)
        .arg(serde_json::to_string(&user_limits).map_err(internal)?)
        .arg(if is_workspace_credits_fallback {
            "true"
        } else {
            "false"
        })
        .invoke_async(&mut conn)
        .await
        .map_err(internal)?;

    let consumed = values.iter().take(counters.len()).copied().collect();
    let user_share = values.get(counters.len()).copied().flatten();

    Ok(DebitOutcome {
        consumed,
        user_share,
    })
}

pub fn exhausted_indexes(counters: &[QuotaCounter], consumed: &[Option<i64>]) -> Vec<usize> {
    counters
        .iter()
        .enumerate()
        .filter_map(|(index, counter)| {
            consumed
                .get(index)
                .copied()
                .flatten()
                .filter(|value| *value >= counter.limit_value)
                .map(|_| index)
        })
        .collect()
}

pub fn is_spending_user_credits(
    counters: &[QuotaCounter],
    consumed: &[Option<i64>],
    exhausted: &[usize],
    is_stop_mode: bool,
) -> bool {
    let user_allowance_indexes: Vec<usize> = counters
        .iter()
        .enumerate()
        .filter(|(_, counter)| counter.kind == CounterKind::UserAllowance)
        .map(|(index, _)| index)
        .collect();

    if user_allowance_indexes.is_empty() {
        return false;
    }

    let all_defined = user_allowance_indexes
        .iter()
        .all(|index| consumed.get(*index).is_some_and(|value| value.is_some()));

    if !all_defined {
        return false;
    }

    let user_allowance_exhausted = exhausted.iter().any(|index| {
        counters
            .get(*index)
            .is_some_and(|counter| counter.kind == CounterKind::UserAllowance)
    });

    is_stop_mode || !user_allowance_exhausted
}

pub fn blocking_counters(
    counters: &[QuotaCounter],
    consumed: &[Option<i64>],
    is_stop_mode: bool,
) -> Vec<usize> {
    let exhausted = exhausted_indexes(counters, consumed);
    let spending_user_credits =
        is_spending_user_credits(counters, consumed, &exhausted, is_stop_mode);

    let mut blocking: Vec<usize> = exhausted
        .into_iter()
        .filter(|index| {
            let Some(counter) = counters.get(*index) else {
                return false;
            };
            match counter.kind {
                CounterKind::UserAllowance => is_stop_mode,
                CounterKind::WorkspaceAllowance => !spending_user_credits,
                CounterKind::Limit => !is_workspace_credit_limit(counter) || !spending_user_credits,
            }
        })
        .collect();

    blocking.sort_by(|left, right| {
        let left_counter = match counters.get(*left) {
            Some(counter) => counter,
            None => return std::cmp::Ordering::Equal,
        };
        let right_counter = match counters.get(*right) {
            Some(counter) => counter,
            None => return std::cmp::Ordering::Equal,
        };
        let by_priority = left_counter
            .kind
            .priority()
            .cmp(&right_counter.kind.priority());
        if by_priority != std::cmp::Ordering::Equal {
            return by_priority;
        }
        if left_counter.kind == CounterKind::UserAllowance {
            right_counter.period_end.cmp(&left_counter.period_end)
        } else {
            std::cmp::Ordering::Equal
        }
    });

    blocking
}

pub fn stop_reason_of(counter: &QuotaCounter) -> Option<StopReason> {
    match counter.kind {
        CounterKind::WorkspaceAllowance => Some(StopReason::WorkspaceAllowance),
        CounterKind::UserAllowance => Some(StopReason::UserAllowance),
        CounterKind::Limit => None,
    }
}

pub fn user_allowance_exhausted_until(
    counters: &[QuotaCounter],
    exhausted: &[usize],
) -> Option<DateTime<Utc>> {
    exhausted
        .iter()
        .filter_map(|index| counters.get(*index))
        .filter(|counter| counter.kind == CounterKind::UserAllowance)
        .map(|counter| counter.period_end)
        .max()
}

pub fn unmetered_user_credits_share(counters: &[QuotaCounter]) -> i64 {
    counters
        .iter()
        .filter(|counter| counter.split == Some(SplitKind::UserCredits))
        .map(|counter| counter.amount)
        .min()
        .unwrap_or(0)
}

pub async fn decrement_and_check_available_credits(
    client: &redis::Client,
    pool: &PgPool,
    workspace_id: Uuid,
    user_workspace_id: Option<Uuid>,
    model_id: &str,
    usage: &TokenUsage,
) -> Result<StepDebit, GraphQlError> {
    let credits_used_micro = credits_used_micro(model_id, usage)?;
    let now = Utc::now();
    let user_workspace_text = user_workspace_id.map(|id| id.to_string());
    let scope = DebitScope {
        workspace_id,
        user_workspace_id: user_workspace_text.as_deref(),
        now,
    };
    let counters = build_counters(pool, &scope, credits_used_micro).await?;
    let fallback = user_credits_fallback_from_env();
    let is_stop_mode = fallback == USER_CREDITS_FALLBACK_STOP;

    if counters.is_empty() {
        return Ok(StepDebit::unmetered(0));
    }

    let outcome = match run_script(client, &counters, now, !is_stop_mode).await {
        Ok(outcome) => outcome,
        Err(_) => {
            return Ok(StepDebit::unmetered(unmetered_user_credits_share(
                &counters,
            )))
        }
    };

    let exhausted = exhausted_indexes(&counters, &outcome.consumed);
    let blocking = blocking_counters(&counters, &outcome.consumed, is_stop_mode);
    let stop_reason = blocking
        .first()
        .and_then(|index| counters.get(*index))
        .and_then(stop_reason_of);
    let user_credits_used_micro = outcome
        .user_share
        .unwrap_or_else(|| unmetered_user_credits_share(&counters));

    Ok(StepDebit {
        stop_reason,
        user_credits_used_micro,
        user_allowance_exhausted_until: user_allowance_exhausted_until(&counters, &exhausted),
    })
}

pub async fn find_exhausted_scope_error(
    client: &redis::Client,
    pool: &PgPool,
    workspace_id: Uuid,
    user_workspace_id: Option<Uuid>,
) -> Result<Option<GraphQlError>, GraphQlError> {
    let now = Utc::now();
    let user_workspace_text = user_workspace_id.map(|id| id.to_string());
    let scope = DebitScope {
        workspace_id,
        user_workspace_id: user_workspace_text.as_deref(),
        now,
    };
    let counters = build_counters(pool, &scope, 1).await?;

    if counters.is_empty() {
        return Ok(None);
    }

    let mut conn = connection(client).await?;
    let keys: Vec<String> = counters
        .iter()
        .map(|counter| physical_key(&counter.key))
        .collect();
    let consumed: Vec<Option<i64>> = redis::cmd("MGET")
        .arg(&keys)
        .query_async(&mut conn)
        .await
        .map_err(internal)?;

    let is_stop_mode = is_stop_fallback();
    let Some(index) = blocking_counters(&counters, &consumed, is_stop_mode)
        .first()
        .copied()
    else {
        return Ok(None);
    };
    let Some(counter) = counters.get(index) else {
        return Ok(None);
    };

    let error = match counter.kind {
        CounterKind::WorkspaceAllowance => errors::workspace_credits_exhausted(),
        CounterKind::UserAllowance => errors::user_credits_exhausted(),
        CounterKind::Limit => errors::quota_exhausted(
            format!("Usage limit reached for {}", counter.spender_type),
            "Usage quota exhausted for this period.",
        ),
    };

    Ok(Some(errors::merge_extensions(
        error,
        counter.scope_extensions(consumed.get(index).copied().flatten()),
    )))
}

pub async fn assert_ai_execution_allowed(
    client: &redis::Client,
    pool: &PgPool,
    workspace_id: Uuid,
    user_workspace_id: Option<Uuid>,
) -> Result<(), GraphQlError> {
    match find_exhausted_scope_error(client, pool, workspace_id, user_workspace_id).await? {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

#[cfg(test)]
pub fn period_anchor_matches_now(period_start: DateTime<Utc>, now: DateTime<Utc>) -> bool {
    period_start <= now && now < period_start + chrono::Duration::days(7)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(input: i64, output: i64) -> TokenUsage {
        TokenUsage {
            input_tokens: input,
            output_tokens: output,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
        }
    }

    fn counter(
        kind: CounterKind,
        limit_value: i64,
        amount: i64,
        split: Option<SplitKind>,
    ) -> QuotaCounter {
        let now = Utc.with_ymd_and_hms(2026, 11, 30, 0, 0, 0).unwrap();
        QuotaCounter {
            kind,
            key: format!("key-{}", kind.as_str()),
            limit_value,
            period_start: now,
            period_end: now + chrono::Duration::days(7),
            amount,
            split,
            unit: if kind == CounterKind::UserAllowance {
                "USER_CREDIT".to_string()
            } else {
                "CREDIT".to_string()
            },
            operation: AI_CHAT_TOKEN_OPERATION.to_string(),
            spender_type: match kind {
                CounterKind::UserAllowance => "userWorkspace".to_string(),
                _ => "workspace".to_string(),
            },
            spender_id: None,
            period_unit: "week".to_string(),
        }
    }

    #[test]
    fn one_display_credit_is_a_million_internal() {
        assert_eq!(to_display_credits(1_000_000), 1.0);
    }

    #[test]
    fn sub_credit_amounts_scale_linearly() {
        assert_eq!(to_display_credits(500_000), 0.5);
        assert_eq!(to_display_credits(1), 0.000_001);
    }

    #[test]
    fn zero_internal_is_zero_display() {
        assert_eq!(to_display_credits(0), 0.0);
    }

    #[test]
    fn plain_token_legs_sum_at_the_base_rates() {
        let model = find_model_cost("openai/gpt-4o").expect("gpt-4o priced");
        let micro = convert_dollars_to_credits_micro(cost_in_dollars(model, &usage(1_000, 500)));
        assert_eq!(micro, 7_500);
    }

    #[test]
    fn cache_read_and_cache_write_arms_keep_their_own_rates() {
        let model = find_model_cost("anthropic/claude-sonnet-4-5").expect("sonnet priced");
        let read = TokenUsage {
            input_tokens: 1_000,
            output_tokens: 0,
            cache_read_tokens: 400,
            cache_write_tokens: 100,
            reasoning_tokens: 0,
        };
        let micro = convert_dollars_to_credits_micro(cost_in_dollars(model, &read));
        assert_eq!(micro, 1_995);
    }

    #[test]
    fn reasoning_tokens_bill_once_at_the_output_rate() {
        let model = find_model_cost("openai/gpt-4o").expect("gpt-4o priced");
        let with_reasoning = TokenUsage {
            input_tokens: 0,
            output_tokens: 1_000,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 300,
        };
        let plain = usage(0, 1_000);
        assert_eq!(
            convert_dollars_to_credits_micro(cost_in_dollars(model, &with_reasoning)),
            convert_dollars_to_credits_micro(cost_in_dollars(model, &plain))
        );
    }

    #[test]
    fn the_long_context_switch_is_strict_and_swaps_the_whole_rate_set() {
        let model = find_model_cost("openai/gpt-5.5").expect("gpt-5.5 priced");
        let at_threshold = usage(272_000, 0);
        let past_threshold = usage(272_001, 0);
        assert_eq!(
            convert_dollars_to_credits_micro(cost_in_dollars(model, &at_threshold)),
            1_360_000
        );
        assert_eq!(
            convert_dollars_to_credits_micro(cost_in_dollars(model, &past_threshold)),
            2_720_010
        );
    }

    #[test]
    fn a_long_context_row_without_a_cache_rate_falls_back_to_the_long_input_rate() {
        let model = ModelCost {
            model_id: "test-model",
            base: Rates {
                input: 1.0,
                output: 2.0,
                cache_read: Some(0.5),
                cache_write: Some(3.0),
            },
            long_context: Some((
                200_000,
                Rates {
                    input: 10.0,
                    output: 20.0,
                    cache_read: None,
                    cache_write: Some(30.0),
                },
            )),
        };
        let with_read = TokenUsage {
            input_tokens: 200_001,
            output_tokens: 0,
            cache_read_tokens: 1,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
        };
        let without_read = TokenUsage {
            input_tokens: 200_001,
            output_tokens: 0,
            cache_read_tokens: 0,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
        };
        let micro = convert_dollars_to_credits_micro(cost_in_dollars(&model, &with_read));

        assert_eq!(micro, 2_000_010);
        assert_eq!(
            micro,
            convert_dollars_to_credits_micro(cost_in_dollars(&model, &without_read)),
            "an absent cache rate prices a cache read exactly like a long-context input token"
        );
    }

    #[test]
    fn a_long_context_row_with_its_own_cache_rate_prices_the_read_at_that_rate() {
        let model = find_model_cost("google/gemini-2.5-pro").expect("gemini priced");
        let read = TokenUsage {
            input_tokens: 200_001,
            output_tokens: 0,
            cache_read_tokens: 1,
            cache_write_tokens: 0,
            reasoning_tokens: 0,
        };
        assert_eq!(
            convert_dollars_to_credits_micro(cost_in_dollars(model, &read)),
            500_000
        );
    }

    #[test]
    fn the_reference_cost_spec_cases_price_identically() {
        let model = ModelCost {
            model_id: "test-model",
            base: Rates {
                input: 1.0,
                output: 2.0,
                cache_read: Some(0.5),
                cache_write: Some(3.0),
            },
            long_context: Some((
                200_000,
                Rates {
                    input: 10.0,
                    output: 20.0,
                    cache_read: None,
                    cache_write: Some(30.0),
                },
            )),
        };
        let sonnet = find_model_cost("anthropic/claude-sonnet-4-5").expect("sonnet priced");
        let mut read_then_write = TokenUsage {
            input_tokens: 21_200,
            output_tokens: 6_000,
            cache_read_tokens: 20_000,
            cache_write_tokens: 0,
            reasoning_tokens: 4_500,
        };
        let micro_read =
            convert_dollars_to_credits_micro(cost_in_dollars(sonnet, &read_then_write));

        assert_eq!(micro_read, 99_600);

        read_then_write.cache_read_tokens = 0;
        read_then_write.cache_write_tokens = 20_000;
        assert_eq!(
            convert_dollars_to_credits_micro(cost_in_dollars(sonnet, &read_then_write)),
            168_600
        );
        assert_eq!(
            convert_dollars_to_credits_micro(cost_in_dollars(&model, &usage(300_000, 2_000))),
            3_040_000
        );
        assert_eq!(
            convert_dollars_to_credits_micro(cost_in_dollars(&model, &usage(150_000, 1_000))),
            152_000
        );

        let writes = TokenUsage {
            input_tokens: 100_000,
            output_tokens: 0,
            cache_read_tokens: 0,
            cache_write_tokens: 100_000,
            reasoning_tokens: 0,
        };
        assert_eq!(
            convert_dollars_to_credits_micro(cost_in_dollars(&model, &writes)),
            300_000
        );
    }

    #[test]
    fn a_sub_micro_credit_step_rounds_to_zero() {
        assert_eq!(
            credits_used_micro("openai/gpt-4o-mini", &usage(1, 0)).expect("priced"),
            0
        );
    }

    #[test]
    fn an_id_outside_the_registry_reports_the_provider_configuration_failure() {
        let error = credits_used_micro("openai/not-a-model", &usage(10, 10))
            .expect_err("unknown model must fail");
        assert_eq!(
            error.code,
            crate::metadata::api::errors::INTERNAL_SERVER_ERROR
        );
        assert_eq!(
            errors::ai_code(&error),
            Some(errors::API_KEY_NOT_CONFIGURED)
        );
        assert!(error.message.contains("not-a-model"));
        assert!(error.message.contains("not found in registry"));
    }

    #[test]
    fn composite_ids_take_the_provider_prefix_only_once() {
        assert_eq!(composite_model_id("openai", "gpt-4o"), "openai/gpt-4o");
        assert_eq!(
            composite_model_id("openai", "openai/gpt-4o"),
            "openai/gpt-4o"
        );
    }

    #[test]
    fn the_counter_key_sorts_operations_and_marks_absent_spenders() {
        let workspace = Uuid::parse_str("7a2f1c3d-4b5e-4a6f-8d9c-1e2f3a4b5c6d").expect("uuid");
        let start = Utc.with_ymd_and_hms(2026, 11, 30, 0, 0, 0).unwrap();
        let key = quota_counter_key(
            workspace,
            &QuotaKey {
                resource_type: AI_RESOURCE_TYPE,
                operations: &[WEB_SEARCH_OPERATION, AI_CHAT_TOKEN_OPERATION],
                spender_type: "userWorkspace",
                spender_id: None,
                unit: "USER_CREDIT",
                period_unit: "week",
                period_start: start,
            },
        );
        assert_eq!(
            key,
            format!(
                "{{{workspace}}}:quota-consumed:AI:AI_CHAT_TOKEN+WEB_SEARCH:userWorkspace:-:USER_CREDIT:week:{}",
                start.timestamp_millis()
            )
        );
        assert_eq!(physical_key(&key), format!("{USAGE_LIMIT_NAMESPACE}:{key}"));
    }

    #[test]
    fn the_workspace_allowance_key_uses_the_period_start_millis() {
        let workspace = Uuid::parse_str("7a2f1c3d-4b5e-4a6f-8d9c-1e2f3a4b5c6d").expect("uuid");
        let start = Utc.with_ymd_and_hms(2026, 11, 30, 0, 0, 0).unwrap();
        assert_eq!(
            allowance_counter_key(workspace, start),
            format!(
                "{{{workspace}}}:quota-consumed:allowance:{}",
                start.timestamp_millis()
            )
        );
    }

    #[test]
    fn the_week_period_is_bounded_by_monday_midnight_utc() {
        let wednesday = Utc.with_ymd_and_hms(2026, 12, 2, 15, 30, 0).unwrap();
        let (start, end) = calendar_week_period(wednesday);
        assert_eq!(start, Utc.with_ymd_and_hms(2026, 11, 30, 0, 0, 0).unwrap());
        assert_eq!(end, Utc.with_ymd_and_hms(2026, 12, 7, 0, 0, 0).unwrap());
        assert!(period_anchor_matches_now(start, wednesday));
        let sunday = Utc.with_ymd_and_hms(2026, 12, 6, 23, 59, 59).unwrap();
        assert!(period_anchor_matches_now(start, sunday));
        assert!(!period_anchor_matches_now(start, end));
    }

    #[test]
    fn a_per_limit_exhaustion_meters_but_never_stops_the_loop() {
        let counters = vec![counter(CounterKind::Limit, 100, 100, None)];
        let consumed = vec![Some(100)];
        let blocking = blocking_counters(&counters, &consumed, false);
        assert_eq!(blocking.len(), 1, "the limit row is still the blocker");
        let stop = counters[blocking[0]].kind;
        assert_eq!(stop, CounterKind::Limit);
        assert_eq!(stop_reason_of(&counters[blocking[0]]), None);
    }

    #[test]
    fn a_user_allowance_exhaustion_blocks_only_in_stop_mode() {
        let counters = vec![counter(
            CounterKind::UserAllowance,
            10,
            10,
            Some(SplitKind::UserCredits),
        )];
        let consumed = vec![Some(10)];
        assert!(blocking_counters(&counters, &consumed, false).is_empty());
        let blocking = blocking_counters(&counters, &consumed, true);
        assert_eq!(
            stop_reason_of(&counters[blocking[0]]),
            Some(StopReason::UserAllowance)
        );
        assert_eq!(
            user_allowance_exhausted_until(&counters, &exhausted_indexes(&counters, &consumed)),
            Some(counters[0].period_end)
        );
    }

    #[test]
    fn the_workspace_allowance_is_suppressed_while_the_user_still_has_credits() {
        let counters = vec![
            counter(
                CounterKind::UserAllowance,
                1_000,
                10,
                Some(SplitKind::UserCredits),
            ),
            counter(
                CounterKind::WorkspaceAllowance,
                10,
                10,
                Some(SplitKind::WorkspaceCredits),
            ),
        ];
        let consumed = vec![Some(10), Some(10)];
        assert!(blocking_counters(&counters, &consumed, false).is_empty());

        let cold_user = vec![None, Some(10)];
        let blocking = blocking_counters(&counters, &cold_user, false);
        assert_eq!(
            stop_reason_of(&counters[blocking[0]]),
            Some(StopReason::WorkspaceAllowance),
            "a cold user counter means the user is not spending credits, so the allowance blocks"
        );
    }

    #[tokio::test]
    async fn a_debit_increments_the_counters_and_stops_when_the_allowance_is_crossed() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let Some(redis_url) = crate::test_support::test_redis_url() else {
            return;
        };
        let pool = sqlx::postgres::PgPoolOptions::new()
            .max_connections(1)
            .connect(&url)
            .await
            .expect("harness pool");
        let client = redis::Client::open(redis_url.as_str()).expect("redis client");
        let workspace = Uuid::new_v4();
        let user = Uuid::new_v4();
        std::env::set_var(ENV_WORKSPACE_ALLOWANCE_MICRO, "150");
        std::env::set_var(ENV_USER_CREDITS_LIMIT, "100");
        std::env::remove_var(ENV_USER_CREDITS_FALLBACK);

        let used = usage(1_000, 0);
        assert_eq!(
            credits_used_micro("openai/gpt-4o-mini", &used).expect("priced"),
            150
        );
        let first = decrement_and_check_available_credits(
            &client,
            &pool,
            workspace,
            Some(user),
            "openai/gpt-4o-mini",
            &used,
        )
        .await
        .expect("first debit");
        assert_eq!(first.stop_reason, None);
        assert_eq!(
            first.user_credits_used_micro, 100,
            "the user share is clamped to the remaining allowance"
        );
        assert!(
            first.user_allowance_exhausted_until.is_some(),
            "the user crossing its allowance reports a renewal instant even while the loop keeps running"
        );

        let second = decrement_and_check_available_credits(
            &client,
            &pool,
            workspace,
            Some(user),
            "openai/gpt-4o-mini",
            &used,
        )
        .await
        .expect("second debit");
        assert_eq!(
            second.user_credits_used_micro, 0,
            "with the allowance spent the user share is zero, so the workspace pays the whole step"
        );
        assert_eq!(
            second.stop_reason,
            Some(StopReason::WorkspaceAllowance),
            "the workspace allowance crosses at the second step"
        );

        let keys: Vec<String> = build_counters(
            &pool,
            &DebitScope {
                workspace_id: workspace,
                user_workspace_id: Some(&user.to_string()),
                now: Utc::now(),
            },
            1,
        )
        .await
        .expect("counters rebuilt")
        .iter()
        .map(|counter| physical_key(&counter.key))
        .collect();
        let mut conn = client
            .get_multiplexed_async_connection()
            .await
            .expect("redis conn");
        let ttls: Vec<i64> = redis::pipe()
            .atomic()
            .cmd("PTTL")
            .arg(&keys[0])
            .ignore()
            .cmd("PTTL")
            .arg(&keys[1])
            .ignore()
            .query_async(&mut conn)
            .await
            .expect("ttls read");
        assert!(
            ttls.iter().all(|ttl| *ttl > 0),
            "warm counters always carry a period TTL, saw {ttls:?}"
        );
        std::env::remove_var(ENV_WORKSPACE_ALLOWANCE_MICRO);
        std::env::remove_var(ENV_USER_CREDITS_LIMIT);
    }
}
