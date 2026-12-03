use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::FromRequestParts;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::Request;
use axum::extract::State;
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

use crate::auth::middleware::AuthContext;
#[cfg(test)]
use crate::metadata::api::service::load_flat_maps;
use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::FlatWorkspaceMaps;
use crate::metadata::flat::RelationType;
use crate::metadata::names::camel_case;
use crate::metadata::names::pascal_case;
use crate::permissions::records_permissions_for_auth;
use crate::permissions::PermissionError;
use crate::query::cursor::decode_cursor;
use crate::query::entry::workspace_cache;
use crate::query::runner::aggregate::Aggregate;
use crate::query::runner::aggregate::AggregateOperation;
use crate::query::runner::create_many_with_event_snapshots;
use crate::query::runner::create_one;
use crate::query::runner::find_duplicates;
use crate::query::runner::find_many;
use crate::query::runner::find_one;
use crate::query::runner::find_one::FindOneArgs;
use crate::query::runner::group_by_with_options;
use crate::query::runner::merge_many;
use crate::query::runner::require_filtered_mutation_execution;
use crate::query::runner::run_mutation;
use crate::query::runner::run_mutation_one;
use crate::query::runner::ActorContext;
use crate::query::runner::CreateArgs;
use crate::query::runner::FilteredMutationKind;
use crate::query::runner::FindManyArgs;
use crate::query::runner::GroupByDefinition;
use crate::query::runner::GroupByOrder;
use crate::query::runner::MergeManyArgs;
use crate::query::runner::NestedRelationSelection;
use crate::query::runner::RunnerSchema;
use crate::query::runner::DEFAULT_RECORDS_PER_GROUP_LIMIT;
use crate::state::AppState;

use super::rest_parser::coerce_filter_values;
use super::rest_parser::parse_aggregates;
use super::rest_parser::parse_bool;
use super::rest_parser::parse_depth;
use super::rest_parser::parse_fields;
use super::rest_parser::parse_filter;
use super::rest_parser::parse_group_order_by;
use super::rest_parser::parse_limit;
use super::rest_parser::parse_order_by;
use super::rest_parser::pick_fields;
use super::schema::WorkspaceSchema;

pub const DEFAULT_PAGE_SIZE: usize = 60;

pub const MAX_PAGE_SIZE: usize = 200;

const EXCLUDED_RELATION_TARGET_UNIVERSAL_IDENTIFIER: &str = "20202020-6736-4337-b5c4-8b39fae325a5";

pub fn router() -> Router<AppState> {
    Router::new().route("/{*path}", any(rest_endpoint))
}

#[derive(Debug, Clone)]
pub struct RestError {
    pub status: StatusCode,
    pub error: &'static str,
    pub messages: Vec<String>,
    pub code: &'static str,
    include_code: bool,
    validation_rule_violations: Option<Box<Value>>,
}

impl RestError {
    pub fn new(
        status: StatusCode,
        error: &'static str,
        code: &'static str,
        message: impl Into<String>,
    ) -> Self {
        Self {
            status,
            error,
            messages: vec![message.into()],
            code,
            include_code: false,
            validation_rule_violations: None,
        }
    }

    pub fn bad_request(message: impl Into<String>) -> Self {
        Self::new(
            StatusCode::BAD_REQUEST,
            "BadRequestException",
            "BAD_REQUEST",
            message,
        )
    }

    pub fn invalid_limit(message: impl Into<String>) -> Self {
        Self::bad_request(message).with_code("INVALID_LIMIT_QUERY_PARAM")
    }

    pub fn invalid_depth(message: impl Into<String>) -> Self {
        Self::bad_request(message).with_code("INVALID_DEPTH_QUERY_PARAM")
    }

    pub fn invalid_fields(message: impl Into<String>) -> Self {
        Self::bad_request(message).with_code("INVALID_FIELDS_QUERY_PARAM")
    }

    pub fn invalid_filter(message: impl Into<String>) -> Self {
        Self::bad_request(message).with_code("INVALID_FILTER_QUERY_PARAM")
    }

    pub fn invalid_order_by(message: impl Into<String>) -> Self {
        Self::bad_request(message).with_code("INVALID_ORDER_BY_QUERY_PARAM")
    }

    pub fn invalid_group_by(message: impl Into<String>) -> Self {
        Self::bad_request(message).with_code("INVALID_GROUP_BY_QUERY_PARAM")
    }

    pub fn invalid_aggregates(message: impl Into<String>) -> Self {
        Self::bad_request(message).with_code("INVALID_AGGREGATE_FIELDS_QUERY_PARAM")
    }

    pub fn invalid_cursor(message: impl Into<String>) -> Self {
        Self::bad_request(message).with_code("INVALID_CURSOR")
    }

    pub fn record_not_found() -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            "NotFoundException",
            "RECORD_NOT_FOUND",
            "Record not found",
        )
    }

    pub fn method_not_allowed() -> Self {
        Self::new(
            StatusCode::METHOD_NOT_ALLOWED,
            "MethodNotAllowedException",
            "METHOD_NOT_ALLOWED",
            "Method not supported.",
        )
    }

    pub fn unknown_object(name: &str) -> Self {
        Self::bad_request(format!("object '{name}' not found. eg: companies"))
    }

    pub fn with_code(mut self, code: &'static str) -> Self {
        self.code = code;
        self
    }

    pub fn with_response_code(mut self) -> Self {
        self.include_code = true;
        self
    }

    pub fn with_validation_rule_violations(mut self, violations: Value) -> Self {
        self.validation_rule_violations = Some(Box::new(violations));
        self.include_code = true;
        self
    }

    pub fn response(&self) -> Response {
        let mut payload = json!({
            "statusCode": self.status.as_u16(),
            "error": self.error,
            "messages": self.messages,
        });
        if self.include_code {
            payload["code"] = json!(self.code);
        }
        if let Some(violations) = &self.validation_rule_violations {
            payload["validationRuleViolations"] = (**violations).clone();
        }
        (self.status, Json(payload)).into_response()
    }
}

async fn parse_body(method: &Method, body: axum::body::Body) -> Result<Value, Box<Response>> {
    if !matches!(
        method,
        &Method::POST | &Method::PATCH | &Method::PUT | &Method::DELETE
    ) {
        return Ok(Value::Object(Map::new()));
    }
    let bytes = match axum::body::to_bytes(body, 1024 * 1024).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Err(Box::new(
                RestError::bad_request("Request body was too large or unreadable").response(),
            ))
        }
    };
    if bytes.is_empty() {
        return Ok(Value::Object(Map::new()));
    }
    match serde_json::from_slice::<Value>(&bytes) {
        Ok(Value::Object(object)) => Ok(Value::Object(object)),
        Ok(_) => Err(Box::new(
            RestError::bad_request("Request body must be an object").response(),
        )),
        Err(error) => Err(Box::new(malformed_json_response(&bytes, &error))),
    }
}

fn malformed_json_response(bytes: &[u8], error: &serde_json::Error) -> Response {
    let text = String::from_utf8_lossy(bytes);
    let message = if error.is_eof() {
        "Unexpected end of JSON input".to_string()
    } else {
        let offset = json_error_offset(&text, error);
        let token = match text.trim_start().chars().next() {
            Some(first) if !matches!(first, '{' | '[' | '"' | '-' | '0'..='9') => first,
            _ => text.chars().nth(offset).unwrap_or('?'),
        };
        format!("Unexpected token '{token}', \"{text}\" is not valid JSON")
    };
    (
        StatusCode::BAD_REQUEST,
        Json(json!({
            "message": message,
            "error": "Bad Request",
            "statusCode": 400,
        })),
    )
        .into_response()
}

fn json_error_offset(text: &str, error: &serde_json::Error) -> usize {
    let mut offset = 0usize;
    for line in text
        .split_inclusive('\n')
        .take(error.line().saturating_sub(1))
    {
        offset += line.chars().count();
    }
    offset + error.column().saturating_sub(1)
}

