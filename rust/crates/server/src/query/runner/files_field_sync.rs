use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};
use serde_json::{Map, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::metadata::flat::{FieldMetadataType, FlatFieldMetadata};
use crate::query::repository::table_shape::ColumnShape;

use super::base::ObjectModel;
use super::snapshots::read_stored_records;
use super::RunnerError;

#[derive(Clone)]
struct FileRow {
    path: String,
    status: String,
    application_id: Uuid,
    settings: Option<Value>,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(Clone, PartialEq, Eq)]
struct FileItem {
    id: Uuid,
    label: String,
}

pub(crate) fn has_file_field_values(model: &ObjectModel, records: &[Map<String, Value>]) -> bool {
    let names = file_fields(model)
        .into_iter()
        .map(|field| field.name.as_str())
        .collect::<HashSet<_>>();
    records.iter().any(|record| {
        names.iter().any(|name| {
            record
                .get(*name)
                .and_then(Value::as_array)
                .is_some_and(|files| !files.is_empty())
        })
    })
}

pub(crate) fn has_file_field_update(model: &ObjectModel, record: &Map<String, Value>) -> bool {
    file_fields(model)
        .iter()
        .any(|field| record.contains_key(&field.name))
}

pub(crate) fn file_field_snapshot_columns(model: &ObjectModel) -> Vec<ColumnShape> {
    model
        .shape
        .columns
        .iter()
        .filter(|column| {
            column.field_name == "id" || column.field_metadata_type == FieldMetadataType::Files
        })
        .cloned()
        .collect()
}

pub(crate) async fn sync_file_fields_on_create(
    transaction: &mut PgConnection,
    model: &ObjectModel,
    records: &mut [Map<String, Value>],
) -> Result<(), RunnerError> {
    let fields = file_fields(model);
    let mut claimed = HashMap::<Uuid, (Uuid, String)>::new();

    for record in records {
        for field in &fields {
            let Some(value) = record.get(&field.name) else {
                continue;
            };
            let items = parse_file_items(Some(value))?;
            validate_max_values(field, items.len())?;
            let mut enriched = Vec::with_capacity(items.len());
            for item in items {
                let extension = match claimed.get(&item.id) {
                    Some((field_id, extension)) if *field_id == field.id => extension.clone(),
                    Some(_) => return Err(file_not_uploaded_for_field(item.id)),
                    None => {
                        let row = file_row(transaction, model.object.workspace_id, item.id).await?;
                        validate_file_row(&row, field, item.id, true)?;
                        claim_file(transaction, model.object.workspace_id, field, item.id).await?;
                        let extension = crate::file::validation::extname(&row.path);
                        claimed.insert(item.id, (field.id, extension.clone()));
                        extension
                    }
                };
                enriched.push(file_item_value(&item, &extension));
            }
            record.insert(field.name.clone(), Value::Array(enriched));
        }
    }

    Ok(())
}

pub(crate) async fn sync_file_fields_on_update(
    transaction: &mut PgConnection,
    model: &ObjectModel,
    record_ids: &[Uuid],
    previous_records: &HashMap<Uuid, Value>,
    update_data: &mut Map<String, Value>,
) -> Result<(), RunnerError> {
    let fields = file_fields(model)
        .into_iter()
        .filter(|field| update_data.contains_key(&field.name))
        .collect::<Vec<_>>();
    if fields.is_empty() || record_ids.is_empty() {
        return Ok(());
    }

    let mut claim_fields = HashMap::<Uuid, Uuid>::new();
    let mut detach_fields = HashMap::<Uuid, Uuid>::new();
    let mut keep_ids = HashSet::<Uuid>::new();
    let mut extension_by_id = HashMap::<Uuid, (Uuid, String)>::new();

    for record_id in record_ids {
        let previous = previous_records.get(record_id).ok_or_else(|| {
            RunnerError::new(
                "RECORD_NOT_FOUND",
                "Record was not found for file synchronization",
            )
        })?;
        for field in &fields {
            let old_items = parse_file_items(previous.get(&field.name))?;
            let new_items = parse_file_items(update_data.get(&field.name))?;
            validate_max_values(field, new_items.len())?;
            let old_ids = old_items.iter().map(|item| item.id).collect::<HashSet<_>>();
            let new_ids = new_items.iter().map(|item| item.id).collect::<HashSet<_>>();

            for item in &new_items {
                keep_ids.insert(item.id);
                let should_claim = !old_ids.contains(&item.id);
                match extension_by_id.get(&item.id) {
                    Some((field_id, _)) if *field_id != field.id => {
                        return Err(file_not_uploaded_for_field(item.id));
                    }
                    Some(_) => {}
                    None => {
                        let row = file_row(transaction, model.object.workspace_id, item.id).await?;
                        validate_file_row(&row, field, item.id, should_claim)?;
                        let extension = crate::file::validation::extname(&row.path);
                        extension_by_id.insert(item.id, (field.id, extension));
                    }
                }
                if should_claim {
                    claim_fields.insert(item.id, field.id);
                }
            }

            for item in old_items {
                if !new_ids.contains(&item.id) {
                    let row = file_row(transaction, model.object.workspace_id, item.id).await?;
                    validate_file_row(&row, field, item.id, false)?;
                    detach_fields.insert(item.id, field.id);
                }
            }
        }
    }

    for (file_id, field_id) in claim_fields {
        let field = fields
            .iter()
            .find(|field| field.id == field_id)
            .ok_or_else(|| file_not_uploaded_for_field(file_id))?;
        claim_file(transaction, model.object.workspace_id, field, file_id).await?;
    }

    for (file_id, field_id) in detach_fields {
        if keep_ids.contains(&file_id) {
            continue;
        }
        let field = fields
            .iter()
            .find(|field| field.id == field_id)
            .ok_or_else(|| file_not_uploaded_for_field(file_id))?;
        detach_file(transaction, model.object.workspace_id, field, file_id).await?;
    }

    for field in fields {
        let items = parse_file_items(update_data.get(&field.name))?;
        let enriched = items
            .iter()
            .map(|item| {
                let Some((field_id, extension)) = extension_by_id.get(&item.id) else {
                    return Err(file_not_uploaded_for_field(item.id));
                };
                if *field_id != field.id {
                    return Err(file_not_uploaded_for_field(item.id));
                }
                Ok(file_item_value(item, extension))
            })
            .collect::<Result<Vec<_>, _>>()?;
        update_data.insert(field.name.clone(), Value::Array(enriched));
    }

    Ok(())
}

fn file_fields(model: &ObjectModel) -> Vec<FlatFieldMetadata> {
    model
        .fields_by_name
        .values()
        .filter(|field| field.field_type == FieldMetadataType::Files)
        .cloned()
        .collect()
}

fn validate_max_values(field: &FlatFieldMetadata, count: usize) -> Result<(), RunnerError> {
    let max_values = field
        .settings
        .as_ref()
        .and_then(|settings| settings.get("maxNumberOfValues"))
        .and_then(Value::as_u64)
        .and_then(|value| usize::try_from(value).ok())
        .filter(|value| *value > 0)
        .unwrap_or(10);
    if count > max_values {
        return Err(invalid_file(format!(
            "Max number of files is {max_values}"
        )));
    }
    Ok(())
}

fn parse_file_items(value: Option<&Value>) -> Result<Vec<FileItem>, RunnerError> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let Some(files) = value.as_array() else {
        return Err(invalid_file_value());
    };
    files
        .iter()
        .map(|file| {
            let file_id = file
                .get("fileId")
                .and_then(Value::as_str)
                .and_then(|value| Uuid::parse_str(value).ok())
                .ok_or_else(invalid_file_value)?;
            let label = file
                .get("label")
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(invalid_file_value)?;
            Ok(FileItem { id: file_id, label })
        })
        .collect()
}

