use std::collections::HashMap;

use front_core::client::BrowserGraphQLClient;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::projection::ObjectMetadata;
use front_core::query_builder::find_many_query;
use front_core::query_builder::pascal_case;
use front_core::query_builder::FindManyArgs;
use front_core::record_fields::editable_fields;
use leptos::prelude::GetUntracked;
use leptos::prelude::RwSignal;
use leptos::prelude::Set;
use leptos::prelude::Update;
use serde_json::json;
use serde_json::Value;

const OBJECTS_QUERY: &str = r#"query { objects(paging: { first: 100 }, filter: {}) { edges { node { id nameSingular namePlural labelSingular labelPlural labelIdentifierFieldMetadataId duplicateCriteria icon isActive isSystem isRemote isSearchable isUIEditable isUICreatable fieldsList { id name label description icon type defaultValue options settings isActive isSystem isUIEditable isNullable isSearchable relation { type targetObjectMetadata { id nameSingular namePlural labelIdentifierFieldMetadataId fieldsList { id name label type isActive isSystem } } } morphId } } } } }"#;
const VIEWS_QUERY: &str = r#"query { views(paging: { first: 200 }, filter: {}) { edges { node { id name key objectMetadataId position type icon visibility createdByUserWorkspaceId mainGroupByFieldMetadataId viewGroups { id viewId fieldValue position isVisible } } } } }"#;
const VIEW_FIELDS_QUERY: &str = r#"query { viewFields(paging: { first: 2000 }, filter: {}) { edges { node { id fieldMetadataId viewId isVisible position size isActive isCanonical aggregateOperation viewFieldGroupId relationTargetFieldMetadataId } } } }"#;
const VIEW_FILTERS_QUERY: &str = r#"query { viewFilters(paging: { first: 2000 }, filter: {}) { edges { node { id fieldMetadataId operand value viewFilterGroupId positionInViewFilterGroup subFieldName viewId relationTargetFieldMetadataId } } } }"#;
const VIEW_SORTS_QUERY: &str = r#"query { viewSorts(paging: { first: 2000 }, filter: {}) { edges { node { id fieldMetadataId direction viewId subFieldName relationTargetFieldMetadataId } } } }"#;
const COMMAND_MENU_ITEMS_QUERY: &str = r#"query { commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { id label shortLabel icon isPinned availabilityType availabilityObjectMetadataId availabilityCoreObjectName engineComponentKey hotKeys payload position isActive frontComponentId workflowVersionId coreWorkflowVersionId navigationTargetObjectMetadataId pageLayoutId conditionalAvailabilityExpression isSystemSideEffect } } } }"#;

#[derive(Debug, Clone, Default)]
pub struct RecordMetadata {
    pub objects: Vec<ObjectMetadata>,
    pub view_metadata: front_core::metadata_store::RecordViewMetadata,
}

#[derive(Clone)]
pub struct WorkspaceMetadata {
    loaded_token: RwSignal<Option<String>>,
    loading_token: RwSignal<Option<String>>,
    error_token: RwSignal<Option<String>>,
    error: RwSignal<Option<String>>,
    data: RwSignal<Option<RecordMetadata>>,
    generation: RwSignal<usize>,
    pub revision: RwSignal<usize>,
}

impl Default for WorkspaceMetadata {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkspaceMetadata {
    pub fn new() -> Self {
        Self {
            loaded_token: RwSignal::new(None),
            loading_token: RwSignal::new(None),
            error_token: RwSignal::new(None),
            error: RwSignal::new(None),
            data: RwSignal::new(None),
            generation: RwSignal::new(0),
            revision: RwSignal::new(0),
        }
    }

