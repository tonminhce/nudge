use chrono::SecondsFormat;
use chrono::{DateTime, Utc};
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sqlx::postgres::PgRow;
use sqlx::PgPool;
use sqlx::Row;
use uuid::Uuid;

use crate::auth::middleware::AuthContext;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::graphql::FieldSelection;
use crate::query::cursor::decode_cursor;
use crate::query::cursor::encode_cursor_data;
use crate::query::cursor::CursorData;
use crate::state::AppState;

const DEFAULT_FIRST: i64 = 60;
const MIN_FIRST: i64 = 1;
const MAX_FIRST: i64 = 200;
const RECENT_RUNS_LIMIT: i64 = 10;
const RUN_WINDOW_DAYS: i64 = 14;
const RUNS_TO_KEEP: i64 = 1000;
const MAX_FILTER_RULES: usize = 50;
const WORKFLOW_VISIBILITY_WORKSPACE: &str = "WORKSPACE";

pub const CORE_WORKFLOW_ARG_NAMES: [&str; 5] =
    ["first", "after", "orderBy", "orderByDirection", "filter"];

const ORDER_BY_FIELDS: [&str; 2] = ["NAME", "UPDATED_AT"];
const ORDER_BY_DIRECTIONS: [&str; 2] = ["ASC", "DESC"];

const FILTER_FIELD_KEYS: [&str; 4] = ["NAME", "STATUSES", "UPDATED_AT", "IS_SYSTEM"];
const FILTER_OPERANDS: [&str; 12] = [
    "CONTAINS",
    "DOES_NOT_CONTAIN",
    "IS",
    "IS_NOT",
    "IS_EMPTY",
    "IS_NOT_EMPTY",
    "IS_BEFORE",
    "IS_AFTER",
    "IS_IN_PAST",
    "IS_IN_FUTURE",
    "IS_TODAY",
    "IS_RELATIVE",
];
const FILTER_LOGICAL_OPERATORS: [&str; 2] = ["AND", "OR"];

const ORDER_BY_FIELD_TYPE: &str = "CoreWorkflowOrderByField";
const ORDER_BY_DIRECTION_TYPE: &str = "CoreWorkflowOrderByDirection";
const FILTER_LOGICAL_OPERATOR_TYPE: &str = "CoreWorkflowFilterLogicalOperator";
const FILTER_FIELD_KEY_TYPE: &str = "CoreWorkflowFilterFieldKey";
const FILTER_OPERAND_TYPE: &str = "CoreWorkflowFilterOperand";
const FILTER_INPUT_TYPE: &str = "CoreWorkflowFilterInput";
const RULE_INPUT_TYPE: &str = "CoreWorkflowFilterRuleInput";

const FILTER_INPUT_FIELDS: [&str; 2] = ["logicalOperator", "rules"];
const RULE_INPUT_FIELDS: [&str; 4] = ["fieldKey", "operand", "value", "timezone"];

const OPERANDS_REQUIRING_VALUE: [(&str, &[&str]); 4] = [
    ("NAME", &["IS", "IS_NOT", "CONTAINS", "DOES_NOT_CONTAIN"]),
    (
        "UPDATED_AT",
        &["IS", "IS_BEFORE", "IS_AFTER", "IS_RELATIVE"],
    ),
    ("STATUSES", &["CONTAINS", "DOES_NOT_CONTAIN"]),
    ("IS_SYSTEM", &["IS"]),
];

const WORKFLOW_STATUSES: [&str; 3] = ["DRAFT", "ACTIVE", "DEACTIVATED"];

const NAME_COLUMN: &str = "c.name";
const UPDATED_AT_COLUMN: &str = "c.\"updatedAt\"";
const IS_SYSTEM_COLUMN: &str = "c.\"isSystem\"";

const HAS_DRAFT_VERSION: &str = "coalesce(bool_or(v.status = 'DRAFT'), false)";
const HAS_ACTIVE_VERSION: &str = "coalesce(bool_or(v.status = 'ACTIVE'), false)";
const HAS_DEACTIVATED_VERSION: &str = "coalesce(bool_or(v.status = 'DEACTIVATED'), false)";

const AGGREGATE_COLUMNS: &str = "c.name, \
    c.\"lastPublishedVersionId\", c.\"lastPublishedCoreWorkflowVersionId\", \
    c.\"applicationId\", c.\"isSystem\", c.\"visibility\", \
    coalesce(c.\"createdByUserWorkspaceId\" IS NULL OR c.\"createdByUserWorkspaceId\" = $2::uuid, false) AS \"canChangeVisibility\", \
    c.\"createdAt\", c.\"updatedAt\", \
    coalesce(bool_or(v.status = 'DRAFT'), false) AS \"hasDraftVersion\", \
    coalesce(bool_or(v.status = 'ACTIVE'), false) AS \"hasActiveVersion\", \
    coalesce(bool_or(v.status = 'DEACTIVATED'), false) AS \"hasDeactivatedVersion\"";

const VERSIONS_JOIN: &str = "LEFT JOIN core.\"workflowVersion\" v ON v.\"coreWorkflowId\" = c.id AND v.\"workspaceId\" = $1";
const GROUP_BY: &str = "c.id";
const VISIBILITY_AND_APPLICATION_WHERE: &str = "WHERE c.\"workspaceId\" = $1 \
    AND (c.\"visibility\" = 'WORKSPACE' OR c.\"createdByUserWorkspaceId\" = $2::uuid) \
    AND ($3::uuid IS NULL OR c.\"applicationId\" = $3::uuid)";

#[derive(Clone, Debug)]
enum Bind {
    Uuid(Uuid),
    OptUuid(Option<Uuid>),
    Text(String),
    Bool(bool),
    Bigint(i64),
    UuidArray(Vec<Uuid>),
}

async fn fetch_rows(pool: &PgPool, sql: &str, binds: &[Bind]) -> Result<Vec<PgRow>, GraphQlError> {
    let mut query = sqlx::query(sqlx::AssertSqlSafe(sql.to_string()));
    for bind in binds {
        query = match bind {
            Bind::Uuid(value) => query.bind(*value),
            Bind::OptUuid(value) => query.bind(*value),
            Bind::Text(value) => query.bind(value.clone()),
            Bind::Bool(value) => query.bind(*value),
            Bind::Bigint(value) => query.bind(*value),
            Bind::UuidArray(value) => query.bind(value.clone()),
        };
    }
    query
        .fetch_all(pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))
}

fn internal_error(error: sqlx::Error) -> GraphQlError {
    GraphQlError::internal(error.to_string())
}

fn permission_denied() -> GraphQlError {
    GraphQlError::forbidden("Entity performing the request does not have permission").with_extensions(json!({
        "subCode": "PERMISSION_DENIED",
        "userFriendlyMessage": "You do not have permission to access this feature. Please contact your workspace administrator for access."
    }))
}

fn unknown_argument(name: &str, field: &FieldSelection) -> GraphQlError {
    GraphQlError::validation(format!(
        "Unknown argument \"{name}\" on field \"Query.coreWorkflows\"."
    ))
    .with_location(field.line, field.column)
}

