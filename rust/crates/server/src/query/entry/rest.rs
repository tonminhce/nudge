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
use crate::metadata::api::service::load_flat_maps;
use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::FlatWorkspaceMaps;
use crate::metadata::flat::RelationType;
use crate::metadata::names::camel_case;
use crate::metadata::names::pascal_case;
use crate::permissions::records_permissions_for_auth;
use crate::permissions::PermissionError;
use crate::query::cursor::decode_cursor;
use crate::query::runner::aggregate::aggregate_result_name;
use crate::query::runner::aggregate::Aggregate;
use crate::query::runner::aggregate::AggregateOperation;
use crate::query::runner::create_many;
use crate::query::runner::create_one;
use crate::query::runner::find_duplicates;
use crate::query::runner::find_many;
use crate::query::runner::find_one;
use crate::query::runner::find_one::FindOneArgs;
use crate::query::runner::group_by_with_options;
use crate::query::runner::merge_many;
use crate::query::runner::require_filtered_mutation;
use crate::query::runner::run_mutation;
use crate::query::runner::run_mutation_one;
use crate::query::runner::ActorContext;
use crate::query::runner::CreateArgs;
use crate::query::runner::FilteredMutationKind;
use crate::query::runner::FindManyArgs;
use crate::query::runner::GroupByDefinition;
use crate::query::runner::MergeManyArgs;
use crate::query::runner::NestedRelationSelection;
use crate::query::runner::RunnerSchema;
use crate::query::runner::DEFAULT_NUMBER_OF_GROUPS_LIMIT;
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

    pub fn response(&self) -> Response {
        let mut payload = json!({
            "statusCode": self.status.as_u16(),
            "error": self.error,
            "messages": self.messages,
        });
        if self.include_code {
            payload["code"] = json!(self.code);
        }
        (self.status, Json(payload)).into_response()
    }
}

fn status_error(status: StatusCode) -> &'static str {
    match status {
        StatusCode::BAD_REQUEST => "BadRequestException",
        StatusCode::UNAUTHORIZED => "UnauthorizedException",
        StatusCode::FORBIDDEN => "ForbiddenException",
        StatusCode::NOT_FOUND => "NotFoundException",
        StatusCode::METHOD_NOT_ALLOWED => "MethodNotAllowedException",
        StatusCode::CONFLICT => "ConflictException",
        _ => "InternalServerErrorException",
    }
}

