#![allow(dead_code)]

pub mod chart_data;
pub mod collections;
pub mod errors;
pub mod events;
pub mod graphql;
pub mod handlers;
pub mod input;
pub mod menus;
pub mod operation_kind;
pub mod page_layout_position;
pub mod page_layouts;
pub mod roles;
pub mod selection;
pub mod service;
#[cfg(test)]
pub(crate) mod test_support;
pub mod validation_rules;
pub mod views;
pub mod workspace;

use std::collections::HashMap;
use std::convert::Infallible;

use axum::extract::FromRequestParts;
use axum::extract::Query;
use axum::extract::Request;
use axum::extract::State;
use axum::http::header::ACCEPT;
use axum::http::header::ALLOW;
use axum::http::header::CONTENT_TYPE;
use axum::http::HeaderMap;
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::response::sse::Event;
use axum::response::sse::KeepAlive;
use axum::response::sse::Sse;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::any;
use axum::Json;
use axum::Router;
use serde_json::json;
use serde_json::Value;
use std::time::Duration;
use tokio::time::MissedTickBehavior;

use crate::auth::error::AuthError;
use crate::auth::error::{
    AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE, AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE_ID,
};
use crate::auth::middleware::parse_bearer_scheme;
use crate::auth::middleware::AuthContext;
use crate::auth::session::is_request_allowed_to_receive_session_cookie;
use crate::auth::session::SESSION_COOKIE_ISSUE_FORBIDDEN_MESSAGE;
use crate::events::EventStreamRegistry;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::errors::OPERATION_RESOLUTION_FAILURE;
use crate::metadata::api::graphql::parse_request_lenient;
use crate::metadata::api::graphql::root_typename_field_errors;
use crate::metadata::api::graphql::select_metadata_root;
use crate::metadata::api::graphql::variable_rules;
use crate::metadata::api::graphql::FieldSelection;
use crate::metadata::api::graphql::GraphqlRequestBody;
use crate::metadata::api::graphql::OperationKind;
use crate::metadata::api::graphql::VariableRules;
use crate::metadata::api::handlers::dispatch;
use crate::metadata::api::service::OperationContext;
use crate::routes::json_charset::mark_bare_content_type;
use crate::state::AppState;

pub const GRAPHQL_RESPONSE_CONTENT_TYPE: &str = "application/graphql-response+json";
pub const JSON_CONTENT_TYPE: &str = "application/json";
pub const METADATA_ALLOW_METHODS: &str = "GET, POST";

const MAX_BODY_BYTES: usize = 25_000_000;
const GRAPHQL_MEDIA_TYPE: &str = "application/graphql";
const FORM_MEDIA_TYPE: &str = "application/x-www-form-urlencoded";
const REQUEST_PARAMETERS: [&str; 4] = ["query", "operationName", "variables", "extensions"];
const POST_BODY_INVALID_JSON: &str = "POST body sent invalid JSON.";

impl GraphQlError {
    pub fn from_auth_error(error: &AuthError) -> Self {
        let message = error
            .messages
            .first()
            .cloned()
            .unwrap_or_else(|| "Request failed".to_string());

        if error.is_missing_authentication_token() {
            return Self::unauthenticated(message).with_extensions(json!({
                "subCode": "UNAUTHENTICATED",
                "userFriendlyMessage": AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE,
            }));
        }

        match error.code {
            "UNAUTHENTICATED" => Self::unauthenticated(message)
                .with_extensions(json!({
                    "subCode": "UNAUTHENTICATED",
                    "userFriendlyMessage": {
                        "id": AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE_ID,
                        "message": AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE,
                    },
                }))
                .with_sub_code(error.code),
            "FORBIDDEN_EXCEPTION" | "USER_ALREADY_EXISTS" => {
                Self::forbidden(message).with_sub_code(error.code)
            }
            "USER_NOT_FOUND" | "WORKSPACE_NOT_FOUND" | "USER_WORKSPACE_NOT_FOUND" => {
                Self::unauthenticated(message).with_sub_code(error.code)
            }
            "INVALID_INPUT" | "INVALID_OTP" | "STEP_UP_AUTHENTICATION_REQUIRED" => {
                Self::user_input(message).with_sub_code(error.code)
            }
            "TWO_FACTOR_AUTHENTICATION_VERIFICATION_REQUIRED"
            | "TWO_FACTOR_AUTHENTICATION_PROVISION_REQUIRED" => {
                Self::unauthenticated(message).with_sub_code(error.code)
            }
            _ => Self::internal(message),
        }
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/",
            any(unsupported_method)
                .get(graphql_get_response)
                .post(graphql_endpoint)
                .head(unsupported_method),
        )
        .fallback(unrouted_path)
}

fn query_less_refusal(headers: &HeaderMap) -> Response {
    declare_supported_methods(graphql_json_response(
        StatusCode::OK,
        headers,
        json!({
            "errors": [GraphQlError::new("Must provide query string.", "BAD_REQUEST").to_json()]
        }),
    ))
}

async fn unsupported_method() -> Response {
    declare_supported_methods(graphql_json_response(
        StatusCode::METHOD_NOT_ALLOWED,
        &HeaderMap::new(),
        json!({
            "errors": [GraphQlError::new(
                "GraphQL only supports GET and POST requests.",
                "BAD_REQUEST",
            )
            .to_json()]
        }),
    ))
}

async fn unrouted_path() -> Response {
    (StatusCode::NOT_FOUND, ()).into_response()
}

enum RequestPayload {
    Parsed(GraphqlRequestBody),
    Refusal(Response),
}

fn request_media_type(headers: &HeaderMap) -> String {
    headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase()
}

fn bad_request_frame(message: String, headers: &HeaderMap, declares_methods: bool) -> Response {
    let response = graphql_json_response(
        StatusCode::BAD_REQUEST,
        headers,
        json!({"errors": [GraphQlError::new(message, "BAD_REQUEST").to_json()]}),
    );

    if declares_methods {
        declare_supported_methods(response)
    } else {
        response
    }
}

fn batching_refusal(headers: &HeaderMap) -> Response {
    bad_request_frame("Batching is not supported.".to_string(), headers, true)
}

fn payload_parser_refusal(headers: &HeaderMap) -> Response {
    graphql_json_response(
        StatusCode::BAD_REQUEST,
        headers,
        json!({
            "errors": [{
                "message": POST_BODY_INVALID_JSON,
                "extensions": {
                    "code": "BAD_REQUEST",
                    "originalError": {
                        "name": "SyntaxError",
                        "message": "Unexpected end of JSON input, \"\" is not valid JSON",
                    },
                },
            }],
        }),
    )
}

fn unexpected_parameter_refusal(name: &str, headers: &HeaderMap) -> Response {
    bad_request_frame(
        format!("Unexpected parameter \"{name}\" in the request body."),
        headers,
        false,
    )
}

fn unsupported_media_refusal() -> Response {
    (
        StatusCode::UNSUPPORTED_MEDIA_TYPE,
        axum::body::Body::empty(),
    )
        .into_response()
}

fn body_too_large_refusal(headers: &HeaderMap) -> Response {
    graphql_json_response(
        StatusCode::PAYLOAD_TOO_LARGE,
        headers,
        json!({"errors": [GraphQlError::new(
            "Request body too large",
            "REQUEST_ENTITY_TOO_LARGE",
        )
        .to_json()]}),
    )
}

async fn read_metadata_body(
    body: axum::body::Body,
    headers: &HeaderMap,
) -> Result<axum::body::Bytes, Box<Response>> {
    axum::body::to_bytes(body, MAX_BODY_BYTES)
        .await
        .map_err(|_| Box::new(body_too_large_refusal(headers)))
}

fn parameter_type_refusal(body: &GraphqlRequestBody) -> Option<(&'static str, &'static str)> {
    for (name, value) in [
        ("variables", body.variables.as_ref()),
        ("extensions", body.extensions.as_ref()),
    ] {
        if let Some(word) = value.and_then(unaccepted_type_word) {
            return Some((name, word));
        }
    }

    None
}

fn unaccepted_type_word(value: &Value) -> Option<&'static str> {
    match value {
        Value::Null | Value::Object(_) => None,
        Value::Bool(_) => Some("boolean"),
        Value::Number(_) => Some("number"),
        Value::String(_) => Some("string"),
        Value::Array(_) => Some("array"),
    }
}

fn form_field(raw: &str) -> String {
    percent_encoding::percent_decode_str(&raw.replace('+', " "))
        .decode_utf8_lossy()
        .into_owned()
}

