#![allow(dead_code)]

use serde_json::Map;
use serde_json::Value;

use super::path::eval_from_context;
use super::value::VariableValue;

pub fn find_variable_tokens(input: &str) -> Vec<(usize, usize, String)> {
    let mut tokens = Vec::new();
    let mut search_from = 0_usize;

    while let Some(relative_start) = input[search_from..].find("{{") {
        let start = search_from + relative_start;
        let remainder = &input[start + 2..];
        let Some(relative_end) = remainder.find("}}") else {
            break;
        };

        let inner_end = start + 2 + relative_end;
        let inner = &input[start + 2..inner_end];

        if !inner.is_empty() && !inner.contains('{') && !inner.contains('}') {
            tokens.push((
                start,
                inner_end + 2,
                input[start..inner_end + 2].to_string(),
            ));
            search_from = inner_end + 2;
            continue;
        }

        search_from = start + 2;
    }

    tokens
}

pub fn is_variable_reference(input: &Value) -> bool {
    match input.as_str() {
        Some(text) => !find_variable_tokens(text).is_empty(),
        None => false,
    }
}

fn string_from_number(number: &serde_json::Number) -> String {
    super::value::number_to_display_string(number)
}

fn template_replacement(resolved: &VariableValue) -> String {
    match resolved {
        VariableValue::Undefined => String::from("undefined"),
        VariableValue::Json(Value::Object(_) | Value::Array(_)) => {
            super::value::json_to_compact_string(resolved.as_json().unwrap_or(&Value::Null))
        }
        VariableValue::Json(Value::Number(number)) => string_from_number(number),
        VariableValue::Json(Value::Bool(flag)) => if *flag { "true" } else { "false" }.to_string(),
        VariableValue::Json(Value::String(text)) => text.clone(),
        VariableValue::Json(Value::Null) => String::from("null"),
    }
}

pub fn resolve_string_template(input: &str, context: &Value) -> String {
    let tokens = find_variable_tokens(input);
    let mut out = String::new();
    let mut cursor = 0_usize;

    for (start, end, token) in tokens {
        out.push_str(&input[cursor..start]);

        let resolved = eval_from_context(token.as_str(), context);

        out.push_str(template_replacement(&resolved).as_str());
        cursor = end;
    }

    out.push_str(&input[cursor..]);

    out
}

pub fn resolve_string(input: &str, context: &Value) -> VariableValue {
    let tokens = find_variable_tokens(input);

    if tokens.is_empty() {
        return VariableValue::Json(Value::String(input.to_string()));
    }

    if tokens.len() == 1 && tokens[0].0 == 0 && tokens[0].1 == input.len() {
        return eval_from_context(input, context);
    }

    VariableValue::Json(Value::String(resolve_string_template(input, context)))
}

pub fn resolve_input(input: &Value, context: &Value) -> VariableValue {
    match input {
        Value::String(text) => resolve_string(text, context),
        Value::Array(values) => {
            let resolved = values
                .iter()
                .map(|entry| resolve_input(entry, context).unwrap_or_null())
                .collect::<Vec<_>>();

            VariableValue::Json(Value::Array(resolved))
        }
        Value::Object(fields) => {
            let mut out = Map::new();

            for (key, value) in fields {
                let resolved_key = resolve_input(&Value::String(key.clone()), context);
                let final_key = match resolved_key.as_json() {
                    Some(value) => super::value::js_to_string(value),
                    None => String::from("undefined"),
                };
                let resolved_value = resolve_input(value, context);

                if resolved_value.is_undefined() {
                    continue;
                }

                out.insert(final_key, resolved_value.unwrap_or_null());
            }

            VariableValue::Json(Value::Object(out))
        }
        other => VariableValue::Json(other.clone()),
    }
}
