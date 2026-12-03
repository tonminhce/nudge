#[cfg(test)]
pub(crate) mod test_support;

pub mod charge;
pub mod credits;
pub mod throttle;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::any;
use axum::Router;
use serde_json::json;
use serde_json::Value;
use uuid::Uuid;

use crate::auth::jwt_service::TokenType;
use crate::auth::middleware::AuthContext;
use crate::routes::discovery::env_flag_or;
use crate::routes::discovery::json_response;
use crate::state::AppState;

pub const APP_BILLING_THROTTLE_LIMIT: u64 = 1_000;
pub const APP_BILLING_THROTTLE_TTL_MS: u64 = 60_000;
pub const IS_BILLING_ENABLED_ENV: &str = "IS_BILLING_ENABLED";
pub const IS_CONFIG_VARIABLES_IN_DB_ENABLED_ENV: &str = "IS_CONFIG_VARIABLES_IN_DB_ENABLED";
pub const CONFIG_VARIABLE_TYPE: &str = "CONFIG_VARIABLE";

pub const FORBIDDEN_RESOURCE: &str = "Forbidden resource";
pub const PRINCIPAL_REFUSED: &str = "This endpoint is not available to this caller";
pub const APPLICATION_TOKEN_REQUIRED: &str =
    "App billing endpoint requires an APPLICATION_ACCESS token.";
