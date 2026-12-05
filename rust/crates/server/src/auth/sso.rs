use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC};

use crate::state::AppState;

pub mod config;
pub mod flow;
pub mod google;
pub mod microsoft;
pub mod oidc;
pub mod saml;
pub mod state_store;

const UNRESERVED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

pub fn percent_encode(raw: &str) -> String {
    percent_encoding::utf8_percent_encode(raw, UNRESERVED).to_string()
}

pub fn xml_escape(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn redirect_response(location: &str) -> Response {
    (
        axum::http::StatusCode::FOUND,
        [(axum::http::header::LOCATION, location.to_string())],
    )
        .into_response()
}

pub fn optional_query_string(raw: Option<&str>) -> Option<String> {
    raw.filter(|raw| !raw.is_empty()).map(String::from)
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/google", get(google::auth_start))
        .route("/auth/google/redirect", get(google::auth_redirect))
        .route("/auth/microsoft", get(microsoft::auth_start))
        .route("/auth/microsoft/redirect", get(microsoft::auth_redirect))
        .route("/auth/oidc/login/{identityProviderId}", get(oidc::login))
        .route("/auth/oidc/callback", get(oidc::callback))
        .route(
            "/auth/saml/metadata/{identityProviderId}",
            get(saml::metadata),
        )
        .route("/auth/saml/login/{identityProviderId}", get(saml::login))
        .route(
            "/auth/saml/callback/{identityProviderId}",
            post(saml::callback),
        )
}
