use axum::body::Body;
use axum::extract::Path as AxumPath;
use axum::extract::Query;
use axum::extract::Request;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::put;
use chrono::DateTime;
use chrono::Utc;
use http_body_util::BodyExt;
use serde_json::json;
use serde_json::Value;
use uuid::Uuid;

use crate::auth::jwt_service::TokenType;
use crate::file::drivers::s3::S3DriverOptions;
use crate::file::folder::FileFolder;
use crate::file::mime::extract_file_info;
use crate::file::sanitizer::sanitize_svg;
use crate::file::storage::FileLocation;
use crate::file::storage::FileStorage;
use crate::file::storage::RawDriver;
use crate::file::storage::StorageError;
use crate::file::storage::ValidatedDriver;
use crate::file::validation::build_pending_upload_resource_path;
use crate::file::validation::file_extension;
use crate::file::validation::remove_file_folder_from_file_entity_path;
use crate::file::validation::validate_file_path;
use crate::file::FileUrlSigner;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::graphql::FieldSelection;
use crate::state::AppState;

pub const MAX_SANITIZABLE_SVG_BYTES: u64 = 3 * 1024 * 1024;
pub const FILE_CONTENT_SNIFF_BYTE_COUNT: u64 = 64 * 1024;
pub const COMPLETE_FILE_UPLOAD_DEADLINE_SECS: u64 = 60;
pub const PENDING_FILE_MAX_AGE_SECS: i64 = 24 * 60 * 60;
pub const RECORD_EXPORT_FILE_MAX_AGE_SECS: i64 = 60 * 60;
pub const TEMPORARY_FILE_EXPIRES_AFTER_SECS: i64 = 24 * 60 * 60;
pub const PENDING_FILE_CLEANUP_BATCH_SIZE: i64 = 200;
pub const DIRECT_UPLOAD_CONTENT_TYPE: &str = "application/octet-stream";

const STALE_TEMPORARY_FILE_CLAIM: &str = "UPDATE core.file \
     SET \"deletedAt\" = now(), \"updatedAt\" = now(), \
         settings = jsonb_set( \
             jsonb_set(settings, '{isTemporaryFile}', 'false'::jsonb, true), \
             '{toDelete}', 'true'::jsonb, true) \
     WHERE id = $1 AND \"workspaceId\" = $2 \
       AND status = 'UPLOADED'::core.file_status_enum \
       AND \"deletedAt\" IS NULL \
       AND settings @> '{\"isTemporaryFile\": true}'::jsonb \
       AND \"settings\"->>'expiresAt' <= to_char($3, 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
     RETURNING path";

const STALE_SOFT_DELETED_FILE_DELETE: &str = "DELETE FROM core.file \
     WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NOT NULL \
       AND (path LIKE 'files-field/%' OR settings @> '{\"toDelete\": true}'::jsonb)";

const STALE_RECORD_EXPORT_DELETE: &str = "DELETE FROM core.file \
     WHERE id = $1 AND \"workspaceId\" = $2 AND path LIKE 'record-export/%' \
       AND \"createdAt\" < $3 - make_interval(secs => $4)";

const PENDING_UPLOAD_DELETE: &str = "DELETE FROM core.file \
     WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
       AND status = 'PENDING'::core.file_status_enum";

const UPLOAD_CANCELLATION_CLAIM: &str = "UPDATE core.file \
     SET \"deletedAt\" = now(), \"updatedAt\" = now(), \
         settings = jsonb_set( \
             jsonb_set(COALESCE(settings, '{}'::jsonb), '{isTemporaryFile}', 'false'::jsonb, true), \
             '{toDelete}', 'true'::jsonb, true) \
     WHERE id = $1 AND \"workspaceId\" = $2 \
       AND ((\"deletedAt\" IS NULL \
             AND (status = 'PENDING'::core.file_status_enum \
                  OR (status = 'UPLOADED'::core.file_status_enum \
                      AND settings @> '{\"isTemporaryFile\": true}'::jsonb))) \
            OR settings @> '{\"toDelete\": true}'::jsonb) \
       AND ($3::text IS NULL OR settings->>'uploader' = $3) \
     RETURNING path";

const UPLOAD_CANCELLATION_CANDIDATE: &str =
    "SELECT id, \"workspaceId\", path, size, \"mimeType\", \
     status::text AS status, \"applicationId\", settings, \"createdAt\", \"deletedAt\" \
     FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 \
       AND (\"deletedAt\" IS NULL OR settings @> '{\"toDelete\": true}'::jsonb)";

const UPLOAD_CANCELLATION_FINISH: &str = "DELETE FROM core.file \
     WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NOT NULL \
       AND settings @> '{\"toDelete\": true}'::jsonb";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadErrorCode {
    BadRequest,
    FileNotFound,
    FileNotUploaded,
    FileSizeMismatch,
    FileTooLarge,
    StorageTimeout,
    StorageInconsistent,
}

impl UploadErrorCode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::BadRequest => "BAD_REQUEST",
            Self::FileNotFound => "FILE_NOT_FOUND",
            Self::FileNotUploaded => "FILE_NOT_UPLOADED",
            Self::FileSizeMismatch => "FILE_SIZE_MISMATCH",
            Self::FileTooLarge => "FILE_TOO_LARGE",
            Self::StorageTimeout => "STORAGE_TIMEOUT",
            Self::StorageInconsistent => "STORAGE_INCONSISTENT",
        }
    }
}

#[derive(Debug, Clone)]
pub struct UploadError {
    pub code: UploadErrorCode,
    pub message: String,
    pub user_friendly: &'static str,
}

impl UploadError {
    fn new(code: UploadErrorCode, message: impl Into<String>, user_friendly: &'static str) -> Self {
        Self {
            code,
            message: message.into(),
            user_friendly,
        }
    }

    pub fn status(&self) -> StatusCode {
        match self.code {
            UploadErrorCode::FileNotFound => StatusCode::NOT_FOUND,
            UploadErrorCode::FileTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            UploadErrorCode::StorageTimeout => StatusCode::GATEWAY_TIMEOUT,
            UploadErrorCode::StorageInconsistent => StatusCode::BAD_GATEWAY,
            UploadErrorCode::BadRequest
            | UploadErrorCode::FileNotUploaded
            | UploadErrorCode::FileSizeMismatch => StatusCode::BAD_REQUEST,
        }
    }

    pub fn graphql(&self) -> GraphQlError {
        let mapped = match self.code {
            UploadErrorCode::FileNotFound => GraphQlError::not_found(self.message.clone()),
            UploadErrorCode::StorageInconsistent => GraphQlError::internal(self.message.clone()),
            UploadErrorCode::StorageTimeout => {
                GraphQlError::new(self.message.clone(), "GRAPHQL_TIMEOUT")
            }
            _ => GraphQlError::user_input(self.message.clone()),
        };

        mapped.with_extensions(json!({
            "subCode": self.code.as_str(),
            "userFriendlyMessage": { "message": self.user_friendly },
        }))
    }
}

impl From<StorageError> for UploadError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::AccessDenied | StorageError::InvalidPath(_) => Self::new(
                UploadErrorCode::BadRequest,
                error.to_string(),
                "This file path is not allowed.",
            ),
            StorageError::FileNotFound => Self::new(
                UploadErrorCode::FileNotFound,
                error.to_string(),
                "File not found.",
            ),
            StorageError::PreconditionFailed(message) => Self::new(
                UploadErrorCode::StorageInconsistent,
                message,
                "File storage did not confirm the processed file. Please retry.",
            ),
            StorageError::Backend(message) => Self::new(
                UploadErrorCode::StorageInconsistent,
                message,
                "File storage did not respond. Please retry.",
            ),
        }
    }
}

#[derive(Debug, Clone)]
pub struct UploadTarget {
    pub file_id: Uuid,
    pub upload_url: String,
    pub content_type: String,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, sqlx::FromRow)]
struct StoredFileRow {
    id: Uuid,
    #[sqlx(rename = "workspaceId")]
    workspace_id: Option<Uuid>,
    path: String,
    size: i64,
    #[sqlx(rename = "mimeType")]
    mime_type: String,
    status: String,
    #[sqlx(rename = "applicationId")]
    application_id: Uuid,
    settings: Option<Value>,
    #[sqlx(rename = "createdAt")]
    created_at: DateTime<Utc>,
    #[sqlx(rename = "deletedAt")]
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone)]
struct UploadLocationParts {
    application_id: Uuid,
    application_universal_identifier: Uuid,
    folder: FileFolder,
    resource_path: String,
}

impl UploadLocationParts {
    fn location(&self, workspace_id: Uuid) -> FileLocation {
        FileLocation {
            workspace_id,
            application_universal_identifier: self.application_universal_identifier,
            folder: self.folder,
        }
    }
}

