use std::collections::HashMap;
use std::collections::HashSet;

use serde_json::Map;
use serde_json::Value;
use uuid::Uuid;

use super::compile::compile_named_parameters;
use super::repository::quote_identifier;
use super::runner::base::execute_json_rows;
use super::runner::base::ObjectModel;
use super::runner::RunnerError;
use super::runner::RunnerSchema;
use crate::metadata::flat::FieldMetadataType;

pub const FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED: &str =
    "FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED";

pub const OBJECTS_WITH_CHANNEL_VISIBILITY_CONSTRAINTS: [&str; 10] = [
    "blocklist",
    "message",
    "messageThread",
    "messageParticipant",
    "messageChannelMessageAssociation",
    "messageChannelMessageAssociationMessageFolder",
    "messageThreadSubscriber",
    "calendarEvent",
    "calendarChannelEventAssociation",
    "calendarEventParticipant",
];

pub fn is_channel_restricted_field(object_name: &str, field_name: &str) -> bool {
    match object_name {
        MESSAGE_OBJECT => RESTRICTED_MESSAGE_FIELDS.contains(&field_name),
        ATTACHMENT_OBJECT => RESTRICTED_ATTACHMENT_FIELDS.contains(&field_name),
        CALENDAR_EVENT_OBJECT => {
            RESTRICTED_CALENDAR_EVENT_FIELDS.contains(&field_name)
                || RESTRICTED_CALENDAR_EVENT_RELATIONS.contains(&field_name)
        }
        _ => false,
    }
}

const MESSAGE_OBJECT: &str = "message";
const ATTACHMENT_OBJECT: &str = "attachment";
const CALENDAR_EVENT_OBJECT: &str = "calendarEvent";
const MESSAGE_CHANNEL_ASSOCIATION_OBJECT: &str = "messageChannelMessageAssociation";
const CALENDAR_CHANNEL_ASSOCIATION_OBJECT: &str = "calendarChannelEventAssociation";

const MESSAGE_CHANNEL_TABLE: &str = "messageChannel";
const CALENDAR_CHANNEL_TABLE: &str = "calendarChannel";
const CONNECTED_ACCOUNT_TABLE: &str = "connectedAccount";

const RESTRICTED_MESSAGE_FIELDS: [&str; 3] = ["subject", "text", "attachments"];
const RESTRICTED_ATTACHMENT_FIELDS: [&str; 3] = ["name", "fullPath", "file"];
const RESTRICTED_CALENDAR_EVENT_FIELDS: [&str; 2] = ["title", "description"];
const RESTRICTED_CALENDAR_EVENT_RELATIONS: [&str; 1] = ["callRecordings"];

const ATTACHMENT_TARGET_FIELD: &str = "targetMessage";
const SHARE_EVERYTHING_VISIBILITY: &str = "SHARE_EVERYTHING";
const SUBJECT_VISIBILITY: &str = "SUBJECT";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageChannelVisibility {
    Metadata,
    Subject,
    ShareEverything,
}

