use std::collections::HashMap;
use std::collections::HashSet;

use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use uuid::Uuid;

use super::constants::broadcast_property_keys_for_gated_entity;
use super::constants::is_view_child_metadata_name;
use super::constants::required_permission_flag_for_entity;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataEventType {
    Created,
    Updated,
    Deleted,
}

impl MetadataEventType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Updated => "updated",
            Self::Deleted => "deleted",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "created" => Some(Self::Created),
            "updated" => Some(Self::Updated),
            "deleted" => Some(Self::Deleted),
            _ => None,
        }
    }
}

pub fn compute_metadata_event_name(metadata_name: &str, event_type: MetadataEventType) -> String {
    format!("metadata.{metadata_name}.{}", event_type.as_str())
}

const METADATA_BOOKKEEPING_KEYS: &[&str] = &["__typename", "createdAt", "updatedAt", "deletedAt"];

#[derive(Debug, Clone, PartialEq)]
pub struct MetadataBroadcastEvent {
    pub event_type: MetadataEventType,
    pub record_id: String,
    pub properties: Value,
}

impl MetadataBroadcastEvent {
    pub fn new(
        event_type: MetadataEventType,
        record_id: impl Into<String>,
        properties: Value,
    ) -> Self {
        Self {
            event_type,
            record_id: record_id.into(),
            properties,
        }
    }
}

pub fn metadata_update_diff(before: &Value, after: &Value) -> (Vec<Value>, Value) {
    let mut keys = before
        .as_object()
        .map(|object| object.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    if let Some(after) = after.as_object() {
        keys.extend(after.keys().cloned());
    }
    keys.sort();
    keys.dedup();

    let mut updated_fields = Vec::new();
    let mut diff = Map::new();

    for key in keys {
        if METADATA_BOOKKEEPING_KEYS.contains(&key.as_str()) {
            continue;
        }
        let old = before.get(&key).unwrap_or(&Value::Null);
        let new = after.get(&key).unwrap_or(&Value::Null);
        if old == new {
            continue;
        }
        updated_fields.push(Value::String(key.clone()));
        diff.insert(key, json!({ "before": old, "after": new }));
    }

    (updated_fields, Value::Object(diff))
}

pub fn with_metadata_update_diff(event: &MetadataBroadcastEvent) -> MetadataBroadcastEvent {
    let Some(properties) = event.properties.as_object() else {
        return event.clone();
    };
    let authored_diff = properties.get("diff").is_some_and(|diff| !diff.is_null());

    if event.event_type != MetadataEventType::Updated || authored_diff {
        return event.clone();
    }
    let Some(before) = properties.get("before").filter(|record| !record.is_null()) else {
        return event.clone();
    };
    let Some(after) = properties.get("after").filter(|record| !record.is_null()) else {
        return event.clone();
    };

    let (updated_fields, diff) = metadata_update_diff(before, after);
    let mut enriched = Map::new();
    enriched.insert(String::from("updatedFields"), Value::Array(updated_fields));
    enriched.insert(String::from("diff"), diff);
    for (key, value) in properties {
        if key != "updatedFields" && key != "diff" {
            enriched.insert(key.clone(), value.clone());
        }
    }

    MetadataBroadcastEvent {
        event_type: event.event_type,
        record_id: event.record_id.clone(),
        properties: Value::Object(enriched),
    }
}

#[derive(Debug, Clone, Default)]
pub struct MetadataBroadcastContext<'a> {
    parent_views: Option<&'a HashMap<String, Value>>,
    parent_workflows: Option<&'a HashMap<String, Value>>,
    morph_relation_heads: Option<&'a HashMap<String, Value>>,
}

impl<'a> MetadataBroadcastContext<'a> {
    pub fn workspace_wide() -> Self {
        Self::default()
    }

    pub fn for_metadata_name(
        metadata_name: &str,
        parent_views: &'a HashMap<String, Value>,
        parent_workflows: &'a HashMap<String, Value>,
        morph_relation_heads: &'a HashMap<String, Value>,
    ) -> Self {
        Self {
            parent_views: is_view_child_metadata_name(metadata_name).then_some(parent_views),
            parent_workflows: (metadata_name == "workflowVersion").then_some(parent_workflows),
            morph_relation_heads: (metadata_name == "fieldMetadata")
                .then_some(morph_relation_heads),
        }
    }

    pub fn with_parent_views(mut self, parent_views: Option<&'a HashMap<String, Value>>) -> Self {
        self.parent_views = parent_views;
        self
    }

    pub fn with_parent_workflows(
        mut self,
        parent_workflows: Option<&'a HashMap<String, Value>>,
    ) -> Self {
        self.parent_workflows = parent_workflows;
        self
    }

    pub fn with_morph_relation_heads(
        mut self,
        morph_relation_heads: Option<&'a HashMap<String, Value>>,
    ) -> Self {
        self.morph_relation_heads = morph_relation_heads;
        self
    }

