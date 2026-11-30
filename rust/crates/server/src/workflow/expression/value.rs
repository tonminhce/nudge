use std::collections::BTreeMap;

use serde_json::Value;

use crate::metadata::flat::FieldMetadataType;

#[derive(Debug, Clone, PartialEq)]
pub enum RuleValue {
    Undefined,
    Null,
    Placeholder(BTreeMap<String, RuleValue>),
    Boolean(bool),
    Number(f64),
    String(String),
    Array(Vec<RuleValue>),
    Object {
        fields: BTreeMap<String, RuleValue>,
        composite_type: Option<FieldMetadataType>,
    },
}

impl RuleValue {
    pub fn from_json(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::Bool(value) => Self::Boolean(*value),
            Value::Number(value) => Self::Number(value.as_f64().unwrap_or(f64::NAN)),
            Value::String(value) => Self::String(value.clone()),
            Value::Array(values) => {
                Self::Array(values.iter().map(Self::from_json).collect())
            }
            Value::Object(fields) => Self::Object {
                fields: fields
                    .iter()
                    .map(|(key, value)| (key.clone(), Self::from_json(value)))
                    .collect(),
                composite_type: None,
            },
        }
    }

    pub fn object(fields: BTreeMap<String, RuleValue>) -> Self {
        Self::Object {
            fields,
            composite_type: None,
        }
    }

    pub fn is_defined(&self) -> bool {
        !matches!(self, Self::Undefined | Self::Null | Self::Placeholder(_))
    }

    pub fn is_plain_object(&self) -> bool {
        matches!(self, Self::Object { .. } | Self::Placeholder(_))
    }

    pub fn as_object(&self) -> Option<&BTreeMap<String, RuleValue>> {
        match self {
            Self::Object { fields, .. } => Some(fields),
            Self::Placeholder(fields) => Some(fields),
            _ => None,
        }
    }

    pub fn as_array(&self) -> Option<&[RuleValue]> {
        match self {
            Self::Array(values) => Some(values),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(value) => Some(value),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    pub fn get(&self, key: &str) -> Option<&RuleValue> {
        self.as_object().and_then(|fields| fields.get(key))
    }

    pub fn composite_type(&self) -> Option<&FieldMetadataType> {
        match self {
            Self::Object { composite_type, .. } => composite_type.as_ref(),
            _ => None,
        }
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Self::Undefined | Self::Null | Self::Placeholder(_) => false,
            Self::Boolean(value) => *value,
            Self::Number(value) => *value != 0.0 && !value.is_nan(),
            Self::String(value) => !value.is_empty(),
            Self::Array(_) | Self::Object { .. } => true,
        }
    }
}
