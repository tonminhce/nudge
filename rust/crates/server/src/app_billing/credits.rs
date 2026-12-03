use axum::extract::Request;
use axum::extract::State;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::Response;
use chrono::Datelike;
use chrono::DateTime;
use chrono::TimeZone;
use chrono::Utc;
use serde_json::json;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;

use crate::ai::credits::calendar_week_period;
use crate::ai::credits::physical_key;
use crate::ai::credits::quota_counter_key;
use crate::ai::credits::QuotaKey;
use crate::routes::discovery::json_response;
use crate::routes::discovery::nest_not_found;
use crate::state::AppState;

use super::admit;
use super::billing_enabled;
use super::guard;
use super::throttle::throttle_or_throw;
use super::throttle::CREDITS_BUCKET;
use super::Principal;

pub const APP_RESOURCE_TYPE: &str = "APP";
pub const ALL_OPERATION_TYPE: &str = "ALL";
pub const SPENDER_TYPE_APPLICATION: &str = "application";
pub const SPENDER_TYPE_WORKSPACE: &str = "workspace";
pub const SPENDER_TYPE_USER_WORKSPACE: &str = "userWorkspace";

const BODY_LIMIT: usize = 100 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    WorkspaceSuspended,
    NoSubscription,
    NoCredits,
}

impl Refusal {
    pub fn reason(self) -> &'static str {
        match self {
            Refusal::WorkspaceSuspended => "workspace-suspended",
            Refusal::NoSubscription => "no-subscription",
            Refusal::NoCredits => "no-credits",
        }
    }
}

pub fn availability(refusal: Option<Refusal>) -> Value {
    match refusal {
        None => json!({ "hasAvailableCredits": true }),
        Some(refusal) => json!({ "hasAvailableCredits": false, "reason": refusal.reason() }),
    }
}

pub async fn route(State(state): State<AppState>, request: Request) -> Response {
    let (mut parts, _body) = request.into_parts();
    let method = parts.method.clone();

    if method != Method::GET {
        return nest_not_found(&method, parts.uri.path());
    }

    let principal = match admit(guard(&state, &mut parts).await) {
        Ok(principal) => principal,
        Err(denial) => return denial,
    };

    if let Err(denial) = throttle_or_throw(
        &state,
        principal.workspace_id,
        principal.application_id,
        CREDITS_BUCKET,
    )
    .await
    {
        return denial;
    }

    let refusal =
        find_usage_refusal(&state, &principal, ALL_OPERATION_TYPE, billing_enabled()).await;

    json_response(StatusCode::OK, &availability(refusal))
}

pub(crate) async fn find_usage_refusal(
    state: &AppState,
    principal: &Principal,
    operation_type: &str,
    billing_enabled: bool,
) -> Option<Refusal> {
    let status = activation_status(&state.core_pool, principal.workspace_id).await;

    if let Some(refusal) = subscription_refusal(status.as_deref(), billing_enabled) {
        return Some(refusal);
    }

    let limits = app_limits(&state.core_pool, principal.workspace_id).await;
    let spenders = usage_spenders(principal, None);
    let matched = matching_limits(&limits, &spenders, operation_type);
    let counters = counters_for(principal.workspace_id, &matched, Utc::now());

    if counters.is_empty() {
        return None;
    }

    let consumed = read_consumed(state, &counters).await;

    find_exhausted(&counters, &consumed, 0).map(|_| Refusal::NoCredits)
}

