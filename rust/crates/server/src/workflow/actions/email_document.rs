#![allow(dead_code)]

use serde_json::json;
use serde_json::Map;
use serde_json::Value;

use super::settings::is_valid_uuid;
use crate::workflow::variable::path::eval_from_context;
use crate::workflow::variable::path::utf16_length;
use crate::workflow::variable::resolve::find_variable_tokens;
use crate::workflow::variable::value::json_to_compact_string;
use crate::workflow::variable::value::number_to_display_string;
use crate::workflow::variable::value::VariableValue;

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

pub const TIPTAP_DOCUMENT_NODE: &str = "doc";
pub const TIPTAP_PARAGRAPH_NODE: &str = "paragraph";
pub const TIPTAP_TEXT_NODE: &str = "text";
pub const TIPTAP_VARIABLE_TAG_NODE: &str = "variableTag";
pub const TIPTAP_HARD_BREAK_NODE: &str = "hardBreak";
pub const TIPTAP_HTML_NODE: &str = "html";
pub const TIPTAP_HTML_DOCUMENT_NODE: &str = "htmlDocument";

const NODE_STRING_ATTRIBUTES: &[(&str, &str, &str)] = &[
    (TIPTAP_VARIABLE_TAG_NODE, "variable", "text"),
    ("image", "src", "url"),
    ("image", "href", "url"),
    ("image", "alt", "text"),
    ("image", "title", "text"),
    ("button", "href", "url"),
    (TIPTAP_HTML_NODE, "html", "html"),
    (TIPTAP_HTML_DOCUMENT_NODE, "html", "rawHtml"),
];

const MARK_STRING_ATTRIBUTES: &[(&str, &str, &str)] = &[("link", "href", "url")];

pub fn empty_email_document() -> Value {
    json!({
        "type": TIPTAP_DOCUMENT_NODE,
        "attrs": { "schemaVersion": EMAIL_DOCUMENT_SCHEMA_VERSION },
        "content": [{ "type": TIPTAP_PARAGRAPH_NODE }]
    })
}

pub fn is_email_document_shape(value: &Value) -> bool {
    value
        .as_object()
        .and_then(type_of)
        .is_some_and(|kind| kind == TIPTAP_DOCUMENT_NODE)
}

pub fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());

    for character in value.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }

    out
}

fn transform_string_attributes(
    attributes: Option<&Map<String, Value>>,
    type_name: &str,
    catalog: &[(&str, &str, &str)],
    transform: &dyn Fn(&str, &str) -> String,
) -> Option<Map<String, Value>> {
    let mut transformed = attributes.cloned()?;

    for (owner, attribute, context) in catalog {
        if *owner != type_name {
            continue;
        }

        if let Some(Value::String(text)) = transformed.get(*attribute) {
            let value = transform(text, context);

            transformed.insert((*attribute).to_string(), Value::String(value));
        }
    }

    Some(transformed)
}

pub fn transform_email_document_strings(
    node: &Value,
    transform: &dyn Fn(&str, &str) -> String,
) -> Value {
    let Some(object) = node.as_object() else {
        return node.clone();
    };
    let type_name = type_of(object).unwrap_or_default();
    let mut transformed = object.clone();

    if let Some(Value::String(text)) = object.get("text") {
        transformed.insert("text".to_string(), Value::String(transform(text, "text")));
    }

    if let Some(attributes) = transform_string_attributes(
        object.get("attrs").and_then(Value::as_object),
        type_name,
        NODE_STRING_ATTRIBUTES,
        transform,
    ) {
        transformed.insert("attrs".to_string(), Value::Object(attributes));
    }

    if let Some(marks) = object.get("marks").and_then(Value::as_array) {
        let transformed_marks = marks
            .iter()
            .map(|mark| {
                let Some(mark_object) = mark.as_object() else {
                    return mark.clone();
                };
                let mark_name = type_of(mark_object).unwrap_or_default();
                let Some(attributes) = transform_string_attributes(
                    mark_object.get("attrs").and_then(Value::as_object),
                    mark_name,
                    MARK_STRING_ATTRIBUTES,
                    transform,
                ) else {
                    return mark.clone();
                };
                let mut transformed_mark = mark_object.clone();

                transformed_mark.insert("attrs".to_string(), Value::Object(attributes));

                Value::Object(transformed_mark)
            })
            .collect::<Vec<Value>>();

        transformed.insert("marks".to_string(), Value::Array(transformed_marks));
    }

    if let Some(content) = object.get("content").and_then(Value::as_array) {
        let transformed_content = content
            .iter()
            .map(|child| transform_email_document_strings(child, transform))
            .collect::<Vec<Value>>();

        transformed.insert("content".to_string(), Value::Array(transformed_content));
    }

    Value::Object(transformed)
}

