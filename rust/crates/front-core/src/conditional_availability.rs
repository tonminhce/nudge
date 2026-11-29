use serde_json::Value as Json;
use std::cmp::Ordering;

pub const CONDITIONAL_AVAILABILITY_EXPRESSION_MAX_LENGTH: usize = 2000;
pub const CONDITIONAL_AVAILABILITY_MAX_NODE_COUNT: usize = 1000;
pub const CONDITIONAL_AVAILABILITY_MAX_DEPTH: usize = 64;

pub fn evaluate_conditional_availability_expression(
    expression: Option<&str>,
    context: &Json,
) -> bool {
    let Some(expression) = expression.filter(|value| !value.is_empty()) else {
        return true;
    };
    if expression.encode_utf16().count() > CONDITIONAL_AVAILABILITY_EXPRESSION_MAX_LENGTH {
        return false;
    }
    run(expression, context).is_ok_and(|(value, _)| value.is_true())
}
#[derive(Clone, Copy, PartialEq)]
enum Operator {
    And,
    Or,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Power,
}

impl Operator {
    fn precedence(self) -> u8 {
        match self {
            Self::And => 20,
            Self::Or => 10,
            Self::Equal
            | Self::NotEqual
            | Self::Less
            | Self::LessEqual
            | Self::Greater
            | Self::GreaterEqual => 30,
            Self::Add | Self::Subtract => 40,
            Self::Multiply | Self::Divide | Self::Remainder => 50,
            Self::Power => 70,
        }
    }
}
#[derive(Clone)]
enum Value<'a> {
    Undefined,
    Number(f64),
    Json(&'a Json),
    Owned(Json),
    Array(Vec<Value<'a>>),
}
#[rustfmt::skip]
impl<'a> Value<'a> {
    fn json(&self) -> Option<&Json> {
        match self { Self::Json(value) => Some(value), Self::Owned(value) => Some(value), _ => None }
    }
    fn is_true(&self) -> bool { self.json().and_then(Json::as_bool) == Some(true) }
    fn truthy(&self) -> bool {
        match self {
            Self::Undefined => false,
            Self::Number(value) => *value != 0.0 && !value.is_nan(),
            Self::Array(_) => true,
            _ => match self.json() {
                Some(Json::Null) => false,
                Some(Json::Bool(value)) => *value,
                Some(Json::Number(value)) => value.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
                Some(Json::String(value)) => !value.is_empty(),
                Some(_) => true,
                None => false,
            },
        }
    }
    fn defined(&self) -> bool { !matches!(self, Self::Undefined) && !self.json().is_some_and(Json::is_null) }
    fn string(&self) -> Option<&str> { self.json().and_then(Json::as_str) }
    fn number(&self) -> f64 {
        match self {
            Self::Number(value) => *value,
            Self::Undefined | Self::Array(_) => f64::NAN,
            _ => match self.json() {
                Some(Json::Number(value)) => value.as_f64().unwrap_or(f64::NAN),
                Some(Json::Bool(value)) => f64::from(*value),
                Some(Json::Null) => 0.0,
                Some(Json::String(value)) => parse_number(value),
                _ => f64::NAN,
            },
        }
    }
    fn array_len(&self) -> Option<usize> {
        match self { Self::Array(items) => Some(items.len()), _ => self.json().and_then(Json::as_array).map(Vec::len) }
    }
    fn array_item(&self, index: usize) -> Option<Value<'a>> {
        match self {
            Self::Array(items) => items.get(index).cloned(),
            Self::Json(Json::Array(items)) => items.get(index).map(Value::Json),
            _ => None,
        }
    }
}
fn boolean(value: bool) -> Value<'static> {
    Value::Owned(Json::Bool(value))
}
#[derive(Clone)]
enum Token {
    Literal(Value<'static>),
    Name(String),
    Operator(Operator),
    Not,
    Punctuation(u8),
}
#[rustfmt::skip]
fn lex(input: &str) -> Result<Vec<Token>, ()> {
    let bytes = input.as_bytes();
    let (mut position, mut tokens) = (0, Vec::new());
    while position < bytes.len() {
        let byte = bytes[position];
        let token = match byte {
            b' ' | b'\t' | b'\n' | b'\r' => { position += 1; continue }
            b'/' if bytes.get(position + 1) == Some(&b'*') => {
                position += 2;
                position = input[position..].find("*/").map_or(bytes.len(), |end| position + end + 2);
                continue;
            }
            b'\'' | b'"' => {
                let (token, next) = lex_string(input, position)?;
                position = next;
                token
            }
            b'.' if bytes.get(position + 1).is_some_and(u8::is_ascii_digit) => {
                let (number, next) = lex_number(input, position)?;
                position = next;
                Token::Literal(Value::Number(number))
            }
            b'0'..=b'9' => {
                let (number, next) = lex_number(input, position)?;
                position = next;
                Token::Literal(Value::Number(number))
            }
            b'A'..=b'Z' | b'a'..=b'z' | b'_' | b'$' => {
                let start = position;
                position += 1;
                while bytes.get(position).is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$')) { position += 1 }
                match &input[start..position] {
                    "true" => Token::Literal(boolean(true)),
                    "false" => Token::Literal(boolean(false)),
                    "null" => Token::Literal(Value::Owned(Json::Null)),
                    "and" => Token::Operator(Operator::And),
                    "or" => Token::Operator(Operator::Or),
                    "not" => Token::Not,
                    name => Token::Name(name.to_string()),
                }
            }
            b'!' if bytes.get(position + 1) == Some(&b'=') => { position += 2; Token::Operator(Operator::NotEqual) }
            b'=' if bytes.get(position + 1) == Some(&b'=') => { position += 2; Token::Operator(Operator::Equal) }
            b'<' | b'>' => {
                let equal = bytes.get(position + 1) == Some(&b'=');
                position += 1 + usize::from(equal);
                Token::Operator(match (byte, equal) {
                    (b'<', false) => Operator::Less, (b'<', true) => Operator::LessEqual,
                    (b'>', false) => Operator::Greater, _ => Operator::GreaterEqual,
                })
            }
            b'&' | b'|' if bytes.get(position + 1) == Some(&byte) => {
                position += 2;
                Token::Operator(if byte == b'&' { Operator::And } else { Operator::Or })
            }
            b'+' | b'-' | b'*' | b'/' | b'%' | b'^' => {
                position += 1;
                Token::Operator(match byte {
                    b'+' => Operator::Add, b'-' => Operator::Subtract, b'*' => Operator::Multiply,
                    b'/' => Operator::Divide, b'%' => Operator::Remainder, _ => Operator::Power,
                })
            }
            b'!' => { position += 1; Token::Not }
            b'(' | b')' | b'[' | b']' | b',' | b'.' => { position += 1; Token::Punctuation(byte) }
            _ => return Err(()),
        };
        tokens.push(token);
    }
    Ok(tokens)
}
#[rustfmt::skip]
fn lex_string(input: &str, start: usize) -> Result<(Token, usize), ()> {
    let quote = input.as_bytes()[start];
    let (mut position, mut value) = (start + 1, String::new());
    while position < input.len() {
        let byte = input.as_bytes()[position];
        if byte == quote { return Ok((Token::Literal(Value::Owned(Json::String(value))), position + 1)) }
        if byte != b'\\' {
            let character = input[position..].chars().next().ok_or(())?;
            value.push(character);
            position += character.len_utf8();
            continue;
        }
        position += 1;
        let escaped = *input.as_bytes().get(position).ok_or(())?;
        position += 1;
        match escaped {
            b'\'' | b'"' | b'\\' | b'/' => value.push(escaped as char),
            b'b' => value.push('\u{8}'), b'f' => value.push('\u{c}'), b'n' => value.push('\n'),
            b'r' => value.push('\r'), b't' => value.push('\t'),
            b'u' => {
                let first = lex_hex_quad(input, position)?;
                position += 4;
                let code = if (0xd800..=0xdbff).contains(&first) {
                    if input.as_bytes().get(position..position + 2) != Some(b"\\u") { return Err(()) }
                    let second = lex_hex_quad(input, position + 2)?;
                    if !(0xdc00..=0xdfff).contains(&second) { return Err(()) }
                    position += 6;
                    0x10000 + (((first as u32) - 0xd800) << 10) + (second as u32) - 0xdc00
                } else if (0xdc00..=0xdfff).contains(&first) { return Err(()) } else { first as u32 };
                value.push(char::from_u32(code).ok_or(())?);
            }
            _ => return Err(()),
        }
    }
    Err(())
}
fn lex_hex_quad(input: &str, position: usize) -> Result<u16, ()> {
    u16::from_str_radix(input.get(position..position + 4).ok_or(())?, 16).map_err(|_| ())
}
#[rustfmt::skip]
fn lex_number(input: &str, start: usize) -> Result<(f64, usize), ()> {
    let bytes = input.as_bytes();
    let mut position = start;
    if bytes.get(position) == Some(&b'0') && matches!(bytes.get(position + 1), Some(b'x' | b'b'))
        && bytes.get(position + 2).is_some_and(|b| b.is_ascii_hexdigit()) {
        let radix = if bytes[position + 1] == b'x' { 16 } else { 2 };
        position += 2;
        let digits = position;
        while bytes.get(position).is_some_and(|b| (radix == 16 && b.is_ascii_hexdigit()) || (radix == 2 && matches!(b, b'0' | b'1'))) { position += 1 }
        let integer = u64::from_str_radix(&input[digits..position], radix).map_err(|_| ())?;
        return Ok((integer as f64, position));
    }
    let mut digits = false;
    while bytes.get(position).is_some_and(u8::is_ascii_digit) { digits = true; position += 1 }
    if bytes.get(position) == Some(&b'.') {
        position += 1;
        while bytes.get(position).is_some_and(u8::is_ascii_digit) { digits = true; position += 1 }
    }
    if !digits { return Err(()) }
    if matches!(bytes.get(position), Some(b'e' | b'E')) {
        let mut exponent = position + 1;
        if matches!(bytes.get(exponent), Some(b'+' | b'-')) { exponent += 1 }
        let exponent_start = exponent;
        while bytes.get(exponent).is_some_and(u8::is_ascii_digit) { exponent += 1 }
        if exponent > exponent_start { position = exponent }
    }
    input[start..position].parse().map_err(|_| ()).map(|number| (number, position))
}

struct Parser<'a> {
    tokens: Vec<Token>,
    position: usize,
    nodes: usize,
    context: &'a Json,
}
#[rustfmt::skip]
impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> { self.tokens.get(self.position) }
    fn punctuation(&self, expected: u8) -> bool { matches!(self.peek(), Some(Token::Punctuation(value)) if *value == expected) }
    fn take(&mut self) -> Option<Token> {
        let token = self.peek()?.clone();
        self.position += 1;
        Some(token)
    }
    fn node(&mut self) -> Result<(), ()> {
        self.nodes += 1;
        if self.nodes <= CONDITIONAL_AVAILABILITY_MAX_NODE_COUNT { Ok(()) } else { Err(()) }
    }
    fn expression(&mut self, minimum: u8, depth: usize, active: bool) -> Result<Value<'a>, ()> {
        if depth > CONDITIONAL_AVAILABILITY_MAX_DEPTH { return Err(()) }
        let mut left = self.prefix(depth, active)?;
        while let Some(Token::Operator(operator)) = self.peek() {
            let operator = *operator;
            let precedence = operator.precedence();
            if precedence < minimum { break }
            self.position += 1;
            let right_active = active && match operator {
                Operator::And => left.truthy(), Operator::Or => !left.truthy(), _ => true,
            };
            let right = self.expression(precedence + u8::from(operator != Operator::Power), depth, right_active)?;
            self.node()?;
            left = if active { combine(operator, left, right) } else { Value::Undefined };
        }
        Ok(left)
    }
    fn prefix(&mut self, depth: usize, active: bool) -> Result<Value<'a>, ()> {
        match self.take().ok_or(())? {
            Token::Literal(value) => { self.node()?; Ok(value) }
            Token::Name(name) if self.punctuation(b'(') => self.call(name, depth, active),
            Token::Name(name) => {
                if forbidden(&name) || reserved_member(&name) { return Err(()) }
                self.node()?;
                let mut path = name;
                while self.punctuation(b'.') {
                    self.position += 1;
                    let Some(Token::Name(part)) = self.take() else { return Err(()) };
                    if forbidden(&part) || reserved_member(&part) { return Err(()) }
                    path.push('.'); path.push_str(&part);
                }
                if self.punctuation(b'(') { return Err(()) }
                if active { lookup(&path, self.context) } else { Ok(Value::Undefined) }
            }
            Token::Not | Token::Operator(Operator::Add | Operator::Subtract) => {
                let token = &self.tokens[self.position - 1];
                let (not, plus) = (matches!(token, Token::Not), matches!(token, Token::Operator(Operator::Add)));
                let value = self.expression(60, depth + 1, active)?;
                self.node()?;
                Ok(if !active { Value::Undefined } else if not { boolean(!value.truthy()) } else {
                    let number = value.number(); Value::Number(if plus { number } else { -number })
                })
            }
            Token::Punctuation(b'(') => {
                let value = self.expression(0, depth + 1, active)?;
                if !self.punctuation(b')') { return Err(()) }
                self.position += 1; Ok(value)
            }
            Token::Punctuation(b'[') => {
                self.node()?;
                let items = self.sequence(b']', depth + 1, active)?;
                Ok(if active { Value::Array(items) } else { Value::Undefined })
            }
            _ => Err(()),
        }
    }
    fn sequence(&mut self, close: u8, depth: usize, active: bool) -> Result<Vec<Value<'a>>, ()> {
        let mut values = Vec::new();
        if self.punctuation(close) { self.position += 1; return Ok(values) }
        loop {
            values.push(self.expression(0, depth, active)?);
            if !self.punctuation(b',') { break }
            self.position += 1;
        }
        if !self.punctuation(close) { return Err(()) }
        self.position += 1; Ok(values)
    }
    fn call(&mut self, name: String, depth: usize, active: bool) -> Result<Value<'a>, ()> {
        if !is_function(&name) || !self.punctuation(b'(') { return Err(()) }
        self.position += 1; self.node()?;
        let arguments = self.sequence(b')', depth + 1, active)?;
        if active { call(&name, &arguments) } else { Ok(Value::Undefined) }
    }
}
fn run<'a>(input: &str, context: &'a Json) -> Result<(Value<'a>, usize), ()> {
    let mut parser = Parser {
        tokens: lex(input)?,
        position: 0,
        nodes: 0,
        context,
    };
    let value = parser.expression(0, 0, true)?;
    if parser.position != parser.tokens.len() {
        return Err(());
    }
    Ok((value, parser.nodes))
}
#[rustfmt::skip]
fn combine(operator: Operator, left: Value<'_>, right: Value<'_>) -> Value<'static> {
    match operator {
        Operator::And => boolean(left.truthy() && right.truthy()),
        Operator::Or => boolean(left.truthy() || right.truthy()),
        Operator::Equal => boolean(strict_equal(&left, &right)),
        Operator::NotEqual => boolean(!strict_equal(&left, &right)),
        Operator::Less | Operator::LessEqual | Operator::Greater | Operator::GreaterEqual => {
            let ordering = compare(&left, &right);
            boolean(match operator {
                Operator::Less => ordering == Some(Ordering::Less),
                Operator::LessEqual => matches!(ordering, Some(Ordering::Less | Ordering::Equal)),
                Operator::Greater => ordering == Some(Ordering::Greater),
                Operator::GreaterEqual => matches!(ordering, Some(Ordering::Greater | Ordering::Equal)),
                _ => false,
            })
        }
        Operator::Add => Value::Number(left.number() + right.number()),
        Operator::Subtract => Value::Number(left.number() - right.number()),
        Operator::Multiply => Value::Number(left.number() * right.number()),
        Operator::Divide => Value::Number(left.number() / right.number()),
        Operator::Remainder => Value::Number(left.number() % right.number()),
        Operator::Power => Value::Number(left.number().powf(right.number())),
    }
}
fn parse_number(input: &str) -> f64 {
    let input = input.trim();
    if input.is_empty() {
        return 0.0;
    }
    match input {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if let Some(radix) = input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
    {
        return u64::from_str_radix(radix, 16).map_or(f64::NAN, |value| value as f64);
    }
    if let Some(radix) = input
        .strip_prefix("0b")
        .or_else(|| input.strip_prefix("0B"))
    {
        return u64::from_str_radix(radix, 2).map_or(f64::NAN, |value| value as f64);
    }
    input.parse().unwrap_or(f64::NAN)
}
fn compare(left: &Value<'_>, right: &Value<'_>) -> Option<Ordering> {
    if let (Some(left), Some(right)) = (left.string(), right.string()) {
        return Some(left.encode_utf16().cmp(right.encode_utf16()));
    }
    left.number().partial_cmp(&right.number())
}
fn strict_equal(left: &Value<'_>, right: &Value<'_>) -> bool {
    match (left, right) {
        (Value::Undefined, Value::Undefined) => true,
        (Value::Number(left), Value::Number(right)) => left == right,
        (Value::Number(number), other) => other.json().and_then(Json::as_f64) == Some(*number),
        (other, Value::Number(number)) => other.json().and_then(Json::as_f64) == Some(*number),
        (Value::Json(left), Value::Json(right)) => {
            std::ptr::eq(*left, *right) || json_scalar_equal(left, right)
        }
        _ => match (left.json(), right.json()) {
            (Some(left), Some(right)) => json_scalar_equal(left, right),
            _ => false,
        },
    }
}
fn json_scalar_equal(left: &Json, right: &Json) -> bool {
    match (left, right) {
        (Json::Null, Json::Null) => true,
        (Json::Bool(left), Json::Bool(right)) => left == right,
        (Json::Number(_), Json::Number(_)) => left.as_f64() == right.as_f64(),
        (Json::String(left), Json::String(right)) => left == right,
        _ => false,
    }
}
fn lookup<'a>(path: &str, context: &'a Json) -> Result<Value<'a>, ()> {
    let mut parts = path.split('.');
    let root = parts.next().ok_or(())?;
    if forbidden(root) || is_function(root) {
        return Err(());
    }
    let mut current = Value::Json(
        context
            .as_object()
            .and_then(|object| object.get(root))
            .ok_or(())?,
    );
    for part in parts {
        if forbidden(part) {
            return Err(());
        }
        current = match current {
            Value::Json(Json::Object(object)) => object
                .get(part)
                .map(Value::Json)
                .unwrap_or(Value::Undefined),
            _ => return Err(()),
        }
    }
    Ok(current)
}
fn forbidden(name: &str) -> bool {
    matches!(name, "__proto__" | "constructor" | "prototype")
}
#[rustfmt::skip]
fn reserved_member(name: &str) -> bool {
    matches!(name, "sin" | "cos" | "tan" | "asin" | "acos" | "atan" | "sinh" | "cosh" | "tanh" | "asinh" | "acosh" | "atanh" | "sqrt" | "cbrt" | "log" | "log2" | "ln" | "lg" | "log10" | "expm1" | "log1p" | "abs" | "ceil" | "floor" | "round" | "trunc" | "exp" | "length" | "sign" | "E" | "PI")
}
#[rustfmt::skip]
fn is_function(name: &str) -> bool {
    matches!(name, "isDefined" | "isNonEmptyString" | "includes" | "arrayLength" | "every" | "everyDefined" | "some" | "someDefined" | "someNonEmptyString" | "none" | "noneDefined" | "everyEquals" | "someEquals" | "noneEquals" | "includesEvery" | "includesSome" | "includesNone")
}
fn call(name: &str, arguments: &[Value<'_>]) -> Result<Value<'static>, ()> {
    let required = match name {
        "isDefined" | "isNonEmptyString" | "arrayLength" => 1,
        _ => 2,
    };
    if arguments.len() < required {
        return Err(());
    }
    Ok(match name {
        "isDefined" => boolean(arguments[0].defined()),
        "isNonEmptyString" => boolean(arguments[0].string().is_some_and(|value| !value.is_empty())),
        "includes" => boolean(array_contains(&arguments[0], &arguments[1])),
        "arrayLength" => Value::Number(arguments[0].array_len().unwrap_or(0) as f64),
        name => boolean(property_check(
            name,
            &arguments[0],
            arguments[1].string(),
            arguments.get(2),
        )),
    })
}
fn array_contains(array: &Value<'_>, expected: &Value<'_>) -> bool {
    let Some(length) = array.array_len() else {
        return false;
    };
    (0..length).any(|index| {
        array
            .array_item(index)
            .is_some_and(|item| strict_equal(&item, expected))
    })
}
#[rustfmt::skip]
fn property_check(name: &str, array: &Value<'_>, path: Option<&str>, expected: Option<&Value<'_>>) -> bool {
    let Some(length) = array.array_len() else { return false };
    if length == 0 { return false }
    let every = matches!(name, "every" | "everyDefined" | "none" | "noneDefined" | "everyEquals" | "noneEquals" | "includesEvery" | "includesNone");
    for index in 0..length {
        let Some(item) = array.array_item(index) else { return false };
        let property = safe_property(&item, path);
        let matches = match name {
            "every" | "some" => property.truthy(),
            "everyDefined" | "someDefined" => property.defined(),
            "someNonEmptyString" => property.string().is_some_and(|value| !value.is_empty()),
            "none" => !property.truthy(), "noneDefined" => !property.defined(),
            "everyEquals" | "someEquals" => expected.is_some_and(|value| strict_equal(&property, value)),
            "noneEquals" => !expected.is_some_and(|value| strict_equal(&property, value)),
            "includesEvery" | "includesSome" => expected.is_some_and(|value| array_contains(&property, value)),
            "includesNone" => property.array_len().is_some() && !expected.is_some_and(|value| array_contains(&property, value)),
            _ => return false,
        };
        if (every && !matches) || (!every && matches) { return !every }
    }
    every
}
#[rustfmt::skip]
fn safe_property<'a>(value: &Value<'a>, path: Option<&str>) -> Value<'a> {
    let Some(path) = path else { return Value::Undefined };
    let mut current = value.clone();
    for part in path.split('.') {
        if forbidden(part) { return Value::Undefined }
        if part == "length" {
            if let Some(length) = current.array_len() { current = Value::Number(length as f64); continue }
        }
        current = match current {
            Value::Json(Json::Object(object)) => object.get(part).map(Value::Json).unwrap_or(Value::Undefined),
            Value::Json(Json::Array(items)) => array_property(items, part),
            Value::Array(items) => items.get(part.parse::<usize>().ok().filter(|index| index.to_string() == part).unwrap_or(usize::MAX)).cloned().unwrap_or(Value::Undefined),
            _ => return Value::Undefined,
        }
    }
    current
}
fn array_property<'a>(items: &'a [Json], part: &str) -> Value<'a> {
    match part
        .parse::<usize>()
        .ok()
        .filter(|index| index.to_string() == part)
        .and_then(|index| items.get(index))
    {
        Some(value) => Value::Json(value),
        None => Value::Undefined,
    }
}
#[cfg(test)]
#[rustfmt::skip]
mod tests {
    use super::*;
    use serde_json::json;