    pub fn parent_views(&self) -> Option<&'a HashMap<String, Value>> {
        self.parent_views
    }

    pub fn parent_workflows(&self) -> Option<&'a HashMap<String, Value>> {
        self.parent_workflows
    }

    pub fn morph_relation_heads(&self) -> Option<&'a HashMap<String, Value>> {
        self.morph_relation_heads
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BroadcastEvent {
    pub event_type: MetadataEventType,
    pub entity_name: String,
    pub record_id: String,
    pub properties: Value,
    pub updated_collection_hash: Option<String>,
    pub recipient_user_workspace_ids: Option<Vec<Uuid>>,
    pub excluded_user_workspace_ids: Option<Vec<Uuid>>,
    pub required_permission_flag: Option<&'static str>,
}

impl BroadcastEvent {
    pub fn may_reach(
        &self,
        is_scoped_to_its_user: bool,
        user_workspace_id: Option<Uuid>,
        acl: &PermissionFlagAcl,
    ) -> bool {
        if let Some(permission_flag) = self.required_permission_flag {
            let is_stream_allowed = is_scoped_to_its_user
                && user_workspace_id.is_some_and(|id| acl.allows(permission_flag, id));
            if !is_stream_allowed {
                return false;
            }
        }

        if user_workspace_id.is_some_and(|id| {
            self.excluded_user_workspace_ids
                .as_ref()
                .is_some_and(|excluded| excluded.contains(&id))
        }) {
            return false;
        }

        match self.recipient_user_workspace_ids.as_ref() {
            Some(recipients) => user_workspace_id.is_some_and(|id| recipients.contains(&id)),
            None => true,
        }
    }
}

pub fn resolve_broadcast_events(
    metadata_name: &str,
    events: &[MetadataBroadcastEvent],
    context: &MetadataBroadcastContext<'_>,
    updated_collection_hash: Option<&str>,
) -> Vec<BroadcastEvent> {
    let events = match context.morph_relation_heads {
        Some(heads) if metadata_name == "fieldMetadata" => {
            filter_morph_relation_duplicate_field_events(events, heads)
        }
        _ => events.to_vec(),
    };

    events
        .iter()
        .map(|event| {
            resolve_broadcast_event(metadata_name, event, context, updated_collection_hash)
        })
        .collect()
}

pub fn resolve_broadcast_events_with_access_evictions(
    metadata_name: &str,
    events: &[MetadataBroadcastEvent],
    context: &MetadataBroadcastContext<'_>,
    updated_collection_hash: Option<&str>,
) -> Vec<BroadcastEvent> {
    let events = match context.morph_relation_heads {
        Some(heads) if metadata_name == "fieldMetadata" => {
            filter_morph_relation_duplicate_field_events(events, heads)
        }
        _ => events.to_vec(),
    };
    let mut resolved = Vec::with_capacity(events.len());

    for event in &events {
        let broadcast_event =
            resolve_broadcast_event(metadata_name, event, context, updated_collection_hash);
        resolved.push(broadcast_event.clone());

        if event.event_type != MetadataEventType::Updated {
            continue;
        }

        let Some(before) = event
            .properties
            .get("before")
            .filter(|record| !record.is_null())
        else {
            continue;
        };
        let recipients_before =
            resolve_recipient_user_workspace_ids(metadata_name, Some(before), context);
        let Some(audience) = recipients_who_lost_access(
            recipients_before,
            broadcast_event.recipient_user_workspace_ids.clone(),
        ) else {
            continue;
        };

        let before = broadcast_event
            .properties
            .get("before")
            .cloned()
            .unwrap_or(Value::Null);
        resolved.push(BroadcastEvent {
            event_type: MetadataEventType::Deleted,
            entity_name: broadcast_event.entity_name,
            record_id: broadcast_event.record_id,
            properties: json!({"before": before}),
            updated_collection_hash: broadcast_event.updated_collection_hash,
            recipient_user_workspace_ids: audience.recipient_user_workspace_ids,
            excluded_user_workspace_ids: audience.excluded_user_workspace_ids,
            required_permission_flag: broadcast_event.required_permission_flag,
        });
    }

    resolved
}

fn resolve_broadcast_event(
    metadata_name: &str,
    event: &MetadataBroadcastEvent,
    context: &MetadataBroadcastContext<'_>,
    updated_collection_hash: Option<&str>,
) -> BroadcastEvent {
    let record = broadcast_event_record(event.event_type, &event.properties);

    BroadcastEvent {
        event_type: event.event_type,
        entity_name: String::from(metadata_name),
        record_id: event.record_id.clone(),
        properties: pick_broadcast_event_properties(metadata_name, &event.properties),
        updated_collection_hash: updated_collection_hash.map(str::to_string),
        recipient_user_workspace_ids: resolve_recipient_user_workspace_ids(
            metadata_name,
            record,
            context,
        ),
        excluded_user_workspace_ids: None,
        required_permission_flag: required_permission_flag_for_entity(metadata_name),
    }
}

struct AccessEvictionAudience {
    recipient_user_workspace_ids: Option<Vec<Uuid>>,
    excluded_user_workspace_ids: Option<Vec<Uuid>>,
}

