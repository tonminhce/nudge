use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

pub const MISSING_AUTHENTICATION_TOKEN: &str = "Missing authentication token";

pub const AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE: &str =
    "You must be authenticated to perform this action.";

pub const AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE_ID: &str = "z+7x/s";

pub const AUTH_SURFACE_PREFIX: &str = "/auth/";

#[derive(Debug)]
pub struct AuthError {
    pub status: u16,
    pub code: &'static str,
    pub messages: Vec<String>,
}

impl AuthError {
    pub fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            messages: vec![message.into()],
        }
    }

    pub fn unauthenticated(message: impl Into<String>) -> Self {
        Self::new(401, "UNAUTHENTICATED", message)
    }

    pub fn missing_authentication_token() -> Self {
        Self::forbidden(MISSING_AUTHENTICATION_TOKEN)
    }

    pub fn missing_credential(path: &str) -> Self {
        if path.starts_with(AUTH_SURFACE_PREFIX) {
            return Self::unauthenticated(MISSING_AUTHENTICATION_TOKEN);
        }

        Self::missing_authentication_token()
    }

    pub fn is_missing_authentication_token(&self) -> bool {
        self.code == "FORBIDDEN_EXCEPTION"
            && self
                .messages
                .first()
                .is_some_and(|message| message == MISSING_AUTHENTICATION_TOKEN)
    }

    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(400, "INVALID_INPUT", message)
    }

    pub fn user_already_exists(message: impl Into<String>) -> Self {
        Self::new(403, "USER_ALREADY_EXISTS", message)
    }

    pub fn user_not_found(message: impl Into<String>) -> Self {
        Self::new(401, "USER_NOT_FOUND", message)
    }

    pub fn application_not_found() -> Self {
        Self::new(401, "APPLICATION_NOT_FOUND", "Application not found")
    }

    pub fn workspace_not_found(message: impl Into<String>) -> Self {
        Self::new(401, "WORKSPACE_NOT_FOUND", message)
    }

    pub fn forbidden(message: impl Into<String>) -> Self {
        Self::new(403, "FORBIDDEN_EXCEPTION", message)
    }

    pub fn invalid_jwt_token_type(message: impl Into<String>) -> Self {
        Self::new(401, "UNAUTHENTICATED", message)
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(500, "INTERNAL_SERVER_ERROR", message)
    }
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.messages.join(", "))
    }
}

impl From<nudge_core::Error> for AuthError {
    fn from(error: nudge_core::Error) -> Self {
        tracing::error!(%error, "unexpected error");

        AuthError::internal(error.to_string())
    }
}

impl From<sqlx::Error> for AuthError {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "database error");

        AuthError::internal(error.to_string())
    }
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Body<'a> {
            status_code: u16,
            messages: &'a [String],
            error: &'a str,
        }

        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);

        (
            status,
            Json(Body {
                status_code: self.status,
                messages: &self.messages,
                error: self.code,
            }),
        )
            .into_response()
    }
}

pub type AuthResult<T, E = AuthError> = std::result::Result<T, E>;

#[cfg(test)]
mod tests {
    use super::*;

    async fn wire(error: AuthError) -> (u16, String) {
        let response = error.into_response();
        let status = response.status().as_u16();
        let bytes = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .expect("the auth error body is readable");
        (
            status,
            String::from_utf8(bytes.to_vec()).expect("the auth error body is utf8"),
        )
    }

    #[tokio::test]
    async fn a_credential_less_request_answers_the_reference_forbidden_leg() {
        let (status, body) = wire(AuthError::missing_authentication_token()).await;

        assert_eq!(
            status, 403,
            "twenty-server test/integration/rest/suites/rest-api-core-authentication.integration-spec.ts:10 expects 403 for no token"
        );
        assert_eq!(
            body,
            "{\"statusCode\":403,\"messages\":[\"Missing authentication token\"],\"error\":\"FORBIDDEN_EXCEPTION\"}",
            "the reference names the leg FORBIDDEN_EXCEPTION with the Missing authentication token message"
        );
    }

    #[tokio::test]
    async fn a_credential_less_auth_surface_request_answers_the_unauthenticated_leg() {
        let (status, body) = wire(AuthError::missing_credential("/auth/unregistered")).await;

        assert_eq!(
            status, 401,
            "rust/tools/e2e/rest.inc.sh and rust/tools/auth-e2e.sh expect 401 for a credential-less /auth request"
        );
        assert_eq!(
            body,
            "{\"statusCode\":401,\"messages\":[\"Missing authentication token\"],\"error\":\"UNAUTHENTICATED\"}",
            "the reference names the same missing-credential condition UNAUTHENTICATED on /metadata, so the auth transport carries that code"
        );
    }

    #[tokio::test]
    async fn a_credential_less_data_plane_request_keeps_the_reference_forbidden_leg() {
        let (status, body) = wire(AuthError::missing_credential("/rest/people")).await;

        assert_eq!(
            status, 403,
            "twenty-server test/integration/rest/suites/rest-api-core-authentication.integration-spec.ts:10 expects 403 for no token on the guarded REST data plane"
        );
        assert_eq!(
            body,
            "{\"statusCode\":403,\"messages\":[\"Missing authentication token\"],\"error\":\"FORBIDDEN_EXCEPTION\"}",
            "the live reference at 127.0.0.1:3001 answers GET /rest/people without a token with this exact body"
        );
    }

    #[test]
    fn only_the_auth_surface_renames_the_missing_credential_carrier() {
        assert_eq!(
            AuthError::missing_credential("/auth/unregistered").code,
            "UNAUTHENTICATED"
        );
        assert_eq!(
            AuthError::missing_credential("/rest/people").code,
            "FORBIDDEN_EXCEPTION"
        );
        assert_eq!(
            AuthError::missing_credential("/metadata").code,
            "FORBIDDEN_EXCEPTION"
        );
        assert_eq!(
            AuthError::missing_credential("/graphql").code,
            "FORBIDDEN_EXCEPTION"
        );
    }

    #[tokio::test]
    async fn an_invalid_token_leg_answers_the_reference_unauthenticated_leg() {
        let (status, body) = wire(AuthError::unauthenticated("Token invalid.")).await;

        assert_eq!(
            status, 401,
            "twenty-server test/integration/rest/suites/rest-api-core-authentication.integration-spec.ts:23 expects 401 for an invalid token"
        );
        assert_eq!(
            body,
            "{\"statusCode\":401,\"messages\":[\"Token invalid.\"],\"error\":\"UNAUTHENTICATED\"}",
            "the reference separates an invalid token from a missing one"
        );
    }

    #[tokio::test]
    async fn an_expired_token_leg_keeps_its_own_message_key() {
        let (status, body) = wire(AuthError::unauthenticated("Token has expired.")).await;

        assert_eq!(
            status, 401,
            "twenty-server test/integration/rest/suites/rest-api-core-authentication.integration-spec.ts:49 expects 401 for an expired token"
        );
        assert_eq!(
            body,
            "{\"statusCode\":401,\"messages\":[\"Token has expired.\"],\"error\":\"UNAUTHENTICATED\"}",
            "the expired leg is not collapsed into the invalid-token message"
        );
    }

    #[test]
    fn the_missing_token_leg_is_the_only_forbidden_credential_answer() {
        assert!(AuthError::missing_authentication_token().is_missing_authentication_token());
        assert!(!AuthError::unauthenticated("Token invalid.").is_missing_authentication_token());
        assert!(!AuthError::forbidden("Wrong password.").is_missing_authentication_token());
    }
}
