#![allow(dead_code)]

pub mod definitions;
pub mod permissions;

use serde_json::Value;
use sha1::Digest;
use uuid::Uuid;

use crate::metadata::actions::MetadataName;
use crate::metadata::actions::UniversalAction;
use crate::metadata::actions::UniversalCreateAction;
use crate::metadata::actions::UniversalFlatEntity;
use crate::metadata::actions::WorkspaceMigration;
use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::IndexType;
use crate::metadata::flat::UniversalFlatFieldMetadata;
use crate::metadata::flat::UniversalFlatFieldMetadataOption;
use crate::metadata::flat::UniversalFlatIndexFieldMetadata;
use crate::metadata::flat::UniversalFlatIndexMetadata;
use crate::metadata::flat::UniversalFlatObjectMetadata;
use crate::metadata::flat::UniversalFlatSearchFieldMetadata;
use crate::state::AppState;
use crate::workspace_migrations::runner::run_workspace_migration;
use crate::workspace_migrations::runner::RunnerError;
use crate::workspace_migrations::runner::RunnerInput;
use crate::workspace_migrations::runner::RunnerOutcome;

pub use definitions::STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER;

const STANDARD_APPLICATION_NAME: &str = "Standard";
const STANDARD_APPLICATION_SOURCE_PATH: &str = "cli-sync";
const STANDARD_APPLICATION_VERSION: &str = "1.0.1";
const SEARCH_VECTOR_FIELD_NAME: &str = "searchVector";
const STANDARD_INDEX_VIEW_NAME: &str = "All {objectLabelPlural}";

type StandardIndexViewFieldDefinition = (&'static str, f64, i32, Option<&'static str>);
type StandardIndexViewDefinition = (&'static str, &'static [StandardIndexViewFieldDefinition]);

const STANDARD_INDEX_VIEWS: &[StandardIndexViewDefinition] = &[
    (
        "attachment",
        &[
            ("name", 0.0, 210, None),
            ("file", 1.0, 150, None),
            ("targetPerson", 2.0, 150, None),
            ("targetCompany", 3.0, 150, None),
            ("targetOpportunity", 4.0, 150, None),
            ("targetTask", 5.0, 150, None),
            ("targetNote", 6.0, 150, None),
            ("targetDashboard", 7.0, 150, None),
            ("createdBy", 9.0, 150, None),
            ("createdAt", 10.0, 150, None),
        ],
    ),
    (
        "blocklist",
        &[
            ("handle", 0.0, 150, None),
            ("workspaceMember", 1.0, 150, None),
            ("createdAt", 2.0, 150, None),
        ],
    ),
    (
        "calendarChannelEventAssociation",
        &[
            ("calendarChannelId", 0.0, 150, None),
            ("calendarEvent", 1.0, 150, None),
            ("eventExternalId", 2.0, 150, None),
            ("createdAt", 3.0, 150, None),
        ],
    ),
    (
        "calendarEvent",
        &[
            ("title", 0.0, 180, None),
            ("startsAt", 1.0, 150, None),
            ("endsAt", 2.0, 150, None),
            ("isFullDay", 3.0, 100, None),
            ("location", 4.0, 150, None),
            ("conferenceLink", 5.0, 150, None),
            ("isCanceled", 6.0, 100, None),
            ("createdAt", 7.0, 150, None),
        ],
    ),
    (
        "calendarEventParticipant",
        &[
            ("handle", 0.0, 150, None),
            ("calendarEvent", 1.0, 150, None),
            ("displayName", 2.0, 150, None),
            ("isOrganizer", 3.0, 150, None),
            ("responseStatus", 4.0, 150, None),
            ("person", 5.0, 150, None),
            ("workspaceMember", 6.0, 150, None),
            ("createdAt", 7.0, 150, None),
        ],
    ),
    (
        "callRecording",
        &[
            ("title", 0.0, 200, None),
            ("status", 1.0, 150, None),
            ("recordingRequestStatus", 2.0, 150, None),
            ("startedAt", 3.0, 150, None),
        ],
    ),
    (
        "company",
        &[
            ("name", 0.0, 180, None),
            ("domainName", 1.0, 100, Some("COUNT")),
            ("createdBy", 2.0, 150, None),
            ("accountOwner", 3.0, 150, None),
            ("createdAt", 4.0, 150, None),
            ("linkedinLink", 5.0, 170, Some("PERCENTAGE_EMPTY")),
            ("address", 6.0, 170, Some("COUNT_NOT_EMPTY")),
        ],
    ),
    (
        "dashboard",
        &[
            ("title", 0.0, 200, None),
            ("createdBy", 1.0, 150, None),
            ("createdAt", 2.0, 150, None),
            ("updatedAt", 3.0, 150, None),
        ],
    ),
    (
        "message",
        &[
            ("subject", 0.0, 180, None),
            ("messageThread", 1.0, 150, None),
            ("messageParticipants", 2.0, 150, None),
            ("receivedAt", 3.0, 150, None),
            ("headerMessageId", 4.0, 180, None),
            ("text", 5.0, 200, None),
            ("createdAt", 6.0, 150, None),
        ],
    ),
    (
        "messageCampaign",
        &[
            ("name", 0.0, 250, None),
            ("subject", 1.0, 300, None),
            ("status", 2.0, 120, None),
            ("list", 3.0, 150, None),
            ("fromAddress", 4.0, 200, None),
            ("scheduledAt", 5.0, 150, None),
            ("sentAt", 6.0, 150, None),
            ("recipients", 13.0, 150, None),
            ("createdAt", 14.0, 150, None),
        ],
    ),
    (
        "messageChannelMessageAssociation",
        &[
            ("messageChannelId", 0.0, 150, None),
            ("message", 1.0, 150, None),
            ("messageExternalId", 2.0, 150, None),
            ("direction", 3.0, 150, None),
            ("createdAt", 4.0, 150, None),
        ],
    ),
    (
        "messageChannelMessageAssociationMessageFolder",
        &[
            ("messageChannelMessageAssociation", 0.0, 150, None),
            ("messageFolderId", 1.0, 150, None),
            ("createdAt", 2.0, 150, None),
        ],
    ),
    (
        "messageList",
        &[
            ("name", 0.0, 300, None),
            ("description", 1.0, 300, None),
            ("members", 2.0, 150, None),
            ("campaigns", 3.0, 150, None),
            ("createdAt", 4.0, 150, None),
        ],
    ),
    (
        "messageListMember",
        &[
            ("id", 0.0, 210, None),
            ("person", 1.0, 150, None),
            ("list", 2.0, 150, None),
            ("createdAt", 3.0, 150, None),
        ],
    ),
    (
        "messageParticipant",
        &[
            ("handle", 0.0, 150, None),
            ("message", 1.0, 150, None),
            ("role", 2.0, 150, None),
            ("displayName", 3.0, 150, None),
            ("person", 4.0, 150, None),
            ("workspaceMember", 5.0, 150, None),
            ("createdAt", 6.0, 150, None),
        ],
    ),
    (
        "messageThread",
        &[
            ("subject", 0.0, 300, None),
            ("messages", 1.0, 150, None),
            ("updatedAt", 2.0, 150, None),
            ("createdAt", 3.0, 150, None),
        ],
    ),
    (
        "note",
        &[
            ("title", 0.0, 210, None),
            ("noteTargets", 1.0, 150, None),
            ("bodyV2", 2.0, 150, None),
            ("createdBy", 3.0, 150, None),
            ("createdAt", 4.0, 150, None),
        ],
    ),
    (
        "noteTarget",
        &[
            ("id", 0.0, 210, None),
            ("note", 1.0, 150, None),
            ("targetPerson", 2.0, 150, None),
            ("targetCompany", 3.0, 150, None),
            ("targetOpportunity", 4.0, 150, None),
        ],
    ),
    (
        "opportunity",
        &[
            ("name", 0.0, 150, None),
            ("amount", 1.0, 150, Some("AVG")),
            ("createdBy", 2.0, 150, None),
            ("closeDate", 3.0, 150, Some("MIN")),
            ("company", 4.0, 150, None),
            ("pointOfContact", 5.0, 150, None),
        ],
    ),
    (
        "person",
        &[
            ("name", 0.0, 210, None),
            ("emails", 1.0, 150, Some("COUNT_UNIQUE_VALUES")),
            ("createdBy", 2.0, 150, None),
            ("company", 3.0, 150, None),
            ("phones", 4.0, 150, Some("PERCENTAGE_EMPTY")),
            ("createdAt", 5.0, 150, Some("MIN")),
            ("jobTitle", 6.0, 150, None),
            ("linkedinLink", 7.0, 150, None),
        ],
    ),
    (
        "task",
        &[
            ("title", 0.0, 210, None),
            ("status", 2.0, 150, None),
            ("taskTargets", 3.0, 150, None),
            ("createdBy", 4.0, 150, None),
            ("dueAt", 5.0, 150, None),
            ("assignee", 6.0, 150, None),
            ("bodyV2", 7.0, 150, None),
            ("createdAt", 8.0, 150, None),
        ],
    ),
    (
        "taskTarget",
        &[
            ("id", 0.0, 210, None),
            ("task", 1.0, 150, None),
            ("targetPerson", 2.0, 150, None),
            ("targetCompany", 3.0, 150, None),
            ("targetOpportunity", 4.0, 150, None),
        ],
    ),
    (
        "timelineActivity",
        &[
            ("linkedRecordCachedName", 0.0, 210, None),
            ("happensAt", 1.0, 150, None),
            ("targetPerson", 2.0, 150, None),
            ("targetCompany", 3.0, 150, None),
            ("targetOpportunity", 4.0, 150, None),
            ("targetTask", 5.0, 150, None),
            ("targetNote", 6.0, 150, None),
            ("targetWorkflowRun", 9.0, 150, None),
            ("targetDashboard", 10.0, 150, None),
            ("workspaceMember", 11.0, 150, None),
        ],
    ),
    (
        "workflowRun",
        &[
            ("name", 0.0, 150, None),
            ("coreWorkflowId", 1.0, 150, None),
            ("status", 2.0, 150, None),
        ],
    ),
    (
        "workspaceMember",
        &[
            ("name", 0.0, 210, None),
            ("createdAt", 1.0, 150, None),
            ("ownedOpportunities", 2.0, 150, None),
            ("assignedTasks", 3.0, 150, None),
        ],
    ),
];