fn form_payload(bytes: &[u8], headers: &HeaderMap) -> RequestPayload {
    let text = String::from_utf8_lossy(bytes);
    let mut body = GraphqlRequestBody {
        query: None,
        operation_name: None,
        variables: None,
        extensions: None,
    };
    let mut fields: Vec<(String, Vec<String>, bool)> = Vec::new();

    for pair in text.split('&').filter(|pair| !pair.is_empty()) {
        let (raw_name, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
        let decoded = form_field(raw_name);
        let bracketed = decoded.ends_with("[]");
        let name = decoded.strip_suffix("[]").unwrap_or(&decoded).to_string();

        if !REQUEST_PARAMETERS.contains(&name.as_str()) {
            return RequestPayload::Refusal(unexpected_parameter_refusal(&name, headers));
        }

        let value = form_field(raw_value);
        match fields.iter_mut().find(|(seen, _, _)| *seen == name) {
            Some((_, values, repeated)) => {
                *repeated = true;
                values.push(value);
            }
            None => fields.push((name, vec![value], bracketed)),
        }
    }

    for (name, values, repeated) in fields {
        let value = if repeated {
            Value::Array(values.into_iter().map(Value::String).collect())
        } else {
            Value::String(values.into_iter().next().unwrap_or_default())
        };

        match name.as_str() {
            "query" if !matches!(value, Value::String(_)) => {
                return query_parameter_refusal(&value, headers)
            }
            "query" => body.query = Some(value.as_str().unwrap_or_default().to_string()),
            "operationName" => {
                body.operation_name = Some(value.as_str().unwrap_or_default().to_string())
            }
            "variables" => body.variables = Some(value),
            "extensions" => body.extensions = Some(value),
            _ => {}
        }
    }

    RequestPayload::Parsed(body)
}

fn query_parameter_refusal(value: &Value, headers: &HeaderMap) -> RequestPayload {
    RequestPayload::Refusal(bad_request_frame(
        format!(
            "Expected \"query\" param to be a string, but given {}.",
            unaccepted_type_word(value).unwrap_or("object")
        ),
        headers,
        true,
    ))
}

fn operation_name_parameter(value: Option<&Value>) -> Option<String> {
    match value {
        None | Some(Value::Null) => None,
        Some(Value::String(name)) => Some(name.clone()),
        Some(other) => Some(other.to_string()),
    }
}

fn json_payload(bytes: &[u8], headers: &HeaderMap) -> RequestPayload {
    let Ok(raw) = serde_json::from_slice::<Value>(bytes) else {
        return RequestPayload::Refusal(payload_parser_refusal(headers));
    };
    let Some(fields) = raw.as_object() else {
        return RequestPayload::Refusal(if raw.is_array() {
            batching_refusal(headers)
        } else {
            payload_parser_refusal(headers)
        });
    };

    if let Some(key) = fields
        .keys()
        .find(|key| !REQUEST_PARAMETERS.contains(&key.as_str()))
    {
        return RequestPayload::Refusal(unexpected_parameter_refusal(key, headers));
    }

    match fields.get("query") {
        None => RequestPayload::Refusal(query_less_refusal(headers)),
        Some(Value::String(_)) | Some(Value::Null) => RequestPayload::Parsed(GraphqlRequestBody {
            query: fields
                .get("query")
                .and_then(Value::as_str)
                .map(str::to_string),
            operation_name: operation_name_parameter(fields.get("operationName")),
            variables: fields.get("variables").cloned(),
            extensions: fields.get("extensions").cloned(),
        }),
        Some(value) => query_parameter_refusal(value, headers),
    }
}

fn request_payload(media_type: &str, bytes: &[u8], headers: &HeaderMap) -> RequestPayload {
    match media_type {
        JSON_CONTENT_TYPE => json_payload(bytes, headers),
        GRAPHQL_MEDIA_TYPE => RequestPayload::Parsed(GraphqlRequestBody {
            query: Some(String::from_utf8_lossy(bytes).to_string()),
            operation_name: None,
            variables: None,
            extensions: None,
        }),
        FORM_MEDIA_TYPE | "" => form_payload(bytes, headers),
        _ => RequestPayload::Refusal(unsupported_media_refusal()),
    }
}

fn framing_gate(body: &GraphqlRequestBody, headers: &HeaderMap) -> Option<Response> {
    if body.query.is_none() {
        return Some(query_less_refusal(headers));
    }

    if let Some((name, word)) = parameter_type_refusal(body) {
        return Some(bad_request_frame(
            format!("Expected \"{name}\" param to be empty or an object, but given {word}."),
            headers,
            true,
        ));
    }

    None
}

async fn graphql_endpoint(State(state): State<AppState>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let media_type = request_media_type(&parts.headers);
    let bytes = match read_metadata_body(body, &parts.headers).await {
        Ok(bytes) => bytes,
        Err(response) => return *response,
    };
    let body = match request_payload(&media_type, &bytes, &parts.headers) {
        RequestPayload::Parsed(body) => body,
        RequestPayload::Refusal(response) => return response,
    };

    if let Some(response) = framing_gate(&body, &parts.headers) {
        return response;
    }

    execute_metadata_request(state, parts, body).await
}

async fn graphql_get_response(
    State(state): State<AppState>,
    Query(parameters): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let Some(query) = parameters.get("query") else {
        return query_less_refusal(&headers);
    };
    let variables = match parameters.get("variables") {
        Some(raw) => match serde_json::from_str(raw) {
            Ok(value) => Some(value),
            Err(_) => {
                return graphql_json_response(
                    StatusCode::OK,
                    &headers,
                    error_payload(&[GraphQlError::validation(
                        "POST body missing, invalid, or not JSON.",
                    )]),
                )
            }
        },
        None => None,
    };
    let (mut parts, _) = Request::builder().uri("/").body(()).unwrap().into_parts();
    parts.headers = headers;
    execute_metadata_request(
        state,
        parts,
        GraphqlRequestBody {
            query: Some(query.clone()),
            operation_name: parameters.get("operationName").cloned(),
            variables,
            extensions: None,
        },
    )
    .await
}

pub(crate) enum IntrospectionOutcome {
    Errors(Vec<Value>),
    Answer(Value),
    None,
}

pub(crate) fn introspection_outcome(
    field: &FieldSelection,
    kind: OperationKind,
    signed: bool,
) -> IntrospectionOutcome {
    let mut errors = if signed {
        selection::introspection_errors_signed(field, kind)
    } else {
        selection::introspection_errors(field, kind)
    };

    if !errors.is_empty() {
        if !signed {
            selection::hide_suggestions(&mut errors);
        }

        return IntrospectionOutcome::Errors(
            errors
                .iter()
                .map(GraphQlError::to_json)
                .collect::<Vec<Value>>(),
        );
    }

    if signed && kind == OperationKind::Query && selection::type_introspection_root(field) {
        return IntrospectionOutcome::Answer(json!({
            "data": {
                field.response_key(): selection::introspection_type_answer(
                    field.argument("name"),
                    &field.selection,
                )
            }
        }));
    }

    if signed && kind == OperationKind::Query && selection::schema_introspection_root(field) {
        return IntrospectionOutcome::Answer(json!({
            "data": {
                field.response_key(): selection::introspection_schema_answer(&field.selection)
            }
        }));
    }

    IntrospectionOutcome::None
}

async fn execute_metadata_request(
    state: AppState,
    mut parts: axum::http::request::Parts,
    body: GraphqlRequestBody,
) -> Response {
    let raw_query = body.query.clone().unwrap_or_default();
    let mut authenticated: Option<AuthContext> = None;
    if has_bearer_token(&parts.headers) {
        match AuthContext::from_request_parts(&mut parts, &state).await {
            Ok(context) => authenticated = Some(context),
            Err(error) => return credential_rejection(&parts.headers, &error),
        }
    }
    let execution_request = match parse_request_lenient(body) {
        Ok(execution_request) => execution_request,
        Err(error) => {
            return graphql_json_response(
                preflight_status(&error),
                &parts.headers,
                error_payload(&[error]),
            )
        }
    };
    let rules = variable_rules(&execution_request);
    let typename_errors = root_typename_field_errors(&execution_request)
        .into_iter()
        .map(|error| error.to_json())
        .collect::<Vec<Value>>();

    if !typename_errors.is_empty() {
        return graphql_json_response(
            StatusCode::OK,
            &parts.headers,
            json!({ "errors": validation_errors_with_variables(typename_errors, &rules) }),
        );
    }

    let root = match select_metadata_root(&execution_request) {
        Ok(root) => root,
        Err(error) => {
            return graphql_json_response(
                preflight_status(&error),
                &parts.headers,
                error_payload(&[error]),
            )
        }
    };
    let type_names = root.type_names;
    let selected = root.root;
    let typename_root = selection::is_root_typename(&selected.field, selected.kind);
    let signed = has_bearer_token(&parts.headers);
    let mut field_errors: Vec<Value> = Vec::new();

    if !typename_root {
        match introspection_outcome(&selected.field, selected.kind, signed) {
            IntrospectionOutcome::Errors(errors) => field_errors = errors,
            IntrospectionOutcome::Answer(body) => {
                return graphql_json_response(StatusCode::OK, &parts.headers, body);
            }
            IntrospectionOutcome::None => {
                if !operation_kind::serves_root(&selected.field.name, selected.kind) {
                    field_errors = vec![unknown_root_rejection(&selected.field, selected.kind)
                        ["errors"][0]
                        .clone()];
                }
            }
        }
    }

    if !field_errors.is_empty() {
        return graphql_json_response(
            StatusCode::OK,
            &parts.headers,
            json!({ "errors": validation_errors_with_variables(field_errors, &rules) }),
        );
    }

    if let VariableRules::Validation(errors) = &rules {
        if !errors.is_empty() {
            return graphql_json_response(
                StatusCode::OK,
                &parts.headers,
                json!({ "errors": error_values(errors) }),
            );
        }
    }

    if typename_root {
        return graphql_json_response(
            StatusCode::OK,
            &parts.headers,
            json!({
                "data": {
                    selected.field.response_key(): selection::root_type_name(selected.kind)
                }
            }),
        );
    }

    if selection::is_validated_root(&selected.field.name) {
        let mut outcome = selection::validate(
            &selected.field,
            selected.kind,
            &raw_query,
            &execution_request.variables,
            &selected.arg_lits,
        );
        if !outcome.errors.is_empty()
            && !outcome.coerce
            && !(rules_reject_variables(&rules)
                && outcome
                    .errors
                    .iter()
                    .all(registry_reports_variable_coercion))
        {
            if !has_bearer_token(&parts.headers) {
                selection::hide_suggestions(&mut outcome.errors);
            }

            return graphql_json_response(
                StatusCode::OK,
                &parts.headers,
                error_payload(&outcome.errors),
            );
        }

        if let Some(rejection) = variable_coercion_rejection(&rules, &parts.headers) {
            return rejection;
        }

        if !outcome.errors.is_empty() {
            return graphql_json_response(
                selection::response_status(outcome.coerce),
                &parts.headers,
                error_payload(&outcome.errors),
            );
        }
    } else if let Some(rejection) = variable_coercion_rejection(&rules, &parts.headers) {
        return rejection;
    }
    if handlers::is_public_metadata_root_field(&selected.field.name) {
        if let Some(rejection) =
            carrier_origin_rejection(&selected.field.name, &parts.headers, &state.config)
        {
            return graphql_json_response(StatusCode::OK, &parts.headers, rejection);
        }
        let payload =
            handlers::dispatch_public(&state, &selected.field, &execution_request.variables).await;
        return graphql_json_response(StatusCode::OK, &parts.headers, payload.to_json());
    }
    let auth = match authenticated {
        Some(context) => context,
        None => match AuthContext::from_request_parts(&mut parts, &state).await {
            Ok(context) => context,
            Err(error) => return credential_rejection(&parts.headers, &error),
        },
    };
    let Some(workspace_id) = auth.workspace_id else {
        return graphql_json_response(
            StatusCode::OK,
            &parts.headers,
            error_payload(&[GraphQlError::forbidden("Could not retrieve workspace ID")
                .with_sub_code("WORKSPACE_NOT_DEFINED")]),
        );
    };
    if selected.kind == OperationKind::Subscription {
        if selected.field.name == "exportRecords" {
            return record_export_subscription_response(
                &state,
                &auth,
                &selected.field,
                &parts.headers,
            )
            .await;
        }
        if selected.field.name == "onAgentChatEvent" {
            return agent_chat_event_response(
                &state,
                &auth,
                workspace_id,
                &selected.field,
                &execution_request.variables,
            )
            .await;
        }
        if selected.field.name != "onEventSubscription" {
            return graphql_json_response(
                StatusCode::OK,
                &parts.headers,
                error_payload(&[GraphQlError::validation(format!(
                    "Cannot subscribe to field \"{}\".",
                    selected.field.name
                ))]),
            );
        }
        return event_subscription_response(
            &state,
            &auth,
            &selected.field,
            &execution_request.variables,
        )
        .await;
    }
    let ctx = OperationContext {
        state: &state,
        workspace_id,
        auth: Some(&auth),
        selection: &selected.field,
        variables: &execution_request.variables,
        is_query: selected.kind == OperationKind::Query,
    };
    let payload = dispatch(&ctx).await;
    let mut body = payload.to_json();

    if !type_names.is_empty() {
        let type_name = json!(selection::root_type_name(selected.kind));

        if let Some(data) = body.get_mut("data").and_then(Value::as_object_mut) {
            for key in type_names {
                data.insert(key, type_name.clone());
            }
        }
    }

    graphql_json_response(StatusCode::OK, &parts.headers, body)
}

fn variable_rules_status(rules: &VariableRules) -> StatusCode {
    match rules {
        VariableRules::Coercion(_) => StatusCode::BAD_REQUEST,
        VariableRules::Valid | VariableRules::Validation(_) => StatusCode::OK,
    }
}

fn preflight_status(error: &GraphQlError) -> StatusCode {
    if error.code == OPERATION_RESOLUTION_FAILURE {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    }
}

fn error_values(errors: &[GraphQlError]) -> Vec<Value> {
    errors
        .iter()
        .map(GraphQlError::to_json)
        .collect::<Vec<Value>>()
}

fn rules_reject_variables(rules: &VariableRules) -> bool {
    matches!(rules, VariableRules::Coercion(errors) if !errors.is_empty())
}

fn registry_reports_variable_coercion(error: &GraphQlError) -> bool {
    const COERCION_PREFIXES: [&str; 5] = [
        "Int cannot represent",
        "Float cannot represent",
        "String cannot represent",
        "Boolean cannot represent",
        "ID cannot represent",
    ];

    COERCION_PREFIXES
        .iter()
        .any(|prefix| error.message.starts_with(prefix))
}

fn variable_coercion_rejection(rules: &VariableRules, headers: &HeaderMap) -> Option<Response> {
    if !rules_reject_variables(rules) {
        return None;
    }

    match rules {
        VariableRules::Coercion(errors) => Some(graphql_json_response(
            variable_rules_status(rules),
            headers,
            json!({ "errors": error_values(errors) }),
        )),
        _ => None,
    }
}

fn validation_errors_with_variables(
    mut field_errors: Vec<Value>,
    rules: &VariableRules,
) -> Vec<Value> {
    if let VariableRules::Validation(variable_errors) = rules {
        field_errors.extend(error_values(variable_errors));
    }

    field_errors
}

fn credential_rejection(headers: &HeaderMap, error: &AuthError) -> Response {
    let mut payload = error_payload(&[GraphQlError::from_auth_error(error)]);
    let credential_less = error.is_missing_authentication_token();

    if credential_less {
        if let Some(object) = payload.as_object_mut() {
            object.insert("data".to_string(), Value::Null);
        }
    }

    let response = graphql_json_response(StatusCode::OK, headers, payload);

    if credential_less {
        response
    } else {
        mark_bare_content_type(response)
    }
}

async fn record_export_subscription_response(
    state: &AppState,
    auth: &AuthContext,
    field: &FieldSelection,
    headers: &HeaderMap,
) -> Response {
    let root_key = field.response_key().to_string();
    let selection = field.selection.clone();
    if selection.is_empty() {
        return graphql_json_response(
            StatusCode::OK,
            headers,
            error_payload(&[GraphQlError::validation(
                "Field \"exportRecords\" must have a selection of subfields.",
            )]),
        );
    }
    if selection.iter().any(|selected| {
        !matches!(
            selected.name.as_str(),
            "id" | "filename" | "progress" | "errorMessage" | "downloadPath"
        )
    }) {
        return graphql_json_response(
            StatusCode::OK,
            headers,
            error_payload(&[GraphQlError::validation(
                "Cannot query field on type RecordExport.",
            )]),
        );
    }
    let input = field.argument("input");
    let subscription =
        match crate::query::record_export::begin_record_export(state, auth, headers, input).await {
            Ok(subscription) => subscription.start(),
            Err(error) => {
                return graphql_json_response(StatusCode::OK, headers, error_payload(&[error]));
            }
        };
    let stream = async_stream::stream! {
        let mut subscription = subscription;
        let initial = crate::query::record_export::RecordExportUpdate {
            id: subscription.id,
            filename: subscription.filename.clone(),
            progress: 0,
            error_message: None,
            download_path: None,
        };
        let initial_payload = record_export_payload(&root_key, &selection, &initial);
        yield Ok::<_, std::convert::Infallible>(
            axum::response::sse::Event::default()
                .event("next")
                .data(initial_payload.to_string()),
        );
        while let Some(update) = subscription.updates.recv().await {
            let done = update.download_path.is_some() || update.error_message.is_some();
            if update.download_path.is_some() {
                subscription.mark_download_ready();
            }
            let payload = record_export_payload(&root_key, &selection, &update);
            yield Ok::<_, std::convert::Infallible>(
                axum::response::sse::Event::default()
                    .event("next")
                    .data(payload.to_string()),
            );
            if done {
                break;
            }
        }
        yield Ok::<_, std::convert::Infallible>(
            axum::response::sse::Event::default().event("complete").data(""),
        );
    };
    Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(1)).text(""))
        .into_response()
}

