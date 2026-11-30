use front_core::access_context::PermissionFlag;
#[cfg(target_arch = "wasm32")]
use front_core::file_upload::cancel_active_states;
#[cfg(target_arch = "wasm32")]
use front_core::file_upload::files_field_accepts_mime_type;
#[cfg(target_arch = "wasm32")]
use front_core::file_upload::files_field_extension_from_name;
#[cfg(target_arch = "wasm32")]
use front_core::file_upload::files_field_max_values;
#[cfg(target_arch = "wasm32")]
use front_core::file_upload::files_field_value;
#[cfg(target_arch = "wasm32")]
use front_core::file_upload::upload_file_with_progress;
#[cfg(target_arch = "wasm32")]
use front_core::file_upload::validate_files_field_file;
#[cfg(target_arch = "wasm32")]
use front_core::file_upload::FileUploadState;
#[cfg(target_arch = "wasm32")]
use front_core::projection::FieldMetadata;
use leptos::prelude::*;
use serde_json::Map;
use serde_json::Value;
#[cfg(target_arch = "wasm32")]
use std::rc::Rc;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::JsCast;
#[cfg(target_arch = "wasm32")]
use web_sys::AbortController;
#[cfg(target_arch = "wasm32")]
use web_sys::DragEvent;
#[cfg(target_arch = "wasm32")]
use web_sys::Event;
#[cfg(target_arch = "wasm32")]
use web_sys::File;
#[cfg(target_arch = "wasm32")]
use web_sys::FileList;
#[cfg(target_arch = "wasm32")]
use web_sys::HtmlInputElement;

#[cfg(target_arch = "wasm32")]
use crate::app::AuthState;
use crate::app::WorkspaceAccess;

#[cfg(target_arch = "wasm32")]
#[derive(Clone, Debug, PartialEq, Eq)]
struct UploadRow {
    id: u64,
    filename: String,
    state: FileUploadState,
}

type FileUploadCleanupContext = (RwSignal<Vec<String>>, RwSignal<Option<String>>);

