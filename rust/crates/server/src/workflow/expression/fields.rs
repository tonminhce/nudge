use std::collections::BTreeMap;

use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::RelationType;

pub const VALIDATION_RULE_PREVIOUS_VARIABLE_NAME: &str = "previous";
pub const VALIDATION_RULE_NOW_VARIABLE_NAME: &str = "now";
pub const VALIDATION_RULE_EXPRESSION_MAX_LENGTH: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationRuleFieldDescriptor {
    pub name: String,
    pub field_type: FieldMetadataType,
    pub universal_identifier: String,
    pub relation_type: Option<RelationType>,
    pub relation_target_fields: Option<Vec<ValidationRuleFieldDescriptor>>,
}

impl ValidationRuleFieldDescriptor {
    pub fn scalar(name: impl Into<String>, field_type: FieldMetadataType) -> Self {
        Self {
            name: name.into(),
            field_type,
            universal_identifier: String::new(),
            relation_type: None,
            relation_target_fields: None,
        }
    }
}

pub type ValidationRuleBindings = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationRuleResolutionError {
    pub message: String,
    pub code: &'static str,
}

impl ValidationRuleResolutionError {
    fn new(message: impl Into<String>, code: &'static str) -> Self {
        Self {
            message: message.into(),
            code,
        }
    }
}

pub fn composite_type_properties(field_type: &FieldMetadataType) -> Option<&'static [&'static str]> {
    Some(match field_type {
        FieldMetadataType::Links => &["primaryLinkLabel", "primaryLinkUrl", "secondaryLinks"],
        FieldMetadataType::Currency => &["amountMicros", "currencyCode"],
        FieldMetadataType::FullName => &["firstName", "lastName"],
        FieldMetadataType::Address => &[
            "addressStreet1",
            "addressStreet2",
            "addressCity",
            "addressPostcode",
            "addressState",
            "addressCountry",
            "addressLat",
            "addressLng",
        ],
        FieldMetadataType::Actor => &["source", "workspaceMemberId", "name", "context"],
        FieldMetadataType::Emails => &["primaryEmail", "additionalEmails"],
        FieldMetadataType::Phones => &[
            "primaryPhoneNumber",
            "primaryPhoneCountryCode",
            "primaryPhoneCallingCode",
            "additionalPhones",
        ],
        FieldMetadataType::RichText => &["blocknote", "markdown", "tiptap"],
        _ => return None,
    })
}

pub fn composite_type_emptiness_subfields(field_type: &FieldMetadataType) -> Option<&'static [&'static str]> {
    Some(match field_type {
        FieldMetadataType::Currency => &["amountMicros"],
        FieldMetadataType::FullName => &["firstName", "lastName"],
        FieldMetadataType::Links => &["primaryLinkUrl"],
        FieldMetadataType::Emails => &["primaryEmail"],
        FieldMetadataType::Phones => &["primaryPhoneNumber"],
        _ => return None,
    })
}

fn is_relation_field(field: &ValidationRuleFieldDescriptor) -> bool {
    matches!(
        field.field_type,
        FieldMetadataType::Relation | FieldMetadataType::MorphRelation
    )
}

fn resolve_subfield_segments(
    field: &ValidationRuleFieldDescriptor,
    subfield_segments: &[String],
    path: &str,
) -> Result<(), ValidationRuleResolutionError> {
    if subfield_segments.is_empty() {
        return Ok(());
    }

    let Some(properties) = composite_type_properties(&field.field_type) else {
        return Err(ValidationRuleResolutionError::new(
            format!(
                "\"{path}\" goes deeper than the field \"{}\" allows",
                field.name
            ),
            "SUBFIELD_TOO_DEEP",
        ));
    };

    if subfield_segments.len() > 1 {
        return Err(ValidationRuleResolutionError::new(
            format!(
                "\"{path}\" goes deeper than the field \"{}\" allows",
                field.name
            ),
            "SUBFIELD_TOO_DEEP",
        ));
    }

    let subfield_name = subfield_segments[0].as_str();
    if properties.contains(&subfield_name) {
        return Ok(());
    }

    Err(ValidationRuleResolutionError::new(
        format!(
            "\"{subfield_name}\" is not a subfield of \"{}\"",
            field.name
        ),
        "UNKNOWN_SUBFIELD",
    ))
}

