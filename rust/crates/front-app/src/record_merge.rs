use std::collections::HashMap;
use std::collections::HashSet;

use front_core::access_context::PermissionContext;
use front_core::access_context::RecordAccessPermissions;
use front_core::client::BrowserGraphQLClient;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_core::record_fields::display_field_value;
use front_core::record_fields::field_label;
use front_core::record_fields::is_field_supported;
use front_ui::components::dialog::Modal;
use front_ui::components::dialog::ModalSize;
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::JsCast;

use crate::app::server_url;
use crate::app::AuthState;
use crate::app::WorkspaceAccess;
use crate::records::load_records;
use crate::records::records_from_response;
use crate::records::RecordPageArgs;

pub const MAX_MERGE_RECORDS: usize = 9;

const RECORD_PERMISSIONS_QUERY: &str = "query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }";

pub fn next_merge_refresh_revision(revision: usize) -> usize {
    revision.wrapping_add(1)
}

pub fn merged_record_path(object_name_singular: &str, record_id: &str) -> String {
    format!("/object/{object_name_singular}/{record_id}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MergeStage {
    SelectRecords,
    Configure,
    Previewing,
    PreviewReady,
    Confirming,
    Merging,
    PreviewFailed(String),
    MergeFailed(String),
    Succeeded(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MergeEvent {
    ContinueSelection(usize),
    BackToSelection,
    BeginPreview,
    RetryPreview,
    PreviewReady,
    PreviewFailed(String),
    EditSettings,
    AskConfirmation,
    CancelConfirmation,
    ConfirmMerge,
    MergeSucceeded(String),
    MergeFailed(String),
    RetryMerge,
}

fn transition(stage: &MergeStage, event: MergeEvent) -> Option<MergeStage> {
    match (stage, event) {
        (MergeStage::SelectRecords, MergeEvent::ContinueSelection(count))
            if (2..=MAX_MERGE_RECORDS).contains(&count) =>
        {
            Some(MergeStage::Configure)
        }
        (MergeStage::Configure, MergeEvent::BackToSelection) => Some(MergeStage::SelectRecords),
        (MergeStage::Configure, MergeEvent::BeginPreview)
        | (MergeStage::PreviewFailed(_), MergeEvent::RetryPreview) => Some(MergeStage::Previewing),
        (MergeStage::Previewing, MergeEvent::PreviewReady) => Some(MergeStage::PreviewReady),
        (MergeStage::Previewing, MergeEvent::PreviewFailed(message)) => {
            Some(MergeStage::PreviewFailed(message))
        }
        (MergeStage::PreviewReady, MergeEvent::EditSettings) => Some(MergeStage::Configure),
        (MergeStage::PreviewReady, MergeEvent::AskConfirmation) => Some(MergeStage::Confirming),
        (MergeStage::Confirming, MergeEvent::CancelConfirmation) => Some(MergeStage::PreviewReady),
        (MergeStage::Confirming, MergeEvent::ConfirmMerge) => Some(MergeStage::Merging),
        (MergeStage::Merging, MergeEvent::MergeSucceeded(record_id)) => {
            Some(MergeStage::Succeeded(record_id))
        }
        (MergeStage::Merging, MergeEvent::MergeFailed(message)) => {
            Some(MergeStage::MergeFailed(message))
        }
        (MergeStage::MergeFailed(_), MergeEvent::RetryMerge) => Some(MergeStage::Confirming),
        _ => None,
    }
}

fn apply_event(stage: RwSignal<MergeStage>, event: MergeEvent) -> bool {
    let Some(next) = transition(&stage.get_untracked(), event) else {
        return false;
    };
    stage.set(next);
    true
}

fn normalize_selection(records: Vec<Value>) -> Vec<Value> {
    let mut seen = HashSet::new();
    records
        .into_iter()
        .filter(|record| {
            record["id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .is_some_and(|id| seen.insert(id.to_string()))
        })
        .collect()
}

fn ordered_record_ids(records: &[Value]) -> Result<Vec<String>, String> {
    let mut seen = HashSet::new();
    let mut ids = Vec::new();
    for record in records {
        let id = record["id"]
            .as_str()
            .filter(|id| !id.is_empty())
            .ok_or_else(|| "Every selected record must have an id".to_string())?;
        if seen.insert(id.to_string()) {
            ids.push(id.to_string());
        }
    }
    Ok(ids)
}

fn build_merge_document(
    object: &ObjectMetadata,
    records: &[Value],
    priority_record_id: &str,
    dry_run: bool,
) -> Result<front_core::query_builder::GraphQLDocument, String> {
    let ids = ordered_record_ids(records)?;
    if ids.len() < 2 {
        return Err("Select at least two different records to merge".to_string());
    }
    if ids.len() > MAX_MERGE_RECORDS {
        return Err(format!(
            "You can merge up to {MAX_MERGE_RECORDS} records at once"
        ));
    }
    let priority_index = ids
        .iter()
        .position(|id| id == priority_record_id)
        .ok_or_else(|| "Choose a selected record to hold conflict priority".to_string())?;
    front_core::query_builder::merge_many_mutation(object, ids, priority_index, dry_run)
        .map_err(|error| error.to_string())
}

pub fn merge_record_permissions(record: &Value) -> RecordAccessPermissions {
    RecordAccessPermissions {
        can_update: record["recordPermissions"]["canUpdate"].as_bool(),
        can_delete: record["recordPermissions"]["canDelete"].as_bool(),
    }
}

pub fn record_with_permissions(mut record: Value, permissions: RecordAccessPermissions) -> Value {
    if let Some(record) = record.as_object_mut() {
        record.insert(
            String::from("recordPermissions"),
            serde_json::json!({
                "canUpdate": permissions.can_update,
                "canDelete": permissions.can_delete
            }),
        );
    }
    record
}

pub fn object_supports_merge(object: &ObjectMetadata) -> bool {
    object.is_active
        && !object.is_system
        && object.name_singular != "workflow"
        && object.name_singular != "dashboard"
}

pub fn object_for_route(objects: &[ObjectMetadata], name_plural: &str) -> Option<ObjectMetadata> {
    objects
        .iter()
        .find(|object| object.name_plural == name_plural)
        .cloned()
}

pub fn object_allows_merge(permissions: &PermissionContext, object: &ObjectMetadata) -> bool {
    object_supports_merge(object)
        && permissions
            .object_record_access(&object.id)
            .is_some_and(|access| access.can_update && access.can_destroy)
}

pub fn record_allows_merge(
    permissions: &PermissionContext,
    object: &ObjectMetadata,
    record: &Value,
) -> bool {
    object_allows_merge(permissions, object)
        && record_allows_merge_permissions(merge_record_permissions(record))
}

pub fn record_allows_merge_permissions(permissions: RecordAccessPermissions) -> bool {
    merge_permission_decision(permissions) == MergePermissionDecision::Allowed
}

/// The answer the server actually gave for one record. The reference frames carry an explicit boolean
/// per target, so a missing answer is a transport gap rather than a denial, and the two need different
/// words in the UI even though both refuse the merge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergePermissionDecision {
    Allowed,
    Denied,
    Unknown,
}

pub fn merge_permission_decision(permissions: RecordAccessPermissions) -> MergePermissionDecision {
    match (permissions.can_update, permissions.can_delete) {
        (Some(true), Some(true)) => MergePermissionDecision::Allowed,
        (Some(_), Some(_)) => MergePermissionDecision::Denied,
        _ => MergePermissionDecision::Unknown,
    }
}

/// Why the merge gate is shut, for the reader who has to act on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeGate {
    Allowed,
    Denied,
    Unavailable,
}

impl MergeGate {
    pub fn is_denied(self) -> bool {
        self == MergeGate::Denied
    }

    pub fn is_unavailable(self) -> bool {
        self == MergeGate::Unavailable
    }
}

pub const MERGE_DENIED_MESSAGE: &str =
    "Every selected record must allow both update and permanent delete";
pub const MERGE_UNAVAILABLE_MESSAGE: &str =
    "Record permissions could not be loaded for the selected records";

/// The reader-facing reason the gate is shut. An unanswered target must not be reported as a denial:
/// the port cannot tell the user they lack a permission the server never spoke about.
pub fn merge_gate_message(gate: MergeGate) -> String {
    match gate {
        MergeGate::Unavailable => {
            format!("{MERGE_UNAVAILABLE_MESSAGE}. Merge stays disabled until the server answers.")
        }
        _ => format!("{MERGE_DENIED_MESSAGE} to merge."),
    }
}

pub fn selection_merge_gate(
    permissions: &PermissionContext,
    object: &ObjectMetadata,
    records: &[Value],
) -> MergeGate {
    if !object_allows_merge(permissions, object)
        || !(2..=MAX_MERGE_RECORDS).contains(&records.len())
    {
        return MergeGate::Denied;
    }
    let decisions = records
        .iter()
        .map(|record| merge_permission_decision(merge_record_permissions(record)))
        .collect::<Vec<_>>();
    if decisions
        .iter()
        .all(|decision| *decision == MergePermissionDecision::Allowed)
    {
        MergeGate::Allowed
    } else if decisions
        .iter()
        .any(|decision| *decision == MergePermissionDecision::Unknown)
    {
        MergeGate::Unavailable
    } else {
        MergeGate::Denied
    }
}

pub fn selection_allows_merge(
    permissions: &PermissionContext,
    object: &ObjectMetadata,
    records: &[Value],
) -> bool {
    object_allows_merge(permissions, object)
        && (2..=MAX_MERGE_RECORDS).contains(&records.len())
        && permissions.allows_merge_records(
            &object.id,
            &records
                .iter()
                .map(merge_record_permissions)
                .collect::<Vec<_>>(),
        )
}

fn record_permissions_request_options(targets: Vec<Value>, token: &str) -> RequestOptions {
    RequestOptions::new(Endpoint::Metadata)
        .variables(serde_json::json!({"targets": targets}))
        .bearer_token(token.to_string())
}

pub async fn fetch_record_permissions(
    token: &str,
    object: &ObjectMetadata,
    records: &[Value],
) -> Result<HashMap<String, RecordAccessPermissions>, String> {
    let ids = ordered_record_ids(records)?;
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let targets = ids
        .iter()
        .map(|record_id| {
            serde_json::json!({
                "objectMetadataId": object.id,
                "recordId": record_id
            })
        })
        .collect::<Vec<_>>();
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            RECORD_PERMISSIONS_QUERY,
            record_permissions_request_options(targets, token),
        )
        .await
        .map_err(|error| error.to_string())?;
    let entries = response["recordPermissions"]
        .as_array()
        .ok_or_else(|| "The record permissions query returned no permissions".to_string())?;
    let mut permissions = HashMap::new();
    for entry in entries {
        if entry["objectMetadataId"].as_str() != Some(object.id.as_str()) {
            continue;
        }
        let Some(record_id) = entry["recordId"].as_str() else {
            continue;
        };
        permissions.insert(
            record_id.to_string(),
            RecordAccessPermissions {
                can_update: entry["permissions"]["canUpdate"].as_bool(),
                can_delete: entry["permissions"]["canDelete"].as_bool(),
            },
        );
    }
    Ok(permissions)
}

pub fn apply_record_permissions(
    records: &mut [Value],
    permissions: &HashMap<String, RecordAccessPermissions>,
) {
    for record in records {
        let Some(record_id) = record["id"].as_str() else {
            continue;
        };
        let access = permissions.get(record_id).copied().unwrap_or_default();
        if let Some(record) = record.as_object_mut() {
            record.insert(
                String::from("recordPermissions"),
                serde_json::json!({
                    "canUpdate": access.can_update,
                    "canDelete": access.can_delete
                }),
            );
        }
    }
}

pub fn clear_record_permissions(records: &mut [Value]) {
    for record in records {
        if let Some(record) = record.as_object_mut() {
            record.remove("recordPermissions");
        }
    }
}

pub fn refresh_selection_permissions(
    selected_records: RwSignal<Vec<Value>>,
    generation: RwSignal<usize>,
    loading: RwSignal<bool>,
    error: RwSignal<Option<String>>,
    object: ObjectMetadata,
    token: Option<String>,
    mut records: Vec<Value>,
) {
    generation.update(|generation| *generation = generation.wrapping_add(1));
    let current_generation = generation.get_untracked();
    clear_record_permissions(&mut records);
    selected_records.set(records.clone());
    error.set(None);
    if records.is_empty() {
        loading.set(false);
        return;
    }
    let Some(token) = token else {
        loading.set(false);
        error.set(Some("Sign in to check record permissions".to_string()));
        return;
    };
    loading.set(true);
    crate::app::spawn_scoped(async move {
        let result = fetch_record_permissions(&token, &object, &records).await;
        if generation.get_untracked() != current_generation {
            return;
        }
        loading.set(false);
        match result {
            Ok(permissions) => {
                apply_record_permissions(&mut records, &permissions);
                selected_records.set(records);
            }
            Err(message) => error.set(Some(message)),
        }
    });
}

fn record_label(record: &Value, object: &ObjectMetadata) -> String {
    object
        .label_identifier_field()
        .map(|field| display_field_value(field, &record[field.name.as_str()]))
        .filter(|label| !label.trim().is_empty())
        .unwrap_or_else(|| record["id"].as_str().unwrap_or_default().to_string())
}

fn is_to_many_relation(field: &FieldMetadata) -> bool {
    matches!(field.field_type.as_str(), "RELATION" | "MORPH_RELATION")
        && field
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "ONE_TO_MANY")
}

