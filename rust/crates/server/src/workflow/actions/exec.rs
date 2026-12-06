use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, NaiveTime, SecondsFormat, Utc};
use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::query::runner::QUERY_MAX_RECORDS;
use crate::validation::values::js_to_number;
use crate::workflow::runner::machine::{ActionOutput, RunMachine};
use crate::workflow::runner::state::get_all_step_ids_in_loop;
use crate::workflow::variable::resolve::resolve_input;
use crate::workflow::variable::value::js_to_string;

use super::action_type::{step_id_of, step_type_of, WorkflowActionType};
use super::email_document::empty_email_document;
use super::email_document::resolve_email_body;
use super::error::{WorkflowStepExecutorError, WorkflowStepExecutorErrorCode};
use super::settings::is_valid_uuid;
use crate::workflow::variable::value::json_to_compact_string;

pub const HTTP_BODY_MAX_BYTES: usize = 32_000;
pub const REDACTION_SENTINEL: &str = "[redacted]";
pub const TRUNCATION_SENTINEL: &str = "…[truncated]";
pub const FIND_NOT_A_FIND_ACTION: &str = "Step is not a find records action";
pub const UPDATE_NOT_AN_UPDATE_ACTION: &str = "Step is not an update record action";
pub const UPSERT_NOT_AN_UPSERT_ACTION: &str = "Step is not an upsert record action";
pub const DELETE_NOT_A_DELETE_ACTION: &str = "Step is not a delete record action";
pub const SEND_NOT_A_SEND_EMAIL_ACTION: &str = "Step is not a send-email action";
pub const DRAFT_NOT_A_DRAFT_EMAIL_ACTION: &str = "Step is not a draft-email action";
pub const EMAIL_STEP_LOG_MAX_BODY_PREVIEW_BYTES: usize = 8_000;
pub const MAX_EMAIL_RECIPIENTS: usize = 100;
pub const NO_RECIPIENTS_SPECIFIED: &str = "No recipients specified";
pub const NO_VALID_RECIPIENTS_SPECIFIED: &str = "No valid recipients specified";
pub const UPDATE_MISSING_RECORD_MESSAGE: &str =
    "Failed to update: Object record ID and name are required";
pub const DELETE_MISSING_RECORD_MESSAGE: &str =
    "Failed to delete: Object record ID and name are required";
pub const UPSERT_MISSING_OBJECT_MESSAGE: &str = "Failed to upsert: Object name is required";
pub const UPDATE_NO_FIELDS_MESSAGE: &str = "Failed to update: No fields to update";
pub const FILTER_UNRESOLVED_MESSAGE: &str = "Filter could not be resolved to a valid query. Check that filtered fields exist and that grouped filters include their recordFilterGroups.";
pub const OPERANDS_WITHOUT_VALUE: [&str; 6] = [
    "IS_NOT_NULL",
    "IS_EMPTY",
    "IS_NOT_EMPTY",
    "IS_IN_PAST",
    "IS_IN_FUTURE",
    "IS_TODAY",
];
pub const SENSITIVE_HEADER_NAMES: [&str; 10] = [
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "x-auth-token",
    "x-csrf-token",
    "x-amz-security-token",
    "x-goog-api-key",
    "api-key",
];
pub const SENSITIVE_URL_PARAM_NAMES: [&str; 19] = [
    "api_key",
    "apikey",
    "api-key",
    "token",
    "access_token",
    "refresh_token",
    "id_token",
    "auth",
    "auth_token",
    "authentication",
    "secret",
    "client_secret",
    "private_key",
    "key",
    "sig",
    "signature",
    "password",
    "passwd",
    "pwd",
];

fn step_settings_input(step: &Value) -> Option<&Value> {
    step.get("settings")?.get("input")
}

pub fn run_context(machine: &RunMachine) -> Value {
    let mut context = Map::new();

    for (step_id, info) in machine.step_infos() {
        let Some(result) = info.get("result").filter(|value| !value.is_null()) else {
            continue;
        };
        context.insert(step_id.clone(), result.clone());
    }

    Value::Object(context)
}

pub fn resolve_step_input(step: &Value, context: &Value) -> Value {
    match step_settings_input(step) {
        Some(input) => resolve_input(input, context).unwrap_or_null(),
        None => Value::Null,
    }
}

pub struct Utf8Truncation {
    pub value: String,
    pub original_bytes: usize,
    pub truncated: bool,
}

pub fn truncate_string_to_utf8_byte_budget(value: &str, max_bytes: usize) -> Utf8Truncation {
    let original_bytes = value.len();

    if original_bytes <= max_bytes {
        return Utf8Truncation {
            value: value.to_string(),
            original_bytes,
            truncated: false,
        };
    }

    let cut = String::from_utf8_lossy(&value.as_bytes()[..max_bytes]).into_owned();

    Utf8Truncation {
        value: format!("{cut}{TRUNCATION_SENTINEL}"),
        original_bytes,
        truncated: true,
    }
}

pub fn is_sensitive_header(name: &str) -> bool {
    let lowered = name.to_lowercase();

    SENSITIVE_HEADER_NAMES
        .iter()
        .any(|candidate| *candidate == lowered)
}

pub fn is_sensitive_url_param(name: &str) -> bool {
    let lowered = name.to_lowercase();

    SENSITIVE_URL_PARAM_NAMES
        .iter()
        .any(|candidate| *candidate == lowered)
}

pub fn is_sensitive_body_key(name: &str) -> bool {
    let lowered = name.to_lowercase();

    if matches!(
        lowered.as_str(),
        "password" | "passwd" | "pwd" | "authorization"
    ) {
        return true;
    }

    if lowered.ends_with("token") || lowered.ends_with("secret") {
        return true;
    }

    let underscore_or_dash = ['_', '-'];

    matches_words(&lowered, &["api", "key"], &underscore_or_dash)
        || matches_words(&lowered, &["private", "key"], &underscore_or_dash)
        || matches_words(&lowered, &["access", "key"], &underscore_or_dash)
        || matches_words(&lowered, &["x", "api", "key"], &['-'])
        || matches_words(&lowered, &["x", "auth", "token"], &['-'])
}

fn matches_words(value: &str, words: &[&str], separators: &[char]) -> bool {
    let Some((head, rest)) = words.split_first() else {
        return value.is_empty();
    };

    if !value.starts_with(head) {
        return false;
    }

    let tail = &value[head.len()..];

    if rest.is_empty() {
        return true;
    }

    if matches_words(tail, rest, separators) {
        return true;
    }

    separators
        .iter()
        .filter_map(|separator| tail.strip_prefix(*separator))
        .any(|stripped| matches_words(stripped, rest, separators))
}

pub fn decode_uri_component(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0usize;

    while index < bytes.len() {
        if bytes[index] != b'%' {
            decoded.push(bytes[index]);
            index += 1;
            continue;
        }

        if index + 2 >= bytes.len() {
            return value.to_string();
        }

        let Ok(hex) = std::str::from_utf8(&bytes[index + 1..index + 3]) else {
            return value.to_string();
        };
        let Ok(byte) = u8::from_str_radix(hex, 16) else {
            return value.to_string();
        };

        decoded.push(byte);
        index += 3;
    }

    String::from_utf8(decoded).unwrap_or_else(|_| value.to_string())
}

pub fn redact_url(raw_url: &str) -> String {
    let bytes = raw_url.as_bytes();
    let mut redacted = String::with_capacity(raw_url.len());
    let mut cursor = 0usize;
    let mut index = 0usize;

    while index < bytes.len() {
        if !matches!(bytes[index], b'?' | b'&') {
            index += 1;
            continue;
        }

        redacted.push_str(&raw_url[cursor..index]);
        redacted.push(bytes[index] as char);

        let name_start = index + 1;
        let mut scan = name_start;

        while scan < bytes.len() && !matches!(bytes[scan], b'=' | b'&' | b'#') {
            scan += 1;
        }

        let has_pair = scan < bytes.len() && bytes[scan] == b'=' && scan > name_start;

        if !has_pair {
            cursor = name_start;
            index = name_start;
            continue;
        }

        let name = &raw_url[name_start..scan];
        let value_start = scan + 1;
        let mut value_end = value_start;

        while value_end < bytes.len() && !matches!(bytes[value_end], b'&' | b'#') {
            value_end += 1;
        }

        redacted.push_str(name);
        redacted.push('=');

        if is_sensitive_url_param(&decode_uri_component(name)) {
            redacted.push_str(REDACTION_SENTINEL);
        } else {
            redacted.push_str(&raw_url[value_start..value_end]);
        }

        index = value_end;
        cursor = value_end;
    }

    redacted.push_str(&raw_url[cursor..]);
    redacted
}

pub fn redact_headers(headers: Option<&Value>) -> Value {
    let mut redacted = Map::new();
    let Some(entries) = headers.and_then(Value::as_object) else {
        return Value::Object(redacted);
    };

    for (name, value) in entries {
        if is_sensitive_header(name) {
            redacted.insert(name.clone(), json!(REDACTION_SENTINEL));
            continue;
        }

        let text = match value {
            Value::String(text) => text.clone(),
            other => serde_json::to_string(other).unwrap_or_default(),
        };

        redacted.insert(name.clone(), Value::String(text));
    }

    Value::Object(redacted)
}

pub fn redact_body_tree(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(redact_body_tree).collect()),
        Value::Object(entries) => {
            let mut redacted = Map::new();

            for (key, nested) in entries {
                if is_sensitive_body_key(key) {
                    redacted.insert(key.clone(), json!(REDACTION_SENTINEL));
                    continue;
                }

                redacted.insert(key.clone(), redact_body_tree(nested));
            }

            Value::Object(redacted)
        }
        other => other.clone(),
    }
}

pub fn redact_json_body_string(body: &str) -> String {
    if body.is_empty() {
        return body.to_string();
    }

    let Ok(parsed) = serde_json::from_str::<Value>(body) else {
        return body.to_string();
    };

    if parsed.is_null() || !(parsed.is_object() || parsed.is_array()) {
        return body.to_string();
    }

    serde_json::to_string(&redact_body_tree(&parsed)).unwrap_or_else(|_| body.to_string())
}

fn stringify_body(body: &Value) -> Option<String> {
    match body {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        Value::Object(_) | Value::Array(_) => Some(
            serde_json::to_string(&redact_body_tree(body)).unwrap_or_else(|_| js_to_string(body)),
        ),
        other => Some(js_to_string(other)),
    }
}

pub struct SerializedBody {
    pub body: String,
    pub original_bytes: usize,
    pub truncated: bool,
}