async fn rest_endpoint(
    State(state): State<AppState>,
    Path(path): Path<String>,
    Query(parameters): Query<HashMap<String, String>>,
    request: Request,
) -> Response {
    let (mut parts, body) = request.into_parts();
    let auth = match AuthContext::from_request_parts(&mut parts, &state).await {
        Ok(context) => context,
        Err(error) => {
            let status = StatusCode::from_u16(error.status).unwrap_or(StatusCode::UNAUTHORIZED);

            return RestError::new(
                status,
                status_error(status),
                error.code,
                error.messages.join(", "),
            )
            .response();
        }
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

    let maps = match load_flat_maps(&state, workspace_id).await {
        Ok(maps) => maps,
        Err(error) => return RestError::internal(error.message.clone()).response(),
    };
    let schema = WorkspaceSchema::build(&maps);
    let permissions = match records_permissions_for_auth(&state, &auth).await {
        Ok(permissions) => permissions,
        Err(error) => return rest_permission_error(error).response(),
    };
    let runner_schema = Arc::new(match permissions {
        Some(permissions) => match RunnerSchema::build_for_rest_with_permissions(
            &workspace_id,
            schema.objects(),
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
            permissions,
            auth.workspace_member_id,
        ) {
            Ok(built) => built
                .with_user_workspace_id(auth.user_workspace_id)
                .with_application_id(auth.application_id)
                .with_application_auth(
                    auth.token_type == crate::auth::jwt_service::TokenType::ApplicationAccess,
                ),
            Err(error) => return RestError::internal(error.message().to_string()).response(),
        },
        None => match RunnerSchema::build(
            &workspace_id,
            schema.objects(),
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
        ) {
            Ok(built) => built
                .with_user_workspace_id(auth.user_workspace_id)
                .with_application_id(auth.application_id)
                .with_application_auth(
                    auth.token_type == crate::auth::jwt_service::TokenType::ApplicationAccess,
                ),
            Err(error) => return RestError::internal(error.message().to_string()).response(),
        },
    });
    let path_parts = path
        .split('/')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();

    if path_parts.is_empty() {
        return RestError::bad_request("A REST object path is required").response();
    }

    let actor = ActorContext::from_auth(&auth);
    let body = if matches!(
        parts.method,
        Method::POST | Method::PATCH | Method::PUT | Method::DELETE
    ) {
        let bytes = match axum::body::to_bytes(body, 1024 * 1024).await {
            Ok(bytes) => bytes,
            Err(_) => {
                return RestError::bad_request("Request body was too large or unreadable")
                    .response()
            }
        };

        if bytes.is_empty() {
            Value::Object(Map::new())
        } else {
            match serde_json::from_slice::<Value>(&bytes) {
                Ok(Value::Object(object)) => Value::Object(object),
                Ok(_) => {
                    return RestError::bad_request("Request body must be an object").response()
                }
                Err(_) => {
                    return RestError::bad_request("Request body must be valid JSON").response()
                }
            }
        }
    } else {
        Value::Object(Map::new())
    };

    match dispatch_rest(
        &state,
        &maps,
        &schema,
        &runner_schema,
        &parts.method,
        &path_parts,
        &parameters,
        body,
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
async fn dispatch_rest(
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
    let reserved = path.get(1).copied().unwrap_or_default();

    if reserved == "batch" {
        if *method != Method::POST {
            return Err(RestError::method_not_allowed());
        }

        let object = path[0];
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
        let ids = create_many(
            &state.core_pool,
            runner_schema,
            object,
            &CreateArgs {
                records,
                upsert: parse_bool(parameter(parameters, "upsert"))?.unwrap_or(false),
                backfill_position_undefined: true,
                actor: Some(actor.clone()),
            },
        )
        .await
        .map_err(rest_runner_error)?;
        let mut records = records_by_ids(state, runner_schema, object, &ids, false, &[]).await?;
        let object = rest_object(schema, object)
            .map(|model| model.name_singular.as_str())
            .unwrap_or(object);
        shape_rest_records(runner_schema, object, &mut records, None, &[]);
        let plural = schema
            .object(object)
            .map(|object| object.name_plural.clone())
            .unwrap_or_else(|| object.to_string());
        let response = format_mutation_array(&pascal_case(&plural), records);

        return Ok((StatusCode::CREATED, Json(response)).into_response());
    }

    let object = path[0];
    let object_model = rest_object(schema, object)?;
    let object = object_model.name_singular.as_str();
    let depth = parse_depth(parameter(parameters, "depth"))?;
    let fields = parse_fields(parameter(parameters, "fields"))?;
    let (picked_fields, relations) =
        resolve_rest_fields(schema, runner_schema, object, fields.as_deref(), depth)?;
    let nested = nested_from_names(runner_schema, object, &relations);

    if path.len() > 3 || (path.len() == 3 && (*method != Method::PATCH || path[2] != "restore")) {
        return Err(RestError::bad_request(format!(
            "Query path '/rest/{}' invalid. Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies",
            path.join("/")
        )));
    }

    if let Some(id_or_action) = path.get(1).copied() {
        match id_or_action {
            "groupBy" if *method == Method::GET => {
                let definitions = parse_group_definitions(
                    schema,
                    runner_schema,
                    object,
                    parameter(parameters, "group_by"),
                )?;
                let mut filter = coerce_filter(parameter(parameters, "filter"), object_model)?;
                if let Some(view_id) = parameter(parameters, "viewId") {
                    filter = crate::query::runner::merge_group_by_view_filter(
                        &state.core_pool,
                        runner_schema,
                        object,
                        view_id,
                        filter,
                    )
                    .await
                    .map_err(rest_runner_error)?;
                }
                let aggregate_names = parse_aggregates(parameter(parameters, "aggregate"))?;
                let candidates = super::graphql::group_by_aggregate_candidates(schema, object);
                let mut aggregates = Vec::new();

                for name in aggregate_names {
                    if let Some(parsed) = aggregate_from_name(name)? {
                        if parsed.operation == AggregateOperation::TotalCount {
                            continue;
                        }
                        if !candidates.iter().any(|candidate| {
                            aggregate_result_name(candidate) == aggregate_result_name(&parsed)
                        }) {
                            return Err(RestError::invalid_aggregates(
                                "The aggregate query param is invalid",
                            ));
                        }
                        if !aggregates.iter().any(|aggregate: &Aggregate| {
                            aggregate_result_name(aggregate) == aggregate_result_name(&parsed)
                        }) {
                            aggregates.push(parsed);
                        }
                    }
                }
                let group_order = parse_group_order_by(parameter(parameters, "order_by"))?;
                let group_order = super::graphql::parse_group_by_order(
                    group_order.as_ref(),
                    &definitions,
                    &candidates,
                    &mut aggregates,
                )
                .map_err(|error| RestError::invalid_order_by(error.message))?;
                let include_records =
                    parameter(parameters, "include_records_sample") == Some("true");
                let order_by_for_records =
                    parse_order_by(parameter(parameters, "order_by_for_records"))?;
                let offset_for_records =
                    parse_limit(parameter(parameters, "offset_for_records"))?.unwrap_or_default();

                let with_deleted =
                    parse_bool(parameter(parameters, "soft_delete"))?.unwrap_or(false);
                let groups = group_by_with_options(
                    &state.core_pool,
                    runner_schema,
                    object,
                    filter.as_ref(),
                    with_deleted,
                    &definitions,
                    &aggregates,
                    parse_limit(parameter(parameters, "limit"))?
                        .or(Some(DEFAULT_NUMBER_OF_GROUPS_LIMIT)),
                    parameter(parameters, "timeZone"),
                    &group_order,
                    include_records,
                    order_by_for_records.as_ref(),
                    offset_for_records,
                    DEFAULT_RECORDS_PER_GROUP_LIMIT,
                )
                .await
                .map_err(rest_runner_error)?;
                let mut output = Vec::with_capacity(groups.len());
                for row in groups {
                    let mut record = Map::new();
                    record.insert(String::from("groupByDimensionValues"), row.group_key);

                    for (name, value) in row.values {
                        record.insert(name, value);
                    }
                    if include_records {
                        let ids = row
                            .record_ids
                            .iter()
                            .map(|id| Value::String(id.to_string()))
                            .collect::<Vec<_>>();
                        let records = if ids.is_empty() {
                            Vec::new()
                        } else {
                            let result = find_many(
                                &state.core_pool,
                                runner_schema,
                                object,
                                &FindManyArgs {
                                    filter: Some(json!({"id": {"in": ids}})),
                                    order_by: order_by_for_records.clone(),
                                    first: Some(DEFAULT_RECORDS_PER_GROUP_LIMIT),
                                    selected_field_names: picked_fields.clone().unwrap_or_default(),
                                    with_deleted,
                                    ..Default::default()
                                },
                                false,
                                &nested,
                            )
                            .await
                            .map_err(rest_runner_error)?
                            .records;
                            result
                        };
                        let mut records = records;
                        shape_rest_records(
                            runner_schema,
                            object,
                            &mut records,
                            picked_fields.as_deref(),
                            &nested,
                        );
                        record.insert(String::from("records"), Value::Array(records));
                    }
                    output.push(Value::Object(record));
                }

                return Ok(Json(Value::Array(output)).into_response());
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
                let mut record = merge_many(
                    &state.core_pool,
                    runner_schema,
                    object,
                    &MergeManyArgs {
                        ids,
                        conflict_priority_index,
                        dry_run: body.get("dryRun").and_then(Value::as_bool).unwrap_or(false),
                    },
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
                if let Some(action) = path.get(2).copied() {
                    if action == "restore" {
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

                    return Err(RestError::bad_request(format!(
                        "Query path '/rest/{}' invalid. Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies",
                        path.join("/")
                    )));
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
            require_filtered_mutation(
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

fn plural_of(runner_schema: &RunnerSchema, object: &str) -> String {
    runner_schema
        .object(object)
        .ok()
        .map(|model| model.object.name_plural.clone())
        .unwrap_or_else(|| object.to_string())
}

fn parse_path_uuid(raw: &str) -> Result<Uuid, RestError> {
    let parsed = Uuid::parse_str(raw)
        .ok()
        .filter(|uuid| uuid.get_version_num() == 4);

    parsed.ok_or_else(|| RestError::bad_request(format!("'{raw}' is not a valid UUID")))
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

    if definitions.is_empty() {
        return Err(RestError::invalid_group_by(
            "group_by is mandatory for the groupBy endpoint",
        ));
    }

    super::graphql::parse_group_by_definitions(
        schema,
        runner_schema,
        object,
        &Value::Array(definitions),
    )
    .map_err(|error| RestError::invalid_group_by(error.message))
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
    use crate::metadata::flat::FlatEntityMaps;
    use crate::metadata::flat::FlatFieldMetadata;
    use crate::metadata::flat::FlatIndexMetadata;
    use crate::metadata::flat::FlatObjectMetadata;
    use crate::metadata::names::TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER;
    use crate::query::entry::schema::WorkspaceSchema;
    use crate::query::runner::test_support;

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
}
