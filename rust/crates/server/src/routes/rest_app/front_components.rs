use axum::extract::Request;
use axum::extract::State;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use sqlx::Row;
use uuid::Uuid;

use crate::auth::middleware::AuthContext;
use crate::routes::rest_app::application_error;
use crate::routes::rest_app::path_after;
use crate::routes::rest_app::rest_plane;
use crate::routes::rest_app::unhandled_message;
use crate::state::AppState;

const BUILT_PREFIX: &str = "/rest/front-components/";
const SHARED_PREFIX: &str = "/rest/front-component-shared-dependencies/";
const FRONT_COMPONENT_NOT_FOUND: &str = "FRONT_COMPONENT_NOT_FOUND";
const APPLICATION_NOT_FOUND: &str = "APPLICATION_NOT_FOUND";
const ENTITY_NOT_FOUND: &str = "ENTITY_NOT_FOUND";

enum BuiltComponent {
    Absent,
    Unbuilt,
    Bundled,
}

pub(crate) async fn built_route(
    State(state): State<AppState>,
    auth: AuthContext,
    method: Method,
    request: Request,
) -> Response {
    if method != Method::GET {
        return rest_plane(&state, request).await;
    }
    let front_component_id = path_after(request.uri().path(), BUILT_PREFIX)
        .and_then(|segments| segments.first().map(|segment| segment.to_string()))
        .unwrap_or_default();
    let Some(workspace_id) = auth.workspace_id else {
        return rest_plane(&state, request).await;
    };
    if front_component_id.is_empty() {
        return rest_plane(&state, request).await;
    }
    match built_component(&state, &front_component_id, workspace_id).await {
        BuiltComponent::Absent => application_error(
            StatusCode::NOT_FOUND,
            FRONT_COMPONENT_NOT_FOUND,
            "Front component not found",
        ),
        BuiltComponent::Unbuilt => application_error(
            StatusCode::NOT_FOUND,
            FRONT_COMPONENT_NOT_FOUND,
            "Front component built file not found",
        ),
        BuiltComponent::Bundled => StatusCode::NOT_IMPLEMENTED.into_response(),
    }
}

pub(crate) async fn shared_dependencies_route(
    State(state): State<AppState>,
    auth: AuthContext,
    method: Method,
    request: Request,
) -> Response {
    if method != Method::GET {
        return rest_plane(&state, request).await;
    }
    let application_id = path_after(request.uri().path(), SHARED_PREFIX)
        .and_then(|segments| segments.first().map(|segment| segment.to_string()))
        .unwrap_or_default();
    let Some(workspace_id) = auth.workspace_id else {
        return rest_plane(&state, request).await;
    };
    if application_id.is_empty() {
        return rest_plane(&state, request).await;
    }
    match shared_dependencies(&state, &application_id, workspace_id).await {
        Err(driver_message) => {
            unhandled_message(StatusCode::INTERNAL_SERVER_ERROR, &driver_message)
        }
        Ok(None) => application_error(
            StatusCode::NOT_FOUND,
            APPLICATION_NOT_FOUND,
            &format!(
                "Application with id {application_id} or universalIdentifier undefined not found"
            ),
        ),
        Ok(Some(false)) => application_error(
            StatusCode::NOT_FOUND,
            ENTITY_NOT_FOUND,
            &format!("Application \"{application_id}\" does not declare shared dependencies"),
        ),
        Ok(Some(true)) => StatusCode::NOT_IMPLEMENTED.into_response(),
    }
}

async fn built_component(
    state: &AppState,
    front_component_id: &str,
    workspace_id: Uuid,
) -> BuiltComponent {
    let Ok(parsed) = Uuid::parse_str(front_component_id) else {
        return BuiltComponent::Absent;
    };
    let query = sqlx::query(
        "select \"builtComponentPath\" from core.\"frontComponent\" \
         where id = $1 and \"workspaceId\" = $2",
    )
    .bind(parsed)
    .bind(workspace_id);
    let Ok(row) = query.fetch_optional(&state.core_pool).await else {
        return BuiltComponent::Absent;
    };
    let Some(row) = row else {
        return BuiltComponent::Absent;
    };
    match row.try_get::<Option<String>, _>("builtComponentPath") {
        Ok(Some(_)) => BuiltComponent::Bundled,
        Ok(None) => BuiltComponent::Unbuilt,
        Err(_) => BuiltComponent::Absent,
    }
}

