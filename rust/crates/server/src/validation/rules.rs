use std::collections::HashMap;
use std::collections::HashSet;

use chrono::DateTime;
use chrono::Datelike;
use chrono::Duration;
use chrono::NaiveDate;
use chrono::TimeZone;
use chrono::Timelike;
use chrono::Utc;
use serde::Serialize;
use serde_json::json;
use serde_json::Number;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::metadata::flat::FieldMetadataType;
use crate::query::runner::base::ObjectModel;
use crate::query::runner::base::RunnerSchema;
use crate::query::runner::snapshots::read_stored_records;
use crate::query::runner::RunnerError;

const MAX_REPORTED_VIOLATIONS: usize = 100;
const MAX_EXPRESSION_LENGTH: usize = 2000;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RecordValidationRuleViolation {
    pub rule_id: Uuid,
    pub message: String,
    pub field_metadata_id: Option<Uuid>,
    pub record_id: String,
    pub input_index: Option<usize>,
}

pub async fn validate_written_records(
    transaction: &mut PgConnection,
    schema: &RunnerSchema,
    model: &ObjectModel,
    record_ids: &[Uuid],
    previous_record_by_id: &HashMap<Uuid, Value>,
    input_index_by_record_id: &HashMap<Uuid, usize>,
) -> Result<(), RunnerError> {
    let validation_rules = schema.validation_rules_for_object(model.object.id);

    if validation_rules.is_empty() || record_ids.is_empty() {
        return Ok(());
    }

    let mut records =
        read_stored_records(&mut *transaction, model, &model.shape.columns, record_ids).await?;
    attach_related_records(transaction, schema, model, validation_rules, &mut records).await?;

    let mut field_types = HashMap::new();

    for field in model.fields_by_name.values() {
        field_types.insert(field.name.clone(), field.field_type);

        if let Some(relation) = model.shape.relation(&field.name) {
            if let Some(target_id) = relation.target_object_metadata_id {
                if let Ok(target) = schema.object_by_id(&target_id) {
                    for target_field in target.fields_by_name.values() {
                        field_types.insert(
                            format!("{}.{}", field.name, target_field.name),
                            target_field.field_type,
                        );
                    }
                }
            }
        }
    }

    let now = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut violations = Vec::new();
    let mut evaluation_errors = Vec::new();

    let compiled_rules = validation_rules
        .iter()
        .map(|rule| (rule, Parser::new(&rule.expression).and_then(Parser::parse)))
        .collect::<Vec<_>>();

    for record_id in record_ids {
        for (rule, expression) in &compiled_rules {
            if violations.len() + evaluation_errors.len() >= MAX_REPORTED_VIOLATIONS {
                return finish_rule_validation(violations, evaluation_errors);
            }

            let record = records.get(record_id).cloned().unwrap_or(Value::Null);
            let previous_record = previous_record_by_id.get(record_id);
            let result = match &expression {
                Ok(expression) => {
                    evaluate_expression(expression, &record, previous_record, &field_types, &now)
                        .and_then(|value| match value {
                            Value::Bool(value) => Ok(value),
                            _ => Err(String::from("Expression did not return true or false")),
                        })
                }
                Err(error) => Err(error.clone()),
            };

            let Ok(passed) = result else {
                evaluation_errors.push(RecordValidationRuleViolation {
                    rule_id: rule.id,
                    message: rule.message.clone(),
                    field_metadata_id: active_error_field_id(schema, rule.error_field_metadata_id),
                    record_id: record_id.to_string(),
                    input_index: input_index_by_record_id.get(record_id).copied(),
                });
                continue;
            };

            if !passed {
                violations.push(RecordValidationRuleViolation {
                    rule_id: rule.id,
                    message: rule.message.clone(),
                    field_metadata_id: active_error_field_id(schema, rule.error_field_metadata_id),
                    record_id: record_id.to_string(),
                    input_index: input_index_by_record_id.get(record_id).copied(),
                });
            }
        }
    }

    finish_rule_validation(violations, evaluation_errors)
}

fn finish_rule_validation(
    violations: Vec<RecordValidationRuleViolation>,
    evaluation_errors: Vec<RecordValidationRuleViolation>,
) -> Result<(), RunnerError> {
    if !evaluation_errors.is_empty() {
        return Err(RunnerError::new_with_user_friendly_and_extensions(
            "VALIDATION_RULE_EVALUATION_FAILED",
            "A validation rule could not be evaluated",
            "A validation rule could not be evaluated. Ask an admin to review it.",
            json!({ "validationRuleViolations": evaluation_errors }),
        ));
    }

    if !violations.is_empty() {
        let mut messages = Vec::new();
        for violation in &violations {
            if !messages.contains(&violation.message) {
                messages.push(violation.message.clone());
            }
        }
        let message = messages.join("; ");

        return Err(RunnerError::new_with_user_friendly_and_extensions(
            "VALIDATION_RULE_VIOLATION",
            message.clone(),
            message,
            json!({ "validationRuleViolations": violations }),
        ));
    }

    Ok(())
}

fn active_error_field_id(schema: &RunnerSchema, field_id: Option<Uuid>) -> Option<Uuid> {
    field_id.filter(|field_id| {
        schema
            .field_metadata(*field_id)
            .is_some_and(|field| field.is_active)
    })
}

