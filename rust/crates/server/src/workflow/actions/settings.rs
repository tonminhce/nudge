#![allow(dead_code)]

use serde_json::{Map, Value};

use super::action_type::WorkflowActionType;
use super::email_document::{is_canonical_email_document, is_valid_email_document};
use crate::workflow::variable::path::utf16_length;
use crate::workflow::variable::value::f64_to_display_string;

pub const CODE_STEP_SOURCE_MAX_LENGTH: usize = 256_000;
pub const STEP_RETRY_MAX_ATTEMPTS: u32 = 3;
const CLASSIFY_ANSWER_NAME_MAX_LENGTH: usize = 64;
const AGENT_RESPONSE_KEY_MAX_LENGTH: usize = 64;
const VARIABLE_REFERENCE_MESSAGE: &str =
    "Expected a workflow variable reference like {{stepId.path}}";
const CODE_STEP_SOURCE_MESSAGE: &str =
    "A CODE step needs a non-empty `code` (or, for legacy steps, a `logicFunctionId`).";
const PICK_RECORD_LOAD_BALANCE_MESSAGE: &str =
    "loadBalance is required when strategy is LOAD_BALANCED";
const AGENT_RESPONSE_KEY_MESSAGE: &str =
    "Output field names can only contain letters, numbers, underscores, dots or hyphens (max 64 characters)";
const CLASSIFY_ANSWER_NAME_MESSAGE: &str =
    "Answer name must be empty or contain 1 to 64 characters using only letters, digits, underscores and dashes";
pub const EMAIL_BODY_ISSUE_SUFFIX: &str = "settings.input.body: must be a serialized email document ({\"type\":\"doc\",\"content\":[...]}), not HTML or plain text";
pub const MISSING_FIELDS_TO_UPDATE_SUFFIX: &str = "has no field to update: list the fields to write in settings.input.fieldsToUpdate, with their values in objectRecord.";

pub const WORKFLOW_ACTION_TYPE_NAMES: [&str; 23] = [
    "CODE",
    "LOGIC_FUNCTION",
    "MCP_TOOL",
    "SEND_EMAIL",
    "DRAFT_EMAIL",
    "SEND_CHAT_MESSAGE",
    "CREATE_CALENDAR_EVENT",
    "CREATE_RECORD",
    "UPDATE_RECORD",
    "DELETE_RECORD",
    "UPSERT_RECORD",
    "FIND_RECORDS",
    "PICK_RECORD",
    "FORM",
    "HTTP_REQUEST",
    "AI_AGENT",
    "CLASSIFY",
    "FILTER",
    "IF_ELSE",
    "ITERATOR",
    "DELAY",
    "WAIT_FOR_EVENT",
    "EMPTY",
];

pub const VIEW_FILTER_OPERANDS: [&str; 16] = [
    "IS",
    "IS_NOT_NULL",
    "IS_NOT",
    "LESS_THAN_OR_EQUAL",
    "GREATER_THAN_OR_EQUAL",
    "IS_BEFORE",
    "IS_AFTER",
    "CONTAINS",
    "DOES_NOT_CONTAIN",
    "IS_EMPTY",
    "IS_NOT_EMPTY",
    "IS_RELATIVE",
    "IS_IN_PAST",
    "IS_IN_FUTURE",
    "IS_TODAY",
    "VECTOR_SEARCH",
];

pub const VIEW_FILTER_OPERANDS_DEPRECATED: [&str; 14] = [
    "is",
    "isNotNull",
    "isNot",
    "lessThan",
    "greaterThan",
    "isBefore",
    "isAfter",
    "contains",
    "doesNotContain",
    "isEmpty",
    "isNotEmpty",
    "isRelative",
    "isInPast",
    "isInFuture",
];

pub const RECORD_SORT_DIRECTIONS: [&str; 2] = ["ASC", "DESC"];
pub const FILTER_GROUP_LOGICAL_OPERATORS: [&str; 2] = ["AND", "OR"];
pub const PICK_RECORD_STRATEGIES: [&str; 3] = ["RANDOM", "ROUND_ROBIN", "LOAD_BALANCED"];
pub const HTTP_METHODS: [&str; 5] = ["GET", "POST", "PUT", "PATCH", "DELETE"];
pub const DELAY_TYPES: [&str; 2] = ["SCHEDULED_DATE", "DURATION"];
pub const CONVERSATION_SCOPES: [&str; 3] = ["RUN", "STEP", "KEY"];
pub const FORM_FIELD_TYPES: [&str; 6] =
    ["TEXT", "NUMBER", "DATE", "SELECT", "MULTI_SELECT", "RECORD"];
pub const CLASSIFY_QUESTION_TYPES: [&str; 3] = ["choice", "score", "boolean"];
pub const AGENT_RESPONSE_PROPERTY_TYPES: [&str; 3] = ["string", "number", "boolean"];
pub const RESPONSE_FORMAT_TYPES: [&str; 2] = ["text", "json"];
pub const AI_RUN_SCOPE_KEYS: [&str; 9] = [
    "canReadAllObjectRecords",
    "canUpdateAllObjectRecords",
    "canSoftDeleteAllObjectRecords",
    "canDestroyAllObjectRecords",
    "canUpdateAllSettings",
    "canAccessAllTools",
    "objectPermissions",
    "fieldPermissions",
    "permissionFlagUniversalIdentifiers",
];

#[derive(Debug, Clone, PartialEq)]
pub enum IssueKind {
    InvalidType {
        expected: String,
        received: String,
    },
    InvalidEnumValue {
        allowed: &'static [&'static str],
    },
    InvalidLiteral {
        allowed: &'static [&'static str],
        received: String,
    },
    InvalidDiscriminator {
        allowed: &'static [&'static str],
        received: String,
    },
    InvalidUnion {
        allowed: &'static [&'static str],
        received: String,
    },
    InvalidUuid {
        received: String,
    },
    InvalidRegex {
        message: &'static str,
    },
    TooSmallNumber {
        limit: String,
    },
    TooBigNumber {
        limit: String,
    },
    TooSmallString {
        limit: usize,
    },
    TooBigString {
        limit: usize,
    },
    NotFinite {
        received: String,
    },
    Custom(&'static str),
    UnrecognizedKeys {
        keys: Vec<String>,
    },
}

impl IssueKind {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidType { .. } | Self::InvalidLiteral { .. } => "invalid_type",
            Self::InvalidEnumValue { .. } => "invalid_enum_value",
            Self::InvalidDiscriminator { .. } => "invalid_union_discriminator",
            Self::InvalidUnion { .. } => "invalid_union",
            Self::InvalidUuid { .. } | Self::InvalidRegex { .. } => "invalid_string",
            Self::TooSmallNumber { .. } | Self::TooSmallString { .. } => "too_small",
            Self::TooBigNumber { .. } | Self::TooBigString { .. } => "too_big",
            Self::NotFinite { .. } => "not_finite",
            Self::Custom(_) => "custom",
            Self::UnrecognizedKeys { .. } => "unrecognized_keys",
        }
    }

    pub fn message(&self) -> String {
        match self {
            Self::InvalidType { expected, received } => {
                format!("Invalid input: expected {expected}, received {received}")
            }
            Self::InvalidLiteral { allowed, received } => format!(
                "Invalid input: expected {}, received {}",
                join_quoted(allowed, SINGLE_QUOTE),
                quote(received, SINGLE_QUOTE)
            ),
            Self::InvalidEnumValue { allowed } => format!(
                "Invalid option: expected one of {}",
                join_quoted(allowed, DOUBLE_QUOTE)
            ),
            Self::InvalidDiscriminator { allowed, received } => format!(
                "Invalid discriminator value. Expected {} | received {}",
                join_quoted(allowed, SINGLE_QUOTE),
                quote(received, SINGLE_QUOTE)
            ),
            Self::InvalidUnion { .. } => "Invalid input".to_string(),
            Self::InvalidUuid { .. } => "Invalid UUID".to_string(),
            Self::InvalidRegex { message } => (*message).to_string(),
            Self::TooSmallNumber { limit } => {
                format!("Too small: number must be >= {limit}")
            }
            Self::TooBigNumber { limit } => format!("Too big: number must be <= {limit}"),
            Self::TooSmallString { limit } => {
                format!("Too small: string must be at least {limit} character(s)")
            }
            Self::TooBigString { limit } => {
                format!("Too big: string must be at most {limit} character(s)")
            }
            Self::NotFinite { received } => {
                format!("{received} not allowed here")
            }
            Self::Custom(message) => (*message).to_string(),
            Self::UnrecognizedKeys { keys } => format!(
                "Unrecognized key{}: {}",
                if keys.len() > 1 { "s" } else { "" },
                keys.iter()
                    .map(|key| quote(key, '"'))
                    .collect::<Vec<String>>()
                    .join(", ")
            ),
        }
    }
}