async fn rest_endpoint(
    State(state): State<AppState>,
    Path(path): Path<String>,
    Query(parameters): Query<HashMap<String, String>>,
    request: Request,
) -> Response {
    let (mut parts, body) = request.into_parts();
    let parsed_body = match parse_body(&parts.method, body).await {
        Ok(parsed) => parsed,
        Err(response) => return *response,
    };
    let auth = match AuthContext::from_request_parts(&mut parts, &state).await {
        Ok(context) => context,
        Err(error) => return error.into_response(),
    };

    if auth.agent_id.is_some() {
        return RestError::new(
            StatusCode::UNAUTHORIZED,
            "UnauthorizedException",
            "INVALID_AUTH_CONTEXT",
            "This token is only accepted by MCP",
        )
        .response();
    }

    let Some(workspace_id) = auth.workspace_id else {
        return RestError::new(
            StatusCode::UNAUTHORIZED,
            "UnauthorizedException",
            "INVALID_AUTH_CONTEXT",
            "Could not retrieve workspace ID",
        )
        .response();
    };

    let cached = match workspace_cache::cached_workspace(&state, workspace_id).await {
        Ok(cached) => cached,
        Err(error) => return RestError::internal(error.message.clone()).response(),
    };
    let maps = cached.maps();
    let schema = cached.schema();
    let permissions = match records_permissions_for_auth(&state, &auth).await {
        Ok(permissions) => permissions,
        Err(error) => return rest_permission_error(error).response(),
    };
    let mask_unreadable = permissions.is_some();
    let runner_schema = Arc::new(
        RunnerSchema::from_blueprint(
            cached.blueprint(),
            permissions,
            mask_unreadable,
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
    let path_parts = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();

    if path_parts.is_empty() {
        return RestError::bad_request("A REST object path is required").response();
    }

    let actor = ActorContext::from_auth(&auth);
    match dispatch_rest(
        &state,
        maps,
        schema,
        &runner_schema,
        &parts.method,
        &path_parts,
        &parameters,
        parsed_body,
        actor,
    )
    .await
    {
        Ok(response) => response,
        Err(error) => error.response(),
    }
}

impl RestError {
    pub fn internal(message: impl Into<String>) -> Self {
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "InternalServerErrorException",
            "INTERNAL_SERVER_ERROR",
            message,
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn dispatch_rest(
    state: &AppState,
    _maps: &FlatWorkspaceMaps,
    schema: &WorkspaceSchema,
    runner_schema: &Arc<RunnerSchema>,
    method: &Method,
    path: &[&str],
    parameters: &HashMap<String, String>,
    body: Value,
    actor: ActorContext,
) -> Result<Response, RestError> {
    let core_path = core_segments(path);

    if batch_prefix(path) && *method == Method::POST {
        let object_model = rest_object(schema, core_path.first().copied().unwrap_or_default())?;
        let object = object_model.name_singular.clone();
        let records = body
            .get("data")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_object)
                    .cloned()
                    .collect::<Vec<_>>()
            })
            .ok_or_else(|| RestError::bad_request("createMany requires data"))?;
        let created = create_many_with_event_snapshots(
            &state.core_pool,
            runner_schema,
            &object,
            &CreateArgs {
                records,
                upsert: parse_bool(parameter(parameters, "upsert"))?.unwrap_or(false),
                backfill_position_undefined: true,
                actor: Some(actor.clone()),
            },
        )
        .await
        .map_err(rest_runner_error)?;
        super::record_events::publish_mutation_snapshots(
            state,
            runner_schema,
            &object,
            "updated",
            created.updated_snapshots,
            None,
            Some(&actor),
        )
        .await;
        super::record_events::publish_created_records(
            state,
            runner_schema,
            &object,
            created.created_records,
            created.outbox.as_ref(),
            Some(&actor),
        )
        .await;
        let ids = created.ids;
        let mut records = records_by_ids(state, runner_schema, &object, &ids, false, &[]).await?;
        shape_rest_records(runner_schema, &object, &mut records, None, &[]);
        let response = format_mutation_array(
            &format!("create{}", pascal_case(&object_model.name_plural)),
            records,
        );

        return Ok((StatusCode::CREATED, Json(response)).into_response());
    }

    let object_model = rest_target(schema, method, path)?;
    let object = object_model.name_singular.as_str();
    let depth = parse_depth(parameter(parameters, "depth"))?;
    let fields = parse_fields(parameter(parameters, "fields"))?;
    let (picked_fields, relations) =
        resolve_rest_fields(schema, runner_schema, object, fields.as_deref(), depth)?;
    let nested = nested_from_names(runner_schema, object, &relations);

    if let Some(id_or_action) = core_path.get(1).copied() {
        match id_or_action {
            "groupBy" if *method == Method::GET => {
                let request = rest_group_by_request(schema, runner_schema, object, parameters)?;
                let filter = coerce_filter(parameter(parameters, "filter"), object_model)?;
                let with_deleted =
                    parse_bool(parameter(parameters, "soft_delete"))?.unwrap_or(false);
                let groups = group_by_with_options(
                    &state.core_pool,
                    runner_schema,
                    object,
                    filter.as_ref(),
                    with_deleted,
                    &request.definitions,
                    &request.aggregates,
                    request.limit,
                    request.timezone.as_deref(),
                    &request.order_by,
                    request.include_records,
                    request.record_order_by.as_ref(),
                    request.offset_for_records,
                    request.records_per_group,
                )
                .await
                .map_err(rest_runner_error)?;
                let output = rest_group_by_output(
                    state,
                    runner_schema,
                    object,
                    with_deleted,
                    &request,
                    groups,
                )
                .await?;

                return Ok(Json(output).into_response());
            }
            "duplicates" if *method == Method::POST => {
                let ids = match body.get("ids").filter(|value| !value.is_null()) {
                    None => None,
                    Some(Value::Array(values)) => Some(
                        values
                            .iter()
                            .filter(|value| !value.is_null())
                            .map(|value| {
                                value
                                    .as_str()
                                    .and_then(|value| Uuid::parse_str(value).ok())
                                    .ok_or_else(|| {
                                        RestError::bad_request("ids must be a list of UUIDs")
                                    })
                            })
                            .collect::<Result<Vec<_>, _>>()?,
                    ),
                    Some(_) => return Err(RestError::bad_request("ids must be a list of UUIDs")),
                };
                let data = match body.get("data").filter(|value| !value.is_null()) {
                    None => None,
                    Some(Value::Array(values)) => Some(values.clone()),
                    Some(_) => return Err(RestError::bad_request("data must be a list")),
                };
                match (&ids, &data) {
                    (None, None) => {
                        return Err(RestError::bad_request(
                            "You have to provide either \"data\" or \"ids\" argument",
                        ))
                    }
                    (Some(_), Some(_)) => {
                        return Err(RestError::bad_request(
                            "You cannot provide both \"data\" and \"ids\" arguments",
                        ))
                    }
                    (None, Some(values)) if values.is_empty() => {
                        return Err(RestError::bad_request(
                            "The \"data\" condition can not be empty when \"ids\" input not provided",
                        ))
                    }
                    _ => {}
                }
                let connections = find_duplicates(
                    &state.core_pool,
                    runner_schema.clone(),
                    object,
                    ids.as_deref().unwrap_or(&[]),
                    data.as_deref(),
                    picked_fields.clone().unwrap_or_default(),
                    nested.clone(),
                )
                .await
                .map_err(rest_runner_error)?;
                let output = connections
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|connection| {
                        let mut records = connection["edges"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .filter_map(|edge| edge.get("node"))
                            .cloned()
                            .collect::<Vec<_>>();
                        shape_rest_records(
                            runner_schema,
                            object,
                            &mut records,
                            picked_fields.as_deref(),
                            &nested,
                        );
                        json!({
                            (format!("{object}Duplicates")): records,
                            "totalCount": connection["totalCount"],
                            "pageInfo": connection["pageInfo"],
                        })
                    })
                    .collect::<Vec<_>>();
                return Ok(Json(json!({"data": output})).into_response());
            }
            "duplicates" => return Err(RestError::method_not_allowed()),
            "merge" if *method == Method::PATCH => {
                let args = parse_merge_args(&body)?;
                let mut record = merge_many(
                    &state.core_pool,
                    runner_schema,
                    object,
                    &args,
                    Some(&actor),
                    picked_fields.clone().unwrap_or_default(),
                    nested.clone(),
                )
                .await
                .map_err(rest_runner_error)?;
                shape_rest_record(
                    runner_schema,
                    object,
                    &mut record,
                    picked_fields.as_deref(),
                    &nested,
                );
                let key = format!("merge{}", pascal_case(object));
                return Ok(Json(json!({"data": {key: record}})).into_response());
            }
            "merge" => return Err(RestError::method_not_allowed()),
            "restore" if *method == Method::PATCH => {
                return restore_records(
                    state,
                    runner_schema,
                    object,
                    None,
                    parameters,
                    &body,
                    actor,
                    picked_fields.as_deref(),
                    &nested,
                )
                .await;
            }
            id => {
                if core_path.get(2).copied() == Some("restore") {
                    return restore_records(
                        state,
                        runner_schema,
                        object,
                        Some(id),
                        parameters,
                        &body,
                        actor,
                        picked_fields.as_deref(),
                        &nested,
                    )
                    .await;
                }

                let id = parse_path_uuid(id)?;

                return id_operation(
                    state,
                    schema,
                    runner_schema,
                    object_model,
                    method,
                    parameters,
                    body,
                    actor,
                    object,
                    id,
                    picked_fields,
                    &nested,
                )
                .await;
            }
        }
    }

    match *method {
        Method::GET => {
            if parameter(parameters, "starting_after").is_some()
                && parameter(parameters, "ending_before").is_some()
            {
                return Err(RestError::invalid_cursor(
                    "Cannot provide both before and after",
                ));
            }

            let order_by = parse_order_by(parameter(parameters, "order_by"))?;
            validate_order_by(schema, object, order_by.as_ref())?;
            let filter = coerce_filter(parameter(parameters, "filter"), object_model)?;
            let args = FindManyArgs {
                filter,
                order_by,
                first: parse_limit(parameter(parameters, "limit"))?
                    .or(Some(DEFAULT_PAGE_SIZE))
                    .map(|value| value.min(MAX_PAGE_SIZE)),
                after: optional_cursor(parameter(parameters, "starting_after"))?,
                before: optional_cursor(parameter(parameters, "ending_before"))?,
                selected_field_names: fields.clone().unwrap_or_default(),
                ..Default::default()
            };
            let result = find_many(
                &state.core_pool,
                runner_schema,
                object,
                &args,
                true,
                &nested,
            )
            .await
            .map_err(rest_runner_error)?;
            let mut records = result.records;

            shape_rest_records(
                runner_schema,
                object,
                &mut records,
                picked_fields.as_deref(),
                &nested,
            );

            Ok(Json(json!({
                "data": { camel_case(object_model.name_plural.as_str()): records },
                "totalCount": result.total_count,
                "pageInfo": {
                    "startCursor": result.page_info.start_cursor,
                    "endCursor": result.page_info.end_cursor,
                    "hasNextPage": result.page_info.has_next_page,
                    "hasPreviousPage": result.page_info.has_previous_page,
                },
            }))
            .into_response())
        }
        Method::POST => {
            let data = body.get("data").cloned().unwrap_or(body.clone());
            let Some(data) = data.as_object().cloned() else {
                return Err(RestError::bad_request("createOne requires data"));
            };
            let id = create_one(
                &state.core_pool,
                runner_schema,
                object,
                data,
                parse_bool(parameter(parameters, "upsert"))?.unwrap_or(false),
                true,
                Some(&actor),
            )
            .await
            .map_err(rest_runner_error)?;
            let mut records = records_by_ids(
                state,
                runner_schema,
                object,
                &[id],
                false,
                &nested_from_names(runner_schema, object, &relations),
            )
            .await?;
            let mut record = records.remove(0);

            shape_rest_record(
                runner_schema,
                object,
                &mut record,
                picked_fields.as_deref(),
                &nested,
            );

            let key = format!("create{}", pascal_case(object));
            Ok((
                StatusCode::CREATED,
                Json(json!({ "data": { key: record } })),
            )
                .into_response())
        }
        Method::PATCH | Method::PUT => {
            let filter =
                coerce_filter(parameter(parameters, "filter"), object_model)?.ok_or_else(|| {
                    RestError::bad_request("A non-empty filter is required for a bulk mutation")
                })?;
            let data = body
                .get("data")
                .cloned()
                .ok_or_else(|| RestError::bad_request("updateMany requires data"))?;
            let execution = require_filtered_mutation_execution(
                &state.core_pool,
                runner_schema,
                object,
                FilteredMutationKind::Update,
                Some(filter.clone()),
                Some(data),
                Some(&actor),
                false,
                vec![String::from("id")],
            )
            .await
            .map_err(rest_runner_error)?;
            let snapshots = execution.snapshots;
            super::record_events::publish_mutation_snapshots(
                state,
                runner_schema,
                object,
                "updated",
                snapshots,
                execution.outbox.as_ref(),
                Some(&actor),
            )
            .await;
            let mut records = find_many(
                &state.core_pool,
                runner_schema,
                object,
                &FindManyArgs {
                    filter: Some(filter),
                    selected_field_names: fields.clone().unwrap_or_default(),
                    ..Default::default()
                },
                false,
                &nested_from_names(runner_schema, object, &relations),
            )
            .await
            .map_err(rest_runner_error)?
            .records;

            shape_rest_records(
                runner_schema,
                object,
                &mut records,
                picked_fields.as_deref(),
                &nested,
            );

            let plural = object_model.name_plural.as_str();
            let key = format!("update{}", pascal_case(plural));
            Ok(Json(json!({ "data": { key: records } })).into_response())
        }
        Method::DELETE => {
            let soft_delete = parse_bool(parameter(parameters, "soft_delete"))?.unwrap_or(false);
            let filter = coerce_filter(parameter(parameters, "filter"), object_model)?
                .ok_or_else(|| {
                    RestError::bad_request(if soft_delete {
                        "Filters are mandatory for bulk delete operations. Please provide at least one filter to prevent accidental deletion of all records."
                    } else {
                        "Filters are mandatory for bulk destroy operations. Please provide at least one filter to prevent accidental deletion of all records."
                    })
                })?;

            if filter.as_object().is_none_or(Map::is_empty) {
                return Err(RestError::bad_request(if soft_delete {
                    "Filters are mandatory for bulk delete operations. Please provide at least one filter to prevent accidental deletion of all records."
                } else {
                    "Filters are mandatory for bulk destroy operations. Please provide at least one filter to prevent accidental deletion of all records."
                }));
            }

            let kind = if soft_delete {
                FilteredMutationKind::SoftDelete
            } else {
                FilteredMutationKind::Destroy
            };
            let results = run_mutation(
                &state.core_pool,
                runner_schema,
                object,
                kind,
                Some(filter),
                None,
                Some(&actor),
                false,
                vec![String::from("id")],
            )
            .await
            .map_err(rest_runner_error)?;
            let ids = results
                .into_iter()
                .filter_map(|record| record.get("id").cloned())
                .collect::<Vec<_>>();
            let key = format!("delete{}", pascal_case(object));

            Ok(Json(json!({ "data": { key: ids } })).into_response())
        }
        _ => Err(RestError::method_not_allowed()),
    }
}

#[allow(clippy::too_many_arguments)]
async fn id_operation(
    state: &AppState,
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    object_model: &crate::metadata::flat::FlatObjectMetadata,
    method: &Method,
    parameters: &HashMap<String, String>,
    body: Value,
    actor: ActorContext,
    object: &str,
    id: Uuid,
    picked_fields: Option<Vec<String>>,
    nested: &[NestedRelationSelection],
) -> Result<Response, RestError> {
    match *method {
        Method::GET => {
            let filter = Some(id_filter(id));
            let record = find_one(
                &state.core_pool,
                runner_schema,
                object,
                &FindOneArgs {
                    filter,
                    ..Default::default()
                },
                nested,
            )
            .await
            .map_err(rest_runner_error)?
            .ok_or_else(RestError::record_not_found)?;
            let mut record = record;

            shape_rest_record(
                runner_schema,
                object,
                &mut record,
                picked_fields.as_deref(),
                nested,
            );

            let key = camel_case(object);
            Ok(Json(json!({ "data": { key: record } })).into_response())
        }
        Method::PATCH | Method::PUT => {
            let data = body
                .get("data")
                .cloned()
                .ok_or_else(|| RestError::bad_request("updateOne requires data"))?;
            run_mutation_one(
                &state.core_pool,
                runner_schema,
                object,
                FilteredMutationKind::Update,
                Some(id_filter(id)),
                Some(data),
                Some(&actor),
                false,
                vec![String::from("id")],
            )
            .await
            .map_err(rest_runner_error)?;
            let mut records =
                records_by_ids(state, runner_schema, object, &[id], false, nested).await?;
            let mut record = records.remove(0);

            shape_rest_record(
                runner_schema,
                object,
                &mut record,
                picked_fields.as_deref(),
                nested,
            );

            let key = format!("update{}", pascal_case(object));
            Ok(Json(json!({ "data": { key: record } })).into_response())
        }
        Method::DELETE => {
            let soft_delete = parse_bool(parameter(parameters, "soft_delete"))?.unwrap_or(false);
            records_by_ids(state, runner_schema, object, &[id], true, &[])
                .await?
                .into_iter()
                .next()
                .ok_or_else(RestError::record_not_found)?;
            run_mutation_one(
                &state.core_pool,
                runner_schema,
                object,
                if soft_delete {
                    FilteredMutationKind::SoftDelete
                } else {
                    FilteredMutationKind::Destroy
                },
                Some(id_filter(id)),
                None,
                Some(&actor),
                true,
                vec![String::from("id")],
            )
            .await
            .map_err(rest_runner_error)?;
            let key = format!("delete{}", pascal_case(object));
            Ok(Json(json!({ "data": { key: { "id": id.to_string() } } })).into_response())
        }
        _ => {
            let _ = object_model;
            let _ = schema;
            Err(RestError::method_not_allowed())
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn restore_records(
    state: &AppState,
    runner_schema: &RunnerSchema,
    object: &str,
    id: Option<&str>,
    parameters: &HashMap<String, String>,
    body: &Value,
    actor: ActorContext,
    picked_fields: Option<&[String]>,
    nested: &[NestedRelationSelection],
) -> Result<Response, RestError> {
    if let Some(id) = id {
        let id = parse_path_uuid(id)?;
        run_mutation_one(
            &state.core_pool,
            runner_schema,
            object,
            FilteredMutationKind::Restore,
            Some(id_filter(id)),
            None,
            Some(&actor),
            true,
            vec![String::from("id")],
        )
        .await
        .map_err(rest_runner_error)?;
        let mut records =
            records_by_ids(state, runner_schema, object, &[id], false, nested).await?;
        let mut record = records.remove(0);

        shape_rest_record(runner_schema, object, &mut record, picked_fields, nested);

        let key = format!("restore{}", pascal_case(object));

        return Ok(Json(json!({ "data": { key: record } })).into_response());
    }

    let filter = body
        .get("filter")
        .cloned()
        .filter(|value| !value.is_null())
        .or_else(|| {
            serde_json::from_str::<Value>(parameter(parameters, "filter").unwrap_or("null"))
                .ok()
                .filter(|value| !value.is_null())
        })
        .ok_or_else(|| {
            RestError::bad_request("A non-empty filter is required for a bulk mutation")
        })?;

    if filter.as_object().is_none_or(Map::is_empty) {
        return Err(RestError::bad_request(
            "A non-empty filter is required for a bulk mutation",
        ));
    }

    let results = run_mutation(
        &state.core_pool,
        runner_schema,
        object,
        FilteredMutationKind::Restore,
        Some(filter),
        None,
        Some(&actor),
        true,
        vec![String::from("id")],
    )
    .await
    .map_err(rest_runner_error)?;
    let ids = results
        .into_iter()
        .filter_map(|record| record.get("id").and_then(Value::as_str).map(str::to_string))
        .collect::<Vec<_>>();
    let parsed_ids = ids
        .iter()
        .filter_map(|id| Uuid::parse_str(id).ok())
        .collect::<Vec<_>>();
    let mut records = records_by_ids(state, runner_schema, object, &parsed_ids, false, nested)
        .await
        .unwrap_or_default();

    shape_rest_records(runner_schema, object, &mut records, picked_fields, nested);

    let plural = plural_of(runner_schema, object);
    let key = format!("restore{}", pascal_case(&plural));

    Ok(Json(json!({ "data": { key: records } })).into_response())
}

fn parse_merge_args(body: &Value) -> Result<MergeManyArgs, RestError> {
    let ids = body
        .get("ids")
        .and_then(Value::as_array)
        .ok_or_else(|| RestError::bad_request("ids is required"))?
        .iter()
        .map(|value| {
            value
                .as_str()
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or_else(|| RestError::bad_request("ids must contain UUIDs"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let conflict_priority_index = body
        .get("conflictPriorityIndex")
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or_else(|| RestError::bad_request("conflictPriorityIndex is required"))?;
    let dry_run = match body.get("dryRun") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => {
            return Err(RestError::bad_request("dryRun must be a boolean"));
        }
    };
    Ok(MergeManyArgs {
        ids,
        conflict_priority_index,
        dry_run,
    })
}

fn plural_of(runner_schema: &RunnerSchema, object: &str) -> String {
    runner_schema
        .object(object)
        .ok()
        .map(|model| model.object.name_plural.clone())
        .unwrap_or_else(|| object.to_string())
}

fn parse_path_uuid(raw: &str) -> Result<Uuid, RestError> {
    let invalid = || RestError::bad_request(format!("'{raw}' is not a valid UUID"));

    if !is_valid_uuid(raw) {
        return Err(invalid());
    }

    Uuid::parse_str(raw).map_err(|_| invalid())
}

fn is_valid_uuid(raw: &str) -> bool {
    let [head, second, version, variant, tail] = raw.split('-').collect::<Vec<_>>()[..] else {
        return false;
    };

    is_hex_group(head, 8)
        && is_hex_group(second, 4)
        && is_hex_group(version, 4)
        && is_hex_group(variant, 4)
        && is_hex_group(tail, 12)
        && matches!(version.as_bytes().first(), Some(b'1'..=b'5'))
        && matches!(
            variant.as_bytes().first(),
            Some(b'8') | Some(b'9') | Some(b'a') | Some(b'b') | Some(b'A') | Some(b'B')
        )
}

fn is_hex_group(value: &str, width: usize) -> bool {
    value.len() == width && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn validate_core_path(method: &Method, path: &[&str]) -> Result<(), RestError> {
    let restoring = *method == Method::PATCH && path.last().copied() == Some("restore");
    let segments = if restoring { 3 } else { 2 };

    if path.is_empty() || path.len() > segments {
        return Err(RestError::bad_request(format!(
            "Query path '/rest/{}' invalid. Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies",
            path.join("/")
        )));
    }

    if batch_prefix(path) {
        return Ok(());
    }

    let Some(candidate) = path.get(1).copied() else {
        return Ok(());
    };

    if matches!(candidate, "duplicates" | "groupBy" | "merge") || (restoring && path.len() == 2) {
        return Ok(());
    }

    if !is_valid_uuid(candidate) {
        return Err(RestError::bad_request(format!(
            "'{candidate}' is not a valid UUID"
        )));
    }

    Ok(())
}

fn parameter<'a>(parameters: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    parameters.get(name).map(String::as_str)
}

fn coerce_filter(
    raw: Option<&str>,
    object_model: &crate::metadata::flat::FlatObjectMetadata,
) -> Result<Option<Value>, RestError> {
    let mut filter = parse_filter(raw)?;

    if let Some(filter) = filter.as_mut() {
        coerce_filter_values(filter);
    }

    let _ = object_model;
    Ok(filter)
}

fn optional_cursor(raw: Option<&str>) -> Result<Option<String>, RestError> {
    let Some(raw) = raw else {
        return Ok(None);
    };

    decode_cursor(raw)
        .map(|_| Some(raw.to_string()))
        .map_err(|error| RestError::invalid_cursor(error.message()))
}

fn parse_group_definitions(
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    object: &str,
    raw: Option<&str>,
) -> Result<Vec<GroupByDefinition>, RestError> {
    let definitions = super::rest_parser::parse_group_by(raw)?;
    super::graphql::parse_group_by_definitions(
        schema,
        runner_schema,
        object,
        &Value::Array(definitions),
    )
    .map_err(|error| RestError::invalid_group_by(error.message))
}

#[derive(Debug)]
struct RestGroupByRequest {
    definitions: Vec<GroupByDefinition>,
    aggregates: Vec<Aggregate>,
    order_by: Vec<GroupByOrder>,
    limit: Option<usize>,
    timezone: Option<String>,
    include_records: bool,
    record_order_by: Option<Value>,
    offset_for_records: usize,
    records_per_group: usize,
}

fn rest_group_by_request(
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    object: &str,
    parameters: &HashMap<String, String>,
) -> Result<RestGroupByRequest, RestError> {
    if parameter(parameters, "viewId").is_some_and(|value| !value.trim().is_empty()) {
        return Err(RestError::bad_request(
            "viewId based GroupBy filters are not supported by this endpoint",
        ));
    }

    let group_by = parameter(parameters, "group_by")
        .filter(|raw| !raw.trim().is_empty())
        .ok_or_else(|| {
            RestError::invalid_group_by("group_by is mandatory for the groupBy endpoint")
        })?;
    let definitions = parse_group_definitions(schema, runner_schema, object, Some(group_by))?;

    let mut aggregates = vec![Aggregate::total_count()];

    for name in parse_aggregates(parameter(parameters, "aggregate"))? {
        if let Some(parsed) = aggregate_from_name(name)? {
            aggregates.push(parsed);
        }
    }

    let mut candidates = super::graphql::group_by_aggregate_candidates(schema, object);
    candidates.push(Aggregate::total_count());
    let order_by = super::graphql::parse_group_by_order(
        parse_group_order_by(parameter(parameters, "order_by"))?.as_ref(),
        &definitions,
        &candidates,
        &mut aggregates,
    )
    .map_err(|error| RestError::invalid_order_by(error.message))?;

    Ok(RestGroupByRequest {
        definitions,
        aggregates,
        order_by,
        limit: parse_limit(parameter(parameters, "limit"))?
            .filter(|limit| *limit > 0)
            .map(|limit| limit.min(crate::query::runner::QUERY_MAX_RECORDS)),
        timezone: parameter(parameters, "timeZone").map(str::to_string),
        include_records: parse_bool(parameter(parameters, "include_records_sample"))?
            .unwrap_or(false),
        record_order_by: rest_order_by_parameter(parameters, "order_by_for_records")?,
        offset_for_records: parse_limit(parameter(parameters, "offset_for_records"))?
            .unwrap_or_default(),
        records_per_group: DEFAULT_RECORDS_PER_GROUP_LIMIT,
    })
}

fn rest_order_by_parameter(
    parameters: &HashMap<String, String>,
    name: &str,
) -> Result<Option<Value>, RestError> {
    match parameter(parameters, name).filter(|raw| !raw.trim().is_empty()) {
        None => Ok(None),
        Some(raw) => serde_json::from_str(raw)
            .map(Some)
            .map_err(|_| RestError::invalid_order_by(format!("The {name} query param is invalid"))),
    }
}

async fn rest_group_by_output(
    state: &AppState,
    runner_schema: &RunnerSchema,
    object: &str,
    with_deleted: bool,
    request: &RestGroupByRequest,
    groups: Vec<crate::query::runner::GroupByRow>,
) -> Result<Value, RestError> {
    let pages = if request.include_records {
        groups
            .iter()
            .map(|group| {
                group
                    .record_ids
                    .iter()
                    .copied()
                    .take(request.records_per_group)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let page_ids = pages.iter().flatten().copied().collect::<Vec<Uuid>>();
    let mut records_by_id = HashMap::new();

    for chunk in page_ids.chunks(crate::query::runner::QUERY_MAX_RECORDS) {
        let mut records =
            records_by_ids(state, runner_schema, object, chunk, with_deleted, &[]).await?;
        shape_rest_records(runner_schema, object, &mut records, None, &[]);

        for record in records {
            if let Some(id) = record.get("id").and_then(Value::as_str) {
                records_by_id.insert(id.to_string(), record);
            }
        }
    }

    let output = groups
        .into_iter()
        .enumerate()
        .map(|(index, row)| {
            let mut record = Map::new();
            record.insert(String::from("groupByDimensionValues"), row.group_key);

            for (name, value) in row.values {
                record.insert(name, value);
            }

            if request.include_records {
                let records = pages[index]
                    .iter()
                    .filter_map(|id| records_by_id.get(&id.to_string()).cloned())
                    .collect::<Vec<_>>();
                record.insert(String::from("records"), Value::Array(records));
            }

            Value::Object(record)
        })
        .collect::<Vec<_>>();

    Ok(Value::Array(output))
}

fn aggregate_from_name(name: Value) -> Result<Option<Aggregate>, RestError> {
    let Some(name) = name.as_str() else {
        return Err(RestError::invalid_aggregates(
            "The aggregate query param is invalid",
        ));
    };

    if name == "totalCount" {
        return Ok(Some(Aggregate::total_count()));
    }

    let (prefix, operation) = [
        ("countUniqueValues", AggregateOperation::CountUniqueValues),
        ("percentageNotEmpty", AggregateOperation::PercentageNotEmpty),
        ("percentageEmpty", AggregateOperation::PercentageEmpty),
        ("countNotEmpty", AggregateOperation::CountNotEmpty),
        ("countEmpty", AggregateOperation::CountEmpty),
        ("countTrue", AggregateOperation::CountTrue),
        ("countFalse", AggregateOperation::CountFalse),
        ("min", AggregateOperation::Min),
        ("max", AggregateOperation::Max),
        ("avg", AggregateOperation::Average),
        ("sum", AggregateOperation::Sum),
    ]
    .into_iter()
    .find(|(prefix, _)| name.starts_with(prefix))
    .ok_or_else(|| RestError::invalid_aggregates("The aggregate query param is invalid"))?;
    let raw_field = &name[prefix.len()..];
    let (raw_field, sub_field_name) = raw_field
        .strip_suffix("AmountMicros")
        .map(|field| (field, Some(String::from("amountMicros"))))
        .unwrap_or((raw_field, None));
    let mut field = String::with_capacity(raw_field.len());

    for (index, character) in raw_field.chars().enumerate() {
        if index == 0 {
            field.extend(character.to_lowercase());
        } else {
            field.push(character);
        }
    }

    if field.is_empty() {
        return Err(RestError::invalid_aggregates(
            "The aggregate query param is invalid",
        ));
    }

    Ok(Some(Aggregate {
        operation,
        field_name: Some(field),
        sub_field_name,
    }))
}

fn id_filter(id: Uuid) -> Value {
    json!({ "id": { "eq": id.to_string() } })
}

fn validate_order_by(
    schema: &WorkspaceSchema,
    object: &str,
    order_by: Option<&Value>,
) -> Result<(), RestError> {
    let Some(entries) = order_by.and_then(Value::as_array) else {
        return Ok(());
    };

    for entry in entries {
        validate_order_by_value(schema, object, entry, None)?;
    }

    Ok(())
}

fn validate_order_by_value(
    schema: &WorkspaceSchema,
    object: &str,
    value: &Value,
    parent_composite: Option<FieldMetadataType>,
) -> Result<(), RestError> {
    let Some(entries) = value.as_object() else {
        return Ok(());
    };

    for (key, nested) in entries {
        if matches!(
            nested.as_str(),
            Some("AscNullsFirst")
                | Some("AscNullsLast")
                | Some("DescNullsFirst")
                | Some("DescNullsLast")
        ) {
            let known = match parent_composite {
                Some(composite) => {
                    crate::workspace_migrations::column_defs::composite_types::composite_properties(
                        crate::workspace_migrations::runner::ddl_field_type(composite),
                    )
                    .iter()
                    .any(|property| property.name == key)
                }
                None => schema.fields(object).iter().any(|field| field.name == *key),
            };

            if !known {
                return Err(RestError::invalid_order_by(format!(
                    "Field \"{key}\" does not exist or is not sortable"
                )));
            }

            continue;
        }

        let Some(field) = schema
            .fields(object)
            .iter()
            .find(|field| field.name == *key)
        else {
            return Err(RestError::invalid_order_by(format!(
                "Field \"{key}\" does not exist or is not sortable"
            )));
        };

        if !matches!(
            field.field_type,
            FieldMetadataType::FullName
                | FieldMetadataType::Links
                | FieldMetadataType::Emails
                | FieldMetadataType::Phones
                | FieldMetadataType::Address
                | FieldMetadataType::Currency
                | FieldMetadataType::Actor
        ) {
            return Err(RestError::invalid_order_by(format!(
                "Field \"{key}\" does not exist or is not sortable"
            )));
        }

        validate_order_by_value(schema, object, nested, Some(field.field_type))?;
    }

    Ok(())
}

fn nested_from_names(
    runner_schema: &RunnerSchema,
    object: &str,
    relations: &[String],
) -> Vec<NestedRelationSelection> {
    relations
        .iter()
        .map(|relation| NestedRelationSelection {
            relation_field_name: relation.clone(),
            selected_field_names: Vec::new(),
            first: None,
        })
        .collect::<Vec<_>>()
        .into_iter()
        .filter(|relation| {
            runner_schema
                .object(object)
                .map(|model| {
                    model
                        .shape
                        .relation(&relation.relation_field_name)
                        .is_some()
                })
                .unwrap_or(false)
        })
        .collect()
}

fn normalize_relation_keys(
    runner_schema: &RunnerSchema,
    object: &str,
    record: &mut Value,
    expanded: &[NestedRelationSelection],
) {
    let Ok(model) = runner_schema.object(object) else {
        return;
    };
    let Some(record) = record.as_object_mut() else {
        return;
    };
    let mut relations = model
        .shape
        .relation_shape_by_field_name
        .iter()
        .map(|(name, relation)| {
            let target_object = relation
                .target_object_metadata_id
                .as_ref()
                .and_then(|id| runner_schema.object_by_id(id).ok())
                .map(|target| target.object.name_singular.clone());

            (
                name.clone(),
                relation.join_column_name.clone(),
                target_object,
                expanded
                    .iter()
                    .any(|nested| nested.relation_field_name == *name),
            )
        })
        .collect::<Vec<_>>();

    relations.sort_by(|left, right| left.0.cmp(&right.0));

    for (field_name, join_column, target_object, was_expanded) in relations {
        if let (Some(target_object), Some(value)) =
            (target_object.as_deref(), record.get_mut(&field_name))
        {
            match value {
                Value::Object(_) => {
                    normalize_relation_keys(runner_schema, target_object, value, &[]);
                }
                Value::Array(items) => {
                    for item in items {
                        normalize_relation_keys(runner_schema, target_object, item, &[]);
                    }
                }
                _ => {}
            }
        }

        let Some(join_column) = join_column else {
            continue;
        };
        let Some(value) = record.remove(&field_name) else {
            continue;
        };

        match &value {
            Value::Object(_) => {
                let target_id = value.get("id").cloned().unwrap_or(Value::Null);
                record.insert(join_column, target_id);
                record.insert(field_name, value);
            }
            Value::Array(_) => {
                record.insert(field_name, value);
            }
            Value::Null if was_expanded => {
                record.insert(join_column, Value::Null);
                record.insert(field_name, Value::Null);
            }
            scalar => {
                record.insert(join_column, scalar.clone());
            }
        }
    }
}

fn shape_rest_record(
    runner_schema: &RunnerSchema,
    object: &str,
    record: &mut Value,
    picked_fields: Option<&[String]>,
    expanded: &[NestedRelationSelection],
) {
    normalize_relation_keys(runner_schema, object, record, expanded);

    if let Some(record) = record.as_object_mut() {
        pick_fields(record, picked_fields);
    }
}

fn shape_rest_records(
    runner_schema: &RunnerSchema,
    object: &str,
    records: &mut [Value],
    picked_fields: Option<&[String]>,
    expanded: &[NestedRelationSelection],
) {
    for record in records {
        shape_rest_record(runner_schema, object, record, picked_fields, expanded);
    }
}

async fn records_by_ids(
    state: &AppState,
    runner_schema: &RunnerSchema,
    object: &str,
    ids: &[Uuid],
    with_deleted: bool,
    nested: &[NestedRelationSelection],
) -> Result<Vec<Value>, RestError> {
    let filters = ids.iter().map(|id| id_filter(*id)).collect::<Vec<_>>();
    let mut records = find_many(
        &state.core_pool,
        runner_schema,
        object,
        &FindManyArgs {
            filter: Some(json!({ "or": filters })),
            with_deleted,
            ..Default::default()
        },
        false,
        nested,
    )
    .await
    .map_err(rest_runner_error)?
    .records;

    records.sort_by_key(|record| {
        ids.iter()
            .position(|id| {
                record.get("id").and_then(Value::as_str) == Some(id.to_string().as_str())
            })
            .unwrap_or(usize::MAX)
    });

    Ok(records)
}

fn format_mutation_array(key: &str, records: Vec<Value>) -> Value {
    json!({ "data": { key: records } })
}

fn batch_prefix(path: &[&str]) -> bool {
    path.first().copied() == Some("batch") && path.len() > 1
}

fn core_segments<'a>(path: &'a [&'a str]) -> &'a [&'a str] {
    if batch_prefix(path) {
        &path[1..]
    } else {
        path
    }
}

fn rest_target<'a>(
    schema: &'a WorkspaceSchema,
    method: &Method,
    path: &[&str],
) -> Result<&'a crate::metadata::flat::FlatObjectMetadata, RestError> {
    validate_core_path(method, path)?;

    rest_object(
        schema,
        core_segments(path).first().copied().unwrap_or_default(),
    )
}

fn rest_object<'a>(
    schema: &'a WorkspaceSchema,
    path_name: &str,
) -> Result<&'a crate::metadata::flat::FlatObjectMetadata, RestError> {
    schema
        .objects()
        .iter()
        .find(|object| object.name_plural == path_name || object.name_singular == path_name)
        .ok_or_else(|| RestError::unknown_object(path_name))
}

fn rest_permission_error(error: PermissionError) -> RestError {
    let status =
        StatusCode::from_u16(error.code.rest_status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    RestError::new(status, "Error", error.code.as_str(), error.message).with_response_code()
}

fn rest_runner_error(error: crate::query::runner::RunnerError) -> RestError {
    if matches!(
        error.code(),
        "VALIDATION_RULE_VIOLATION" | "VALIDATION_RULE_EVALUATION_FAILED"
    ) {
        let violations = error
            .extensions()
            .and_then(|extensions| extensions.get("validationRuleViolations"))
            .cloned()
            .unwrap_or_else(|| Value::Array(Vec::new()));
        let evaluation_failed = error.code() == "VALIDATION_RULE_EVALUATION_FAILED";
        return RestError::new(
            if evaluation_failed {
                StatusCode::INTERNAL_SERVER_ERROR
            } else {
                StatusCode::BAD_REQUEST
            },
            if evaluation_failed {
                "InternalServerErrorException"
            } else {
                "BadRequestException"
            },
            error.code(),
            error.message(),
        )
        .with_validation_rule_violations(violations);
    }

    match error.code() {
        "RECORD_NOT_FOUND" => RestError::record_not_found(),
        "PERMISSION_DENIED" | "RECORD_NOT_EDITABLE" => RestError::new(
            StatusCode::FORBIDDEN,
            "Error",
            error.code(),
            error.message(),
        )
        .with_response_code(),
        "INVALID_AUTH_CONTEXT" => RestError::new(
            StatusCode::UNAUTHORIZED,
            "UnauthorizedException",
            "INVALID_AUTH_CONTEXT",
            error.message(),
        ),
        "UNKNOWN_OBJECT" => RestError::unknown_object(error.message()),
        "RECORD_DOES_NOT_SATISFY_RLS" => RestError::new(
            StatusCode::BAD_REQUEST,
            "Error",
            "RLS_VALIDATION_FAILED",
            error.message(),
        )
        .with_response_code(),
        code if matches!(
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
                | "UNKNOWN_COLUMN"
                | "UNKNOWN_RELATION"
                | "UNKNOWN_SUB_FIELD"
                | "INVALID_DIRECTION"
        ) =>
        {
            RestError::bad_request(error.message()).with_code(code_static(code))
        }
        _ => RestError::internal(error.message()),
    }
}

fn code_static(code: &str) -> &'static str {
    match code {
        "ARGS_CONFLICT" => "ARGS_CONFLICT",
        "INVALID_ARGS_FIRST" => "INVALID_ARGS_FIRST",
        "INVALID_ARGS_LAST" => "INVALID_ARGS_LAST",
        "INVALID_QUERY_INPUT" => "INVALID_QUERY_INPUT",
        "INVALID_ARGS_DATA" => "INVALID_ARGS_DATA",
        "INVALID_ARGS_FILTER" => "INVALID_ARGS_FILTER",
        "UPSERT_MULTIPLE_MATCHING_RECORDS_CONFLICT" => "UPSERT_MULTIPLE_MATCHING_RECORDS_CONFLICT",
        "INVALID_CURSOR" => "INVALID_CURSOR",
        "TOO_MANY_RECORDS_TO_UPDATE" => "TOO_MANY_RECORDS_TO_UPDATE",
        "BAD_REQUEST" => "BAD_REQUEST",
        "TOO_COMPLEX_QUERY" => "TOO_COMPLEX_QUERY",
        "MISSING_TIMEZONE_FOR_DATE_GROUP_BY" => "MISSING_TIMEZONE_FOR_DATE_GROUP_BY",
        "INVALID_TIMEZONE" => "INVALID_TIMEZONE",
        "UNKNOWN_COLUMN" => "UNKNOWN_COLUMN",
        "UNKNOWN_RELATION" => "UNKNOWN_RELATION",
        "UNKNOWN_SUB_FIELD" => "UNKNOWN_SUB_FIELD",
        "INVALID_DIRECTION" => "INVALID_DIRECTION",
        _ => "BAD_REQUEST",
    }
}

fn relation_target_is_excluded(
    runner_schema: &RunnerSchema,
    object: &str,
    field_name: &str,
) -> bool {
    runner_schema
        .relation(object, field_name)
        .map(|(_, _, target)| {
            target.object.universal_identifier == EXCLUDED_RELATION_TARGET_UNIVERSAL_IDENTIFIER
        })
        .unwrap_or(false)
}

fn resolve_rest_fields(
    schema: &WorkspaceSchema,
    runner_schema: &RunnerSchema,
    object: &str,
    fields: Option<&[String]>,
    depth: usize,
) -> Result<(Option<Vec<String>>, Vec<String>), RestError> {
    let Some(fields) = fields else {
        if depth == 0 {
            return Ok((None, Vec::new()));
        }

        let relations = schema
            .fields(object)
            .iter()
            .filter(|field| {
                matches!(
                    field.field_type,
                    FieldMetadataType::Relation | FieldMetadataType::MorphRelation
                )
            })
            .filter(|field| !relation_target_is_excluded(runner_schema, object, &field.name))
            .map(|field| field.name.clone())
            .collect::<Vec<_>>();

        return Ok((None, relations));
    };

    let metadata = schema.fields(object);
    let model = runner_schema.object(object).map_err(rest_runner_error)?;
    let mut invalid = Vec::new();
    let mut to_many_without_depth = Vec::new();
    let mut keys = Vec::new();
    let mut relations = Vec::new();

    for name in fields {
        let Some(field) = metadata.iter().find(|field| &field.name == name) else {
            invalid.push(name.clone());
            continue;
        };
        if runner_schema.is_field_unreadable(model.object.id, field.id) {
            invalid.push(name.clone());
            continue;
        }

        if matches!(
            field.field_type,
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation
        ) {
            let relation = model.shape.relation(name);
            let is_to_many =
                relation.is_none_or(|relation| relation.relation_type != RelationType::ManyToOne);

            if is_to_many && depth == 0 {
                to_many_without_depth.push(name.clone());
                continue;
            }

            if let Some(join_column) =
                relation.and_then(|relation| relation.join_column_name.clone())
            {
                keys.push(join_column);
            }

            if depth >= 1 && !relation_target_is_excluded(runner_schema, object, name) {
                keys.push(name.clone());
                relations.push(name.clone());
            }

            continue;
        }

        keys.push(name.clone());
    }

    if !invalid.is_empty() {
        return Err(RestError::invalid_fields(format!(
            "'fields' parameter invalid. Unknown or unreadable fields on '{}': {}",
            object,
            invalid.join(", ")
        )));
    }

    if !to_many_without_depth.is_empty() {
        return Err(RestError::invalid_fields(format!(
            "'fields' parameter invalid. One-to-many relation fields on '{}' require a positive depth: {}",
            object,
            to_many_without_depth.join(", ")
        )));
    }

    Ok((Some(keys), relations))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::error::AuthError;
    use crate::metadata::flat::FlatEntityMaps;
    use crate::metadata::flat::FlatFieldMetadata;
    use crate::metadata::flat::FlatIndexMetadata;
    use crate::metadata::flat::FlatObjectMetadata;
    use crate::metadata::names::TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER;

    #[tokio::test]
    async fn a_malformed_body_answers_the_reference_error_shape() {
        let response = malformed_json_response(
            b"not-json",
            &serde_json::from_slice::<Value>(b"not-json").unwrap_err(),
        );
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("error response body");
        let payload: Value = serde_json::from_slice(&bytes).expect("error response json");
        assert_eq!(
            payload,
            json!({
                "message": "Unexpected token 'n', \"not-json\" is not valid JSON",
                "error": "Bad Request",
                "statusCode": 400,
            })
        );
    }

    #[tokio::test]
    async fn the_body_is_parsed_before_the_credential_is_checked() {
        let error = serde_json::from_slice::<Value>(b"not-json").unwrap_err();
        let response = malformed_json_response(b"not-json", &error);
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("error response body");
        let payload: Value = serde_json::from_slice(&bytes).expect("error response json");
        assert_eq!(payload["statusCode"], 400);
        assert!(payload["message"]
            .as_str()
            .unwrap_or_default()
            .contains("not-json"));
    }

    fn fixture_uuid(value: u128) -> Uuid {
        Uuid::from_u128(value)
    }

    fn fixture_object(
        value: u128,
        singular: &str,
        plural: &str,
        field_values: &[u128],
    ) -> FlatObjectMetadata {
        FlatObjectMetadata {
            id: fixture_uuid(value),
            universal_identifier: format!("{singular}-object"),
            name_singular: singular.to_string(),
            name_plural: plural.to_string(),
            label_singular: pascal_case(singular),
            label_plural: pascal_case(plural),
            application_universal_identifier: TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER
                .to_string(),
            field_ids: field_values
                .iter()
                .map(|value| fixture_uuid(*value).to_string())
                .collect(),
            ..Default::default()
        }
    }

    fn fixture_field(
        owner: u128,
        value: u128,
        field_type: FieldMetadataType,
        name: &str,
        relation_type: Option<&str>,
        target: Option<u128>,
    ) -> FlatFieldMetadata {
        FlatFieldMetadata {
            id: fixture_uuid(value),
            universal_identifier: format!("{name}-field"),
            object_metadata_id: fixture_uuid(owner),
            object_metadata_universal_identifier: format!("{name}-object"),
            field_type,
            name: name.to_string(),
            label: name.to_string(),
            settings: relation_type.map(|kind| json!({ "relationType": kind })),
            relation_target_object_metadata_id: target.map(fixture_uuid),
            ..Default::default()
        }
    }

    fn many_to_one(owner: u128, value: u128, name: &str, target: u128) -> FlatFieldMetadata {
        fixture_field(
            owner,
            value,
            FieldMetadataType::Relation,
            name,
            Some("MANY_TO_ONE"),
            Some(target),
        )
    }

    fn one_to_many(owner: u128, value: u128, name: &str, target: u128) -> FlatFieldMetadata {
        fixture_field(
            owner,
            value,
            FieldMetadataType::Relation,
            name,
            Some("ONE_TO_MANY"),
            Some(target),
        )
    }

    fn scalar(
        owner: u128,
        value: u128,
        field_type: FieldMetadataType,
        name: &str,
    ) -> FlatFieldMetadata {
        fixture_field(owner, value, field_type, name, None, None)
    }

    fn relation_fixture_schema() -> RunnerSchema {
        let objects = [
            fixture_object(0, "person", "people", &[10, 11, 12, 13]),
            fixture_object(1, "company", "companies", &[20, 21, 22]),
            fixture_object(2, "pet", "pets", &[30, 31]),
            fixture_object(3, "workspaceMember", "workspaceMembers", &[40, 41]),
        ];
        let fields = [
            scalar(0, 10, FieldMetadataType::Uuid, "id"),
            scalar(0, 11, FieldMetadataType::FullName, "name"),
            many_to_one(0, 12, "company", 1),
            one_to_many(0, 13, "tasks", 2),
            scalar(1, 20, FieldMetadataType::Uuid, "id"),
            scalar(1, 21, FieldMetadataType::Text, "name"),
            many_to_one(1, 22, "accountOwner", 3),
            scalar(2, 30, FieldMetadataType::Uuid, "id"),
            many_to_one(2, 31, "company", 1),
            scalar(3, 40, FieldMetadataType::Uuid, "id"),
            scalar(3, 41, FieldMetadataType::FullName, "name"),
        ];
        let mut field_maps: FlatEntityMaps<FlatFieldMetadata> = FlatEntityMaps::default();

        for field in fields {
            let (id, universal_identifier) =
                (field.id.to_string(), field.universal_identifier.clone());
            field_maps.add(id, field, universal_identifier, "application-id");
        }

        let index_maps: FlatEntityMaps<FlatIndexMetadata> = FlatEntityMaps::default();

        RunnerSchema::build(&Uuid::nil(), &objects, &field_maps, &index_maps)
            .expect("build relation fixture schema")
    }

    fn expanded_company() -> Vec<NestedRelationSelection> {
        vec![NestedRelationSelection {
            relation_field_name: String::from("company"),
            selected_field_names: Vec::new(),
            first: None,
        }]
    }

    fn shaped(record: &str) -> Value {
        shaped_with(record, &[])
    }

    fn shaped_with(record: &str, expanded: &[NestedRelationSelection]) -> Value {
        let schema = relation_fixture_schema();
        let mut record = serde_json::from_str::<Value>(record).expect("record json");
        normalize_relation_keys(&schema, "person", &mut record, expanded);

        record
    }

    #[test]
    fn an_unset_many_to_one_relation_is_returned_under_its_join_key() {
        let record = shaped(r#"{"id": "p1", "company": null}"#);
        let object = record.as_object().expect("record object");

        assert_eq!(object.get("companyId"), Some(&Value::Null));
        assert!(!object.contains_key("company"));
    }

    #[test]
    fn a_populated_many_to_one_relation_is_returned_under_its_join_key() {
        let record = shaped(r#"{"id": "p1", "company": "c1"}"#);
        let object = record.as_object().expect("record object");

        assert_eq!(object.get("companyId"), Some(&json!("c1")));
        assert!(!object.contains_key("company"));
    }

    #[test]
    fn an_expanded_relation_carries_the_object_and_its_join_key() {
        let record = shaped_with(
            r#"{"id": "p1", "company": {"id": "c1", "name": "Acme", "accountOwner": null}}"#,
            &expanded_company(),
        );
        let object = record.as_object().expect("record object");
        let company = object.get("company").and_then(Value::as_object);

        assert_eq!(object.get("companyId"), Some(&json!("c1")));
        assert_eq!(
            company.map(|company| company.keys().cloned().collect::<Vec<_>>()),
            Some(vec![
                String::from("id"),
                String::from("name"),
                String::from("accountOwnerId"),
            ])
        );
        assert_eq!(
            company.and_then(|company| company.get("accountOwnerId").cloned()),
            Some(Value::Null)
        );
    }

    #[test]
    fn a_to_many_relation_stays_under_its_field_name_and_normalizes_its_members() {
        let record = shaped(r#"{"id": "p1", "tasks": [{"id": "t1", "company": "c1"}]}"#);
        let object = record.as_object().expect("record object");

        assert!(!object.contains_key("tasksId"));
        assert_eq!(
            object.get("tasks"),
            Some(&json!([{ "id": "t1", "companyId": "c1" }]))
        );
    }

    #[test]
    fn an_expanded_unset_relation_keeps_the_name_and_adds_the_join_key() {
        let record = shaped_with(r#"{"id": "p1", "company": null}"#, &expanded_company());
        let object = record.as_object().expect("record object");

        assert_eq!(object.get("companyId"), Some(&Value::Null));
        assert_eq!(object.get("company"), Some(&Value::Null));
    }

    #[test]
    fn an_unknown_object_leaves_the_record_untouched() {
        let schema = relation_fixture_schema();
        let mut record = json!({ "id": "p1", "company": null });
        normalize_relation_keys(&schema, "nope", &mut record, &[]);

        assert_eq!(record, json!({ "id": "p1", "company": null }));
    }

    #[test]
    fn shaping_picks_the_join_key_after_renaming() {
        let schema = relation_fixture_schema();
        let mut record = json!({ "id": "p1", "name": null, "company": "c1" });
        shape_rest_record(
            &schema,
            "person",
            &mut record,
            Some(&[
                "id".to_string(),
                "name".to_string(),
                "companyId".to_string(),
            ]),
            &[],
        );

        assert_eq!(
            record,
            json!({ "id": "p1", "name": null, "companyId": "c1" })
        );
    }

    async fn response_json(error: RestError) -> Value {
        let response = error.response();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("error response body");
        assert_eq!(status, error.status);
        serde_json::from_slice(&bytes).expect("error response json")
    }

    #[tokio::test]
    async fn an_unknown_object_path_is_a_bad_request() {
        let body = response_json(RestError::unknown_object("nope")).await;

        assert_eq!(body["statusCode"], 400);
        assert_eq!(body["error"], "BadRequestException");
        assert_eq!(
            body["messages"][0],
            "object 'nope' not found. eg: companies"
        );
    }

    const SPEC_V4: &str = "20202020-ef5a-4822-9e08-cf6e4a4dcd6b";
    const V1_WRONG_VARIANT: &str = "11111111-1111-1111-1111-111111111111";
    const V1_RFC4122_VARIANT: &str = "20202020-ef5a-1822-9e08-cf6e4a4dcd6b";
    const SPEC_V4_RECORD: &str = "companies/20202020-ef5a-4822-9e08-cf6e4a4dcd6b";
    const SPEC_V4_RESTORE: &str = "companies/20202020-ef5a-4822-9e08-cf6e4a4dcd6b/restore";
    const SPEC_V4_TOTO_RESTORE: &str =
        "companies/20202020-ef5a-4822-9e08-cf6e4a4dcd6b/toto/restore";
    const NOPE_V4_RECORD: &str = "nope/20202020-ef5a-4822-9e08-cf6e4a4dcd6b";
    const V1_RESTORE: &str = "companies/20202020-ef5a-1822-9e08-cf6e4a4dcd6b/restore";
    const V1_RFC_PATH: &str = "companies/20202020-ef5a-1822-9e08-cf6e4a4dcd6b";

    fn segments(path: &str) -> Vec<&str> {
        path.split('/').filter(|part| !part.is_empty()).collect()
    }

    fn arity_message(path: &str) -> String {
        format!(
            "Query path '/rest/{path}' invalid. Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies"
        )
    }

    #[test]
    fn the_trailing_segment_is_validated_before_the_object_name() {
        let cases = [
            (
                Method::GET,
                "ai/generate-text",
                "'generate-text' is not a valid UUID",
            ),
            (Method::GET, "open-api/nope", "'nope' is not a valid UUID"),
            (Method::GET, "people/nope", "'nope' is not a valid UUID"),
            (Method::POST, "open-api/core", "'core' is not a valid UUID"),
            (Method::PUT, "open-api/core", "'core' is not a valid UUID"),
            (
                Method::DELETE,
                "open-api/core",
                "'core' is not a valid UUID",
            ),
            (
                Method::GET,
                "nope/11111111-1111-1111-1111-111111111111",
                "'11111111-1111-1111-1111-111111111111' is not a valid UUID",
            ),
        ];

        for (method, path, message) in cases {
            let error = validate_core_path(&method, &segments(path))
                .expect_err("a non-UUID trailing segment is rejected ahead of the object name");

            assert_eq!(error.status, StatusCode::BAD_REQUEST, "{method} {path}");
            assert_eq!(error.messages, vec![message.to_string()], "{method} {path}");
        }
    }

    #[tokio::test]
    async fn the_invalid_identifier_answers_the_reference_body() {
        let error = validate_core_path(&Method::GET, &segments("ai/generate-text"))
            .expect_err("generate-text is not a record identifier");
        let body = serde_json::to_string(&response_json(error).await).expect("compact error json");

        assert_eq!(
            body,
            r#"{"statusCode":400,"error":"BadRequestException","messages":["'generate-text' is not a valid UUID"]}"#
        );
        assert_eq!(body.len(), 99);
    }

    #[test]
    fn a_path_deeper_than_the_record_shape_answers_the_arity_message() {
        let cases = [
            (Method::GET, "nope/deep/path"),
            (Method::POST, "nope/deep/path"),
            (Method::GET, SPEC_V4_RESTORE),
            (Method::POST, SPEC_V4_RESTORE),
            (Method::PUT, SPEC_V4_RESTORE),
            (Method::DELETE, SPEC_V4_RESTORE),
            (Method::PATCH, SPEC_V4_TOTO_RESTORE),
        ];

        for (method, path) in cases {
            let error = validate_core_path(&method, &segments(&path))
                .expect_err("an over-long path is rejected before any segment is read");

            assert_eq!(error.status, StatusCode::BAD_REQUEST, "{method} {path}");
            assert_eq!(
                error.messages,
                vec![arity_message(&path)],
                "{method} {path}"
            );
        }
    }

    #[tokio::test]
    async fn the_over_long_path_answers_the_reference_body() {
        let error = validate_core_path(&Method::GET, &segments("nope/deep/path"))
            .expect_err("three segments exceed the core record shape");
        let body = serde_json::to_string(&response_json(error).await).expect("compact error json");

        assert_eq!(
            body,
            format!(
                r#"{{"statusCode":400,"error":"BadRequestException","messages":["{}"]}}"#,
                arity_message("nope/deep/path")
            )
        );
        assert_eq!(body.len(), 185);
    }

    #[test]
    fn the_object_name_is_resolved_after_the_path_shape() {
        for (method, path) in [
            (Method::GET, "nope"),
            (Method::GET, "companies"),
            (Method::POST, "companies/duplicates"),
            (Method::GET, "companies/groupBy"),
            (Method::PATCH, "companies/merge"),
            (Method::PATCH, "companies/restore"),
            (Method::GET, NOPE_V4_RECORD),
            (Method::PATCH, SPEC_V4_RESTORE),
            (Method::PATCH, V1_RESTORE),
            (Method::GET, V1_RFC_PATH),
            (Method::GET, SPEC_V4_RECORD),
        ] {
            assert!(
                validate_core_path(&method, &segments(&path)).is_ok(),
                "{method} {path} must reach the object lookup"
            );
        }
    }

    fn fixture_workspace_schema() -> WorkspaceSchema {
        let objects = [
            fixture_object(0, "person", "people", &[10, 11]),
            fixture_object(1, "company", "companies", &[20, 21]),
        ];
        let fields = [
            scalar(0, 10, FieldMetadataType::Uuid, "id"),
            scalar(0, 11, FieldMetadataType::FullName, "name"),
            scalar(1, 20, FieldMetadataType::Uuid, "id"),
            scalar(1, 21, FieldMetadataType::Text, "name"),
        ];
        let mut object_maps = FlatEntityMaps::default();

        for object in objects {
            let (id, universal_identifier) =
                (object.id.to_string(), object.universal_identifier.clone());
            object_maps.add(id, object, universal_identifier, "application-id");
        }

        let mut field_maps = FlatEntityMaps::default();

        for field in fields {
            let (id, universal_identifier) =
                (field.id.to_string(), field.universal_identifier.clone());
            field_maps.add(id, field, universal_identifier, "application-id");
        }

        let maps = FlatWorkspaceMaps {
            object_metadata_maps: object_maps,
            field_metadata_maps: field_maps,
            ..Default::default()
        };

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn the_dispatcher_resolves_the_object_only_after_the_path_is_valid() {
        let schema = fixture_workspace_schema();

        for (method, path, message) in [
            (
                Method::GET,
                "ai/generate-text",
                "'generate-text' is not a valid UUID",
            ),
            (Method::GET, "open-api/nope", "'nope' is not a valid UUID"),
            (Method::POST, "open-api/core", "'core' is not a valid UUID"),
            (Method::PUT, "open-api/core", "'core' is not a valid UUID"),
            (
                Method::DELETE,
                "open-api/core",
                "'core' is not a valid UUID",
            ),
            (
                Method::PATCH,
                "people/not-a-uuid/restore",
                "'not-a-uuid' is not a valid UUID",
            ),
        ] {
            let error = rest_target(&schema, &method, &segments(path))
                .expect_err("the path shape is checked before the object name is looked up");

            assert_eq!(error.status, StatusCode::BAD_REQUEST, "{method} {path}");
            assert_eq!(error.messages, vec![message.to_string()], "{method} {path}");
        }

        let target = rest_target(&schema, &Method::GET, &segments(NOPE_V4_RECORD))
            .expect_err("a valid record shape still reports an unknown object");

        assert_eq!(
            target.messages,
            vec!["object 'nope' not found. eg: companies".to_string()]
        );
        assert_eq!(
            rest_target(&schema, &Method::GET, &segments(SPEC_V4_RECORD))
                .expect("companies resolves once the shape is valid")
                .name_singular,
            "company"
        );
    }

    #[test]
    fn the_dispatcher_answers_the_arity_message_before_the_object_name() {
        let schema = fixture_workspace_schema();
        let error = rest_target(&schema, &Method::GET, &segments("nope/deep/path"))
            .expect_err("an over-long path never reaches the object lookup");

        assert_eq!(error.messages, vec![arity_message("nope/deep/path")]);
    }

    fn dispatch_state() -> AppState {
        crate::app_billing::test_support::redis_only_state("redis://127.0.0.1:6399")
    }

    async fn dispatch_error(
        state: &AppState,
        method: Method,
        path: &str,
        body: Value,
    ) -> RestError {
        let schema = fixture_workspace_schema();
        let maps = FlatWorkspaceMaps::default();
        let runner_schema = Arc::new(relation_fixture_schema());

        match dispatch_rest(
            state,
            &maps,
            &schema,
            &runner_schema,
            &method,
            &segments(path),
            &HashMap::new(),
            body,
            ActorContext::manual(None, None),
        )
        .await
        {
            Ok(_) => panic!("{method} {path} reached a record route"),
            Err(error) => error,
        }
    }

    #[test]
    fn the_batch_prefix_is_consumed_before_the_object_name() {
        let schema = fixture_workspace_schema();

        for method in [
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
        ] {
            let target = rest_target(&schema, &method, &segments("batch/companies"))
                .expect("a leading batch is stripped for every method, as the reference parses it");

            assert_eq!(target.name_singular, "company", "{method}");
        }

        assert_eq!(
            rest_target(&schema, &Method::GET, &segments("batch/people"))
                .expect("the strip is not object specific")
                .name_singular,
            "person"
        );
    }

    #[test]
    fn a_batch_prefixed_path_still_answers_the_arity_message() {
        let schema = fixture_workspace_schema();
        let path = "batch/companies/20202020-ef5a-4822-9e08-cf6e4a4dcd6b";
        let error = rest_target(&schema, &Method::GET, &segments(path)).expect_err(
            "the batch segment counts toward the path arity the way upstream counts it",
        );

        assert_eq!(error.messages, vec![arity_message(path)]);
    }

    #[tokio::test]
    async fn the_second_segment_batch_spelling_answers_the_identifier_rule() {
        let state = dispatch_state();
        let error = dispatch_error(
            &state,
            Method::GET,
            "companies/batch",
            Value::Object(Map::new()),
        )
        .await;
        let body = serde_json::to_string(&response_json(error).await).expect("compact error json");

        assert_eq!(
            body,
            r#"{"statusCode":400,"error":"BadRequestException","messages":["'batch' is not a valid UUID"]}"#
        );
        assert_eq!(body.len(), 91);
    }

    #[tokio::test]
    async fn a_batch_prefixed_post_keeps_the_create_many_body_contract() {
        let state = dispatch_state();
        let error = dispatch_error(
            &state,
            Method::POST,
            "batch/companies",
            Value::Object(Map::new()),
        )
        .await;

        assert_eq!(error.status, StatusCode::BAD_REQUEST);
        assert_eq!(error.messages, vec!["createMany requires data".to_string()]);
    }

    #[tokio::test]
    async fn the_reserved_batch_word_matches_only_the_exact_lowercase_literal() {
        let state = dispatch_state();
        let error = dispatch_error(
            &state,
            Method::GET,
            "Batch/companies",
            Value::Object(Map::new()),
        )
        .await;

        assert_eq!(
            error.messages,
            vec!["'companies' is not a valid UUID".to_string()]
        );
    }

    #[test]
    fn the_plain_object_route_is_read_from_the_first_core_segment() {
        let schema = fixture_workspace_schema();

        assert_eq!(
            rest_target(&schema, &Method::GET, &segments("companies"))
                .expect("a plain object path keeps its object")
                .name_singular,
            "company"
        );
        assert_eq!(
            rest_target(&schema, &Method::PATCH, &segments(SPEC_V4_RECORD))
                .expect("a record path keeps its object")
                .name_singular,
            "company"
        );
    }

    #[tokio::test]
    async fn a_restore_shape_validates_its_identifier_ahead_of_the_object_name() {
        let error = validate_core_path(&Method::PATCH, &segments("people/not-a-uuid/restore"))
            .expect_err("restore carries the record identifier in the middle segment");
        let body = serde_json::to_string(&response_json(error).await).expect("compact error json");

        assert_eq!(
            body,
            r#"{"statusCode":400,"error":"BadRequestException","messages":["'not-a-uuid' is not a valid UUID"]}"#
        );
        assert_eq!(body.len(), 96);
    }

    #[test]
    fn the_identifier_rule_is_the_upstream_uuid_shape_and_not_version_four_only() {
        for accepted in [
            SPEC_V4,
            V1_RFC4122_VARIANT,
            "20202020-ef5a-3822-be08-cf6e4a4dcd6b",
            "20202020-ef5a-5822-be08-cf6e4a4dcd6b",
            "A2D3A72A-EF7E-4BD4-948D-66BAB379E0CC",
        ] {
            assert!(is_valid_uuid(accepted), "{accepted} is accepted upstream");
        }

        for rejected in [
            V1_WRONG_VARIANT,
            "00000000-0000-0000-0000-000000000000",
            "20202020-ef5a-6822-9e08-cf6e4a4dcd6b",
            "20202020-ef5a-4822-0e08-cf6e4a4dcd6b",
            "urn:uuid:a2d3a72a-ef7e-4bd4-948d-66bab379e0cc",
            "a2d3a72aef7e4bd4948d66bab379e0cc",
            "a2d3a72a-ef7e-4bd4-948d-66bab379e0",
            "nope",
            "core",
            "generate-text",
            "restore",
        ] {
            assert!(!is_valid_uuid(rejected), "{rejected} is rejected upstream");
        }
    }

    #[test]
    fn a_uuid_shaped_record_identifier_still_resolves_through_the_path() {
        assert_eq!(
            parse_path_uuid(V1_RFC4122_VARIANT)
                .expect("a version-1 identifier with the RFC 4122 variant reaches record lookup"),
            Uuid::parse_str(V1_RFC4122_VARIANT).expect("parses")
        );
        assert_eq!(
            parse_path_uuid(V1_WRONG_VARIANT)
                .expect_err("the upstream variant nibble is required")
                .messages,
            vec![format!("'{V1_WRONG_VARIANT}' is not a valid UUID")]
        );
    }

    #[tokio::test]
    async fn permission_errors_include_the_upstream_code() {
        let body = response_json(rest_runner_error(crate::query::runner::RunnerError::new(
            "PERMISSION_DENIED",
            "Entity performing the request does not have permission",
        )))
        .await;
        assert_eq!(body["statusCode"], 403);
        assert_eq!(body["error"], "Error");
        assert_eq!(body["code"], "PERMISSION_DENIED");
        assert_eq!(
            body["messages"][0],
            "Entity performing the request does not have permission"
        );
    }

    #[tokio::test]
    async fn ordinary_rest_errors_keep_their_existing_shape() {
        let body = response_json(RestError::unknown_object("missing")).await;
        assert_eq!(
            body,
            json!({
                "statusCode": 400,
                "error": "BadRequestException",
                "messages": ["object 'missing' not found. eg: companies"],
            })
        );
        let body = response_json(
            RestError::invalid_fields("invalid").with_code("INVALID_FIELDS_QUERY_PARAM"),
        )
        .await;
        assert!(body.get("code").is_none());
    }

    async fn auth_response_json(error: AuthError) -> (StatusCode, Value) {
        let response = error.into_response();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("auth refusal body");
        (
            status,
            serde_json::from_slice(&bytes).expect("auth refusal json"),
        )
    }

    #[tokio::test]
    async fn a_credential_less_rest_request_is_the_reference_forbidden_exception() {
        let (status, body) = auth_response_json(AuthError::missing_authentication_token()).await;

        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            serde_json::to_string(&body).expect("serialisable"),
            r#"{"statusCode":403,"messages":["Missing authentication token"],"error":"FORBIDDEN_EXCEPTION"}"#,
            "the guard refusal is written by the auth layer, which orders messages before error"
        );
    }

    #[tokio::test]
    async fn a_rejected_bearer_token_is_the_reference_unauthenticated_exception() {
        let (status, body) = auth_response_json(AuthError::unauthenticated("Token invalid.")).await;

        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(
            serde_json::to_string(&body).expect("serialisable"),
            r#"{"statusCode":401,"messages":["Token invalid."],"error":"UNAUTHENTICATED"}"#,
            "the same writer answers a rejected bearer token, and the reference keeps it untagged"
        );
    }

    #[test]
    fn merge_body_only_accepts_a_boolean_dry_run() {
        let id = Uuid::new_v4().to_string();
        let omitted = json!({"ids": [id.clone()], "conflictPriorityIndex": 0});
        assert!(
            !parse_merge_args(&omitted)
                .expect("merges by default")
                .dry_run
        );

        let preview = json!({"ids": [id.clone()], "conflictPriorityIndex": 0, "dryRun": true});
        assert!(parse_merge_args(&preview).expect("boolean dry run").dry_run);

        let null = json!({"ids": [id.clone()], "conflictPriorityIndex": 0, "dryRun": Value::Null});
        assert!(!parse_merge_args(&null).expect("null dry run").dry_run);

        for rejected in ["\"true\"", "1", "[true]", "{\"value\":true}"] {
            let body: Value = serde_json::from_str(&format!(
                "{{\"ids\":[\"{id}\"],\"conflictPriorityIndex\":0,\"dryRun\":{rejected}}}"
            ))
            .expect("json body");
            let error = parse_merge_args(&body).expect_err("non-boolean dryRun is rejected");
            assert_eq!(
                error.messages,
                vec![String::from("dryRun must be a boolean")]
            );
        }
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::query::repository::build_insert_rows;

    #[tokio::test]
    async fn rest_group_by_rejects_unreadable_dimensions_and_aggregates_before_sql() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("REST GroupBy security test requires an isolated workspace database");
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded REST GroupBy permission workspace");
        let maps = load_flat_maps(&seeded.state, seeded.workspace_id)
            .await
            .expect("REST GroupBy flat maps");
        let objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let message = objects
            .iter()
            .find(|object| object.name_singular == "message")
            .expect("message metadata");
        let is_draft = maps
            .field_metadata_maps
            .by_universal_identifier
            .values()
            .find(|field| field.object_metadata_id == message.id && field.name == "isDraft")
            .expect("message isDraft metadata");
        let mut permissions = crate::permissions::full_access_records_permissions(
            objects.iter().map(|object| object.id),
        );
        permissions
            .objects
            .get_mut(&message.id.to_string())
            .expect("message object permissions")
            .unreadable_fields
            .push(is_draft.id.to_string());
        let runner_schema = Arc::new(
            RunnerSchema::build_for_rest_with_permissions(
                &seeded.workspace_id,
                &objects,
                &maps.field_metadata_maps,
                &maps.index_metadata_maps,
                permissions,
                None,
            )
            .expect("REST GroupBy permission runner schema"),
        );
        let schema = WorkspaceSchema::build(&maps);
        let query = |group_by: &str, aggregate: Option<&str>| {
            let mut parameters = HashMap::from([(String::from("group_by"), group_by.to_string())]);
            if let Some(aggregate) = aggregate {
                parameters.insert(String::from("aggregate"), aggregate.to_string());
            }
            parameters
        };
        for parameters in [
            query(r#"[{"isDraft":true}]"#, None),
            query(r#"[{"subject":true}]"#, Some(r#"["countTrueIsDraft"]"#)),
        ] {
            let error = match dispatch_rest(
                &seeded.state,
                &maps,
                &schema,
                &runner_schema,
                &Method::GET,
                &["messages", "groupBy"],
                &parameters,
                Value::Object(Map::new()),
                ActorContext::manual(None, None),
            )
            .await
            {
                Ok(_) => panic!("REST GroupBy exposed an unreadable field"),
                Err(error) => error,
            };
            assert_eq!(error.status, StatusCode::FORBIDDEN);
            assert_eq!(error.code, "PERMISSION_DENIED");
        }
    }
    use crate::query::repository::build_insert_statement;
    use crate::query::repository::quote_identifier;
    use crate::query::runner::test_support;
    use serde_json::json;

    async fn group_by_rest_schema(
        seeded: &test_support::SeededWorkspace,
    ) -> (WorkspaceSchema, RunnerSchema) {
        let maps = crate::metadata::flat::load_workspace_flat_maps(
            &seeded.state.core_pool,
            seeded.workspace_id,
        )
        .await
        .expect("rest group by flat maps");

        (
            WorkspaceSchema::build(&maps),
            test_support::runner_schema(seeded).await,
        )
    }

    fn parameters(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    #[tokio::test]
    async fn rest_group_by_request_mirrors_the_upstream_parameter_surface() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("rest database tests require the isolated workspace test database");

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded rest group by workspace");
        let (schema, runner_schema) = group_by_rest_schema(&seeded).await;

        let request = rest_group_by_request(
            &schema,
            &runner_schema,
            "person",
            &parameters(&[
                (
                    "group_by",
                    r#"[{"name":{"firstName":true}},{"company":{"name":true}},{"createdAt":{"granularity":"QUARTER_OF_THE_YEAR"}},{"updatedAt":{"granularity":"WEEK","timeZone":"Europe/Paris","weekStartDay":"SUNDAY"}}]"#,
                ),
                (
                    "order_by",
                    r#"[{"name":{"firstName":"DescNullsLast"}},{"aggregate":{"totalCount":"DescNullsLast"}}]"#,
                ),
                ("order_by_for_records", r#"[{"createdAt":"AscNullsLast"}]"#),
                ("include_records_sample", "true"),
                ("limit", "500"),
            ]),
        )
        .expect("rest group by request");

        assert_eq!(request.definitions.len(), 4);
        assert_eq!(
            request.definitions[0].sub_field_name.as_deref(),
            Some("firstName")
        );
        assert_eq!(
            request.definitions[1].relation_target_field_name.as_deref(),
            Some("name")
        );
        assert_eq!(
            request.definitions[2].granularity,
            crate::query::runner::Granularity::QuarterOfTheYear
        );
        assert_eq!(
            request.definitions[3].time_zone.as_deref(),
            Some("Europe/Paris")
        );
        assert_eq!(
            request.definitions[3].week_start_day.as_deref(),
            Some("SUNDAY")
        );
        assert_eq!(request.limit, Some(crate::query::runner::QUERY_MAX_RECORDS));
        assert!(request.include_records);
        assert_eq!(
            request.record_order_by,
            Some(json!([{"createdAt": "AscNullsLast"}]))
        );
        assert_eq!(request.order_by.len(), 2);
        assert_eq!(
            request.order_by[0].target,
            crate::query::runner::GroupByOrderTarget::Dimension(0)
        );
        assert!(request.order_by.iter().any(|order| matches!(
            &order.target,
            crate::query::runner::GroupByOrderTarget::Aggregate(name) if name == "totalCount"
        )));
        assert!(request
            .aggregates
            .iter()
            .any(|aggregate| aggregate.field_name.is_none()));

        let composite_dimension_order = rest_group_by_request(
            &schema,
            &runner_schema,
            "person",
            &parameters(&[
                ("group_by", r#"[{"name":{"firstName":true}}]"#),
                ("order_by", r#"[{"name":{"orderBy":"DescNullsLast"}}]"#),
            ]),
        )
        .expect_err(
            "the upstream REST surface rejects a composite dimension order without its sub field",
        );
        assert_eq!(composite_dimension_order.status, StatusCode::BAD_REQUEST);
        assert_eq!(
            composite_dimension_order.code,
            "INVALID_ORDER_BY_QUERY_PARAM"
        );

        let defaults = rest_group_by_request(
            &schema,
            &runner_schema,
            "person",
            &parameters(&[("group_by", r#"[{"jobTitle":true}]"#)]),
        )
        .expect("rest group by defaults");

        assert_eq!(defaults.limit, None);
        assert!(!defaults.include_records);
        assert!(defaults.order_by.is_empty());
        assert!(defaults.record_order_by.is_none());

        let view_scoped = rest_group_by_request(
            &schema,
            &runner_schema,
            "person",
            &parameters(&[
                ("group_by", r#"[{"jobTitle":true}]"#),
                ("viewId", "7c9e6679-7425-40de-944b-e07fc1f90ae7"),
            ]),
        )
        .expect_err("viewId is not supported");

        assert_eq!(view_scoped.status, StatusCode::BAD_REQUEST);
        assert_eq!(
            view_scoped.messages,
            vec![String::from(
                "viewId based GroupBy filters are not supported by this endpoint"
            )]
        );

        let bad_granularity = rest_group_by_request(
            &schema,
            &runner_schema,
            "person",
            &parameters(&[("group_by", r#"[{"jobTitle":{"granularity":"DAY"}}]"#)]),
        )
        .expect_err("granularity is date-only");

        assert_eq!(bad_granularity.code, "INVALID_GROUP_BY_QUERY_PARAM");

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn rest_group_by_samples_ranked_records_and_defaults_to_fifty_groups() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("rest database tests require the isolated workspace test database");

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded rest group by workspace");
        let (schema, runner_schema) = group_by_rest_schema(&seeded).await;
        let person_shape = runner_schema
            .object("person")
            .expect("person")
            .shape
            .clone();
        let raw_people = (0..62)
            .map(|index| {
                if index < 12 {
                    format!(r#"{{"name": {{"firstName": "p{index:02}"}}, "jobTitle": "Eng"}}"#)
                } else {
                    format!(
                        r#"{{"name": {{"firstName": "p{index:02}"}}, "jobTitle": "role-{:02}"}}"#,
                        index - 12
                    )
                }
            })
            .collect::<Vec<_>>();
        let rows = build_insert_rows(
            &person_shape,
            &raw_people
                .iter()
                .map(|record| test_support::record(record))
                .collect::<Vec<_>>(),
        )
        .expect("person rows");
        let insert_sql = build_insert_statement(
            &person_shape,
            &rows.column_names,
            &rows.rows,
            &["id".to_string()],
            false,
        )
        .expect("person insert statement");

        assert_eq!(
            test_support::insert_rows(
                &seeded.state,
                &person_shape,
                &insert_sql,
                &rows.parameters,
                &rows.column_names,
            )
            .await
            .len(),
            62
        );
        let distinct_groups = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!(
            "SELECT COUNT(DISTINCT \"jobTitle\") FROM {}.{}",
            quote_identifier(&person_shape.schema_name).expect("schema"),
            quote_identifier(&person_shape.table_name).expect("table"),
        )))
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("distinct group count");

        assert_eq!(distinct_groups, 51);

        let request = rest_group_by_request(
            &schema,
            &runner_schema,
            "person",
            &parameters(&[
                ("group_by", r#"[{"jobTitle":true}]"#),
                ("include_records_sample", "true"),
                (
                    "order_by_for_records",
                    r#"[{"name":{"firstName":"DescNullsLast"}}]"#,
                ),
            ]),
        )
        .expect("rest group by request");
        let groups = group_by_with_options(
            &seeded.state.core_pool,
            &runner_schema,
            "person",
            None,
            false,
            &request.definitions,
            &request.aggregates,
            request.limit,
            request.timezone.as_deref(),
            &request.order_by,
            request.include_records,
            request.record_order_by.as_ref(),
            request.offset_for_records,
            request.records_per_group,
        )
        .await
        .expect("rest group by rows");
        let output = rest_group_by_output(
            &seeded.state,
            &runner_schema,
            "person",
            false,
            &request,
            groups,
        )
        .await
        .expect("rest group by output");
        let groups = output.as_array().expect("group array");

        assert_eq!(groups.len(), 50);
        let eng = groups
            .iter()
            .find(|group| group["groupByDimensionValues"] == json!(["Eng"]))
            .expect("eng group");

        assert_eq!(eng["totalCount"], json!(12));
        let records = eng["records"].as_array().expect("record samples");

        assert_eq!(records.len(), 10);
        let expected = sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(format!(
            "SELECT \"nameFirstName\" FROM {}.{} WHERE \"jobTitle\" = 'Eng' \
             ORDER BY \"nameFirstName\" DESC LIMIT 10",
            quote_identifier(&person_shape.schema_name).expect("schema"),
            quote_identifier(&person_shape.table_name).expect("table"),
        )))
        .fetch_all(&seeded.state.core_pool)
        .await
        .expect("ranked names");
        let names = records
            .iter()
            .map(|record| {
                record["name"]["firstName"]
                    .as_str()
                    .expect("first name")
                    .to_string()
            })
            .collect::<Vec<_>>();

        assert_eq!(names, expected);

        test_support::drop_workspace(&seeded).await;
    }
}
