use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

pub const UPSTREAM_TAG: &str = "twenty/v2.61.0";
pub const METADATA_ENTITY_KEY_COUNT: usize = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MetadataEntityKey {
    ObjectMetadataItems,
    FieldMetadataItems,
    IndexMetadataItems,
    Views,
    ViewFields,
    ViewFilters,
    ViewSorts,
    ViewGroups,
    ViewFilterGroups,
    ViewFieldGroups,
    PageLayouts,
    PageLayoutTabs,
    PageLayoutWidgets,
    LogicFunctions,
    NavigationMenuItems,
    CommandMenuItems,
    FrontComponents,
    Webhooks,
    Roles,
    RoleTargets,
    Agents,
    Skills,
    RowLevelPermissionPredicates,
    RowLevelPermissionPredicateGroups,
    Applications,
}

impl MetadataEntityKey {
    pub const ALL: [Self; METADATA_ENTITY_KEY_COUNT] = [
        Self::ObjectMetadataItems,
        Self::FieldMetadataItems,
        Self::IndexMetadataItems,
        Self::Views,
        Self::ViewFields,
        Self::ViewFilters,
        Self::ViewSorts,
        Self::ViewGroups,
        Self::ViewFilterGroups,
        Self::ViewFieldGroups,
        Self::PageLayouts,
        Self::PageLayoutTabs,
        Self::PageLayoutWidgets,
        Self::LogicFunctions,
        Self::NavigationMenuItems,
        Self::CommandMenuItems,
        Self::FrontComponents,
        Self::Webhooks,
        Self::Roles,
        Self::RoleTargets,
        Self::Agents,
        Self::Skills,
        Self::RowLevelPermissionPredicates,
        Self::RowLevelPermissionPredicateGroups,
        Self::Applications,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MetadataLoadStatus {
    #[default]
    Idle,
    Loading,
    Current,
    Stale,
}

#[derive(Debug, Clone, Default)]
pub struct MetadataEntityState {
    pub current: Vec<Value>,
    pub draft: Vec<Value>,
    pub status: MetadataLoadStatus,
    pub current_collection_hash: Option<String>,
    pub draft_collection_hash: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MinimalObjectMetadata {
    pub id: String,
    pub name_singular: String,
    pub name_plural: String,
    pub label_singular: String,
    pub label_plural: String,
    #[serde(default)]
    pub icon: Option<String>,
    pub is_active: bool,
    pub is_system: bool,
    pub is_remote: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MinimalView {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type")]
    pub view_type: String,
    #[serde(default)]
    pub key: Option<String>,
    pub object_metadata_id: String,
    #[serde(default)]
    pub position: f64,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub visibility: String,
    #[serde(default)]
    pub created_by_user_workspace_id: Option<String>,
    #[serde(default)]
    pub main_group_by_field_metadata_id: Option<String>,
    #[serde(default)]
    pub should_hide_empty_groups: bool,
    #[serde(default)]
    pub any_field_filter_value: Option<String>,
    #[serde(default)]
    pub kanban_aggregate_operation: Option<String>,
    #[serde(default)]
    pub kanban_aggregate_operation_field_metadata_id: Option<String>,
    #[serde(default)]
    pub kanban_column_width: Option<f64>,
    #[serde(default)]
    pub group_load_limit: Option<f64>,
    #[serde(default)]
    pub should_display_groups_as_tabs: Option<bool>,
    #[serde(default)]
    pub calendar_field_metadata_id: Option<String>,
    #[serde(default)]
    pub view_groups: Vec<RecordViewGroup>,
    #[serde(default)]
    pub view_filter_groups: Vec<RecordViewFilterGroup>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordViewField {
    pub id: String,
    pub field_metadata_id: String,
    pub view_id: String,
    #[serde(default = "record_view_field_default_true")]
    pub is_visible: bool,
    #[serde(default)]
    pub position: f64,
    #[serde(default)]
    pub size: i32,
    #[serde(default = "record_view_field_default_true")]
    pub is_active: bool,
    #[serde(default)]
    pub is_canonical: Option<bool>,
    #[serde(default)]
    pub aggregate_operation: Option<String>,
    #[serde(default)]
    pub view_field_group_id: Option<String>,
    #[serde(default)]
    pub relation_target_field_metadata_id: Option<String>,
}

impl Default for RecordViewField {
    fn default() -> Self {
        Self {
            id: String::new(),
            field_metadata_id: String::new(),
            view_id: String::new(),
            is_visible: true,
            position: 0.0,
            size: 0,
            is_active: true,
            is_canonical: None,
            aggregate_operation: None,
            view_field_group_id: None,
            relation_target_field_metadata_id: None,
        }
    }
}

fn record_view_field_default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecordViewFilter {
    pub id: String,
    pub field_metadata_id: String,
    pub operand: String,
    pub value: Value,
    pub view_filter_group_id: Option<String>,
    pub position_in_view_filter_group: Option<f64>,
    pub sub_field_name: Option<String>,
    pub view_id: String,
    pub relation_target_field_metadata_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecordViewFilterGroup {
    pub id: String,
    pub view_id: String,
    pub parent_view_filter_group_id: Option<String>,
    pub logical_operator: Option<String>,
    pub position_in_view_filter_group: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecordViewSort {
    pub id: String,
    pub field_metadata_id: String,
    pub direction: String,
    pub view_id: String,
    pub sub_field_name: Option<String>,
    pub relation_target_field_metadata_id: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecordViewGroup {
    pub id: String,
    pub view_id: String,
    pub field_value: String,
    pub position: f64,
    pub is_visible: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RecordViewMetadata {
    pub views: Vec<MinimalView>,
    pub view_fields: Vec<RecordViewField>,
    pub view_filters: Vec<RecordViewFilter>,
    pub view_sorts: Vec<RecordViewSort>,
    pub view_groups: Vec<RecordViewGroup>,
}

impl RecordViewMetadata {
    pub fn from_response(data: &Value) -> Self {
        let payload = data.get("data").unwrap_or(data);
        let raw_views = payload
            .get("getViews")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut views = Vec::new();
        let mut view_fields = Vec::new();
        let mut view_filters = Vec::new();
        let mut view_sorts = Vec::new();
        let mut view_groups = Vec::new();

        for raw in &raw_views {
            let Ok(view) = serde_json::from_value::<MinimalView>(raw.clone()) else {
                continue;
            };
            view_fields.extend(parse_connection(raw.get("viewFields")));
            view_filters.extend(parse_connection(raw.get("viewFilters")));
            view_sorts.extend(parse_connection(raw.get("viewSorts")));
            view_groups.extend(parse_connection(raw.get("viewGroups")));
            views.push(view);
        }

        Self {
            views,
            view_fields,
            view_filters,
            view_sorts,
            view_groups,
        }
    }

    pub fn merge(&mut self, other: RecordViewMetadata) {
        self.views.extend(other.views);
        self.view_fields.extend(other.view_fields);
        self.view_filters.extend(other.view_filters);
        self.view_sorts.extend(other.view_sorts);
        self.view_groups.extend(other.view_groups);
    }

    pub fn filters_for_view(&self, view_id: &str) -> Vec<&RecordViewFilter> {
        let mut filters = self
            .view_filters
            .iter()
            .filter(|filter| filter.view_id == view_id)
            .collect::<Vec<_>>();
        filters.sort_by(|left, right| {
            left.position_in_view_filter_group
                .unwrap_or_default()
                .partial_cmp(&right.position_in_view_filter_group.unwrap_or_default())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| left.id.cmp(&right.id))
        });
        filters
    }

    pub fn sorts_for_view(&self, view_id: &str) -> Vec<&RecordViewSort> {
        self.view_sorts
            .iter()
            .filter(|sort| sort.view_id == view_id)
            .collect()
    }
}

fn parse_connection<T: DeserializeOwned>(connection: Option<&Value>) -> Vec<T> {
    let Some(connection) = connection else {
        return Vec::new();
    };

    if let Some(items) = connection.as_array() {
        return items
            .iter()
            .filter_map(|item| serde_json::from_value(item.clone()).ok())
            .collect();
    }

    connection
        .get("edges")
        .and_then(Value::as_array)
        .map(|edges| {
            edges
                .iter()
                .filter_map(|edge| edge.get("node"))
                .filter_map(|node| serde_json::from_value(node.clone()).ok())
                .collect()
        })
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CommandMenuAvailabilityType {
    #[default]
    Global,
    GlobalObjectContext,
    RecordSelection,
    Fallback,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CommandMenuItem {
    pub id: String,
    pub label: String,
    pub short_label: Option<String>,
    pub icon: Option<String>,
    pub is_pinned: bool,
    pub availability_type: CommandMenuAvailabilityType,
    pub availability_object_metadata_id: Option<String>,
    pub availability_core_object_name: Option<String>,
    pub engine_component_key: String,
    pub hot_keys: Vec<String>,
    pub payload: Option<Value>,
    pub position: f64,
    pub is_active: bool,
    pub front_component_id: Option<String>,
    pub workflow_version_id: Option<String>,
    pub core_workflow_version_id: Option<String>,
    pub navigation_target_object_metadata_id: Option<String>,
    pub page_layout_id: Option<String>,
    pub conditional_availability_expression: Option<String>,
    pub is_system_side_effect: bool,
}

pub fn command_menu_items_from_response(data: &Value) -> Vec<CommandMenuItem> {
    let payload = data.get("data").unwrap_or(data);
    parse_connection(payload.get("commandMenuItems"))
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionHash {
    pub collection_name: String,
    pub hash: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FindMinimalMetadata {
    pub object_metadata_items: Vec<MinimalObjectMetadata>,
    pub views: Vec<MinimalView>,
    pub collection_hashes: Vec<CollectionHash>,
}

impl FindMinimalMetadata {
    pub fn from_response(data: &Value) -> Result<Self, serde_json::Error> {
        let payload = data
            .get("minimalMetadata")
            .or_else(|| {
                data.get("data")
                    .and_then(|data| data.get("minimalMetadata"))
            })
            .cloned()
            .unwrap_or(Value::Null);
        serde_json::from_value(payload)
    }
}

#[derive(Debug, Clone, Default)]
pub struct MetadataStore {
    entities: HashMap<MetadataEntityKey, MetadataEntityState>,
}

impl MetadataStore {
    pub fn new() -> Self {
        Self {
            entities: MetadataEntityKey::ALL
                .into_iter()
                .map(|key| (key, MetadataEntityState::default()))
                .collect(),
        }
    }

    pub fn state(&self, key: MetadataEntityKey) -> Option<&MetadataEntityState> {
        self.entities.get(&key)
    }

    pub fn state_mut(&mut self, key: MetadataEntityKey) -> Option<&mut MetadataEntityState> {
        self.entities.get_mut(&key)
    }

    pub fn current(&self, key: MetadataEntityKey) -> &[Value] {
        self.entities
            .get(&key)
            .map(|state| state.current.as_slice())
            .unwrap_or_default()
    }

    pub fn current_typed<T: DeserializeOwned>(&self, key: MetadataEntityKey) -> Vec<T> {
        self.current(key)
            .iter()
            .filter_map(|item| serde_json::from_value(item.clone()).ok())
            .collect()
    }

    pub fn set_loading(&mut self, key: MetadataEntityKey) {
        if let Some(state) = self.entities.get_mut(&key) {
            state.status = MetadataLoadStatus::Loading;
        }
    }

    pub fn hydrate_minimal(&mut self, payload: FindMinimalMetadata) {
        if let Some(state) = self
            .entities
            .get_mut(&MetadataEntityKey::ObjectMetadataItems)
        {
            state.current = serde_json::to_value(payload.object_metadata_items)
                .ok()
                .as_ref()
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            state.status = if state.current.is_empty() {
                MetadataLoadStatus::Idle
            } else {
                MetadataLoadStatus::Current
            };
        }

        if let Some(state) = self.entities.get_mut(&MetadataEntityKey::Views) {
            state.current = serde_json::to_value(payload.views)
                .ok()
                .as_ref()
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            state.status = if state.current.is_empty() {
                MetadataLoadStatus::Idle
            } else {
                MetadataLoadStatus::Current
            };
        }

        for hash in payload.collection_hashes {
            if let Some(key) = MetadataEntityKey::from_collection_name(&hash.collection_name) {
                if let Some(state) = self.entities.get_mut(&key) {
                    state.current_collection_hash = Some(hash.hash);
                }
            }
        }
    }

    pub fn apply_full_load(
        &mut self,
        key: MetadataEntityKey,
        items: Vec<Value>,
        collection_hash: Option<String>,
    ) {
        let status = MetadataLoadStatus::Current;
        if let Some(state) = self.entities.get_mut(&key) {
            state.current = items;
            state.status = status;
            if let Some(hash) = collection_hash {
                state.current_collection_hash = Some(hash);
            }
        }
    }

    pub fn is_stale(&self, key: MetadataEntityKey, hash: &str) -> bool {
        self.entities
            .get(&key)
            .map(|state| {
                state
                    .current_collection_hash
                    .as_deref()
                    .is_none_or(|current| current != hash)
            })
            .unwrap_or(true)
    }

    pub fn gate_is_open(&self) -> bool {
        !self
            .current(MetadataEntityKey::ObjectMetadataItems)
            .is_empty()
            && !self.current(MetadataEntityKey::Views).is_empty()
    }
}

impl MetadataEntityKey {
    pub fn from_collection_name(name: &str) -> Option<Self> {
        match name {
            "objectMetadata" | "objectMetadataItems" => Some(Self::ObjectMetadataItems),
            "fieldMetadata" | "fieldMetadataItems" => Some(Self::FieldMetadataItems),
            "index" | "indexMetadataItems" => Some(Self::IndexMetadataItems),
            "view" | "views" => Some(Self::Views),
            "viewField" | "viewFields" => Some(Self::ViewFields),
            "viewFilter" | "viewFilters" => Some(Self::ViewFilters),
            "viewSort" | "viewSorts" => Some(Self::ViewSorts),
            "viewGroup" | "viewGroups" => Some(Self::ViewGroups),
            "viewFilterGroup" | "viewFilterGroups" => Some(Self::ViewFilterGroups),
            "viewFieldGroup" | "viewFieldGroups" => Some(Self::ViewFieldGroups),
            "pageLayout" | "pageLayouts" => Some(Self::PageLayouts),
            "pageLayoutTab" | "pageLayoutTabs" => Some(Self::PageLayoutTabs),
            "pageLayoutWidget" | "pageLayoutWidgets" => Some(Self::PageLayoutWidgets),
            "logicFunction" | "logicFunctions" => Some(Self::LogicFunctions),
            "navigationMenuItem" | "navigationMenuItems" => Some(Self::NavigationMenuItems),
            "commandMenuItem" | "commandMenuItems" => Some(Self::CommandMenuItems),
            "frontComponent" | "frontComponents" => Some(Self::FrontComponents),
            "webhook" | "webhooks" => Some(Self::Webhooks),
            "role" | "roles" => Some(Self::Roles),
            "roleTarget" | "roleTargets" => Some(Self::RoleTargets),
            "agent" | "agents" => Some(Self::Agents),
            "skill" | "skills" => Some(Self::Skills),
            "rowLevelPermissionPredicate" | "rowLevelPermissionPredicates" => {
                Some(Self::RowLevelPermissionPredicates)
            }
            "rowLevelPermissionPredicateGroup" | "rowLevelPermissionPredicateGroups" => {
                Some(Self::RowLevelPermissionPredicateGroups)
            }
            "application" | "applications" => Some(Self::Applications),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetadataEventAction {
    Refresh,
    Skip,
}

pub fn metadata_event_action(
    seen_collection_hash: Option<&str>,
    updated_collection_hash: Option<&str>,
) -> MetadataEventAction {
    if updated_collection_hash.is_some() && updated_collection_hash == seen_collection_hash {
        MetadataEventAction::Skip
    } else {
        MetadataEventAction::Refresh
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn minimal_payload() -> FindMinimalMetadata {
        serde_json::from_value(json!({
            "objectMetadataItems": [{
                "id": "person",
                "nameSingular": "person",
                "namePlural": "people",
                "labelSingular": "Person",
                "labelPlural": "People",
                "icon": "IconUser",
                "isActive": true,
                "isSystem": false,
                "isRemote": false
            }],
            "views": [{
                "id": "all-people",
                "type": "TABLE",
                "key": "INDEX",
                "objectMetadataId": "person"
            }],
            "collectionHashes": [{"collectionName": "objectMetadataItems", "hash": "h1"}]
        }))
        .unwrap()
    }

    #[test]
    fn metadata_store_tracks_the_upstream_twenty_five_entity_kinds() {
        assert_eq!(MetadataEntityKey::ALL.len(), 25);
        let store = MetadataStore::new();
        for key in MetadataEntityKey::ALL {
            assert!(store.state(key).is_some());
        }
    }

    #[test]
    fn hydrate_minimal_opens_the_gate_with_objects_and_views() {
        let mut store = MetadataStore::new();
        assert!(!store.gate_is_open());
        store.hydrate_minimal(minimal_payload());
        assert!(store.gate_is_open());
        assert_eq!(
            store.current(MetadataEntityKey::ObjectMetadataItems).len(),
            1
        );
        assert_eq!(store.current(MetadataEntityKey::Views).len(), 1);
        let views: Vec<MinimalView> = store.current_typed(MetadataEntityKey::Views);
        assert_eq!(views[0].name, "");
    }

    #[test]
    fn collection_hash_diff_marks_the_reference_kind_stale() {
        let mut store = MetadataStore::new();
        store.hydrate_minimal(minimal_payload());
        assert!(!store.is_stale(MetadataEntityKey::ObjectMetadataItems, "h1"));
        assert!(store.is_stale(MetadataEntityKey::ObjectMetadataItems, "h2"));
    }

    #[test]
    fn upstream_collection_names_map_to_the_frontend_entity_kinds() {
        assert_eq!(
            MetadataEntityKey::from_collection_name("objectMetadata"),
            Some(MetadataEntityKey::ObjectMetadataItems)
        );
        assert_eq!(
            MetadataEntityKey::from_collection_name("fieldMetadata"),
            Some(MetadataEntityKey::FieldMetadataItems)
        );
        assert_eq!(
            MetadataEntityKey::from_collection_name("view"),
            Some(MetadataEntityKey::Views)
        );
        assert_eq!(
            MetadataEntityKey::from_collection_name("index"),
            Some(MetadataEntityKey::IndexMetadataItems)
        );
        assert_eq!(
            MetadataEntityKey::from_collection_name("rolePermissionFlag"),
            None
        );
    }

    #[test]
    fn typed_access_extracts_command_menu_items_and_skips_invalid_rows() {
        let mut store = MetadataStore::new();
        store.apply_full_load(
            MetadataEntityKey::CommandMenuItems,
            vec![
                json!({
                    "id": "search",
                    "label": "Search",
                    "availabilityType": "GLOBAL",
                    "engineComponentKey": "NAVIGATION",
                    "hotKeys": ["mod+k"],
                    "isActive": true
                }),
                json!({"label": 42}),
            ],
            None,
        );
        let items: Vec<CommandMenuItem> = store.current_typed(MetadataEntityKey::CommandMenuItems);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "search");
        assert_eq!(items[0].hot_keys, ["mod+k"]);
        assert_eq!(
            items[0].availability_type,
            CommandMenuAvailabilityType::Global
        );
    }

    #[test]
    fn command_menu_response_parses_connections_and_plain_arrays() {
        let item = json!({
            "id": "navigate",
            "label": "Navigate",
            "engineComponentKey": "NAVIGATION",
            "availabilityType": "GLOBAL",
            "payload": {"path": "/objects/people"},
            "isActive": true,
            "position": 3
        });
        let connected = command_menu_items_from_response(&json!({
            "data": {"commandMenuItems": {"edges": [{"node": item.clone()}]}}
        }));
        let plain = command_menu_items_from_response(&json!({"commandMenuItems": [item]}));
        assert_eq!(connected.len(), 1);
        assert_eq!(plain.len(), 1);
        assert_eq!(
            connected[0].payload.as_ref().unwrap()["path"],
            "/objects/people"
        );
        assert_eq!(connected[0].position, 3.0);
    }

    #[test]
    fn record_view_metadata_parses_nested_view_children_and_defaults() {
        let metadata = RecordViewMetadata::from_response(&json!({
            "data": {
                "getViews": [{
                    "id": "index",
                    "type": "TABLE",
                    "key": "INDEX",
                    "objectMetadataId": "person",
                    "mainGroupByFieldMetadataId": "stage",
                    "viewGroups": [{
                        "id": "group-qualified",
                        "viewId": "index",
                        "fieldValue": "QUALIFIED",
                        "position": 1,
                        "isVisible": true
                    }],
                    "viewFields": [
                        {
                            "id": "view-name",
                            "fieldMetadataId": "name",
                            "viewId": "index",
                            "position": 2
                        },
                        {"id": "invalid"}
                    ]
                }]
            }
        }));

        assert_eq!(metadata.views.len(), 1);
        assert_eq!(metadata.views[0].name, "");
        assert_eq!(
            metadata.views[0].main_group_by_field_metadata_id.as_deref(),
            Some("stage")
        );
        assert_eq!(metadata.view_groups.len(), 1);
        assert_eq!(metadata.view_groups[0].field_value, "QUALIFIED");
        assert_eq!(metadata.view_fields.len(), 1);
        assert!(metadata.view_fields[0].is_visible);
        assert!(metadata.view_fields[0].is_active);
        assert_eq!(metadata.view_fields[0].position, 2.0);
    }

    #[test]
    fn record_view_metadata_parses_unwrapped_arrays() {
        let metadata = RecordViewMetadata::from_response(&json!({
            "getViews": [{
                "id": "record-page",
                "name": "personRecordPageFields",
                "type": "FIELDS_WIDGET",
                "key": null,
                "objectMetadataId": "person",
                "viewFields": [{
                    "id": "view-email",
                    "fieldMetadataId": "email",
                    "viewId": "record-page",
                    "isVisible": false,
                    "isActive": false,
                    "position": 4
                }]
            }]
        }));

        assert_eq!(metadata.views[0].name, "personRecordPageFields");
        assert_eq!(metadata.view_fields[0].field_metadata_id, "email");
        assert!(!metadata.view_fields[0].is_visible);
        assert!(!metadata.view_fields[0].is_active);
    }

    #[test]
    fn record_view_filters_and_sorts_parse_and_select_one_view() {
        let metadata = RecordViewMetadata::from_response(&json!({
            "getViews": [{
                "id": "custom",
                "type": "TABLE",
                "objectMetadataId": "person",
                "viewFilters": [
                    {"id": "second", "viewId": "custom", "fieldMetadataId": "name", "operand": "IS", "value": "Ada", "positionInViewFilterGroup": 2},
                    {"id": "first", "viewId": "custom", "fieldMetadataId": "email", "operand": "CONTAINS", "value": "@example.com", "positionInViewFilterGroup": 1},
                    {"id": "other", "viewId": "index", "fieldMetadataId": "name", "operand": "IS", "value": "Grace"}
                ],
                "viewSorts": [{"id": "sort", "viewId": "custom", "fieldMetadataId": "name", "direction": "DESC"}]
            }]
        }));
        assert_eq!(metadata.filters_for_view("custom").len(), 2);
        assert_eq!(metadata.filters_for_view("custom")[0].id, "first");
        assert_eq!(metadata.sorts_for_view("custom")[0].direction, "DESC");
        assert_eq!(metadata.view_filters[0].value, "Ada");
    }

    #[test]
    fn record_view_metadata_merges_the_view_type_batches() {
        let first = RecordViewMetadata::from_response(&json!({
            "getViews": [{
                "id": "index",
                "type": "TABLE",
                "objectMetadataId": "person",
                "viewFields": [{"id": "field-a", "fieldMetadataId": "name", "viewId": "index", "position": 0}]
            }]
        }));
        let second = RecordViewMetadata::from_response(&json!({
            "getViews": [{
                "id": "widget",
                "type": "FIELDS_WIDGET",
                "objectMetadataId": "person",
                "viewSorts": [{"id": "sort-a", "viewId": "widget", "fieldMetadataId": "name", "direction": "ASC"}]
            }]
        }));

        let mut merged = RecordViewMetadata::default();
        merged.merge(first);
        merged.merge(second);

        assert_eq!(merged.views.len(), 2);
        assert_eq!(merged.view_fields.len(), 1);
        assert_eq!(merged.view_sorts.len(), 1);
    }

    #[test]
    fn full_load_replaces_the_current_collection() {
        let mut store = MetadataStore::new();
        store.apply_full_load(
            MetadataEntityKey::CommandMenuItems,
            vec![json!({"id": "search"})],
            Some("hash-1".into()),
        );
        assert_eq!(store.current(MetadataEntityKey::CommandMenuItems).len(), 1);
        assert_eq!(
            store
                .state(MetadataEntityKey::CommandMenuItems)
                .unwrap()
                .current_collection_hash
                .as_deref(),
            Some("hash-1")
        );
    }

    #[test]
    fn a_distinct_metadata_collection_hash_refreshes_the_cache_once() {
        assert_eq!(
            metadata_event_action(None, Some("hash-1")),
            MetadataEventAction::Refresh
        );
        assert_eq!(
            metadata_event_action(Some("hash-1"), Some("hash-2")),
            MetadataEventAction::Refresh
        );
    }

    #[test]
    fn a_repeated_metadata_collection_hash_does_not_refresh_the_cache() {
        assert_eq!(
            metadata_event_action(Some("hash-1"), Some("hash-1")),
            MetadataEventAction::Skip
        );
    }

    #[test]
    fn an_event_without_a_collection_hash_always_refreshes() {
        assert_eq!(
            metadata_event_action(Some("hash-1"), None),
            MetadataEventAction::Refresh
        );
        assert_eq!(
            metadata_event_action(None, None),
            MetadataEventAction::Refresh
        );
    }

    #[test]
    fn replaying_the_same_event_stream_only_refreshes_on_the_first_hash() {
        let mut seen = None;
        let mut refreshes = 0_usize;
        for event_hash in ["h1", "h1", "h2", "h2", "h2", "h3"] {
            match metadata_event_action(seen.as_deref(), Some(event_hash)) {
                MetadataEventAction::Refresh => {
                    refreshes += 1;
                    seen = Some(event_hash.to_string());
                }
                MetadataEventAction::Skip => {}
            }
        }
        assert_eq!(refreshes, 3);
        assert_eq!(seen.as_deref(), Some("h3"));
    }

    #[test]
    fn collection_hash_round_trips_through_the_store_and_the_event_action() {
        let mut store = MetadataStore::new();
        store.hydrate_minimal(minimal_payload());
        let seen = store
            .state(MetadataEntityKey::ObjectMetadataItems)
            .and_then(|state| state.current_collection_hash.clone());
        assert_eq!(seen.as_deref(), Some("h1"));
        assert_eq!(
            metadata_event_action(seen.as_deref(), Some("h1")),
            MetadataEventAction::Skip
        );
        assert_eq!(
            metadata_event_action(seen.as_deref(), Some("h2")),
            MetadataEventAction::Refresh
        );
        assert!(store.is_stale(MetadataEntityKey::ObjectMetadataItems, "h2"));
    }
}