const SINGLE_QUOTE: char = '\'';
const DOUBLE_QUOTE: char = '"';

fn quote(value: &str, marker: char) -> String {
    format!("{marker}{value}{marker}")
}

fn join_quoted(values: &[&'static str], marker: char) -> String {
    values
        .iter()
        .map(|value| quote(value, marker))
        .collect::<Vec<String>>()
        .join(" | ")
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepIssue {
    pub path: String,
    pub kind: IssueKind,
}

impl StepIssue {
    pub fn formatted(&self) -> String {
        let base = if self.path.is_empty() {
            self.kind.message()
        } else {
            format!("{}: {}", self.path, self.kind.message())
        };
        if self.kind.code() == "invalid_type" && !self.path.is_empty() {
            return format!(
                "{base}. Ensure the field \"{}\" exists at the correct nesting level in the step object (not inside \"input\").",
                self.path
            );
        }
        base
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepValidationIssue {
    pub severity: &'static str,
    pub code: &'static str,
    pub message: String,
    pub step_id: Option<String>,
}

impl StepValidationIssue {
    pub fn to_json(&self) -> Value {
        let mut issue = Map::new();
        issue.insert(
            "severity".to_string(),
            Value::String(self.severity.to_string()),
        );
        issue.insert("code".to_string(), Value::String(self.code.to_string()));
        issue.insert("message".to_string(), Value::String(self.message.clone()));
        if let Some(step_id) = &self.step_id {
            issue.insert("stepId".to_string(), Value::String(step_id.clone()));
        }
        Value::Object(issue)
    }
}

pub fn step_label(step: &Value) -> String {
    let name = step.get("name").filter(|value| !value.is_null());
    let fallback = step.get("id").filter(|value| !value.is_null());
    let picked = name.or(fallback);
    match picked {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(_) | None => "undefined".to_string(),
    }
}

pub fn configuration_is_invalid_message(step: &Value, formatted: &str) -> String {
    format!(
        "Step \"{}\" configuration is invalid - {formatted}",
        step_label(step)
    )
}

pub fn validate_steps_params(steps: &Value) -> Vec<StepValidationIssue> {
    let Some(steps) = steps.as_array() else {
        return Vec::new();
    };
    let mut issues = Vec::new();
    for step in steps {
        let step_id = step.get("id").and_then(Value::as_str).map(String::from);
        let shape_issues = validate_step(step);
        let shape_failed = !shape_issues.is_empty();
        for issue in shape_issues {
            issues.push(StepValidationIssue {
                severity: "error",
                code: "INVALID_STEP_PARAMS",
                message: configuration_is_invalid_message(step, &issue.formatted()),
                step_id: step_id.clone(),
            });
        }
        if shape_failed {
            continue;
        }
        for message in step_rules_messages(step) {
            issues.push(StepValidationIssue {
                severity: "error",
                code: "INVALID_STEP_PARAMS",
                message: configuration_is_invalid_message(step, &message),
                step_id: step_id.clone(),
            });
        }
        if let Some(message) = missing_fields_to_update_message(step) {
            issues.push(StepValidationIssue {
                severity: "error",
                code: "UPDATE_RECORD_MISSING_FIELDS_TO_UPDATE",
                message,
                step_id: step_id.clone(),
            });
        }
    }
    issues
}

fn missing_fields_to_update_message(step: &Value) -> Option<String> {
    if step_type(step) != Some(WorkflowActionType::UpdateRecord) {
        return None;
    }
    let fields = settings_input(step)?.get("fieldsToUpdate")?.as_array()?;
    if fields.is_empty() {
        return Some(format!(
            "Step \"{}\" {MISSING_FIELDS_TO_UPDATE_SUFFIX}",
            step_label(step)
        ));
    }
    None
}

fn step_rules_messages(step: &Value) -> Vec<String> {
    let Some(action) = step_type(step) else {
        return Vec::new();
    };
    let Some(input) = settings_input(step) else {
        return Vec::new();
    };
    let mut messages = Vec::new();
    if matches!(
        action,
        WorkflowActionType::SendEmail | WorkflowActionType::DraftEmail
    ) {
        let body = input.get("body").and_then(Value::as_str).unwrap_or("");
        if !body.trim().is_empty() && !is_email_document_json(body) {
            messages.push(EMAIL_BODY_ISSUE_SUFFIX.to_string());
        }
    }
    messages
}

fn settings_input(step: &Value) -> Option<&Map<String, Value>> {
    step.get("settings")?.get("input")?.as_object()
}

fn step_type(step: &Value) -> Option<WorkflowActionType> {
    step.get("type")
        .and_then(Value::as_str)
        .and_then(WorkflowActionType::parse)
}

struct Sink<'a> {
    base: String,
    issues: &'a mut Vec<StepIssue>,
}

impl<'a> Sink<'a> {
    fn new(issues: &'a mut Vec<StepIssue>) -> Sink<'a> {
        Sink {
            base: String::new(),
            issues,
        }
    }

    fn path(&self, key: &str) -> String {
        if key.is_empty() {
            self.base.clone()
        } else if self.base.is_empty() {
            key.to_string()
        } else {
            format!("{}.{}", self.base, key)
        }
    }

    fn push(&mut self, key: &str, kind: IssueKind) {
        self.issues.push(StepIssue {
            path: self.path(key),
            kind,
        });
    }

    fn nest<R>(&mut self, key: &str, run: impl FnOnce(&mut Sink<'_>) -> R) -> R {
        let mut inner = Sink {
            base: self.path(key),
            issues: &mut *self.issues,
        };
        run(&mut inner)
    }
}

fn received_of(value: &Value) -> String {
    match value {
        Value::Null => "null".to_string(),
        Value::Bool(_) => "boolean".to_string(),
        Value::Number(_) => "number".to_string(),
        Value::String(_) => "string".to_string(),
        Value::Array(_) => "array".to_string(),
        Value::Object(_) => "object".to_string(),
    }
}

pub fn is_valid_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    let is_hex =
        |byte: u8| byte.is_ascii_digit() || matches!(byte.to_ascii_lowercase(), b'a'..=b'f');
    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 8 | 13 | 18 | 23) {
            if *byte != b'-' {
                return false;
            }
        } else if !is_hex(*byte) {
            return false;
        }
    }
    matches!(bytes[14], b'1'..=b'5') && matches!(bytes[19], b'8'..=b'9' | b'a' | b'b' | b'A' | b'B')
}

fn is_variable_reference(value: &str) -> bool {
    let Some(inner) = value
        .strip_prefix("{{")
        .and_then(|rest| rest.strip_suffix("}}"))
    else {
        return false;
    };
    !inner.is_empty() && !inner.contains('{') && !inner.contains('}')
}

fn matches_classify_answer_name(value: &str) -> bool {
    let count = value.chars().count();
    count > 0
        && count <= CLASSIFY_ANSWER_NAME_MAX_LENGTH
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn matches_agent_response_key(value: &str) -> bool {
    let count = value.chars().count();
    count > 0
        && count <= AGENT_RESPONSE_KEY_MAX_LENGTH
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub fn parse_json_loose(raw: &str) -> Option<Value> {
    if raw.is_empty() {
        return None;
    }
    let wrapped = format!("[{raw}]");
    let parsed = serde_json::from_str::<Value>(&wrapped).ok()?;
    parsed.as_array()?.first().cloned()
}

pub fn is_email_document_json(raw: &str) -> bool {
    parse_json_loose(raw).is_some_and(|value| is_valid_email_document(&value))
}

pub fn is_canonical_email_document_json(raw: &str) -> bool {
    parse_json_loose(raw).is_some_and(|value| is_canonical_email_document(&value))
}

pub fn validate_step(step: &Value) -> Vec<StepIssue> {
    let mut issues = Vec::new();
    let Some(obj) = step.as_object() else {
        issues.push(StepIssue {
            path: String::new(),
            kind: IssueKind::InvalidType {
                expected: "object".to_string(),
                received: received_of(step),
            },
        });
        return issues;
    };
    {
        let mut sink = Sink::new(&mut issues);
        let kind = match obj.get("type") {
            Some(Value::String(name)) => match WorkflowActionType::parse(name) {
                Some(kind) => Some(kind),
                None => {
                    sink.push(
                        "type",
                        IssueKind::InvalidDiscriminator {
                            allowed: &WORKFLOW_ACTION_TYPE_NAMES,
                            received: name.clone(),
                        },
                    );
                    None
                }
            },
            Some(other) => {
                sink.push(
                    "type",
                    IssueKind::InvalidDiscriminator {
                        allowed: &WORKFLOW_ACTION_TYPE_NAMES,
                        received: received_of(other),
                    },
                );
                None
            }
            None => {
                sink.push(
                    "type",
                    IssueKind::InvalidDiscriminator {
                        allowed: &WORKFLOW_ACTION_TYPE_NAMES,
                        received: "undefined".to_string(),
                    },
                );
                None
            }
        };
        let Some(kind) = kind else {
            return issues;
        };
        check_uuid(&mut sink, obj, "id", true);
        check_string(&mut sink, obj, "name", true);
        check_boolean(&mut sink, obj, "valid", true);
        check_uuid_array(&mut sink, obj, "nextStepIds", false, true);
        check_position(&mut sink, obj, "position");
        match obj.get("settings") {
            None => sink.push(
                "settings",
                IssueKind::InvalidType {
                    expected: "object".to_string(),
                    received: "undefined".to_string(),
                },
            ),
            Some(Value::Object(settings)) => {
                sink.nest("settings", |sink| validate_settings(sink, kind, settings))
            }
            Some(other) => sink.push(
                "settings",
                IssueKind::InvalidType {
                    expected: "object".to_string(),
                    received: received_of(other),
                },
            ),
        }
    }
    issues
}

fn validate_settings(sink: &mut Sink, kind: WorkflowActionType, settings: &Map<String, Value>) {
    match kind {
        WorkflowActionType::CreateRecord => check_input_object(
            sink,
            settings,
            ShapeRules {
                strict: true,
                known: &["objectName", "objectRecord"],
            },
            |sink, map| {
                check_string(sink, map, "objectName", true);
                check_record(sink, map, "objectRecord", true);
            },
        ),
        WorkflowActionType::UpsertRecord => check_input_object(
            sink,
            settings,
            ShapeRules {
                strict: true,
                known: &["objectName", "objectRecord"],
            },
            |sink, map| {
                check_string(sink, map, "objectName", true);
                check_record(sink, map, "objectRecord", true);
            },
        ),
        WorkflowActionType::UpdateRecord => check_input_object(
            sink,
            settings,
            ShapeRules {
                strict: false,
                known: &[
                    "objectName",
                    "objectRecord",
                    "objectRecordId",
                    "fieldsToUpdate",
                ],
            },
            |sink, map| {
                check_string(sink, map, "objectName", true);
                check_record(sink, map, "objectRecord", true);
                check_string(sink, map, "objectRecordId", true);
                check_string_array(sink, map, "fieldsToUpdate", true);
            },
        ),
        WorkflowActionType::DeleteRecord => check_input_object(
            sink,
            settings,
            ShapeRules {
                strict: false,
                known: &["objectName", "objectRecordId"],
            },
            |sink, map| {
                check_string(sink, map, "objectName", true);
                check_string(sink, map, "objectRecordId", true);
            },
        ),
        WorkflowActionType::FindRecords => find_records_input(sink, settings),
        WorkflowActionType::PickRecord => pick_record_input(sink, settings),
        WorkflowActionType::Filter => filter_input(sink, settings, false),
        WorkflowActionType::IfElse => filter_input(sink, settings, true),
        WorkflowActionType::Iterator => iterator_input(sink, settings),
        WorkflowActionType::Empty => {
            typed_object(sink, settings, "input", true);
        }
        WorkflowActionType::Form => form_input(sink, settings),
        WorkflowActionType::Delay => delay_input(sink, settings),
        WorkflowActionType::WaitForEvent => wait_for_event_input(sink, settings),
        WorkflowActionType::HttpRequest => http_input(sink, settings),
        WorkflowActionType::SendEmail | WorkflowActionType::DraftEmail => {
            email_input(sink, settings)
        }
        WorkflowActionType::Code => code_input(sink, settings),
        WorkflowActionType::LogicFunction => logic_function_input(sink, settings),
        WorkflowActionType::McpTool => mcp_tool_input(sink, settings),
        WorkflowActionType::AiAgent => ai_agent_input(sink, settings),
        WorkflowActionType::Classify => classify_input(sink, settings),
        WorkflowActionType::SendChatMessage => chat_input(sink, settings),
        WorkflowActionType::CreateCalendarEvent => calendar_input(sink, settings),
    }
    check_object(sink, settings, "outputSchema", true, false, false, &[]);
    check_error_handling(sink, settings);
    match kind {
        WorkflowActionType::Code
        | WorkflowActionType::LogicFunction
        | WorkflowActionType::McpTool
        | WorkflowActionType::HttpRequest => {
            check_object(
                sink,
                settings,
                "expectedOutputSchema",
                false,
                false,
                false,
                &[],
            );
        }
        WorkflowActionType::Form => {
            check_optional_string(sink, settings, "instructions");
        }
        _ => {}
    }
}

fn check_error_handling(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(options) = typed_object(sink, settings, "errorHandlingOptions", true) else {
        return;
    };
    sink.nest("errorHandlingOptions", |sink| {
        let retry = typed_object(sink, options, "retryOnFailure", true);
        if let Some(retry) = retry {
            sink.nest("retryOnFailure", |sink| check_retry_value(sink, retry));
        }
        let continue_on_failure = typed_object(sink, options, "continueOnFailure", true);
        if let Some(branch) = continue_on_failure {
            sink.nest("continueOnFailure", |sink| {
                check_boolean(sink, branch, "value", true);
            });
        }
    });
}

fn check_retry_value(sink: &mut Sink, branch: &Map<String, Value>) {
    let Some(value) = branch.get("value") else {
        sink.push(
            "value",
            IssueKind::InvalidType {
                expected: "number".to_string(),
                received: "undefined".to_string(),
            },
        );
        return;
    };
    let normalized: Option<f64> = match value {
        Value::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
        Value::Number(number) => number.as_f64(),
        _ => None,
    };
    let Some(number) = normalized else {
        sink.push(
            "value",
            IssueKind::InvalidType {
                expected: "number".to_string(),
                received: received_of(value),
            },
        );
        return;
    };
    if !number.is_finite() {
        sink.push(
            "value",
            IssueKind::NotFinite {
                received: if number.is_nan() {
                    "NaN".to_string()
                } else {
                    "Infinity".to_string()
                },
            },
        );
        return;
    }
    if number.fract() != 0.0 {
        sink.push(
            "value",
            IssueKind::InvalidType {
                expected: "int".to_string(),
                received: f64_to_display_string(number),
            },
        );
        return;
    }
    if number < 0.0 {
        sink.push(
            "value",
            IssueKind::TooSmallNumber {
                limit: "0".to_string(),
            },
        );
    }
    if number > STEP_RETRY_MAX_ATTEMPTS as f64 {
        sink.push(
            "value",
            IssueKind::TooBigNumber {
                limit: STEP_RETRY_MAX_ATTEMPTS.to_string(),
            },
        );
    }
}

fn check_object(
    sink: &mut Sink,
    map: &Map<String, Value>,
    key: &str,
    required: bool,
    nullable: bool,
    strict: bool,
    known: &[&'static str],
) {
    check_branch(
        sink,
        map,
        key,
        required,
        nullable,
        ShapeRules { strict, known },
        |_, _| {},
    );
}

fn typed_object<'v>(
    sink: &mut Sink,
    map: &'v Map<String, Value>,
    key: &str,
    required: bool,
) -> Option<&'v Map<String, Value>> {
    match map.get(key) {
        None => {
            if required {
                sink.push(
                    key,
                    IssueKind::InvalidType {
                        expected: "object".to_string(),
                        received: "undefined".to_string(),
                    },
                );
            }
            None
        }
        Some(Value::Object(inner)) => Some(inner),
        Some(other) => {
            sink.push(
                key,
                IssueKind::InvalidType {
                    expected: "object".to_string(),
                    received: received_of(other),
                },
            );
            None
        }
    }
}

fn typed_value<'v>(
    sink: &mut Sink,
    map: &'v Map<String, Value>,
    key: &str,
    expected: &str,
    required: bool,
    nullable: bool,
) -> Option<&'v Value> {
    match map.get(key) {
        None => {
            if required {
                sink.push(
                    key,
                    IssueKind::InvalidType {
                        expected: expected.to_string(),
                        received: "undefined".to_string(),
                    },
                );
            }
            None
        }
        Some(Value::Null) if nullable => None,
        Some(value) if received_of(value) == expected => Some(value),
        Some(other) => {
            sink.push(
                key,
                IssueKind::InvalidType {
                    expected: expected.to_string(),
                    received: received_of(other),
                },
            );
            None
        }
    }
}

fn check_string(sink: &mut Sink, map: &Map<String, Value>, key: &str, required: bool) {
    typed_value(sink, map, key, "string", required, false);
}

fn check_optional_string(sink: &mut Sink, map: &Map<String, Value>, key: &str) {
    typed_value(sink, map, key, "string", false, false);
}

fn check_optional_nullable_string(sink: &mut Sink, map: &Map<String, Value>, key: &str) {
    typed_value(sink, map, key, "string", false, true);
}

fn check_boolean(sink: &mut Sink, map: &Map<String, Value>, key: &str, required: bool) {
    typed_value(sink, map, key, "boolean", required, false);
}

fn check_number(sink: &mut Sink, map: &Map<String, Value>, key: &str, required: bool) {
    typed_value(sink, map, key, "number", required, false);
}

fn check_optional_number(sink: &mut Sink, map: &Map<String, Value>, key: &str) {
    typed_value(sink, map, key, "number", false, false);
}

fn check_record(sink: &mut Sink, map: &Map<String, Value>, key: &str, required: bool) {
    match map.get(key) {
        None => {
            if required {
                sink.push(
                    key,
                    IssueKind::InvalidType {
                        expected: "record".to_string(),
                        received: "undefined".to_string(),
                    },
                );
            }
        }
        Some(Value::Object(_)) => {}
        Some(other) => sink.push(
            key,
            IssueKind::InvalidType {
                expected: "record".to_string(),
                received: received_of(other),
            },
        ),
    }
}

fn check_uuid(sink: &mut Sink, map: &Map<String, Value>, key: &str, required: bool) {
    let Some(text) = typed_value(sink, map, key, "string", required, false)
        .and_then(Value::as_str)
        .map(str::to_string)
    else {
        return;
    };
    if !is_valid_uuid(&text) {
        sink.push(key, IssueKind::InvalidUuid { received: text });
    }
}

fn index_path(key: &str, index: usize) -> String {
    if key.is_empty() {
        format!("{index}")
    } else {
        format!("{key}.{index}")
    }
}

fn check_string_array(sink: &mut Sink, map: &Map<String, Value>, key: &str, required: bool) {
    let Some(items) = typed_value(sink, map, key, "array", required, false)
        .and_then(Value::as_array)
        .cloned()
    else {
        return;
    };
    for (index, item) in items.iter().enumerate() {
        if !item.is_string() {
            sink.push(
                &index_path(key, index),
                IssueKind::InvalidType {
                    expected: "string".to_string(),
                    received: received_of(item),
                },
            );
        }
    }
}

fn check_uuid_array(
    sink: &mut Sink,
    map: &Map<String, Value>,
    key: &str,
    required: bool,
    nullable: bool,
) {
    let Some(items) = typed_value(sink, map, key, "array", required, nullable)
        .and_then(Value::as_array)
        .cloned()
    else {
        return;
    };
    for (index, item) in items.iter().enumerate() {
        let path = index_path(key, index);
        let Value::String(text) = item else {
            sink.push(
                &path,
                IssueKind::InvalidType {
                    expected: "string".to_string(),
                    received: received_of(item),
                },
            );
            continue;
        };
        if !is_valid_uuid(text) {
            sink.push(
                &path,
                IssueKind::InvalidUuid {
                    received: text.clone(),
                },
            );
        }
    }
}

fn check_position(sink: &mut Sink, map: &Map<String, Value>, key: &str) {
    let Some(position) = map.get(key) else {
        return;
    };
    if position.is_null() {
        return;
    }
    let Some(position) = position.as_object() else {
        sink.push(
            key,
            IssueKind::InvalidType {
                expected: "object".to_string(),
                received: received_of(position),
            },
        );
        return;
    };
    sink.nest(key, |sink| {
        for axis in ["x", "y"] {
            match position.get(axis) {
                None => sink.push(
                    axis,
                    IssueKind::InvalidType {
                        expected: "number".to_string(),
                        received: "undefined".to_string(),
                    },
                ),
                Some(Value::Number(_)) => {}
                Some(other) => sink.push(
                    axis,
                    IssueKind::InvalidType {
                        expected: "number".to_string(),
                        received: received_of(other),
                    },
                ),
            }
        }
    });
}

fn check_enum(
    sink: &mut Sink,
    map: &Map<String, Value>,
    key: &str,
    allowed: &'static [&'static str],
    required: bool,
) {
    let Some(text) = typed_value(sink, map, key, "string", required, false)
        .and_then(Value::as_str)
        .map(str::to_string)
    else {
        return;
    };
    if !allowed.contains(&text.as_str()) {
        sink.push(key, IssueKind::InvalidEnumValue { allowed });
    }
}

