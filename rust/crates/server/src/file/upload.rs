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
pub const PENDING_FILE_CLEANUP_BATCH_SIZE: i64 = 200;
pub const FILES_FIELD_TEMPORARY_MAX_AGE_SECS: i64 = 24 * 60 * 60;
pub const PENDING_UPLOAD_PREFIX_REPLAY_GRACE_SECS: i64 = 60;
pub const DIRECT_UPLOAD_CONTENT_TYPE: &str = "application/octet-stream";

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

pub async fn create_file_upload(
    state: &AppState,
    workspace_id: Uuid,
    filename: &str,
    size: i64,
    folder: FileFolder,
    field_metadata_id: Option<Uuid>,
    field_metadata_universal_identifier: Option<Uuid>,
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
    )
    .await?;

    let target = build_upload_target(
        state,
        location.location(workspace_id),
        stored_id,
        &location.resource_path,
        DIRECT_UPLOAD_CONTENT_TYPE.to_string(),
        size as u64,
    )
    .await?;
    let pending_upload_expires_at = target
        .expires_at
        .checked_add_signed(chrono::Duration::seconds(
            PENDING_UPLOAD_PREFIX_REPLAY_GRACE_SECS,
        ))
        .ok_or_else(|| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                "The configured upload URL lifetime is invalid",
                "The upload target could not be created.",
            )
        })?;
    sqlx::query(
        "UPDATE core.file SET settings = COALESCE(settings, '{}'::jsonb) || \
         jsonb_build_object('expiresAt', $2::text, 'pendingUploadExpiresAt', $3::text), \
         \"updatedAt\" = now() WHERE id = $1 AND \"workspaceId\" = $4 \
         AND path LIKE 'files-field/%' AND status = 'PENDING'::core.file_status_enum \
         AND settings @> '{\"isTemporaryFile\": true}'::jsonb",
    )
    .bind(stored_id)
    .bind(target.expires_at.to_rfc3339())
    .bind(pending_upload_expires_at.to_rfc3339())
    .bind(workspace_id)
    .execute(&state.core_pool)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "The upload target could not be created.",
        )
    })?;

    Ok(target)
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

async fn application_storage_identifier(
    state: &AppState,
    workspace_id: Uuid,
    application_id: Uuid,
) -> Result<Uuid, UploadError> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT \"universalIdentifier\" FROM core.application \
         WHERE id = $1 AND \"workspaceId\" = $2",
    )
    .bind(application_id)
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "Application storage could not be read.",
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
) -> Result<Uuid, UploadError> {
    let settings = json!({ "isTemporaryFile": true, "toDelete": false });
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

        ensure_files_field_temporary_expiry(state, workspace_id, file_id).await?;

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

    let temporary_expires_at = Utc::now()
        .checked_add_signed(chrono::Duration::seconds(
            FILES_FIELD_TEMPORARY_MAX_AGE_SECS,
        ))
        .ok_or_else(|| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                "Temporary file expiry could not be calculated",
                "The file could not be confirmed.",
            )
        })?
        .to_rfc3339();
    let affected = sqlx::query(
        "UPDATE core.file SET status = 'UPLOADED'::core.file_status_enum, \"mimeType\" = $3, size = $4, \
         settings = CASE WHEN path LIKE 'files-field/%' THEN \
             jsonb_set(COALESCE(settings, '{}'::jsonb), '{expiresAt}', to_jsonb($5::text), true) \
             ELSE settings END, \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 AND status = 'PENDING'::core.file_status_enum \
         AND \"deletedAt\" IS NULL",
    )
    .bind(file_id)
    .bind(workspace_id)
    .bind(&info.mime_type)
    .bind(size)
    .bind(temporary_expires_at)
    .execute(&state.core_pool)
    .await
    .map_err(|error| UploadError::new(
        UploadErrorCode::StorageInconsistent,
        error.to_string(),
        "The file could not be confirmed.",
    ))?
    .rows_affected();

    if affected == 0 {
        return Err(UploadError::new(
            UploadErrorCode::FileNotFound,
            format!("File {file_id} was reaped while its upload was being completed"),
            "This upload expired before it was confirmed. Please upload the file again.",
        ));
    }

    signed_completion(state, &file, folder, workspace_id, size).await
}