fn render_literal(value: &Value) -> String {
    match value {
        Value::String(text) => format!("\"{text}\""),
        Value::Object(object) => format!(
            "{{ {} }}",
            object
                .iter()
                .map(|(key, item)| format!("{key}: {}", render_literal(item)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Array(items) => format!(
            "[{}]",
            items
                .iter()
                .map(render_literal)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        other => other.to_string(),
    }
}

fn validation_at(message: String, field: &FieldSelection) -> GraphQlError {
    GraphQlError::validation(message).with_location(field.line, field.column)
}

fn enum_membership_message(type_name: &str, value: &str, options: &[&str]) -> String {
    format!(
        "Value \"{value}\" does not exist in \"{type_name}\" enum.{}",
        crate::metadata::api::selection::enum_suggestion_from(value, options)
    )
}

fn enum_value_missing(
    type_name: &str,
    value: &str,
    options: &[&str],
    field: &FieldSelection,
) -> GraphQlError {
    validation_at(enum_membership_message(type_name, value, options), field)
}

fn enum_non_string(type_name: &str, value: &Value, field: &FieldSelection) -> GraphQlError {
    validation_at(
        format!(
            "Enum \"{type_name}\" cannot represent non-string value: {}.",
            render_literal(value)
        ),
        field,
    )
}

fn non_integer(value: &Value, field: &FieldSelection) -> GraphQlError {
    validation_at(
        format!(
            "Int cannot represent non-integer value: {}",
            render_literal(value)
        ),
        field,
    )
}

fn not_an_object(type_name: &str, field: &FieldSelection) -> GraphQlError {
    validation_at(
        format!("Expected type \"{type_name}\" to be an object."),
        field,
    )
}

fn escape_for_ilike(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        if matches!(character, '\\' | '%' | '_') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

fn iso_string(value: DateTime<Utc>) -> String {
    value.to_rfc3339_opts(SecondsFormat::Millis, true)
}

fn arg_value<'a>(field: &'a FieldSelection, name: &str) -> Option<&'a Value> {
    field
        .arguments
        .iter()
        .find(|(argument, _)| argument == name)
        .map(|(_, value)| value)
        .filter(|value| !value.is_null())
}

fn reject_unknown_arguments(field: &FieldSelection) -> Result<(), GraphQlError> {
    for (name, _) in &field.arguments {
        if !CORE_WORKFLOW_ARG_NAMES.contains(&name.as_str()) {
            return Err(unknown_argument(name, field));
        }
    }
    Ok(())
}

fn parse_first(field: &FieldSelection) -> Result<i64, GraphQlError> {
    let Some(value) = arg_value(field, "first") else {
        return Ok(DEFAULT_FIRST);
    };
    let Some(number) = value.as_i64() else {
        return Err(non_integer(value, field));
    };
    if number < MIN_FIRST {
        return Err(GraphQlError::user_input("first must not be less than 1"));
    }
    if number > MAX_FIRST {
        return Err(GraphQlError::user_input(
            "first must not be greater than 200",
        ));
    }
    Ok(number)
}

fn resolve_enum(
    field: &FieldSelection,
    name: &str,
    type_name: &str,
    values: &[&str],
    default: &str,
) -> Result<String, GraphQlError> {
    let Some(raw) = arg_value(field, name) else {
        return Ok(default.to_string());
    };
    let Some(text) = raw.as_str() else {
        return Err(enum_non_string(type_name, raw, field));
    };
    if values.contains(&text) {
        Ok(text.to_string())
    } else {
        Err(enum_value_missing(type_name, text, values, field))
    }
}

fn has_any_status_predicate(statuses: &[&str]) -> String {
    statuses
        .iter()
        .map(|status| match *status {
            "DRAFT" => HAS_DRAFT_VERSION.to_string(),
            "ACTIVE" => HAS_ACTIVE_VERSION.to_string(),
            _ => format!("(NOT {HAS_ACTIVE_VERSION} AND {HAS_DEACTIVATED_VERSION})"),
        })
        .collect::<Vec<_>>()
        .join(" OR ")
}

fn status_operands_value(value: &str) -> Option<Vec<String>> {
    let trimmed = value.trim();
    if let Ok(parsed) = serde_json::from_str::<Value>(trimmed) {
        if let Some(array) = parsed.as_array() {
            let statuses = array
                .iter()
                .filter_map(|item| item.as_str().map(String::from))
                .collect::<Vec<_>>();
            if statuses.len() == array.len() {
                return Some(statuses);
            }
            return None;
        }
    }
    Some(vec![trimmed.to_string()])
}

fn is_system_value(value: &str) -> Option<bool> {
    match value {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn rule_string(rule: &Map<String, Value>, key: &str) -> Option<String> {
    rule.get(key).and_then(Value::as_str).map(String::from)
}

struct FilterAccumulator {
    binds: Vec<Bind>,
    next_index: usize,
}

impl FilterAccumulator {
    fn bind_text(&mut self, value: &str) -> String {
        self.binds.push(Bind::Text(value.to_string()));
        let index = self.next_index;
        self.next_index += 1;
        format!("${index}")
    }

    fn bind_bool(&mut self, value: bool) -> String {
        self.binds.push(Bind::Bool(value));
        let index = self.next_index;
        self.next_index += 1;
        format!("${index}")
    }
}

fn unsupported_operand(operand: &str, field_key: &str) -> GraphQlError {
    GraphQlError::user_input(format!(
        "Operand {operand} is not supported on field {field_key}"
    ))
}

fn operand_requires_value(field_key: &str, operand: &str) -> bool {
    OPERANDS_REQUIRING_VALUE
        .iter()
        .find(|(name, _)| *name == field_key)
        .is_some_and(|(_, operands)| operands.contains(&operand))
}

fn required_field(name: &str, type_ref: &str, field: &FieldSelection) -> GraphQlError {
    validation_at(
        format!("Field \"{name}\" of required type \"{type_ref}\" was not provided."),
        field,
    )
}

fn undefined_field(name: &str, type_name: &str, field: &FieldSelection) -> GraphQlError {
    validation_at(
        format!("Field \"{name}\" is not defined by type \"{type_name}\"."),
        field,
    )
}

fn non_string(value: &Value, field: &FieldSelection) -> GraphQlError {
    validation_at(
        format!(
            "String cannot represent a non string value: {}",
            render_literal(value)
        ),
        field,
    )
}

fn validate_string_member(
    object: &Map<String, Value>,
    name: &str,
    field: &FieldSelection,
) -> Result<Option<String>, GraphQlError> {
    match object.get(name) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => Ok(Some(text.clone())),
        Some(other) => Err(non_string(other, field)),
    }
}

fn validate_rule_input(
    rule: &Value,
    field: &FieldSelection,
) -> Result<Option<Map<String, Value>>, GraphQlError> {
    let Value::Object(rule) = rule else {
        if rule.is_null() {
            return Err(validation_at(
                format!("Expected non-nullable type \"{RULE_INPUT_TYPE}!\" not to be null."),
                field,
            ));
        }
        return Err(not_an_object(RULE_INPUT_TYPE, field));
    };

    let Some(field_key) = validate_string_member(rule, "fieldKey", field)? else {
        return Err(required_field(
            "fieldKey",
            &format!("{FILTER_FIELD_KEY_TYPE}!"),
            field,
        ));
    };
    let Some(operand) = validate_string_member(rule, "operand", field)? else {
        return Err(required_field(
            "operand",
            &format!("{FILTER_OPERAND_TYPE}!"),
            field,
        ));
    };
    validate_string_member(rule, "value", field)?;
    validate_string_member(rule, "timezone", field)?;

    if !FILTER_FIELD_KEYS.contains(&field_key.as_str()) {
        return Err(enum_value_missing(
            FILTER_FIELD_KEY_TYPE,
            &field_key,
            &FILTER_FIELD_KEYS,
            field,
        ));
    }
    if !FILTER_OPERANDS.contains(&operand.as_str()) {
        return Err(enum_value_missing(
            FILTER_OPERAND_TYPE,
            &operand,
            &FILTER_OPERANDS,
            field,
        ));
    }
    if let Some(unknown) = rule
        .keys()
        .find(|key| !RULE_INPUT_FIELDS.contains(&key.as_str()))
    {
        return Err(undefined_field(unknown, RULE_INPUT_TYPE, field));
    }

    Ok(Some(rule.clone()))
}

fn validate_filter_input(field: &FieldSelection) -> Result<(), GraphQlError> {
    let Some(raw) = arg_value(field, "filter") else {
        return Ok(());
    };

    let Value::Object(filter) = raw else {
        return Err(not_an_object(FILTER_INPUT_TYPE, field));
    };

    let Some(logical_operator) = validate_string_member(filter, "logicalOperator", field)? else {
        return Err(required_field(
            "logicalOperator",
            &format!("{FILTER_LOGICAL_OPERATOR_TYPE}!"),
            field,
        ));
    };
    if !FILTER_LOGICAL_OPERATORS.contains(&logical_operator.as_str()) {
        return Err(enum_value_missing(
            FILTER_LOGICAL_OPERATOR_TYPE,
            &logical_operator,
            &FILTER_LOGICAL_OPERATORS,
            field,
        ));
    }

    let Some(rules) = filter.get("rules").filter(|rules| !rules.is_null()) else {
        return Err(required_field(
            "rules",
            &format!("[{RULE_INPUT_TYPE}!]!"),
            field,
        ));
    };

    let items = match rules {
        Value::Array(items) => items.clone(),
        other => vec![other.clone()],
    };

    for item in &items {
        validate_rule_input(item, field)?;
    }

    if let Some(unknown) = filter
        .keys()
        .find(|key| !FILTER_INPUT_FIELDS.contains(&key.as_str()))
    {
        return Err(undefined_field(unknown, FILTER_INPUT_TYPE, field));
    }

    Ok(())
}

fn build_statuses_predicate(
    operand: &str,
    field_key: &str,
    value: &str,
) -> Result<String, GraphQlError> {
    let Some(statuses) = status_operands_value(value) else {
        return Err(GraphQlError::user_input(format!(
            "Operand {operand} on field {field_key} requires a JSON array of workflow statuses"
        )));
    };
    if statuses.is_empty() {
        return Err(GraphQlError::user_input(format!(
            "Operand {operand} on field {field_key} requires at least one workflow status"
        )));
    }
    for status in &statuses {
        if !WORKFLOW_STATUSES.contains(&status.as_str()) {
            return Err(GraphQlError::user_input(format!(
                "Operand {operand} on field {field_key} requires workflow statuses among {}",
                WORKFLOW_STATUSES.join(", ")
            )));
        }
    }
    let predicate =
        has_any_status_predicate(&statuses.iter().map(String::as_str).collect::<Vec<_>>());
    Ok(if operand == "DOES_NOT_CONTAIN" {
        format!("(NOT {predicate})")
    } else {
        format!("({predicate})")
    })
}

fn parse_iso_date(value: &str) -> Option<DateTime<Utc>> {
    let candidate = value.trim().trim_matches('"');
    if let Ok(parsed) = DateTime::parse_from_rfc3339(candidate) {
        return Some(parsed.with_timezone(&Utc));
    }
    chrono::NaiveDate::parse_from_str(candidate, "%Y-%m-%d")
        .ok()
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .map(|naive| naive.and_utc())
}

fn utc_day_bounds(moment: DateTime<Utc>) -> (String, String) {
    let day_start = moment
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .expect("valid midnight");
    let next_day = day_start
        .checked_add_signed(chrono::Duration::days(1))
        .expect("valid next day");
    (
        iso_string(day_start.and_utc()),
        iso_string(next_day.and_utc()),
    )
}

fn build_rule_predicate(
    rule: &Map<String, Value>,
    accumulator: &mut FilterAccumulator,
) -> Result<Option<String>, GraphQlError> {
    let field_key = rule_string(rule, "fieldKey").unwrap_or_default();
    let operand = rule_string(rule, "operand").unwrap_or_default();
    let value = rule_string(rule, "value").unwrap_or_default();

    if !FILTER_FIELD_KEYS.contains(&field_key.as_str()) {
        return Err(GraphQlError::validation(enum_membership_message(
            FILTER_FIELD_KEY_TYPE,
            &field_key,
            &FILTER_FIELD_KEYS,
        )));
    }
    if !FILTER_OPERANDS.contains(&operand.as_str()) {
        return Err(GraphQlError::validation(enum_membership_message(
            FILTER_OPERAND_TYPE,
            &operand,
            &FILTER_OPERANDS,
        )));
    }
    if operand_requires_value(&field_key, &operand) && value.trim().is_empty() {
        return Err(GraphQlError::user_input(format!(
            "Operand {operand} on field {field_key} requires a value"
        )));
    }
    if operand == "IS_RELATIVE" {
        if field_key == "UPDATED_AT" {
            return Err(GraphQlError::user_input(
                "Operand IS_RELATIVE on field UPDATED_AT requires a relative date filter value"
                    .to_string(),
            ));
        }
        return Err(unsupported_operand(&operand, &field_key));
    }

    let predicate = match (field_key.as_str(), operand.as_str()) {
        ("NAME", "CONTAINS") | ("NAME", "DOES_NOT_CONTAIN") => {
            let parameter = accumulator.bind_text(&format!("%{}%", escape_for_ilike(value.trim())));
            let comparison = if operand == "DOES_NOT_CONTAIN" {
                format!("{NAME_COLUMN} NOT ILIKE {parameter} ESCAPE '\\'")
            } else {
                format!("{NAME_COLUMN} ILIKE {parameter} ESCAPE '\\'")
            };
            if operand == "DOES_NOT_CONTAIN" {
                format!("({NAME_COLUMN} IS NULL OR {comparison})")
            } else {
                comparison
            }
        }
        ("NAME", "IS") => {
            let parameter = accumulator.bind_text(&value);
            format!("{NAME_COLUMN} = {parameter}")
        }
        ("NAME", "IS_NOT") => {
            let parameter = accumulator.bind_text(&value);
            format!("({NAME_COLUMN} IS NULL OR {NAME_COLUMN} <> {parameter})")
        }
        ("NAME", "IS_EMPTY") => format!("({NAME_COLUMN} IS NULL OR {NAME_COLUMN} = '')"),
        ("NAME", "IS_NOT_EMPTY") => format!("({NAME_COLUMN} IS NOT NULL AND {NAME_COLUMN} <> '')"),
        ("STATUSES", "CONTAINS") | ("STATUSES", "DOES_NOT_CONTAIN") => {
            build_statuses_predicate(&operand, &field_key, &value)?
        }
        ("STATUSES", "IS_EMPTY") => {
            format!("(NOT {})", has_any_status_predicate(&WORKFLOW_STATUSES))
        }
        ("STATUSES", "IS_NOT_EMPTY") => has_any_status_predicate(&WORKFLOW_STATUSES),
        ("IS_SYSTEM", "IS") => {
            let Some(flag) = is_system_value(&value) else {
                return Err(GraphQlError::user_input(format!(
                    "Operand {operand} on field {field_key} requires true or false"
                )));
            };
            let parameter = accumulator.bind_bool(flag);
            format!("{IS_SYSTEM_COLUMN} = {parameter}::boolean")
        }
        ("UPDATED_AT", "IS_BEFORE") | ("UPDATED_AT", "IS_AFTER") => {
            let Some(parsed) = parse_iso_date(&value) else {
                return Err(GraphQlError::user_input(format!(
                    "Operand {operand} on field {field_key} requires an ISO 8601 date value"
                )));
            };
            let operator = if operand == "IS_BEFORE" { "<" } else { ">=" };
            let parameter = accumulator.bind_text(&iso_string(parsed));
            format!("{UPDATED_AT_COLUMN} {operator} {parameter}::timestamptz")
        }
        ("UPDATED_AT", "IS_IN_PAST") => format!("{UPDATED_AT_COLUMN} < now()"),
        ("UPDATED_AT", "IS_IN_FUTURE") => format!("{UPDATED_AT_COLUMN} > now()"),
        ("UPDATED_AT", "IS_EMPTY") => format!("{UPDATED_AT_COLUMN} IS NULL"),
        ("UPDATED_AT", "IS_NOT_EMPTY") => format!("{UPDATED_AT_COLUMN} IS NOT NULL"),
        ("UPDATED_AT", "IS_TODAY") => {
            let (start, end) = utc_day_bounds(Utc::now());
            let start_parameter = accumulator.bind_text(&start);
            let end_parameter = accumulator.bind_text(&end);
            format!(
                "({UPDATED_AT_COLUMN} >= {start_parameter}::timestamptz AND {UPDATED_AT_COLUMN} < {end_parameter}::timestamptz)"
            )
        }
        _ => return Err(unsupported_operand(&operand, &field_key)),
    };

    Ok(Some(predicate))
}

#[derive(Debug)]
struct FilterPlan {
    predicate: Option<String>,
    binds: Vec<Bind>,
}

fn parse_filter(
    field: &FieldSelection,
    first_parameter_index: usize,
) -> Result<FilterPlan, GraphQlError> {
    let empty = || FilterPlan {
        predicate: None,
        binds: Vec::new(),
    };
    validate_filter_input(field)?;
    let Some(filter) = arg_value(field, "filter").and_then(Value::as_object) else {
        return Ok(empty());
    };
    let logical_operator =
        rule_string(filter, "logicalOperator").unwrap_or_else(|| String::from("AND"));
    let rules = match filter.get("rules") {
        Some(Value::Array(rules)) => rules.clone(),
        Some(Value::Object(rule)) => vec![Value::Object(rule.clone())],
        _ => return Ok(empty()),
    };
    if rules.is_empty() {
        return Ok(empty());
    }
    if rules.len() > MAX_FILTER_RULES {
        return Err(GraphQlError::user_input(format!(
            "The number of filter rules cannot be more than {MAX_FILTER_RULES}"
        )));
    }

    let mut accumulator = FilterAccumulator {
        binds: Vec::new(),
        next_index: first_parameter_index,
    };
    let mut predicates = Vec::with_capacity(rules.len());
    for rule in rules.iter().filter_map(Value::as_object) {
        if let Some(predicate) = build_rule_predicate(rule, &mut accumulator)? {
            predicates.push(predicate);
        }
    }
    if predicates.is_empty() {
        return Ok(empty());
    }
    let separator = if logical_operator == "OR" {
        " OR "
    } else {
        " AND "
    };
    Ok(FilterPlan {
        predicate: Some(format!("({})", predicates.join(separator))),
        binds: accumulator.binds,
    })
}

fn compute_statuses(has_draft: bool, has_active: bool, has_deactivated: bool) -> Vec<&'static str> {
    let mut statuses = Vec::new();
    if has_draft {
        statuses.push("DRAFT");
    }
    if has_active {
        statuses.push("ACTIVE");
    }
    if !has_active && has_deactivated {
        statuses.push("DEACTIVATED");
    }
    statuses
}

struct SortPlan {
    column: String,
    cursor_expression: String,
    nullable: bool,
    cast: String,
}

fn sort_plan(order_by: &str) -> SortPlan {
    match order_by {
        "NAME" => SortPlan {
            column: String::from(NAME_COLUMN),
            cursor_expression: String::from(NAME_COLUMN),
            nullable: true,
            cast: String::new(),
        },
        _ => SortPlan {
            column: String::from(UPDATED_AT_COLUMN),
            cursor_expression: String::from(
                "to_char(c.\"updatedAt\" at time zone 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"')",
            ),
            nullable: false,
            cast: String::from("::timestamptz"),
        },
    }
}

pub async fn core_workflows(
    state: &AppState,
    workspace_id: Uuid,
    auth: &AuthContext,
    field: &FieldSelection,
) -> Result<Value, GraphQlError> {
    let user_workspace_id = auth.user_workspace_id.ok_or_else(permission_denied)?;
    ensure_workflows_permission(state, auth).await?;

    reject_unknown_arguments(field)?;
    let first = parse_first(field)?;
    let after = arg_value(field, "after")
        .and_then(Value::as_str)
        .map(String::from);
    let order_by = resolve_enum(
        field,
        "orderBy",
        ORDER_BY_FIELD_TYPE,
        &ORDER_BY_FIELDS,
        "UPDATED_AT",
    )?;
    let order_direction = resolve_enum(
        field,
        "orderByDirection",
        ORDER_BY_DIRECTION_TYPE,
        &ORDER_BY_DIRECTIONS,
        "DESC",
    )?;
    let reader_application_id = auth
        .application
        .as_ref()
        .map(|application| application.application_id);

    let sort = sort_plan(&order_by);
    let is_ascending = order_direction == "ASC";
    let comparator = if is_ascending { ">" } else { "<" };
    let direction = if is_ascending { "ASC" } else { "DESC" };
    let nulls_clause = if sort.nullable { " NULLS LAST" } else { "" };

    let filter = parse_filter(field, 4)?;

    let mut list_binds: Vec<Bind> = vec![
        Bind::Uuid(workspace_id),
        Bind::OptUuid(Some(user_workspace_id)),
        Bind::OptUuid(reader_application_id),
    ];
    list_binds.extend(filter.binds.clone());

    let mut keyset_condition = String::new();
    if let Some(after) = after.as_deref() {
        let cursor = decode_cursor(after)
            .map_err(|_| GraphQlError::user_input(format!("Invalid cursor: {after}")))?;
        let id = cursor
            .get("id")
            .and_then(Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| GraphQlError::user_input(format!("Invalid cursor: {after}")))?;
        let sort_value = cursor
            .get("sortValue")
            .filter(|value| !value.is_null())
            .and_then(Value::as_str);
        let next_index = list_binds.len() + 1;
        let col = sort.column.as_str();
        let cast = sort.cast.as_str();
        if let Some(sort_value) = sort_value {
            list_binds.push(Bind::Text(sort_value.to_string()));
            let sort_param = format!("${next_index}");
            let id_index = next_index + 1;
            list_binds.push(Bind::Uuid(id));
            let id_param = format!("${id_index}");
            keyset_condition = if sort.nullable {
                format!(
                    "AND ({col} {comparator} {sort_param}{cast} \
                     OR ({col} = {sort_param}{cast} AND c.id {comparator} {id_param}::uuid) \
                     OR {col} IS NULL)"
                )
            } else {
                format!("AND ({col}, c.id) {comparator} ({sort_param}{cast}, {id_param}::uuid)")
            };
        } else {
            list_binds.push(Bind::Uuid(id));
            let id_param = format!("${next_index}");
            keyset_condition = if sort.nullable {
                format!("AND ({col} IS NULL AND c.id {comparator} {id_param}::uuid)")
            } else {
                format!("AND c.id {comparator} {id_param}::uuid")
            };
        }
    }

    let having = match filter.predicate.as_ref() {
        Some(predicate) => format!("HAVING {predicate}"),
        None => String::new(),
    };

    list_binds.push(Bind::Bigint(first + 1));
    let limit_param = format!("${}", list_binds.len());

    let list_sql = format!(
        "SELECT c.id, {cursor} AS \"cursorSortValue\", {aggregate} \
         FROM core.\"workflow\" c {versions} \
         {where_clause} \
         {keyset} GROUP BY {group} {having} \
         ORDER BY {column} {direction}{nulls}, c.id {direction} \
         LIMIT {limit}",
        cursor = sort.cursor_expression,
        aggregate = AGGREGATE_COLUMNS,
        versions = VERSIONS_JOIN,
        where_clause = VISIBILITY_AND_APPLICATION_WHERE,
        keyset = keyset_condition,
        group = GROUP_BY,
        having = having,
        column = sort.column,
        direction = direction,
        nulls = nulls_clause,
        limit = limit_param,
    );

    let rows = fetch_rows(&state.core_pool, &list_sql, &list_binds).await?;

    let total = fetch_total_count(
        &state.core_pool,
        workspace_id,
        user_workspace_id,
        reader_application_id,
        &filter,
        &having,
    )
    .await?;

    let has_next_page = (rows.len() as i64) > first;
    let page_rows = if has_next_page {
        &rows[..first as usize]
    } else {
        &rows[..]
    };

    let mut edges = Vec::with_capacity(page_rows.len());
    let mut workflow_ids = Vec::with_capacity(page_rows.len());
    for row in page_rows {
        let id: Uuid = row.try_get("id").map_err(internal_error)?;
        let cursor_sort_value: Option<String> =
            row.try_get("cursorSortValue").map_err(internal_error)?;
        let mut cursor_data = CursorData::new();
        cursor_data.insert(
            String::from("sortValue"),
            match cursor_sort_value {
                Some(value) => Value::String(value),
                None => Value::Null,
            },
        );
        cursor_data.insert(String::from("id"), Value::String(id.to_string()));
        let cursor = encode_cursor_data(&cursor_data);

        let node = json!({
            "id": id.to_string(),
            "name": row.try_get::<Option<String>, _>("name").unwrap_or_default(),
            "statuses": compute_statuses(
                row.try_get::<bool, _>("hasDraftVersion").unwrap_or(false),
                row.try_get::<bool, _>("hasActiveVersion").unwrap_or(false),
                row.try_get::<bool, _>("hasDeactivatedVersion").unwrap_or(false),
            ),
            "lastPublishedVersionId": row.try_get::<Option<Uuid>, _>("lastPublishedVersionId").unwrap_or_default().map(|value| value.to_string()),
            "lastPublishedCoreWorkflowVersionId": row.try_get::<Option<Uuid>, _>("lastPublishedCoreWorkflowVersionId").unwrap_or_default().map(|value| value.to_string()),
            "applicationId": row.try_get::<Option<Uuid>, _>("applicationId").unwrap_or_default().map(|value| value.to_string()),
            "workspaceWorkflowId": row.try_get::<Option<Uuid>, _>("workspaceWorkflowId").unwrap_or_default().map(|value| value.to_string()),
            "isSystem": row.try_get::<bool, _>("isSystem").unwrap_or(false),
            "visibility": row.try_get::<String, _>("visibility").unwrap_or_else(|_| WORKFLOW_VISIBILITY_WORKSPACE.to_string()),
            "canChangeVisibility": row.try_get::<bool, _>("canChangeVisibility").unwrap_or(false),
            "createdAt": row.try_get::<DateTime<Utc>, _>("createdAt").map(iso_string).unwrap_or_default(),
            "updatedAt": row.try_get::<DateTime<Utc>, _>("updatedAt").map(iso_string).unwrap_or_default(),
        });

        edges.push(json!({ "node": node, "cursor": cursor }));
        workflow_ids.push(id);
    }

    let end_cursor = edges
        .last()
        .and_then(|edge| edge.get("cursor"))
        .cloned()
        .unwrap_or(Value::Null);

    let run_summaries = load_run_summaries(state, workspace_id, &workflow_ids).await?;

    let connection = json!({
        "edges": edges,
        "pageInfo": {
            "endCursor": end_cursor,
            "hasNextPage": has_next_page,
        },
        "totalCount": total,
        "runSummaries": run_summaries,
    });

    Ok(project_connection(&connection, &field.selection))
}

async fn fetch_total_count(
    pool: &PgPool,
    workspace_id: Uuid,
    user_workspace_id: Uuid,
    reader_application_id: Option<Uuid>,
    filter: &FilterPlan,
    having: &str,
) -> Result<i64, GraphQlError> {
    let (sql, binds) = match filter.predicate.as_ref() {
        None => (
            format!(
                "SELECT count(*)::bigint AS \"totalCount\" FROM core.\"workflow\" c {VISIBILITY_AND_APPLICATION_WHERE}"
            ),
            vec![
                Bind::Uuid(workspace_id),
                Bind::OptUuid(Some(user_workspace_id)),
                Bind::OptUuid(reader_application_id),
            ],
        ),
        Some(_) => (
            format!(
                "SELECT count(*)::bigint AS \"totalCount\" FROM (SELECT c.id FROM core.\"workflow\" c {VERSIONS_JOIN} {VISIBILITY_AND_APPLICATION_WHERE} GROUP BY {GROUP_BY} {having}) filtered",
                having = having
            ),
            {
                let mut binds = vec![
                    Bind::Uuid(workspace_id),
                    Bind::OptUuid(Some(user_workspace_id)),
                    Bind::OptUuid(reader_application_id),
                ];
                binds.extend(filter.binds.clone());
                binds
            },
        ),
    };

    let rows = fetch_rows(pool, &sql, &binds).await?;
    let row = rows
        .first()
        .ok_or_else(|| GraphQlError::internal("missing count row"))?;
    row.try_get::<i64, _>("totalCount").map_err(internal_error)
}

async fn ensure_workflows_permission(
    state: &AppState,
    auth: &AuthContext,
) -> Result<(), GraphQlError> {
    let permissions = crate::permissions::user_workspace_permissions_for_auth(state, auth)
        .await
        .map_err(GraphQlError::from)?;
    let allowed = permissions
        .as_ref()
        .and_then(|value| value.get("permissionFlags"))
        .and_then(Value::as_object)
        .and_then(|flags| flags.get("WORKFLOWS"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if allowed {
        Ok(())
    } else {
        Err(permission_denied())
    }
}

async fn load_run_summaries(
    state: &AppState,
    workspace_id: Uuid,
    workflow_ids: &[Uuid],
) -> Result<Vec<Value>, GraphQlError> {
    if workflow_ids.is_empty() {
        return Ok(Vec::new());
    }

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
    let table = format!("\"{}\".\"workflowRun\"", schema_name.replace('"', "\"\""));
    let pool = &state.core_pool;

    let registered: bool = sqlx::query_scalar(
        "SELECT to_regclass(format('\"%s\".\"workflowRun\"', $1::text)) IS NOT NULL",
    )
    .bind(schema_name.as_str())
    .fetch_one(pool)
    .await
    .map_err(internal_error)?;

    let mut counts = Map::new();
    let mut runs = Map::new();

    if registered {
        let count_sql = format!(
            "SELECT \"coreWorkflowId\" AS id, count(*)::bigint AS \"runCount\" FROM {table} \
             WHERE \"coreWorkflowId\" = ANY($1) \
             AND \"createdAt\" >= now() - make_interval(days => $2::int) \
             GROUP BY \"coreWorkflowId\""
        );
        let count_binds = vec![
            Bind::UuidArray(workflow_ids.to_vec()),
            Bind::Bigint(RUN_WINDOW_DAYS),
        ];
        for row in fetch_rows(pool, &count_sql, &count_binds).await? {
            let id: Uuid = row.try_get("id").map_err(internal_error)?;
            let count: i64 = row.try_get("runCount").map_err(internal_error)?;
            counts.insert(id.to_string(), json!(count));
        }

        let recent_sql = format!(
            "SELECT \"coreWorkflowId\" AS id, run_id, status, \"createdAt\" FROM ( \
                SELECT \"coreWorkflowId\", id AS run_id, status::text AS status, \"createdAt\", \
                       ROW_NUMBER() OVER (PARTITION BY \"coreWorkflowId\" ORDER BY \"createdAt\" DESC, id DESC) AS rn \
                FROM {table} WHERE \"coreWorkflowId\" = ANY($1)) ranked WHERE rn <= $2 \
             ORDER BY id, rn"
        );
        let recent_binds = vec![
            Bind::UuidArray(workflow_ids.to_vec()),
            Bind::Bigint(RECENT_RUNS_LIMIT),
        ];
        for row in fetch_rows(pool, &recent_sql, &recent_binds).await? {
            let id: Uuid = row.try_get("id").map_err(internal_error)?;
            let run_id: Uuid = row.try_get("run_id").map_err(internal_error)?;
            let status: String = row.try_get("status").map_err(internal_error)?;
            let created_at: DateTime<Utc> = row.try_get("createdAt").map_err(internal_error)?;
            let entry = runs
                .entry(id.to_string())
                .or_insert_with(|| Value::Array(Vec::new()));
            if let Some(array) = entry.as_array_mut() {
                array.push(json!({
                    "id": run_id.to_string(),
                    "status": status,
                    "createdAt": iso_string(created_at),
                }));
            }
        }
    }

    let summaries = workflow_ids
        .iter()
        .map(|id| {
            let key = id.to_string();
            let run_count = counts.get(&key).and_then(Value::as_i64).unwrap_or(0);
            json!({
                "coreWorkflowId": key.clone(),
                "runCountLast14Days": run_count,
                "isRunCountLowerBound": run_count >= RUNS_TO_KEEP,
                "recentRuns": runs.get(&key).cloned().unwrap_or_else(|| Value::Array(Vec::new())),
            })
        })
        .collect();

    Ok(summaries)
}

fn project_connection(connection: &Value, selections: &[FieldSelection]) -> Value {
    if selections.is_empty() {
        return connection.clone();
    }
    let mut output = Map::new();
    for selection in selections {
        let key = selection.response_key().to_string();
        match selection.name.as_str() {
            "__typename" => {
                output.insert(key, Value::String(String::from("CoreWorkflowConnection")));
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
                            .map(|edge| project_edge(edge, &selection.selection))
                            .collect(),
                    ),
                );
            }
            "pageInfo" => {
                output.insert(
                    key,
                    project_page_info(connection.get("pageInfo"), &selection.selection),
                );
            }
            "runSummaries" => {
                let summaries = connection
                    .get("runSummaries")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                output.insert(
                    key,
                    Value::Array(
                        summaries
                            .iter()
                            .map(|summary| project_run_summary(summary, &selection.selection))
                            .collect(),
                    ),
                );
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

fn project_edge(edge: &Value, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();
    for selection in selections {
        let key = selection.response_key().to_string();
        match selection.name.as_str() {
            "__typename" => {
                output.insert(key, Value::String(String::from("CoreWorkflowEdge")));
            }
            "node" => {
                let node = edge.get("node").cloned().unwrap_or(Value::Null);
                output.insert(key, project_record(&node, &selection.selection));
            }
            "cursor" => {
                output.insert(key, edge.get("cursor").cloned().unwrap_or(Value::Null));
            }
            _ => {}
        }
    }
    Value::Object(output)
}

fn project_record(record: &Value, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();
    for selection in selections {
        let key = selection.response_key().to_string();
        if selection.name == "__typename" {
            output.insert(key, Value::String(String::from("CoreWorkflowDTO")));
        } else {
            output.insert(
                key,
                record.get(&selection.name).cloned().unwrap_or(Value::Null),
            );
        }
    }
    Value::Object(output)
}

fn project_page_info(page_info: Option<&Value>, selections: &[FieldSelection]) -> Value {
    let page_info = page_info.cloned().unwrap_or(Value::Null);
    let mut output = Map::new();
    for selection in selections {
        let key = selection.response_key().to_string();
        if selection.name == "__typename" {
            output.insert(key, Value::String(String::from("CoreWorkflowPageInfo")));
        } else {
            output.insert(
                key,
                page_info
                    .get(&selection.name)
                    .cloned()
                    .unwrap_or(Value::Null),
            );
        }
    }
    Value::Object(output)
}

fn project_run_summary(summary: &Value, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();
    for selection in selections {
        let key = selection.response_key().to_string();
        match selection.name.as_str() {
            "__typename" => {
                output.insert(key, Value::String(String::from("CoreWorkflowRunSummary")));
            }
            "recentRuns" => {
                let runs = summary
                    .get("recentRuns")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                output.insert(
                    key,
                    Value::Array(
                        runs.iter()
                            .map(|run| project_recent_run(run, &selection.selection))
                            .collect(),
                    ),
                );
            }
            _ => {
                output.insert(
                    key,
                    summary
                        .get(selection.name.as_str())
                        .cloned()
                        .unwrap_or(Value::Null),
                );
            }
        }
    }
    Value::Object(output)
}

fn project_recent_run(run: &Value, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();
    for selection in selections {
        let key = selection.response_key().to_string();
        if selection.name == "__typename" {
            output.insert(key, Value::String(String::from("CoreWorkflowRecentRun")));
        } else {
            output.insert(
                key,
                run.get(&selection.name).cloned().unwrap_or(Value::Null),
            );
        }
    }
    Value::Object(output)
}

#[cfg(test)]
pub(crate) fn sel(name: &str, children: Vec<FieldSelection>) -> FieldSelection {
    FieldSelection {
        alias: None,
        name: name.to_string(),
        line: 1,
        column: 1,
        arguments: Vec::new(),
        selection: children,
        spreads: Vec::new(),
        type_condition: None,
    }
}

#[cfg(test)]
pub(crate) fn leaf(name: &str) -> FieldSelection {
    sel(name, Vec::new())
}

#[cfg(test)]
pub(crate) fn test_field(
    arguments: Vec<(&str, Value)>,
    selection: Vec<FieldSelection>,
) -> FieldSelection {
    FieldSelection {
        alias: None,
        name: String::from("coreWorkflows"),
        line: 1,
        column: 1,
        arguments: arguments
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
        selection,
        spreads: Vec::new(),
        type_condition: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_workflow_arguments_keep_the_reference_declaration_order() {
        assert_eq!(
            CORE_WORKFLOW_ARG_NAMES,
            ["first", "after", "orderBy", "orderByDirection", "filter"]
        );
    }

    #[test]
    fn the_root_is_admitted_on_the_core_plane_and_rejected_on_the_metadata_plane() {
        assert!(crate::query::entry::graphql::core_root_field(
            "coreWorkflows"
        ));
        assert!(!crate::metadata::api::is_metadata_root_field(
            "coreWorkflows"
        ));
    }

    #[test]
    fn unknown_argument_is_a_validation_error_naming_the_root() {
        let field = test_field(vec![("bogus", json!(1))], Vec::new());
        let error = reject_unknown_arguments(&field).expect_err("unknown argument rejected");
        assert!(
            error
                .message
                .contains("Unknown argument \"bogus\" on field \"Query.coreWorkflows\""),
            "got {}",
            error.message
        );
    }

    #[test]
    fn declared_arguments_pass_the_unknown_check() {
        let field = test_field(
            vec![
                ("first", json!(2)),
                ("after", json!("abc")),
                ("orderBy", json!("NAME")),
                ("orderByDirection", json!("ASC")),
                ("filter", json!({})),
            ],
            Vec::new(),
        );
        assert!(reject_unknown_arguments(&field).is_ok());
    }

    #[test]
    fn first_defaults_bounds_and_rejects() {
        assert_eq!(parse_first(&test_field(vec![], Vec::new())).unwrap(), 60);
        assert_eq!(
            parse_first(&test_field(vec![("first", json!(5))], Vec::new())).unwrap(),
            5
        );
        assert!(parse_first(&test_field(vec![("first", json!(0))], Vec::new())).is_err());
        assert!(parse_first(&test_field(vec![("first", json!(201))], Vec::new())).is_err());
        assert!(parse_first(&test_field(vec![("first", json!(200))], Vec::new())).is_ok());
    }

    #[test]
    fn enum_arguments_validate_against_the_reference_values() {
        let valid = test_field(vec![("orderBy", json!("NAME"))], Vec::new());
        assert_eq!(
            resolve_enum(
                &valid,
                "orderBy",
                "CoreWorkflowOrderByField",
                &ORDER_BY_FIELDS,
                "UPDATED_AT"
            )
            .unwrap(),
            "NAME"
        );
        let invalid = test_field(vec![("orderBy", json!("CREATED_AT"))], Vec::new());
        let error = resolve_enum(
            &invalid,
            "orderBy",
            "CoreWorkflowOrderByField",
            &ORDER_BY_FIELDS,
            "UPDATED_AT",
        )
        .expect_err("bad enum rejected");
        assert!(error.message.contains("CoreWorkflowOrderByField"));
        let defaulted = test_field(vec![], Vec::new());
        assert_eq!(
            resolve_enum(
                &defaulted,
                "orderBy",
                "CoreWorkflowOrderByField",
                &ORDER_BY_FIELDS,
                "UPDATED_AT"
            )
            .unwrap(),
            "UPDATED_AT"
        );
    }

    #[test]
    fn statuses_follow_the_reference_aggregate_rule() {
        assert_eq!(compute_statuses(false, false, false), Vec::<&str>::new());
        assert_eq!(compute_statuses(true, false, false), vec!["DRAFT"]);
        assert_eq!(compute_statuses(false, true, true), vec!["ACTIVE"]);
        assert_eq!(compute_statuses(true, true, false), vec!["DRAFT", "ACTIVE"]);
        assert_eq!(compute_statuses(false, false, true), vec!["DEACTIVATED"]);
        assert_eq!(
            compute_statuses(true, false, true),
            vec!["DRAFT", "DEACTIVATED"]
        );
    }

    #[test]
    fn ilike_input_is_escaped() {
        assert_eq!(escape_for_ilike("a%b_c\\d"), "a\\%b\\_c\\\\d");
    }

    #[test]
    fn gate_sql_carries_the_visibility_and_reader_application_predicates() {
        assert!(VISIBILITY_AND_APPLICATION_WHERE.contains(
            "(c.\"visibility\" = 'WORKSPACE' OR c.\"createdByUserWorkspaceId\" = $2::uuid)"
        ));
        assert!(VISIBILITY_AND_APPLICATION_WHERE
            .contains("($3::uuid IS NULL OR c.\"applicationId\" = $3::uuid)"));
        assert!(AGGREGATE_COLUMNS.contains(
            "coalesce(c.\"createdByUserWorkspaceId\" IS NULL OR c.\"createdByUserWorkspaceId\" = $2::uuid, false) AS \"canChangeVisibility\""
        ));
    }

    fn filter_field(rules: Value, operator: &str) -> FieldSelection {
        test_field(
            vec![(
                "filter",
                json!({ "logicalOperator": operator, "rules": rules }),
            )],
            Vec::new(),
        )
    }

    #[test]
    fn filter_name_contains_binds_a_wildcard_ilike() {
        let rules = json!([{"fieldKey":"NAME","operand":"CONTAINS","value":"Ren"}]);
        let plan = parse_filter(&filter_field(rules, "AND"), 4).unwrap();
        assert_eq!(
            plan.predicate.as_deref(),
            Some("(c.name ILIKE $4 ESCAPE '\\')")
        );
        assert_eq!(plan.binds.len(), 1);
    }

    #[test]
    fn filter_name_does_not_contain_keeps_null_rows() {
        let rules = json!([{"fieldKey":"NAME","operand":"DOES_NOT_CONTAIN","value":"Ren"}]);
        let plan = parse_filter(&filter_field(rules, "AND"), 4).unwrap();
        assert!(plan
            .predicate
            .unwrap()
            .contains("(c.name IS NULL OR c.name NOT ILIKE $4 ESCAPE '\\')"));
    }

    #[test]
    fn filter_statuses_contains_uses_the_active_aggregate() {
        let rules = json!([{"fieldKey":"STATUSES","operand":"CONTAINS","value":"ACTIVE"}]);
        let plan = parse_filter(&filter_field(rules, "AND"), 4).unwrap();
        assert!(plan
            .predicate
            .unwrap()
            .contains("(coalesce(bool_or(v.status = 'ACTIVE'), false))"));
        assert!(plan.binds.is_empty());
    }

    #[test]
    fn filter_statuses_deactivated_negates_active() {
        let rules = json!([{"fieldKey":"STATUSES","operand":"CONTAINS","value":"DEACTIVATED"}]);
        let plan = parse_filter(&filter_field(rules, "AND"), 4).unwrap();
        assert!(plan
            .predicate
            .unwrap()
            .contains("(NOT coalesce(bool_or(v.status = 'ACTIVE'), false) AND coalesce(bool_or(v.status = 'DEACTIVATED'), false))"));
    }

    #[test]
    fn filter_is_system_is_boolean() {
        let rules = json!([{"fieldKey":"IS_SYSTEM","operand":"IS","value":"false"}]);
        let plan = parse_filter(&filter_field(rules, "AND"), 4).unwrap();
        assert_eq!(
            plan.predicate.as_deref(),
            Some("(c.\"isSystem\" = $4::boolean)")
        );
    }

    #[test]
    fn filter_joins_rules_with_the_logical_operator() {
        let rules = json!([
            {"fieldKey":"IS_SYSTEM","operand":"IS","value":"false"},
            {"fieldKey":"NAME","operand":"IS","value":"Flow"}
        ]);
        let and_plan = parse_filter(&filter_field(rules.clone(), "AND"), 4).unwrap();
        assert_eq!(
            and_plan.predicate.as_deref(),
            Some("(c.\"isSystem\" = $4::boolean AND c.name = $5)")
        );
        let or_plan = parse_filter(&filter_field(rules, "OR"), 4).unwrap();
        assert!(or_plan.predicate.unwrap().contains(" OR "));
    }

    #[test]
    fn filter_rejects_unknown_field_key_and_operand() {
        let bad_field = json!([{"fieldKey":"NOPE","operand":"IS","value":"x"}]);
        let error = parse_filter(&filter_field(bad_field, "AND"), 4)
            .expect_err("unknown field key rejected");
        assert!(error
            .message
            .contains("Value \"NOPE\" does not exist in \"CoreWorkflowFilterFieldKey\" enum."));
        let bad_operand = json!([{"fieldKey":"NAME","operand":"NOPE","value":"x"}]);
        let error = parse_filter(&filter_field(bad_operand, "AND"), 4)
            .expect_err("unknown operand rejected");
        assert!(error
            .message
            .contains("Value \"NOPE\" does not exist in \"CoreWorkflowFilterOperand\" enum."));
    }

    #[test]
    fn enum_membership_errors_carry_the_reference_suggestion_rule() {
        let bad_field = json!([{"fieldKey":"NOPE","operand":"IS","value":"x"}]);
        let error = parse_filter(&filter_field(bad_field, "AND"), 4)
            .expect_err("unknown field key rejected");
        assert_eq!(
            error.message,
            "Value \"NOPE\" does not exist in \"CoreWorkflowFilterFieldKey\" enum. \
             Did you mean the enum value \"NAME\"?"
        );

        let bad_operand = json!([{"fieldKey":"NAME","operand":"NOPE","value":"x"}]);
        let error = parse_filter(&filter_field(bad_operand, "AND"), 4)
            .expect_err("unknown operand rejected");
        assert_eq!(
            error.message,
            "Value \"NOPE\" does not exist in \"CoreWorkflowFilterOperand\" enum."
        );

        let bad_direction = test_field(vec![("orderByDirection", json!("SIDEWAYS"))], Vec::new());
        let error = resolve_enum(
            &bad_direction,
            "orderByDirection",
            ORDER_BY_DIRECTION_TYPE,
            &ORDER_BY_DIRECTIONS,
            "DESC",
        )
        .expect_err("unknown direction rejected");
        assert_eq!(
            error.message,
            "Value \"SIDEWAYS\" does not exist in \"CoreWorkflowOrderByDirection\" enum."
        );
    }

    #[test]
    fn filter_rejects_an_unsupported_operand_on_a_field() {
        let rules = json!([{"fieldKey":"NAME","operand":"IS_BEFORE","value":"2024-01-01"}]);
        let error = parse_filter(&filter_field(rules, "AND"), 4)
            .expect_err("IS_BEFORE is not a NAME operand in the reference");
        assert!(error
            .message
            .contains("Operand IS_BEFORE is not supported on field NAME"));
    }

    fn filter_argument(value: Value) -> FieldSelection {
        test_field(vec![("filter", value)], Vec::new())
    }

    #[test]
    fn filter_input_shape_uses_the_reference_validation_wording() {
        let cases = [
            (
                json!("nope"),
                "Expected type \"CoreWorkflowFilterInput\" to be an object.",
            ),
            (
                json!({"rules": []}),
                "Field \"logicalOperator\" of required type \"CoreWorkflowFilterLogicalOperator!\" was not provided.",
            ),
            (
                json!({"logicalOperator": "AND"}),
                "Field \"rules\" of required type \"[CoreWorkflowFilterRuleInput!]!\" was not provided.",
            ),
            (
                json!({"logicalOperator": "NOT_A_LOGIC", "rules": []}),
                "Value \"NOT_A_LOGIC\" does not exist in \"CoreWorkflowFilterLogicalOperator\" enum.",
            ),
            (
                json!({"logicalOperator": "AND", "rules": [], "bogusKey": 1}),
                "Field \"bogusKey\" is not defined by type \"CoreWorkflowFilterInput\".",
            ),
            (
                json!({"logicalOperator": "AND", "rules": [{"bogusKey": 1}]}),
                "Field \"fieldKey\" of required type \"CoreWorkflowFilterFieldKey!\" was not provided.",
            ),
            (
                json!({"logicalOperator": "AND", "rules": [null]}),
                "Expected non-nullable type \"CoreWorkflowFilterRuleInput!\" not to be null.",
            ),
            (
                json!({"logicalOperator": "AND", "rules": ["nope"]}),
                "Expected type \"CoreWorkflowFilterRuleInput\" to be an object.",
            ),
            (
                json!({"logicalOperator": "AND", "rules": [{"fieldKey": "NAME", "operand": "IS", "value": {"a": 1}}]}),
                "String cannot represent a non string value: { a: 1 }",
            ),
        ];

        for (value, message) in cases {
            let error = parse_filter(&filter_argument(value), 4).expect_err(message);
            assert!(error.message.contains(message), "{:?}", error.message);
        }
    }

    #[test]
    fn unknown_rule_key_reports_after_the_rule_required_fields() {
        let value = json!({
            "logicalOperator": "AND",
            "bogusKey": 1,
            "rules": [{"bogusRuleKey": 1}],
        });
        let error = parse_filter(&filter_argument(value), 4)
            .expect_err("rule required fields outrank the filter unknown key");
        assert!(error.message.contains(
            "Field \"fieldKey\" of required type \"CoreWorkflowFilterFieldKey!\" was not provided."
        ));
    }

    #[test]
    fn a_single_rule_object_is_coerced_into_the_rule_list() {
        let value = json!({
            "logicalOperator": "AND",
            "rules": {"fieldKey": "NAME", "operand": "CONTAINS", "value": "Ren"},
        });
        let plan = parse_filter(&filter_argument(value), 4).expect("single rule coerced");
        assert_eq!(
            plan.predicate.as_deref(),
            Some("(c.name ILIKE $4 ESCAPE '\\')")
        );
    }

    #[test]
    fn enum_argument_errors_name_the_reference_enum_types() {
        let error = resolve_enum(
            &test_field(vec![("orderBy", json!("NOT_A_FIELD"))], Vec::new()),
            "orderBy",
            ORDER_BY_FIELD_TYPE,
            &ORDER_BY_FIELDS,
            "UPDATED_AT",
        )
        .expect_err("unknown orderBy rejected");
        assert!(error.message.contains(
            "Value \"NOT_A_FIELD\" does not exist in \"CoreWorkflowOrderByField\" enum."
        ));

        let error = resolve_enum(
            &test_field(vec![("orderBy", json!(5))], Vec::new()),
            "orderBy",
            ORDER_BY_FIELD_TYPE,
            &ORDER_BY_FIELDS,
            "UPDATED_AT",
        )
        .expect_err("non-string orderBy rejected");
        assert!(error
            .message
            .contains("Enum \"CoreWorkflowOrderByField\" cannot represent non-string value: 5."));

        let error = resolve_enum(
            &test_field(vec![("orderByDirection", json!("SIDEWAYS"))], Vec::new()),
            "orderByDirection",
            ORDER_BY_DIRECTION_TYPE,
            &ORDER_BY_DIRECTIONS,
            "DESC",
        )
        .expect_err("unknown direction rejected");
        assert!(error.message.contains(
            "Value \"SIDEWAYS\" does not exist in \"CoreWorkflowOrderByDirection\" enum."
        ));
    }

    #[test]
    fn a_non_integer_first_carries_the_reference_scalar_message() {
        let error = parse_first(&test_field(vec![("first", json!(1.5))], Vec::new()))
            .expect_err("float rejected");
        assert!(error
            .message
            .contains("Int cannot represent non-integer value: 1.5"));
        let error = parse_first(&test_field(vec![("first", json!("60"))], Vec::new()))
            .expect_err("string rejected");
        assert!(error
            .message
            .contains("Int cannot represent non-integer value: \"60\""));
    }

    #[test]
    fn a_missing_value_outranks_the_operand_specific_message() {
        let cases = [
            (
                json!([{"fieldKey": "NAME", "operand": "IS"}]),
                "Operand IS on field NAME requires a value",
            ),
            (
                json!([{"fieldKey": "NAME", "operand": "CONTAINS", "value": "   "}]),
                "Operand CONTAINS on field NAME requires a value",
            ),
            (
                json!([{"fieldKey": "UPDATED_AT", "operand": "IS_BEFORE"}]),
                "Operand IS_BEFORE on field UPDATED_AT requires a value",
            ),
            (
                json!([{"fieldKey": "STATUSES", "operand": "CONTAINS"}]),
                "Operand CONTAINS on field STATUSES requires a value",
            ),
            (
                json!([{"fieldKey": "IS_SYSTEM", "operand": "IS"}]),
                "Operand IS on field IS_SYSTEM requires a value",
            ),
            (
                json!([{"fieldKey": "UPDATED_AT", "operand": "IS_RELATIVE"}]),
                "Operand IS_RELATIVE on field UPDATED_AT requires a value",
            ),
        ];

        for (rules, message) in cases {
            let error = parse_filter(&filter_field(rules, "AND"), 4).expect_err(message);
            assert!(error.message.contains(message), "{:?}", error.message);
        }

        let rules =
            json!([{"fieldKey": "UPDATED_AT", "operand": "IS_RELATIVE", "value": "LAST_7_DAYS"}]);
        let error = parse_filter(&filter_field(rules, "AND"), 4)
            .expect_err("the reference has no accepted relative value shape");
        assert!(error.message.contains(
            "Operand IS_RELATIVE on field UPDATED_AT requires a relative date filter value"
        ));

        let unsupported = json!([{"fieldKey": "NAME", "operand": "IS_BEFORE"}]);
        let error = parse_filter(&filter_field(unsupported, "AND"), 4)
            .expect_err("support outranks the value requirement");
        assert!(error
            .message
            .contains("Operand IS_BEFORE is not supported on field NAME"));
    }

    #[test]
    fn cursor_round_trips_sort_value_and_id() {
        let id = Uuid::new_v4();
        let mut data = CursorData::new();
        data.insert(
            String::from("sortValue"),
            json!("2024-01-01T00:00:00.000000Z"),
        );
        data.insert(String::from("id"), json!(id.to_string()));
        let encoded = encode_cursor_data(&data);
        let decoded = decode_cursor(&encoded).expect("decodes");
        assert_eq!(
            decoded.get("id").and_then(Value::as_str).unwrap(),
            id.to_string()
        );
        assert_eq!(
            decoded.get("sortValue").and_then(Value::as_str).unwrap(),
            "2024-01-01T00:00:00.000000Z"
        );
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::workflow::test_support::drop_workflow_workspace;
    use crate::workflow::test_support::insert_full_access_role;
    use crate::workflow::test_support::seeded_workflow_workspace;

    fn full_selection() -> Vec<FieldSelection> {
        vec![
            sel(
                "edges",
                vec![
                    sel(
                        "node",
                        vec![
                            leaf("id"),
                            leaf("name"),
                            leaf("visibility"),
                            leaf("updatedAt"),
                            leaf("statuses"),
                        ],
                    ),
                    leaf("cursor"),
                ],
            ),
            leaf("totalCount"),
            sel("pageInfo", vec![leaf("endCursor"), leaf("hasNextPage")]),
            sel(
                "runSummaries",
                vec![
                    leaf("coreWorkflowId"),
                    leaf("runCountLast14Days"),
                    leaf("isRunCountLowerBound"),
                    sel(
                        "recentRuns",
                        vec![leaf("id"), leaf("status"), leaf("createdAt")],
                    ),
                ],
            ),
        ]
    }

    fn member_auth(user_id: Uuid, workspace_id: Uuid, user_workspace_id: Uuid) -> AuthContext {
        AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: Some(Uuid::new_v4()),
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    async fn member_with_workflows_access(
        workspace: &crate::workflow::test_support::WorkflowWorkspace,
    ) -> AuthContext {
        let user_id = Uuid::new_v4();
        sqlx::query("UPDATE core.\"workspace\" SET \"activationStatus\" = 'ACTIVE' WHERE id = $1")
            .bind(workspace.workspace_id())
            .execute(workspace.pool())
            .await
            .expect("activate the workspace so member role flags resolve");
        sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("core-workflows-{}@example.test", user_id.simple()))
            .execute(workspace.pool())
            .await
            .expect("core workflows test user");
        let user_workspace_id = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(workspace.workspace_id())
        .fetch_one(workspace.pool())
        .await
        .expect("core workflows test membership");
        let role_id = insert_full_access_role(
            workspace.pool(),
            workspace.workspace_id(),
            workspace.application_id,
            "Core Workflows Accessor",
        )
        .await;
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(workspace.workspace_id())
        .bind(role_id)
        .bind(user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(workspace.application_id)
        .execute(workspace.pool())
        .await
        .expect("core workflows role target");
        member_auth(user_id, workspace.workspace_id(), user_workspace_id)
    }

    async fn insert_workflow(
        workspace: &crate::workflow::test_support::WorkflowWorkspace,
        name: &str,
        visibility: &str,
        created_by_user_workspace_id: Option<Uuid>,
        updated_at: DateTime<Utc>,
    ) -> Uuid {
        let workflow_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.workflow \
             (id, \"universalIdentifier\", name, \"applicationId\", \"workspaceId\", visibility, \
              \"createdByUserWorkspaceId\", \"updatedAt\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(workflow_id)
        .bind(Uuid::new_v4())
        .bind(name)
        .bind(workspace.application_id)
        .bind(workspace.workspace_id())
        .bind(visibility)
        .bind(created_by_user_workspace_id)
        .bind(updated_at)
        .execute(workspace.pool())
        .await
        .unwrap_or_else(|error| panic!("inserting workflow {name}: {error}"));
        workflow_id
    }

    #[tokio::test]
    async fn empty_workspace_returns_no_edges_and_zero_total() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let Some(workspace) = seeded_workflow_workspace(&url).await else {
            return;
        };
        let auth = member_with_workflows_access(&workspace).await;
        let field = test_field(vec![("first", json!(60))], full_selection());
        let connection = core_workflows(&workspace.state, workspace.workspace_id(), &auth, &field)
            .await
            .expect("empty workspace answers");
        assert_eq!(connection["edges"].as_array().unwrap().len(), 0);
        assert_eq!(connection["totalCount"], json!(0));
        assert_eq!(connection["pageInfo"]["hasNextPage"], json!(false));
        assert_eq!(connection["pageInfo"]["endCursor"], Value::Null);
        assert_eq!(connection["runSummaries"].as_array().unwrap().len(), 0);
        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn paginates_first_after_and_reports_total_count() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let Some(workspace) = seeded_workflow_workspace(&url).await else {
            return;
        };
        let auth = member_with_workflows_access(&workspace).await;
        let base = Utc::now();
        insert_workflow(
            &workspace,
            "Older",
            "WORKSPACE",
            None,
            base - chrono::Duration::days(2),
        )
        .await;
        insert_workflow(
            &workspace,
            "Middle",
            "WORKSPACE",
            None,
            base - chrono::Duration::days(1),
        )
        .await;
        insert_workflow(&workspace, "Newest", "WORKSPACE", None, base).await;

        let first_page = core_workflows(
            &workspace.state,
            workspace.workspace_id(),
            &auth,
            &test_field(vec![("first", json!(2))], full_selection()),
        )
        .await
        .expect("first page");
        assert_eq!(first_page["totalCount"], json!(3));
        assert_eq!(first_page["edges"].as_array().unwrap().len(), 2);
        assert_eq!(first_page["pageInfo"]["hasNextPage"], json!(true));
        assert_eq!(first_page["edges"][0]["node"]["name"], json!("Newest"));
        assert_eq!(first_page["edges"][1]["node"]["name"], json!("Middle"));
        let end_cursor = first_page["pageInfo"]["endCursor"]
            .as_str()
            .unwrap()
            .to_string();

        let second_page = core_workflows(
            &workspace.state,
            workspace.workspace_id(),
            &auth,
            &test_field(
                vec![("first", json!(2)), ("after", json!(end_cursor))],
                full_selection(),
            ),
        )
        .await
        .expect("second page");
        assert_eq!(second_page["totalCount"], json!(3));
        assert_eq!(second_page["edges"].as_array().unwrap().len(), 1);
        assert_eq!(second_page["pageInfo"]["hasNextPage"], json!(false));
        assert_eq!(second_page["edges"][0]["node"]["name"], json!("Older"));
        assert_eq!(second_page["runSummaries"].as_array().unwrap().len(), 1);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn visibility_gate_hides_other_creators_private_workflows() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let Some(workspace) = seeded_workflow_workspace(&url).await else {
            return;
        };
        let auth = member_with_workflows_access(&workspace).await;
        let own_uw = auth.user_workspace_id.unwrap();
        let other_user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.\"user\" (id, email) VALUES ($1, $2)")
            .bind(other_user_id)
            .bind(format!(
                "core-workflows-other-{}@example.test",
                other_user_id.simple()
            ))
            .execute(workspace.pool())
            .await
            .expect("other creator user");
        let other_uw = sqlx::query_scalar::<_, Uuid>(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(other_user_id)
        .bind(workspace.workspace_id())
        .fetch_one(workspace.pool())
        .await
        .expect("other creator membership");
        let now = Utc::now();
        insert_workflow(&workspace, "Shared", "WORKSPACE", None, now).await;
        insert_workflow(&workspace, "MinePrivate", "PRIVATE", Some(own_uw), now).await;
        insert_workflow(&workspace, "TheirsPrivate", "PRIVATE", Some(other_uw), now).await;

        let connection = core_workflows(
            &workspace.state,
            workspace.workspace_id(),
            &auth,
            &test_field(vec![("first", json!(60))], full_selection()),
        )
        .await
        .expect("visibility filtered list");
        assert_eq!(connection["totalCount"], json!(2));
        let names = connection["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|edge| edge["node"]["name"].as_str().unwrap().to_string())
            .collect::<Vec<_>>();
        assert!(names.contains(&"Shared".to_string()));
        assert!(names.contains(&"MinePrivate".to_string()));
        assert!(!names.contains(&"TheirsPrivate".to_string()));

        drop_workflow_workspace(&workspace).await;
    }
}
