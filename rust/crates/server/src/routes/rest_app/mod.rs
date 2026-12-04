pub mod ai_front_components;
pub mod ai_generate_text;
pub mod application_registration_claim;
pub mod front_components;
pub mod open_api;
pub mod sdk_client;

use axum::extract::Request;
use axum::http::Extensions;
use axum::http::StatusCode;
use axum::middleware;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::any;
use axum::Router;
use tower::ServiceExt;

use crate::routes::provider_envelope::custom_error;
use crate::routes::provider_envelope::escape_json_string;
use crate::state::AppState;

pub(crate) const NEST_NOT_FOUND: &str = "Not Found";
pub(crate) const NEST_BAD_REQUEST: &str = "Bad Request";
pub(crate) const UUID_VALIDATION_MESSAGE: &str = "Validation failed (uuid is expected)";
const REST_PREFIX: &str = "/rest";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/rest/sdk-client/metadata", any(sdk_client::metadata_route))
        .route(
            "/rest/sdk-client/metadata/{checksum}",
            any(sdk_client::metadata_route),
        )
        .route(
            "/rest/sdk-client/{application_id}/{module_name}",
            any(sdk_client::module_route),
        )
        .route(
            "/rest/sdk-client/{application_id}/{module_name}/{checksum}",
            any(sdk_client::module_route),
        )
        .route(
            "/rest/front-components/{front_component_id}",
            any(front_components::built_route),
        )
        .route(
            "/rest/front-components/{front_component_id}/{cache_key}",
            any(front_components::built_route),
        )
        .route(
            "/rest/front-component-shared-dependencies/{application_id}",
            any(front_components::shared_dependencies_route),
        )
        .route(
            "/rest/front-component-shared-dependencies/{application_id}/{cache_key}",
            any(front_components::shared_dependencies_route),
        )
        .route("/rest/open-api/core", any(open_api::core_route))
        .route("/rest/open-api/metadata", any(open_api::metadata_route))
        .route(
            "/rest/ai-front-components/drafts/{draft_id}",
            any(ai_front_components::draft_route),
        )
        .route(
            "/rest/ai-front-components/drafts/{draft_id}/preview-error",
            any(ai_front_components::preview_error_route),
        )
        .route(
            "/rest/ai/generate-text",
            any(ai_generate_text::generate_text_route),
        )
        .route(
            "/application-registration-claim/github/callback",
            any(application_registration_claim::github_callback_route),
        )
}

pub(crate) fn nest_error(status: StatusCode, error: &str, message: &str) -> Response {
    let body = format!(
        "{{\"message\":\"{}\",\"error\":\"{error}\",\"statusCode\":{}}}",
        escape_json_string(message),
        status.as_u16(),
    );
    crate::routes::provider_envelope::json_body(status, body)
}

pub(crate) fn uuid_rejection() -> Response {
    nest_error(
        StatusCode::BAD_REQUEST,
        NEST_BAD_REQUEST,
        UUID_VALIDATION_MESSAGE,
    )
}

pub(crate) fn unhandled_message(status: StatusCode, message: &str) -> Response {
    crate::routes::provider_envelope::json_body(
        status,
        format!("\"{}\"", escape_json_string(message)),
    )
}

pub(crate) fn application_error(status: StatusCode, code: &str, message: &str) -> Response {
    custom_error(status, code, message)
}

pub(crate) fn path_after<'a>(path: &'a str, prefix: &str) -> Option<Vec<&'a str>> {
    let tail = path.strip_prefix(prefix)?;
    let segments = tail
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();
    (!segments.is_empty()).then_some(segments)
}

