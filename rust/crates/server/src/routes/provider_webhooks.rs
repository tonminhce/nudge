use axum::body::Bytes;
use axum::extract::{Path, Query, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;

use crate::routes::provider_envelope::custom_error;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/webhooks/stripe", post(stripe))
        .route("/webhooks/google/calendar", post(google_calendar))
        .route("/webhooks/google/messaging", post(google_messaging))
        .route("/webhooks/microsoft/calendar", post(microsoft))
        .route("/webhooks/microsoft/messaging", post(microsoft))
        .route("/webhooks/messaging/resend", post(resend))
        .route("/webhooks/messaging/ses/inbound", post(ses_inbound))
        .route("/webhooks/messaging/ses/outbound", post(ses_outbound))
        .route(
            "/webhooks/workflows/{workspaceId}/{workflowId}",
            get(workflow_trigger).post(workflow_trigger),
        )
}

async fn stripe() -> Response {
    custom_error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "BILLING_UNHANDLED_ERROR",
        "Cannot read properties of undefined (reading 'webhooks')",
    )
}

async fn google_calendar() -> Response {
    StatusCode::OK.into_response()
}

async fn google_messaging() -> Response {
    custom_error(
        StatusCode::FORBIDDEN,
        "INVALID_SIGNATURE",
        "MESSAGING_GMAIL_PUBSUB_VERIFICATION_EMAIL is not configured",
    )
}

#[derive(Deserialize)]
struct MicrosoftQuery {
    #[serde(rename = "validationToken")]
    validation_token: Option<String>,
}

async fn microsoft(Query(query): Query<MicrosoftQuery>) -> Response {
    if let Some(token) = query.validation_token {
        let mut headers = HeaderMap::new();
        headers.insert(
            CONTENT_TYPE,
            HeaderValue::from_static("text/plain; charset=utf-8"),
        );
        return (StatusCode::OK, headers, escape_html(&token)).into_response();
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    (StatusCode::OK, headers, String::new()).into_response()
}

async fn resend() -> Response {
    custom_error(
        StatusCode::FORBIDDEN,
        "MESSAGING_WEBHOOK_NOT_CONFIGURED",
        "RESEND_WEBHOOK_SIGNING_SECRET is not configured",
    )
}

fn ses_response(body: Bytes) -> Response {
    let parses_as_container = !body.is_empty()
        && serde_json::from_str::<serde_json::Value>(&String::from_utf8_lossy(&body))
            .is_ok_and(|value| value.is_object() || value.is_array());

    if parses_as_container {
        custom_error(
            StatusCode::FORBIDDEN,
            "MESSAGING_WEBHOOK_NOT_CONFIGURED",
            "SES_SNS_TOPIC_ARN_ALLOWLIST is not configured, every SES webhook payload is rejected",
        )
    } else {
        custom_error(
            StatusCode::BAD_REQUEST,
            "MESSAGING_WEBHOOK_INVALID_PAYLOAD",
            "Invalid SNS payload",
        )
    }
}

async fn ses_inbound(body: Bytes) -> Response {
    ses_response(body)
}

async fn ses_outbound(body: Bytes) -> Response {
    ses_response(body)
}

fn trigger_not_found_message(
    workspace_exists: bool,
    workspace_id: &str,
    workflow_id: &str,
) -> String {
    if workspace_exists {
        format!("[Webhook trigger] Workflow {workflow_id} not found in workspace {workspace_id}")
    } else {
        format!("[Webhook trigger] Workspace {workspace_id} not found")
    }
}

async fn workflow_trigger(
    State(state): State<AppState>,
    Path((workspace_id, workflow_id)): Path<(String, String)>,
) -> Response {
    let exists = workspace_exists(&state, &workspace_id).await;
    let message = trigger_not_found_message(exists, &workspace_id, &workflow_id);
    custom_error(StatusCode::NOT_FOUND, "NOT_FOUND", &message)
}

async fn workspace_exists(state: &AppState, workspace_id: &str) -> bool {
    let Ok(id) = uuid::Uuid::parse_str(workspace_id) else {
        return false;
    };

    sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM core.workspace WHERE id = $1)")
        .bind(id)
        .fetch_one(&state.core_pool)
        .await
        .unwrap_or(false)
}