pub fn text_to_inline_nodes(text: &str, marks: Option<&Value>) -> Vec<Value> {
    let lines = text.split('\n').collect::<Vec<&str>>();
    let mut nodes = Vec::new();

    for (index, line) in lines.iter().enumerate() {
        if !line.is_empty() {
            let mut node = Map::new();

            node.insert("type".to_string(), json!(TIPTAP_TEXT_NODE));
            node.insert("text".to_string(), json!(line));

            if let Some(marks) = marks {
                node.insert("marks".to_string(), marks.clone());
            }

            nodes.push(Value::Object(node));
        }

        if index + 1 < lines.len() {
            let mut node = Map::new();

            node.insert("type".to_string(), json!(TIPTAP_HARD_BREAK_NODE));

            if let Some(marks) = marks {
                node.insert("marks".to_string(), marks.clone());
            }

            nodes.push(Value::Object(node));
        }
    }

    nodes
}

fn passthrough_text<'a>(
    transform: &'a dyn Fn(&str, &str) -> String,
) -> impl Fn(&str, &str) -> String + 'a {
    move |value: &str, context: &str| {
        if context == "text" {
            value.to_string()
        } else {
            transform(value, context)
        }
    }
}

pub fn resolve_email_document_node(
    node: &Value,
    resolve: &dyn Fn(&str, &str) -> String,
) -> Vec<Value> {
    let Some(object) = node.as_object() else {
        return vec![node.clone()];
    };
    let type_name = type_of(object).unwrap_or_default();

    if type_name == TIPTAP_VARIABLE_TAG_NODE {
        let Some(variable) = object
            .get("attrs")
            .and_then(Value::as_object)
            .and_then(|attrs| attrs.get("variable"))
            .and_then(Value::as_str)
        else {
            return vec![node.clone()];
        };
        let mut template = Map::new();

        template.insert("type".to_string(), json!(TIPTAP_TEXT_NODE));

        if let Some(marks) = object.get("marks") {
            template.insert("marks".to_string(), marks.clone());
        }

        let resolved_template = transform_email_document_strings(
            &Value::Object(template),
            &passthrough_text(resolve),
        );
        let marks = resolved_template.get("marks").cloned();
        let resolved_text = resolve(variable, "text");

        return text_to_inline_nodes(&resolved_text, marks.as_ref());
    }

    if type_name == TIPTAP_TEXT_NODE {
        if let Some(text) = object.get("text").and_then(Value::as_str) {
            let resolved_node = transform_email_document_strings(node, &passthrough_text(resolve));
            let marks = resolved_node.get("marks").cloned();
            let resolved_text = resolve(text, "text");

            return text_to_inline_nodes(&resolved_text, marks.as_ref());
        }
    }

    let mut without_content = object.clone();
    let content = without_content.remove("content");
    let resolved = transform_email_document_strings(&Value::Object(without_content), resolve);
    let Some(mut resolved_object) = resolved.as_object().cloned() else {
        return vec![resolved];
    };

    if let Some(Value::Array(children)) = content {
        let resolved_children = children
            .iter()
            .flat_map(|child| resolve_email_document_node(child, resolve))
            .collect::<Vec<Value>>();

        resolved_object.insert("content".to_string(), Value::Array(resolved_children));
    }

    vec![Value::Object(resolved_object)]
}

