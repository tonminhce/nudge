use std::collections::HashMap;

use front_core::client::GraphQLClient;
use front_core::metadata_store::RecordViewMetadata;
use front_core::page_title::record_show_title;
use front_core::projection::FieldMetadata;
use front_core::projection::ObjectMetadata;
use front_core::record_fields::create_default_value;
use front_core::record_fields::editable_fields;
use front_core::record_fields::field_label;
use front_core::record_fields::show_fields;
use front_ui::icons::Icon;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use leptos_router::hooks::use_query_map;
use serde_json::Map;
use serde_json::Value;

use crate::app::AuthState;
use crate::app::WorkspaceAccess;
#[cfg(target_arch = "wasm32")]
use crate::file_field::abort_all_uploads;
#[cfg(target_arch = "wasm32")]
use crate::file_field::abort_uploads_missing_from_draft;
use crate::file_field::FileFieldDisplay;
use crate::file_field::TrackedUpload;
use crate::head::PageTitle;
use crate::record_field_editor::RecordFieldEditor;
use crate::record_merge::fetch_record_permissions;
use crate::record_merge::merged_record_path;
use crate::record_merge::next_merge_refresh_revision;
use crate::record_merge::object_allows_merge;
use crate::record_merge::record_allows_merge_permissions;
use crate::record_merge::record_with_permissions;
use crate::record_merge::RecordMergeDialog;
use crate::record_views::display_record_field;
use crate::records::load_relation_options;
use crate::records::records_from_response;
use crate::records::update_record;
use crate::records::WorkspaceMetadata;
use crate::side_panel::RecordSidePanel;
use front_ui::tokens::Scheme;

#[path = "pages/core_index.rs"]
pub mod core_index;

#[path = "pages/onboarding.rs"]
pub mod onboarding;

#[path = "pages/utility.rs"]
pub mod utility;

