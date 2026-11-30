use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;

use serde_json::Value;

use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::RelationType;

use super::expression::fields::ValidationRuleBindings;
use super::expression::fields::ValidationRuleFieldDescriptor;
use super::expression::evaluator::compile_validation_rule_expression;
use super::expression::evaluator::EvaluationResult;
use super::expression::evaluator::ValidationRuleEvaluator;
use super::trigger::parse_event_name;
use super::trigger::DatabaseEventAction;

pub const CONDITION_FIELD_NOT_READABLE_MESSAGE: &str =
    "The condition reads a field this trigger cannot see";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseEventConditionRelation {
    pub field_name: String,
    pub join_column_name: String,
    pub target_field_names: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ConditionReads {
    pub event_field_names: Vec<String>,
    pub previous_field_names: Vec<String>,
    pub relations: Vec<DatabaseEventConditionRelation>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FindDatabaseEventRelatedRecordsResult {
    RelatedRecords(Vec<Value>),
    Error { error_message: String },
}

pub type RelatedRecordsFuture<'a> =
    Pin<Box<dyn Future<Output = FindDatabaseEventRelatedRecordsResult> + Send + 'a>>;

pub trait FindDatabaseEventRelatedRecords: Send + Sync {
    fn find_related_records<'a>(
        &'a self,
        relation_field_name: &'a str,
        record_ids: &'a [String],
        field_names: &'a [String],
    ) -> RelatedRecordsFuture<'a>;
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct DatabaseEventTriggerMatch {
    pub events: Vec<Value>,
    pub condition_error_message: Option<String>,
}

pub fn compute_relation_join_column_name(field_name: &str) -> String {
    format!("{field_name}Id")
}

pub fn to_condition_reads(
    bound_paths: &[String],
    fields: &[ValidationRuleFieldDescriptor],
) -> ConditionReads {
    let root_paths = bound_paths
        .iter()
        .filter(|path| !path.contains('.'))
        .cloned()
        .collect::<Vec<_>>();

    let relations = fields
        .iter()
        .filter(|field| {
            field.field_type == FieldMetadataType::Relation
                && field.relation_type == Some(RelationType::ManyToOne)
                && root_paths.contains(&field.name)
        })
        .map(|field| DatabaseEventConditionRelation {
            field_name: field.name.clone(),
            join_column_name: compute_relation_join_column_name(field.name.as_str()),
            target_field_names: bound_paths
                .iter()
                .filter(|path| path.starts_with(&format!("{}.", field.name)))
                .map(|path| path[field.name.len() + 1..].to_string())
                .collect(),
        })
        .collect::<Vec<_>>();

    let relation_field_names = relations
        .iter()
        .map(|relation| relation.field_name.clone())
        .collect::<Vec<_>>();

    let event_field_names = root_paths
        .iter()
        .filter(|path| !relation_field_names.contains(path))
        .cloned()
        .chain(
            relations
                .iter()
                .map(|relation| relation.join_column_name.clone()),
        )
        .collect::<Vec<_>>();

    let previous_field_names = bound_paths
        .iter()
        .filter_map(|path| {
            super::expression::fields::get_validation_rule_previous_value_field_path(path)
        })
        .collect::<Vec<_>>();

    ConditionReads {
        event_field_names,
        previous_field_names,
        relations,
    }
}

fn has_condition_fields(
    condition_reads: &ConditionReads,
    record: &Value,
    previous_record: Option<&Value>,
) -> bool {
    let Some(record) = record.as_object() else {
        return false;
    };

    if !condition_reads
        .event_field_names
        .iter()
        .all(|field_name| record.contains_key(field_name))
    {
        return false;
    }

    match previous_record {
        None => true,
        Some(previous_record) => {
            let Some(previous_record) = previous_record.as_object() else {
                return false;
            };
            condition_reads
                .previous_field_names
                .iter()
                .all(|field_name| previous_record.contains_key(field_name))
        }
    }
}

pub fn get_validation_rule_records_from_database_event(
    event: &Value,
    action: DatabaseEventAction,
) -> (Value, Option<Value>) {
    let properties = event.get("properties").cloned().unwrap_or(Value::Null);
    let before = properties.get("before").cloned();
    let after = properties.get("after").cloned();

    if action.reads_the_record_before_the_write() {
        return (before.unwrap_or_else(|| Value::Object(Default::default())), None);
    }

    let previous_record = if action.carries_a_previous_record() {
        before
    } else {
        None
    };

    (
        after.unwrap_or_else(|| Value::Object(Default::default())),
        previous_record,
    )
}

pub fn filter_events_by_updated_fields(
    events: &[Value],
    event_name: &str,
    watched_fields: Option<&[String]>,
) -> Vec<Value> {
    let Ok(parsed) = parse_event_name(event_name) else {
        return events.to_vec();
    };

    if !matches!(
        parsed.action,
        DatabaseEventAction::Updated | DatabaseEventAction::Upserted
    ) {
        return events.to_vec();
    }

    let Some(watched_fields) = watched_fields else {
        return events.to_vec();
    };

    if watched_fields.is_empty() {
        return events.to_vec();
    }

    events
        .iter()
        .filter(|event| {
            let updated_fields = event
                .get("properties")
                .and_then(|properties| properties.get("updatedFields"))
                .and_then(Value::as_array);

            let Some(updated_fields) = updated_fields else {
                return false;
            };

            if updated_fields.is_empty() {
                return false;
            }

            updated_fields.iter().any(|field_name| {
                field_name
                    .as_str()
                    .is_some_and(|name| watched_fields.iter().any(|watched| watched == name))
            })
        })
        .cloned()
        .collect()
}

fn collect_field_names(
    fields: &[ValidationRuleFieldDescriptor],
    names: &mut BTreeMap<String, String>,
) {
    for field in fields {
        names.insert(
            field.universal_identifier.clone(),
            field.name.clone(),
        );

        if let Some(targets) = field.relation_target_fields.as_ref() {
            collect_field_names(targets, names);
        }
    }
}

pub fn rename_validation_rule_expression_to_current_field_names(
    expression: &str,
    bindings: &ValidationRuleBindings,
    fields: &[ValidationRuleFieldDescriptor],
) -> String {
    let mut field_names = BTreeMap::new();
    collect_field_names(fields, &mut field_names);

    super::expression::tokenizer::tokenize_expression(expression)
        .into_iter()
        .map(|token| {
            if token.token_type != super::expression::tokenizer::TokenType::Path {
                return token.text;
            }

            let segments = token.text.split('.').collect::<Vec<_>>();
            let renamed = segments
                .iter()
                .enumerate()
                .map(|(index, segment)| {
                    let bound_path = segments[..=index].join(".");
                    match bindings.get(&bound_path) {
                        Some(universal_identifier) => field_names
                            .get(universal_identifier)
                            .cloned()
                            .unwrap_or_else(|| (*segment).to_string()),
                        None => (*segment).to_string(),
                    }
                })
                .collect::<Vec<_>>()
                .join(".");

            renamed
        })
        .collect::<Vec<_>>()
        .join("")
}

fn read_record_id(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(|id| id.to_string())
}

fn to_related_records_by_id(related_records: &[Value]) -> BTreeMap<String, Value> {
    related_records
        .iter()
        .filter_map(|record| {
            let id = read_record_id(record.get("id"))?;
            Some((id, record.clone()))
        })
        .collect()
}

pub async fn load_database_event_condition_related_records(
    relations: &[DatabaseEventConditionRelation],
    records: &[Value],
    find_related_records: Option<&dyn FindDatabaseEventRelatedRecords>,
) -> Result<BTreeMap<String, BTreeMap<String, Value>>, String> {
    let mut related_records_by_relation: BTreeMap<String, BTreeMap<String, Value>> =
        BTreeMap::new();

    for relation in relations {
        let field_names = relation
            .target_field_names
            .iter()
            .filter(|name| name.as_str() != "id")
            .cloned()
            .collect::<Vec<_>>();

        if field_names.is_empty() {
            continue;
        }

        let Some(find_related_records) = find_related_records else {
            return Err(format!(
                "This trigger cannot read the fields of \"{}\"",
                relation.field_name
            ));
        };

        let record_ids = records
            .iter()
            .filter_map(|record| read_record_id(record.get(relation.join_column_name.as_str())))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();

        if record_ids.is_empty() {
            related_records_by_relation.insert(relation.field_name.clone(), BTreeMap::new());
            continue;
        }

        let result = find_related_records
            .find_related_records(
                relation.field_name.as_str(),
                record_ids.as_slice(),
                field_names.as_slice(),
            )
            .await;

        match result {
            FindDatabaseEventRelatedRecordsResult::RelatedRecords(related_records) => {
                related_records_by_relation.insert(
                    relation.field_name.clone(),
                    to_related_records_by_id(related_records.as_slice()),
                );
            }
            FindDatabaseEventRelatedRecordsResult::Error { error_message } => {
                return Err(error_message);
            }
        }
    }

    Ok(related_records_by_relation)
}

pub fn to_api_shaped_database_event_record(
    record: &Value,
    relations: &[DatabaseEventConditionRelation],
    related_records_by_relation: &BTreeMap<String, BTreeMap<String, Value>>,
) -> Value {
    let Some(record) = record.as_object() else {
        return record.clone();
    };

    let mut api_shaped = record.clone();

    for relation in relations {
        let related_record_id = read_record_id(record.get(relation.join_column_name.as_str()));
        let loaded_related_records = related_records_by_relation.get(&relation.field_name);

        let Some(related_record_id) = related_record_id else {
            api_shaped.insert(relation.field_name.clone(), Value::Null);
            continue;
        };

        let shaped = match loaded_related_records {
            Some(loaded) => loaded.get(&related_record_id).cloned().unwrap_or(Value::Null),
            None => {
                let mut id_only = serde_json::Map::new();
                id_only.insert(String::from("id"), Value::String(related_record_id));
                Value::Object(id_only)
            }
        };

        api_shaped.insert(relation.field_name.clone(), shaped);
    }

    Value::Object(api_shaped)
}

pub async fn filter_events_matching_database_event_trigger(
    events: Vec<Value>,
    event_name: &str,
    watched_fields: Option<&[String]>,
    stored_condition: Option<&str>,
    condition_bindings: Option<&ValidationRuleBindings>,
    fields: &[ValidationRuleFieldDescriptor],
    find_related_records: Option<&dyn FindDatabaseEventRelatedRecords>,
) -> DatabaseEventTriggerMatch {
    let events_with_watched_fields =
        filter_events_by_updated_fields(events.as_slice(), event_name, watched_fields);

    let Some(stored_condition) = stored_condition.filter(|value| !value.trim().is_empty()) else {
        return DatabaseEventTriggerMatch {
            events: events_with_watched_fields,
            condition_error_message: None,
        };
    };

    let condition = match condition_bindings {
        Some(bindings) => rename_validation_rule_expression_to_current_field_names(
            stored_condition,
            bindings,
            fields,
        ),
        None => stored_condition.to_string(),
    };

    let compilation = compile_validation_rule_expression(condition.as_str(), fields);

    let compiled = match compilation {
        super::expression::evaluator::CompilationResult::Valid(compiled) => compiled,
        super::expression::evaluator::CompilationResult::Invalid {
            error_message,
            ..
        } => {
            return DatabaseEventTriggerMatch {
                events: Vec::new(),
                condition_error_message: Some(error_message),
            }
        }
    };

    let Ok(parsed) = parse_event_name(event_name) else {
        return DatabaseEventTriggerMatch {
            events: Vec::new(),
            condition_error_message: Some(String::from("Invalid event name")),
        };
    };

    let condition_reads = to_condition_reads(
        &compiled.bindings().keys().cloned().collect::<Vec<_>>(),
        fields,
    );

    let mut condition_error_message: Option<String> = None;
    let mut readable_events = Vec::new();

    for event in events_with_watched_fields.iter() {
        let (record, previous_record) =
            get_validation_rule_records_from_database_event(event, parsed.action);

        if !has_condition_fields(&condition_reads, &record, previous_record.as_ref()) {
            condition_error_message = Some(String::from(CONDITION_FIELD_NOT_READABLE_MESSAGE));
            continue;
        }

        readable_events.push((event.clone(), record, previous_record));
    }

    let related_records_by_relation =
        match load_database_event_condition_related_records(
            &condition_reads.relations,
            &readable_events
                .iter()
                .map(|(_, record, _)| record.clone())
                .collect::<Vec<_>>(),
            find_related_records,
        )
        .await
        {
            Ok(related_records) => related_records,
            Err(error_message) => {
                return DatabaseEventTriggerMatch {
                    events: Vec::new(),
                    condition_error_message: Some(error_message),
                }
            }
        };

    let evaluator = match ValidationRuleEvaluator::new(condition.as_str(), fields) {
        Ok(evaluator) => evaluator,
        Err(error) => {
            return DatabaseEventTriggerMatch {
                events: Vec::new(),
                condition_error_message: Some(error.message),
            }
        }
    };

    let now = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let mut matching_events = Vec::new();

    for (event, record, previous_record) in readable_events {
        let shaped = to_api_shaped_database_event_record(
            &record,
            &condition_reads.relations,
            &related_records_by_relation,
        );

        match evaluator.evaluate(&shaped, previous_record.as_ref(), now.as_str()) {
            EvaluationResult::Passed => matching_events.push(event),
            EvaluationResult::Failed => {}
            EvaluationResult::Errored { error_message, .. } => {
                condition_error_message = Some(error_message);
            }
        }
    }

    DatabaseEventTriggerMatch {
        events: matching_events,
        condition_error_message,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn relation_field(name: &str, targets: Vec<ValidationRuleFieldDescriptor>) -> ValidationRuleFieldDescriptor {
        ValidationRuleFieldDescriptor {
            name: name.to_string(),
            field_type: FieldMetadataType::Relation,
            universal_identifier: format!("uid-{name}"),
            relation_type: Some(RelationType::ManyToOne),
            relation_target_fields: Some(targets),
        }
    }

    fn scalar(name: &str, field_type: FieldMetadataType) -> ValidationRuleFieldDescriptor {
        ValidationRuleFieldDescriptor {
            name: name.to_string(),
            field_type,
            universal_identifier: format!("uid-{name}"),
            relation_type: None,
            relation_target_fields: None,
        }
    }

    fn fields() -> Vec<ValidationRuleFieldDescriptor> {
        vec![
            scalar("stage", FieldMetadataType::Select),
            relation_field(
                "company",
                vec![scalar("employees", FieldMetadataType::Number)],
            ),
        ]
    }

    fn event(after: Value, before: Option<Value>) -> Value {
        let mut properties = serde_json::Map::new();
        properties.insert(String::from("after"), after);
        if let Some(before) = before {
            properties.insert(String::from("before"), before);
        }

        json!({
            "eventId": "event-1",
            "recordId": "record-1",
            "properties": Value::Object(properties),
        })
    }

    #[tokio::test]
    async fn an_update_trigger_only_sees_the_events_that_changed_a_watched_field() {
        let events = vec![
            event(json!({"stage": "NEW"}), Some(json!({"stage": "OLD"}))),
            event(json!({"stage": "NEW"}), Some(json!({"stage": "NEW"}))),
        ];
        let mut first = events[0].clone();
        first["properties"]["updatedFields"] = json!(["stage"]);
        let mut second = events[1].clone();
        second["properties"]["updatedFields"] = json!([]);

        let filtered = filter_events_by_updated_fields(
            &[first.clone(), second.clone()],
            "opportunity.updated",
            Some(&[String::from("stage")]),
        );

        assert_eq!(filtered, vec![first]);
    }

    #[tokio::test]
    async fn a_created_trigger_keeps_every_event() {
        let events = vec![event(json!({"stage": "NEW"}), None)];
        let filtered = filter_events_by_updated_fields(
            events.as_slice(),
            "opportunity.created",
            Some(&[String::from("stage")]),
        );
        assert_eq!(filtered, events);
    }

    #[tokio::test]
    async fn a_condition_on_a_relation_matches_the_loaded_record() {
        struct Loader;

        impl FindDatabaseEventRelatedRecords for Loader {
            fn find_related_records<'a>(
                &'a self,
                _relation_field_name: &'a str,
                record_ids: &'a [String],
                _field_names: &'a [String],
            ) -> RelatedRecordsFuture<'a> {
                let records = record_ids
                    .iter()
                    .map(|id| json!({"id": id, "employees": 500}))
                    .collect::<Vec<_>>();
                Box::pin(async move { FindDatabaseEventRelatedRecordsResult::RelatedRecords(records) })
            }
        }

        let events = vec![
            event(
                json!({"stage": "NEW", "companyId": "company-1"}),
                None,
            ),
            event(json!({"stage": "NEW"}), None),
        ];

        let matched = filter_events_matching_database_event_trigger(
            events.clone(),
            "opportunity.created",
            None,
            Some("company.employees > 100"),
            None,
            &fields(),
            Some(&Loader),
        )
        .await;

        assert_eq!(matched.events, vec![events[0].clone()]);
    }

    #[tokio::test]
    async fn a_condition_reading_a_missing_field_matches_nothing() {
        struct Loader;

        impl FindDatabaseEventRelatedRecords for Loader {
            fn find_related_records<'a>(
                &'a self,
                _relation_field_name: &'a str,
                _record_ids: &'a [String],
                _field_names: &'a [String],
            ) -> RelatedRecordsFuture<'a> {
                Box::pin(async { FindDatabaseEventRelatedRecordsResult::RelatedRecords(Vec::new()) })
            }
        }

        let events = vec![event(json!({"stage": "NEW"}), None)];

        let matched = filter_events_matching_database_event_trigger(
            events.clone(),
            "opportunity.created",
            None,
            Some("company.employees > 100"),
            None,
            &fields(),
            Some(&Loader),
        )
        .await;

        assert!(matched.events.is_empty());
        assert_eq!(
            matched.condition_error_message,
            Some(String::from(CONDITION_FIELD_NOT_READABLE_MESSAGE))
        );
    }

    #[tokio::test]
    async fn a_condition_on_a_relation_without_a_loader_matches_nothing() {
        let events = vec![event(
            json!({"stage": "NEW", "companyId": "company-1"}),
            None,
        )];

        let matched = filter_events_matching_database_event_trigger(
            events.clone(),
            "opportunity.created",
            None,
            Some("company.employees > 100"),
            None,
            &fields(),
            None,
        )
        .await;

        assert!(matched.events.is_empty());
        assert_eq!(
            matched.condition_error_message,
            Some(String::from(
                "This trigger cannot read the fields of \"company\""
            ))
        );
    }

    #[tokio::test]
    async fn a_condition_that_cannot_compile_matches_nothing() {
        let events = vec![event(json!({"stage": "NEW"}), None)];

        let matched = filter_events_matching_database_event_trigger(
            events.clone(),
            "opportunity.created",
            None,
            Some("nope > 1"),
            None,
            &fields(),
            None,
        )
        .await;

        assert!(matched.events.is_empty());
        assert_eq!(
            matched.condition_error_message,
            Some(String::from("Unknown field \"nope\""))
        );
    }

    #[tokio::test]
    async fn a_deleted_event_is_read_as_it_was_before_the_deletion() {
        let (record, previous) = get_validation_rule_records_from_database_event(
            &event(json!({"stage": null}), Some(json!({"stage": "NEW"}))),
            DatabaseEventAction::Deleted,
        );

        assert_eq!(record["stage"], json!("NEW"));
        assert_eq!(previous, None);
    }

    #[tokio::test]
    async fn an_updated_event_carries_its_previous_record() {
        let (record, previous) = get_validation_rule_records_from_database_event(
            &event(json!({"stage": "NEW"}), Some(json!({"stage": "OLD"}))),
            DatabaseEventAction::Updated,
        );

        assert_eq!(record["stage"], json!("NEW"));
        assert_eq!(previous.unwrap()["stage"], json!("OLD"));
    }

    #[test]
    fn the_condition_reads_name_the_join_columns_of_the_relations() {
        let reads = to_condition_reads(
            &[
                String::from("stage"),
                String::from("company"),
                String::from("company.employees"),
            ],
            &fields(),
        );

        assert_eq!(
            reads.event_field_names,
            vec![String::from("stage"), String::from("companyId")]
        );
        assert_eq!(reads.relations.len(), 1);
        assert_eq!(reads.relations[0].join_column_name, "companyId");
        assert_eq!(
            reads.relations[0].target_field_names,
            vec![String::from("employees")]
        );
    }
}
