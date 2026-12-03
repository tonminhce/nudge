use serde_json::json;
use serde_json::Value;

use crate::metadata::api::errors::GraphQlError;
use crate::metadata::builders::FailedFlatEntityValidation;
use crate::metadata::builders::FlatEntityValidationError;
use crate::metadata::builders::OrchestratorFailureReport;

pub const SKILL_NOT_FOUND: &str = "SKILL_NOT_FOUND";
pub const SKILL_ALREADY_EXISTS: &str = "SKILL_ALREADY_EXISTS";
pub const SKILL_IS_STANDARD: &str = "SKILL_IS_STANDARD";
pub const INVALID_SKILL_INPUT: &str = "INVALID_SKILL_INPUT";

pub fn not_found() -> GraphQlError {
    GraphQlError::not_found("Skill not found")
        .with_sub_code(SKILL_NOT_FOUND)
        .with_user_friendly_message("Skill not found.")
}

pub fn is_standard(message: impl Into<String>) -> GraphQlError {
    let message = message.into();

    GraphQlError::forbidden(message)
        .with_sub_code(SKILL_IS_STANDARD)
        .with_user_friendly_message("Standard skills cannot be modified.")
}

pub fn rename_refused() -> GraphQlError {
    GraphQlError::user_input("Cannot rename a skill owned by another application")
        .with_sub_code(INVALID_SKILL_INPUT)
        .with_user_friendly_message("A skill installed by an application cannot be renamed.")
}

pub fn validation_error(code: &str, message: &str) -> FlatEntityValidationError {
    FlatEntityValidationError {
        code: code.to_string(),
        message: message.to_string(),
        user_friendly_message: Some(message.to_string()),
        value: None,
    }
}

pub fn name_taken_error(name: &str) -> FlatEntityValidationError {
    FlatEntityValidationError {
        code: SKILL_ALREADY_EXISTS.to_string(),
        message: format!("Skill with name \"{name}\" already exists"),
        user_friendly_message: Some("A skill with this name already exists".to_string()),
        value: None,
    }
}

pub fn migration_failure(outer_message: &str, failure: FailedFlatEntityValidation) -> GraphQlError {
    let mut report = OrchestratorFailureReport::default();

    report.push_all(
        crate::metadata::actions::MetadataName::Skill,
        vec![failure],
    );

    GraphQlError::builder_failure(outer_message, &report)
}

pub fn missing_input_field(input_type: &str, name: &str, type_label: &str) -> GraphQlError {
    GraphQlError::user_input(format!(
        "Field \"{input_type}.{name}\" of required type \"{type_label}!\" was not provided."
    ))
    .with_extensions(json!({
        "http": { "status": 400 },
        "userFriendlyMessage": "An error occurred.",
    }))
}

pub fn null_for_required_field(type_label: &str) -> GraphQlError {
    GraphQlError::user_input(format!(
        "Expected value of type \"{type_label}!\", found null."
    ))
    .with_extensions(json!({
        "http": { "status": 400 },
        "userFriendlyMessage": "An error occurred.",
    }))
}

pub fn non_string_value(field: &str, value: &Value) -> GraphQlError {
    GraphQlError::user_input(format!(
        "String cannot represent a non string value: {field}={value}"
    ))
    .with_extensions(json!({
        "http": { "status": 400 },
        "userFriendlyMessage": "An error occurred.",
    }))
}

pub fn invalid_uuid(value: &Value) -> GraphQlError {
    GraphQlError::validation(format!("Invalid UUID: '{value}'"))
        .with_extensions(json!({ "value": value }))
}

pub fn uuid_must_be_a_string() -> GraphQlError {
    GraphQlError::validation("UUID must be a string")
}