#[derive(Clone, Copy)]
struct ShapeRules<'k> {
    strict: bool,
    known: &'k [&'static str],
}

#[derive(Clone, Copy)]
struct ArrayBounds {
    min: usize,
    max: Option<usize>,
}

fn check_object_shape<'v, F>(
    sink: &mut Sink,
    map: &'v Map<String, Value>,
    rules: ShapeRules<'_>,
    fields: F,
) where
    F: FnOnce(&mut Sink, &'v Map<String, Value>),
{
    if rules.strict {
        let unknown: Vec<String> = map
            .keys()
            .filter(|key| !rules.known.contains(&key.as_str()))
            .cloned()
            .collect();
        if !unknown.is_empty() {
            sink.push("", IssueKind::UnrecognizedKeys { keys: unknown });
        }
    }
    fields(sink, map);
}

fn check_branch<'v, F>(
    sink: &mut Sink,
    map: &'v Map<String, Value>,
    key: &str,
    required: bool,
    nullable: bool,
    rules: ShapeRules<'_>,
    fields: F,
) where
    F: FnOnce(&mut Sink, &'v Map<String, Value>),
{
    match map.get(key) {
        None => {
            if required {
                sink.push(
                    key,
                    IssueKind::InvalidType {
                        expected: "object".to_string(),
                        received: "undefined".to_string(),
                    },
                );
            }
        }
        Some(Value::Null) if nullable => {}
        Some(Value::Object(inner)) => {
            sink.nest(key, |sink| check_object_shape(sink, inner, rules, fields));
        }
        Some(other) => sink.push(
            key,
            IssueKind::InvalidType {
                expected: "object".to_string(),
                received: received_of(other),
            },
        ),
    }
}

fn check_input_object<'v, F>(
    sink: &mut Sink,
    settings: &'v Map<String, Value>,
    rules: ShapeRules<'_>,
    fields: F,
) where
    F: FnOnce(&mut Sink, &'v Map<String, Value>),
{
    check_branch(sink, settings, "input", true, false, rules, fields);
}

fn check_array_of_objects<'v, F>(
    sink: &mut Sink,
    map: &'v Map<String, Value>,
    key: &str,
    required: bool,
    bounds: ArrayBounds,
    rules: ShapeRules<'_>,
    fields: F,
) where
    F: Fn(&mut Sink, &'v Map<String, Value>) + Copy,
{
    let Some(items) =
        typed_value(sink, map, key, "array", required, false).and_then(Value::as_array)
    else {
        return;
    };
    let length = items.len();
    if length < bounds.min {
        sink.push(
            key,
            IssueKind::TooSmallNumber {
                limit: bounds.min.to_string(),
            },
        );
    }
    if let Some(limit) = bounds.max {
        if length > limit {
            sink.push(
                key,
                IssueKind::TooBigNumber {
                    limit: limit.to_string(),
                },
            );
        }
    }
    for (index, entry) in items.iter().enumerate() {
        let path = index_path(key, index);
        sink.nest(&path, |sink| match entry {
            Value::Object(inner) => {
                check_object_shape(sink, inner, rules, fields);
            }
            other => sink.push(
                "",
                IssueKind::InvalidType {
                    expected: "object".to_string(),
                    received: received_of(other),
                },
            ),
        });
    }
}

fn record_filter_group_fields(sink: &mut Sink, map: &Map<String, Value>) {
    check_string(sink, map, "id", true);
    check_enum(
        sink,
        map,
        "logicalOperator",
        &FILTER_GROUP_LOGICAL_OPERATORS,
        true,
    );
    check_optional_nullable_string(sink, map, "parentRecordFilterGroupId");
    check_optional_number(sink, map, "positionInRecordFilterGroup");
}

fn record_filter_fields(sink: &mut Sink, map: &Map<String, Value>) {
    check_optional_string(sink, map, "id");
    check_string(sink, map, "fieldMetadataId", true);
    check_enum(sink, map, "operand", &VIEW_FILTER_OPERANDS, true);
    check_optional_nullable_string(sink, map, "value");
    check_optional_nullable_string(sink, map, "recordFilterGroupId");
    check_optional_number(sink, map, "positionInRecordFilterGroup");
    check_optional_nullable_string(sink, map, "subFieldName");
    check_optional_nullable_string(sink, map, "relationTargetFieldMetadataId");
}

fn record_sort_fields(sink: &mut Sink, map: &Map<String, Value>) {
    check_string(sink, map, "fieldMetadataId", true);
    check_enum(sink, map, "direction", &RECORD_SORT_DIRECTIONS, true);
    check_optional_nullable_string(sink, map, "subFieldName");
}

fn check_variable_reference(sink: &mut Sink, key: &str, text: &str) {
    if !is_variable_reference(text) {
        sink.push(
            key,
            IssueKind::InvalidRegex {
                message: VARIABLE_REFERENCE_MESSAGE,
            },
        );
    }
}

fn check_number_or_reference(sink: &mut Sink, map: &Map<String, Value>, key: &str, integral: bool) {
    let Some(value) = map.get(key) else {
        return;
    };
    match value {
        Value::Number(number) => {
            let Some(number) = number.as_f64() else {
                return;
            };
            if integral && number.fract() != 0.0 {
                sink.push(
                    key,
                    IssueKind::InvalidType {
                        expected: "int".to_string(),
                        received: f64_to_display_string(number),
                    },
                );
            } else if integral && number < 0.0 {
                sink.push(
                    key,
                    IssueKind::TooSmallNumber {
                        limit: "0".to_string(),
                    },
                );
            }
        }
        Value::String(text) => check_variable_reference(sink, key, text),
        other => sink.push(
            key,
            IssueKind::InvalidUnion {
                allowed: &[],
                received: received_of(other),
            },
        ),
    }
}

fn find_records_input(sink: &mut Sink, settings: &Map<String, Value>) {
    check_input_object(
        sink,
        settings,
        ShapeRules {
            strict: false,
            known: &["objectName", "limit", "offset", "filter", "orderBy"],
        },
        |sink, map| {
            check_string(sink, map, "objectName", true);
            check_number_or_reference(sink, map, "limit", false);
            check_number_or_reference(sink, map, "offset", true);
            check_branch(
                sink,
                map,
                "filter",
                false,
                false,
                ShapeRules {
                    strict: false,
                    known: &["recordFilterGroups", "recordFilters"],
                },
                |sink, filter| {
                    check_array_of_objects(
                        sink,
                        filter,
                        "recordFilterGroups",
                        false,
                        ArrayBounds { min: 0, max: None },
                        ShapeRules {
                            strict: false,
                            known: &[
                                "id",
                                "logicalOperator",
                                "parentRecordFilterGroupId",
                                "positionInRecordFilterGroup",
                            ],
                        },
                        record_filter_group_fields,
                    );
                    check_array_of_objects(
                        sink,
                        filter,
                        "recordFilters",
                        false,
                        ArrayBounds { min: 0, max: None },
                        ShapeRules {
                            strict: false,
                            known: &[
                                "id",
                                "fieldMetadataId",
                                "operand",
                                "value",
                                "recordFilterGroupId",
                                "positionInRecordFilterGroup",
                                "subFieldName",
                                "relationTargetFieldMetadataId",
                            ],
                        },
                        record_filter_fields,
                    );
                },
            );
            check_branch(
                sink,
                map,
                "orderBy",
                false,
                false,
                ShapeRules {
                    strict: true,
                    known: &["recordSorts"],
                },
                |sink, order| {
                    check_array_of_objects(
                        sink,
                        order,
                        "recordSorts",
                        false,
                        ArrayBounds { min: 0, max: None },
                        ShapeRules {
                            strict: false,
                            known: &["fieldMetadataId", "direction", "subFieldName"],
                        },
                        record_sort_fields,
                    );
                },
            );
        },
    );
}

fn pick_record_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_string(sink, map, "objectName", true);
        let strategy = map
            .get("strategy")
            .and_then(Value::as_str)
            .map(String::from);
        check_enum(sink, map, "strategy", &PICK_RECORD_STRATEGIES, true);
        check_string_array(sink, map, "recordIds", true);
        match map.get("loadBalance") {
            None => {
                if strategy.as_deref() == Some("LOAD_BALANCED") {
                    sink.push(
                        "loadBalance",
                        IssueKind::Custom(PICK_RECORD_LOAD_BALANCE_MESSAGE),
                    );
                }
            }
            Some(Value::Object(load)) => {
                sink.nest("loadBalance", |sink| {
                    check_string(sink, load, "objectNameSingular", true);
                    check_string(sink, load, "fieldName", true);
                });
            }
            Some(other) => sink.push(
                "loadBalance",
                IssueKind::InvalidType {
                    expected: "object".to_string(),
                    received: received_of(other),
                },
            ),
        }
    });
}

