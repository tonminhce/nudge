use std::collections::{HashMap, HashSet};

use serde_json::{Map, Value};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::metadata::flat::{FieldMetadataType, FlatFieldMetadata};
use crate::query::repository::table_shape::ColumnShape;

use super::base::ObjectModel;
use super::RunnerError;

#[derive(Clone)]
struct FileRow {
    path: String,
    status: String,
    application_id: Uuid,
    settings: Option<Value>,
}

#[derive(Clone, PartialEq, Eq)]
struct FileItem {
    id: Uuid,
    label: String,
}

pub(crate) fn has_file_field_values(model: &ObjectModel, records: &[Map<String, Value>]) -> bool {
    let fields = file_fields(model);
    let names = fields
        .iter()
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
                        validate_file_row_for_add(&row, field, item.id)?;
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
                        if should_claim {
                            validate_file_row_for_add(&row, field, item.id)?;
                        } else {
                            validate_file_row_for_update(&row, field, item.id)?;
                        }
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

pub(crate) fn has_file_fields(model: &ObjectModel) -> bool {
    !file_fields(model).is_empty()
}

pub(crate) async fn release_file_fields_on_destroy(
    transaction: &mut PgConnection,
    model: &ObjectModel,
    destroyed_records: &HashMap<Uuid, Value>,
) -> Result<(), RunnerError> {
    let fields = file_fields(model);
    let mut file_ids = HashSet::<Uuid>::new();

    for record in destroyed_records.values() {
        for field in &fields {
            for item in parse_file_items(record.get(&field.name))? {
                file_ids.insert(item.id);
            }
        }
    }

    for file_id in file_ids {
        soft_delete_destroyed_file(transaction, model.object.workspace_id, file_id).await?;
    }

    Ok(())
}

async fn soft_delete_destroyed_file(
    transaction: &mut PgConnection,
    workspace_id: Uuid,
    file_id: Uuid,
) -> Result<(), RunnerError> {
    sqlx::query(
        "UPDATE core.file SET \"deletedAt\" = now(), \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL \
         AND path LIKE 'files-field/%'",
    )
    .bind(file_id)
    .bind(workspace_id)
    .execute(&mut *transaction)
    .await
    .map_err(RunnerError::database)?;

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
        return Err(invalid_file(format!("Max number of files is {max_values}")));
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
    sqlx::query_as::<_, (String, String, Uuid, Option<Value>)>(
        "SELECT path, status::text AS status, \"applicationId\", settings \
         FROM core.file WHERE id = $1 AND \"workspaceId\" = $2 AND \"deletedAt\" IS NULL FOR UPDATE",
    )
    .bind(file_id)
    .bind(workspace_id)
    .fetch_optional(&mut *transaction)
    .await
    .map_err(RunnerError::database)?
    .map(
        |(path, status, application_id, settings)| FileRow {
            path,
            status,
            application_id,
            settings,
        },
    )
    .ok_or_else(|| file_not_found(file_id))
}

fn validate_file_row_for_add(
    row: &FileRow,
    field: &FlatFieldMetadata,
    file_id: Uuid,
) -> Result<(), RunnerError> {
    validate_file_field_ownership(row, field, file_id)?;
    let temporary = row
        .settings
        .as_ref()
        .and_then(|settings| settings.get("isTemporaryFile"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if !temporary {
        return Err(RunnerError::new_with_user_friendly(
            "INVALID_INPUT",
            format!("File {file_id} is already associated with a permanent files field"),
            format!("File {file_id} is already associated with a permanent files field. Please re-upload the file."),
        ));
    }
    if row.status == "PENDING" {
        return Err(RunnerError::new_with_user_friendly(
            "INVALID_INPUT",
            format!("File {file_id} upload has not been completed"),
            format!("File {file_id} upload has not been completed. Please retry the upload."),
        ));
    }
    Ok(())
}

fn validate_file_row_for_update(
    row: &FileRow,
    field: &FlatFieldMetadata,
    file_id: Uuid,
) -> Result<(), RunnerError> {
    validate_file_field_ownership(row, field, file_id)?;
    let temporary = row
        .settings
        .as_ref()
        .and_then(|settings| settings.get("isTemporaryFile"))
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if temporary {
        return Err(RunnerError::new_with_user_friendly(
            "INVALID_INPUT",
            format!("File {file_id} to update should not be a temporary file"),
            String::from("An error occurred."),
        ));
    }
    Ok(())
}

fn validate_file_field_ownership(
    row: &FileRow,
    field: &FlatFieldMetadata,
    file_id: Uuid,
) -> Result<(), RunnerError> {
    let expected_prefix = format!("files-field/{}/", field.universal_identifier);
    if row.application_id != field.application_id || !row.path.starts_with(&expected_prefix) {
        return Err(file_not_uploaded_for_field(file_id));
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
        "UPDATE core.file SET settings = '{\"isTemporaryFile\": false, \"toDelete\": false}'::jsonb, \
         \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"applicationId\" = $3 \
         AND status <> 'PENDING'::core.file_status_enum AND \"deletedAt\" IS NULL \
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
        return Err(RunnerError::new_with_user_friendly(
            "INVALID_INPUT",
            format!("Files {file_id} were attached to another record first"),
            format!("File {file_id} is already associated with a permanent files field. Please re-upload the file."),
        ));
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
    sqlx::query(
        "UPDATE core.file SET \"deletedAt\" = now(), \"updatedAt\" = now() \
         WHERE id = $1 AND \"workspaceId\" = $2 AND \"applicationId\" = $3 \
         AND \"deletedAt\" IS NULL AND path LIKE $4",
    )
    .bind(file_id)
    .bind(workspace_id)
    .bind(field.application_id)
    .bind(path_prefix)
    .execute(&mut *transaction)
    .await
    .map_err(RunnerError::database)?;
    Ok(())
}

fn file_not_found(file_id: Uuid) -> RunnerError {
    invalid_file(format!("File not found: {file_id}"))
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
    use super::validate_max_values;
    use crate::metadata::flat::FlatFieldMetadata;
    use serde_json::json;

    fn files_field(max_number_of_values: u64) -> FlatFieldMetadata {
        FlatFieldMetadata {
            name: String::from("avatarFile"),
            field_type: crate::metadata::flat::FieldMetadataType::Files,
            settings: Some(json!({ "maxNumberOfValues": max_number_of_values })),
            ..Default::default()
        }
    }

    #[test]
    fn files_field_diff_inputs_accept_only_id_and_label_properties() {
        let parsed = parse_file_items(Some(&json!([{"fileId": "00000000-0000-4000-8000-000000000001", "label": "File", "extension": ".pdf"}])))
            .expect("file input");
        assert_eq!(parsed.len(), 1);
        assert!(
            parse_file_items(Some(&json!([{"fileId": "not-a-uuid", "label": "File"}]))).is_err()
        );
    }

    #[test]
    fn the_files_sync_limit_rejects_the_value_over_the_field_limit() {
        let field = files_field(1);
        let error = validate_max_values(&field, 2).expect_err("the limit must be enforced");
        assert_eq!(error.code(), "INVALID_INPUT");
        assert_eq!(error.message(), "Max number of files is 1");
        assert!(validate_max_values(&field, 1).is_ok());
    }

    #[test]
    fn the_files_sync_limit_falls_back_to_ten_values_without_settings() {
        let field = FlatFieldMetadata {
            name: String::from("attachments"),
            field_type: crate::metadata::flat::FieldMetadataType::Files,
            ..Default::default()
        };
        assert!(validate_max_values(&field, 10).is_ok());
        let error = validate_max_values(&field, 11).expect_err("the default limit must hold");
        assert_eq!(error.code(), "INVALID_INPUT");
        assert_eq!(error.message(), "Max number of files is 10");
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::query::runner::create_one_with_snapshot;
    use crate::query::runner::run_mutation_one_with_snapshot;
    use crate::query::runner::test_support;
    use crate::query::runner::ActorContext;
    use crate::query::runner::FilteredMutationKind;
    use crate::query::runner::RunnerSchema;
    use crate::state::AppState;
    use serde_json::json;

    const FOREIGN_FIELD_UI: Uuid = Uuid::from_u128(0x11111111_2222_4333_8444_555555555555);

    fn avatar_field(schema: &RunnerSchema) -> FlatFieldMetadata {
        schema
            .object("person")
            .expect("person model")
            .fields_by_name
            .values()
            .find(|field| field.name == "avatarFile")
            .cloned()
            .expect("avatarFile files field")
    }

    async fn seed_file(
        state: &AppState,
        workspace_id: Uuid,
        field: &FlatFieldMetadata,
        path: &str,
        status: &str,
        settings: Value,
    ) -> Uuid {
        let file_id = Uuid::new_v4();
        let mime_type = if status == "PENDING" {
            "application/octet-stream"
        } else {
            "image/png"
        };
        sqlx::query(
            "INSERT INTO core.file \
             (id, size, \"workspaceId\", \"applicationId\", path, \"mimeType\", status, settings) \
             VALUES ($1, 12, $2, $3, $4, $5, $6::core.file_status_enum, $7)",
        )
        .bind(file_id)
        .bind(workspace_id)
        .bind(field.application_id)
        .bind(path)
        .bind(mime_type)
        .bind(status)
        .bind(&settings)
        .execute(&state.core_pool)
        .await
        .expect("seed core.file row");
        file_id
    }

    async fn file_state(state: &AppState, file_id: Uuid) -> (String, Value, bool) {
        sqlx::query_as::<_, (String, Value, bool)>(
            "SELECT status::text, settings, \"deletedAt\" IS NOT NULL \
             FROM core.file WHERE id = $1",
        )
        .bind(file_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("core.file row state")
    }

    async fn file_timestamps(
        state: &AppState,
        file_id: Uuid,
    ) -> (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>) {
        sqlx::query_as::<_, (chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>)>(
            "SELECT \"createdAt\", \"updatedAt\" FROM core.file WHERE id = $1",
        )
        .bind(file_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("core.file row timestamps")
    }

    async fn person_count(seeded: &test_support::SeededWorkspace) -> i64 {
        sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{}\".person",
            seeded.schema_name
        )))
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("person count")
    }

    fn avatar_value(file_id: Uuid, label: &str) -> String {
        format!(r#"{{"fileId": "{file_id}", "label": "{label}"}}"#)
    }

    #[tokio::test]
    async fn attach_claims_a_temporary_file_and_stores_a_leading_dot_extension() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded attach workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let file_id = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/avatar.PNG", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true, "toDelete": true}),
        )
        .await;
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));
        let before = person_count(&seeded).await;

        let created = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada", "lastName": "Lovelace"}}, "avatarFile": [{}]}}"#,
                avatar_value(file_id, "avatar.PNG")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect("create person with avatar file");

        assert_eq!(created["avatarFile"][0]["extension"], json!(".PNG"));
        assert_eq!(
            created["avatarFile"][0]["fileId"],
            json!(file_id.to_string())
        );
        assert_eq!(created["avatarFile"][0]["label"], json!("avatar.PNG"));
        assert_eq!(person_count(&seeded).await, before + 1);

        let (status, settings, deleted) = file_state(&seeded.state, file_id).await;
        assert_eq!(status, "UPLOADED");
        assert_eq!(settings["isTemporaryFile"], json!(false));
        assert_eq!(settings["toDelete"], json!(false));
        assert!(!deleted);

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn detach_soft_deletes_a_removed_file_and_leaves_a_retained_file_claimed() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded detach workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let removed = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/old.png", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true}),
        )
        .await;
        let retained = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/new.pdf", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true}),
        )
        .await;
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));

        let created = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada"}}, "avatarFile": [{}]}}"#,
                avatar_value(removed, "old.png")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect("create person with avatar file");
        let person_id =
            Uuid::parse_str(created["id"].as_str().expect("person id")).expect("person identifier");

        let replaced = run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Update,
            Some(json!({"id": {"eq": person_id.to_string()}})),
            Some(json!({"avatarFile": [
                {"fileId": retained.to_string(), "label": "new.pdf"}
            ]})),
            Some(&actor),
            false,
            Vec::new(),
        )
        .await
        .expect("replace the avatar file");
        let after = replaced.after.as_ref().expect("after");
        assert_eq!(after["avatarFile"].as_array().expect("files").len(), 1);
        assert_eq!(
            after["avatarFile"][0]["fileId"],
            json!(retained.to_string())
        );
        assert_eq!(after["avatarFile"][0]["extension"], json!(".pdf"));

        let (status, settings, deleted) = file_state(&seeded.state, removed).await;
        assert!(deleted, "replaced file must be soft deleted");
        assert_eq!(status, "UPLOADED");
        assert_eq!(settings["isTemporaryFile"], json!(false));
        let (retained_status, retained_settings, retained_deleted) =
            file_state(&seeded.state, retained).await;
        assert!(!retained_deleted, "newly attached file must stay visible");
        assert_eq!(retained_settings["isTemporaryFile"], json!(false));
        assert_eq!(retained_status, "UPLOADED");

        let cleared = run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Update,
            Some(json!({"id": {"eq": person_id.to_string()}})),
            Some(json!({"avatarFile": []})),
            Some(&actor),
            false,
            Vec::new(),
        )
        .await
        .expect("clear the avatar file");
        assert_eq!(
            cleared
                .after
                .as_ref()
                .expect("after")
                .get("avatarFile")
                .and_then(Value::as_array)
                .map(Vec::len),
            Some(0)
        );
        assert!(
            file_state(&seeded.state, retained).await.2,
            "cleared file must be soft deleted"
        );
        assert_eq!(person_count(&seeded).await, 1);

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_second_file_beyond_the_field_limit_is_rejected() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded limit workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let first = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/one.png", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true}),
        )
        .await;
        let second = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/two.png", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true}),
        )
        .await;
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));
        let before = person_count(&seeded).await;

        let error = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada"}}, "avatarFile": [{}, {}]}}"#,
                avatar_value(first, "one.png"),
                avatar_value(second, "two.png")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect_err("field limit must be enforced");

        assert_eq!(error.code(), "INVALID_ARGS_DATA");
        assert_eq!(
            error.message(),
            "Max number of files is 1 for field \"avatarFile\""
        );
        assert_eq!(person_count(&seeded).await, before);
        for file_id in [first, second] {
            let (status, settings, deleted) = file_state(&seeded.state, file_id).await;
            assert_eq!(status, "UPLOADED");
            assert_eq!(settings["isTemporaryFile"], json!(true));
            assert!(!deleted);
        }

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn an_uncompleted_upload_cannot_be_attached_and_creates_no_record() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded pending workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let file_id = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/half.png", field.universal_identifier),
            "PENDING",
            json!({"isTemporaryFile": true}),
        )
        .await;
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));
        let before = person_count(&seeded).await;

        let error = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada"}}, "avatarFile": [{}]}}"#,
                avatar_value(file_id, "half.png")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect_err("pending upload must be rejected");

        assert_eq!(error.code(), "INVALID_INPUT");
        assert!(
            error.message().contains("upload has not been completed"),
            "unexpected message: {}",
            error.message()
        );
        assert_eq!(person_count(&seeded).await, before);
        let (status, settings, deleted) = file_state(&seeded.state, file_id).await;
        assert_eq!(status, "PENDING");
        assert_eq!(settings["isTemporaryFile"], json!(true));
        assert!(!deleted);

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_file_already_claimed_by_another_record_cannot_be_reused() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded reuse workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let file_id = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/shared.png", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": false, "toDelete": false}),
        )
        .await;
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));
        let before = person_count(&seeded).await;

        let error = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada"}}, "avatarFile": [{}]}}"#,
                avatar_value(file_id, "shared.png")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect_err("permanent file must not be reusable");

        assert_eq!(error.code(), "INVALID_INPUT");
        assert!(
            error
                .message()
                .contains("already associated with a permanent files field"),
            "unexpected message: {}",
            error.message()
        );
        assert_eq!(
            error.user_friendly_message(),
            Some(
                format!("File {file_id} is already associated with a permanent files field. Please re-upload the file.")
                    .as_str()
            )
        );
        assert_eq!(person_count(&seeded).await, before);

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_file_uploaded_for_another_field_is_rejected_before_claiming() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded ownership workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let foreign_prefix = format!("files-field/{FOREIGN_FIELD_UI}/");
        let spoofed = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("{foreign_prefix}x.{}.png", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true}),
        )
        .await;
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));
        let before = person_count(&seeded).await;

        let error = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada"}}, "avatarFile": [{}]}}"#,
                avatar_value(spoofed, "x.png")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect_err("foreign field upload must be rejected");

        assert_eq!(error.code(), "INVALID_INPUT");
        assert!(
            error.message().contains("was not uploaded for this field"),
            "unexpected message: {}",
            error.message()
        );
        assert_eq!(person_count(&seeded).await, before);
        assert_eq!(
            file_state(&seeded.state, spoofed).await.1["isTemporaryFile"],
            json!(true),
            "rejected file must stay temporary"
        );

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_soft_deleted_file_is_reported_as_missing() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded missing workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let file_id = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/gone.png", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true}),
        )
        .await;
        sqlx::query("UPDATE core.file SET \"deletedAt\" = now() WHERE id = $1")
            .bind(file_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("soft delete seeded file");
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));
        let before = person_count(&seeded).await;

        let error = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada"}}, "avatarFile": [{}]}}"#,
                avatar_value(file_id, "gone.png")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect_err("soft deleted file must be missing");

        assert_eq!(error.code(), "INVALID_INPUT");
        assert_eq!(
            error.message(),
            format!("File not found: {file_id}"),
            "unexpected message: {}",
            error.message()
        );
        assert_eq!(person_count(&seeded).await, before);

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn destroying_a_record_soft_deletes_every_file_it_carried() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded destroy workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let file_id = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/portrait.png", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true, "expiresAt": "2099-01-01T00:00:00.000Z"}),
        )
        .await;
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));

        let created = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada"}}, "avatarFile": [{}]}}"#,
                avatar_value(file_id, "portrait.png")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect("create person with avatar file");
        let person_id =
            Uuid::parse_str(created["id"].as_str().expect("person id")).expect("person identifier");
        let (claimed_status, claimed_settings, claimed_deleted) =
            file_state(&seeded.state, file_id).await;
        assert_eq!(claimed_settings["isTemporaryFile"], json!(false));
        assert!(!claimed_deleted);

        run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Destroy,
            Some(json!({"id": {"eq": person_id.to_string()}})),
            None,
            Some(&actor),
            true,
            vec![String::from("id")],
        )
        .await
        .expect("destroy the person");

        let (status, settings, deleted) = file_state(&seeded.state, file_id).await;
        assert!(deleted, "destroyed record must release its files");
        assert_eq!(status, claimed_status);
        assert_eq!(settings["isTemporaryFile"], json!(false));
        assert_eq!(person_count(&seeded).await, 0);

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn every_files_field_write_of_a_carried_file_bumps_updated_at() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded timestamp workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let file_id = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/stamp.png", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true}),
        )
        .await;
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));
        let inserted = file_timestamps(&seeded.state, file_id).await;

        let created = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada"}}, "avatarFile": [{}]}}"#,
                avatar_value(file_id, "stamp.png")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect("create person with an avatar file");
        let person_id =
            Uuid::parse_str(created["id"].as_str().expect("person id")).expect("person identifier");
        let claimed = file_timestamps(&seeded.state, file_id).await;
        assert!(
            claimed.1 > inserted.1,
            "attaching a record must refresh the timestamps of the file it carries"
        );

        run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Destroy,
            Some(json!({"id": {"eq": person_id.to_string()}})),
            None,
            Some(&actor),
            false,
            Vec::new(),
        )
        .await
        .expect("destroy the person");
        let released = file_timestamps(&seeded.state, file_id).await;
        assert!(
            released.1 > claimed.1,
            "destroying the record must refresh the timestamps of the file it released"
        );
        assert_eq!(released.0, inserted.0, "createdAt must not move");

        sqlx::query("DELETE FROM core.file WHERE id = $1")
            .bind(file_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("removing the test file row");
        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_hard_deleted_record_has_its_files_field_objects_removed_by_cleanup() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let mut seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded hard delete workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let field = avatar_field(&schema);
        let root = std::env::temp_dir().join(format!("nudge-file-harddelete-{}", Uuid::new_v4()));
        let mut config = (*seeded.state.config).clone();
        config.storage_local_path = root.clone();
        seeded.state.config = std::sync::Arc::new(config);
        let file_id = seed_file(
            &seeded.state,
            seeded.workspace_id,
            &field,
            &format!("files-field/{}/portrait.png", field.universal_identifier),
            "UPLOADED",
            json!({"isTemporaryFile": true, "expiresAt": "2099-01-01T00:00:00.000Z"}),
        )
        .await;
        let application_universal_identifier: Uuid = sqlx::query_scalar(
            "SELECT \"universalIdentifier\" FROM core.application WHERE id = $1",
        )
        .bind(field.application_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("file application universal identifier");
        let object = root
            .join(seeded.workspace_id.to_string())
            .join(application_universal_identifier.to_string())
            .join("files-field")
            .join(&field.universal_identifier)
            .join("portrait.png");
        std::fs::create_dir_all(object.parent().expect("file object parent"))
            .expect("create file object directory");
        std::fs::write(&object, b"image bytes").expect("write the file object");
        let actor = ActorContext::manual(None, Some(String::from("Ada Lovelace")));
        let created = create_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            test_support::record(&format!(
                r#"{{"name": {{"firstName": "Ada"}}, "avatarFile": [{}]}}"#,
                avatar_value(file_id, "portrait.png")
            )),
            false,
            true,
            Some(&actor),
        )
        .await
        .expect("create a person carrying an avatar file");
        let person_id =
            Uuid::parse_str(created["id"].as_str().expect("person id")).expect("person identifier");

        run_mutation_one_with_snapshot(
            &seeded.state.core_pool,
            &schema,
            "person",
            FilteredMutationKind::Destroy,
            Some(json!({"id": {"eq": person_id.to_string()}})),
            None,
            Some(&actor),
            true,
            vec![String::from("id")],
        )
        .await
        .expect("hard delete the person");
        let (_status, _settings, tombstoned) = file_state(&seeded.state, file_id).await;
        assert!(
            tombstoned,
            "hard delete must tombstone the carried file row"
        );
        assert!(
            object.exists(),
            "the storage object must survive until the stale file reaper runs"
        );

        crate::file::upload::cleanup_stale_files(&seeded.state)
            .await
            .expect("reap the tombstoned files-field object");
        let row_count =
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM core.file WHERE id = $1")
                .bind(file_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("count the reaped file row");
        assert_eq!(
            row_count, 0,
            "the reaper must remove the tombstoned file row"
        );
        assert!(
            !object.exists(),
            "the reaper must remove the file object from storage"
        );

        test_support::drop_workspace(&seeded).await;
        let _ = std::fs::remove_dir_all(root);
    }
}