async fn attach_related_records(
    transaction: &mut PgConnection,
    schema: &RunnerSchema,
    model: &ObjectModel,
    validation_rules: &[crate::metadata::flat::FlatValidationRule],
    records: &mut HashMap<Uuid, Value>,
) -> Result<(), RunnerError> {
    let relation_fields = validation_rules
        .iter()
        .flat_map(|rule| {
            rule.bindings
                .as_object()
                .into_iter()
                .flat_map(|bindings| bindings.keys())
        })
        .filter_map(|path| {
            let root = path.split('.').next()?;
            (!matches!(root, "previous" | "now")).then_some(root.to_string())
        })
        .collect::<HashSet<_>>();

    for field_name in relation_fields {
        let Some(relation) = model.shape.relation(&field_name) else {
            continue;
        };
        if relation.relation_type != crate::metadata::flat::RelationType::ManyToOne {
            continue;
        }
        let (Some(target_id), Some(join_column_name)) = (
            relation.target_object_metadata_id,
            relation.join_column_name.as_ref(),
        ) else {
            continue;
        };
        let target = schema.object_by_id(&target_id)?;
        let ids = records
            .values()
            .filter_map(|record| relation_target_id(record, &field_name, join_column_name))
            .collect::<HashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        if ids.is_empty() {
            continue;
        }
        let mut targets =
            read_stored_records(&mut *transaction, target, &target.shape.columns, &ids).await?;
        targets.retain(
            |_, record| !matches!(record.get("deletedAt"), Some(value) if !value.is_null()),
        );

        for record in records.values_mut() {
            let target_record = relation_target_id(record, &field_name, join_column_name)
                .and_then(|id| targets.get(&id).cloned())
                .unwrap_or(Value::Null);
            if let Some(object) = record.as_object_mut() {
                object.insert(field_name.clone(), target_record);
            }
        }
    }

    Ok(())
}

fn relation_target_id(record: &Value, field_name: &str, join_column_name: &str) -> Option<Uuid> {
    [join_column_name, field_name]
        .into_iter()
        .filter_map(|key| record.get(key))
        .filter_map(Value::as_str)
        .filter_map(|value| Uuid::parse_str(value).ok())
        .next()
}

#[derive(Debug, Clone, PartialEq)]
enum Expr {
    Literal(Value),
    Path(Vec<String>),
    Array(Vec<Expr>),
    Unary(String, Box<Expr>),
    Binary(String, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    String(String),
    Identifier(String),
    Operator(String),
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    Comma,
    Dot,
    End,
}

struct Parser {
    tokens: Vec<Token>,
    cursor: usize,
}

impl Parser {
    fn new(source: &str) -> Result<Self, String> {
        if source.trim().is_empty() {
            return Err(String::from("Expression is empty"));
        }
        if source.len() > MAX_EXPRESSION_LENGTH {
            return Err(format!(
                "Expression is longer than {MAX_EXPRESSION_LENGTH} characters"
            ));
        }
        Ok(Self {
            tokens: tokenize(source)?,
            cursor: 0,
        })
    }

    fn parse(mut self) -> Result<Expr, String> {
        let expression = self.parse_expression(0)?;
        if self.peek() != &Token::End {
            return Err(format!("Unexpected token {}", token_label(self.peek())));
        }
        Ok(expression)
    }

    fn parse_expression(&mut self, minimum_precedence: u8) -> Result<Expr, String> {
        let mut left = self.parse_prefix()?;

        while let Some((operator, precedence, width)) = self.infix_operator() {
            if precedence < minimum_precedence {
                break;
            }
            self.cursor += width;
            let right = self.parse_expression(precedence + 1)?;
            left = Expr::Binary(operator, Box::new(left), Box::new(right));
        }

        Ok(left)
    }

    fn parse_prefix(&mut self) -> Result<Expr, String> {
        match self.advance() {
            Token::Number(number) => number_value(number)
                .map(Expr::Literal)
                .ok_or_else(|| String::from("Invalid numeric value")),
            Token::String(text) => Ok(Expr::Literal(Value::String(text))),
            Token::Operator(operator) if matches!(operator.as_str(), "-" | "+" | "!" | "not") => {
                Ok(Expr::Unary(operator, Box::new(self.parse_expression(8)?)))
            }
            Token::Identifier(identifier) if identifier == "not" => {
                Ok(Expr::Unary(identifier, Box::new(self.parse_expression(8)?)))
            }
            Token::Identifier(identifier) if identifier == "true" => {
                Ok(Expr::Literal(Value::Bool(true)))
            }
            Token::Identifier(identifier) if identifier == "false" => {
                Ok(Expr::Literal(Value::Bool(false)))
            }
            Token::Identifier(identifier) if identifier == "null" => Ok(Expr::Literal(Value::Null)),
            Token::Identifier(identifier) => self.parse_identifier(identifier),
            Token::LeftParen => {
                let expression = self.parse_expression(0)?;
                self.expect(Token::RightParen)?;
                Ok(expression)
            }
            Token::LeftBracket => self.parse_array(),
            token => Err(format!("Unexpected token {}", token_label(&token))),
        }
    }