fn step_filter_fields(sink: &mut Sink, map: &Map<String, Value>) {
    check_string(sink, map, "id", true);
    check_string(sink, map, "type", true);
    check_string(sink, map, "stepOutputKey", true);
    match map.get("operand") {
        None => sink.push(
            "operand",
            IssueKind::InvalidType {
                expected: "string".to_string(),
                received: "undefined".to_string(),
            },
        ),
        Some(Value::String(text)) => {
            if !VIEW_FILTER_OPERANDS.contains(&text.as_str())
                && !VIEW_FILTER_OPERANDS_DEPRECATED.contains(&text.as_str())
            {
                sink.push(
                    "operand",
                    IssueKind::InvalidUnion {
                        allowed: &VIEW_FILTER_OPERANDS,
                        received: text.clone(),
                    },
                );
            }
        }
        Some(other) => sink.push(
            "operand",
            IssueKind::InvalidType {
                expected: "string".to_string(),
                received: received_of(other),
            },
        ),
    }
    check_string(sink, map, "value", true);
    check_string(sink, map, "stepFilterGroupId", true);
    check_optional_number(sink, map, "positionInStepFilterGroup");
    check_optional_string(sink, map, "fieldMetadataId");
    check_optional_string(sink, map, "compositeFieldSubFieldName");
    match map.get("isFullRecord") {
        None | Some(Value::Bool(_)) => {}
        Some(other) => sink.push(
            "isFullRecord",
            IssueKind::InvalidType {
                expected: "boolean".to_string(),
                received: received_of(other),
            },
        ),
    }
}