fn recipients_who_lost_access(
    before: Option<Vec<Uuid>>,
    after: Option<Vec<Uuid>>,
) -> Option<AccessEvictionAudience> {
    let after = after?;
    let Some(before) = before else {
        return Some(AccessEvictionAudience {
            recipient_user_workspace_ids: None,
            excluded_user_workspace_ids: Some(after),
        });
    };

    let after = after.into_iter().collect::<HashSet<_>>();
    let lost = before
        .into_iter()
        .filter(|recipient| !after.contains(recipient))
        .collect::<Vec<_>>();

    (!lost.is_empty()).then_some(AccessEvictionAudience {
        recipient_user_workspace_ids: Some(lost),
        excluded_user_workspace_ids: None,
    })
}

fn broadcast_event_record(event_type: MetadataEventType, properties: &Value) -> Option<&Value> {
    match event_type {
        MetadataEventType::Deleted => properties.get("before"),
        MetadataEventType::Created | MetadataEventType::Updated => properties.get("after"),
    }
}

pub fn pick_broadcast_event_properties(entity_name: &str, properties: &Value) -> Value {
    let Some(property_keys) = broadcast_property_keys_for_gated_entity(entity_name) else {
        return properties.clone();
    };

    let mut picked = Map::new();
    if let Some(updated_fields) = properties.get("updatedFields") {
        picked.insert(String::from("updatedFields"), updated_fields.clone());
    }
    for key in ["before", "after"] {
        let Some(record) = properties.get(key).filter(|record| !record.is_null()) else {
            continue;
        };
        picked.insert(
            String::from(key),
            pick_record_properties(record, property_keys),
        );
    }

    Value::Object(picked)
}

fn pick_record_properties(record: &Value, property_keys: &[&str]) -> Value {
    let mut picked = Map::new();
    for key in property_keys {
        if let Some(value) = record.get(key) {
            picked.insert((*key).to_string(), value.clone());
        }
    }
    Value::Object(picked)
}

pub fn resolve_recipient_user_workspace_ids(
    metadata_name: &str,
    record: Option<&Value>,
    context: &MetadataBroadcastContext<'_>,
) -> Option<Vec<Uuid>> {
    if let Some(parent_views) = context.parent_views {
        return match non_empty_string(record, "viewId")
            .and_then(|view_id| parent_views.get(view_id))
        {
            Some(view) => view_recipient_user_workspace_ids(view),
            None => Some(Vec::new()),
        };
    }

    let record = record.filter(|record| !record.is_null());

    match metadata_name {
        "view" => match record {
            Some(record) => view_recipient_user_workspace_ids(record),
            None => Some(Vec::new()),
        },
        "navigationMenuItem" => record
            .and_then(|record| non_empty_string(Some(record), "userWorkspaceId"))
            .map(user_workspace_id_recipients),
        "workflow" => match record {
            Some(record) => workflow_recipient_user_workspace_ids(record),
            None => None,
        },
        "workflowVersion" => {
            let core_workflow_id = non_empty_string(record, "coreWorkflowId");
            let parent_workflows = context.parent_workflows;
            let (Some(core_workflow_id), Some(parent_workflows)) =
                (core_workflow_id, parent_workflows)
            else {
                return None;
            };
            match parent_workflows.get(core_workflow_id) {
                Some(parent) => workflow_recipient_user_workspace_ids(parent),
                None => Some(Vec::new()),
            }
        }
        _ => None,
    }
}

fn view_recipient_user_workspace_ids(view: &Value) -> Option<Vec<Uuid>> {
    let visibility = effective_view_visibility(view).and_then(Value::as_str);
    if visibility == Some("WORKSPACE") {
        return None;
    }
    if visibility == Some("UNLISTED") {
        if let Some(created_by) = non_empty_string(Some(view), "createdByUserWorkspaceId") {
            return Some(user_workspace_id_recipients(created_by));
        }
    }
    Some(Vec::new())
}

fn workflow_recipient_user_workspace_ids(workflow: &Value) -> Option<Vec<Uuid>> {
    if non_empty_string(Some(workflow), "visibility") != Some("PRIVATE") {
        return None;
    }
    match non_empty_string(Some(workflow), "createdByUserWorkspaceId") {
        Some(created_by) => Some(user_workspace_id_recipients(created_by)),
        None => Some(Vec::new()),
    }
}

fn user_workspace_id_recipients(user_workspace_id: &str) -> Vec<Uuid> {
    Uuid::parse_str(user_workspace_id)
        .ok()
        .into_iter()
        .collect()
}

fn non_empty_string<'a>(record: Option<&'a Value>, key: &str) -> Option<&'a str> {
    record?
        .get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
}

fn effective_view_visibility(view: &Value) -> Option<&Value> {
    let overrides = view.get("overrides").and_then(Value::as_object);
    if let Some(overrides) = overrides {
        let owner = view
            .get("applicationUniversalIdentifier")
            .and_then(Value::as_str);
        if let Some(visibility) = authored_override_visibility(overrides, owner) {
            return Some(visibility);
        }
    }
    view.get("visibility")
}

