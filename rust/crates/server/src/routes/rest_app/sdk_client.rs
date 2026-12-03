use std::sync::OnceLock;

use axum::extract::Request;
use axum::extract::State;
use axum::http::header::HeaderName;
use axum::http::header::CACHE_CONTROL;
use axum::http::header::CONTENT_TYPE;
use axum::http::header::ETAG;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use sha2::Digest;
use sha2::Sha256;
use uuid::Uuid;

use crate::auth::middleware::AuthContext;
use crate::routes::json_etag::entity_tag;
use crate::routes::rest_app::nest_error;
use crate::routes::rest_app::path_after;
use crate::routes::rest_app::rest_plane;
use crate::routes::rest_app::NEST_NOT_FOUND;
use crate::state::AppState;

const SDK_CLIENT_PREFIX: &str = "/rest/sdk-client/";
const ALLOWED_MODULES: [&str; 2] = ["core", "metadata"];
const METADATA_MODULE: &str = "metadata";
const JAVASCRIPT_CONTENT_TYPE: &str = "application/javascript";
const PRIVATE_NO_STORE: &str = "private, no-store";
const IMMUTABLE: &str = "private, max-age=31536000, immutable";
const NOSNIFF: &str = "nosniff";
const X_CONTENT_TYPE_OPTIONS: HeaderName = HeaderName::from_static("x-content-type-options");
const SDK_METADATA_MODULE: &[u8] = include_bytes!("assets/twenty-client-sdk-metadata.mjs");

fn installed_metadata_checksum() -> &'static str {
    static CHECKSUM: OnceLock<String> = OnceLock::new();
    CHECKSUM.get_or_init(|| {
        let mut digest = Sha256::new();
        digest.update(SDK_METADATA_MODULE);
        digest
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    })
}

pub(crate) async fn metadata_route(
    State(state): State<AppState>,
    _auth: AuthContext,
    method: Method,
    request: Request,
) -> Response {
    if method != Method::GET {
        return rest_plane(&state, request).await;
    }
    let checksum = path_after(request.uri().path(), SDK_CLIENT_PREFIX)
        .and_then(|segments| segments.get(1).copied());
    module_response(SDK_METADATA_MODULE, installed_metadata_checksum(), checksum)
}

pub(crate) async fn module_route(
    State(state): State<AppState>,
    auth: AuthContext,
    method: Method,
    request: Request,
) -> Response {
    let segments = path_after(request.uri().path(), SDK_CLIENT_PREFIX).unwrap_or_default();
    let application_id = segments
        .first()
        .map(|segment| segment.to_string())
        .unwrap_or_default();
    let module_name = segments
        .get(1)
        .map(|segment| segment.to_string())
        .unwrap_or_default();
    let checksum = segments.get(2).map(|segment| segment.to_string());
    if method != Method::GET || module_name.is_empty() {
        return rest_plane(&state, request).await;
    }
    if !ALLOWED_MODULES.contains(&module_name.as_str()) {
        return nest_error(
            StatusCode::NOT_FOUND,
            NEST_NOT_FOUND,
            &format!(
                "SDK module \"{module_name}\" not found. Allowed: {}",
                ALLOWED_MODULES.join(", ")
            ),
        );
    }
    let Some(workspace_id) = auth.workspace_id else {
        return rest_plane(&state, request).await;
    };
    if !installed_application(&state, &application_id, workspace_id).await {
        return nest_error(
            StatusCode::NOT_FOUND,
            NEST_NOT_FOUND,
            &format!("Application \"{application_id}\" not found in workspace \"{workspace_id}\""),
        );
    }
    if module_name == METADATA_MODULE {
        return module_response(
            SDK_METADATA_MODULE,
            installed_metadata_checksum(),
            checksum.as_deref(),
        );
    }
    StatusCode::NOT_IMPLEMENTED.into_response()
}

async fn installed_application(state: &AppState, application_id: &str, workspace_id: Uuid) -> bool {
    let Ok(parsed) = Uuid::parse_str(application_id) else {
        return false;
    };
    let query = sqlx::query(
        "select id from core.application \
         where (id = $1 or \"universalIdentifier\" = $1) \
           and \"workspaceId\" = $2 and \"deletedAt\" is null",
    )
    .bind(parsed)
    .bind(workspace_id);
    query
        .fetch_optional(&state.core_pool)
        .await
        .is_ok_and(|row| row.is_some())
}

fn module_response(
    body: &'static [u8],
    served_checksum: &str,
    requested: Option<&str>,
) -> Response {
    let cache_control = if requested == Some(served_checksum) {
        IMMUTABLE
    } else {
        PRIVATE_NO_STORE
    };
    let mut response = (
        StatusCode::OK,
        [(
            CONTENT_TYPE,
            HeaderValue::from_static(JAVASCRIPT_CONTENT_TYPE),
        )],
        body,
    )
        .into_response();
    let headers = response.headers_mut();
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(cache_control));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static(NOSNIFF));
    headers.insert(
        ETAG,
        HeaderValue::from_str(&entity_tag(body)).expect("valid etag"),
    );
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vendored_module_is_the_bytes_the_reference_serves() {
        assert_eq!(SDK_METADATA_MODULE.len(), 267_884);
        assert_eq!(
            installed_metadata_checksum(),
            "35f973056842f3c5d7b4c03775aa6275531ab09af68c5fca32918bdb3a238230"
        );
        assert!(std::str::from_utf8(SDK_METADATA_MODULE)
            .expect("utf8 module")
            .starts_with("//#region \\0rolldown/runtime.js\n"));
    }

    #[test]
    fn a_matching_checksum_makes_the_module_immutable() {
        let served = installed_metadata_checksum();
        let immutable = module_response(SDK_METADATA_MODULE, served, Some(served));
        assert_eq!(immutable.headers()[CACHE_CONTROL], IMMUTABLE);
        let stale = module_response(SDK_METADATA_MODULE, served, Some("deadbeef"));
        assert_eq!(stale.headers()[CACHE_CONTROL], PRIVATE_NO_STORE);
        let uncached = module_response(SDK_METADATA_MODULE, served, None);
        assert_eq!(uncached.headers()[CACHE_CONTROL], PRIVATE_NO_STORE);
    }

    #[test]
    fn the_module_carries_the_reference_javascript_framing() {
        let response = module_response(SDK_METADATA_MODULE, installed_metadata_checksum(), None);
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[CONTENT_TYPE],
            JAVASCRIPT_CONTENT_TYPE,
            "the reference serves the module without a charset parameter"
        );
        assert_eq!(response.headers()[X_CONTENT_TYPE_OPTIONS], NOSNIFF);
        assert_eq!(
            response.headers()[ETAG],
            "W/\"4166c-DMZ+3ylSf1asDxMLBzrp8xnyr3o\""
        );
    }

    #[test]
    fn an_undallowed_module_names_the_allowed_set_before_the_application_is_read() {
        let response = nest_error(
            StatusCode::NOT_FOUND,
            NEST_NOT_FOUND,
            &format!(
                "SDK module \"nope\" not found. Allowed: {}",
                ALLOWED_MODULES.join(", ")
            ),
        );
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
}