#[component]
pub fn RecordShowPage() -> impl IntoView {
    let params = use_params_map();
    let query = use_query_map();
    let auth = expect_context::<AuthState>();
    let access = expect_context::<WorkspaceAccess>();
    let metadata_cache = expect_context::<WorkspaceMetadata>();
    let record = RwSignal::new(None::<Value>);
    let object = RwSignal::new(None::<ObjectMetadata>);
    let view_metadata = RwSignal::new(None::<RecordViewMetadata>);
    let draft = RwSignal::new(Map::<String, Value>::new());
    let relation_options = RwSignal::new(HashMap::<String, Vec<Value>>::new());
    let loading = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let editing = RwSignal::new(false);
    let show_side_panel = RwSignal::new(false);
    let saving = RwSignal::new(false);
    let pending_uploads = RwSignal::new(0_usize);
    let unattached_files = RwSignal::new(Vec::<TrackedUpload>::new());
    let edit_error = RwSignal::new(None::<String>);
    let duplicates = RwSignal::new(Vec::<Value>::new());
    let duplicates_loading = RwSignal::new(false);
    let duplicates_error = RwSignal::new(None::<String>);
    let duplicates_searched = RwSignal::new(false);
    let record_generation = RwSignal::new(0_usize);
    let duplicate_generation = RwSignal::new(0_usize);
    let relation_generation = RwSignal::new(0_usize);
    let merge_open = RwSignal::new(false);
    let merge_reload = RwSignal::new(0_usize);
    let merge_permission_generation = RwSignal::new(0_usize);
    let merge_permission =
        RwSignal::new(None::<front_core::access_context::RecordAccessPermissions>);
    let merge_permission_loading = RwSignal::new(false);
    let navigate = StoredValue::new_local(use_navigate());

    Effect::new(move |_| {
        let _ = metadata_cache.revision.get();
        let _ = merge_reload.get();
        let singular = params.get().get("singular").unwrap_or_default();
        let id = params.get().get("id").unwrap_or_default();
        record_generation.set(record_generation.get_untracked() + 1);
        duplicate_generation.set(duplicate_generation.get_untracked() + 1);
        relation_generation.set(relation_generation.get_untracked() + 1);
        let generation = record_generation.get_untracked();
        duplicates.set(Vec::new());
        duplicates_loading.set(false);
        duplicates_error.set(None);
        duplicates_searched.set(false);
        editing.set(false);
        saving.set(false);
        edit_error.set(None);
        pending_uploads.set(0);
        #[cfg(target_arch = "wasm32")]
        abort_all_uploads(unattached_files, auth.token.get_untracked());
        record.set(None);
        object.set(None);
        view_metadata.set(None);
        draft.set(Map::new());
        relation_options.set(HashMap::new());
        let Some(token) = auth.token.get() else {
            return;
        };
        loading.set(true);
        error.set(None);
        let metadata_cache = metadata_cache.clone();
        crate::app::spawn_scoped(async move {
            let result = async {
                let metadata = metadata_cache.load(&token).await?;
                let object = metadata
                    .objects
                    .into_iter()
                    .find(|object| object.name_singular == singular)
                    .ok_or_else(|| format!("Object '{singular}' was not found"))?;
                let document = front_core::query_builder::find_many_query(
                    &object,
                    front_core::query_builder::FindManyArgs {
                        limit: Some(1),
                        filter: Some(serde_json::json!({"id": {"eq": id}})),
                        depth: 1,
                        ..Default::default()
                    },
                )
                .map_err(|error| error.to_string())?;
                let response = front_core::client::BrowserGraphQLClient::new()
                    .execute_data(
                        &crate::app::server_url(),
                        &document.query,
                        front_core::client::RequestOptions::new(front_core::client::Endpoint::Core)
                            .variables(Value::Object(document.variables))
                            .bearer_token(token),
                    )
                    .await
                    .map_err(|error| error.to_string())?;
                let records = records_from_response(&response, &object.name_plural);
                Ok::<_, String>((object, metadata.view_metadata, records.into_iter().next()))
            }
            .await;
            if record_generation.get_untracked() != generation {
                return;
            }
            match result {
                Ok((found_object, found_view_metadata, Some(found))) => {
                    draft.set(record_draft(&found, &found_object));
                    object.set(Some(found_object));
                    view_metadata.set(Some(found_view_metadata));
                    record.set(Some(found));
                    loading.set(false);
                }
                Ok(_) => {
                    error.set(Some("Record not found".to_string()));
                    loading.set(false);
                }
                Err(message) => {
                    error.set(Some(message));
                    loading.set(false);
                }
            }
        });
    });

    Effect::new(move |_| {
        let Some(current_record) = record.get() else {
            merge_permission_generation.update(|generation| *generation += 1);
            merge_permission.set(None);
            merge_permission_loading.set(false);
            return;
        };
        let Some(current_object) = object.get() else {
            return;
        };
        let Some(token) = auth.token.get() else {
            return;
        };
        merge_permission.set(None);
        merge_permission_loading.set(true);
        merge_permission_generation.update(|generation| *generation += 1);
        let generation = merge_permission_generation.get_untracked();
        crate::app::spawn_scoped(async move {
            let result = fetch_record_permissions(
                &token,
                &current_object,
                std::slice::from_ref(&current_record),
            )
            .await;
            if merge_permission_generation.get_untracked() != generation {
                return;
            }
            merge_permission_loading.set(false);
            let record_id = current_record["id"].as_str().unwrap_or_default();
            merge_permission.set(
                result
                    .ok()
                    .and_then(|permissions| permissions.get(record_id).copied()),
            );
        });
    });

    let start_edit = move || {
        let Some(current) = record.get_untracked() else {
            return;
        };
        let Some(current_object) = object.get_untracked() else {
            return;
        };
        draft.set(record_draft(&current, &current_object));
        editing.set(true);
        edit_error.set(None);
        pending_uploads.set(0);
        #[cfg(target_arch = "wasm32")]
        abort_all_uploads(unattached_files, auth.token.get_untracked());
        relation_options.set(HashMap::new());
        relation_generation.set(relation_generation.get_untracked() + 1);
        let generation = relation_generation.get_untracked();
        let requested_record_generation = record_generation.get_untracked();
        let Some(token) = auth.token.get_untracked() else {
            return;
        };
        crate::app::spawn_scoped(async move {
            let result = load_relation_options(&token, &current_object).await;
            if relation_generation.get_untracked() != generation
                || record_generation.get_untracked() != requested_record_generation
            {
                return;
            }
            match result {
                Ok(options) => relation_options.set(options),
                Err(message) => edit_error.set(Some(message)),
            }
        });
    };

    Effect::new(move || {
        let query = query.get();
        if query.get("edit").as_deref() == Some("1") && object.get().is_some() {
            start_edit();
        }
    });

    let save_edit = move || {
        if pending_uploads.get_untracked() > 0 {
            edit_error.set(Some(String::from(
                "Wait for file uploads to finish before saving this record.",
            )));
            return;
        }
        let Some(token) = auth.token.get() else {
            return;
        };
        let Some(current_object) = object.get() else {
            return;
        };
        let Some(current_record) = record.get() else {
            return;
        };
        let id = current_record["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let current_draft = draft.get_untracked();
        let options = relation_options.get_untracked();
        let fields = editable_fields(&current_object)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        let data = update_payload(&fields, &current_draft);
        let generation = record_generation.get_untracked();
        saving.set(true);
        edit_error.set(None);
        crate::app::spawn_scoped(async move {
            match update_record(&token, &current_object, &id, data).await {
                Ok(updated) => {
                    if record_generation.get_untracked() != generation {
                        return;
                    }
                    duplicate_generation.set(duplicate_generation.get_untracked() + 1);
                    duplicates.set(Vec::new());
                    duplicates_loading.set(false);
                    duplicates_error.set(None);
                    duplicates_searched.set(false);
                    record.set(Some(merge_record_update(
                        &current_record,
                        &updated,
                        &current_draft,
                        &fields,
                        &options,
                    )));
                    saving.set(false);
                    editing.set(false);
                    unattached_files.set(Vec::new());
                }
                Err(message) => {
                    if record_generation.get_untracked() != generation {
                        return;
                    }
                    saving.set(false);
                    edit_error.set(Some(message));
                    #[cfg(target_arch = "wasm32")]
                    abort_uploads_missing_from_draft(
                        unattached_files,
                        &current_draft,
                        Some(token.clone()),
                    );
                }
            }
        });
    };

    let find_duplicates = move || {
        if loading.get_untracked() || duplicates_loading.get_untracked() {
            return;
        }
        let Some(token) = auth.token.get_untracked() else {
            return;
        };
        let Some(current_object) = object.get_untracked() else {
            return;
        };
        let Some(current_record) = record.get_untracked() else {
            return;
        };
        if current_object.duplicate_criteria.is_none() {
            return;
        }
        let id = current_record["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let requested_singular = current_object.name_singular.clone();
        let requested_record_generation = record_generation.get_untracked();
        duplicate_generation.set(duplicate_generation.get_untracked() + 1);
        let generation = duplicate_generation.get_untracked();
        duplicates.set(Vec::new());
        duplicates_searched.set(false);
        duplicates_loading.set(true);
        duplicates_error.set(None);
        crate::app::spawn_scoped(async move {
            let result = async {
                let document = front_core::query_builder::find_duplicates_query(
                    &current_object,
                    vec![id.clone()],
                )
                .map_err(|error| error.to_string())?;
                let response = front_core::client::BrowserGraphQLClient::new()
                    .execute_data(
                        &crate::app::server_url(),
                        &document.query,
                        front_core::client::RequestOptions::new(front_core::client::Endpoint::Core)
                            .variables(Value::Object(document.variables))
                            .bearer_token(token),
                    )
                    .await
                    .map_err(|error| error.to_string())?;
                Ok::<_, String>(
                    response[format!("{}Duplicates", current_object.name_singular).as_str()]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .flat_map(|connection| connection["edges"].as_array().into_iter().flatten())
                        .filter_map(|edge| edge.get("node"))
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            }
            .await;
            let current_id = record
                .get_untracked()
                .and_then(|record| record["id"].as_str().map(str::to_string));
            if duplicate_generation.get_untracked() != generation
                || record_generation.get_untracked() != requested_record_generation
                || current_id.as_deref() != Some(id.as_str())
                || object
                    .get_untracked()
                    .is_none_or(|object| object.name_singular != requested_singular)
            {
                return;
            }
            duplicates_searched.set(true);
            match result {
                Ok(found) => {
                    duplicates.set(found);
                    duplicates_loading.set(false);
                }
                Err(message) => {
                    duplicates.set(Vec::new());
                    duplicates_loading.set(false);
                    duplicates_error.set(Some(message));
                }
            }
        });
    };

    let can_edit = move || {
        object
            .get()
            .is_some_and(|object| !editable_fields(&object).is_empty())
    };
    let merge_object = Signal::derive(move || object.get());
    let initial_merge_records =
        Signal::derive(move || match (record.get(), merge_permission.get()) {
            (Some(record), Some(permissions)) => {
                vec![record_with_permissions(record, permissions)]
            }
            (Some(record), None) => vec![record],
            (None, _) => Vec::new(),
        });
    let merge_access = access.clone();
    let can_merge_record = Memo::new(move |_| {
        let (Some(object), Some(record), Some(record_permissions)) =
            (object.get(), record.get(), merge_permission.get())
        else {
            return false;
        };
        !merge_permission_loading.get()
            && object_allows_merge(&merge_access.permissions.get(), &object)
            && record_allows_merge_permissions(record_permissions)
            && record["deletedAt"].is_null()
    });
    let merge_open_signal = merge_open;
    let merge_reload_signal = merge_reload;
    let merge_object_for_success = object;
    let success_navigate = navigate;
    let on_merge_success = Callback::new(move |record_id: String| {
        merge_reload_signal
            .update(|generation| *generation = next_merge_refresh_revision(*generation));
        if let Some(object) = merge_object_for_success.get_untracked() {
            let path = merged_record_path(&object.name_singular, &record_id);
            success_navigate.with_value(|navigate| navigate(&path, Default::default()));
        }
    });
    let merged_navigate = navigate;
    let merged_object = object;
    let on_open_merged = Callback::new(move |record_id: String| {
        merge_open_signal.set(false);
        if let Some(object) = merged_object.get_untracked() {
            let path = merged_record_path(&object.name_singular, &record_id);
            merged_navigate.with_value(|navigate| navigate(&path, Default::default()));
        }
    });

    view! {
        <div class="record-show">
            {move || object.get().map(|object| {
                let label = object.label_singular.clone();
                view! {
                    <PageTitle title=move || {
                        let name = record.get().map(|record| record_title(&record, &object)).unwrap_or_default();
                        record_show_title(&name, &label)
                    } />
                }
            })}
            <header class="record-show-header">
                {move || object.get().map(|object| {
                    let plural = object.label_plural.clone();
                    let href = format!("/objects/{}", object.name_plural);
                    view! {
                        <A href=href attr:class="breadcrumb">{plural}</A>
                        <span>" / "</span>
                        <h1>{move || record.get().map(|record| record_title(&record, &object)).unwrap_or_default()}</h1>
                    }
                })}
                <button class="t-button" data-variant="outline" data-color="neutral" data-size="md"
                    aria-label="Open record details" on:click=move |_| show_side_panel.set(!show_side_panel.get())>
                    <Icon name="layout-sidebar-right" size=16 />
                </button>
                <Show when=can_edit fallback=|| view! { <span /> }>
                    <button class="t-button" data-variant="outline" data-color="neutral" data-size="md"
                        on:click=move |_| start_edit()>"Edit"</button>
                </Show>
                <Show when=move || can_merge_record.get() fallback=|| view! { <span /> }>
                    <button
                        class="t-button"
                        data-variant="outline"
                        data-color="neutral"
                        data-size="md"
                        disabled=move || loading.get() || merge_permission_loading.get()
                        on:click=move |_| merge_open.set(true)
                    >
                        "Merge with another record"
                    </button>
                </Show>
                <Show when=move || object.get().and_then(|object| object.duplicate_criteria).is_some() fallback=|| view! { <span /> }>
                    <button class="t-button" data-variant="outline" data-color="neutral" data-size="md"
                        on:click=move |_| find_duplicates() disabled=move || loading.get() || duplicates_loading.get()>
                        {move || if duplicates_loading.get() {
                            "Finding duplicates...".to_string()
                        } else {
                            object.get().map(|object| format!("Find duplicate {}", object.label_singular)).unwrap_or_else(|| String::from("Find duplicates"))
                        }}
                    </button>
                </Show>
            </header>
            {move || error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
            <Show
                when=move || !loading.get() && record.get().is_some()
                fallback=move || view! {
                    <div class="record-loading">
                        {move || if loading.get() { "Loading record..." } else { "Record not found" }}
                    </div>
                }
            >
                {move || {
                    let Some(current_record) = record.get() else {
                        return view! { <span /> }.into_any();
                    };
                    let Some(current_object) = object.get() else {
                        return view! { <span /> }.into_any();
                    };
                    let Some(current_view_metadata) = view_metadata.get() else {
                        return view! { <span /> }.into_any();
                    };
                    let fields = show_fields(&current_object, &current_view_metadata)
                        .into_iter()
                        .cloned()
                        .collect::<Vec<_>>();
                    let title = record_title(&current_record, &current_object);
                    let current_record = StoredValue::new(current_record);
                    let current_object = StoredValue::new(current_object);
                    let duplicate_label = RwSignal::new(
                        current_object.with_value(|object| object.label_singular.clone()),
                    );
                    let title = RwSignal::new(title);
                    view! {
                        <section class="record-show-card">
                            <h2>{title.get()}</h2>
                            <dl class="record-details">
                                <For each=move || fields.clone() key=|field| field.name.clone() let(field)>
                                    <dt>{field_label(&field).to_string()}</dt>
                                    <dd>{move || {
                                        if field.field_type == "FILES" {
                                            let value = current_record.with_value(|record| record.get(&field.name).cloned().unwrap_or(Value::Null));
                                            view! { <FileFieldDisplay value=value /> }.into_any()
                                        } else {
                                            view! { <span>{current_record.with_value(|record| display_record_field(record, &field))}</span> }.into_any()
                                        }
                                    }}</dd>
                                </For>
                            </dl>
                            <Show when=move || duplicates_loading.get() || duplicates_searched.get() || duplicates_error.get().is_some() || !duplicates.get().is_empty() fallback=|| view! { <span /> }>
                                <section class="record-duplicates" aria-live="polite">
                                    <h3>{move || format!("{} duplicates", duplicate_label.get())}</h3>
                                    {move || if duplicates_loading.get() {
                                        view! { <div class="record-loading">"Finding duplicates..."</div> }.into_any()
                                    } else if let Some(message) = duplicates_error.get() {
                                        view! { <div class="record-error" role="alert">{message}</div> }.into_any()
                                    } else if duplicates.get().is_empty() {
                                        view! { <div class="record-duplicates-empty">{move || format!("No duplicate {} found", duplicate_label.get())}</div> }.into_any()
                                    } else {
                                        view! {
                                            <div class="record-duplicates-list">
                                                <For each=move || duplicates.get() key=|record| record["id"].as_str().unwrap_or_default().to_string() let(duplicate)>
                                                    <A href=format!("/object/{}/{}", current_object.with_value(|object| object.name_singular.clone()), duplicate["id"].as_str().unwrap_or_default())>
                                                        {current_object.with_value(|object| record_title(&duplicate, object))}
                                                    </A>
                                                </For>
                                            </div>
                                        }.into_any()
                                    }}
                                </section>
                            </Show>
                            <Show when=move || editing.get() fallback=|| view! { <span /> }>
                                <form class="record-edit-form" on:submit=move |event| {
                                    event.prevent_default();
                                    save_edit();
                                } on:keydown=move |event| {
                                    if event.key() == "Enter" && (event.meta_key() || event.ctrl_key()) {
                                        event.prevent_default();
                                        save_edit();
                                    }
                                }>
                                    {move || object.get().map(|object| {
                                        let fields = editable_fields(&object).into_iter().cloned().collect::<Vec<_>>();
                                        view! {
                                            <For each=move || fields.clone() key=|field| field.name.clone() let(field)>
                                                <RecordFieldEditor field=field draft=draft relation_options=relation_options.get() pending_uploads=pending_uploads unattached_files=unattached_files />
                                            </For>
                                        }
                                    })}
                                    {move || edit_error.get().map(|message| view! { <div class="record-error" role="alert">{message}</div> })}
                                    <div class="create-dialog-footer">
                                        <button type="button" class="t-button" data-variant="outline" data-color="neutral" data-size="md"
                                            disabled=move || pending_uploads.get().gt(&0) on:click=move |_| editing.set(false)>"Cancel"</button>
                                        <button type="submit" class="t-button" data-variant="solid" data-color="accent" data-size="md"
                                            disabled=move || saving.get() || (pending_uploads.get() > 0)>
                                            {move || if saving.get() { "Saving..." } else if pending_uploads.get() > 0 { "Uploading..." } else { "Save" }}
                                        </button>
                                    </div>
                                </form>
                            </Show>
                        </section>
                        <RecordSidePanel record=current_record.with_value(Clone::clone) object=current_object.with_value(Clone::clone) view_metadata=current_view_metadata.clone() open=show_side_panel />
                    }.into_any()
                }}
            </Show>
            <RecordMergeDialog
                object=merge_object
                initial_records=initial_merge_records
                open=merge_open
                on_merge_success=on_merge_success
                on_open_merged=on_open_merged
            />
        </div>
    }
}

fn record_title(record: &Value, object: &ObjectMetadata) -> String {
    object
        .label_identifier_field()
        .map(|field| display_record_field(record, field))
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| record["id"].as_str().unwrap_or_default().to_string())
}

fn is_many_to_one(field: &FieldMetadata) -> bool {
    field.field_type == "RELATION"
        && field
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE")
}

fn relation_id_field(field: &FieldMetadata) -> String {
    format!("{}Id", field.name)
}

fn draft_relation_id(draft: &Map<String, Value>, field: &FieldMetadata) -> Value {
    draft
        .get(&relation_id_field(field))
        .or_else(|| {
            draft
                .get(&field.name)
                .and_then(Value::as_object)
                .and_then(|relation| relation.get("id"))
        })
        .cloned()
        .unwrap_or(Value::Null)
}

fn record_draft(record: &Value, object: &ObjectMetadata) -> Map<String, Value> {
    let mut draft = record.as_object().cloned().unwrap_or_default();
    for field in editable_fields(object) {
        if is_many_to_one(field) {
            let id = draft_relation_id(&draft, field);
            draft.entry(relation_id_field(field)).or_insert(id);
        } else {
            draft
                .entry(field.name.clone())
                .or_insert_with(|| create_default_value(field).unwrap_or(Value::Null));
        }
    }
    draft
}

fn update_payload(fields: &[FieldMetadata], draft: &Map<String, Value>) -> Value {
    let mut data = Map::new();
    for field in fields {
        if is_many_to_one(field) {
            data.insert(relation_id_field(field), draft_relation_id(draft, field));
        } else {
            let value = draft
                .get(&field.name)
                .cloned()
                .unwrap_or_else(|| create_default_value(field).unwrap_or(Value::Null));
            data.insert(
                field.name.clone(),
                if field.field_type == "FILES" {
                    front_core::file_upload::sanitize_files_field_value(&value)
                } else {
                    value
                },
            );
        }
    }
    Value::Object(data)
}

fn merge_record_update(
    current: &Value,
    updated: &Value,
    draft: &Map<String, Value>,
    fields: &[FieldMetadata],
    relation_options: &HashMap<String, Vec<Value>>,
) -> Value {
    let mut merged = current.as_object().cloned().unwrap_or_default();
    if let Some(fields) = updated.as_object() {
        for (field, value) in fields {
            merged.insert(field.clone(), value.clone());
        }
    }
    for field in fields {
        if is_many_to_one(field) {
            let id = draft_relation_id(draft, field);
            let relation = id.as_str().and_then(|id| {
                relation_options
                    .get(&field.name)
                    .and_then(|options| {
                        options
                            .iter()
                            .find(|option| option["id"].as_str() == Some(id))
                            .cloned()
                    })
                    .or_else(|| {
                        draft
                            .get(&field.name)
                            .filter(|relation| relation["id"].as_str() == Some(id))
                            .cloned()
                    })
            });
            merged.insert(relation_id_field(field), id);
            merged.insert(field.name.clone(), relation.unwrap_or(Value::Null));
        } else if field.field_type == "FILES" {
            if let Some(value) = updated.get(&field.name).or_else(|| draft.get(&field.name)) {
                merged.insert(field.name.clone(), value.clone());
            }
        } else if let Some(value) = draft.get(&field.name) {
            merged.insert(field.name.clone(), value.clone());
        }
    }
    Value::Object(merged)
}

#[component]
pub fn StubPage(title: &'static str) -> impl IntoView {
    view! {
        <div class="stub-page">
            <h1>{title}</h1>
            <p>"This route is reserved by the Nudge-compatible application router."</p>
        </div>
    }
}

#[component]
pub fn NotFoundPage() -> impl IntoView {
    view! {
        <PageTitle title="Page Not Found | Nudge" />
        <NotFoundOverlay />
    }
}

#[component]
fn NotFoundOverlay() -> impl IntoView {
    let theme = expect_context::<RwSignal<Scheme>>();
    let background = move || match theme.get() {
        Scheme::Dark => "/images/placeholders/dark-background/404_bg.png",
        Scheme::Light => "/images/placeholders/background/404_bg.png",
    };
    let moving = move || match theme.get() {
        Scheme::Dark => "/images/placeholders/dark-moving-image/404.png",
        Scheme::Light => "/images/placeholders/moving-image/404.png",
    };
    view! {
        <div class="not-found-overlay">
            <div class="not-found-card">
                <div class="not-found-placeholder">
                    <img class="not-found-placeholder-bg" src=background alt="" />
                    <img class="not-found-placeholder-moving" src=moving alt="" />
                </div>
                <div class="not-found-text">
                    <div class="not-found-title">"Off the beaten path"</div>
                    <div class="not-found-description">
                        "The page you're seeking is either gone or never was. Let's get you back on track"
                    </div>
                </div>
                <a href="/" class="not-found-action">"Back to content"</a>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn custom_object() -> ObjectMetadata {
        serde_json::from_value(json!({
            "id": "custom-object",
            "nameSingular": "custom",
            "namePlural": "customs",
            "labelSingular": "Custom record",
            "labelPlural": "Custom records",
            "labelIdentifierFieldMetadataId": "title-id",
            "duplicateCriteria": [{"title": "ASC"}],
            "fieldsList": [
                {"id": "title-id", "name": "title", "label": "Custom title", "type": "TEXT", "isActive": true},
                {"id": "stage-id", "name": "stage", "label": "Stage", "type": "SELECT", "isActive": true, "options": [{"value": "new", "label": "New"}]},
                {"id": "payload-id", "name": "payload", "label": "Payload", "type": "RAW_JSON", "isActive": true},
                {"id": "owner-id", "name": "owner", "label": "Owner", "type": "RELATION", "isActive": true, "relation": {
                    "type": "MANY_TO_ONE",
                    "targetObjectMetadata": {
                        "id": "person-object",
                        "nameSingular": "person",
                        "namePlural": "people",
                        "labelIdentifierFieldMetadataId": "person-title-id",
                        "fieldsList": [{"id": "person-title-id", "name": "title", "label": "Title", "type": "TEXT", "isActive": true}]
                    }
                }},
                {"id": "created-id", "name": "createdAt", "label": "Created at", "type": "DATE_TIME", "isActive": true, "isSystem": true}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn custom_title_and_details_follow_metadata() {
        let object = custom_object();
        let record = json!({"id": "custom-1", "title": "Metadata title", "name": "Wrong title", "stage": "new"});
        assert_eq!(record_title(&record, &object), "Metadata title");
        let fields = show_fields(&object, &RecordViewMetadata::default())
            .into_iter()
            .map(|field| field.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(fields, vec!["title", "owner", "payload", "stage"]);
    }

    #[test]
    fn generic_update_payload_uses_relation_ids_without_inventing_name() {
        let object = custom_object();
        let fields = editable_fields(&object)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        let draft = Map::from_iter([
            (String::from("title"), json!("Edited title")),
            (String::from("payload"), json!({"enabled": true})),
            (String::from("ownerId"), json!("person-2")),
            (
                String::from("owner"),
                json!({"id": "person-2", "title": "Grace"}),
            ),
        ]);
        let payload = update_payload(&fields, &draft);
        assert_eq!(payload["title"], "Edited title");
        assert!(payload["payload"]["enabled"].as_bool().unwrap_or(false));
        assert_eq!(payload["ownerId"], "person-2");
        assert!(payload.get("owner").is_none());
        assert!(payload.get("name").is_none());
    }

    #[test]
    fn file_attachment_update_payload_preserves_existing_values_and_clears_removed_files() {
        let attachments = FieldMetadata {
            id: String::from("attachments-id"),
            name: String::from("attachments"),
            label: String::from("Attachments"),
            field_type: String::from("FILES"),
            is_active: true,
            is_ui_editable: true,
            ..Default::default()
        };
        let values = json!([{
            "fileId": "file-1",
            "label": "contract.pdf",
            "extension": "pdf",
            "url": "/file/files-field/file-1"
        }]);
        let draft = Map::from_iter([(String::from("attachments"), values.clone())]);

        assert_eq!(
            update_payload(std::slice::from_ref(&attachments), &draft),
            json!({"attachments": [{"fileId": "file-1", "label": "contract.pdf"}]})
        );
        assert_eq!(
            update_payload(
                &[attachments],
                &Map::from_iter([(String::from("attachments"), json!([]))])
            ),
            json!({"attachments": []})
        );
    }

    #[test]
    fn record_update_uses_the_freshly_signed_file_urls_from_the_server() {
        let attachments = FieldMetadata {
            id: String::from("attachments-id"),
            name: String::from("attachments"),
            label: String::from("Attachments"),
            field_type: String::from("FILES"),
            is_active: true,
            is_ui_editable: true,
            ..Default::default()
        };
        let current = json!({"id": "custom-1", "attachments": [{"fileId": "file-1", "label": "contract.pdf", "url": "/file/files-field/file-1?revision=old"}]});
        let draft = Map::from_iter([(
            String::from("attachments"),
            json!([{"fileId": "file-1", "label": "contract.pdf", "url": "/file/files-field/file-1?revision=old"}]),
        )]);
        let updated = json!({"attachments": [{"fileId": "file-1", "label": "contract.pdf", "url": "/file/files-field/file-1?revision=fresh"}]});

        let record =
            merge_record_update(&current, &updated, &draft, &[attachments], &HashMap::new());

        assert_eq!(
            record["attachments"][0]["url"],
            "/file/files-field/file-1?revision=fresh"
        );
    }

    #[test]
    fn record_update_preserves_identity_timestamps_and_relation_edits() {
        let object = custom_object();
        let fields = editable_fields(&object)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        let current = json!({
            "id": "custom-1",
            "createdAt": "2026-11-27T09:00:00.000Z",
            "updatedAt": "2026-11-27T09:00:00.000Z",
            "title": "Old title",
            "ownerId": "person-1",
            "owner": {"id": "person-1", "title": "Ada"}
        });
        let updated = json!({"title": "Server title", "updatedAt": "2026-11-28T10:00:00.000Z"});
        let owner = json!({"id": "person-2", "title": "Grace"});
        let draft = Map::from_iter([
            (String::from("title"), json!("Edited title")),
            (String::from("ownerId"), json!("person-2")),
            (String::from("owner"), owner.clone()),
        ]);
        let options = HashMap::from([(String::from("owner"), vec![owner.clone()])]);
        let record = merge_record_update(&current, &updated, &draft, &fields, &options);
        assert_eq!(record["id"], "custom-1");
        assert_eq!(record["createdAt"], "2026-11-27T09:00:00.000Z");
        assert_eq!(record["updatedAt"], "2026-11-28T10:00:00.000Z");
        assert_eq!(record["title"], "Edited title");
        assert_eq!(record["ownerId"], "person-2");
        assert_eq!(record["owner"], owner);
    }

    #[test]
    fn record_update_can_clear_a_relation() {
        let object = custom_object();
        let fields = editable_fields(&object)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        let current = json!({"id": "custom-1", "title": "Title", "ownerId": "person-1", "owner": {"id": "person-1"}});
        let draft = Map::from_iter([
            (String::from("title"), json!("Title")),
            (String::from("ownerId"), Value::Null),
            (String::from("owner"), Value::Null),
        ]);
        let record = merge_record_update(&current, &json!({}), &draft, &fields, &HashMap::new());
        assert!(record["ownerId"].is_null());
        assert!(record["owner"].is_null());
        assert_eq!(record["id"], "custom-1");
    }

    fn render_themed(make: impl FnOnce() -> AnyView, scheme: Scheme) -> String {
        Owner::default().with(|| {
            provide_context(RwSignal::new(scheme));
            make().into_view().to_html()
        })
    }

    #[test]
    fn not_found_renders_the_reference_overlay_card_dark() {
        let out = render_themed(|| NotFoundOverlay().into_any(), Scheme::Dark);
        assert!(out.contains("not-found-overlay"), "{out}");
        assert!(out.contains("not-found-placeholder"), "{out}");
        assert!(
            out.contains("/images/placeholders/dark-background/404_bg.png"),
            "{out}"
        );
        assert!(
            out.contains("/images/placeholders/dark-moving-image/404.png"),
            "{out}"
        );
        assert!(out.contains("Off the beaten path"), "{out}");
        assert!(out.contains("not-found-action"), "{out}");
        assert!(out.contains("Back to content"), "{out}");
    }

    #[test]
    fn not_found_swaps_to_light_placeholder_images() {
        let out = render_themed(|| NotFoundOverlay().into_any(), Scheme::Light);
        assert!(
            out.contains("/images/placeholders/background/404_bg.png"),
            "{out}"
        );
        assert!(
            out.contains("/images/placeholders/moving-image/404.png"),
            "{out}"
        );
        assert!(!out.contains("dark-background"), "{out}");
    }

    #[test]
    fn the_overlay_nests_the_reference_card_order() {
        let out = render_themed(|| NotFoundOverlay().into_any(), Scheme::Dark);
        let order = [
            "not-found-overlay",
            "not-found-card",
            "not-found-placeholder",
            "not-found-placeholder-bg",
            "not-found-placeholder-moving",
            "not-found-text",
            "not-found-title",
            "not-found-description",
            "not-found-action",
        ];
        let mut cursor = 0usize;
        for needle in order {
            let at = out[cursor..]
                .find(needle)
                .unwrap_or_else(|| panic!("{needle} missing or out of order in {out}"));
            cursor += at + needle.len();
        }
    }
}