fn record_export_payload(
    root_key: &str,
    selection: &[FieldSelection],
    update: &crate::query::record_export::RecordExportUpdate,
) -> Value {
    let mut record = serde_json::Map::new();
    for selected in selection {
        let value = match selected.name.as_str() {
            "id" => json!(update.id),
            "filename" => json!(update.filename),
            "progress" => json!(update.progress),
            "errorMessage" => update
                .error_message
                .as_ref()
                .map(|value| Value::String(value.clone()))
                .unwrap_or(Value::Null),
            "downloadPath" => update
                .download_path
                .as_ref()
                .map(|value| Value::String(value.clone()))
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };
        record.insert(selected.response_key().to_string(), value);
    }
    json!({ "data": { root_key: Value::Object(record) } })
}

pub(crate) fn is_metadata_root_field(name: &str) -> bool {
    service::stub_root(name).is_some() || port_metadata_root_field(name)
}

pub(crate) fn port_metadata_root_field(name: &str) -> bool {
    matches!(
        name,
        "emailPasswordResetLink"
            | "resendEmailVerificationToken"
            | "resendWorkspaceInvitation"
            | "signUp"
            | "updatePasswordViaResetToken"
            | "validatePasswordResetToken"
            | "verifyEmailAndGetLoginToken"
            | "createOneObject"
            | "updateOneObject"
            | "updateManyObjects"
            | "deleteOneObject"
            | "createOneField"
            | "updateOneField"
            | "deleteOneField"
            | "createOneIndex"
            | "deleteOneIndex"
            | "validationRules"
            | "validationRulesReadingField"
            | "createValidationRule"
            | "updateValidationRule"
            | "deleteValidationRule"
            | "createWebhook"
            | "updateWebhook"
            | "deleteWebhook"
            | "webhooks"
            | "webhook"
            | "objects"
            | "fields"
            | "getViews"
            | "getView"
            | "getViewFields"
            | "getViewField"
            | "getViewFilters"
            | "getViewFilter"
            | "getViewFilterGroups"
            | "getViewFilterGroup"
            | "getViewSorts"
            | "getViewSort"
            | "getViewGroups"
            | "getViewGroup"
            | "getViewFieldGroups"
            | "getViewFieldGroup"
            | "createView"
            | "updateView"
            | "deleteView"
            | "destroyView"
            | "createManyViewFields"
            | "createViewField"
            | "updateViewField"
            | "deleteViewField"
            | "destroyViewField"
            | "createViewFilter"
            | "updateViewFilter"
            | "deleteViewFilter"
            | "destroyViewFilter"
            | "createViewFilterGroup"
            | "updateViewFilterGroup"
            | "deleteViewFilterGroup"
            | "destroyViewFilterGroup"
            | "createViewSort"
            | "updateViewSort"
            | "deleteViewSort"
            | "destroyViewSort"
            | "createViewGroup"
            | "createManyViewGroups"
            | "updateViewGroup"
            | "updateManyViewGroups"
            | "deleteViewGroup"
            | "destroyViewGroup"
            | "createViewFieldGroup"
            | "createManyViewFieldGroups"
            | "updateViewFieldGroup"
            | "deleteViewFieldGroup"
            | "destroyViewFieldGroup"
            | "commandMenuItems"
            | "getPageLayouts"
            | "getPageLayout"
            | "getPageLayoutTabs"
            | "getPageLayoutTab"
            | "getPageLayoutWidgets"
            | "getPageLayoutWidget"
            | "createPageLayout"
            | "createPageLayoutTab"
            | "createPageLayoutWidget"
            | "updatePageLayout"
            | "updatePageLayoutTab"
            | "updatePageLayoutWidget"
            | "updatePageLayoutWithTabsAndWidgets"
            | "destroyPageLayout"
            | "destroyPageLayoutTab"
            | "destroyPageLayoutWidget"
            | "commandMenuItem"
            | "createCommandMenuItem"
            | "updateCommandMenuItem"
            | "deleteCommandMenuItem"
            | "resetCommandMenuItem"
            | "navigationMenuItems"
            | "navigationMenuItem"
            | "createNavigationMenuItem"
            | "createManyNavigationMenuItems"
            | "updateNavigationMenuItem"
            | "updateManyNavigationMenuItems"
            | "deleteNavigationMenuItem"
            | "deleteManyNavigationMenuItems"
            | "getRoles"
            | "getRole"
            | "accessGroupPropagationProgress"
            | "getPermissionFlags"
            | "createOneRole"
            | "updateOneRole"
            | "deleteOneRole"
            | "updateWorkspaceMemberRole"
            | "upsertObjectPermissions"
            | "upsertFieldPermissions"
            | "upsertPermissionFlags"
            | "upsertRowLevelPermissionRules"
            | "updateWorkspaceMemberSettings"
            | "minimalMetadata"
            | "findManyApplications"
            | "frontComponents"
            | "findManyLogicFunctions"
            | "myConnectedAccounts"
            | "currentUserSessions"
            | "barChartData"
            | "pieChartData"
            | "lineChartData"
            | handlers::CHECK_USER_EXISTS_FIELD
            | handlers::GET_LOGIN_TOKEN_FROM_CREDENTIALS_FIELD
            | handlers::TRACK_ANALYTICS_FIELD
            | "object"
            | "field"
            | "currentUser"
            | "currentWorkspace"
            | handlers::PUBLIC_WORKSPACE_DATA_FIELD
            | handlers::SIGN_IN_FIELD
            | handlers::GET_AUTH_TOKENS_FROM_LOGIN_TOKEN_FIELD
            | "addQueryToEventStream"
            | "removeQueryFromEventStream"
            | "exportRecords"
            | "onEventSubscription"
    )
}

fn unknown_root_rejection(field: &FieldSelection, kind: OperationKind) -> Value {
    let type_name = match kind {
        OperationKind::Query => "Query",
        OperationKind::Mutation => "Mutation",
        OperationKind::Subscription => "Subscription",
    };

    json!({
        "errors": [{
            "message": format!(
                "Cannot query field \"{}\" on type \"{}\".",
                field.name, type_name
            ),
            "locations": [{
                "line": field.line,
                "column": field.column,
            }],
            "extensions": { "code": "GRAPHQL_VALIDATION_FAILED" }
        }]
    })
}

struct EventStreamCleanup {
    registry: EventStreamRegistry,
    workspace_id: uuid::Uuid,
    event_stream_id: String,
}

impl Drop for EventStreamCleanup {
    fn drop(&mut self) {
        self.registry
            .remove(self.workspace_id, &self.event_stream_id);
    }
}

async fn event_subscription_response(
    state: &AppState,
    auth: &AuthContext,
    field: &FieldSelection,
    variables: &Value,
) -> Response {
    let event_stream_id = field
        .argument("eventStreamId")
        .and_then(Value::as_str)
        .or_else(|| variables.get("eventStreamId").and_then(Value::as_str))
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let Some(event_stream_id) = event_stream_id else {
        return graphql_json_response(
            StatusCode::OK,
            &axum::http::HeaderMap::new(),
            error_payload(&[GraphQlError::validation("eventStreamId is required")]),
        );
    };
    let Some(workspace_id) = auth.workspace_id else {
        return graphql_json_response(
            StatusCode::OK,
            &axum::http::HeaderMap::new(),
            error_payload(&[GraphQlError::forbidden("Could not retrieve workspace ID")]),
        );
    };
    let Some(mut receiver) = state
        .event_streams
        .open(workspace_id, event_stream_id.clone(), auth)
    else {
        return graphql_json_response(
            StatusCode::CONFLICT,
            &axum::http::HeaderMap::new(),
            error_payload(&[GraphQlError::new(
                "Event stream already exists",
                "EVENT_STREAM_ALREADY_EXISTS",
            )]),
        );
    };
    let heartbeat_registry = state.event_streams.clone();
    let bus = crate::events::bus::subscribe(state, workspace_id, &event_stream_id).await;
    let cleanup = EventStreamCleanup {
        registry: state.event_streams.clone(),
        workspace_id,
        event_stream_id: event_stream_id.clone(),
    };
    let stream = async_stream::stream! {
        let _cleanup = cleanup;
        let _bus = bus;
        let initial = json!({
            "data": {
                "onEventSubscription": {
                    "eventStreamId": event_stream_id,
                    "objectRecordEventsWithQueryIds": [],
                    "metadataEvents": [],
                    "queueJobEvents": [],
                }
            }
        });
        yield Ok::<Event, Infallible>(Event::default().event("next").data(initial.to_string()));
        let mut interval = tokio::time::interval(EventStreamRegistry::keepalive_interval());
        interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
        interval.tick().await;
        let mut last_ttl_refresh_at = 0_u64;
        loop {
            tokio::select! {
                payload = receiver.recv() => {
                    let Some(payload) = payload else {
                        break;
                    };
                    let data = json!({"data": {"onEventSubscription": payload}});
                    yield Ok::<Event, Infallible>(Event::default().event("next").data(data.to_string()));
                }
                _ = interval.tick() => {
                    if heartbeat_registry
                        .heartbeat(workspace_id, &event_stream_id, &mut last_ttl_refresh_at)
                        .is_none()
                    {
                        yield Ok::<Event, Infallible>(Event::default().event("next").data("{}"));
                    }
                }
            }
        }
    };
    Sse::new(stream).into_response()
}

fn projected_subscription_payload(
    root_key: &str,
    selection: &[FieldSelection],
    node: &Value,
) -> Value {
    json!({ "data": { root_key: service::project(node, selection) } })
}

fn agent_chat_error_response(error: GraphQlError) -> Response {
    let payload = error_payload(&[error]).to_string();
    let stream = async_stream::stream! {
        yield Ok::<Event, Infallible>(Event::default().event("next").data(payload));
    };
    Sse::new(stream).into_response()
}

async fn agent_chat_event_response(
    state: &AppState,
    auth: &AuthContext,
    workspace_id: uuid::Uuid,
    field: &FieldSelection,
    variables: &Value,
) -> Response {
    let ctx = OperationContext {
        state,
        workspace_id,
        auth: Some(auth),
        selection: field,
        variables,
        is_query: false,
    };
    let mut subscription = match crate::ai::subscription::open_stream(&ctx).await {
        Ok(subscription) => subscription,
        Err(error) => return agent_chat_error_response(error),
    };
    let root_key = field.response_key().to_string();
    let selection = field.selection.clone();
    let stream = async_stream::stream! {
        let initial = subscription.initial_frame();
        yield Ok::<Event, Infallible>(
            Event::default()
                .event("next")
                .data(
                    projected_subscription_payload(&root_key, &selection, &initial)
                        .to_string(),
                ),
        );
        loop {
            match subscription.next_frame().await {
                Ok(frame) => {
                    yield Ok::<Event, Infallible>(
                        Event::default().event("next").data(
                            projected_subscription_payload(&root_key, &selection, &frame)
                                .to_string(),
                        ),
                    );
                }
                Err(error) => {
                    yield Ok::<Event, Infallible>(
                        Event::default()
                            .event("next")
                            .data(error_payload(&[error]).to_string()),
                    );
                    break;
                }
            }
        }
    };
    Sse::new(stream).into_response()
}