#[cfg(target_arch = "wasm32")]
#[component]
pub fn FileFieldEditor(
    field: FieldMetadata,
    draft: RwSignal<Map<String, Value>>,
    pending_uploads: RwSignal<usize>,
) -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let access = expect_context::<WorkspaceAccess>();
    let upload_rows = RwSignal::new(Vec::<UploadRow>::new());
    let temporary_upload_ids = RwSignal::new(Vec::<String>::new());
    let next_upload_id = RwSignal::new(0_u64);
    let is_uploading = RwSignal::new(false);
    let active_upload = RwSignal::new(None::<AbortController>);
    let error = RwSignal::new(None::<String>);
    let is_dragging = RwSignal::new(false);
    let field_name = field.name.clone();
    let display_field_name = field_name.clone();
    let upload_field_name = field_name.clone();
    let field_metadata_id = field.id.clone();
    let max_number_of_values = files_field_max_values(field.settings.as_ref());
    let can_remove = field.is_ui_editable;
    let cleanup_active_upload = active_upload;
    let cleanup_pending_uploads = pending_uploads;
    let cleanup_is_uploading = is_uploading;
    let cleanup_temporary_upload_ids = temporary_upload_ids;
    let cleanup_auth = auth.clone();
    on_cleanup(move || {
        if let Some(controller) = cleanup_active_upload.get_untracked() {
            controller.abort();
            cleanup_active_upload.set(None);
            cleanup_is_uploading.set(false);
            cleanup_pending_uploads.update(|count| *count = count.saturating_sub(1));
        }
        if let Some(token) = cleanup_auth.token.get_untracked() {
            for file_id in cleanup_temporary_upload_ids.get_untracked() {
                spawn_file_upload_cleanup(file_id, token.clone());
            }
        }
    });
    let upload_selected = {
        let access = access.clone();
        Rc::new(move |files: Vec<File>| {
            error.set(None);
            if files.is_empty() {
                return;
            }
            if is_uploading.get_untracked() {
                error.set(Some(String::from(
                    "Wait for the current upload to finish before adding more files.",
                )));
                return;
            }
            if !access
                .permissions
                .get_untracked()
                .allows(PermissionFlag::UploadFile)
            {
                error.set(Some(String::from(
                    "You do not have permission to upload files.",
                )));
                return;
            }
            let Some(token) = auth.token.get_untracked() else {
                error.set(Some(String::from("Sign in before uploading files.")));
                return;
            };

            let current_files = draft
                .get_untracked()
                .get(&upload_field_name)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut reserved_count = current_files.len();
            let mut queued_files = Vec::new();
            for file in files {
                let id = next_upload_id.get_untracked();
                next_upload_id.set(id.saturating_add(1));
                if reserved_count >= max_number_of_values {
                    upload_rows.update(|rows| {
                        rows.push(UploadRow {
                            id,
                            filename: file.name(),
                            state: FileUploadState::Failed(format!(
                                "Cannot attach more than {max_number_of_values} files."
                            )),
                        });
                    });
                    continue;
                }
                if let Err(validation_error) = validate_files_field_file(file.size() as u64) {
                    upload_rows.update(|rows| {
                        rows.push(UploadRow {
                            id,
                            filename: file.name(),
                            state: FileUploadState::Failed(validation_error.to_string()),
                        });
                    });
                    continue;
                }
                if !files_field_accepts_mime_type(&file.type_()) {
                    upload_rows.update(|rows| {
                        rows.push(UploadRow {
                            id,
                            filename: file.name(),
                            state: FileUploadState::Failed(String::from(
                                "This file format is not supported.",
                            )),
                        });
                    });
                    continue;
                }
                reserved_count += 1;
                upload_rows.update(|rows| {
                    rows.push(UploadRow {
                        id,
                        filename: file.name(),
                        state: FileUploadState::Queued,
                    });
                });
                queued_files.push((id, file));
            }

            if queued_files.is_empty() {
                return;
            }

            let controller = match AbortController::new() {
                Ok(controller) => controller,
                Err(_) => {
                    for (id, _) in &queued_files {
                        upload_rows.update(|rows| {
                            if let Some(row) = rows.iter_mut().find(|row| row.id == *id) {
                                row.state.fail(String::from("Could not start file upload."));
                            }
                        });
                    }
                    return;
                }
            };
            let signal = controller.signal();
            active_upload.set(Some(controller.clone()));

            is_uploading.set(true);
            pending_uploads.update(|count| *count += 1);
            let field_name = upload_field_name.clone();
            let field_metadata_id = field_metadata_id.clone();
            let upload_rows = upload_rows;
            let temporary_upload_ids = temporary_upload_ids;
            crate::app::spawn_scoped(async move {
                let client = front_core::client::BrowserGraphQLClient::new();
                for (id, file) in queued_files {
                    if signal.aborted() {
                        upload_rows.update(|rows| {
                            cancel_active_states(rows.iter_mut().map(|row| &mut row.state));
                        });
                        break;
                    }
                    let total = file.size() as u64;
                    upload_rows.update(|rows| {
                        if let Some(row) = rows.iter_mut().find(|row| row.id == id) {
                            row.state.set_progress(0, total);
                        }
                    });
                    let progress_rows = upload_rows;
                    let upload_id = RwSignal::new(None::<String>);
                    let target_file_id = upload_id;
                    let target_upload_ids = temporary_upload_ids;
                    let result = upload_file_with_progress(
                        &client,
                        &crate::app::server_url(),
                        &file,
                        &field_metadata_id,
                        &token,
                        &signal,
                        move |file_id| {
                            target_file_id.set(Some(file_id.clone()));
                            target_upload_ids.update(|ids| {
                                if !ids.contains(&file_id) {
                                    ids.push(file_id);
                                }
                            });
                        },
                        move |loaded, total| {
                            progress_rows.update(|rows| {
                                if let Some(row) = rows.iter_mut().find(|row| row.id == id) {
                                    row.state.set_progress(loaded, total);
                                }
                            });
                        },
                    )
                    .await;
                    match result {
                        Ok(uploaded) => {
                            let extension = files_field_extension_from_name(&file.name());
                            let value = files_field_value(&uploaded, &file.name(), &extension);
                            draft.update(|draft| {
                                let files = draft
                                    .get(&field_name)
                                    .and_then(Value::as_array)
                                    .cloned()
                                    .unwrap_or_default();
                                let mut files = files;
                                files.push(value);
                                draft.insert(field_name.clone(), Value::Array(files));
                            });
                            upload_rows.update(|rows| {
                                if let Some(row) = rows.iter_mut().find(|row| row.id == id) {
                                    row.state.complete();
                                }
                            });
                        }
                        Err(front_core::client::ClientError::Cancelled) => {
                            if let Some(file_id) = upload_id.get_untracked() {
                                let _ = front_core::file_upload::abort_file_upload(
                                    &client,
                                    &crate::app::server_url(),
                                    &file_id,
                                    &token,
                                )
                                .await;
                                temporary_upload_ids.update(|ids| ids.retain(|id| id != &file_id));
                            }
                            upload_rows.update(|rows| {
                                cancel_active_states(rows.iter_mut().map(|row| &mut row.state));
                            });
                            break;
                        }
                        Err(upload_error) => {
                            if let Some(file_id) = upload_id.get_untracked() {
                                let _ = front_core::file_upload::abort_file_upload(
                                    &client,
                                    &crate::app::server_url(),
                                    &file_id,
                                    &token,
                                )
                                .await;
                                temporary_upload_ids.update(|ids| ids.retain(|id| id != &file_id));
                            }
                            upload_rows.update(|rows| {
                                if let Some(row) = rows.iter_mut().find(|row| row.id == id) {
                                    row.state.fail(upload_error.to_string());
                                }
                            });
                        }
                    }
                }
                active_upload.set(None);
                is_uploading.set(false);
                pending_uploads.update(|count| *count = count.saturating_sub(1));
            });
        }) as Rc<dyn Fn(Vec<File>)>
    };
    let upload_on_drop = upload_selected.clone();
    let upload_on_change = upload_selected.clone();

    let files = move || {
        draft
            .get()
            .get(&display_field_name)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .collect::<Vec<_>>()
    };
    let count_field_name = field_name.clone();
    let current_count = move || {
        draft
            .get()
            .get(&count_field_name)
            .and_then(Value::as_array)
            .map_or(0, Vec::len)
    };

    view! {
        <section class="files-field-editor" aria-label="File attachments">
            <div class="files-field-heading">
                <span>{front_core::record_fields::field_label(&field).to_string()}</span>
                <span class="files-field-count">{move || format!("{} / {} files", current_count(), max_number_of_values)}</span>
            </div>
            <div class:files-field-dropzone-active=move || is_dragging.get()
                class="files-field-dropzone"
                on:dragover=move |event: DragEvent| {
                    event.prevent_default();
                    is_dragging.set(true);
                }
                on:dragleave=move |event: DragEvent| {
                    event.prevent_default();
                    is_dragging.set(false);
                }
                on:drop=move |event: DragEvent| {
                    event.prevent_default();
                    is_dragging.set(false);
                    let dropped = event.data_transfer()
                        .and_then(|transfer| transfer.files())
                        .map(file_list_values)
                        .unwrap_or_default();
                    upload_on_drop(dropped);
                }>
                <p>"Drop files here or choose files from your device"</p>
                <span class="files-field-hint">"All file types accepted · up to 1 GiB each"</span>
                <input type="file" multiple accept="*/*" aria-label="Add attachments"
                    disabled=move || is_uploading.get() || !access.permissions.get().allows(PermissionFlag::UploadFile)
                    on:change=move |event: Event| {
                        let input = event.target().and_then(|target| target.dyn_into::<HtmlInputElement>().ok());
                        let selected = files_from_event(&event);
                        if let Some(input) = input {
                            input.set_value("");
                        }
                        upload_on_change(selected);
                    } />
            </div>
            <div class="files-field-items">
                <For each=files key=|(index, file)| file_key(*index, file) let((index, file))>
                    <FileAttachmentItem file=file index=index field_name=field_name.clone() remove=Some(draft) cleanup_temporary=Some((temporary_upload_ids, auth.token)) can_remove=can_remove access=access.clone() />
                </For>
            </div>
            <Show when=move || is_uploading.get() fallback=|| view! { <span /> }>
                <span class="files-field-uploading" role="status">"Uploading files…"</span>
            </Show>
            <div class="files-field-upload-list" aria-live="polite">
                <For each=move || upload_rows.get() key=|row| row.id let(row)>
                    <UploadProgressRow row=row rows=upload_rows />
                </For>
            </div>
            {move || error.get().map(|message| view! { <div class="files-field-error" role="alert">{message}</div> })}
        </section>
    }
}