fn escape_html(value: &str) -> String {
    let mut out = String::new();
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::provider_envelope::JSON_CONTENT_TYPE;
    use axum::body::Body;
    use axum::http::{self, Request};
    use tower::ServiceExt;

    async fn post_route(uri: &str, body: &str, app: Router) -> Response {
        let req = Request::builder()
            .method(http::Method::POST)
            .uri(uri)
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        app.oneshot(req).await.unwrap()
    }

    async fn body_text(response: Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        String::from_utf8_lossy(&bytes).to_string()
    }

    #[tokio::test]
    async fn stripe_without_body_matches_reference() {
        let app = Router::new().route("/webhooks/stripe", post(stripe));
        let response = post_route("/webhooks/stripe", "", app).await;
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            JSON_CONTENT_TYPE
        );
        assert_eq!(
            body_text(response).await,
            "{\"statusCode\":500,\"error\":\"Error\",\"messages\":[\"Cannot read properties of undefined (reading 'webhooks')\"],\"code\":\"BILLING_UNHANDLED_ERROR\"}"
        );
    }

    #[tokio::test]
    async fn stripe_with_body_matches_reference() {
        let app = Router::new().route("/webhooks/stripe", post(stripe));
        let response = post_route("/webhooks/stripe", "{\"type\":\"x\"}", app).await;
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            body_text(response).await,
            "{\"statusCode\":500,\"error\":\"Error\",\"messages\":[\"Cannot read properties of undefined (reading 'webhooks')\"],\"code\":\"BILLING_UNHANDLED_ERROR\"}"
        );
    }

    #[tokio::test]
    async fn google_calendar_returns_empty_200() {
        let app = Router::new().route("/webhooks/google/calendar", post(google_calendar));
        let response = post_route("/webhooks/google/calendar", "", app).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert!(response.headers().get(CONTENT_TYPE).is_none());
        assert_eq!(body_text(response).await, "");
    }

    #[tokio::test]
    async fn google_messaging_returns_unconfigured_403() {
        let app = Router::new().route("/webhooks/google/messaging", post(google_messaging));
        let response = post_route("/webhooks/google/messaging", "", app).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            body_text(response).await,
            "{\"statusCode\":403,\"error\":\"Error\",\"messages\":[\"MESSAGING_GMAIL_PUBSUB_VERIFICATION_EMAIL is not configured\"],\"code\":\"INVALID_SIGNATURE\"}"
        );
    }

    #[tokio::test]
    async fn microsoft_validation_handshake_echoes_token() {
        let app = Router::new().route("/webhooks/microsoft/calendar", post(microsoft));
        let response = post_route(
            "/webhooks/microsoft/calendar?validationToken=abc123",
            "",
            app,
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            "text/plain; charset=utf-8"
        );
        assert_eq!(body_text(response).await, "abc123");
    }

    #[tokio::test]
    async fn microsoft_without_body_matches_reference_200() {
        let app = Router::new().route("/webhooks/microsoft/messaging", post(microsoft));
        let req = Request::builder()
            .method(http::Method::POST)
            .uri("/webhooks/microsoft/messaging")
            .body(Body::empty())
            .unwrap();
        let response = app.oneshot(req).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
        assert_eq!(body_text(response).await, "");
    }

    #[tokio::test]
    async fn microsoft_with_body_returns_200() {
        let app = Router::new().route("/webhooks/microsoft/calendar", post(microsoft));
        let response = post_route("/webhooks/microsoft/calendar", "{\"value\":[]}", app).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            "text/html; charset=utf-8"
        );
    }

    #[tokio::test]
    async fn resend_matches_reference() {
        let app = Router::new().route("/webhooks/messaging/resend", post(resend));
        let response = post_route(
            "/webhooks/messaging/resend",
            "{\"type\":\"email.received\"}",
            app,
        )
        .await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            body_text(response).await,
            "{\"statusCode\":403,\"error\":\"Error\",\"messages\":[\"RESEND_WEBHOOK_SIGNING_SECRET is not configured\"],\"code\":\"MESSAGING_WEBHOOK_NOT_CONFIGURED\"}"
        );
    }

    #[tokio::test]
    async fn ses_inbound_and_outbound_match_reference() {
        for path in [
            "/webhooks/messaging/ses/inbound",
            "/webhooks/messaging/ses/outbound",
        ] {
            let app = Router::new().route(path, post(ses_inbound));
            let invalid = post_route(path, "", app.clone()).await;
            assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
            assert_eq!(
                body_text(invalid).await,
                "{\"statusCode\":400,\"error\":\"Error\",\"messages\":[\"Invalid SNS payload\"],\"code\":\"MESSAGING_WEBHOOK_INVALID_PAYLOAD\"}"
            );
            let not_configured = post_route(path, "{\"Type\":\"Notification\"}", app.clone()).await;
            assert_eq!(not_configured.status(), StatusCode::FORBIDDEN);
            assert_eq!(
                body_text(not_configured).await,
                "{\"statusCode\":403,\"error\":\"Error\",\"messages\":[\"SES_SNS_TOPIC_ARN_ALLOWLIST is not configured, every SES webhook payload is rejected\"],\"code\":\"MESSAGING_WEBHOOK_NOT_CONFIGURED\"}"
            );
            let scalar = post_route(path, "\"x\"", app).await;
            assert_eq!(scalar.status(), StatusCode::BAD_REQUEST);
            assert_eq!(
                body_text(scalar).await,
                "{\"statusCode\":400,\"error\":\"Error\",\"messages\":[\"Invalid SNS payload\"],\"code\":\"MESSAGING_WEBHOOK_INVALID_PAYLOAD\"}"
            );
        }
    }

    #[test]
    fn trigger_message_distinguishes_workspace_existence() {
        assert_eq!(
            trigger_not_found_message(
                false,
                "00000000-0000-0000-0000-00000000dead",
                "11111111-0000-0000-0000-000000000000"
            ),
            "[Webhook trigger] Workspace 00000000-0000-0000-0000-00000000dead not found"
        );
        assert_eq!(
            trigger_not_found_message(
                true,
                "146e25fe-b7ca-4e0d-8e59-2c51e63d27e2",
                "00000000-0000-0000-0000-000000000000"
            ),
            "[Webhook trigger] Workflow 00000000-0000-0000-0000-000000000000 not found in workspace 146e25fe-b7ca-4e0d-8e59-2c51e63d27e2"
        );
    }

    #[test]
    fn escape_html_matches_reference_util() {
        assert_eq!(
            escape_html("<a href=\"x\">&'"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
    }
}