pub fn resolve_email_document_bindings(
    document: &Value,
    resolve: &dyn Fn(&str, &str) -> String,
) -> Value {
    resolve_email_document_node(document, resolve)
        .into_iter()
        .next()
        .unwrap_or(Value::Null)
}

pub fn get_full_html_email_if_whole_body(document: &Value) -> Option<String> {
    let blocks = document.get("content").and_then(Value::as_array)?;
    let [first] = blocks.as_slice() else {
        return None;
    };

    if first.get("type").and_then(Value::as_str) != Some(TIPTAP_HTML_DOCUMENT_NODE) {
        return None;
    }

    first
        .get("attrs")
        .and_then(Value::as_object)
        .and_then(|attrs| attrs.get("html"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

const BLOCK_NODES: [&str; 8] = [
    TIPTAP_PARAGRAPH_NODE,
    "heading",
    "listItem",
    "blockquote",
    "section",
    "button",
    "divider",
    TIPTAP_HARD_BREAK_NODE,
];

fn collect_plain_text(node: &Value, out: &mut String) {
    let Some(object) = node.as_object() else {
        return;
    };
    let type_name = type_of(object).unwrap_or_default();

    if type_name == TIPTAP_HTML_DOCUMENT_NODE || type_name == TIPTAP_HTML_NODE {
        return;
    }

    if let Some(Value::String(text)) = object.get("text") {
        out.push_str(text);
    }

    let ends_block = BLOCK_NODES.contains(&type_name);
    let mut pushed_child = false;

    if let Some(Value::Array(children)) = object.get("content") {
        let before = out.len();

        for child in children {
            collect_plain_text(child, out);
        }

        pushed_child = out.len() > before;
    }

    if ends_block && pushed_child {
        out.push('\n');
    }
}

pub fn email_document_to_plain_text(document: &Value) -> String {
    let mut out = String::new();

    collect_plain_text(document, &mut out);

    out.trim().to_string()
}

fn stringify_resolved_value(value: &VariableValue) -> String {
    let Some(json) = value.as_json() else {
        return String::new();
    };

    match json {
        Value::Null => String::new(),
        Value::Object(_) | Value::Array(_) => json_to_compact_string(json),
        Value::Number(number) => number_to_display_string(number),
        Value::Bool(flag) => flag.to_string(),
        Value::String(text) => text.clone(),
    }
}

pub fn resolve_workflow_email_template_string(
    value: &str,
    context: &Value,
    escape_values: bool,
) -> String {
    let mut out = String::new();
    let mut cursor = 0_usize;

    for (start, end, token) in find_variable_tokens(value) {
        out.push_str(&value[cursor..start]);

        let resolved = eval_from_context(token.as_str(), context);
        let text = stringify_resolved_value(&resolved);
        let piece = if escape_values {
            escape_html(text.as_str())
        } else {
            text
        };

        out.push_str(piece.as_str());
        cursor = end;
    }

    out.push_str(&value[cursor..]);

    out
}

fn email_document_rejection(value: &Value) -> String {
    if !value.is_object() {
        return String::from("the body is not a document object");
    }

    if !is_email_document_shape(value) {
        return String::from("the document type is not \"doc\"");
    }

    String::from("the document contains a node outside the email document schema")
}

pub fn parse_email_document_or_throw(value: &Value) -> Result<Value, String> {
    if is_valid_email_document(value) {
        return Ok(value.clone());
    }

    Err(format!(
        "Invalid email document: {}",
        email_document_rejection(value)
    ))
}

pub fn resolve_email_body(body: &str, context: &Value) -> Result<Value, String> {
    let parsed = serde_json::from_str::<Value>(body).unwrap_or(Value::Null);
    let document = parse_email_document_or_throw(&parsed)?;
    let resolved = resolve_email_document_bindings(&document, &|value, string_context| {
        resolve_workflow_email_template_string(value, context, string_context == "html")
    });
    let from_variable = get_full_html_email_if_whole_body(&resolved)
        .and_then(|raw| serde_json::from_str::<Value>(raw.as_str()).ok());

    match from_variable {
        Some(value) if is_email_document_shape(&value) => parse_email_document_or_throw(&value),
        _ => Ok(resolved),
    }
}