#[component]
pub fn FileFieldDisplay(value: Value) -> impl IntoView {
    let access = expect_context::<WorkspaceAccess>();
    let files = value
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .collect::<Vec<_>>();
    let is_empty = files.is_empty();

    view! {
        <div class="files-field-display">
            <For each=move || files.clone() key=|(index, file)| file_key(*index, file) let((index, file))>
                <FileAttachmentItem file=file index=index field_name=String::new() remove=None cleanup_temporary=None can_remove=false access=access.clone() />
            </For>
            {if is_empty { view! { <span class="files-field-empty">"No files attached"</span> }.into_any() } else { view! { <span /> }.into_any() }}
        </div>
    }
}

#[component]
fn FileAttachmentItem(
    file: Value,
    index: usize,
    field_name: String,
    remove: Option<RwSignal<Map<String, Value>>>,
    cleanup_temporary: Option<FileUploadCleanupContext>,
    can_remove: bool,
    access: WorkspaceAccess,
) -> impl IntoView {
    let label = file["label"]
        .as_str()
        .filter(|label| !label.is_empty())
        .unwrap_or("Attachment")
        .to_string();
    let stored_extension = file["extension"].as_str().unwrap_or_default().to_string();
    let extension = stored_extension
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let show_image_preview = is_image_extension(&extension);
    let show_browser_preview = is_browser_preview_extension(&extension);
    let preview_config = access.config;
    let file_id = file["fileId"].as_str().unwrap_or_default().to_string();
    let url = safe_file_url(file["url"].as_str());
    let preview_open = RwSignal::new(false);
    let thumbnail_url = url.clone();
    let thumbnail_label = label.clone();
    let thumbnail_extension = extension.clone();
    let thumbnail_is_image = show_image_preview;
    let preview_action = if url.is_some() {
        view! {
            <Show when=move || is_attachment_preview_enabled(&preview_config.get()) fallback=|| view! { <span /> }>
                <button type="button" class="files-field-action" on:click=move |_| preview_open.set(true)>"Preview"</button>
            </Show>
        }.into_any()
    } else {
        view! { <span /> }.into_any()
    };
    let download_action = if let Some(url) = url.clone() {
        let download_access = StoredValue::new(access.clone());
        let download_url = StoredValue::new(url);
        let download_label = StoredValue::new(label.clone());
        view! {
            <Show when=move || download_access.get_value().permissions.get().allows(PermissionFlag::DownloadFile) fallback=|| view! { <span /> }>
                <a class="files-field-action" href=move || download_url.get_value() download=move || download_label.get_value() rel="noopener noreferrer">"Download"</a>
            </Show>
        }.into_any()
    } else {
        view! { <span /> }.into_any()
    };
    let actions = match remove {
        Some(draft) => {
            view! {
                {preview_action}
                {download_action}
                <button type="button" class="files-field-action files-field-remove" disabled=move || !can_remove
                    on:click=move |_| {
                        remove_file_value(&draft, &field_name, index, &file_id);
                        if let Some((upload_ids, token_signal)) = cleanup_temporary {
                            let mut ids = upload_ids.get_untracked();
                            let was_temporary = ids.iter().any(|existing| existing == &file_id);
                            ids.retain(|existing| existing != &file_id);
                            upload_ids.set(ids);
                            if was_temporary {
                                if let Some(token) = token_signal.get_untracked() {
                                    spawn_file_upload_cleanup(file_id.clone(), token);
                                }
                            }
                        }
                    }>
                    "Remove"
                </button>
            }.into_any()
        }
        None => view! {
            {preview_action}
            {download_action}
        }
        .into_any(),
    };
    let preview_panel = if let Some(url) = url {
        let title = StoredValue::new(label.clone());
        let preview_access = StoredValue::new(access.clone());
        let preview_url = StoredValue::new(url.clone());
        let image_url = StoredValue::new(url.clone());
        let frame_url = StoredValue::new(url);
        let image_alt = StoredValue::new(label.clone());
        let frame_title = StoredValue::new(label.clone());
        let dialog_label = StoredValue::new(label.clone());
        let dialog_download_url = StoredValue::new(preview_url.get_value());
        let dialog_download_label = StoredValue::new(label.clone());
        view! {
            <Show when=move || preview_open.get() && is_attachment_preview_enabled(&preview_access.get_value().config.get()) fallback=|| view! { <span /> }>
                <div class="files-field-preview-backdrop" role="presentation" on:click=move |_| preview_open.set(false)>
                    <dialog open class="files-field-preview-dialog" aria-label=move || format!("Preview {}", dialog_label.get_value()) on:click=move |event| event.stop_propagation()>
                        <header class="files-field-preview-header">
                            <span>{move || title.get_value()}</span>
                            <div class="files-field-item-actions">
                                <Show when=move || preview_access.get_value().permissions.get().allows(PermissionFlag::DownloadFile) fallback=|| view! { <span /> }>
                                    <a class="files-field-action" href=move || dialog_download_url.get_value() download=move || dialog_download_label.get_value() rel="noopener noreferrer">"Download"</a>
                                </Show>
                                <button type="button" class="files-field-action" aria-label="Close preview" on:click=move |_| preview_open.set(false)>"Close"</button>
                            </div>
                        </header>
                        {if show_image_preview {
                            view! { <img class="files-field-preview-image" src=move || image_url.get_value() alt=move || image_alt.get_value() /> }.into_any()
                        } else if show_browser_preview {
                            view! { <iframe class="files-field-preview-frame" src=move || frame_url.get_value() title=move || format!("Preview {}", frame_title.get_value())></iframe> }.into_any()
                        } else {
                            view! {
                                <div class="files-field-preview-unavailable">
                                    <strong>"Preview not available"</strong>
                                    <span>"This file type cannot be previewed. Download it to view it."</span>
                                </div>
                            }.into_any()
                        }}
                    </dialog>
                </div>
            </Show>
        }.into_any()
    } else {
        view! { <span /> }.into_any()
    };

    view! {
        <div class="files-field-item">
            {move || if is_attachment_preview_enabled(&preview_config.get()) {
                match (thumbnail_url.clone(), thumbnail_is_image) {
                    (Some(url), true) => view! {
                        <button type="button" class="files-field-preview" aria-label=format!("Preview {thumbnail_label}") on:click=move |_| preview_open.set(true)>
                            <img src=url alt=thumbnail_label.clone() loading="lazy" />
                        </button>
                    }.into_any(),
                    (Some(_), false) => view! {
                        <button type="button" class="files-field-preview-icon" aria-label=format!("Preview {thumbnail_label}") on:click=move |_| preview_open.set(true)>
                            <span>{file_extension_label(&thumbnail_extension)}</span>
                        </button>
                    }.into_any(),
                    (None, _) => view! {
                        <span class="files-field-preview-icon files-field-preview-disabled" aria-hidden="true">
                            <span>{file_extension_label(&thumbnail_extension)}</span>
                        </span>
                    }.into_any(),
                }
            } else {
                view! {
                    <span class="files-field-preview-icon files-field-preview-disabled" aria-hidden="true">
                        <span>{file_extension_label(&thumbnail_extension)}</span>
                    </span>
                }.into_any()
            }}
            <div class="files-field-item-info">
                <span class="files-field-item-label">{label}</span>
                {if stored_extension.is_empty() { view! { <span /> }.into_any() } else { view! { <span class="files-field-item-extension">{stored_extension}</span> }.into_any() }}
            </div>
            <div class="files-field-item-actions">{actions}</div>
        </div>
        {preview_panel}
    }
}