impl MessageChannelVisibility {
    pub fn parse(raw: &str) -> Self {
        match raw {
            SHARE_EVERYTHING_VISIBILITY => MessageChannelVisibility::ShareEverything,
            SUBJECT_VISIBILITY => MessageChannelVisibility::Subject,
            _ => MessageChannelVisibility::Metadata,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarChannelVisibility {
    Metadata,
    ShareEverything,
}

impl CalendarChannelVisibility {
    pub fn parse(raw: &str) -> Self {
        if raw == SHARE_EVERYTHING_VISIBILITY {
            CalendarChannelVisibility::ShareEverything
        } else {
            CalendarChannelVisibility::Metadata
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelViewer {
    User { user_workspace_id: Uuid },
    Application { application_id: Uuid },
    NoOwnership,
}

impl ChannelViewer {
    pub fn from_credentials(user_workspace_id: Option<Uuid>, application_id: Option<Uuid>) -> Self {
        if let Some(user_workspace_id) = user_workspace_id {
            return ChannelViewer::User { user_workspace_id };
        }

        if let Some(application_id) = application_id {
            return ChannelViewer::Application { application_id };
        }

        ChannelViewer::NoOwnership
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChannelOwner {
    pub user_workspace_id: Option<Uuid>,
    pub application_id: Option<Uuid>,
}

impl ChannelOwner {
    pub fn owns_messages(&self, viewer: ChannelViewer) -> bool {
        match viewer {
            ChannelViewer::User { user_workspace_id } => {
                self.user_workspace_id == Some(user_workspace_id)
            }
            ChannelViewer::Application { application_id } => {
                self.application_id == Some(application_id)
            }
            ChannelViewer::NoOwnership => false,
        }
    }

    pub fn owns_calendar_events(&self, viewer: ChannelViewer) -> bool {
        match viewer {
            ChannelViewer::User { user_workspace_id } => {
                self.user_workspace_id == Some(user_workspace_id)
            }
            ChannelViewer::Application { .. } | ChannelViewer::NoOwnership => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRow {
    pub id: Uuid,
    pub visibility: String,
    pub owner: ChannelOwner,
}

impl ChannelRow {
    pub fn message_visibility(&self) -> MessageChannelVisibility {
        MessageChannelVisibility::parse(&self.visibility)
    }

    pub fn calendar_visibility(&self) -> CalendarChannelVisibility {
        CalendarChannelVisibility::parse(&self.visibility)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MessageVisibility {
    pub fully_visible: HashSet<Uuid>,
    pub subject_visible: HashSet<Uuid>,
}

pub fn resolve_message_visibility(
    associations: &[(Uuid, Uuid)],
    channels: &[ChannelRow],
    viewer: ChannelViewer,
) -> MessageVisibility {
    let channel_by_id = channels
        .iter()
        .map(|channel| (channel.id, channel))
        .collect::<HashMap<_, _>>();
    let mut visibility = MessageVisibility::default();

    for (message_id, channel_id) in associations {
        let Some(channel) = channel_by_id.get(channel_id) else {
            continue;
        };

        if channel.message_visibility() == MessageChannelVisibility::ShareEverything
            || channel.owner.owns_messages(viewer)
        {
            visibility.fully_visible.insert(*message_id);
            visibility.subject_visible.remove(message_id);
        } else if channel.message_visibility() == MessageChannelVisibility::Subject
            && !visibility.fully_visible.contains(message_id)
        {
            visibility.subject_visible.insert(*message_id);
        }
    }

    visibility
}

pub fn resolve_visible_calendar_event_ids(
    associations: &[(Uuid, Uuid)],
    channels: &[ChannelRow],
    viewer: ChannelViewer,
) -> HashSet<Uuid> {
    let visible_channel_ids = channels
        .iter()
        .filter(|channel| {
            channel.calendar_visibility() == CalendarChannelVisibility::ShareEverything
                || channel.owner.owns_calendar_events(viewer)
        })
        .map(|channel| channel.id)
        .collect::<HashSet<_>>();

    associations
        .iter()
        .filter(|(_, channel_id)| visible_channel_ids.contains(channel_id))
        .map(|(event_id, _)| *event_id)
        .collect()
}

pub fn restricted_attachment_ids(
    targets: &[(Uuid, Option<Uuid>)],
    fully_visible_message_ids: &HashSet<Uuid>,
) -> HashSet<Uuid> {
    targets
        .iter()
        .filter(|(_, target_message_id)| {
            target_message_id
                .as_ref()
                .is_some_and(|target| !fully_visible_message_ids.contains(target))
        })
        .map(|(attachment_id, _)| *attachment_id)
        .collect()
}

#[derive(Debug, Clone)]
struct AttachmentTarget {
    projected: Option<Uuid>,
    unprojected: bool,
}

#[derive(Debug, Default)]
struct VisibilityScan {
    message_ids: HashSet<Uuid>,
    calendar_event_ids: HashSet<Uuid>,
    attachment_targets: Vec<(Uuid, AttachmentTarget)>,
}

impl VisibilityScan {
    fn is_empty(&self) -> bool {
        self.message_ids.is_empty()
            && self.calendar_event_ids.is_empty()
            && self.attachment_targets.is_empty()
    }
}

#[derive(Debug, Default)]
struct VisibilityDecisions {
    message_visibility: MessageVisibility,
    restricted_attachments: HashSet<Uuid>,
    restricted_calendar_events: HashSet<Uuid>,
}

fn quoted_identifier(identifier: &str) -> Result<String, RunnerError> {
    quote_identifier(identifier).map_err(RunnerError::from_repository)
}

fn record_id(record: &Value) -> Option<Uuid> {
    Uuid::parse_str(record.get("id")?.as_str()?).ok()
}

fn holds_any_field(record: &Value, field_names: &[&str]) -> bool {
    record
        .as_object()
        .is_some_and(|entries| field_names.iter().any(|name| entries.contains_key(*name)))
}

fn relation_targets(model: &ObjectModel, schema: &RunnerSchema) -> Vec<(String, String)> {
    let mut children = model
        .shape
        .relation_shape_by_field_name
        .iter()
        .filter_map(|(field_name, relation)| {
            let target_id = relation.target_object_metadata_id?;
            let target = schema.object_by_id(&target_id).ok()?;

            Some((field_name.clone(), target.object.name_singular.clone()))
        })
        .collect::<Vec<_>>();
    children.sort_by(|left, right| left.0.cmp(&right.0));

    children
}

fn visit_nested_records<F>(
    record: &mut Value,
    object_name: &str,
    schema: &RunnerSchema,
    visit: &mut F,
) where
    F: FnMut(&mut Value, &str),
{
    let Ok(model) = schema.object(object_name) else {
        return;
    };
    let children = relation_targets(model, schema);

    for (field_name, child_name) in children {
        let Some(child) = record.get_mut(field_name.as_str()) else {
            continue;
        };

        match child {
            Value::Object(_) => {
                visit(child, &child_name);
                visit_nested_records(child, &child_name, schema, visit);
            }
            Value::Array(items) => {
                for item in items.iter_mut() {
                    if !item.is_object() {
                        continue;
                    }
                    visit(item, &child_name);
                    visit_nested_records(item, &child_name, schema, visit);
                }
            }
            _ => {}
        }
    }
}

fn attachment_target_in_record(record: &Value) -> AttachmentTarget {
    for key in [
        format!("{ATTACHMENT_TARGET_FIELD}Id"),
        String::from(ATTACHMENT_TARGET_FIELD),
    ] {
        let Some(value) = record.get(key.as_str()) else {
            continue;
        };

        return match value {
            Value::Null => AttachmentTarget {
                projected: None,
                unprojected: false,
            },
            Value::Object(object) => AttachmentTarget {
                projected: object
                    .get("id")
                    .and_then(Value::as_str)
                    .and_then(|value| Uuid::parse_str(value).ok()),
                unprojected: false,
            },
            other => AttachmentTarget {
                projected: other
                    .as_str()
                    .filter(|value| !value.is_empty())
                    .and_then(|value| Uuid::parse_str(value).ok()),
                unprojected: false,
            },
        };
    }

    AttachmentTarget {
        projected: None,
        unprojected: true,
    }
}

fn scan_record(record: &Value, object_name: &str, scan: &mut VisibilityScan) {
    match object_name {
        MESSAGE_OBJECT => match record_id(record) {
            Some(id) if holds_any_field(record, &RESTRICTED_MESSAGE_FIELDS) => {
                scan.message_ids.insert(id);
            }
            _ => {}
        },
        ATTACHMENT_OBJECT => {
            if !holds_any_field(record, &RESTRICTED_ATTACHMENT_FIELDS) {
                return;
            }
            let Some(id) = record_id(record) else {
                return;
            };

            if !scan.attachment_targets.iter().any(|(seen, _)| *seen == id) {
                scan.attachment_targets
                    .push((id, attachment_target_in_record(record)));
            }
        }
        CALENDAR_EVENT_OBJECT => match record_id(record) {
            Some(id)
                if holds_any_field(record, &RESTRICTED_CALENDAR_EVENT_FIELDS)
                    || holds_any_field(record, &RESTRICTED_CALENDAR_EVENT_RELATIONS) =>
            {
                scan.calendar_event_ids.insert(id);
            }
            _ => {}
        },
        _ => {}
    }
}

fn restricted_sentinel() -> Value {
    Value::String(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED.to_string())
}

fn redact_message(record: &mut Value, visibility: &MessageVisibility) {
    if !holds_any_field(record, &RESTRICTED_MESSAGE_FIELDS) {
        return;
    }
    let id = record_id(record);

    if id.is_some_and(|id| visibility.fully_visible.contains(&id)) {
        return;
    }
    let subject_visible = id.is_some_and(|id| visibility.subject_visible.contains(&id));
    let Some(entries) = record.as_object_mut() else {
        return;
    };
    let sentinel = restricted_sentinel();

    if entries.contains_key("text") {
        entries.insert(String::from("text"), sentinel.clone());
    }

    if entries.contains_key("attachments") {
        entries.insert(String::from("attachments"), Value::Array(Vec::new()));
    }

    if !subject_visible && entries.contains_key("subject") {
        entries.insert(String::from("subject"), sentinel);
    }
}

fn redact_attachment(record: &mut Value, restricted_ids: &HashSet<Uuid>) {
    if !holds_any_field(record, &RESTRICTED_ATTACHMENT_FIELDS) {
        return;
    }

    if !record_id(record).is_some_and(|id| restricted_ids.contains(&id)) {
        return;
    }
    let Some(entries) = record.as_object_mut() else {
        return;
    };
    let sentinel = restricted_sentinel();

    for field_name in ["name", "fullPath"] {
        if entries.contains_key(field_name) {
            entries.insert(field_name.to_string(), sentinel.clone());
        }
    }

    if entries.contains_key("file") {
        entries.insert(String::from("file"), Value::Array(Vec::new()));
    }
}

fn redact_calendar_event(record: &mut Value, restricted_ids: &HashSet<Uuid>) {
    if !holds_any_field(record, &RESTRICTED_CALENDAR_EVENT_FIELDS)
        && !holds_any_field(record, &RESTRICTED_CALENDAR_EVENT_RELATIONS)
    {
        return;
    }

    if !record_id(record).is_some_and(|id| restricted_ids.contains(&id)) {
        return;
    }
    let Some(entries) = record.as_object_mut() else {
        return;
    };
    let sentinel = restricted_sentinel();

    for field_name in RESTRICTED_CALENDAR_EVENT_FIELDS {
        if entries.contains_key(field_name) {
            entries.insert(field_name.to_string(), sentinel.clone());
        }
    }

    for field_name in RESTRICTED_CALENDAR_EVENT_RELATIONS {
        if entries.contains_key(field_name) {
            entries.insert(field_name.to_string(), Value::Null);
        }
    }
}

fn redact_record(record: &mut Value, object_name: &str, decisions: &VisibilityDecisions) {
    match object_name {
        MESSAGE_OBJECT => redact_message(record, &decisions.message_visibility),
        ATTACHMENT_OBJECT => redact_attachment(record, &decisions.restricted_attachments),
        CALENDAR_EVENT_OBJECT => {
            redact_calendar_event(record, &decisions.restricted_calendar_events)
        }
        _ => {}
    }
}

fn uuid_cell(row: &Map<String, Value>, key: &str) -> Option<Uuid> {
    Uuid::parse_str(row.get(key)?.as_str()?).ok()
}

fn string_cell(row: &Map<String, Value>, key: &str) -> Option<String> {
    row.get(key)
        .and_then(Value::as_str)
        .map(|value| value.to_string())
}

fn put_ids_parameter(parameters: &mut Map<String, Value>, name: &str, ids: &[Uuid]) {
    parameters.insert(
        name.to_string(),
        Value::Array(ids.iter().map(|id| Value::String(id.to_string())).collect()),
    );
}

fn unique_sorted(ids: impl IntoIterator<Item = Uuid>) -> Vec<Uuid> {
    let mut ids = ids.into_iter().collect::<Vec<_>>();
    ids.sort();
    ids.dedup();

    ids
}

async fn select_rows(
    pool: &sqlx::PgPool,
    sql: &str,
    parameters: &Map<String, Value>,
) -> Result<Vec<Map<String, Value>>, RunnerError> {
    let compiled = compile_named_parameters(sql, parameters)
        .map_err(|error| RunnerError::new(error.code(), error.message()))?;

    execute_json_rows(pool, &compiled.text, &compiled.values).await
}

fn qualified_table(schema: &RunnerSchema, object_name: &str) -> Option<String> {
    let model = schema.object(object_name).ok()?;
    let schema_name = quoted_identifier(&model.shape.schema_name).ok()?;
    let table_name = quoted_identifier(&model.shape.table_name).ok()?;

    Some(format!("{schema_name}.{table_name}"))
}

fn column_for_field(model: &ObjectModel, field_name: &str) -> String {
    model
        .shape
        .columns
        .iter()
        .find(|column| column.field_name == field_name || column.column_name == field_name)
        .map(|column| column.column_name.clone())
        .or_else(|| {
            model
                .shape
                .relation(field_name)
                .and_then(|relation| relation.join_column_name.clone())
        })
        .unwrap_or_else(|| format!("{field_name}Id"))
}

fn join_column_for_field(
    schema: &RunnerSchema,
    object_name: &str,
    field_name: &str,
) -> Option<String> {
    let model = schema.object(object_name).ok()?;

    model
        .shape
        .column(field_name)
        .map(|column| column.column_name.clone())
        .or_else(|| {
            model
                .shape
                .relation(field_name)
                .and_then(|relation| relation.join_column_name.clone())
        })
}

fn visible_channel_association_exists_sql(
    schema: &RunnerSchema,
    association_object: &str,
    association_record_field: &str,
    association_channel_field: &str,
    channel_table_name: &str,
    record_id_expression: &str,
    allow_subject: bool,
) -> Result<Option<String>, RunnerError> {
    let allow_application_owner = channel_table_name == MESSAGE_CHANNEL_TABLE;
    let Some(association_table) = qualified_table(schema, association_object) else {
        return Ok(None);
    };
    let Some(record_column) =
        join_column_for_field(schema, association_object, association_record_field)
    else {
        return Ok(None);
    };
    let Some(channel_column) =
        join_column_for_field(schema, association_object, association_channel_field)
    else {
        return Ok(None);
    };
    let association_alias = quoted_identifier("channelVisibilityAssociation")?;
    let channel_alias = quoted_identifier("channelVisibilityChannel")?;
    let account_alias = quoted_identifier("channelVisibilityConnectedAccount")?;
    let channel_table_name = quoted_identifier(channel_table_name)?;
    let connected_account_table = quoted_identifier(CONNECTED_ACCOUNT_TABLE)?;
    let visibility = if allow_subject {
        format!(
            "{channel_alias}.{} IN ('SUBJECT', 'SHARE_EVERYTHING')",
            quoted_identifier("visibility")?
        )
    } else {
        format!(
            "{channel_alias}.{} = 'SHARE_EVERYTHING'",
            quoted_identifier("visibility")?
        )
    };
    let mut owner_conditions = Vec::new();
    if !schema.is_application_auth() && schema.user_workspace_id().is_some() {
        owner_conditions.push(format!(
            "{account_alias}.{} = :channelVisibilityUserWorkspaceId::uuid",
            quoted_identifier("userWorkspaceId")?
        ));
    }
    if allow_application_owner && schema.is_application_auth() && schema.application_id().is_some()
    {
        owner_conditions.push(format!(
            "{account_alias}.{} = :channelVisibilityApplicationId::uuid",
            quoted_identifier("applicationId")?
        ));
    }
    let owner_visibility = if owner_conditions.is_empty() {
        String::new()
    } else {
        format!(" OR ({})", owner_conditions.join(" OR "))
    };
    let model = schema.object(association_object)?;
    let deleted_filter = if model.shape.has_deleted_at_column {
        format!(
            " AND {association_alias}.{} IS NULL",
            quoted_identifier("deletedAt")?
        )
    } else {
        String::new()
    };

    Ok(Some(format!(
        "EXISTS (SELECT 1 FROM {association_table} AS {association_alias} \
         JOIN core.{channel_table_name} AS {channel_alias} ON {channel_alias}.{} = {association_alias}.{} \
         LEFT JOIN core.{connected_account_table} AS {account_alias} ON {account_alias}.{} = {channel_alias}.{} \
         WHERE {association_alias}.{} = {record_id_expression}{deleted_filter} \
         AND {channel_alias}.{} = :channelVisibilityWorkspaceId::uuid \
         AND ({visibility}{owner_visibility}))",
        quoted_identifier("id")?,
        quoted_identifier(&channel_column)?,
        quoted_identifier("id")?,
        quoted_identifier("connectedAccountId")?,
        quoted_identifier(&record_column)?,
        quoted_identifier("workspaceId")?,
    )))
}

fn channel_visibility_restriction_sql(
    schema: &RunnerSchema,
    object_name: &str,
    alias: &str,
    field_name: &str,
) -> Result<String, RunnerError> {
    let record_id = format!("{}.{}", quoted_identifier(alias)?, quoted_identifier("id")?);

    let (
        association_object,
        association_record_field,
        association_channel_field,
        channel_table,
        target_id,
        allow_subject,
    ) = match (object_name, field_name) {
        (MESSAGE_OBJECT, "subject") => (
            MESSAGE_CHANNEL_ASSOCIATION_OBJECT,
            "message",
            "messageChannelId",
            MESSAGE_CHANNEL_TABLE,
            record_id,
            true,
        ),
        (MESSAGE_OBJECT, "text" | "attachments") => (
            MESSAGE_CHANNEL_ASSOCIATION_OBJECT,
            "message",
            "messageChannelId",
            MESSAGE_CHANNEL_TABLE,
            record_id,
            false,
        ),
        (ATTACHMENT_OBJECT, "name" | "fullPath" | "file") => {
            let Some(target_column) =
                join_column_for_field(schema, ATTACHMENT_OBJECT, ATTACHMENT_TARGET_FIELD)
            else {
                return Ok(String::from("TRUE"));
            };
            let target_message_id = format!(
                "{}.{}",
                quoted_identifier(alias)?,
                quoted_identifier(&target_column)?
            );
            (
                MESSAGE_CHANNEL_ASSOCIATION_OBJECT,
                "message",
                "messageChannelId",
                MESSAGE_CHANNEL_TABLE,
                target_message_id,
                false,
            )
        }
        (CALENDAR_EVENT_OBJECT, "title" | "description") => (
            CALENDAR_CHANNEL_ASSOCIATION_OBJECT,
            "calendarEvent",
            "calendarChannelId",
            CALENDAR_CHANNEL_TABLE,
            record_id,
            false,
        ),
        (CALENDAR_EVENT_OBJECT, "callRecordings") => (
            CALENDAR_CHANNEL_ASSOCIATION_OBJECT,
            "calendarEvent",
            "calendarChannelId",
            CALENDAR_CHANNEL_TABLE,
            record_id,
            false,
        ),
        _ => return Ok(String::from("TRUE")),
    };
    let visible_association = visible_channel_association_exists_sql(
        schema,
        association_object,
        association_record_field,
        association_channel_field,
        channel_table,
        &target_id,
        allow_subject,
    )?;

    let Some(visible_association) = visible_association else {
        return Ok(String::from("TRUE"));
    };

    Ok(format!(
        "({target_id} IS NOT NULL AND NOT ({visible_association}))"
    ))
}

pub fn mask_channel_restricted_sql_expression(
    schema: &RunnerSchema,
    object_name: &str,
    alias: &str,
    field_name: &str,
    expression: &str,
    parameters: &mut Map<String, Value>,
) -> Result<String, RunnerError> {
    if !is_channel_restricted_field(object_name, field_name) {
        return Ok(expression.to_string());
    }
    let model = schema.object(object_name)?;
    let field_type = model
        .fields_by_name
        .get(field_name)
        .map(|field| field.field_type)
        .unwrap_or(FieldMetadataType::Text);
    let restriction = channel_visibility_restriction_sql(schema, object_name, alias, field_name)?;

    parameters.insert(
        String::from("channelVisibilityWorkspaceId"),
        Value::String(model.object.workspace_id.to_string()),
    );
    if let Some(user_workspace_id) = schema.user_workspace_id() {
        parameters.insert(
            String::from("channelVisibilityUserWorkspaceId"),
            Value::String(user_workspace_id.to_string()),
        );
    }
    if let Some(application_id) = schema.application_id() {
        parameters.insert(
            String::from("channelVisibilityApplicationId"),
            Value::String(application_id.to_string()),
        );
    }
    parameters.insert(
        String::from("channelVisibilityRestrictedValue"),
        restricted_sentinel(),
    );

    let restricted_value = if field_type == FieldMetadataType::Text {
        ":channelVisibilityRestrictedValue::text"
    } else {
        "NULL"
    };

    Ok(format!(
        "CASE WHEN {restriction} THEN {restricted_value} ELSE ({expression}) END"
    ))
}

async fn fetch_associations(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name: &str,
    record_field: &str,
    channel_field: &str,
    record_ids: &[Uuid],
) -> Result<Vec<(Uuid, Uuid)>, RunnerError> {
    if record_ids.is_empty() {
        return Ok(Vec::new());
    }
    let Ok(model) = schema.object(object_name) else {
        return Ok(Vec::new());
    };
    let Some(table) = qualified_table(schema, object_name) else {
        return Ok(Vec::new());
    };
    let record_column = quoted_identifier(&column_for_field(model, record_field))?;
    let channel_column = quoted_identifier(&column_for_field(model, channel_field))?;
    let deleted_filter = if model.shape.has_deleted_at_column {
        format!(" AND a.{} IS NULL", quoted_identifier("deletedAt")?)
    } else {
        String::new()
    };
    let sql = format!(
        "SELECT a.{record_column} AS \"recordId\", a.{channel_column} AS \"channelId\" \
         FROM {table} AS a WHERE a.{record_column} = ANY(ARRAY[:...recordIds]::uuid[]){deleted_filter}"
    );
    let mut parameters = Map::new();
    put_ids_parameter(&mut parameters, "recordIds", record_ids);
    let rows = select_rows(pool, &sql, &parameters).await?;

    Ok(rows
        .iter()
        .filter_map(|row| Some((uuid_cell(row, "recordId")?, uuid_cell(row, "channelId")?)))
        .collect())
}

async fn fetch_channels(
    pool: &sqlx::PgPool,
    table: &str,
    workspace_id: Uuid,
    channel_ids: &[Uuid],
) -> Result<Vec<ChannelRow>, RunnerError> {
    if channel_ids.is_empty() {
        return Ok(Vec::new());
    }
    let channel_table = quoted_identifier(table)?;
    let account_table = quoted_identifier(CONNECTED_ACCOUNT_TABLE)?;
    let sql = format!(
        "SELECT ch.id AS \"channelId\", ch.visibility::text AS \"visibility\", \
         ca.\"userWorkspaceId\" AS \"userWorkspaceId\", ca.\"applicationId\" AS \"applicationId\" \
         FROM core.{channel_table} AS ch \
         LEFT JOIN core.{account_table} AS ca ON ca.id = ch.\"connectedAccountId\" \
         WHERE ch.\"workspaceId\" = :workspaceId::uuid AND ch.id = ANY(ARRAY[:...channelIds]::uuid[])"
    );
    let mut parameters = Map::new();
    parameters.insert(
        String::from("workspaceId"),
        Value::String(workspace_id.to_string()),
    );
    put_ids_parameter(&mut parameters, "channelIds", channel_ids);
    let rows = select_rows(pool, &sql, &parameters).await?;

    Ok(rows
        .iter()
        .filter_map(|row| {
            Some(ChannelRow {
                id: uuid_cell(row, "channelId")?,
                visibility: string_cell(row, "visibility").unwrap_or_default(),
                owner: ChannelOwner {
                    user_workspace_id: uuid_cell(row, "userWorkspaceId"),
                    application_id: uuid_cell(row, "applicationId"),
                },
            })
        })
        .collect())
}

async fn fetch_message_visibility(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    workspace_id: Uuid,
    message_ids: &[Uuid],
    viewer: ChannelViewer,
) -> Result<MessageVisibility, RunnerError> {
    let message_ids = unique_sorted(message_ids.iter().copied());

    if message_ids.is_empty() {
        return Ok(MessageVisibility::default());
    }
    let associations = fetch_associations(
        pool,
        schema,
        MESSAGE_CHANNEL_ASSOCIATION_OBJECT,
        "message",
        "messageChannel",
        &message_ids,
    )
    .await?;
    let channel_ids = unique_sorted(associations.iter().map(|(_, channel_id)| *channel_id));
    let channels = fetch_channels(pool, MESSAGE_CHANNEL_TABLE, workspace_id, &channel_ids).await?;

    Ok(resolve_message_visibility(&associations, &channels, viewer))
}

async fn fetch_visible_calendar_event_ids(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    workspace_id: Uuid,
    event_ids: &[Uuid],
    viewer: ChannelViewer,
) -> Result<HashSet<Uuid>, RunnerError> {
    let event_ids = unique_sorted(event_ids.iter().copied());

    if event_ids.is_empty() {
        return Ok(HashSet::new());
    }
    let associations = fetch_associations(
        pool,
        schema,
        CALENDAR_CHANNEL_ASSOCIATION_OBJECT,
        "calendarEvent",
        "calendarChannel",
        &event_ids,
    )
    .await?;
    let channel_ids = unique_sorted(associations.iter().map(|(_, channel_id)| *channel_id));
    let channels = fetch_channels(pool, CALENDAR_CHANNEL_TABLE, workspace_id, &channel_ids).await?;

    Ok(resolve_visible_calendar_event_ids(
        &associations,
        &channels,
        viewer,
    ))
}

async fn fetch_attachment_targets(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    attachment_ids: &[Uuid],
) -> Result<HashMap<Uuid, Uuid>, RunnerError> {
    if attachment_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let Some(table) = qualified_table(schema, ATTACHMENT_OBJECT) else {
        return Ok(HashMap::new());
    };
    let Some(target_column) = schema
        .object(ATTACHMENT_OBJECT)
        .ok()
        .and_then(|model| model.shape.relation(ATTACHMENT_TARGET_FIELD))
        .and_then(|relation| {
            relation
                .join_column_name
                .clone()
                .or_else(|| format!("{ATTACHMENT_TARGET_FIELD}Id").into())
        })
    else {
        return Ok(HashMap::new());
    };
    let target_column = quoted_identifier(&target_column)?;
    let sql = format!(
        "SELECT a.id AS \"attachmentId\", a.{target_column} AS \"targetMessageId\" \
         FROM {table} AS a WHERE a.id = ANY(ARRAY[:...attachmentIds]::uuid[]) \
         AND a.{target_column} IS NOT NULL"
    );
    let mut parameters = Map::new();
    put_ids_parameter(&mut parameters, "attachmentIds", attachment_ids);
    let rows = select_rows(pool, &sql, &parameters).await?;

    Ok(rows
        .iter()
        .filter_map(|row| {
            Some((
                uuid_cell(row, "attachmentId")?,
                uuid_cell(row, "targetMessageId")?,
            ))
        })
        .collect())
}

fn attachment_target_metadata_exists(schema: &RunnerSchema) -> bool {
    schema
        .object(ATTACHMENT_OBJECT)
        .ok()
        .and_then(|model| model.fields_by_name.get(ATTACHMENT_TARGET_FIELD).cloned())
        .is_some_and(|field| {
            field.field_type == FieldMetadataType::Relation
                || field.field_type == FieldMetadataType::MorphRelation
        })
}

pub fn channel_viewer_for_schema(schema: &RunnerSchema) -> ChannelViewer {
    if schema.is_application_auth() {
        return schema
            .application_id()
            .map(|application_id| ChannelViewer::Application { application_id })
            .unwrap_or(ChannelViewer::NoOwnership);
    }

    ChannelViewer::from_credentials(schema.user_workspace_id(), None)
}

pub async fn apply_record_channel_visibility(
    pool: &sqlx::PgPool,
    schema: &RunnerSchema,
    object_name_singular: &str,
    records: &mut [Value],
) -> Result<(), RunnerError> {
    if records.is_empty() {
        return Ok(());
    }
    let Ok(model) = schema.object(object_name_singular) else {
        return Ok(());
    };
    let workspace_id = model.object.workspace_id;
    let viewer = channel_viewer_for_schema(schema);
    let mut scan = VisibilityScan::default();

    for record in records.iter_mut() {
        scan_record(record, object_name_singular, &mut scan);
        visit_nested_records(
            record,
            object_name_singular,
            schema,
            &mut |child, child_name| scan_record(child, child_name, &mut scan),
        );
    }

    if scan.is_empty() {
        return Ok(());
    }
    let track_attachments = attachment_target_metadata_exists(schema);
    let unresolved = scan
        .attachment_targets
        .iter()
        .filter(|(_, target)| target.unprojected)
        .map(|(id, _)| *id)
        .collect::<Vec<_>>();
    let stored_targets = fetch_attachment_targets(pool, schema, &unresolved).await?;
    let mut message_ids = scan.message_ids.iter().copied().collect::<Vec<_>>();
    let mut attachment_targets = Vec::new();

    for (attachment_id, target) in &scan.attachment_targets {
        if !track_attachments {
            continue;
        }
        let resolved = if target.unprojected {
            stored_targets.get(attachment_id).copied()
        } else {
            target.projected
        };

        if let Some(message_id) = resolved {
            message_ids.push(message_id);
        }
        attachment_targets.push((*attachment_id, resolved));
    }
    let message_visibility =
        fetch_message_visibility(pool, schema, workspace_id, &message_ids, viewer).await?;
    let visible_calendar_events = fetch_visible_calendar_event_ids(
        pool,
        schema,
        workspace_id,
        &scan.calendar_event_ids.iter().copied().collect::<Vec<_>>(),
        viewer,
    )
    .await?;
    let restricted_calendar_events = scan
        .calendar_event_ids
        .iter()
        .copied()
        .filter(|event_id| !visible_calendar_events.contains(event_id))
        .collect::<HashSet<_>>();
    let decisions = VisibilityDecisions {
        restricted_attachments: restricted_attachment_ids(
            &attachment_targets,
            &message_visibility.fully_visible,
        ),
        restricted_calendar_events,
        message_visibility,
    };

    for record in records.iter_mut() {
        redact_record(record, object_name_singular, &decisions);
        visit_nested_records(
            record,
            object_name_singular,
            schema,
            &mut |child, child_name| redact_record(child, child_name, &decisions),
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use super::*;
    use crate::metadata::flat::FlatEntityMaps;
    use crate::metadata::flat::FlatFieldMetadata;
    use crate::metadata::flat::FlatObjectMetadata;

    fn owner_channel(user_workspace_id: Uuid) -> ChannelOwner {
        ChannelOwner {
            user_workspace_id: Some(user_workspace_id),
            application_id: None,
        }
    }

    const ATTACHMENT_ID: &str = "6b0d1f2e-3a4b-4c5d-9e8f-0a1b2c3d4e5f";

    fn channel(visibility: &str, owner: ChannelOwner) -> ChannelRow {
        ChannelRow {
            id: Uuid::new_v4(),
            visibility: visibility.to_string(),
            owner,
        }
    }

    fn outsider() -> ChannelViewer {
        ChannelViewer::User {
            user_workspace_id: Uuid::new_v4(),
        }
    }

    fn body_message(id: Uuid) -> Value {
        json!({
            "id": id.to_string(),
            "subject": "Quarterly numbers",
            "text": "The attached deck has the quarterly numbers.",
            "attachments": [{ "id": ATTACHMENT_ID }],
        })
    }

    fn calendar_event(id: Uuid) -> Value {
        json!({
            "id": id.to_string(),
            "title": "Board sync",
            "description": "Vote on the acquisition.",
            "startsAt": "2026-01-01T09:00:00.000Z",
        })
    }

    #[test]
    fn message_channel_share_everything_exposes_the_body_to_another_member() {
        let viewer = outsider();
        let channel = channel("SHARE_EVERYTHING", ChannelOwner::default());
        let message_id = Uuid::new_v4();
        let visibility =
            resolve_message_visibility(&[(message_id, channel.id)], &[channel], viewer);

        assert!(visibility.fully_visible.contains(&message_id));
        assert!(visibility.subject_visible.is_empty());
    }

    #[test]
    fn message_channel_subject_visibility_exposes_only_the_subject() {
        let viewer = outsider();
        let channel = channel("SUBJECT", ChannelOwner::default());
        let message_id = Uuid::new_v4();
        let visibility =
            resolve_message_visibility(&[(message_id, channel.id)], &[channel], viewer);

        assert!(visibility.fully_visible.is_empty());
        assert!(visibility.subject_visible.contains(&message_id));
    }

    #[test]
    fn message_channel_metadata_visibility_hides_the_subject_and_the_body() {
        let viewer = outsider();
        let channel = channel("METADATA", ChannelOwner::default());
        let message_id = Uuid::new_v4();
        let visibility =
            resolve_message_visibility(&[(message_id, channel.id)], &[channel], viewer);

        assert!(visibility.fully_visible.is_empty());
        assert!(visibility.subject_visible.is_empty());
    }

    #[test]
    fn message_channel_owner_keeps_the_body_under_metadata_visibility() {
        let owner = Uuid::new_v4();
        let viewer = ChannelViewer::User {
            user_workspace_id: owner,
        };
        let channel = channel("METADATA", owner_channel(owner));
        let message_id = Uuid::new_v4();
        let visibility =
            resolve_message_visibility(&[(message_id, channel.id)], &[channel], viewer);

        assert!(visibility.fully_visible.contains(&message_id));
    }

    #[test]
    fn message_channel_owner_of_a_subject_channel_is_not_downgraded() {
        let owner = Uuid::new_v4();
        let viewer = ChannelViewer::User {
            user_workspace_id: owner,
        };
        let channel = channel("SUBJECT", owner_channel(owner));
        let message_id = Uuid::new_v4();
        let visibility =
            resolve_message_visibility(&[(message_id, channel.id)], &[channel], viewer);

        assert!(visibility.fully_visible.contains(&message_id));
        assert!(visibility.subject_visible.is_empty());
    }

    #[test]
    fn another_member_is_not_the_message_channel_owner() {
        let viewer = outsider();
        let channel = channel("METADATA", owner_channel(Uuid::new_v4()));
        let message_id = Uuid::new_v4();
        let visibility =
            resolve_message_visibility(&[(message_id, channel.id)], &[channel], viewer);

        assert!(visibility.fully_visible.is_empty());
        assert!(visibility.subject_visible.is_empty());
    }

    #[test]
    fn application_viewer_sees_bodies_on_channels_it_connected() {
        let application_id = Uuid::new_v4();
        let viewer = ChannelViewer::Application { application_id };
        let channel = ChannelRow {
            id: Uuid::new_v4(),
            visibility: "METADATA".to_string(),
            owner: ChannelOwner {
                user_workspace_id: None,
                application_id: Some(application_id),
            },
        };
        let message_id = Uuid::new_v4();
        let visibility =
            resolve_message_visibility(&[(message_id, channel.id)], &[channel], viewer);

        assert!(visibility.fully_visible.contains(&message_id));
    }

    #[test]
    fn application_viewer_never_owns_a_channel_it_did_not_connect() {
        let viewer = ChannelViewer::Application {
            application_id: Uuid::new_v4(),
        };
        let channel = channel("METADATA", owner_channel(Uuid::new_v4()));
        let message_id = Uuid::new_v4();
        let visibility =
            resolve_message_visibility(&[(message_id, channel.id)], &[channel], viewer);

        assert!(visibility.fully_visible.is_empty());
    }

    #[test]
    fn unassociated_message_is_hidden_from_every_viewer() {
        let viewer = outsider();
        let visibility = resolve_message_visibility(&[], &[], viewer);

        assert!(visibility.fully_visible.is_empty());
        assert!(visibility.subject_visible.is_empty());
    }

    #[test]
    fn message_in_several_channels_keeps_the_widest_visibility() {
        let viewer = outsider();
        let hidden = channel("METADATA", ChannelOwner::default());
        let shared = channel("SHARE_EVERYTHING", ChannelOwner::default());
        let message_id = Uuid::new_v4();
        let visibility = resolve_message_visibility(
            &[(message_id, hidden.id), (message_id, shared.id)],
            &[hidden, shared],
            viewer,
        );

        assert!(visibility.fully_visible.contains(&message_id));
        assert!(visibility.subject_visible.is_empty());
    }

    #[test]
    fn message_channel_from_another_workspace_does_not_grant_visibility() {
        let owner = Uuid::new_v4();
        let viewer = ChannelViewer::User {
            user_workspace_id: owner,
        };
        let message_id = Uuid::new_v4();
        let association = (message_id, Uuid::new_v4());
        let visibility = resolve_message_visibility(&[association], &[], viewer);

        assert!(visibility.fully_visible.is_empty());
        assert!(visibility.subject_visible.is_empty());
    }

    #[test]
    fn unknown_message_channel_visibility_is_treated_as_metadata() {
        assert_eq!(
            MessageChannelVisibility::parse("NOT_A_VISIBILITY"),
            MessageChannelVisibility::Metadata
        );
        assert_eq!(
            MessageChannelVisibility::parse("SUBJECT"),
            MessageChannelVisibility::Subject
        );
        assert_eq!(
            MessageChannelVisibility::parse("SHARE_EVERYTHING"),
            MessageChannelVisibility::ShareEverything
        );
    }

    #[test]
    fn subject_visibility_string_never_unlocks_calendar_events() {
        let viewer = outsider();
        let subject_channel = channel("SUBJECT", ChannelOwner::default());
        let event_id = Uuid::new_v4();
        let visible = resolve_visible_calendar_event_ids(
            &[(event_id, subject_channel.id)],
            &[subject_channel],
            viewer,
        );

        assert!(visible.is_empty());
    }

    #[test]
    fn calendar_channel_share_everything_exposes_events_to_another_member() {
        let viewer = outsider();
        let shared = channel("SHARE_EVERYTHING", ChannelOwner::default());
        let event_id = Uuid::new_v4();
        let visible =
            resolve_visible_calendar_event_ids(&[(event_id, shared.id)], &[shared], viewer);

        assert!(visible.contains(&event_id));
    }

    #[test]
    fn calendar_channel_metadata_visibility_hides_events_from_another_member() {
        let viewer = outsider();
        let hidden = channel("METADATA", owner_channel(Uuid::new_v4()));
        let event_id = Uuid::new_v4();
        let visible =
            resolve_visible_calendar_event_ids(&[(event_id, hidden.id)], &[hidden], viewer);

        assert!(!visible.contains(&event_id));
    }

    #[test]
    fn calendar_channel_owner_keeps_their_own_events() {
        let owner = Uuid::new_v4();
        let viewer = ChannelViewer::User {
            user_workspace_id: owner,
        };
        let hidden = channel("METADATA", owner_channel(owner));
        let event_id = Uuid::new_v4();
        let visible =
            resolve_visible_calendar_event_ids(&[(event_id, hidden.id)], &[hidden], viewer);

        assert!(visible.contains(&event_id));
    }

    #[test]
    fn application_viewer_never_owns_a_calendar_channel() {
        let application_id = Uuid::new_v4();
        let viewer = ChannelViewer::Application { application_id };
        let channel = ChannelRow {
            id: Uuid::new_v4(),
            visibility: "METADATA".to_string(),
            owner: ChannelOwner {
                user_workspace_id: None,
                application_id: Some(application_id),
            },
        };
        let event_id = Uuid::new_v4();
        let visible =
            resolve_visible_calendar_event_ids(&[(event_id, channel.id)], &[channel], viewer);

        assert!(visible.is_empty());
    }

    #[test]
    fn unassociated_calendar_event_is_hidden() {
        let viewer = outsider();
        let event_id = Uuid::new_v4();
        let visible = resolve_visible_calendar_event_ids(&[], &[], viewer);

        assert!(!visible.contains(&event_id));
    }

    #[test]
    fn attachment_is_restricted_when_its_message_is_not_fully_visible() {
        let message_id = Uuid::new_v4();
        let attachment_id = Uuid::new_v4();
        let restricted =
            restricted_attachment_ids(&[(attachment_id, Some(message_id))], &HashSet::new());

        assert!(restricted.contains(&attachment_id));
    }

    #[test]
    fn attachment_of_a_visible_message_keeps_its_name_and_file() {
        let message_id = Uuid::new_v4();
        let attachment_id = Uuid::new_v4();
        let mut visible = HashSet::new();
        visible.insert(message_id);
        let restricted = restricted_attachment_ids(&[(attachment_id, Some(message_id))], &visible);

        assert!(!restricted.contains(&attachment_id));
    }

    #[test]
    fn subject_visibility_alone_does_not_keep_the_attachment_visible() {
        let message_id = Uuid::new_v4();
        let attachment_id = Uuid::new_v4();
        let channel = channel("SUBJECT", ChannelOwner::default());
        let visibility =
            resolve_message_visibility(&[(message_id, channel.id)], &[channel], outsider());
        let restricted = restricted_attachment_ids(
            &[(attachment_id, Some(message_id))],
            &visibility.fully_visible,
        );

        assert!(restricted.contains(&attachment_id));
    }

    #[test]
    fn attachment_without_a_target_message_stays_readable() {
        let attachment_id = Uuid::new_v4();
        let mut visible_message = HashSet::new();
        visible_message.insert(Uuid::new_v4());
        let restricted = restricted_attachment_ids(&[(attachment_id, None)], &visible_message);

        assert!(restricted.is_empty());
    }

    #[test]
    fn channel_viewer_without_credentials_claims_no_ownership() {
        assert_eq!(
            ChannelViewer::from_credentials(None, None),
            ChannelViewer::NoOwnership
        );

        let user_workspace_id = Uuid::new_v4();
        assert_eq!(
            ChannelViewer::from_credentials(Some(user_workspace_id), None),
            ChannelViewer::User { user_workspace_id }
        );

        let application_id = Uuid::new_v4();
        assert_eq!(
            ChannelViewer::from_credentials(None, Some(application_id)),
            ChannelViewer::Application { application_id }
        );
        assert_eq!(
            ChannelViewer::from_credentials(Some(user_workspace_id), Some(application_id)),
            ChannelViewer::User { user_workspace_id }
        );
    }

    #[test]
    fn metadata_visibility_message_body_is_replaced_by_the_restriction_sentinel() {
        let message_id = Uuid::new_v4();
        let mut record = body_message(message_id);
        redact_message(&mut record, &MessageVisibility::default());

        assert_eq!(
            record["subject"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(
            record["text"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(record["attachments"], json!([]));
    }

    #[test]
    fn subject_visibility_message_keeps_the_subject_and_drops_the_body() {
        let message_id = Uuid::new_v4();
        let mut fully = MessageVisibility::default();
        fully.subject_visible.insert(message_id);
        let mut record = body_message(message_id);
        redact_message(&mut record, &fully);

        assert_eq!(record["subject"], json!("Quarterly numbers"));
        assert_eq!(
            record["text"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(record["attachments"], json!([]));
    }

    #[test]
    fn fully_visible_message_is_left_untouched_for_the_owner() {
        let message_id = Uuid::new_v4();
        let mut fully = MessageVisibility::default();
        fully.fully_visible.insert(message_id);
        let mut record = body_message(message_id);
        redact_message(&mut record, &fully);

        assert_eq!(record, body_message(message_id));
    }

    #[test]
    fn redaction_only_touches_the_fields_the_viewer_selected() {
        let message_id = Uuid::new_v4();
        let mut record = json!({ "id": message_id.to_string(), "text": "secret body" });
        redact_message(&mut record, &MessageVisibility::default());

        assert_eq!(
            record["text"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert!(record.get("subject").is_none());
        assert!(record.get("attachments").is_none());
    }

    #[test]
    fn a_message_without_a_persistable_id_cannot_claim_visibility() {
        let mut record = json!({ "subject": "leaked", "text": "leaked body" });
        redact_message(&mut record, &MessageVisibility::default());

        assert_eq!(
            record["text"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(
            record["subject"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
    }

    #[test]
    fn restricted_calendar_event_loses_title_and_description_only() {
        let event_id = Uuid::new_v4();
        let mut record = calendar_event(event_id);
        let mut restricted = HashSet::new();
        restricted.insert(event_id);
        redact_calendar_event(&mut record, &restricted);

        assert_eq!(
            record["title"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(
            record["description"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(record["startsAt"], json!("2026-01-01T09:00:00.000Z"));
    }

    #[test]
    fn visible_calendar_event_keeps_its_title_for_the_owner() {
        let event_id = Uuid::new_v4();
        let mut record = calendar_event(event_id);
        redact_calendar_event(&mut record, &HashSet::new());

        assert_eq!(record, calendar_event(event_id));
    }

    #[test]
    fn restricted_attachment_empties_the_file_list() {
        let attachment_id = Uuid::new_v4();
        let mut record = json!({
            "id": attachment_id.to_string(),
            "name": "deck.pdf",
            "fullPath": "core-attachments/deck.pdf",
            "file": [{ "version": 1 }],
        });
        let mut restricted = HashSet::new();
        restricted.insert(attachment_id);
        redact_attachment(&mut record, &restricted);

        assert_eq!(
            record["name"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(
            record["fullPath"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(record["file"], json!([]));
    }

    #[test]
    fn attachment_target_is_read_from_the_projected_join_column() {
        let message_id = Uuid::new_v4();
        let projected =
            attachment_target_in_record(&json!({ "targetMessageId": message_id.to_string() }));

        assert!(!projected.unprojected);
        assert_eq!(projected.projected, Some(message_id));

        let null_target = attachment_target_in_record(&json!({ "targetMessageId": Value::Null }));

        assert!(!null_target.unprojected);
        assert_eq!(null_target.projected, None);

        let loaded_relation = attachment_target_in_record(
            &json!({ "targetMessage": { "id": message_id.to_string() } }),
        );

        assert!(!loaded_relation.unprojected);
        assert_eq!(loaded_relation.projected, Some(message_id));

        let absent = attachment_target_in_record(&json!({ "name": "deck.pdf" }));

        assert!(absent.unprojected);
    }

    fn plain_field(object_id: Uuid, name: &str) -> FlatFieldMetadata {
        FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type: if name == "id" {
                FieldMetadataType::Uuid
            } else {
                FieldMetadataType::Text
            },
            name: name.to_string(),
            label: name.to_string(),
            ..Default::default()
        }
    }

    fn relation_field(
        object_id: Uuid,
        name: &str,
        target_object_id: Uuid,
        relation_type: &str,
    ) -> FlatFieldMetadata {
        FlatFieldMetadata {
            id: Uuid::new_v4(),
            object_metadata_id: object_id,
            field_type: FieldMetadataType::Relation,
            name: name.to_string(),
            label: name.to_string(),
            relation_target_object_metadata_id: Some(target_object_id),
            settings: Some(json!({ "relationType": relation_type })),
            ..Default::default()
        }
    }

    fn thread_object(
        workspace_id: Uuid,
        id: Uuid,
        name: &str,
        fields: &[FlatFieldMetadata],
    ) -> FlatObjectMetadata {
        FlatObjectMetadata {
            id,
            workspace_id,
            name_singular: name.to_string(),
            name_plural: format!("{name}s"),
            label_singular: name.to_string(),
            label_plural: format!("{name}s"),
            target_table_name: Some(name.to_string()),
            field_ids: fields.iter().map(|field| field.id.to_string()).collect(),
            ..Default::default()
        }
    }

    fn thread_schema() -> RunnerSchema {
        let workspace_id = Uuid::new_v4();
        let thread_id = Uuid::new_v4();
        let message_id = Uuid::new_v4();
        let mut message_fields = vec![
            plain_field(message_id, "id"),
            plain_field(message_id, "subject"),
            plain_field(message_id, "text"),
        ];
        message_fields.push(relation_field(
            message_id,
            "messageThread",
            thread_id,
            "MANY_TO_ONE",
        ));
        let mut thread_fields = vec![plain_field(thread_id, "id")];
        thread_fields.push(relation_field(
            thread_id,
            "messages",
            message_id,
            "ONE_TO_MANY",
        ));
        let mut fields = FlatEntityMaps::default();

        for field in message_fields.iter().chain(thread_fields.iter()) {
            fields.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        let objects = vec![
            thread_object(workspace_id, thread_id, "messageThread", &thread_fields),
            thread_object(workspace_id, message_id, "message", &message_fields),
        ];

        RunnerSchema::build(&workspace_id, &objects, &fields, &FlatEntityMaps::default())
            .expect("thread schema")
    }

    fn thread_with_messages(message_id: Uuid) -> Value {
        json!({
            "id": Uuid::new_v4().to_string(),
            "messages": [{
                "id": message_id.to_string(),
                "subject": "Quarterly numbers",
                "text": "The attached deck has the quarterly numbers.",
            }],
        })
    }

    #[test]
    fn messages_nested_under_a_thread_are_scanned() {
        let schema = thread_schema();
        let message_id = Uuid::new_v4();
        let mut thread = thread_with_messages(message_id);
        let mut scan = VisibilityScan::default();
        scan_record(&thread, "messageThread", &mut scan);
        visit_nested_records(
            &mut thread,
            "messageThread",
            &schema,
            &mut |child, child_name| scan_record(child, child_name, &mut scan),
        );

        assert!(scan.message_ids.contains(&message_id));
    }

    #[test]
    fn a_thread_read_hides_the_nested_message_body_from_a_non_owner() {
        let schema = thread_schema();
        let message_id = Uuid::new_v4();
        let mut thread = thread_with_messages(message_id);
        let decisions = VisibilityDecisions::default();
        redact_record(&mut thread, "messageThread", &decisions);
        visit_nested_records(
            &mut thread,
            "messageThread",
            &schema,
            &mut |child, child_name| redact_record(child, child_name, &decisions),
        );

        assert_eq!(
            thread["messages"][0]["text"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(
            thread["messages"][0]["subject"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
    }

    #[test]
    fn a_thread_read_keeps_the_nested_message_body_for_the_channel_owner() {
        let schema = thread_schema();
        let message_id = Uuid::new_v4();
        let mut thread = thread_with_messages(message_id);
        let mut visibility = MessageVisibility::default();
        visibility.fully_visible.insert(message_id);
        let decisions = VisibilityDecisions {
            message_visibility: visibility,
            ..Default::default()
        };
        redact_record(&mut thread, "messageThread", &decisions);
        visit_nested_records(
            &mut thread,
            "messageThread",
            &schema,
            &mut |child, child_name| redact_record(child, child_name, &decisions),
        );

        assert_eq!(
            thread["messages"][0]["text"],
            json!("The attached deck has the quarterly numbers.")
        );
    }

    #[test]
    fn reading_an_unknown_object_leaves_records_untouched() {
        let schema = thread_schema();
        let mut records = vec![json!({ "id": Uuid::new_v4().to_string(), "title": "keep me" })];
        let before = records.clone();

        assert!(schema.object("task").is_err());
        visit_nested_records(&mut records[0], "task", &schema, &mut |_, _| {});

        assert_eq!(records, before);
    }

    #[test]
    fn association_columns_resolve_through_the_relation_join_column() {
        let schema = thread_schema();
        let message = schema.object("message").expect("message model");

        assert_eq!(
            column_for_field(message, "messageThread"),
            "messageThreadId"
        );
        assert_eq!(column_for_field(message, "subject"), "subject");
        assert_eq!(column_for_field(message, "neverNamed"), "neverNamedId");
    }

    #[test]
    fn channel_lookup_casts_the_workspace_parameter_to_uuid() {
        let table = quoted_identifier("messageChannel").expect("channel table");
        let account = quoted_identifier("connectedAccount").expect("account table");
        let sql = format!(
            "SELECT ch.id FROM core.{table} AS ch \
             LEFT JOIN core.{account} AS ca ON ca.id = ch.\"connectedAccountId\" \
             WHERE ch.\"workspaceId\" = :workspaceId::uuid"
        );
        let mut parameters = Map::new();
        parameters.insert(
            String::from("workspaceId"),
            Value::String(Uuid::new_v4().to_string()),
        );
        let compiled = compile_named_parameters(&sql, &parameters).expect("compiled");

        assert!(compiled.text.contains("$1::uuid"), "{}", compiled.text);
    }

    #[test]
    fn a_schema_without_a_user_workspace_claims_no_channel_ownership() {
        let schema = thread_schema();
        assert_eq!(
            channel_viewer_for_schema(&schema),
            ChannelViewer::NoOwnership
        );

        let user_workspace_id = Uuid::new_v4();
        assert_eq!(
            channel_viewer_for_schema(&schema.with_user_workspace_id(Some(user_workspace_id))),
            ChannelViewer::User { user_workspace_id }
        );

        let application_id = Uuid::new_v4();
        let application_schema = thread_schema()
            .with_user_workspace_id(Some(user_workspace_id))
            .with_application_id(Some(application_id))
            .with_application_auth(true);
        assert_eq!(
            channel_viewer_for_schema(&application_schema),
            ChannelViewer::Application { application_id }
        );
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::metadata::api::graphql::FieldSelection;
    use crate::metadata::flat::load_workspace_flat_maps;
    use crate::query::entry::schema::WorkspaceSchema;
    use crate::query::runner::aggregate::aggregate as run_aggregate;
    use crate::query::runner::aggregate::Aggregate;
    use crate::query::runner::aggregate::AggregateOperation;
    use crate::query::runner::find_one;
    use crate::query::runner::find_one::FindOneArgs;
    use crate::query::runner::group_by;
    use crate::query::runner::test_support;
    use crate::query::runner::Granularity;
    use crate::query::runner::GroupByDefinition;
    use crate::query::runner::RunnerSchema;
    use serde_json::json;

    fn graphql_field(name: &str, selection: Vec<FieldSelection>) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection,
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    async fn groups_by_subject(
        seeded: &test_support::SeededWorkspace,
        workspace_schema: &WorkspaceSchema,
        schema: &RunnerSchema,
        subject: &str,
    ) -> Vec<Value> {
        let resolver = workspace_schema
            .resolver("messagesGroupBy")
            .expect("message GroupBy resolver");
        let field = FieldSelection {
            alias: None,
            name: String::from("messagesGroupBy"),
            line: 1,
            column: 1,
            arguments: vec![
                (String::from("groupBy"), json!([{"isDraft": true}])),
                (String::from("filter"), json!({"subject": {"eq": subject}})),
            ],
            selection: vec![
                graphql_field("groupByDimensionValues", Vec::new()),
                graphql_field("totalCount", Vec::new()),
            ],
            spreads: Vec::new(),
            type_condition: None,
        };

        crate::query::entry::graphql::group_by_root(
            &seeded.state,
            workspace_schema,
            schema,
            &field,
            resolver,
        )
        .await
        .expect("GroupBy filtered by a restricted subject")
        .as_array()
        .expect("GroupBy connections")
        .clone()
    }

    async fn insert_message(
        pool: &sqlx::PgPool,
        schema: &RunnerSchema,
        subject: &str,
        text: &str,
        is_draft: bool,
    ) -> Uuid {
        let message = schema.object(MESSAGE_OBJECT).expect("message model");
        let id = Uuid::new_v4();
        let table = format!(
            "{}.{}",
            quoted_identifier(&message.shape.schema_name).expect("message schema"),
            quoted_identifier(&message.shape.table_name).expect("message table")
        );
        let sql = format!(
            "INSERT INTO {table} (\"id\", \"subject\", \"text\", \"isDraft\") VALUES ($1, $2, $3, $4)"
        );

        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(id)
            .bind(subject)
            .bind(text)
            .bind(is_draft)
            .execute(pool)
            .await
            .expect("insert visibility test message");

        id
    }

    async fn insert_message_channel(
        pool: &sqlx::PgPool,
        workspace_id: Uuid,
        owner_user_workspace_id: Uuid,
        application_id: Option<Uuid>,
    ) -> Uuid {
        let connected_account_id = Uuid::new_v4();
        let channel_id = Uuid::new_v4();
        let channel_handle = format!("visibility-{}", channel_id.simple());

        sqlx::query(
            "INSERT INTO core.\"connectedAccount\" \
             (id, \"workspaceId\", handle, provider, \"userWorkspaceId\", \"applicationId\") \
             VALUES ($1, $2, 'visibility-test', 'IMAP', $3, $4)",
        )
        .bind(connected_account_id)
        .bind(workspace_id)
        .bind(owner_user_workspace_id)
        .bind(application_id)
        .execute(pool)
        .await
        .expect("insert visibility test connected account");

        sqlx::query(
            "INSERT INTO core.\"messageChannel\" \
             (id, \"workspaceId\", visibility, handle, type, \"pendingGroupEmailsAction\", \
              \"syncStage\", \"connectedAccountId\") \
             VALUES ($1, $2, 'METADATA', $3, 'EMAIL', 'NONE', 'PENDING_CONFIGURATION', $4)",
        )
        .bind(channel_id)
        .bind(workspace_id)
        .bind(channel_handle)
        .bind(connected_account_id)
        .execute(pool)
        .await
        .expect("insert visibility test message channel");

        channel_id
    }

    async fn associate_message(
        pool: &sqlx::PgPool,
        schema: &RunnerSchema,
        message_id: Uuid,
        channel_id: Uuid,
    ) {
        let association = schema
            .object(MESSAGE_CHANNEL_ASSOCIATION_OBJECT)
            .expect("message association model");
        let table = format!(
            "{}.{}",
            quoted_identifier(&association.shape.schema_name).expect("association schema"),
            quoted_identifier(&association.shape.table_name).expect("association table")
        );
        let sql = format!(
            "INSERT INTO {table} (\"id\", \"messageId\", \"messageChannelId\") VALUES ($1, $2, $3)"
        );

        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(Uuid::new_v4())
            .bind(message_id)
            .bind(channel_id)
            .execute(pool)
            .await
            .expect("insert visibility test association");
    }

    async fn masked_message_value(
        pool: &sqlx::PgPool,
        schema: &RunnerSchema,
        message_id: Uuid,
        field_name: &str,
    ) -> Value {
        let message = schema.object(MESSAGE_OBJECT).expect("message model");
        let mut parameters = Map::new();
        let expression = mask_channel_restricted_sql_expression(
            schema,
            MESSAGE_OBJECT,
            MESSAGE_OBJECT,
            field_name,
            &format!(
                "\"message\".{}",
                quoted_identifier(field_name).expect("field")
            ),
            &mut parameters,
        )
        .expect("masked expression");
        parameters.insert(
            String::from("channelVisibilityMessageId"),
            Value::String(message_id.to_string()),
        );
        let sql = format!(
            "SELECT {expression} AS \"value\" FROM {}.{} AS \"message\" \
             WHERE \"message\".\"id\" = :channelVisibilityMessageId::uuid",
            quoted_identifier(&message.shape.schema_name).expect("message schema"),
            quoted_identifier(&message.shape.table_name).expect("message table")
        );
        let rows = select_rows(pool, &sql, &parameters)
            .await
            .expect("execute channel-masked value");

        rows.first()
            .and_then(|row| row.get("value"))
            .cloned()
            .expect("masked query result")
    }

    async fn masked_attachment_name(
        pool: &sqlx::PgPool,
        schema: &RunnerSchema,
        attachment_id: Uuid,
    ) -> Value {
        let attachment = schema.object(ATTACHMENT_OBJECT).expect("attachment model");
        let mut parameters = Map::new();
        let expression = mask_channel_restricted_sql_expression(
            schema,
            ATTACHMENT_OBJECT,
            ATTACHMENT_OBJECT,
            "name",
            "\"attachment\".\"name\"",
            &mut parameters,
        )
        .expect("masked attachment name expression");
        parameters.insert(
            String::from("visibilityTestAttachmentId"),
            Value::String(attachment_id.to_string()),
        );
        let sql = format!(
            "SELECT {expression} AS \"value\" FROM {}.{} AS \"attachment\" \
             WHERE \"attachment\".\"id\" = :visibilityTestAttachmentId::uuid",
            quoted_identifier(&attachment.shape.schema_name).expect("attachment schema"),
            quoted_identifier(&attachment.shape.table_name).expect("attachment table")
        );
        let rows = select_rows(pool, &sql, &parameters)
            .await
            .expect("execute channel-masked attachment name");

        rows.first()
            .and_then(|row| row.get("value"))
            .cloned()
            .expect("masked attachment name result")
    }

    #[tokio::test]
    async fn channel_visibility_masks_database_queries_and_injects_find_one_relation_columns() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("channel visibility tests require the isolated workspace test database");

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded channel visibility workspace");
        let owner_user_workspace_id = Uuid::new_v4();
        let outsider_user_workspace_id = Uuid::new_v4();
        let owner_schema = test_support::runner_schema(&seeded)
            .await
            .with_user_workspace_id(Some(owner_user_workspace_id));
        let outsider_schema = test_support::runner_schema(&seeded)
            .await
            .with_user_workspace_id(Some(outsider_user_workspace_id));
        let application_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.application WHERE \"workspaceId\" = $1 ORDER BY id LIMIT 1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("seeded workspace application");
        let application_role_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.role WHERE \"workspaceId\" = $1 ORDER BY id LIMIT 1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("seeded workspace role");
        sqlx::query("UPDATE core.application SET \"requestedRoleId\" = $1 WHERE id = $2")
            .bind(application_role_id)
            .bind(application_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("assign application read role");
        let mut application_auth = crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Application,
            user_id: None,
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: Some(crate::auth::middleware::ApplicationIdentity {
                application_id,
                application_authorization_id: None,
                universal_identifier: None,
                name: None,
            }),
            is_impersonating: false,
        };
        crate::auth::middleware::resolve_application_identity(
            &seeded.state,
            &mut application_auth,
            Some(chrono::Utc::now().timestamp()),
        )
        .await
        .expect("active application access token");
        let mut revoked_application_auth = application_auth.clone();
        revoked_application_auth
            .application
            .as_mut()
            .expect("application identity")
            .application_authorization_id = Some(Uuid::new_v4());
        let revoked_application_access = crate::auth::middleware::resolve_application_identity(
            &seeded.state,
            &mut revoked_application_auth,
            Some(chrono::Utc::now().timestamp()),
        )
        .await
        .expect_err("missing application authorization is rejected");
        assert_eq!(revoked_application_access.code, "UNAUTHENTICATED");
        let application_permissions = crate::permissions::PermissionsContext::load(
            &seeded.state.core_pool,
            &application_auth,
        )
        .await
        .expect("application auth permissions");
        assert_eq!(
            application_permissions.principal_kind,
            crate::permissions::PermissionPrincipalKind::Application
        );
        assert_eq!(
            application_permissions.main_role_ids,
            vec![application_role_id]
        );
        let application_schema = test_support::runner_schema(&seeded)
            .await
            .with_user_workspace_id(Some(owner_user_workspace_id))
            .with_application_id(Some(application_id))
            .with_application_auth(true);
        let channel_id = insert_message_channel(
            &seeded.state.core_pool,
            seeded.workspace_id,
            owner_user_workspace_id,
            None,
        )
        .await;
        let first_message_id = insert_message(
            &seeded.state.core_pool,
            &owner_schema,
            "Secret Alpha",
            "Private body Alpha",
            false,
        )
        .await;
        let second_message_id = insert_message(
            &seeded.state.core_pool,
            &owner_schema,
            "Secret Zulu",
            "Private body Zulu",
            false,
        )
        .await;
        let third_message_id = insert_message(
            &seeded.state.core_pool,
            &owner_schema,
            "Secret Omega",
            "Private body Omega",
            true,
        )
        .await;
        for message_id in [first_message_id, second_message_id, third_message_id] {
            associate_message(
                &seeded.state.core_pool,
                &owner_schema,
                message_id,
                channel_id,
            )
            .await;
        }
        let application_channel_id = insert_message_channel(
            &seeded.state.core_pool,
            seeded.workspace_id,
            owner_user_workspace_id,
            Some(application_id),
        )
        .await;
        associate_message(
            &seeded.state.core_pool,
            &owner_schema,
            first_message_id,
            application_channel_id,
        )
        .await;

        let mut parameters = Map::new();
        let expression = mask_channel_restricted_sql_expression(
            &outsider_schema,
            MESSAGE_OBJECT,
            MESSAGE_OBJECT,
            "text",
            "\"message\".\"text\"",
            &mut parameters,
        )
        .expect("restricted SQL expression");
        assert!(expression.contains("JOIN core.\"messageChannel\""));
        assert!(expression.contains("LEFT JOIN core.\"connectedAccount\""));
        assert_eq!(
            parameters.get("channelVisibilityWorkspaceId"),
            Some(&Value::String(seeded.workspace_id.to_string()))
        );
        assert_eq!(
            parameters.get("channelVisibilityUserWorkspaceId"),
            Some(&Value::String(outsider_user_workspace_id.to_string()))
        );
        assert_eq!(
            parameters.get("channelVisibilityRestrictedValue"),
            Some(&restricted_sentinel())
        );
        assert_eq!(
            masked_message_value(
                &seeded.state.core_pool,
                &owner_schema,
                first_message_id,
                "text"
            )
            .await,
            json!("Private body Alpha")
        );
        assert_eq!(
            masked_message_value(
                &seeded.state.core_pool,
                &outsider_schema,
                first_message_id,
                "text"
            )
            .await,
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        let direct_aggregates = run_aggregate(
            &seeded.state.core_pool,
            &outsider_schema,
            MESSAGE_OBJECT,
            None,
            false,
            &[
                Aggregate {
                    operation: AggregateOperation::Max,
                    field_name: Some(String::from("subject")),
                    sub_field_name: None,
                },
                Aggregate {
                    operation: AggregateOperation::CountUniqueValues,
                    field_name: Some(String::from("text")),
                    sub_field_name: None,
                },
            ],
        )
        .await
        .expect("outsider direct aggregates on restricted values");
        assert!(direct_aggregates.iter().any(|aggregate| {
            aggregate.name == "maxSubject"
                && aggregate.value == json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        }));
        assert!(direct_aggregates.iter().any(|aggregate| {
            aggregate.name == "countUniqueValuesText" && aggregate.value == json!(1)
        }));
        let owner_direct_aggregates = run_aggregate(
            &seeded.state.core_pool,
            &owner_schema,
            MESSAGE_OBJECT,
            None,
            false,
            &[
                Aggregate {
                    operation: AggregateOperation::Max,
                    field_name: Some(String::from("subject")),
                    sub_field_name: None,
                },
                Aggregate {
                    operation: AggregateOperation::CountUniqueValues,
                    field_name: Some(String::from("text")),
                    sub_field_name: None,
                },
            ],
        )
        .await
        .expect("owner direct aggregates on restricted values");
        assert!(owner_direct_aggregates.iter().any(|aggregate| {
            aggregate.name == "maxSubject" && aggregate.value == "Secret Zulu"
        }));
        assert!(owner_direct_aggregates.iter().any(|aggregate| {
            aggregate.name == "countUniqueValuesText" && aggregate.value == json!(3)
        }));
        let mut application_parameters = Map::new();
        let application_expression = mask_channel_restricted_sql_expression(
            &application_schema,
            MESSAGE_OBJECT,
            MESSAGE_OBJECT,
            "text",
            "\"message\".\"text\"",
            &mut application_parameters,
        )
        .expect("application owner SQL expression");
        assert!(application_expression
            .contains("\"applicationId\" = :channelVisibilityApplicationId::uuid"));
        assert!(!application_expression
            .contains("\"userWorkspaceId\" = :channelVisibilityUserWorkspaceId"));
        assert_eq!(
            application_parameters.get("channelVisibilityApplicationId"),
            Some(&Value::String(application_id.to_string()))
        );
        assert_eq!(
            masked_message_value(
                &seeded.state.core_pool,
                &application_schema,
                first_message_id,
                "text"
            )
            .await,
            json!("Private body Alpha")
        );
        assert_eq!(
            masked_message_value(
                &seeded.state.core_pool,
                &application_schema,
                second_message_id,
                "text"
            )
            .await,
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );

        let groups = group_by(
            &seeded.state.core_pool,
            &outsider_schema,
            MESSAGE_OBJECT,
            None,
            false,
            &[
                GroupByDefinition {
                    field_name: String::from("isDraft"),
                    sub_field_name: None,
                    relation_target_field_name: None,
                    relation_target_sub_field_name: None,
                    granularity: Granularity::None,
                    week_start_day: None,
                    should_unnest: None,
                    time_zone: None,
                },
                GroupByDefinition {
                    field_name: String::from("subject"),
                    sub_field_name: None,
                    relation_target_field_name: None,
                    relation_target_sub_field_name: None,
                    granularity: Granularity::None,
                    week_start_day: None,
                    should_unnest: None,
                    time_zone: None,
                },
            ],
            &[
                Aggregate {
                    operation: AggregateOperation::Max,
                    field_name: Some(String::from("subject")),
                    sub_field_name: None,
                },
                Aggregate {
                    operation: AggregateOperation::CountUniqueValues,
                    field_name: Some(String::from("text")),
                    sub_field_name: None,
                },
            ],
            None,
            None,
        )
        .await
        .expect("outsider group by restricted values");
        assert_eq!(groups.len(), 2);
        assert!(groups.iter().all(|row| {
            let group_key = row.group_key.as_array();

            group_key.is_some_and(|keys| {
                keys.len() == 2
                    && keys[0].is_boolean()
                    && keys[1] == json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
            }) && row.values.iter().any(|(name, value)| {
                name == "maxSubject"
                    && value == &json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
            }) && row
                .values
                .iter()
                .any(|(name, value)| name == "countUniqueValuesText" && value == &json!(1))
        }));

        let owner_groups = group_by(
            &seeded.state.core_pool,
            &owner_schema,
            MESSAGE_OBJECT,
            None,
            false,
            &[GroupByDefinition {
                field_name: String::from("isDraft"),
                sub_field_name: None,
                relation_target_field_name: None,
                relation_target_sub_field_name: None,
                granularity: Granularity::None,
                week_start_day: None,
                should_unnest: None,
                time_zone: None,
            }],
            &[
                Aggregate {
                    operation: AggregateOperation::Max,
                    field_name: Some(String::from("subject")),
                    sub_field_name: None,
                },
                Aggregate {
                    operation: AggregateOperation::CountUniqueValues,
                    field_name: Some(String::from("text")),
                    sub_field_name: None,
                },
            ],
            None,
            None,
        )
        .await
        .expect("owner group by restricted values");
        let incoming = owner_groups
            .iter()
            .find(|row| row.group_key == json!([false]))
            .expect("incoming owner group");
        assert!(incoming
            .values
            .iter()
            .any(|(name, value)| name == "maxSubject" && value == "Secret Zulu"));
        assert!(incoming
            .values
            .iter()
            .any(|(name, value)| { name == "countUniqueValuesText" && value == &json!(2) }));

        let unassociated_message_id = insert_message(
            &seeded.state.core_pool,
            &owner_schema,
            "Unassociated secret",
            "Unassociated private body",
            false,
        )
        .await;
        assert_eq!(
            masked_message_value(
                &seeded.state.core_pool,
                &outsider_schema,
                unassociated_message_id,
                "text"
            )
            .await,
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );

        let maps = load_workspace_flat_maps(&seeded.state.core_pool, seeded.workspace_id)
            .await
            .expect("load flat maps for missing association schema");
        let all_objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let message_object = all_objects
            .iter()
            .find(|object| object.name_singular == MESSAGE_OBJECT)
            .expect("message object metadata");
        let is_draft_field = maps
            .field_metadata_maps
            .by_universal_identifier
            .values()
            .find(|field| field.object_metadata_id == message_object.id && field.name == "isDraft")
            .expect("message draft field metadata");
        let message_view_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.view WHERE \"workspaceId\" = $1 AND \"objectMetadataId\" = $2 \
             AND key = 'INDEX' AND \"deletedAt\" IS NULL ORDER BY id LIMIT 1",
        )
        .bind(seeded.workspace_id)
        .bind(message_object.id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("seeded message index view");
        sqlx::query(
            "INSERT INTO core.\"viewFilter\" \
             (id, \"universalIdentifier\", \"fieldMetadataId\", operand, value, \
              \"viewFilterGroupId\", \"positionInViewFilterGroup\", \"subFieldName\", \
              \"relationTargetFieldMetadataId\", \"viewId\", \"workspaceId\", \"applicationId\") \
             VALUES ($1, $2, $3, 'IS', $4::jsonb, NULL, 0, NULL, NULL, $5, $6, $7)",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(is_draft_field.id)
        .bind(json!(false))
        .bind(message_view_id)
        .bind(seeded.workspace_id)
        .bind(application_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("insert view filter for GroupBy parity");
        let view_filter = crate::query::runner::merge_group_by_view_filter(
            &seeded.state.core_pool,
            &outsider_schema,
            MESSAGE_OBJECT,
            &message_view_id.to_string(),
            None,
        )
        .await
        .expect("resolve view filters for GroupBy")
        .expect("view filter value");
        assert_eq!(view_filter, json!({"isDraft": {"eq": false}}));
        let view_groups = group_by(
            &seeded.state.core_pool,
            &outsider_schema,
            MESSAGE_OBJECT,
            Some(&view_filter),
            false,
            &[GroupByDefinition {
                field_name: String::from("isDraft"),
                ..Default::default()
            }],
            &[],
            None,
            None,
        )
        .await
        .expect("run GroupBy using view filters");
        assert_eq!(view_groups.len(), 1);
        assert_eq!(view_groups[0].group_key, json!([false]));
        sqlx::query(
            "UPDATE core.view SET \"anyFieldFilterValue\" = 'Secret' WHERE id = $1 AND \"workspaceId\" = $2",
        )
        .bind(message_view_id)
        .bind(seeded.workspace_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("set GroupBy view search filter");
        let owner_view_filter = crate::query::runner::merge_group_by_view_filter(
            &seeded.state.core_pool,
            &owner_schema,
            MESSAGE_OBJECT,
            &message_view_id.to_string(),
            None,
        )
        .await
        .expect("resolve view filters for owner")
        .expect("owner view filter value");
        let owner_view_groups = group_by(
            &seeded.state.core_pool,
            &owner_schema,
            MESSAGE_OBJECT,
            Some(&owner_view_filter),
            false,
            &[GroupByDefinition {
                field_name: String::from("isDraft"),
                ..Default::default()
            }],
            &[],
            None,
            None,
        )
        .await
        .expect("run owner GroupBy using view search filter");
        assert_eq!(owner_view_groups.len(), 1);
        assert_eq!(owner_view_groups[0].group_key, json!([false]));
        assert_eq!(
            owner_view_groups[0]
                .values
                .iter()
                .find(|(name, _)| name == "totalCount")
                .map(|(_, count)| count),
            Some(&json!(2))
        );
        let outsider_view_filter = crate::query::runner::merge_group_by_view_filter(
            &seeded.state.core_pool,
            &outsider_schema,
            MESSAGE_OBJECT,
            &message_view_id.to_string(),
            None,
        )
        .await
        .expect("resolve view filters for outsider")
        .expect("outsider view filter value");
        let outsider_view_groups = group_by(
            &seeded.state.core_pool,
            &outsider_schema,
            MESSAGE_OBJECT,
            Some(&outsider_view_filter),
            false,
            &[GroupByDefinition {
                field_name: String::from("isDraft"),
                ..Default::default()
            }],
            &[],
            None,
            None,
        )
        .await
        .expect("run outsider GroupBy using masked view search filter");
        assert!(outsider_view_groups.is_empty());
        let mut unreadable_permissions = crate::permissions::full_access_records_permissions(
            all_objects.iter().map(|object| object.id),
        );
        unreadable_permissions
            .objects
            .get_mut(&message_object.id.to_string())
            .expect("message permissions")
            .unreadable_fields
            .push(is_draft_field.id.to_string());
        let rest_group_by_schema = RunnerSchema::build_for_rest_with_permissions(
            &seeded.workspace_id,
            &all_objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
            unreadable_permissions,
            Some(outsider_user_workspace_id),
        )
        .expect("REST permissions schema with unreadable GroupBy field");
        let unreadable_dimension_error = group_by(
            &seeded.state.core_pool,
            &rest_group_by_schema,
            MESSAGE_OBJECT,
            None,
            false,
            &[GroupByDefinition {
                field_name: String::from("isDraft"),
                ..Default::default()
            }],
            &[],
            None,
            None,
        )
        .await
        .expect_err("REST GroupBy rejects an unreadable dimension before SQL");
        assert_eq!(unreadable_dimension_error.code(), "PERMISSION_DENIED");
        let unreadable_aggregate_error = group_by(
            &seeded.state.core_pool,
            &rest_group_by_schema,
            MESSAGE_OBJECT,
            None,
            false,
            &[GroupByDefinition {
                field_name: String::from("subject"),
                ..Default::default()
            }],
            &[Aggregate {
                operation: AggregateOperation::CountTrue,
                field_name: Some(String::from("isDraft")),
                sub_field_name: None,
            }],
            None,
            None,
        )
        .await
        .expect_err("REST GroupBy rejects an unreadable aggregate before SQL");
        assert_eq!(unreadable_aggregate_error.code(), "PERMISSION_DENIED");

        let company_object = all_objects
            .iter()
            .find(|object| object.name_singular == "company")
            .expect("company object metadata");
        let mut relation_permissions = crate::permissions::full_access_records_permissions(
            all_objects.iter().map(|object| object.id),
        );
        relation_permissions
            .objects
            .get_mut(&company_object.id.to_string())
            .expect("company permissions")
            .can_read_all_records = false;
        let relation_filter_schema = RunnerSchema::build_with_permissions(
            &seeded.workspace_id,
            &all_objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
            relation_permissions,
            Some(outsider_user_workspace_id),
        )
        .expect("relation filter permissions schema");
        let restricted_target_groups = group_by(
            &seeded.state.core_pool,
            &relation_filter_schema,
            "person",
            Some(&json!({"company": {"name": {"eq": "Private Company"}}})),
            false,
            &[GroupByDefinition {
                field_name: String::from("jobTitle"),
                ..Default::default()
            }],
            &[],
            None,
            None,
        )
        .await
        .expect("relation filters fold the RLS-restricted target into the filter");
        assert!(
            restricted_target_groups.is_empty(),
            "a restricted target must not answer the relation filter"
        );
        let restricted_relation_id_groups = group_by(
            &seeded.state.core_pool,
            &relation_filter_schema,
            "person",
            Some(&json!({"companyId": {"eq": Uuid::new_v4().to_string()}})),
            false,
            &[GroupByDefinition {
                field_name: String::from("jobTitle"),
                ..Default::default()
            }],
            &[],
            None,
            None,
        )
        .await
        .expect("relation id filters fold the RLS-restricted target into the filter");
        assert!(
            restricted_relation_id_groups.is_empty(),
            "a restricted target must not answer the relation id filter"
        );
        let restricted_target_records = crate::query::runner::find_many(
            &seeded.state.core_pool,
            &relation_filter_schema,
            "person",
            &crate::query::runner::FindManyArgs {
                filter: Some(json!({"company": {"name": {"eq": "Private Company"}}})),
                first: Some(10),
                selected_field_names: vec![String::from("id")],
                ..Default::default()
            },
            false,
            &[],
        )
        .await
        .expect("findMany relation filters fold the RLS-restricted target into the filter");
        assert!(
            restricted_target_records.records.is_empty(),
            "a restricted target must not answer the findMany relation filter"
        );
        let company_name_field = maps
            .field_metadata_maps
            .by_universal_identifier
            .values()
            .find(|field| field.object_metadata_id == company_object.id && field.name == "name")
            .expect("company name metadata");
        let mut relation_field_permissions = crate::permissions::full_access_records_permissions(
            all_objects.iter().map(|object| object.id),
        );
        relation_field_permissions
            .objects
            .get_mut(&company_object.id.to_string())
            .expect("company field permissions")
            .unreadable_fields
            .push(company_name_field.id.to_string());
        let relation_field_schema = RunnerSchema::build_with_permissions(
            &seeded.workspace_id,
            &all_objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
            relation_field_permissions,
            Some(outsider_user_workspace_id),
        )
        .expect("relation field permissions schema");
        let relation_field_error = group_by(
            &seeded.state.core_pool,
            &relation_field_schema,
            "person",
            Some(&json!({"company": {"name": {"eq": "Private Company"}}})),
            false,
            &[GroupByDefinition {
                field_name: String::from("jobTitle"),
                ..Default::default()
            }],
            &[],
            None,
            None,
        )
        .await
        .expect_err("relation filters reject unreadable target fields");
        assert_eq!(relation_field_error.code(), "PERMISSION_DENIED");

        let objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .filter(|object| object.name_singular != MESSAGE_CHANNEL_ASSOCIATION_OBJECT)
            .cloned()
            .collect::<Vec<_>>();
        let missing_association_schema = RunnerSchema::build(
            &seeded.workspace_id,
            &objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
        )
        .expect("schema without message channel association metadata")
        .with_user_workspace_id(Some(outsider_user_workspace_id));
        let groups_without_association = group_by(
            &seeded.state.core_pool,
            &missing_association_schema,
            MESSAGE_OBJECT,
            None,
            false,
            &[GroupByDefinition {
                field_name: String::from("subject"),
                sub_field_name: None,
                relation_target_field_name: None,
                relation_target_sub_field_name: None,
                granularity: Granularity::None,
                week_start_day: None,
                should_unnest: None,
                time_zone: None,
            }],
            &[],
            None,
            None,
        )
        .await
        .expect("group by with unresolved association metadata");
        assert_eq!(groups_without_association.len(), 1);
        assert_eq!(
            groups_without_association[0].group_key,
            json!([FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED])
        );

        let mut field_maps_without_message_join = maps.field_metadata_maps.clone();
        let message_association = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .find(|object| object.name_singular == MESSAGE_CHANNEL_ASSOCIATION_OBJECT)
            .expect("message association metadata");
        field_maps_without_message_join
            .by_universal_identifier
            .retain(|_, field| {
                field.object_metadata_id != message_association.id || field.name != "message"
            });
        let schema_without_message_join = RunnerSchema::build(
            &seeded.workspace_id,
            &objects,
            &field_maps_without_message_join,
            &maps.index_metadata_maps,
        )
        .expect("schema without message association join column")
        .with_user_workspace_id(Some(outsider_user_workspace_id));
        let groups_without_message_join = group_by(
            &seeded.state.core_pool,
            &schema_without_message_join,
            MESSAGE_OBJECT,
            None,
            false,
            &[GroupByDefinition {
                field_name: String::from("subject"),
                sub_field_name: None,
                relation_target_field_name: None,
                relation_target_sub_field_name: None,
                granularity: Granularity::None,
                week_start_day: None,
                should_unnest: None,
                time_zone: None,
            }],
            &[],
            None,
            None,
        )
        .await
        .expect("group by with unresolved message association join column");
        assert_eq!(groups_without_message_join.len(), 1);
        assert_eq!(
            groups_without_message_join[0].group_key,
            json!([FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED])
        );

        let workspace_schema = WorkspaceSchema::build(&maps);
        let resolver = workspace_schema
            .resolver("messagesGroupBy")
            .expect("messages GroupBy resolver");
        let graphql_group_by = FieldSelection {
            alias: None,
            name: String::from("messagesGroupBy"),
            line: 1,
            column: 1,
            arguments: vec![
                (
                    String::from("groupBy"),
                    json!([{"isDraft": true}, {"subject": true}]),
                ),
                (String::from("includeRecords"), Value::Bool(true)),
                (
                    String::from("orderBy"),
                    json!([{"isDraft": "DescNullsLast"}]),
                ),
                (
                    String::from("orderByForRecords"),
                    json!([{"subject": "DescNullsLast"}]),
                ),
                (String::from("limit"), json!(10)),
                (String::from("offsetForRecords"), json!(0)),
            ],
            selection: vec![
                graphql_field("groupByDimensionValues", Vec::new()),
                graphql_field("totalCount", Vec::new()),
                graphql_field("countUniqueValuesSubject", Vec::new()),
                graphql_field("countNotEmptySubject", Vec::new()),
                graphql_field("maxCreatedAt", Vec::new()),
                graphql_field("countUniqueValuesText", Vec::new()),
                graphql_field(
                    "edges",
                    vec![
                        graphql_field(
                            "node",
                            vec![
                                graphql_field("id", Vec::new()),
                                graphql_field("subject", Vec::new()),
                                graphql_field("text", Vec::new()),
                            ],
                        ),
                        graphql_field("cursor", Vec::new()),
                    ],
                ),
                graphql_field(
                    "pageInfo",
                    vec![
                        graphql_field("hasNextPage", Vec::new()),
                        graphql_field("hasPreviousPage", Vec::new()),
                    ],
                ),
            ],
            spreads: Vec::new(),
            type_condition: None,
        };
        let graphql_groups = crate::query::entry::graphql::group_by_root(
            &seeded.state,
            &workspace_schema,
            &outsider_schema,
            &graphql_group_by,
            resolver,
        )
        .await
        .expect("GraphQL GroupBy visibility query");
        let graphql_groups = graphql_groups.as_array().expect("GroupBy connections");
        assert_eq!(graphql_groups.len(), 2);
        assert_eq!(
            graphql_groups[0]["groupByDimensionValues"],
            json!([true, FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED])
        );
        assert_eq!(graphql_groups[0]["totalCount"], json!(1));
        assert_eq!(
            graphql_groups[0]["countUniqueValuesSubject"],
            json!(1),
            "restricted subject values must collapse into one masked aggregate bucket"
        );
        assert_eq!(graphql_groups[0]["countNotEmptySubject"], json!(1));
        assert!(
            graphql_groups[0]["maxCreatedAt"]
                .as_str()
                .is_some_and(|value| !value.is_empty()),
            "date-kind aggregates must stay available on GroupByConnection"
        );
        assert_eq!(graphql_groups[0]["pageInfo"]["hasNextPage"], json!(false));
        assert_eq!(
            graphql_groups[0]["pageInfo"]["hasPreviousPage"],
            json!(false)
        );
        assert_eq!(
            graphql_groups[0]["edges"][0]["node"]["text"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        let mut view_group_by = graphql_group_by.clone();
        view_group_by.arguments.push((
            String::from("viewId"),
            Value::String(message_view_id.to_string()),
        ));
        let owner_view_groups = crate::query::entry::graphql::group_by_root(
            &seeded.state,
            &workspace_schema,
            &owner_schema,
            &view_group_by,
            resolver,
        )
        .await
        .expect("owner GraphQL GroupBy viewId filters");
        let owner_view_groups = owner_view_groups
            .as_array()
            .expect("owner view GroupBy connections");
        assert_eq!(owner_view_groups.len(), 2);
        assert!(owner_view_groups.iter().any(|group| {
            group["groupByDimensionValues"] == json!([false, "Secret Alpha"])
                && group["totalCount"] == json!(1)
        }));
        let outsider_view_groups = crate::query::entry::graphql::group_by_root(
            &seeded.state,
            &workspace_schema,
            &outsider_schema,
            &view_group_by,
            resolver,
        )
        .await
        .expect("outsider GraphQL GroupBy viewId filters");
        assert!(outsider_view_groups.as_array().is_some_and(Vec::is_empty));

        let mut owner_record_order_group_by = graphql_group_by.clone();
        owner_record_order_group_by
            .arguments
            .iter_mut()
            .find(|(name, _)| name == "groupBy")
            .expect("groupBy argument")
            .1 = json!([{"isDraft": true}]);
        owner_record_order_group_by.arguments.push((
            String::from("filter"),
            json!({"id": {"in": [first_message_id.to_string(), second_message_id.to_string()]}}),
        ));
        let owner_record_order_groups = crate::query::entry::graphql::group_by_root(
            &seeded.state,
            &workspace_schema,
            &owner_schema,
            &owner_record_order_group_by,
            resolver,
        )
        .await
        .expect("owner GroupBy record ordering");
        let owner_record_order_group = owner_record_order_groups
            .as_array()
            .expect("owner record order groups");
        assert_eq!(owner_record_order_group.len(), 1);
        assert_eq!(
            owner_record_order_group[0]["edges"][0]["node"]["subject"],
            json!("Secret Zulu")
        );
        assert_eq!(
            owner_record_order_group[0]["edges"][1]["node"]["subject"],
            json!("Secret Alpha")
        );
        let private_draft_group = graphql_groups
            .iter()
            .find(|group| {
                group["groupByDimensionValues"]
                    == json!([false, FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED])
            })
            .expect("private draft group");
        assert_eq!(private_draft_group["totalCount"], json!(3));
        assert_eq!(
            private_draft_group["countUniqueValuesSubject"],
            json!(1),
            "two distinct restricted subjects must aggregate as a single masked value"
        );
        let private_record_ids = private_draft_group["edges"]
            .as_array()
            .expect("private records")
            .iter()
            .map(|edge| edge["node"]["id"].as_str().expect("record id"))
            .collect::<Vec<_>>();
        assert_eq!(private_record_ids.len(), 3);
        assert!(private_record_ids.windows(2).all(|pair| pair[0] < pair[1]));

        let mut offset_graphql_group_by = graphql_group_by.clone();
        offset_graphql_group_by
            .arguments
            .iter_mut()
            .find(|(name, _)| name == "offsetForRecords")
            .expect("records offset argument")
            .1 = json!(1);
        let offset_graphql_groups = crate::query::entry::graphql::group_by_root(
            &seeded.state,
            &workspace_schema,
            &outsider_schema,
            &offset_graphql_group_by,
            resolver,
        )
        .await
        .expect("GraphQL GroupBy records offset query");
        let offset_graphql_groups = offset_graphql_groups
            .as_array()
            .expect("offset GroupBy connections");
        assert!(offset_graphql_groups[0]["edges"]
            .as_array()
            .is_some_and(Vec::is_empty));
        assert_eq!(offset_graphql_groups[1]["totalCount"], json!(3));
        assert_eq!(
            offset_graphql_groups[1]["edges"].as_array().map(Vec::len),
            Some(2)
        );

        let attachment = owner_schema.object(ATTACHMENT_OBJECT).expect("attachment");
        let attachment_id = Uuid::new_v4();
        let attachment_sql = format!(
            "INSERT INTO {}.{} (\"id\", \"name\", \"targetMessageId\") VALUES ($1, $2, $3)",
            quoted_identifier(&attachment.shape.schema_name).expect("attachment schema"),
            quoted_identifier(&attachment.shape.table_name).expect("attachment table")
        );
        sqlx::query(sqlx::AssertSqlSafe(attachment_sql))
            .bind(attachment_id)
            .bind("secret-attachment.pdf")
            .bind(first_message_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("insert visibility test attachment");
        assert_eq!(
            masked_attachment_name(&seeded.state.core_pool, &owner_schema, attachment_id).await,
            json!("secret-attachment.pdf")
        );
        assert_eq!(
            masked_attachment_name(&seeded.state.core_pool, &outsider_schema, attachment_id).await,
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(
            masked_attachment_name(&seeded.state.core_pool, &application_schema, attachment_id)
                .await,
            json!("secret-attachment.pdf")
        );
        let mut search_parameters = Map::new();
        let attachment_search_select = crate::query::runner::search::search_select_list(
            missing_association_schema
                .object(ATTACHMENT_OBJECT)
                .expect("attachment search model"),
            &missing_association_schema,
            ATTACHMENT_OBJECT,
            true,
            &mut search_parameters,
        )
        .expect("attachment search select list");
        search_parameters.insert(
            String::from("searchTerms"),
            Value::String(String::from("file")),
        );
        search_parameters.insert(
            String::from("searchTermsOr"),
            Value::String(String::from("file")),
        );
        search_parameters.insert(
            String::from("visibilityTestAttachmentId"),
            Value::String(attachment_id.to_string()),
        );
        let attachment_search_sql = format!(
            "SELECT {attachment_search_select} FROM {}.{} AS \"attachment\" \
             WHERE \"attachment\".\"id\" = :visibilityTestAttachmentId::uuid",
            quoted_identifier(&attachment.shape.schema_name).expect("attachment schema"),
            quoted_identifier(&attachment.shape.table_name).expect("attachment table")
        );
        let attachment_search_rows = select_rows(
            &seeded.state.core_pool,
            &attachment_search_sql,
            &search_parameters,
        )
        .await
        .expect("execute attachment search projection without association metadata");
        assert_eq!(
            attachment_search_rows[0].get("name"),
            Some(&json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED))
        );
        let owner_attachment_one = find_one(
            &seeded.state.core_pool,
            &owner_schema,
            ATTACHMENT_OBJECT,
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": attachment_id.to_string()}})),
                selected_field_names: vec![String::from("name"), String::from("targetMessage")],
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("owner find one attachment with relation column")
        .expect("owner attachment record");
        assert_eq!(owner_attachment_one["name"], json!("secret-attachment.pdf"));
        assert_eq!(
            owner_attachment_one["targetMessage"],
            json!(first_message_id.to_string())
        );
        assert!(owner_attachment_one.get("id").is_none());
        let attachment_one = find_one(
            &seeded.state.core_pool,
            &outsider_schema,
            ATTACHMENT_OBJECT,
            &FindOneArgs {
                filter: Some(json!({"id": {"eq": attachment_id.to_string()}})),
                selected_field_names: vec![String::from("name"), String::from("targetMessage")],
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("find one attachment with relation column")
        .expect("attachment record");
        assert_eq!(
            attachment_one["name"],
            json!(FIELD_RESTRICTED_ADDITIONAL_PERMISSIONS_REQUIRED)
        );
        assert_eq!(
            attachment_one["targetMessage"],
            json!(first_message_id.to_string())
        );
        assert!(attachment_one.get("id").is_none());

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn group_by_relation_dimension_masks_channel_restricted_target_field() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("channel visibility tests require the isolated workspace test database");

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded relation group-by workspace");
        let owner_user_workspace_id = Uuid::new_v4();
        let outsider_user_workspace_id = Uuid::new_v4();
        let owner_schema = test_support::runner_schema(&seeded)
            .await
            .with_user_workspace_id(Some(owner_user_workspace_id));
        let outsider_schema = test_support::runner_schema(&seeded)
            .await
            .with_user_workspace_id(Some(outsider_user_workspace_id));
        let channel_id = insert_message_channel(
            &seeded.state.core_pool,
            seeded.workspace_id,
            owner_user_workspace_id,
            None,
        )
        .await;
        let message_id = insert_message(
            &seeded.state.core_pool,
            &owner_schema,
            "Relation group subject",
            "Relation group body",
            false,
        )
        .await;
        associate_message(
            &seeded.state.core_pool,
            &owner_schema,
            message_id,
            channel_id,
        )
        .await;

        let maps = load_workspace_flat_maps(&seeded.state.core_pool, seeded.workspace_id)
            .await
            .expect("load flat maps for relation group-by");
        let workspace_schema = WorkspaceSchema::build(&maps);
        let resolver = workspace_schema
            .resolver("messageChannelMessageAssociationsGroupBy")
            .expect("association GroupBy resolver");
        let group_by = FieldSelection {
            alias: None,
            name: String::from("messageChannelMessageAssociationsGroupBy"),
            line: 1,
            column: 1,
            arguments: vec![
                (
                    String::from("groupBy"),
                    json!([{"message": {"subject": true}}]),
                ),
                (String::from("includeRecords"), Value::Bool(true)),
            ],
            selection: vec![
                graphql_field("groupByDimensionValues", Vec::new()),
                graphql_field("totalCount", Vec::new()),
                graphql_field(
                    "edges",
                    vec![graphql_field("node", vec![graphql_field("id", Vec::new())])],
                ),
                graphql_field("pageInfo", vec![graphql_field("startCursor", Vec::new())]),
            ],
            spreads: Vec::new(),
            type_condition: None,
        };

        let owner_groups = crate::query::entry::graphql::group_by_root(
            &seeded.state,
            &workspace_schema,
            &owner_schema,
            &group_by,
            resolver,
        )
        .await
        .expect("owner relation GroupBy query");
        let owner_groups = owner_groups.as_array().expect("owner GroupBy connections");
        assert_eq!(owner_groups.len(), 1, "one relation subject per group");
        assert_eq!(
            owner_groups[0]["groupByDimensionValues"],
            json!(["Relation group subject"]),
            "the channel owner must group associations by the real relation subject"
        );
        assert_eq!(owner_groups[0]["totalCount"], json!(1));
        assert!(owner_groups[0]["edges"][0]["node"]["id"]
            .as_str()
            .is_some_and(|value| !value.is_empty()));
        assert!(
            owner_groups[0]["pageInfo"]["startCursor"]
                .as_str()
                .is_some_and(|value| !value.is_empty()),
            "cursors must be derived from the record order"
        );

        let outsider_groups = crate::query::entry::graphql::group_by_root(
            &seeded.state,
            &workspace_schema,
            &outsider_schema,
            &group_by,
            resolver,
        )
        .await
        .expect("outsider relation GroupBy query");
        let outsider_groups = outsider_groups
            .as_array()
            .expect("outsider GroupBy connections");
        let outsider_dimension = outsider_groups
            .iter()
            .filter_map(|group| group["groupByDimensionValues"].as_array())
            .flatten()
            .cloned()
            .collect::<Vec<_>>();
        assert!(
            !outsider_dimension.contains(&json!("Relation group subject")),
            "relation group keys must not leak a channel-restricted subject: {outsider_dimension:?}"
        );

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn group_by_unnest_pages_each_array_dimension_from_ranked_rows() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("GroupBy unnest test requires an isolated workspace database");
        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded GroupBy array workspace");
        let schema = test_support::runner_schema(&seeded).await;
        let thread = schema
            .object("agentChatThread")
            .expect("agent chat thread model");
        let table = format!(
            "{}.{}",
            quoted_identifier(&thread.shape.schema_name).expect("thread schema"),
            quoted_identifier(&thread.shape.table_name).expect("thread table")
        );
        let insert_sql =
            format!("INSERT INTO {table} (\"id\", \"writerWorkspaceMemberIds\") VALUES ($1, $2)");
        for values in [
            Vec::<String>::new(),
            vec![String::from("member-a"), String::from("member-b")],
        ] {
            sqlx::query(sqlx::AssertSqlSafe(insert_sql.clone()))
                .bind(Uuid::new_v4())
                .bind(values)
                .execute(&seeded.state.core_pool)
                .await
                .expect("insert GroupBy array fixture");
        }

        let groups = group_by(
            &seeded.state.core_pool,
            &schema,
            "agentChatThread",
            None,
            false,
            &[GroupByDefinition {
                field_name: String::from("writerWorkspaceMemberIds"),
                should_unnest: Some(true),
                ..Default::default()
            }],
            &[],
            None,
            None,
        )
        .await
        .expect("group by unnest array values");
        let keys = groups
            .iter()
            .map(|group| group.group_key.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            keys,
            vec![json!(["member-a"]), json!(["member-b"]), json!([null])]
        );
        assert!(groups.iter().all(|group| {
            group
                .values
                .iter()
                .any(|(name, count)| name == "totalCount" && count == &json!(1))
        }));

        test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn restricted_field_filters_cannot_reveal_group_counts() {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .expect("channel visibility tests require the isolated workspace test database");

        let _guard = test_support::DB_TEST_LOCK.lock().await;
        let seeded = test_support::seeded_workspace(&url)
            .await
            .expect("seeded filter oracle workspace");
        let owner_user_workspace_id = Uuid::new_v4();
        let outsider_user_workspace_id = Uuid::new_v4();
        let owner_schema = test_support::runner_schema(&seeded)
            .await
            .with_user_workspace_id(Some(owner_user_workspace_id));
        let outsider_schema = test_support::runner_schema(&seeded)
            .await
            .with_user_workspace_id(Some(outsider_user_workspace_id));
        let channel_id = insert_message_channel(
            &seeded.state.core_pool,
            seeded.workspace_id,
            owner_user_workspace_id,
            None,
        )
        .await;
        let secret_message_id = insert_message(
            &seeded.state.core_pool,
            &owner_schema,
            "Oracle Secret Subject",
            "Oracle private body",
            false,
        )
        .await;
        let other_message_id = insert_message(
            &seeded.state.core_pool,
            &owner_schema,
            "Oracle Other Subject",
            "Oracle second body",
            false,
        )
        .await;
        associate_message(
            &seeded.state.core_pool,
            &owner_schema,
            secret_message_id,
            channel_id,
        )
        .await;
        associate_message(
            &seeded.state.core_pool,
            &owner_schema,
            other_message_id,
            channel_id,
        )
        .await;

        let maps = load_workspace_flat_maps(&seeded.state.core_pool, seeded.workspace_id)
            .await
            .expect("load flat maps for filter oracle workspace");
        let workspace_schema = WorkspaceSchema::build(&maps);

        let owner_groups = groups_by_subject(
            &seeded,
            &workspace_schema,
            &owner_schema,
            "Oracle Secret Subject",
        )
        .await;
        assert_eq!(
            owner_groups
                .iter()
                .filter_map(|group| group["totalCount"].as_i64())
                .sum::<i64>(),
            1,
            "the channel owner must be able to count messages by their real subject"
        );

        let outsider_correct = groups_by_subject(
            &seeded,
            &workspace_schema,
            &outsider_schema,
            "Oracle Secret Subject",
        )
        .await;
        let outsider_wrong = groups_by_subject(
            &seeded,
            &workspace_schema,
            &outsider_schema,
            "Oracle Never Used Subject",
        )
        .await;

        assert_eq!(
            outsider_correct, outsider_wrong,
            "a restricted-field filter must not separate a correct guess from a wrong one"
        );

        assert!(
            outsider_correct.is_empty(),
            "restricted subjects must match no group for an outsider: {outsider_correct:?}"
        );

        let outsider_hidden = find_one(
            &seeded.state.core_pool,
            &outsider_schema,
            MESSAGE_OBJECT,
            &FindOneArgs {
                filter: Some(json!({"subject": {"eq": "Oracle Secret Subject"}})),
                selected_field_names: vec![String::from("id")],
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("outsider find one filtered by restricted subject");
        assert!(
            outsider_hidden.is_none(),
            "the read path must not resolve a record through a restricted subject either"
        );
        let owner_found = find_one(
            &seeded.state.core_pool,
            &owner_schema,
            MESSAGE_OBJECT,
            &FindOneArgs {
                filter: Some(json!({"subject": {"eq": "Oracle Secret Subject"}})),
                selected_field_names: vec![String::from("id")],
                ..Default::default()
            },
            &[],
        )
        .await
        .expect("owner find one filtered by subject")
        .expect("owner resolves the record by subject");
        assert_eq!(owner_found["id"], json!(secret_message_id.to_string()));

        let outsider_total = run_aggregate(
            &seeded.state.core_pool,
            &outsider_schema,
            MESSAGE_OBJECT,
            Some(&json!({"subject": {"eq": "Oracle Secret Subject"}})),
            false,
            &[Aggregate {
                operation: AggregateOperation::TotalCount,
                field_name: None,
                sub_field_name: None,
            }],
        )
        .await
        .expect("outsider aggregate filtered by restricted subject");
        assert!(
            outsider_total
                .iter()
                .any(|aggregate| aggregate.name == "totalCount" && aggregate.value == json!(0)),
            "an outsider cannot count messages by a restricted subject: {outsider_total:?}"
        );
        let owner_total = run_aggregate(
            &seeded.state.core_pool,
            &owner_schema,
            MESSAGE_OBJECT,
            Some(&json!({"subject": {"eq": "Oracle Secret Subject"}})),
            false,
            &[Aggregate {
                operation: AggregateOperation::TotalCount,
                field_name: None,
                sub_field_name: None,
            }],
        )
        .await
        .expect("owner aggregate filtered by subject");
        assert!(
            owner_total
                .iter()
                .any(|aggregate| aggregate.name == "totalCount" && aggregate.value == json!(1)),
            "the owner can still count messages by subject: {owner_total:?}"
        );

        test_support::drop_workspace(&seeded).await;
    }
}
