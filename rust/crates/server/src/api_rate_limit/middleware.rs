use axum::extract::FromRequestParts;
use axum::extract::Request;
use axum::extract::State;
use axum::middleware::Next;
use axum::response::Response;

use crate::auth::middleware::AuthContext;
use crate::state::AppState;

use super::error::graphql_denial_response;
use super::error::graphql_unavailable_response;
use super::error::rest_denial_response;
use super::error::rest_unavailable_response;
use super::spenders_from_auth;
use super::try_consume_api_speed_limit;
use super::Admission;
use super::ApiRateLimitSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiSurface {
    Graphql,
    Rest,
}

impl ApiSurface {
    fn denial(self, error: &super::RateLimitError) -> Response {
        match self {
            ApiSurface::Graphql => graphql_denial_response(error),
            ApiSurface::Rest => rest_denial_response(error),
        }
    }

    fn unavailable(self) -> Response {
        match self {
            ApiSurface::Graphql => graphql_unavailable_response(),
            ApiSurface::Rest => rest_unavailable_response(),
        }
    }
}

pub async fn graphql_rate_limit(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    enforce(state, request, next, ApiSurface::Graphql).await
}

pub async fn rest_rate_limit(
    State(state): State<AppState>,
    request: Request,
    next: Next,
) -> Response {
    enforce(state, request, next, ApiSurface::Rest).await
}

