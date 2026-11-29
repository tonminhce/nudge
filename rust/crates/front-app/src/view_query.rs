use std::collections::HashSet;

use front_core::metadata_store::RecordViewFilter;
use front_core::metadata_store::RecordViewMetadata;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use serde_json::json;
use serde_json::Value;

use crate::record_order::turn_sorts_into_order_by;
use crate::record_order::RecordSortField;
use crate::record_order::ViewSortDirection;

const ADDRESS_SUB_FIELDS: [&str; 8] = [
    "addressStreet1",
    "addressStreet2",
    "addressCity",
    "addressState",
    "addressPostcode",
    "addressCountry",
    "addressLat",
    "addressLng",
];

enum FilterTarget {
    Scalar(String),
    Composite(String, String),
}

fn filter_target(field: &FieldMetadata, filter: &RecordViewFilter) -> Option<FilterTarget> {
    if field.field_type == "RELATION" || field.field_type == "MORPH_RELATION" {
        return Some(FilterTarget::Scalar(format!("{}Id", field.name)));
    }
    let (allowed, default) = match field.field_type.as_str() {
        "FULL_NAME" => (
            matches!(
                filter.sub_field_name.as_deref(),
                Some("firstName") | Some("lastName")
            ),
            "firstName",
        ),
        "EMAILS" => (
            filter.sub_field_name.as_deref() == Some("primaryEmail"),
            "primaryEmail",
        ),
        "LINKS" => (
            filter.sub_field_name.as_deref() == Some("primaryLinkUrl"),
            "primaryLinkUrl",
        ),
        "PHONES" => (
            filter.sub_field_name.as_deref() == Some("primaryPhoneNumber"),
            "primaryPhoneNumber",
        ),
        "ADDRESS" => (
            filter
                .sub_field_name
                .as_deref()
                .is_some_and(|sub_field| ADDRESS_SUB_FIELDS.contains(&sub_field)),
            "addressCity",
        ),
        "CURRENCY" => (
            matches!(
                filter.sub_field_name.as_deref(),
                Some("amountMicros") | Some("currencyCode")
            ),
            "amountMicros",
        ),
        "ACTOR" => (
            matches!(
                filter.sub_field_name.as_deref(),
                Some("source") | Some("workspaceMemberId")
            ),
            "workspaceMemberId",
        ),
        _ => (filter.sub_field_name.is_none(), ""),
    };
    match filter.sub_field_name.as_deref() {
        Some(_) if !allowed => None,
        Some(sub_field) => Some(FilterTarget::Composite(
            field.name.clone(),
            sub_field.to_string(),
        )),
        None => {
            if default.is_empty() {
                Some(FilterTarget::Scalar(field.name.clone()))
            } else {
                Some(FilterTarget::Composite(
                    field.name.clone(),
                    default.to_string(),
                ))
            }
        }
    }
}

fn normalized_value(field: &FieldMetadata, value: &Value) -> Option<Value> {
    match field.field_type.as_str() {
        "BOOLEAN" => match value {
            Value::Bool(value) => Some(Value::Bool(*value)),
            Value::String(value) if value.eq_ignore_ascii_case("true") => Some(Value::Bool(true)),
            Value::String(value) if value.eq_ignore_ascii_case("false") => Some(Value::Bool(false)),
            _ => None,
        },
        "NUMBER" | "CURRENCY" => match value {
            Value::Number(_) => Some(value.clone()),
            Value::String(value) => serde_json::from_str::<Value>(value)
                .ok()
                .filter(Value::is_number),
            _ => None,
        },
        "MULTI_SELECT" | "ARRAY" => match value {
            Value::Array(_) => Some(value.clone()),
            Value::String(value) => Some(Value::Array(vec![Value::String(value.clone())])),
            _ => None,
        },
        _ => Some(value.clone()),
    }
}

fn contains_pattern(value: &str) -> String {
    let mut pattern = String::with_capacity(value.len() + 2);
    pattern.push('%');
    for character in value.chars() {
        if matches!(character, '%' | '_' | '\\') {
            pattern.push('\\');
        }
        pattern.push(character);
    }
    pattern.push('%');
    pattern
}

fn text_value(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        Value::Bool(value) => Some(value.to_string()),
        _ => None,
    }
}

