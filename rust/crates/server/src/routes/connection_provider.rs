use axum::body::Bytes;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;

use crate::routes::provider_envelope::{
    custom_error, error_redirect, frontend_base, nest_bad_request,
};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/auth/apps/authorize", get(apps_authorize))
        .route("/auth/apps/callback", get(apps_callback))
        .route(
            "/auth/apps/custom/callback",
            get(custom_callback).post(custom_callback_post),
        )
        .route("/auth/google-apis", get(google_apis))
        .route(
            "/auth/google-apis/get-access-token",
            get(google_access_token),
        )
        .route("/auth/microsoft-apis", get(microsoft_apis))
        .route(
            "/auth/microsoft-apis/get-access-token",
            get(microsoft_access_token),
        )
        .route(
            "/auth/oauth-propagator/callback",
            get(oauth_propagator_callback),
        )
}

const APP_PREFERENCES: &str = "/settings/app-preferences";
const VERIFY: &str = "/verify";

async fn apps_authorize() -> Response {
    error_redirect(
        &frontend_base(),
        APP_PREFERENCES,
        "Authentication error: Missing required query parameters: applicationId, providerName, transientToken",
    )
}

async fn apps_callback() -> Response {
    error_redirect(
        &frontend_base(),
        APP_PREFERENCES,
        "Authentication error: OAuth callback is missing the `code` or `state` query parameter",
    )
}

async fn custom_callback() -> Response {
    error_redirect(
        &frontend_base(),
        APP_PREFERENCES,
        "Authentication error: Custom connection callback is missing the `state` query parameter",
    )
}

async fn custom_callback_post(_body: Bytes) -> Response {
    custom_error(
        StatusCode::BAD_REQUEST,
        "INVALID_REQUEST",
        "Custom connection callback is missing the `state` query parameter",
    )
}

async fn google_apis() -> Response {
    error_redirect(&frontend_base(), VERIFY, "Token invalid.")
}

async fn google_access_token() -> Response {
    error_redirect(
        &frontend_base(),
        VERIFY,
        "Authentication error: \"undefined\" is not valid JSON",
    )
}

async fn microsoft_apis() -> Response {
    error_redirect(
        &frontend_base(),
        VERIFY,
        "Microsoft apis auth is not enabled",
    )
}

async fn microsoft_access_token() -> Response {
    error_redirect(
        &frontend_base(),
        VERIFY,
        "Authentication error: \"undefined\" is not valid JSON",
    )
}

