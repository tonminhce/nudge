use axum::extract::OriginalUri;
use axum::extract::Path;
use axum::extract::State;
use axum::http::header::CACHE_CONTROL;
use axum::http::header::CONTENT_LENGTH;
use axum::http::header::CONTENT_TYPE;
use axum::http::header::LOCATION;
use axum::http::header::VARY;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use sqlx::PgPool;
use uuid::Uuid;

use super::recipient_error_page;
use super::recipient_response;
use super::HTML_UTF8;
use super::NO_STORE;
use super::REFERRER_POLICY;
use crate::routes::discovery::gate;
use crate::routes::discovery::nest_not_found;
use crate::routes::discovery::VARY_ORIGIN;
use crate::state::AppState;

const CAMPAIGN_TRACKING_TOKEN_SEPARATOR: char = '.';
const OPEN_PIXEL_BASE64: &str = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
const OPEN_PIXEL_CACHE_CONTROL: &str = "no-store, no-cache, must-revalidate, private";
const NO_REFERRER: &str = "no-referrer";

fn is_canonical_uuid(identifier: &str) -> bool {
    Uuid::parse_str(identifier).is_ok_and(|parsed| parsed.to_string() == identifier)
}

fn decode_identifiers(token: &str) -> Option<[Uuid; 3]> {
    let decoded = URL_SAFE_NO_PAD.decode(token).ok()?;

    if URL_SAFE_NO_PAD.encode(&decoded) != token {
        return None;
    }

    let text = String::from_utf8(decoded).ok()?;
    let parts: Vec<&str> = text.split(CAMPAIGN_TRACKING_TOKEN_SEPARATOR).collect();
    let [workspace_id, delivery_id, short_link_id] = parts.as_slice() else {
        return None;
    };

    for identifier in [*workspace_id, *delivery_id, *short_link_id] {
        if !is_canonical_uuid(identifier) {
            return None;
        }
    }

    Some([
        Uuid::parse_str(workspace_id).ok()?,
        Uuid::parse_str(delivery_id).ok()?,
        Uuid::parse_str(short_link_id).ok()?,
    ])
}

async fn short_link_destination(
    pool: &PgPool,
    workspace_id: Uuid,
    short_link_id: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let sql = format!(
        "SELECT \"resolvedDestinationUrl\" FROM \"{schema}\".\"shortLink\" \
         WHERE id = $1 AND \"deletedAt\" IS NULL"
    );

    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(short_link_id)
        .fetch_optional(pool)
        .await
}

fn is_trackable_destination(destination: &str) -> bool {
    let lowered = destination.to_ascii_lowercase();

    !destination
        .chars()
        .any(|character| character == '\r' || character == '\n')
        && (lowered.starts_with("https://") || lowered.starts_with("http://"))
        && url::Url::parse(destination).is_ok()
}

fn open_pixel_bytes() -> Vec<u8> {
    STANDARD_NO_PAD
        .decode(OPEN_PIXEL_BASE64)
        .unwrap_or_default()
}

fn recipient_status_page(status: StatusCode, referrer_policy: bool) -> Response {
    recipient_response(status, recipient_error_page(status), referrer_policy)
}

fn redirect_response(destination: &str) -> Response {
    let location =
        HeaderValue::from_str(destination).unwrap_or_else(|_| HeaderValue::from_static("/"));
    let mut response = (StatusCode::FOUND, Vec::new()).into_response();
    let headers = response.headers_mut();
    headers.insert(LOCATION, location);
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(HTML_UTF8));
    headers.insert(VARY, HeaderValue::from_static(VARY_ORIGIN));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
    headers.insert(
        REFERRER_POLICY.clone(),
        HeaderValue::from_static(NO_REFERRER),
    );
    response
}

fn open_pixel_response() -> Response {
    let pixel = open_pixel_bytes();
    let length = pixel.len().to_string();
    let mut response = (StatusCode::OK, pixel).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("image/gif"));
    headers.insert(VARY, HeaderValue::from_static(VARY_ORIGIN));
    headers.insert(
        CACHE_CONTROL,
        HeaderValue::from_static(OPEN_PIXEL_CACHE_CONTROL),
    );
    headers.insert(
        CONTENT_LENGTH,
        HeaderValue::from_str(&length).unwrap_or_else(|_| HeaderValue::from_static("0")),
    );
    headers.insert(
        REFERRER_POLICY.clone(),
        HeaderValue::from_static(NO_REFERRER),
    );
    response
}

pub(crate) async fn tracked_link_route(
    State(state): State<AppState>,
    method: Method,
    Path(token): Path<String>,
    OriginalUri(original_uri): OriginalUri,
) -> Response {
    gate(&method, original_uri.path(), Method::GET, move || {
        tracked_link(state, token)
    })
    .await
}