    pub async fn load(&self, token: &str) -> Result<RecordMetadata, String> {
        let mut loading_waits = 0_usize;
        loop {
            if self.loaded_token.get_untracked().as_deref() == Some(token) {
                if let Some(data) = self.data.get_untracked() {
                    return Ok(data);
                }
            }
            if self.loading_token.get_untracked().as_deref() == Some(token) {
                loading_waits += 1;
                if loading_waits > 3_000 {
                    return Err("Workspace metadata load timed out".to_string());
                }
                gloo_timers::future::TimeoutFuture::new(10).await;
                continue;
            }
            if self.error_token.get_untracked().as_deref() == Some(token) {
                return Err(self.error.get_untracked().unwrap_or_default());
            }
            break;
        }

        self.generation.update(|generation| *generation += 1);
        let generation = self.generation.get_untracked();
        self.loading_token.set(Some(token.to_string()));
        self.error_token.set(None);
        self.error.set(None);
        let result = fetch_record_metadata(token).await;
        if self.generation.get_untracked() == generation {
            match &result {
                Ok(data) => {
                    self.data.set(Some(data.clone()));
                    self.loaded_token.set(Some(token.to_string()));
                }
                Err(message) => {
                    self.error.set(Some(message.clone()));
                    self.error_token.set(Some(token.to_string()));
                }
            }
            self.loading_token.set(None);
        }
        result
    }

    pub fn invalidate(&self) {
        self.revision.update(|revision| *revision += 1);
        self.generation.update(|generation| *generation += 1);
        self.loaded_token.set(None);
        self.loading_token.set(None);
        self.error_token.set(None);
        self.error.set(None);
        self.data.set(None);
    }
}

async fn fetch_record_metadata(token: &str) -> Result<RecordMetadata, String> {
    let options = RequestOptions::new(Endpoint::Metadata).bearer_token(token);
    let objects_response = BrowserGraphQLClient::new()
        .execute_data(&crate::app::server_url(), OBJECTS_QUERY, options.clone())
        .await
        .map_err(|error| error.to_string())?;
    let views_response = BrowserGraphQLClient::new()
        .execute_data(&crate::app::server_url(), VIEWS_QUERY, options.clone())
        .await
        .map_err(|error| error.to_string())?;
    let view_fields_response = BrowserGraphQLClient::new()
        .execute_data(
            &crate::app::server_url(),
            VIEW_FIELDS_QUERY,
            options.clone(),
        )
        .await
        .map_err(|error| error.to_string())?;
    let view_filters_response = BrowserGraphQLClient::new()
        .execute_data(
            &crate::app::server_url(),
            VIEW_FILTERS_QUERY,
            options.clone(),
        )
        .await
        .map_err(|error| error.to_string())?;
    let view_sorts_response = BrowserGraphQLClient::new()
        .execute_data(&crate::app::server_url(), VIEW_SORTS_QUERY, options)
        .await
        .map_err(|error| error.to_string())?;
    let mut view_metadata =
        front_core::metadata_store::RecordViewMetadata::from_response(&views_response);
    view_metadata.view_fields =
        front_core::metadata_store::RecordViewMetadata::from_response(&view_fields_response)
            .view_fields;
    view_metadata.view_filters =
        front_core::metadata_store::RecordViewMetadata::from_response(&view_filters_response)
            .view_filters;
    view_metadata.view_sorts =
        front_core::metadata_store::RecordViewMetadata::from_response(&view_sorts_response)
            .view_sorts;
    Ok(RecordMetadata {
        objects: ObjectMetadata::from_metadata_response(&objects_response),
        view_metadata,
    })
}

pub async fn load_command_menu_items(
    token: &str,
) -> Result<Vec<front_core::metadata_store::CommandMenuItem>, String> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &crate::app::server_url(),
            COMMAND_MENU_ITEMS_QUERY,
            RequestOptions::new(Endpoint::Metadata).bearer_token(token),
        )
        .await
        .map_err(|error| error.to_string())?;
    Ok(front_core::metadata_store::command_menu_items_from_response(&response))
}

pub async fn load_records(
    token: &str,
    object: &ObjectMetadata,
    after: Option<String>,
    filter: Option<Value>,
    order_by: Option<Value>,
    depth: usize,
    include_total_count: bool,
) -> Result<Value, String> {
    let document = find_many_query(
        object,
        FindManyArgs {
            first: Some(60),
            after,
            filter,
            order_by,
            depth,
            include_total_count: Some(include_total_count),
            ..Default::default()
        },
    )
    .map_err(|error| error.to_string())?;
    BrowserGraphQLClient::new()
        .execute_data(
            &crate::app::server_url(),
            &document.query,
            RequestOptions::new(Endpoint::Core)
                .variables(Value::Object(document.variables))
                .bearer_token(token),
        )
        .await
        .map_err(|error| error.to_string())
}