pub fn router() -> axum::Router<AppState> {
    axum::Router::new().route("/file-upload/{id}", put(upload_by_id))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StorageType {
    Local,
    S3,
}

pub fn file_storage(state: &AppState) -> Result<FileStorage, StorageError> {
    let driver = match storage_type()? {
        StorageType::Local => RawDriver::Local(crate::file::drivers::local::LocalDriver::new(
            state.config.storage_local_path.clone(),
        )),
        StorageType::S3 => RawDriver::S3(s3_driver().map_err(StorageError::Backend)?),
    };

    Ok(FileStorage::new(ValidatedDriver::new(driver)))
}

fn storage_type() -> Result<StorageType, StorageError> {
    let raw = std::env::var("STORAGE_TYPE")
        .unwrap_or_else(|_| String::from("local"))
        .trim()
        .to_ascii_lowercase();

    match raw.as_str() {
        "local" => Ok(StorageType::Local),
        "s_3" | "s3" => Ok(StorageType::S3),
        _ => Err(StorageError::Backend(format!(
            "Unsupported storage type: {raw}"
        ))),
    }
}

pub(crate) fn presigned_url_expires_in() -> u64 {
    std::env::var("STORAGE_S3_PRESIGNED_URL_EXPIRES_IN")
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .unwrap_or(900)
}

fn s3_driver() -> Result<crate::file::drivers::s3::S3Driver, String> {
    let credentials = match (
        std::env::var("STORAGE_S3_ACCESS_KEY_ID").ok(),
        std::env::var("STORAGE_S3_SECRET_ACCESS_KEY").ok(),
    ) {
        (Some(access_key_id), Some(secret_access_key)) => {
            Some(crate::file::drivers::s3::S3Credentials {
                access_key_id,
                secret_access_key,
            })
        }
        _ => None,
    };
    let presign_enabled = std::env::var("STORAGE_S3_PRESIGNED_URL_ENABLED")
        .ok()
        .map(|value| value.trim().to_ascii_lowercase())
        .is_some_and(|value| !matches!(value.as_str(), "false" | "0"));

    crate::file::drivers::s3::S3Driver::new(S3DriverOptions {
        bucket: std::env::var("STORAGE_S3_NAME").unwrap_or_default(),
        region: std::env::var("STORAGE_S3_REGION").unwrap_or_default(),
        endpoint: env_non_empty("STORAGE_S3_ENDPOINT"),
        presign_base: env_non_empty("STORAGE_S3_PRESIGNED_URL_BASE"),
        presign_enabled,
        credentials,
    })
}

fn env_non_empty(key: &str) -> Option<String> {
    std::env::var(key)
        .ok()
        .filter(|value| !value.trim().is_empty())
}

pub fn upload_principal(user_id: Option<Uuid>, api_key_id: Option<Uuid>) -> Option<String> {
    if let Some(user_id) = user_id {
        return Some(format!("user:{user_id}"));
    }

    api_key_id.map(|api_key_id| format!("api-key:{api_key_id}"))
}

#[allow(clippy::too_many_arguments)]
pub async fn create_file_upload(
    state: &AppState,
    workspace_id: Uuid,
    filename: &str,
    size: i64,
    folder: FileFolder,
    field_metadata_id: Option<Uuid>,
    field_metadata_universal_identifier: Option<Uuid>,
    uploader: Option<&str>,
) -> Result<UploadTarget, UploadError> {
    if !FileFolder::DIRECT_UPLOAD.contains(&folder) {
        return Err(UploadError::new(
            UploadErrorCode::BadRequest,
            format!("Direct upload is not supported for file folder {folder}"),
            "Direct upload is not supported for this file type.",
        ));
    }

    assert_valid_direct_upload_size(folder, size)?;

    let extension = file_extension(filename);

    if extension.eq_ignore_ascii_case("svg") && size as u64 > MAX_SANITIZABLE_SVG_BYTES {
        return Err(svg_too_large(format!(
            "declared size {size} exceeds the {MAX_SANITIZABLE_SVG_BYTES} byte limit"
        )));
    }

    let file_id = Uuid::new_v4();
    let name = if extension.is_empty() {
        file_id.to_string()
    } else {
        format!("{file_id}.{extension}")
    };
    let location = resolve_upload_location(
        state,
        workspace_id,
        folder,
        &name,
        field_metadata_id,
        field_metadata_universal_identifier,
    )
    .await?;

    let path = FileStorage::resource_path(folder, &location.resource_path);
    FileStorage::validate(&location.location(workspace_id), &location.resource_path)
        .map_err(UploadError::from)?;
    let stored_id = insert_pending_file(
        state,
        workspace_id,
        location.application_id,
        file_id,
        &path,
        size,
        uploader,
    )
    .await?;

    build_upload_target(
        state,
        location.location(workspace_id),
        stored_id,
        &location.resource_path,
        DIRECT_UPLOAD_CONTENT_TYPE.to_string(),
        size as u64,
    )
    .await
}

fn assert_valid_direct_upload_size(folder: FileFolder, size: i64) -> Result<(), UploadError> {
    let maximum = folder.max_file_size_bytes() as i64;

    if size <= 0 || size > maximum {
        return Err(UploadError::new(
            UploadErrorCode::FileTooLarge,
            format!("Invalid file size {size} (max {maximum} bytes)"),
            "The file is empty or exceeds the maximum allowed size.",
        ));
    }

    Ok(())
}

fn svg_too_large(detail: String) -> UploadError {
    UploadError::new(
        UploadErrorCode::FileTooLarge,
        format!("SVG cannot be sanitized: {detail}"),
        "This SVG is too large to be processed.",
    )
}

async fn resolve_upload_location(
    state: &AppState,
    workspace_id: Uuid,
    folder: FileFolder,
    name: &str,
    field_metadata_id: Option<Uuid>,
    field_metadata_universal_identifier: Option<Uuid>,
) -> Result<UploadLocationParts, UploadError> {
    if folder == FileFolder::FilesField {
        if field_metadata_id.is_none() && field_metadata_universal_identifier.is_none() {
            return Err(UploadError::new(
                UploadErrorCode::BadRequest,
                "fieldMetadataId or fieldMetadataUniversalIdentifier must be provided",
                "fieldMetadataId or fieldMetadataUniversalIdentifier must be provided",
            ));
        }

        let field_id = field_metadata_id;
        let field_universal_identifier = field_metadata_universal_identifier;
        let row = sqlx::query_as::<_, (Uuid, Uuid)>(
            "SELECT \"universalIdentifier\", \"applicationId\" FROM core.\"fieldMetadata\" \
             WHERE \"workspaceId\" = $1 \
             AND ($2::uuid IS NULL OR id = $2) \
             AND ($3::uuid IS NULL OR \"universalIdentifier\" = $3)",
        )
        .bind(workspace_id)
        .bind(field_id)
        .bind(field_universal_identifier)
        .fetch_optional(&state.core_pool)
        .await
        .map_err(|error| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                error.to_string(),
                "File metadata could not be read.",
            )
        })?
        .ok_or_else(|| {
            UploadError::new(
                UploadErrorCode::FileNotFound,
                "Field metadata was not found",
                "Field metadata was not found.",
            )
        })?;
        let application = application_by_id(state, workspace_id, row.1).await?;

        return Ok(UploadLocationParts {
            application_id: row.1,
            application_universal_identifier: application,
            folder,
            resource_path: format!("{}/{}", row.0, name),
        });
    }

    let row = sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "Workspace could not be read.",
        )
    })?
    .ok_or_else(|| {
        UploadError::new(
            UploadErrorCode::FileNotFound,
            format!("Could not find workspace {workspace_id}"),
            "Workspace was not found.",
        )
    })?
    .ok_or_else(|| {
        UploadError::new(
            UploadErrorCode::FileNotFound,
            format!("Could not find workspace custom application for {workspace_id}"),
            "Workspace application was not found.",
        )
    })?;

    Ok(UploadLocationParts {
        application_universal_identifier: application_by_id(state, workspace_id, row).await?,
        application_id: row,
        folder,
        resource_path: name.to_string(),
    })
}

async fn application_by_id(
    state: &AppState,
    workspace_id: Uuid,
    application_id: Uuid,
) -> Result<Uuid, UploadError> {
    sqlx::query_scalar::<_, Option<Uuid>>(
        "SELECT \"universalIdentifier\" FROM core.application \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(application_id)
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "Application could not be read.",
        )
    })?
    .ok_or_else(|| {
        UploadError::new(
            UploadErrorCode::FileNotFound,
            format!("Application with id \"{application_id}\" not found"),
            "Application was not found.",
        )
    })?
    .ok_or_else(|| {
        UploadError::new(
            UploadErrorCode::FileNotFound,
            format!("Application with id \"{application_id}\" not found"),
            "Application was not found.",
        )
    })
}

async fn insert_pending_file(
    state: &AppState,
    workspace_id: Uuid,
    application_id: Uuid,
    file_id: Uuid,
    path: &str,
    size: i64,
    uploader: Option<&str>,
) -> Result<Uuid, UploadError> {
    let mut settings = json!({ "isTemporaryFile": true, "toDelete": false });
    if let Some(uploader) = uploader {
        settings["uploader"] = json!(uploader);
    }
    let row = sqlx::query_as::<_, (Uuid,)>(
        "INSERT INTO core.file \
         (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings, \"contentSha256\") \
         VALUES ($1, $2, $3, $4, $5, 'application/octet-stream', 'PENDING', $6, NULL) \
         ON CONFLICT (\"applicationId\", \"workspaceId\", path) DO UPDATE \
         SET size = EXCLUDED.size, \"mimeType\" = 'application/octet-stream', status = 'PENDING', \
             settings = EXCLUDED.settings, \"contentSha256\" = NULL, \"deletedAt\" = NULL \
         RETURNING id",
    )
    .bind(file_id)
    .bind(size)
    .bind(workspace_id)
    .bind(application_id)
    .bind(path)
    .bind(settings)
    .fetch_one(&state.core_pool)
    .await
    .map_err(|error| UploadError::new(
        UploadErrorCode::StorageInconsistent,
        error.to_string(),
        "The file could not be declared.",
    ))?;

    Ok(row.0)
}

pub async fn build_upload_target(
    state: &AppState,
    location: FileLocation,
    file_id: Uuid,
    resource_path: &str,
    content_type: String,
    size: u64,
) -> Result<UploadTarget, UploadError> {
    let pending_resource_path = build_pending_upload_resource_path(file_id, resource_path);
    let pending_validation = validate_file_path(&pending_resource_path, location.folder);

    if !pending_validation.is_valid {
        return Err(UploadError::new(
            UploadErrorCode::BadRequest,
            format!(
                "Resource path \"{resource_path}\" leaves no room for the pending upload prefix: {}",
                pending_validation.error.unwrap_or_default()
            ),
            "This file path is too long to upload.",
        ));
    }

    let expires_in_secs = presigned_url_expires_in();
    let expires_seconds = i64::try_from(expires_in_secs).map_err(|_| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            "The configured upload URL lifetime is invalid",
            "The upload target could not be created.",
        )
    })?;
    let expires_at = Utc::now()
        .checked_add_signed(chrono::Duration::seconds(expires_seconds))
        .ok_or_else(|| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                "The configured upload URL lifetime is invalid",
                "The upload target could not be created.",
            )
        })?;
    let storage = file_storage(state)?;

    if let Some(presigned) = storage
        .presigned_upload_url(
            &location,
            &pending_resource_path,
            &content_type,
            size,
            expires_in_secs,
        )
        .map_err(UploadError::from)?
    {
        return Ok(UploadTarget {
            file_id,
            upload_url: presigned,
            content_type,
            expires_at,
        });
    }

    let token = state
        .jwt
        .sign(
            json!({
                "workspaceId": location.workspace_id.to_string(),
                "fileId": file_id.to_string(),
                "sub": location.workspace_id.to_string(),
            }),
            TokenType::FileUpload,
            expires_in_secs,
            None,
        )
        .await
        .map_err(|error| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                error.to_string(),
                "The upload target could not be signed.",
            )
        })?;

    Ok(UploadTarget {
        file_id,
        upload_url: format!(
            "{}/file-upload/{file_id}?token={token}",
            state.config.server_url.trim_end_matches('/')
        ),
        content_type: DIRECT_UPLOAD_CONTENT_TYPE.to_string(),
        expires_at,
    })
}

