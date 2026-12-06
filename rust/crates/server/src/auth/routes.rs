use axum::extract::ConnectInfo;
use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, SET_COOKIE};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use std::net::SocketAddr;

use super::error::AuthResult;
use super::service::{self, LoginTokenInput};
use super::session::{self, CreationOrigin, SessionRequestContext};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/tokens", post(auth_tokens))
        .route("/auth/token", post(renew_token))
        .route("/auth/sign-out", post(sign_out))
        .route("/auth/apps/client-metadata.json", get(apps_client_metadata))
        .merge(super::two_factor::router())
        .merge(super::account_tokens::router())
        .merge(super::workspace_lifecycle::router())
        .merge(super::sso::router())
}

fn response_with_cookies(
    status: StatusCode,
    body: serde_json::Value,
    cookies: Vec<HeaderValue>,
) -> Response {
    let mut response = (status, Json(body)).into_response();

    for cookie in cookies {
        response.headers_mut().append(SET_COOKIE, cookie);
    }

    response
}

fn session_context(headers: &HeaderMap, addr: Option<SocketAddr>) -> SessionRequestContext<'_> {
    SessionRequestContext {
        headers,
        ip_address: addr.map(|addr| addr.ip().to_string()),
    }
}

async fn auth_tokens(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<LoginTokenInput>,
) -> AuthResult<Response> {
    let (issued, email, user_id) = service::get_auth_tokens_from_login_token(&state, input).await?;

    let context = session_context(&headers, Some(addr));
    let cookies =
        session::issue_session_for_token_pair(&state, &context, &issued, CreationOrigin::SignIn)
            .await?;

    Ok(response_with_cookies(
        StatusCode::OK,
        json!({
            "accessToken": issued.access_token,
            "refreshToken": issued.refresh_token,
            "user": { "id": user_id, "email": email },
        }),
        cookies,
    ))
}

async fn renew_token(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<service::RenewTokenInput>,
) -> AuthResult<Response> {
    let issued = service::renew_token(&state, &input.refresh_token).await?;

    let context = session_context(&headers, Some(addr));
    let cookies = session::issue_session_for_token_pair(
        &state,
        &context,
        &issued,
        CreationOrigin::RenewalBridge,
    )
    .await?;

    Ok(response_with_cookies(
        StatusCode::OK,
        json!({
            "accessToken": issued.access_token,
            "refreshToken": issued.refresh_token,
        }),
        cookies,
    ))
}

async fn sign_out(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Option<Json<service::SignOutInput>>,
) -> AuthResult<Response> {
    let session_token = session::extract_session_token(&headers, &state.config);

    let refresh_token = body.and_then(|Json(body)| body.refresh_token);

    session::sign_out(&state, session_token.as_deref(), refresh_token.as_deref()).await?;

    let mut cookies = Vec::new();

    if session::has_session_cookie(&headers) {
        cookies = session::session_cookie_clear_values(&state.config);
    }

    Ok(response_with_cookies(
        StatusCode::OK,
        json!({ "success": true }),
        cookies,
    ))
}

const CLIENT_SOFTWARE_VERSION: &str = "2.61.0";
const CLIENT_METADATA_CONTENT_TYPE: &str = "application/json; charset=utf-8";
const CLIENT_METADATA_CACHE_CONTROL: &str = "public, max-age=3600";

fn client_metadata_document(server_url: &str, frontend_url: &str) -> serde_json::Value {
    let server_base = server_url.trim_end_matches('/');
    let frontend_base = frontend_url.trim_end_matches('/');

    json!({
        "client_id": format!("{server_base}/auth/apps/client-metadata.json"),
        "client_name": "Twenty",
        "client_uri": "https://twenty.com",
        "logo_uri": format!("{frontend_base}/images/icons/ios/192.png"),
        "software_id": "twenty",
        "software_version": CLIENT_SOFTWARE_VERSION,
        "redirect_uris": [format!("{server_base}/auth/apps/callback")],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    })
}

async fn apps_client_metadata(State(state): State<AppState>) -> Response {
    let document = client_metadata_document(&state.config.server_url, &state.config.frontend_url);

    let mut response = (StatusCode::OK, Json(document)).into_response();

    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static(CLIENT_METADATA_CONTENT_TYPE),
    );
    response.headers_mut().insert(
        CACHE_CONTROL,
        HeaderValue::from_static(CLIENT_METADATA_CACHE_CONTROL),
    );

    response
}