pub fn serialize_body(body: Option<&Value>) -> Option<SerializedBody> {
    let serialized = body.and_then(stringify_body)?;
    let redacted = match body {
        Some(Value::String(_)) => redact_json_body_string(&serialized),
        _ => serialized,
    };
    let cut = truncate_string_to_utf8_byte_budget(&redacted, HTTP_BODY_MAX_BYTES);

    Some(SerializedBody {
        body: cut.value,
        original_bytes: cut.original_bytes,
        truncated: cut.truncated,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct HttpRequestPlan {
    pub method: String,
    pub url: String,
    pub headers: Value,
    pub body: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct HttpToolOutput {
    pub success: bool,
    pub result: Option<Value>,
    pub error: Option<Value>,
    pub status: Option<i64>,
    pub status_text: Option<String>,
    pub headers: Option<Value>,
}

fn insert_if_some(entries: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if let Some(value) = value {
        entries.insert(key.to_string(), value);
    }
}

pub fn http_request_plan(
    step: &Value,
    context: &Value,
) -> Result<HttpRequestPlan, WorkflowStepExecutorError> {
    if step_type_of(step) != Some(WorkflowActionType::HttpRequest) {
        return Err(WorkflowStepExecutorError::new(
            "Step is not an HTTP request action",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let input = resolve_step_input(step, context);

    Ok(HttpRequestPlan {
        method: input
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("GET")
            .to_string(),
        url: input
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        headers: input.get("headers").cloned().unwrap_or(Value::Null),
        body: input.get("body").cloned().filter(|value| !value.is_null()),
    })
}

pub fn build_http_request_step_log(
    plan: &HttpRequestPlan,
    output: &HttpToolOutput,
    duration_ms: i64,
) -> Value {
    let request_body = serialize_body(plan.body.as_ref());
    let response_body = serialize_body(output.result.as_ref());

    let has_response_metadata = output.status.is_some()
        || output
            .headers
            .as_ref()
            .and_then(Value::as_object)
            .is_some_and(|headers| !headers.is_empty())
        || response_body.is_some();

    let mut request = Map::new();
    request.insert(String::from("method"), json!(plan.method));
    request.insert(String::from("url"), json!(redact_url(&plan.url)));
    request.insert(String::from("headers"), redact_headers(Some(&plan.headers)));
    insert_if_some(
        &mut request,
        "body",
        request_body.as_ref().map(|body| json!(body.body)),
    );
    insert_if_some(
        &mut request,
        "bodyBytes",
        request_body.as_ref().map(|body| json!(body.original_bytes)),
    );
    request.insert(
        String::from("bodyTruncated"),
        json!(request_body.is_some_and(|body| body.truncated)),
    );

    let mut details = Map::new();
    details.insert(String::from("type"), json!("HTTP_REQUEST"));
    details.insert(String::from("request"), Value::Object(request));

    if has_response_metadata {
        let mut response = Map::new();
        response.insert(String::from("status"), json!(output.status.unwrap_or(0)));
        insert_if_some(
            &mut response,
            "statusText",
            output
                .status_text
                .as_ref()
                .map(|text| Value::String(text.clone())),
        );
        response.insert(
            String::from("headers"),
            redact_headers(output.headers.as_ref()),
        );
        insert_if_some(
            &mut response,
            "body",
            response_body.as_ref().map(|body| json!(body.body)),
        );
        insert_if_some(
            &mut response,
            "bodyBytes",
            response_body
                .as_ref()
                .map(|body| json!(body.original_bytes)),
        );
        response.insert(
            String::from("bodyTruncated"),
            json!(response_body.is_some_and(|body| body.truncated)),
        );
        details.insert(String::from("response"), Value::Object(response));
    }

    insert_if_some(
        &mut details,
        "error",
        output.error.as_ref().map(redact_error_value),
    );
    details.insert(String::from("durationMs"), json!(duration_ms));

    let mut log = Map::new();
    log.insert(String::from("details"), Value::Object(details));
    log.insert(String::from("entries"), Value::Array(Vec::new()));
    log.insert(String::from("sizeBytes"), json!(0));

    Value::Object(log)
}

pub fn redact_error_value(error: &Value) -> Value {
    match error {
        Value::String(text) => Value::String(redact_json_body_string(text)),
        Value::Null => Value::Null,
        other => Value::String(
            serde_json::to_string(&redact_body_tree(other)).unwrap_or_else(|_| js_to_string(other)),
        ),
    }
}

pub fn http_action_output(output: &HttpToolOutput) -> ActionOutput {
    if output.success {
        return ActionOutput {
            result: output.result.clone(),
            ..ActionOutput::default()
        };
    }

    ActionOutput {
        result: output.result.clone(),
        error: Some(
            output
                .error
                .as_ref()
                .and_then(error_text)
                .unwrap_or_else(|| "HTTP request failed".to_string()),
        ),
        ..ActionOutput::default()
    }
}

pub fn json_is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number
            .as_f64()
            .is_some_and(|number| number != 0.0 && !number.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

pub fn http_failure_error(body: Option<&Value>) -> Value {
    match body.filter(|value| json_is_truthy(value)) {
        Some(value) => value.clone(),
        None => Value::String(String::from("HTTP request failed")),
    }
}

pub fn error_text(error: &Value) -> Option<String> {
    match error {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RecordRequest {
    Find {
        object_name: String,
        filter: Option<Value>,
        order_by: Option<Value>,
        limit: Option<usize>,
        offset: Option<i64>,
    },
    Create {
        object_name: String,
        record: Map<String, Value>,
    },
    Update {
        object_name: String,
        record_id: String,
        record: Map<String, Value>,
        fields_to_update: Option<Vec<String>>,
    },
    Upsert {
        object_name: String,
        record: Map<String, Value>,
    },
    Delete {
        object_name: String,
        record_id: String,
    },
}

pub fn parse_finite_number_input(value: Option<&Value>) -> Option<f64> {
    match value {
        None => None,
        Some(Value::Null) => None,
        Some(Value::String(text)) => {
            let trimmed = text.trim();

            if trimmed.is_empty() {
                return None;
            }

            trimmed
                .parse::<f64>()
                .ok()
                .filter(|number| number.is_finite())
        }
        Some(Value::Number(number)) => number.as_f64().filter(|value| value.is_finite()),
        Some(_) => None,
    }
}

pub fn resolve_limit_input(value: Option<&Value>) -> Option<usize> {
    let parsed = parse_finite_number_input(value)?;

    Some(
        parsed
            .max(0f64)
            .floor()
            .clamp(1.0, QUERY_MAX_RECORDS as f64) as usize,
    )
}

pub fn resolve_offset_input(value: Option<&Value>) -> Option<i64> {
    let parsed = parse_finite_number_input(value)?;

    Some(parsed.floor().max(0f64) as i64)
}

pub fn is_record_filter_value_valid(operand: &str, value: Option<&Value>) -> bool {
    if OPERANDS_WITHOUT_VALUE.contains(&operand) {
        return true;
    }

    match value {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.is_empty() && text != "[]",
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::Object(entries)) => !entries.is_empty(),
        Some(other) => !other.is_null(),
    }
}

fn empty_value_message(field_metadata_id: &str, operand: &str) -> String {
    format!(
        "Filter condition has an empty value after variable resolution. This likely means a workflow variable could not be resolved. Filter field: {field_metadata_id}, operand: {operand}"
    )
}

fn missing_field_message(field_metadata_id: &str) -> String {
    format!("Filter references a field that no longer exists. Filter field: {field_metadata_id}")
}

pub fn record_filter_to_gql(
    record_filters: &[Value],
    record_filter_groups: &[Value],
    field_names: &HashMap<String, String>,
) -> Result<Option<Value>, WorkflowStepExecutorError> {
    for filter in record_filters {
        let operand = filter
            .get("operand")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let field_metadata_id = filter
            .get("fieldMetadataId")
            .and_then(Value::as_str)
            .unwrap_or_default();

        if !is_record_filter_value_valid(operand, filter.get("value")) {
            return Err(WorkflowStepExecutorError::invalid_step_input(
                empty_value_message(field_metadata_id, operand),
            ));
        }

        if !field_names.contains_key(field_metadata_id) {
            return Err(WorkflowStepExecutorError::invalid_step_input(
                missing_field_message(field_metadata_id),
            ));
        }
    }

    let mut clauses: Vec<Value> = Vec::new();

    for filter in record_filters
        .iter()
        .filter(|filter| filter.get("recordFilterGroupId").is_none_or(Value::is_null))
    {
        if let Some(clause) = single_filter_clause(filter, field_names)? {
            clauses.push(clause);
        }
    }

    let grouped = filter_groups_clause(record_filters, record_filter_groups, field_names)?;

    if let Some(grouped) = grouped {
        clauses.push(grouped);
    }

    match clauses.len() {
        0 if record_filters.is_empty() && record_filter_groups.is_empty() => Ok(None),
        0 => Err(WorkflowStepExecutorError::invalid_step_input(
            FILTER_UNRESOLVED_MESSAGE,
        )),
        1 => Ok(clauses.into_iter().next()),
        _ => Ok(Some(json!({ "and": clauses }))),
    }
}

fn filter_groups_clause(
    record_filters: &[Value],
    record_filter_groups: &[Value],
    field_names: &HashMap<String, String>,
) -> Result<Option<Value>, WorkflowStepExecutorError> {
    if record_filter_groups.is_empty() {
        return Ok(None);
    }

    let roots = record_filter_groups
        .iter()
        .filter(|group| {
            group
                .get("parentRecordFilterGroupId")
                .is_none_or(Value::is_null)
        })
        .cloned()
        .collect::<Vec<Value>>();

    if roots.is_empty() {
        return Err(WorkflowStepExecutorError::invalid_step_input(
            FILTER_UNRESOLVED_MESSAGE,
        ));
    }

    let mut clauses = Vec::new();

    for root in roots {
        if let Some(clause) = group_clause(
            root.get("id").and_then(Value::as_str).unwrap_or_default(),
            record_filters,
            record_filter_groups,
            field_names,
        )? {
            clauses.push(clause);
        }
    }

    match clauses.len() {
        0 => Ok(None),
        1 => Ok(clauses.into_iter().next()),
        _ => Ok(Some(json!({ "and": clauses }))),
    }
}

fn group_clause(
    group_id: &str,
    record_filters: &[Value],
    record_filter_groups: &[Value],
    field_names: &HashMap<String, String>,
) -> Result<Option<Value>, WorkflowStepExecutorError> {
    let operator = record_filter_groups
        .iter()
        .find(|group| group.get("id").and_then(Value::as_str) == Some(group_id))
        .and_then(|group| group.get("logicalOperator"))
        .and_then(Value::as_str)
        .unwrap_or("AND")
        .to_ascii_uppercase();

    let mut clauses = Vec::new();

    for filter in record_filters.iter().filter(|filter| {
        filter.get("recordFilterGroupId").and_then(Value::as_str) == Some(group_id)
    }) {
        if let Some(clause) = single_filter_clause(filter, field_names)? {
            clauses.push(clause);
        }
    }

    for child in record_filter_groups.iter().filter(|group| {
        group
            .get("parentRecordFilterGroupId")
            .and_then(Value::as_str)
            == Some(group_id)
    }) {
        let child_id = child.get("id").and_then(Value::as_str).unwrap_or_default();

        if let Some(clause) =
            group_clause(child_id, record_filters, record_filter_groups, field_names)?
        {
            clauses.push(clause);
        }
    }

    match clauses.len() {
        0 => Ok(None),
        1 => Ok(clauses.into_iter().next()),
        _ if operator == "OR" => Ok(Some(json!({ "or": clauses }))),
        _ => Ok(Some(json!({ "and": clauses }))),
    }
}

fn single_filter_clause(
    filter: &Value,
    field_names: &HashMap<String, String>,
) -> Result<Option<Value>, WorkflowStepExecutorError> {
    let field_metadata_id = filter
        .get("fieldMetadataId")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let operand = filter
        .get("operand")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let Some(field_name) = field_names.get(field_metadata_id) else {
        return Err(WorkflowStepExecutorError::invalid_step_input(
            missing_field_message(field_metadata_id),
        ));
    };

    let sub_field = filter
        .get("compositeFieldSubFieldName")
        .and_then(Value::as_str);
    let key = match sub_field {
        Some(sub_field) => format!("{field_name}.{sub_field}"),
        None => field_name.clone(),
    };
    let value = filter.get("value").cloned().unwrap_or(Value::Null);

    let clause = match operand {
        "IS" => json!({ key: { "eq": value } }),
        "IS_NOT" => json!({ key: { "neq": value } }),
        "IN" => json!({ key: { "in": as_array(&value) } }),
        "NIN" | "NOT_IN" => json!({ key: { "nin": as_array(&value) } }),
        "LESS_THAN" | "IS_BEFORE" => json!({ key: { "lt": value } }),
        "LESS_THAN_OR_EQUAL" => json!({ key: { "lte": value } }),
        "GREATER_THAN" | "IS_AFTER" => json!({ key: { "gt": value } }),
        "GREATER_THAN_OR_EQUAL" => json!({ key: { "gte": value } }),
        "CONTAINS" => json!({ key: { "ilike": contains_pattern(&value) } }),
        "DOES_NOT_CONTAIN" => json!({ "not": { key: { "ilike": contains_pattern(&value) } } }),
        "STARTS_WITH" => json!({ key: { "ilike": format!("{}%", prefix_text(&value)) } }),
        "ENDS_WITH" => json!({ key: { "ilike": format!("%{}", prefix_text(&value)) } }),
        "IS_EMPTY" | "IS_NULL" => json!({ key: { "is": "NULL" } }),
        "IS_NOT_EMPTY" | "IS_NOT_NULL" => json!({ key: { "is": "NOT_NULL" } }),
        other => {
            return Err(WorkflowStepExecutorError::invalid_step_input(format!(
                "Filter could not be computed: unknown operand {other}"
            )))
        }
    };

    Ok(Some(clause))
}

fn as_array(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.clone()),
        Value::Null => Value::Array(Vec::new()),
        other => Value::Array(vec![other.clone()]),
    }
}

fn contains_pattern(value: &Value) -> String {
    format!("%{}%", escape_like(&prefix_text(value)))
}

fn prefix_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => js_to_string(other),
    }
}

fn escape_like(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for character in text.chars() {
        if matches!(character, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(character);
    }

    escaped
}

pub fn record_sorts_to_order_by(
    record_sorts: &[Value],
    field_names: &HashMap<String, String>,
) -> Result<Option<Value>, WorkflowStepExecutorError> {
    if record_sorts.is_empty() {
        return Ok(None);
    }

    let mut order_by = Map::new();

    for sort in record_sorts {
        let field_metadata_id = sort
            .get("fieldMetadataId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let direction = sort
            .get("direction")
            .and_then(Value::as_str)
            .unwrap_or("ASC")
            .to_ascii_uppercase();
        let Some(field_name) = field_names.get(field_metadata_id) else {
            return Err(WorkflowStepExecutorError::invalid_step_input(format!(
                "Sort could not be computed: field {field_metadata_id} does not exist"
            )));
        };

        if !matches!(direction.as_str(), "ASC" | "DESC") {
            return Err(WorkflowStepExecutorError::invalid_step_input(format!(
                "Sort could not be computed: unknown direction {direction}"
            )));
        }

        let sub_field = sort
            .get("compositeFieldSubFieldName")
            .and_then(Value::as_str);
        let key = match sub_field {
            Some(sub_field) => format!("{field_name}.{sub_field}"),
            None => field_name.clone(),
        };

        order_by.insert(key, Value::String(direction));
    }

    Ok(Some(Value::Object(order_by)))
}

fn object_record(input: &Value) -> Map<String, Value> {
    input
        .get("objectRecord")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default()
}

fn object_name(input: &Value) -> Option<String> {
    input
        .get("objectName")
        .and_then(Value::as_str)
        .map(str::to_string)
        .filter(|name| !name.is_empty())
}

pub fn record_request(
    expected: WorkflowActionType,
    step: &Value,
    context: &Value,
    field_names: &HashMap<String, String>,
) -> Result<RecordRequest, WorkflowStepExecutorError> {
    let kind = step_type_of(step).ok_or_else(|| {
        WorkflowStepExecutorError::new(
            "Step has no action type",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )
    })?;

    if kind != expected {
        let message = match expected {
            WorkflowActionType::FindRecords => FIND_NOT_A_FIND_ACTION,
            WorkflowActionType::UpdateRecord => UPDATE_NOT_AN_UPDATE_ACTION,
            WorkflowActionType::UpsertRecord => UPSERT_NOT_AN_UPSERT_ACTION,
            WorkflowActionType::DeleteRecord => DELETE_NOT_A_DELETE_ACTION,
            other => other.as_str(),
        };

        return Err(WorkflowStepExecutorError::new(
            message,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let input = resolve_step_input(step, context);

    match kind {
        WorkflowActionType::CreateRecord => Ok(RecordRequest::Create {
            object_name: object_name(&input).ok_or_else(|| {
                WorkflowStepExecutorError::invalid_step_input(
                    "Failed to create: Object name is required",
                )
            })?,
            record: object_record(&input),
        }),
        WorkflowActionType::UpdateRecord => {
            let record_id = input
                .get("objectRecordId")
                .and_then(Value::as_str)
                .unwrap_or_default();

            if !is_valid_uuid(record_id) || object_name(&input).is_none() {
                return Err(WorkflowStepExecutorError::invalid_step_input(
                    UPDATE_MISSING_RECORD_MESSAGE,
                ));
            }

            let record = object_record(&input);
            let fields_to_update =
                input
                    .get("fieldsToUpdate")
                    .and_then(Value::as_array)
                    .map(|fields| {
                        fields
                            .iter()
                            .filter_map(Value::as_str)
                            .filter(|field| record.contains_key(*field))
                            .map(str::to_string)
                            .collect::<Vec<String>>()
                    });

            if fields_to_update.as_ref().is_some_and(Vec::is_empty) {
                return Err(WorkflowStepExecutorError::invalid_step_input(
                    UPDATE_NO_FIELDS_MESSAGE,
                ));
            }

            Ok(RecordRequest::Update {
                object_name: object_name(&input).unwrap_or_default(),
                record_id: record_id.to_string(),
                record,
                fields_to_update,
            })
        }
        WorkflowActionType::UpsertRecord => {
            if object_name(&input).is_none() {
                return Err(WorkflowStepExecutorError::invalid_step_input(
                    UPSERT_MISSING_OBJECT_MESSAGE,
                ));
            }

            Ok(RecordRequest::Upsert {
                object_name: object_name(&input).unwrap_or_default(),
                record: object_record(&input),
            })
        }
        WorkflowActionType::DeleteRecord => {
            let record_id = input
                .get("objectRecordId")
                .and_then(Value::as_str)
                .unwrap_or_default();

            if !is_valid_uuid(record_id) || object_name(&input).is_none() {
                return Err(WorkflowStepExecutorError::invalid_step_input(
                    DELETE_MISSING_RECORD_MESSAGE,
                ));
            }

            Ok(RecordRequest::Delete {
                object_name: object_name(&input).unwrap_or_default(),
                record_id: record_id.to_string(),
            })
        }
        WorkflowActionType::FindRecords => {
            let object_name = object_name(&input).ok_or_else(|| {
                WorkflowStepExecutorError::invalid_step_input(
                    "Failed to find records: Object name is required",
                )
            })?;
            let filter = input.get("filter");
            let record_filters = filter
                .and_then(|filter| filter.get("recordFilters"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let record_filter_groups = filter
                .and_then(|filter| filter.get("recordFilterGroups"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let computed =
                record_filter_to_gql(&record_filters, &record_filter_groups, field_names)?;
            let record_sorts = input
                .get("orderBy")
                .and_then(|order| order.get("recordSorts"))
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let order_by = record_sorts_to_order_by(&record_sorts, field_names)?;

            Ok(RecordRequest::Find {
                object_name,
                filter: computed,
                order_by,
                limit: resolve_limit_input(input.get("limit")),
                offset: resolve_offset_input(input.get("offset")),
            })
        }
        other => Err(WorkflowStepExecutorError::new(
            format!("{} is not a record action", other.as_str()),
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )),
    }
}

pub fn find_records_output(records: Vec<Value>, total_count: i64) -> ActionOutput {
    let mut result = Map::new();

    if let Some(first) = records.first() {
        result.insert(String::from("first"), first.clone());
    }

    result.insert(String::from("all"), Value::Array(records));
    result.insert(String::from("totalCount"), json!(total_count));

    ActionOutput::success(Value::Object(result))
}

pub fn record_mutation_output(record: Value) -> ActionOutput {
    ActionOutput::success(record)
}

pub fn empty_action_output() -> ActionOutput {
    ActionOutput::success(json!({}))
}

pub fn filter_action_output(matches: bool) -> ActionOutput {
    ActionOutput::stopped(json!({ "status": if matches { "SUCCESS" } else { "STOPPED" } }))
}

pub fn if_else_action_output(matching_branch_id: Option<String>) -> ActionOutput {
    let mut result = Map::new();

    if let Some(branch_id) = matching_branch_id {
        result.insert(String::from("matchingBranchId"), Value::String(branch_id));
    }

    ActionOutput::success(Value::Object(result))
}

pub fn iterator_action_output(
    current_item_index: i64,
    current_item: Value,
    has_processed_all_items: bool,
) -> ActionOutput {
    ActionOutput::success(json!({
        "currentItemIndex": current_item_index,
        "currentItem": current_item,
        "hasProcessedAllItems": has_processed_all_items,
    }))
}

pub const DELAY_NOT_A_DELAY_ACTION: &str = "Step is not a delay action";
pub const DELAY_SCHEDULED_DATE_REQUIRED_MESSAGE: &str =
    "Scheduled date time is required for scheduled date delay";
pub const DELAY_SCHEDULED_DATE_IN_PAST_MESSAGE: &str = "Scheduled date cannot be in the past";
pub const DELAY_DURATION_REQUIRED_MESSAGE: &str = "Duration is required for duration delay";
pub const DELAY_INVALID_TYPE_MESSAGE: &str = "Invalid delay type";
pub const DELAY_INVALID_TIME_VALUE_MESSAGE: &str = "Invalid time value";
pub const DELAY_SCHEDULED_DATE_TYPE: &str = "SCHEDULED_DATE";
pub const DELAY_DURATION_TYPE: &str = "DURATION";
pub const WAIT_CALLBACK_TYPE: &str = "CALLBACK";
pub const WAIT_TIME_TYPE: &str = "TIME";

const JS_DATE_MAX_EPOCH_MS: f64 = 8_640_000_000_000_000.0;

pub fn js_date_to_epoch_ms(value: &Value) -> Option<i64> {
    match value {
        Value::String(raw) => match DateTime::parse_from_rfc3339(raw.as_str()) {
            Ok(parsed) => Some(parsed.timestamp_millis()),
            Err(_) => NaiveDate::parse_from_str(raw.as_str(), "%Y-%m-%d")
                .ok()
                .map(|date| date.and_time(NaiveTime::MIN).and_utc().timestamp_millis()),
        },
        Value::Number(number) => number
            .as_f64()
            .filter(|value| value.is_finite() && value.abs() <= JS_DATE_MAX_EPOCH_MS)
            .map(f64::trunc)
            .map(|value| value as i64),
        _ => None,
    }
}

pub fn delay_action_output(
    step: &Value,
    context: &Value,
    now_ms: i64,
) -> Result<ActionOutput, WorkflowStepExecutorError> {
    if step_type_of(step) != Some(WorkflowActionType::Delay) {
        return Err(WorkflowStepExecutorError::new(
            DELAY_NOT_A_DELAY_ACTION,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let input = resolve_step_input(step, context);
    let delay_type = input
        .get("delayType")
        .and_then(Value::as_str)
        .unwrap_or_default();

    let delay_in_ms = match delay_type {
        DELAY_SCHEDULED_DATE_TYPE => {
            let scheduled = input.get("scheduledDateTime");

            if !scheduled.is_some_and(json_is_truthy) {
                return Err(WorkflowStepExecutorError::invalid_step_input(
                    DELAY_SCHEDULED_DATE_REQUIRED_MESSAGE,
                ));
            }

            match scheduled.and_then(js_date_to_epoch_ms) {
                Some(resume_at) => resume_at.saturating_sub(now_ms),
                None => return Ok(suspended_invalid_time_value()),
            }
        }
        DELAY_DURATION_TYPE => {
            let duration = input.get("duration");

            if !duration.is_some_and(json_is_truthy) {
                return Err(WorkflowStepExecutorError::invalid_step_input(
                    DELAY_DURATION_REQUIRED_MESSAGE,
                ));
            }

            compute_workflow_duration_in_ms(duration.unwrap_or(&Value::Null))?.trunc() as i64
        }
        _ => {
            return Err(WorkflowStepExecutorError::invalid_step_input(
                DELAY_INVALID_TYPE_MESSAGE,
            ));
        }
    };

    if delay_in_ms < 0 {
        return Err(WorkflowStepExecutorError::invalid_step_input(
            DELAY_SCHEDULED_DATE_IN_PAST_MESSAGE,
        ));
    }

    let mut wait = Map::new();

    wait.insert(
        String::from("type"),
        Value::String(String::from(WAIT_TIME_TYPE)),
    );
    wait.insert(
        String::from("resumeAt"),
        Value::String(iso_from_epoch_ms(now_ms.saturating_add(delay_in_ms))),
    );

    Ok(ActionOutput::suspended(Value::Object(wait)))
}

fn suspended_invalid_time_value() -> ActionOutput {
    ActionOutput::system_failure(DELAY_INVALID_TIME_VALUE_MESSAGE)
}

pub fn form_action_output() -> ActionOutput {
    let mut wait = Map::new();

    wait.insert(
        String::from("type"),
        Value::String(String::from(WAIT_CALLBACK_TYPE)),
    );

    ActionOutput::suspended(Value::Object(wait))
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EmailPlan {
    pub mode: &'static str,
    pub connected_account_id: Option<String>,
    pub from_handle: Option<String>,
    pub to: Option<String>,
    pub cc: Option<String>,
    pub bcc: Option<String>,
    pub subject: String,
    pub body: String,
    pub in_reply_to: Option<String>,
    pub files: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct EmailToolOutput {
    pub success: bool,
    pub result: Option<Value>,
    pub error: Option<String>,
}

fn is_non_empty_string(value: Option<&Value>) -> bool {
    value
        .and_then(Value::as_str)
        .is_some_and(|text| !text.is_empty())
}

pub fn parse_comma_separated_emails(value: Option<&str>) -> Vec<String> {
    match value {
        Some(raw) => raw
            .split(',')
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(str::to_string)
            .collect(),
        None => Vec::new(),
    }
}

pub fn is_valid_email_address(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };

    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || !domain.contains('.')
        || value.chars().any(char::is_whitespace)
    {
        return false;
    }

    domain
        .split('.')
        .all(|label| !label.is_empty() && label.ends_with(|c: char| c.is_alphanumeric()))
}

pub fn recipients_error(to: &[String], cc: &[String], bcc: &[String]) -> Option<String> {
    let all = to
        .iter()
        .chain(cc.iter())
        .chain(bcc.iter())
        .collect::<Vec<_>>();

    if all.len() > MAX_EMAIL_RECIPIENTS {
        return Some(format!(
            "Too many recipients: {}. Maximum allowed is {}.",
            all.len(),
            MAX_EMAIL_RECIPIENTS
        ));
    }

    let invalid = all
        .into_iter()
        .filter(|email| !is_valid_email_address(email))
        .map(String::from)
        .collect::<Vec<String>>();

    if invalid.is_empty() {
        return None;
    }

    Some(format!("Invalid email addresses: {}", invalid.join(", ")))
}

pub fn resolve_email_files(files: Option<&Value>, context: &Value) -> Vec<Value> {
    let resolved = files
        .map(|value| resolve_input(value, context).unwrap_or_null())
        .unwrap_or(Value::Null);
    let entries = match resolved.as_array() {
        Some(list) => list
            .iter()
            .flat_map(|entry| match entry.as_array() {
                Some(nested) => nested.clone(),
                None => vec![entry.clone()],
            })
            .collect::<Vec<Value>>(),
        None => return Vec::new(),
    };

    entries
        .iter()
        .filter_map(|entry| {
            let attachment = entry.as_object()?;
            let has_id = attachment.contains_key("id");
            let id = if has_id {
                attachment.get("id")
            } else {
                attachment.get("fileId")
            };

            if !is_non_empty_string(id) {
                return None;
            }

            let id = id?.as_str()?;
            let name = if has_id {
                attachment
                    .get("name")
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_default()
            } else {
                let label = attachment
                    .get("label")
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty());
                let extension = attachment
                    .get("extension")
                    .and_then(Value::as_str)
                    .filter(|text| !text.is_empty());

                [label, extension]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<&str>>()
                    .join("")
            };

            Some(json!({
                "id": id,
                "name": if name.is_empty() { id.to_string() } else { name.to_string() },
            }))
        })
        .collect()
}

pub fn email_plan(
    expected: WorkflowActionType,
    step: &Value,
    context: &Value,
) -> Result<EmailPlan, WorkflowStepExecutorError> {
    let kind = step_type_of(step).ok_or_else(|| {
        WorkflowStepExecutorError::new(
            "Step has no action type",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )
    });

    match kind {
        Ok(kind) if kind == expected => {}
        Ok(WorkflowActionType::SendEmail) => {
            return Err(WorkflowStepExecutorError::new(
                SEND_NOT_A_SEND_EMAIL_ACTION,
                WorkflowStepExecutorErrorCode::InvalidStepType,
            ))
        }
        Ok(_) => {
            return Err(WorkflowStepExecutorError::new(
                DRAFT_NOT_A_DRAFT_EMAIL_ACTION,
                WorkflowStepExecutorErrorCode::InvalidStepType,
            ))
        }
        Err(error) => return Err(error),
    }

    let mode = if expected == WorkflowActionType::DraftEmail {
        "DRAFT"
    } else {
        "SEND"
    };

    let raw_input = match step_settings_input(step) {
        Some(input) => input.clone(),
        None => Value::Object(Map::new()),
    };
    let raw_body = raw_input.get("body").and_then(Value::as_str);
    let files = resolve_email_files(raw_input.get("files"), context);
    let mut input_without_body = raw_input.as_object().cloned().unwrap_or_default();

    input_without_body.remove("body");

    let mut resolved = resolve_input(&Value::Object(input_without_body), context)
        .unwrap_or_null()
        .as_object()
        .cloned()
        .unwrap_or_default();
    let document = match raw_body {
        Some(body) if !body.trim().is_empty() => match resolve_email_body(body, context) {
            Ok(document) => document,
            Err(error) => {
                return Err(WorkflowStepExecutorError::new(
                    error,
                    WorkflowStepExecutorErrorCode::InvalidStepInput,
                ))
            }
        },
        _ => empty_email_document(),
    };

    resolved.insert(
        String::from("body"),
        Value::String(json_to_compact_string(&document)),
    );
    resolved.insert(String::from("files"), Value::Array(files.clone()));

    let resolved = Value::Object(resolved);
    let recipients = resolved.get("recipients");

    Ok(EmailPlan {
        mode,
        connected_account_id: read_string(resolved.get("connectedAccountId")),
        from_handle: read_string(resolved.get("fromHandle")),
        to: recipients.and_then(|value| read_string(value.get("to"))),
        cc: recipients.and_then(|value| read_string(value.get("cc"))),
        bcc: recipients.and_then(|value| read_string(value.get("bcc"))),
        subject: read_string(resolved.get("subject")).unwrap_or_default(),
        body: read_string(resolved.get("body")).unwrap_or_default(),
        in_reply_to: read_string(resolved.get("inReplyTo")),
        files,
    })
}

fn split_recipients(raw: Option<&String>) -> Value {
    match raw {
        Some(value) => Value::Array(
            value
                .split([';', ','])
                .map(str::trim)
                .filter(|entry| !entry.is_empty())
                .map(|entry| Value::String(entry.to_string()))
                .collect(),
        ),
        None => Value::Array(Vec::new()),
    }
}

fn output_string(output: &EmailToolOutput, key: &str) -> Option<String> {
    output
        .result
        .as_ref()
        .and_then(|result| result.get(key))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn output_number(output: &EmailToolOutput, key: &str) -> Option<f64> {
    output
        .result
        .as_ref()
        .and_then(|result| result.get(key))
        .and_then(Value::as_f64)
}

fn output_recipients(output: &EmailToolOutput, key: &str) -> Option<Value> {
    let values = output
        .result
        .as_ref()
        .and_then(|result| result.get(key))?
        .as_array()?;

    if values.iter().all(Value::is_string) {
        Some(Value::Array(values.clone()))
    } else {
        None
    }
}

fn pick_recipients(output: &EmailToolOutput, key: &str, input: Option<&String>) -> Value {
    match output_recipients(output, key) {
        Some(values) => values,
        None => split_recipients(input),
    }
}

pub fn build_email_step_log(plan: &EmailPlan, output: &EmailToolOutput, duration_ms: i64) -> Value {
    let to = pick_recipients(output, "recipients", plan.to.as_ref());
    let cc = pick_recipients(output, "ccRecipients", plan.cc.as_ref());
    let bcc = pick_recipients(output, "bccRecipients", plan.bcc.as_ref());
    let body_for_log = output_string(output, "sanitizedHtmlBody")
        .or_else(|| output_string(output, "plainTextBody"))
        .or_else(|| Some(plan.body.clone()));
    let preview = match body_for_log {
        Some(body) if !body.is_empty() => Some(truncate_string_to_utf8_byte_budget(
            &body,
            EMAIL_STEP_LOG_MAX_BODY_PREVIEW_BYTES,
        )),
        _ => None,
    };

    let mut recipients = Map::new();

    recipients.insert(String::from("to"), to);

    if cc.as_array().is_some_and(|values| !values.is_empty()) {
        recipients.insert(String::from("cc"), cc);
    }

    if bcc.as_array().is_some_and(|values| !values.is_empty()) {
        recipients.insert(String::from("bcc"), bcc);
    }

    let mut details = Map::new();

    details.insert(String::from("type"), json!("EMAIL"));
    details.insert(String::from("mode"), json!(plan.mode));
    details.insert(
        String::from("status"),
        json!(if output.success { "SUCCESS" } else { "ERROR" }),
    );
    details.insert(String::from("recipients"), Value::Object(recipients));
    details.insert(
        String::from("subject"),
        json!(output_string(output, "subject").unwrap_or_else(|| plan.subject.clone())),
    );
    insert_if_some(
        &mut details,
        "bodyPreview",
        preview.as_ref().map(|cut| Value::String(cut.value.clone())),
    );
    insert_if_some(
        &mut details,
        "bodyBytes",
        preview.as_ref().map(|cut| json!(cut.original_bytes)),
    );
    details.insert(
        String::from("bodyTruncated"),
        json!(preview.as_ref().is_some_and(|cut| cut.truncated)),
    );
    insert_if_some(
        &mut details,
        "connectedAccountId",
        output_string(output, "connectedAccountId")
            .or_else(|| plan.connected_account_id.clone())
            .map(Value::String),
    );
    insert_if_some(
        &mut details,
        "fromHandle",
        plan.from_handle.clone().map(Value::String),
    );
    insert_if_some(
        &mut details,
        "attachmentCount",
        output_number(output, "attachmentCount").map(|count| json!(count)),
    );
    insert_if_some(
        &mut details,
        "inReplyTo",
        plan.in_reply_to.clone().map(Value::String),
    );
    insert_if_some(
        &mut details,
        "error",
        output.error.clone().map(Value::String),
    );
    details.insert(String::from("durationMs"), json!(duration_ms));

    let mut log = Map::new();

    log.insert(String::from("details"), Value::Object(details));
    log.insert(String::from("entries"), Value::Array(Vec::new()));
    log.insert(String::from("sizeBytes"), json!(0));

    Value::Object(log)
}

pub fn email_action_output(output: &EmailToolOutput) -> ActionOutput {
    ActionOutput {
        result: output.result.clone(),
        error: output.error.clone(),
        ..ActionOutput::default()
    }
}

fn read_string(value: Option<&Value>) -> Option<String> {
    value.and_then(Value::as_str).map(str::to_string)
}

pub const WAIT_NOT_A_WAIT_ACTION: &str = "Step is not a wait for event action";
pub const WAIT_UNRESOLVED_RECORD_MESSAGE: &str = "The record to wait for resolved to no record";
pub const DURATION_NON_NEGATIVE_MESSAGE: &str = "Duration must be made of non-negative numbers";
pub const DURATION_ONE_YEAR_MESSAGE: &str = "Duration cannot exceed one year";
pub const WAIT_EVENT_SUFFIXES: [&str; 4] = ["created", "updated", "deleted", "upserted"];
pub const DURATION_PART_KEYS: [&str; 4] = ["days", "hours", "minutes", "seconds"];
pub const MAX_DURATION_IN_MS: f64 = 31_536_000_000.0;
pub const INVALID_JS_DATE: &str = "Invalid Date";

pub fn is_wait_event_name(event_name: &str) -> bool {
    let Some((object_name, event_suffix)) = event_name.split_once('.') else {
        return false;
    };

    if !WAIT_EVENT_SUFFIXES.contains(&event_suffix) {
        return false;
    }

    let mut characters = object_name.chars();

    characters
        .next()
        .is_some_and(|first| first.is_ascii_lowercase())
        && characters.all(|character| character.is_ascii_alphanumeric())
}

pub fn js_number_or_zero(value: Option<&Value>) -> f64 {
    match value {
        Some(value) if json_is_truthy(value) => js_to_number(value),
        _ => 0.0,
    }
}

pub fn iso_from_epoch_ms(epoch_ms: i64) -> String {
    match DateTime::<Utc>::from_timestamp_millis(epoch_ms) {
        Some(value) => value.to_rfc3339_opts(SecondsFormat::Millis, true),
        None => String::from(INVALID_JS_DATE),
    }
}

pub fn compute_workflow_duration_in_ms(duration: &Value) -> Result<f64, WorkflowStepExecutorError> {
    let parts = DURATION_PART_KEYS.map(|key| js_number_or_zero(duration.get(key)));

    if parts.iter().any(|part| !part.is_finite() || *part < 0.0) {
        return Err(WorkflowStepExecutorError::invalid_step_input(
            DURATION_NON_NEGATIVE_MESSAGE,
        ));
    }

    let duration_in_ms =
        (((parts[0] * 24.0 + parts[1]) * 60.0 + parts[2]) * 60.0 + parts[3]) * 1000.0;

    if duration_in_ms > MAX_DURATION_IN_MS {
        return Err(WorkflowStepExecutorError::invalid_step_input(
            DURATION_ONE_YEAR_MESSAGE,
        ));
    }

    Ok(duration_in_ms)
}

pub fn wait_for_event_action_output(
    step: &Value,
    context: &Value,
    now_ms: i64,
) -> Result<ActionOutput, WorkflowStepExecutorError> {
    if step_type_of(step) != Some(WorkflowActionType::WaitForEvent) {
        return Err(WorkflowStepExecutorError::new(
            WAIT_NOT_A_WAIT_ACTION,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let raw = step_settings_input(step).cloned().unwrap_or(Value::Null);
    let input = resolve_step_input(step, context);
    let declared_record = is_non_empty_string(raw.get("recordId"));
    let resolved_record = is_non_empty_string(input.get("recordId"));

    if declared_record && !resolved_record {
        return Err(WorkflowStepExecutorError::invalid_step_input(
            WAIT_UNRESOLVED_RECORD_MESSAGE,
        ));
    }

    let event_name = match input.get("eventName") {
        Some(value) => js_to_string(value),
        None => String::from("undefined"),
    };

    if !is_wait_event_name(&event_name) {
        return Err(WorkflowStepExecutorError::invalid_step_input(format!(
            "Invalid event to wait for: \"{event_name}\""
        )));
    }

    let mut wait = Map::new();

    wait.insert(String::from("type"), Value::String(String::from("EVENT")));
    wait.insert(String::from("eventName"), Value::String(event_name));

    if let Some(record_id) = input
        .get("recordId")
        .filter(|value| is_non_empty_string(Some(value)))
    {
        wait.insert(String::from("recordId"), record_id.clone());
    }

    if let Some(fields) = input
        .get("updatedFields")
        .filter(|value| value.as_array().is_some_and(|fields| !fields.is_empty()))
    {
        wait.insert(String::from("updatedFields"), fields.clone());
    }

    let timeout_in_ms = match input.get("timeout") {
        Some(value) if !value.is_null() => compute_workflow_duration_in_ms(value)?,
        _ => 0.0,
    };

    if timeout_in_ms > 0.0 {
        let expires_at_ms = now_ms.saturating_add(timeout_in_ms.trunc() as i64);

        wait.insert(
            String::from("expiresAt"),
            Value::String(iso_from_epoch_ms(expires_at_ms)),
        );
    }

    Ok(ActionOutput::suspended(Value::Object(wait)))
}

pub const PICK_NOT_A_PICK_ACTION: &str = "Step is not a pick record action";
pub const PICK_INVALID_INPUT_MESSAGE: &str = "Pick record action received invalid input";
pub const PICK_NO_CANDIDATES_MESSAGE: &str = "Pick record action has no candidate records";
pub const PICK_RECORDS_NOT_FOUND_MESSAGE: &str =
    "Pick record action could not find any of the candidate records";
pub const PICK_MISSING_LOAD_BALANCE_MESSAGE: &str =
    "Pick record action is missing its load balancing configuration";
pub const PICK_FAILED_TO_COUNT_MESSAGE: &str = "Pick record action failed to count related records";
pub const ROUND_ROBIN_STRATEGY: &str = "ROUND_ROBIN";
pub const LOAD_BALANCED_STRATEGY: &str = "LOAD_BALANCED";
pub const ROUND_ROBIN_CURSOR_TTL_SECONDS: i64 = 7_776_000;
pub const ROUND_ROBIN_CURSOR_KEY_PREFIX: &str = "nudge:module:workflow:pick-record:round-robin";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickRecordLoadBalance {
    pub object_name_singular: Option<String>,
    pub field_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PickRecordRequest {
    pub object_name: String,
    pub record_ids: Vec<Value>,
    pub strategy: Option<String>,
    pub load_balance: Option<PickRecordLoadBalance>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PickRecordPlan {
    Request(PickRecordRequest),
    StepError(&'static str),
}

pub fn pick_record_plan(
    step: &Value,
    context: &Value,
) -> Result<PickRecordPlan, WorkflowStepExecutorError> {
    let kind = step_type_of(step).ok_or_else(|| {
        WorkflowStepExecutorError::new(
            "Step has no action type",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )
    })?;

    if kind != WorkflowActionType::PickRecord {
        return Err(WorkflowStepExecutorError::new(
            PICK_NOT_A_PICK_ACTION,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let input = resolve_step_input(step, context);
    let object_name = input
        .get("objectName")
        .filter(|value| is_non_empty_string(Some(value)))
        .and_then(Value::as_str);
    let record_ids = input.get("recordIds").and_then(Value::as_array);
    let (object_name, record_ids) = match (object_name, record_ids) {
        (Some(object_name), Some(record_ids)) => (object_name, record_ids),
        _ => return Ok(PickRecordPlan::StepError(PICK_INVALID_INPUT_MESSAGE)),
    };

    if record_ids.is_empty() {
        return Ok(PickRecordPlan::StepError(PICK_NO_CANDIDATES_MESSAGE));
    }

    let record_ids = record_ids.to_vec();
    let load_balance = input
        .get("loadBalance")
        .filter(|value| !value.is_null())
        .map(|value| PickRecordLoadBalance {
            object_name_singular: read_string(value.get("objectNameSingular")),
            field_name: read_string(value.get("fieldName")),
        });

    Ok(PickRecordPlan::Request(PickRecordRequest {
        object_name: object_name.to_string(),
        record_ids,
        strategy: read_string(input.get("strategy")),
        load_balance,
    }))
}

pub fn record_id_text(record: &Value) -> String {
    match record.get("id") {
        Some(value) => js_to_string(value),
        None => String::from("undefined"),
    }
}

pub fn order_records_by_id(records: Vec<Value>) -> Vec<Value> {
    let mut ordered = records;

    ordered.sort_by_cached_key(record_id_text);
    ordered
}

pub fn least_loaded_index(candidate_ids: &[String], count_by_id: &HashMap<String, f64>) -> usize {
    let Some((first, rest)) = candidate_ids.split_first() else {
        return 0;
    };

    let mut least_loaded_index = 0_usize;
    let mut least_loaded_count = count_by_id.get(first).copied().unwrap_or(0.0);

    for (offset, candidate_id) in rest.iter().enumerate() {
        let candidate_count = count_by_id.get(candidate_id).copied().unwrap_or(0.0);

        if candidate_count < least_loaded_count {
            least_loaded_index = offset + 1;
            least_loaded_count = candidate_count;
        }
    }

    least_loaded_index
}

pub fn round_robin_index(next_cursor: i64, candidate_count: usize) -> usize {
    (next_cursor - 1).rem_euclid(candidate_count as i64) as usize
}

pub const CHAT_NOT_A_CHAT_ACTION: &str = "Step is not a send chat message action";
pub const CHAT_RECIPIENT_NOT_MEMBER_MESSAGE: &str = "Recipient must be a workspace member";
pub const CHAT_TEXT_REQUIRED_MESSAGE: &str = "Text is required";
pub const CHAT_CONVERSATION_KEY_REQUIRED_MESSAGE: &str =
    "A conversation key is required to share a conversation by key";
pub const CHAT_AWAITED_TOOL_CALL_MESSAGE: &str =
    "Send chat message cannot await a tool call in this build";
pub const CHAT_METADATA_MESSAGE: &str = "Workspace metadata could not be loaded";
pub const CONVERSATION_SCOPE_RUN: &str = "RUN";
pub const CONVERSATION_SCOPE_STEP: &str = "STEP";
pub const CONVERSATION_SCOPE_KEY: &str = "KEY";
pub const CONVERSATION_KEY_THREAD_PREFIX: &str = "key:";
pub const CHAT_ID_NAMESPACE: Uuid = Uuid::from_u128(0x6e756467655f77665f73746570735f31);

#[derive(Debug, Clone, PartialEq)]
pub struct SendChatMessageRequest {
    pub step_id: String,
    pub run_id: String,
    pub recipient_id: String,
    pub title: String,
    pub text: String,
    pub thread_key: String,
    pub idempotency_key: String,
    pub fallback_thread_key: String,
    pub tool_call: Option<Value>,
}

pub fn conversation_scope(conversation: Option<&Value>) -> Option<&str> {
    conversation
        .filter(|value| value.is_object())
        .and_then(|value| value.get("scope"))
        .and_then(Value::as_str)
}

pub fn build_step_execution_key(steps: &[Value], step_id: &str, context: &Value) -> String {
    let mut iteration_keys = steps
        .iter()
        .filter(|step| step_type_of(step) == Some(WorkflowActionType::Iterator))
        .filter_map(|iterator| {
            let initial = iterator
                .pointer("/settings/input/initialLoopStepIds")
                .and_then(Value::as_array)
                .map(|values| {
                    values
                        .iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect::<Vec<String>>()
                })
                .unwrap_or_default();

            if initial.is_empty() {
                return None;
            }

            let iterator_id = step_id_of(iterator);

            if !get_all_step_ids_in_loop(iterator_id, &initial, steps)
                .iter()
                .any(|id| id == step_id)
            {
                return None;
            }

            let index = context
                .get(iterator_id)
                .and_then(|result| result.get("currentItemIndex"))
                .and_then(Value::as_f64)
                .map(|index| index.trunc() as i64)
                .unwrap_or(0);

            Some(format!("{iterator_id}={index}"))
        })
        .collect::<Vec<String>>();

    iteration_keys.sort();

    let mut parts = Vec::with_capacity(iteration_keys.len() + 1);
    parts.push(step_id.to_string());
    parts.extend(iteration_keys);
    parts.join(":")
}

pub fn resolve_conversation_thread_key(
    conversation: Option<&Value>,
    default_scope: &str,
    workflow_run_id: &str,
    step_execution_key: &str,
) -> Result<String, WorkflowStepExecutorError> {
    let scope = conversation_scope(conversation).unwrap_or(default_scope);

    match scope {
        CONVERSATION_SCOPE_STEP => Ok(format!("{workflow_run_id}:{step_execution_key}")),
        CONVERSATION_SCOPE_KEY => {
            let key = conversation
                .and_then(|value| value.get("key"))
                .filter(|value| !value.is_null())
                .map(js_to_string)
                .unwrap_or_default();
            let key = key.trim();

            if key.is_empty() {
                return Err(WorkflowStepExecutorError::invalid_step_input(
                    CHAT_CONVERSATION_KEY_REQUIRED_MESSAGE,
                ));
            }

            Ok(format!("{CONVERSATION_KEY_THREAD_PREFIX}{key}"))
        }
        _ => Ok(workflow_run_id.to_string()),
    }
}

pub fn send_chat_message_plan(
    step: &Value,
    context: &Value,
    steps: &[Value],
    workflow_run_id: &str,
) -> Result<SendChatMessageRequest, WorkflowStepExecutorError> {
    let kind = step_type_of(step).ok_or_else(|| {
        WorkflowStepExecutorError::new(
            "Step has no action type",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )
    })?;

    if kind != WorkflowActionType::SendChatMessage {
        return Err(WorkflowStepExecutorError::new(
            CHAT_NOT_A_CHAT_ACTION,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let input = resolve_step_input(step, context);
    let recipient_id = input
        .get("workspaceMemberId")
        .and_then(Value::as_str)
        .filter(|value| is_valid_uuid(value))
        .ok_or_else(|| {
            WorkflowStepExecutorError::invalid_step_input(CHAT_RECIPIENT_NOT_MEMBER_MESSAGE)
        })?;
    let text = input
        .get("text")
        .filter(|value| is_non_empty_string(Some(value)))
        .and_then(Value::as_str)
        .ok_or_else(|| WorkflowStepExecutorError::invalid_step_input(CHAT_TEXT_REQUIRED_MESSAGE))?;
    let step_id = step_id_of(step);
    let execution_key = build_step_execution_key(steps, step_id, context);
    let conversation = input.get("conversation").filter(|value| value.is_object());
    let thread_key = resolve_conversation_thread_key(
        conversation,
        CONVERSATION_SCOPE_RUN,
        workflow_run_id,
        &execution_key,
    )?;
    let is_keyed = conversation_scope(conversation) == Some(CONVERSATION_SCOPE_KEY);
    let idempotency_key = if is_keyed {
        format!("{workflow_run_id}:{execution_key}")
    } else {
        execution_key
    };
    let title = read_string(input.get("title"))
        .filter(|value| !value.is_empty())
        .or_else(|| read_string(step.get("name")))
        .unwrap_or_default();
    let tool_call = input
        .get("toolCall")
        .filter(|value| value.is_object())
        .cloned();

    Ok(SendChatMessageRequest {
        step_id: step_id.to_string(),
        run_id: workflow_run_id.to_string(),
        recipient_id: recipient_id.to_string(),
        title,
        text: text.to_string(),
        fallback_thread_key: format!("{thread_key}:{workflow_run_id}:{step_id}"),
        thread_key,
        idempotency_key,
        tool_call,
    })
}

pub fn chat_thread_id(thread_key: &str) -> Uuid {
    Uuid::new_v5(&CHAT_ID_NAMESPACE, thread_key.as_bytes())
}

pub fn chat_message_id(thread_id: Uuid, idempotency_key: &str) -> Uuid {
    let seed = format!("{}:{idempotency_key}", thread_id.hyphenated());

    Uuid::new_v5(&CHAT_ID_NAMESPACE, seed.as_bytes())
}

pub fn chat_message_output(thread_id: Uuid) -> ActionOutput {
    ActionOutput::success(json!({ "threadId": thread_id.hyphenated().to_string() }))
}

pub fn chat_message_records(
    request: &SendChatMessageRequest,
) -> (Map<String, Value>, Map<String, Value>) {
    let thread_id = chat_thread_id(&request.thread_key);
    let message_id = chat_message_id(thread_id, &request.idempotency_key);
    let mut thread = Map::new();

    thread.insert(
        String::from("id"),
        json!(thread_id.hyphenated().to_string()),
    );
    thread.insert(String::from("subject"), json!(request.title));

    let mut message = Map::new();

    message.insert(
        String::from("id"),
        json!(message_id.hyphenated().to_string()),
    );
    message.insert(String::from("subject"), json!(request.title));
    message.insert(String::from("text"), json!(request.text));
    message.insert(
        String::from("messageThreadId"),
        json!(thread_id.hyphenated().to_string()),
    );

    (thread, message)
}

pub const CALENDAR_NOT_A_CALENDAR_ACTION: &str = "Step is not a create-calendar-event action";
pub const CALENDAR_TITLE_REQUIRED_MESSAGE: &str = "A title is required to create a calendar event";
pub const CALENDAR_ALL_DAY_DATE_SHAPE_MESSAGE: &str =
    "startsAt and endsAt must be valid ISO 8601 dates";
pub const CALENDAR_ALL_DAY_DATE_ORDER_MESSAGE: &str =
    "endsAt must be a later day than startsAt for all-day events";
pub const CALENDAR_DATE_TIME_SHAPE_MESSAGE: &str =
    "startsAt and endsAt must be ISO 8601 date-times with an offset (e.g. 2026-07-01T15:00:00Z)";
pub const CALENDAR_DATE_TIME_ORDER_MESSAGE: &str = "endsAt must be after startsAt";
pub const CALENDAR_DEFAULT_TIME_ZONE: &str = "UTC";
pub const CALENDAR_ACCOUNT_ID_NOT_UUID_MESSAGE: &str =
    "The provided connectedAccountId is not a valid UUID";
pub const CALENDAR_NO_SYNCED_ACCOUNT_MESSAGE: &str =
    "No Google, Microsoft or CalDAV account with calendar sync is connected in this workspace";
pub const CALENDAR_ACCOUNT_WRITE_UNAVAILABLE: &str =
    "Create calendar event cannot write to a connected calendar account in this build";
pub const GOOGLE_CALENDAR_EVENTS_SCOPE: &str = "https://www.googleapis.com/auth/calendar.events";
pub const MICROSOFT_CALENDARS_READ_WRITE_SCOPE: &str = "Calendars.ReadWrite";
pub const CALENDAR_SYNC_PROVIDERS: [&str; 3] = ["google", "microsoft", "imap_smtp_caldav"];
const TIME_TEXT_LENGTH: usize = 8;
const OFFSET_TEXT_LENGTH: usize = 5;
const DAY_TEXT_LENGTH: usize = 10;

pub fn calendar_time_zone_message(time_zone: &str) -> String {
    format!("timeZone \"{time_zone}\" is not a valid IANA time zone")
}

pub fn calendar_account_not_found_message(connected_account_id: &str) -> String {
    format!("No connected account found for id \"{connected_account_id}\"")
}

pub fn calendar_provider_unsupported_message(provider: &str) -> String {
    format!("Calendar event creation is only supported for Google, Microsoft and CalDAV accounts (got {provider})")
}

pub fn calendar_missing_channel_message(connected_account_id: &str) -> String {
    format!("Connected account \"{connected_account_id}\" has no calendar channel with sync enabled. Enable calendar sync for this account first.")
}

pub fn calendar_missing_scopes_message(provider: &str, missing_scopes: &[&str]) -> String {
    format!("The connected {provider} account is missing calendar permissions ({}). Please reconnect the account to grant calendar access.", missing_scopes.join(", "))
}

pub fn calendar_too_many_attendees_message(attendee_count: usize) -> String {
    format!("Too many attendees: {attendee_count}. Maximum allowed is {MAX_EMAIL_RECIPIENTS}.")
}

pub fn calendar_invalid_attendees_message(attendees: &[String]) -> String {
    format!("Invalid attendee email addresses: {}", attendees.join(", "))
}

fn day_prefix(value: &str) -> &str {
    let mut end = DAY_TEXT_LENGTH.min(value.len());

    while !value.is_char_boundary(end) {
        end -= 1;
    }

    &value[..end]
}

pub fn is_iso_calendar_date(value: &str) -> bool {
    let bytes = value.as_bytes();

    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }

    for range in [0..4, 5..7, 8..10] {
        if !bytes[range].iter().all(u8::is_ascii_digit) {
            return false;
        }
    }

    let Ok(year) = value[0..4].parse::<i32>() else {
        return false;
    };
    let Ok(month) = value[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(day) = value[8..10].parse::<u32>() else {
        return false;
    };

    NaiveDate::from_ymd_opt(year, month, day).is_some()
}

fn is_two_digit_range(value: &str, limit: u32) -> bool {
    let bytes = value.as_bytes();

    bytes.len() == 2
        && bytes.iter().all(u8::is_ascii_digit)
        && value.parse::<u32>().is_ok_and(|number| number <= limit)
}

pub fn is_iso_offset_date_time(value: &str) -> bool {
    let Some((date, rest)) = value.split_once('T') else {
        return false;
    };

    if !is_iso_calendar_date(date) || rest.len() < TIME_TEXT_LENGTH {
        return false;
    }

    let bytes = rest.as_bytes();

    if !is_two_digit_range(&rest[0..2], 23)
        || bytes[2] != b':'
        || !is_two_digit_range(&rest[3..5], 59)
        || bytes[5] != b':'
        || !is_two_digit_range(&rest[6..8], 59)
    {
        return false;
    }

    let mut index = TIME_TEXT_LENGTH;

    if bytes.get(index) == Some(&b'.') {
        let first = index + 1;
        let mut last = first;

        while last < bytes.len() && bytes[last].is_ascii_digit() {
            last += 1;
        }

        if last == first {
            return false;
        }

        index = last;
    }

    let zone = &rest[index..];

    if zone == "Z" {
        return true;
    }

    let offset = match zone.strip_prefix('+').or_else(|| zone.strip_prefix('-')) {
        Some(offset) => offset,
        None => return false,
    };

    offset.len() == OFFSET_TEXT_LENGTH
        && is_two_digit_range(&offset[0..2], 23)
        && offset.as_bytes()[2] == b':'
        && is_two_digit_range(&offset[3..5], 59)
}

pub fn is_valid_calendar_time_zone(value: &str) -> bool {
    value.parse::<chrono_tz::Tz>().is_ok()
}

pub fn missing_create_event_scopes(provider: &str, scopes: &[String]) -> Vec<&'static str> {
    match provider {
        "google" if !scopes.iter().any(|s| s == GOOGLE_CALENDAR_EVENTS_SCOPE) => {
            vec![GOOGLE_CALENDAR_EVENTS_SCOPE]
        }
        "microsoft"
            if !scopes
                .iter()
                .any(|s| s == MICROSOFT_CALENDARS_READ_WRITE_SCOPE) =>
        {
            vec![MICROSOFT_CALENDARS_READ_WRITE_SCOPE]
        }
        _ => Vec::new(),
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CalendarEventInput {
    pub connected_account_id: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub location: Option<String>,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub is_full_day: bool,
    pub time_zone: Option<String>,
    pub attendees: Option<String>,
    pub send_invitations: bool,
    pub add_conferencing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalendarEventRequest {
    pub connected_account_id: Option<String>,
    pub title: String,
    pub description: Option<String>,
    pub location: Option<String>,
    pub starts_at: String,
    pub ends_at: String,
    pub is_full_day: bool,
    pub time_zone: String,
    pub attendees: Vec<String>,
    pub send_invitations: bool,
    pub add_conferencing: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CalendarEventPlan {
    Ready(CalendarEventRequest),
    Refused(String),
}

fn read_bool(input: &Value, key: &str) -> bool {
    input.get(key).and_then(Value::as_bool).unwrap_or(false)
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalendarChannelAccount {
    pub connected_account_id: String,
    pub provider: String,
    pub scopes: Vec<String>,
    pub archived: bool,
}

pub fn pick_default_calendar_account(
    rows: &[CalendarChannelAccount],
) -> Option<&CalendarChannelAccount> {
    rows.iter()
        .find(|row| !row.archived && CALENDAR_SYNC_PROVIDERS.contains(&row.provider.as_str()))
}

pub fn calendar_provider_error(account: &CalendarChannelAccount) -> Option<String> {
    (!CALENDAR_SYNC_PROVIDERS.contains(&account.provider.as_str()))
        .then(|| calendar_provider_unsupported_message(&account.provider))
}

pub fn calendar_scopes_error(account: &CalendarChannelAccount) -> Option<String> {
    let missing = missing_create_event_scopes(&account.provider, &account.scopes);

    (!missing.is_empty()).then(|| calendar_missing_scopes_message(&account.provider, &missing))
}

pub fn calendar_event_input(
    step: &Value,
    context: &Value,
) -> Result<CalendarEventInput, WorkflowStepExecutorError> {
    let kind = step_type_of(step).ok_or_else(|| {
        WorkflowStepExecutorError::new(
            "Step has no action type",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )
    })?;

    if kind != WorkflowActionType::CreateCalendarEvent {
        return Err(WorkflowStepExecutorError::new(
            CALENDAR_NOT_A_CALENDAR_ACTION,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let input = resolve_step_input(step, context);

    Ok(CalendarEventInput {
        connected_account_id: read_string(input.get("connectedAccountId")),
        title: read_string(input.get("title")),
        description: read_string(input.get("description")),
        location: read_string(input.get("location")),
        starts_at: read_string(input.get("startsAt")),
        ends_at: read_string(input.get("endsAt")),
        is_full_day: read_bool(&input, "isFullDay"),
        time_zone: read_string(input.get("timeZone")),
        attendees: read_string(input.get("attendees")),
        send_invitations: read_bool(&input, "sendInvitations"),
        add_conferencing: read_bool(&input, "addConferencing"),
    })
}

pub fn calendar_event_plan(input: &CalendarEventInput) -> CalendarEventPlan {
    let title = input.title.clone().unwrap_or_default().trim().to_string();

    if title.is_empty() {
        return CalendarEventPlan::Refused(CALENDAR_TITLE_REQUIRED_MESSAGE.to_string());
    }

    let starts_at = input.starts_at.clone().unwrap_or_default();
    let ends_at = input.ends_at.clone().unwrap_or_default();
    let is_full_day = input.is_full_day;

    if is_full_day {
        let start_day = String::from(day_prefix(&starts_at));
        let end_day = String::from(day_prefix(&ends_at));

        if !is_iso_calendar_date(&start_day) || !is_iso_calendar_date(&end_day) {
            return CalendarEventPlan::Refused(CALENDAR_ALL_DAY_DATE_SHAPE_MESSAGE.to_string());
        }

        if end_day <= start_day {
            return CalendarEventPlan::Refused(CALENDAR_ALL_DAY_DATE_ORDER_MESSAGE.to_string());
        }
    } else {
        if !is_iso_offset_date_time(&starts_at) || !is_iso_offset_date_time(&ends_at) {
            return CalendarEventPlan::Refused(CALENDAR_DATE_TIME_SHAPE_MESSAGE.to_string());
        }

        let start_ms = js_date_to_epoch_ms(&Value::String(starts_at.clone()));
        let end_ms = js_date_to_epoch_ms(&Value::String(ends_at.clone()));
        let ordered = match (start_ms, end_ms) {
            (Some(start), Some(end)) => end > start,
            _ => false,
        };

        if !ordered {
            return CalendarEventPlan::Refused(CALENDAR_DATE_TIME_ORDER_MESSAGE.to_string());
        }
    }

    let time_zone = input
        .time_zone
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| String::from(CALENDAR_DEFAULT_TIME_ZONE));

    if !is_valid_calendar_time_zone(&time_zone) {
        return CalendarEventPlan::Refused(calendar_time_zone_message(&time_zone));
    }

    let send_invitations = input.send_invitations;
    let attendees = if send_invitations {
        parse_comma_separated_emails(input.attendees.as_deref())
    } else {
        Vec::new()
    };

    if attendees.len() > MAX_EMAIL_RECIPIENTS {
        return CalendarEventPlan::Refused(calendar_too_many_attendees_message(attendees.len()));
    }

    let invalid_attendees = attendees
        .iter()
        .filter(|email| !is_valid_email_address(email))
        .cloned()
        .collect::<Vec<String>>();

    if !invalid_attendees.is_empty() {
        return CalendarEventPlan::Refused(calendar_invalid_attendees_message(&invalid_attendees));
    }

    if let Some(id) = input
        .connected_account_id
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        if !is_valid_uuid(id) {
            return CalendarEventPlan::Refused(CALENDAR_ACCOUNT_ID_NOT_UUID_MESSAGE.to_string());
        }
    }

    CalendarEventPlan::Ready(CalendarEventRequest {
        connected_account_id: input
            .connected_account_id
            .clone()
            .filter(|value| !value.is_empty()),
        title,
        description: input.description.clone(),
        location: input.location.clone(),
        starts_at,
        ends_at,
        is_full_day,
        time_zone,
        attendees,
        send_invitations,
        add_conferencing: input.add_conferencing,
    })
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CalendarToolOutput {
    pub success: bool,
    pub result: Option<Value>,
    pub error: Option<String>,
}

pub fn calendar_action_output(output: &CalendarToolOutput) -> ActionOutput {
    ActionOutput {
        result: output.result.clone(),
        error: output.error.clone(),
        ..ActionOutput::default()
    }
}

fn calendar_result_string(result: &Option<Value>, key: &str) -> Option<String> {
    result
        .as_ref()
        .and_then(|value| value.get(key))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn calendar_result_number(result: &Option<Value>, key: &str) -> Option<Value> {
    result
        .as_ref()
        .and_then(|value| value.get(key))
        .filter(|candidate| candidate.is_number())
        .cloned()
}

pub fn build_create_calendar_event_step_log(
    input: &CalendarEventInput,
    output: &CalendarToolOutput,
    duration_ms: i64,
) -> Value {
    let mut details = Map::new();

    details.insert(String::from("type"), json!("CREATE_CALENDAR_EVENT"));
    details.insert(
        String::from("status"),
        json!(if output.success { "SUCCESS" } else { "ERROR" }),
    );

    insert_if_some(
        &mut details,
        "title",
        calendar_result_string(&output.result, "title")
            .or_else(|| input.title.clone())
            .map(Value::String),
    );
    insert_if_some(
        &mut details,
        "startsAt",
        calendar_result_string(&output.result, "startsAt")
            .or_else(|| input.starts_at.clone())
            .map(Value::String),
    );
    insert_if_some(
        &mut details,
        "endsAt",
        calendar_result_string(&output.result, "endsAt")
            .or_else(|| input.ends_at.clone())
            .map(Value::String),
    );

    if let Some(count) = calendar_result_number(&output.result, "attendeeCount") {
        details.insert(String::from("attendeeCount"), count);
    }
    if let Some(link) = calendar_result_string(&output.result, "conferenceLink") {
        details.insert(String::from("conferenceLink"), json!(link));
    }

    insert_if_some(
        &mut details,
        "connectedAccountId",
        calendar_result_string(&output.result, "connectedAccountId")
            .or_else(|| input.connected_account_id.clone())
            .map(Value::String),
    );

    if let Some(uid) = calendar_result_string(&output.result, "iCalUid") {
        details.insert(String::from("iCalUid"), json!(uid));
    }

    insert_if_some(
        &mut details,
        "error",
        output.error.clone().map(Value::String),
    );
    details.insert(String::from("durationMs"), json!(duration_ms));

    let mut log = Map::new();

    log.insert(String::from("details"), Value::Object(details));
    log.insert(String::from("entries"), Value::Array(Vec::new()));
    log.insert(String::from("sizeBytes"), json!(0));

    Value::Object(log)
}

pub const CLASSIFY_NOT_A_CLASSIFY_ACTION: &str = "Step is not a classify action";
pub const CLASSIFY_QUESTION_NAME_REQUIRED_MESSAGE: &str =
    "Every classification question needs a name";
pub const CLASSIFY_NO_QUESTION_MESSAGE: &str = "An evaluation needs at least one question";
pub const CLASSIFY_MODEL_UNAVAILABLE_MESSAGE: &str =
    "Jev is unavailable. Configure the TypeSafe AI API key and enable Jev before running Classify.";

pub fn classify_duplicate_question_message(question: &str) -> String {
    format!(
        "Two classification questions are named \"{question}\"; answers would overwrite each other"
    )
}

pub fn classify_duplicate_option_message(question: &str, option: &str) -> String {
    format!("Question \"{question}\" lists the option \"{option}\" twice")
}

pub fn classify_missing_instructions_message(question: &str) -> String {
    format!("Question \"{question}\" has no instructions")
}

pub fn classify_no_options_message(question: &str) -> String {
    format!("Choice question \"{question}\" has no options")
}

pub fn classify_score_levels_message(question: &str) -> String {
    format!("Score question \"{question}\" needs at least two levels")
}

pub fn classify_question_type_message(question: &str, kind: Option<&str>) -> String {
    match kind {
        Some(text) => format!(
            "Question \"{question}\" is a \"{text}\" question, which is not choice, score or boolean"
        ),
        None => format!("Question \"{question}\" has no type"),
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClassifyCriterion {
    pub name: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClassifyQuestion {
    pub name: Option<String>,
    pub kind: Option<String>,
    pub instructions: Option<String>,
    pub criteria: Vec<ClassifyCriterion>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClassifyInput {
    pub state: Option<String>,
    pub questions: Vec<ClassifyQuestion>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClassifyEvaluationQuestion {
    Choice {
        instructions: Option<String>,
        criteria: Map<String, Value>,
    },
    Score {
        instructions: Option<String>,
        levels: Vec<Value>,
    },
    Boolean {
        instructions: Option<String>,
    },
}

impl ClassifyEvaluationQuestion {
    fn instructions(&self) -> Option<&String> {
        match self {
            ClassifyEvaluationQuestion::Choice { instructions, .. }
            | ClassifyEvaluationQuestion::Score { instructions, .. }
            | ClassifyEvaluationQuestion::Boolean { instructions } => instructions.as_ref(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClassifyPlan {
    Ready {
        state: Option<String>,
        questions: Vec<(String, ClassifyEvaluationQuestion)>,
    },
    Refused(String),
}

fn criterion_key_of(criterion: &ClassifyCriterion) -> String {
    criterion
        .name
        .clone()
        .unwrap_or_else(|| String::from("undefined"))
}

fn score_level_of(criterion: &ClassifyCriterion) -> Value {
    match criterion.description.as_deref() {
        Some(text) if !text.is_empty() => Value::String(text.to_string()),
        _ => criterion
            .name
            .as_ref()
            .map(|text| Value::String(text.clone()))
            .unwrap_or(Value::Null),
    }
}

fn classify_questions_of(input: &Value) -> Vec<ClassifyQuestion> {
    let Some(rows) = input.get("questions").and_then(Value::as_array) else {
        return Vec::new();
    };

    rows.iter()
        .filter_map(Value::as_object)
        .map(|row| ClassifyQuestion {
            name: read_string(row.get("name")),
            kind: read_string(row.get("type")),
            instructions: read_string(row.get("instructions")),
            criteria: row
                .get("criteria")
                .and_then(Value::as_array)
                .map(|criteria| {
                    criteria
                        .iter()
                        .filter_map(Value::as_object)
                        .map(|criterion| ClassifyCriterion {
                            name: read_string(criterion.get("name")),
                            description: read_string(criterion.get("description")),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        })
        .collect()
}

pub fn classify_input(
    step: &Value,
    context: &Value,
) -> Result<ClassifyInput, WorkflowStepExecutorError> {
    let kind = step_type_of(step).ok_or_else(|| {
        WorkflowStepExecutorError::new(
            "Step has no action type",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )
    })?;

    if kind != WorkflowActionType::Classify {
        return Err(WorkflowStepExecutorError::new(
            CLASSIFY_NOT_A_CLASSIFY_ACTION,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let input = resolve_step_input(step, context);

    Ok(ClassifyInput {
        state: read_string(input.get("state")),
        questions: classify_questions_of(&input),
    })
}

pub fn classify_plan(input: &ClassifyInput) -> ClassifyPlan {
    let mut built: Vec<(String, ClassifyEvaluationQuestion)> = Vec::new();

    for question in &input.questions {
        let Some(name) = question.name.as_ref().filter(|text| !text.is_empty()) else {
            return ClassifyPlan::Refused(CLASSIFY_QUESTION_NAME_REQUIRED_MESSAGE.to_string());
        };

        if built.iter().any(|(key, _)| key == name) {
            return ClassifyPlan::Refused(classify_duplicate_question_message(name));
        }

        let evaluation = match question.kind.as_deref() {
            Some("choice") => {
                let mut criteria = Map::new();

                for criterion in &question.criteria {
                    let key = criterion_key_of(criterion);

                    if criteria.contains_key(&key) {
                        return ClassifyPlan::Refused(classify_duplicate_option_message(
                            name, &key,
                        ));
                    }

                    criteria.insert(
                        key,
                        match criterion.description.as_ref() {
                            Some(text) => Value::String(text.clone()),
                            None => Value::Null,
                        },
                    );
                }

                ClassifyEvaluationQuestion::Choice {
                    instructions: question.instructions.clone(),
                    criteria,
                }
            }
            Some("score") => ClassifyEvaluationQuestion::Score {
                instructions: question.instructions.clone(),
                levels: question.criteria.iter().map(score_level_of).collect(),
            },
            Some("boolean") => ClassifyEvaluationQuestion::Boolean {
                instructions: question.instructions.clone(),
            },
            other => {
                return ClassifyPlan::Refused(classify_question_type_message(name, other));
            }
        };

        built.push((name.clone(), evaluation));
    }

    if built.is_empty() {
        return ClassifyPlan::Refused(CLASSIFY_NO_QUESTION_MESSAGE.to_string());
    }

    for (question_id, evaluation) in &built {
        if let Some(instructions) = evaluation.instructions() {
            if instructions.is_empty() {
                return ClassifyPlan::Refused(classify_missing_instructions_message(question_id));
            }
        }

        match evaluation {
            ClassifyEvaluationQuestion::Choice { criteria, .. } if criteria.is_empty() => {
                return ClassifyPlan::Refused(classify_no_options_message(question_id));
            }
            ClassifyEvaluationQuestion::Score { levels, .. } if levels.len() < 2 => {
                return ClassifyPlan::Refused(classify_score_levels_message(question_id));
            }
            _ => {}
        }
    }

    ClassifyPlan::Ready {
        state: input.state.clone(),
        questions: built,
    }
}

pub const AI_AGENT_NOT_AN_AGENT_ACTION: &str = "Step is not an Agent action";
pub const AI_AGENT_RECIPIENT_MESSAGE: &str = "Recipient must be a workspace member";
pub const AI_AGENT_INLINE_CONFIG_MESSAGE: &str = "A step running an agent takes its instructions, model and permissions from the agent. Remove the instructions, model and permissions set on the step, or remove its agent.";
pub const AI_AGENT_GENERATE_CONVERSATION_MESSAGE: &str = "A step without an agent cannot ask humans or keep a conversation. Use an agent for this step, or remove its human input instructions and conversation setting.";
pub const AI_AGENT_SCOPE_REPEATED_MESSAGE: &str = "The permissions of a step without an agent list an object or field more than once. Keep a single entry for each.";
pub const AI_AGENT_RUN_UNAVAILABLE: &str = "AI agent run execution is unavailable in this build";
pub const AI_AGENT_AUTO_MODEL_ID: &str = "workspace-default-model";

const AI_AGENT_INLINE_CONFIG_KEYS: [&str; 4] =
    ["instructions", "modelId", "modelConfiguration", "scope"];
const AI_AGENT_CONVERSATION_CONFIG_KEYS: [&str; 2] = ["humanInputInstructions", "conversation"];
const AI_AGENT_SCOPE_ID_KEYS: [(&str, &str); 2] = [
    ("objectPermissions", "objectUniversalIdentifier"),
    ("fieldPermissions", "fieldUniversalIdentifier"),
];

pub fn ai_agent_no_prompt_message(name: &str) -> String {
    format!("AI step \"{name}\" has no prompt.")
}

fn has_agent_config(input: &Value, keys: &[&str]) -> bool {
    keys.iter().any(|key| match input.get(*key) {
        None | Some(Value::Null) => false,
        Some(Value::String(text)) => !text.trim().is_empty(),
        Some(_) => true,
    })
}

fn scope_ids(scope: &Value, list_key: &str, id_key: &str) -> Vec<String> {
    scope
        .get(list_key)
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| {
                    row.get(id_key)
                        .and_then(Value::as_str)
                        .unwrap_or("undefined")
                        .to_string()
                })
                .collect::<Vec<String>>()
        })
        .unwrap_or_default()
}

fn has_repeated_id(ids: &[String]) -> bool {
    let mut seen: Vec<&str> = Vec::new();

    ids.iter().any(|id| {
        if seen.contains(&id.as_str()) {
            return true;
        }

        seen.push(id);
        false
    })
}

fn ai_agent_scope_repeats(input: &Value) -> bool {
    match input.get("scope") {
        None | Some(Value::Null) => false,
        Some(scope) => AI_AGENT_SCOPE_ID_KEYS
            .iter()
            .any(|(list_key, id_key)| has_repeated_id(&scope_ids(scope, list_key, id_key))),
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AiAgentInput {
    pub name: String,
    pub agent_id: Option<String>,
    pub instructions: String,
    pub model_id: String,
    pub can_ask_humans: bool,
    pub has_inline_config: bool,
    pub has_conversation_config: bool,
    pub scope_repeats: bool,
    pub prompt: Option<Value>,
}

impl AiAgentInput {
    pub fn is_generate(&self) -> bool {
        !self
            .agent_id
            .as_deref()
            .is_some_and(|agent_id| !agent_id.is_empty())
    }

    pub fn is_prompt_empty(&self) -> bool {
        self.prompt
            .as_ref()
            .is_none_or(|prompt| prompt.as_str().is_some_and(|text| text.trim().is_empty()))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AiAgentPersona {
    Agent {
        agent_id: String,
    },
    Inline {
        instructions: String,
        model_id: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum AiAgentPlan {
    Ready {
        persona: AiAgentPersona,
        can_ask_humans: bool,
        prompt: Option<Value>,
    },
    Refused(String),
}

pub fn ai_agent_input(
    step: &Value,
    context: &Value,
) -> Result<AiAgentInput, WorkflowStepExecutorError> {
    let kind = step_type_of(step).ok_or_else(|| {
        WorkflowStepExecutorError::new(
            "Step has no action type",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )
    })?;

    if kind != WorkflowActionType::AiAgent {
        return Err(WorkflowStepExecutorError::new(
            AI_AGENT_NOT_AN_AGENT_ACTION,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let raw = step_settings_input(step).cloned().unwrap_or(Value::Null);
    let raw_recipient = raw.get("workspaceMemberId").cloned().unwrap_or(Value::Null);
    let recipient = resolve_input(&raw_recipient, context).unwrap_or_null();
    let has_recipient =
        !recipient.is_null() && recipient.as_str().is_none_or(|text| !text.is_empty());

    if has_recipient && !recipient.as_str().is_some_and(is_valid_uuid) {
        return Err(WorkflowStepExecutorError::invalid_step_input(
            AI_AGENT_RECIPIENT_MESSAGE,
        ));
    }

    let raw_prompt = raw.get("prompt").cloned().unwrap_or(Value::Null);
    let prompt = resolve_input(&raw_prompt, context).unwrap_or_null();

    Ok(AiAgentInput {
        name: read_string(step.get("name")).unwrap_or_else(|| String::from("undefined")),
        agent_id: read_string(raw.get("agentId")),
        instructions: read_string(raw.get("instructions")).unwrap_or_default(),
        model_id: read_string(raw.get("modelId"))
            .unwrap_or_else(|| String::from(AI_AGENT_AUTO_MODEL_ID)),
        can_ask_humans: raw
            .get("humanInputInstructions")
            .and_then(Value::as_str)
            .is_some_and(|text| !text.trim().is_empty()),
        has_inline_config: has_agent_config(&raw, &AI_AGENT_INLINE_CONFIG_KEYS),
        has_conversation_config: has_agent_config(&raw, &AI_AGENT_CONVERSATION_CONFIG_KEYS),
        scope_repeats: ai_agent_scope_repeats(&raw),
        prompt: (!prompt.is_null()).then_some(prompt),
    })
}

pub fn ai_agent_plan(input: &AiAgentInput) -> AiAgentPlan {
    let is_generate = input.is_generate();

    if is_generate {
        if input.has_conversation_config {
            return AiAgentPlan::Refused(AI_AGENT_GENERATE_CONVERSATION_MESSAGE.to_string());
        }

        if input.scope_repeats {
            return AiAgentPlan::Refused(AI_AGENT_SCOPE_REPEATED_MESSAGE.to_string());
        }
    } else if input.has_inline_config {
        return AiAgentPlan::Refused(AI_AGENT_INLINE_CONFIG_MESSAGE.to_string());
    }

    if is_generate && input.is_prompt_empty() {
        return AiAgentPlan::Refused(ai_agent_no_prompt_message(&input.name));
    }

    let persona = match input.agent_id.as_ref() {
        Some(agent_id) if !agent_id.is_empty() => AiAgentPersona::Agent {
            agent_id: agent_id.clone(),
        },
        _ => AiAgentPersona::Inline {
            instructions: input.instructions.clone(),
            model_id: input.model_id.clone(),
        },
    };

    AiAgentPlan::Ready {
        persona,
        can_ask_humans: input.can_ask_humans,
        prompt: input.prompt.clone(),
    }
}

pub const CODE_NOT_A_CODE_ACTION: &str = "Step is not a code action";
pub const CODE_WITHOUT_SOURCE_MESSAGE: &str = "Code step has neither code nor a logic function";
pub const LOGIC_FUNCTION_NOT_A_LOGIC_FUNCTION_ACTION: &str = "Step is not a logic function action";
pub const LOGIC_FUNCTION_TRANSPILE_DISABLED_MESSAGE: &str = "Logic function transpilation is disabled. Set LOGIC_FUNCTION_TYPE to LOCAL or LAMBDA to enable.";
pub const LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE: &str =
    "Logic function execution is disabled. Set LOGIC_FUNCTION_TYPE to LOCAL or LAMBDA to enable.";
pub const ACTION_TYPE_NOT_ENABLED_MESSAGE: &str = "WorkflowActionType '{type}' is not enabled";
pub const STEP_EXECUTOR_NOT_FOUND_MESSAGE: &str =
    "Workflow step executor not found for step type '{type}'";
pub const MCP_TOOL_SERVER_NOT_FOUND_MESSAGE: &str = "MCP server with id {id} not found";
pub const MCP_TOOL_SERVER_INACTIVE_MESSAGE: &str = "MCP server {label} is inactive";
pub const MCP_TOOL_TOOL_NOT_FOUND_MESSAGE: &str =
    "MCP server {label} no longer offers the tool {tool_name}";
pub const MCP_TOOL_INVALID_ARGUMENTS_MESSAGE: &str =
    "Tool input of {tool_name} must resolve to an object";
pub const MCP_TOOL_REPORTED_ERROR_MESSAGE: &str = "The MCP server reported an error";

pub fn action_type_not_enabled_message(kind: WorkflowActionType) -> String {
    ACTION_TYPE_NOT_ENABLED_MESSAGE.replace("{type}", kind.as_str())
}

pub fn step_executor_not_found_message(raw_type: &str) -> String {
    STEP_EXECUTOR_NOT_FOUND_MESSAGE.replace("{type}", raw_type)
}

fn js_text(value: &Value) -> String {
    match value {
        Value::Null => String::from("null"),
        Value::String(text) => text.clone(),
        Value::Number(number) => number.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Array(items) => items
            .iter()
            .map(js_array_item_text)
            .collect::<Vec<String>>()
            .join(","),
        Value::Object(_) => String::from("[object Object]"),
    }
}

fn js_array_item_text(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        other => js_text(other),
    }
}

pub fn logic_function_not_found_message(logic_function_id: Option<&Value>) -> String {
    let rendered = match logic_function_id {
        Some(value) => js_text(value),
        None => String::from("undefined"),
    };

    format!("Logic function with id {rendered} not found")
}

#[derive(Debug, Clone, PartialEq)]
pub enum DisabledDriverCall {
    Transpile {
        payload: Option<Value>,
    },
    Execute {
        logic_function_id: String,
        payload: Option<Value>,
    },
}

pub fn disabled_driver_message(call: &DisabledDriverCall) -> &'static str {
    match call {
        DisabledDriverCall::Transpile { .. } => LOGIC_FUNCTION_TRANSPILE_DISABLED_MESSAGE,
        DisabledDriverCall::Execute { .. } => LOGIC_FUNCTION_EXECUTION_DISABLED_MESSAGE,
    }
}

fn logic_function_payload(input: &Value) -> Option<Value> {
    input
        .get("logicFunctionInput")
        .filter(|value| !value.is_null())
        .cloned()
}

pub fn code_step_plan(
    step: &Value,
    context: &Value,
) -> Result<DisabledDriverCall, WorkflowStepExecutorError> {
    let kind = step_type_of(step).ok_or_else(|| {
        WorkflowStepExecutorError::new(
            "Step has no action type",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )
    })?;

    if kind != WorkflowActionType::Code {
        return Err(WorkflowStepExecutorError::new(
            CODE_NOT_A_CODE_ACTION,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let raw = step_settings_input(step).cloned().unwrap_or(Value::Null);
    let payload = resolve_input(
        &raw.get("logicFunctionInput")
            .cloned()
            .unwrap_or(Value::Null),
        context,
    )
    .unwrap_or_null();
    let payload = (!payload.is_null()).then_some(payload);
    let source = raw.get("code");
    let logic_function_id = raw.get("logicFunctionId");

    if source.is_some_and(|value| !value.is_null()) {
        return Ok(DisabledDriverCall::Transpile { payload });
    }

    let Some(logic_function_id) = logic_function_id
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
    else {
        return Err(WorkflowStepExecutorError::invalid_step_input(
            CODE_WITHOUT_SOURCE_MESSAGE,
        ));
    };

    Ok(DisabledDriverCall::Execute {
        logic_function_id: logic_function_id.to_string(),
        payload,
    })
}

pub fn logic_function_step_plan(
    step: &Value,
    context: &Value,
) -> Result<DisabledDriverCall, WorkflowStepExecutorError> {
    let kind = step_type_of(step).ok_or_else(|| {
        WorkflowStepExecutorError::new(
            "Step has no action type",
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )
    })?;

    if kind != WorkflowActionType::LogicFunction {
        return Err(WorkflowStepExecutorError::new(
            LOGIC_FUNCTION_NOT_A_LOGIC_FUNCTION_ACTION,
            WorkflowStepExecutorErrorCode::InvalidStepType,
        ));
    }

    let raw = step_settings_input(step).cloned().unwrap_or(Value::Null);
    let input = resolve_input(&raw, context).unwrap_or_null();

    match input.get("logicFunctionId") {
        Some(Value::String(text)) if !text.is_empty() => Ok(DisabledDriverCall::Execute {
            logic_function_id: text.clone(),
            payload: logic_function_payload(&input),
        }),
        other => Err(WorkflowStepExecutorError::new(
            logic_function_not_found_message(other),
            WorkflowStepExecutorErrorCode::InvalidStepType,
        )),
    }
}
