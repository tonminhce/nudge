use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DatabaseEventAction {
    Created,
    Updated,
    Deleted,
    Destroyed,
    Restored,
    Upserted,
}

impl DatabaseEventAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Updated => "updated",
            Self::Deleted => "deleted",
            Self::Destroyed => "destroyed",
            Self::Restored => "restored",
            Self::Upserted => "upserted",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "created" => Self::Created,
            "updated" => Self::Updated,
            "deleted" => Self::Deleted,
            "destroyed" => Self::Destroyed,
            "restored" => Self::Restored,
            "upserted" => Self::Upserted,
            _ => return None,
        })
    }

    pub fn reads_the_record_before_the_write(self) -> bool {
        matches!(self, Self::Deleted | Self::Destroyed)
    }

    pub fn carries_a_previous_record(self) -> bool {
        matches!(self, Self::Updated | Self::Upserted | Self::Restored)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedEventName {
    pub object_singular_name: String,
    pub action: DatabaseEventAction,
}

pub fn parse_event_name(event_name: &str) -> Result<ParsedEventName, String> {
    let mut segments = event_name.split('.');
    let object_singular_name = segments.next().unwrap_or_default();
    let action = segments.next().unwrap_or_default();

    let Some(action) = DatabaseEventAction::parse(action) else {
        return Err(String::from("Invalid event name"));
    };

    if object_singular_name.is_empty() {
        return Err(String::from("Invalid event name"));
    }

    Ok(ParsedEventName {
        object_singular_name: object_singular_name.to_string(),
        action,
    })
}

pub fn compute_trigger_event_names_matching_event(event_name: &str) -> Result<Vec<String>, String> {
    let parsed = parse_event_name(event_name)?;
    let object = parsed.object_singular_name;
    let action = parsed.action.as_str();

    Ok(vec![
        format!("{object}.{action}"),
        format!("*.{action}"),
        format!("{object}.*"),
        String::from("*.*"),
    ])
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseEventTriggerFilter {
    #[serde(default)]
    pub step_filters: Vec<Value>,
    #[serde(default)]
    pub step_filter_groups: Vec<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseEventTriggerSettings {
    pub event_name: String,
    #[serde(default)]
    pub fields: Option<Vec<String>>,
    #[serde(default)]
    pub filter: Option<DatabaseEventTriggerFilter>,
    #[serde(default)]
    pub condition: Option<String>,
    #[serde(default)]
    pub condition_bindings: Option<Value>,
}

impl DatabaseEventTriggerSettings {
    pub fn watched_fields(&self) -> Option<&[String]> {
        self.fields.as_deref()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkflowTriggerType {
    DatabaseEvent,
    Cron,
    Manual,
    Webhook,
}

impl WorkflowTriggerType {
    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "DATABASE_EVENT" => Self::DatabaseEvent,
            "CRON" => Self::Cron,
            "MANUAL" => Self::Manual,
            "WEBHOOK" => Self::Webhook,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowTriggerDefinition {
    pub name: String,
    pub trigger_type: WorkflowTriggerType,
    pub settings: Value,
    pub next_step_ids: Vec<String>,
    pub raw: Value,
}

impl WorkflowTriggerDefinition {
    pub fn database_event_settings(&self) -> Option<DatabaseEventTriggerSettings> {
        if self.trigger_type != WorkflowTriggerType::DatabaseEvent {
            return None;
        }

        serde_json::from_value(self.settings.clone()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_name_splits_into_its_object_and_action() {
        let parsed = parse_event_name("person.created").expect("the name parses");
        assert_eq!(parsed.object_singular_name, "person");
        assert_eq!(parsed.action, DatabaseEventAction::Created);
    }

    #[test]
    fn an_unknown_action_is_refused() {
        assert_eq!(
            parse_event_name("person.exploded").expect_err("the name is invalid"),
            String::from("Invalid event name")
        );
        assert_eq!(
            parse_event_name("person").expect_err("the name is invalid"),
            String::from("Invalid event name")
        );
    }

    #[test]
    fn the_matching_names_cover_the_exact_object_and_the_wildcards() {
        assert_eq!(
            compute_trigger_event_names_matching_event("person.created").expect("the name parses"),
            vec![
                String::from("person.created"),
                String::from("*.created"),
                String::from("person.*"),
                String::from("*.*"),
            ]
        );
    }

    #[test]
    fn a_trigger_listens_to_its_object_and_to_the_wildcards() {
        let names =
            compute_trigger_event_names_matching_event("person.created").expect("the name parses");

        for listened in ["person.created", "*.created", "person.*", "*.*"] {
            assert!(
                names.iter().any(|name| name == listened),
                "{listened} should listen to person.created"
            );
        }

        for ignored in ["company.created", "person.deleted"] {
            assert!(
                !names.iter().any(|name| name == ignored),
                "{ignored} should not listen to person.created"
            );
        }
    }

    #[test]
    fn an_invalid_event_name_matches_no_trigger() {
        assert_eq!(
            compute_trigger_event_names_matching_event("person.exploded")
                .expect_err("the action is unknown"),
            String::from("Invalid event name")
        );
    }

    #[test]
    fn the_settings_read_the_watched_fields_of_an_update_trigger() {
        let settings = DatabaseEventTriggerSettings {
            event_name: String::from("person.updated"),
            fields: Some(vec![String::from("name")]),
            filter: None,
            condition: None,
            condition_bindings: None,
        };
        assert_eq!(settings.watched_fields(), Some(&[String::from("name")][..]));
    }
}
