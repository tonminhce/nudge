use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use serde_json::json;
use serde_json::Value;

const EQUALITY_OPERATORS: [FilterOperator; 4] = [
    FilterOperator::Eq,
    FilterOperator::NotEq,
    FilterOperator::IsEmpty,
    FilterOperator::IsNotEmpty,
];
const TEXT_OPERATORS: [FilterOperator; 7] = [
    FilterOperator::Eq,
    FilterOperator::NotEq,
    FilterOperator::Contains,
    FilterOperator::StartsWith,
    FilterOperator::EndsWith,
    FilterOperator::IsEmpty,
    FilterOperator::IsNotEmpty,
];
const COMPARISON_OPERATORS: [FilterOperator; 8] = [
    FilterOperator::Eq,
    FilterOperator::NotEq,
    FilterOperator::GreaterThan,
    FilterOperator::GreaterThanOrEqual,
    FilterOperator::LessThan,
    FilterOperator::LessThanOrEqual,
    FilterOperator::IsEmpty,
    FilterOperator::IsNotEmpty,
];
const BOOLEAN_OPERATORS: [FilterOperator; 3] = [
    FilterOperator::Eq,
    FilterOperator::IsEmpty,
    FilterOperator::IsNotEmpty,
];
const ADDRESS_FILTER_FIELDS: [&str; 3] = ["addressCity", "addressStreet1", "addressCountry"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilterRule {
    pub field: String,
    pub operator: FilterOperator,
    pub value: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FilterOperator {
    Eq,
    NotEq,
    Contains,
    StartsWith,
    EndsWith,
    GreaterThan,
    GreaterThanOrEqual,
    LessThan,
    LessThanOrEqual,
    IsEmpty,
    IsNotEmpty,
}

impl FilterOperator {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Eq => "eq",
            Self::NotEq => "neq",
            Self::Contains => "contains",
            Self::StartsWith => "startsWith",
            Self::EndsWith => "endsWith",
            Self::GreaterThan => "gt",
            Self::GreaterThanOrEqual => "gte",
            Self::LessThan => "lt",
            Self::LessThanOrEqual => "lte",
            Self::IsEmpty => "isEmpty",
            Self::IsNotEmpty => "isNotEmpty",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "eq" => Some(Self::Eq),
            "neq" => Some(Self::NotEq),
            "contains" => Some(Self::Contains),
            "startsWith" => Some(Self::StartsWith),
            "endsWith" => Some(Self::EndsWith),
            "gt" => Some(Self::GreaterThan),
            "gte" => Some(Self::GreaterThanOrEqual),
            "lt" => Some(Self::LessThan),
            "lte" => Some(Self::LessThanOrEqual),
            "isEmpty" => Some(Self::IsEmpty),
            "isNotEmpty" => Some(Self::IsNotEmpty),
            _ => None,
        }
    }

    pub fn allowed_for(field: &FieldMetadata) -> Vec<Self> {
        if field.field_type == "RELATION" {
            return field
                .relation
                .as_ref()
                .filter(|relation| relation.relation_type == "MANY_TO_ONE")
                .map(|_| EQUALITY_OPERATORS.to_vec())
                .unwrap_or_default();
        }
        match field.field_type.as_str() {
            "TEXT" | "VARCHAR" | "FULL_NAME" | "EMAILS" | "LINKS" | "PHONES" | "ADDRESS" => {
                TEXT_OPERATORS.to_vec()
            }
            "SELECT" | "UUID" | "ACTOR" => EQUALITY_OPERATORS.to_vec(),
            "BOOLEAN" => BOOLEAN_OPERATORS.to_vec(),
            "NUMBER" | "NUMERIC" | "POSITION" | "CURRENCY" | "DATE" | "DATE_TIME" => {
                COMPARISON_OPERATORS.to_vec()
            }
            _ => Vec::new(),
        }
    }

    pub fn needs_value(self) -> bool {
        !matches!(self, Self::IsEmpty | Self::IsNotEmpty)
    }
}

pub fn build_record_filter(object: &ObjectMetadata, rules: &[FilterRule]) -> Option<Value> {
    let filters = rules
        .iter()
        .filter_map(|rule| build_rule(object, rule))
        .collect();
    combine_filters(filters)
}