pub(crate) const BODY_LIMIT: usize = 100 * 1024;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/app/billing/credits", any(credits::route))
        .route("/app/billing/charge", any(charge::route))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Principal {
    pub workspace_id: Uuid,
    pub application_id: Uuid,
    pub user_workspace_id: Option<Uuid>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Guard {
    Anonymous,
    PrincipalRefused,
    RequiresApplicationToken,
    Application(Principal),
}

pub(crate) fn config_from_db_enabled() -> bool {
    env_flag_or(IS_CONFIG_VARIABLES_IN_DB_ENABLED_ENV, true)
}

pub(crate) fn config_bool(value: &Value) -> Option<bool> {
    match value {
        Value::Bool(flag) => Some(*flag),
        Value::Number(number) => number.as_f64().map(|number| number != 0.0),
        Value::String(text) => {
            let lowered = text.to_lowercase();
            if matches!(lowered.as_str(), "true" | "on" | "yes" | "1") {
                Some(true)
            } else if matches!(lowered.as_str(), "false" | "off" | "no" | "0") {
                Some(false)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub(crate) async fn config_value(state: &AppState, key: &str) -> Option<Value> {
    if !config_from_db_enabled() {
        return None;
    }

    let row = sqlx::query_scalar::<_, Option<Value>>(
        "SELECT value FROM core.\"keyValuePair\" \
         WHERE type::text = $2 AND key = $1 AND \"userId\" IS NULL AND \"workspaceId\" IS NULL",
    )
    .bind(key)
    .bind(CONFIG_VARIABLE_TYPE)
    .fetch_optional(&state.core_pool)
    .await
    .ok()??;

    row
}

pub(crate) fn resolve_config_flag(from_database: Option<Value>, from_environment: bool) -> bool {
    match from_database.as_ref().and_then(config_bool) {
        Some(flag) => flag,
        None => from_environment,
    }
}

pub(crate) async fn billing_enabled(state: &AppState) -> bool {
    let from_database = if config_from_db_enabled() {
        config_value(state, IS_BILLING_ENABLED_ENV).await
    } else {
        None
    };

    resolve_config_flag(from_database, env_flag_or(IS_BILLING_ENABLED_ENV, false))
}

pub(crate) async fn guard(state: &AppState, parts: &mut Parts) -> Guard {
    let Ok(context) = AuthContext::from_request_parts(parts, state).await else {
        return Guard::Anonymous;
    };

    if context.token_type != TokenType::Application {
        return Guard::PrincipalRefused;
    }

    let (Some(workspace_id), Some(identity)) = (context.workspace_id, context.application) else {
        return Guard::RequiresApplicationToken;
    };

    Guard::Application(Principal {
        workspace_id,
        application_id: identity.application_id,
        user_workspace_id: context.user_workspace_id,
    })
}

fn nest_exception(status: StatusCode, message: &str, error: &str) -> Response {
    json_response(
        status,
        &json!({
            "message": message,
            "error": error,
            "statusCode": status.as_u16(),
        }),
    )
}

pub(crate) fn forbidden_resource() -> Response {
    nest_exception(StatusCode::FORBIDDEN, FORBIDDEN_RESOURCE, "Forbidden")
}

pub(crate) fn principal_refused() -> Response {
    nest_exception(StatusCode::FORBIDDEN, PRINCIPAL_REFUSED, "Forbidden")
}

pub(crate) fn application_token_required() -> Response {
    nest_exception(
        StatusCode::FORBIDDEN,
        APPLICATION_TOKEN_REQUIRED,
        "Forbidden",
    )
}

pub(crate) fn not_found_exception() -> Response {
    nest_exception(StatusCode::NOT_FOUND, "Not Found", "Not Found")
}

pub(crate) fn bad_request(message: &str) -> Response {
    nest_exception(StatusCode::BAD_REQUEST, message, "Bad Request")
}

pub(crate) fn admit(guard: Guard) -> Result<Principal, Box<Response>> {
    match guard {
        Guard::Anonymous => Err(Box::new(forbidden_resource())),
        Guard::PrincipalRefused => Err(Box::new(principal_refused())),
        Guard::RequiresApplicationToken => Err(Box::new(application_token_required())),
        Guard::Application(principal) => Ok(principal),
    }
}

pub(crate) fn bad_request_messages(messages: &[String]) -> Response {
    json_response(
        StatusCode::BAD_REQUEST,
        &json!({
            "message": messages,
            "error": "Bad Request",
            "statusCode": StatusCode::BAD_REQUEST.as_u16(),
        }),
    )
}

pub(crate) fn json_document(body: &[u8]) -> Value {
    serde_json::from_slice(body).unwrap_or(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_billing::test_support::redis_only_state;
    use crate::app_billing::test_support::test_redis_url;
    use crate::auth::jwt_service::TokenType;
    use crate::auth::middleware::ApplicationIdentity;
    use crate::auth::middleware::AuthContext;
    use crate::routes::discovery::nest_not_found;
    use axum::body::Body;
    use axum::extract::Request;
    use axum::http::header::CONTENT_TYPE;
    use axum::http::HeaderName;
    use axum::http::HeaderValue;
    use axum::http::Method;
    use tower::ServiceExt;

    async fn body_text(response: Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("read body")
            .to_vec();

        String::from_utf8(bytes).expect("utf8 body")
    }

    async fn body_of(response: Response) -> Value {
        serde_json::from_slice(body_text(response).await.as_bytes()).expect("json body")
    }

    fn state() -> AppState {
        redis_only_state(&test_redis_url().unwrap_or_else(|| "redis://127.0.0.1:6397".to_string()))
    }

    fn context(token_type: TokenType, application: Option<Uuid>) -> AuthContext {
        AuthContext {
            token_type,
            user_id: None,
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: application.map(|application_id| ApplicationIdentity {
                application_id,
                application_authorization_id: None,
                universal_identifier: None,
                name: None,
            }),
            is_impersonating: false,
        }
    }

    async fn ask(
        method: Method,
        path: &str,
        body: &str,
        credentials: Option<AuthContext>,
    ) -> Response {
        let mut request = Request::builder()
            .method(method)
            .uri(path)
            .header(CONTENT_TYPE, HeaderValue::from_static("application/json"))
            .body(Body::from(body.to_owned()))
            .expect("request builds");

        if let Some(credentials) = credentials {
            request.extensions_mut().insert(credentials);
        }

        routes()
            .with_state(state())
            .oneshot(request)
            .await
            .expect("the billing router serves the request")
    }

    #[tokio::test]
    async fn the_credentialless_legs_answer_the_measured_forbidden_resource() {
        for (method, path) in [
            (Method::GET, "/app/billing/credits"),
            (Method::POST, "/app/billing/charge"),
        ] {
            let response = ask(method.clone(), path, "{}", None).await;
            let text = body_text(response).await;

            assert_eq!(
                text,
                "{\"message\":\"Forbidden resource\",\"error\":\"Forbidden\",\"statusCode\":403}",
                "{method} {path}"
            );
            assert_eq!(text.len(), 69, "{method} {path}");
        }
    }

    #[tokio::test]
    async fn the_credentialless_legs_answer_charset_json_like_the_reference() {
        for (method, path) in [
            (Method::GET, "/app/billing/credits"),
            (Method::POST, "/app/billing/charge"),
        ] {
            let response = ask(method.clone(), path, "{}", None).await;

            assert_eq!(response.status(), StatusCode::FORBIDDEN, "{method} {path}");
            assert_eq!(
                response.headers().get(CONTENT_TYPE),
                Some(&HeaderValue::from_static("application/json; charset=utf-8")),
                "{method} {path}"
            );
            assert_eq!(
                response
                    .headers()
                    .get(HeaderName::from_static("transfer-encoding")),
                None,
                "{method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn a_principal_that_is_not_an_application_is_refused_before_the_pipe() {
        for token_type in [TokenType::Access, TokenType::ApiKey, TokenType::Refresh] {
            for (method, path) in [
                (Method::GET, "/app/billing/credits"),
                (Method::POST, "/app/billing/charge"),
            ] {
                let response = ask(
                    method.clone(),
                    path,
                    "{\"creditsUsedMicro\":-5,\"surprise\":1}",
                    Some(context(token_type, None)),
                )
                .await;
                let text = body_text(response).await;

                assert_eq!(
                    text,
                    "{\"message\":\"This endpoint is not available to this caller\",\"error\":\"Forbidden\",\"statusCode\":403}",
                    "{method} {path} with a {token_type:?} token"
                );
                assert_eq!(text.len(), 96, "{method} {path}");
            }
        }
    }

    #[tokio::test]
    async fn only_the_credits_route_names_the_missing_application_binding() {
        let credits = ask(
            Method::GET,
            "/app/billing/credits",
            "",
            Some(context(TokenType::Application, None)),
        )
        .await;
        let text = body_text(credits).await;

        assert_eq!(
            text,
            "{\"message\":\"App billing endpoint requires an APPLICATION_ACCESS token.\",\"error\":\"Forbidden\",\"statusCode\":403}"
        );
        assert_eq!(text.len(), 109);

        let charge = ask(
            Method::POST,
            "/app/billing/charge",
            "{\"creditsUsedMicro\":1,\"quantity\":1}",
            Some(context(TokenType::Application, None)),
        )
        .await;
        let body = body_of(charge).await;

        assert_eq!(
            body,
            json!({"message": "Not Found", "error": "Not Found", "statusCode": 404}),
            "billing is disabled by default, so the charge route refuses before the binding check"
        );
    }

    #[tokio::test]
    async fn an_undeclared_method_answers_the_express_route_miss() {
        let misses = [
            (Method::PUT, "/app/billing/credits", 82_usize),
            (Method::POST, "/app/billing/credits", 83),
            (Method::GET, "/app/billing/charge", 81),
        ];

        for (method, path, length) in misses {
            let response = ask(method.clone(), path, "{}", None).await;
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "{method} {path}");
            let text = body_text(response).await;
            let body: Value = serde_json::from_str(&text).expect("json body");

            assert_eq!(
                body,
                json!({
                    "message": format!("Cannot {method} {path}"),
                    "error": "Not Found",
                    "statusCode": 404,
                }),
                "{method} {path}"
            );
            assert_eq!(
                text.len(),
                length,
                "{method} {path} matches the reference byte count"
            );
        }
    }

    #[tokio::test]
    async fn the_guard_denials_keep_the_measured_nest_key_order() {
        assert_eq!(
            body_text(forbidden_resource()).await,
            "{\"message\":\"Forbidden resource\",\"error\":\"Forbidden\",\"statusCode\":403}"
        );
        assert_eq!(
            body_text(principal_refused()).await,
            "{\"message\":\"This endpoint is not available to this caller\",\"error\":\"Forbidden\",\"statusCode\":403}"
        );
        assert_eq!(
            body_text(application_token_required()).await,
            "{\"message\":\"App billing endpoint requires an APPLICATION_ACCESS token.\",\"error\":\"Forbidden\",\"statusCode\":403}"
        );
    }

    #[tokio::test]
    async fn the_denial_bodies_carry_the_measured_nest_envelope_length() {
        assert_eq!(body_text(forbidden_resource()).await.len(), 69);
        assert_eq!(body_text(principal_refused()).await.len(), 96);
        assert_eq!(body_text(application_token_required()).await.len(), 109);
    }

    #[tokio::test]
    async fn the_billing_disabled_not_found_answers_the_nest_default_body() {
        let response = not_found_exception();
        let body = body_of(response).await;

        assert_eq!(body["message"], "Not Found");
        assert_eq!(body["error"], "Not Found");
        assert_eq!(body["statusCode"], 404);
    }

    #[tokio::test]
    async fn a_billable_operation_refusal_answers_the_nest_bad_request_body() {
        let response = bad_request("Application declares no billable operation named \"greet\".");
        let body = body_of(response).await;

        assert_eq!(
            body["message"],
            "Application declares no billable operation named \"greet\"."
        );
        assert_eq!(body["error"], "Bad Request");
        assert_eq!(body["statusCode"], 400);
    }

    #[tokio::test]
    async fn only_an_application_principal_reaches_a_handler() {
        let principal = Principal {
            workspace_id: Uuid::new_v4(),
            application_id: Uuid::new_v4(),
            user_workspace_id: None,
        };

        assert_eq!(
            body_of(*admit(Guard::Anonymous).expect_err("anonymous denial")).await,
            body_of(forbidden_resource()).await
        );
        assert_eq!(
            body_of(*admit(Guard::PrincipalRefused).expect_err("principal denial")).await,
            body_of(principal_refused()).await
        );
        assert_eq!(
            body_of(*admit(Guard::RequiresApplicationToken).expect_err("unbound principal denial"))
                .await,
            body_of(application_token_required()).await
        );
        assert_eq!(
            admit(Guard::Application(principal.clone())).expect("principal"),
            principal
        );
    }

    #[tokio::test]
    async fn a_rejected_body_answers_the_nest_message_array_in_key_order() {
        let response = bad_request_messages(&[
            "quantity must be an integer number".to_string(),
            "creditsUsedMicro must not be less than 0".to_string(),
        ]);

        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body_text(response).await,
            "{\"message\":[\"quantity must be an integer number\",\"creditsUsedMicro must not be less than 0\"],\"error\":\"Bad Request\",\"statusCode\":400}"
        );
    }

    #[tokio::test]
    async fn a_method_mismatch_answers_the_express_route_miss_not_the_exception() {
        let mismatch = denial_free_mismatch();
        let body = body_of(mismatch).await;

        assert_eq!(body["message"], "Cannot POST /app/billing/credits");
        assert_eq!(body["error"], "Not Found");
        assert_eq!(body["statusCode"], 404);
        assert_ne!(body, body_of(not_found_exception()).await);
    }

    fn denial_free_mismatch() -> Response {
        nest_not_found(&Method::POST, "/app/billing/credits")
    }

    #[test]
    fn an_unparsable_body_is_a_null_document() {
        assert_eq!(json_document(b"not json"), Value::Null);
        assert_eq!(json_document(b"{}"), json!({}));
    }

    #[test]
    fn the_config_boolean_decoder_matches_the_reference_transformer() {
        assert_eq!(config_bool(&json!(true)), Some(true));
        assert_eq!(config_bool(&json!(false)), Some(false));
        assert_eq!(config_bool(&json!(1)), Some(true));
        assert_eq!(config_bool(&json!(0)), Some(false));
        assert_eq!(config_bool(&json!(-2.5)), Some(true));
        assert_eq!(config_bool(&json!("true")), Some(true));
        assert_eq!(config_bool(&json!("ON")), Some(true));
        assert_eq!(config_bool(&json!("Yes")), Some(true));
        assert_eq!(config_bool(&json!("1")), Some(true));
        assert_eq!(config_bool(&json!("false")), Some(false));
        assert_eq!(config_bool(&json!("OFF")), Some(false));
        assert_eq!(config_bool(&json!("No")), Some(false));
        assert_eq!(config_bool(&json!("0")), Some(false));
        assert_eq!(config_bool(&json!("garbage")), None);
        assert_eq!(config_bool(&json!("")), None);
        assert_eq!(config_bool(&Value::Null), None);
        assert_eq!(config_bool(&json!({})), None);
        assert_eq!(config_bool(&json!([])), None);
    }

    #[test]
    fn a_config_row_that_does_not_decode_leaves_the_environment_in_charge() {
        assert!(resolve_config_flag(Some(json!(true)), false));
        assert!(!resolve_config_flag(Some(json!(false)), true));
        assert!(!resolve_config_flag(Some(json!("garbage")), false));
        assert!(resolve_config_flag(Some(json!("garbage")), true));
        assert!(resolve_config_flag(Some(Value::Null), true));
        assert!(!resolve_config_flag(Some(Value::Null), false));
        assert!(resolve_config_flag(None, true));
        assert!(!resolve_config_flag(None, false));
    }
}