fn resolve_previous_value_path(
    path: &str,
    member_segments: &[String],
    fields: &[ValidationRuleFieldDescriptor],
) -> Result<ValidationRuleBindings, ValidationRuleResolutionError> {
    let Some(field_segment) = member_segments.first() else {
        return Err(ValidationRuleResolutionError::new(
            format!("\"{path}\" is not a value"),
            "NOT_A_VALUE",
        ));
    };

    let Some(field) = fields
        .iter()
        .find(|candidate| candidate.name == *field_segment)
    else {
        return Err(ValidationRuleResolutionError::new(
            format!("Unknown field \"{field_segment}\""),
            "UNKNOWN_FIELD",
        ));
    };

    if is_relation_field(field) {
        return Err(ValidationRuleResolutionError::new(
            format!(
                "\"{path}\" reads a relation, but previous values only cover this record's own fields"
            ),
            "PREVIOUS_VALUE_OF_RELATION",
        ));
    }

    resolve_subfield_segments(field, &member_segments[1..], path)?;

    Ok(BTreeMap::from([(
        format!("{VALIDATION_RULE_PREVIOUS_VARIABLE_NAME}.{field_segment}"),
        field.universal_identifier.clone(),
    )]))
}

pub fn resolve_validation_rule_identifier_path(
    path: &str,
    fields: &[ValidationRuleFieldDescriptor],
) -> Result<ValidationRuleBindings, ValidationRuleResolutionError> {
    let segments = path.split('.').collect::<Vec<_>>();
    let Some(root_segment) = segments.first() else {
        return Err(ValidationRuleResolutionError::new(
            format!("\"{path}\" is not a value"),
            "NOT_A_VALUE",
        ));
    };
    let member_segments = segments[1..]
        .iter()
        .map(|segment| (*segment).to_string())
        .collect::<Vec<_>>();

    if *root_segment == VALIDATION_RULE_NOW_VARIABLE_NAME {
        return if member_segments.is_empty() {
            Ok(BTreeMap::new())
        } else {
            Err(ValidationRuleResolutionError::new(
                format!("\"{path}\" is not a value"),
                "NOT_A_VALUE",
            ))
        };
    }

    if *root_segment == VALIDATION_RULE_PREVIOUS_VARIABLE_NAME {
        return resolve_previous_value_path(path, &member_segments, fields);
    }

    let Some(root_field) = fields.iter().find(|field| field.name == *root_segment) else {
        return Err(ValidationRuleResolutionError::new(
            format!("Unknown field \"{root_segment}\""),
            "UNKNOWN_FIELD",
        ));
    };

    if !is_relation_field(root_field) {
        resolve_subfield_segments(root_field, &member_segments, path)?;

        return Ok(BTreeMap::from([(
            root_segment.to_string(),
            root_field.universal_identifier.clone(),
        )]));
    }

    if root_field.field_type == FieldMetadataType::MorphRelation
        || root_field.relation_type != Some(RelationType::ManyToOne)
        || root_field.relation_target_fields.is_none()
    {
        return Err(ValidationRuleResolutionError::new(
            format!("\"{root_segment}\" is not a to-one relation"),
            "NOT_A_TO_ONE_RELATION",
        ));
    }

    let target_fields = root_field
        .relation_target_fields
        .as_ref()
        .cloned()
        .unwrap_or_default();

    let Some(target_field_segment) = member_segments.first() else {
        return Ok(BTreeMap::from([(
            root_segment.to_string(),
            root_field.universal_identifier.clone(),
        )]));
    };

    let Some(target_field) = target_fields
        .iter()
        .find(|field| field.name == *target_field_segment)
    else {
        return Err(ValidationRuleResolutionError::new(
            format!(
                "Unknown field \"{target_field_segment}\" on \"{root_segment}\""
            ),
            "UNKNOWN_RELATION_TARGET_FIELD",
        ));
    };

    if is_relation_field(target_field) {
        return Err(ValidationRuleResolutionError::new(
            format!("\"{path}\" goes more than one relation deep"),
            "RELATION_TOO_DEEP",
        ));
    }

    resolve_subfield_segments(target_field, &member_segments[1..], path)?;

    Ok(BTreeMap::from([
        (
            root_segment.to_string(),
            root_field.universal_identifier.clone(),
        ),
        (
            format!("{root_segment}.{target_field_segment}"),
            target_field.universal_identifier.clone(),
        ),
    ]))
}

