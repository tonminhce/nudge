use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use axum::http::header::AUTHORIZATION;
use axum::http::HeaderMap;
use serde_json::json;
use serde_json::Value;
use sha2::Digest;
use sha2::Sha256;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::auth::jwt_service::TokenType;
use crate::auth::middleware::AuthContext;
use crate::file::folder::FileFolder;
use crate::file::storage::FileLocation;
use crate::file::storage::StorageError;
use crate::file::storage::Writer;
use crate::file::upload::file_storage;
use crate::metadata::api::errors::GraphQlError;
use crate::metadata::api::service::load_flat_maps;
use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::FlatFieldMetadata;
use crate::metadata::flat::FlatObjectMetadata;
use crate::metadata::flat::RelationType;
use crate::metadata::names::TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER;
use crate::permissions::records_permissions_for_auth;
use crate::permissions::user_workspace_permissions_for_auth;
use crate::query::runner::find_many;
use crate::query::runner::FindManyArgs;
use crate::query::runner::RunnerSchema;
use crate::state::AppState;

pub const RECORD_EXPORT_PAGE_SIZE: usize = 1000;
pub const RECORD_EXPORT_MAX_DURATION: Duration = Duration::from_secs(60 * 60);
pub const RECORD_EXPORT_MAX_FILE_BYTES: usize = 1024 * 1024 * 1024;
const RECORD_EXPORT_CONNECTION_TTL_MS: usize = 30_000;
const RECORD_EXPORT_DOWNLOAD_TOKEN_TTL_SECONDS: u64 = 60;
const CSV_BUFFER_BYTES: usize = 64 * 1024;

const RELEASE_EXPORT_LEASE: &str =
    "if redis.call('GET', KEYS[1]) == ARGV[1] then return redis.call('DEL', KEYS[1]) end return 0";
const RENEW_EXPORT_LEASE: &str = "if redis.call('GET', KEYS[1]) == ARGV[1] then return redis.call('PEXPIRE', KEYS[1], ARGV[2]) end return 0";

#[derive(Debug, Clone, PartialEq)]
pub struct RecordExportUpdate {
    pub id: Uuid,
    pub filename: String,
    pub progress: u8,
    pub error_message: Option<String>,
    pub download_path: Option<String>,
}

pub struct RecordExportSubscription {
    pub id: Uuid,
    pub filename: String,
    pub updates: mpsc::Receiver<RecordExportUpdate>,
    task: Option<JoinHandle<()>>,
    lifecycle: Option<ExportLifecycle>,
}

impl RecordExportSubscription {
    pub fn mark_download_ready(&self) {
        if let Some(lifecycle) = &self.lifecycle {
            lifecycle.keep_file.store(true, Ordering::Release);
        }
    }
}

impl Drop for RecordExportSubscription {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
            if let Some(lifecycle) = self.lifecycle.take() {
                tokio::spawn(async move {
                    let _ = task.await;
                    drop(lifecycle);
                });
            }
        }
    }
}

