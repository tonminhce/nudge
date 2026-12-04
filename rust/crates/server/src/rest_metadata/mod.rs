mod entities;
mod page;

use axum::body::to_bytes;
use axum::body::Bytes;
use axum::extract::FromRequestParts;
use axum::extract::Request;
use axum::extract::State;
use axum::http::request::Parts;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::any;
use axum::Json;
use axum::Router;
use chrono::DateTime;
use chrono::Utc;
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use uuid::Uuid;

use crate::auth::api_keys::create_api_key;
use crate::auth::api_keys::CreateApiKeyInput;
use crate::auth::error::AuthError;
use crate::auth::middleware::AuthContext;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::graphql::FieldSelection;
use crate::metadata::api::handlers::dispatch;
use crate::metadata::api::service::field_dto;
use crate::metadata::api::service::load_flat_maps;
use crate::metadata::api::service::object_dto;
use crate::metadata::api::service::project;
use crate::metadata::api::service::OperationContext;
use crate::query::entry::rest::RestError;
use crate::routes::rest_app::uuid_rejection;
use crate::state::AppState;

use entities::resolve;
use entities::Delete;
use entities::Sel;
use entities::Source;
use entities::Spec;
use entities::Update;
use entities::SPECS;
use page::page;
use page::page_info;
use page::parse;
use page::Page;
use page::PageOrder;

const MAX_BODY_BYTES: usize = 1024 * 1024;

const METADATA_PREFIX: &str = "/rest/metadata/";

type ApiKeyColumns = (
    Uuid,
    String,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
    Option<Uuid>,
    Uuid,
    DateTime<Utc>,
    DateTime<Utc>,
);

enum ApiError {
    Rest(RestError),
    Domain {
        status: StatusCode,
        code: String,
        message: String,
    },
}

impl From<RestError> for ApiError {
    fn from(error: RestError) -> Self {
        Self::Rest(error)
    }
}

impl ApiError {
    fn response(self) -> Response {
        match self {
            Self::Rest(error) => error.response(),
            Self::Domain {
                status,
                code,
                message,
            } => {
                let mut body = Map::new();

                body.insert("statusCode".to_string(), json!(status.as_u16()));
                body.insert("error".to_string(), json!("Error"));
                body.insert("messages".to_string(), json!([message]));
                body.insert("code".to_string(), json!(code));

                (status, Json(Value::Object(body))).into_response()
            }
        }
    }
}

const API_KEY_LIST: &str = concat!(
    "SELECT a.id, a.name, a.\"expiresAt\", a.\"revokedAt\",",
    " (SELECT rt.\"roleId\" FROM core.\"roleTarget\" rt WHERE rt.\"apiKeyId\" = a.id LIMIT 1),",
    " a.\"workspaceId\", a.\"createdAt\", a.\"updatedAt\"",
    " FROM core.\"apiKey\" a WHERE a.\"workspaceId\" = $1 AND a.\"revokedAt\" IS NULL",
    " ORDER BY a.\"createdAt\" ASC, a.id ASC"
);

const API_KEY_ITEM: &str = concat!(
    "SELECT a.id, a.name, a.\"expiresAt\", a.\"revokedAt\",",
    " (SELECT rt.\"roleId\" FROM core.\"roleTarget\" rt WHERE rt.\"apiKeyId\" = a.id LIMIT 1),",
    " a.\"workspaceId\", a.\"createdAt\", a.\"updatedAt\"",
    " FROM core.\"apiKey\" a WHERE a.\"workspaceId\" = $1 AND a.id = $2"
);

pub fn router() -> Router<AppState> {
    let mut router = Router::new();

    for spec in SPECS {
        let base = format!("{METADATA_PREFIX}{}", spec.name);
        let item = format!("{base}/{{id}}");

        router = router
            .route(&base, any(metadata_route))
            .route(&item, any(metadata_route));

        if spec.dual {
            let alt = format!("/rest/{}", spec.name);
            let alt_item = format!("{alt}/{{id}}");

            router = router
                .route(&alt, any(metadata_route))
                .route(&alt_item, any(metadata_route));
        }
    }

    router
        .route(METADATA_PREFIX.trim_end_matches('/'), any(metadata_tail))
        .route(&format!("{METADATA_PREFIX}{{*tail}}"), any(metadata_tail))
}

fn is_valid_uuid(value: &str) -> bool {
    let groups = value.split('-').collect::<Vec<_>>();

    if groups.len() != 5 {
        return false;
    }

    for (group, length) in groups.iter().zip([8usize, 4, 4, 4, 12]) {
        if group.len() != length || !group.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return false;
        }
    }

    matches!(groups[2].as_bytes()[0], b'1'..=b'5')
        && matches!(
            groups[3].as_bytes()[0],
            b'8' | b'9' | b'a' | b'b' | b'A' | b'B'
        )
}

const NIL_UUID: &str = "00000000-0000-0000-0000-000000000000";
const MAX_UUID: &str = "ffffffff-ffff-ffff-ffff-ffffffffffff";

fn pipe_accepts_uuid(value: &str) -> bool {
    if value == NIL_UUID || value == MAX_UUID {
        return true;
    }

    let groups = value.split('-').collect::<Vec<_>>();

    if groups.len() != 5 {
        return false;
    }

    for (group, length) in groups.iter().zip([8usize, 4, 4, 4, 12]) {
        if group.len() != length || !group.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return false;
        }
    }

    matches!(groups[2].as_bytes()[0], b'1'..=b'8')
        && matches!(
            groups[3].as_bytes()[0],
            b'8' | b'9' | b'a' | b'b' | b'A' | b'B'
        )
}

fn record_path_verdict(method: &Method, path: &str) -> Response {
    let segments = path
        .trim_start_matches("/rest/")
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();
    let restore = method == Method::PATCH && segments.last() == Some(&"restore");

    if segments.is_empty() || segments.len() > if restore { 3 } else { 2 } {
        return record_path_rejected(path);
    }

    let candidate = if restore {
        segments.get(1).copied()
    } else if segments.len() == 2 {
        Some(segments[1])
    } else {
        None
    };

    if let Some(value) = candidate {
        if !is_valid_uuid(value) {
            return bad_request(format!("'{value}' is not a valid UUID")).response();
        }
    }

    bad_request(format!("object '{}' not found. eg: companies", segments[0])).response()
}

async fn metadata_tail(State(state): State<AppState>, request: Request) -> Response {
    let path = request.uri().path().to_string();
    let method = request.method().clone();

    if !is_record_verb(&method) {
        return not_found(&method, &path);
    }

    let (mut parts, _body) = request.into_parts();

    match authenticated(&mut parts, &state).await {
        Ok(_) => record_path_verdict(&method, &path),
        Err(response) => *response,
    }
}

async fn authenticated(
    parts: &mut Parts,
    state: &AppState,
) -> Result<(AuthContext, Uuid), Box<Response>> {
    let auth = AuthContext::from_request_parts(parts, state)
        .await
        .map_err(|error| Box::new(auth_failure(&error)))?;

    if auth.agent_id.is_some() {
        return Err(Box::new(
            RestError::new(
                StatusCode::UNAUTHORIZED,
                "UnauthorizedException",
                "INVALID_AUTH_CONTEXT",
                "This token is only accepted by MCP",
            )
            .response(),
        ));
    }

    let workspace_id = auth.workspace_id.ok_or_else(|| {
        Box::new(
            RestError::new(
                StatusCode::UNAUTHORIZED,
                "UnauthorizedException",
                "INVALID_AUTH_CONTEXT",
                "Could not retrieve workspace ID",
            )
            .response(),
        )
    })?;

    Ok((auth, workspace_id))
}