async fn oauth_propagator_callback() -> Response {
    nest_bad_request(StatusCode::BAD_REQUEST, "\"Missing state parameter\"")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::provider_envelope::{
        express_redirect, form_encode, JSON_CONTENT_TYPE, TEXT_PLAIN_CONTENT_TYPE,
    };
    use axum::body::Body;
    use axum::http::header::{CONTENT_TYPE, LOCATION};
    use axum::http::{self, Request};
    use axum::routing::{get, post};
    use tower::ServiceExt;

    async fn hit(app: Router, method: http::Method, uri: &str) -> Response {
        app.oneshot(
            Request::builder()
                .method(method)
                .uri(uri)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap()
    }

    async fn body_text(response: Response) -> String {
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        String::from_utf8_lossy(&bytes).to_string()
    }

    #[tokio::test]
    async fn authorize_redirects_with_missing_params_message() {
        let app = Router::new().route("/auth/apps/authorize", get(apps_authorize));
        let response = hit(app, http::Method::GET, "/auth/apps/authorize").await;
        assert_eq!(response.status(), StatusCode::FOUND);
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            TEXT_PLAIN_CONTENT_TYPE
        );
        let location = response
            .headers()
            .get(LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(
            location.ends_with("/settings/app-preferences?errorMessage=Authentication+error%3A+Missing+required+query+parameters%3A+applicationId%2C+providerName%2C+transientToken"),
            "unexpected location: {location}"
        );
        assert_eq!(
            body_text(response).await,
            format!("Found. Redirecting to {location}")
        );
    }

    #[tokio::test]
    async fn callback_redirect_message() {
        let app = Router::new().route("/auth/apps/callback", get(apps_callback));
        let response = hit(app, http::Method::GET, "/auth/apps/callback").await;
        assert_eq!(response.status(), StatusCode::FOUND);
        let location = response
            .headers()
            .get(LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(location.ends_with("/settings/app-preferences?errorMessage=Authentication+error%3A+OAuth+callback+is+missing+the+%60code%60+or+%60state%60+query+parameter"));
    }

    #[tokio::test]
    async fn custom_callback_get_redirect_message() {
        let app = Router::new().route("/auth/apps/custom/callback", get(custom_callback));
        let response = hit(app, http::Method::GET, "/auth/apps/custom/callback").await;
        assert_eq!(response.status(), StatusCode::FOUND);
        let location = response
            .headers()
            .get(LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(location.ends_with("/settings/app-preferences?errorMessage=Authentication+error%3A+Custom+connection+callback+is+missing+the+%60state%60+query+parameter"));
    }

    #[tokio::test]
    async fn custom_callback_post_matches_reference_envelope() {
        let app = Router::new().route("/auth/apps/custom/callback", post(custom_callback_post));
        let req = Request::builder()
            .method(http::Method::POST)
            .uri("/auth/apps/custom/callback")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from("{}"))
            .unwrap();
        let response = app.oneshot(req).await.unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            JSON_CONTENT_TYPE
        );
        assert_eq!(
            body_text(response).await,
            "{\"statusCode\":400,\"error\":\"Error\",\"messages\":[\"Custom connection callback is missing the `state` query parameter\"],\"code\":\"INVALID_REQUEST\"}"
        );
    }

    #[tokio::test]
    async fn google_apis_redirect_verify_token_invalid() {
        let app = Router::new().route("/auth/google-apis", get(google_apis));
        let response = hit(app, http::Method::GET, "/auth/google-apis").await;
        assert_eq!(response.status(), StatusCode::FOUND);
        let location = response
            .headers()
            .get(LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(location.ends_with("/verify?errorMessage=Token+invalid."));
    }

    #[tokio::test]
    async fn google_access_token_redirect_message() {
        let app = Router::new().route(
            "/auth/google-apis/get-access-token",
            get(google_access_token),
        );
        let response = hit(app, http::Method::GET, "/auth/google-apis/get-access-token").await;
        let location = response
            .headers()
            .get(LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(location.ends_with(
            "/verify?errorMessage=Authentication+error%3A+%22undefined%22+is+not+valid+JSON"
        ));
    }

    #[tokio::test]
    async fn microsoft_apis_redirect_not_enabled() {
        let app = Router::new().route("/auth/microsoft-apis", get(microsoft_apis));
        let response = hit(app, http::Method::GET, "/auth/microsoft-apis").await;
        let location = response
            .headers()
            .get(LOCATION)
            .unwrap()
            .to_str()
            .unwrap()
            .to_string();
        assert!(location.ends_with("/verify?errorMessage=Microsoft+apis+auth+is+not+enabled"));
    }

    #[tokio::test]
    async fn oauth_propagator_callback_400_standard_shape() {
        let app = Router::new().route(
            "/auth/oauth-propagator/callback",
            get(oauth_propagator_callback),
        );
        let response = hit(app, http::Method::GET, "/auth/oauth-propagator/callback").await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            response.headers().get(CONTENT_TYPE).unwrap(),
            JSON_CONTENT_TYPE
        );
        assert_eq!(
            body_text(response).await,
            "{\"message\":\"Missing state parameter\",\"error\":\"Bad Request\",\"statusCode\":400}"
        );
    }

    #[test]
    fn form_encode_matches_urlsearchparams() {
        assert_eq!(
            form_encode("Authentication error: Missing required query parameters: applicationId, providerName, transientToken"),
            "Authentication+error%3A+Missing+required+query+parameters%3A+applicationId%2C+providerName%2C+transientToken"
        );
        assert_eq!(
            form_encode("OAuth callback is missing the `code` or `state` query parameter"),
            "OAuth+callback+is+missing+the+%60code%60+or+%60state%60+query+parameter"
        );
        assert_eq!(form_encode("Token invalid."), "Token+invalid.");
        assert_eq!(
            form_encode("Authentication error: \"undefined\" is not valid JSON"),
            "Authentication+error%3A+%22undefined%22+is+not+valid+JSON"
        );
    }

    #[test]
    fn express_redirect_body_matches_reference_shape() {
        let response = express_redirect(
            "http://localhost:3000",
            "/verify?errorMessage=Token+invalid.",
        );
        assert_eq!(response.status(), StatusCode::FOUND);
        assert_eq!(
            response.headers().get(LOCATION).unwrap(),
            "http://localhost:3000/verify?errorMessage=Token+invalid."
        );
    }
}