fn error_payload(errors: &[GraphQlError]) -> Value {
    json!({
        "errors": errors.iter().map(GraphQlError::to_json).collect::<Vec<Value>>()
    })
}

fn carrier_origin_rejection(
    root: &str,
    headers: &HeaderMap,
    config: &nudge_core::Config,
) -> Option<Value> {
    if root != handlers::SIGN_IN_FIELD {
        return None;
    }

    if is_request_allowed_to_receive_session_cookie(headers, config) {
        return None;
    }

    let error = GraphQlError::forbidden(SESSION_COOKIE_ISSUE_FORBIDDEN_MESSAGE)
        .with_sub_code("FORBIDDEN_EXCEPTION")
        .with_user_friendly_message("You do not have permission to perform this action.");

    Some(json!({
        "data": Value::Null,
        "errors": [error.to_json()],
    }))
}

fn graphql_json_response(status: StatusCode, headers: &HeaderMap, payload: Value) -> Response {
    (
        status,
        [(CONTENT_TYPE, negotiated_content_type(headers))],
        Json(payload),
    )
        .into_response()
}

fn declare_supported_methods(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(ALLOW, HeaderValue::from_static(METADATA_ALLOW_METHODS));
    response
}

fn negotiated_content_type(headers: &HeaderMap) -> &'static str {
    let accept = headers
        .get(ACCEPT)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");

    if accept.contains(GRAPHQL_RESPONSE_CONTENT_TYPE) {
        return GRAPHQL_RESPONSE_CONTENT_TYPE;
    }

    JSON_CONTENT_TYPE
}