fn step_filter_group_fields(sink: &mut Sink, map: &Map<String, Value>) {
    check_string(sink, map, "id", true);
    check_enum(
        sink,
        map,
        "logicalOperator",
        &FILTER_GROUP_LOGICAL_OPERATORS,
        true,
    );
    check_optional_string(sink, map, "parentStepFilterGroupId");
    check_optional_number(sink, map, "positionInStepFilterGroup");
}

const STEP_FILTER_GROUP_KEYS: [&str; 4] = [
    "id",
    "logicalOperator",
    "parentStepFilterGroupId",
    "positionInStepFilterGroup",
];

const STEP_FILTER_KEYS: [&str; 10] = [
    "id",
    "type",
    "stepOutputKey",
    "operand",
    "value",
    "stepFilterGroupId",
    "positionInStepFilterGroup",
    "fieldMetadataId",
    "compositeFieldSubFieldName",
    "isFullRecord",
];

fn filter_input(sink: &mut Sink, settings: &Map<String, Value>, with_branches: bool) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_array_of_objects(
            sink,
            map,
            "stepFilterGroups",
            true,
            ArrayBounds { min: 0, max: None },
            ShapeRules {
                strict: false,
                known: &STEP_FILTER_GROUP_KEYS,
            },
            step_filter_group_fields,
        );
        check_array_of_objects(
            sink,
            map,
            "stepFilters",
            true,
            ArrayBounds { min: 0, max: None },
            ShapeRules {
                strict: false,
                known: &STEP_FILTER_KEYS,
            },
            step_filter_fields,
        );
        if with_branches {
            check_array_of_objects(
                sink,
                map,
                "branches",
                true,
                ArrayBounds { min: 0, max: None },
                ShapeRules {
                    strict: false,
                    known: &["id", "nextStepIds", "filterGroupId"],
                },
                |sink, branch| {
                    check_string(sink, branch, "id", true);
                    check_string_array(sink, branch, "nextStepIds", true);
                    check_optional_string(sink, branch, "filterGroupId");
                },
            );
        }
    });
}

