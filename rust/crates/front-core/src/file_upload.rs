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
const ABORT_FILE_UPLOAD_MUTATION: &str =
    r#"mutation AbortFileUpload($fileId: String!) { abortFileUpload(fileId: $fileId) }"#;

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
    Cancelled,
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
            Self::Completed | Self::Failed(_) | Self::Cancelled => false,
        }
    }

    pub fn complete(&mut self) -> bool {
        match self {
            Self::Queued | Self::Uploading { .. } => {
                *self = Self::Completed;
                true
            }
            Self::Completed | Self::Failed(_) | Self::Cancelled => false,
        }
    }

    pub fn fail(&mut self, message: String) -> bool {
        match self {
            Self::Queued | Self::Uploading { .. } => {
                *self = Self::Failed(message);
                true
            }
            Self::Completed | Self::Failed(_) | Self::Cancelled => false,
        }
    }

    pub fn cancel(&mut self) -> bool {
        match self {
            Self::Queued | Self::Uploading { .. } => {
                *self = Self::Cancelled;
                true
            }
            Self::Completed | Self::Failed(_) | Self::Cancelled => false,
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

pub fn cancel_active_states<'a, I>(states: I) -> usize
where
    I: IntoIterator<Item = &'a mut FileUploadState>,
{
    let mut cancelled = 0;
    for state in states {
        if state.cancel() {
            cancelled += 1;
        }
    }
    cancelled
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UploadPhase {
    InFlight,
    Unattached,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedUpload {
    pub id: String,
    pub phase: UploadPhase,
}

pub fn mark_upload_in_flight(tracked: &mut Vec<TrackedUpload>, id: &str) {
    if !tracked.iter().any(|upload| upload.id == id) {
        tracked.push(TrackedUpload {
            id: id.to_string(),
            phase: UploadPhase::InFlight,
        });
    }
}

pub fn mark_upload_unattached(tracked: &mut Vec<TrackedUpload>, id: &str) {
    if let Some(upload) = tracked.iter_mut().find(|upload| upload.id == id) {
        upload.phase = UploadPhase::Unattached;
        return;
    }
    tracked.push(TrackedUpload {
        id: id.to_string(),
        phase: UploadPhase::Unattached,
    });
}

pub fn cleanup_upload_ids(tracked: &[TrackedUpload]) -> Vec<String> {
    tracked.iter().map(|upload| upload.id.clone()).collect()
}

pub fn detached_upload_ids(tracked: &[TrackedUpload]) -> Vec<String> {
    tracked
        .iter()
        .filter(|upload| upload.phase == UploadPhase::Unattached)
        .map(|upload| upload.id.clone())
        .collect()
}

pub fn unreferenced_file_ids(tracked: &[String], referenced: &[String]) -> Vec<String> {
    tracked
        .iter()
        .filter(|id| !referenced.contains(id))
        .cloned()
        .collect()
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

pub fn files_field_extension_from_name(filename: &str) -> String {
    match filename.rfind('.') {
        Some(index) => String::from(&filename[index..]),
        None => String::new(),
    }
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

pub fn abort_upload_request_options(file_id: &str, bearer_token: &str) -> RequestOptions {
    RequestOptions::new(Endpoint::Core)
        .operation_name("AbortFileUpload")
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

pub async fn abort_file_upload<C: GraphQLClient + ?Sized>(
    client: &C,
    base_url: &str,
    file_id: &str,
    bearer_token: &str,
) -> Result<bool, ClientError> {
    let response = client
        .execute_data(
            base_url,
            ABORT_FILE_UPLOAD_MUTATION,
            abort_upload_request_options(file_id, bearer_token),
        )
        .await?;

    Ok(response["abortFileUpload"].as_bool().unwrap_or(false))
}

#[cfg(target_arch = "wasm32")]
async fn create_file_upload_with_signal<C: GraphQLClient + ?Sized>(
    client: &C,
    base_url: &str,
    filename: &str,
    size: u64,
    field_metadata_id: &str,
    bearer_token: &str,
    signal: &web_sys::AbortSignal,
) -> Result<FileUploadTarget, ClientError> {
    if signal.aborted() {
        return Err(ClientError::Cancelled);
    }
    let options = create_upload_request_options(filename, size, field_metadata_id, bearer_token)
        .abort_signal(signal.clone());
    let response = client
        .execute_data(base_url, CREATE_FILE_UPLOAD_MUTATION, options)
        .await?;
    if signal.aborted() {
        return Err(ClientError::Cancelled);
    }
    serde_json::from_value(response["createFileUpload"].clone()).map_err(ClientError::Json)
}

#[cfg(target_arch = "wasm32")]
async fn complete_file_upload_with_signal<C: GraphQLClient + ?Sized>(
    client: &C,
    base_url: &str,
    file_id: &str,
    bearer_token: &str,
    signal: &web_sys::AbortSignal,
) -> Result<CompletedFileUpload, ClientError> {
    if signal.aborted() {
        return Err(ClientError::Cancelled);
    }
    let options =
        complete_upload_request_options(file_id, bearer_token).abort_signal(signal.clone());
    let response = client
        .execute_data(base_url, COMPLETE_FILE_UPLOAD_MUTATION, options)
        .await?;
    if signal.aborted() {
        return Err(ClientError::Cancelled);
    }
    serde_json::from_value(response["completeFileUpload"].clone()).map_err(ClientError::Json)
}

#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments)]
pub async fn upload_file_with_progress<C, F, G>(
    client: &C,
    base_url: &str,
    file: &web_sys::File,
    field_metadata_id: &str,
    bearer_token: &str,
    signal: &web_sys::AbortSignal,
    on_progress: F,
    on_created: G,
) -> Result<CompletedFileUpload, ClientError>
where
    C: GraphQLClient + ?Sized,
    F: FnMut(u64, u64) + 'static,
    G: FnOnce(&str) + 'static,
{
    validate_files_field_file(file.size() as u64)
        .map_err(|error| ClientError::Transport(error.to_string()))?;
    if signal.aborted() {
        return Err(ClientError::Cancelled);
    }
    let target = create_file_upload_with_signal(
        client,
        base_url,
        &file.name(),
        file.size() as u64,
        field_metadata_id,
        bearer_token,
        signal,
    )
    .await?;
    on_created(&target.file_id);
    if signal.aborted() {
        let _ = abort_file_upload(client, base_url, &target.file_id, bearer_token).await;
        return Err(ClientError::Cancelled);
    }
    if let Err(error) = put_file(&target, file, signal, on_progress).await {
        if matches!(&error, ClientError::Cancelled) {
            let _ = abort_file_upload(client, base_url, &target.file_id, bearer_token).await;
        }
        return Err(error);
    }
    match complete_file_upload_with_signal(client, base_url, &target.file_id, bearer_token, signal)
        .await
    {
        Err(error) if matches!(&error, ClientError::Cancelled) => {
            let _ = abort_file_upload(client, base_url, &target.file_id, bearer_token).await;
            Err(ClientError::Cancelled)
        }
        other => other,
    }
}

#[cfg(target_arch = "wasm32")]
async fn put_file<F>(
    target: &FileUploadTarget,
    file: &web_sys::File,
    signal: &web_sys::AbortSignal,
    mut on_progress: F,
) -> Result<(), ClientError>
where
    F: FnMut(u64, u64) + 'static,
{
    use futures_channel::oneshot;
    use std::cell::Cell;
    use std::cell::RefCell;
    use std::rc::Rc;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use web_sys::Event;
    use web_sys::ProgressEvent;
    use web_sys::XmlHttpRequest;

    if signal.aborted() {
        return Err(ClientError::Cancelled);
    }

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
    let terminal = Rc::new(Cell::new(false));
    let load_sender = Rc::clone(&sender);
    let load_request = request.clone();
    let load_terminal = Rc::clone(&terminal);
    let load = Closure::<dyn FnMut(Event)>::new(move |_: Event| {
        load_terminal.set(true);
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
    let error_terminal = Rc::clone(&terminal);
    let error = Closure::<dyn FnMut(Event)>::new(move |_: Event| {
        error_terminal.set(true);
        if let Some(sender) = error_sender.borrow_mut().take() {
            let _ = sender.send(Err(String::from(
                "File upload failed because of a network error.",
            )));
        }
    });
    let abort_sender = Rc::clone(&sender);
    let abort_terminal = Rc::clone(&terminal);
    let abort = Closure::<dyn FnMut(Event)>::new(move |_: Event| {
        abort_terminal.set(true);
        if let Some(sender) = abort_sender.borrow_mut().take() {
            let _ = sender.send(Err(String::from("File upload was cancelled")));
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

    let abort_request = request.clone();
    let signal_abort = Closure::<dyn FnMut(Event)>::new(move |_: Event| {
        let _ = abort_request.abort();
    });
    if signal
        .add_event_listener_with_callback("abort", signal_abort.as_ref().unchecked_ref())
        .is_err()
    {
        let _ = upload
            .remove_event_listener_with_callback("progress", progress.as_ref().unchecked_ref());
        let _ = request.remove_event_listener_with_callback("load", load.as_ref().unchecked_ref());
        let _ =
            request.remove_event_listener_with_callback("error", error.as_ref().unchecked_ref());
        let _ =
            request.remove_event_listener_with_callback("abort", abort.as_ref().unchecked_ref());
        return Err(ClientError::Transport(String::from(
            "Could not prepare file upload cancellation",
        )));
    }

    let guard = XhrUploadGuard {
        request: request.clone(),
        upload: upload.clone(),
        signal: signal.clone(),
        progress,
        load,
        error,
        abort,
        signal_abort,
        terminal,
    };

    if signal.aborted() {
        return Err(ClientError::Cancelled);
    }

    if request.send_with_opt_blob(Some(file)).is_err() {
        return Err(ClientError::Transport(String::from(
            "Could not send file upload",
        )));
    }

    let result = receiver.await;
    drop(guard);
    match result {
        Ok(Ok(())) => Ok(()),
        Ok(Err(message)) if message == "File upload was cancelled" => Err(ClientError::Cancelled),
        Ok(Err(message)) => Err(ClientError::Transport(message)),
        Err(_) => Err(ClientError::Transport(String::from(
            "File upload ended unexpectedly",
        ))),
    }
}

#[cfg(target_arch = "wasm32")]
struct XhrUploadGuard {
    request: web_sys::XmlHttpRequest,
    upload: web_sys::XmlHttpRequestUpload,
    signal: web_sys::AbortSignal,
    progress: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::ProgressEvent)>,
    load: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>,
    error: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>,
    abort: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>,
    signal_abort: wasm_bindgen::closure::Closure<dyn FnMut(web_sys::Event)>,
    terminal: std::rc::Rc<std::cell::Cell<bool>>,
}

#[cfg(target_arch = "wasm32")]
impl Drop for XhrUploadGuard {
    fn drop(&mut self) {
        use wasm_bindgen::JsCast;

        let _ = self.upload.remove_event_listener_with_callback(
            "progress",
            self.progress.as_ref().unchecked_ref(),
        );
        let _ = self
            .request
            .remove_event_listener_with_callback("load", self.load.as_ref().unchecked_ref());
        let _ = self
            .request
            .remove_event_listener_with_callback("error", self.error.as_ref().unchecked_ref());
        let _ = self
            .request
            .remove_event_listener_with_callback("abort", self.abort.as_ref().unchecked_ref());
        let _ = self.signal.remove_event_listener_with_callback(
            "abort",
            self.signal_abort.as_ref().unchecked_ref(),
        );
        if !self.terminal.get() {
            let _ = self.request.abort();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client::GraphQlError;
    use crate::client::GraphQlResponse;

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
    fn cancellation_uses_a_dedicated_abort_mutation_payload() {
        let options = abort_upload_request_options("file-id", "token");
        assert_eq!(options.endpoint, Endpoint::Core);
        assert_eq!(options.operation_name.as_deref(), Some("AbortFileUpload"));
        assert_eq!(options.variables.unwrap(), json!({"fileId": "file-id"}));
        assert_eq!(options.bearer_token.as_deref(), Some("token"));
    }

    #[derive(Clone)]
    struct AbortRecorder {
        seen: std::rc::Rc<std::cell::RefCell<Vec<(String, RequestOptions)>>>,
        reply: GraphQlResponse,
    }

    #[async_trait::async_trait(?Send)]
    impl GraphQLClient for AbortRecorder {
        async fn execute(
            &self,
            _base_url: &str,
            query: &str,
            options: RequestOptions,
        ) -> Result<GraphQlResponse, ClientError> {
            self.seen.borrow_mut().push((query.to_string(), options));
            Ok(self.reply.clone())
        }
    }

    #[tokio::test]
    async fn cancelling_an_upload_sends_the_abort_mutation_and_reports_the_server_answer() {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let client = AbortRecorder {
            seen: seen.clone(),
            reply: GraphQlResponse {
                data: Some(json!({ "abortFileUpload": true })),
                errors: None,
                extensions: None,
            },
        };

        let cancelled = abort_file_upload(&client, "http://localhost:3000", "file-id", "token")
            .await
            .expect("the abort request completes");

        assert!(cancelled);
        let requests = seen.borrow();
        let (query, options) = &requests[0];
        assert_eq!(
            query,
            r#"mutation AbortFileUpload($fileId: String!) { abortFileUpload(fileId: $fileId) }"#
        );
        assert_eq!(options.operation_name.as_deref(), Some("AbortFileUpload"));
    }

    #[tokio::test]
    async fn a_refused_abort_surfaces_the_graphql_error_instead_of_a_silent_success() {
        let client = AbortRecorder {
            seen: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            reply: GraphQlResponse {
                data: None,
                errors: Some(vec![GraphQlError {
                    message: String::from("This file is already attached to a record"),
                    locations: Vec::new(),
                    extensions: Some(json!({ "subCode": "BAD_REQUEST" })),
                }]),
                extensions: None,
            },
        };

        let error = abort_file_upload(&client, "http://localhost:3000", "file-id", "token")
            .await
            .expect_err("an attached file cannot be cancelled");

        assert!(matches!(error, ClientError::GraphQl(_)));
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
    fn file_extension_matches_the_upstream_split_behavior() {
        assert_eq!(files_field_extension_from_name("document.pdf"), ".pdf");
        assert_eq!(files_field_extension_from_name("my.file.name.txt"), ".txt");
        assert_eq!(files_field_extension_from_name("README"), "");
        assert_eq!(files_field_extension_from_name("my document file"), "");
        assert_eq!(files_field_extension_from_name("file."), ".");
        assert_eq!(files_field_extension_from_name(".gitignore"), ".gitignore");
        assert_eq!(files_field_extension_from_name(".env.local"), ".local");
        assert_eq!(files_field_extension_from_name(""), "");
        assert_eq!(files_field_extension_from_name("archive.tar.gz"), ".gz");
        assert_eq!(
            files_field_extension_from_name("folder/subfolder/file.txt"),
            ".txt"
        );
        assert_eq!(files_field_extension_from_name(".txt"), ".txt");
        assert_eq!(files_field_extension_from_name("file...txt"), ".txt");
        assert_eq!(files_field_extension_from_name("DOCUMENT.PDF"), ".PDF");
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

        let mut cancelled = FileUploadState::Uploading {
            loaded: 5,
            total: 10,
        };
        assert!(cancelled.cancel());
        assert_eq!(cancelled, FileUploadState::Cancelled);
        assert!(!cancelled.complete());
    }

    #[test]
    fn cancellation_only_touches_rows_that_are_still_in_flight() {
        let mut states = [
            FileUploadState::Queued,
            FileUploadState::Uploading {
                loaded: 3,
                total: 10,
            },
            FileUploadState::Completed,
            FileUploadState::Failed(String::from("network error")),
            FileUploadState::Cancelled,
        ];

        assert_eq!(cancel_active_states(states.iter_mut()), 2);
        assert_eq!(states[0], FileUploadState::Cancelled);
        assert_eq!(states[1], FileUploadState::Cancelled);
        assert_eq!(states[2], FileUploadState::Completed);
        assert_eq!(
            states[3],
            FileUploadState::Failed(String::from("network error"))
        );
        assert_eq!(states[4], FileUploadState::Cancelled);
        assert_eq!(cancel_active_states(states.iter_mut()), 0);
    }

    #[test]
    fn an_in_flight_upload_is_cleaned_up_without_the_draft_cancelling_it() {
        let mut tracked = Vec::new();

        mark_upload_in_flight(&mut tracked, "upload-1");
        mark_upload_in_flight(&mut tracked, "upload-1");

        assert_eq!(
            tracked,
            vec![TrackedUpload {
                id: String::from("upload-1"),
                phase: UploadPhase::InFlight,
            }]
        );
        assert_eq!(
            cleanup_upload_ids(&tracked),
            vec![String::from("upload-1")],
            "unmount and navigation must cancel the upload that is mid-PUT"
        );
        assert_eq!(
            detached_upload_ids(&tracked),
            Vec::<String>::new(),
            "a draft change while the PUT is running is not a removal"
        );

        mark_upload_unattached(&mut tracked, "upload-1");

        assert_eq!(
            detached_upload_ids(&tracked),
            vec![String::from("upload-1")]
        );
        assert_eq!(
            unreferenced_file_ids(&detached_upload_ids(&tracked), &[]),
            vec![String::from("upload-1")],
            "once completed, dropping the attachment from the draft cancels it"
        );
    }
}