    fn parse_identifier(&mut self, identifier: String) -> Result<Expr, String> {
        if self.peek() == &Token::LeftParen {
            self.cursor += 1;
            let mut arguments = Vec::new();
            if self.peek() != &Token::RightParen {
                loop {
                    arguments.push(self.parse_expression(0)?);
                    if self.peek() != &Token::Comma {
                        break;
                    }
                    self.cursor += 1;
                }
            }
            self.expect(Token::RightParen)?;
            return Ok(Expr::Call(identifier, arguments));
        }

        let mut path = vec![identifier];
        while self.peek() == &Token::Dot {
            self.cursor += 1;
            match self.advance() {
                Token::Identifier(segment) => path.push(segment),
                token => {
                    return Err(format!(
                        "Unexpected token {} after dot",
                        token_label(&token)
                    ))
                }
            }
        }
        Ok(Expr::Path(path))
    }

    fn parse_array(&mut self) -> Result<Expr, String> {
        let mut entries = Vec::new();
        if self.peek() != &Token::RightBracket {
            loop {
                entries.push(self.parse_expression(0)?);
                if self.peek() != &Token::Comma {
                    break;
                }
                self.cursor += 1;
            }
        }
        self.expect(Token::RightBracket)?;
        Ok(Expr::Array(entries))
    }

    fn infix_operator(&self) -> Option<(String, u8, usize)> {
        let Token::Operator(operator) = self.peek() else {
            return None;
        };
        let (precedence, width) = match operator.as_str() {
            "or" => (1, 1),
            "and" | "&&" => (2, 1),
            "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" => (3, 1),
            "+" | "-" | "||" => (4, 1),
            "*" | "/" | "%" => (5, 1),
            _ => return None,
        };
        Some((operator.clone(), precedence, width))
    }

    fn expect(&mut self, expected: Token) -> Result<(), String> {
        let actual = self.advance();
        if actual == expected {
            Ok(())
        } else {
            Err(format!(
                "Expected {}, received {}",
                token_label(&expected),
                token_label(&actual)
            ))
        }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.cursor).unwrap_or(&Token::End)
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if token != Token::End {
            self.cursor += 1;
        }
        token
    }
}

fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let chars = source.chars().collect::<Vec<_>>();
    let mut tokens = Vec::new();
    let mut index = 0;

    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        if ch == '\'' || ch == '"' {
            let quote = ch;
            index += 1;
            let mut text = String::new();
            let mut closed = false;
            while index < chars.len() {
                let current = chars[index];
                index += 1;
                if current == quote {
                    closed = true;
                    break;
                }
                if current == '\\' {
                    let Some(escaped) = chars.get(index).copied() else {
                        break;
                    };
                    index += 1;
                    text.push(match escaped {
                        'n' => '\n',
                        'r' => '\r',
                        't' => '\t',
                        other => other,
                    });
                } else {
                    text.push(current);
                }
            }
            if !closed {
                return Err(String::from("A text value is missing its closing quote"));
            }
            tokens.push(Token::String(text));
            continue;
        }
        if ch.is_ascii_digit()
            || (ch == '.' && chars.get(index + 1).is_some_and(char::is_ascii_digit))
        {
            let start = index;
            index += 1;
            while index < chars.len()
                && (chars[index].is_ascii_digit() || matches!(chars[index], '.' | 'e' | 'E'))
            {
                if matches!(chars[index], 'e' | 'E')
                    && chars
                        .get(index + 1)
                        .is_some_and(|next| matches!(next, '+' | '-'))
                {
                    index += 1;
                }
                index += 1;
            }
            let literal = chars[start..index].iter().collect::<String>();
            let number = literal
                .parse::<f64>()
                .map_err(|_| format!("Invalid number {literal}"))?;
            tokens.push(Token::Number(number));
            continue;
        }
        if ch.is_ascii_alphabetic() || matches!(ch, '_' | '$') {
            let start = index;
            index += 1;
            while index < chars.len()
                && (chars[index].is_ascii_alphanumeric() || matches!(chars[index], '_' | '$'))
            {
                index += 1;
            }
            let identifier = chars[start..index].iter().collect::<String>();
            if matches!(identifier.as_str(), "and" | "or" | "not" | "in") {
                tokens.push(Token::Operator(identifier));
            } else {
                tokens.push(Token::Identifier(identifier));
            }
            continue;
        }

        let two = chars.get(index + 1).map(|next| format!("{ch}{next}"));
        if let Some(operator) = two
            .as_deref()
            .filter(|operator| matches!(*operator, "==" | "!=" | "<=" | ">=" | "||" | "&&"))
        {
            tokens.push(Token::Operator(operator.to_string()));
            index += 2;
            continue;
        }

        tokens.push(match ch {
            '(' => Token::LeftParen,
            ')' => Token::RightParen,
            '[' => Token::LeftBracket,
            ']' => Token::RightBracket,
            ',' => Token::Comma,
            '.' => Token::Dot,
            '+' | '-' | '*' | '/' | '%' | '<' | '>' | '!' | '=' | '?' | '^' => {
                Token::Operator(ch.to_string())
            }
            _ => return Err(format!("Unexpected character {ch:?}")),
        });
        index += 1;
    }

    tokens.push(Token::End);
    Ok(tokens)
}