fn has_bearer_token(headers: &HeaderMap) -> bool {
    headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| parse_bearer_scheme(value).is_some())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::metadata::api::graphql::parse_request;
    use crate::metadata::api::graphql::select_operation;
    use crate::routes::json_charset::BareContentType;

    fn selected_field(query: &str) -> FieldSelection {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parse");
        select_operation(&request).expect("select").field
    }

    #[test]
    fn a_signed_introspection_outcome_answers_the_type_root() {
        let field = selected_field(
            "query T { __type(name: \"WorkflowActionType\") { kind name enumValues { name } } }",
        );

        let IntrospectionOutcome::Answer(body) =
            introspection_outcome(&field, OperationKind::Query, true)
        else {
            panic!("the signed type root answers");
        };

        let Value::Object(data) = &body else {
            panic!("the answer carries data");
        };
        let Value::Object(inner) = &data["data"] else {
            panic!("the answer nests under data");
        };
        let Value::Object(answered) = &inner["__type"] else {
            panic!("the answer nests under __type");
        };
        assert_eq!(answered["kind"], json!("ENUM"));
        assert_eq!(answered["name"], json!("WorkflowActionType"));
        let values = answered["enumValues"].as_array().expect("enum values");
        assert_eq!(values.len(), 23);
        assert_eq!(values[0], json!({"name": "CODE"}));
        assert_eq!(values[22], json!({"name": "WAIT_FOR_EVENT"}));

        let unknown = selected_field("query T { __type(name: \"NotARealTypeZzz\") { kind name } }");
        let IntrospectionOutcome::Answer(miss) =
            introspection_outcome(&unknown, OperationKind::Query, true)
        else {
            panic!("the unknown name still answers");
        };
        assert_eq!(miss["data"]["__type"], Value::Null);
    }

    #[test]
    fn the_introspection_outcome_keeps_the_credential_boundaries() {
        let unsigned =
            selected_field("query T { __type(name: \"WorkflowActionType\") { kind name } }");
        let IntrospectionOutcome::Errors(errors) =
            introspection_outcome(&unsigned, OperationKind::Query, false)
        else {
            panic!("the credential-less refusal stands");
        };
        assert_eq!(errors.len(), 2);
        assert_eq!(
            errors[0]["message"],
            json!("GraphQL introspection has been disabled, but the requested query contained the field \"__type\".")
        );
        assert_eq!(
            errors[1]["message"],
            json!("GraphQL introspection has been disabled, but the requested query contained the field \"kind\".")
        );

        let schema = selected_field("query T { __schema { queryType { name } } }");
        let IntrospectionOutcome::Answer(answer) =
            introspection_outcome(&schema, OperationKind::Query, true)
        else {
            panic!("a signed __schema answers the way the reference does, not with a refusal");
        };
        assert_eq!(
            answer["data"]["__schema"]["queryType"],
            json!({ "name": "Query" })
        );

        let mutation =
            selected_field("mutation M { __type(name: \"WorkflowActionType\") { name } }");
        assert!(matches!(
            introspection_outcome(&mutation, OperationKind::Mutation, true),
            IntrospectionOutcome::None
        ));
    }

    fn rejected_root_message(root: &str, kind: OperationKind) -> String {
        let field = FieldSelection {
            alias: None,
            name: root.to_string(),
            line: 1,
            column: 9,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        };
        let Value::Object(payload) = unknown_root_rejection(&field, kind) else {
            panic!("the gate answers with an object");
        };
        payload["errors"][0]["message"]
            .as_str()
            .expect("the rejection carries a message")
            .to_string()
    }

    #[test]
    fn record_view_and_command_menu_queries_are_authenticated_metadata_roots() {
        for (query, root) in [
            (
                r#"query { getViews { id name key objectMetadataId } }"#,
                "getViews",
            ),
            (
                r#"query { getViewFields { id fieldMetadataId viewId isVisible position size isActive } }"#,
                "getViewFields",
            ),
            (
                r#"query { commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { id label isActive availabilityType engineComponentKey } } } }"#,
                "commandMenuItems",
            ),
            (
                r#"query { validationRules(objectMetadataId: "00000000-0000-4000-8000-000000000001") { id name expression message isActive } }"#,
                "validationRules",
            ),
            (
                r#"query { validationRulesReadingField(fieldMetadataId: "00000000-0000-4000-8000-000000000001") { id } }"#,
                "validationRulesReadingField",
            ),
        ] {
            let request = parse_request(GraphqlRequestBody {
                query: Some(query.to_string()),
                operation_name: None,
                variables: Some(json!({})),
                extensions: None,
            })
            .expect("parsing the record view query");
            let selected = select_operation(&request).expect("selecting the query root");

            assert_eq!(selected.kind, OperationKind::Query);
            assert_eq!(selected.field.name, root);
            assert!(is_metadata_root_field(root));
            assert!(!handlers::is_public_metadata_root_field(root));
        }
    }

    #[test]
    fn roots_the_reference_query_type_does_not_define_stay_rejected() {
        for root in [
            "view",
            "viewField",
            "recordViews",
            "unknownMetadataRoot",
            "views",
            "viewFields",
            "viewFilters",
            "viewSorts",
        ] {
            assert!(!is_metadata_root_field(root), "{root} is not a Query root");
        }
    }

    #[test]
    fn the_field_metadata_aliases_are_not_metadata_roots() {
        for root in [
            "createFieldMetadata",
            "updateFieldMetadata",
            "deleteFieldMetadata",
        ] {
            assert!(
                !is_metadata_root_field(root),
                "{root} is not a reference mutation root"
            );
        }
    }

    #[test]
    fn the_root_gate_names_the_operation_type_the_reference_names() {
        assert_eq!(
            rejected_root_message("views", OperationKind::Query),
            "Cannot query field \"views\" on type \"Query\"."
        );
        assert_eq!(
            rejected_root_message("createFieldMetadata", OperationKind::Mutation),
            "Cannot query field \"createFieldMetadata\" on type \"Mutation\"."
        );
        assert_eq!(
            rejected_root_message("bogusZzz", OperationKind::Query),
            "Cannot query field \"bogusZzz\" on type \"Query\"."
        );
        assert_eq!(
            rejected_root_message("__schema", OperationKind::Mutation),
            "Cannot query field \"__schema\" on type \"Mutation\"."
        );
    }

    #[test]
    fn an_empty_bearer_scheme_leaves_the_metadata_request_credential_less() {
        let mut anonymous = HeaderMap::new();
        anonymous.insert(
            axum::http::header::AUTHORIZATION,
            "Bearer ".parse().unwrap(),
        );
        assert!(!has_bearer_token(&anonymous));

        let mut signed = HeaderMap::new();
        signed.insert(
            axum::http::header::AUTHORIZATION,
            "Bearer token".parse().unwrap(),
        );
        assert!(has_bearer_token(&signed));

        let mut lowercase = HeaderMap::new();
        lowercase.insert(
            axum::http::header::AUTHORIZATION,
            "bearer token".parse().unwrap(),
        );
        assert!(
            has_bearer_token(&lowercase),
            "the upstream extractor matches the scheme case-insensitively"
        );

        let mut basic = HeaderMap::new();
        basic.insert(
            axum::http::header::AUTHORIZATION,
            "Basic dXNlcjpwYXNz".parse().unwrap(),
        );
        assert!(!has_bearer_token(&basic));
    }

    #[test]
    fn every_credential_rejection_marks_the_bare_content_type() {
        let headers = HeaderMap::new();

        for error in [
            AuthError::unauthenticated("Token invalid."),
            AuthError::unauthenticated("Token has expired."),
            AuthError::invalid_jwt_token_type("Token invalid."),
        ] {
            let response = credential_rejection(&headers, &error);

            assert_eq!(
                response.status(),
                StatusCode::OK,
                "the reference answers a rejected metadata credential with a 200 errors envelope"
            );
            assert_eq!(
                response.headers()[CONTENT_TYPE],
                JSON_CONTENT_TYPE,
                "the metadata error writer itself emits the bare subtype"
            );
            assert!(
                response
                    .extensions()
                    .get::<BareContentType>()
                    .is_some(),
                "the charset layer rewrites every bare /metadata answer, so a credential rejection must carry the marker that keeps it bare"
            );
        }
    }

    #[test]
    fn a_credential_less_rejection_keeps_the_bare_content_type_unmarked() {
        let headers = HeaderMap::new();
        let response = credential_rejection(&headers, &AuthError::missing_authentication_token());

        assert_eq!(
            response.status(),
            StatusCode::OK,
            "the reference answers a credential-less metadata call with a 200 errors envelope"
        );
        assert_eq!(
            response.headers()[CONTENT_TYPE],
            JSON_CONTENT_TYPE,
            "the metadata error writer emits the bare subtype for every answer on this plane"
        );
        assert!(
            response
                .extensions()
                .get::<BareContentType>()
                .is_none(),
            "the reference keeps application/json; charset=utf-8 when no credential was presented, \
             so this answer must reach the charset layer unmarked"
        );
    }

    #[test]
    fn the_credential_less_metadata_error_matches_the_reference_guard_payload() {
        let error =
            GraphQlError::from_auth_error(&AuthError::missing_authentication_token()).to_json();

        assert_eq!(
            error,
            json!({
                "message": "Missing authentication token",
                "extensions": {
                    "subCode": "UNAUTHENTICATED",
                    "userFriendlyMessage": "You must be authenticated to perform this action.",
                    "code": "UNAUTHENTICATED",
                },
            })
        );
    }

    #[test]
    fn a_rejected_bearer_token_keeps_the_descriptor_shaped_friendly_message() {
        let error =
            GraphQlError::from_auth_error(&AuthError::unauthenticated("Token invalid.")).to_json();

        assert_eq!(error["message"], json!("Token invalid."));
        assert_eq!(error["extensions"]["code"], json!("UNAUTHENTICATED"));
        assert_eq!(error["extensions"]["subCode"], json!("UNAUTHENTICATED"));
        assert_eq!(
            error["extensions"]["userFriendlyMessage"],
            json!({
                "id": "z+7x/s",
                "message": "You must be authenticated to perform this action.",
            })
        );
    }

    #[test]
    fn an_unverifiable_jwt_shape_carries_the_reference_error_occurred_descriptor() {
        let error =
            GraphQlError::from_auth_error(&AuthError::invalid_jwt_token_type("Token invalid."))
                .to_json();

        assert_eq!(error["message"], json!("Token invalid."));
        assert_eq!(error["extensions"]["code"], json!("UNAUTHENTICATED"));
        assert_eq!(error["extensions"]["subCode"], json!("UNAUTHENTICATED"));
        assert_eq!(
            error["extensions"]["userFriendlyMessage"],
            json!({
                "id": "z+7x/s",
                "message": "You must be authenticated to perform this action.",
            })
        );
    }

    #[test]
    fn the_two_factor_stages_render_as_an_authentication_refusal_not_an_internal_error() {
        for code in [
            "TWO_FACTOR_AUTHENTICATION_VERIFICATION_REQUIRED",
            "TWO_FACTOR_AUTHENTICATION_PROVISION_REQUIRED",
        ] {
            let error = GraphQlError::from_auth_error(&AuthError::new(401, code, code)).to_json();

            assert_eq!(
                error["extensions"]["code"],
                json!("UNAUTHENTICATED"),
                "{code} is raised with status 401 by the auth layer, so the metadata plane may not \
                 report it as INTERNAL_SERVER_ERROR: {:?}",
                error["extensions"]
            );
            assert_eq!(
                error["extensions"]["subCode"],
                json!(code),
                "the two-factor stage stays identifiable through its own subCode"
            );
        }
    }

    #[test]
    fn sign_in_mutations_route_to_the_public_dispatch_without_an_access_token() {
        for (query, root) in [
            (
                r#"mutation signIn { signIn(email: "user@example.com", password: "password") { availableWorkspaces { availableWorkspacesForSignIn { id loginToken } } } }"#,
                "signIn",
            ),
            (
                r#"mutation ex { getAuthTokensFromLoginToken(loginToken: "token", origin: "http://localhost:3001") { tokens { accessOrWorkspaceAgnosticToken { token } } } }"#,
                "getAuthTokensFromLoginToken",
            ),
        ] {
            let request = parse_request(GraphqlRequestBody {
                query: Some(query.to_string()),
                operation_name: None,
                variables: Some(json!({})),
                extensions: None,
            })
            .expect("parsing the sign-in mutation");
            let selected = select_operation(&request).expect("selecting the mutation root");

            assert_eq!(selected.kind, OperationKind::Mutation);
            assert_eq!(selected.field.name, root);
            assert!(is_metadata_root_field(root));
            assert!(handlers::is_public_metadata_root_field(root));
        }
    }

    #[test]
    fn the_metadata_sign_in_success_response_carries_the_token_in_the_body_and_no_session_cookie() {
        let response = graphql_json_response(
            StatusCode::OK,
            &HeaderMap::new(),
            json!({
                "data": {
                    "signIn": {
                        "availableWorkspaces": {
                            "availableWorkspacesForSignIn": [
                                { "id": "ws-1", "loginToken": "login-token-value" }
                            ]
                        }
                    }
                }
            }),
        );

        assert!(
            response
                .headers()
                .get(axum::http::header::SET_COOKIE)
                .is_none(),
            "the /metadata carrier returns the token in the body and never a Set-Cookie: {:?}",
            response.headers()
        );
        assert!(
            response.headers().contains_key(CONTENT_TYPE),
            "the success frame is still a JSON GraphQL response: {:?}",
            response.headers()
        );
    }

    #[test]
    fn the_sign_in_carrier_refuses_a_disallowed_origin_with_the_reference_forbidden_frame() {
        let config = origin_gate_config();

        assert_eq!(
            carrier_origin_rejection("signIn", &HeaderMap::new(), &config),
            None,
            "an origin-less sign-in must not be rejected"
        );

        let mut allowed = HeaderMap::new();
        allowed.insert(
            axum::http::header::HOST,
            HeaderValue::from_static("127.0.0.1:3040"),
        );
        allowed.insert(
            axum::http::header::ORIGIN,
            HeaderValue::from_static("http://127.0.0.1:3040"),
        );
        assert_eq!(
            carrier_origin_rejection("signIn", &allowed, &config),
            None,
            "a credentialed Origin that matches the request base origin must not be rejected"
        );

        let mut foreign = HeaderMap::new();
        foreign.insert(
            axum::http::header::ORIGIN,
            HeaderValue::from_static("http://evil.example"),
        );
        assert_eq!(
            carrier_origin_rejection("checkUserExists", &foreign, &config),
            None,
            "only the sign-in carrier is origin-gated"
        );

        let rejection = carrier_origin_rejection("signIn", &foreign, &config)
            .expect("a disallowed Origin must refuse the sign-in carrier");

        assert_eq!(rejection["data"], Value::Null);
        let error = &rejection["errors"][0];
        assert_eq!(
            error["message"],
            json!(SESSION_COOKIE_ISSUE_FORBIDDEN_MESSAGE)
        );
        assert_eq!(error["extensions"]["code"], json!("FORBIDDEN"));
        assert_eq!(error["extensions"]["subCode"], json!("FORBIDDEN_EXCEPTION"));
        assert_eq!(
            error["extensions"]["userFriendlyMessage"],
            json!("You do not have permission to perform this action.")
        );
    }

    fn origin_gate_config() -> nudge_core::Config {
        nudge_core::Config {
            node_env: nudge_core::NodeEnv::Development,
            node_port: 3040,
            server_url: "http://127.0.0.1:3040".to_string(),
            pg_database_url: "postgres://localhost/default".to_string(),
            pg_pool_max_connections: 4,
            redis_url: "redis://127.0.0.1:6380".to_string(),
            redis_cache_prefix: String::new(),
            app_secret: "origin-gate-test-secret".to_string(),
            encryption_key: None,
            fallback_encryption_key: None,
            access_token_expires_in_secs: 1800,
            refresh_token_expires_in_secs: 60 * 24 * 60 * 60,
            login_token_expires_in_secs: 900,
            workspace_agnostic_token_expires_in_secs: 1800,
            refresh_token_reuse_grace_period_secs: 60,
            frontend_url: "http://127.0.0.1:3023".to_string(),
            auth_cookie_same_site: "lax".to_string(),
            auth_cookie_allowed_origins: String::new(),
            session_absolute_lifetime_secs: 180 * 24 * 60 * 60,
            session_idle_timeout_secs: 30 * 24 * 60 * 60,
            is_cloudflare_geolocation_enabled: false,
            workspace_schema_ddl_locked: false,
            search_ilike_fallback_timeout_ms: 2000,
            allow_requests_to_twenty_icons: true,
            file_token_expires_in_secs: 86400,
            storage_local_path: ".local-storage".into(),
            api_rate_limiting_short_ttl_in_ms: 1000,
            api_rate_limiting_short_limit: 100,
            api_rate_limiting_long_ttl_in_ms: 60000,
            api_rate_limiting_long_limit: 100,
            application_api_rate_limiting_ttl_in_ms: 60_000,
            application_api_rate_limiting_limit: 500,
        }
    }

    #[test]
    fn validation_rule_mutations_are_accepted_metadata_roots() {
        for root in [
            "createValidationRule",
            "updateValidationRule",
            "deleteValidationRule",
        ] {
            assert!(is_metadata_root_field(root));
        }
    }

    #[test]
    fn record_export_subscription_keeps_the_upstream_input_and_payload_shape() {
        let request = parse_request(GraphqlRequestBody {
            query: Some(
                "subscription ExportRecords($input: JSON!) { exported: exportRecords(input: $input) { id filename progress errorMessage downloadPath } }".to_string(),
            ),
            operation_name: Some("ExportRecords".to_string()),
            variables: Some(json!({"input":{"objectMetadataId":"object-id","fieldMetadataIds":["field-id"]}})),
            extensions: None,
        })
        .expect("record export subscription request");
        let selected = select_operation(&request).expect("record export subscription root");
        assert_eq!(selected.kind, OperationKind::Subscription);
        assert_eq!(selected.field.name, "exportRecords");
        assert_eq!(selected.field.response_key(), "exported");
        assert_eq!(
            selected.field.argument("input"),
            Some(&json!({"objectMetadataId":"object-id","fieldMetadataIds":["field-id"]}))
        );
        let update = crate::query::record_export::RecordExportUpdate {
            id: uuid::Uuid::nil(),
            filename: "company.csv".to_string(),
            progress: 100,
            error_message: None,
            download_path: Some("/file/record-export/id?token=token".to_string()),
        };
        assert_eq!(
            record_export_payload("exported", &selected.field.selection, &update),
            json!({"data":{"exported":{"id":uuid::Uuid::nil(),"filename":"company.csv","progress":100,"errorMessage":null,"downloadPath":"/file/record-export/id?token=token"}}})
        );
    }

    #[test]
    fn the_roots_that_answered_under_several_kinds_now_answer_one() {
        for (root, kind) in [
            ("addQueryToEventStream", OperationKind::Mutation),
            ("barChartData", OperationKind::Query),
            ("checkUserExists", OperationKind::Query),
            ("createManyViewFields", OperationKind::Mutation),
            ("createOneField", OperationKind::Mutation),
            ("createOneIndex", OperationKind::Mutation),
            ("createOneObject", OperationKind::Mutation),
            ("createPageLayout", OperationKind::Mutation),
            ("createPageLayoutTab", OperationKind::Mutation),
            ("createPageLayoutWidget", OperationKind::Mutation),
            ("createValidationRule", OperationKind::Mutation),
            ("createView", OperationKind::Mutation),
            ("createViewField", OperationKind::Mutation),
            ("createViewFilter", OperationKind::Mutation),
            ("createViewSort", OperationKind::Mutation),
            ("createWebhook", OperationKind::Mutation),
            ("deleteOneField", OperationKind::Mutation),
            ("deleteOneIndex", OperationKind::Mutation),
            ("deleteOneObject", OperationKind::Mutation),
            ("deleteValidationRule", OperationKind::Mutation),
            ("deleteViewField", OperationKind::Mutation),
            ("deleteWebhook", OperationKind::Mutation),
            ("destroyPageLayout", OperationKind::Mutation),
            ("destroyPageLayoutTab", OperationKind::Mutation),
            ("destroyPageLayoutWidget", OperationKind::Mutation),
            ("exportRecords", OperationKind::Subscription),
            ("field", OperationKind::Query),
            ("getAuthTokensFromLoginToken", OperationKind::Mutation),
            ("getLoginTokenFromCredentials", OperationKind::Mutation),
            ("getPageLayout", OperationKind::Query),
            ("getPageLayoutTab", OperationKind::Query),
            ("getPageLayoutTabs", OperationKind::Query),
            ("getPageLayoutWidget", OperationKind::Query),
            ("getPageLayoutWidgets", OperationKind::Query),
            ("getPublicWorkspaceDataByDomain", OperationKind::Query),
            ("getView", OperationKind::Query),
            ("getViewField", OperationKind::Query),
            ("getViewFieldGroup", OperationKind::Query),
            ("getViewFieldGroups", OperationKind::Query),
            ("getViewFields", OperationKind::Query),
            ("getViewFilter", OperationKind::Query),
            ("getViewFilterGroup", OperationKind::Query),
            ("getViewGroup", OperationKind::Query),
            ("getViewSort", OperationKind::Query),
            ("lineChartData", OperationKind::Query),
            ("object", OperationKind::Query),
            ("onEventSubscription", OperationKind::Subscription),
            ("pieChartData", OperationKind::Query),
            ("removeQueryFromEventStream", OperationKind::Mutation),
            ("signIn", OperationKind::Mutation),
            ("trackAnalytics", OperationKind::Mutation),
            ("updateOneField", OperationKind::Mutation),
            ("updateOneObject", OperationKind::Mutation),
            ("updatePageLayout", OperationKind::Mutation),
            ("updatePageLayoutTab", OperationKind::Mutation),
            ("updatePageLayoutWidget", OperationKind::Mutation),
            (
                "updatePageLayoutWithTabsAndWidgets",
                OperationKind::Mutation,
            ),
            ("updateValidationRule", OperationKind::Mutation),
            ("updateView", OperationKind::Mutation),
            ("updateViewField", OperationKind::Mutation),
            ("updateViewFilter", OperationKind::Mutation),
            ("updateViewSort", OperationKind::Mutation),
            ("updateWebhook", OperationKind::Mutation),
            ("validationRules", OperationKind::Query),
            ("validationRulesReadingField", OperationKind::Query),
        ] {
            for other in [
                OperationKind::Query,
                OperationKind::Mutation,
                OperationKind::Subscription,
            ] {
                assert_eq!(
                    operation_kind::serves_root(root, other),
                    other == kind,
                    "{root} must answer {other:?} only"
                );
            }
            assert!(
                is_metadata_root_field(root),
                "{root} stays a metadata root under its own kind"
            );
        }
    }

    #[test]
    fn a_misplaced_root_gets_the_reference_rejection_with_its_location() {
        for (document, root, type_name, column) in [
            (
                "query { createOneObject { id } }",
                "createOneObject",
                "Query",
                9,
            ),
            ("mutation { getView { id } }", "getView", "Mutation", 12),
            (
                "query { onEventSubscription { eventStreamId } }",
                "onEventSubscription",
                "Query",
                9,
            ),
            (
                "mutation { exportRecords { id } }",
                "exportRecords",
                "Mutation",
                12,
            ),
            (
                "subscription { getView { id } }",
                "getView",
                "Subscription",
                16,
            ),
            (
                "subscription { createOneObject { id } }",
                "createOneObject",
                "Subscription",
                16,
            ),
            (
                "query { logicFunctionLogs { __typename } }",
                "logicFunctionLogs",
                "Query",
                9,
            ),
            (
                "query { onAgentChatEvent { __typename } }",
                "onAgentChatEvent",
                "Query",
                9,
            ),
            (
                "query { exportRecords { id } }",
                "exportRecords",
                "Query",
                9,
            ),
            (
                "mutation { eventLogsLive { __typename } }",
                "eventLogsLive",
                "Mutation",
                12,
            ),
            (
                "mutation { logicFunctionLogs { __typename } }",
                "logicFunctionLogs",
                "Mutation",
                12,
            ),
            (
                "mutation { onAgentChatEvent { __typename } }",
                "onAgentChatEvent",
                "Mutation",
                12,
            ),
            (
                "mutation { onEventSubscription { eventStreamId } }",
                "onEventSubscription",
                "Mutation",
                12,
            ),
            (
                "subscription { object { id } }",
                "object",
                "Subscription",
                16,
            ),
            (
                "subscription { getPageLayout { id } }",
                "getPageLayout",
                "Subscription",
                16,
            ),
        ] {
            let request = parse_request(GraphqlRequestBody {
                query: Some(document.to_string()),
                operation_name: None,
                variables: Some(json!({})),
                extensions: None,
            })
            .expect("parsing the document");
            let selected = select_operation(&request).expect("selecting the misplaced root");

            assert_eq!(selected.field.name, root);
            assert_eq!(
                selected.field.column, column,
                "the reference reports column {column} for {document}"
            );
            assert!(!operation_kind::serves_root(root, selected.kind));

            let Value::Object(payload) = unknown_root_rejection(&selected.field, selected.kind)
            else {
                panic!("the gate answers with an object");
            };

            assert_eq!(
                payload["errors"][0]["message"],
                json!(format!(
                    "Cannot query field \"{root}\" on type \"{type_name}\"."
                ))
            );
            assert_eq!(
                payload["errors"][0]["locations"],
                json!([{ "line": 1, "column": column }])
            );
            assert_eq!(
                payload["errors"][0]["extensions"],
                json!({ "code": "GRAPHQL_VALIDATION_FAILED" })
            );
            assert_eq!(
                payload["errors"][0]
                    .as_object()
                    .expect("an error object")
                    .keys()
                    .collect::<Vec<_>>(),
                vec!["message", "locations", "extensions"]
            );
        }
    }

    #[test]
    fn the_five_subscription_roots_answer_no_query_and_no_mutation() {
        for root in operation_kind::SUBSCRIPTION_ROOTS {
            for (prefix, type_name) in [("query", "Query"), ("mutation", "Mutation")] {
                let document = format!("{prefix} {{ {root} {{ __typename }} }}");
                let request = parse_request(GraphqlRequestBody {
                    query: Some(document.clone()),
                    operation_name: None,
                    variables: Some(json!({})),
                    extensions: None,
                })
                .expect("parsing the document");
                let selected =
                    select_operation(&request).expect("selecting the root under the wrong kind");

                assert_eq!(selected.field.name, *root, "{document}");
                assert!(
                    !operation_kind::serves_root(root, selected.kind),
                    "{root} must not answer under {type_name}"
                );

                let Value::Object(payload) = unknown_root_rejection(&selected.field, selected.kind)
                else {
                    panic!("the gate answers with an object");
                };

                assert_eq!(
                    payload["errors"][0]["message"],
                    json!(format!(
                        "Cannot query field \"{root}\" on type \"{type_name}\"."
                    )),
                    "the reference answers this wording for {document}"
                );
                assert_eq!(
                    payload["errors"][0]["locations"],
                    json!([{ "line": 1, "column": selected.field.column }])
                );
                assert_eq!(
                    payload["errors"][0]["extensions"],
                    json!({ "code": "GRAPHQL_VALIDATION_FAILED" })
                );
                assert_eq!(
                    payload["errors"][0]
                        .as_object()
                        .expect("an error object")
                        .keys()
                        .collect::<Vec<_>>(),
                    vec!["message", "locations", "extensions"],
                    "the reference sends exactly these keys in this order for {document}"
                );
            }
        }
    }

    #[test]
    fn event_logs_live_under_query_is_rejected_before_the_measured_suggestion_clause() {
        let document = "query { eventLogsLive { __typename } }";
        let request = parse_request(GraphqlRequestBody {
            query: Some(document.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parsing the document");
        let selected = select_operation(&request).expect("selecting the misplaced root");
        let Value::Object(payload) = unknown_root_rejection(&selected.field, selected.kind) else {
            panic!("the gate answers with an object");
        };

        assert_eq!(
            payload["errors"][0]["message"],
            json!("Cannot query field \"eventLogsLive\" on type \"Query\"."),
            "the reference appends ' Did you mean \"eventLogs\"?' to this one rejection, \
             which is the recorded open row for the suggestion clause"
        );
        assert_eq!(
            payload["errors"][0]["locations"],
            json!([{ "line": 1, "column": 9 }]),
            "the reference reports column 9 for {document}"
        );
    }

    #[test]
    fn a_root_still_answers_under_the_kind_the_reference_declares() {
        for (document, root, kind) in [
            ("query { getView { id } }", "getView", OperationKind::Query),
            (
                "mutation { createOneObject(input: {object: {nameSingular: \"probe\"}}) { id } }",
                "createOneObject",
                OperationKind::Mutation,
            ),
            (
                "mutation { addQueryToEventStream(eventStreamId: \"stream\", query: \"q\", name: \"n\") { eventStreamId } }",
                "addQueryToEventStream",
                OperationKind::Mutation,
            ),
            (
                "subscription { onEventSubscription(eventStreamId: \"stream\") { eventStreamId } }",
                "onEventSubscription",
                OperationKind::Subscription,
            ),
            (
                "mutation { signIn(email: \"user@example.com\", password: \"password\") { __typename } }",
                "signIn",
                OperationKind::Mutation,
            ),
            (
                "query { getPublicWorkspaceDataByDomain(origin: \"http://localhost:3000\") { id } }",
                "getPublicWorkspaceDataByDomain",
                OperationKind::Query,
            ),
            (
                "query { agentChatChannelRoles { id } }",
                "agentChatChannelRoles",
                OperationKind::Query,
            ),
            (
                "subscription { eventLogsLive(table: OBJECT_EVENT) { __typename } }",
                "eventLogsLive",
                OperationKind::Subscription,
            ),
            (
                "subscription { logicFunctionLogs(input: {}) { __typename } }",
                "logicFunctionLogs",
                OperationKind::Subscription,
            ),
            (
                "subscription { onAgentChatEvent(threadKey: \"thread\") { __typename } }",
                "onAgentChatEvent",
                OperationKind::Subscription,
            ),
            (
                "subscription { exportRecords(input: {}) { id } }",
                "exportRecords",
                OperationKind::Subscription,
            ),
        ] {
            let request = parse_request(GraphqlRequestBody {
                query: Some(document.to_string()),
                operation_name: None,
                variables: Some(json!({})),
                extensions: None,
            })
            .expect("parsing the document");
            let selected = select_operation(&request).expect("selecting the root");

            assert_eq!(selected.kind, kind, "{document}");
            assert_eq!(selected.field.name, root, "{document}");
            assert!(
                operation_kind::serves_root(root, selected.kind),
                "{root} must answer {document}"
            );
        }
    }

    #[test]
    fn the_event_logs_live_subscription_contract_matches_the_measured_reference() {
        for (document, expected) in [
            (
                "subscription { eventLogsLive(table: OBJECT_EVENT) { event } }",
                None,
            ),
            (
                "subscription { eventLogsLive(table: OBJECT_EVENT) { id } }",
                Some("Cannot query field \"id\" on type \"EventLogRecord\"."),
            ),
            (
                "subscription { eventLogsLive(table: PEOPLE) { __typename } }",
                Some("Value \"PEOPLE\" does not exist in \"EventLogTable\" enum."),
            ),
        ] {
            let request = parse_request(GraphqlRequestBody {
                query: Some(document.to_string()),
                operation_name: None,
                variables: Some(json!({})),
                extensions: None,
            })
            .expect("parsing the document");
            let selected = select_operation(&request).expect("selecting the subscription root");
            let outcome = selection::validate(
                &selected.field,
                selected.kind,
                document,
                &request.variables,
                &selected.arg_lits,
            );
            let messages = outcome
                .errors
                .iter()
                .map(|error| error.message.clone())
                .collect::<Vec<String>>();

            match expected {
                None => assert!(messages.is_empty(), "{document} answers {messages:?}"),
                Some(message) => assert!(
                    messages.iter().any(|found| found == message),
                    "{document} answers {messages:?}, expected {message:?}"
                ),
            }
        }
    }

    #[test]
    fn only_variable_coercion_changes_the_http_status() {
        let coercion = VariableRules::Coercion(vec![GraphQlError::variable_coercion(
            "Variable \"$n\" of non-null type \"Int!\" must not be null.",
        )]);
        let validation = VariableRules::Validation(vec![GraphQlError::validation(
            "Variable \"$n\" is never used.",
        )]);

        assert_eq!(variable_rules_status(&coercion), StatusCode::BAD_REQUEST);
        assert_eq!(variable_rules_status(&validation), StatusCode::OK);
        assert_eq!(variable_rules_status(&VariableRules::Valid), StatusCode::OK);
    }

    #[test]
    fn a_variable_rejection_carries_no_data_key() {
        let errors = vec![GraphQlError::variable_coercion(
            "Variable \"$n\" of non-null type \"Int!\" must not be null.",
        )];
        let payload = error_payload(&errors);

        assert!(
            payload.get("data").is_none(),
            "the reference answers a coercion rejection without data"
        );
        assert_eq!(
            payload["errors"][0]["extensions"]["http"]["status"],
            json!(400)
        );
        assert_eq!(
            payload["errors"][0]["extensions"]["userFriendlyMessage"],
            json!("An error occurred.")
        );
    }

    #[test]
    fn only_a_coercion_rule_produces_the_bad_request_rejection() {
        let headers = HeaderMap::new();
        let coercion = VariableRules::Coercion(vec![GraphQlError::variable_coercion(
            "Int cannot represent non-integer value: 5",
        )]);
        let rejection = variable_coercion_rejection(&coercion, &headers)
            .expect("a coercion rejection answers the request");

        assert_eq!(rejection.status(), StatusCode::BAD_REQUEST);
        assert!(variable_coercion_rejection(&VariableRules::Valid, &headers).is_none());
        assert!(variable_coercion_rejection(
            &VariableRules::Validation(vec![GraphQlError::validation(
                "Variable \"$n\" is never used.",
            )]),
            &headers,
        )
        .is_none());
        assert!(
            variable_coercion_rejection(&VariableRules::Coercion(Vec::new()), &headers).is_none()
        );
    }

    #[test]
    fn a_field_rejection_keeps_the_variable_errors_behind_it() {
        let field = json!({
            "message": "Cannot query field \"bogusZzz\" on type \"Query\".",
            "extensions": { "code": "GRAPHQL_VALIDATION_FAILED" },
        });
        let validation = VariableRules::Validation(vec![GraphQlError::validation(
            "Variable \"$n\" is never used.",
        )]);
        let merged = validation_errors_with_variables(vec![field.clone()], &validation);

        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0]["message"], field["message"]);
        assert_eq!(
            merged[1]["message"],
            json!("Variable \"$n\" is never used.")
        );
        assert_eq!(
            merged[1]["extensions"]["code"],
            json!("GRAPHQL_VALIDATION_FAILED")
        );

        let coercion = VariableRules::Coercion(vec![GraphQlError::variable_coercion(
            "Int cannot represent non-integer value: \"abc\"",
        )]);
        let stopped = validation_errors_with_variables(vec![field], &coercion);

        assert_eq!(stopped.len(), 1);
        assert_eq!(
            stopped[0]["message"],
            "Cannot query field \"bogusZzz\" on type \"Query\"."
        );
    }

    #[test]
    fn a_scalar_representation_error_belongs_to_the_variable_coercion_class() {
        assert!(registry_reports_variable_coercion(
            &GraphQlError::validation("Int cannot represent non-integer value: {\"a\":1}")
        ));
        assert!(registry_reports_variable_coercion(
            &GraphQlError::validation("String cannot represent a non string value: 5")
        ));
        assert!(registry_reports_variable_coercion(
            &GraphQlError::validation("ID cannot represent value: true")
        ));
        assert!(!registry_reports_variable_coercion(&GraphQlError::validation(
            "Field \"agentRuns\" argument \"agentId\" of type \"UUID!\" is required, but it was not provided."
        )));
        assert!(!registry_reports_variable_coercion(
            &GraphQlError::validation(
                "Unknown argument \"bogusArg\" on field \"Query.agentRuns\"."
            )
        ));
        assert!(!registry_reports_variable_coercion(
            &GraphQlError::validation("Enum \"ViewType\" cannot represent non-string value: 123.")
        ));
    }

    #[test]
    fn a_structural_registry_error_keeps_precedence_over_the_variable_rejection() {
        let rules = VariableRules::Coercion(vec![GraphQlError::variable_coercion(
            "Int cannot represent non-integer value: \"abc\"",
        )]);
        let structural = [GraphQlError::validation(
            "Field \"agentRuns\" argument \"agentId\" of type \"UUID!\" is required, but it was not provided.",
        )];
        let coercion_only = [GraphQlError::validation(
            "Int cannot represent non-integer value: {\"a\":1}",
        )];

        assert!(rules_reject_variables(&rules));
        assert!(!rules_reject_variables(&VariableRules::Valid));
        assert!(!rules_reject_variables(
            &VariableRules::Coercion(Vec::new())
        ));
        assert!(
            !structural.iter().all(registry_reports_variable_coercion),
            "a missing required argument is document validation, so the registry answers it"
        );
        assert!(coercion_only.iter().all(registry_reports_variable_coercion));
    }

    #[tokio::test]
    async fn an_unmatched_metadata_path_answers_404_with_no_body() {
        let response = unrouted_path().await;

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert!(response
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .is_none());
        assert!(axum::body::to_bytes(response.into_body(), 16)
            .await
            .expect("body readable")
            .is_empty());
    }

    #[tokio::test]
    async fn a_non_read_write_method_answers_the_apollo_refusal_with_the_allow_set() {
        let response = unsupported_method().await;

        assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(
            response.headers()[ALLOW],
            METADATA_ALLOW_METHODS,
            "the refusal carries the same allow set as the accepted legs"
        );
        assert_eq!(
            response.headers()[CONTENT_TYPE],
            JSON_CONTENT_TYPE,
            "the charset is added by the response layer, not here"
        );
        let body = axum::body::to_bytes(response.into_body(), 4_096)
            .await
            .expect("readable body");
        assert_eq!(
            serde_json::from_slice::<Value>(&body).expect("json body"),
            json!({
                "errors": [{
                    "message": "GraphQL only supports GET and POST requests.",
                    "extensions": { "code": "BAD_REQUEST" }
                }]
            })
        );
    }

    #[tokio::test]
    async fn an_executed_request_declares_no_supported_methods() {
        let response = graphql_json_response(
            StatusCode::OK,
            &HeaderMap::new(),
            json!({"data": {"__typename": "Query"}}),
        );

        assert!(
            response.headers().get(ALLOW).is_none(),
            "the reference answers a metadata write with the payload alone"
        );
    }

    #[tokio::test]
    async fn a_request_without_a_query_declares_the_supported_methods() {
        let response = query_less_refusal(&HeaderMap::new());

        assert_eq!(
            response.status(),
            StatusCode::OK,
            "leg a query-less frame: the reference answers 200 with the allow set, not a transport error"
        );
        assert_eq!(
            response.headers()[ALLOW],
            METADATA_ALLOW_METHODS,
            "the refusal carries the allow set while the executed leg stays bare of it"
        );
        let body = axum::body::to_bytes(response.into_body(), 4_096)
            .await
            .expect("readable body");

        assert_eq!(
            serde_json::from_slice::<Value>(&body).expect("json body"),
            json!({
                "errors": [{
                    "message": "Must provide query string.",
                    "extensions": { "code": "BAD_REQUEST" }
                }]
            })
        );
    }

    #[test]
    fn an_unresolvable_operation_is_refused_with_the_reference_status_and_frame() {
        let body = |query: &str, operation_name: Option<&str>| GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: operation_name.map(str::to_string),
            variables: None,
            extensions: None,
        };
        let expected_frame = json!({
            "errors": [{
                "message": "Could not determine what operation to execute.",
                "extensions": {"code": OPERATION_RESOLUTION_FAILURE}
            }]
        });
        let unresolvable = [
            (
                "two anonymous operations",
                body("{ __typename } { __typename }", None),
            ),
            (
                "operation name that matches nothing",
                body("query A { __typename }", Some("B")),
            ),
            (
                "operation name given to an anonymous document",
                body("{ __typename }", Some("A")),
            ),
        ];

        for (name, request_body) in unresolvable {
            let request =
                parse_request_lenient(request_body).expect("a document the parser accepts");
            let error = match select_metadata_root(&request) {
                Ok(_) => {
                    panic!("leg {name}: the reference never executes an unresolvable operation")
                }
                Err(error) => error,
            };

            assert_eq!(
                error.message, "Could not determine what operation to execute.",
                "leg {name}: the reference collapses every resolution failure into one message"
            );
            assert_eq!(error.code, OPERATION_RESOLUTION_FAILURE, "leg {name}");
            assert_eq!(
                error.locations, None,
                "leg {name}: the refusal is raised before any document position is known"
            );
            assert_eq!(
                serde_json::to_value(error.to_json()).expect("serialisable error"),
                expected_frame["errors"][0],
                "leg {name}: the frame carries the code and nothing else"
            );
            assert_eq!(
                preflight_status(&error),
                StatusCode::BAD_REQUEST,
                "leg {name}: resolution failures leave the HTTP status at 400, not 200"
            );
        }

        let frame = json!({"errors": [GraphQlError::operation_resolution().to_json()]});
        assert_eq!(
            serde_json::to_string(&frame)
                .expect("serialisable payload")
                .len(),
            126,
            "the reference declares content-length 126 for this frame"
        );

        let resolved = body("query A { __typename }", Some("A"));
        let request = parse_request_lenient(resolved).expect("a resolvable document");
        assert!(
            select_metadata_root(&request).is_ok(),
            "a named operation that exists must still reach execution"
        );

        let started = GraphQlError::validation("Cannot query field \"zz\" on type \"Query\".");
        assert_eq!(
            preflight_status(&started),
            StatusCode::OK,
            "the reference answers an execution-phase validation refusal as 200, so the status rule keys on the code alone"
        );
        let parse = GraphQlError::parse("Syntax Error: Unexpected <EOF>.");
        assert_eq!(
            preflight_status(&parse),
            StatusCode::OK,
            "a document that fails to parse is still an execution-phase answer"
        );
    }

    #[test]
    fn a_non_string_operation_name_is_carried_as_a_name_that_matches_nothing() {
        let headers = HeaderMap::new();
        let parsed = |operation_name: &str| match request_payload(
            JSON_CONTENT_TYPE,
            format!(
                "{{\"query\":\"query A {{ __typename }}\",\"operationName\":{operation_name}}}"
            )
            .as_bytes(),
            &headers,
        ) {
            RequestPayload::Parsed(body) => body.operation_name,
            RequestPayload::Refusal(_) => {
                panic!("leg {operation_name}: the reference lets this parameter reach its document layer")
            }
        };

        assert_eq!(
            parsed("\"B\"").as_deref(),
            Some("B"),
            "leg a string operation name: the reference carries the name it was given"
        );
        assert_eq!(
            parsed("7").as_deref(),
            Some("7"),
            "leg a number operation name: the reference stringifies the word, it does not drop it"
        );
        assert_eq!(
            parsed("true").as_deref(),
            Some("true"),
            "leg a boolean operation name: the reference stringifies the word, it does not drop it"
        );
        assert_eq!(
            parsed("{\"a\":1}").as_deref(),
            Some("{\"a\":1}"),
            "leg an object operation name: the reference stringifies the word, it does not drop it"
        );
        assert_eq!(
            parsed("[\"A\"]").as_deref(),
            Some("[\"A\"]"),
            "leg an array operation name: the reference stringifies the word, it does not drop it"
        );
        assert_eq!(
            parsed("null"),
            None,
            "a null name is the same absence the reference sees"
        );
        assert_eq!(parsed("\"\"").as_deref(), Some(""));

        let unresolvable = [("7", "7"), ("[\"A\"]", "[\"A\"]")];
        for (literal, name) in unresolvable {
            let body = GraphqlRequestBody {
                query: Some("query A { __typename }".to_string()),
                operation_name: Some(name.to_string()),
                variables: None,
                extensions: None,
            };
            let request = parse_request_lenient(body)
                .unwrap_or_else(|_| panic!("leg {literal}: the document still parses"));
            let error = match select_metadata_root(&request) {
                Ok(_) => panic!("leg {literal}: a name no operation carries must not execute"),
                Err(error) => error,
            };

            assert_eq!(error.code, OPERATION_RESOLUTION_FAILURE, "leg {literal}");
            assert_eq!(
                preflight_status(&error),
                StatusCode::BAD_REQUEST,
                "leg {literal}: the reference answers 400 with content-length 126, not the parser frame"
            );
        }

        let absent = match request_payload(
            JSON_CONTENT_TYPE,
            b"{\"query\":\"query A { __typename }\"}",
            &headers,
        ) {
            RequestPayload::Parsed(body) => body.operation_name,
            RequestPayload::Refusal(_) => panic!("the key is optional, so no layer may refuse it"),
        };
        assert_eq!(absent, None);
        let selected = parse_request_lenient(GraphqlRequestBody {
            query: Some("query A { __typename }".to_string()),
            operation_name: absent,
            variables: None,
            extensions: None,
        })
        .expect("a document the parser accepts");
        assert!(
            select_metadata_root(&selected).is_ok(),
            "the single named operation executes when no name was sent"
        );
    }

    #[tokio::test]
    async fn a_metadata_payload_is_refused_by_the_layer_that_reads_it() {
        enum Outcome {
            Document(&'static str),
            Streamed(StatusCode),
            Frame(StatusCode, bool, Value),
        }

        let parameter_frame = |param: &str, word: &str| {
            json!({"errors": [{
                "message": format!(
                    "Expected \"{param}\" param to be empty or an object, but given {word}."
                ),
                "extensions": {"code": "BAD_REQUEST"}
            }]})
        };
        let document_frame = |word: &str| {
            json!({"errors": [{
                "message": format!("Expected \"query\" param to be a string, but given {word}."),
                "extensions": {"code": "BAD_REQUEST"}
            }]})
        };
        let legs = [
            (
                "form body that is not a parameter pair",
                FORM_MEDIA_TYPE,
                b"{}".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    false,
                    json!({"errors": [{
                        "message": "Unexpected parameter \"{}\" in the request body.",
                        "extensions": {"code": "BAD_REQUEST"}
                    }]}),
                ),
            ),
            (
                "body with no declared media type",
                "",
                b"{}".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    false,
                    json!({"errors": [{
                        "message": "Unexpected parameter \"{}\" in the request body.",
                        "extensions": {"code": "BAD_REQUEST"}
                    }]}),
                ),
            ),
            (
                "json object with no document parameter",
                JSON_CONTENT_TYPE,
                b"{}".as_slice(),
                Outcome::Frame(
                    StatusCode::OK,
                    true,
                    json!({"errors": [{
                        "message": "Must provide query string.",
                        "extensions": {"code": "BAD_REQUEST"}
                    }]}),
                ),
            ),
            (
                "json array body",
                JSON_CONTENT_TYPE,
                b"[]".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    json!({"errors": [{
                        "message": "Batching is not supported.",
                        "extensions": {"code": "BAD_REQUEST"}
                    }]}),
                ),
            ),
            (
                "json body that does not parse",
                JSON_CONTENT_TYPE,
                b"".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    false,
                    json!({"errors": [{
                        "message": POST_BODY_INVALID_JSON,
                        "extensions": {
                            "code": "BAD_REQUEST",
                            "originalError": {
                                "name": "SyntaxError",
                                "message": "Unexpected end of JSON input, \"\" is not valid JSON",
                            },
                        },
                    }]}),
                ),
            ),
            (
                "json body with an unknown parameter",
                JSON_CONTENT_TYPE,
                b"{\"query\":\"query{ __typename }\",\"bogus\":1}".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    false,
                    json!({"errors": [{
                        "message": "Unexpected parameter \"bogus\" in the request body.",
                        "extensions": {"code": "BAD_REQUEST"}
                    }]}),
                ),
            ),
            (
                "document parameter that is not a string",
                JSON_CONTENT_TYPE,
                b"{\"query\":123}".as_slice(),
                Outcome::Frame(StatusCode::BAD_REQUEST, true, document_frame("number")),
            ),
            (
                "document parameter that is null",
                JSON_CONTENT_TYPE,
                b"{\"query\":null}".as_slice(),
                Outcome::Frame(
                    StatusCode::OK,
                    true,
                    json!({"errors": [{
                        "message": "Must provide query string.",
                        "extensions": {"code": "BAD_REQUEST"}
                    }]}),
                ),
            ),
            (
                "form document with a string variables value",
                FORM_MEDIA_TYPE,
                b"query=query%7B__typename%7D&variables=%7B%7D".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("variables", "string"),
                ),
            ),
            (
                "form document with an empty variables value",
                FORM_MEDIA_TYPE,
                b"query=query%7B__typename%7D&variables=".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("variables", "string"),
                ),
            ),
            (
                "form document with an empty extensions value",
                FORM_MEDIA_TYPE,
                b"query=query%7B__typename%7D&extensions=".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("extensions", "string"),
                ),
            ),
            (
                "form document with a bracketed variables value",
                FORM_MEDIA_TYPE,
                b"query=query%7B__typename%7D&variables%5B%5D=a".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("variables", "array"),
                ),
            ),
            (
                "form document repeated so the reference sees a list",
                FORM_MEDIA_TYPE,
                b"query=query%7B__typename%7D&query=query%7B__typename%7D".as_slice(),
                Outcome::Frame(StatusCode::BAD_REQUEST, true, document_frame("array")),
            ),
            (
                "body with a number variables value",
                JSON_CONTENT_TYPE,
                b"{\"query\":\"query{ __typename }\",\"variables\":123}".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("variables", "number"),
                ),
            ),
            (
                "body with an array variables value",
                JSON_CONTENT_TYPE,
                b"{\"query\":\"query{ __typename }\",\"variables\":[]}".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("variables", "array"),
                ),
            ),
            (
                "body with a boolean extensions value",
                JSON_CONTENT_TYPE,
                b"{\"query\":\"query{ __typename }\",\"extensions\":true}".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("extensions", "boolean"),
                ),
            ),
            (
                "body with a string extensions value",
                JSON_CONTENT_TYPE,
                b"{\"query\":\"query{ __typename }\",\"extensions\":\"x\"}".as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("extensions", "string"),
                ),
            ),
            (
                "body with an object document value",
                JSON_CONTENT_TYPE,
                b"{\"query\":{\"a\":1}}".as_slice(),
                Outcome::Frame(StatusCode::BAD_REQUEST, true, document_frame("object")),
            ),
            (
                "body with two unusable parameters",
                JSON_CONTENT_TYPE,
                b"{\"query\":\"query{ __typename }\",\"variables\":\"v\",\"extensions\":true}"
                    .as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("variables", "string"),
                ),
            ),
            (
                "body whose extensions key comes first",
                JSON_CONTENT_TYPE,
                b"{\"extensions\":\"e\",\"query\":\"query{ __typename }\",\"variables\":\"v\"}"
                    .as_slice(),
                Outcome::Frame(
                    StatusCode::BAD_REQUEST,
                    true,
                    parameter_frame("variables", "string"),
                ),
            ),
            (
                "body with an array document value",
                JSON_CONTENT_TYPE,
                b"{\"query\":[]}".as_slice(),
                Outcome::Frame(StatusCode::BAD_REQUEST, true, document_frame("array")),
            ),
            (
                "body with a boolean document value",
                JSON_CONTENT_TYPE,
                b"{\"query\":true}".as_slice(),
                Outcome::Frame(StatusCode::BAD_REQUEST, true, document_frame("boolean")),
            ),
            (
                "body with an object variables value",
                JSON_CONTENT_TYPE,
                b"{\"query\":\"query{ __typename }\",\"variables\":{\"a\":1}}".as_slice(),
                Outcome::Document("query{ __typename }"),
            ),
            (
                "body with a null variables value",
                JSON_CONTENT_TYPE,
                b"{\"query\":\"query{ __typename }\",\"variables\":null}".as_slice(),
                Outcome::Document("query{ __typename }"),
            ),
            (
                "media type neither layer parses",
                "text/plain",
                b"{\"query\":\"query{ __typename }\"}".as_slice(),
                Outcome::Streamed(StatusCode::UNSUPPORTED_MEDIA_TYPE),
            ),
            (
                "document that is an empty string",
                JSON_CONTENT_TYPE,
                b"{\"query\":\"\"}".as_slice(),
                Outcome::Document(""),
            ),
            (
                "media type with parameters and mixed case",
                "application/JSON; CHARSET=UTF-8",
                b"{\"query\":\"query{ __typename }\"}".as_slice(),
                Outcome::Document("query{ __typename }"),
            ),
            (
                "form document whose spacing came from a plus sign",
                FORM_MEDIA_TYPE,
                b"query=query+{+__typename+}".as_slice(),
                Outcome::Document("query { __typename }"),
            ),
            (
                "raw document media type",
                GRAPHQL_MEDIA_TYPE,
                b"query { __typename }".as_slice(),
                Outcome::Document("query { __typename }"),
            ),
        ];

        for (name, media, raw, outcome) in legs {
            let mut headers = HeaderMap::new();

            if !media.is_empty() {
                headers.insert(
                    CONTENT_TYPE,
                    HeaderValue::from_str(media).expect("media type header"),
                );
            }

            let media_type = request_media_type(&headers);
            let (refusal, document) = match request_payload(&media_type, raw, &headers) {
                RequestPayload::Parsed(body) => (framing_gate(&body, &headers), body.query.clone()),
                RequestPayload::Refusal(response) => (Some(response), None),
            };

            match outcome {
                Outcome::Document(expected) => {
                    assert!(
                        refusal.is_none(),
                        "leg {name}: the reference hands this payload to its document parser, so no framing layer may refuse it"
                    );
                    assert_eq!(
                        document.as_deref(),
                        Some(expected),
                        "leg {name}: the text reaching the document parser is the decoded body the reference executes"
                    );
                }
                Outcome::Streamed(status) => {
                    let response =
                        refusal.unwrap_or_else(|| panic!("leg {name}: no streamed frame answered"));
                    assert_eq!(response.status(), status, "leg {name}");
                    assert!(
                        response.headers().get(CONTENT_TYPE).is_none(),
                        "leg {name}: the reference streams this refusal without a content type"
                    );
                    assert!(
                        axum::body::to_bytes(response.into_body(), 4_096)
                            .await
                            .expect("readable body")
                            .is_empty(),
                        "leg {name}: the reference gives up the body and the length together"
                    );
                }
                Outcome::Frame(status, declares_methods, expected) => {
                    let response =
                        refusal.unwrap_or_else(|| panic!("leg {name}: no frame answered"));
                    assert_eq!(response.status(), status, "leg {name}");
                    assert_eq!(
                        response.headers().get(ALLOW).is_some(),
                        declares_methods,
                        "leg {name}: only the handler's own refusals declare the supported methods, the body parser answers before it"
                    );
                    let body = axum::body::to_bytes(response.into_body(), 4_096)
                        .await
                        .expect("readable body");

                    assert_eq!(
                        serde_json::from_slice::<Value>(&body).expect("json body"),
                        expected,
                        "leg {name}"
                    );
                }
            }
        }
    }

    #[tokio::test]
    async fn the_metadata_body_limit_reads_up_to_the_reference_wall_and_no_further() {
        assert_eq!(
            MAX_BODY_BYTES, 25_000_000,
            "the reference accepts a body of exactly this length and refuses one byte more"
        );

        let at_wall = vec![b'x'; MAX_BODY_BYTES];
        let over_wall = vec![b'x'; MAX_BODY_BYTES + 1];

        let accepted = read_metadata_body(axum::body::Body::from(at_wall), &HeaderMap::new()).await;
        let refused =
            read_metadata_body(axum::body::Body::from(over_wall), &HeaderMap::new()).await;

        assert_eq!(
            accepted.expect("a body of exactly the wall is read").len(),
            MAX_BODY_BYTES,
            "the wall is inclusive, so the whole document reaches the parser"
        );
        assert_eq!(
            refused
                .expect_err("one byte past the wall is refused")
                .status(),
            StatusCode::PAYLOAD_TOO_LARGE,
            "the reader answers the size refusal, not the handler"
        );
    }

    #[tokio::test]
    async fn the_metadata_body_limit_answers_the_entity_too_large_frame_above_it() {
        let response = body_too_large_refusal(&HeaderMap::new());

        assert_eq!(
            response.status(),
            StatusCode::PAYLOAD_TOO_LARGE,
            "the wall answers a size refusal, not the validation-shaped success"
        );
        assert!(
            response.headers().get(ALLOW).is_none(),
            "the size wall belongs to the reader, so it declares no verbs"
        );
        assert_eq!(response.headers()[CONTENT_TYPE], JSON_CONTENT_TYPE);
        let body = axum::body::to_bytes(response.into_body(), 4_096)
            .await
            .expect("readable body");
        let frame: Value = serde_json::from_slice(&body).expect("json body");

        assert_eq!(
            frame,
            json!({"errors": [{
                "message": "Request body too large",
                "extensions": {"code": "REQUEST_ENTITY_TOO_LARGE"}
            }]}),
            "the size refusal names the code the reference prints"
        );
        assert_eq!(
            serde_json::to_string(&frame)
                .expect("serialisable frame")
                .len(),
            98,
            "the reference answers this frame at 98 bytes"
        );
    }

    #[test]
    fn the_agent_chat_subscription_frames_the_projected_dto_as_a_next_payload() {
        let document = "subscription { onAgentChatEvent(threadId: \"3fa85f64-5717-4562-b3fc-2c963f66afa6\") { event { type } threadId } }";
        let request = parse_request(GraphqlRequestBody {
            query: Some(document.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parsing the document");
        let selected = select_operation(&request).expect("selecting the subscription root");
        let outcome = selection::validate(
            &selected.field,
            selected.kind,
            document,
            &request.variables,
            &selected.arg_lits,
        );
        let frame = json!({
            "event": { "type": "keepalive" },
            "threadId": "3fa85f64-5717-4562-b3fc-2c963f66afa6",
        });
        let payload = projected_subscription_payload(
            selected.field.response_key(),
            &selected.field.selection,
            &frame,
        );

        assert!(
            outcome.errors.is_empty(),
            "{document} answers {:?}",
            outcome
                .errors
                .iter()
                .map(|error| error.message.clone())
                .collect::<Vec<String>>()
        );
        assert_eq!(
            payload["data"]["onAgentChatEvent"]["event"]["type"],
            "keepalive"
        );
        assert_eq!(
            payload["data"]["onAgentChatEvent"]["threadId"],
            "3fa85f64-5717-4562-b3fc-2c963f66afa6"
        );
        assert_eq!(
            payload["data"]["onAgentChatEvent"]
                .as_object()
                .expect("an object frame")
                .len(),
            2,
            "the frame carries only the fields the client selected"
        );
    }
}