async fn upload_by_id(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Query(parameters): Query<std::collections::HashMap<String, String>>,
    request: Request,
) -> Response {
    let file_id = match Uuid::parse_str(&id) {
        Ok(file_id) => file_id,
        Err(_) => {
            return upload_error(UploadError::new(
                UploadErrorCode::FileNotFound,
                format!("File not found: {id}"),
                "File not found.",
            ))
        }
    };
    let Some(token) = parameters.get("token") else {
        return (StatusCode::FORBIDDEN, Body::empty()).into_response();
    };
    let payload = match state.jwt.verify_typed(token, TokenType::FileUpload).await {
        Ok(payload) => payload,
        Err(_) => return (StatusCode::FORBIDDEN, Body::empty()).into_response(),
    };

    if payload.get("fileId").and_then(Value::as_str) != Some(file_id.to_string().as_str()) {
        return (StatusCode::FORBIDDEN, Body::empty()).into_response();
    }

    let Some(workspace_id) = payload
        .get("workspaceId")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
    else {
        return (StatusCode::FORBIDDEN, Body::empty()).into_response();
    };

    match receive_file_stream(&state, workspace_id, file_id, request.into_body()).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => upload_error(error),
    }
}

fn upload_error(error: UploadError) -> Response {
    (
        error.status(),
        [(axum::http::header::CONTENT_TYPE, "application/json")],
        json!({
            "statusCode": error.status().as_u16(),
            "code": error.code.as_str(),
            "message": error.message,
            "userFriendlyMessage": error.user_friendly,
        })
        .to_string(),
    )
        .into_response()
}

pub async fn receive_file_stream(
    state: &AppState,
    workspace_id: Uuid,
    file_id: Uuid,
    body: Body,
) -> Result<(), UploadError> {
    let file = find_file(state, workspace_id, file_id).await?;

    if file.status != "PENDING" {
        return Err(UploadError::new(
            UploadErrorCode::BadRequest,
            format!("File {file_id} is not awaiting an upload"),
            "This file has already been uploaded.",
        ));
    }

    let location = file_location(state, workspace_id, &file).await?;
    let declared_size = u64::try_from(file.size).map_err(|_| {
        UploadError::new(
            UploadErrorCode::FileSizeMismatch,
            format!("Invalid declared size {}", file.size),
            "The uploaded file does not match the declared size. Please retry the upload.",
        )
    })?;
    let maximum_size = location.folder.max_file_size_bytes();

    if declared_size == 0 || declared_size > maximum_size {
        return Err(UploadError::new(
            UploadErrorCode::FileTooLarge,
            format!("Invalid declared size {declared_size} (max {maximum_size} bytes)"),
            "The file is empty or exceeds the maximum allowed size.",
        ));
    }

    let pending_resource_path =
        build_pending_upload_resource_path(file_id, &location.resource_path);
    let mut writer = file_storage(state)?
        .start_write(
            &location.location(workspace_id),
            &pending_resource_path,
            &file.mime_type,
        )
        .await?;

    if let Err(error) = write_upload_body(body, &mut writer, declared_size, maximum_size).await {
        writer.abort().await;

        return Err(error);
    }

    writer.finish().await.map_err(UploadError::from)
}

async fn write_upload_body(
    mut body: Body,
    writer: &mut crate::file::storage::Writer,
    declared_size: u64,
    maximum_size: u64,
) -> Result<u64, UploadError> {
    if declared_size == 0 || declared_size > maximum_size {
        return Err(UploadError::new(
            UploadErrorCode::FileTooLarge,
            format!("Invalid declared size {declared_size} (max {maximum_size} bytes)"),
            "The file is empty or exceeds the maximum allowed size.",
        ));
    }

    let mut received = 0_u64;

    while let Some(frame) = body.frame().await {
        let chunk = match frame {
            Ok(frame) => frame.into_data(),
            Err(_) => {
                return Err(UploadError::new(
                    UploadErrorCode::BadRequest,
                    "The upload body could not be read",
                    "The upload was interrupted. Please retry.",
                ));
            }
        };
        let Ok(chunk) = chunk else {
            continue;
        };
        let length = u64::try_from(chunk.len()).map_err(|_| {
            UploadError::new(
                UploadErrorCode::FileTooLarge,
                "Upload chunk exceeds the supported size",
                "The uploaded file is larger than declared.",
            )
        })?;
        received = received.checked_add(length).ok_or_else(|| {
            UploadError::new(
                UploadErrorCode::FileTooLarge,
                format!("Upload exceeds declared size of {declared_size} bytes"),
                "The uploaded file is larger than declared.",
            )
        })?;

        if received > declared_size {
            return Err(UploadError::new(
                UploadErrorCode::FileTooLarge,
                format!("Upload exceeds declared size of {declared_size} bytes"),
                "The uploaded file is larger than declared.",
            ));
        }

        writer.write(&chunk).await?;
    }

    if received != declared_size {
        return Err(UploadError::new(
            UploadErrorCode::FileSizeMismatch,
            format!("Uploaded {received} bytes but {declared_size} were declared"),
            "The uploaded file does not match the declared size. Please retry the upload.",
        ));
    }

    Ok(received)
}

async fn find_file(
    state: &AppState,
    workspace_id: Uuid,
    file_id: Uuid,
) -> Result<StoredFileRow, UploadError> {
    sqlx::query_as::<_, StoredFileRow>(
        "SELECT id, \"workspaceId\", path, size, \"mimeType\", status::text AS status, \
         \"applicationId\", settings, \"createdAt\", \"deletedAt\" \
         FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(file_id)
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "The file record could not be read.",
        )
    })?
    .ok_or_else(|| {
        UploadError::new(
            UploadErrorCode::FileNotFound,
            format!("File not found: {file_id}"),
            "File not found.",
        )
    })
}

async fn file_location(
    state: &AppState,
    workspace_id: Uuid,
    file: &StoredFileRow,
) -> Result<UploadLocationParts, UploadError> {
    let folder = FileFolder::from_path(&file.path).ok_or_else(|| {
        UploadError::new(
            UploadErrorCode::BadRequest,
            format!("File folder {} is not allowed", file.path),
            "This file type is not supported.",
        )
    })?;
    let application_universal_identifier =
        application_by_id(state, workspace_id, file.application_id).await?;

    Ok(UploadLocationParts {
        application_id: file.application_id,
        application_universal_identifier,
        folder,
        resource_path: remove_file_folder_from_file_entity_path(&file.path).map_err(|message| {
            UploadError::new(
                UploadErrorCode::BadRequest,
                message,
                "This file type is not supported.",
            )
        })?,
    })
}

pub async fn complete_file_upload(
    state: &AppState,
    workspace_id: Uuid,
    file_id: Uuid,
    dedicated_folder: Option<FileFolder>,
) -> Result<CompletedUpload, UploadError> {
    let outcome = tokio::time::timeout(
        std::time::Duration::from_secs(COMPLETE_FILE_UPLOAD_DEADLINE_SECS),
        complete_file_upload_inner(state, workspace_id, file_id, dedicated_folder),
    )
    .await;

    match outcome {
        Ok(result) => result,
        Err(_) => Err(UploadError::new(
            UploadErrorCode::StorageTimeout,
            format!(
                "Completion of file {file_id} exceeded {COMPLETE_FILE_UPLOAD_DEADLINE_SECS}s waiting on storage"
            ),
            "File storage took too long to respond. Please retry.",
        )),
    }
}

pub async fn abort_file_upload(
    state: &AppState,
    workspace_id: Uuid,
    file_id: Uuid,
    uploader: Option<&str>,
) -> Result<bool, UploadError> {
    match tokio::time::timeout(
        std::time::Duration::from_secs(COMPLETE_FILE_UPLOAD_DEADLINE_SECS),
        abort_file_upload_inner(state, workspace_id, file_id, uploader),
    )
    .await
    {
        Ok(result) => result,
        Err(_) => Err(UploadError::new(
            UploadErrorCode::StorageTimeout,
            format!(
                "Cancellation of file {file_id} exceeded {COMPLETE_FILE_UPLOAD_DEADLINE_SECS}s waiting on storage"
            ),
            "File storage took too long to respond. Please retry.",
        )),
    }
}