pub async fn load_record_group_counts(
    token: &str,
    object: &ObjectMetadata,
    field: &front_core::projection::FieldMetadata,
    filter: Option<Value>,
) -> Result<Vec<(Option<String>, usize)>, String> {
    let options = field
        .options
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|option| option.get("value").and_then(Value::as_str))
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    let mut counts = HashMap::<Option<String>, usize>::new();
    for value in &options {
        counts.insert(Some(value.clone()), 0);
    }
    counts.insert(None, 0);

    let mut after = None;
    loop {
        let include_total_count = after.is_none();
        let response = load_records(
            token,
            object,
            after,
            filter.clone(),
            None,
            0,
            include_total_count,
        )
        .await?;
        for record in records_from_response(&response, &object.name_plural) {
            let value = record
                .get(&field.name)
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .map(str::to_string);
            *counts.entry(value).or_default() += 1;
        }
        let connection = response
            .get(&object.name_plural)
            .ok_or_else(|| format!("The {} records were not returned", object.label_plural))?;
        if !connection["pageInfo"]["hasNextPage"]
            .as_bool()
            .unwrap_or_default()
        {
            break;
        }
        after = end_cursor(&response, &object.name_plural);
        if after.is_none() {
            return Err(format!(
                "The {} records did not include a next cursor",
                object.label_plural
            ));
        }
    }

    let mut ordered_counts = options
        .into_iter()
        .map(|value| {
            let count = counts
                .get(&Some(value.clone()))
                .copied()
                .unwrap_or_default();
            (Some(value), count)
        })
        .collect::<Vec<_>>();
    if field.is_nullable || counts.get(&None).copied().unwrap_or_default() > 0 {
        ordered_counts.push((None, counts.get(&None).copied().unwrap_or_default()));
    }
    Ok(ordered_counts)
}

pub async fn load_relation_options(
    token: &str,
    object: &ObjectMetadata,
) -> Result<HashMap<String, Vec<Value>>, String> {
    let mut options = HashMap::new();
    for field in editable_fields(object) {
        let Some(relation) = &field.relation else {
            continue;
        };
        if relation.relation_type != "MANY_TO_ONE" {
            continue;
        }
        let target = relation.target_object_metadata.as_ref();
        let response = load_records(token, target, None, None, None, 1, false).await?;
        options.insert(
            field.name.clone(),
            records_from_response(&response, &target.name_plural),
        );
    }
    Ok(options)
}

pub fn records_from_response(response: &Value, plural: &str) -> Vec<Value> {
    response[plural]["edges"]
        .as_array()
        .map(|edges| {
            edges
                .iter()
                .filter_map(|edge| edge.get("node").cloned())
                .collect()
        })
        .unwrap_or_default()
}

pub async fn create_record(
    token: &str,
    object: &ObjectMetadata,
    data: Value,
) -> Result<Value, String> {
    let document = front_core::query_builder::create_one_mutation(object, data)
        .map_err(|error| error.to_string())?;
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &crate::app::server_url(),
            &document.query,
            RequestOptions::new(Endpoint::Core)
                .variables(Value::Object(document.variables))
                .bearer_token(token),
        )
        .await
        .map_err(|error| error.to_string())?;
    response
        .get(format!("create{}", pascal_case(&object.name_singular)))
        .cloned()
        .ok_or_else(|| "The create mutation returned no record".to_string())
}

pub async fn update_record(
    token: &str,
    object: &ObjectMetadata,
    id: &str,
    data: Value,
) -> Result<Value, String> {
    let document = front_core::query_builder::update_one_mutation(object, id.to_string(), data)
        .map_err(|error| error.to_string())?;
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &crate::app::server_url(),
            &document.query,
            RequestOptions::new(Endpoint::Core)
                .variables(Value::Object(document.variables))
                .bearer_token(token),
        )
        .await
        .map_err(|error| error.to_string())?;
    response
        .get(format!("update{}", pascal_case(&object.name_singular)))
        .cloned()
        .ok_or_else(|| "The update mutation returned no record".to_string())
}

pub fn end_cursor(response: &Value, plural: &str) -> Option<String> {
    response[plural]["pageInfo"]["endCursor"]
        .as_str()
        .map(str::to_string)
}

