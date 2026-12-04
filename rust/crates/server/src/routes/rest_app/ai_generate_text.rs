use axum::extract::Request;
use axum::extract::State;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::Value;

use crate::auth::middleware::AuthContext;
use crate::permissions::current_user_workspace_permissions_for_auth;
use crate::routes::rest_app::application_error;
use crate::routes::rest_app::rest_plane;
use crate::state::AppState;

const GENERATE_TEXT_PATH: &str = "/rest/ai/generate-text";
const AI_PERMISSION_FLAG: &str = "AI";
const PERMISSION_DENIED: &str = "PERMISSION_DENIED";
const PERMISSION_DENIED_MESSAGE: &str = "Entity performing the request does not have permission";

pub(crate) fn takes_over(method: &Method, path: &str) -> bool {
    method == Method::POST && path == GENERATE_TEXT_PATH
}

fn ai_flag_granted(permissions: Option<&Value>) -> bool {
    permissions
        .and_then(|permissions| permissions.get("permissionFlags"))
        .and_then(Value::as_array)
        .is_some_and(|flags| {
            flags
                .iter()
                .any(|flag| flag.as_str() == Some(AI_PERMISSION_FLAG))
        })
}

pub(crate) fn denial() -> Response {
    application_error(
        StatusCode::FORBIDDEN,
        PERMISSION_DENIED,
        PERMISSION_DENIED_MESSAGE,
    )
}

pub(crate) async fn generate_text_route(
    State(state): State<AppState>,
    auth: AuthContext,
    method: Method,
    request: Request,
) -> Response {
    let path = request.uri().path().to_string();
    if !takes_over(&method, &path) {
        return rest_plane(&state, request).await;
    }
    let permissions = current_user_workspace_permissions_for_auth(&state, &auth)
        .await
        .unwrap_or_default();
    if !ai_flag_granted(permissions.as_ref()) {
        return denial();
    }
    rest_plane(&state, request).await
}

#[cfg(test)]
mod tests {
    use axum::http::header::CONTENT_TYPE;

    use super::*;
    use crate::routes::provider_envelope::custom_error;
    use crate::routes::provider_envelope::JSON_CONTENT_TYPE;

    const MEASURED_REFERENCE_HEAD: &str = concat!(
        "{\"statusCode\":403,\"error\":\"Error\",\"messages\":[\"Entity performing the request ",
        "does not have permission\"],\"code\":\"PERMISSION_DENIED\"}"
    );

    async fn body_of(response: Response) -> String {
        String::from_utf8(
            axum::body::to_bytes(response.into_body(), 4096)
                .await
                .expect("readable body")
                .to_vec(),
        )
        .expect("utf8 body")
    }

    #[tokio::test]
    async fn the_ai_denial_is_the_reference_frame_key_for_key_and_byte_for_byte() {
        let measured = custom_error(
            StatusCode::FORBIDDEN,
            PERMISSION_DENIED,
            PERMISSION_DENIED_MESSAGE,
        );
        let status = measured.status();
        let content_type = measured.headers()[CONTENT_TYPE].clone();
        let text = body_of(measured).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(content_type, JSON_CONTENT_TYPE);
        assert_eq!(
            text,
            MEASURED_REFERENCE_HEAD,
            "the reference answers POST /rest/ai/generate-text over {} bytes with the keys in the \
             order statusCode,error,messages,code — a parsed-JSON comparison would also accept a \
             frame that reorders them, and the measured body is 131 bytes, not {}",
            MEASURED_REFERENCE_HEAD.len(),
            text.len()
        );
        assert_eq!(
            MEASURED_REFERENCE_HEAD.len(),
            131,
            "the leg compares the captured byte length, so the fixture may not drift from the \
             measured 131-byte reference body"
        );
    }

    #[tokio::test]
    async fn the_denied_leg_is_what_the_mount_emits_and_not_a_rewritten_nest_error() {
        let response = denial();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            body_of(response).await,
            MEASURED_REFERENCE_HEAD,
            "the mount must emit the provider envelope, not the {{message,error,statusCode}} nest \
             frame that the UUID rejections use"
        );
    }

    #[test]
    fn the_ai_mount_only_takes_the_shape_the_reference_declares() {
        assert!(takes_over(&Method::POST, GENERATE_TEXT_PATH));
        for (method, path) in [
            (Method::GET, GENERATE_TEXT_PATH),
            (Method::PUT, GENERATE_TEXT_PATH),
            (Method::PATCH, GENERATE_TEXT_PATH),
            (Method::DELETE, GENERATE_TEXT_PATH),
            (Method::OPTIONS, GENERATE_TEXT_PATH),
            (Method::POST, "/rest/ai/generate-text/"),
            (Method::POST, "/rest/ai/models"),
            (Method::POST, "/rest/companies"),
        ] {
            assert!(
                !takes_over(&method, path),
                "{method} {path} must reach the record dispatcher: the reference answers it with \
                 the 400 BadRequestException head, so a mount that swallowed it would manufacture \
                 agreement with a route the reference never declares"
            );
        }
    }

    #[test]
    fn the_gate_reads_the_granted_flag_list_the_guard_declares() {
        for refused in [
            None,
            Some(Value::Null),
            Some(serde_json::json!({})),
            Some(serde_json::json!({ "permissionFlags": [] })),
            Some(serde_json::json!({ "permissionFlags": ["WORKFLOWS", "SETTINGS"] })),
            Some(serde_json::json!({ "permissionFlags": { "AI": false } })),
            Some(serde_json::json!({ "recordsPermissions": ["AI"] })),
        ] {
            assert!(
                !ai_flag_granted(refused.as_ref()),
                "{refused:?} does not carry the AI flag the upstream guard requires"
            );
        }
        for granted in [
            Some(serde_json::json!({ "permissionFlags": ["AI"] })),
            Some(serde_json::json!({ "permissionFlags": ["WORKFLOWS", "AI"] })),
        ] {
            assert!(
                ai_flag_granted(granted.as_ref()),
                "{granted:?} carries the AI flag, so the mount may not deny it"
            );
        }
    }
}