fn authored_override_visibility<'a>(
    overrides: &'a Map<String, Value>,
    owner: Option<&str>,
) -> Option<&'a Value> {
    if let Some(visibility) = overrides.get("visibility") {
        return Some(visibility);
    }
    let non_owner = overrides
        .iter()
        .filter(|(key, _)| owner != Some(key.as_str()))
        .filter_map(|(_, entry)| entry.get("visibility"));
    let owned = overrides
        .iter()
        .filter(|(key, _)| owner == Some(key.as_str()))
        .filter_map(|(_, entry)| entry.get("visibility"));

    non_owner.chain(owned).next()
}

pub fn filter_morph_relation_duplicate_field_events(
    events: &[MetadataBroadcastEvent],
    morph_relation_heads: &HashMap<String, Value>,
) -> Vec<MetadataBroadcastEvent> {
    let events_without_targets = events
        .iter()
        .filter(|event| morph_relation_target(event).is_none())
        .cloned()
        .collect::<Vec<_>>();

    let record_ids = events_without_targets
        .iter()
        .map(|event| event.record_id.as_str())
        .collect::<HashSet<_>>();

    let mut heads: Vec<(String, Value)> = Vec::new();
    for event in events {
        let Some(morph_id) = morph_relation_target(event) else {
            continue;
        };
        let Some(head) = morph_relation_heads.get(morph_id) else {
            continue;
        };
        let Some(head_id) = head.get("id").and_then(Value::as_str) else {
            continue;
        };
        if record_ids.contains(head_id) {
            continue;
        }
        match heads.iter_mut().find(|(known, _)| known == head_id) {
            Some(entry) => entry.1 = head.clone(),
            None => heads.push((head_id.to_string(), head.clone())),
        }
    }

    let head_events = heads
        .into_iter()
        .map(|(head_id, head)| MetadataBroadcastEvent {
            event_type: MetadataEventType::Updated,
            record_id: head_id,
            properties: json!({
                "updatedFields": [],
                "diff": {},
                "before": head,
                "after": head,
            }),
        })
        .collect::<Vec<_>>();

    events_without_targets
        .into_iter()
        .chain(head_events)
        .collect()
}