const UPDATE_VIEW_MUTATION: &str = r#"mutation UpdateView($id: String!, $input: UpdateViewInput!) { updateView(id: $id, input: $input) { id name position } }"#;
const CREATE_VIEW_MUTATION: &str = r#"mutation CreateView($input: CreateViewInput!) { createView(input: $input) { id name key type icon position visibility objectMetadataId } }"#;
const CREATE_MANY_VIEW_FIELDS_MUTATION: &str = r#"mutation CreateManyViewFields($inputs: [CreateViewFieldInput!]!) { createManyViewFields(inputs: $inputs) { id fieldMetadataId viewId isVisible position size isActive } }"#;
const CREATE_VIEW_FIELD_MUTATION: &str = r#"mutation CreateViewField($input: CreateViewFieldInput!) { createViewField(input: $input) { id fieldMetadataId viewId isVisible position size isActive } }"#;
const UPDATE_VIEW_FIELD_MUTATION: &str = r#"mutation UpdateViewField($input: UpdateViewFieldInput!) { updateViewField(input: $input) { id fieldMetadataId viewId isVisible position size isActive } }"#;
const CREATE_VIEW_FILTER_MUTATION: &str = r#"mutation CreateViewFilter($input: CreateViewFilterInput!) { createViewFilter(input: $input) { id fieldMetadataId operand value viewId } }"#;
const DESTROY_VIEW_FILTER_MUTATION: &str = r#"mutation DestroyViewFilter($input: DestroyViewFilterInput!) { destroyViewFilter(input: $input) { id } }"#;
const CREATE_VIEW_SORT_MUTATION: &str = r#"mutation CreateViewSort($input: CreateViewSortInput!) { createViewSort(input: $input) { id fieldMetadataId direction viewId } }"#;
const DESTROY_VIEW_SORT_MUTATION: &str =
    r#"mutation DestroyViewSort($input: DestroyViewSortInput!) { destroyViewSort(input: $input) }"#;

pub const DEFAULT_VIEW_FIELD_SIZE: i32 = 100;

async fn metadata_mutation(token: &str, document: &str, variables: Value) -> Result<Value, String> {
    BrowserGraphQLClient::new()
        .execute_data(
            &crate::app::server_url(),
            document,
            RequestOptions::new(Endpoint::Metadata)
                .variables(variables)
                .bearer_token(token),
        )
        .await
        .map_err(|error| error.to_string())
}

pub fn view_icon_for_type(view_type: &str) -> &'static str {
    match view_type {
        "KANBAN" | "KANBAN_WIDGET" => "IconLayoutKanban",
        "CALENDAR" | "CALENDAR_WIDGET" => "IconCalendar",
        "LIST" | "LIST_WIDGET" => "IconLayoutList",
        _ => "IconTable",
    }
}

pub enum ViewFieldVisibilityChange {
    Update {
        id: String,
        is_visible: bool,
    },
    Create {
        view_id: String,
        field_metadata_id: String,
        is_visible: bool,
        size: i32,
        position: f64,
    },
}

