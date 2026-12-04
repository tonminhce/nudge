use std::collections::BTreeMap;
use std::collections::HashMap;
use std::collections::HashSet;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::FromRequestParts;
use axum::extract::Query;
use axum::extract::Request;
use axum::extract::State;
use axum::http::header::ALLOW;
use axum::http::header::CONTENT_TYPE;
use axum::http::HeaderMap;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::any;
use axum::Json;
use axum::Router;
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use uuid::Uuid;

use crate::auth::error::{
    AuthError, AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE,
    AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE_ID,
};
use crate::auth::middleware::AuthContext;
use crate::file::folder::FileFolder;
use crate::file::sign_search_avatars;
use crate::file::FileUrlSigner;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::graphql::parse_request_lenient;
use crate::metadata::api::graphql::select_operation;
use crate::metadata::api::graphql::variable_validation_errors;
use crate::metadata::api::graphql::ExecutionRequest;
use crate::metadata::api::graphql::FieldSelection;
use crate::metadata::api::graphql::GraphqlRequestBody;
use crate::metadata::api::graphql::OperationKind;
use crate::metadata::api::graphql::SelectedOperation;
use crate::metadata::api::selection::union_member_types;
#[cfg(test)]
use crate::metadata::api::service::load_flat_maps;
use crate::metadata::api::service::OperationContext;
use crate::metadata::api::METADATA_ALLOW_METHODS;
use crate::metadata::flat::FieldMetadataType;
use crate::metadata::names::camel_case;
use crate::metadata::names::compute_composite_column_name;
use crate::metadata::names::pascal_case;
use crate::metadata::names::TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER;
use crate::permissions::current_user_workspace_permissions_for_auth;
use crate::permissions::records_permissions_for_auth;
use crate::permissions::user_workspace_permissions_for_auth;
use crate::permissions::ObjectRecordsOperationType;
use crate::query::cursor::encode_cursor_data;
use crate::query::entry::workspace_cache;
use crate::query::order::OrderByDirection;
use crate::query::runner::accessible_record_ids;
use crate::query::runner::aggregate;
use crate::query::runner::aggregate::aggregate_result_name;
use crate::query::runner::aggregate::Aggregate;
use crate::query::runner::aggregate::AggregateOperation;
use crate::query::runner::create_many_with_event_snapshots;
use crate::query::runner::find_duplicates;
use crate::query::runner::find_many;
use crate::query::runner::find_one;
use crate::query::runner::find_one::FindOneArgs;
use crate::query::runner::group_by_with_options;
use crate::query::runner::merge_many;
use crate::query::runner::run_mutation_execution;
use crate::query::runner::run_mutation_one;
use crate::query::runner::run_mutation_one_snapshot_with_outbox;
use crate::query::runner::search;
use crate::query::runner::ActorContext;
use crate::query::runner::CreateArgs;
use crate::query::runner::FilteredMutationKind;
use crate::query::runner::FindManyArgs;
use crate::query::runner::Granularity;
use crate::query::runner::GroupByDefinition;
use crate::query::runner::GroupByOrder;
use crate::query::runner::GroupByOrderTarget;
use crate::query::runner::MergeManyArgs;
use crate::query::runner::NestedRelationSelection;
use crate::query::runner::RunnerSchema;
use crate::query::runner::SearchArgs;
use crate::query::runner::DEFAULT_RECORDS_PER_GROUP_LIMIT;
use crate::state::AppState;

use super::schema::classify_root;
use super::schema::ResolverMethod;
use super::schema::RootClassification;
use super::schema::WorkspaceSchema;

pub const MAX_BODY_BYTES: usize = 1024 * 1024;
const SERIALISED_JSON: &str = "application/json; charset=utf-8";
const TRANSPORT_JSON: &str = "application/json";
const JSON_MEDIA_TYPE: &str = "application/json";
const GRAPHQL_MEDIA_TYPE: &str = "application/graphql";
const FORM_MEDIA_TYPE: &str = "application/x-www-form-urlencoded";
const MUST_PROVIDE_QUERY_STRING: &str = "Must provide query string.";
const ONLY_GET_POST_MESSAGE: &str = "GraphQL only supports GET and POST requests.";

pub fn router() -> Router<AppState> {
    Router::new().route("/", any(graphql_any_endpoint))
}

async fn graphql_any_endpoint(state: State<AppState>, request: Request) -> Response {
    if request.method() == Method::GET {
        return graphql_read_request(state, request).await;
    }
    if request.method() != Method::POST {
        return method_refusal_response();
    }
    graphql_endpoint(state, request).await
}

async fn graphql_read_request(state: State<AppState>, request: Request) -> Response {
    let parameters = match Query::<GraphqlQueryParameters>::try_from_uri(request.uri()) {
        Ok(parameters) => parameters,
        Err(rejection) => return rejection.into_response(),
    };
    graphql_get_endpoint(state, parameters, request).await
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
struct GraphqlQueryParameters {
    #[serde(default)]
    query: Option<String>,
    #[serde(rename = "operationName", default)]
    operation_name: Option<String>,
    #[serde(default)]
    variables: Option<String>,
}

async fn graphql_get_endpoint(
    State(state): State<AppState>,
    Query(parameters): Query<GraphqlQueryParameters>,
    request: Request,
) -> Response {
    let variables = parameters
        .variables
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .ok()
        .flatten()
        .unwrap_or(Value::Null);

    execute_graphql(
        state,
        request,
        GraphqlRequestBody {
            query: parameters.query,
            operation_name: parameters.operation_name,
            variables: Some(variables),
            extensions: None,
        },
        RequestBodyKind::Json,
    )
    .await
}

async fn graphql_endpoint(State(state): State<AppState>, request: Request) -> Response {
    execute_graphql(
        state,
        request,
        GraphqlRequestBody {
            query: None,
            operation_name: None,
            variables: None,
            extensions: None,
        },
        RequestBodyKind::Http,
    )
    .await
}

enum RequestBodyKind {
    Http,
    Json,
}

async fn execute_graphql(
    state: AppState,
    request: Request,
    mut query_parameters: GraphqlRequestBody,
    body_kind: RequestBodyKind,
) -> Response {
    let (mut parts, body) = request.into_parts();
    let auth = match AuthContext::from_request_parts(&mut parts, &state).await {
        Ok(context) => context,
        Err(error) => return transport_refusal_response(&[auth_error(&error)]),
    };

    if auth.agent_id.is_some() {
        return error_response(
            &parts.headers,
            &[
                GraphQlError::forbidden("This token is only accepted by MCP")
                    .with_sub_code("INVALID_AUTH_CONTEXT"),
            ],
        );
    }

    let Some(workspace_id) = auth.workspace_id else {
        return error_response(
            &parts.headers,
            &[GraphQlError::forbidden("Could not retrieve workspace ID")
                .with_sub_code("WORKSPACE_NOT_DEFINED")],
        );
    };

    let body_kind_name = match body_kind {
        RequestBodyKind::Http => "http",
        RequestBodyKind::Json => "json",
    };
    let _ = body_kind_name;
    let content_type = parts
        .headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_lowercase();

    if let RequestBodyKind::Http = body_kind {
        let bytes = match axum::body::to_bytes(body, MAX_BODY_BYTES).await {
            Ok(bytes) => bytes,
            Err(_) => {
                return error_response(
                    &parts.headers,
                    &[GraphQlError::validation(
                        "Request body was too large or could not be read.",
                    )],
                )
            }
        };

        if content_type == GRAPHQL_MEDIA_TYPE {
            query_parameters.query = Some(String::from_utf8_lossy(&bytes).to_string());
        } else if content_type == JSON_MEDIA_TYPE {
            match json_body_parameters(&bytes) {
                JsonBody::Parameters(parameters) => query_parameters = parameters,
                JsonBody::Refusal(refusal) => return *refusal,
                JsonBody::Unusable => {
                    return error_response(
                        &parts.headers,
                        &[GraphQlError::validation(
                            "POST body missing, invalid, or not JSON.",
                        )],
                    )
                }
            }
        } else if content_type == FORM_MEDIA_TYPE || content_type.is_empty() {
            match form_body_parameters(&bytes) {
                Ok(parameters) => query_parameters = parameters,
                Err(refusal) => return *refusal,
            }
        } else {
            return unsupported_media_response();
        }
    }

    // A search string and a body answer differently for an empty document: the reference parses an
    // empty `query` out of a body into its own syntax error, while an empty `query` in a search
    // string never reaches the parser and is refused as a missing document.
    let document_given = match body_kind {
        RequestBodyKind::Json => query_parameters
            .query
            .as_deref()
            .is_some_and(|query| !query.is_empty()),
        RequestBodyKind::Http => query_parameters.query.is_some(),
    };

    if !document_given {
        return query_less_refusal_response();
    }

    if let Some(name) = string_parameter_name(&query_parameters) {
        return form_parameter_type_refusal_response(name);
    }

    let execution_request = match parse_request_lenient(query_parameters) {
        Ok(request) => request,
        Err(error) => return error_response(&parts.headers, &[error]),
    };

    // The reference settles which operation to execute before it validates the selection, and the
    // refusal does not echo the name it was given. A parsed document is required first so a syntax
    // error still answers ahead of the resolution.
    if let (Some(operation_name), Some(document)) = (
        execution_request.operation_name.as_deref(),
        execution_request.document.as_ref(),
    ) {
        if !document
            .operations
            .iter()
            .any(|operation| operation.name.as_deref() == Some(operation_name))
        {
            return operation_resolution_refusal_response();
        }
    }

    let cached = match workspace_cache::cached_workspace(&state, workspace_id).await {
        Ok(cached) => cached,
        Err(error) => return error_response(&parts.headers, &[error]),
    };
    let maps = cached.maps();
    let schema = cached.schema();

    if let Some(document) = execution_request.document.as_ref() {
        let fields = document
            .operations
            .iter()
            .flat_map(|operation| operation.fields.iter())
            .collect::<Vec<_>>();
        let has_core = fields
            .iter()
            .any(|field| classify_root(&field.name, schema) == RootClassification::Core);
        let has_workspace = fields
            .iter()
            .any(|field| classify_root(&field.name, schema) == RootClassification::Workspace);

        if has_core && has_workspace {
            return error_response(
                &parts.headers,
                &[GraphQlError::user_input(
                    "This query cannot be executed as a single request. Please split it into separate queries.",
                )],
            );
        }
    }

    let selected = match select_operation(&execution_request) {
        Ok(selected) => selected,
        Err(error) => return error_response(&parts.headers, &[error]),
    };

    if selected.kind == OperationKind::Subscription {
        return subscription_not_configured_response(&parts.headers);
    }

    let classification = classify_root(&selected.field.name, schema);
    let variable_errors = core_validation_errors(&selected, &execution_request, classification);

    if !variable_errors.is_empty() {
        return error_response_for_key(
            &parts.headers,
            Some(selected.field.response_key()),
            &variable_errors,
        );
    }

    match classification {
        RootClassification::Introspection => {
            let value = introspection_value(&selected.field, schema);
            data_response(&parts.headers, selected.field.response_key(), value)
        }
        RootClassification::Workspace => {
            match execute_workspace(
                &state,
                workspace_id,
                &cached,
                &auth,
                &selected.field,
                &execution_request,
                &parts.headers,
                selected.kind == OperationKind::Query,
            )
            .await
            {
                Ok(value) => data_response(&parts.headers, selected.field.response_key(), value),
                Err(error) => error_response_for_key(
                    &parts.headers,
                    Some(selected.field.response_key()),
                    &[error],
                ),
            }
        }
        RootClassification::Core => {
            if has_workspace_field(&execution_request, schema) {
                return error_response(
                    &parts.headers,
                    &[GraphQlError::user_input(
                        "This query cannot be executed as a single request. Please split it into separate queries.",
                    )],
                );
            }

            match core_operation(
                &state,
                workspace_id,
                schema,
                maps,
                &auth,
                &selected,
                &execution_request.variables,
            )
            .await
            {
                Ok(value) => data_response(&parts.headers, selected.field.response_key(), value),
                Err(error) => error_response_for_key(
                    &parts.headers,
                    Some(selected.field.response_key()),
                    &[error],
                ),
            }
        }
    }
}

fn core_validation_errors(
    selected: &SelectedOperation,
    request: &ExecutionRequest,
    classification: RootClassification,
) -> Vec<GraphQlError> {
    let variable_errors = variable_validation_errors(request);

    if classification == RootClassification::Core && !core_root_field(&selected.field.name) {
        let mut errors = vec![cannot_query_core_field(&selected.field, selected.kind)];

        errors.extend(variable_errors);

        return errors;
    }

    variable_errors
}

fn has_workspace_field(request: &ExecutionRequest, schema: &WorkspaceSchema) -> bool {
    request
        .document
        .as_ref()
        .map(|document| {
            document
                .operations
                .iter()
                .flat_map(|operation| operation.fields.iter())
                .any(|field| classify_root(&field.name, schema) == RootClassification::Workspace)
        })
        .unwrap_or(false)
}

fn auth_error(error: &AuthError) -> GraphQlError {
    if error.code == "UNAUTHENTICATED" || error.is_missing_authentication_token() {
        let message = if error.is_missing_authentication_token() {
            String::from("Authentication required")
        } else {
            error
                .messages
                .first()
                .cloned()
                .unwrap_or_else(|| String::from("Authentication required"))
        };

        return GraphQlError::unauthenticated(message).with_extensions(json!({
            "subCode": "UNAUTHENTICATED",
            "userFriendlyMessage": {
                "id": AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE_ID,
                "message": AUTHENTICATION_REQUIRED_FRIENDLY_MESSAGE,
            }
        }));
    }

    let message = error
        .messages
        .first()
        .cloned()
        .unwrap_or_else(|| "Authentication required".to_string());
    let mut mapped = match error.code {
        "USER_NOT_FOUND" | "WORKSPACE_NOT_FOUND" => GraphQlError::unauthenticated(message),
        "FORBIDDEN_EXCEPTION" | "USER_ALREADY_EXISTS" => GraphQlError::forbidden(message),
        "INVALID_INPUT" => GraphQlError::user_input(message),
        _ => GraphQlError::internal(message),
    };

    mapped = mapped.with_sub_code(error.code);
    mapped
}

fn error_response(headers: &HeaderMap, errors: &[GraphQlError]) -> Response {
    error_response_with(headers, None, errors)
}

fn error_response_for_key(
    headers: &HeaderMap,
    root_key: Option<&str>,
    errors: &[GraphQlError],
) -> Response {
    error_response_with(headers, root_key, errors)
}

fn error_response_with(
    _headers: &HeaderMap,
    root_key: Option<&str>,
    errors: &[GraphQlError],
) -> Response {
    let errors = errors.iter().map(GraphQlError::to_json).collect::<Vec<_>>();
    let request_error = !errors.is_empty()
        && errors.iter().all(|error| {
            matches!(
                error["extensions"]["code"].as_str(),
                Some(crate::metadata::api::errors::GRAPHQL_VALIDATION_FAILED)
                    | Some(crate::metadata::api::errors::GRAPHQL_PARSE_FAILED)
            )
        });
    let content_type = writer_for(root_key, request_error, &errors);
    refusal_response(root_key, request_error, &errors, content_type)
}

/// The authentication refusal is raised by the transport layer that fronts the plane, so the
/// reference gives it the engine writer whatever code the underlying auth failure carries.
fn transport_refusal_response(errors: &[GraphQlError]) -> Response {
    let errors = errors.iter().map(GraphQlError::to_json).collect::<Vec<_>>();
    refusal_response(None, false, &errors, TRANSPORT_JSON)
}

fn refusal_response(
    root_key: Option<&str>,
    request_error: bool,
    errors: &[Value],
    content_type: &'static str,
) -> Response {
    let payload = match root_key {
        Some(key) if !request_error => json!({
            "data": { key: Value::Null },
            "errors": errors,
        }),
        _ => json!({ "errors": errors }),
    };
    (
        StatusCode::OK,
        [(CONTENT_TYPE, content_type)],
        Json(payload),
    )
        .into_response()
}

/// The reference answers the core plane from two writers, and which one answered is part of the
/// contract: a request the framework refused before the engine ran carries
/// `application/json; charset=utf-8` with a declared length, while anything carrying an engine
/// answer — a data key, or an engine-raised user-input code — carries bare `application/json` with
/// chunked transfer. Measured leg by leg, the meta-field `__typename` is the one root the framework
/// answers even when it carries data.
fn writer_for(root_key: Option<&str>, request_error: bool, errors: &[Value]) -> &'static str {
    if matches!(root_key, Some("__typename")) {
        return SERIALISED_JSON;
    }
    if root_key.is_some() && !request_error {
        return TRANSPORT_JSON;
    }
    if errors.iter().any(|error| {
        matches!(
            error["extensions"]["code"].as_str(),
            Some(crate::metadata::api::errors::UNAUTHENTICATED)
                | Some(crate::metadata::api::errors::BAD_USER_INPUT)
        )
    }) {
        return TRANSPORT_JSON;
    }
    SERIALISED_JSON
}

/// The reference refuses a verb neither GraphQL plane serves with the allowance it serves, and a
/// head leg carries the same frame with the body stripped by the transport.
fn method_refusal_response() -> Response {
    (
        StatusCode::METHOD_NOT_ALLOWED,
        [
            (CONTENT_TYPE, SERIALISED_JSON),
            (ALLOW, METADATA_ALLOW_METHODS),
        ],
        Json(json!({
            "errors": [GraphQlError::new(ONLY_GET_POST_MESSAGE, "BAD_REQUEST").to_json()]
        })),
    )
        .into_response()
}

/// A request that reaches the plane without a document is a transport refusal: the frame declares
/// the served verbs and the code is `BAD_REQUEST`, not a GraphQL validation failure.
fn query_less_refusal_response() -> Response {
    (
        StatusCode::OK,
        [
            (CONTENT_TYPE, SERIALISED_JSON),
            (ALLOW, METADATA_ALLOW_METHODS),
        ],
        Json(json!({
            "errors": [GraphQlError::new(MUST_PROVIDE_QUERY_STRING, "BAD_REQUEST").to_json()]
        })),
    )
        .into_response()
}

/// A body media type neither plane parses answers with an empty streamed frame, so the transport
/// gives up the length and no content type is declared.
fn unsupported_media_response() -> Response {
    (StatusCode::UNSUPPORTED_MEDIA_TYPE, Body::empty()).into_response()
}

/// A parameter neither plane reads is refused before the document is parsed, out of a form body and
/// out of a JSON body alike. The name is interpolated raw and the serializer does the only escaping,
/// so a name carrying a quote, a backslash or a control character reaches the wire at the byte count
/// the reference uses. The leg carries no allowance because the handler is never reached.
fn parameter_refusal_response(name: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        [(CONTENT_TYPE, SERIALISED_JSON)],
        Json(json!({
            "errors": [GraphQlError::new(
                format!("Unexpected parameter \"{name}\" in the request body."),
                "BAD_REQUEST",
            )
            .to_json()]
        })),
    )
        .into_response()
}

/// `query` is the document text, so a JSON value of any other type is refused inside the served
/// allowance and names its JavaScript type the way the reference's `typeof` settles it.
fn query_type_refusal_response(js_type: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        [
            (CONTENT_TYPE, SERIALISED_JSON),
            (ALLOW, METADATA_ALLOW_METHODS),
        ],
        Json(json!({
            "errors": [GraphQlError::new(
                format!("Expected \"query\" param to be a string, but given {js_type}."),
                "BAD_REQUEST",
            )
            .to_json()]
        })),
    )
        .into_response()
}

/// A body that yields no parameter at all is refused as an unparsable document, with the parse
/// failure of the empty text the reference re-reads attached as `originalError`. The `code` key is
/// written into the extensions first because the serialiser appends its own and the reference emits
/// the pair in the other order.
fn invalid_json_body_response() -> Response {
    (
        StatusCode::BAD_REQUEST,
        [(CONTENT_TYPE, SERIALISED_JSON)],
        Json(json!({
            "errors": [GraphQlError::new("POST body sent invalid JSON.", "BAD_REQUEST")
                .with_extensions(json!({
                    "code": "BAD_REQUEST",
                    "originalError": {
                        "name": "SyntaxError",
                        "message": "Unexpected end of JSON input, \"\" is not valid JSON",
                    }
                }))
                .to_json()]
        })),
    )
        .into_response()
}

/// An array body is a batch request, which the reference refuses before it looks at an element.
fn batching_refusal_response() -> Response {
    (
        StatusCode::BAD_REQUEST,
        [(CONTENT_TYPE, SERIALISED_JSON)],
        Json(json!({
            "errors": [GraphQlError::new("Batching is not supported.", "BAD_REQUEST").to_json()]
        })),
    )
        .into_response()
}

/// A name that matches no operation is a resolution failure raised before the selection is
/// validated, outside the served allowance and without the name echoed back.
fn operation_resolution_refusal_response() -> Response {
    (
        StatusCode::BAD_REQUEST,
        [(CONTENT_TYPE, SERIALISED_JSON)],
        Json(json!({
            "errors": [GraphQlError::new(
                "Could not determine what operation to execute.",
                "OPERATION_RESOLUTION_FAILURE",
            )
            .to_json()]
        })),
    )
        .into_response()
}

/// `variables` and `extensions` are decoded only out of a JSON body or a search string, so a form
/// value for either is still a string where the reference checks its type.
fn form_parameter_type_refusal_response(name: &str) -> Response {
    (
        StatusCode::BAD_REQUEST,
        [
            (CONTENT_TYPE, SERIALISED_JSON),
            (ALLOW, METADATA_ALLOW_METHODS),
        ],
        Json(json!({
            "errors": [GraphQlError::new(
                format!("Expected \"{name}\" param to be empty or an object, but given string."),
                "BAD_REQUEST",
            )
            .to_json()]
        })),
    )
        .into_response()
}

/// Reads a form body the way the reference does: pairs in request order, the first unrecognised
/// name deciding the refusal and every value kept as the string it decoded to.
fn form_body_parameters(body: &[u8]) -> Result<GraphqlRequestBody, Box<Response>> {
    let text = String::from_utf8_lossy(body);
    let mut parameters = GraphqlRequestBody {
        query: None,
        operation_name: None,
        variables: None,
        extensions: None,
    };

    for pair in text.split('&').filter(|pair| !pair.is_empty()) {
        let (raw_name, raw_value) = pair.split_once('=').unwrap_or((pair, ""));
        let name = form_field_decoded(raw_name);
        let value = form_field_decoded(raw_value);
        match name.as_str() {
            "query" => parameters.query = Some(value),
            "operationName" => parameters.operation_name = Some(value),
            "variables" if !value.is_empty() => parameters.variables = Some(Value::String(value)),
            "extensions" if !value.is_empty() => parameters.extensions = Some(Value::String(value)),
            other => return Err(Box::new(parameter_refusal_response(other))),
        }
    }

    Ok(parameters)
}

fn form_field_decoded(raw: &str) -> String {
    percent_encoding::percent_decode_str(&raw.replace('+', " "))
        .decode_utf8_lossy()
        .into_owned()
}

/// What a JSON body decoded to: a usable parameter map, a refusal the transport answers itself, or a
/// document the plane never sees because the failure belongs to the body parser ahead of it.
enum JsonBody {
    Parameters(GraphqlRequestBody),
    Refusal(Box<Response>),
    Unusable,
}

/// Reads a JSON body the way the reference does: as a parameter map in the order the document lists
/// its keys, so the first unrecognised one decides the refusal, with `query` required to be a string,
/// an array refused as a batch, and no parameter at all refused as an unparsable document.
fn json_body_parameters(body: &[u8]) -> JsonBody {
    if body.is_empty() {
        return JsonBody::Refusal(Box::new(invalid_json_body_response()));
    }

    let fields = match serde_json::from_slice::<Value>(body) {
        Ok(Value::Object(fields)) => fields,
        Ok(Value::Array(entries)) if entries.is_empty() => {
            return JsonBody::Refusal(Box::new(invalid_json_body_response()))
        }
        Ok(Value::Array(_)) => return JsonBody::Refusal(Box::new(batching_refusal_response())),
        Ok(_) | Err(_) => return JsonBody::Unusable,
    };

    if fields.is_empty() {
        return JsonBody::Refusal(Box::new(invalid_json_body_response()));
    }

    let mut parameters = GraphqlRequestBody {
        query: None,
        operation_name: None,
        variables: None,
        extensions: None,
    };

    for (name, value) in &fields {
        match name.as_str() {
            "query" => match value {
                Value::Null => {}
                Value::String(query) => parameters.query = Some(query.clone()),
                other => {
                    return JsonBody::Refusal(Box::new(query_type_refusal_response(js_type_name(
                        other,
                    ))))
                }
            },
            "operationName" => match value {
                Value::Null => {}
                Value::String(operation_name) => {
                    parameters.operation_name = Some(operation_name.clone())
                }
                // Any other value can name no operation, and the reference reaches its resolution
                // refusal with the serialised text rather than with a type complaint.
                other => parameters.operation_name = Some(other.to_string()),
            },
            "variables" => parameters.variables = Some(value.clone()),
            "extensions" => parameters.extensions = Some(value.clone()),
            other => return JsonBody::Refusal(Box::new(parameter_refusal_response(other))),
        }
    }

    JsonBody::Parameters(parameters)
}

/// The JavaScript type name the reference reports for a `query` value, where `null` is an object.
fn js_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null | Value::Object(_) => "object",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
    }
}

/// The reference checks `variables` and `extensions` for object shape after it has settled the
/// document, and a form value reaches that check as the string it is.
fn string_parameter_name(parameters: &GraphqlRequestBody) -> Option<&'static str> {
    if matches!(parameters.variables, Some(Value::String(_))) {
        return Some("variables");
    }
    if matches!(parameters.extensions, Some(Value::String(_))) {
        return Some("extensions");
    }
    None
}

fn subscription_not_configured_response(_headers: &HeaderMap) -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, SERIALISED_JSON)],
        Json(json!({
            "errors": [{
                "message": "Schema is not configured to execute subscription operation.",
                "locations": [{ "line": 1, "column": 1 }],
            }],
        })),
    )
        .into_response()
}

fn runner_graphql_error(error: crate::query::runner::RunnerError) -> GraphQlError {
    let message = error.message().to_string();
    let code = error.code();
    let user_friendly = error.user_friendly_message();

    if matches!(
        code,
        "VALIDATION_RULE_VIOLATION" | "VALIDATION_RULE_EVALUATION_FAILED"
    ) {
        let mut extensions = error.extensions().cloned().unwrap_or_else(|| json!({}));
        if let Some(object) = extensions.as_object_mut() {
            object.insert("subCode".to_string(), json!(code));
            if let Some(user_friendly) = user_friendly {
                object.insert("userFriendlyMessage".to_string(), json!(user_friendly));
            }
        }

        let mut graphql_error = if code == "VALIDATION_RULE_EVALUATION_FAILED" {
            GraphQlError::internal(message)
        } else {
            GraphQlError::user_input(message)
        };
        graphql_error.extensions = Box::new(extensions);
        return graphql_error;
    }

    if code == "RECORD_NOT_FOUND" {
        if let Some(user_friendly) = user_friendly {
            return GraphQlError::not_found(message).with_extensions(json!({
                "subCode": "RECORD_NOT_FOUND",
                "userFriendlyMessage": user_friendly,
            }));
        }
        return record_not_found_graphql_error();
    }

    if code == "RECORD_DOES_NOT_SATISFY_RLS" {
        let mut error = GraphQlError::user_input(message);
        error.extensions = Box::new(json!({
            "userFriendlyMessage": "Record does not satisfy security constraints."
        }));
        return error;
    }

    if matches!(code, "PERMISSION_DENIED" | "RECORD_NOT_EDITABLE") {
        return friendly_graphql_error(
            GraphQlError::forbidden(message),
            code,
            user_friendly.unwrap_or("User does not have permission."),
        );
    }

    if matches!(
        code,
        "BAD_USER_INPUT" | "INVALID_INPUT" | "DUPLICATE_ENTRY_DETECTED"
    ) {
        let mut error = GraphQlError::user_input(message);

        if let Some(user_friendly) = user_friendly {
            error.extensions = Box::new(json!({ "userFriendlyMessage": user_friendly }));
        }

        return error;
    }

    if matches!(
        code,
        "ARGS_CONFLICT"
            | "INVALID_ARGS_FIRST"
            | "INVALID_ARGS_LAST"
            | "INVALID_QUERY_INPUT"
            | "INVALID_ARGS_DATA"
            | "INVALID_ARGS_FILTER"
            | "UPSERT_MULTIPLE_MATCHING_RECORDS_CONFLICT"
            | "INVALID_CURSOR"
            | "TOO_MANY_RECORDS_TO_UPDATE"
            | "BAD_REQUEST"
            | "TOO_COMPLEX_QUERY"
            | "MISSING_TIMEZONE_FOR_DATE_GROUP_BY"
            | "INVALID_TIMEZONE"
            | "UNSUPPORTED_OPERATOR"
            | "UNKNOWN_COLUMN"
            | "UNKNOWN_RELATION"
            | "UNKNOWN_SUB_FIELD"
            | "FIELD_NOT_FOUND"
            | "INVALID_DIRECTION"
            | "LABEL_IDENTIFIER_FIELD_NOT_FOUND"
            | "OBJECT_METADATA_NOT_FOUND"
    ) {
        return friendly_graphql_error(
            GraphQlError::user_input(message),
            code,
            user_friendly.unwrap_or("An error occurred."),
        );
    }

    if code == "UNKNOWN_OBJECT" {
        return friendly_graphql_error(
            GraphQlError::user_input(message),
            code,
            user_friendly.unwrap_or("An error occurred."),
        );
    }

    GraphQlError::internal(message).with_sub_code(code)
}

fn friendly_graphql_error(
    mut error: GraphQlError,
    sub_code: &str,
    user_friendly_message: &str,
) -> GraphQlError {
    if let Some(object) = error.extensions.as_object_mut() {
        object.insert(
            String::from("userFriendlyMessage"),
            Value::String(user_friendly_message.to_string()),
        );
    }

    error.with_sub_code(sub_code)
}

fn record_not_found_graphql_error() -> GraphQlError {
    GraphQlError::not_found("Record not found").with_extensions(json!({
        "subCode": "RECORD_NOT_FOUND",
        "userFriendlyMessage": "This record does not exist or has been deleted.",
    }))
}

fn data_response(_headers: &HeaderMap, key: &str, value: Value) -> Response {
    (
        StatusCode::OK,
        [(CONTENT_TYPE, writer_for(Some(key), false, &[]))],
        Json(json!({ "data": { key: value } })),
    )
        .into_response()
}

const SUPPORTED_LOCALES: &[&str] = &[
    "en",
    "pseudo-en",
    "af-ZA",
    "ar-SA",
    "ca-ES",
    "cs-CZ",
    "da-DK",
    "de-DE",
    "el-GR",
    "es-ES",
    "fa-IR",
    "fi-FI",
    "fr-FR",
    "he-IL",
    "hu-HU",
    "hy-AM",
    "it-IT",
    "ja-JP",
    "ko-KR",
    "nl-NL",
    "no-NO",
    "pl-PL",
    "pt-BR",
    "pt-PT",
    "ro-RO",
    "ru-RU",
    "sr-Cyrl",
    "sr-Latn",
    "sv-SE",
    "tr-TR",
    "uk-UA",
    "uz-UZ",
    "vi-VN",
    "zh-CN",
    "zh-TW",
];

fn normalize_locale(value: Option<&str>) -> String {
    let Some(value) = value else {
        return String::from("en");
    };
    if let Some(locale) = SUPPORTED_LOCALES
        .iter()
        .find(|locale| locale.eq_ignore_ascii_case(value))
    {
        return (*locale).to_string();
    }
    let language = value
        .trim()
        .split('-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    SUPPORTED_LOCALES
        .iter()
        .find(|locale| {
            locale
                .split('-')
                .next()
                .unwrap_or_default()
                .eq_ignore_ascii_case(&language)
        })
        .unwrap_or(&"en")
        .to_string()
}

async fn search_locale(
    pool: &sqlx::PgPool,
    auth: &AuthContext,
    headers: &HeaderMap,
) -> Result<String, GraphQlError> {
    let header_locale = headers
        .get("x-locale")
        .and_then(|value| value.to_str().ok());
    if let Some(user_workspace_id) = auth.user_workspace_id {
        let locale: Option<Option<String>> =
            sqlx::query_scalar("SELECT locale FROM core.\"userWorkspace\" WHERE id = $1")
                .bind(user_workspace_id)
                .fetch_optional(pool)
                .await
                .map_err(|error| GraphQlError::internal(error.to_string()))?;
        if let Some(locale) = locale.flatten() {
            return Ok(normalize_locale(Some(&locale)));
        }
    }
    Ok(normalize_locale(header_locale))
}

async fn search_application_catalogs(
    pool: &sqlx::PgPool,
    workspace_id: Uuid,
    locale: &str,
) -> Result<BTreeMap<Uuid, Value>, GraphQlError> {
    let rows = sqlx::query_as::<_, (Uuid, Value)>(
        "SELECT a.id, t.messages FROM core.application a \
         JOIN core.\"applicationTranslation\" t \
         ON t.\"applicationRegistrationId\" = a.\"applicationRegistrationId\" \
         WHERE a.\"workspaceId\" = $1 AND t.locale = $2 \
         AND a.\"deletedAt\" IS NULL AND t.\"deletedAt\" IS NULL \
         AND a.\"universalIdentifier\"::text <> $3",
    )
    .bind(workspace_id)
    .bind(locale)
    .bind(TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
    .fetch_all(pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(rows.into_iter().collect())
}

#[allow(clippy::too_many_arguments)]
async fn execute_workspace(
    state: &AppState,
    workspace_id: Uuid,
    cached: &workspace_cache::CachedWorkspace,
    auth: &AuthContext,
    field: &FieldSelection,
    request: &ExecutionRequest,
    headers: &HeaderMap,
    is_query: bool,
) -> Result<Value, GraphQlError> {
    let _ = request;
    let schema = cached.schema();
    let permissions = records_permissions_for_auth(state, auth)
        .await
        .map_err(GraphQlError::from)?;
    let runner_schema = Arc::new(
        RunnerSchema::from_blueprint(
            cached.blueprint(),
            permissions,
            false,
            auth.workspace_member_id,
        )
        .with_user_workspace_id(auth.user_workspace_id)
        .with_application_id(
            auth.application
                .as_ref()
                .map(|application| application.application_id),
        )
        .with_application_auth(auth.token_type == crate::auth::jwt_service::TokenType::Application),
    );
    let actor = Some(ActorContext::from_auth(auth));

    if field.name == "search" {
        if !is_query {
            return Err(GraphQlError::user_input(
                "Operation kind does not match the workspace resolver.",
            ));
        }
        let locale = search_locale(&state.core_pool, auth, headers).await?;
        let application_catalogs =
            search_application_catalogs(&state.core_pool, workspace_id, &locale).await?;
        let mut result = search(
            &state.core_pool,
            runner_schema.clone(),
            schema.objects(),
            &parse_search_args(field, locale, application_catalogs)?,
            state.config.search_ilike_fallback_timeout_ms,
            state.config.allow_requests_to_twenty_icons,
        )
        .await
        .map_err(runner_graphql_error)?;
        let signer = FileUrlSigner::new(
            state.jwt.clone(),
            state.config.server_url.clone(),
            state.config.file_token_expires_in_secs,
        );
        sign_search_avatars(&mut result, &signer, workspace_id)
            .await
            .map_err(|error| auth_error(&error))?;
        return Ok(project_search_connection(&result, &field.selection));
    }
    let resolver = schema.resolver(&field.name).ok_or_else(|| {
        GraphQlError::user_input(format!("Unknown workspace field {}", field.name))
    })?;

    if is_query != resolver.method.is_query() {
        return Err(GraphQlError::user_input(
            "Operation kind does not match the workspace resolver.",
        ));
    }

    match resolver.method {
        ResolverMethod::FindMany => {
            find_many_root(state, schema, &runner_schema, field, resolver, workspace_id).await
        }
        ResolverMethod::FindOne => {
            find_one_root(state, schema, &runner_schema, field, resolver, workspace_id).await
        }
        ResolverMethod::FindDuplicates => {
            find_duplicates_root(state, schema, &runner_schema, field, resolver, workspace_id).await
        }
        ResolverMethod::CreateOne => {
            let data = required_object(field, "data")?;
            let upsert = optional_bool_arg(field, "upsert");
            let created = create_many_with_event_snapshots(
                &state.core_pool,
                &runner_schema,
                &resolver.object_name_singular,
                &CreateArgs {
                    records: vec![data],
                    upsert,
                    backfill_position_undefined: true,
                    actor: actor.clone(),
                },
            )
            .await
            .map_err(runner_graphql_error)?;
            let id = *created
                .ids
                .first()
                .ok_or_else(record_not_found_graphql_error)?;
            super::record_events::publish_mutation_snapshots(
                state,
                &runner_schema,
                &resolver.object_name_singular,
                "updated",
                created.updated_snapshots,
                None,
                actor.as_ref(),
            )
            .await;
            super::record_events::publish_created_records(
                state,
                &runner_schema,
                &resolver.object_name_singular,
                created.created_records,
                created.outbox.as_ref(),
                actor.as_ref(),
            )
            .await;

            find_record(
                state,
                schema,
                &runner_schema,
                field,
                resolver,
                workspace_id,
                id,
                false,
            )
            .await
        }
        ResolverMethod::CreateMany => {
            let data = field
                .argument("data")
                .and_then(Value::as_array)
                .cloned()
                .ok_or_else(|| GraphQlError::user_input("CreateMany requires data"))?;
            let records = data
                .into_iter()
                .filter_map(|value| value.as_object().cloned())
                .collect::<Vec<_>>();
            let created = create_many_with_event_snapshots(
                &state.core_pool,
                &runner_schema,
                &resolver.object_name_singular,
                &CreateArgs {
                    records,
                    upsert: optional_bool_arg(field, "upsert"),
                    backfill_position_undefined: true,
                    actor: actor.clone(),
                },
            )
            .await
            .map_err(runner_graphql_error)?;
            super::record_events::publish_mutation_snapshots(
                state,
                &runner_schema,
                &resolver.object_name_singular,
                "updated",
                created.updated_snapshots,
                None,
                actor.as_ref(),
            )
            .await;
            super::record_events::publish_created_records(
                state,
                &runner_schema,
                &resolver.object_name_singular,
                created.created_records,
                created.outbox.as_ref(),
                actor.as_ref(),
            )
            .await;
            let ids = created.ids;
            let filters = ids.iter().map(|id| id_filter(*id)).collect::<Vec<_>>();

            let mut result = find_many(
                &state.core_pool,
                &runner_schema,
                &resolver.object_name_singular,
                &FindManyArgs {
                    filter: Some(Value::Object(single_entry("or", Value::Array(filters)))),
                    selected_field_names: root_record_fields(
                        schema,
                        node_selection(field),
                        resolver,
                    ),
                    ..Default::default()
                },
                false,
                &nested_relations(schema, field, resolver),
            )
            .await
            .map_err(runner_graphql_error)?;
            let order_map = ids
                .iter()
                .enumerate()
                .map(|(index, id)| (id.to_string(), index))
                .collect::<std::collections::HashMap<_, _>>();
            result.records.sort_by_key(|record| {
                record
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|id| order_map.get(id).copied())
                    .unwrap_or(usize::MAX)
            });
            for record in &mut result.records {
                sign_record_file_fields(
                    state,
                    schema,
                    &resolver.object_name_singular,
                    workspace_id,
                    record,
                )
                .await?;
            }
            Ok(Value::Array(result.records))
        }
        ResolverMethod::UpdateOne => {
            mutate_existing_record(
                state,
                schema,
                &runner_schema,
                field,
                resolver,
                workspace_id,
                FilteredMutationKind::Update,
                field.argument("data").cloned(),
                actor.as_ref(),
                false,
            )
            .await
        }
        ResolverMethod::UpdateMany => {
            let filter = field
                .argument("filter")
                .and_then(Value::as_object)
                .cloned()
                .ok_or_else(|| GraphQlError::user_input("UpdateMany requires filter"))?;
            let data = required_object(field, "data")?;
            let execution = run_mutation_execution(
                &state.core_pool,
                &runner_schema,
                &resolver.object_name_singular,
                FilteredMutationKind::Update,
                Some(Value::Object(filter)),
                Some(Value::Object(data)),
                actor.as_ref(),
                false,
                vec![String::from("id")],
            )
            .await
            .map_err(runner_graphql_error)?;
            let snapshots = execution.snapshots;
            let updated_ids = snapshots
                .iter()
                .filter_map(|snapshot| {
                    snapshot
                        .after
                        .as_ref()?
                        .get("id")?
                        .as_str()?
                        .parse::<Uuid>()
                        .ok()
                })
                .collect::<Vec<_>>();
            super::record_events::publish_mutation_snapshots(
                state,
                &runner_schema,
                &resolver.object_name_singular,
                "updated",
                snapshots,
                execution.outbox.as_ref(),
                actor.as_ref(),
            )
            .await;
            if updated_ids.is_empty() {
                return Ok(Value::Array(Vec::new()));
            }
            let filters = updated_ids
                .iter()
                .map(|id| id_filter(*id))
                .collect::<Vec<_>>();

            find_many(
                &state.core_pool,
                &runner_schema,
                &resolver.object_name_singular,
                &FindManyArgs {
                    filter: Some(Value::Object(single_entry("or", Value::Array(filters)))),
                    selected_field_names: root_record_fields(
                        schema,
                        node_selection(field),
                        resolver,
                    ),
                    ..Default::default()
                },
                false,
                &nested_relations(schema, field, resolver),
            )
            .await
            .map(|result| {
                let mut records = result.records;
                let order_map = updated_ids
                    .iter()
                    .enumerate()
                    .map(|(index, id)| (id.to_string(), index))
                    .collect::<std::collections::HashMap<_, _>>();
                records.sort_by_key(|record| {
                    record
                        .get("id")
                        .and_then(Value::as_str)
                        .and_then(|id| order_map.get(id).copied())
                        .unwrap_or(usize::MAX)
                });
                Value::Array(records)
            })
            .map_err(runner_graphql_error)
        }
        ResolverMethod::DeleteOne => {
            let id = required_id(field)?;

            let (snapshot, outbox) = run_mutation_one_snapshot_with_outbox(
                &state.core_pool,
                &runner_schema,
                &resolver.object_name_singular,
                FilteredMutationKind::SoftDelete,
                Some(id_filter_value(id)),
                None,
                actor.as_ref(),
                false,
                Vec::new(),
            )
            .await
            .map_err(runner_graphql_error)?;
            let properties = crate::events::record_mutation_properties(
                &snapshot.before,
                snapshot.after.as_ref(),
            )
            .unwrap_or_else(|| json!({"before": snapshot.before, "after": snapshot.after}));
            let object_model = runner_schema
                .object(&resolver.object_name_singular)
                .map_err(runner_graphql_error)?;
            state.event_streams.publish_record(
                object_model.object.workspace_id,
                object_model.object.id,
                "deleted",
                &resolver.object_name_singular,
                &id.to_string(),
                properties,
                runner_schema.as_ref(),
                actor.as_ref(),
            );
            super::record_events::mark_outbox(state, outbox.as_ref()).await;

            find_record(
                state,
                schema,
                &runner_schema,
                field,
                resolver,
                workspace_id,
                id,
                true,
            )
            .await
        }
        ResolverMethod::DestroyOne => {
            let id = required_id(field)?;
            let before = find_record(
                state,
                schema,
                &runner_schema,
                field,
                resolver,
                workspace_id,
                id,
                true,
            )
            .await?;

            run_mutation_one(
                &state.core_pool,
                &runner_schema,
                &resolver.object_name_singular,
                FilteredMutationKind::Destroy,
                Some(id_filter_value(id)),
                None,
                actor.as_ref(),
                true,
                vec![String::from("id")],
            )
            .await
            .map_err(runner_graphql_error)?;

            Ok(before)
        }
        ResolverMethod::RestoreOne => {
            mutate_existing_record(
                state,
                schema,
                &runner_schema,
                field,
                resolver,
                workspace_id,
                FilteredMutationKind::Restore,
                None,
                actor.as_ref(),
                true,
            )
            .await
        }
        ResolverMethod::DeleteMany => {
            bulk_filtered_root(
                state,
                schema,
                &runner_schema,
                field,
                resolver,
                FilteredMutationKind::SoftDelete,
                actor.as_ref(),
            )
            .await
        }
        ResolverMethod::DestroyMany => {
            bulk_filtered_root(
                state,
                schema,
                &runner_schema,
                field,
                resolver,
                FilteredMutationKind::Destroy,
                actor.as_ref(),
            )
            .await
        }
        ResolverMethod::RestoreMany => {
            bulk_filtered_root(
                state,
                schema,
                &runner_schema,
                field,
                resolver,
                FilteredMutationKind::Restore,
                actor.as_ref(),
            )
            .await
        }
        ResolverMethod::MergeMany => {
            merge_many_root(
                state,
                schema,
                &runner_schema,
                field,
                resolver,
                actor.as_ref(),
                workspace_id,
            )
            .await
        }
        ResolverMethod::GroupBy => {
            group_by_root(state, schema, &runner_schema, field, resolver).await
        }
    }
}

async fn find_many_root(
    state: &AppState,
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    field: &FieldSelection,
    resolver: &super::schema::RootResolver,
    workspace_id: Uuid,
) -> Result<Value, GraphQlError> {
    let record_selection = field
        .selection
        .iter()
        .find(|selection| selection.name == "edges")
        .and_then(|edges| {
            edges
                .selection
                .iter()
                .find(|selection| selection.name == "node")
        })
        .map(|node| node.selection.as_slice())
        .unwrap_or(&[]);
    let requests_connection_aggregate = field
        .selection
        .iter()
        .any(|selection| !PLAIN_CONNECTION_FIELDS.contains(&selection.name.as_str()));
    let connection_aggregates = if requests_connection_aggregate {
        selected_aggregates(
            field,
            &group_by_aggregate_candidates(schema, &resolver.object_name_singular),
            &PLAIN_CONNECTION_FIELDS,
        )
    } else {
        Vec::new()
    };
    validate_connection_arguments(field)?;
    let mut args = FindManyArgs {
        filter: field.argument("filter").cloned(),
        order_by: field.argument("orderBy").cloned(),
        first: optional_usize(field, "first"),
        last: optional_usize(field, "last"),
        after: optional_string_arg(field, "after"),
        before: optional_string_arg(field, "before"),
        offset: field.argument("offset").and_then(Value::as_i64),
        selected_field_names: root_record_fields(schema, record_selection, resolver),
        ..Default::default()
    };

    if args.first.is_none() && args.last.is_none() {
        args.first = Some(crate::query::runner::DEFAULT_PAGE_SIZE);
    }

    let include_total_count = field
        .selection
        .iter()
        .any(|selection| selection.name == "totalCount");
    let mut result = find_many(
        &state.core_pool,
        runner_schema,
        &resolver.object_name_singular,
        &args,
        include_total_count,
        &nested_relations(schema, field, resolver),
    )
    .await
    .map_err(runner_graphql_error)?;
    for record in &mut result.records {
        sign_record_file_fields(
            state,
            schema,
            &resolver.object_name_singular,
            workspace_id,
            record,
        )
        .await?;
    }
    let object_type = pascal_case(&resolver.object_name_singular);
    let edges = result
        .records
        .iter()
        .enumerate()
        .map(|(index, record)| {
            let id = record.get("id").and_then(Value::as_str).unwrap_or_default();
            let cursor = result.cursors.get(id).cloned().unwrap_or_else(|| {
                encode_cursor_data(&Map::from_iter([(
                    String::from("id"),
                    Value::String(id.to_string()),
                )]))
            });

            json!({
                "node": record,
                "cursor": cursor,
                "_index": index,
            })
        })
        .collect::<Vec<_>>();
    let mut connection = json!({
        "edges": edges,
        "pageInfo": {
            "startCursor": result.page_info.start_cursor,
            "endCursor": result.page_info.end_cursor,
            "hasNextPage": result.page_info.has_next_page,
            "hasPreviousPage": result.page_info.has_previous_page,
        },
        "totalCount": result.total_count,
        "__typename": format!("{object_type}Connection"),
    });

    if !connection_aggregates.is_empty() {
        let values = aggregate(
            &state.core_pool,
            runner_schema,
            &resolver.object_name_singular,
            args.filter.as_ref(),
            false,
            &connection_aggregates,
        )
        .await
        .map_err(runner_graphql_error)?;
        if let Some(map) = connection.as_object_mut() {
            for value in values {
                map.insert(value.name, value.value);
            }
        }
    }

    Ok(project_connection(
        &connection,
        &field.selection,
        &object_type,
        &record_type_names(schema),
    ))
}

pub(crate) async fn group_by_root(
    state: &AppState,
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    field: &FieldSelection,
    resolver: &super::schema::RootResolver,
) -> Result<Value, GraphQlError> {
    validate_group_by_arguments(field)?;

    let definitions = parse_group_by_definitions(
        schema,
        runner_schema,
        &resolver.object_name_singular,
        field
            .argument("groupBy")
            .expect("validated groupBy argument"),
    )?;
    let candidates = group_by_aggregate_candidates(schema, &resolver.object_name_singular);
    let mut aggregates = selected_group_by_aggregates(field, &candidates);
    let order_by = parse_group_by_order(
        field.argument("orderBy"),
        &definitions,
        &candidates,
        &mut aggregates,
    )?;
    let mut filter = field
        .argument("filter")
        .filter(|value| !value.is_null())
        .cloned();
    if let Some(view_id) = field.argument("viewId").and_then(Value::as_str) {
        filter = crate::query::runner::merge_group_by_view_filter(
            &state.core_pool,
            runner_schema,
            &resolver.object_name_singular,
            view_id,
            filter,
        )
        .await
        .map_err(runner_graphql_error)?;
    }
    let limit = field
        .argument("limit")
        .and_then(Value::as_i64)
        .filter(|value| *value > 0)
        .map(|value| value as usize);
    let timezone = definitions
        .iter()
        .find_map(|definition| definition.time_zone.as_deref());
    let record_field = group_by_records_root_field(field);
    let node_fields = node_selection(&record_field);
    let include_records = optional_bool_arg(field, "includeRecords")
        || field
            .selection
            .iter()
            .any(|selection| selection.name == "edges" && !selection.selection.is_empty())
        || node_fields
            .iter()
            .any(|selection| selection.name != "__typename");
    let offset_for_records = field
        .argument("offsetForRecords")
        .and_then(Value::as_i64)
        .unwrap_or_default()
        .max(0) as usize;
    let order_by_for_records = field
        .argument("orderByForRecords")
        .filter(|value| !value.is_null());
    let groups = group_by_with_options(
        &state.core_pool,
        runner_schema,
        &resolver.object_name_singular,
        filter.as_ref(),
        false,
        &definitions,
        &aggregates,
        limit,
        timezone,
        &order_by,
        include_records,
        order_by_for_records,
        offset_for_records,
        DEFAULT_RECORDS_PER_GROUP_LIMIT,
    )
    .await
    .map_err(runner_graphql_error)?;
    let group_limit = limit.unwrap_or(crate::query::runner::DEFAULT_NUMBER_OF_GROUPS_LIMIT);
    let selected_record_fields = if include_records {
        root_record_fields(schema, node_selection(&record_field), resolver)
    } else {
        Vec::new()
    };
    let nested = if include_records {
        nested_relations(schema, &record_field, resolver)
    } else {
        Vec::new()
    };
    let object_type = pascal_case(&resolver.object_name_singular);
    let names = record_type_names(schema);
    let mut connections = Vec::with_capacity(groups.len().min(group_limit));

    for group in groups.into_iter().take(group_limit) {
        let mut records = Vec::new();
        if include_records && !group.record_ids.is_empty() {
            let ids = group
                .record_ids
                .iter()
                .map(|id| Value::String(id.to_string()))
                .collect::<Vec<_>>();
            let result = find_many(
                &state.core_pool,
                runner_schema,
                &resolver.object_name_singular,
                &FindManyArgs {
                    filter: Some(json!({"id": {"in": ids}})),
                    order_by: field.argument("orderByForRecords").cloned(),
                    first: Some(DEFAULT_RECORDS_PER_GROUP_LIMIT),
                    selected_field_names: selected_record_fields.clone(),
                    ..Default::default()
                },
                false,
                &nested,
            )
            .await
            .map_err(runner_graphql_error)?;
            records = result
                .records
                .into_iter()
                .map(|record| {
                    let id = record.get("id").and_then(Value::as_str).unwrap_or_default();
                    let cursor = result.cursors.get(id).cloned().unwrap_or_else(|| {
                        encode_cursor_data(&Map::from_iter([(
                            String::from("id"),
                            Value::String(id.to_string()),
                        )]))
                    });
                    json!({"node": record, "cursor": cursor})
                })
                .collect();
        }

        let mut connection = Map::new();
        for (name, value) in group.values {
            connection.insert(name, value);
        }
        connection.insert(String::from("groupByDimensionValues"), group.group_key);
        connection.insert(String::from("edges"), Value::Array(records.clone()));
        connection.insert(
            String::from("pageInfo"),
            json!({
                "startCursor": records.first().and_then(|edge| edge.get("cursor")).cloned().unwrap_or(Value::Null),
                "endCursor": records.last().and_then(|edge| edge.get("cursor")).cloned().unwrap_or(Value::Null),
                "hasNextPage": false,
                "hasPreviousPage": false,
            }),
        );
        connection.insert(
            String::from("__typename"),
            Value::String(format!("{object_type}GroupByConnection")),
        );
        connections.push(project_group_by_connection(
            &Value::Object(connection),
            &field.selection,
            &object_type,
            &names,
        ));
    }

    Ok(Value::Array(connections))
}

fn validate_group_by_arguments(field: &FieldSelection) -> Result<(), GraphQlError> {
    let allowed = [
        "filter",
        "orderBy",
        "orderByForRecords",
        "groupBy",
        "viewId",
        "includeRecords",
        "limit",
        "offsetForRecords",
    ];
    for (name, _) in &field.arguments {
        if !allowed.contains(&name.as_str()) {
            return Err(GraphQlError::user_input(format!(
                "Argument not allowed: {name}"
            )));
        }
    }

    let Some(group_by) = field.argument("groupBy") else {
        return Err(GraphQlError::user_input(
            "Missing required argument: \"groupBy\" must be an array.",
        ));
    };
    if !group_by.is_array() && !group_by.is_object() {
        return Err(GraphQlError::user_input(
            "Missing required argument: \"groupBy\" must be an array.",
        ));
    }
    if field
        .argument("filter")
        .filter(|value| !value.is_null())
        .is_some_and(|value| !value.is_object())
    {
        return Err(GraphQlError::user_input(
            "Invalid argument: \"filter\" must be an object",
        ));
    }
    for argument in ["orderBy", "orderByForRecords"] {
        if let Some(value) = field.argument(argument).filter(|value| !value.is_null()) {
            if !value.is_array() && !value.is_object() {
                let display = if argument == "orderBy" {
                    "orderBy"
                } else {
                    "orderByForRecords"
                };
                return Err(GraphQlError::user_input(format!(
                    "Invalid argument: \"{display}\" must be an array"
                )));
            }
        }
    }
    if field
        .argument("viewId")
        .filter(|value| !value.is_null())
        .is_some_and(|value| !value.is_string())
    {
        return Err(GraphQlError::user_input(
            "Invalid argument: \"viewId\" must be a string",
        ));
    }
    if field
        .argument("includeRecords")
        .filter(|value| !value.is_null())
        .is_some_and(|value| !value.is_boolean())
    {
        return Err(GraphQlError::user_input(
            "Invalid argument: \"includeRecords\" must be a boolean",
        ));
    }
    for argument in ["limit", "offsetForRecords"] {
        if field
            .argument(argument)
            .filter(|value| !value.is_null())
            .is_some_and(|value| !value.is_number())
        {
            return Err(GraphQlError::user_input(format!(
                "Invalid argument: \"{argument}\" must be a number"
            )));
        }
    }

    Ok(())
}

const CONNECTION_ARGUMENT_SHAPES: [(&str, &str); 6] = [
    ("first", "a number"),
    ("last", "a number"),
    ("filter", "an object"),
    ("before", "a string"),
    ("after", "a string"),
    ("offset", "a number"),
];

fn validate_connection_arguments(field: &FieldSelection) -> Result<(), GraphQlError> {
    for (argument, shape) in CONNECTION_ARGUMENT_SHAPES {
        let Some(value) = field.argument(argument).filter(|value| !value.is_null()) else {
            continue;
        };
        let conforms = match argument {
            "first" | "last" | "offset" => value.is_number(),
            "before" | "after" => value.is_string(),
            _ => value.is_object(),
        };
        if !conforms {
            return Err(GraphQlError::user_input(format!(
                "Invalid argument: \"{argument}\" must be {shape}"
            ))
            .with_sub_code("INVALID_QUERY_INPUT")
            .with_user_friendly_message("An error occurred."));
        }
    }

    validate_connection_integer_arguments(field)
}

fn validate_connection_integer_arguments(field: &FieldSelection) -> Result<(), GraphQlError> {
    let first = field.argument("first").filter(|value| !value.is_null());
    let last = field.argument("last").filter(|value| !value.is_null());

    if first.is_some() && last.is_some() {
        return Ok(());
    }

    let offset = field
        .argument("offset")
        .filter(|value| !value.is_null())
        .cloned();

    for (argument, value) in [
        ("first", first.cloned()),
        ("last", last.cloned()),
        ("offset", offset),
    ] {
        let Some(number) = value.as_ref().and_then(Value::as_f64) else {
            continue;
        };
        if number.fract() == 0.0 {
            continue;
        }
        let rendered = if argument == "offset" {
            number
        } else {
            number + 1.0
        };

        return Err(GraphQlError::user_input(format!(
            "invalid input syntax for type bigint: \"{rendered}\""
        ))
        .with_user_friendly_message("Invalid input provided."));
    }

    Ok(())
}

pub(crate) fn parse_group_by_definitions(
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    object_name: &str,
    value: &Value,
) -> Result<Vec<GroupByDefinition>, GraphQlError> {
    let values = if let Some(values) = value.as_array() {
        values.iter().collect::<Vec<_>>()
    } else if value.is_object() {
        vec![value]
    } else {
        return Err(GraphQlError::user_input(
            "Missing required argument: \"groupBy\" must be an array.",
        ));
    };
    let mut definitions = Vec::new();
    for entry in values {
        let Some(entries) = entry.as_object() else {
            return Err(GraphQlError::user_input(
                "Invalid groupBy definition: each entry must be an object",
            ));
        };
        if entries.len() != 1 {
            return Err(GraphQlError::user_input(
                "You cannot provide multiple fields in one GroupByInput, split them into multiple GroupByInput",
            ));
        }
        let (field_name, definition) = entries.iter().next().expect("one group field");
        let Some(metadata) = schema
            .fields(object_name)
            .iter()
            .find(|metadata| metadata.name == *field_name)
        else {
            let model = runner_schema
                .object(object_name)
                .map_err(runner_graphql_error)?;
            if let Some(relation) = model
                .shape
                .relation_shape_by_field_name
                .values()
                .find(|relation| relation.join_column_name.as_deref() == Some(field_name))
            {
                if definition != &Value::Bool(true) {
                    return Err(GraphQlError::user_input(format!(
                        "Invalid GroupBy definition for relation join column: {field_name}"
                    )));
                }
                let relation_metadata = schema
                    .fields(object_name)
                    .iter()
                    .find(|metadata| metadata.id == relation.field_metadata_id)
                    .ok_or_else(|| {
                        GraphQlError::user_input(format!(
                            "Unidentified field in groupBy: {field_name}"
                        ))
                    })?;
                let (_, relation_shape, _) = runner_schema
                    .relation(object_name, &relation_metadata.name)
                    .map_err(runner_graphql_error)?;
                if relation_shape.relation_type != crate::metadata::flat::RelationType::ManyToOne {
                    return Err(GraphQlError::user_input(format!(
                        "Field \"{field_name}\" is not supported in groupBy"
                    )));
                }
                definitions.push(GroupByDefinition {
                    field_name: relation_metadata.name.clone(),
                    relation_target_field_name: Some(String::from("id")),
                    ..Default::default()
                });
                continue;
            }
            return Err(GraphQlError::user_input(format!(
                "Unidentified field in groupBy: {field_name}"
            )));
        };
        validate_groupable_field(metadata)?;

        if matches!(
            metadata.field_type,
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation
        ) && definition.is_object()
        {
            definitions.push(parse_relation_group_by_definition(
                schema,
                runner_schema,
                object_name,
                metadata,
                definition,
            )?);
            continue;
        }

        let mut group_definition = GroupByDefinition {
            field_name: field_name.clone(),
            ..Default::default()
        };
        apply_group_by_value(
            runner_schema,
            object_name,
            metadata,
            definition,
            &mut group_definition,
        )?;
        definitions.push(group_definition);
    }

    if definitions.is_empty() {
        return Err(GraphQlError::user_input("groupBy must not be empty"));
    }
    Ok(definitions)
}

fn validate_groupable_field(
    metadata: &crate::metadata::flat::FlatFieldMetadata,
) -> Result<(), GraphQlError> {
    if !super::schema::is_group_by_dimension_field(metadata) {
        return Err(GraphQlError::user_input(format!(
            "Field \"{}\" is not supported in groupBy",
            metadata.name
        )));
    }
    Ok(())
}

fn parse_relation_group_by_definition(
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    object_name: &str,
    relation_metadata: &crate::metadata::flat::FlatFieldMetadata,
    value: &Value,
) -> Result<GroupByDefinition, GraphQlError> {
    let Some(fields) = value.as_object() else {
        return Err(GraphQlError::user_input(format!(
            "Invalid groupBy definition for relation field \"{}\"",
            relation_metadata.name
        )));
    };
    if fields.len() != 1 {
        return Err(GraphQlError::user_input(
            "You cannot provide multiple nested fields in one relation GroupByInput, split them into multiple GroupByInput",
        ));
    }
    let (target_field_name, target_value) = fields.iter().next().expect("one related field");
    let (_, _, target_model) = runner_schema
        .relation(object_name, &relation_metadata.name)
        .map_err(runner_graphql_error)?;
    let Some(target_metadata) = schema
        .fields(&target_model.object.name_singular)
        .iter()
        .find(|metadata| metadata.name == *target_field_name)
    else {
        return Err(GraphQlError::user_input(format!(
            "Nested field \"{target_field_name}\" not found in target object \"{}\"",
            target_model.object.name_singular
        )));
    };
    validate_groupable_field(target_metadata)?;
    if matches!(
        target_metadata.field_type,
        FieldMetadataType::Relation | FieldMetadataType::MorphRelation
    ) {
        return Err(GraphQlError::user_input(format!(
            "Cannot group by a relation field of the relation field: \"{target_field_name}\" is a relation field of \"{}\"",
            target_model.object.name_singular
        )));
    }
    let mut definition = GroupByDefinition {
        field_name: relation_metadata.name.clone(),
        relation_target_field_name: Some(target_field_name.clone()),
        ..Default::default()
    };
    apply_group_by_value(
        runner_schema,
        &target_model.object.name_singular,
        target_metadata,
        target_value,
        &mut definition,
    )?;
    Ok(definition)
}

fn apply_group_by_value(
    runner_schema: &RunnerSchema,
    object_name: &str,
    metadata: &crate::metadata::flat::FlatFieldMetadata,
    value: &Value,
    definition: &mut GroupByDefinition,
) -> Result<(), GraphQlError> {
    if value == &Value::Bool(true) {
        return Ok(());
    }
    let Some(fields) = value.as_object() else {
        return Err(GraphQlError::user_input(format!(
            "Invalid groupBy definition for field \"{}\"",
            metadata.name
        )));
    };
    if fields.contains_key("granularity") {
        if !matches!(
            metadata.field_type,
            FieldMetadataType::Date | FieldMetadataType::DateTime
        ) {
            return Err(GraphQlError::user_input(
                "A granularity is only valid for date fields",
            ));
        }
        if fields
            .keys()
            .any(|key| !["granularity", "weekStartDay", "timeZone"].contains(&key.as_str()))
        {
            return Err(GraphQlError::user_input(format!(
                "Invalid groupBy definition for field \"{}\"",
                metadata.name
            )));
        }
        let granularity = fields
            .get("granularity")
            .and_then(Value::as_str)
            .and_then(Granularity::parse)
            .ok_or_else(|| GraphQlError::user_input("The groupBy granularity is invalid"))?;
        definition.granularity = granularity;
        definition.time_zone = fields
            .get("timeZone")
            .and_then(Value::as_str)
            .map(str::to_string);
        if let Some(week_start_day) = fields.get("weekStartDay") {
            let value = week_start_day
                .as_str()
                .filter(|value| ["MONDAY", "SATURDAY", "SUNDAY"].contains(value))
                .ok_or_else(|| GraphQlError::user_input("The groupBy weekStartDay is invalid"))?;
            definition.week_start_day = Some(value.to_string());
        }
        return Ok(());
    }
    if fields.contains_key("unnest") {
        if fields.len() != 1
            || fields.get("unnest") != Some(&Value::Bool(true))
            || !matches!(
                metadata.field_type,
                FieldMetadataType::Array | FieldMetadataType::MultiSelect
            )
        {
            return Err(GraphQlError::user_input(format!(
                "Invalid unnest groupBy for field \"{}\". Use {{\"{}\": {{\"unnest\": true}}}} on ARRAY or MULTI_SELECT fields.",
                metadata.name, metadata.name
            )));
        }
        definition.should_unnest = Some(true);
        return Ok(());
    }
    if fields.len() != 1 {
        return Err(GraphQlError::user_input(
            "You cannot provide multiple composite subfields in one GroupByInput, split them into multiple GroupByInput",
        ));
    }
    let (sub_field_name, sub_field_value) = fields.iter().next().expect("one composite subfield");
    if sub_field_value != &Value::Bool(true) {
        return Err(GraphQlError::user_input(format!(
            "Composite subfield \"{sub_field_name}\" must be set to true in groupBy for \"{}\"",
            metadata.name
        )));
    }
    let model = runner_schema
        .object(object_name)
        .map_err(runner_graphql_error)?;
    let column_name = compute_composite_column_name(&metadata.name, sub_field_name);
    if model.shape.column(&column_name).is_none() {
        return Err(GraphQlError::user_input(format!(
            "Composite subfield \"{sub_field_name}\" is not supported in groupBy for \"{}\"",
            metadata.name
        )));
    }
    if definition.relation_target_field_name.is_some() {
        definition.relation_target_sub_field_name = Some(sub_field_name.clone());
    } else {
        definition.sub_field_name = Some(sub_field_name.clone());
    }
    Ok(())
}

pub(crate) fn group_by_aggregate_candidates(
    schema: &WorkspaceSchema,
    object_name: &str,
) -> Vec<Aggregate> {
    let mut aggregates = vec![Aggregate::total_count()];
    for field in schema.fields(object_name) {
        if field.field_type == FieldMetadataType::Relation {
            continue;
        }
        for operation in [
            AggregateOperation::CountUniqueValues,
            AggregateOperation::CountEmpty,
            AggregateOperation::CountNotEmpty,
            AggregateOperation::PercentageEmpty,
            AggregateOperation::PercentageNotEmpty,
        ] {
            aggregates.push(Aggregate {
                operation,
                field_name: Some(field.name.clone()),
                sub_field_name: None,
            });
        }
        match field.field_type {
            FieldMetadataType::Date | FieldMetadataType::DateTime => {
                for operation in [AggregateOperation::Min, AggregateOperation::Max] {
                    aggregates.push(Aggregate {
                        operation,
                        field_name: Some(field.name.clone()),
                        sub_field_name: None,
                    });
                }
            }
            FieldMetadataType::Boolean => {
                for operation in [
                    AggregateOperation::CountTrue,
                    AggregateOperation::CountFalse,
                ] {
                    aggregates.push(Aggregate {
                        operation,
                        field_name: Some(field.name.clone()),
                        sub_field_name: None,
                    });
                }
            }
            FieldMetadataType::Number => {
                for operation in [
                    AggregateOperation::Min,
                    AggregateOperation::Max,
                    AggregateOperation::Average,
                    AggregateOperation::Sum,
                ] {
                    aggregates.push(Aggregate {
                        operation,
                        field_name: Some(field.name.clone()),
                        sub_field_name: None,
                    });
                }
            }
            FieldMetadataType::Rating => {
                for operation in [
                    AggregateOperation::Min,
                    AggregateOperation::Max,
                    AggregateOperation::Average,
                ] {
                    aggregates.push(Aggregate {
                        operation,
                        field_name: Some(field.name.clone()),
                        sub_field_name: None,
                    });
                }
            }
            FieldMetadataType::Currency => {
                for operation in [
                    AggregateOperation::Min,
                    AggregateOperation::Max,
                    AggregateOperation::Sum,
                    AggregateOperation::Average,
                ] {
                    aggregates.push(Aggregate {
                        operation,
                        field_name: Some(field.name.clone()),
                        sub_field_name: Some(String::from("amountMicros")),
                    });
                }
            }
            _ => {}
        }
    }
    aggregates
}

fn selected_aggregates(
    field: &FieldSelection,
    candidates: &[Aggregate],
    skipped: &[&str],
) -> Vec<Aggregate> {
    let mut selected = Vec::new();
    for selection in &field.selection {
        if skipped.contains(&selection.name.as_str()) {
            continue;
        }
        if let Some(candidate) = candidates
            .iter()
            .find(|aggregate| aggregate_result_name(aggregate) == selection.name)
        {
            if !selected
                .iter()
                .any(|aggregate: &Aggregate| aggregate_result_name(aggregate) == selection.name)
            {
                selected.push(candidate.clone());
            }
        }
    }
    selected
}

const PLAIN_CONNECTION_FIELDS: [&str; 4] = ["edges", "pageInfo", "totalCount", "__typename"];

const GROUP_BY_CONNECTION_FIELDS: [&str; 5] = [
    "edges",
    "pageInfo",
    "groupByDimensionValues",
    "__typename",
    "totalCount",
];

fn selected_group_by_aggregates(
    field: &FieldSelection,
    candidates: &[Aggregate],
) -> Vec<Aggregate> {
    selected_aggregates(field, candidates, &GROUP_BY_CONNECTION_FIELDS)
}

pub(crate) fn parse_group_by_order(
    value: Option<&Value>,
    definitions: &[GroupByDefinition],
    candidates: &[Aggregate],
    aggregates: &mut Vec<Aggregate>,
) -> Result<Vec<GroupByOrder>, GraphQlError> {
    let entries = match value.filter(|value| !value.is_null()) {
        Some(Value::Array(entries)) => entries.iter().collect::<Vec<_>>(),
        Some(Value::Object(_)) => vec![value.expect("orderBy value")],
        Some(_) => {
            return Err(GraphQlError::user_input(
                "Invalid argument: \"orderBy\" must be an array",
            ))
        }
        None => return Ok(Vec::new()),
    };
    let mut orders = Vec::new();
    for entry in entries {
        let Some(fields) = entry.as_object() else {
            return Err(GraphQlError::user_input("Invalid orderBy field"));
        };
        if fields.len() != 1 {
            return Err(GraphQlError::user_input(
                "Please provide orderBy field criteria one by one in orderBy array",
            ));
        }
        let (field_name, order_value) = fields.iter().next().expect("one order field");
        if field_name == "aggregate" {
            let Some(aggregate_fields) = order_value.as_object() else {
                return Err(GraphQlError::user_input(
                    "Aggregate orderBy must be an object",
                ));
            };
            if aggregate_fields.len() != 1 {
                return Err(GraphQlError::user_input(
                    "Please provide aggregate criteria one by one in orderBy array",
                ));
            }
            let (aggregate_name, direction_value) = aggregate_fields
                .iter()
                .next()
                .expect("one aggregate order field");
            let candidate = candidates
                .iter()
                .find(|aggregate| aggregate_result_name(aggregate) == *aggregate_name)
                .ok_or_else(|| {
                    GraphQlError::user_input(format!("Unknown aggregate field: {aggregate_name}"))
                })?;
            if aggregate_name != "totalCount"
                && !aggregates
                    .iter()
                    .any(|aggregate| aggregate_result_name(aggregate) == *aggregate_name)
            {
                aggregates.push(candidate.clone());
            }
            orders.push(GroupByOrder {
                target: GroupByOrderTarget::Aggregate(aggregate_name.clone()),
                direction: parse_group_by_order_direction(direction_value)?,
            });
            continue;
        }
        let Some(index) = definitions
            .iter()
            .position(|definition| definition.field_name == *field_name)
        else {
            return Err(GraphQlError::user_input(format!(
                "Cannot orderBy unknown field: {field_name}."
            )));
        };
        let definition = &definitions[index];
        let mut dimension_order_value = order_value;
        if let Some(target_field_name) = definition.relation_target_field_name.as_deref() {
            let relation_fields = dimension_order_value
                .as_object()
                .filter(|fields| fields.len() == 1)
                .ok_or_else(|| GraphQlError::user_input("Invalid relation GroupBy orderBy"))?;
            dimension_order_value = relation_fields.get(target_field_name).ok_or_else(|| {
                GraphQlError::user_input("GroupBy orderBy relation field does not match groupBy")
            })?;
        }
        let expected_sub_field = definition
            .relation_target_sub_field_name
            .as_deref()
            .or(definition.sub_field_name.as_deref());
        if let Some(expected_sub_field) = expected_sub_field {
            let sub_fields = dimension_order_value
                .as_object()
                .filter(|fields| fields.len() == 1)
                .ok_or_else(|| GraphQlError::user_input("Invalid composite GroupBy orderBy"))?;
            dimension_order_value = sub_fields.get(expected_sub_field).ok_or_else(|| {
                GraphQlError::user_input("GroupBy orderBy composite field does not match groupBy")
            })?;
        }
        let direction_value = if let Some(order_fields) = dimension_order_value.as_object() {
            if order_fields.len() != 2 && order_fields.len() != 1 {
                return Err(GraphQlError::user_input("Invalid date groupBy orderBy"));
            }
            let direction = order_fields
                .get("orderBy")
                .ok_or_else(|| GraphQlError::user_input("Invalid date groupBy orderBy"))?;
            let granularity = order_fields
                .get("granularity")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    GraphQlError::user_input("Missing date granularity in GroupBy orderBy")
                })?;
            if Granularity::parse(granularity) != Some(definition.granularity) {
                return Err(GraphQlError::user_input(format!(
                    "Cannot order by a date granularity that is not in groupBy criteria: {granularity}"
                )));
            }
            direction
        } else {
            if definition.granularity != Granularity::None {
                return Err(GraphQlError::user_input(
                    "Date GroupBy ordering requires a granularity",
                ));
            }
            dimension_order_value
        };
        orders.push(GroupByOrder {
            target: GroupByOrderTarget::Dimension(index),
            direction: parse_group_by_order_direction(direction_value)?,
        });
    }
    Ok(orders)
}

fn parse_group_by_order_direction(value: &Value) -> Result<OrderByDirection, GraphQlError> {
    value
        .as_str()
        .and_then(OrderByDirection::parse)
        .ok_or_else(|| GraphQlError::user_input("Invalid groupBy orderBy direction"))
}

fn group_by_records_root_field(field: &FieldSelection) -> FieldSelection {
    let node_fields = field
        .selection
        .iter()
        .find(|selection| selection.name == "edges")
        .and_then(|edges| {
            edges
                .selection
                .iter()
                .find(|selection| selection.name == "node")
        })
        .map(|node| node.selection.clone())
        .unwrap_or_default();
    let node = FieldSelection {
        alias: None,
        name: String::from("node"),
        line: field.line,
        column: field.column,
        arguments: Vec::new(),
        selection: node_fields,
        spreads: Vec::new(),
        type_condition: None,
    };
    let edges = FieldSelection {
        alias: None,
        name: String::from("edges"),
        line: field.line,
        column: field.column,
        arguments: Vec::new(),
        selection: vec![node],
        spreads: Vec::new(),
        type_condition: None,
    };
    let mut record_field = field.clone();
    record_field.selection = vec![edges];
    record_field
}

fn project_group_by_connection(
    connection: &Value,
    selections: &[FieldSelection],
    object_type: &str,
    names: &RecordTypeNames,
) -> Value {
    if selections.is_empty() {
        return connection.clone();
    }
    let mut output = Map::new();
    for selection in selections {
        let key = selection.response_key().to_string();
        match selection.name.as_str() {
            "groupByDimensionValues" => {
                output.insert(
                    key,
                    connection
                        .get("groupByDimensionValues")
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            }
            "edges" => {
                let edges = connection
                    .get("edges")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                output.insert(
                    key,
                    Value::Array(
                        edges
                            .iter()
                            .map(|edge| {
                                let mut projected = Map::new();
                                for edge_selection in &selection.selection {
                                    let edge_key = edge_selection.response_key().to_string();
                                    match edge_selection.name.as_str() {
                                        "node" => {
                                            projected.insert(
                                                edge_key,
                                                project_record(
                                                    edge.get("node").unwrap_or(&Value::Null),
                                                    &edge_selection.selection,
                                                    object_type,
                                                    names,
                                                ),
                                            );
                                        }
                                        "cursor" => {
                                            projected.insert(
                                                edge_key,
                                                edge.get("cursor").cloned().unwrap_or(Value::Null),
                                            );
                                        }
                                        "__typename" => {
                                            projected.insert(
                                                edge_key,
                                                Value::String(format!("{object_type}Edge")),
                                            );
                                        }
                                        _ => {}
                                    }
                                }
                                Value::Object(projected)
                            })
                            .collect(),
                    ),
                );
            }
            "pageInfo" => {
                output.insert(
                    key,
                    project_plain(connection.get("pageInfo"), &selection.selection, "PageInfo"),
                );
            }
            "__typename" => {
                output.insert(
                    key,
                    Value::String(format!("{object_type}GroupByConnection")),
                );
            }
            _ => {
                output.insert(
                    key,
                    connection
                        .get(&selection.name)
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            }
        }
    }
    Value::Object(output)
}

fn parse_search_args(
    field: &FieldSelection,
    locale: String,
    application_catalogs: BTreeMap<Uuid, Value>,
) -> Result<SearchArgs, GraphQlError> {
    let search_input = field
        .argument("searchInput")
        .and_then(Value::as_str)
        .ok_or_else(|| GraphQlError::user_input("searchInput is required"))?
        .to_string();
    let limit = required_int_argument(field, "limit")?;
    if limit > 100 {
        return Err(GraphQlError::user_input("Limit cannot exceed 100 items"));
    }
    let filter = field.argument("filter").filter(|value| !value.is_null());
    if let Some(filter) = filter {
        validate_search_filter(filter)?;
    }
    Ok(SearchArgs {
        search_input,
        limit: limit as usize,
        after: optional_string_arg(field, "after").filter(|value| !value.is_empty()),
        included_object_name_singulars: optional_string_list(field, "includedObjectNameSingulars")?,
        excluded_object_name_singulars: optional_string_list(field, "excludedObjectNameSingulars")?,
        filter: filter.cloned(),
        locale,
        application_catalogs: Arc::new(application_catalogs),
    })
}

fn optional_string_list(field: &FieldSelection, name: &str) -> Result<Vec<String>, GraphQlError> {
    let Some(value) = field.argument(name) else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    value
        .as_array()
        .ok_or_else(|| GraphQlError::user_input(format!("{name} must be a list of strings")))?
        .iter()
        .map(|value| {
            value.as_str().map(str::to_string).ok_or_else(|| {
                GraphQlError::user_input(format!("{name} must be a list of strings"))
            })
        })
        .collect()
}

fn validate_search_filter(value: &Value) -> Result<(), GraphQlError> {
    if value.is_null() {
        return Ok(());
    }
    let fields = value
        .as_object()
        .ok_or_else(|| search_filter_error("ObjectRecordFilterInput must be an object"))?;
    for (name, value) in fields {
        match name.as_str() {
            "and" | "or" => validate_search_filter_list(value)?,
            "not" => validate_search_filter(value)?,
            "id" => validate_uuid_filter(value)?,
            "createdAt" | "updatedAt" | "deletedAt" => validate_date_time_filter(value)?,
            _ => {
                return Err(search_filter_error(format!(
                    "Field \"{name}\" is not defined by type \"ObjectRecordFilterInput\"."
                )));
            }
        }
    }
    Ok(())
}

fn validate_search_filter_list(value: &Value) -> Result<(), GraphQlError> {
    if value.is_null() {
        return Ok(());
    }
    let values = value
        .as_array()
        .ok_or_else(|| search_filter_error("Logical filter must be a list"))?;
    for value in values {
        validate_search_filter(value)?;
    }
    Ok(())
}

fn validate_uuid_filter(value: &Value) -> Result<(), GraphQlError> {
    validate_scalar_filter(value, "UUIDFilter", |value| {
        Uuid::parse_str(value).map(|_| ()).map_err(|_| ())
    })
}

fn validate_date_time_filter(value: &Value) -> Result<(), GraphQlError> {
    validate_scalar_filter(value, "DateTimeFilter", |value| {
        chrono::DateTime::parse_from_rfc3339(value)
            .map(|_| ())
            .map_err(|_| ())
    })
}

fn validate_scalar_filter(
    value: &Value,
    type_name: &str,
    validate_scalar: impl Fn(&str) -> Result<(), ()>,
) -> Result<(), GraphQlError> {
    if value.is_null() {
        return Ok(());
    }
    let fields = value
        .as_object()
        .ok_or_else(|| search_filter_error(format!("{type_name} must be an object")))?;
    for (name, value) in fields {
        if value.is_null() {
            continue;
        }
        match name.as_str() {
            "in" => {
                let values = value.as_array().ok_or_else(|| {
                    search_filter_error(format!("Field \"{name}\" in {type_name} must be a list"))
                })?;
                for value in values {
                    if let Some(value) = value.as_str() {
                        validate_scalar(value).map_err(|_| {
                            search_filter_error(format!(
                                "Invalid value for field \"{name}\" in {type_name}."
                            ))
                        })?;
                    } else if !value.is_null() {
                        return Err(search_filter_error(format!(
                            "Field \"{name}\" in {type_name} must contain scalar values."
                        )));
                    }
                }
            }
            "is" => {
                if !matches!(value.as_str(), Some("NULL" | "NOT_NULL")) {
                    return Err(search_filter_error(format!(
                        "Invalid value for field \"is\" in {type_name}."
                    )));
                }
            }
            "eq" | "gt" | "gte" | "lt" | "lte" | "neq" => {
                let value = value.as_str().ok_or_else(|| {
                    search_filter_error(format!(
                        "Field \"{name}\" in {type_name} must be a scalar."
                    ))
                })?;
                validate_scalar(value).map_err(|_| {
                    search_filter_error(format!(
                        "Invalid value for field \"{name}\" in {type_name}."
                    ))
                })?;
            }
            "gtField" | "gteField" | "ltField" | "lteField" if type_name == "DateTimeFilter" => {
                if !value.is_string() {
                    return Err(search_filter_error(format!(
                        "Field \"{name}\" in {type_name} must be a string."
                    )));
                }
            }
            _ => {
                return Err(search_filter_error(format!(
                    "Field \"{name}\" is not defined by type \"{type_name}\"."
                )));
            }
        }
    }
    Ok(())
}

fn search_filter_error(message: impl Into<String>) -> GraphQlError {
    GraphQlError::user_input(message)
}

fn project_search_connection(value: &Value, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();
    for selection in selections {
        let key = selection.response_key().to_string();
        match selection.name.as_str() {
            "edges" => {
                let edges = value
                    .get("edges")
                    .and_then(Value::as_array)
                    .map(|edges| {
                        edges
                            .iter()
                            .map(|edge| {
                                let mut projected = Map::new();
                                for edge_selection in &selection.selection {
                                    let edge_key = edge_selection.response_key().to_string();
                                    match edge_selection.name.as_str() {
                                        "node" => {
                                            projected.insert(
                                                edge_key,
                                                project_record(
                                                    edge.get("node").unwrap_or(&Value::Null),
                                                    &edge_selection.selection,
                                                    "SearchRecord",
                                                    &RecordTypeNames::default(),
                                                ),
                                            );
                                        }
                                        "cursor" | "__typename" => {
                                            let value = if edge_selection.name == "__typename" {
                                                Value::String(String::from("SearchResultEdge"))
                                            } else {
                                                edge.get("cursor").cloned().unwrap_or(Value::Null)
                                            };
                                            projected.insert(edge_key, value);
                                        }
                                        _ => {}
                                    }
                                }
                                Value::Object(projected)
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                output.insert(key, Value::Array(edges));
            }
            "pageInfo" => {
                output.insert(
                    key,
                    project_plain(
                        value.get("pageInfo"),
                        &selection.selection,
                        "SearchResultPageInfo",
                    ),
                );
            }
            "__typename" => {
                output.insert(key, Value::String(String::from("SearchResultConnection")));
            }
            _ => {}
        }
    }
    Value::Object(output)
}

fn project_connection(
    connection: &Value,
    selections: &[FieldSelection],
    object_type: &str,
    names: &RecordTypeNames,
) -> Value {
    if selections.is_empty() {
        return connection.clone();
    }

    let mut output = Map::new();

    for selection in selections {
        let key = selection.response_key().to_string();

        match selection.name.as_str() {
            "edges" => {
                let nodes = connection
                    .get("edges")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let edges = nodes
                    .iter()
                    .map(|edge| {
                        let mut projected = Map::new();

                        for edge_selection in &selection.selection {
                            match edge_selection.name.as_str() {
                                "node" => {
                                    projected.insert(
                                        edge_selection.response_key().to_string(),
                                        project_record(
                                            edge.get("node").unwrap_or(&Value::Null),
                                            &edge_selection.selection,
                                            object_type,
                                            names,
                                        ),
                                    );
                                }
                                "cursor" => {
                                    projected.insert(
                                        edge_selection.response_key().to_string(),
                                        edge.get("cursor").cloned().unwrap_or(Value::Null),
                                    );
                                }
                                "__typename" => {
                                    projected.insert(
                                        edge_selection.response_key().to_string(),
                                        Value::String(format!("{object_type}Edge")),
                                    );
                                }
                                _ => {}
                            }
                        }

                        Value::Object(projected)
                    })
                    .collect::<Vec<_>>();

                output.insert(key, Value::Array(edges));
            }
            "pageInfo" => {
                output.insert(
                    key,
                    project_plain(connection.get("pageInfo"), &selection.selection, "PageInfo"),
                );
            }
            "totalCount" => {
                output.insert(
                    key,
                    connection.get("totalCount").cloned().unwrap_or(Value::Null),
                );
            }
            "__typename" => {
                output.insert(key, Value::String(format!("{object_type}Connection")));
            }
            _ => {
                output.insert(
                    key,
                    connection
                        .get(selection.name.as_str())
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            }
        }
    }

    Value::Object(output)
}

fn project_plain(value: Option<&Value>, selections: &[FieldSelection], type_name: &str) -> Value {
    let value = value.cloned().unwrap_or(Value::Null);

    if selections.is_empty() {
        return value;
    }

    let mut output = Map::new();

    for selection in selections {
        output.insert(
            selection.response_key().to_string(),
            if selection.name == "__typename" {
                Value::String(type_name.to_string())
            } else {
                value.get(&selection.name).cloned().unwrap_or(Value::Null)
            },
        );
    }

    Value::Object(output)
}

fn file_object_selection(child: &Value, selections: &[FieldSelection]) -> bool {
    if !selections.iter().all(|selection| {
        matches!(
            selection.name.as_str(),
            "fileId" | "label" | "extension" | "url" | "__typename"
        )
    }) {
        return false;
    }

    child
        .as_array()
        .is_some_and(|items| items.iter().all(|item| item.get("fileId").is_some()))
}

#[derive(Default)]
struct RecordTypeNames {
    by_object: HashMap<String, HashMap<String, String>>,
}

impl RecordTypeNames {
    fn field_type(&self, object_type: &str, field_name: &str) -> Option<&str> {
        self.by_object
            .get(object_type)
            .and_then(|fields| fields.get(field_name))
            .map(String::as_str)
    }
}

fn record_type_names(schema: &WorkspaceSchema) -> RecordTypeNames {
    let mut by_object = HashMap::new();

    for object in schema.objects() {
        let mut fields = HashMap::new();

        for field in schema.fields(&object.name_singular) {
            let type_name = match field.field_type {
                FieldMetadataType::FullName => Some(String::from("FullName")),
                FieldMetadataType::Actor => Some(String::from("Actor")),
                FieldMetadataType::Emails => Some(String::from("Emails")),
                FieldMetadataType::Phones => Some(String::from("Phones")),
                FieldMetadataType::Links => Some(String::from("Links")),
                FieldMetadataType::Address => Some(String::from("Address")),
                FieldMetadataType::Currency => Some(String::from("Currency")),
                FieldMetadataType::RichText => Some(String::from("RichText")),
                FieldMetadataType::Relation | FieldMetadataType::MorphRelation => field
                    .relation_target_object_metadata_id
                    .and_then(|target_id| {
                        schema
                            .objects()
                            .iter()
                            .find(|target| target.id == target_id)
                    })
                    .map(|target| pascal_case(&target.name_singular)),
                _ => None,
            };

            if let Some(type_name) = type_name {
                fields.insert(field.name.clone(), type_name);
            }
        }

        by_object.insert(pascal_case(&object.name_singular), fields);
    }

    RecordTypeNames { by_object }
}

fn composite_element_type(field_name: &str) -> Option<&'static str> {
    match field_name {
        "secondaryLinks" => Some("SecondaryLink"),
        "additionalPhones" => Some("AdditionalPhone"),
        _ => None,
    }
}

fn project_record(
    record: &Value,
    selections: &[FieldSelection],
    type_name: &str,
    names: &RecordTypeNames,
) -> Value {
    let mut output = Map::new();

    for selection in selections {
        if selection.name == "__typename" {
            output.insert(
                selection.response_key().to_string(),
                Value::String(type_name.to_string()),
            );
            continue;
        }

        let field_type = names.field_type(type_name, &selection.name);
        let child = record.get(&selection.name).cloned().unwrap_or(Value::Null);

        output.insert(
            selection.response_key().to_string(),
            if child.is_object() {
                project_record(
                    &child,
                    &selection.selection,
                    field_type.unwrap_or(selection.name.as_str()),
                    names,
                )
            } else if child.is_array() {
                if selection.selection.is_empty()
                    || child
                        .as_array()
                        .is_some_and(|items| items.iter().any(|item| !item.is_object()))
                {
                    child
                } else if file_object_selection(&child, &selection.selection) {
                    Value::Array(
                        child
                            .as_array()
                            .expect("array checked")
                            .iter()
                            .map(|item| {
                                project_record(item, &selection.selection, "FileObject", names)
                            })
                            .collect(),
                    )
                } else if selection.selection.iter().any(|s| {
                    s.name == "edges"
                        || s.name == "totalCount"
                        || s.name == "pageInfo"
                }) {
                    let derived_type = pascal_case(&selection.name);
                    let edges = child
                        .as_array()
                        .expect("array checked")
                        .iter()
                        .map(|record| {
                            json!({
                                "node": record,
                                "cursor": record.get("id").and_then(Value::as_str).unwrap_or_default()
                            })
                        })
                        .collect::<Vec<_>>();
                    let connection = json!({
                        "edges": edges,
                        "totalCount": edges.len(),
                        "pageInfo": {
                            "hasNextPage": false,
                            "hasPreviousPage": false,
                            "startCursor": edges.first().and_then(|e| e.get("cursor")).cloned().unwrap_or(Value::Null),
                            "endCursor": edges.last().and_then(|e| e.get("cursor")).cloned().unwrap_or(Value::Null),
                        }
                    });
                    project_connection(
                        &connection,
                        &selection.selection,
                        field_type.unwrap_or(derived_type.as_str()),
                        names,
                    )
                } else if matches!(
                    selection.name.as_str(),
                    "secondaryLinks" | "additionalEmails" | "additionalPhones"
                ) {
                    let element_type = composite_element_type(&selection.name)
                        .unwrap_or(selection.name.as_str());
                    Value::Array(
                        child
                            .as_array()
                            .expect("array checked")
                            .iter()
                            .map(|item| project_record(item, &selection.selection, element_type, names))
                            .collect(),
                    )
                } else {
                    let derived_type = pascal_case(&selection.name);
                    let connection_type = field_type.unwrap_or(derived_type.as_str());
                    let mut null_map = Map::new();
                    for sel in &selection.selection {
                        null_map.insert(
                            sel.response_key().to_string(),
                            if sel.name == "__typename" {
                                Value::String(format!("{connection_type}Connection"))
                            } else {
                                Value::Null
                            },
                        );
                    }
                    Value::Object(null_map)
                }
            } else {
                child
            },
        );
    }

    Value::Object(output)
}

async fn find_duplicates_root(
    state: &AppState,
    schema: &WorkspaceSchema,
    runner_schema: &Arc<RunnerSchema>,
    field: &FieldSelection,
    resolver: &super::schema::RootResolver,
    workspace_id: Uuid,
) -> Result<Value, GraphQlError> {
    let ids = optional_uuid_list_arg(field, "ids")?;
    let data = field
        .argument("data")
        .filter(|value| !value.is_null())
        .cloned();
    let data = match data {
        Some(Value::Array(values)) => Some(values),
        Some(_) => {
            return Err(GraphQlError::user_input(
                "data must be a list of record inputs",
            ))
        }
        None => None,
    };
    match (&ids, &data) {
        (None, None) => {
            return Err(GraphQlError::user_input(
                "You have to provide either \"data\" or \"ids\" argument",
            ))
        }
        (Some(_), Some(_)) => {
            return Err(GraphQlError::user_input(
                "You cannot provide both \"data\" and \"ids\" arguments",
            ))
        }
        (None, Some(values)) if values.is_empty() => {
            return Err(GraphQlError::user_input(
                "The \"data\" condition can not be empty when \"ids\" input not provided",
            ))
        }
        _ => {}
    }
    let mut connections = find_duplicates(
        &state.core_pool,
        runner_schema.clone(),
        &resolver.object_name_singular,
        ids.as_deref().unwrap_or(&[]),
        data.as_deref(),
        root_record_fields_schemaless(field),
        nested_relations(schema, field, resolver),
    )
    .await
    .map_err(runner_graphql_error)?;
    for connection in connections.as_array_mut().into_iter().flatten() {
        let Some(edges) = connection.get_mut("edges").and_then(Value::as_array_mut) else {
            continue;
        };
        for edge in edges {
            let Some(record) = edge.get_mut("node") else {
                continue;
            };
            sign_record_file_fields(
                state,
                schema,
                &resolver.object_name_singular,
                workspace_id,
                record,
            )
            .await?;
        }
    }
    let object_type = pascal_case(&resolver.object_name_singular);
    let names = record_type_names(schema);
    Ok(Value::Array(
        connections
            .as_array()
            .into_iter()
            .flatten()
            .map(|connection| {
                project_connection(connection, &field.selection, &object_type, &names)
            })
            .collect(),
    ))
}

async fn merge_many_root(
    state: &AppState,
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    field: &FieldSelection,
    resolver: &super::schema::RootResolver,
    actor: Option<&ActorContext>,
    workspace_id: Uuid,
) -> Result<Value, GraphQlError> {
    let ids = field
        .argument("ids")
        .and_then(Value::as_array)
        .ok_or_else(|| GraphQlError::user_input("ids is required"))?
        .iter()
        .map(|value| {
            value
                .as_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or_else(|| GraphQlError::user_input("ids must contain UUIDs"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let conflict_priority_index = required_int_argument(field, "conflictPriorityIndex")? as usize;
    let mut record = merge_many(
        &state.core_pool,
        runner_schema,
        &resolver.object_name_singular,
        &MergeManyArgs {
            ids,
            conflict_priority_index,
            dry_run: checked_bool_arg(field, "dryRun")?,
        },
        actor,
        root_record_fields_schemaless(field),
        nested_relations(schema, field, resolver),
    )
    .await
    .map_err(runner_graphql_error)?;
    sign_record_file_fields(
        state,
        schema,
        &resolver.object_name_singular,
        workspace_id,
        &mut record,
    )
    .await?;
    Ok(project_record(
        &record,
        &field.selection,
        &pascal_case(&resolver.object_name_singular),
        &record_type_names(schema),
    ))
}

async fn find_one_root(
    state: &AppState,
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    field: &FieldSelection,
    resolver: &super::schema::RootResolver,
    workspace_id: Uuid,
) -> Result<Value, GraphQlError> {
    let filter = field
        .argument("filter")
        .cloned()
        .ok_or_else(|| GraphQlError::user_input("Missing filter argument"))?;
    let mut record = find_one(
        &state.core_pool,
        runner_schema,
        &resolver.object_name_singular,
        &FindOneArgs {
            filter: Some(filter),
            selected_field_names: root_record_fields_schemaless(field),
            ..Default::default()
        },
        &nested_relations(schema, field, resolver),
    )
    .await
    .map_err(runner_graphql_error)?
    .ok_or_else(record_not_found_graphql_error)?;
    sign_record_file_fields(
        state,
        schema,
        &resolver.object_name_singular,
        workspace_id,
        &mut record,
    )
    .await?;

    Ok(project_record(
        &record,
        &field.selection,
        &pascal_case(&resolver.object_name_singular),
        &record_type_names(schema),
    ))
}

#[allow(clippy::too_many_arguments)]
async fn mutate_existing_record(
    state: &AppState,
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    field: &FieldSelection,
    resolver: &super::schema::RootResolver,
    workspace_id: Uuid,
    kind: FilteredMutationKind,
    data: Option<Value>,
    actor: Option<&ActorContext>,
    with_deleted: bool,
) -> Result<Value, GraphQlError> {
    let id = required_id(field)?;
    let (snapshot, outbox) = run_mutation_one_snapshot_with_outbox(
        &state.core_pool,
        runner_schema,
        &resolver.object_name_singular,
        kind,
        Some(id_filter_value(id)),
        data,
        actor,
        with_deleted,
        Vec::new(),
    )
    .await
    .map_err(runner_graphql_error)?;
    let action = if kind == FilteredMutationKind::Update {
        "updated"
    } else {
        "restored"
    };
    if let Some(properties) =
        crate::events::record_mutation_properties(&snapshot.before, snapshot.after.as_ref())
    {
        let object_model = runner_schema
            .object(&resolver.object_name_singular)
            .map_err(runner_graphql_error)?;
        state.event_streams.publish_record(
            object_model.object.workspace_id,
            object_model.object.id,
            action,
            &resolver.object_name_singular,
            &id.to_string(),
            properties,
            runner_schema,
            actor,
        );
    }
    super::record_events::mark_outbox(state, outbox.as_ref()).await;

    find_record(
        state,
        schema,
        runner_schema,
        field,
        resolver,
        workspace_id,
        id,
        with_deleted,
    )
    .await
}

async fn bulk_filtered_root(
    state: &AppState,
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    field: &FieldSelection,
    resolver: &super::schema::RootResolver,
    kind: FilteredMutationKind,
    actor: Option<&ActorContext>,
) -> Result<Value, GraphQlError> {
    let filter = field
        .argument("filter")
        .and_then(Value::as_object)
        .cloned()
        .ok_or_else(|| {
            GraphQlError::user_input(format!("{} requires a filter argument.", field.name))
        })?;
    let with_deleted = !matches!(kind, FilteredMutationKind::SoftDelete);
    let selected_field_names = root_record_fields(schema, node_selection(field), resolver);
    let nested = nested_relations(schema, field, resolver);
    let affected = if matches!(kind, FilteredMutationKind::Destroy) {
        find_many(
            &state.core_pool,
            runner_schema,
            &resolver.object_name_singular,
            &FindManyArgs {
                filter: Some(Value::Object(filter.clone())),
                with_deleted,
                selected_field_names: selected_field_names.clone(),
                ..Default::default()
            },
            false,
            &nested,
        )
        .await
        .map_err(runner_graphql_error)?
        .records
    } else {
        Vec::new()
    };
    let execution = run_mutation_execution(
        &state.core_pool,
        runner_schema,
        &resolver.object_name_singular,
        kind,
        Some(Value::Object(filter)),
        None,
        actor,
        with_deleted,
        vec![String::from("id")],
    )
    .await
    .map_err(runner_graphql_error)?;
    let snapshots = execution.snapshots;
    let action = match kind {
        FilteredMutationKind::SoftDelete => "deleted",
        FilteredMutationKind::Destroy => "destroyed",
        _ => "restored",
    };
    if matches!(kind, FilteredMutationKind::Destroy) {
        super::record_events::publish_mutation_snapshots(
            state,
            runner_schema,
            &resolver.object_name_singular,
            action,
            snapshots,
            execution.outbox.as_ref(),
            actor,
        )
        .await;
        return Ok(Value::Array(affected));
    }
    let affected_ids = snapshots
        .iter()
        .filter_map(|snapshot| {
            snapshot
                .after
                .as_ref()
                .unwrap_or(&snapshot.before)
                .get("id")?
                .as_str()?
                .parse::<Uuid>()
                .ok()
        })
        .collect::<Vec<_>>();
    super::record_events::publish_mutation_snapshots(
        state,
        runner_schema,
        &resolver.object_name_singular,
        action,
        snapshots,
        execution.outbox.as_ref(),
        actor,
    )
    .await;
    if affected_ids.is_empty() {
        return Ok(Value::Array(Vec::new()));
    }
    let filters = affected_ids
        .iter()
        .map(|id| id_filter(*id))
        .collect::<Vec<_>>();
    find_many(
        &state.core_pool,
        runner_schema,
        &resolver.object_name_singular,
        &FindManyArgs {
            filter: Some(Value::Object(single_entry("or", Value::Array(filters)))),
            with_deleted,
            selected_field_names,
            ..Default::default()
        },
        false,
        &nested,
    )
    .await
    .map(|result| Value::Array(result.records))
    .map_err(runner_graphql_error)
}

#[allow(clippy::too_many_arguments)]
async fn find_record(
    state: &AppState,
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    field: &FieldSelection,
    resolver: &super::schema::RootResolver,
    workspace_id: Uuid,
    id: Uuid,
    with_deleted: bool,
) -> Result<Value, GraphQlError> {
    let result = find_many(
        &state.core_pool,
        runner_schema,
        &resolver.object_name_singular,
        &FindManyArgs {
            filter: Some(id_filter_value(id)),
            with_deleted,
            selected_field_names: root_record_fields_schemaless(field),
            ..Default::default()
        },
        false,
        &nested_relations(schema, field, resolver),
    )
    .await
    .map_err(runner_graphql_error)?;
    let mut record = result
        .records
        .into_iter()
        .next()
        .ok_or_else(record_not_found_graphql_error)?;
    sign_record_file_fields(
        state,
        schema,
        &resolver.object_name_singular,
        workspace_id,
        &mut record,
    )
    .await?;

    Ok(project_record(
        &record,
        &field.selection,
        &pascal_case(&resolver.object_name_singular),
        &record_type_names(schema),
    ))
}

fn file_url_signer(state: &AppState) -> FileUrlSigner {
    FileUrlSigner::new(
        state.jwt.clone(),
        state.config.server_url.clone(),
        state.config.file_token_expires_in_secs,
    )
}

async fn sign_record_file_fields(
    state: &AppState,
    schema: &WorkspaceSchema,
    object_name_singular: &str,
    workspace_id: Uuid,
    record: &mut Value,
) -> Result<(), GraphQlError> {
    let signer = file_url_signer(state);
    let fields = schema
        .fields(object_name_singular)
        .iter()
        .map(|field| {
            (
                field.name.clone(),
                field.field_type,
                field.relation_target_object_metadata_id,
            )
        })
        .collect::<Vec<_>>();

    for (field_name, field_type, relation_target_id) in fields {
        match field_type {
            FieldMetadataType::Files => {
                let Some(files) = record.get_mut(&field_name).and_then(Value::as_array_mut) else {
                    continue;
                };

                for file in files {
                    let Some(file_id) = file
                        .get("fileId")
                        .and_then(Value::as_str)
                        .and_then(|file_id| Uuid::parse_str(file_id).ok())
                    else {
                        continue;
                    };
                    let stored_path = sqlx::query_scalar::<_, String>(
                        "SELECT path FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 \
                         AND status = 'UPLOADED'::core.file_status_enum \
                         AND path LIKE 'files-field/%' AND \"deletedAt\" IS NULL",
                    )
                    .bind(file_id)
                    .bind(workspace_id)
                    .fetch_optional(&state.core_pool)
                    .await
                    .map_err(|error| GraphQlError::internal(error.to_string()))?;
                    let Some(stored_path) = stored_path else {
                        continue;
                    };
                    let url = signer
                        .signed_url_in_folder(file_id, workspace_id, FileFolder::FilesField)
                        .await
                        .map_err(|error| auth_error(&error))?;
                    apply_file_preview_metadata(file, &stored_path, url);
                }
            }
            FieldMetadataType::Relation => {
                let Some(target_id) = relation_target_id else {
                    continue;
                };
                let Some(target_object) = schema.object_by_id(&target_id) else {
                    continue;
                };
                let target_name = target_object.name_singular.clone();
                let Some(value) = record.get_mut(&field_name) else {
                    continue;
                };
                match value {
                    Value::Array(records) => {
                        for related_record in records {
                            Box::pin(sign_record_file_fields(
                                state,
                                schema,
                                &target_name,
                                workspace_id,
                                related_record,
                            ))
                            .await?;
                        }
                    }
                    Value::Object(_) => {
                        Box::pin(sign_record_file_fields(
                            state,
                            schema,
                            &target_name,
                            workspace_id,
                            value,
                        ))
                        .await?;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    Ok(())
}

fn file_extension_from_stored_path(path: &str) -> String {
    let filename = path.rsplit('/').next().unwrap_or(path);
    crate::file::validation::extname(filename)
}

fn apply_file_preview_metadata(file: &mut Value, path: &str, url: String) {
    if let Some(file) = file.as_object_mut() {
        file.insert(String::from("url"), Value::String(url));
        file.insert(
            String::from("extension"),
            Value::String(file_extension_from_stored_path(path)),
        );
    }
}

fn root_record_fields(
    schema: &WorkspaceSchema,
    node_selections: &[FieldSelection],
    resolver: &super::schema::RootResolver,
) -> Vec<String> {
    let metadata_fields = schema.fields(&resolver.object_name_singular);
    let mut names = Vec::new();

    for selection in node_selections {
        if selection.name == "__typename" || selection.name == "totalCount" {
            continue;
        }
        let Some(metadata) = metadata_fields
            .iter()
            .find(|metadata| metadata.name == selection.name)
        else {
            names.push(selection.name.clone());
            continue;
        };
        if matches!(
            metadata.field_type,
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation
        ) {
            continue;
        }
        if crate::workspace_migrations::column_defs::composite_types::is_composite_field_metadata_type(
            crate::workspace_migrations::runner::ddl_field_type(metadata.field_type),
        ) {
            for sub_field in &selection.selection {
                if sub_field.name != "__typename" {
                    names.push(compute_composite_column_name(
                        &metadata.name,
                        &sub_field.name,
                    ));
                }
            }
        } else {
            names.push(selection.name.clone());
        }
    }

    if !names.iter().any(|name| name == "id") {
        names.insert(0, String::from("id"));
    }
    names
}

fn root_record_fields_schemaless(field: &FieldSelection) -> Vec<String> {
    let record_selection = node_selection(field);
    let mut names = record_selection
        .iter()
        .filter(|selection| selection.name != "__typename")
        .filter(|selection| selection.name != "totalCount")
        .map(|selection| selection.name.clone())
        .collect::<Vec<_>>();

    if !names.iter().any(|name| name == "id") {
        names.insert(0, String::from("id"));
    }

    names
}

fn nested_relations(
    schema: &WorkspaceSchema,
    field: &FieldSelection,
    resolver: &super::schema::RootResolver,
) -> Vec<NestedRelationSelection> {
    let record_selection = node_selection(field);
    let mut relations = Vec::new();

    for selection in record_selection {
        let Some(relation) = schema
            .fields(&resolver.object_name_singular)
            .iter()
            .find(|metadata| metadata.name == selection.name)
        else {
            continue;
        };

        if !matches!(
            relation.field_type,
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation
        ) {
            continue;
        }

        let inner_selections = node_selection(selection);
        let mut selected = inner_selections
            .iter()
            .map(|nested| nested.name.clone())
            .filter(|name| {
                name != "__typename"
                    && name != "edges"
                    && name != "totalCount"
                    && name != "pageInfo"
                    && name != "node"
            })
            .collect::<Vec<_>>();

        if !selected.iter().any(|name| name == "id") {
            selected.insert(0, String::from("id"));
        }

        relations.push(NestedRelationSelection {
            relation_field_name: selection.name.clone(),
            selected_field_names: selected,
            first: selection
                .argument("first")
                .and_then(Value::as_u64)
                .map(|value| value as usize),
        });
    }

    relations
}

fn node_selection(field: &FieldSelection) -> &[FieldSelection] {
    field
        .selection
        .iter()
        .find(|selection| selection.name == "edges")
        .and_then(|edges| {
            edges
                .selection
                .iter()
                .find(|selection| selection.name == "node")
        })
        .map(|node| node.selection.as_slice())
        .unwrap_or(field.selection.as_slice())
}

fn required_object(field: &FieldSelection, name: &str) -> Result<Map<String, Value>, GraphQlError> {
    field
        .argument(name)
        .and_then(Value::as_object)
        .cloned()
        .ok_or_else(|| GraphQlError::missing_argument(name, "object"))
}

fn required_id(field: &FieldSelection) -> Result<Uuid, GraphQlError> {
    field
        .argument("id")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(|| GraphQlError::missing_argument("id", "UUID"))
}

fn optional_uuid_list_arg(
    field: &FieldSelection,
    name: &str,
) -> Result<Option<Vec<Uuid>>, GraphQlError> {
    let Some(value) = field.argument(name).filter(|value| !value.is_null()) else {
        return Ok(None);
    };
    let values = value
        .as_array()
        .ok_or_else(|| GraphQlError::user_input(format!("{name} must be a list of UUIDs")))?;
    values
        .iter()
        .filter(|value| !value.is_null())
        .map(|value| {
            value
                .as_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or_else(|| GraphQlError::user_input(format!("{name} must be a list of UUIDs")))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

fn optional_bool_arg(field: &FieldSelection, name: &str) -> bool {
    field
        .argument(name)
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn checked_bool_arg(field: &FieldSelection, name: &str) -> Result<bool, GraphQlError> {
    match field.argument(name) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(value)) => Ok(*value),
        Some(_) => Err(GraphQlError::user_input(format!(
            "{name} must be a boolean"
        ))),
    }
}

fn optional_string_arg(field: &FieldSelection, name: &str) -> Option<String> {
    field
        .argument(name)
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn non_integer_argument(field: &FieldSelection, value: &Value) -> GraphQlError {
    GraphQlError::validation(format!("Int cannot represent non-integer value: {value}"))
        .with_location(field.line, field.column)
}

fn required_int_argument(field: &FieldSelection, name: &str) -> Result<u64, GraphQlError> {
    let missing = || GraphQlError::user_input(format!("{name} is required"));
    let Some(value) = field.argument(name).filter(|value| !value.is_null()) else {
        return Err(missing());
    };

    if let Some(number) = value.as_u64() {
        return Ok(number);
    }

    if let Some(number) = value.as_f64() {
        if number.fract() != 0.0 {
            return Err(non_integer_argument(field, value));
        }
        if number < 0.0 {
            return Err(missing());
        }

        return u64::try_from(number as i128).map_err(|_| missing());
    }

    Err(non_integer_argument(field, value))
}

fn optional_usize(field: &FieldSelection, name: &str) -> Option<usize> {
    field
        .argument(name)
        .and_then(Value::as_u64)
        .map(|value| value as usize)
}

fn id_filter(id: Uuid) -> Value {
    id_filter_value(id)
}

fn id_filter_value(id: Uuid) -> Value {
    Value::Object(single_entry(
        "id",
        Value::Object(single_entry("eq", Value::String(id.to_string()))),
    ))
}

fn single_entry(key: &str, value: Value) -> Map<String, Value> {
    Map::from_iter([(key.to_string(), value)])
}

const CORE_ROOT_FIELDS: [&str; 8] = [
    "currentWorkspace",
    "recordPermissions",
    "coreWorkflows",
    "createFileUpload",
    "completeFileUpload",
    "abortFileUpload",
    "answerToolCall",
    "__typename",
];

pub(crate) fn core_root_field(name: &str) -> bool {
    CORE_ROOT_FIELDS.contains(&name)
}

fn core_type_name(kind: OperationKind) -> &'static str {
    match kind {
        OperationKind::Query => "Query",
        OperationKind::Mutation => "Mutation",
        OperationKind::Subscription => "Subscription",
    }
}

fn cannot_query_core_field(field: &FieldSelection, kind: OperationKind) -> GraphQlError {
    let type_name = core_type_name(kind);

    GraphQlError::validation(format!(
        "Cannot query field \"{}\" on type \"{type_name}\".",
        field.name
    ))
    .with_location(field.line, field.column)
}

pub(crate) async fn core_operation(
    state: &AppState,
    workspace_id: Uuid,
    schema: &WorkspaceSchema,
    maps: &crate::metadata::flat::FlatWorkspaceMaps,
    auth: &AuthContext,
    selected: &SelectedOperation,
    variables: &Value,
) -> Result<Value, GraphQlError> {
    let field = &selected.field;
    let is_query = selected.kind == OperationKind::Query;
    let operation_kind = if is_query {
        OperationKind::Query
    } else {
        OperationKind::Mutation
    };

    match field.name.as_str() {
        "currentWorkspace" => current_workspace(state, auth, &field.selection).await,
        "recordPermissions" => {
            record_permissions(state, workspace_id, schema, maps, auth, field).await
        }
        "coreWorkflows" => {
            crate::workflow::core_list::core_workflows(state, workspace_id, auth, field).await
        }
        "createFileUpload" => {
            let raw_folder = field
                .argument("fileFolder")
                .and_then(Value::as_str)
                .ok_or_else(|| GraphQlError::user_input("Argument \"fileFolder\" is required"))?;
            let folder = FileFolder::parse(raw_folder).ok_or_else(|| {
                GraphQlError::user_input(format!(
                    "Argument \"fileFolder\" got invalid value \"{raw_folder}\""
                ))
            })?;
            require_file_upload_permission(state, workspace_id, auth, Some(folder), true).await?;
            let principal = crate::file::upload::upload_principal(auth.user_id, auth.api_key_id);
            crate::file::upload::graphql_create_file_upload(
                state,
                workspace_id,
                field,
                principal.as_deref(),
            )
            .await
        }
        "completeFileUpload" => {
            require_file_upload_permission(state, workspace_id, auth, None, false).await?;
            crate::file::upload::graphql_complete_file_upload(state, workspace_id, field).await
        }
        "abortFileUpload" => {
            require_file_upload_permission(state, workspace_id, auth, None, false).await?;
            let principal = crate::file::upload::upload_principal(auth.user_id, auth.api_key_id);
            crate::file::upload::graphql_abort_file_upload(
                state,
                workspace_id,
                field,
                principal.as_deref(),
            )
            .await
        }
        "answerToolCall" if !is_query => {
            crate::ai::dispatch(&OperationContext {
                state,
                workspace_id,
                auth: Some(auth),
                selection: field,
                variables,
                is_query,
            })
            .await
        }
        "__typename" => Ok(Value::String(String::from(core_type_name(operation_kind)))),
        _ => Err(cannot_query_core_field(field, operation_kind)),
    }
}

const OAUTH_ONLY_APPLICATION_SOURCE_TYPE: &str = "oauth-only";

async fn calling_application_is_scoped(state: &AppState, application_id: Uuid) -> bool {
    let source_type = sqlx::query_scalar::<_, String>(
        r#"SELECT "sourceType" FROM core.application WHERE id = $1"#,
    )
    .bind(application_id)
    .fetch_optional(&state.core_pool)
    .await
    .unwrap_or_default();

    source_type.as_deref() != Some(OAUTH_ONLY_APPLICATION_SOURCE_TYPE)
}

fn permission_flag_denied() -> GraphQlError {
    GraphQlError::forbidden("Entity performing the request does not have permission")
        .with_extensions(json!({
            "subCode": "PERMISSION_DENIED",
            "userFriendlyMessage": "You do not have permission to access this feature. Please contact your workspace administrator for access."
        }))
}

async fn require_file_upload_permission(
    state: &AppState,
    workspace_id: Uuid,
    auth: &AuthContext,
    folder: Option<FileFolder>,
    allow_workspace_activation: bool,
) -> Result<(), GraphQlError> {
    if folder == Some(FileFolder::AppTarball) {
        if let Some(application) = &auth.application {
            if calling_application_is_scoped(state, application.application_id).await {
                return Err(permission_flag_denied());
            }
        }
    }
    if allow_workspace_activation {
        let activation_status = sqlx::query_scalar::<_, String>(
            "SELECT \"activationStatus\"::text FROM core.workspace WHERE id = $1",
        )
        .bind(workspace_id)
        .fetch_optional(&state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?
        .ok_or_else(|| GraphQlError::not_found("Workspace not found"))?;
        if matches!(
            activation_status.as_str(),
            "PENDING_CREATION" | "ONGOING_CREATION"
        ) {
            return Ok(());
        }
    }

    let accepted_flags: &[&str] = match folder {
        Some(FileFolder::CorePicture) => &[
            "UPLOAD_FILE",
            "WORKSPACE",
            "WORKSPACE_MEMBERS",
            "PROFILE_INFORMATION",
        ],
        _ => &["UPLOAD_FILE"],
    };
    let permission_set = user_workspace_permissions_for_auth(state, auth)
        .await
        .map_err(GraphQlError::from)?
        .ok_or_else(permission_flag_denied)?;
    let flags = permission_set
        .get("permissionFlags")
        .and_then(Value::as_object);
    if accepted_flags.iter().any(|flag| {
        flags
            .and_then(|flags| flags.get(*flag))
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }) {
        Ok(())
    } else {
        Err(permission_flag_denied())
    }
}

async fn record_permissions(
    state: &AppState,
    workspace_id: Uuid,
    schema: &WorkspaceSchema,
    maps: &crate::metadata::flat::FlatWorkspaceMaps,
    auth: &AuthContext,
    field: &FieldSelection,
) -> Result<Value, GraphQlError> {
    const MAX_TARGETS: usize = 100;
    if auth.user_id.is_none() {
        return Err(GraphQlError::forbidden("User authentication required"));
    }
    let targets = field
        .argument("targets")
        .and_then(Value::as_array)
        .ok_or_else(|| GraphQlError::user_input("targets must be a list"))?;
    if targets.len() > MAX_TARGETS {
        return Err(GraphQlError::user_input("Too many permission targets"));
    }
    let mut target_keys = HashSet::new();
    let mut targets_by_object = BTreeMap::<Uuid, Vec<Uuid>>::new();
    let mut targets_in_order = Vec::new();
    for target in targets {
        let object_metadata_id = target
            .get("objectMetadataId")
            .and_then(Value::as_str)
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or_else(|| GraphQlError::user_input("objectMetadataId must be a UUID"))?;
        let record_id = target
            .get("recordId")
            .and_then(Value::as_str)
            .and_then(|id| Uuid::parse_str(id).ok())
            .ok_or_else(|| GraphQlError::user_input("recordId must be a UUID"))?;
        if target_keys.insert((object_metadata_id, record_id)) {
            targets_by_object
                .entry(object_metadata_id)
                .or_default()
                .push(record_id);
            targets_in_order.push((object_metadata_id, record_id));
        }
    }
    if targets_in_order.is_empty() {
        return Ok(Value::Array(Vec::new()));
    }

    let permissions = records_permissions_for_auth(state, auth)
        .await
        .map_err(GraphQlError::from)?;
    let Some(permissions) = permissions else {
        return Ok(denied_record_permissions(&targets_in_order));
    };
    let runner_schema = RunnerSchema::build_with_permissions(
        &workspace_id,
        schema.objects(),
        &maps.field_metadata_maps,
        &maps.index_metadata_maps,
        permissions,
        auth.workspace_member_id,
    )
    .map_err(runner_graphql_error)?
    .with_user_workspace_id(auth.user_workspace_id);

    let mut granted = BTreeMap::<(Uuid, Uuid), (bool, bool, bool, bool)>::new();
    for (object_metadata_id, record_ids) in targets_by_object {
        let Some(object) = schema
            .objects()
            .iter()
            .find(|object| object.id == object_metadata_id)
        else {
            continue;
        };
        let readable = accessible_record_ids(
            &state.core_pool,
            &runner_schema,
            &object.name_singular,
            &record_ids,
            ObjectRecordsOperationType::Read,
        )
        .await
        .map_err(runner_graphql_error)?;
        let updatable = accessible_record_ids(
            &state.core_pool,
            &runner_schema,
            &object.name_singular,
            &record_ids,
            ObjectRecordsOperationType::Update,
        )
        .await
        .map_err(runner_graphql_error)?;
        let deletable = accessible_record_ids(
            &state.core_pool,
            &runner_schema,
            &object.name_singular,
            &record_ids,
            ObjectRecordsOperationType::Destroy,
        )
        .await
        .map_err(runner_graphql_error)?;
        let soft_deletable = accessible_record_ids(
            &state.core_pool,
            &runner_schema,
            &object.name_singular,
            &record_ids,
            ObjectRecordsOperationType::SoftDelete,
        )
        .await
        .map_err(runner_graphql_error)?;
        for record_id in record_ids {
            let can_read = readable.contains(&record_id);
            granted.insert(
                (object_metadata_id, record_id),
                effective_record_permissions(
                    can_read,
                    updatable.contains(&record_id),
                    deletable.contains(&record_id),
                    soft_deletable.contains(&record_id),
                ),
            );
        }
    }

    Ok(serialize_record_permission_results(
        &targets_in_order,
        &granted,
    ))
}

fn denied_record_permissions(targets: &[(Uuid, Uuid)]) -> Value {
    Value::Array(
        targets
            .iter()
            .map(|(object_metadata_id, record_id)| {
                json!({
                    "objectMetadataId": object_metadata_id,
                    "recordId": record_id,
                    "permissions": {
                        "canRead": false,
                        "canUpdate": false,
                        "canDelete": false,
                        "canSoftDelete": false
                    }
                })
            })
            .collect(),
    )
}

fn serialize_record_permission_results(
    targets: &[(Uuid, Uuid)],
    granted: &BTreeMap<(Uuid, Uuid), (bool, bool, bool, bool)>,
) -> Value {
    Value::Array(
        targets
            .iter()
            .map(|(object_metadata_id, record_id)| {
                let (can_read, can_update, can_delete, can_soft_delete) = granted
                    .get(&(*object_metadata_id, *record_id))
                    .copied()
                    .unwrap_or_default();
                json!({
                    "objectMetadataId": object_metadata_id,
                    "recordId": record_id,
                    "permissions": {
                        "canRead": can_read,
                        "canUpdate": can_update,
                        "canDelete": can_delete,
                        "canSoftDelete": can_soft_delete
                    }
                })
            })
            .collect(),
    )
}

fn effective_record_permissions(
    can_read: bool,
    can_update: bool,
    can_delete: bool,
    can_soft_delete: bool,
) -> (bool, bool, bool, bool) {
    (
        can_read,
        can_read && can_update,
        can_read && can_delete,
        can_read && can_soft_delete,
    )
}

async fn current_user(
    state: &AppState,
    auth: &AuthContext,
    selection: &[FieldSelection],
) -> Result<Value, GraphQlError> {
    let user_id = auth.user_id.ok_or_else(|| {
        GraphQlError::unauthenticated("Authentication required").with_sub_code("UNAUTHENTICATED")
    })?;
    let row = sqlx::query_as::<_, (Uuid, String, String, Option<String>, bool)>(
        "SELECT id, email, \"firstName\", \"lastName\", \"isEmailVerified\" \
         FROM core.\"user\" WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| GraphQlError::not_found("User was not found").with_sub_code("USER_NOT_FOUND"))?;
    let current_user_workspace = current_user_workspace_permissions_for_auth(state, auth)
        .await
        .map_err(GraphQlError::from)?;
    let mut record = json!({
        "id": row.0,
        "email": row.1,
        "firstName": row.2,
        "lastName": row.3,
        "isEmailVerified": row.4,
        "__typename": "User",
    });
    if let Some(workspace) = current_user_workspace {
        record["currentUserWorkspace"] = workspace;
    }

    Ok(project_record(
        &record,
        selection,
        "User",
        &RecordTypeNames::default(),
    ))
}

async fn current_workspace(
    state: &AppState,
    auth: &AuthContext,
    selection: &[FieldSelection],
) -> Result<Value, GraphQlError> {
    let workspace_id = auth.workspace_id.ok_or_else(|| {
        GraphQlError::unauthenticated("Authentication required").with_sub_code("UNAUTHENTICATED")
    })?;
    let row = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT id, \"displayName\", subdomain FROM core.\"workspace\" WHERE id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .ok_or_else(|| {
        GraphQlError::not_found("Workspace was not found").with_sub_code("WORKSPACE_NOT_FOUND")
    })?;
    let record = json!({
        "id": row.0,
        "displayName": row.1,
        "subdomain": row.2,
        "__typename": "Workspace",
    });

    Ok(project_record(
        &record,
        selection,
        "Workspace",
        &RecordTypeNames::default(),
    ))
}

fn schema_type(kind: &str, name: &str) -> Value {
    json!({ "kind": kind, "name": name })
}

fn named_type(name: &str) -> Value {
    schema_type("OBJECT", name)
}

fn non_null(inner: Value) -> Value {
    json!({
        "kind": "NON_NULL",
        "name": Value::Null,
        "ofType": inner,
    })
}

fn list(inner: Value) -> Value {
    json!({
        "kind": "LIST",
        "name": Value::Null,
        "ofType": inner,
    })
}

fn scalar_type(name: &str) -> Value {
    schema_type("SCALAR", name)
}

fn declared_scalar_type(field: &crate::metadata::flat::FlatFieldMetadata, name: &str) -> Value {
    if field.is_nullable {
        scalar_type(name)
    } else {
        non_null(scalar_type(name))
    }
}

fn declared_object_type(field: &crate::metadata::flat::FlatFieldMetadata, name: &str) -> Value {
    if field.is_nullable {
        named_type(name)
    } else {
        non_null(named_type(name))
    }
}

fn declared_enum_type(field: &crate::metadata::flat::FlatFieldMetadata, name: &str) -> Value {
    let spec = schema_type("ENUM", name);
    if field.is_nullable {
        spec
    } else {
        non_null(spec)
    }
}

fn field_entry(name: &str, type_value: Value) -> Value {
    json!({
        "name": name,
        "type": type_value,
        "args": [],
    })
}

fn input_value_entry(name: &str, type_value: Value) -> Value {
    json!({
        "name": name,
        "description": Value::Null,
        "defaultValue": Value::Null,
        "type": type_value,
    })
}

fn input_type_ref(type_name: &str) -> Value {
    if let Some(inner) = type_name.strip_suffix('!') {
        return non_null(input_type_ref(inner));
    }
    if let Some(inner) = type_name
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    {
        return list(input_type_ref(inner));
    }
    match type_name {
        "Boolean" | "Date" | "DateTime" | "Float" | "ID" | "Int" | "JSON" | "RawJson"
        | "String" | "UUID" => scalar_type(type_name),
        _ => named_type(type_name),
    }
}

fn input_object_spec(name: String, fields: Vec<(String, String)>) -> Value {
    let entries = fields
        .into_iter()
        .map(|(field_name, rendered)| {
            let mut entry = input_value_entry(&field_name, input_type_ref(&rendered));
            match super::schema::input_field_deprecation(&name, &field_name) {
                Some(reason) => {
                    entry["isDeprecated"] = json!(true);
                    entry["deprecationReason"] = json!(reason);
                }
                None => {
                    entry["isDeprecated"] = json!(false);
                    entry["deprecationReason"] = Value::Null;
                }
            }
            entry
        })
        .collect::<Vec<_>>();

    json!({
        "kind": "INPUT_OBJECT",
        "name": name,
        "inputFields": entries,
    })
}

fn core_filter_member_type_ref(rendered: &str) -> Value {
    if let Some(inner) = rendered.strip_suffix('!') {
        return non_null(core_filter_member_type_ref(inner));
    }
    if let Some(inner) = rendered
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    {
        return list(core_filter_member_type_ref(inner));
    }
    if rendered.ends_with("Enum") || rendered == "FilterIs" {
        return schema_type("ENUM", rendered);
    }
    if rendered.ends_with("Filter") || rendered.ends_with("FilterInput") {
        return schema_type("INPUT_OBJECT", rendered);
    }
    scalar_type(rendered)
}

fn core_filter_spec(shape: &super::schema::CoreTypeShape) -> Value {
    if shape.kind == "SCALAR" {
        return json!({
            "kind": shape.kind,
            "name": shape.name,
        });
    }
    let members = shape
        .members
        .iter()
        .map(|(name, rendered)| {
            let mut entry = input_value_entry(name, core_filter_member_type_ref(rendered));
            entry["isDeprecated"] = json!(false);
            entry["deprecationReason"] = Value::Null;
            entry
        })
        .collect::<Vec<_>>();
    json!({
        "kind": shape.kind,
        "name": shape.name,
        "inputFields": members,
    })
}

fn meta_type_ref(rendered: &str) -> Value {
    if let Some(inner) = rendered.strip_suffix('!') {
        return non_null(meta_type_ref(inner));
    }
    if let Some(inner) = rendered
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    {
        return list(meta_type_ref(inner));
    }
    match rendered {
        "__TypeKind" | "__DirectiveLocation" => schema_type("ENUM", rendered),
        _ => input_type_ref(rendered),
    }
}

fn meta_field(name: &str, rendered: &str, args: &[(&str, &str)]) -> Value {
    json!({
        "name": name,
        "type": meta_type_ref(rendered),
        "args": args
            .iter()
            .map(|(arg_name, arg_type)| {
                json!({
                    "name": arg_name,
                    "description": Value::Null,
                    "type": meta_type_ref(arg_type),
                    "defaultValue": "false",
                    "isDeprecated": false,
                    "deprecationReason": Value::Null,
                })
            })
            .collect::<Vec<_>>(),
    })
}

fn meta_enum_values(names: &[&str]) -> Vec<Value> {
    names
        .iter()
        .map(|name| {
            json!({
                "name": name,
                "description": Value::Null,
                "isDeprecated": false,
                "deprecationReason": Value::Null,
            })
        })
        .collect()
}

fn introspection_meta_specs() -> Vec<Value> {
    vec![
        json!({
            "kind": "OBJECT",
            "name": "__Schema",
            "fields": [
                meta_field("description", "String", &[]),
                meta_field("types", "[__Type!]!", &[]),
                meta_field("queryType", "__Type!", &[]),
                meta_field("mutationType", "__Type", &[]),
                meta_field("subscriptionType", "__Type", &[]),
                meta_field(
                    "directives",
                    "[__Directive!]!",
                    &[("includeDeprecated", "Boolean!")],
                ),
            ],
        }),
        json!({
            "kind": "OBJECT",
            "name": "__Type",
            "fields": [
                meta_field("kind", "__TypeKind!", &[]),
                meta_field("name", "String", &[]),
                meta_field("description", "String", &[]),
                meta_field("specifiedByURL", "String", &[]),
                meta_field("fields", "[__Field!]", &[("includeDeprecated", "Boolean")]),
                meta_field("interfaces", "[__Type!]", &[]),
                meta_field("possibleTypes", "[__Type!]", &[]),
                meta_field(
                    "enumValues",
                    "[__EnumValue!]",
                    &[("includeDeprecated", "Boolean")],
                ),
                meta_field(
                    "inputFields",
                    "[__InputValue!]",
                    &[("includeDeprecated", "Boolean")],
                ),
                meta_field("ofType", "__Type", &[]),
                meta_field("isOneOf", "Boolean", &[]),
            ],
        }),
        json!({
            "kind": "ENUM",
            "name": "__TypeKind",
            "enumValues": meta_enum_values(&[
                "SCALAR",
                "OBJECT",
                "INTERFACE",
                "UNION",
                "ENUM",
                "INPUT_OBJECT",
                "LIST",
                "NON_NULL",
            ]),
        }),
        json!({
            "kind": "OBJECT",
            "name": "__Field",
            "fields": [
                meta_field("name", "String!", &[]),
                meta_field("description", "String", &[]),
                meta_field(
                    "args",
                    "[__InputValue!]!",
                    &[("includeDeprecated", "Boolean")],
                ),
                meta_field("type", "__Type!", &[]),
                meta_field("isDeprecated", "Boolean!", &[]),
                meta_field("deprecationReason", "String", &[]),
            ],
        }),
        json!({
            "kind": "OBJECT",
            "name": "__InputValue",
            "fields": [
                meta_field("name", "String!", &[]),
                meta_field("description", "String", &[]),
                meta_field("type", "__Type!", &[]),
                meta_field("defaultValue", "String", &[]),
                meta_field("isDeprecated", "Boolean!", &[]),
                meta_field("deprecationReason", "String", &[]),
            ],
        }),
        json!({
            "kind": "OBJECT",
            "name": "__EnumValue",
            "fields": [
                meta_field("name", "String!", &[]),
                meta_field("description", "String", &[]),
                meta_field("isDeprecated", "Boolean!", &[]),
                meta_field("deprecationReason", "String", &[]),
            ],
        }),
        json!({
            "kind": "OBJECT",
            "name": "__Directive",
            "fields": [
                meta_field("name", "String!", &[]),
                meta_field("description", "String", &[]),
                meta_field("isRepeatable", "Boolean!", &[]),
                meta_field("locations", "[__DirectiveLocation!]!", &[]),
                meta_field(
                    "args",
                    "[__InputValue!]!",
                    &[("includeDeprecated", "Boolean")],
                ),
                meta_field("isDeprecated", "Boolean!", &[]),
                meta_field("deprecationReason", "String", &[]),
            ],
        }),
        json!({
            "kind": "ENUM",
            "name": "__DirectiveLocation",
            "enumValues": meta_enum_values(&[
                "QUERY",
                "MUTATION",
                "SUBSCRIPTION",
                "FIELD",
                "FRAGMENT_DEFINITION",
                "FRAGMENT_SPREAD",
                "INLINE_FRAGMENT",
                "VARIABLE_DEFINITION",
                "SCHEMA",
                "SCALAR",
                "OBJECT",
                "FIELD_DEFINITION",
                "ARGUMENT_DEFINITION",
                "INTERFACE",
                "UNION",
                "ENUM",
                "ENUM_VALUE",
                "INPUT_OBJECT",
                "INPUT_FIELD_DEFINITION",
                "DIRECTIVE_DEFINITION",
            ]),
        }),
    ]
}

fn schema_type_specs(schema: &WorkspaceSchema) -> Vec<Value> {
    let mut specs = Vec::new();

    specs.push(json!({
        "kind": "OBJECT",
        "name": "PageInfo",
        "fields": [
            field_entry("startCursor", scalar_type("ConnectionCursor")),
            field_entry("endCursor", scalar_type("ConnectionCursor")),
            field_entry("hasNextPage", non_null(scalar_type("Boolean"))),
            field_entry("hasPreviousPage", non_null(scalar_type("Boolean"))),
        ],
    }));

    specs.push(json!({
        "kind": "OBJECT",
        "name": "FileObject",
        "fields": [
            field_entry("fileId", non_null(scalar_type("UUID"))),
            field_entry("label", non_null(scalar_type("String"))),
            field_entry("extension", scalar_type("String")),
            field_entry("url", scalar_type("String")),
        ],
    }));

    specs.push(json!({
        "kind": "OBJECT",
        "name": "FileUploadTarget",
        "fields": [
            field_entry("fileId", non_null(scalar_type("UUID"))),
            field_entry("uploadUrl", non_null(scalar_type("String"))),
            field_entry("contentType", non_null(scalar_type("String"))),
            field_entry("expiresAt", non_null(scalar_type("DateTime"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "FileWithSignedUrl",
        "fields": [
            field_entry("id", non_null(scalar_type("UUID"))),
            field_entry("path", non_null(scalar_type("String"))),
            field_entry("size", non_null(scalar_type("Float"))),
            field_entry("createdAt", non_null(scalar_type("DateTime"))),
            field_entry("url", non_null(scalar_type("String"))),
        ],
    }));

    for name in ["Date", "DateTime", "JSON", "RawJson", "UUID"] {
        specs.push(json!({
            "kind": "SCALAR",
            "name": name,
        }));
    }

    specs.push(json!({
        "kind": "OBJECT",
        "name": "ActorContext",
        "fields": [
            field_entry("provider", scalar_type("String")),
            field_entry("applicationId", scalar_type("String")),
            field_entry("workflowId", scalar_type("String")),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "Actor",
        "fields": [
            field_entry("source", schema_type("ENUM", "ActorSourceEnum")),
            field_entry("workspaceMemberId", scalar_type("UUID")),
            field_entry("name", scalar_type("String")),
            field_entry("context", named_type("ActorContext")),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "FullName",
        "fields": [
            field_entry("firstName", scalar_type("String")),
            field_entry("lastName", scalar_type("String")),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "SecondaryLink",
        "fields": [
            field_entry("label", scalar_type("String")),
            field_entry("url", scalar_type("String")),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "Links",
        "fields": [
            field_entry("primaryLinkLabel", scalar_type("String")),
            field_entry("primaryLinkUrl", scalar_type("String")),
            field_entry("secondaryLinks", list(named_type("SecondaryLink"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "Emails",
        "fields": [
            field_entry("primaryEmail", scalar_type("String")),
            field_entry("additionalEmails", list(scalar_type("String"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "AdditionalPhone",
        "fields": [
            field_entry("number", scalar_type("String")),
            field_entry("callingCode", scalar_type("String")),
            field_entry("countryCode", scalar_type("String")),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "Phones",
        "fields": [
            field_entry("primaryPhoneNumber", scalar_type("String")),
            field_entry("primaryPhoneCountryCode", scalar_type("String")),
            field_entry("primaryPhoneCallingCode", scalar_type("String")),
            field_entry("additionalPhones", list(named_type("AdditionalPhone"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "Address",
        "fields": [
            field_entry("addressStreet1", scalar_type("String")),
            field_entry("addressStreet2", scalar_type("String")),
            field_entry("addressCity", scalar_type("String")),
            field_entry("addressPostcode", scalar_type("String")),
            field_entry("addressState", scalar_type("String")),
            field_entry("addressCountry", scalar_type("String")),
            field_entry("addressLat", scalar_type("BigFloat")),
            field_entry("addressLng", scalar_type("BigFloat")),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "Currency",
        "fields": [
            field_entry("amountMicros", scalar_type("BigFloat")),
            field_entry("currencyCode", scalar_type("String")),
        ],
    }));
    let mut rich_text_object_fields = vec![
        field_entry("blocknote", scalar_type("String")),
        field_entry("markdown", scalar_type("String")),
        field_entry("tiptap", scalar_type("String")),
    ];
    if let Some(reason) = super::schema::input_field_deprecation("RichText", "blocknote") {
        rich_text_object_fields[0]["isDeprecated"] = json!(true);
        rich_text_object_fields[0]["deprecationReason"] = json!(reason);
    }
    specs.push(json!({
        "kind": "OBJECT",
        "name": "RichText",
        "fields": rich_text_object_fields,
    }));

    let uuid_filter_fields = vec![
        input_value_entry("eq", scalar_type("UUID")),
        input_value_entry("gt", scalar_type("UUID")),
        input_value_entry("gte", scalar_type("UUID")),
        input_value_entry("in", list(scalar_type("UUID"))),
        input_value_entry("lt", scalar_type("UUID")),
        input_value_entry("lte", scalar_type("UUID")),
        input_value_entry("neq", scalar_type("UUID")),
        input_value_entry("is", schema_type("ENUM", "FilterIs")),
    ];
    specs.push(json!({
        "kind": "INPUT_OBJECT",
        "name": "UUIDFilter",
        "inputFields": uuid_filter_fields,
    }));

    let date_time_filter_fields = vec![
        input_value_entry("eq", scalar_type("DateTime")),
        input_value_entry("gt", scalar_type("DateTime")),
        input_value_entry("gte", scalar_type("DateTime")),
        input_value_entry("in", list(non_null(scalar_type("DateTime")))),
        input_value_entry("lt", scalar_type("DateTime")),
        input_value_entry("lte", scalar_type("DateTime")),
        input_value_entry("neq", scalar_type("DateTime")),
        input_value_entry("is", schema_type("ENUM", "FilterIs")),
        input_value_entry("gtField", scalar_type("String")),
        input_value_entry("gteField", scalar_type("String")),
        input_value_entry("ltField", scalar_type("String")),
        input_value_entry("lteField", scalar_type("String")),
    ];
    specs.push(json!({
        "kind": "INPUT_OBJECT",
        "name": "DateTimeFilter",
        "inputFields": date_time_filter_fields,
    }));

    let string_filter_fields = vec![
        input_value_entry("eq", scalar_type("String")),
        input_value_entry("gt", scalar_type("String")),
        input_value_entry("gte", scalar_type("String")),
        input_value_entry("in", list(non_null(scalar_type("String")))),
        input_value_entry("lt", scalar_type("String")),
        input_value_entry("lte", scalar_type("String")),
        input_value_entry("neq", scalar_type("String")),
        input_value_entry("startsWith", scalar_type("String")),
        input_value_entry("endsWith", scalar_type("String")),
        input_value_entry("like", scalar_type("String")),
        input_value_entry("ilike", scalar_type("String")),
        input_value_entry("regex", scalar_type("String")),
        input_value_entry("iregex", scalar_type("String")),
        input_value_entry("is", schema_type("ENUM", "FilterIs")),
    ];
    specs.push(json!({
        "kind": "INPUT_OBJECT",
        "name": "StringFilter",
        "inputFields": string_filter_fields,
    }));
    let mut rich_text_filter_input = input_object_spec(
        String::from("RichTextFilterInput"),
        vec![
            (String::from("blocknote"), String::from("StringFilter")),
            (String::from("markdown"), String::from("StringFilter")),
            (String::from("tiptap"), String::from("StringFilter")),
        ],
    );
    let rich_text_filter_fields = rich_text_filter_input["inputFields"]
        .as_array_mut()
        .expect("rich text filter input fields");
    for entry in rich_text_filter_fields.iter_mut() {
        entry["type"] = schema_type("INPUT_OBJECT", "StringFilter");
    }
    specs.push(rich_text_filter_input);
    specs.push(json!({
        "kind": "INPUT_OBJECT",
        "name": "ObjectRecordFilterInput",
        "inputFields": [
            input_value_entry(
                "and",
                list(schema_type("INPUT_OBJECT", "ObjectRecordFilterInput")),
            ),
            input_value_entry("not", schema_type("INPUT_OBJECT", "ObjectRecordFilterInput")),
            input_value_entry(
                "or",
                list(schema_type("INPUT_OBJECT", "ObjectRecordFilterInput")),
            ),
            input_value_entry("id", schema_type("INPUT_OBJECT", "UUIDFilter")),
            input_value_entry("createdAt", schema_type("INPUT_OBJECT", "DateTimeFilter")),
            input_value_entry("updatedAt", schema_type("INPUT_OBJECT", "DateTimeFilter")),
            input_value_entry("deletedAt", schema_type("INPUT_OBJECT", "DateTimeFilter")),
        ],
    }));
    specs.push(json!({
        "kind": "ENUM",
        "name": "FilterIs",
        "enumValues": [
            {"name": "NULL"},
            {"name": "NOT_NULL"},
        ],
    }));
    for shape in super::schema::CORE_FILTER_SHAPES {
        specs.push(core_filter_spec(shape));
    }
    specs.push(json!({
        "kind": "ENUM",
        "name": "DateGranularityEnum",
        "enumValues": [
            {"name": "DAY"}, {"name": "MONTH"}, {"name": "QUARTER"},
            {"name": "YEAR"}, {"name": "WEEK"}, {"name": "DAY_OF_THE_WEEK"},
            {"name": "MONTH_OF_THE_YEAR"}, {"name": "QUARTER_OF_THE_YEAR"}, {"name": "NONE"}
        ],
    }));
    specs.push(json!({
        "kind": "ENUM",
        "name": "FirstDayOfTheWeek",
        "enumValues": [{"name": "MONDAY"}, {"name": "SUNDAY"}, {"name": "SATURDAY"}],
    }));
    specs.push(json!({
        "kind": "ENUM",
        "name": "OrderByDirection",
        "enumValues": [
            {"name": "AscNullsFirst"}, {"name": "AscNullsLast"},
            {"name": "DescNullsFirst"}, {"name": "DescNullsLast"}
        ],
    }));
    specs.push(json!({
        "kind": "INPUT_OBJECT",
        "name": "GroupByDateGranularityInput",
        "inputFields": [
            input_value_entry("granularity", named_type("DateGranularityEnum")),
            input_value_entry("weekStartDay", named_type("FirstDayOfTheWeek")),
            input_value_entry("timeZone", scalar_type("String")),
        ],
    }));
    specs.push(json!({
        "kind": "INPUT_OBJECT",
        "name": "OrderByDateGranularityInput",
        "inputFields": [
            input_value_entry("orderBy", named_type("OrderByDirection")),
            input_value_entry("granularity", named_type("DateGranularityEnum")),
        ],
    }));
    for field_type in super::schema::group_by_composite_types(schema) {
        let type_name = super::schema::composite_type_name(field_type);
        specs.push(json!({
            "kind": "INPUT_OBJECT",
            "name": format!("{type_name}GroupByInput"),
            "inputFields": super::schema::composite_group_by_input_fields(field_type)
                .into_iter()
                .map(|(name, kind)| input_value_entry(&name, input_type_ref(&kind)))
                .collect::<Vec<_>>(),
        }));
        specs.push(json!({
            "kind": "INPUT_OBJECT",
            "name": format!("{type_name}OrderByInput"),
            "inputFields": super::schema::composite_order_by_input_fields(field_type)
                .into_iter()
                .map(|(name, kind)| input_value_entry(&name, input_type_ref(&kind)))
                .collect::<Vec<_>>(),
        }));
        for kind in [
            super::schema::RecordInputKind::Create,
            super::schema::RecordInputKind::Update,
        ] {
            specs.push(input_object_spec(
                format!("{type_name}{}Input", kind.suffix()),
                super::schema::composite_input_fields(field_type, kind),
            ));
        }
    }
    specs.push(json!({
        "kind": "SCALAR",
        "name": "BigFloat",
    }));
    specs.push(json!({
        "kind": "SCALAR",
        "name": "TSVector",
    }));
    specs.push(json!({
        "kind": "SCALAR",
        "name": "Position",
    }));
    let actor_source_values =
        crate::workspace_migrations::column_defs::composite_types::FIELD_ACTOR_SOURCE_OPTIONS
            .into_iter()
            .map(|value| json!({"name": value}))
            .collect::<Vec<_>>();
    specs.push(json!({
        "kind": "ENUM",
        "name": "ActorSourceEnum",
        "enumValues": actor_source_values,
    }));
    let share_access_levels = vec![
        json!({"name": "NONE"}),
        json!({"name": "READ"}),
        json!({"name": "READ_WRITE"}),
        json!({"name": "FULL"}),
    ];
    specs.push(json!({
        "kind": "ENUM",
        "name": "RecordShareAccessLevel",
        "enumValues": share_access_levels,
    }));
    specs.push(input_object_spec(
        String::from("ShareWithInput"),
        vec![
            (
                String::from("accessLevel"),
                String::from("RecordShareAccessLevel!"),
            ),
            (String::from("everyone"), String::from("Boolean")),
            (String::from("roleId"), String::from("UUID")),
            (String::from("workspaceMemberId"), String::from("UUID")),
        ],
    ));
    specs.push(input_object_spec(
        String::from("FileItemInput"),
        vec![
            (String::from("fileId"), String::from("UUID!")),
            (String::from("label"), String::from("String!")),
        ],
    ));
    specs.push(input_object_spec(
        String::from("SecondaryLinkInput"),
        vec![
            (String::from("label"), String::from("String")),
            (String::from("url"), String::from("String")),
        ],
    ));
    specs.push(input_object_spec(
        String::from("AdditionalPhoneInput"),
        vec![
            (String::from("callingCode"), String::from("String")),
            (String::from("countryCode"), String::from("String")),
            (String::from("number"), String::from("String")),
        ],
    ));
    specs.push(input_object_spec(
        String::from("ActorContextInput"),
        vec![(String::from("provider"), String::from("String"))],
    ));
    specs.push(json!({
        "kind": "INPUT_OBJECT",
        "name": "RecordTargetInput",
        "inputFields": [
            input_value_entry("objectMetadataId", non_null(scalar_type("UUID"))),
            input_value_entry("recordId", non_null(scalar_type("UUID"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "RecordPermissionsDTO",
        "fields": [
            field_entry("canRead", non_null(scalar_type("Boolean"))),
            field_entry("canUpdate", non_null(scalar_type("Boolean"))),
            field_entry("canDelete", non_null(scalar_type("Boolean"))),
            field_entry("canSoftDelete", non_null(scalar_type("Boolean"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "RecordPermissionsResult",
        "fields": [
            field_entry("objectMetadataId", non_null(scalar_type("UUID"))),
            field_entry("recordId", non_null(scalar_type("UUID"))),
            field_entry("permissions", non_null(named_type("RecordPermissionsDTO"))),
        ],
    }));

    specs.push(json!({
        "kind": "OBJECT",
        "name": "SearchRecord",
        "fields": [
            field_entry("recordId", non_null(scalar_type("UUID"))),
            field_entry("objectNameSingular", non_null(scalar_type("String"))),
            field_entry("objectLabelSingular", non_null(scalar_type("String"))),
            field_entry("label", non_null(scalar_type("String"))),
            field_entry("imageUrl", scalar_type("String")),
            field_entry("tsRankCD", non_null(scalar_type("Float"))),
            field_entry("tsRank", non_null(scalar_type("Float"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "SearchResultEdge",
        "fields": [
            field_entry("node", non_null(named_type("SearchRecord"))),
            field_entry("cursor", non_null(scalar_type("String"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "SearchResultPageInfo",
        "fields": [
            field_entry("endCursor", scalar_type("String")),
            field_entry("hasNextPage", non_null(scalar_type("Boolean"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "SearchResultConnection",
        "fields": [
            field_entry("edges", non_null(list(non_null(named_type("SearchResultEdge"))))),
            field_entry("pageInfo", non_null(named_type("SearchResultPageInfo"))),
        ],
    }));

    let mut search_field = field_entry("search", non_null(named_type("SearchResultConnection")));
    search_field["args"] = Value::Array(vec![
        input_value_entry("searchInput", non_null(scalar_type("String"))),
        input_value_entry("limit", non_null(scalar_type("Int"))),
        input_value_entry("after", scalar_type("String")),
        input_value_entry(
            "includedObjectNameSingulars",
            list(non_null(scalar_type("String"))),
        ),
        input_value_entry(
            "filter",
            schema_type("INPUT_OBJECT", "ObjectRecordFilterInput"),
        ),
        input_value_entry(
            "excludedObjectNameSingulars",
            list(non_null(scalar_type("String"))),
        ),
    ]);
    let mut record_permissions_field = field_entry(
        "recordPermissions",
        non_null(list(non_null(named_type("RecordPermissionsResult")))),
    );
    record_permissions_field["args"] = Value::Array(vec![input_value_entry(
        "targets",
        non_null(list(non_null(schema_type(
            "INPUT_OBJECT",
            "RecordTargetInput",
        )))),
    )]);
    let mut query_fields = vec![
        field_entry("currentWorkspace", non_null(named_type("Workspace"))),
        search_field,
        record_permissions_field,
    ];
    let mut mutation_fields = Vec::new();

    for object in schema.objects() {
        let singular = camel_case(&object.name_singular);
        let plural = camel_case(&object.name_plural);
        let type_name = pascal_case(&object.name_singular);
        let connection_name = format!("{type_name}Connection");

        let filter_type = format!("{type_name}FilterInput");
        let record_order_type = format!("{type_name}OrderByInput");
        let create_type = format!("{type_name}CreateInput");
        let update_type = format!("{type_name}UpdateInput");

        let mut plural_root = field_entry(&plural, non_null(named_type(&connection_name)));
        plural_root["args"] = Value::Array(vec![
            input_value_entry("first", scalar_type("Int")),
            input_value_entry("last", scalar_type("Int")),
            input_value_entry("offset", scalar_type("Int")),
            input_value_entry("before", scalar_type("String")),
            input_value_entry("after", scalar_type("String")),
            input_value_entry("filter", schema_type("INPUT_OBJECT", &filter_type)),
            input_value_entry(
                "orderBy",
                list(schema_type("INPUT_OBJECT", &record_order_type)),
            ),
        ]);
        query_fields.push(plural_root);

        let mut singular_root = field_entry(&singular, non_null(named_type(&type_name)));
        singular_root["args"] = Value::Array(vec![input_value_entry(
            "filter",
            non_null(schema_type("INPUT_OBJECT", &filter_type)),
        )]);
        query_fields.push(singular_root);
        let group_by_input_name = format!("{type_name}GroupByInput");
        let group_by_connection_name = format!("{type_name}GroupByConnection");
        let group_order_type = format!("{type_name}OrderByWithGroupByInput");
        let mut group_by_root = field_entry(
            &format!("{plural}GroupBy"),
            non_null(list(non_null(named_type(&group_by_connection_name)))),
        );
        group_by_root["args"] = Value::Array(vec![
            input_value_entry(
                "groupBy",
                non_null(list(non_null(schema_type(
                    "INPUT_OBJECT",
                    &group_by_input_name,
                )))),
            ),
            input_value_entry("filter", schema_type("INPUT_OBJECT", &filter_type)),
            input_value_entry(
                "orderBy",
                list(schema_type("INPUT_OBJECT", &group_order_type)),
            ),
            input_value_entry(
                "orderByForRecords",
                list(schema_type("INPUT_OBJECT", &record_order_type)),
            ),
            input_value_entry("viewId", scalar_type("UUID")),
            input_value_entry("limit", scalar_type("Int")),
            input_value_entry("offsetForRecords", scalar_type("Int")),
        ]);
        query_fields.push(group_by_root);
        if object.duplicate_criteria.is_some() {
            let mut duplicates = field_entry(
                &format!("{singular}Duplicates"),
                list(non_null(named_type(&connection_name))),
            );
            duplicates["args"] = Value::Array(vec![
                input_value_entry("ids", list(scalar_type("UUID"))),
                input_value_entry(
                    "data",
                    list(schema_type(
                        "INPUT_OBJECT",
                        &format!("{type_name}CreateInput"),
                    )),
                ),
            ]);
            query_fields.push(duplicates);
        }

        let singular_pascal = pascal_case(&object.name_singular);
        let plural_pascal = pascal_case(&object.name_plural);

        let mut create_one = field_entry(
            &format!("create{singular_pascal}"),
            non_null(named_type(&type_name)),
        );
        create_one["args"] = Value::Array(vec![
            input_value_entry("data", non_null(schema_type("INPUT_OBJECT", &create_type))),
            input_value_entry("upsert", scalar_type("Boolean")),
            input_value_entry(
                "shareWith",
                list(non_null(schema_type("INPUT_OBJECT", "ShareWithInput"))),
            ),
        ]);
        mutation_fields.push(create_one);

        let mut update_one = field_entry(
            &format!("update{singular_pascal}"),
            non_null(named_type(&type_name)),
        );
        update_one["args"] = Value::Array(vec![
            input_value_entry("id", non_null(scalar_type("UUID"))),
            input_value_entry("data", non_null(schema_type("INPUT_OBJECT", &update_type))),
        ]);
        mutation_fields.push(update_one);

        for prefix in ["delete", "destroy", "restore"] {
            let mut singular_mutation = field_entry(
                &format!("{prefix}{singular_pascal}"),
                non_null(named_type(&type_name)),
            );
            singular_mutation["args"] =
                Value::Array(vec![input_value_entry("id", non_null(scalar_type("UUID")))]);
            mutation_fields.push(singular_mutation);

            let mut bulk_mutation = field_entry(
                &format!("{prefix}{plural_pascal}"),
                list(non_null(named_type(&type_name))),
            );
            bulk_mutation["args"] = Value::Array(vec![input_value_entry(
                "filter",
                non_null(schema_type("INPUT_OBJECT", &filter_type)),
            )]);
            mutation_fields.push(bulk_mutation);
        }

        let mut create_many = field_entry(
            &format!("create{plural_pascal}"),
            non_null(list(non_null(named_type(&type_name)))),
        );
        create_many["args"] = Value::Array(vec![
            input_value_entry(
                "data",
                non_null(list(non_null(schema_type("INPUT_OBJECT", &create_type)))),
            ),
            input_value_entry("upsert", scalar_type("Boolean")),
            input_value_entry(
                "shareWith",
                list(non_null(schema_type("INPUT_OBJECT", "ShareWithInput"))),
            ),
        ]);
        mutation_fields.push(create_many);

        let mut update_many = field_entry(
            &format!("update{plural_pascal}"),
            list(non_null(named_type(&type_name))),
        );
        update_many["args"] = Value::Array(vec![
            input_value_entry("data", non_null(schema_type("INPUT_OBJECT", &update_type))),
            input_value_entry(
                "filter",
                non_null(schema_type("INPUT_OBJECT", &filter_type)),
            ),
        ]);
        mutation_fields.push(update_many);
        let mut merge = field_entry(
            &format!("merge{plural_pascal}"),
            non_null(named_type(&type_name)),
        );
        merge["args"] = Value::Array(vec![
            input_value_entry("ids", non_null(list(non_null(scalar_type("UUID"))))),
            input_value_entry("conflictPriorityIndex", non_null(scalar_type("Int"))),
            input_value_entry("dryRun", scalar_type("Boolean")),
        ]);
        merge["args"][2]["defaultValue"] = Value::String(String::from("false"));
        mutation_fields.push(merge);
    }

    let mut create_file_upload =
        field_entry("createFileUpload", non_null(named_type("FileUploadTarget")));
    create_file_upload["args"] = Value::Array(vec![
        input_value_entry("filename", non_null(scalar_type("String"))),
        input_value_entry("size", non_null(scalar_type("Float"))),
        input_value_entry("fileFolder", non_null(scalar_type("String"))),
        input_value_entry("fieldMetadataId", scalar_type("String")),
        input_value_entry("fieldMetadataUniversalIdentifier", scalar_type("String")),
    ]);
    mutation_fields.push(create_file_upload);
    let mut complete_file_upload = field_entry(
        "completeFileUpload",
        non_null(named_type("FileWithSignedUrl")),
    );
    complete_file_upload["args"] = Value::Array(vec![input_value_entry(
        "fileId",
        non_null(scalar_type("String")),
    )]);
    mutation_fields.push(complete_file_upload);
    let mut abort_file_upload = field_entry("abortFileUpload", non_null(scalar_type("Boolean")));
    abort_file_upload["args"] = Value::Array(vec![input_value_entry(
        "fileId",
        non_null(scalar_type("String")),
    )]);
    mutation_fields.push(abort_file_upload);

    specs.push(json!({
        "kind": "OBJECT",
        "name": "ObjectRecordsPermissions",
        "fields": [
            field_entry("objectMetadataId", non_null(scalar_type("UUID"))),
            field_entry("canCreateAllRecords", non_null(scalar_type("Boolean"))),
            field_entry("canReadAllRecords", non_null(scalar_type("Boolean"))),
            field_entry("canUpdateAllRecords", non_null(scalar_type("Boolean"))),
            field_entry("canSoftDeleteAllRecords", non_null(scalar_type("Boolean"))),
            field_entry("canDestroyAllRecords", non_null(scalar_type("Boolean"))),
            field_entry("unreadableFields", non_null(list(scalar_type("UUID")))),
            field_entry("uneditableFields", non_null(list(scalar_type("UUID")))),
            field_entry("rowLevelRecordsPermissions", list(named_type("RowLevelRecordsPermissions"))),
            field_entry("canReadSomeRecords", non_null(scalar_type("Boolean"))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "RowLevelRecordsPermissions",
        "fields": [
            field_entry("ruleId", non_null(scalar_type("UUID"))),
            field_entry("canCreateRecords", non_null(scalar_type("Boolean"))),
            field_entry("canReadRecords", non_null(scalar_type("Boolean"))),
            field_entry("canUpdateRecords", non_null(scalar_type("Boolean"))),
            field_entry("canSoftDeleteRecords", non_null(scalar_type("Boolean"))),
            field_entry("canDestroyRecords", non_null(scalar_type("Boolean"))),
            field_entry("predicates", non_null(list(scalar_type("JSON")))),
            field_entry("predicateGroups", non_null(list(scalar_type("JSON")))),
            field_entry("unreadableFields", non_null(list(scalar_type("UUID")))),
            field_entry("uneditableFields", non_null(list(scalar_type("UUID")))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "UserWorkspace",
        "fields": [
            field_entry("id", non_null(scalar_type("UUID"))),
            field_entry("permissionFlags", list(scalar_type("String"))),
            field_entry("objectRecordsPermissions", list(non_null(named_type("ObjectRecordsPermissions")))),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "User",
        "fields": [
            field_entry("id", non_null(scalar_type("UUID"))),
            field_entry("firstName", non_null(scalar_type("String"))),
            field_entry("lastName", non_null(scalar_type("String"))),
            field_entry("email", non_null(scalar_type("String"))),
            field_entry("isEmailVerified", non_null(scalar_type("Boolean"))),
            field_entry("currentUserWorkspace", named_type("UserWorkspace")),
        ],
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "Query",
        "fields": query_fields,
    }));
    specs.push(json!({
        "kind": "OBJECT",
        "name": "Mutation",
        "fields": mutation_fields,
    }));

    for object in schema.objects() {
        let type_name = pascal_case(&object.name_singular);
        let mut fields = vec![field_entry("id", non_null(scalar_type("UUID")))];

        for field in schema.fields(&object.name_singular) {
            if field.name == "id"
                || super::schema::core_relation_field_kind(field)
                    == super::schema::CoreRelationFieldKind::MorphHead
            {
                continue;
            }
            let output_type = match field.field_type {
                FieldMetadataType::Relation => {
                    let relation_type = field
                        .settings
                        .as_ref()
                        .and_then(|settings| settings.get("relationType"))
                        .and_then(Value::as_str);

                    if relation_type == Some("ONE_TO_MANY") {
                        named_type(&format!("{}Connection", relation_target(schema, field)))
                    } else {
                        named_type(&relation_target(schema, field))
                    }
                }
                FieldMetadataType::Uuid => scalar_type("UUID"),
                FieldMetadataType::Boolean => non_null(scalar_type("Boolean")),
                FieldMetadataType::Numeric => declared_scalar_type(field, "BigFloat"),
                FieldMetadataType::MorphRelation => {
                    let target = relation_target(schema, field);
                    if target == "JSON" {
                        scalar_type("JSON")
                    } else {
                        named_type(&target)
                    }
                }
                FieldMetadataType::Number => {
                    let data_type = field
                        .settings
                        .as_ref()
                        .and_then(|settings| settings.get("dataType"))
                        .and_then(Value::as_str);
                    match data_type {
                        Some("int") => declared_scalar_type(field, "Int"),
                        Some("bigint") => declared_scalar_type(field, "BigFloat"),
                        _ => declared_scalar_type(field, "Float"),
                    }
                }
                FieldMetadataType::Rating => scalar_type("Float"),
                FieldMetadataType::Position => declared_scalar_type(field, "Position"),
                FieldMetadataType::DateTime => declared_scalar_type(field, "DateTime"),
                FieldMetadataType::TsVector => scalar_type("TSVector"),
                FieldMetadataType::RawJson => declared_scalar_type(field, "JSON"),
                FieldMetadataType::Actor => declared_object_type(field, "Actor"),
                FieldMetadataType::FullName => declared_object_type(field, "FullName"),
                FieldMetadataType::Links => declared_object_type(field, "Links"),
                FieldMetadataType::Emails => declared_object_type(field, "Emails"),
                FieldMetadataType::Phones => declared_object_type(field, "Phones"),
                FieldMetadataType::Address => declared_object_type(field, "Address"),
                FieldMetadataType::Currency => declared_object_type(field, "Currency"),
                FieldMetadataType::RichText => declared_object_type(field, "RichText"),
                FieldMetadataType::Array | FieldMetadataType::MultiSelect => {
                    list(non_null(scalar_type("String")))
                }
                FieldMetadataType::Files => list(named_type("FileObject")),
                FieldMetadataType::Select => declared_enum_type(
                    field,
                    &super::schema::record_enum_type_name(&object.name_singular, &field.name),
                ),
                _ => scalar_type(graphql_scalar_name(field.field_type)),
            };

            fields.push(field_entry(&field.name, output_type));
        }

        for (name, rendered) in
            super::schema::relation_scalar_siblings(schema.fields(&object.name_singular))
        {
            fields.push(field_entry(&name, input_type_ref(rendered)));
        }

        specs.push(json!({
            "kind": "OBJECT",
            "name": type_name,
            "fields": fields,
        }));

        let edge_name = format!("{type_name}Edge");
        let connection_name = format!("{type_name}Connection");
        specs.push(json!({
            "kind": "OBJECT",
            "name": edge_name,
            "fields": [
                field_entry("node", non_null(named_type(&type_name))),
                field_entry("cursor", non_null(scalar_type("Cursor"))),
            ],
        }));
        let mut connection_fields = vec![field_entry("totalCount", scalar_type("Int"))];
        connection_fields.extend(
            super::schema::group_by_aggregate_output_fields(schema.fields(&object.name_singular))
                .into_iter()
                .skip(1)
                .map(|(name, scalar)| field_entry(&name, scalar_type(scalar))),
        );
        connection_fields.push(field_entry("edges", list(non_null(named_type(&edge_name)))));
        connection_fields.push(field_entry("pageInfo", non_null(named_type("PageInfo"))));
        specs.push(json!({
            "kind": "OBJECT",
            "name": connection_name,
            "fields": connection_fields,
        }));
        let mut group_by_fields = vec![field_entry("totalCount", scalar_type("Int"))];
        group_by_fields.extend(
            super::schema::group_by_aggregate_output_fields(schema.fields(&object.name_singular))
                .into_iter()
                .skip(1)
                .map(|(name, scalar)| field_entry(&name, scalar_type(scalar))),
        );
        group_by_fields.push(field_entry("edges", list(non_null(named_type(&edge_name)))));
        group_by_fields.push(field_entry("pageInfo", non_null(named_type("PageInfo"))));
        group_by_fields.push(field_entry(
            "groupByDimensionValues",
            non_null(scalar_type("JSON")),
        ));
        specs.push(json!({
            "kind": "OBJECT",
            "name": format!("{type_name}GroupByConnection"),
            "fields": group_by_fields,
        }));
        let filter_fields =
            super::schema::group_by_filter_input_fields(schema, &object.name_singular)
                .into_iter()
                .map(|(name, kind)| input_value_entry(&name, input_type_ref(&kind)))
                .collect::<Vec<_>>();
        specs.push(json!({
            "kind": "INPUT_OBJECT",
            "name": format!("{type_name}FilterInput"),
            "inputFields": filter_fields,
        }));
        specs.push(json!({
            "kind": "INPUT_OBJECT",
            "name": format!("{type_name}GroupByInput"),
            "inputFields": super::schema::group_by_input_fields(
                schema,
                &object.name_singular,
            )
                .into_iter()
                .map(|(name, kind)| input_value_entry(&name, input_type_ref(&kind)))
                .collect::<Vec<_>>(),
        }));
        let aggregate_order_name = format!("{type_name}OrderByWithGroupByAggregateInput");
        specs.push(json!({
            "kind": "INPUT_OBJECT",
            "name": aggregate_order_name,
            "inputFields": super::schema::group_by_aggregate_output_fields(
                schema.fields(&object.name_singular),
            )
                .into_iter()
                .map(|(name, _)| input_value_entry(&name, named_type("OrderByDirection")))
                .collect::<Vec<_>>(),
        }));
        specs.push(json!({
            "kind": "INPUT_OBJECT",
            "name": format!("{type_name}OrderByWithGroupByInput"),
            "inputFields": std::iter::once(input_value_entry(
                "aggregate",
                named_type(&aggregate_order_name),
            ))
            .chain(
                super::schema::group_by_order_dimension_fields(
                    schema,
                    &object.name_singular,
                )
                .into_iter()
                .map(|(name, kind)| input_value_entry(&name, input_type_ref(&kind))),
            )
            .collect::<Vec<_>>(),
        }));
        specs.push(json!({
            "kind": "INPUT_OBJECT",
            "name": format!("{type_name}OrderByInput"),
            "inputFields": super::schema::order_by_input_fields(schema, &object.name_singular)
                .into_iter()
                .map(|(name, kind)| input_value_entry(&name, input_type_ref(&kind)))
                .collect::<Vec<_>>(),
        }));
        for field in schema.fields(&object.name_singular) {
            if field.field_type == FieldMetadataType::Select {
                let enum_name =
                    super::schema::record_enum_type_name(&object.name_singular, &field.name);
                let enum_values = super::schema::record_enum_options(field)
                    .into_iter()
                    .map(|value| json!({"name": value}))
                    .collect::<Vec<_>>();
                specs.push(json!({
                    "kind": "ENUM",
                    "name": enum_name,
                    "enumValues": enum_values,
                }));
            }
            if field.is_unique && super::schema::is_composite_input_type(field.field_type) {
                specs.push(input_object_spec(
                    super::schema::record_composite_where_input_name(
                        &object.name_singular,
                        &field.name,
                    ),
                    super::schema::composite_where_input_fields(field.field_type),
                ));
            }
        }
        for kind in [
            super::schema::RecordInputKind::Create,
            super::schema::RecordInputKind::Update,
        ] {
            specs.push(input_object_spec(
                format!("{type_name}{}Input", kind.suffix()),
                super::schema::record_input_fields(schema, &object.name_singular, kind),
            ));
        }
        specs.push(input_object_spec(
            format!("{type_name}RelationInput"),
            super::schema::record_relation_input_fields(&object.name_singular),
        ));
        specs.push(input_object_spec(
            format!("{type_name}ConnectInput"),
            super::schema::record_connect_input_fields(&object.name_singular),
        ));
        specs.push(input_object_spec(
            format!("{type_name}WhereUniqueInput"),
            super::schema::record_where_unique_fields(schema, &object.name_singular),
        ));
    }

    for scalar in ["String", "Boolean", "Int", "Float", "ID"] {
        specs.push(schema_type("SCALAR", scalar));
    }
    specs.extend(introspection_meta_specs());

    specs
}

fn relation_target(
    schema: &WorkspaceSchema,
    field: &crate::metadata::flat::FlatFieldMetadata,
) -> String {
    field
        .relation_target_object_metadata_id
        .and_then(|target_id| {
            schema
                .objects()
                .iter()
                .find(|object| object.id == target_id)
        })
        .map(|object| pascal_case(&object.name_singular))
        .unwrap_or_else(|| String::from("JSON"))
}

fn graphql_scalar_name(field_type: FieldMetadataType) -> &'static str {
    match field_type {
        FieldMetadataType::Uuid => "UUID",
        FieldMetadataType::Boolean => "Boolean",
        FieldMetadataType::Numeric => "BigFloat",
        FieldMetadataType::Number | FieldMetadataType::Rating => "Float",
        FieldMetadataType::Position => "Position",
        FieldMetadataType::TsVector => "TSVector",
        FieldMetadataType::Date => "Date",
        FieldMetadataType::DateTime => "DateTime",
        FieldMetadataType::RawJson => "JSON",
        _ => "String",
    }
}

fn introspection_value(field: &FieldSelection, schema: &WorkspaceSchema) -> Value {
    match field.name.as_str() {
        "__schema" => introspect_schema(&field.selection, schema),
        "__type" => {
            let name = field
                .argument("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            introspect_type(
                schema_type_specs(schema)
                    .into_iter()
                    .find(|spec| spec.get("name").and_then(Value::as_str) == Some(name))
                    .as_ref(),
                &field.selection,
            )
        }
        _ => Value::Null,
    }
}

fn introspect_schema(selections: &[FieldSelection], schema: &WorkspaceSchema) -> Value {
    let specs = schema_type_specs(schema);
    let mut output = Map::new();

    for selection in selections {
        let value = match selection.name.as_str() {
            "queryType" => introspect_type(
                specs
                    .iter()
                    .find(|spec| spec.get("name").and_then(Value::as_str) == Some("Query")),
                &selection.selection,
            ),
            "mutationType" => introspect_type(
                specs
                    .iter()
                    .find(|spec| spec.get("name").and_then(Value::as_str) == Some("Mutation")),
                &selection.selection,
            ),
            "subscriptionType" => Value::Null,
            "types" => Value::Array(
                specs
                    .iter()
                    .map(|spec| introspect_type(Some(spec), &selection.selection))
                    .collect(),
            ),
            "directives" => Value::Array(
                builtin_directive_specs()
                    .iter()
                    .map(|spec| introspect_directive(spec, &selection.selection))
                    .collect(),
            ),
            _ => Value::Null,
        };

        output.insert(selection.response_key().to_string(), value);
    }

    Value::Object(output)
}

fn directive_arg_spec(
    name: &str,
    description: &str,
    type_name: &str,
    default_value: Value,
) -> Value {
    json!({
        "name": name,
        "description": description,
        "defaultValue": default_value,
        "isDeprecated": false,
        "deprecationReason": Value::Null,
        "type": input_type_ref(type_name),
    })
}

fn directive_spec(name: &str, description: &str, locations: &[&str], args: Vec<Value>) -> Value {
    json!({
        "name": name,
        "description": description,
        "isRepeatable": false,
        "locations": locations,
        "args": args,
    })
}

fn builtin_directive_specs() -> Vec<Value> {
    vec![
        directive_spec(
            "include",
            "Directs the executor to include this field or fragment only when the `if` argument is true.",
            &["FIELD", "FRAGMENT_SPREAD", "INLINE_FRAGMENT"],
            vec![directive_arg_spec(
                "if",
                "Included when true.",
                "Boolean!",
                Value::Null,
            )],
        ),
        directive_spec(
            "skip",
            "Directs the executor to skip this field or fragment when the `if` argument is true.",
            &["FIELD", "FRAGMENT_SPREAD", "INLINE_FRAGMENT"],
            vec![directive_arg_spec(
                "if",
                "Skipped when true.",
                "Boolean!",
                Value::Null,
            )],
        ),
        directive_spec(
            "deprecated",
            "Marks an element of a GraphQL schema as no longer supported.",
            &[
                "FIELD_DEFINITION",
                "ARGUMENT_DEFINITION",
                "INPUT_FIELD_DEFINITION",
                "ENUM_VALUE",
                "DIRECTIVE_DEFINITION",
            ],
            vec![directive_arg_spec(
                "reason",
                "Explains why this element was deprecated, usually also including a suggestion for how to access supported similar data. Formatted using the Markdown syntax, as specified by [CommonMark](https://commonmark.org/).",
                "String",
                json!("\"No longer supported\""),
            )],
        ),
        directive_spec(
            "specifiedBy",
            "Exposes a URL that specifies the behavior of this scalar.",
            &["SCALAR"],
            vec![directive_arg_spec(
                "url",
                "The URL that specifies the behavior of this scalar.",
                "String!",
                Value::Null,
            )],
        ),
        directive_spec(
            "oneOf",
            "Indicates exactly one field must be supplied and this field must not be `null`.",
            &["INPUT_OBJECT"],
            vec![],
        ),
    ]
}

fn introspect_directive(spec: &Value, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();

    for selection in selections {
        let key = selection.response_key().to_string();
        let value = match selection.name.as_str() {
            "name" => spec.get("name").cloned().unwrap_or(Value::Null),
            "description" => spec.get("description").cloned().unwrap_or(Value::Null),
            "isRepeatable" => spec
                .get("isRepeatable")
                .cloned()
                .unwrap_or(Value::Bool(false)),
            "locations" => spec
                .get("locations")
                .cloned()
                .unwrap_or_else(|| Value::Array(vec![])),
            "args" => spec
                .get("args")
                .and_then(Value::as_array)
                .map(|args| {
                    args.iter()
                        .map(|arg| introspect_input_value(arg, &selection.selection))
                        .collect::<Vec<_>>()
                })
                .map(Value::Array)
                .unwrap_or_else(|| Value::Array(vec![])),
            _ => Value::Null,
        };

        output.insert(key, value);
    }

    Value::Object(output)
}

fn introspect_type(spec: Option<&Value>, selections: &[FieldSelection]) -> Value {
    let Some(spec) = spec else {
        return Value::Null;
    };

    if selections.is_empty() {
        return Value::Object(
            spec.get("name")
                .and_then(Value::as_str)
                .map(|name| {
                    Map::from_iter([(String::from("name"), Value::String(name.to_string()))])
                })
                .unwrap_or_default(),
        );
    }

    let mut output = Map::new();

    for selection in selections {
        let key = selection.response_key().to_string();
        let value = match selection.name.as_str() {
            "kind" => spec.get("kind").cloned().unwrap_or(Value::Null),
            "name" => spec.get("name").cloned().unwrap_or(Value::Null),
            "description" => Value::Null,
            "fields" => spec
                .get("fields")
                .and_then(Value::as_array)
                .map(|fields| {
                    fields
                        .iter()
                        .map(|field| introspect_field(field, &selection.selection))
                        .collect::<Vec<_>>()
                })
                .map(Value::Array)
                .unwrap_or(Value::Null),
            "args" => Value::Array(vec![]),
            "interfaces" => Value::Array(vec![]),
            "possibleTypes" => spec
                .get("kind")
                .filter(|kind| kind.as_str() == Some("UNION"))
                .and_then(|_| spec.get("name"))
                .and_then(Value::as_str)
                .and_then(|name| union_member_types(name))
                .map(|members| {
                    members
                        .iter()
                        .map(|member| {
                            introspect_type(
                                Some(&json!({ "kind": "OBJECT", "name": member })),
                                &selection.selection,
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .map(Value::Array)
                .unwrap_or(Value::Null),
            "enumValues" => spec
                .get("enumValues")
                .and_then(Value::as_array)
                .map(|values| {
                    values
                        .iter()
                        .map(|value| introspect_enum_value(value, &selection.selection))
                        .collect::<Vec<_>>()
                })
                .map(Value::Array)
                .unwrap_or(Value::Null),
            "inputFields" => spec
                .get("inputFields")
                .and_then(Value::as_array)
                .map(|fields| {
                    fields
                        .iter()
                        .map(|field| introspect_input_value(field, &selection.selection))
                        .collect::<Vec<_>>()
                })
                .map(Value::Array)
                .unwrap_or(Value::Null),
            "ofType" => spec
                .get("ofType")
                .map(|inner| introspect_type(Some(inner), &selection.selection))
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };

        output.insert(key, value);
    }

    Value::Object(output)
}

fn introspect_field(field: &Value, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();

    for selection in selections {
        let key = selection.response_key().to_string();
        let value = match selection.name.as_str() {
            "name" => field.get("name").cloned().unwrap_or(Value::Null),
            "description" => Value::Null,
            "type" => field
                .get("type")
                .map(|type_value| introspect_type(Some(type_value), &selection.selection))
                .unwrap_or(Value::Null),
            "args" => field
                .get("args")
                .and_then(Value::as_array)
                .map(|args| {
                    args.iter()
                        .map(|arg| introspect_input_value(arg, &selection.selection))
                        .collect::<Vec<_>>()
                })
                .map(Value::Array)
                .unwrap_or_else(|| Value::Array(vec![])),
            "isDeprecated" => field
                .get("isDeprecated")
                .cloned()
                .unwrap_or(Value::Bool(false)),
            "deprecationReason" => field
                .get("deprecationReason")
                .cloned()
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };

        output.insert(key, value);
    }

    Value::Object(output)
}

fn introspect_input_value(value: &Value, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();

    for selection in selections {
        let key = selection.response_key().to_string();
        let value = match selection.name.as_str() {
            "name" => value.get("name").cloned().unwrap_or(Value::Null),
            "description" => value.get("description").cloned().unwrap_or(Value::Null),
            "defaultValue" => value.get("defaultValue").cloned().unwrap_or(Value::Null),
            "type" => value
                .get("type")
                .map(|type_value| introspect_type(Some(type_value), &selection.selection))
                .unwrap_or(Value::Null),
            "isDeprecated" => value
                .get("isDeprecated")
                .cloned()
                .unwrap_or(Value::Bool(false)),
            "deprecationReason" => value
                .get("deprecationReason")
                .cloned()
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };

        output.insert(key, value);
    }

    Value::Object(output)
}

fn introspect_enum_value(value: &Value, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();
    let entry = value.clone();

    for selection in selections {
        let key = selection.response_key().to_string();
        let value = match selection.name.as_str() {
            "name" => entry.get("name").cloned().unwrap_or(Value::Null),
            "description" => Value::Null,
            "isDeprecated" => entry
                .get("isDeprecated")
                .cloned()
                .unwrap_or(Value::Bool(false)),
            "deprecationReason" => entry
                .get("deprecationReason")
                .cloned()
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };

        output.insert(key, value);
    }

    Value::Object(output)
}

fn unused_schema_helpers(schema: &WorkspaceSchema) -> HashMap<String, Vec<String>> {
    HashMap::from_iter([(String::from("query"), schema.query_root_fields())])
}

fn unused_camel_marker(value: &str) -> String {
    camel_case(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::api::graphql::parse_request;
    use crate::metadata::flat::FlatFieldMetadata;
    use crate::metadata::flat::FlatObjectMetadata;
    use crate::metadata::flat::FlatWorkspaceMaps;
    use crate::query::runner::test_support;
    use crate::query::runner::test_support::runner_schema;
    use crate::query::runner::test_support::seeded_workspace;
    use axum::http::Method;
    use std::collections::HashMap;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    use tokio::net::TcpListener;
    use tokio::sync::mpsc::UnboundedReceiver;
    use tokio::sync::oneshot;

    fn field_without_args(name: &str) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    #[test]
    fn required_id_reports_the_reference_missing_argument_envelope() {
        let value =
            serde_json::to_value(required_id(&field_without_args("destroyPerson")).unwrap_err())
                .unwrap();

        assert_eq!(
            value["message"],
            json!("Missing required argument: \"id\" (UUID)")
        );
        assert_eq!(value["extensions"]["code"], json!("BAD_USER_INPUT"));
        assert_eq!(value["extensions"]["subCode"], json!("INVALID_QUERY_INPUT"));
        assert_eq!(
            value["extensions"]["userFriendlyMessage"],
            json!("An error occurred.")
        );
    }

    #[test]
    fn required_object_reports_the_reference_missing_argument_envelope() {
        let value = serde_json::to_value(
            required_object(&field_without_args("createPerson"), "data").unwrap_err(),
        )
        .unwrap();

        assert_eq!(
            value["message"],
            json!("Missing required argument: \"data\" (object)")
        );
        assert_eq!(value["extensions"]["code"], json!("BAD_USER_INPUT"));
        assert_eq!(value["extensions"]["subCode"], json!("INVALID_QUERY_INPUT"));
        assert_eq!(
            value["extensions"]["userFriendlyMessage"],
            json!("An error occurred.")
        );
    }

    #[tokio::test]
    async fn core_subscription_answers_bare_not_configured_error_without_data() {
        let response = subscription_not_configured_response(&axum::http::HeaderMap::new());
        assert_eq!(response.status(), axum::http::StatusCode::OK);

        let bytes = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();

        assert!(
            body.get("data").is_none(),
            "subscription error must omit data"
        );
        let first = &body["errors"][0];
        assert_eq!(
            first["message"],
            json!("Schema is not configured to execute subscription operation.")
        );
        assert!(
            first.get("extensions").is_none(),
            "subscription error must not carry an extensions object"
        );
    }

    fn event_test_auth() -> AuthContext {
        AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(Uuid::new_v4()),
            workspace_id: None,
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    fn drain_record_events(receiver: &mut UnboundedReceiver<Value>) -> Vec<Value> {
        let mut events = Vec::new();
        while let Ok(event) = receiver.try_recv() {
            events.push(event);
        }
        events
    }

    fn assert_sse_actions(events: &[Value], expected: &[&str], record_count: usize) {
        let actions = events
            .iter()
            .flat_map(|event| {
                event["objectRecordEventsWithQueryIds"]
                    .as_array()
                    .into_iter()
                    .flatten()
            })
            .map(|event| {
                assert_eq!(event["queryIds"], json!(["bulk-company-query"]));
                event["objectRecordEvent"]["action"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string()
            })
            .collect::<Vec<_>>();
        let mut actual = actions;
        actual.sort();
        let mut expected = expected
            .iter()
            .flat_map(|action| std::iter::repeat_n((*action).to_string(), record_count))
            .collect::<Vec<_>>();
        expected.sort();
        assert_eq!(actual, expected);
    }

    async fn read_test_webhook_request(socket: &mut tokio::net::TcpStream) -> Vec<u8> {
        let mut received = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            let read = socket.read(&mut buffer).await.unwrap();
            if read == 0 {
                break;
            }
            received.extend_from_slice(&buffer[..read]);
            let Some(header_end) = received
                .windows(4)
                .position(|window| window == b"\r\n\r\n")
                .map(|index| index + 4)
            else {
                continue;
            };
            let headers = String::from_utf8_lossy(&received[..header_end]).to_ascii_lowercase();
            let body_length = headers
                .lines()
                .find_map(|line| line.strip_prefix("content-length:"))
                .and_then(|value| value.trim().parse::<usize>().ok())
                .unwrap_or_default();
            if received.len() >= header_end + body_length {
                break;
            }
        }
        received
    }

    fn group_by_schema() -> WorkspaceSchema {
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let person_id = Uuid::new_v4();
        let fields = [
            ("subject", FieldMetadataType::Text),
            ("text", FieldMetadataType::Text),
            ("createdAt", FieldMetadataType::DateTime),
            ("name", FieldMetadataType::FullName),
            ("currency", FieldMetadataType::Currency),
        ]
        .into_iter()
        .map(|(name, field_type)| FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type,
            name: name.to_string(),
            label: name.to_string(),
            ..Default::default()
        })
        .collect::<Vec<_>>();
        let relation_field = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type: FieldMetadataType::Relation,
            name: String::from("person"),
            label: String::from("person"),
            settings: Some(json!({"relationType": "MANY_TO_ONE"})),
            relation_target_object_metadata_id: Some(person_id),
            ..Default::default()
        };
        let person_fields = [FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: person_id,
            field_type: FieldMetadataType::Text,
            name: String::from("name"),
            label: String::from("name"),
            ..Default::default()
        }];
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            universal_identifier: String::from("message-object"),
            name_singular: String::from("message"),
            name_plural: String::from("messages"),
            field_ids: fields
                .iter()
                .map(|field| field.id.to_string())
                .chain(std::iter::once(relation_field.id.to_string()))
                .collect(),
            ..Default::default()
        };
        let person = FlatObjectMetadata {
            id: person_id,
            workspace_id,
            universal_identifier: String::from("person-object"),
            name_singular: String::from("person"),
            name_plural: String::from("people"),
            field_ids: person_fields
                .iter()
                .map(|field| field.id.to_string())
                .collect(),
            ..Default::default()
        };
        let mut maps = FlatWorkspaceMaps::default();
        for field in fields.iter().chain(std::iter::once(&relation_field)) {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        for field in &person_fields {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        maps.object_metadata_maps.add(
            object.id.to_string(),
            object.clone(),
            object.universal_identifier.clone(),
            workspace_id.to_string(),
        );
        maps.object_metadata_maps.add(
            person.id.to_string(),
            person.clone(),
            person.universal_identifier.clone(),
            workspace_id.to_string(),
        );

        WorkspaceSchema::build(&maps)
    }

    fn group_by_field(arguments: Vec<(String, Value)>) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: String::from("messagesGroupBy"),
            line: 1,
            column: 1,
            arguments,
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    fn core_selected(field: &FieldSelection, kind: OperationKind) -> SelectedOperation {
        SelectedOperation {
            kind,
            field: field.clone(),
            arg_lits: Vec::new(),
        }
    }

    async fn core_query(
        state: &AppState,
        workspace_id: Uuid,
        schema: &WorkspaceSchema,
        maps: &crate::metadata::flat::FlatWorkspaceMaps,
        auth: &AuthContext,
        field: &FieldSelection,
    ) -> Result<Value, GraphQlError> {
        core_operation(
            state,
            workspace_id,
            schema,
            maps,
            auth,
            &core_selected(field, OperationKind::Query),
            &Value::Null,
        )
        .await
    }

    fn core_field(name: &str, arguments: &[(&str, Value)]) -> FieldSelection {
        core_field_with_selection(name, arguments, &[])
    }

    fn core_field_with_selection(
        name: &str,
        arguments: &[(&str, Value)],
        selections: &[&str],
    ) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: arguments
                .iter()
                .map(|(key, value)| (String::from(*key), value.clone()))
                .collect(),
            selection: selections
                .iter()
                .map(|selection| FieldSelection {
                    alias: None,
                    name: selection.to_string(),
                    line: 1,
                    column: 1,
                    arguments: Vec::new(),
                    selection: Vec::new(),
                    spreads: Vec::new(),
                    type_condition: None,
                })
                .collect(),
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    #[tokio::test]
    async fn direct_file_upload_graphql_mutations_deny_without_permission_and_create_no_rows() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded upload authorization workspace");
        let (application_id, role_id): (Uuid, Uuid) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\", \"defaultRoleId\" \
             FROM core.workspace WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("workspace application and role");
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("file-upload-{}@example.test", user_id.simple()))
            .execute(&seeded.state.core_pool)
            .await
            .expect("upload authorization user");
        let user_workspace_id = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("upload authorization membership");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(seeded.workspace_id)
        .bind(role_id)
        .bind(user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("upload authorization role target");

        let auth = AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let before = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM core.file WHERE \"workspaceId\" = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("file count before denied requests");
        let maps = load_flat_maps(&seeded.state, seeded.workspace_id)
            .await
            .expect("workspace maps");
        let schema = WorkspaceSchema::build(&maps);

        let create = core_field(
            "createFileUpload",
            &[
                ("filename", json!("contract.pdf")),
                ("size", json!(12.0)),
                ("fileFolder", json!("files-field")),
                ("fieldMetadataId", json!(Uuid::new_v4().to_string())),
            ],
        );
        let create_error = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &auth,
            &create,
        )
        .await
        .expect_err("create upload is forbidden without UPLOAD_FILE");
        let complete = core_field(
            "completeFileUpload",
            &[("fileId", json!(Uuid::new_v4().to_string()))],
        );
        let complete_error = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &auth,
            &complete,
        )
        .await
        .expect_err("complete upload is forbidden without UPLOAD_FILE");
        let abort = core_field(
            "abortFileUpload",
            &[("fileId", json!(Uuid::new_v4().to_string()))],
        );
        let abort_error = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &auth,
            &abort,
        )
        .await
        .expect_err("aborting an upload is forbidden without UPLOAD_FILE");

        for error in [create_error, complete_error, abort_error] {
            assert_eq!(error.code, crate::metadata::api::errors::FORBIDDEN);
            assert_eq!(error.extensions["subCode"], "PERMISSION_DENIED");
        }
        let after = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM core.file WHERE \"workspaceId\" = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("file count after denied requests");
        assert_eq!(after, before);
    }

    #[tokio::test]
    async fn answer_tool_call_mutations_reach_the_ai_resolver_on_the_core_plane() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded answer tool call workspace");
        let (role_id, application_id) = crate::ai::access::db_tests::fixture_role(&seeded).await;
        let caller =
            crate::ai::access::db_tests::seed_caller(&seeded, role_id, application_id).await;
        let auth = crate::ai::access::db_tests::auth(&seeded, &caller);
        let maps = load_flat_maps(&seeded.state, seeded.workspace_id)
            .await
            .expect("answer tool call workspace maps");
        let schema = WorkspaceSchema::build(&maps);
        let thread_id = Uuid::new_v4().to_string();
        let input = json!({
            "threadId": thread_id,
            "toolCallId": "call-1",
            "response": {"selectedOptionIndices": [1]},
        });
        let literal = parse_request_lenient(GraphqlRequestBody {
            query: Some(format!(
                "mutation {{ answerToolCall(input: {{threadId: \"{thread_id}\", \
                 toolCallId: \"call-1\", response: {{selectedOptionIndices: [1]}}}}) {{ streamId }} }}"
            )),
            operation_name: None,
            variables: None,
            extensions: None,
        })
        .expect("parsing the literal answer mutation");
        let variable = parse_request_lenient(GraphqlRequestBody {
            query: Some(String::from(
                "mutation ($input: AnswerToolCallInput!) { answerToolCall(input: $input) { streamId } }",
            )),
            operation_name: None,
            variables: Some(json!({"input": input})),
            extensions: None,
        })
        .expect("parsing the variable answer mutation");

        for (label, request) in [("literal", &literal), ("variable", &variable)] {
            let selected = select_operation(request)
                .unwrap_or_else(|error| panic!("selecting the {label} answer mutation: {error:?}"));

            assert_eq!(
                classify_root(&selected.field.name, &schema),
                RootClassification::Core,
                "{label} answer tool call classifies as a core root"
            );

            let error = core_operation(
                &seeded.state,
                seeded.workspace_id,
                &schema,
                &maps,
                &auth,
                &selected,
                &request.variables,
            )
            .await
            .expect_err("an unknown tool call is refused by the resolver");

            assert_eq!(
                error.code,
                crate::metadata::api::errors::NOT_FOUND,
                "{label} answer tool call: {:?}",
                error.message
            );
            assert_eq!(
                error.extensions["subCode"],
                crate::ai::errors::TOOL_CALL_NOT_FOUND,
                "{label} answer tool call: {:?}",
                error.message
            );
            assert_eq!(
                error.message,
                crate::ai::errors::TOOL_CALL_NOT_FOUND_MESSAGE,
                "{label} answer tool call"
            );
        }

        let query_request = parse_request_lenient(GraphqlRequestBody {
            query: Some(format!(
                "query {{ answerToolCall(input: {{threadId: \"{thread_id}\", toolCallId: \"call-1\", \
                 response: {{selectedOptionIndices: [1]}}}}) {{ streamId }} }}"
            )),
            operation_name: None,
            variables: None,
            extensions: None,
        })
        .expect("parsing the answer query");
        let query_selected =
            select_operation(&query_request).expect("selecting the answer query operation");
        let query_kind = core_operation(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &auth,
            &query_selected,
            &Value::Null,
        )
        .await
        .expect_err("answer tool call is not a query root");

        assert_eq!(
            query_kind.code,
            crate::metadata::api::errors::GRAPHQL_VALIDATION_FAILED
        );
        assert_eq!(
            query_kind.message,
            "Cannot query field \"answerToolCall\" on type \"Query\"."
        );

        let literal_selected =
            select_operation(&literal).expect("selecting the literal answer mutation again");
        let mut memberless = auth.clone();
        memberless.workspace_member_id = None;
        let memberless_error = core_operation(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &memberless,
            &literal_selected,
            &literal.variables,
        )
        .await
        .expect_err("a token without a workspace member never reaches the tool call");

        assert_eq!(
            memberless_error.extensions["subCode"],
            crate::ai::errors::THREAD_NOT_FOUND,
            "a member-less token is refused before the resolver: {:?}",
            memberless_error.message
        );

        let rows = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{}\".\"{}\"",
            seeded.schema_name,
            crate::ai::turns::MESSAGE_TABLE
        )))
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("agent message rows after the refused answers");

        assert_eq!(rows, 0);
    }

    async fn source_type_application(
        state: &crate::state::AppState,
        workspace_id: Uuid,
        role_id: Uuid,
        name: &str,
        source_type: &str,
    ) -> Uuid {
        let application_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.application \
             (id, \"universalIdentifier\", name, \"sourcePath\", \"workspaceId\", \"sourceType\", \
              \"requestedRoleId\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(application_id)
        .bind(application_id)
        .bind(name)
        .bind(name)
        .bind(workspace_id)
        .bind(source_type)
        .bind(role_id)
        .execute(&state.core_pool)
        .await
        .expect("application row");
        application_id
    }

    fn upload_field(folder: &str, filename: &str) -> FieldSelection {
        core_field_with_selection(
            "createFileUpload",
            &[
                ("filename", json!(filename)),
                ("size", json!(12.0)),
                ("fileFolder", json!(folder)),
            ],
            &["fileId"],
        )
    }

    async fn tarball_caller(
        state: &crate::state::AppState,
        workspace_id: Uuid,
        role_id: Uuid,
        source_type: &str,
    ) -> AuthContext {
        let application_id = source_type_application(
            state,
            workspace_id,
            role_id,
            &format!("tarball-{source_type}"),
            source_type,
        )
        .await;
        let mut auth = upload_member(
            state,
            workspace_id,
            role_id,
            application_id,
            "app-tarball-caller",
        )
        .await;
        auth.application = Some(crate::auth::middleware::ApplicationIdentity {
            application_id,
            application_authorization_id: None,
            universal_identifier: Some(format!("api-token-{application_id}")),
            name: None,
        });
        auth
    }

    #[tokio::test]
    async fn the_app_tarball_upload_denies_a_scoped_calling_application() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let mut seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded app tarball workspace");
        let storage_root =
            std::env::temp_dir().join(format!("nudge-upload-tarball-{}", Uuid::new_v4()));
        let mut config = (*seeded.state.config).clone();
        config.storage_local_path = storage_root.clone();
        seeded.state.config = std::sync::Arc::new(config);
        let (application_id, role_id): (Uuid, Uuid) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\", \"defaultRoleId\" \
             FROM core.workspace WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("workspace application and role");
        let flag_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"permissionFlag\" \
             (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \
              \"permissionType\") \
             VALUES ($1, $2, $3, $4, 'UPLOAD_FILE', 'Upload files', 'TOOL')",
        )
        .bind(flag_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(Uuid::new_v4())
        .execute(&seeded.state.core_pool)
        .await
        .expect("upload permission flag");
        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \
              \"permissionFlagId\") \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(role_id)
        .bind(seeded.workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(flag_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("granting the upload flag to the role");
        let maps = load_flat_maps(&seeded.state, seeded.workspace_id)
            .await
            .expect("workspace maps");
        let schema = WorkspaceSchema::build(&maps);
        let scoped = tarball_caller(&seeded.state, seeded.workspace_id, role_id, "local").await;
        let oauth_only =
            tarball_caller(&seeded.state, seeded.workspace_id, role_id, "oauth-only").await;
        let denied = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &scoped,
            &upload_field("app-tarball", "bundle.tar.gz"),
        )
        .await
        .expect_err("a scoped calling application may not upload an application tarball");
        assert_eq!(denied.code, crate::metadata::api::errors::FORBIDDEN);
        assert_eq!(denied.extensions["subCode"], "PERMISSION_DENIED");
        assert_eq!(
            denied.message, "Entity performing the request does not have permission",
            "expected the tarball upload rule to deny, not the application role lookup"
        );
        let picture = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &scoped,
            &upload_field("core-picture", "avatar.png"),
        )
        .await
        .expect("the same scoped application keeps every other file folder");
        assert!(picture["fileId"].is_string());
        let allowed = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &oauth_only,
            &upload_field("app-tarball", "bundle.tar.gz"),
        )
        .await
        .expect("an oauth-only calling application uploads like the member it acts for");
        assert!(allowed["fileId"].is_string());
        let tarball_rows = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM core.file WHERE \"workspaceId\" = $1 AND path LIKE 'app-tarball/%'",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("app-tarball rows");
        assert_eq!(
            tarball_rows, 1,
            "only the request that passes the guard may store a row"
        );

        sqlx::query(
            "DELETE FROM core.file WHERE \"workspaceId\" = $1 AND path LIKE 'app-tarball/%'",
        )
        .bind(seeded.workspace_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("clearing app-tarball rows");
        sqlx::query("DELETE FROM core.application WHERE \"workspaceId\" = $1 AND id != $2")
            .bind(seeded.workspace_id)
            .bind(
                sqlx::query_scalar::<_, Uuid>(
                    "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
                )
                .bind(seeded.workspace_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("workspace application"),
            )
            .execute(&seeded.state.core_pool)
            .await
            .expect("clearing test applications");
        let _ = std::fs::remove_dir_all(&storage_root);
        test_support::drop_workspace(&seeded).await;
    }

    async fn files_field_row(
        state: &crate::state::AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        status: &str,
        is_temporary: bool,
    ) -> Uuid {
        let file_id = Uuid::new_v4();
        let mime_type = match status {
            "PENDING" => "application/octet-stream",
            _ => "application/pdf",
        };
        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings, \
              \"contentSha256\") \
             VALUES ($1, 12, $2, $3, $4, $5, $6::core.file_status_enum, \
                     CASE WHEN $7 THEN '{\"isTemporaryFile\": true, \"toDelete\": false}'::jsonb \
                          ELSE '{\"isTemporaryFile\": false, \"toDelete\": false}'::jsonb END, NULL)",
        )
        .bind(file_id)
        .bind(workspace_id)
        .bind(application_id)
        .bind(format!("files-field/{file_id}.pdf"))
        .bind(mime_type)
        .bind(status)
        .bind(is_temporary)
        .execute(&state.core_pool)
        .await
        .expect("inserting a files-field row");
        file_id
    }

    #[tokio::test]
    async fn the_abort_file_upload_graphql_mutation_cancels_unattached_files_only() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded cancellation workspace");
        let (application_id, role_id): (Uuid, Uuid) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\", \"defaultRoleId\" \
             FROM core.workspace WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("workspace application and role");
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("file-cancel-{}@example.test", user_id.simple()))
            .execute(&seeded.state.core_pool)
            .await
            .expect("cancellation user");
        let user_workspace_id = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("cancellation membership");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(seeded.workspace_id)
        .bind(role_id)
        .bind(user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("cancellation role target");
        let flag_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"permissionFlag\" \
             (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \
              \"permissionType\") \
             VALUES ($1, $2, $3, $4, 'UPLOAD_FILE', 'Upload files', 'TOOL')",
        )
        .bind(flag_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(Uuid::new_v4())
        .execute(&seeded.state.core_pool)
        .await
        .expect("upload permission flag");
        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \
              \"permissionFlagId\") \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(role_id)
        .bind(seeded.workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(flag_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("granting the upload flag to the role");

        let auth = AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let pending = files_field_row(
            &seeded.state,
            seeded.workspace_id,
            application_id,
            "PENDING",
            true,
        )
        .await;
        let temporary = files_field_row(
            &seeded.state,
            seeded.workspace_id,
            application_id,
            "UPLOADED",
            true,
        )
        .await;
        let attached = files_field_row(
            &seeded.state,
            seeded.workspace_id,
            application_id,
            "UPLOADED",
            false,
        )
        .await;

        let maps = load_flat_maps(&seeded.state, seeded.workspace_id)
            .await
            .expect("workspace maps");
        let schema = WorkspaceSchema::build(&maps);

        for file_id in [pending, temporary] {
            let cancelled = core_query(
                &seeded.state,
                seeded.workspace_id,
                &schema,
                &maps,
                &auth,
                &core_field("abortFileUpload", &[("fileId", json!(file_id.to_string()))]),
            )
            .await
            .expect("an authorized member cancels their own upload");
            assert_eq!(cancelled, Value::Bool(true));
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.file WHERE id = $1")
                    .bind(file_id)
                    .fetch_one(&seeded.state.core_pool)
                    .await
                    .expect("counting the cancelled row"),
                0
            );
        }

        let attached_error = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &auth,
            &core_field(
                "abortFileUpload",
                &[("fileId", json!(attached.to_string()))],
            ),
        )
        .await
        .expect_err("a file already attached to a record is not cancellable");
        assert_eq!(attached_error.extensions["subCode"], "BAD_REQUEST");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.file WHERE id = $1")
                .bind(attached)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("counting the attached row"),
            1
        );

        let foreign = core_query(
            &seeded.state,
            Uuid::new_v4(),
            &schema,
            &maps,
            &auth,
            &core_field(
                "abortFileUpload",
                &[("fileId", json!(attached.to_string()))],
            ),
        )
        .await
        .expect_err("another workspace cannot cancel the upload");
        assert_eq!(foreign.extensions["subCode"], "FILE_NOT_FOUND");
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.file WHERE id = $1")
                .bind(attached)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("counting the row after a foreign cancellation"),
            1
        );
    }

    #[tokio::test]
    async fn the_abort_file_upload_graphql_mutation_denies_a_co_workers_upload() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let mut seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded principal workspace");
        let storage_root =
            std::env::temp_dir().join(format!("nudge-upload-owner-{}", Uuid::new_v4()));
        let mut config = (*seeded.state.config).clone();
        config.storage_local_path = storage_root.clone();
        seeded.state.config = std::sync::Arc::new(config);
        let (application_id, role_id): (Uuid, Uuid) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\", \"defaultRoleId\" \
             FROM core.workspace WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("workspace application and role");
        let flag_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"permissionFlag\" \
             (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \
              \"permissionType\") \
             VALUES ($1, $2, $3, $4, 'UPLOAD_FILE', 'Upload files', 'TOOL')",
        )
        .bind(flag_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(Uuid::new_v4())
        .execute(&seeded.state.core_pool)
        .await
        .expect("upload permission flag");
        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \
              \"permissionFlagId\") \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(role_id)
        .bind(seeded.workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(flag_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("granting the upload flag to the role");
        let owner = upload_member(
            &seeded.state,
            seeded.workspace_id,
            role_id,
            application_id,
            "upload-owner",
        )
        .await;
        let co_worker = upload_member(
            &seeded.state,
            seeded.workspace_id,
            role_id,
            application_id,
            "upload-co-worker",
        )
        .await;

        let field_metadata_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.\"fieldMetadata\" WHERE \"workspaceId\" = $1 LIMIT 1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("a field the upload can be declared against");
        let maps = load_flat_maps(&seeded.state, seeded.workspace_id)
            .await
            .expect("workspace maps");
        let schema = WorkspaceSchema::build(&maps);

        let created = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &owner,
            &core_field_with_selection(
                "createFileUpload",
                &[
                    ("filename", json!("quote.txt")),
                    ("size", json!(9.0)),
                    ("fileFolder", json!("files-field")),
                    ("fieldMetadataId", json!(field_metadata_id.to_string())),
                ],
                &["fileId"],
            ),
        )
        .await
        .expect("an authorized member declares an upload");
        let file_id = created["fileId"]
            .as_str()
            .expect("the create response carries the file id")
            .to_string();
        let file_uuid = Uuid::parse_str(&file_id).expect("the file id is a uuid");
        assert_eq!(
            sqlx::query_scalar::<_, Option<String>>(
                "SELECT settings->>'uploader' FROM core.file WHERE id = $1",
            )
            .bind(file_uuid)
            .fetch_one(&seeded.state.core_pool)
            .await
            .expect("reading the persisted uploader"),
            Some(format!("user:{}", owner.user_id.expect("owner identity"))),
            "creation records the principal that declared the upload"
        );

        let refused = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &co_worker,
            &core_field("abortFileUpload", &[("fileId", json!(file_id.clone()))]),
        )
        .await
        .expect_err("a co-worker with UPLOAD_FILE cannot cancel someone else's upload");
        assert_eq!(refused.extensions["subCode"], "FILE_NOT_FOUND");
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM core.file WHERE id = $1 AND \"deletedAt\" IS NULL",
            )
            .bind(file_uuid)
            .fetch_one(&seeded.state.core_pool)
            .await
            .expect("counting the untouched upload"),
            1
        );

        let cancelled = core_query(
            &seeded.state,
            seeded.workspace_id,
            &schema,
            &maps,
            &owner,
            &core_field("abortFileUpload", &[("fileId", json!(file_id.clone()))]),
        )
        .await
        .expect("the uploader cancels their own upload");

        assert_eq!(cancelled, Value::Bool(true));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.file WHERE id = $1")
                .bind(file_uuid)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("counting the cancelled upload"),
            0
        );
        let _ = std::fs::remove_dir_all(&storage_root);
    }

    async fn upload_member(
        state: &AppState,
        workspace_id: Uuid,
        role_id: Uuid,
        application_id: Uuid,
        label: &str,
    ) -> AuthContext {
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("{label}-{}@example.test", user_id.simple()))
            .execute(&state.core_pool)
            .await
            .expect("member row");
        let user_workspace_id = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("membership row");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(workspace_id)
        .bind(role_id)
        .bind(user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("role target row");

        AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    #[test]
    fn the_core_credential_errors_carry_the_measured_reference_shape() {
        let missing = auth_error(&AuthError::missing_authentication_token()).to_json();
        assert_eq!(missing["message"], "Authentication required");
        assert_eq!(missing["extensions"]["code"], "UNAUTHENTICATED");
        assert_eq!(missing["extensions"]["subCode"], "UNAUTHENTICATED");
        assert_eq!(missing["extensions"]["userFriendlyMessage"]["id"], "z+7x/s");
        assert_eq!(
            missing["extensions"]["userFriendlyMessage"]["message"],
            "You must be authenticated to perform this action."
        );

        let garbage = auth_error(&AuthError::unauthenticated("Token invalid.")).to_json();
        assert_eq!(garbage["message"], "Token invalid.");
        assert_eq!(garbage["extensions"]["code"], "UNAUTHENTICATED");
        assert_eq!(garbage["extensions"]["userFriendlyMessage"]["id"], "z+7x/s");

        let wrong_type = auth_error(&AuthError::invalid_jwt_token_type("Token invalid.")).to_json();
        assert_eq!(wrong_type["message"], "Token invalid.");
        assert_eq!(wrong_type["extensions"]["code"], "UNAUTHENTICATED");
        assert_eq!(wrong_type["extensions"]["subCode"], "UNAUTHENTICATED");
        assert_eq!(
            wrong_type["extensions"]["userFriendlyMessage"]["id"],
            "z+7x/s"
        );
        assert_eq!(
            wrong_type["extensions"]["userFriendlyMessage"]["message"],
            "You must be authenticated to perform this action."
        );
    }

    #[test]
    fn search_locale_header_normalization_matches_upstream() {
        assert_eq!(normalize_locale(None), "en");
        assert_eq!(normalize_locale(Some("fr")), "fr-FR");
        assert_eq!(normalize_locale(Some("FR-fr")), "fr-FR");
        assert_eq!(normalize_locale(Some(" fr ")), "fr-FR");
        assert_eq!(normalize_locale(Some("pt")), "pt-BR");
        assert_eq!(normalize_locale(Some("sr")), "sr-Cyrl");
        assert_eq!(normalize_locale(Some("zh-HK")), "zh-CN");
        assert_eq!(normalize_locale(Some("unknown")), "en");

        let mut headers = HeaderMap::new();
        headers.insert("x-locale", "vi".parse().expect("locale header"));
        assert_eq!(
            normalize_locale(headers.get("x-locale").and_then(|v| v.to_str().ok())),
            "vi-VN"
        );
    }

    fn files_field_schema() -> WorkspaceSchema {
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let field = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type: FieldMetadataType::Files,
            name: String::from("attachments"),
            label: String::from("attachments"),
            ..Default::default()
        };
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            universal_identifier: String::from("note-object"),
            name_singular: String::from("note"),
            name_plural: String::from("notes"),
            field_ids: vec![field.id.to_string()],
            ..Default::default()
        };
        let mut maps = FlatWorkspaceMaps::default();
        maps.field_metadata_maps.add(
            field.id.to_string(),
            field.clone(),
            field.id.to_string(),
            workspace_id.to_string(),
        );
        maps.object_metadata_maps.add(
            object.id.to_string(),
            object.clone(),
            object.universal_identifier.clone(),
            workspace_id.to_string(),
        );

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn introspection_declares_the_upstream_file_object_output_shape() {
        let specs = schema_type_specs(&files_field_schema());
        let file_object = specs
            .iter()
            .find(|spec| spec["name"] == "FileObject")
            .expect("FileObject type");
        let fields = file_object["fields"].as_array().expect("file fields");
        let type_of = |name: &str| {
            fields
                .iter()
                .find(|entry| entry["name"] == name)
                .and_then(|entry| entry.get("type"))
                .cloned()
                .expect("field type")
        };

        assert_eq!(file_object["kind"], "OBJECT");
        assert_eq!(type_of("fileId")["kind"], "NON_NULL");
        assert_eq!(type_of("fileId")["ofType"]["kind"], "SCALAR");
        assert_eq!(type_of("fileId")["ofType"]["name"], "UUID");
        assert_eq!(type_of("label")["kind"], "NON_NULL");
        assert_eq!(type_of("label")["ofType"]["name"], "String");
        assert_eq!(type_of("extension")["kind"], "SCALAR");
        assert_eq!(type_of("url")["kind"], "SCALAR");

        let note = specs
            .iter()
            .find(|spec| spec["name"] == "Note")
            .expect("Note type");
        let attachments = note["fields"]
            .as_array()
            .expect("note fields")
            .iter()
            .find(|entry| entry["name"] == "attachments")
            .expect("attachments field");

        assert_eq!(attachments["type"]["kind"], "LIST");
        assert_eq!(attachments["type"]["ofType"]["kind"], "OBJECT");
        assert_eq!(attachments["type"]["ofType"]["name"], "FileObject");
    }

    fn relation_sibling_schema() -> WorkspaceSchema {
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let target_id = Uuid::new_v4();
        let many_to_one = || json!({"relationType": "MANY_TO_ONE"});
        let mut fields = Vec::new();
        for (name, field_type, settings, is_nullable) in [
            ("title", FieldMetadataType::Text, None, false),
            (
                "assignee",
                FieldMetadataType::Relation,
                Some(many_to_one()),
                true,
            ),
            (
                "thread",
                FieldMetadataType::Relation,
                Some(many_to_one()),
                false,
            ),
            (
                "comments",
                FieldMetadataType::Relation,
                Some(json!({"relationType": "ONE_TO_MANY"})),
                true,
            ),
        ] {
            fields.push(FlatFieldMetadata {
                id: Uuid::new_v4(),
                object_metadata_id: object_id,
                workspace_id,
                field_type,
                name: name.to_string(),
                label: name.to_string(),
                settings,
                is_nullable,
                relation_target_object_metadata_id: Some(target_id),
                ..Default::default()
            });
        }

        let mut maps = FlatWorkspaceMaps::default();
        for field in &fields {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            universal_identifier: String::from("task-object"),
            name_singular: String::from("task"),
            name_plural: String::from("tasks"),
            field_ids: fields.iter().map(|field| field.id.to_string()).collect(),
            ..Default::default()
        };
        maps.object_metadata_maps.add(
            object.id.to_string(),
            object.clone(),
            object.universal_identifier.clone(),
            workspace_id.to_string(),
        );

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn introspection_declares_the_relation_scalar_siblings_of_an_object() {
        let specs = schema_type_specs(&relation_sibling_schema());
        let task = specs
            .iter()
            .find(|spec| spec["name"] == "Task")
            .expect("Task type");
        let fields = task["fields"].as_array().expect("task fields");
        let sibling = |name: &str| fields.iter().find(|entry| entry["name"] == name);

        assert_eq!(
            sibling("assigneeId").expect("optional sibling")["type"]["kind"],
            "SCALAR"
        );
        assert_eq!(
            sibling("assigneeId").expect("optional sibling")["type"]["name"],
            "ID"
        );
        assert_eq!(
            sibling("threadId").expect("required sibling")["type"]["kind"],
            "NON_NULL"
        );
        assert_eq!(
            sibling("threadId").expect("required sibling")["type"]["ofType"]["name"],
            "ID"
        );
        assert!(
            sibling("commentsId").is_none(),
            "a ONE_TO_MANY relation has no scalar sibling upstream"
        );
        assert!(
            sibling("assignee").is_some(),
            "the relation object field stays declared"
        );
    }

    fn morph_head_schema() -> WorkspaceSchema {
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let company_id = Uuid::new_v4();
        let person_id = Uuid::new_v4();
        let opportunity_id = Uuid::new_v4();
        let morph_id = Uuid::new_v4();
        let many_to_one = || json!({"relationType": "MANY_TO_ONE"});
        let morph_children = ["targetCompany", "targetPerson", "targetOpportunity"];
        let mut fields = Vec::new();

        for (name, field_type, target) in [
            ("company", FieldMetadataType::Relation, Some(company_id)),
            ("target", FieldMetadataType::MorphRelation, None),
            (
                "targetCompany",
                FieldMetadataType::MorphRelation,
                Some(company_id),
            ),
            (
                "targetPerson",
                FieldMetadataType::MorphRelation,
                Some(person_id),
            ),
            (
                "targetOpportunity",
                FieldMetadataType::MorphRelation,
                Some(opportunity_id),
            ),
        ] {
            let mut field = FlatFieldMetadata {
                id: Uuid::new_v4(),
                object_metadata_id: object_id,
                workspace_id,
                field_type,
                name: name.to_string(),
                label: name.to_string(),
                settings: Some(many_to_one()),
                relation_target_object_metadata_id: target,
                ..Default::default()
            };
            if name == "target" {
                field.universal_identifier = morph_id.to_string();
                field.morph_id = Some(morph_id);
            } else if morph_children.contains(&name) {
                field.morph_id = Some(morph_id);
            }
            fields.push(field);
        }

        let mut company_name = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: company_id,
            workspace_id,
            field_type: FieldMetadataType::Text,
            name: String::from("name"),
            label: String::from("name"),
            ..Default::default()
        };
        company_name.universal_identifier = company_name.id.to_string();
        let mut person_name = company_name.clone();
        person_name.id = Uuid::new_v4();
        person_name.object_metadata_id = person_id;
        person_name.universal_identifier = person_name.id.to_string();
        let mut opportunity_name = company_name.clone();
        opportunity_name.id = Uuid::new_v4();
        opportunity_name.object_metadata_id = opportunity_id;
        opportunity_name.universal_identifier = opportunity_name.id.to_string();

        let objects = [
            (
                object_id,
                "noteTarget",
                "noteTargets",
                fields
                    .iter()
                    .map(|field| field.id.to_string())
                    .collect::<Vec<_>>(),
            ),
            (
                company_id,
                "company",
                "companies",
                vec![company_name.id.to_string()],
            ),
            (
                person_id,
                "person",
                "people",
                vec![person_name.id.to_string()],
            ),
            (
                opportunity_id,
                "opportunity",
                "opportunities",
                vec![opportunity_name.id.to_string()],
            ),
        ];

        let mut maps = FlatWorkspaceMaps::default();
        for field in fields
            .iter()
            .chain([&company_name, &person_name, &opportunity_name])
        {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        for (id, name_singular, name_plural, field_ids) in objects {
            let object = FlatObjectMetadata {
                id,
                workspace_id,
                universal_identifier: format!("acs-{name_singular}"),
                name_singular: String::from(name_singular),
                name_plural: String::from(name_plural),
                field_ids,
                ..Default::default()
            };
            maps.object_metadata_maps.add(
                object.id.to_string(),
                object.clone(),
                object.universal_identifier.clone(),
                workspace_id.to_string(),
            );
        }

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn introspection_hides_the_morph_head_from_objects_and_connection_aggregates() {
        let specs = schema_type_specs(&morph_head_schema());
        let names_of = |type_name: &str| -> Vec<String> {
            specs
                .iter()
                .find(|spec| spec["name"] == type_name)
                .unwrap_or_else(|| panic!("{type_name} is not declared"))
                .get("fields")
                .and_then(Value::as_array)
                .map(|entries| {
                    entries
                        .iter()
                        .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
                        .collect()
                })
                .unwrap_or_default()
        };
        let object = names_of("NoteTarget");
        let connection = names_of("NoteTargetConnection");
        let group_by = names_of("NoteTargetGroupByConnection");

        assert!(
            !object.iter().any(|name| name == "target"),
            "the polymorphic head is declared on the port only: {object:?}"
        );
        assert!(
            object.iter().any(|name| name == "targetCompany"),
            "the morph child disappeared: {object:?}"
        );
        assert!(
            object.iter().any(|name| name == "targetCompanyId"),
            "the morph child lost its scalar sibling: {object:?}"
        );
        assert!(
            !object.iter().any(|name| name == "targetId"),
            "the polymorphic head gained a scalar sibling: {object:?}"
        );
        assert!(
            object.iter().any(|name| name == "companyId"),
            "the plain relation lost its scalar sibling: {object:?}"
        );
        for names in [&connection, &group_by] {
            for operation in [
                "countUniqueValues",
                "countEmpty",
                "countNotEmpty",
                "percentageEmpty",
                "percentageNotEmpty",
            ] {
                assert!(
                    !names
                        .iter()
                        .any(|name| name == &format!("{operation}Target")),
                    "{operation}Target is declared on the port only: {names:?}"
                );
                for child in ["TargetCompany", "TargetPerson", "TargetOpportunity"] {
                    assert!(
                        names
                            .iter()
                            .any(|name| name == &format!("{operation}{child}")),
                        "the morph child lost {operation}{child}: {names:?}"
                    );
                }
                assert!(
                    !names
                        .iter()
                        .any(|name| name == &format!("{operation}Company")),
                    "a plain relation gained {operation}: {names:?}"
                );
            }
        }
    }

    fn single_composite_field_schema(field_type: FieldMetadataType) -> WorkspaceSchema {
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let field = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type,
            name: String::from("value"),
            label: String::from("value"),
            ..Default::default()
        };
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            universal_identifier: String::from("note-object"),
            name_singular: String::from("note"),
            name_plural: String::from("notes"),
            field_ids: vec![field.id.to_string()],
            ..Default::default()
        };
        let mut maps = FlatWorkspaceMaps::default();
        maps.field_metadata_maps.add(
            field.id.to_string(),
            field.clone(),
            field.id.to_string(),
            workspace_id.to_string(),
        );
        maps.object_metadata_maps.add(
            object.id.to_string(),
            object.clone(),
            object.universal_identifier.clone(),
            workspace_id.to_string(),
        );

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn introspection_marks_blocknote_input_fields_deprecated() {
        let schema = single_composite_field_schema(FieldMetadataType::RichText);
        let input_fields = |owner: &WorkspaceSchema, name: &str| {
            schema_type_specs(owner)
                .iter()
                .find(|spec| spec["name"] == name)
                .cloned()
                .expect("composite input type")["inputFields"]
                .as_array()
                .expect("input fields")
                .clone()
        };
        let field = |name: &str, target: &str| {
            input_fields(&schema, name)
                .iter()
                .find(|entry| entry["name"] == target)
                .cloned()
                .expect("input field")
        };

        for name in ["RichTextCreateInput", "RichTextUpdateInput"] {
            let blocknote = field(name, "blocknote");
            assert_eq!(blocknote["isDeprecated"], json!(true));
            assert_eq!(
                blocknote["deprecationReason"],
                json!(super::super::schema::RICH_TEXT_BLOCKNOTE_DEPRECATION_REASON)
            );
        }

        assert_eq!(
            field("RichTextCreateInput", "markdown")["isDeprecated"],
            json!(false)
        );
        let wiki = single_composite_field_schema(FieldMetadataType::Links);
        for name in ["LinksCreateInput", "LinksUpdateInput"] {
            assert!(input_fields(&wiki, name)
                .iter()
                .all(|entry| entry["isDeprecated"] != json!(true)));
        }

        let sdl = schema.sdl();
        let directive = format!(
            "blocknote: String @deprecated(reason: \"{}\")\n",
            super::super::schema::RICH_TEXT_BLOCKNOTE_DEPRECATION_REASON
        );
        assert_eq!(sdl.matches(directive.as_str()).count(), 2);
    }

    #[test]
    fn every_record_object_publishes_the_relation_input_family() {
        let names = |schema: &WorkspaceSchema| -> std::collections::HashSet<String> {
            schema_type_specs(schema)
                .iter()
                .filter_map(|spec| spec["name"].as_str().map(str::to_string))
                .collect()
        };
        let sibling = names(&relation_sibling_schema());

        for suffix in ["RelationInput", "ConnectInput", "WhereUniqueInput"] {
            assert!(
                sibling.contains(&format!("Task{suffix}")),
                "an object nothing points at still declares {suffix}"
            );
        }

        let composite = names(&single_composite_field_schema(FieldMetadataType::RichText));
        assert!(
            composite.contains("NoteRelationInput"),
            "the record object keeps its family"
        );
        for suffix in ["RelationInput", "ConnectInput", "WhereUniqueInput"] {
            assert!(
                !composite.contains(&format!("RichText{suffix}")),
                "a composite value type declares no {suffix}"
            );
        }
    }

    #[test]
    fn introspection_declares_the_upload_mutation_contract() {
        let specs = schema_type_specs(&WorkspaceSchema::build(&FlatWorkspaceMaps::default()));
        let mutation = specs
            .iter()
            .find(|spec| spec["name"] == "Mutation")
            .expect("Mutation type");
        let fields = mutation["fields"].as_array().expect("mutation fields");
        let field = |name: &str| {
            fields
                .iter()
                .find(|entry| entry["name"] == name)
                .cloned()
                .expect("mutation field")
        };
        let create = field("createFileUpload");
        let args = create["args"].as_array().expect("create args");

        assert_eq!(create["type"]["kind"], "NON_NULL");
        assert_eq!(create["type"]["ofType"]["name"], "FileUploadTarget");
        assert_eq!(
            args.iter()
                .map(|arg| arg["name"].as_str().expect("arg name"))
                .collect::<Vec<_>>(),
            [
                "filename",
                "size",
                "fileFolder",
                "fieldMetadataId",
                "fieldMetadataUniversalIdentifier"
            ]
        );
        assert_eq!(args[0]["type"]["kind"], "NON_NULL");
        assert_eq!(args[2]["type"]["kind"], "NON_NULL");
        assert_eq!(args[2]["type"]["ofType"]["name"], "String");
        assert_eq!(args[3]["type"]["kind"], "SCALAR");

        let complete = field("completeFileUpload");
        assert_eq!(complete["type"]["ofType"]["name"], "FileWithSignedUrl");
        assert_eq!(complete["args"].as_array().expect("complete args").len(), 1);
        assert_eq!(
            field("abortFileUpload")["type"]["ofType"]["name"],
            "Boolean"
        );

        let target = specs
            .iter()
            .find(|spec| spec["name"] == "FileUploadTarget")
            .expect("FileUploadTarget type");
        let signed = specs
            .iter()
            .find(|spec| spec["name"] == "FileWithSignedUrl")
            .expect("FileWithSignedUrl type");

        assert_eq!(target["kind"], "OBJECT");
        assert_eq!(target["fields"].as_array().expect("fields").len(), 4);
        assert_eq!(signed["kind"], "OBJECT");
        assert_eq!(signed["fields"].as_array().expect("fields").len(), 5);
    }

    /// `abortFileUpload` answers `Boolean!` for a single required `fileId` and exists only on
    /// this plane: the reference serves no abort root on either plane, so the shape is pinned by
    /// the shipped file-upload caller rather than by a reference contract.
    #[test]
    fn the_abort_file_upload_core_root_keeps_the_shape_its_caller_sends() {
        let specs = schema_type_specs(&WorkspaceSchema::build(&FlatWorkspaceMaps::default()));
        let mutation = specs
            .iter()
            .find(|spec| spec["name"] == "Mutation")
            .expect("Mutation type");
        let abort = mutation["fields"]
            .as_array()
            .expect("mutation fields")
            .iter()
            .find(|entry| entry["name"] == "abortFileUpload")
            .cloned()
            .expect("abortFileUpload field");
        let args = abort["args"].as_array().expect("abort args");

        assert_eq!(
            args.iter()
                .map(|arg| arg["name"].as_str().expect("arg name"))
                .collect::<Vec<_>>(),
            ["fileId"],
            "abortFileUpload gained or lost an argument the shipped caller never sends"
        );
        assert_eq!(args[0]["type"]["kind"], "NON_NULL");
        assert_eq!(args[0]["type"]["ofType"]["name"], "String");
        assert_eq!(abort["type"]["kind"], "NON_NULL");
        assert_eq!(abort["type"]["ofType"]["name"], "Boolean");
    }

    #[test]
    fn the_core_plane_declares_the_rich_text_filter_family() {
        let schema = single_composite_field_schema(FieldMetadataType::RichText);
        let published = |name: &str, slot: &str| -> Vec<Value> {
            let answer = core_introspect(
                &schema,
                &format!(
                    "query {{ __type(name: \"{name}\") {{ kind {slot}(includeDeprecated: true) {{ \
                     name isDeprecated deprecationReason type {{ kind name ofType {{ kind name \
                     ofType {{ kind name }} }} }} }} }} }}"
                ),
            );
            assert_eq!(
                answer["kind"].as_str(),
                Some(if slot == "fields" {
                    "OBJECT"
                } else {
                    "INPUT_OBJECT"
                }),
                "{name} published the wrong kind: {answer}"
            );
            answer[slot]
                .as_array()
                .unwrap_or_else(|| panic!("{name} publishes no {slot}: {answer}"))
                .clone()
        };
        let names = |entries: &[Value]| -> Vec<String> {
            entries
                .iter()
                .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
                .collect()
        };

        let rich_text = published("RichText", "fields");
        assert_eq!(names(&rich_text), ["blocknote", "markdown", "tiptap"]);
        assert_eq!(rich_text[0]["isDeprecated"], json!(true));
        assert_eq!(
            rich_text[0]["deprecationReason"],
            json!(super::super::schema::RICH_TEXT_BLOCKNOTE_DEPRECATION_REASON)
        );
        assert_eq!(rich_text[1]["isDeprecated"], json!(false));
        assert_eq!(rich_text[1]["deprecationReason"], Value::Null);
        assert_eq!(rich_text[1]["type"]["kind"], "SCALAR");
        assert_eq!(rich_text[1]["type"]["name"], "String");

        let string_filter = published("StringFilter", "inputFields");
        assert_eq!(
            names(&string_filter),
            [
                "eq",
                "gt",
                "gte",
                "in",
                "lt",
                "lte",
                "neq",
                "startsWith",
                "endsWith",
                "like",
                "ilike",
                "regex",
                "iregex",
                "is"
            ]
        );
        let in_field = &string_filter[3];
        assert_eq!(in_field["type"]["kind"], "LIST");
        assert_eq!(in_field["type"]["ofType"]["kind"], "NON_NULL");
        assert_eq!(
            in_field["type"]["ofType"]["ofType"]["name"].as_str(),
            Some("String")
        );
        let is_field = &string_filter[13];
        assert_eq!(is_field["type"]["kind"], "ENUM");
        assert_eq!(is_field["type"]["name"], "FilterIs");
        for entry in string_filter.iter().take(13) {
            if entry["name"] == json!("in") {
                continue;
            }
            assert_eq!(
                (
                    entry["type"]["kind"].as_str(),
                    entry["type"]["name"].as_str()
                ),
                (Some("SCALAR"), Some("String")),
                "{} lost its scalar type",
                entry["name"]
            );
        }

        let rich_text_filter = published("RichTextFilterInput", "inputFields");
        assert_eq!(
            names(&rich_text_filter),
            ["blocknote", "markdown", "tiptap"]
        );
        for entry in &rich_text_filter {
            assert_eq!(entry["type"]["kind"], "INPUT_OBJECT");
            assert_eq!(entry["type"]["name"], "StringFilter");
        }
        assert_eq!(rich_text_filter[0]["isDeprecated"], json!(true));
        assert_eq!(
            rich_text_filter[0]["deprecationReason"],
            json!(super::super::schema::RICH_TEXT_BLOCKNOTE_DEPRECATION_REASON)
        );
        assert_eq!(rich_text_filter[1]["isDeprecated"], json!(false));
        assert_eq!(rich_text_filter[1]["deprecationReason"], Value::Null);

        let sdl = schema.sdl();
        assert!(sdl.contains("input StringFilter {"), "{sdl}");
        assert!(
            sdl.contains(&format!(
                "input RichTextFilterInput {{\n  blocknote: StringFilter @deprecated(reason: \"{}\")\n",
                super::super::schema::RICH_TEXT_BLOCKNOTE_DEPRECATION_REASON
            )),
            "the printed core SDL lost the blocknote deprecation on RichTextFilterInput"
        );
    }

    fn rich_type_schema() -> WorkspaceSchema {
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let fields = [
            FlatFieldMetadata {
                id: Uuid::new_v4(),
                object_metadata_id: object_id,
                field_type: FieldMetadataType::Actor,
                name: String::from("createdBy"),
                label: String::from("Created by"),
                is_nullable: false,
                ..Default::default()
            },
            FlatFieldMetadata {
                id: Uuid::new_v4(),
                object_metadata_id: object_id,
                field_type: FieldMetadataType::Position,
                name: String::from("position"),
                label: String::from("Position"),
                is_nullable: false,
                ..Default::default()
            },
            FlatFieldMetadata {
                id: Uuid::new_v4(),
                object_metadata_id: object_id,
                field_type: FieldMetadataType::TsVector,
                name: String::from("searchVector"),
                label: String::from("Search vector"),
                ..Default::default()
            },
        ];
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            universal_identifier: String::from("company-object"),
            name_singular: String::from("company"),
            name_plural: String::from("companies"),
            field_ids: fields
                .iter()
                .map(|field| field.id.to_string())
                .collect::<Vec<_>>(),
            ..Default::default()
        };
        let mut maps = FlatWorkspaceMaps::default();
        for field in &fields {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        maps.object_metadata_maps.add(
            object.id.to_string(),
            object.clone(),
            object.universal_identifier.clone(),
            workspace_id.to_string(),
        );

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn introspection_pins_the_reference_rich_type_shapes() {
        let specs = schema_type_specs(&rich_type_schema());
        let company = specs
            .iter()
            .find(|spec| spec["name"] == "Company")
            .expect("Company type");
        let fields = company["fields"].as_array().expect("company fields");
        let type_of = |name: &str| {
            fields
                .iter()
                .find(|entry| entry["name"] == name)
                .and_then(|entry| entry.get("type"))
                .cloned()
                .unwrap_or(Value::Null)
        };

        assert_eq!(type_of("id")["kind"], "NON_NULL");
        assert_eq!(type_of("id")["ofType"]["kind"], "SCALAR");
        assert_eq!(type_of("id")["ofType"]["name"], "UUID");
        assert_eq!(
            fields.iter().filter(|entry| entry["name"] == "id").count(),
            1,
            "the object must declare id once"
        );

        assert_eq!(type_of("createdBy")["kind"], "NON_NULL");
        assert_eq!(type_of("createdBy")["ofType"]["kind"], "OBJECT");
        assert_eq!(type_of("createdBy")["ofType"]["name"], "Actor");

        assert_eq!(type_of("position")["kind"], "NON_NULL");
        assert_eq!(type_of("position")["ofType"]["kind"], "SCALAR");
        assert_eq!(type_of("position")["ofType"]["name"], "Position");

        assert_eq!(type_of("searchVector")["kind"], "SCALAR");
        assert_eq!(type_of("searchVector")["name"], "TSVector");

        for name in ["Position", "TSVector"] {
            assert!(
                specs
                    .iter()
                    .any(|spec| spec["kind"] == "SCALAR" && spec["name"] == name),
                "{name} scalar is not declared"
            );
        }

        let actor = specs
            .iter()
            .find(|spec| spec["name"] == "Actor")
            .expect("Actor type");
        assert_eq!(actor["kind"], "OBJECT");
        assert_eq!(
            actor["fields"]
                .as_array()
                .expect("actor fields")
                .iter()
                .map(|entry| entry["name"].as_str().expect("field name"))
                .collect::<Vec<_>>(),
            ["source", "workspaceMemberId", "name", "context"]
        );
        assert_eq!(actor["fields"][0]["type"]["kind"], "ENUM");
        assert_eq!(actor["fields"][1]["type"]["name"], "UUID");
    }

    #[test]
    fn the_possible_types_leg_answers_the_declared_union_and_stays_null_for_other_kinds() {
        let members = |union: &str| -> Vec<String> {
            let answer = declared_type_answer(
                union,
                "UNION",
                &format!("query {{ __type(name: \"{union}\") {{ possibleTypes {{ name }} }} }}"),
            );

            answer["possibleTypes"]
                .as_array()
                .unwrap_or_else(|| panic!("{union} answers no possibleTypes: {answer}"))
                .iter()
                .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
                .collect()
        };
        let membership = |union: &str| {
            let mut names = members(union);
            names.sort();
            names
        };

        assert_eq!(
            membership("CommandMenuItemPayload"),
            [
                "ObjectMetadataCommandMenuItemPayload",
                "PathCommandMenuItemPayload"
            ],
            "the reference lists these two members for CommandMenuItemPayload"
        );
        assert_eq!(
            membership("PageLayoutWidgetPosition"),
            [
                "PageLayoutWidgetCanvasPosition",
                "PageLayoutWidgetGridPosition",
                "PageLayoutWidgetVerticalListPosition"
            ],
            "the reference lists these three members for PageLayoutWidgetPosition"
        );
        assert_eq!(
            membership("WidgetConfiguration"),
            [
                "AggregateChartConfiguration",
                "BarChartConfiguration",
                "CalendarConfiguration",
                "CallRecordingSummaryConfiguration",
                "CallRecordingTranscriptConfiguration",
                "ChatConfiguration",
                "ChatThreadsConfiguration",
                "EmailThreadConfiguration",
                "EmailsConfiguration",
                "FieldConfiguration",
                "FieldRichTextConfiguration",
                "FieldsConfiguration",
                "FilesConfiguration",
                "FormFieldConfiguration",
                "FrontComponentConfiguration",
                "IframeConfiguration",
                "LineChartConfiguration",
                "MessageCampaignBodyConfiguration",
                "MessageCampaignDetailsConfiguration",
                "NotesConfiguration",
                "PieChartConfiguration",
                "RecordTableConfiguration",
                "StandaloneRichTextConfiguration",
                "TasksConfiguration",
                "TimelineConfiguration",
                "ViewConfiguration",
                "WorkflowConfiguration",
                "WorkflowRunConfiguration",
                "WorkflowVersionConfiguration"
            ],
            "the reference lists these twenty-nine members for WidgetConfiguration"
        );
        assert_eq!(
            membership("CommandMenuItemPayload").len()
                + membership("PageLayoutWidgetPosition").len()
                + membership("WidgetConfiguration").len(),
            34,
            "the three declared unions carry the reference's whole member set"
        );

        let shaped = declared_type_answer(
            "CommandMenuItemPayload",
            "UNION",
            "query { __type(name: \"CommandMenuItemPayload\") { possibleTypes { kind name } } }",
        );
        let entries = shaped["possibleTypes"]
            .as_array()
            .unwrap_or_else(|| panic!("no member list for a two-member union: {shaped}"));

        for entry in entries {
            assert_eq!(entry["kind"], json!("OBJECT"), "{entry}");
            assert!(entry["name"].is_string(), "{entry}");
        }

        for (name, kind) in [
            ("Person", "OBJECT"),
            ("BarChartConfiguration", "OBJECT"),
            ("String", "SCALAR"),
            ("WorkflowRunInput", "INPUT_OBJECT"),
        ] {
            let answer = declared_type_answer(
                name,
                kind,
                &format!("query {{ __type(name: \"{name}\") {{ possibleTypes {{ name }} }} }}"),
            );

            assert!(
                answer["possibleTypes"].is_null(),
                "{name} declared {kind} answered possibleTypes: {answer}"
            );
        }

        for name in [
            "CommandMenuItemPayload",
            "PageLayoutWidgetPosition",
            "WidgetConfiguration",
        ] {
            let answer = declared_type_answer(
                name,
                "OBJECT",
                &format!("query {{ __type(name: \"{name}\") {{ possibleTypes {{ name }} }} }}"),
            );

            assert!(
                answer["possibleTypes"].is_null(),
                "{name} declared OBJECT answered possibleTypes: {answer}"
            );
        }
    }

    fn core_introspect(schema: &WorkspaceSchema, query: &str) -> Value {
        let request = parse_request_lenient(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: None,
            extensions: None,
        })
        .expect("parsing the core introspection query");
        let selected = select_operation(&request).expect("selecting the introspection operation");
        introspection_value(&selected.field, schema)
    }

    fn declared_type_answer(name: &str, kind: &str, query: &str) -> Value {
        let request = parse_request_lenient(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: None,
            extensions: None,
        })
        .expect("parsing the declared-type introspection query");
        let selected = select_operation(&request).expect("selecting the introspection operation");

        introspect_type(
            Some(&json!({ "kind": kind, "name": name })),
            &selected.field.selection,
        )
    }

    fn empty_schema() -> WorkspaceSchema {
        WorkspaceSchema::build(&FlatWorkspaceMaps::default())
    }

    fn workflow_run_schema() -> WorkspaceSchema {
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let status = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type: FieldMetadataType::Select,
            name: String::from("status"),
            label: String::from("Workflow run status"),
            is_nullable: false,
            options: Some(json!([
                {"value": "NOT_STARTED", "position": 0},
                {"value": "RUNNING", "position": 1},
                {"value": "COMPLETED", "position": 2},
                {"value": "FAILED", "position": 3},
                {"value": "ENQUEUED", "position": 4},
                {"value": "STOPPING", "position": 5},
                {"value": "STOPPED", "position": 6}
            ])),
            ..Default::default()
        };
        let name_field = FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type: FieldMetadataType::Text,
            name: String::from("name"),
            label: String::from("Name"),
            ..Default::default()
        };
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            universal_identifier: String::from("workflow-run-object"),
            name_singular: String::from("workflowRun"),
            name_plural: String::from("workflowRuns"),
            field_ids: vec![status.id.to_string(), name_field.id.to_string()],
            ..Default::default()
        };
        let mut maps = FlatWorkspaceMaps::default();
        for field in [&status, &name_field] {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        maps.object_metadata_maps.add(
            object.id.to_string(),
            object.clone(),
            object.universal_identifier.clone(),
            workspace_id.to_string(),
        );

        WorkspaceSchema::build(&maps)
    }

    fn answer_type_names(schema: &WorkspaceSchema) -> Vec<(String, String)> {
        let answer = core_introspect(schema, "query { __schema { types { kind name } } }");
        answer["types"]
            .as_array()
            .expect("__schema.types array")
            .iter()
            .map(|entry| {
                (
                    entry["name"].as_str().unwrap_or_default().to_string(),
                    entry["kind"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect::<Vec<_>>()
    }

    fn meta_type_field_names(schema: &WorkspaceSchema, name: &str) -> Vec<String> {
        let answer = core_introspect(
            schema,
            &format!(
                "query {{ __type(name: \"{name}\") {{ kind name fields(includeDeprecated: true) \
                 {{ name }} }} }}"
            ),
        );
        answer["fields"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} publishes no fields: {answer}"))
            .iter()
            .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
            .collect::<Vec<_>>()
    }

    fn meta_type_enum_names(schema: &WorkspaceSchema, name: &str) -> Vec<String> {
        let answer = core_introspect(
            schema,
            &format!("query {{ __type(name: \"{name}\") {{ kind name enumValues {{ name }} }} }}"),
        );
        answer["enumValues"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} publishes no enum values: {answer}"))
            .iter()
            .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
            .collect::<Vec<_>>()
    }

    fn meta_field_type_chain(
        schema: &WorkspaceSchema,
        type_name: &str,
        field_name: &str,
    ) -> String {
        let answer = core_introspect(
            schema,
            &format!(
                "query {{ __type(name: \"{type_name}\") {{ fields(includeDeprecated: true) {{ \
                 name type {{ kind name ofType {{ kind name ofType {{ kind name ofType {{ kind \
                 name }} }} }} }} }} }} }}"
            ),
        );
        let field = answer["fields"]
            .as_array()
            .unwrap_or_else(|| panic!("{type_name} publishes no fields: {answer}"))
            .iter()
            .find(|entry| entry["name"] == json!(field_name))
            .unwrap_or_else(|| panic!("{type_name} does not publish {field_name}: {answer}"));
        let mut chain = Vec::new();
        let mut current = field["type"].clone();
        while current.is_object() {
            chain.push(format!(
                "{}:{}",
                current["kind"].as_str().unwrap_or_default(),
                current["name"].as_str().unwrap_or("null")
            ));
            current = current["ofType"].clone();
        }
        chain.join(" -> ")
    }

    fn meta_field_arg(schema: &WorkspaceSchema, type_name: &str, field_name: &str) -> Value {
        let answer = core_introspect(
            schema,
            &format!(
                "query {{ __type(name: \"{type_name}\") {{ fields(includeDeprecated: true) {{ \
                 name args(includeDeprecated: true) {{ name defaultValue type {{ kind name ofType \
                 {{ kind name }} }} }} }} }} }}"
            ),
        );
        answer["fields"]
            .as_array()
            .unwrap_or_else(|| panic!("{type_name} publishes no fields: {answer}"))
            .iter()
            .find(|entry| entry["name"] == json!(field_name))
            .unwrap_or_else(|| panic!("{type_name} does not publish {field_name}: {answer}"))
            .get("args")
            .and_then(Value::as_array)
            .and_then(|args| args.first())
            .cloned()
            .unwrap_or(Value::Null)
    }

    #[test]
    fn core_schema_types_answer_carries_no_schema_field_names() {
        let schema = empty_schema();
        let entries = answer_type_names(&schema);
        for leaked in [
            "queryType",
            "mutationType",
            "subscriptionType",
            "types",
            "directives",
        ] {
            assert!(
                !entries.iter().any(|(name, _)| name == leaked),
                "{leaked} is a __Schema field name leaked into the __schema.types answer: {entries:?}"
            );
        }
        assert!(
            !entries.iter().any(|(_, kind)| kind.is_empty()),
            "the __schema.types answer carries entries with no kind: {entries:?}"
        );
        for required in [
            "Query",
            "Mutation",
            "PageInfo",
            "User",
            "ObjectRecordFilterInput",
        ] {
            assert!(
                entries.iter().any(|(name, _)| name == required),
                "{required} dropped out of the __schema.types answer: {entries:?}"
            );
        }

        let roots = core_introspect(
            &schema,
            "query { __schema { queryType { name kind } mutationType { name } subscriptionType { \
             name } directives { name } } }",
        );
        assert_eq!(roots["queryType"]["name"], "Query");
        assert_eq!(roots["queryType"]["kind"], "OBJECT");
        assert_eq!(roots["mutationType"]["name"], "Mutation");
        assert_eq!(roots["subscriptionType"], Value::Null);
        assert!(
            roots["directives"].is_array(),
            "the directives arm stopped answering: {roots}"
        );
    }

    #[test]
    fn core_schema_publishes_the_five_builtin_directives() {
        let schema = empty_schema();
        let answered = core_introspect(
            &schema,
            "query { __schema { directives { name description isRepeatable locations args { \
             name description defaultValue isDeprecated deprecationReason type { kind name ofType \
             { kind name ofType { kind name } } } } } } }",
        );
        let directives = answered["directives"]
            .as_array()
            .unwrap_or_else(|| panic!("__schema.directives is not an array: {answered}"));

        assert_eq!(
            directives
                .iter()
                .map(|directive| directive["name"].as_str().unwrap_or_default())
                .collect::<Vec<&str>>(),
            vec!["include", "skip", "deprecated", "specifiedBy", "oneOf"],
            "the emitted directive list diverged from the reference order: {directives:?}"
        );

        let by_name = directives
            .iter()
            .map(|d| {
                (
                    d["name"].as_str().unwrap_or_default().to_string(),
                    d.clone(),
                )
            })
            .collect::<HashMap<String, Value>>();

        for (name, description, locations, arg_name, arg_description, arg_type, arg_non_null) in [
            (
                "include",
                "Directs the executor to include this field or fragment only when the `if` argument is true.",
                json!(["FIELD", "FRAGMENT_SPREAD", "INLINE_FRAGMENT"]),
                "if",
                "Included when true.",
                "Boolean",
                true,
            ),
            (
                "skip",
                "Directs the executor to skip this field or fragment when the `if` argument is true.",
                json!(["FIELD", "FRAGMENT_SPREAD", "INLINE_FRAGMENT"]),
                "if",
                "Skipped when true.",
                "Boolean",
                true,
            ),
            (
                "deprecated",
                "Marks an element of a GraphQL schema as no longer supported.",
                json!([
                    "FIELD_DEFINITION",
                    "ARGUMENT_DEFINITION",
                    "INPUT_FIELD_DEFINITION",
                    "ENUM_VALUE",
                    "DIRECTIVE_DEFINITION"
                ]),
                "reason",
                "Explains why this element was deprecated, usually also including a suggestion for how to access supported similar data. Formatted using the Markdown syntax, as specified by [CommonMark](https://commonmark.org/).",
                "String",
                false,
            ),
            (
                "specifiedBy",
                "Exposes a URL that specifies the behavior of this scalar.",
                json!(["SCALAR"]),
                "url",
                "The URL that specifies the behavior of this scalar.",
                "String",
                true,
            ),
        ] {
            let directive = by_name
                .get(name)
                .unwrap_or_else(|| panic!("{name} missing from {directives:?}"));
            assert_eq!(
                directive["isRepeatable"],
                Value::Bool(false),
                "{name} reports itself repeatable"
            );
            assert_eq!(
                directive["description"],
                json!(description),
                "{name} description diverged: {directive}"
            );
            assert_eq!(
                directive["locations"],
                locations,
                "{name} locations diverged: {directive}"
            );
            let args = directive["args"]
                .as_array()
                .unwrap_or_else(|| panic!("{name} args are not an array: {directive}"));
            assert_eq!(args.len(), 1, "{name} carries {} args, expected one", args.len());
            assert_eq!(args[0]["name"], json!(arg_name), "{name} arg name");
            assert_eq!(
                args[0]["description"],
                json!(arg_description),
                "{name} {arg_name} description diverged: {args:?}"
            );
            assert_eq!(
                args[0]["type"],
                if arg_non_null {
                    json!({
                        "kind": "NON_NULL",
                        "name": Value::Null,
                        "ofType": { "kind": "SCALAR", "name": arg_type, "ofType": Value::Null }
                    })
                } else {
                    json!({
                        "kind": "SCALAR",
                        "name": arg_type,
                        "ofType": Value::Null
                    })
                },
                "{name} {arg_name} type ref diverged: {args:?}"
            );
            assert_eq!(
                args[0]["isDeprecated"],
                Value::Bool(false),
                "{name} {arg_name} reports itself deprecated"
            );
            assert_eq!(
                args[0]["deprecationReason"],
                Value::Null,
                "{name} {arg_name} carries a deprecation reason"
            );
        }

        assert_eq!(
            by_name["deprecated"]["args"][0]["defaultValue"],
            json!("\"No longer supported\""),
            "the deprecated reason default moved: {directives:?}"
        );
        assert_eq!(
            by_name["include"]["args"][0]["defaultValue"],
            Value::Null,
            "include(if) gained a default value"
        );
        let one_of = &by_name["oneOf"];
        assert_eq!(
            one_of["locations"],
            json!(["INPUT_OBJECT"]),
            "oneOf locations diverged: {one_of}"
        );
        assert_eq!(
            one_of["args"].as_array().map(Vec::len),
            Some(0),
            "oneOf gained an argument: {one_of}"
        );
    }

    #[test]
    fn core_schema_publishes_the_eight_introspection_meta_types() {
        let entries = answer_type_names(&empty_schema());
        let kinds = entries
            .iter()
            .filter(|(name, _)| name.starts_with("__"))
            .cloned()
            .collect::<HashMap<String, String>>();
        for (name, kind) in [
            ("__Schema", "OBJECT"),
            ("__Type", "OBJECT"),
            ("__TypeKind", "ENUM"),
            ("__Field", "OBJECT"),
            ("__InputValue", "OBJECT"),
            ("__EnumValue", "OBJECT"),
            ("__Directive", "OBJECT"),
            ("__DirectiveLocation", "ENUM"),
        ] {
            assert_eq!(
                kinds.get(name).map(String::as_str),
                Some(kind),
                "{name} is not published as {kind}: {kinds:?}"
            );
        }
        assert_eq!(
            kinds.len(),
            8,
            "the core plane publishes non-meta types with __ names: {kinds:?}"
        );
    }

    #[test]
    fn core_schema_meta_type_field_shapes_match_the_reference() {
        let schema = empty_schema();
        assert_eq!(
            meta_type_field_names(&schema, "__Schema"),
            [
                "description",
                "types",
                "queryType",
                "mutationType",
                "subscriptionType",
                "directives"
            ]
        );
        assert_eq!(
            meta_type_field_names(&schema, "__Type"),
            [
                "kind",
                "name",
                "description",
                "specifiedByURL",
                "fields",
                "interfaces",
                "possibleTypes",
                "enumValues",
                "inputFields",
                "ofType",
                "isOneOf"
            ]
        );
        assert_eq!(
            meta_type_field_names(&schema, "__Field"),
            [
                "name",
                "description",
                "args",
                "type",
                "isDeprecated",
                "deprecationReason"
            ]
        );
        assert_eq!(
            meta_type_field_names(&schema, "__InputValue"),
            [
                "name",
                "description",
                "type",
                "defaultValue",
                "isDeprecated",
                "deprecationReason"
            ]
        );
        assert_eq!(
            meta_type_field_names(&schema, "__EnumValue"),
            ["name", "description", "isDeprecated", "deprecationReason"]
        );
        assert_eq!(
            meta_type_field_names(&schema, "__Directive"),
            [
                "name",
                "description",
                "isRepeatable",
                "locations",
                "args",
                "isDeprecated",
                "deprecationReason"
            ]
        );
        assert_eq!(
            meta_type_enum_names(&schema, "__TypeKind"),
            [
                "SCALAR",
                "OBJECT",
                "INTERFACE",
                "UNION",
                "ENUM",
                "INPUT_OBJECT",
                "LIST",
                "NON_NULL"
            ]
        );
        assert_eq!(
            meta_type_enum_names(&schema, "__DirectiveLocation"),
            [
                "QUERY",
                "MUTATION",
                "SUBSCRIPTION",
                "FIELD",
                "FRAGMENT_DEFINITION",
                "FRAGMENT_SPREAD",
                "INLINE_FRAGMENT",
                "VARIABLE_DEFINITION",
                "SCHEMA",
                "SCALAR",
                "OBJECT",
                "FIELD_DEFINITION",
                "ARGUMENT_DEFINITION",
                "INTERFACE",
                "UNION",
                "ENUM",
                "ENUM_VALUE",
                "INPUT_OBJECT",
                "INPUT_FIELD_DEFINITION",
                "DIRECTIVE_DEFINITION"
            ]
        );
    }

    #[test]
    fn core_schema_meta_type_type_refs_and_args_match_the_reference() {
        let schema = empty_schema();
        assert_eq!(
            meta_field_type_chain(&schema, "__Schema", "types"),
            "NON_NULL:null -> LIST:null -> NON_NULL:null -> OBJECT:__Type"
        );
        assert_eq!(
            meta_field_type_chain(&schema, "__Schema", "queryType"),
            "NON_NULL:null -> OBJECT:__Type"
        );
        assert_eq!(
            meta_field_type_chain(&schema, "__Schema", "mutationType"),
            "OBJECT:__Type"
        );
        assert_eq!(
            meta_field_type_chain(&schema, "__Schema", "description"),
            "SCALAR:String"
        );
        assert_eq!(
            meta_field_type_chain(&schema, "__Type", "kind"),
            "NON_NULL:null -> ENUM:__TypeKind"
        );
        assert_eq!(
            meta_field_type_chain(&schema, "__Type", "fields"),
            "LIST:null -> NON_NULL:null -> OBJECT:__Field"
        );
        assert_eq!(
            meta_field_type_chain(&schema, "__Type", "ofType"),
            "OBJECT:__Type"
        );
        assert_eq!(
            meta_field_type_chain(&schema, "__Field", "args"),
            "NON_NULL:null -> LIST:null -> NON_NULL:null -> OBJECT:__InputValue"
        );
        assert_eq!(
            meta_field_type_chain(&schema, "__Field", "isDeprecated"),
            "NON_NULL:null -> SCALAR:Boolean"
        );
        assert_eq!(
            meta_field_type_chain(&schema, "__Directive", "locations"),
            "NON_NULL:null -> LIST:null -> NON_NULL:null -> ENUM:__DirectiveLocation"
        );

        for (type_name, field_name, nullable) in [
            ("__Schema", "directives", false),
            ("__Type", "fields", true),
            ("__Type", "enumValues", true),
            ("__Type", "inputFields", true),
            ("__Field", "args", true),
            ("__Directive", "args", true),
        ] {
            let arg = meta_field_arg(&schema, type_name, field_name);
            assert_eq!(
                arg["name"],
                json!("includeDeprecated"),
                "{type_name}.{field_name} lost its includeDeprecated argument: {arg}"
            );
            assert_eq!(
                arg["defaultValue"],
                json!("false"),
                "{type_name}.{field_name} includeDeprecated default drifted: {arg}"
            );
            if nullable {
                assert_eq!(
                    arg["type"]["kind"], "SCALAR",
                    "{type_name}.{field_name}: {arg}"
                );
                assert_eq!(
                    arg["type"]["name"], "Boolean",
                    "{type_name}.{field_name}: {arg}"
                );
            } else {
                assert_eq!(
                    arg["type"]["kind"], "NON_NULL",
                    "{type_name}.{field_name}: {arg}"
                );
                assert_eq!(arg["type"]["ofType"]["kind"], "SCALAR");
                assert_eq!(arg["type"]["ofType"]["name"], "Boolean");
            }
        }
    }

    #[test]
    fn core_schema_publishes_the_five_builtin_scalars() {
        let schema = empty_schema();
        let entries = answer_type_names(&schema);
        for name in ["String", "Boolean", "Int", "Float", "ID"] {
            assert!(
                entries
                    .iter()
                    .any(|(entry, kind)| entry == name && kind == "SCALAR"),
                "{name} is not published as a SCALAR in the core type list: {entries:?}"
            );
        }
        for name in ["String", "Boolean", "Int", "Float", "ID"] {
            let answer = core_introspect(
                &schema,
                &format!(
                    "query {{ __type(name: \"{name}\") {{ kind name fields(includeDeprecated: \
                     true) {{ name }} inputFields {{ name }} enumValues {{ name }} }} }}"
                ),
            );
            assert_eq!(
                answer["kind"], "SCALAR",
                "{name} must answer as SCALAR: {answer}"
            );
            assert_eq!(answer["name"], name);
            assert_eq!(
                answer["fields"],
                Value::Null,
                "{name} scalar publishes fields"
            );
            assert_eq!(answer["inputFields"], Value::Null);
            assert_eq!(answer["enumValues"], Value::Null);
        }
    }

    #[test]
    fn core_schema_declares_workflow_run_status_as_its_enum() {
        let schema = workflow_run_schema();
        let specs = schema_type_specs(&schema);
        let run = specs
            .iter()
            .find(|spec| spec["name"] == "WorkflowRun")
            .expect("WorkflowRun type");
        let status = run["fields"]
            .as_array()
            .expect("workflow run fields")
            .iter()
            .find(|entry| entry["name"] == json!("status"))
            .expect("status field");

        assert_eq!(status["type"]["kind"], "NON_NULL");
        assert_eq!(status["type"]["ofType"]["kind"], "ENUM");
        assert_eq!(status["type"]["ofType"]["name"], "WorkflowRunStatusEnum");

        let answer = core_introspect(
            &schema,
            "query { __type(name: \"WorkflowRun\") { fields { name type { kind name ofType { kind \
             name ofType { kind name } } } } } }",
        );
        let live_status = answer["fields"]
            .as_array()
            .expect("workflow run fields")
            .iter()
            .find(|entry| entry["name"] == json!("status"))
            .expect("status field through the core introspection answer");
        assert_eq!(
            live_status["type"],
            json!({"kind": "NON_NULL", "name": Value::Null, "ofType": {
                "kind": "ENUM",
                "name": "WorkflowRunStatusEnum",
                "ofType": Value::Null
            }}),
            "the core plane answers WorkflowRun.status with {live_status}"
        );

        let enum_spec = specs
            .iter()
            .find(|spec| spec["name"] == "WorkflowRunStatusEnum")
            .expect("WorkflowRunStatusEnum");
        assert_eq!(enum_spec["kind"], "ENUM");
        assert_eq!(
            enum_spec["enumValues"]
                .as_array()
                .expect("enum values")
                .iter()
                .map(|entry| entry["name"].as_str().unwrap_or_default())
                .collect::<Vec<_>>(),
            [
                "NOT_STARTED",
                "RUNNING",
                "COMPLETED",
                "FAILED",
                "ENQUEUED",
                "STOPPING",
                "STOPPED"
            ]
        );
    }

    #[test]
    fn search_introspection_exposes_the_upstream_filter_contract() {
        let schema = WorkspaceSchema::build(&FlatWorkspaceMaps::default());
        let specs = schema_type_specs(&schema);
        for name in ["DateTime", "JSON", "RawJson", "UUID"] {
            assert!(specs
                .iter()
                .any(|spec| { spec["kind"] == "SCALAR" && spec["name"] == name }));
        }
        let filter = specs
            .iter()
            .find(|spec| spec["name"] == "ObjectRecordFilterInput")
            .expect("ObjectRecordFilterInput");
        let fields = filter["inputFields"].as_array().expect("input fields");
        let names = fields
            .iter()
            .map(|field| field["name"].as_str().unwrap_or_default())
            .collect::<Vec<_>>();

        assert_eq!(filter["kind"], "INPUT_OBJECT");
        assert_eq!(
            names,
            [
                "and",
                "not",
                "or",
                "id",
                "createdAt",
                "updatedAt",
                "deletedAt"
            ]
        );
        assert_eq!(fields[0]["type"]["kind"], "LIST");
        assert_eq!(
            fields[0]["type"]["ofType"]["name"],
            "ObjectRecordFilterInput"
        );

        let date_time = specs
            .iter()
            .find(|spec| spec["name"] == "DateTimeFilter")
            .expect("DateTimeFilter");
        assert_eq!(
            date_time["inputFields"][3]["type"]["ofType"]["kind"],
            "NON_NULL"
        );
        assert_eq!(date_time["inputFields"][8]["name"], "gtField");
        assert_eq!(date_time["inputFields"][11]["name"], "lteField");

        let filter_is = specs
            .iter()
            .find(|spec| spec["name"] == "FilterIs")
            .expect("FilterIs");
        assert_eq!(filter_is["kind"], "ENUM");
        assert_eq!(filter_is["enumValues"][0]["name"], "NULL");
        assert_eq!(filter_is["enumValues"][1]["name"], "NOT_NULL");

        let query = specs
            .iter()
            .find(|spec| spec["name"] == "Query")
            .expect("Query");
        let search = query["fields"]
            .as_array()
            .expect("query fields")
            .iter()
            .find(|field| field["name"] == "search")
            .expect("search");
        let args = search["args"].as_array().expect("search args");
        let names = args
            .iter()
            .map(|arg| arg["name"].as_str().unwrap_or_default())
            .collect::<Vec<_>>();

        assert_eq!(
            names,
            [
                "searchInput",
                "limit",
                "after",
                "includedObjectNameSingulars",
                "filter",
                "excludedObjectNameSingulars",
            ]
        );
        assert_eq!(args[0]["type"]["kind"], "NON_NULL");
        assert_eq!(args[1]["type"]["kind"], "NON_NULL");
        assert_eq!(args[4]["type"]["kind"], "INPUT_OBJECT");
        assert_eq!(args[4]["type"]["name"], "ObjectRecordFilterInput");
    }

    fn core_arg_contract_schema() -> WorkspaceSchema {
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            universal_identifier: String::from("person-object"),
            name_singular: String::from("person"),
            name_plural: String::from("people"),
            duplicate_criteria: Some(json!([])),
            ..Default::default()
        };
        let mut maps = FlatWorkspaceMaps::default();
        maps.object_metadata_maps.add(
            object.id.to_string(),
            object.clone(),
            object.universal_identifier.clone(),
            workspace_id.to_string(),
        );

        WorkspaceSchema::build(&maps)
    }

    fn rendered_root_arg_type(specs: &[Value], owner: &str, root: &str, arg: &str) -> String {
        fn render(node: &Value) -> String {
            match node["kind"].as_str().unwrap_or_default() {
                "NON_NULL" => format!("{}!", render(&node["ofType"])),
                "LIST" => format!("[{}]", render(&node["ofType"])),
                _ => node["name"].as_str().unwrap_or("<missing>").to_string(),
            }
        }

        let owner_spec = specs
            .iter()
            .find(|spec| spec["name"] == owner)
            .unwrap_or_else(|| panic!("{owner} type"));
        let field = owner_spec["fields"]
            .as_array()
            .expect("fields")
            .iter()
            .find(|field| field["name"] == root)
            .unwrap_or_else(|| panic!("{owner}.{root}"));
        let args = field["args"].as_array().expect("args");
        let entry = args
            .iter()
            .find(|entry| entry["name"] == arg)
            .unwrap_or_else(|| panic!("{owner}.{root} is missing the {arg} argument"));

        render(&entry["type"])
    }

    #[test]
    fn record_roots_declare_the_measured_reference_arguments() {
        let specs = schema_type_specs(&core_arg_contract_schema());

        for (name, expected) in [
            ("first", "Int"),
            ("last", "Int"),
            ("offset", "Int"),
            ("before", "String"),
            ("after", "String"),
            ("filter", "PersonFilterInput"),
            ("orderBy", "[PersonOrderByInput]"),
        ] {
            assert_eq!(
                rendered_root_arg_type(&specs, "Query", "people", name),
                expected,
                "Query.people({name})"
            );
        }
        assert_eq!(
            rendered_root_arg_type(&specs, "Query", "person", "filter"),
            "PersonFilterInput!"
        );
        assert_eq!(
            rendered_root_arg_type(&specs, "Query", "peopleGroupBy", "orderBy"),
            "[PersonOrderByWithGroupByInput]"
        );
        assert_eq!(
            rendered_root_arg_type(&specs, "Query", "peopleGroupBy", "orderByForRecords"),
            "[PersonOrderByInput]"
        );
        assert_eq!(
            rendered_root_arg_type(&specs, "Mutation", "createPerson", "data"),
            "PersonCreateInput!"
        );
        assert_eq!(
            rendered_root_arg_type(&specs, "Mutation", "createPerson", "shareWith"),
            "[ShareWithInput!]"
        );
        assert_eq!(
            rendered_root_arg_type(&specs, "Mutation", "createPerson", "upsert"),
            "Boolean"
        );
        assert_eq!(
            rendered_root_arg_type(&specs, "Mutation", "createPeople", "data"),
            "[PersonCreateInput!]!"
        );
        assert_eq!(
            rendered_root_arg_type(&specs, "Mutation", "updatePerson", "data"),
            "PersonUpdateInput!"
        );
        assert_eq!(
            rendered_root_arg_type(&specs, "Mutation", "updatePerson", "id"),
            "UUID!"
        );
        for root in ["deletePerson", "destroyPerson", "restorePerson"] {
            assert_eq!(
                rendered_root_arg_type(&specs, "Mutation", root, "id"),
                "UUID!",
                "Mutation.{root}"
            );
        }
        for root in ["deletePeople", "destroyPeople", "restorePeople"] {
            assert_eq!(
                rendered_root_arg_type(&specs, "Mutation", root, "filter"),
                "PersonFilterInput!",
                "Mutation.{root}"
            );
        }
        assert_eq!(
            rendered_root_arg_type(&specs, "Mutation", "updatePeople", "data"),
            "PersonUpdateInput!"
        );
        assert_eq!(
            rendered_root_arg_type(&specs, "Mutation", "updatePeople", "filter"),
            "PersonFilterInput!"
        );
    }

    #[test]
    fn the_create_roots_declare_the_reference_argument_order() {
        let specs = schema_type_specs(&core_arg_contract_schema());
        let mutation = specs
            .iter()
            .find(|spec| spec["name"] == "Mutation")
            .expect("Mutation");
        let fields = mutation["fields"].as_array().expect("mutation fields");
        let declared = |name: &str| -> Vec<String> {
            fields
                .iter()
                .find(|field| field["name"] == name)
                .unwrap_or_else(|| panic!("Mutation.{name}"))
                .pointer("/args")
                .and_then(Value::as_array)
                .expect("args")
                .iter()
                .filter_map(|arg| arg["name"].as_str().map(str::to_string))
                .collect()
        };

        assert_eq!(
            declared("createPerson"),
            ["data", "upsert", "shareWith"],
            "Mutation.createPerson"
        );
        assert_eq!(
            declared("createPeople"),
            ["data", "upsert", "shareWith"],
            "Mutation.createPeople"
        );
        for field in fields {
            let name = field["name"].as_str().unwrap_or_default();
            let args = declared(name);
            let upsert = args.iter().position(|arg| arg == "upsert");
            let share_with = args.iter().position(|arg| arg == "shareWith");
            let (Some(upsert), Some(share_with)) = (upsert, share_with) else {
                continue;
            };
            assert!(
                upsert < share_with,
                "Mutation.{name} declares upsert after shareWith"
            );
        }
    }

    #[test]
    fn the_bulk_plural_roots_answer_with_the_reference_record_list_shape() {
        let specs = schema_type_specs(&core_arg_contract_schema());
        let mutation = specs
            .iter()
            .find(|spec| spec["name"] == "Mutation")
            .expect("Mutation");
        let fields = mutation["fields"].as_array().expect("mutation fields");
        let return_type = |name: &str| {
            fields
                .iter()
                .find(|field| field["name"] == name)
                .unwrap_or_else(|| panic!("Mutation.{name}"))
                .pointer("/type/ofType/ofType/name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };

        for root in [
            "deletePeople",
            "destroyPeople",
            "restorePeople",
            "updatePeople",
        ] {
            assert_eq!(return_type(root), "Person", "Mutation.{root}");
        }
    }

    #[test]
    fn record_permissions_introspection_matches_the_frontend_target_contract() {
        let schema = WorkspaceSchema::build(&FlatWorkspaceMaps::default());
        let specs = schema_type_specs(&schema);
        let query = specs
            .iter()
            .find(|spec| spec["name"] == "Query")
            .expect("Query");
        let field = query["fields"]
            .as_array()
            .expect("query fields")
            .iter()
            .find(|field| field["name"] == "recordPermissions")
            .expect("recordPermissions");
        assert_eq!(field["type"]["kind"], "NON_NULL");
        assert_eq!(field["type"]["ofType"]["kind"], "LIST");
        assert_eq!(field["args"][0]["name"], "targets");
        assert_eq!(field["args"][0]["type"]["kind"], "NON_NULL");

        let target = specs
            .iter()
            .find(|spec| spec["name"] == "RecordTargetInput")
            .expect("RecordTargetInput");
        let target_fields = target["inputFields"].as_array().expect("target fields");
        assert_eq!(target["kind"], "INPUT_OBJECT");
        assert_eq!(target_fields[0]["name"], "objectMetadataId");
        assert_eq!(target_fields[1]["name"], "recordId");
        assert_eq!(
            field["args"][0]["type"]["ofType"]["ofType"]["kind"],
            "NON_NULL"
        );

        let permissions = specs
            .iter()
            .find(|spec| spec["name"] == "RecordPermissionsDTO")
            .expect("RecordPermissionsDTO");
        let permission_names = permissions["fields"]
            .as_array()
            .expect("permission fields")
            .iter()
            .filter_map(|field| field["name"].as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            permission_names,
            ["canRead", "canUpdate", "canDelete", "canSoftDelete"]
        );
    }

    #[test]
    fn record_permission_results_require_read_access_for_update_and_delete() {
        let object_id = Uuid::new_v4();
        let readable = Uuid::new_v4();
        let unreadable = Uuid::new_v4();
        let targets = [(object_id, readable), (object_id, unreadable)];
        let grants = BTreeMap::from([
            (
                (object_id, readable),
                effective_record_permissions(true, true, false, false),
            ),
            (
                (object_id, unreadable),
                effective_record_permissions(false, true, true, true),
            ),
        ]);
        let result = serialize_record_permission_results(&targets, &grants);
        let results = result.as_array().expect("record permission results");

        assert_eq!(results[0]["permissions"]["canRead"], true);
        assert_eq!(results[0]["permissions"]["canUpdate"], true);
        assert_eq!(results[0]["permissions"]["canDelete"], false);
        assert_eq!(results[1]["permissions"]["canRead"], false);
        assert_eq!(results[1]["permissions"]["canUpdate"], false);
        assert_eq!(results[1]["permissions"]["canDelete"], false);
    }

    #[test]
    fn search_filter_validation_matches_the_upstream_input_type() {
        let id = Uuid::new_v4().to_string();
        assert!(validate_search_filter(&json!({
            "and": [{"id": {"eq": id}}],
            "or": [{"deletedAt": {"is": "NULL"}}],
            "not": {"updatedAt": {"gte": "2026-11-28T00:00:00Z"}},
            "id": {"in": [id, null], "neq": Uuid::nil().to_string()},
            "createdAt": {"gtField": "updatedAt", "lteField": "createdAt"}
        }))
        .is_ok());
        assert!(validate_search_filter(&json!({"name": {"eq": "Ada"}})).is_err());
        assert!(validate_search_filter(&json!({"id": {"eq": "not-a-uuid"}})).is_err());
        assert!(validate_search_filter(&json!({"createdAt": {"eq": "yesterday"}})).is_err());
        assert!(validate_search_filter(&json!({"id": {"is": "EMPTY"}})).is_err());
        assert!(validate_search_filter(&json!({"and": {"id": {"eq": id}}})).is_err());
    }

    #[test]
    fn group_by_argument_validation_matches_the_pinned_upstream_assertion() {
        assert!(validate_group_by_arguments(&group_by_field(vec![(
            String::from("groupBy"),
            json!({"subject": true}),
        )]))
        .is_ok());
        assert!(validate_group_by_arguments(&group_by_field(vec![
            (String::from("groupBy"), json!([{"subject": true}])),
            (String::from("filter"), json!({"isDraft": {"eq": true}})),
            (
                String::from("orderBy"),
                json!([{"aggregate": {"totalCount": "DescNullsLast"}}])
            ),
            (
                String::from("orderByForRecords"),
                json!([{"id": "AscNullsLast"}])
            ),
            (String::from("viewId"), json!(Uuid::new_v4().to_string())),
            (String::from("includeRecords"), Value::Bool(true)),
            (String::from("limit"), json!(20)),
            (String::from("offsetForRecords"), json!(10)),
        ]))
        .is_ok());

        assert!(validate_group_by_arguments(&group_by_field(Vec::new())).is_err());
        assert!(validate_group_by_arguments(&group_by_field(vec![
            (String::from("groupBy"), json!([{"subject": true}])),
            (String::from("unexpected"), Value::Null),
        ]))
        .is_err());
        for (name, value) in [
            ("filter", json!([])),
            ("orderBy", json!("subject")),
            ("orderByForRecords", json!("id")),
            ("viewId", json!(10)),
            ("includeRecords", json!(10)),
            ("limit", json!("10")),
            ("offsetForRecords", json!("10")),
        ] {
            assert!(
                validate_group_by_arguments(&group_by_field(vec![
                    (String::from("groupBy"), json!([{"subject": true}])),
                    (name.to_string(), value),
                ]))
                .is_err(),
                "{name}"
            );
        }
    }

    #[test]
    fn connection_argument_shapes_match_the_measured_core_plane_contract() {
        assert!(validate_connection_arguments(&group_by_field(Vec::new())).is_ok());
        assert!(validate_connection_arguments(&group_by_field(vec![
            (String::from("first"), json!(10)),
            (String::from("last"), json!(5)),
            (String::from("offset"), json!(0)),
            (String::from("before"), json!("cursor")),
            (String::from("after"), json!("cursor")),
            (String::from("filter"), json!({"name": {"eq": "Ada"}})),
        ]))
        .is_ok());
        assert!(validate_connection_arguments(&group_by_field(vec![
            (String::from("first"), Value::Null),
            (String::from("filter"), Value::Null),
        ]))
        .is_ok());

        for (name, value, message) in [
            (
                "first",
                json!([1, 2]),
                "Invalid argument: \"first\" must be a number",
            ),
            (
                "first",
                json!("10"),
                "Invalid argument: \"first\" must be a number",
            ),
            (
                "first",
                Value::Bool(true),
                "Invalid argument: \"first\" must be a number",
            ),
            (
                "last",
                json!("y"),
                "Invalid argument: \"last\" must be a number",
            ),
            (
                "offset",
                json!([1]),
                "Invalid argument: \"offset\" must be a number",
            ),
            (
                "before",
                json!([1, 2]),
                "Invalid argument: \"before\" must be a string",
            ),
            (
                "after",
                json!({"a": 1}),
                "Invalid argument: \"after\" must be a string",
            ),
            (
                "filter",
                json!(5),
                "Invalid argument: \"filter\" must be an object",
            ),
            (
                "filter",
                json!([]),
                "Invalid argument: \"filter\" must be an object",
            ),
            (
                "filter",
                json!("name"),
                "Invalid argument: \"filter\" must be an object",
            ),
        ] {
            let error =
                validate_connection_arguments(&group_by_field(vec![(name.to_string(), value)]))
                    .expect_err(name);
            assert_eq!(error.message, message, "{name}");
            assert_eq!(error.code, "BAD_USER_INPUT", "{name}");
            assert_eq!(error.extensions["subCode"], "INVALID_QUERY_INPUT", "{name}");
            assert_eq!(
                error.extensions["userFriendlyMessage"], "An error occurred.",
                "{name}"
            );
        }

        for (arguments, winner) in [
            (
                vec![("filter", json!(5)), ("first", json!("x"))],
                "Invalid argument: \"first\" must be a number",
            ),
            (
                vec![("after", json!([1])), ("first", json!("x"))],
                "Invalid argument: \"first\" must be a number",
            ),
            (
                vec![("last", json!("x")), ("first", json!("y"))],
                "Invalid argument: \"first\" must be a number",
            ),
            (
                vec![("last", json!("x")), ("filter", json!(5))],
                "Invalid argument: \"last\" must be a number",
            ),
            (
                vec![("offset", json!("x")), ("last", json!("y"))],
                "Invalid argument: \"last\" must be a number",
            ),
            (
                vec![("after", json!([1])), ("last", json!("y"))],
                "Invalid argument: \"last\" must be a number",
            ),
            (
                vec![("before", json!([1])), ("filter", json!(5))],
                "Invalid argument: \"filter\" must be an object",
            ),
            (
                vec![("filter", json!(5)), ("offset", json!("x"))],
                "Invalid argument: \"filter\" must be an object",
            ),
            (
                vec![("before", json!([1])), ("after", json!([2]))],
                "Invalid argument: \"before\" must be a string",
            ),
            (
                vec![("offset", json!("x")), ("after", json!([1]))],
                "Invalid argument: \"after\" must be a string",
            ),
        ] {
            let args = arguments
                .into_iter()
                .map(|(name, value)| (name.to_string(), value))
                .collect();
            let error = validate_connection_arguments(&group_by_field(args)).expect_err("order");
            assert_eq!(error.message, winner);
        }
    }

    #[test]
    fn a_fractional_integer_connection_argument_answers_the_measured_database_text() {
        for (name, value, measured) in [
            ("first", json!(1.5), "2.5"),
            ("first", json!(2.5), "3.5"),
            ("first", json!(0.5), "1.5"),
            ("first", json!(1.25), "2.25"),
            ("last", json!(1.5), "2.5"),
            ("offset", json!(1.5), "1.5"),
            ("offset", json!(9.75), "9.75"),
        ] {
            let number = value.as_f64().expect("fractional connection argument");
            let bumped = if name == "offset" {
                number
            } else {
                number + 1.0
            };
            let rendered = format!("{bumped}");
            assert_eq!(
                rendered, measured,
                "{name} {value} does not follow the measured plus-one rule"
            );
            let error =
                validate_connection_arguments(&group_by_field(vec![(name.to_string(), value)]))
                    .expect_err(name);
            assert_eq!(
                error.message,
                format!("invalid input syntax for type bigint: \"{rendered}\""),
                "{name}"
            );
            assert_eq!(error.code, "BAD_USER_INPUT", "{name}");
            assert!(
                error.extensions.get("subCode").is_none(),
                "{name} carried a subCode: {:?}",
                error.extensions
            );
            assert_eq!(
                error.extensions["userFriendlyMessage"], "Invalid input provided.",
                "{name}"
            );
        }

        for (name, value) in [
            ("first", json!(2.0)),
            ("first", json!(1e20)),
            ("last", json!(3.0)),
            ("offset", json!(4.0)),
            ("offset", json!(0)),
        ] {
            let rendered = value.to_string();
            assert!(
                validate_connection_arguments(&group_by_field(vec![(name.to_string(), value)]))
                    .is_ok(),
                "{name} {rendered} refused although it is a whole number"
            );
        }

        for (arguments, winner) in [
            (
                vec![("first", json!(1.5)), ("filter", json!(5))],
                "Invalid argument: \"filter\" must be an object",
            ),
            (
                vec![("first", json!(1.5)), ("after", json!([1]))],
                "Invalid argument: \"after\" must be a string",
            ),
            (
                vec![("offset", json!(1.5)), ("first", json!(2.5))],
                "invalid input syntax for type bigint: \"3.5\"",
            ),
        ] {
            let args = arguments
                .into_iter()
                .map(|(name, value)| (name.to_string(), value))
                .collect();
            let error = validate_connection_arguments(&group_by_field(args)).expect_err("order");
            assert_eq!(error.message, winner);
        }

        assert!(validate_connection_arguments(&group_by_field(vec![
            (String::from("first"), json!(1.5)),
            (String::from("last"), json!(1)),
        ]))
        .is_ok());
    }

    #[test]
    fn a_non_integer_literal_at_a_required_int_argument_position_names_the_position_and_its_value()
    {
        for (position, literal) in [
            ("limit", json!(1.5)),
            ("limit", json!(-0.5)),
            ("limit", json!("60")),
            ("limit", json!(true)),
            ("conflictPriorityIndex", json!(2.25)),
            ("conflictPriorityIndex", json!([1])),
        ] {
            let field = group_by_field(vec![(position.to_string(), literal.clone())]);
            let error =
                required_int_argument(&field, position).expect_err("the literal is not an integer");
            assert_eq!(
                error.message,
                format!("Int cannot represent non-integer value: {literal}"),
                "{position} {literal}"
            );
            assert_eq!(
                error.code, "GRAPHQL_VALIDATION_FAILED",
                "{position} {literal}"
            );
            assert_eq!(
                *error
                    .locations
                    .expect("the refusal names the argument position"),
                json!([{ "line": 1, "column": 1 }]),
                "{position} {literal} location"
            );
        }

        for (position, literal, expected) in [
            ("limit", json!(5), 5),
            ("limit", json!(1.0), 1),
            ("limit", json!(0), 0),
            ("conflictPriorityIndex", json!(1), 1),
            ("conflictPriorityIndex", json!(3.0), 3),
        ] {
            let field = group_by_field(vec![(position.to_string(), literal.clone())]);
            assert_eq!(
                required_int_argument(&field, position)
                    .expect("a whole number reaches the argument reader"),
                expected,
                "{position} {literal} refused although it is a whole number"
            );
        }

        for (position, literal) in [
            ("limit", None),
            ("limit", Some(json!(null))),
            ("limit", Some(json!(-1))),
            ("conflictPriorityIndex", None),
            ("conflictPriorityIndex", Some(json!(null))),
            ("conflictPriorityIndex", Some(json!(-2))),
        ] {
            let arguments = literal
                .into_iter()
                .map(|value| (position.to_string(), value))
                .collect();
            let field = group_by_field(arguments);
            let error = required_int_argument(&field, position)
                .expect_err("an absent argument is still reported as absent");
            assert_eq!(
                error.message,
                format!("{position} is required"),
                "{position}"
            );
            assert_eq!(error.code, "BAD_USER_INPUT", "{position}");
            assert!(error.locations.is_none(), "{position} carried a location");
        }
    }

    #[test]
    fn the_file_upload_core_roots_stay_served_because_the_shipped_front_caller_reads_them() {
        for (root, document) in [
            (
                "createFileUpload",
                "mutation{ createFileUpload(filename: \"a.txt\", size: 1.0, fileFolder: \"FilesField\", \
                 fieldMetadataId: \"00000000-0000-0000-0000-000000000000\"){ fileId uploadUrl contentType expiresAt } }",
            ),
            (
                "abortFileUpload",
                "mutation{ abortFileUpload(fileId: \"00000000-0000-0000-0000-000000000000\") }",
            ),
        ] {
            assert!(core_root_field(root), "{root} left the core root catalog");
            let messages = core_messages(document, RootClassification::Core);
            assert!(
                messages
                    .iter()
                    .all(|message| !message.starts_with("Cannot query field")),
                "{root} is catalogued but the entry refuses the field the caller selects: {messages:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_mis_shaped_connection_argument_answers_the_measured_response_tuple() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded connection-shape workspace");
        let auth = seeded_connection_auth(&seeded).await;

        for (root, argument, literal, shape) in [
            ("people", "first", "[\"x\"]", "a number"),
            ("people", "filter", "\"x\"", "an object"),
            ("companies", "after", "[1]", "a string"),
            ("people", "offset", "[1]", "a number"),
        ] {
            let (status, body) = live_graphql_body(
                &seeded.state,
                &auth,
                &format!(
                    "query {{ {root}({argument}: {literal}) {{ edges {{ node {{ id }} }} }} }}"
                ),
            )
            .await;
            let first = &body["errors"][0];
            assert_eq!(
                (
                    status,
                    first["extensions"]["code"].as_str().unwrap_or_default(),
                    body.get("data").is_some(),
                ),
                (StatusCode::OK, "BAD_USER_INPUT", true),
                "the live {root}({argument}) envelope diverged: {body}"
            );
            assert_eq!(
                first["message"],
                json!(format!("Invalid argument: \"{argument}\" must be {shape}")),
                "{root} {argument} message"
            );
            assert_eq!(
                first["extensions"]["subCode"],
                json!("INVALID_QUERY_INPUT"),
                "{root} {argument} subCode"
            );
            assert_eq!(
                first["extensions"]["userFriendlyMessage"],
                json!("An error occurred."),
                "{root} {argument} userFriendlyMessage"
            );
            let data = body["data"]
                .as_object()
                .unwrap_or_else(|| panic!("{root} {argument} returned no data object: {body}"));
            assert_eq!(
                data.get(root),
                Some(&Value::Null),
                "{root} {argument} carried rows instead of a null root: {body}"
            );
        }

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_fractional_connection_limit_answers_the_measured_database_envelope() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded fractional-limit workspace");
        let auth = seeded_connection_auth(&seeded).await;

        for (root, argument, literal, rendered) in [
            ("people", "first", "1.5", "2.5"),
            ("companies", "first", "2.5", "3.5"),
            ("people", "last", "0.5", "1.5"),
            ("people", "offset", "9.75", "9.75"),
        ] {
            let (status, body) = live_graphql_body(
                &seeded.state,
                &auth,
                &format!(
                    "query {{ {root}({argument}: {literal}) {{ edges {{ node {{ id }} }} }} }}"
                ),
            )
            .await;
            let first = &body["errors"][0];

            assert_eq!(
                (
                    status,
                    first["extensions"]["code"].as_str().unwrap_or_default(),
                    body.get("data").is_some(),
                ),
                (StatusCode::OK, "BAD_USER_INPUT", true),
                "the live {root}({argument}) envelope diverged: {body}"
            );
            assert_eq!(
                first["message"],
                json!(format!(
                    "invalid input syntax for type bigint: \"{rendered}\""
                )),
                "{root} {argument} message"
            );
            assert_eq!(
                first["extensions"]["userFriendlyMessage"],
                json!("Invalid input provided."),
                "{root} {argument} userFriendlyMessage"
            );
            assert!(
                first["extensions"].get("subCode").is_none(),
                "{root} {argument} carried a subCode: {first}"
            );
            let data = body["data"]
                .as_object()
                .unwrap_or_else(|| panic!("{root} {argument} returned no data object: {body}"));
            assert_eq!(
                data.get(root),
                Some(&Value::Null),
                "{root} {argument} carried rows instead of a null root: {body}"
            );
        }

        for (root, argument, literal) in [("people", "first", "2.0"), ("people", "offset", "1.0")] {
            let (status, body) = live_graphql_body(
                &seeded.state,
                &auth,
                &format!(
                    "query {{ {root}({argument}: {literal}) {{ edges {{ node {{ id }} }} }} }}"
                ),
            )
            .await;

            assert_eq!(status, StatusCode::OK, "{root} {argument} {literal}");
            assert!(
                body.get("errors").is_none(),
                "{root} {argument} {literal} refused although it is a whole number: {body}"
            );
            assert!(
                body["data"][root]["edges"].is_array(),
                "{root} {argument} {literal} lost its edges: {body}"
            );
        }

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_float_literal_at_a_required_int_argument_position_refuses_before_the_handler_runs() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded integer-argument workspace");
        let auth = seeded_connection_auth(&seeded).await;

        for (root, argument, literal, column, document) in [
            (
                "search",
                "limit",
                "1.5",
                8,
                "query{ search(searchInput: \"acme\", limit: 1.5){ edges { node { id } } } }",
            ),
            (
                "mergePeople",
                "conflictPriorityIndex",
                "2.5",
                11,
                "mutation{ mergePeople(ids: [], conflictPriorityIndex: 2.5){ id } }",
            ),
        ] {
            let (status, body) = live_graphql_body(&seeded.state, &auth, document).await;
            let first = &body["errors"][0];

            assert_eq!(status, StatusCode::OK, "{root}({argument}) status: {body}");
            assert_eq!(
                first["message"],
                json!(format!("Int cannot represent non-integer value: {literal}")),
                "{root}({argument}) refusal"
            );
            assert_eq!(
                first["extensions"]["code"],
                json!("GRAPHQL_VALIDATION_FAILED"),
                "{root}({argument}) code: {body}"
            );
            assert!(
                first["extensions"].get("subCode").is_none(),
                "{root}({argument}) carried a subCode: {first}"
            );
            assert_eq!(
                first["locations"],
                json!([{ "line": 1, "column": column }]),
                "{root}({argument}) location: {body}"
            );
            assert!(
                body.get("data").is_none(),
                "{root}({argument}) refused after the handler ran: {body}"
            );
        }

        for (argument, document) in [
            (
                "limit",
                "query{ search(searchInput: \"acme\", limit: 2){ edges { node { id } } } }",
            ),
            (
                "conflictPriorityIndex",
                "mutation{ mergePeople(ids: [], conflictPriorityIndex: 1){ id } }",
            ),
        ] {
            let (status, body) = live_graphql_body(&seeded.state, &auth, document).await;

            assert_eq!(status, StatusCode::OK, "integral {argument}: {body}");
            assert!(
                !body["errors"][0]["message"]
                    .as_str()
                    .unwrap_or_default()
                    .starts_with("Int cannot represent"),
                "integral {argument} refused: {body}"
            );
        }

        test_support::drop_workspace(&seeded).await;
    }

    #[test]
    fn group_by_introspection_exposes_the_plural_root_and_connection_fields() {
        let specs = schema_type_specs(&group_by_schema());
        let query = specs
            .iter()
            .find(|spec| spec["name"] == "Query")
            .expect("Query type");
        let root = query["fields"]
            .as_array()
            .expect("query fields")
            .iter()
            .find(|field| field["name"] == "messagesGroupBy")
            .expect("plural GroupBy root field");
        let args = root["args"].as_array().expect("GroupBy args");
        let arg_names = args
            .iter()
            .map(|arg| arg["name"].as_str().unwrap_or_default())
            .collect::<Vec<_>>();

        assert_eq!(
            arg_names,
            [
                "groupBy",
                "filter",
                "orderBy",
                "orderByForRecords",
                "viewId",
                "limit",
                "offsetForRecords"
            ]
        );
        assert_eq!(root["type"]["kind"], "NON_NULL");
        assert_eq!(root["type"]["ofType"]["kind"], "LIST");
        assert_eq!(args[0]["type"]["kind"], "NON_NULL");

        let connection = specs
            .iter()
            .find(|spec| spec["name"] == "MessageGroupByConnection")
            .expect("GroupBy connection type");
        let connection_fields = connection["fields"]
            .as_array()
            .expect("GroupBy connection fields");
        let field_names = connection_fields
            .iter()
            .map(|field| field["name"].as_str().unwrap_or_default())
            .collect::<Vec<_>>();
        assert!(field_names.contains(&"groupByDimensionValues"));
        assert!(field_names.contains(&"totalCount"));
        assert!(field_names.contains(&"countUniqueValuesText"));

        let input = specs
            .iter()
            .find(|spec| spec["name"] == "MessageGroupByInput")
            .expect("GroupBy input type");
        assert_eq!(input["kind"], "INPUT_OBJECT");
        assert_eq!(input["inputFields"][0]["type"]["name"], "Boolean");
        let group_order = specs
            .iter()
            .find(|spec| spec["name"] == "MessageOrderByWithGroupByInput")
            .expect("GroupBy order input type");
        assert!(group_order["inputFields"]
            .as_array()
            .expect("group order fields")
            .iter()
            .any(|field| field["name"] == "aggregate"));
        assert!(specs
            .iter()
            .any(|spec| spec["name"] == "GroupByDateGranularityInput"));
        let find_input_field = |type_name: &str, field_name: &str| {
            specs
                .iter()
                .find(|spec| spec["name"] == type_name)
                .and_then(|spec| spec["inputFields"].as_array())
                .and_then(|fields| fields.iter().find(|field| field["name"] == field_name))
                .cloned()
                .unwrap_or(Value::Null)
        };
        assert_eq!(
            find_input_field("MessageGroupByInput", "createdAt")["type"]["name"],
            "GroupByDateGranularityInput"
        );
        assert_eq!(
            find_input_field("MessageGroupByInput", "name")["type"]["name"],
            "FullNameGroupByInput"
        );
        assert_eq!(
            find_input_field("MessageGroupByInput", "person")["type"]["name"],
            "PersonGroupByInput"
        );
        assert_eq!(
            find_input_field("MessageOrderByWithGroupByInput", "createdAt")["type"]["name"],
            "OrderByDateGranularityInput"
        );
        assert_eq!(
            find_input_field("MessageOrderByWithGroupByInput", "name")["type"]["name"],
            "FullNameOrderByInput"
        );
        assert_eq!(
            find_input_field("MessageOrderByWithGroupByInput", "person")["type"]["name"],
            "PersonOrderByWithGroupByInput"
        );
        assert!(specs
            .iter()
            .find(|spec| spec["name"] == "MessageGroupByConnection")
            .expect("message group connection")["fields"]
            .as_array()
            .expect("group connection fields")
            .iter()
            .any(|field| field["name"] == "minCurrencyAmountMicros"));
        let sdl = group_by_schema().sdl();
        assert!(sdl.contains("createdAt: GroupByDateGranularityInput"));
        assert!(sdl.contains("name: FullNameGroupByInput"));
        assert!(sdl.contains("person: PersonGroupByInput"));
        assert!(sdl.contains("name: FullNameOrderByInput"));
        assert!(sdl.contains("person: PersonOrderByWithGroupByInput"));
    }

    fn group_by_selection(name: &str) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    fn group_by_field_metadata(
        name: &str,
        field_type: FieldMetadataType,
        settings: Option<Value>,
    ) -> FlatFieldMetadata {
        FlatFieldMetadata {
            name: name.to_string(),
            label: name.to_string(),
            field_type,
            settings,
            ..Default::default()
        }
    }

    #[test]
    fn group_by_rejects_field_types_upstream_cannot_group() {
        for (name, field_type) in [
            ("searchVector", FieldMetadataType::TsVector),
            ("raw", FieldMetadataType::RawJson),
            ("files", FieldMetadataType::Files),
            ("position", FieldMetadataType::Position),
        ] {
            let metadata = group_by_field_metadata(name, field_type, None);
            assert!(validate_groupable_field(&metadata).is_err(), "{name}");
        }

        let one_to_many = group_by_field_metadata(
            "attachments",
            FieldMetadataType::Relation,
            Some(json!({"relationType": "ONE_TO_MANY"})),
        );
        assert!(validate_groupable_field(&one_to_many).is_err());

        let many_to_one = group_by_field_metadata(
            "author",
            FieldMetadataType::Relation,
            Some(json!({"relationType": "MANY_TO_ONE"})),
        );
        assert!(validate_groupable_field(&many_to_one).is_ok());
        assert!(validate_groupable_field(&group_by_field_metadata(
            "subject",
            FieldMetadataType::Text,
            None,
        ))
        .is_ok());
    }

    #[test]
    fn group_by_connection_selections_skip_aggregates_they_do_not_declare() {
        let candidates = group_by_aggregate_candidates(&group_by_schema(), "message");
        assert!(!candidates.is_empty(), "text fields expose aggregates");
        assert!(candidates
            .iter()
            .any(|aggregate| aggregate_result_name(aggregate) == "minCurrencyAmountMicros"));

        let mut field = group_by_field(vec![(String::from("groupBy"), json!([{"subject": true}]))]);
        field.selection = vec![group_by_selection("minSubject")];
        assert!(
            selected_group_by_aggregates(&field, &candidates).is_empty(),
            "undeclared aggregates answer null like the reference instead of erroring"
        );

        field.selection = vec![
            group_by_selection("countUniqueValuesSubject"),
            group_by_selection("edges"),
            group_by_selection("pageInfo"),
            group_by_selection("groupByDimensionValues"),
            group_by_selection("totalCount"),
            group_by_selection("__typename"),
        ];
        let selected = selected_group_by_aggregates(&field, &candidates);
        assert_eq!(selected.len(), 1);
        assert_eq!(
            aggregate_result_name(&selected[0]),
            "countUniqueValuesSubject"
        );
    }

    #[test]
    fn group_by_order_resolves_dimensions_and_forces_aggregate_selection() {
        let candidates = group_by_aggregate_candidates(&group_by_schema(), "message");
        let definitions = vec![GroupByDefinition {
            field_name: String::from("subject"),
            ..Default::default()
        }];
        let mut aggregates = Vec::new();

        for rejected in [
            json!([{"unknownField": "AscNullsLast"}]),
            json!([{"subject": "Desc"}]),
            json!("subject"),
            json!([{"subject": "AscNullsLast"}, {"text": "AscNullsLast"}]),
            json!([{"aggregate": {
                "countUniqueValuesSubject": "AscNullsLast",
                "countEmptySubject": "DescNullsLast"
            }}]),
        ] {
            assert!(
                parse_group_by_order(Some(&rejected), &definitions, &candidates, &mut aggregates,)
                    .is_err(),
                "{rejected}"
            );
        }
        assert!(parse_group_by_order(None, &definitions, &candidates, &mut aggregates).is_ok());
        assert!(aggregates.is_empty());

        let orders = parse_group_by_order(
            Some(&json!([{"aggregate": {"countUniqueValuesSubject": "DescNullsFirst"}}])),
            &definitions,
            &candidates,
            &mut aggregates,
        )
        .expect("aggregate order");
        assert_eq!(
            orders[0].target,
            GroupByOrderTarget::Aggregate(String::from("countUniqueValuesSubject"))
        );
        assert!(
            aggregates
                .iter()
                .any(|aggregate| aggregate_result_name(aggregate) == "countUniqueValuesSubject"),
            "ordering by an aggregate must add it to the executed select list"
        );

        let orders = parse_group_by_order(
            Some(&json!([{"subject": "AscNullsLast"}])),
            &definitions,
            &candidates,
            &mut aggregates,
        )
        .expect("dimension order");
        assert_eq!(orders[0].target, GroupByOrderTarget::Dimension(0));
        assert_eq!(aggregates.len(), 1, "dimension order adds no aggregate");

        let complex_definitions = vec![
            GroupByDefinition {
                field_name: String::from("createdAt"),
                granularity: Granularity::Month,
                ..Default::default()
            },
            GroupByDefinition {
                field_name: String::from("name"),
                sub_field_name: Some(String::from("firstName")),
                ..Default::default()
            },
            GroupByDefinition {
                field_name: String::from("person"),
                relation_target_field_name: Some(String::from("name")),
                ..Default::default()
            },
        ];
        let orders = parse_group_by_order(
            Some(&json!([
                {"createdAt": {"orderBy": "AscNullsLast", "granularity": "MONTH"}},
                {"name": {"firstName": "DescNullsLast"}},
                {"person": {"name": "AscNullsFirst"}}
            ])),
            &complex_definitions,
            &candidates,
            &mut aggregates,
        )
        .expect("date, composite and relation dimension order");
        assert_eq!(
            orders
                .iter()
                .map(|order| order.target.clone())
                .collect::<Vec<_>>(),
            [
                GroupByOrderTarget::Dimension(0),
                GroupByOrderTarget::Dimension(1),
                GroupByOrderTarget::Dimension(2),
            ]
        );
    }

    #[test]
    fn mutation_returning_fields_flatten_composite_selections() {
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let fields = vec![
            FlatFieldMetadata {
                id: Uuid::new_v4(),
                object_metadata_id: object_id,
                field_type: FieldMetadataType::Uuid,
                name: String::from("id"),
                label: String::from("id"),
                ..Default::default()
            },
            FlatFieldMetadata {
                id: Uuid::new_v4(),
                object_metadata_id: object_id,
                field_type: FieldMetadataType::Links,
                name: String::from("domainName"),
                label: String::from("domainName"),
                ..Default::default()
            },
        ];
        let mut maps = FlatWorkspaceMaps::default();
        for field in &fields {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            name_singular: String::from("company"),
            name_plural: String::from("companies"),
            field_ids: fields.iter().map(|field| field.id.to_string()).collect(),
            ..Default::default()
        };
        maps.object_metadata_maps.add(
            object.id.to_string(),
            object.clone(),
            object.universal_identifier.clone(),
            workspace_id.to_string(),
        );
        let schema = WorkspaceSchema::build(&maps);
        let resolver = super::super::schema::RootResolver {
            method: super::super::schema::ResolverMethod::UpdateOne,
            object_name_singular: String::from("company"),
        };
        let selection = |name: &str, selection: Vec<FieldSelection>| FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection,
            spreads: Vec::new(),
            type_condition: None,
        };
        let field = selection(
            "updateCompany",
            vec![selection(
                "domainName",
                vec![selection("primaryLinkUrl", Vec::new())],
            )],
        );

        assert_eq!(
            root_record_fields(&schema, node_selection(&field), &resolver),
            ["id", "domainNamePrimaryLinkUrl"]
        );
    }

    #[test]
    fn direct_field_projection_on_relation_array_evaluates_to_nulls() {
        let record = json!({
            "id": "11111111-1111-1111-1111-111111111111",
            "messages": [
                {
                    "id": "22222222-2222-2222-2222-222222222222",
                    "subject": "Hello",
                    "text": "World"
                }
            ]
        });
        let selection = |name: &str| FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        };
        let messages_selection = FieldSelection {
            alias: None,
            name: "messages".to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: vec![selection("id"), selection("subject"), selection("text")],
            spreads: Vec::new(),
            type_condition: None,
        };
        let projected = project_record(
            &record,
            &[selection("id"), messages_selection],
            "MessageThread",
            &RecordTypeNames::default(),
        );
        assert_eq!(
            projected["messages"],
            json!({
                "id": null,
                "subject": null,
                "text": null
            })
        );
    }

    #[test]
    fn the_upstream_files_selection_projects_file_objects_instead_of_nulls() {
        let file_id = "3f2a1b4c-5d6e-7f80-91a2-b3c4d5e6f708";
        let record = json!({
            "id": "11111111-1111-1111-1111-111111111111",
            "avatarFile": [
                {
                    "fileId": file_id,
                    "label": "portrait.PNG",
                    "extension": ".PNG",
                    "url": format!("/file/files-field/{file_id}")
                }
            ],
            "emptyFile": []
        });
        let selection = |name: &str| FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        };
        let avatar_selection = FieldSelection {
            alias: None,
            name: "avatarFile".to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: vec![
                selection("__typename"),
                selection("fileId"),
                selection("label"),
                selection("extension"),
                selection("url"),
            ],
            spreads: Vec::new(),
            type_condition: None,
        };
        let empty_selection = FieldSelection {
            selection: avatar_selection.selection.clone(),
            ..empty_field_selection("emptyFile")
        };

        let projected = project_record(
            &record,
            &[selection("id"), avatar_selection, empty_selection],
            "Person",
            &RecordTypeNames::default(),
        );

        assert_eq!(
            projected["avatarFile"],
            json!([{
                "__typename": "FileObject",
                "fileId": file_id,
                "label": "portrait.PNG",
                "extension": ".PNG",
                "url": format!("/file/files-field/{file_id}")
            }])
        );
        assert_eq!(projected["emptyFile"], json!([]));
    }

    #[test]
    fn a_files_selection_without_file_id_still_projects_the_upstream_file_object() {
        let file_id = "3f2a1b4c-5d6e-7f80-91a2-b3c4d5e6f709";
        let record = json!({
            "avatarFile": [
                {
                    "fileId": file_id,
                    "label": "portrait.png",
                    "extension": ".png",
                    "url": format!("/file/files-field/{file_id}")
                },
                {
                    "fileId": "9a8b7c6d-5e4f-3210-fedc-ba9876543210",
                    "label": "second.pdf",
                    "extension": ".pdf",
                    "url": "/file/files-field/9a8b7c6d-5e4f-3210-fedc-ba9876543210"
                }
            ],
            "documents": []
        });
        let leaf = |name: &str| FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        };
        let partial = FieldSelection {
            name: "avatarFile".to_string(),
            selection: vec![leaf("label"), leaf("url")],
            ..empty_field_selection("avatarFile")
        };
        let typename_only = FieldSelection {
            name: "documents".to_string(),
            selection: vec![leaf("__typename")],
            ..empty_field_selection("documents")
        };

        let projected = project_record(
            &record,
            &[partial, typename_only],
            "Person",
            &RecordTypeNames::default(),
        );

        assert_eq!(
            projected["avatarFile"],
            json!([
                {
                    "label": "portrait.png",
                    "url": format!("/file/files-field/{file_id}")
                },
                {
                    "label": "second.pdf",
                    "url": "/file/files-field/9a8b7c6d-5e4f-3210-fedc-ba9876543210"
                }
            ]),
            "fileId must not be required in the selection"
        );
        assert_eq!(projected["documents"], json!([]));
    }

    #[test]
    fn a_typename_only_files_selection_reports_the_upstream_file_object_type() {
        let file_id = "3f2a1b4c-5d6e-7f80-91a2-b3c4d5e6f70a";
        let record = json!({
            "avatarFile": [{ "fileId": file_id, "label": "portrait.png" }]
        });
        let typename_only = FieldSelection {
            name: "avatarFile".to_string(),
            selection: vec![FieldSelection {
                alias: None,
                name: "__typename".to_string(),
                line: 1,
                column: 1,
                arguments: Vec::new(),
                selection: Vec::new(),
                spreads: Vec::new(),
                type_condition: None,
            }],
            ..empty_field_selection("avatarFile")
        };

        let projected = project_record(
            &record,
            &[typename_only],
            "Person",
            &RecordTypeNames::default(),
        );

        assert_eq!(
            projected["avatarFile"],
            json!([{ "__typename": "FileObject" }])
        );
    }

    fn empty_field_selection(name: &str) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    #[test]
    fn nested_record_typenames_follow_field_types_and_connection_targets() {
        let names = RecordTypeNames {
            by_object: HashMap::from([(
                String::from("WorkspaceMember"),
                HashMap::from([
                    (String::from("name"), String::from("FullName")),
                    (String::from("createdBy"), String::from("Actor")),
                    (String::from("secondaryLinks"), String::from("Links")),
                    (String::from("company"), String::from("Company")),
                    (String::from("assignedTasks"), String::from("Task")),
                ]),
            )]),
        };
        let record = json!({
            "id": "member-1",
            "name": { "firstName": "Parity", "lastName": "Probe" },
            "createdBy": { "name": "System", "source": "MANUAL" },
            "secondaryLinks": { "secondaryLinks": [{ "url": "https://secondary.test" }] },
            "company": { "id": "company-1", "name": "Acme" },
            "assignedTasks": [{ "id": "task-1" }],
        });
        let node = FieldSelection {
            selection: vec![empty_field_selection("__typename")],
            ..empty_field_selection("node")
        };
        let selections = vec![
            empty_field_selection("__typename"),
            FieldSelection {
                selection: vec![
                    empty_field_selection("__typename"),
                    empty_field_selection("firstName"),
                ],
                ..empty_field_selection("name")
            },
            FieldSelection {
                selection: vec![
                    empty_field_selection("__typename"),
                    empty_field_selection("name"),
                ],
                ..empty_field_selection("createdBy")
            },
            FieldSelection {
                selection: vec![FieldSelection {
                    selection: vec![
                        empty_field_selection("__typename"),
                        empty_field_selection("url"),
                    ],
                    ..empty_field_selection("secondaryLinks")
                }],
                ..empty_field_selection("secondaryLinks")
            },
            FieldSelection {
                selection: vec![
                    empty_field_selection("__typename"),
                    empty_field_selection("name"),
                ],
                ..empty_field_selection("company")
            },
            FieldSelection {
                selection: vec![
                    empty_field_selection("__typename"),
                    FieldSelection {
                        selection: vec![empty_field_selection("__typename"), node],
                        ..empty_field_selection("edges")
                    },
                ],
                ..empty_field_selection("assignedTasks")
            },
        ];

        let projected = project_record(&record, &selections, "WorkspaceMember", &names);

        assert_eq!(projected["__typename"], json!("WorkspaceMember"));
        assert_eq!(projected["name"]["__typename"], json!("FullName"));
        assert_eq!(projected["createdBy"]["__typename"], json!("Actor"));
        assert_eq!(
            projected["secondaryLinks"]["secondaryLinks"][0]["__typename"],
            json!("SecondaryLink")
        );
        assert_eq!(projected["company"]["__typename"], json!("Company"));
        assert_eq!(
            projected["assignedTasks"]["__typename"],
            json!("TaskConnection")
        );
        assert_eq!(
            projected["assignedTasks"]["edges"][0]["__typename"],
            json!("TaskEdge")
        );
        assert_eq!(
            projected["assignedTasks"]["edges"][0]["node"]["__typename"],
            json!("Task")
        );
    }

    #[test]
    fn database_user_input_errors_keep_the_upstream_code_and_guidance() {
        let error = runner_graphql_error(
            crate::query::runner::RunnerError::new_with_user_friendly(
                "BAD_USER_INPUT",
                "A duplicate entry was detected: unique constraint person.email_unique was violated",
                "This record already exists. Please check your data and try again.",
            ),
        )
        .to_json();

        assert_eq!(error["extensions"]["code"], json!("BAD_USER_INPUT"));
        assert_eq!(
            error["extensions"]["userFriendlyMessage"],
            json!("This record already exists. Please check your data and try again.")
        );
        assert!(error["extensions"].get("subCode").is_none());
    }

    #[tokio::test]
    async fn bulk_graphql_and_rest_mutations_publish_after_commit_to_sse_and_webhooks() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!(
                "skipping bulk record event regression: NUDGE_TEST_DATABASE_URL is not set, \
                 run it through tools/test-workspace.sh"
            );
            return;
        };
        let Some(redis_url) = crate::test_support::test_redis_url() else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeding isolated bulk event workspace");
        let state = seeded.state.clone();
        let workspace_id = seeded.workspace_id;
        let maps = crate::metadata::flat::load_workspace_flat_maps(&state.core_pool, workspace_id)
            .await
            .expect("loading bulk event workspace metadata");
        let workspace_schema = WorkspaceSchema::build(&maps);
        let cached = workspace_cache::entry_for_tests(workspace_id, maps.clone())
            .expect("cached bulk event workspace entry");
        let runner_schema = Arc::new(runner_schema(&seeded).await);
        let company = runner_schema
            .object("company")
            .expect("company runner model");
        let company_table = format!(
            "{}.{}",
            crate::query::repository::quote_identifier(&company.shape.schema_name)
                .expect("quoted company schema"),
            crate::query::repository::quote_identifier(&company.shape.table_name)
                .expect("quoted company table")
        );
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let webhook_url = format!("http://{address}/hook");
        let webhook_id = Uuid::new_v4();
        let application_id: Uuid = sqlx::query_scalar(
            "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("loading test workspace application");
        sqlx::query(
            "INSERT INTO core.webhook \
             (id, \"targetUrl\", operations, secret, \"workspaceId\", \"applicationId\", \"universalIdentifier\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(webhook_id)
        .bind(&webhook_url)
        .bind(vec!["company.*"])
        .bind("bulk-event-regression-secret")
        .bind(workspace_id)
        .bind(application_id)
        .bind(webhook_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the bulk event webhook");
        let webhook_role_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.role \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\", \"canReadAllObjectRecords\") \
             VALUES ($1, $2, 'Bulk Event Webhook Role', $3, $4, true)",
        )
        .bind(webhook_role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the bulk event webhook role");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"webhookId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(workspace_id)
        .bind(webhook_role_id)
        .bind(webhook_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("binding the bulk event webhook role");

        let (receiver_ready, receiver_ready_rx) = oneshot::channel();
        let (receiver_finish, receiver_finish_rx) = oneshot::channel();
        let receiver_pool = state.core_pool.clone();
        let receiver_table = company_table.clone();
        let receiver = tokio::spawn(async move {
            let mut payloads = Vec::new();
            for _ in 0..12 {
                let (mut socket, _) =
                    tokio::time::timeout(Duration::from_secs(20), listener.accept())
                        .await
                        .expect("waiting for bulk webhook delivery")
                        .expect("accepting bulk webhook delivery");
                let request = read_test_webhook_request(&mut socket).await;
                let header_end = request
                    .windows(4)
                    .position(|window| window == b"\r\n\r\n")
                    .expect("webhook request headers")
                    + 4;
                let payload: Value = serde_json::from_slice(&request[header_end..])
                    .expect("webhook request payload");
                let record_id =
                    Uuid::parse_str(payload["record"]["id"].as_str().expect("webhook record id"))
                        .expect("webhook record id UUID");
                let record_exists: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
                    "SELECT EXISTS (SELECT 1 FROM {receiver_table} WHERE id = $1)"
                )))
                .bind(record_id)
                .fetch_one(&receiver_pool)
                .await
                .expect("checking committed webhook record");
                assert!(record_exists);
                payloads.push(payload);
                socket
                    .write_all(
                        b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await
                    .unwrap();
            }
            let _ = receiver_ready.send(());
            let _ = receiver_finish_rx.await;
            if let Ok(Ok((mut socket, _))) =
                tokio::time::timeout(Duration::from_millis(1500), listener.accept()).await
            {
                let request = read_test_webhook_request(&mut socket).await;
                let header_end = request
                    .windows(4)
                    .position(|window| window == b"\r\n\r\n")
                    .expect("extra webhook request headers")
                    + 4;
                payloads.push(
                    serde_json::from_slice(&request[header_end..])
                        .expect("extra webhook request payload"),
                );
                let _ = socket
                    .write_all(
                        b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await;
            }
            payloads
        });

        let redis = redis::Client::open(redis_url).expect("opening isolated webhook Redis");
        assert!(crate::webhook::install_webhook_dispatcher(
            state.core_pool.clone(),
            redis,
            state.metadata_cache.clone(),
            state.permission_cache.clone(),
            true,
        ));

        let auth = event_test_auth();
        let event_stream_id = format!("bulk-{}", Uuid::new_v4().simple());
        let mut event_stream = state
            .event_streams
            .open(workspace_id, event_stream_id.clone(), &auth)
            .expect("opening bulk record event stream");
        assert!(state.event_streams.add_query(
            workspace_id,
            &event_stream_id,
            &auth,
            "bulk-company-query".to_string(),
            crate::events::RecordOperationSignature::parse(json!({
                "objectNameSingular": "company",
                "variables": { "filter": {} }
            }))
            .expect("company event query signature"),
            company_readable_mask(&state, workspace_id).await,
        ));

        let graphql_request = parse_request(GraphqlRequestBody {
            query: Some(
                "mutation { createCompanies(data: [{ name: \"GraphQL Bulk One\" }, { name: \"GraphQL Bulk Two\" }]) { id name } }"
                    .to_string(),
            ),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parsing GraphQL bulk create");
        let selected = select_operation(&graphql_request).expect("selecting bulk create");
        let graphql_created = execute_workspace(
            &state,
            workspace_id,
            &cached,
            &auth,
            &selected.field,
            &graphql_request,
            &HeaderMap::new(),
            false,
        )
        .await
        .expect("executing GraphQL bulk create");
        assert_eq!(graphql_created.as_array().map(Vec::len), Some(2));
        let graphql_ids = graphql_created
            .as_array()
            .unwrap()
            .iter()
            .map(|record| record["id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>();
        let graphql_events = drain_record_events(&mut event_stream);
        assert_eq!(graphql_events.len(), 1);
        assert_sse_actions(&graphql_events, &["created"], 2);

        let graphql_filter_ids = graphql_ids
            .iter()
            .map(|id| format!("\"{id}\""))
            .collect::<Vec<_>>()
            .join(", ");
        let graphql_update_request = parse_request(GraphqlRequestBody {
            query: Some(format!(
                "mutation {{ updateManyCompanies(filter: {{ id: {{ in: [{graphql_filter_ids}] }} }}, data: {{ name: \"GraphQL Bulk Updated\" }}) {{ id name }} }}"
            )),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parsing GraphQL bulk update");
        let selected = select_operation(&graphql_update_request).expect("selecting bulk update");
        let graphql_updated = execute_workspace(
            &state,
            workspace_id,
            &cached,
            &auth,
            &selected.field,
            &graphql_update_request,
            &HeaderMap::new(),
            false,
        )
        .await
        .expect("executing GraphQL bulk update");
        assert_eq!(graphql_updated.as_array().map(Vec::len), Some(2));
        let graphql_update_events = drain_record_events(&mut event_stream);
        assert_eq!(graphql_update_events.len(), 1);
        assert_sse_actions(&graphql_update_events, &["updated"], 2);

        let actor = ActorContext::from_auth(&auth);
        let rest_created = super::super::rest::dispatch_rest(
            &state,
            &maps,
            &workspace_schema,
            &runner_schema,
            &Method::POST,
            &["batch", "companies"],
            &HashMap::new(),
            json!({
                "data": [
                    { "name": "REST Bulk One" },
                    { "name": "REST Bulk Two" }
                ]
            }),
            actor.clone(),
        )
        .await
        .expect("executing REST bulk create");
        assert_eq!(rest_created.status(), StatusCode::CREATED);
        let rest_created_body = axum::body::to_bytes(rest_created.into_body(), 1024 * 1024)
            .await
            .expect("reading REST bulk create response");
        let rest_created_json: Value =
            serde_json::from_slice(&rest_created_body).expect("REST bulk create JSON");
        let rest_ids = rest_created_json["data"]["createCompanies"]
            .as_array()
            .expect("REST bulk create records")
            .iter()
            .map(|record| record["id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>();
        assert_eq!(rest_ids.len(), 2);
        let rest_create_events = drain_record_events(&mut event_stream);
        assert_eq!(rest_create_events.len(), 1);
        assert_sse_actions(&rest_create_events, &["created"], 2);

        let mut parameters = HashMap::new();
        parameters.insert(
            "filter".to_string(),
            format!(
                "id[in]:{}",
                serde_json::to_string(&rest_ids).expect("serializing the record id filter")
            ),
        );
        let rest_updated = super::super::rest::dispatch_rest(
            &state,
            &maps,
            &workspace_schema,
            &runner_schema,
            &Method::PATCH,
            &["companies"],
            &parameters,
            json!({ "data": { "name": "REST Bulk Updated" } }),
            actor.clone(),
        )
        .await
        .expect("executing REST bulk update");
        assert!(rest_updated.status().is_success());
        let rest_updated_body = axum::body::to_bytes(rest_updated.into_body(), 1024 * 1024)
            .await
            .expect("reading REST bulk update response");
        assert!(serde_json::from_slice::<Value>(&rest_updated_body).is_ok());
        let rest_update_events = drain_record_events(&mut event_stream);
        assert_eq!(rest_update_events.len(), 1);
        assert_sse_actions(&rest_update_events, &["updated"], 2);

        tokio::time::timeout(Duration::from_secs(20), receiver_ready_rx)
            .await
            .expect("waiting for all committed webhook deliveries")
            .expect("webhook receiver signal");
        let constraint = crate::query::repository::quote_identifier(&format!(
            "bulk_event_rollback_{}",
            Uuid::new_v4().simple()
        ))
        .expect("quoted rollback test constraint");
        let name_column = crate::query::repository::quote_identifier(
            &company
                .shape
                .column("name")
                .expect("company name column")
                .column_name,
        )
        .expect("quoted company name column");
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "ALTER TABLE {company_table} ADD CONSTRAINT {constraint} CHECK ({name_column} <> 'Bulk Rollback Failure')"
        )))
        .execute(&state.core_pool)
        .await
        .expect("adding isolated rollback constraint");
        let mut rollback_parameters = HashMap::new();
        rollback_parameters.insert(
            "filter".to_string(),
            format!(
                "id[in]:{}",
                serde_json::to_string(&rest_ids).expect("serializing the record id filter")
            ),
        );
        let rolled_back = super::super::rest::dispatch_rest(
            &state,
            &maps,
            &workspace_schema,
            &runner_schema,
            &Method::PATCH,
            &["companies"],
            &rollback_parameters,
            json!({ "data": { "name": "Bulk Rollback Failure" } }),
            actor,
        )
        .await;
        assert!(rolled_back.is_err());
        assert!(drain_record_events(&mut event_stream).is_empty());
        let unchanged: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {company_table} WHERE id = ANY($1::uuid[]) AND name = 'REST Bulk Updated'"
        )))
        .bind(
            rest_ids
                .iter()
                .map(|id| Uuid::parse_str(id).unwrap())
                .collect::<Vec<_>>(),
        )
        .fetch_one(&state.core_pool)
        .await
        .expect("checking rolled-back company names");
        assert_eq!(unchanged, 2);
        let _ = receiver_finish.send(());
        let webhook_payloads = receiver.await.expect("joining webhook receiver");
        assert_eq!(webhook_payloads.len(), 12);
        let mut event_names = HashMap::new();
        let mut event_ids = std::collections::HashSet::new();
        for payload in webhook_payloads {
            *event_names
                .entry(payload["eventName"].as_str().unwrap().to_string())
                .or_insert(0usize) += 1;
            assert!(event_ids.insert(payload["eventId"].as_str().unwrap().to_string()));
        }
        assert_eq!(event_names.get("company.created"), Some(&4));
        assert_eq!(event_names.get("company.upserted"), Some(&4));
        assert_eq!(event_names.get("company.updated"), Some(&4));
        assert_eq!(event_names.len(), 3);
        assert_eq!(event_ids.len(), 12);
        assert_ne!(graphql_ids[0], graphql_ids[1]);
    }

    async fn seed_event_role(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        label: &str,
        all_object_records: bool,
    ) -> Uuid {
        let role_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\", \
              \"canReadAllObjectRecords\", \"canUpdateAllObjectRecords\") \
             VALUES ($1, $2, $3, $4, $5, $6, $6)",
        )
        .bind(role_id)
        .bind(Uuid::new_v4())
        .bind(label)
        .bind(application_id)
        .bind(workspace_id)
        .bind(all_object_records)
        .execute(&state.core_pool)
        .await
        .expect("inserting the event subscriber role");
        role_id
    }

    async fn seed_event_subscriber(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        role_id: Uuid,
    ) -> AuthContext {
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.user (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("events-{}@example.test", user_id.simple()))
            .execute(&state.core_pool)
            .await
            .expect("inserting the event subscriber user");
        let user_workspace_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("inserting the event subscriber membership");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \
              \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(workspace_id)
        .bind(role_id)
        .bind(user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("targeting the role at the event subscriber");

        AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    fn company_event_signature() -> crate::events::RecordOperationSignature {
        crate::events::RecordOperationSignature::parse(json!({
            "objectNameSingular": "company",
            "variables": { "filter": {} }
        }))
        .expect("company event query signature")
    }

    async fn company_readable_mask(
        state: &AppState,
        workspace_id: Uuid,
    ) -> crate::events::record::RecordEventMask {
        let object_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.\"objectMetadata\" \
             WHERE \"workspaceId\" = $1 AND \"nameSingular\" = 'company'",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("loading the company object metadata");
        let mut permissions = crate::permissions::RoleRecordsPermissions::default();
        permissions.objects.insert(
            object_id.to_string(),
            crate::permissions::ObjectRecordsPermissions {
                object_metadata_id: object_id.to_string(),
                can_read_all_records: true,
                ..Default::default()
            },
        );
        crate::events::record::RecordEventMask::from_records_permissions(&permissions)
    }

    fn delivered_record_events(payloads: &[Value], query_id: &str) -> Vec<Value> {
        payloads
            .iter()
            .flat_map(|payload| {
                payload["objectRecordEventsWithQueryIds"]
                    .as_array()
                    .into_iter()
                    .flatten()
            })
            .map(|entry| {
                assert_eq!(entry["queryIds"], json!([query_id]));
                entry["objectRecordEvent"].clone()
            })
            .collect()
    }

    async fn run_company_mutation(
        state: &AppState,
        workspace_id: Uuid,
        cached: &workspace_cache::CachedWorkspace,
        auth: &AuthContext,
        document: &str,
    ) -> Value {
        let request = parse_request(GraphqlRequestBody {
            query: Some(document.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parsing the company mutation");
        let selected = select_operation(&request).expect("selecting the company mutation");

        execute_workspace(
            state,
            workspace_id,
            cached,
            auth,
            &selected.field,
            &request,
            &HeaderMap::new(),
            false,
        )
        .await
        .expect("executing the company mutation")
    }

    #[tokio::test]
    async fn record_event_streams_mask_the_fields_each_subscriber_cannot_read() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!(
                "skipping per-subscriber masking regression: NUDGE_TEST_DATABASE_URL is not set, \
                 run it through tools/test-workspace.sh"
            );
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeding the masked event workspace");
        let state = seeded.state.clone();
        let workspace_id = seeded.workspace_id;
        let maps = crate::metadata::flat::load_workspace_flat_maps(&state.core_pool, workspace_id)
            .await
            .expect("loading the masked event workspace metadata");
        let cached = workspace_cache::entry_for_tests(workspace_id, maps)
            .expect("cached test workspace entry");
        let application_id: Uuid = sqlx::query_scalar(
            "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("loading the masked event workspace application");
        let (company_object_id, domain_name_id): (Uuid, Uuid) = sqlx::query_as(
            "SELECT f.\"objectMetadataId\", f.id FROM core.\"fieldMetadata\" f \
             JOIN core.\"objectMetadata\" o ON o.id = f.\"objectMetadataId\" \
             WHERE f.\"workspaceId\" = $1 AND o.\"nameSingular\" = 'company' \
             AND f.name = 'domainName'",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("loading the company domainName field metadata");
        let restricted_role_id =
            seed_event_role(&state, workspace_id, application_id, "Masked Member", true).await;
        sqlx::query(
            "INSERT INTO core.\"fieldPermission\" \
             (\"roleId\", \"objectMetadataId\", \"fieldMetadataId\", \"canReadFieldValue\", \
              \"workspaceId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, false, $4, $5, $6)",
        )
        .bind(restricted_role_id)
        .bind(company_object_id)
        .bind(domain_name_id)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("hiding the domainName value from the restricted role");
        let reader_role_id = seed_event_role(
            &state,
            workspace_id,
            application_id,
            "Readable Member",
            true,
        )
        .await;
        let open_auth =
            seed_event_subscriber(&state, workspace_id, application_id, reader_role_id).await;
        let restricted_auth =
            seed_event_subscriber(&state, workspace_id, application_id, restricted_role_id).await;
        state.permission_cache.invalidate_workspace(workspace_id);

        let open_mask =
            crate::metadata::api::handlers::stream_record_event_mask(&state, &open_auth)
                .await
                .expect("deriving the open subscriber record mask");
        let restricted_mask =
            crate::metadata::api::handlers::stream_record_event_mask(&state, &restricted_auth)
                .await
                .expect("deriving the restricted subscriber record mask");
        assert_eq!(open_mask.unreadable_fields(company_object_id), None);
        assert_eq!(
            restricted_mask.unreadable_fields(company_object_id),
            Some(&std::collections::HashSet::from([domain_name_id]))
        );

        let open_stream_id = format!("mask-open-{}", Uuid::new_v4().simple());
        let restricted_stream_id = format!("mask-restricted-{}", Uuid::new_v4().simple());
        let mut open_stream = state
            .event_streams
            .open(workspace_id, open_stream_id.clone(), &open_auth)
            .expect("opening the readable subscriber stream");
        let mut restricted_stream = state
            .event_streams
            .open(workspace_id, restricted_stream_id.clone(), &restricted_auth)
            .expect("opening the restricted subscriber stream");
        assert!(state.event_streams.add_query(
            workspace_id,
            &open_stream_id,
            &open_auth,
            String::from("open-query"),
            company_event_signature(),
            open_mask,
        ));
        assert!(state.event_streams.add_query(
            workspace_id,
            &restricted_stream_id,
            &restricted_auth,
            String::from("restricted-query"),
            company_event_signature(),
            restricted_mask,
        ));

        let actor = event_test_auth();
        let batch = run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &actor,
            "mutation { createCompanies(data: [ \
             { name: \"Masked Origin A\", domainName: { primaryLinkUrl: \"https://masked-a.test\" } }, \
             { name: \"Masked Origin B\", domainName: { primaryLinkUrl: \"https://masked-b.test\" } } \
             ], upsert: true) { id name } }",
        )
        .await;
        let created_ids = batch
            .as_array()
            .expect("bulk upsert records")
            .iter()
            .map(|record| {
                record["id"]
                    .as_str()
                    .expect("upserted record id")
                    .to_string()
            })
            .collect::<Vec<_>>();
        assert_eq!(created_ids.len(), 2);
        let open_created =
            delivered_record_events(&drain_record_events(&mut open_stream), "open-query");
        let restricted_created = delivered_record_events(
            &drain_record_events(&mut restricted_stream),
            "restricted-query",
        );
        assert_eq!(open_created.len(), 2);
        assert_eq!(restricted_created.len(), 2);
        for event in &open_created {
            assert_eq!(event["action"], json!("created"));
            assert!(event["properties"]["after"]["domainName"]
                .get("primaryLinkUrl")
                .is_some());
        }
        for event in &restricted_created {
            assert_eq!(event["action"], json!("created"));
            assert!(event["properties"]["after"].get("domainName").is_none());
        }

        run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &actor,
            "mutation { createCompanies(data: [ \
             { name: \"Masked Renamed A\", domainName: { primaryLinkUrl: \"https://masked-a.test\" } }, \
             { name: \"Masked Renamed B\", domainName: { primaryLinkUrl: \"https://masked-b.test\" } } \
             ], upsert: true) { id name } }",
        )
        .await;
        let open_batch =
            delivered_record_events(&drain_record_events(&mut open_stream), "open-query");
        let restricted_batch = delivered_record_events(
            &drain_record_events(&mut restricted_stream),
            "restricted-query",
        );
        assert_eq!(open_batch.len(), 2);
        assert_eq!(restricted_batch.len(), 2);
        for event in &open_batch {
            assert_eq!(event["action"], json!("updated"));
            assert!(event["properties"]["after"]["domainName"]
                .get("primaryLinkUrl")
                .is_some());
            let updated_fields = event["properties"]["updatedFields"]
                .as_array()
                .expect("readable updated fields");
            assert!(updated_fields.contains(&json!("name")));
        }
        for event in &restricted_batch {
            assert_eq!(event["action"], json!("updated"));
            let properties = &event["properties"];
            assert!(properties["after"].get("domainName").is_none());
            assert!(properties["before"].get("domainName").is_none());
            assert!(properties["diff"].get("domainName").is_none());
            let updated_fields = properties["updatedFields"]
                .as_array()
                .expect("masked updated fields");
            assert!(!updated_fields.contains(&json!("domainName")));
            assert!(updated_fields.contains(&json!("name")));
        }

        let single_id = created_ids[0].clone();
        run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &actor,
            &format!(
                "mutation {{ updateCompany(id: \"{single_id}\", data: {{ \
                 name: \"Masked Single Update\", \
                 domainName: {{ primaryLinkUrl: \"https://masked-single.test\" }} \
                 }}) {{ id name }} }}"
            ),
        )
        .await;
        let open_single =
            delivered_record_events(&drain_record_events(&mut open_stream), "open-query");
        let restricted_single = delivered_record_events(
            &drain_record_events(&mut restricted_stream),
            "restricted-query",
        );
        assert_eq!(open_single.len(), 1);
        assert_eq!(restricted_single.len(), 1);
        assert_eq!(
            open_single[0]["properties"]["after"]["domainName"]["primaryLinkUrl"],
            json!("masked-single.test")
        );
        assert_eq!(
            open_single[0]["properties"]["before"]["domainName"]["primaryLinkUrl"],
            json!("masked-a.test")
        );
        assert!(open_single[0]["properties"]["diff"]
            .get("domainName")
            .is_some());
        assert!(open_single[0]["properties"]["updatedFields"]
            .as_array()
            .expect("readable single updated fields")
            .contains(&json!("domainName")));
        assert!(restricted_single[0]["properties"]["after"]
            .get("domainName")
            .is_none());
        assert!(restricted_single[0]["properties"]["before"]
            .get("domainName")
            .is_none());
        assert!(restricted_single[0]["properties"]["diff"]
            .get("domainName")
            .is_none());
        let masked_updated_fields = restricted_single[0]["properties"]["updatedFields"]
            .as_array()
            .expect("masked single updated fields");
        assert!(!masked_updated_fields.contains(&json!("domainName")));
        assert!(masked_updated_fields.contains(&json!("name")));

        run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &actor,
            &format!(
                "mutation {{ updateCompany(id: \"{single_id}\", data: {{ \
                 domainName: {{ primaryLinkUrl: \"https://masked-only.test\" }} \
                 }}) {{ id name }} }}"
            ),
        )
        .await;
        let hidden_only =
            delivered_record_events(&drain_record_events(&mut open_stream), "open-query");
        assert_eq!(hidden_only.len(), 1);
        assert_eq!(hidden_only[0]["action"], json!("updated"));
        assert_eq!(
            hidden_only[0]["properties"]["updatedFields"],
            json!(["domainName"])
        );
        assert!(drain_record_events(&mut restricted_stream).is_empty());
    }

    #[tokio::test]
    async fn record_event_streams_drop_records_each_subscriber_cannot_read() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!(
                "skipping per-subscriber record access regression: NUDGE_TEST_DATABASE_URL is not \
                 set, run it through tools/test-workspace.sh"
            );
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeding the record access workspace");
        let state = seeded.state.clone();
        let workspace_id = seeded.workspace_id;
        let maps = crate::metadata::flat::load_workspace_flat_maps(&state.core_pool, workspace_id)
            .await
            .expect("loading the record access workspace metadata");
        let cached = workspace_cache::entry_for_tests(workspace_id, maps)
            .expect("cached test workspace entry");
        let application_id: Uuid = sqlx::query_scalar(
            "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("loading the record access workspace application");
        let (company_object_id, name_field_id): (Uuid, Uuid) = sqlx::query_as(
            "SELECT o.id, f.id FROM core.\"fieldMetadata\" f \
             JOIN core.\"objectMetadata\" o ON o.id = f.\"objectMetadataId\" \
             WHERE f.\"workspaceId\" = $1 AND o.\"nameSingular\" = 'company' AND f.name = 'name'",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("loading the company name field metadata");

        let reader_role_id = seed_event_role(
            &state,
            workspace_id,
            application_id,
            "Readable Member",
            true,
        )
        .await;
        let denied_role_id = seed_event_role(
            &state,
            workspace_id,
            application_id,
            "No Read Member",
            false,
        )
        .await;
        let criteria_role_id = seed_event_role(
            &state,
            workspace_id,
            application_id,
            "Criteria Member",
            false,
        )
        .await;
        for role_id in [denied_role_id, criteria_role_id] {
            sqlx::query(
                "INSERT INTO core.\"objectPermission\" \
                 (\"roleId\", \"objectMetadataId\", \"canReadObjectRecords\", \"workspaceId\", \
                  \"universalIdentifier\", \"applicationId\") \
                 VALUES ($1, $2, false, $3, $4, $5)",
            )
            .bind(role_id)
            .bind(company_object_id)
            .bind(workspace_id)
            .bind(Uuid::new_v4())
            .bind(application_id)
            .execute(&state.core_pool)
            .await
            .expect("denying company record reads for the role");
        }
        sqlx::query(
            "INSERT INTO core.\"rowLevelPermissionRule\" \
             (id, \"workspaceId\", \"universalIdentifier\", \"applicationId\", \"roleId\", \
              \"objectMetadataId\", \"canReadRecords\") \
             VALUES ($1, $2, $3, $4, $5, $6, true)",
        )
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(criteria_role_id)
        .bind(company_object_id)
        .execute(&state.core_pool)
        .await
        .expect("adding the criteria read rule");
        let rule_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.\"rowLevelPermissionRule\" WHERE \"roleId\" = $1",
        )
        .bind(criteria_role_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("loading the criteria read rule");
        sqlx::query(
            "INSERT INTO core.\"rowLevelPermissionPredicate\" \
             (\"universalIdentifier\", \"applicationId\", \"fieldMetadataId\", \"objectMetadataId\", \
              operand, value, \"workspaceId\", \"roleId\", \"rowLevelPermissionRuleId\") \
             VALUES ($1, $2, $3, $4, 'IS', '\"Account Visible Co\"', $5, $6, $7)",
        )
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(name_field_id)
        .bind(company_object_id)
        .bind(workspace_id)
        .bind(criteria_role_id)
        .bind(rule_id)
        .execute(&state.core_pool)
        .await
        .expect("adding the criteria read predicate");

        let open_auth =
            seed_event_subscriber(&state, workspace_id, application_id, reader_role_id).await;
        let denied_auth =
            seed_event_subscriber(&state, workspace_id, application_id, denied_role_id).await;
        let criteria_auth =
            seed_event_subscriber(&state, workspace_id, application_id, criteria_role_id).await;
        state.permission_cache.invalidate_workspace(workspace_id);

        let open_stream_id = format!("access-open-{}", Uuid::new_v4().simple());
        let denied_stream_id = format!("access-denied-{}", Uuid::new_v4().simple());
        let criteria_stream_id = format!("access-criteria-{}", Uuid::new_v4().simple());
        let orphan_stream_id = format!("access-orphan-{}", Uuid::new_v4().simple());
        let mut open_stream = state
            .event_streams
            .open(workspace_id, open_stream_id.clone(), &open_auth)
            .expect("opening the readable subscriber stream");
        let mut denied_stream = state
            .event_streams
            .open(workspace_id, denied_stream_id.clone(), &denied_auth)
            .expect("opening the denied subscriber stream");
        let mut criteria_stream = state
            .event_streams
            .open(workspace_id, criteria_stream_id.clone(), &criteria_auth)
            .expect("opening the criteria subscriber stream");
        let orphan_auth =
            seed_event_subscriber(&state, workspace_id, application_id, reader_role_id).await;
        let mut orphan_stream = state
            .event_streams
            .open(workspace_id, orphan_stream_id.clone(), &orphan_auth)
            .expect("opening the unlisted-object subscriber stream");
        for (stream_id, auth, query_id) in [
            (open_stream_id.as_str(), &open_auth, "open-query"),
            (denied_stream_id.as_str(), &denied_auth, "denied-query"),
            (
                criteria_stream_id.as_str(),
                &criteria_auth,
                "criteria-query",
            ),
        ] {
            let mask = crate::metadata::api::handlers::stream_record_event_mask(&state, auth)
                .await
                .expect("deriving the subscriber record mask");
            assert!(state.event_streams.add_query(
                workspace_id,
                stream_id,
                auth,
                String::from(query_id),
                company_event_signature(),
                mask,
            ));
        }
        assert!(state.event_streams.add_query(
            workspace_id,
            &orphan_stream_id,
            &orphan_auth,
            String::from("orphan-query"),
            company_event_signature(),
            crate::events::record::RecordEventMask::from_records_permissions(
                &crate::permissions::RoleRecordsPermissions {
                    can_read_all_records: true,
                    ..Default::default()
                }
            ),
        ));

        let actor = event_test_auth();
        let batch = run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &actor,
            "mutation { createCompanies(data: [ \
             { name: \"Account Visible Co\", domainName: { primaryLinkUrl: \"https://visible.test\" } }, \
             { name: \"Account Hidden Co\", domainName: { primaryLinkUrl: \"https://hidden.test\" } } \
             ], upsert: true) { id name } }",
        )
        .await;
        let records = batch.as_array().expect("bulk created records");
        assert_eq!(records.len(), 2);
        let record_id = |name: &str| {
            records
                .iter()
                .find(|record| record["name"] == json!(name))
                .and_then(|record| record["id"].as_str())
                .expect("created record id")
                .to_string()
        };
        let visible_id = record_id("Account Visible Co");
        let hidden_id = record_id("Account Hidden Co");

        let open_created =
            delivered_record_events(&drain_record_events(&mut open_stream), "open-query");
        let denied_created =
            delivered_record_events(&drain_record_events(&mut denied_stream), "denied-query");
        let criteria_created =
            delivered_record_events(&drain_record_events(&mut criteria_stream), "criteria-query");
        assert_eq!(open_created.len(), 2);
        assert!(denied_created.is_empty());
        assert_eq!(criteria_created.len(), 1);
        assert_eq!(
            criteria_created[0]["properties"]["after"]["name"],
            json!("Account Visible Co")
        );
        assert!(criteria_created[0]["properties"]["after"]
            .get("domainName")
            .is_some());
        assert!(
            delivered_record_events(&drain_record_events(&mut orphan_stream), "orphan-query")
                .is_empty()
        );

        run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &actor,
            &format!(
                "mutation {{ updateCompany(id: \"{hidden_id}\", data: {{ \
                 name: \"Account Hidden Renamed\" }}) {{ id name }} }}"
            ),
        )
        .await;
        let open_hidden =
            delivered_record_events(&drain_record_events(&mut open_stream), "open-query");
        let denied_hidden =
            delivered_record_events(&drain_record_events(&mut denied_stream), "denied-query");
        let criteria_hidden =
            delivered_record_events(&drain_record_events(&mut criteria_stream), "criteria-query");
        assert_eq!(open_hidden.len(), 1);
        assert_eq!(open_hidden[0]["action"], json!("updated"));
        assert!(denied_hidden.is_empty());
        assert!(criteria_hidden.is_empty());
        assert!(
            delivered_record_events(&drain_record_events(&mut orphan_stream), "orphan-query")
                .is_empty()
        );

        run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &actor,
            &format!("mutation {{ deleteCompany(id: \"{visible_id}\") {{ id name }} }}"),
        )
        .await;
        let open_deleted =
            delivered_record_events(&drain_record_events(&mut open_stream), "open-query");
        let denied_deleted =
            delivered_record_events(&drain_record_events(&mut denied_stream), "denied-query");
        let criteria_deleted =
            delivered_record_events(&drain_record_events(&mut criteria_stream), "criteria-query");
        assert_eq!(open_deleted.len(), 1);
        assert_eq!(open_deleted[0]["action"], json!("deleted"));
        assert!(denied_deleted.is_empty());
        assert_eq!(criteria_deleted.len(), 1);
        assert_eq!(criteria_deleted[0]["action"], json!("deleted"));
        assert_eq!(criteria_deleted[0]["recordId"], json!(visible_id));
        let orphan_deleted =
            delivered_record_events(&drain_record_events(&mut orphan_stream), "orphan-query");
        assert!(orphan_deleted.is_empty());
    }

    #[tokio::test]
    async fn create_one_upsert_publishes_updated_only_for_existing_records() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!(
                "skipping createOne upsert action regression: NUDGE_TEST_DATABASE_URL is not set, \
                 run it through tools/test-workspace.sh"
            );
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeding the createOne upsert workspace");
        let state = seeded.state.clone();
        let workspace_id = seeded.workspace_id;
        let maps = crate::metadata::flat::load_workspace_flat_maps(&state.core_pool, workspace_id)
            .await
            .expect("loading the createOne upsert workspace metadata");
        let cached = workspace_cache::entry_for_tests(workspace_id, maps)
            .expect("cached test workspace entry");
        let auth = event_test_auth();
        let stream_id = format!("upsert-action-{}", Uuid::new_v4().simple());
        let mut stream = state
            .event_streams
            .open(workspace_id, stream_id.clone(), &auth)
            .expect("opening the createOne upsert stream");
        assert!(state.event_streams.add_query(
            workspace_id,
            &stream_id,
            &auth,
            String::from("upsert-query"),
            company_event_signature(),
            company_readable_mask(&state, workspace_id).await,
        ));

        let inserted = run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &auth,
            "mutation { createCompany(data: { \
             name: \"Upsert Action Origin\", \
             domainName: { primaryLinkUrl: \"https://upsert-action.test\" } \
             }, upsert: true) { id name } }",
        )
        .await;
        let record_id = inserted["id"].as_str().expect("upserted id").to_string();
        let insert_events =
            delivered_record_events(&drain_record_events(&mut stream), "upsert-query");
        assert_eq!(insert_events.len(), 1);
        assert_eq!(insert_events[0]["action"], json!("created"));

        let updated = run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &auth,
            "mutation { createCompany(data: { \
             name: \"Upsert Action Renamed\", \
             domainName: { primaryLinkUrl: \"https://upsert-action.test\" } \
             }, upsert: true) { id name } }",
        )
        .await;
        assert_eq!(updated["id"].as_str(), Some(record_id.as_str()));
        let update_events =
            delivered_record_events(&drain_record_events(&mut stream), "upsert-query");
        assert_eq!(update_events.len(), 1);
        assert_eq!(update_events[0]["action"], json!("updated"));
        assert_eq!(
            update_events[0]["properties"]["after"]["name"],
            json!("Upsert Action Renamed")
        );

        let plain = run_company_mutation(
            &state,
            workspace_id,
            &cached,
            &auth,
            "mutation { createCompany(data: { \
             name: \"Upsert Action Plain\", \
             domainName: { primaryLinkUrl: \"https://upsert-plain.test\" } \
             }) { id name } }",
        )
        .await;
        assert_ne!(plain["id"].as_str(), Some(record_id.as_str()));
        let plain_events =
            delivered_record_events(&drain_record_events(&mut stream), "upsert-query");
        assert_eq!(plain_events.len(), 1);
        assert_eq!(plain_events[0]["action"], json!("created"));
    }

    #[test]
    fn file_preview_metadata_is_derived_from_the_persisted_filename() {
        let mut file = json!({"fileId": "file-id", "label": "contract.pdf"});
        apply_file_preview_metadata(
            &mut file,
            "files-field/file-id.PDF",
            String::from("/file/files-field/file-id"),
        );
        assert_eq!(file["extension"], ".PDF");
        assert_eq!(file["url"], "/file/files-field/file-id");

        let mut hidden_file = json!({"fileId": "file-id", "label": ".env"});
        apply_file_preview_metadata(
            &mut hidden_file,
            "files-field/file-id.env",
            String::from("/file/files-field/file-id"),
        );
        assert_eq!(hidden_file["extension"], ".env");
    }

    fn merge_field_selection(query: &str, variables: Value) -> FieldSelection {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(variables),
            extensions: None,
        })
        .expect("parses the merge document");
        request
            .document
            .expect("document")
            .operations
            .first()
            .expect("operation")
            .fields
            .first()
            .expect("merge field")
            .clone()
    }

    #[test]
    fn dry_run_reads_booleans_from_variables_and_literals() {
        let query = "mutation MergePeople($ids: [UUID!]!, $dryRun: Boolean) { mergePeople(ids: $ids, dryRun: $dryRun) { id } }";
        let ids = json!(["11111111-1111-4111-8111-111111111111"]);
        let preview = merge_field_selection(query, json!({"ids": ids, "dryRun": true}));
        assert!(checked_bool_arg(&preview, "dryRun").expect("boolean dry run"));
        let commit = merge_field_selection(query, json!({"ids": ids, "dryRun": false}));
        assert!(!checked_bool_arg(&commit, "dryRun").expect("boolean dry run"));

        let literal = merge_field_selection(
            "mutation { mergePeople(ids: [\"11111111-1111-4111-8111-111111111111\"], dryRun: true) { id } }",
            json!({}),
        );
        assert!(checked_bool_arg(&literal, "dryRun").expect("boolean dry run"));

        let omitted = merge_field_selection(
            "mutation { mergePeople(ids: [\"11111111-1111-4111-8111-111111111111\"]) { id } }",
            json!({}),
        );
        assert!(!checked_bool_arg(&omitted, "dryRun").expect("boolean dry run"));
        assert!(!optional_bool_arg(&omitted, "dryRun"));
    }

    #[test]
    fn the_files_limit_validation_error_reaches_the_client_with_the_upstream_extensions() {
        let error = crate::query::runner::RunnerError::new_with_user_friendly(
            "INVALID_ARGS_DATA",
            "Max number of files is 1 for field \"avatarFile\"",
            "Max number of files is 1 for field \"avatarFile\"",
        );
        let graphql_error = runner_graphql_error(error);
        assert_eq!(graphql_error.code, "BAD_USER_INPUT");
        assert_eq!(graphql_error.extensions["subCode"], "INVALID_ARGS_DATA");
        assert_eq!(
            graphql_error.extensions["userFriendlyMessage"],
            "Max number of files is 1 for field \"avatarFile\""
        );
        assert_eq!(
            graphql_error.message,
            "Max number of files is 1 for field \"avatarFile\""
        );
    }

    #[test]
    fn a_total_count_selection_is_never_a_record_column_on_any_connection_shape() {
        let connection = merge_field_selection(
            "query AggregateCustom($filter: JSON) { customs(filter: $filter) { totalCount } }",
            json!({"filter": {}}),
        );
        assert_eq!(root_record_fields_schemaless(&connection), vec!["id"]);

        let paged = merge_field_selection(
            "query FindManyCustom($filter: JSON) { customs(filter: $filter) { edges { node { id name } cursor } pageInfo { hasNextPage } totalCount } }",
            json!({"filter": {}}),
        );
        assert_eq!(root_record_fields_schemaless(&paged), vec!["id", "name"]);
    }

    #[test]
    fn a_non_boolean_dry_run_is_rejected_before_the_merge_runs() {
        let typed = merge_field_selection(
            "mutation MergePeople($ids: [UUID!]!, $dryRun: Boolean) { mergePeople(ids: $ids, dryRun: $dryRun) { id } }",
            json!({"ids": ["11111111-1111-4111-8111-111111111111"], "dryRun": "true"}),
        );
        assert_eq!(
            checked_bool_arg(&typed, "dryRun")
                .expect_err("a string cannot be a dry run flag")
                .message,
            "dryRun must be a boolean"
        );

        for literal in ["\"true\"", "1", "[true]", "{value: true}"] {
            let field = merge_field_selection(
                &format!(
                    "mutation {{ mergePeople(ids: [\"11111111-1111-4111-8111-111111111111\"], dryRun: {literal}) {{ id }} }}"
                ),
                json!({}),
            );
            assert_eq!(
                checked_bool_arg(&field, "dryRun")
                    .expect_err("a non-boolean cannot be a dry run flag")
                    .message,
                "dryRun must be a boolean"
            );
        }
    }

    async fn seeded_people_names(
        seeded: &crate::query::runner::test_support::SeededWorkspace,
        names: &[(&str, &str)],
    ) {
        let schema = runner_schema(seeded).await;
        let shape = schema.object("person").expect("person").shape.clone();
        let rows = crate::query::repository::build_insert_rows(
            &shape,
            &names
                .iter()
                .map(|(first_name, last_name)| {
                    test_support::record(
                        &serde_json::to_string(&json!({
                            "name": {
                                "firstName": first_name,
                                "lastName": last_name
                            }
                        }))
                        .expect("person record json"),
                    )
                })
                .collect::<Vec<_>>(),
        )
        .expect("person rows");
        let sql = crate::query::repository::build_insert_statement(
            &shape,
            &rows.column_names,
            &rows.rows,
            &["id".to_string()],
            false,
        )
        .expect("person insert");
        let inserted = test_support::insert_rows(
            &seeded.state,
            &shape,
            &sql,
            &rows.parameters,
            &rows.column_names,
        )
        .await;
        assert_eq!(inserted.len(), names.len());
    }

    async fn seeded_people(
        seeded: &crate::query::runner::test_support::SeededWorkspace,
        count: usize,
    ) {
        let first_names = ["Ada", "Grace", "Alan", "Edsger", "Barbara", "Donald"];
        let names: Vec<(&str, &str)> = (0..count)
            .map(|index| (first_names[index % first_names.len()], "Lovelace"))
            .collect();
        seeded_people_names(seeded, &names).await;
    }

    async fn seeded_connection_auth(
        seeded: &crate::query::runner::test_support::SeededWorkspace,
    ) -> AuthContext {
        let application_id: Uuid = sqlx::query_scalar(
            "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading the seeded workspace application");
        let reader_role = seed_event_role(
            &seeded.state,
            seeded.workspace_id,
            application_id,
            "Total Count Reader",
            true,
        )
        .await;
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.user (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("total-count-{}@example.test", user_id.simple()))
            .execute(&seeded.state.core_pool)
            .await
            .expect("inserting the total count reader user");
        let user_workspace_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("inserting the total count reader membership");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \
              \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(seeded.workspace_id)
        .bind(reader_role)
        .bind(user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("targeting the reader role");

        AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    async fn run_root_connection_query(
        seeded: &crate::query::runner::test_support::SeededWorkspace,
        auth: &AuthContext,
        document: &str,
        operation_name: &str,
        filter: &Value,
    ) -> Value {
        let maps = crate::metadata::flat::load_workspace_flat_maps(
            &seeded.state.core_pool,
            seeded.workspace_id,
        )
        .await
        .expect("workspace flat maps");
        let cached = workspace_cache::entry_for_tests(seeded.workspace_id, maps)
            .expect("cached test workspace entry");
        let request = parse_request(GraphqlRequestBody {
            query: Some(document.to_string()),
            operation_name: Some(operation_name.to_string()),
            variables: Some(json!({
                "filter": filter.clone(),
                "orderBy": [{"position": "AscNullsFirst"}],
                "lastCursor": Value::Null,
                "limit": 60,
                "offset": Value::Null
            })),
            extensions: None,
        })
        .expect("parsing the root connection query");
        let selected = select_operation(&request).expect("selecting the root connection query");

        execute_workspace(
            &seeded.state,
            seeded.workspace_id,
            &cached,
            auth,
            &selected.field,
            &request,
            &HeaderMap::new(),
            true,
        )
        .await
        .expect("executing the root connection query")
    }

    #[tokio::test]
    async fn a_root_connection_selection_of_total_count_counts_the_seeded_rows() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded total count workspace");
        seeded_people(&seeded, 3).await;
        let auth = seeded_connection_auth(&seeded).await;

        let aggregate = run_root_connection_query(
            &seeded,
            &auth,
            "query AggregatePeople($filter: PersonFilterInput) { people(filter: $filter) { totalCount } }",
            "AggregatePeople",
            &json!({}),
        )
        .await;
        assert_eq!(aggregate["totalCount"], json!(3));
        assert!(aggregate.get("edges").is_none());

        let connection = run_root_connection_query(
            &seeded,
            &auth,
            "query FindManyPeople($filter: PersonFilterInput, $orderBy: [PersonOrderByInput], $lastCursor: String, $limit: Int, $offset: Int) { people(filter: $filter orderBy: $orderBy first: $limit after: $lastCursor offset: $offset) { edges { node { id name { firstName lastName } } cursor } pageInfo { hasNextPage hasPreviousPage startCursor endCursor } totalCount } }",
            "FindManyPeople",
            &json!({}),
        )
        .await;
        assert_eq!(connection["totalCount"], json!(3));
        assert_eq!(
            connection["edges"]
                .as_array()
                .expect("connection edges")
                .len(),
            3
        );
        assert_eq!(connection["pageInfo"]["hasNextPage"], json!(false));

        test_support::drop_workspace(&seeded).await;
    }

    async fn core_frame_leg(
        state: &AppState,
        auth: &AuthContext,
        method: Method,
        uri: &str,
        content_type: Option<&str>,
        body: &str,
    ) -> (u16, String, String) {
        use tower::ServiceExt as _;

        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(content_type) = content_type {
            builder = builder.header(CONTENT_TYPE, content_type);
        }
        let mut request = builder
            .body(Body::from(body.to_string()))
            .expect("building the core frame request");
        request.extensions_mut().insert(auth.clone());

        let response = router()
            .with_state(state.clone())
            .oneshot(request)
            .await
            .expect("serving the core frame request");
        let status = response.status().as_u16();
        let allow = response
            .headers()
            .get(ALLOW)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let bytes = axum::body::to_bytes(response.into_body(), 512_000)
            .await
            .expect("reading the core frame response");

        (status, allow, String::from_utf8_lossy(&bytes).into_owned())
    }

    #[tokio::test]
    async fn a_refused_core_request_keeps_the_reference_frame_for_its_leg() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded core-frame workspace");
        let auth = seeded_connection_auth(&seeded).await;

        let query_less = "{\"errors\":[{\"message\":\"Must provide query string.\",\"extensions\":{\"code\":\"BAD_REQUEST\"}}]}".to_string();
        let unexpected = |name: &str| {
            format!("{{\"errors\":[{{\"message\":\"Unexpected parameter \\\"{name}\\\" in the request body.\",\"extensions\":{{\"code\":\"BAD_REQUEST\"}}}}]}}")
        };
        let wrong_type = |name: &str| {
            format!("{{\"errors\":[{{\"message\":\"Expected \\\"{name}\\\" param to be empty or an object, but given string.\",\"extensions\":{{\"code\":\"BAD_REQUEST\"}}}}]}}")
        };
        let only_get_post = "{\"errors\":[{\"message\":\"GraphQL only supports GET and POST requests.\",\"extensions\":{\"code\":\"BAD_REQUEST\"}}]}".to_string();
        let typename = "{\"data\":{\"__typename\":\"Query\"}}".to_string();

        let urlencoded = Some("application/x-www-form-urlencoded");
        let json = Some("application/json");

        for (label, method, uri, content_type, body, want) in [
            (
                "get without a document",
                Method::GET,
                "/",
                None,
                "",
                (200, "GET, POST", &query_less),
            ),
            (
                "get with an empty document",
                Method::GET,
                "/?query=",
                None,
                "",
                (200, "GET, POST", &query_less),
            ),
            (
                "post without a content type",
                Method::POST,
                "/",
                None,
                "{}",
                (400, "", &unexpected("{}")),
            ),
            (
                "post urlencoded unknown parameters",
                Method::POST,
                "/",
                urlencoded,
                "foo=1&bar=2",
                (400, "", &unexpected("foo")),
            ),
            (
                "post urlencoded document",
                Method::POST,
                "/",
                urlencoded,
                "query=%7B__typename%7D",
                (200, "", &typename),
            ),
            (
                "post urlencoded variables",
                Method::POST,
                "/",
                urlencoded,
                "query=%7B__typename%7D&variables=%7B%22x%22%3A1%7D",
                (400, "GET, POST", &wrong_type("variables")),
            ),
            (
                "post urlencoded extensions",
                Method::POST,
                "/",
                urlencoded,
                "query=%7B__typename%7D&extensions=%7B%7D",
                (400, "GET, POST", &wrong_type("extensions")),
            ),
            (
                "post urlencoded without a document",
                Method::POST,
                "/",
                urlencoded,
                "operationName=x",
                (200, "GET, POST", &query_less),
            ),
            (
                "post a media type neither plane parses",
                Method::POST,
                "/",
                Some("application/vnd.api+json"),
                "{}",
                (415, "", &String::new()),
            ),
            (
                "post json with a document",
                Method::POST,
                "/",
                json,
                "{\"query\":\"{__typename}\"}",
                (200, "", &typename),
            ),
            (
                "post json without a charset",
                Method::POST,
                "/",
                Some("application/json;charset=UTF-8"),
                "{\"query\":\"{__typename}\"}",
                (200, "", &typename),
            ),
            (
                "post application/graphql",
                Method::POST,
                "/",
                Some("application/graphql"),
                "{__typename}",
                (200, "", &typename),
            ),
            (
                "put",
                Method::PUT,
                "/",
                json,
                "{}",
                (405, "GET, POST", &only_get_post),
            ),
            (
                "delete",
                Method::DELETE,
                "/",
                None,
                "",
                (405, "GET, POST", &only_get_post),
            ),
            (
                "head",
                Method::HEAD,
                "/",
                None,
                "",
                (405, "GET, POST", &String::new()),
            ),
        ] {
            let (status, allow, text) =
                core_frame_leg(&seeded.state, &auth, method, uri, content_type, body).await;
            assert_eq!(
                (status, allow.as_str(), text.as_str()),
                (want.0, want.1, want.2.as_str()),
                "the core plane framed the {label} leg differently: {status} allow={allow:?} body={text:?}"
            );
            assert_eq!(
                text.len(),
                want.2.len(),
                "the {label} leg declares the payload it carries"
            );
        }

        test_support::drop_workspace(&seeded).await;
    }

    fn stamped_writer(response: &Response) -> String {
        response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string()
    }

    #[test]
    fn the_core_writer_follows_the_answer_the_client_receives() {
        let empty: Vec<Value> = Vec::new();
        let validation = vec![json!({"extensions": {"code": "GRAPHQL_VALIDATION_FAILED"}})];
        let parse = vec![json!({"extensions": {"code": "GRAPHQL_PARSE_FAILED"}})];
        let bad_request = vec![json!({"extensions": {"code": "BAD_REQUEST"}})];
        let user_input = vec![json!({"extensions": {"code": "BAD_USER_INPUT"}})];
        let unauthenticated = vec![json!({"extensions": {"code": "UNAUTHENTICATED"}})];

        assert_eq!(
            writer_for(Some("people"), false, &empty),
            TRANSPORT_JSON,
            "an executed core root is answered by the engine writer"
        );
        assert_eq!(
            writer_for(Some("destroyPerson"), false, &user_input),
            TRANSPORT_JSON,
            "an engine refusal that keeps its data root is answered by the engine writer"
        );
        assert_eq!(
            writer_for(Some("people"), false, &validation),
            TRANSPORT_JSON,
            "a nested refusal under a root the engine served keeps the engine writer"
        );
        assert_eq!(
            writer_for(None, false, &user_input),
            TRANSPORT_JSON,
            "an engine-raised split-request refusal is answered by the engine writer"
        );
        assert_eq!(
            writer_for(None, false, &unauthenticated),
            TRANSPORT_JSON,
            "an authentication refusal is answered by the engine writer"
        );
        assert_eq!(
            writer_for(Some("findManyPeople"), true, &validation),
            SERIALISED_JSON,
            "a refusal that drops the data root stays with the framework writer"
        );
        assert_eq!(
            writer_for(Some("__typename"), false, &empty),
            SERIALISED_JSON,
            "the meta-field root is answered by the framework writer even with data"
        );
        assert_eq!(
            writer_for(None, true, &parse),
            SERIALISED_JSON,
            "a parse refusal stays with the framework writer"
        );
        assert_eq!(
            writer_for(None, false, &bad_request),
            SERIALISED_JSON,
            "a body framing refusal stays with the framework writer"
        );
    }

    #[test]
    fn the_core_builders_stamp_the_writer_their_answer_belongs_to() {
        let headers = HeaderMap::new();

        assert_eq!(
            stamped_writer(&data_response(
                &headers,
                "people",
                json!({ "totalCount": 1 })
            )),
            TRANSPORT_JSON
        );
        assert_eq!(
            stamped_writer(&data_response(&headers, "__typename", json!("Query"))),
            SERIALISED_JSON
        );
        assert_eq!(
            stamped_writer(&error_response_for_key(
                &headers,
                Some("findManyPeople"),
                &[GraphQlError::validation(
                    "Variable \"$undeclaredN\" is not defined.",
                )],
            )),
            SERIALISED_JSON
        );
        assert_eq!(
            stamped_writer(&error_response_for_key(
                &headers,
                Some("destroyPerson"),
                &[GraphQlError::user_input(
                    "Missing required argument: \"id\" (UUID)"
                )],
            )),
            TRANSPORT_JSON
        );
        assert_eq!(
            stamped_writer(&error_response(&headers, &[GraphQlError::user_input(
                "This query cannot be executed as a single request. Please split it into separate queries.",
            )])),
            TRANSPORT_JSON
        );
        assert_eq!(
            stamped_writer(&transport_refusal_response(&[GraphQlError::forbidden(
                "Could not retrieve workspace ID",
            )])),
            TRANSPORT_JSON
        );
    }

    async fn core_writer_leg(
        state: &AppState,
        auth: &AuthContext,
        method: Method,
        uri: &str,
        content_type: Option<&str>,
        body: &str,
    ) -> (String, String) {
        use tower::ServiceExt as _;

        let mut builder = Request::builder().method(method).uri(uri);
        if let Some(request_writer) = content_type {
            builder = builder.header(CONTENT_TYPE, request_writer);
        }
        let mut request = builder
            .body(Body::from(body.to_string()))
            .expect("building the core writer request");
        request.extensions_mut().insert(auth.clone());

        let response = router()
            .with_state(state.clone())
            .oneshot(request)
            .await
            .expect("serving the core writer request");
        let writer = stamped_writer(&response);
        let bytes = axum::body::to_bytes(response.into_body(), 512_000)
            .await
            .expect("reading the core writer response");

        (writer, String::from_utf8_lossy(&bytes).into_owned())
    }

    #[tokio::test]
    async fn the_core_plane_splits_its_writers_between_the_framework_and_the_engine() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded core writer workspace");
        let auth = seeded_connection_auth(&seeded).await;
        let json = Some("application/json");

        let served = core_writer_leg(
            &seeded.state,
            &auth,
            Method::POST,
            "/",
            json,
            "{\"query\":\"query{ people(first:1){ totalCount } }\"}",
        )
        .await;
        assert_eq!(
            served.0, TRANSPORT_JSON,
            "the served-root success leg carried {:?}",
            served.1
        );
        assert!(
            served.1.starts_with("{\"data\":{\"people\""),
            "the served-root success leg answers with its data root: {:?}",
            served.1
        );

        let executed = core_writer_leg(
            &seeded.state,
            &auth,
            Method::POST,
            "/",
            json,
            "{\"query\":\"mutation{ destroyPerson { id } }\"}",
        )
        .await;
        assert_eq!(
            executed.0, TRANSPORT_JSON,
            "the answered execution leg carried {:?}",
            executed.1
        );
        assert!(
            executed.1.starts_with("{\"data\":{\"destroyPerson\":null}"),
            "the answered execution leg keeps its data root: {:?}",
            executed.1
        );
        assert!(
            executed.1.contains("BAD_USER_INPUT"),
            "the answered execution leg carries the engine code: {:?}",
            executed.1
        );

        let split = core_writer_leg(
            &seeded.state,
            &auth,
            Method::POST,
            "/",
            json,
            "{\"query\":\"query{ __typename people(first:1){ edges { node { id } } } }\"}",
        )
        .await;
        assert_eq!(
            split.0, TRANSPORT_JSON,
            "the split-request refusal carried {:?}",
            split.1
        );
        assert!(
            !split.1.contains("\"data\""),
            "the split-request refusal carries no data root: {:?}",
            split.1
        );
        assert!(
            split.1.contains("split it into separate queries"),
            "the split-request refusal names the split: {:?}",
            split.1
        );

        let refused = core_writer_leg(
            &seeded.state,
            &auth,
            Method::POST,
            "/",
            json,
            "{\"query\":\"query{ bogusRootZzz { id } }\"}",
        )
        .await;
        assert_eq!(
            refused.0, SERIALISED_JSON,
            "the root-level validation refusal carried {:?}",
            refused.1
        );
        assert!(
            !refused.1.contains("\"data\""),
            "a request the engine never ran drops the data root: {:?}",
            refused.1
        );
        assert!(
            refused.1.contains("GRAPHQL_VALIDATION_FAILED"),
            "the root-level refusal carries the validation code: {:?}",
            refused.1
        );

        let meta = core_writer_leg(
            &seeded.state,
            &auth,
            Method::GET,
            "/?query=%7B__typename%7D",
            None,
            "",
        )
        .await;
        assert_eq!(
            meta.0, SERIALISED_JSON,
            "the meta-field answer carried {:?}",
            meta.1
        );
        assert_eq!(meta.1, "{\"data\":{\"__typename\":\"Query\"}}");

        test_support::drop_workspace(&seeded).await;
    }

    async fn core_framing_leg(
        state: &AppState,
        auth: &AuthContext,
        document: &str,
    ) -> (String, Option<String>, Option<String>, Option<u64>, String) {
        use axum::http::header::CONTENT_LENGTH;
        use axum::http::header::ETAG;
        use axum::middleware;
        use http_body::Body as _;
        use tower::ServiceExt as _;

        let app = Router::new()
            .nest("/graphql", router())
            .layer(middleware::from_fn(
                crate::routes::json_charset::json_content_charset,
            ))
            .layer(middleware::from_fn(
                crate::routes::json_etag::json_entity_tag,
            ))
            .layer(middleware::from_fn(
                crate::routes::json_framing::json_body_framing,
            ))
            .with_state(state.clone());
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/graphql")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(json!({ "query": document }).to_string()))
            .expect("building the core framing request");
        request.extensions_mut().insert(auth.clone());

        let response = app
            .oneshot(request)
            .await
            .expect("serving the core framing request");
        let writer = stamped_writer(&response);
        let length = response
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let tag = response
            .headers()
            .get(ETAG)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let declared = response.body().size_hint().exact();
        let bytes = axum::body::to_bytes(response.into_body(), 512_000)
            .await
            .expect("reading the core framing response");

        (
            writer,
            length,
            tag,
            declared,
            String::from_utf8_lossy(&bytes).into_owned(),
        )
    }

    #[tokio::test]
    async fn every_core_writer_case_carries_the_framing_that_writer_owns() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded core framing workspace");
        let auth = seeded_connection_auth(&seeded).await;

        let cases = [
            (
                "unknown-field-under-connection-node",
                "query{ people(first:1){ edges { node { id bogusZzz } } } }",
                TRANSPORT_JSON,
            ),
            (
                "missing-required-argument",
                "mutation{ destroyPerson { id } }",
                TRANSPORT_JSON,
            ),
            (
                "typename-alongside-root-field",
                "query{ __typename people(first:1){ edges{ node{ id } } } }",
                TRANSPORT_JSON,
            ),
            (
                "page-layout-create-bad-payload",
                "mutation{ createPerson { id } }",
                TRANSPORT_JSON,
            ),
            (
                "page-layout-destroy-bad-payload",
                "mutation{ destroyPerson { id } }",
                TRANSPORT_JSON,
            ),
            (
                "control-root-level-refusal",
                "query{ bogusRootZzz { id } }",
                SERIALISED_JSON,
            ),
            (
                "control-meta-field-answer",
                "query{ __typename }",
                SERIALISED_JSON,
            ),
        ];

        for (case, document, writer) in cases {
            let leg = core_framing_leg(&seeded.state, &auth, document).await;
            assert_eq!(leg.0, writer, "case {case} was answered by {:?}", leg.0);
            assert_eq!(leg.2, None, "case {case} carried an entity tag: {leg:?}");
            if writer == TRANSPORT_JSON {
                assert_eq!(
                    leg.1, None,
                    "the engine writer of case {case} declared a length: {leg:?}"
                );
                assert_eq!(
                    leg.3, None,
                    "the engine writer of case {case} kept an exact size, so the transport declares it"
                );
            } else {
                let length_text = leg.4.len().to_string();
                assert!(
                    leg.1.as_ref().is_none_or(|value| value == &length_text),
                    "the framework writer of case {case} declared {leg:?} for {} bytes",
                    leg.4.len()
                );
                assert_eq!(
                    leg.3,
                    Some(leg.4.len() as u64),
                    "the framework writer of case {case} gave up its size, so the transport chunks it"
                );
            }
        }

        test_support::drop_workspace(&seeded).await;
    }

    async fn refusal_shape(response: Response) -> (u16, Option<String>, Option<String>, String) {
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let allowance = response
            .headers()
            .get(ALLOW)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let bytes = axum::body::to_bytes(response.into_body(), 65_536)
            .await
            .expect("reading the refusal body");

        (
            status,
            content_type,
            allowance,
            String::from_utf8_lossy(&bytes).into_owned(),
        )
    }

    #[tokio::test]
    async fn every_json_body_refusal_answers_the_document_the_reference_writes() {
        struct RefusalCase<'a> {
            body: &'a str,
            allowance: Option<&'a str>,
            document: &'a str,
            length: usize,
        }

        let invalid_json = "{\"errors\":[{\"message\":\"POST body sent invalid JSON.\",\"extensions\":{\"code\":\"BAD_REQUEST\",\"originalError\":{\"name\":\"SyntaxError\",\"message\":\"Unexpected end of JSON input, \\\"\\\" is not valid JSON\"}}}]}".to_string();
        let batching =
            "{\"errors\":[{\"message\":\"Batching is not supported.\",\"extensions\":{\"code\":\"BAD_REQUEST\"}}]}".to_string();
        let unexpected = |name: &str| {
            format!("{{\"errors\":[{{\"message\":\"Unexpected parameter {name} in the request body.\",\"extensions\":{{\"code\":\"BAD_REQUEST\"}}}}]}}")
        };
        let query_type = |js_type: &str| {
            format!("{{\"errors\":[{{\"message\":\"Expected \\\"query\\\" param to be a string, but given {js_type}.\",\"extensions\":{{\"code\":\"BAD_REQUEST\"}}}}]}}")
        };
        let allow = Some("GET, POST");
        let foo = unexpected("\\\"foo\\\"");
        let zzz = unexpected("\\\"zzz\\\"");
        let empty_name = unexpected("\\\"\\\"");
        let quote_name = unexpected("\\\"a\\\"b\\\"");
        let backslash_name = unexpected("\\\"a\\\\b\\\"");
        let newline_name = unexpected("\\\"a\\nb\\\"");
        let nonascii_name = unexpected("\\\"dữ\\\"");
        let number = query_type("number");
        let boolean = query_type("boolean");
        let array = query_type("array");
        let object = query_type("object");

        let cases = [
            RefusalCase {
                body: "",
                allowance: None,
                document: &invalid_json,
                length: 195,
            },
            RefusalCase {
                body: "{}",
                allowance: None,
                document: &invalid_json,
                length: 195,
            },
            RefusalCase {
                body: "[]",
                allowance: None,
                document: &invalid_json,
                length: 195,
            },
            RefusalCase {
                body: "[\"a\"]",
                allowance: None,
                document: &batching,
                length: 89,
            },
            RefusalCase {
                body: "{\"foo\":1}",
                allowance: None,
                document: &foo,
                length: 112,
            },
            RefusalCase {
                body: "{\"query\":\"query{ __typename }\",\"zzz\":1,\"aaa\":2}",
                allowance: None,
                document: &zzz,
                length: 112,
            },
            RefusalCase {
                body: "{\"\":1}",
                allowance: None,
                document: &empty_name,
                length: 109,
            },
            RefusalCase {
                body: "{\"query\":\"query{ __typename }\",\"a\\\"b\":1}",
                allowance: None,
                document: &quote_name,
                length: 113,
            },
            RefusalCase {
                body: "{\"query\":\"query{ __typename }\",\"a\\\\b\":1}",
                allowance: None,
                document: &backslash_name,
                length: 113,
            },
            RefusalCase {
                body: "{\"query\":\"query{ __typename }\",\"a\\nb\":1}",
                allowance: None,
                document: &newline_name,
                length: 113,
            },
            RefusalCase {
                body: "{\"query\":\"query{ __typename }\",\"dữ\":1}",
                allowance: None,
                document: &nonascii_name,
                length: 113,
            },
            RefusalCase {
                body: "{\"query\":5}",
                allowance: allow,
                document: &number,
                length: 121,
            },
            RefusalCase {
                body: "{\"query\":true}",
                allowance: allow,
                document: &boolean,
                length: 122,
            },
            RefusalCase {
                body: "{\"query\":[1]}",
                allowance: allow,
                document: &array,
                length: 120,
            },
            RefusalCase {
                body: "{\"query\":{}}",
                allowance: allow,
                document: &object,
                length: 121,
            },
        ];

        for case in cases {
            let JsonBody::Refusal(response) = json_body_parameters(case.body.as_bytes()) else {
                panic!("{:?} must be refused by the transport", case.body);
            };
            let shape = refusal_shape(*response).await;

            assert_eq!(shape.0, 400, "the refusal status of {:?}", case.body);
            assert_eq!(
                shape.1.as_deref(),
                Some(SERIALISED_JSON),
                "the refusal content type of {:?}",
                case.body
            );
            assert_eq!(
                shape.2.as_deref(),
                case.allowance,
                "the refusal allowance of {:?}",
                case.body
            );
            assert_eq!(
                shape.3, case.document,
                "the refusal document of {:?}",
                case.body
            );
            assert_eq!(
                shape.3.len(),
                case.length,
                "the measured byte count of {:?}",
                case.body
            );
        }

        for body in ["{\"query\": 5", "null", "5", "\"x\""] {
            assert!(
                matches!(json_body_parameters(body.as_bytes()), JsonBody::Unusable),
                "{body:?} fails in the body parser ahead of the plane, so the plane keeps its own refusal"
            );
        }

        let JsonBody::Parameters(known) = json_body_parameters(
            b"{\"query\":\"query{ __typename }\",\"operationName\":null,\"variables\":{},\"extensions\":{}}",
        ) else {
            panic!("a body of known parameters must decode, not refuse");
        };
        assert_eq!(known.query.as_deref(), Some("query{ __typename }"));
        assert!(
            known.operation_name.is_none(),
            "a null operationName is the absent one"
        );
        assert!(matches!(known.variables, Some(Value::Object(_))));
        assert!(matches!(known.extensions, Some(Value::Object(_))));

        let JsonBody::Parameters(null_query) = json_body_parameters(b"{\"query\":null}") else {
            panic!("a null query is an absent document, not a refusal");
        };
        assert!(
            null_query.query.is_none(),
            "the reference reads a null document as no document at all"
        );
    }

    #[tokio::test]
    async fn a_form_parameter_name_reaches_the_wire_the_way_the_reference_serialises_it() {
        let cases = [
            (
                "foo=1",
                "{\"errors\":[{\"message\":\"Unexpected parameter \\\"foo\\\" in the request body.\",\"extensions\":{\"code\":\"BAD_REQUEST\"}}]}",
                112,
            ),
            (
                "a%22b=1",
                "{\"errors\":[{\"message\":\"Unexpected parameter \\\"a\\\"b\\\" in the request body.\",\"extensions\":{\"code\":\"BAD_REQUEST\"}}]}",
                113,
            ),
            (
                "a%5Cb=1",
                "{\"errors\":[{\"message\":\"Unexpected parameter \\\"a\\\\b\\\" in the request body.\",\"extensions\":{\"code\":\"BAD_REQUEST\"}}]}",
                113,
            ),
            (
                "a%0Ab=1",
                "{\"errors\":[{\"message\":\"Unexpected parameter \\\"a\\nb\\\" in the request body.\",\"extensions\":{\"code\":\"BAD_REQUEST\"}}]}",
                113,
            ),
        ];

        for (body, expected, length) in cases {
            let refusal = form_body_parameters(body.as_bytes())
                .expect_err("a name neither plane reads is refused before the document is parsed");
            let shape = refusal_shape(*refusal).await;

            assert_eq!(shape.0, 400, "the form refusal status of {body:?}");
            assert_eq!(
                shape.1.as_deref(),
                Some(SERIALISED_JSON),
                "the form refusal content type of {body:?}"
            );
            assert_eq!(
                shape.2, None,
                "the reference never reaches its handler: {body:?}"
            );
            assert_eq!(shape.3, expected, "the form refusal document of {body:?}");
            assert_eq!(shape.3.len(), length, "the measured byte count of {body:?}");
        }
    }

    #[tokio::test]
    async fn a_body_document_and_a_search_string_disagree_on_an_empty_query() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded core parameter workspace");
        let auth = seeded_connection_auth(&seeded).await;
        let json = Some("application/json");
        let resolution = "{\"errors\":[{\"message\":\"Could not determine what operation to execute.\",\"extensions\":{\"code\":\"OPERATION_RESOLUTION_FAILURE\"}}]}";

        let empty_body = core_writer_leg(
            &seeded.state,
            &auth,
            Method::POST,
            "/",
            json,
            "{\"query\":\"\"}",
        )
        .await;
        assert_eq!(
            empty_body.0, SERIALISED_JSON,
            "the parse refusal carried {:?}",
            empty_body.1
        );
        assert_eq!(
            empty_body.1,
            "{\"errors\":[{\"message\":\"Syntax Error: Unexpected <EOF>.\",\"locations\":[{\"line\":1,\"column\":1}],\"extensions\":{\"code\":\"GRAPHQL_PARSE_FAILED\"}}]}"
        );

        let empty_string =
            core_writer_leg(&seeded.state, &auth, Method::GET, "/?query=", None, "").await;
        assert_eq!(
            empty_string.1,
            "{\"errors\":[{\"message\":\"Must provide query string.\",\"extensions\":{\"code\":\"BAD_REQUEST\"}}]}",
            "an empty query in a search string is no document, unlike an empty query in a body"
        );

        let unmatched = core_writer_leg(
            &seeded.state,
            &auth,
            Method::POST,
            "/",
            json,
            "{\"query\":\"query A{ __typename }\",\"operationName\":\"missing\"}",
        )
        .await;
        assert_eq!(unmatched.1, resolution, "a name that matches nothing");
        assert_eq!(unmatched.0, SERIALISED_JSON);

        let unvalidated = core_writer_leg(
            &seeded.state,
            &auth,
            Method::POST,
            "/",
            json,
            "{\"query\":\"query A{ bogusRootZzz { id } }\",\"operationName\":\"missing\"}",
        )
        .await;
        assert_eq!(
            unvalidated.1, resolution,
            "the resolution refusal answers before the selection is validated"
        );

        let wrong_type = core_writer_leg(
            &seeded.state,
            &auth,
            Method::POST,
            "/",
            json,
            "{\"query\":\"query{ __typename }\",\"operationName\":5}",
        )
        .await;
        assert_eq!(
            wrong_type.1, resolution,
            "a name of another type can match no operation either"
        );

        let unparsed = core_writer_leg(
            &seeded.state,
            &auth,
            Method::POST,
            "/",
            json,
            "{\"query\":\"query A{ \",\"operationName\":\"missing\"}",
        )
        .await;
        assert!(
            unparsed.1.contains("GRAPHQL_PARSE_FAILED"),
            "a document that does not parse is refused before the operation is settled: {:?}",
            unparsed.1
        );

        test_support::drop_workspace(&seeded).await;
    }

    async fn live_graphql_body(
        state: &AppState,
        auth: &AuthContext,
        query: &str,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder()
            .method(Method::POST)
            .uri("/")
            .header(CONTENT_TYPE, "application/json")
            .body(axum::body::Body::from(
                json!({ "query": query }).to_string(),
            ))
            .expect("building the live core request");
        request.extensions_mut().insert(auth.clone());

        let response = execute_graphql(
            state.clone(),
            request,
            GraphqlRequestBody {
                query: None,
                operation_name: None,
                variables: None,
                extensions: None,
            },
            RequestBodyKind::Http,
        )
        .await;
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), 512_000)
            .await
            .expect("reading the live core response");

        (
            status,
            serde_json::from_slice(&bytes).expect("the live core response is json"),
        )
    }

    fn live_field_names(body: &Value, type_name: &str) -> Vec<String> {
        body["data"]["__type"]
            .as_object()
            .unwrap_or_else(|| panic!("introspecting {type_name} returned no type: {body}"));
        body["data"]["__type"]["fields"]
            .as_array()
            .unwrap_or_else(|| panic!("introspecting {type_name} returned no fields"))
            .iter()
            .map(|entry| entry["name"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    #[tokio::test]
    async fn the_live_core_entry_hides_the_morph_head_and_answers_the_reference_column_error() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded morph head workspace");
        let auth = seeded_connection_auth(&seeded).await;

        for type_name in ["NoteTargetConnection", "NoteTargetGroupByConnection"] {
            let (status, body) = live_graphql_body(
                &seeded.state,
                &auth,
                &format!("query {{ __type(name: \"{type_name}\") {{ name fields {{ name }} }} }}"),
            )
            .await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(body["data"]["__type"]["name"], json!(type_name));
            let names = live_field_names(&body, type_name);

            assert!(
                !names.iter().any(|name| name == "target"),
                "the polymorphic head is published by the live server on {type_name}: {names:?}"
            );
            for operation in [
                "countUniqueValues",
                "countEmpty",
                "countNotEmpty",
                "percentageEmpty",
                "percentageNotEmpty",
            ] {
                assert!(
                    !names
                        .iter()
                        .any(|name| name == &format!("{operation}Target")),
                    "the live server publishes {operation}Target on {type_name}: {names:?}"
                );
            }
            for child in [
                "countEmptyTargetPerson",
                "countEmptyTargetCompany",
                "countEmptyTargetOpportunity",
            ] {
                assert!(
                    names.iter().any(|name| name == child),
                    "the live server dropped {child} from {type_name}: {names:?}"
                );
            }
        }

        let (status, body) = live_graphql_body(
            &seeded.state,
            &auth,
            "query { noteTargets { edges { node { id target } } } }",
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(body["data"], json!({ "noteTargets": Value::Null }));
        let first = &body["errors"][0];
        assert_eq!(
            first["message"],
            json!("Column \"target\" does not exist on \"noteTarget\"")
        );
        assert_eq!(first["extensions"]["code"], json!("BAD_USER_INPUT"));
        assert!(
            first["extensions"].get("subCode").is_none(),
            "the reference raises this error without a subCode: {first}"
        );
        assert_eq!(
            first["extensions"]["userFriendlyMessage"],
            json!("An error occurred.")
        );

        test_support::drop_workspace(&seeded).await;
    }

    async fn live_declared_field_type(
        state: &AppState,
        auth: &AuthContext,
        type_name: &str,
        field_name: &str,
    ) -> Value {
        let (status, body) = live_graphql_body(
            state,
            auth,
            &format!(
                "query {{ __type(name: \"{type_name}\") {{ fields {{ name type {{ kind name \
                 ofType {{ kind name ofType {{ kind name }} }} }} }} }} }}"
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "introspecting {type_name}: {body}");
        assert_eq!(
            body["errors"].as_array().map(Vec::len).unwrap_or_default(),
            0,
            "introspecting {type_name} answered errors: {body}"
        );
        body["data"]["__type"]["fields"]
            .as_array()
            .unwrap_or_else(|| panic!("no fields published for {type_name}: {body}"))
            .iter()
            .find(|entry| entry["name"] == json!(field_name))
            .unwrap_or_else(|| panic!("{type_name} does not publish {field_name}: {body}"))
            .get("type")
            .cloned()
            .unwrap_or(Value::Null)
    }

    fn leaf_type(declared: &Value) -> Value {
        let mut current = declared.clone();
        while current["ofType"] != Value::Null && current["ofType"].is_object() {
            current = current["ofType"].clone();
        }
        current
    }

    async fn seeded_task_statuses(
        seeded: &crate::query::runner::test_support::SeededWorkspace,
        statuses: &[&str],
    ) -> Vec<Uuid> {
        let schema = runner_schema(seeded).await;
        let shape = schema.object("task").expect("task model").shape.clone();
        let records = statuses
            .iter()
            .map(|status| {
                test_support::record(
                    &serde_json::to_string(&json!({
                        "title": format!("Enum lane task {status}"),
                        "status": status
                    }))
                    .expect("task record json"),
                )
            })
            .collect::<Vec<_>>();
        let rows = crate::query::repository::build_insert_rows(&shape, &records)
            .expect("building task rows");
        let execution = crate::query::repository::build_insert_execution(
            &shape,
            &rows,
            &["id".to_string()],
            false,
        )
        .expect("building the task insert execution");
        let inserted = test_support::insert_rows(
            &seeded.state,
            &shape,
            &execution.sql,
            &rows.parameters,
            &execution.columns,
        )
        .await;
        assert_eq!(inserted.len(), statuses.len());
        inserted
    }

    #[tokio::test]
    async fn a_select_field_is_declared_as_its_enum_and_still_reads_and_filters() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded select enum workspace");
        let auth = seeded_connection_auth(&seeded).await;

        let status_field = live_declared_field_type(&seeded.state, &auth, "Task", "status").await;
        assert_eq!(
            leaf_type(&status_field),
            json!({"kind": "ENUM", "name": "TaskStatusEnum", "ofType": Value::Null}),
            "Task.status must reference the enum the same function publishes: {status_field}"
        );
        assert!(
            status_field["kind"] != json!("NON_NULL"),
            "the reference leaves Task.status nullable: {status_field}"
        );

        let stage_field =
            live_declared_field_type(&seeded.state, &auth, "Opportunity", "stage").await;
        assert_eq!(
            stage_field["kind"],
            json!("NON_NULL"),
            "the reference publishes OpportunityStageEnum! : {stage_field}"
        );
        assert_eq!(
            leaf_type(&stage_field),
            json!({"kind": "ENUM", "name": "OpportunityStageEnum", "ofType": Value::Null})
        );

        seeded_task_statuses(&seeded, &["IN_PROGRESS", "DONE"]).await;

        let (status, body) = live_graphql_body(
            &seeded.state,
            &auth,
            "query { tasks { totalCount edges { node { status } } } }",
        )
        .await;
        assert_eq!(status, StatusCode::OK, "reading tasks: {body}");
        assert_eq!(
            body["errors"].as_array().map(Vec::len).unwrap_or_default(),
            0,
            "reading a Select field back failed: {body}"
        );
        assert_eq!(body["data"]["tasks"]["totalCount"], json!(2));
        let mut read_back = body["data"]["tasks"]["edges"]
            .as_array()
            .expect("task edges")
            .iter()
            .map(|edge| {
                edge["node"]["status"]
                    .as_str()
                    .unwrap_or_else(|| panic!("task status was not read back: {edge}"))
                    .to_string()
            })
            .collect::<Vec<_>>();
        read_back.sort();
        assert_eq!(
            read_back,
            vec!["DONE".to_string(), "IN_PROGRESS".to_string()]
        );

        let (status, body) = live_graphql_body(
            &seeded.state,
            &auth,
            "query { tasks(filter: { status: { eq: IN_PROGRESS } }) { totalCount \
             edges { node { status } } } }",
        )
        .await;
        assert_eq!(
            status,
            StatusCode::OK,
            "filtering on an enum literal: {body}"
        );
        assert_eq!(
            body["errors"].as_array().map(Vec::len).unwrap_or_default(),
            0,
            "filtering a Select field by enum literal failed: {body}"
        );
        assert_eq!(body["data"]["tasks"]["totalCount"], json!(1));
        assert_eq!(
            body["data"]["tasks"]["edges"][0]["node"]["status"],
            json!("IN_PROGRESS")
        );

        let (_, body) = live_graphql_body(
            &seeded.state,
            &auth,
            "query { tasks(filter: { status: { eq: TODO } }) { totalCount } }",
        )
        .await;
        assert_eq!(
            body["errors"].as_array().map(Vec::len).unwrap_or_default(),
            0,
            "filtering on an unmatched enum literal failed: {body}"
        );
        assert_eq!(
            body["data"]["tasks"]["totalCount"],
            json!(0),
            "the enum filter is not discriminating between rows: {body}"
        );

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_filtered_page_connection_carries_the_count_the_separate_aggregate_returns() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded filtered count workspace");
        seeded_people(&seeded, 6).await;
        let auth = seeded_connection_auth(&seeded).await;
        let filter = json!({ "name": { "firstName": { "eq": "Ada" } } });

        let aggregate = run_root_connection_query(
            &seeded,
            &auth,
            "query AggregatePeople($filter: PersonFilterInput) { people(filter: $filter) { totalCount } }",
            "AggregatePeople",
            &filter,
        )
        .await;
        assert_eq!(aggregate["totalCount"], json!(1));

        let connection = run_root_connection_query(
            &seeded,
            &auth,
            "query FindManyPeople($filter: PersonFilterInput, $orderBy: [PersonOrderByInput], $lastCursor: String, $limit: Int, $offset: Int) { people(filter: $filter orderBy: $orderBy first: $limit after: $lastCursor offset: $offset) { edges { node { id name { firstName lastName } } cursor } pageInfo { hasNextPage hasPreviousPage startCursor endCursor } totalCount } }",
            "FindManyPeople",
            &filter,
        )
        .await;
        assert_eq!(connection["totalCount"], aggregate["totalCount"]);
        assert_eq!(
            connection["edges"]
                .as_array()
                .expect("connection edges")
                .len(),
            1
        );

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_root_connection_computes_aggregates_over_the_whole_filtered_set() {
        let Ok(database_url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping, NUDGE_TEST_DATABASE_URL is not set");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let seeded = seeded_workspace(&database_url)
            .await
            .expect("seeded connection aggregate workspace");
        seeded_people_names(
            &seeded,
            &[
                ("Ada", "Lovelace"),
                ("Grace", "Hopper"),
                ("Alan", "Turing"),
                ("", ""),
                ("", ""),
                ("", ""),
            ],
        )
        .await;
        let auth = seeded_connection_auth(&seeded).await;

        let aggregates = run_root_connection_query(
            &seeded,
            &auth,
            "query AggregatePeople($filter: PersonFilterInput) { people(filter: $filter) { totalCount countEmptyName countNotEmptyName countUniqueValuesName percentageEmptyName percentageNotEmptyName } }",
            "AggregatePeople",
            &json!({}),
        )
        .await;
        assert_eq!(aggregates["totalCount"], json!(6));
        assert_eq!(aggregates["countEmptyName"], json!(3));
        assert_eq!(aggregates["countNotEmptyName"], json!(3));
        assert_eq!(aggregates["countUniqueValuesName"], json!(3));
        assert_eq!(aggregates["percentageEmptyName"], json!(0.5));
        assert_eq!(aggregates["percentageNotEmptyName"], json!(0.5));
        assert!(aggregates.get("edges").is_none());

        let paginated = run_root_connection_query(
            &seeded,
            &auth,
            "query PagedPeople($filter: PersonFilterInput) { people(filter: $filter first: 2) { totalCount countEmptyName countNotEmptyName edges { node { id } } pageInfo { hasNextPage } } }",
            "PagedPeople",
            &json!({}),
        )
        .await;
        assert_eq!(
            paginated["edges"]
                .as_array()
                .expect("paged connection edges")
                .len(),
            2,
            "the page is limited while the aggregates are not"
        );
        assert_eq!(paginated["pageInfo"]["hasNextPage"], json!(true));
        assert_eq!(paginated["totalCount"], json!(6));
        assert_eq!(paginated["countEmptyName"], json!(3));
        assert_eq!(paginated["countNotEmptyName"], json!(3));

        let filter = json!({ "name": { "firstName": { "eq": "Ada" } } });
        let filtered = run_root_connection_query(
            &seeded,
            &auth,
            "query AggregatePeople($filter: PersonFilterInput) { people(filter: $filter) { totalCount countEmptyName countNotEmptyName countUniqueValuesName percentageEmptyName } }",
            "AggregatePeople",
            &filter,
        )
        .await;
        assert_eq!(filtered["totalCount"], json!(1));
        assert_eq!(filtered["countEmptyName"], json!(0));
        assert_eq!(filtered["countNotEmptyName"], json!(1));
        assert_eq!(filtered["countUniqueValuesName"], json!(1));
        assert_eq!(filtered["percentageEmptyName"], json!(0));

        let empty = run_root_connection_query(
            &seeded,
            &auth,
            "query AggregatePeople($filter: PersonFilterInput) { people(filter: $filter) { totalCount countEmptyName countNotEmptyName percentageNotEmptyName } }",
            "AggregatePeople",
            &json!({ "name": { "firstName": { "eq": "Nobody" } } }),
        )
        .await;
        assert_eq!(empty["totalCount"], json!(0));
        assert_eq!(
            empty["countEmptyName"],
            json!(null),
            "a set with no rows answers null aggregates like the reference"
        );
        assert_eq!(empty["countNotEmptyName"], json!(null));
        assert_eq!(empty["percentageNotEmptyName"], json!(null));

        let undeclared = run_root_connection_query(
            &seeded,
            &auth,
            "query AggregatePeople($filter: PersonFilterInput) { people(filter: $filter) { countEmptyNoSuchField bogus } }",
            "AggregatePeople",
            &json!({}),
        )
        .await;
        assert_eq!(
            undeclared,
            json!({ "countEmptyNoSuchField": null, "bogus": null }),
            "names outside the aggregate set answer null like the reference instead of erroring"
        );

        test_support::drop_workspace(&seeded).await;
    }

    fn core_request(query: &str) -> ExecutionRequest {
        parse_request_lenient(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("the core plane defers undefined variables instead of failing the parse")
    }

    fn core_messages(query: &str, classification: RootClassification) -> Vec<String> {
        let request = core_request(query);
        let selected = select_operation(&request).expect("one root field");

        core_validation_errors(&selected, &request, classification)
            .iter()
            .map(|error| error.message.clone())
            .collect()
    }

    #[test]
    fn an_unknown_core_root_names_the_field_before_its_undefined_variable() {
        assert_eq!(
            core_messages(
                "query{ findManyPeople(limit: $undeclaredN){ id } }",
                RootClassification::Core,
            ),
            [
                "Cannot query field \"findManyPeople\" on type \"Query\".",
                "Variable \"$undeclaredN\" is not defined.",
            ]
        );
    }

    #[test]
    fn an_unknown_core_root_names_the_field_before_its_unused_variable() {
        assert_eq!(
            core_messages(
                "query($n:Int!){ findManyPeople(limit:1){ id } }",
                RootClassification::Core,
            ),
            [
                "Cannot query field \"findManyPeople\" on type \"Query\".",
                "Variable \"$n\" is never used.",
            ]
        );
    }

    #[test]
    fn an_unknown_mutation_root_names_the_mutation_type_and_carries_the_field_location() {
        let request = core_request("mutation{ updateOnePerson }");
        let selected = select_operation(&request).expect("one root field");
        let errors = core_validation_errors(&selected, &request, RootClassification::Core);

        assert_eq!(errors.len(), 1);
        assert_eq!(
            errors[0].message,
            "Cannot query field \"updateOnePerson\" on type \"Mutation\"."
        );

        let body = errors[0].to_json();

        assert_eq!(
            body,
            json!({
                "message": "Cannot query field \"updateOnePerson\" on type \"Mutation\".",
                "locations": [{ "line": 1, "column": 11 }],
                "extensions": { "code": "GRAPHQL_VALIDATION_FAILED" },
            })
        );
    }

    #[test]
    fn an_unknown_query_root_reports_the_query_type_with_its_own_location() {
        let request = core_request("query{ updateOnePerson }");
        let selected = select_operation(&request).expect("one root field");
        let errors = core_validation_errors(&selected, &request, RootClassification::Core);
        let body = errors[0].to_json();

        assert_eq!(
            body,
            json!({
                "message": "Cannot query field \"updateOnePerson\" on type \"Query\".",
                "locations": [{ "line": 1, "column": 8 }],
                "extensions": { "code": "GRAPHQL_VALIDATION_FAILED" },
            })
        );
    }

    #[test]
    fn a_served_core_root_reports_only_the_variable_rule() {
        assert_eq!(
            core_messages(
                "query($n:Int!){ currentWorkspace { id } }",
                RootClassification::Core,
            ),
            ["Variable \"$n\" is never used."]
        );
    }

    #[test]
    fn a_workspace_root_is_rejected_on_its_variables_before_it_runs() {
        assert_eq!(
            core_messages(
                "query($n:Int!){ people(first:1){ edges{ node{ id } } } }",
                RootClassification::Workspace,
            ),
            ["Variable \"$n\" is never used."]
        );
    }

    #[test]
    fn a_document_without_variable_problems_passes_the_core_gate() {
        assert!(core_messages(
            "query{ people(first:1){ edges{ node{ id } } } }",
            RootClassification::Workspace,
        )
        .is_empty());
        assert!(
            core_messages(
                "mutation{ destroyPerson(data:{}){ id } }",
                RootClassification::Core
            )
            .first()
            .is_some_and(|message| message.starts_with("Cannot query field")),
            "a root the core plane does not serve keeps its field rejection"
        );
    }

    #[test]
    fn the_core_root_catalog_matches_the_roots_the_handler_serves() {
        assert_eq!(
            CORE_ROOT_FIELDS,
            [
                "currentWorkspace",
                "recordPermissions",
                "coreWorkflows",
                "createFileUpload",
                "completeFileUpload",
                "abortFileUpload",
                "answerToolCall",
                "__typename",
            ]
        );
        assert!(core_root_field("currentWorkspace"));
        assert!(core_root_field("answerToolCall"));
        assert!(!core_root_field("findManyPeople"));
        assert!(!core_root_field("destroyPerson"));
        assert!(!core_root_field("bogusRootZzz"));
        for sibling in [
            "createChatThread",
            "openDirectMessage",
            "sendChatMessage",
            "retryChatMessage",
            "stopAgentChatStream",
            "runAgent",
            "generate",
            "stopGenerate",
        ] {
            assert!(
                !core_root_field(sibling),
                "{sibling} is a metadata-plane root and the reference rejects it on core"
            );
        }
    }

    fn core_filter_shape_spec(type_name: &str) -> Value {
        let specs = schema_type_specs(&WorkspaceSchema::build(&FlatWorkspaceMaps::default()));
        specs
            .into_iter()
            .find(|spec| spec.get("name").and_then(Value::as_str) == Some(type_name))
            .unwrap_or_else(|| {
                panic!("{type_name} is not declared in the core introspection specs")
            })
    }

    fn rendered_core_ref(value: &Value) -> String {
        match value.get("kind").and_then(Value::as_str) {
            Some("NON_NULL") => format!("{}!", rendered_core_ref(&value["ofType"])),
            Some("LIST") => format!("[{}]", rendered_core_ref(&value["ofType"])),
            _ => value
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("<anonymous>")
                .to_string(),
        }
    }

    fn core_member_signatures(type_name: &str) -> Vec<String> {
        core_filter_shape_spec(type_name)["inputFields"]
            .as_array()
            .unwrap_or_else(|| panic!("{type_name} publishes no inputFields"))
            .iter()
            .map(|entry| {
                format!(
                    "{}:{}:{}",
                    entry["name"].as_str().unwrap_or("?"),
                    entry["type"]["kind"].as_str().unwrap_or("?"),
                    rendered_core_ref(&entry["type"])
                )
            })
            .collect()
    }

    #[test]
    fn the_core_plane_declares_every_reference_filter_type_with_the_reference_kind() {
        let specs = schema_type_specs(&WorkspaceSchema::build(&FlatWorkspaceMaps::default()));
        let declared: Vec<&str> = specs
            .iter()
            .filter_map(|spec| spec.get("name").and_then(Value::as_str))
            .collect();
        assert_eq!(
            super::super::schema::CORE_FILTER_SHAPES.len(),
            32,
            "the reference-only core census measured 32 type names, so the table must carry 32"
        );
        for shape in super::super::schema::CORE_FILTER_SHAPES {
            let found = declared.iter().filter(|name| **name == shape.name).count();
            assert_eq!(
                found, 1,
                "{} is declared {} time(s) on the core plane, the reference declares it once",
                shape.name, found
            );
            let kind = specs
                .iter()
                .find(|spec| spec.get("name").and_then(Value::as_str) == Some(shape.name))
                .and_then(|spec| spec.get("kind"))
                .and_then(Value::as_str)
                .unwrap_or("<missing>");
            assert_eq!(
                kind, shape.kind,
                "{} publishes kind {kind} where the reference declares {}",
                shape.name, shape.kind
            );
        }
    }

    #[test]
    fn every_declared_core_filter_type_keeps_the_reference_member_order_and_nullability() {
        for shape in super::super::schema::CORE_FILTER_SHAPES {
            if shape.members.is_empty() {
                continue;
            }
            let expected: Vec<String> = shape
                .members
                .iter()
                .map(|(name, rendered)| {
                    let inner = rendered
                        .trim_start_matches(['!', '['])
                        .trim_end_matches(['!', ']']);
                    let kind = if rendered.starts_with('[') {
                        "LIST"
                    } else if rendered.ends_with('!') {
                        "NON_NULL"
                    } else if inner.ends_with("Enum") || inner == "FilterIs" {
                        "ENUM"
                    } else if inner.ends_with("Filter") || inner.ends_with("FilterInput") {
                        "INPUT_OBJECT"
                    } else {
                        "SCALAR"
                    };
                    format!("{name}:{kind}:{rendered}")
                })
                .collect();
            let actual = core_member_signatures(shape.name);
            assert_eq!(
                actual.len(),
                expected.len(),
                "{} publishes {} member(s) where the reference declares {}",
                shape.name,
                actual.len(),
                expected.len()
            );
            for index in 0..expected.len() {
                assert_eq!(
                    actual[index], expected[index],
                    "{} member {} differs from the reference declaration (slot order and nullability are the contract)",
                    shape.name, index
                );
            }
        }
    }

    #[test]
    fn the_enum_filter_family_publishes_the_reference_operator_set_over_its_own_enum() {
        let mut checked = 0;
        for shape in super::super::schema::CORE_FILTER_SHAPES {
            let Some(base) = shape.name.strip_suffix("EnumFilter") else {
                continue;
            };
            let enum_name = format!("{base}Enum");
            assert_eq!(
                core_member_signatures(shape.name),
                vec![
                    format!("eq:ENUM:{enum_name}"),
                    format!("neq:ENUM:{enum_name}"),
                    format!("in:LIST:[{enum_name}]"),
                    format!("containsAny:LIST:[{enum_name}]"),
                    "is:ENUM:FilterIs".to_string(),
                    "isEmptyArray:SCALAR:Boolean".to_string(),
                    format!("gt:ENUM:{enum_name}"),
                    format!("gte:ENUM:{enum_name}"),
                    format!("lt:ENUM:{enum_name}"),
                    format!("lte:ENUM:{enum_name}"),
                ],
                "{} must carry the reference's ten operators against {enum_name}",
                shape.name
            );
            checked += 1;
        }
        assert_eq!(
            checked, 16,
            "the reference census names 16 *EnumFilter types"
        );
    }

    #[test]
    fn the_composite_core_filter_inputs_declare_the_literal_reference_member_types() {
        let expected: Vec<(&str, Vec<&str>)> = vec![
            (
                "ActorFilterInput",
                vec![
                    "source:INPUT_OBJECT:ActorSourceEnumFilter",
                    "workspaceMemberId:INPUT_OBJECT:UUIDFilter",
                    "name:INPUT_OBJECT:StringFilter",
                    "context:INPUT_OBJECT:RawJsonFilter",
                ],
            ),
            (
                "AddressFilterInput",
                vec![
                    "addressStreet1:INPUT_OBJECT:StringFilter",
                    "addressStreet2:INPUT_OBJECT:StringFilter",
                    "addressCity:INPUT_OBJECT:StringFilter",
                    "addressPostcode:INPUT_OBJECT:StringFilter",
                    "addressState:INPUT_OBJECT:StringFilter",
                    "addressCountry:INPUT_OBJECT:StringFilter",
                    "addressLat:INPUT_OBJECT:BigFloatFilter",
                    "addressLng:INPUT_OBJECT:BigFloatFilter",
                ],
            ),
            (
                "CurrencyFilterInput",
                vec![
                    "amountMicros:INPUT_OBJECT:BigFloatFilter",
                    "currencyCode:INPUT_OBJECT:StringFilter",
                ],
            ),
            (
                "EmailsFilterInput",
                vec![
                    "primaryEmail:INPUT_OBJECT:StringFilter",
                    "additionalEmails:INPUT_OBJECT:RawJsonFilter",
                ],
            ),
            (
                "FullNameFilterInput",
                vec![
                    "firstName:INPUT_OBJECT:StringFilter",
                    "lastName:INPUT_OBJECT:StringFilter",
                ],
            ),
            (
                "LinksFilterInput",
                vec![
                    "primaryLinkLabel:INPUT_OBJECT:StringFilter",
                    "primaryLinkUrl:INPUT_OBJECT:StringFilter",
                    "secondaryLinks:INPUT_OBJECT:RawJsonFilter",
                ],
            ),
            (
                "PhonesFilterInput",
                vec![
                    "primaryPhoneNumber:INPUT_OBJECT:StringFilter",
                    "primaryPhoneCountryCode:INPUT_OBJECT:StringFilter",
                    "primaryPhoneCallingCode:INPUT_OBJECT:StringFilter",
                    "additionalPhones:INPUT_OBJECT:RawJsonFilter",
                ],
            ),
            (
                "ArrayFilter",
                vec![
                    "containsIlike:SCALAR:String",
                    "is:ENUM:FilterIs",
                    "isEmptyArray:SCALAR:Boolean",
                ],
            ),
            (
                "BooleanFilter",
                vec!["eq:SCALAR:Boolean", "is:ENUM:FilterIs"],
            ),
            (
                "RawJsonFilter",
                vec![
                    "is:ENUM:FilterIs",
                    "like:SCALAR:String",
                    "ilike:SCALAR:String",
                ],
            ),
            ("TSVectorFilter", vec!["search:SCALAR:String"]),
        ];
        for (type_name, members) in expected {
            assert_eq!(
                core_member_signatures(type_name),
                members,
                "{type_name} must publish the reference's members, in order, with the reference's kinds"
            );
        }
    }

    #[test]
    fn the_numeric_core_filters_keep_the_non_empty_list_operand_and_the_field_reference_operators()
    {
        for (type_name, scalar) in [
            ("IntFilter", "Int"),
            ("FloatFilter", "Float"),
            ("BigFloatFilter", "BigFloat"),
        ] {
            let signatures = core_member_signatures(type_name);
            assert!(
                signatures.contains(&format!("in:LIST:[{scalar}!]")),
                "{type_name} must declare in as [{scalar}!] like the reference, got {signatures:?}"
            );
            for operator in ["gtField", "gteField", "ltField", "lteField"] {
                assert!(
                    signatures.contains(&format!("{operator}:SCALAR:String")),
                    "{type_name} is missing the reference's {operator}:String field-reference operator"
                );
            }
        }
    }

    #[test]
    fn the_cursor_types_are_declared_as_scalars_without_members() {
        for type_name in ["ConnectionCursor", "Cursor"] {
            let spec = core_filter_shape_spec(type_name);
            assert_eq!(
                spec["kind"], "SCALAR",
                "the reference declares {type_name} as a SCALAR, not an object with members"
            );
            assert!(
                spec.get("inputFields").is_none(),
                "{type_name} publishes inputFields, so __type reports members the reference leaves null"
            );
        }
    }

    #[test]
    fn the_sdl_surface_declares_the_same_reference_filter_types_as_the_specs() {
        let sdl = WorkspaceSchema::build(&FlatWorkspaceMaps::default()).sdl();
        for shape in super::super::schema::CORE_FILTER_SHAPES {
            if shape.kind == "SCALAR" {
                assert!(
                    sdl.contains(&format!("scalar {}\n", shape.name)),
                    "the SDL surface does not declare scalar {}",
                    shape.name
                );
                continue;
            }
            let mut expected = format!("input {} {{\n", shape.name);
            for (name, rendered) in shape.members {
                expected.push_str(&format!("  {}: {}\n", name, rendered));
            }
            expected.push_str("}\n");
            assert!(
                sdl.contains(&expected),
                "the SDL surface does not declare {} with the reference's members in order",
                shape.name
            );
        }
    }

    fn core_field_rendered(specs: &[Value], owner: &str, member: &str) -> String {
        let spec = specs
            .iter()
            .find(|spec| spec.get("name").and_then(Value::as_str) == Some(owner))
            .unwrap_or_else(|| panic!("{owner} is not declared in the core introspection specs"));
        let field = spec["fields"]
            .as_array()
            .unwrap_or_else(|| panic!("{owner} publishes no fields"))
            .iter()
            .find(|field| field["name"].as_str() == Some(member))
            .unwrap_or_else(|| panic!("{owner} declares no {member} member"));
        rendered_core_ref(&field["type"])
    }

    #[test]
    fn the_reference_cursor_members_publish_the_reference_scalar_types() {
        let specs = schema_type_specs(&core_arg_contract_schema());

        assert_eq!(
            core_field_rendered(&specs, "PageInfo", "startCursor"),
            "ConnectionCursor",
            "PageInfo.startCursor must be the reference's nullable ConnectionCursor scalar"
        );
        assert_eq!(
            core_field_rendered(&specs, "PageInfo", "endCursor"),
            "ConnectionCursor",
            "PageInfo.endCursor must be the reference's nullable ConnectionCursor scalar"
        );
        assert_eq!(
            core_field_rendered(&specs, "PersonEdge", "cursor"),
            "Cursor!",
            "PersonEdge.cursor must be the reference's non-null Cursor scalar"
        );
        assert_eq!(
            core_field_rendered(&specs, "PersonConnection", "pageInfo"),
            "PageInfo!",
            "PersonConnection.pageInfo must stay the reference's non-null PageInfo"
        );
        assert_eq!(
            core_field_rendered(&specs, "SearchResultEdge", "cursor"),
            "String!",
            "the reference declares no SearchResultEdge, so the port keeps its own cursor shape"
        );
        assert_eq!(
            core_field_rendered(&specs, "SearchResultPageInfo", "endCursor"),
            "String",
            "the reference declares no SearchResultPageInfo, so the port keeps its own cursor shape"
        );
    }

    #[test]
    fn the_sdl_surface_types_the_cursor_members_as_the_reference_scalars() {
        let sdl = core_arg_contract_schema().sdl();

        assert!(
            sdl.contains(
                "type PageInfo {\n  startCursor: ConnectionCursor\n  endCursor: ConnectionCursor\n"
            ),
            "the SDL surface still types PageInfo cursors with a scalar the reference does not use"
        );
        assert!(
            sdl.contains("type PersonEdge {\n  node: Person!\n  cursor: Cursor!\n}"),
            "the SDL surface still types the edge cursor as a String instead of the reference's Cursor!"
        );
        assert_eq!(
            sdl.matches("cursor: String!").count(),
            1,
            "only the port-only SearchResultEdge may keep a String cursor in the SDL surface"
        );
        assert!(
            sdl.contains("type SearchResultEdge {\n  node: SearchRecord!\n  cursor: String!\n}"),
            "the port-only SearchResultEdge must keep the String cursor the single count above allows"
        );
    }

    fn core_input_member_signatures(specs: &[Value], type_name: &str) -> Vec<String> {
        specs
            .iter()
            .find(|spec| spec.get("name").and_then(Value::as_str) == Some(type_name))
            .and_then(|spec| spec.get("inputFields"))
            .and_then(Value::as_array)
            .unwrap_or_else(|| panic!("{type_name} publishes no inputFields on the specs surface"))
            .iter()
            .map(|entry| {
                format!(
                    "{}:{}",
                    entry["name"].as_str().unwrap_or("?"),
                    rendered_core_ref(&entry["type"])
                )
            })
            .collect()
    }

    #[test]
    fn the_specs_surface_types_filter_input_members_as_the_reference_does() {
        let notes = schema_type_specs(&files_field_schema());
        let note_members = core_input_member_signatures(&notes, "NoteFilterInput");
        assert!(
            note_members.contains(&String::from("attachments:RawJsonFilter")),
            "the reference types a FILES filter member as RawJsonFilter, the specs surface publishes {note_members:?}"
        );

        let tasks = schema_type_specs(&relation_sibling_schema());
        let task_members = core_input_member_signatures(&tasks, "TaskFilterInput");
        assert!(
            task_members.contains(&String::from("title:StringFilter")),
            "the reference types a TEXT filter member as StringFilter, the specs surface publishes {task_members:?}"
        );
        assert!(
            task_members.contains(&String::from("assigneeId:UUIDFilter")),
            "the reference types the relation join column as UUIDFilter, the specs surface publishes {task_members:?}"
        );
        assert!(
            task_members.contains(&String::from("and:[TaskFilterInput]")),
            "the reference declares the self-reference as a list of nullable filter inputs, the specs surface publishes {task_members:?}"
        );
        assert!(
            !task_members.iter().any(|member| member.ends_with(":JSON")),
            "every measurable member of the fixture must publish a reference filter type, the specs surface publishes {task_members:?}"
        );
    }

    #[test]
    fn the_core_plane_keeps_the_answer_root_out_of_the_introspection_specs() {
        let specs = schema_type_specs(&WorkspaceSchema::build(&FlatWorkspaceMaps::default()));
        let names = specs
            .iter()
            .filter_map(|spec| spec["name"].as_str())
            .collect::<Vec<_>>();
        let mutation = specs
            .iter()
            .find(|spec| spec["name"] == "Mutation")
            .expect("Mutation type");
        let fields = mutation["fields"]
            .as_array()
            .expect("mutation fields")
            .iter()
            .filter_map(|entry| entry["name"].as_str())
            .collect::<Vec<_>>();

        assert!(
            !fields.contains(&"answerToolCall"),
            "the reference answers answerToolCall on core /graphql while __type(Mutation) omits it"
        );
        for type_name in ["AnswerToolCallInput", "AnswerToolCallResult"] {
            assert!(
                !names.contains(&type_name),
                "{type_name} stays out of the introspected types, matching __type returning null"
            );
        }
    }
}
