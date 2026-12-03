use serde::Deserialize;
use serde::Serialize;
use serde_json::Map;
use serde_json::Value;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Endpoint {
    Metadata,
    Core,
}

impl Endpoint {
    pub fn path(self) -> &'static str {
        match self {
            Self::Metadata => "/metadata",
            Self::Core => "/graphql",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GraphQlLocation {
    pub line: Option<u32>,
    pub column: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphQlError {
    pub message: String,
    #[serde(default)]
    pub locations: Vec<GraphQlLocation>,
    #[serde(default)]
    pub extensions: Option<Value>,
}

pub const UNAUTHENTICATED: &str = "UNAUTHENTICATED";
pub const FORBIDDEN: &str = "FORBIDDEN";
pub const SESSION_SUPERSEDED: &str = "SESSION_SUPERSEDED";
pub const UNAUTHORIZED_MESSAGE: &str = "Unauthorized";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorAction {
    SupersededSession,
    ReAuthenticate,
    Ignore,
    Surface,
}

impl GraphQlError {
    fn extension_text(&self, key: &str) -> Option<&str> {
        self.extensions.as_ref()?.get(key).and_then(Value::as_str)
    }

    pub fn code(&self) -> Option<&str> {
        self.extension_text("code")
    }

    pub fn sub_code(&self) -> Option<&str> {
        self.extension_text("subCode")
    }

    pub fn user_friendly_message(&self) -> Option<&str> {
        self.extension_text("userFriendlyMessage")
    }

    pub fn is_session_superseded(&self) -> bool {
        self.sub_code() == Some(SESSION_SUPERSEDED)
    }

    pub fn is_unauthenticated(&self) -> bool {
        self.code() == Some(UNAUTHENTICATED) || self.message == UNAUTHORIZED_MESSAGE
    }

    pub fn is_swallowed(&self) -> bool {
        match self.code() {
            Some("NOT_FOUND")
            | Some("BAD_USER_INPUT")
            | Some(FORBIDDEN)
            | Some("CONFLICT")
            | Some("METADATA_VALIDATION_FAILED")
            | Some("RATE_LIMITED")
            | Some("QUOTA_EXHAUSTED")
            | Some("INTERNAL_SERVER_ERROR") => true,
            Some("USER_INPUT_ERROR") => {
                self.extensions
                    .as_ref()
                    .and_then(|extensions| extensions.get("isExpected"))
                    .and_then(Value::as_bool)
                    == Some(true)
            }
            _ => false,
        }
    }
}

pub fn error_action(errors: &[GraphQlError]) -> Option<ErrorAction> {
    let first = errors.first()?;

    if errors.iter().any(GraphQlError::is_session_superseded) {
        return Some(ErrorAction::SupersededSession);
    }

    if first.is_unauthenticated() {
        return Some(ErrorAction::ReAuthenticate);
    }

    if first.is_swallowed() {
        return Some(ErrorAction::Ignore);
    }

    Some(ErrorAction::Surface)
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GraphQlResponse {
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub errors: Option<Vec<GraphQlError>>,
    #[serde(default)]
    pub extensions: Option<Value>,
}

impl GraphQlResponse {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ClientError> {
        serde_json::from_slice(bytes).map_err(ClientError::Json)
    }

    pub fn into_data(self) -> Result<Value, ClientError> {
        if let Some(errors) = self.errors.filter(|errors| !errors.is_empty()) {
            return Err(ClientError::GraphQl(errors));
        }

        self.data.ok_or(ClientError::MissingData)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[cfg(not(target_arch = "wasm32"))]
    #[error("request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("invalid response JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("graphql returned {} error(s): {}", .0.len(), .0.iter().map(|error| error.message.as_str()).collect::<Vec<_>>().join("; "))]
    GraphQl(Vec<GraphQlError>),
    #[error("graphql response did not contain data")]
    MissingData,
    #[error("transport failed: {0}")]
    Transport(String),
    #[error("File upload was cancelled")]
    Cancelled,
    #[error("SSE failed: {0}")]
    Sse(#[from] crate::sse::SseError),
    #[cfg(target_arch = "wasm32")]
    #[error("browser transport failed: {0}")]
    GlooNet(#[from] gloo_net::Error),
    #[error("HTTP {status}: {message}")]
    Response {
        status: u16,
        message: String,
        code: Option<String>,
    },
    #[error("server URL must be an absolute http(s) URL")]
    InvalidBaseUrl,
}

impl ClientError {
    pub fn action(&self) -> Option<ErrorAction> {
        match self {
            Self::GraphQl(errors) => error_action(errors),
            Self::Response { status, code, .. } => Some(
                if *status == 401 || code.as_deref() == Some(UNAUTHENTICATED) {
                    ErrorAction::ReAuthenticate
                } else {
                    ErrorAction::Surface
                },
            ),
            _ => None,
        }
    }

    pub fn is_unauthenticated(&self) -> bool {
        self.action() == Some(ErrorAction::ReAuthenticate)
    }

    pub fn is_session_superseded(&self) -> bool {
        self.action() == Some(ErrorAction::SupersededSession)
    }

    pub fn is_swallowed(&self) -> bool {
        self.action() == Some(ErrorAction::Ignore)
    }

    pub fn user_friendly_message(&self) -> Option<&str> {
        match self {
            Self::GraphQl(errors) => errors.first().and_then(|error| {
                error
                    .user_friendly_message()
                    .or(Some(error.message.as_str()))
            }),
            Self::Response { message, .. } => Some(message.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RequestOptions {
    pub endpoint: Endpoint,
    pub operation_name: Option<String>,
    pub variables: Option<Value>,
    pub bearer_token: Option<String>,
    pub session_cookie: Option<String>,
    #[cfg(target_arch = "wasm32")]
    pub abort_signal: Option<web_sys::AbortSignal>,
}

impl RequestOptions {
    pub fn new(endpoint: Endpoint) -> Self {
        Self {
            endpoint,
            operation_name: None,
            variables: None,
            bearer_token: None,
            session_cookie: None,
            #[cfg(target_arch = "wasm32")]
            abort_signal: None,
        }
    }

    pub fn operation_name(mut self, operation_name: impl Into<String>) -> Self {
        self.operation_name = Some(operation_name.into());
        self
    }

    pub fn variables(mut self, variables: Value) -> Self {
        self.variables = Some(variables);
        self
    }

    pub fn bearer_token(mut self, token: impl Into<String>) -> Self {
        self.bearer_token = Some(token.into());
        self
    }

    pub fn session_cookie(mut self, cookie: impl Into<String>) -> Self {
        self.session_cookie = Some(cookie.into());
        self
    }

    #[cfg(target_arch = "wasm32")]
    pub fn abort_signal(mut self, signal: web_sys::AbortSignal) -> Self {
        self.abort_signal = Some(signal);
        self
    }
}

#[async_trait::async_trait(?Send)]
pub trait GraphQLClient {
    async fn execute(
        &self,
        base_url: &str,
        query: &str,
        options: RequestOptions,
    ) -> Result<GraphQlResponse, ClientError>;

    async fn execute_data(
        &self,
        base_url: &str,
        query: &str,
        options: RequestOptions,
    ) -> Result<Value, ClientError> {
        self.execute(base_url, query, options).await?.into_data()
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct ReqwestGraphQLClient {
    http: reqwest::Client,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for ReqwestGraphQLClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl ReqwestGraphQLClient {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .expect("reqwest client"),
        }
    }

    pub fn with_client(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn post_json(
        &self,
        base_url: &str,
        path: &str,
        body: Value,
    ) -> Result<Value, ClientError> {
        if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
            return Err(ClientError::InvalidBaseUrl);
        }
        let url = format!("{}{}", base_url.trim_end_matches('/'), path);
        let response = self.http.post(url).json(&body).send().await?;
        let status = response.status().as_u16();
        let bytes = response.bytes().await?;
        decode_json_response(status, &bytes)
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[async_trait::async_trait(?Send)]
impl GraphQLClient for ReqwestGraphQLClient {
    async fn execute(
        &self,
        base_url: &str,
        query: &str,
        options: RequestOptions,
    ) -> Result<GraphQlResponse, ClientError> {
        if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
            return Err(ClientError::InvalidBaseUrl);
        }

        let url = format!(
            "{}{}",
            base_url.trim_end_matches('/'),
            options.endpoint.path()
        );
        let mut body = serde_json::Map::new();
        body.insert(String::from("query"), Value::String(query.to_string()));
        body.insert(
            String::from("variables"),
            options
                .variables
                .unwrap_or_else(|| Value::Object(Map::new())),
        );
        if let Some(operation_name) = options.operation_name {
            body.insert(String::from("operationName"), Value::String(operation_name));
        }

        let mut request = self.http.post(url).json(&body);

        if let Some(token) = options.bearer_token {
            request = request.bearer_auth(token);
        }

        if let Some(cookie) = options.session_cookie {
            request = request.header(reqwest::header::COOKIE, cookie);
        }

        let response = self.http.execute(request.build()?).await?;
        let status = response.status().as_u16();
        let bytes = response.bytes().await?;

        decode_graphql_response(status, &bytes)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub type BrowserGraphQLClient = ReqwestGraphQLClient;

#[cfg(target_arch = "wasm32")]
#[derive(Debug, Clone, Default)]
pub struct BrowserGraphQLClient;

#[cfg(target_arch = "wasm32")]
impl BrowserGraphQLClient {
    pub const fn new() -> Self {
        Self
    }

    pub async fn post_json(
        &self,
        base_url: &str,
        path: &str,
        body: Value,
    ) -> Result<Value, ClientError> {
        if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
            return Err(ClientError::InvalidBaseUrl);
        }
        let url = format!("{}{}", base_url.trim_end_matches('/'), path);
        let request = gloo_net::http::Request::post(&url)
            .credentials(web_sys::RequestCredentials::Include)
            .json(&body)
            .map_err(|error| ClientError::Transport(error.to_string()))?;
        let response = request
            .send()
            .await
            .map_err(|error| ClientError::Transport(error.to_string()))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|error| ClientError::Transport(error.to_string()))?;
        decode_json_response(status, text.as_bytes())
    }

    pub async fn execute_data_with_abort_signal(
        &self,
        base_url: &str,
        query: &str,
        options: RequestOptions,
        signal: &web_sys::AbortSignal,
    ) -> Result<Value, ClientError> {
        self.execute_with_abort_signal(base_url, query, options, Some(signal))
            .await?
            .into_data()
    }

    async fn execute_with_abort_signal(
        &self,
        base_url: &str,
        query: &str,
        options: RequestOptions,
        signal: Option<&web_sys::AbortSignal>,
    ) -> Result<GraphQlResponse, ClientError> {
        if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
            return Err(ClientError::InvalidBaseUrl);
        }

        let url = format!(
            "{}{}",
            base_url.trim_end_matches('/'),
            options.endpoint.path()
        );
        let mut body = serde_json::Map::new();
        body.insert(String::from("query"), Value::String(query.to_string()));
        body.insert(
            String::from("variables"),
            options
                .variables
                .unwrap_or_else(|| Value::Object(Map::new())),
        );
        if let Some(operation_name) = options.operation_name {
            body.insert(String::from("operationName"), Value::String(operation_name));
        }

        let mut builder = gloo_net::http::Request::post(&url);
        let abort_signal = options.abort_signal.clone();
        builder = builder.abort_signal(options.abort_signal.as_ref());
        let uses_bearer = options.bearer_token.is_some();
        if let Some(token) = options.bearer_token {
            builder = builder.header("authorization", &format!("Bearer {token}"));
        }
        let _ = options.session_cookie;
        let credentials = if uses_bearer {
            web_sys::RequestCredentials::SameOrigin
        } else {
            web_sys::RequestCredentials::Include
        };
        let request = builder
            .abort_signal(signal)
            .credentials(credentials)
            .json(&body)
            .map_err(|error| ClientError::Transport(error.to_string()))?;
        let response = request
            .send()
            .await
            .map_err(|error| transport_error(&abort_signal, error))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|error| transport_error(&abort_signal, error))?;

        decode_graphql_response(status, text.as_bytes())
    }
}

#[cfg(target_arch = "wasm32")]
#[async_trait::async_trait(?Send)]
impl GraphQLClient for BrowserGraphQLClient {
    async fn execute(
        &self,
        base_url: &str,
        query: &str,
        options: RequestOptions,
    ) -> Result<GraphQlResponse, ClientError> {
        self.execute_with_abort_signal(base_url, query, options, None)
            .await
    }
}

#[cfg(target_arch = "wasm32")]
fn transport_error(
    abort_signal: &Option<web_sys::AbortSignal>,
    error: gloo_net::Error,
) -> ClientError {
    cancelled_error(
        abort_signal.as_ref().is_some_and(|signal| signal.aborted()),
        error.to_string(),
    )
}

#[cfg(any(target_arch = "wasm32", test))]
fn cancelled_error(cancelled: bool, message: String) -> ClientError {
    if cancelled {
        ClientError::Cancelled
    } else {
        ClientError::Transport(message)
    }
}

fn response_code(payload: &Value) -> Option<String> {
    payload
        .get("extensions")
        .and_then(|extensions| extensions.get("code"))
        .and_then(Value::as_str)
        .or_else(|| payload.get("error").and_then(Value::as_str))
        .or_else(|| {
            payload
                .get("errors")
                .and_then(Value::as_array)
                .and_then(|errors| errors.first())
                .and_then(|error| error.get("extensions"))
                .and_then(|extensions| extensions.get("code"))
                .and_then(Value::as_str)
        })
        .map(str::to_string)
}

fn response_error(status: u16, payload: &Value) -> ClientError {
    let message = payload["messages"]
        .as_array()
        .and_then(|messages| messages.first())
        .and_then(Value::as_str)
        .or_else(|| payload["message"].as_str())
        .or_else(|| {
            payload
                .get("errors")
                .and_then(Value::as_array)
                .and_then(|errors| errors.first())
                .and_then(|error| error.get("message"))
                .and_then(Value::as_str)
        })
        .unwrap_or("Request failed")
        .to_string();
    let code = response_code(payload);

    ClientError::Response {
        status,
        message,
        code,
    }
}

fn decode_json_response(status: u16, bytes: &[u8]) -> Result<Value, ClientError> {
    let payload = serde_json::from_slice(bytes).map_err(ClientError::Json)?;
    if (200..300).contains(&status) {
        return Ok(payload);
    }

    Err(response_error(status, &payload))
}

fn has_graphql_errors(payload: &Value) -> bool {
    payload
        .get("errors")
        .and_then(Value::as_array)
        .is_some_and(|errors| !errors.is_empty())
}

fn decode_graphql_response(status: u16, bytes: &[u8]) -> Result<GraphQlResponse, ClientError> {
    let payload: Value = serde_json::from_slice(bytes).map_err(ClientError::Json)?;

    if !(200..300).contains(&status) && !has_graphql_errors(&payload) {
        return Err(response_error(status, &payload));
    }

    serde_json::from_value(payload).map_err(ClientError::Json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_aborted_transport_reads_as_cancellation_not_as_a_network_failure() {
        assert!(matches!(
            cancelled_error(true, String::from("AbortError")),
            ClientError::Cancelled
        ));
        assert!(matches!(
            cancelled_error(false, String::from("network down")),
            ClientError::Transport(message) if message == "network down"
        ));
    }

    #[test]
    fn graphql_response_matches_the_upstream_error_envelope() {
        let response = GraphQlResponse::from_bytes(
            br#"{"data":{"people":null},"errors":[{"message":"Record not found","locations":[{"line":1,"column":10}],"extensions":{"code":"NOT_FOUND","subCode":"RECORD_NOT_FOUND"}}]}"#,
        )
        .unwrap();

        assert_eq!(
            response.errors.as_ref().unwrap()[0]
                .extensions
                .as_ref()
                .unwrap()["subCode"],
            "RECORD_NOT_FOUND"
        );
        assert!(matches!(response.into_data(), Err(ClientError::GraphQl(_))));
    }

    #[test]
    fn metadata_and_core_endpoints_keep_the_upstream_paths() {
        assert_eq!(Endpoint::Metadata.path(), "/metadata");
        assert_eq!(Endpoint::Core.path(), "/graphql");
    }

    #[test]
    fn request_options_keep_operation_and_variables() {
        let options = RequestOptions::new(Endpoint::Core)
            .operation_name("FindManyPeople")
            .variables(serde_json::json!({"first": 2}));
        assert_eq!(options.operation_name.as_deref(), Some("FindManyPeople"));
        assert_eq!(options.variables.unwrap()["first"], 2);
    }

    #[test]
    fn json_response_preserves_auth_error_messages() {
        let error = decode_json_response(
            400,
            br#"{"statusCode":400,"error":"INVALID_INPUT","messages":["Email is not a valid email address"]}"#,
        )
        .expect_err("auth error");
        assert!(matches!(
            error,
            ClientError::Response { status: 400, ref message, ref code }
                if message == "Email is not a valid email address"
                    && code.as_deref() == Some("INVALID_INPUT")
        ));
        assert!(!error.is_unauthenticated());
    }

    #[test]
    fn json_response_accepts_success_payloads() {
        let response = decode_json_response(200, br#"{"exists":false}"#).unwrap();
        assert_eq!(response["exists"], false);
    }

    #[test]
    fn the_measured_unauthenticated_envelope_is_the_reference_reauth_token() {
        let response = decode_graphql_response(
            200,
            br#"{"errors":[{"message":"Authentication required","extensions":{"subCode":"UNAUTHENTICATED","userFriendlyMessage":{"id":"z+7x/s","message":"You must be authenticated to perform this action."},"code":"UNAUTHENTICATED"}}]}"#,
        )
        .unwrap();
        let error = response.into_data().expect_err("graphql error");

        assert_eq!(error.action(), Some(ErrorAction::ReAuthenticate));
        assert_eq!(
            match &error {
                ClientError::GraphQl(errors) => errors[0].code(),
                _ => None,
            },
            Some(UNAUTHENTICATED)
        );
    }

    #[test]
    fn a_non_success_status_keeps_the_graphql_error_tokens() {
        let response = decode_graphql_response(
            401,
            br#"{"errors":[{"message":"Token invalid.","extensions":{"userFriendlyMessage":{"id":"z+7x/s","message":"You must be authenticated to perform this action."},"subCode":"UNAUTHENTICATED","code":"UNAUTHENTICATED"}}]}"#,
        )
        .expect("the graphql envelope decides, not the status");
        let error = response.into_data().expect_err("graphql error");

        assert_eq!(error.action(), Some(ErrorAction::ReAuthenticate));
        assert_eq!(
            match &error {
                ClientError::GraphQl(errors) => errors[0].message.as_str(),
                _ => "",
            },
            "Token invalid."
        );
    }

    #[test]
    fn a_non_success_status_without_graphql_errors_reports_the_rest_code() {
        let error = decode_graphql_response(
            400,
            br#"{"statusCode":400,"error":"INVALID_INPUT","messages":["Email is not a valid email address"]}"#,
        )
        .expect_err("rest error");

        assert_eq!(error.action(), Some(ErrorAction::Surface));
        assert_eq!(
            error.user_friendly_message(),
            Some("Email is not a valid email address")
        );
        assert!(matches!(
            error,
            ClientError::Response { code: Some(ref code), .. } if code == "INVALID_INPUT"
        ));
    }

    #[test]
    fn a_rest_unauthorized_status_is_the_reference_reauth_trigger() {
        let error = decode_json_response(401, br#"{"statusCode":401,"message":"Unauthorized"}"#)
            .expect_err("unauthorized");

        assert_eq!(error.action(), Some(ErrorAction::ReAuthenticate));
        assert_eq!(error.user_friendly_message(), Some("Unauthorized"));
    }

    #[test]
    fn a_plain_bad_request_is_not_the_reference_reauth_trigger() {
        let error = decode_json_response(
            400,
            br#"{"statusCode":400,"error":"BAD_REQUEST","message":"Nothing to update"}"#,
        )
        .expect_err("bad request");

        assert_eq!(error.action(), Some(ErrorAction::Surface));
        assert!(!error.is_unauthenticated());
    }

    #[test]
    fn session_superseded_is_the_reference_retry_token() {
        let error = ClientError::GraphQl(vec![
            GraphQlError {
                message: String::from("Internal Server Error"),
                locations: Vec::new(),
                extensions: Some(serde_json::json!({ "code": "INTERNAL_SERVER_ERROR" })),
            },
            GraphQlError {
                message: String::from("Another session took over"),
                locations: Vec::new(),
                extensions: Some(
                    serde_json::json!({ "subCode": SESSION_SUPERSEDED, "code": "UNAUTHENTICATED" }),
                ),
            },
        ]);

        assert_eq!(error.action(), Some(ErrorAction::SupersededSession));
        assert!(error.is_session_superseded());
    }

    #[test]
    fn the_first_graphql_error_decides_the_outcome() {
        let error = ClientError::GraphQl(vec![
            GraphQlError {
                message: String::from("Record not found"),
                locations: Vec::new(),
                extensions: Some(serde_json::json!({ "code": "NOT_FOUND" })),
            },
            GraphQlError {
                message: String::from("Token invalid."),
                locations: Vec::new(),
                extensions: Some(serde_json::json!({ "code": UNAUTHENTICATED })),
            },
        ]);

        assert_eq!(error.action(), Some(ErrorAction::Ignore));
    }

    #[test]
    fn the_reference_swallows_its_documented_graphql_codes() {
        for code in [
            "NOT_FOUND",
            "BAD_USER_INPUT",
            FORBIDDEN,
            "CONFLICT",
            "METADATA_VALIDATION_FAILED",
            "RATE_LIMITED",
            "QUOTA_EXHAUSTED",
            "INTERNAL_SERVER_ERROR",
        ] {
            let error = ClientError::GraphQl(vec![GraphQlError {
                message: String::from("boom"),
                locations: Vec::new(),
                extensions: Some(serde_json::json!({ "code": code })),
            }]);

            assert_eq!(
                error.action(),
                Some(ErrorAction::Ignore),
                "{code} must stay silent like the reference error link"
            );
        }
    }

    #[test]
    fn an_unexpected_user_input_error_is_surfaced_and_an_expected_one_is_not() {
        let unexpected = ClientError::GraphQl(vec![GraphQlError {
            message: String::from("Invalid input"),
            locations: Vec::new(),
            extensions: Some(serde_json::json!({ "code": "USER_INPUT_ERROR" })),
        }]);
        let expected = ClientError::GraphQl(vec![GraphQlError {
            message: String::from("Invalid input"),
            locations: Vec::new(),
            extensions: Some(serde_json::json!({ "code": "USER_INPUT_ERROR", "isExpected": true })),
        }]);

        assert_eq!(unexpected.action(), Some(ErrorAction::Surface));
        assert_eq!(expected.action(), Some(ErrorAction::Ignore));
    }

    #[test]
    fn a_graphql_error_with_an_unauthorized_message_is_the_reference_reauth_token() {
        let error = ClientError::GraphQl(vec![GraphQlError {
            message: String::from(UNAUTHORIZED_MESSAGE),
            locations: Vec::new(),
            extensions: None,
        }]);

        assert_eq!(error.action(), Some(ErrorAction::ReAuthenticate));
    }

    #[test]
    fn an_error_with_no_extensions_token_is_surfaced_not_reauth() {
        let error = ClientError::GraphQl(vec![GraphQlError {
            message: String::from("Something broke"),
            locations: Vec::new(),
            extensions: None,
        }]);

        assert_eq!(error.action(), Some(ErrorAction::Surface));
        assert_eq!(error.user_friendly_message(), Some("Something broke"));
    }

    #[test]
    fn a_transport_or_parse_failure_is_never_an_authentication_signal() {
        assert_eq!(
            ClientError::Transport(String::from("HTTP 401")).action(),
            None
        );
        assert_eq!(ClientError::MissingData.action(), None);
        assert_eq!(ClientError::Cancelled.action(), None);
        assert!(!ClientError::InvalidBaseUrl.is_unauthenticated());
    }

    #[test]
    fn an_i18n_object_user_friendly_message_is_not_read_as_a_string() {
        let error = ClientError::GraphQl(vec![GraphQlError {
            message: String::from("Token invalid."),
            locations: Vec::new(),
            extensions: Some(serde_json::json!({
                "userFriendlyMessage": { "id": "z+7x/s", "message": "You must be authenticated to perform this action." },
                "code": UNAUTHENTICATED,
            })),
        }]);

        assert_eq!(
            match &error {
                ClientError::GraphQl(errors) => errors[0].user_friendly_message(),
                _ => None,
            },
            None
        );
        assert_eq!(error.user_friendly_message(), Some("Token invalid."));
    }
}
