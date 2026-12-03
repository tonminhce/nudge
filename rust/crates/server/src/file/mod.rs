pub mod drivers;
pub mod folder;
pub mod mime;
pub mod sanitizer;
pub mod storage;
pub mod upload;
pub mod validation;

use std::collections::HashMap;
#[cfg(all(test, target_os = "linux"))]
use std::os::fd::AsRawFd;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::FromRequestParts;
use axum::extract::Path as AxumPath;
use axum::extract::Query;
use axum::extract::Request;
use axum::extract::State;
use axum::http::header;
use axum::http::header::CACHE_CONTROL;
use axum::http::header::CONTENT_DISPOSITION;
use axum::http::header::CONTENT_LENGTH;
use axum::http::header::CONTENT_TYPE;
use axum::http::header::X_CONTENT_TYPE_OPTIONS;
use axum::http::HeaderMap;
use axum::http::HeaderValue;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::get;
use futures_util::StreamExt;
use serde_json::json;
use serde_json::Value;
#[cfg(all(test, target_os = "linux"))]
use tokio::fs::File;
use uuid::Uuid;

use crate::auth::error::AuthError;
use crate::auth::error::AuthResult;
use crate::auth::jwt_service::JwtService;
use crate::auth::jwt_service::TokenType;
use crate::file::folder::FileFolder;
use crate::file::storage::FileLocation;
use crate::file::storage::StorageError;
use crate::file::upload::file_storage;
use crate::state::AppState;

#[derive(Clone)]
pub struct FileUrlSigner {
    jwt: Arc<JwtService>,
    server_url: String,
    expires_in_secs: u64,
}

impl FileUrlSigner {
    pub fn new(jwt: Arc<JwtService>, server_url: String, expires_in_secs: u64) -> Self {
        Self {
            jwt,
            server_url,
            expires_in_secs,
        }
    }

    pub(crate) async fn signed_url(&self, file_id: Uuid, workspace_id: Uuid) -> AuthResult<String> {
        self.signed_url_in_folder(file_id, workspace_id, FileFolder::CorePicture)
            .await
    }

    pub async fn signed_url_in_folder(
        &self,
        file_id: Uuid,
        workspace_id: Uuid,
        folder: FileFolder,
    ) -> AuthResult<String> {
        let token = self
            .jwt
            .sign(
                json!({
                    "workspaceId": workspace_id.to_string(),
                    "fileId": file_id.to_string(),
                    "sub": workspace_id.to_string(),
                }),
                TokenType::File,
                self.expires_in_secs,
                None,
            )
            .await?;
        Ok(format!(
            "{}/file/{folder}/{file_id}?token={token}",
            self.server_url.trim_end_matches('/')
        ))
    }
}

pub async fn sign_search_avatars(
    result: &mut Value,
    signer: &FileUrlSigner,
    workspace_id: Uuid,
) -> AuthResult<()> {
    let Some(edges) = result.get_mut("edges").and_then(Value::as_array_mut) else {
        return Ok(());
    };
    let mut signed_indexes = vec![false; edges.len()];
    let mut pending = Vec::new();
    for (index, edge) in edges.iter().enumerate() {
        let Some(node) = edge.get("node").and_then(Value::as_object) else {
            continue;
        };
        if node.get("objectNameSingular").and_then(Value::as_str) != Some("workspaceMember") {
            continue;
        }
        let raw_url = node
            .get("imageUrl")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if let Some(file_id) = core_picture_file_id(raw_url) {
            pending.push((index, file_id));
        }
    }
    let mut tasks = tokio::task::JoinSet::new();
    for (index, file_id) in pending {
        let signer = signer.clone();
        tasks.spawn(async move { (index, signer.signed_url(file_id, workspace_id).await) });
    }
    while let Some(task) = tasks.join_next().await {
        let (index, result) = task.map_err(|error| AuthError::internal(error.to_string()))?;
        let signed_url = result?;
        if let Some(node) = edges
            .get_mut(index)
            .and_then(|edge| edge.get_mut("node"))
            .and_then(Value::as_object_mut)
        {
            signed_indexes[index] = true;
            node.insert("imageUrl".to_string(), Value::String(signed_url));
        }
    }
    for (index, edge) in edges.iter_mut().enumerate() {
        let Some(node) = edge.get_mut("node").and_then(Value::as_object_mut) else {
            continue;
        };
        if !signed_indexes[index]
            && node.get("objectNameSingular").and_then(Value::as_str) == Some("workspaceMember")
        {
            node.insert("imageUrl".to_string(), Value::String(String::new()));
        }
    }
    Ok(())
}

pub fn router() -> axum::Router<AppState> {
    axum::Router::new()
        .route("/file/{folder}/{id}", get(file_download))
        .merge(upload::router())
}