#[derive(Debug)]
pub struct SeedError {
    pub code: &'static str,
    pub message: String,
}

impl SeedError {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn invalid_definition(message: impl Into<String>) -> Self {
        Self::new("INVALID_STANDARD_OBJECT_DEFINITION", message)
    }

    pub fn runner(error: RunnerError) -> Self {
        Self::new("STANDARD_OBJECT_SEED_FAILED", error.to_string())
    }
}

impl From<sqlx::Error> for SeedError {
    fn from(error: sqlx::Error) -> Self {
        Self::new("STANDARD_OBJECT_SEED_FAILED", error.to_string())
    }
}

impl From<RunnerError> for SeedError {
    fn from(error: RunnerError) -> Self {
        Self::runner(error)
    }
}

#[derive(Debug, Default)]
pub struct SeedOutcome {
    pub seeded: bool,
    pub objects: usize,
    pub fields: usize,
    pub indexes: usize,
    pub views: usize,
    pub view_fields: usize,
    pub content: crate::standard_application::StandardApplicationSeedOutcome,
    pub runner: Option<RunnerOutcome>,
}

pub async fn is_seeded(state: &AppState, workspace_id: Uuid) -> Result<bool, SeedError> {
    let row: (bool,) = sqlx::query_as(
        "SELECT EXISTS(SELECT 1 FROM core.\"objectMetadata\" \
         WHERE \"workspaceId\" = $1 AND \"applicationId\" IN ( \
             SELECT id FROM core.\"application\" WHERE \"workspaceId\" = $1 \
             AND \"universalIdentifier\" = $2 \
         ))",
    )
    .bind(workspace_id)
    .bind(
        Uuid::parse_str(STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
            .expect("standard application universal identifier is a uuid"),
    )
    .fetch_one(&state.core_pool)
    .await?;

    Ok(row.0)
}

async fn ensure_standard_application(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<Uuid, SeedError> {
    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"application\" \
         WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2",
    )
    .bind(workspace_id)
    .bind(
        Uuid::parse_str(STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
            .expect("standard application universal identifier is a uuid"),
    )
    .fetch_optional(&state.core_pool)
    .await?;

    if let Some((id,)) = existing {
        return Ok(id);
    }

    let application_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO core.\"application\" \
         (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", version, \
          \"canBeUninstalled\", \"workspaceId\") \
         VALUES ($1, $2, $3, 'local', 'INSTALLED', $4, $5, false, $6)",
    )
    .bind(application_id)
    .bind(
        Uuid::parse_str(STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
            .expect("standard application universal identifier is a uuid"),
    )
    .bind(STANDARD_APPLICATION_NAME)
    .bind(STANDARD_APPLICATION_SOURCE_PATH)
    .bind(STANDARD_APPLICATION_VERSION)
    .bind(workspace_id)
    .execute(&state.core_pool)
    .await?;

    Ok(application_id)
}

fn parse_json(raw: Option<&str>) -> Result<Option<Value>, SeedError> {
    match raw {
        Some(text) => serde_json::from_str(text)
            .map(Some)
            .map_err(|error| SeedError::invalid_definition(error.to_string())),
        None => Ok(None),
    }
}

fn parse_field_type(raw: &str) -> Result<FieldMetadataType, SeedError> {
    FieldMetadataType::parse(raw)
        .ok_or_else(|| SeedError::invalid_definition(format!("unknown field type {raw}")))
}

fn parse_index_type(raw: &str) -> Result<IndexType, SeedError> {
    IndexType::parse(raw)
        .ok_or_else(|| SeedError::invalid_definition(format!("unknown index type {raw}")))
}

fn field_from_definition(
    field: &definitions::StandardFieldDefinition,
) -> Result<UniversalFlatFieldMetadata, SeedError> {
    Ok(UniversalFlatFieldMetadata {
        universal_identifier: field.universal_identifier.to_string(),
        application_universal_identifier: STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER.to_string(),
        field_type: parse_field_type(field.field_type)?,
        name: field.name.to_string(),
        label: field.label.to_string(),
        description: field.description.map(String::from),
        icon: field.icon.map(String::from),
        is_active: field.is_active,
        is_system: field.is_system,
        is_system_side_effect: field.is_system_side_effect,
        is_nullable: field.is_nullable,
        is_unique: false,
        is_searchable: false,
        is_audit_logged: field.is_audit_logged,
        is_ui_editable: field.is_ui_editable,
        disabled_field_permission_actions: None,
        is_label_synced_with_name: field.is_label_synced_with_name,
        overrides: parse_json(field.overrides_json)?,
        default_value: parse_json(field.default_value_json)?,
        universal_settings: parse_json(field.settings_json)?,
        options: parse_json(field.options_json)?,
        morph_id: match field.morph_id {
            Some(raw) => Some(
                Uuid::parse_str(raw)
                    .map_err(|error| SeedError::invalid_definition(error.to_string()))?,
            ),
            None => None,
        },
        relation_target_field_metadata_universal_identifier: field
            .relation_target_field_universal_identifier
            .map(String::from),
        relation_target_object_metadata_universal_identifier: field
            .relation_target_object_universal_identifier
            .map(String::from),
        ..UniversalFlatFieldMetadata::default()
    })
}

fn object_create_action(
    object: &definitions::StandardObjectDefinition,
    fields: Vec<UniversalFlatFieldMetadata>,
    object_id: Uuid,
    field_id_map: std::collections::HashMap<String, String>,
) -> UniversalAction {
    UniversalAction::Create(UniversalCreateAction {
        metadata_name: MetadataName::ObjectMetadata,
        id: Some(object_id.to_string()),
        flat_entity: Some(UniversalFlatEntity::ObjectMetadata(Box::new(
            UniversalFlatObjectMetadata {
                universal_identifier: object.universal_identifier.to_string(),
                application_universal_identifier: STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER
                    .to_string(),
                name_singular: object.name_singular.to_string(),
                name_plural: object.name_plural.to_string(),
                label_singular: object.label_singular.to_string(),
                label_plural: object.label_plural.to_string(),
                description: object.description.map(String::from),
                icon: object.icon.map(String::from),
                color: object.color.map(String::from),
                is_remote: false,
                is_active: object.is_active,
                is_system: object.is_system,
                is_searchable: object.is_searchable,
                is_audit_logged: object.is_audit_logged,
                is_ui_editable: true,
                is_ui_creatable: true,
                disabled_object_permission_actions: None,
                open_record_in: object.open_record_in.and_then(parse_open_record_in),
                is_label_synced_with_name: object.is_label_synced_with_name,
                overrides: parse_json(object.overrides_json).ok().flatten(),
                duplicate_criteria: parse_json(object.duplicate_criteria_json).ok().flatten(),
                shortcut: object.shortcut.map(String::from),
                label_identifier_field_metadata_universal_identifier: object
                    .label_identifier_field_universal_identifier
                    .map(String::from),
                image_identifier_field_metadata_universal_identifier: object
                    .image_identifier_field_universal_identifier
                    .map(String::from),
                target_table_name: Some(object.target_table_name.to_string()),
                ..UniversalFlatObjectMetadata::default()
            },
        ))),
        universal_flat_field_metadatas: fields,
        field_id_by_universal_identifier: Some(field_id_map),
        column_plan: Some(
            object
                .column_plan
                .iter()
                .map(|name| (*name).to_string())
                .collect(),
        ),
        ..UniversalCreateAction::default()
    })
}

fn parse_open_record_in(raw: &str) -> Option<crate::metadata::flat::ObjectOpenRecordIn> {
    match raw {
        "SIDE_PANEL" => Some(crate::metadata::flat::ObjectOpenRecordIn::SidePanel),
        "RECORD_PAGE" => Some(crate::metadata::flat::ObjectOpenRecordIn::RecordPage),
        "USER_CHOICE" => Some(crate::metadata::flat::ObjectOpenRecordIn::UserChoice),
        _ => None,
    }
}

fn field_create_action(
    field: UniversalFlatFieldMetadata,
    object_universal_identifier: &str,
    field_id: Uuid,
) -> UniversalAction {
    let mut field = field;
    field.object_metadata_universal_identifier = object_universal_identifier.to_string();

    UniversalAction::Create(UniversalCreateAction {
        metadata_name: MetadataName::FieldMetadata,
        id: Some(field_id.to_string()),
        flat_entity: Some(UniversalFlatEntity::FieldMetadata(Box::new(field))),
        ..UniversalCreateAction::default()
    })
}

fn is_relation_field(field: &definitions::StandardFieldDefinition) -> bool {
    matches!(field.field_type, "RELATION" | "MORPH_RELATION")
}

fn option_create_action(option: &definitions::StandardFieldOptionDefinition) -> UniversalAction {
    UniversalAction::Create(UniversalCreateAction {
        metadata_name: MetadataName::FieldMetadataOption,
        flat_entity: Some(UniversalFlatEntity::FieldMetadataOption(Box::new(
            UniversalFlatFieldMetadataOption {
                universal_identifier: option.universal_identifier.to_string(),
                application_universal_identifier: STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER
                    .to_string(),
                field_metadata_universal_identifier: option.field_universal_identifier.to_string(),
                value: option.value.to_string(),
                label: option.label.to_string(),
                color: option.color.map(String::from),
                position: option.position,
                is_active: true,
                ..UniversalFlatFieldMetadataOption::default()
            },
        ))),
        ..UniversalCreateAction::default()
    })
}

fn search_field_create_action(
    search_field: &definitions::StandardSearchFieldDefinition,
    id: Uuid,
) -> UniversalAction {
    UniversalAction::Create(UniversalCreateAction {
        metadata_name: MetadataName::SearchFieldMetadata,
        id: Some(id.to_string()),
        flat_entity: Some(UniversalFlatEntity::SearchFieldMetadata(Box::new(
            UniversalFlatSearchFieldMetadata {
                universal_identifier: search_field.universal_identifier.to_string(),
                application_universal_identifier: STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER
                    .to_string(),
                object_metadata_universal_identifier: search_field
                    .object_universal_identifier
                    .to_string(),
                field_metadata_universal_identifier: search_field
                    .field_universal_identifier
                    .to_string(),
                ts_vector_field_metadata_universal_identifier: search_field
                    .ts_vector_field_universal_identifier
                    .to_string(),
                position: search_field.position,
                is_system_side_effect: true,
                ..UniversalFlatSearchFieldMetadata::default()
            },
        ))),
        ..UniversalCreateAction::default()
    })
}

fn index_create_action(
    index: &definitions::StandardIndexDefinition,
) -> Result<UniversalAction, SeedError> {
    let columns = index
        .columns
        .iter()
        .map(|column| UniversalFlatIndexFieldMetadata {
            order: column.order,
            sub_field_name: column.sub_field_name.map(String::from),
            field_metadata_universal_identifier: column.field_universal_identifier.to_string(),
            ..UniversalFlatIndexFieldMetadata::default()
        })
        .collect();

    Ok(UniversalAction::Create(UniversalCreateAction {
        metadata_name: MetadataName::Index,
        flat_entity: Some(UniversalFlatEntity::IndexMetadata(Box::new(
            UniversalFlatIndexMetadata {
                universal_identifier: index.universal_identifier.to_string(),
                application_universal_identifier: STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER
                    .to_string(),
                object_metadata_universal_identifier: index.object_universal_identifier.to_string(),
                name: index.name.to_string(),
                is_unique: index.is_unique,
                index_where_clause: index.index_where_clause.map(String::from),
                index_type: parse_index_type(index.index_type)?,
                is_system_side_effect: true,
                universal_flat_index_field_metadatas: columns,
                ..UniversalFlatIndexMetadata::default()
            },
        ))),
        ..UniversalCreateAction::default()
    }))
}

fn is_ts_vector_field(field: &definitions::StandardFieldDefinition) -> bool {
    field.field_type == "TS_VECTOR"
}

#[derive(Debug, Clone, PartialEq)]
struct StandardIndexViewField {
    name: &'static str,
    field_universal_identifier: Uuid,
    position: f64,
    size: i32,
    aggregate_operation: Option<&'static str>,
    is_visible: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct StandardIndexView {
    object_universal_identifier: Uuid,
    universal_identifier: Uuid,
    name: String,
    fields: Vec<StandardIndexViewField>,
}

#[derive(Debug, Clone, PartialEq)]
struct ExistingIndexViewField {
    field_universal_identifier: Uuid,
    position: f64,
    is_visible: bool,
    size: i32,
    is_active: bool,
    is_deleted: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct ExistingIndexView {
    id: Uuid,
    universal_identifier: Uuid,
    application_id: Uuid,
    fields: Vec<ExistingIndexViewField>,
}

#[derive(Debug, Clone, PartialEq)]
struct PlannedIndexViewField {
    field: StandardIndexViewField,
    universal_identifier: Uuid,
}

#[derive(Debug, Clone, PartialEq)]
struct IndexViewSeedPlan {
    create_view: bool,
    view_id: Uuid,
    view_universal_identifier: Uuid,
    application_id: Uuid,
    fields: Vec<PlannedIndexViewField>,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct StandardIndexViewSeedOutcome {
    views: usize,
    view_fields: usize,
}

fn parse_standard_uuid(raw: &str) -> Result<Uuid, SeedError> {
    Uuid::parse_str(raw).map_err(|error| SeedError::invalid_definition(error.to_string()))
}

fn deterministic_uuid(namespace: Uuid, name: &str) -> Uuid {
    let mut hasher = sha1::Sha1::new();
    hasher.update(namespace.as_bytes());
    hasher.update(name.as_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x50;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Uuid::from_bytes(bytes)
}

fn standard_index_view_universal_identifier(object_universal_identifier: Uuid) -> Uuid {
    deterministic_uuid(
        parse_standard_uuid(STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
            .expect("standard application universal identifier is a uuid"),
        &format!("view:{object_universal_identifier}:INDEX"),
    )
}

fn standard_index_view_field_universal_identifier(
    view_universal_identifier: Uuid,
    field_universal_identifier: Uuid,
) -> Uuid {
    deterministic_uuid(
        parse_standard_uuid(STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)
            .expect("standard application universal identifier is a uuid"),
        &format!("viewField:{view_universal_identifier}:{field_universal_identifier}"),
    )
}

pub(crate) fn seeded_metadata_id(
    workspace_id: Uuid,
    metadata_name: &str,
    universal_identifier: Uuid,
) -> Uuid {
    deterministic_uuid(
        workspace_id,
        &format!("{metadata_name}:{universal_identifier}"),
    )
}

fn build_standard_index_views() -> Result<Vec<StandardIndexView>, SeedError> {
    let mut views = Vec::with_capacity(STANDARD_INDEX_VIEWS.len());
    let mut seen_objects = std::collections::HashSet::new();

    for &(object_name, field_definitions) in STANDARD_INDEX_VIEWS {
        let object = definitions::STANDARD_OBJECTS
            .iter()
            .find(|candidate| candidate.name_singular == object_name)
            .ok_or_else(|| {
                SeedError::invalid_definition(format!(
                    "unknown standard INDEX view object {object_name}"
                ))
            })?;

        if !seen_objects.insert(object.universal_identifier) {
            return Err(SeedError::invalid_definition(format!(
                "invalid standard INDEX view object {object_name}"
            )));
        }

        let object_universal_identifier = parse_standard_uuid(object.universal_identifier)?;
        let universal_identifier =
            standard_index_view_universal_identifier(object_universal_identifier);
        let mut fields = Vec::with_capacity(field_definitions.len());
        let mut seen_fields = std::collections::HashSet::new();

        for &(field_name, position, size, aggregate_operation) in field_definitions {
            let field = object
                .fields
                .iter()
                .find(|candidate| candidate.name == field_name)
                .ok_or_else(|| {
                    SeedError::invalid_definition(format!(
                        "unknown field {}.{field_name} in standard INDEX view",
                        object.name_singular
                    ))
                })?;
            let field_universal_identifier = parse_standard_uuid(field.universal_identifier)?;

            if !seen_fields.insert(field_universal_identifier) {
                return Err(SeedError::invalid_definition(format!(
                    "duplicate field {}.{field_name} in standard INDEX view",
                    object.name_singular
                )));
            }

            fields.push(StandardIndexViewField {
                name: field_name,
                field_universal_identifier,
                position,
                size,
                aggregate_operation,
                is_visible: true,
            });
        }

        if fields
            .windows(2)
            .any(|pair| pair[0].position >= pair[1].position)
        {
            return Err(SeedError::invalid_definition(format!(
                "unordered fields in standard INDEX view for {}",
                object.name_singular
            )));
        }

        views.push(StandardIndexView {
            object_universal_identifier,
            universal_identifier,
            name: STANDARD_INDEX_VIEW_NAME.to_string(),
            fields,
        });
    }

    Ok(views)
}

fn next_free_position(occupied: &[f64]) -> f64 {
    let mut position = occupied
        .iter()
        .copied()
        .filter(|position| position.is_finite())
        .map(|position| position.floor() + 1.0)
        .fold(0.0_f64, f64::max);

    while occupied.contains(&position) {
        position += 1.0;
    }

    position
}

fn plan_standard_index_view(
    view: &StandardIndexView,
    workspace_id: Uuid,
    standard_application_id: Uuid,
    existing: Option<&ExistingIndexView>,
) -> IndexViewSeedPlan {
    let (create_view, view_id, view_universal_identifier, application_id, existing_fields) =
        match existing {
            Some(existing) => (
                false,
                existing.id,
                existing.universal_identifier,
                existing.application_id,
                existing.fields.as_slice(),
            ),
            None => (
                true,
                seeded_metadata_id(workspace_id, "view", view.universal_identifier),
                view.universal_identifier,
                standard_application_id,
                &[] as &[ExistingIndexViewField],
            ),
        };

    let present: std::collections::HashSet<Uuid> = existing_fields
        .iter()
        .map(|field| field.field_universal_identifier)
        .collect();
    let mut occupied: Vec<f64> = existing_fields
        .iter()
        .filter(|field| !field.is_deleted)
        .map(|field| field.position)
        .collect();
    let mut fields = Vec::new();

    for field in &view.fields {
        if present.contains(&field.field_universal_identifier) {
            continue;
        }

        let mut field = field.clone();
        if occupied.contains(&field.position) {
            field.position = next_free_position(&occupied);
        }
        occupied.push(field.position);

        fields.push(PlannedIndexViewField {
            universal_identifier: standard_index_view_field_universal_identifier(
                view_universal_identifier,
                field.field_universal_identifier,
            ),
            field,
        });
    }

    IndexViewSeedPlan {
        create_view,
        view_id,
        view_universal_identifier,
        application_id,
        fields,
    }
}

pub fn build_standard_seed_migration() -> Result<WorkspaceMigration, SeedError> {
    let mut actions: Vec<UniversalAction> = Vec::new();

    let mut object_ids: std::collections::HashMap<&str, Uuid> = std::collections::HashMap::new();

    for object in definitions::STANDARD_OBJECTS {
        object_ids.insert(object.universal_identifier, Uuid::new_v4());
    }

    let mut field_ids: std::collections::HashMap<&str, Uuid> = std::collections::HashMap::new();

    for object in definitions::STANDARD_OBJECTS {
        for field in object.fields {
            field_ids.insert(field.universal_identifier, Uuid::new_v4());
        }
    }

    let mut search_field_ids: std::collections::HashMap<&str, Uuid> =
        std::collections::HashMap::new();

    for search_field in definitions::STANDARD_SEARCH_FIELDS {
        search_field_ids.insert(search_field.universal_identifier, Uuid::new_v4());
    }

    for search_field in definitions::STANDARD_SEARCH_FIELDS {
        actions.push(search_field_create_action(
            search_field,
            search_field_ids[search_field.universal_identifier],
        ));
    }

    for object in definitions::STANDARD_OBJECTS {
        let mut object_fields: Vec<UniversalFlatFieldMetadata> = Vec::new();
        let mut field_id_map: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();

        for field in object.fields {
            if is_relation_field(field) {
                continue;
            }

            let built = field_from_definition(field)?;

            field_id_map.insert(
                field.universal_identifier.to_string(),
                field_ids[field.universal_identifier].to_string(),
            );

            object_fields.push(built);
        }

        actions.push(object_create_action(
            object,
            object_fields,
            object_ids[object.universal_identifier],
            field_id_map,
        ));
    }

    for object in definitions::STANDARD_OBJECTS {
        for field in object.fields {
            if !is_relation_field(field) {
                continue;
            }

            actions.push(field_create_action(
                field_from_definition(field)?,
                object.universal_identifier,
                field_ids[field.universal_identifier],
            ));
        }
    }

    for option in definitions::STANDARD_FIELD_OPTIONS {
        actions.push(option_create_action(option));
    }

    for index in definitions::STANDARD_INDEXES {
        actions.push(index_create_action(index)?);
    }

    Ok(WorkspaceMigration {
        actions,
        application_universal_identifier: STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER.to_string(),
    })
}

async fn load_existing_index_view(
    connection: &mut sqlx::PgConnection,
    workspace_id: Uuid,
    object_id: Uuid,
) -> Result<Option<ExistingIndexView>, SeedError> {
    let view: Option<(Uuid, Uuid, Uuid)> = sqlx::query_as(
        "SELECT id, \"universalIdentifier\", \"applicationId\" FROM core.view \
         WHERE \"workspaceId\" = $1 AND \"objectMetadataId\" = $2 AND key = 'INDEX' \
           AND \"deletedAt\" IS NULL \
         ORDER BY position, id LIMIT 1",
    )
    .bind(workspace_id)
    .bind(object_id)
    .fetch_optional(&mut *connection)
    .await?;

    let Some((id, universal_identifier, application_id)) = view else {
        return Ok(None);
    };

    let rows: Vec<(Uuid, f64, bool, i32, bool, bool)> = sqlx::query_as(
        "SELECT field.\"universalIdentifier\", \"viewField\".position, \
                \"viewField\".\"isVisible\", \"viewField\".size, \"viewField\".\"isActive\", \
                \"viewField\".\"deletedAt\" IS NOT NULL \
         FROM core.\"viewField\" \"viewField\" \
         JOIN core.\"fieldMetadata\" field ON field.id = \"viewField\".\"fieldMetadataId\" \
         WHERE \"viewField\".\"workspaceId\" = $1 AND \"viewField\".\"viewId\" = $2 \
         ORDER BY \"viewField\".position, \"viewField\".id",
    )
    .bind(workspace_id)
    .bind(id)
    .fetch_all(&mut *connection)
    .await?;

    Ok(Some(ExistingIndexView {
        id,
        universal_identifier,
        application_id,
        fields: rows
            .into_iter()
            .map(
                |(
                    field_universal_identifier,
                    position,
                    is_visible,
                    size,
                    is_active,
                    is_deleted,
                )| ExistingIndexViewField {
                    field_universal_identifier,
                    position,
                    is_visible,
                    size,
                    is_active,
                    is_deleted,
                },
            )
            .collect(),
    }))
}

async fn seed_standard_index_views(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<StandardIndexViewSeedOutcome, SeedError> {
    let views = build_standard_index_views()?;
    let standard_application_identifier =
        parse_standard_uuid(STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER)?;
    let mut transaction = state.core_pool.begin().await?;
    let locked_workspace: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM core.\"workspace\" WHERE id = $1 AND \"deletedAt\" IS NULL FOR UPDATE",
    )
    .bind(workspace_id)
    .fetch_optional(&mut *transaction)
    .await?;

    if locked_workspace.is_none() {
        return Err(SeedError::new(
            "STANDARD_OBJECT_SEED_FAILED",
            format!("workspace {workspace_id} not found"),
        ));
    }

    let standard_application_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM core.\"application\" \
         WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2",
    )
    .bind(workspace_id)
    .bind(standard_application_identifier)
    .fetch_one(&mut *transaction)
    .await?;

    let mut outcome = StandardIndexViewSeedOutcome::default();

    for view in views {
        let object_id: Option<(Uuid,)> = sqlx::query_as(
            "SELECT id FROM core.\"objectMetadata\" \
             WHERE \"workspaceId\" = $1 AND \"applicationId\" = $2 \
               AND \"universalIdentifier\" = $3",
        )
        .bind(workspace_id)
        .bind(standard_application_id)
        .bind(view.object_universal_identifier)
        .fetch_optional(&mut *transaction)
        .await?;

        let Some((object_id,)) = object_id else {
            continue;
        };

        let existing = load_existing_index_view(&mut transaction, workspace_id, object_id).await?;
        let plan = if let Some(existing) = existing.as_ref() {
            plan_standard_index_view(&view, workspace_id, standard_application_id, Some(existing))
        } else {
            let inserted: Option<(Uuid,)> = sqlx::query_as(
                "INSERT INTO core.view \
                 (id, \"universalIdentifier\", name, \"objectMetadataId\", type, key, icon, \
                  position, \"workspaceId\", \"applicationId\", \"isSystemSideEffect\") \
                 VALUES ($1, $2, $3, $4, 'TABLE'::core.view_type_enum, \
                         'INDEX'::core.view_key_enum, 'IconTable', 0, $5, $6, true) \
                 ON CONFLICT DO NOTHING RETURNING id",
            )
            .bind(seeded_metadata_id(
                workspace_id,
                "view",
                view.universal_identifier,
            ))
            .bind(view.universal_identifier)
            .bind(&view.name)
            .bind(object_id)
            .bind(workspace_id)
            .bind(standard_application_id)
            .fetch_optional(&mut *transaction)
            .await?;

            if inserted.is_some() {
                outcome.views += 1;
                plan_standard_index_view(&view, workspace_id, standard_application_id, None)
            } else {
                let reserved: Option<(Uuid, bool)> = sqlx::query_as(
                    "SELECT id, \"deletedAt\" IS NOT NULL FROM core.view \
                     WHERE \"workspaceId\" = $1 AND \"universalIdentifier\" = $2",
                )
                .bind(workspace_id)
                .bind(view.universal_identifier)
                .fetch_optional(&mut *transaction)
                .await?;

                if reserved.is_some_and(|(_, is_deleted)| is_deleted) {
                    continue;
                }

                let existing = load_existing_index_view(&mut transaction, workspace_id, object_id)
                    .await?
                    .ok_or_else(|| {
                        SeedError::new(
                            "STANDARD_OBJECT_SEED_FAILED",
                            format!("standard INDEX view {} could not be created", view.name),
                        )
                    })?;

                plan_standard_index_view(
                    &view,
                    workspace_id,
                    standard_application_id,
                    Some(&existing),
                )
            }
        };

        for planned_field in plan.fields {
            let field_id: Option<(Uuid,)> = sqlx::query_as(
                "SELECT id FROM core.\"fieldMetadata\" \
                 WHERE \"workspaceId\" = $1 AND \"objectMetadataId\" = $2 \
                   AND \"universalIdentifier\" = $3",
            )
            .bind(workspace_id)
            .bind(object_id)
            .bind(planned_field.field.field_universal_identifier)
            .fetch_optional(&mut *transaction)
            .await?;

            let Some((field_id,)) = field_id else {
                continue;
            };
            let field = planned_field.field;

            let result = sqlx::query(
                "INSERT INTO core.\"viewField\" \
                 (id, \"universalIdentifier\", \"fieldMetadataId\", \"isVisible\", size, \
                  position, \"aggregateOperation\", \"viewId\", \"workspaceId\", \
                  \"applicationId\", \"isSystemSideEffect\", \"isCanonical\") \
                 VALUES ($1, $2, $3, $4, $5, $6, \
                         $7::core.\"viewField_aggregateoperation_enum\", $8, $9, $10, true, true) \
                 ON CONFLICT DO NOTHING",
            )
            .bind(seeded_metadata_id(
                workspace_id,
                "viewField",
                planned_field.universal_identifier,
            ))
            .bind(planned_field.universal_identifier)
            .bind(field_id)
            .bind(field.is_visible)
            .bind(field.size)
            .bind(field.position)
            .bind(field.aggregate_operation)
            .bind(plan.view_id)
            .bind(workspace_id)
            .bind(plan.application_id)
            .execute(&mut *transaction)
            .await?;

            outcome.view_fields += result.rows_affected() as usize;
        }
    }

    if outcome.views > 0 || outcome.view_fields > 0 {
        sqlx::query(
            "UPDATE core.\"workspace\" SET \"metadataVersion\" = \"metadataVersion\" + 1, \
             \"updatedAt\" = now() WHERE id = $1",
        )
        .bind(workspace_id)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;

    if outcome.views > 0 || outcome.view_fields > 0 {
        crate::metadata::cache::invalidate_workspace_maps(state, workspace_id).await;
    }

    Ok(outcome)
}

pub fn backfill_is_enabled() -> bool {
    std::env::var("NUDGE_STANDARD_VIEW_BACKFILL")
        .map(|value| value == "true" || value == "1")
        .unwrap_or(false)
}

pub async fn backfill_missing_index_views(state: &AppState) -> usize {
    let rows: Vec<(Uuid,)> = match sqlx::query_as(
        "SELECT w.id FROM core.\"workspace\" w \
         WHERE w.\"deletedAt\" IS NULL AND w.\"activationStatus\" IN ('CREATED', 'ACTIVE') \
         AND EXISTS (SELECT 1 FROM core.\"objectMetadata\" om \
                     WHERE om.\"workspaceId\" = w.id) \
         AND NOT EXISTS (SELECT 1 FROM core.view v \
                         WHERE v.\"workspaceId\" = w.id AND v.key = 'INDEX') \
         ORDER BY w.\"createdAt\"",
    )
    .fetch_all(&state.core_pool)
    .await
    {
        Ok(rows) => rows,
        Err(error) => {
            tracing::warn!(%error, "the standard index view backfill scan failed");
            return 0;
        }
    };

    let mut backfilled = 0_usize;

    for (workspace_id,) in rows {
        let content = match crate::standard_application::seed_standard_application_content(
            state,
            workspace_id,
        )
        .await
        {
            Ok(content) => Some(content),
            Err(error) => {
                tracing::warn!(
                    workspace_id = %workspace_id,
                    code = error.code,
                    message = %error.message,
                    "the standard application content backfill failed"
                );
                None
            }
        };

        let outcome = match seed_standard_index_views(state, workspace_id).await {
            Ok(outcome) => outcome,
            Err(error) => {
                tracing::warn!(
                    workspace_id = %workspace_id,
                    code = error.code,
                    message = %error.message,
                    "the standard index view backfill failed"
                );
                continue;
            }
        };

        let content_rows = content.as_ref().map_or(0, |content| content.rows);
        let content_deferred = content.as_ref().map_or(0, |content| content.deferred);

        if outcome.views == 0 && content_rows == 0 && content_deferred == 0 {
            continue;
        }

        backfilled += 1;
        tracing::info!(
            workspace_id = %workspace_id,
            views = outcome.views,
            view_fields = outcome.view_fields,
            rows = content_rows,
            deferred = content_deferred,
            "standard index views backfilled"
        );
    }

    backfilled
}

pub async fn seed_standard_objects(
    state: &AppState,
    workspace_id: Uuid,
) -> Result<SeedOutcome, SeedError> {
    if is_seeded(state, workspace_id).await? {
        let content =
            crate::standard_application::seed_standard_application_content(state, workspace_id)
                .await?;
        let outcome = seed_standard_index_views(state, workspace_id).await?;

        return Ok(SeedOutcome {
            views: outcome.views,
            view_fields: outcome.view_fields,
            content,
            ..SeedOutcome::default()
        });
    }

    ensure_standard_application(state, workspace_id).await?;

    let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);

    let is_permission_tables_enabled: bool = sqlx::query_scalar(
        "SELECT value FROM core.\"featureFlag\" WHERE \"workspaceId\" = $1 AND key = 'IS_PERMISSION_TABLES_ENABLED'",
    )
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await
    .map_err(|error| SeedError::new("STANDARD_OBJECT_SEED_FAILED", error.to_string()))?
    .unwrap_or_else(|| {
        std::env::var("IS_PERMISSION_TABLES_ENABLED")
            .map(|v| v != "false" && v != "0")
            .unwrap_or(true)
    });

    if is_permission_tables_enabled {
        let mut transaction =
            state.core_pool.begin().await.map_err(|error| {
                SeedError::new("STANDARD_OBJECT_SEED_FAILED", error.to_string())
            })?;

        permissions::create_permission_tables(&mut transaction, &schema_name)
            .await
            .map_err(|error| SeedError::new("STANDARD_OBJECT_SEED_FAILED", error.message))?;

        transaction
            .commit()
            .await
            .map_err(|error| SeedError::new("STANDARD_OBJECT_SEED_FAILED", error.to_string()))?;
    }

    let migration = build_standard_seed_migration()?;

    let runner = run_workspace_migration(
        state,
        RunnerInput {
            workspace_id,
            migration: &migration,
            should_defer_actions: false,
        },
    )
    .await
    .map_err(SeedError::runner)?;

    let content =
        crate::standard_application::seed_standard_application_content(state, workspace_id).await?;
    let outcome = seed_standard_index_views(state, workspace_id).await?;

    Ok(SeedOutcome {
        seeded: true,
        objects: definitions::STANDARD_OBJECTS.len(),
        fields: definitions::STANDARD_OBJECTS
            .iter()
            .map(|object| object.fields.len())
            .sum(),
        indexes: definitions::STANDARD_INDEXES.len(),
        views: outcome.views,
        view_fields: outcome.view_fields,
        content,
        runner: Some(runner),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nudge_core::NodeEnv;

    static TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    fn test_config(pg_database_url: String) -> nudge_core::Config {
        nudge_core::Config {
            node_env: NodeEnv::Test,
            node_port: 3999,
            server_url: "http://localhost:3999".to_string(),
            pg_database_url,
            pg_pool_max_connections: 4,
            redis_url: "redis://127.0.0.1:6399".to_string(),
            redis_cache_prefix: String::new(),
            app_secret: "integration-test-secret".to_string(),
            encryption_key: None,
            fallback_encryption_key: None,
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

    async fn test_state(url: &str) -> Option<AppState> {
        let state = AppState::connect(&test_config(url.to_string()))
            .await
            .expect("connecting nudge state");

        crate::workspace_migrations::ddl::test_support::migrate_core(url)
            .await
            .expect("running core migrations");

        Some(state)
    }

    #[tokio::test]
    async fn the_index_view_sweep_recreates_views_missing_from_a_workspace() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let _guard = TEST_LOCK.lock().await;
        let state = test_state(&url).await.expect("connecting the test state");

        let workspace_id = Uuid::new_v4();
        let application_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);

        let mut fixture = state.core_pool.begin().await.expect("fixture transaction");
        sqlx::query(
            "INSERT INTO core.\"workspace\" \
             (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
              \"isPasswordAuthEnabled\", \"databaseSchema\", \"workspaceCustomApplicationId\") \
             VALUES ($1, 'View Sweep', $2, 'PENDING_CREATION', $3, true, $4, $5)",
        )
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(format!("sweep-{}", &workspace_id.simple().to_string()[..8]))
        .bind(&schema_name)
        .bind(application_id)
        .execute(&mut *fixture)
        .await
        .expect("inserting the sweep workspace");
        sqlx::query(
            "INSERT INTO core.\"application\" \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $2, 'View Sweep Application', 'LOCAL', 'INSTALLED', '', $3)",
        )
        .bind(application_id)
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .execute(&mut *fixture)
        .await
        .expect("inserting the custom application");
        sqlx::query(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Member', $3, $4)",
        )
        .bind(role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(&mut *fixture)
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
        .execute(&mut *fixture)
        .await
        .expect("inserting the standard admin role");
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "CREATE SCHEMA IF NOT EXISTS \"{schema_name}\""
        )))
        .execute(&mut *fixture)
        .await
        .expect("creating the sweep schema");
        sqlx::query(
            "UPDATE core.\"workspace\" SET \"activationStatus\" = 'CREATED', \
             \"defaultRoleId\" = $2 WHERE id = $1",
        )
        .bind(workspace_id)
        .bind(role_id)
        .execute(&mut *fixture)
        .await
        .expect("activating the sweep workspace");
        fixture
            .commit()
            .await
            .expect("committing the sweep fixture");

        seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the sweep workspace");

        let seeded: (i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM core.view WHERE \"workspaceId\" = $1 AND key = 'INDEX'), \
                    (SELECT count(*) FROM core.\"viewField\" vf \
                     JOIN core.view v ON v.id = vf.\"viewId\" \
                     WHERE v.\"workspaceId\" = $1)",
        )
        .bind(workspace_id)
        .fetch_one(&state.core_pool)
        .await
        .expect("counting the seeded views");
        assert!(seeded.0 > 0, "seeding creates the standard index views");
        assert!(seeded.1 > 0, "seeding orders the index view fields");

        for status in ["CREATED", "ACTIVE"] {
            sqlx::query(
                "UPDATE core.\"workspace\" SET \"activationStatus\" = \
                 $2::core.\"workspace_activationStatus_enum\" WHERE id = $1",
            )
            .bind(workspace_id)
            .bind(status)
            .execute(&state.core_pool)
            .await
            .expect("switching the fixture activation status");
            sqlx::query(
                "DELETE FROM core.\"viewField\" WHERE \"viewId\" IN \
                 (SELECT id FROM core.view WHERE \"workspaceId\" = $1)",
            )
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("removing the fixture view fields");
            sqlx::query("DELETE FROM core.view WHERE \"workspaceId\" = $1")
                .bind(workspace_id)
                .execute(&state.core_pool)
                .await
                .expect("removing the fixture views");

            let backfilled = backfill_missing_index_views(&state).await;
            assert!(
                backfilled > 0,
                "the sweep recreates the deleted views for a {status} workspace"
            );

            let restored: (i64, i64) = sqlx::query_as(
                "SELECT (SELECT count(*) FROM core.view WHERE \"workspaceId\" = $1 AND key = 'INDEX'), \
                        (SELECT count(*) FROM core.\"viewField\" vf \
                         JOIN core.view v ON v.id = vf.\"viewId\" \
                         WHERE v.\"workspaceId\" = $1)",
            )
            .bind(workspace_id)
            .fetch_one(&state.core_pool)
            .await
            .expect("counting the restored views");
            assert_eq!(restored.0, seeded.0, "the same index views return");
            assert_eq!(restored.1, seeded.1, "the same view fields return");

            backfill_missing_index_views(&state).await;
            let repeated: (i64,) = sqlx::query_as(
                "SELECT count(*) FROM core.view WHERE \"workspaceId\" = $1 AND key = 'INDEX'",
            )
            .bind(workspace_id)
            .fetch_one(&state.core_pool)
            .await
            .expect("counting after the second sweep");
            assert_eq!(repeated.0, restored.0, "the sweep is idempotent");
        }

        sqlx::query(
            "DELETE FROM core.\"viewField\" WHERE \"viewId\" IN \
             (SELECT id FROM core.view WHERE \"workspaceId\" = $1)",
        )
        .bind(workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("cleaning the fixture view fields");
        sqlx::query("DELETE FROM core.view WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("cleaning the fixture views");
        sqlx::query("DELETE FROM core.\"workspace\" WHERE id = $1")
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("cleaning the fixture workspace");
    }

    #[test]
    fn the_definitions_match_the_reference_counts() {
        assert_eq!(definitions::STANDARD_OBJECTS.len(), 37);

        let field_count: usize = definitions::STANDARD_OBJECTS
            .iter()
            .map(|object| object.fields.len())
            .sum();

        assert_eq!(field_count, 636);
        assert_eq!(definitions::STANDARD_INDEXES.len(), 123);
        assert_eq!(definitions::STANDARD_SEARCH_FIELDS.len(), 34);
    }

    #[test]
    fn the_standard_index_view_seed_matches_the_reference_shape() {
        let views = build_standard_index_views().expect("building standard INDEX views");
        let expected_objects: std::collections::HashSet<&str> = [
            "attachment",
            "blocklist",
            "calendarChannelEventAssociation",
            "calendarEvent",
            "calendarEventParticipant",
            "callRecording",
            "company",
            "dashboard",
            "message",
            "messageCampaign",
            "messageChannelMessageAssociation",
            "messageChannelMessageAssociationMessageFolder",
            "messageList",
            "messageListMember",
            "messageParticipant",
            "messageThread",
            "note",
            "noteTarget",
            "opportunity",
            "person",
            "task",
            "taskTarget",
            "timelineActivity",
            "workflowRun",
            "workspaceMember",
        ]
        .into_iter()
        .collect();
        let actual_objects: std::collections::HashSet<&str> = STANDARD_INDEX_VIEWS
            .iter()
            .map(|(object_name, _)| *object_name)
            .collect();

        assert_eq!(views.len(), 25);
        assert_eq!(actual_objects, expected_objects);
        assert_eq!(
            views.iter().map(|view| view.fields.len()).sum::<usize>(),
            146
        );
        assert!(views
            .iter()
            .all(|view| view.name == STANDARD_INDEX_VIEW_NAME));

        let view_identifiers: std::collections::HashSet<Uuid> =
            views.iter().map(|view| view.universal_identifier).collect();
        assert_eq!(view_identifiers.len(), views.len());

        for view in &views {
            let field_identifiers: std::collections::HashSet<Uuid> = view
                .fields
                .iter()
                .map(|field| field.field_universal_identifier)
                .collect();
            assert_eq!(field_identifiers.len(), view.fields.len());
        }
    }

    #[test]
    fn standard_index_view_identifiers_are_deterministic_and_workspace_scoped() {
        let view = standard_index_view("person");
        assert_eq!(
            view.universal_identifier.to_string(),
            "0cda0ad4-74da-5ccd-975c-a0e4db43a05a"
        );

        let workspace_id =
            Uuid::parse_str("11111111-2222-4333-8444-555555555555").expect("workspace uuid");
        let application_id = Uuid::new_v4();
        let plan = plan_standard_index_view(&view, workspace_id, application_id, None);

        assert_eq!(
            plan.view_id.to_string(),
            "264fc48b-97c6-5af2-9f75-6ccc281e7700"
        );
        assert_eq!(
            plan.fields[0].universal_identifier.to_string(),
            "899d55b0-dd24-534e-af40-65d08b9073ce"
        );
        assert_eq!(
            plan,
            plan_standard_index_view(&view, workspace_id, application_id, None)
        );

        let other_workspace_id = Uuid::new_v4();
        let other_workspace_plan =
            plan_standard_index_view(&view, other_workspace_id, application_id, None);
        assert_eq!(
            other_workspace_plan.view_universal_identifier,
            view.universal_identifier
        );
        assert_ne!(other_workspace_plan.view_id, plan.view_id);
        assert_eq!(
            other_workspace_plan.fields[0].universal_identifier,
            plan.fields[0].universal_identifier
        );
        assert_ne!(
            seeded_metadata_id(
                other_workspace_id,
                "viewField",
                other_workspace_plan.fields[0].universal_identifier,
            ),
            seeded_metadata_id(
                workspace_id,
                "viewField",
                plan.fields[0].universal_identifier,
            )
        );
    }

    #[test]
    fn the_standard_index_view_seed_plan_is_idempotent() {
        let view = standard_index_view("person");
        let workspace_id = Uuid::new_v4();
        let application_id = Uuid::new_v4();
        let first = plan_standard_index_view(&view, workspace_id, application_id, None);
        let existing = ExistingIndexView {
            id: first.view_id,
            universal_identifier: first.view_universal_identifier,
            application_id: first.application_id,
            fields: first
                .fields
                .iter()
                .map(|planned| ExistingIndexViewField {
                    field_universal_identifier: planned.field.field_universal_identifier,
                    position: planned.field.position,
                    is_visible: planned.field.is_visible,
                    size: planned.field.size,
                    is_active: true,
                    is_deleted: false,
                })
                .collect(),
        };

        let second = plan_standard_index_view(&view, workspace_id, application_id, Some(&existing));

        assert!(!second.create_view);
        assert!(second.fields.is_empty());
        assert_eq!(second.view_id, first.view_id);
    }

    #[test]
    fn the_standard_index_view_seed_plan_preserves_custom_rows() {
        let view = standard_index_view("person");
        let name = view
            .fields
            .iter()
            .find(|field| field.name == "name")
            .expect("name field");
        let emails = view
            .fields
            .iter()
            .find(|field| field.name == "emails")
            .expect("emails field");
        let custom_view_id = Uuid::new_v4();
        let custom_view_universal_identifier = Uuid::new_v4();
        let custom_application_id = Uuid::new_v4();
        let custom_field_universal_identifier = Uuid::new_v4();
        let existing = ExistingIndexView {
            id: custom_view_id,
            universal_identifier: custom_view_universal_identifier,
            application_id: custom_application_id,
            fields: vec![
                ExistingIndexViewField {
                    field_universal_identifier: name.field_universal_identifier,
                    position: 40.0,
                    is_visible: false,
                    size: 321,
                    is_active: true,
                    is_deleted: false,
                },
                ExistingIndexViewField {
                    field_universal_identifier: custom_field_universal_identifier,
                    position: 1.0,
                    is_visible: true,
                    size: 999,
                    is_active: true,
                    is_deleted: false,
                },
            ],
        };
        let snapshot = existing.clone();

        let plan = plan_standard_index_view(&view, Uuid::new_v4(), Uuid::new_v4(), Some(&existing));

        assert!(!plan.create_view);
        assert_eq!(plan.view_id, custom_view_id);
        assert_eq!(
            plan.view_universal_identifier,
            custom_view_universal_identifier
        );
        assert_eq!(plan.application_id, custom_application_id);
        assert_eq!(existing, snapshot);
        assert!(!plan
            .fields
            .iter()
            .any(|planned| planned.field.field_universal_identifier
                == name.field_universal_identifier));
        assert!(!plan
            .fields
            .iter()
            .any(|planned| planned.field.field_universal_identifier
                == custom_field_universal_identifier));

        let planned_emails = plan
            .fields
            .iter()
            .find(|planned| {
                planned.field.field_universal_identifier == emails.field_universal_identifier
            })
            .expect("missing emails field");
        assert_eq!(planned_emails.field.position, 41.0);
        assert_eq!(
            planned_emails.universal_identifier,
            standard_index_view_field_universal_identifier(
                custom_view_universal_identifier,
                emails.field_universal_identifier,
            )
        );
    }

    #[test]
    fn the_standard_index_view_seed_plan_does_not_resurrect_deleted_fields() {
        let view = standard_index_view("person");
        let name = &view.fields[0];
        let existing = ExistingIndexView {
            id: Uuid::new_v4(),
            universal_identifier: Uuid::new_v4(),
            application_id: Uuid::new_v4(),
            fields: vec![ExistingIndexViewField {
                field_universal_identifier: name.field_universal_identifier,
                position: 0.0,
                is_visible: false,
                size: 150,
                is_active: false,
                is_deleted: true,
            }],
        };

        let plan = plan_standard_index_view(&view, Uuid::new_v4(), Uuid::new_v4(), Some(&existing));

        assert_eq!(plan.fields.len(), view.fields.len() - 1);
        assert!(!plan.fields.iter().any(|planned| {
            planned.field.field_universal_identifier == name.field_universal_identifier
        }));
    }

    #[test]
    fn standard_index_view_fields_match_reference_order_and_visibility() {
        let views = build_standard_index_views().expect("building standard INDEX views");

        for view in &views {
            assert!(view.fields.iter().all(|field| field.is_visible));
            assert!(view
                .fields
                .windows(2)
                .all(|pair| pair[0].position < pair[1].position));
        }

        let person = standard_index_view("person");
        assert_eq!(
            person
                .fields
                .iter()
                .map(|field| field.name)
                .collect::<Vec<_>>(),
            [
                "name",
                "emails",
                "createdBy",
                "company",
                "phones",
                "createdAt",
                "jobTitle",
                "linkedinLink",
            ]
        );
        assert_eq!(person.fields[0].size, 210);
        assert_eq!(person.fields[1].size, 150);
        assert_eq!(
            person.fields[1].aggregate_operation,
            Some("COUNT_UNIQUE_VALUES")
        );
        assert_eq!(
            person.fields[4].aggregate_operation,
            Some("PERCENTAGE_EMPTY")
        );
        assert_eq!(person.fields[5].aggregate_operation, Some("MIN"));

        let attachment = standard_index_view("attachment");
        assert_eq!(
            attachment
                .fields
                .iter()
                .map(|field| field.position)
                .collect::<Vec<_>>(),
            [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 9.0, 10.0]
        );

        let task = standard_index_view("task");
        assert_eq!(
            task.fields
                .iter()
                .map(|field| field.position)
                .collect::<Vec<_>>(),
            [0.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]
        );
    }

    fn standard_index_view(object_name: &str) -> StandardIndexView {
        build_standard_index_views()
            .expect("building standard INDEX views")
            .into_iter()
            .find(|view| {
                definitions::STANDARD_OBJECTS.iter().any(|object| {
                    object.name_singular == object_name
                        && parse_standard_uuid(object.universal_identifier).ok()
                            == Some(view.object_universal_identifier)
                })
            })
            .expect("standard INDEX view")
    }

    #[test]
    fn every_object_has_a_label_identifier_field() {
        for object in definitions::STANDARD_OBJECTS {
            assert!(
                object.label_identifier_field_universal_identifier.is_some(),
                "{} has no label identifier",
                object.name_singular
            );

            let identifier = object
                .label_identifier_field_universal_identifier
                .expect("label identifier");

            assert!(
                object
                    .fields
                    .iter()
                    .any(|field| field.universal_identifier == identifier),
                "{} label identifier does not resolve",
                object.name_singular
            );
        }
    }

    #[test]
    fn every_column_plan_matches_the_upstream_access_pair_layout() {
        let historical = [
            "agentChatThread",
            "agentMessage",
            "agentMessagePart",
            "agentTurn",
            "campaignDelivery",
            "messageSuppression",
        ];

        let mut historical_seen = 0usize;

        for object in definitions::STANDARD_OBJECTS {
            let plan = object.column_plan;

            assert_eq!(
                plan.first().copied(),
                Some("id"),
                "{} plan must start with id",
                object.name_singular
            );

            let access_at = plan.iter().position(|name| *name == "_accessGroupIds");
            let private_at = plan.iter().position(|name| *name == "_isPrivate");

            assert_eq!(
                access_at.map(|index| index + 1),
                private_at,
                "{} access pair must be adjacent",
                object.name_singular
            );

            let relation_columns: std::collections::HashSet<String> = object
                .fields
                .iter()
                .filter_map(relation_join_column)
                .collect();

            let non_relation: Vec<&str> = plan
                .iter()
                .copied()
                .filter(|name| !relation_columns.contains(*name))
                .collect();

            let tail = &non_relation[non_relation.len().saturating_sub(2)..];
            assert_eq!(
                tail,
                &["_accessGroupIds", "_isPrivate"],
                "{} access pair must close the CREATE TABLE portion",
                object.name_singular
            );

            let created_at = plan
                .iter()
                .position(|name| *name == "createdAt")
                .expect("createdAt in plan");

            if historical.contains(&object.name_singular) {
                historical_seen += 1;
                assert!(
                    created_at > 3,
                    "{} carries the historical base-column layout",
                    object.name_singular
                );
            } else {
                assert_eq!(
                    created_at, 1,
                    "{} uses the modern head layout",
                    object.name_singular
                );
            }
        }

        assert_eq!(historical_seen, historical.len());
    }

    fn relation_join_column(field: &definitions::StandardFieldDefinition) -> Option<String> {
        match field.field_type {
            "RELATION" => {
                let settings = parse_json(field.settings_json).ok().flatten()?;
                if settings.get("relationType").and_then(Value::as_str) != Some("MANY_TO_ONE") {
                    return None;
                }
                Some(join_column_name(&settings, field.name))
            }
            "MORPH_RELATION" => {
                if field.morph_id == Some(field.universal_identifier) {
                    return None;
                }
                let settings = parse_json(field.settings_json).ok().flatten();
                Some(match settings.as_ref() {
                    Some(value) => join_column_name(value, field.name),
                    None => format!("{}Id", field.name),
                })
            }
            _ => None,
        }
    }

    fn join_column_name(settings: &Value, field_name: &str) -> String {
        settings
            .get("joinColumnName")
            .and_then(Value::as_str)
            .map(String::from)
            .unwrap_or_else(|| format!("{}Id", field_name))
    }

    #[test]
    fn the_seed_migration_orders_search_fields_first_and_indexes_last() {
        let migration = build_standard_seed_migration().expect("building the seed migration");

        let search_vector_universal_identifiers: std::collections::HashSet<String> =
            definitions::STANDARD_OBJECTS
                .iter()
                .flat_map(|object| object.fields.iter())
                .filter(|field| is_ts_vector_field(field))
                .map(|field| field.universal_identifier.to_string())
                .collect();

        assert!(!search_vector_universal_identifiers.is_empty());

        let mut search_field_positions: Vec<usize> = Vec::new();
        let mut object_positions: Vec<usize> = Vec::new();
        let mut field_positions: Vec<usize> = Vec::new();
        let mut option_positions: Vec<usize> = Vec::new();
        let mut index_positions: Vec<usize> = Vec::new();
        let mut update_positions: Vec<usize> = Vec::new();

        for (position, action) in migration.actions.iter().enumerate() {
            match action {
                UniversalAction::Create(create) => match create.flat_entity.as_ref() {
                    Some(UniversalFlatEntity::SearchFieldMetadata(search_field)) => {
                        assert!(
                            search_vector_universal_identifiers.contains(
                                &search_field.ts_vector_field_metadata_universal_identifier
                            ),
                            "search field references an unknown ts vector field"
                        );
                        assert!(create.id.is_some(), "search field rows carry ids");
                        search_field_positions.push(position);
                    }
                    Some(UniversalFlatEntity::ObjectMetadata(object)) => {
                        assert!(create.id.is_some(), "object rows carry ids");

                        let definition = definitions::STANDARD_OBJECTS
                            .iter()
                            .find(|candidate| {
                                candidate.universal_identifier == object.universal_identifier
                            })
                            .expect("seeded object exists in the definitions");

                        let expected: std::collections::HashSet<&str> = definition
                            .fields
                            .iter()
                            .filter(|field| !is_relation_field(field))
                            .map(|field| field.universal_identifier)
                            .collect();

                        let embedded: std::collections::HashSet<&str> = create
                            .universal_flat_field_metadatas
                            .iter()
                            .map(|field| field.universal_identifier.as_str())
                            .collect();

                        assert_eq!(
                            embedded, expected,
                            "{} embeds the wrong field set",
                            definition.name_singular
                        );

                        for field in &create.universal_flat_field_metadatas {
                            assert!(
                                !matches!(
                                    field.field_type,
                                    FieldMetadataType::Relation | FieldMetadataType::MorphRelation
                                ),
                                "{} carries a relation field inline",
                                object.name_singular
                            );
                        }

                        object_positions.push(position);
                    }
                    Some(UniversalFlatEntity::FieldMetadata(field)) => {
                        assert!(
                            matches!(
                                field.field_type,
                                FieldMetadataType::Relation | FieldMetadataType::MorphRelation
                            ),
                            "non relation field {} arrived as a standalone action",
                            field.name
                        );
                        assert!(create.id.is_some(), "field rows carry ids");
                        field_positions.push(position);
                    }
                    Some(UniversalFlatEntity::FieldMetadataOption(_)) => {
                        option_positions.push(position);
                    }
                    Some(UniversalFlatEntity::IndexMetadata(_)) => {
                        index_positions.push(position);
                    }
                    _ => {}
                },
                UniversalAction::Update(update) => {
                    assert_ne!(update.rebuild_search_vector, Some(true));
                    update_positions.push(position);
                }
                _ => {}
            }
        }

        assert_eq!(
            search_field_positions.len(),
            definitions::STANDARD_SEARCH_FIELDS.len()
        );
        assert_eq!(object_positions.len(), definitions::STANDARD_OBJECTS.len());
        assert_eq!(
            option_positions.len(),
            definitions::STANDARD_FIELD_OPTIONS.len()
        );
        assert_eq!(index_positions.len(), definitions::STANDARD_INDEXES.len());
        assert!(update_positions.is_empty());

        let relation_field_count: usize = definitions::STANDARD_OBJECTS
            .iter()
            .flat_map(|object| object.fields.iter())
            .filter(|field| is_relation_field(field))
            .count();

        assert_eq!(field_positions.len(), relation_field_count);

        let last_search_field = *search_field_positions.last().expect("search fields");
        let first_object = *object_positions.first().expect("objects");
        let last_object = *object_positions.last().expect("objects");
        let first_relation = *field_positions.first().expect("relation fields");
        let last_relation = *field_positions.last().expect("relation fields");
        let first_option = *option_positions.first().expect("options");
        let first_index = *index_positions.first().expect("indexes");

        assert!(
            last_search_field < first_object,
            "search field rows must be inserted before object rows"
        );
        assert!(
            last_object < first_relation,
            "relation field actions must run after every object create"
        );
        assert!(
            last_relation < first_option,
            "option actions must run after relation fields exist"
        );
        assert!(
            first_option < first_index,
            "index actions must run after options exist"
        );
    }

    #[test]
    fn every_index_resolves_its_object_and_fields() {
        let object_identifiers: std::collections::HashSet<&str> = definitions::STANDARD_OBJECTS
            .iter()
            .map(|object| object.universal_identifier)
            .collect();

        let field_identifiers: std::collections::HashSet<&str> = definitions::STANDARD_OBJECTS
            .iter()
            .flat_map(|object| object.fields.iter())
            .map(|field| field.universal_identifier)
            .collect();

        for index in definitions::STANDARD_INDEXES {
            assert!(
                object_identifiers.contains(index.object_universal_identifier),
                "index {} has an unknown object",
                index.name
            );

            for column in index.columns {
                assert!(
                    field_identifiers.contains(column.field_universal_identifier),
                    "index {} has an unknown field",
                    index.name
                );
            }
        }
    }

    #[test]
    fn every_relation_target_resolves() {
        let object_identifiers: std::collections::HashSet<&str> = definitions::STANDARD_OBJECTS
            .iter()
            .map(|object| object.universal_identifier)
            .collect();

        let field_identifiers: std::collections::HashSet<&str> = definitions::STANDARD_OBJECTS
            .iter()
            .flat_map(|object| object.fields.iter())
            .map(|field| field.universal_identifier)
            .collect();

        for object in definitions::STANDARD_OBJECTS {
            for field in object.fields {
                if let Some(target) = field.relation_target_object_universal_identifier {
                    assert!(
                        object_identifiers.contains(target),
                        "{}.{} has an unknown relation target object",
                        object.name_singular,
                        field.name
                    );
                }

                if let Some(target) = field.relation_target_field_universal_identifier {
                    assert!(
                        field_identifiers.contains(target),
                        "{}.{} has an unknown relation target field",
                        object.name_singular,
                        field.name
                    );
                }
            }
        }
    }

    fn strip_family_hex(value: &str, family: &str) -> String {
        let mut out = String::with_capacity(value.len());
        let mut rest = value;

        while let Some(position) = rest.find(family) {
            out.push_str(&rest[..position + family.len()]);

            let tail = &rest[position + family.len()..];
            let hex_len = tail.chars().take_while(|ch| ch.is_ascii_hexdigit()).count();

            rest = &tail[hex_len..];
        }

        out.push_str(rest);
        out
    }

    fn normalize_schema_line(line: &str, schema: &str) -> String {
        let without_schema = line
            .replace(&format!("\"{schema}\""), "ws")
            .replace(&format!("{schema}."), "ws.")
            .replace(schema, "ws");

        let without_access_group = strip_family_hex(&without_schema, "IDX_ACCESS_GROUP_IDS_");

        strip_family_hex(&without_access_group, "IDX_PRIVATE_RECORD_")
    }

    type ColumnDumpRow = (
        String,
        String,
        i32,
        String,
        bool,
        String,
        String,
        Option<String>,
    );

    async fn dump_normalized_schema(url: &str, schema: &str) -> Vec<String> {
        let pool = sqlx::PgPool::connect(url)
            .await
            .expect("connecting for the schema dump");

        let columns: Vec<ColumnDumpRow> = sqlx::query_as(
            "SELECT c.relname::text, a.attname::text, a.attnum::int, \
                format_type(a.atttypid, a.atttypmod), a.attnotnull, a.attidentity::text, \
                a.attgenerated::text, pg_get_expr(d.adbin, d.adrelid) \
             FROM pg_attribute a \
             JOIN pg_class c ON c.oid = a.attrelid \
             JOIN pg_namespace n ON n.oid = c.relnamespace \
             LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum \
             WHERE n.nspname = $1 AND c.relkind = 'r' AND a.attnum > 0 \
               AND NOT a.attisdropped \
             ORDER BY c.relname, a.attnum",
        )
        .bind(schema)
        .fetch_all(&pool)
        .await
        .expect("dumping columns");

        let mut columns_by_table: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();

        for (table, name, attnum, type_name, not_null, identity, generated, default) in columns {
            let line = format!(
                "column {table}.{name} attnum={attnum} type={type_name} notnull={not_null} identity={identity} generated={generated} default={default:?}"
            );
            columns_by_table.entry(table).or_default().push(line);
        }

        let mut index_lines: Vec<String> = Vec::new();
        let mut constraint_lines: Vec<String> = Vec::new();
        let mut enum_lines: Vec<String> = Vec::new();

        let indexes: Vec<(String, String)> = sqlx::query_as(
            "SELECT indexname::text, indexdef FROM pg_indexes WHERE schemaname = $1",
        )
        .bind(schema)
        .fetch_all(&pool)
        .await
        .expect("dumping indexes");

        for (name, definition) in indexes {
            index_lines.push(format!("index {name} def={definition}"));
        }

        let constraints: Vec<(String, String, String, String)> = sqlx::query_as(
            "SELECT c.conname::text, c.contype::text, rel.relname::text, \
                pg_get_constraintdef(c.oid) \
             FROM pg_constraint c \
             JOIN pg_class rel ON rel.oid = c.conrelid \
             JOIN pg_namespace n ON n.oid = rel.relnamespace \
             WHERE n.nspname = $1",
        )
        .bind(schema)
        .fetch_all(&pool)
        .await
        .expect("dumping constraints");

        for (name, kind, table, definition) in constraints {
            constraint_lines.push(format!(
                "constraint {name} kind={kind} table={table} def={definition}"
            ));
        }

        let enums: Vec<(String, String)> = sqlx::query_as(
            "SELECT t.typname::text, \
                string_agg(e.enumlabel::text, ',' ORDER BY e.enumsortorder) \
             FROM pg_type t \
             JOIN pg_enum e ON e.enumtypid = t.oid \
             JOIN pg_namespace n ON n.oid = t.typnamespace \
             WHERE n.nspname = $1 \
             GROUP BY t.typname",
        )
        .bind(schema)
        .fetch_all(&pool)
        .await
        .expect("dumping enums");

        for (name, labels) in enums {
            enum_lines.push(format!("enum {name} values={labels}"));
        }

        let mut column_part: Vec<String> = Vec::new();

        for (_table, lines) in columns_by_table {
            column_part.extend(lines);
        }

        let mut tail_part: Vec<String> = Vec::new();
        tail_part.extend(index_lines);
        tail_part.extend(constraint_lines);
        tail_part.extend(enum_lines);

        let mut tail_lines: Vec<String> = tail_part
            .iter()
            .map(|line| normalize_schema_line(line, schema))
            .collect();
        tail_lines.sort();

        let mut normalized_columns: Vec<String> = column_part
            .iter()
            .map(|line| normalize_schema_line(line, schema))
            .collect();

        normalized_columns.extend(tail_lines);
        normalized_columns
    }

    fn group_column_lines(dump: &[String]) -> std::collections::BTreeMap<&str, Vec<&String>> {
        let mut grouped: std::collections::BTreeMap<&str, Vec<&String>> =
            std::collections::BTreeMap::new();

        for line in dump {
            if let Some(rest) = line.strip_prefix("column ") {
                let table = rest.split('.').next().unwrap_or(rest);
                grouped.entry(table).or_default().push(line);
            }
        }

        grouped
    }

    fn non_column_lines(dump: &[String]) -> Vec<&String> {
        dump.iter()
            .filter(|line| !line.starts_with("column "))
            .collect()
    }

    fn membership_key(line: &str) -> String {
        match line.strip_prefix("column ") {
            Some(rest) => {
                let without_attnum: Vec<&str> = rest
                    .split_whitespace()
                    .filter(|token| !token.starts_with("attnum="))
                    .collect();
                format!("column {}", without_attnum.join(" "))
            }
            None => line.to_string(),
        }
    }

    #[tokio::test]
    async fn the_seeded_workspace_schema_matches_the_reference() {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            return;
        };

        let Ok(reference_url) = std::env::var("NUDGE_REFERENCE_DATABASE_URL") else {
            return;
        };

        let _guard = TEST_LOCK.lock().await;

        let state = test_state(&url).await.expect("connecting the test state");

        let workspace_id = Uuid::new_v4();
        let schema_name = nudge_core::ids::workspace_schema_name(&workspace_id);
        let application_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();

        let mut fixture = state.core_pool.begin().await.expect("fixture tx");

        sqlx::query(
            "INSERT INTO core.\"workspace\" \
             (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
              \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
             VALUES ($1, 'Seed Parity', $2, 'PENDING_CREATION', $3, $4, true, $5)",
        )
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(format!(
            "parity-{}",
            &workspace_id.simple().to_string()[..8]
        ))
        .bind(application_id)
        .bind(&schema_name)
        .execute(&mut *fixture)
        .await
        .expect("inserting the parity workspace");

        sqlx::query(
            "INSERT INTO core.\"application\" \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $2, 'Seed Parity Application', 'LOCAL', 'INSTALLED', '', $3)",
        )
        .bind(application_id)
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .execute(&mut *fixture)
        .await
        .expect("inserting the custom application");

        sqlx::query(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Member', $3, $4)",
        )
        .bind(role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(&mut *fixture)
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
        .execute(&mut *fixture)
        .await
        .expect("inserting the standard admin role");

        sqlx::query(
            "UPDATE core.\"workspace\" SET \"activationStatus\" = 'CREATED', \
                \"defaultRoleId\" = $2 WHERE id = $1",
        )
        .bind(workspace_id)
        .bind(role_id)
        .execute(&mut *fixture)
        .await
        .expect("activating the parity workspace");

        fixture.commit().await.expect("committing the fixture");

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "CREATE SCHEMA \"{schema_name}\""
        )))
        .execute(&state.core_pool)
        .await
        .expect("creating the parity schema");

        let outcome = seed_standard_objects(&state, workspace_id)
            .await
            .expect("seeding the standard objects");

        assert!(outcome.seeded);

        let reference_pool = sqlx::PgPool::connect(&reference_url)
            .await
            .expect("connecting the reference database");

        let reference_schema: (String,) = sqlx::query_as(
            "SELECT schema_name FROM information_schema.schemata \
             WHERE schema_name LIKE 'workspace_%' LIMIT 1",
        )
        .fetch_one(&reference_pool)
        .await
        .expect("the reference database has a workspace schema");

        let mine = dump_normalized_schema(&url, &schema_name).await;
        let theirs = dump_normalized_schema(&reference_url, &reference_schema.0).await;

        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA \"{schema_name}\" CASCADE"
        )))
        .execute(&state.core_pool)
        .await
        .expect("dropping the parity schema");

        assert!(!mine.is_empty() && !theirs.is_empty());

        if mine != theirs {
            let my_columns = group_column_lines(&mine);
            let their_columns = group_column_lines(&theirs);

            let mut divergent_tables = 0usize;
            let mut divergences: Vec<String> = Vec::new();

            let table_names: std::collections::BTreeSet<&str> = my_columns
                .keys()
                .chain(their_columns.keys())
                .copied()
                .collect();

            for table in table_names {
                let my_lines = my_columns.get(table);
                let their_lines = their_columns.get(table);

                if my_lines == their_lines {
                    continue;
                }

                divergent_tables += 1;

                let my_vec = my_lines.cloned().unwrap_or_default();
                let their_vec = their_lines.cloned().unwrap_or_default();

                let position = my_vec
                    .iter()
                    .zip(their_vec.iter())
                    .position(|(a, b)| a != b)
                    .unwrap_or_else(|| my_vec.len().min(their_vec.len()));

                let mine_at = my_vec
                    .get(position)
                    .map(|line| line.as_str())
                    .unwrap_or("<none>");
                let theirs_at = their_vec
                    .get(position)
                    .map(|line| line.as_str())
                    .unwrap_or("<none>");

                divergences.push(format!(
                    "  {table} first divergence at position {position} ({} columns vs {}):\n    mine:   {mine_at}\n    theirs: {theirs_at}\n",
                    my_vec.len(),
                    their_vec.len()
                ));
            }

            let set_mine: std::collections::HashSet<&String> =
                non_column_lines(&mine).into_iter().collect();
            let set_theirs: std::collections::HashSet<&String> =
                non_column_lines(&theirs).into_iter().collect();

            let mut extra: Vec<&&String> = set_mine.difference(&set_theirs).collect();
            let mut missing: Vec<&&String> = set_theirs.difference(&set_mine).collect();
            extra.sort();
            missing.sort();

            let membership_mine: std::collections::HashSet<String> =
                mine.iter().map(|line| membership_key(line)).collect();
            let membership_theirs: std::collections::HashSet<String> =
                theirs.iter().map(|line| membership_key(line)).collect();

            let mut extra_members: Vec<&String> =
                membership_mine.difference(&membership_theirs).collect();
            let mut missing_members: Vec<&String> =
                membership_theirs.difference(&membership_mine).collect();
            extra_members.sort();
            missing_members.sort();

            let mut report = format!(
                "workspace schema parity: ordered column vectors differ for {divergent_tables} tables\n"
            );
            report.push_str(&format!(
                "membership set diff (attnum ignored): {} extra, {} missing\n",
                extra_members.len(),
                missing_members.len()
            ));

            for line in extra_members.iter().take(30) {
                report.push_str(&format!("  + {line}\n"));
            }
            for line in missing_members.iter().take(30) {
                report.push_str(&format!("  - {line}\n"));
            }

            for divergence in &divergences {
                report.push_str(divergence);
            }

            if !extra.is_empty() || !missing.is_empty() {
                report.push_str(&format!(
                    "non-column sections: {} extra, {} missing\n",
                    extra.len(),
                    missing.len()
                ));
                for line in extra.iter().take(30) {
                    report.push_str(&format!("  + {line}\n"));
                }
                for line in missing.iter().take(30) {
                    report.push_str(&format!("  - {line}\n"));
                }
            }

            panic!("{report}");
        }
    }
}