fn filter_leaf(object: &ObjectMetadata, filter: &RecordViewFilter) -> Option<Value> {
    if filter.view_filter_group_id.is_some() || filter.relation_target_field_metadata_id.is_some() {
        return None;
    }
    let field = object
        .fields_list
        .iter()
        .find(|field| field.id == filter.field_metadata_id)?;
    let target = filter_target(field, filter)?;
    let operand = filter.operand.as_str();
    if matches!(operand, "IS_EMPTY" | "IS_NOT_EMPTY") {
        let empty = if matches!(field.field_type.as_str(), "ARRAY" | "MULTI_SELECT") {
            json!({"isEmptyArray": true})
        } else {
            json!({"is": "NULL"})
        };
        let leaf = if operand == "IS_NOT_EMPTY" {
            json!({"not": empty})
        } else {
            empty
        };
        return Some(match target {
            FilterTarget::Scalar(name) => json!({ (name): leaf }),
            FilterTarget::Composite(name, sub_field) => {
                json!({ (name): { (sub_field): leaf } })
            }
        });
    }
    let value = normalized_value(field, &filter.value)?;
    let set_field = matches!(
        field.field_type.as_str(),
        "SELECT" | "MULTI_SELECT" | "UUID" | "RELATION" | "MORPH_RELATION"
    );
    if operand == "CONTAINS" || operand == "DOES_NOT_CONTAIN" {
        let raw = text_value(&value)?;
        let pattern = contains_pattern(&raw);
        let leaf = match field.field_type.as_str() {
            "MULTI_SELECT" => {
                if operand != "CONTAINS" {
                    return None;
                }
                json!({"containsAny": value})
            }
            "ARRAY" => json!({"containsIlike": pattern}),
            "TEXT" | "RAW_JSON" | "FILES" if filter.sub_field_name.is_none() => {
                json!({"ilike": pattern})
            }
            "FULL_NAME" | "EMAILS" | "LINKS" | "PHONES" | "ADDRESS"
                if filter.sub_field_name.is_some() =>
            {
                json!({"ilike": pattern})
            }
            _ => return None,
        };
        let leaf = if operand == "DOES_NOT_CONTAIN" {
            json!({"not": leaf})
        } else {
            leaf
        };
        return Some(match target {
            FilterTarget::Scalar(name) => json!({ (name): leaf }),
            FilterTarget::Composite(name, sub_field) => {
                json!({ (name): { (sub_field): leaf } })
            }
        });
    }
    let operator = match operand {
        "IS" => "eq",
        "IS_NOT" => "neq",
        "LESS_THAN_OR_EQUAL" => "lte",
        "GREATER_THAN_OR_EQUAL" => "gte",
        "IS_BEFORE" => "lt",
        "IS_AFTER" => "gte",
        _ => return None,
    };
    if set_field && operand == "IS_NOT" {
        let values = value.as_array().cloned().unwrap_or_else(|| vec![value]);
        let leaf = json!({"not": {"in": values}});
        return Some(match target {
            FilterTarget::Scalar(name) => json!({ (name): leaf }),
            FilterTarget::Composite(name, sub_field) => {
                json!({ (name): { (sub_field): leaf } })
            }
        });
    }
    let leaf = json!({ (operator): value });
    Some(match target {
        FilterTarget::Scalar(name) => json!({ (name): leaf }),
        FilterTarget::Composite(name, sub_field) => json!({ (name): { (sub_field): leaf } }),
    })
}

pub fn view_filter(
    object: &ObjectMetadata,
    metadata: &RecordViewMetadata,
    view_id: &str,
) -> Option<Value> {
    let mut seen = HashSet::new();
    let mut filters = metadata
        .filters_for_view(view_id)
        .into_iter()
        .filter_map(|filter| filter_leaf(object, filter))
        .filter(|filter| seen.insert(filter.to_string()))
        .collect::<Vec<_>>();
    match filters.len() {
        0 => None,
        1 => filters.pop(),
        _ => Some(json!({"and": filters})),
    }
}