#[cfg(target_arch = "wasm32")]
#[component]
fn UploadProgressRow(row: UploadRow, rows: RwSignal<Vec<UploadRow>>) -> impl IntoView {
    let id = row.id;
    let filename = row.filename.clone();
    let status = match row.state {
        FileUploadState::Queued => view! { <span>"Waiting"</span> }.into_any(),
        FileUploadState::Uploading { loaded, total } => {
            let percentage = if total == 0 {
                0
            } else {
                loaded.saturating_mul(100) / total
            };
            view! {
                <progress max=100 value=percentage></progress>
                <span>{format!("{percentage}%")}</span>
            }.into_any()
        }
        FileUploadState::Completed => view! { <span>"Uploaded"</span> }.into_any(),
        FileUploadState::Cancelled => view! { <span>"Cancelled"</span> }.into_any(),
        FileUploadState::Failed(message) => view! {
            <span class="files-field-error">{message}</span>
            <button type="button" class="files-field-dismiss" aria-label=format!("Dismiss error for {filename}") on:click=move |_| {
                rows.update(|items| items.retain(|item| item.id != id));
            }>
                "Dismiss"
            </button>
        }.into_any(),
    };

    view! {
        <div class="files-field-upload-row" role="status">
            <span class="files-field-upload-name">{filename}</span>
            <div class="files-field-upload-state">{status}</div>
        </div>
    }
}