fn token_label(token: &Token) -> String {
    match token {
        Token::Number(number) => number.to_string(),
        Token::String(_) => String::from("text"),
        Token::Identifier(identifier) | Token::Operator(identifier) => identifier.clone(),
        Token::LeftParen => String::from("("),
        Token::RightParen => String::from(")"),
        Token::LeftBracket => String::from("["),
        Token::RightBracket => String::from("]"),
        Token::Comma => String::from(","),
        Token::Dot => String::from("."),
        Token::End => String::from("end of expression"),
    }
}

fn number_value(value: f64) -> Option<Value> {
    Number::from_f64(value).map(Value::Number)
}

fn evaluate_expression(
    expression: &Expr,
    record: &Value,
    previous_record: Option<&Value>,
    field_types: &HashMap<String, FieldMetadataType>,
    now: &str,
) -> Result<Value, String> {
    match expression {
        Expr::Literal(value) => Ok(value.clone()),
        Expr::Array(entries) => entries
            .iter()
            .map(|entry| evaluate_expression(entry, record, previous_record, field_types, now))
            .collect::<Result<Vec<_>, _>>()
            .map(Value::Array),
        Expr::Path(path) => evaluate_path(path, record, previous_record, field_types, now),
        Expr::Unary(operator, value) => {
            let value = evaluate_expression(value, record, previous_record, field_types, now)?;
            match operator.as_str() {
                "not" | "!" => Ok(Value::Bool(!is_true(&value))),
                "-" => numeric(&value)
                    .and_then(|number| number_value(-number))
                    .ok_or_else(|| String::from("Unary minus expects a number")),
                "+" => numeric(&value)
                    .and_then(number_value)
                    .ok_or_else(|| String::from("Unary plus expects a number")),
                _ => Err(format!("Unknown unary operator {operator}")),
            }
        }
        Expr::Binary(operator, left, right) => {
            if operator == "and" || operator == "&&" {
                let left = evaluate_expression(left, record, previous_record, field_types, now)?;
                if !is_true(&left) {
                    return Ok(Value::Bool(false));
                }
                let right = evaluate_expression(right, record, previous_record, field_types, now)?;
                return Ok(Value::Bool(is_true(&right)));
            }
            if operator == "or" {
                let left = evaluate_expression(left, record, previous_record, field_types, now)?;
                if is_true(&left) {
                    return Ok(Value::Bool(true));
                }
                let right = evaluate_expression(right, record, previous_record, field_types, now)?;
                return Ok(Value::Bool(is_true(&right)));
            }

            let left = evaluate_expression(left, record, previous_record, field_types, now)?;
            let right = evaluate_expression(right, record, previous_record, field_types, now)?;
            evaluate_binary(operator, left, right)
        }
        Expr::Call(function, arguments) => {
            let values = arguments
                .iter()
                .map(|argument| {
                    evaluate_expression(argument, record, previous_record, field_types, now)
                })
                .collect::<Result<Vec<_>, _>>()?;
            if function == "isEmpty" {
                let field_type = arguments.first().and_then(|argument| match argument {
                    Expr::Path(path) => field_types.get(&path.join(".")).copied(),
                    _ => None,
                });
                return Ok(Value::Bool(is_empty(
                    values.first().unwrap_or(&Value::Null),
                    field_type,
                )));
            }
            evaluate_function(function, &values, now)
        }
    }
}

fn evaluate_path(
    path: &[String],
    record: &Value,
    previous_record: Option<&Value>,
    field_types: &HashMap<String, FieldMetadataType>,
    now: &str,
) -> Result<Value, String> {
    let Some(root) = path.first() else {
        return Err(String::from("Empty field path"));
    };
    let (source, path) = if root == "previous" {
        let Some(previous_record) = previous_record else {
            return Ok(Value::Null);
        };
        let Some((_, rest)) = path.split_first() else {
            return Err(String::from("previous is not a value"));
        };
        (previous_record, rest)
    } else if root == "now" {
        if path.len() != 1 {
            return Err(String::from("now has no subfields"));
        }
        return Ok(Value::String(now.to_string()));
    } else {
        (record, path)
    };

    let mut current = source;
    for segment in path {
        let Some(value) = current.get(segment) else {
            let field_path = path.join(".");
            if field_types.get(&field_path) == Some(&FieldMetadataType::Boolean) {
                return Ok(Value::Bool(false));
            }
            return Ok(Value::Null);
        };
        current = value;
    }
    Ok(current.clone())
}

fn evaluate_binary(operator: &str, left: Value, right: Value) -> Result<Value, String> {
    match operator {
        "==" => Ok(Value::Bool(values_equal(&left, &right))),
        "!=" => Ok(Value::Bool(!values_equal(&left, &right))),
        "<" | "<=" | ">" | ">=" => {
            let Some(ordering) = compare_defined(&left, &right) else {
                return Ok(Value::Bool(false));
            };
            Ok(Value::Bool(match operator {
                "<" => ordering.is_lt(),
                "<=" => !ordering.is_gt(),
                ">" => ordering.is_gt(),
                _ => !ordering.is_lt(),
            }))
        }
        "in" => Ok(Value::Bool(match &right {
            Value::Array(entries) => entries.iter().any(|entry| same_value_zero(&left, entry)),
            _ => false,
        })),
        "||" => {
            if let (Value::Array(left), Value::Array(right)) = (&left, &right) {
                let mut entries = left.clone();
                entries.extend(right.clone());
                return Ok(Value::Array(entries));
            }
            Ok(Value::String(format!(
                "{}{}",
                expression_string(&left),
                expression_string(&right)
            )))
        }
        "+" | "-" | "*" | "/" | "%" => {
            let (Some(left), Some(right)) = (numeric(&left), numeric(&right)) else {
                return Ok(Value::Null);
            };
            let result = match operator {
                "+" => left + right,
                "-" => left - right,
                "*" => left * right,
                "/" if right != 0.0 => left / right,
                "%" if right != 0.0 => left % right,
                _ => return Ok(Value::Null),
            };
            Ok(number_value(result).unwrap_or(Value::Null))
        }
        _ => Err(format!("Unknown operator {operator}")),
    }
}