async fn metadata_route(State(state): State<AppState>, request: Request) -> Response {
    let path = request.uri().path().to_string();
    let query = request.uri().query().unwrap_or_default().to_string();
    let method = if request.method() == Method::HEAD {
        Method::GET
    } else {
        request.method().clone()
    };
    let Some((spec, is_item)) = resolve(&path) else {
        return not_found(request.method(), &path);
    };
    let declared = declared_method(spec, is_item, &method);

    if !declared && !is_record_verb(&method) {
        return not_found(request.method(), &path);
    }

    let (mut parts, body) = request.into_parts();
    let raw = match to_bytes(body, MAX_BODY_BYTES).await {
        Ok(bytes) => bytes,
        Err(error) => return RestError::bad_request(error.to_string()).response(),
    };
    let (auth, workspace_id) = match authenticated(&mut parts, &state).await {
        Ok(context) => context,
        Err(response) => return *response,
    };

    if !declared {
        return record_path_verdict(&method, &path);
    }

    if is_item {
        return item_route(&state, &auth, workspace_id, spec, &path, &method, raw).await;
    }

    match method {
        Method::GET => {
            let enveloped = path.starts_with(METADATA_PREFIX);

            list_route(&state, &auth, workspace_id, spec, &query, enveloped).await
        }
        Method::POST => {
            let body = match json_body(&raw) {
                Ok(value) => value,
                Err(error) => return error.response(),
            };

            create_route(&state, &auth, workspace_id, spec, body).await
        }
        _ => not_found(&method, &path),
    }
}

fn is_record_verb(method: &Method) -> bool {
    matches!(
        method,
        &Method::GET | &Method::POST | &Method::PUT | &Method::PATCH | &Method::DELETE
    )
}

fn declared_method(spec: &Spec, is_item: bool, method: &Method) -> bool {
    if !is_item {
        return matches!(method, &Method::GET | &Method::POST);
    }

    match method {
        &Method::GET | &Method::PATCH | &Method::DELETE => true,
        &Method::PUT => spec.put,
        _ => false,
    }
}

async fn list_route(
    state: &AppState,
    auth: &AuthContext,
    workspace_id: Uuid,
    spec: &'static Spec,
    query: &str,
    enveloped: bool,
) -> Response {
    if let (Some(arg), Some((code, message))) = (spec.required_arg, spec.required_arg_error) {
        if query_param(query, arg).is_none() {
            return domain_error(StatusCode::BAD_REQUEST, code, message).response();
        }
    }

    let pagination = match parse(query) {
        Ok(pagination) => pagination,
        Err(error) => return bad_request(error.message).response(),
    };
    let items = match collect(state, auth, workspace_id, spec, query).await {
        Ok(items) => items,
        Err(error) => return error.response(),
    };
    let order = if spec.id_cursor {
        PageOrder::IdDescending
    } else {
        PageOrder::Identity
    };
    let page = page(items, &pagination, &order);

    (StatusCode::OK, Json(list_body(spec, page, enveloped))).into_response()
}

async fn collect(
    state: &AppState,
    auth: &AuthContext,
    workspace_id: Uuid,
    spec: &'static Spec,
    query: &str,
) -> Result<Vec<Value>, ApiError> {
    if matches!(spec.source, Source::FlatObject | Source::FlatField) {
        let maps = load_flat_maps(state, workspace_id)
            .await
            .map_err(|error| graphql_failure(&error))?;
        let selection = tree(spec.fields);
        let mut values = Vec::new();

        if spec.source == Source::FlatObject {
            for object in maps.object_metadata_maps.by_universal_identifier.values() {
                values.push(project(&object_dto(object, &maps), &selection));
            }
        } else {
            for field in maps.field_metadata_maps.by_universal_identifier.values() {
                values.push(project(&field_dto(field, &maps), &selection));
            }
        }

        return Ok(values);
    }

    if spec.source == Source::ApiKey {
        let rows = api_key_rows(state, workspace_id, None).await?;

        return Ok(rows);
    }

    if spec.expand_view_fields && query_param(query, "viewId").is_none() {
        let mut items = Vec::new();

        for view_id in view_ids(state, auth, workspace_id).await {
            let args = vec![("viewId", json!(view_id))];

            match dispatch_node(
                state,
                auth,
                workspace_id,
                spec.list_root,
                args,
                spec.fields,
                true,
            )
            .await
            {
                Ok(Value::Array(children)) => items.extend(children),
                Ok(node) => items.extend(list_items(node)),
                Err(error) => return Err(error),
            }
        }

        return Ok(items);
    }

    match dispatch_node(
        state,
        auth,
        workspace_id,
        spec.list_root,
        forwarded_args(spec, query),
        spec.fields,
        true,
    )
    .await
    {
        Ok(Value::Array(items)) => Ok(items),
        Ok(node) => Ok(list_items(node)),
        Err(ApiError::Domain { ref code, .. })
            if spec.list_parent_errors.contains(&code.as_str()) =>
        {
            Ok(Vec::new())
        }
        Err(error) => Err(error),
    }
}

fn list_items(node: Value) -> Vec<Value> {
    if !node.is_object() {
        return Vec::new();
    }

    if let Some(edges) = node.get("edges").and_then(Value::as_array) {
        return edges
            .iter()
            .filter_map(|edge| edge.get("node"))
            .cloned()
            .collect();
    }

    vec![node]
}