fn merge_fields(object: &ObjectMetadata) -> Vec<FieldMetadata> {
    object
        .fields_list
        .iter()
        .filter(|field| {
            !is_to_many_relation(field)
                && is_field_supported(field)
                && !field.is_system
                && !matches!(field.name.as_str(), "id" | "searchVector" | "position")
        })
        .cloned()
        .collect()
}

fn child_effect_labels(preview: &Value, field: &FieldMetadata) -> Option<Vec<String>> {
    let edges = preview.get(&field.name)?.get("edges")?.as_array()?;
    let target = &field.relation.as_ref()?.target_object_metadata;
    Some(
        edges
            .iter()
            .filter_map(|edge| edge.get("node"))
            .map(|child| record_label(child, target))
            .collect(),
    )
}

fn summarize_child_labels(labels: &[String]) -> String {
    let shown = labels
        .iter()
        .take(3)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    match labels.len().checked_sub(3) {
        Some(hidden) if hidden > 0 => format!("{shown}, +{hidden} more"),
        _ => shown,
    }
}

fn merge_child_effects(object: &ObjectMetadata, preview: &Value) -> Option<AnyView> {
    let rows = object
        .fields_list
        .iter()
        .filter(|field| is_to_many_relation(field))
        .filter_map(|field| child_effect_labels(preview, field).map(|labels| (field, labels)))
        .map(|(field, labels)| {
            let count = labels.len();
            let title = if count == 1 {
                field.label.clone()
            } else {
                format!("{} ({count})", field.label.clone())
            };
            let detail = if count == 0 {
                "None".to_string()
            } else {
                summarize_child_labels(&labels)
            };
            view! {
                <li class="merge-preview-child-row">
                    <span class="merge-preview-child-title">{title}</span>
                    <span class="merge-preview-child-detail">{detail}</span>
                </li>
            }
            .into_any()
        })
        .collect_view();
    if rows.is_empty() {
        return None;
    }
    Some(
        view! {
            <section class="merge-preview-children">
                <h4>"Related records"</h4>
                <p>
                    "These records move to the merged record. Ones that repeat a unique value already on the merged record are deleted instead."
                </p>
                <ul role="list">{rows}</ul>
            </section>
        }
        .into_any(),
    )
}

fn change_record_selection(selected: &mut Vec<Value>, record: &Value, should_select: bool) {
    let Some(id) = record["id"].as_str() else {
        return;
    };
    if should_select {
        if !selected
            .iter()
            .any(|selected_record| selected_record["id"].as_str() == Some(id))
            && selected.len() < MAX_MERGE_RECORDS
        {
            selected.push(record.clone());
        }
    } else {
        selected.retain(|selected_record| selected_record["id"].as_str() != Some(id));
    }
}