async fn ensure_files_field_temporary_expiry(
    state: &AppState,
    workspace_id: Uuid,
    file_id: Uuid,
) -> Result<(), UploadError> {
    let expires_at = Utc::now()
        .checked_add_signed(chrono::Duration::seconds(
            FILES_FIELD_TEMPORARY_MAX_AGE_SECS,
        ))
        .ok_or_else(|| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                "Temporary file expiry could not be calculated",
                "The file could not be confirmed.",
            )
        })?
        .to_rfc3339();
    sqlx::query(
        "UPDATE core.file SET settings = CASE WHEN settings ? 'expiresAt' THEN settings \
             ELSE jsonb_set(COALESCE(settings, '{}'::jsonb), '{expiresAt}', to_jsonb($3::text), true) \
             END, \"updatedAt\" = now() WHERE id = $1 AND \"workspaceId\" = $2 \
             AND path LIKE 'files-field/%' AND status = 'UPLOADED'::core.file_status_enum \
             AND \"deletedAt\" IS NULL AND settings @> '{\"isTemporaryFile\": true}'::jsonb",
    )
    .bind(file_id)
    .bind(workspace_id)
    .bind(expires_at)
    .execute(&state.core_pool)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "The file expiry could not be confirmed.",
        )
    })?;
    Ok(())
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

pub async fn abort_files_field_upload(
    state: &AppState,
    workspace_id: Uuid,
    file_id: Uuid,
) -> Result<bool, UploadError> {
    let mut transaction = state.core_pool.begin().await.map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "The upload could not be cancelled.",
        )
    })?;
    let file = sqlx::query_as::<_, StoredFileRow>(
        "SELECT id, \"workspaceId\", path, size, \"mimeType\", status::text AS status, \
         \"applicationId\", settings, \"createdAt\", \"deletedAt\" \
         FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 \
         AND path LIKE 'files-field/%' FOR UPDATE",
    )
    .bind(file_id)
    .bind(workspace_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "The upload could not be cancelled.",
        )
    })?;
    let Some(file) = file else {
        transaction.commit().await.map_err(|error| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                error.to_string(),
                "The upload could not be cancelled.",
            )
        })?;
        return Ok(false);
    };
    if !temporary_file(&file.settings) || !matches!(file.status.as_str(), "PENDING" | "UPLOADED") {
        transaction.commit().await.map_err(|error| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                error.to_string(),
                "The upload could not be cancelled.",
            )
        })?;
        return Ok(false);
    }

    sqlx::query(
        "UPDATE core.file SET \"deletedAt\" = COALESCE(\"deletedAt\", now()), \
         \"updatedAt\" = now() WHERE id = $1 AND \"workspaceId\" = $2 \
         AND path LIKE 'files-field/%' AND settings @> '{\"isTemporaryFile\": true}'::jsonb",
    )
    .bind(file_id)
    .bind(workspace_id)
    .execute(&mut *transaction)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "The upload could not be cancelled.",
        )
    })?;
    transaction.commit().await.map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "The upload could not be cancelled.",
        )
    })?;

    let application_universal_identifier =
        application_storage_identifier(state, workspace_id, file.application_id).await?;
    let resource_path =
        remove_file_folder_from_file_entity_path(&file.path).map_err(|message| {
            UploadError::new(
                UploadErrorCode::BadRequest,
                message,
                "This file type is not supported.",
            )
        })?;
    let location = FileLocation {
        workspace_id,
        application_universal_identifier,
        folder: FileFolder::FilesField,
    };
    let storage = file_storage(state).map_err(UploadError::from)?;
    let pending_resource_path = build_pending_upload_resource_path(file_id, &resource_path);
    for resource_path in [&pending_resource_path, &resource_path] {
        match storage.delete_file(&location, resource_path).await {
            Ok(()) | Err(StorageError::FileNotFound) => {}
            Err(error) => return Err(UploadError::from(error)),
        }
    }

    Ok(true)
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