async fn enforce(state: AppState, request: Request, next: Next, surface: ApiSurface) -> Response {
    let (mut parts, body) = request.into_parts();

    let auth = match AuthContext::from_request_parts(&mut parts, &state).await {
        Ok(context) => context,
        Err(_) => return next.run(Request::from_parts(parts, body)).await,
    };

    parts.extensions.insert(auth.clone());

    let Some(workspace_id) = auth.workspace_id else {
        return next.run(Request::from_parts(parts, body)).await;
    };

    let spenders = spenders_from_auth(&auth);

    if spenders.is_empty() {
        return next.run(Request::from_parts(parts, body)).await;
    }

    let settings = ApiRateLimitSettings::from_config(&state.config);
    let mut connection = match state.redis.get_multiplexed_async_connection().await {
        Ok(connection) => connection,
        Err(error) => {
            tracing::error!(%error, "the api rate limit bucket is unavailable; refusing the request");
            return surface.unavailable();
        }
    };

    let admission = match try_consume_api_speed_limit(
        &mut connection,
        &settings,
        &workspace_id.to_string(),
        &spenders,
    )
    .await
    {
        Ok(admission) => admission,
        Err(error) => {
            tracing::error!(%error, "the api rate limit bucket failed; refusing the request");
            return surface.unavailable();
        }
    };

    match admission {
        Admission::Admitted => next.run(Request::from_parts(parts, body)).await,
        Admission::Denied(error) => {
            tracing::info!(
                workspace_id = %workspace_id,
                spender_type = error.exhausted.spender_type.as_str(),
                retry_after_ms = error.exhausted.retry_after_ms,
                "the api rate limit refused the request"
            );
            surface.denial(&error)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::body::Body;
    use axum::http::Method;
    use axum::http::StatusCode;
    use axum::middleware;
    use axum::response::Response;
    use axum::routing::get;
    use axum::routing::post;
    use axum::Json;
    use axum::Router;
    use http_body_util::BodyExt;
    use redis::Client;
    use serde_json::json;
    use serde_json::Value;
    use sqlx::postgres::PgPoolOptions;
    use tower::ServiceExt;
    use uuid::Uuid;

    use crate::auth::jwt_service::JwtService;
    use crate::auth::jwt_service::TokenType;
    use crate::auth::middleware::ApplicationIdentity;
    use crate::auth::middleware::AuthContext;
    use crate::auth::signing_keys::SigningKeyManager;
    use crate::events::EventStreamRegistry;
    use crate::metadata::cache::WorkspaceFlatMapsCache;
    use crate::permissions::PermissionCache;
    use crate::state::AppState;

    use super::graphql_rate_limit;
    use super::rest_rate_limit;

    fn test_redis_url() -> Option<String> {
        std::env::var("TEST_REDIS_URL")
            .ok()
            .or_else(|| std::env::var("TEST_METADATA_REDIS_URL").ok())
    }

    fn test_state(
        redis_url: &str,
        short_ttl_ms: u64,
        short_limit: u64,
        long_limit: u64,
        application_ttl_ms: u64,
        application_limit: u64,
    ) -> AppState {
        let mut config = crate::query::runner::test_support::test_config(
            "postgres://postgres:postgres@127.0.0.1:5432/nudge_rate_limit_test".to_string(),
        );
        config.redis_url = redis_url.to_string();
        config.api_rate_limiting_short_ttl_in_ms = short_ttl_ms;
        config.api_rate_limiting_short_limit = short_limit;
        config.api_rate_limiting_long_ttl_in_ms = 60_000;
        config.api_rate_limiting_long_limit = long_limit;
        config.application_api_rate_limiting_ttl_in_ms = application_ttl_ms;
        config.application_api_rate_limiting_limit = application_limit;

        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@127.0.0.1:5432/nudge_rate_limit_test")
            .expect("the lazy postgres pool");

        let signing_keys = Arc::new(SigningKeyManager::new(
            pool.clone(),
            vec!["rate-limit-test-secret".to_string()],
        ));
        let jwt = Arc::new(JwtService::new(
            "rate-limit-test-secret".to_string(),
            signing_keys.clone(),
        ));

        AppState {
            config: Arc::new(config),
            core_pool: pool,
            redis: Client::open(redis_url).expect("opening the test Redis client"),
            signing_keys,
            jwt,
            metadata_cache: Arc::new(WorkspaceFlatMapsCache::new()),
            permission_cache: Arc::new(PermissionCache::new()),
            event_streams: EventStreamRegistry::default(),
        }
    }

    fn api_key_auth(workspace_id: Uuid, api_key_id: Uuid) -> AuthContext {
        AuthContext {
            token_type: TokenType::ApiKey,
            user_id: None,
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: Some(api_key_id),
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    fn application_auth(workspace_id: Uuid, universal_identifier: &str) -> AuthContext {
        AuthContext {
            token_type: TokenType::Application,
            user_id: None,
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: Some(ApplicationIdentity {
                application_id: Uuid::new_v4(),
                application_authorization_id: None,
                universal_identifier: Some(universal_identifier.to_string()),
                name: None,
            }),
            is_impersonating: false,
        }
    }

    fn test_router(state: AppState) -> Router {
        Router::new()
            .route(
                "/graphql",
                post(|| async { Json(json!({ "data": {} })) }).layer(
                    middleware::from_fn_with_state(state.clone(), graphql_rate_limit),
                ),
            )
            .route(
                "/rest",
                get(|| async { Json(json!({ "data": {} })) }).layer(
                    middleware::from_fn_with_state(state.clone(), rest_rate_limit),
                ),
            )
            .with_state(state)
    }

    fn request_with_auth(method: Method, path: &str, auth: &AuthContext) -> axum::extract::Request {
        let mut request = axum::extract::Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .expect("building the request");

        request.extensions_mut().insert(auth.clone());

        request
    }

    async fn body_json(response: Response) -> Value {
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("reading the response body")
            .to_bytes();

        serde_json::from_slice(&bytes).expect("parsing the response body")
    }

    #[tokio::test]
    async fn the_graphql_entry_point_reports_the_refusal_in_the_body() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 1, 100, 60_000, 500);
        let workspace_id = Uuid::new_v4();
        let auth = api_key_auth(workspace_id, Uuid::new_v4());

        let admitted = test_router(state.clone())
            .oneshot(request_with_auth(Method::POST, "/graphql", &auth))
            .await
            .expect("sending the first request");
        assert_eq!(admitted.status(), StatusCode::OK);

        let refused = test_router(state)
            .oneshot(request_with_auth(Method::POST, "/graphql", &auth))
            .await
            .expect("sending the second request");
        assert_eq!(refused.status(), StatusCode::OK);

        let payload = body_json(refused).await;
        let extensions = &payload["errors"][0]["extensions"];

        assert_eq!(extensions["code"], "RATE_LIMITED");
        assert_eq!(extensions["subCode"], "RATE_LIMITED");
        assert_eq!(extensions["limitKind"], "speed");
        assert_eq!(extensions["exhaustedKind"], "limit");
        assert_eq!(extensions["limit"], 1);
        assert_eq!(extensions["remaining"], 0);
        assert_eq!(extensions["periodCount"], 30);
        assert_eq!(extensions["periodUnit"], "second");
        assert_eq!(extensions["scope"]["spenderType"], "apiKey");
        assert_eq!(extensions["scope"]["operationType"], "API_REQUEST");
        assert!(extensions["retryAfterMs"].as_u64().unwrap() > 0);
    }

    #[tokio::test]
    async fn the_rest_entry_point_refuses_with_the_rate_limit_headers() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 1, 100, 60_000, 500);
        let workspace_id = Uuid::new_v4();
        let auth = api_key_auth(workspace_id, Uuid::new_v4());

        let admitted = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the first request");
        assert_eq!(admitted.status(), StatusCode::OK);

        let refused = test_router(state)
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the second request");

        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(refused.headers().get("retry-after").unwrap(), "30");
        assert_eq!(refused.headers().get("x-ratelimit-limit").unwrap(), "1");
        assert_eq!(refused.headers().get("x-ratelimit-remaining").unwrap(), "0");
        assert!(
            refused
                .headers()
                .get("x-ratelimit-reset")
                .unwrap()
                .to_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
                > 0
        );

        let payload = body_json(refused).await;

        assert_eq!(payload["statusCode"], 429);
        assert_eq!(payload["error"], "RATE_LIMITED");
        assert_eq!(payload["messages"].as_array().unwrap().len(), 1);
        assert_eq!(payload["limitKind"], "speed");
        assert_eq!(payload["exhaustedKind"], "limit");
        assert_eq!(payload["limit"], 1);
        assert_eq!(payload["remaining"], 0);
        assert_eq!(payload["periodCount"], 30);
        assert_eq!(payload["periodUnit"], "second");
        assert_eq!(payload["retryAfterSeconds"], 30);
        assert_eq!(payload["scope"]["spenderType"], "apiKey");
    }

    #[tokio::test]
    async fn the_refusal_names_the_workspace_and_the_spender() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 1, 100, 60_000, 500);
        let workspace_id = Uuid::new_v4();
        let api_key_id = Uuid::new_v4();
        let auth = api_key_auth(workspace_id, api_key_id);

        let _ = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the first request");

        let refused = test_router(state)
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the second request");

        let payload = body_json(refused).await;
        let message = payload["messages"][0].as_str().unwrap().to_string();

        assert_eq!(
            message,
            "Rate limit exceeded for apiKey: 1 requests per 30s."
        );
    }

    #[tokio::test]
    async fn the_window_lets_the_caller_back_in() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 300, 1, 100, 60_000, 500);

        let workspace_id = Uuid::new_v4();
        let auth = api_key_auth(workspace_id, Uuid::new_v4());

        let admitted = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the first request");
        assert_eq!(admitted.status(), StatusCode::OK);

        let refused = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the second request");
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);

        tokio::time::sleep(std::time::Duration::from_millis(400)).await;

        let readmitted = test_router(state)
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the third request");
        assert_eq!(readmitted.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn two_workspaces_keep_their_own_budget() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 1, 100, 60_000, 500);
        let first_workspace = Uuid::new_v4();
        let second_workspace = Uuid::new_v4();
        let first_auth = api_key_auth(first_workspace, Uuid::new_v4());
        let second_auth = api_key_auth(second_workspace, Uuid::new_v4());

        let admitted = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &first_auth))
            .await
            .expect("sending the first request");
        assert_eq!(admitted.status(), StatusCode::OK);

        let refused = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &first_auth))
            .await
            .expect("sending the second request");
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);

        let other_workspace = test_router(state)
            .oneshot(request_with_auth(Method::GET, "/rest", &second_auth))
            .await
            .expect("sending the third request");
        assert_eq!(other_workspace.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn the_api_keys_of_a_workspace_share_one_counter() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 1, 100, 60_000, 500);
        let workspace_id = Uuid::new_v4();
        let first_auth = api_key_auth(workspace_id, Uuid::new_v4());
        let second_auth = api_key_auth(workspace_id, Uuid::new_v4());

        let admitted = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &first_auth))
            .await
            .expect("sending the first request");
        assert_eq!(admitted.status(), StatusCode::OK);

        let refused = test_router(state)
            .oneshot(request_with_auth(Method::GET, "/rest", &second_auth))
            .await
            .expect("sending the second request");
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn a_caller_without_an_api_key_is_left_alone() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 1, 100, 60_000, 500);
        let auth = AuthContext {
            token_type: TokenType::Access,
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

        for _ in 0..3 {
            let response = test_router(state.clone())
                .oneshot(request_with_auth(Method::GET, "/rest", &auth))
                .await
                .expect("sending the request");

            assert_eq!(response.status(), StatusCode::OK);
        }
    }

    #[tokio::test]
    async fn the_graphql_entry_point_refuses_an_application_past_its_budget() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 100, 100, 30_000, 1);
        let workspace_id = Uuid::new_v4();
        let universal_identifier = Uuid::new_v4().to_string();
        let auth = application_auth(workspace_id, &universal_identifier);

        let admitted = test_router(state.clone())
            .oneshot(request_with_auth(Method::POST, "/graphql", &auth))
            .await
            .expect("sending the first request");
        assert_eq!(admitted.status(), StatusCode::OK);

        let refused = test_router(state)
            .oneshot(request_with_auth(Method::POST, "/graphql", &auth))
            .await
            .expect("sending the second request");
        assert_eq!(refused.status(), StatusCode::OK);

        let payload = body_json(refused).await;
        let extensions = &payload["errors"][0]["extensions"];

        assert_eq!(extensions["code"], "RATE_LIMITED");
        assert_eq!(extensions["subCode"], "RATE_LIMITED");
        assert_eq!(extensions["limitKind"], "speed");
        assert_eq!(extensions["exhaustedKind"], "limit");
        assert_eq!(extensions["limit"], 1);
        assert_eq!(extensions["remaining"], 0);
        assert_eq!(extensions["periodCount"], 30);
        assert_eq!(extensions["periodUnit"], "second");
        assert_eq!(extensions["scope"]["spenderType"], "application");
        assert_eq!(extensions["scope"]["spenderId"], universal_identifier);
        assert_eq!(extensions["scope"]["operationType"], "API_REQUEST");
        assert!(extensions["retryAfterMs"].as_u64().unwrap() > 0);
    }

    #[tokio::test]
    async fn the_rest_entry_point_refuses_an_application_past_its_budget() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 100, 100, 30_000, 1);
        let workspace_id = Uuid::new_v4();
        let universal_identifier = Uuid::new_v4().to_string();
        let auth = application_auth(workspace_id, &universal_identifier);

        let admitted = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the first request");
        assert_eq!(admitted.status(), StatusCode::OK);

        let refused = test_router(state)
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the second request");

        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(refused.headers().get("retry-after").unwrap(), "30");
        assert_eq!(refused.headers().get("x-ratelimit-limit").unwrap(), "1");
        assert_eq!(refused.headers().get("x-ratelimit-remaining").unwrap(), "0");

        let payload = body_json(refused).await;

        assert_eq!(payload["statusCode"], 429);
        assert_eq!(payload["error"], "RATE_LIMITED");
        assert_eq!(
            payload["messages"][0],
            "Rate limit exceeded for application: 1 requests per 30s."
        );
        assert_eq!(payload["limitKind"], "speed");
        assert_eq!(payload["exhaustedKind"], "limit");
        assert_eq!(payload["limit"], 1);
        assert_eq!(payload["remaining"], 0);
        assert_eq!(payload["periodCount"], 30);
        assert_eq!(payload["periodUnit"], "second");
        assert_eq!(payload["retryAfterSeconds"], 30);
        assert_eq!(payload["scope"]["spenderType"], "application");
        assert_eq!(payload["scope"]["spenderId"], universal_identifier);
    }

    #[tokio::test]
    async fn the_application_budget_follows_the_application_across_workspaces() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 100, 100, 30_000, 1);
        let universal_identifier = Uuid::new_v4().to_string();

        let first = application_auth(Uuid::new_v4(), &universal_identifier);
        let second = application_auth(Uuid::new_v4(), &universal_identifier);

        let admitted = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &first))
            .await
            .expect("sending the first request");
        assert_eq!(admitted.status(), StatusCode::OK);

        let refused = test_router(state)
            .oneshot(request_with_auth(Method::GET, "/rest", &second))
            .await
            .expect("sending the second request");
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn an_application_acting_for_a_user_leaves_the_server_bucket_untouched() {
        let Some(url) = test_redis_url() else {
            return;
        };

        let state = test_state(&url, 30_000, 100, 100, 30_000, 1);
        let universal_identifier = Uuid::new_v4().to_string();

        let user_carried = AuthContext {
            token_type: TokenType::Application,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id: Some(Uuid::new_v4()),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: Some(ApplicationIdentity {
                application_id: Uuid::new_v4(),
                application_authorization_id: None,
                universal_identifier: Some(universal_identifier.clone()),
                name: None,
            }),
            is_impersonating: false,
        };

        for _ in 0..3 {
            let response = test_router(state.clone())
                .oneshot(request_with_auth(Method::GET, "/rest", &user_carried))
                .await
                .expect("sending the user-carried request");

            assert_eq!(response.status(), StatusCode::OK);
        }

        let own_name = application_auth(Uuid::new_v4(), &universal_identifier);

        let admitted = test_router(state.clone())
            .oneshot(request_with_auth(Method::GET, "/rest", &own_name))
            .await
            .expect("sending the own-name request");
        assert_eq!(admitted.status(), StatusCode::OK);

        let refused = test_router(state)
            .oneshot(request_with_auth(Method::GET, "/rest", &own_name))
            .await
            .expect("sending the over-budget request");
        assert_eq!(refused.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn an_unreachable_redis_refuses_the_graphql_request_instead_of_admitting_it() {
        let state = test_state("redis://127.0.0.1:1/0", 30_000, 100, 100, 60_000, 500);
        let auth = api_key_auth(Uuid::new_v4(), Uuid::new_v4());

        let response = test_router(state)
            .oneshot(request_with_auth(Method::POST, "/graphql", &auth))
            .await
            .expect("sending the request against a dead redis");

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);

        let payload = body_json(response).await;
        let extensions = &payload["errors"][0]["extensions"];

        assert_eq!(extensions["code"], "SERVICE_UNAVAILABLE");
    }

    #[tokio::test]
    async fn an_unreachable_redis_refuses_the_rest_request_instead_of_admitting_it() {
        let state = test_state("redis://127.0.0.1:1/0", 30_000, 100, 100, 60_000, 500);
        let auth = api_key_auth(Uuid::new_v4(), Uuid::new_v4());

        let response = test_router(state)
            .oneshot(request_with_auth(Method::GET, "/rest", &auth))
            .await
            .expect("sending the request against a dead redis");

        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);

        let payload = body_json(response).await;

        assert_eq!(payload["statusCode"], 503);
        assert_eq!(payload["error"], "SERVICE_UNAVAILABLE");
        assert_eq!(
            payload["messages"][0],
            "The rate limit service is temporarily unavailable, please retry."
        );
    }
}