async fn file_row(
    transaction: &mut PgConnection,
    workspace_id: Uuid,
    file_id: Uuid,
) -> Result<FileRow, RunnerError> {
    sqlx::query_as::<_, (String, String, Uuid, Option<Value>, Option<DateTime<Utc>>)>(
        "SELECT path, status::text AS status, \"applicationId\", settings, \"deletedAt\" \
         FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 FOR UPDATE",
    )
    .bind(file_id)
    .bind(workspace_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(RunnerError::database)?
    .map(
        |(path, status, application_id, settings, deleted_at)| FileRow {
            path,
            status,
            application_id,
            settings,
            deleted_at,
        },
    )
    .ok_or_else(|| invalid_file(format!("File not found: {file_id}")))
}

fn validate_file_row(
    row: &FileRow,
    field: &FlatFieldMetadata,
    file_id: Uuid,
    expect_temporary: bool,
) -> Result<(), RunnerError> {
    let expected_prefix = format!("files-field/{}/", field.universal_identifier);
    if row.application_id != field.application_id || !row.path.starts_with(&expected_prefix) {
        return Err(file_not_uploaded_for_field(file_id));
    }
    if row.deleted_at.is_some() || row.status != "UPLOADED" {
        return Err(invalid_file(format!(
            "File {file_id} upload has not been completed"
        )));
    }
    let temporary = row
        .settings
        .as_ref()
        .and_then(|settings| settings.get("isTemporaryFile"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if expect_temporary && !temporary {
        return Err(invalid_file(format!(
            "File {file_id} is already associated with a permanent files field"
        )));
    }
    if !expect_temporary && temporary {
        return Err(invalid_file(format!(
            "File {file_id} to update should not be a temporary file"
        )));
    }
    Ok(())
}

async fn claim_file(
    transaction: &mut PgConnection,
    workspace_id: Uuid,
    field: &FlatFieldMetadata,
    file_id: Uuid,
) -> Result<(), RunnerError> {
    let path_prefix = format!("files-field/{}/%", field.universal_identifier);
    let updated = sqlx::query(
        "UPDATE core.file SET settings = '{\"isTemporaryFile\": false, \"toDelete\": false}'::jsonb \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"applicationId\" = $3 \
         AND status = 'UPLOADED'::core.file_status_enum AND \"deletedAt\" IS NULL \
         AND path LIKE $4 AND settings @> '{\"isTemporaryFile\": true}'::jsonb",
    )
    .bind(file_id)
    .bind(workspace_id)
    .bind(field.application_id)
    .bind(path_prefix)
    .execute(&mut *transaction)
    .await
    .map_err(RunnerError::database)?;
    if updated.rows_affected() != 1 {
        return Err(invalid_file(format!(
            "File {file_id} is already associated with a permanent files field"
        )));
    }
    Ok(())
}

async fn detach_file(
    transaction: &mut PgConnection,
    workspace_id: Uuid,
    field: &FlatFieldMetadata,
    file_id: Uuid,
) -> Result<(), RunnerError> {
    let path_prefix = format!("files-field/{}/%", field.universal_identifier);
    let updated = sqlx::query(
        "UPDATE core.file SET \"deletedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"applicationId\" = $3 \
         AND status = 'UPLOADED'::core.file_status_enum AND \"deletedAt\" IS NULL \
         AND path LIKE $4 AND settings @> '{\"isTemporaryFile\": false}'::jsonb",
    )
    .bind(file_id)
    .bind(workspace_id)
    .bind(field.application_id)
    .bind(path_prefix)
    .execute(&mut *transaction)
    .await
    .map_err(RunnerError::database)?;
    if updated.rows_affected() != 1 {
        return Err(invalid_file(format!("File not found: {file_id}")));
    }
    Ok(())
}

fn file_item_value(item: &FileItem, extension: &str) -> Value {
    serde_json::json!({
        "fileId": item.id.to_string(),
        "label": item.label,
        "extension": extension,
    })
}

fn file_not_uploaded_for_field(file_id: Uuid) -> RunnerError {
    RunnerError::new_with_user_friendly(
        "INVALID_INPUT",
        format!("File {file_id} was not uploaded for this field"),
        format!("File {file_id} was not uploaded for this field. Please re-upload the file."),
    )
}

fn invalid_file_value() -> RunnerError {
    invalid_file("FILES field values require fileId and label pairs".to_string())
}

fn invalid_file(message: String) -> RunnerError {
    RunnerError::new_with_user_friendly(
        "INVALID_INPUT",
        message,
        "The file is not valid for this field.",
    )
}

#[cfg(test)]
mod tests {
    use super::parse_file_items;
    use serde_json::json;

    #[test]
    fn files_field_diff_inputs_accept_only_id_and_label_properties() {
        let parsed = parse_file_items(Some(&json!([{"fileId": "00000000-0000-4000-8000-000000000001", "label": "File", "extension": ".pdf"}])))
            .expect("file input");
        assert_eq!(parsed.len(), 1);
        assert!(
            parse_file_items(Some(&json!([{"fileId": "not-a-uuid", "label": "File"}]))).is_err()
        );
    }
}