pub(crate) fn subscription_refusal(
    activation_status: Option<&str>,
    billing_enabled: bool,
) -> Option<Refusal> {
    if !billing_enabled {
        return None;
    }

    (activation_status == Some("SUSPENDED")).then_some(Refusal::WorkspaceSuspended)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spender {
    pub spender_type: &'static str,
    pub spender_id: String,
}

pub fn usage_spenders(principal: &Principal, user_workspace_id: Option<Uuid>) -> Vec<Spender> {
    let mut spenders = Vec::new();

    if let Some(user_workspace_id) = user_workspace_id {
        spenders.push(Spender {
            spender_type: SPENDER_TYPE_USER_WORKSPACE,
            spender_id: user_workspace_id.to_string(),
        });
    }

    spenders.push(Spender {
        spender_type: SPENDER_TYPE_APPLICATION,
        spender_id: principal.application_id.to_string(),
    });
    spenders.push(Spender {
        spender_type: SPENDER_TYPE_WORKSPACE,
        spender_id: String::new(),
    });

    spenders
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppLimit {
    pub operation_type: String,
    pub spender_type: String,
    pub spender_id: String,
    pub unit: String,
    pub period_unit: String,
    pub limit_value: i64,
}

pub fn matching_limits<'a>(
    limits: &'a [AppLimit],
    spenders: &[Spender],
    operation_type: &str,
) -> Vec<&'a AppLimit> {
    spenders
        .iter()
        .flat_map(|spender| {
            limits.iter().filter(move |limit| {
                limit.spender_type == spender.spender_type
                    && (limit.operation_type == ALL_OPERATION_TYPE
                        || limit.operation_type == operation_type)
                    && (limit.spender_id.is_empty() || limit.spender_id == spender.spender_id)
            })
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppCounter {
    pub key: String,
    pub unit: String,
    pub limit_value: i64,
    pub ttl_ms: i64,
}

pub fn anchored_period(
    period_unit: &str,
    now: DateTime<Utc>,
) -> Option<(DateTime<Utc>, DateTime<Utc>)> {
    match period_unit {
        "day" => Some(calendar_day_period(now)),
        "week" => Some(calendar_week_period(now)),
        "month" => Some(calendar_month_period(now)),
        _ => None,
    }
}

pub fn calendar_day_period(now: DateTime<Utc>) -> (DateTime<Utc>, DateTime<Utc>) {
    let start = utc_midnight(now.date_naive()).unwrap_or(now);

    (start, start + chrono::Duration::days(1))
}

pub fn calendar_month_period(now: DateTime<Utc>) -> (DateTime<Utc>, DateTime<Utc>) {
    let (year, month) = (now.year(), now.month());
    let first = |year: i32, month: u32| {
        chrono::NaiveDate::from_ymd_opt(year, month, 1).and_then(|date| utc_midnight(date))
    };
    let start = first(year, month).unwrap_or(now);
    let end = if month == 12 {
        first(year + 1, 1)
    } else {
        first(year, month + 1)
    }
    .unwrap_or(start);

    (start, end)
}

fn utc_midnight(date: chrono::NaiveDate) -> Option<DateTime<Utc>> {
    date.and_hms_opt(0, 0, 0)
        .map(|naive| Utc.from_utc_datetime(&naive))
}

pub fn counters_for(workspace_id: Uuid, limits: &[&AppLimit], now: DateTime<Utc>) -> Vec<AppCounter> {
    limits
        .iter()
        .filter_map(|limit| {
            let (period_start, period_end) = anchored_period(&limit.period_unit, now)?;
            let key = quota_counter_key(
                workspace_id,
                &QuotaKey {
                    resource_type: APP_RESOURCE_TYPE,
                    operations: &[limit.operation_type.as_str()],
                    spender_type: &limit.spender_type,
                    spender_id: (!limit.spender_id.is_empty()).then_some(limit.spender_id.as_str()),
                    unit: &limit.unit,
                    period_unit: &limit.period_unit,
                    period_start,
                },
            );

            Some(AppCounter {
                key,
                unit: limit.unit.clone(),
                limit_value: limit.limit_value,
                ttl_ms: (period_end - now).num_milliseconds().max(1),
            })
        })
        .collect()
}

pub fn find_exhausted(counters: &[AppCounter], consumed: &[Option<i64>], cost: i64) -> Option<usize> {
    counters.iter().zip(consumed).position(|(counter, consumed)| {
        consumed.is_some_and(|consumed| {
            consumed >= counter.limit_value || consumed.saturating_add(cost) > counter.limit_value
        })
    })
}

pub(crate) async fn app_limits(pool: &sqlx::PgPool, workspace_id: Uuid) -> Vec<AppLimit> {
    let rows = sqlx::query(
        "SELECT \"operationType\", \"spenderType\", \"spenderId\", unit, \"periodUnit\", \"limitValue\" \
         FROM core.\"usageLimit\" \
         WHERE \"workspaceId\" = $1 AND \"limitKind\" = 'quota' AND \"resourceType\" = 'APP' \
         ORDER BY \"createdAt\" ASC, id ASC",
    )
    .bind(workspace_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    rows.iter()
        .filter_map(|row| {
            Some(AppLimit {
                operation_type: row.try_get("operationType").ok()?,
                spender_type: row.try_get("spenderType").ok()?,
                spender_id: row.try_get("spenderId").ok()?,
                unit: row.try_get("unit").ok()?,
                period_unit: row.try_get("periodUnit").ok()?,
                limit_value: row.try_get("limitValue").ok()?,
            })
        })
        .collect()
}

pub(crate) async fn activation_status(pool: &sqlx::PgPool, workspace_id: Uuid) -> Option<String> {
    sqlx::query(
        "SELECT \"activationStatus\"::text AS activation_status FROM core.\"workspace\" WHERE id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .ok()
    .flatten()
    .and_then(|row| row.try_get("activation_status").ok())
}

pub(crate) async fn read_consumed(state: &AppState, counters: &[AppCounter]) -> Vec<Option<i64>> {
    let keys: Vec<String> = counters
        .iter()
        .map(|counter| physical_key(&counter.key))
        .collect();

    if keys.is_empty() {
        return Vec::new();
    }

    let values: Vec<Option<String>> = match redis_strings(state, &keys).await {
        Ok(values) => values,
        Err(_) => return vec![None; keys.len()],
    };

    values
        .into_iter()
        .map(|value| value.and_then(|value| value.parse::<i64>().ok()))
        .collect()
}

pub(crate) async fn redis_strings(
    state: &AppState,
    keys: &[String],
) -> Result<Vec<Option<String>>, redis::RedisError> {
    let mut connection = state.redis.get_multiplexed_async_connection().await?;

    redis::cmd("MGET").arg(keys).query_async(&mut connection).await
}

pub(crate) async fn redis_set(
    state: &AppState,
    key: &str,
    value: i64,
    ttl_ms: i64,
) -> Result<(), redis::RedisError> {
    let mut connection = state.redis.get_multiplexed_async_connection().await?;

    redis::cmd("SET")
        .arg(key)
        .arg(value)
        .arg("PX")
        .arg(ttl_ms)
        .query_async(&mut connection)
        .await
}

pub(crate) async fn debit_counters(state: &AppState, debits: &[(AppCounter, i64)]) {
    if debits.is_empty() {
        return;
    }

    let Ok(mut connection) = state.redis.get_multiplexed_async_connection().await else {
        return;
    };
    let mut pipe = redis::pipe().atomic();

    for (counter, amount) in debits {
        let key = physical_key(&counter.key);
        let _ = pipe
            .cmd("SET")
            .arg(&key)
            .arg(0)
            .arg("NX")
            .arg("PX")
            .arg(counter.ttl_ms)
            .ignore();
        let _ = pipe.cmd("INCRBY").arg(&key).arg(*amount).ignore();
    }

    let _ = pipe.query_async::<()>(&mut connection).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn principal() -> Principal {
        Principal {
            workspace_id: Uuid::nil(),
            application_id: Uuid::nil(),
            user_workspace_id: None,
        }
    }

    fn limit(
        operation_type: &str,
        spender_type: &str,
        spender_id: &str,
        period_unit: &str,
        limit_value: i64,
    ) -> AppLimit {
        AppLimit {
            operation_type: operation_type.to_string(),
            spender_type: spender_type.to_string(),
            spender_id: spender_id.to_string(),
            unit: "INVOCATION".to_string(),
            period_unit: period_unit.to_string(),
            limit_value,
        }
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 3, 15, 24, 11)
            .single()
            .expect("fixed instant")
    }

    #[test]
    fn the_availability_shapes_keep_the_reference_field_order() {
        assert_eq!(
            serde_json::to_string(&availability(None)).expect("json"),
            "{\"hasAvailableCredits\":true}"
        );
        assert_eq!(
            serde_json::to_string(&availability(Some(Refusal::WorkspaceSuspended))).expect("json"),
            "{\"hasAvailableCredits\":false,\"reason\":\"workspace-suspended\"}"
        );
        assert_eq!(
            serde_json::to_string(&availability(Some(Refusal::NoSubscription))).expect("json"),
            "{\"hasAvailableCredits\":false,\"reason\":\"no-subscription\"}"
        );
        assert_eq!(
            serde_json::to_string(&availability(Some(Refusal::NoCredits))).expect("json"),
            "{\"hasAvailableCredits\":false,\"reason\":\"no-credits\"}"
        );
    }

    #[test]
    fn the_credits_scope_only_matches_an_all_operation_limit() {
        let all = limit(ALL_OPERATION_TYPE, SPENDER_TYPE_APPLICATION, "", "day", 10);
        let named = limit("APP_OPERATION", SPENDER_TYPE_APPLICATION, "", "day", 10);
        let limits = vec![all.clone(), named];
        let spenders = usage_spenders(&principal(), None);

        let matched = matching_limits(&limits, &spenders, ALL_OPERATION_TYPE);

        assert_eq!(matched.len(), 1);
        assert_eq!(matched[0].operation_type, ALL_OPERATION_TYPE);
    }

    #[test]
    fn a_limit_only_matches_its_own_spender_type_and_id() {
        let spenders = usage_spenders(&principal(), None);
        let other_app = limit(
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_APPLICATION,
            Uuid::new_v4().to_string().as_str(),
            "day",
            10,
        );
        let own_app = limit(
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_APPLICATION,
            Uuid::nil().to_string().as_str(),
            "day",
            10,
        );
        let workspace_pool = limit(ALL_OPERATION_TYPE, SPENDER_TYPE_WORKSPACE, "", "day", 10);

        let matched = matching_limits(
            &[other_app, own_app.clone(), workspace_pool.clone()],
            &spenders,
            ALL_OPERATION_TYPE,
        );

        assert_eq!(matched.len(), 2);
        assert_eq!(matched[0], own_app);
        assert_eq!(matched[1], workspace_pool);
    }

    #[test]
    fn an_unanchored_period_never_builds_a_counter() {
        let spenders = usage_spenders(&principal(), None);
        let limits = vec![
            limit(ALL_OPERATION_TYPE, SPENDER_TYPE_WORKSPACE, "", "lifetime", 1),
            limit(ALL_OPERATION_TYPE, SPENDER_TYPE_WORKSPACE, "", "second", 1),
            limit(ALL_OPERATION_TYPE, SPENDER_TYPE_WORKSPACE, "", "allowancePeriod", 1),
        ];

        let matched = matching_limits(&limits, &spenders, ALL_OPERATION_TYPE);

        assert_eq!(counters_for(Uuid::nil(), &matched, now()), Vec::new());
    }

    #[test]
    fn the_period_anchors_are_utc_calendar_boundaries() {
        let (day_start, day_end) = calendar_day_period(now());

        assert_eq!(day_start.to_rfc3339(), "2026-12-03T00:00:00+00:00");
        assert_eq!(day_end.to_rfc3339(), "2026-12-04T00:00:00+00:00");

        let (week_start, week_end) = calendar_week_period(now());

        assert_eq!(week_start.to_rfc3339(), "2026-11-30T00:00:00+00:00");
        assert_eq!(week_end.to_rfc3339(), "2026-12-07T00:00:00+00:00");

        let (month_start, month_end) = calendar_month_period(now());

        assert_eq!(month_start.to_rfc3339(), "2026-12-01T00:00:00+00:00");
        assert_eq!(month_end.to_rfc3339(), "2027-01-01T00:00:00+00:00");

        let year_end = calendar_month_period(
            Utc.with_ymd_and_hms(2026, 12, 31, 23, 59, 59)
                .single()
                .expect("last instant"),
        )
        .1;

        assert_eq!(year_end.to_rfc3339(), "2027-01-01T00:00:00+00:00");
    }

    #[test]
    fn the_counter_key_carries_the_app_scope_and_absent_spender() {
        let spenders = usage_spenders(&principal(), None);
        let limits = vec![limit(
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_WORKSPACE,
            "",
            "day",
            5,
        )];

        let matched = matching_limits(&limits, &spenders, ALL_OPERATION_TYPE);
        let counters = counters_for(Uuid::nil(), &matched, now());

        assert_eq!(counters.len(), 1);
        assert_eq!(
            counters[0].key,
            format!(
                "{{{}}}:quota-consumed:APP:ALL:workspace:-:INVOCATION:day:{}",
                Uuid::nil(),
                calendar_day_period(now()).0.timestamp_millis()
            )
        );
        assert_eq!(counters[0].ttl_ms, 8_640_000 - (15 * 3600 + 24 * 60 + 11) * 1000);
    }

    #[test]
    fn an_application_spender_key_carries_its_id() {
        let spenders = usage_spenders(&principal(), Some(Uuid::max()));
        let limits = vec![limit(
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_APPLICATION,
            Uuid::nil().to_string().as_str(),
            "week",
            5,
        )];

        let matched = matching_limits(&limits, &spenders, ALL_OPERATION_TYPE);
        let counters = counters_for(Uuid::nil(), &matched, now());

        assert_eq!(
            counters[0].key,
            format!(
                "{{{}}}:quota-consumed:APP:ALL:application:{}:INVOCATION:week:{}",
                Uuid::nil(),
                Uuid::nil(),
                calendar_week_period(now()).0.timestamp_millis()
            )
        );
    }

    #[test]
    fn a_missing_count_never_exhausts_and_the_cost_term_is_added() {
        let counters = vec![AppCounter {
            key: "k".to_string(),
            unit: "INVOCATION".to_string(),
            limit_value: 5,
            ttl_ms: 1000,
        }];

        assert_eq!(find_exhausted(&counters, &[None], 0), None);
        assert_eq!(find_exhausted(&counters, &[Some(4)], 0), None);
        assert_eq!(find_exhausted(&counters, &[Some(4)], 1), None);
        assert_eq!(find_exhausted(&counters, &[Some(4)], 2), Some(0));
        assert_eq!(find_exhausted(&counters, &[Some(5)], 0), Some(0));
    }

    #[test]
    fn a_suspended_workspace_refuses_only_while_billing_is_enabled() {
        assert_eq!(subscription_refusal(Some("SUSPENDED"), false), None);
        assert_eq!(
            subscription_refusal(Some("SUSPENDED"), true),
            Some(Refusal::WorkspaceSuspended)
        );
        assert_eq!(subscription_refusal(Some("CREATED"), true), None);
        assert_eq!(subscription_refusal(Some("PENDING_CREATION"), true), None);
        assert_eq!(subscription_refusal(None, true), None);
    }
}