async fn file_download(
    State(state): State<AppState>,
    AxumPath((folder, id)): AxumPath<(String, String)>,
    Query(parameters): Query<HashMap<String, String>>,
    headers: HeaderMap,
) -> Response {
    let Some(folder) = FileFolder::parse(&folder) else {
        return file_error(StatusCode::NOT_FOUND);
    };
    if folder == FileFolder::RecordExport {
        return record_export_request(state, &id, &parameters, headers).await;
    }
    let file_id = match Uuid::parse_str(&id) {
        Ok(file_id) => file_id,
        Err(_) => return file_error(StatusCode::NOT_FOUND),
    };
    let Some(token) = parameters.get("token") else {
        return file_error(StatusCode::FORBIDDEN);
    };
    let payload = match state
        .jwt
        .verify_typed_with_expiration(token, TokenType::File, folder.enforces_expiration())
        .await
    {
        Ok(payload) => payload,
        Err(_) => return file_error(StatusCode::FORBIDDEN),
    };
    let Some(workspace_id) = payload
        .get("workspaceId")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
    else {
        return file_error(StatusCode::FORBIDDEN);
    };
    if payload.get("exp").and_then(Value::as_i64).is_none()
        || payload.get("fileId").and_then(Value::as_str) != Some(file_id.to_string().as_str())
        || payload.get("sub").and_then(Value::as_str) != Some(workspace_id.to_string().as_str())
    {
        return file_error(StatusCode::FORBIDDEN);
    }
    let record = match sqlx::query_as::<_, (i64, String, String, Uuid)>(
        "SELECT f.size, f.path, f.\"mimeType\", a.\"universalIdentifier\" \
         FROM core.file f JOIN core.application a ON a.id = f.\"applicationId\" \
         AND a.\"workspaceId\" = f.\"workspaceId\" \
         JOIN core.workspace w ON w.id = f.\"workspaceId\" \
         WHERE f.id = $1 AND f.\"workspaceId\" = $2 AND f.\"deletedAt\" IS NULL \
         AND a.\"deletedAt\" IS NULL AND f.status = 'UPLOADED' \
         AND f.\"applicationRegistrationId\" IS NULL AND f.\"isStaticAsset\" = false \
         AND (f.path LIKE 'core-picture/%' OR w.\"suspendedAt\" IS NULL) \
         AND f.path LIKE $3",
    )
    .bind(file_id)
    .bind(workspace_id)
    .bind(folder.pattern())
    .fetch_optional(&state.core_pool)
    .await
    {
        Ok(Some(record)) => record,
        Ok(None) => return file_error(StatusCode::NOT_FOUND),
        Err(_) => return file_error(StatusCode::INTERNAL_SERVER_ERROR),
    };
    if !folder.allows_mime_type(&record.2) {
        return file_error(StatusCode::NOT_FOUND);
    }
    let Ok(size) = u64::try_from(record.0) else {
        return file_error(StatusCode::NOT_FOUND);
    };
    let Some(relative_path) = safe_relative_path(&record.1) else {
        return file_error(StatusCode::NOT_FOUND);
    };
    let Some(resource_path) = relative_path
        .strip_prefix(folder.as_str())
        .ok()
        .and_then(|path| path.to_str())
    else {
        return file_error(StatusCode::NOT_FOUND);
    };
    let location = FileLocation {
        workspace_id,
        application_universal_identifier: record.3,
        folder,
    };
    let storage = match file_storage(&state) {
        Ok(storage) => storage,
        Err(_) => return file_error(StatusCode::INTERNAL_SERVER_ERROR),
    };
    let disposition = content_disposition(&record.2);

    let presigned_url = match storage.presigned_download_url(
        &location,
        resource_path,
        crate::file::upload::presigned_url_expires_in(),
        &record.2,
        disposition.to_str().unwrap_or_default(),
        folder.cache_control(),
    ) {
        Ok(url) => url,
        Err(error) => return file_error(storage_error_status(&error)),
    };

    if let Some(url) = presigned_url {
        let Ok(url) = HeaderValue::from_str(&url) else {
            return file_error(StatusCode::INTERNAL_SERVER_ERROR);
        };
        let mut response = file_error(StatusCode::FOUND);

        response.headers_mut().insert(header::LOCATION, url);

        return response;
    }

    let stored = match storage.metadata(&location, resource_path).await {
        Ok(Some(stored)) => stored,
        Ok(None) => return file_error(StatusCode::NOT_FOUND),
        Err(error) => return file_error(storage_error_status(&error)),
    };

    if stored.size != size {
        return file_error(StatusCode::NOT_FOUND);
    }

    let range = parse_byte_range(
        headers
            .get(header::RANGE)
            .and_then(|value| value.to_str().ok()),
        size,
    );
    let (status, start, length) = match range {
        ByteRange::Full => (StatusCode::OK, 0, size),
        ByteRange::Partial { start, length } => (StatusCode::PARTIAL_CONTENT, start, length),
        ByteRange::Unsatisfiable => {
            let mut response = file_error(StatusCode::RANGE_NOT_SATISFIABLE);
            if let Ok(value) = HeaderValue::from_str(&format!("bytes */{size}")) {
                response.headers_mut().insert(header::CONTENT_RANGE, value);
            }
            return response;
        }
    };
    let body = match storage
        .open_read(&location, resource_path, start, length)
        .await
    {
        Ok(body) => body,
        Err(error) => return file_error(storage_error_status(&error)),
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    let response_headers = response.headers_mut();
    response_headers.insert(
        header::CONTENT_TYPE,
        mime_header(&record.2)
            .unwrap_or_else(|| HeaderValue::from_static("application/octet-stream")),
    );
    response_headers.insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&length.to_string())
            .unwrap_or_else(|_| HeaderValue::from_static("0")),
    );
    response_headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response_headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if let Some(value) = folder
        .cache_control()
        .and_then(|value| HeaderValue::from_str(value).ok())
    {
        response_headers.insert(header::CACHE_CONTROL, value);
    }
    response_headers.insert(header::CONTENT_DISPOSITION, disposition);
    if status == StatusCode::PARTIAL_CONTENT {
        if let Ok(value) =
            HeaderValue::from_str(&format!("bytes {}-{}/{}", start, start + length - 1, size))
        {
            response_headers.insert(header::CONTENT_RANGE, value);
        }
    }
    response
}