async fn abort_file_upload_inner(
    state: &AppState,
    workspace_id: Uuid,
    file_id: Uuid,
    uploader: Option<&str>,
) -> Result<bool, UploadError> {
    let file = sqlx::query_as::<_, StoredFileRow>(UPLOAD_CANCELLATION_CANDIDATE)
        .bind(file_id)
        .bind(workspace_id)
        .fetch_optional(&state.core_pool)
        .await
        .map_err(|error| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                error.to_string(),
                "The file record could not be read.",
            )
        })?
        .ok_or_else(|| cancelled_file_not_found(file_id))?;
    let Some(folder) = FileFolder::from_path(&file.path) else {
        return Err(cancelled_file_not_found(file_id));
    };

    if !FileFolder::DIRECT_UPLOAD.contains(&folder) {
        return Err(cancelled_file_not_found(file_id));
    }

    let recorded = recorded_uploader(&file.settings);
    if recorded.is_some_and(|recorded| Some(recorded) != uploader) {
        return Err(cancelled_file_not_found(file_id));
    }

    if file.deleted_at.is_none()
        && file.status != "PENDING"
        && !(file.status == "UPLOADED" && temporary_file(&file.settings))
    {
        return Err(not_cancellable_upload(file_id));
    }

    let location = file_location(state, workspace_id, &file).await?;
    let storage = file_storage(state)?;
    let pending_location = location.location(workspace_id);
    let pending_resource_path =
        build_pending_upload_resource_path(file_id, &location.resource_path);

    let claimed = sqlx::query(UPLOAD_CANCELLATION_CLAIM)
        .bind(file_id)
        .bind(workspace_id)
        .bind(recorded)
        .fetch_optional(&state.core_pool)
        .await
        .map_err(|error| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                error.to_string(),
                "The file upload could not be cancelled.",
            )
        })?;

    if claimed.is_none() {
        return Err(not_cancellable_upload(file_id));
    }

    finish_cancellation(
        state,
        &storage,
        workspace_id,
        file_id,
        &pending_location,
        &pending_resource_path,
        &location.resource_path,
    )
    .await
}

fn cancelled_file_not_found(file_id: Uuid) -> UploadError {
    UploadError::new(
        UploadErrorCode::FileNotFound,
        format!("File not found: {file_id}"),
        "File not found.",
    )
}

fn not_cancellable_upload(file_id: Uuid) -> UploadError {
    UploadError::new(
        UploadErrorCode::BadRequest,
        format!("File {file_id} is not a cancellable upload"),
        "This file is already attached to a record and cannot be cancelled here.",
    )
}

fn recorded_uploader(settings: &Option<Value>) -> Option<&str> {
    settings
        .as_ref()
        .and_then(|settings| settings.get("uploader"))
        .and_then(Value::as_str)
}

async fn finish_cancellation(
    state: &AppState,
    storage: &FileStorage,
    workspace_id: Uuid,
    file_id: Uuid,
    pending_location: &FileLocation,
    pending_resource_path: &str,
    resource_path: &str,
) -> Result<bool, UploadError> {
    let staged = storage
        .delete_file(pending_location, pending_resource_path)
        .await;
    let stored = storage.delete_file(pending_location, resource_path).await;
    let failure = staged
        .err()
        .or_else(|| stored.err())
        .map(|error| error.to_string());

    if let Some(error) = failure {
        return Err(UploadError::new(
            UploadErrorCode::StorageInconsistent,
            format!("File {file_id} is tombstoned for deletion but its objects remain: {error}"),
            "The file could not be removed from storage. The cancellation will be retried.",
        ));
    }

    let removed = sqlx::query(UPLOAD_CANCELLATION_FINISH)
        .bind(file_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .map_err(|error| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                error.to_string(),
                "The file upload could not be cancelled.",
            )
        })?
        .rows_affected();

    Ok(removed > 0)
}

#[derive(Debug, Clone)]
pub struct CompletedUpload {
    pub id: Uuid,
    pub path: String,
    pub size: i64,
    pub created_at: DateTime<Utc>,
    pub url: String,
}

async fn complete_file_upload_inner(
    state: &AppState,
    workspace_id: Uuid,
    file_id: Uuid,
    dedicated_folder: Option<FileFolder>,
) -> Result<CompletedUpload, UploadError> {
    let file = find_file(state, workspace_id, file_id).await?;
    let Some(folder) = FileFolder::from_path(&file.path) else {
        return Err(UploadError::new(
            UploadErrorCode::FileNotFound,
            format!("File not found: {file_id}"),
            "File not found.",
        ));
    };

    if !FileFolder::DIRECT_UPLOAD.contains(&folder) {
        return Err(UploadError::new(
            UploadErrorCode::FileNotFound,
            format!("File not found: {file_id}"),
            "File not found.",
        ));
    }

    if Some(folder) != dedicated_folder && FileFolder::DEDICATED_COMPLETION.contains(&folder) {
        return Err(UploadError::new(
            UploadErrorCode::BadRequest,
            format!("File {file_id} in folder {folder} is completed by its dedicated mutation"),
            "This file must be completed with its dedicated mutation.",
        ));
    }

    if file.status == "UPLOADED" {
        if !temporary_file(&file.settings) {
            return Err(UploadError::new(
                UploadErrorCode::BadRequest,
                format!("File {file_id} is not awaiting an upload confirmation"),
                "This file upload has already been finalized.",
            ));
        }

        return signed_completion(state, &file, folder, workspace_id, file.size).await;
    }

    let location = file_location(state, workspace_id, &file).await?;
    let storage = file_storage(state)?;
    let pending_resource_path =
        build_pending_upload_resource_path(file_id, &location.resource_path);
    let pending_location = location.location(workspace_id);
    let metadata = storage
        .metadata(&pending_location, &pending_resource_path)
        .await?
        .ok_or_else(|| {
            UploadError::new(
                UploadErrorCode::FileNotUploaded,
                format!(
                    "File \"{}\" has not been uploaded to storage yet.",
                    file.path
                ),
                "The file has not been uploaded yet. Please upload it before confirming.",
            )
        })?;
    let declared_size = u64::try_from(file.size).map_err(|_| {
        UploadError::new(
            UploadErrorCode::FileSizeMismatch,
            format!("Invalid declared size {}", file.size),
            "The uploaded file does not match the declared size. Please retry the upload.",
        )
    })?;

    if declared_size == 0 || declared_size > folder.max_file_size_bytes() {
        return Err(UploadError::new(
            UploadErrorCode::FileTooLarge,
            format!(
                "Invalid declared size {declared_size} (max {} bytes)",
                folder.max_file_size_bytes()
            ),
            "The file is empty or exceeds the maximum allowed size.",
        ));
    }

    if metadata.size != declared_size {
        return Err(UploadError::new(
            UploadErrorCode::FileSizeMismatch,
            format!(
                "File \"{}\" has {} bytes in storage but {declared_size} were declared.",
                file.path, metadata.size
            ),
            "The uploaded file does not match the declared size. Please retry the upload.",
        ));
    }

    let prefix = storage
        .read_prefix(
            &pending_location,
            &pending_resource_path,
            FILE_CONTENT_SNIFF_BYTE_COUNT,
        )
        .await?;
    let info = extract_file_info(&prefix, &file.path).map_err(|error| {
        UploadError::new(
            UploadErrorCode::BadRequest,
            error.message(),
            "The file extension doesn't match the file content. Please check that your file is not corrupted and has the correct extension.",
        )
    })?;

    if !folder.allows_mime_type(&info.mime_type) {
        return Err(UploadError::new(
            UploadErrorCode::BadRequest,
            format!(
                "MIME type {} is not allowed in file folder {folder}",
                info.mime_type
            ),
            "This file format is not supported.",
        ));
    }

    let completed_metadata = if info.mime_type == "image/svg+xml" {
        sanitize_pending_svg(
            &storage,
            &pending_location,
            &pending_resource_path,
            metadata,
        )
        .await?
    } else {
        metadata
    };
    let size = i64::try_from(completed_metadata.size).map_err(|_| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            "The processed file size is invalid",
            "File storage did not confirm the processed file. Please retry.",
        )
    })?;

    storage
        .move_file(
            &pending_location,
            &pending_resource_path,
            &pending_location,
            &location.resource_path,
            completed_metadata.checksum.as_deref(),
        )
        .await?;

    let affected =
        mark_upload_completed(state, file_id, workspace_id, &info.mime_type, size).await?;

    if affected == 0 {
        return Err(UploadError::new(
            UploadErrorCode::FileNotFound,
            format!("File {file_id} was reaped while its upload was being completed"),
            "This upload expired before it was confirmed. Please upload the file again.",
        ));
    }

    signed_completion(state, &file, folder, workspace_id, size).await
}

async fn mark_upload_completed(
    state: &AppState,
    file_id: Uuid,
    workspace_id: Uuid,
    mime_type: &str,
    size: i64,
) -> Result<u64, UploadError> {
    sqlx::query(
        "UPDATE core.file SET status = 'UPLOADED'::core.file_status_enum, \"mimeType\" = $3, size = $4, \
         \"updatedAt\" = now(), \
         settings = CASE WHEN settings @> '{\"isTemporaryFile\": true}'::jsonb \
                          AND settings->>'expiresAt' IS NULL \
                         THEN jsonb_set(settings, '{expiresAt}', \
                              to_jsonb(to_char(now() + make_interval(secs => $5), \
                                             'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'))) \
                         ELSE settings END \
         WHERE id = $1 AND status = 'PENDING'::core.file_status_enum",
    )
    .bind(file_id)
    .bind(workspace_id)
    .bind(mime_type)
    .bind(size)
    .bind(TEMPORARY_FILE_EXPIRES_AFTER_SECS)
    .execute(&state.core_pool)
    .await
    .map(|result| result.rows_affected())
    .map_err(|error| UploadError::new(
        UploadErrorCode::StorageInconsistent,
        error.to_string(),
        "The file could not be confirmed.",
    ))
}

async fn sanitize_pending_svg(
    storage: &FileStorage,
    location: &FileLocation,
    resource_path: &str,
    metadata: crate::file::storage::StoredFile,
) -> Result<crate::file::storage::StoredFile, UploadError> {
    if metadata.size > MAX_SANITIZABLE_SVG_BYTES {
        return Err(svg_too_large(format!(
            "storage reports {} bytes, above the {MAX_SANITIZABLE_SVG_BYTES} byte limit",
            metadata.size
        )));
    }

    let content = storage
        .read_prefix(location, resource_path, MAX_SANITIZABLE_SVG_BYTES)
        .await?;

    if content.len() as u64 != metadata.size {
        return Err(UploadError::new(
            UploadErrorCode::StorageInconsistent,
            "SVG content could not be read back from storage",
            "File storage did not confirm the processed file. Please retry.",
        ));
    }

    let sanitized = sanitize_svg(&content).map_err(|message| {
        UploadError::new(
            UploadErrorCode::BadRequest,
            message,
            "This SVG could not be sanitized safely.",
        )
    })?;
    let mut writer = storage
        .start_write(location, resource_path, "image/svg+xml")
        .await?;
    writer.write(&sanitized).await?;
    writer.finish().await?;
    let sanitized_metadata = storage
        .metadata(location, resource_path)
        .await?
        .ok_or_else(|| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                "The sanitized SVG could not be read back from storage",
                "File storage did not confirm the processed file. Please retry.",
            )
        })?;

    if sanitized_metadata.size != sanitized.len() as u64
        || (metadata.checksum.is_some() && sanitized_metadata.checksum.is_none())
    {
        return Err(UploadError::new(
            UploadErrorCode::StorageInconsistent,
            "The sanitized SVG metadata did not match its content",
            "File storage did not confirm the processed file. Please retry.",
        ));
    }

    Ok(sanitized_metadata)
}