fn evaluate_function(function: &str, values: &[Value], now: &str) -> Result<Value, String> {
    let arity = match function {
        "isDefined" | "isEmpty" | "isNonEmptyString" | "arrayLength" | "abs" | "ceil" | "floor"
        | "round" | "trunc" | "length" => Some((1, 1)),
        "includes" | "dateTrunc" | "datePart" => Some((2, 2)),
        "dateDiff" | "dateAdd" => Some((3, 3)),
        "isInRelativeDateRange" => Some((4, 4)),
        _ => return Err(format!("Unknown function {function}")),
    };
    if let Some((minimum, maximum)) = arity {
        if values.len() < minimum || values.len() > maximum {
            let expected = if minimum == maximum {
                format!("{minimum}")
            } else {
                format!("at least {minimum}")
            };
            return Err(format!(
                "{function} takes {expected} argument(s), but got {}",
                values.len()
            ));
        }
    }

    let first = values.first().unwrap_or(&Value::Null);
    match function {
        "isDefined" => Ok(Value::Bool(is_defined(first))),
        "isEmpty" => Ok(Value::Bool(is_empty(first, None))),
        "isNonEmptyString" => Ok(Value::Bool(
            first.as_str().is_some_and(|text| !text.is_empty()),
        )),
        "includes" => Ok(Value::Bool(match first {
            Value::Array(entries) => entries
                .iter()
                .any(|entry| same_value_zero(entry, &values[1])),
            Value::String(text) => values[1]
                .as_str()
                .is_some_and(|needle| text.contains(needle)),
            _ => false,
        })),
        "arrayLength" => Ok(json!(first.as_array().map(Vec::len).unwrap_or(0))),
        "abs" | "ceil" | "floor" | "round" | "trunc" => {
            let Some(value) = numeric(first) else {
                return Ok(Value::Null);
            };
            let result = match function {
                "abs" => value.abs(),
                "ceil" => value.ceil(),
                "floor" => value.floor(),
                "round" => (value + 0.5).floor(),
                _ => value.trunc(),
            };
            Ok(number_value(result).unwrap_or(Value::Null))
        }
        "length" => Ok(json!(match first {
            Value::Array(entries) => entries.len(),
            value => expression_string(value).chars().count(),
        })),
        "dateDiff" => date_diff(first, &values[1], &values[2]),
        "dateAdd" => date_add(first, &values[1], &values[2]),
        "dateTrunc" => date_trunc(first, &values[1]),
        "datePart" => date_part(first, &values[1]),
        "isInRelativeDateRange" => {
            relative_date_range(first, &values[1], &values[2], &values[3], now)
        }
        _ => Err(format!("Unknown function {function}")),
    }
}

fn numeric(value: &Value) -> Option<f64> {
    value.as_f64().filter(|number| number.is_finite())
}