fn iterator_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        match map.get("items") {
            None | Some(Value::Array(_)) | Some(Value::String(_)) => {}
            Some(other) => sink.push(
                "items",
                IssueKind::InvalidUnion {
                    allowed: &[],
                    received: received_of(other),
                },
            ),
        }
        check_string_array(sink, map, "initialLoopStepIds", false);
        match map.get("shouldContinueOnIterationFailure") {
            None | Some(Value::Bool(_)) => {}
            Some(other) => sink.push(
                "shouldContinueOnIterationFailure",
                IssueKind::InvalidType {
                    expected: "boolean".to_string(),
                    received: received_of(other),
                },
            ),
        }
    });
}

fn form_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(items) =
        typed_value(sink, settings, "input", "array", true, false).and_then(Value::as_array)
    else {
        return;
    };
    for (index, entry) in items.iter().enumerate() {
        sink.nest(&index_path("input", index), |sink| {
            let Some(field) = entry.as_object() else {
                sink.push(
                    "",
                    IssueKind::InvalidType {
                        expected: "object".to_string(),
                        received: received_of(entry),
                    },
                );
                return;
            };
            check_string(sink, field, "id", true);
            check_string(sink, field, "name", true);
            check_string(sink, field, "label", true);
            let kind = field
                .get("type")
                .and_then(Value::as_str)
                .map(str::to_string);
            match kind.as_deref() {
                Some(text) if FORM_FIELD_TYPES.contains(&text) => {}
                Some(text) => sink.push(
                    "type",
                    IssueKind::InvalidUnion {
                        allowed: &FORM_FIELD_TYPES,
                        received: text.to_string(),
                    },
                ),
                None => sink.push(
                    "type",
                    IssueKind::InvalidType {
                        expected: "string".to_string(),
                        received: field
                            .get("type")
                            .map(received_of)
                            .unwrap_or_else(|| "undefined".to_string()),
                    },
                ),
            }
            check_optional_string(sink, field, "placeholder");
            check_record(sink, field, "settings", false);
        });
    }
}

fn duration_units(sink: &mut Sink, map: &Map<String, Value>, key: &str, units: &[&'static str]) {
    let Some(duration) = map.get(key) else {
        return;
    };
    let Some(duration) = duration.as_object() else {
        sink.push(
            key,
            IssueKind::InvalidType {
                expected: "object".to_string(),
                received: received_of(duration),
            },
        );
        return;
    };
    sink.nest(key, |sink| {
        for unit in units {
            let Some(value) = duration.get(*unit) else {
                continue;
            };
            match value {
                Value::String(_) => {}
                Value::Number(number) => {
                    if number.as_f64().is_some_and(|value| value < 0.0) {
                        sink.push(
                            unit,
                            IssueKind::TooSmallNumber {
                                limit: "0".to_string(),
                            },
                        );
                    }
                }
                other => sink.push(
                    unit,
                    IssueKind::InvalidUnion {
                        allowed: &[],
                        received: received_of(other),
                    },
                ),
            }
        }
    });
}

const DURATION_KEYS: [&str; 4] = ["days", "hours", "minutes", "seconds"];
const TIMEOUT_KEYS: [&str; 3] = ["days", "hours", "minutes"];

fn delay_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_enum(sink, map, "delayType", &DELAY_TYPES, true);
        check_optional_nullable_string(sink, map, "scheduledDateTime");
        duration_units(sink, map, "duration", &DURATION_KEYS);
    });
}

