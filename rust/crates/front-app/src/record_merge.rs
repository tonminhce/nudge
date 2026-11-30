use std::collections::HashSet;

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
use crate::records::load_records;
use crate::records::records_from_response;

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
        (MergeStage::SelectRecords, MergeEvent::ContinueSelection(count)) if count >= 2 => {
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
    let priority_index = ids
        .iter()
        .position(|id| id == priority_record_id)
        .ok_or_else(|| "Choose a selected record to hold conflict priority".to_string())?;
    front_core::query_builder::merge_many_mutation(object, ids, priority_index, dry_run)
        .map_err(|error| error.to_string())
}

fn record_label(record: &Value, object: &ObjectMetadata) -> String {
    object
        .label_identifier_field()
        .map(|field| display_field_value(field, &record[field.name.as_str()]))
        .filter(|label| !label.trim().is_empty())
        .unwrap_or_else(|| record["id"].as_str().unwrap_or_default().to_string())
}

fn merge_fields(object: &ObjectMetadata) -> Vec<FieldMetadata> {
    object
        .fields_list
        .iter()
        .filter(|field| {
            is_field_supported(field)
                && !field.is_system
                && !matches!(field.name.as_str(), "id" | "searchVector" | "position")
        })
        .cloned()
        .collect()
}

fn change_record_selection(selected: &mut Vec<Value>, record: &Value, should_select: bool) {
    let Some(id) = record["id"].as_str() else {
        return;
    };
    if should_select {
        if !selected
            .iter()
            .any(|selected_record| selected_record["id"].as_str() == Some(id))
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

#[component]
pub fn RecordMergeDialog(
    object: Signal<Option<ObjectMetadata>>,
    initial_records: Signal<Vec<Value>>,
    open: RwSignal<bool>,
    on_merge_success: Callback<String>,
    on_open_merged: Callback<String>,
) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let selected_records = RwSignal::new(Vec::<Value>::new());
    let candidate_records = RwSignal::new(Vec::<Value>::new());
    let priority_record_id = RwSignal::new(String::new());
    let preview_record = RwSignal::new(None::<Value>);
    let search_query = RwSignal::new(String::new());
    let searching = RwSignal::new(false);
    let candidate_error = RwSignal::new(None::<String>);
    let stage = RwSignal::new(MergeStage::SelectRecords);
    let operation_generation = RwSignal::new(0_usize);
    let was_open = RwSignal::new(false);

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
            stage.set(if records.len() >= 2 {
                MergeStage::Configure
            } else {
                MergeStage::SelectRecords
            });
            selected_records.set(records);
            candidate_records.set(Vec::new());
            preview_record.set(None);
            search_query.set(String::new());
            candidate_error.set(None);
        } else if !is_open && was_open.get_untracked() {
            operation_generation.update(|generation| *generation += 1);
        }
        was_open.set(is_open);
    });

    let search_action = move || {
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
        let Some(token) = auth.token.get_untracked() else {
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
        operation_generation.update(|generation| *generation += 1);
        let generation = operation_generation.get_untracked();
        searching.set(true);
        candidate_error.set(None);
        candidate_records.set(Vec::new());
        crate::app::spawn_scoped(async move {
            let result = load_records(&token, &object, None, Some(filter), None, 1, false)
                .await
                .map(|response| records_from_response(&response, &object.name_plural));
            if operation_generation.get_untracked() != generation {
                return;
            }
            searching.set(false);
            match result {
                Ok(records) => candidate_records.set(records),
                Err(message) => candidate_error.set(Some(message)),
            }
        });
    };
    let search_action = StoredValue::new_local(search_action);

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
        let priority = priority_record_id.get_untracked();
        let document = match build_merge_document(&object, &records, &priority, true) {
            Ok(document) => document,
            Err(message) => {
                let _ = apply_event(stage, MergeEvent::PreviewFailed(message));
                return;
            }
        };
        let Some(token) = auth.token.get_untracked() else {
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
        crate::app::spawn_scoped(async move {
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
        let priority = priority_record_id.get_untracked();
        let document = match build_merge_document(&object, &records, &priority, false) {
            Ok(document) => document,
            Err(message) => {
                let _ = apply_event(stage, MergeEvent::MergeFailed(message));
                return;
            }
        };
        let Some(token) = auth.token.get_untracked() else {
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
        crate::app::spawn_scoped(async move {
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

    let close_action = move || open.set(false);
    let busy = move || {
        searching.get() || matches!(stage.get(), MergeStage::Previewing | MergeStage::Merging)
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
                open.set(next);
            }
            class="record-merge-modal"
        >
            <div class="record-merge-dialog">
                <Show when=move || matches!(stage.get(), MergeStage::SelectRecords) fallback=|| view! { <span /> }>
                    <section class="merge-step">
                        <h3>"Select records"</h3>
                        <p>"Search for records to include in this merge. The selected records stay in the order you add them."</p>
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
                        <form class="merge-search" on:submit=move |event| {
                            event.prevent_default();
                            search_action.with_value(|search| search());
                        }>
                            <input class="t-input" aria-label="Search records to merge" placeholder="Search records" bind:value=search_query />
                            <button class="t-button" type="submit" data-variant="outline" data-color="neutral" data-size="md" disabled=busy()>
                                {move || if searching.get() { "Searching..." } else { "Search" }}
                            </button>
                        </form>
                        {move || candidate_error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
                        <Show when=move || searching.get() fallback=|| view! { <span /> }>
                            <div class="record-loading">"Searching records..."</div>
                        </Show>
                        <Show when=move || !candidate_records.with(|records| records.is_empty()) && !searching.get() fallback=|| view! { <span /> }>
                            <div class="merge-candidate-list">
                                <For each=move || candidate_records.get() key=|record| record["id"].as_str().unwrap_or_default().to_string() let(candidate)>
                                    {
                                        let candidate_id = candidate["id"].as_str().unwrap_or_default().to_string();
                                        let label_object = object;
                                        let selected_candidate = candidate.clone();
                                        view! {
                                            <label class="merge-candidate">
                                                <input
                                                    type="checkbox"
                                                    checked=move || selected_records.with(|records| records.iter().any(|record| record["id"].as_str() == Some(candidate_id.as_str())))
                                                    disabled=busy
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
                            let records = selected_records.get();
                            let fields = merge_fields(&object);
                            let grid = format!(
                                "grid-template-columns: minmax(140px, 1fr) repeat({}, minmax(140px, 1fr)) minmax(150px, 1.1fr)",
                                records.len()
                            );
                            let preview_label = record_label(&preview, &object);
                            let source_headers = records
                                .iter()
                                .map(|record| {
                                    view! { <span>{record_label(record, &object)}</span> }.into_any()
                                })
                                .collect_view();
                            let preview_rows = fields
                                .iter()
                                .map(|field| {
                                    let source_values = records
                                        .iter()
                                        .map(|record| {
                                            view! {
                                                <span>{format_preview_value(field, record)}</span>
                                            }
                                            .into_any()
                                        })
                                        .collect_view();
                                    let label = field_label(field).to_string();
                                    let result = format_preview_value(field, &preview);
                                    view! {
                                        <div class="merge-preview-row" role="row" style=grid.clone()>
                                            <strong>{label}</strong>
                                            {source_values}
                                            <span class="merge-preview-result">{result}</span>
                                        </div>
                                    }
                                    .into_any()
                                })
                                .collect_view();
                            view! {
                                <div class="merge-preview-table" role="table" aria-label="Merge preview" style=grid.clone()>
                                    <div class="merge-preview-row merge-preview-header" role="row" style=grid.clone()>
                                        <span>"Field"</span>
                                        {source_headers}
                                        <span>{format!("Merged result: {preview_label}")}</span>
                                    </div>
                                    {preview_rows}
                                </div>
                            }.into_any()
                        }}
                    </section>
                </Show>

                {move || match stage.get() {
                    MergeStage::Confirming => view! {
                        <section class="merge-confirmation" role="alertdialog" aria-label="Confirm record merge">
                            <h3>"Confirm merge"</h3>
                            <p>
                                {move || {
                                    let count = selected_records.with(|records| records.len());
                                    let priority = selected_records.with(|records| {
                                        records
                                            .iter()
                                            .find(|record| record["id"].as_str() == Some(priority_record_id.get().as_str()))
                                            .and_then(|record| object.get().map(|object| record_label(record, &object)))
                                            .unwrap_or_default()
                                    });
                                    format!("Merge {count} records and keep {priority}? The other records will be removed, and this cannot be undone.")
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
                                disabled=move || selected_records.with(|records| records.len() < 2) || busy()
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
                                disabled=move || selected_records.with(|records| records.len() < 2) || busy()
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn people_object() -> ObjectMetadata {
        serde_json::from_value(json!({
            "nameSingular": "person",
            "namePlural": "people",
            "labelSingular": "Person",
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
}