async fn tracked_link(state: AppState, token: String) -> Response {
    let Some([workspace_id, _delivery_id, short_link_id]) = decode_identifiers(&token) else {
        return recipient_status_page(StatusCode::BAD_REQUEST, true);
    };

    match short_link_destination(&state.core_pool, workspace_id, short_link_id).await {
        Ok(Some(destination)) if is_trackable_destination(&destination) => {
            redirect_response(&destination)
        }
        Ok(_) => recipient_status_page(StatusCode::NOT_FOUND, true),
        Err(_) => recipient_status_page(StatusCode::INTERNAL_SERVER_ERROR, true),
    }
}

pub(crate) async fn open_pixel_route(method: Method, OriginalUri(uri): OriginalUri) -> Response {
    gate(&method, uri.path(), Method::GET, || {
        std::future::ready(open_pixel_response())
    })
    .await
}

pub(crate) async fn unsubscribe_route(method: Method, OriginalUri(uri): OriginalUri) -> Response {
    if method == Method::GET || method == Method::POST {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    }

    nest_not_found(&method, uri.path())
}

pub(crate) async fn unsubscribe_preferences_route(
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::POST, || {
        std::future::ready(recipient_status_page(StatusCode::BAD_REQUEST, false))
    })
    .await
}

pub(crate) async fn unsubscribe_all_route(
    method: Method,
    OriginalUri(uri): OriginalUri,
) -> Response {
    gate(&method, uri.path(), Method::POST, || {
        std::future::ready(recipient_status_page(StatusCode::BAD_REQUEST, false))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::to_bytes;
    use axum::http::HeaderMap;
    use axum::http::Uri;

    async fn measured(response: Response) -> (HeaderMap, usize) {
        let headers = response.headers().clone();
        let body = to_bytes(response.into_body(), 8_192).await.expect("body");

        (headers, body.len())
    }

    fn tracking_token(parts: usize) -> String {
        let joined = (0..parts)
            .map(|_| Uuid::new_v4().to_string())
            .collect::<Vec<String>>()
            .join(&CAMPAIGN_TRACKING_TOKEN_SEPARATOR.to_string());

        URL_SAFE_NO_PAD.encode(joined)
    }

    #[test]
    fn decode_answers_the_three_canonical_uuids_only() {
        let three = tracking_token(3);
        let identifiers = decode_identifiers(&three).expect("the triple decodes");
        let expected: Vec<String> = String::from_utf8(
            URL_SAFE_NO_PAD
                .decode(&three)
                .expect("the token is base64url"),
        )
        .expect("utf8")
        .split(CAMPAIGN_TRACKING_TOKEN_SEPARATOR)
        .map(str::to_string)
        .collect();

        assert_eq!(
            identifiers
                .iter()
                .map(|identifier| identifier.to_string())
                .collect::<Vec<String>>(),
            expected
        );
        assert_eq!(decode_identifiers(&tracking_token(2)), None);
        assert_eq!(decode_identifiers(&tracking_token(4)), None);
    }

    #[test]
    fn decode_rejects_non_canonical_and_non_uuid_payloads() {
        assert_eq!(decode_identifiers(""), None);
        assert_eq!(decode_identifiers("bad!token"), None);
        assert_eq!(decode_identifiers("zzzzzzzzzzzz"), None);
        assert_eq!(decode_identifiers(&format!("{}=", tracking_token(3))), None);
        let not_uuid = URL_SAFE_NO_PAD.encode("nope.nope.nope");
        assert_eq!(decode_identifiers(&not_uuid), None);
        let hyphenless = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}.{}",
            Uuid::new_v4().simple(),
            Uuid::new_v4(),
            Uuid::new_v4()
        ));
        assert_eq!(decode_identifiers(&hyphenless), None);
        let mixed = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}.{}",
            Uuid::new_v4(),
            "not-a-uuid",
            Uuid::new_v4()
        ));
        assert_eq!(decode_identifiers(&mixed), None);
        let uppercase = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}.{}",
            Uuid::new_v4().to_string().to_uppercase(),
            Uuid::new_v4(),
            Uuid::new_v4()
        ));
        assert_eq!(decode_identifiers(&uppercase), None);
    }

    #[test]
    fn pixel_is_the_upstream_one_by_one_gif() {
        let bytes = open_pixel_bytes();

        assert_eq!(bytes.len(), 42);
        assert_eq!(&bytes[..6], b"GIF89a");
        assert_eq!(bytes[41], 0x3b);
    }

    #[test]
    fn open_pixel_response_carries_the_measured_headers() {
        let response = open_pixel_response();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_TYPE], "image/gif");
        assert_eq!(response.headers()[CACHE_CONTROL], OPEN_PIXEL_CACHE_CONTROL);
        assert_eq!(response.headers()[VARY], VARY_ORIGIN);
        assert_eq!(response.headers()[CONTENT_LENGTH], "42");
        assert_eq!(response.headers()[REFERRER_POLICY.clone()], NO_REFERRER);
    }

    #[tokio::test]
    async fn non_get_methods_answer_the_nest_not_found_shape() {
        let pixel = open_pixel_route(
            Method::DELETE,
            OriginalUri(Uri::from_static("/emailing/o/anything")),
        )
        .await;

        assert_eq!(pixel.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            pixel.headers()[CONTENT_TYPE],
            crate::routes::discovery::JSON_UTF8
        );
    }

    #[tokio::test]
    async fn unsubscribe_methods_answer_the_measured_pages() {
        for method in [Method::GET, Method::POST] {
            let response = unsubscribe_route(
                method,
                OriginalUri(Uri::from_static("/emailing/unsubscribe")),
            )
            .await;

            let (headers, length) = measured(response).await;

            assert_eq!(length, 685);
            assert_eq!(headers[CONTENT_TYPE], HTML_UTF8);
            assert_eq!(headers[CACHE_CONTROL], NO_STORE);
            assert_eq!(headers[VARY], VARY_ORIGIN);
            assert!(headers.get(REFERRER_POLICY.clone()).is_none());
        }

        let deleted = unsubscribe_route(
            Method::DELETE,
            OriginalUri(Uri::from_static("/emailing/unsubscribe")),
        )
        .await;

        let (deleted_headers, deleted_length) = measured(deleted).await;

        assert_eq!(
            deleted_headers[CONTENT_TYPE],
            crate::routes::discovery::JSON_UTF8
        );
        assert_eq!(deleted_length, 86);

        let preferences = unsubscribe_preferences_route(
            Method::GET,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/preferences")),
        )
        .await;

        let (_, preferences_length) = measured(preferences).await;

        assert_eq!(preferences_length, 95);

        let posted = unsubscribe_preferences_route(
            Method::POST,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/preferences")),
        )
        .await;

        assert_eq!(posted.status(), StatusCode::BAD_REQUEST);

        let unsubscribed = unsubscribe_all_route(
            Method::POST,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/all")),
        )
        .await;

        assert_eq!(unsubscribed.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn an_undecodable_token_maps_to_the_measured_bad_request_page() {
        assert_eq!(decode_identifiers("not-base64!!!"), None);

        let response = recipient_status_page(StatusCode::BAD_REQUEST, true);
        let (headers, length) = measured(response).await;

        assert_eq!(length, 685);
        assert_eq!(headers[CONTENT_TYPE], HTML_UTF8);
        assert_eq!(headers[CACHE_CONTROL], NO_STORE);
        assert_eq!(headers[VARY], VARY_ORIGIN);
        assert_eq!(headers[REFERRER_POLICY.clone()], NO_REFERRER);
    }

    #[tokio::test]
    async fn an_unreachable_database_answers_the_measured_error_page() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_secs(1))
            .connect_lazy("postgres://127.0.0.1:1/none")
            .expect("lazy pool");
        let response = recipient_status_page(StatusCode::INTERNAL_SERVER_ERROR, true);

        let (headers, length) = measured(response).await;

        assert_eq!(length, 616);
        assert_eq!(headers[REFERRER_POLICY.clone()], NO_REFERRER);
        assert_eq!(headers[CACHE_CONTROL], NO_STORE);
        assert!(
            short_link_destination(&pool, Uuid::new_v4(), Uuid::new_v4())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn a_missing_short_link_answers_the_measured_not_found_page() {
        let response = recipient_status_page(StatusCode::NOT_FOUND, true);
        let (headers, length) = measured(response).await;
        let body = recipient_error_page(StatusCode::NOT_FOUND);

        assert_eq!(headers[CONTENT_TYPE], HTML_UTF8);
        assert_eq!(length, 632);
        assert!(body.contains("<title>Link not found</title>"));
        assert!(body.contains("This link does not exist or is no longer available."));
    }

    #[test]
    fn redirect_carries_destination_and_declared_headers() {
        let response = redirect_response("https://example.com/a");

        assert_eq!(response.status(), StatusCode::FOUND);
        assert_eq!(response.headers()[LOCATION], "https://example.com/a");
        assert_eq!(response.headers()[CACHE_CONTROL], NO_STORE);
        assert_eq!(response.headers()[CONTENT_TYPE], HTML_UTF8);
        assert_eq!(response.headers()[VARY], VARY_ORIGIN);
        assert_eq!(response.headers()[REFERRER_POLICY.clone()], NO_REFERRER);
    }

    #[test]
    fn destinations_are_filtered_like_upstream() {
        assert!(is_trackable_destination("https://example.com/a"));
        assert!(is_trackable_destination("HTTPS://example.com/a"));
        assert!(is_trackable_destination("http://example.com"));
        assert!(!is_trackable_destination("ftp://example.com"));
        assert!(!is_trackable_destination("javascript:alert(1)"));
        assert!(!is_trackable_destination("example.com/a"));
        assert!(!is_trackable_destination(""));
        assert!(!is_trackable_destination("https://example.com/a\nx"));
    }
}