fn wait_for_event_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_string(sink, map, "eventName", true);
        check_optional_nullable_string(sink, map, "recordId");
        if !map.get("updatedFields").is_some_and(Value::is_null) {
            check_string_array(sink, map, "updatedFields", false);
        }
        if !map.get("timeout").is_some_and(Value::is_null) {
            duration_units(sink, map, "timeout", &TIMEOUT_KEYS);
        }
    });
}

fn http_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_string(sink, map, "url", true);
        check_enum(sink, map, "method", &HTTP_METHODS, true);
        if let Some(headers) = map.get("headers") {
            match headers.as_object() {
                None => sink.push(
                    "headers",
                    IssueKind::InvalidType {
                        expected: "record".to_string(),
                        received: received_of(headers),
                    },
                ),
                Some(headers) => {
                    for (name, value) in headers {
                        if !value.is_string() {
                            sink.nest("headers", |sink| {
                                sink.push(
                                    name,
                                    IssueKind::InvalidType {
                                        expected: "string".to_string(),
                                        received: received_of(value),
                                    },
                                )
                            });
                        }
                    }
                }
            }
        }
        match map.get("body") {
            None | Some(Value::String(_)) => {}
            Some(Value::Object(record)) => {
                for (name, value) in record {
                    let accepted = match value {
                        Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null => true,
                        Value::Array(items) => items.iter().all(|item| {
                            matches!(
                                item,
                                Value::String(_) | Value::Number(_) | Value::Bool(_) | Value::Null
                            )
                        }),
                        Value::Object(_) => false,
                    };
                    if !accepted {
                        sink.nest("body", |sink| {
                            sink.push(
                                name,
                                IssueKind::InvalidUnion {
                                    allowed: &[],
                                    received: received_of(value),
                                },
                            )
                        });
                    }
                }
            }
            Some(other) => sink.push(
                "body",
                IssueKind::InvalidUnion {
                    allowed: &[],
                    received: received_of(other),
                },
            ),
        }
    });
}

fn email_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_string(sink, map, "connectedAccountId", true);
        check_optional_string(sink, map, "fromHandle");
        check_branch(
            sink,
            map,
            "recipients",
            true,
            false,
            ShapeRules {
                strict: false,
                known: &["to", "cc", "bcc"],
            },
            |sink, recipients| {
                check_optional_string(sink, recipients, "to");
                check_optional_string(sink, recipients, "cc");
                check_optional_string(sink, recipients, "bcc");
            },
        );
        check_optional_string(sink, map, "subject");
        check_optional_string(sink, map, "body");
        check_optional_string(sink, map, "inReplyTo");
        let Some(files) = map.get("files") else {
            return;
        };
        let Some(items) = files.as_array() else {
            sink.push(
                "files",
                IssueKind::InvalidType {
                    expected: "array".to_string(),
                    received: received_of(files),
                },
            );
            return;
        };
        for (index, entry) in items.iter().enumerate() {
            sink.nest(&index_path("files", index), |sink| match entry {
                Value::Object(file) => {
                    check_uuid(sink, file, "id", true);
                    check_string(sink, file, "name", true);
                    check_number(sink, file, "size", true);
                    check_string(sink, file, "type", true);
                    check_string(sink, file, "createdAt", true);
                }
                Value::String(text) => {
                    if !is_variable_reference(text) {
                        sink.push(
                            "",
                            IssueKind::InvalidType {
                                expected: "string matching /^{{[^{}]+}}$/".to_string(),
                                received: quote(text, SINGLE_QUOTE),
                            },
                        );
                    }
                }
                other => sink.push(
                    "",
                    IssueKind::InvalidType {
                        expected: "object".to_string(),
                        received: received_of(other),
                    },
                ),
            });
        }
    });
}

fn code_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        if let Some(code) = map.get("code") {
            match code.as_str() {
                None => sink.push(
                    "code",
                    IssueKind::InvalidType {
                        expected: "string".to_string(),
                        received: received_of(code),
                    },
                ),
                Some(text) if utf16_length(text) > CODE_STEP_SOURCE_MAX_LENGTH => sink.push(
                    "code",
                    IssueKind::TooBigString {
                        limit: CODE_STEP_SOURCE_MAX_LENGTH,
                    },
                ),
                Some(_) => {}
            }
        }
        check_optional_string(sink, map, "logicFunctionId");
        check_record(sink, map, "logicFunctionInput", true);
        let has_code = map
            .get("code")
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty());
        let has_legacy = map
            .get("logicFunctionId")
            .and_then(Value::as_str)
            .is_some_and(|text| !text.is_empty());
        if !has_code && !has_legacy {
            sink.push("", IssueKind::Custom(CODE_STEP_SOURCE_MESSAGE));
        }
    });
}

fn logic_function_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_string(sink, map, "logicFunctionId", true);
        check_record(sink, map, "logicFunctionInput", true);
    });
}

fn mcp_tool_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_string(sink, map, "mcpServerId", true);
        check_string(sink, map, "toolName", true);
        check_record(sink, map, "toolInput", true);
    });
}

fn conversation_fields(sink: &mut Sink, map: &Map<String, Value>) {
    check_enum(sink, map, "scope", &CONVERSATION_SCOPES, true);
    check_optional_string(sink, map, "key");
}

const CONVERSATION_KEYS: [&str; 2] = ["scope", "key"];

fn chat_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_string(sink, map, "workspaceMemberId", true);
        check_string(sink, map, "title", true);
        check_string(sink, map, "text", true);
        check_branch(
            sink,
            map,
            "toolCall",
            false,
            false,
            ShapeRules {
                strict: false,
                known: &["toolName", "arguments"],
            },
            |sink, tool| {
                check_string(sink, tool, "toolName", true);
                check_record(sink, tool, "arguments", true);
            },
        );
        check_branch(
            sink,
            map,
            "conversation",
            false,
            false,
            ShapeRules {
                strict: false,
                known: &CONVERSATION_KEYS,
            },
            conversation_fields,
        );
    });
}

fn calendar_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        for key in ["connectedAccountId", "title", "startsAt", "endsAt"] {
            check_string(sink, map, key, true);
        }
        for key in ["description", "location", "timeZone", "attendees"] {
            check_optional_string(sink, map, key);
        }
        check_boolean(sink, map, "isFullDay", true);
        check_boolean(sink, map, "sendInvitations", true);
        check_boolean(sink, map, "addConferencing", true);
    });
}

fn native_tool_fields(sink: &mut Sink, map: &Map<String, Value>) {
    check_boolean(sink, map, "enabled", true);
    check_record(sink, map, "configuration", false);
}

const NATIVE_TOOL_KEYS: [&str; 2] = ["enabled", "configuration"];

fn accepts_optional_boolean(sink: &mut Sink, map: &Map<String, Value>, key: &str) {
    match map.get(key) {
        None | Some(Value::Bool(_)) => {}
        Some(other) => sink.push(
            key,
            IssueKind::InvalidType {
                expected: "boolean".to_string(),
                received: received_of(other),
            },
        ),
    }
}

const OBJECT_GRANT_KEYS: [&str; 5] = [
    "objectUniversalIdentifier",
    "canReadObjectRecords",
    "canUpdateObjectRecords",
    "canSoftDeleteObjectRecords",
    "canDestroyObjectRecords",
];

const FIELD_GRANT_KEYS: [&str; 4] = [
    "objectUniversalIdentifier",
    "fieldUniversalIdentifier",
    "canReadFieldValue",
    "canUpdateFieldValue",
];

