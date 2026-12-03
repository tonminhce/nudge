use axum::extract::Request;
use axum::extract::State;
use axum::http::Method;
use axum::response::Response;

use crate::auth::middleware::AuthContext;
use crate::routes::discovery::open_api;
use crate::routes::rest_app::rest_plane;
use crate::state::AppState;

pub(crate) async fn core_route(
    State(state): State<AppState>,
    _auth: AuthContext,
    method: Method,
    request: Request,
) -> Response {
    if method != Method::GET {
        return rest_plane(&state, request).await;
    }
    open_api::core(State(state)).await
}

pub(crate) async fn metadata_route(
    State(state): State<AppState>,
    _auth: AuthContext,
    method: Method,
    request: Request,
) -> Response {
    if method != Method::GET {
        return rest_plane(&state, request).await;
    }
    open_api::metadata(State(state)).await
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::header::CONTENT_TYPE;
    use axum::http::StatusCode;
    use axum::routing::any;
    use axum::Router;
    use http_body_util::BodyExt;
    use serde_json::Value;
    use tower::ServiceExt;
    use uuid::Uuid;

    use super::*;
    use crate::routes::json_charset::json_content_charset;
    use crate::routes::provider_envelope::JSON_CONTENT_TYPE;

    fn auth_context() -> AuthContext {
        let workspace_id = Uuid::parse_str("22222222-2222-4222-8222-222222222222")
            .expect("the test workspace identifier");

        AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(workspace_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(workspace_id),
            workspace_member_id: Some(workspace_id),
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    fn test_state() -> AppState {
        let url =
            "postgres://postgres:postgres@127.0.0.1:5444/nudge_rest_open_api_alias_test".to_string();
        let mut config = crate::query::runner::test_support::test_config(url.clone());
        config.redis_url = "redis://127.0.0.1:6399".to_string();

        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy(&url)
            .expect("building the lazy postgres pool");
        let signing_keys = std::sync::Arc::new(crate::auth::signing_keys::SigningKeyManager::new(
            pool.clone(),
            vec!["rest-open-api-test-secret".to_string()],
        ));

        AppState {
            config: std::sync::Arc::new(config),
            core_pool: pool,
            redis: redis::Client::open("redis://127.0.0.1:6399").expect("opening the redis client"),
            signing_keys: signing_keys.clone(),
            jwt: std::sync::Arc::new(crate::auth::jwt_service::JwtService::new(
                "rest-open-api-test-secret".to_string(),
                signing_keys,
            )),
            metadata_cache: std::sync::Arc::new(
                crate::metadata::cache::WorkspaceFlatMapsCache::new(),
            ),
            permission_cache: std::sync::Arc::new(crate::permissions::PermissionCache::new()),
            event_streams: crate::events::EventStreamRegistry::default(),
        }
    }

    fn app() -> Router {
        Router::new()
            .route("/rest/open-api/core", any(core_route))
            .route("/rest/open-api/metadata", any(metadata_route))
            .layer(axum::middleware::from_fn(json_content_charset))
            .with_state(test_state())
    }

    async fn serve(method: Method, path: &str, authed: bool) -> (StatusCode, String, Value) {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .expect("building the request");
        if authed {
            request.extensions_mut().insert(auth_context());
        }
        read(app().oneshot(request).await.expect("serving the request")).await
    }

    async fn read(response: Response) -> (StatusCode, String, Value) {
        let status = response.status();
        let content_type = response.headers()[CONTENT_TYPE]
            .to_str()
            .expect("readable content type")
            .to_owned();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("reading the response body")
            .to_bytes();
        let document = serde_json::from_slice::<Value>(&bytes).expect("json body");
        (status, content_type, document)
    }

    #[tokio::test]
    async fn an_authenticated_alias_serves_the_discovery_document() {
        for (path, name) in [
            ("/rest/open-api/core", "core"),
            ("/rest/open-api/metadata", "metadata"),
        ] {
            let (status, content_type, document) = serve(Method::GET, path, true).await;
            let server_url = "http://localhost:3996";
            assert_eq!(status, StatusCode::OK, "leg {path}");
            assert_eq!(content_type, JSON_CONTENT_TYPE, "leg {path}");
            assert_eq!(
                document["openapi"], "3.1.1",
                "the alias must answer with a document, not the record plane"
            );
            assert_eq!(
                document["paths"],
                open_api::base_schema(name, server_url)["paths"],
                "leg {path}"
            );
            assert_eq!(
                document["servers"][0]["url"],
                open_api::base_schema(name, server_url)["servers"][0]["url"],
                "leg {path}"
            );
        }
    }

    #[tokio::test]
    async fn an_anonymous_alias_keeps_the_bare_missing_token_refusal() {
        for path in ["/rest/open-api/core", "/rest/open-api/metadata"] {
            let (status, content_type, document) = serve(Method::GET, path, false).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "leg {path}");
            assert_eq!(content_type, "application/json", "leg {path}");
            assert_eq!(
                document,
                serde_json::json!({
                    "statusCode": 403,
                    "error": "FORBIDDEN_EXCEPTION",
                    "messages": ["Missing authentication token"]
                }),
                "leg {path}"
            );
        }
    }
}