fn is_true(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value
            .as_f64()
            .is_some_and(|number| number != 0.0 && !number.is_nan()),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn same_value_zero(left: &Value, right: &Value) -> bool {
    match (numeric(left), numeric(right)) {
        (Some(left), Some(right)) => left == right,
        _ => left == right,
    }
}

fn is_defined(value: &Value) -> bool {
    !value.is_null()
}

fn values_equal(left: &Value, right: &Value) -> bool {
    if let (Some(left), Some(right)) = (numeric(left), numeric(right)) {
        return left == right;
    }
    if let (Some(left), Some(right)) = (left.as_str(), right.as_str()) {
        if let (Some((left_date, left_is_date_only)), Some((right_date, right_is_date_only))) = (
            parse_date_argument_string(left),
            parse_date_argument_string(right),
        ) {
            return if left_is_date_only || right_is_date_only {
                left_date.date_naive() == right_date.date_naive()
            } else {
                left_date == right_date
            };
        }
    }
    left == right
}

fn compare_defined(left: &Value, right: &Value) -> Option<std::cmp::Ordering> {
    if !is_defined(left) || !is_defined(right) {
        return None;
    }
    if let (Some(left), Some(right)) = (numeric(left), numeric(right)) {
        return left.partial_cmp(&right);
    }
    if let (Some(left), Some(right)) = (left.as_str(), right.as_str()) {
        if let (Some((left_date, left_is_date_only)), Some((right_date, right_is_date_only))) = (
            parse_date_argument_string(left),
            parse_date_argument_string(right),
        ) {
            return if left_is_date_only || right_is_date_only {
                left_date.date_naive().partial_cmp(&right_date.date_naive())
            } else {
                left_date.partial_cmp(&right_date)
            };
        }
        return left.partial_cmp(right);
    }
    match (left.as_bool(), right.as_bool()) {
        (Some(left), Some(right)) => left.partial_cmp(&right),
        _ => None,
    }
}

fn expression_string(value: &Value) -> String {
    match value {
        Value::Null => String::from("null"),
        Value::Bool(value) => value.to_string(),
        Value::Number(value) => value.to_string(),
        Value::String(value) => value.clone(),
        Value::Array(values) => values
            .iter()
            .map(expression_string)
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => String::from("[object Object]"),
    }
}

fn is_empty(value: &Value, field_type: Option<FieldMetadataType>) -> bool {
    if value.is_null() || value.as_str() == Some("") {
        return true;
    }
    if let Some(values) = value.as_array() {
        return values.is_empty();
    }
    let Some(object) = value.as_object() else {
        return false;
    };
    let subfields: &[&str] = match field_type {
        Some(FieldMetadataType::Currency) => &["amountMicros"],
        Some(FieldMetadataType::FullName) => &["firstName", "lastName"],
        Some(FieldMetadataType::Links) => &["primaryLinkUrl"],
        Some(FieldMetadataType::Emails) => &["primaryEmail"],
        Some(FieldMetadataType::Phones) => &["primaryPhoneNumber"],
        Some(FieldMetadataType::RichText) => {
            return object
                .get("markdown")
                .and_then(Value::as_str)
                .is_none_or(|markdown| markdown.trim().is_empty());
        }
        _ => return object.values().all(|value| is_empty(value, None)),
    };
    subfields.iter().all(|subfield| {
        object
            .get(*subfield)
            .is_none_or(|value| is_empty(value, None))
    })
}

fn parse_expression_datetime(value: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(value)
        .map(|value| value.with_timezone(&Utc))
        .ok()
        .or_else(|| {
            NaiveDate::parse_from_str(value, "%Y-%m-%d")
                .ok()
                .and_then(|date| date.and_hms_opt(0, 0, 0))
                .map(|date| Utc.from_utc_datetime(&date))
        })
        .or_else(|| {
            chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S")
                .ok()
                .map(|date| Utc.from_utc_datetime(&date))
        })
}

fn parse_date_argument(value: &Value) -> Option<(DateTime<Utc>, bool)> {
    let text = value.as_str()?;
    parse_date_argument_string(text)
}

fn parse_date_argument_string(text: &str) -> Option<(DateTime<Utc>, bool)> {
    if let Ok(date) = NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        return date
            .and_hms_opt(0, 0, 0)
            .map(|date| (Utc.from_utc_datetime(&date), true));
    }
    parse_expression_datetime(text).map(|date| (date, false))
}

fn format_date_argument(value: DateTime<Utc>, date_only: bool) -> Value {
    if date_only {
        Value::String(value.format("%Y-%m-%d").to_string())
    } else {
        Value::String(value.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true))
    }
}

fn date_diff(from: &Value, to: &Value, unit: &Value) -> Result<Value, String> {
    let unit = date_unit(unit)?;
    let (Some((from, _)), Some((to, _))) = (parse_date_argument(from), parse_date_argument(to))
    else {
        return Ok(Value::Null);
    };
    let value = match unit.as_str() {
        "MINUTE" => from.signed_duration_since(to).num_seconds() / -60,
        "HOUR" => from.signed_duration_since(to).num_seconds() / -3600,
        "DAY" => (to.date_naive() - from.date_naive()).num_days(),
        "WEEK" => (to.date_naive() - from.date_naive()).num_days() / 7,
        "MONTH" | "QUARTER" | "YEAR" => {
            let raw =
                (to.year() - from.year()) as i64 * 12 + to.month() as i64 - from.month() as i64;
            let adjusted = if to.day() < from.day() && raw > 0 {
                raw - 1
            } else if to.day() > from.day() && raw < 0 {
                raw + 1
            } else {
                raw
            };
            match unit.as_str() {
                "MONTH" => adjusted,
                "QUARTER" => adjusted / 3,
                _ => adjusted / 12,
            }
        }
        _ => return Err(format!("Invalid date unit {unit}")),
    };
    Ok(json!(value))
}

fn date_add(value: &Value, amount: &Value, unit: &Value) -> Result<Value, String> {
    let unit = date_unit(unit)?;
    let Some((date, date_only)) = parse_date_argument(value) else {
        return Ok(Value::Null);
    };
    let Some(amount) = numeric(amount) else {
        return Ok(Value::Null);
    };
    let amount = amount.trunc();
    if amount.abs() > i32::MAX as f64 {
        return Ok(Value::Null);
    }
    let amount = amount as i32;
    let result = match unit.as_str() {
        "MINUTE" => date.checked_add_signed(Duration::minutes(amount as i64)),
        "HOUR" => date.checked_add_signed(Duration::hours(amount as i64)),
        "DAY" => date.checked_add_signed(Duration::days(amount as i64)),
        "WEEK" => date.checked_add_signed(Duration::weeks(amount as i64)),
        "MONTH" => date
            .checked_add_months(chrono::Months::new(amount.unsigned_abs()))
            .filter(|_| amount >= 0)
            .or_else(|| date.checked_sub_months(chrono::Months::new(amount.unsigned_abs()))),
        "QUARTER" => {
            let months = amount.saturating_mul(3);
            date.checked_add_months(chrono::Months::new(months.unsigned_abs()))
                .filter(|_| months >= 0)
                .or_else(|| date.checked_sub_months(chrono::Months::new(months.unsigned_abs())))
        }
        "YEAR" => {
            let months = amount.saturating_mul(12);
            date.checked_add_months(chrono::Months::new(months.unsigned_abs()))
                .filter(|_| months >= 0)
                .or_else(|| date.checked_sub_months(chrono::Months::new(months.unsigned_abs())))
        }
        _ => return Err(format!("Invalid date unit {unit}")),
    };
    Ok(result
        .map(|date| {
            format_date_argument(
                date,
                date_only && !matches!(unit.as_str(), "MINUTE" | "HOUR"),
            )
        })
        .unwrap_or(Value::Null))
}

