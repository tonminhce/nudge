use front_core::metadata_store::RecordViewMetadata;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use leptos::prelude::*;
use serde_json::Value;

use crate::record_filters::FilterOperator;
use crate::record_filters::FilterRule;

pub const SOFT_DELETE_FILTER_FIELD_NAME: &str = "deletedAt";
const WORKFLOW_RUN_OBJECT_NAME: &str = "workflow";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EmptyStateAction {
    AddRecord,
    GoToSettings,
    RemoveDeletedFilter,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlaceholderType {
    NoRecord,
    NoMatchRecord,
    NoDeletedRecord,
    ErrorIndex,
}

impl PlaceholderType {
    pub fn slug(self) -> &'static str {
        match self {
            Self::NoRecord => "no_record",
            Self::NoMatchRecord => "no_match_record",
            Self::NoDeletedRecord => "no_deleted_record",
            Self::ErrorIndex => "error_index",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EmptyStateButton {
    pub action: EmptyStateAction,
    pub label: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GridEmptyState {
    pub title: String,
    pub subtitle: String,
    pub placeholder: PlaceholderType,
    pub button: Option<EmptyStateButton>,
}

#[derive(Clone, Debug)]
pub struct GridEmptyStateInput {
    pub load_failed: bool,
    pub can_create: bool,
    pub can_add_record: bool,
    pub is_remote: bool,
    pub is_soft_delete_active: bool,
    pub has_applied_filters: bool,
    pub object_name_singular: String,
    pub label_singular: String,
    pub label_plural: String,
}

pub fn resolve_grid_empty_state(input: &GridEmptyStateInput) -> GridEmptyState {
    if input.load_failed {
        return GridEmptyState {
            title: String::from("Something went wrong"),
            subtitle: format!(
                "We could not load your {}. Please try again later.",
                input.label_plural
            ),
            placeholder: PlaceholderType::ErrorIndex,
            button: None,
        };
    }
    if !input.can_create {
        return GridEmptyState {
            title: String::from("No records found"),
            subtitle: String::from("You are not allowed to create records for this object"),
            placeholder: PlaceholderType::NoRecord,
            button: None,
        };
    }
    if input.is_remote {
        return GridEmptyState {
            title: String::from("No Data Available for Remote Table"),
            subtitle: String::from("If this is unexpected, please verify your settings."),
            placeholder: PlaceholderType::NoRecord,
            button: Some(EmptyStateButton {
                action: EmptyStateAction::GoToSettings,
                label: String::from("Go to Settings"),
            }),
        };
    }
    if input.is_soft_delete_active {
        return GridEmptyState {
            title: format!("No Deleted {} found", input.label_singular),
            subtitle: String::from("No deleted records matching the filter criteria were found."),
            placeholder: PlaceholderType::NoDeletedRecord,
            button: Some(EmptyStateButton {
                action: EmptyStateAction::RemoveDeletedFilter,
                label: String::from("Remove Deleted filter"),
            }),
        };
    }
    if !input.has_applied_filters {
        let (title, subtitle) = if input.object_name_singular == WORKFLOW_RUN_OBJECT_NAME {
            (
                String::from("No workflow runs yet"),
                String::from("Run a workflow and return here to view its executions"),
            )
        } else {
            (
                format!("Add your first {}", input.label_singular),
                format!(
                    "Use our API or add your first {} manually",
                    input.label_singular
                ),
            )
        };
        return GridEmptyState {
            title,
            subtitle,
            placeholder: PlaceholderType::NoRecord,
            button: add_record_button(input),
        };
    }
    GridEmptyState {
        title: format!("No {} found", input.label_singular),
        subtitle: String::from("No records matching the filter criteria were found."),
        placeholder: PlaceholderType::NoMatchRecord,
        button: add_record_button(input),
    }
}

fn add_record_button(input: &GridEmptyStateInput) -> Option<EmptyStateButton> {
    input.can_add_record.then(|| EmptyStateButton {
        action: EmptyStateAction::AddRecord,
        label: format!("Add a {}", input.label_singular),
    })
}

pub fn object_soft_delete_field(object: &ObjectMetadata) -> Option<&FieldMetadata> {
    object
        .fields_list
        .iter()
        .find(|field| field.name == SOFT_DELETE_FILTER_FIELD_NAME)
}

fn soft_delete_operand_matches(operand: &str, value: &Value) -> bool {
    match operand {
        "IS_NOT_EMPTY" => true,
        "IS" => !is_empty_operand(value),
        _ => false,
    }
}

fn is_empty_operand(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(value) => value.trim().is_empty(),
        Value::Array(values) => values.is_empty(),
        Value::Object(values) => values.is_empty(),
        _ => false,
    }
}

pub fn view_has_soft_delete_filter(
    object: &ObjectMetadata,
    metadata: &RecordViewMetadata,
    view_id: Option<&str>,
) -> bool {
    let Some(view_id) = view_id else {
        return false;
    };
    let Some(field) = object_soft_delete_field(object) else {
        return false;
    };
    metadata.filters_for_view(view_id).iter().any(|filter| {
        filter.field_metadata_id == field.id
            && filter.relation_target_field_metadata_id.is_none()
            && soft_delete_operand_matches(&filter.operand, &filter.value)
    })
}

pub fn is_soft_delete_rule(object: &ObjectMetadata, rule: &FilterRule) -> bool {
    let deleted_at_id = object_soft_delete_field(object).map(|field| field.id.clone());
    let references_deleted_at = rule.field == SOFT_DELETE_FILTER_FIELD_NAME
        || deleted_at_id.as_deref().is_some_and(|id| rule.field == id);
    references_deleted_at
        && (rule.operator == FilterOperator::IsNotEmpty
            || (rule.operator == FilterOperator::Eq && !rule.value.trim().is_empty()))
}

pub fn rules_have_soft_delete_filter(object: &ObjectMetadata, rules: &[FilterRule]) -> bool {
    rules.iter().any(|rule| is_soft_delete_rule(object, rule))
}

#[component]
pub fn AnimatedPlaceholder(placeholder: PlaceholderType) -> impl IntoView {
    let slug = placeholder.slug();

    view! {
        <div class="record-grid-empty-placeholder">
            <img
                class="record-grid-empty-placeholder-bg"
                src=format!("/placeholders/background/{slug}_bg.png")
                alt=""
            />
            <img
                class="record-grid-empty-placeholder-bg record-grid-empty-placeholder-dark"
                src=format!("/placeholders/dark-background/{slug}_bg.png")
                alt=""
            />
            <img
                class="record-grid-empty-placeholder-moving"
                src=format!("/placeholders/moving-image/{slug}.png")
                alt=""
            />
            <img
                class="record-grid-empty-placeholder-moving record-grid-empty-placeholder-dark"
                src=format!("/placeholders/dark-moving-image/{slug}.png")
                alt=""
            />
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use front_core::metadata_store::RecordViewFilter;
    use serde_json::json;

    fn input() -> GridEmptyStateInput {
        GridEmptyStateInput {
            load_failed: false,
            can_create: true,
            can_add_record: true,
            is_remote: false,
            is_soft_delete_active: false,
            has_applied_filters: false,
            object_name_singular: String::from("person"),
            label_singular: String::from("Person"),
            label_plural: String::from("People"),
        }
    }

    #[test]
    fn load_failure_wins_over_every_other_state() {
        let mut value = input();
        value.load_failed = true;
        value.can_create = false;
        value.is_remote = true;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "Something went wrong");
        assert_eq!(
            state.subtitle,
            "We could not load your People. Please try again later."
        );
        assert_eq!(state.button, None);
    }

    #[test]
    fn permission_denied_keeps_plain_title_and_has_no_action() {
        let mut value = input();
        value.can_create = false;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No records found");
        assert_eq!(
            state.subtitle,
            "You are not allowed to create records for this object"
        );
        assert_eq!(state.button, None);
    }

    #[test]
    fn remote_table_offers_go_to_settings() {
        let mut value = input();
        value.is_remote = true;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No Data Available for Remote Table");
        assert_eq!(
            state.subtitle,
            "If this is unexpected, please verify your settings."
        );
        let button = state.button.expect("settings button");
        assert_eq!(button.action, EmptyStateAction::GoToSettings);
        assert_eq!(button.label, "Go to Settings");
    }

    #[test]
    fn deleted_view_offers_remove_filter() {
        let mut value = input();
        value.is_soft_delete_active = true;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No Deleted Person found");
        assert_eq!(
            state.subtitle,
            "No deleted records matching the filter criteria were found."
        );
        let button = state.button.expect("remove button");
        assert_eq!(button.action, EmptyStateAction::RemoveDeletedFilter);
        assert_eq!(button.label, "Remove Deleted filter");
    }

    #[test]
    fn plain_empty_prompts_first_record_but_hides_action_without_create_right() {
        let state = resolve_grid_empty_state(&input());
        assert_eq!(state.title, "Add your first Person");
        assert_eq!(
            state.subtitle,
            "Use our API or add your first Person manually"
        );
        assert_eq!(
            state.button.as_ref().map(|button| button.action),
            Some(EmptyStateAction::AddRecord)
        );

        let mut restricted = input();
        restricted.can_add_record = false;
        let state = resolve_grid_empty_state(&restricted);
        assert_eq!(state.button, None);
    }

    #[test]
    fn workflow_run_plain_empty_uses_dedicated_copy() {
        let mut value = input();
        value.object_name_singular = String::from("workflow");
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No workflow runs yet");
        assert_eq!(
            state.subtitle,
            "Run a workflow and return here to view its executions"
        );
    }

    #[test]
    fn applied_filters_switch_to_no_match_copy() {
        let mut value = input();
        value.has_applied_filters = true;
        let state = resolve_grid_empty_state(&value);
        assert_eq!(state.title, "No Person found");
        assert_eq!(
            state.subtitle,
            "No records matching the filter criteria were found."
        );
    }

    fn person_object() -> ObjectMetadata {
        serde_json::from_value(json!({
            "id": "person-object",
            "nameSingular": "person",
            "namePlural": "people",
            "fieldsList": [
                {"id": "name-id", "name": "name", "label": "Name", "type": "FULL_NAME", "isActive": true},
                {"id": "deleted-id", "name": "deletedAt", "label": "Deleted at", "type": "DATE_TIME", "isActive": true}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn view_soft_delete_filter_is_detected_by_is_not_empty_and_negative_is() {
        let object = person_object();
        let metadata = RecordViewMetadata {
            view_filters: vec![RecordViewFilter {
                id: "filter-1".to_string(),
                field_metadata_id: "deleted-id".to_string(),
                operand: "IS_NOT_EMPTY".to_string(),
                value: json!(null),
                view_id: "deleted-view".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(view_has_soft_delete_filter(
            &object,
            &metadata,
            Some("deleted-view")
        ));

        let empty_is = RecordViewMetadata {
            view_filters: vec![RecordViewFilter {
                id: "filter-2".to_string(),
                field_metadata_id: "deleted-id".to_string(),
                operand: "IS".to_string(),
                value: json!(""),
                view_id: "other-view".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(!view_has_soft_delete_filter(
            &object,
            &empty_is,
            Some("other-view")
        ));
        assert!(!view_has_soft_delete_filter(&object, &metadata, None));
    }

    #[test]
    fn ad_hoc_rules_detect_deleted_at_only_for_matching_operators() {
        let object = person_object();
        let is_not_empty = [FilterRule {
            field: "deletedAt".to_string(),
            operator: FilterOperator::IsNotEmpty,
            value: String::new(),
        }];
        assert!(rules_have_soft_delete_filter(&object, &is_not_empty));

        let blank_eq = [FilterRule {
            field: "deletedAt".to_string(),
            operator: FilterOperator::Eq,
            value: "   ".to_string(),
        }];
        assert!(!rules_have_soft_delete_filter(&object, &blank_eq));

        let other_field = [FilterRule {
            field: "name".to_string(),
            operator: FilterOperator::IsNotEmpty,
            value: String::new(),
        }];
        assert!(!rules_have_soft_delete_filter(&object, &other_field));
    }
}
