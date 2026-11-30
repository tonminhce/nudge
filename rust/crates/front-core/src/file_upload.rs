use crate::client::ClientError;
use crate::client::Endpoint;
use crate::client::GraphQLClient;
use crate::client::RequestOptions;
use serde::Deserialize;
use serde_json::json;
use serde_json::Map;
use serde_json::Value;

pub const MAX_FILES_FIELD_SIZE_BYTES: u64 = 1024 * 1024 * 1024;
pub const DEFAULT_FILES_FIELD_MAX_VALUES: usize = 10;

const CREATE_FILE_UPLOAD_MUTATION: &str = r#"mutation CreateFileUpload($filename: String!, $size: Float!, $fileFolder: String!, $fieldMetadataId: String!) { createFileUpload(filename: $filename, size: $size, fileFolder: $fileFolder, fieldMetadataId: $fieldMetadataId) { fileId uploadUrl contentType expiresAt } }"#;
const COMPLETE_FILE_UPLOAD_MUTATION: &str = r#"mutation CompleteFileUpload($fileId: String!) { completeFileUpload(fileId: $fileId) { id path size createdAt url } }"#;

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileUploadTarget {
    pub file_id: String,
    pub upload_url: String,
    pub content_type: String,
    pub expires_at: String,
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompletedFileUpload {
    pub id: String,
    pub path: String,
    pub size: u64,
    pub created_at: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileUploadState {
    Queued,
    Uploading { loaded: u64, total: u64 },
    Completed,
    Failed(String),
}

impl FileUploadState {
    pub fn set_progress(&mut self, loaded: u64, total: u64) -> bool {
        match self {
            Self::Queued | Self::Uploading { .. } => {
                *self = Self::Uploading {
                    loaded: loaded.min(total),
                    total,
                };
                true
            }
            Self::Completed | Self::Failed(_) => false,
        }
    }

    pub fn complete(&mut self) -> bool {
        match self {
            Self::Queued | Self::Uploading { .. } => {
                *self = Self::Completed;
                true
            }
            Self::Completed | Self::Failed(_) => false,
        }
    }

    pub fn fail(&mut self, message: String) -> bool {
        match self {
            Self::Queued | Self::Uploading { .. } => {
                *self = Self::Failed(message);
                true
            }
            Self::Completed | Self::Failed(_) => false,
        }
    }

    pub fn progress_percent(&self) -> Option<u8> {
        match self {
            Self::Uploading { loaded, total } if *total > 0 => {
                Some((loaded.saturating_mul(100) / total).min(100) as u8)
            }
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileUploadValidationError {
    Empty,
    TooLarge,
}

impl std::fmt::Display for FileUploadValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => formatter.write_str("The file is empty."),
            Self::TooLarge => formatter.write_str("The file exceeds the 1 GiB limit."),
        }
    }
}

pub fn validate_files_field_file(size: u64) -> Result<(), FileUploadValidationError> {
    if size == 0 {
        return Err(FileUploadValidationError::Empty);
    }
    if size > MAX_FILES_FIELD_SIZE_BYTES {
        return Err(FileUploadValidationError::TooLarge);
    }
    Ok(())
}

pub fn files_field_accepts_mime_type(_mime_type: &str) -> bool {
    true
}

pub fn files_field_max_values(settings: Option<&Value>) -> usize {
    settings
        .and_then(|settings| settings.get("maxNumberOfValues"))
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| *value > 0)
        .unwrap_or(DEFAULT_FILES_FIELD_MAX_VALUES)
}

pub fn files_field_value(uploaded: &CompletedFileUpload, label: &str, extension: &str) -> Value {
    json!({
        "fileId": uploaded.id,
        "label": label,
        "extension": extension,
        "url": uploaded.url,
    })
}

pub fn sanitize_files_field_value(value: &Value) -> Value {
    let Some(files) = value.as_array() else {
        return value.clone();
    };
    Value::Array(
        files
            .iter()
            .map(|file| {
                let mut item = Map::new();
                if let Some(file_id) = file.get("fileId") {
                    item.insert(String::from("fileId"), file_id.clone());
                }
                if let Some(label) = file.get("label") {
                    item.insert(String::from("label"), label.clone());
                }
                Value::Object(item)
            })
            .collect(),
    )
}

pub fn create_upload_request_options(
    filename: &str,
    size: u64,
    field_metadata_id: &str,
    bearer_token: &str,
) -> RequestOptions {
    RequestOptions::new(Endpoint::Core)
        .operation_name("CreateFileUpload")
        .variables(json!({
            "filename": filename,
            "size": size as f64,
            "fileFolder": "files-field",
            "fieldMetadataId": field_metadata_id,
        }))
        .bearer_token(bearer_token.to_string())
}

pub fn complete_upload_request_options(file_id: &str, bearer_token: &str) -> RequestOptions {
    RequestOptions::new(Endpoint::Core)
        .operation_name("CompleteFileUpload")
        .variables(json!({"fileId": file_id}))
        .bearer_token(bearer_token.to_string())
}

pub async fn create_file_upload<C: GraphQLClient + ?Sized>(
    client: &C,
    base_url: &str,
    filename: &str,
    size: u64,
    field_metadata_id: &str,
    bearer_token: &str,
) -> Result<FileUploadTarget, ClientError> {
    let response = client
        .execute_data(
            base_url,
            CREATE_FILE_UPLOAD_MUTATION,
            create_upload_request_options(filename, size, field_metadata_id, bearer_token),
        )
        .await?;
    serde_json::from_value(response["createFileUpload"].clone()).map_err(ClientError::Json)
}

pub async fn complete_file_upload<C: GraphQLClient + ?Sized>(
    client: &C,
    base_url: &str,
    file_id: &str,
    bearer_token: &str,
) -> Result<CompletedFileUpload, ClientError> {
    let response = client
        .execute_data(
            base_url,
            COMPLETE_FILE_UPLOAD_MUTATION,
            complete_upload_request_options(file_id, bearer_token),
        )
        .await?;
    serde_json::from_value(response["completeFileUpload"].clone()).map_err(ClientError::Json)
}

#[cfg(target_arch = "wasm32")]
pub async fn upload_file_with_progress<C, F>(
    client: &C,
    base_url: &str,
    file: &web_sys::File,
    field_metadata_id: &str,
    bearer_token: &str,
    on_progress: F,
) -> Result<CompletedFileUpload, ClientError>
where
    C: GraphQLClient + ?Sized,
    F: FnMut(u64, u64) + 'static,
{
    validate_files_field_file(file.size() as u64)
        .map_err(|error| ClientError::Transport(error.to_string()))?;
    let target = create_file_upload(
        client,
        base_url,
        &file.name(),
        file.size() as u64,
        field_metadata_id,
        bearer_token,
    )
    .await?;
    put_file(&target, file, on_progress).await?;
    complete_file_upload(client, base_url, &target.file_id, bearer_token).await
}

#[cfg(target_arch = "wasm32")]
async fn put_file<F>(
    target: &FileUploadTarget,
    file: &web_sys::File,
    mut on_progress: F,
) -> Result<(), ClientError>
where
    F: FnMut(u64, u64) + 'static,
{
    use futures_channel::oneshot;
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use web_sys::Event;
    use web_sys::ProgressEvent;
    use web_sys::XmlHttpRequest;

    let request = XmlHttpRequest::new()
        .map_err(|_| ClientError::Transport(String::from("Could not start file upload")))?;
    request
        .open_with_async("PUT", &target.upload_url, true)
        .map_err(|_| ClientError::Transport(String::from("Could not start file upload")))?;
    request
        .set_request_header("Content-Type", &target.content_type)
        .map_err(|_| ClientError::Transport(String::from("Could not prepare file upload")))?;

    let upload = request
        .upload()
        .map_err(|_| ClientError::Transport(String::from("File upload progress is unavailable")))?;
    let total = file.size() as u64;
    let progress = Closure::<dyn FnMut(ProgressEvent)>::new(move |event: ProgressEvent| {
        on_progress(event.loaded() as u64, total);
    });
    if upload
        .add_event_listener_with_callback("progress", progress.as_ref().unchecked_ref())
        .is_err()
    {
        return Err(ClientError::Transport(String::from(
            "File upload progress is unavailable",
        )));
    }

    let (sender, receiver) = oneshot::channel::<Result<(), String>>();
    let sender = Rc::new(RefCell::new(Some(sender)));
    let load_sender = Rc::clone(&sender);
    let load_request = request.clone();
    let load = Closure::<dyn FnMut(Event)>::new(move |_: Event| {
        let status = load_request.status().unwrap_or_default();
        let result = if (200..300).contains(&status) {
            Ok(())
        } else {
            Err(format!("File upload failed (HTTP {status})."))
        };
        if let Some(sender) = load_sender.borrow_mut().take() {
            let _ = sender.send(result);
        }
    });
    let error_sender = Rc::clone(&sender);
    let error = Closure::<dyn FnMut(Event)>::new(move |_: Event| {
        if let Some(sender) = error_sender.borrow_mut().take() {
            let _ = sender.send(Err(String::from(
                "File upload failed because of a network error.",
            )));
        }
    });
    let abort_sender = Rc::clone(&sender);
    let abort = Closure::<dyn FnMut(Event)>::new(move |_: Event| {
        if let Some(sender) = abort_sender.borrow_mut().take() {
            let _ = sender.send(Err(String::from("File upload was cancelled.")));
        }
    });

    if request
        .add_event_listener_with_callback("load", load.as_ref().unchecked_ref())
        .is_err()
    {
        let _ = upload
            .remove_event_listener_with_callback("progress", progress.as_ref().unchecked_ref());
        return Err(ClientError::Transport(String::from(
            "Could not prepare file upload",
        )));
    }
    if request
        .add_event_listener_with_callback("error", error.as_ref().unchecked_ref())
        .is_err()
    {
        let _ = upload
            .remove_event_listener_with_callback("progress", progress.as_ref().unchecked_ref());
        let _ = request.remove_event_listener_with_callback("load", load.as_ref().unchecked_ref());
        return Err(ClientError::Transport(String::from(
            "Could not prepare file upload",
        )));
    }
    if request
        .add_event_listener_with_callback("abort", abort.as_ref().unchecked_ref())
        .is_err()
    {
        let _ = upload
            .remove_event_listener_with_callback("progress", progress.as_ref().unchecked_ref());
        let _ = request.remove_event_listener_with_callback("load", load.as_ref().unchecked_ref());
        let _ =
            request.remove_event_listener_with_callback("error", error.as_ref().unchecked_ref());
        return Err(ClientError::Transport(String::from(
            "Could not prepare file upload",
        )));
    }

    if request.send_with_opt_blob(Some(file)).is_err() {
        let _ = upload
            .remove_event_listener_with_callback("progress", progress.as_ref().unchecked_ref());
        let _ = request.remove_event_listener_with_callback("load", load.as_ref().unchecked_ref());
        let _ =
            request.remove_event_listener_with_callback("error", error.as_ref().unchecked_ref());
        let _ =
            request.remove_event_listener_with_callback("abort", abort.as_ref().unchecked_ref());
        return Err(ClientError::Transport(String::from(
            "Could not send file upload",
        )));
    }

    let result = receiver.await;
    let _ =
        upload.remove_event_listener_with_callback("progress", progress.as_ref().unchecked_ref());
    let _ = request.remove_event_listener_with_callback("load", load.as_ref().unchecked_ref());
    let _ = request.remove_event_listener_with_callback("error", error.as_ref().unchecked_ref());
    let _ = request.remove_event_listener_with_callback("abort", abort.as_ref().unchecked_ref());
    match result {
        Ok(result) => result.map_err(ClientError::Transport),
        Err(_) => Err(ClientError::Transport(String::from(
            "File upload ended unexpectedly",
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_upload_uses_the_existing_graphql_mutation_payload() {
        let options = create_upload_request_options("contract.pdf", 17, "field-id", "token");
        assert_eq!(options.endpoint, Endpoint::Core);
        assert_eq!(options.operation_name.as_deref(), Some("CreateFileUpload"));
        assert_eq!(
            options.variables.unwrap(),
            json!({
                "filename": "contract.pdf",
                "size": 17.0,
                "fileFolder": "files-field",
                "fieldMetadataId": "field-id",
            })
        );
    }

    #[test]
    fn completion_uses_the_existing_graphql_mutation_payload() {
        let options = complete_upload_request_options("file-id", "token");
        assert_eq!(options.endpoint, Endpoint::Core);
        assert_eq!(
            options.operation_name.as_deref(),
            Some("CompleteFileUpload")
        );
        assert_eq!(options.variables.unwrap(), json!({"fileId": "file-id"}));
    }

    #[test]
    fn file_field_payload_matches_the_record_value_shape() {
        let uploaded = CompletedFileUpload {
            id: String::from("file-id"),
            path: String::from("files-field/file.pdf"),
            size: 17,
            created_at: String::from("2026-11-30T00:00:00Z"),
            url: String::from("/file/files-field/file-id"),
        };

        assert_eq!(
            files_field_value(&uploaded, "contract.pdf", "pdf"),
            json!({
                "fileId": "file-id",
                "label": "contract.pdf",
                "extension": "pdf",
                "url": "/file/files-field/file-id",
            })
        );
    }

    #[test]
    fn files_field_input_keeps_only_file_ids_and_labels() {
        let value = json!([{
            "fileId": "file-id",
            "label": "contract.pdf",
            "extension": "pdf",
            "url": "/file/files-field/file-id?token=temporary",
            "fileCategory": "TEXT_DOCUMENT"
        }]);

        assert_eq!(
            sanitize_files_field_value(&value),
            json!([{"fileId": "file-id", "label": "contract.pdf"}])
        );
        assert_eq!(sanitize_files_field_value(&Value::Null), Value::Null);
    }

    #[test]
    fn file_field_accepts_any_mime_and_enforces_nonempty_one_gib_uploads() {
        assert!(files_field_accepts_mime_type("application/pdf"));
        assert!(files_field_accepts_mime_type("application/octet-stream"));
        assert!(files_field_accepts_mime_type(""));
        assert_eq!(
            validate_files_field_file(0),
            Err(FileUploadValidationError::Empty)
        );
        assert_eq!(
            validate_files_field_file(MAX_FILES_FIELD_SIZE_BYTES),
            Ok(())
        );
        assert_eq!(
            validate_files_field_file(MAX_FILES_FIELD_SIZE_BYTES + 1),
            Err(FileUploadValidationError::TooLarge)
        );
    }

    #[test]
    fn file_count_uses_metadata_settings_and_the_upstream_default() {
        assert_eq!(files_field_max_values(None), 10);
        assert_eq!(
            files_field_max_values(Some(&json!({"maxNumberOfValues": 3}))),
            3
        );
        assert_eq!(
            files_field_max_values(Some(&json!({"maxNumberOfValues": 0}))),
            10
        );
    }

    #[test]
    fn upload_state_tracks_progress_and_rejects_terminal_transitions() {
        let mut state = FileUploadState::Queued;
        assert!(state.set_progress(4, 10));
        assert_eq!(state.progress_percent(), Some(40));
        assert!(state.complete());
        assert_eq!(state, FileUploadState::Completed);
        assert!(!state.fail(String::from("late error")));

        let mut failed = FileUploadState::Queued;
        assert!(failed.fail(String::from("network error")));
        assert!(!failed.set_progress(5, 10));
    }
}