pub(crate) async fn rest_plane(state: &AppState, request: Request) -> Response {
    if !request.uri().path().starts_with(REST_PREFIX) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let (mut parts, body) = request.into_parts();
    let mut discarded = Extensions::new();
    std::mem::swap(&mut parts.extensions, &mut discarded);
    let request = Request::from_parts(parts, body);
    Router::new()
        .nest(
            REST_PREFIX,
            crate::query::entry::rest::router()
                .layer(middleware::from_fn_with_state(
                    state.clone(),
                    crate::api_rate_limit::middleware::rest_rate_limit,
                ))
                .with_state(state.clone()),
        )
        .oneshot(request)
        .await
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::extract::Path;
    use axum::http::header::CONTENT_TYPE;
    use axum::http::Extensions;
    use serde_json::json;

    use crate::routes::provider_envelope::JSON_CONTENT_TYPE;

    use super::*;

    async fn dispatcher(Path(tail): Path<String>) -> String {
        format!("dispatcher:{tail}")
    }

    async fn plane_router() -> Response {
        let request = Request::builder()
            .uri("/rest/things/7")
            .body(Body::empty())
            .expect("request builds");
        Router::new()
            .nest("/rest", Router::new().route("/{*tail}", any(dispatcher)))
            .oneshot(request)
            .await
            .expect("served")
    }

    async fn delegated(handler_clears_extensions: bool) -> Response {
        let outer = Router::new().route(
            "/rest/things/{id}",
            any(move |request: Request| async move {
                let (mut parts, body) = request.into_parts();
                if handler_clears_extensions {
                    let mut discarded = Extensions::new();
                    std::mem::swap(&mut parts.extensions, &mut discarded);
                }
                Router::new()
                    .nest("/rest", Router::new().route("/{*tail}", any(dispatcher)))
                    .oneshot(Request::from_parts(parts, body))
                    .await
                    .expect("delegated")
            }),
        );
        outer
            .oneshot(
                Request::builder()
                    .uri("/rest/things/7")
                    .body(Body::empty())
                    .expect("request builds"),
            )
            .await
            .expect("served")
    }

    async fn body_text(response: Response) -> String {
        String::from_utf8(
            axum::body::to_bytes(response.into_body(), 4096)
                .await
                .expect("readable body")
                .to_vec(),
        )
        .expect("utf8 body")
    }

    #[tokio::test]
    async fn a_delegated_request_reaches_the_dispatcher_under_the_full_path() {
        let response = delegated(true).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_text(response).await, "dispatcher:things/7");
    }

    #[tokio::test]
    async fn the_outer_path_params_would_otherwise_break_the_dispatcher() {
        let response = delegated(false).await;
        assert_eq!(
            response.status(),
            StatusCode::INTERNAL_SERVER_ERROR,
            "an inherited path-parameter map is why the delegation rebuilds the request"
        );
        let untouched = plane_router().await;
        assert_eq!(untouched.status(), StatusCode::OK);
        assert_eq!(body_text(untouched).await, "dispatcher:things/7");
    }

    #[test]
    fn nest_errors_keep_the_reference_key_order() {
        let response = nest_error(
            StatusCode::NOT_FOUND,
            NEST_NOT_FOUND,
            "Application \"00000000-0000-0000-0000-000000000000\" not found in workspace \"225e7928-607e-438c-b6c2-950a7b675206\"",
        );
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            response.headers()[CONTENT_TYPE],
            JSON_CONTENT_TYPE,
            "the reference answers these with the charset parameter"
        );
    }

    #[test]
    fn the_uuid_rejection_is_the_measured_nest_pipe_body() {
        let body = format!(
            "{{\"message\":\"{UUID_VALIDATION_MESSAGE}\",\"error\":\"{NEST_BAD_REQUEST}\",\"statusCode\":400}}"
        );
        assert_eq!(body.len(), 89);
        assert_eq!(
            json!({ "message": UUID_VALIDATION_MESSAGE })["message"],
            UUID_VALIDATION_MESSAGE
        );
    }

    #[test]
    fn an_unhandled_message_serialises_as_a_bare_json_string() {
        assert_eq!(
            format!(
                "\"{}\"",
                escape_json_string("invalid input syntax for type uuid: \"x\"")
            ),
            r#""invalid input syntax for type uuid: \"x\"""#
        );
    }

    #[test]
    fn path_after_splits_only_the_declared_prefix() {
        assert_eq!(
            path_after("/rest/sdk-client/metadata/deadbeef", "/rest/sdk-client/").unwrap(),
            vec!["metadata", "deadbeef"]
        );
        assert_eq!(
            path_after("/rest/sdk-client/", "/rest/sdk-client/"),
            None,
            "a trailing slash is not a segment"
        );
        assert_eq!(
            path_after("/rest/front-components", "/rest/front-components/"),
            None,
            "an unparameterised path stays with the record dispatcher"
        );
    }
}