fn morph_relation_target(event: &MetadataBroadcastEvent) -> Option<&str> {
    let record = match event.event_type {
        MetadataEventType::Deleted => event.properties.get("before"),
        MetadataEventType::Created | MetadataEventType::Updated => event.properties.get("after"),
    }?;
    if record.get("type").and_then(Value::as_str) != Some("MORPH_RELATION") {
        return None;
    }
    let morph_id = record.get("morphId").and_then(Value::as_str)?;
    if morph_id.is_empty() {
        return None;
    }
    let is_head = record
        .get("universalIdentifier")
        .and_then(Value::as_str)
        .is_some_and(|universal_identifier| universal_identifier == morph_id);
    (!is_head).then_some(morph_id)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PermissionFlagAcl {
    allowed_principal_ids: HashMap<String, HashSet<Uuid>>,
}

impl PermissionFlagAcl {
    pub fn new(entries: impl IntoIterator<Item = (String, HashSet<Uuid>)>) -> Self {
        Self {
            allowed_principal_ids: entries.into_iter().collect(),
        }
    }

    pub fn allows(&self, permission_flag: &str, principal_id: Uuid) -> bool {
        self.allowed_principal_ids
            .get(permission_flag)
            .is_some_and(|ids| ids.contains(&principal_id))
    }

    pub fn is_empty(&self) -> bool {
        self.allowed_principal_ids.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(
        event_type: MetadataEventType,
        record_id: &str,
        properties: Value,
    ) -> MetadataBroadcastEvent {
        MetadataBroadcastEvent::new(event_type, record_id, properties)
    }

    fn broadcast_event(
        recipients: Option<Vec<Uuid>>,
        required_permission_flag: Option<&'static str>,
    ) -> BroadcastEvent {
        BroadcastEvent {
            event_type: MetadataEventType::Updated,
            entity_name: String::from("workflow"),
            record_id: String::from("workflow-1"),
            properties: json!({"id": "workflow-1"}),
            updated_collection_hash: None,
            recipient_user_workspace_ids: recipients,
            excluded_user_workspace_ids: None,
            required_permission_flag,
        }
    }

    fn acl_with(flag: &str, user_workspace_id: Uuid) -> PermissionFlagAcl {
        PermissionFlagAcl::new([(flag.to_string(), [user_workspace_id].into_iter().collect())])
    }

    #[test]
    fn gated_workflow_properties_keep_only_the_broadcast_keys() {
        let properties = json!({
            "updatedFields": ["name", "status"],
            "before": {"id": "workflow-1", "name": "Old", "status": "ACTIVE"},
            "after": {"id": "workflow-1", "name": "New", "status": "INACTIVE"},
            "diff": {"name": {"before": "Old", "after": "New"}}
        });
        assert_eq!(
            pick_broadcast_event_properties("workflow", &properties),
            json!({
                "updatedFields": ["name", "status"],
                "before": {"id": "workflow-1"},
                "after": {"id": "workflow-1"}
            })
        );
        assert_eq!(
            pick_broadcast_event_properties(
                "workflowVersion",
                &json!({
                    "before": null,
                    "after": {"id": "version-1", "coreWorkflowId": "workflow-1", "name": "v1"}
                })
            ),
            json!({"after": {"id": "version-1", "coreWorkflowId": "workflow-1"}})
        );
        let untouched =
            json!({"before": {"labelSingular": "Task"}, "after": {"labelSingular": "Todo"}});
        assert_eq!(
            pick_broadcast_event_properties("objectMetadata", &untouched),
            untouched
        );
    }

    #[test]
    fn private_workflow_events_reach_only_the_creator() {
        let creator = Uuid::new_v4();
        let context = MetadataBroadcastContext::workspace_wide();
        let events = vec![event(
            MetadataEventType::Updated,
            "workflow-1",
            json!({
                "after": {
                    "id": "workflow-1",
                    "visibility": "PRIVATE",
                    "createdByUserWorkspaceId": creator.to_string()
                }
            }),
        )];
        let resolved = resolve_broadcast_events("workflow", &events, &context, None);
        assert_eq!(
            resolved[0].recipient_user_workspace_ids,
            Some(vec![creator])
        );
        assert_eq!(resolved[0].required_permission_flag, Some("WORKFLOWS"));
        assert_eq!(
            resolved[0].properties,
            json!({"after": {"id": "workflow-1"}})
        );

        let shared = vec![event(
            MetadataEventType::Updated,
            "workflow-2",
            json!({"after": {"id": "workflow-2", "visibility": "WORKSPACE"}}),
        )];
        assert_eq!(
            resolve_broadcast_events("workflow", &shared, &context, None)[0]
                .recipient_user_workspace_ids,
            None
        );

        let ownerless = vec![event(
            MetadataEventType::Created,
            "workflow-3",
            json!({"after": {"id": "workflow-3", "visibility": "PRIVATE"}}),
        )];
        assert_eq!(
            resolve_broadcast_events("workflow", &ownerless, &context, None)[0]
                .recipient_user_workspace_ids,
            Some(Vec::new())
        );
    }

    #[test]
    fn deleted_records_resolve_recipients_from_the_before_image() {
        let creator = Uuid::new_v4();
        let events = vec![event(
            MetadataEventType::Deleted,
            "workflow-1",
            json!({
                "before": {"id": "workflow-1", "visibility": "PRIVATE", "createdByUserWorkspaceId": creator.to_string()},
                "after": null
            }),
        )];
        let resolved = resolve_broadcast_events(
            "workflow",
            &events,
            &MetadataBroadcastContext::workspace_wide(),
            None,
        );
        assert_eq!(
            resolved[0].recipient_user_workspace_ids,
            Some(vec![creator])
        );
    }

    #[test]
    fn workflow_versions_resolve_through_their_parent_and_fail_closed_when_it_is_gone() {
        let parent_id = String::from("workflow-1");
        let missing_parent = String::from("workflow-404");
        let creator = Uuid::new_v4();
        let parents = HashMap::from([(
            parent_id.clone(),
            json!({"id": parent_id, "visibility": "PRIVATE", "createdByUserWorkspaceId": creator.to_string()}),
        )]);
        let context =
            MetadataBroadcastContext::workspace_wide().with_parent_workflows(Some(&parents));
        let events = vec![
            event(
                MetadataEventType::Created,
                "version-1",
                json!({"after": {"id": "version-1", "coreWorkflowId": parent_id}}),
            ),
            event(
                MetadataEventType::Created,
                "version-2",
                json!({"after": {"id": "version-2", "coreWorkflowId": missing_parent}}),
            ),
            event(
                MetadataEventType::Created,
                "version-3",
                json!({"after": {"id": "version-3"}}),
            ),
        ];
        let resolved = resolve_broadcast_events("workflowVersion", &events, &context, None);
        assert_eq!(
            resolved[0].recipient_user_workspace_ids,
            Some(vec![creator])
        );
        assert_eq!(resolved[1].recipient_user_workspace_ids, Some(Vec::new()));
        assert_eq!(resolved[2].recipient_user_workspace_ids, None);
    }

    #[test]
    fn view_children_resolve_the_workspace_effective_visibility() {
        let creator = Uuid::new_v4();
        let parents = HashMap::from([
            (
                String::from("view-workspace"),
                json!({"id": "view-workspace", "visibility": "WORKSPACE"}),
            ),
            (
                String::from("view-unlisted"),
                json!({
                    "id": "view-unlisted",
                    "visibility": "UNLISTED",
                    "createdByUserWorkspaceId": creator.to_string()
                }),
            ),
            (
                String::from("view-ownerless"),
                json!({"id": "view-ownerless", "visibility": "UNLISTED"}),
            ),
            (
                String::from("view-overridden"),
                json!({
                    "id": "view-overridden",
                    "visibility": "WORKSPACE",
                    "createdByUserWorkspaceId": creator.to_string(),
                    "applicationUniversalIdentifier": "app-1",
                    "overrides": {
                        "app-1": {"visibility": "PRIVATE"},
                        "app-2": {"visibility": "UNLISTED"}
                    }
                }),
            ),
        ]);
        let context = MetadataBroadcastContext::workspace_wide().with_parent_views(Some(&parents));

        let resolve = |view_id: &str| {
            let events = vec![event(
                MetadataEventType::Updated,
                "field-1",
                json!({"after": {"viewId": view_id}}),
            )];
            resolve_broadcast_events("viewField", &events, &context, None)[0]
                .recipient_user_workspace_ids
                .clone()
        };

        assert_eq!(resolve("view-workspace"), None);
        assert_eq!(resolve("view-unlisted"), Some(vec![creator]));
        assert_eq!(resolve("view-ownerless"), Some(Vec::new()));
        assert_eq!(resolve("view-overridden"), Some(vec![creator]));
        assert_eq!(resolve("view-missing"), Some(Vec::new()));
    }

    #[test]
    fn deleted_view_child_is_routed_to_the_parent_view_creator() {
        let creator = Uuid::new_v4();
        let outsider = Uuid::new_v4();
        let parent_view_id = Uuid::new_v4();
        let child_id = Uuid::new_v4();
        let parents = HashMap::from([(
            parent_view_id.to_string(),
            json!({
                "id": parent_view_id.to_string(),
                "visibility": "UNLISTED",
                "createdByUserWorkspaceId": creator.to_string()
            }),
        )]);
        let context = MetadataBroadcastContext::workspace_wide().with_parent_views(Some(&parents));
        let events = vec![event(
            MetadataEventType::Deleted,
            &child_id.to_string(),
            json!({"before": {
                "id": child_id.to_string(),
                "viewId": parent_view_id.to_string()
            }}),
        )];
        let resolved = resolve_broadcast_events("viewField", &events, &context, Some("token"));
        let child_delete = &resolved[0];
        let acl = PermissionFlagAcl::default();

        assert_eq!(child_delete.event_type, MetadataEventType::Deleted);
        assert!(child_delete.may_reach(true, Some(creator), &acl));
        assert!(!child_delete.may_reach(true, Some(outsider), &acl));
        assert_eq!(
            child_delete.updated_collection_hash.as_deref(),
            Some("token")
        );
    }

    #[test]
    fn workspace_to_private_view_update_sends_a_creator_update_and_outsider_eviction() {
        let creator = Uuid::new_v4();
        let outsider = Uuid::new_v4();
        let view_id = Uuid::new_v4();
        let collection_token = Uuid::new_v4().to_string();
        let events = vec![event(
            MetadataEventType::Updated,
            &view_id.to_string(),
            json!({
                "before": {"id": view_id.to_string(), "visibility": "WORKSPACE"},
                "after": {
                    "id": view_id.to_string(),
                    "visibility": "UNLISTED",
                    "createdByUserWorkspaceId": creator.to_string()
                }
            }),
        )];
        let resolved = resolve_broadcast_events_with_access_evictions(
            "view",
            &events,
            &MetadataBroadcastContext::workspace_wide(),
            Some(&collection_token),
        );
        let acl = PermissionFlagAcl::default();

        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].event_type, MetadataEventType::Updated);
        assert!(resolved[0].may_reach(true, Some(creator), &acl));
        assert!(!resolved[0].may_reach(true, Some(outsider), &acl));
        assert_eq!(resolved[1].event_type, MetadataEventType::Deleted);
        assert!(!resolved[1].may_reach(true, Some(creator), &acl));
        assert!(resolved[1].may_reach(true, Some(outsider), &acl));
        assert_eq!(resolved[1].properties["before"]["id"], view_id.to_string());
        assert_eq!(
            resolved[1].updated_collection_hash.as_deref(),
            Some(collection_token.as_str())
        );
    }

    #[test]
    fn authored_overrides_take_the_first_non_owner_entry_then_the_owner() {
        let creator = Uuid::new_v4();
        let parents = HashMap::from([(
            String::from("view-flat"),
            json!({
                "id": "view-flat",
                "visibility": "PRIVATE",
                "createdByUserWorkspaceId": creator.to_string(),
                "overrides": {"visibility": "WORKSPACE"}
            }),
        )]);
        let context = MetadataBroadcastContext::workspace_wide().with_parent_views(Some(&parents));
        let events = vec![event(
            MetadataEventType::Updated,
            "field-1",
            json!({"after": {"viewId": "view-flat"}}),
        )];
        assert_eq!(
            resolve_broadcast_events("viewField", &events, &context, None)[0]
                .recipient_user_workspace_ids,
            None
        );
    }

    #[test]
    fn navigation_menu_items_are_scoped_to_their_own_user_workspace() {
        let owner = Uuid::new_v4();
        let context = MetadataBroadcastContext::workspace_wide();
        let owned = vec![event(
            MetadataEventType::Created,
            "item-1",
            json!({"after": {"id": "item-1", "userWorkspaceId": owner.to_string()}}),
        )];
        assert_eq!(
            resolve_broadcast_events("navigationMenuItem", &owned, &context, None)[0]
                .recipient_user_workspace_ids,
            Some(vec![owner])
        );
        let shared = vec![event(
            MetadataEventType::Created,
            "item-2",
            json!({"after": {"id": "item-2"}}),
        )];
        assert_eq!(
            resolve_broadcast_events("navigationMenuItem", &shared, &context, None)[0]
                .recipient_user_workspace_ids,
            None
        );
    }

    #[test]
    fn gated_events_require_stream_scoping_and_the_permission_flag() {
        let user_workspace_id = Uuid::new_v4();
        let acl = acl_with("WORKFLOWS", user_workspace_id);
        let gated = broadcast_event(None, Some("WORKFLOWS"));

        assert!(gated.may_reach(true, Some(user_workspace_id), &acl));
        assert!(!gated.may_reach(false, Some(user_workspace_id), &acl));
        assert!(!gated.may_reach(true, Some(Uuid::new_v4()), &acl));
        assert!(!gated.may_reach(true, None, &acl));

        let unflagged = broadcast_event(None, None);
        assert!(unflagged.may_reach(false, None, &PermissionFlagAcl::default()));
    }

    #[test]
    fn recipient_lists_are_matched_per_stream_user_workspace() {
        let member = Uuid::new_v4();
        let outsider = Uuid::new_v4();
        let acl = PermissionFlagAcl::default();

        assert!(!broadcast_event(Some(Vec::new()), None).may_reach(true, Some(member), &acl));
        assert!(broadcast_event(Some(vec![member]), None).may_reach(true, Some(member), &acl));
        assert!(!broadcast_event(Some(vec![member]), None).may_reach(true, Some(outsider), &acl));
        assert!(
            broadcast_event(Some(vec![member, outsider]), None).may_reach(
                true,
                Some(outsider),
                &acl
            )
        );
        assert!(!broadcast_event(Some(vec![member]), None).may_reach(true, None, &acl));
    }

    #[test]
    fn morph_relation_duplicates_are_collapsed_into_head_events() {
        let heads = HashMap::from([
            (
                String::from("head-1"),
                json!({"id": "head-1", "type": "MORPH_RELATION", "universalIdentifier": "head-1"}),
            ),
            (
                String::from("head-2"),
                json!({"id": "head-2", "type": "MORPH_RELATION", "universalIdentifier": "head-2"}),
            ),
        ]);
        let morph_target = |record_id: &str, morph_id: &str| {
            event(
                MetadataEventType::Created,
                record_id,
                json!({"after": {
                    "id": record_id,
                    "type": "MORPH_RELATION",
                    "morphId": morph_id,
                    "universalIdentifier": record_id
                }}),
            )
        };
        let events = vec![
            event(
                MetadataEventType::Updated,
                "field-plain",
                json!({"after": {"id": "field-plain", "type": "RELATION"}}),
            ),
            morph_target("field-target-a", "head-1"),
            event(
                MetadataEventType::Updated,
                "head-2",
                json!({"after": {"id": "head-2", "type": "MORPH_RELATION", "morphId": "head-2", "universalIdentifier": "head-2"}}),
            ),
            morph_target("field-target-b", "head-2"),
            morph_target("field-target-c", "head-1"),
        ];

        let filtered = filter_morph_relation_duplicate_field_events(&events, &heads);
        let record_ids = filtered
            .iter()
            .map(|event| event.record_id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(record_ids, vec!["field-plain", "head-2", "head-1"]);
        assert_eq!(filtered[2].event_type, MetadataEventType::Updated);
        assert_eq!(filtered[2].properties["updatedFields"], json!([]));
        assert_eq!(filtered[2].properties["after"]["id"], json!("head-1"));

        let resolved = resolve_broadcast_events(
            "fieldMetadata",
            &filtered,
            &MetadataBroadcastContext::workspace_wide().with_morph_relation_heads(Some(&heads)),
            Some("hash-1"),
        );
        assert_eq!(resolved.len(), 3);
        assert_eq!(
            resolved[2].updated_collection_hash.as_deref(),
            Some("hash-1")
        );
        assert_eq!(resolved[2].entity_name, "fieldMetadata");
    }

    #[test]
    fn metadata_event_names_follow_the_upstream_composition() {
        assert_eq!(
            compute_metadata_event_name("workflow", MetadataEventType::Updated),
            "metadata.workflow.updated"
        );
        assert_eq!(
            MetadataEventType::parse("deleted"),
            Some(MetadataEventType::Deleted)
        );
        assert_eq!(MetadataEventType::parse("restored"), None);
    }

    #[test]
    fn the_metadata_update_diff_lists_every_changed_property_once() {
        let before = json!({
            "id": "role-1",
            "label": "Admin",
            "description": "Full access",
            "canAccessAllAgentChatChannels": false,
            "isRestricted": false,
        });
        let after = json!({
            "id": "role-1",
            "label": "Owner",
            "canAccessAllAgentChatChannels": true,
            "isRestricted": false,
            "defaultRoleId": "role-2",
        });

        let (updated_fields, diff) = metadata_update_diff(&before, &after);

        assert_eq!(
            updated_fields,
            vec![
                Value::String(String::from("canAccessAllAgentChatChannels")),
                Value::String(String::from("defaultRoleId")),
                Value::String(String::from("description")),
                Value::String(String::from("label")),
            ]
        );
        assert_eq!(
            diff,
            json!({
                "canAccessAllAgentChatChannels": { "before": false, "after": true },
                "defaultRoleId": { "before": null, "after": "role-2" },
                "description": { "before": "Full access", "after": null },
                "label": { "before": "Admin", "after": "Owner" },
            })
        );
        assert!(diff.get("id").is_none());
        assert!(diff.get("isRestricted").is_none());
    }

    #[test]
    fn an_unchanged_metadata_update_diffs_to_empty_lists() {
        let role =
            json!({ "id": "role-1", "label": "Admin", "canAccessAllAgentChatChannels": true });

        let (updated_fields, diff) = metadata_update_diff(&role, &role);

        assert!(updated_fields.is_empty());
        assert_eq!(diff, json!({}));
    }

    #[test]
    fn the_metadata_diff_skips_the_columns_the_server_writes_itself() {
        let before = json!({
            "id": "view-1",
            "name": "Shape view",
            "__typename": "View",
            "createdAt": "2026-12-01T00:00:00.000Z",
            "updatedAt": "2026-12-01T00:00:00.000Z",
            "deletedAt": null,
        });
        let after = json!({
            "id": "view-1",
            "name": "Renamed view",
            "__typename": "View",
            "createdAt": "2026-12-01T00:00:00.000Z",
            "updatedAt": "2026-12-02T00:00:00.000Z",
            "deletedAt": null,
        });

        let (updated_fields, diff) = metadata_update_diff(&before, &after);

        assert_eq!(updated_fields, vec![Value::String(String::from("name"))]);
        assert_eq!(
            diff,
            json!({ "name": { "before": "Shape view", "after": "Renamed view" } })
        );
    }

    #[test]
    fn update_events_gain_the_upstream_property_keys_and_order() {
        let event = MetadataBroadcastEvent::new(
            MetadataEventType::Updated,
            "role-1",
            json!({
                "before": { "label": "Admin", "canAccessAllAgentChatChannels": false },
                "after": { "label": "Admin", "canAccessAllAgentChatChannels": true },
            }),
        );

        let enriched = with_metadata_update_diff(&event);
        let serialized =
            serde_json::to_string(&enriched.properties).expect("serializable properties");

        assert_eq!(
            enriched.properties,
            json!({
                "updatedFields": ["canAccessAllAgentChatChannels"],
                "diff": { "canAccessAllAgentChatChannels": { "before": false, "after": true } },
                "before": { "label": "Admin", "canAccessAllAgentChatChannels": false },
                "after": { "label": "Admin", "canAccessAllAgentChatChannels": true },
            })
        );
        assert!(serialized.starts_with("{\"updatedFields\""));
        assert!(serialized.contains("\"diff\":"));
        assert!(serialized.find("\"updatedFields\"") < serialized.find("\"diff\""));
        assert!(serialized.find("\"diff\"") < serialized.find("\"before\""));
        assert!(serialized.find("\"before\"") < serialized.find("\"after\""));
        assert_eq!(event.record_id, enriched.record_id);
        assert_eq!(event.event_type, enriched.event_type);
    }

    #[test]
    fn events_that_already_carry_a_diff_or_are_not_updates_are_left_alone() {
        let authored = MetadataBroadcastEvent::new(
            MetadataEventType::Updated,
            "view-1",
            json!({
                "updatedFields": ["name"],
                "diff": { "name": { "before": "a", "after": "b" } },
                "before": { "name": "a", "visibility": "WORKSPACE" },
                "after": { "name": "b", "visibility": "UNLISTED" },
            }),
        );
        let created = MetadataBroadcastEvent::new(
            MetadataEventType::Created,
            "view-1",
            json!({ "after": { "name": "b" } }),
        );
        let deleted = MetadataBroadcastEvent::new(
            MetadataEventType::Deleted,
            "view-1",
            json!({ "before": { "name": "a" } }),
        );
        let after_only = MetadataBroadcastEvent::new(
            MetadataEventType::Updated,
            "object-1",
            json!({ "after": { "nameSingular": "note" } }),
        );

        assert_eq!(with_metadata_update_diff(&authored), authored);
        assert_eq!(with_metadata_update_diff(&created), created);
        assert_eq!(with_metadata_update_diff(&deleted), deleted);
        assert_eq!(with_metadata_update_diff(&after_only), after_only);
    }

    #[test]
    fn a_null_diff_placeholder_does_not_block_the_computed_diff() {
        let event = MetadataBroadcastEvent::new(
            MetadataEventType::Updated,
            "view-1",
            json!({
                "updatedFields": null,
                "diff": null,
                "before": { "name": "first" },
                "after": { "name": "second" },
            }),
        );

        let enriched = with_metadata_update_diff(&event);
        let serialized =
            serde_json::to_string(&enriched.properties).expect("serializable properties");

        assert_eq!(
            enriched.properties,
            json!({
                "updatedFields": ["name"],
                "diff": { "name": { "before": "first", "after": "second" } },
                "before": { "name": "first" },
                "after": { "name": "second" },
            })
        );
        assert!(serialized.starts_with("{\"updatedFields\""));
        assert!(!serialized.contains("\"updatedFields\":null"));
    }
}