fn temporary_file(settings: &Option<Value>) -> bool {
    settings
        .as_ref()
        .and_then(|value| value.get("isTemporaryFile"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

async fn signed_completion(
    state: &AppState,
    file: &StoredFileRow,
    folder: FileFolder,
    workspace_id: Uuid,
    size: i64,
) -> Result<CompletedUpload, UploadError> {
    let signer = FileUrlSigner::new(
        state.jwt.clone(),
        state.config.server_url.clone(),
        state.config.file_token_expires_in_secs,
    );
    let url = signer
        .signed_url_in_folder(file.id, workspace_id, folder)
        .await
        .map_err(|error| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                error.to_string(),
                "The file url could not be signed.",
            )
        })?;

    Ok(CompletedUpload {
        id: file.id,
        path: file.path.clone(),
        size,
        created_at: file.created_at,
        url,
    })
}

pub fn project_completed(upload: &CompletedUpload, selection: &[FieldSelection]) -> Value {
    let record = json!({
        "id": upload.id.to_string(),
        "path": upload.path,
        "size": upload.size,
        "createdAt": upload.created_at.to_rfc3339(),
        "url": upload.url,
    });

    project(&record, selection, "FileWithSignedUrl")
}

pub fn project_target(target: &UploadTarget, selection: &[FieldSelection]) -> Value {
    let record = json!({
        "fileId": target.file_id.to_string(),
        "uploadUrl": target.upload_url,
        "contentType": target.content_type,
        "expiresAt": target.expires_at.to_rfc3339(),
    });

    project(&record, selection, "FileUploadTarget")
}

fn project(record: &Value, selection: &[FieldSelection], typename: &str) -> Value {
    let mut projected = serde_json::Map::new();

    projected.insert("__typename".to_string(), json!(typename));

    for field in selection {
        if let Some(value) = record.get(&field.name) {
            projected.insert(field.response_key().to_string(), value.clone());
        }
    }

    Value::Object(projected)
}

pub async fn graphql_create_file_upload(
    state: &AppState,
    workspace_id: Uuid,
    field: &FieldSelection,
    uploader: Option<&str>,
) -> Result<Value, GraphQlError> {
    let filename = argument_string(field, "filename")?;
    let size = argument_number(field, "size")?;
    let folder = argument_folder(field)?;
    let field_metadata_id = argument_optional_uuid(field, "fieldMetadataId")?;
    let field_metadata_universal_identifier =
        argument_optional_uuid(field, "fieldMetadataUniversalIdentifier")?;

    let target = create_file_upload(
        state,
        workspace_id,
        &filename,
        size,
        folder,
        field_metadata_id,
        field_metadata_universal_identifier,
        uploader,
    )
    .await
    .map_err(|error| error.graphql())?;

    Ok(project_target(&target, &field.selection))
}

pub async fn graphql_complete_file_upload(
    state: &AppState,
    workspace_id: Uuid,
    field: &FieldSelection,
) -> Result<Value, GraphQlError> {
    let file_id = argument_uuid(field, "fileId")?;
    let upload = complete_file_upload(state, workspace_id, file_id, None)
        .await
        .map_err(|error| error.graphql())?;

    Ok(project_completed(&upload, &field.selection))
}

pub async fn graphql_abort_file_upload(
    state: &AppState,
    workspace_id: Uuid,
    field: &FieldSelection,
    uploader: Option<&str>,
) -> Result<Value, GraphQlError> {
    let file_id = argument_uuid(field, "fileId")?;
    let removed = abort_file_upload(state, workspace_id, file_id, uploader)
        .await
        .map_err(|error| error.graphql())?;

    Ok(Value::Bool(removed))
}

fn argument_string(field: &FieldSelection, name: &str) -> Result<String, GraphQlError> {
    field
        .argument(name)
        .and_then(Value::as_str)
        .map(String::from)
        .ok_or_else(|| {
            GraphQlError::user_input(format!("Argument \"{name}\" is required"))
                .with_sub_code("BAD_USER_INPUT")
        })
}

fn argument_number(field: &FieldSelection, name: &str) -> Result<i64, GraphQlError> {
    let value = field.argument(name).ok_or_else(|| {
        GraphQlError::user_input(format!("Argument \"{name}\" is required"))
            .with_sub_code("BAD_USER_INPUT")
    })?;

    value
        .as_i64()
        .or_else(|| value.as_f64().map(|number| number as i64))
        .ok_or_else(|| {
            GraphQlError::user_input(format!("Argument \"{name}\" must be a number"))
                .with_sub_code("BAD_USER_INPUT")
        })
}

fn argument_uuid(field: &FieldSelection, name: &str) -> Result<Uuid, GraphQlError> {
    argument_optional_uuid(field, name)?.ok_or_else(|| {
        GraphQlError::user_input(format!("Argument \"{name}\" is required"))
            .with_sub_code("BAD_USER_INPUT")
    })
}

fn argument_optional_uuid(
    field: &FieldSelection,
    name: &str,
) -> Result<Option<Uuid>, GraphQlError> {
    match field.argument(name) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_str()
            .and_then(|raw| Uuid::parse_str(raw).ok())
            .map(Some)
            .ok_or_else(|| {
                GraphQlError::user_input(format!("Argument \"{name}\" must be a UUID"))
                    .with_sub_code("BAD_USER_INPUT")
            }),
    }
}

fn argument_folder(field: &FieldSelection) -> Result<FileFolder, GraphQlError> {
    let raw = argument_string(field, "fileFolder")?;

    FileFolder::parse(&raw).ok_or_else(|| {
        GraphQlError::user_input(format!(
            "Argument \"fileFolder\" got invalid value \"{raw}\""
        ))
        .with_sub_code("BAD_USER_INPUT")
    })
}

async fn reap_expired_temporary_file(
    state: &AppState,
    storage: &FileStorage,
    file_id: Uuid,
    location: &FileLocation,
    resource_path: &str,
    reference_time: DateTime<Utc>,
) -> i64 {
    let claimed = sqlx::query(STALE_TEMPORARY_FILE_CLAIM)
        .bind(file_id)
        .bind(location.workspace_id)
        .bind(reference_time)
        .fetch_optional(&state.core_pool)
        .await
        .ok()
        .flatten();

    if claimed.is_none() {
        return 0;
    }

    let staged = storage
        .delete_file(
            location,
            &build_pending_upload_resource_path(file_id, resource_path),
        )
        .await;
    let stored = storage.delete_file(location, resource_path).await;

    if staged.is_err() || stored.is_err() {
        return 0;
    }

    sqlx::query(STALE_SOFT_DELETED_FILE_DELETE)
        .bind(file_id)
        .bind(location.workspace_id)
        .execute(&state.core_pool)
        .await
        .map(|result| i64::try_from(result.rows_affected()).unwrap_or(0))
        .unwrap_or_default()
}

pub async fn cleanup_stale_files(state: &AppState) -> Result<i64, UploadError> {
    cleanup_stale_files_at(state, Utc::now()).await
}

