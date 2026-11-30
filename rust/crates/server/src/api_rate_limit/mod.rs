pub mod error;
pub mod middleware;

use nudge_core::Config;
use redis::aio::MultiplexedConnection;

use crate::auth::jwt_service::TokenType;
use crate::auth::middleware::AuthContext;
use crate::throttler::bucket_configs_json;
use crate::throttler::build_speed_bucket_key;
use crate::throttler::throttled_cache_key;
use crate::throttler::try_consume_token_buckets;
use crate::throttler::CounterScope;
use crate::throttler::TokenBucketConfig;

pub const API_RESOURCE_TYPE: &str = "API";
pub const API_REQUEST_OPERATION_TYPE: &str = "API_REQUEST";
pub const RATE_LIMITED: &str = "RATE_LIMITED";
pub const SPEED_LIMIT_KIND: &str = "speed";
pub const LIMIT_EXHAUSTED_KIND: &str = "limit";
pub const PERIOD_UNIT_SECOND: &str = "second";
pub const USER_FRIENDLY_MESSAGE: &str = "Rate limit reached. Please try again later.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpenderType {
    ApiKey,
    Application,
}

impl SpenderType {
    pub fn as_str(self) -> &'static str {
        match self {
            SpenderType::ApiKey => "apiKey",
            SpenderType::Application => "application",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spender {
    pub spender_type: SpenderType,
    pub spender_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeedBucket {
    pub key: String,
    pub burst: u64,
    pub refill_per_window: u64,
    pub window_ms: u64,
    pub spender_type: SpenderType,
    pub spender_id: Option<String>,
    pub is_default: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct ApiRateLimitSettings {
    pub short_ttl_ms: u64,
    pub short_limit: u64,
    pub long_ttl_ms: u64,
    pub long_limit: u64,
    pub application_ttl_ms: u64,
    pub application_limit: u64,
}

impl ApiRateLimitSettings {
    pub fn from_config(config: &Config) -> Self {
        Self {
            short_ttl_ms: config.api_rate_limiting_short_ttl_in_ms,
            short_limit: config.api_rate_limiting_short_limit,
            long_ttl_ms: config.api_rate_limiting_long_ttl_in_ms,
            long_limit: config.api_rate_limiting_long_limit,
            application_ttl_ms: config.application_api_rate_limiting_ttl_in_ms,
            application_limit: config.application_api_rate_limiting_limit,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExhaustedScope {
    pub limit_kind: &'static str,
    pub exhausted_kind: &'static str,
    pub spender_type: SpenderType,
    pub spender_id: Option<String>,
    pub operation_type: &'static str,
    pub limit_value: u64,
    pub burst_value: u64,
    pub remaining: u64,
    pub period_count: u64,
    pub period_unit: &'static str,
    pub retry_after_ms: u64,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RateLimitError {
    pub message: String,
    pub exhausted: ExhaustedScope,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    Admitted,
    Denied(RateLimitError),
}

pub fn spenders_from_auth(auth: &AuthContext) -> Vec<Spender> {
    let mut spenders = Vec::new();

    if let Some(api_key_id) = auth.api_key_id {
        spenders.push(Spender {
            spender_type: SpenderType::ApiKey,
            spender_id: Some(api_key_id.to_string()),
        });
    }

    if auth.token_type == TokenType::Application && !carries_user_identity(auth) {
        if let Some(application) = &auth.application {
            if let Some(universal_identifier) = &application.universal_identifier {
                spenders.push(Spender {
                    spender_type: SpenderType::Application,
                    spender_id: Some(universal_identifier.clone()),
                });
            }
        }
    }

    spenders
}

fn carries_user_identity(auth: &AuthContext) -> bool {
    auth.user_id.is_some() && auth.user_workspace_id.is_some()
}

pub fn build_api_speed_buckets(
    settings: &ApiRateLimitSettings,
    workspace_id: &str,
    spenders: &[Spender],
) -> Vec<SpeedBucket> {
    let mut buckets = Vec::new();

    for spender in spenders {
        if spender.spender_type != SpenderType::ApiKey {
            continue;
        }

        buckets.push(SpeedBucket {
            key: build_speed_bucket_key(
                CounterScope::PerWorkspace,
                workspace_id,
                API_RESOURCE_TYPE,
                API_REQUEST_OPERATION_TYPE,
                spender.spender_type.as_str(),
                None,
                settings.short_ttl_ms.div_ceil(1_000),
            ),
            burst: settings.short_limit,
            refill_per_window: settings.short_limit,
            window_ms: settings.short_ttl_ms,
            spender_type: SpenderType::ApiKey,
            spender_id: None,
            is_default: true,
        });

        buckets.push(SpeedBucket {
            key: build_speed_bucket_key(
                CounterScope::PerWorkspace,
                workspace_id,
                API_RESOURCE_TYPE,
                API_REQUEST_OPERATION_TYPE,
                spender.spender_type.as_str(),
                None,
                settings.long_ttl_ms.div_ceil(1_000),
            ),
            burst: settings.long_limit,
            refill_per_window: settings.long_limit,
            window_ms: settings.long_ttl_ms,
            spender_type: SpenderType::ApiKey,
            spender_id: None,
            is_default: true,
        });
    }

    for spender in spenders {
        if spender.spender_type != SpenderType::Application {
            continue;
        }

        let Some(spender_id) = spender.spender_id.as_deref() else {
            continue;
        };

        buckets.push(SpeedBucket {
            key: build_speed_bucket_key(
                CounterScope::CrossWorkspace,
                workspace_id,
                API_RESOURCE_TYPE,
                API_REQUEST_OPERATION_TYPE,
                spender.spender_type.as_str(),
                Some(spender_id),
                settings.application_ttl_ms.div_ceil(1_000),
            ),
            burst: settings.application_limit,
            refill_per_window: settings.application_limit,
            window_ms: settings.application_ttl_ms,
            spender_type: SpenderType::Application,
            spender_id: Some(spender_id.to_string()),
            is_default: true,
        });
    }

    buckets
}

pub async fn try_consume_api_speed_limit(
    connection: &mut MultiplexedConnection,
    settings: &ApiRateLimitSettings,
    workspace_id: &str,
    spenders: &[Spender],
) -> Result<Admission, redis::RedisError> {
    let buckets = build_api_speed_buckets(settings, workspace_id, spenders);

    if buckets.is_empty() {
        return Ok(Admission::Admitted);
    }

    let keys: Vec<String> = buckets
        .iter()
        .map(|bucket| throttled_cache_key(&bucket.key))
        .collect();
    let configs: Vec<TokenBucketConfig> = buckets
        .iter()
        .map(|bucket| TokenBucketConfig {
            burst: bucket.burst,
            refill_per_window: bucket.refill_per_window,
            window_ms: bucket.window_ms,
        })
        .collect();

    let outcome =
        try_consume_token_buckets(connection, &keys, 1, &bucket_configs_json(&configs), false)
            .await?;

    if outcome.admitted() && outcome.admitted_count == 1 {
        return Ok(Admission::Admitted);
    }

    let position = outcome.exhausted_bucket_position as usize;
    let exhausted = buckets.get(position.saturating_sub(1)).ok_or_else(|| {
        redis::RedisError::from((
            redis::ErrorKind::TypeError,
            "throttler script returned an out-of-range bucket position",
        ))
    })?;

    Ok(Admission::Denied(RateLimitError {
        message: format!(
            "Rate limit exceeded for {}: {} requests per {}s.",
            exhausted.spender_type.as_str(),
            exhausted.refill_per_window,
            exhausted.window_ms / 1_000
        ),
        exhausted: ExhaustedScope {
            limit_kind: SPEED_LIMIT_KIND,
            exhausted_kind: LIMIT_EXHAUSTED_KIND,
            spender_type: exhausted.spender_type,
            spender_id: exhausted.spender_id.clone(),
            operation_type: API_REQUEST_OPERATION_TYPE,
            limit_value: exhausted.refill_per_window,
            burst_value: exhausted.burst,
            remaining: 0,
            period_count: exhausted.window_ms.div_ceil(1_000),
            period_unit: PERIOD_UNIT_SECOND,
            retry_after_ms: outcome.retry_after_ms,
            is_default: exhausted.is_default,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::jwt_service::TokenType;
    use crate::auth::middleware::ApplicationIdentity;
    use uuid::Uuid;

    fn settings() -> ApiRateLimitSettings {
        ApiRateLimitSettings {
            short_ttl_ms: 1_000,
            short_limit: 100,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 60_000,
            application_limit: 500,
        }
    }

    fn api_key_spender() -> Spender {
        Spender {
            spender_type: SpenderType::ApiKey,
            spender_id: Some("key-1".to_string()),
        }
    }

    fn application_spender(universal_identifier: &str) -> Spender {
        Spender {
            spender_type: SpenderType::Application,
            spender_id: Some(universal_identifier.to_string()),
        }
    }

    #[test]
    fn api_key_principal_gets_the_short_and_the_long_window() {
        let buckets = build_api_speed_buckets(&settings(), "workspace-1", &[api_key_spender()]);

        assert_eq!(
            buckets
                .iter()
                .map(|bucket| bucket.key.clone())
                .collect::<Vec<_>>(),
            vec![
                "{workspace-1}:speed:API:API_REQUEST:apiKey:-:1".to_string(),
                "{workspace-1}:speed:API:API_REQUEST:apiKey:-:60".to_string(),
            ]
        );
        assert_eq!(buckets[0].burst, 100);
        assert_eq!(buckets[0].refill_per_window, 100);
        assert_eq!(buckets[0].window_ms, 1_000);
        assert_eq!(buckets[1].burst, 100);
        assert_eq!(buckets[1].refill_per_window, 100);
        assert_eq!(buckets[1].window_ms, 60_000);
    }

    #[test]
    fn the_short_window_comes_first_so_it_names_the_exhausted_scope() {
        let buckets = build_api_speed_buckets(&settings(), "workspace-1", &[api_key_spender()]);

        assert!(buckets[0].window_ms < buckets[1].window_ms);
    }

    #[test]
    fn the_api_key_bucket_carries_no_spender_id() {
        let buckets = build_api_speed_buckets(&settings(), "workspace-1", &[api_key_spender()]);

        assert_eq!(buckets[0].spender_id, None);
        assert!(buckets[0].key.ends_with(":apiKey:-:1"));
    }

    #[test]
    fn a_principal_without_an_api_key_gets_no_bucket() {
        let buckets = build_api_speed_buckets(&settings(), "workspace-1", &[]);

        assert!(buckets.is_empty());
    }

    #[test]
    fn the_application_bucket_scopes_to_the_server_tag_with_the_universal_identifier() {
        let buckets = build_api_speed_buckets(
            &settings(),
            "workspace-1",
            &[application_spender("3f7d3b11-2b64-4d17-9c1e-8f21a2b3c4d5")],
        );

        assert_eq!(buckets.len(), 1);
        assert_eq!(
            buckets[0].key,
            "{server}:speed:API:API_REQUEST:application:3f7d3b11-2b64-4d17-9c1e-8f21a2b3c4d5:60"
        );
        assert_eq!(buckets[0].burst, 500);
        assert_eq!(buckets[0].refill_per_window, 500);
        assert_eq!(buckets[0].window_ms, 60_000);
        assert_eq!(buckets[0].spender_type, SpenderType::Application);
        assert_eq!(
            buckets[0].spender_id,
            Some("3f7d3b11-2b64-4d17-9c1e-8f21a2b3c4d5".to_string())
        );
    }

    #[test]
    fn the_application_window_follows_the_configured_ttl() {
        let configured = ApiRateLimitSettings {
            application_ttl_ms: 2_500,
            application_limit: 7,
            ..settings()
        };

        let buckets = build_api_speed_buckets(
            &configured,
            "workspace-1",
            &[application_spender("app-uid")],
        );

        assert_eq!(
            buckets[0].key,
            "{server}:speed:API:API_REQUEST:application:app-uid:3"
        );
        assert_eq!(buckets[0].burst, 7);
        assert_eq!(buckets[0].refill_per_window, 7);
        assert_eq!(buckets[0].window_ms, 2_500);
    }

    #[test]
    fn an_application_spender_without_a_universal_identifier_gets_no_bucket() {
        let buckets = build_api_speed_buckets(
            &settings(),
            "workspace-1",
            &[Spender {
                spender_type: SpenderType::Application,
                spender_id: None,
            }],
        );

        assert!(buckets.is_empty());
    }

    #[test]
    fn the_application_bucket_comes_after_the_api_key_buckets() {
        let buckets = build_api_speed_buckets(
            &settings(),
            "workspace-1",
            &[api_key_spender(), application_spender("app-uid")],
        );

        assert_eq!(buckets.len(), 3);
        assert_eq!(buckets[0].spender_type, SpenderType::ApiKey);
        assert_eq!(buckets[1].spender_type, SpenderType::ApiKey);
        assert_eq!(buckets[2].spender_type, SpenderType::Application);
    }

    fn application_auth(
        universal_identifier: Option<&str>,
        carry_user_identity: bool,
    ) -> AuthContext {
        AuthContext {
            token_type: TokenType::Application,
            user_id: carry_user_identity.then(Uuid::new_v4),
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id: carry_user_identity.then(Uuid::new_v4),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: Some(ApplicationIdentity {
                application_id: Uuid::new_v4(),
                application_authorization_id: None,
                universal_identifier: universal_identifier.map(String::from),
                name: None,
            }),
            is_impersonating: false,
        }
    }

    #[test]
    fn the_application_principal_is_recognised_through_its_universal_identifier() {
        assert_eq!(
            spenders_from_auth(&application_auth(Some("app-uid"), false)),
            vec![Spender {
                spender_type: SpenderType::Application,
                spender_id: Some("app-uid".to_string()),
            }]
        );
    }

    #[test]
    fn an_application_acting_for_a_user_is_blind_to_the_cross_workspace_budget() {
        assert!(spenders_from_auth(&application_auth(Some("app-uid"), true)).is_empty());
    }

    #[test]
    fn an_application_without_a_universal_identifier_is_not_metered() {
        assert!(spenders_from_auth(&application_auth(None, false)).is_empty());
    }

    #[test]
    fn the_user_principal_is_left_alone() {
        let auth = AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id: Some(Uuid::new_v4()),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };

        assert!(spenders_from_auth(&auth).is_empty());
    }

    #[test]
    fn the_api_key_principal_is_recognised() {
        let api_key_id = Uuid::new_v4();
        let auth = AuthContext {
            token_type: crate::auth::jwt_service::TokenType::ApiKey,
            user_id: None,
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: Some(api_key_id),
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };

        assert_eq!(
            spenders_from_auth(&auth),
            vec![Spender {
                spender_type: SpenderType::ApiKey,
                spender_id: Some(api_key_id.to_string()),
            }]
        );
    }

    #[test]
    fn the_settings_follow_the_configured_values() {
        let mut config =
            crate::query::runner::test_support::test_config("postgres://unused".to_string());
        config.api_rate_limiting_short_ttl_in_ms = 2_500;
        config.api_rate_limiting_short_limit = 7;
        config.api_rate_limiting_long_ttl_in_ms = 90_000;
        config.api_rate_limiting_long_limit = 11;
        config.application_api_rate_limiting_ttl_in_ms = 15_000;
        config.application_api_rate_limiting_limit = 13;

        let settings = ApiRateLimitSettings::from_config(&config);

        assert_eq!(settings.short_ttl_ms, 2_500);
        assert_eq!(settings.short_limit, 7);
        assert_eq!(settings.long_ttl_ms, 90_000);
        assert_eq!(settings.long_limit, 11);
        assert_eq!(settings.application_ttl_ms, 15_000);
        assert_eq!(settings.application_limit, 13);
    }

    fn test_redis_url() -> Option<String> {
        std::env::var("TEST_REDIS_URL")
            .ok()
            .or_else(|| std::env::var("TEST_METADATA_REDIS_URL").ok())
    }

    fn spender() -> Spender {
        Spender {
            spender_type: SpenderType::ApiKey,
            spender_id: Some(Uuid::new_v4().to_string()),
        }
    }

    #[tokio::test]
    async fn the_bucket_admits_up_to_the_limit_and_then_refuses() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let workspace_id = Uuid::new_v4().to_string();
        let settings = ApiRateLimitSettings {
            short_ttl_ms: 30_000,
            short_limit: 2,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 60_000,
            application_limit: 500,
        };
        let spenders = vec![spender()];

        for _ in 0..2 {
            let admission =
                try_consume_api_speed_limit(&mut connection, &settings, &workspace_id, &spenders)
                    .await
                    .expect("consuming the bucket");

            assert_eq!(admission, Admission::Admitted);
        }

        let refused =
            try_consume_api_speed_limit(&mut connection, &settings, &workspace_id, &spenders)
                .await
                .expect("consuming the bucket");

        let Admission::Denied(error) = refused else {
            panic!("the bucket admitted a request past the limit");
        };

        assert_eq!(error.exhausted.limit_value, 2);
        assert_eq!(error.exhausted.burst_value, 2);
        assert_eq!(error.exhausted.remaining, 0);
        assert_eq!(error.exhausted.period_count, 30);
        assert_eq!(error.exhausted.period_unit, PERIOD_UNIT_SECOND);
        assert_eq!(error.exhausted.spender_type, SpenderType::ApiKey);
        assert!(error.exhausted.retry_after_ms > 0);
        assert_eq!(
            error.message,
            "Rate limit exceeded for apiKey: 2 requests per 30s."
        );
    }

    #[tokio::test]
    async fn the_bucket_refills_once_the_window_elapses() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let workspace_id = Uuid::new_v4().to_string();
        let settings = ApiRateLimitSettings {
            short_ttl_ms: 300,
            short_limit: 1,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 60_000,
            application_limit: 500,
        };
        let spenders = vec![spender()];

        let admitted =
            try_consume_api_speed_limit(&mut connection, &settings, &workspace_id, &spenders)
                .await
                .expect("consuming the bucket");
        assert_eq!(admitted, Admission::Admitted);

        let refused =
            try_consume_api_speed_limit(&mut connection, &settings, &workspace_id, &spenders)
                .await
                .expect("consuming the bucket");
        assert!(matches!(refused, Admission::Denied(_)));

        tokio::time::sleep(std::time::Duration::from_millis(400)).await;

        let readmitted =
            try_consume_api_speed_limit(&mut connection, &settings, &workspace_id, &spenders)
                .await
                .expect("consuming the bucket");
        assert_eq!(readmitted, Admission::Admitted);
    }

    #[tokio::test]
    async fn two_workspaces_keep_their_own_budget() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let settings = ApiRateLimitSettings {
            short_ttl_ms: 30_000,
            short_limit: 1,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 60_000,
            application_limit: 500,
        };
        let first_workspace = Uuid::new_v4().to_string();
        let second_workspace = Uuid::new_v4().to_string();
        let spenders = vec![spender()];

        let admitted =
            try_consume_api_speed_limit(&mut connection, &settings, &first_workspace, &spenders)
                .await
                .expect("consuming the bucket");
        assert_eq!(admitted, Admission::Admitted);

        let refused =
            try_consume_api_speed_limit(&mut connection, &settings, &first_workspace, &spenders)
                .await
                .expect("consuming the bucket");
        assert!(matches!(refused, Admission::Denied(_)));

        let other =
            try_consume_api_speed_limit(&mut connection, &settings, &second_workspace, &spenders)
                .await
                .expect("consuming the bucket");
        assert_eq!(other, Admission::Admitted);
    }

    #[tokio::test]
    async fn the_api_keys_of_a_workspace_share_one_counter() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let workspace_id = Uuid::new_v4().to_string();
        let settings = ApiRateLimitSettings {
            short_ttl_ms: 30_000,
            short_limit: 1,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 60_000,
            application_limit: 500,
        };

        let admitted =
            try_consume_api_speed_limit(&mut connection, &settings, &workspace_id, &[spender()])
                .await
                .expect("consuming the bucket");
        assert_eq!(admitted, Admission::Admitted);

        let refused =
            try_consume_api_speed_limit(&mut connection, &settings, &workspace_id, &[spender()])
                .await
                .expect("consuming the bucket");
        assert!(matches!(refused, Admission::Denied(_)));
    }

    #[tokio::test]
    async fn a_principal_without_an_api_key_consumes_nothing() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let settings = ApiRateLimitSettings {
            short_ttl_ms: 30_000,
            short_limit: 1,
            long_ttl_ms: 60_000,
            long_limit: 1,
            application_ttl_ms: 60_000,
            application_limit: 500,
        };

        for _ in 0..3 {
            let admission = try_consume_api_speed_limit(
                &mut connection,
                &settings,
                &Uuid::new_v4().to_string(),
                &[],
            )
            .await
            .expect("consuming the bucket");

            assert_eq!(admission, Admission::Admitted);
        }
    }

    #[tokio::test]
    async fn the_application_bucket_admits_up_to_the_limit_and_then_refuses() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let settings = ApiRateLimitSettings {
            short_ttl_ms: 30_000,
            short_limit: 100,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 30_000,
            application_limit: 2,
        };
        let universal_identifier = Uuid::new_v4().to_string();
        let spenders = vec![application_spender(&universal_identifier)];

        for _ in 0..2 {
            let admission = try_consume_api_speed_limit(
                &mut connection,
                &settings,
                &Uuid::new_v4().to_string(),
                &spenders,
            )
            .await
            .expect("consuming the bucket");

            assert_eq!(admission, Admission::Admitted);
        }

        let refused = try_consume_api_speed_limit(
            &mut connection,
            &settings,
            &Uuid::new_v4().to_string(),
            &spenders,
        )
        .await
        .expect("consuming the bucket");

        let Admission::Denied(error) = refused else {
            panic!("the application bucket admitted a request past the limit");
        };

        assert_eq!(error.exhausted.limit_value, 2);
        assert_eq!(error.exhausted.burst_value, 2);
        assert_eq!(error.exhausted.remaining, 0);
        assert_eq!(error.exhausted.period_count, 30);
        assert_eq!(error.exhausted.period_unit, PERIOD_UNIT_SECOND);
        assert_eq!(error.exhausted.spender_type, SpenderType::Application);
        assert_eq!(error.exhausted.spender_id, Some(universal_identifier));
        assert!(error.exhausted.retry_after_ms > 0);
        assert_eq!(
            error.message,
            "Rate limit exceeded for application: 2 requests per 30s."
        );
    }

    #[tokio::test]
    async fn the_application_counter_is_shared_across_workspaces() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let settings = ApiRateLimitSettings {
            short_ttl_ms: 30_000,
            short_limit: 100,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 30_000,
            application_limit: 1,
        };
        let universal_identifier = Uuid::new_v4().to_string();
        let spenders = vec![application_spender(&universal_identifier)];

        let admitted = try_consume_api_speed_limit(
            &mut connection,
            &settings,
            &Uuid::new_v4().to_string(),
            &spenders,
        )
        .await
        .expect("consuming the bucket");
        assert_eq!(admitted, Admission::Admitted);

        let refused = try_consume_api_speed_limit(
            &mut connection,
            &settings,
            &Uuid::new_v4().to_string(),
            &spenders,
        )
        .await
        .expect("consuming the bucket");
        assert!(matches!(refused, Admission::Denied(_)));
    }

    #[tokio::test]
    async fn separate_applications_keep_their_own_counter() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let settings = ApiRateLimitSettings {
            short_ttl_ms: 30_000,
            short_limit: 100,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 30_000,
            application_limit: 1,
        };

        let admitted = try_consume_api_speed_limit(
            &mut connection,
            &settings,
            &Uuid::new_v4().to_string(),
            &[application_spender(&Uuid::new_v4().to_string())],
        )
        .await
        .expect("consuming the bucket");
        assert_eq!(admitted, Admission::Admitted);

        let other = try_consume_api_speed_limit(
            &mut connection,
            &settings,
            &Uuid::new_v4().to_string(),
            &[application_spender(&Uuid::new_v4().to_string())],
        )
        .await
        .expect("consuming the bucket");
        assert_eq!(other, Admission::Admitted);
    }

    #[tokio::test]
    async fn an_application_acting_for_a_user_consumes_nothing() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let settings = ApiRateLimitSettings {
            short_ttl_ms: 30_000,
            short_limit: 100,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 30_000,
            application_limit: 1,
        };

        let auth = application_auth(Some("app-uid"), true);
        let spenders = spenders_from_auth(&auth);
        assert!(spenders.is_empty());

        for _ in 0..3 {
            let admission = try_consume_api_speed_limit(
                &mut connection,
                &settings,
                &Uuid::new_v4().to_string(),
                &spenders,
            )
            .await
            .expect("consuming the bucket");

            assert_eq!(admission, Admission::Admitted);
        }
    }

    #[tokio::test]
    async fn an_application_without_a_universal_identifier_consumes_nothing() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let client = redis::Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to the test Redis");

        let settings = ApiRateLimitSettings {
            short_ttl_ms: 30_000,
            short_limit: 100,
            long_ttl_ms: 60_000,
            long_limit: 100,
            application_ttl_ms: 30_000,
            application_limit: 1,
        };

        for _ in 0..3 {
            let admission = try_consume_api_speed_limit(
                &mut connection,
                &settings,
                &Uuid::new_v4().to_string(),
                &[Spender {
                    spender_type: SpenderType::Application,
                    spender_id: None,
                }],
            )
            .await
            .expect("consuming the bucket");

            assert_eq!(admission, Admission::Admitted);
        }
    }
}
