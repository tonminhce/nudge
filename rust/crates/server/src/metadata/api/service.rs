use chrono::DateTime;
use chrono::SecondsFormat;
use chrono::Utc;
use serde_json::json;
use serde_json::Map;
use serde_json::Number;
use serde_json::Value;
use uuid::Uuid;

use super::errors::GraphQlError;
use super::graphql::FieldSelection;
use super::input::compute_deterministic_uuid;
use super::input::nullify_empty_composite_default_value;
use super::input::optional_bool;
use super::input::optional_string;
use super::input::rating_options;
use super::input::require_string;
use super::input::require_uuid;
use super::input::sanitize_select_options;
use super::input::sanitize_string_fields;
use super::page_layout_position::{configuration_typename, position_node};
use crate::metadata::actions::comparable_properties;
use crate::metadata::actions::MetadataName;
use crate::metadata::actions::UniversalFlatEntity;
use crate::metadata::builders::BuildOptions;
use crate::metadata::builders::FlatEntityOperationsMatrix;
use crate::metadata::builders::InferDeletionFromMissingEntities;
use crate::metadata::builders::OrchestratorFailureReport;
use crate::metadata::cache::to_universal_workspace_maps;
use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::FlatEntityMaps;
use crate::metadata::flat::FlatFieldMetadata;
use crate::metadata::flat::FlatFieldMetadataOption;
use crate::metadata::flat::FlatIndexMetadata;
use crate::metadata::flat::FlatObjectMetadata;
use crate::metadata::flat::FlatWorkspaceMaps;
use crate::metadata::flat::FromToAllMaps;
use crate::metadata::flat::FromToMaps;
use crate::metadata::flat::IndexType;
use crate::metadata::flat::ObjectOpenRecordIn;
use crate::metadata::flat::UniversalFlatFieldMetadata;
use crate::metadata::flat::UniversalFlatFieldMetadataOption;
use crate::metadata::flat::UniversalFlatIndexFieldMetadata;
use crate::metadata::flat::UniversalFlatIndexMetadata;
use crate::metadata::flat::UniversalFlatObjectMetadata;
use crate::metadata::flat::UniversalFlatSearchFieldMetadata;
use crate::metadata::flat::UniversalWorkspaceMaps;
use crate::metadata::ids::generate_deterministic_index_name;
use crate::metadata::ids::generate_object_deterministic_index_name;
use crate::metadata::names::capitalize;
use crate::metadata::names::compute_composite_column_name;
use crate::metadata::names::compute_metadata_name_from_label;
use crate::metadata::names::compute_object_target_table;
use crate::metadata::names::compute_relation_join_column_name;
use crate::metadata::names::is_valid_object_name_format;
use crate::metadata::names::TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER;
use crate::state::AppState;
use crate::workspace_migrations::runner::ddl_field_type;
use crate::workspace_migrations::tsvector::is_searchable_field_type;

pub const FIELD_METADATA_NAMESPACE: &str = "fieldMetadata";
pub const SEARCH_FIELD_METADATA_NAMESPACE: &str = "searchFieldMetadata";
pub const INDEX_NAMESPACE: &str = "index";
pub const MAX_OBJECTS_PER_BATCH_UPDATE: usize = 100;
pub const MAX_CUSTOM_INDEXES_PER_OBJECT: usize = 10;
pub const DEPRECATED_TARGET_TABLE_NAME: &str = "DEPRECATED";
pub const NON_BATCHABLE_UPDATE_PROPERTIES: &[&str] = &[
    "nameSingular",
    "namePlural",
    "labelIdentifierFieldMetadataId",
];
pub const GIN_COMPATIBLE_FIELD_TYPES: &[&str] = &["TS_VECTOR", "ARRAY", "MULTI_SELECT", "RAW_JSON"];

pub struct OperationContext<'a> {
    pub state: &'a AppState,
    pub workspace_id: Uuid,
    pub auth: Option<&'a crate::auth::middleware::AuthContext>,
    pub selection: &'a FieldSelection,
    pub variables: &'a Value,
    pub is_query: bool,
}

#[derive(Debug, Clone)]
pub struct ResolvedApplications {
    pub custom_universal_identifier: String,
    pub standard_universal_identifier: String,
    pub custom_id: Uuid,
}

pub async fn resolve_applications(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<ResolvedApplications, GraphQlError> {
    let custom: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT a.id, a.\"universalIdentifier\" FROM core.\"workspace\" w \
         JOIN core.\"application\" a ON a.id = w.\"workspaceCustomApplicationId\" \
         WHERE w.id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let (custom_id, custom_universal_identifier) = custom
        .map(|(id, universal_identifier)| {
            (
                id,
                universal_identifier
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| id.to_string()),
            )
        })
        .ok_or_else(|| GraphQlError::internal("Could not find workspace custom application"))?;

    let has_standard: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"application\" \
         WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2",
    )
    .bind(workspace_id)
    .bind(
        Uuid::parse_str(TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
            .expect("standard application universal identifier is a uuid"),
    )
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| GraphQlError::internal(error.to_string()))?;

    let standard_universal_identifier = if has_standard.is_some() {
        TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER.to_string()
    } else {
        custom_universal_identifier.clone()
    };

    Ok(ResolvedApplications {
        custom_id,
        custom_universal_identifier,
        standard_universal_identifier,
    })
}

pub async fn load_flat_maps(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<FlatWorkspaceMaps, GraphQlError> {
    state
        .metadata_cache
        .get_or_recompute(&state.core_pool, workspace_id)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))
}

pub async fn load_universal_maps(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<UniversalWorkspaceMaps, GraphQlError> {
    Ok(to_universal_workspace_maps(
        &load_flat_maps(state, workspace_id).await?,
    ))
}

pub fn build_options(
    applications: &ResolvedApplications,
    application_universal_identifier: &str,
    infer_deletion: InferDeletionFromMissingEntities,
) -> BuildOptions {
    BuildOptions {
        is_system_build: false,
        application_universal_identifier: application_universal_identifier.to_string(),
        workspace_custom_application_universal_identifier: applications
            .custom_universal_identifier
            .clone(),
        application_default_role_universal_identifier: None,
        infer_deletion_from_missing_entities: infer_deletion,
    }
}

pub fn infer_deletion_for_deletes(
    matrix: &FlatEntityOperationsMatrix,
) -> InferDeletionFromMissingEntities {
    let mut per_name = std::collections::HashMap::new();

    for (metadata_name, operations) in &matrix.by_metadata_name {
        if !operations.to_delete.is_empty() {
            per_name.insert(*metadata_name, true);
        }
    }

    if per_name.is_empty() {
        InferDeletionFromMissingEntities::All(false)
    } else {
        InferDeletionFromMissingEntities::PerName(per_name)
    }
}

pub fn compute_api_from_to_maps(
    maps: &UniversalWorkspaceMaps,
    matrix: &FlatEntityOperationsMatrix,
) -> FromToAllMaps {
    let mut from_to = FromToAllMaps {
        object_metadata: FromToMaps {
            from: maps.object_metadata_maps.clone(),
            to: maps.object_metadata_maps.clone(),
        },
        field_metadata: FromToMaps {
            from: maps.field_metadata_maps.clone(),
            to: maps.field_metadata_maps.clone(),
        },
        index_metadata: FromToMaps {
            from: maps.index_metadata_maps.clone(),
            to: maps.index_metadata_maps.clone(),
        },
        field_metadata_option: FromToMaps {
            from: maps.field_metadata_option_maps.clone(),
            to: maps.field_metadata_option_maps.clone(),
        },
        search_field_metadata: FromToMaps {
            from: maps.search_field_metadata_maps.clone(),
            to: maps.search_field_metadata_maps.clone(),
        },
    };

    for (metadata_name, operations) in &matrix.by_metadata_name {
        for entity in &operations.to_delete {
            remove_entity_from_bucket(&mut from_to, *metadata_name, entity);
        }

        for entity in operations
            .to_create
            .iter()
            .chain(operations.to_update.iter())
        {
            apply_entity_to_bucket(&mut from_to, *metadata_name, entity);
        }
    }

    from_to
}

fn remove_entity_from_bucket(
    from_to: &mut FromToAllMaps,
    metadata_name: MetadataName,
    entity: &UniversalFlatEntity,
) {
    let identifier = entity.universal_identifier();

    match metadata_name {
        MetadataName::ObjectMetadata => {
            from_to
                .object_metadata
                .to
                .delete_by_universal_identifier(identifier);
        }
        MetadataName::FieldMetadata => {
            from_to
                .field_metadata
                .to
                .delete_by_universal_identifier(identifier);
        }
        MetadataName::Index => {
            from_to
                .index_metadata
                .to
                .delete_by_universal_identifier(identifier);
        }
        MetadataName::FieldMetadataOption => {
            from_to
                .field_metadata_option
                .to
                .delete_by_universal_identifier(identifier);
        }
        MetadataName::SearchFieldMetadata => {
            from_to
                .search_field_metadata
                .to
                .delete_by_universal_identifier(identifier);
        }
        _ => {}
    }
}

fn apply_entity_to_bucket(
    from_to: &mut FromToAllMaps,
    metadata_name: MetadataName,
    entity: &UniversalFlatEntity,
) {
    let Ok(value) = entity.to_value() else {
        return;
    };

    match metadata_name {
        MetadataName::ObjectMetadata => {
            if let Ok(typed) = serde_json::from_value::<UniversalFlatObjectMetadata>(value) {
                from_to
                    .object_metadata
                    .to
                    .add(entity.universal_identifier().to_string(), typed);
            }
        }
        MetadataName::FieldMetadata => {
            if let Ok(typed) = serde_json::from_value::<UniversalFlatFieldMetadata>(value) {
                from_to
                    .field_metadata
                    .to
                    .add(entity.universal_identifier().to_string(), typed);
            }
        }
        MetadataName::Index => {
            if let Ok(typed) = serde_json::from_value::<UniversalFlatIndexMetadata>(value) {
                from_to
                    .index_metadata
                    .to
                    .add(entity.universal_identifier().to_string(), typed);
            }
        }
        MetadataName::FieldMetadataOption => {
            if let Ok(typed) = serde_json::from_value::<UniversalFlatFieldMetadataOption>(value) {
                from_to
                    .field_metadata_option
                    .to
                    .add(entity.universal_identifier().to_string(), typed);
            }
        }
        MetadataName::SearchFieldMetadata => {
            if let Ok(typed) = serde_json::from_value::<
                crate::metadata::flat::UniversalFlatSearchFieldMetadata,
            >(value)
            {
                from_to
                    .search_field_metadata
                    .to
                    .add(entity.universal_identifier().to_string(), typed);
            }
        }
        _ => {}
    }
}

pub fn field_universal_identifier(
    application_universal_identifier: &str,
    object_universal_identifier: &str,
    name: &str,
) -> String {
    compute_deterministic_uuid(
        FIELD_METADATA_NAMESPACE,
        &format!("{object_universal_identifier}:{name}"),
        application_universal_identifier,
    )
}

pub fn search_field_universal_identifier(
    application_universal_identifier: &str,
    field_metadata_universal_identifier: &str,
) -> String {
    compute_deterministic_uuid(
        SEARCH_FIELD_METADATA_NAMESPACE,
        field_metadata_universal_identifier,
        application_universal_identifier,
    )
}

pub fn index_universal_identifier(
    application_universal_identifier: &str,
    object_universal_identifier: &str,
    name: &str,
) -> String {
    compute_deterministic_uuid(
        INDEX_NAMESPACE,
        &format!("{object_universal_identifier}:{name}"),
        application_universal_identifier,
    )
}

pub fn valid_metadata_name_shape(name: &str) -> bool {
    !matches!(
        name,
        "not" | "or" | "and" | "Int" | "Float" | "Boolean" | "String" | "ID"
    ) && !name.contains(['\'', '"', '\\', ';', '.', '=', '*', '/'])
}

pub fn validate_create_object_input(input: &Value) -> Result<(), GraphQlError> {
    let object = input
        .get("object")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            GraphQlError::validation("Field \"object\" of type \"CreateObjectInput!\" is required.")
        })?;

    let name_singular = require_string(object, "nameSingular")?;
    let name_plural = require_string(object, "namePlural")?;
    let label_singular = require_string(object, "labelSingular")?;
    let label_plural = require_string(object, "labelPlural")?;

    for (field, value) in [
        ("nameSingular", &name_singular),
        ("namePlural", &name_plural),
    ] {
        if !valid_metadata_name_shape(value) {
            return Err(GraphQlError::user_input(format!(
                "{field} has failed the name validation check"
            )));
        }
    }

    for (field, value) in [
        ("nameSingular", &name_singular),
        ("namePlural", &name_plural),
        ("labelSingular", &label_singular),
        ("labelPlural", &label_plural),
    ] {
        if value.is_empty() {
            return Err(GraphQlError::user_input(format!(
                "{field} should not be empty"
            )));
        }
    }

    Ok(())
}

pub fn validate_create_field_input(input: &Value) -> Result<(), GraphQlError> {
    let field = input
        .get("field")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            GraphQlError::validation("Field \"field\" of type \"CreateFieldInput!\" is required.")
        })?;

    let name = require_string(field, "name")?;

    if !valid_metadata_name_shape(&name) {
        return Err(GraphQlError::user_input(
            "name has failed the name validation check",
        ));
    }

    if name.is_empty() {
        return Err(GraphQlError::user_input("name should not be empty"));
    }

    let type_raw = require_string(field, "type")?;

    FieldMetadataType::parse(&type_raw).ok_or_else(|| {
        GraphQlError::validation(format!(
            "Field \"type\" must be a valid FieldMetadataType, got {type_raw}"
        ))
    })?;

    Ok(())
}

pub fn normalize_update_object_payload(payload: &Value) -> Value {
    let Some(object) = payload.as_object() else {
        return json!({});
    };

    let mut result = Map::new();

    for key in comparable_properties(MetadataName::ObjectMetadata) {
        if let Some(value) = object.get(*key) {
            result.insert((*key).to_string(), value.clone());
        }
    }

    for key in [
        "labelIdentifierFieldMetadataId",
        "imageIdentifierFieldMetadataId",
    ] {
        if let Some(value) = object.get(key) {
            result.insert(key.to_string(), value.clone());
        }
    }

    Value::Object(result)
}

pub fn normalize_update_field_payload(payload: &Value) -> Value {
    let Some(object) = payload.as_object() else {
        return json!({});
    };

    let mut result = Map::new();

    for key in comparable_properties(MetadataName::FieldMetadata) {
        if let Some(value) = object.get(*key) {
            result.insert((*key).to_string(), value.clone());
        }
    }

    if let Some(value) = object.get("settings").cloned() {
        result.insert("universalSettings".to_string(), value);
    }

    Value::Object(result)
}

pub struct ObjectCreateTranspilation {
    pub entity: UniversalFlatObjectMetadata,
    pub name_field: Option<UniversalFlatFieldMetadata>,
}

pub fn transpile_create_object(
    input: &Value,
    applications: &ResolvedApplications,
) -> Result<ObjectCreateTranspilation, GraphQlError> {
    let object = input
        .get("object")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            GraphQlError::validation("Field \"object\" of type \"CreateObjectInput!\" is required.")
        })?;

    let mut sanitized = object.clone();

    sanitize_string_fields(
        &mut sanitized,
        &[
            "description",
            "icon",
            "labelPlural",
            "labelSingular",
            "namePlural",
            "nameSingular",
            "shortcut",
        ],
    );

    let name_singular = require_string(&sanitized, "nameSingular")?;
    let name_plural = require_string(&sanitized, "namePlural")?;
    let label_singular = require_string(&sanitized, "labelSingular")?;
    let label_plural = require_string(&sanitized, "labelPlural")?;

    let skip_name_field = optional_bool(&sanitized, "skipNameField").unwrap_or(false);
    let universal_identifier = optional_string(&sanitized, "universalIdentifier")?
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let application_universal_identifier = if optional_bool(&sanitized, "isRemote").unwrap_or(false)
    {
        applications.standard_universal_identifier.clone()
    } else {
        applications.custom_universal_identifier.clone()
    };

    let identifier_field_name = if skip_name_field { "id" } else { "name" };
    let label_identifier_field_metadata_universal_identifier = Some(field_universal_identifier(
        &application_universal_identifier,
        &universal_identifier,
        identifier_field_name,
    ));

    let now = Utc::now();

    let name_field = (!skip_name_field).then(|| UniversalFlatFieldMetadata {
        universal_identifier: label_identifier_field_metadata_universal_identifier
            .clone()
            .unwrap_or_default(),
        application_universal_identifier: application_universal_identifier.clone(),
        object_metadata_universal_identifier: universal_identifier.clone(),
        field_type: FieldMetadataType::Text,
        name: "name".to_string(),
        label: "Name".to_string(),
        description: Some("Name".to_string()),
        icon: Some("IconAbc".to_string()),
        is_active: true,
        is_nullable: true,
        is_searchable: true,
        is_audit_logged: true,
        created_at: now,
        updated_at: now,
        ..UniversalFlatFieldMetadata::default()
    });

    let entity = UniversalFlatObjectMetadata {
        universal_identifier,
        application_universal_identifier,
        name_singular,
        name_plural,
        label_singular: capitalize(&label_singular),
        label_plural: capitalize(&label_plural),
        description: optional_string(&sanitized, "description")?,
        icon: optional_string(&sanitized, "icon")?,
        color: optional_string(&sanitized, "color")?,
        shortcut: optional_string(&sanitized, "shortcut")?,
        is_remote: optional_bool(&sanitized, "isRemote").unwrap_or(false),
        is_active: true,
        is_system: false,
        is_searchable: true,
        duplicate_criteria: sanitized.get("duplicateCriteria").cloned(),
        is_audit_logged: true,
        is_ui_editable: true,
        is_ui_creatable: true,
        is_label_synced_with_name: optional_bool(&sanitized, "isLabelSyncedWithName")
            .unwrap_or(false),
        open_record_in: Some(ObjectOpenRecordIn::UserChoice),
        target_table_name: Some(DEPRECATED_TARGET_TABLE_NAME.to_string()),
        created_at: now,
        updated_at: now,
        label_identifier_field_metadata_universal_identifier,
        ..UniversalFlatObjectMetadata::default()
    };

    Ok(ObjectCreateTranspilation { entity, name_field })
}

pub fn sanitize_select_options_with_ids(options: &Value) -> Value {
    let Some(entries) = options.as_array() else {
        return Value::Array(Vec::new());
    };

    let prepared = entries
        .iter()
        .map(|entry| {
            let mut object = entry.as_object().cloned().unwrap_or_default();

            if !object.contains_key("id") {
                object.insert("id".to_string(), json!(Uuid::new_v4().to_string()));
            }

            Value::Object(object)
        })
        .collect::<Vec<Value>>();

    sanitize_select_options(&Value::Array(prepared))
}

pub struct CreateFieldTranspilation {
    pub field: UniversalFlatFieldMetadata,
    pub inverse: Option<UniversalFlatFieldMetadata>,
    pub indexes: Vec<UniversalFlatIndexMetadata>,
    pub options: Vec<UniversalFlatFieldMetadataOption>,
}

pub fn transpile_create_field(
    input: &Value,
    maps: &FlatWorkspaceMaps,
    applications: &ResolvedApplications,
) -> Result<CreateFieldTranspilation, GraphQlError> {
    let raw = input
        .get("field")
        .and_then(Value::as_object)
        .ok_or_else(|| {
            GraphQlError::validation("Field \"field\" of type \"CreateFieldInput!\" is required.")
        })?;

    let mut sanitized = raw.clone();

    sanitize_string_fields(
        &mut sanitized,
        &[
            "description",
            "icon",
            "label",
            "name",
            "objectMetadataId",
            "type",
        ],
    );

    if optional_bool(&sanitized, "isRemoteCreation").unwrap_or(false) {
        return Err(super::errors::field_transpilation_failure(
            "INVALID_FIELD_INPUT",
            "Remote fields aren't supported",
            "create",
            "Multiple validation errors occurred while creating field",
        ));
    }

    let object_metadata_id = require_string(&sanitized, "objectMetadataId")?;
    let object_metadata_id = require_uuid(&object_metadata_id, "objectMetadataId")?;

    let Some(parent_object) = maps.object_metadata_maps.find_by_id(&object_metadata_id) else {
        return Err(super::errors::field_transpilation_failure(
            "OBJECT_METADATA_NOT_FOUND",
            "Provided object metadata id does not exist",
            "create",
            "Multiple validation errors occurred while creating field",
        ));
    };

    let name = require_string(&sanitized, "name")?;
    let label = require_string(&sanitized, "label")?;

    let type_raw = require_string(&sanitized, "type")?;
    let field_type = FieldMetadataType::parse(&type_raw)
        .ok_or_else(|| GraphQlError::validation(format!("Invalid field type: {type_raw}")))?;

    if field_type == FieldMetadataType::TsVector {
        return Err(super::errors::field_transpilation_failure(
            "INVALID_FIELD_INPUT",
            "TS Vector is not supported for field creation",
            "create",
            "Multiple validation errors occurred while creating field",
        ));
    }

    let now = Utc::now();
    let universal_identifier = optional_string(&sanitized, "universalIdentifier")?
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    let options = match sanitized.get("options") {
        Some(value) if !value.is_null() => Some(sanitize_select_options_with_ids(value)),
        _ if field_type == FieldMetadataType::Rating => Some(rating_options()),
        _ => None,
    };

    let default_value = match sanitized.get("defaultValue") {
        Some(value) if !value.is_null() => Some(nullify_empty_composite_default_value(
            field_type.as_str(),
            value,
        )),
        _ => match field_type {
            FieldMetadataType::Actor => Some(json!({
                "source": "'MANUAL'",
                "name": "'System'",
                "workspaceMemberId": Value::Null
            })),
            _ => None,
        },
    };

    let settings = match sanitized.get("settings") {
        Some(value) if !value.is_null() => Some(value.clone()),
        _ => None,
    };

    let mut field = UniversalFlatFieldMetadata {
        universal_identifier,
        application_universal_identifier: applications.custom_universal_identifier.clone(),
        object_metadata_universal_identifier: parent_object.universal_identifier.clone(),
        field_type,
        name: name.clone(),
        label,
        description: optional_string(&sanitized, "description")?,
        icon: optional_string(&sanitized, "icon")?,
        is_active: true,
        is_system: optional_bool(&sanitized, "isSystem").unwrap_or(false),
        is_nullable: optional_bool(&sanitized, "isNullable").unwrap_or(true),
        is_unique: optional_bool(&sanitized, "isUnique").unwrap_or(false),
        is_searchable: optional_bool(&sanitized, "isSearchable").unwrap_or(false),
        is_audit_logged: optional_bool(&sanitized, "isAuditLogged")
            .unwrap_or(field_type != FieldMetadataType::Position),
        is_ui_editable: optional_bool(&sanitized, "isUIEditable")
            .or_else(|| {
                sanitized
                    .get("isUIReadOnly")
                    .and_then(Value::as_bool)
                    .map(|value| !value)
            })
            .unwrap_or(true),
        is_label_synced_with_name: optional_bool(&sanitized, "isLabelSyncedWithName")
            .unwrap_or(false),
        default_value,
        universal_settings: settings,
        options,
        created_at: now,
        updated_at: now,
        ..UniversalFlatFieldMetadata::default()
    };

    let mut inverse: Option<UniversalFlatFieldMetadata> = None;
    let mut indexes: Vec<UniversalFlatIndexMetadata> = Vec::new();

    if field_type == FieldMetadataType::Relation {
        let payload = sanitized
            .get("relationCreationPayload")
            .cloned()
            .filter(Value::is_object)
            .unwrap_or(Value::Null);

        if payload.is_null() {
            return Err(super::errors::field_transpilation_failure(
                "INVALID_FIELD_INPUT",
                "Relation creation payload is required",
                "create",
                "Multiple validation errors occurred while creating field",
            ));
        }

        let payload = payload.as_object().expect("checked object");
        let mut payload = payload.clone();

        sanitize_string_fields(
            &mut payload,
            &[
                "targetFieldIcon",
                "targetFieldLabel",
                "targetObjectMetadataId",
                "type",
            ],
        );

        let payload = &payload;

        let target_object_id = match require_string(payload, "targetObjectMetadataId")
            .and_then(|raw| require_uuid(&raw, "targetObjectMetadataId"))
        {
            Ok(raw) => raw,
            Err(_) => {
                return Err(super::errors::field_transpilation_failure(
                    "FIELD_METADATA_RELATION_MALFORMED",
                    "Relation creation payload is invalid: targetObjectMetadataId must be a UUID",
                    "create",
                    "Multiple validation errors occurred while creating field",
                ));
            }
        };

        let relation_type = match payload.get("type").and_then(Value::as_str) {
            Some(raw) => match crate::metadata::flat::RelationType::parse(raw) {
                Some(parsed) => parsed,
                None => {
                    return Err(super::errors::field_transpilation_failure(
                        "FIELD_METADATA_RELATION_MALFORMED",
                        "Relation creation payload is invalid: type must be a RelationType",
                        "create",
                        "Multiple validation errors occurred while creating field",
                    ));
                }
            },
            None => {
                return Err(super::errors::field_transpilation_failure(
                    "FIELD_METADATA_RELATION_MALFORMED",
                    "Relation creation payload is invalid: type must be a RelationType",
                    "create",
                    "Multiple validation errors occurred while creating field",
                ));
            }
        };

        let target_field_label = match payload.get("targetFieldLabel").and_then(Value::as_str) {
            Some(raw) if !raw.trim().is_empty() => raw.trim().to_string(),
            _ => {
                return Err(super::errors::field_transpilation_failure(
                    "FIELD_METADATA_RELATION_MALFORMED",
                    "Relation creation payload is invalid: targetFieldLabel must be a string",
                    "create",
                    "Multiple validation errors occurred while creating field",
                ));
            }
        };

        let Some(target_object) = maps.object_metadata_maps.find_by_id(&target_object_id) else {
            return Err(super::errors::field_transpilation_failure(
                "FIELD_METADATA_RELATION_MALFORMED",
                "Object metadata relation target not found for relation creation payload",
                "create",
                "Multiple validation errors occurred while creating field",
            ));
        };

        let counterpart_name = match relation_type {
            crate::metadata::flat::RelationType::ManyToOne => &parent_object.name_plural,
            _ => &parent_object.name_singular,
        };

        let target_field_name = if is_valid_object_name_format(counterpart_name) {
            Ok(counterpart_name.clone())
        } else {
            compute_metadata_name_from_label(&target_field_label, true)
        }
        .map_err(|_| {
            super::errors::field_transpilation_failure(
                "INVALID_FIELD_INPUT",
                "Relation target field label is invalid",
                "create",
                "Multiple validation errors occurred while creating field",
            )
        })?;

        let join_column = compute_relation_join_column_name(&name);

        field.universal_settings = Some(match relation_type {
            crate::metadata::flat::RelationType::ManyToOne => json!({
                "relationType": "MANY_TO_ONE",
                "onDelete": "SET_NULL",
                "joinColumnName": join_column
            }),
            _ => json!({ "relationType": relation_type_as_str(relation_type) }),
        });

        let target_field_universal_identifier = Uuid::new_v4().to_string();

        field.relation_target_object_metadata_universal_identifier =
            Some(target_object.universal_identifier.clone());
        field.relation_target_field_metadata_universal_identifier =
            Some(target_field_universal_identifier.clone());

        let target_join_column = compute_relation_join_column_name(&target_field_name);

        let inverse_settings = match relation_type {
            crate::metadata::flat::RelationType::ManyToOne => {
                json!({ "relationType": "ONE_TO_MANY" })
            }
            _ => json!({
                "relationType": "MANY_TO_ONE",
                "onDelete": "SET_NULL",
                "joinColumnName": target_join_column
            }),
        };

        let inverse_field = UniversalFlatFieldMetadata {
            universal_identifier: target_field_universal_identifier.clone(),
            application_universal_identifier: field.application_universal_identifier.clone(),
            object_metadata_universal_identifier: target_object.universal_identifier.clone(),
            field_type: FieldMetadataType::Relation,
            name: target_field_name,
            label: target_field_label,
            description: field.description.clone(),
            icon: Some("IconRelationOneToMany".to_string()),
            is_active: true,
            is_nullable: true,
            is_audit_logged: true,
            is_ui_editable: true,
            default_value: None,
            universal_settings: Some(inverse_settings),
            options: None,
            relation_target_object_metadata_universal_identifier: Some(
                parent_object.universal_identifier.clone(),
            ),
            relation_target_field_metadata_universal_identifier: Some(
                field.universal_identifier.clone(),
            ),
            created_at: now,
            updated_at: now,
            ..UniversalFlatFieldMetadata::default()
        };

        let (indexed_field, indexed_object) =
            if relation_type == crate::metadata::flat::RelationType::ManyToOne {
                (&field, parent_object)
            } else {
                (&inverse_field, target_object)
            };

        indexes.push(build_relation_backing_index(
            &flat_object_universal(indexed_object),
            indexed_field,
        ));

        inverse = Some(inverse_field);
    }

    let options = build_option_rows(&field);

    Ok(CreateFieldTranspilation {
        field,
        inverse,
        indexes,
        options,
    })
}

fn relation_type_as_str(relation_type: crate::metadata::flat::RelationType) -> &'static str {
    match relation_type {
        crate::metadata::flat::RelationType::OneToMany => "ONE_TO_MANY",
        crate::metadata::flat::RelationType::ManyToOne => "MANY_TO_ONE",
        crate::metadata::flat::RelationType::ManyToMany => "MANY_TO_MANY",
    }
}

pub fn build_option_rows(
    field: &UniversalFlatFieldMetadata,
) -> Vec<UniversalFlatFieldMetadataOption> {
    if !field.is_enum_type() {
        return Vec::new();
    }

    field
        .options
        .as_ref()
        .and_then(Value::as_array)
        .map(|options| {
            options
                .iter()
                .filter_map(|option| {
                    let object = option.as_object()?;
                    let id = object.get("id").and_then(Value::as_str)?;
                    let value = object.get("value").and_then(Value::as_str)?;

                    Some(UniversalFlatFieldMetadataOption {
                        universal_identifier: id.to_string(),
                        application_universal_identifier: field
                            .application_universal_identifier
                            .clone(),
                        field_metadata_universal_identifier: field.universal_identifier.clone(),
                        value: value.to_string(),
                        label: object
                            .get("label")
                            .and_then(Value::as_str)
                            .unwrap_or(value)
                            .to_string(),
                        color: object
                            .get("color")
                            .and_then(Value::as_str)
                            .filter(|raw| !raw.is_empty())
                            .or(Some("gray"))
                            .map(str::to_string),
                        description: object
                            .get("description")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        position: object
                            .get("position")
                            .and_then(Value::as_f64)
                            .unwrap_or(0.0),
                        is_active: object
                            .get("isActive")
                            .and_then(Value::as_bool)
                            .unwrap_or(true),
                        overrides: None,
                        created_at: field.created_at,
                        updated_at: field.updated_at,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn build_relation_backing_index(
    object: &UniversalFlatObjectMetadata,
    field: &UniversalFlatFieldMetadata,
) -> UniversalFlatIndexMetadata {
    let now = Utc::now();
    let index_universal_identifier = Uuid::new_v4().to_string();

    let column = compute_relation_join_column_name(&field.name);
    let table_name = compute_object_target_table(
        &object.name_singular,
        &object.application_universal_identifier,
    );

    UniversalFlatIndexMetadata {
        universal_identifier: index_universal_identifier.clone(),
        application_universal_identifier: field.application_universal_identifier.clone(),
        name: generate_deterministic_index_name(&table_name, &[column.as_str()], false, None),
        object_metadata_universal_identifier: object.universal_identifier.clone(),
        is_unique: field.is_unique,
        index_where_clause: None,
        index_type: IndexType::Btree,
        is_system_side_effect: true,
        created_at: now,
        updated_at: now,
        universal_flat_index_field_metadatas: vec![UniversalFlatIndexFieldMetadata {
            order: 0,
            sub_field_name: None,
            created_at: now,
            updated_at: now,
            index_metadata_universal_identifier: index_universal_identifier.clone(),
            field_metadata_universal_identifier: field.universal_identifier.clone(),
        }],
    }
}

pub fn build_unique_backing_index(
    object: &UniversalFlatObjectMetadata,
    field: &UniversalFlatFieldMetadata,
) -> UniversalFlatIndexMetadata {
    let now = Utc::now();
    let index_universal_identifier = Uuid::new_v4().to_string();

    let columns = index_columns_for_field(field);
    let column_refs: Vec<&str> = columns.iter().map(String::as_str).collect();

    let table_name = match &object.target_table_name {
        Some(name) if name != DEPRECATED_TARGET_TABLE_NAME => name.clone(),
        _ => compute_object_target_table(
            &object.name_singular,
            &object.application_universal_identifier,
        ),
    };

    UniversalFlatIndexMetadata {
        universal_identifier: index_universal_identifier.clone(),
        application_universal_identifier: field.application_universal_identifier.clone(),
        name: generate_deterministic_index_name(
            &table_name,
            &column_refs,
            true,
            Some("\"deletedAt\" IS NULL"),
        ),
        object_metadata_universal_identifier: object.universal_identifier.clone(),
        is_unique: true,
        index_where_clause: Some("\"deletedAt\" IS NULL".to_string()),
        index_type: IndexType::Btree,
        is_system_side_effect: true,
        created_at: now,
        updated_at: now,
        universal_flat_index_field_metadatas: vec![UniversalFlatIndexFieldMetadata {
            order: 0,
            sub_field_name: None,
            created_at: now,
            updated_at: now,
            index_metadata_universal_identifier: index_universal_identifier.clone(),
            field_metadata_universal_identifier: field.universal_identifier.clone(),
        }],
    }
}

pub fn build_search_vector_gin_index(
    object: &UniversalFlatObjectMetadata,
    search_vector_field_identifier: &str,
) -> UniversalFlatIndexMetadata {
    let now = Utc::now();
    let name = generate_object_deterministic_index_name(
        &object.name_singular,
        &object.application_universal_identifier,
        &["searchVector"],
        false,
        None,
    );
    let index_universal_identifier = index_universal_identifier(
        &object.application_universal_identifier,
        &object.universal_identifier,
        &name,
    );

    UniversalFlatIndexMetadata {
        universal_identifier: index_universal_identifier.clone(),
        application_universal_identifier: object.application_universal_identifier.clone(),
        name,
        object_metadata_universal_identifier: object.universal_identifier.clone(),
        is_unique: false,
        index_where_clause: None,
        index_type: IndexType::Gin,
        is_system_side_effect: true,
        created_at: now,
        updated_at: now,
        universal_flat_index_field_metadatas: vec![UniversalFlatIndexFieldMetadata {
            order: 0,
            sub_field_name: None,
            created_at: now,
            updated_at: now,
            index_metadata_universal_identifier: index_universal_identifier,
            field_metadata_universal_identifier: search_vector_field_identifier.to_string(),
        }],
    }
}

pub fn index_columns_for_field(field: &UniversalFlatFieldMetadata) -> Vec<String> {
    match field.field_type {
        FieldMetadataType::Relation | FieldMetadataType::MorphRelation => {
            vec![compute_relation_join_column_name(&field.name)]
        }
        FieldMetadataType::MultiSelect => {
            vec![compute_composite_column_name(&field.name, "primary")]
        }
        _ => vec![field.name.clone()],
    }
}

pub fn index_name_for_columns(
    object: &UniversalFlatObjectMetadata,
    application_universal_identifier: &str,
    columns: &[String],
    is_unique: bool,
    where_clause: Option<&str>,
) -> String {
    let table_name = match &object.target_table_name {
        Some(name) if name != DEPRECATED_TARGET_TABLE_NAME => name.clone(),
        _ => compute_object_target_table(&object.name_singular, application_universal_identifier),
    };

    let column_refs: Vec<&str> = columns.iter().map(String::as_str).collect();

    generate_deterministic_index_name(&table_name, &column_refs, is_unique, where_clause)
}

pub fn merged_object_entity(
    existing: &UniversalFlatObjectMetadata,
    updates: &Value,
) -> UniversalFlatObjectMetadata {
    merge_into_existing(
        existing,
        updates,
        |entity| serde_json::to_value(entity).ok(),
        |payload| serde_json::from_value(payload).ok(),
    )
}

pub fn merged_field_entity(
    existing: &UniversalFlatFieldMetadata,
    updates: &Value,
) -> UniversalFlatFieldMetadata {
    merge_into_existing(
        existing,
        updates,
        |entity| serde_json::to_value(entity).ok(),
        |payload| serde_json::from_value(payload).ok(),
    )
}

fn merge_into_existing<E, ToValue, FromValue>(
    existing: &E,
    updates: &Value,
    to_value: ToValue,
    from_value: FromValue,
) -> E
where
    E: Clone,
    ToValue: Fn(&E) -> Option<Value>,
    FromValue: Fn(Value) -> Option<E>,
{
    let fallback = existing.clone();

    let Some(mut payload) = to_value(existing).and_then(|value| value.as_object().cloned()) else {
        return fallback;
    };

    if let Some(update) = updates.as_object() {
        for (key, value) in update {
            payload.insert(key.clone(), value.clone());
        }
    }

    from_value(Value::Object(payload)).unwrap_or(fallback)
}

pub fn translate_object_identifier_fields(
    mut updates: Value,
    existing_object: &FlatObjectMetadata,
    maps: &FlatWorkspaceMaps,
) -> Result<Value, GraphQlError> {
    let Some(object) = updates.as_object_mut() else {
        return Ok(updates);
    };

    if let Some(raw) = object.remove("labelIdentifierFieldMetadataId") {
        if raw.is_null() {
            return Err(
                GraphQlError::user_input("Field label identifier is required")
                    .with_extensions(json!({ "subCode": "INVALID_OBJECT_INPUT" })),
            );
        }

        let identifier = raw.as_str().ok_or_else(|| {
            GraphQlError::validation("labelIdentifierFieldMetadataId must be a string")
        })?;

        let field_id = require_uuid(identifier, "labelIdentifierFieldMetadataId")?;

        let Some(field) = maps.field_metadata_maps.find_by_id(&field_id) else {
            return Err(
                GraphQlError::user_input("Field declared as label identifier not found")
                    .with_extensions(json!({ "subCode": "INVALID_OBJECT_INPUT" })),
            );
        };

        if field.object_metadata_id != existing_object.id {
            return Err(GraphQlError::user_input(
                "Field declared as label identifier does not belong to this object",
            )
            .with_extensions(json!({ "subCode": "INVALID_OBJECT_INPUT" })));
        }

        if !matches!(
            field.field_type,
            FieldMetadataType::Uuid | FieldMetadataType::Text | FieldMetadataType::FullName
        ) {
            return Err(GraphQlError::user_input(
                "Field cannot be used as label identifier due to its type: should be of type UUID, text or full name",
            )
            .with_extensions(json!({ "subCode": "INVALID_OBJECT_INPUT" })));
        }

        object.insert(
            "labelIdentifierFieldMetadataUniversalIdentifier".to_string(),
            Value::String(field.universal_identifier.clone()),
        );
    }

    if object.contains_key("imageIdentifierFieldMetadataId") {
        let raw = object.remove("imageIdentifierFieldMetadataId");

        if let Some(Value::String(identifier)) = raw {
            let field_id = require_uuid(&identifier, "imageIdentifierFieldMetadataId")?;

            let Some(field) = maps.field_metadata_maps.find_by_id(&field_id) else {
                return Err(GraphQlError::user_input(
                    "Field declared as image identifier not found",
                )
                .with_extensions(json!({ "subCode": "INVALID_OBJECT_INPUT" })));
            };

            if field.object_metadata_id != existing_object.id {
                return Err(GraphQlError::user_input(
                    "Field declared as image identifier does not belong to this object",
                )
                .with_extensions(json!({ "subCode": "INVALID_OBJECT_INPUT" })));
            }

            if !matches!(
                field.field_type,
                FieldMetadataType::Files | FieldMetadataType::Links
            ) {
                return Err(GraphQlError::user_input(
                    "Field cannot be used as image identifier due to its type: should be of type Files or Links",
                )
                .with_extensions(json!({ "subCode": "INVALID_OBJECT_INPUT" })));
            }

            object.insert(
                "imageIdentifierFieldMetadataUniversalIdentifier".to_string(),
                Value::String(field.universal_identifier.clone()),
            );
        }
    }

    Ok(Value::Object(object.clone()))
}

pub fn resolve_target_object(
    value: &str,
    maps: &FlatEntityMaps<FlatObjectMetadata>,
) -> Result<FlatObjectMetadata, GraphQlError> {
    if let Ok(id) = Uuid::parse_str(value) {
        if let Some(found) = maps.find_by_id(&id.to_string()) {
            return Ok(found.clone());
        }
    }

    maps.find_by_universal_identifier(value)
        .cloned()
        .ok_or_else(|| GraphQlError::not_found(format!("Object with id {value} not found")))
}

pub fn resolve_target_field(
    value: &str,
    maps: &FlatEntityMaps<FlatFieldMetadata>,
) -> Result<FlatFieldMetadata, GraphQlError> {
    if let Ok(id) = Uuid::parse_str(value) {
        if let Some(found) = maps.find_by_id(&id.to_string()) {
            return Ok(found.clone());
        }
    }

    maps.find_by_universal_identifier(value)
        .cloned()
        .ok_or_else(|| GraphQlError::not_found(format!("Field with id {value} not found")))
}

pub fn flat_object_universal(object: &FlatObjectMetadata) -> UniversalFlatObjectMetadata {
    object.clone().universal()
}

pub fn flat_field_universal(field: &FlatFieldMetadata) -> UniversalFlatFieldMetadata {
    field.clone().universal()
}

pub fn flat_index_universal(index: &FlatIndexMetadata) -> UniversalFlatIndexMetadata {
    UniversalFlatIndexMetadata {
        universal_identifier: index.universal_identifier.clone(),
        application_universal_identifier: String::new(),
        name: index.name.clone(),
        object_metadata_universal_identifier: index.object_metadata_universal_identifier.clone(),
        is_unique: index.is_unique,
        index_where_clause: index.index_where_clause.clone(),
        index_type: index.index_type,
        is_system_side_effect: index.is_system_side_effect,
        created_at: index.created_at,
        updated_at: index.updated_at,
        universal_flat_index_field_metadatas: index.universal_flat_index_field_metadatas.clone(),
    }
}

pub fn flat_option_universal(option: &FlatFieldMetadataOption) -> UniversalFlatFieldMetadataOption {
    option.clone().universal()
}

pub enum OptionOperation {
    Create(UniversalFlatFieldMetadataOption),
    Update(UniversalFlatFieldMetadataOption),
    Delete(UniversalFlatFieldMetadataOption),
}

pub fn option_operations_for_update(
    merged_field: &UniversalFlatFieldMetadata,
    maps: &FlatWorkspaceMaps,
) -> Vec<OptionOperation> {
    if !merged_field.is_enum_type() {
        return Vec::new();
    }

    let existing_rows: Vec<&FlatFieldMetadataOption> = maps
        .field_metadata_option_maps
        .by_universal_identifier
        .values()
        .filter(|option| option.field_metadata_id == maps_field_id(merged_field, maps))
        .collect();

    let target_rows = build_option_rows(merged_field);

    let mut operations = Vec::new();

    for existing in &existing_rows {
        if !target_rows
            .iter()
            .any(|target| target.universal_identifier == existing.universal_identifier)
        {
            operations.push(OptionOperation::Delete(flat_option_universal(existing)));
        }
    }

    for target in &target_rows {
        match existing_rows
            .iter()
            .find(|existing| existing.universal_identifier == target.universal_identifier)
        {
            None => operations.push(OptionOperation::Create(target.clone())),
            Some(existing) => {
                let changed = existing.value != target.value
                    || existing.label != target.label
                    || existing.color != target.color
                    || existing.description != target.description
                    || (existing.position - target.position).abs() > f64::EPSILON
                    || existing.is_active != target.is_active;

                if changed {
                    operations.push(OptionOperation::Update(target.clone()));
                }
            }
        }
    }

    operations
}

fn maps_field_id(field: &UniversalFlatFieldMetadata, maps: &FlatWorkspaceMaps) -> Uuid {
    maps.field_metadata_maps
        .find_by_universal_identifier(&field.universal_identifier)
        .map(|entry| entry.id)
        .unwrap_or_else(Uuid::nil)
}

pub fn format_timestamp(timestamp: chrono::DateTime<Utc>) -> String {
    timestamp.to_rfc3339_opts(SecondsFormat::Millis, true)
}

#[derive(sqlx::FromRow)]
pub struct ViewRow {
    pub id: Uuid,
    pub name: String,
    pub key: Option<String>,
    pub object_metadata_id: Uuid,
    pub position: f64,
    pub view_type: String,
    pub icon: String,
    pub visibility: String,
    pub object_label_singular: Option<String>,
    pub object_label_plural: Option<String>,
    pub created_by_user_workspace_id: Option<Uuid>,
    pub main_group_by_field_metadata_id: Option<Uuid>,
    pub should_hide_empty_groups: bool,
}

pub fn resolve_view_name(
    name: &str,
    label_singular: Option<&str>,
    label_plural: Option<&str>,
) -> String {
    let mut resolved = name.to_string();

    if let Some(label) = label_singular.filter(|label| !label.is_empty()) {
        resolved = resolved.replace("{objectLabelSingular}", &capitalize(label));
    }
    if let Some(label) = label_plural.filter(|label| !label.is_empty()) {
        resolved = resolved.replace("{objectLabelPlural}", &capitalize(label));
    }

    resolved
}

#[derive(sqlx::FromRow)]
pub struct ViewFieldRow {
    pub id: Uuid,
    pub field_metadata_id: Uuid,
    pub view_id: Uuid,
    pub is_visible: bool,
    pub position: f64,
    pub size: i32,
    pub is_active: bool,
    pub is_canonical: bool,
    pub aggregate_operation: Option<String>,
    pub view_field_group_id: Option<Uuid>,
    pub relation_target_field_metadata_id: Option<Uuid>,
    pub universal_identifier: Uuid,
    pub application_id: Uuid,
    pub workspace_id: Uuid,
    pub is_system_side_effect: bool,
    pub overrides: Option<Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
pub struct ViewFilterRow {
    pub id: Uuid,
    pub field_metadata_id: Uuid,
    pub operand: String,
    pub value: Value,
    pub view_filter_group_id: Option<Uuid>,
    pub position: f64,
    pub sub_field_name: Option<String>,
    pub view_id: Uuid,
    pub relation_target_field_metadata_id: Option<Uuid>,
}

#[derive(sqlx::FromRow)]
pub struct ViewSortRow {
    pub id: Uuid,
    pub field_metadata_id: Uuid,
    pub direction: String,
    pub view_id: Uuid,
    pub sub_field_name: Option<String>,
    pub relation_target_field_metadata_id: Option<Uuid>,
    pub position: f64,
}

pub fn view_filter_dto(filter: &ViewFilterRow) -> Value {
    json!({
        "__typename": "ViewFilter",
        "id": filter.id.to_string(),
        "fieldMetadataId": filter.field_metadata_id.to_string(),
        "operand": filter.operand,
        "value": filter.value,
        "viewFilterGroupId": filter.view_filter_group_id.map(|id| id.to_string()),
        "positionInViewFilterGroup": filter.position,
        "subFieldName": filter.sub_field_name,
        "viewId": filter.view_id.to_string(),
        "relationTargetFieldMetadataId": filter.relation_target_field_metadata_id.map(|id| id.to_string()),
    })
}

pub fn view_sort_dto(sort: &ViewSortRow) -> Value {
    json!({
        "__typename": "ViewSort",
        "id": sort.id.to_string(),
        "fieldMetadataId": sort.field_metadata_id.to_string(),
        "direction": sort.direction,
        "viewId": sort.view_id.to_string(),
        "subFieldName": sort.sub_field_name,
        "relationTargetFieldMetadataId": sort.relation_target_field_metadata_id.map(|id| id.to_string()),
    })
}

pub fn view_dto(view: &ViewRow) -> Value {
    json!({
        "__typename": "View",
        "id": view.id.to_string(),
        "name": resolve_view_name(
            &view.name,
            view.object_label_singular.as_deref(),
            view.object_label_plural.as_deref(),
        ),
        "key": view.key,
        "objectMetadataId": view.object_metadata_id.to_string(),
        "position": view.position,
        "type": view.view_type,
        "icon": view.icon,
        "visibility": view.visibility,
        "createdByUserWorkspaceId": view.created_by_user_workspace_id.map(|id| id.to_string()),
        "mainGroupByFieldMetadataId": view.main_group_by_field_metadata_id.map(|id| id.to_string()),
        "shouldHideEmptyGroups": view.should_hide_empty_groups,
    })
}

#[derive(sqlx::FromRow)]
pub struct ViewFilterGroupRow {
    pub id: Uuid,
    pub parent_view_filter_group_id: Option<Uuid>,
    pub logical_operator: String,
    pub position: Option<f64>,
    pub view_id: Uuid,
}

pub fn view_filter_group_dto(group: &ViewFilterGroupRow) -> Value {
    json!({
        "__typename": "ViewFilterGroup",
        "id": group.id.to_string(),
        "parentViewFilterGroupId": group.parent_view_filter_group_id.map(|id| id.to_string()),
        "logicalOperator": group.logical_operator,
        "positionInViewFilterGroup": group.position,
        "viewId": group.view_id.to_string(),
    })
}

pub fn view_field_dto(view_field: &ViewFieldRow) -> Value {
    json!({
        "__typename": "ViewField",
        "id": view_field.id.to_string(),
        "fieldMetadataId": view_field.field_metadata_id.to_string(),
        "viewId": view_field.view_id.to_string(),
        "isVisible": view_field.is_visible,
        "position": view_field.position,
        "size": view_field.size,
        "isActive": view_field.is_active,
        "isCanonical": view_field.is_canonical,
        "aggregateOperation": view_field.aggregate_operation,
        "viewFieldGroupId": view_field.view_field_group_id.map(|id| id.to_string()),
        "relationTargetFieldMetadataId": view_field.relation_target_field_metadata_id.map(|id| id.to_string()),
        "universalIdentifier": view_field.universal_identifier.to_string(),
        "applicationId": view_field.application_id.to_string(),
        "workspaceId": view_field.workspace_id.to_string(),
        "isSystemSideEffect": view_field.is_system_side_effect,
        "isOverridden": view_field.overrides.is_some(),
        "createdAt": format_timestamp(view_field.created_at),
        "updatedAt": format_timestamp(view_field.updated_at),
        "deletedAt": view_field.deleted_at.map(format_timestamp),
    })
}

#[derive(sqlx::FromRow)]
pub struct CommandMenuItemRow {
    pub id: Uuid,
    pub universal_identifier: Option<Uuid>,
    pub label: String,
    pub short_label: Option<String>,
    pub icon: Option<String>,
    pub is_pinned: bool,
    pub availability_type: String,
    pub availability_object_metadata_id: Option<Uuid>,
    pub availability_core_object_name: Option<String>,
    pub engine_component_key: String,
    pub hot_keys: Vec<String>,
    pub payload: Option<Value>,
    pub position: f64,
    pub is_active: bool,
    pub front_component_id: Option<Uuid>,
    pub workflow_version_id: Option<Uuid>,
    pub core_workflow_version_id: Option<Uuid>,
    pub navigation_target_object_metadata_id: Option<Uuid>,
    pub page_layout_id: Option<Uuid>,
    pub conditional_availability_expression: Option<String>,
    pub conditional_pinned_expression: Option<String>,
    pub is_system_side_effect: bool,
}

pub fn command_menu_item_dto(item: &CommandMenuItemRow) -> Value {
    json!({
        "__typename": "CommandMenuItem",
        "id": item.id.to_string(),
        "universalIdentifier": item.universal_identifier.map(|id| id.to_string()),
        "label": item.label,
        "shortLabel": item.short_label,
        "icon": item.icon,
        "isPinned": item.is_pinned,
        "availabilityType": item.availability_type,
        "availabilityObjectMetadataId": item.availability_object_metadata_id.map(|id| id.to_string()),
        "availabilityCoreObjectName": item.availability_core_object_name,
        "engineComponentKey": item.engine_component_key,
        "hotKeys": item.hot_keys,
        "payload": item.payload,
        "position": item.position,
        "isActive": item.is_active,
        "frontComponentId": item.front_component_id.map(|id| id.to_string()),
        "workflowVersionId": item.workflow_version_id.map(|id| id.to_string()),
        "coreWorkflowVersionId": item.core_workflow_version_id.map(|id| id.to_string()),
        "navigationTargetObjectMetadataId": item.navigation_target_object_metadata_id.map(|id| id.to_string()),
        "pageLayoutId": item.page_layout_id.map(|id| id.to_string()),
        "conditionalAvailabilityExpression": item.conditional_availability_expression,
        "conditionalPinnedExpression": item.conditional_pinned_expression,
        "isSystemSideEffect": item.is_system_side_effect,
    })
}

#[derive(sqlx::FromRow)]
pub struct PageLayoutRow {
    pub id: Uuid,
    pub name: String,
    pub layout_type: String,
    pub object_metadata_id: Option<Uuid>,
    pub universal_identifier: Uuid,
    pub application_id: Uuid,
    pub default_tab_to_focus_on_mobile_and_side_panel_id: Option<Uuid>,
    pub is_system_side_effect: bool,
    pub is_first_tab_pinned: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

pub fn page_layout_dto(layout: &PageLayoutRow) -> Value {
    json!({
        "__typename": "PageLayout",
        "id": layout.id.to_string(),
        "applicationId": layout.application_id.to_string(),
        "name": layout.name,
        "objectMetadataId": layout.object_metadata_id.map(|id| id.to_string()),
        "type": layout.layout_type,
        "universalIdentifier": layout.universal_identifier.to_string(),
        "isSystemSideEffect": layout.is_system_side_effect,
        "isFirstTabPinned": layout.is_first_tab_pinned,
        "defaultTabToFocusOnMobileAndSidePanelId": layout
            .default_tab_to_focus_on_mobile_and_side_panel_id
            .map(|id| id.to_string()),
        "createdAt": format_timestamp(layout.created_at),
        "updatedAt": format_timestamp(layout.updated_at),
        "deletedAt": layout.deleted_at.map(format_timestamp),
        "tabs": [],
    })
}

#[derive(sqlx::FromRow)]
pub struct PageLayoutTabRow {
    pub id: Uuid,
    pub title: String,
    pub icon: Option<String>,
    pub position: f64,
    pub layout_mode: String,
    pub page_layout_id: Uuid,
    pub universal_identifier: Uuid,
    pub application_id: Uuid,
    pub is_active: bool,
    pub is_system_side_effect: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub fn page_layout_tab_dto(tab: &PageLayoutTabRow) -> Value {
    json!({
        "__typename": "PageLayoutTab",
        "id": tab.id.to_string(),
        "applicationId": tab.application_id.to_string(),
        "universalIdentifier": tab.universal_identifier.to_string(),
        "isSystemSideEffect": tab.is_system_side_effect,
        "title": tab.title,
        "icon": tab.icon,
        "position": tab.position,
        "layoutMode": tab.layout_mode,
        "widgets": [],
        "pageLayoutId": tab.page_layout_id.to_string(),
        "isActive": tab.is_active,
        "createdAt": format_timestamp(tab.created_at),
        "updatedAt": format_timestamp(tab.updated_at),
    })
}

#[derive(sqlx::FromRow)]
pub struct PageLayoutWidgetRow {
    pub id: Uuid,
    pub title: String,
    pub widget_type: String,
    pub object_metadata_id: Option<Uuid>,
    pub universal_identifier: Uuid,
    pub application_id: Uuid,
    pub grid_position: Value,
    pub position: Option<Value>,
    pub configuration: Value,
    pub conditional_display: Option<Value>,
    pub conditional_availability_expression: Option<String>,
    pub page_layout_tab_id: Uuid,
    pub is_active: bool,
    pub is_system_side_effect: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

pub fn page_layout_widget_dto(widget: &PageLayoutWidgetRow) -> Value {
    json!({
        "__typename": "PageLayoutWidget",
        "id": widget.id.to_string(),
        "applicationId": widget.application_id.to_string(),
        "universalIdentifier": widget.universal_identifier.to_string(),
        "isSystemSideEffect": widget.is_system_side_effect,
        "title": widget.title,
        "type": widget.widget_type,
        "objectMetadataId": widget.object_metadata_id.map(|id| id.to_string()),
        "createdAt": format_timestamp(widget.created_at),
        "updatedAt": format_timestamp(widget.updated_at),
        "isActive": widget.is_active,
        "deletedAt": widget.deleted_at.map(format_timestamp),
        "conditionalDisplay": widget.conditional_display,
        "conditionalAvailabilityExpression": widget.conditional_availability_expression,
        "gridPosition": widget.grid_position,
        "position": position_node(&widget.position),
        "configuration": widget.configuration,
        "pageLayoutTabId": widget.page_layout_tab_id.to_string(),
    })
}

pub const METADATA_NESTING_DEPTH: usize = 2;

pub fn object_dto(object: &FlatObjectMetadata, maps: &FlatWorkspaceMaps) -> Value {
    object_dto_at(object, maps, 0)
}

fn object_dto_at(object: &FlatObjectMetadata, maps: &FlatWorkspaceMaps, depth: usize) -> Value {
    json!({
        "__typename": "Object",
        "id": object.id.to_string(),
        "universalIdentifier": object.universal_identifier,
        "nameSingular": object.name_singular,
        "namePlural": object.name_plural,
        "labelSingular": object.label_singular,
        "labelPlural": object.label_plural,
        "description": object.description.clone().unwrap_or_default(),
        "icon": object.icon.clone().unwrap_or_default(),
        "color": object.color.clone().unwrap_or_default(),
        "shortcut": object.shortcut.clone(),
        "isActive": object.is_active,
        "isRemote": object.is_remote,
        "isSystem": object.is_system,
        "isSearchable": object.is_searchable,
        "duplicateCriteria": object.duplicate_criteria.clone(),
        "isAuditLogged": object.is_audit_logged,
        "isLabelSyncedWithName": object.is_label_synced_with_name,
        "isUIEditable": object.is_ui_editable,
        "isUICreatable": object.is_ui_creatable,
        "isUIReadOnly": !object.is_ui_editable,
        "openRecordIn": object.open_record_in.map(|value| value.as_str()),
        "disabledObjectPermissionActions": object.disabled_object_permission_actions.clone(),
        "workspaceId": object.workspace_id.to_string(),
        "applicationId": object.application_id.to_string(),
        "labelIdentifierFieldMetadataId": label_identifier_field_id(object, maps),
        "imageIdentifierFieldMetadataId": object
            .image_identifier_field_metadata_universal_identifier
            .clone(),
        "fieldsList": fields_of_object(object, maps, depth),
        "indexMetadataList": indexes_of_object(object, maps),
        "searchFieldMetadataList": search_fields_of_object(object, maps),
        "createdAt": format_timestamp(object.created_at),
        "updatedAt": format_timestamp(object.updated_at)
    })
}

fn indexes_of_object(object: &FlatObjectMetadata, maps: &FlatWorkspaceMaps) -> Vec<Value> {
    maps.index_metadata_maps
        .by_universal_identifier
        .values()
        .filter(|index| index.object_metadata_id == object.id)
        .map(|index| {
            json!({
                "__typename": "Index",
                "id": index.id.to_string(),
                "universalIdentifier": index.universal_identifier,
                "name": index.name,
                "indexWhereClause": index.index_where_clause,
                "indexType": index.index_type.as_str(),
                "isUnique": index.is_unique,
                "isSystemSideEffect": index.is_system_side_effect,
                "applicationId": index.application_id.to_string(),
                "createdAt": format_timestamp(index.created_at),
                "updatedAt": format_timestamp(index.updated_at),
                "indexFieldMetadataList": index
                    .flat_index_field_metadatas
                    .iter()
                    .map(|field| {
                        json!({
                            "__typename": "IndexField",
                            "id": field.id.to_string(),
                            "fieldMetadataId": field.field_metadata_id.to_string(),
                            "subFieldName": field.sub_field_name,
                            "order": field.order,
                            "createdAt": format_timestamp(field.created_at),
                            "updatedAt": format_timestamp(field.updated_at),
                        })
                    })
                    .collect::<Vec<Value>>(),
            })
        })
        .collect()
}

fn search_fields_of_object(object: &FlatObjectMetadata, maps: &FlatWorkspaceMaps) -> Vec<Value> {
    maps.search_field_metadata_maps
        .by_universal_identifier
        .values()
        .filter(|search_field| search_field.object_metadata_id == object.id)
        .map(|search_field| {
            json!({
                "__typename": "SearchField",
                "id": search_field.id.to_string(),
                "universalIdentifier": search_field.universal_identifier,
                "fieldMetadataId": search_field.field_metadata_id.to_string(),
                "tsVectorFieldMetadataId": search_field.ts_vector_field_metadata_id.to_string(),
                "position": search_field.position,
                "isSystemSideEffect": search_field.is_system_side_effect,
                "createdAt": format_timestamp(search_field.created_at),
                "updatedAt": format_timestamp(search_field.updated_at),
            })
        })
        .collect()
}

fn label_identifier_field_id(
    object: &FlatObjectMetadata,
    maps: &FlatWorkspaceMaps,
) -> Option<String> {
    object
        .label_identifier_field_metadata_id
        .map(|id| id.to_string())
        .or_else(|| {
            object
                .label_identifier_field_metadata_universal_identifier
                .as_ref()
                .and_then(|universal_identifier| {
                    maps.field_metadata_maps
                        .find_by_universal_identifier(universal_identifier)
                })
                .map(|field| field.id.to_string())
        })
}

pub fn fields_of_object(
    object: &FlatObjectMetadata,
    maps: &FlatWorkspaceMaps,
    depth: usize,
) -> Vec<Value> {
    let mut fields = maps
        .field_metadata_maps
        .by_universal_identifier
        .values()
        .filter(|field| field.object_metadata_id == object.id)
        .filter(|field| !is_internal_morph_field(field))
        .map(|field| {
            (
                field.created_at,
                field.id,
                field_dto_at(field, maps, depth + 1),
            )
        })
        .collect::<Vec<_>>();

    fields.sort_by_key(|(created_at, id, _)| (*created_at, *id));

    fields.into_iter().map(|(_, _, value)| value).collect()
}

fn is_internal_morph_field(field: &FlatFieldMetadata) -> bool {
    field.field_type == FieldMetadataType::MorphRelation
        && field.relation_target_object_metadata_id.is_some()
}

fn morph_aggregate_covers(
    candidate: &FlatFieldMetadata,
    object_id: Uuid,
    maps: &FlatWorkspaceMaps,
) -> bool {
    let Some(morph_id) = candidate.morph_id else {
        return false;
    };
    if candidate.field_type != FieldMetadataType::MorphRelation
        || candidate.relation_target_object_metadata_id.is_some()
    {
        return false;
    }
    maps.field_metadata_maps
        .by_universal_identifier
        .values()
        .any(|sibling| {
            sibling.object_metadata_id == candidate.object_metadata_id
                && sibling.morph_id == Some(morph_id)
                && sibling.relation_target_object_metadata_id == Some(object_id)
        })
}

fn morph_relations_dto(
    field: &FlatFieldMetadata,
    maps: &FlatWorkspaceMaps,
    depth: usize,
) -> Option<Vec<Value>> {
    if field.field_type != FieldMetadataType::MorphRelation
        || field.morph_id.is_none()
        || depth >= METADATA_NESTING_DEPTH
    {
        return None;
    }

    let mut relations = Vec::new();

    for sibling in maps.field_metadata_maps.by_universal_identifier.values() {
        if sibling.id == field.id
            || sibling.object_metadata_id != field.object_metadata_id
            || sibling.field_type != FieldMetadataType::MorphRelation
            || sibling.morph_id != field.morph_id
            || sibling.relation_target_object_metadata_id.is_none()
        {
            continue;
        }

        let Some(target) = sibling
            .relation_target_object_metadata_id
            .and_then(|id| maps.object_metadata_maps.find_by_id(&id.to_string()))
        else {
            continue;
        };

        relations.push((
            sibling.created_at,
            sibling.id,
            relation_pair_dto(
                sibling,
                &field.name,
                target,
                relation_type_of(sibling),
                maps,
                depth,
            ),
        ));
    }

    relations.sort_by_key(|(created_at, id, _)| (*created_at, *id));

    Some(relations.into_iter().map(|(_, _, value)| value).collect())
}

pub fn field_dto(field: &FlatFieldMetadata, maps: &FlatWorkspaceMaps) -> Value {
    field_dto_at(field, maps, 0)
}

fn field_dto_at(field: &FlatFieldMetadata, maps: &FlatWorkspaceMaps, depth: usize) -> Value {
    let mut options = field.options.clone();

    if field.field_type.is_enum_type() && !options.as_ref().is_some_and(Value::is_array) {
        let rows: Vec<Value> = maps
            .field_metadata_option_maps
            .by_universal_identifier
            .values()
            .filter(|option| option.field_metadata_id == field.id)
            .map(option_row_dto)
            .collect();

        if !rows.is_empty() {
            options = Some(Value::Array(rows));
        }
    }

    json!({
        "__typename": "Field",
        "id": field.id.to_string(),
        "universalIdentifier": field.universal_identifier,
        "type": field.field_type.as_str(),
        "name": field.name,
        "label": field.label,
        "description": field.description.clone().unwrap_or_default(),
        "icon": field.icon.clone().unwrap_or_default(),
        "isActive": field.is_active,
        "isSystem": field.is_system,
        "isSystemSideEffect": field.is_system_side_effect,
        "isNullable": field.is_nullable,
        "isUnique": field.is_unique,
        "isSearchable": field.is_searchable,
        "isAuditLogged": field.is_audit_logged,
        "isLabelSyncedWithName": field.is_label_synced_with_name,
        "isUIEditable": field.is_ui_editable,
        "isUIReadOnly": !field.is_ui_editable,
        "defaultValue": field.default_value.clone(),
        "options": options,
        "settings": field.universal_settings.clone().or_else(|| field.settings.clone()),
        "objectMetadataId": field.object_metadata_id.to_string(),
        "relationTargetFieldMetadataId": field
            .relation_target_field_metadata_universal_identifier
            .clone(),
        "relationTargetObjectMetadataId": field
            .relation_target_object_metadata_universal_identifier
            .clone(),
        "morphId": field.morph_id.map(|value| value.to_string()),
        "relation": relation_dto(field, maps, depth),
        "morphRelations": morph_relations_dto(field, maps, depth),
        "workspaceId": field.workspace_id.to_string(),
        "applicationId": field.application_id.to_string(),
        "createdAt": format_timestamp(field.created_at),
        "updatedAt": format_timestamp(field.updated_at)
    })
}

fn relation_dto(field: &FlatFieldMetadata, maps: &FlatWorkspaceMaps, depth: usize) -> Value {
    if field.field_type != FieldMetadataType::Relation || depth >= METADATA_NESTING_DEPTH {
        return Value::Null;
    }

    let Some(target_id) = field.relation_target_object_metadata_id else {
        return Value::Null;
    };

    let Some(target) = maps.object_metadata_maps.find_by_id(&target_id.to_string()) else {
        return Value::Null;
    };

    let relation_type = relation_type_of(field);

    relation_pair_dto(field, &field.name, target, relation_type, maps, depth)
}

fn relation_pair_dto(
    field: &FlatFieldMetadata,
    source_name: &str,
    target: &FlatObjectMetadata,
    relation_type: &'static str,
    maps: &FlatWorkspaceMaps,
    depth: usize,
) -> Value {
    let counterpart_relation_type = match relation_type {
        "MANY_TO_ONE" => "ONE_TO_MANY",
        _ => "MANY_TO_ONE",
    };
    let candidates = maps
        .field_metadata_maps
        .by_universal_identifier
        .values()
        .filter(|candidate| {
            candidate.object_metadata_id == target.id
                && ((candidate.field_type == FieldMetadataType::Relation
                    && candidate.relation_target_object_metadata_id
                        == Some(field.object_metadata_id))
                    || morph_aggregate_covers(candidate, field.object_metadata_id, maps))
        })
        .collect::<Vec<&FlatFieldMetadata>>();
    let target_field = candidates
        .iter()
        .find(|candidate| {
            candidate.field_type == FieldMetadataType::Relation
                && relation_type_of(candidate) == counterpart_relation_type
        })
        .or_else(|| {
            candidates
                .iter()
                .find(|candidate| relation_type_of(candidate) == counterpart_relation_type)
        })
        .or_else(|| {
            candidates
                .iter()
                .find(|candidate| candidate.field_type == FieldMetadataType::Relation)
        })
        .or_else(|| candidates.first())
        .copied();

    json!({
        "__typename": "Relation",
        "type": relation_type,
        "sourceObjectMetadata": maps
            .object_metadata_maps
            .find_by_id(&field.object_metadata_id.to_string())
            .map(|source| {
                json!({
                    "__typename": "Object",
                    "id": source.id.to_string(),
                    "nameSingular": source.name_singular,
                    "namePlural": source.name_plural,
                })
            })
            .unwrap_or(Value::Null),
        "sourceFieldMetadata": {
            "__typename": "Field",
            "id": field.id.to_string(),
            "name": source_name,
        },
        "targetObjectMetadata": {
            "__typename": "Object",
            "id": target.id.to_string(),
            "nameSingular": target.name_singular,
            "namePlural": target.name_plural,
            "labelIdentifierFieldMetadataId": label_identifier_field_id(target, maps),
            "fieldsList": fields_of_object(target, maps, depth),
        },
        "targetFieldMetadata": target_field.map(|candidate| {
            json!({
                "__typename": "Field",
                "id": candidate.id.to_string(),
                "name": candidate.name,
            })
        }),
    })
}

pub fn relation_type_of(field: &FlatFieldMetadata) -> &'static str {
    let settings = field
        .universal_settings
        .as_ref()
        .or(field.settings.as_ref());

    if let Some(relation_type) = settings
        .and_then(|settings| settings.get("relationType"))
        .and_then(Value::as_str)
    {
        return match relation_type {
            "ONE_TO_MANY" => "ONE_TO_MANY",
            "ONE_TO_ONE" => "ONE_TO_ONE",
            _ => "MANY_TO_ONE",
        };
    }

    if settings
        .and_then(|settings| settings.get("joinColumnName"))
        .is_some_and(|value| !value.is_null())
    {
        return "MANY_TO_ONE";
    }

    "ONE_TO_MANY"
}

pub fn option_row_dto(option: &FlatFieldMetadataOption) -> Value {
    json!({
        "id": option.id.to_string(),
        "universalIdentifier": option.universal_identifier,
        "label": option.label,
        "value": option.value,
        "position": option.position,
        "color": option.color.clone().unwrap_or_else(|| "gray".to_string()),
        "isActive": option.is_active,
        "description": option.description.clone()
    })
}

pub fn index_dto(index: &FlatIndexMetadata) -> Value {
    json!({
        "id": index.id.to_string(),
        "name": index.name,
        "isUnique": index.is_unique,
        "indexWhereClause": index.index_where_clause.clone(),
        "indexType": index.index_type.as_str(),
        "objectMetadataId": index.object_metadata_id.to_string(),
        "workspaceId": index.workspace_id.to_string(),
        "applicationId": index.application_id.to_string(),
        "isSystemSideEffect": index.is_system_side_effect,
        "createdAt": format_timestamp(index.created_at),
        "updatedAt": format_timestamp(index.updated_at),
        "indexFieldMetadatas": index
            .flat_index_field_metadatas
            .iter()
            .map(|field| {
                json!({
                    "id": field.id.to_string(),
                    "order": field.order,
                    "subFieldName": field.sub_field_name.clone(),
                    "fieldMetadataId": field.field_metadata_id.to_string()
                })
            })
            .collect::<Vec<Value>>()
    })
}

const JS_MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_992.0;

fn js_number(number: &Number) -> Value {
    match number.as_f64() {
        Some(value)
            if number.is_f64() && value.fract() == 0.0 && value.abs() < JS_MAX_SAFE_INTEGER =>
        {
            Value::Number(Number::from(value as i64))
        }
        _ => Value::Number(number.clone()),
    }
}

pub fn js_json(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(js_json).collect()),
        Value::Object(entries) => {
            let mut mapped = Map::with_capacity(entries.len());
            for (key, item) in entries {
                mapped.insert(key.clone(), js_json(item));
            }
            Value::Object(mapped)
        }
        Value::Number(number) => js_number(number),
        other => other.clone(),
    }
}

pub fn project(base: &Value, selection: &[FieldSelection]) -> Value {
    if selection.is_empty() {
        return js_json(base);
    }

    if let Value::Array(items) = base {
        return Value::Array(items.iter().map(|item| project(item, selection)).collect());
    }

    let mut result = Map::new();
    let member_typename = base
        .get("__typename")
        .and_then(Value::as_str)
        .or_else(|| configuration_typename(base));

    for field in selection {
        if let Some(condition) = field.type_condition.as_deref() {
            if member_typename.is_some_and(|name| name != condition) {
                continue;
            }
        }

        let key = field.response_key().to_string();

        let value = match base.get(field.name.as_str()) {
            Some(child) => match child {
                Value::Array(items) if !field.selection.is_empty() => Value::Array(
                    items
                        .iter()
                        .map(|item| project(item, &field.selection))
                        .collect(),
                ),
                Value::Object(_) if !field.selection.is_empty() => project(child, &field.selection),
                other => js_json(other),
            },
            None if field.name == "__typename" => {
                member_typename.map_or(Value::Null, |name| json!(name))
            }
            None => Value::Null,
        };

        result.insert(key, value);
    }

    Value::Object(result)
}

pub fn input_argument(selection: &FieldSelection, variables: &Value) -> Value {
    match selection.argument("input") {
        Some(value) if value.is_object() => value.clone(),
        _ => variables
            .get("input")
            .cloned()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({})),
    }
}

pub fn wants_connection(selection: &[FieldSelection]) -> bool {
    selection.iter().any(|field| {
        matches!(
            field.name.as_str(),
            "edges" | "nodes" | "pageInfo" | "totalCount"
        )
    })
}

pub async fn assert_permission_flag(
    ctx: &OperationContext<'_>,
    flag: &str,
) -> Result<(), GraphQlError> {
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    let permissions =
        crate::permissions::current_user_workspace_permissions_for_auth(ctx.state, auth)
            .await
            .map_err(GraphQlError::from)?;
    let allowed = permissions
        .as_ref()
        .and_then(|permissions| permissions.get("permissionFlags"))
        .and_then(Value::as_array)
        .is_some_and(|flags| {
            flags
                .iter()
                .any(|candidate| candidate.as_str() == Some(flag))
        });
    if !allowed {
        return Err(
            GraphQlError::forbidden("User does not have permission.").with_extensions(json!({
                "subCode": "PERMISSION_DENIED",
                "userFriendlyMessage": "User does not have permission.",
            })),
        );
    }
    Ok(())
}

const OAUTH_ONLY_APPLICATION_SOURCE_TYPE: &str = "oauth-only";

pub fn upload_permission_gate_root(name: &str) -> bool {
    matches!(name, "createFileUpload" | "completeFileUpload")
}

fn upload_accepted_flags(operation_name: &str, folder: Option<&str>) -> &'static [&'static str] {
    if operation_name == "completeFileUpload" {
        return &["UPLOAD_FILE"];
    }
    if folder == Some("CorePicture") {
        &[
            "UPLOAD_FILE",
            "WORKSPACE",
            "WORKSPACE_MEMBERS",
            "PROFILE_INFORMATION",
        ]
    } else {
        &["UPLOAD_FILE"]
    }
}

fn workspace_is_activating(status: &str) -> bool {
    matches!(status, "PENDING_CREATION" | "ONGOING_CREATION")
}

fn folder_requires_scoped_application(folder: Option<&str>) -> bool {
    folder == Some("AppTarball")
}

fn gate_checks_workspace_activation(operation_name: &str) -> bool {
    operation_name == "createFileUpload"
}

/// The armed carrier roots whose reference refusals carry `data: null`. Every one of them returns a
/// non-null type (`Workspace!`, `Impersonate!`, `[WorkspaceInvitation!]!`, …), so a denial raised while
/// resolving the root propagates null to the top level and the whole `data` object becomes null. A
/// validation failure never reaches the resolver, so it carries no `data` key at all - which is why this
/// set is keyed on the code as well as the root.
///
/// Measured frames: `rust/parity/meta-converge-2/carrier-arm-2026-12-05/ref-carrier-arm-frames.json`
/// and `ref-carrier-arm-frames-2.json`.
pub fn carrier_null_data_root(name: &str) -> bool {
    matches!(
        name,
        "verifyTwoFactorAuthenticationMethodForAuthenticatedUser"
            | "generateTwoFactorAuthenticationBackupCodes"
            | "generateTwoFactorAuthenticationRecoveryCode"
            | "activateWorkspace"
            | "impersonate"
            | "stopImpersonation"
            | "findWorkspaceInvitations"
    )
}

/// The resolver-level denial codes the reference frames with `data: null` on those roots.
pub fn carrier_denial_carries_null_data(code: &'static str) -> bool {
    matches!(
        code,
        super::errors::UNAUTHENTICATED | super::errors::BAD_USER_INPUT | super::errors::FORBIDDEN
    )
}

/// Every `recordPermissions` refusal the reference was observed raising propagates null to the top
/// level, so the frame carries `"data": null` at http 200 whatever its code: `UNAUTHENTICATED` for a
/// missing token, `BAD_USER_INPUT` for the 100-target cap and `INTERNAL_SERVER_ERROR` for an inline
/// literal the `UUID` scalar rejects. The pre-execution variable coercions carry no `data` key, and
/// those never reach this predicate because they short-circuit in the gate.
///
/// Measured frames: `rust/parity/meta-converge-2/record-permissions-2026-12-06/ref-frames.json`.
pub fn record_permission_null_data_root(name: &str) -> bool {
    name == "recordPermissions"
}

pub fn guard_denial_carries_null_data(operation_name: &str, code: &'static str) -> bool {
    if carrier_null_data_root(operation_name) && carrier_denial_carries_null_data(code) {
        return true;
    }

    if record_permission_null_data_root(operation_name) {
        return true;
    }

    if code != super::errors::FORBIDDEN {
        return false;
    }

    upload_permission_gate_root(operation_name)
        || (feature_flag_gated_stub_root(operation_name)
            && !super::selection::root_declares_nullable_data(operation_name))
}

/// The workspace feature flag the reference's mcp resolvers are guarded by. The row is absent
/// from `core."featureFlag"` rather than false, so "disabled" is the `is_feature_enabled`
/// fallthrough, not a stored value.
pub const IS_MCP_SERVERS_ENABLED: &str = "IS_MCP_SERVERS_ENABLED";

/// The roots the reference refuses while `IS_MCP_SERVERS_ENABLED` is off. Measured frames:
/// `rust/parity/meta-converge-2/mcp-type-gate/ref-mcp-gate-frames.json`.
/// `createMcpServer`/`updateMcpServer` are deliberately NOT here: their probe payloads are
/// rejected at validation before the guard can answer, and a well-formed create would write a
/// row that only the gated `deleteMcpServer` could remove - so their gate state is unobservable
/// on a read-only reference and stays unclaimed.
pub fn feature_flag_gated_stub_root(name: &str) -> bool {
    matches!(
        name,
        "mcpServer" | "mcpServers" | "deleteMcpServer" | "syncMcpServerTools"
    )
}

/// The reference's refusal frame: `FORBIDDEN`, the flag-naming sentence, a generic friendly
/// message, and no `subCode`.
pub fn feature_flag_denial(key: &str) -> GraphQlError {
    GraphQlError::forbidden(format!(
        "Feature flag \"{key}\" is not enabled for this workspace"
    ))
    .with_user_friendly_message("An error occurred.")
}

async fn calling_application_is_scoped(state: &AppState, application_id: Uuid) -> bool {
    let source_type = sqlx::query_scalar::<_, String>(
        "SELECT \"sourceType\" FROM core.\"application\" WHERE id = $1",
    )
    .bind(application_id)
    .fetch_optional(&state.core_pool)
    .await
    .unwrap_or_default();

    source_type.as_deref() != Some(OAUTH_ONLY_APPLICATION_SOURCE_TYPE)
}

pub async fn assert_file_upload_permission(ctx: &OperationContext<'_>) -> Result<(), GraphQlError> {
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;
    let folder = ctx.selection.argument("fileFolder").and_then(Value::as_str);
    if folder_requires_scoped_application(folder) {
        if let Some(application) = &auth.application {
            if calling_application_is_scoped(ctx.state, application.application_id).await {
                return Err(crate::ai::errors::permission_flag_denied());
            }
        }
    }
    if gate_checks_workspace_activation(&ctx.selection.name) {
        let status = sqlx::query_scalar::<_, String>(
            "SELECT \"activationStatus\"::text FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(ctx.workspace_id)
        .fetch_optional(&ctx.state.core_pool)
        .await
        .map_err(|error| GraphQlError::internal(error.to_string()))?;
        if status.is_some_and(|status| workspace_is_activating(&status)) {
            return Ok(());
        }
    }
    let accepted = upload_accepted_flags(&ctx.selection.name, folder);
    let permissions =
        crate::permissions::current_user_workspace_permissions_for_auth(ctx.state, auth)
            .await
            .map_err(GraphQlError::from)?;
    let granted = permissions
        .as_ref()
        .and_then(|permissions| permissions.get("permissionFlags"))
        .and_then(Value::as_array);
    if granted.is_some_and(|flags| {
        flags.iter().any(|candidate| {
            candidate
                .as_str()
                .is_some_and(|key| accepted.contains(&key))
        })
    }) {
        return Ok(());
    }
    Err(crate::ai::errors::permission_flag_denied())
}

fn pascal_case(slug: &str) -> String {
    slug.split('-')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn folder_slug_for_literal(raw: &str) -> Option<&'static str> {
    crate::file::folder::FileFolder::ALL
        .into_iter()
        .find(|folder| pascal_case(folder.as_str()) == raw)
        .map(|folder| folder.as_str())
}

fn uploader_selection(selection: &FieldSelection) -> FieldSelection {
    let mut translated = selection.clone();

    if let Some((_, value)) = translated
        .arguments
        .iter_mut()
        .find(|(name, _)| name == "fileFolder")
    {
        if let Some(literal) = value.as_str() {
            if let Some(slug) = folder_slug_for_literal(literal) {
                *value = Value::String(slug.to_string());
            }
        }
    }

    translated
}

pub async fn upload_root(ctx: &OperationContext<'_>) -> Result<Value, GraphQlError> {
    assert_file_upload_permission(ctx).await?;
    let auth = ctx
        .auth
        .ok_or_else(|| GraphQlError::unauthenticated("Authentication required"))?;

    if ctx.selection.name == "createFileUpload" {
        let principal = crate::file::upload::upload_principal(auth.user_id, auth.api_key_id);
        let selection = uploader_selection(ctx.selection);

        return crate::file::upload::graphql_create_file_upload(
            ctx.state,
            ctx.workspace_id,
            &selection,
            principal.as_deref(),
        )
        .await;
    }

    crate::file::upload::graphql_complete_file_upload(ctx.state, ctx.workspace_id, ctx.selection)
        .await
}

pub fn inputs_argument(selection: &FieldSelection, variables: &Value) -> Vec<Value> {
    for candidate in [
        selection.argument("inputs").cloned(),
        selection.argument("input").cloned(),
        variables.get("inputs").cloned(),
        variables.get("input").cloned(),
    ]
    .into_iter()
    .flatten()
    {
        match candidate {
            Value::Array(items) => return items,
            Value::Object(_) => return vec![candidate],
            _ => continue,
        }
    }

    Vec::new()
}

pub fn builder_failure_message_for(
    report: &OrchestratorFailureReport,
    fallback: &str,
) -> GraphQlError {
    GraphQlError::builder_failure(fallback, report)
}

fn retyped_create_entity(
    action: &mut crate::metadata::actions::UniversalCreateAction,
) -> Option<crate::metadata::actions::MetadataName> {
    let metadata_name = action.metadata_name;

    let Some(UniversalFlatEntity::Other { entity, .. }) = &action.flat_entity else {
        return Some(metadata_name);
    };

    if !matches!(
        metadata_name,
        MetadataName::ObjectMetadata
            | MetadataName::FieldMetadata
            | MetadataName::Index
            | MetadataName::FieldMetadataOption
            | MetadataName::SearchFieldMetadata
    ) {
        return Some(metadata_name);
    }

    match UniversalFlatEntity::from_value(metadata_name, entity.clone()) {
        Ok(typed) => {
            action.flat_entity = Some(typed);
            Some(metadata_name)
        }
        Err(_) => None,
    }
}

pub fn normalize_create_action_entities(
    actions: &mut Vec<crate::metadata::actions::UniversalAction>,
) {
    use crate::metadata::actions::UniversalAction;

    for action in actions.iter_mut() {
        let UniversalAction::Create(create) = action else {
            continue;
        };

        if retyped_create_entity(create).is_none() {
            continue;
        }

        if create.id.is_none() {
            create.id = Some(Uuid::new_v4().to_string());
        }
    }

    seed_reserved_system_fields(actions);
    seed_search_field_metadata(actions);
    fold_fields_into_object_creates(actions);
}

struct ReservedSystemFieldSpec {
    name: &'static str,
    label: &'static str,
    description: &'static str,
    icon: &'static str,
    field_type: FieldMetadataType,
    is_nullable: bool,
    is_audit_logged: bool,
    default_value: Option<Value>,
}

fn reserved_system_fields() -> [ReservedSystemFieldSpec; 8] {
    [
        ReservedSystemFieldSpec {
            name: "id",
            label: "ID",
            description: "ID",
            icon: "Icon123",
            field_type: FieldMetadataType::Uuid,
            is_nullable: false,
            is_audit_logged: true,
            default_value: Some(json!("uuid")),
        },
        ReservedSystemFieldSpec {
            name: "createdAt",
            label: "Creation date",
            description: "Creation date",
            icon: "IconCalendar",
            field_type: FieldMetadataType::DateTime,
            is_nullable: false,
            is_audit_logged: true,
            default_value: Some(json!("now")),
        },
        ReservedSystemFieldSpec {
            name: "updatedAt",
            label: "Updated at",
            description: "Last time the record was changed",
            icon: "IconCalendarClock",
            field_type: FieldMetadataType::DateTime,
            is_nullable: false,
            is_audit_logged: true,
            default_value: Some(json!("now")),
        },
        ReservedSystemFieldSpec {
            name: "deletedAt",
            label: "Deleted at",
            description: "Deletion date",
            icon: "IconCalendarClock",
            field_type: FieldMetadataType::DateTime,
            is_nullable: true,
            is_audit_logged: true,
            default_value: None,
        },
        ReservedSystemFieldSpec {
            name: "createdBy",
            label: "Created by",
            description: "The creator of the record",
            icon: "IconCreativeCommonsSa",
            field_type: FieldMetadataType::Actor,
            is_nullable: false,
            is_audit_logged: true,
            default_value: Some(json!({ "name": "''", "source": "'MANUAL'" })),
        },
        ReservedSystemFieldSpec {
            name: "updatedBy",
            label: "Updated by",
            description: "The workspace member who last updated the record",
            icon: "IconUserCircle",
            field_type: FieldMetadataType::Actor,
            is_nullable: false,
            is_audit_logged: true,
            default_value: Some(json!({ "name": "''", "source": "'MANUAL'" })),
        },
        ReservedSystemFieldSpec {
            name: "position",
            label: "Position",
            description: "Position",
            icon: "IconHierarchy2",
            field_type: FieldMetadataType::Position,
            is_nullable: false,
            is_audit_logged: false,
            default_value: Some(json!(0)),
        },
        ReservedSystemFieldSpec {
            name: "searchVector",
            label: "Search vector",
            description: "Search vector",
            icon: "IconSearch",
            field_type: FieldMetadataType::TsVector,
            is_nullable: true,
            is_audit_logged: true,
            default_value: None,
        },
    ]
}

fn object_field_names_in_batch(
    actions: &[crate::metadata::actions::UniversalAction],
    object_universal_identifier: &str,
) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| {
            let crate::metadata::actions::UniversalAction::Create(create) = action else {
                return None;
            };

            if create.metadata_name != MetadataName::FieldMetadata {
                return None;
            }

            let Some(UniversalFlatEntity::FieldMetadata(field)) = &create.flat_entity else {
                return None;
            };

            (field.object_metadata_universal_identifier == object_universal_identifier)
                .then(|| field.name.clone())
        })
        .collect()
}

fn seed_reserved_system_fields(actions: &mut Vec<crate::metadata::actions::UniversalAction>) {
    use crate::metadata::actions::UniversalAction;
    use crate::metadata::actions::UniversalCreateAction;

    let mut objects: Vec<(String, String)> = Vec::new();

    for action in actions.iter() {
        let UniversalAction::Create(create) = action else {
            continue;
        };

        if create.metadata_name != MetadataName::ObjectMetadata {
            continue;
        }

        if let Some(UniversalFlatEntity::ObjectMetadata(object)) = &create.flat_entity {
            objects.push((
                object.universal_identifier.clone(),
                object.application_universal_identifier.clone(),
            ));
        }
    }

    if objects.is_empty() {
        return;
    }

    let now = Utc::now();
    let specs = reserved_system_fields();
    let mut seeds: Vec<UniversalAction> = Vec::new();

    for (object_universal_identifier, application_universal_identifier) in &objects {
        let present = object_field_names_in_batch(actions, object_universal_identifier);

        for spec in specs.iter() {
            if present.iter().any(|name| name == spec.name) {
                continue;
            }

            seeds.push(UniversalAction::Create(UniversalCreateAction {
                metadata_name: MetadataName::FieldMetadata,
                flat_entity: Some(UniversalFlatEntity::FieldMetadata(Box::new(
                    UniversalFlatFieldMetadata {
                        universal_identifier: field_universal_identifier(
                            application_universal_identifier,
                            object_universal_identifier,
                            spec.name,
                        ),
                        application_universal_identifier: application_universal_identifier.clone(),
                        object_metadata_universal_identifier: object_universal_identifier.clone(),
                        field_type: spec.field_type,
                        name: spec.name.to_string(),
                        label: spec.label.to_string(),
                        description: Some(spec.description.to_string()),
                        icon: Some(spec.icon.to_string()),
                        is_active: true,
                        is_system: true,
                        is_system_side_effect: true,
                        is_nullable: spec.is_nullable,
                        is_searchable: false,
                        is_audit_logged: spec.is_audit_logged,
                        is_ui_editable: false,
                        is_label_synced_with_name: false,
                        default_value: spec.default_value.clone(),
                        created_at: now,
                        updated_at: now,
                        ..UniversalFlatFieldMetadata::default()
                    },
                ))),
                ..UniversalCreateAction::default()
            }));
        }
    }

    actions.extend(seeds);
}

fn batch_field_types(
    actions: &[crate::metadata::actions::UniversalAction],
) -> Vec<(String, String, FieldMetadataType)> {
    use crate::metadata::actions::UniversalAction;

    let mut fields: Vec<(String, String, FieldMetadataType)> = Vec::new();

    for action in actions.iter() {
        let UniversalAction::Create(create) = action else {
            continue;
        };

        match &create.flat_entity {
            Some(UniversalFlatEntity::ObjectMetadata(object)) => {
                for field in create.universal_flat_field_metadatas.iter() {
                    fields.push((
                        object.universal_identifier.clone(),
                        field.universal_identifier.clone(),
                        field.field_type,
                    ));
                }
            }
            Some(UniversalFlatEntity::FieldMetadata(field)) => {
                fields.push((
                    field.object_metadata_universal_identifier.clone(),
                    field.universal_identifier.clone(),
                    field.field_type,
                ));
            }
            _ => {}
        }
    }

    fields
}

fn seed_search_field_metadata(actions: &mut Vec<crate::metadata::actions::UniversalAction>) {
    use crate::metadata::actions::UniversalAction;
    use crate::metadata::actions::UniversalCreateAction;
    use crate::metadata::actions::UniversalUpdateAction;

    let fields = batch_field_types(actions);
    let now = Utc::now();
    let mut indexed: std::collections::HashSet<String> = actions
        .iter()
        .filter_map(|action| {
            let UniversalAction::Create(create) = action else {
                return None;
            };

            create
                .flat_entity
                .as_ref()
                .filter(|entity| entity.metadata_name() == MetadataName::SearchFieldMetadata)
                .map(|entity| entity.universal_identifier().to_string())
        })
        .collect();
    let mut seeds: Vec<UniversalAction> = Vec::new();
    let mut seeded_gin_indexes: std::collections::HashSet<String> =
        std::collections::HashSet::new();

    for action in actions.iter() {
        let UniversalAction::Create(create) = action else {
            continue;
        };

        if create.metadata_name != MetadataName::ObjectMetadata {
            continue;
        }

        let Some(UniversalFlatEntity::ObjectMetadata(object)) = &create.flat_entity else {
            continue;
        };

        if !object.is_searchable {
            continue;
        }

        let Some(label_identifier) = &object.label_identifier_field_metadata_universal_identifier
        else {
            continue;
        };

        let id_field_identifier = field_universal_identifier(
            &object.application_universal_identifier,
            &object.universal_identifier,
            "id",
        );

        if label_identifier == &id_field_identifier {
            continue;
        }

        let search_vector_identifier = field_universal_identifier(
            &object.application_universal_identifier,
            &object.universal_identifier,
            "searchVector",
        );

        let label_field_is_searchable = fields.iter().any(|(object_uid, field_uid, field_type)| {
            object_uid == &object.universal_identifier
                && field_uid == label_identifier
                && is_searchable_field_type(ddl_field_type(*field_type))
        });

        if !label_field_is_searchable {
            continue;
        }

        if !fields
            .iter()
            .any(|(_, field_uid, _)| field_uid == &search_vector_identifier)
        {
            continue;
        }

        let universal_identifier = search_field_universal_identifier(
            &object.application_universal_identifier,
            label_identifier,
        );

        if !indexed.insert(universal_identifier.clone()) {
            continue;
        }

        seeds.push(UniversalAction::Create(UniversalCreateAction {
            metadata_name: MetadataName::SearchFieldMetadata,
            id: Some(Uuid::new_v4().to_string()),
            flat_entity: Some(UniversalFlatEntity::SearchFieldMetadata(Box::new(
                UniversalFlatSearchFieldMetadata {
                    universal_identifier,
                    application_universal_identifier: object
                        .application_universal_identifier
                        .clone(),
                    object_metadata_universal_identifier: object.universal_identifier.clone(),
                    field_metadata_universal_identifier: label_identifier.clone(),
                    ts_vector_field_metadata_universal_identifier: search_vector_identifier.clone(),
                    position: 0.0,
                    is_system_side_effect: true,
                    created_at: now,
                    updated_at: now,
                },
            ))),
            ..UniversalCreateAction::default()
        }));

        seeds.push(UniversalAction::Update(UniversalUpdateAction {
            metadata_name: MetadataName::FieldMetadata,
            universal_identifier: search_vector_identifier.clone(),
            update: json!({}),
            rebuild_search_vector: Some(true),
            ..UniversalUpdateAction::default()
        }));

        let gin_index = build_search_vector_gin_index(object, &search_vector_identifier);

        if seeded_gin_indexes.insert(gin_index.universal_identifier.clone()) {
            seeds.push(UniversalAction::Create(UniversalCreateAction {
                metadata_name: MetadataName::Index,
                id: Some(Uuid::new_v4().to_string()),
                flat_entity: Some(UniversalFlatEntity::IndexMetadata(Box::new(gin_index))),
                ..UniversalCreateAction::default()
            }));
        }
    }

    actions.extend(seeds);
}

fn fold_fields_into_object_creates(actions: &mut Vec<crate::metadata::actions::UniversalAction>) {
    use crate::metadata::actions::UniversalAction;

    let mut object_positions: Vec<(usize, String)> = Vec::new();

    for (position, action) in actions.iter().enumerate() {
        let UniversalAction::Create(create) = action else {
            continue;
        };

        if create.metadata_name != MetadataName::ObjectMetadata {
            continue;
        }

        let Some(UniversalFlatEntity::ObjectMetadata(object)) = &create.flat_entity else {
            continue;
        };

        object_positions.push((position, object.universal_identifier.clone()));
    }

    if object_positions.is_empty() {
        return;
    }

    let mut folds: Vec<(usize, usize, UniversalFlatFieldMetadata, Option<String>)> = Vec::new();

    for (position, action) in actions.iter().enumerate() {
        let UniversalAction::Create(create) = action else {
            continue;
        };

        if create.metadata_name != MetadataName::FieldMetadata {
            continue;
        }

        let Some(UniversalFlatEntity::FieldMetadata(field)) = &create.flat_entity else {
            continue;
        };

        if field.field_type.is_relation_or_morph() {
            continue;
        }

        let Some((object_position, _)) = object_positions
            .iter()
            .find(|(_, identifier)| identifier == &field.object_metadata_universal_identifier)
        else {
            continue;
        };

        folds.push((
            *object_position,
            position,
            (**field).clone(),
            create.id.clone(),
        ));
    }

    let removals: std::collections::HashSet<usize> =
        folds.iter().map(|(_, position, _, _)| *position).collect();

    for (object_position, _, field, field_id) in folds {
        let UniversalAction::Create(object_create) = &mut actions[object_position] else {
            continue;
        };

        if let Some(id) = field_id {
            object_create
                .field_id_by_universal_identifier
                .get_or_insert_with(Default::default)
                .insert(field.universal_identifier.clone(), id);
        }

        object_create.universal_flat_field_metadatas.push(field);
    }

    let kept: Vec<crate::metadata::actions::UniversalAction> = actions
        .iter()
        .enumerate()
        .filter(|(position, _)| !removals.contains(position))
        .map(|(_, action)| action.clone())
        .collect();

    actions.clone_from(&kept);
}

#[cfg(test)]
mod custom_object_field_naming_tests {
    use super::*;
    use crate::metadata::actions::UniversalAction;
    use crate::metadata::actions::UniversalCreateAction;

    fn applications() -> ResolvedApplications {
        ResolvedApplications {
            custom_universal_identifier: Uuid::new_v4().to_string(),
            standard_universal_identifier: TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER
                .to_string(),
            custom_id: Uuid::new_v4(),
        }
    }

    fn add_object(
        maps: &mut FlatWorkspaceMaps,
        apps: &ResolvedApplications,
        id: Uuid,
        universal: &str,
        singular: &str,
        plural: &str,
    ) {
        maps.object_metadata_maps.add(
            id.to_string(),
            FlatObjectMetadata {
                id,
                universal_identifier: universal.to_string(),
                application_id: apps.custom_id,
                name_singular: singular.to_string(),
                name_plural: plural.to_string(),
                label_singular: capitalize(singular),
                label_plural: capitalize(plural),
                is_active: true,
                ..Default::default()
            },
            universal.to_string(),
            apps.custom_universal_identifier.clone(),
        );
    }

    fn relation_input(
        source_id: Uuid,
        target_id: Uuid,
        relation_type: &str,
        target_field_label: &str,
    ) -> Value {
        json!({
            "field": {
                "objectMetadataId": source_id.to_string(),
                "name": "targetProbe",
                "label": "Probe",
                "type": "RELATION",
                "relationCreationPayload": {
                    "targetObjectMetadataId": target_id.to_string(),
                    "type": relation_type,
                    "targetFieldLabel": target_field_label
                }
            }
        })
    }

    #[test]
    fn many_to_one_inverse_uses_the_source_object_plural_and_keeps_the_supplied_label_case() {
        let apps = applications();
        let mut maps = FlatWorkspaceMaps::default();
        let note_target_id = Uuid::new_v4();
        let probe_id = Uuid::new_v4();
        add_object(
            &mut maps,
            &apps,
            note_target_id,
            "note-target-universal",
            "noteTarget",
            "noteTargets",
        );
        add_object(
            &mut maps,
            &apps,
            probe_id,
            "probe-universal",
            "probe",
            "probes",
        );

        let transpilation = transpile_create_field(
            &relation_input(
                note_target_id,
                probe_id,
                "MANY_TO_ONE",
                "Note targets on the probe side",
            ),
            &maps,
            &apps,
        )
        .expect("relation field transpiles");

        let inverse = transpilation
            .inverse
            .expect("the relation target carries an inverse field");

        assert_eq!(
            inverse.object_metadata_universal_identifier,
            "probe-universal"
        );
        assert_eq!(inverse.name, "noteTargets");
        assert_eq!(inverse.label, "Note targets on the probe side");
        assert_eq!(
            inverse
                .relation_target_object_metadata_universal_identifier
                .as_deref(),
            Some("note-target-universal")
        );
        assert_eq!(
            transpilation
                .field
                .relation_target_object_metadata_universal_identifier
                .as_deref(),
            Some("probe-universal")
        );
        assert_eq!(
            transpilation
                .field
                .universal_settings
                .as_ref()
                .and_then(|settings| settings.get("joinColumnName"))
                .and_then(Value::as_str),
            Some("targetProbeId")
        );
        assert_eq!(
            inverse
                .universal_settings
                .as_ref()
                .and_then(|settings| settings.get("relationType"))
                .and_then(Value::as_str),
            Some("ONE_TO_MANY")
        );
    }

    #[test]
    fn one_to_many_inverse_uses_the_source_object_singular() {
        let apps = applications();
        let mut maps = FlatWorkspaceMaps::default();
        let task_target_id = Uuid::new_v4();
        let probe_id = Uuid::new_v4();
        add_object(
            &mut maps,
            &apps,
            task_target_id,
            "task-target-universal",
            "taskTarget",
            "taskTargets",
        );
        add_object(
            &mut maps,
            &apps,
            probe_id,
            "probe-universal",
            "probe",
            "probes",
        );

        let transpilation = transpile_create_field(
            &relation_input(probe_id, task_target_id, "ONE_TO_MANY", "Probes"),
            &maps,
            &apps,
        )
        .expect("relation field transpiles");

        let inverse = transpilation
            .inverse
            .expect("the relation target carries an inverse field");

        assert_eq!(
            inverse.object_metadata_universal_identifier,
            "task-target-universal"
        );
        assert_eq!(inverse.name, "probe");
        assert_eq!(inverse.label, "Probes");
        assert_eq!(
            inverse
                .universal_settings
                .as_ref()
                .and_then(|settings| settings.get("relationType"))
                .and_then(Value::as_str),
            Some("MANY_TO_ONE")
        );
    }

    #[test]
    fn inverse_names_keep_the_camel_case_boundaries_of_the_metadata_names() {
        let apps = applications();
        let mut maps = FlatWorkspaceMaps::default();
        let chat_id = Uuid::new_v4();
        let probe_id = Uuid::new_v4();
        add_object(
            &mut maps,
            &apps,
            chat_id,
            "chat-thread-target-universal",
            "agentChatThreadTarget",
            "agentChatThreadTargets",
        );
        add_object(
            &mut maps,
            &apps,
            probe_id,
            "probe-universal",
            "probe",
            "probes",
        );

        let transpilation = transpile_create_field(
            &relation_input(chat_id, probe_id, "MANY_TO_ONE", "Chats"),
            &maps,
            &apps,
        )
        .expect("relation field transpiles");

        let inverse = transpilation.inverse.expect("inverse field");

        assert_eq!(inverse.name, "agentChatThreadTargets");
        assert_eq!(inverse.label, "Chats");
    }

    #[test]
    fn inverse_names_fall_back_to_the_label_when_the_metadata_name_is_not_a_field_name() {
        let apps = applications();
        let mut maps = FlatWorkspaceMaps::default();
        let source_id = Uuid::new_v4();
        let probe_id = Uuid::new_v4();
        add_object(
            &mut maps,
            &apps,
            source_id,
            "source-object-universal",
            "3dPrinter",
            "3dPrinters",
        );
        add_object(
            &mut maps,
            &apps,
            probe_id,
            "probe-universal",
            "probe",
            "probes",
        );

        let transpilation = transpile_create_field(
            &relation_input(source_id, probe_id, "MANY_TO_ONE", "Printers"),
            &maps,
            &apps,
        )
        .expect("relation field transpiles");

        assert_eq!(
            transpilation.inverse.expect("inverse field").name,
            "printers"
        );
    }

    fn object_create_batch(apps: &ResolvedApplications) -> (Vec<UniversalAction>, String) {
        object_create_batch_from(
            apps,
            json!({
                "nameSingular": "probe",
                "namePlural": "probes",
                "labelSingular": "Probe",
                "labelPlural": "Probes"
            }),
        )
    }

    fn object_create_batch_from(
        apps: &ResolvedApplications,
        object: Value,
    ) -> (Vec<UniversalAction>, String) {
        let transpilation = transpile_create_object(&json!({ "object": object }), apps)
            .expect("custom object transpiles");

        let object_universal_identifier = transpilation.entity.universal_identifier.clone();

        let mut actions = vec![UniversalAction::Create(UniversalCreateAction {
            metadata_name: MetadataName::ObjectMetadata,
            flat_entity: Some(UniversalFlatEntity::ObjectMetadata(Box::new(
                transpilation.entity,
            ))),
            ..UniversalCreateAction::default()
        })];

        if let Some(name_field) = transpilation.name_field {
            actions.push(UniversalAction::Create(UniversalCreateAction {
                metadata_name: MetadataName::FieldMetadata,
                flat_entity: Some(UniversalFlatEntity::FieldMetadata(Box::new(name_field))),
                ..UniversalCreateAction::default()
            }));
        }

        (actions, object_universal_identifier)
    }

    fn folded_fields(actions: &[UniversalAction]) -> Vec<UniversalFlatFieldMetadata> {
        let mut folded = Vec::new();

        for action in actions {
            let UniversalAction::Create(create) = action else {
                continue;
            };

            if create.metadata_name != MetadataName::ObjectMetadata {
                continue;
            }

            folded.extend(create.universal_flat_field_metadatas.iter().cloned());
        }

        folded
    }

    #[test]
    fn a_new_custom_object_carries_the_reserved_system_fields_in_reference_order() {
        let apps = applications();
        let (mut actions, object_universal_identifier) = object_create_batch(&apps);

        normalize_create_action_entities(&mut actions);

        let fields = folded_fields(&actions);
        let names: Vec<&str> = fields.iter().map(|field| field.name.as_str()).collect();

        assert_eq!(
            names,
            vec![
                "name",
                "id",
                "createdAt",
                "updatedAt",
                "deletedAt",
                "createdBy",
                "updatedBy",
                "position",
                "searchVector"
            ]
        );
        assert!(
            fields
                .iter()
                .all(|field| field.object_metadata_universal_identifier
                    == object_universal_identifier)
        );
        assert_eq!(
            fields
                .iter()
                .map(|field| field.field_type)
                .collect::<Vec<FieldMetadataType>>(),
            vec![
                FieldMetadataType::Text,
                FieldMetadataType::Uuid,
                FieldMetadataType::DateTime,
                FieldMetadataType::DateTime,
                FieldMetadataType::DateTime,
                FieldMetadataType::Actor,
                FieldMetadataType::Actor,
                FieldMetadataType::Position,
                FieldMetadataType::TsVector,
            ]
        );
        assert_eq!(
            fields
                .iter()
                .map(|field| field.is_nullable)
                .collect::<Vec<bool>>(),
            vec![true, false, false, false, true, false, false, false, true]
        );
        assert_eq!(
            fields
                .iter()
                .map(|field| field.is_unique)
                .collect::<Vec<bool>>(),
            vec![false; 9]
        );
        assert_eq!(
            fields
                .iter()
                .map(|field| field.is_audit_logged)
                .collect::<Vec<bool>>(),
            vec![true, true, true, true, true, true, true, false, true]
        );
        assert_eq!(
            fields
                .iter()
                .skip(1)
                .map(|field| (field.name.as_str(), field.label.as_str(), field.is_system))
                .collect::<Vec<(&str, &str, bool)>>(),
            vec![
                ("id", "ID", true),
                ("createdAt", "Creation date", true),
                ("updatedAt", "Updated at", true),
                ("deletedAt", "Deleted at", true),
                ("createdBy", "Created by", true),
                ("updatedBy", "Updated by", true),
                ("position", "Position", true),
                ("searchVector", "Search vector", true),
            ]
        );
        assert_eq!(
            fields
                .iter()
                .filter_map(|field| field.default_value.as_ref())
                .map(|value| value.to_string())
                .collect::<Vec<String>>(),
            vec![
                "\"uuid\"".to_string(),
                "\"now\"".to_string(),
                "\"now\"".to_string(),
                "{\"name\":\"''\",\"source\":\"'MANUAL'\"}".to_string(),
                "{\"name\":\"''\",\"source\":\"'MANUAL'\"}".to_string(),
                "0".to_string(),
            ]
        );
        assert!(fields
            .iter()
            .skip(1)
            .all(|field| field.is_active && field.is_system_side_effect && !field.is_ui_editable));
        assert_eq!(fields[0].name, "name");
        assert_eq!(fields[0].label, "Name");
    }

    #[test]
    fn the_search_field_identifier_reproduces_the_reference_pair() {
        assert_eq!(
            search_field_universal_identifier(
                "a9a498ba-1890-4c8f-9899-fcbd305fe99d",
                "ecc9a361-c142-514f-b722-3630127c8ad3"
            ),
            "27b2120d-98b3-5389-96df-43e413e8e2e6",
            "the reference's probe object links its name field through this exact universalIdentifier"
        );
    }

    #[test]
    fn the_search_vector_index_name_reproduces_the_reference_pair() {
        assert_eq!(
            generate_object_deterministic_index_name(
                "probe",
                "a9a498ba-1890-4c8f-9899-fcbd305fe99d",
                &["searchVector"],
                false,
                None
            ),
            "IDX_dc40dda0466bb954260f5380eba",
            "the reference's custom _probe table carries this exact GIN index name"
        );
        assert_eq!(
            generate_object_deterministic_index_name(
                "person",
                TWENTY_STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER,
                &["searchVector"],
                false,
                None
            ),
            "IDX_bbd7aec1976fc684a0a5e4816c9",
            "the standard application hashes its unprefixed table name, the same index the reference seed ships"
        );
    }

    #[test]
    fn the_search_vector_index_identifier_is_keyed_by_object_and_generated_name() {
        assert_eq!(
            index_universal_identifier(
                "a9a498ba-1890-4c8f-9899-fcbd305fe99d",
                "2dc3a119-45b4-48a9-ae67-f0ce1974ab67",
                "IDX_dc40dda0466bb954260f5380eba"
            ),
            "9e42943c-c84d-586c-bdef-ed34fb6502aa",
            "upstream keys an index by object universalIdentifier plus the generated name in the index namespace"
        );
        assert_ne!(
            index_universal_identifier(
                "a9a498ba-1890-4c8f-9899-fcbd305fe99d",
                "2dc3a119-45b4-48a9-ae67-f0ce1974ab67",
                "IDX_dc40dda0466bb954260f5380eba"
            ),
            search_field_universal_identifier(
                "a9a498ba-1890-4c8f-9899-fcbd305fe99d",
                "2dc3a119-45b4-48a9-ae67-f0ce1974ab67"
            ),
            "the index namespace is not the search field namespace"
        );
    }

    #[test]
    fn a_created_custom_object_seeds_one_gin_index_over_its_search_vector_field() {
        let apps = applications();
        let (mut actions, object_universal_identifier) = object_create_batch(&apps);

        normalize_create_action_entities(&mut actions);

        let index_creates: Vec<&UniversalCreateAction> = actions
            .iter()
            .filter_map(|action| match action {
                UniversalAction::Create(create) => {
                    (create.metadata_name == MetadataName::Index).then_some(create)
                }
                _ => None,
            })
            .collect();

        assert_eq!(
            index_creates.len(),
            1,
            "the created object gains exactly one index create action"
        );

        let seeded = index_creates[0]
            .flat_entity
            .as_ref()
            .and_then(|entity| match entity {
                UniversalFlatEntity::IndexMetadata(index) => Some(index),
                _ => None,
            })
            .expect("the seeded action carries an index entity");

        let search_vector_identifier = field_universal_identifier(
            &apps.custom_universal_identifier,
            &object_universal_identifier,
            "searchVector",
        );

        assert_eq!(
            seeded.name,
            generate_object_deterministic_index_name(
                "probe",
                &apps.custom_universal_identifier,
                &["searchVector"],
                false,
                None
            ),
            "the seeded index is named the way the reference names the same index"
        );
        assert_eq!(seeded.index_type, IndexType::Gin);
        assert!(!seeded.is_unique, "the search index is a plain GIN index");
        assert!(
            seeded.index_where_clause.is_none(),
            "the reference's searchVector index is not partial"
        );
        assert!(seeded.is_system_side_effect);
        assert_eq!(
            seeded.object_metadata_universal_identifier,
            object_universal_identifier
        );
        assert_eq!(seeded.universal_flat_index_field_metadatas.len(), 1);

        let index_field = &seeded.universal_flat_index_field_metadatas[0];

        assert_eq!(index_field.order, 0);
        assert_eq!(index_field.sub_field_name, None);
        assert_eq!(
            index_field.field_metadata_universal_identifier, search_vector_identifier,
            "the single indexed column is the object's own searchVector field"
        );
        assert_eq!(
            index_field.index_metadata_universal_identifier,
            seeded.universal_identifier
        );
        assert_eq!(
            seeded.universal_identifier,
            index_universal_identifier(
                &apps.custom_universal_identifier,
                &object_universal_identifier,
                &seeded.name
            ),
            "the index is keyed by the object and its generated name, the way the reference keys it"
        );
    }

    #[test]
    fn an_object_labelled_by_its_id_field_seeds_no_search_vector_index() {
        let apps = applications();
        let (mut actions, _) = object_create_batch_from(
            &apps,
            json!({
                "nameSingular": "link",
                "namePlural": "links",
                "labelSingular": "Link",
                "labelPlural": "Links",
                "skipNameField": true
            }),
        );

        normalize_create_action_entities(&mut actions);

        let index_creates = actions
            .iter()
            .filter(|action| {
                matches!(
                    action,
                    UniversalAction::Create(create) if create.metadata_name == MetadataName::Index
                )
            })
            .count();

        assert_eq!(
            index_creates, 0,
            "an object with no search field row gets no searchVector index either"
        );
    }

    #[test]
    fn a_created_custom_object_seeds_one_search_field_row_for_its_label_identifier() {
        let apps = applications();
        let (mut actions, object_universal_identifier) = object_create_batch(&apps);

        normalize_create_action_entities(&mut actions);

        let search_creates: Vec<&UniversalCreateAction> = actions
            .iter()
            .filter_map(|action| match action {
                UniversalAction::Create(create) => {
                    (create.metadata_name == MetadataName::SearchFieldMetadata).then_some(create)
                }
                _ => None,
            })
            .collect();

        assert_eq!(
            search_creates.len(),
            1,
            "the created object gains exactly one searchFieldMetadata create action"
        );

        let seeded = search_creates[0]
            .flat_entity
            .as_ref()
            .and_then(|entity| match entity {
                UniversalFlatEntity::SearchFieldMetadata(search_field) => Some(search_field),
                _ => None,
            })
            .expect("the seeded action carries a search field entity");

        let name_field_identifier = field_universal_identifier(
            &apps.custom_universal_identifier,
            &object_universal_identifier,
            "name",
        );
        let search_vector_identifier = field_universal_identifier(
            &apps.custom_universal_identifier,
            &object_universal_identifier,
            "searchVector",
        );

        assert_eq!(
            seeded.object_metadata_universal_identifier,
            object_universal_identifier
        );
        assert_eq!(
            seeded.field_metadata_universal_identifier, name_field_identifier,
            "the row links the label identifier field, as the reference's row links name"
        );
        assert_eq!(
            seeded.ts_vector_field_metadata_universal_identifier, search_vector_identifier,
            "the row points at the object's searchVector field"
        );
        assert_eq!(
            seeded.position, 0.0,
            "the label identifier sits at position 0"
        );
        assert!(seeded.is_system_side_effect);
        assert_eq!(
            seeded.universal_identifier,
            search_field_universal_identifier(
                &apps.custom_universal_identifier,
                &name_field_identifier
            ),
            "the row is keyed by the field it makes searchable, the way the reference keys it"
        );

        let rebuilds = actions
            .iter()
            .filter(|action| {
                matches!(
                    action,
                    UniversalAction::Update(update)
                        if update.metadata_name == MetadataName::FieldMetadata
                            && update.universal_identifier == search_vector_identifier
                            && update.rebuild_search_vector == Some(true)
                )
            })
            .count();

        assert_eq!(
            rebuilds, 1,
            "the searchVector column is rebuilt once the search field row exists"
        );
    }

    #[test]
    fn an_object_labelled_by_its_id_field_seeds_no_search_field_row() {
        let apps = applications();
        let (mut actions, _) = object_create_batch_from(
            &apps,
            json!({
                "nameSingular": "link",
                "namePlural": "links",
                "labelSingular": "Link",
                "labelPlural": "Links",
                "skipNameField": true
            }),
        );

        normalize_create_action_entities(&mut actions);

        let search_creates = actions
            .iter()
            .filter(|action| {
                matches!(
                    action,
                    UniversalAction::Create(create)
                        if create.metadata_name == MetadataName::SearchFieldMetadata
                )
            })
            .count();

        assert_eq!(
            search_creates, 0,
            "the reference skips the search field row when the label identifier is the id field"
        );
    }

    #[test]
    fn reserved_field_seeding_leaves_a_field_the_caller_already_named_alone() {
        let apps = applications();
        let (mut actions, object_universal_identifier) = object_create_batch(&apps);

        actions.push(UniversalAction::Create(UniversalCreateAction {
            metadata_name: MetadataName::FieldMetadata,
            flat_entity: Some(UniversalFlatEntity::FieldMetadata(Box::new(
                UniversalFlatFieldMetadata {
                    universal_identifier: field_universal_identifier(
                        &apps.custom_universal_identifier,
                        &object_universal_identifier,
                        "createdAt",
                    ),
                    application_universal_identifier: apps.custom_universal_identifier.clone(),
                    object_metadata_universal_identifier: object_universal_identifier.clone(),
                    field_type: FieldMetadataType::DateTime,
                    name: "createdAt".to_string(),
                    label: "Added".to_string(),
                    ..UniversalFlatFieldMetadata::default()
                },
            ))),
            id: Some(Uuid::new_v4().to_string()),
            ..UniversalCreateAction::default()
        }));

        normalize_create_action_entities(&mut actions);

        let fields = folded_fields(&actions);
        let created_at: Vec<&UniversalFlatFieldMetadata> = fields
            .iter()
            .filter(|field| field.name == "createdAt")
            .collect();

        assert_eq!(created_at.len(), 1);
        assert_eq!(created_at[0].label, "Added");
        assert_eq!(
            fields
                .iter()
                .filter(|field| field.name == "updatedAt")
                .count(),
            1
        );
        assert_eq!(fields.len(), 9);
    }

    #[test]
    fn a_skip_name_field_object_seeds_one_id_row_at_the_label_identifier() {
        let apps = applications();
        let (mut actions, object_universal_identifier) = object_create_batch_from(
            &apps,
            json!({
                "nameSingular": "rocket",
                "namePlural": "rockets",
                "labelSingular": "Rocket",
                "labelPlural": "Rockets",
                "skipNameField": true
            }),
        );

        normalize_create_action_entities(&mut actions);

        let fields = folded_fields(&actions);
        let mut names: Vec<&str> = fields.iter().map(|field| field.name.as_str()).collect();
        names.sort_unstable();
        let mut unique = names.clone();
        unique.dedup();

        assert_eq!(names.len(), 8, "eight reserved fields and no name field");
        assert_eq!(names, unique, "one field row per name");
        assert_eq!(fields.iter().filter(|field| field.name == "id").count(), 1);
        assert!(
            !names.contains(&"name"),
            "the seed adds the eight reserved names, not a name field"
        );

        let seeded = fields
            .iter()
            .find(|field| field.name == "id")
            .expect("the seeded id row");

        assert_eq!(seeded.field_type, FieldMetadataType::Uuid);
        assert!(!seeded.is_nullable);
        assert_eq!(
            seeded.object_metadata_universal_identifier,
            object_universal_identifier
        );

        let label_identifier = actions
            .iter()
            .filter_map(|action| {
                let UniversalAction::Create(create) = action else {
                    return None;
                };

                if create.metadata_name != MetadataName::ObjectMetadata {
                    return None;
                }

                let Some(UniversalFlatEntity::ObjectMetadata(object)) = &create.flat_entity else {
                    return None;
                };

                Some(
                    object
                        .label_identifier_field_metadata_universal_identifier
                        .clone(),
                )
            })
            .next()
            .flatten()
            .expect("the transpiled object carries a label identifier");

        assert_eq!(
            label_identifier, seeded.universal_identifier,
            "the label identifier resolves to the seeded id row, not to a missing name row"
        );
    }

    #[test]
    fn an_id_field_the_caller_already_created_is_not_seeded_again() {
        let apps = applications();
        let (mut actions, object_universal_identifier) = object_create_batch_from(
            &apps,
            json!({
                "nameSingular": "rocket",
                "namePlural": "rockets",
                "labelSingular": "Rocket",
                "labelPlural": "Rockets",
                "skipNameField": true
            }),
        );

        actions.push(UniversalAction::Create(UniversalCreateAction {
            metadata_name: MetadataName::FieldMetadata,
            flat_entity: Some(UniversalFlatEntity::FieldMetadata(Box::new(
                UniversalFlatFieldMetadata {
                    universal_identifier: field_universal_identifier(
                        &apps.custom_universal_identifier,
                        &object_universal_identifier,
                        "id",
                    ),
                    application_universal_identifier: apps.custom_universal_identifier.clone(),
                    object_metadata_universal_identifier: object_universal_identifier.clone(),
                    field_type: FieldMetadataType::Uuid,
                    name: "id".to_string(),
                    label: "Identifier".to_string(),
                    ..UniversalFlatFieldMetadata::default()
                },
            ))),
            id: Some(Uuid::new_v4().to_string()),
            ..UniversalCreateAction::default()
        }));

        normalize_create_action_entities(&mut actions);

        let fields = folded_fields(&actions);
        let id_rows: Vec<&UniversalFlatFieldMetadata> =
            fields.iter().filter(|field| field.name == "id").collect();

        assert_eq!(
            id_rows.len(),
            1,
            "the caller's id row survives without a second one"
        );
        assert_eq!(id_rows[0].label, "Identifier");
        assert_eq!(fields.len(), 8);
        assert_eq!(
            fields.iter().filter(|field| field.is_unique).count(),
            0,
            "no seeded field is marked unique"
        );
    }
}

#[cfg(test)]
mod db_tests {
    use nudge_core::NodeEnv;
    use uuid::Uuid;

    use super::*;
    use crate::metadata::api::graphql::parse_request;
    use crate::metadata::api::graphql::select_operation;
    use crate::metadata::api::graphql::FieldSelection;
    use crate::metadata::api::graphql::GraphqlRequestBody;
    use crate::metadata::api::handlers::dispatch;
    use crate::metadata::api::handlers::ResponsePayload;
    use crate::state::AppState;
    use base64::Engine;

    static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn test_config(pg_database_url: String) -> nudge_core::Config {
        nudge_core::Config {
            node_env: NodeEnv::Test,
            node_port: 3999,
            server_url: "http://localhost:3999".to_string(),
            pg_database_url,
            pg_pool_max_connections: 4,
            redis_url: std::env::var("TEST_METADATA_REDIS_URL")
                .unwrap_or_else(|_| "redis://127.0.0.1:6399".to_string()),
            redis_cache_prefix: String::new(),
            app_secret: "integration-test-secret".to_string(),
            encryption_key: None,
            // Same adoption as `handlers::tests::auth_config`: a parity database's current
            // `core."signingKey"` row is wrapped by whichever APP_SECRET booted that server first,
            // and the key loader refuses rather than rotating. The canonical harness exports no
            // APP_SECRET, so this stays `None` there and a fresh database self-provisions its key.
            fallback_encryption_key: std::env::var("APP_SECRET").ok(),
            access_token_expires_in_secs: 1800,
            refresh_token_expires_in_secs: 3600,
            login_token_expires_in_secs: 900,
            workspace_agnostic_token_expires_in_secs: 1800,
            refresh_token_reuse_grace_period_secs: 60,
            frontend_url: "http://localhost:3999".to_string(),
            auth_cookie_same_site: "lax".to_string(),
            auth_cookie_allowed_origins: String::new(),
            session_absolute_lifetime_secs: 3600,
            session_idle_timeout_secs: 3600,
            is_cloudflare_geolocation_enabled: false,
            workspace_schema_ddl_locked: false,
            search_ilike_fallback_timeout_ms: 2000,
            allow_requests_to_twenty_icons: true,
            file_token_expires_in_secs: 86400,
            storage_local_path: ".local-storage".into(),
            api_rate_limiting_short_ttl_in_ms: 1000,
            api_rate_limiting_short_limit: 100,
            api_rate_limiting_long_ttl_in_ms: 60000,
            api_rate_limiting_long_limit: 100,
            application_api_rate_limiting_ttl_in_ms: 60_000,
            application_api_rate_limiting_limit: 500,
        }
    }

    async fn test_state(url: &str) -> AppState {
        let state = AppState::connect(&test_config(url.to_string()))
            .await
            .expect("connecting the test state");

        crate::workspace_migrations::ddl::test_support::migrate_core(url)
            .await
            .expect("running core migrations");

        state
    }

    async fn create_workspace(state: &AppState) -> (Uuid, String) {
        let workspace_id = Uuid::new_v4();
        let application_id = Uuid::new_v4();
        let application_universal_identifier = Uuid::new_v4().to_string();
        let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
        let role_id = Uuid::new_v4();
        let subdomain = format!("api-{}", &Uuid::new_v4().simple().to_string()[..10]);

        let mut transaction = state.core_pool.begin().await.expect("fixture tx");

        sqlx::query(
            "INSERT INTO core.\"workspace\" \
             (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
              \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
             VALUES ($1, 'API Test', $2, 'PENDING_CREATION', $3, $4, true, $5)",
        )
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(&subdomain)
        .bind(application_id)
        .bind(&schema_name)
        .execute(&mut *transaction)
        .await
        .expect("inserting the workspace");

        sqlx::query(
            "INSERT INTO core.\"application\" \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \
              \"workspaceId\") \
             VALUES ($1, $2, 'API Test Application', 'LOCAL', 'INSTALLED', '', $3)",
        )
        .bind(application_id)
        .bind(
            Uuid::parse_str(&application_universal_identifier)
                .expect("application universal identifier is a uuid"),
        )
        .bind(workspace_id)
        .execute(&mut *transaction)
        .await
        .expect("inserting the application");

        sqlx::query(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Member', $3, $4)",
        )
        .bind(role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(&mut *transaction)
        .await
        .expect("inserting the default role");

        sqlx::query(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Admin', $3, $4)",
        )
        .bind(Uuid::new_v4())
        .bind(
            Uuid::parse_str(crate::standard_application::STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER)
                .expect("standard admin role identifier"),
        )
        .bind(application_id)
        .bind(workspace_id)
        .execute(&mut *transaction)
        .await
        .expect("inserting the standard admin role");

        sqlx::query(
            "UPDATE core.\"workspace\" SET \"activationStatus\" = 'CREATED', \
             \"defaultRoleId\" = $2 WHERE id = $1",
        )
        .bind(workspace_id)
        .bind(role_id)
        .execute(&mut *transaction)
        .await
        .expect("activating the workspace");

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "CREATE SCHEMA IF NOT EXISTS \"{schema_name}\""
        )))
        .execute(&mut *transaction)
        .await
        .expect("creating the workspace schema");

        transaction.commit().await.expect("committing the fixture");

        (workspace_id, schema_name)
    }

    fn selection(name: &str, input: Value) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: vec![("input".to_string(), input)],
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    fn selection_with_arguments(name: &str, arguments: Vec<(&str, Value)>) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: arguments
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    #[test]
    fn projection_renders_integral_floats_as_json_numbers() {
        let leaf = |name: &str| FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        };
        let nested = FieldSelection {
            name: String::from("indexFieldMetadataList"),
            selection: vec![leaf("__typename"), leaf("order")],
            ..leaf("indexFieldMetadataList")
        };
        let base = json!({
            "__typename": "Index",
            "position": 499.0,
            "halfStep": 7.5,
            "count": 3,
            "indexFieldMetadataList": [
                { "__typename": "IndexField", "order": 1.0, "name": "idx_a" }
            ],
        });

        let projected = project(
            &base,
            &[
                leaf("__typename"),
                leaf("position"),
                leaf("halfStep"),
                leaf("count"),
                nested,
                leaf("absent"),
            ],
        );

        assert_eq!(projected["__typename"], json!("Index"));
        assert_eq!(projected["position"], json!(499));
        assert_eq!(projected["halfStep"], json!(7.5));
        assert_eq!(projected["count"], json!(3));
        assert_eq!(projected["indexFieldMetadataList"][0]["order"], json!(1));
        assert_eq!(projected["absent"], Value::Null);
    }

    #[test]
    fn project_skips_member_fragments_the_union_typename_does_not_match() {
        let leaf = |name: &str| FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        };
        let member = |name: &str, condition: &str| FieldSelection {
            type_condition: Some(condition.to_string()),
            ..leaf(name)
        };
        let base = json!({
            "configurationType": "BAR_CHART",
            "layout": "VERTICAL",
            "url": "https://leaked.invalid"
        });

        let projected = project(
            &base,
            &[
                leaf("__typename"),
                member("configurationType", "BarChartConfiguration"),
                member("layout", "BarChartConfiguration"),
                member("url", "IframeConfiguration"),
            ],
        );

        assert_eq!(
            projected,
            json!({
                "__typename": "BarChartConfiguration",
                "configurationType": "BAR_CHART",
                "layout": "VERTICAL"
            }),
            "the member name comes from the discriminator, so the stored node keeps no __typename"
        );

        let unknown = project(
            &json!({ "body": "text" }),
            &[
                leaf("__typename"),
                member("body", "ViewConfiguration"),
                leaf("other"),
            ],
        );
        assert_eq!(
            unknown,
            json!({ "__typename": null, "body": "text", "other": null }),
            "a node with no union discriminator keeps every selected field"
        );
    }

    async fn run_operation(
        state: &AppState,
        workspace_id: Uuid,
        name: &str,
        input: Value,
    ) -> ResponsePayload {
        let selection = selection(name, input);
        let variables = json!({});

        let ctx = OperationContext {
            state,
            workspace_id,
            auth: None,
            selection: &selection,
            variables: &variables,
            is_query: false,
        };

        dispatch(&ctx).await
    }

    async fn run_query(state: &AppState, workspace_id: Uuid, query: &str) -> ResponsePayload {
        run_query_with_variables(state, workspace_id, query, json!({})).await
    }

    async fn run_query_with_variables(
        state: &AppState,
        workspace_id: Uuid,
        query: &str,
        variables: Value,
    ) -> ResponsePayload {
        run_query_with_auth(state, workspace_id, query, variables, None).await
    }

    async fn run_query_with_auth(
        state: &AppState,
        workspace_id: Uuid,
        query: &str,
        variables: Value,
        auth: Option<&crate::auth::middleware::AuthContext>,
    ) -> ResponsePayload {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(variables),
            extensions: None,
        })
        .expect("parsing the metadata query");
        let selected = select_operation(&request).expect("selecting the metadata query");
        let ctx = OperationContext {
            state,
            workspace_id,
            auth,
            selection: &selected.field,
            variables: &request.variables,
            is_query: true,
        };

        dispatch(&ctx).await
    }

    async fn run_query_with_variables_and_auth(
        state: &AppState,
        workspace_id: Uuid,
        query: &str,
        variables: Value,
        auth: Option<&crate::auth::middleware::AuthContext>,
    ) -> ResponsePayload {
        let request = parse_request(GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(variables),
            extensions: None,
        })
        .expect("parsing the metadata query");
        let selected = select_operation(&request).expect("selecting the metadata query");
        let ctx = OperationContext {
            state,
            workspace_id,
            auth,
            selection: &selected.field,
            variables: &request.variables,
            is_query: selected.kind == crate::metadata::api::graphql::OperationKind::Query,
        };

        dispatch(&ctx).await
    }

    async fn current_user_status(
        state: &AppState,
        workspace_id: Uuid,
        user_id: Uuid,
        user_workspace_id: Uuid,
    ) -> Value {
        let request = parse_request(GraphqlRequestBody {
            query: Some("query { currentUser { id onboardingStatus } }".to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        })
        .expect("parsing the current-user query");
        let selected = select_operation(&request).expect("selecting the current-user query");
        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: Some("sso".to_string()),
            application: None,
            is_impersonating: false,
        };
        let ctx = OperationContext {
            state,
            workspace_id,
            auth: Some(&auth),
            selection: &selected.field,
            variables: &request.variables,
            is_query: true,
        };
        let payload = dispatch(&ctx).await;

        assert!(
            payload.errors.is_empty(),
            "current-user query errors: {:?}",
            payload.errors
        );
        payload.data.expect("current-user response")["currentUser"].clone()
    }

    async fn view_fixture(
        state: &AppState,
        workspace_id: Uuid,
        object_name: &str,
    ) -> (Uuid, Uuid, Uuid) {
        let application_id: (Uuid,) =
            sqlx::query_as("SELECT id FROM core.\"application\" WHERE \"workspaceId\" = $1")
                .bind(workspace_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("reading the fixture application");
        let object_id = Uuid::new_v4();
        let field_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"objectMetadata\" \
             (id, \"universalIdentifier\", \"nameSingular\", \"namePlural\", \
              \"labelSingular\", \"labelPlural\", \"targetTableName\", \"workspaceId\", \
              \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(object_id)
        .bind(object_id)
        .bind(object_name)
        .bind(format!("{object_name}s"))
        .bind(object_name)
        .bind(format!("{object_name}s"))
        .bind(format!("_{object_name}"))
        .bind(workspace_id)
        .bind(application_id.0)
        .execute(&state.core_pool)
        .await
        .expect("inserting the fixture object");

        sqlx::query(
            "INSERT INTO core.\"fieldMetadata\" \
             (id, \"objectMetadataId\", type, name, label, \"workspaceId\", \
              \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, 'TEXT', 'name', 'Name', $3, $4, $5)",
        )
        .bind(field_id)
        .bind(object_id)
        .bind(workspace_id)
        .bind(field_id)
        .bind(application_id.0)
        .execute(&state.core_pool)
        .await
        .expect("inserting the fixture field");

        (application_id.0, object_id, field_id)
    }

    struct ViewSeed<'a> {
        id: Uuid,
        name: &'a str,
        key: Option<&'a str>,
        position: f64,
        created_at: chrono::DateTime<chrono::Utc>,
        deleted: bool,
    }

    struct ViewFieldSeed {
        field_id: Uuid,
        view_id: Uuid,
        id: Uuid,
        position: f64,
        deleted: bool,
    }

    async fn insert_view(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        object_id: Uuid,
        seed: ViewSeed<'_>,
    ) {
        let ViewSeed {
            id,
            name,
            key,
            position,
            created_at,
            deleted,
        } = seed;
        sqlx::query(
            "INSERT INTO core.\"view\" \
             (id, \"universalIdentifier\", name, \"objectMetadataId\", type, key, icon, \
              position, \"workspaceId\", \"applicationId\", \"createdAt\", \"deletedAt\") \
             VALUES ($1, $2, $3, $4, 'TABLE', $5::core.view_key_enum, 'IconList', $6, \
                     $7, $8, $9, CASE WHEN $10 THEN now() ELSE NULL END)",
        )
        .bind(id)
        .bind(id)
        .bind(name)
        .bind(object_id)
        .bind(key)
        .bind(position)
        .bind(workspace_id)
        .bind(application_id)
        .bind(created_at)
        .bind(deleted)
        .execute(&state.core_pool)
        .await
        .expect("inserting the fixture view");
    }

    struct ViewFilterSeed {
        field_id: Uuid,
        view_id: Uuid,
        id: Uuid,
        operand: &'static str,
        value: Value,
        position: f64,
        deleted: bool,
    }

    struct ViewSortSeed {
        field_id: Uuid,
        view_id: Uuid,
        id: Uuid,
        direction: &'static str,
        deleted: bool,
    }

    async fn insert_view_filter(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        seed: ViewFilterSeed,
    ) {
        let ViewFilterSeed {
            field_id,
            view_id,
            id,
            operand,
            value,
            position,
            deleted,
        } = seed;
        sqlx::query(
            "INSERT INTO core.\"viewFilter\" \
             (id, \"universalIdentifier\", \"fieldMetadataId\", operand, value, \
              \"viewId\", \"workspaceId\", \"applicationId\", \"positionInViewFilterGroup\", \
              \"deletedAt\") \
             VALUES ($1, $2, $3, $4::core.\"viewFilter_operand_enum\", $5, $6, $7, $8, $9, \
                     CASE WHEN $10 THEN now() ELSE NULL END)",
        )
        .bind(id)
        .bind(id)
        .bind(field_id)
        .bind(operand)
        .bind(value)
        .bind(view_id)
        .bind(workspace_id)
        .bind(application_id)
        .bind(position)
        .bind(deleted)
        .execute(&state.core_pool)
        .await
        .expect("inserting the fixture view filter");
    }

    async fn insert_view_sort(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        seed: ViewSortSeed,
    ) {
        let ViewSortSeed {
            field_id,
            view_id,
            id,
            direction,
            deleted,
        } = seed;
        sqlx::query(
            "INSERT INTO core.\"viewSort\" \
             (id, \"universalIdentifier\", \"fieldMetadataId\", direction, \"viewId\", \
              \"workspaceId\", \"applicationId\", \"deletedAt\") \
             VALUES ($1, $2, $3, $4::core.\"viewSort_direction_enum\", $5, $6, $7, \
                     CASE WHEN $8 THEN now() ELSE NULL END)",
        )
        .bind(id)
        .bind(id)
        .bind(field_id)
        .bind(direction)
        .bind(view_id)
        .bind(workspace_id)
        .bind(application_id)
        .bind(deleted)
        .execute(&state.core_pool)
        .await
        .expect("inserting the fixture view sort");
    }

    async fn insert_view_field(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        seed: ViewFieldSeed,
    ) {
        let ViewFieldSeed {
            field_id,
            view_id,
            id,
            position,
            deleted,
        } = seed;
        sqlx::query(
            "INSERT INTO core.\"viewField\" \
             (id, \"universalIdentifier\", \"fieldMetadataId\", \"isVisible\", size, \
              position, \"viewId\", \"workspaceId\", \"applicationId\", \"isActive\", \
              \"isCanonical\", \"deletedAt\") \
             VALUES ($1, $2, $3, false, 180, $4, $5, $6, $7, true, false, \
                     CASE WHEN $8 THEN now() ELSE NULL END)",
        )
        .bind(id)
        .bind(id)
        .bind(field_id)
        .bind(position)
        .bind(view_id)
        .bind(workspace_id)
        .bind(application_id)
        .bind(deleted)
        .execute(&state.core_pool)
        .await
        .expect("inserting the fixture view field");
    }

    struct CommandMenuSeed {
        id: Uuid,
        label: String,
        short_label: Option<String>,
        icon: Option<String>,
        is_pinned: bool,
        availability_type: String,
        availability_object_metadata_id: Option<Uuid>,
        availability_core_object_name: Option<String>,
        engine_component_key: String,
        hot_keys: Option<Vec<String>>,
        payload: Option<Value>,
        position: f64,
        is_active: bool,
        front_component_id: Option<Uuid>,
        workflow_version_id: Option<Uuid>,
        core_workflow_version_id: Option<Uuid>,
        navigation_target_object_metadata_id: Option<Uuid>,
        page_layout_id: Option<Uuid>,
        conditional_availability_expression: Option<String>,
        is_system_side_effect: bool,
    }

    impl CommandMenuSeed {
        fn new(id: Uuid, label: &str, position: f64, engine_component_key: &str) -> Self {
            Self {
                id,
                label: label.to_string(),
                short_label: None,
                icon: None,
                is_pinned: false,
                availability_type: "GLOBAL".to_string(),
                availability_object_metadata_id: None,
                availability_core_object_name: None,
                engine_component_key: engine_component_key.to_string(),
                hot_keys: None,
                payload: (engine_component_key == "NAVIGATION").then(|| json!({})),
                position,
                is_active: true,
                front_component_id: None,
                workflow_version_id: None,
                core_workflow_version_id: None,
                navigation_target_object_metadata_id: None,
                page_layout_id: None,
                conditional_availability_expression: None,
                is_system_side_effect: false,
            }
        }
    }

    async fn command_menu_application_id(state: &AppState, workspace_id: Uuid) -> Uuid {
        let row: (Uuid,) =
            sqlx::query_as("SELECT id FROM core.\"application\" WHERE \"workspaceId\" = $1")
                .bind(workspace_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("reading the command menu fixture application");
        row.0
    }

    async fn command_menu_component_fixture(
        state: &AppState,
        workspace_id: Uuid,
    ) -> (Uuid, Uuid, Uuid, Uuid) {
        let application_id = command_menu_application_id(state, workspace_id).await;
        let object_id = Uuid::new_v4();
        let front_component_id = Uuid::new_v4();
        let page_layout_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"objectMetadata\" \
             (id, \"universalIdentifier\", \"nameSingular\", \"namePlural\", \
              \"labelSingular\", \"labelPlural\", \"targetTableName\", \"workspaceId\", \
              \"applicationId\") \
             VALUES ($1, $2, 'person', 'people', 'Person', 'People', '_person', $3, $4)",
        )
        .bind(object_id)
        .bind(object_id)
        .bind(workspace_id)
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the command menu fixture object");

        sqlx::query(
            "INSERT INTO core.\"frontComponent\" \
             (id, \"universalIdentifier\", name, \"sourceComponentPath\", \
              \"builtComponentPath\", \"componentName\", \"builtComponentChecksum\", \
              \"workspaceId\", \"applicationId\") \
             VALUES ($1, $2, 'CommandPanel', 'src/CommandPanel.tsx', \
                     'dist/CommandPanel.js', 'CommandPanel', 'checksum', $3, $4)",
        )
        .bind(front_component_id)
        .bind(front_component_id)
        .bind(workspace_id)
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the command menu fixture front component");

        sqlx::query(
            "INSERT INTO core.\"pageLayout\" \
             (id, \"universalIdentifier\", name, \"objectMetadataId\", \"workspaceId\", \
              \"applicationId\") \
             VALUES ($1, $2, 'Person layout', $3, $4, $5)",
        )
        .bind(page_layout_id)
        .bind(page_layout_id)
        .bind(object_id)
        .bind(workspace_id)
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the command menu fixture page layout");

        (
            application_id,
            object_id,
            front_component_id,
            page_layout_id,
        )
    }

    async fn insert_command_menu_item(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        seed: CommandMenuSeed,
    ) {
        let CommandMenuSeed {
            id,
            label,
            short_label,
            icon,
            is_pinned,
            availability_type,
            availability_object_metadata_id,
            availability_core_object_name,
            engine_component_key,
            hot_keys,
            payload,
            position,
            is_active,
            front_component_id,
            workflow_version_id,
            core_workflow_version_id,
            navigation_target_object_metadata_id,
            page_layout_id,
            conditional_availability_expression,
            is_system_side_effect,
        } = seed;
        sqlx::query(
            "INSERT INTO core.\"commandMenuItem\" \
             (id, \"universalIdentifier\", label, \"shortLabel\", icon, \"isPinned\", \
              \"availabilityType\", \"availabilityObjectMetadataId\", \
              \"availabilityCoreObjectName\", \"engineComponentKey\", \"hotKeys\", payload, \
              position, \"isActive\", \"frontComponentId\", \"workflowVersionId\", \
              \"coreWorkflowVersionId\", \"navigationTargetObjectMetadataId\", \
              \"pageLayoutId\", \"conditionalAvailabilityExpression\", \
              \"isSystemSideEffect\", \"workspaceId\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7::core.\"commandMenuItem_availabilitytype_enum\", $8, $9, $10, $11, $12, $13, $14, \
                     $15, $16, $17, $18, $19, $20, $21, $22, $23)",
        )
        .bind(id)
        .bind(id)
        .bind(label)
        .bind(short_label)
        .bind(icon)
        .bind(is_pinned)
        .bind(availability_type)
        .bind(availability_object_metadata_id)
        .bind(availability_core_object_name)
        .bind(engine_component_key)
        .bind(hot_keys)
        .bind(payload)
        .bind(position)
        .bind(is_active)
        .bind(front_component_id)
        .bind(workflow_version_id)
        .bind(core_workflow_version_id)
        .bind(navigation_target_object_metadata_id)
        .bind(page_layout_id)
        .bind(conditional_availability_expression)
        .bind(is_system_side_effect)
        .bind(workspace_id)
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the fixture command menu item");
    }

    fn ranked_id(workspace_id: Uuid, rank: u128) -> Uuid {
        Uuid::from_u128(workspace_id.as_u128().wrapping_add(rank))
    }

    fn list_ids(value: &Value) -> Vec<String> {
        value
            .as_array()
            .expect("the list has items")
            .iter()
            .map(|item| item["id"].as_str().expect("the item has an id").to_string())
            .collect()
    }

    fn edge_ids(value: &Value) -> Vec<String> {
        value["edges"]
            .as_array()
            .expect("the connection has edges")
            .iter()
            .map(|edge| {
                edge["node"]["id"]
                    .as_str()
                    .expect("the node has an id")
                    .to_string()
            })
            .collect()
    }

    fn node(payload: &ResponsePayload, name: &str) -> Value {
        payload
            .data
            .as_ref()
            .and_then(|data| data.get(name))
            .cloned()
            .unwrap_or(Value::Null)
    }

    #[tokio::test]
    async fn member_join_writes_role_profile_and_graphql_onboarding_status() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, schema_name) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("{}@example.test", Uuid::new_v4().simple());

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding standard workspace objects");

        sqlx::query(
            "INSERT INTO core.\"user\" \
             (id, email, \"isEmailVerified\", \"firstName\", \"lastName\", locale, \
              \"canImpersonate\", \"canAccessFullAdminPanel\") \
             VALUES ($1, $2, true, 'Ada', 'Lovelace', 'en', false, false)",
        )
        .bind(user_id)
        .bind(&email)
        .execute(&state.core_pool)
        .await
        .expect("creating the member user");

        let mut transaction = state.core_pool.begin().await.expect("variable fixture tx");
        crate::auth::onboarding::set_workspace_pending(
            &mut transaction,
            workspace_id,
            crate::auth::onboarding::CONNECT_ACCOUNT_PENDING,
        )
        .await
        .expect("writing the workspace onboarding variable");
        sqlx::query(
            "INSERT INTO core.\"keyValuePair\" (\"userId\", key, value, type) \
             VALUES ($1, $2, to_jsonb(false), 'USER_VARIABLE')",
        )
        .bind(user_id)
        .bind(crate::auth::onboarding::CONNECT_ACCOUNT_PENDING)
        .execute(&mut *transaction)
        .await
        .expect("writing the global user onboarding variable");
        transaction
            .commit()
            .await
            .expect("committing onboarding variable fixture");

        let user_workspace_id = crate::auth::workspace_membership::add_user_to_workspace(
            &state,
            user_id,
            &email,
            workspace_id,
            None,
            false,
        )
        .await
        .expect("adding the workspace member");

        let assigned_role: (Uuid,) = sqlx::query_as(
            "SELECT \"roleId\" FROM core.\"roleTarget\" \
             WHERE \"workspaceId\" = $1 AND \"userWorkspaceId\" = $2",
        )
        .bind(workspace_id)
        .bind(user_workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the assigned role");
        let default_role: (Uuid,) =
            sqlx::query_as("SELECT \"defaultRoleId\" FROM core.\"workspace\" WHERE id = $1")
                .bind(workspace_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("reading the default role");
        assert_eq!(assigned_role.0, default_role.0);

        let member: (String, String, String, String, String, String) =
            sqlx::query_as(sqlx::AssertSqlSafe(format!(
                "SELECT \"nameFirstName\", \"nameLastName\", \"colorScheme\", \"uiScale\", \
                        \"openRecordIn\", \"userEmail\" \
                 FROM \"{schema_name}\".\"workspaceMember\" WHERE \"userId\" = $1"
            )))
            .bind(user_id)
            .fetch_one(&state.core_pool)
            .await
            .expect("reading the created workspace member");
        assert_eq!(member.0, "Ada");
        assert_eq!(member.1, "Lovelace");
        assert_eq!(member.2, "System");
        assert_eq!(member.3, "Default");
        assert_eq!(member.4, "SIDE_PANEL");
        assert_eq!(member.5, email);

        let current_user =
            current_user_status(&state, workspace_id, user_id, user_workspace_id).await;
        assert_eq!(current_user["onboardingStatus"], "PROFILE_CREATION");

        sqlx::query(
            "INSERT INTO core.\"keyValuePair\" (\"userId\", \"workspaceId\", key, value, type) \
             VALUES ($1, $2, $3, to_jsonb(true), 'USER_VARIABLE')",
        )
        .bind(user_id)
        .bind(workspace_id)
        .bind(crate::auth::onboarding::CONNECT_ACCOUNT_PENDING)
        .execute(&state.core_pool)
        .await
        .expect("writing the workspace-user onboarding override");

        let current_user =
            current_user_status(&state, workspace_id, user_id, user_workspace_id).await;
        assert_eq!(current_user["onboardingStatus"], "SYNC_EMAIL");
    }

    async fn metadata_version(state: &AppState, workspace_id: Uuid) -> i64 {
        let row: (i64,) = sqlx::query_as(
            "SELECT \"metadataVersion\"::bigint FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading metadata version");

        row.0
    }

    async fn column_exists(state: &AppState, schema: &str, table: &str, column: &str) -> bool {
        let row: (bool,) = sqlx::query_as(
            "SELECT EXISTS(SELECT 1 FROM information_schema.columns \
             WHERE table_schema = $1 AND table_name = $2 AND column_name = $3)",
        )
        .bind(schema)
        .bind(table)
        .bind(column)
        .fetch_one(&state.core_pool)
        .await
        .expect("checking column existence");

        row.0
    }

    async fn object_row(state: &AppState, workspace_id: Uuid, name_singular: &str) -> Value {
        let row: (Uuid, String, Uuid, Option<Uuid>) = sqlx::query_as(
            "SELECT id, \"targetTableName\", \"universalIdentifier\", \
             \"labelIdentifierFieldMetadataId\" \
             FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 AND \"nameSingular\" = $2",
        )
        .bind(workspace_id)
        .bind(name_singular)
        .fetch_one(&state.core_pool)
        .await
        .unwrap_or_else(|error| panic!("reading the {name_singular} object: {error}"));

        json!({
            "id": row.0.to_string(),
            "targetTableName": row.1,
            "universalIdentifier": row.2.to_string(),
            "labelIdentifierFieldMetadataId": row.3.map(|value| value.to_string())
        })
    }

    async fn count_bound(state: &AppState, sql: &str, first: Uuid, second: Uuid) -> i64 {
        let row: (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(sql.to_owned()))
            .bind(first)
            .bind(second)
            .fetch_one(&state.core_pool)
            .await
            .unwrap_or_else(|error| panic!("counting rows: {error}"));

        row.0
    }

    async fn index_names_for_field(state: &AppState, field_id: Uuid) -> Vec<String> {
        sqlx::query_as::<_, (String,)>(
            "SELECT im.name FROM core.\"indexFieldMetadata\" ifm \
             JOIN core.\"indexMetadata\" im ON im.id = ifm.\"indexMetadataId\" \
             WHERE ifm.\"fieldMetadataId\" = $1",
        )
        .bind(field_id)
        .fetch_all(&state.core_pool)
        .await
        .expect("reading index names")
        .into_iter()
        .map(|row| row.0)
        .collect()
    }

    async fn search_vector_generation_expression(state: &AppState, schema: &str) -> Option<String> {
        sqlx::query_as::<_, (String,)>(
            "SELECT generation_expression FROM information_schema.columns \
             WHERE table_schema = $1 AND table_name = '_gadget' AND column_name = 'searchVector'",
        )
        .bind(schema)
        .fetch_optional(&state.core_pool)
        .await
        .expect("reading the searchVector expression")
        .map(|row| row.0)
    }

    #[tokio::test]
    async fn record_view_queries_are_workspace_scoped_and_project_frontend_shapes() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (other_workspace_id, _) = create_workspace(&state).await;
        let (application_id, object_id, field_id) =
            view_fixture(&state, workspace_id, "person").await;
        let (other_application_id, other_object_id, other_field_id) =
            view_fixture(&state, other_workspace_id, "company").await;
        let view_id = ranked_id(workspace_id, 11);
        let deleted_view_id = ranked_id(workspace_id, 12);
        let other_view_id = ranked_id(other_workspace_id, 21);
        let view_field_id = ranked_id(workspace_id, 31);
        let deleted_view_field_id = ranked_id(workspace_id, 32);
        let other_view_field_id = ranked_id(other_workspace_id, 41);
        let now = chrono::Utc::now();

        insert_view(
            &state,
            workspace_id,
            application_id,
            object_id,
            ViewSeed {
                id: view_id,
                name: "All people",
                key: Some("INDEX"),
                position: 0.0,
                created_at: now,
                deleted: false,
            },
        )
        .await;
        insert_view(
            &state,
            workspace_id,
            application_id,
            object_id,
            ViewSeed {
                id: deleted_view_id,
                name: "Deleted",
                key: None,
                position: -1.0,
                created_at: now,
                deleted: true,
            },
        )
        .await;
        insert_view(
            &state,
            other_workspace_id,
            other_application_id,
            other_object_id,
            ViewSeed {
                id: other_view_id,
                name: "All companies",
                key: Some("INDEX"),
                position: -1.0,
                created_at: now,
                deleted: false,
            },
        )
        .await;
        insert_view_field(
            &state,
            workspace_id,
            application_id,
            ViewFieldSeed {
                field_id,
                view_id,
                id: view_field_id,
                position: 0.0,
                deleted: false,
            },
        )
        .await;
        insert_view_field(
            &state,
            workspace_id,
            application_id,
            ViewFieldSeed {
                field_id,
                view_id,
                id: deleted_view_field_id,
                position: -1.0,
                deleted: true,
            },
        )
        .await;
        insert_view_field(
            &state,
            other_workspace_id,
            other_application_id,
            ViewFieldSeed {
                field_id: other_field_id,
                view_id: other_view_id,
                id: other_view_field_id,
                position: -1.0,
                deleted: false,
            },
        )
        .await;

        let views = run_query(
            &state,
            workspace_id,
            r#"query { getViews { id name key objectMetadataId } }"#,
        )
        .await;
        assert!(views.errors.is_empty(), "views failed: {}", views.to_json());
        assert_eq!(
            list_ids(&node(&views, "getViews")),
            vec![view_id.to_string()]
        );
        assert_eq!(
            node(&views, "getViews")[0],
            json!({
                "id": view_id.to_string(),
                "name": "All people",
                "key": "INDEX",
                "objectMetadataId": object_id.to_string(),
            })
        );

        let fields = run_query(
            &state,
            workspace_id,
            &format!(
                r#"query {{ getViewFields(viewId:"{view_id}") {{ id fieldMetadataId viewId isVisible position size isActive }} }}"#,
            ),
        )
        .await;
        assert!(
            fields.errors.is_empty(),
            "viewFields failed: {}",
            fields.to_json()
        );
        assert_eq!(
            list_ids(&node(&fields, "getViewFields")),
            vec![view_field_id.to_string()]
        );
        assert_eq!(
            node(&fields, "getViewFields")[0],
            json!({
                "id": view_field_id.to_string(),
                "fieldMetadataId": field_id.to_string(),
                "viewId": view_id.to_string(),
                "isVisible": false,
                "position": 0,
                "size": 180,
                "isActive": true,
            })
        );

        let other_views =
            run_query(&state, other_workspace_id, r#"query { getViews { id } }"#).await;
        assert_eq!(
            list_ids(&node(&other_views, "getViews")),
            vec![other_view_id.to_string()]
        );
    }

    #[tokio::test]
    async fn object_queries_resolve_nested_fields_and_relation_targets() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, person_id, name_field_id) =
            view_fixture(&state, workspace_id, "person").await;
        let (_, company_id, _) = view_fixture(&state, workspace_id, "company").await;
        let owner_field_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"fieldMetadata\" \
             (id, \"objectMetadataId\", type, name, label, \"workspaceId\", \
              \"universalIdentifier\", \"applicationId\", settings, \
              \"relationTargetObjectMetadataId\") \
             VALUES ($1, $2, 'RELATION', 'accountOwner', 'Account owner', $3, $4, $5, \
                     $6::jsonb, $7)",
        )
        .bind(owner_field_id)
        .bind(person_id)
        .bind(workspace_id)
        .bind(owner_field_id)
        .bind(application_id)
        .bind(json!({ "relationType": "MANY_TO_ONE", "joinColumnName": "accountOwnerId" }))
        .bind(company_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the relation field");

        sqlx::query("UPDATE core.\"objectMetadata\" SET \"labelIdentifierFieldMetadataId\" = $2 WHERE id = $1")
            .bind(person_id)
            .bind(name_field_id)
            .execute(&state.core_pool)
            .await
            .expect("setting the fixture label identifier");

        let response = run_query(
            &state,
            workspace_id,
            r#"query { objects(paging: { first: 50 }, filter: {}) { edges { node { id nameSingular labelIdentifierFieldMetadataId fieldsList { id name type settings relation { type targetObjectMetadata { id nameSingular fieldsList { name } } } } } } } }"#,
        )
        .await;
        assert!(
            response.errors.is_empty(),
            "objects failed: {}",
            response.to_json()
        );

        let nodes = node(&response, "objects")["edges"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|edge| edge.get("node").cloned())
            .collect::<Vec<_>>();
        let person = nodes
            .iter()
            .find(|node| node["nameSingular"] == json!("person"))
            .expect("the person object");

        assert_eq!(
            person["labelIdentifierFieldMetadataId"],
            json!(name_field_id.to_string())
        );

        let fields = person["fieldsList"].as_array().cloned().unwrap_or_default();
        let names = fields
            .iter()
            .filter_map(|field| field["name"].as_str().map(str::to_string))
            .collect::<Vec<_>>();
        assert!(names.contains(&"name".to_string()), "fields: {names:?}");
        assert!(
            names.contains(&"accountOwner".to_string()),
            "fields: {names:?}"
        );

        let owner = fields
            .iter()
            .find(|field| field["name"] == json!("accountOwner"))
            .expect("the relation field");
        assert_eq!(owner["type"], json!("RELATION"));
        assert_eq!(owner["relation"]["type"], json!("MANY_TO_ONE"));
        assert_eq!(
            owner["relation"]["targetObjectMetadata"]["id"],
            json!(company_id.to_string())
        );
        let target_fields = owner["relation"]["targetObjectMetadata"]["fieldsList"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            target_fields
                .iter()
                .filter(|field| field["name"] == json!("name"))
                .count(),
            1
        );

        let company = nodes
            .iter()
            .find(|node| node["nameSingular"] == json!("company"))
            .expect("the company object");
        let company_fields = company["fieldsList"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            company_fields
                .iter()
                .filter(|field| field["name"] == json!("name"))
                .count(),
            1
        );
        assert_eq!(company_fields[0]["relation"], Value::Null);
    }

    #[tokio::test]
    async fn object_queries_hide_morph_siblings_and_expose_their_relations() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, owner_id, _) = view_fixture(&state, workspace_id, "morphHolder").await;
        let (_, person_target_id, _) = view_fixture(&state, workspace_id, "morphPerson").await;
        let (_, company_target_id, _) = view_fixture(&state, workspace_id, "morphCompany").await;
        let (_, decoy_object_id, _) = view_fixture(&state, workspace_id, "morphDecoyHolder").await;
        let (_, decoy_target_id, _) = view_fixture(&state, workspace_id, "morphDecoy").await;
        let morph_id = Uuid::new_v4();
        let aggregate_id = Uuid::new_v4();
        let person_sibling_id = Uuid::new_v4();
        let company_sibling_id = Uuid::new_v4();
        let decoy_sibling_id = Uuid::new_v4();

        for (field_id, object_id, name, target_id) in [
            (aggregate_id, owner_id, "target", None),
            (
                person_sibling_id,
                owner_id,
                "targetMorphPerson",
                Some(person_target_id),
            ),
            (
                company_sibling_id,
                owner_id,
                "targetMorphCompany",
                Some(company_target_id),
            ),
            (
                decoy_sibling_id,
                decoy_object_id,
                "targetMorphDecoy",
                Some(decoy_target_id),
            ),
        ] {
            sqlx::query(
                "INSERT INTO core.\"fieldMetadata\" \
                 (id, \"objectMetadataId\", type, name, label, \"workspaceId\", \
                  \"universalIdentifier\", \"applicationId\", \"morphId\", settings, \
                  \"relationTargetObjectMetadataId\") \
                 VALUES ($1, $2, 'MORPH_RELATION', $3, $3, $4, $5, $6, $7, $8::jsonb, $9)",
            )
            .bind(field_id)
            .bind(object_id)
            .bind(name)
            .bind(workspace_id)
            .bind(field_id)
            .bind(application_id)
            .bind(morph_id)
            .bind(json!({ "relationType": "MANY_TO_ONE" }))
            .bind(target_id)
            .execute(&state.core_pool)
            .await
            .expect("inserting the morph fixture field");
        }

        let backlink_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"fieldMetadata\" \
             (id, \"objectMetadataId\", type, name, label, \"workspaceId\", \
              \"universalIdentifier\", \"applicationId\", settings, \
              \"relationTargetObjectMetadataId\") \
             VALUES ($1, $2, 'RELATION', 'morphHolders', 'Morph holders', $3, $4, $5, \
                     $6::jsonb, $7)",
        )
        .bind(backlink_id)
        .bind(person_target_id)
        .bind(workspace_id)
        .bind(backlink_id)
        .bind(application_id)
        .bind(json!({ "relationType": "ONE_TO_MANY" }))
        .bind(owner_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the morph backlink field");

        let response = run_query(
            &state,
            workspace_id,
            r#"query { objects(paging: { first: 50 }, filter: {}) { __typename edges { __typename cursor node { id nameSingular shortcut fieldsList { __typename name type morphId relation { __typename type targetFieldMetadata { __typename id name } } morphRelations { __typename type sourceFieldMetadata { __typename id name } targetObjectMetadata { __typename nameSingular } } } } } pageInfo { __typename hasNextPage } totalCount } }"#,
        )
        .await;
        assert!(
            response.errors.is_empty(),
            "objects failed: {}",
            response.to_json()
        );

        let connection = node(&response, "objects");
        assert_eq!(connection["__typename"], json!("ObjectConnection"));
        assert_eq!(connection["pageInfo"]["__typename"], json!("PageInfo"));

        let edge = connection["edges"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .find(|edge| edge["node"]["id"] == json!(owner_id.to_string()))
            .expect("the morph holder object edge");
        assert_eq!(edge["__typename"], json!("ObjectEdge"));
        assert_eq!(edge["node"]["shortcut"], Value::Null);

        let fields = edge["node"]["fieldsList"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let names = fields
            .iter()
            .filter_map(|field| field["name"].as_str().map(str::to_string))
            .collect::<Vec<_>>();
        assert!(names.contains(&"target".to_string()), "fields: {names:?}");
        assert!(
            !names.contains(&"targetMorphPerson".to_string())
                && !names.contains(&"targetMorphCompany".to_string()),
            "internal morph fields must stay hidden: {names:?}"
        );

        for field in &fields {
            assert_eq!(field["__typename"], json!("Field"));
        }

        let aggregate = fields
            .iter()
            .find(|field| field["name"] == json!("target"))
            .expect("the morph aggregate field");
        assert_eq!(aggregate["type"], json!("MORPH_RELATION"));
        assert_eq!(aggregate["morphId"], json!(morph_id.to_string()));
        assert_eq!(aggregate["relation"], Value::Null);

        let relations = aggregate["morphRelations"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            relations.len(),
            2,
            "morph siblings of other objects must not join: {relations:?}"
        );
        let mut sibling_ids = Vec::new();
        let mut targets = Vec::new();
        for relation in &relations {
            assert_eq!(relation["__typename"], json!("Relation"));
            assert_eq!(relation["type"], json!("MANY_TO_ONE"));
            assert_eq!(
                relation["sourceFieldMetadata"]["__typename"],
                json!("Field")
            );
            assert_eq!(relation["sourceFieldMetadata"]["name"], json!("target"));
            assert_eq!(
                relation["targetObjectMetadata"]["__typename"],
                json!("Object")
            );
            sibling_ids.push(
                relation["sourceFieldMetadata"]["id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            );
            targets.push(
                relation["targetObjectMetadata"]["nameSingular"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            );
        }
        sibling_ids.sort();
        let mut expected_siblings = vec![
            person_sibling_id.to_string(),
            company_sibling_id.to_string(),
        ];
        expected_siblings.sort();
        assert_eq!(sibling_ids, expected_siblings);
        targets.sort();
        assert_eq!(
            targets,
            vec!["morphCompany".to_string(), "morphPerson".to_string()]
        );

        let person_edge = connection["edges"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .find(|edge| edge["node"]["id"] == json!(person_target_id.to_string()))
            .expect("the morph target object edge");
        let backlink = person_edge["node"]["fieldsList"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .find(|field| field["name"] == json!("morphHolders"))
            .expect("the relation field pointing at the morph holder object");
        assert_eq!(backlink["relation"]["__typename"], json!("Relation"));
        assert_eq!(backlink["relation"]["type"], json!("ONE_TO_MANY"));
        assert_eq!(
            backlink["relation"]["targetFieldMetadata"]["__typename"],
            json!("Field")
        );
        assert_eq!(
            backlink["relation"]["targetFieldMetadata"]["id"],
            json!(aggregate_id.to_string())
        );
        assert_eq!(
            backlink["relation"]["targetFieldMetadata"]["name"],
            json!("target")
        );
    }

    #[tokio::test]
    async fn view_filter_and_sort_queries_are_workspace_scoped_and_project_frontend_shapes() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (other_workspace_id, _) = create_workspace(&state).await;
        let (application_id, object_id, field_id) =
            view_fixture(&state, workspace_id, "person").await;
        let (other_application_id, other_object_id, other_field_id) =
            view_fixture(&state, other_workspace_id, "company").await;
        let view_id = ranked_id(workspace_id, 51);
        let deleted_view_id = ranked_id(workspace_id, 52);
        let other_view_id = ranked_id(other_workspace_id, 53);
        let filter_id = ranked_id(workspace_id, 61);
        let deleted_filter_id = ranked_id(workspace_id, 62);
        let other_filter_id = ranked_id(other_workspace_id, 63);
        let sort_id = ranked_id(workspace_id, 71);
        let other_sort_id = ranked_id(other_workspace_id, 72);
        let now = chrono::Utc::now();

        for (id, key, deleted) in [
            (view_id, Some("INDEX"), false),
            (deleted_view_id, None, true),
        ] {
            insert_view(
                &state,
                workspace_id,
                application_id,
                object_id,
                ViewSeed {
                    id,
                    name: "People",
                    key,
                    position: 0.0,
                    created_at: now,
                    deleted,
                },
            )
            .await;
        }
        insert_view(
            &state,
            other_workspace_id,
            other_application_id,
            other_object_id,
            ViewSeed {
                id: other_view_id,
                name: "Companies",
                key: Some("INDEX"),
                position: 0.0,
                created_at: now,
                deleted: false,
            },
        )
        .await;
        insert_view_filter(
            &state,
            workspace_id,
            application_id,
            ViewFilterSeed {
                field_id,
                view_id,
                id: filter_id,
                operand: "CONTAINS",
                value: json!("Ada"),
                position: 1.0,
                deleted: false,
            },
        )
        .await;
        insert_view_filter(
            &state,
            workspace_id,
            application_id,
            ViewFilterSeed {
                field_id,
                view_id: deleted_view_id,
                id: deleted_filter_id,
                operand: "IS",
                value: json!(null),
                position: 0.0,
                deleted: true,
            },
        )
        .await;
        insert_view_filter(
            &state,
            other_workspace_id,
            other_application_id,
            ViewFilterSeed {
                field_id: other_field_id,
                view_id: other_view_id,
                id: other_filter_id,
                operand: "CONTAINS",
                value: json!("Acme"),
                position: 0.0,
                deleted: false,
            },
        )
        .await;
        insert_view_sort(
            &state,
            workspace_id,
            application_id,
            ViewSortSeed {
                field_id,
                view_id,
                id: sort_id,
                direction: "DESC",
                deleted: false,
            },
        )
        .await;
        insert_view_sort(
            &state,
            other_workspace_id,
            other_application_id,
            ViewSortSeed {
                field_id: other_field_id,
                view_id: other_view_id,
                id: other_sort_id,
                direction: "ASC",
                deleted: false,
            },
        )
        .await;

        let filters = run_query(
            &state,
            workspace_id,
            r#"query { getViewFilters { id fieldMetadataId operand value viewId positionInViewFilterGroup subFieldName } }"#,
        )
        .await;
        assert!(
            filters.errors.is_empty(),
            "viewFilters failed: {}",
            filters.to_json()
        );
        assert_eq!(
            list_ids(&node(&filters, "getViewFilters")),
            vec![filter_id.to_string()]
        );
        assert_eq!(
            node(&filters, "getViewFilters")[0],
            json!({
                "id": filter_id.to_string(),
                "fieldMetadataId": field_id.to_string(),
                "operand": "CONTAINS",
                "value": "Ada",
                "viewId": view_id.to_string(),
                "positionInViewFilterGroup": 1,
                "subFieldName": Value::Null,
            })
        );

        let sorts = run_query(
            &state,
            workspace_id,
            r#"query { getViewSorts { id fieldMetadataId direction viewId subFieldName } }"#,
        )
        .await;
        assert!(
            sorts.errors.is_empty(),
            "viewSorts failed: {}",
            sorts.to_json()
        );
        assert_eq!(
            list_ids(&node(&sorts, "getViewSorts")),
            vec![sort_id.to_string()]
        );
        assert_eq!(
            node(&sorts, "getViewSorts")[0],
            json!({
                "id": sort_id.to_string(),
                "fieldMetadataId": field_id.to_string(),
                "direction": "DESC",
                "viewId": view_id.to_string(),
                "subFieldName": Value::Null,
            })
        );

        let other_filters = run_query(
            &state,
            other_workspace_id,
            r#"query { getViewFilters { id } }"#,
        )
        .await;
        assert_eq!(
            list_ids(&node(&other_filters, "getViewFilters")),
            vec![other_filter_id.to_string()]
        );
    }

    #[tokio::test]
    async fn views_use_position_then_id_for_stable_ordering() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, object_id, _) = view_fixture(&state, workspace_id, "person").await;
        let first = ranked_id(workspace_id, 1);
        let second = ranked_id(workspace_id, 2);
        let third = ranked_id(workspace_id, 3);
        let now = chrono::Utc::now();

        insert_view(
            &state,
            workspace_id,
            application_id,
            object_id,
            ViewSeed {
                id: third,
                name: "Alpha",
                key: None,
                position: 2.0,
                created_at: now - chrono::Duration::days(3),
                deleted: false,
            },
        )
        .await;
        insert_view(
            &state,
            workspace_id,
            application_id,
            object_id,
            ViewSeed {
                id: first,
                name: "Zulu",
                key: None,
                position: 1.0,
                created_at: now - chrono::Duration::days(1),
                deleted: false,
            },
        )
        .await;
        insert_view(
            &state,
            workspace_id,
            application_id,
            object_id,
            ViewSeed {
                id: second,
                name: "Middle",
                key: None,
                position: 1.0,
                created_at: now - chrono::Duration::days(2),
                deleted: false,
            },
        )
        .await;

        let payload = run_query(&state, workspace_id, r#"query { getViews { id } }"#).await;

        assert!(
            payload.errors.is_empty(),
            "views failed: {}",
            payload.to_json()
        );
        assert_eq!(
            list_ids(&node(&payload, "getViews")),
            vec![first.to_string(), second.to_string(), third.to_string()]
        );
    }

    #[tokio::test]
    async fn view_fields_use_position_then_id_for_stable_ordering() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, object_id, field_id) =
            view_fixture(&state, workspace_id, "person").await;
        let view_id = ranked_id(workspace_id, 10);
        let first = ranked_id(workspace_id, 1);
        let second = ranked_id(workspace_id, 2);
        let third = ranked_id(workspace_id, 3);

        insert_view(
            &state,
            workspace_id,
            application_id,
            object_id,
            ViewSeed {
                id: view_id,
                name: "All people",
                key: Some("INDEX"),
                position: 0.0,
                created_at: chrono::Utc::now(),
                deleted: false,
            },
        )
        .await;
        insert_view_field(
            &state,
            workspace_id,
            application_id,
            ViewFieldSeed {
                field_id,
                view_id,
                id: third,
                position: 2.0,
                deleted: false,
            },
        )
        .await;
        insert_view_field(
            &state,
            workspace_id,
            application_id,
            ViewFieldSeed {
                field_id,
                view_id,
                id: first,
                position: 1.0,
                deleted: false,
            },
        )
        .await;
        insert_view_field(
            &state,
            workspace_id,
            application_id,
            ViewFieldSeed {
                field_id,
                view_id,
                id: second,
                position: 1.0,
                deleted: false,
            },
        )
        .await;

        let payload = run_query(
            &state,
            workspace_id,
            &format!(r#"query {{ getViewFields(viewId:"{view_id}") {{ id position }} }}"#,),
        )
        .await;

        assert!(
            payload.errors.is_empty(),
            "viewFields failed: {}",
            payload.to_json()
        );
        assert_eq!(
            list_ids(&node(&payload, "getViewFields")),
            vec![first.to_string(), second.to_string(), third.to_string()]
        );
    }

    #[tokio::test]
    async fn page_layout_roots_answer_the_reference_not_found_envelope() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;

        let layout = run_query(
            &state,
            workspace_id,
            r#"query { getPageLayout(id: "not-a-uuid") { id } }"#,
        )
        .await;
        assert_eq!(layout.errors.len(), 1);
        assert_eq!(layout.errors[0].code, "NOT_FOUND");
        assert_eq!(
            layout.errors[0].message,
            "Page layout with ID \"not-a-uuid\" not found"
        );
        assert_eq!(
            layout.errors[0].extensions["subCode"],
            "PAGE_LAYOUT_NOT_FOUND"
        );

        let serialized = layout.to_json();
        let extensions = &serialized["errors"][0]["extensions"];

        assert_eq!(extensions["subCode"], Value::Null);
        assert_eq!(extensions["code"], "NOT_FOUND");
        assert_eq!(extensions["userFriendlyMessage"], "An error occurred.");
        assert_eq!(serialized["data"], json!({ "getPageLayout": Value::Null }));

        let tab = run_query(
            &state,
            workspace_id,
            r#"query { getPageLayoutTab(id: "not-a-uuid") { id } }"#,
        )
        .await;
        assert_eq!(
            tab.errors[0].message,
            "Page layout tab with ID \"not-a-uuid\" not found"
        );
        assert!(
            tab.data.is_none(),
            "a non-null root drops the data map: {}",
            tab.to_json()
        );

        for (root, arg) in [
            ("getPageLayoutTabs", "pageLayoutId"),
            ("getPageLayoutWidgets", "pageLayoutTabId"),
        ] {
            let payload = run_query(
                &state,
                workspace_id,
                &format!(r#"query {{ {root}({arg}: "not-a-uuid") {{ id }} }}"#),
            )
            .await;

            assert!(
                payload.errors.is_empty(),
                "an absent parent answers an empty list: {}",
                payload.to_json()
            );
            assert_eq!(payload.data, Some(json!({ root: [] })));
        }
    }

    #[tokio::test]
    async fn command_menu_query_is_workspace_scoped_and_projects_frontend_fields() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (other_workspace_id, _) = create_workspace(&state).await;
        let (application_id, object_id, front_component_id, page_layout_id) =
            command_menu_component_fixture(&state, workspace_id).await;
        let other_application_id = command_menu_application_id(&state, other_workspace_id).await;
        let front_id = ranked_id(workspace_id, 11);
        let payload_id = ranked_id(workspace_id, 12);
        let target_id = ranked_id(workspace_id, 13);
        let other_id = ranked_id(other_workspace_id, 21);

        let mut front =
            CommandMenuSeed::new(front_id, "Open panel", 0.0, "FRONT_COMPONENT_RENDERER");
        front.short_label = Some("Panel".to_string());
        front.icon = Some("IconLayout".to_string());
        front.is_pinned = true;
        front.availability_type = "GLOBAL_OBJECT_CONTEXT".to_string();
        front.availability_object_metadata_id = Some(object_id);
        front.availability_core_object_name = Some("person".to_string());
        front.hot_keys = Some(vec!["mod+j".to_string(), "mod+shift+j".to_string()]);
        front.is_active = false;
        front.front_component_id = Some(front_component_id);
        front.page_layout_id = Some(page_layout_id);
        front.conditional_availability_expression = Some("canOpenPanel".to_string());
        front.is_system_side_effect = true;
        insert_command_menu_item(&state, workspace_id, application_id, front).await;

        let mut payload = CommandMenuSeed::new(payload_id, "Navigate", 1.0, "NAVIGATION");
        payload.availability_type = "FALLBACK".to_string();
        payload.availability_core_object_name = Some("person".to_string());
        payload.payload = Some(json!({
            "recordId": "record-1",
            "nested": { "value": 2 }
        }));
        insert_command_menu_item(&state, workspace_id, application_id, payload).await;

        let mut target = CommandMenuSeed::new(target_id, "Open people", 2.0, "NAVIGATION");
        target.payload = None;
        target.navigation_target_object_metadata_id = Some(object_id);
        insert_command_menu_item(&state, workspace_id, application_id, target).await;

        insert_command_menu_item(
            &state,
            other_workspace_id,
            other_application_id,
            CommandMenuSeed::new(other_id, "Other workspace", -1.0, "NAVIGATION"),
        )
        .await;

        assert!(
            !column_exists(&state, "core", "commandMenuItem", "deletedAt").await,
            "the command menu baseline has no deletedAt column"
        );

        let payload = run_query(
            &state,
            workspace_id,
            r#"query { commandMenuItems(paging: { first: 500 }, filter: {}) { totalCount edges { node { id label shortLabel icon isPinned availabilityType availabilityObjectMetadataId availabilityCoreObjectName engineComponentKey hotKeys payload position isActive frontComponentId workflowVersionId coreWorkflowVersionId navigationTargetObjectMetadataId pageLayoutId conditionalAvailabilityExpression isSystemSideEffect } } } }"#,
        )
        .await;
        assert!(
            payload.errors.is_empty(),
            "commandMenuItems failed: {}",
            payload.to_json()
        );
        let connection = node(&payload, "commandMenuItems");
        assert_eq!(connection["totalCount"], json!(3));
        let nodes: Vec<Value> = connection["edges"]
            .as_array()
            .expect("the command menu connection has edges")
            .iter()
            .map(|edge| edge["node"].clone())
            .collect();
        assert_eq!(
            nodes,
            vec![
                json!({
                    "id": front_id.to_string(),
                    "label": "Open panel",
                    "shortLabel": "Panel",
                    "icon": "IconLayout",
                    "isPinned": true,
                    "availabilityType": "GLOBAL_OBJECT_CONTEXT",
                    "availabilityObjectMetadataId": object_id.to_string(),
                    "availabilityCoreObjectName": "person",
                    "engineComponentKey": "FRONT_COMPONENT_RENDERER",
                    "hotKeys": ["mod+j", "mod+shift+j"],
                    "payload": null,
                    "position": 0,
                    "isActive": false,
                    "frontComponentId": front_component_id.to_string(),
                    "workflowVersionId": null,
                    "coreWorkflowVersionId": null,
                    "navigationTargetObjectMetadataId": null,
                    "pageLayoutId": page_layout_id.to_string(),
                    "conditionalAvailabilityExpression": "canOpenPanel",
                    "isSystemSideEffect": true,
                }),
                json!({
                    "id": payload_id.to_string(),
                    "label": "Navigate",
                    "shortLabel": null,
                    "icon": null,
                    "isPinned": false,
                    "availabilityType": "FALLBACK",
                    "availabilityObjectMetadataId": null,
                    "availabilityCoreObjectName": "person",
                    "engineComponentKey": "NAVIGATION",
                    "hotKeys": [],
                    "payload": { "recordId": "record-1", "nested": { "value": 2 } },
                    "position": 1,
                    "isActive": true,
                    "frontComponentId": null,
                    "workflowVersionId": null,
                    "coreWorkflowVersionId": null,
                    "navigationTargetObjectMetadataId": null,
                    "pageLayoutId": null,
                    "conditionalAvailabilityExpression": null,
                    "isSystemSideEffect": false,
                }),
                json!({
                    "id": target_id.to_string(),
                    "label": "Open people",
                    "shortLabel": null,
                    "icon": null,
                    "isPinned": false,
                    "availabilityType": "GLOBAL",
                    "availabilityObjectMetadataId": null,
                    "availabilityCoreObjectName": null,
                    "engineComponentKey": "NAVIGATION",
                    "hotKeys": [],
                    "payload": null,
                    "position": 2,
                    "isActive": true,
                    "frontComponentId": null,
                    "workflowVersionId": null,
                    "coreWorkflowVersionId": null,
                    "navigationTargetObjectMetadataId": object_id.to_string(),
                    "pageLayoutId": null,
                    "conditionalAvailabilityExpression": null,
                    "isSystemSideEffect": false,
                }),
            ]
        );

        let other = run_query(
            &state,
            other_workspace_id,
            r#"query { commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { id } } } }"#,
        )
        .await;
        assert!(
            other.errors.is_empty(),
            "other workspace failed: {}",
            other.to_json()
        );
        assert_eq!(
            edge_ids(&node(&other, "commandMenuItems")),
            vec![other_id.to_string()]
        );
    }

    #[tokio::test]
    async fn command_menu_filters_cover_supported_fields_with_bound_values() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, _, front_component_id, _) =
            command_menu_component_fixture(&state, workspace_id).await;
        let navigation_id = ranked_id(workspace_id, 1);
        let front_id = ranked_id(workspace_id, 2);
        let workflow_id = ranked_id(workspace_id, 3);
        let injected_label = "People' OR 1=1";

        let mut navigation = CommandMenuSeed::new(navigation_id, injected_label, 0.0, "NAVIGATION");
        navigation.availability_type = "GLOBAL_OBJECT_CONTEXT".to_string();
        insert_command_menu_item(&state, workspace_id, application_id, navigation).await;

        let mut front = CommandMenuSeed::new(front_id, "Other", 1.0, "FRONT_COMPONENT_RENDERER");
        front.is_active = false;
        front.availability_type = "FALLBACK".to_string();
        front.front_component_id = Some(front_component_id);
        insert_command_menu_item(&state, workspace_id, application_id, front).await;

        let mut workflow =
            CommandMenuSeed::new(workflow_id, "Workflow", 2.0, "TRIGGER_WORKFLOW_VERSION");
        workflow.workflow_version_id = Some(Uuid::new_v4());
        workflow.core_workflow_version_id = Some(Uuid::new_v4());
        insert_command_menu_item(&state, workspace_id, application_id, workflow).await;

        let query = r#"query CommandMenu($paging: CommandMenuPaging, $filter: CommandMenuFilter) { commandMenuItems(paging: $paging, filter: $filter) { edges { node { id label isActive availabilityType engineComponentKey } } } }"#;
        for (filter, expected) in [
            (
                json!({ "id": { "eq": navigation_id.to_string() } }),
                vec![navigation_id],
            ),
            (
                json!({ "label": { "eq": injected_label } }),
                vec![navigation_id],
            ),
            (json!({ "isActive": { "eq": false } }), vec![front_id]),
            (
                json!({ "availabilityType": { "eq": "FALLBACK" } }),
                vec![front_id],
            ),
            (
                json!({ "engineComponentKey": { "eq": "TRIGGER_WORKFLOW_VERSION" } }),
                vec![workflow_id],
            ),
            (
                json!({
                    "and": [
                        { "isActive": { "eq": true } },
                        { "availabilityType": { "in": ["GLOBAL", "GLOBAL_OBJECT_CONTEXT"] } },
                        { "engineComponentKey": { "neq": "FRONT_COMPONENT_RENDERER" } }
                    ]
                }),
                vec![navigation_id, workflow_id],
            ),
        ] {
            let payload = run_query_with_variables(
                &state,
                workspace_id,
                query,
                json!({ "paging": { "first": 500 }, "filter": filter }),
            )
            .await;
            assert!(
                payload.errors.is_empty(),
                "command menu filter failed: {}",
                payload.to_json()
            );
            assert_eq!(
                edge_ids(&node(&payload, "commandMenuItems")),
                expected
                    .into_iter()
                    .map(|id| id.to_string())
                    .collect::<Vec<_>>()
            );
        }

        let invalid = run_query_with_variables(
            &state,
            workspace_id,
            query,
            json!({
                "paging": { "first": 500 },
                "filter": { "label; DROP TABLE core.\"commandMenuItem\"": { "eq": "x" } }
            }),
        )
        .await;
        assert!(invalid.data.is_none());
        assert_eq!(invalid.errors.len(), 1);
        assert_eq!(invalid.errors[0].code, "BAD_USER_INPUT");
    }

    #[tokio::test]
    async fn command_menu_ordering_and_cursors_use_position_then_id() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let application_id = command_menu_application_id(&state, workspace_id).await;
        let first = ranked_id(workspace_id, 1);
        let second = ranked_id(workspace_id, 2);
        let third = ranked_id(workspace_id, 3);
        let fourth = ranked_id(workspace_id, 4);

        for (id, position) in [(third, 2.0), (first, 1.0), (second, 1.0), (fourth, 3.0)] {
            insert_command_menu_item(
                &state,
                workspace_id,
                application_id,
                CommandMenuSeed::new(id, "Menu", position, "NAVIGATION"),
            )
            .await;
        }

        let first_page = run_query(
            &state,
            workspace_id,
            r#"query { commandMenuItems(paging: { first: 2 }, filter: {}) { edges { node { id } cursor } pageInfo { hasNextPage hasPreviousPage endCursor } } }"#,
        )
        .await;
        assert!(
            first_page.errors.is_empty(),
            "first command menu page failed: {}",
            first_page.to_json()
        );
        let first_connection = node(&first_page, "commandMenuItems");
        assert_eq!(
            edge_ids(&first_connection),
            vec![first.to_string(), second.to_string()]
        );
        assert_eq!(first_connection["pageInfo"]["hasNextPage"], json!(true));
        assert_eq!(
            first_connection["pageInfo"]["hasPreviousPage"],
            json!(false)
        );
        let cursor = first_connection["pageInfo"]["endCursor"]
            .as_str()
            .expect("the first command menu page has a cursor");
        let decoded: Value = serde_json::from_slice(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(cursor)
                .expect("the command menu cursor is base64url"),
        )
        .expect("the command menu cursor contains JSON");
        assert_eq!(decoded["id"], json!(second.to_string()));
        assert_eq!(decoded["position"], json!(1.0));

        let next_page = run_query(
            &state,
            workspace_id,
            &format!(
                r#"query {{ commandMenuItems(paging: {{ first: 2, after: "{cursor}" }}, filter: {{}}) {{ edges {{ node {{ id }} }} pageInfo {{ hasNextPage hasPreviousPage }} }} }}"#
            ),
        )
        .await;
        assert!(
            next_page.errors.is_empty(),
            "next command menu page failed: {}",
            next_page.to_json()
        );
        let next_connection = node(&next_page, "commandMenuItems");
        assert_eq!(
            edge_ids(&next_connection),
            vec![third.to_string(), fourth.to_string()]
        );
        assert_eq!(next_connection["pageInfo"]["hasNextPage"], json!(false));
        assert_eq!(next_connection["pageInfo"]["hasPreviousPage"], json!(true));

        let all = run_query(
            &state,
            workspace_id,
            r#"query { commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { id } cursor } } }"#,
        )
        .await;
        assert!(
            all.errors.is_empty(),
            "full command menu page failed: {}",
            all.to_json()
        );
        assert_eq!(
            edge_ids(&node(&all, "commandMenuItems")),
            vec![
                first.to_string(),
                second.to_string(),
                third.to_string(),
                fourth.to_string(),
            ]
        );
        let third_cursor = node(&all, "commandMenuItems")["edges"][2]["cursor"]
            .as_str()
            .expect("the third command menu item has a cursor")
            .to_string();
        let previous_page = run_query(
            &state,
            workspace_id,
            &format!(
                r#"query {{ commandMenuItems(paging: {{ last: 2, before: "{third_cursor}" }}, filter: {{}}) {{ edges {{ node {{ id }} }} pageInfo {{ hasNextPage hasPreviousPage }} }} }}"#
            ),
        )
        .await;
        assert!(
            previous_page.errors.is_empty(),
            "previous command menu page failed: {}",
            previous_page.to_json()
        );
        let previous_connection = node(&previous_page, "commandMenuItems");
        assert_eq!(
            edge_ids(&previous_connection),
            vec![first.to_string(), second.to_string()]
        );
        assert_eq!(previous_connection["pageInfo"]["hasNextPage"], json!(true));
        assert_eq!(
            previous_connection["pageInfo"]["hasPreviousPage"],
            json!(false)
        );
    }

    #[tokio::test]
    async fn command_menu_query_caps_pages_at_500_rows() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let application_id = command_menu_application_id(&state, workspace_id).await;

        sqlx::query(
            "INSERT INTO core.\"commandMenuItem\" \
             (\"workspaceId\", \"universalIdentifier\", \"applicationId\", id, label, \
              \"engineComponentKey\", payload, position) \
             SELECT $1, uuid_generate_v4(), $2, uuid_generate_v4(), 'Bulk menu', \
                    'NAVIGATION', '{}'::jsonb, position::double precision \
             FROM generate_series(0, 500) AS positions(position)",
        )
        .bind(workspace_id)
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("seeding 501 command menu items");

        let accepted = run_query(
            &state,
            workspace_id,
            r#"query { commandMenuItems(paging: { first: 500 }, filter: {}) { totalCount edges { node { id position } } pageInfo { hasNextPage } } }"#,
        )
        .await;
        assert!(
            accepted.errors.is_empty(),
            "the maximum command menu page failed: {}",
            accepted.to_json()
        );
        let connection = node(&accepted, "commandMenuItems");
        let edges = connection["edges"]
            .as_array()
            .expect("the capped command menu page has edges");
        assert_eq!(edges.len(), 500);
        assert_eq!(connection["totalCount"], json!(500));
        assert_eq!(connection["pageInfo"]["hasNextPage"], json!(true));
        assert_eq!(edges[499]["node"]["position"], json!(499));

        let rejected = run_query(
            &state,
            workspace_id,
            r#"query { commandMenuItems(paging: { first: 501 }, filter: {}) { edges { node { id } } } }"#,
        )
        .await;
        assert!(rejected.data.is_none());
        assert_eq!(rejected.errors.len(), 1);
        assert_eq!(rejected.errors[0].code, "BAD_USER_INPUT");
        assert_eq!(
            rejected.errors[0].message,
            "Requested page size of 501 exceeds the maximum size of 500"
        );
    }

    #[tokio::test]
    async fn command_menu_query_rejects_invalid_paging_and_ordered_cursors() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let id = Uuid::new_v4();
        let encode = |value: Value| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(value.to_string())
        };
        let missing_position = encode(json!({ "id": id.to_string() }));
        let invalid_position = encode(json!({ "id": id.to_string(), "position": "first" }));
        let null_position = encode(json!({ "id": id.to_string(), "position": null }));

        for paging in [
            "1".to_string(),
            "{ first: 1, last: 1 }".to_string(),
            "{ first: 1, before: \"cursor\" }".to_string(),
            "{ last: 1, after: \"cursor\" }".to_string(),
            "{ after: \"cursor\", before: \"cursor\" }".to_string(),
            "{ first: -1 }".to_string(),
            "{ last: -1 }".to_string(),
            "{ first: 501 }".to_string(),
            "{ first: \"1\" }".to_string(),
            "{ last: 1.5 }".to_string(),
            "{ after: 1 }".to_string(),
            "{ first: 1, after: \"not-a-cursor\" }".to_string(),
            format!("{{ first: 1, after: \"{missing_position}\" }}"),
            format!("{{ last: 1, before: \"{invalid_position}\" }}"),
            format!("{{ first: 1, after: \"{null_position}\" }}"),
        ] {
            let query = format!(
                r#"query {{ commandMenuItems(paging: {paging}, filter: {{}}) {{ edges {{ node {{ id }} }} }} }}"#
            );
            let payload = run_query(&state, workspace_id, &query).await;
            assert!(
                payload.data.is_none(),
                "invalid paging was accepted: {paging}: {}",
                payload.to_json()
            );
            assert_eq!(payload.errors.len(), 1, "invalid paging: {paging}");
            assert_eq!(
                payload.errors[0].code, "BAD_USER_INPUT",
                "invalid paging: {paging}"
            );
        }
    }

    #[tokio::test]
    async fn command_menu_query_allows_an_empty_result() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let query = r#"query CommandMenu($paging: CommandMenuPaging, $filter: CommandMenuFilter) { commandMenuItems(paging: $paging, filter: $filter) { totalCount edges { node { id } } pageInfo { hasNextPage hasPreviousPage startCursor endCursor } } }"#;
        let payload = run_query_with_variables(
            &state,
            workspace_id,
            query,
            json!({
                "paging": { "first": 500 },
                "filter": { "id": { "eq": Uuid::new_v4().to_string() } }
            }),
        )
        .await;

        assert!(
            payload.errors.is_empty(),
            "the empty command menu page failed: {}",
            payload.to_json()
        );
        assert_eq!(
            node(&payload, "commandMenuItems"),
            json!({
                "totalCount": 0,
                "edges": [],
                "pageInfo": {
                    "hasNextPage": false,
                    "hasPreviousPage": false,
                    "startCursor": null,
                    "endCursor": null,
                }
            })
        );
    }

    #[tokio::test]
    async fn create_one_object_persists_object_and_name_field_end_to_end() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let _guard = TEST_LOCK.lock().await;

        let state = test_state(&url).await;
        let (workspace_id, schema_name) = create_workspace(&state).await;

        let before = metadata_version(&state, workspace_id).await;

        let payload = run_operation(
            &state,
            workspace_id,
            "createOneObject",
            json!({
                "object": {
                    "nameSingular": "rocket",
                    "namePlural": "rockets",
                    "labelSingular": "Rocket",
                    "labelPlural": "Rockets"
                }
            }),
        )
        .await;

        assert!(
            payload.errors.is_empty(),
            "createOneObject failed: {}",
            payload.to_json()
        );

        let created = node(&payload, "createOneObject");

        assert_eq!(created["nameSingular"], json!("rocket"));
        assert_eq!(created["labelPlural"], json!("Rockets"));

        let row = object_row(&state, workspace_id, "rocket").await;

        assert_eq!(row["targetTableName"], json!("DEPRECATED"));

        let label_identifier = row["labelIdentifierFieldMetadataId"]
            .as_str()
            .expect("the object resolves its name field id");

        let name_field: (String, Uuid) = sqlx::query_as(
            "SELECT name, \"universalIdentifier\" FROM core.\"fieldMetadata\" WHERE id = $1",
        )
        .bind(Uuid::parse_str(label_identifier).expect("label identifier is a uuid"))
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the label identifier field");

        assert_eq!(name_field.0, "name");
        assert_eq!(
            label_identifier,
            created["labelIdentifierFieldMetadataId"]
                .as_str()
                .expect("the dto exposes the label identifier as the field id")
        );
        let mut response_field_names: Vec<&str> = created["fieldsList"]
            .as_array()
            .map(|fields| {
                fields
                    .iter()
                    .filter_map(|field| field["name"].as_str())
                    .collect()
            })
            .unwrap_or_default();
        response_field_names.sort_unstable();

        assert_eq!(
            response_field_names,
            vec![
                "createdAt",
                "createdBy",
                "deletedAt",
                "id",
                "name",
                "position",
                "searchVector",
                "updatedAt",
                "updatedBy"
            ],
            "the create response carries the name field and the eight reserved system fields"
        );

        let field_count = count_bound(
            &state,
            "SELECT count(*)::bigint FROM core.\"fieldMetadata\" f \
             JOIN core.\"objectMetadata\" o ON o.id = f.\"objectMetadataId\" \
             WHERE o.id = $1 AND o.\"workspaceId\" = $2",
            Uuid::parse_str(row["id"].as_str().unwrap()).expect("object id"),
            workspace_id,
        )
        .await;

        assert_eq!(
            field_count, 9,
            "the name field plus the eight reserved system fields are seeded"
        );

        let seeded_names: Vec<String> = sqlx::query_scalar(
            "SELECT f.name FROM core.\"fieldMetadata\" f \
             JOIN core.\"objectMetadata\" o ON o.id = f.\"objectMetadataId\" \
             WHERE o.id = $1 AND o.\"workspaceId\" = $2 ORDER BY f.name",
        )
        .bind(Uuid::parse_str(row["id"].as_str().unwrap()).expect("object id"))
        .bind(workspace_id)
        .fetch_all(&state.core_pool)
        .await
        .expect("reading the seeded field names");

        assert_eq!(
            seeded_names,
            vec![
                "createdAt",
                "createdBy",
                "deletedAt",
                "id",
                "name",
                "position",
                "searchVector",
                "updatedAt",
                "updatedBy",
            ]
        );

        let rocket_object_id = Uuid::parse_str(row["id"].as_str().unwrap()).expect("object id");

        let view_count = count_bound(
            &state,
            "SELECT count(*)::bigint FROM core.view v \
             WHERE v.\"objectMetadataId\" = $1 AND v.\"workspaceId\" = $2",
            rocket_object_id,
            workspace_id,
        )
        .await;

        let navigation_count = count_bound(
            &state,
            "SELECT count(*)::bigint FROM core.\"navigationMenuItem\" n \
             WHERE n.\"targetObjectMetadataId\" = $1 AND n.\"workspaceId\" = $2",
            rocket_object_id,
            workspace_id,
        )
        .await;

        assert_eq!(view_count, 0, "no INDEX view is seeded in wave 3");
        assert_eq!(
            navigation_count, 0,
            "no navigation command item is seeded in wave 3"
        );

        assert!(
            column_exists(&state, &schema_name, "_rocket", "name").await,
            "the physical rocket table carries the name column"
        );
        assert!(
            column_exists(&state, &schema_name, "_rocket", "id").await,
            "the physical rocket table carries the base id column"
        );

        let rocket_columns: Vec<String> = sqlx::query_scalar(
            "SELECT column_name FROM information_schema.columns \
             WHERE table_schema = $1 AND table_name = '_rocket' ORDER BY column_name",
        )
        .bind(&schema_name)
        .fetch_all(&state.core_pool)
        .await
        .expect("reading the rocket table columns");

        for base in ["id", "createdAt", "updatedAt", "deletedAt"] {
            assert_eq!(
                rocket_columns
                    .iter()
                    .filter(|column| column.as_str() == base)
                    .count(),
                1,
                "the seeded {base} field row reuses the base column instead of adding a second one"
            );
        }

        let after = metadata_version(&state, workspace_id).await;

        assert!(
            after > before,
            "metadataVersion bumped from {before} to {after}"
        );

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA \"{schema_name}\" CASCADE"
        )))
        .execute(&state.core_pool)
        .await
        .expect("dropping the workspace schema");
    }

    #[tokio::test]
    async fn a_created_custom_object_indexes_its_name_field_into_the_search_vector() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let _guard = TEST_LOCK.lock().await;

        let state = test_state(&url).await;
        let (workspace_id, schema_name) = create_workspace(&state).await;

        let created = run_operation(
            &state,
            workspace_id,
            "createOneObject",
            json!({
                "object": {
                    "nameSingular": "barge",
                    "namePlural": "barges",
                    "labelSingular": "Barge",
                    "labelPlural": "Barges"
                }
            }),
        )
        .await;

        assert!(
            created.errors.is_empty(),
            "createOneObject failed: {}",
            created.to_json()
        );

        let object = object_row(&state, workspace_id, "barge").await;
        let object_id =
            Uuid::parse_str(object["id"].as_str().expect("barge id")).expect("barge uuid");
        let object_universal = object["universalIdentifier"]
            .as_str()
            .expect("barge universal identifier")
            .to_string();

        let search_rows: Vec<(Uuid, Uuid, Uuid, Uuid, f64)> = sqlx::query_as(
            "SELECT s.\"universalIdentifier\", f.\"universalIdentifier\", \
             tv.\"universalIdentifier\", a.\"universalIdentifier\", s.position \
             FROM core.\"searchFieldMetadata\" s \
             JOIN core.\"fieldMetadata\" f ON f.id = s.\"fieldMetadataId\" \
             JOIN core.\"fieldMetadata\" tv ON tv.id = s.\"tsVectorFieldMetadataId\" \
             JOIN core.\"application\" a ON a.id = s.\"applicationId\" \
             WHERE s.\"workspaceId\" = $1 AND s.\"objectMetadataId\" = $2",
        )
        .bind(workspace_id)
        .bind(object_id)
        .fetch_all(&state.core_pool)
        .await
        .expect("reading the seeded searchFieldMetadata rows");

        assert_eq!(
            search_rows.len(),
            1,
            "the created object carries exactly one searchFieldMetadata row: {search_rows:?}"
        );

        let (
            search_universal,
            name_field_universal,
            ts_vector_universal,
            application_universal,
            position,
        ) = search_rows[0];

        assert_eq!(position, 0.0, "the label identifier sits at position 0");
        assert_eq!(
            ts_vector_universal.to_string(),
            field_universal_identifier(
                &application_universal.to_string(),
                &object_universal,
                "searchVector"
            ),
            "the row is owned by the object's searchVector field"
        );
        assert_eq!(
            search_universal.to_string(),
            search_field_universal_identifier(
                &application_universal.to_string(),
                &name_field_universal.to_string()
            ),
            "the row is keyed by the name field's universalIdentifier, the way the reference keys it"
        );

        let expression = sqlx::query_as::<_, (String,)>(
            "SELECT generation_expression FROM information_schema.columns \
             WHERE table_schema = $1 AND table_name = '_barge' AND column_name = 'searchVector'",
        )
        .bind(&schema_name)
        .fetch_optional(&state.core_pool)
        .await
        .expect("reading the generated searchVector expression")
        .map(|row| row.0);

        let expression =
            expression.expect("the created table carries a generated searchVector column");

        assert!(
            expression.contains("unaccent_immutable"),
            "the generated column indexes the name column, as the reference's does: {expression}"
        );
        assert!(
            !expression.contains("NULL::text"),
            "the generated column is not the degenerate constant: {expression}"
        );

        let index_rows: Vec<(String, String, bool, bool)> = sqlx::query_as(
            "SELECT i.name, i.\"indexType\"::text, i.\"isUnique\", i.\"isSystemSideEffect\" \
             FROM core.\"indexMetadata\" i \
             WHERE i.\"workspaceId\" = $1 AND i.\"objectMetadataId\" = $2",
        )
        .bind(workspace_id)
        .bind(object_id)
        .fetch_all(&state.core_pool)
        .await
        .expect("reading the seeded indexMetadata rows");

        assert_eq!(
            index_rows.len(),
            1,
            "the created object gains exactly one indexMetadata row: {index_rows:?}"
        );

        let expected_index_name = generate_object_deterministic_index_name(
            "barge",
            &application_universal.to_string(),
            &["searchVector"],
            false,
            None,
        );

        assert_eq!(
            index_rows[0].0, expected_index_name,
            "the seeded index carries the name the reference gives the same index"
        );
        assert_eq!(
            index_rows[0].1, "GIN",
            "the searchVector index is a GIN index"
        );
        assert!(!index_rows[0].2, "the searchVector index is not unique");
        assert!(
            index_rows[0].3,
            "the index is flagged as a system side effect, so it does not consume a custom-index slot"
        );

        let index_definition = sqlx::query_as::<_, (String,)>(
            "SELECT indexdef FROM pg_indexes \
             WHERE schemaname = $1 AND tablename = '_barge' AND indexname = $2",
        )
        .bind(&schema_name)
        .bind(&expected_index_name)
        .fetch_optional(&state.core_pool)
        .await
        .expect("reading the created index definition")
        .map(|row| row.0);

        let index_definition =
            index_definition.expect("the searchVector GIN index exists in the workspace schema");

        assert!(
            index_definition.contains("USING gin"),
            "the DDL is a gin index, not the btree default: {index_definition}"
        );
        assert!(
            index_definition.contains("\"searchVector\""),
            "the DDL indexes the searchVector column: {index_definition}"
        );

        let deleted = run_operation(
            &state,
            workspace_id,
            "deleteOneObject",
            json!({ "id": object_universal }),
        )
        .await;

        assert!(
            deleted.errors.is_empty(),
            "deleteOneObject failed: {}",
            deleted.to_json()
        );

        let remaining = count_bound(
            &state,
            "SELECT count(*)::bigint FROM core.\"searchFieldMetadata\" \
             WHERE \"workspaceId\" = $1 AND \"objectMetadataId\" = $2",
            workspace_id,
            object_id,
        )
        .await;

        assert_eq!(
            remaining, 0,
            "deleting the object removes its search field row"
        );

        let remaining_indexes = count_bound(
            &state,
            "SELECT count(*)::bigint FROM core.\"indexMetadata\" \
             WHERE \"workspaceId\" = $1 AND \"objectMetadataId\" = $2",
            workspace_id,
            object_id,
        )
        .await;

        assert_eq!(
            remaining_indexes, 0,
            "deleting the object removes its searchVector index row"
        );
    }

    #[tokio::test]
    async fn delete_field_cascades_options_index_and_search_vector() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let _guard = TEST_LOCK.lock().await;

        let state = test_state(&url).await;
        let (workspace_id, schema_name) = create_workspace(&state).await;

        let created = run_operation(
            &state,
            workspace_id,
            "createOneObject",
            json!({
                "object": {
                    "nameSingular": "gadget",
                    "namePlural": "gadgets",
                    "labelSingular": "Gadget",
                    "labelPlural": "Gadgets"
                }
            }),
        )
        .await;

        assert!(
            created.errors.is_empty(),
            "createOneObject failed: {}",
            created.to_json()
        );

        let gadget = object_row(&state, workspace_id, "gadget").await;
        let gadget_id = gadget["id"].as_str().unwrap().to_string();
        let gadget_uuid = Uuid::parse_str(&gadget_id).expect("gadget uuid");

        let status_field = run_operation(
            &state,
            workspace_id,
            "createOneField",
            json!({
                "field": {
                    "objectMetadataId": gadget_id,
                    "name": "status",
                    "label": "Status",
                    "type": "SELECT",
                    "isNullable": true,
                    "options": [
                        { "value": "DRAFT", "label": "Draft", "color": "gray", "position": 0 },
                        { "value": "LIVE", "label": "Live", "color": "green", "position": 1 }
                    ]
                }
            }),
        )
        .await;

        assert!(
            status_field.errors.is_empty(),
            "createOneField status failed: {}",
            status_field.to_json()
        );

        let title_field = run_operation(
            &state,
            workspace_id,
            "createOneField",
            json!({
                "field": {
                    "objectMetadataId": gadget_id,
                    "name": "title",
                    "label": "Title",
                    "type": "TEXT",
                    "isNullable": true,
                    "isUnique": true
                }
            }),
        )
        .await;

        assert!(
            title_field.errors.is_empty(),
            "createOneField title failed: {}",
            title_field.to_json()
        );

        let status_node = node(&status_field, "createOneField");
        let status_uuid =
            Uuid::parse_str(status_node["id"].as_str().expect("status id")).expect("status uuid");
        let title_node = node(&title_field, "createOneField");
        let title_id =
            Uuid::parse_str(title_node["id"].as_str().expect("title id")).expect("title id");
        let title_universal = title_node["universalIdentifier"]
            .as_str()
            .expect("title universal identifier")
            .to_string();

        assert!(
            column_exists(&state, &schema_name, "_gadget", "title").await,
            "the title column exists before deletion"
        );

        let option_count = count_bound(
            &state,
            "SELECT count(*)::bigint FROM core.\"fieldMetadataOption\" \
             WHERE \"fieldMetadataId\" = $1 AND \"workspaceId\" = $2",
            status_uuid,
            workspace_id,
        )
        .await;

        assert_eq!(option_count, 2, "the select field carries two options");

        assert!(
            !index_names_for_field(&state, title_id).await.is_empty(),
            "the unique backing index carries an indexFieldMetadata row"
        );

        seed_search_vector_fixture(&state, &schema_name, gadget_uuid, title_id).await;

        crate::metadata::cache::invalidate_workspace_maps(&state, workspace_id).await;

        let deleted = run_operation(
            &state,
            workspace_id,
            "deleteOneField",
            json!({ "id": title_universal }),
        )
        .await;

        assert!(
            deleted.errors.is_empty(),
            "deleteOneField failed: {}",
            deleted.to_json()
        );

        assert!(
            !column_exists(&state, &schema_name, "_gadget", "title").await,
            "the title column is dropped"
        );
        assert!(
            column_exists(&state, &schema_name, "_gadget", "status").await,
            "the status column survives"
        );
        assert!(
            column_exists(&state, &schema_name, "_gadget", "searchVector").await,
            "the searchVector column is rebuilt after the cascade drop"
        );

        let search_rows = count_bound(
            &state,
            "SELECT count(*)::bigint FROM core.\"searchFieldMetadata\" \
             WHERE \"workspaceId\" = $1 AND \"fieldMetadataId\" = $2",
            workspace_id,
            title_id,
        )
        .await;

        assert_eq!(search_rows, 0, "the searchFieldMetadata row is gone");

        assert!(
            index_names_for_field(&state, title_id).await.is_empty(),
            "the indexFieldMetadata rows for the deleted field are gone"
        );

        let expression = search_vector_generation_expression(&state, &schema_name)
            .await
            .expect("the rebuilt searchVector column");

        assert!(
            !expression.contains("\"title\""),
            "the rebuilt searchVector no longer references the deleted column: {expression}"
        );
        assert!(
            expression.contains("searchVector") || expression.contains("name"),
            "the rebuilt searchVector keeps the remaining searchable column: {expression}"
        );

        let remaining_options = count_bound(
            &state,
            "SELECT count(*)::bigint FROM core.\"fieldMetadataOption\" \
             WHERE \"fieldMetadataId\" = $1 AND \"workspaceId\" = $2",
            status_uuid,
            workspace_id,
        )
        .await;

        assert_eq!(
            remaining_options, 2,
            "the surviving field keeps its options"
        );

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA \"{schema_name}\" CASCADE"
        )))
        .execute(&state.core_pool)
        .await
        .expect("dropping the workspace schema");
    }

    async fn seed_search_vector_fixture(
        state: &AppState,
        schema: &str,
        gadget_id: Uuid,
        title_id: Uuid,
    ) {
        let context: (Uuid, Uuid, Uuid) = sqlx::query_as(
            "SELECT o.\"workspaceId\", o.\"applicationId\", f.\"universalIdentifier\" \
             FROM core.\"objectMetadata\" o \
             JOIN core.\"fieldMetadata\" f ON f.\"objectMetadataId\" = o.id AND f.name = 'name' \
             WHERE o.id = $1",
        )
        .bind(gadget_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the gadget workspace and application");

        let ts_vector: (Uuid,) = sqlx::query_as(
            "SELECT id FROM core.\"fieldMetadata\" \
             WHERE \"objectMetadataId\" = $1 AND name = 'searchVector'",
        )
        .bind(gadget_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("the object create path seeds the searchVector field row");

        let ts_vector_id = ts_vector.0;

        let name_id: (Uuid,) = sqlx::query_as(
            "SELECT f.id FROM core.\"fieldMetadata\" f \
             JOIN core.\"objectMetadata\" o ON o.id = f.\"objectMetadataId\" \
             WHERE o.id = $1 AND f.name = 'name'",
        )
        .bind(gadget_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the name field id");

        let label_rows = count_bound(
            state,
            "SELECT count(*)::bigint FROM core.\"searchFieldMetadata\" \
             WHERE \"objectMetadataId\" = $1 AND \"fieldMetadataId\" = $2",
            gadget_id,
            name_id.0,
        )
        .await;

        assert_eq!(
            label_rows, 1,
            "the object create path seeds the label field's search row"
        );

        let search_universal = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"searchFieldMetadata\" \
             (id, \"objectMetadataId\", \"fieldMetadataId\", \"workspaceId\", \
              \"universalIdentifier\", \"applicationId\", \"position\", \
              \"tsVectorFieldMetadataId\") \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(search_universal)
        .bind(gadget_id)
        .bind(title_id)
        .bind(context.0)
        .bind(search_universal)
        .bind(context.1)
        .bind(1.0)
        .bind(ts_vector_id)
        .execute(&state.core_pool)
        .await
        .expect("seeding a search field row");

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "ALTER TABLE \"{schema}\".\"_gadget\" DROP COLUMN IF EXISTS \"searchVector\""
        )))
        .execute(&state.core_pool)
        .await
        .expect("dropping the seeded searchVector column");

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "ALTER TABLE \"{schema}\".\"_gadget\" ADD COLUMN \"searchVector\" tsvector \
             GENERATED ALWAYS AS (to_tsvector('simple', \
             COALESCE(public.unaccent_immutable(\"name\"), '') || ' ' || \
             COALESCE(public.unaccent_immutable(\"title\"), ''))) STORED"
        )))
        .execute(&state.core_pool)
        .await
        .expect("adding the searchVector generated column");
    }

    async fn run_view_mutation(
        state: &AppState,
        workspace_id: Uuid,
        name: &str,
        arguments: Vec<(&str, Value)>,
    ) -> ResponsePayload {
        let selected = FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: arguments
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        };
        let variables = json!({});
        let ctx = OperationContext {
            state,
            workspace_id,
            auth: None,
            selection: &selected,
            variables: &variables,
            is_query: false,
        };

        dispatch(&ctx).await
    }

    fn view_auth_context(
        workspace_id: Uuid,
        user_workspace_id: Option<Uuid>,
    ) -> crate::auth::middleware::AuthContext {
        crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(workspace_id),
            user_workspace_id,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: Some("password".to_string()),
            application: None,
            is_impersonating: false,
        }
    }

    fn view_api_key_context(
        workspace_id: Uuid,
        api_key_id: Option<Uuid>,
    ) -> crate::auth::middleware::AuthContext {
        crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::ApiKey,
            user_id: None,
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    async fn validation_rule_auth_context(
        state: &AppState,
        workspace_id: Uuid,
        grant_data_model: bool,
    ) -> crate::auth::middleware::AuthContext {
        let user_id = Uuid::new_v4();
        let user_workspace_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"user\" (id, email, \"passwordHash\", \"isEmailVerified\", \
             \"firstName\", \"lastName\") VALUES ($1, $2, 'hash', true, 'Validation', 'Member')",
        )
        .bind(user_id)
        .bind(format!("validation-{user_id}@nudge.test"))
        .execute(&state.core_pool)
        .await
        .expect("insert validation-rule test user");
        sqlx::query(
            "INSERT INTO core.\"userWorkspace\" (id, \"userId\", \"workspaceId\", locale) \
             VALUES ($1, $2, $3, 'en')",
        )
        .bind(user_workspace_id)
        .bind(user_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("insert validation-rule test workspace membership");

        if grant_data_model {
            let role_id: Uuid =
                sqlx::query_scalar("SELECT \"defaultRoleId\" FROM core.workspace WHERE id = $1")
                    .bind(workspace_id)
                    .fetch_one(&state.core_pool)
                    .await
                    .expect("read validation-rule test role");
            let permission_flag_id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO core.\"roleTarget\" \
                 (id, \"universalIdentifier\", \"workspaceId\", \"roleId\", \"userWorkspaceId\", \"applicationId\") \
                 VALUES ($1, $2, $3, $4, $5, (SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $3))",
            )
            .bind(Uuid::new_v4())
            .bind(Uuid::new_v4())
            .bind(workspace_id)
            .bind(role_id)
            .bind(user_workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("grant test member the default role");
            sqlx::query(
                "INSERT INTO core.\"permissionFlag\" \
                 (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \"permissionType\") \
                 VALUES ($1, $2, (SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $2), $3, 'DATA_MODEL', 'Data model', 'SETTINGS')",
            )
            .bind(permission_flag_id)
            .bind(workspace_id)
            .bind(Uuid::new_v4())
            .execute(&state.core_pool)
            .await
            .expect("create DATA_MODEL permission flag");
            sqlx::query(
                "INSERT INTO core.\"rolePermissionFlag\" \
                 (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \"permissionFlagId\") \
                 VALUES ($1, $2, $3, $4, (SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $3), $5)",
            )
            .bind(Uuid::new_v4())
            .bind(role_id)
            .bind(workspace_id)
            .bind(Uuid::new_v4())
            .bind(permission_flag_id)
            .execute(&state.core_pool)
            .await
            .expect("grant DATA_MODEL to test role");
        }

        crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: Some("password".to_string()),
            application: None,
            is_impersonating: false,
        }
    }

    async fn run_operation_with_auth(
        state: &AppState,
        workspace_id: Uuid,
        name: &str,
        input: Value,
        auth: Option<&crate::auth::middleware::AuthContext>,
    ) -> ResponsePayload {
        let selection = selection(name, input);
        let variables = json!({});
        let ctx = OperationContext {
            state,
            workspace_id,
            auth,
            selection: &selection,
            variables: &variables,
            is_query: false,
        };

        dispatch(&ctx).await
    }

    async fn run_field_with_auth(
        state: &AppState,
        workspace_id: Uuid,
        name: &str,
        arguments: Vec<(&str, Value)>,
        is_query: bool,
        auth: Option<&crate::auth::middleware::AuthContext>,
    ) -> ResponsePayload {
        let selected = selection_with_arguments(name, arguments);
        let variables = json!({});
        let ctx = OperationContext {
            state,
            workspace_id,
            auth,
            selection: &selected,
            variables: &variables,
            is_query,
        };
        dispatch(&ctx).await
    }

    async fn run_view_query(
        state: &AppState,
        workspace_id: Uuid,
        name: &str,
        arguments: Vec<(&str, Value)>,
    ) -> ResponsePayload {
        let selected = FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: arguments
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        };
        let variables = json!({});
        let ctx = OperationContext {
            state,
            workspace_id,
            auth: None,
            selection: &selected,
            variables: &variables,
            is_query: true,
        };

        dispatch(&ctx).await
    }

    fn first_error_message(payload: &ResponsePayload) -> String {
        payload
            .errors
            .first()
            .map(|error| error.message.clone())
            .unwrap_or_default()
    }

    struct SelectFieldFixture<'a> {
        id: Uuid,
        name: &'a str,
        label: &'a str,
        options: &'a [&'a str],
    }

    async fn insert_select_field(
        state: &AppState,
        workspace_id: Uuid,
        application_id: Uuid,
        object_id: Uuid,
        field: SelectFieldFixture<'_>,
    ) {
        sqlx::query(
            "INSERT INTO core.\"fieldMetadata\" \
             (id, \"objectMetadataId\", type, name, label, \"workspaceId\", \
              \"universalIdentifier\", \"applicationId\", \"isNullable\") \
             VALUES ($1, $2, 'SELECT', $3, $4, $5, $6, $7, true)",
        )
        .bind(field.id)
        .bind(object_id)
        .bind(field.name)
        .bind(field.label)
        .bind(workspace_id)
        .bind(field.id)
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the select fixture field");

        for (position, value) in field.options.iter().enumerate() {
            let option_id = Uuid::new_v4();

            sqlx::query(
                "INSERT INTO core.\"fieldMetadataOption\" \
                 (id, \"universalIdentifier\", \"fieldMetadataId\", value, label, \"workspaceId\", \
                  \"applicationId\", position, \"isActive\") \
                 VALUES ($1, $2, $3, $4, $4, $5, $6, $7, true)",
            )
            .bind(option_id)
            .bind(option_id)
            .bind(field.id)
            .bind(*value)
            .bind(workspace_id)
            .bind(application_id)
            .bind(position as f64)
            .execute(&state.core_pool)
            .await
            .expect("inserting the select fixture option");
        }
    }

    #[tokio::test]
    async fn view_mutations_create_update_and_destroy_a_named_view() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, object_id, field_id) =
            view_fixture(&state, workspace_id, "person").await;
        let stage_field_id = ranked_id(workspace_id, 150);
        insert_select_field(
            &state,
            workspace_id,
            application_id,
            object_id,
            SelectFieldFixture {
                id: stage_field_id,
                name: "stage",
                label: "Stage",
                options: &["NEW", "WON"],
            },
        )
        .await;
        let view_id = ranked_id(workspace_id, 101);

        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "  Active   people ",
                "icon": "IconFilter",
                "type": "TABLE",
                "position": 3.0,
            }),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "createView failed: {}",
            created.to_json()
        );
        let view = node(&created, "createView");
        assert_eq!(view["id"], view_id.to_string());
        assert_eq!(view["name"], "Active people");
        assert_eq!(view["key"], Value::Null);
        assert_eq!(view["type"], "TABLE");
        assert_eq!(view["icon"], "IconFilter");
        assert_eq!(view["visibility"], "WORKSPACE");
        assert_eq!(view["position"], json!(3));
        assert_eq!(view["groupLoadLimit"], json!(8));
        assert_eq!(view["isCompact"], json!(false));
        assert_eq!(view["openRecordIn"], "SIDE_PANEL");
        assert_eq!(view["isActive"], json!(true));
        assert!(view["createdAt"].as_str().is_some());

        let fields = run_view_mutation(
            &state,
            workspace_id,
            "createManyViewFields",
            vec![(
                "inputs",
                json!([
                    {
                        "viewId": view_id.to_string(),
                        "fieldMetadataId": field_id.to_string(),
                        "size": 120,
                        "isVisible": true,
                    },
                    {
                        "viewId": view_id.to_string(),
                        "fieldMetadataId": stage_field_id.to_string(),
                        "size": 90,
                        "aggregateOperation": "COUNT",
                    }
                ]),
            )],
        )
        .await;
        assert!(
            fields.errors.is_empty(),
            "createManyViewFields failed: {}",
            fields.to_json()
        );
        let created_fields = node(&fields, "createManyViewFields");
        let columns = created_fields
            .as_array()
            .expect("createManyViewFields returns a list")
            .iter()
            .map(|field| {
                (
                    field["fieldMetadataId"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    field["position"].as_f64().unwrap_or_default(),
                    field["size"].as_i64().unwrap_or_default(),
                    field["isCanonical"].as_bool().unwrap_or(false),
                    field["aggregateOperation"].as_str().map(str::to_string),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            columns,
            vec![
                (field_id.to_string(), 0.0, 120, true, None),
                (
                    stage_field_id.to_string(),
                    1.0,
                    90,
                    true,
                    Some("COUNT".to_string())
                ),
            ]
        );

        let filter = run_operation(
            &state,
            workspace_id,
            "createViewFilter",
            json!({
                "viewId": view_id.to_string(),
                "fieldMetadataId": stage_field_id.to_string(),
                "operand": "IS",
                "value": "NEW",
            }),
        )
        .await;
        assert!(
            filter.errors.is_empty(),
            "createViewFilter failed: {}",
            filter.to_json()
        );
        let filter_node = node(&filter, "createViewFilter");
        assert_eq!(filter_node["operand"], "IS");
        assert_eq!(filter_node["value"], json!("NEW"));
        assert_eq!(filter_node["positionInViewFilterGroup"], json!(0));
        let filter_id = filter_node["id"].as_str().unwrap_or_default().to_string();

        let second_filter = run_operation(
            &state,
            workspace_id,
            "createViewFilter",
            json!({
                "viewId": view_id.to_string(),
                "fieldMetadataId": field_id.to_string(),
                "operand": "CONTAINS",
                "value": "Ada",
            }),
        )
        .await;
        assert_eq!(
            node(&second_filter, "createViewFilter")["positionInViewFilterGroup"],
            json!(1)
        );

        let sort = run_operation(
            &state,
            workspace_id,
            "createViewSort",
            json!({
                "viewId": view_id.to_string(),
                "fieldMetadataId": field_id.to_string(),
                "direction": "DESC",
            }),
        )
        .await;
        assert!(
            sort.errors.is_empty(),
            "createViewSort failed: {}",
            sort.to_json()
        );
        assert_eq!(node(&sort, "createViewSort")["direction"], "DESC");

        let renamed = run_view_mutation(
            &state,
            workspace_id,
            "updateView",
            vec![
                ("id", json!(view_id.to_string())),
                (
                    "input",
                    json!({
                        "name": "Renamed view",
                        "icon": "IconFlag",
                        "position": 7.5,
                        "groupLoadLimit": 25,
                        "key": "INDEX",
                    }),
                ),
            ],
        )
        .await;
        assert!(
            renamed.errors.is_empty(),
            "updateView failed: {}",
            renamed.to_json()
        );
        let updated = node(&renamed, "updateView");
        assert_eq!(updated["name"], "Renamed view");
        assert_eq!(updated["icon"], "IconFlag");
        assert_eq!(updated["position"], json!(7.5));
        assert_eq!(updated["groupLoadLimit"], json!(25));
        assert_eq!(updated["key"], Value::Null);

        let updated_filter = run_operation(
            &state,
            workspace_id,
            "updateViewFilter",
            json!({ "id": filter_id, "operand": "IS_NOT", "value": "WON" }),
        )
        .await;
        assert!(
            updated_filter.errors.is_empty(),
            "updateViewFilter failed: {}",
            updated_filter.to_json()
        );
        assert_eq!(
            node(&updated_filter, "updateViewFilter")["operand"],
            "IS_NOT"
        );

        let views = run_query(
            &state,
            workspace_id,
            r#"query { getViews { id name type icon visibility position } }"#,
        )
        .await;
        assert!(views.errors.is_empty(), "views failed: {}", views.to_json());
        assert_eq!(node(&views, "getViews")[0]["name"], "Renamed view");

        let placeholder_id = ranked_id(workspace_id, 103);
        let placeholder = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": placeholder_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "All {objectLabelPlural}",
                "icon": "IconList",
            }),
        )
        .await;
        assert!(
            placeholder.errors.is_empty(),
            "placeholder createView failed: {}",
            placeholder.to_json()
        );
        assert_eq!(node(&placeholder, "createView")["name"], "All Persons");

        let resolved = run_query(&state, workspace_id, r#"query { getViews { id name } }"#).await;
        assert!(
            node(&resolved, "getViews")
                .as_array()
                .expect("the views list has items")
                .iter()
                .any(|view| view["name"] == "All Persons"),
            "the views query resolves the stored placeholder"
        );

        let dropped_placeholder = run_view_mutation(
            &state,
            workspace_id,
            "destroyView",
            vec![("id", json!(placeholder_id.to_string()))],
        )
        .await;
        assert!(
            dropped_placeholder.errors.is_empty(),
            "destroyView of the placeholder failed: {}",
            dropped_placeholder.to_json()
        );

        let kanban_id = ranked_id(workspace_id, 102);
        let kanban = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": kanban_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "By stage",
                "icon": "IconLayoutKanban",
                "type": "KANBAN",
                "mainGroupByFieldMetadataId": stage_field_id.to_string(),
            }),
        )
        .await;
        assert!(
            kanban.errors.is_empty(),
            "kanban createView failed: {}",
            kanban.to_json()
        );
        assert_eq!(node(&kanban, "createView")["isCompact"], json!(false));

        let groups: Vec<(String, f64, bool)> = sqlx::query_as(
            "SELECT \"fieldValue\", position, \"isVisible\" FROM core.\"viewGroup\" \
             WHERE \"viewId\" = $1 ORDER BY position",
        )
        .bind(kanban_id)
        .fetch_all(&state.core_pool)
        .await
        .expect("reading the seeded view groups");
        assert_eq!(
            groups,
            vec![
                ("NEW".to_string(), 0.0, true),
                ("WON".to_string(), 1.0, true),
                (String::new(), 2.0, true),
            ]
        );

        let destroyed = run_view_mutation(
            &state,
            workspace_id,
            "destroyView",
            vec![("id", json!(view_id.to_string()))],
        )
        .await;
        assert!(
            destroyed.errors.is_empty(),
            "destroyView failed: {}",
            destroyed.to_json()
        );
        assert_eq!(node(&destroyed, "destroyView"), json!(true));

        let orphaned: (i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM core.\"viewField\" WHERE \"viewId\" = $1), \
                    (SELECT count(*) FROM core.\"viewFilter\" WHERE \"viewId\" = $1), \
                    (SELECT count(*) FROM core.\"viewSort\" WHERE \"viewId\" = $1)",
        )
        .bind(view_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the children of the destroyed view");
        assert_eq!(orphaned, (0, 0, 0));

        let remaining = run_query(&state, workspace_id, r#"query { getViews { id } }"#).await;
        assert_eq!(
            list_ids(&node(&remaining, "getViews")),
            vec![kanban_id.to_string()]
        );

        let last_view_error = run_view_mutation(
            &state,
            workspace_id,
            "destroyView",
            vec![("id", json!(kanban_id.to_string()))],
        )
        .await;
        assert_eq!(
            first_error_message(&last_view_error),
            "Cannot delete the only view for this object"
        );
    }

    #[tokio::test]
    async fn view_creation_guards_reject_reserved_keys_and_invalid_shapes() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, field_id) = view_fixture(&state, workspace_id, "person").await;
        let base = json!({
            "objectMetadataId": object_id.to_string(),
            "name": "Guard view",
            "icon": "IconList",
        });
        let base = base
            .as_object()
            .expect("the base input is an object")
            .clone();

        let mut reserved = base.clone();
        reserved.insert("key".to_string(), json!("INDEX"));
        let reserved =
            run_operation(&state, workspace_id, "createView", Value::Object(reserved)).await;
        assert_eq!(
            first_error_message(&reserved),
            "The INDEX view key is reserved for the engine-owned default view; remove the key from the view definition"
        );

        let mut engine_owned = base.clone();
        engine_owned.insert("key".to_string(), json!("INDEX"));
        engine_owned.insert("isSystemSideEffect".to_string(), json!(true));
        let seeded = run_operation(
            &state,
            workspace_id,
            "createView",
            Value::Object(engine_owned.clone()),
        )
        .await;
        assert!(
            seeded.errors.is_empty(),
            "system side effect createView failed: {}",
            seeded.to_json()
        );
        assert_eq!(node(&seeded, "createView")["key"], "INDEX");
        let duplicate_key = run_operation(
            &state,
            workspace_id,
            "createView",
            Value::Object(engine_owned),
        )
        .await;
        assert_eq!(
            first_error_message(&duplicate_key),
            "Object already has a view with the INDEX key"
        );

        let mut unknown_object = Map::new();
        unknown_object.insert(
            "objectMetadataId".to_string(),
            json!(Uuid::new_v4().to_string()),
        );
        unknown_object.insert("name".to_string(), json!("Missing object"));
        unknown_object.insert("icon".to_string(), json!("IconList"));
        let unknown = run_operation(
            &state,
            workspace_id,
            "createView",
            Value::Object(unknown_object),
        )
        .await;
        assert_eq!(first_error_message(&unknown), "Object metadata not found");

        let mut kanban_without_group = base.clone();
        kanban_without_group.insert("type".to_string(), json!("KANBAN"));
        let missing_group = run_operation(
            &state,
            workspace_id,
            "createView",
            Value::Object(kanban_without_group),
        )
        .await;
        assert_eq!(
            first_error_message(&missing_group),
            "Kanban view must have a main group by field"
        );

        let mut calendar_without_layout = base.clone();
        calendar_without_layout.insert("type".to_string(), json!("CALENDAR"));
        let missing_calendar = run_operation(
            &state,
            workspace_id,
            "createView",
            Value::Object(calendar_without_layout),
        )
        .await;
        assert_eq!(
            first_error_message(&missing_calendar),
            "Calendar views require a calendar layout and a date field"
        );

        let mut bad_limit = base.clone();
        bad_limit.insert("groupLoadLimit".to_string(), json!(7));
        let bad_limit =
            run_operation(&state, workspace_id, "createView", Value::Object(bad_limit)).await;
        assert_eq!(
            first_error_message(&bad_limit),
            "Unsupported groupLoadLimit 7, expected one of 8, 25, 50, 100"
        );

        let view_id = ranked_id(workspace_id, 201);
        let mut with_id = base.clone();
        with_id.insert("id".to_string(), json!(view_id.to_string()));
        let created =
            run_operation(&state, workspace_id, "createView", Value::Object(with_id)).await;
        assert!(
            created.errors.is_empty(),
            "createView failed: {}",
            created.to_json()
        );

        let mut duplicate = base.clone();
        duplicate.insert(
            "universalIdentifier".to_string(),
            json!(view_id.to_string()),
        );
        let duplicate =
            run_operation(&state, workspace_id, "createView", Value::Object(duplicate)).await;
        assert_eq!(
            first_error_message(&duplicate),
            "View with same universal identifier already exists"
        );

        let canonical = run_operation(
            &state,
            workspace_id,
            "createViewField",
            json!({ "viewId": view_id.to_string(), "fieldMetadataId": field_id.to_string() }),
        )
        .await;
        assert!(
            canonical.errors.is_empty(),
            "createViewField failed: {}",
            canonical.to_json()
        );
        let view_field_id = node(&canonical, "createViewField")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let duplicate_field = run_operation(
            &state,
            workspace_id,
            "createViewField",
            json!({ "viewId": view_id.to_string(), "fieldMetadataId": field_id.to_string() }),
        )
        .await;
        assert_eq!(
            first_error_message(&duplicate_field),
            "A canonical view field already exists for this field and view"
        );

        let hidden_field = run_operation(
            &state,
            workspace_id,
            "updateViewField",
            json!({ "id": view_field_id, "isVisible": false, "size": 240 }),
        )
        .await;
        assert!(
            hidden_field.errors.is_empty(),
            "updateViewField failed: {}",
            hidden_field.to_json()
        );
        assert_eq!(
            node(&hidden_field, "updateViewField")["isVisible"],
            json!(false)
        );
        assert_eq!(node(&hidden_field, "updateViewField")["size"], json!(240));

        let destroyed_field = run_operation(
            &state,
            workspace_id,
            "destroyViewField",
            json!({ "id": view_field_id }),
        )
        .await;
        assert_eq!(
            node(&destroyed_field, "destroyViewField")["id"],
            view_field_id
        );

        let bad_operand = run_operation(
            &state,
            workspace_id,
            "createViewFilter",
            json!({
                "viewId": view_id.to_string(),
                "fieldMetadataId": field_id.to_string(),
                "operand": "LIKE",
                "value": "Ada",
            }),
        )
        .await;
        assert_eq!(
            first_error_message(&bad_operand),
            "Field \"operand\" must be one of IS, IS_NOT_NULL, IS_NOT, LESS_THAN_OR_EQUAL, \
             GREATER_THAN_OR_EQUAL, IS_BEFORE, IS_AFTER, CONTAINS, DOES_NOT_CONTAIN, IS_EMPTY, \
             IS_NOT_EMPTY, IS_RELATIVE, IS_IN_PAST, IS_IN_FUTURE, IS_TODAY, VECTOR_SEARCH"
        );

        let foreign_field = run_operation(
            &state,
            workspace_id,
            "createViewSort",
            json!({
                "viewId": view_id.to_string(),
                "fieldMetadataId": Uuid::new_v4().to_string(),
                "direction": "ASC",
            }),
        )
        .await;
        assert!(first_error_message(&foreign_field).contains("not found on the view object"));

        let group = run_operation(
            &state,
            workspace_id,
            "createViewFilterGroup",
            json!({ "viewId": view_id.to_string(), "logicalOperator": "OR" }),
        )
        .await;
        assert!(
            group.errors.is_empty(),
            "createViewFilterGroup failed: {}",
            group.to_json()
        );
        let group_id = node(&group, "createViewFilterGroup")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert_eq!(
            node(&group, "createViewFilterGroup")["logicalOperator"],
            "OR"
        );

        let grouped_filter = run_operation(
            &state,
            workspace_id,
            "createViewFilter",
            json!({
                "viewId": view_id.to_string(),
                "viewFilterGroupId": group_id,
                "fieldMetadataId": field_id.to_string(),
                "operand": "IS_EMPTY",
                "value": true,
            }),
        )
        .await;
        assert_eq!(
            node(&grouped_filter, "createViewFilter")["viewFilterGroupId"],
            group_id
        );

        let flipped_group = run_operation(
            &state,
            workspace_id,
            "updateViewFilterGroup",
            json!({ "id": group_id, "logicalOperator": "NOT" }),
        )
        .await;
        assert_eq!(
            node(&flipped_group, "updateViewFilterGroup")["logicalOperator"],
            "NOT"
        );

        let dropped_group = run_view_mutation(
            &state,
            workspace_id,
            "destroyViewFilterGroup",
            vec![("id", json!(group_id))],
        )
        .await;
        assert_eq!(node(&dropped_group, "destroyViewFilterGroup"), json!(true));
        let cascaded: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"viewFilter\" WHERE \"viewFilterGroupId\" = $1",
        )
        .bind(Uuid::parse_str(&group_id).expect("the group id is a uuid"))
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the filters of the destroyed group");
        assert_eq!(cascaded.0, 0);

        let dropped_sort = run_operation(
            &state,
            workspace_id,
            "destroyViewSort",
            json!({ "id": Uuid::new_v4().to_string() }),
        )
        .await;
        assert_eq!(node(&dropped_sort, "destroyViewSort"), json!(false));
    }

    #[tokio::test]
    async fn the_upstream_view_roots_return_plain_lists_filtered_by_object() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, field_id) = view_fixture(&state, workspace_id, "person").await;
        let view_id = ranked_id(workspace_id, 301);

        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "Upstream view",
                "icon": "IconTable",
            }),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "createView failed: {}",
            created.to_json()
        );

        let field = run_operation(
            &state,
            workspace_id,
            "createViewField",
            json!({ "viewId": view_id.to_string(), "fieldMetadataId": field_id.to_string() }),
        )
        .await;
        assert!(
            field.errors.is_empty(),
            "createViewField failed: {}",
            field.to_json()
        );
        let view_field_id = node(&field, "createViewField")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let views = run_view_query(
            &state,
            workspace_id,
            "getViews",
            vec![("objectMetadataId", json!(object_id.to_string()))],
        )
        .await;
        assert!(
            views.errors.is_empty(),
            "getViews failed: {}",
            views.to_json()
        );
        let listed = node(&views, "getViews");
        assert!(
            listed.is_array(),
            "the upstream root returns a plain list, got {listed}"
        );
        assert_eq!(listed.as_array().map(|items| items.len()), Some(1));
        assert_eq!(listed[0]["id"], view_id.to_string());

        let by_type = run_view_query(
            &state,
            workspace_id,
            "getViews",
            vec![("viewTypes", json!(["TABLE"]))],
        )
        .await;
        assert_eq!(
            node(&by_type, "getViews")
                .as_array()
                .map(|items| items.len()),
            Some(1)
        );

        let other_type = run_view_query(
            &state,
            workspace_id,
            "getViews",
            vec![("viewTypes", json!(["KANBAN"]))],
        )
        .await;
        assert_eq!(
            node(&other_type, "getViews")
                .as_array()
                .map(|items| items.len()),
            Some(0)
        );

        let single = run_view_query(
            &state,
            workspace_id,
            "getView",
            vec![("id", json!(view_id.to_string()))],
        )
        .await;
        assert_eq!(node(&single, "getView")["name"], "Upstream view");

        let fields = run_view_query(
            &state,
            workspace_id,
            "getViewFields",
            vec![("viewId", json!(view_id.to_string()))],
        )
        .await;
        let listed_fields = node(&fields, "getViewFields");
        assert!(
            listed_fields.is_array(),
            "getViewFields returns a plain list"
        );
        assert_eq!(listed_fields[0]["id"], view_field_id);

        let one_field = run_view_query(
            &state,
            workspace_id,
            "getViewField",
            vec![("id", json!(view_field_id))],
        )
        .await;
        assert_eq!(node(&one_field, "getViewField")["id"], view_field_id);

        let filters = run_view_query(
            &state,
            workspace_id,
            "getViewFilters",
            vec![("viewId", json!(view_id.to_string()))],
        )
        .await;
        assert!(node(&filters, "getViewFilters").is_array());

        let sorts = run_view_query(
            &state,
            workspace_id,
            "getViewSorts",
            vec![("viewId", json!(view_id.to_string()))],
        )
        .await;
        assert!(
            node(&sorts, "getViewSorts").is_array(),
            "getViewSorts failed: {}",
            sorts.to_json()
        );
    }

    #[tokio::test]
    async fn get_views_serves_the_upstream_operation_name_and_view_types_argument() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, _) = view_fixture(&state, workspace_id, "person").await;
        let view_id = ranked_id(workspace_id, 311);

        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "Find all views",
                "icon": "IconTable",
            }),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "createView failed: {}",
            created.to_json()
        );

        let payload = run_query_with_variables(
            &state,
            workspace_id,
            "query FindAllViews($viewTypes: [ViewType!]) { getViews(viewTypes: $viewTypes) \
             { id type isCompact shouldDisplayGroupsAsTabs kanbanColumnWidth groupLoadLimit \
             anyFieldFilterValue calendarFieldMetadataId calendarEndFieldMetadataId \
             calendarLayout applicationId universalIdentifier isActive } }",
            json!({ "viewTypes": ["TABLE"] }),
        )
        .await;
        assert!(
            payload.errors.is_empty(),
            "getViews failed: {}",
            payload.to_json()
        );
        let views = node(&payload, "getViews");
        let items = views
            .as_array()
            .expect("the upstream root returns a plain list");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["id"], view_id.to_string());
        assert_eq!(items[0]["type"], "TABLE");
        assert_eq!(items[0]["isCompact"], json!(false));
        assert_eq!(items[0]["shouldDisplayGroupsAsTabs"], json!(false));
        assert_eq!(items[0]["groupLoadLimit"], json!(8));
        assert_eq!(items[0]["isActive"], json!(true));
        assert_eq!(items[0]["universalIdentifier"], view_id.to_string());

        let widgets = run_query_with_variables(
            &state,
            workspace_id,
            "query FindFieldsWidgetViews($viewTypes: [ViewType!]) { getViews(viewTypes: $viewTypes) { id type } }",
            json!({ "viewTypes": ["FIELDS_WIDGET"] }),
        )
        .await;
        assert!(
            node(&widgets, "getViews")
                .as_array()
                .map(|items| items.is_empty())
                .unwrap_or(false),
            "the FIELDS_WIDGET batch must stay empty without widget views"
        );

        let rejected = run_query_with_variables(
            &state,
            workspace_id,
            "query FindUnknownViewTypes($viewTypes: [ViewType!]) { getViews(viewTypes: $viewTypes) { id type } }",
            json!({ "viewTypes": ["NOT_A_TYPE"] }),
        )
        .await;
        assert_eq!(
            rejected.errors[0].code,
            "BAD_USER_INPUT",
            "an unknown view type must fail like the reference: {}",
            rejected.to_json()
        );
        assert_eq!(
            rejected.errors[0].message,
            "Value \"NOT_A_TYPE\" does not exist in \"ViewType\" enum."
        );
    }

    #[tokio::test]
    async fn the_view_and_view_field_nodes_answer_the_reference_workspace_keys() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, object_id, field_id) =
            view_fixture(&state, workspace_id, "person").await;
        let view_id = ranked_id(workspace_id, 331);
        let view_field_id = ranked_id(workspace_id, 332);

        insert_view(
            &state,
            workspace_id,
            application_id,
            object_id,
            ViewSeed {
                id: view_id,
                name: "Keyed view",
                key: Some("INDEX"),
                position: 0.0,
                created_at: chrono::Utc::now(),
                deleted: false,
            },
        )
        .await;
        insert_view_field(
            &state,
            workspace_id,
            application_id,
            ViewFieldSeed {
                field_id,
                view_id,
                id: view_field_id,
                position: 1.0,
                deleted: false,
            },
        )
        .await;

        let payload = run_query_with_variables(
            &state,
            workspace_id,
            "query ViewWorkspaceKeys($viewTypes: [ViewType!]) { getViews(viewTypes: $viewTypes) { \
             id workspaceId isSystemSideEffect deletedAt viewFields { id workspaceId applicationId \
             universalIdentifier isSystemSideEffect isOverridden aggregateOperation createdAt \
             updatedAt deletedAt } } }",
            json!({ "viewTypes": ["TABLE"] }),
        )
        .await;
        assert!(
            payload.errors.is_empty(),
            "the reference view keys must be selectable: {}",
            payload.to_json()
        );
        let views = node(&payload, "getViews")
            .as_array()
            .expect("getViews returns a list")
            .clone();
        assert_eq!(views.len(), 1);
        let view = &views[0];
        assert_eq!(view["workspaceId"], workspace_id.to_string());
        assert_eq!(view["isSystemSideEffect"], json!(false));
        assert_eq!(view["deletedAt"], Value::Null);

        let fields = view["viewFields"].as_array().expect("viewFields is a list");
        assert_eq!(fields.len(), 1);
        let field = &fields[0];
        assert_eq!(field["workspaceId"], workspace_id.to_string());
        assert_eq!(field["applicationId"], application_id.to_string());
        assert_eq!(field["universalIdentifier"], view_field_id.to_string());
        assert_eq!(field["isSystemSideEffect"], json!(false));
        assert_eq!(field["isOverridden"], json!(false));
        assert_eq!(field["deletedAt"], Value::Null);
        assert_eq!(field["aggregateOperation"], Value::Null);
        assert!(
            field["createdAt"]
                .as_str()
                .is_some_and(|text| text.ends_with('Z')),
            "createdAt must be the reference's ISO instant: {}",
            field["createdAt"]
        );
        assert!(
            field["updatedAt"]
                .as_str()
                .is_some_and(|text| text.ends_with('Z')),
            "updatedAt must be the reference's ISO instant: {}",
            field["updatedAt"]
        );
    }

    #[tokio::test]
    async fn get_views_nests_the_view_children_into_the_view_selection() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, field_id) = view_fixture(&state, workspace_id, "person").await;
        let view_id = ranked_id(workspace_id, 321);
        let plain_view_id = ranked_id(workspace_id, 322);

        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "Nested children",
                "icon": "IconTable",
                "mainGroupByFieldMetadataId": field_id.to_string(),
            }),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "createView failed: {}",
            created.to_json()
        );

        let plain_view = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": plain_view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "Bare view",
                "icon": "IconTable",
            }),
        )
        .await;
        assert!(
            plain_view.errors.is_empty(),
            "the bare createView failed: {}",
            plain_view.to_json()
        );

        let view_field = run_operation(
            &state,
            workspace_id,
            "createViewField",
            json!({ "viewId": view_id.to_string(), "fieldMetadataId": field_id.to_string() }),
        )
        .await;
        assert!(
            view_field.errors.is_empty(),
            "createViewField failed: {}",
            view_field.to_json()
        );
        let view_field_id = node(&view_field, "createViewField")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let field_group = run_operation(
            &state,
            workspace_id,
            "createViewFieldGroup",
            json!({ "viewId": view_id.to_string(), "name": "Contact" }),
        )
        .await;
        assert!(
            field_group.errors.is_empty(),
            "createViewFieldGroup failed: {}",
            field_group.to_json()
        );
        let field_group_id = node(&field_group, "createViewFieldGroup")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let grouped_field = run_operation(
            &state,
            workspace_id,
            "updateViewField",
            json!({ "id": view_field_id, "viewFieldGroupId": field_group_id }),
        )
        .await;
        assert!(
            grouped_field.errors.is_empty(),
            "updateViewField failed: {}",
            grouped_field.to_json()
        );

        let filter_group = run_operation(
            &state,
            workspace_id,
            "createViewFilterGroup",
            json!({ "viewId": view_id.to_string(), "logicalOperator": "OR" }),
        )
        .await;
        assert!(
            filter_group.errors.is_empty(),
            "createViewFilterGroup failed: {}",
            filter_group.to_json()
        );
        let filter_group_id = node(&filter_group, "createViewFilterGroup")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let grouped_filter = run_operation(
            &state,
            workspace_id,
            "createViewFilter",
            json!({
                "viewId": view_id.to_string(),
                "viewFilterGroupId": filter_group_id,
                "fieldMetadataId": field_id.to_string(),
                "operand": "IS_EMPTY",
                "value": true,
            }),
        )
        .await;
        assert!(
            grouped_filter.errors.is_empty(),
            "createViewFilter failed: {}",
            grouped_filter.to_json()
        );

        let sort = run_operation(
            &state,
            workspace_id,
            "createViewSort",
            json!({
                "viewId": view_id.to_string(),
                "fieldMetadataId": field_id.to_string(),
                "direction": "DESC",
            }),
        )
        .await;
        assert!(
            sort.errors.is_empty(),
            "createViewSort failed: {}",
            sort.to_json()
        );

        let payload = run_query_with_variables(
            &state,
            workspace_id,
            "query FindAllViews($viewTypes: [ViewType!]) { getViews(viewTypes: $viewTypes) \
             { id viewFields { id viewFieldGroupId } \
             viewFieldGroups { id name viewFields { id } } \
             viewFilters { id operand viewFilterGroupId } \
             viewFilterGroups { id logicalOperator } \
             viewSorts { id direction } \
             viewGroups { id fieldValue } } }",
            json!({ "viewTypes": ["TABLE"] }),
        )
        .await;
        assert!(
            payload.errors.is_empty(),
            "the nested getViews failed: {}",
            payload.to_json()
        );
        let views = node(&payload, "getViews")
            .as_array()
            .expect("the nested getViews returns a plain list")
            .clone();

        let nested = views
            .iter()
            .find(|view| view["id"] == view_id.to_string())
            .expect("the grouped view");
        assert_eq!(
            nested["viewFields"][0]["id"],
            Value::String(view_field_id.clone())
        );
        assert_eq!(nested["viewFields"][0]["viewFieldGroupId"], field_group_id);
        assert_eq!(nested["viewFieldGroups"][0]["id"], field_group_id);
        assert_eq!(nested["viewFieldGroups"][0]["name"], "Contact");
        assert_eq!(
            nested["viewFieldGroups"][0]["viewFields"][0]["id"],
            Value::String(view_field_id)
        );
        assert_eq!(
            nested["viewFilters"][0]["viewFilterGroupId"],
            filter_group_id
        );
        assert_eq!(nested["viewFilters"][0]["operand"], "IS_EMPTY");
        assert_eq!(
            nested["viewFilterGroups"][0]["id"],
            Value::String(filter_group_id)
        );
        assert_eq!(nested["viewFilterGroups"][0]["logicalOperator"], "OR");
        assert_eq!(nested["viewSorts"][0]["direction"], "DESC");
        assert!(!nested["viewGroups"]
            .as_array()
            .expect("the seeded groups travel in the view selection")
            .is_empty());

        let bare = views
            .iter()
            .find(|view| view["id"] == plain_view_id.to_string())
            .expect("the bare view");
        assert_eq!(
            bare["viewFields"].as_array().map(|items| items.len()),
            Some(0)
        );
        assert_eq!(
            bare["viewFilters"].as_array().map(|items| items.len()),
            Some(0)
        );
        assert_eq!(
            bare["viewSorts"].as_array().map(|items| items.len()),
            Some(0)
        );
    }

    #[tokio::test]
    async fn the_current_user_dto_carries_the_user_preferences() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("preferences-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the member join");

        sqlx::query(
            "INSERT INTO core.\"user\" (id, email, \"isEmailVerified\", \"firstName\", \
             \"lastName\", locale) VALUES ($1, $2, true, 'Ada', 'Lovelace', 'fr')",
        )
        .bind(user_id)
        .bind(&email)
        .execute(&state.core_pool)
        .await
        .expect("inserting the preference test user");
        let user_workspace_id = crate::auth::workspace_membership::add_user_to_workspace(
            &state,
            user_id,
            &email,
            workspace_id,
            None,
            false,
        )
        .await
        .expect("adding the preference test member");

        let columns: Vec<(String,)> = sqlx::query_as(
            "SELECT column_name FROM information_schema.columns \
             WHERE table_schema = 'core' AND table_name = 'user' \
             AND column_name = ANY($1) ORDER BY column_name",
        )
        .bind(vec![
            "timeZone".to_string(),
            "dateFormat".to_string(),
            "timeFormat".to_string(),
            "numberFormat".to_string(),
            "colorScheme".to_string(),
            "uiScale".to_string(),
        ])
        .fetch_all(&state.core_pool)
        .await
        .expect("reading the preference columns");

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: Some("password".to_string()),
            application: None,
            is_impersonating: false,
        };
        let payload = run_query_with_auth(
            &state,
            workspace_id,
            "query { currentUser { id email locale } }",
            json!({}),
            Some(&auth),
        )
        .await;
        assert!(
            payload.errors.is_empty(),
            "the current-user query failed: {}",
            payload.to_json()
        );
        let user = node(&payload, "currentUser");
        assert_eq!(user["locale"], "fr");

        let flat = run_query_with_auth(
            &state,
            workspace_id,
            "query { currentUser { id email locale timeZone dateFormat timeFormat \
             numberFormat colorScheme uiScale } }",
            json!({}),
            Some(&auth),
        )
        .await;
        let flat = node(&flat, "currentUser");
        for name in [
            "timeZone",
            "dateFormat",
            "timeFormat",
            "numberFormat",
            "colorScheme",
            "uiScale",
        ] {
            assert_eq!(
                flat[name],
                Value::Null,
                "the user type must not carry {name} anymore"
            );
        }
        assert!(
            columns.is_empty(),
            "the user table must not carry the preference columns the reference has no column for: \
             {columns:?}"
        );

        let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
        let member_id: Uuid = sqlx::query_as::<_, (Uuid,)>(sqlx::AssertSqlSafe(format!(
            "SELECT id FROM \"{schema}\".\"workspaceMember\" WHERE \"userId\" = $1 AND \
             \"deletedAt\" IS NULL"
        )))
        .bind(user_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the seeded member row")
        .0;

        let nested = run_query_with_auth(
            &state,
            workspace_id,
            "query { currentUser { __typename id workspaceMember { __typename id \
             name { firstName lastName } userEmail colorScheme uiScale openRecordIn \
             calendarStartDay timeZone dateFormat timeFormat numberFormat roles { id label } \
             userId userWorkspaceId } } }",
            json!({}),
            Some(&auth),
        )
        .await;
        assert!(
            nested.errors.is_empty(),
            "the nested preference selection failed: {}",
            nested.to_json()
        );
        let user_root = node(&nested, "currentUser");
        assert_eq!(user_root["__typename"], "User");
        let member = &user_root["workspaceMember"];
        assert_eq!(member["__typename"], "WorkspaceMember");
        assert_eq!(member["id"], member_id.to_string());
        assert_eq!(member["name"]["firstName"], "Ada");
        assert_eq!(member["name"]["lastName"], "Lovelace");
        assert_eq!(member["userEmail"], email);
        assert_eq!(member["colorScheme"], "System");
        assert_eq!(member["uiScale"], "Default");
        assert_eq!(member["openRecordIn"], "SIDE_PANEL");
        assert_eq!(member["calendarStartDay"], 7);
        assert_eq!(member["timeZone"], "system");
        assert_eq!(member["dateFormat"], "SYSTEM");
        assert_eq!(member["timeFormat"], "SYSTEM");
        assert_eq!(member["numberFormat"], "SYSTEM");
        assert_eq!(member["userId"], user_id.to_string());
        assert_eq!(member["userWorkspaceId"], user_workspace_id.to_string());
        let roles = member["roles"]
            .as_array()
            .expect("the member carries its assigned roles");
        assert!(
            !roles.is_empty()
                && roles
                    .iter()
                    .all(|role| role["id"] != Value::Null && role["label"] != Value::Null),
            "the member roles must travel with the row: {roles:?}"
        );
    }

    #[tokio::test]
    async fn the_current_user_lists_carry_the_workspace_members() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("members-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the member lists");

        sqlx::query(
            "INSERT INTO core.\"user\" (id, email, \"isEmailVerified\", \"firstName\", \
             \"lastName\", locale) VALUES ($1, $2, true, 'Grace', 'Hopper', 'en')",
        )
        .bind(user_id)
        .bind(&email)
        .execute(&state.core_pool)
        .await
        .expect("inserting the member list test user");
        let user_workspace_id = crate::auth::workspace_membership::add_user_to_workspace(
            &state,
            user_id,
            &email,
            workspace_id,
            None,
            false,
        )
        .await
        .expect("adding the member list test member");

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: Some("password".to_string()),
            application: None,
            is_impersonating: false,
        };
        let payload = run_query_with_auth(
            &state,
            workspace_id,
            "query { currentUser { workspaceMembers { id userEmail userId userWorkspaceId \
             roles { id label } } deletedWorkspaceMembers { id userEmail } \
             userWorkspaces { id userId locale } workspaces { id userId } } }",
            json!({}),
            Some(&auth),
        )
        .await;
        assert!(
            payload.errors.is_empty(),
            "the member list query failed: {}",
            payload.to_json()
        );

        let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
        let member_id: Uuid = sqlx::query_as::<_, (Uuid,)>(sqlx::AssertSqlSafe(format!(
            "SELECT id FROM \"{schema}\".\"workspaceMember\" WHERE \"userId\" = $1 AND \
             \"deletedAt\" IS NULL"
        )))
        .bind(user_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the seeded member row")
        .0;

        let user = node(&payload, "currentUser");
        let members = user["workspaceMembers"]
            .as_array()
            .expect("the workspace member list must be an array");
        assert!(
            members
                .iter()
                .any(|member| member["id"] == member_id.to_string()
                    && member["userEmail"] == email
                    && member["userId"] == user_id.to_string()
                    && member["userWorkspaceId"] == user_workspace_id.to_string()
                    && member["roles"].as_array().is_some()),
            "the seeded member must travel with its workspace row and roles: {members:?}"
        );
        assert!(
            user["deletedWorkspaceMembers"]
                .as_array()
                .is_some_and(|rows| rows.is_empty()),
            "a fresh workspace has no deleted members: {}",
            payload.to_json()
        );
        let workspaces = user["userWorkspaces"]
            .as_array()
            .expect("the user workspace list must be an array");
        assert!(
            workspaces
                .iter()
                .any(|row| row["id"] == user_workspace_id.to_string()
                    && row["userId"] == user_id.to_string()),
            "the seeded user workspace row must appear in userWorkspaces: {workspaces:?}"
        );
        let workspace_rows = user["workspaces"]
            .as_array()
            .expect("the workspaces list must be an array");
        assert_eq!(
            user["workspaces"].as_array().map(|rows| rows.len()),
            Some(workspace_rows.len()),
            "workspaces mirrors the user's workspace rows"
        );
    }

    async fn seed_role_target(
        state: &AppState,
        workspace_id: Uuid,
        role_label: &str,
        owner: Option<Uuid>,
    ) -> Uuid {
        let application_id: Uuid = sqlx::query_scalar(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the fixture workspace application");
        let role_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"role\" (id, \"universalIdentifier\", label, \"applicationId\", \
             \"workspaceId\") VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(role_id)
        .bind(Uuid::new_v4())
        .bind(role_label)
        .bind(application_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the fixture role");

        let target_application_id = if owner.is_none() {
            Some(application_id)
        } else {
            None
        };

        sqlx::query(
            "INSERT INTO core.\"roleTarget\" (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \
             \"targetApplicationId\", \"universalIdentifier\", \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(workspace_id)
        .bind(role_id)
        .bind(owner)
        .bind(target_application_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the fixture role target");

        role_id
    }

    async fn member_auth(
        state: &AppState,
        user_id: Uuid,
        email: &str,
        workspace_id: Uuid,
    ) -> (Uuid, crate::auth::middleware::AuthContext) {
        sqlx::query(
            "INSERT INTO core.\"user\" (id, email, \"isEmailVerified\", \"firstName\", \
             \"lastName\", locale) VALUES ($1, $2, true, 'Ada', 'Lovelace', 'en')",
        )
        .bind(user_id)
        .bind(email)
        .execute(&state.core_pool)
        .await
        .expect("inserting the role target test user");
        let user_workspace_id = crate::auth::workspace_membership::add_user_to_workspace(
            state,
            user_id,
            email,
            workspace_id,
            None,
            false,
        )
        .await
        .expect("adding the role target test member");
        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: Some("password".to_string()),
            application: None,
            is_impersonating: false,
        };

        (user_workspace_id, auth)
    }

    const CURRENT_USER_MEMBERS_QUERY: &str = "query { currentUser { id workspaceMembers { id \
        userId userWorkspaceId roles { id label } } } }";

    fn member_roles(payload: &ResponsePayload, user_workspace_id: Uuid) -> Vec<Value> {
        let user = node(payload, "currentUser");
        let members = user["workspaceMembers"]
            .as_array()
            .expect("the workspace member list must be an array");

        members
            .iter()
            .find(|member| member["userWorkspaceId"] == user_workspace_id.to_string())
            .expect("the seeded member must be listed")["roles"]
            .as_array()
            .expect("the member roles must be an array")
            .clone()
    }

    #[tokio::test]
    async fn the_current_user_answers_when_the_workspaces_role_target_has_no_owner() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("ownerless-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the ownerless role target");

        let (user_workspace_id, auth) = member_auth(&state, user_id, &email, workspace_id).await;
        let ownerless_role_id =
            seed_role_target(&state, workspace_id, "Ownerless webhook role", None).await;

        let payload = run_query_with_auth(
            &state,
            workspace_id,
            CURRENT_USER_MEMBERS_QUERY,
            json!({}),
            Some(&auth),
        )
        .await;

        assert!(
            payload.errors.is_empty(),
            "core.roleTarget requires exactly one target entity, so a role bound to an application \
             (or to a webhook, the shape insert_webhook_role_target writes) carries a NULL \
             userWorkspaceId in the caller's own workspace and workspace_member_rows must decode \
             that column as an Option instead of failing the root: {}",
            payload.to_json()
        );
        let user = node(&payload, "currentUser");
        assert!(
            user["id"].is_string(),
            "the root must answer a currentUser object rather than data:null: {}",
            payload.to_json()
        );

        let roles = member_roles(&payload, user_workspace_id);
        assert!(
            roles
                .iter()
                .all(|role| role["id"] != ownerless_role_id.to_string()),
            "a roleTarget row with no userWorkspaceId owner must attach to no member: {roles:?}"
        );
    }

    #[tokio::test]
    async fn the_current_user_member_roles_are_scoped_to_the_callers_workspace() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("scoped-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the scoped role target");

        let (user_workspace_id, auth) = member_auth(&state, user_id, &email, workspace_id).await;
        let assigned_role_id: Uuid =
            sqlx::query_scalar("SELECT \"defaultRoleId\" FROM core.\"workspace\" WHERE id = $1")
                .bind(workspace_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("reading the workspace default role");
        let (foreign_workspace_id, _) = create_workspace(&state).await;
        let foreign_role_id = seed_role_target(
            &state,
            foreign_workspace_id,
            "Foreign admin",
            Some(user_workspace_id),
        )
        .await;

        let payload = run_query_with_auth(
            &state,
            workspace_id,
            CURRENT_USER_MEMBERS_QUERY,
            json!({}),
            Some(&auth),
        )
        .await;
        assert!(
            payload.errors.is_empty(),
            "the member list query failed: {}",
            payload.to_json()
        );

        let roles = member_roles(&payload, user_workspace_id);
        assert!(
            roles
                .iter()
                .any(|role| role["id"] == assigned_role_id.to_string()),
            "the member's own role must still be listed once the query is scoped: {roles:?}"
        );
        assert!(
            roles
                .iter()
                .all(|role| role["id"] != foreign_role_id.to_string()),
            "workspace_member_rows must bind rt.\"workspaceId\" to the caller's workspace, the way \
             events/acl.rs and the userWorkspace join in the same function do, so another \
             tenant's role target cannot reach this member: {roles:?}"
        );
    }

    #[tokio::test]
    async fn the_five_chat_roots_answer_the_ai_gate_not_a_stub_shape() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("ai-route-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the AI root routing");

        let (_, mut auth) = member_auth(&state, user_id, &email, workspace_id).await;
        auth.workspace_member_id = Some(Uuid::new_v4());

        for name in [
            "createChatThread",
            "openDirectMessage",
            "sendChatMessage",
            "retryChatMessage",
            "stopAgentChatStream",
        ] {
            let payload =
                run_field_with_auth(&state, workspace_id, name, Vec::new(), false, Some(&auth))
                    .await;

            assert_eq!(
                payload.errors.len(),
                1,
                "{name} must reach crate::ai::dispatch, whose AI-flag gate answers one error, \
                 while the stub responder answers {name}'s declared default with no errors: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].code,
                "NOT_FOUND",
                "{name} must surface the ai::errors::thread_not_found code that \
                 ai/chat.rs::assert_ai_flag maps to: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].message,
                "Thread not found",
                "{name} must surface the ai::errors::thread_not_found message: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].extensions["subCode"],
                "THREAD_NOT_FOUND",
                "{name} must surface the ai::errors::thread_not_found subCode: {}",
                payload.to_json()
            );
            assert!(
                payload.data.is_none(),
                "{name} must not answer a stub data node: {}",
                payload.to_json()
            );
        }
    }

    #[tokio::test]
    async fn the_three_agent_roots_answer_the_ai_gate_not_a_stub_shape() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("ai-agent-route-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the agent root routing");

        let (_, mut auth) = member_auth(&state, user_id, &email, workspace_id).await;
        auth.workspace_member_id = Some(Uuid::new_v4());

        for name in ["runAgent", "generate", "stopGenerate"] {
            let payload =
                run_field_with_auth(&state, workspace_id, name, Vec::new(), false, Some(&auth))
                    .await;

            assert_eq!(
                payload.errors.len(),
                1,
                "{name} must reach crate::ai::dispatch, whose AI-flag gate answers one error, \
                 while the stub responder answers {name}'s declared default with no errors: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].code,
                "FORBIDDEN",
                "{name} must surface the ai::errors::permission_flag_denied code that \
                 agent_run::caller plus assert_caller_has_ai_flag produce: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].message,
                "Entity performing the request does not have permission",
                "{name} must surface the ai::errors::permission_flag_denied message: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].extensions["subCode"],
                "PERMISSION_DENIED",
                "{name} must surface the ai::errors::permission_flag_denied subCode: {}",
                payload.to_json()
            );
            assert!(
                payload.data.is_none(),
                "{name} must not answer a stub data node: {}",
                payload.to_json()
            );
        }
    }

    #[tokio::test]
    async fn the_mcp_stub_roots_answer_the_flag_gate_then_their_declared_defaults() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("mcp-flag-gate-{user_id}@nudge.test");

        // membership needs the workspace schema, which create_workspace does not build on its own.
        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace schema for the mcp gate legs");

        let (_, mut auth) = member_auth(&state, user_id, &email, workspace_id).await;
        auth.workspace_member_id = Some(Uuid::new_v4());

        // rust/parity/meta-converge-2/mcp-type-gate/ref-mcp-gate-frames.json: with the flag row
        // absent (the state of every workspace the reference was probed in) the reference refuses
        // all four roots with this one sentence, and names three of them as a bare null data node.
        let denial = format!(
            "Feature flag \"{}\" is not enabled for this workspace",
            IS_MCP_SERVERS_ENABLED
        );
        let roots = [
            ("mcpServers", true),
            ("mcpServer", true),
            ("deleteMcpServer", false),
            ("syncMcpServerTools", false),
        ];

        for (name, is_query) in roots {
            let payload = run_field_with_auth(
                &state,
                workspace_id,
                name,
                if name == "mcpServer" {
                    vec![("id", json!(Uuid::new_v4().to_string()))]
                } else {
                    Vec::new()
                },
                is_query,
                Some(&auth),
            )
            .await;

            assert_eq!(
                payload.errors.len(),
                1,
                "{name} must answer the reference's refusal, not the stub default the responder \
                 declares for its return type: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].code,
                "FORBIDDEN",
                "the reference's mcp guard is an AccessInterceptor denial, not an argument error: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].message,
                denial,
                "the reference's sentence names the flag and the workspace scope: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].extensions["userFriendlyMessage"],
                "An error occurred.",
                "the reference carries the bare userFriendlyMessage and no subCode: {}",
                payload.to_json()
            );
            assert!(
                payload.errors[0].extensions.get("subCode").is_none(),
                "the ai::errors::permission_flag_denied subCode is a different frame: {}",
                payload.to_json()
            );
            if name == "mcpServer" {
                assert_eq!(
                    payload.data,
                    Some(json!({ "mcpServer": Value::Null })),
                    "mcpServer is the one gated root whose type text is nullable, so the \
                     reference still names it inside the data node: {}",
                    payload.to_json()
                );
            } else {
                assert_eq!(
                    payload.data,
                    Some(Value::Null),
                    "{name} is non-nullable, so the reference drops the data node to null: {}",
                    payload.to_json()
                );
            }
        }

        sqlx::query(
            "INSERT INTO core.\"featureFlag\" (key, \"workspaceId\", value) VALUES ($1, $2, true)",
        )
        .bind(IS_MCP_SERVERS_ENABLED)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("enabling the mcp flag for the test workspace");

        for (name, is_query) in roots {
            let payload = run_field_with_auth(
                &state,
                workspace_id,
                name,
                if name == "mcpServer" {
                    vec![("id", json!(Uuid::new_v4().to_string()))]
                } else {
                    Vec::new()
                },
                is_query,
                Some(&auth),
            )
            .await;

            assert!(
                payload.errors.is_empty(),
                "the flag leg is the control: once the workspace carries the row the same roots \
                 answer their declared defaults again, so the refusal above follows flag state \
                 rather than blocking the roots outright: {}",
                payload.to_json()
            );
            assert!(
                payload
                    .data
                    .as_ref()
                    .is_some_and(|data| data.get(name).is_some()),
                "{name} must name its key inside the data node once the gate is open: {}",
                payload.to_json()
            );
        }

        sqlx::query("DELETE FROM core.\"featureFlag\" WHERE key = $1 AND \"workspaceId\" = $2")
            .bind(IS_MCP_SERVERS_ENABLED)
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("removing the mcp flag row");

        let payload = run_field_with_auth(
            &state,
            workspace_id,
            "mcpServers",
            Vec::new(),
            true,
            Some(&auth),
        )
        .await;
        assert_eq!(
            payload.errors.len(),
            1,
            "deleting the row must restore the refusal, since an absent flag row reads as false: {}",
            payload.to_json()
        );
    }

    #[test]
    fn the_upload_gate_accepts_the_reference_flag_sets() {
        assert_eq!(
            upload_accepted_flags("createFileUpload", Some("CorePicture")),
            [
                "UPLOAD_FILE",
                "WORKSPACE",
                "WORKSPACE_MEMBERS",
                "PROFILE_INFORMATION"
            ],
            "the reference's CORE_PICTURE_UPLOAD_PERMISSION_FLAGS constant lists these four, in order"
        );
        assert_eq!(
            upload_accepted_flags("createFileUpload", Some("FilesField")),
            ["UPLOAD_FILE"],
            "every folder other than CorePicture falls through to UPLOAD_FILE"
        );
        assert_eq!(
            upload_accepted_flags("createFileUpload", None),
            ["UPLOAD_FILE"],
            "a createFileUpload call without the fileFolder argument is gated on UPLOAD_FILE"
        );
        assert_eq!(
            upload_accepted_flags("completeFileUpload", Some("CorePicture")),
            ["UPLOAD_FILE"],
            "the AccessPolicyGuard on completeFileUpload lists UPLOAD_FILE only, with no folder branch"
        );
        assert!(upload_permission_gate_root("createFileUpload"));
        assert!(upload_permission_gate_root("completeFileUpload"));
        assert!(
            !upload_permission_gate_root("abortFileUpload"),
            "the reference declares no abortFileUpload root on either plane"
        );
        assert!(
            !upload_permission_gate_root("completeWorkspaceLogoUpload"),
            "the logo/picture upload siblings have their own guards and stay on the stub responder"
        );
        assert!(workspace_is_activating("PENDING_CREATION"));
        assert!(workspace_is_activating("ONGOING_CREATION"));
        assert!(
            !workspace_is_activating("CREATED"),
            "an activated workspace must reach the flag check, not the guard's early accept"
        );
        assert!(!workspace_is_activating("DISABLED"));
        assert!(!workspace_is_activating("SUSPENDED"));
        assert!(guard_denial_carries_null_data(
            "createFileUpload",
            "FORBIDDEN"
        ));
        assert!(guard_denial_carries_null_data(
            "completeFileUpload",
            "FORBIDDEN"
        ));
        assert!(
            folder_requires_scoped_application(Some("AppTarball")),
            "the reference's create guard takes its first branch only for the app-tarball folder"
        );
        assert!(
            !folder_requires_scoped_application(Some("CorePicture")),
            "a CorePicture upload is judged by its flag list, not by the calling application"
        );
        assert!(!folder_requires_scoped_application(Some("FilesField")));
        assert!(!folder_requires_scoped_application(None));
        assert!(
            gate_checks_workspace_activation("createFileUpload"),
            "only the create guard short-circuits a workspace still being created"
        );
        assert!(
            !gate_checks_workspace_activation("completeFileUpload"),
            "completeFileUpload is gated by the AccessPolicyGuard alone"
        );
        assert!(
            !guard_denial_carries_null_data("completeWorkspaceLogoUpload", "FORBIDDEN"),
            "only the roots with a measured null data node get it, and an upload gate root is \
             not one of them"
        );
        assert!(
            !guard_denial_carries_null_data("createFileUpload", "BAD_USER_INPUT"),
            "only the guard denial carries the null data node, not an argument refusal"
        );
    }

    /// The `data: null` framing the seven newly-armed carriers need, held to exactly the roots and the
    /// codes the reference frames were measured for. A validation failure never carries `data` on these
    /// roots, so the set is claimed over both axes - and no root outside it changes framing.
    #[test]
    fn the_armed_auth_carriers_are_the_only_roots_the_null_data_framing_covers() {
        let carrier = super::carrier_null_data_root;

        for root in [
            "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
            "generateTwoFactorAuthenticationBackupCodes",
            "generateTwoFactorAuthenticationRecoveryCode",
            "activateWorkspace",
            "impersonate",
            "stopImpersonation",
            "findWorkspaceInvitations",
        ] {
            assert!(carrier(root), "{root} must be framed with `data: null`");
            for code in ["UNAUTHENTICATED", "BAD_USER_INPUT", "FORBIDDEN"] {
                assert!(
                    guard_denial_carries_null_data(root, code),
                    "{root} + {code} carries `data: null`"
                );
            }
            assert!(
                !guard_denial_carries_null_data(root, "GRAPHQL_VALIDATION_FAILED"),
                "{root} keeps a validation failure free of `data`"
            );
        }

        for root in [
            "signUpInWorkspace",
            "initiateOTPProvisioning",
            "deleteMcpServer",
            "createFileUpload",
            "currentUser",
        ] {
            assert!(
                !carrier(root),
                "{root} is not one of the seven newly-armed carriers"
            );
        }

        assert!(
            !guard_denial_carries_null_data("signUpInWorkspace", "UNAUTHENTICATED"),
            "the framing rule must not widen onto a root the reference measures without `data: null`"
        );
    }

    #[test]
    fn the_mcp_feature_flag_gate_covers_the_measured_roots_and_claims_no_more() {
        // rust/parity/meta-converge-2/mcp-type-gate/ref-mcp-gate-frames.json: three of the four
        // gated roots answer `"data": null`; the fourth answers data {mcpServer: null} because its
        // own type text is nullable, which is the dispatcher's other branch.
        assert!(guard_denial_carries_null_data("mcpServers", "FORBIDDEN"));
        assert!(guard_denial_carries_null_data(
            "deleteMcpServer",
            "FORBIDDEN"
        ));
        assert!(guard_denial_carries_null_data(
            "syncMcpServerTools",
            "FORBIDDEN"
        ));
        assert!(
            !guard_denial_carries_null_data("mcpServers", "UNAUTHENTICATED"),
            "the flag code is FORBIDDEN; an unauthenticated frame is a different refusal"
        );
        assert!(
            !guard_denial_carries_null_data("mcpServer", "FORBIDDEN"),
            "`mcpServer` is `McpServer` (nullable) so the reference names it inside the data node"
        );
        assert!(
            feature_flag_gated_stub_root("mcpServers")
                && feature_flag_gated_stub_root("mcpServer")
                && feature_flag_gated_stub_root("deleteMcpServer")
                && feature_flag_gated_stub_root("syncMcpServerTools"),
            "the four roots the reference was measured refusing"
        );
        assert!(
            !feature_flag_gated_stub_root("createMcpServer")
                && !feature_flag_gated_stub_root("updateMcpServer"),
            "their gate is unobservable on a read-only reference, so the port claims neither way"
        );
        assert_eq!(
            serde_json::to_value(feature_flag_denial(IS_MCP_SERVERS_ENABLED))
                .expect("serializing the refusal"),
            json!({
                "message": "Feature flag \"IS_MCP_SERVERS_ENABLED\" is not enabled for this workspace",
                "extensions": {
                    "code": "FORBIDDEN",
                    "userFriendlyMessage": "An error occurred.",
                },
            }),
            "the reference frame has exactly these two extension keys and no locations node"
        );
    }

    #[test]
    fn the_folder_enum_literal_reaches_the_storage_slug_the_uploader_parses() {
        assert_eq!(folder_slug_for_literal("AppTarball"), Some("app-tarball"));
        assert_eq!(folder_slug_for_literal("CorePicture"), Some("core-picture"));
        assert_eq!(
            folder_slug_for_literal("WorkspaceDataExport"),
            Some("workspace-data-export")
        );
        assert_eq!(folder_slug_for_literal("Dpa"), Some("dpa"));
        assert_eq!(folder_slug_for_literal("Source"), Some("source"));
        assert_eq!(
            folder_slug_for_literal("FilesField"),
            Some("files-field"),
            "a single-capital-word suffix still needs the split to be applied"
        );
        assert_eq!(folder_slug_for_literal("app-tarball"), None);
        assert_eq!(folder_slug_for_literal("NotAFolder"), None);

        for folder in crate::file::folder::FileFolder::ALL {
            let literal = pascal_case(folder.as_str());

            assert_eq!(
                folder_slug_for_literal(&literal),
                Some(folder.as_str()),
                "{literal} must round-trip to the slug the storage layer parses"
            );
        }

        let translated = uploader_selection(&selection_with_arguments(
            "createFileUpload",
            vec![
                ("filename", json!("logo.png")),
                ("size", json!(12)),
                ("fileFolder", json!("CorePicture")),
            ],
        ));

        assert_eq!(
            translated.argument("fileFolder"),
            Some(&json!("core-picture")),
            "the metadata plane answers the reference's FileFolder enum, the storage layer takes its own slug"
        );
        assert_eq!(translated.argument("filename"), Some(&json!("logo.png")));
        assert_eq!(translated.argument("size"), Some(&json!(12)));
        assert_eq!(translated.name, "createFileUpload");

        let untouched = uploader_selection(&selection_with_arguments(
            "createFileUpload",
            vec![("fileFolder", json!("NotAFolder"))],
        ));

        assert_eq!(
            untouched.argument("fileFolder"),
            Some(&json!("NotAFolder")),
            "an unknown literal is left for the uploader's own invalid-value refusal"
        );

        let without_folder = uploader_selection(&selection_with_arguments(
            "completeFileUpload",
            vec![("fileId", json!("2f6a0b3e-0f1d-4c9a-9a51-6b0f0f0f0f0f"))],
        ));

        assert_eq!(
            without_folder.argument("fileId"),
            Some(&json!("2f6a0b3e-0f1d-4c9a-9a51-6b0f0f0f0f0f")),
            "completeFileUpload carries no folder argument, so the clone is by value"
        );
    }

    #[tokio::test]
    async fn the_upload_gate_answers_the_measured_refusal_frame_on_both_planes() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("upload-gate-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the upload gate");

        let (_, mut auth) = member_auth(&state, user_id, &email, workspace_id).await;
        auth.workspace_member_id = Some(Uuid::new_v4());

        let legs = [
            (
                "createFileUpload",
                vec![
                    ("filename", json!("p.txt")),
                    ("size", json!(12)),
                    ("fileFolder", json!("FilesField")),
                ],
            ),
            (
                "completeFileUpload",
                vec![("fileId", json!(Uuid::new_v4().to_string()))],
            ),
        ];

        for (name, arguments) in legs {
            let payload =
                run_field_with_auth(&state, workspace_id, name, arguments, false, Some(&auth))
                    .await;

            assert_eq!(
                payload.errors.len(),
                1,
                "{name} must be refused by the permission gate rather than answered by the stub \
                 responder: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].code,
                "FORBIDDEN",
                "{name} must surface the ai::errors::permission_flag_denied code: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].message,
                "Entity performing the request does not have permission",
                "{name} must carry the reference's refusal message: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].extensions["subCode"],
                "PERMISSION_DENIED",
                "{name} must carry the reference's refusal subCode: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].extensions["userFriendlyMessage"],
                "User does not have permission.",
                "{name} must carry the short friendly text the reference answers, not the guard's \
                 long one: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.errors[0].to_json()["extensions"]["code"],
                "FORBIDDEN",
                "{name} repeats the code inside extensions: {}",
                payload.to_json()
            );
            assert_eq!(
                crate::ai::errors::extension_keys(&payload.errors[0]).join(","),
                "code,subCode,userFriendlyMessage",
                "{name} must answer the extensions in the reference's key order: {}",
                payload.to_json()
            );
            assert_eq!(
                payload.data.as_ref(),
                Some(&Value::Null),
                "{name} must answer the bare null data node the reference's guard refusal carries: {}",
                payload.to_json()
            );
        }

        let ungated = run_field_with_auth(
            &state,
            workspace_id,
            "completeWorkspaceLogoUpload",
            vec![("fileId", json!(Uuid::new_v4().to_string()))],
            false,
            Some(&auth),
        )
        .await;

        assert!(
            ungated.errors.is_empty(),
            "the logo sibling is not in the reference's measured gate set, so it must keep answering \
             the stub responder: {}",
            ungated.to_json()
        );
        assert!(
            !matches!(ungated.data.as_ref(), Some(&Value::Null)),
            "the null data node must not leak to an ungated root: {}",
            ungated.to_json()
        );
    }

    #[tokio::test]
    async fn a_workspace_still_being_created_passes_the_gate_before_the_flag_is_read() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let mut state = test_state(&url).await;
        let storage_root =
            std::env::temp_dir().join(format!("nudge-metadata-pending-{}", Uuid::new_v4()));
        let mut config = (*state.config).clone();
        config.storage_local_path = storage_root.clone();
        state.config = std::sync::Arc::new(config);
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("upload-pending-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the activation short-circuit");

        let (_, mut auth) = member_auth(&state, user_id, &email, workspace_id).await;
        auth.workspace_member_id = Some(Uuid::new_v4());
        let arguments = vec![
            ("filename", json!("p.txt")),
            ("size", json!(12)),
            ("fileFolder", json!("FilesField")),
        ];

        let activated = run_field_with_auth(
            &state,
            workspace_id,
            "createFileUpload",
            arguments.clone(),
            false,
            Some(&auth),
        )
        .await;

        assert_eq!(
            activated.errors.first().map(|error| error.code),
            Some("FORBIDDEN"),
            "the positive control: this member holds no UPLOAD_FILE flag, so an activated \
             workspace must reach the flag check and be denied: {}",
            activated.to_json()
        );

        for status in ["PENDING_CREATION", "ONGOING_CREATION"] {
            sqlx::query(
                "UPDATE core.\"workspace\" \
                 SET \"activationStatus\" = $2::core.\"workspace_activationStatus_enum\" \
                 WHERE id = $1",
            )
            .bind(workspace_id)
            .bind(status)
            .execute(&state.core_pool)
            .await
            .expect("put the test workspace into a creation status");
            state.permission_cache.invalidate_workspace(workspace_id);

            let pending = run_field_with_auth(
                &state,
                workspace_id,
                "createFileUpload",
                arguments.clone(),
                false,
                Some(&auth),
            )
            .await;

            assert_ne!(
                pending.errors.first().map(|error| error.code),
                Some("FORBIDDEN"),
                "leg {status}: the reference's create guard returns before the flag list, so the \
                 same unflagged caller must not meet the permission denial: {}",
                pending.to_json()
            );
        }

        let completed = run_field_with_auth(
            &state,
            workspace_id,
            "completeFileUpload",
            vec![("fileId", json!(Uuid::new_v4().to_string()))],
            false,
            Some(&auth),
        )
        .await;

        assert_eq!(
            completed.errors.first().map(|error| error.code),
            Some("FORBIDDEN"),
            "only the create root short-circuits a workspace still being created, so the complete \
             root still denies this caller: {}",
            completed.to_json()
        );
        let _ = std::fs::remove_dir_all(&storage_root);
    }

    #[tokio::test]
    async fn the_upload_gate_opens_for_a_role_holding_the_uploaded_file_flag() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("upload-flag-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the upload flag grant");

        let (user_workspace_id, mut auth) =
            member_auth(&state, user_id, &email, workspace_id).await;
        auth.workspace_member_id = Some(Uuid::new_v4());

        let before = run_field_with_auth(
            &state,
            workspace_id,
            "completeFileUpload",
            vec![("fileId", json!(Uuid::new_v4().to_string()))],
            false,
            Some(&auth),
        )
        .await;

        assert_eq!(
            before.errors.first().map(|error| error.code),
            Some("FORBIDDEN"),
            "the flagless caller is refused before any grant is made: {}",
            before.to_json()
        );

        let role_id: Uuid =
            sqlx::query_scalar("SELECT \"defaultRoleId\" FROM core.workspace WHERE id = $1")
                .bind(workspace_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("read the test workspace default role");
        let flag_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"permissionFlag\" \
             (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \
              \"permissionType\") \
             VALUES ($1, $2, (SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $2), \
                     $3, 'UPLOAD_FILE', 'Upload files', 'TOOL')",
        )
        .bind(flag_id)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .execute(&state.core_pool)
        .await
        .expect("create the UPLOAD_FILE permission flag");
        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \
              \"permissionFlagId\") \
             SELECT gen_random_uuid(), r.id, $1, gen_random_uuid(), \
                    (SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1), $2 \
             FROM core.\"role\" r \
             WHERE r.\"workspaceId\" = $1 \
               AND NOT EXISTS (SELECT 1 FROM core.\"rolePermissionFlag\" x \
                               WHERE x.\"roleId\" = r.id AND x.\"permissionFlagId\" = $2)",
        )
        .bind(workspace_id)
        .bind(flag_id)
        .execute(&state.core_pool)
        .await
        .expect("grant UPLOAD_FILE to every role the test member could hold");
        let targeted: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM core.\"roleTarget\" WHERE \"roleId\" = $1 AND \"userWorkspaceId\" = $2",
        )
        .bind(role_id)
        .bind(user_workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("count the test member role targets");

        if targeted == 0 {
            sqlx::query(
                "INSERT INTO core.\"roleTarget\" \
                 (id, \"universalIdentifier\", \"workspaceId\", \"roleId\", \"userWorkspaceId\", \
                  \"applicationId\") \
                 VALUES ($1, $2, $3, $4, $5, \
                         (SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $3))",
            )
            .bind(Uuid::new_v4())
            .bind(Uuid::new_v4())
            .bind(workspace_id)
            .bind(role_id)
            .bind(user_workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("target the test member with the granted role");
        }

        state.permission_cache.invalidate_workspace(workspace_id);
        let file_id = Uuid::new_v4();
        let after = run_field_with_auth(
            &state,
            workspace_id,
            "completeFileUpload",
            vec![("fileId", json!(file_id.to_string()))],
            false,
            Some(&auth),
        )
        .await;

        assert_eq!(
            after.errors.first().map(|error| error.code),
            Some("NOT_FOUND"),
            "the granted caller must reach the uploader's row lookup, whose own refusal is \
             FileNotFound, rather than the guard's: {}",
            after.to_json()
        );
        assert!(
            after.errors[0].message.starts_with("File not found"),
            "the constraint that fired after the grant must be the missing file row, not a \
             permission rule: {}",
            after.to_json()
        );
        assert_eq!(
            after.errors[0].extensions["userFriendlyMessage"]["message"].as_str(),
            Some("File not found."),
            "the uploader's friendly text must survive the move to this plane as the descriptor \
             object the reference's own filter passes through (a bare string, or the `message` \
             member the storage writer uses, both fail here): {}",
            after.to_json()
        );
    }

    #[tokio::test]
    async fn the_app_tarball_upload_denies_a_scoped_calling_application_on_the_metadata_plane() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let mut state = test_state(&url).await;
        let storage_root =
            std::env::temp_dir().join(format!("nudge-metadata-tarball-{}", Uuid::new_v4()));
        let mut config = (*state.config).clone();
        config.storage_local_path = storage_root.clone();
        state.config = std::sync::Arc::new(config);
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("upload-tarball-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the tarball upload gate");

        let (user_workspace_id, mut auth) =
            member_auth(&state, user_id, &email, workspace_id).await;
        auth.workspace_member_id = Some(Uuid::new_v4());

        let role_id: Uuid =
            sqlx::query_scalar("SELECT \"defaultRoleId\" FROM core.workspace WHERE id = $1")
                .bind(workspace_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("read the test workspace default role");
        let application_id: Uuid = sqlx::query_scalar(
            "SELECT \"workspaceCustomApplicationId\" FROM core.workspace WHERE id = $1",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("read the test workspace custom application");
        let flag_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"permissionFlag\" \
             (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \
              \"permissionType\") \
             VALUES ($1, $2, $3, $4, 'UPLOAD_FILE', 'Upload files', 'TOOL')",
        )
        .bind(flag_id)
        .bind(workspace_id)
        .bind(application_id)
        .bind(Uuid::new_v4())
        .execute(&state.core_pool)
        .await
        .expect("create the UPLOAD_FILE permission flag");
        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \
              \"permissionFlagId\") \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::new_v4())
        .bind(role_id)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(flag_id)
        .execute(&state.core_pool)
        .await
        .expect("grant UPLOAD_FILE to the test role");
        let targeted: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM core.\"roleTarget\" WHERE \"roleId\" = $1 AND \"userWorkspaceId\" = $2",
        )
        .bind(role_id)
        .bind(user_workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("count the test member role targets");

        if targeted == 0 {
            sqlx::query(
                "INSERT INTO core.\"roleTarget\" \
                 (id, \"universalIdentifier\", \"workspaceId\", \"roleId\", \"userWorkspaceId\", \
                  \"applicationId\") \
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(Uuid::new_v4())
            .bind(Uuid::new_v4())
            .bind(workspace_id)
            .bind(role_id)
            .bind(user_workspace_id)
            .bind(application_id)
            .execute(&state.core_pool)
            .await
            .expect("target the test member with the granted role");
        }

        let arguments = vec![
            ("filename", json!("bundle.tar.gz")),
            ("size", json!(4096)),
            ("fileFolder", json!("AppTarball")),
        ];

        let scoped = run_field_with_auth(
            &state,
            workspace_id,
            "createFileUpload",
            arguments.clone(),
            false,
            Some(&with_application(&auth, application_id)),
        )
        .await;

        assert_eq!(
            scoped.errors.first().map(|error| error.code),
            Some("FORBIDDEN"),
            "the reference denies an AppTarball upload from a scoped calling application even when \
             its role holds UPLOAD_FILE: {}",
            scoped.to_json()
        );

        sqlx::query("UPDATE core.\"application\" SET \"sourceType\" = 'oauth-only' WHERE id = $1")
            .bind(application_id)
            .execute(&state.core_pool)
            .await
            .expect("make the calling application oauth-only");

        let unscoped = run_field_with_auth(
            &state,
            workspace_id,
            "createFileUpload",
            arguments,
            false,
            Some(&with_application(&auth, application_id)),
        )
        .await;

        assert_eq!(
            unscoped.errors.len(),
            0,
            "an oauth-only application is not scoped, so the flag grant alone opens the gate and the \
             uploader answers a target: {}",
            unscoped.to_json()
        );
        assert!(
            matches!(unscoped.data, Some(Value::Object(_))),
            "the accepted caller must be answered with the uploader's data node, not the guard's \
             bare null: {}",
            unscoped.to_json()
        );
        let _ = std::fs::remove_dir_all(&storage_root);
    }

    fn with_application(
        auth: &crate::auth::middleware::AuthContext,
        application_id: Uuid,
    ) -> crate::auth::middleware::AuthContext {
        let mut caller = auth.clone();

        caller.application = Some(crate::auth::middleware::ApplicationIdentity {
            application_id,
            application_authorization_id: None,
            universal_identifier: None,
            name: None,
        });

        caller
    }

    #[tokio::test]
    async fn the_chat_thread_query_still_reaches_the_ai_module_argument_gate() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("ai-thread-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the chatThread routing");

        let (_, mut auth) = member_auth(&state, user_id, &email, workspace_id).await;
        auth.workspace_member_id = Some(Uuid::new_v4());

        let payload = run_field_with_auth(
            &state,
            workspace_id,
            "chatThread",
            Vec::new(),
            true,
            Some(&auth),
        )
        .await;

        assert_eq!(
            payload.errors.len(),
            1,
            "chatThread must keep reaching ai::thread::chat_thread, which requires the id \
             argument before any lookup: {}",
            payload.to_json()
        );
        assert_eq!(payload.errors[0].code, "GRAPHQL_VALIDATION_FAILED");
        assert_eq!(payload.errors[0].message, "id argument must be a string");
        assert!(payload.data.is_none());
    }

    #[tokio::test]
    async fn the_stub_roots_without_an_implementation_keep_answering_their_declared_defaults() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;

        let runs =
            run_field_with_auth(&state, workspace_id, "agentRuns", Vec::new(), true, None).await;
        assert!(
            runs.errors.is_empty(),
            "agentRuns has no ai::dispatch arm, so the stub responder must still answer its \
             [AgentRun!]! default: {}",
            runs.to_json()
        );
        assert_eq!(runs.to_json()["data"]["agentRuns"], json!([]));

        let usage =
            run_field_with_auth(&state, workspace_id, "aiChatUsage", Vec::new(), true, None).await;
        assert!(
            usage.errors.is_empty(),
            "aiChatUsage has no ai::dispatch arm, so the stub responder must still answer its \
             nullable AiChatUsage default: {}",
            usage.to_json()
        );
        assert!(usage.to_json()["data"]["aiChatUsage"].is_null());
        assert_eq!(
            usage.to_json()["data"].as_object().map(|d| d.len()),
            Some(1)
        );

        let event = run_field_with_auth(
            &state,
            workspace_id,
            "onAgentChatEvent",
            Vec::new(),
            false,
            None,
        )
        .await;
        assert_eq!(
            event.errors[0].message,
            "Cannot query field \"onAgentChatEvent\" on type.",
            "the subscription root must stay out of dispatch, which answers the kind mismatch the \
             same way as before: {}",
            event.to_json()
        );
        assert_eq!(event.errors[0].code, "GRAPHQL_VALIDATION_FAILED");
    }

    #[tokio::test]
    async fn the_application_roots_answer_by_argument_name_not_by_return_type() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;

        let argless = run_field_with_auth(
            &state,
            workspace_id,
            "findOneApplication",
            Vec::new(),
            true,
            None,
        )
        .await;
        let error = argless
            .errors
            .first()
            .expect("the reference rejects an argument-less findOneApplication document");
        assert_eq!(error.code, "BAD_USER_INPUT");
        assert_eq!(
            error.message,
            "applicationId or applicationUniversalIdentifier is required unless the caller is an application"
        );
        assert_eq!(error.extensions["subCode"], json!("INVALID_INPUT"));
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("Invalid input provided.")
        );
        assert!(
            argless.data.is_none(),
            "Application! is non-null, so the whole data object is nullified: {}",
            argless.to_json()
        );

        let by_id = run_field_with_auth(
            &state,
            workspace_id,
            "findOneApplication",
            vec![("id", json!("00000000-0000-4000-8000-000000000001"))],
            true,
            None,
        )
        .await;
        let error = by_id.errors.first().expect(
            "a supplied id cannot resolve to an application the stub responder has rows for",
        );
        assert_eq!(error.code, "NOT_FOUND");
        assert_eq!(
            error.message,
            "Application with id 00000000-0000-4000-8000-000000000001 or universalIdentifier undefined not found"
        );
        assert_eq!(error.extensions["subCode"], json!("APPLICATION_NOT_FOUND"));
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("Application not found.")
        );
        assert!(
            by_id.data.is_none(),
            "the not-found leg nulls the whole data object like the reference: {}",
            by_id.to_json()
        );

        let claimable_argless = run_field_with_auth(
            &state,
            workspace_id,
            "findClaimableApplicationRegistration",
            Vec::new(),
            true,
            None,
        )
        .await;
        let error = claimable_argless
            .errors
            .first()
            .expect("the reference requires exactly one of sourcePackage or universalIdentifier");
        assert_eq!(error.code, "BAD_USER_INPUT");
        assert_eq!(
            error.message,
            "Provide exactly one of sourcePackage or universalIdentifier"
        );
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("Invalid input for application registration.")
        );
        let data = claimable_argless
            .data
            .as_ref()
            .expect("the nullable root keeps a data object whose field is null");
        assert_eq!(data.as_object().map(|object| object.len()), Some(1));
        assert_eq!(
            data.get("findClaimableApplicationRegistration"),
            Some(&Value::Null)
        );

        let package_only = run_field_with_auth(
            &state,
            workspace_id,
            "findClaimableApplicationRegistration",
            vec![("sourcePackage", json!("@scope/pkg"))],
            true,
            None,
        )
        .await;
        assert!(
            package_only.errors.is_empty(),
            "the sourcePackage leg answers null without an error: {}",
            package_only.to_json()
        );
        let data = package_only
            .data
            .as_ref()
            .expect("the answered root still carries a data object");
        assert_eq!(data.as_object().map(|object| object.len()), Some(1));
        assert_eq!(
            data.get("findClaimableApplicationRegistration"),
            Some(&Value::Null)
        );

        let bad_universal = run_field_with_auth(
            &state,
            workspace_id,
            "findClaimableApplicationRegistration",
            vec![("universalIdentifier", json!("@scope/pkg"))],
            true,
            None,
        )
        .await;
        let error = bad_universal
            .errors
            .first()
            .expect("the reference coerces universalIdentifier as a UUID");
        assert_eq!(error.code, "BAD_USER_INPUT");
        assert_eq!(error.message, "universalIdentifier must be a UUID");
        assert_eq!(
            error.extensions["userFriendlyMessage"],
            json!("An error occurred.")
        );
        let data = bad_universal
            .data
            .as_ref()
            .expect("the UUID rejection keeps a data object whose field is null");
        assert_eq!(data.as_object().map(|object| object.len()), Some(1));
        assert_eq!(
            data.get("findClaimableApplicationRegistration"),
            Some(&Value::Null)
        );
    }

    #[tokio::test]
    async fn the_current_user_lists_the_available_workspaces() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let user_id = Uuid::new_v4();
        let email = format!("available-{user_id}@nudge.test");

        crate::standard_objects::seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the workspace objects for the member lists");

        sqlx::query(
            "INSERT INTO core.\"user\" (id, email, \"isEmailVerified\", \"firstName\", \
             \"lastName\", locale) VALUES ($1, $2, true, 'Alan', 'Turing', 'en')",
        )
        .bind(user_id)
        .bind(&email)
        .execute(&state.core_pool)
        .await
        .expect("inserting the available workspace test user");
        let user_workspace_id = crate::auth::workspace_membership::add_user_to_workspace(
            &state,
            user_id,
            &email,
            workspace_id,
            None,
            false,
        )
        .await
        .expect("adding the available workspace test member");

        let auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(workspace_id),
            user_workspace_id: Some(user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: Some("password".to_string()),
            application: None,
            is_impersonating: false,
        };
        let payload = run_query_with_auth(
            &state,
            workspace_id,
            "query { currentUser { availableWorkspaces { __typename \
             availableWorkspacesForSignIn { id displayName logo personalInviteToken inviteHash \
             workspaceUrls { customUrl subdomainUrl } sso { id } } \
             availableWorkspacesForSignUp { id } } } }",
            json!({}),
            Some(&auth),
        )
        .await;
        assert!(
            payload.errors.is_empty(),
            "the available workspaces query failed: {}",
            payload.to_json()
        );

        let user = node(&payload, "currentUser");
        let available = &user["availableWorkspaces"];
        assert_eq!(available["__typename"], "AvailableWorkspaces");
        let sign_in = available["availableWorkspacesForSignIn"]
            .as_array()
            .expect("the sign-in workspace list must be an array");
        assert!(
            sign_in
                .iter()
                .any(|workspace| workspace["id"] == workspace_id.to_string()
                    && workspace["logo"] == ""
                    && workspace["personalInviteToken"] == Value::Null
                    && workspace["inviteHash"] == Value::Null
                    && workspace["workspaceUrls"]["customUrl"] == Value::Null
                    && workspace["workspaceUrls"]["subdomainUrl"].is_string()
                    && workspace["sso"]
                        .as_array()
                        .is_some_and(|rows| rows.is_empty())),
            "the member's workspace must appear with the reference's empty fields: {sign_in:?}"
        );
        assert!(
            available["availableWorkspacesForSignUp"]
                .as_array()
                .is_some_and(|rows| rows.is_empty()),
            "a signed-in user has no sign-up workspace list: {}",
            payload.to_json()
        );
    }

    #[tokio::test]
    async fn view_updates_accept_the_upstream_nested_payload() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, field_id) = view_fixture(&state, workspace_id, "person").await;
        let view_id = ranked_id(workspace_id, 401);

        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "Nested update",
                "icon": "IconTable",
            }),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "createView failed: {}",
            created.to_json()
        );

        let field = run_operation(
            &state,
            workspace_id,
            "createViewField",
            json!({ "viewId": view_id.to_string(), "fieldMetadataId": field_id.to_string() }),
        )
        .await;
        let view_field_id = node(&field, "createViewField")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let updated_field = run_operation(
            &state,
            workspace_id,
            "updateViewField",
            json!({ "id": view_field_id, "update": { "isVisible": false, "size": 250 } }),
        )
        .await;
        assert!(
            updated_field.errors.is_empty(),
            "updateViewField failed: {}",
            updated_field.to_json()
        );
        assert_eq!(
            node(&updated_field, "updateViewField")["isVisible"],
            json!(false)
        );
        assert_eq!(node(&updated_field, "updateViewField")["size"], json!(250));

        let filter = run_operation(
            &state,
            workspace_id,
            "createViewFilter",
            json!({
                "viewId": view_id.to_string(),
                "fieldMetadataId": field_id.to_string(),
                "operand": "IS",
                "value": "Ada",
            }),
        )
        .await;
        let filter_id = node(&filter, "createViewFilter")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let updated_filter = run_operation(
            &state,
            workspace_id,
            "updateViewFilter",
            json!({ "id": filter_id, "update": { "operand": "IS_NOT", "value": "Grace" } }),
        )
        .await;
        assert!(
            updated_filter.errors.is_empty(),
            "updateViewFilter failed: {}",
            updated_filter.to_json()
        );
        assert_eq!(
            node(&updated_filter, "updateViewFilter")["operand"],
            "IS_NOT"
        );
        assert_eq!(
            node(&updated_filter, "updateViewFilter")["value"],
            json!("Grace")
        );

        let sort = run_operation(
            &state,
            workspace_id,
            "createViewSort",
            json!({
                "viewId": view_id.to_string(),
                "fieldMetadataId": field_id.to_string(),
                "direction": "ASC",
            }),
        )
        .await;
        let sort_id = node(&sort, "createViewSort")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let updated_sort = run_operation(
            &state,
            workspace_id,
            "updateViewSort",
            json!({ "id": sort_id, "update": { "direction": "DESC" } }),
        )
        .await;
        assert!(
            updated_sort.errors.is_empty(),
            "updateViewSort failed: {}",
            updated_sort.to_json()
        );
        assert_eq!(node(&updated_sort, "updateViewSort")["direction"], "DESC");
    }

    #[tokio::test]
    async fn view_groups_and_view_field_groups_are_mutable() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, field_id) = view_fixture(&state, workspace_id, "person").await;
        let view_id = ranked_id(workspace_id, 501);

        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "Grouped",
                "icon": "IconTable",
                "mainGroupByFieldMetadataId": field_id.to_string(),
            }),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "createView failed: {}",
            created.to_json()
        );

        let group = run_operation(
            &state,
            workspace_id,
            "createViewGroup",
            json!({
                "viewId": view_id.to_string(),
                "fieldValue": "Won",
                "position": 1.0,
                "isVisible": true,
            }),
        )
        .await;
        assert!(
            group.errors.is_empty(),
            "createViewGroup failed: {}",
            group.to_json()
        );
        let group_id = node(&group, "createViewGroup")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        assert_eq!(node(&group, "createViewGroup")["fieldValue"], "Won");

        let updated_group = run_operation(
            &state,
            workspace_id,
            "updateViewGroup",
            json!({ "id": group_id, "update": { "fieldValue": "Lost", "position": 2.0 } }),
        )
        .await;
        assert!(
            updated_group.errors.is_empty(),
            "updateViewGroup failed: {}",
            updated_group.to_json()
        );
        assert_eq!(
            node(&updated_group, "updateViewGroup")["fieldValue"],
            "Lost"
        );

        let listed_views = run_query(
            &state,
            workspace_id,
            r#"query { getViews { id mainGroupByFieldMetadataId shouldHideEmptyGroups viewGroups { id viewId fieldValue position isVisible } } }"#,
        )
        .await;
        assert!(
            listed_views.errors.is_empty(),
            "views with nested groups failed: {}",
            listed_views.to_json()
        );
        let views_node = node(&listed_views, "getViews");
        let listed_view = views_node
            .as_array()
            .expect("views list items")
            .iter()
            .find(|view| view["id"] == view_id.to_string())
            .expect("created view in the views list");
        assert_eq!(
            listed_view["mainGroupByFieldMetadataId"],
            field_id.to_string()
        );
        assert_eq!(listed_view["shouldHideEmptyGroups"], false);
        let listed_group = listed_view["viewGroups"]
            .as_array()
            .expect("view groups are returned as an array")
            .iter()
            .find(|group| group["id"] == group_id)
            .expect("updated group in the views response");
        assert_eq!(
            listed_group,
            &json!({
                "id": group_id,
                "viewId": view_id.to_string(),
                "fieldValue": "Lost",
                "position": 2,
                "isVisible": true,
            })
        );

        let field_group = run_operation(
            &state,
            workspace_id,
            "createViewFieldGroup",
            json!({ "viewId": view_id.to_string(), "name": "Details", "position": 0.0 }),
        )
        .await;
        assert!(
            field_group.errors.is_empty(),
            "createViewFieldGroup failed: {}",
            field_group.to_json()
        );
        let field_group_id = node(&field_group, "createViewFieldGroup")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let updated_field_group = run_operation(
            &state,
            workspace_id,
            "updateViewFieldGroup",
            json!({ "id": field_group_id, "update": { "name": "Summary" } }),
        )
        .await;
        assert!(
            updated_field_group.errors.is_empty(),
            "updateViewFieldGroup failed: {}",
            updated_field_group.to_json()
        );
        assert_eq!(
            node(&updated_field_group, "updateViewFieldGroup")["name"],
            "Summary"
        );

        let dropped_group = run_operation(
            &state,
            workspace_id,
            "destroyViewGroup",
            json!({ "id": group_id }),
        )
        .await;
        assert_eq!(
            node(&dropped_group, "destroyViewGroup")["fieldValue"],
            "Lost"
        );

        let updated_view = run_operation(
            &state,
            workspace_id,
            "updateView",
            json!({
                "id": view_id.to_string(),
                "mainGroupByFieldMetadataId": null,
                "shouldHideEmptyGroups": true,
            }),
        )
        .await;
        assert!(
            updated_view.errors.is_empty(),
            "updateView grouping metadata failed: {}",
            updated_view.to_json()
        );
        assert_eq!(
            node(&updated_view, "updateView")["mainGroupByFieldMetadataId"],
            Value::Null
        );
        assert_eq!(
            node(&updated_view, "updateView")["shouldHideEmptyGroups"],
            true
        );

        let dropped_field_group = run_operation(
            &state,
            workspace_id,
            "destroyViewFieldGroup",
            json!({ "id": field_group_id }),
        )
        .await;
        assert_eq!(
            node(&dropped_field_group, "destroyViewFieldGroup")["name"],
            "Summary"
        );

        let groups = run_view_query(
            &state,
            workspace_id,
            "getViewGroups",
            vec![("viewId", json!(view_id.to_string()))],
        )
        .await;
        assert_eq!(
            node(&groups, "getViewGroups")
                .as_array()
                .map(|items| items.len()),
            Some(0)
        );
    }

    #[tokio::test]
    async fn changing_a_view_group_field_reseeds_groups_from_the_new_field_options() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, object_id, _) = view_fixture(&state, workspace_id, "person").await;
        let stage_field_id = ranked_id(workspace_id, 601);
        let phase_field_id = ranked_id(workspace_id, 602);
        insert_select_field(
            &state,
            workspace_id,
            application_id,
            object_id,
            SelectFieldFixture {
                id: stage_field_id,
                name: "stage",
                label: "Stage",
                options: &["NEW", "WON"],
            },
        )
        .await;
        insert_select_field(
            &state,
            workspace_id,
            application_id,
            object_id,
            SelectFieldFixture {
                id: phase_field_id,
                name: "phase",
                label: "Phase",
                options: &["QUALIFIED", "LOST", "ON_HOLD"],
            },
        )
        .await;
        let view_id = ranked_id(workspace_id, 603);

        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "Grouped table",
                "icon": "IconTable",
                "mainGroupByFieldMetadataId": stage_field_id.to_string(),
            }),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "createView failed: {}",
            created.to_json()
        );
        let initial = run_view_query(
            &state,
            workspace_id,
            "getViewGroups",
            vec![("viewId", json!(view_id.to_string()))],
        )
        .await;
        let mut initial_values = node(&initial, "getViewGroups")
            .as_array()
            .expect("initial view groups")
            .iter()
            .filter_map(|group| group["fieldValue"].as_str().map(str::to_string))
            .collect::<Vec<_>>();
        initial_values.sort();
        assert_eq!(initial_values, vec!["", "NEW", "WON"]);

        let updated = run_operation(
            &state,
            workspace_id,
            "updateView",
            json!({
                "id": view_id.to_string(),
                "mainGroupByFieldMetadataId": phase_field_id.to_string(),
            }),
        )
        .await;
        assert!(
            updated.errors.is_empty(),
            "updateView failed: {}",
            updated.to_json()
        );
        assert_eq!(
            node(&updated, "updateView")["mainGroupByFieldMetadataId"],
            phase_field_id.to_string()
        );

        let groups = run_view_query(
            &state,
            workspace_id,
            "getViewGroups",
            vec![("viewId", json!(view_id.to_string()))],
        )
        .await;
        let mut values = node(&groups, "getViewGroups")
            .as_array()
            .expect("updated view groups")
            .iter()
            .filter_map(|group| group["fieldValue"].as_str().map(str::to_string))
            .collect::<Vec<_>>();
        values.sort();
        assert_eq!(values, vec!["", "LOST", "ON_HOLD", "QUALIFIED"]);
    }

    #[tokio::test]
    async fn view_group_creation_requires_a_group_by_field() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, _) = view_fixture(&state, workspace_id, "person").await;
        let view_id = ranked_id(workspace_id, 611);
        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "Ungrouped",
                "icon": "IconTable",
            }),
        )
        .await;
        assert!(created.errors.is_empty(), "{}", created.to_json());

        let group = run_operation(
            &state,
            workspace_id,
            "createViewGroup",
            json!({ "viewId": view_id.to_string(), "fieldValue": "Won" }),
        )
        .await;
        assert_eq!(
            first_error_message(&group),
            "The associated view is not a grouped view: mainGroupByFieldMetadataId is missing."
        );
    }

    #[tokio::test]
    async fn failed_view_group_reseed_rolls_back_the_view_update_and_group_deletes() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, object_id, _) = view_fixture(&state, workspace_id, "person").await;
        let stage_field_id = ranked_id(workspace_id, 621);
        let phase_field_id = ranked_id(workspace_id, 622);
        insert_select_field(
            &state,
            workspace_id,
            application_id,
            object_id,
            SelectFieldFixture {
                id: stage_field_id,
                name: "stage",
                label: "Stage",
                options: &["NEW", "WON"],
            },
        )
        .await;
        insert_select_field(
            &state,
            workspace_id,
            application_id,
            object_id,
            SelectFieldFixture {
                id: phase_field_id,
                name: "phase",
                label: "Phase",
                options: &["QUALIFIED", "LOST"],
            },
        )
        .await;
        let view_id = ranked_id(workspace_id, 623);
        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": object_id.to_string(),
                "name": "Transactional grouped view",
                "icon": "IconTable",
                "mainGroupByFieldMetadataId": stage_field_id.to_string(),
            }),
        )
        .await;
        assert!(created.errors.is_empty(), "{}", created.to_json());

        let trigger_name = format!("kanban_group_failure_{}", workspace_id.simple());
        let function_name = format!("kanban_group_failure_fn_{}", workspace_id.simple());
        let create_function = format!(
            "CREATE FUNCTION core.\"{function_name}\"() RETURNS trigger LANGUAGE plpgsql AS $fn$ \
             BEGIN IF NEW.\"viewId\" = '{view_id}' THEN RAISE EXCEPTION 'view group seed failed'; \
             END IF; RETURN NEW; END; $fn$"
        );
        sqlx::query(sqlx::AssertSqlSafe(create_function))
            .execute(&state.core_pool)
            .await
            .expect("creating a scoped group insert failure");
        let create_trigger = format!(
            "CREATE TRIGGER \"{trigger_name}\" BEFORE INSERT ON core.\"viewGroup\" \
             FOR EACH ROW EXECUTE FUNCTION core.\"{function_name}\"()"
        );
        sqlx::query(sqlx::AssertSqlSafe(create_trigger))
            .execute(&state.core_pool)
            .await
            .expect("installing the scoped group insert failure");

        let failed = run_operation(
            &state,
            workspace_id,
            "updateView",
            json!({
                "id": view_id.to_string(),
                "mainGroupByFieldMetadataId": phase_field_id.to_string(),
            }),
        )
        .await;
        assert!(!failed.errors.is_empty());

        let persisted_field: (Option<Uuid>,) = sqlx::query_as(
            "SELECT \"mainGroupByFieldMetadataId\" FROM core.view WHERE id = $1 AND \"workspaceId\" = $2",
        )
        .bind(view_id)
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the group field after rollback");
        assert_eq!(persisted_field.0, Some(stage_field_id));
        let persisted_values: Vec<(String,)> = sqlx::query_as(
            "SELECT \"fieldValue\" FROM core.\"viewGroup\" WHERE \"viewId\" = $1 \
             AND \"workspaceId\" = $2 ORDER BY position, id",
        )
        .bind(view_id)
        .bind(workspace_id)
        .fetch_all(&state.core_pool)
        .await
        .expect("reading the groups after rollback");
        assert_eq!(
            persisted_values
                .into_iter()
                .map(|row| row.0)
                .collect::<Vec<_>>(),
            vec![String::from("NEW"), String::from("WON"), String::new()]
        );

        let drop_trigger = format!("DROP TRIGGER \"{trigger_name}\" ON core.\"viewGroup\"");
        sqlx::query(sqlx::AssertSqlSafe(drop_trigger))
            .execute(&state.core_pool)
            .await
            .expect("removing the scoped group insert failure");
        let drop_function = format!("DROP FUNCTION core.\"{function_name}\"()");
        sqlx::query(sqlx::AssertSqlSafe(drop_function))
            .execute(&state.core_pool)
            .await
            .expect("removing the scoped group failure function");
    }

    #[tokio::test]
    async fn many_to_one_kanban_view_groups_round_trip_through_the_views_response() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (application_id, person_id, _) = view_fixture(&state, workspace_id, "person").await;
        let (_, company_id, _) = view_fixture(&state, workspace_id, "company").await;
        let relation_field_id = ranked_id(workspace_id, 701);
        sqlx::query(
            "INSERT INTO core.\"fieldMetadata\" \
             (id, \"objectMetadataId\", type, name, label, \"workspaceId\", \
              \"universalIdentifier\", \"applicationId\", settings, \
              \"relationTargetObjectMetadataId\") \
             VALUES ($1, $2, 'RELATION', 'company', 'Company', $3, $4, $5, $6::jsonb, $7)",
        )
        .bind(relation_field_id)
        .bind(person_id)
        .bind(workspace_id)
        .bind(relation_field_id)
        .bind(application_id)
        .bind(json!({ "relationType": "MANY_TO_ONE", "joinColumnName": "companyId" }))
        .bind(company_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the many-to-one grouping field");

        let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
        let create_company_table =
            format!("CREATE TABLE \"{schema_name}\".\"_company\" (id uuid PRIMARY KEY, name text)");
        sqlx::query(sqlx::AssertSqlSafe(create_company_table))
            .execute(&state.core_pool)
            .await
            .expect("creating the related record table");
        let related_record_id = Uuid::new_v4();
        let insert_company =
            format!("INSERT INTO \"{schema_name}\".\"_company\" (id, name) VALUES ($1, 'Acme')");
        sqlx::query(sqlx::AssertSqlSafe(insert_company))
            .bind(related_record_id)
            .execute(&state.core_pool)
            .await
            .expect("inserting the related record");

        let view_id = ranked_id(workspace_id, 702);
        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "id": view_id.to_string(),
                "objectMetadataId": person_id.to_string(),
                "name": "By company",
                "icon": "IconLayoutKanban",
                "type": "KANBAN",
                "mainGroupByFieldMetadataId": relation_field_id.to_string(),
            }),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "many-to-one Kanban create failed: {}",
            created.to_json()
        );

        let group = run_operation(
            &state,
            workspace_id,
            "createViewGroup",
            json!({
                "viewId": view_id.to_string(),
                "fieldValue": related_record_id.to_string(),
                "position": 1.0,
                "isVisible": true,
            }),
        )
        .await;
        assert!(
            group.errors.is_empty(),
            "many-to-one view group create failed: {}",
            group.to_json()
        );

        let views = run_query(
            &state,
            workspace_id,
            r#"query { getViews { id mainGroupByFieldMetadataId viewGroups { id fieldValue position isVisible viewId } } }"#,
        )
        .await;
        assert!(
            views.errors.is_empty(),
            "many-to-one nested view groups failed: {}",
            views.to_json()
        );
        let views_node = node(&views, "getViews");
        let view = views_node
            .as_array()
            .expect("views list items")
            .iter()
            .find(|view| view["id"] == view_id.to_string())
            .expect("many-to-one Kanban view");
        assert_eq!(
            view["mainGroupByFieldMetadataId"],
            relation_field_id.to_string()
        );
        assert!(view["viewGroups"]
            .as_array()
            .expect("view groups array")
            .iter()
            .any(|group| group["fieldValue"] == related_record_id.to_string()));
    }

    #[tokio::test]
    async fn view_mutations_follow_the_upstream_view_permission_guard() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, group_field_id) = view_fixture(&state, workspace_id, "person").await;

        let mut members = Vec::new();

        for label in ["granted", "denied"] {
            let user_id = Uuid::new_v4();

            sqlx::query(
                "INSERT INTO core.\"user\" (id, email, \"passwordHash\", \"isEmailVerified\", \
                 \"firstName\", \"lastName\") \
                 VALUES ($1, $2, 'hash', true, 'Test', 'Member')",
            )
            .bind(user_id)
            .bind(format!("{label}-{user_id}@nudge.test"))
            .execute(&state.core_pool)
            .await
            .expect("inserting the test user");

            let user_workspace_id = Uuid::new_v4();

            sqlx::query(
                "INSERT INTO core.\"userWorkspace\" \
                 (id, \"userId\", \"workspaceId\", locale) VALUES ($1, $2, $3, 'en')",
            )
            .bind(user_workspace_id)
            .bind(user_id)
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("inserting the member workspace");

            members.push(user_workspace_id);
        }

        let user_workspace_id = members[0];
        let member_user_workspace_id = members[1];
        let role_id: (Uuid,) =
            sqlx::query_as("SELECT \"defaultRoleId\" FROM core.\"workspace\" WHERE id = $1")
                .bind(workspace_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("reading the default role");
        let permission_flag_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (id, \"universalIdentifier\", \"workspaceId\", \"roleId\", \"userWorkspaceId\", \
              \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5, (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $3))",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .bind(role_id.0)
        .bind(user_workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("granting the role to the first member");

        sqlx::query(
            "INSERT INTO core.\"permissionFlag\" \
             (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \
              \"permissionType\") \
             VALUES ($1, $2, (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $2), \
             $3, 'VIEWS', 'Views', 'SETTINGS')",
        )
        .bind(permission_flag_id)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .execute(&state.core_pool)
        .await
        .expect("inserting the views permission flag");

        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \
              \"permissionFlagId\") \
             VALUES ($1, $2, $3, $4, (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $3), $5)",
        )
        .bind(Uuid::new_v4())
        .bind(role_id.0)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(permission_flag_id)
        .execute(&state.core_pool)
        .await
        .expect("granting the views flag to the role");

        let granted = view_auth_context(workspace_id, Some(user_workspace_id));
        let denied = view_auth_context(workspace_id, Some(member_user_workspace_id));

        let allowed = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Allowed view",
                "icon": "IconTable",
            }),
            Some(&granted),
        )
        .await;
        assert!(
            allowed.errors.is_empty(),
            "the member with the views flag can create a view: {}",
            allowed.to_json()
        );

        let refused = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Refused view",
                "icon": "IconTable",
            }),
            Some(&denied),
        )
        .await;
        assert_eq!(
            first_error_message(&refused),
            "You do not have permission to create workspace-level views"
        );
        assert_eq!(refused.errors[0].code, "FORBIDDEN");

        let private = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Private view",
                "icon": "IconTable",
                "isPrivate": true,
                "mainGroupByFieldMetadataId": group_field_id.to_string(),
            }),
            Some(&denied),
        )
        .await;
        assert!(
            private.errors.is_empty(),
            "a member can own a private view: {}",
            private.to_json()
        );
        assert_eq!(node(&private, "createView")["visibility"], "UNLISTED");
        let private_view_id = node(&private, "createView")["id"]
            .as_str()
            .expect("private view id")
            .to_string();
        let publish_refused = run_operation_with_auth(
            &state,
            workspace_id,
            "updateView",
            json!({
                "id": private_view_id.clone(),
                "visibility": "WORKSPACE",
            }),
            Some(&denied),
        )
        .await;
        assert_eq!(
            first_error_message(&publish_refused),
            "You do not have permission to modify this view"
        );
        assert_eq!(publish_refused.errors[0].code, "FORBIDDEN");

        let private_owned_by_granted = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Another private view",
                "icon": "IconTable",
                "isPrivate": true,
                "mainGroupByFieldMetadataId": group_field_id.to_string(),
            }),
            Some(&granted),
        )
        .await;
        assert!(
            private_owned_by_granted.errors.is_empty(),
            "the second member can own a private view: {}",
            private_owned_by_granted.to_json()
        );
        let other_private_view_id = node(&private_owned_by_granted, "createView")["id"]
            .as_str()
            .expect("second private view id")
            .to_string();

        let views_query = r#"query { getViews { id } }"#;
        let denied_view_list =
            run_query_with_auth(&state, workspace_id, views_query, json!({}), Some(&denied)).await;
        let denied_view_ids = list_ids(&node(&denied_view_list, "getViews"));
        assert!(denied_view_ids.contains(&private_view_id));
        assert!(!denied_view_ids.contains(&other_private_view_id));

        let granted_view_list =
            run_query_with_auth(&state, workspace_id, views_query, json!({}), Some(&granted)).await;
        let granted_view_ids = list_ids(&node(&granted_view_list, "getViews"));
        assert!(granted_view_ids.contains(&other_private_view_id));
        assert!(!granted_view_ids.contains(&private_view_id));

        let private_group = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewGroup",
            json!({
                "viewId": other_private_view_id.clone(),
                "fieldValue": "private-value",
                "position": 0.0,
            }),
            Some(&granted),
        )
        .await;
        assert!(
            private_group.errors.is_empty(),
            "the private view owner can create a group: {}",
            private_group.to_json()
        );
        let private_group_id = node(&private_group, "createViewGroup")["id"]
            .as_str()
            .expect("private group id")
            .to_string();

        let mut denied_stream = state
            .event_streams
            .open(workspace_id, "private-view-events".into(), &denied)
            .expect("opening the private-view event stream");
        let refused_group_create = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewGroup",
            json!({
                "viewId": other_private_view_id.clone(),
                "fieldValue": "denied-value",
            }),
            Some(&denied),
        )
        .await;
        assert_eq!(
            first_error_message(&refused_group_create),
            "You do not have permission to modify this view"
        );
        assert_eq!(refused_group_create.errors[0].code, "FORBIDDEN");

        let refused_group_destroy = run_operation_with_auth(
            &state,
            workspace_id,
            "destroyViewGroup",
            json!({ "id": private_group_id.clone() }),
            Some(&denied),
        )
        .await;
        assert_eq!(
            first_error_message(&refused_group_destroy),
            "You do not have permission to modify this view"
        );
        assert_eq!(refused_group_destroy.errors[0].code, "FORBIDDEN");
        assert!(denied_stream.try_recv().is_err());

        let private_group_read = run_query_with_auth(
            &state,
            workspace_id,
            &format!("query {{ getViewGroups(viewId: \"{other_private_view_id}\") {{ id }} }}"),
            json!({}),
            Some(&denied),
        )
        .await;
        assert_eq!(first_error_message(&private_group_read), "View not found");

        let private_view_read = run_query_with_auth(
            &state,
            workspace_id,
            &format!("query {{ getView(id: \"{other_private_view_id}\") {{ id }} }}"),
            json!({}),
            Some(&denied),
        )
        .await;
        assert_eq!(node(&private_view_read, "getView")["id"], Value::Null);

        let private_group_count: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"viewGroup\" WHERE id = $1 AND \"workspaceId\" = $2",
        )
        .bind(Uuid::parse_str(&private_group_id).expect("private group uuid"))
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the private group's surviving row");
        assert_eq!(private_group_count.0, 1);

        let view_id = node(&allowed, "createView")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let mut creator_stream = state
            .event_streams
            .open(workspace_id, "view-transition-creator".into(), &granted)
            .expect("the creator metadata event stream");
        let mut outsider_stream = state
            .event_streams
            .open(workspace_id, "view-transition-outsider".into(), &denied)
            .expect("the outsider metadata event stream");
        let transitioned = run_operation_with_auth(
            &state,
            workspace_id,
            "updateView",
            json!({ "id": view_id, "isPrivate": true }),
            Some(&granted),
        )
        .await;
        assert!(
            transitioned.errors.is_empty(),
            "the view creator can make the view private: {}",
            transitioned.to_json()
        );
        let creator_events = creator_stream
            .try_recv()
            .expect("the creator receives the view update")["metadataEvents"]
            .as_array()
            .cloned()
            .expect("creator metadata events are an array");
        let outsider_events = outsider_stream
            .try_recv()
            .expect("the outsider receives a synthetic view eviction")["metadataEvents"]
            .as_array()
            .cloned()
            .expect("outsider metadata events are an array");
        assert_eq!(creator_events.len(), 1);
        assert_eq!(creator_events[0]["type"], "updated");
        assert!(creator_events[0]["properties"]["after"]
            .get("overrides")
            .is_some());
        assert!(
            creator_events[0]["properties"]["after"]["applicationUniversalIdentifier"]
                .as_str()
                .is_some()
        );
        assert_eq!(outsider_events.len(), 1);
        assert_eq!(outsider_events[0]["type"], "deleted");
        assert_eq!(outsider_events[0]["recordId"], view_id);
        assert!(outsider_events[0]["properties"]["before"]
            .get("overrides")
            .is_some());

        let modify_refused = run_operation_with_auth(
            &state,
            workspace_id,
            "updateView",
            json!({ "id": view_id, "name": "Renamed by a member without the flag" }),
            Some(&denied),
        )
        .await;
        assert_eq!(
            first_error_message(&modify_refused),
            "You do not have permission to modify this view"
        );
    }

    #[tokio::test]
    async fn view_mutations_resolve_the_api_key_role_grant() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, _) = view_fixture(&state, workspace_id, "person").await;

        let member_role_id: (Uuid,) = sqlx::query_as(
            "SELECT id FROM core.role WHERE \"workspaceId\" = $1 AND label = 'Member'",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the member role");
        let member_role_id = member_role_id.0;
        let granted_role_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"role\" (id, \"universalIdentifier\", label, \"applicationId\", \
             \"workspaceId\") \
             VALUES ($1, $2, 'Key holder', \
             (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $3), $3)",
        )
        .bind(granted_role_id)
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the key holder role");

        let permission_flag_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"permissionFlag\" \
             (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \
              \"permissionType\") \
             VALUES ($1, $2, (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $2), \
             $3, 'VIEWS', 'Views', 'SETTINGS')",
        )
        .bind(permission_flag_id)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .execute(&state.core_pool)
        .await
        .expect("inserting the views permission flag");

        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \
              \"permissionFlagId\") \
             VALUES ($1, $2, $3, $4, (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $3), $5)",
        )
        .bind(Uuid::new_v4())
        .bind(granted_role_id)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(permission_flag_id)
        .execute(&state.core_pool)
        .await
        .expect("granting the views flag to the key holder role");

        let plain_key = Uuid::new_v4();
        let granted_key = Uuid::new_v4();
        let roleless_key = Uuid::new_v4();

        for api_key_id in [plain_key, granted_key, roleless_key] {
            sqlx::query(
                "INSERT INTO core.\"apiKey\" (id, name, \"expiresAt\", \"revokedAt\", \"workspaceId\") \
                 VALUES ($1, $2, now() + interval '30 days', NULL, $3)",
            )
            .bind(api_key_id)
            .bind(format!("key-{api_key_id}"))
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("inserting the api key");
        }

        for (api_key_id, role_id) in [(plain_key, member_role_id), (granted_key, granted_role_id)] {
            sqlx::query(
                "INSERT INTO core.\"roleTarget\" \
                 (\"workspaceId\", \"roleId\", \"apiKeyId\", \"universalIdentifier\", \"applicationId\") \
                 SELECT $1, $2, $3, $4, w.\"workspaceCustomApplicationId\" \
                 FROM core.\"workspace\" w WHERE w.id = $1",
            )
            .bind(workspace_id)
            .bind(role_id)
            .bind(api_key_id)
            .bind(Uuid::new_v4())
            .execute(&state.core_pool)
            .await
            .expect("binding the api key to its role");
        }

        let granted = view_api_key_context(workspace_id, Some(granted_key));
        let plain = view_api_key_context(workspace_id, Some(plain_key));
        let roleless = view_api_key_context(workspace_id, Some(roleless_key));
        let keyless = view_api_key_context(workspace_id, None);

        let allowed = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Key holder view",
                "icon": "IconTable",
            }),
            Some(&granted),
        )
        .await;
        assert!(
            allowed.errors.is_empty(),
            "an api key whose role holds the views flag can create a view: {}",
            allowed.to_json()
        );
        assert_eq!(node(&allowed, "createView")["visibility"], "WORKSPACE");
        assert_eq!(
            node(&allowed, "createView")["createdByUserWorkspaceId"],
            Value::Null,
            "an api key cannot own a view"
        );
        let view_id = node(&allowed, "createView")["id"]
            .as_str()
            .expect("api key view id")
            .to_string();

        let plain_refused = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Refused key view",
                "icon": "IconTable",
            }),
            Some(&plain),
        )
        .await;
        assert_eq!(
            first_error_message(&plain_refused),
            "You do not have permission to create workspace-level views"
        );
        assert_eq!(plain_refused.errors[0].code, "FORBIDDEN");

        let roleless_refused = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Roleless key view",
                "icon": "IconTable",
            }),
            Some(&roleless),
        )
        .await;
        assert_eq!(
            first_error_message(&roleless_refused),
            "You do not have permission to create workspace-level views"
        );

        let keyless_refused = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Keyless token view",
                "icon": "IconTable",
            }),
            Some(&keyless),
        )
        .await;
        assert_eq!(
            first_error_message(&keyless_refused),
            "You do not have permission to create workspace-level views"
        );

        let private_refused = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Key holder private view",
                "icon": "IconTable",
                "isPrivate": true,
            }),
            Some(&granted),
        )
        .await;
        assert_eq!(
            first_error_message(&private_refused),
            "You do not have permission to create workspace-level views"
        );

        let renamed = run_operation_with_auth(
            &state,
            workspace_id,
            "updateView",
            json!({ "id": view_id.clone(), "name": "Renamed by a granted key" }),
            Some(&granted),
        )
        .await;
        assert!(
            renamed.errors.is_empty(),
            "the granted key can rename the view it created: {}",
            renamed.to_json()
        );

        let modify_refused = run_operation_with_auth(
            &state,
            workspace_id,
            "updateView",
            json!({ "id": view_id.clone(), "name": "Renamed by a plain key" }),
            Some(&plain),
        )
        .await;
        assert_eq!(
            first_error_message(&modify_refused),
            "You do not have permission to modify this view"
        );

        let group_refused = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewGroup",
            json!({ "viewId": view_id.clone(), "fieldValue": "plain-key-value" }),
            Some(&plain),
        )
        .await;
        assert_eq!(
            first_error_message(&group_refused),
            "You do not have permission to modify this view"
        );

        let destroy_refused = run_operation_with_auth(
            &state,
            workspace_id,
            "destroyView",
            json!({ "id": view_id.clone() }),
            Some(&plain),
        )
        .await;
        assert_eq!(
            first_error_message(&destroy_refused),
            "You do not have permission to modify this view"
        );

        let second = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Second key holder view",
                "icon": "IconTable",
            }),
            Some(&granted),
        )
        .await;
        assert!(
            second.errors.is_empty(),
            "the granted key can create another view: {}",
            second.to_json()
        );
        let destroyed = run_operation_with_auth(
            &state,
            workspace_id,
            "destroyView",
            json!({ "id": node(&second, "createView")["id"] }),
            Some(&granted),
        )
        .await;
        assert!(
            destroyed.errors.is_empty(),
            "the granted key can destroy a view: {}",
            destroyed.to_json()
        );

        let dual_user_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"user\" (id, email, \"passwordHash\", \"isEmailVerified\", \
             \"firstName\", \"lastName\") \
             VALUES ($1, $2, 'hash', true, 'Dual', 'Target')",
        )
        .bind(dual_user_id)
        .bind(format!("dual-{dual_user_id}@nudge.test"))
        .execute(&state.core_pool)
        .await
        .expect("inserting the dual principal user");

        let dual_user_workspace_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"userWorkspace\" \
             (id, \"userId\", \"workspaceId\", locale) VALUES ($1, $2, $3, 'en')",
        )
        .bind(dual_user_workspace_id)
        .bind(dual_user_id)
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the dual principal user workspace");

        let dual_target = sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"apiKeyId\", \
              \"universalIdentifier\", \"applicationId\") \
             SELECT $1, $2, $3, $4, $5, w.\"workspaceCustomApplicationId\" \
             FROM core.\"workspace\" w WHERE w.id = $1",
        )
        .bind(workspace_id)
        .bind(granted_role_id)
        .bind(dual_user_workspace_id)
        .bind(granted_key)
        .bind(Uuid::new_v4())
        .execute(&state.core_pool)
        .await;
        assert!(
            dual_target.is_err(),
            "a role target holds exactly one principal, so the acl coalesce cannot mix columns"
        );
    }

    async fn views_flag_members(
        state: &AppState,
        workspace_id: Uuid,
    ) -> (
        crate::auth::middleware::AuthContext,
        crate::auth::middleware::AuthContext,
        Uuid,
    ) {
        let mut members = Vec::new();

        for label in ["flag-holder", "plain-member"] {
            let user_id = Uuid::new_v4();

            sqlx::query(
                "INSERT INTO core.\"user\" (id, email, \"passwordHash\", \"isEmailVerified\", \
                 \"firstName\", \"lastName\") \
                 VALUES ($1, $2, 'hash', true, 'View', 'Member')",
            )
            .bind(user_id)
            .bind(format!("{label}-{user_id}@nudge.test"))
            .execute(&state.core_pool)
            .await
            .expect("inserting the view member");

            let user_workspace_id = Uuid::new_v4();

            sqlx::query(
                "INSERT INTO core.\"userWorkspace\" \
                 (id, \"userId\", \"workspaceId\", locale) VALUES ($1, $2, $3, 'en')",
            )
            .bind(user_workspace_id)
            .bind(user_id)
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("inserting the view member workspace");

            members.push(user_workspace_id);
        }

        let default_role_id: (Uuid,) =
            sqlx::query_as("SELECT \"defaultRoleId\" FROM core.\"workspace\" WHERE id = $1")
                .bind(workspace_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("reading the default role");
        let plain_role_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"role\" (id, \"universalIdentifier\", label, \"applicationId\", \
             \"workspaceId\") \
             VALUES ($1, $2, 'Plain role', \
             (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $3), $3)",
        )
        .bind(plain_role_id)
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("inserting the plain role");

        for (user_workspace_id, role_id) in
            [(members[0], default_role_id.0), (members[1], plain_role_id)]
        {
            sqlx::query(
                "INSERT INTO core.\"roleTarget\" \
                 (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \
                  \"applicationId\") \
                 SELECT $1, $2, $3, $4, w.\"workspaceCustomApplicationId\" \
                 FROM core.\"workspace\" w WHERE w.id = $1",
            )
            .bind(workspace_id)
            .bind(role_id)
            .bind(user_workspace_id)
            .bind(Uuid::new_v4())
            .execute(&state.core_pool)
            .await
            .expect("targeting the role at the member");
        }

        let permission_flag_id = Uuid::new_v4();

        sqlx::query(
            "INSERT INTO core.\"permissionFlag\" \
             (id, \"workspaceId\", \"applicationId\", \"universalIdentifier\", key, label, \
              \"permissionType\") \
             VALUES ($1, $2, (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $2), \
             $3, 'VIEWS', 'Views', 'SETTINGS')",
        )
        .bind(permission_flag_id)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .execute(&state.core_pool)
        .await
        .expect("inserting the views permission flag");

        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \
              \"permissionFlagId\") \
             VALUES ($1, $2, $3, $4, (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $3), $5)",
        )
        .bind(Uuid::new_v4())
        .bind(default_role_id.0)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(permission_flag_id)
        .execute(&state.core_pool)
        .await
        .expect("granting the views flag to the default role");

        (
            view_auth_context(workspace_id, Some(members[0])),
            view_auth_context(workspace_id, Some(members[1])),
            plain_role_id,
        )
    }

    async fn grant_views_flag_to_role(state: &AppState, workspace_id: Uuid, role_id: Uuid) {
        let permission_flag_id: (Uuid,) = sqlx::query_as(
            "SELECT id FROM core.\"permissionFlag\" WHERE \"workspaceId\" = $1 AND key = 'VIEWS'",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("reading the views permission flag");

        sqlx::query(
            "INSERT INTO core.\"rolePermissionFlag\" \
             (id, \"roleId\", \"workspaceId\", \"universalIdentifier\", \"applicationId\", \
              \"permissionFlagId\") \
             VALUES ($1, $2, $3, $4, (SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $3), $5)",
        )
        .bind(Uuid::new_v4())
        .bind(role_id)
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(permission_flag_id.0)
        .execute(&state.core_pool)
        .await
        .expect("granting the views flag to the role");
    }

    #[tokio::test]
    async fn view_child_mutations_require_the_view_permission() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, field_id) = view_fixture(&state, workspace_id, "person").await;
        let (granted, plain, _) = views_flag_members(&state, workspace_id).await;
        let keyless = view_api_key_context(workspace_id, None);

        let view = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Guarded view",
                "icon": "IconTable",
            }),
            Some(&granted),
        )
        .await;
        assert!(
            view.errors.is_empty(),
            "the flag holder can create the guarded view: {}",
            view.to_json()
        );
        let view_id = node(&view, "createView")["id"]
            .as_str()
            .expect("guarded view id")
            .to_string();
        let private = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Guarded private view",
                "icon": "IconTable",
                "isPrivate": true,
            }),
            Some(&granted),
        )
        .await;
        assert!(
            private.errors.is_empty(),
            "the flag holder can create a private view: {}",
            private.to_json()
        );
        let private_view_id = node(&private, "createView")["id"]
            .as_str()
            .expect("private view id")
            .to_string();

        let view_field = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewField",
            json!({ "viewId": view_id, "fieldMetadataId": field_id.to_string() }),
            Some(&granted),
        )
        .await;
        let view_field_id = node(&view_field, "createViewField")["id"]
            .as_str()
            .expect("view field id")
            .to_string();
        let view_filter = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewFilter",
            json!({
                "viewId": view_id,
                "fieldMetadataId": field_id.to_string(),
                "operand": "CONTAINS",
                "value": "Ada",
            }),
            Some(&granted),
        )
        .await;
        let view_filter_id = node(&view_filter, "createViewFilter")["id"]
            .as_str()
            .expect("view filter id")
            .to_string();
        let filter_group = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewFilterGroup",
            json!({ "viewId": view_id, "logicalOperator": "OR" }),
            Some(&granted),
        )
        .await;
        let filter_group_id = node(&filter_group, "createViewFilterGroup")["id"]
            .as_str()
            .expect("filter group id")
            .to_string();
        let view_sort = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewSort",
            json!({
                "viewId": view_id,
                "fieldMetadataId": field_id.to_string(),
                "direction": "ASC",
            }),
            Some(&granted),
        )
        .await;
        let view_sort_id = node(&view_sort, "createViewSort")["id"]
            .as_str()
            .expect("view sort id")
            .to_string();
        let field_group = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewFieldGroup",
            json!({ "viewId": view_id, "name": "Details", "position": 0.0 }),
            Some(&granted),
        )
        .await;
        let field_group_id = node(&field_group, "createViewFieldGroup")["id"]
            .as_str()
            .expect("field group id")
            .to_string();
        let private_sort = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewSort",
            json!({
                "viewId": private_view_id.clone(),
                "fieldMetadataId": field_id.to_string(),
                "direction": "DESC",
            }),
            Some(&granted),
        )
        .await;
        let private_sort_id = node(&private_sort, "createViewSort")["id"]
            .as_str()
            .expect("private sort id")
            .to_string();

        let refused = [
            ("destroyViewField", json!({ "id": view_field_id.clone() })),
            (
                "createViewFilter",
                json!({
                    "viewId": view_id.clone(),
                    "fieldMetadataId": field_id.to_string(),
                    "operand": "IS",
                    "value": "Bob",
                }),
            ),
            ("destroyViewFilter", json!({ "id": view_filter_id.clone() })),
            (
                "updateViewFilterGroup",
                json!({ "id": filter_group_id.clone(), "logicalOperator": "NOT" }),
            ),
            (
                "destroyViewFilterGroup",
                json!({ "id": filter_group_id.clone() }),
            ),
            (
                "createViewSort",
                json!({
                    "viewId": view_id.clone(),
                    "fieldMetadataId": Uuid::new_v4().to_string(),
                    "direction": "DESC",
                }),
            ),
            ("destroyViewSort", json!({ "id": view_sort_id.clone() })),
            (
                "createViewFieldGroup",
                json!({ "viewId": view_id.clone(), "name": "Refused group" }),
            ),
            (
                "destroyViewFieldGroup",
                json!({ "id": field_group_id.clone() }),
            ),
        ];

        for (name, input) in refused {
            let denied =
                run_operation_with_auth(&state, workspace_id, name, input.clone(), Some(&plain))
                    .await;
            assert_eq!(
                first_error_message(&denied),
                "You do not have permission to modify this view",
                "{name} must require the views flag: {}",
                denied.to_json()
            );
            assert_eq!(denied.errors[0].code, "FORBIDDEN");

            let as_key =
                run_operation_with_auth(&state, workspace_id, name, input, Some(&keyless)).await;
            assert_eq!(
                first_error_message(&as_key),
                "You do not have permission to modify this view",
                "{name} must resolve a principal before writing: {}",
                as_key.to_json()
            );
        }

        let foreign_sort = run_operation_with_auth(
            &state,
            workspace_id,
            "destroyViewSort",
            json!({ "id": private_sort_id.clone() }),
            Some(&plain),
        )
        .await;
        assert_eq!(
            first_error_message(&foreign_sort),
            "You do not have permission to modify this view",
            "a child of another member's private view is not modifiable without the flag"
        );

        let live_field: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"viewField\" WHERE id = $1 AND \"deletedAt\" IS NULL",
        )
        .bind(Uuid::parse_str(&view_field_id).expect("view field uuid"))
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the guarded view field");
        let live_filter: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"viewFilter\" WHERE \"viewId\" = $1 AND \"deletedAt\" IS NULL",
        )
        .bind(Uuid::parse_str(&view_id).expect("view uuid"))
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the guarded view filters");
        let live_group: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"viewFilterGroup\" WHERE id = $1 AND \"deletedAt\" IS NULL",
        )
        .bind(Uuid::parse_str(&filter_group_id).expect("filter group uuid"))
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the guarded filter groups");
        let live_sort: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"viewSort\" WHERE id = $1 AND \"deletedAt\" IS NULL",
        )
        .bind(Uuid::parse_str(&view_sort_id).expect("sort uuid"))
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the guarded sorts");
        let live_field_group: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"viewFieldGroup\" WHERE \"viewId\" = $1 AND \"deletedAt\" IS NULL",
        )
        .bind(Uuid::parse_str(&view_id).expect("view uuid"))
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the guarded field groups");
        let private_sort_live: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM core.\"viewSort\" WHERE id = $1 AND \"deletedAt\" IS NULL",
        )
        .bind(Uuid::parse_str(&private_sort_id).expect("private sort uuid"))
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the private view's sort");

        assert_eq!(
            (
                live_field.0,
                live_filter.0,
                live_group.0,
                live_sort.0,
                live_field_group.0,
                private_sort_live.0
            ),
            (1, 1, 1, 1, 1, 1),
            "a refused child mutation must not change stored metadata"
        );

        let allowed = run_operation_with_auth(
            &state,
            workspace_id,
            "createViewSort",
            json!({
                "viewId": view_id.clone(),
                "fieldMetadataId": field_id.to_string(),
                "direction": "DESC",
            }),
            Some(&plain),
        )
        .await;
        assert_eq!(
            first_error_message(&allowed),
            "You do not have permission to modify this view",
            "the plain member stays refused even for a sort the flag holder already made"
        );

        let flag_holder_sort = run_operation_with_auth(
            &state,
            workspace_id,
            "destroyViewSort",
            json!({ "id": view_sort_id }),
            Some(&granted),
        )
        .await;
        assert_eq!(
            node(&flag_holder_sort, "destroyViewSort"),
            json!(true),
            "the flag holder can destroy the sort: {}",
            flag_holder_sort.to_json()
        );
    }

    #[tokio::test]
    async fn workspace_view_privatization_moves_ownership_to_the_publisher() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, _) = view_fixture(&state, workspace_id, "person").await;
        let (creator, publisher, publisher_role) = views_flag_members(&state, workspace_id).await;
        grant_views_flag_to_role(&state, workspace_id, publisher_role).await;
        let creator_id = creator.user_workspace_id.expect("creator workspace");
        let publisher_id = publisher.user_workspace_id.expect("publisher workspace");

        let view = run_operation_with_auth(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Shared board",
                "icon": "IconKanban",
            }),
            Some(&creator),
        )
        .await;
        assert!(
            view.errors.is_empty(),
            "the creator can publish a workspace view: {}",
            view.to_json()
        );
        let view_id = node(&view, "createView")["id"]
            .as_str()
            .expect("view id")
            .to_string();
        assert_eq!(
            node(&view, "createView")["createdByUserWorkspaceId"],
            creator_id.to_string()
        );

        let privatised = run_operation_with_auth(
            &state,
            workspace_id,
            "updateView",
            json!({ "id": view_id.clone(), "visibility": "UNLISTED" }),
            Some(&publisher),
        )
        .await;
        assert!(
            privatised.errors.is_empty(),
            "a view holder can hide a workspace view: {}",
            privatised.to_json()
        );
        assert_eq!(
            node(&privatised, "updateView")["visibility"],
            "UNLISTED",
            "the view became unlisted"
        );
        assert_eq!(
            node(&privatised, "updateView")["createdByUserWorkspaceId"],
            publisher_id.to_string(),
            "the publisher owns the view they hid"
        );

        let views_query = r#"query { getViews { id } }"#;
        let creator_ids = list_ids(&node(
            &run_query_with_auth(&state, workspace_id, views_query, json!({}), Some(&creator))
                .await,
            "getViews",
        ));
        let publisher_ids = list_ids(&node(
            &run_query_with_auth(
                &state,
                workspace_id,
                views_query,
                json!({}),
                Some(&publisher),
            )
            .await,
            "getViews",
        ));
        assert!(
            !creator_ids.contains(&view_id),
            "the original creator loses the view another member hid"
        );
        assert!(
            publisher_ids.contains(&view_id),
            "the publisher keeps the view they hid"
        );

        let republished = run_operation_with_auth(
            &state,
            workspace_id,
            "updateView",
            json!({ "id": view_id.clone(), "visibility": "WORKSPACE" }),
            Some(&publisher),
        )
        .await;
        assert!(
            republished.errors.is_empty(),
            "the publisher can share the view again: {}",
            republished.to_json()
        );
        assert_eq!(
            node(&republished, "updateView")["createdByUserWorkspaceId"],
            publisher_id.to_string(),
            "sharing a view back does not move ownership"
        );

        let creator_ids_after = list_ids(&node(
            &run_query_with_auth(&state, workspace_id, views_query, json!({}), Some(&creator))
                .await,
            "getViews",
        ));
        assert!(
            creator_ids_after.contains(&view_id),
            "the workspace view is visible to the creator again"
        );
    }

    #[tokio::test]
    async fn view_mutations_publish_metadata_events_to_the_subscribers() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, field_id) = view_fixture(&state, workspace_id, "person").await;
        let auth = view_auth_context(workspace_id, Some(Uuid::new_v4()));
        let mut stream = state
            .event_streams
            .open(workspace_id, "view-events".into(), &auth)
            .expect("the metadata event stream");

        let created = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Event view",
                "icon": "IconTable",
            }),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "createView failed: {}",
            created.to_json()
        );
        let view_id = node(&created, "createView")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let payload = stream
            .try_recv()
            .expect("the create event reaches the subscriber");
        let event = &payload["metadataEvents"][0];
        assert_eq!(event["metadataName"], "view");
        assert_eq!(event["type"], "created");
        assert_eq!(event["recordId"], view_id);
        assert_eq!(event["properties"]["after"]["name"], "Event view");
        assert!(event["properties"]["after"].get("overrides").is_some());
        assert!(
            event["properties"]["after"]["applicationUniversalIdentifier"]
                .as_str()
                .is_some()
        );

        run_operation(
            &state,
            workspace_id,
            "createViewField",
            json!({ "viewId": view_id, "fieldMetadataId": field_id.to_string() }),
        )
        .await;
        let payload = stream
            .try_recv()
            .expect("the view field event reaches the subscriber");
        assert_eq!(payload["metadataEvents"][0]["metadataName"], "viewField");
        assert_eq!(payload["metadataEvents"][0]["type"], "created");

        let second = run_operation(
            &state,
            workspace_id,
            "createView",
            json!({
                "objectMetadataId": object_id.to_string(),
                "name": "Second view",
                "icon": "IconTable",
            }),
        )
        .await;
        assert!(
            second.errors.is_empty(),
            "createView failed: {}",
            second.to_json()
        );
        let payload = stream
            .try_recv()
            .expect("the second create event reaches the subscriber");
        assert_eq!(payload["metadataEvents"][0]["type"], "created");

        let destroyed = run_view_mutation(
            &state,
            workspace_id,
            "destroyView",
            vec![("id", json!(view_id))],
        )
        .await;
        assert!(
            destroyed.errors.is_empty(),
            "destroyView failed: {}",
            destroyed.to_json()
        );
        let payload = stream
            .try_recv()
            .expect("the delete event reaches the subscriber");
        assert_eq!(payload["metadataEvents"][0]["metadataName"], "view");
        assert_eq!(payload["metadataEvents"][0]["type"], "deleted");
        assert_eq!(
            payload["metadataEvents"][0]["properties"]["before"]["name"],
            "Event view"
        );
    }

    #[tokio::test]
    async fn index_mutations_publish_metadata_events_to_the_subscribers() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, field_id) = view_fixture(&state, workspace_id, "person").await;
        let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "CREATE TABLE \"{schema_name}\".\"_person\" (id uuid PRIMARY KEY, name text)"
        )))
        .execute(&state.core_pool)
        .await
        .expect("creating the person table for the index");
        let auth = view_auth_context(workspace_id, Some(Uuid::new_v4()));
        let mut stream = state
            .event_streams
            .open(workspace_id, "index-events".into(), &auth)
            .expect("the metadata event stream");

        let created = run_operation(
            &state,
            workspace_id,
            "createOneIndex",
            json!({ "index": {
                "objectMetadataId": object_id.to_string(),
                "name": "person_name_idx",
                "fields": [{ "fieldMetadataId": field_id.to_string(), "order": 0 }],
            }}),
        )
        .await;
        assert!(
            created.errors.is_empty(),
            "createOneIndex failed: {}",
            created.to_json()
        );
        let index_id = node(&created, "createOneIndex")["id"]
            .as_str()
            .unwrap_or_default()
            .to_string();

        let payload = stream
            .try_recv()
            .expect("the index create event reaches the subscriber");
        assert_eq!(payload["metadataEvents"][0]["metadataName"], "index");
        assert_eq!(payload["metadataEvents"][0]["type"], "created");
        assert_eq!(
            Uuid::parse_str(
                payload["metadataEvents"][0]["updatedCollectionHash"]
                    .as_str()
                    .expect("index create events carry a collection token"),
            )
            .expect("index collection tokens use UUIDv4 format")
            .get_version_num(),
            4
        );

        let deleted = run_operation(
            &state,
            workspace_id,
            "deleteOneIndex",
            json!({ "id": index_id }),
        )
        .await;
        assert!(
            deleted.errors.is_empty(),
            "deleteOneIndex failed: {}",
            deleted.to_json()
        );
        let payload = stream
            .try_recv()
            .expect("the index delete event reaches the subscriber");
        assert_eq!(payload["metadataEvents"][0]["metadataName"], "index");
        assert_eq!(payload["metadataEvents"][0]["type"], "deleted");
        assert_eq!(
            Uuid::parse_str(
                payload["metadataEvents"][0]["updatedCollectionHash"]
                    .as_str()
                    .expect("index delete events carry a collection token"),
            )
            .expect("index collection tokens use UUIDv4 format")
            .get_version_num(),
            4
        );
    }

    #[tokio::test]
    async fn update_many_objects_publishes_one_grouped_batch_with_one_collection_token() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let mut ids = Vec::new();

        for (singular, plural) in [("rocket", "rockets"), ("comet", "comets")] {
            let created = run_operation(
                &state,
                workspace_id,
                "createOneObject",
                json!({ "object": {
                    "nameSingular": singular,
                    "namePlural": plural,
                    "labelSingular": singular,
                    "labelPlural": plural,
                }}),
            )
            .await;
            assert!(
                created.errors.is_empty(),
                "createOneObject failed: {}",
                created.to_json()
            );
            ids.push(
                node(&created, "createOneObject")["id"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            );
        }

        let auth = view_auth_context(workspace_id, Some(Uuid::new_v4()));
        let mut stream = state
            .event_streams
            .open(workspace_id, "object-events".into(), &auth)
            .expect("the metadata event stream");
        let updated = run_view_mutation(
            &state,
            workspace_id,
            "updateManyObjects",
            vec![(
                "inputs",
                json!([
                    { "id": ids[0], "update": { "labelPlural": "Updated rockets" } },
                    { "id": ids[1], "update": { "labelPlural": "Updated comets" } },
                ]),
            )],
        )
        .await;
        assert!(
            updated.errors.is_empty(),
            "updateManyObjects failed: {}",
            updated.to_json()
        );

        let payload = stream
            .try_recv()
            .expect("the batch update publishes one grouped metadata event");
        assert!(
            stream.try_recv().is_err(),
            "the batch update does not publish per-record event batches"
        );
        let events = payload["metadataEvents"]
            .as_array()
            .expect("metadata event payload is an array");
        assert_eq!(events.len(), ids.len());

        let mut delivered = events
            .iter()
            .map(|event| {
                (
                    event["metadataName"]
                        .as_str()
                        .unwrap_or_default()
                        .to_string(),
                    event["type"].as_str().unwrap_or_default().to_string(),
                    event["recordId"].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect::<Vec<_>>();
        delivered.sort();
        let mut expected = ids
            .iter()
            .map(|id| {
                (
                    "objectMetadata".to_string(),
                    "updated".to_string(),
                    id.clone(),
                )
            })
            .collect::<Vec<_>>();
        expected.sort();
        assert_eq!(delivered, expected);

        let tokens = events
            .iter()
            .map(|event| {
                event["updatedCollectionHash"]
                    .as_str()
                    .expect("batch events share a collection token")
            })
            .collect::<Vec<_>>();
        assert!(tokens.iter().all(|token| *token == tokens[0]));
        assert_eq!(
            Uuid::parse_str(tokens[0])
                .expect("batch collection token uses UUIDv4 format")
                .get_version_num(),
            4
        );
    }

    #[tokio::test]
    async fn validation_rule_management_matches_active_draft_permission_and_event_contracts() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };
        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await;
        let (workspace_id, _) = create_workspace(&state).await;
        let (_, object_id, field_id) = view_fixture(&state, workspace_id, "ruleFixture").await;
        let granted = validation_rule_auth_context(&state, workspace_id, true).await;
        let denied = validation_rule_auth_context(&state, workspace_id, false).await;
        let mut metadata_stream = state
            .event_streams
            .open(workspace_id, "validation-rule-management".into(), &granted)
            .expect("metadata event stream");

        let unauthenticated = run_operation_with_auth(
            &state,
            workspace_id,
            "createValidationRule",
            json!({
                "objectMetadataId": object_id,
                "name": "Unauthenticated",
                "expression": "",
                "message": "blocked",
                "isActive": false
            }),
            None,
        )
        .await;
        assert_eq!(unauthenticated.errors[0].code, "UNAUTHENTICATED");

        let denied_write = run_operation_with_auth(
            &state,
            workspace_id,
            "createValidationRule",
            json!({
                "objectMetadataId": object_id,
                "name": "Denied",
                "expression": "",
                "message": "blocked",
                "isActive": false
            }),
            Some(&denied),
        )
        .await;
        assert_eq!(denied_write.errors[0].code, "FORBIDDEN");
        assert_eq!(
            denied_write.errors[0].extensions["subCode"],
            "PERMISSION_DENIED"
        );

        let literal_boolean_error = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            &format!(
                "mutation {{ createValidationRule(input: {{ objectMetadataId: \"{object_id}\", name: \"Invalid literal\", expression: \"\", message: \"blocked\", isActive: \"true\" }}) {{ id }} }}"
            ),
            json!({}),
            Some(&granted),
        )
        .await;
        assert_eq!(literal_boolean_error.errors[0].code, "BAD_USER_INPUT");
        assert_eq!(
            literal_boolean_error.errors[0].message,
            "isActive must be a boolean"
        );
        assert_eq!(
            literal_boolean_error.errors[0].extensions["subCode"],
            "INVALID_VALIDATION_RULE_INPUT"
        );
        assert_eq!(
            literal_boolean_error.errors[0].extensions["userFriendlyMessage"],
            "Invalid validation rule input."
        );

        let variable_boolean_error = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation CreateValidationRule($input: CreateValidationRuleInput!) { createValidationRule(input: $input) { id } }",
            json!({"input": {
                "objectMetadataId": object_id,
                "name": "Invalid variable",
                "expression": "",
                "message": "blocked",
                "isActive": 1
            }}),
            Some(&granted),
        )
        .await;
        assert_eq!(variable_boolean_error.errors[0].code, "BAD_USER_INPUT");
        assert_eq!(
            variable_boolean_error.errors[0].message,
            "isActive must be a boolean"
        );

        let invalid_dto_field = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "query ValidationRules($objectMetadataId: UUID!) { validationRules(objectMetadataId: $objectMetadataId) { id bindings } }",
            json!({ "objectMetadataId": object_id }),
            Some(&granted),
        )
        .await;
        assert_eq!(
            invalid_dto_field.errors[0].code,
            "GRAPHQL_VALIDATION_FAILED"
        );
        assert!(invalid_dto_field.errors[0]
            .message
            .contains("Cannot query field \"bindings\" on type \"ValidationRule\"."));

        let invalid_create_input_field = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation CreateValidationRule($input: CreateValidationRuleInput!) { createValidationRule(input: $input) { id } }",
            json!({ "input": {
                "objectMetadataId": object_id,
                "name": "Invalid input shape",
                "expression": "",
                "message": "Invalid input shape",
                "unexpected": true
            }}),
            Some(&granted),
        )
        .await;
        assert_eq!(
            invalid_create_input_field.errors[0].code,
            "GRAPHQL_VALIDATION_FAILED"
        );
        assert!(invalid_create_input_field.errors[0].message.contains(
            "Field \"unexpected\" is not defined by type \"CreateValidationRuleInput\"."
        ));

        for input in [
            json!({ "objectMetadataId": object_id, "name": "  ", "expression": "", "message": "blocked", "isActive": false }),
            json!({ "objectMetadataId": object_id, "name": "named", "expression": "", "message": " \t ", "isActive": false }),
        ] {
            let rejected = run_operation_with_auth(
                &state,
                workspace_id,
                "createValidationRule",
                input,
                Some(&granted),
            )
            .await;
            assert_eq!(rejected.errors[0].code, "BAD_USER_INPUT");
            assert_eq!(
                rejected.errors[0].extensions["subCode"],
                "INVALID_VALIDATION_RULE_INPUT"
            );
        }

        let created = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation CreateValidationRule($input: CreateValidationRuleInput!) { createValidationRule(input: $input) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }",
            json!({ "input": {
                "objectMetadataId": object_id,
                "errorFieldMetadataId": field_id,
                "name": "  Is named  ",
                "description": "Draft description",
                "icon": "IconCheck",
                "expression": "",
                "message": "  Explain the error  ",
                "isActive": false
            }}),
            Some(&granted),
        )
        .await;
        assert!(created.errors.is_empty(), "{}", created.to_json());
        let created_rule = node(&created, "createValidationRule");
        let rule_id =
            Uuid::parse_str(created_rule["id"].as_str().expect("rule id")).expect("rule uuid");
        assert_eq!(created_rule["name"], "Is named");
        assert_eq!(created_rule["message"], "Explain the error");
        assert_eq!(created_rule["description"], "Draft description");
        assert_eq!(created_rule["icon"], "IconCheck");
        assert_eq!(created_rule["isActive"], false);
        assert_eq!(created_rule.as_object().unwrap().len(), 9);
        for field in [
            "id",
            "objectMetadataId",
            "errorFieldMetadataId",
            "name",
            "description",
            "icon",
            "expression",
            "message",
            "isActive",
        ] {
            assert!(
                created_rule.get(field).is_some(),
                "missing DTO field {field}"
            );
        }
        let create_event = metadata_stream.try_recv().expect("create metadata event");
        assert_eq!(
            create_event["metadataEvents"][0]["metadataName"],
            "validationRule"
        );
        assert_eq!(create_event["metadataEvents"][0]["type"], "created");

        let listed = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "query ValidationRules($objectMetadataId: UUID!) { validationRules(objectMetadataId: $objectMetadataId) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }",
            json!({ "objectMetadataId": object_id }),
            Some(&granted),
        )
        .await;
        assert!(listed.errors.is_empty(), "{}", listed.to_json());
        assert_eq!(
            node(&listed, "validationRules").as_array().unwrap().len(),
            1
        );

        let default_active = run_operation_with_auth(
            &state,
            workspace_id,
            "createValidationRule",
            json!({
                "objectMetadataId": object_id,
                "name": "Defaults active",
                "expression": "name == \"Widget\"",
                "message": "Default active rule"
            }),
            Some(&granted),
        )
        .await;
        assert!(
            default_active.errors.is_empty(),
            "{}",
            default_active.to_json()
        );
        let default_active_id = Uuid::parse_str(
            node(&default_active, "createValidationRule")["id"]
                .as_str()
                .expect("default active rule id"),
        )
        .expect("default active rule UUID");
        assert_eq!(
            node(&default_active, "createValidationRule")["isActive"],
            true
        );
        let default_active_create_event = metadata_stream
            .try_recv()
            .expect("default active rule create event");
        assert_eq!(
            default_active_create_event["metadataEvents"][0]["type"],
            "created"
        );
        let default_active_delete = run_field_with_auth(
            &state,
            workspace_id,
            "deleteValidationRule",
            vec![("id", json!(default_active_id.to_string()))],
            false,
            Some(&granted),
        )
        .await;
        assert!(default_active_delete.errors.is_empty());
        let default_active_delete_event = metadata_stream
            .try_recv()
            .expect("default active rule delete event");
        assert_eq!(
            default_active_delete_event["metadataEvents"][0]["type"],
            "deleted"
        );

        let api_key = crate::auth::api_keys::create_api_key(
            &state,
            workspace_id,
            crate::auth::api_keys::CreateApiKeyInput {
                name: String::from("Validation rule read test"),
                expires_at: (Utc::now() + chrono::Duration::days(1)).to_rfc3339(),
                revoked_at: None,
                role_id: sqlx::query_scalar(
                    "SELECT \"defaultRoleId\" FROM core.workspace WHERE id = $1",
                )
                .bind(workspace_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("read test role"),
            },
        )
        .await
        .expect("create test API key");
        let api_key_auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::ApiKey,
            user_id: None,
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: Some(api_key.id),
            api_key_name: Some(api_key.name),
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let api_key_list = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "query ValidationRules($objectMetadataId: UUID!) { validationRules(objectMetadataId: $objectMetadataId) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }",
            json!({ "objectMetadataId": object_id }),
            Some(&api_key_auth),
        )
        .await;
        assert!(api_key_list.errors.is_empty(), "{}", api_key_list.to_json());

        let inactive_reading_field = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "query ValidationRulesReadingField($fieldMetadataId: UUID!) { validationRulesReadingField(fieldMetadataId: $fieldMetadataId) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }",
            json!({ "fieldMetadataId": field_id }),
            Some(&granted),
        )
        .await;
        assert!(
            inactive_reading_field.errors.is_empty(),
            "{}",
            inactive_reading_field.to_json()
        );
        assert_eq!(
            node(&inactive_reading_field, "validationRulesReadingField"),
            json!([])
        );

        let empty_update = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation UpdateValidationRule($input: UpdateValidationRuleInput!) { updateValidationRule(input: $input) { id } }",
            json!({ "input": { "id": rule_id, "update": { "message": "  " } } }),
            Some(&granted),
        )
        .await;
        assert_eq!(empty_update.errors[0].code, "BAD_USER_INPUT");
        assert_eq!(
            empty_update.errors[0].extensions["subCode"],
            "INVALID_VALIDATION_RULE_INPUT"
        );

        let empty_name_update = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation UpdateValidationRule($input: UpdateValidationRuleInput!) { updateValidationRule(input: $input) { id } }",
            json!({ "input": { "id": rule_id, "update": { "name": " \t " } } }),
            Some(&granted),
        )
        .await;
        assert_eq!(
            empty_name_update.errors[0].extensions["subCode"],
            "INVALID_VALIDATION_RULE_INPUT"
        );

        let string_active_update = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation UpdateValidationRule($input: UpdateValidationRuleInput!) { updateValidationRule(input: $input) { id } }",
            json!({ "input": { "id": rule_id, "update": { "isActive": "false" } } }),
            Some(&granted),
        )
        .await;
        assert_eq!(string_active_update.errors[0].code, "BAD_USER_INPUT");
        assert_eq!(
            string_active_update.errors[0].message,
            "isActive must be a boolean"
        );

        let api_key_created = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation CreateValidationRule($input: CreateValidationRuleInput!) { createValidationRule(input: $input) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }",
            json!({ "input": {
                "objectMetadataId": object_id,
                "name": "API key draft",
                "expression": "",
                "message": "API key write principal",
                "isActive": false
            }}),
            Some(&api_key_auth),
        )
        .await;
        assert!(
            api_key_created.errors.is_empty(),
            "{}",
            api_key_created.to_json()
        );
        let api_key_rule_id = Uuid::parse_str(
            node(&api_key_created, "createValidationRule")["id"]
                .as_str()
                .expect("API key rule id"),
        )
        .expect("API key rule UUID");
        let api_key_create_event = metadata_stream
            .try_recv()
            .expect("API key rule create event");
        assert_eq!(api_key_create_event["metadataEvents"][0]["type"], "created");

        let invalid_activation = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation UpdateValidationRule($input: UpdateValidationRuleInput!) { updateValidationRule(input: $input) { id } }",
            json!({ "input": { "id": rule_id, "update": { "expression": "unknownField == 1", "isActive": true } } }),
            Some(&granted),
        )
        .await;
        assert_eq!(invalid_activation.errors[0].code, "BAD_USER_INPUT");
        assert_eq!(
            invalid_activation.errors[0].extensions["subCode"],
            "INVALID_VALIDATION_RULE_EXPRESSION"
        );

        let activated = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation UpdateValidationRule($input: UpdateValidationRuleInput!) { updateValidationRule(input: $input) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }",
            json!({ "input": { "id": rule_id, "update": { "expression": "name == \"Widget\"", "isActive": true } } }),
            Some(&granted),
        )
        .await;
        assert!(activated.errors.is_empty(), "{}", activated.to_json());
        let activation_event = metadata_stream
            .try_recv()
            .expect("rule activation metadata event");
        assert_eq!(activation_event["metadataEvents"][0]["type"], "updated");
        let activated_rule = node(&activated, "updateValidationRule");
        assert_eq!(activated_rule["description"], "Draft description");
        assert_eq!(activated_rule["icon"], "IconCheck");
        assert_eq!(activated_rule["message"], "Explain the error");
        let bindings: Value =
            sqlx::query_scalar("SELECT bindings FROM core.\"validationRule\" WHERE id = $1")
                .bind(rule_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("read active rule bindings");
        assert_eq!(bindings["name"], json!(field_id.to_string()));

        let cleared_description = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation UpdateValidationRule($input: UpdateValidationRuleInput!) { updateValidationRule(input: $input) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }",
            json!({ "input": { "id": rule_id, "update": { "description": null } } }),
            Some(&granted),
        )
        .await;
        assert!(
            cleared_description.errors.is_empty(),
            "{}",
            cleared_description.to_json()
        );
        assert_eq!(
            node(&cleared_description, "updateValidationRule")["description"],
            Value::Null
        );
        let clear_description_event = metadata_stream
            .try_recv()
            .expect("description clear metadata event");
        assert_eq!(
            clear_description_event["metadataEvents"][0]["type"],
            "updated"
        );

        let active_reading_field = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "query ValidationRulesReadingField($fieldMetadataId: UUID!) { validationRulesReadingField(fieldMetadataId: $fieldMetadataId) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }",
            json!({ "fieldMetadataId": field_id }),
            Some(&granted),
        )
        .await;
        assert_eq!(
            node(&active_reading_field, "validationRulesReadingField")
                .as_array()
                .unwrap()
                .len(),
            1
        );

        let deleted = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation DeleteValidationRule($id: UUID!) { deleteValidationRule(id: $id) { id objectMetadataId errorFieldMetadataId name description icon expression message isActive } }",
            json!({ "id": rule_id }),
            Some(&granted),
        )
        .await;
        assert!(deleted.errors.is_empty(), "{}", deleted.to_json());
        assert_eq!(node(&deleted, "deleteValidationRule")["id"], json!(rule_id));
        let delete_event = metadata_stream.try_recv().expect("delete metadata event");
        assert_eq!(delete_event["metadataEvents"][0]["type"], "deleted");
        let deleted_count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM core.\"validationRule\" WHERE id = $1")
                .bind(rule_id)
                .fetch_one(&state.core_pool)
                .await
                .expect("verify deleted rule row");
        assert_eq!(deleted_count, 0);
        let api_key_deleted = run_query_with_variables_and_auth(
            &state,
            workspace_id,
            "mutation DeleteValidationRule($id: UUID!) { deleteValidationRule(id: $id) { id } }",
            json!({ "id": api_key_rule_id }),
            Some(&api_key_auth),
        )
        .await;
        assert!(
            api_key_deleted.errors.is_empty(),
            "{}",
            api_key_deleted.to_json()
        );
        let api_key_delete_event = metadata_stream
            .try_recv()
            .expect("API key rule delete event");
        assert_eq!(api_key_delete_event["metadataEvents"][0]["type"], "deleted");
        sqlx::query("DELETE FROM core.\"apiKey\" WHERE id = $1 AND \"workspaceId\" = $2")
            .bind(api_key.id)
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("delete test-created API key");
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StubRootKind {
    Query,
    Mutation,
    Subscription,
}

pub struct StubRoot {
    pub name: &'static str,
    pub kind: StubRootKind,
    pub return_type: &'static str,
}

pub const STUB_ROOTS: &[StubRoot] = &[
    StubRoot {
        name: "agentChatChannelRoles",
        kind: StubRootKind::Query,
        return_type: "[AgentChatChannelRole!]!",
    },
    StubRoot {
        name: "agentChatChannelSummaries",
        kind: StubRootKind::Query,
        return_type: "[AgentChatChannelSummary!]!",
    },
    StubRoot {
        name: "agentChatChannelThreadIds",
        kind: StubRootKind::Query,
        return_type: "AgentChatChannelThreadIds!",
    },
    StubRoot {
        name: "agentChatChannels",
        kind: StubRootKind::Query,
        return_type: "[AgentChatChannel!]!",
    },
    StubRoot {
        name: "agentChatOpenThreadsSummary",
        kind: StubRootKind::Query,
        return_type: "AgentChatOpenThreadsSummary!",
    },
    StubRoot {
        name: "agentRunInsights",
        kind: StubRootKind::Query,
        return_type: "AgentRunInsights!",
    },
    StubRoot {
        name: "agentRunSummaries",
        kind: StubRootKind::Query,
        return_type: "[AgentRunSummary!]!",
    },
    StubRoot {
        name: "agentRuns",
        kind: StubRootKind::Query,
        return_type: "[AgentRun!]!",
    },
    StubRoot {
        name: "aiChatUsage",
        kind: StubRootKind::Query,
        return_type: "AiChatUsage",
    },
    StubRoot {
        name: "aiChatUserCreditsUsage",
        kind: StubRootKind::Query,
        return_type: "AiChatUserCreditsUsage",
    },
    StubRoot {
        name: "apiKey",
        kind: StubRootKind::Query,
        return_type: "ApiKey",
    },
    StubRoot {
        name: "apiKeys",
        kind: StubRootKind::Query,
        return_type: "[ApiKey!]!",
    },
    StubRoot {
        name: "appConnection",
        kind: StubRootKind::Query,
        return_type: "AppConnection!",
    },
    StubRoot {
        name: "appConnections",
        kind: StubRootKind::Query,
        return_type: "[AppConnection!]!",
    },
    StubRoot {
        name: "appKeyValue",
        kind: StubRootKind::Query,
        return_type: "AppKeyValue",
    },
    StubRoot {
        name: "appMessageChannels",
        kind: StubRootKind::Query,
        return_type: "[MessageChannel!]!",
    },
    StubRoot {
        name: "appMessageFolders",
        kind: StubRootKind::Query,
        return_type: "[MessageFolder!]!",
    },
    StubRoot {
        name: "applicationConnectedAccounts",
        kind: StubRootKind::Query,
        return_type: "[ApplicationConnectedAccountDTO!]!",
    },
    StubRoot {
        name: "applicationConnectionProviders",
        kind: StubRootKind::Query,
        return_type: "[ApplicationConnectionProvider!]!",
    },
    StubRoot {
        name: "applicationCoreGraphqlSchema",
        kind: StubRootKind::Query,
        return_type: "String!",
    },
    StubRoot {
        name: "applicationRegistrationTarballUrl",
        kind: StubRootKind::Query,
        return_type: "String",
    },
    StubRoot {
        name: "applicationSdkClientChecksums",
        kind: StubRootKind::Query,
        return_type: "SdkClientChecksums",
    },
    StubRoot {
        name: "billingPartnerCode",
        kind: StubRootKind::Query,
        return_type: "BillingPartnerCode!",
    },
    StubRoot {
        name: "billingPlans",
        kind: StubRootKind::Query,
        return_type: "[BillingPlan!]!",
    },
    StubRoot {
        name: "billingPortalSession",
        kind: StubRootKind::Query,
        return_type: "BillingSession!",
    },
    StubRoot {
        name: "calendarChannels",
        kind: StubRootKind::Query,
        return_type: "[PublicCalendarChannel!]!",
    },
    StubRoot {
        name: "callRecordingIdForCalendarEvent",
        kind: StubRootKind::Query,
        return_type: "UUID",
    },
    StubRoot {
        name: "chatMessages",
        kind: StubRootKind::Query,
        return_type: "[AgentMessage!]!",
    },
    StubRoot {
        name: "chatStreamCatchupChunks",
        kind: StubRootKind::Query,
        return_type: "ChatStreamCatchupChunks!",
    },
    StubRoot {
        name: "chatThread",
        kind: StubRootKind::Query,
        return_type: "AgentChatThread!",
    },
    StubRoot {
        name: "checkWorkspaceInviteHashIsValid",
        kind: StubRootKind::Query,
        return_type: "WorkspaceInviteHashValid!",
    },
    StubRoot {
        name: "checkWorkspaceSubdomainAvailability",
        kind: StubRootKind::Query,
        return_type: "SubdomainAvailabilityDTO!",
    },
    StubRoot {
        name: "currentUserApplicationAuthorizations",
        kind: StubRootKind::Query,
        return_type: "[ApplicationAuthorization!]!",
    },
    StubRoot {
        name: "enterpriseCheckoutSession",
        kind: StubRootKind::Query,
        return_type: "String",
    },
    StubRoot {
        name: "enterprisePortalSession",
        kind: StubRootKind::Query,
        return_type: "String",
    },
    StubRoot {
        name: "enterpriseSubscriptionStatus",
        kind: StubRootKind::Query,
        return_type: "EnterpriseSubscriptionStatusDTO",
    },
    StubRoot {
        name: "eventLogs",
        kind: StubRootKind::Query,
        return_type: "EventLogQueryResult!",
    },
    StubRoot {
        name: "exportApplication",
        kind: StubRootKind::Query,
        return_type: "ApplicationExport!",
    },
    StubRoot {
        name: "findApplicationRegistrationByClientId",
        kind: StubRootKind::Query,
        return_type: "PublicApplicationRegistration",
    },
    StubRoot {
        name: "findApplicationRegistrationByUniversalIdentifier",
        kind: StubRootKind::Query,
        return_type: "ApplicationRegistration",
    },
    StubRoot {
        name: "findApplicationRegistrationMonitoring",
        kind: StubRootKind::Query,
        return_type: "ApplicationMonitoring!",
    },
    StubRoot {
        name: "findApplicationRegistrationStats",
        kind: StubRootKind::Query,
        return_type: "ApplicationRegistrationStats!",
    },
    StubRoot {
        name: "findApplicationRegistrationVariables",
        kind: StubRootKind::Query,
        return_type: "[ApplicationRegistrationVariable!]!",
    },
    StubRoot {
        name: "findClaimableApplicationRegistration",
        kind: StubRootKind::Query,
        return_type: "ClaimableApplicationRegistration",
    },
    StubRoot {
        name: "findInstallApplicationJobStatus",
        kind: StubRootKind::Query,
        return_type: "JobStatus",
    },
    StubRoot {
        name: "findManyAgents",
        kind: StubRootKind::Query,
        return_type: "[Agent!]!",
    },
    StubRoot {
        name: "findManyApplicationRegistrations",
        kind: StubRootKind::Query,
        return_type: "[ApplicationRegistration!]!",
    },
    StubRoot {
        name: "findManyMarketplaceApps",
        kind: StubRootKind::Query,
        return_type: "[MarketplaceApp!]!",
    },
    StubRoot {
        name: "findManyPublicDomains",
        kind: StubRootKind::Query,
        return_type: "[PublicDomain!]!",
    },
    StubRoot {
        name: "findMarketplaceAppDetail",
        kind: StubRootKind::Query,
        return_type: "MarketplaceAppDetail!",
    },
    StubRoot {
        name: "findOneAgent",
        kind: StubRootKind::Query,
        return_type: "Agent!",
    },
    StubRoot {
        name: "findOneApplication",
        kind: StubRootKind::Query,
        return_type: "Application!",
    },
    StubRoot {
        name: "findOneApplicationRegistration",
        kind: StubRootKind::Query,
        return_type: "ApplicationRegistration!",
    },
    StubRoot {
        name: "findOneLogicFunction",
        kind: StubRootKind::Query,
        return_type: "LogicFunction!",
    },
    StubRoot {
        name: "findUninstallApplicationJobStatus",
        kind: StubRootKind::Query,
        return_type: "JobStatus",
    },
    StubRoot {
        name: "findUpgradeApplicationJobStatus",
        kind: StubRootKind::Query,
        return_type: "JobStatus",
    },
    StubRoot {
        name: "findWorkspaceAiStats",
        kind: StubRootKind::Query,
        return_type: "WorkspaceAiStats!",
    },
    StubRoot {
        name: "findWorkspaceFromInviteHash",
        kind: StubRootKind::Query,
        return_type: "WorkspaceFromInviteHash!",
    },
    StubRoot {
        name: "findWorkspaceInvitations",
        kind: StubRootKind::Query,
        return_type: "[WorkspaceInvitation!]!",
    },
    StubRoot {
        name: "frontComponent",
        kind: StubRootKind::Query,
        return_type: "FrontComponent",
    },
    StubRoot {
        name: "getAddressDetails",
        kind: StubRootKind::Query,
        return_type: "PlaceDetailsResult!",
    },
    StubRoot {
        name: "getAiSystemPromptPreview",
        kind: StubRootKind::Query,
        return_type: "AiSystemPromptPreview!",
    },
    StubRoot {
        name: "getApiKeyRoles",
        kind: StubRootKind::Query,
        return_type: "[Role!]!",
    },
    StubRoot {
        name: "getApprovedAccessDomains",
        kind: StubRootKind::Query,
        return_type: "[ApprovedAccessDomain!]!",
    },
    StubRoot {
        name: "getAutoCompleteAddress",
        kind: StubRootKind::Query,
        return_type: "[AutocompleteResult!]!",
    },
    StubRoot {
        name: "getAvailablePackages",
        kind: StubRootKind::Query,
        return_type: "JSON!",
    },
    StubRoot {
        name: "getConnectedImapSmtpCaldavAccount",
        kind: StubRootKind::Query,
        return_type: "ConnectedImapSmtpCaldavAccount!",
    },
    StubRoot {
        name: "getEmailingDomains",
        kind: StubRootKind::Query,
        return_type: "[EmailingDomain!]!",
    },
    StubRoot {
        name: "getInviteSuggestions",
        kind: StubRootKind::Query,
        return_type: "[InviteSuggestion!]!",
    },
    StubRoot {
        name: "getJobs",
        kind: StubRootKind::Query,
        return_type: "[JobStatus!]!",
    },
    StubRoot {
        name: "getLogicFunctionSourceCode",
        kind: StubRootKind::Query,
        return_type: "String",
    },
    StubRoot {
        name: "getPublicWorkspaceDataByDomain",
        kind: StubRootKind::Query,
        return_type: "PublicWorkspaceData!",
    },
    StubRoot {
        name: "getPublicWorkspaceDataById",
        kind: StubRootKind::Query,
        return_type: "PublicWorkspaceDataSummary!",
    },
    StubRoot {
        name: "getResourceCreditUsage",
        kind: StubRootKind::Query,
        return_type: "[BillingResourceCreditUsage!]!",
    },
    StubRoot {
        name: "getSSOIdentityProviders",
        kind: StubRootKind::Query,
        return_type: "[FindAvailableSSOIDP!]!",
    },
    StubRoot {
        name: "getToolIndex",
        kind: StubRootKind::Query,
        return_type: "[ToolIndexEntry!]!",
    },
    StubRoot {
        name: "getToolInputSchema",
        kind: StubRootKind::Query,
        return_type: "JSON",
    },
    StubRoot {
        name: "getUsageAnalytics",
        kind: StubRootKind::Query,
        return_type: "UsageAnalytics!",
    },
    StubRoot {
        name: "getWorkspaceCreationDefaults",
        kind: StubRootKind::Query,
        return_type: "WorkspaceCreationDefaultsDTO!",
    },
    StubRoot {
        name: "gettingStartedProgress",
        kind: StubRootKind::Query,
        return_type: "GettingStartedProgress!",
    },
    StubRoot {
        name: "gettingStartedWorkflowPreviews",
        kind: StubRootKind::Query,
        return_type: "[GettingStartedWorkflowPreview!]!",
    },
    StubRoot {
        name: "githubClaimAuthorizationUrl",
        kind: StubRootKind::Query,
        return_type: "String!",
    },
    StubRoot {
        name: "isApplicationStopped",
        kind: StubRootKind::Query,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "listPlans",
        kind: StubRootKind::Query,
        return_type: "[BillingPlan!]!",
    },
    StubRoot {
        name: "mcpServer",
        kind: StubRootKind::Query,
        return_type: "McpServer",
    },
    StubRoot {
        name: "mcpServers",
        kind: StubRootKind::Query,
        return_type: "[McpServer!]!",
    },
    StubRoot {
        name: "messageSuppressions",
        kind: StubRootKind::Query,
        return_type: "MessageSuppressionList!",
    },
    StubRoot {
        name: "metadataTranslations",
        kind: StubRootKind::Query,
        return_type: "[MetadataTranslation!]!",
    },
    StubRoot {
        name: "mostlyEmptyFieldMetadataIds",
        kind: StubRootKind::Query,
        return_type: "[UUID!]!",
    },
    StubRoot {
        name: "myApplicationPreferences",
        kind: StubRootKind::Query,
        return_type: "[ApplicationPreferences!]!",
    },
    StubRoot {
        name: "myCalendarChannels",
        kind: StubRootKind::Query,
        return_type: "[CalendarChannel!]!",
    },
    StubRoot {
        name: "myMessageChannels",
        kind: StubRootKind::Query,
        return_type: "[MessageChannel!]!",
    },
    StubRoot {
        name: "myMessageFolders",
        kind: StubRootKind::Query,
        return_type: "[MessageFolder!]!",
    },
    StubRoot {
        name: "myUserApplicationVariables",
        kind: StubRootKind::Query,
        return_type: "[WorkspaceMemberApplicationVariables!]!",
    },
    StubRoot {
        name: "objectRecordCounts",
        kind: StubRootKind::Query,
        return_type: "[ObjectRecordCount!]!",
    },
    StubRoot {
        name: "previewMessageCampaignAudience",
        kind: StubRootKind::Query,
        return_type: "CampaignAudiencePreviewDTO!",
    },
    StubRoot {
        name: "previewMessageCampaignSend",
        kind: StubRootKind::Query,
        return_type: "PreviewMessageCampaignSendOutputDTO!",
    },
    StubRoot {
        name: "publicMarketplaceAppDetail",
        kind: StubRootKind::Query,
        return_type: "MarketplaceAppDetail!",
    },
    StubRoot {
        name: "publicMarketplaceApps",
        kind: StubRootKind::Query,
        return_type: "[MarketplaceApp!]!",
    },
    StubRoot {
        name: "recordPermissions",
        kind: StubRootKind::Query,
        return_type: "[RecordPermissionsResult!]!",
    },
    StubRoot {
        name: "recordSharing",
        kind: StubRootKind::Query,
        return_type: "RecordSharingDTO!",
    },
    StubRoot {
        name: "relatedRecordPaths",
        kind: StubRootKind::Query,
        return_type: "[RelatedRecordPath!]!",
    },
    StubRoot {
        name: "skill",
        kind: StubRootKind::Query,
        return_type: "Skill",
    },
    StubRoot {
        name: "skills",
        kind: StubRootKind::Query,
        return_type: "[Skill!]!",
    },
    StubRoot {
        name: "timelineActivityTypes",
        kind: StubRootKind::Query,
        return_type: "[TimelineActivityType!]!",
    },
    StubRoot {
        name: "twoFactorAuthenticationBackupCodeStatus",
        kind: StubRootKind::Query,
        return_type: "TwoFactorAuthenticationBackupCodeStatus!",
    },
    StubRoot {
        name: "twoFactorAuthenticationRecoveryStatus",
        kind: StubRootKind::Query,
        return_type: "TwoFactorAuthenticationRecoveryStatus!",
    },
    StubRoot {
        name: "unsubscribeTopics",
        kind: StubRootKind::Query,
        return_type: "[UnsubscribeTopic!]!",
    },
    StubRoot {
        name: "usageLimits",
        kind: StubRootKind::Query,
        return_type: "[UsageLimit!]!",
    },
    StubRoot {
        name: "usageQuotaDefinitions",
        kind: StubRootKind::Query,
        return_type: "UsageQuotaDefinitions!",
    },
    StubRoot {
        name: "usageQuotaScopeConsumption",
        kind: StubRootKind::Query,
        return_type: "UsageQuotaScopeConsumption",
    },
    StubRoot {
        name: "usageQuotasWithConsumption",
        kind: StubRootKind::Query,
        return_type: "[UsageQuotaWithConsumption!]!",
    },
    StubRoot {
        name: "workspaceApplicationAuthorizations",
        kind: StubRootKind::Query,
        return_type: "[ApplicationAuthorization!]!",
    },
    StubRoot {
        name: "workspaceApplicationConnectedMemberCounts",
        kind: StubRootKind::Query,
        return_type: "[ApplicationConnectedMemberCount!]!",
    },
    StubRoot {
        name: "activateSkill",
        kind: StubRootKind::Mutation,
        return_type: "Skill!",
    },
    StubRoot {
        name: "activateWorkspace",
        kind: StubRootKind::Mutation,
        return_type: "Workspace!",
    },
    StubRoot {
        name: "addAgentChatMessageReaction",
        kind: StubRootKind::Mutation,
        return_type: "[AgentMessageReactionSummary!]!",
    },
    StubRoot {
        name: "approveApplicationIframeMediaPermissions",
        kind: StubRootKind::Mutation,
        return_type: "Application!",
    },
    StubRoot {
        name: "archiveInboxThread",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "assignAgentChatThread",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "assignRoleToAgent",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "assignRoleToApiKey",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "attachRecordToInboxThread",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "authorizeApp",
        kind: StubRootKind::Mutation,
        return_type: "AuthorizeApp!",
    },
    StubRoot {
        name: "cancelMessageCampaign",
        kind: StubRootKind::Mutation,
        return_type: "CancelMessageCampaignOutputDTO!",
    },
    StubRoot {
        name: "cancelSwitchBillingInterval",
        kind: StubRootKind::Mutation,
        return_type: "BillingUpdate!",
    },
    StubRoot {
        name: "cancelSwitchBillingPlan",
        kind: StubRootKind::Mutation,
        return_type: "BillingUpdate!",
    },
    StubRoot {
        name: "cancelSwitchResourceCreditPrice",
        kind: StubRootKind::Mutation,
        return_type: "BillingUpdate!",
    },
    StubRoot {
        name: "checkCustomDomainValidRecords",
        kind: StubRootKind::Mutation,
        return_type: "DomainValidRecords",
    },
    StubRoot {
        name: "checkPublicDomainValidRecords",
        kind: StubRootKind::Mutation,
        return_type: "DomainValidRecords",
    },
    StubRoot {
        name: "checkoutSession",
        kind: StubRootKind::Mutation,
        return_type: "BillingSession!",
    },
    StubRoot {
        name: "claimApplicationRegistrationOwnership",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationRegistration!",
    },
    StubRoot {
        name: "completeAppTarballUpload",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationRegistration!",
    },
    StubRoot {
        name: "completeApplicationFileUploads",
        kind: StubRootKind::Mutation,
        return_type: "CompleteApplicationFileUploadsResult!",
    },
    StubRoot {
        name: "completeBookCallOnboardingStep",
        kind: StubRootKind::Mutation,
        return_type: "OnboardingStepSuccess!",
    },
    StubRoot {
        name: "completeFileUpload",
        kind: StubRootKind::Mutation,
        return_type: "FileWithSignedUrl!",
    },
    StubRoot {
        name: "completeNewWorkspaceLogoUpload",
        kind: StubRootKind::Mutation,
        return_type: "FileWithSignedUrl!",
    },
    StubRoot {
        name: "completeWorkspaceLogoUpload",
        kind: StubRootKind::Mutation,
        return_type: "FileWithSignedUrl!",
    },
    StubRoot {
        name: "completeWorkspaceMemberProfilePictureUpload",
        kind: StubRootKind::Mutation,
        return_type: "FileWithSignedUrl!",
    },
    StubRoot {
        name: "connectApplicationWithApiKey",
        kind: StubRootKind::Mutation,
        return_type: "UUID!",
    },
    StubRoot {
        name: "createAgentChatChannel",
        kind: StubRootKind::Mutation,
        return_type: "AgentChatChannel!",
    },
    StubRoot {
        name: "createApiKey",
        kind: StubRootKind::Mutation,
        return_type: "ApiKey!",
    },
    StubRoot {
        name: "createAppMessageChannel",
        kind: StubRootKind::Mutation,
        return_type: "MessageChannel!",
    },
    StubRoot {
        name: "createApplicationFileUploads",
        kind: StubRootKind::Mutation,
        return_type: "CreateApplicationFileUploadsResult!",
    },
    StubRoot {
        name: "createApplicationRegistration",
        kind: StubRootKind::Mutation,
        return_type: "CreateApplicationRegistration!",
    },
    StubRoot {
        name: "createApprovedAccessDomain",
        kind: StubRootKind::Mutation,
        return_type: "ApprovedAccessDomain!",
    },
    StubRoot {
        name: "createBillingPaymentMethodSetupIntent",
        kind: StubRootKind::Mutation,
        return_type: "BillingPaymentIntent!",
    },
    StubRoot {
        name: "createCalendarEvent",
        kind: StubRootKind::Mutation,
        return_type: "CreateCalendarEventOutput!",
    },
    StubRoot {
        name: "createChatThread",
        kind: StubRootKind::Mutation,
        return_type: "AgentChatThread!",
    },
    StubRoot {
        name: "createDevelopmentApplication",
        kind: StubRootKind::Mutation,
        return_type: "DevelopmentApplication!",
    },
    StubRoot {
        name: "createEmailGroupChannel",
        kind: StubRootKind::Mutation,
        return_type: "CreateEmailGroupChannelOutput!",
    },
    StubRoot {
        name: "createEmailingDomain",
        kind: StubRootKind::Mutation,
        return_type: "EmailingDomain!",
    },
    StubRoot {
        name: "createFileUpload",
        kind: StubRootKind::Mutation,
        return_type: "FileUploadTarget!",
    },
    StubRoot {
        name: "createFrontComponent",
        kind: StubRootKind::Mutation,
        return_type: "FrontComponent!",
    },
    StubRoot {
        name: "createMcpServer",
        kind: StubRootKind::Mutation,
        return_type: "McpServer!",
    },
    StubRoot {
        name: "createMessageSuppression",
        kind: StubRootKind::Mutation,
        return_type: "MessageSuppression!",
    },
    StubRoot {
        name: "createNewWorkspaceLogoUpload",
        kind: StubRootKind::Mutation,
        return_type: "FileUploadTarget!",
    },
    StubRoot {
        name: "createOIDCIdentityProvider",
        kind: StubRootKind::Mutation,
        return_type: "SetupSso!",
    },
    StubRoot {
        name: "createObjectEvent",
        kind: StubRootKind::Mutation,
        return_type: "Analytics!",
    },
    StubRoot {
        name: "createOneAgent",
        kind: StubRootKind::Mutation,
        return_type: "Agent!",
    },
    StubRoot {
        name: "createOneLogicFunction",
        kind: StubRootKind::Mutation,
        return_type: "LogicFunction!",
    },
    StubRoot {
        name: "createPublicDomain",
        kind: StubRootKind::Mutation,
        return_type: "PublicDomain!",
    },
    StubRoot {
        name: "createRelatedRecordPath",
        kind: StubRootKind::Mutation,
        return_type: "RelatedRecordPath!",
    },
    StubRoot {
        name: "createSAMLIdentityProvider",
        kind: StubRootKind::Mutation,
        return_type: "SetupSso!",
    },
    StubRoot {
        name: "createSkill",
        kind: StubRootKind::Mutation,
        return_type: "Skill!",
    },
    StubRoot {
        name: "createSubscriptionPaymentIntent",
        kind: StubRootKind::Mutation,
        return_type: "BillingPaymentIntent!",
    },
    StubRoot {
        name: "createUnsubscribeTopic",
        kind: StubRootKind::Mutation,
        return_type: "UnsubscribeTopic!",
    },
    StubRoot {
        name: "createUsageLimit",
        kind: StubRootKind::Mutation,
        return_type: "UsageLimit!",
    },
    StubRoot {
        name: "deactivateSkill",
        kind: StubRootKind::Mutation,
        return_type: "Skill!",
    },
    StubRoot {
        name: "deleteAgentChatChannel",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteAppKeyValue",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteAppMessageChannel",
        kind: StubRootKind::Mutation,
        return_type: "MessageChannel!",
    },
    StubRoot {
        name: "deleteApplicationRegistration",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteApprovedAccessDomain",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteConnectedAccount",
        kind: StubRootKind::Mutation,
        return_type: "ConnectedAccountPublicDTO!",
    },
    StubRoot {
        name: "deleteCurrentWorkspace",
        kind: StubRootKind::Mutation,
        return_type: "Workspace!",
    },
    StubRoot {
        name: "deleteEmailGroupChannel",
        kind: StubRootKind::Mutation,
        return_type: "MessageChannel!",
    },
    StubRoot {
        name: "deleteEmailingDomain",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteFrontComponent",
        kind: StubRootKind::Mutation,
        return_type: "FrontComponent!",
    },
    StubRoot {
        name: "deleteMcpServer",
        kind: StubRootKind::Mutation,
        return_type: "McpServer!",
    },
    StubRoot {
        name: "deleteMessageSuppression",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteOneAgent",
        kind: StubRootKind::Mutation,
        return_type: "Agent!",
    },
    StubRoot {
        name: "deleteOneLogicFunction",
        kind: StubRootKind::Mutation,
        return_type: "LogicFunction!",
    },
    StubRoot {
        name: "deletePublicDomain",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteQueuedChatMessage",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteRelatedRecordPath",
        kind: StubRootKind::Mutation,
        return_type: "RelatedRecordPath!",
    },
    StubRoot {
        name: "deleteSSOIdentityProvider",
        kind: StubRootKind::Mutation,
        return_type: "DeleteSso!",
    },
    StubRoot {
        name: "deleteSkill",
        kind: StubRootKind::Mutation,
        return_type: "Skill!",
    },
    StubRoot {
        name: "deleteTwoFactorAuthenticationMethod",
        kind: StubRootKind::Mutation,
        return_type: "DeleteTwoFactorAuthenticationMethod!",
    },
    StubRoot {
        name: "deleteUnsubscribeTopic",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteUsageLimit",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "deleteUser",
        kind: StubRootKind::Mutation,
        return_type: "User!",
    },
    StubRoot {
        name: "deleteUserFromWorkspace",
        kind: StubRootKind::Mutation,
        return_type: "UserWorkspace!",
    },
    StubRoot {
        name: "deleteWorkspaceInvitation",
        kind: StubRootKind::Mutation,
        return_type: "String!",
    },
    StubRoot {
        name: "detachRecordFromInboxThread",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "disconnectConnectedAccount",
        kind: StubRootKind::Mutation,
        return_type: "ConnectedAccountPublicDTO!",
    },
    StubRoot {
        name: "duplicateDashboard",
        kind: StubRootKind::Mutation,
        return_type: "DuplicatedDashboard!",
    },
    StubRoot {
        name: "duplicateMessageList",
        kind: StubRootKind::Mutation,
        return_type: "DuplicatedMessageList!",
    },
    StubRoot {
        name: "editSSOIdentityProvider",
        kind: StubRootKind::Mutation,
        return_type: "EditSso!",
    },
    StubRoot {
        name: "endSubscriptionTrialPeriod",
        kind: StubRootKind::Mutation,
        return_type: "BillingEndTrialPeriod!",
    },
    StubRoot {
        name: "enqueueJob",
        kind: StubRootKind::Mutation,
        return_type: "EnqueueJobResult!",
    },
    StubRoot {
        name: "enqueueJobs",
        kind: StubRootKind::Mutation,
        return_type: "EnqueueJobsResult!",
    },
    StubRoot {
        name: "enrichWorkspaceCompany",
        kind: StubRootKind::Mutation,
        return_type: "WorkspaceCompanyEnrichmentResult!",
    },
    StubRoot {
        name: "executeOneLogicFunction",
        kind: StubRootKind::Mutation,
        return_type: "LogicFunctionExecutionResult!",
    },
    StubRoot {
        name: "generate",
        kind: StubRootKind::Mutation,
        return_type: "GenerateResult!",
    },
    StubRoot {
        name: "generateApiKeyToken",
        kind: StubRootKind::Mutation,
        return_type: "ApiKeyToken!",
    },
    StubRoot {
        name: "generateFrontComponentApplicationTokenPair",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationTokenPair!",
    },
    StubRoot {
        name: "generatePlaygroundToken",
        kind: StubRootKind::Mutation,
        return_type: "AuthToken!",
    },
    StubRoot {
        name: "generateTransientToken",
        kind: StubRootKind::Mutation,
        return_type: "TransientToken!",
    },
    StubRoot {
        name: "generateTwoFactorAuthenticationBackupCodes",
        kind: StubRootKind::Mutation,
        return_type: "TwoFactorAuthenticationBackupCodes!",
    },
    StubRoot {
        name: "generateTwoFactorAuthenticationRecoveryCode",
        kind: StubRootKind::Mutation,
        return_type: "TwoFactorAuthenticationRecoveryCode!",
    },
    StubRoot {
        name: "getAuthTokensFromLoginToken",
        kind: StubRootKind::Mutation,
        return_type: "AuthTokens!",
    },
    StubRoot {
        name: "getAuthTokensFromOTP",
        kind: StubRootKind::Mutation,
        return_type: "AuthTokens!",
    },
    StubRoot {
        name: "getAuthTokensFromSSOExchangeToken",
        kind: StubRootKind::Mutation,
        return_type: "AuthTokens!",
    },
    StubRoot {
        name: "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
        kind: StubRootKind::Mutation,
        return_type: "TwoFactorAuthenticationRecoveryCodeRedemption!",
    },
    StubRoot {
        name: "getAuthorizationUrlForSSO",
        kind: StubRootKind::Mutation,
        return_type: "GetAuthorizationUrlForSSO!",
    },
    StubRoot {
        name: "getLoginTokenFromCredentials",
        kind: StubRootKind::Mutation,
        return_type: "LoginToken!",
    },
    StubRoot {
        name: "goBackToPreviousOnboardingStep",
        kind: StubRootKind::Mutation,
        return_type: "OnboardingStepNavigation!",
    },
    StubRoot {
        name: "grantApplicationCapabilities",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationCapabilityGrant!",
    },
    StubRoot {
        name: "impersonate",
        kind: StubRootKind::Mutation,
        return_type: "Impersonate!",
    },
    StubRoot {
        name: "ingestAppMessages",
        kind: StubRootKind::Mutation,
        return_type: "IngestAppMessagesOutput!",
    },
    StubRoot {
        name: "initiateOTPProvisioning",
        kind: StubRootKind::Mutation,
        return_type: "InitiateTwoFactorAuthenticationProvisioning!",
    },
    StubRoot {
        name: "initiateOTPProvisioningForAuthenticatedUser",
        kind: StubRootKind::Mutation,
        return_type: "InitiateTwoFactorAuthenticationProvisioning!",
    },
    StubRoot {
        name: "installApplication",
        kind: StubRootKind::Mutation,
        return_type: "Application!",
    },
    StubRoot {
        name: "installMarketplaceApp",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "markAgentChatThreadAsDoneInChannel",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "markAppChannelThreadAsRead",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "moveAgentChatThreadToChannel",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "openDirectMessage",
        kind: StubRootKind::Mutation,
        return_type: "UUID!",
    },
    StubRoot {
        name: "prepareGettingStartedWorkflow",
        kind: StubRootKind::Mutation,
        return_type: "GettingStartedWorkflow!",
    },
    StubRoot {
        name: "refreshEnterpriseValidityToken",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "releaseEnterpriseServerBinding",
        kind: StubRootKind::Mutation,
        return_type: "EnterpriseLicenseInfoDTO!",
    },
    StubRoot {
        name: "removeAgentChatMessageReaction",
        kind: StubRootKind::Mutation,
        return_type: "[AgentMessageReactionSummary!]!",
    },
    StubRoot {
        name: "removeRecordShare",
        kind: StubRootKind::Mutation,
        return_type: "RecordSharingDTO!",
    },
    StubRoot {
        name: "removeRoleFromAgent",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "renewApplicationToken",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationTokenPair!",
    },
    StubRoot {
        name: "reopenAgentChatThreadInChannel",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "reportAppConnectionAuthFailure",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "resetAiChatAssistantProfile",
        kind: StubRootKind::Mutation,
        return_type: "AiChatAssistantProfile!",
    },
    StubRoot {
        name: "resetPageLayoutTabToDefault",
        kind: StubRootKind::Mutation,
        return_type: "PageLayoutTab!",
    },
    StubRoot {
        name: "resetPageLayoutToDefault",
        kind: StubRootKind::Mutation,
        return_type: "PageLayout!",
    },
    StubRoot {
        name: "resetPageLayoutWidgetToDefault",
        kind: StubRootKind::Mutation,
        return_type: "PageLayoutWidget!",
    },
    StubRoot {
        name: "resetTimelineActivityType",
        kind: StubRootKind::Mutation,
        return_type: "TimelineActivityType!",
    },
    StubRoot {
        name: "retryChatMessage",
        kind: StubRootKind::Mutation,
        return_type: "SendChatMessageResult!",
    },
    StubRoot {
        name: "revokeAllOtherUserSessions",
        kind: StubRootKind::Mutation,
        return_type: "Int!",
    },
    StubRoot {
        name: "revokeApiKey",
        kind: StubRootKind::Mutation,
        return_type: "ApiKey",
    },
    StubRoot {
        name: "revokeApplicationAuthorization",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "revokeTwoFactorAuthenticationRecoveryCode",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "revokeUserSession",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "revokeWorkspaceApplicationAuthorization",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "rotateApplicationRegistrationClientSecret",
        kind: StubRootKind::Mutation,
        return_type: "RotateClientSecret!",
    },
    StubRoot {
        name: "runAgent",
        kind: StubRootKind::Mutation,
        return_type: "RunAgentResult!",
    },
    StubRoot {
        name: "runApplicationHealthCheck",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationHealthCheckResult",
    },
    StubRoot {
        name: "runMyApplicationHealthCheck",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationHealthCheckResult",
    },
    StubRoot {
        name: "saveImapSmtpCaldavAccount",
        kind: StubRootKind::Mutation,
        return_type: "ImapSmtpCaldavConnectionSuccess!",
    },
    StubRoot {
        name: "sendAppChannelMessage",
        kind: StubRootKind::Mutation,
        return_type: "SendAppChannelMessageOutput!",
    },
    StubRoot {
        name: "sendChatMessage",
        kind: StubRootKind::Mutation,
        return_type: "SendChatMessageResult!",
    },
    StubRoot {
        name: "sendEmail",
        kind: StubRootKind::Mutation,
        return_type: "SendEmailOutput!",
    },
    StubRoot {
        name: "sendInboxMessage",
        kind: StubRootKind::Mutation,
        return_type: "SendInboxMessageResult!",
    },
    StubRoot {
        name: "sendInvitations",
        kind: StubRootKind::Mutation,
        return_type: "SendInvitations!",
    },
    StubRoot {
        name: "sendMessageCampaign",
        kind: StubRootKind::Mutation,
        return_type: "SendMessageCampaignOutputDTO!",
    },
    StubRoot {
        name: "sendMessageCampaignTest",
        kind: StubRootKind::Mutation,
        return_type: "SendEmailViaDomainOutput!",
    },
    StubRoot {
        name: "setAppKeyValue",
        kind: StubRootKind::Mutation,
        return_type: "AppKeyValue!",
    },
    StubRoot {
        name: "setBillingPartnerCode",
        kind: StubRootKind::Mutation,
        return_type: "BillingPartnerCode!",
    },
    StubRoot {
        name: "setEnterpriseKey",
        kind: StubRootKind::Mutation,
        return_type: "EnterpriseLicenseInfoDTO!",
    },
    StubRoot {
        name: "setRecordPrivate",
        kind: StubRootKind::Mutation,
        return_type: "RecordSharingDTO!",
    },
    StubRoot {
        name: "setRecordShare",
        kind: StubRootKind::Mutation,
        return_type: "RecordSharingDTO!",
    },
    StubRoot {
        name: "setResourceCreditSubscriptionPrice",
        kind: StubRootKind::Mutation,
        return_type: "BillingUpdate!",
    },
    StubRoot {
        name: "signOut",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "signUpInNewWorkspace",
        kind: StubRootKind::Mutation,
        return_type: "SignUp!",
    },
    StubRoot {
        name: "signUpInWorkspace",
        kind: StubRootKind::Mutation,
        return_type: "SignUp!",
    },
    StubRoot {
        name: "skipSyncEmailOnboardingStep",
        kind: StubRootKind::Mutation,
        return_type: "OnboardingStepSuccess!",
    },
    StubRoot {
        name: "snoozeAgentChatThreadInChannel",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "startChannelSync",
        kind: StubRootKind::Mutation,
        return_type: "ChannelSyncSuccess!",
    },
    StubRoot {
        name: "startWorkspaceSetupChat",
        kind: StubRootKind::Mutation,
        return_type: "StartWorkspaceSetupChatResult!",
    },
    StubRoot {
        name: "stopAgentChatStream",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "stopGenerate",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "stopImpersonation",
        kind: StubRootKind::Mutation,
        return_type: "StopImpersonation!",
    },
    StubRoot {
        name: "switchBillingPlan",
        kind: StubRootKind::Mutation,
        return_type: "BillingUpdate!",
    },
    StubRoot {
        name: "switchSubscriptionInterval",
        kind: StubRootKind::Mutation,
        return_type: "BillingUpdate!",
    },
    StubRoot {
        name: "syncAppMessageFolders",
        kind: StubRootKind::Mutation,
        return_type: "[MessageFolder!]!",
    },
    StubRoot {
        name: "syncApplication",
        kind: StubRootKind::Mutation,
        return_type: "WorkspaceMigration!",
    },
    StubRoot {
        name: "syncMarketplaceCatalog",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "syncMcpServerTools",
        kind: StubRootKind::Mutation,
        return_type: "McpServer!",
    },
    StubRoot {
        name: "transferApplicationRegistrationOwnership",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationRegistration!",
    },
    StubRoot {
        name: "triggerAddPeopleToMessageListJob",
        kind: StubRootKind::Mutation,
        return_type: "TriggerAddPeopleToMessageListJobResult!",
    },
    StubRoot {
        name: "triggerInstallApplication",
        kind: StubRootKind::Mutation,
        return_type: "TriggerInstallApplicationResult!",
    },
    StubRoot {
        name: "triggerInstallApplicationJob",
        kind: StubRootKind::Mutation,
        return_type: "TriggerInstallApplicationJobResult!",
    },
    StubRoot {
        name: "triggerUninstallApplication",
        kind: StubRootKind::Mutation,
        return_type: "TriggerUninstallApplicationResult!",
    },
    StubRoot {
        name: "triggerUninstallApplicationJob",
        kind: StubRootKind::Mutation,
        return_type: "TriggerUninstallApplicationJobResult!",
    },
    StubRoot {
        name: "triggerUpgradeApplication",
        kind: StubRootKind::Mutation,
        return_type: "TriggerUpgradeApplicationResult!",
    },
    StubRoot {
        name: "uninstallApplication",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "updateAgentChatChannel",
        kind: StubRootKind::Mutation,
        return_type: "AgentChatChannel!",
    },
    StubRoot {
        name: "updateAgentChatThreadInboxState",
        kind: StubRootKind::Mutation,
        return_type: "[AgentChatThreadParticipant!]!",
    },
    StubRoot {
        name: "updateApiKey",
        kind: StubRootKind::Mutation,
        return_type: "ApiKey",
    },
    StubRoot {
        name: "updateAppMessageChannel",
        kind: StubRootKind::Mutation,
        return_type: "MessageChannel!",
    },
    StubRoot {
        name: "updateApplication",
        kind: StubRootKind::Mutation,
        return_type: "Application!",
    },
    StubRoot {
        name: "updateApplicationRegistration",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationRegistration!",
    },
    StubRoot {
        name: "updateApplicationRegistrationVariable",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationRegistrationVariable!",
    },
    StubRoot {
        name: "updateCalendarChannel",
        kind: StubRootKind::Mutation,
        return_type: "CalendarChannel!",
    },
    StubRoot {
        name: "updateEmailGroupChannel",
        kind: StubRootKind::Mutation,
        return_type: "MessageChannel!",
    },
    StubRoot {
        name: "updateFocusedTab",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "updateFrontComponent",
        kind: StubRootKind::Mutation,
        return_type: "FrontComponent!",
    },
    StubRoot {
        name: "updateGettingStarted",
        kind: StubRootKind::Mutation,
        return_type: "GettingStartedProgress!",
    },
    StubRoot {
        name: "updateInboxNotificationSettings",
        kind: StubRootKind::Mutation,
        return_type: "UserWorkspace!",
    },
    StubRoot {
        name: "updateLabPublicFeatureFlag",
        kind: StubRootKind::Mutation,
        return_type: "FeatureFlag!",
    },
    StubRoot {
        name: "updateMcpServer",
        kind: StubRootKind::Mutation,
        return_type: "McpServer!",
    },
    StubRoot {
        name: "updateMessageChannel",
        kind: StubRootKind::Mutation,
        return_type: "MessageChannel!",
    },
    StubRoot {
        name: "updateMessageFolder",
        kind: StubRootKind::Mutation,
        return_type: "MessageFolder!",
    },
    StubRoot {
        name: "updateMessageFolders",
        kind: StubRootKind::Mutation,
        return_type: "[MessageFolder!]!",
    },
    StubRoot {
        name: "updateMyUserApplicationVariable",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "updateOneAgent",
        kind: StubRootKind::Mutation,
        return_type: "Agent!",
    },
    StubRoot {
        name: "updateOneApplicationVariable",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "updateOneLogicFunction",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "updateSkill",
        kind: StubRootKind::Mutation,
        return_type: "Skill!",
    },
    StubRoot {
        name: "updateTimelineActivityType",
        kind: StubRootKind::Mutation,
        return_type: "TimelineActivityType!",
    },
    StubRoot {
        name: "updateUnsubscribeTopic",
        kind: StubRootKind::Mutation,
        return_type: "UnsubscribeTopic!",
    },
    StubRoot {
        name: "updateUsageLimit",
        kind: StubRootKind::Mutation,
        return_type: "UsageLimit!",
    },
    StubRoot {
        name: "updateUserCreditsFallback",
        kind: StubRootKind::Mutation,
        return_type: "BillingCustomer!",
    },
    StubRoot {
        name: "updateUserEmail",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "updateWorkspace",
        kind: StubRootKind::Mutation,
        return_type: "Workspace!",
    },
    StubRoot {
        name: "updateWorkspaceAllowedEmbeddingOrigins",
        kind: StubRootKind::Mutation,
        return_type: "Workspace!",
    },
    StubRoot {
        name: "updateWorkspaceIframeMediaPermissions",
        kind: StubRootKind::Mutation,
        return_type: "Workspace!",
    },
    StubRoot {
        name: "uploadAppTarball",
        kind: StubRootKind::Mutation,
        return_type: "ApplicationRegistration!",
    },
    StubRoot {
        name: "uploadApplicationFile",
        kind: StubRootKind::Mutation,
        return_type: "File!",
    },
    StubRoot {
        name: "uploadFilesFieldFileByUniversalIdentifier",
        kind: StubRootKind::Mutation,
        return_type: "FileWithSignedUrl!",
    },
    StubRoot {
        name: "uploadNewWorkspaceLogo",
        kind: StubRootKind::Mutation,
        return_type: "FileWithSignedUrl!",
    },
    StubRoot {
        name: "uploadWorkspaceLogo",
        kind: StubRootKind::Mutation,
        return_type: "FileWithSignedUrl!",
    },
    StubRoot {
        name: "uploadWorkspaceMemberProfilePicture",
        kind: StubRootKind::Mutation,
        return_type: "FileWithSignedUrl!",
    },
    StubRoot {
        name: "upsertFieldsWidget",
        kind: StubRootKind::Mutation,
        return_type: "View!",
    },
    StubRoot {
        name: "upsertViewWidget",
        kind: StubRootKind::Mutation,
        return_type: "View!",
    },
    StubRoot {
        name: "upsertWebPushSubscription",
        kind: StubRootKind::Mutation,
        return_type: "Boolean!",
    },
    StubRoot {
        name: "validateApprovedAccessDomain",
        kind: StubRootKind::Mutation,
        return_type: "ApprovedAccessDomain!",
    },
    StubRoot {
        name: "verifyEmailAndGetWorkspaceAgnosticToken",
        kind: StubRootKind::Mutation,
        return_type: "AvailableWorkspacesAndAccessTokens!",
    },
    StubRoot {
        name: "verifyEmailingDomain",
        kind: StubRootKind::Mutation,
        return_type: "EmailingDomain!",
    },
    StubRoot {
        name: "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
        kind: StubRootKind::Mutation,
        return_type: "VerifyTwoFactorAuthenticationMethod!",
    },
    StubRoot {
        name: "eventLogsLive",
        kind: StubRootKind::Subscription,
        return_type: "[EventLogRecord!]",
    },
    StubRoot {
        name: "exportRecords",
        kind: StubRootKind::Subscription,
        return_type: "RecordExport!",
    },
    StubRoot {
        name: "logicFunctionLogs",
        kind: StubRootKind::Subscription,
        return_type: "LogicFunctionLogs!",
    },
    StubRoot {
        name: "onAgentChatEvent",
        kind: StubRootKind::Subscription,
        return_type: "AgentChatEvent!",
    },
    StubRoot {
        name: "onEventSubscription",
        kind: StubRootKind::Subscription,
        return_type: "EventSubscription",
    },
];

pub fn stub_root(name: &str) -> Option<&'static StubRoot> {
    STUB_ROOTS.iter().find(|root| root.name == name)
}

pub fn stub_root_value(return_type: &str) -> Value {
    if return_type.starts_with('[') {
        return json!([]);
    }

    let named = return_type.trim_end_matches('!');

    if !return_type.ends_with('!') {
        return Value::Null;
    }

    match named {
        "Boolean" => json!(false),
        "Int" | "Float" => json!(0),
        "String" | "ID" | "UUID" | "DateTime" | "Timestamp" | "TSVector" => json!(""),
        _ => json!({ "__typename": named }),
    }
}

pub fn stub_argument_rule(
    name: &str,
    arguments: &[(String, Value)],
) -> Option<Result<Value, GraphQlError>> {
    let supplied = |key: &str| arguments.iter().find(|(argument, _)| argument == key);

    match name {
        "findOneApplication" => {
            let id = supplied("id").and_then(|(_, value)| value.as_str());
            let universal = supplied("universalIdentifier").and_then(|(_, value)| value.as_str());

            Some(match (id, universal) {
                (None, None) => Err(GraphQlError::user_input(
                    "applicationId or applicationUniversalIdentifier is required unless the caller is an application",
                )
                .with_sub_code("INVALID_INPUT")
                .with_user_friendly_message("Invalid input provided.")),
                _ => Err(GraphQlError::not_found(format!(
                    "Application with id {} or universalIdentifier {} not found",
                    id.unwrap_or("undefined"),
                    universal.unwrap_or("undefined")
                ))
                .with_sub_code("APPLICATION_NOT_FOUND")
                .with_user_friendly_message("Application not found.")),
            })
        }
        "findClaimableApplicationRegistration" => {
            let package = supplied("sourcePackage");
            let universal = supplied("universalIdentifier").and_then(|(_, value)| value.as_str());

            let exclusivity = || {
                GraphQlError::user_input(
                    "Provide exactly one of sourcePackage or universalIdentifier",
                )
                .with_sub_code("INVALID_INPUT")
                .with_user_friendly_message("Invalid input for application registration.")
            };

            Some(match (package, universal) {
                (Some(_), None) => Ok(Value::Null),
                (None, None) => Err(exclusivity()),
                (_, Some(text)) if Uuid::parse_str(text).is_ok() => match package {
                    Some(_) => Err(exclusivity()),
                    None => Ok(Value::Null),
                },
                (_, Some(_)) => Err(
                    GraphQlError::user_input("universalIdentifier must be a UUID")
                        .with_user_friendly_message("An error occurred."),
                ),
            })
        }
        _ => None,
    }
}

pub fn stub_root_outcome(
    root: &StubRoot,
    is_query: bool,
    arguments: &[(String, Value)],
) -> Result<Value, GraphQlError> {
    let matches_kind = match root.kind {
        StubRootKind::Query => is_query,
        StubRootKind::Mutation => !is_query,
        StubRootKind::Subscription => false,
    };

    if !matches_kind {
        return Err(GraphQlError::validation(format!(
            "Cannot query field \"{}\" on type.",
            root.name
        )));
    }

    if let Some(outcome) = stub_argument_rule(root.name, arguments) {
        return outcome;
    }

    Ok(stub_root_value(root.return_type))
}
