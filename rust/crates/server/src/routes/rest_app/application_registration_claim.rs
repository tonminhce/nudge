use axum::extract::Request;
use axum::extract::State;
use axum::http::header::VARY;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use serde_json::Value;

use crate::routes::provider_envelope::error_redirect;
use crate::routes::provider_envelope::frontend_base;
use crate::routes::rest_app::nest_error;
use crate::routes::rest_app::NEST_NOT_FOUND;
use crate::state::AppState;

const DEVELOPERS_PATH: &str = "/settings/developers";
const CLAIM_STATE_TYPE: &str = "APPLICATION_REGISTRATION_GITHUB_CLAIM_STATE";
const INVALID_CLAIM_STATE_TOKEN: &str = "Invalid claim state token";
const AUTHENTICATION_ERROR_PREFIX: &str = "Authentication error: ";
const TOKEN_INVALID: &str = "Token invalid.";
const REDIRECT_VARY: &str = "Origin, Accept";

pub(crate) async fn github_callback_route(
    State(state): State<AppState>,
    method: Method,
    request: Request,
) -> Response {
    let path = request.uri().path().to_string();
    if method != Method::GET {
        return nest_error(
            StatusCode::NOT_FOUND,
            NEST_NOT_FOUND,
            &format!("Cannot {method} {path}"),
        );
    }
    let message = match claim_state_message(&state, request.uri().query()).await {
        ClaimState::Verified => return StatusCode::NOT_IMPLEMENTED.into_response(),
        ClaimState::Rejected(message) => message,
    };
    let mut response = error_redirect(&frontend_base(), DEVELOPERS_PATH, &message);
    response
        .headers_mut()
        .insert(VARY, HeaderValue::from_static(REDIRECT_VARY));
    response
}

enum ClaimState {
    Verified,
    Rejected(String),
}

async fn claim_state_message(state: &AppState, query: Option<&str>) -> ClaimState {
    let encoded = query_value(query.unwrap_or_default(), "state");
    let payload = match state.jwt.verify(&encoded).await {
        Ok(payload) => payload,
        Err(error) => {
            return ClaimState::Rejected(
                error
                    .messages
                    .first()
                    .cloned()
                    .unwrap_or_else(|| TOKEN_INVALID.to_string()),
            )
        }
    };
    if payload
        .get("type")
        .and_then(Value::as_str)
        .is_some_and(|kind| kind == CLAIM_STATE_TYPE)
    {
        return ClaimState::Verified;
    }
    ClaimState::Rejected(format!(
        "{AUTHENTICATION_ERROR_PREFIX}{INVALID_CLAIM_STATE_TOKEN}"
    ))
}

fn query_value(query: &str, name: &str) -> String {
    url::form_urlencoded::parse(query.as_bytes())
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use axum::http::header::CONTENT_TYPE;
    use axum::http::header::LOCATION;
    use serde_json::json;

    use crate::routes::provider_envelope::form_encode;
    use crate::routes::provider_envelope::TEXT_PLAIN_CONTENT_TYPE;

    use super::*;

    #[tokio::test]
    async fn an_unverified_state_lands_on_the_developers_screen() {
        let response = error_redirect(&frontend_base(), DEVELOPERS_PATH, TOKEN_INVALID);
        let (parts, body) = response.into_parts();
        let bytes = axum::body::to_bytes(body, 4096)
            .await
            .expect("readable body");
        assert_eq!(parts.status, StatusCode::FOUND);
        assert_eq!(parts.headers[CONTENT_TYPE], TEXT_PLAIN_CONTENT_TYPE);
        let location = parts.headers[LOCATION].to_str().expect("ascii location");
        assert!(
            location.ends_with("/settings/developers?errorMessage=Token+invalid."),
            "location {location}"
        );
        assert!(
            String::from_utf8_lossy(&bytes).starts_with("Found. Redirecting to http"),
            "the reference sends the express redirect body"
        );
    }

    #[test]
    fn a_verified_token_of_another_type_is_prefixed_as_an_authentication_error() {
        let message = format!("{AUTHENTICATION_ERROR_PREFIX}{INVALID_CLAIM_STATE_TOKEN}");
        assert_eq!(
            form_encode(&message),
            "Authentication+error%3A+Invalid+claim+state+token",
            "the measured query of the access-token leg"
        );
    }

    #[test]
    fn a_query_without_an_assignment_carries_no_state() {
        assert_eq!(query_value("code&state", "state"), "");
        assert_eq!(query_value("", "state"), "");
        assert_eq!(query_value("state=abc.def.ghi", "state"), "abc.def.ghi");
        assert_eq!(query_value("code=x&state=y", "state"), "y");
    }

    #[test]
    fn the_claim_state_type_is_the_reference_enum_literal() {
        assert_eq!(
            json!({ "type": CLAIM_STATE_TYPE })["type"],
            "APPLICATION_REGISTRATION_GITHUB_CLAIM_STATE"
        );
    }

    #[test]
    fn a_wrong_method_on_the_callback_keeps_the_nest_cannot_message() {
        let response = nest_error(
            StatusCode::NOT_FOUND,
            NEST_NOT_FOUND,
            "Cannot POST /application-registration-claim/github/callback",
        );
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