async fn view_ids(state: &AppState, auth: &AuthContext, workspace_id: Uuid) -> Vec<String> {
    let views = match dispatch_node(
        state,
        auth,
        workspace_id,
        "getViews",
        Vec::new(),
        &[Sel::f("id")],
        true,
    )
    .await
    {
        Ok(views) => views,
        Err(_) => return Vec::new(),
    };

    views
        .as_array()
        .map(|views| {
            views
                .iter()
                .filter_map(|view| view.get("id").and_then(Value::as_str).map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

async fn item_route(
    state: &AppState,
    auth: &AuthContext,
    workspace_id: Uuid,
    spec: &'static Spec,
    path: &str,
    method: &Method,
    raw: Bytes,
) -> Response {
    let id = last_segment(path);
    let uuid_pipe = matches!(spec.source, Source::FlatObject | Source::FlatField);

    if uuid_pipe && !pipe_accepts_uuid(id) {
        return uuid_rejection();
    }

    match method {
        &Method::GET => match read_item(state, auth, workspace_id, spec, id).await {
            Ok(Some(node)) => (StatusCode::OK, Json(item_body(spec, node))).into_response(),
            Ok(None) if spec.item_missing_empty => StatusCode::OK.into_response(),
            Ok(None) => match spec.not_found {
                Some((code, message)) => {
                    domain_error(StatusCode::NOT_FOUND, code, &message.replace("{id}", id))
                        .response()
                }
                None => {
                    domain_error(StatusCode::NOT_FOUND, "NOT_FOUND", "Record not found").response()
                }
            },
            Err(error) => error.response(),
        },
        &Method::PATCH | &Method::PUT => {
            let body = match json_body(&raw) {
                Ok(value) => value,
                Err(error) => return error.response(),
            };

            update_item(state, auth, workspace_id, spec, id, body).await
        }
        &Method::DELETE => delete_item(state, auth, workspace_id, spec, id).await,
        _ => not_found(method, path),
    }
}

async fn read_item(
    state: &AppState,
    auth: &AuthContext,
    workspace_id: Uuid,
    spec: &'static Spec,
    id: &str,
) -> Result<Option<Value>, ApiError> {
    if matches!(spec.source, Source::FlatObject | Source::FlatField) {
        let maps = load_flat_maps(state, workspace_id)
            .await
            .map_err(|error| graphql_failure(&error))?;
        let selection = tree(spec.fields);
        let dto = if spec.source == Source::FlatObject {
            maps.object_metadata_maps
                .find_by_id(id)
                .map(|object| object_dto(object, &maps))
        } else {
            maps.field_metadata_maps
                .find_by_id(id)
                .map(|field| field_dto(field, &maps))
        };

        return Ok(dto.map(|value| project(&value, &selection)));
    }

    if spec.source == Source::ApiKey {
        let mut rows = api_key_rows(state, workspace_id, Some(id)).await?;

        return Ok(rows.pop());
    }

    let args = vec![("id", json!(id))];
    let node = match dispatch_node(
        state,
        auth,
        workspace_id,
        spec.item_root,
        args,
        spec.fields,
        true,
    )
    .await
    {
        Ok(node) => node,
        Err(ApiError::Domain { ref code, .. })
            if spec.not_found.is_some_and(|(expected, _)| expected == code) =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };

    let absent = matches!(node.get("id"), Some(Value::Null));

    Ok(if node.is_object() && !absent {
        Some(node)
    } else {
        None
    })
}

async fn update_item(
    state: &AppState,
    auth: &AuthContext,
    workspace_id: Uuid,
    spec: &'static Spec,
    id: &str,
    body: Value,
) -> Response {
    if spec.source == Source::ApiKey {
        return api_key_update(state, workspace_id, id, &body).await;
    }

    let args = match spec.update_shape {
        Update::Nested => vec![("input", json!({ "id": id, "update": body }))],
        Update::Flat => vec![("id", json!(id)), ("input", body)],
    };

    match dispatch_node(
        state,
        auth,
        workspace_id,
        spec.update_root,
        args,
        spec.fields,
        false,
    )
    .await
    {
        Ok(node) => (StatusCode::OK, Json(update_body(spec, node))).into_response(),
        Err(error) => error.response(),
    }
}

async fn delete_item(
    state: &AppState,
    auth: &AuthContext,
    workspace_id: Uuid,
    spec: &'static Spec,
    id: &str,
) -> Response {
    if spec.source == Source::ApiKey {
        return api_key_delete(state, workspace_id, id).await;
    }

    let args = match spec.delete_shape {
        Delete::Success => vec![("input", json!({ "id": id }))],
        _ if matches!(spec.source, Source::FlatObject | Source::FlatField) => {
            vec![("input", json!({ "id": id }))]
        }
        _ => vec![("id", json!(id))],
    };

    match dispatch_node(
        state,
        auth,
        workspace_id,
        spec.delete_root,
        args,
        spec.fields,
        false,
    )
    .await
    {
        Ok(node) => {
            let payload = match spec.delete_shape {
                Delete::True => json!(true),
                Delete::Success => json!({ "success": !node.is_null() }),
                Delete::Entity => {
                    legacy_payload(spec.legacy.as_ref().map(|legacy| legacy.delete), node)
                }
            };

            (StatusCode::OK, Json(payload)).into_response()
        }
        Err(error) => error.response(),
    }
}

async fn create_route(
    state: &AppState,
    auth: &AuthContext,
    workspace_id: Uuid,
    spec: &'static Spec,
    body: Value,
) -> Response {
    if spec.source == Source::ApiKey {
        return api_key_create(state, workspace_id, body).await;
    }

    let args = vec![("input", body)];

    match dispatch_node(
        state,
        auth,
        workspace_id,
        spec.create_root,
        args,
        spec.fields,
        false,
    )
    .await
    {
        Ok(node) => (StatusCode::CREATED, Json(create_body(spec, node))).into_response(),
        Err(error) => error.response(),
    }
}

fn legacy_payload(root: Option<&'static str>, node: Value) -> Value {
    match root {
        Some(root) => json!({ "data": { root: node } }),
        None => node,
    }
}

fn item_body(spec: &Spec, node: Value) -> Value {
    legacy_payload(spec.legacy.as_ref().map(|legacy| legacy.item), node)
}

fn create_body(spec: &Spec, node: Value) -> Value {
    legacy_payload(spec.legacy.as_ref().map(|legacy| legacy.create), node)
}

fn update_body(spec: &Spec, node: Value) -> Value {
    legacy_payload(spec.legacy.as_ref().map(|legacy| legacy.update), node)
}

fn list_body(spec: &Spec, page: Page, enveloped: bool) -> Value {
    let info = page_info(&page);
    let total = json!(page.total);
    let items = Value::Array(page.items);

    if !enveloped {
        return items;
    }

    match &spec.legacy {
        Some(legacy) => json!({
            "data": { legacy.list: items },
            "pageInfo": info,
            "totalCount": total,
        }),
        None if spec.views_order => json!({
            "pageInfo": info,
            "totalCount": total,
            "data": items,
        }),
        None => json!({
            "data": items,
            "pageInfo": info,
            "totalCount": total,
        }),
    }
}

async fn dispatch_node(
    state: &AppState,
    auth: &AuthContext,
    workspace_id: Uuid,
    root: &str,
    args: Vec<(&str, Value)>,
    fields: &[Sel],
    is_query: bool,
) -> Result<Value, ApiError> {
    let selection = selection(root, args, fields);
    let variables = json!({});
    let ctx = OperationContext {
        state,
        workspace_id,
        auth: Some(auth),
        selection: &selection,
        variables: &variables,
        is_query,
    };
    let payload = dispatch(&ctx).await;

    if let Some(error) = payload.errors.first() {
        return Err(graphql_failure(error));
    }

    Ok(payload
        .data
        .as_ref()
        .and_then(|data| data.get(root))
        .cloned()
        .unwrap_or(Value::Null))
}

fn selection(root: &str, args: Vec<(&str, Value)>, fields: &[Sel]) -> FieldSelection {
    FieldSelection {
        alias: None,
        name: root.to_string(),
        line: 0,
        column: 0,
        arguments: args
            .into_iter()
            .map(|(name, value)| (name.to_string(), value))
            .collect(),
        selection: tree(fields),
        spreads: Vec::new(),
        type_condition: None,
    }
}

fn tree(fields: &[Sel]) -> Vec<FieldSelection> {
    fields
        .iter()
        .map(|field| FieldSelection {
            alias: (field.key != field.src).then(|| field.key.to_string()),
            name: field.src.to_string(),
            line: 0,
            column: 0,
            arguments: Vec::new(),
            selection: tree(field.children),
            spreads: Vec::new(),
            type_condition: None,
        })
        .collect()
}

fn forwarded_args(spec: &Spec, query: &str) -> Vec<(&'static str, Value)> {
    spec.filter_args
        .iter()
        .filter_map(|arg| query_param(query, arg).map(|value| (*arg, json!(value))))
        .collect()
}

fn query_param(query: &str, name: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((key, value)) = pair.split_once('=') {
            if key == name && !value.is_empty() {
                return Some(percent_decode(value));
            }
        }
    }

    None
}

fn percent_decode(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or_default();

                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        index += 3;
                    }
                    Err(_) => {
                        out.push(bytes[index]);
                        index += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }

    String::from_utf8(out).unwrap_or_else(|_| raw.to_string())
}

fn last_segment(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or_default()
}

fn auth_failure(error: &AuthError) -> Response {
    let status = StatusCode::from_u16(error.status).unwrap_or(StatusCode::UNAUTHORIZED);

    RestError::new(status, error.code, error.code, error.messages.join(", ")).response()
}

fn json_body(raw: &[u8]) -> Result<Value, ApiError> {
    if raw.is_empty() {
        return Ok(Value::Object(Map::new()));
    }

    match serde_json::from_slice::<Value>(raw) {
        Ok(Value::Object(object)) => Ok(Value::Object(object)),
        Ok(_) => Err(RestError::bad_request("Request body must be an object").into()),
        Err(_) => Err(RestError::bad_request("Request body was too large or unreadable").into()),
    }
}

fn not_found(method: &Method, path: &str) -> Response {
    (
        StatusCode::NOT_FOUND,
        Json(json!({
            "message": format!("Cannot {method} {path}"),
            "error": "Not Found",
            "statusCode": 404,
        })),
    )
        .into_response()
}

fn record_path_message(tail: &str) -> String {
    format!(
        "Query path '/rest/{tail}' invalid. Valid examples: /rest/companies/id or /rest/companies \
         or /rest/batch/companies"
    )
}

fn record_path_rejected(path: &str) -> Response {
    let tail = path.strip_prefix("/rest/").unwrap_or(path);

    bad_request(record_path_message(tail)).response()
}

fn bad_request(message: String) -> RestError {
    RestError::bad_request(message)
}

fn domain_error(status: StatusCode, code: &str, message: &str) -> ApiError {
    ApiError::Domain {
        status,
        code: code.to_string(),
        message: message.to_string(),
    }
}

fn graphql_failure(error: &GraphQlError) -> ApiError {
    let sub_code = error
        .extensions
        .get("subCode")
        .and_then(Value::as_str)
        .unwrap_or(error.code);
    let status = match error.code {
        "NOT_FOUND" => StatusCode::NOT_FOUND,
        "FORBIDDEN" | "UNAUTHENTICATED" => StatusCode::FORBIDDEN,
        "CONFLICT" => StatusCode::CONFLICT,
        "BAD_USER_INPUT" | "GRAPHQL_VALIDATION_FAILED" => StatusCode::BAD_REQUEST,
        "METHOD_NOT_ALLOWED" => StatusCode::METHOD_NOT_ALLOWED,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };

    if status == StatusCode::BAD_REQUEST {
        return ApiError::Rest(RestError::new(
            status,
            "BadRequestException",
            "BAD_REQUEST",
            error.message.clone(),
        ));
    }

    domain_error(status, sub_code, &error.message)
}

async fn api_key_rows(
    state: &AppState,
    workspace_id: Uuid,
    id: Option<&str>,
) -> Result<Vec<Value>, ApiError> {
    let uuid = match id {
        Some(raw) => match Uuid::parse_str(raw) {
            Ok(parsed) => Some(parsed),
            Err(_) => return Ok(Vec::new()),
        },
        None => None,
    };
    let statement = match uuid {
        Some(_) => API_KEY_ITEM,
        None => API_KEY_LIST,
    };
    let mut query = sqlx::query_as::<_, ApiKeyColumns>(statement).bind(workspace_id);

    if let Some(parsed) = uuid {
        query = query.bind(parsed);
    }

    let rows = query
        .fetch_all(&state.core_pool)
        .await
        .map_err(|error| RestError::bad_request(error.to_string()))?;

    Ok(rows.into_iter().map(api_key_json).collect())
}

fn api_key_json(row: ApiKeyColumns) -> Value {
    let (id, name, expires_at, revoked_at, role_id, workspace_id, created_at, updated_at) = row;
    let mut body = Map::new();

    body.insert("id".to_string(), json!(id));
    body.insert("name".to_string(), json!(name));
    body.insert("expiresAt".to_string(), json!(expires_at.to_rfc3339()));
    body.insert(
        "revokedAt".to_string(),
        revoked_at
            .map(|value| json!(value.to_rfc3339()))
            .unwrap_or(Value::Null),
    );
    body.insert(
        "roleId".to_string(),
        role_id
            .map(|role| Value::String(role.to_string()))
            .unwrap_or(Value::Null),
    );
    body.insert("workspaceId".to_string(), json!(workspace_id));
    body.insert("createdAt".to_string(), json!(created_at.to_rfc3339()));
    body.insert("updatedAt".to_string(), json!(updated_at.to_rfc3339()));

    Value::Object(body)
}

async fn api_key_create(state: &AppState, workspace_id: Uuid, body: Value) -> Response {
    let Some(name) = body.get("name").and_then(Value::as_str) else {
        return bad_request("name must be a string".to_string()).response();
    };
    let Some(expires_at) = body.get("expiresAt").and_then(Value::as_str) else {
        return bad_request("expiresAt must be a string".to_string()).response();
    };
    let Some(role_id) = body
        .get("roleId")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
    else {
        return bad_request("roleId must be a valid UUID".to_string()).response();
    };
    let input = CreateApiKeyInput {
        name: name.to_string(),
        expires_at: expires_at.to_string(),
        revoked_at: body
            .get("revokedAt")
            .and_then(Value::as_str)
            .map(str::to_string),
        role_id,
    };

    match create_api_key(state, workspace_id, input).await {
        Ok(created) => {
            let id = created.id.to_string();

            match api_key_rows(state, workspace_id, Some(&id)).await {
                Ok(rows) => match rows.first() {
                    Some(row) => (StatusCode::CREATED, Json(row.clone())).into_response(),
                    None => StatusCode::CREATED.into_response(),
                },
                Err(error) => error.response(),
            }
        }
        Err(error) => auth_failure(&error),
    }
}

async fn api_key_update(state: &AppState, workspace_id: Uuid, id: &str, body: &Value) -> Response {
    let Ok(uuid) = Uuid::parse_str(id) else {
        return bad_request(format!("'{id}' is not a valid UUID")).response();
    };
    let expires_at = match timestamp_arg(body, "expiresAt") {
        Ok(value) => value,
        Err(error) => return error.response(),
    };
    let revocation = match timestamp_arg(body, "revokedAt") {
        Ok(value) => value,
        Err(error) => return error.response(),
    };
    let revoked_at_given = body.get("revokedAt").is_some();
    let updated = sqlx::query(
        "UPDATE core.\"apiKey\" SET name = COALESCE($3, name), \
         \"expiresAt\" = COALESCE($4, \"expiresAt\"), \
         \"revokedAt\" = CASE WHEN $5 THEN $6 ELSE \"revokedAt\" END, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(uuid)
    .bind(workspace_id)
    .bind(body.get("name").and_then(Value::as_str))
    .bind(expires_at)
    .bind(revoked_at_given)
    .bind(revocation)
    .execute(&state.core_pool)
    .await;

    match updated {
        Ok(_) => respond_with_api_key(state, workspace_id, id, StatusCode::OK).await,
        Err(error) => RestError::bad_request(error.to_string()).response(),
    }
}

fn timestamp_arg(body: &Value, field: &str) -> Result<Option<DateTime<Utc>>, ApiError> {
    match body.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(raw)) => DateTime::parse_from_rfc3339(raw)
            .map(|value| Some(value.with_timezone(&Utc)))
            .map_err(|_| bad_request(format!("{field} must be an ISO 8601 date")).into()),
        Some(_) => Err(bad_request(format!("{field} must be an ISO 8601 date")).into()),
    }
}

async fn api_key_delete(state: &AppState, workspace_id: Uuid, id: &str) -> Response {
    let Ok(uuid) = Uuid::parse_str(id) else {
        return bad_request(format!("'{id}' is not a valid UUID")).response();
    };
    let revoked = sqlx::query(
        "UPDATE core.\"apiKey\" SET \"revokedAt\" = now(), \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(uuid)
    .bind(workspace_id)
    .execute(&state.core_pool)
    .await;

    match revoked {
        Ok(_) => respond_with_api_key(state, workspace_id, id, StatusCode::OK).await,
        Err(error) => RestError::bad_request(error.to_string()).response(),
    }
}

async fn respond_with_api_key(
    state: &AppState,
    workspace_id: Uuid,
    id: &str,
    status: StatusCode,
) -> Response {
    match api_key_rows(state, workspace_id, Some(id)).await {
        Ok(rows) => match rows.first() {
            Some(row) => (status, Json(row.clone())).into_response(),
            None => status.into_response(),
        },
        Err(error) => error.response(),
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::page::Pagination;
    use super::page::DEFAULT_LIMIT;
    use super::page::MAX_LIMIT;
    use super::*;

    #[test]
    fn every_metadata_entity_exposes_the_reference_route_pair() {
        let names: Vec<&str> = SPECS.iter().map(|spec| spec.name).collect();

        assert_eq!(
            names,
            vec![
                "objects",
                "fields",
                "views",
                "viewFields",
                "viewFilters",
                "viewFilterGroups",
                "viewGroups",
                "viewSorts",
                "pageLayouts",
                "pageLayoutTabs",
                "pageLayoutWidgets",
                "webhooks",
                "apiKeys",
            ]
        );
    }

    #[test]
    fn the_reference_puts_only_objects_and_fields() {
        let mutable: Vec<&str> = SPECS
            .iter()
            .filter(|spec| spec.put)
            .map(|spec| spec.name)
            .collect();

        assert_eq!(mutable, vec!["objects", "fields"]);
    }

    #[test]
    fn undeclared_verbs_are_classified_like_the_reference_router() {
        let views = SPECS.iter().find(|spec| spec.name == "views").unwrap();

        assert!(declared_method(views, false, &Method::GET));
        assert!(declared_method(views, false, &Method::POST));
        assert!(!declared_method(views, false, &Method::PATCH));
        assert!(!declared_method(views, false, &Method::DELETE));
        assert!(!declared_method(views, false, &Method::PUT));
        assert!(declared_method(views, true, &Method::GET));
        assert!(declared_method(views, true, &Method::PATCH));
        assert!(declared_method(views, true, &Method::DELETE));
        assert!(!declared_method(views, true, &Method::POST));
        assert!(!declared_method(views, true, &Method::PUT));
        assert!(!declared_method(views, true, &Method::TRACE));

        let objects = SPECS.iter().find(|spec| spec.name == "objects").unwrap();

        assert!(declared_method(objects, true, &Method::PUT));

        assert!(is_record_verb(&Method::POST));
        assert!(is_record_verb(&Method::PUT));
        assert!(!is_record_verb(&Method::TRACE));
        assert!(!is_record_verb(&Method::OPTIONS));
    }

    #[test]
    fn only_api_keys_and_webhooks_leave_the_metadata_prefix() {
        let dual: Vec<&str> = SPECS
            .iter()
            .filter(|spec| spec.dual)
            .map(|spec| spec.name)
            .collect();

        assert_eq!(dual, vec!["webhooks", "apiKeys"]);
        assert_eq!(
            resolve("/rest/apiKeys").map(|(spec, item)| (spec.name, item)),
            Some(("apiKeys", false))
        );
        assert_eq!(
            resolve("/rest/webhooks/1").map(|(spec, item)| (spec.name, item)),
            Some(("webhooks", true))
        );
        assert!(resolve("/rest/objects").is_none());
        assert_eq!(
            resolve("/rest/metadata/objects").map(|(spec, item)| (spec.name, item)),
            Some(("objects", false))
        );
        assert_eq!(
            resolve("/rest/metadata/objects/x").map(|(spec, item)| (spec.name, item)),
            Some(("objects", true))
        );
        assert!(resolve("/rest/metadata/objects/x/y").is_none());
        assert!(resolve("/rest/metadata/bogus").is_none());
    }

    #[test]
    fn the_rest_envelopes_follow_the_measured_reference_wrappers() {
        let objects = SPECS.iter().find(|spec| spec.name == "objects").unwrap();
        let views = SPECS.iter().find(|spec| spec.name == "views").unwrap();
        let webhooks = SPECS.iter().find(|spec| spec.name == "webhooks").unwrap();

        assert_eq!(
            list_body(
                objects,
                Page {
                    items: vec![json!({ "id": "a" })],
                    total: 1,
                    has_next: false,
                    has_previous: false,
                },
                true,
            ),
            json!({
                "data": { "objects": [{ "id": "a" }] },
                "pageInfo": {
                    "hasNextPage": false,
                    "hasPreviousPage": false,
                    "startCursor": "a",
                    "endCursor": "a",
                },
                "totalCount": 1,
            })
        );
        assert_eq!(
            list_body(
                views,
                Page {
                    items: vec![json!({ "id": "a" })],
                    total: 1,
                    has_next: false,
                    has_previous: false,
                },
                true,
            )
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
            vec!["pageInfo", "totalCount", "data"]
        );
        assert_eq!(
            list_body(
                webhooks,
                Page {
                    items: Vec::new(),
                    total: 0,
                    has_next: false,
                    has_previous: false,
                },
                true,
            )
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
            vec!["data", "pageInfo", "totalCount"]
        );
        assert_eq!(
            list_body(
                webhooks,
                Page {
                    items: vec![json!({ "id": "a" })],
                    total: 1,
                    has_next: false,
                    has_previous: false,
                },
                false,
            ),
            json!([{ "id": "a" }])
        );
        assert_eq!(
            item_body(objects, json!({ "id": "a" })),
            json!({ "data": { "object": { "id": "a" } } })
        );
        assert_eq!(item_body(views, json!({ "id": "a" })), json!({ "id": "a" }));
        assert_eq!(
            create_body(objects, json!({ "id": "a" })),
            json!({ "data": { "createOneObject": { "id": "a" } } })
        );
        assert_eq!(
            update_body(objects, json!({ "id": "a" })),
            json!({ "data": { "updateOneObject": { "id": "a" } } })
        );
        assert_eq!(
            legacy_payload(
                objects.legacy.as_ref().map(|legacy| legacy.delete),
                json!({ "id": "a" })
            ),
            json!({ "data": { "deleteOneObject": { "id": "a" } } })
        );
    }

    #[test]
    fn the_pagination_query_matches_the_reference_parser() {
        let default = parse("").expect("an empty query paginates");

        assert_eq!(default.limit, DEFAULT_LIMIT);
        assert!(!default.backward);

        let capped = parse("limit=5000").expect("a limit above the cap clamps");

        assert_eq!(capped.limit, MAX_LIMIT);

        let fractional = parse("limit=1.5").expect_err("a fractional limit is rejected");

        assert_eq!(
            fractional.message,
            "limit '1.5' is invalid. Should be an integer"
        );

        let both = parse(
            "starting_after=aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa&ending_before=bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb",
        )
        .expect_err("the cursors are exclusive");

        assert_eq!(
            both.message,
            "'starting_after' and 'ending_before' cannot be used together."
        );

        let bad_cursor = parse("starting_after=1").expect_err("a cursor must be a uuid");

        assert_eq!(bad_cursor.message, "Invalid cursor: 1");
    }

    #[test]
    fn metadata_id_cursors_page_descending_and_identity_cursors_page_in_order() {
        let items = vec![
            json!({ "id": "00000000-0000-0000-0000-000000000001" }),
            json!({ "id": "00000000-0000-0000-0000-000000000002" }),
            json!({ "id": "00000000-0000-0000-0000-000000000003" }),
        ];
        let forward = Pagination {
            limit: 2,
            backward: false,
            after: None,
            before: None,
        };
        let descending = page(items.clone(), &forward, &PageOrder::IdDescending);

        assert_eq!(
            descending
                .items
                .iter()
                .map(|item| item["id"].as_str().unwrap_or_default())
                .collect::<Vec<_>>(),
            vec![
                "00000000-0000-0000-0000-000000000003",
                "00000000-0000-0000-0000-000000000002",
            ]
        );
        assert!(descending.has_next);
        assert_eq!(descending.total, 3);
        assert_eq!(
            page_info(&descending)["startCursor"],
            json!("00000000-0000-0000-0000-000000000003")
        );

        let after = Pagination {
            limit: 2,
            backward: false,
            after: Some("00000000-0000-0000-0000-000000000002".to_string()),
            before: None,
        };
        let next = page(items.clone(), &after, &PageOrder::IdDescending);

        assert_eq!(
            next.items
                .iter()
                .map(|item| item["id"].as_str().unwrap_or_default())
                .collect::<Vec<_>>(),
            vec!["00000000-0000-0000-0000-000000000001"]
        );
        assert!(!next.has_next);
        assert!(next.has_previous);

        let identity = page(items, &forward, &PageOrder::Identity);

        assert_eq!(
            identity
                .items
                .iter()
                .map(|item| item["id"].as_str().unwrap_or_default())
                .collect::<Vec<_>>(),
            vec![
                "00000000-0000-0000-0000-000000000001",
                "00000000-0000-0000-0000-000000000002",
            ]
        );

        let unknown = Pagination {
            limit: 2,
            backward: false,
            after: Some("ffffffff-ffff-ffff-ffff-ffffffffffff".to_string()),
            before: None,
        };
        let missing = page(
            vec![json!({ "id": "00000000-0000-0000-0000-000000000001" })],
            &unknown,
            &PageOrder::Identity,
        );

        assert!(missing.items.is_empty());
        assert_eq!(missing.total, 1);
        assert_eq!(page_info(&missing)["startCursor"], Value::Null);
    }

    #[test]
    fn the_reference_query_parameters_forward_to_the_metadata_roots() {
        let views = SPECS.iter().find(|spec| spec.name == "views").unwrap();
        let args = forwarded_args(
            views,
            "objectMetadataId=11111111-1111-1111-1111-111111111111&limit=3",
        );

        assert_eq!(
            args,
            vec![(
                "objectMetadataId",
                json!("11111111-1111-1111-1111-111111111111")
            )]
        );

        assert_eq!(
            query_param("pageLayoutId=x", "pageLayoutId").as_deref(),
            Some("x")
        );
        assert_eq!(query_param("limit=2", "pageLayoutId"), None);
        assert_eq!(
            query_param("filter=a%20b", "filter").as_deref(),
            Some("a b")
        );
    }

    #[test]
    fn the_record_plane_rejections_keep_the_measured_reference_bodies() {
        let tail = "metadata/views/df689684-0ee2-4e1e-a595-a155be5dc2af";

        assert_eq!(
            record_path_rejected(&format!("/rest/{tail}")).status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            format!(
                "Query path '/rest/{tail}' invalid. Valid examples: /rest/companies/id or \
                 /rest/companies or /rest/batch/companies"
            ),
            record_path_message(tail)
        );
        assert_eq!(
            not_found(
                &Method::from_bytes(b"TRACE").expect("trace is a valid method"),
                "/rest/metadata/views/df689684-0ee2-4e1e-a595-a155be5dc2af",
            )
            .status(),
            StatusCode::NOT_FOUND
        );
    }

    #[test]
    fn every_forwarded_item_route_names_the_reference_exception() {
        let unattributed = SPECS
            .iter()
            .filter(|spec| spec.source == Source::Metadata && !spec.item_missing_empty)
            .filter(|spec| spec.not_found.is_none())
            .map(|spec| spec.name)
            .collect::<Vec<_>>();

        assert_eq!(Vec::<&str>::new(), unattributed);

        for (name, want_code, want_message) in [
            ("views", "VIEW_NOT_FOUND", "View (id: {id}) not found"),
            (
                "viewFields",
                "VIEW_FIELD_NOT_FOUND",
                "View field (id: {id}) not found",
            ),
            (
                "viewFilters",
                "VIEW_FILTER_NOT_FOUND",
                "View filter (id: {id}) not found",
            ),
            (
                "viewFilterGroups",
                "VIEW_FILTER_GROUP_NOT_FOUND",
                "View filter group (id: {id}) not found",
            ),
            (
                "viewGroups",
                "VIEW_GROUP_NOT_FOUND",
                "View group (id: {id}) not found",
            ),
            (
                "viewSorts",
                "VIEW_SORT_NOT_FOUND",
                "View sort (id: {id}) not found",
            ),
            (
                "pageLayouts",
                "PAGE_LAYOUT_NOT_FOUND",
                "Page layout with ID \"{id}\" not found",
            ),
            (
                "pageLayoutTabs",
                "PAGE_LAYOUT_TAB_NOT_FOUND",
                "Page layout tab with ID \"{id}\" not found",
            ),
            (
                "pageLayoutWidgets",
                "PAGE_LAYOUT_WIDGET_NOT_FOUND",
                "Page layout widget with ID \"{id}\" not found",
            ),
        ] {
            let spec = SPECS
                .iter()
                .find(|spec| spec.name == name)
                .expect("the spec is declared");
            let (code, message) = spec.not_found.expect("the exception is named");

            assert_eq!((want_code, want_message), (code, message));
        }

        for name in ["webhooks", "apiKeys"] {
            let spec = SPECS
                .iter()
                .find(|spec| spec.name == name)
                .expect("the spec is declared");

            assert!(spec.item_missing_empty);
            assert!(spec.not_found.is_none());
        }
    }

    #[test]
    fn the_child_lists_answer_empty_for_an_absent_parent() {
        for (name, parent_error) in [
            ("pageLayoutTabs", "PAGE_LAYOUT_NOT_FOUND"),
            ("pageLayoutWidgets", "PAGE_LAYOUT_TAB_NOT_FOUND"),
        ] {
            let spec = SPECS
                .iter()
                .find(|spec| spec.name == name)
                .expect("the spec is declared");

            assert_eq!(&[parent_error], spec.list_parent_errors);
        }

        for spec in SPECS {
            if !matches!(spec.name, "pageLayoutTabs" | "pageLayoutWidgets") {
                assert!(spec.list_parent_errors.is_empty());
            }
        }
    }

    fn test_state() -> AppState {
        let url =
            "postgres://postgres:postgres@127.0.0.1:5444/nudge_rest_metadata_test".to_string();
        let mut config = crate::query::runner::test_support::test_config(url.clone());

        config.redis_url = "redis://127.0.0.1:6399".to_string();

        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy(&url)
            .expect("building the lazy postgres pool");
        let signing_keys = std::sync::Arc::new(crate::auth::signing_keys::SigningKeyManager::new(
            pool.clone(),
            vec!["rest-metadata-test-secret".to_string()],
        ));

        AppState {
            config: std::sync::Arc::new(config),
            core_pool: pool,
            redis: redis::Client::open("redis://127.0.0.1:6399").expect("opening the redis client"),
            signing_keys: signing_keys.clone(),
            jwt: std::sync::Arc::new(crate::auth::jwt_service::JwtService::new(
                "rest-metadata-test-secret".to_string(),
                signing_keys,
            )),
            metadata_cache: std::sync::Arc::new(
                crate::metadata::cache::WorkspaceFlatMapsCache::new(),
            ),
            permission_cache: std::sync::Arc::new(crate::permissions::PermissionCache::new()),
            event_streams: crate::events::EventStreamRegistry::default(),
        }
    }

    fn test_app() -> Router {
        Router::new()
            .merge(crate::rest_metadata::router())
            .nest("/rest", crate::query::entry::rest::router())
            .with_state(test_state())
    }

    fn authed_request(method: Method, uri: &str, body: &'static str) -> Request {
        let workspace_id = Uuid::parse_str("22222222-2222-4222-8222-222222222222")
            .expect("the test workspace identifier");
        let context = AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(workspace_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(workspace_id),
            workspace_member_id: Some(workspace_id),
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let mut request = axum::extract::Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::from(body))
            .expect("building the request");

        request.extensions_mut().insert(context);

        request
    }

    fn anonymous_request(method: Method, uri: &str) -> Request {
        axum::extract::Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty())
            .expect("building the request")
    }

    async fn response_json(app: Router, request: Request) -> (StatusCode, Value) {
        let response = app.oneshot(request).await.expect("serving the request");
        let status = response.status();
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("reading the response body")
            .to_bytes();

        if bytes.is_empty() {
            return (status, Value::Null);
        }

        (
            status,
            serde_json::from_slice(&bytes).expect("parsing the json response body"),
        )
    }

    #[tokio::test]
    async fn metadata_paths_no_longer_resolve_as_records_of_the_metadata_object() {
        let (status, body) = response_json(
            test_app(),
            authed_request(Method::GET, "/rest/metadata/objects?limit=1.5", ""),
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body["messages"].as_array().and_then(|m| m.first()),
            Some(&json!("limit '1.5' is invalid. Should be an integer"))
        );

        let (status, body) = response_json(
            test_app(),
            authed_request(
                Method::GET,
                "/rest/metadata/views?limit=2&starting_after=1",
                "",
            ),
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body["messages"].as_array().and_then(|m| m.first()),
            Some(&json!("Invalid cursor: 1"))
        );
    }

    #[test]
    fn the_delete_bodies_follow_the_upstream_controller_returns() {
        let shape_of = |name: &str| -> &str {
            SPECS
                .iter()
                .find(|spec| spec.name == name)
                .map(|spec| match spec.delete_shape {
                    Delete::True => "boolean",
                    Delete::Success => "success",
                    Delete::Entity => "entity",
                })
                .expect("the entity spec")
        };

        for (name, want) in [
            ("objects", "entity"),
            ("fields", "entity"),
            ("views", "success"),
            ("viewFields", "success"),
            ("viewFilters", "success"),
            ("viewFilterGroups", "success"),
            ("viewGroups", "success"),
            ("viewSorts", "success"),
            ("pageLayouts", "boolean"),
            ("pageLayoutTabs", "boolean"),
            ("pageLayoutWidgets", "boolean"),
            ("webhooks", "boolean"),
            ("apiKeys", "entity"),
        ] {
            assert_eq!(shape_of(name), want, "{name}");
        }
    }

    #[test]
    fn the_record_path_uuid_check_follows_the_reference_version_and_variant_rules() {
        assert!(is_valid_uuid("df689684-0ee2-4e1e-a595-a155be5dc2af"));
        assert!(is_valid_uuid("DF689684-0EE2-4E1E-A595-A155BE5DC2AF"));
        assert!(is_valid_uuid("22222222-2222-1222-8222-222222222222"));
        assert!(is_valid_uuid("22222222-2222-5222-b222-222222222222"));
        assert!(!is_valid_uuid("00000000-0000-0000-0000-000000000000"));
        assert!(!is_valid_uuid("22222222-2222-7222-8222-222222222222"));
        assert!(!is_valid_uuid("22222222-2222-4222-d222-222222222222"));
        assert!(!is_valid_uuid("222222222222-4222-8222-222222222222"));
        assert!(!is_valid_uuid("22222222-2222-4222-8222-222222222222-extra"));
        assert!(!is_valid_uuid("views"));
    }

    #[tokio::test]
    async fn the_record_plane_still_serves_every_other_rest_path() {
        let (status, body) = response_json(
            test_app(),
            authed_request(Method::POST, "/rest/companies", "123"),
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body["messages"].as_array().and_then(|m| m.first()),
            Some(&json!("Request body must be an object"))
        );

        let (status, body) = response_json(
            test_app(),
            anonymous_request(Method::TRACE, "/rest/companies"),
        )
        .await;

        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(body["error"], json!("FORBIDDEN_EXCEPTION"));
    }

    #[tokio::test]
    async fn an_unknown_metadata_tail_answers_the_record_path_verdicts() {
        let (status, body) = response_json(
            test_app(),
            authed_request(Method::GET, "/rest/metadata", ""),
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body,
            json!({
                "statusCode": 400,
                "error": "BadRequestException",
                "messages": ["object 'metadata' not found. eg: companies"],
            })
        );

        let (_, body) = response_json(
            test_app(),
            authed_request(Method::GET, "/rest/metadata/unknownEntity", ""),
        )
        .await;

        assert_eq!(
            body["messages"].as_array().and_then(|m| m.first()),
            Some(&json!("'unknownEntity' is not a valid UUID"))
        );

        let (status, body) = response_json(
            test_app(),
            authed_request(
                Method::GET,
                "/rest/metadata/unknownEntity/22222222-2222-4222-8222-222222222222",
                "",
            ),
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        let message = body["messages"]
            .as_array()
            .and_then(|m| m.first())
            .and_then(Value::as_str)
            .expect("the rejection message");
        assert!(
            message.starts_with("Query path '/rest/metadata/unknownEntity/"),
            "{message}"
        );
        assert!(
            message.ends_with("invalid. Valid examples: /rest/companies/id or /rest/companies or /rest/batch/companies"),
            "{message}"
        );

        let (status, body) = response_json(
            test_app(),
            authed_request(
                Method::GET,
                "/rest/metadata/00000000-0000-0000-0000-000000000000",
                "",
            ),
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body["messages"].as_array().and_then(|m| m.first()),
            Some(&json!(
                "'00000000-0000-0000-0000-000000000000' is not a valid UUID"
            ))
        );

        let (_, body) = response_json(
            test_app(),
            authed_request(
                Method::GET,
                "/rest/metadata/22222222-2222-4222-8222-222222222222",
                "",
            ),
        )
        .await;

        assert_eq!(
            body["messages"].as_array().and_then(|m| m.first()),
            Some(&json!("object 'metadata' not found. eg: companies"))
        );
    }

    #[tokio::test]
    async fn the_metadata_tail_still_refuses_anonymous_and_undeclared_verbs() {
        let (status, body) = response_json(
            test_app(),
            anonymous_request(Method::GET, "/rest/metadata/unknownEntity"),
        )
        .await;

        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            body["messages"].as_array().and_then(|m| m.first()),
            Some(&json!("Missing authentication token"))
        );

        let (status, _) = response_json(
            test_app(),
            authed_request(Method::TRACE, "/rest/metadata/unknownEntity", ""),
        )
        .await;

        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn the_unauthenticated_metadata_refusal_keeps_the_record_plane_body() {
        let (status, body) = response_json(
            test_app(),
            anonymous_request(Method::GET, "/rest/metadata/objects"),
        )
        .await;

        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            body,
            json!({
                "statusCode": 403,
                "error": "FORBIDDEN_EXCEPTION",
                "messages": ["Missing authentication token"],
            })
        );
    }

    #[tokio::test]
    async fn the_collection_and_item_paths_split_on_the_measured_reference_shapes() {
        let view_item = "/rest/metadata/views/df689684-0ee2-4e1e-a595-a155be5dc2af";

        let (status, body) =
            response_json(test_app(), authed_request(Method::POST, view_item, "{}")).await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body["messages"].as_array().and_then(|m| m.first()),
            Some(&json!(record_path_message(
                "metadata/views/df689684-0ee2-4e1e-a595-a155be5dc2af"
            )))
        );

        for (method, entity) in [
            (Method::PUT, "views"),
            (Method::PATCH, "viewFields"),
            (Method::DELETE, "pageLayouts"),
        ] {
            let (status, body) = response_json(
                test_app(),
                authed_request(method, &format!("/rest/metadata/{entity}"), ""),
            )
            .await;

            assert_eq!(status, StatusCode::BAD_REQUEST, "{entity} collection verb");
            assert_eq!(
                body["error"],
                json!("BadRequestException"),
                "{entity} collection verb"
            );
            assert_eq!(
                body["messages"].as_array().and_then(|m| m.first()),
                Some(&json!(format!("'{entity}' is not a valid UUID"))),
                "{entity} collection verb"
            );
        }

        let (status, body) = response_json(
            test_app(),
            anonymous_request(
                Method::from_bytes(b"TRACE").expect("trace is a valid method"),
                view_item,
            ),
        )
        .await;

        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(
            body,
            json!({
                "message": format!("Cannot TRACE {view_item}"),
                "error": "Not Found",
                "statusCode": 404,
            })
        );

        let (status, body) = response_json(
            test_app(),
            authed_request(Method::PUT, "/rest/metadata/objects/not-a-uuid", "{}"),
        )
        .await;

        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            body,
            json!({
                "message": "Validation failed (uuid is expected)",
                "error": "Bad Request",
                "statusCode": 400,
            })
        );
    }

    #[test]
    fn the_metadata_item_pipe_accepts_the_measured_uuid_validate_set() {
        for accepted in [
            "11111111-1111-1111-8111-111111111111",
            "11111111-1111-2111-8111-111111111111",
            "11111111-1111-3111-8111-111111111111",
            "11111111-1111-4111-9111-111111111111",
            "11111111-1111-5111-b111-111111111111",
            "11111111-1111-6111-B111-111111111111",
            "11111111-1111-7111-8111-111111111111",
            "11111111-1111-8111-8111-111111111111",
            "AAAAAAAA-AAAA-4AAA-8AAA-AAAAAAAAAAAA",
            NIL_UUID,
            MAX_UUID,
        ] {
            assert!(pipe_accepts_uuid(accepted), "{accepted} accepted");
        }

        for rejected in [
            "11111111-1111-1111-1111-111111111111",
            "11111111-1111-0111-8111-111111111111",
            "11111111-1111-9111-8111-111111111111",
            "11111111-1111-f111-8111-111111111111",
            "11111111-1111-4111-0111-111111111111",
            "11111111-1111-4111-c111-111111111111",
            "11111111111111111111111111111111",
            "urn:uuid:11111111-1111-4111-8111-111111111111",
            "{11111111-1111-4111-8111-111111111111}",
            "11111111-1111-4111-8111",
            "not-a-uuid",
        ] {
            assert!(!pipe_accepts_uuid(rejected), "{rejected} rejected");
        }
    }

    #[tokio::test]
    async fn a_rejected_metadata_identifier_answers_the_measured_nest_pipe_body() {
        for uri in [
            "/rest/metadata/objects/11111111-1111-1111-1111-111111111111",
            "/rest/metadata/fields/11111111-1111-1111-1111-111111111111",
            "/rest/metadata/objects/11111111-1111-4111-c111-111111111111",
            "/rest/metadata/fields/11111111111111111111111111111111",
        ] {
            let (status, content_type, text) =
                response_wire(test_app(), authed_request(Method::GET, uri, "")).await;

            assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
            assert_eq!(
                content_type.as_deref(),
                Some("application/json; charset=utf-8"),
                "{uri}"
            );
            assert_eq!(
                text,
                "{\"message\":\"Validation failed (uuid is expected)\",\
                 \"error\":\"Bad Request\",\"statusCode\":400}",
                "{uri}"
            );
            assert_eq!(text.len(), 89, "{uri}");
        }
    }

    async fn response_wire(app: Router, request: Request) -> (StatusCode, Option<String>, String) {
        let response = app.oneshot(request).await.expect("serving the request");
        let status = response.status();
        let content_type = response
            .headers()
            .get(axum::http::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_string);
        let bytes = response
            .into_body()
            .collect()
            .await
            .expect("reading the response body")
            .to_bytes();

        (
            status,
            content_type,
            String::from_utf8(bytes.to_vec()).expect("the body is utf-8"),
        )
    }
}