pub fn combine_filters(filters: Vec<Value>) -> Option<Value> {
    match filters.len() {
        0 => None,
        1 => filters.into_iter().next(),
        _ => Some(json!({"and": filters})),
    }
}

fn build_rule(object: &ObjectMetadata, rule: &FilterRule) -> Option<Value> {
    let (field, sub_field) = resolve_field(object, &rule.field)?;
    if !FilterOperator::allowed_for(field).contains(&rule.operator) {
        return None;
    }
    let predicate = build_predicate(field, rule)?;
    if field.field_type == "RELATION" {
        return Some(json!({ format!("{}Id", field.name): predicate }));
    }
    match (field.field_type.as_str(), sub_field) {
        ("FULL_NAME", None) => Some(json!({
            (field.name.as_str()): {
                "firstName": predicate.clone(),
                "lastName": predicate
            }
        })),
        (_, Some(sub_field)) => Some(json!({
            (field.name.as_str()): { (sub_field): predicate }
        })),
        _ => Some(json!({ (field.name.as_str()): predicate })),
    }
}

fn resolve_field<'a>(
    object: &'a ObjectMetadata,
    requested: &'a str,
) -> Option<(&'a FieldMetadata, Option<&'a str>)> {
    let (name, requested_sub_field) = requested
        .split_once('.')
        .map_or((requested, None), |(name, sub_field)| {
            (name, Some(sub_field))
        });
    let field = object.fields_list.iter().find(|field| field.name == name)?;
    if field.field_type == "ADDRESS" {
        let sub_field = match requested_sub_field {
            Some(requested) => {
                if !ADDRESS_FILTER_FIELDS.contains(&requested) {
                    return None;
                }
                requested
            }
            None => "addressCity",
        };
        return Some((field, Some(sub_field)));
    }
    let sub_field = match (field.field_type.as_str(), requested_sub_field) {
        ("FULL_NAME", None) => None::<&str>,
        ("FULL_NAME", Some("firstName" | "lastName")) => requested_sub_field,
        ("EMAILS", None) => Some("primaryEmail"),
        ("LINKS", None) => Some("primaryLinkUrl"),
        ("PHONES", None) => Some("primaryPhoneNumber"),
        ("CURRENCY", None) => Some("amountMicros"),
        ("ACTOR", None) => Some("workspaceMemberId"),
        (_, None) => None,
        _ => return None,
    };
    Some((field, sub_field))
}

fn build_predicate(field: &FieldMetadata, rule: &FilterRule) -> Option<Value> {
    match rule.operator {
        FilterOperator::IsEmpty => return Some(json!({"is": "NULL"})),
        FilterOperator::IsNotEmpty => return Some(json!({"is": "NOT_NULL"})),
        _ => {}
    }
    if rule.value.trim().is_empty() {
        return None;
    }
    let value = match field.field_type.as_str() {
        "BOOLEAN" => match rule.value.trim() {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            _ => return None,
        },
        "NUMBER" | "NUMERIC" | "POSITION" | "CURRENCY" => {
            serde_json::from_str::<Value>(&rule.value)
                .ok()
                .filter(Value::is_number)?
        }
        "DATE" if !is_iso_date(&rule.value) => return None,
        "DATE_TIME" if !is_iso_date_time(&rule.value) => return None,
        _ => Value::String(rule.value.clone()),
    };
    let (operator, value) = match rule.operator {
        FilterOperator::Contains => ("ilike", Value::String(format!("%{}%", rule.value))),
        FilterOperator::StartsWith => ("ilike", Value::String(format!("{}%", rule.value))),
        FilterOperator::EndsWith => ("ilike", Value::String(format!("%{}", rule.value))),
        _ => (rule.operator.as_str(), value),
    };
    Some(json!({ operator: value }))
}

fn is_iso_date(value: &str) -> bool {
    if value.len() != 10
        || !value.is_ascii()
        || value.as_bytes()[4] != b'-'
        || value.as_bytes()[7] != b'-'
    {
        return false;
    }
    let bytes = value.as_bytes();
    if !bytes
        .iter()
        .enumerate()
        .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
    {
        return false;
    }
    let (Some(month), Some(day)) = (
        value.get(5..7).and_then(|part| part.parse::<u32>().ok()),
        value.get(8..10).and_then(|part| part.parse::<u32>().ok()),
    ) else {
        return false;
    };
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28,
        _ => return false,
    };
    day >= 1 && day <= days
}

