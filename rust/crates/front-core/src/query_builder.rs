use crate::projection::project_node;
use crate::projection::ObjectMetadata;
use crate::projection::ProjectionOptions;
use serde::Serialize;
use serde_json::Map;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphQLDocument {
    pub query: String,
    pub operation_name: String,
    pub variables: Map<String, Value>,
}

impl GraphQLDocument {
    fn new(
        query: String,
        operation_name: impl Into<String>,
        variables: Map<String, Value>,
    ) -> Self {
        Self {
            query,
            operation_name: operation_name.into(),
            variables,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum QueryBuildError {
    #[error("invalid GraphQL object name: {0}")]
    InvalidObjectName(String),
}

pub const DEFAULT_PAGE_SIZE: usize = 60;

pub const WORKSPACE_MEMBER_PROJECTION: &str = "id name { firstName lastName } avatarUrl";

#[derive(Debug, Clone, Default)]
pub struct FindManyArgs {
    pub filter: Option<Value>,
    pub order_by: Option<Value>,
    pub limit: Option<usize>,
    pub after: Option<String>,
    pub offset: Option<i64>,
    pub depth: usize,
}

pub fn find_many_query(
    object: &ObjectMetadata,
    args: FindManyArgs,
) -> Result<GraphQLDocument, QueryBuildError> {
    validate_object_name(&object.name_singular)?;
    validate_object_name(&object.name_plural)?;

    let type_name = pascal_case(&object.name_singular);
    let operation = format!("FindMany{}", pascal_case(&object.name_plural));
    let projection = project_node(
        object,
        ProjectionOptions {
            depth: args.depth,
            include_system_fields: true,
            include_to_many_relations: false,
        },
    );
    let mut variables = Map::new();
    variables.insert(
        String::from("filter"),
        args.filter.unwrap_or_else(|| Value::Object(Map::new())),
    );
    variables.insert(
        String::from("orderBy"),
        args.order_by.unwrap_or_else(|| Value::Array(Vec::new())),
    );
    variables.insert(
        String::from("lastCursor"),
        args.after.map_or(Value::Null, Value::String),
    );
    variables.insert(
        String::from("limit"),
        Value::from(args.limit.unwrap_or(DEFAULT_PAGE_SIZE)),
    );
    variables.insert(
        String::from("offset"),
        args.offset.map_or(Value::Null, Value::from),
    );

    let variable_definitions = format!(
        "$filter: {type_name}FilterInput, $orderBy: [{type_name}OrderByInput], \
         $lastCursor: String, $limit: Int, $offset: Int"
    );
    let query = format!(
        "query {operation}({variable_definitions}) {{ {}(filter: $filter orderBy: $orderBy first: $limit after: $lastCursor offset: $offset) {{ edges {{ node {{ {projection} }} cursor }} pageInfo {{ hasNextPage hasPreviousPage startCursor endCursor }} totalCount }} }}",
        object.name_plural
    );

    Ok(GraphQLDocument::new(query, operation, variables))
}

pub fn aggregate_query(
    object: &ObjectMetadata,
    filter: Option<Value>,
) -> Result<GraphQLDocument, QueryBuildError> {
    validate_object_name(&object.name_singular)?;
    validate_object_name(&object.name_plural)?;

    let type_name = pascal_case(&object.name_singular);
    let operation = format!("Aggregate{}", pascal_case(&object.name_plural));
    let mut variables = Map::new();
    variables.insert(
        String::from("filter"),
        filter.unwrap_or_else(|| Value::Object(Map::new())),
    );
    let query = format!(
        "query {operation}($filter: {type_name}FilterInput) {{ {}(filter: $filter) {{ totalCount }} }}",
        object.name_plural
    );

    Ok(GraphQLDocument::new(query, operation, variables))
}

pub fn find_one_workspace_member_query(id: String) -> GraphQLDocument {
    let mut variables = Map::new();
    variables.insert(String::from("objectRecordId"), Value::String(id));
    let query = format!(
        "query FindOneWorkspaceMember($objectRecordId: UUID!) {{ workspaceMember(filter: {{ id: {{ eq: $objectRecordId }} }}) {{ {WORKSPACE_MEMBER_PROJECTION} }} }}"
    );
    GraphQLDocument::new(query, "FindOneWorkspaceMember", variables)
}

pub fn create_one_mutation(
    object: &ObjectMetadata,
    data: Value,
) -> Result<GraphQLDocument, QueryBuildError> {
    validate_object_name(&object.name_singular)?;
    let singular = pascal_case(&object.name_singular);
    let type_name = format!("{}CreateInput", singular);
    let projection = project_node(object, ProjectionOptions::default());
    let mut variables = Map::new();
    variables.insert(String::from("data"), data);
    let query = format!(
        "mutation CreateOne{singular}($data: {type_name}!) {{ create{singular}(data: $data) {{ {projection} }} }}"
    );
    Ok(GraphQLDocument::new(
        query,
        format!("CreateOne{singular}"),
        variables,
    ))
}

pub fn update_one_mutation(
    object: &ObjectMetadata,
    id: String,
    data: Value,
) -> Result<GraphQLDocument, QueryBuildError> {
    validate_object_name(&object.name_singular)?;
    let singular = pascal_case(&object.name_singular);
    let type_name = format!("{}UpdateInput", singular);
    let projection = project_node(object, ProjectionOptions::default());
    let mut variables = Map::new();
    variables.insert(String::from("id"), Value::String(id));
    variables.insert(String::from("data"), data);
    let query = format!(
        "mutation UpdateOne{singular}($id: UUID!, $data: {type_name}!) {{ update{singular}(id: $id, data: $data) {{ {projection} }} }}"
    );
    Ok(GraphQLDocument::new(
        query,
        format!("UpdateOne{singular}"),
        variables,
    ))
}

pub fn merge_many_mutation(
    object: &ObjectMetadata,
    ids: Vec<String>,
    conflict_priority_index: usize,
    dry_run: bool,
) -> Result<GraphQLDocument, QueryBuildError> {
    validate_object_name(&object.name_singular)?;
    validate_object_name(&object.name_plural)?;
    let plural = pascal_case(&object.name_plural);
    let mutation_field = format!("merge{plural}");
    let projection = project_node(
        object,
        ProjectionOptions {
            depth: 1,
            include_system_fields: true,
            include_to_many_relations: dry_run,
        },
    );
    let mut variables = Map::new();
    variables.insert(
        String::from("ids"),
        Value::Array(ids.into_iter().map(Value::String).collect()),
    );
    variables.insert(
        String::from("conflictPriorityIndex"),
        Value::from(conflict_priority_index as u64),
    );
    variables.insert(String::from("dryRun"), Value::Bool(dry_run));
    let query = format!(
        "mutation Merge{plural}($ids: [UUID!]!, $conflictPriorityIndex: Int!, $dryRun: Boolean) {{ {mutation_field}(ids: $ids, conflictPriorityIndex: $conflictPriorityIndex, dryRun: $dryRun) {{ {projection} }} }}"
    );
    Ok(GraphQLDocument::new(
        query,
        format!("Merge{plural}"),
        variables,
    ))
}

pub fn record_action_mutation(
    object: &ObjectMetadata,
    action: RecordAction,
    id: String,
) -> Result<GraphQLDocument, QueryBuildError> {
    validate_object_name(&object.name_singular)?;
    let singular = pascal_case(&object.name_singular);
    let projection = project_node(object, ProjectionOptions::default());
    let resolver = match action {
        RecordAction::Delete => "delete",
        RecordAction::Destroy => "destroy",
        RecordAction::Restore => "restore",
    };
    let mut variables = Map::new();
    variables.insert(String::from("id"), Value::String(id));
    let query = format!(
        "mutation {resolver_title}{singular}($id: UUID!) {{ {resolver}{singular}(id: $id) {{ {projection} }} }}",
        resolver_title = resolver
    );
    let operation = format!(
        "{resolver_title}{singular}",
        resolver_title = pascal_case(resolver)
    );
    Ok(GraphQLDocument::new(query, operation, variables))
}

#[derive(Debug, Clone, Copy)]
pub enum RecordAction {
    Delete,
    Destroy,
    Restore,
}

#[derive(Debug, Clone, Default)]
pub struct SearchQueryArgs {
    pub search_input: String,
    pub limit: usize,
    pub after: Option<String>,
    pub included_object_name_singulars: Option<Vec<String>>,
    pub excluded_object_name_singulars: Option<Vec<String>>,
    pub filter: Option<Value>,
}

pub fn search_query(args: SearchQueryArgs) -> GraphQLDocument {
    let mut variables = Map::new();
    let mut definitions = vec![
        String::from("$searchInput: String!"),
        String::from("$limit: Int!"),
    ];
    variables.insert(
        String::from("searchInput"),
        Value::String(args.search_input),
    );
    variables.insert(
        String::from("limit"),
        Value::from(args.limit.min(100) as u64),
    );
    if let Some(after) = args.after.filter(|value| !value.is_empty()) {
        definitions.push(String::from("$after: String"));
        variables.insert(String::from("after"), Value::String(after));
    }
    if let Some(included) = args
        .included_object_name_singulars
        .filter(|values| !values.is_empty())
    {
        definitions.push(String::from("$includedObjectNameSingulars: [String!]"));
        variables.insert(
            String::from("includedObjectNameSingulars"),
            Value::Array(included.into_iter().map(Value::String).collect()),
        );
    }
    if let Some(excluded) = args
        .excluded_object_name_singulars
        .filter(|values| !values.is_empty())
    {
        definitions.push(String::from("$excludedObjectNameSingulars: [String!]"));
        variables.insert(
            String::from("excludedObjectNameSingulars"),
            Value::Array(excluded.into_iter().map(Value::String).collect()),
        );
    }
    if let Some(filter) = args.filter {
        definitions.push(String::from("$filter: ObjectRecordFilterInput"));
        variables.insert(String::from("filter"), filter);
    }
    let query = format!(
        "query Search({}) {{ search({}) {{ edges {{ node {{ recordId objectNameSingular objectLabelSingular label imageUrl tsRankCD tsRank }} cursor }} pageInfo {{ endCursor hasNextPage }} }} }}",
        definitions.join(", "),
        definitions
            .iter()
            .map(|definition| {
                let name = definition.split(':').next().expect("variable definition");
                let argument = name.strip_prefix('$').unwrap_or(name);
                format!("{argument}: {name}")
            })
            .collect::<Vec<_>>()
            .join(", ")
    );
    GraphQLDocument::new(query, "Search", variables)
}

pub fn find_duplicates_query(
    object: &ObjectMetadata,
    ids: Vec<String>,
) -> Result<GraphQLDocument, QueryBuildError> {
    validate_object_name(&object.name_singular)?;
    let singular = pascal_case(&object.name_singular);
    let projection = project_node(
        object,
        ProjectionOptions {
            depth: 1,
            include_system_fields: true,
            include_to_many_relations: false,
        },
    );
    let mut variables = Map::new();
    variables.insert(
        String::from("ids"),
        Value::Array(ids.into_iter().map(Value::String).collect()),
    );
    let query = format!(
        "query FindDuplicate{singular}($ids: [UUID!]!) {{ {}Duplicates(ids: $ids) {{ edges {{ node {{ {projection} }} cursor }} pageInfo {{ hasNextPage startCursor endCursor }} }} }}",
        object.name_singular
    );
    Ok(GraphQLDocument::new(
        query,
        format!("FindDuplicate{singular}"),
        variables,
    ))
}

pub fn pascal_case(name: &str) -> String {
    let mut output = String::new();
    let mut uppercase = true;
    for character in name.chars() {
        if character.is_alphanumeric() {
            if uppercase {
                output.extend(character.to_uppercase());
                uppercase = false;
            } else {
                output.push(character);
            }
        } else {
            uppercase = true;
        }
    }
    output
}

fn validate_object_name(name: &str) -> Result<(), QueryBuildError> {
    let mut characters = name.chars();
    let valid_start = characters
        .next()
        .is_some_and(|character| character.is_ascii_alphabetic());
    if !valid_start
        || !characters.all(|character| character.is_ascii_alphanumeric() || character == '_')
    {
        return Err(QueryBuildError::InvalidObjectName(name.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn person() -> ObjectMetadata {
        serde_json::from_value(json!({
            "nameSingular": "person",
            "namePlural": "people",
            "fieldsList": [{"name": "id", "label": "ID", "type": "UUID"}, {"name": "name", "label": "Name", "type": "FULL_NAME"}]
        }))
        .unwrap()
    }

    #[test]
    fn find_many_query_declares_the_upstream_variables_and_arguments() {
        let document = find_many_query(
            &person(),
            FindManyArgs {
                limit: Some(2),
                filter: Some(json!({"name": {"lastName": {"eq": "Zhao"}}})),
                order_by: Some(json!([{"position": "AscNullsFirst"}])),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            document.query,
            "query FindManyPeople($filter: PersonFilterInput, $orderBy: [PersonOrderByInput], $lastCursor: String, $limit: Int, $offset: Int) { people(filter: $filter orderBy: $orderBy first: $limit after: $lastCursor offset: $offset) { edges { node { id name { firstName lastName } } cursor } pageInfo { hasNextPage hasPreviousPage startCursor endCursor } totalCount } }"
        );
        assert_eq!(document.variables["limit"], 2);
        assert_eq!(
            document.variables["filter"],
            json!({"name": {"lastName": {"eq": "Zhao"}}})
        );
        assert_eq!(
            document.variables["orderBy"],
            json!([{"position": "AscNullsFirst"}])
        );
        assert!(document.variables["lastCursor"].is_null());
        assert!(document.variables["offset"].is_null());
    }

    #[test]
    fn find_many_query_always_sends_the_filter_argument() {
        let document = find_many_query(&person(), FindManyArgs::default()).unwrap();
        assert!(document.query.contains("filter: $filter"));
        assert_eq!(document.variables["filter"], json!({}));
        assert_eq!(document.variables["limit"], 60);
        assert_eq!(document.variables["orderBy"], json!([]));
    }

    #[test]
    fn find_many_query_sends_the_cursor_and_offset_it_was_given() {
        let document = find_many_query(
            &person(),
            FindManyArgs {
                limit: Some(20),
                after: Some(String::from("cursor")),
                offset: Some(40),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(document.variables["lastCursor"], "cursor");
        assert_eq!(document.variables["offset"], 40);
    }

    #[test]
    fn aggregate_query_sends_the_total_count_in_its_own_operation() {
        let document = aggregate_query(&person(), None).unwrap();
        assert_eq!(
            document.query,
            "query AggregatePeople($filter: PersonFilterInput) { people(filter: $filter) { totalCount } }"
        );
        assert_eq!(document.variables["filter"], json!({}));
    }

    #[test]
    fn find_one_workspace_member_query_filters_on_the_object_record_id() {
        let document = find_one_workspace_member_query(String::from("member-1"));
        assert_eq!(
            document.query,
            "query FindOneWorkspaceMember($objectRecordId: UUID!) { workspaceMember(filter: { id: { eq: $objectRecordId } }) { id name { firstName lastName } avatarUrl } }"
        );
        assert_eq!(document.variables["objectRecordId"], "member-1");
    }

    #[test]
    fn create_one_mutation_uses_the_upstream_resolver_name_and_input_type() {
        let document =
            create_one_mutation(&person(), json!({"name": {"firstName": "Ada"}})).unwrap();
        assert_eq!(
            document.query,
            "mutation CreateOnePerson($data: PersonCreateInput!) { createPerson(data: $data) { id name { firstName lastName } } }"
        );
    }

    #[test]
    fn record_action_mutations_keep_the_upstream_singular_resolvers() {
        for (action, resolver) in [
            (RecordAction::Delete, "deletePerson"),
            (RecordAction::Destroy, "destroyPerson"),
            (RecordAction::Restore, "restorePerson"),
        ] {
            let document = record_action_mutation(&person(), action, "p1".into()).unwrap();
            assert!(document.query.contains(&format!("{resolver}(id: $id)")));
        }
    }

    #[test]
    fn search_query_uses_the_upstream_connection_shape() {
        let document = search_query(SearchQueryArgs {
            search_input: String::from("Ada"),
            limit: 20,
            after: Some(String::from("cursor")),
            included_object_name_singulars: Some(vec![String::from("person")]),
            excluded_object_name_singulars: Some(vec![String::from("task")]),
            filter: Some(json!({"id": {"eq": "8f3a0e5a-6f2d-4f4f-9a1e-2f7f0f6f4d51"}})),
        });
        assert!(document.query.starts_with(
            "query Search($searchInput: String!, $limit: Int!, $after: String, $includedObjectNameSingulars: [String!]"
        ));
        assert!(
            document
                .query
                .contains("search(searchInput: $searchInput, limit: $limit, after: $after"),
            "{}",
            document.query
        );
        assert!(document
            .query
            .contains("node { recordId objectNameSingular objectLabelSingular label imageUrl tsRankCD tsRank }"));
        assert!(document
            .query
            .contains("pageInfo { endCursor hasNextPage }"));
        assert_eq!(document.variables["limit"], 20);
        assert_eq!(document.variables["after"], "cursor");
    }

    #[test]
    fn duplicate_query_uses_the_upstream_connection_list() {
        let document = find_duplicates_query(&person(), vec![String::from("person-1")]).unwrap();
        assert_eq!(
            document.query,
            "query FindDuplicatePerson($ids: [UUID!]!) { personDuplicates(ids: $ids) { edges { node { id name { firstName lastName } } cursor } pageInfo { hasNextPage startCursor endCursor } } }"
        );
        assert_eq!(document.variables["ids"], json!(["person-1"]));
    }

    #[test]
    fn invalid_object_names_are_rejected_before_query_generation() {
        let mut object = person();
        object.name_plural = "people); DROP TABLE".into();
        assert!(matches!(
            find_many_query(&object, FindManyArgs::default()),
            Err(QueryBuildError::InvalidObjectName(_))
        ));
    }
}
