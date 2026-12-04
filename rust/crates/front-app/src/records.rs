use std::cell::Cell;
use std::collections::HashMap;
use std::collections::HashSet;
use std::rc::Rc;

use front_core::client::BrowserGraphQLClient;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::projection::ObjectMetadata;
use front_core::query_builder::aggregate_query;
use front_core::query_builder::find_many_query;
use front_core::query_builder::pascal_case;
use front_core::query_builder::FindManyArgs;
use front_core::query_builder::GraphQLDocument;
use front_core::record_fields::display_field_value;
use front_core::record_fields::editable_fields;
use futures_util::stream::{self, StreamExt, TryStreamExt};
use leptos::prelude::GetUntracked;
use leptos::prelude::RwSignal;
use leptos::prelude::Set;
use leptos::prelude::Update;
use serde_json::json;
use serde_json::Value;

use crate::record_filters::combine_filters;

const OBJECTS_QUERY: &str = r#"query { objects(paging: { first: 100 }, filter: {}) { edges { node { id nameSingular namePlural labelSingular labelPlural labelIdentifierFieldMetadataId duplicateCriteria icon color isActive isSystem isRemote isSearchable isUIEditable isUICreatable fieldsList { id name label description icon type defaultValue options settings isActive isSystem isUIEditable isNullable isSearchable relation { type targetObjectMetadata { id nameSingular namePlural labelIdentifierFieldMetadataId fieldsList { id name label type isActive isSystem } } } morphId } } } } }"#;
const VIEWS_OPERATION_NAMES: &[&str] = &[
    "FindAllViews",
    "FindFieldsWidgetViews",
    "FindTableWidgetViews",
];
const VIEW_TYPE_BATCHES: &[&[&str]] = &[
    &["TABLE", "KANBAN", "CALENDAR", "LIST"],
    &["FIELDS_WIDGET"],
    &[
        "TABLE_WIDGET",
        "KANBAN_WIDGET",
        "LIST_WIDGET",
        "CALENDAR_WIDGET",
    ],
];
const VIEWS_SELECTION: &str = "id name key objectMetadataId position type icon visibility createdByUserWorkspaceId mainGroupByFieldMetadataId shouldHideEmptyGroups isCompact kanbanAggregateOperation kanbanAggregateOperationFieldMetadataId shouldDisplayGroupsAsTabs kanbanColumnWidth groupLoadLimit anyFieldFilterValue calendarFieldMetadataId calendarEndFieldMetadataId calendarLayout applicationId universalIdentifier isActive viewFields { id fieldMetadataId viewId isVisible position size isActive isCanonical aggregateOperation viewFieldGroupId relationTargetFieldMetadataId } viewFieldGroups { id name position isVisible viewId isActive viewFields { id fieldMetadataId viewId isVisible position size isActive isCanonical aggregateOperation viewFieldGroupId relationTargetFieldMetadataId } } viewFilters { id fieldMetadataId operand value viewFilterGroupId positionInViewFilterGroup subFieldName viewId relationTargetFieldMetadataId } viewFilterGroups { id parentViewFilterGroupId logicalOperator positionInViewFilterGroup viewId } viewSorts { id fieldMetadataId direction viewId subFieldName relationTargetFieldMetadataId } viewGroups { id viewId fieldValue position isVisible }";

fn views_query(operation_name: &str) -> String {
    format!("query {operation_name}($viewTypes: [ViewType!]) {{ getViews(viewTypes: $viewTypes) {{ {VIEWS_SELECTION} }} }}")
}

fn view_types_for(operation_name: &str) -> Value {
    let index = VIEWS_OPERATION_NAMES
        .iter()
        .position(|name| *name == operation_name)
        .unwrap_or(0);
    let types: Vec<Value> = VIEW_TYPE_BATCHES[index]
        .iter()
        .map(|view_type| Value::String((*view_type).to_string()))
        .collect();

    Value::Array(types)
}
const COMMAND_MENU_ITEMS_OPERATION: &str = "FindManyCommandMenuItems";
const COMMAND_MENU_ITEMS_QUERY: &str = concat!(
    "query FindManyCommandMenuItems { commandMenuItems { ...CommandMenuItemFields __typename } } ",
    "fragment CommandMenuItemFields on CommandMenuItem { id universalIdentifier applicationId ",
    "coreWorkflowVersionId workflowVersionId frontComponentId ",
    "frontComponent { id name isHeadless __typename } engineComponentKey label icon shortLabel ",
    "position isPinned payload { ... on PathCommandMenuItemPayload { path __typename } __typename } ",
    "hotKeys conditionalAvailabilityExpression conditionalPinnedExpression availabilityType ",
    "availabilityObjectMetadataId availabilityCoreObjectName navigationTargetObjectMetadataId ",
    "pageLayoutId isActive __typename }",
);
const GROUP_COUNT_CONCURRENCY: usize = 4;
const RELATION_GROUP_LABEL_BATCH_SIZE: usize = 50;
pub const KANBAN_RECORDS_PER_GROUP: usize = 10;

#[derive(Clone)]
pub struct RecordScanCancellation {
    cancelled: Rc<Cell<bool>>,
    #[cfg(target_arch = "wasm32")]
    abort_controller: Option<web_sys::AbortController>,
}

impl Default for RecordScanCancellation {
    fn default() -> Self {
        Self::new()
    }
}