#[cfg(test)]
mod tests {
    use super::client_metadata_document;
    use serde_json::json;

    #[test]
    fn client_metadata_document_matches_the_reference_contract() {
        let document = client_metadata_document("http://localhost:3001/", "http://localhost:3000/");

        let keys: Vec<&str> = document
            .as_object()
            .expect("client metadata is an object")
            .keys()
            .map(|key| key.as_str())
            .collect();

        assert_eq!(
            keys,
            vec![
                "client_id",
                "client_name",
                "client_uri",
                "logo_uri",
                "software_id",
                "software_version",
                "redirect_uris",
                "grant_types",
                "response_types",
                "token_endpoint_auth_method",
            ]
        );
        assert_eq!(
            document["client_id"],
            "http://localhost:3001/auth/apps/client-metadata.json"
        );
        assert_eq!(
            document["logo_uri"],
            "http://localhost:3000/images/icons/ios/192.png"
        );
        assert_eq!(document["client_name"], "Twenty");
        assert_eq!(document["client_uri"], "https://twenty.com");
        assert_eq!(document["software_id"], "twenty");
        assert_eq!(document["software_version"], "2.61.0");
        assert_eq!(
            document["redirect_uris"],
            json!(["http://localhost:3001/auth/apps/callback"])
        );
        assert_eq!(
            document["grant_types"],
            json!(["authorization_code", "refresh_token"])
        );
        assert_eq!(document["response_types"], json!(["code"]));
        assert_eq!(document["token_endpoint_auth_method"], "none");
    }

    #[test]
    fn client_metadata_document_keeps_a_configured_base_without_a_trailing_slash() {
        let document =
            client_metadata_document("https://api.example.com", "https://app.example.com");

        assert_eq!(
            document["client_id"],
            "https://api.example.com/auth/apps/client-metadata.json"
        );
        assert_eq!(
            document["redirect_uris"],
            json!(["https://api.example.com/auth/apps/callback"])
        );
        assert_eq!(
            document["logo_uri"],
            "https://app.example.com/images/icons/ios/192.png"
        );
    }

