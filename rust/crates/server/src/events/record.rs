use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::HashSet;

use serde::Deserialize;
use serde::Serialize;
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use uuid::Uuid;

use crate::permissions::ObjectRecordsPermissions;
use crate::permissions::RoleRecordsPermissions;
use crate::permissions::RowLevelRecordsPermissions;
use crate::query::filter::record_matches_filter;
use crate::query::filter::SnapshotFilterSchema;
use crate::query::runner::actors::ActorContext;
use crate::query::runner::actors::ActorSource;
use crate::query::runner::QUERY_MAX_RECORDS;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordOperationSignature {
    pub object_name_singular: String,
    pub variables: RecordOperationVariables,
    #[serde(default)]
    pub fields: Option<Map<String, Value>>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordOperationVariables {
    #[serde(default)]
    pub filter: Option<Value>,
    #[serde(default)]
    pub order_by: Option<Value>,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub cursor_filter: Option<RecordCursorFilter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecordCursorFilter {
    pub cursor: String,
    pub cursor_direction: RecordCursorDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RecordCursorDirection {
    Before,
    After,
}

impl RecordOperationSignature {
    pub fn new(
        object_name_singular: impl Into<String>,
        variables: RecordOperationVariables,
        fields: Option<Map<String, Value>>,
    ) -> Self {
        Self {
            object_name_singular: object_name_singular.into(),
            variables,
            fields,
        }
    }

    pub fn parse(value: Value) -> Result<Self, String> {
        let signature = serde_json::from_value::<Self>(value)
            .map_err(|error| format!("Invalid operationSignature: {error}"))?;
        signature.validate()?;
        Ok(signature)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.object_name_singular.trim().is_empty() {
            return Err(String::from(
                "operationSignature.objectNameSingular is required",
            ));
        }
        if self
            .variables
            .filter
            .as_ref()
            .is_some_and(|filter| !filter.is_object())
        {
            return Err(String::from(
                "operationSignature.variables.filter must be an object",
            ));
        }
        if self
            .variables
            .order_by
            .as_ref()
            .is_some_and(|order_by| !order_by.is_object() && !order_by.is_array())
        {
            return Err(String::from(
                "operationSignature.variables.orderBy must be an object or array",
            ));
        }
        if self
            .variables
            .limit
            .is_some_and(|limit| limit == 0 || limit as usize > QUERY_MAX_RECORDS)
        {
            return Err(String::from(
                "operationSignature.variables.limit must be between 1 and 200",
            ));
        }
        if self
            .variables
            .cursor_filter
            .as_ref()
            .is_some_and(|cursor_filter| cursor_filter.cursor.trim().is_empty())
        {
            return Err(String::from(
                "operationSignature.variables.cursorFilter.cursor is required",
            ));
        }
        if self
            .fields
            .as_ref()
            .is_some_and(|fields| !valid_signature_fields(&Value::Object(fields.clone())))
        {
            return Err(String::from(
                "operationSignature.fields must be a nested field selection object",
            ));
        }
        Ok(())
    }

    pub fn matches_record(
        &self,
        action: &str,
        object_name_singular: &str,
        properties: &Value,
        schema: &dyn SnapshotFilterSchema,
    ) -> bool {
        if self.object_name_singular != object_name_singular {
            return false;
        }
        let before = properties.get("before");
        let after = properties.get("after");
        let ignore_deleted = matches!(action, "deleted" | "restored");
        let filter = self.variables.filter.clone().unwrap_or_else(|| json!({}));
        let matches = |record: &Value| {
            record_matches_filter(
                record,
                &filter,
                object_name_singular,
                schema,
                ignore_deleted,
            )
        };

        match action {
            "created" | "restored" => after.is_some_and(matches),
            "updated" => match (before, after) {
                (Some(before), Some(after)) if before.is_object() && after.is_object() => {
                    matches(before) || matches(after)
                }
                (Some(record), None) | (None, Some(record)) if record.is_object() => {
                    matches(record)
                }
                _ => false,
            },
            "deleted" => after.or(before).is_some_and(matches),
            "destroyed" => before.is_some_and(matches),
            _ => false,
        }
    }
}

fn valid_signature_fields(value: &Value) -> bool {
    match value {
        Value::Bool(true) => true,
        Value::Object(fields) => fields.values().all(valid_signature_fields),
        _ => false,
    }
}

pub(crate) fn actor_ids(actor: Option<&ActorContext>) -> (Value, Value) {
    let Some(actor) = actor else {
        return (Value::Null, Value::Null);
    };
    if actor.source == ActorSource::ApiKey {
        return (Value::Null, Value::Null);
    }
    (
        actor
            .user_id
            .clone()
            .map(Value::String)
            .unwrap_or(Value::Null),
        actor
            .workspace_member_id
            .clone()
            .map(Value::String)
            .unwrap_or(Value::Null),
    )
}

pub fn record_mutation_properties(before: &Value, after: Option<&Value>) -> Option<Value> {
    let before = before.as_object()?;
    let after = after.and_then(Value::as_object);
    let mut keys = before.keys().cloned().collect::<Vec<_>>();
    if let Some(after) = after {
        keys.extend(after.keys().cloned());
    }
    keys.sort();
    keys.dedup();
    let mut updated_fields = Vec::new();
    let mut diff = Map::new();

    for key in keys {
        if matches!(key.as_str(), "updatedAt" | "searchVector") {
            continue;
        }
        let old = before.get(&key).unwrap_or(&Value::Null);
        let new = after
            .and_then(|after| after.get(&key))
            .unwrap_or(&Value::Null);
        if old == new {
            continue;
        }
        updated_fields.push(Value::String(key.clone()));
        diff.insert(key, json!({"before": old, "after": new}));
    }

    if updated_fields.is_empty() {
        return None;
    }

    Some(json!({
        "before": before,
        "after": after,
        "updatedFields": updated_fields,
        "diff": diff,
    }))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecordReadAccess {
    All,
    Denied,
    Rules(Vec<RowLevelRecordsPermissions>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordEventMask {
    unreadable_fields: HashMap<Uuid, HashSet<Uuid>>,
    record_access: HashMap<Uuid, RecordReadAccess>,
}

impl RecordEventMask {
    pub fn from_records_permissions(permissions: &RoleRecordsPermissions) -> Self {
        Self {
            unreadable_fields: permissions
                .objects
                .iter()
                .filter_map(|(object_metadata_id, object)| {
                    let object_metadata_id = Uuid::parse_str(object_metadata_id).ok()?;
                    let unreadable_fields = object
                        .unreadable_fields
                        .iter()
                        .filter_map(|field_metadata_id| Uuid::parse_str(field_metadata_id).ok())
                        .collect::<HashSet<_>>();
                    (!unreadable_fields.is_empty())
                        .then_some((object_metadata_id, unreadable_fields))
                })
                .collect(),
            record_access: permissions
                .objects
                .iter()
                .filter_map(|(object_metadata_id, object)| {
                    let object_metadata_id = Uuid::parse_str(object_metadata_id).ok()?;
                    Some((
                        object_metadata_id,
                        record_read_access(permissions, object_metadata_id, object),
                    ))
                })
                .collect(),
        }
    }

    pub fn unreadable_fields(&self, object_metadata_id: Uuid) -> Option<&HashSet<Uuid>> {
        self.unreadable_fields.get(&object_metadata_id)
    }

    pub fn may_read_record(
        &self,
        object_metadata_id: Uuid,
        object_name_singular: &str,
        action: &str,
        record_id: &str,
        properties: &Value,
        schema: &dyn SnapshotFilterSchema,
    ) -> bool {
        match self.record_access.get(&object_metadata_id) {
            None | Some(RecordReadAccess::Denied) => false,
            Some(RecordReadAccess::All) => true,
            Some(RecordReadAccess::Rules(rules)) => {
                let Some(record) = readable_record(record_id, properties) else {
                    return false;
                };
                let ignore_deleted = matches!(action, "deleted" | "restored");
                rules.iter().any(|rule| {
                    crate::query::runner::rls::row_level_rule_filter(
                        object_metadata_id,
                        rule,
                        schema,
                    )
                    .is_some_and(|filter| {
                        record_matches_filter(
                            &record,
                            &filter,
                            object_name_singular,
                            schema,
                            ignore_deleted,
                        )
                    })
                })
            }
        }
    }
}

fn record_read_access(
    permissions: &RoleRecordsPermissions,
    object_metadata_id: Uuid,
    object: &ObjectRecordsPermissions,
) -> RecordReadAccess {
    let overlay_denied = permissions.company_access.as_ref().is_some_and(|strategy| {
        strategy.company_object_id == object_metadata_id && strategy.denies_overlays()
    });
    if overlay_denied {
        return RecordReadAccess::Denied;
    }
    if object.can_read_all_records {
        return RecordReadAccess::All;
    }
    if permissions.access_group_ids(object_metadata_id).is_some() {
        return RecordReadAccess::Denied;
    }
    let rules = object
        .row_level_records_permissions
        .as_ref()
        .into_iter()
        .flatten()
        .filter(|rule| rule.can_read_records)
        .cloned()
        .collect::<Vec<_>>();
    if rules.is_empty() {
        return RecordReadAccess::Denied;
    }
    RecordReadAccess::Rules(rules)
}

fn readable_record(record_id: &str, properties: &Value) -> Option<Value> {
    let snapshot = properties
        .get("after")
        .and_then(Value::as_object)
        .or_else(|| properties.get("before").and_then(Value::as_object))?;
    let mut record = snapshot.clone();
    record.insert(String::from("id"), Value::String(record_id.to_string()));
    Some(Value::Object(record))
}

fn keep_readable_field_names(value: &Value, hidden: &HashSet<&str>) -> Value {
    match value.as_object() {
        Some(object) => Value::Object(
            object
                .iter()
                .filter(|(name, _)| !hidden.contains(name.as_str()))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
        ),
        None => value.clone(),
    }
}

pub fn mask_event_properties<'a>(
    properties: &'a Value,
    hidden: &HashSet<&str>,
) -> Option<Cow<'a, Value>> {
    if hidden.is_empty() {
        return Some(Cow::Borrowed(properties));
    }
    let Some(source) = properties.as_object() else {
        return Some(Cow::Borrowed(properties));
    };
    let mut masked = Map::new();
    let mut hides_every_updated_field = false;

    for (key, value) in source {
        let value = match key.as_str() {
            "before" | "after" | "diff" => keep_readable_field_names(value, hidden),
            "updatedFields" => match value.as_array() {
                Some(updated_fields) => {
                    let kept = updated_fields
                        .iter()
                        .filter(|name| !name.as_str().is_some_and(|name| hidden.contains(name)))
                        .cloned()
                        .collect::<Vec<_>>();
                    hides_every_updated_field = kept.is_empty();
                    Value::Array(kept)
                }
                None => value.clone(),
            },
            _ => value.clone(),
        };
        masked.insert(key.clone(), value);
    }

    (!hides_every_updated_field).then_some(Cow::Owned(Value::Object(masked)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::jwt_service::TokenType;
    use crate::auth::middleware::AuthContext;
    use crate::metadata::flat::FieldMetadataType;
    use crate::permissions::access_group::CompanyAccessStrategy;
    use crate::permissions::ObjectRecordsPermissions;
    use crate::permissions::PermissionPrincipalKind;
    use crate::query::filter::SnapshotFilterKey;
    use tokio::sync::mpsc::UnboundedReceiver;

    const JOB_TITLE_FIELD_ID: Uuid = Uuid::from_u128(7);

    fn auth(user_id: Uuid) -> AuthContext {
        AuthContext {
            token_type: TokenType::Access,
            user_id: Some(user_id),
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    fn signature(filter: Value) -> RecordOperationSignature {
        RecordOperationSignature::parse(json!({
            "objectNameSingular": "person",
            "variables": {"filter": filter},
            "fields": {"id": true, "name": {"firstName": true}}
        }))
        .expect("signature")
    }

    struct TestSchema;

    impl SnapshotFilterSchema for TestSchema {
        fn snapshot_filter_key(&self, object_name: &str, key: &str) -> Option<SnapshotFilterKey> {
            if object_name != "person" {
                return None;
            }
            match key {
                "name" => Some(SnapshotFilterKey::Composite {
                    sub_fields: vec![crate::query::filter::SnapshotCompositeSubField {
                        name: String::from("firstName"),
                        field_type: FieldMetadataType::Text,
                    }],
                }),
                "deletedAt" | "jobTitle" => Some(SnapshotFilterKey::Scalar {
                    field_type: if key == "deletedAt" {
                        FieldMetadataType::DateTime
                    } else {
                        FieldMetadataType::Text
                    },
                    path: vec![String::from(key)],
                }),
                "company" => Some(SnapshotFilterKey::Relation),
                _ => None,
            }
        }

        fn event_property_names(&self, field_metadata_ids: &HashSet<Uuid>) -> Vec<String> {
            field_metadata_ids
                .contains(&JOB_TITLE_FIELD_ID)
                .then(|| String::from("jobTitle"))
                .into_iter()
                .collect()
        }

        fn row_level_predicate_field(
            &self,
            _object_metadata_id: Uuid,
            field_metadata_id: Uuid,
        ) -> Option<crate::query::filter::SnapshotCompositeSubField> {
            (field_metadata_id == JOB_TITLE_FIELD_ID).then(|| {
                crate::query::filter::SnapshotCompositeSubField {
                    name: String::from("jobTitle"),
                    field_type: FieldMetadataType::Text,
                }
            })
        }
    }

    fn role_with_unreadable_field(
        object_metadata_id: Uuid,
        field_metadata_id: &str,
    ) -> RoleRecordsPermissions {
        let mut permissions = RoleRecordsPermissions::default();
        permissions.objects.insert(
            object_metadata_id.to_string(),
            ObjectRecordsPermissions {
                can_read_all_records: true,
                unreadable_fields: vec![String::from(field_metadata_id)],
                ..Default::default()
            },
        );
        permissions
    }

    fn role_hiding_job_title(object_metadata_id: Uuid) -> RoleRecordsPermissions {
        role_with_unreadable_field(object_metadata_id, &JOB_TITLE_FIELD_ID.to_string())
    }

    fn readable_mask_for(object_metadata_ids: &[Uuid]) -> RecordEventMask {
        RecordEventMask::from_records_permissions(&RoleRecordsPermissions {
            objects: object_metadata_ids
                .iter()
                .map(|object_metadata_id| {
                    (
                        object_metadata_id.to_string(),
                        ObjectRecordsPermissions {
                            can_read_all_records: true,
                            ..Default::default()
                        },
                    )
                })
                .collect(),
            ..Default::default()
        })
    }

    fn readable_mask(object_metadata_id: Uuid) -> RecordEventMask {
        readable_mask_for(&[object_metadata_id])
    }

    fn delivered_event(receiver: &mut UnboundedReceiver<Value>, query_id: &str) -> Value {
        let payload = receiver.try_recv().expect("delivered record event");
        let events = payload["objectRecordEventsWithQueryIds"]
            .as_array()
            .expect("event array")
            .clone();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0]["queryIds"], json!([query_id]));
        events[0]["objectRecordEvent"].clone()
    }

    #[test]
    fn record_event_masks_carry_parseable_field_ids_and_deny_an_unlisted_object() {
        let object_id = Uuid::new_v4();
        let mask = RecordEventMask::from_records_permissions(&role_hiding_job_title(object_id));
        assert_eq!(
            mask.unreadable_fields(object_id),
            Some(&HashSet::from([JOB_TITLE_FIELD_ID]))
        );
        assert_eq!(mask.unreadable_fields(Uuid::new_v4()), None);
        assert_eq!(
            mask.record_access.get(&object_id),
            Some(&RecordReadAccess::All)
        );
        let properties = json!({ "after": { "id": "person-1", "jobTitle": "Engineer" } });
        assert!(mask.may_read_record(
            object_id,
            "person",
            "created",
            "person-1",
            &properties,
            &TestSchema
        ));
        assert!(!mask.may_read_record(
            Uuid::new_v4(),
            "person",
            "created",
            "person-1",
            &properties,
            &TestSchema
        ));

        let unreadable_object_id = Uuid::new_v4();
        let readable_object_id = Uuid::new_v4();
        let mut permissions = role_with_unreadable_field(unreadable_object_id, "not-a-field-id");
        permissions.objects.insert(
            readable_object_id.to_string(),
            ObjectRecordsPermissions {
                can_read_all_records: true,
                ..Default::default()
            },
        );
        let parsed = RecordEventMask::from_records_permissions(&permissions);
        assert_eq!(parsed.unreadable_fields(unreadable_object_id), None);
        assert_eq!(
            parsed.record_access.keys().copied().collect::<HashSet<_>>(),
            HashSet::from([readable_object_id, unreadable_object_id])
        );
    }

    #[test]
    fn a_role_wide_grant_never_overrides_an_object_level_denial_or_hidden_field() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let denied_object_id = Uuid::new_v4();
        let masked_object_id = Uuid::new_v4();
        let principal = auth(Uuid::new_v4());
        let mut stream = registry
            .open(workspace_id, String::from("role-wide"), &principal)
            .expect("open stream");
        let mut permissions = RoleRecordsPermissions {
            can_read_all_records: true,
            can_update_all_records: true,
            ..Default::default()
        };
        permissions.objects.insert(
            denied_object_id.to_string(),
            ObjectRecordsPermissions {
                object_metadata_id: denied_object_id.to_string(),
                ..Default::default()
            },
        );
        permissions.objects.insert(
            masked_object_id.to_string(),
            ObjectRecordsPermissions {
                object_metadata_id: masked_object_id.to_string(),
                can_read_all_records: true,
                unreadable_fields: vec![JOB_TITLE_FIELD_ID.to_string()],
                ..Default::default()
            },
        );
        assert!(registry.add_query(
            workspace_id,
            "role-wide",
            &principal,
            String::from("role-wide-query"),
            signature(json!({})),
            RecordEventMask::from_records_permissions(&permissions),
        ));

        registry.publish_record(
            workspace_id,
            denied_object_id,
            "updated",
            "person",
            "person-12",
            json!({
                "before": {"id": "person-12", "name": {"firstName": "Ada"}},
                "after": {"id": "person-12", "name": {"firstName": "Grace"}},
                "updatedFields": ["name"],
                "diff": {
                    "name": {"before": {"firstName": "Ada"}, "after": {"firstName": "Grace"}}
                }
            }),
            &TestSchema,
            None,
        );
        assert!(stream.try_recv().is_err());

        registry.publish_record(
            workspace_id,
            masked_object_id,
            "updated",
            "person",
            "person-13",
            json!({
                "before": {"id": "person-13", "jobTitle": "Engineer", "name": {"firstName": "Ada"}},
                "after": {"id": "person-13", "jobTitle": "Manager", "name": {"firstName": "Grace"}},
                "updatedFields": ["jobTitle", "name"],
                "diff": {
                    "jobTitle": {"before": "Engineer", "after": "Manager"},
                    "name": {"before": {"firstName": "Ada"}, "after": {"firstName": "Grace"}}
                }
            }),
            &TestSchema,
            None,
        );
        let event = delivered_event(&mut stream, "role-wide-query");
        assert!(event["properties"]["after"].get("jobTitle").is_none());
        assert_eq!(event["properties"]["updatedFields"], json!(["name"]));
        assert_eq!(
            event["properties"]["after"]["name"],
            json!({"firstName": "Grace"})
        );
    }

    #[test]
    fn a_restricted_role_receives_no_event_for_an_object_its_permissions_never_listed() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let listed_object_id = Uuid::new_v4();
        let unlisted_object_id = Uuid::new_v4();
        let principal = auth(Uuid::new_v4());
        let mut stream = registry
            .open(workspace_id, String::from("restricted"), &principal)
            .expect("open stream");
        let mut permissions = RoleRecordsPermissions {
            can_read_all_records: false,
            ..Default::default()
        };
        permissions.objects.insert(
            listed_object_id.to_string(),
            ObjectRecordsPermissions {
                can_read_all_records: true,
                ..Default::default()
            },
        );
        assert!(registry.add_query(
            workspace_id,
            "restricted",
            &principal,
            String::from("restricted-query"),
            signature(json!({})),
            RecordEventMask::from_records_permissions(&permissions),
        ));

        registry.publish_record(
            workspace_id,
            unlisted_object_id,
            "created",
            "person",
            "person-9",
            json!({ "after": { "id": "person-9", "jobTitle": "Engineer" } }),
            &TestSchema,
            None,
        );
        assert!(stream.try_recv().is_err());

        registry.publish_record(
            workspace_id,
            listed_object_id,
            "created",
            "person",
            "person-10",
            json!({ "after": { "id": "person-10", "jobTitle": "Engineer" } }),
            &TestSchema,
            None,
        );
        let event = delivered_event(&mut stream, "restricted-query");
        assert_eq!(event["properties"]["after"]["id"], "person-10");
    }

    #[test]
    fn a_role_wide_grant_receives_no_event_for_an_object_the_mask_never_listed() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let principal = auth(Uuid::new_v4());
        let mut stream = registry
            .open(workspace_id, String::from("admin"), &principal)
            .expect("open stream");
        let permissions = RoleRecordsPermissions {
            can_read_all_records: true,
            ..Default::default()
        };
        assert!(registry.add_query(
            workspace_id,
            "admin",
            &principal,
            String::from("admin-query"),
            signature(json!({})),
            RecordEventMask::from_records_permissions(&permissions),
        ));

        registry.publish_record(
            workspace_id,
            Uuid::new_v4(),
            "updated",
            "person",
            "person-11",
            json!({
                "before": {"id": "person-11", "name": {"firstName": "Ada"}},
                "after": {"id": "person-11", "name": {"firstName": "Grace"}},
                "updatedFields": ["name"],
                "diff": {
                    "name": {"before": {"firstName": "Ada"}, "after": {"firstName": "Grace"}}
                }
            }),
            &TestSchema,
            None,
        );
        assert!(stream.try_recv().is_err());
    }

    #[test]
    fn restricted_subscribers_receive_events_without_the_fields_they_cannot_read() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let unrestricted = auth(Uuid::new_v4());
        let restricted = auth(Uuid::new_v4());
        let mut open_stream = registry
            .open(workspace_id, String::from("open"), &unrestricted)
            .expect("open stream");
        let mut restricted_stream = registry
            .open(workspace_id, String::from("restricted"), &restricted)
            .expect("restricted stream");
        assert!(registry.add_query(
            workspace_id,
            "open",
            &unrestricted,
            String::from("open-query"),
            signature(json!({})),
            readable_mask(object_id),
        ));
        assert!(registry.add_query(
            workspace_id,
            "restricted",
            &restricted,
            String::from("restricted-query"),
            signature(json!({})),
            RecordEventMask::from_records_permissions(&role_hiding_job_title(object_id)),
        ));

        registry.publish_record(
            workspace_id,
            object_id,
            "updated",
            "person",
            "person-1",
            json!({
                "before": {"id": "person-1", "jobTitle": "Engineer", "name": {"firstName": "Ada"}},
                "after": {"id": "person-1", "jobTitle": "Manager", "name": {"firstName": "Ada"}},
                "updatedFields": ["jobTitle", "name"],
                "diff": {
                    "jobTitle": {"before": "Engineer", "after": "Manager"},
                    "name": {"before": {"firstName": "Ada"}, "after": {"firstName": "Ada Lovelace"}}
                }
            }),
            &TestSchema,
            None,
        );

        let open_event = delivered_event(&mut open_stream, "open-query");
        assert_eq!(
            open_event["properties"]["updatedFields"],
            json!(["jobTitle", "name"])
        );
        assert_eq!(open_event["properties"]["after"]["jobTitle"], "Manager");
        let restricted_event = delivered_event(&mut restricted_stream, "restricted-query");
        assert_eq!(
            restricted_event["properties"]["updatedFields"],
            json!(["name"])
        );
        assert!(restricted_event["properties"]["before"]
            .get("jobTitle")
            .is_none());
        assert!(restricted_event["properties"]["after"]
            .get("jobTitle")
            .is_none());
        assert!(restricted_event["properties"]["diff"]
            .get("jobTitle")
            .is_none());
        assert_eq!(restricted_event["properties"]["after"]["id"], "person-1");
    }

    #[test]
    fn subscribers_that_cannot_read_a_record_receive_no_event_for_it() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let principal = auth(Uuid::new_v4());
        let mut criteria_stream = registry
            .open(workspace_id, String::from("criteria"), &principal)
            .expect("criteria stream");
        let mut denied_stream = registry
            .open(workspace_id, String::from("denied"), &principal)
            .expect("denied stream");
        let mut unresolvable_stream = registry
            .open(workspace_id, String::from("unresolvable"), &principal)
            .expect("unresolvable stream");

        let criteria_rule = RowLevelRecordsPermissions {
            rule_id: String::from("engineers"),
            can_read_records: true,
            predicates: vec![json!({
                "fieldMetadataId": JOB_TITLE_FIELD_ID.to_string(),
                "operand": "IS",
                "value": "Engineer",
            })],
            ..Default::default()
        };
        let criteria_object = ObjectRecordsPermissions {
            row_level_records_permissions: Some(vec![criteria_rule]),
            ..Default::default()
        };
        let denied_object = ObjectRecordsPermissions {
            can_update_all_records: true,
            ..Default::default()
        };
        let unresolvable_rule = RowLevelRecordsPermissions {
            rule_id: String::from("unknown-field"),
            can_read_records: true,
            predicates: vec![json!({
                "fieldMetadataId": Uuid::from_u128(99).to_string(),
                "operand": "IS",
                "value": "Engineer",
            })],
            ..Default::default()
        };
        let unresolvable_object = ObjectRecordsPermissions {
            row_level_records_permissions: Some(vec![unresolvable_rule]),
            ..Default::default()
        };

        for (name, object) in [
            ("criteria", criteria_object),
            ("denied", denied_object),
            ("unresolvable", unresolvable_object),
        ] {
            let mut permissions = RoleRecordsPermissions::default();
            permissions
                .objects
                .insert(object_id.to_string(), object.clone());
            assert!(registry.add_query(
                workspace_id,
                name,
                &principal,
                format!("{name}-query"),
                signature(json!({})),
                RecordEventMask::from_records_permissions(&permissions),
            ));
        }

        for (record_id, job_title) in [("person-1", "Engineer"), ("person-2", "Designer")] {
            registry.publish_record(
                workspace_id,
                object_id,
                "created",
                "person",
                record_id,
                json!({
                    "after": {"id": record_id, "jobTitle": job_title},
                    "updatedFields": ["jobTitle"],
                    "diff": {"jobTitle": {"before": null, "after": job_title}},
                }),
                &TestSchema,
                None,
            );
        }

        assert_eq!(
            delivered_event(&mut criteria_stream, "criteria-query")["recordId"],
            "person-1"
        );
        assert!(criteria_stream.try_recv().is_err());
        assert!(denied_stream.try_recv().is_err());
        assert!(unresolvable_stream.try_recv().is_err());
    }

    /// `row_level_rule_filter` answers `None` for every predicate it cannot express, so the caller owns the
    /// semantics: `None` must mean "this rule admits nothing", never "this rule restricts nothing". Three
    /// unevaluable shapes plus one working control, because a test that only asserts silence also passes when
    /// delivery breaks for the wrong reason.
    #[test]
    fn a_row_level_rule_that_cannot_be_evaluated_admits_no_record_event() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let principal = auth(Uuid::new_v4());
        let bare_rule = RowLevelRecordsPermissions {
            rule_id: String::from("no-predicates"),
            can_read_records: true,
            ..Default::default()
        };
        let empty_value_rule = RowLevelRecordsPermissions {
            rule_id: String::from("empty-value"),
            can_read_records: true,
            predicates: vec![json!({
                "fieldMetadataId": JOB_TITLE_FIELD_ID.to_string(),
                "operand": "IS",
                "value": "",
            })],
            ..Default::default()
        };
        let relation_rule = RowLevelRecordsPermissions {
            rule_id: String::from("relation-predicate"),
            can_read_records: true,
            predicates: vec![json!({
                "fieldMetadataId": JOB_TITLE_FIELD_ID.to_string(),
                "relationFieldMetadataId": Uuid::from_u128(98).to_string(),
                "operand": "IS",
                "value": "Engineer",
            })],
            ..Default::default()
        };
        let control_rule = RowLevelRecordsPermissions {
            rule_id: String::from("engineers"),
            can_read_records: true,
            predicates: vec![json!({
                "fieldMetadataId": JOB_TITLE_FIELD_ID.to_string(),
                "operand": "IS",
                "value": "Engineer",
            })],
            ..Default::default()
        };

        for (name, rule) in [
            ("bare", bare_rule),
            ("empty-value", empty_value_rule),
            ("relation", relation_rule),
            ("control", control_rule),
        ] {
            let mut permissions = RoleRecordsPermissions::default();
            permissions.objects.insert(
                object_id.to_string(),
                ObjectRecordsPermissions {
                    row_level_records_permissions: Some(vec![rule]),
                    ..Default::default()
                },
            );
            let mut stream = registry
                .open(workspace_id, String::from(name), &principal)
                .expect("stream");
            assert!(registry.add_query(
                workspace_id,
                name,
                &principal,
                format!("{name}-query"),
                signature(json!({})),
                RecordEventMask::from_records_permissions(&permissions),
            ));
            registry.publish_record(
                workspace_id,
                object_id,
                "created",
                "person",
                "person-1",
                json!({
                    "after": {"id": "person-1", "jobTitle": "Engineer"},
                    "updatedFields": ["jobTitle"],
                    "diff": {"jobTitle": {"before": null, "after": "Engineer"}},
                }),
                &TestSchema,
                None,
            );
            if name == "control" {
                assert_eq!(
                    delivered_event(&mut stream, "control-query")["recordId"],
                    "person-1"
                );
            }
            assert!(stream.try_recv().is_err(), "{name} received an event");
        }
    }

    #[test]
    fn access_group_and_overlay_criteria_receive_no_event_without_a_snapshot_source() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let principal = auth(Uuid::new_v4());
        let object = ObjectRecordsPermissions {
            row_level_records_permissions: Some(vec![RowLevelRecordsPermissions {
                rule_id: String::from("engineers"),
                can_read_records: true,
                predicates: vec![json!({
                    "fieldMetadataId": JOB_TITLE_FIELD_ID.to_string(),
                    "operand": "IS",
                    "value": "Engineer",
                })],
                ..Default::default()
            }]),
            ..Default::default()
        };
        let grouped = RoleRecordsPermissions {
            objects: [(object_id.to_string(), object.clone())]
                .into_iter()
                .collect(),
            access_group_ids_by_object: [(object_id, vec![7])].into_iter().collect(),
            ..Default::default()
        };
        let overlaid = RoleRecordsPermissions {
            objects: [(object_id.to_string(), object)].into_iter().collect(),
            company_access: Some(CompanyAccessStrategy {
                workspace_id,
                company_object_id: object_id,
                principal_kind: PermissionPrincipalKind::WorkspaceMember,
                workspace_member_id: Some(Uuid::new_v4()),
                role_permissions: Vec::new(),
                enabled: true,
                relation_hop_enabled: false,
                overlays_enabled: true,
                limiting_roles: false,
            }),
            ..Default::default()
        };

        for (name, permissions) in [("grouped", grouped), ("overlaid", overlaid)] {
            let mut stream = registry
                .open(workspace_id, name.to_string(), &principal)
                .expect("access group stream");
            assert!(registry.add_query(
                workspace_id,
                name,
                &principal,
                format!("{name}-query"),
                signature(json!({})),
                RecordEventMask::from_records_permissions(&permissions),
            ));
            registry.publish_record(
                workspace_id,
                object_id,
                "created",
                "company",
                "company-1",
                json!({ "after": { "id": "company-1", "jobTitle": "Engineer" } }),
                &TestSchema,
                None,
            );
            assert!(stream.try_recv().is_err());
        }
    }

    #[test]
    fn updates_of_hidden_fields_only_and_hidden_filter_values_reach_no_subscriber() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let restricted = auth(Uuid::new_v4());
        let mut hidden_only_stream = registry
            .open(workspace_id, String::from("hidden-only"), &restricted)
            .expect("hidden only stream");
        let mut filtered_stream = registry
            .open(workspace_id, String::from("filtered"), &restricted)
            .expect("filtered stream");
        let mask = RecordEventMask::from_records_permissions(&role_hiding_job_title(object_id));
        assert!(registry.add_query(
            workspace_id,
            "hidden-only",
            &restricted,
            String::from("hidden-only-query"),
            signature(json!({})),
            mask.clone(),
        ));
        assert!(registry.add_query(
            workspace_id,
            "filtered",
            &restricted,
            String::from("filtered-query"),
            signature(json!({"jobTitle": {"eq": "Engineer"}})),
            mask,
        ));

        registry.publish_record(
            workspace_id,
            object_id,
            "updated",
            "person",
            "person-1",
            json!({
                "before": {"id": "person-1", "jobTitle": "Engineer"},
                "after": {"id": "person-1", "jobTitle": "Manager"},
                "updatedFields": ["jobTitle"],
                "diff": {"jobTitle": {"before": "Engineer", "after": "Manager"}}
            }),
            &TestSchema,
            None,
        );

        assert!(hidden_only_stream.try_recv().is_err());
        assert!(filtered_stream.try_recv().is_err());
    }

    #[test]
    fn created_events_hide_fields_the_subscriber_cannot_read() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let object_id = Uuid::new_v4();
        let restricted = auth(Uuid::new_v4());
        let mut receiver = registry
            .open(workspace_id, String::from("created"), &restricted)
            .expect("created stream");
        assert!(registry.add_query(
            workspace_id,
            "created",
            &restricted,
            String::from("created-query"),
            signature(json!({})),
            RecordEventMask::from_records_permissions(&role_hiding_job_title(object_id)),
        ));

        registry.publish_record(
            workspace_id,
            object_id,
            "created",
            "person",
            "person-1",
            json!({ "after": {"id": "person-1", "jobTitle": "Engineer", "name": {"firstName": "Ada"}} }),
            &TestSchema,
            None,
        );

        let created = delivered_event(&mut receiver, "created-query");
        assert_eq!(
            created["properties"]["after"],
            json!({"id": "person-1", "name": {"firstName": "Ada"}})
        );
    }

    #[test]
    fn record_operation_signatures_parse_camel_case_and_reject_other_shapes() {
        let parsed = signature(json!({"name": {"firstName": {"eq": "Ada"}}})).clone();
        assert_eq!(parsed.object_name_singular, "person");
        assert_eq!(
            parsed.variables.filter,
            Some(json!({"name": {"firstName": {"eq": "Ada"}}}))
        );
        assert_eq!(parsed.fields.unwrap()["name"]["firstName"], true);
        assert!(RecordOperationSignature::parse(json!("FindManyPeople")).is_err());
        assert!(RecordOperationSignature::parse(json!({
            "objectNameSingular": "person",
            "variables": {"filter": []}
        }))
        .is_err());
        assert!(RecordOperationSignature::parse(json!({
            "objectNameSingular": "person",
            "variables": {"limit": 201}
        }))
        .is_err());
        assert!(RecordOperationSignature::parse(json!({
            "type": "metadata",
            "metadataName": "objectMetadata",
            "variables": {}
        }))
        .is_err());
    }

    #[test]
    fn cursor_filters_are_deserialized_and_validated() {
        let parsed = RecordOperationSignature::parse(json!({
            "objectNameSingular": "person",
            "variables": {
                "limit": 60,
                "cursorFilter": {"cursor": "abc", "cursorDirection": "after"}
            }
        }))
        .expect("cursor signature");
        assert_eq!(parsed.variables.limit, Some(60));
        assert_eq!(
            parsed.variables.cursor_filter,
            Some(RecordCursorFilter {
                cursor: String::from("abc"),
                cursor_direction: RecordCursorDirection::After,
            })
        );
        assert!(RecordOperationSignature::parse(json!({
            "objectNameSingular": "person",
            "variables": {"cursorFilter": {"cursor": "abc", "cursorDirection": "sideways"}}
        }))
        .is_err());
    }

    #[test]
    fn upserted_events_reach_no_subscribed_record_query() {
        assert!(!signature(json!({})).matches_record(
            "upserted",
            "person",
            &json!({ "after": { "id": "person-1", "name": { "firstName": "Ada" } } }),
            &TestSchema,
        ));
    }

    #[test]
    fn record_events_only_reach_exact_object_and_filter_matching_queries() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let other_workspace_id = Uuid::new_v4();
        let person_object_id = Uuid::new_v4();
        let company_object_id = Uuid::new_v4();
        let user = auth(Uuid::new_v4());
        let mut receiver = registry
            .open(workspace_id, String::from("stream-1"), &user)
            .expect("stream");
        let mut other_receiver = registry
            .open(other_workspace_id, String::from("stream-2"), &user)
            .expect("other stream");
        assert!(registry.add_query(
            workspace_id,
            "stream-1",
            &user,
            String::from("people-query"),
            signature(json!({"name": {"firstName": {"eq": "Ada"}}})),
            readable_mask(person_object_id),
        ));
        assert!(registry.add_query(
            workspace_id,
            "stream-1",
            &user,
            String::from("other-object-query"),
            RecordOperationSignature::parse(json!({
                "objectNameSingular": "company",
                "variables": {}
            }))
            .unwrap(),
            readable_mask_for(&[person_object_id, company_object_id]),
        ));
        assert!(registry.add_query(
            other_workspace_id,
            "stream-2",
            &user,
            String::from("people-query"),
            signature(json!({})),
            readable_mask(person_object_id),
        ));

        registry.publish_record(
            workspace_id,
            person_object_id,
            "updated",
            "person",
            "person-1",
            json!({
                "before": {"name": {"firstName": "Ada"}},
                "after": {"name": {"firstName": "Ada"}}
            }),
            &TestSchema,
            None,
        );

        let payload = receiver.try_recv().expect("matching event");
        assert_eq!(payload["eventStreamId"], "stream-1");
        assert_eq!(
            payload["objectRecordEventsWithQueryIds"][0]["queryIds"],
            json!(["people-query"])
        );
        assert!(other_receiver.try_recv().is_err());
        assert!(!registry.add_query(
            workspace_id,
            "stream-1",
            &auth(Uuid::new_v4()),
            String::from("other-query"),
            signature(json!({})),
            RecordEventMask::default(),
        ));
        registry.publish_record(
            workspace_id,
            company_object_id,
            "updated",
            "company",
            "company-1",
            json!({ "after": { "id": "company-1" } }),
            &TestSchema,
            None,
        );
        let company_payload = receiver.try_recv().expect("company event");
        assert_eq!(
            company_payload["objectRecordEventsWithQueryIds"][0]["queryIds"],
            json!(["other-object-query"])
        );
        assert!(registry.remove_query(workspace_id, "stream-1", &user, "other-object-query"));
        registry.publish_record(
            workspace_id,
            company_object_id,
            "updated",
            "company",
            "company-1",
            json!({ "after": { "id": "company-1" } }),
            &TestSchema,
            None,
        );
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn updates_match_before_or_after_entry_and_exit() {
        let ada = signature(json!({"name": {"firstName": {"eq": "Ada"}}}));
        let properties = json!({
            "before": {"name": {"firstName": "Grace"}},
            "after": {"name": {"firstName": "Ada"}}
        });
        assert!(ada.matches_record("updated", "person", &properties, &TestSchema));
        let properties = json!({
            "before": {"name": {"firstName": "Ada"}},
            "after": {"name": {"firstName": "Grace"}}
        });
        assert!(ada.matches_record("updated", "person", &properties, &TestSchema));
        let properties = json!({
            "before": {"name": {"firstName": "Grace"}},
            "after": {"name": {"firstName": "Grace"}}
        });
        assert!(!ada.matches_record("updated", "person", &properties, &TestSchema));
        assert!(!ada.matches_record("updated", "companies", &properties, &TestSchema));
    }

    #[test]
    fn soft_delete_ignores_only_implicit_deleted_filtering() {
        let all = signature(json!({}));
        let live = signature(json!({"deletedAt": {"is": "NULL"}}));
        let deleted = json!({
            "before": {"deletedAt": null},
            "after": {"deletedAt": "2026-01-01T00:00:00.000Z"}
        });
        assert!(all.matches_record("deleted", "person", &deleted, &TestSchema));
        assert!(!live.matches_record("deleted", "person", &deleted, &TestSchema));
        assert!(all.matches_record("updated", "person", &deleted, &TestSchema));
    }

    #[test]
    fn relation_filters_do_not_publish_events() {
        let registry = crate::events::EventStreamRegistry::default();
        let workspace_id = Uuid::new_v4();
        let person_object_id = Uuid::new_v4();
        let user = auth(Uuid::new_v4());
        let mut receiver = registry
            .open(workspace_id, String::from("stream"), &user)
            .expect("stream");
        assert!(registry.add_query(
            workspace_id,
            "stream",
            &user,
            "query".into(),
            signature(json!({"or": [
                {"jobTitle": {"eq": "Engineer"}},
                {"company": {"name": {"eq": "Acme"}}}
            ]})),
            readable_mask(person_object_id),
        ));
        registry.publish_record(
            workspace_id,
            person_object_id,
            "updated",
            "person",
            "person-1",
            json!({
                "before": {"jobTitle": "Engineer"},
                "after": {"jobTitle": "Engineer"}
            }),
            &TestSchema,
            None,
        );
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn mutation_payloads_diff_changed_fields_and_suppress_noops() {
        let before = json!({
            "name": "Ada",
            "jobTitle": "Engineer",
            "updatedAt": "2026-01-01T00:00:00.000Z",
            "searchVector": "old"
        });
        let after = json!({
            "name": "Ada Lovelace",
            "jobTitle": "Engineer",
            "updatedAt": "2026-01-02T00:00:00.000Z",
            "searchVector": "new"
        });
        let properties = record_mutation_properties(&before, Some(&after)).expect("changed");
        assert_eq!(properties["updatedFields"], json!(["name"]));
        assert_eq!(properties["diff"]["name"]["before"], "Ada");
        assert_eq!(properties["diff"]["name"]["after"], "Ada Lovelace");
        assert!(properties["diff"].get("updatedAt").is_none());
        assert!(properties["diff"].get("searchVector").is_none());
        assert!(record_mutation_properties(&before, Some(&before)).is_none());
    }

    #[test]
    fn writer_actor_ids_are_preserved_and_api_keys_stay_null() {
        let user_id = Uuid::new_v4();
        let member_id = Uuid::new_v4();
        let mut manual = ActorContext::manual(Some(member_id.to_string()), None);
        manual.user_id = Some(user_id.to_string());
        assert_eq!(
            actor_ids(Some(&manual)),
            (json!(user_id.to_string()), json!(member_id.to_string()))
        );
        let mut api_key = manual.clone();
        api_key.source = ActorSource::ApiKey;
        assert_eq!(actor_ids(Some(&api_key)), (Value::Null, Value::Null));
    }
}
