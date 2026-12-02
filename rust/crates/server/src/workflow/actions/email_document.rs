#![allow(dead_code)]

use serde_json::{Map, Value};

use super::settings::is_valid_uuid;
use crate::workflow::variable::path::utf16_length;

pub const EMAIL_DOCUMENT_SCHEMA_VERSION: i64 = 1;
const MAX_LINK_LENGTH: usize = 4_000;
const MAX_HTML_LENGTH: usize = 100_000;
const MAX_STYLE_NAME_LENGTH: usize = 40;
const MAX_STYLE_VALUE_LENGTH: usize = 400;

type AttrCheck = fn(&Value) -> bool;

fn type_of(node: &Map<String, Value>) -> Option<&str> {
    match node.get("type") {
        Some(Value::String(value)) => Some(value.as_str()),
        _ => None,
    }
}

fn short_enough(value: &str, limit: usize) -> bool {
    utf16_length(value) <= limit
}

fn is_style_record(value: &Value) -> bool {
    let Some(record) = value.as_object() else {
        return false;
    };
    record.iter().all(|(key, value)| {
        let only_letters = !key.is_empty()
            && key.chars().all(|character| character.is_ascii_alphabetic())
            && utf16_length(key) <= MAX_STYLE_NAME_LENGTH;
        let value_ok = match value {
            Value::String(text) => short_enough(text, MAX_STYLE_VALUE_LENGTH),
            _ => false,
        };
        only_letters && value_ok
    })
}

fn accepts_null_style(value: &Value) -> bool {
    value.is_null() || is_style_record(value)
}

fn accepts_style(value: &Value) -> bool {
    is_style_record(value)
}

fn is_bounded_text(value: &Value, limit: usize) -> bool {
    match value {
        Value::String(text) => short_enough(text, limit),
        _ => false,
    }
}

fn accepts_bounded_text(value: &Value) -> bool {
    is_bounded_text(value, MAX_LINK_LENGTH)
}

fn accepts_nullable_bounded_text(value: &Value) -> bool {
    value.is_null() || is_bounded_text(value, MAX_LINK_LENGTH)
}

fn accepts_nullable_text(value: &Value) -> bool {
    value.is_null() || value.is_string()
}

fn accepts_text_or_number(value: &Value) -> bool {
    matches!(value, Value::String(_) | Value::Number(_))
}

fn accepts_uuid_or_null(value: &Value) -> bool {
    value.is_null() || matches!(value, Value::String(text) if is_valid_uuid(text))
}

fn accepts_heading_level(value: &Value) -> bool {
    matches!(value, Value::Number(number) if number.as_u64().is_some_and(|level| (1..=3).contains(&level)))
}

fn accepts_variable(value: &Value) -> bool {
    value.is_null() || value.is_string()
}

fn accepts_html_document(value: &Value) -> bool {
    value.is_string()
}

fn accepts_bounded_html(value: &Value) -> bool {
    is_bounded_text(value, MAX_HTML_LENGTH)
}

fn check_attrs(
    node: &Map<String, Value>,
    attrs_required: bool,
    checks: &[(&str, AttrCheck)],
    required_keys: &[&str],
) -> bool {
    let attrs = match node.get("attrs") {
        None => return !attrs_required,
        Some(Value::Object(attrs)) => attrs,
        Some(_) => return false,
    };
    checks.iter().all(|(key, check)| match attrs.get(*key) {
        None => true,
        Some(value) => check(value),
    }) && required_keys.iter().all(|key| attrs.contains_key(*key))
}

fn optional_content(node: &Map<String, Value>, check: fn(&Value) -> bool) -> bool {
    match node.get("content") {
        None => true,
        Some(value) => {
            let Some(items) = value.as_array() else {
                return false;
            };
            items.iter().all(check)
        }
    }
}

fn bounded_content(
    node: &Map<String, Value>,
    check: fn(&Value) -> bool,
    min: usize,
    max: Option<usize>,
) -> bool {
    let Some(items) = node.get("content").and_then(Value::as_array) else {
        return false;
    };
    if items.len() < min {
        return false;
    }
    if max.is_some_and(|limit| items.len() > limit) {
        return false;
    }
    items.iter().all(check)
}

fn is_mark(value: &Value) -> bool {
    let Some(mark) = value.as_object() else {
        return false;
    };
    match type_of(mark) {
        Some("bold") | Some("italic") | Some("underline") | Some("strike") => true,
        Some("link") => match mark.get("attrs") {
            None => true,
            Some(Value::Object(attrs)) => match attrs.get("href") {
                None => true,
                Some(href) => is_bounded_text(href, MAX_LINK_LENGTH),
            },
            Some(_) => false,
        },
        _ => false,
    }
}

fn is_text_node(value: &Value) -> bool {
    let Some(node) = value.as_object() else {
        return false;
    };
    if type_of(node) != Some("text") {
        return false;
    }
    match node.get("text") {
        Some(Value::String(text)) => !text.is_empty(),
        _ => false,
    }
}

fn is_text_node_with_marks(value: &Value) -> bool {
    let Some(node) = value.as_object() else {
        return false;
    };
    if !is_text_node(value) {
        return false;
    }
    match node.get("marks") {
        None => true,
        Some(Value::Array(marks)) => marks.iter().all(is_mark),
        Some(_) => false,
    }
}

