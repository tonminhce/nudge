pub mod application_connections;
pub mod cloudflare;
pub mod emailing;

use axum::http::header::CACHE_CONTROL;
use axum::http::header::CONTENT_TYPE;
use axum::http::header::VARY;
use axum::http::HeaderName;
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::any;
use axum::Router;

use crate::routes::discovery::VARY_ORIGIN;
use crate::state::AppState;

pub(crate) const RECIPIENT_PAGE_STYLE: &str = "body{font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;background:#fafafa;margin:0;padding:48px 16px;color:#1a1a1a;text-align:center}.card{max-width:420px;margin:0 auto;background:#fff;border:1px solid #ededed;border-radius:16px;padding:48px 32px}h1{font-size:24px;font-weight:700;margin:0 0 8px}p{color:#888;margin:0}";
pub(crate) const HTML_UTF8: &str = "text/html; charset=utf-8";
pub(crate) const NO_STORE: &str = "no-store";
pub(crate) const REFERRER_POLICY: HeaderName = HeaderName::from_static("referrer-policy");

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/emailing/c/{token}", any(emailing::tracked_link_route))
        .route("/emailing/o/{token}", any(emailing::open_pixel_route))
        .route("/emailing/unsubscribe", any(emailing::unsubscribe_route))
        .route(
            "/emailing/unsubscribe/preferences",
            any(emailing::unsubscribe_preferences_route),
        )
        .route(
            "/emailing/unsubscribe/all",
            any(emailing::unsubscribe_all_route),
        )
        .route(
            "/apps/connections/list",
            any(application_connections::list_route),
        )
        .route(
            "/apps/connections/get",
            any(application_connections::get_route),
        )
        .route(
            "/cloudflare/custom-hostname-webhooks",
            any(cloudflare::custom_hostname_webhooks_route),
        )
        .route(
            "/webhooks/cloudflare",
            any(cloudflare::custom_hostname_webhooks_route),
        )
}

pub(crate) fn escape_html(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            other => escaped.push(other),
        }
    }
    escaped
}

pub(crate) fn recipient_page(title: &str, message: &str) -> String {
    let title = escape_html(title);
    format!(
        concat!(
            r#"<!doctype html><html><head><meta charset="utf-8" />"#,
            r#"<meta name="viewport" content="width=device-width, initial-scale=1" />"#,
            "<title>{title}</title><style>{style}</style></head><body>",
            "<div class=\"card\"><h1>{title}</h1><p>{message}</p></div></body></html>"
        ),
        title = title,
        style = RECIPIENT_PAGE_STYLE,
        message = escape_html(message),
    )
}

pub(crate) fn recipient_error_page(status: StatusCode) -> String {
    if status == StatusCode::BAD_REQUEST {
        return recipient_page(
            "This link is not valid",
            "The link may be incomplete or expired. Open it again from the latest email you received.",
        );
    }
    if status == StatusCode::NOT_FOUND {
        return recipient_page(
            "Link not found",
            "This link does not exist or is no longer available.",
        );
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        return recipient_page("Too many requests", "Please wait a minute and try again.");
    }
    recipient_page("Something went wrong", "Please try again later.")
}

pub(crate) fn recipient_response(
    status: StatusCode,
    body: String,
    referrer_policy: bool,
) -> Response {
    let mut response = (status, body).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(HTML_UTF8));
    headers.insert(VARY, HeaderValue::from_static(VARY_ORIGIN));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
    if referrer_policy {
        headers.insert(REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_html_covers_the_five_upstream_entities() {
        assert_eq!(escape_html("&<>\"'a"), "&amp;&lt;&gt;&quot;&#39;a");
        assert_eq!(escape_html("plain"), "plain");
    }

    #[test]
    fn recipient_page_matches_the_measured_reference_bytes() {
        let page = recipient_page(
            "This link is not valid",
            "The link may be incomplete or expired. Open it again from the latest email you received.",
        );
        assert_eq!(page.len(), 685);
        assert!(page.starts_with(concat!(
            r#"<!doctype html><html><head><meta charset="utf-8" />"#,
            r#"<meta name="viewport" content="width=device-width, initial-scale=1" />"#,
            "<title>This link is not valid</title><style>"
        )));
        assert!(page.ends_with(
            "Open it again from the latest email you received.</p></div></body></html>"
        ));
        assert_eq!(page.matches(RECIPIENT_PAGE_STYLE).count(), 1);
    }

    #[test]
    fn recipient_page_escapes_both_slots() {
        let page = recipient_page("<b>&", "'\"");
        assert!(page.contains("<title>&lt;b&gt;&amp;</title>"));
        assert!(page.contains("<h1>&lt;b&gt;&amp;</h1>"));
        assert!(page.contains("<p>&#39;&quot;</p>"));
        assert!(!page.contains("<b>"));
    }

    #[test]
    fn error_pages_are_keyed_by_status() {
        assert!(recipient_error_page(StatusCode::BAD_REQUEST)
            .contains("<title>This link is not valid</title>"));
        assert!(
            recipient_error_page(StatusCode::NOT_FOUND).contains("<title>Link not found</title>")
        );
        assert!(recipient_error_page(StatusCode::TOO_MANY_REQUESTS)
            .contains("<title>Too many requests</title>"));
        assert!(recipient_error_page(StatusCode::INTERNAL_SERVER_ERROR)
            .contains("<title>Something went wrong</title>"));
    }
}