    fn check(expression: &str, context: &str, expected: bool) {
        let context: Json = serde_json::from_str(context).unwrap();
        assert_eq!(evaluate_conditional_availability_expression(Some(expression), &context), expected, "{expression}");
    }
    fn cases(cases: &[(&str, &str, bool)]) { for &(expression, context, expected) in cases { check(expression, context, expected) } }

    #[test]
    fn empty_input_and_strict_boolean_results() {
        let context = json!({});
        assert!(evaluate_conditional_availability_expression(None, &context));
        assert!(evaluate_conditional_availability_expression(Some(""), &context));
        cases(&[(" \t\n", "{}", false), ("true", "{}", true), ("false", "{}", false), ("1", "{}", false), ("\"true\"", "{}", false), ("null", "{}", false), ("[]", "{}", false), ("missing", "{}", false), ("true == 1", "{}", false), ("flag", "{\"flag\":true}", true), ("flag", "{\"flag\":false}", false)]);
    }

    #[test]
    fn upstream_object_favorite_and_array_cases() {
        cases(&[
            ("coreObjectName == \"workflow\"", r#"{"coreObjectName":"workflow"}"#, true),
            ("coreObjectName == \"workflow\"", r#"{"coreObjectName":null}"#, false),
            ("currentView.universalIdentifier == '20202020-0000-4000-8000-000000000001'", r#"{"currentView":{"universalIdentifier":"20202020-0000-4000-8000-000000000001"}}"#, true),
            ("currentView.universalIdentifier == '20202020-0000-4000-8000-000000000001'", r#"{"currentView":{"universalIdentifier":null}}"#, false),
            ("currentView.universalIdentifier == 'x'", r#"{"currentView":null}"#, false),
            ("favoriteRecordIds.length < numberOfSelectedRecords", r#"{"favoriteRecordIds":["id-1"],"numberOfSelectedRecords":2}"#, false),
            ("includesSome(selectedRecords, \"statuses\", \"ACTIVE\")", r#"{"selectedRecords":[{"statuses":["DRAFT"]},{"statuses":["ACTIVE"]}]}"#, true),
            ("includesSome(selectedRecords, \"statuses\", \"ACTIVE\")", r#"{"selectedRecords":[{"statuses":["DRAFT"]}]}"#, false),
            ("includesNone(selectedRecords, \"statuses\", \"ACTIVE\")", r#"{"selectedRecords":[{"statuses":["DRAFT"]}]}"#, true),
            ("includesNone(selectedRecords, \"statuses\", \"ACTIVE\")", r#"{"selectedRecords":[{"statuses":["ACTIVE","DRAFT"]}]}"#, false),
            ("includesNone(selectedRecords, \"statuses\", \"ACTIVE\")", r#"{"selectedRecords":[{}]}"#, false),
            ("someNonEmptyString(selectedRecords, \"name\")", r#"{"selectedRecords":[{"name":""},{"name":"Ada"}]}"#, true),
            ("everyDefined(selectedRecords, \"name\")", r#"{"selectedRecords":[{"name":""},{"name":"Ada"}]}"#, true),
            ("everyDefined(selectedRecords, \"name\")", r#"{"selectedRecords":[{}]}"#, false),
            ("noneDefined(selectedRecords, \"deletedAt\")", r#"{"selectedRecords":[{"deletedAt":null},{}]}"#, true),
            ("noneDefined(selectedRecords, \"deletedAt\")", r#"{"selectedRecords":[{"deletedAt":"2024-01-01"}]}"#, false),
            ("everyEquals(selectedRecords, \"status\", \"DRAFT\")", r#"{"selectedRecords":[{"status":"DRAFT"}]}"#, true),
            ("someEquals(selectedRecords, \"status\", \"DRAFT\")", r#"{"selectedRecords":[{"status":"ACTIVE"},{"status":"DRAFT"}]}"#, true),
            ("noneEquals(selectedRecords, \"status\", \"ACTIVE\")", r#"{"selectedRecords":[{"status":"DRAFT"}]}"#, true),
            ("includesEvery(selectedRecords, \"statuses\", \"ACTIVE\")", r#"{"selectedRecords":[{"statuses":["ACTIVE","DRAFT"]}]}"#, true),
        ]);
        let context = r#"{"favoriteRecordIds":["id-1"],"numberOfSelectedRecords":2,"selectedRecords":[{"deletedAt":null},{"deletedAt":null}],"hasAnySoftDeleteFilterOnView":false}"#;
        check("arrayLength(favoriteRecordIds) < numberOfSelectedRecords and noneDefined(selectedRecords, \"deletedAt\") and not hasAnySoftDeleteFilterOnView", context, true);
        check("arrayLength(favoriteRecordIds) == numberOfSelectedRecords and noneDefined(selectedRecords, \"deletedAt\") and not hasAnySoftDeleteFilterOnView", &context.replace("\"id-1\"", "\"id-1\",\"id-2\""), true);
    }

    #[test]
    fn upstream_empty_guard_workflow_delete_and_permissions() {
        for expression in ["every(selectedRecords, \"active\")", "everyDefined(selectedRecords, \"name\")", "some(selectedRecords, \"active\")", "someDefined(selectedRecords, \"name\")", "someNonEmptyString(selectedRecords, \"name\")", "none(selectedRecords, \"deletedAt\")", "noneDefined(selectedRecords, \"deletedAt\")", "everyEquals(selectedRecords, \"status\", \"DRAFT\")", "someEquals(selectedRecords, \"status\", \"DRAFT\")", "noneEquals(selectedRecords, \"status\", \"ACTIVE\")", "includesEvery(selectedRecords, \"statuses\", \"ACTIVE\")", "includesSome(selectedRecords, \"statuses\", \"ACTIVE\")", "includesNone(selectedRecords, \"statuses\", \"ACTIVE\")"] { check(expression, r#"{"selectedRecords":[]}"#, false) }
        let workflow = "everyDefined(selectedRecords, \"currentVersion.trigger\") and everyDefined(selectedRecords, \"currentVersion.steps\") and every(selectedRecords, \"currentVersion.steps.length\") and (everyEquals(selectedRecords, \"currentVersion.status\", \"DRAFT\") or includesNone(selectedRecords, \"statuses\", \"ACTIVE\")) and noneDefined(selectedRecords, \"deletedAt\")";
        for (status, statuses, expected) in [("ACTIVE", "[\"ACTIVE\"]", false), ("DRAFT", "[\"DRAFT\"]", true), ("DRAFT", "[\"ACTIVE\",\"DRAFT\"]", true)] {
            let context = format!(r#"{{"selectedRecords":[{{"deletedAt":null,"statuses":{statuses},"currentVersion":{{"status":"{status}","trigger":{{"type":"MANUAL"}},"steps":[{{"id":"step-1"}}]}}}}]}}"#);
            check(workflow, &context, expected);
        }
        cases(&[
            ("numberOfSelectedRecords >= 1 and (isSelectAll or noneEquals(selectedRecords, \"recordPermissions.canSoftDelete\", false))", r#"{"numberOfSelectedRecords":1,"isSelectAll":false,"selectedRecords":[{"recordPermissions":{"canSoftDelete":false}}]}"#, false),
            ("numberOfSelectedRecords >= 1 and (isSelectAll or noneEquals(selectedRecords, \"recordPermissions.canSoftDelete\", false))", r#"{"numberOfSelectedRecords":1,"isSelectAll":false,"selectedRecords":[{"id":"company-1"}]}"#, true),
            ("numberOfSelectedRecords >= 1 and (isSelectAll or noneEquals(selectedRecords, \"recordPermissions.canSoftDelete\", false))", r#"{"numberOfSelectedRecords":40,"isSelectAll":true,"selectedRecords":[]}"#, true),
            ("isSelectAll or noneDefined(selectedRecords, \"deletedAt\")", r#"{"isSelectAll":true,"selectedRecords":[]}"#, true),
            ("isSelectAll or everyDefined(selectedRecords, \"deletedAt\")", r#"{"isSelectAll":true,"selectedRecords":[]}"#, true),
            ("numberOfSelectedRecords >= 1 and not hasAnySoftDeleteFilterOnView and objectPermissions.canSoftDeleteObjectRecords and (isSelectAll or noneDefined(selectedRecords, \"deletedAt\"))", r#"{"numberOfSelectedRecords":50,"isSelectAll":true,"selectedRecords":[],"hasAnySoftDeleteFilterOnView":false,"objectPermissions":{"canSoftDeleteObjectRecords":true}}"#, true),
            ("permissionFlags.EXPORT_CSV", r#"{"permissionFlags":{}}"#, false),
            ("permissionFlags.EXPORT_CSV", r#"{"permissionFlags":{"EXPORT_CSV":true}}"#, true),
            ("not hasAnySoftDeleteFilterOnView and permissionFlags.IMPORT_CSV", r#"{"hasAnySoftDeleteFilterOnView":false,"permissionFlags":{}}"#, false),
            ("not hasAnySoftDeleteFilterOnView and permissionFlags.IMPORT_CSV", r#"{"hasAnySoftDeleteFilterOnView":false,"permissionFlags":{"IMPORT_CSV":true}}"#, true),
            ("pageType == \"INDEX_PAGE\" and not hasAnySoftDeleteFilterOnView", r#"{"pageType":"RECORD_PAGE","hasAnySoftDeleteFilterOnView":false}"#, false),
            ("pageType == \"INDEX_PAGE\" and not hasAnySoftDeleteFilterOnView", r#"{"pageType":"INDEX_PAGE","hasAnySoftDeleteFilterOnView":false}"#, true),
        ]);
    }

    #[test]
    fn literals_precedence_arithmetic_arrays_and_short_circuiting() {
        cases(&[
            ("'a\\n\\u0042' == \"a\\nB\"", "{}", true), ("'\\uD83D\\uDE00' == \"😀\"", "{}", true),
            ("0xff == 255 and 0b101 == 5 and .5 + 1. == 1.5", "{}", true),
            ("!false && not false || false", "{}", true), ("true or false and false", "{}", true),
            ("(true or false) and false", "{}", false), ("1 < 2 == true", "{}", true),
            ("2 + 3 * 4 == 14 and 2 ^ 3 ^ 2 == 512", "{}", true),
            ("-2 ^ 2 == -4 and 2 ^ -2 == 0.25", "{}", true),
            ("7 % 4 == 3 and 8 / 2 == 4 and 5 - 1 == 4", "{}", true),
            ("arrayLength([1, null, true, 'x']) == 4", "{}", true),
            ("includes([1, 2], 2) && !includes([1, 2], 3)", "{}", true),
            ("[1] == [1]", "{}", false), ("items == items", r#"{"items":[1]}"#, true),
            ("items == [1]", r#"{"items":[1]}"#, false), ("isDefined(object)", r#"{"object":{}}"#, true),
            ("isDefined(null)", "{}", false), ("true || missing", "{}", true),
            ("false && missing", "{}", false), ("true || unknownFunction()", "{}", false),
        ]);
    }

    #[test]
    fn malicious_invalid_and_forbidden_expressions_fail_closed() {
        for expression in ["(", "true false", "true === false", "x = 1", "x = () => 1", "f(x) = x", "true; false", "true ? true : false", "globalThis.process", "this.process", "__proto__.polluted", "constructor.prototype", "object.prototype", "object.__proto__.polluted", "object.constructor", "items[0]", "items.length", "object.sin", "length", "eval(\"1\")", "Function(\"return true\")", "isDefined()", "includes([1])", "every([{}])", "'unterminated", "'\\q'", "'\\uD800'", "0x", "1e", "/*", "true || process.exit(1)", "true || __proto__", "isDefined.__proto__", "favoriteRecordIds.length"] { check(expression, r#"{"object":{},"items":[true],"favoriteRecordIds":[1]}"#, false) }
        check("none(selectedRecords, \"__proto__.polluted\")", r#"{"selectedRecords":[{"__proto__":{"polluted":true}}]}"#, true);
        let context = json!({"items": [1], "object": {"safe": true}});
        let before = context.clone();
        assert!(evaluate_conditional_availability_expression(Some("includes(items, 1) && object.safe"), &context));
        assert_eq!(context, before);
    }

    #[test]
    fn upstream_length_node_and_safety_depth_limits() {
        let exact = format!("\"{}\" == \"{}\"", "😀".repeat(498), "😀".repeat(498));
        assert_eq!(exact.encode_utf16().count(), CONDITIONAL_AVAILABILITY_EXPRESSION_MAX_LENGTH);
        check(&exact, "{}", true); check(&format!("{exact} "), "{}", false);
        let context = json!({});
        let boundary = format!("[{}]", vec!["0"; 999].join(","));
        assert_eq!(run(&boundary, &context).unwrap().1, CONDITIONAL_AVAILABILITY_MAX_NODE_COUNT);
        assert!(run(&format!("[{}]", vec!["0"; 1000].join(",")), &context).is_err());
        check(&format!("{}true{}", "(".repeat(64), ")".repeat(64)), "{}", true);
        check(&format!("{}true{}", "(".repeat(65), ")".repeat(65)), "{}", false);
    }
}