fn date_trunc(value: &Value, unit: &Value) -> Result<Value, String> {
    let unit = date_unit(unit)?;
    let Some((date, date_only)) = parse_date_argument(value) else {
        return Ok(Value::Null);
    };
    let day = date.date_naive();
    let truncated = match unit.as_str() {
        "MINUTE" => date.with_second(0).and_then(|date| date.with_nanosecond(0)),
        "HOUR" => date
            .with_minute(0)
            .and_then(|date| date.with_second(0))
            .and_then(|date| date.with_nanosecond(0)),
        "DAY" => day
            .and_hms_opt(0, 0, 0)
            .map(|date| Utc.from_utc_datetime(&date)),
        "WEEK" => {
            let monday = day - Duration::days(day.weekday().num_days_from_monday() as i64);
            monday
                .and_hms_opt(0, 0, 0)
                .map(|date| Utc.from_utc_datetime(&date))
        }
        "MONTH" | "QUARTER" | "YEAR" => {
            let month = match unit.as_str() {
                "YEAR" => 1,
                "QUARTER" => (day.month0() / 3) * 3 + 1,
                _ => day.month(),
            };
            NaiveDate::from_ymd_opt(day.year(), month, 1)
                .and_then(|date| date.and_hms_opt(0, 0, 0))
                .map(|date| Utc.from_utc_datetime(&date))
        }
        _ => return Err(format!("Invalid date unit {unit}")),
    };
    Ok(truncated
        .map(|date| format_date_argument(date, date_only))
        .unwrap_or(Value::Null))
}

fn date_part(value: &Value, part: &Value) -> Result<Value, String> {
    let part = part
        .as_str()
        .ok_or_else(|| String::from("Invalid date part"))?;
    let Some((date, _)) = parse_date_argument(value) else {
        return Ok(Value::Null);
    };
    let value = match part {
        "YEAR" => date.year() as i64,
        "QUARTER" => ((date.month0() / 3) + 1) as i64,
        "MONTH" => date.month() as i64,
        "WEEK" => date.iso_week().week() as i64,
        "DAY" => date.day() as i64,
        "DAY_OF_WEEK" => date.weekday().number_from_monday() as i64,
        "HOUR" => date.hour() as i64,
        "MINUTE" => date.minute() as i64,
        _ => return Err(format!("Invalid date part {part}")),
    };
    Ok(json!(value))
}

fn date_unit(value: &Value) -> Result<String, String> {
    let unit = value
        .as_str()
        .ok_or_else(|| String::from("Invalid date unit"))?;
    if matches!(
        unit,
        "MINUTE" | "HOUR" | "DAY" | "WEEK" | "MONTH" | "QUARTER" | "YEAR"
    ) {
        Ok(unit.to_string())
    } else {
        Err(format!("Invalid date unit {unit}"))
    }
}

