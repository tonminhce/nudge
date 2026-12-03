use axum::extract::Request;
use axum::extract::State;
use axum::http::header::CACHE_CONTROL;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::Value;
use uuid::Uuid;

use crate::auth::middleware::AuthContext;
use crate::routes::rest_app::application_error;
use crate::routes::rest_app::path_after;
use crate::routes::rest_app::rest_plane;
use crate::routes::rest_app::uuid_rejection;
use crate::state::AppState;

const DRAFTS_PREFIX: &str = "/rest/ai-front-components/drafts/";
const PREVIEW_ERROR_SEGMENT: &str = "preview-error";
const NO_STORE: &str = "no-store";
const FORBIDDEN: &str = "FORBIDDEN";
const INVALID_INPUT: &str = "INVALID_INPUT";
const BUILDER_DISABLED: &str = "AI component builder is disabled.";
const INVALID_PREVIEW_MESSAGE: &str = "Invalid preview error message.";
const MESSAGE_MIN_CHARS: usize = 1;
const MESSAGE_MAX_CHARS: usize = 2000;
const MAX_BODY_BYTES: usize = 1024 * 1024;

pub(crate) async fn draft_route(
    State(state): State<AppState>,
    _auth: AuthContext,
    method: Method,
    request: Request,
) -> Response {
    let path = request.uri().path().to_string();
    let segments = path_after(&path, DRAFTS_PREFIX);
    if method != Method::GET {
        return rest_plane(&state, request).await;
    }
    let Some(parts) = segments else {
        return rest_plane(&state, request).await;
    };
    if parts.len() != 1 {
        return rest_plane(&state, request).await;
    }
    let response = if Uuid::parse_str(parts[0]).is_ok() {
        application_error(StatusCode::FORBIDDEN, FORBIDDEN, BUILDER_DISABLED)
    } else {
        uuid_rejection()
    };
    no_store(response)
}

pub(crate) async fn preview_error_route(
    State(state): State<AppState>,
    _auth: AuthContext,
    method: Method,
    request: Request,
) -> Response {
    let path = request.uri().path().to_string();
    let segments = path_after(&path, DRAFTS_PREFIX);
    let Some(parts) = segments else {
        return rest_plane(&state, request).await;
    };
    if method != Method::POST || parts.len() != 2 || parts[1] != PREVIEW_ERROR_SEGMENT {
        return rest_plane(&state, request).await;
    }
    if Uuid::parse_str(parts[0]).is_err() {
        return uuid_rejection();
    }
    let Ok(bytes) = axum::body::to_bytes(request.into_body(), MAX_BODY_BYTES).await else {
        return application_error(
            StatusCode::BAD_REQUEST,
            INVALID_INPUT,
            INVALID_PREVIEW_MESSAGE,
        );
    };
    let message = serde_json::from_slice::<Value>(&bytes)
        .ok()
        .and_then(|parsed| {
            parsed
                .get("message")
                .and_then(Value::as_str)
                .map(str::to_string)
        });
    let accepted = message
        .map(|text| {
            let length = text.chars().count();
            (MESSAGE_MIN_CHARS..=MESSAGE_MAX_CHARS).contains(&length)
        })
        .unwrap_or(false);
    if !accepted {
        return application_error(
            StatusCode::BAD_REQUEST,
            INVALID_INPUT,
            INVALID_PREVIEW_MESSAGE,
        );
    }
    application_error(StatusCode::FORBIDDEN, FORBIDDEN, BUILDER_DISABLED)
}

fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
    response
}

#[cfg(test)]
mod tests {
    use axum::http::header::CONTENT_TYPE;
    use serde_json::json;

    use super::*;
    use crate::routes::provider_envelope::JSON_CONTENT_TYPE;
    use crate::routes::rest_app::UUID_VALIDATION_MESSAGE;

    async fn text(response: Response) -> String {
        String::from_utf8(
            axum::body::to_bytes(response.into_body(), 4096)
                .await
                .expect("readable body")
                .to_vec(),
        )
        .expect("utf8 body")
    }

    #[tokio::test]
    async fn a_draft_preview_is_the_measured_entitlement_refusal() {
        let response = no_store(application_error(
            StatusCode::FORBIDDEN,
            FORBIDDEN,
            BUILDER_DISABLED,
        ));
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(response.headers()[CACHE_CONTROL], NO_STORE);
        assert_eq!(response.headers()[CONTENT_TYPE], JSON_CONTENT_TYPE);
        assert_eq!(
            serde_json::from_str::<Value>(&text(response).await).expect("json body"),
            json!({
                "statusCode": 403,
                "error": "Error",
                "messages": ["AI component builder is disabled."],
                "code": "FORBIDDEN"
            })
        );
    }

    #[tokio::test]
    async fn a_malformed_draft_identifier_keeps_the_nest_pipe_rejection() {
        let response = no_store(uuid_rejection());
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            text(response).await,
            format!(
                "{{\"message\":\"{UUID_VALIDATION_MESSAGE}\",\"error\":\"Bad Request\",\"statusCode\":400}}"
            )
        );
    }

    #[test]
    fn the_preview_message_rule_is_the_measured_zod_bounds() {
        for rejected in ["", &"x".repeat(MESSAGE_MAX_CHARS + 1)] {
            let length = rejected.chars().count();
            assert!(
                !(MESSAGE_MIN_CHARS..=MESSAGE_MAX_CHARS).contains(&length),
                "{length} characters must be rejected"
            );
        }
        for accepted in ["x", &"x".repeat(MESSAGE_MAX_CHARS)] {
            let length = accepted.chars().count();
            assert!(
                (MESSAGE_MIN_CHARS..=MESSAGE_MAX_CHARS).contains(&length),
                "{length} characters must be accepted"
            );
        }
    }

    #[test]
    fn an_empty_message_object_is_rejected_by_the_same_rule_as_an_absent_field() {
        let absent = serde_json::from_str::<Value>("{}")
            .expect("json body")
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_string);
        let empty = serde_json::from_str::<Value>("{\"message\":\"\"}")
            .expect("json body")
            .get("message")
            .and_then(Value::as_str)
            .map(str::to_string);
        assert_eq!(absent, None);
        assert_eq!(empty, Some(String::new()));
        assert!(empty.expect("present field").is_empty());
    }
}
