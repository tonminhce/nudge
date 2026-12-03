use serde_json::Map;
use serde_json::Value;
use uuid::Uuid;

use crate::metadata::api::errors::GraphQlError;

use super::errors;

pub const CREATE_INPUT_TYPE: &str = "CreateSkillInput";
pub const UPDATE_INPUT_TYPE: &str = "UpdateSkillInput";

pub fn collapse_whitespace(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut pending_space = false;

    for character in value.trim().chars() {
        if character.is_whitespace() {
            pending_space = true;
            continue;
        }
        if pending_space && !out.is_empty() {
            out.push(' ');
        }
        pending_space = false;
        out.push(character);
    }

    out
}

fn text_field(
    input: &Map<String, Value>,
    name: &str,
    input_type: &str,
    required: bool,
) -> Result<Option<String>, GraphQlError> {
    match input.get(name) {
        None if required => Err(errors::missing_input_field(input_type, name, "String")),
        None => Ok(None),
        Some(Value::Null) if required => Err(errors::null_for_required_field("String")),
        Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(value) => Err(errors::non_string_value(name, value)),
    }
}

fn uuid_field(
    input: &Map<String, Value>,
    name: &str,
    input_type: &str,
    required: bool,
) -> Result<Option<Uuid>, GraphQlError> {
    match input.get(name) {
        None if required => Err(errors::missing_input_field(input_type, name, "UUID")),
        None => Ok(None),
        Some(Value::Null) if required => Err(errors::null_for_required_field("UUID")),
        Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Uuid::parse_str(value)
            .map(Some)
            .map_err(|_| errors::invalid_uuid(&Value::String(value.clone()))),
        Some(_) => Err(errors::uuid_must_be_a_string()),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CreateSkillInput {
    pub id: Option<Uuid>,
    pub name: String,
    pub label: String,
    pub icon: Option<String>,
    pub description: Option<String>,
    pub content: String,
}

pub fn parse_create(input: &Map<String, Value>) -> Result<CreateSkillInput, GraphQlError> {
    Ok(CreateSkillInput {
        id: uuid_field(input, "id", CREATE_INPUT_TYPE, false)?,
        name: collapse_whitespace(
            &text_field(input, "name", CREATE_INPUT_TYPE, true)?.unwrap_or_default(),
        ),
        label: collapse_whitespace(
            &text_field(input, "label", CREATE_INPUT_TYPE, true)?.unwrap_or_default(),
        ),
        icon: text_field(input, "icon", CREATE_INPUT_TYPE, false)?
            .map(|value| collapse_whitespace(&value)),
        description: text_field(input, "description", CREATE_INPUT_TYPE, false)?
            .map(|value| collapse_whitespace(&value)),
        content: text_field(input, "content", CREATE_INPUT_TYPE, true)?
            .unwrap_or_default()
            .trim()
            .to_string(),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct UpdateSkillInput {
    pub id: Uuid,
    pub name: Option<String>,
    pub editable: Map<String, Value>,
}

pub fn parse_update(input: &Map<String, Value>) -> Result<UpdateSkillInput, GraphQlError> {
    let id = uuid_field(input, "id", UPDATE_INPUT_TYPE, true)?
        .ok_or_else(|| errors::missing_input_field(UPDATE_INPUT_TYPE, "id", "UUID"))?;
    let mut editable = Map::new();

    for property in ["label", "icon", "description", "content"] {
        if let Some(value) = input.get(property) {
            if value.is_null() {
                editable.insert((*property).to_string(), Value::Null);
                continue;
            }
            let value = text_field(input, property, UPDATE_INPUT_TYPE, false)?.unwrap_or_default();
            editable.insert((*property).to_string(), Value::String(value));
        }
    }

    if let Some(Value::Bool(value)) = input.get("isActive") {
        editable.insert("isActive".to_string(), Value::Bool(*value));
    }

    Ok(UpdateSkillInput {
        id,
        name: text_field(input, "name", UPDATE_INPUT_TYPE, false)?,
        editable,
    })
}
