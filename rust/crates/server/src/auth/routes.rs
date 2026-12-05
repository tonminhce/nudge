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
use super::middleware::AuthContext;
use super::service::{self, LoginTokenInput, SignUpInput};
use super::session::{self, CreationOrigin, SessionRequestContext};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/sign-up", post(sign_up))
        .route("/auth/tokens", post(auth_tokens))
        .route("/auth/token", post(renew_token))
        .route("/auth/sign-out", post(sign_out))
        .route("/auth/api-keys", post(create_api_key))
        .route("/auth/api-keys/token", post(api_key_token))
        .route("/auth/api-keys/revoke", post(revoke_api_key))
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

async fn sign_up(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<SignUpInput>,
) -> AuthResult<Response> {
    let signed_up = service::sign_up(&state, input).await?;

    let context = session_context(&headers, Some(addr));
    let cookies = session::issue_session_for_token_pair(
        &state,
        &context,
        &signed_up.tokens,
        CreationOrigin::SignIn,
    )
    .await?;

    Ok(response_with_cookies(
        StatusCode::CREATED,
        json!({
            "user": { "id": signed_up.user_id },
            "workspace": { "id": signed_up.workspace_id },
            "workspaceId": signed_up.workspace_id,
            "accessToken": signed_up.tokens.access_token,
            "refreshToken": signed_up.tokens.refresh_token,
        }),
        cookies,
    ))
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

async fn create_api_key(
    State(state): State<AppState>,
    context: AuthContext,
    Json(input): Json<super::api_keys::CreateApiKeyInput>,
) -> AuthResult<(StatusCode, Json<serde_json::Value>)> {
    let workspace_id = super::api_keys::workspace_id_from(&context)?;

    let created = super::api_keys::create_api_key(&state, workspace_id, input).await?;

    Ok((
        StatusCode::CREATED,
        Json(json!({
            "apiKey": {
                "id": created.id,
                "name": created.name,
                "expiresAt": created.expires_at.to_rfc3339(),
            },
        })),
    ))
}

async fn api_key_token(
    State(state): State<AppState>,
    context: AuthContext,
    Json(input): Json<super::api_keys::ApiKeyTokenInput>,
) -> AuthResult<Json<serde_json::Value>> {
    let workspace_id = super::api_keys::workspace_id_from(&context)?;

    let token = super::api_keys::generate_api_key_token(
        &state,
        workspace_id,
        input.api_key_id,
        match &input.expires_at {
            Some(raw) => Some(
                chrono::DateTime::parse_from_rfc3339(raw)
                    .map_err(|_| {
                        super::error::AuthError::invalid_input("expiresAt must be an ISO 8601 date")
                    })?
                    .with_timezone(&chrono::Utc),
            ),
            None => None,
        },
    )
    .await?;

    Ok(Json(json!({ "token": token })))
}

async fn revoke_api_key(
    State(state): State<AppState>,
    context: AuthContext,
    Json(input): Json<super::api_keys::RevokeApiKeyInput>,
) -> AuthResult<Json<serde_json::Value>> {
    let workspace_id = super::api_keys::workspace_id_from(&context)?;

    let revoked = super::api_keys::revoke_api_key(&state, workspace_id, input.id).await?;

    Ok(Json(json!({
        "apiKey": super::api_keys::api_key_json(&revoked),
    })))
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
}