struct RecordExportDownloadCleanup {
    state: AppState,
    workspace_id: Uuid,
    file_id: Uuid,
    location: FileLocation,
    resource_path: String,
}

impl Drop for RecordExportDownloadCleanup {
    fn drop(&mut self) {
        let state = self.state.clone();
        let workspace_id = self.workspace_id;
        let file_id = self.file_id;
        let location = self.location;
        let resource_path = self.resource_path.clone();
        tokio::spawn(async move {
            crate::query::record_export::delete_export_file(
                &state,
                workspace_id,
                file_id,
                &location,
                &resource_path,
            )
            .await;
        });
    }
}

async fn record_export_request(
    state: AppState,
    id: &str,
    parameters: &HashMap<String, String>,
    headers: HeaderMap,
) -> Response {
    let refusal = || {
        record_export_error(
            StatusCode::FORBIDDEN,
            "Invalid or expired export download link.",
        )
    };
    let mut parts = match Request::builder()
        .uri("/")
        .body(())
        .map(|request| request.into_parts().0)
    {
        Ok(parts) => parts,
        Err(_) => {
            return record_export_error(StatusCode::INTERNAL_SERVER_ERROR, "Export download failed")
        }
    };
    parts.headers = headers.clone();
    let auth =
        match crate::auth::middleware::AuthContext::from_request_parts(&mut parts, &state).await {
            Ok(auth) => auth,
            Err(_) => return crate::app_billing::forbidden_resource(),
        };
    let Some(token) = parameters.get("token") else {
        return refusal();
    };
    let Ok(payload) = state
        .jwt
        .verify_typed_with_expiration(
            token,
            TokenType::File,
            FileFolder::RecordExport.enforces_expiration(),
        )
        .await
    else {
        return refusal();
    };
    let Some(file_id) = Uuid::parse_str(id).ok() else {
        return refusal();
    };
    let Some(workspace_id) = payload
        .get("workspaceId")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
    else {
        return refusal();
    };
    if payload.get("exp").and_then(Value::as_i64).is_none()
        || payload.get("fileId").and_then(Value::as_str) != Some(file_id.to_string().as_str())
        || payload.get("sub").and_then(Value::as_str) != Some(workspace_id.to_string().as_str())
    {
        return refusal();
    }
    record_export_download(state, file_id, headers, payload, auth).await
}

