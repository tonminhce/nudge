use serde_json::Map;
use serde_json::Number;
use serde_json::Value;

use super::value::VariableValue;
use super::value::json_round_trip;

const WHOLE_CONTEXT_PATHS: [&str; 3] = [".", "this", "@root"];
const CONTEXT_PREFIXES: [&str; 3] = ["./", "this.", "@root."];
const KEYWORD_LITERALS: [&str; 4] = ["true", "false", "null", "undefined"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathSegment {
    pub value: String,
    pub is_literal_segment: bool,
}

pub fn token_inner(input: &str) -> Option<&str> {
    let inner = input
        .strip_prefix("{{")
        .and_then(|rest| rest.strip_suffix("}}"))?;

    if inner.contains('{') || inner.contains('}') {
        return None;
    }

    Some(inner)
}

pub fn is_number_literal(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    let (integer, fraction) = match digits.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (digits, None),
    };

    if integer.is_empty() || !integer.chars().all(|character| character.is_ascii_digit()) {
        return false;
    }

    match fraction {
        Some(fraction) => {
            !fraction.is_empty()
                && fraction.chars().all(|character| character.is_ascii_digit())
        }
        None => true,
    }
}

pub fn is_js_whitespace(character: char) -> bool {
    matches!(        character,
        ' ' | '\t'
            | '\n'
            | '\r'
            | '\u{000b}'
            | '\u{000c}'
            | '\u{feff}'
            | '\u{00a0}'
            | '\u{1680}'
            | '\u{2000}'
            | '\u{2001}'
            | '\u{2002}'
            | '\u{2003}'
            | '\u{2004}'
            | '\u{2005}'
            | '\u{2006}'
            | '\u{2007}'
            | '\u{2008}'
            | '\u{2009}'
            | '\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

pub fn js_trim(text: &str) -> &str {
    let start = text
        .char_indices()
        .find(|(_, character)| !is_js_whitespace(*character))
        .map_or(text.len(), |(offset, _)| offset);
    let end = text
        .char_indices()
        .rev()
        .find(|(_, character)| !is_js_whitespace(*character))
        .map_or(0, |(offset, character)| offset + character.len_utf8());

    text.get(start..end).unwrap_or_default()
}

pub fn read_first_param(expression: &str) -> Option<String> {
    let characters: Vec<char> = expression.chars().collect();
    let mut param = String::new();
    let mut index = 0_usize;

    while index < characters.len() {
        let character = characters[index];

        if character == '[' {
            let remainder: String = characters[index + 1..].iter().collect();

            let Some(closing_offset) = remainder.find(']') else {
                return None;
            };

            let closing = index + 1 + closing_offset;
            param.extend(characters[index..=closing].iter());
            index = closing + 1;
            continue;
        }

        if is_js_whitespace(character) {
            break;
        }

        param.push(character);
        index += 1;
    }

    if param.is_empty() {
        return None;
    }

    Some(param)
}

pub fn parse_path_segments(path: &str) -> Option<Vec<PathSegment>> {
    let characters: Vec<char> = path.chars().collect();
    let mut segments: Vec<PathSegment> = Vec::new();
    let mut current = String::new();
    let mut has_current = false;
    let mut just_closed_literal_segment = false;
    let mut index = 0_usize;

    while index < characters.len() {
        let character = characters[index];

        if character == '[' {
            if has_current {
                return None;
            }

            let remainder: String = characters[index + 1..].iter().collect();

            let Some(closing_offset) = remainder.find(']') else {
                return None;
            };

            let closing = index + 1 + closing_offset;
            let value: String = characters[index + 1..closing].iter().collect();

            segments.push(PathSegment {
                value,
                is_literal_segment: true,
            });
            just_closed_literal_segment = true;
            index = closing + 1;
            continue;
        }

        if character == '.' {
            if has_current {
                segments.push(PathSegment {
                    value: std::mem::take(&mut current),
                    is_literal_segment: false,
                });
                has_current = false;
                index += 1;
                continue;
            }

            if just_closed_literal_segment {
                just_closed_literal_segment = false;
                index += 1;
                continue;
            }

            if segments.is_empty() {
                return None;
            }

            return Some(segments);
        }

        if just_closed_literal_segment {
            return None;
        }

        current.push(character);
        has_current = true;
        index += 1;
    }

    if has_current {
        segments.push(PathSegment {
            value: current,
            is_literal_segment: false,
        });
    }

    Some(segments)
}

fn utf16_length(text: &str) -> usize {
    text.encode_utf16().count()
}

fn js_number_from_str(text: &str) -> Value {
    let parsed: f64 = text.parse().unwrap_or(0.0);

    js_number_value(parsed)
}

pub fn js_number_value(parsed: f64) -> Value {
    if !parsed.is_finite() {
        return Value::Null;
    }

    if parsed.fract() == 0.0 && parsed.abs() <= i64::MAX as f64 {
        return Value::from(parsed as i64);
    }

    match Number::from_f64(parsed) {
        Some(number) => Value::Number(number),
        None => Value::Null,
    }
}

pub fn read_own_property(target: &VariableValue, key: &str) -> VariableValue {
    let Some(value) = target.as_json() else {
        return VariableValue::Undefined;
    };

    match value {
        Value::Object(fields) => match fields.get(key) {
            Some(entry) => VariableValue::Json(entry.clone()),
            None => VariableValue::Undefined,
        },
        Value::Array(values) => {
            if key == "length" {
                return VariableValue::Json(Value::from(values.len() as i64));
            }

            match key.parse::<usize>() {
                Ok(position) if position < values.len() => {
                    VariableValue::Json(values[position].clone())
                }
                _ => VariableValue::Undefined,
            }
        }
        Value::String(text) => {
            if key == "length" {
                return VariableValue::Json(Value::from(utf16_length(text) as i64));
            }

            match key.parse::<usize>() {
                Ok(position) => {
                    let units: Vec<u16> = text.encode_utf16().collect();

                    if position >= units.len() {
                        return VariableValue::Undefined;
                    }

                    let single = String::from_utf16_lossy(&[units[position]]);

                    VariableValue::Json(Value::String(single))
                }
                _ => VariableValue::Undefined,
            }
        }
        _ => VariableValue::Undefined,
    }
}

fn to_json_value(value: &VariableValue) -> VariableValue {
    value.to_json_value()
}

fn whole_context(context: &Value) -> VariableValue {
    match json_round_trip(context) {
        Some(round_tripped) => VariableValue::Json(round_tripped),
        None => VariableValue::Undefined,
    }
}

pub fn eval_from_context(input: &str, context: &Value) -> VariableValue {
    let Some(inner) = token_inner(input) else {
        return VariableValue::Undefined;
    };

    let expression = js_trim(inner);

    if expression.is_empty() {
        return VariableValue::Undefined;
    }

    let Some(param) = read_first_param(expression) else {
        return VariableValue::Undefined;
    };

    if WHOLE_CONTEXT_PATHS.contains(&param.as_str()) {
        return whole_context(context);
    }

    let context_prefix = CONTEXT_PREFIXES
        .iter()
        .copied()
        .find(|prefix| param.starts_with(prefix));

    let normalized_path = match context_prefix {
        Some(prefix) => param[prefix.len()..].to_string(),
        None => param.clone(),
    };

    if context_prefix.is_some() && normalized_path.starts_with('.') {
        return whole_context(context);
    }

    if context_prefix.is_none() {
        if param.starts_with('@') {
            return VariableValue::Undefined;
        }

        match param.as_str() {
            "true" => return VariableValue::Json(Value::Bool(true)),
            "false" => return VariableValue::Json(Value::Bool(false)),
            "null" => return VariableValue::Json(Value::Null),
            "undefined" => return VariableValue::Undefined,
            _ => {}
        }

        if is_number_literal(&param) {
            return VariableValue::Json(js_number_from_str(&param));
        }

        let quoted = (param.starts_with('"') && param.ends_with('"') && param.len() > 1)
            || (param.starts_with('\'') && param.ends_with('\'') && param.len() > 1);

        if quoted {
            return VariableValue::Json(Value::String(param[1..param.len() - 1].to_string()));
        }
    }

    if param.contains("../") {
        return VariableValue::Undefined;
    }

    let Some(segments) = parse_path_segments(&normalized_path) else {
        return VariableValue::Undefined;
    };

    let Some(first_segment) = segments.first() else {
        return whole_context(context);
    };

    let Some(last_segment) = segments.last() else {
        return whole_context(context);
    };

    if !last_segment.is_literal_segment
        && (is_number_literal(&last_segment.value)
            || KEYWORD_LITERALS.contains(&last_segment.value.as_str()))
    {
        return VariableValue::Undefined;
    }

    if context_prefix != Some("@root.")
        && first_segment.is_literal_segment
        && first_segment.value.is_empty()
    {
        return whole_context(context);
    }

    let short_circuits_on_falsy = context_prefix == Some("@root.");
    let mut resolved = VariableValue::Json(context.clone());

    for segment in &segments {
        let short_circuits = if short_circuits_on_falsy {
            resolved.is_falsy()
        } else {
            resolved.is_nullish()
        };

        if short_circuits {
            return to_json_value(&resolved);
        }

        resolved = read_own_property(&resolved, segment.value.as_str());
    }

    to_json_value(&resolved)
}

pub fn empty_object() -> Value {
    Value::Object(Map::new())
}
