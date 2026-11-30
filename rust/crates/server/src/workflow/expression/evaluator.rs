use std::collections::HashMap;

use chrono::DateTime;
use chrono::Utc;
use std::collections::BTreeMap;

use serde_json::Value;

use crate::metadata::flat::FieldMetadataType;

use super::fields::get_validation_rule_previous_value_field_path;
use super::fields::resolve_validation_rule_identifier_path;
use super::fields::ValidationRuleBindings;
use super::fields::ValidationRuleFieldDescriptor;
use super::fields::VALIDATION_RULE_EXPRESSION_MAX_LENGTH;
use super::fields::VALIDATION_RULE_NOW_VARIABLE_NAME;
use super::fields::VALIDATION_RULE_PREVIOUS_VARIABLE_NAME;
use super::functions::add_to_expression_date;
use super::functions::compute_expression_date_difference;
use super::functions::get_expression_date_part;
use super::functions::is_validation_rule_date_in_relative_range;
use super::functions::is_validation_rule_value_empty;
use super::functions::truncate_expression_date;
use super::parser::parse_expression;
use super::parser::BinaryOperator;
use super::parser::Expression;
use super::parser::UnaryOperator;
use super::tokenizer::meaningful_tokens;
use super::tokenizer::TokenType;
use super::value::RuleValue;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpressionError {
    pub message: String,
    pub code: String,
}

impl ExpressionError {
    fn new(message: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: code.into(),
        }
    }
}