fn is_iso_date_time(value: &str) -> bool {
    let Some((date, time)) = value.split_once('T') else {
        return false;
    };
    if !is_iso_date(date) || time.len() < 8 || !time.is_ascii() {
        return false;
    }
    let bytes = time.as_bytes();
    if bytes[2] != b':'
        || bytes[5] != b':'
        || !time[..8]
            .bytes()
            .enumerate()
            .all(|(index, byte)| index == 2 || index == 5 || byte.is_ascii_digit())
    {
        return false;
    }
    let (Some(hour), Some(minute), Some(second)) = (
        time.get(0..2).and_then(|part| part.parse::<u32>().ok()),
        time.get(3..5).and_then(|part| part.parse::<u32>().ok()),
        time.get(6..8).and_then(|part| part.parse::<u32>().ok()),
    ) else {
        return false;
    };
    if hour > 23 || minute > 59 || second > 59 {
        return false;
    }
    let mut suffix = &time[8..];
    if let Some(fraction) = suffix.strip_prefix('.') {
        let digits = fraction.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return false;
        }
        suffix = &fraction[digits..];
    }
    match suffix {
        "" | "Z" => true,
        _ => {
            let bytes = suffix.as_bytes();
            if bytes.len() != 6 || !matches!(bytes[0], b'+' | b'-') {
                return false;
            }
            let offset = suffix[1..].replace(':', "");
            if offset.len() != 4 || !offset.bytes().all(|byte| byte.is_ascii_digit()) {
                return false;
            }
            let hour = offset.get(0..2).and_then(|part| part.parse::<u16>().ok());
            let minute = offset.get(2..4).and_then(|part| part.parse::<u16>().ok());
            matches!((hour, minute), (Some(hour), Some(minute)) if hour <= 23 && minute <= 59)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use front_core::projection::RelationMetadata;
    use FilterOperator::*;

    fn field(name: &str, field_type: &str) -> FieldMetadata {
        FieldMetadata {
            name: name.to_string(),
            label: name.to_string(),
            field_type: field_type.to_string(),
            ..Default::default()
        }
    }

    fn relation(name: &str, relation_type: &str) -> FieldMetadata {
        FieldMetadata {
            relation: Some(RelationMetadata {
                relation_type: relation_type.to_string(),
                target_object_metadata: Box::new(ObjectMetadata::default()),
            }),
            ..field(name, "RELATION")
        }
    }

    fn object(fields: Vec<FieldMetadata>) -> ObjectMetadata {
        ObjectMetadata {
            fields_list: fields,
            ..Default::default()
        }
    }

    fn rule(field: &str, operator: FilterOperator, value: &str) -> FilterRule {
        FilterRule {
            field: field.to_string(),
            operator,
            value: value.to_string(),
        }
    }

    fn assert_rule(object: &ObjectMetadata, rule: FilterRule, expected: &str) {
        assert_eq!(
            build_record_filter(object, &[rule]),
            Some(serde_json::from_str(expected).unwrap())
        );
    }

    #[test]
    fn operators_round_trip_and_only_empty_operators_need_no_value() {
        let operators = [
            (Eq, "eq"),
            (NotEq, "neq"),
            (Contains, "contains"),
            (StartsWith, "startsWith"),
            (EndsWith, "endsWith"),
            (GreaterThan, "gt"),
            (GreaterThanOrEqual, "gte"),
            (LessThan, "lt"),
            (LessThanOrEqual, "lte"),
            (IsEmpty, "isEmpty"),
            (IsNotEmpty, "isNotEmpty"),
        ];
        for (operator, text) in operators {
            assert_eq!(operator.as_str(), text);
            assert_eq!(FilterOperator::parse(text), Some(operator));
            assert_eq!(
                operator.needs_value(),
                !matches!(operator, IsEmpty | IsNotEmpty)
            );
        }
        assert_eq!(FilterOperator::parse("regex"), None);
    }

    #[test]
    fn operator_allowlists_follow_metadata_types() {
        assert!(FilterOperator::allowed_for(&field("name", "TEXT")).contains(&Contains));
        assert!(!FilterOperator::allowed_for(&field("name", "TEXT")).contains(&GreaterThan));
        assert!(FilterOperator::allowed_for(&field("age", "NUMBER")).contains(&GreaterThanOrEqual));
        assert!(!FilterOperator::allowed_for(&field("age", "NUMBER")).contains(&Contains));
        assert_eq!(
            FilterOperator::allowed_for(&field("active", "BOOLEAN")),
            BOOLEAN_OPERATORS
        );
        assert_eq!(
            FilterOperator::allowed_for(&field("stage", "SELECT")),
            EQUALITY_OPERATORS
        );
        assert!(FilterOperator::allowed_for(&relation("company", "MANY_TO_ONE")).contains(&Eq));
        assert!(FilterOperator::allowed_for(&relation("pets", "ONE_TO_MANY")).is_empty());
        assert!(FilterOperator::allowed_for(&field("payload", "RAW_JSON")).is_empty());
    }

    #[test]
    fn scalar_and_composite_text_filters_use_the_expected_shapes() {
        let object = object(vec![
            field("name", "TEXT"),
            field("title", "VARCHAR"),
            field("fullName", "FULL_NAME"),
            field("emails", "EMAILS"),
            field("links", "LINKS"),
            field("phones", "PHONES"),
        ]);
        let cases = [
            ("name", Eq, "Ada", r#"{"name":{"eq":"Ada"}}"#),
            ("title", NotEq, "Owner", r#"{"title":{"neq":"Owner"}}"#),
            ("name", Contains, "Ada", r#"{"name":{"ilike":"%Ada%"}}"#),
            ("name", StartsWith, "Ada", r#"{"name":{"ilike":"Ada%"}}"#),
            (
                "name",
                EndsWith,
                "Lovelace",
                r#"{"name":{"ilike":"%Lovelace"}}"#,
            ),
            (
                "fullName",
                Eq,
                "Ada",
                r#"{"fullName":{"firstName":{"eq":"Ada"},"lastName":{"eq":"Ada"}}}"#,
            ),
            (
                "fullName.lastName",
                StartsWith,
                "Love",
                r#"{"fullName":{"lastName":{"ilike":"Love%"}}}"#,
            ),
            (
                "emails",
                Contains,
                "@example",
                r#"{"emails":{"primaryEmail":{"ilike":"%@example%"}}}"#,
            ),
            (
                "links",
                Eq,
                "https://example.com",
                r#"{"links":{"primaryLinkUrl":{"eq":"https://example.com"}}}"#,
            ),
            (
                "phones",
                EndsWith,
                "42",
                r#"{"phones":{"primaryPhoneNumber":{"ilike":"%42"}}}"#,
            ),
        ];
        for (field, operator, value, expected) in cases {
            assert_rule(&object, rule(field, operator, value), expected);
        }
        assert_eq!(
            build_record_filter(&object, &[rule("fullName.middleName", Eq, "X")]),
            None
        );
        assert_eq!(
            build_record_filter(&object, &[rule("emails.additionalEmails", Eq, "x@y")]),
            None
        );
    }

    #[test]
    fn address_filters_default_to_city_and_accept_only_ui_choices() {
        let object = object(vec![field("address", "ADDRESS")]);
        let cases = [
            ("address", "addressCity"),
            ("address.addressCity", "addressCity"),
            ("address.addressStreet1", "addressStreet1"),
            ("address.addressCountry", "addressCountry"),
        ];
        for (field, leaf) in cases {
            let expected = format!(r#"{{"address":{{"{leaf}":{{"ilike":"%New%"}}}}}}"#);
            assert_rule(&object, rule(field, Contains, "New"), &expected);
        }
        assert_eq!(
            build_record_filter(&object, &[rule("address.addressState", Eq, "NY")]),
            None
        );
    }

    #[test]
    fn many_to_one_relations_filter_the_join_column() {
        let object = object(vec![
            relation("company", "MANY_TO_ONE"),
            relation("pets", "ONE_TO_MANY"),
        ]);
        assert_rule(
            &object,
            rule("company", Eq, "company-1"),
            r#"{"companyId":{"eq":"company-1"}}"#,
        );
        assert_eq!(
            build_record_filter(&object, &[rule("company", Contains, "company")]),
            None
        );
        assert_eq!(
            build_record_filter(&object, &[rule("pets", Eq, "pet-1")]),
            None
        );
    }

    #[test]
    fn booleans_numbers_selects_and_dates_parse_without_changing_date_strings() {
        let object = object(vec![
            field("active", "BOOLEAN"),
            field("score", "NUMBER"),
            field("stage", "SELECT"),
            field("day", "DATE"),
            field("createdAt", "DATE_TIME"),
            field("amount", "CURRENCY"),
        ]);
        let cases = [
            ("active", Eq, "true", r#"{"active":{"eq":true}}"#),
            ("active", Eq, "false", r#"{"active":{"eq":false}}"#),
            ("score", GreaterThan, "12.5", r#"{"score":{"gt":12.5}}"#),
            (
                "score",
                LessThanOrEqual,
                "1e2",
                r#"{"score":{"lte":100.0}}"#,
            ),
            ("stage", NotEq, "LOST", r#"{"stage":{"neq":"LOST"}}"#),
            (
                "day",
                GreaterThanOrEqual,
                "2026-11-29",
                r#"{"day":{"gte":"2026-11-29"}}"#,
            ),
            (
                "createdAt",
                LessThan,
                "2026-11-29T12:30:45.123Z",
                r#"{"createdAt":{"lt":"2026-11-29T12:30:45.123Z"}}"#,
            ),
            (
                "createdAt",
                Eq,
                "2026-11-29T12:30:45+07:00",
                r#"{"createdAt":{"eq":"2026-11-29T12:30:45+07:00"}}"#,
            ),
            (
                "amount",
                GreaterThanOrEqual,
                "100",
                r#"{"amount":{"amountMicros":{"gte":100}}}"#,
            ),
        ];
        for (field, operator, value, expected) in cases {
            assert_rule(&object, rule(field, operator, value), expected);
        }
        for (field, operator, value) in [
            ("active", Eq, "yes"),
            ("active", NotEq, "true"),
            ("active", GreaterThan, "1"),
            ("score", Eq, "NaN"),
            ("score", Eq, "12px"),
            ("stage", Contains, "NEW"),
            ("day", Eq, "2026-02-30"),
            ("createdAt", Eq, "tomorrow"),
        ] {
            assert_eq!(
                build_record_filter(&object, &[rule(field, operator, value)]),
                None
            );
        }
    }

    #[test]
    fn empty_operators_ignore_values_and_emit_is_predicates() {
        let object = object(vec![field("name", "TEXT"), field("emails", "EMAILS")]);
        assert_rule(
            &object,
            rule("name", IsEmpty, "ignored"),
            r#"{"name":{"is":"NULL"}}"#,
        );
        assert_rule(
            &object,
            rule("emails", IsNotEmpty, ""),
            r#"{"emails":{"primaryEmail":{"is":"NOT_NULL"}}}"#,
        );
        assert_eq!(
            build_record_filter(&object, &[rule("name", Eq, "   ")]),
            None
        );
    }

    #[test]
    fn invalid_rules_are_omitted_and_valid_rules_are_combined_with_and() {
        let object = object(vec![field("name", "TEXT"), field("age", "NUMBER")]);
        let rules = vec![
            rule("missing", Eq, "x"),
            rule("age", Eq, "not-a-number"),
            rule("name", Eq, "Ada"),
            rule("age", GreaterThan, "30"),
        ];
        let expected = r#"{"and":[{"name":{"eq":"Ada"}},{"age":{"gt":30}}]}"#;
        assert_eq!(
            build_record_filter(&object, &rules),
            Some(serde_json::from_str(expected).unwrap())
        );
        assert_eq!(build_record_filter(&object, &rules[..2]), None);
        assert_eq!(build_record_filter(&object, &[]), None);
    }

    #[test]
    fn filter_combination_handles_zero_one_and_many_filters() {
        assert_eq!(combine_filters(Vec::new()), None);
        let single = json!({"name": {"eq": "Ada"}});
        assert_eq!(combine_filters(vec![single.clone()]), Some(single));
        let expected = r#"{"and":[{"a":{"eq":1}},{"b":{"eq":2}}]}"#;
        let filters = vec![json!({"a": {"eq": 1}}), json!({"b": {"eq": 2}})];
        assert_eq!(
            combine_filters(filters),
            Some(serde_json::from_str(expected).unwrap())
        );
    }
}