pub async fn cleanup_stale_files(state: &AppState) -> Result<i64, UploadError> {
    let storage = file_storage(state)?;
    reap_expired_files_field_pending_prefixes(state, &storage).await?;
    let stale = sqlx::query_as::<_, StoredFileRow>(
        "SELECT id, \"workspaceId\", path, size, \"mimeType\", status::text AS status, \
         \"applicationId\", settings, \"createdAt\", \"deletedAt\" \
         FROM core.file \
         WHERE (status = 'PENDING'::core.file_status_enum \
                AND \"createdAt\" < now() - make_interval(secs => $1) \
                AND \"workspaceId\" IS NOT NULL \
                AND (path NOT LIKE 'files-field/%' \
                    OR \"settings\"->>'pendingUploadExpiresAt' IS NULL \
                    OR (\"settings\"->>'pendingUploadExpiresAt')::timestamptz <= now()) \
                AND (\"deletedAt\" IS NULL OR path LIKE 'files-field/%') \
                AND path NOT LIKE 'workspace-data-export/%') \
            OR (status = 'PENDING'::core.file_status_enum \
                AND \"workspaceId\" IS NOT NULL AND path LIKE 'files-field/%' \
                AND (\"settings\"->>'pendingUploadExpiresAt')::timestamptz <= now()) \
            OR (path LIKE 'record-export/%' \
                AND \"createdAt\" < now() - make_interval(secs => $2) \
                AND \"workspaceId\" IS NOT NULL) \
            OR (status = 'UPLOADED'::core.file_status_enum \
                AND \"workspaceId\" IS NOT NULL \
                AND path LIKE 'files-field/%' \
                AND settings @> '{\"isTemporaryFile\": true}' \
                AND (\"settings\"->>'expiresAt')::timestamptz <= now() \
                AND \"deletedAt\" IS NULL) \
            OR (\"deletedAt\" IS NOT NULL AND \"workspaceId\" IS NOT NULL \
                AND path LIKE 'files-field/%' \
                AND (\"settings\"->>'pendingUploadExpiresAt' IS NULL \
                    OR (\"settings\"->>'pendingUploadExpiresAt')::timestamptz <= now())) \
         LIMIT $3",
    )
    .bind(PENDING_FILE_MAX_AGE_SECS)
    .bind(RECORD_EXPORT_FILE_MAX_AGE_SECS)
    .bind(PENDING_FILE_CLEANUP_BATCH_SIZE)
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
            let application =
                application_storage_identifier(state, workspace_id, file.application_id).await;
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

            let pending_path = build_pending_upload_resource_path(file.id, &resource_path);
            if (file.deleted_at.is_some() || file.status == "PENDING")
                && delete_file_if_present(&storage, &location, &pending_path)
                    .await
                    .is_err()
            {
                continue;
            }
            if delete_file_if_present(&storage, &location, &resource_path)
                .await
                .is_err()
            {
                continue;
            }

            let delete_sql = if file.deleted_at.is_some() {
                "DELETE FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NOT NULL"
            } else {
                "DELETE FROM core.file WHERE id = $1 AND \"workspaceId\" = $2"
            };
            let affected = sqlx::query(delete_sql)
                .bind(file.id)
                .bind(workspace_id)
                .execute(&state.core_pool)
                .await
                .map(|result| result.rows_affected())
                .unwrap_or_default();

            deleted += affected as i64;

            continue;
        }

        let Ok(application_universal_identifier) =
            application_storage_identifier(state, workspace_id, file.application_id).await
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

        let pending_path = build_pending_upload_resource_path(file.id, &resource_path);
        if delete_file_if_present(&storage, &location, &pending_path)
            .await
            .is_err()
            || delete_file_if_present(&storage, &location, &resource_path)
                .await
                .is_err()
        {
            continue;
        }

        let affected = sqlx::query(
            "DELETE FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 \
             AND status = 'PENDING'::core.file_status_enum",
        )
        .bind(file.id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .map(|result| result.rows_affected())
        .unwrap_or_default();

        deleted += affected as i64;
    }

    Ok(deleted)
}