fn indexed_records(records: Vec<Value>) -> Vec<(usize, Value)> {
    records.into_iter().enumerate().collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SearchLifecycle {
    generation: usize,
    searching: bool,
}

impl SearchLifecycle {
    fn begin(&mut self) -> usize {
        self.generation = self.generation.wrapping_add(1);
        self.searching = true;
        self.generation
    }

    fn cancel(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.searching = false;
    }

    fn complete(&mut self, generation: usize) -> bool {
        if generation != self.generation || !self.searching {
            return false;
        }
        self.searching = false;
        true
    }
}

struct NestedFocusLifecycle<T> {
    focused: bool,
    previous: Option<T>,
}

impl<T> Default for NestedFocusLifecycle<T> {
    fn default() -> Self {
        Self {
            focused: false,
            previous: None,
        }
    }
}

impl<T> NestedFocusLifecycle<T> {
    fn enter(&mut self, previous: Option<T>) -> bool {
        if self.focused {
            return false;
        }
        self.focused = true;
        self.previous = previous;
        true
    }

    fn leave(&mut self) -> Option<T> {
        if !self.focused {
            return None;
        }
        self.focused = false;
        self.previous.take()
    }
}

#[component]
pub fn RecordMergeDialog(
    object: Signal<Option<ObjectMetadata>>,
    initial_records: Signal<Vec<Value>>,
    open: RwSignal<bool>,
    on_merge_success: Callback<String>,
    on_open_merged: Callback<String>,
) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let access = expect_context::<WorkspaceAccess>();
    let selected_records = RwSignal::new(Vec::<Value>::new());
    let candidate_records = RwSignal::new(Vec::<Value>::new());
    let priority_record_id = RwSignal::new(String::new());
    let preview_record = RwSignal::new(None::<Value>);
    let search_query = RwSignal::new(String::new());
    let search_lifecycle = RwSignal::new(SearchLifecycle::default());
    let initial_permissions_loading = RwSignal::new(false);
    let selection_permission_generation = RwSignal::new(0_usize);
    let selection_permission_error = RwSignal::new(None::<String>);
    let candidate_error = RwSignal::new(None::<String>);
    let stage = RwSignal::new(MergeStage::SelectRecords);
    let operation_generation = RwSignal::new(0_usize);
    let was_open = RwSignal::new(false);
    let confirmation_ref = NodeRef::<leptos::html::Div>::new();
    let nested_focus_lifecycle =
        RwSignal::new(NestedFocusLifecycle::<web_sys::HtmlElement>::default());
    let auth_for_open = auth.clone();

    Effect::new(move |_| {
        let is_open = open.get();
        if is_open && !was_open.get_untracked() {
            operation_generation.update(|generation| *generation += 1);
            let records = normalize_selection(initial_records.get());
            priority_record_id.set(
                records
                    .first()
                    .and_then(|record| record["id"].as_str())
                    .unwrap_or_default()
                    .to_string(),
            );
            stage.set(if (2..=MAX_MERGE_RECORDS).contains(&records.len()) {
                MergeStage::Configure
            } else {
                MergeStage::SelectRecords
            });
            if let Some(current_object) = object.get_untracked() {
                refresh_selection_permissions(
                    selected_records,
                    selection_permission_generation,
                    initial_permissions_loading,
                    selection_permission_error,
                    current_object,
                    auth_for_open.token.get_untracked(),
                    records,
                );
            } else {
                selected_records.set(records);
                selection_permission_error.set(Some("Object metadata is unavailable".to_string()));
            }
            candidate_records.set(Vec::new());
            preview_record.set(None);
            search_query.set(String::new());
            candidate_error.set(None);
            search_lifecycle.update(|search| search.cancel());
        } else if !is_open && was_open.get_untracked() {
            operation_generation.update(|generation| *generation += 1);
            selection_permission_generation.update(|generation| *generation += 1);
            search_lifecycle.update(|search| search.cancel());
            candidate_records.set(Vec::new());
            candidate_error.set(None);
            preview_record.set(None);
            initial_permissions_loading.set(false);
            if matches!(stage.get_untracked(), MergeStage::Confirming) {
                stage.set(MergeStage::PreviewReady);
            }
        }
        was_open.set(is_open);
    });

    Effect::new(move |_| {
        let should_focus = open.get() && matches!(stage.get(), MergeStage::Confirming);
        if should_focus {
            let active_element = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| document.active_element())
                .and_then(|element| element.dyn_into::<web_sys::HtmlElement>().ok());
            if nested_focus_lifecycle
                .try_update(|focus| focus.enter(active_element))
                .unwrap_or(false)
            {
                request_animation_frame(move || {
                    if open.get_untracked()
                        && matches!(stage.get_untracked(), MergeStage::Confirming)
                    {
                        if let Some(dialog) = confirmation_ref.get_untracked() {
                            let _ = dialog.focus();
                        }
                    }
                });
            }
        } else {
            let previous = nested_focus_lifecycle
                .try_update(NestedFocusLifecycle::leave)
                .flatten();
            if let Some(previous) = previous {
                if previous.is_connected() {
                    let _ = previous.focus();
                }
            }
        }
    });

    let can_merge_access = access.clone();
    let preview_access = access.clone();
    let merge_access = access.clone();
    let can_merge_current = Memo::new(move |_| {
        let Some(object) = object.get() else {
            return false;
        };
        selection_allows_merge(
            &can_merge_access.permissions.get(),
            &object,
            &selected_records.get(),
        ) && !initial_permissions_loading.get()
    });

    let merge_gate_access = access.clone();
    let merge_gate_current = Memo::new(move |_| {
        let Some(object) = object.get() else {
            return MergeGate::Denied;
        };
        selection_merge_gate(
            &merge_gate_access.permissions.get(),
            &object,
            &selected_records.get(),
        )
    });

    let auth_for_search = auth.clone();
    let search_action = move || {
        if initial_permissions_loading.get_untracked() {
            return;
        }
        let query = search_query.get_untracked().trim().to_string();
        if query.is_empty() {
            candidate_error.set(Some("Enter a name or other searchable value".to_string()));
            candidate_records.set(Vec::new());
            return;
        }
        let Some(object) = object.get_untracked() else {
            candidate_error.set(Some("Object metadata is unavailable".to_string()));
            return;
        };
        let Some(token) = auth_for_search.token.get_untracked() else {
            candidate_error.set(Some("Sign in before searching records".to_string()));
            return;
        };
        let Some(filter) = crate::record_index::text_filter(&object, &query) else {
            candidate_error.set(Some(
                "This object does not have searchable fields".to_string(),
            ));
            candidate_records.set(Vec::new());
            return;
        };
        let generation = search_lifecycle
            .try_update(SearchLifecycle::begin)
            .unwrap_or_default();
        candidate_error.set(None);
        candidate_records.set(Vec::new());
        leptos::task::spawn_local(async move {
            let result = async {
                let response = load_records(
                    &token,
                    &object,
                    RecordPageArgs {
                        filter: Some(filter),
                        depth: 1,
                        ..Default::default()
                    },
                )
                .await?;
                let mut records = records_from_response(&response, &object.name_plural);
                let record_permissions =
                    fetch_record_permissions(&token, &object, &records).await?;
                apply_record_permissions(&mut records, &record_permissions);
                Ok::<_, String>(records)
            }
            .await;
            if !search_lifecycle
                .try_update(|search| search.complete(generation))
                .unwrap_or(false)
            {
                return;
            }
            match result {
                Ok(records) => candidate_records.set(records),
                Err(message) => candidate_error.set(Some(message)),
            }
        });
    };
    let search_action = StoredValue::new_local(search_action);

    let auth_for_preview = auth.clone();
    let preview_action = move || {
        let current_stage = stage.get_untracked();
        let event = match current_stage {
            MergeStage::Configure => MergeEvent::BeginPreview,
            MergeStage::PreviewFailed(_) => MergeEvent::RetryPreview,
            _ => return,
        };
        if !apply_event(stage, event) {
            return;
        }
        let Some(object) = object.get_untracked() else {
            let _ = apply_event(
                stage,
                MergeEvent::PreviewFailed("Object metadata is unavailable".to_string()),
            );
            return;
        };
        let records = selected_records.get_untracked();
        let preview_gate = selection_merge_gate(
            &preview_access.permissions.get_untracked(),
            &object,
            &records,
        );
        if preview_gate != MergeGate::Allowed {
            let _ = apply_event(
                stage,
                MergeEvent::PreviewFailed(merge_gate_message(preview_gate)),
            );
            return;
        }
        let priority = priority_record_id.get_untracked();
        let document = match build_merge_document(&object, &records, &priority, true) {
            Ok(document) => document,
            Err(message) => {
                let _ = apply_event(stage, MergeEvent::PreviewFailed(message));
                return;
            }
        };
        let Some(token) = auth_for_preview.token.get_untracked() else {
            let _ = apply_event(
                stage,
                MergeEvent::PreviewFailed("Sign in before previewing a merge".to_string()),
            );
            return;
        };
        operation_generation.update(|generation| *generation += 1);
        let generation = operation_generation.get_untracked();
        let response_field = format!(
            "merge{}",
            front_core::query_builder::pascal_case(&object.name_plural)
        );
        leptos::task::spawn_local(async move {
            let result = BrowserGraphQLClient::new()
                .execute_data(
                    &server_url(),
                    &document.query,
                    RequestOptions::new(Endpoint::Core)
                        .variables(Value::Object(document.variables))
                        .bearer_token(token),
                )
                .await
                .map_err(|error| error.to_string())
                .and_then(|response| {
                    response
                        .get(&response_field)
                        .filter(|record| record.is_object())
                        .cloned()
                        .ok_or_else(|| "The merge preview returned no record".to_string())
                });
            if operation_generation.get_untracked() != generation {
                return;
            }
            match result {
                Ok(record) => {
                    preview_record.set(Some(record));
                    let _ = apply_event(stage, MergeEvent::PreviewReady);
                }
                Err(message) => {
                    let _ = apply_event(stage, MergeEvent::PreviewFailed(message));
                }
            }
        });
    };
    let preview_action = StoredValue::new_local(preview_action);

    let auth_for_merge = auth.clone();
    let merge_action = move || {
        if !apply_event(stage, MergeEvent::ConfirmMerge) {
            return;
        }
        let Some(object) = object.get_untracked() else {
            let _ = apply_event(
                stage,
                MergeEvent::MergeFailed("Object metadata is unavailable".to_string()),
            );
            return;
        };
        let records = selected_records.get_untracked();
        let commit_gate =
            selection_merge_gate(&merge_access.permissions.get_untracked(), &object, &records);
        if commit_gate != MergeGate::Allowed {
            let _ = apply_event(
                stage,
                MergeEvent::MergeFailed(merge_gate_message(commit_gate)),
            );
            return;
        }
        let priority = priority_record_id.get_untracked();
        let document = match build_merge_document(&object, &records, &priority, false) {
            Ok(document) => document,
            Err(message) => {
                let _ = apply_event(stage, MergeEvent::MergeFailed(message));
                return;
            }
        };
        let Some(token) = auth_for_merge.token.get_untracked() else {
            let _ = apply_event(
                stage,
                MergeEvent::MergeFailed("Sign in before merging records".to_string()),
            );
            return;
        };
        operation_generation.update(|generation| *generation += 1);
        let generation = operation_generation.get_untracked();
        let response_field = format!(
            "merge{}",
            front_core::query_builder::pascal_case(&object.name_plural)
        );
        leptos::task::spawn_local(async move {
            let result = BrowserGraphQLClient::new()
                .execute_data(
                    &server_url(),
                    &document.query,
                    RequestOptions::new(Endpoint::Core)
                        .variables(Value::Object(document.variables))
                        .bearer_token(token),
                )
                .await
                .map_err(|error| error.to_string())
                .and_then(|response| {
                    response
                        .get(&response_field)
                        .and_then(|record| record["id"].as_str())
                        .map(str::to_string)
                        .ok_or_else(|| "The merge mutation returned no record id".to_string())
                });
            if operation_generation.get_untracked() != generation {
                return;
            }
            match result {
                Ok(record_id) => {
                    let _ = apply_event(stage, MergeEvent::MergeSucceeded(record_id.clone()));
                    on_merge_success.run(record_id);
                }
                Err(message) => {
                    let _ = apply_event(stage, MergeEvent::MergeFailed(message));
                }
            }
        });
    };
    let merge_action = StoredValue::new_local(merge_action);

    let close_action = move || {
        search_lifecycle.update(|search| search.cancel());
        open.set(false);
    };
    let busy = move || {
        initial_permissions_loading.get()
            || search_lifecycle.with(|search| search.searching)
            || matches!(stage.get(), MergeStage::Previewing | MergeStage::Merging)
    };

    view! {
        <Modal
            title="Merge records"
            description="Choose records, review a dry-run preview, and confirm the merge."
            size=ModalSize::Xl
            open=move || open.get()
            on_open_change=move |next: bool| {
                if !next && matches!(stage.get_untracked(), MergeStage::Merging) {
                    return;
                }
                if !next {
                    search_lifecycle.update(|search| search.cancel());
                }
                open.set(next);
            }
            class="record-merge-modal"
        >
            <div
                node_ref=confirmation_ref
                tabindex="-1"
                class="record-merge-dialog"
                role=move || if matches!(stage.get(), MergeStage::Confirming) { "alertdialog" } else { "group" }
                aria-label=move || if matches!(stage.get(), MergeStage::Confirming) { "Confirm record merge" } else { "Merge records" }
            >
                <Show when=move || matches!(stage.get(), MergeStage::SelectRecords) fallback=|| view! { <span /> }>
                    <section class="merge-step">
                        <h3>"Select records"</h3>
                        <p>{format!("Search for records to include in this merge. Select up to {MAX_MERGE_RECORDS}; the selected records stay in the order you add them.")}</p>
                        <Show when=move || selected_records.with(|records| records.len() > MAX_MERGE_RECORDS) fallback=|| view! { <span /> }>
                            <div class="record-error" role="alert">{format!("Remove records until no more than {MAX_MERGE_RECORDS} are selected.")}</div>
                        </Show>
                        <div class="merge-selected-list">
                            <For
                                each=move || indexed_records(selected_records.get())
                                key=|(_, record)| record["id"].as_str().unwrap_or_default().to_string()
                                let((index, record))
                            >
                                {
                                    let label_object = object;
                                    let remove_record = record.clone();
                                    view! {
                                        <div class="merge-selected-record">
                                            <span>{format!("{}.", index + 1)}</span>
                                            <strong>{move || label_object.get().map(|object| record_label(&record, &object)).unwrap_or_default()}</strong>
                                            <button
                                                type="button"
                                                class="t-button"
                                                data-variant="ghost"
                                                data-color="neutral"
                                                data-size="sm"
                                                disabled=busy
                                                on:click=move |_| {
                                                    selected_records.update(|records| change_record_selection(records, &remove_record, false));
                                                    let current = selected_records.get_untracked();
                                                    if !current.iter().any(|selected| selected["id"].as_str() == Some(priority_record_id.get_untracked().as_str())) {
                                                        priority_record_id.set(current.first().and_then(|record| record["id"].as_str()).unwrap_or_default().to_string());
                                                    }
                                                }
                                            >
                                                "Remove"
                                            </button>
                                        </div>
                                    }
                                }
                            </For>
                        </div>
                        {move || selection_permission_error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
                        <form class="merge-search" on:submit=move |event| {
                            event.prevent_default();
                            search_action.with_value(|search| search());
                        }>
                            <input class="t-input" aria-label="Search records to merge" placeholder="Search records" bind:value=search_query />
                            <button class="t-button" type="submit" data-variant="outline" data-color="neutral" data-size="md" disabled=busy()>
                                {move || if search_lifecycle.with(|search| search.searching) { "Searching..." } else { "Search" }}
                            </button>
                        </form>
                        {move || candidate_error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
                        <Show when=move || search_lifecycle.with(|search| search.searching) fallback=|| view! { <span /> }>
                            <div class="record-loading">"Searching records..."</div>
                        </Show>
                        <Show when=move || !candidate_records.with(|records| records.is_empty()) && !search_lifecycle.with(|search| search.searching) fallback=|| view! { <span /> }>
                            <div class="merge-candidate-list">
                                <For each=move || candidate_records.get() key=|record| record["id"].as_str().unwrap_or_default().to_string() let(candidate)>
                                    {
                                        let candidate_id = candidate["id"].as_str().unwrap_or_default().to_string();
                                        let candidate_selected = selected_records.with(|records| records.iter().any(|record| record["id"].as_str() == Some(candidate_id.as_str())));
                                        let candidate_allowed = object
                                            .get_untracked()
                                            .is_some_and(|object| record_allows_merge(&access.permissions.get_untracked(), &object, &candidate));
                                        let label_object = object;
                                        let selected_candidate = candidate.clone();
                                        view! {
                                            <label class="merge-candidate">
                                                <input
                                                    type="checkbox"
                                                    checked=move || selected_records.with(|records| records.iter().any(|record| record["id"].as_str() == Some(candidate_id.as_str())))
                                                    disabled=move || busy() || !candidate_allowed || (!candidate_selected && selected_records.with(|records| records.len() >= MAX_MERGE_RECORDS))
                                                    on:change=move |event| {
                                                        let checked = event
                                                            .target()
                                                            .and_then(|target| target.dyn_into::<web_sys::HtmlInputElement>().ok())
                                                            .is_some_and(|input| input.checked());
                                                        selected_records.update(|records| change_record_selection(records, &selected_candidate, checked));
                                                        let current = selected_records.get_untracked();
                                                        if !current.iter().any(|record| record["id"].as_str() == Some(priority_record_id.get_untracked().as_str())) {
                                                            priority_record_id.set(current.first().and_then(|record| record["id"].as_str()).unwrap_or_default().to_string());
                                                        }
                                                    }
                                                />
                                                <span>{move || label_object.get().map(|object| record_label(&candidate, &object)).unwrap_or_default()}</span>
                                                {if !candidate_allowed {
                                                    Some(view! { <span class="merge-candidate-denied">"Unavailable for merge"</span> })
                                                } else {
                                                    None
                                                }}
                                            </label>
                                        }
                                    }
                                </For>
                            </div>
                        </Show>
                    </section>
                </Show>

                <Show when=move || matches!(stage.get(), MergeStage::Configure) fallback=|| view! { <span /> }>
                    <section class="merge-step">
                        <h3>"Set conflict priority"</h3>
                        <p>"Choose which record supplies field values when selected records disagree."</p>
                        <Show when=move || selection_permission_error.get().is_some() || (!initial_permissions_loading.get() && selected_records.with(|records| records.len() >= 2) && !can_merge_current.get()) fallback=|| view! { <span /> }>
                            <div class="record-error" role="alert">{move || selection_permission_error.get().unwrap_or_else(|| merge_gate_message(merge_gate_current.get()))}</div>
                        </Show>
                        <div class="merge-selected-list">
                            <For
                                each=move || indexed_records(selected_records.get())
                                key=|(_, record)| record["id"].as_str().unwrap_or_default().to_string()
                                let((index, record))
                            >
                                {
                                    let id = record["id"].as_str().unwrap_or_default().to_string();
                                    let checked_id = id.clone();
                                    let changed_id = id.clone();
                                    let label_object = object;
                                    let remove_record = record.clone();
                                    view! {
                                        <div class="merge-priority-record">
                                            <label>
                                                <input
                                                    type="radio"
                                                    name="merge-priority-record"
                                                    checked=move || priority_record_id.get() == checked_id
                                                    disabled=busy
                                                    on:change=move |_| {
                                                        priority_record_id.set(changed_id.clone());
                                                        preview_record.set(None);
                                                    }
                                                />
                                                <span>{format!("{}.", index + 1)}</span>
                                                <strong>{move || label_object.get().map(|object| record_label(&record, &object)).unwrap_or_default()}</strong>
                                            </label>
                                            <button
                                                type="button"
                                                class="t-button"
                                                data-variant="ghost"
                                                data-color="neutral"
                                                data-size="sm"
                                                disabled=busy
                                                on:click=move |_| {
                                                    selected_records.update(|records| change_record_selection(records, &remove_record, false));
                                                    let current = selected_records.get_untracked();
                                                    if !current.iter().any(|selected| selected["id"].as_str() == Some(priority_record_id.get_untracked().as_str())) {
                                                        priority_record_id.set(current.first().and_then(|record| record["id"].as_str()).unwrap_or_default().to_string());
                                                    }
                                                    preview_record.set(None);
                                                    if current.len() < 2 {
                                                        stage.set(MergeStage::SelectRecords);
                                                    }
                                                }
                                            >
                                                "Remove"
                                            </button>
                                        </div>
                                    }
                                }
                            </For>
                        </div>
                        <button
                            type="button"
                            class="t-button"
                            data-variant="ghost"
                            data-color="neutral"
                            data-size="sm"
                            on:click=move |_| {
                                candidate_records.set(Vec::new());
                                candidate_error.set(None);
                                let _ = apply_event(stage, MergeEvent::BackToSelection);
                            }
                        >
                            "Add or remove records"
                        </button>
                    </section>
                </Show>

                <Show when=move || matches!(stage.get(), MergeStage::Previewing) fallback=|| view! { <span /> }>
                    <div class="merge-progress" role="status" aria-live="polite">
                        <span class="merge-progress-spinner"></span>
                        <span>"Preparing a dry-run preview..."</span>
                    </div>
                </Show>

                <Show when=move || matches!(stage.get(), MergeStage::PreviewReady) fallback=|| view! { <span /> }>
                    <section class="merge-step">
                        <h3>"Preview merge"</h3>
                        <p>"This preview was generated by the server with dryRun enabled. The selected records have not been changed."</p>
                        {move || {
                            let Some(object) = object.get() else {
                                return view! { <div class="record-error" role="alert">"Object metadata is unavailable"</div> }.into_any();
                            };
                            let Some(preview) = preview_record.get() else {
                                return view! { <div class="record-error" role="alert">"The server returned no merge preview"</div> }.into_any();
                            };
                            let children = merge_child_effects(&object, &preview)
                                .unwrap_or_else(|| view! { <span /> }.into_any());
                            view! {
                                <>
                                    {merge_preview_table(&object, &preview, &selected_records.get())}
                                    {children}
                                </>
                            }
                            .into_any()
                        }}
                    </section>
                </Show>

                {move || match stage.get() {
                    MergeStage::Confirming => view! {
                        <section class="merge-confirmation">
                            <h3 id="merge-confirmation-title">"Confirm merge"</h3>
                            <p id="merge-confirmation-description">
                                {move || {
                                    let count = selected_records.with(|records| records.len());
                                    let priority = selected_records.with(|records| {
                                        records
                                            .iter()
                                            .find(|record| record["id"].as_str() == Some(priority_record_id.get().as_str()))
                                            .and_then(|record| object.get().map(|object| record_label(record, &object)))
                                            .unwrap_or_default()
                                    });
                                    format!("Merge {count} records and keep {priority}? The other records will be permanently deleted, and this cannot be undone.")
                                }}
                            </p>
                        </section>
                    }.into_any(),
                    MergeStage::PreviewFailed(message) => view! {
                        <div class="record-error" role="alert">{format!("Could not prepare the merge preview: {message}")}</div>
                    }.into_any(),
                    MergeStage::Merging => view! {
                        <div class="merge-progress" role="status" aria-live="polite">
                            <span class="merge-progress-spinner"></span>
                            <span>"Merging records..."</span>
                        </div>
                    }.into_any(),
                    MergeStage::MergeFailed(message) => view! {
                        <div class="record-error" role="alert">{format!("Could not merge records: {message}")}</div>
                    }.into_any(),
                    MergeStage::Succeeded(record_id) => {
                        let label = object.get().map(|object| object.label_singular).unwrap_or_else(|| "record".to_string());
                        let title = object.get().and_then(|object| preview_record.get().map(|record| record_label(&record, &object))).unwrap_or_default();
                        view! {
                            <section class="merge-success" role="status" aria-live="polite">
                                <h3>"Merge complete"</h3>
                                <p>{format!("The {label} {title} is the surviving record.")}</p>
                                <button
                                    type="button"
                                    class="t-button"
                                    data-variant="outline"
                                    data-color="neutral"
                                    data-size="md"
                                    on:click=move |_| on_open_merged.run(record_id.clone())
                                >
                                    "Open merged record"
                                </button>
                            </section>
                        }.into_any()
                    }
                    _ => view! { <span /> }.into_any(),
                }}

                <div class="merge-dialog-actions">
                    {move || match stage.get() {
                        MergeStage::SelectRecords => view! {
                            <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="md" on:click=move |_| close_action()>
                                "Cancel"
                            </button>
                            <button
                                type="button"
                                class="t-button"
                                data-variant="solid"
                                data-color="accent"
                                data-size="md"
                                disabled=move || !can_merge_current.get() || busy()
                                on:click=move |_| {
                                    let count = selected_records.with(|records| records.len());
                                    let _ = apply_event(stage, MergeEvent::ContinueSelection(count));
                                }
                            >
                                "Continue"
                            </button>
                        }.into_any(),
                        MergeStage::Configure => view! {
                            <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="md" on:click=move |_| close_action()>
                                "Cancel"
                            </button>
                            <button
                                type="button"
                                class="t-button"
                                data-variant="solid"
                                data-color="accent"
                                data-size="md"
                                disabled=move || !can_merge_current.get() || busy()
                                on:click=move |_| preview_action.with_value(|preview| preview())
                            >
                                "Preview merge"
                            </button>
                        }.into_any(),
                        MergeStage::Previewing | MergeStage::Merging => view! {
                            <span class="merge-progress-label">"Please wait..."</span>
                        }.into_any(),
                        MergeStage::PreviewReady => view! {
                            <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="md" on:click=move |_| close_action()>
                                "Cancel"
                            </button>
                            <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="md" on:click=move |_| {
                                let _ = apply_event(stage, MergeEvent::EditSettings);
                            }>
                                "Change priority"
                            </button>
                            <button type="button" class="t-button" data-variant="solid" data-color="accent" data-size="md" on:click=move |_| {
                                let _ = apply_event(stage, MergeEvent::AskConfirmation);
                            }>
                                "Confirm merge"
                            </button>
                        }.into_any(),
                        MergeStage::Confirming => view! {
                            <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="md" on:click=move |_| {
                                let _ = apply_event(stage, MergeEvent::CancelConfirmation);
                            }>
                                "Back to preview"
                            </button>
                            <button type="button" class="t-button" data-variant="solid" data-color="danger" data-size="md" on:click=move |_| merge_action.with_value(|merge| merge())>
                                "Merge records permanently"
                            </button>
                        }.into_any(),
                        MergeStage::PreviewFailed(_) => view! {
                            <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="md" on:click=move |_| close_action()>
                                "Cancel"
                            </button>
                            <button type="button" class="t-button" data-variant="solid" data-color="accent" data-size="md" on:click=move |_| preview_action.with_value(|preview| preview())>
                                "Try preview again"
                            </button>
                        }.into_any(),
                        MergeStage::MergeFailed(_) => view! {
                            <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="md" on:click=move |_| close_action()>
                                "Cancel"
                            </button>
                            <button type="button" class="t-button" data-variant="solid" data-color="accent" data-size="md" on:click=move |_| {
                                let _ = apply_event(stage, MergeEvent::RetryMerge);
                            }>
                                "Review and confirm again"
                            </button>
                        }.into_any(),
                        MergeStage::Succeeded(_) => view! {
                            <button type="button" class="t-button" data-variant="solid" data-color="accent" data-size="md" on:click=move |_| close_action()>
                                "Done"
                            </button>
                        }.into_any(),
                    }}
                </div>
            </div>
        </Modal>
    }
}

fn format_preview_value(field: &FieldMetadata, record: &Value) -> String {
    let value = display_field_value(field, &record[field.name.as_str()]);
    if value.trim().is_empty() {
        "—".to_string()
    } else {
        value
    }
}

fn merge_preview_table(object: &ObjectMetadata, preview: &Value, records: &[Value]) -> AnyView {
    let fields = merge_fields(object);
    let grid = format!(
        "grid-template-columns: minmax(140px, 1fr) repeat({}, minmax(140px, 1fr)) minmax(150px, 1.1fr)",
        records.len()
    );
    let preview_label = record_label(preview, object);
    let source_headers = records
        .iter()
        .map(|record| {
            view! { <span role="columnheader">{record_label(record, object)}</span> }.into_any()
        })
        .collect_view();
    let preview_rows = fields
        .iter()
        .map(|field| {
            let source_values = records
                .iter()
                .map(|record| {
                    view! { <span role="cell">{format_preview_value(field, record)}</span> }
                        .into_any()
                })
                .collect_view();
            let label = field_label(field).to_string();
            let result = format_preview_value(field, preview);
            view! {
                <div class="merge-preview-row" role="row" style=grid.clone()>
                    <strong role="rowheader">{label}</strong>
                    {source_values}
                    <span role="cell" class="merge-preview-result">{result}</span>
                </div>
            }
            .into_any()
        })
        .collect_view();
    view! {
        <div
            class="merge-preview-table"
            role="table"
            aria-label="Merge preview"
            aria-colcount=records.len() + 2
            aria-rowcount=fields.len() + 1
            style=grid.clone()
        >
            <div class="merge-preview-row merge-preview-header" role="row" style=grid.clone()>
                <span role="columnheader">"Field"</span>
                {source_headers}
                <span role="columnheader">{format!("Merged result: {preview_label}")}</span>
            </div>
            {preview_rows}
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rendered_dom::rendered_nodes;
    use front_core::access_context::CommandMenuPageType;
    use serde_json::json;

    fn people_object() -> ObjectMetadata {
        serde_json::from_value(json!({
            "id": "person-object",
            "nameSingular": "person",
            "namePlural": "people",
            "labelSingular": "Person",
            "isActive": true,
            "fieldsList": [
                {"name": "id", "label": "ID", "type": "UUID", "isSystem": true},
                {"name": "name", "label": "Name", "type": "FULL_NAME", "isActive": true},
                {"name": "jobTitle", "label": "Job title", "type": "TEXT", "isActive": true}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn payload_keeps_selection_order_and_points_priority_at_the_selected_record() {
        let records = vec![
            json!({"id": "person-c"}),
            json!({"id": "person-a"}),
            json!({"id": "person-b"}),
        ];
        let document = build_merge_document(&people_object(), &records, "person-a", true).unwrap();

        assert_eq!(
            document.variables["ids"],
            json!(["person-c", "person-a", "person-b"])
        );
        assert_eq!(document.variables["conflictPriorityIndex"], 1);
        assert_eq!(document.variables["dryRun"], true);
        assert!(document.query.contains("mergePeople(ids: $ids"));
        assert!(document
            .query
            .contains("conflictPriorityIndex: $conflictPriorityIndex"));
        assert!(document.query.contains("dryRun: $dryRun"));
        assert!(document.query.contains("name { firstName lastName }"));
    }

    #[test]
    fn selection_order_is_stable_and_duplicate_ids_do_not_change_priority() {
        let records = normalize_selection(vec![
            json!({"id": "person-b"}),
            json!({"id": "person-a"}),
            json!({"id": "person-b"}),
        ]);
        let document = build_merge_document(&people_object(), &records, "person-a", false).unwrap();

        assert_eq!(document.variables["ids"], json!(["person-b", "person-a"]));
        assert_eq!(document.variables["conflictPriorityIndex"], 1);
        assert_eq!(document.variables["dryRun"], false);
    }

    #[test]
    fn selection_and_preview_enforce_the_upstream_nine_record_limit() {
        assert!(transition(
            &MergeStage::SelectRecords,
            MergeEvent::ContinueSelection(MAX_MERGE_RECORDS)
        )
        .is_some());
        assert!(transition(
            &MergeStage::SelectRecords,
            MergeEvent::ContinueSelection(MAX_MERGE_RECORDS + 1)
        )
        .is_none());

        let object = people_object();
        let records = (0..=MAX_MERGE_RECORDS)
            .map(|index| json!({"id": format!("person-{index}")}))
            .collect::<Vec<_>>();
        assert!(build_merge_document(&object, &records, "person-0", true)
            .unwrap_err()
            .contains("up to 9 records"));

        let mut selection = (0..MAX_MERGE_RECORDS)
            .map(|index| json!({"id": format!("person-{index}")}))
            .collect::<Vec<_>>();
        change_record_selection(&mut selection, &json!({"id": "person-extra"}), true);
        assert_eq!(selection.len(), MAX_MERGE_RECORDS);
        change_record_selection(&mut selection, &json!({"id": "person-0"}), false);
        assert_eq!(selection.len(), MAX_MERGE_RECORDS - 1);
    }

    #[test]
    fn merge_availability_requires_object_and_record_permissions() {
        let object = people_object();
        let permissions = PermissionContext::from_current_user(&json!({
            "currentUserWorkspace": {
                "objectRecordsPermissions": [{
                    "objectMetadataId": "person-object",
                    "canUpdateAllRecords": true,
                    "canDestroyAllRecords": true,
                    "rowLevelRecordsPermissions": []
                }]
            }
        }));
        let records = vec![
            json!({"id": "person-1", "recordPermissions": {"canUpdate": true, "canDelete": true}}),
            json!({"id": "person-2", "recordPermissions": {"canUpdate": true, "canDelete": true}}),
        ];
        assert!(selection_allows_merge(&permissions, &object, &records));

        let update_denied = vec![
            records[0].clone(),
            json!({"id": "person-2", "recordPermissions": {"canUpdate": false, "canDelete": true}}),
        ];
        assert!(!selection_allows_merge(
            &permissions,
            &object,
            &update_denied
        ));

        let delete_denied = vec![
            records[0].clone(),
            json!({"id": "person-2", "recordPermissions": {"canUpdate": true, "canDelete": false}}),
        ];
        assert!(!selection_allows_merge(
            &permissions,
            &object,
            &delete_denied
        ));

        let object_permissions = PermissionContext::from_current_user(&json!({
            "currentUserWorkspace": {
                "objectRecordsPermissions": [{
                    "objectMetadataId": "person-object",
                    "canUpdateAllRecords": true,
                    "canDestroyAllRecords": false,
                    "rowLevelRecordsPermissions": []
                }]
            }
        }));
        assert!(!selection_allows_merge(
            &object_permissions,
            &object,
            &records
        ));
        assert!(!selection_allows_merge(
            &permissions,
            &object,
            &[records[0].clone()]
        ));
    }

    #[test]
    fn merge_gate_follows_destroy_permission_and_never_soft_delete() {
        for can_update in [Some(true), Some(false), None] {
            for can_delete in [Some(true), Some(false), None] {
                for can_soft_delete in [Some(true), Some(false), None] {
                    let mut payload = serde_json::Map::new();
                    if let Some(value) = can_update {
                        payload.insert(String::from("canUpdate"), json!(value));
                    }
                    if let Some(value) = can_delete {
                        payload.insert(String::from("canDelete"), json!(value));
                    }
                    if let Some(value) = can_soft_delete {
                        payload.insert(String::from("canSoftDelete"), json!(value));
                    }
                    let record =
                        json!({"id": "person-1", "recordPermissions": Value::Object(payload)});
                    assert_eq!(
                        record_allows_merge_permissions(merge_record_permissions(&record)),
                        matches!(
                            (can_update, can_delete),
                            (Some(true), Some(true))
                        ),
                        "update {can_update:?} delete {can_delete:?} soft delete {can_soft_delete:?}"
                    );
                }
            }
        }

        let soft_delete_only = PermissionContext::from_current_user(&json!({
            "currentUserWorkspace": {
                "objectRecordsPermissions": [{
                    "objectMetadataId": "person-object",
                    "canUpdateAllRecords": true,
                    "canSoftDeleteAllRecords": true,
                    "canDestroyAllRecords": false,
                    "rowLevelRecordsPermissions": [{"canSoftDeleteRecords": true}]
                }]
            }
        }));
        assert!(!object_allows_merge(&soft_delete_only, &people_object()));
        assert!(!selection_allows_merge(
            &soft_delete_only,
            &people_object(),
            &[
                json!({"id": "person-1", "recordPermissions": {"canUpdate": true, "canDelete": false, "canSoftDelete": true}}),
                json!({"id": "person-2", "recordPermissions": {"canUpdate": true, "canDelete": false, "canSoftDelete": true}})
            ]
        ));
    }

    #[test]
    fn index_merge_object_is_resolved_by_the_active_route_plural() {
        let companies = ObjectMetadata {
            name_plural: String::from("companies"),
            ..Default::default()
        };
        let people = ObjectMetadata {
            name_plural: String::from("people"),
            id: String::from("people-id"),
            ..Default::default()
        };

        assert_eq!(
            object_for_route(&[companies, people], "people").map(|object| object.id),
            Some(String::from("people-id"))
        );
    }

    #[test]
    fn missing_record_permission_results_fail_closed() {
        let mut records = vec![json!({"id": "person-a"}), json!({"id": "person-b"})];
        let permissions = HashMap::from([(
            String::from("person-a"),
            RecordAccessPermissions {
                can_update: Some(true),
                can_delete: Some(true),
            },
        )]);
        apply_record_permissions(&mut records, &permissions);
        assert_eq!(merge_record_permissions(&records[0]).can_update, Some(true));
        assert_eq!(merge_record_permissions(&records[1]).can_update, None);
        assert!(!selection_allows_merge(
            &PermissionContext::from_current_user(&json!({
                "currentUserWorkspace": {
                    "objectRecordsPermissions": [{
                        "objectMetadataId": "person-object",
                        "canUpdateAllRecords": true,
                        "canDestroyAllRecords": true,
                        "rowLevelRecordsPermissions": []
                    }]
                }
            })),
            &people_object(),
            &records
        ));
    }

    #[test]
    fn an_unanswered_target_gates_as_unavailable_not_denied() {
        // The shape the current resolver produces: a successful request whose list is empty, so every
        // target is unknown. The action still refuses, but the reader is told the server never answered.
        let mut records = vec![json!({"id": "person-a"}), json!({"id": "person-b"})];
        apply_record_permissions(&mut records, &HashMap::new());
        let permissions = PermissionContext::from_current_user(&json!({
            "currentUserWorkspace": {
                "objectRecordsPermissions": [{
                    "objectMetadataId": "person-object",
                    "canUpdateAllRecords": true,
                    "canDestroyAllRecords": true,
                    "rowLevelRecordsPermissions": []
                }]
            }
        }));
        assert_eq!(
            selection_merge_gate(&permissions, &people_object(), &records),
            MergeGate::Unavailable
        );
        assert!(!selection_allows_merge(
            &permissions,
            &people_object(),
            &records
        ));
        let message = merge_gate_message(MergeGate::Unavailable);
        assert!(message.contains("could not be loaded"), "{message}");
        assert!(
            !message.contains("must allow both update"),
            "an unanswered target must not read as a denial: {message}"
        );
    }

    #[test]
    fn an_explicit_refusal_still_gates_as_denied() {
        let records = vec![
            json!({"id": "person-a", "recordPermissions": {"canUpdate": true, "canDelete": true}}),
            json!({"id": "person-b", "recordPermissions": {"canUpdate": true, "canDelete": false}}),
        ];
        let permissions = PermissionContext::from_current_user(&json!({
            "currentUserWorkspace": {
                "objectRecordsPermissions": [{
                    "objectMetadataId": "person-object",
                    "canUpdateAllRecords": true,
                    "canDestroyAllRecords": true,
                    "rowLevelRecordsPermissions": []
                }]
            }
        }));
        assert_eq!(
            selection_merge_gate(&permissions, &people_object(), &records),
            MergeGate::Denied
        );
        let message = merge_gate_message(MergeGate::Denied);
        assert!(message.contains("must allow both update"), "{message}");
        assert!(
            !message.contains("could not be loaded"),
            "a denial must not be relabelled as an outage: {message}"
        );
    }

    #[test]
    fn a_fully_answered_grant_opens_the_gate() {
        let records = vec![
            json!({"id": "person-a", "recordPermissions": {"canUpdate": true, "canDelete": true}}),
            json!({"id": "person-b", "recordPermissions": {"canUpdate": true, "canDelete": true}}),
        ];
        assert_eq!(
            selection_merge_gate(
                &PermissionContext::from_current_user(&json!({
                    "currentUserWorkspace": {
                        "objectRecordsPermissions": [{
                            "objectMetadataId": "person-object",
                            "canUpdateAllRecords": true,
                            "canDestroyAllRecords": true,
                            "rowLevelRecordsPermissions": []
                        }]
                    }
                })),
                &people_object(),
                &records
            ),
            MergeGate::Allowed
        );
    }

    #[test]
    fn cancelled_search_completion_cannot_wedge_a_reopened_dialog() {
        let mut search = SearchLifecycle::default();
        let cancelled_generation = search.begin();
        assert!(search.searching);
        search.cancel();
        assert!(!search.searching);
        assert!(!search.complete(cancelled_generation));

        let reopened_generation = search.begin();
        assert_ne!(cancelled_generation, reopened_generation);
        assert!(search.complete(reopened_generation));
        assert!(!search.searching);
    }

    #[test]
    fn nested_confirmation_focus_is_captured_once_and_restored_when_leaving() {
        let mut focus = NestedFocusLifecycle::<String>::default();
        assert!(focus.enter(Some(String::from("confirm-trigger"))));
        assert!(!focus.enter(Some(String::from("second-trigger"))));
        assert_eq!(focus.leave().as_deref(), Some("confirm-trigger"));
        assert!(focus.leave().is_none());
        assert!(focus.enter(Some(String::from("new-trigger"))));
        assert_eq!(focus.leave().as_deref(), Some("new-trigger"));
    }

    #[test]
    fn merge_success_advances_the_record_query_and_survivor_route() {
        assert_eq!(next_merge_refresh_revision(7), 8);
        assert_eq!(
            merged_record_path("person", "person-1"),
            "/object/person/person-1"
        );
    }

    fn people_object_with_children() -> ObjectMetadata {
        serde_json::from_value(json!({
            "id": "person-object",
            "nameSingular": "person",
            "namePlural": "people",
            "labelSingular": "Person",
            "labelPlural": "People",
            "isActive": true,
            "fieldsList": [
                {"name": "name", "label": "Name", "type": "FULL_NAME", "isActive": true},
                {"name": "opportunities", "label": "Opportunities", "type": "RELATION", "relation": {
                    "type": "ONE_TO_MANY",
                    "targetObjectMetadata": {
                        "id": "opportunity-object",
                        "nameSingular": "opportunity",
                        "namePlural": "opportunities",
                        "fieldsList": [
                            {"name": "id", "label": "ID", "type": "UUID"},
                            {"name": "name", "label": "Name", "type": "TEXT"}
                        ]
                    }
                }}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn the_preview_selection_asks_for_child_records_and_the_commit_one_does_not() {
        let object = people_object_with_children();
        let records = vec![json!({"id": "person-a"}), json!({"id": "person-b"})];

        let preview = build_merge_document(&object, &records, "person-a", true).unwrap();
        assert!(preview
            .query
            .contains("opportunities { edges { node { id name } } }"));

        let commit = build_merge_document(&object, &records, "person-a", false).unwrap();
        assert!(!commit.query.contains("opportunities {"));
    }

    #[test]
    fn the_preview_lists_child_records_outside_the_field_grid() {
        let object = people_object_with_children();
        let preview = json!({
            "id": "person-a",
            "name": {"firstName": "Ada", "lastName": "Lovelace"},
            "opportunities": {
                "edges": [
                    {"node": {"id": "opp-1", "name": "Renewal"}},
                    {"node": {"id": "opp-2", "name": "Expansion"}},
                    {"node": {"id": "opp-3", "name": "Greenfield"}}
                ]
            }
        });

        let html = merge_child_effects(&object, &preview)
            .expect("child effects")
            .to_html();
        let nodes = rendered_nodes(&html);
        assert!(nodes
            .iter()
            .any(|node| node.tag == "ul" && node.role.as_deref() == Some("list")));
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.tag == "li" && node.parent_role.as_deref() == Some("list"))
                .count(),
            1
        );
        assert!(html.contains("Opportunities (3)"));
        assert!(html.contains("Renewal, Expansion, Greenfield"));
        let empty_children = merge_child_effects(
            &object,
            &json!({ "id": "person-a", "opportunities": { "edges": [] } }),
        )
        .expect("child section without edges")
        .to_html();
        assert!(empty_children.contains("None"));
        assert!(merge_child_effects(&people_object(), &json!({"id": "person-a"})).is_none());

        let grid = merge_preview_table(&object, &preview, &[json!({"id": "person-a"})]).to_html();
        assert!(!grid.contains("Renewal"));
        assert!(!grid.contains("[object"));
    }

    #[test]
    fn survivor_route_renders_the_record_show_page_not_the_index() {
        let objects = vec![people_object()];
        let survivor = crate::command_menu::context_for_path(
            &merged_record_path("person", "person-1"),
            &objects,
        );
        assert_eq!(survivor.page_type, CommandMenuPageType::Record);
        assert_eq!(survivor.core_object_name.as_deref(), Some("person"));
        assert_eq!(survivor.selected_record_ids, vec!["person-1".to_string()]);
        assert!(!survivor.is_in_side_panel);

        let index_route =
            crate::command_menu::context_for_path("/objects/people/person-1", &objects);
        assert_eq!(index_route.page_type, CommandMenuPageType::Index);
        assert!(index_route.selected_record_ids.is_empty());
    }

    #[test]
    fn rendered_merge_preview_has_a_complete_accessible_table_tree() {
        let object = people_object();
        let records = vec![
            json!({"id": "person-a", "name": {"firstName": "Ada", "lastName": "Lovelace"}}),
            json!({"id": "person-b", "name": {"firstName": "Grace", "lastName": "Hopper"}}),
        ];
        let preview = json!({
            "id": "person-a",
            "name": {"firstName": "Ada", "lastName": "Lovelace"},
            "jobTitle": "Mathematician"
        });
        let html = merge_preview_table(&object, &preview, &records).to_html();
        let nodes = rendered_nodes(&html);
        let table = nodes
            .iter()
            .find(|node| node.role.as_deref() == Some("table"))
            .expect("rendered preview table");
        let fields = merge_fields(&object);

        assert_eq!(table.tag, "div");
        assert_eq!(table.attribute("aria-label"), Some("Merge preview"));
        assert_eq!(table.attribute("aria-colcount"), Some("4"));
        assert_eq!(table.attribute("aria-rowcount"), Some("3"));
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.role.as_deref() == Some("row")
                    && node.parent_role.as_deref() == Some("table"))
                .count(),
            fields.len() + 1
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.role.as_deref() == Some("columnheader")
                    && node.parent_role.as_deref() == Some("row"))
                .count(),
            records.len() + 2
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.role.as_deref() == Some("rowheader")
                    && node.parent_role.as_deref() == Some("row"))
                .count(),
            fields.len()
        );
        assert_eq!(
            nodes
                .iter()
                .filter(|node| node.role.as_deref() == Some("cell")
                    && node.parent_role.as_deref() == Some("row"))
                .count(),
            fields.len() * (records.len() + 1)
        );
    }

    #[test]
    fn preview_requires_confirmation_before_the_merge_can_start() {
        let state =
            transition(&MergeStage::SelectRecords, MergeEvent::ContinueSelection(2)).unwrap();
        let state = transition(&state, MergeEvent::BeginPreview).unwrap();
        let state = transition(&state, MergeEvent::PreviewReady).unwrap();

        assert_eq!(state, MergeStage::PreviewReady);
        assert!(transition(&state, MergeEvent::ConfirmMerge).is_none());
        let state = transition(&state, MergeEvent::AskConfirmation).unwrap();
        assert_eq!(state, MergeStage::Confirming);
        assert_eq!(
            transition(&state, MergeEvent::ConfirmMerge),
            Some(MergeStage::Merging)
        );
        assert_eq!(
            transition(
                &MergeStage::Merging,
                MergeEvent::MergeSucceeded("person-a".to_string())
            ),
            Some(MergeStage::Succeeded("person-a".to_string()))
        );
    }

    #[test]
    fn preview_and_merge_errors_keep_the_flow_out_of_success_and_allow_recovery() {
        let preview_error = transition(
            &MergeStage::Previewing,
            MergeEvent::PreviewFailed("network error".to_string()),
        )
        .unwrap();
        assert_eq!(
            preview_error,
            MergeStage::PreviewFailed("network error".to_string())
        );
        assert_eq!(
            transition(&preview_error, MergeEvent::RetryPreview),
            Some(MergeStage::Previewing)
        );
        assert!(transition(&preview_error, MergeEvent::AskConfirmation).is_none());

        let merge_error = transition(
            &MergeStage::Merging,
            MergeEvent::MergeFailed("permission denied".to_string()),
        )
        .unwrap();
        assert_eq!(
            merge_error,
            MergeStage::MergeFailed("permission denied".to_string())
        );
        assert_eq!(
            transition(&merge_error, MergeEvent::RetryMerge),
            Some(MergeStage::Confirming)
        );
        assert!(transition(
            &merge_error,
            MergeEvent::MergeSucceeded("person-a".to_string())
        )
        .is_none());
    }

    #[test]
    fn the_record_permissions_query_rides_the_metadata_plane() {
        let targets = vec![serde_json::json!({
            "objectMetadataId": "person-id",
            "recordId": "record-id"
        })];
        let options = record_permissions_request_options(targets.clone(), "token");
        assert_eq!(options.endpoint, Endpoint::Metadata);
        assert_eq!(
            options.variables.unwrap(),
            serde_json::json!({"targets": targets})
        );
        assert_eq!(options.bearer_token.as_deref(), Some("token"));
    }
}