#[cfg(target_arch = "wasm32")]
pub fn files_from_event(event: &Event) -> Vec<File> {
    event
        .target()
        .and_then(|target| target.dyn_into::<HtmlInputElement>().ok())
        .and_then(|input| input.files())
        .map(file_list_values)
        .unwrap_or_default()
}

fn spawn_file_upload_cleanup(file_id: String, token: String) {
    leptos::task::spawn_local(async move {
        let client = front_core::client::BrowserGraphQLClient::new();
        let _ = front_core::file_upload::abort_file_upload(
            &client,
            &crate::app::server_url(),
            &file_id,
            &token,
        )
        .await;
    });
}

#[cfg(target_arch = "wasm32")]
fn file_list_values(files: FileList) -> Vec<File> {
    (0..files.length())
        .filter_map(|index| files.item(index))
        .collect()
}

fn file_key(index: usize, file: &Value) -> String {
    file["fileId"]
        .as_str()
        .filter(|file_id| !file_id.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| index.to_string())
}

fn file_extension_label(extension: &str) -> String {
    if extension.is_empty() {
        String::from("FILE")
    } else {
        extension
            .chars()
            .take(5)
            .collect::<String>()
            .to_ascii_uppercase()
    }
}

fn is_image_extension(extension: &str) -> bool {
    matches!(extension, "avif" | "gif" | "jpeg" | "jpg" | "png" | "webp")
}