fn relative_date_range(
    value: &Value,
    direction: &Value,
    amount: &Value,
    unit: &Value,
    now: &str,
) -> Result<Value, String> {
    let Some((value, _)) = parse_date_argument(value) else {
        return Ok(Value::Bool(false));
    };
    let now = parse_expression_datetime(now).unwrap_or_else(Utc::now);
    let Some(direction) = direction.as_str() else {
        return Ok(Value::Bool(false));
    };
    let unit = date_unit(unit)?;
    let amount = if direction == "THIS" {
        0
    } else if let Some(amount) = numeric(amount) {
        amount.trunc().clamp(0.0, i32::MAX as f64) as i32
    } else {
        return Ok(Value::Bool(false));
    };
    let period_start = date_trunc(
        &Value::String(now.to_rfc3339()),
        &Value::String(unit.clone()),
    )?;
    let Some((period_start, _)) = parse_date_argument(&period_start) else {
        return Ok(Value::Bool(false));
    };
    let period_end = date_add(
        &Value::String(period_start.to_rfc3339()),
        &json!(1),
        &Value::String(unit.clone()),
    )?;
    let Some((period_end, _)) = parse_date_argument(&period_end) else {
        return Ok(Value::Bool(false));
    };
    let (start, end) = match direction {
        "THIS" => (period_start, period_end),
        "PAST" => {
            let start = date_add(
                &Value::String(period_start.to_rfc3339()),
                &json!(-amount),
                &Value::String(unit),
            )?;
            (
                parse_date_argument(&start)
                    .map(|value| value.0)
                    .unwrap_or(period_start),
                period_start,
            )
        }
        "NEXT" => {
            let end = date_add(
                &Value::String(period_end.to_rfc3339()),
                &json!(amount),
                &Value::String(unit),
            )?;
            (
                period_end,
                parse_date_argument(&end)
                    .map(|value| value.0)
                    .unwrap_or(period_end),
            )
        }
        _ => return Ok(Value::Bool(false)),
    };
    Ok(Value::Bool(value >= start && value < end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn evaluate(source: &str, record: &Value, previous: Option<&Value>) -> Result<Value, String> {
        let expression = Parser::new(source)?.parse()?;
        let field_types = HashMap::from([
            (String::from("active"), FieldMetadataType::Boolean),
            (String::from("amount"), FieldMetadataType::Currency),
            (
                String::from("amount.amountMicros"),
                FieldMetadataType::Numeric,
            ),
            (String::from("name"), FieldMetadataType::Text),
            (String::from("richText"), FieldMetadataType::RichText),
            (String::from("stage"), FieldMetadataType::Select),
            (String::from("tags"), FieldMetadataType::MultiSelect),
        ]);
        evaluate_expression(
            &expression,
            record,
            previous,
            &field_types,
            "2026-11-30T12:00:00.000Z",
        )
    }

    #[test]
    fn expression_rules_match_field_paths_logic_and_membership() {
        let record = json!({
            "active": true,
            "amount": { "amountMicros": 1250, "currencyCode": "USD" },
            "name": "Widget",
            "stage": "WON",
            "tags": ["HOT", "NEW"]
        });
        assert_eq!(
            evaluate(
                "active and stage == \"WON\" and amount.amountMicros > 1000 and \"HOT\" in tags and isDefined(name)",
                &record,
                None
            )
            .unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn expression_rules_match_previous_values_and_now() {
        let record = json!({ "amount": { "amountMicros": 2000 } });
        let previous = json!({ "amount": { "amountMicros": 1000 } });
        assert_eq!(
            evaluate(
                "previous.amount.amountMicros < amount.amountMicros and now == \"2026-11-30T12:00:00.000Z\"",
                &record,
                Some(&previous)
            )
            .unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn expression_rules_support_composite_emptiness_and_value_functions() {
        let record = json!({
            "amount": { "amountMicros": null, "currencyCode": "USD" },
            "name": "Widget",
            "tags": ["HOT"]
        });
        assert_eq!(
            evaluate("arrayLength(tags || tags)", &record, None).unwrap(),
            json!(2)
        );
        for expression in [
            "isEmpty(amount)",
            "arrayLength(tags || tags) == 2",
            "(name || \"!\") == \"Widget!\"",
            "round(2.5) == 3",
        ] {
            assert_eq!(
                evaluate(expression, &record, None).unwrap(),
                Value::Bool(true),
                "{expression}"
            );
        }
        assert!(
            evaluate("min(1, 2) == 1", &record, None).is_err(),
            "min is not a callable validation rule function"
        );
    }

    #[test]
    fn expression_rules_use_javascript_truthiness_and_strict_membership() {
        let record = json!({
            "name": "Widget",
            "count": 0,
            "tags": ["2026-11-30"],
            "closeDate": "2026-11-30T10:00:00.000Z"
        });
        assert_eq!(
            evaluate("name and true", &record, None).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            evaluate("not count", &record, None).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            evaluate("\"2026-11-30T10:00:00.000Z\" in tags", &record, None).unwrap(),
            Value::Bool(false)
        );
        assert_eq!(
            evaluate("includes(tags, \"2026-11-30\")", &record, None).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            evaluate("(count || \"\") == \"0\"", &record, None).unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn expression_rules_support_date_functions() {
        let record = json!({});
        assert_eq!(
            evaluate(
                "dateDiff(\"2026-11-28\", \"2026-11-30\", \"DAY\")",
                &record,
                None
            )
            .unwrap(),
            json!(2)
        );
        for expression in [
            "dateDiff(\"2026-11-28\", \"2026-11-30\", \"DAY\") == 2",
            "datePart(dateAdd(\"2026-11-30\", 1, \"DAY\"), \"DAY\") == 1",
        ] {
            assert_eq!(
                evaluate(expression, &record, None).unwrap(),
                Value::Bool(true),
                "{expression}"
            );
        }
    }

    #[test]
    fn expression_rule_in_operator_only_accepts_array_right_operands() {
        let record = json!({});
        assert_eq!(
            evaluate("\"PRIORITY\" in [\"PRIORITY\"]", &record, None).unwrap(),
            Value::Bool(true)
        );
        assert_eq!(
            evaluate("\"PRIORITY\" in \"PRIORITY\"", &record, None).unwrap(),
            Value::Bool(false)
        );
        assert_eq!(
            evaluate("includes(\"PRIORITY\", \"IOR\")", &record, None).unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn rich_text_emptiness_trims_markdown_and_date_comparisons_use_utc_days() {
        let record = json!({ "richText": { "markdown": " \n\t" } });
        assert_eq!(
            evaluate(
                "isEmpty(richText) and \"2026-12-01\" == \"2026-11-30T23:00:00-05:00\"",
                &record,
                None
            )
            .unwrap(),
            Value::Bool(true)
        );
    }

    #[test]
    fn expression_rules_reject_non_boolean_results_and_invalid_syntax() {
        let record = json!({ "name": "Widget" });
        assert_ne!(evaluate("name", &record, None).unwrap(), Value::Bool(true));
        assert!(Parser::new("name ==").and_then(Parser::parse).is_err());
    }
}
