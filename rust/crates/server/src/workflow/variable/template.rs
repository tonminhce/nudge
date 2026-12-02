#![allow(dead_code)]

use serde_json::Value;

use super::path::is_js_whitespace;
use super::path::js_trim;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateVariableWithFallback {
    pub name: String,
    pub fallback: Option<String>,
}

fn skip_js_whitespace(text: &str) -> &str {
    let start = text
        .char_indices()
        .find(|(_, character)| !is_js_whitespace(*character))
        .map_or(text.len(), |(offset, _)| offset);

    &text[start..]
}

fn is_word_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn is_identifier_segment(segment: &str) -> bool {
    let mut characters = segment.chars();

    match characters.next() {
        Some(first) if first.is_ascii_alphabetic() => {}
        _ => return false,
    }

    characters.all(is_word_character)
}

fn matches_template_variable_name(name: &str) -> bool {
    !name.is_empty() && name.split('.').all(is_identifier_segment)
}

fn matches_default_filter(filter: &str) -> Option<String> {
    let after_keyword = skip_js_whitespace(filter.strip_prefix("default")?);
    let after_colon = skip_js_whitespace(after_keyword.strip_prefix(':')?);
    let body = after_colon
        .strip_prefix('"')
        .and_then(|inner| inner.strip_suffix('"'))?;
    let mut unescaped = String::new();
    let mut characters = body.chars().peekable();

    while let Some(character) = characters.next() {
        if character != '\\' {
            if character == '"' || character == '\\' {
                return None;
            }

            unescaped.push(character);
            continue;
        }

        match characters.next() {
            Some(escaped @ ('"' | '\\')) => unescaped.push(escaped),
            _ => return None,
        }
    }

    Some(unescaped)
}

fn find_pattern_tokens(input: &str) -> Vec<(usize, usize)> {
    let mut tokens = Vec::new();
    let mut search_from = 0_usize;

    while let Some(relative_start) = input[search_from..].find("{{") {
        let start = search_from + relative_start;
        let inner_start = start + 2;

        let Some(relative_end) = input[inner_start..].find("}}") else {
            break;
        };

        let inner = &input[inner_start..inner_start + relative_end];

        if !inner.is_empty() && !inner.contains('{') && !inner.contains('}') {
            tokens.push((start, inner_start + relative_end + 2));
            search_from = inner_start + relative_end + 2;
            continue;
        }

        search_from = inner_start;
    }

    tokens
}

pub fn parse_template_variable_with_fallback(
    raw_template_variable: &str,
) -> Option<TemplateVariableWithFallback> {
    let inner = raw_template_variable
        .strip_prefix("{{")
        .and_then(|body| body.strip_suffix("}}"))?;

    if inner.is_empty() || inner.contains('{') || inner.contains('}') {
        return None;
    }

    let mut parts = inner.split('|');
    let raw_name = parts.next().unwrap_or_default();
    let filter_parts: Vec<&str> = parts.collect();
    let name = js_trim(raw_name);

    if !matches_template_variable_name(name) {
        return None;
    }

    if filter_parts.is_empty() {
        return Some(TemplateVariableWithFallback {
            name: name.to_string(),
            fallback: None,
        });
    }

    let joined = filter_parts.join("|");
    let fallback = matches_default_filter(js_trim(&joined))?;

    Some(TemplateVariableWithFallback {
        name: name.to_string(),
        fallback: Some(fallback),
    })
}

pub fn format_template_variable_with_fallback(variable: &TemplateVariableWithFallback) -> String {
    match variable.fallback.as_deref() {
        Some(fallback) if !fallback.is_empty() => {
            let mut escaped = String::new();

            for character in fallback.chars() {
                if character == '"' || character == '\\' {
                    escaped.push('\\');
                }

                escaped.push(character);
            }

            format!(
                "{{{{{name} | default: \"{escaped}\"}}}}",
                name = variable.name
            )
        }
        _ => format!("{{{{{name}}}}}", name = variable.name),
    }
}

pub fn replace_template_variables(
    template: &str,
    replace: &dyn Fn(&TemplateVariableWithFallback) -> String,
) -> String {
    let mut out = String::new();
    let mut cursor = 0_usize;

    for (start, end) in find_pattern_tokens(template) {
        out.push_str(&template[cursor..start]);

        let raw = &template[start..end];

        match parse_template_variable_with_fallback(raw) {
            Some(variable) => out.push_str(replace(&variable).as_str()),
            None => out.push_str(raw),
        }

        cursor = end;
    }

    out.push_str(&template[cursor..]);

    out
}

pub fn find_malformed_template_variable(template: &str) -> Option<String> {
    let without_valid = replace_template_variables(template, &|_| String::new());
    let start = without_valid.find("{{")?;
    let end = without_valid[start..]
        .find("}}")
        .map(|offset| start + offset + 2);

    Some(without_valid[start..end.unwrap_or(without_valid.len())].to_string())
}

pub fn template_variable_reference(value: &Value) -> Option<&str> {
    let text = value.as_str()?;
    let tokens = find_pattern_tokens(text);

    if tokens.len() == 1 && tokens[0] == (0_usize, text.len()) {
        return Some(text);
    }

    None
}

pub fn is_variable_reference_value(value: &Value) -> bool {
    value
        .as_str()
        .is_some_and(|text| !find_pattern_tokens(text).is_empty())
}