pub struct RecordExportHandle {
    state: AppState,
    auth: AuthContext,
    workspace_id: Uuid,
    object_name: String,
    columns: Vec<RecordExportColumn>,
    selected_field_names: Vec<String>,
    filter: Option<Value>,
    order_by: Option<Value>,
    runner_schema: RunnerSchema,
    export_id: Uuid,
    filename: String,
    request_token_hash: String,
    permissions_hash: String,
    active_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RecordExportColumn {
    field_name: String,
    label: String,
    field_type: FieldMetadataType,
    sub_field_name: Option<String>,
}

struct ExportLifecycle {
    state: AppState,
    workspace_id: Uuid,
    export_id: Uuid,
    active_key: String,
    file_location: FileLocation,
    resource_path: String,
    keep_file: Arc<AtomicBool>,
}

impl Drop for ExportLifecycle {
    fn drop(&mut self) {
        let state = self.state.clone();
        let workspace_id = self.workspace_id;
        let export_id = self.export_id;
        let active_key = self.active_key.clone();
        let file_location = self.file_location;
        let resource_path = self.resource_path.clone();
        let keep_file = self.keep_file.load(Ordering::Acquire);
        tokio::spawn(async move {
            release_active_export(&state, &active_key, export_id).await;
            if !keep_file {
                delete_export_file(
                    &state,
                    workspace_id,
                    export_id,
                    &file_location,
                    &resource_path,
                )
                .await;
            }
        });
    }
}

pub async fn begin_record_export(
    state: &AppState,
    auth: &AuthContext,
    headers: &HeaderMap,
    input: Option<&Value>,
) -> Result<RecordExportHandle, GraphQlError> {
    let workspace_id = auth
        .workspace_id
        .ok_or_else(|| GraphQlError::forbidden("Could not retrieve workspace ID"))?;
    assert_export_principal(auth)?;
    let request_token = request_token(headers, &state.config)
        .ok_or_else(|| GraphQlError::forbidden("Sign in to export records."))?;
    let request_token_hash = hash_token(&request_token);
    let permission_snapshot = permission_snapshot(state, auth).await?;
    if !has_export_permission(&permission_snapshot) {
        return Err(GraphQlError::forbidden(
            "You do not have permission to export records.",
        ));
    }
    let permissions_hash = hash_json(&permission_snapshot)?;
    let input = parse_input(input)?;
    let maps = load_flat_maps(state, workspace_id).await?;
    let object = maps
        .object_metadata_maps
        .find_by_id(&input.object_metadata_id.to_string())
        .cloned()
        .ok_or_else(|| GraphQlError::not_found("Object metadata not found"))?;
    let raw_fields = input
        .field_metadata_ids
        .iter()
        .map(|field_id| {
            let field = maps
                .field_metadata_maps
                .find_by_id(&field_id.to_string())
                .cloned()
                .ok_or_else(|| GraphQlError::not_found("Field metadata not found"))?;
            if field.object_metadata_id != object.id || !field.is_active {
                return Err(GraphQlError::user_input(
                    "An export field is no longer available.",
                ));
            }
            Ok(field)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let columns = build_export_columns(
        &raw_fields,
        &object,
        &maps.field_metadata_maps,
        &maps.object_metadata_maps,
    )?;
    let selected_field_names = columns
        .iter()
        .map(|column| column.field_name.clone())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let records_permissions = records_permissions_for_auth(state, auth)
        .await
        .map_err(GraphQlError::from)?
        .ok_or_else(|| GraphQlError::forbidden("You do not have permission to export records."))?;
    let objects = maps
        .object_metadata_maps
        .by_universal_identifier
        .values()
        .cloned()
        .collect::<Vec<_>>();
    let indexes = &maps.index_metadata_maps;
    let runner_schema = RunnerSchema::build_with_permissions(
        &workspace_id,
        &objects,
        &maps.field_metadata_maps,
        indexes,
        records_permissions,
        auth.workspace_member_id,
    )
    .map_err(|error| GraphQlError::internal(error.to_string()))?
    .with_user_workspace_id(auth.user_workspace_id);
    let lease_key = export_active_key(state, workspace_id);
    let mut connection = state
        .redis
        .get_multiplexed_async_connection()
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    let export_id = Uuid::new_v4();
    let acquired: Option<String> = redis::cmd("SET")
        .arg(&lease_key)
        .arg(export_id.to_string())
        .arg("NX")
        .arg("PX")
        .arg(RECORD_EXPORT_CONNECTION_TTL_MS)
        .query_async(&mut connection)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    if acquired.is_none() {
        return Err(GraphQlError::conflict(
            "An export is already running in this workspace. Please wait for it to finish.",
        ));
    }
    let filename = format!("{}.csv", object.name_singular);
    Ok(RecordExportHandle {
        state: state.clone(),
        auth: auth.clone(),
        workspace_id,
        object_name: object.name_singular.clone(),
        columns,
        selected_field_names,
        filter: input.filter,
        order_by: input.order_by,
        runner_schema,
        export_id,
        filename,
        request_token_hash,
        permissions_hash,
        active_key: lease_key,
    })
}

impl RecordExportHandle {
    pub fn start(self) -> RecordExportSubscription {
        let (sender, updates) = mpsc::channel(4);
        let export_id = self.export_id;
        let filename = self.filename.clone();
        let keep_file = Arc::new(AtomicBool::new(false));
        let file_location = FileLocation {
            workspace_id: self.workspace_id,
            application_universal_identifier: Uuid::parse_str(
                TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER,
            )
            .expect("the standard application identifier is a UUID"),
            folder: FileFolder::RecordExport,
        };
        let resource_path = format!("{}.csv", self.export_id);
        let state = self.state.clone();
        let active_key = self.active_key.clone();
        let lease_id = self.export_id;
        let lifecycle = ExportLifecycle {
            state: state.clone(),
            workspace_id: self.workspace_id,
            export_id: self.export_id,
            active_key: self.active_key.clone(),
            file_location,
            resource_path,
            keep_file: keep_file.clone(),
        };
        let task = tokio::spawn(async move {
            let export_id = self.export_id;
            let filename = self.filename.clone();
            let (stop_heartbeat, mut heartbeat_stop) = tokio::sync::watch::channel(false);
            let (lease_lost, mut lease_lost_receiver) = tokio::sync::oneshot::channel();
            let heartbeat = tokio::spawn(async move {
                loop {
                    tokio::select! {
                        _ = tokio::time::sleep(Duration::from_secs(5)) => {
                            if renew_export_lease(&state, &active_key, lease_id).await.is_err() {
                                let _ = lease_lost.send(());
                                return;
                            }
                        }
                        changed = heartbeat_stop.changed() => {
                            if changed.is_err() || *heartbeat_stop.borrow() {
                                return;
                            }
                        }
                    }
                }
            });
            let export =
                tokio::time::timeout(RECORD_EXPORT_MAX_DURATION, run_export(self, sender.clone()));
            tokio::pin!(export);
            let result = tokio::select! {
                result = &mut export => Some(result),
                _ = &mut lease_lost_receiver => None,
            };
            let _ = stop_heartbeat.send(true);
            let _ = heartbeat.await;
            match result {
                Some(Ok(Ok(download_path))) => {
                    let update = RecordExportUpdate {
                        id: export_id,
                        filename,
                        progress: 100,
                        error_message: None,
                        download_path: Some(download_path),
                    };
                    if sender.send(update).await.is_ok() {
                        keep_file.store(true, Ordering::Release);
                    }
                }
                Some(Ok(Err(failure))) => {
                    let _ = sender
                        .send(RecordExportUpdate {
                            id: export_id,
                            filename,
                            progress: failure.progress,
                            error_message: Some(failure.user_message.to_string()),
                            download_path: None,
                        })
                        .await;
                }
                Some(Err(_)) => {
                    let _ = sender
                        .send(RecordExportUpdate {
                            id: export_id,
                            filename,
                            progress: 0,
                            error_message: Some(
                                "The export took too long. Please try exporting fewer records."
                                    .to_string(),
                            ),
                            download_path: None,
                        })
                        .await;
                }
                None => {
                    let _ = sender
                        .send(RecordExportUpdate {
                            id: export_id,
                            filename,
                            progress: 0,
                            error_message: Some(
                                "The export was interrupted. Please try again.".to_string(),
                            ),
                            download_path: None,
                        })
                        .await;
                }
            }
        });
        RecordExportSubscription {
            id: export_id,
            filename,
            updates,
            task: Some(task),
            lifecycle: Some(lifecycle),
        }
    }
}

struct ExportFailure {
    progress: u8,
    user_message: &'static str,
}

#[derive(Clone, Copy)]
enum ExportFailureCause {
    Generic,
    FileSize,
}

impl ExportFailure {
    fn generic(progress: u8) -> Self {
        Self {
            progress,
            user_message: "The export failed. Please try again or export fewer records.",
        }
    }
}

async fn run_export(
    handle: RecordExportHandle,
    sender: mpsc::Sender<RecordExportUpdate>,
) -> Result<String, ExportFailure> {
    let state = &handle.state;
    let file_location = FileLocation {
        workspace_id: handle.workspace_id,
        application_universal_identifier: Uuid::parse_str(
            TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER,
        )
        .expect("the standard application identifier is a UUID"),
        folder: FileFolder::RecordExport,
    };
    let resource_path = format!("{}.csv", handle.export_id);
    let application_id = standard_application_id(state, handle.workspace_id)
        .await
        .map_err(|_| ExportFailure::generic(0))?;
    create_pending_export_file(
        state,
        handle.workspace_id,
        application_id,
        handle.export_id,
        &resource_path,
    )
    .await
    .map_err(|_| ExportFailure::generic(0))?;
    let storage = file_storage(state).map_err(|_| ExportFailure::generic(0))?;
    let writer = storage
        .start_write(&file_location, &resource_path, "text/csv")
        .await
        .map_err(|_| ExportFailure::generic(0))?;
    let mut writer = Some(writer);
    let mut byte_size = 0usize;
    let mut processed_count = 0usize;
    let mut progress = 0u8;
    let mut buffer = String::with_capacity(CSV_BUFFER_BYTES);
    let result = async {
        renew_export_lease(state, &handle.active_key, handle.export_id)
            .await
            .map_err(|_| ExportFailureCause::Generic)?;
        let total_count = count_export_records(&handle).await?;
        renew_export_lease(state, &handle.active_key, handle.export_id)
            .await
            .map_err(|_| ExportFailureCause::Generic)?;
        let header = format_record_export_header(&handle.columns);
        append_chunk(
            writer.as_mut().ok_or(ExportFailureCause::Generic)?,
            &mut buffer,
            &mut byte_size,
            &header,
        )
        .await?;
        let mut after: Option<String> = None;
        loop {
            renew_export_lease(state, &handle.active_key, handle.export_id)
                .await
                .map_err(|_| ExportFailureCause::Generic)?;
            assert_permissions_unchanged(state, &handle.auth, &handle.permissions_hash)
                .await
                .map_err(|_| ExportFailureCause::Generic)?;
            let page = find_many(
                &state.core_pool,
                &handle.runner_schema,
                &handle.object_name,
                &FindManyArgs {
                    filter: handle.filter.clone(),
                    order_by: handle.order_by.clone(),
                    first: Some(RECORD_EXPORT_PAGE_SIZE),
                    after: after.clone(),
                    selected_field_names: handle.selected_field_names.clone(),
                    should_bypass_query_max_records: true,
                    ..Default::default()
                },
                false,
                &[],
            )
            .await
            .map_err(|_| ExportFailureCause::Generic)?;
            for record in &page.records {
                let row = format_record_export_row(&handle.columns, record);
                append_chunk(
                    writer.as_mut().ok_or(ExportFailureCause::Generic)?,
                    &mut buffer,
                    &mut byte_size,
                    &row,
                )
                .await?;
                processed_count = processed_count.saturating_add(1);
            }
            assert_permissions_unchanged(state, &handle.auth, &handle.permissions_hash)
                .await
                .map_err(|_| ExportFailureCause::Generic)?;
            if !page.page_info.has_next_page {
                break;
            }
            let end_cursor = page
                .page_info
                .end_cursor
                .ok_or(ExportFailureCause::Generic)?;
            if after.as_deref() == Some(end_cursor.as_str()) {
                return Err(ExportFailureCause::Generic);
            }
            after = Some(end_cursor);
            progress = processed_count
                .saturating_mul(100)
                .checked_div(total_count)
                .unwrap_or_default()
                .min(99) as u8;
            sender
                .send(RecordExportUpdate {
                    id: handle.export_id,
                    filename: handle.filename.clone(),
                    progress,
                    error_message: None,
                    download_path: None,
                })
                .await
                .map_err(|_| ExportFailureCause::Generic)?;
        }
        if !buffer.is_empty() {
            writer
                .as_mut()
                .ok_or(ExportFailureCause::Generic)?
                .write(buffer.as_bytes())
                .await
                .map_err(|_| ExportFailureCause::Generic)?;
            buffer.clear();
        }
        writer
            .take()
            .ok_or(ExportFailureCause::Generic)?
            .finish()
            .await
            .map_err(|_| ExportFailureCause::Generic)?;
        finish_export_file(state, handle.workspace_id, handle.export_id, byte_size)
            .await
            .map_err(|_| ExportFailureCause::Generic)?;
        renew_export_lease(state, &handle.active_key, handle.export_id)
            .await
            .map_err(|_| ExportFailureCause::Generic)?;
        assert_permissions_unchanged(state, &handle.auth, &handle.permissions_hash)
            .await
            .map_err(|_| ExportFailureCause::Generic)?;
        create_download_path(&handle)
            .await
            .map_err(|_| ExportFailureCause::Generic)
    }
    .await;
    if result.is_err() {
        if let Some(writer) = writer.take() {
            writer.abort().await;
        }
    }
    result.map_err(|failure| match failure {
        ExportFailureCause::Generic => ExportFailure::generic(progress),
        ExportFailureCause::FileSize => ExportFailure {
            progress,
            user_message: "The export file is too large. Please export fewer records.",
        },
    })
}

async fn count_export_records(handle: &RecordExportHandle) -> Result<usize, ExportFailureCause> {
    let result = find_many(
        &handle.state.core_pool,
        &handle.runner_schema,
        &handle.object_name,
        &FindManyArgs {
            filter: handle.filter.clone(),
            first: Some(0),
            selected_field_names: handle.selected_field_names.clone(),
            ..Default::default()
        },
        true,
        &[],
    )
    .await
    .map_err(|_| ExportFailureCause::Generic)?;
    result
        .total_count
        .and_then(|count| usize::try_from(count).ok())
        .ok_or(ExportFailureCause::Generic)
}

async fn append_chunk(
    writer: &mut Writer,
    buffer: &mut String,
    byte_size: &mut usize,
    value: &str,
) -> Result<(), ExportFailureCause> {
    *byte_size = byte_size
        .checked_add(value.len())
        .ok_or(ExportFailureCause::FileSize)?;
    if *byte_size > RECORD_EXPORT_MAX_FILE_BYTES {
        return Err(ExportFailureCause::FileSize);
    }
    buffer.push_str(value);
    if buffer.len() >= CSV_BUFFER_BYTES {
        writer
            .write(buffer.as_bytes())
            .await
            .map_err(|_| ExportFailureCause::Generic)?;
        buffer.clear();
    }
    Ok(())
}

async fn standard_application_id(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<Uuid, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM core.application WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2 AND \"deletedAt\" IS NULL",
    )
    .bind(workspace_id)
    .bind(Uuid::parse_str(TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER).expect("standard application identifier"))
    .fetch_one(&state.core_pool)
    .await
}

async fn create_pending_export_file(
    state: &AppState,
    workspace_id: Uuid,
    application_id: Uuid,
    export_id: Uuid,
    resource_path: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO core.file (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings, \"contentSha256\") VALUES ($1, 0, $2, $3, $4, 'application/octet-stream', 'PENDING', $5, NULL)",
    )
    .bind(export_id)
    .bind(workspace_id)
    .bind(application_id)
    .bind(format!("record-export/{resource_path}"))
    .bind(json!({ "isTemporaryFile": true, "toDelete": false }))
    .execute(&state.core_pool)
    .await?;
    Ok(())
}

async fn finish_export_file(
    state: &AppState,
    workspace_id: Uuid,
    export_id: Uuid,
    byte_size: usize,
) -> Result<(), sqlx::Error> {
    let byte_size =
        i64::try_from(byte_size).map_err(|error| sqlx::Error::Protocol(error.to_string()))?;
    let result = sqlx::query(
        "UPDATE core.file SET status = 'UPLOADED', size = $3, \"mimeType\" = 'text/csv' WHERE id = $1 AND \"workspaceId\" = $2 AND path = $4 AND status = 'PENDING'",
    )
    .bind(export_id)
    .bind(workspace_id)
    .bind(byte_size)
    .bind(format!("record-export/{export_id}.csv"))
    .execute(&state.core_pool)
    .await?;
    if result.rows_affected() != 1 {
        return Err(sqlx::Error::RowNotFound);
    }
    Ok(())
}

async fn create_download_path(
    handle: &RecordExportHandle,
) -> Result<String, crate::auth::error::AuthError> {
    let mut claims = json!({
        "purpose": "record-export",
        "sub": handle.workspace_id,
        "workspaceId": handle.workspace_id,
        "fileId": handle.export_id,
        "requestTokenHash": handle.request_token_hash,
        "permissionsHash": handle.permissions_hash,
        "filename": handle.filename,
    });
    if handle.auth.token_type == TokenType::ApiKey {
        claims["apiKeyId"] = json!(handle.auth.api_key_id);
    } else {
        claims["userWorkspaceId"] = json!(handle.auth.user_workspace_id);
        claims["workspaceMemberId"] = json!(handle.auth.workspace_member_id);
        claims["applicationId"] = Value::Null;
    }
    let token = handle
        .state
        .jwt
        .sign(
            claims,
            TokenType::File,
            RECORD_EXPORT_DOWNLOAD_TOKEN_TTL_SECONDS,
            None,
        )
        .await?;
    Ok(format!(
        "/file/record-export/{}?token={token}",
        handle.export_id
    ))
}

pub async fn permission_snapshot(
    state: &AppState,
    auth: &AuthContext,
) -> Result<Value, GraphQlError> {
    let mut snapshot = user_workspace_permissions_for_auth(state, auth)
        .await
        .map_err(GraphQlError::from)?
        .ok_or_else(|| GraphQlError::forbidden("You do not have permission to export records."))?;
    let Some(workspace_id) = auth.workspace_id else {
        return Err(GraphQlError::forbidden(
            "You do not have permission to export records.",
        ));
    };
    let maps = load_flat_maps(state, workspace_id).await?;
    let permissions = records_permissions_for_auth(state, auth)
        .await
        .map_err(GraphQlError::from)?
        .ok_or_else(|| GraphQlError::forbidden("You do not have permission to export records."))?;
    let mut access_group_ids = std::collections::BTreeMap::new();
    for object in maps.object_metadata_maps.by_universal_identifier.values() {
        if let Some(ids) = permissions.access_group_ids(object.id) {
            let mut ids = ids.to_vec();
            ids.sort_unstable();
            access_group_ids.insert(object.id.to_string(), ids);
        }
    }
    snapshot["recordAccessGroupIds"] = serde_json::to_value(access_group_ids)
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(snapshot)
}

async fn assert_permissions_unchanged(
    state: &AppState,
    auth: &AuthContext,
    expected_hash: &str,
) -> Result<(), GraphQlError> {
    let current = permission_snapshot(state, auth).await?;
    if hash_json(&current)? != expected_hash {
        return Err(GraphQlError::forbidden(
            "Access permissions have changed. Please create a new export.",
        ));
    }
    Ok(())
}

fn has_export_permission(snapshot: &Value) -> bool {
    snapshot
        .get("permissionFlags")
        .and_then(|flags| flags.get("EXPORT_CSV"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

pub async fn validate_export_download(
    state: &AppState,
    auth: &AuthContext,
    token_payload: &Value,
    headers: &HeaderMap,
    export_id: Uuid,
) -> Result<(), GraphQlError> {
    let workspace_id = auth
        .workspace_id
        .ok_or_else(|| GraphQlError::forbidden("Invalid or expired export download link."))?;
    let request_token = request_token(headers, &state.config)
        .ok_or_else(|| GraphQlError::forbidden("Invalid or expired export download link."))?;
    let request_hash = hash_token(&request_token);
    if auth.agent_id.is_some() && auth.token_type != TokenType::ApiKey
        || auth.workspace_id != token_uuid(token_payload, "workspaceId")
        || token_payload.get("fileId").and_then(Value::as_str)
            != Some(export_id.to_string().as_str())
        || token_payload.get("purpose").and_then(Value::as_str) != Some("record-export")
        || token_payload
            .get("requestTokenHash")
            .and_then(Value::as_str)
            != Some(request_hash.as_str())
    {
        return Err(GraphQlError::forbidden(
            "This export belongs to another session. Please create a new export.",
        ));
    }
    if auth.token_type == TokenType::ApiKey {
        if token_uuid(token_payload, "apiKeyId") != auth.api_key_id {
            return Err(GraphQlError::forbidden(
                "This export belongs to another session. Please create a new export.",
            ));
        }
    } else if token_uuid(token_payload, "userWorkspaceId") != auth.user_workspace_id
        || token_uuid(token_payload, "workspaceMemberId") != auth.workspace_member_id
        || token_uuid(token_payload, "applicationId").is_some()
    {
        return Err(GraphQlError::forbidden(
            "This export belongs to another session. Please create a new export.",
        ));
    }
    let expected_hash = token_payload
        .get("permissionsHash")
        .and_then(Value::as_str)
        .ok_or_else(|| GraphQlError::forbidden("Invalid or expired export download link."))?;
    let snapshot = permission_snapshot(state, auth).await?;
    if hash_json(&snapshot)? != expected_hash {
        return Err(GraphQlError::forbidden(
            "Access permissions have changed. Please create a new export.",
        ));
    }
    if !has_export_permission(&snapshot) {
        return Err(GraphQlError::forbidden(
            "You do not have permission to export records.",
        ));
    }
    if workspace_id != auth.workspace_id.unwrap_or_default() {
        return Err(GraphQlError::forbidden(
            "Invalid or expired export download link.",
        ));
    }
    Ok(())
}

pub fn request_token(headers: &HeaderMap, config: &nudge_core::Config) -> Option<String> {
    headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| crate::auth::session::extract_session_token(headers, config))
}

pub fn hash_token(token: &str) -> String {
    let digest = Sha256::digest(token.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hash_json(value: &Value) -> Result<String, GraphQlError> {
    let bytes =
        serde_json::to_vec(value).map_err(|error| GraphQlError::internal(error.to_string()))?;
    Ok(hash_token(
        std::str::from_utf8(&bytes).expect("JSON serialization is UTF-8"),
    ))
}

fn token_uuid(payload: &Value, name: &str) -> Option<Uuid> {
    payload
        .get(name)
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
}

fn assert_export_principal(auth: &AuthContext) -> Result<(), GraphQlError> {
    if auth.agent_id.is_some() && auth.token_type != TokenType::ApiKey {
        return Err(
            GraphQlError::forbidden("This token is only accepted by MCP")
                .with_sub_code("INVALID_AUTH_CONTEXT"),
        );
    }
    if !matches!(
        auth.token_type,
        TokenType::Access | TokenType::Playground | TokenType::ApiKey
    ) {
        return Err(GraphQlError::forbidden("Sign in to export records."));
    }
    Ok(())
}

fn parse_input(value: Option<&Value>) -> Result<ParsedRecordExportInput, GraphQlError> {
    let Some(input) = value.and_then(Value::as_object) else {
        return Err(GraphQlError::user_input("input must be an object"));
    };
    let object_metadata_id = input
        .get("objectMetadataId")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
        .ok_or_else(|| GraphQlError::user_input("objectMetadataId must be a UUID"))?;
    let field_values = input
        .get("fieldMetadataIds")
        .and_then(Value::as_array)
        .ok_or_else(|| GraphQlError::user_input("fieldMetadataIds must be an array"))?;
    if field_values.len() > 500 {
        return Err(GraphQlError::user_input(
            "fieldMetadataIds must contain no more than 500 elements",
        ));
    }
    let mut field_metadata_ids = Vec::with_capacity(field_values.len());
    let mut unique = HashSet::with_capacity(field_values.len());
    for value in field_values {
        let id = value
            .as_str()
            .and_then(|value| Uuid::parse_str(value).ok())
            .ok_or_else(|| GraphQlError::user_input("fieldMetadataIds must contain UUIDs"))?;
        if !unique.insert(id) {
            return Err(GraphQlError::user_input(
                "fieldMetadataIds must not contain duplicate values",
            ));
        }
        field_metadata_ids.push(id);
    }
    let filter = match input.get("filter") {
        Some(Value::Null) | None => None,
        Some(Value::Object(value)) => Some(Value::Object(value.clone())),
        Some(_) => return Err(GraphQlError::user_input("filter must be an object")),
    };
    let order_by = match input.get("orderBy") {
        Some(Value::Null) | None => None,
        Some(Value::Array(values)) if values.len() <= 50 => Some(Value::Array(values.clone())),
        Some(Value::Array(_)) => {
            return Err(GraphQlError::user_input(
                "orderBy must contain no more than 50 elements",
            ))
        }
        Some(_) => return Err(GraphQlError::user_input("orderBy must be an array")),
    };
    Ok(ParsedRecordExportInput {
        object_metadata_id,
        field_metadata_ids,
        filter,
        order_by,
    })
}

struct ParsedRecordExportInput {
    object_metadata_id: Uuid,
    field_metadata_ids: Vec<Uuid>,
    filter: Option<Value>,
    order_by: Option<Value>,
}

fn build_export_columns(
    fields: &[FlatFieldMetadata],
    object: &FlatObjectMetadata,
    field_maps: &crate::metadata::flat::FlatEntityMaps<FlatFieldMetadata>,
    object_maps: &crate::metadata::flat::FlatEntityMaps<FlatObjectMetadata>,
) -> Result<Vec<RecordExportColumn>, GraphQlError> {
    let mut columns = vec![RecordExportColumn {
        field_name: "id".to_string(),
        label: "Id".to_string(),
        field_type: FieldMetadataType::Uuid,
        sub_field_name: None,
    }];
    let mut exported_field_ids = HashSet::new();
    let object_fields = object
        .field_ids
        .iter()
        .filter_map(|id| field_maps.find_by_id(id))
        .collect::<Vec<_>>();
    for field in fields {
        if field.name == "id" || !exported_field_ids.insert(field.id) {
            continue;
        }
        if field.field_type == FieldMetadataType::MorphRelation {
            let morph_id = field.morph_id.ok_or_else(morph_target_not_found)?;
            let targets = object_fields
                .iter()
                .filter(|candidate| {
                    candidate.field_type == FieldMetadataType::MorphRelation
                        && candidate.morph_id == Some(morph_id)
                        && !is_morph_relation_head(candidate)
                        && candidate.is_active
                        && !exported_field_ids.contains(&candidate.id)
                })
                .copied()
                .collect::<Vec<_>>();
            for target in targets {
                exported_field_ids.insert(target.id);
                let target_object = target
                    .relation_target_object_metadata_id
                    .and_then(|id| object_maps.find_by_id(&id.to_string()))
                    .ok_or_else(morph_target_not_found)?;
                append_field_columns(
                    &mut columns,
                    target.name.clone(),
                    format!("{} / {}", field.label, target_object.label_singular),
                    target.field_type,
                    relation_type(target),
                    None,
                );
            }
            continue;
        }
        append_field_columns(
            &mut columns,
            field.name.clone(),
            field.label.clone(),
            field.field_type,
            relation_type(field),
            Some(field),
        );
    }
    Ok(columns)
}

fn morph_target_not_found() -> GraphQlError {
    GraphQlError::validation("An export field is no longer available.")
        .with_sub_code("MORPH_TARGET_NOT_FOUND")
}

fn is_morph_relation_head(field: &FlatFieldMetadata) -> bool {
    field.field_type == FieldMetadataType::MorphRelation
        && field.morph_id.map(|id| id.to_string()) == Some(field.universal_identifier.clone())
}

fn relation_type(field: &FlatFieldMetadata) -> Option<RelationType> {
    field
        .settings
        .as_ref()
        .and_then(|settings| settings.get("relationType"))
        .and_then(Value::as_str)
        .and_then(RelationType::parse)
}

fn append_field_columns(
    columns: &mut Vec<RecordExportColumn>,
    field_name: String,
    label: String,
    field_type: FieldMetadataType,
    relation_type: Option<RelationType>,
    field: Option<&FlatFieldMetadata>,
) {
    if matches!(
        field_type,
        FieldMetadataType::Relation | FieldMetadataType::MorphRelation
    ) {
        if relation_type != Some(RelationType::ManyToOne) {
            return;
        }
        columns.push(RecordExportColumn {
            field_name,
            label: format!("{label} Id"),
            field_type: FieldMetadataType::Uuid,
            sub_field_name: None,
        });
        return;
    }
    let Some(_field) = field else {
        columns.push(RecordExportColumn {
            field_name,
            label,
            field_type,
            sub_field_name: None,
        });
        return;
    };
    let Some(sub_fields) = composite_sub_fields(field_type) else {
        columns.push(RecordExportColumn {
            field_name,
            label,
            field_type,
            sub_field_name: None,
        });
        return;
    };
    for (sub_field_name, sub_field_label) in sub_fields {
        columns.push(RecordExportColumn {
            field_name: field_name.clone(),
            label: format!("{label} / {sub_field_label}"),
            field_type,
            sub_field_name: Some(sub_field_name.to_string()),
        });
    }
}

fn composite_sub_fields(
    field_type: FieldMetadataType,
) -> Option<&'static [(&'static str, &'static str)]> {
    Some(match field_type {
        FieldMetadataType::Currency => &[("amountMicros", "Amount"), ("currencyCode", "Currency")],
        FieldMetadataType::Emails => &[
            ("primaryEmail", "Primary Email"),
            ("additionalEmails", "Additional Emails"),
        ],
        FieldMetadataType::Links => &[
            ("primaryLinkLabel", "Link Label"),
            ("primaryLinkUrl", "Link URL"),
            ("secondaryLinks", "Secondary Links"),
        ],
        FieldMetadataType::Phones => &[
            ("primaryPhoneNumber", "Primary Phone Number"),
            ("primaryPhoneCountryCode", "Primary Phone Country Code"),
            ("primaryPhoneCallingCode", "Primary Phone Calling Code"),
            ("additionalPhones", "Additional Phones"),
        ],
        FieldMetadataType::FullName => &[("firstName", "First Name"), ("lastName", "Last Name")],
        FieldMetadataType::Address => &[
            ("addressStreet1", "Address 1"),
            ("addressStreet2", "Address 2"),
            ("addressCity", "City"),
            ("addressState", "State"),
            ("addressCountry", "Country"),
            ("addressPostcode", "Post Code"),
            ("addressLat", "Latitude"),
            ("addressLng", "Longitude"),
        ],
        FieldMetadataType::Actor => &[
            ("source", "Source"),
            ("name", "Name"),
            ("workspaceMemberId", "Workspace Member"),
            ("context", "Context"),
        ],
        FieldMetadataType::RichText => &[
            ("blocknote", "BlockNote"),
            ("markdown", "Markdown"),
            ("tiptap", "TipTap"),
        ],
        _ => return None,
    })
}

fn format_record_export_header(columns: &[RecordExportColumn]) -> String {
    let mut result = String::from("\u{feff}");
    result.push_str(
        &columns
            .iter()
            .map(|column| format_csv_value(&Value::String(sanitize_csv_string(&column.label))))
            .collect::<Vec<_>>()
            .join(","),
    );
    result.push('\n');
    result
}

fn format_record_export_row(columns: &[RecordExportColumn], record: &Value) -> String {
    let cells = columns
        .iter()
        .map(|column| {
            let mut value = record
                .get(&column.field_name)
                .cloned()
                .unwrap_or(Value::Null);
            if let Some(sub_field_name) = column.sub_field_name.as_deref() {
                value = value
                    .as_object()
                    .and_then(|value| value.get(sub_field_name))
                    .cloned()
                    .unwrap_or(Value::Null);
                if column.field_type == FieldMetadataType::Currency
                    && sub_field_name == "amountMicros"
                {
                    value = currency_amount(value);
                }
            }
            if column.field_type == FieldMetadataType::Date {
                if let Some(date) = value.as_str() {
                    value = Value::String(date.split('T').next().unwrap_or(date).to_string());
                }
            }
            if column.field_type == FieldMetadataType::RawJson {
                if let Value::String(string) = &value {
                    value = Value::String(serde_json::to_string(string).unwrap_or_default());
                }
            }
            if let Value::String(string) = &value {
                value = Value::String(sanitize_csv_string(string));
            }
            format_csv_value(&value)
        })
        .collect::<Vec<_>>();
    format!("{}\n", cells.join(","))
}

fn currency_amount(value: Value) -> Value {
    let amount = match &value {
        Value::String(value) => value.parse::<f64>().ok(),
        Value::Number(value) => value.as_f64(),
        _ => None,
    };
    amount
        .and_then(|amount| serde_json::Number::from_f64(amount / 1_000_000.0))
        .map(Value::Number)
        .unwrap_or(value)
}

fn sanitize_csv_string(value: &str) -> String {
    if value
        .chars()
        .next()
        .is_some_and(|character| matches!(character, '=' | '+' | '-' | '@' | '\t' | '\r'))
    {
        format!("\u{200d}{value}")
    } else {
        value.to_string()
    }
}

fn format_csv_value(value: &Value) -> String {
    if value.is_null() {
        return String::new();
    }
    let value = match value {
        Value::String(value) => value.clone(),
        _ => serde_json::to_string(value).unwrap_or_default(),
    };
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value
    }
}

async fn renew_export_lease(
    state: &AppState,
    key: &str,
    export_id: Uuid,
) -> Result<(), redis::RedisError> {
    let mut connection = state.redis.get_multiplexed_async_connection().await?;
    let result: i64 = redis::cmd("EVAL")
        .arg(RENEW_EXPORT_LEASE)
        .arg(1)
        .arg(key)
        .arg(export_id.to_string())
        .arg(RECORD_EXPORT_CONNECTION_TTL_MS)
        .query_async(&mut connection)
        .await?;
    if result == 1 {
        Ok(())
    } else {
        Err(redis::RedisError::from((
            redis::ErrorKind::ResponseError,
            "export lease was lost",
        )))
    }
}

async fn release_active_export(state: &AppState, key: &str, export_id: Uuid) {
    let Ok(mut connection) = state.redis.get_multiplexed_async_connection().await else {
        return;
    };
    let _: Result<i64, _> = redis::cmd("EVAL")
        .arg(RELEASE_EXPORT_LEASE)
        .arg(1)
        .arg(key)
        .arg(export_id.to_string())
        .query_async(&mut connection)
        .await;
}

pub(crate) async fn delete_export_file(
    state: &AppState,
    workspace_id: Uuid,
    export_id: Uuid,
    location: &FileLocation,
    resource_path: &str,
) {
    let storage_cleanup = match file_storage(state) {
        Ok(storage) => storage.delete_file(location, resource_path).await,
        Err(error) => Err(error),
    };
    if let Err(error) = storage_cleanup {
        if error != StorageError::FileNotFound {
            return;
        }
    }
    let _ =
        sqlx::query("DELETE FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 AND path = $3")
            .bind(export_id)
            .bind(workspace_id)
            .bind(format!("record-export/{resource_path}"))
            .execute(&state.core_pool)
            .await;
}

fn export_active_key(state: &AppState, workspace_id: Uuid) -> String {
    let prefix = state.config.redis_cache_prefix.trim_matches(':');
    if prefix.is_empty() {
        format!("{{{workspace_id}}}:record-export:active")
    } else {
        format!("{prefix}:{{{workspace_id}}}:record-export:active")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::flat::load_workspace_flat_maps;
    use crate::metadata::flat::FlatEntityMaps;
    use crate::query::runner::create_many;
    use crate::query::runner::create_one;
    use crate::query::runner::test_support::drop_workspace;
    use crate::query::runner::test_support::seeded_workspace;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use crate::query::runner::CreateArgs;
    use crate::query::runner::RunnerSchema;
    use serde_json::json;
    use serde_json::Map;
    use std::path::PathBuf;
    use tokio::task::JoinHandle;

    struct HttpExportFixture {
        seeded: crate::query::runner::test_support::SeededWorkspace,
        state: AppState,
        api_token: String,
        role_id: Uuid,
        base_url: String,
        storage_root: PathBuf,
        server: JoinHandle<()>,
    }

    impl Drop for HttpExportFixture {
        fn drop(&mut self) {
            self.server.abort();
        }
    }

    fn column(
        field_name: &str,
        label: &str,
        field_type: FieldMetadataType,
        sub_field_name: Option<&str>,
    ) -> RecordExportColumn {
        RecordExportColumn {
            field_name: field_name.to_string(),
            label: label.to_string(),
            field_type,
            sub_field_name: sub_field_name.map(str::to_string),
        }
    }

    async fn http_export_fixture() -> HttpExportFixture {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("lifecycle tests require the isolated workspace test database");
        let mut seeded = seeded_workspace(&url)
            .await
            .expect("seed a real export test workspace");
        let storage_root = std::env::temp_dir().join(format!("nudge-export-{}", Uuid::new_v4()));
        let mut config = (*seeded.state.config).clone();
        config.redis_url = crate::test_support::test_redis_url()
            .expect("lifecycle tests require the isolated test redis");
        config.storage_local_path = storage_root.clone();
        let state = AppState::connect(&config)
            .await
            .expect("connect lifecycle test state");
        seeded.state = state.clone();
        let (role_id, application_id): (Uuid, Uuid) = sqlx::query_as(
            "SELECT \"defaultRoleId\", \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("workspace role and custom application");
        sqlx::query(
            "UPDATE core.role SET \"canAccessAllTools\" = true, \"canReadAllObjectRecords\" = true WHERE id = $1 AND \"workspaceId\" = $2",
        )
        .bind(role_id)
        .bind(seeded.workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("grant fixture export and record read permissions");
        let api_key_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"apiKey\" (id, name, \"expiresAt\", \"revokedAt\", \"workspaceId\") VALUES ($1, 'Record export fixture', now() + interval '1 hour', NULL, $2)",
        )
        .bind(api_key_id)
        .bind(seeded.workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("create fixture API key");
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" (\"workspaceId\", \"roleId\", \"apiKeyId\", \"universalIdentifier\", \"applicationId\") VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(seeded.workspace_id)
        .bind(role_id)
        .bind(api_key_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("bind API key to fixture role");
        let api_token = state
            .jwt
            .sign(
                json!({"workspaceId":seeded.workspace_id,"sub":seeded.workspace_id}),
                TokenType::ApiKey,
                3600,
                Some(&api_key_id),
            )
            .await
            .expect("sign fixture API key");
        let app = axum::Router::new()
            .nest("/metadata", crate::metadata::api::router())
            .merge(crate::file::router())
            .with_state(state.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind fixture HTTP listener");
        let address = listener.local_addr().expect("fixture listener address");
        let server = tokio::spawn(async move {
            axum::serve(listener, app)
                .await
                .expect("fixture HTTP server");
        });
        HttpExportFixture {
            seeded,
            state,
            api_token,
            role_id,
            base_url: format!("http://{address}"),
            storage_root,
            server,
        }
    }

    async fn fixture_company_metadata(
        fixture: &HttpExportFixture,
    ) -> (FlatObjectMetadata, FlatFieldMetadata, FlatFieldMetadata) {
        let maps = load_workspace_flat_maps(&fixture.state.core_pool, fixture.seeded.workspace_id)
            .await
            .expect("fixture metadata maps");
        let objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let company = object_named(&objects, "company");
        let id_field = field_named(&company, &maps.field_metadata_maps, "id");
        let name_field = field_named(&company, &maps.field_metadata_maps, "name");
        (company, id_field, name_field)
    }

    async fn export_input(fixture: &HttpExportFixture, company_id: Uuid) -> Value {
        let maps = load_workspace_flat_maps(&fixture.state.core_pool, fixture.seeded.workspace_id)
            .await
            .expect("fixture metadata");
        let objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let company = object_named(&objects, "company");
        let id_field = field_named(&company, &maps.field_metadata_maps, "id");
        let name_field = field_named(&company, &maps.field_metadata_maps, "name");
        json!({
            "objectMetadataId": company.id,
            "fieldMetadataIds": [id_field.id, name_field.id],
            "filter": {"id":{"eq":company_id}},
            "orderBy": [{"name":"AscNullsLast"}]
        })
    }

    async fn subscribe_over_http(fixture: &HttpExportFixture, input: Value) -> (String, String) {
        let query = "subscription ExportRecords($input: CreateRecordExportInput!) { exportRecords(input: $input) { id filename progress errorMessage downloadPath } }";
        let response = reqwest::Client::new()
            .post(format!("{}/metadata", fixture.base_url))
            .bearer_auth(&fixture.api_token)
            .header(reqwest::header::ACCEPT, "text/event-stream")
            .json(&json!({"query":query,"variables":{"input":input}}))
            .send()
            .await
            .expect("post real export subscription");
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .to_string();
        let body = response.text().await.expect("read export SSE stream");
        (content_type, body)
    }

    fn export_updates(body: &str) -> Vec<Value> {
        body.split("\n\n")
            .filter_map(|event| {
                event
                    .lines()
                    .find_map(|line| line.strip_prefix("data:"))
                    .map(str::trim)
                    .filter(|data| !data.is_empty())
            })
            .filter_map(|data| serde_json::from_str::<Value>(data).ok())
            .filter_map(|payload| {
                payload
                    .get("data")
                    .and_then(|data| data.get("exportRecords"))
                    .cloned()
            })
            .collect()
    }

    async fn create_fixture_company(fixture: &HttpExportFixture, name: &str) -> Uuid {
        let schema = crate::query::runner::test_support::runner_schema(&fixture.seeded).await;
        create_one(
            &fixture.state.core_pool,
            &schema,
            "company",
            json!({"name":name}).as_object().unwrap().clone(),
            false,
            true,
            None,
        )
        .await
        .expect("create real export fixture company")
    }

    async fn file_row_exists(fixture: &HttpExportFixture, file_id: Uuid) -> bool {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM core.file WHERE id = $1 AND \"workspaceId\" = $2)",
        )
        .bind(file_id)
        .bind(fixture.seeded.workspace_id)
        .fetch_one(&fixture.state.core_pool)
        .await
        .expect("query export file row")
    }

    async fn wait_for_file_row(fixture: &HttpExportFixture, file_id: Uuid, exists: bool) {
        for _ in 0..100 {
            if file_row_exists(fixture, file_id).await == exists {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(file_row_exists(fixture, file_id).await, exists);
    }

    async fn download_response(
        fixture: &HttpExportFixture,
        path: &str,
        authenticate: bool,
    ) -> reqwest::Response {
        let request = reqwest::Client::new().get(format!("{}{path}", fixture.base_url));
        let request = if authenticate {
            request.bearer_auth(&fixture.api_token)
        } else {
            request
        };
        request.send().await.expect("GET export download")
    }

    #[test]
    fn csv_cells_escape_quotes_commas_and_line_breaks() {
        let columns = [column("name", "Name", FieldMetadataType::Text, None)];
        let value = json!({"name": "Acme, \"North\"\nGroup"});
        assert_eq!(
            format_record_export_row(&columns, &value),
            "\"Acme, \"\"North\"\"\nGroup\"\n"
        );
    }

    #[test]
    fn csv_rows_keep_nulls_composites_relations_and_injection_safety() {
        let columns = [
            column("company", "Company Id", FieldMetadataType::Uuid, None),
            column(
                "name",
                "Name / First Name",
                FieldMetadataType::FullName,
                Some("firstName"),
            ),
            column(
                "name",
                "Name / Last Name",
                FieldMetadataType::FullName,
                Some("lastName"),
            ),
            column(
                "emails",
                "Emails / Primary Email",
                FieldMetadataType::Emails,
                Some("primaryEmail"),
            ),
            column(
                "emails",
                "Emails / Additional Emails",
                FieldMetadataType::Emails,
                Some("additionalEmails"),
            ),
            column("empty", "Empty", FieldMetadataType::Text, None),
            column("danger", "Danger", FieldMetadataType::Text, None),
        ];
        let row = json!({
            "company": "8ac1ec6e-771d-4697-bd37-a5d9d2ee5374",
            "name": {"firstName": "Lin", "lastName": null},
            "emails": {"primaryEmail": "lin@example.com", "additionalEmails": ["other@example.com"]},
            "empty": null,
            "danger": "=HYPERLINK(\"https://example.test\")"
        });
        assert_eq!(
            format_record_export_row(&columns, &row),
            "8ac1ec6e-771d-4697-bd37-a5d9d2ee5374,Lin,,lin@example.com,\"[\"\"other@example.com\"\"]\",,\"\u{200d}=HYPERLINK(\"\"https://example.test\"\")\"\n"
        );
    }

    #[test]
    fn csv_header_has_utf8_bom_and_uses_exact_column_labels() {
        let columns = [
            column("id", "Id", FieldMetadataType::Uuid, None),
            column("company", "Company Id", FieldMetadataType::Uuid, None),
        ];
        assert_eq!(
            format_record_export_header(&columns),
            "\u{feff}Id,Company Id\n"
        );
    }

    #[test]
    fn csv_composite_currency_amount_is_converted_from_micros() {
        let columns = [column(
            "amount",
            "Amount / Amount",
            FieldMetadataType::Currency,
            Some("amountMicros"),
        )];
        assert_eq!(
            format_record_export_row(&columns, &json!({"amount":{"amountMicros":"123450000"}})),
            "123.45\n"
        );
    }

    #[test]
    fn input_validation_rejects_oversized_duplicate_and_malformed_fields() {
        let field_id = Uuid::new_v4().to_string();
        let object_id = Uuid::new_v4().to_string();
        assert!(parse_input(Some(
            &json!({"objectMetadataId":object_id,"fieldMetadataIds":[field_id,field_id]})
        ))
        .is_err());
        assert!(parse_input(Some(
            &json!({"objectMetadataId":object_id,"fieldMetadataIds":["not-a-uuid"]})
        ))
        .is_err());
        let fields = (0..501)
            .map(|_| Uuid::new_v4().to_string())
            .collect::<Vec<_>>();
        assert!(parse_input(Some(
            &json!({"objectMetadataId":object_id,"fieldMetadataIds":fields})
        ))
        .is_err());
    }

    #[test]
    fn export_requires_the_export_csv_permission_flag() {
        assert!(!has_export_permission(&json!({
            "permissionFlags": {"EXPORT_CSV": false}
        })));
        assert!(!has_export_permission(&json!({"permissionFlags": {}})));
        assert!(has_export_permission(&json!({
            "permissionFlags": {"EXPORT_CSV": true}
        })));
    }

    #[test]
    fn missing_morph_targets_use_the_upstream_validation_error_shape() {
        let error = morph_target_not_found();
        assert_eq!(
            error.code,
            crate::metadata::api::errors::GRAPHQL_VALIDATION_FAILED
        );
        assert_eq!(error.extensions["subCode"], "MORPH_TARGET_NOT_FOUND");
        assert_eq!(error.message, "An export field is no longer available.");
    }

    #[tokio::test]
    async fn fixture_http_sse_download_is_bound_to_auth_single_use_and_cleans_up() {
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = http_export_fixture().await;
        let name = "Acme, \"Quoted\"\nNorth";
        let company_id = create_fixture_company(&fixture, name).await;
        let input = export_input(&fixture, company_id).await;
        let (content_type, stream) = subscribe_over_http(&fixture, input).await;
        assert!(content_type.starts_with("text/event-stream"));
        let updates = export_updates(&stream);
        let ready = updates
            .iter()
            .find(|update| update["downloadPath"].is_string())
            .expect("completed export update");
        assert_eq!(ready["filename"], "company.csv");
        assert_eq!(ready["progress"], 100);
        let id = Uuid::parse_str(ready["id"].as_str().expect("export id")).expect("UUID export id");
        let path = ready["downloadPath"].as_str().expect("download path");
        let unauthenticated = download_response(&fixture, path, false).await;
        assert_eq!(unauthenticated.status(), reqwest::StatusCode::FORBIDDEN);
        assert!(file_row_exists(&fixture, id).await);
        let response = download_response(&fixture, path, true).await;
        assert_eq!(response.status(), reqwest::StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get(reqwest::header::CONTENT_DISPOSITION)
                .and_then(|value| value.to_str().ok()),
            Some("attachment; filename=company.csv")
        );
        assert_eq!(
            response
                .headers()
                .get(reqwest::header::CACHE_CONTROL)
                .and_then(|value| value.to_str().ok()),
            Some("private, no-store")
        );
        assert_eq!(
            response
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok()),
            Some("text/csv; charset=utf-8")
        );
        let csv = response.text().await.expect("read generated CSV");
        assert_eq!(
            csv,
            format!("\u{feff}Id,Name\n{company_id},\"Acme, \"\"Quoted\"\"\nNorth\"\n")
        );
        wait_for_file_row(&fixture, id, false).await;
        let repeated = download_response(&fixture, path, true).await;
        assert_eq!(repeated.status(), reqwest::StatusCode::NOT_FOUND);
        crate::query::runner::test_support::drop_workspace(&fixture.seeded).await;
        let _ = tokio::fs::remove_dir_all(&fixture.storage_root).await;
    }

    #[tokio::test]
    async fn fixture_download_rechecks_changed_permissions_and_removes_the_export() {
        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = http_export_fixture().await;
        let company_id = create_fixture_company(&fixture, "Permission race company").await;
        let input = export_input(&fixture, company_id).await;
        let (_, stream) = subscribe_over_http(&fixture, input).await;
        let ready = export_updates(&stream)
            .into_iter()
            .find(|update| update["downloadPath"].is_string())
            .expect("completed export update");
        let id = Uuid::parse_str(ready["id"].as_str().expect("export id")).expect("UUID export id");
        sqlx::query("UPDATE core.role SET \"canAccessAllTools\" = false WHERE id = $1")
            .bind(fixture.role_id)
            .execute(&fixture.state.core_pool)
            .await
            .expect("revoke the export permission");
        fixture
            .state
            .permission_cache
            .invalidate_workspace(fixture.seeded.workspace_id);
        let denied =
            download_response(&fixture, ready["downloadPath"].as_str().unwrap(), true).await;
        assert_eq!(denied.status(), reqwest::StatusCode::FORBIDDEN);
        assert!(denied
            .text()
            .await
            .unwrap()
            .contains("Access permissions have changed"));
        wait_for_file_row(&fixture, id, false).await;
        crate::query::runner::test_support::drop_workspace(&fixture.seeded).await;
        let _ = tokio::fs::remove_dir_all(&fixture.storage_root).await;
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn fixture_cleanup_retains_the_file_row_when_storage_delete_fails() {
        use std::os::unix::fs::symlink;

        let _guard = DB_TEST_LOCK.lock().await;
        let fixture = http_export_fixture().await;
        let company_id = create_fixture_company(&fixture, "Cleanup failure company").await;
        let input = export_input(&fixture, company_id).await;
        let (_, stream) = subscribe_over_http(&fixture, input).await;
        let ready = export_updates(&stream)
            .into_iter()
            .find(|update| update["downloadPath"].is_string())
            .expect("completed export update");
        let id = Uuid::parse_str(ready["id"].as_str().expect("export id")).expect("UUID export id");
        let standard_application =
            Uuid::parse_str(TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
                .expect("standard application UUID");
        let location = FileLocation {
            workspace_id: fixture.seeded.workspace_id,
            application_universal_identifier: standard_application,
            folder: FileFolder::RecordExport,
        };
        let workspace_path = fixture
            .storage_root
            .join(fixture.seeded.workspace_id.to_string())
            .join(standard_application.to_string());
        let export_directory = workspace_path.join("record-export");
        let parked_directory = workspace_path.join("record-export-parked");
        let outside_directory = fixture.storage_root.join("outside-record-export");
        tokio::fs::create_dir_all(&outside_directory)
            .await
            .expect("create outside storage path");
        tokio::fs::rename(&export_directory, &parked_directory)
            .await
            .expect("park export storage directory");
        symlink(&outside_directory, &export_directory).expect("block export storage cleanup");
        delete_export_file(
            &fixture.state,
            fixture.seeded.workspace_id,
            id,
            &location,
            &format!("{id}.csv"),
        )
        .await;
        assert!(file_row_exists(&fixture, id).await);
        tokio::fs::remove_file(&export_directory)
            .await
            .expect("remove blocking symlink");
        tokio::fs::rename(&parked_directory, &export_directory)
            .await
            .expect("restore export storage directory");
        delete_export_file(
            &fixture.state,
            fixture.seeded.workspace_id,
            id,
            &location,
            &format!("{id}.csv"),
        )
        .await;
        wait_for_file_row(&fixture, id, false).await;
        crate::query::runner::test_support::drop_workspace(&fixture.seeded).await;
        let _ = tokio::fs::remove_dir_all(&fixture.storage_root).await;
    }

    async fn seeded_data_model() -> Option<(
        crate::query::runner::test_support::SeededWorkspace,
        crate::metadata::flat::FlatWorkspaceMaps,
        Vec<crate::metadata::flat::FlatObjectMetadata>,
        RunnerSchema,
    )> {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return None;
        };
        let seeded = seeded_workspace(&url).await?;
        let maps = load_workspace_flat_maps(&seeded.state.core_pool, seeded.workspace_id)
            .await
            .expect("flat workspace maps");
        let objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let schema = RunnerSchema::build(
            &seeded.workspace_id,
            &objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
        )
        .expect("runner schema");
        Some((seeded, maps, objects, schema))
    }

    fn object_named(
        objects: &[crate::metadata::flat::FlatObjectMetadata],
        name: &str,
    ) -> crate::metadata::flat::FlatObjectMetadata {
        objects
            .iter()
            .find(|object| object.name_singular == name)
            .cloned()
            .expect("standard object metadata")
    }

    fn field_named(
        object: &crate::metadata::flat::FlatObjectMetadata,
        fields: &FlatEntityMaps<FlatFieldMetadata>,
        name: &str,
    ) -> FlatFieldMetadata {
        object
            .field_ids
            .iter()
            .filter_map(|id| fields.find_by_id(id))
            .find(|field| field.name == name)
            .cloned()
            .expect("standard field metadata")
    }

    #[tokio::test]
    async fn query_runner_exports_filters_large_pages_and_enforces_record_permissions() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, maps, objects, schema)) = seeded_data_model().await else {
            return;
        };
        let company = object_named(&objects, "company");
        let id_field = field_named(&company, &maps.field_metadata_maps, "id");
        let name_field = field_named(&company, &maps.field_metadata_maps, "name");
        let columns = build_export_columns(
            &[id_field, name_field.clone()],
            &company,
            &maps.field_metadata_maps,
            &maps.object_metadata_maps,
        )
        .expect("CSV columns");
        let records = (0..2205)
            .map(|index| {
                let mut record = Map::new();
                let name = if index == 0 {
                    "North, \"Quoted\"\nGroup".to_string()
                } else {
                    format!("Export company {index:04}")
                };
                record.insert("name".to_string(), Value::String(name));
                record
            })
            .collect::<Vec<_>>();
        let mut all_ids = Vec::with_capacity(records.len());
        for batch in records.chunks(200) {
            all_ids.extend(
                create_many(
                    &seeded.state.core_pool,
                    &schema,
                    "company",
                    &CreateArgs {
                        records: batch.to_vec(),
                        backfill_position_undefined: true,
                        ..Default::default()
                    },
                )
                .await
                .expect("create export fixture batch"),
            );
        }
        let ids_filter = json!({"id":{"in":[all_ids[0],all_ids[1]]}});
        let count = find_many(
            &seeded.state.core_pool,
            &schema,
            "company",
            &FindManyArgs {
                filter: Some(ids_filter.clone()),
                first: Some(0),
                selected_field_names: vec!["id".to_string(), "name".to_string()],
                ..Default::default()
            },
            true,
            &[],
        )
        .await
        .expect("count filtered exports");
        assert_eq!(count.total_count, Some(2));
        let page = find_many(
            &seeded.state.core_pool,
            &schema,
            "company",
            &FindManyArgs {
                order_by: Some(json!([{"id":"AscNullsLast"}])),
                first: Some(RECORD_EXPORT_PAGE_SIZE),
                selected_field_names: vec!["id".to_string(), "name".to_string()],
                should_bypass_query_max_records: true,
                ..Default::default()
            },
            false,
            &[],
        )
        .await
        .expect("large export page");
        assert_eq!(page.records.len(), RECORD_EXPORT_PAGE_SIZE);
        assert!(page.page_info.has_next_page);
        let second_page = find_many(
            &seeded.state.core_pool,
            &schema,
            "company",
            &FindManyArgs {
                order_by: Some(json!([{"id":"AscNullsLast"}])),
                first: Some(RECORD_EXPORT_PAGE_SIZE),
                after: page.page_info.end_cursor.clone(),
                selected_field_names: vec!["id".to_string(), "name".to_string()],
                should_bypass_query_max_records: true,
                ..Default::default()
            },
            false,
            &[],
        )
        .await
        .expect("second large export page");
        assert_eq!(second_page.records.len(), RECORD_EXPORT_PAGE_SIZE);
        assert!(second_page.page_info.has_next_page);
        let third_page = find_many(
            &seeded.state.core_pool,
            &schema,
            "company",
            &FindManyArgs {
                order_by: Some(json!([{"id":"AscNullsLast"}])),
                first: Some(RECORD_EXPORT_PAGE_SIZE),
                after: second_page.page_info.end_cursor.clone(),
                selected_field_names: vec!["id".to_string(), "name".to_string()],
                should_bypass_query_max_records: true,
                ..Default::default()
            },
            false,
            &[],
        )
        .await
        .expect("third large export page");
        assert_eq!(third_page.records.len(), 205);
        assert!(!third_page.page_info.has_next_page);
        let csv = page
            .records
            .iter()
            .chain(&second_page.records)
            .chain(&third_page.records)
            .map(|record| format_record_export_row(&columns, record))
            .collect::<String>();
        assert_eq!(
            page.records.len() + second_page.records.len() + third_page.records.len(),
            2205
        );
        assert!(csv.contains("\"North, \"\"Quoted\"\"\nGroup\""));

        let mut denied = crate::permissions::RoleRecordsPermissions::default();
        denied
            .objects
            .insert(company.id.to_string(), Default::default());
        let denied_object = denied.objects.get_mut(&company.id.to_string()).unwrap();
        denied_object.object_metadata_id = company.id.to_string();
        denied_object.can_read_all_records = false;
        denied_object.can_read_some_records = false;
        let denied_schema = RunnerSchema::build_with_permissions(
            &seeded.workspace_id,
            &objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
            denied,
            None,
        )
        .expect("denied runner schema");
        let denied_result = find_many(
            &seeded.state.core_pool,
            &denied_schema,
            "company",
            &FindManyArgs {
                first: Some(1),
                selected_field_names: vec!["id".to_string()],
                ..Default::default()
            },
            false,
            &[],
        )
        .await;
        assert_eq!(denied_result.unwrap_err().code(), "PERMISSION_DENIED");

        let mut unreadable = crate::permissions::RoleRecordsPermissions::default();
        unreadable
            .objects
            .insert(company.id.to_string(), Default::default());
        let unreadable_object = unreadable.objects.get_mut(&company.id.to_string()).unwrap();
        unreadable_object.object_metadata_id = company.id.to_string();
        unreadable_object.can_read_all_records = true;
        unreadable_object.can_read_some_records = true;
        unreadable_object
            .unreadable_fields
            .push(name_field.id.to_string());
        let unreadable_schema = RunnerSchema::build_with_permissions(
            &seeded.workspace_id,
            &objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
            unreadable,
            None,
        )
        .expect("unreadable field runner schema");
        let filtered_unreadable = find_many(
            &seeded.state.core_pool,
            &unreadable_schema,
            "company",
            &FindManyArgs {
                filter: Some(json!({"name":{"eq":"Export company 001"}})),
                first: Some(1),
                selected_field_names: vec!["id".to_string()],
                ..Default::default()
            },
            false,
            &[],
        )
        .await;
        assert_eq!(filtered_unreadable.unwrap_err().code(), "PERMISSION_DENIED");
        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn query_runner_exports_relation_ids_nulls_and_composite_fields() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, maps, objects, schema)) = seeded_data_model().await else {
            return;
        };
        let company = object_named(&objects, "company");
        let person = object_named(&objects, "person");
        let company_id = create_one(
            &seeded.state.core_pool,
            &schema,
            "company",
            json!({"name":"Linked company"})
                .as_object()
                .unwrap()
                .clone(),
            false,
            true,
            None,
        )
        .await
        .expect("create linked company");
        let mut person_record = Map::new();
        person_record.insert(
            "name".to_string(),
            json!({"firstName":"Lin, \"A\"","lastName":null}),
        );
        person_record.insert("companyId".to_string(), json!(company_id));
        person_record.insert(
            "emails".to_string(),
            json!({"primaryEmail":"lin@example.com","additionalEmails":["other@example.com"]}),
        );
        let person_id = create_one(
            &seeded.state.core_pool,
            &schema,
            "person",
            person_record,
            false,
            true,
            None,
        )
        .await
        .expect("create linked person");
        let selected = [
            field_named(&person, &maps.field_metadata_maps, "company"),
            field_named(&person, &maps.field_metadata_maps, "name"),
            field_named(&person, &maps.field_metadata_maps, "emails"),
        ];
        let columns = build_export_columns(
            &selected,
            &person,
            &maps.field_metadata_maps,
            &maps.object_metadata_maps,
        )
        .expect("person export columns");
        assert_eq!(columns[0].label, "Id");
        assert_eq!(columns[1].label, "Company Id");
        let result = find_many(
            &seeded.state.core_pool,
            &schema,
            "person",
            &FindManyArgs {
                filter: Some(json!({"id":{"eq":person_id}})),
                first: Some(1),
                selected_field_names: columns
                    .iter()
                    .map(|column| column.field_name.clone())
                    .collect(),
                ..Default::default()
            },
            false,
            &[],
        )
        .await
        .expect("read linked person");
        assert_eq!(result.records.len(), 1);
        assert_eq!(result.records[0]["company"], json!(company_id));
        assert!(
            result.records[0]["name"]["lastName"].is_null()
                || result.records[0]["name"]["lastName"].as_str() == Some("")
        );
        assert_eq!(
            format_record_export_row(&columns, &result.records[0]),
            format!(
                "{person_id},{company_id},\"Lin, \"\"A\"\"\",,lin@example.com,\"[\"\"other@example.com\"\"]\"\n"
            )
        );
        let _ = company;
        drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn live_twenty_read_only_rows_match_export_csv_projection() {
        let Ok(reference_url) = std::env::var("NUDGE_REFERENCE_DATABASE_URL") else {
            return;
        };
        let Ok(reference_token) = std::env::var("NUDGE_REFERENCE_ACCESS_TOKEN") else {
            return;
        };
        let endpoint = std::env::var("NUDGE_REFERENCE_GRAPHQL_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:3001/graphql".to_string());
        let claims = crate::auth::jwt_service::JwtService::decode_payload(&reference_token)
            .expect("reference access token claims");
        let token_type = claims
            .get("type")
            .and_then(Value::as_str)
            .and_then(TokenType::parse)
            .expect("reference token type");
        let workspace_id = token_uuid(&claims, "workspaceId")
            .or_else(|| token_uuid(&claims, "sub"))
            .expect("reference workspace claim");
        let auth = AuthContext {
            token_type,
            user_id: token_uuid(&claims, "userId").or_else(|| {
                (token_type != TokenType::ApiKey)
                    .then(|| token_uuid(&claims, "sub"))
                    .flatten()
            }),
            workspace_id: Some(workspace_id),
            user_workspace_id: token_uuid(&claims, "userWorkspaceId"),
            workspace_member_id: token_uuid(&claims, "workspaceMemberId"),
            application_id: token_uuid(&claims, "applicationId"),
            api_key_id: token_uuid(&claims, "jti"),
            api_key_name: None,
            agent_id: token_uuid(&claims, "agentId"),
            auth_provider: claims
                .get("authProvider")
                .and_then(Value::as_str)
                .map(str::to_string),
            application: None,
            is_impersonating: claims
                .get("isImpersonating")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        };
        let config = crate::query::runner::test_support::test_config(reference_url);
        let state = AppState::connect(&config)
            .await
            .expect("read-only reference state");
        let snapshot = permission_snapshot(&state, &auth)
            .await
            .expect("reference permission snapshot");
        assert!(snapshot["permissionFlags"]["EXPORT_CSV"]
            .as_bool()
            .unwrap_or(false));
        let maps = load_flat_maps(&state, workspace_id)
            .await
            .expect("reference flat maps");
        let objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let company = object_named(&objects, "company");
        let fields = [
            field_named(&company, &maps.field_metadata_maps, "id"),
            field_named(&company, &maps.field_metadata_maps, "name"),
            field_named(&company, &maps.field_metadata_maps, "domainName"),
        ];
        let columns = build_export_columns(
            &fields,
            &company,
            &maps.field_metadata_maps,
            &maps.object_metadata_maps,
        )
        .expect("reference export columns");
        let records_permissions = records_permissions_for_auth(&state, &auth)
            .await
            .expect("reference records permissions")
            .expect("reference role permissions");
        let runner_schema = RunnerSchema::build_with_permissions(
            &workspace_id,
            &objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
            records_permissions,
            auth.workspace_member_id,
        )
        .expect("reference runner schema");
        let reference_query = "query { companies(first: 200, orderBy: [{id: AscNullsLast}]) { edges { node { id name domainName { primaryLinkLabel primaryLinkUrl secondaryLinks } } } } }";
        let response = reqwest::Client::new()
            .post(&endpoint)
            .bearer_auth(&reference_token)
            .json(&json!({"query":reference_query}))
            .send()
            .await
            .expect("read-only Twenty GraphQL request");
        assert!(response.status().is_success());
        let response: Value = response.json().await.expect("Twenty GraphQL JSON");
        assert!(response.get("errors").is_none(), "{response}");
        let reference_records = response["data"]["companies"]["edges"]
            .as_array()
            .expect("Twenty companies connection")
            .iter()
            .filter_map(|edge| edge.get("node").cloned())
            .collect::<Vec<_>>();
        let selected_field_names = columns
            .iter()
            .map(|column| column.field_name.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let local = find_many(
            &state.core_pool,
            &runner_schema,
            "company",
            &FindManyArgs {
                order_by: Some(json!([{"id":"AscNullsLast"}])),
                first: Some(200),
                selected_field_names,
                should_bypass_query_max_records: true,
                ..Default::default()
            },
            false,
            &[],
        )
        .await
        .expect("read-only local query runner export page");
        let reference_by_id = reference_records
            .into_iter()
            .map(|record| {
                (
                    record["id"].as_str().unwrap_or_default().to_string(),
                    record,
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        let local_by_id = local
            .records
            .into_iter()
            .map(|record| {
                (
                    record["id"].as_str().unwrap_or_default().to_string(),
                    record,
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(reference_by_id.len(), local_by_id.len());
        assert_eq!(
            reference_by_id.keys().collect::<Vec<_>>(),
            local_by_id.keys().collect::<Vec<_>>()
        );
        let reference_csv = reference_by_id
            .values()
            .map(|record| upstream_format_record_export_row(&columns, record))
            .collect::<String>();
        let local_csv = local_by_id
            .values()
            .map(|record| format_record_export_row(&columns, record))
            .collect::<String>();
        assert_eq!(reference_csv, local_csv);
        assert_eq!(
            format_record_export_header(&columns),
            upstream_format_record_export_header(&columns)
        );
        println!(
            "read-only Twenty company export comparison matched {} records",
            reference_by_id.len()
        );
    }

    #[tokio::test]
    async fn live_twenty_reference_database_matches_read_only_export_csv_projection() {
        let Ok(reference_url) = std::env::var("NUDGE_REFERENCE_DATABASE_URL") else {
            return;
        };
        let state = AppState::connect(&crate::query::runner::test_support::test_config(
            reference_url,
        ))
        .await
        .expect("read-only Twenty database connection");
        let workspace_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.workspace WHERE subdomain = 'refhq' ORDER BY id LIMIT 1",
        )
        .fetch_one(&state.core_pool)
        .await
        .expect("seeded Twenty reference workspace");
        let maps = load_flat_maps(&state, workspace_id)
            .await
            .expect("Twenty reference metadata");
        let objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let company = object_named(&objects, "company");
        let fields = [
            field_named(&company, &maps.field_metadata_maps, "id"),
            field_named(&company, &maps.field_metadata_maps, "name"),
            field_named(&company, &maps.field_metadata_maps, "domainName"),
        ];
        let columns = build_export_columns(
            &fields,
            &company,
            &maps.field_metadata_maps,
            &maps.object_metadata_maps,
        )
        .expect("Twenty reference export columns");
        let schema = RunnerSchema::build(
            &workspace_id,
            &objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
        )
        .expect("Twenty reference runner schema");
        let model = schema.object("company").expect("company query model");
        let query_columns = model
            .shape
            .columns
            .iter()
            .filter(|column| {
                column.field_name == "id"
                    || column.field_name == "name"
                    || column.composite_parent_field_name.as_deref() == Some("domainName")
            })
            .map(|column| column.column_name.clone())
            .collect::<Vec<_>>();
        let selected_sql = query_columns
            .iter()
            .map(|column| {
                crate::query::repository::quote_identifier(column)
                    .expect("metadata-derived column name")
            })
            .collect::<Vec<_>>()
            .join(", ");
        let table_sql = format!(
            "{}.{}",
            crate::query::repository::quote_identifier(&model.shape.schema_name)
                .expect("metadata-derived schema name"),
            crate::query::repository::quote_identifier(&model.shape.table_name)
                .expect("metadata-derived table name")
        );
        let raw_rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {selected_sql} FROM {table_sql} WHERE \"deletedAt\" IS NULL ORDER BY \"id\" ASC LIMIT 200"
        )))
        .fetch_all(&state.core_pool)
        .await
        .expect("read-only Twenty fixture rows");
        let direct_records = raw_rows
            .iter()
            .map(crate::query::runner::base::row_to_json)
            .collect::<Result<Vec<_>, _>>()
            .expect("decode Twenty fixture rows");
        let direct_records = direct_records
            .into_iter()
            .map(|mut row| {
                let mut record = Map::new();
                if let Some(id) = row.remove("id") {
                    record.insert("id".to_string(), id);
                }
                if let Some(name) = row.remove("name") {
                    record.insert("name".to_string(), name);
                }
                let mut domain = Map::new();
                for property in ["primaryLinkLabel", "primaryLinkUrl", "secondaryLinks"] {
                    let key = crate::metadata::names::compute_composite_column_name(
                        "domainName",
                        property,
                    );
                    if let Some(mut value) = row.remove(&key) {
                        if value.is_null()
                            && model
                                .shape
                                .column(&key)
                                .is_some_and(|column| column.is_array)
                        {
                            value = Value::Array(Vec::new());
                        }
                        domain.insert(property.to_string(), value);
                    }
                }
                record.insert("domainName".to_string(), Value::Object(domain));
                Value::Object(record)
            })
            .collect::<Vec<_>>();
        let local = find_many(
            &state.core_pool,
            &schema,
            "company",
            &FindManyArgs {
                order_by: Some(json!([{"id":"AscNullsLast"}])),
                first: Some(200),
                selected_field_names: columns
                    .iter()
                    .map(|column| column.field_name.clone())
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .collect(),
                should_bypass_query_max_records: true,
                ..Default::default()
            },
            false,
            &[],
        )
        .await
        .expect("read-only Twenty query runner export page");
        let direct_csv = direct_records
            .iter()
            .map(|record| upstream_format_record_export_row(&columns, record))
            .collect::<String>();
        let runner_csv = local
            .records
            .iter()
            .map(|record| format_record_export_row(&columns, record))
            .collect::<String>();
        assert_eq!(direct_csv, runner_csv);
        assert_eq!(direct_records.len(), local.records.len());
        println!(
            "read-only Twenty 2.61.0 database export comparison matched {} records",
            local.records.len()
        );
    }

    fn upstream_format_record_export_header(columns: &[RecordExportColumn]) -> String {
        format!(
            "\u{feff}{}\n",
            columns
                .iter()
                .map(
                    |column| reference_csv_value(&Value::String(sanitize_csv_string(
                        &column.label
                    )))
                )
                .collect::<Vec<_>>()
                .join(",")
        )
    }

    fn upstream_format_record_export_row(columns: &[RecordExportColumn], record: &Value) -> String {
        let cells = columns
            .iter()
            .map(|column| {
                let mut value = record
                    .get(&column.field_name)
                    .cloned()
                    .unwrap_or(Value::Null);
                if let Some(sub_field_name) = column.sub_field_name.as_deref() {
                    value = value
                        .as_object()
                        .and_then(|value| value.get(sub_field_name))
                        .cloned()
                        .unwrap_or(Value::Null);
                    if column.field_type == FieldMetadataType::Currency
                        && sub_field_name == "amountMicros"
                    {
                        let amount = match &value {
                            Value::String(value) => value.parse::<f64>().ok(),
                            Value::Number(value) => value.as_f64(),
                            _ => None,
                        };
                        if let Some(amount) = amount {
                            value = json!(amount / 1_000_000.0);
                        }
                    }
                }
                if column.field_type == FieldMetadataType::Date {
                    if let Some(date) = value.as_str() {
                        value = json!(date.split('T').next().unwrap_or(date));
                    }
                }
                if column.field_type == FieldMetadataType::RawJson {
                    if let Value::String(string) = &value {
                        value = json!(serde_json::to_string(string).unwrap_or_default());
                    }
                }
                if let Value::String(string) = &value {
                    value = json!(sanitize_csv_string(string));
                }
                reference_csv_value(&value)
            })
            .collect::<Vec<_>>();
        format!("{}\n", cells.join(","))
    }

    fn reference_csv_value(value: &Value) -> String {
        if value.is_null() {
            return String::new();
        }
        let value = match value {
            Value::String(value) => value.clone(),
            _ => serde_json::to_string(value).unwrap_or_default(),
        };
        if value.contains(',')
            || value.contains('"')
            || value.contains('\n')
            || value.contains('\r')
        {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value
        }
    }
}