async fn shared_dependencies(
    state: &AppState,
    application_id: &str,
    workspace_id: Uuid,
) -> Result<Option<bool>, String> {
    let query = sqlx::query(
        "select \"frontComponentSharedDependenciesBuiltPath\" from core.application \
         where \"workspaceId\" = $1 \
           and (id = cast($2::text as uuid) or \"universalIdentifier\" = cast($2::text as uuid)) \
           and \"deletedAt\" is null",
    )
    .bind(workspace_id)
    .bind(application_id);
    match query.fetch_optional(&state.core_pool).await {
        Err(sqlx::Error::Database(driver)) => Err(driver.message().to_string()),
        Err(other) => Err(other.to_string()),
        Ok(None) => Ok(None),
        Ok(Some(row)) => row
            .try_get::<Option<String>, _>("frontComponentSharedDependenciesBuiltPath")
            .map(|built_path| Some(built_path.is_some()))
            .map_err(|error| error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use axum::http::header::CONTENT_TYPE;
    use serde_json::json;
    use serde_json::Value;

    use crate::routes::provider_envelope::JSON_CONTENT_TYPE;

    use super::*;

    async fn body_value(response: Response) -> Value {
        let bytes = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .expect("readable body");
        serde_json::from_slice(&bytes).expect("json body")
    }

    #[test]
    fn a_component_rejection_carries_the_charset_content_type() {
        let response = application_error(
            StatusCode::NOT_FOUND,
            FRONT_COMPONENT_NOT_FOUND,
            "Front component not found",
        );
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(response.headers()[CONTENT_TYPE], JSON_CONTENT_TYPE);
    }

    #[tokio::test]
    async fn the_missing_application_rejection_names_both_identifier_columns() {
        let response = application_error(
            StatusCode::NOT_FOUND,
            APPLICATION_NOT_FOUND,
            "Application with id 00000000-0000-0000-0000-000000000000 or universalIdentifier undefined not found",
        );
        let body = body_value(response).await;
        assert_eq!(
            body,
            json!({
                "statusCode": 404,
                "error": "Error",
                "messages": ["Application with id 00000000-0000-0000-0000-000000000000 or universalIdentifier undefined not found"],
                "code": "APPLICATION_NOT_FOUND"
            })
        );
    }

    #[tokio::test]
    async fn an_undeclared_bundle_keeps_the_measured_field_order() {
        let response = application_error(
            StatusCode::NOT_FOUND,
            ENTITY_NOT_FOUND,
            "Application \"8f0ee64d-19bd-4909-b673-653649978652\" does not declare shared dependencies",
        );
        let raw = String::from_utf8(
            axum::body::to_bytes(response.into_body(), 4096)
                .await
                .expect("readable body")
                .to_vec(),
        )
        .expect("utf8 body");
        assert_eq!(
            raw,
            r#"{"statusCode":404,"error":"Error","messages":["Application \"8f0ee64d-19bd-4909-b673-653649978652\" does not declare shared dependencies"],"code":"ENTITY_NOT_FOUND"}"#
        );
    }

    #[tokio::test]
    async fn a_driver_rejection_serialises_the_postgres_message_alone() {
        let response = unhandled_message(
            StatusCode::INTERNAL_SERVER_ERROR,
            "invalid input syntax for type uuid: \"not-a-uuid\"",
        );
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        let bytes = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .expect("readable body");
        assert_eq!(
            String::from_utf8_lossy(&bytes),
            r#""invalid input syntax for type uuid: \"not-a-uuid\"""#,
            "the reference body is the bare json string the driver reported"
        );
        assert_eq!(bytes.len(), 52);
    }
}