pub fn get_validation_rule_previous_value_field_path(path: &str) -> Option<String> {
    let prefix = format!("{VALIDATION_RULE_PREVIOUS_VARIABLE_NAME}.");
    path.strip_prefix(prefix.as_str())
        .map(|value| value.to_string())
}

pub fn is_validation_rule_previous_value_path(path: &str) -> bool {
    path.starts_with(&format!("{VALIDATION_RULE_PREVIOUS_VARIABLE_NAME}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(name: &str, field_type: FieldMetadataType) -> ValidationRuleFieldDescriptor {
        ValidationRuleFieldDescriptor {
            name: name.to_string(),
            field_type,
            universal_identifier: format!("uid-{name}"),
            relation_type: None,
            relation_target_fields: None,
        }
    }

    fn relation(
        name: &str,
        targets: Vec<ValidationRuleFieldDescriptor>,
    ) -> ValidationRuleFieldDescriptor {
        ValidationRuleFieldDescriptor {
            name: name.to_string(),
            field_type: FieldMetadataType::Relation,
            universal_identifier: format!("uid-{name}"),
            relation_type: Some(RelationType::ManyToOne),
            relation_target_fields: Some(targets),
        }
    }

    #[test]
    fn a_scalar_field_binds_to_its_universal_identifier() {
        let bindings =
            resolve_validation_rule_identifier_path("employees", &[field("employees", FieldMetadataType::Number)])
                .expect("the path resolves");
        assert_eq!(bindings.get("employees"), Some(&String::from("uid-employees")));
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let error = resolve_validation_rule_identifier_path("nope", &[]).expect_err("the path fails");
        assert_eq!(error.code, "UNKNOWN_FIELD");
        assert_eq!(error.message, "Unknown field \"nope\"");
    }

    #[test]
    fn a_composite_field_accepts_only_its_own_subfields() {
        let fields = vec![field("address", FieldMetadataType::Address)];
        assert!(resolve_validation_rule_identifier_path("address.addressCity", &fields).is_ok());

        let error = resolve_validation_rule_identifier_path("address.nope", &fields).expect_err("the path fails");
        assert_eq!(error.code, "UNKNOWN_SUBFIELD");
    }

    #[test]
    fn a_to_one_relation_binds_itself_and_its_target_field() {
        let fields = vec![relation(
            "company",
            vec![field("employees", FieldMetadataType::Number)],
        )];

        let bindings =
            resolve_validation_rule_identifier_path("company.employees", &fields).expect("the path resolves");
        assert_eq!(bindings.get("company"), Some(&String::from("uid-company")));
        assert_eq!(
            bindings.get("company.employees"),
            Some(&String::from("uid-employees"))
        );
    }

    #[test]
    fn a_relation_without_a_target_is_refused() {
        let fields = vec![relation("company", Vec::new())];
        let error =
            resolve_validation_rule_identifier_path("company.employees", &fields).expect_err("the path fails");
        assert_eq!(error.code, "UNKNOWN_RELATION_TARGET_FIELD");
    }

    #[test]
    fn a_previous_value_path_binds_the_previous_prefix() {
        let fields = vec![field("employees", FieldMetadataType::Number)];
        let bindings = resolve_validation_rule_identifier_path("previous.employees", &fields)
            .expect("the path resolves");
        assert_eq!(
            bindings.get("previous.employees"),
            Some(&String::from("uid-employees"))
        );
    }

    #[test]
    fn a_previous_value_of_a_relation_is_refused() {
        let fields = vec![relation(
            "company",
            vec![field("employees", FieldMetadataType::Number)],
        )];
        let error =
            resolve_validation_rule_identifier_path("previous.company", &fields).expect_err("the path fails");
        assert_eq!(error.code, "PREVIOUS_VALUE_OF_RELATION");
    }

    #[test]
    fn the_now_variable_binds_nothing() {
        let bindings = resolve_validation_rule_identifier_path("now", &[]).expect("the path resolves");
        assert!(bindings.is_empty());
    }

    #[test]
    fn the_previous_value_path_is_read_from_the_prefix() {
        assert_eq!(
            get_validation_rule_previous_value_field_path("previous.employees"),
            Some(String::from("employees"))
        );
        assert_eq!(get_validation_rule_previous_value_field_path("employees"), None);
    }
}
