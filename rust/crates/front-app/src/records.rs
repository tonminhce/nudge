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
use serde_json::Value;

const OBJECTS_QUERY: &str = r#"query { objects(paging: { first: 100 }, filter: {}) { edges { node { id nameSingular namePlural labelSingular labelPlural labelIdentifierFieldMetadataId duplicateCriteria fieldsList { id name label description icon type defaultValue options settings isActive isSystem isUIEditable isNullable isSearchable relation { type targetObjectMetadata { id nameSingular namePlural labelIdentifierFieldMetadataId fieldsList { id name label type isActive isSystem } } } morphId } } } } }"#;
const VIEWS_QUERY: &str = r#"query { views(paging: { first: 200 }, filter: {}) { edges { node { id name key objectMetadataId } } } }"#;
const VIEW_FIELDS_QUERY: &str = r#"query { viewFields(paging: { first: 2000 }, filter: {}) { edges { node { id fieldMetadataId viewId isVisible position size isActive } } } }"#;

#[derive(Debug, Clone)]
pub struct RecordMetadata {
    pub objects: Vec<ObjectMetadata>,
    pub view_metadata: front_core::metadata_store::RecordViewMetadata,
}

pub async fn load_record_metadata(token: &str) -> Result<RecordMetadata, String> {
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
        .execute_data(&crate::app::server_url(), VIEW_FIELDS_QUERY, options)
        .await
        .map_err(|error| error.to_string())?;
    let mut view_metadata =
        front_core::metadata_store::RecordViewMetadata::from_response(&views_response);
    view_metadata.view_fields =
        front_core::metadata_store::RecordViewMetadata::from_response(&view_fields_response)
            .view_fields;
    Ok(RecordMetadata {
        objects: ObjectMetadata::from_metadata_response(&objects_response),
        view_metadata,
    })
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
