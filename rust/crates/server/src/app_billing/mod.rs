#[cfg(test)]
pub(crate) mod test_support;

pub mod charge;
pub mod credits;
pub mod throttle;

use axum::extract::FromRequestParts;
use axum::extract::OriginalUri;
use axum::extract::Parts;
use axum::extract::Request;
use axum::extract::State;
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
use crate::routes::discovery::nest_not_found;
use crate::state::AppState;

pub const APP_BILLING_THROTTLE_LIMIT: u64 = 1_000;
pub const APP_BILLING_THROTTLE_TTL_MS: u64 = 60_000;
pub const IS_BILLING_ENABLED_ENV: &str = "IS_BILLING_ENABLED";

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

pub(crate) fn billing_enabled() -> bool {
    env_flag_or(IS_BILLING_ENABLED_ENV, false)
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
    nest_exception(StatusCode::FORBIDDEN, APPLICATION_TOKEN_REQUIRED, "Forbidden")
}

pub(crate) fn not_found_exception() -> Response {
    nest_exception(StatusCode::NOT_FOUND, "Not Found", "Not Found")
}

pub(crate) fn bad_request(message: &str) -> Response {
    nest_exception(StatusCode::BAD_REQUEST, message, "Bad Request")
}

pub(crate) fn admit(guard: Guard) -> Result<Principal, Response> {
    match guard {
        Guard::Anonymous => Err(forbidden_resource()),
        Guard::PrincipalRefused => Err(principal_refused()),
        Guard::RequiresApplicationToken => Err(application_token_required()),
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
    use axum::http::Method;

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
    async fn the_denial_lengths_match_the_measured_reference_bytes() {
        assert_eq!(body_text(forbidden_resource()).await.len(), 69);
        assert_eq!(body_text(principal_refused()).await.len(), 96);
        assert_eq!(body_text(application_token_required()).await.len(), 123);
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
            body_of(admit(Guard::Anonymous).expect_err("anonymous denial")).await,
            body_of(forbidden_resource()).await
        );
        assert_eq!(
            body_of(admit(Guard::PrincipalRefused).expect_err("principal denial")).await,
            body_of(principal_refused()).await
        );
        assert_eq!(
            body_of(
                admit(Guard::RequiresApplicationToken).expect_err("unbound principal denial")
            )
            .await,
            body_of(application_token_required()).await
        );
        assert_eq!(admit(Guard::Application(principal.clone())).expect("principal"), principal);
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
}