fn ai_run_scope_fields(sink: &mut Sink, map: &Map<String, Value>) {
    for key in [
        "canReadAllObjectRecords",
        "canUpdateAllObjectRecords",
        "canSoftDeleteAllObjectRecords",
        "canDestroyAllObjectRecords",
        "canUpdateAllSettings",
        "canAccessAllTools",
    ] {
        accepts_optional_boolean(sink, map, key);
    }
    check_array_of_objects(
        sink,
        map,
        "objectPermissions",
        false,
        ArrayBounds { min: 0, max: None },
        ShapeRules {
            strict: true,
            known: &OBJECT_GRANT_KEYS,
        },
        |sink, grant| {
            check_string(sink, grant, "objectUniversalIdentifier", true);
            for key in [
                "canReadObjectRecords",
                "canUpdateObjectRecords",
                "canSoftDeleteObjectRecords",
                "canDestroyObjectRecords",
            ] {
                accepts_optional_boolean(sink, grant, key);
            }
        },
    );
    check_array_of_objects(
        sink,
        map,
        "fieldPermissions",
        false,
        ArrayBounds { min: 0, max: None },
        ShapeRules {
            strict: true,
            known: &FIELD_GRANT_KEYS,
        },
        |sink, grant| {
            check_string(sink, grant, "objectUniversalIdentifier", true);
            check_string(sink, grant, "fieldUniversalIdentifier", true);
            for key in ["canReadFieldValue", "canUpdateFieldValue"] {
                accepts_optional_boolean(sink, grant, key);
            }
        },
    );
    check_string_array(sink, map, "permissionFlagUniversalIdentifiers", false);
}

const RESPONSE_SCHEMA_KEYS: [&str; 4] = ["type", "properties", "required", "additionalProperties"];

fn agent_response_schema_fields(sink: &mut Sink, map: &Map<String, Value>) {
    match map.get("type") {
        Some(Value::String(text)) if text == "object" => {}
        Some(other) => sink.push(
            "type",
            IssueKind::InvalidLiteral {
                allowed: &["object"],
                received: match other {
                    Value::String(text) => text.clone(),
                    _ => received_of(other),
                },
            },
        ),
        None => sink.push(
            "type",
            IssueKind::InvalidType {
                expected: "'object'".to_string(),
                received: "undefined".to_string(),
            },
        ),
    }
    let properties = match map.get("properties") {
        None => {
            sink.push(
                "properties",
                IssueKind::InvalidType {
                    expected: "record".to_string(),
                    received: "undefined".to_string(),
                },
            );
            None
        }
        Some(Value::Object(properties)) => Some(properties.clone()),
        Some(other) => {
            sink.push(
                "properties",
                IssueKind::InvalidType {
                    expected: "record".to_string(),
                    received: received_of(other),
                },
            );
            None
        }
    };
    let Some(properties) = properties else {
        return;
    };
    let invalid_key = properties
        .keys()
        .any(|name| !matches_agent_response_key(name));
    if invalid_key {
        sink.push("properties", IssueKind::Custom(AGENT_RESPONSE_KEY_MESSAGE));
    }
    for (name, definition) in properties.iter() {
        let Some(definition) = definition.as_object() else {
            sink.nest(name.as_str(), |sink| {
                sink.push(
                    "",
                    IssueKind::InvalidType {
                        expected: "object".to_string(),
                        received: received_of(definition),
                    },
                )
            });
            continue;
        };
        sink.nest(name.as_str(), |sink| {
            check_enum(
                sink,
                definition,
                "type",
                &AGENT_RESPONSE_PROPERTY_TYPES,
                true,
            );
            check_optional_string(sink, definition, "description");
        });
    }
    check_string_array(sink, map, "required", false);
    match map.get("additionalProperties") {
        None | Some(Value::Bool(false)) => {}
        Some(other) => sink.push(
            "additionalProperties",
            IssueKind::InvalidLiteral {
                allowed: &["false"],
                received: received_of(other),
            },
        ),
    }
}

fn response_format_value(sink: &mut Sink, value: &Value) {
    let Some(format) = value.as_object() else {
        sink.push(
            "",
            IssueKind::InvalidType {
                expected: "object".to_string(),
                received: received_of(value),
            },
        );
        return;
    };
    let discriminator = format
        .get("type")
        .and_then(Value::as_str)
        .map(str::to_string);
    match discriminator.as_deref() {
        Some("text") => {}
        Some("json") => check_branch(
            sink,
            format,
            "schema",
            true,
            false,
            ShapeRules {
                strict: false,
                known: &RESPONSE_SCHEMA_KEYS,
            },
            agent_response_schema_fields,
        ),
        _ => sink.push(
            "type",
            IssueKind::InvalidDiscriminator {
                allowed: &RESPONSE_FORMAT_TYPES,
                received: format
                    .get("type")
                    .map(received_of)
                    .unwrap_or_else(|| "undefined".to_string()),
            },
        ),
    }
}

fn model_configuration_keys(sink: &mut Sink, map: &Map<String, Value>) {
    for key in ["webSearch", "twitterSearch"] {
        check_branch(
            sink,
            map,
            key,
            false,
            false,
            ShapeRules {
                strict: false,
                known: &NATIVE_TOOL_KEYS,
            },
            native_tool_fields,
        );
    }
}

const MODEL_CONFIGURATION_KEYS: [&str; 2] = ["webSearch", "twitterSearch"];

fn ai_agent_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        for key in [
            "agentId",
            "instructions",
            "modelId",
            "prompt",
            "workspaceMemberId",
            "humanInputInstructions",
        ] {
            check_optional_string(sink, map, key);
        }
        check_branch(
            sink,
            map,
            "modelConfiguration",
            false,
            false,
            ShapeRules {
                strict: false,
                known: &MODEL_CONFIGURATION_KEYS,
            },
            model_configuration_keys,
        );
        check_branch(
            sink,
            map,
            "scope",
            false,
            false,
            ShapeRules {
                strict: true,
                known: &AI_RUN_SCOPE_KEYS,
            },
            ai_run_scope_fields,
        );
        if let Some(format) = map.get("responseFormat") {
            sink.nest("responseFormat", |sink| {
                response_format_value(sink, format);
            });
        }
        check_branch(
            sink,
            map,
            "conversation",
            false,
            false,
            ShapeRules {
                strict: false,
                known: &CONVERSATION_KEYS,
            },
            conversation_fields,
        );
    });
}

fn classify_input(sink: &mut Sink, settings: &Map<String, Value>) {
    let Some(map) = typed_object(sink, settings, "input", true) else {
        return;
    };
    sink.nest("input", |sink| {
        check_string(sink, map, "state", true);
        check_array_of_objects(
            sink,
            map,
            "questions",
            true,
            ArrayBounds { min: 0, max: None },
            ShapeRules {
                strict: false,
                known: &["id", "name", "type", "instructions", "criteria"],
            },
            |sink, question| {
                check_uuid(sink, question, "id", true);
                match question.get("name") {
                    None => sink.push(
                        "name",
                        IssueKind::InvalidType {
                            expected: "string".to_string(),
                            received: "undefined".to_string(),
                        },
                    ),
                    Some(Value::String(text)) => {
                        if !text.is_empty() && !matches_classify_answer_name(text) {
                            sink.push("name", IssueKind::Custom(CLASSIFY_ANSWER_NAME_MESSAGE));
                        }
                    }
                    Some(other) => sink.push(
                        "name",
                        IssueKind::InvalidType {
                            expected: "string".to_string(),
                            received: received_of(other),
                        },
                    ),
                }
                check_enum(sink, question, "type", &CLASSIFY_QUESTION_TYPES, true);
                check_string(sink, question, "instructions", true);
                check_array_of_objects(
                    sink,
                    question,
                    "criteria",
                    true,
                    ArrayBounds { min: 0, max: None },
                    ShapeRules {
                        strict: false,
                        known: &["id", "name", "description"],
                    },
                    |sink, criterion| {
                        check_uuid(sink, criterion, "id", true);
                        check_string(sink, criterion, "name", true);
                        check_optional_string(sink, criterion, "description");
                    },
                );
            },
        );
    });
}