fn is_inline_node(value: &Value) -> bool {
    let Some(node) = value.as_object() else {
        return false;
    };
    match type_of(node) {
        Some("text") => is_text_node_with_marks(value),
        Some("variableTag") => {
            check_attrs(node, true, &[("variable", accepts_variable)], &["variable"])
        }
        Some("hardBreak") => true,
        _ => false,
    }
}

fn is_paragraph_node(value: &Value) -> bool {
    let Some(node) = value.as_object() else {
        return false;
    };
    if type_of(node) != Some("paragraph") {
        return false;
    }
    check_attrs(node, false, &[("style", accepts_null_style)], &[])
        && optional_content(node, is_inline_node)
}

fn is_list_item_node(value: &Value) -> bool {
    let Some(node) = value.as_object() else {
        return false;
    };
    if type_of(node) != Some("listItem") {
        return false;
    }
    check_attrs(node, false, &[], &[]) && bounded_content(node, is_block_node, 1, None)
}

fn is_column_node(value: &Value) -> bool {
    let Some(node) = value.as_object() else {
        return false;
    };
    if type_of(node) != Some("column") {
        return false;
    }
    check_attrs(node, true, &[("style", accepts_style)], &[])
        && bounded_content(node, is_block_node, 1, None)
}

fn is_block_node(value: &Value) -> bool {
    let Some(node) = value.as_object() else {
        return false;
    };
    match type_of(node) {
        Some("paragraph") => is_paragraph_node(value),
        Some("heading") => {
            check_attrs(
                node,
                true,
                &[
                    ("level", accepts_heading_level),
                    ("style", accepts_null_style),
                ],
                &["level"],
            ) && optional_content(node, is_inline_node)
        }
        Some("bulletList") | Some("orderedList") => {
            check_attrs(node, false, &[], &[]) && bounded_content(node, is_list_item_node, 1, None)
        }
        Some("blockquote") => {
            check_attrs(node, false, &[("style", accepts_null_style)], &[])
                && bounded_content(node, is_paragraph_node, 1, None)
        }
        Some("image") => check_attrs(
            node,
            true,
            &[
                ("fileId", accepts_uuid_or_null),
                ("src", accepts_bounded_text),
                ("alt", accepts_nullable_text),
                ("title", accepts_nullable_text),
                ("align", accepts_nullable_text),
                ("width", accepts_text_or_number),
                ("href", accepts_nullable_bounded_text),
            ],
            &["src"],
        ),
        Some("section") => {
            check_attrs(node, true, &[("style", accepts_style)], &[])
                && bounded_content(node, is_block_node, 1, None)
        }
        Some("columns") => {
            check_attrs(node, true, &[("style", accepts_style)], &[])
                && bounded_content(node, is_column_node, 2, Some(4))
        }
        Some("button") => {
            check_attrs(
                node,
                true,
                &[
                    ("href", accepts_nullable_bounded_text),
                    ("style", accepts_style),
                ],
                &["href"],
            ) && optional_content(node, is_text_node)
        }
        Some("divider") => check_attrs(node, true, &[("style", accepts_style)], &[]),
        Some("html") => check_attrs(node, true, &[("html", accepts_bounded_html)], &["html"]),
        Some("htmlDocument") => {
            check_attrs(node, true, &[("html", accepts_html_document)], &["html"])
        }
        _ => false,
    }
}

fn is_canvas_theme(value: &Value) -> bool {
    let Some(theme) = value.as_object() else {
        return false;
    };
    theme.iter().all(|(key, value)| {
        if key == "textAlign" {
            matches!(
                value,
                Value::String(text) if matches!(text.as_str(), "left" | "center" | "right")
            )
        } else {
            value.is_string()
        }
    })
}

fn is_document_version(value: &Value) -> bool {
    let Value::Number(number) = value else {
        return false;
    };
    let max = EMAIL_DOCUMENT_SCHEMA_VERSION;
    if let Some(integer) = number.as_i64() {
        return (1..=max).contains(&integer);
    }
    number
        .as_f64()
        .is_some_and(|value| value.fract() == 0.0 && value >= 1.0 && value <= max as f64)
}

pub fn is_valid_email_document(value: &Value) -> bool {
    let Some(document) = value.as_object() else {
        return false;
    };
    if type_of(document) != Some("doc") {
        return false;
    }
    if let Some(attrs) = document.get("attrs") {
        let Some(attrs) = attrs.as_object() else {
            return false;
        };
        if attrs
            .get("schemaVersion")
            .is_some_and(|value| !is_document_version(value))
        {
            return false;
        }
        if attrs
            .get("canvasTheme")
            .is_some_and(|value| !value.is_null() && !is_canvas_theme(value))
        {
            return false;
        }
    }
    optional_content(document, is_block_node)
}

pub fn email_document_attrs_version(value: &Value) -> Option<i64> {
    let document = value.as_object()?;
    let attrs = document.get("attrs")?.as_object()?;
    let version = attrs.get("schemaVersion")?;
    match version {
        Value::Number(number) => number.as_i64().or_else(|| {
            number
                .as_f64()
                .filter(|value| value.fract() == 0.0)
                .map(|value| value as i64)
        }),
        _ => None,
    }
}

pub fn is_canonical_email_document(value: &Value) -> bool {
    is_valid_email_document(value)
        && email_document_attrs_version(value) == Some(EMAIL_DOCUMENT_SCHEMA_VERSION)
}