    #[test]
    fn the_check_user_flow_is_routed_on_the_metadata_plane_only() {
        let source = include_str!("routes.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];

        assert!(!router.contains("/auth/check-user"));
        assert!(!product.contains("async fn check_user"));
    }

    #[test]
    fn the_current_user_flow_is_routed_on_the_metadata_plane_only() {
        let source = include_str!("routes.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];
        let dispatcher = include_str!("../metadata/api/handlers.rs");

        assert!(
            !router.contains("/auth/me"),
            "the REST identity route must stay dropped: metadata currentUser carries it"
        );
        assert!(!product.contains("async fn me("));
        assert!(
            dispatcher.contains("\"currentUser\" if ctx.is_query => current_user(ctx).await"),
            "the identity root has no metadata dispatch arm while the REST route is gone"
        );
    }

    #[test]
    fn the_credentials_to_login_token_flow_is_routed_on_the_metadata_plane_only() {
        let source = include_str!("routes.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];
        let dispatcher = include_str!("../metadata/api/handlers.rs");

        assert!(
            !router.contains("/auth/login-token"),
            "the REST credential route must stay dropped: metadata getLoginTokenFromCredentials carries it"
        );
        assert!(!product.contains("async fn login_token("));
        assert!(
            dispatcher.contains("async fn get_login_token_from_credentials("),
            "the credentials root has no metadata implementation"
        );
        assert!(
            dispatcher.contains("GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD =>"),
            "the metadata carrier loses its dispatch arm while the REST route is gone"
        );
    }

    #[test]
    fn the_sso_exchange_token_flow_is_routed_on_the_metadata_plane_only() {
        let source = include_str!("sso.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];
        let dispatcher = include_str!("../metadata/api/handlers.rs");

        assert!(
            !router.contains("/auth/sso/exchange-token"),
            "the REST SSO exchange route must stay dropped: metadata \
             getAuthTokensFromSSOExchangeToken carries the redemption"
        );
        assert!(
            !product.contains("async fn exchange_token("),
            "the REST SSO exchange handler survives with no route to serve it"
        );
        assert!(
            dispatcher.contains("\"getAuthTokensFromSSOExchangeToken\" =>"),
            "the SSO exchange flow has no metadata dispatch arm while the REST route is gone"
        );
        assert!(
            dispatcher.contains("crate::auth::sso::flow::consume_sso_exchange_token"),
            "the metadata arm stopped consuming the exchange token, so redemption is unreachable"
        );
    }

    #[test]
    fn the_otp_token_flow_is_routed_on_the_metadata_plane_only() {
        let source = include_str!("two_factor.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];
        let dispatcher = include_str!("../metadata/api/handlers.rs");

        assert!(
            !router.contains("/auth/otp/tokens"),
            "the REST otp-token route must stay dropped: metadata getAuthTokensFromOTP carries it"
        );
        assert!(
            !product.contains("async fn otp_tokens("),
            "the REST otp-token handler survives with no route to serve it"
        );
        assert!(
            dispatcher.contains("\"getAuthTokensFromOTP\" =>"),
            "getAuthTokensFromOTP loses its dispatch arm while the REST route is gone"
        );
        assert!(
            dispatcher.contains("crate::auth::two_factor::get_auth_tokens_from_otp"),
            "the metadata root stopped calling the otp service, so the verification contract moved"
        );
    }

    #[test]
    fn the_recovery_code_token_flow_is_routed_on_the_metadata_plane_only() {
        let source = include_str!("two_factor.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];
        let dispatcher = include_str!("../metadata/api/handlers.rs");

        assert!(
            !router.contains("/auth/otp/recovery/tokens"),
            "the REST recovery-token route must stay dropped: metadata \
             getAuthTokensFromTwoFactorAuthenticationRecoveryCode carries it"
        );
        assert!(
            !product.contains("async fn recovery_tokens("),
            "the REST recovery-token handler survives with no route to serve it"
        );
        assert!(
            dispatcher.contains("\"getAuthTokensFromTwoFactorAuthenticationRecoveryCode\" =>"),
            "the recovery-code root loses its dispatch arm while the REST route is gone"
        );
        assert!(
            dispatcher.contains("crate::auth::two_factor::redeem_recovery_code"),
            "the metadata root stopped calling the recovery service, so single-use redemption moved"
        );
    }

    #[test]
    fn the_roles_flow_is_routed_on_the_metadata_plane_only() {
        let source = include_str!("routes.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];
        let dispatcher = include_str!("../metadata/api/handlers.rs");
        let api_keys = include_str!("api_keys.rs");

        assert!(
            !router.contains("/auth/roles"),
            "the REST roles route must stay dropped: metadata getRoles carries it"
        );
        assert!(!product.contains("async fn roles("));
        assert!(
            !api_keys.contains("fn roles_json("),
            "the REST-only roles payload survives with no route to serve it"
        );
        assert!(
            dispatcher.contains("\"getRoles\""),
            "the metadata carrier root has no dispatch reference"
        );
        assert!(
            dispatcher.contains("super::roles::dispatch"),
            "the metadata carrier loses its dispatch target while the REST route is gone"
        );
    }

    #[test]
    fn the_api_key_flows_are_routed_on_the_metadata_plane_only() {
        let source = include_str!("routes.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];
        let dispatcher = include_str!("../metadata/api/handlers.rs");
        let api_keys = include_str!("api_keys.rs");

        assert!(
            !router.contains("/auth/api-keys"),
            "the REST api-key routes must stay dropped: metadata createApiKey, generateApiKeyToken and revokeApiKey carry them"
        );
        assert!(!product.contains("async fn create_api_key("));
        assert!(!product.contains("async fn api_key_token("));
        assert!(!product.contains("async fn revoke_api_key("));
        assert!(
            dispatcher
                .contains("\"createApiKey\" if !ctx.is_query => create_api_key_root(ctx).await"),
            "createApiKey loses its dispatch arm while the REST route is gone"
        );
        assert!(
            dispatcher
                .contains("\"generateApiKeyToken\" if !ctx.is_query => generate_api_key_token_root(ctx).await"),
            "generateApiKeyToken loses its dispatch arm while the REST route is gone"
        );
        assert!(
            dispatcher
                .contains("\"revokeApiKey\" if !ctx.is_query => revoke_api_key_root(ctx).await"),
            "revokeApiKey loses its dispatch arm while the REST route is gone"
        );
        assert!(
            !api_keys.contains("pub struct ApiKeyTokenInput"),
            "the api-key body DTOs existed only to deserialize the dropped routes"
        );
        assert!(
            !api_keys.contains("pub struct RevokeApiKeyInput"),
            "the api-key body DTOs existed only to deserialize the dropped routes"
        );
    }

    #[test]
    fn the_impersonate_and_activate_flows_are_routed_on_the_metadata_plane_only() {
        let source = include_str!("workspace_lifecycle.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];
        let dispatcher = include_str!("../metadata/api/handlers.rs");

        assert!(
            !router.contains("/auth/impersonate"),
            "the REST impersonate route must stay dropped: metadata impersonate carries it"
        );
        assert!(
            !router.contains("/auth/workspace/activate"),
            "the REST workspace-activate route must stay dropped: metadata activateWorkspace carries it"
        );
        assert!(
            dispatcher.contains("\"impersonate\" if !ctx.is_query => impersonate_root(ctx).await"),
            "impersonate loses its metadata dispatch arm while the REST route is gone"
        );
        assert!(
            dispatcher.contains(
                "\"activateWorkspace\" if !ctx.is_query => activate_workspace_root(ctx).await"
            ),
            "activateWorkspace loses its metadata dispatch arm while the REST route is gone"
        );
        assert!(
            dispatcher.contains("crate::auth::workspace_lifecycle::impersonate("),
            "the impersonate carrier no longer projects the shared handler it reused"
        );
        assert!(
            dispatcher.contains("crate::auth::workspace_lifecycle::activate_workspace("),
            "the activateWorkspace carrier no longer projects the shared handler it reused"
        );
    }

    #[test]
    fn a_dropped_auth_path_answers_the_reference_cannot_route_frame() {
        let auth_routers = [
            include_str!("routes.rs"),
            include_str!("account_tokens.rs"),
            include_str!("two_factor.rs"),
            include_str!("sso.rs"),
            include_str!("workspace_lifecycle.rs"),
        ];
        let mount = include_str!("../routes/mod.rs");

        for dropped in [
            "/auth/api-keys",
            "/auth/api-keys/token",
            "/auth/api-keys/revoke",
            "/auth/workspace-invitations/delete",
            "/auth/otp/backup-codes/status",
            "/auth/otp/method/delete",
            "/auth/otp/provision",
            "/auth/otp/provision-user",
            "/auth/otp/tokens",
            "/auth/otp/recovery/tokens",
            "/auth/otp/verify",
            "/auth/otp/backup-codes",
            "/auth/otp/recovery/generate",
            "/auth/check-user",
            "/auth/login-token",
            "/auth/me",
            "/auth/roles",
            "/auth/sso/exchange-token",
            "/auth/sign-up",
            "/auth/impersonate",
            "/auth/workspace/activate",
        ] {
            let registration = format!(".route(\"{dropped}\"");
            for router in &auth_routers {
                let product = router.split("#[cfg(test)]").next().expect("product region");
                assert!(
                    !product.contains(&registration),
                    "{dropped} is registered again on the REST plane; the reference 404s it with \
                     {{\"message\":\"Cannot POST {dropped}\",\"error\":\"Not Found\",\"statusCode\":404}} \
                     (rust/parity/auth-transport-2/drop-4-2026-12-05/ref-drop-paths-2026-12-05.txt, \
                     ref-already-dropped-paths-2026-12-05.txt)"
                );
            }
        }

        assert!(
            mount.contains("\"/auth\","),
            "/auth stopped being an owned api path, so a dropped route would serve the SPA shell \
             instead of the reference 404"
        );
        assert!(
            mount.contains("\"message\": format!(\"Cannot {} {}\", method, path),"),
            "the fallback stopped carrying the reference's cannot-route message"
        );
        assert!(
            mount.contains("\"error\": \"Not Found\",") && mount.contains("\"statusCode\": 404,"),
            "the fallback frame lost the reference's error and statusCode keys"
        );
        assert!(
            mount.contains(
                "if !owns_api_path(uri.path()) && matches!(method, Method::GET | Method::HEAD)"
            ),
            "a GET on a dropped /auth path can reach the SPA shell again"
        );
        assert!(
            mount.contains("cannot_route_response(&method, &path)"),
            "a method mismatch no longer becomes the reference 404, so POST on a dropped GET-only \
             path answers a bodyless 405"
        );
    }

    fn frame_probe_app() -> axum::Router {
        // These legs are answered before any redis or pool access, so the state's client is never
        // used; an exported TEST_REDIS_URL is honoured when the harness provides one, and the
        // fallback host is RFC 2606 reserved so no ambient instance can be adopted by a port literal.
        let redis_url = crate::app_billing::test_support::test_redis_url()
            .unwrap_or_else(|| "redis://auth-frame-pins.invalid".to_string());
        crate::routes::router(crate::app_billing::test_support::redis_only_state(
            &redis_url,
        ))
    }

    async fn assert_cannot_route_frame(app: &axum::Router, method: axum::http::Method, path: &str) {
        use axum::body::Body;
        use axum::extract::Request;
        use axum::http::header::CONTENT_TYPE;
        use axum::http::StatusCode;
        use tower::ServiceExt;

        let response = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(method.clone())
                    .uri(path)
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("serving the request");

        assert_eq!(
            response.status(),
            StatusCode::NOT_FOUND,
            "{method} {path} with no credential leaves the reference's 404, which is what it \
             answers because no controller serves the path \
             (ref-missing-token-rebaseline-2026-12-05.txt)"
        );
        assert_eq!(
            response.headers()[CONTENT_TYPE],
            "application/json; charset=utf-8",
            "{method} {path} lost the content type the reference sends for this refusal"
        );

        let bytes = axum::body::to_bytes(response.into_body(), 512)
            .await
            .expect("readable body");
        let document: serde_json::Value = serde_json::from_slice(&bytes)
            .unwrap_or_else(|error| panic!("{method} {path} answered a non-JSON body: {error}"));
        let object = document
            .as_object()
            .expect("the refusal body is a JSON object");

        assert_eq!(
            document["message"],
            json!(format!("Cannot {method} {path}")),
            "{method} {path} answered a message other than the reference's cannot-route one"
        );
        assert_eq!(
            document["error"],
            json!("Not Found"),
            "{method} {path} lost the reference's error key"
        );
        assert_eq!(
            document["statusCode"],
            json!(404),
            "{method} {path} lost the reference's statusCode key"
        );

        let mut keys: Vec<&str> = object.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            vec!["error", "message", "statusCode"],
            "{method} {path} answered a body whose key set is not the reference's three keys"
        );
        assert!(
            object.get("extensions").is_none(),
            "{method} {path} leaked a GraphQL extensions envelope into a REST 404"
        );
        assert!(
            object.get("subCode").is_none(),
            "{method} {path} leaked a subCode into a REST 404"
        );
    }

    #[tokio::test]
    async fn auth_api_keys_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/api-keys").await;
        }
    }

    #[tokio::test]
    async fn auth_api_keys_token_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/api-keys/token").await;
        }
    }

    #[tokio::test]
    async fn auth_api_keys_revoke_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/api-keys/revoke").await;
        }
    }

    #[tokio::test]
    async fn auth_workspace_invitations_delete_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/workspace-invitations/delete").await;
        }
    }