async fn cleanup_stale_files_at(
    state: &AppState,
    reference_time: DateTime<Utc>,
) -> Result<i64, UploadError> {
    let storage = file_storage(state)?;
    let stale = sqlx::query_as::<_, StoredFileRow>(
        "SELECT id, \"workspaceId\", path, size, \"mimeType\", status::text AS status, \
         \"applicationId\", settings, \"createdAt\", \"deletedAt\" \
         FROM core.file \
         WHERE (status = 'PENDING'::core.file_status_enum \
                AND \"createdAt\" < $4 - make_interval(secs => $1) \
                AND \"workspaceId\" IS NOT NULL \
                AND path NOT LIKE 'workspace-data-export/%') \
            OR (path LIKE 'record-export/%' \
                AND \"createdAt\" < $4 - make_interval(secs => $2) \
                AND \"workspaceId\" IS NOT NULL) \
            OR (status = 'UPLOADED'::core.file_status_enum \
                AND \"workspaceId\" IS NOT NULL \
                AND settings @> '{\"isTemporaryFile\": true}' \
                AND \"settings\"->>'expiresAt' <= to_char($4, 'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') \
                AND \"deletedAt\" IS NULL) \
            OR (\"deletedAt\" IS NOT NULL AND \"workspaceId\" IS NOT NULL \
                AND (path LIKE 'files-field/%' OR \"settings\" @> '{\"toDelete\": true}'::jsonb)) \
         LIMIT $3",
    )
    .bind(PENDING_FILE_MAX_AGE_SECS)
    .bind(RECORD_EXPORT_FILE_MAX_AGE_SECS)
    .bind(PENDING_FILE_CLEANUP_BATCH_SIZE)
    .bind(reference_time)
    .fetch_all(&state.core_pool)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "Stale files could not be listed.",
        )
    })?;
    let mut deleted = 0_i64;

    for file in stale {
        let Some(workspace_id) = file.workspace_id else {
            continue;
        };
        let Some(folder) = FileFolder::from_path(&file.path) else {
            continue;
        };

        if file.deleted_at.is_some()
            || folder == FileFolder::RecordExport
            || (file.status == "UPLOADED" && temporary_file(&file.settings))
        {
            let reaped_as_temporary = file.deleted_at.is_none()
                && folder != FileFolder::RecordExport
                && file.status == "UPLOADED"
                && temporary_file(&file.settings);
            let application = application_by_id(state, workspace_id, file.application_id).await;
            let Ok(application_universal_identifier) = application else {
                continue;
            };
            let location = FileLocation {
                workspace_id,
                application_universal_identifier,
                folder,
            };

            let Ok(resource_path) = remove_file_folder_from_file_entity_path(&file.path) else {
                continue;
            };

            if reaped_as_temporary {
                deleted += reap_expired_temporary_file(
                    state,
                    &storage,
                    file.id,
                    &location,
                    &resource_path,
                    reference_time,
                )
                .await;

                continue;
            }

            if file.deleted_at.is_some()
                && storage
                    .delete_file(
                        &location,
                        &build_pending_upload_resource_path(file.id, &resource_path),
                    )
                    .await
                    .is_err()
            {
                continue;
            }
            if storage
                .delete_file(&location, &resource_path)
                .await
                .is_err()
            {
                continue;
            }

            let delete_sql = if file.deleted_at.is_some() {
                STALE_SOFT_DELETED_FILE_DELETE
            } else {
                STALE_RECORD_EXPORT_DELETE
            };
            let mut statement = sqlx::query(delete_sql).bind(file.id).bind(workspace_id);

            if file.deleted_at.is_none() {
                statement = statement
                    .bind(reference_time)
                    .bind(RECORD_EXPORT_FILE_MAX_AGE_SECS);
            }

            let affected = statement
                .execute(&state.core_pool)
                .await
                .map(|result| result.rows_affected())
                .unwrap_or_default();

            deleted += affected as i64;

            continue;
        }

        let affected = sqlx::query(PENDING_UPLOAD_DELETE)
            .bind(file.id)
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .map(|result| result.rows_affected())
            .unwrap_or_default();

        if affected == 0 {
            continue;
        }

        deleted += affected as i64;

        let Ok(application_universal_identifier) =
            application_by_id(state, workspace_id, file.application_id).await
        else {
            continue;
        };
        let location = FileLocation {
            workspace_id,
            application_universal_identifier,
            folder,
        };
        let Ok(resource_path) = remove_file_folder_from_file_entity_path(&file.path) else {
            continue;
        };

        let _ = storage
            .delete_file(
                &location,
                &build_pending_upload_resource_path(file.id, &resource_path),
            )
            .await;
        let _ = storage.delete_file(&location, &resource_path).await;
    }

    let promoted = sqlx::query_as::<_, StoredFileRow>(
        "SELECT id, \"workspaceId\", path, size, \"mimeType\", status::text AS status, \
         \"applicationId\", settings, \"createdAt\", \"deletedAt\" \
         FROM core.file \
         WHERE path LIKE 'files-field/%' \
           AND status IN ('UPLOADED'::core.file_status_enum, 'REMOTE'::core.file_status_enum) \
           AND \"workspaceId\" IS NOT NULL \
           AND \"deletedAt\" IS NULL \
           AND \"createdAt\" < $3 - make_interval(secs => $1) \
         LIMIT $2",
    )
    .bind(PENDING_FILE_MAX_AGE_SECS)
    .bind(PENDING_FILE_CLEANUP_BATCH_SIZE)
    .bind(reference_time)
    .fetch_all(&state.core_pool)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "Stale upload staging objects could not be listed.",
        )
    })?;

    for file in promoted {
        let Some(workspace_id) = file.workspace_id else {
            continue;
        };
        let Some(folder) = FileFolder::from_path(&file.path) else {
            continue;
        };
        let Ok(application_universal_identifier) =
            application_by_id(state, workspace_id, file.application_id).await
        else {
            continue;
        };
        let location = FileLocation {
            workspace_id,
            application_universal_identifier,
            folder,
        };
        let Ok(resource_path) = remove_file_folder_from_file_entity_path(&file.path) else {
            continue;
        };

        let _ = storage
            .delete_file(
                &location,
                &build_pending_upload_resource_path(file.id, &resource_path),
            )
            .await;
    }

    Ok(deleted)
}

