use axum::body::Body;
use axum::extract::Request;
use axum::http::HeaderName;
use axum::http::HeaderValue;
use axum::http::Response;
use axum::middleware::Next;

const POWERED_BY: HeaderName = HeaderName::from_static("x-powered-by");
const POWERED_BY_VALUE: HeaderValue = HeaderValue::from_static("Express");

pub async fn powered_by_header(request: Request, next: Next) -> Response<Body> {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(POWERED_BY.clone(), POWERED_BY_VALUE.clone());
    response
}

#[cfg(test)]
mod tests {
    use axum::http::Method;
    use axum::routing::get;
    use axum::Router;
    use tower::ServiceExt;

    use super::*;

    fn app() -> Router {
        Router::new()
            .route("/healthz", get(|| async { "ok" }))
            .route("/people", get(|| async { "shell" }))
            .route("/nope", get(|| async { "nope" }))
            .layer(axum::middleware::from_fn(powered_by_header))
    }

    #[tokio::test]
    async fn every_served_response_carries_the_reference_server_stamp() {
        for (method, path) in [
            (Method::GET, "/healthz"),
            (Method::GET, "/people"),
            (Method::OPTIONS, "/nope"),
        ] {
            let response = app()
                .oneshot(
                    Request::builder()
                        .method(method.clone())
                        .uri(path)
                        .body(Body::empty())
                        .expect("request builds"),
                )
                .await
                .expect("serving the request");
            assert_eq!(
                response.headers()[POWERED_BY.clone()],
                "Express",
                "{method} {path} carries the stamp the reference sends on every leg"
            );
        }
    }
}