    #[tokio::test]
    async fn auth_impersonate_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/impersonate").await;
        }
    }

    #[tokio::test]
    async fn auth_workspace_activate_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/workspace/activate").await;
        }
    }

    #[tokio::test]
    async fn auth_otp_backup_codes_status_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/otp/backup-codes/status").await;
        }
    }

    #[tokio::test]
    async fn auth_otp_method_delete_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/otp/method/delete").await;
        }
    }

    #[tokio::test]
    async fn auth_otp_provision_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/otp/provision").await;
        }
    }

    #[tokio::test]
    async fn auth_otp_provision_user_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/otp/provision-user").await;
        }
    }

    #[tokio::test]
    async fn auth_otp_verify_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/otp/verify").await;
        }
    }

    #[tokio::test]
    async fn auth_otp_backup_codes_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/otp/backup-codes").await;
        }
    }

    #[tokio::test]
    async fn auth_otp_recovery_generate_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/otp/recovery/generate").await;
        }
    }

    #[tokio::test]
    async fn auth_sign_up_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/sign-up").await;
        }
    }

    #[test]
    fn the_sign_up_flow_is_routed_on_the_metadata_plane_only() {
        let source = include_str!("routes.rs");
        let product = source.split("#[cfg(test)]").next().expect("product region");
        let start = product.find("pub fn router()").expect("router");
        let router = &product[start..start + product[start..].find("\n}").expect("router end")];
        let dispatcher = include_str!("../metadata/api/handlers.rs");
        let selection = include_str!("../metadata/api/selection.rs");

        assert!(
            !router.contains("/auth/sign-up"),
            "the dropped REST path is registered again; the reference answers it with \
             {{\"message\":\"Cannot POST /auth/sign-up\",\"error\":\"Not Found\",\"statusCode\":404}} \
             (rust/parity/auth-transport-2/reference-404-frames/reference-404-frames.json)"
        );
        assert!(
            !product.contains("async fn sign_up("),
            "the dropped route's handler must not be revived behind the carrier"
        );
        assert!(
            dispatcher.contains("SIGN_UP_FIELD => sign_up("),
            "the carrier root the REST route migrated onto lost its dispatch arm"
        );
        assert!(
            dispatcher.contains("async fn sign_up("),
            "the carrier root the REST route migrated onto must exist"
        );
        // Both consumers of the migrated flow post the reference's six arguments and read the token
        // out of the node the root names: front-app/src/auth.rs and tools/seed-parity-fixture.py.
        for argument in [
            "email",
            "password",
            "captchaToken",
            "locale",
            "verifyEmailRedirectPath",
            "affiliatePartnerName",
        ] {
            assert!(
                selection.contains(&format!("\"{argument}\"")),
                "the carrier stops declaring the reference's {argument} argument, which the \
                 migrated sign-up callers send"
            );
        }
        assert!(
            dispatcher.contains("\"availableWorkspacesForSignUp\""),
            "the carrier root stops naming the workspace it founded, so the fixture has no \
             workspace to seed"
        );
    }

    #[tokio::test]
    async fn auth_check_user_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/check-user").await;
        }
    }

    #[tokio::test]
    async fn auth_login_token_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/login-token").await;
        }
    }

    #[tokio::test]
    async fn auth_me_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/me").await;
        }
    }

    #[tokio::test]
    async fn auth_roles_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/roles").await;
        }
    }

    #[tokio::test]
    async fn auth_sso_exchange_token_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/sso/exchange-token").await;
        }
    }

    #[tokio::test]
    async fn auth_otp_tokens_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/otp/tokens").await;
        }
    }

    #[tokio::test]
    async fn auth_otp_recovery_tokens_answers_the_reference_frame() {
        let app = frame_probe_app();
        for method in [axum::http::Method::GET, axum::http::Method::POST] {
            assert_cannot_route_frame(&app, method, "/auth/otp/recovery/tokens").await;
        }
    }

    #[tokio::test]
    async fn every_still_mounted_auth_path_answers_a_handler_frame_not_the_cannot_route_one() {
        use axum::body::Body;
        use axum::extract::Request;
        use axum::http::header::CONTENT_TYPE;
        use axum::http::Method;
        use axum::http::StatusCode;
        use tower::ServiceExt;

        let redis_url = crate::app_billing::test_support::test_redis_url()
            .unwrap_or_else(|| "redis://auth-frame-pins.invalid".to_string());
        let app = crate::routes::router(crate::app_billing::test_support::redis_only_state(
            &redis_url,
        ));

        for (method, path) in [
            (Method::POST, "/auth/workspace-invitations"),
            (Method::GET, "/auth/workspace-invitations"),
            (Method::POST, "/auth/workspace-invitations/accept"),
            (Method::POST, "/auth/tokens"),
            (Method::POST, "/auth/token"),
            (Method::POST, "/auth/sign-out"),
            (Method::POST, "/auth/workspace"),
            (Method::POST, "/auth/impersonation/tokens"),
            (Method::POST, "/auth/stop-impersonation"),
        ] {
            let body = if method == Method::POST {
                Body::from("{}")
            } else {
                Body::empty()
            };
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method.clone())
                        .uri(path)
                        .header(CONTENT_TYPE, "application/json")
                        .body(body)
                        .expect("request builds"),
                )
                .await
                .expect("serving the request");

            let status = response.status();
            let served_type = response
                .headers()
                .get(CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .unwrap_or("non-ascii")
                .to_string();
            let bytes = axum::body::to_bytes(response.into_body(), 4_096)
                .await
                .unwrap_or_default();
            let text = String::from_utf8_lossy(&bytes).replace(' ', "");

            assert!(
                !(status == StatusCode::NOT_FOUND && text.contains("\"Cannot")),
                "{method} {path} answers the reference's cannot-route frame, so the .route() literal \
                 is out of the product region and its rest-route-extra row closed - drop this leg \
                 (the carrier census in ROW.md names what unblocked it)"
            );
            println!(
                "MOUNTED_LEG {method} {path} http={} ct={} body={}",
                status.as_u16(),
                served_type,
                text.chars().take(120).collect::<String>()
            );
        }
    }
}