pub fn view_field_visibility_change(
    view_id: &str,
    field_metadata_id: &str,
    is_visible: bool,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> ViewFieldVisibilityChange {
    let existing = view_metadata.view_fields.iter().find(|field| {
        field.view_id == view_id && field.field_metadata_id == field_metadata_id && field.is_active
    });

    if let Some(field) = existing {
        return ViewFieldVisibilityChange::Update {
            id: field.id.clone(),
            is_visible,
        };
    }

    let last_position = view_metadata
        .view_fields
        .iter()
        .filter(|field| field.view_id == view_id)
        .map(|field| field.position)
        .fold(0.0_f64, f64::max);

    ViewFieldVisibilityChange::Create {
        view_id: view_id.to_string(),
        field_metadata_id: field_metadata_id.to_string(),
        is_visible,
        size: DEFAULT_VIEW_FIELD_SIZE,
        position: last_position + 1.0,
    }
}

pub async fn set_view_field_visibility(
    token: &str,
    view_id: &str,
    field_metadata_id: &str,
    is_visible: bool,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Result<(), String> {
    match view_field_visibility_change(view_id, field_metadata_id, is_visible, view_metadata) {
        ViewFieldVisibilityChange::Update { id, is_visible } => {
            metadata_mutation(
                token,
                UPDATE_VIEW_FIELD_MUTATION,
                json!({ "input": { "id": id, "update": { "isVisible": is_visible } } }),
            )
            .await?;
        }
        ViewFieldVisibilityChange::Create {
            view_id,
            field_metadata_id,
            is_visible,
            size,
            position,
        } => {
            metadata_mutation(
                token,
                CREATE_VIEW_FIELD_MUTATION,
                json!({ "input": {
                    "viewId": view_id,
                    "fieldMetadataId": field_metadata_id,
                    "isVisible": is_visible,
                    "size": size,
                    "position": position,
                }}),
            )
            .await?;
        }
    }

    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct ViewFilterPayload {
    pub field_metadata_id: String,
    pub operand: String,
    pub value: Option<Value>,
    pub sub_field_name: Option<String>,
}

pub fn view_filter_payloads(
    object: &front_core::projection::ObjectMetadata,
    rules: &[crate::record_filters::FilterRule],
) -> (Vec<ViewFilterPayload>, Vec<String>) {
    let mut payloads = Vec::new();
    let mut unsupported = Vec::new();

    for rule in rules {
        let (field_name, sub_field_name) = match rule.field.split_once('.') {
            Some((name, sub_field)) => (name.to_string(), Some(sub_field.to_string())),
            None => (rule.field.clone(), None),
        };
        let Some(field) = object
            .fields_list
            .iter()
            .find(|field| field.name == field_name)
        else {
            unsupported.push(rule.field.clone());
            continue;
        };
        let operand = match rule.operator {
            crate::record_filters::FilterOperator::Eq => "IS",
            crate::record_filters::FilterOperator::NotEq => "IS_NOT",
            crate::record_filters::FilterOperator::Contains => "CONTAINS",
            crate::record_filters::FilterOperator::IsEmpty => "IS_EMPTY",
            crate::record_filters::FilterOperator::IsNotEmpty => "IS_NOT_EMPTY",
            crate::record_filters::FilterOperator::LessThanOrEqual => "LESS_THAN_OR_EQUAL",
            crate::record_filters::FilterOperator::GreaterThanOrEqual => "GREATER_THAN_OR_EQUAL",
            crate::record_filters::FilterOperator::LessThan => "IS_BEFORE",
            crate::record_filters::FilterOperator::GreaterThan
            | crate::record_filters::FilterOperator::StartsWith
            | crate::record_filters::FilterOperator::EndsWith => {
                unsupported.push(rule.field.clone());
                continue;
            }
        };
        let value = match operand {
            "IS_EMPTY" | "IS_NOT_EMPTY" => None,
            _ => Some(Value::String(rule.value.clone())),
        };

        payloads.push(ViewFilterPayload {
            field_metadata_id: field.id.clone(),
            operand: operand.to_string(),
            value,
            sub_field_name,
        });
    }

    (payloads, unsupported)
}

pub async fn rename_view(token: &str, view_id: &str, name: &str) -> Result<(), String> {
    metadata_mutation(
        token,
        UPDATE_VIEW_MUTATION,
        json!({ "id": view_id, "input": { "name": name } }),
    )
    .await?;

    Ok(())
}

pub async fn move_view(token: &str, view_id: &str, position: f64) -> Result<(), String> {
    metadata_mutation(
        token,
        UPDATE_VIEW_MUTATION,
        json!({ "id": view_id, "input": { "position": position } }),
    )
    .await?;

    Ok(())
}

pub async fn set_view_filters(
    token: &str,
    view_id: &str,
    filters: &[ViewFilterPayload],
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Result<(), String> {
    for filter in view_metadata.filters_for_view(view_id) {
        metadata_mutation(
            token,
            DESTROY_VIEW_FILTER_MUTATION,
            json!({ "input": { "id": filter.id } }),
        )
        .await?;
    }

    for (position, filter) in filters.iter().enumerate() {
        metadata_mutation(
            token,
            CREATE_VIEW_FILTER_MUTATION,
            json!({ "input": {
                "viewId": view_id,
                "fieldMetadataId": filter.field_metadata_id,
                "operand": filter.operand,
                "value": filter.value.clone().unwrap_or(Value::Null),
                "subFieldName": filter.sub_field_name,
                "positionInViewFilterGroup": position as f64,
            }}),
        )
        .await?;
    }

    Ok(())
}

pub async fn set_view_sort(
    token: &str,
    view_id: &str,
    field_metadata_id: &str,
    direction: &str,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Result<(), String> {
    for sort in view_metadata.sorts_for_view(view_id) {
        metadata_mutation(
            token,
            DESTROY_VIEW_SORT_MUTATION,
            json!({ "input": { "id": sort.id } }),
        )
        .await?;
    }

    metadata_mutation(
        token,
        CREATE_VIEW_SORT_MUTATION,
        json!({ "input": {
            "viewId": view_id,
            "fieldMetadataId": field_metadata_id,
            "direction": direction,
        }}),
    )
    .await?;

    Ok(())
}

pub async fn create_view_from_current(
    token: &str,
    source: &front_core::metadata_store::MinimalView,
    name: &str,
    view_type: &str,
    is_private: bool,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Result<Value, String> {
    let created = metadata_mutation(
        token,
        CREATE_VIEW_MUTATION,
        json!({ "input": {
            "objectMetadataId": source.object_metadata_id,
            "name": name,
            "icon": view_icon_for_type(view_type),
            "type": view_type,
            "isPrivate": is_private,
        }}),
    )
    .await?;
    let view = created
        .get("createView")
        .cloned()
        .ok_or_else(|| "The createView mutation returned no view".to_string())?;
    let view_id = view["id"]
        .as_str()
        .ok_or_else(|| "The createView mutation returned no id".to_string())?
        .to_string();

    let fields = view_metadata
        .view_fields
        .iter()
        .filter(|field| field.view_id == source.id && field.is_active)
        .map(|field| {
            let mut input = json!({
                "viewId": view_id,
                "fieldMetadataId": field.field_metadata_id,
                "isVisible": field.is_visible,
                "isCanonical": field.is_canonical.unwrap_or(true),
                "position": field.position,
                "relationTargetFieldMetadataId": field.relation_target_field_metadata_id,
                "viewFieldGroupId": field.view_field_group_id,
            });
            if field.size > 0 {
                input["size"] = json!(field.size);
            }
            if let Some(operation) = &field.aggregate_operation {
                input["aggregateOperation"] = json!(operation);
            }
            input
        })
        .collect::<Vec<Value>>();

    if !fields.is_empty() {
        metadata_mutation(
            token,
            CREATE_MANY_VIEW_FIELDS_MUTATION,
            json!({ "inputs": fields }),
        )
        .await?;
    }

    for filter in view_metadata.filters_for_view(&source.id) {
        metadata_mutation(
            token,
            CREATE_VIEW_FILTER_MUTATION,
            json!({ "input": {
                "viewId": view_id,
                "fieldMetadataId": filter.field_metadata_id,
                "operand": filter.operand,
                "value": filter.value,
                "subFieldName": filter.sub_field_name,
            }}),
        )
        .await?;
    }

    for sort in view_metadata.sorts_for_view(&source.id) {
        metadata_mutation(
            token,
            CREATE_VIEW_SORT_MUTATION,
            json!({ "input": {
                "viewId": view_id,
                "fieldMetadataId": sort.field_metadata_id,
                "direction": sort.direction,
                "subFieldName": sort.sub_field_name,
            }}),
        )
        .await?;
    }

    Ok(view)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view_metadata() -> front_core::metadata_store::RecordViewMetadata {
        serde_json::from_value(serde_json::json!({
            "viewFields": [
                {"id": "field-1", "viewId": "view-1", "fieldMetadataId": "name", "position": 0, "isVisible": true, "isActive": true},
                {"id": "field-2", "viewId": "view-1", "fieldMetadataId": "emails", "position": 3, "isVisible": true, "isActive": true},
                {"id": "field-3", "viewId": "view-2", "fieldMetadataId": "company", "position": 9, "isVisible": true, "isActive": true}
            ]
        }))
        .expect("view metadata")
    }

    #[test]
    fn an_existing_view_field_is_updated_in_place() {
        let change = view_field_visibility_change("view-1", "name", false, &view_metadata());

        assert!(matches!(
            change,
            ViewFieldVisibilityChange::Update { id, is_visible }
                if id == "field-1" && !is_visible
        ));
    }

    #[test]
    fn a_new_column_is_created_after_the_last_position_with_size_one_hundred() {
        let change = view_field_visibility_change("view-1", "company", true, &view_metadata());

        assert!(matches!(
            change,
            ViewFieldVisibilityChange::Create {
                view_id,
                field_metadata_id,
                is_visible: true,
                size: 100,
                position: 4.0,
            } if view_id == "view-1" && field_metadata_id == "company"
        ));
    }

    #[test]
    fn the_last_position_only_counts_the_fields_of_the_same_view() {
        let change = view_field_visibility_change("view-2", "name", true, &view_metadata());

        assert!(matches!(
            change,
            ViewFieldVisibilityChange::Create { position: 10.0, .. }
        ));
    }

    #[test]
    fn view_filter_payloads_use_the_upstream_operands_and_report_what_cannot_be_saved() {
        let object: front_core::projection::ObjectMetadata = serde_json::from_value(serde_json::json!({
            "nameSingular": "person",
            "namePlural": "people",
            "fieldsList": [
                {"id": "name-id", "name": "name", "label": "Name", "type": "FULL_NAME", "isActive": true},
                {"id": "job-id", "name": "jobTitle", "label": "Job title", "type": "TEXT", "isActive": true}
            ]
        }))
        .expect("the object metadata");

        let rules = vec![
            crate::record_filters::FilterRule {
                field: "jobTitle".to_string(),
                operator: crate::record_filters::FilterOperator::Eq,
                value: "Engineer".to_string(),
            },
            crate::record_filters::FilterRule {
                field: "jobTitle".to_string(),
                operator: crate::record_filters::FilterOperator::Contains,
                value: "Eng".to_string(),
            },
            crate::record_filters::FilterRule {
                field: "jobTitle".to_string(),
                operator: crate::record_filters::FilterOperator::IsEmpty,
                value: String::new(),
            },
            crate::record_filters::FilterRule {
                field: "name.firstName".to_string(),
                operator: crate::record_filters::FilterOperator::LessThan,
                value: "M".to_string(),
            },
            crate::record_filters::FilterRule {
                field: "jobTitle".to_string(),
                operator: crate::record_filters::FilterOperator::StartsWith,
                value: "Eng".to_string(),
            },
        ];

        let (payloads, unsupported) = view_filter_payloads(&object, &rules);

        assert_eq!(
            payloads,
            vec![
                ViewFilterPayload {
                    field_metadata_id: "job-id".to_string(),
                    operand: "IS".to_string(),
                    value: Some(serde_json::json!("Engineer")),
                    sub_field_name: None,
                },
                ViewFilterPayload {
                    field_metadata_id: "job-id".to_string(),
                    operand: "CONTAINS".to_string(),
                    value: Some(serde_json::json!("Eng")),
                    sub_field_name: None,
                },
                ViewFilterPayload {
                    field_metadata_id: "job-id".to_string(),
                    operand: "IS_EMPTY".to_string(),
                    value: None,
                    sub_field_name: None,
                },
                ViewFilterPayload {
                    field_metadata_id: "name-id".to_string(),
                    operand: "IS_BEFORE".to_string(),
                    value: Some(serde_json::json!("M")),
                    sub_field_name: Some("firstName".to_string()),
                },
            ]
        );
        assert_eq!(unsupported, vec!["jobTitle".to_string()]);
    }

    #[test]
    fn metadata_invalidation_clears_data_errors_and_inflight_markers() {
        let cache = WorkspaceMetadata::new();
        cache.loaded_token.set(Some("token-a".to_string()));
        cache.data.set(Some(RecordMetadata::default()));
        cache.loading_token.set(Some("token-b".to_string()));
        cache.error_token.set(Some("token-c".to_string()));
        cache.error.set(Some("offline".to_string()));
        let generation = cache.generation.get_untracked();
        let revision = cache.revision.get_untracked();

        cache.invalidate();

        assert_eq!(cache.generation.get_untracked(), generation + 1);
        assert_eq!(cache.revision.get_untracked(), revision + 1);
        assert!(cache.loaded_token.get_untracked().is_none());
        assert!(cache.loading_token.get_untracked().is_none());
        assert!(cache.error_token.get_untracked().is_none());
        assert!(cache.error.get_untracked().is_none());
        assert!(cache.data.get_untracked().is_none());
    }
}