fn is_browser_preview_extension(extension: &str) -> bool {
    matches!(
        extension,
        "mp3" | "mp4" | "ogg" | "pdf" | "txt" | "wav" | "webm"
    )
}

fn is_attachment_preview_enabled(config: &front_core::client_config::ClientConfig) -> bool {
    config.is_attachment_preview_enabled
}

fn safe_file_url(value: Option<&str>) -> Option<String> {
    value
        .filter(|url| {
            url.starts_with('/') || url.starts_with("https://") || url.starts_with("http://")
        })
        .map(str::to_string)
}

fn remove_file_value(
    draft: &RwSignal<Map<String, Value>>,
    field_name: &str,
    index: usize,
    file_id: &str,
) {
    draft.update(|draft| {
        let Some(files) = draft.get(field_name).and_then(Value::as_array).cloned() else {
            return;
        };
        let mut files = files;
        if file_id.is_empty() {
            if index < files.len() {
                files.remove(index);
            }
        } else if let Some(index) = files
            .iter()
            .position(|file| file["fileId"].as_str() == Some(file_id))
        {
            files.remove(index);
        }
        draft.insert(field_name.to_string(), Value::Array(files));
    });
}

#[cfg(test)]
mod tests {
    use super::file_extension_label;
    use super::is_attachment_preview_enabled;
    use super::is_browser_preview_extension;
    use super::is_image_extension;
    use super::safe_file_url;

    #[test]
    fn file_labels_and_preview_urls_are_derived_without_accepting_script_urls() {
        assert_eq!(file_extension_label("docx"), "DOCX");
        assert!(is_image_extension("png"));
        assert!(!is_image_extension("pdf"));
        assert!(is_browser_preview_extension("pdf"));
        assert!(is_browser_preview_extension("mp4"));
        assert!(!is_browser_preview_extension("docx"));
        assert_eq!(safe_file_url(Some("javascript:alert(1)")), None);
        assert_eq!(
            safe_file_url(Some("/file/files-field/id")),
            Some(String::from("/file/files-field/id"))
        );
    }

    #[test]
    fn attachment_previews_follow_the_server_feature_flag() {
        let disabled = front_core::client_config::ClientConfig::default();
        assert!(!is_attachment_preview_enabled(&disabled));
        let enabled = front_core::client_config::ClientConfig {
            is_attachment_preview_enabled: true,
            ..Default::default()
        };
        assert!(is_attachment_preview_enabled(&enabled));
    }
}
