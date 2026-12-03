use serde_json::json;
use serde_json::Value;
use uuid::Uuid;

use crate::metadata::builders::FailedFlatEntityValidation;
use crate::metadata::builders::FlatEntityValidationError;

use super::errors;

pub fn required_property_errors(label: &str, content: &str) -> Vec<FlatEntityValidationError> {
    let mut errors = label_error(label);

    errors.extend(content_error(content));
    errors
}

pub fn label_error(label: &str) -> Vec<FlatEntityValidationError> {
    if label.is_empty() {
        return vec![errors::validation_error(
            errors::INVALID_SKILL_INPUT,
            "Label cannot be empty",
        )];
    }

    Vec::new()
}

pub fn content_error(content: &str) -> Vec<FlatEntityValidationError> {
    if content.is_empty() {
        return vec![errors::validation_error(
            errors::INVALID_SKILL_INPUT,
            "Content cannot be empty",
        )];
    }

    Vec::new()
}

pub fn name_uniqueness_errors(
    name: &str,
    existing: impl IntoIterator<Item = impl AsRef<str>>,
) -> Vec<FlatEntityValidationError> {
    if existing
        .into_iter()
        .any(|candidate| candidate.as_ref() == name)
    {
        return vec![errors::name_taken_error(name)];
    }

    Vec::new()
}

fn failure(
    validation_type: &str,
    minimal_information: Value,
    errors: Vec<FlatEntityValidationError>,
) -> FailedFlatEntityValidation {
    FailedFlatEntityValidation {
        validation_type: validation_type.to_string(),
        metadata_name: Some(crate::metadata::actions::MetadataName::Skill),
        errors,
        flat_entity_minimal_information: minimal_information,
    }
}

pub fn create_failure(
    universal_identifier: Uuid,
    name: &str,
    errors: Vec<FlatEntityValidationError>,
) -> FailedFlatEntityValidation {
    failure(
        "create",
        json!({ "universalIdentifier": universal_identifier.to_string(), "name": name }),
        errors,
    )
}

pub fn update_failure(
    universal_identifier: Uuid,
    errors: Vec<FlatEntityValidationError>,
) -> FailedFlatEntityValidation {
    failure(
        "update",
        json!({ "universalIdentifier": universal_identifier.to_string() }),
        errors,
    )
}
