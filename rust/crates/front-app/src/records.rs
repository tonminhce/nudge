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
use serde_json::Value;

const OBJECTS_QUERY: &str = r#"query { objects(paging: { first: 100 }, filter: {}) { edges { node { id nameSingular namePlural labelSingular labelPlural labelIdentifierFieldMetadataId duplicateCriteria icon isActive isSystem isRemote isSearchable isUIEditable isUICreatable fieldsList { id name label description icon type defaultValue options settings isActive isSystem isUIEditable isNullable isSearchable relation { type targetObjectMetadata { id nameSingular namePlural labelIdentifierFieldMetadataId fieldsList { id name label type isActive isSystem } } } morphId } } } } }"#;
const VIEWS_QUERY: &str = r#"query { views(paging: { first: 200 }, filter: {}) { edges { node { id name key objectMetadataId } } } }"#;
const VIEW_FIELDS_QUERY: &str = r#"query { viewFields(paging: { first: 2000 }, filter: {}) { edges { node { id fieldMetadataId viewId isVisible position size isActive } } } }"#;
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

#[cfg(test)]
mod tests {
    use super::*;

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