pub async fn cleanup_loop(state: AppState) {
    loop {
        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;

        match cleanup_stale_files(&state).await {
            Ok(deleted) if deleted > 0 => {
                tracing::info!(deleted, "stale file cleanup removed rows");
            }
            Ok(_) => {}
            Err(error) => tracing::warn!(code = error.code.as_str(), "stale file cleanup failed"),
        }
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::query::runner::test_support::seeded_workspace;
    use crate::query::runner::test_support::DB_TEST_LOCK;

    #[tokio::test]
    async fn the_stored_file_row_reads_the_camel_case_core_columns() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url).await.expect("seeded file workspace");
        let application_id: (Uuid,) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("workspace application");
        let file_id = Uuid::new_v4();
        let path = format!("files-field/{file_id}.txt");

        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings, \
              \"contentSha256\") \
             VALUES ($1, 12, $2, $3, $4, 'text/plain', 'UPLOADED', NULL, NULL)",
        )
        .bind(file_id)
        .bind(seeded.workspace_id)
        .bind(application_id.0)
        .bind(&path)
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting the file row");

        let file = find_file(&seeded.state, seeded.workspace_id, file_id)
            .await
            .expect("reading the file row");

        assert_eq!(file.id, file_id);
        assert_eq!(file.workspace_id, Some(seeded.workspace_id));
        assert_eq!(file.application_id, application_id.0);
        assert_eq!(file.path, path);
        assert_eq!(file.size, 12);
        assert_eq!(file.mime_type, "text/plain");
        assert_eq!(file.status, "UPLOADED");
    }

    #[tokio::test]
    async fn cleanup_removes_a_soft_deleted_file_row_with_both_stored_objects() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let mut seeded = seeded_workspace(&url)
            .await
            .expect("seeded cleanup workspace");
        let root = std::env::temp_dir().join(format!("nudge-file-cleanup-{}", Uuid::new_v4()));
        let mut config = (*seeded.state.config).clone();
        config.storage_local_path = root.clone();
        seeded.state.config = std::sync::Arc::new(config);
        let (application_id, universal_identifier): (Uuid, Uuid) = sqlx::query_as(
            "SELECT w.\"workspaceCustomApplicationId\", a.\"universalIdentifier\" \
             FROM core.workspace w \
             JOIN core.application a ON a.id = w.\"workspaceCustomApplicationId\" \
             WHERE w.id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("workspace application identifiers");
        let file_id = Uuid::new_v4();
        let folder_dir = root
            .join(seeded.workspace_id.to_string())
            .join(universal_identifier.to_string())
            .join(FileFolder::FilesField.as_str());
        let pending_dir = folder_dir
            .join(crate::file::validation::PENDING_UPLOAD_PATH_PREFIX)
            .join(file_id.to_string());
        std::fs::create_dir_all(&pending_dir).expect("creating storage directories");
        std::fs::write(folder_dir.join(format!("{file_id}.txt")), b"stored-bytes")
            .expect("writing the stored object");
        std::fs::write(pending_dir.join(format!("{file_id}.txt")), b"pending-bytes")
            .expect("writing the pending object");

        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings, \
              \"contentSha256\", \"deletedAt\") \
             VALUES ($1, 12, $2, $3, $4, 'text/plain', 'UPLOADED', NULL, NULL, now())",
        )
        .bind(file_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(format!("files-field/{file_id}.txt"))
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting the soft deleted file row");

        let deleted = cleanup_stale_files(&seeded.state)
            .await
            .expect("stale file cleanup");
        let remaining =
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.file WHERE id = $1")
                .bind(file_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("counting the soft deleted file row");

        assert!(deleted >= 1);
        assert_eq!(remaining, 0);
        assert!(!folder_dir.join(format!("{file_id}.txt")).exists());
        assert!(!pending_dir.join(format!("{file_id}.txt")).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    struct CleanupFixture {
        state: AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        universal_identifier: Uuid,
        root: std::path::PathBuf,
    }

    impl CleanupFixture {
        fn folder_dir(&self, folder: FileFolder) -> std::path::PathBuf {
            self.root
                .join(self.workspace_id.to_string())
                .join(self.universal_identifier.to_string())
                .join(folder.as_str())
        }

        fn staged_path(&self, folder: FileFolder, file_id: Uuid) -> std::path::PathBuf {
            self.folder_dir(folder)
                .join(crate::file::validation::PENDING_UPLOAD_PATH_PREFIX)
                .join(file_id.to_string())
                .join(format!("{file_id}.txt"))
        }

        fn stored_path(&self, folder: FileFolder, file_id: Uuid) -> std::path::PathBuf {
            self.folder_dir(folder).join(format!("{file_id}.txt"))
        }
    }

    async fn cleanup_fixture(url: &str, label: &str) -> CleanupFixture {
        let mut seeded = seeded_workspace(url)
            .await
            .expect("seeded cleanup workspace");
        let root = std::env::temp_dir().join(format!("nudge-file-{label}-{}", Uuid::new_v4()));
        let mut config = (*seeded.state.config).clone();
        config.storage_local_path = root.clone();
        seeded.state.config = std::sync::Arc::new(config);
        let (application_id, universal_identifier): (Uuid, Uuid) = sqlx::query_as(
            "SELECT w.\"workspaceCustomApplicationId\", a.\"universalIdentifier\" \
             FROM core.workspace w \
             JOIN core.application a ON a.id = w.\"workspaceCustomApplicationId\" \
             WHERE w.id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("workspace application identifiers");

        CleanupFixture {
            state: seeded.state,
            workspace_id: seeded.workspace_id,
            application_id,
            universal_identifier,
            root,
        }
    }

    async fn file_row_count(state: &AppState, file_id: Uuid) -> i64 {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.file WHERE id = $1")
            .bind(file_id)
            .fetch_one(&state.core_pool)
            .await
            .expect("counting the file row")
    }

    async fn forget_file_row(state: &AppState, file_id: Uuid) {
        sqlx::query("DELETE FROM core.file WHERE id = $1")
            .bind(file_id)
            .execute(&state.core_pool)
            .await
            .expect("removing the file row the test refused to cancel");
    }

    async fn clear_pending_upload_rows(state: &AppState) {
        sqlx::query("DELETE FROM core.file WHERE status = 'PENDING'::core.file_status_enum")
            .execute(&state.core_pool)
            .await
            .expect("clearing pending rows left by earlier tests");
    }

    fn past_the_grace_period() -> DateTime<Utc> {
        Utc::now() + chrono::Duration::seconds(PENDING_FILE_MAX_AGE_SECS + 60)
    }

    #[tokio::test]
    async fn a_completed_upload_that_is_never_attached_expires_and_is_reaped() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "expiry").await;
        let file_id = Uuid::new_v4();
        let bytes = b"attachment payload";
        let uploader: Option<&str> = None;
        let staged = fixture.staged_path(FileFolder::FilesField, file_id);
        let stored = fixture.stored_path(FileFolder::FilesField, file_id);

        insert_pending_file(
            &fixture.state,
            fixture.workspace_id,
            fixture.application_id,
            file_id,
            &format!("files-field/{file_id}.txt"),
            i64::try_from(bytes.len()).expect("the declared size fits"),
            uploader,
        )
        .await
        .expect("declaring the pending file row");
        receive_file_stream(
            &fixture.state,
            fixture.workspace_id,
            file_id,
            axum::body::Body::from(&bytes[..]),
        )
        .await
        .expect("streaming the upload body");
        complete_file_upload(&fixture.state, fixture.workspace_id, file_id, None)
            .await
            .expect("completing the upload");

        assert!(!staged.exists());
        assert!(stored.exists());
        let expiry = sqlx::query_scalar::<_, Option<String>>(
            "SELECT settings->>'expiresAt' FROM core.file WHERE id = $1",
        )
        .bind(file_id)
        .fetch_one(&fixture.state.core_pool)
        .await
        .expect("reading the completion expiry");
        assert!(expiry.is_some());
        let expiry_is_future = sqlx::query_scalar::<_, bool>(
            "SELECT (settings->>'expiresAt')::timestamptz > now() FROM core.file WHERE id = $1",
        )
        .bind(file_id)
        .fetch_one(&fixture.state.core_pool)
        .await
        .expect("comparing the completion expiry with the clock");
        assert!(expiry_is_future);
        let completion_bumped_updated_at = sqlx::query_scalar::<_, bool>(
            "SELECT \"updatedAt\" > \"createdAt\" FROM core.file WHERE id = $1",
        )
        .bind(file_id)
        .fetch_one(&fixture.state.core_pool)
        .await
        .expect("comparing the completion timestamps");
        assert!(
            completion_bumped_updated_at,
            "completing an upload must refresh the row timestamps"
        );

        cleanup_stale_files_at(&fixture.state, Utc::now())
            .await
            .expect("cleanup inside the grace period");
        assert_eq!(file_row_count(&fixture.state, file_id).await, 1);
        assert!(stored.exists());

        let deleted = cleanup_stale_files_at(&fixture.state, past_the_grace_period())
            .await
            .expect("cleanup after the grace period");

        assert!(deleted >= 1);
        assert_eq!(file_row_count(&fixture.state, file_id).await, 0);
        assert!(!stored.exists());
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[tokio::test]
    async fn cleanup_leaves_a_soft_deleted_row_outside_the_files_field_folder() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "retention").await;
        clear_pending_upload_rows(&fixture.state).await;
        let picture_id = Uuid::new_v4();
        let stored = fixture.stored_path(FileFolder::CorePicture, picture_id);
        std::fs::create_dir_all(fixture.folder_dir(FileFolder::CorePicture))
            .expect("creating the picture directory");
        std::fs::write(&stored, b"picture-bytes").expect("writing the picture object");

        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings, \
              \"contentSha256\", \"deletedAt\") \
             VALUES ($1, 13, $2, $3, $4, 'image/png', 'UPLOADED', NULL, NULL, now())",
        )
        .bind(picture_id)
        .bind(fixture.workspace_id)
        .bind(fixture.application_id)
        .bind(format!("core-picture/{picture_id}.png"))
        .execute(&fixture.state.core_pool)
        .await
        .expect("inserting the soft deleted picture row");

        let deleted = cleanup_stale_files_at(&fixture.state, past_the_grace_period())
            .await
            .expect("stale file cleanup");

        assert_eq!(deleted, 0);
        assert_eq!(file_row_count(&fixture.state, picture_id).await, 1);
        assert!(stored.exists());
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[tokio::test]
    async fn cleanup_removes_a_staged_copy_left_by_a_replayed_upload() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "replay").await;
        let file_id = Uuid::new_v4();
        let staged = fixture.staged_path(FileFolder::FilesField, file_id);
        let stored = fixture.stored_path(FileFolder::FilesField, file_id);
        std::fs::create_dir_all(staged.parent().expect("staged directory"))
            .expect("creating storage directories");
        std::fs::write(&stored, b"attached-bytes").expect("writing the stored object");
        std::fs::write(&staged, b"replayed-bytes").expect("writing the replayed object");

        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings, \
              \"contentSha256\") \
             VALUES ($1, 14, $2, $3, $4, 'text/plain', 'UPLOADED', \
                     '{\"isTemporaryFile\": false, \"toDelete\": false}'::jsonb, NULL)",
        )
        .bind(file_id)
        .bind(fixture.workspace_id)
        .bind(fixture.application_id)
        .bind(format!("files-field/{file_id}.txt"))
        .execute(&fixture.state.core_pool)
        .await
        .expect("inserting the attached file row");

        cleanup_stale_files_at(&fixture.state, Utc::now())
            .await
            .expect("cleanup inside the grace period");
        assert!(staged.exists());

        let deleted = cleanup_stale_files_at(&fixture.state, past_the_grace_period())
            .await
            .expect("cleanup after the grace period");

        assert_eq!(deleted, 0);
        assert_eq!(file_row_count(&fixture.state, file_id).await, 1);
        assert!(stored.exists());
        assert!(!staged.exists());
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[tokio::test]
    async fn aborting_a_pending_upload_removes_the_row_and_the_staged_object() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "abort-pending").await;
        let file_id = Uuid::new_v4();
        let bytes = b"cancelled midway";
        let uploader = Some("user:upload-owner");
        let staged = fixture.staged_path(FileFolder::FilesField, file_id);

        insert_pending_file(
            &fixture.state,
            fixture.workspace_id,
            fixture.application_id,
            file_id,
            &format!("files-field/{file_id}.txt"),
            i64::try_from(bytes.len()).expect("the declared size fits"),
            uploader,
        )
        .await
        .expect("declaring the pending file row");
        receive_file_stream(
            &fixture.state,
            fixture.workspace_id,
            file_id,
            axum::body::Body::from(&bytes[..]),
        )
        .await
        .expect("streaming the upload body");
        assert!(staged.exists());

        let removed = abort_file_upload(&fixture.state, fixture.workspace_id, file_id, uploader)
            .await
            .expect("cancelling the pending upload");

        assert!(removed);
        assert_eq!(file_row_count(&fixture.state, file_id).await, 0);
        assert!(!staged.exists());
        assert!(!fixture
            .stored_path(FileFolder::FilesField, file_id)
            .exists());
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[tokio::test]
    async fn aborting_a_completed_but_unattached_upload_removes_the_row_and_both_objects() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "abort-temporary").await;
        let file_id = Uuid::new_v4();
        let bytes = b"uploaded then abandoned";
        let uploader = Some("api-key:11111111-1111-1111-1111-111111111111");
        let staged = fixture.staged_path(FileFolder::FilesField, file_id);
        let stored = fixture.stored_path(FileFolder::FilesField, file_id);

        insert_pending_file(
            &fixture.state,
            fixture.workspace_id,
            fixture.application_id,
            file_id,
            &format!("files-field/{file_id}.txt"),
            i64::try_from(bytes.len()).expect("the declared size fits"),
            uploader,
        )
        .await
        .expect("declaring the pending file row");
        receive_file_stream(
            &fixture.state,
            fixture.workspace_id,
            file_id,
            axum::body::Body::from(&bytes[..]),
        )
        .await
        .expect("streaming the upload body");
        complete_file_upload(&fixture.state, fixture.workspace_id, file_id, None)
            .await
            .expect("completing the upload");
        std::fs::write(&staged, b"replayed-copy").expect("recreating the replayed staged copy");
        assert!(stored.exists());
        assert!(staged.exists());

        let removed = abort_file_upload(&fixture.state, fixture.workspace_id, file_id, uploader)
            .await
            .expect("cancelling the temporary upload");

        assert!(removed);
        assert_eq!(file_row_count(&fixture.state, file_id).await, 0);
        assert!(!stored.exists());
        assert!(!staged.exists());
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[tokio::test]
    async fn aborting_a_file_already_attached_to_a_record_is_refused() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "abort-attached").await;
        let file_id = Uuid::new_v4();
        let stored = fixture.stored_path(FileFolder::FilesField, file_id);
        std::fs::create_dir_all(fixture.folder_dir(FileFolder::FilesField))
            .expect("creating the files-field directory");
        std::fs::write(&stored, b"record-attached-bytes").expect("writing the stored object");

        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings, \
              \"contentSha256\") \
             VALUES ($1, 19, $2, $3, $4, 'text/plain', 'UPLOADED', \
                     '{\"isTemporaryFile\": false, \"toDelete\": false}'::jsonb, NULL)",
        )
        .bind(file_id)
        .bind(fixture.workspace_id)
        .bind(fixture.application_id)
        .bind(format!("files-field/{file_id}.txt"))
        .execute(&fixture.state.core_pool)
        .await
        .expect("inserting the attached file row");

        let error = abort_file_upload(&fixture.state, fixture.workspace_id, file_id, None)
            .await
            .expect_err("an attached permanent file must not be cancelled here");

        assert!(matches!(error.code, UploadErrorCode::BadRequest));
        assert_eq!(file_row_count(&fixture.state, file_id).await, 1);
        assert!(stored.exists());
        forget_file_row(&fixture.state, file_id).await;
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[tokio::test]
    async fn aborting_a_file_owned_by_another_workspace_is_refused() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "abort-foreign").await;
        let file_id = Uuid::new_v4();
        let bytes = b"belongs to a neighbour";
        let uploader = Some("user:44444444-4444-4444-4444-444444444444");
        let staged = fixture.staged_path(FileFolder::FilesField, file_id);

        insert_pending_file(
            &fixture.state,
            fixture.workspace_id,
            fixture.application_id,
            file_id,
            &format!("files-field/{file_id}.txt"),
            i64::try_from(bytes.len()).expect("the declared size fits"),
            uploader,
        )
        .await
        .expect("declaring the pending file row");
        receive_file_stream(
            &fixture.state,
            fixture.workspace_id,
            file_id,
            axum::body::Body::from(&bytes[..]),
        )
        .await
        .expect("streaming the upload body");

        let error = abort_file_upload(&fixture.state, Uuid::new_v4(), file_id, uploader)
            .await
            .expect_err("a foreign workspace cannot cancel the upload");

        assert!(matches!(error.code, UploadErrorCode::FileNotFound));
        assert_eq!(file_row_count(&fixture.state, file_id).await, 1);
        assert!(staged.exists());
        forget_file_row(&fixture.state, file_id).await;
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[tokio::test]
    async fn aborting_an_upload_recorded_for_another_principal_is_refused() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "abort-principal").await;
        let file_id = Uuid::new_v4();
        let bytes = b"a co-worker tried to cancel this";
        let staged = fixture.staged_path(FileFolder::FilesField, file_id);
        let owner = Some("user:11111111-1111-1111-1111-111111111111");
        let co_worker = Some("user:22222222-2222-2222-2222-222222222222");

        insert_pending_file(
            &fixture.state,
            fixture.workspace_id,
            fixture.application_id,
            file_id,
            &format!("files-field/{file_id}.txt"),
            i64::try_from(bytes.len()).expect("the declared size fits"),
            owner,
        )
        .await
        .expect("declaring the pending file row");
        receive_file_stream(
            &fixture.state,
            fixture.workspace_id,
            file_id,
            axum::body::Body::from(&bytes[..]),
        )
        .await
        .expect("streaming the upload body");

        let refused = abort_file_upload(&fixture.state, fixture.workspace_id, file_id, co_worker)
            .await
            .expect_err("a workspace co-worker cannot cancel another principal's upload");
        assert!(matches!(refused.code, UploadErrorCode::FileNotFound));

        let foreign_key = abort_file_upload(
            &fixture.state,
            fixture.workspace_id,
            file_id,
            Some("api-key:55555555-5555-5555-5555-555555555555"),
        )
        .await
        .expect_err("an api key may only cancel uploads it created itself");
        assert!(matches!(foreign_key.code, UploadErrorCode::FileNotFound));

        let anonymous = abort_file_upload(&fixture.state, fixture.workspace_id, file_id, None)
            .await
            .expect_err("an unattributed caller cannot cancel an attributed upload");
        assert!(matches!(anonymous.code, UploadErrorCode::FileNotFound));
        assert_eq!(file_row_count(&fixture.state, file_id).await, 1);
        assert!(staged.exists());

        let removed = abort_file_upload(&fixture.state, fixture.workspace_id, file_id, owner)
            .await
            .expect("the uploader can cancel the upload");

        assert!(removed);
        assert_eq!(file_row_count(&fixture.state, file_id).await, 0);
        assert!(!staged.exists());
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_storage_failure_keeps_the_cancellation_tombstone_for_a_retry() {
        use std::os::unix::fs::PermissionsExt;

        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "abort-storage-failure").await;
        let file_id = Uuid::new_v4();
        let bytes = b"cancelled while storage is wedged";
        let staged = fixture.staged_path(FileFolder::FilesField, file_id);
        let stored = fixture.stored_path(FileFolder::FilesField, file_id);
        let uploader = Some("user:33333333-3333-3333-3333-333333333333");

        insert_pending_file(
            &fixture.state,
            fixture.workspace_id,
            fixture.application_id,
            file_id,
            &format!("files-field/{file_id}.txt"),
            i64::try_from(bytes.len()).expect("the declared size fits"),
            uploader,
        )
        .await
        .expect("declaring the pending file row");
        receive_file_stream(
            &fixture.state,
            fixture.workspace_id,
            file_id,
            axum::body::Body::from(&bytes[..]),
        )
        .await
        .expect("streaming the upload body");
        complete_file_upload(&fixture.state, fixture.workspace_id, file_id, None)
            .await
            .expect("completing the upload");
        std::fs::set_permissions(
            fixture.folder_dir(FileFolder::FilesField),
            std::fs::Permissions::from_mode(0o500),
        )
        .expect("making the files-field folder read-only");

        let error = abort_file_upload(&fixture.state, fixture.workspace_id, file_id, uploader)
            .await
            .expect_err("a refused object deletion cannot be ignored");

        assert!(matches!(error.code, UploadErrorCode::StorageInconsistent));
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM core.file WHERE id = $1 AND \"deletedAt\" IS NOT NULL \
                 AND settings @> '{\"toDelete\": true}'::jsonb",
            )
            .bind(file_id)
            .fetch_one(&fixture.state.core_pool)
            .await
            .expect("counting the tombstone"),
            1,
            "the cancelled upload must stay tombstoned until its objects are gone"
        );
        let cancellation_bumped_updated_at = sqlx::query_scalar::<_, bool>(
            "SELECT \"updatedAt\" > \"createdAt\" FROM core.file WHERE id = $1",
        )
        .bind(file_id)
        .fetch_one(&fixture.state.core_pool)
        .await
        .expect("comparing the tombstone timestamps");
        assert!(
            cancellation_bumped_updated_at,
            "the cancellation claim must refresh the row timestamps"
        );
        assert!(
            stored.exists(),
            "the permanent object is still referenced by the tombstone"
        );

        std::fs::set_permissions(
            fixture.folder_dir(FileFolder::FilesField),
            std::fs::Permissions::from_mode(0o700),
        )
        .expect("restoring the files-field folder");
        let removed = abort_file_upload(&fixture.state, fixture.workspace_id, file_id, uploader)
            .await
            .expect("the retry finishes the cancellation");

        assert!(removed);
        assert_eq!(file_row_count(&fixture.state, file_id).await, 0);
        assert!(!stored.exists());
        assert!(!staged.exists());
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    #[tokio::test]
    async fn expiry_cleanup_skips_a_file_a_record_claimed_after_the_select() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = cleanup_fixture(&url, "expiry-claim-race").await;
        let file_id = Uuid::new_v4();
        let bytes = b"attached while the sweep was listing rows";
        let stored = fixture.stored_path(FileFolder::FilesField, file_id);

        insert_pending_file(
            &fixture.state,
            fixture.workspace_id,
            fixture.application_id,
            file_id,
            &format!("files-field/{file_id}.txt"),
            i64::try_from(bytes.len()).expect("the declared size fits"),
            None,
        )
        .await
        .expect("declaring the pending file row");
        receive_file_stream(
            &fixture.state,
            fixture.workspace_id,
            file_id,
            axum::body::Body::from(&bytes[..]),
        )
        .await
        .expect("streaming the upload body");
        complete_file_upload(&fixture.state, fixture.workspace_id, file_id, None)
            .await
            .expect("completing the upload");
        sqlx::query(
            "UPDATE core.file SET settings = jsonb_set(settings, '{expiresAt}', \
             to_jsonb(to_char(now() - make_interval(secs => 60), \
                            'YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"'))) \
             WHERE id = $1",
        )
        .bind(file_id)
        .execute(&fixture.state.core_pool)
        .await
        .expect("expiring the temporary file");

        let listed = find_file(&fixture.state, fixture.workspace_id, file_id)
            .await
            .expect("listing the expired temporary row");
        claim_file_for_record(&fixture.state, file_id).await;
        let storage = file_storage(&fixture.state).expect("local storage");
        let location = FileLocation {
            workspace_id: fixture.workspace_id,
            application_universal_identifier: fixture.universal_identifier,
            folder: FileFolder::FilesField,
        };
        let resource_path = remove_file_folder_from_file_entity_path(&listed.path)
            .expect("deriving the resource path");

        let reaped = reap_expired_temporary_file(
            &fixture.state,
            &storage,
            file_id,
            &location,
            &resource_path,
            Utc::now(),
        )
        .await;

        assert_eq!(reaped, 0, "a claimed file is no longer temporary");
        assert_eq!(file_row_count(&fixture.state, file_id).await, 1);
        assert!(stored.exists(), "the record keeps its attachment bytes");
        assert!(
            !temporary_file(
                &sqlx::query_scalar::<_, Option<Value>>(
                    "SELECT settings FROM core.file WHERE id = $1",
                )
                .bind(file_id)
                .fetch_one(&fixture.state.core_pool)
                .await
                .expect("reading the claimed settings"),
            ),
            "the sweep must not rewrite the claim"
        );

        release_file_from_record(&fixture.state, file_id).await;
        let reaped = reap_expired_temporary_file(
            &fixture.state,
            &storage,
            file_id,
            &location,
            &resource_path,
            Utc::now(),
        )
        .await;

        assert_eq!(reaped, 1, "the same sweep reaps the file while temporary");
        assert_eq!(file_row_count(&fixture.state, file_id).await, 0);
        assert!(!stored.exists());
        let _ = std::fs::remove_dir_all(&fixture.root);
    }

    async fn claim_file_for_record(state: &AppState, file_id: Uuid) {
        sqlx::query(
            "UPDATE core.file SET settings = jsonb_set(settings, '{isTemporaryFile}', \
             'false'::jsonb, true) WHERE id = $1",
        )
        .bind(file_id)
        .execute(&state.core_pool)
        .await
        .expect("claiming the file for a record");
    }

    async fn release_file_from_record(state: &AppState, file_id: Uuid) {
        sqlx::query(
            "UPDATE core.file SET settings = jsonb_set(settings, '{isTemporaryFile}', \
             'true'::jsonb, true) WHERE id = $1",
        )
        .bind(file_id)
        .execute(&state.core_pool)
        .await
        .expect("releasing the file back to temporary");
    }
}