impl RecordScanCancellation {
    pub fn new() -> Self {
        Self {
            cancelled: Rc::new(Cell::new(false)),
            #[cfg(target_arch = "wasm32")]
            abort_controller: web_sys::AbortController::new().ok(),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.set(true);
        #[cfg(target_arch = "wasm32")]
        if let Some(controller) = &self.abort_controller {
            controller.abort();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.get()
    }

    fn ensure_active(&self) -> Result<(), String> {
        if self.is_cancelled() {
            Err(String::from("Record scan cancelled"))
        } else {
            Ok(())
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn abort_signal(&self) -> Option<web_sys::AbortSignal> {
        self.abort_controller
            .as_ref()
            .map(web_sys::AbortController::signal)
    }
}

#[derive(Clone, Default)]
pub struct RecordPageArgs {
    pub after: Option<String>,
    pub filter: Option<Value>,
    pub order_by: Option<Value>,
    pub depth: usize,
    pub limit: Option<usize>,
}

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
    let mut view_metadata = front_core::metadata_store::RecordViewMetadata::default();

    for operation_name in VIEWS_OPERATION_NAMES {
        let response = BrowserGraphQLClient::new()
            .execute_data(
                &crate::app::server_url(),
                &views_query(operation_name),
                options
                    .clone()
                    .operation_name(*operation_name)
                    .variables(json!({ "viewTypes": view_types_for(operation_name) })),
            )
            .await
            .map_err(|error| error.to_string())?;

        view_metadata
            .merge(front_core::metadata_store::RecordViewMetadata::from_response(&response));
    }

    Ok(RecordMetadata {
        objects: ObjectMetadata::from_metadata_response(&objects_response),
        view_metadata,
    })
}

fn command_menu_request_options(token: &str) -> RequestOptions {
    RequestOptions::new(Endpoint::Metadata)
        .operation_name(COMMAND_MENU_ITEMS_OPERATION)
        .bearer_token(token)
}

pub async fn load_command_menu_items(
    token: &str,
) -> Result<Vec<front_core::metadata_store::CommandMenuItem>, String> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &crate::app::server_url(),
            COMMAND_MENU_ITEMS_QUERY,
            command_menu_request_options(token),
        )
        .await
        .map_err(|error| error.to_string())?;
    Ok(front_core::metadata_store::command_menu_items_from_response(&response))
}

pub async fn load_records(
    token: &str,
    object: &ObjectMetadata,
    args: RecordPageArgs,
) -> Result<Value, String> {
    load_records_page(token, object, args, None).await
}

pub async fn load_records_cancellable(
    token: &str,
    object: &ObjectMetadata,
    args: RecordPageArgs,
    cancellation: &RecordScanCancellation,
) -> Result<Value, String> {
    load_records_page(token, object, args, Some(cancellation.clone())).await
}

pub async fn load_record_total_count(
    token: &str,
    object: &ObjectMetadata,
    filter: Option<Value>,
    cancellation: &RecordScanCancellation,
) -> Result<i64, String> {
    cancellation.ensure_active()?;
    let document = aggregate_query(object, filter).map_err(|error| error.to_string())?;
    let response = execute_core_document(token, &document, Some(cancellation)).await?;
    cancellation.ensure_active()?;

    Ok(response[object.name_plural.as_str()]["totalCount"]
        .as_i64()
        .unwrap_or(0))
}

async fn execute_core_document(
    token: &str,
    document: &GraphQLDocument,
    cancellation: Option<&RecordScanCancellation>,
) -> Result<Value, String> {
    let client = BrowserGraphQLClient::new();
    let options = RequestOptions::new(Endpoint::Core)
        .operation_name(document.operation_name.clone())
        .variables(Value::Object(document.variables.clone()))
        .bearer_token(token);
    #[cfg(target_arch = "wasm32")]
    if let Some(signal) = cancellation.and_then(RecordScanCancellation::abort_signal) {
        return client
            .execute_data_with_abort_signal(
                &crate::app::server_url(),
                &document.query,
                options,
                &signal,
            )
            .await
            .map_err(|error| error.to_string());
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = cancellation;
    client
        .execute_data(&crate::app::server_url(), &document.query, options)
        .await
        .map_err(|error| error.to_string())
}

async fn load_records_page(
    token: &str,
    object: &ObjectMetadata,
    args: RecordPageArgs,
    cancellation: Option<RecordScanCancellation>,
) -> Result<Value, String> {
    let RecordPageArgs {
        after,
        filter,
        order_by,
        depth,
        limit,
    } = args;
    if let Some(cancellation) = cancellation.as_ref() {
        cancellation.ensure_active()?;
    }
    let document = find_many_query(
        object,
        FindManyArgs {
            limit,
            after,
            filter,
            order_by,
            depth,
            ..Default::default()
        },
    )
    .map_err(|error| error.to_string())?;
    execute_core_document(token, &document, cancellation.as_ref()).await
}

fn record_group_filter(
    filter: Option<Value>,
    field: &front_core::projection::FieldMetadata,
    field_value: Option<&str>,
) -> Value {
    let relation = field.field_type == "RELATION"
        && field
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE");
    let field_name = if relation {
        format!("{}Id", field.name)
    } else {
        field.name.clone()
    };
    let group_filter = match field_value {
        Some(value) => serde_json::json!({ (field_name.as_str()): { "eq": value } }),
        None if relation => serde_json::json!({ (field_name.as_str()): { "is": "NULL" } }),
        None => serde_json::json!({
            "or": [
                { (field_name.as_str()): { "is": "NULL" } },
                { (field_name.as_str()): { "eq": "" } },
            ]
        }),
    };
    combine_filters(filter.into_iter().chain([group_filter]).collect())
        .expect("a group count filter has a group predicate")
}

pub async fn load_record_group_counts(
    token: &str,
    object: &ObjectMetadata,
    field: &front_core::projection::FieldMetadata,
    group_values: Vec<Option<String>>,
    filter: Option<Value>,
    cancellation: &RecordScanCancellation,
) -> Result<Vec<(Option<String>, usize)>, String> {
    let is_relation = field.field_type == "RELATION"
        && field
            .relation
            .as_ref()
            .is_some_and(|relation| relation.relation_type == "MANY_TO_ONE");
    if field.field_type != "SELECT" && !is_relation {
        return Ok(Vec::new());
    }
    cancellation.ensure_active()?;
    let mut group_values = group_values;
    let mut seen = HashSet::new();
    group_values.retain(|value| seen.insert(value.clone()));
    if group_values.is_empty() {
        return Ok(Vec::new());
    }
    let token = token.to_string();
    let object = object.clone();
    let field = field.clone();
    let cancellation = cancellation.clone();
    let counts = stream::iter(group_values.iter().cloned().map(|value| {
        let token = token.clone();
        let object = object.clone();
        let field = field.clone();
        let filter = filter.clone();
        let cancellation = cancellation.clone();
        async move {
            cancellation.ensure_active()?;
            let group_filter = record_group_filter(filter, &field, value.as_deref());
            let response = load_records_page(
                &token,
                &object,
                RecordPageArgs {
                    filter: Some(group_filter),
                    depth: 0,
                    ..Default::default()
                },
                Some(cancellation.clone()),
            )
            .await?;
            let count = response[object.name_plural.as_str()]["totalCount"]
                .as_u64()
                .ok_or_else(|| {
                    format!("The {} group count was not returned", object.label_plural)
                })? as usize;
            Ok::<_, String>((value, count))
        }
    }))
    .buffer_unordered(GROUP_COUNT_CONCURRENCY)
    .try_collect::<Vec<_>>()
    .await?;
    cancellation.ensure_active()?;
    let counts = counts.into_iter().collect::<HashMap<_, _>>();

    let ordered_counts = group_values
        .into_iter()
        .map(|value| {
            let count = counts.get(&value).copied().unwrap_or_default();
            (value, count)
        })
        .collect();
    Ok(ordered_counts)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KanbanGroupPage {
    pub value: Option<String>,
    pub records: Vec<Value>,
    pub cursor: Option<String>,
}

impl KanbanGroupPage {
    pub fn shows_load_more(&self, loaded: usize) -> bool {
        self.cursor.is_some() && loaded >= KANBAN_RECORDS_PER_GROUP
    }
}

#[derive(Clone, Debug)]
pub struct KanbanGroupQuery {
    pub object: ObjectMetadata,
    pub field: front_core::projection::FieldMetadata,
    pub filter: Option<Value>,
    pub order_by: Option<Value>,
    pub depth: usize,
}

pub async fn load_group_records_page(
    token: &str,
    query: &KanbanGroupQuery,
    value: Option<&str>,
    after: Option<String>,
    cancellation: &RecordScanCancellation,
) -> Result<KanbanGroupPage, String> {
    cancellation.ensure_active()?;
    let response = load_records_page(
        token,
        &query.object,
        RecordPageArgs {
            after,
            filter: Some(record_group_filter(
                query.filter.clone(),
                &query.field,
                value,
            )),
            order_by: query.order_by.clone(),
            depth: query.depth,
            limit: Some(KANBAN_RECORDS_PER_GROUP),
        },
        Some(cancellation.clone()),
    )
    .await?;
    cancellation.ensure_active()?;

    Ok(KanbanGroupPage {
        value: value.map(str::to_string),
        records: records_from_response(&response, &query.object.name_plural),
        cursor: end_cursor(&response, &query.object.name_plural),
    })
}

pub async fn load_kanban_group_pages(
    token: &str,
    query: &KanbanGroupQuery,
    group_values: Vec<Option<String>>,
    cancellation: &RecordScanCancellation,
) -> Result<Vec<KanbanGroupPage>, String> {
    let group_values = unique_group_values(group_values);
    if group_values.is_empty() {
        return Ok(Vec::new());
    }
    cancellation.ensure_active()?;
    let token = token.to_string();
    let query = query.clone();
    let cancellation = cancellation.clone();
    let pages = stream::iter(group_values.iter().cloned().map(|value| {
        let token = token.clone();
        let query = query.clone();
        let cancellation = cancellation.clone();
        async move {
            cancellation.ensure_active()?;
            load_group_records_page(&token, &query, value.as_deref(), None, &cancellation).await
        }
    }))
    .buffer_unordered(GROUP_COUNT_CONCURRENCY)
    .try_collect::<Vec<_>>()
    .await?;
    cancellation.ensure_active()?;

    Ok(align_group_pages(&group_values, pages))
}

fn unique_group_values(group_values: Vec<Option<String>>) -> Vec<Option<String>> {
    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for value in group_values {
        if seen.insert(value.clone()) {
            unique.push(value);
        }
    }
    unique
}

fn align_group_pages(
    group_values: &[Option<String>],
    pages: Vec<KanbanGroupPage>,
) -> Vec<KanbanGroupPage> {
    let mut pages_by_value = pages
        .into_iter()
        .map(|page| (page.value.clone(), page))
        .collect::<HashMap<_, _>>();
    group_values
        .iter()
        .cloned()
        .map(|value| {
            pages_by_value.remove(&value).unwrap_or(KanbanGroupPage {
                value,
                records: Vec::new(),
                cursor: None,
            })
        })
        .collect()
}

fn relation_group_label_batches(group_values: &[Option<String>]) -> Vec<Vec<String>> {
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    for id in group_values.iter().flatten() {
        if seen.insert(id.clone()) {
            ids.push(id.clone());
        }
    }
    ids.chunks(RELATION_GROUP_LABEL_BATCH_SIZE)
        .map(|chunk| chunk.to_vec())
        .collect()
}

fn relation_group_labels_from_records(
    target: &ObjectMetadata,
    records: &[Value],
    group_values: &[Option<String>],
) -> HashMap<String, String> {
    let Some(label_field) = target.label_identifier_field() else {
        return HashMap::new();
    };
    let mut labels = group_values
        .iter()
        .flatten()
        .map(|id| (id.clone(), String::from("Deleted")))
        .collect::<HashMap<_, _>>();
    for record in records {
        let Some(id) = record.get("id").and_then(Value::as_str) else {
            continue;
        };
        let label = display_field_value(label_field, &record[&label_field.name]);
        if !label.is_empty() {
            if let Some(value) = labels.get_mut(id) {
                *value = label;
            }
        }
    }
    labels
}

pub async fn load_relation_group_labels(
    token: &str,
    target: &ObjectMetadata,
    group_values: &[Option<String>],
    cancellation: &RecordScanCancellation,
) -> Result<HashMap<String, String>, String> {
    cancellation.ensure_active()?;
    let mut records = Vec::new();
    for ids in relation_group_label_batches(group_values) {
        cancellation.ensure_active()?;
        let response = load_records_cancellable(
            token,
            target,
            RecordPageArgs {
                filter: Some(json!({ "id": { "in": ids } })),
                ..Default::default()
            },
            cancellation,
        )
        .await?;
        records.extend(records_from_response(&response, &target.name_plural));
    }
    cancellation.ensure_active()?;
    Ok(relation_group_labels_from_records(
        target,
        &records,
        group_values,
    ))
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
        let response = load_records(
            token,
            target,
            RecordPageArgs {
                depth: 1,
                ..Default::default()
            },
        )
        .await?;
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

const UPDATE_VIEW_MUTATION: &str = r#"mutation UpdateView($id: String!, $input: UpdateViewInput!) { updateView(id: $id, input: $input) { id name position mainGroupByFieldMetadataId shouldHideEmptyGroups viewGroups { id viewId fieldValue position isVisible } } }"#;
const CREATE_VIEW_MUTATION: &str = r#"mutation CreateView($input: CreateViewInput!) { createView(input: $input) { id name key type icon position visibility objectMetadataId mainGroupByFieldMetadataId shouldHideEmptyGroups viewGroups { id viewId fieldValue position isVisible } } }"#;
const CREATE_MANY_VIEW_FIELDS_MUTATION: &str = r#"mutation CreateManyViewFields($inputs: [CreateViewFieldInput!]!) { createManyViewFields(inputs: $inputs) { id fieldMetadataId viewId isVisible position size isActive } }"#;
const CREATE_VIEW_FIELD_MUTATION: &str = r#"mutation CreateViewField($input: CreateViewFieldInput!) { createViewField(input: $input) { id fieldMetadataId viewId isVisible position size isActive } }"#;
const UPDATE_VIEW_FIELD_MUTATION: &str = r#"mutation UpdateViewField($input: UpdateViewFieldInput!) { updateViewField(input: $input) { id fieldMetadataId viewId isVisible position size isActive } }"#;
const CREATE_VIEW_FILTER_MUTATION: &str = r#"mutation CreateViewFilter($input: CreateViewFilterInput!) { createViewFilter(input: $input) { id fieldMetadataId operand value viewId } }"#;
const DESTROY_VIEW_FILTER_MUTATION: &str = r#"mutation DestroyViewFilter($input: DestroyViewFilterInput!) { destroyViewFilter(input: $input) { id } }"#;
const CREATE_VIEW_FILTER_GROUP_MUTATION: &str = r#"mutation CreateViewFilterGroup($input: CreateViewFilterGroupInput!) { createViewFilterGroup(input: $input) { id viewId parentViewFilterGroupId logicalOperator positionInViewFilterGroup } }"#;
const CREATE_VIEW_SORT_MUTATION: &str = r#"mutation CreateViewSort($input: CreateViewSortInput!) { createViewSort(input: $input) { id fieldMetadataId direction viewId } }"#;
const DESTROY_VIEW_SORT_MUTATION: &str =
    r#"mutation DestroyViewSort($input: DestroyViewSortInput!) { destroyViewSort(input: $input) }"#;
const DESTROY_VIEW_MUTATION: &str =
    r#"mutation DestroyView($id: String!) { destroyView(id: $id) }"#;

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
pub struct ViewFieldPosition {
    pub id: String,
    pub position: f64,
}

pub fn view_field_positions(
    view_id: &str,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Vec<ViewFieldPosition> {
    let mut fields = view_metadata
        .view_fields
        .iter()
        .filter(|field| field.view_id == view_id && field.is_visible && field.is_active)
        .map(|field| ViewFieldPosition {
            id: field.id.clone(),
            position: field.position,
        })
        .collect::<Vec<_>>();
    fields.sort_by(|left, right| {
        left.position
            .partial_cmp(&right.position)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    fields
}

pub fn view_field_id_for(
    view_id: &str,
    field_metadata_id: &str,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Option<String> {
    view_metadata
        .view_fields
        .iter()
        .find(|field| {
            field.view_id == view_id
                && field.field_metadata_id == field_metadata_id
                && field.is_active
        })
        .map(|field| field.id.clone())
}

pub fn column_drag_destination(seam: usize, source_index: usize) -> usize {
    if seam > source_index {
        seam - 1
    } else {
        seam
    }
}

pub fn dragged_view_field_position(
    fields: &[ViewFieldPosition],
    moved_id: &str,
    target_id: &str,
) -> Option<f64> {
    let target_index = fields.iter().position(|field| field.id == target_id)?;
    let target = &fields[target_index];

    if moved_id == target_id {
        return Some(target.position);
    }

    if target_index == 0 {
        return Some(target.position - 1.0);
    }

    let before_target = || fields.get(target_index - 1).map(|field| field.position);
    let after_target = || fields.get(target_index + 1).map(|field| field.position);

    let moved_index = fields.iter().position(|field| field.id == moved_id);
    let Some(moved_index) = moved_index else {
        let before = before_target()?;
        return Some(target.position - (target.position - before) / 2.0);
    };

    if moved_index < target_index {
        let Some(after) = after_target() else {
            return Some(target.position + 1.0);
        };
        return Some(target.position + (after - target.position) / 2.0);
    }

    let Some(before) = before_target() else {
        return Some(target.position - 1.0);
    };

    Some(target.position - (target.position - before) / 2.0)
}

pub fn record_row_drag_enabled(active_sort_count: usize) -> bool {
    active_sort_count == 0
}

pub fn record_row_positions(records: &[Value]) -> Vec<ViewFieldPosition> {
    records
        .iter()
        .filter_map(|record| {
            let id = record["id"].as_str()?;
            Some(ViewFieldPosition {
                id: id.to_string(),
                position: record["position"].as_f64().unwrap_or_default(),
            })
        })
        .collect()
}

pub fn dropped_record_position(
    ordered: &[ViewFieldPosition],
    dragged_id: &str,
    destination_index: usize,
) -> Option<f64> {
    let last = ordered.len().checked_sub(1)?;
    let target = &ordered[destination_index.min(last)];
    dragged_view_field_position(ordered, dragged_id, &target.id)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RecordRowDrop {
    pub source: usize,
    pub destination: usize,
    pub position: f64,
}

pub fn record_row_drop(
    records: &[Value],
    dragged_id: &str,
    seam: usize,
    active_sort_count: usize,
) -> Option<RecordRowDrop> {
    if !record_row_drag_enabled(active_sort_count) {
        return None;
    }
    let ordered = record_row_positions(records);
    let source = ordered.iter().position(|row| row.id == dragged_id)?;
    let destination = column_drag_destination(seam, source);
    if destination == source {
        return None;
    }
    let position = dropped_record_position(&ordered, dragged_id, destination)?;
    Some(RecordRowDrop {
        source,
        destination,
        position,
    })
}

pub fn reorder_records(
    records: &[Value],
    source: usize,
    destination: usize,
) -> Option<Vec<Value>> {
    let mut next = records.to_vec();
    if source >= next.len() {
        return None;
    }
    let record = next.remove(source);
    next.insert(destination.min(next.len()), record);
    Some(next)
}

pub async fn set_view_field_position(
    token: &str,
    view_field_id: &str,
    position: f64,
) -> Result<(), String> {
    metadata_mutation(
        token,
        UPDATE_VIEW_FIELD_MUTATION,
        json!({ "input": { "id": view_field_id, "update": { "position": position } } }),
    )
    .await?;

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

#[derive(Clone, Debug, PartialEq)]
pub struct ViewChildCall {
    pub document: &'static str,
    pub variables: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ViewChildRollback {
    DestroyCreated {
        document: &'static str,
        response_key: &'static str,
    },
    Recreate(ViewChildCall),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ViewChildStep {
    pub call: ViewChildCall,
    pub rollback: Option<ViewChildRollback>,
}

#[derive(Clone, Debug, Default)]
pub struct ViewChildSwap {
    steps: Vec<ViewChildStep>,
    applied: usize,
    rollback: Vec<ViewChildCall>,
}

impl ViewChildSwap {
    pub fn new(steps: Vec<ViewChildStep>) -> Self {
        Self {
            steps,
            ..Default::default()
        }
    }

    pub fn next_call(&self) -> Option<&ViewChildCall> {
        self.steps.get(self.applied).map(|step| &step.call)
    }

    pub fn record_success(&mut self, response: Value) {
        match self
            .steps
            .get(self.applied)
            .and_then(|step| step.rollback.clone())
        {
            Some(ViewChildRollback::Recreate(call)) => self.rollback.push(call),
            Some(ViewChildRollback::DestroyCreated {
                document,
                response_key,
            }) => {
                if let Some(id) = response[response_key]["id"].as_str() {
                    self.rollback.push(ViewChildCall {
                        document,
                        variables: json!({ "input": { "id": id } }),
                    });
                }
            }
            None => {}
        }
        self.applied += 1;
    }

    pub fn rollback_calls(&self) -> Vec<ViewChildCall> {
        self.rollback.iter().rev().cloned().collect()
    }
}

fn create_filter_step(view_id: &str, filter: &ViewFilterPayload, position: usize) -> ViewChildStep {
    ViewChildStep {
        call: ViewChildCall {
            document: CREATE_VIEW_FILTER_MUTATION,
            variables: json!({ "input": {
                "viewId": view_id,
                "fieldMetadataId": filter.field_metadata_id,
                "operand": filter.operand,
                "value": filter.value.clone().unwrap_or(Value::Null),
                "subFieldName": filter.sub_field_name.clone(),
                "positionInViewFilterGroup": position as f64,
            }}),
        },
        rollback: Some(ViewChildRollback::DestroyCreated {
            document: DESTROY_VIEW_FILTER_MUTATION,
            response_key: "createViewFilter",
        }),
    }
}

fn destroy_filter_step(filter: &front_core::metadata_store::RecordViewFilter) -> ViewChildStep {
    let mut restore = json!({
        "id": filter.id,
        "viewId": filter.view_id,
        "fieldMetadataId": filter.field_metadata_id,
        "operand": filter.operand,
        "value": filter.value,
        "subFieldName": filter.sub_field_name,
    });
    if let Some(group_id) = &filter.view_filter_group_id {
        restore["viewFilterGroupId"] = json!(group_id);
    }
    if let Some(position) = filter.position_in_view_filter_group {
        restore["positionInViewFilterGroup"] = json!(position);
    }
    if let Some(target) = &filter.relation_target_field_metadata_id {
        restore["relationTargetFieldMetadataId"] = json!(target);
    }
    ViewChildStep {
        call: ViewChildCall {
            document: DESTROY_VIEW_FILTER_MUTATION,
            variables: json!({ "input": { "id": filter.id } }),
        },
        rollback: Some(ViewChildRollback::Recreate(ViewChildCall {
            document: CREATE_VIEW_FILTER_MUTATION,
            variables: json!({ "input": restore }),
        })),
    }
}

pub fn view_filter_swap_steps(
    view_id: &str,
    filters: &[ViewFilterPayload],
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Vec<ViewChildStep> {
    let mut steps = filters
        .iter()
        .enumerate()
        .map(|(position, filter)| create_filter_step(view_id, filter, position))
        .collect::<Vec<_>>();
    steps.extend(
        view_metadata
            .filters_for_view(view_id)
            .into_iter()
            .map(destroy_filter_step),
    );
    steps
}

fn create_sort_step(view_id: &str, field_metadata_id: &str, direction: &str) -> ViewChildStep {
    ViewChildStep {
        call: ViewChildCall {
            document: CREATE_VIEW_SORT_MUTATION,
            variables: json!({ "input": {
                "viewId": view_id,
                "fieldMetadataId": field_metadata_id,
                "direction": direction,
            }}),
        },
        rollback: Some(ViewChildRollback::DestroyCreated {
            document: DESTROY_VIEW_SORT_MUTATION,
            response_key: "createViewSort",
        }),
    }
}

fn destroy_sort_step(sort: &front_core::metadata_store::RecordViewSort) -> ViewChildStep {
    let mut restore = json!({
        "id": sort.id,
        "viewId": sort.view_id,
        "fieldMetadataId": sort.field_metadata_id,
        "direction": sort.direction,
        "subFieldName": sort.sub_field_name,
    });
    if let Some(target) = &sort.relation_target_field_metadata_id {
        restore["relationTargetFieldMetadataId"] = json!(target);
    }
    ViewChildStep {
        call: ViewChildCall {
            document: DESTROY_VIEW_SORT_MUTATION,
            variables: json!({ "input": { "id": sort.id } }),
        },
        rollback: Some(ViewChildRollback::Recreate(ViewChildCall {
            document: CREATE_VIEW_SORT_MUTATION,
            variables: json!({ "input": restore }),
        })),
    }
}

pub fn view_sort_swap_steps(
    view_id: &str,
    field_metadata_id: &str,
    direction: &str,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Vec<ViewChildStep> {
    let mut steps = view_metadata
        .sorts_for_view(view_id)
        .into_iter()
        .map(destroy_sort_step)
        .collect::<Vec<_>>();
    steps.push(create_sort_step(view_id, field_metadata_id, direction));
    steps
}

async fn run_view_child_swap(token: &str, mut swap: ViewChildSwap) -> Result<(), String> {
    while let Some(call) = swap.next_call().cloned() {
        match metadata_mutation(token, call.document, call.variables).await {
            Ok(response) => swap.record_success(response),
            Err(error) => {
                for undo in swap.rollback_calls() {
                    let _ = metadata_mutation(token, undo.document, undo.variables).await;
                }
                return Err(error);
            }
        }
    }
    Ok(())
}

pub async fn set_view_filters(
    token: &str,
    view_id: &str,
    filters: &[ViewFilterPayload],
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Result<(), String> {
    run_view_child_swap(
        token,
        ViewChildSwap::new(view_filter_swap_steps(view_id, filters, view_metadata)),
    )
    .await
}

pub async fn set_view_sort(
    token: &str,
    view_id: &str,
    field_metadata_id: &str,
    direction: &str,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Result<(), String> {
    run_view_child_swap(
        token,
        ViewChildSwap::new(view_sort_swap_steps(
            view_id,
            field_metadata_id,
            direction,
            view_metadata,
        )),
    )
    .await
}

fn copy_view_filter_group_step(
    view_id: &str,
    new_id: &str,
    group: &front_core::metadata_store::RecordViewFilterGroup,
    new_parent_id: Option<&str>,
) -> ViewChildStep {
    let mut input = json!({
        "id": new_id,
        "viewId": view_id,
    });
    if let Some(operator) = &group.logical_operator {
        input["logicalOperator"] = json!(operator);
    }
    if let Some(position) = group.position_in_view_filter_group {
        input["positionInViewFilterGroup"] = json!(position);
    }
    if let Some(parent_id) = new_parent_id {
        input["parentViewFilterGroupId"] = json!(parent_id);
    }
    ViewChildStep {
        call: ViewChildCall {
            document: CREATE_VIEW_FILTER_GROUP_MUTATION,
            variables: json!({ "input": input }),
        },
        rollback: None,
    }
}

fn copy_view_filter_step(
    view_id: &str,
    filter: &front_core::metadata_store::RecordViewFilter,
    new_id: &str,
    new_group_id: Option<&str>,
) -> ViewChildStep {
    let mut input = json!({
        "id": new_id,
        "viewId": view_id,
        "fieldMetadataId": filter.field_metadata_id,
        "operand": filter.operand,
        "value": filter.value,
        "subFieldName": filter.sub_field_name,
        "relationTargetFieldMetadataId": filter.relation_target_field_metadata_id,
    });
    if let Some(group_id) = new_group_id {
        input["viewFilterGroupId"] = json!(group_id);
    }
    if let Some(position) = filter.position_in_view_filter_group {
        input["positionInViewFilterGroup"] = json!(position);
    }
    ViewChildStep {
        call: ViewChildCall {
            document: CREATE_VIEW_FILTER_MUTATION,
            variables: json!({ "input": input }),
        },
        rollback: None,
    }
}

fn copy_view_sort_step(
    view_id: &str,
    sort: &front_core::metadata_store::RecordViewSort,
    new_id: &str,
) -> ViewChildStep {
    ViewChildStep {
        call: ViewChildCall {
            document: CREATE_VIEW_SORT_MUTATION,
            variables: json!({ "input": {
                "id": new_id,
                "viewId": view_id,
                "fieldMetadataId": sort.field_metadata_id,
                "direction": sort.direction,
                "subFieldName": sort.sub_field_name,
                "relationTargetFieldMetadataId": sort.relation_target_field_metadata_id,
            }}),
        },
        rollback: None,
    }
}

fn field_supported_by_view_type(
    field: &front_core::metadata_store::RecordViewField,
    view_type: &str,
) -> bool {
    view_type == "TABLE" || field.is_canonical != Some(false)
}

fn filter_groups_in_creation_order(
    groups: &[front_core::metadata_store::RecordViewFilterGroup],
) -> Vec<&front_core::metadata_store::RecordViewFilterGroup> {
    let mut ordered = Vec::with_capacity(groups.len());
    let mut pending = groups.iter().collect::<Vec<_>>();
    while !pending.is_empty() {
        let ready = pending.iter().position(|group| {
            !group
                .parent_view_filter_group_id
                .as_ref()
                .is_some_and(|parent| pending.iter().any(|other| &other.id == parent))
        });
        match ready {
            Some(index) => ordered.push(pending.remove(index)),
            None => ordered.append(&mut pending),
        }
    }
    ordered
}

#[derive(Default)]
struct CopyIds {
    counter: i64,
}

impl CopyIds {
    fn next(&mut self) -> String {
        self.counter += 1;
        crate::dashboard::browser_uuid()
            .unwrap_or_else(|| crate::dashboard::draft_uuid(self.counter))
    }
}

pub fn view_copy_steps(
    source_id: &str,
    new_view_id: &str,
    view_type: &str,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Vec<ViewChildStep> {
    let mut ids = CopyIds::default();
    let fields = view_metadata
        .view_fields
        .iter()
        .filter(|field| field.view_id == source_id && field.is_active)
        .filter(|field| field_supported_by_view_type(field, view_type))
        .map(|field| {
            let mut input = json!({
                "id": ids.next(),
                "viewId": new_view_id,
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

    let source_groups = view_metadata
        .views
        .iter()
        .find(|view| view.id == source_id)
        .map(|view| view.view_filter_groups.as_slice())
        .unwrap_or_default();
    let ordered_groups = filter_groups_in_creation_order(source_groups);
    let group_ids = ordered_groups
        .iter()
        .map(|group| (group.id.clone(), ids.next()))
        .collect::<HashMap<String, String>>();

    let mut steps = if fields.is_empty() {
        Vec::new()
    } else {
        vec![ViewChildStep {
            call: ViewChildCall {
                document: CREATE_MANY_VIEW_FIELDS_MUTATION,
                variables: json!({ "inputs": fields }),
            },
            rollback: None,
        }]
    };
    steps.extend(ordered_groups.iter().map(|group| {
        copy_view_filter_group_step(
            new_view_id,
            group_ids
                .get(&group.id)
                .map(String::as_str)
                .unwrap_or_default(),
            group,
            group
                .parent_view_filter_group_id
                .as_ref()
                .and_then(|parent| group_ids.get(parent))
                .map(String::as_str),
        )
    }));
    steps.extend(
        view_metadata
            .filters_for_view(source_id)
            .into_iter()
            .map(|filter| {
                let new_id = ids.next();
                copy_view_filter_step(
                    new_view_id,
                    filter,
                    &new_id,
                    filter
                        .view_filter_group_id
                        .as_ref()
                        .and_then(|group| group_ids.get(group))
                        .map(String::as_str),
                )
            }),
    );
    steps.extend(
        view_metadata
            .sorts_for_view(source_id)
            .into_iter()
            .map(|sort| {
                let new_id = ids.next();
                copy_view_sort_step(new_view_id, sort, &new_id)
            }),
    );
    steps
}

fn destroy_view_call(view_id: &str) -> ViewChildCall {
    ViewChildCall {
        document: DESTROY_VIEW_MUTATION,
        variables: json!({ "id": view_id }),
    }
}

pub async fn create_view_from_current(
    token: &str,
    source: &front_core::metadata_store::MinimalView,
    name: &str,
    view_type: &str,
    is_private: bool,
    main_group_by_field_metadata_id: Option<&str>,
    view_metadata: &front_core::metadata_store::RecordViewMetadata,
) -> Result<Value, String> {
    let input = create_view_input(
        source,
        name,
        view_type,
        is_private,
        main_group_by_field_metadata_id,
    )?;
    let created = metadata_mutation(token, CREATE_VIEW_MUTATION, json!({ "input": input })).await?;
    let view = created
        .get("createView")
        .cloned()
        .ok_or_else(|| "The createView mutation returned no view".to_string())?;
    let view_id = view["id"]
        .as_str()
        .ok_or_else(|| "The createView mutation returned no id".to_string())?
        .to_string();

    let steps = view_copy_steps(&source.id, &view_id, view_type, view_metadata);
    if let Err(error) = run_view_child_swap(token, ViewChildSwap::new(steps)).await {
        let undo = destroy_view_call(&view_id);
        let _ = metadata_mutation(token, undo.document, undo.variables).await;
        return Err(error);
    }

    Ok(view)
}

fn create_view_input(
    source: &front_core::metadata_store::MinimalView,
    name: &str,
    view_type: &str,
    is_private: bool,
    main_group_by_field_metadata_id: Option<&str>,
) -> Result<Value, String> {
    let mut ids = CopyIds::default();
    let mut input = json!({
        "id": ids.next(),
        "name": name,
        "icon": view_icon_for_type(view_type),
        "key": Value::Null,
    });
    if let Some(operation) = &source.kanban_aggregate_operation {
        input["kanbanAggregateOperation"] = json!(operation);
    }
    if let Some(field_id) = &source.kanban_aggregate_operation_field_metadata_id {
        input["kanbanAggregateOperationFieldMetadataId"] = json!(field_id);
    }
    if let Some(width) = source.kanban_column_width {
        input["kanbanColumnWidth"] = json!(width);
    }
    if let Some(limit) = source.group_load_limit {
        input["groupLoadLimit"] = json!(limit);
    }
    if let Some(tabs) = source.should_display_groups_as_tabs {
        input["shouldDisplayGroupsAsTabs"] = json!(tabs);
    }
    if view_type == "KANBAN" {
        let field_id = main_group_by_field_metadata_id
            .filter(|field_id| !field_id.is_empty())
            .or(source.main_group_by_field_metadata_id.as_deref())
            .ok_or_else(|| String::from("Kanban views require a group-by field"))?;
        input["mainGroupByFieldMetadataId"] = json!(field_id);
    }
    input["type"] = json!(view_type);
    input["objectMetadataId"] = json!(source.object_metadata_id);
    input["anyFieldFilterValue"] = json!(source.any_field_filter_value.clone().unwrap_or_default());
    if view_type == "CALENDAR" {
        input["calendarLayout"] = json!("MONTH");
        input["calendarFieldMetadataId"] = json!(source.calendar_field_metadata_id);
        input["calendarEndFieldMetadataId"] = Value::Null;
    }
    input["visibility"] = json!(if is_private { "UNLISTED" } else { "WORKSPACE" });
    Ok(input)
}

#[cfg(test)]
mod tests {
    use super::*;
    use front_core::projection::FieldMetadata;
    use front_core::projection::ObjectMetadata;
    use front_core::projection::RelationMetadata;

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
    fn the_views_document_matches_the_upstream_operation_and_nested_selection() {
        assert_eq!(
            VIEWS_OPERATION_NAMES,
            &[
                "FindAllViews",
                "FindFieldsWidgetViews",
                "FindTableWidgetViews"
            ]
        );
        assert_eq!(VIEWS_OPERATION_NAMES.len(), VIEW_TYPE_BATCHES.len());
        assert_eq!(
            view_types_for("FindAllViews"),
            json!(["TABLE", "KANBAN", "CALENDAR", "LIST"])
        );
        assert_eq!(
            view_types_for("FindFieldsWidgetViews"),
            json!(["FIELDS_WIDGET"])
        );
        assert_eq!(
            view_types_for("FindTableWidgetViews"),
            json!([
                "TABLE_WIDGET",
                "KANBAN_WIDGET",
                "LIST_WIDGET",
                "CALENDAR_WIDGET"
            ])
        );

        for operation_name in VIEWS_OPERATION_NAMES {
            let document = views_query(operation_name);
            assert!(
                document.starts_with(&format!(
                    "query {operation_name}($viewTypes: [ViewType!]) {{ \
                     getViews(viewTypes: $viewTypes) {{ "
                )),
                "{operation_name} must send the upstream root and argument"
            );

            for collection in [
                "viewFields",
                "viewFieldGroups",
                "viewFilters",
                "viewFilterGroups",
                "viewSorts",
                "viewGroups",
            ] {
                assert!(
                    document.contains(&format!("{collection} {{ ")),
                    "the view selection must nest {collection}"
                );
            }

            for legacy_root in ["views(paging", "viewFields(paging", "viewSorts(paging"] {
                assert!(
                    !document.contains(legacy_root),
                    "the client no longer sends {legacy_root}"
                );
            }
        }
    }

    #[test]
    fn the_command_menu_document_matches_the_reference_root_and_selection() {
        let options = command_menu_request_options("token");
        assert_eq!(options.endpoint.path(), "/metadata");
        assert_eq!(
            options.operation_name.as_deref(),
            Some("FindManyCommandMenuItems")
        );
        assert_eq!(COMMAND_MENU_ITEMS_OPERATION, "FindManyCommandMenuItems");
        assert!(
            COMMAND_MENU_ITEMS_QUERY
                .starts_with("query FindManyCommandMenuItems { commandMenuItems { "),
            "the root must be the reference's argless list root"
        );
        assert!(
            COMMAND_MENU_ITEMS_QUERY
                .contains("commandMenuItems { ...CommandMenuItemFields __typename } }"),
            "the shell reads the items through the CommandMenuItemFields fragment"
        );

        for rejected in [
            "paging",
            "filter",
            "edges",
            "node",
            "totalCount",
            "pageInfo",
            "isSystemSideEffect",
        ] {
            assert!(
                !COMMAND_MENU_ITEMS_QUERY.contains(rejected),
                "the reference rejects {rejected} on this root"
            );
        }

        assert!(
            COMMAND_MENU_ITEMS_QUERY.contains(
                "payload { ... on PathCommandMenuItemPayload { path __typename } __typename }"
            ),
            "payload must carry the reference's union fragment"
        );
        assert!(
            COMMAND_MENU_ITEMS_QUERY.contains("frontComponent { id name isHeadless __typename }"),
            "the shell selects the frontComponent relation"
        );

        for field in [
            "id",
            "universalIdentifier",
            "applicationId",
            "coreWorkflowVersionId",
            "workflowVersionId",
            "frontComponentId",
            "engineComponentKey",
            "label",
            "icon",
            "shortLabel",
            "position",
            "isPinned",
            "hotKeys",
            "conditionalAvailabilityExpression",
            "conditionalPinnedExpression",
            "availabilityType",
            "availabilityObjectMetadataId",
            "availabilityCoreObjectName",
            "navigationTargetObjectMetadataId",
            "pageLayoutId",
            "isActive",
        ] {
            assert!(
                COMMAND_MENU_ITEMS_QUERY.contains(field),
                "the reference's CommandMenuItemFields selects {field}"
            );
        }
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
    fn kanban_create_payload_includes_the_required_group_field_metadata_id() {
        let source = front_core::metadata_store::MinimalView {
            id: "source-view".to_string(),
            object_metadata_id: "person-object".to_string(),
            ..Default::default()
        };
        let input = create_view_input(&source, "By stage", "KANBAN", false, Some("stage-field"))
            .expect("a Kanban payload has a group-by field");

        assert_eq!(input["objectMetadataId"], "person-object");
        assert_eq!(input["mainGroupByFieldMetadataId"], "stage-field");
        assert_eq!(input["type"], "KANBAN");
        assert_eq!(input["visibility"], "WORKSPACE");
        assert_eq!(input["key"], Value::Null);
        assert_eq!(input["anyFieldFilterValue"], "");
    }

    #[test]
    fn a_private_copy_sends_the_visibility_the_reference_declares() {
        let source = front_core::metadata_store::MinimalView {
            id: "source-view".to_string(),
            object_metadata_id: "person-object".to_string(),
            any_field_filter_value: Some("ada".to_string()),
            ..Default::default()
        };
        let input = create_view_input(&source, "Copied", "TABLE", true, None)
            .expect("a table payload has no group-by requirement");

        assert_eq!(input["visibility"], "UNLISTED");
        assert!(
            input.get("isPrivate").is_none(),
            "the reference CreateViewInput declares no isPrivate"
        );
        assert_eq!(
            sorted_keys(&input),
            [
                "anyFieldFilterValue",
                "icon",
                "id",
                "key",
                "name",
                "objectMetadataId",
                "type",
                "visibility"
            ]
        );
        assert_eq!(
            input["id"].as_str().map(str::len),
            Some(36),
            "the reference sends a client-minted id for the copied view"
        );
        assert_eq!(input["key"], Value::Null);
        assert_eq!(input["anyFieldFilterValue"], "ada");
    }

    #[test]
    fn a_calendar_copy_sends_the_month_layout_and_the_source_date_field() {
        let source = front_core::metadata_store::MinimalView {
            id: "source-view".to_string(),
            object_metadata_id: "task-object".to_string(),
            calendar_field_metadata_id: Some("due-field".to_string()),
            ..Default::default()
        };
        let input = create_view_input(&source, "Calendar copy", "CALENDAR", false, None)
            .expect("a calendar payload carries the layout");

        assert_eq!(input["calendarLayout"], "MONTH");
        assert_eq!(input["calendarFieldMetadataId"], "due-field");
        assert_eq!(input["calendarEndFieldMetadataId"], Value::Null);
        assert!(input.get("mainGroupByFieldMetadataId").is_none());
    }

    #[test]
    fn a_kanban_copy_carries_the_source_aggregate_and_layout_settings() {
        let source = front_core::metadata_store::MinimalView {
            id: "source-view".to_string(),
            object_metadata_id: "person-object".to_string(),
            kanban_aggregate_operation: Some("COUNT".to_string()),
            kanban_aggregate_operation_field_metadata_id: Some("company-field".to_string()),
            kanban_column_width: Some(280.0),
            group_load_limit: Some(50.0),
            should_display_groups_as_tabs: Some(false),
            main_group_by_field_metadata_id: Some("stage-field".to_string()),
            ..Default::default()
        };
        let input = create_view_input(&source, "Copied", "KANBAN", false, None)
            .expect("the source group-by field satisfies the Kanban requirement");

        assert_eq!(input["kanbanAggregateOperation"], "COUNT");
        assert_eq!(
            input["kanbanAggregateOperationFieldMetadataId"],
            "company-field"
        );
        assert_eq!(input["kanbanColumnWidth"], json!(280.0));
        assert_eq!(input["groupLoadLimit"], json!(50.0));
        assert_eq!(input["shouldDisplayGroupsAsTabs"], json!(false));
        assert_eq!(input["mainGroupByFieldMetadataId"], "stage-field");
    }

    #[test]
    fn the_emitted_copy_contract_matches_the_pinned_port_artifact() {
        let source = front_core::metadata_store::MinimalView {
            id: "source-view".to_string(),
            object_metadata_id: "person-object".to_string(),
            any_field_filter_value: Some("ada".to_string()),
            calendar_field_metadata_id: Some("due-field".to_string()),
            ..Default::default()
        };
        let create_view = ["TABLE", "KANBAN", "CALENDAR"]
            .iter()
            .map(|view_type| {
                let input = create_view_input(&source, "Copied", view_type, false, Some("stage"))
                    .expect("every layout builds a create-view input");
                json!({
                    "viewType": view_type,
                    "inputKeys": input
                        .as_object()
                        .map(|body| body.keys().cloned().collect::<Vec<_>>())
                        .unwrap_or_default(),
                })
            })
            .collect::<Vec<Value>>();
        let copy_steps = view_copy_steps("view-1", "copy-1", "TABLE", &child_metadata())
            .iter()
            .map(|step| {
                let variables = step.call.variables.as_object().expect("one argument");
                let (argument, body) = variables.iter().next().expect("a single argument");
                let input = match body {
                    Value::Array(inputs) => inputs.first().cloned(),
                    other => Some(other.clone()),
                }
                .expect("an input payload");
                json!({
                    "operation": operation_name(step.call.document),
                    "argument": argument,
                    "inputKeys": input
                        .as_object()
                        .map(|body| body.keys().cloned().collect::<Vec<_>>())
                        .unwrap_or_default(),
                })
            })
            .collect::<Vec<Value>>();
        let actual = json!({
            "generatedBy": "cargo test -j 2 -p nudge-front-app --bins records::tests::the_emitted_copy_contract_matches_the_pinned_port_artifact -- --exact",
            "referenceContract": "rust/parity/view-copy/reference-contract.json",
            "fixture": "child_metadata()",
            "createView": create_view,
            "copySteps": copy_steps,
        });
        let pinned: Value = serde_json::from_str(include_str!(
            "../../../parity/view-copy/port-emitted-operations.json"
        ))
        .expect("port emitted operations");

        assert_eq!(
            actual, pinned,
            "the emitted copy contract drifted from rust/parity/view-copy/port-emitted-operations.json"
        );
    }

    #[test]
    fn kanban_create_payload_rejects_missing_group_field_metadata_id() {
        let source = front_core::metadata_store::MinimalView {
            id: "source-view".to_string(),
            object_metadata_id: "person-object".to_string(),
            ..Default::default()
        };

        assert_eq!(
            create_view_input(&source, "By stage", "KANBAN", false, None)
                .expect_err("a Kanban payload requires a group-by field"),
            "Kanban views require a group-by field"
        );
    }

    #[test]
    fn group_count_filters_preserve_the_view_filter_and_target_the_group_field() {
        let field = FieldMetadata {
            name: "stage".to_string(),
            field_type: "SELECT".to_string(),
            ..Default::default()
        };
        let filter = record_group_filter(
            Some(serde_json::json!({ "name": { "ilike": "%Ada%" } })),
            &field,
            Some("WON"),
        );

        assert_eq!(
            filter,
            serde_json::json!({
                "and": [
                    { "name": { "ilike": "%Ada%" } },
                    { "stage": { "eq": "WON" } },
                ]
            })
        );
    }

    fn dragged_fields() -> Vec<ViewFieldPosition> {
        ["0.0", "1.0", "2.0", "4.0", "8.0"]
            .iter()
            .enumerate()
            .map(|(index, position)| ViewFieldPosition {
                id: format!("field-{}", index + 1),
                position: position.parse().expect("position"),
            })
            .collect()
    }

    #[test]
    fn the_drag_destination_gap_after_the_source_shifts_down_by_one() {
        assert_eq!(column_drag_destination(0, 2), 0);
        assert_eq!(column_drag_destination(2, 2), 2);
        assert_eq!(column_drag_destination(3, 2), 2);
        assert_eq!(column_drag_destination(4, 2), 3);
    }

    #[test]
    fn a_dragged_view_field_lands_halfway_between_its_new_neighbours() {
        let fields = dragged_fields();

        assert_eq!(
            dragged_view_field_position(&fields, "field-5", "field-2"),
            Some(0.5)
        );
        assert_eq!(
            dragged_view_field_position(&fields, "field-1", "field-3"),
            Some(3.0)
        );
    }

    #[test]
    fn dragged_positions_match_the_upstream_fixture_cases() {
        let fields = ["1.0", "2.0", "3.0", "4.0"]
            .iter()
            .zip(["a", "b", "c", "d"])
            .map(|(position, id)| ViewFieldPosition {
                id: id.to_string(),
                position: position.parse().expect("position"),
            })
            .collect::<Vec<_>>();

        assert_eq!(dragged_view_field_position(&fields, "b", "b"), Some(2.0));
        assert_eq!(dragged_view_field_position(&fields, "c", "a"), Some(0.0));
        assert_eq!(dragged_view_field_position(&fields, "a", "b"), Some(2.5));
        assert_eq!(dragged_view_field_position(&fields, "d", "c"), Some(2.5));
        assert_eq!(
            dragged_view_field_position(&fields, "new-item", "c"),
            Some(2.5)
        );
        assert_eq!(dragged_view_field_position(&fields, "a", "d"), Some(5.0));
        assert_eq!(dragged_view_field_position(&fields, "a", "unknown"), None);
    }

    #[test]
    fn a_view_field_moved_to_the_first_slot_sits_before_the_current_first() {
        let fields = dragged_fields();

        assert_eq!(
            dragged_view_field_position(&fields, "field-4", "field-1"),
            Some(-1.0)
        );
    }

    #[test]
    fn a_view_field_moved_past_the_last_slot_sits_after_it() {
        let fields = dragged_fields();

        assert_eq!(
            dragged_view_field_position(&fields, "field-1", "field-5"),
            Some(9.0)
        );
        assert_eq!(
            dragged_view_field_position(&fields, "field-3", "field-3"),
            Some(2.0)
        );
    }

    #[test]
    fn a_view_field_dropped_over_an_unknown_slot_is_not_moved() {
        assert_eq!(
            dragged_view_field_position(&dragged_fields(), "field-1", "gone"),
            None
        );
    }

    fn record_positions_fixture() -> Vec<ViewFieldPosition> {
        ["1.0", "2.0", "3.0", "4.0"]
            .iter()
            .zip(["a", "b", "c", "d"])
            .map(|(position, id)| ViewFieldPosition {
                id: id.to_string(),
                position: position.parse().expect("position"),
            })
            .collect()
    }

    #[test]
    fn record_row_drag_is_enabled_only_without_active_sorts() {
        assert!(record_row_drag_enabled(0));
        assert!(!record_row_drag_enabled(1));
        assert!(!record_row_drag_enabled(2));
    }

    #[test]
    fn record_row_positions_read_id_and_position_in_view_order() {
        let records = [
            serde_json::json!({"id": "a", "position": 1}),
            serde_json::json!({"id": "b", "position": 2}),
            serde_json::json!({"id": "c"}),
        ]
        .to_vec();

        assert_eq!(
            record_row_positions(&records),
            vec![
                ViewFieldPosition {
                    id: String::from("a"),
                    position: 1.0
                },
                ViewFieldPosition {
                    id: String::from("b"),
                    position: 2.0
                },
                ViewFieldPosition {
                    id: String::from("c"),
                    position: 0.0
                },
            ]
        );
    }

    #[test]
    fn record_row_positions_skip_rows_without_an_id() {
        let records = [
            serde_json::json!({"id": "a", "position": 1}),
            serde_json::json!({"position": 2}),
        ]
        .to_vec();

        assert_eq!(
            record_row_positions(&records),
            vec![ViewFieldPosition {
                id: String::from("a"),
                position: 1.0
            }]
        );
    }

    #[test]
    fn a_record_moved_past_the_last_row_lands_after_it() {
        let rows = record_positions_fixture();

        assert_eq!(dropped_record_position(&rows, "a", 4), Some(5.0));
        assert_eq!(dropped_record_position(&rows, "a", 9), Some(5.0));
    }

    #[test]
    fn a_record_moved_to_the_first_row_lands_before_it() {
        let rows = record_positions_fixture();

        assert_eq!(dropped_record_position(&rows, "c", 0), Some(0.0));
    }

    #[test]
    fn a_record_moved_between_two_rows_lands_on_the_midpoint() {
        let rows = record_positions_fixture();

        assert_eq!(dropped_record_position(&rows, "a", 1), Some(2.5));
        assert_eq!(dropped_record_position(&rows, "d", 2), Some(2.5));
    }

    #[test]
    fn a_record_dropped_on_itself_keeps_its_position() {
        let rows = record_positions_fixture();

        assert_eq!(dropped_record_position(&rows, "b", 1), Some(2.0));
    }

    #[test]
    fn a_record_dropped_into_an_empty_view_is_not_moved() {
        assert_eq!(dropped_record_position(&[], "a", 0), None);
    }

    fn record_rows_fixture() -> Vec<Value> {
        [
            serde_json::json!({"id": "a", "position": 1}),
            serde_json::json!({"id": "b", "position": 2}),
            serde_json::json!({"id": "c", "position": 3}),
            serde_json::json!({"id": "d", "position": 4}),
        ]
        .to_vec()
    }

    fn row_ids(records: &[Value]) -> Vec<&str> {
        records
            .iter()
            .filter_map(|record| record["id"].as_str())
            .collect()
    }

    #[test]
    fn a_row_dropped_between_two_rows_resolves_the_seam_target_and_position() {
        let rows = record_rows_fixture();

        assert_eq!(
            record_row_drop(&rows, "a", 2, 0),
            Some(RecordRowDrop {
                source: 0,
                destination: 1,
                position: 2.5,
            })
        );
    }

    #[test]
    fn a_row_dropped_at_the_trailing_seam_moves_after_the_last_row() {
        let rows = record_rows_fixture();

        assert_eq!(
            record_row_drop(&rows, "a", 4, 0),
            Some(RecordRowDrop {
                source: 0,
                destination: 3,
                position: 5.0,
            })
        );
    }

    #[test]
    fn a_row_dropped_at_the_leading_seam_moves_to_the_top() {
        let rows = record_rows_fixture();

        assert_eq!(
            record_row_drop(&rows, "c", 0, 0),
            Some(RecordRowDrop {
                source: 2,
                destination: 0,
                position: 0.0,
            })
        );
    }

    #[test]
    fn a_row_dropped_on_its_own_seam_is_not_moved() {
        let rows = record_rows_fixture();

        assert_eq!(record_row_drop(&rows, "b", 1, 0), None);
        assert_eq!(record_row_drop(&rows, "b", 2, 0), None);
    }

    #[test]
    fn a_row_drag_with_active_sorts_is_not_persisted() {
        let rows = record_rows_fixture();

        assert_eq!(record_row_drop(&rows, "a", 2, 1), None);
        assert_eq!(record_row_drop(&rows, "a", 2, 2), None);
    }

    #[test]
    fn an_unknown_dragged_record_is_not_moved() {
        let rows = record_rows_fixture();

        assert_eq!(record_row_drop(&rows, "z", 2, 0), None);
    }

    #[test]
    fn reordering_moves_the_record_to_the_destination_index() {
        let rows = record_rows_fixture();

        assert_eq!(
            row_ids(&reorder_records(&rows, 0, 1).expect("reordered")),
            vec!["b", "a", "c", "d"]
        );
        assert_eq!(
            row_ids(&reorder_records(&rows, 3, 0).expect("reordered")),
            vec!["d", "a", "b", "c"]
        );
    }

    #[test]
    fn reordering_an_unknown_source_index_returns_nothing() {
        let rows = record_rows_fixture();

        assert!(reorder_records(&rows, 9, 0).is_none());
    }

    #[test]
    fn view_field_positions_follow_the_visible_fields_of_the_view_only() {
        let positions = view_field_positions("view-1", &view_metadata());

        assert_eq!(
            positions,
            vec![
                ViewFieldPosition {
                    id: String::from("field-1"),
                    position: 0.0
                },
                ViewFieldPosition {
                    id: String::from("field-2"),
                    position: 3.0
                },
            ]
        );
    }

    #[test]
    fn view_field_id_for_resolves_the_row_carried_by_a_metadata_field() {
        assert_eq!(
            view_field_id_for("view-1", "emails", &view_metadata()).as_deref(),
            Some("field-2")
        );
        assert_eq!(view_field_id_for("view-2", "name", &view_metadata()), None);
    }

    #[test]
    fn kanban_columns_offer_load_more_only_after_a_full_page_with_a_cursor() {
        let page = KanbanGroupPage {
            value: Some("WON".to_string()),
            records: vec![serde_json::json!({ "id": "record-1" })],
            cursor: Some("cursor-1".to_string()),
        };

        assert!(page.shows_load_more(KANBAN_RECORDS_PER_GROUP));
        assert!(!page.shows_load_more(KANBAN_RECORDS_PER_GROUP - 1));
        assert!(!KanbanGroupPage {
            cursor: None,
            ..page.clone()
        }
        .shows_load_more(KANBAN_RECORDS_PER_GROUP));
    }

    #[test]
    fn kanban_group_pages_query_each_column_once_and_keep_view_order() {
        let unique = unique_group_values(vec![
            Some("OPEN".to_string()),
            Some("OPEN".to_string()),
            None,
            None,
            Some("WON".to_string()),
        ]);

        assert_eq!(
            unique,
            vec![Some("OPEN".to_string()), None, Some("WON".to_string())]
        );

        let aligned = align_group_pages(
            &unique,
            vec![
                KanbanGroupPage {
                    value: Some("WON".to_string()),
                    records: Vec::new(),
                    cursor: None,
                },
                KanbanGroupPage {
                    value: None,
                    records: Vec::new(),
                    cursor: Some("null-cursor".to_string()),
                },
            ],
        );

        assert_eq!(
            aligned
                .iter()
                .map(|page| page.value.clone())
                .collect::<Vec<_>>(),
            unique
        );
        assert_eq!(
            aligned[0],
            KanbanGroupPage {
                value: Some("OPEN".to_string()),
                records: Vec::new(),
                cursor: None,
            }
        );
        assert_eq!(aligned[1].cursor.as_deref(), Some("null-cursor"));
    }

    #[test]
    fn relation_group_count_filters_use_the_many_to_one_join_column() {
        let field = FieldMetadata {
            name: "company".to_string(),
            field_type: "RELATION".to_string(),
            relation: Some(RelationMetadata {
                relation_type: "MANY_TO_ONE".to_string(),
                target_object_metadata: Box::new(ObjectMetadata::default()),
            }),
            ..Default::default()
        };

        assert_eq!(
            record_group_filter(None, &field, Some("company-id")),
            serde_json::json!({ "companyId": { "eq": "company-id" } })
        );
        assert_eq!(
            record_group_filter(None, &field, None),
            serde_json::json!({ "companyId": { "is": "NULL" } })
        );
    }

    #[test]
    fn relation_group_label_batches_page_more_ids_than_one_request() {
        let mut values = (0..51)
            .map(|index| Some(format!("company-{index}")))
            .collect::<Vec<_>>();
        values.extend([Some(String::from("company-0")), None]);

        let batches = relation_group_label_batches(&values);

        assert_eq!(batches.len(), 2);
        assert_eq!(batches[0].len(), RELATION_GROUP_LABEL_BATCH_SIZE);
        assert_eq!(batches[1], vec![String::from("company-50")]);
    }

    #[test]
    fn relation_group_labels_use_target_labels_and_mark_missing_records_deleted() {
        let target: ObjectMetadata = serde_json::from_value(serde_json::json!({
            "id": "company-object",
            "nameSingular": "company",
            "namePlural": "companies",
            "labelIdentifierFieldMetadataId": "company-name",
            "fieldsList": [
                {"id": "company-name", "name": "name", "label": "Name", "type": "TEXT", "isActive": true}
            ]
        }))
        .expect("target metadata");
        let records = vec![json!({ "id": "company-a", "name": "Acme" })];

        let labels = relation_group_labels_from_records(
            &target,
            &records,
            &[
                Some(String::from("company-a")),
                Some(String::from("company-deleted")),
                None,
            ],
        );

        assert_eq!(labels.get("company-a").map(String::as_str), Some("Acme"));
        assert_eq!(
            labels.get("company-deleted").map(String::as_str),
            Some("Deleted")
        );
    }

    #[test]
    fn record_scan_cancellation_is_shared_with_in_flight_clones() {
        let scan = RecordScanCancellation::new();
        let in_flight = scan.clone();
        assert!(in_flight.ensure_active().is_ok());

        scan.cancel();

        assert!(in_flight.is_cancelled());
        assert_eq!(
            in_flight.ensure_active().unwrap_err(),
            "Record scan cancelled"
        );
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

    fn child_metadata() -> front_core::metadata_store::RecordViewMetadata {
        serde_json::from_value(serde_json::json!({
            "views": [
                {
                    "id": "view-1",
                    "type": "TABLE",
                    "objectMetadataId": "person-object",
                    "viewFilterGroups": [
                        {"id": "group-2", "viewId": "view-1", "parentViewFilterGroupId": "group-1", "logicalOperator": "OR", "positionInViewFilterGroup": 1},
                        {"id": "group-1", "viewId": "view-1", "logicalOperator": "AND", "positionInViewFilterGroup": 0}
                    ]
                },
                {"id": "view-2", "type": "TABLE", "objectMetadataId": "person-object"}
            ],
            "viewFields": [
                {"id": "field-1", "viewId": "view-1", "fieldMetadataId": "name", "position": 0, "isVisible": true, "isActive": true, "size": 120},
                {"id": "field-2", "viewId": "view-1", "fieldMetadataId": "company", "position": 1, "isVisible": false, "isActive": false},
                {"id": "field-3", "viewId": "view-2", "fieldMetadataId": "stage", "position": 2, "isVisible": true, "isActive": true, "aggregateOperation": "SUM"},
                {"id": "field-4", "viewId": "view-1", "fieldMetadataId": "createdBy", "position": 3, "isVisible": true, "isActive": true, "isCanonical": false}
            ],
            "viewFilters": [
                {"id": "filter-1", "viewId": "view-1", "fieldMetadataId": "name", "operand": "CONTAINS", "value": "old", "viewFilterGroupId": "group-1", "positionInViewFilterGroup": 0, "subFieldName": "firstName", "relationTargetFieldMetadataId": "target-1"},
                {"id": "filter-2", "viewId": "view-1", "fieldMetadataId": "stage", "operand": "EQ", "value": "NEW"},
                {"id": "filter-3", "viewId": "view-2", "fieldMetadataId": "name", "operand": "EQ", "value": "other view"}
            ],
            "viewSorts": [
                {"id": "sort-1", "viewId": "view-1", "fieldMetadataId": "name", "direction": "ASC", "subFieldName": "firstName"},
                {"id": "sort-2", "viewId": "view-2", "fieldMetadataId": "stage", "direction": "DESC"}
            ]
        }))
        .expect("child metadata")
    }

    fn payload(field: &str, value: &str) -> ViewFilterPayload {
        ViewFilterPayload {
            field_metadata_id: field.to_string(),
            operand: "EQ".to_string(),
            value: Some(Value::String(value.to_string())),
            sub_field_name: None,
        }
    }

    #[test]
    fn a_filter_replacement_adds_the_new_set_before_it_removes_the_replaced_one() {
        let steps = view_filter_swap_steps(
            "view-1",
            &[payload("city", "Oslo"), payload("name", "Ada")],
            &child_metadata(),
        );

        assert_eq!(steps.len(), 4, "two additions and two replacements");
        assert_eq!(steps[0].call.document, CREATE_VIEW_FILTER_MUTATION);
        assert_eq!(steps[2].call.document, DESTROY_VIEW_FILTER_MUTATION);
        assert_eq!(
            steps[0].call.variables["input"]["positionInViewFilterGroup"],
            json!(0.0)
        );
        assert_eq!(
            steps[1].call.variables["input"]["positionInViewFilterGroup"],
            json!(1.0)
        );
        assert_eq!(
            steps[2].call.variables,
            json!({ "input": { "id": "filter-1" } })
        );
    }

    #[test]
    fn a_replaced_filter_is_restored_with_the_row_it_removed() {
        let steps = view_filter_swap_steps("view-1", &[payload("city", "Oslo")], &child_metadata());
        let destroy = &steps[1];
        let restore = match &destroy.rollback {
            Some(ViewChildRollback::Recreate(call)) => call,
            other => panic!("a destroyed filter must carry its own restore: {other:?}"),
        };

        assert_eq!(restore.document, CREATE_VIEW_FILTER_MUTATION);
        assert_eq!(
            restore.variables["input"],
            json!({
                "id": "filter-1",
                "viewId": "view-1",
                "fieldMetadataId": "name",
                "operand": "CONTAINS",
                "value": "old",
                "subFieldName": "firstName",
                "viewFilterGroupId": "group-1",
                "positionInViewFilterGroup": 0.0,
                "relationTargetFieldMetadataId": "target-1"
            })
        );
    }

    #[test]
    fn a_failed_addition_rolls_back_only_the_rows_the_plan_added() {
        let mut swap = ViewChildSwap::new(view_filter_swap_steps(
            "view-1",
            &[payload("city", "Oslo"), payload("name", "Ada")],
            &child_metadata(),
        ));
        swap.record_success(json!({ "createViewFilter": { "id": "new-1" } }));

        assert_eq!(
            swap.rollback_calls(),
            vec![ViewChildCall {
                document: DESTROY_VIEW_FILTER_MUTATION,
                variables: json!({ "input": { "id": "new-1" } })
            }],
            "the replaced filters were never touched, so they must not be recreated"
        );
    }

    #[test]
    fn a_failed_replacement_restores_removed_rows_and_drops_added_ones() {
        let mut swap = ViewChildSwap::new(view_filter_swap_steps(
            "view-1",
            &[payload("city", "Oslo")],
            &child_metadata(),
        ));
        swap.record_success(json!({ "createViewFilter": { "id": "new-1" } }));
        swap.record_success(json!({ "destroyViewFilter": { "id": "filter-1" } }));
        let restored = swap.rollback_calls();

        assert_eq!(restored.len(), 2);
        assert_eq!(restored[0].document, CREATE_VIEW_FILTER_MUTATION);
        assert_eq!(restored[0].variables["input"]["id"], json!("filter-1"));
        assert_eq!(restored[1].document, DESTROY_VIEW_FILTER_MUTATION);
        assert_eq!(
            restored[1].variables,
            json!({ "input": { "id": "new-1" } }),
            "the rollback unwinds in the order the plan was applied"
        );
    }

    #[test]
    fn a_sort_replacement_removes_the_conflicting_row_before_adding_the_next() {
        let steps = view_sort_swap_steps("view-1", "name", "DESC", &child_metadata());

        assert_eq!(steps.len(), 2, "only the sorted view contributes a removal");
        assert_eq!(
            steps[0].call.variables,
            json!({ "input": { "id": "sort-1" } })
        );
        assert_eq!(steps[1].call.document, CREATE_VIEW_SORT_MUTATION);
        assert_eq!(
            steps[1].call.variables["input"],
            json!({ "viewId": "view-1", "fieldMetadataId": "name", "direction": "DESC" })
        );
        match &steps[0].rollback {
            Some(ViewChildRollback::Recreate(restore)) => {
                assert_eq!(restore.variables["input"]["id"], json!("sort-1"));
                assert_eq!(restore.variables["input"]["direction"], json!("ASC"));
                assert_eq!(
                    restore.variables["input"]["subFieldName"],
                    json!("firstName")
                );
            }
            other => panic!("the removed sort must be restorable: {other:?}"),
        }
    }

    fn sorted_keys(input: &Value) -> Vec<&str> {
        let mut keys = input
            .as_object()
            .map(|input| input.keys().map(String::as_str).collect::<Vec<_>>())
            .unwrap_or_default();
        keys.sort();
        keys
    }

    fn operation_name(document: &str) -> String {
        document
            .split_once("{ ")
            .map(|(_, selection)| {
                let end = selection.find(['(', ' ', '}']).unwrap_or(selection.len());
                selection[..end].to_string()
            })
            .unwrap_or_default()
    }

    #[test]
    fn a_view_copy_leaves_every_child_to_the_destroy_of_its_parent() {
        let steps = view_copy_steps("view-1", "copy-1", "TABLE", &child_metadata());

        assert_eq!(
            steps.len(),
            6,
            "one field batch, two filter groups, two filters, one sort"
        );
        assert_eq!(
            steps
                .iter()
                .map(|step| step.call.document)
                .collect::<Vec<_>>(),
            vec![
                CREATE_MANY_VIEW_FIELDS_MUTATION,
                CREATE_VIEW_FILTER_GROUP_MUTATION,
                CREATE_VIEW_FILTER_GROUP_MUTATION,
                CREATE_VIEW_FILTER_MUTATION,
                CREATE_VIEW_FILTER_MUTATION,
                CREATE_VIEW_SORT_MUTATION,
            ],
            "the groups are created before the filters that link them"
        );
        assert_eq!(
            steps[0].call.variables["inputs"].as_array().map(Vec::len),
            Some(2),
            "inactive and foreign view fields are not copied"
        );
        assert_eq!(
            steps[0].call.variables["inputs"][0]["fieldMetadataId"],
            json!("name")
        );
        assert_eq!(
            sorted_keys(&steps[0].call.variables["inputs"][0]),
            [
                "fieldMetadataId",
                "id",
                "isCanonical",
                "isVisible",
                "position",
                "relationTargetFieldMetadataId",
                "size",
                "viewFieldGroupId",
                "viewId"
            ]
        );
        assert_eq!(
            sorted_keys(&steps[1].call.variables["input"]),
            [
                "id",
                "logicalOperator",
                "positionInViewFilterGroup",
                "viewId"
            ],
            "a root filter group carries no parent link"
        );
        assert_eq!(
            sorted_keys(&steps[3].call.variables["input"]),
            [
                "fieldMetadataId",
                "id",
                "operand",
                "positionInViewFilterGroup",
                "relationTargetFieldMetadataId",
                "subFieldName",
                "value",
                "viewFilterGroupId",
                "viewId"
            ],
            "the copy sends every argument the reference CreateViewFilterInput declares"
        );
        assert_eq!(
            sorted_keys(&steps[4].call.variables["input"]),
            [
                "fieldMetadataId",
                "id",
                "operand",
                "relationTargetFieldMetadataId",
                "subFieldName",
                "value",
                "viewId"
            ],
            "an ungrouped filter is sent without a group link"
        );
        assert_eq!(
            sorted_keys(&steps[5].call.variables["input"]),
            [
                "direction",
                "fieldMetadataId",
                "id",
                "relationTargetFieldMetadataId",
                "subFieldName",
                "viewId"
            ]
        );
        assert!(
            steps.iter().all(|step| step.rollback.is_none()),
            "destroying the copied view cascades to every child, so per-child undo would fight it"
        );
        assert_eq!(
            destroy_view_call("copy-1"),
            ViewChildCall {
                document: DESTROY_VIEW_MUTATION,
                variables: json!({ "id": "copy-1" })
            }
        );
    }

    #[test]
    fn a_copied_filter_keeps_the_group_it_was_recreated_with() {
        let steps = view_copy_steps("view-1", "copy-1", "TABLE", &child_metadata());
        let parent = &steps[1].call.variables["input"];
        let child = &steps[2].call.variables["input"];
        let grouped = &steps[3].call.variables["input"];
        let ungrouped = &steps[4].call.variables["input"];

        assert_eq!(parent["viewId"], json!("copy-1"));
        assert_eq!(parent["logicalOperator"], json!("AND"));
        assert_eq!(
            parent["positionInViewFilterGroup"],
            json!(0.0),
            "the reference declares positionInViewFilterGroup as Float"
        );
        assert_ne!(
            parent["id"],
            json!("group-1"),
            "the copy mints a new id instead of reusing the source group id"
        );
        assert_eq!(
            child["parentViewFilterGroupId"], parent["id"],
            "the nested group points at the recreated parent, not the source one"
        );
        assert_eq!(child["logicalOperator"], json!("OR"));
        assert_eq!(grouped["viewFilterGroupId"], parent["id"]);
        assert_eq!(grouped["positionInViewFilterGroup"], json!(0.0));
        assert_eq!(grouped["relationTargetFieldMetadataId"], json!("target-1"));
        assert_eq!(ungrouped["value"], json!("NEW"));
        assert!(ungrouped.get("viewFilterGroupId").is_none());
        assert!(ungrouped.get("positionInViewFilterGroup").is_none());
    }

    #[test]
    fn a_copy_into_another_layout_drops_the_fields_only_a_table_renders() {
        let table = view_copy_steps("view-1", "copy-1", "TABLE", &child_metadata());
        let kanban = view_copy_steps("view-1", "copy-2", "KANBAN", &child_metadata());

        assert_eq!(
            table[0].call.variables["inputs"]
                .as_array()
                .map(|inputs| inputs.len()),
            Some(2)
        );
        assert_eq!(
            kanban[0].call.variables["inputs"]
                .as_array()
                .map(|inputs| inputs.len()),
            Some(1),
            "a non-canonical column is extra to a table and is not carried into kanban"
        );
        assert_eq!(
            kanban[0].call.variables["inputs"][0]["fieldMetadataId"],
            json!("name")
        );
    }
}