async fn reap_expired_files_field_pending_prefixes(
    state: &AppState,
    storage: &FileStorage,
) -> Result<(), UploadError> {
    let expired = sqlx::query_as::<_, (Uuid, Uuid, Uuid, String)>(
        "SELECT id, \"workspaceId\", \"applicationId\", path FROM core.file \
         WHERE \"workspaceId\" IS NOT NULL AND path LIKE 'files-field/%' \
         AND \"settings\"->>'pendingUploadExpiresAt' IS NOT NULL \
         AND (\"settings\"->>'pendingUploadExpiresAt')::timestamptz <= now() \
         ORDER BY (\"settings\"->>'pendingUploadExpiresAt')::timestamptz LIMIT $1",
    )
    .bind(PENDING_FILE_CLEANUP_BATCH_SIZE)
    .fetch_all(&state.core_pool)
    .await
    .map_err(|error| {
        UploadError::new(
            UploadErrorCode::StorageInconsistent,
            error.to_string(),
            "Expired upload prefixes could not be listed.",
        )
    })?;

    for (file_id, workspace_id, application_id, path) in expired {
        let Some(resource_path) = path.strip_prefix("files-field/") else {
            continue;
        };
        let Ok(application_universal_identifier) =
            application_storage_identifier(state, workspace_id, application_id).await
        else {
            continue;
        };
        let location = FileLocation {
            workspace_id,
            application_universal_identifier,
            folder: FileFolder::FilesField,
        };
        let pending_path = build_pending_upload_resource_path(file_id, resource_path);
        if delete_file_if_present(storage, &location, &pending_path)
            .await
            .is_err()
        {
            continue;
        }
        sqlx::query(
            "UPDATE core.file SET settings = CASE WHEN status = 'PENDING'::core.file_status_enum \
                 THEN settings ELSE settings - 'pendingUploadExpiresAt' END, \
             \"updatedAt\" = now() WHERE id = $1 AND \"workspaceId\" = $2 \
             AND path LIKE 'files-field/%' \
             AND (\"settings\"->>'pendingUploadExpiresAt')::timestamptz <= now()",
        )
        .bind(file_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .map_err(|error| {
            UploadError::new(
                UploadErrorCode::StorageInconsistent,
                error.to_string(),
                "Expired upload metadata could not be cleared.",
            )
        })?;
    }

    Ok(())
}

async fn delete_file_if_present(
    storage: &FileStorage,
    location: &FileLocation,
    resource_path: &str,
) -> Result<(), StorageError> {
    match storage.delete_file(location, resource_path).await {
        Ok(()) | Err(StorageError::FileNotFound) => Ok(()),
        Err(error) => Err(error),
    }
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

    #[tokio::test]
    async fn cleanup_expires_unattached_completed_files_and_pending_prefixes() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let mut seeded = seeded_workspace(&url)
            .await
            .expect("seeded temporary cleanup workspace");
        let root = std::env::temp_dir().join(format!("nudge-temp-file-{}", Uuid::new_v4()));
        let mut config = (*seeded.state.config).clone();
        config.storage_local_path = root.clone();
        seeded.state.config = std::sync::Arc::new(config);
        let (application_id, application_universal_identifier): (Uuid, Uuid) = sqlx::query_as(
            "SELECT w.\"workspaceCustomApplicationId\", a.\"universalIdentifier\" \
             FROM core.workspace w JOIN core.application a \
             ON a.id = w.\"workspaceCustomApplicationId\" WHERE w.id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("workspace application identifiers");
        let file_id = Uuid::new_v4();
        let filename = format!("{file_id}.txt");
        let folder = root
            .join(seeded.workspace_id.to_string())
            .join(application_universal_identifier.to_string())
            .join(FileFolder::FilesField.as_str());
        let pending = folder
            .join(crate::file::validation::PENDING_UPLOAD_PATH_PREFIX)
            .join(file_id.to_string());
        std::fs::create_dir_all(&pending).expect("create temporary file directories");
        let final_object = folder.join(&filename);
        let pending_object = pending.join(&filename);
        std::fs::write(&final_object, b"completed file bytes")
            .expect("write completed file object");
        std::fs::write(&pending_object, b"replayed pending bytes")
            .expect("write pending upload object");

        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings) \
             VALUES ($1, 20, $2, $3, $4, 'text/plain', 'UPLOADED', $5)",
        )
        .bind(file_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(format!("files-field/{filename}"))
        .bind(json!({
            "isTemporaryFile": true,
            "toDelete": false,
            "expiresAt": "2000-01-01T00:00:00Z",
            "pendingUploadExpiresAt": "2000-01-01T00:00:00Z"
        }))
        .execute(&seeded.state.core_pool)
        .await
        .expect("insert expired temporary file row");
        let unrelated_file_ids = [Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()];
        for (file_id, path) in unrelated_file_ids.into_iter().zip([
            format!("core-picture/{}.png", Uuid::new_v4()),
            format!("email-attachment/{}.pdf", Uuid::new_v4()),
            format!("app-tarball/{}.tgz", Uuid::new_v4()),
        ]) {
            sqlx::query(
                "INSERT INTO core.file \
                 (id, size, \"workspaceId\", \"applicationId\", path, status, \"deletedAt\") \
                 VALUES ($1, 12, $2, $3, $4, 'UPLOADED', now())",
            )
            .bind(file_id)
            .bind(seeded.workspace_id)
            .bind(application_id)
            .bind(path)
            .execute(&seeded.state.core_pool)
            .await
            .expect("insert unrelated soft-deleted file row");
        }

        cleanup_stale_files(&seeded.state)
            .await
            .expect("clean completed temporary upload");
        let remaining =
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.file WHERE id = $1")
                .bind(file_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("count expired temporary file row");
        assert_eq!(remaining, 0);
        assert!(!final_object.exists());
        assert!(!pending_object.exists());
        let unrelated_rows = sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM core.file WHERE id = ANY($1::uuid[])",
        )
        .bind(unrelated_file_ids.to_vec())
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("count unrelated soft-deleted rows");
        assert_eq!(unrelated_rows, 3);

        let cancelled_file_id = Uuid::new_v4();
        let cancelled_filename = format!("{cancelled_file_id}.txt");
        let cancelled_pending = folder
            .join(crate::file::validation::PENDING_UPLOAD_PATH_PREFIX)
            .join(cancelled_file_id.to_string());
        std::fs::create_dir_all(&cancelled_pending).expect("create cancelled upload directory");
        let cancelled_final_object = folder.join(&cancelled_filename);
        let cancelled_pending_object = cancelled_pending.join(&cancelled_filename);
        std::fs::write(&cancelled_final_object, b"final bytes")
            .expect("write cancelled final object");
        std::fs::write(&cancelled_pending_object, b"pending bytes")
            .expect("write cancelled pending object");
        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings) \
             VALUES ($1, 12, $2, $3, $4, 'application/octet-stream', 'PENDING', $5)",
        )
        .bind(cancelled_file_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .bind(format!("files-field/{cancelled_filename}"))
        .bind(json!({
            "isTemporaryFile": true,
            "toDelete": false,
            "expiresAt": "2000-01-01T00:00:00Z",
            "pendingUploadExpiresAt": "2000-01-01T00:00:00Z"
        }))
        .execute(&seeded.state.core_pool)
        .await
        .expect("insert cancelled temporary file row");
        assert!(
            abort_files_field_upload(&seeded.state, seeded.workspace_id, cancelled_file_id)
                .await
                .expect("cancel the upload")
        );
        assert!(!cancelled_final_object.exists());
        assert!(!cancelled_pending_object.exists());
        cleanup_stale_files(&seeded.state)
            .await
            .expect("remove cancelled upload tombstone");
        let cancelled_rows =
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.file WHERE id = $1")
                .bind(cancelled_file_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("count cancelled file row");
        assert_eq!(cancelled_rows, 0);
        sqlx::query("DELETE FROM core.file WHERE id = ANY($1::uuid[])")
            .bind(unrelated_file_ids.to_vec())
            .execute(&seeded.state.core_pool)
            .await
            .expect("remove unrelated cleanup fixtures");

        crate::query::runner::test_support::drop_workspace(&seeded).await;
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn s3_replayed_presigned_put_is_removed_after_the_target_expires() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        if !s3_replay_test_is_configured() {
            return;
        }
        let _expiry_override = PresignedExpiryOverride::short();
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = seeded_workspace(&url)
            .await
            .expect("seeded replay test workspace");
        let schema = crate::query::runner::test_support::runner_schema(&seeded).await;
        let field = schema
            .object("person")
            .expect("person object")
            .fields_by_name
            .get("avatarFile")
            .expect("avatar files field")
            .clone();
        let target = create_file_upload(
            &seeded.state,
            seeded.workspace_id,
            "replay.png",
            8,
            FileFolder::FilesField,
            Some(field.id),
            None,
        )
        .await
        .expect("presigned upload target");
        let bytes = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        let http = reqwest::Client::new();
        let first_put = http
            .put(&target.upload_url)
            .header(reqwest::header::CONTENT_TYPE, &target.content_type)
            .body(bytes.clone())
            .send()
            .await
            .expect("first presigned upload");
        assert!(first_put.status().is_success());
        complete_file_upload(&seeded.state, seeded.workspace_id, target.file_id, None)
            .await
            .expect("complete the file upload");
        let replay = http
            .put(&target.upload_url)
            .header(reqwest::header::CONTENT_TYPE, &target.content_type)
            .body(bytes)
            .send()
            .await
            .expect("replay presigned upload");
        assert!(replay.status().is_success());

        let application_universal_identifier: Uuid = sqlx::query_scalar(
            "SELECT a.\"universalIdentifier\" FROM core.file f \
             JOIN core.application a ON a.id = f.\"applicationId\" WHERE f.id = $1",
        )
        .bind(target.file_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("upload application identifier");
        let file = find_file(&seeded.state, seeded.workspace_id, target.file_id)
            .await
            .expect("uploaded file row");
        let location = FileLocation {
            workspace_id: seeded.workspace_id,
            application_universal_identifier,
            folder: FileFolder::FilesField,
        };
        let resource_path = remove_file_folder_from_file_entity_path(&file.path)
            .expect("files field resource path");
        let pending_path = build_pending_upload_resource_path(target.file_id, &resource_path);
        let storage = file_storage(&seeded.state).expect("S3 file storage");
        assert!(storage
            .metadata(&location, &pending_path)
            .await
            .expect("replayed object metadata")
            .is_some());

        let delay = (target.expires_at - Utc::now())
            .to_std()
            .unwrap_or_default()
            .saturating_add(std::time::Duration::from_secs(
                PENDING_UPLOAD_PREFIX_REPLAY_GRACE_SECS as u64,
            ));
        tokio::time::sleep(delay).await;
        cleanup_stale_files(&seeded.state)
            .await
            .expect("reap expired replay object");
        assert!(storage
            .metadata(&location, &pending_path)
            .await
            .expect("metadata after reaping")
            .is_none());
        let settings: Value = sqlx::query_scalar("SELECT settings FROM core.file WHERE id = $1")
            .bind(target.file_id)
            .fetch_one(&seeded.state.core_pool)
            .await
            .expect("settings after reaping");
        assert!(settings.get("pendingUploadExpiresAt").is_none());
        assert!(
            abort_files_field_upload(&seeded.state, seeded.workspace_id, target.file_id)
                .await
                .expect("remove the completed test upload")
        );
        cleanup_stale_files(&seeded.state)
            .await
            .expect("remove the cancelled S3 file row");
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    struct PresignedExpiryOverride(Option<std::ffi::OsString>);

    impl PresignedExpiryOverride {
        fn short() -> Self {
            let previous = std::env::var_os("STORAGE_S3_PRESIGNED_URL_EXPIRES_IN");
            std::env::set_var("STORAGE_S3_PRESIGNED_URL_EXPIRES_IN", "5");
            Self(previous)
        }
    }

    impl Drop for PresignedExpiryOverride {
        fn drop(&mut self) {
            if let Some(previous) = self.0.take() {
                std::env::set_var("STORAGE_S3_PRESIGNED_URL_EXPIRES_IN", previous);
            } else {
                std::env::remove_var("STORAGE_S3_PRESIGNED_URL_EXPIRES_IN");
            }
        }
    }

    fn s3_replay_test_is_configured() -> bool {
        [
            "STORAGE_TYPE",
            "STORAGE_S3_NAME",
            "STORAGE_S3_REGION",
            "STORAGE_S3_ENDPOINT",
            "STORAGE_S3_ACCESS_KEY_ID",
            "STORAGE_S3_SECRET_ACCESS_KEY",
            "STORAGE_S3_PRESIGNED_URL_ENABLED",
        ]
        .iter()
        .all(|key| std::env::var(key).is_ok())
            && std::env::var("STORAGE_TYPE").is_ok_and(|value| value.eq_ignore_ascii_case("s3"))
            && std::env::var("STORAGE_S3_PRESIGNED_URL_ENABLED")
                .is_ok_and(|value| !matches!(value.trim(), "false" | "0"))
    }
}