async fn record_export_download(
    state: AppState,
    file_id: Uuid,
    headers: HeaderMap,
    payload: Value,
    auth: crate::auth::middleware::AuthContext,
) -> Response {
    if let Err(error) = crate::query::record_export::validate_export_download(
        &state, &auth, &payload, &headers, file_id,
    )
    .await
    {
        if error.message == "Access permissions have changed. Please create a new export." {
            cleanup_record_export(&state, file_id, token_workspace_id(&payload)).await;
        }
        let status = match error.code {
            crate::metadata::api::errors::FORBIDDEN
            | crate::metadata::api::errors::UNAUTHENTICATED => StatusCode::FORBIDDEN,
            crate::metadata::api::errors::NOT_FOUND => StatusCode::NOT_FOUND,
            crate::metadata::api::errors::CONFLICT => StatusCode::CONFLICT,
            crate::metadata::api::errors::INTERNAL_SERVER_ERROR => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
            _ => StatusCode::BAD_REQUEST,
        };
        return record_export_error(status, &error.message);
    }
    let Some(workspace_id) = auth.workspace_id else {
        return record_export_error(
            StatusCode::FORBIDDEN,
            "Invalid or expired export download link.",
        );
    };
    let path = format!("record-export/{file_id}.csv");
    let standard_application_id = match Uuid::parse_str(
        crate::metadata::names::TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER,
    ) {
        Ok(id) => id,
        Err(_) => {
            return record_export_error(StatusCode::INTERNAL_SERVER_ERROR, "Export download failed")
        }
    };
    let claimed = sqlx::query_as::<_, (i64, String, String, Uuid)>(
        "UPDATE core.file f SET settings = COALESCE(f.settings, '{}'::jsonb) || jsonb_build_object('downloadClaimed', true) FROM core.application a WHERE f.id = $1 AND f.\"workspaceId\" = $2 AND f.\"applicationId\" = a.id AND a.\"workspaceId\" = $2 AND a.\"universalIdentifier\" = $3 AND f.path = $4 AND f.status = 'UPLOADED' AND f.\"deletedAt\" IS NULL AND f.\"mimeType\" = 'text/csv' AND COALESCE(f.settings->>'downloadClaimed', 'false') <> 'true' RETURNING f.size, f.path, f.\"mimeType\", a.\"universalIdentifier\"",
    )
    .bind(file_id)
    .bind(workspace_id)
    .bind(standard_application_id)
    .bind(&path)
    .fetch_optional(&state.core_pool)
    .await;
    let record = match claimed {
        Ok(Some(record)) => record,
        Ok(None) => {
            let claimed: Option<(bool,)> = sqlx::query_as(
                "SELECT COALESCE(settings->>'downloadClaimed', 'false') = 'true' FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 AND path = $3 AND status = 'UPLOADED'",
            )
            .bind(file_id)
            .bind(workspace_id)
            .bind(&path)
            .fetch_optional(&state.core_pool)
            .await
            .unwrap_or(None);
            return match claimed {
                Some((true,)) => record_export_error(
                    StatusCode::CONFLICT,
                    "This export download has already started or expired.",
                ),
                _ => record_export_error(StatusCode::NOT_FOUND, "Export not found."),
            };
        }
        Err(_) => {
            return record_export_error(StatusCode::INTERNAL_SERVER_ERROR, "Export download failed")
        }
    };
    let filename = payload
        .get("filename")
        .and_then(Value::as_str)
        .map(safe_record_export_filename)
        .unwrap_or_else(|| format!("{file_id}.csv"));
    let Ok(size) = u64::try_from(record.0) else {
        crate::query::record_export::delete_export_file(
            &state,
            workspace_id,
            file_id,
            &FileLocation {
                workspace_id,
                application_universal_identifier: standard_application_id,
                folder: FileFolder::RecordExport,
            },
            &format!("{file_id}.csv"),
        )
        .await;
        return record_export_error(StatusCode::NOT_FOUND, "Export not found.");
    };
    let Some(relative_path) = safe_relative_path(&record.1) else {
        return record_export_error(StatusCode::NOT_FOUND, "Export not found.");
    };
    let Some(resource_path) = relative_path
        .strip_prefix(FileFolder::RecordExport.as_str())
        .ok()
        .and_then(|path| path.to_str())
    else {
        return record_export_error(StatusCode::NOT_FOUND, "Export not found.");
    };
    let location = FileLocation {
        workspace_id,
        application_universal_identifier: record.3,
        folder: FileFolder::RecordExport,
    };
    let storage = match file_storage(&state) {
        Ok(storage) => storage,
        Err(_) => {
            return record_export_error(StatusCode::INTERNAL_SERVER_ERROR, "Export download failed")
        }
    };
    let body = match storage.open_read(&location, resource_path, 0, size).await {
        Ok(body) => body,
        Err(error) => {
            crate::query::record_export::delete_export_file(
                &state,
                workspace_id,
                file_id,
                &location,
                resource_path,
            )
            .await;
            let status = storage_error_status(&error);
            return record_export_error(status, "Export not found.");
        }
    };
    if let Err(error) = crate::query::record_export::validate_export_download(
        &state, &auth, &payload, &headers, file_id,
    )
    .await
    {
        drop(body);
        cleanup_record_export(&state, file_id, Some(workspace_id)).await;
        return record_export_error(StatusCode::FORBIDDEN, &error.message);
    }
    let cleanup = RecordExportDownloadCleanup {
        state,
        workspace_id,
        file_id,
        location,
        resource_path: resource_path.to_string(),
    };
    let stream = async_stream::stream! {
        let _cleanup = cleanup;
        let mut chunks = body.into_data_stream();
        while let Some(chunk) = chunks.next().await {
            yield chunk;
        }
    };
    let mut response = Response::new(Body::from_stream(stream));
    *response.status_mut() = StatusCode::OK;
    let response_headers = response.headers_mut();
    response_headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    response_headers.insert(CONTENT_LENGTH, HeaderValue::from(size));
    response_headers.insert(
        CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("attachment; filename={filename}"))
            .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    response_headers.insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    response_headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    response
}

fn token_workspace_id(payload: &Value) -> Option<Uuid> {
    payload
        .get("workspaceId")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
}

async fn cleanup_record_export(state: &AppState, file_id: Uuid, workspace_id: Option<Uuid>) {
    let Some(workspace_id) = workspace_id else {
        return;
    };
    let Ok(application_universal_identifier) =
        Uuid::parse_str(crate::metadata::names::TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
    else {
        return;
    };
    crate::query::record_export::delete_export_file(
        state,
        workspace_id,
        file_id,
        &FileLocation {
            workspace_id,
            application_universal_identifier,
            folder: FileFolder::RecordExport,
        },
        &format!("{file_id}.csv"),
    )
    .await;
}

fn safe_record_export_filename(filename: &str) -> String {
    let stem = filename.strip_suffix(".csv").unwrap_or(filename);
    let stem = stem
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    format!("{stem}.csv")
}

fn record_export_error(status: StatusCode, message: &str) -> Response {
    let error = match status {
        StatusCode::UNAUTHORIZED => "Unauthorized",
        StatusCode::FORBIDDEN => "Forbidden",
        StatusCode::NOT_FOUND => "Not Found",
        StatusCode::CONFLICT => "Conflict",
        StatusCode::BAD_REQUEST => "Bad Request",
        _ => "Internal Server Error",
    };
    crate::routes::provider_envelope::json_body(
        status,
        format!(
            "{{\"message\":\"{}\",\"error\":\"{error}\",\"statusCode\":{}}}",
            crate::routes::provider_envelope::escape_json_string(message),
            status.as_u16(),
        ),
    )
}

fn file_error(status: StatusCode) -> Response {
    (status, Body::empty()).into_response()
}

fn storage_error_status(error: &StorageError) -> StatusCode {
    match error {
        StorageError::FileNotFound | StorageError::AccessDenied | StorageError::InvalidPath(_) => {
            StatusCode::NOT_FOUND
        }
        StorageError::PreconditionFailed(_) | StorageError::Backend(_) => {
            StatusCode::INTERNAL_SERVER_ERROR
        }
    }
}

fn core_picture_file_id(raw_url: &str) -> Option<Uuid> {
    let url = reqwest::Url::parse(raw_url).ok()?;
    let mut segments = url.path_segments()?;
    if segments.next()? != "file" || segments.next()? != "core-picture" {
        return None;
    }
    let file_id = Uuid::parse_str(segments.next()?).ok()?;
    if segments.next().is_some() {
        return None;
    }
    Some(file_id)
}

fn safe_relative_path(raw_path: &str) -> Option<PathBuf> {
    if raw_path.is_empty() || raw_path.contains(['\0', '\\']) {
        return None;
    }
    let path = Path::new(raw_path);
    if path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir
                    | Component::RootDir
                    | Component::CurDir
                    | Component::Prefix(_)
            )
        })
    {
        return None;
    }
    Some(path.to_path_buf())
}