pub fn view_order_by(
    object: &ObjectMetadata,
    metadata: &RecordViewMetadata,
    view_id: &str,
) -> Option<Value> {
    let mut sorts = Vec::<RecordSortField>::new();
    let mut seen = HashSet::new();
    for sort in metadata.sorts_for_view(view_id) {
        let Some(field) = object
            .fields_list
            .iter()
            .find(|field| field.id == sort.field_metadata_id)
        else {
            continue;
        };
        if !seen.insert(field.name.clone()) {
            continue;
        }
        let direction = if sort.direction == "DESC" {
            ViewSortDirection::Desc
        } else {
            ViewSortDirection::Asc
        };
        sorts.push(RecordSortField {
            field_name: field.name.clone(),
            direction,
            sub_field_name: sort.sub_field_name.clone(),
        });
    }
    if sorts.is_empty() {
        None
    } else {
        let order_by = turn_sorts_into_order_by(object, &sorts);
        (!order_by.is_empty()).then(|| Value::Array(order_by))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use front_core::metadata_store::RecordViewSort;
    use serde_json::json;

    fn object() -> ObjectMetadata {
        serde_json::from_value(json!({
            "id": "person-id",
            "nameSingular": "person",
            "namePlural": "people",
            "labelIdentifierFieldMetadataId": "name-id",
            "fieldsList": [
                {"id": "name-id", "name": "name", "label": "Name", "type": "FULL_NAME", "isActive": true},
                {"id": "email-id", "name": "emails", "label": "Emails", "type": "EMAILS", "isActive": true},
                {"id": "stage-id", "name": "stage", "label": "Stage", "type": "SELECT", "isActive": true},
                {"id": "job-id", "name": "jobTitle", "label": "Job title", "type": "TEXT", "isActive": true},
                {"id": "company-id", "name": "company", "label": "Company", "type": "RELATION", "isActive": true, "relation": {"type": "MANY_TO_ONE", "targetObjectMetadata": {"id": "company-object", "nameSingular": "company", "namePlural": "companies", "fieldsList": []}}},
                {"id": "position-id", "name": "position", "label": "Position", "type": "POSITION", "isActive": true}
            ]
        }))
        .unwrap()
    }

    fn filter(
        id: &str,
        field_id: &str,
        operand: &str,
        value: Value,
        sub_field: Option<&str>,
    ) -> RecordViewFilter {
        RecordViewFilter {
            id: id.to_string(),
            field_metadata_id: field_id.to_string(),
            operand: operand.to_string(),
            value,
            view_id: "custom".to_string(),
            sub_field_name: sub_field.map(str::to_string),
            ..Default::default()
        }
    }

    #[test]
    fn named_view_filters_map_composites_relations_and_negative_contains() {
        let object = object();
        let metadata = RecordViewMetadata {
            view_filters: vec![
                filter(
                    "name",
                    "name-id",
                    "CONTAINS",
                    json!("Ada"),
                    Some("firstName"),
                ),
                filter(
                    "email",
                    "email-id",
                    "IS",
                    json!("ada@example.com"),
                    Some("primaryEmail"),
                ),
                filter("company", "company-id", "IS", json!("company-1"), None),
                filter("job", "job-id", "DOES_NOT_CONTAIN", json!("Arch"), None),
            ],
            ..Default::default()
        };
        let value = view_filter(&object, &metadata, "custom").expect("view filter");
        assert_eq!(value["and"][0]["companyId"]["eq"], "company-1");
        assert_eq!(
            value["and"][1]["emails"]["primaryEmail"]["eq"],
            "ada@example.com"
        );
        assert_eq!(value["and"][2]["jobTitle"]["not"]["ilike"], "%Arch%");
        assert_eq!(value["and"][3]["name"]["firstName"]["ilike"], "%Ada%");
    }

    #[test]
    fn named_view_filters_skip_grouped_relative_unknown_and_duplicate_rules() {
        let object = object();
        let mut grouped = filter("grouped", "stage-id", "IS", json!("NEW"), None);
        grouped.view_filter_group_id = Some("group-1".to_string());
        let metadata = RecordViewMetadata {
            view_filters: vec![
                grouped,
                filter(
                    "relative",
                    "name-id",
                    "IS_TODAY",
                    json!(null),
                    Some("firstName"),
                ),
                filter("unknown", "missing", "IS", json!("x"), None),
                filter("one", "stage-id", "IS", json!("NEW"), None),
                filter("duplicate", "stage-id", "IS", json!("NEW"), None),
            ],
            ..Default::default()
        };
        assert_eq!(
            view_filter(&object, &metadata, "custom"),
            Some(json!({"stage": {"eq": "NEW"}}))
        );
    }

    #[test]
    fn named_view_sorts_use_metadata_types_direction_and_position_tiebreaker() {
        let object = object();
        let metadata = RecordViewMetadata {
            view_sorts: vec![RecordViewSort {
                id: "sort".to_string(),
                field_metadata_id: "name-id".to_string(),
                direction: "DESC".to_string(),
                view_id: "custom".to_string(),
                sub_field_name: Some("lastName".to_string()),
                relation_target_field_metadata_id: None,
            }],
            ..Default::default()
        };
        let value = view_order_by(&object, &metadata, "custom").expect("view order");
        assert_eq!(value[0]["name"]["lastName"], "DescNullsLast");
        assert_eq!(value[1]["name"]["firstName"], "DescNullsLast");
        assert_eq!(value[2]["position"], "AscNullsFirst");
    }
}