impl From<super::functions::FunctionError> for ExpressionError {
    fn from(error: super::functions::FunctionError) -> Self {
        Self {
            message: error.message,
            code: String::from(error.code),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CompiledExpression {
    expression: Expression,
    identifier_paths: Vec<String>,
    bindings: ValidationRuleBindings,
}

impl CompiledExpression {
    pub fn bindings(&self) -> &ValidationRuleBindings {
        &self.bindings
    }

    pub fn identifier_paths(&self) -> &[String] {
        &self.identifier_paths
    }
}

#[derive(Debug, Clone)]
pub enum CompilationResult {
    Valid(CompiledExpression),
    Invalid {
        error_message: String,
        error_code: String,
    },
}

fn collect_identifier_paths(expression: &Expression, paths: &mut Vec<String>) {
    match expression {
        Expression::Path(path) => {
            if !paths.contains(path) {
                paths.push(path.clone());
            }
        }
        Expression::Call { arguments, .. } => {
            for argument in arguments {
                collect_identifier_paths(argument, paths);
            }
        }
        Expression::Unary { operand, .. } => collect_identifier_paths(operand, paths),
        Expression::Binary { left, right, .. } => {
            collect_identifier_paths(left, paths);
            collect_identifier_paths(right, paths);
        }
        _ => {}
    }
}

fn spaced_member_dot_path(expression: &str) -> Option<String> {
    let tokens = meaningful_tokens(expression);

    if tokens.len() < 3 {
        return None;
    }

    for index in 1..tokens.len() - 1 {
        let token = &tokens[index];
        if token.token_type != TokenType::Symbol || token.text != "." {
            continue;
        }
        let previous = &tokens[index - 1];
        let next = &tokens[index + 1];
        if previous.token_type == TokenType::Path && next.token_type == TokenType::Path {
            return Some(format!("{}.{}", previous.text, next.text));
        }
    }

    None
}

pub fn compile_validation_rule_expression(
    expression: &str,
    fields: &[ValidationRuleFieldDescriptor],
) -> CompilationResult {
    if expression.trim().is_empty() {
        return CompilationResult::Invalid {
            error_message: String::from("Expression is empty"),
            error_code: String::from("EMPTY_EXPRESSION"),
        };
    }

    if expression.chars().count() > VALIDATION_RULE_EXPRESSION_MAX_LENGTH {
        return CompilationResult::Invalid {
            error_message: format!(
                "Expression is longer than {VALIDATION_RULE_EXPRESSION_MAX_LENGTH} characters"
            ),
            error_code: String::from("EXPRESSION_TOO_LONG"),
        };
    }

    let tokens = meaningful_tokens(expression);
    if tokens
        .iter()
        .any(|token| token.token_type == TokenType::Symbol && token.text == "[")
    {
        return CompilationResult::Invalid {
            error_message: String::from("Bracket access is not supported, use dot access instead"),
            error_code: String::from("BRACKET_ACCESS"),
        };
    }

    let parsed = match parse_expression(expression) {
        Ok(parsed) => parsed,
        Err(error) => {
            return CompilationResult::Invalid {
                error_message: error.message,
                error_code: String::from(error.code),
            }
        }
    };

    if let Some(path) = spaced_member_dot_path(expression) {
        return CompilationResult::Invalid {
            error_message: format!("Write {path} without spaces around the dot"),
            error_code: String::from("SPACED_MEMBER_DOT"),
        };
    }

    let mut identifier_paths = Vec::new();
    collect_identifier_paths(&parsed, &mut identifier_paths);

    let mut bindings = ValidationRuleBindings::new();
    for path in &identifier_paths {
        match resolve_validation_rule_identifier_path(path, fields) {
            Ok(resolved) => {
                for (key, value) in resolved {
                    bindings.insert(key, value);
                }
            }
            Err(error) => {
                return CompilationResult::Invalid {
                    error_message: error.message,
                    error_code: String::from(error.code),
                }
            }
        }
    }

    let evaluator = ValidationRuleEvaluator {
        expression: parsed.clone(),
        identifier_paths: identifier_paths.clone(),
        field_by_name: fields
            .iter()
            .map(|field| (field.name.clone(), field.clone()))
            .collect(),
    };

    if let EvaluationResult::Errored { error_message, .. } =
        evaluator.evaluate(&Value::Object(serde_json::Map::new()), None, "1970-01-01T00:00:00.000Z")
    {
        return CompilationResult::Invalid {
            error_message,
            error_code: String::from("INVALID_SYNTAX"),
        };
    }

    CompilationResult::Valid(CompiledExpression {
        expression: parsed,
        identifier_paths,
        bindings,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvaluationResult {
    Passed,
    Failed,
    Errored {
        error_message: String,
        error_code: Option<String>,
    },
}

#[derive(Debug, Clone)]
pub struct ValidationRuleEvaluator {
    expression: Expression,
    identifier_paths: Vec<String>,
    field_by_name: HashMap<String, ValidationRuleFieldDescriptor>,
}

impl ValidationRuleEvaluator {
    pub fn new(
        expression: &str,
        fields: &[ValidationRuleFieldDescriptor],
    ) -> Result<Self, ExpressionError> {
        match compile_validation_rule_expression(expression, fields) {
            CompilationResult::Valid(compiled) => Ok(Self {
                expression: compiled.expression,
                identifier_paths: compiled.identifier_paths,
                field_by_name: fields
                    .iter()
                    .map(|field| (field.name.clone(), field.clone()))
                    .collect(),
            }),
            CompilationResult::Invalid {
                error_message,
                error_code,
            } => Err(ExpressionError::new(error_message, error_code)),
        }
    }

    pub fn evaluate(
        &self,
        record: &Value,
        previous_record: Option<&Value>,
        now: &str,
    ) -> EvaluationResult {
        let context = self.build_context(record, previous_record, now, false);

        let result = match self.evaluate_expression(&self.expression, &context, now) {
            Ok(value) => value,
            Err(error) => {
                return EvaluationResult::Errored {
                    error_message: error.message,
                    error_code: Some(error.code),
                }
            }
        };

        match result {
            RuleValue::Boolean(true) => EvaluationResult::Passed,
            RuleValue::Boolean(false) => EvaluationResult::Failed,
            _ => EvaluationResult::Errored {
                error_message: String::from("Expression did not return true or false"),
                error_code: Some(String::from("NON_BOOLEAN_RESULT")),
            },
        }
    }

    fn build_context(
        &self,
        record: &Value,
        previous_record: Option<&Value>,
        now: &str,
        is_previous_context: bool,
    ) -> BTreeMap<String, RuleValue> {
        let mut context = BTreeMap::new();

        let previous_value_paths = if is_previous_context {
            Vec::new()
        } else {
            self.identifier_paths
                .iter()
                .filter_map(|path| get_validation_rule_previous_value_field_path(path))
                .collect::<Vec<_>>()
        };

        if !previous_value_paths.is_empty() {
            let previous_context = self.build_context(
                previous_record.unwrap_or(&Value::Object(serde_json::Map::new())),
                None,
                now,
                true,
            );
            context.insert(
                String::from(VALIDATION_RULE_PREVIOUS_VARIABLE_NAME),
                RuleValue::object(previous_context),
            );
        }

        for path in &self.identifier_paths {
            let segments = path.split('.').collect::<Vec<_>>();
            let Some(root_segment) = segments.first() else {
                continue;
            };

            if !is_previous_context {
                if *root_segment == VALIDATION_RULE_PREVIOUS_VARIABLE_NAME {
                    continue;
                }
                if *root_segment == VALIDATION_RULE_NOW_VARIABLE_NAME {
                    context.insert(
                        String::from(VALIDATION_RULE_NOW_VARIABLE_NAME),
                        RuleValue::String(now.to_string()),
                    );
                    continue;
                }
            }

            let root_field = self.field_by_name.get(*root_segment);
            let record_value = record.get(*root_segment);

            if !context.contains_key(*root_segment) {
                let mut root_value = normalize_leaf_value(record_value, root_field);
                register_composite_type(&mut root_value, root_field);
                context.insert((*root_segment).to_string(), root_value);
            }

            materialize_path(
                &mut context,
                &segments,
                0,
                root_field,
                &self.field_by_name,
            );
        }

        context
    }

    fn evaluate_expression(
        &self,
        expression: &Expression,
        context: &BTreeMap<String, RuleValue>,
        now: &str,
    ) -> Result<RuleValue, ExpressionError> {
        match expression {
            Expression::Number(value) => Ok(RuleValue::Number(*value)),
            Expression::String(value) => Ok(RuleValue::String(value.clone())),
            Expression::Boolean(value) => Ok(RuleValue::Boolean(*value)),
            Expression::Path(path) => Ok(resolve_context_path(context, path)),
            Expression::Unary { operator, operand } => {
                let value = self.evaluate_expression(operand, context, now)?;
                Ok(apply_unary(*operator, value))
            }
            Expression::Binary {
                operator,
                left,
                right,
            } => {
                let left_value = self.evaluate_expression(left, context, now)?;
                let right_value = self.evaluate_expression(right, context, now)?;
                apply_binary(*operator, left_value, right_value)
            }
            Expression::Call { name, arguments } => {
                let mut values = Vec::with_capacity(arguments.len());
                for argument in arguments {
                    values.push(self.evaluate_expression(argument, context, now)?);
                }
                call_function(name.as_str(), &values, now)
            }
        }
    }
}

fn normalize_leaf_value(
    value: Option<&Value>,
    field: Option<&ValidationRuleFieldDescriptor>,
) -> RuleValue {
    match value {
        None | Some(Value::Null) => {
            if field.is_some_and(|field| field.field_type == FieldMetadataType::Boolean) {
                return RuleValue::Boolean(false);
            }
            RuleValue::Null
        }
        Some(value) => RuleValue::from_json(value),
    }
}

fn register_composite_type(
    value: &mut RuleValue,
    field: Option<&ValidationRuleFieldDescriptor>,
) {
    let Some(field) = field else {
        return;
    };

    let Some(composite_type) = composite_field_type(&field.field_type) else {
        return;
    };

    if let RuleValue::Object {
        composite_type: slot,
        ..
    } = value
    {
        *slot = Some(composite_type);
    }
}

fn composite_field_type(field_type: &FieldMetadataType) -> Option<FieldMetadataType> {
    super::fields::composite_type_properties(field_type)
        .map(|_| field_type.clone())
}

fn materialize_path(
    container: &mut BTreeMap<String, RuleValue>,
    segments: &[&str],
    index: usize,
    root_field: Option<&ValidationRuleFieldDescriptor>,
    field_by_name: &HashMap<String, ValidationRuleFieldDescriptor>,
) {
    let Some(segment) = segments.get(index) else {
        return;
    };

    if index + 1 == segments.len() {
        let current = container.get(*segment).cloned();
        let field = field_for_segment(root_field, field_by_name, segments, index);
        container.insert(
            (*segment).to_string(),
            normalize_rule_value(current, field),
        );
        return;
    }

    let value = container.get(*segment).cloned().unwrap_or(RuleValue::Undefined);

    let (mut child, composite_type, is_placeholder) = match value {
        RuleValue::Undefined | RuleValue::Null => (BTreeMap::new(), None, true),
        RuleValue::Placeholder(fields) => (fields, None, true),
        RuleValue::Object {
            fields,
            composite_type,
        } => (fields, composite_type, false),
        other => {
            container.insert((*segment).to_string(), other);
            return;
        }
    };

    if index == 0 {
        let next_segment = segments[index + 1];
        let target_field = root_field
            .and_then(|field| field.relation_target_fields.as_ref())
            .and_then(|targets| targets.iter().find(|target| target.name == *next_segment));

        if let Some(current) = child.get_mut(next_segment) {
            register_composite_type(current, target_field);
        }
    }

    materialize_path(&mut child, segments, index + 1, root_field, field_by_name);

    let rebuilt = if is_placeholder {
        RuleValue::Placeholder(child)
    } else {
        RuleValue::Object {
            fields: child,
            composite_type,
        }
    };

    container.insert((*segment).to_string(), rebuilt);
}

fn field_for_segment<'a>(
    root_field: Option<&'a ValidationRuleFieldDescriptor>,
    field_by_name: &'a HashMap<String, ValidationRuleFieldDescriptor>,
    segments: &[&str],
    index: usize,
) -> Option<&'a ValidationRuleFieldDescriptor> {
    if index == 0 {
        return root_field;
    }

    root_field
        .and_then(|field| field.relation_target_fields.as_ref())
        .and_then(|targets| {
            targets
                .iter()
                .find(|target| target.name == segments[index])
        })
        .or_else(|| field_by_name.get(segments[index]))
}

fn normalize_rule_value(
    value: Option<RuleValue>,
    field: Option<&ValidationRuleFieldDescriptor>,
) -> RuleValue {
    match value {
        None | Some(RuleValue::Undefined) | Some(RuleValue::Null) => {
            if field.is_some_and(|field| field.field_type == FieldMetadataType::Boolean) {
                return RuleValue::Boolean(false);
            }
            RuleValue::Null
        }
        Some(value) => value,
    }
}

fn resolve_context_path(context: &BTreeMap<String, RuleValue>, path: &str) -> RuleValue {
    let segments = path.split('.').collect::<Vec<_>>();
    let Some(root) = segments.first() else {
        return RuleValue::Undefined;
    };

    let mut current = match context.get(*root) {
        Some(value) => value.clone(),
        None => return RuleValue::Undefined,
    };

    for segment in &segments[1..] {
        if !current.is_plain_object() {
            return RuleValue::Undefined;
        }
        current = match current.get(segment) {
            Some(value) => value.clone(),
            None => RuleValue::Undefined,
        };
    }

    current
}

fn apply_unary(operator: UnaryOperator, value: RuleValue) -> RuleValue {
    match operator {
        UnaryOperator::Negate => RuleValue::Number(-to_number(&value)),
        UnaryOperator::Plus => RuleValue::Number(to_number(&value)),
        UnaryOperator::Not => RuleValue::Boolean(!value.is_truthy()),
    }
}

fn to_number(value: &RuleValue) -> f64 {
    match value {
        RuleValue::Undefined => f64::NAN,
        RuleValue::Null => 0.0,
        RuleValue::Placeholder(_) => f64::NAN,
        RuleValue::Boolean(value) => {
            if *value {
                1.0
            } else {
                0.0
            }
        }
        RuleValue::Number(value) => *value,
        RuleValue::String(value) => {
            let trimmed = value.trim();
            if trimmed.is_empty() {
                0.0
            } else {
                trimmed.parse::<f64>().unwrap_or(f64::NAN)
            }
        }
        RuleValue::Array(_) | RuleValue::Object { .. } => f64::NAN,
    }
}

fn to_integer(value: &RuleValue) -> i64 {
    let number = to_number(value);

    if number.is_nan() {
        return 0;
    }

    number.trunc() as i64
}

fn to_text(value: &RuleValue) -> String {
    match value {
        RuleValue::Undefined => String::from("undefined"),
        RuleValue::Null | RuleValue::Placeholder(_) => String::from("null"),
        RuleValue::Boolean(value) => String::from(if *value { "true" } else { "false" }),
        RuleValue::Number(value) => format_number(*value),
        RuleValue::String(value) => value.clone(),
        RuleValue::Array(values) => values
            .iter()
            .map(|value| match value {
                RuleValue::Undefined | RuleValue::Null => String::new(),
                other => to_text(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        RuleValue::Object { .. } => String::from("[object Object]"),
    }
}

fn format_number(value: f64) -> String {
    if value.is_nan() {
        return String::from("NaN");
    }
    if value.is_infinite() {
        return String::from(if value > 0.0 { "Infinity" } else { "-Infinity" });
    }
    if value == value.trunc() && value.abs() < 1e21 {
        return format!("{}", value as i64);
    }

    let mut formatted = format!("{value}");
    if formatted.ends_with(".0") {
        formatted.truncate(formatted.len() - 2);
    }
    formatted
}

fn strict_equals(left: &RuleValue, right: &RuleValue) -> bool {
    match (left, right) {
        (RuleValue::Undefined, RuleValue::Undefined) => true,
        (RuleValue::Null, RuleValue::Null) => true,
        (RuleValue::Boolean(left), RuleValue::Boolean(right)) => left == right,
        (RuleValue::Number(left), RuleValue::Number(right)) => left == right,
        (RuleValue::String(left), RuleValue::String(right)) => left == right,
        _ => false,
    }
}

fn comparable_value(value: &RuleValue, other: &RuleValue) -> RuleValue {
    let (RuleValue::String(text), RuleValue::String(other_text)) = (value, other) else {
        return value.clone();
    };

    if is_date_without_time(other_text) {
        return RuleValue::String(to_plain_date_string_or_self(text));
    }

    let (Some(date), Some(other_date)) = (parse_instant(text), parse_instant(other_text)) else {
        return value.clone();
    };

    if is_date_without_time(text) || is_date_without_time(other_text) {
        return value.clone();
    }

    let _ = other_date;

    RuleValue::Number(date.timestamp_nanos_opt().unwrap_or(0) as f64)
}

fn is_date_without_time(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
}

fn to_plain_date_string_or_self(value: &str) -> String {
    match parse_instant(value) {
        Some(instant) => instant.with_timezone(&Utc).format("%Y-%m-%d").to_string(),
        None => value.to_string(),
    }
}

fn parse_instant(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .ok()
        .map(|date_time| date_time.with_timezone(&Utc))
}

fn are_equal(left: &RuleValue, right: &RuleValue) -> bool {
    if matches!(left, RuleValue::String(_)) && matches!(right, RuleValue::String(_)) {
        return comparable_value(left, right) == comparable_value(right, left);
    }

    strict_equals(left, right)
}

fn compare_defined_values(
    left: &RuleValue,
    right: &RuleValue,
    compare: impl Fn(f64, f64) -> bool,
) -> RuleValue {
    if !left.is_defined() || !right.is_defined() {
        return RuleValue::Boolean(false);
    }

    let left_value = comparable_value(left, right);
    let right_value = comparable_value(right, left);

    match (&left_value, &right_value) {
        (RuleValue::Number(left), RuleValue::Number(right)) => {
            RuleValue::Boolean(compare(*left, *right))
        }
        (RuleValue::String(left), RuleValue::String(right)) => {
            let ordering = left.cmp(right);
            RuleValue::Boolean(match ordering {
                std::cmp::Ordering::Less => compare(-1.0, 0.0),
                std::cmp::Ordering::Equal => compare(0.0, 0.0),
                std::cmp::Ordering::Greater => compare(1.0, 0.0),
            })
        }
        _ => RuleValue::Boolean(false),
    }
}

fn apply_binary(
    operator: BinaryOperator,
    left: RuleValue,
    right: RuleValue,
) -> Result<RuleValue, ExpressionError> {
    Ok(match operator {
        BinaryOperator::Or => {
            if left.is_truthy() {
                left
            } else {
                right
            }
        }
        BinaryOperator::And => {
            if left.is_truthy() {
                right
            } else {
                left
            }
        }
        BinaryOperator::Equal => RuleValue::Boolean(are_equal(&left, &right)),
        BinaryOperator::NotEqual => RuleValue::Boolean(!are_equal(&left, &right)),
        BinaryOperator::GreaterThan => {
            compare_defined_values(&left, &right, |left, right| left > right)
        }
        BinaryOperator::GreaterThanOrEqual => {
            compare_defined_values(&left, &right, |left, right| left >= right)
        }
        BinaryOperator::LessThan => {
            compare_defined_values(&left, &right, |left, right| left < right)
        }
        BinaryOperator::LessThanOrEqual => {
            compare_defined_values(&left, &right, |left, right| left <= right)
        }
        BinaryOperator::In => {
            let contained = right
                .as_array()
                .map(|values| values.iter().any(|value| strict_equals(value, &left)))
                .unwrap_or(false);
            RuleValue::Boolean(contained)
        }
        BinaryOperator::Add => {
            if matches!(left, RuleValue::String(_)) || matches!(right, RuleValue::String(_)) {
                RuleValue::String(format!("{}{}", to_text(&left), to_text(&right)))
            } else {
                RuleValue::Number(to_number(&left) + to_number(&right))
            }
        }
        BinaryOperator::Subtract => {
            RuleValue::Number(to_number(&left) - to_number(&right))
        }
        BinaryOperator::Multiply => RuleValue::Number(to_number(&left) * to_number(&right)),
        BinaryOperator::Divide => RuleValue::Number(to_number(&left) / to_number(&right)),
        BinaryOperator::Remainder => RuleValue::Number(to_number(&left) % to_number(&right)),
        BinaryOperator::Power => {
            return Err(ExpressionError::new(
                "Operator ** is not allowed",
                "INVALID_SYNTAX",
            ))
        }
        BinaryOperator::BitwiseOr => {
            RuleValue::Number((to_integer(&left) | to_integer(&right)) as f64)
        }
        BinaryOperator::BitwiseXor => {
            RuleValue::Number((to_integer(&left) ^ to_integer(&right)) as f64)
        }
        BinaryOperator::BitwiseAnd => {
            RuleValue::Number((to_integer(&left) & to_integer(&right)) as f64)
        }
        BinaryOperator::LeftShift => {
            RuleValue::Number((to_integer(&left) << (to_integer(&right) & 31)) as f64)
        }
        BinaryOperator::RightShift => {
            RuleValue::Number((to_integer(&left) >> (to_integer(&right) & 31)) as f64)
        }
        BinaryOperator::UnsignedRightShift => {
            RuleValue::Number(((to_integer(&left) as u32) >> (to_integer(&right) & 31)) as f64)
        }
    })
}

fn call_function(
    name: &str,
    arguments: &[RuleValue],
    now: &str,
) -> Result<RuleValue, ExpressionError> {
    let argument = |index: usize| arguments.get(index).cloned().unwrap_or(RuleValue::Undefined);

    Ok(match name {
        "isDefined" => RuleValue::Boolean(argument(0).is_defined()),
        "isEmpty" => RuleValue::Boolean(is_validation_rule_value_empty(&argument(0))),
        "isNonEmptyString" => RuleValue::Boolean(
            argument(0)
                .as_str()
                .is_some_and(|value| !value.is_empty()),
        ),
        "includes" => {
            let container = argument(0);
            let value = argument(1);

            let contained = match &container {
                RuleValue::Array(values) => values.iter().any(|item| strict_equals(item, &value)),
                RuleValue::String(text) => match value.as_str() {
                    Some(needle) => text.contains(needle),
                    None => false,
                },
                _ => false,
            };

            RuleValue::Boolean(contained)
        }
        "arrayLength" => RuleValue::Number(
            argument(0)
                .as_array()
                .map(|values| values.len())
                .unwrap_or(0) as f64,
        ),
        "dateDiff" => {
            compute_expression_date_difference(&argument(0), &argument(1), &argument(2))?
        }
        "dateAdd" => add_to_expression_date(&argument(0), &argument(1), &argument(2))?,
        "dateTrunc" => truncate_expression_date(&argument(0), &argument(1))?,
        "datePart" => get_expression_date_part(&argument(0), &argument(1))?,
        "isInRelativeDateRange" => {
            let reference = DateTime::parse_from_rfc3339(now)
                .map(|date_time| date_time.with_timezone(&Utc))
                .unwrap_or_else(|_| {
                    DateTime::from_timestamp(0, 0).expect("the epoch is a valid time")
                });

            RuleValue::Boolean(is_validation_rule_date_in_relative_range(
                &argument(0),
                &argument(1),
                &argument(2),
                &argument(3),
                reference,
            ))
        }
        _ => {
            return Err(ExpressionError::new(
                format!("Undefined function: {name}"),
                "INVALID_SYNTAX",
            ))
        }
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::metadata::flat::RelationType;

    fn scalar(name: &str, field_type: FieldMetadataType) -> ValidationRuleFieldDescriptor {
        ValidationRuleFieldDescriptor {
            name: name.to_string(),
            field_type,
            universal_identifier: format!("uid-{name}"),
            relation_type: None,
            relation_target_fields: None,
        }
    }

    fn fields() -> Vec<ValidationRuleFieldDescriptor> {
        vec![
            scalar("employees", FieldMetadataType::Number),
            scalar("name", FieldMetadataType::Text),
            scalar("stage", FieldMetadataType::Select),
            ValidationRuleFieldDescriptor {
                name: String::from("company"),
                field_type: FieldMetadataType::Relation,
                universal_identifier: String::from("uid-company"),
                relation_type: Some(RelationType::ManyToOne),
                relation_target_fields: Some(vec![
                    scalar("employees", FieldMetadataType::Number),
                    scalar("name", FieldMetadataType::Text),
                ]),
            },
        ]
    }

    fn evaluate(expression: &str, record: Value) -> EvaluationResult {
        let evaluator =
            ValidationRuleEvaluator::new(expression, &fields()).expect("the expression compiles");
        evaluator.evaluate(&record, None, "2026-01-15T00:00:00.000Z")
    }

    #[test]
    fn a_compared_field_evaluates_against_the_record() {
        assert_eq!(
            evaluate("employees > 100", json!({"employees": 500})),
            EvaluationResult::Passed
        );
        assert_eq!(
            evaluate("employees > 100", json!({"employees": 5})),
            EvaluationResult::Failed
        );
    }

    #[test]
    fn a_missing_field_never_matches_a_comparison() {
        assert_eq!(
            evaluate("employees > 100", json!({})),
            EvaluationResult::Failed
        );
    }

    #[test]
    fn a_relation_field_reads_its_target() {
        assert_eq!(
            evaluate(
                "company.employees > 100",
                json!({"company": {"employees": 500}})
            ),
            EvaluationResult::Passed
        );
    }

    #[test]
    fn a_missing_relation_reads_as_empty() {
        assert_eq!(
            evaluate(
                "not isDefined(company.employees)",
                json!({"company": null})
            ),
            EvaluationResult::Passed
        );
    }

    #[test]
    fn a_text_comparison_is_case_sensitive() {
        assert_eq!(
            evaluate("name == 'Acme'", json!({"name": "Acme"})),
            EvaluationResult::Passed
        );
        assert_eq!(
            evaluate("name == 'Acme'", json!({"name": "acme"})),
            EvaluationResult::Failed
        );
    }

    #[test]
    fn an_expression_that_does_not_return_a_boolean_never_compiles() {
        let result = compile_validation_rule_expression("employees", &fields());
        assert!(matches!(
            result,
            CompilationResult::Invalid { error_message, .. }
                if error_message == "Expression did not return true or false"
        ));
    }

    #[test]
    fn an_unknown_field_is_refused_at_compilation() {
        let result = compile_validation_rule_expression("nope > 1", &fields());
        assert!(matches!(
            result,
            CompilationResult::Invalid { error_code, .. } if error_code == "UNKNOWN_FIELD"
        ));
    }

    #[test]
    fn a_bracket_access_is_refused_at_compilation() {
        let result = compile_validation_rule_expression("employees[0] > 1", &fields());
        assert!(matches!(
            result,
            CompilationResult::Invalid { error_code, .. } if error_code == "BRACKET_ACCESS"
        ));
    }

    #[test]
    fn a_spaced_member_dot_is_refused_at_compilation() {
        let result = compile_validation_rule_expression("company . employees > 1", &fields());
        assert!(matches!(
            result,
            CompilationResult::Invalid { error_code, .. } if error_code == "SPACED_MEMBER_DOT"
        ));
    }

    #[test]
    fn the_bindings_name_every_read_field() {
        let CompilationResult::Valid(compiled) =
            compile_validation_rule_expression("company.employees > 100", &fields())
        else {
            panic!("the expression compiles");
        };
        assert_eq!(
            compiled.bindings().get("company.employees"),
            Some(&String::from("uid-employees"))
        );
    }
}