#[cfg(test)]
fn resolve_local_path(
    storage_root: &Path,
    workspace_id: Uuid,
    application_id: Uuid,
    relative_path: &Path,
) -> Option<PathBuf> {
    let root = storage_root.canonicalize().ok()?;
    let expected = root
        .join(workspace_id.to_string())
        .join(application_id.to_string())
        .canonicalize()
        .ok()?;
    let candidate = expected.join(relative_path).canonicalize().ok()?;
    (candidate.starts_with(&root) && candidate.starts_with(&expected)).then_some(candidate)
}

#[cfg(all(test, target_os = "linux"))]
fn opened_file_within_storage(
    file: &File,
    storage_root: &Path,
    workspace_id: Uuid,
    application_id: Uuid,
) -> bool {
    let root = storage_root.canonicalize().ok();
    let expected = root.as_ref().and_then(|root| {
        root.join(workspace_id.to_string())
            .join(application_id.to_string())
            .canonicalize()
            .ok()
    });
    let (Some(root), Some(expected)) = (root, expected) else {
        return false;
    };
    if !expected.starts_with(&root) {
        return false;
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::canonicalize(format!("/proc/self/fd/{}", file.as_raw_fd()))
            .map(|path| path.starts_with(&root) && path.starts_with(&expected))
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = file;
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ByteRange {
    Full,
    Partial { start: u64, length: u64 },
    Unsatisfiable,
}

fn parse_byte_range(value: Option<&str>, size: u64) -> ByteRange {
    let Some(value) = value else {
        return ByteRange::Full;
    };
    let Some((unit, value)) = value.split_once('=') else {
        return ByteRange::Full;
    };

    if !unit.eq_ignore_ascii_case("bytes") {
        return ByteRange::Full;
    }
    if value.contains(',') {
        return ByteRange::Full;
    }
    let Some((start, end)) = value.split_once('-') else {
        return ByteRange::Full;
    };
    if start.is_empty() {
        let Ok(suffix) = end.parse::<u64>() else {
            return ByteRange::Full;
        };
        if suffix == 0 || size == 0 {
            return ByteRange::Unsatisfiable;
        }
        let length = suffix.min(size);
        return ByteRange::Partial {
            start: size - length,
            length,
        };
    }
    let Ok(start) = start.parse::<u64>() else {
        return ByteRange::Full;
    };
    if start >= size {
        return ByteRange::Unsatisfiable;
    }
    let end = if end.is_empty() {
        size - 1
    } else {
        let Ok(end) = end.parse::<u64>() else {
            return ByteRange::Full;
        };
        if end < start {
            return ByteRange::Full;
        }
        end.min(size - 1)
    };
    ByteRange::Partial {
        start,
        length: end - start + 1,
    }
}

fn mime_header(value: &str) -> Option<HeaderValue> {
    let value = value.trim();
    if value.is_empty() || value.chars().any(|character| character.is_control()) {
        return None;
    }
    HeaderValue::from_str(value).ok()
}

fn content_disposition(mime_type: &str) -> HeaderValue {
    let inline = matches!(
        mime_type,
        "image/jpeg"
            | "image/png"
            | "image/gif"
            | "image/webp"
            | "image/avif"
            | "image/bmp"
            | "image/tiff"
            | "application/pdf"
            | "text/plain"
            | "audio/mpeg"
            | "audio/wav"
            | "audio/ogg"
            | "video/mp4"
            | "video/webm"
            | "video/ogg"
            | "image/x-icon"
    );
    if inline {
        HeaderValue::from_static("inline")
    } else {
        HeaderValue::from_static("attachment")
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::query::runner::test_support::drop_workspace;
    use crate::query::runner::test_support::seeded_workspace;
    use crate::query::runner::test_support::DB_TEST_LOCK;

    #[tokio::test]
    async fn signed_local_files_enforce_workspace_folder_expiry_and_ranges() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let mut seeded = seeded_workspace(&url).await.expect("seeded file workspace");
        let root = std::env::temp_dir().join(format!("nudge-file-db-{}", Uuid::new_v4()));
        let mut config = (*seeded.state.config).clone();
        config.storage_local_path = root.clone();
        seeded.state.config = Arc::new(config);

        let application_id: (Uuid,) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("workspace application");
        let universal_id: (Uuid,) =
            sqlx::query_as("SELECT \"universalIdentifier\" FROM core.application WHERE id = $1")
                .bind(application_id.0)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("application universal identifier");
        let application_directory = root
            .join(seeded.workspace_id.to_string())
            .join(universal_id.0.to_string());
        std::fs::create_dir_all(application_directory.join("core-picture"))
            .expect("creating picture directory");
        std::fs::create_dir_all(application_directory.join("files-field"))
            .expect("creating files directory");
        std::fs::write(
            application_directory.join("core-picture/avatar.png"),
            b"avatar-bytes",
        )
        .expect("writing avatar");
        std::fs::write(
            application_directory.join("files-field/note.txt"),
            b"note-bytes",
        )
        .expect("writing note");

        let picture_id = Uuid::new_v4();
        let files_id = Uuid::new_v4();
        insert_file(
            &seeded.state,
            seeded.workspace_id,
            application_id.0,
            picture_id,
            "core-picture/avatar.png",
            "image/png",
            b"avatar-bytes".len() as i64,
        )
        .await;
        insert_file(
            &seeded.state,
            seeded.workspace_id,
            application_id.0,
            files_id,
            "files-field/note.txt",
            "text/plain",
            b"note-bytes".len() as i64,
        )
        .await;

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("binding file server");
        let address = listener.local_addr().expect("file server address");
        let server_state = seeded.state.clone();
        let server = tokio::spawn(async move {
            axum::serve(listener, crate::routes::router(server_state))
                .await
                .expect("file server");
        });
        let client = reqwest::Client::new();
        let token = file_token(&seeded.state, seeded.workspace_id, picture_id, 60).await;
        let response = client
            .get(format!(
                "http://{address}/file/core-picture/{picture_id}?token={token}"
            ))
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("picture response");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-type"], "image/png");
        assert_eq!(response.headers()["content-disposition"], "inline");
        assert_eq!(response.headers()["content-length"], "12");
        assert_eq!(response.headers()["x-content-type-options"], "nosniff");
        assert_eq!(response.headers()["accept-ranges"], "bytes");
        assert_eq!(
            response.bytes().await.expect("picture body").as_ref(),
            b"avatar-bytes".as_slice()
        );

        let response = client
            .get(format!(
                "http://{address}/file/core-picture/{picture_id}?token={token}"
            ))
            .header(header::RANGE, "bytes=2-5")
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("range response");
        assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(response.headers()["content-range"], "bytes 2-5/12");
        assert_eq!(
            response.bytes().await.expect("range body").as_ref(),
            b"atar".as_slice()
        );

        let expired_picture = file_token(&seeded.state, seeded.workspace_id, picture_id, 0).await;
        let response = client
            .get(format!(
                "http://{address}/file/core-picture/{picture_id}?token={expired_picture}"
            ))
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("expired picture response");
        assert_eq!(response.status(), StatusCode::OK);

        let expired_files = file_token(&seeded.state, seeded.workspace_id, files_id, 0).await;
        let response = client
            .get(format!(
                "http://{address}/file/files-field/{files_id}?token={expired_files}"
            ))
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("expired files response");
        assert_eq!(response.status(), StatusCode::FORBIDDEN);

        let wrong_workspace = file_token(&seeded.state, Uuid::new_v4(), picture_id, 60).await;
        let response = client
            .get(format!(
                "http://{address}/file/core-picture/{picture_id}?token={wrong_workspace}"
            ))
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("cross-workspace response");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        let valid_files = file_token(&seeded.state, seeded.workspace_id, files_id, 60).await;
        let response = client
            .get(format!(
                "http://{address}/file/files-field/{files_id}?token={valid_files}"
            ))
            .header(header::ACCEPT_ENCODING, "gzip")
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("files response");
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()["content-disposition"], "inline");
        assert!(!response.headers().contains_key(header::CONTENT_ENCODING));
        assert_eq!(
            response.bytes().await.expect("files body").as_ref(),
            b"note-bytes".as_slice()
        );

        sqlx::query("UPDATE core.workspace SET \"suspendedAt\" = now() WHERE id = $1")
            .bind(seeded.workspace_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("suspending workspace");
        let response = client
            .get(format!(
                "http://{address}/file/files-field/{files_id}?token={valid_files}"
            ))
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("suspended files response");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let response = client
            .get(format!(
                "http://{address}/file/core-picture/{picture_id}?token={token}"
            ))
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("suspended picture response");
        assert_eq!(response.status(), StatusCode::OK);
        sqlx::query("UPDATE core.workspace SET \"suspendedAt\" = NULL WHERE id = $1")
            .bind(seeded.workspace_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("restoring workspace");

        sqlx::query("UPDATE core.file SET \"deletedAt\" = now() WHERE id = $1")
            .bind(picture_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("deleting picture");
        let response = client
            .get(format!(
                "http://{address}/file/core-picture/{picture_id}?token={token}"
            ))
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("deleted picture response");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        let traversal_id = Uuid::new_v4();
        insert_file(
            &seeded.state,
            seeded.workspace_id,
            application_id.0,
            traversal_id,
            "core-picture/../../etc/passwd",
            "image/png",
            1,
        )
        .await;
        let traversal_token =
            file_token(&seeded.state, seeded.workspace_id, traversal_id, 60).await;
        let response = client
            .get(format!(
                "http://{address}/file/core-picture/{traversal_id}?token={traversal_token}"
            ))
            .send()
            .await
            .map_err(|_| "file request failed")
            .expect("traversal response");
        assert_eq!(response.status(), StatusCode::NOT_FOUND);

        server.abort();
        drop_workspace(&seeded).await;
        std::fs::remove_dir_all(root).expect("removing file fixture");
    }

    async fn insert_file(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        id: Uuid,
        path: &str,
        mime_type: &str,
        size: i64,
    ) {
        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\") \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(id)
        .bind(size)
        .bind(workspace_id)
        .bind(application_id)
        .bind(path)
        .bind(mime_type)
        .execute(&state.core_pool)
        .await
        .expect("inserting file fixture");
    }

    async fn file_token(
        state: &AppState,
        workspace_id: Uuid,
        file_id: Uuid,
        expires_in_secs: u64,
    ) -> String {
        state
            .jwt
            .sign(
                json!({
                    "workspaceId": workspace_id.to_string(),
                    "fileId": file_id.to_string(),
                    "sub": workspace_id.to_string(),
                }),
                TokenType::File,
                expires_in_secs,
                None,
            )
            .await
            .expect("file token")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_picture_ids_require_the_upstream_absolute_path_shape() {
        let id = Uuid::from_u128(7);
        assert_eq!(
            core_picture_file_id(&format!(
                "https://cdn.example/file/core-picture/{id}?token=old"
            )),
            Some(id)
        );
        assert_eq!(
            core_picture_file_id(&format!("/file/core-picture/{id}")),
            None
        );
        assert_eq!(
            core_picture_file_id(&format!("https://cdn.example/file/files-field/{id}")),
            None
        );
        assert_eq!(core_picture_file_id("not a url"), None);
    }

    #[test]
    fn relative_paths_reject_traversal_and_platform_prefixes() {
        assert_eq!(
            safe_relative_path("core-picture/avatar.png"),
            Some(PathBuf::from("core-picture/avatar.png"))
        );
        for value in [
            "",
            "/core-picture/avatar.png",
            "../avatar.png",
            "core-picture/../avatar.png",
            "core-picture\\avatar.png",
            "core-picture/\0avatar.png",
        ] {
            assert_eq!(safe_relative_path(value), None, "{value:?}");
        }
    }

    #[test]
    fn byte_ranges_cover_full_open_suffix_and_invalid_forms() {
        assert_eq!(parse_byte_range(None, 10), ByteRange::Full);
        assert_eq!(parse_byte_range(Some("items=1-2"), 10), ByteRange::Full);
        assert_eq!(parse_byte_range(Some("bytes=1-2,4-5"), 10), ByteRange::Full);
        assert_eq!(parse_byte_range(Some("bytes=4-2"), 10), ByteRange::Full);
        assert_eq!(
            parse_byte_range(Some("bytes=2-4"), 10),
            ByteRange::Partial {
                start: 2,
                length: 3
            }
        );
        assert_eq!(
            parse_byte_range(Some("bytes=4-"), 10),
            ByteRange::Partial {
                start: 4,
                length: 6
            }
        );
        assert_eq!(
            parse_byte_range(Some("bytes=-3"), 10),
            ByteRange::Partial {
                start: 7,
                length: 3
            }
        );
        assert_eq!(
            parse_byte_range(Some("bytes=-0"), 10),
            ByteRange::Unsatisfiable
        );
        assert_eq!(
            parse_byte_range(Some("bytes=10-"), 10),
            ByteRange::Unsatisfiable
        );
        assert_eq!(
            parse_byte_range(Some("bytes=0-1"), 0),
            ByteRange::Unsatisfiable
        );
    }

    #[test]
    fn content_disposition_matches_the_upstream_inline_allowlist() {
        assert_eq!(
            content_disposition("image/png"),
            HeaderValue::from_static("inline")
        );
        assert_eq!(
            content_disposition("image/svg+xml"),
            HeaderValue::from_static("attachment")
        );
        assert_eq!(
            content_disposition("audio/mp3"),
            HeaderValue::from_static("attachment")
        );
        assert_eq!(
            content_disposition("application/pdf"),
            HeaderValue::from_static("inline")
        );
    }

    #[test]
    fn core_pictures_enforce_the_upstream_mime_allowlist() {
        for mime_type in [
            "image/gif",
            "image/jpeg",
            "image/png",
            "image/svg+xml",
            "image/webp",
        ] {
            assert!(FileFolder::CorePicture.allows_mime_type(mime_type));
        }
        assert!(!FileFolder::CorePicture.allows_mime_type("text/html"));
        assert!(FileFolder::FilesField.allows_mime_type("text/html"));
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn open_descriptor_verification_rejects_files_outside_storage() {
        let root = std::env::temp_dir().join(format!("nudge-file-fd-{}", Uuid::new_v4()));
        let workspace_id = Uuid::from_u128(3);
        let application_id = Uuid::from_u128(4);
        let directory = root
            .join(workspace_id.to_string())
            .join(application_id.to_string());
        std::fs::create_dir_all(&directory).expect("creating descriptor fixture");
        std::fs::write(directory.join("avatar.png"), b"avatar")
            .expect("writing descriptor fixture");
        let inside = File::open(directory.join("avatar.png"))
            .await
            .expect("opening inside file");
        let outside = File::open("/etc/passwd")
            .await
            .expect("opening outside file");
        assert!(opened_file_within_storage(
            &inside,
            &root,
            workspace_id,
            application_id
        ));
        assert!(!opened_file_within_storage(
            &outside,
            &root,
            workspace_id,
            application_id
        ));
        std::fs::remove_dir_all(root).expect("removing descriptor fixture");
    }

    #[cfg(unix)]
    #[test]
    fn local_resolution_rejects_symlink_escapes() {
        let root = std::env::temp_dir().join(format!("nudge-file-test-{}", Uuid::new_v4()));
        let workspace_id = Uuid::from_u128(1);
        let application_id = Uuid::from_u128(2);
        let workspace = root.join(workspace_id.to_string());
        let application = workspace.join(application_id.to_string());
        std::fs::create_dir_all(&application).expect("creating fixture directories");
        std::fs::write(application.join("avatar.png"), b"avatar").expect("writing fixture");
        std::os::unix::fs::symlink("/etc/passwd", application.join("escape.png"))
            .expect("creating escape symlink");
        assert_eq!(
            resolve_local_path(&root, workspace_id, application_id, Path::new("avatar.png")),
            Some(
                application
                    .canonicalize()
                    .expect("canonical application")
                    .join("avatar.png")
            )
        );
        assert_eq!(
            resolve_local_path(&root, workspace_id, application_id, Path::new("escape.png")),
            None
        );
        std::fs::remove_dir_all(root).expect("removing fixture directories");
    }
    fn record_export_state() -> AppState {
        let url = "postgres://postgres:postgres@127.0.0.1:5444/nudge_file_record_export_test";
        let mut config = crate::query::runner::test_support::test_config(url.to_string());
        config.redis_url = "redis://127.0.0.1:6399".to_string();
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy(url)
            .expect("the lazy postgres pool");
        let signing_keys = Arc::new(crate::auth::signing_keys::SigningKeyManager::new(
            pool.clone(),
            vec!["record-export-refusal-test-secret".to_string()],
        ));
        let jwt = Arc::new(crate::auth::jwt_service::JwtService::new(
            "record-export-refusal-test-secret".to_string(),
            signing_keys.clone(),
        ));

        AppState {
            config: Arc::new(config),
            core_pool: pool,
            redis: redis::Client::open("redis://127.0.0.1:6399").expect("the test Redis client"),
            signing_keys,
            jwt,
            metadata_cache: Arc::new(crate::metadata::cache::WorkspaceFlatMapsCache::new()),
            permission_cache: Arc::new(crate::permissions::PermissionCache::new()),
            event_streams: crate::events::EventStreamRegistry::default(),
        }
    }

    async fn refusal_parts(response: Response) -> (StatusCode, String, String) {
        let status = response.status();
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("the refusal body");

        (
            status,
            content_type,
            String::from_utf8(bytes.to_vec()).expect("utf-8 refusal body"),
        )
    }

    async fn export_download(
        uri: &str,
        authorization: Option<&str>,
    ) -> (StatusCode, String, String) {
        use tower::ServiceExt;

        let mut builder = Request::builder().uri(uri);

        if let Some(value) = authorization {
            builder = builder.header(axum::http::header::AUTHORIZATION, value);
        }

        let response = router()
            .with_state(record_export_state())
            .oneshot(
                builder
                    .body(Body::empty())
                    .expect("the export download request"),
            )
            .await
            .expect("the file router answers");

        refusal_parts(response).await
    }

    #[tokio::test]
    async fn the_export_link_refusal_is_the_reference_raw_writer_body() {
        let (status, content_type, body) = refusal_parts(record_export_error(
            StatusCode::FORBIDDEN,
            "Invalid or expired export download link.",
        ))
        .await;

        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            content_type,
            crate::routes::provider_envelope::JSON_CONTENT_TYPE
        );
        assert_eq!(
            body,
            r#"{"message":"Invalid or expired export download link.","error":"Forbidden","statusCode":403}"#
        );
        assert_eq!(body.len(), 91);
    }

    #[tokio::test]
    async fn the_export_credential_is_required_before_the_link_token() {
        let (status, content_type, body) = export_download(
            "/file/record-export/20202020-ef5a-4822-9e08-cf6e4a4dcd6b",
            None,
        )
        .await;

        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            content_type,
            crate::routes::provider_envelope::JSON_CONTENT_TYPE
        );
        assert_eq!(
            body,
            r#"{"message":"Forbidden resource","error":"Forbidden","statusCode":403}"#
        );
        assert_eq!(body.len(), 69);
    }

    #[tokio::test]
    async fn a_rejected_export_credential_is_the_reference_forbidden_resource() {
        let (status, _, body) = export_download(
            "/file/record-export/20202020-ef5a-4822-9e08-cf6e4a4dcd6b?token=not-a-token",
            Some("Bearer garbage-not-a-jwt"),
        )
        .await;

        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            body,
            r#"{"message":"Forbidden resource","error":"Forbidden","statusCode":403}"#
        );
        assert_eq!(body.len(), 69);
    }

    #[tokio::test]
    async fn an_unparsable_export_identifier_never_answers_the_record_lookup_body() {
        let (status, _, body) = export_download(
            "/file/record-export/not-a-uuid",
            Some("Bearer garbage-not-a-jwt"),
        )
        .await;

        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(
            body,
            r#"{"message":"Forbidden resource","error":"Forbidden","statusCode":403}"#
        );
        assert_ne!(
            body,
            r#"{"statusCode":404,"message":"Export not found.","error":"Not Found"}"#
        );
    }
}
