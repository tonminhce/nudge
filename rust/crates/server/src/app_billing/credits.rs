use axum::extract::Request;
use axum::extract::State;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::Response;
use chrono::DateTime;
use chrono::Datelike;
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
pub const ALL_RESOURCE_TYPE: &str = "ALL";
pub const ALL_OPERATION_TYPE: &str = "ALL";
pub const SPENDER_TYPE_APPLICATION: &str = "application";
pub const SPENDER_TYPE_WORKSPACE: &str = "workspace";
pub const SPENDER_TYPE_USER_WORKSPACE: &str = "userWorkspace";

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
        Err(denial) => return *denial,
    };

    if let Err(denial) = throttle_or_throw(
        &state,
        principal.workspace_id,
        principal.application_id,
        CREDITS_BUCKET,
    )
    .await
    {
        return *denial;
    }

    let refusal = find_usage_refusal(
        &state,
        &principal,
        ALL_OPERATION_TYPE,
        None,
        billing_enabled(&state).await,
    )
    .await;

    json_response(StatusCode::OK, &availability(refusal))
}

pub(crate) async fn find_usage_refusal(
    state: &AppState,
    principal: &Principal,
    operation_type: &str,
    has_billing_subscription: Option<bool>,
    billing_enabled: bool,
) -> Option<Refusal> {
    let status = activation_status(&state.core_pool, principal.workspace_id).await;

    if let Some(refusal) =
        subscription_refusal(status.as_deref(), has_billing_subscription, billing_enabled)
    {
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
    has_billing_subscription: Option<bool>,
    billing_enabled: bool,
) -> Option<Refusal> {
    if !billing_enabled {
        return None;
    }

    if activation_status == Some("SUSPENDED") {
        return Some(Refusal::WorkspaceSuspended);
    }

    (has_billing_subscription == Some(false)).then_some(Refusal::NoSubscription)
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
    pub resource_type: String,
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
        chrono::NaiveDate::from_ymd_opt(year, month, 1).and_then(utc_midnight)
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

pub fn counters_for(
    workspace_id: Uuid,
    limits: &[&AppLimit],
    now: DateTime<Utc>,
) -> Vec<AppCounter> {
    limits
        .iter()
        .filter_map(|limit| {
            let (period_start, period_end) = anchored_period(&limit.period_unit, now)?;
            let key = quota_counter_key(
                workspace_id,
                &QuotaKey {
                    resource_type: limit.resource_type.as_str(),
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

pub fn find_exhausted(
    counters: &[AppCounter],
    consumed: &[Option<i64>],
    cost: i64,
) -> Option<usize> {
    counters
        .iter()
        .zip(consumed)
        .position(|(counter, consumed)| {
            consumed.is_some_and(|consumed| {
                consumed >= counter.limit_value
                    || consumed.saturating_add(cost) > counter.limit_value
            })
        })
}

pub(crate) async fn app_limits(pool: &sqlx::PgPool, workspace_id: Uuid) -> Vec<AppLimit> {
    let rows = sqlx::query(
        "SELECT \"resourceType\", \"operationType\", \"spenderType\", \"spenderId\", unit, \
         \"periodUnit\", \"limitValue\" \
         FROM core.\"usageLimit\" \
         WHERE \"workspaceId\" = $1 AND \"limitKind\" = 'quota' \
           AND \"resourceType\" IN ($2, $3) \
         ORDER BY (\"resourceType\" = $3)::int ASC, \"createdAt\" ASC, id ASC",
    )
    .bind(workspace_id)
    .bind(APP_RESOURCE_TYPE)
    .bind(ALL_RESOURCE_TYPE)
    .fetch_all(pool)
    .await
    .unwrap_or_default();

    rows.iter()
        .filter_map(|row| {
            Some(AppLimit {
                resource_type: row.try_get("resourceType").ok()?,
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

    redis::cmd("MGET")
        .arg(keys)
        .query_async(&mut connection)
        .await
}

#[cfg(test)]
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
    let mut pipe = redis::pipe();
    pipe.atomic();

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
mod db_tests {
    use super::*;
    use crate::app_billing::test_support::clear_config_variable;
    use crate::app_billing::test_support::insert_app_limit;
    use crate::app_billing::test_support::insert_scoped_limit;
    use crate::app_billing::test_support::insert_user_workspace;
    use crate::app_billing::test_support::put_config_variable;
    use crate::app_billing::test_support::redis_only_state;
    use crate::app_billing::test_support::seeded_billing;
    use crate::app_billing::test_support::seeded_principal;
    use crate::app_billing::test_support::set_activation_status;
    use crate::app_billing::test_support::soft_delete_config_variable;
    use crate::app_billing::test_support::test_database_url;
    use crate::app_billing::test_support::test_redis_url;
    use crate::app_billing::test_support::LimitSpec;
    use crate::app_billing::test_support::SeededBilling;
    use crate::app_billing::IS_BILLING_ENABLED_ENV;
    use crate::auth::jwt_service::TokenType;
    use crate::auth::middleware::ApplicationIdentity;
    use crate::auth::middleware::AuthContext;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use axum::body::Body;

    async fn seeded() -> SeededBilling {
        let database_url = test_database_url().expect("the isolated workspace test database");
        let redis_url = test_redis_url().expect("the test redis");

        seeded_billing(&database_url, &redis_url)
            .await
            .expect("seeded billing workspace")
    }

    async fn counters_of(
        state: &AppState,
        principal: &Principal,
        now: DateTime<Utc>,
    ) -> Vec<AppCounter> {
        let limits = app_limits(&state.core_pool, principal.workspace_id).await;
        let spenders = usage_spenders(principal, None);
        let matched = matching_limits(&limits, &spenders, ALL_OPERATION_TYPE);

        counters_for(principal.workspace_id, &matched, now)
    }

    #[tokio::test]
    async fn a_workspace_without_an_app_limit_reports_available_credits() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);

        let refusal =
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await;

        assert_eq!(refusal, None);
        assert_eq!(
            serde_json::to_string(&availability(refusal)).expect("json"),
            "{\"hasAvailableCredits\":true}"
        );
    }

    #[tokio::test]
    async fn a_suspended_workspace_refuses_before_any_quota_lookup() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);
        set_activation_status(&seeded, "SUSPENDED").await;

        let refusal =
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await;

        assert_eq!(refusal, Some(Refusal::WorkspaceSuspended));
        assert_eq!(
            serde_json::to_string(&availability(refusal)).expect("json"),
            "{\"hasAvailableCredits\":false,\"reason\":\"workspace-suspended\"}"
        );
        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, false).await,
            None,
            "the reference skips the whole subscription gate while billing is disabled"
        );
    }

    #[tokio::test]
    async fn a_counter_below_the_limit_stays_available_and_a_full_one_refuses() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);
        insert_app_limit(
            &seeded,
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_WORKSPACE,
            "",
            "INVOCATION",
            "day",
            5,
        )
        .await;
        let counters = counters_of(seeded.state(), &principal, Utc::now()).await;

        assert_eq!(counters.len(), 1);
        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await,
            None,
            "an absent counter has consumed nothing"
        );

        redis_set(seeded.state(), &physical_key(&counters[0].key), 4, 60_000)
            .await
            .expect("warm the counter");

        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await,
            None,
            "four of five invocations still leaves credit"
        );

        redis_set(seeded.state(), &physical_key(&counters[0].key), 5, 60_000)
            .await
            .expect("fill the counter");

        let refusal =
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await;

        assert_eq!(refusal, Some(Refusal::NoCredits));
        assert_eq!(
            serde_json::to_string(&availability(refusal)).expect("json"),
            "{\"hasAvailableCredits\":false,\"reason\":\"no-credits\"}"
        );
    }

    #[tokio::test]
    async fn a_limit_written_for_another_application_never_refuses_this_one() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);
        insert_app_limit(
            &seeded,
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_APPLICATION,
            &Uuid::new_v4().to_string(),
            "INVOCATION",
            "day",
            1,
        )
        .await;

        assert_eq!(
            counters_of(seeded.state(), &principal, Utc::now()).await,
            Vec::new()
        );
        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await,
            None
        );
    }

    #[tokio::test]
    async fn an_unanchored_period_never_reaches_a_counter() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);
        insert_app_limit(
            &seeded,
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_WORKSPACE,
            "",
            "INVOCATION",
            "lifetime",
            1,
        )
        .await;

        assert_eq!(
            counters_of(seeded.state(), &principal, Utc::now()).await,
            Vec::new()
        );
        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await,
            None
        );
    }

    #[tokio::test]
    async fn a_debit_lands_on_the_counter_the_credits_route_reads() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);
        insert_app_limit(
            &seeded,
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_WORKSPACE,
            "",
            "INVOCATION",
            "month",
            2,
        )
        .await;
        let counters = counters_of(seeded.state(), &principal, Utc::now()).await;
        let debits: Vec<(AppCounter, i64)> = counters
            .iter()
            .map(|counter| (counter.clone(), 1))
            .collect();

        debit_counters(seeded.state(), &debits).await;

        assert_eq!(
            read_consumed(seeded.state(), &counters).await,
            vec![Some(1)]
        );

        debit_counters(seeded.state(), &debits).await;

        assert_eq!(
            read_consumed(seeded.state(), &counters).await,
            vec![Some(2)]
        );
        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await,
            Some(Refusal::NoCredits),
            "the second debit exhausts the monthly scope the credits route reads"
        );
    }

    fn application_context(seeded: &SeededBilling) -> AuthContext {
        AuthContext {
            token_type: TokenType::Application,
            user_id: None,
            workspace_id: Some(seeded.seeded.workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: Some(ApplicationIdentity {
                application_id: seeded.application_id,
                application_authorization_id: None,
                universal_identifier: None,
                name: None,
            }),
            is_impersonating: false,
        }
    }

    async fn credits_leg(seeded: &SeededBilling) -> Response {
        let mut request = Request::builder()
            .method(Method::GET)
            .uri("/app/billing/credits")
            .body(Body::empty())
            .expect("request builds");

        request.extensions_mut().insert(application_context(seeded));

        route(State(seeded.state().clone()), request).await
    }

    async fn verdict(response: Response) -> String {
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[axum::http::header::CONTENT_TYPE],
            "application/json; charset=utf-8"
        );

        String::from_utf8(
            axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("read body")
                .to_vec(),
        )
        .expect("utf8 body")
    }

    #[tokio::test]
    async fn an_application_principal_reads_available_credits_from_the_seeded_state() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;

        assert_eq!(
            verdict(credits_leg(&seeded).await).await,
            "{\"hasAvailableCredits\":true}"
        );
    }

    #[tokio::test]
    async fn an_exhausted_scope_answers_the_no_credits_verdict_over_http() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        insert_app_limit(
            &seeded,
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_APPLICATION,
            &seeded.application_id.to_string(),
            "INVOCATION",
            "week",
            3,
        )
        .await;
        let principal = seeded_principal(&seeded);
        let counters = counters_of(seeded.state(), &principal, Utc::now()).await;

        assert_eq!(counters.len(), 1);
        redis_set(seeded.state(), &physical_key(&counters[0].key), 3, 60_000)
            .await
            .expect("warm the counter");

        assert_eq!(
            verdict(credits_leg(&seeded).await).await,
            "{\"hasAvailableCredits\":false,\"reason\":\"no-credits\"}"
        );
    }

    #[tokio::test]
    async fn a_suspended_workspace_answers_over_http_as_it_does_on_the_wire() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        set_activation_status(&seeded, "SUSPENDED").await;

        assert_eq!(
            verdict(credits_leg(&seeded).await).await,
            "{\"hasAvailableCredits\":true}",
            "the port reads IS_BILLING_ENABLED from the environment, which the harness leaves unset"
        );
    }

    #[tokio::test]
    async fn an_unreachable_redis_reads_as_no_consumed_credit() {
        let state = redis_only_state("redis://127.0.0.1:1");
        let counters = vec![AppCounter {
            key: format!(
                "{{{}}}:quota-consumed:APP:ALL:workspace:-:INVOCATION:day:0",
                Uuid::nil()
            ),
            unit: "INVOCATION".to_string(),
            limit_value: 1,
            ttl_ms: 1000,
        }];

        assert_eq!(read_consumed(&state, &counters).await, vec![None]);
    }

    #[tokio::test]
    async fn a_workspace_all_scoped_limit_refuses_the_app_credits_leg() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);
        insert_scoped_limit(
            &seeded,
            &LimitSpec {
                resource_type: ALL_RESOURCE_TYPE,
                operation_type: ALL_OPERATION_TYPE,
                spender_type: SPENDER_TYPE_WORKSPACE,
                spender_id: "",
                unit: "INVOCATION",
                period_unit: "day",
                limit_value: 1,
            },
        )
        .await;
        let counters = counters_of(seeded.state(), &principal, Utc::now()).await;

        assert_eq!(
            counters.len(),
            1,
            "the ALL bucket joins the APP request scope"
        );
        assert!(
            counters[0]
                .key
                .contains("quota-consumed:ALL:ALL:workspace:-:INVOCATION:day:"),
            "the counter keeps the row's own resource bucket: {}",
            counters[0].key
        );
        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await,
            None,
            "an absent counter has consumed nothing"
        );

        redis_set(seeded.state(), &physical_key(&counters[0].key), 1, 60_000)
            .await
            .expect("fill the all-scope counter");

        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await,
            Some(Refusal::NoCredits),
            "an ALL row alone can refuse the credits leg for an app request"
        );
    }

    #[tokio::test]
    async fn a_limit_of_another_resource_type_never_loads() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);
        insert_scoped_limit(
            &seeded,
            &LimitSpec {
                resource_type: "AI",
                operation_type: ALL_OPERATION_TYPE,
                spender_type: SPENDER_TYPE_WORKSPACE,
                spender_id: "",
                unit: "CREDIT",
                period_unit: "day",
                limit_value: 1,
            },
        )
        .await;

        assert_eq!(
            counters_of(seeded.state(), &principal, Utc::now()).await,
            Vec::new(),
            "findLimitsForResource reads only the requested bucket and the ALL bucket"
        );
        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await,
            None
        );
    }

    #[tokio::test]
    async fn the_app_bucket_is_read_before_the_all_bucket() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        insert_scoped_limit(
            &seeded,
            &LimitSpec {
                resource_type: ALL_RESOURCE_TYPE,
                operation_type: ALL_OPERATION_TYPE,
                spender_type: SPENDER_TYPE_WORKSPACE,
                spender_id: "",
                unit: "INVOCATION",
                period_unit: "day",
                limit_value: 9,
            },
        )
        .await;
        insert_app_limit(
            &seeded,
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_WORKSPACE,
            "",
            "INVOCATION",
            "day",
            5,
        )
        .await;
        let limits = app_limits(&seeded.state().core_pool, seeded.seeded.workspace_id).await;

        assert_eq!(
            limits
                .iter()
                .map(|limit| limit.resource_type.as_str())
                .collect::<Vec<&str>>(),
            vec!["APP", "ALL"],
            "the request scope is spread ahead of the all bucket even when the rows were written the other way round"
        );
    }

    #[tokio::test]
    async fn a_user_workspace_scoped_limit_never_refuses_the_credits_leg() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let principal = seeded_principal(&seeded);
        let attributed = insert_user_workspace(&seeded, "credits-scope").await;
        insert_app_limit(
            &seeded,
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_USER_WORKSPACE,
            &attributed.to_string(),
            "INVOCATION",
            "day",
            1,
        )
        .await;

        assert_eq!(
            counters_of(seeded.state(), &principal, Utc::now()).await,
            Vec::new(),
            "the credits route offers only the application and workspace spenders"
        );
        assert_eq!(
            find_usage_refusal(seeded.state(), &principal, ALL_OPERATION_TYPE, None, true).await,
            None
        );

        let charge_counters = counters_for(
            principal.workspace_id,
            &matching_limits(
                &app_limits(&seeded.state().core_pool, principal.workspace_id).await,
                &usage_spenders(&principal, Some(attributed)),
                ALL_OPERATION_TYPE,
            ),
            Utc::now(),
        );

        assert_eq!(
            charge_counters.len(),
            1,
            "the same row is visible once the charge route attributes a user workspace"
        );
        assert!(
            charge_counters[0]
                .key
                .contains("quota-consumed:APP:ALL:userWorkspace:"),
            "{}",
            charge_counters[0].key
        );
    }

    #[tokio::test]
    async fn a_config_variable_row_governs_the_billing_gate_without_the_environment() {
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded().await;
        let state = seeded.state();
        clear_config_variable(state, IS_BILLING_ENABLED_ENV).await;
        set_activation_status(&seeded, "SUSPENDED").await;

        assert!(
            !billing_enabled(state).await,
            "with no row and no environment value the reference default keeps billing off"
        );
        assert_eq!(
            verdict(credits_leg(&seeded).await).await,
            "{\"hasAvailableCredits\":true}"
        );

        put_config_variable(state, IS_BILLING_ENABLED_ENV, Some(&json!(true))).await;

        assert!(billing_enabled(state).await);
        assert_eq!(
            verdict(credits_leg(&seeded).await).await,
            "{\"hasAvailableCredits\":false,\"reason\":\"workspace-suspended\"}",
            "a stored config row changes the answer over the wire, and workspace-suspended is the reason the route can reach"
        );

        put_config_variable(state, IS_BILLING_ENABLED_ENV, Some(&json!("garbage"))).await;

        assert!(
            !billing_enabled(state).await,
            "an undecodable value never enters the reference cache, so the environment default wins again"
        );

        put_config_variable(state, IS_BILLING_ENABLED_ENV, Some(&Value::Null)).await;

        assert!(
            !billing_enabled(state).await,
            "loadAll skips a null value, so a null row is not a stored false"
        );

        put_config_variable(state, IS_BILLING_ENABLED_ENV, Some(&json!("no"))).await;

        assert!(!billing_enabled(state).await);

        put_config_variable(state, IS_BILLING_ENABLED_ENV, Some(&json!(1))).await;

        assert!(
            billing_enabled(state).await,
            "the boolean transformer reads any non-zero number as true"
        );

        soft_delete_config_variable(state, IS_BILLING_ENABLED_ENV).await;

        assert!(
            billing_enabled(state).await,
            "KeyValuePairEntity.deletedAt is a plain column, so the reference reader does not exclude it"
        );

        clear_config_variable(state, IS_BILLING_ENABLED_ENV).await;

        assert!(!billing_enabled(state).await);
    }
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
        scoped_limit(
            APP_RESOURCE_TYPE,
            operation_type,
            spender_type,
            spender_id,
            period_unit,
            limit_value,
        )
    }

    fn scoped_limit(
        resource_type: &str,
        operation_type: &str,
        spender_type: &str,
        spender_id: &str,
        period_unit: &str,
        limit_value: i64,
    ) -> AppLimit {
        AppLimit {
            resource_type: resource_type.to_string(),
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

        let limits = vec![other_app, own_app.clone(), workspace_pool.clone()];
        let matched = matching_limits(&limits, &spenders, ALL_OPERATION_TYPE);

        assert_eq!(matched.len(), 2);
        assert_eq!(matched, vec![&own_app, &workspace_pool]);
    }

    #[test]
    fn an_unanchored_period_never_builds_a_counter() {
        let spenders = usage_spenders(&principal(), None);
        let limits = vec![
            limit(
                ALL_OPERATION_TYPE,
                SPENDER_TYPE_WORKSPACE,
                "",
                "lifetime",
                1,
            ),
            limit(ALL_OPERATION_TYPE, SPENDER_TYPE_WORKSPACE, "", "second", 1),
            limit(
                ALL_OPERATION_TYPE,
                SPENDER_TYPE_WORKSPACE,
                "",
                "allowancePeriod",
                1,
            ),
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
        assert_eq!(
            counters[0].ttl_ms,
            86_400_000 - (15 * 3600 + 24 * 60 + 11) * 1000
        );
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
        assert_eq!(subscription_refusal(Some("SUSPENDED"), None, false), None);
        assert_eq!(
            subscription_refusal(Some("SUSPENDED"), None, true),
            Some(Refusal::WorkspaceSuspended)
        );
        assert_eq!(subscription_refusal(Some("CREATED"), None, true), None);
        assert_eq!(
            subscription_refusal(Some("PENDING_CREATION"), None, true),
            None
        );
        assert_eq!(subscription_refusal(None, None, true), None);
    }

    #[test]
    fn an_absent_subscription_refuses_after_the_suspension_check() {
        assert_eq!(
            subscription_refusal(Some("SUSPENDED"), Some(false), true),
            Some(Refusal::WorkspaceSuspended),
            "the suspension verdict wins over the subscription verdict"
        );
        assert_eq!(
            subscription_refusal(Some("CREATED"), Some(false), true),
            Some(Refusal::NoSubscription)
        );
        assert_eq!(
            subscription_refusal(Some("CREATED"), Some(true), true),
            None
        );
        assert_eq!(subscription_refusal(Some("CREATED"), None, true), None);
        assert_eq!(
            subscription_refusal(Some("CREATED"), Some(false), false),
            None,
            "no stage of the predicate runs while billing is disabled"
        );
    }

    #[test]
    fn the_credits_leg_offers_only_the_application_and_workspace_spenders() {
        assert_eq!(
            usage_spenders(&principal(), None),
            vec![
                Spender {
                    spender_type: SPENDER_TYPE_APPLICATION,
                    spender_id: Uuid::nil().to_string(),
                },
                Spender {
                    spender_type: SPENDER_TYPE_WORKSPACE,
                    spender_id: String::new(),
                },
            ],
            "the reference credits controller passes spenders of only applicationId"
        );
    }

    #[test]
    fn an_attributed_user_workspace_leads_the_spender_vector() {
        let spenders = usage_spenders(&principal(), Some(Uuid::max()));

        assert_eq!(
            spenders
                .iter()
                .map(|spender| spender.spender_type)
                .collect::<Vec<&str>>(),
            vec![
                SPENDER_TYPE_USER_WORKSPACE,
                SPENDER_TYPE_APPLICATION,
                SPENDER_TYPE_WORKSPACE
            ],
            "the map order of buildSpendersFromUsageSpenders puts userWorkspaceId first and the workspace last"
        );
    }

    #[test]
    fn a_workspace_all_limit_joins_the_app_scope_and_keys_under_its_own_bucket() {
        let app = limit(ALL_OPERATION_TYPE, SPENDER_TYPE_WORKSPACE, "", "day", 5);
        let all = scoped_limit(
            ALL_RESOURCE_TYPE,
            ALL_OPERATION_TYPE,
            SPENDER_TYPE_WORKSPACE,
            "",
            "day",
            9,
        );
        let spenders = usage_spenders(&principal(), None);
        let limits = vec![app.clone(), all.clone()];
        let matched = matching_limits(&limits, &spenders, ALL_OPERATION_TYPE);

        assert_eq!(matched, vec![&app, &all]);

        let counters = counters_for(Uuid::nil(), &matched, now());

        assert_eq!(counters.len(), 2);
        assert_eq!(
            counters[0].key,
            format!(
                "{{{}}}:quota-consumed:APP:ALL:workspace:-:INVOCATION:day:{}",
                Uuid::nil(),
                calendar_day_period(now()).0.timestamp_millis()
            )
        );
        assert_eq!(
            counters[1].key,
            format!(
                "{{{}}}:quota-consumed:ALL:ALL:workspace:-:INVOCATION:day:{}",
                Uuid::nil(),
                calendar_day_period(now()).0.timestamp_millis()
            )
        );
    }

    #[test]
    fn no_activation_status_reaches_the_subscription_verdict_without_a_producer() {
        for status in [
            Some("ONGOING_CREATION"),
            Some("PENDING_CREATION"),
            Some("CREATED"),
            Some("ACTIVE"),
            Some("INACTIVE"),
            Some("SUSPENDED"),
            None,
        ] {
            assert_ne!(
                subscription_refusal(status, None, true),
                Some(Refusal::NoSubscription),
                "the credits route passes no subscription probe, so {status:?} cannot answer no-subscription"
            );
        }

        assert_eq!(
            serde_json::to_string(&availability(Some(Refusal::NoSubscription))).expect("json"),
            "{\"hasAvailableCredits\":false,\"reason\":\"no-subscription\"}",
            "the shape stays reachable in the writer even while no route can produce it"
        );
    }
}
