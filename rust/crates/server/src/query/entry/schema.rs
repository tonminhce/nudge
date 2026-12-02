use std::collections::HashMap;

use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::FlatFieldMetadata;
use crate::metadata::flat::FlatObjectMetadata;
use crate::metadata::flat::FlatWorkspaceMaps;
use crate::metadata::names::camel_case;
use crate::metadata::names::pascal_case;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolverMethod {
    FindMany,
    FindOne,
    FindDuplicates,
    CreateOne,
    CreateMany,
    UpdateOne,
    UpdateMany,
    DeleteOne,
    DestroyOne,
    RestoreOne,
    GroupBy,
    MergeMany,
}

impl ResolverMethod {
    pub fn is_query(self) -> bool {
        matches!(
            self,
            Self::FindMany | Self::FindOne | Self::FindDuplicates | Self::GroupBy
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::FindMany => "findMany",
            Self::FindOne => "findOne",
            Self::FindDuplicates => "findDuplicates",
            Self::CreateOne => "createOne",
            Self::CreateMany => "createMany",
            Self::UpdateOne => "updateOne",
            Self::UpdateMany => "updateMany",
            Self::DeleteOne => "deleteOne",
            Self::DestroyOne => "destroyOne",
            Self::RestoreOne => "restoreOne",
            Self::GroupBy => "groupBy",
            Self::MergeMany => "mergeMany",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RootResolver {
    pub method: ResolverMethod,
    pub object_name_singular: String,
}

#[derive(Debug, Clone)]
pub struct WorkspaceSchema {
    objects: Vec<FlatObjectMetadata>,
    fields_by_object_id: HashMap<String, Vec<FlatFieldMetadata>>,
    resolvers_by_root: HashMap<String, RootResolver>,
}

impl WorkspaceSchema {
    pub fn build(maps: &FlatWorkspaceMaps) -> Self {
        let mut objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .cloned()
            .collect::<Vec<_>>();
        objects.sort_by(|left, right| left.name_singular.cmp(&right.name_singular));

        let mut fields_by_object_id = HashMap::new();

        for object in &objects {
            let fields = object
                .field_ids
                .iter()
                .filter_map(|field_id| maps.field_metadata_maps.find_by_id(field_id))
                .cloned()
                .collect::<Vec<_>>();

            fields_by_object_id.insert(object.id.to_string(), fields);
        }

        let mut resolvers_by_root = HashMap::new();

        for object in &objects {
            for (method, root) in [
                (ResolverMethod::FindMany, camel_case(&object.name_plural)),
                (ResolverMethod::FindOne, camel_case(&object.name_singular)),
                (
                    ResolverMethod::CreateOne,
                    format!("create{}", pascal_case(&object.name_singular)),
                ),
                (
                    ResolverMethod::CreateMany,
                    format!("create{}", pascal_case(&object.name_plural)),
                ),
                (
                    ResolverMethod::UpdateOne,
                    format!("update{}", pascal_case(&object.name_singular)),
                ),
                (
                    ResolverMethod::UpdateMany,
                    format!("updateMany{}", pascal_case(&object.name_plural)),
                ),
                (
                    ResolverMethod::DeleteOne,
                    format!("delete{}", pascal_case(&object.name_singular)),
                ),
                (
                    ResolverMethod::DestroyOne,
                    format!("destroy{}", pascal_case(&object.name_singular)),
                ),
                (
                    ResolverMethod::RestoreOne,
                    format!("restore{}", pascal_case(&object.name_singular)),
                ),
                (
                    ResolverMethod::GroupBy,
                    format!("{}GroupBy", camel_case(&object.name_plural)),
                ),
                (
                    ResolverMethod::MergeMany,
                    format!("merge{}", pascal_case(&object.name_plural)),
                ),
            ] {
                resolvers_by_root.insert(
                    root,
                    RootResolver {
                        method,
                        object_name_singular: object.name_singular.clone(),
                    },
                );
            }
            if object.duplicate_criteria.is_some() {
                resolvers_by_root.insert(
                    format!("{}Duplicates", camel_case(&object.name_singular)),
                    RootResolver {
                        method: ResolverMethod::FindDuplicates,
                        object_name_singular: object.name_singular.clone(),
                    },
                );
            }
        }

        Self {
            objects,
            fields_by_object_id,
            resolvers_by_root,
        }
    }

    pub fn resolver(&self, root_field: &str) -> Option<&RootResolver> {
        self.resolvers_by_root.get(root_field)
    }

    pub fn object(&self, name_singular: &str) -> Option<&FlatObjectMetadata> {
        self.objects
            .iter()
            .find(|object| object.name_singular == name_singular)
    }

    pub fn object_by_id(&self, id: &uuid::Uuid) -> Option<&FlatObjectMetadata> {
        self.objects.iter().find(|object| object.id == *id)
    }

    pub fn fields(&self, object_name_singular: &str) -> &[FlatFieldMetadata] {
        self.object(object_name_singular)
            .and_then(|object| self.fields_by_object_id.get(&object.id.to_string()))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    pub fn objects(&self) -> &[FlatObjectMetadata] {
        &self.objects
    }

    pub fn query_root_fields(&self) -> Vec<String> {
        let mut fields = self
            .objects
            .iter()
            .flat_map(|object| {
                [
                    camel_case(&object.name_plural),
                    camel_case(&object.name_singular),
                ]
            })
            .collect::<Vec<_>>();
        fields.push(String::from("search"));
        fields.extend(self.objects.iter().filter_map(|object| {
            object
                .duplicate_criteria
                .as_ref()
                .map(|_| format!("{}Duplicates", camel_case(&object.name_singular)))
        }));
        fields.extend(
            self.objects
                .iter()
                .map(|object| format!("{}GroupBy", camel_case(&object.name_plural))),
        );
        fields
    }

    pub fn mutation_root_fields(&self) -> Vec<String> {
        self.objects
            .iter()
            .flat_map(|object| {
                [
                    format!("create{}", pascal_case(&object.name_singular)),
                    format!("create{}", pascal_case(&object.name_plural)),
                    format!("update{}", pascal_case(&object.name_singular)),
                    format!("updateMany{}", pascal_case(&object.name_plural)),
                    format!("delete{}", pascal_case(&object.name_singular)),
                    format!("destroy{}", pascal_case(&object.name_singular)),
                    format!("restore{}", pascal_case(&object.name_singular)),
                    format!("merge{}", pascal_case(&object.name_plural)),
                ]
            })
            .collect()
    }

    pub fn sdl(&self) -> String {
        let mut sdl = String::from("schema {\n  query: Query\n  mutation: Mutation\n}\n\n");
        sdl.push_str("scalar DateTime\nscalar JSON\nscalar RawJson\nscalar UUID\n\n");
        sdl.push_str("type FileObject {\n  fileId: UUID!\n  label: String!\n  extension: String\n  url: String\n}\n\n");
        sdl.push_str("type FileUploadTarget {\n  fileId: UUID!\n  uploadUrl: String!\n  contentType: String!\n  expiresAt: DateTime!\n}\n\n");
        sdl.push_str("type FileWithSignedUrl {\n  id: UUID!\n  path: String!\n  size: Float!\n  createdAt: DateTime!\n  url: String!\n}\n\n");
        sdl.push_str("enum FilterIs {\n  NULL\n  NOT_NULL\n}\n\n");
        sdl.push_str("input UUIDFilter {\n  eq: UUID\n  gt: UUID\n  gte: UUID\n  in: [UUID]\n  lt: UUID\n  lte: UUID\n  neq: UUID\n  is: FilterIs\n}\n\n");
        sdl.push_str("input DateTimeFilter {\n  eq: DateTime\n  gt: DateTime\n  gte: DateTime\n  in: [DateTime!]\n  lt: DateTime\n  lte: DateTime\n  neq: DateTime\n  is: FilterIs\n  gtField: String\n  gteField: String\n  ltField: String\n  lteField: String\n}\n\n");
        sdl.push_str("input ObjectRecordFilterInput {\n  and: [ObjectRecordFilterInput]\n  not: ObjectRecordFilterInput\n  or: [ObjectRecordFilterInput]\n  id: UUIDFilter\n  createdAt: DateTimeFilter\n  updatedAt: DateTimeFilter\n  deletedAt: DateTimeFilter\n}\n\n");
        sdl.push_str("type PageInfo {\n  startCursor: String\n  endCursor: String\n  hasNextPage: Boolean!\n  hasPreviousPage: Boolean!\n}\n\n");
        sdl.push_str("enum DateGranularityEnum {\n  DAY\n  MONTH\n  QUARTER\n  YEAR\n  WEEK\n  DAY_OF_THE_WEEK\n  MONTH_OF_THE_YEAR\n  QUARTER_OF_THE_YEAR\n  NONE\n}\n\n");
        sdl.push_str("enum FirstDayOfTheWeek {\n  MONDAY\n  SUNDAY\n  SATURDAY\n}\n\n");
        sdl.push_str("enum OrderByDirection {\n  AscNullsFirst\n  AscNullsLast\n  DescNullsFirst\n  DescNullsLast\n}\n\n");
        sdl.push_str("input GroupByDateGranularityInput {\n  granularity: DateGranularityEnum\n  weekStartDay: FirstDayOfTheWeek\n  timeZone: String\n}\n\n");
        sdl.push_str("input OrderByDateGranularityInput {\n  orderBy: OrderByDirection\n  granularity: DateGranularityEnum\n}\n\n");
        for field_type in group_by_composite_types(self) {
            let type_name = composite_type_name(field_type);
            let group_by_fields = composite_group_by_input_fields(field_type);
            sdl.push_str(&format!("input {type_name}GroupByInput {{\n"));
            for (name, field_type) in group_by_fields {
                sdl.push_str(&format!("  {name}: {field_type}\n"));
            }
            sdl.push_str("}\n\n");
            let order_by_fields = composite_order_by_input_fields(field_type);
            sdl.push_str(&format!("input {type_name}OrderByInput {{\n"));
            for (name, field_type) in order_by_fields {
                sdl.push_str(&format!("  {name}: {field_type}\n"));
            }
            sdl.push_str("}\n\n");
        }

        for object in &self.objects {
            let type_name = pascal_case(&object.name_singular);
            let connection_name = format!("{type_name}Connection");
            let edge_name = format!("{type_name}Edge");

            sdl.push_str(&format!("type {type_name} {{\n"));
            sdl.push_str("  id: ID!\n");

            for field in self.fields(&object.name_singular) {
                if field.field_type == crate::metadata::flat::FieldMetadataType::Relation {
                    let relation_type = field
                        .settings
                        .as_ref()
                        .and_then(|settings| settings.get("relationType"))
                        .and_then(serde_json::Value::as_str);

                    if relation_type == Some("MANY_TO_ONE") {
                        let target = field
                            .relation_target_object_metadata_id
                            .and_then(|target_id| {
                                self.objects.iter().find(|object| object.id == target_id)
                            })
                            .map(|object| pascal_case(&object.name_singular))
                            .unwrap_or_else(|| "JSON".to_string());

                        sdl.push_str(&format!("  {}: {target}\n", field.name));
                        continue;
                    }

                    if relation_type == Some("ONE_TO_MANY") {
                        let target = field
                            .relation_target_object_metadata_id
                            .and_then(|target_id| {
                                self.objects.iter().find(|object| object.id == target_id)
                            })
                            .map(|object| pascal_case(&object.name_singular))
                            .unwrap_or_else(|| "JSON".to_string());

                        sdl.push_str(&format!("  {}: [{target}Connection!]\n", field.name));
                        continue;
                    }
                }

                if field.field_type == crate::metadata::flat::FieldMetadataType::MorphRelation {
                    sdl.push_str(&format!("  {}: JSON\n", field.name));
                    continue;
                }

                sdl.push_str(&format!(
                    "  {}: {}\n",
                    field.name,
                    graphql_scalar(field.field_type)
                ));
            }

            sdl.push_str("  createdBy: JSON\n  updatedBy: JSON\n}\n\n");
            sdl.push_str(&format!(
                "type {edge_name} {{\n  node: {type_name}!\n  cursor: String!\n}}\n\n"
            ));
            sdl.push_str(&format!("type {connection_name} {{\n  totalCount: Int\n"));
            for (aggregate_name, aggregate_type) in
                group_by_aggregate_output_fields(self.fields(&object.name_singular))
                    .into_iter()
                    .skip(1)
            {
                sdl.push_str(&format!("  {aggregate_name}: {aggregate_type}\n"));
            }
            sdl.push_str(&format!(
                "  edges: [{edge_name}!]\n  pageInfo: PageInfo!\n}}\n\n"
            ));
            let group_by_connection_name = format!("{type_name}GroupByConnection");
            let group_by_input_name = format!("{type_name}GroupByInput");
            let filter_input_name = format!("{type_name}FilterInput");
            sdl.push_str(&format!("input {filter_input_name} {{\n"));
            for (field_name, field_type) in
                group_by_filter_input_fields(self, &object.name_singular)
            {
                sdl.push_str(&format!("  {field_name}: {field_type}\n"));
            }
            sdl.push_str("}\n\n");
            sdl.push_str(&format!("input {group_by_input_name} {{\n"));
            for (field_name, field_type) in group_by_input_fields(self, &object.name_singular) {
                sdl.push_str(&format!("  {field_name}: {field_type}\n"));
            }
            sdl.push_str("}\n\n");
            let group_order_aggregate_type = format!("{type_name}OrderByWithGroupByAggregateInput");
            sdl.push_str(&format!("input {group_order_aggregate_type} {{\n"));
            for (field_name, _) in
                group_by_aggregate_output_fields(self.fields(&object.name_singular))
            {
                sdl.push_str(&format!("  {field_name}: OrderByDirection\n"));
            }
            sdl.push_str("}\n\n");
            let group_order_type = format!("{type_name}OrderByWithGroupByInput");
            sdl.push_str(&format!("input {group_order_type} {{\n"));
            sdl.push_str(&format!("  aggregate: {group_order_aggregate_type}\n"));
            for (field_name, field_type) in
                group_by_order_dimension_fields(self, &object.name_singular)
            {
                sdl.push_str(&format!("  {field_name}: {field_type}\n"));
            }
            sdl.push_str("}\n\n");
            let record_order_type = format!("{type_name}OrderByInput");
            sdl.push_str(&format!("input {record_order_type} {{\n"));
            for (field_name, field_type) in order_by_input_fields(self, &object.name_singular) {
                sdl.push_str(&format!("  {field_name}: {field_type}\n"));
            }
            sdl.push_str("}\n\n");
            sdl.push_str(&format!("type {group_by_connection_name} {{\n"));
            sdl.push_str("  totalCount: Int\n");
            for (aggregate_name, aggregate_type) in
                group_by_aggregate_output_fields(self.fields(&object.name_singular))
                    .into_iter()
                    .skip(1)
            {
                sdl.push_str(&format!("  {aggregate_name}: {aggregate_type}\n"));
            }
            sdl.push_str(&format!("  edges: [{edge_name}!]\n"));
            sdl.push_str("  pageInfo: PageInfo!\n  groupByDimensionValues: JSON!\n}\n\n");
        }

        sdl.push_str("type SearchRecord {\n  recordId: UUID!\n  objectNameSingular: String!\n  objectLabelSingular: String!\n  label: String!\n  imageUrl: String\n  tsRankCD: Float!\n  tsRank: Float!\n}\n\n");
        sdl.push_str("type SearchResultEdge {\n  node: SearchRecord!\n  cursor: String!\n}\n\n");
        sdl.push_str(
            "type SearchResultPageInfo {\n  endCursor: String\n  hasNextPage: Boolean!\n}\n\n",
        );
        sdl.push_str("type SearchResultConnection {\n  edges: [SearchResultEdge!]!\n  pageInfo: SearchResultPageInfo!\n}\n\n");
        sdl.push_str("type Query {\n");
        sdl.push_str("  search(searchInput: String!, limit: Int!, after: String, includedObjectNameSingulars: [String!], filter: ObjectRecordFilterInput, excludedObjectNameSingulars: [String!]): SearchResultConnection!\n");

        for object in &self.objects {
            let type_name = pascal_case(&object.name_singular);
            let connection_name = format!("{type_name}Connection");
            let plural_camel = camel_case(&object.name_plural);
            let singular_camel = camel_case(&object.name_singular);

            sdl.push_str(&format!(
                "  {plural_camel}(first: Int, last: Int, offset: Int, before: String, after: String, filter: JSON, orderBy: [JSON!]): {connection_name}!\n"
            ));
            sdl.push_str(&format!(
                "  {singular_camel}(filter: JSON!): {type_name}!\n"
            ));
            let group_by_input_name = format!("{type_name}GroupByInput");
            let group_by_connection_name = format!("{type_name}GroupByConnection");
            let group_order_type = format!("{type_name}OrderByWithGroupByInput");
            let record_order_type = format!("{type_name}OrderByInput");
            sdl.push_str(&format!(
                "  {plural_camel}GroupBy(groupBy: [{group_by_input_name}!]!, filter: {type_name}FilterInput, orderBy: [{group_order_type}!], orderByForRecords: [{record_order_type}!], viewId: UUID, limit: Int, offsetForRecords: Int): [{group_by_connection_name}!]!\n"
            ));
            if object.duplicate_criteria.is_some() {
                sdl.push_str(&format!(
                    "  {singular_camel}Duplicates(ids: [UUID], data: [{type_name}CreateInput]): [{connection_name}!]\n"
                ));
            }
        }

        sdl.push_str("}\n\ntype Mutation {\n");
        sdl.push_str("  createFileUpload(filename: String!, size: Float!, fileFolder: String!, fieldMetadataId: String, fieldMetadataUniversalIdentifier: String): FileUploadTarget!\n");
        sdl.push_str("  completeFileUpload(fileId: String!): FileWithSignedUrl!\n");
        sdl.push_str("  abortFileUpload(fileId: String!): Boolean!\n");

        for object in &self.objects {
            let type_name = pascal_case(&object.name_singular);
            let singular = pascal_case(&object.name_singular);
            let plural = pascal_case(&object.name_plural);

            for prefix in ["create", "update", "delete", "destroy", "restore"] {
                let name = format!("{prefix}{singular}");

                sdl.push_str(&format!(
                    "  {name}(data: JSON, upsert: Boolean, id: ID): {type_name}!\n"
                ));
            }

            let name = format!("create{plural}");
            sdl.push_str(&format!(
                "  {name}(data: [JSON!]!, upsert: Boolean): [{type_name}!]!\n"
            ));
            sdl.push_str(&format!(
                "  updateMany{plural}(filter: JSON!, data: JSON!): [{type_name}!]!\n"
            ));
            sdl.push_str(&format!(
                "  merge{plural}(ids: [UUID!]!, conflictPriorityIndex: Int!, dryRun: Boolean = false): {type_name}!\n"
            ));
        }

        sdl.push_str("}\n");
        sdl
    }
}

pub fn is_group_by_dimension_field(field: &FlatFieldMetadata) -> bool {
    if matches!(
        field.field_type,
        FieldMetadataType::TsVector
            | FieldMetadataType::RawJson
            | FieldMetadataType::Files
            | FieldMetadataType::Position
    ) || matches!(field.name.as_str(), "id" | "deletedAt" | "searchVector")
    {
        return false;
    }
    if field.is_system
        && !matches!(
            field.name.as_str(),
            "createdAt" | "updatedAt" | "createdBy" | "updatedBy"
        )
    {
        return false;
    }
    if matches!(
        field.field_type,
        FieldMetadataType::Relation | FieldMetadataType::MorphRelation
    ) && field
        .settings
        .as_ref()
        .and_then(|settings| settings.get("relationType"))
        .and_then(serde_json::Value::as_str)
        == Some("ONE_TO_MANY")
    {
        return false;
    }

    true
}

pub fn group_by_input_fields(schema: &WorkspaceSchema, object_name: &str) -> Vec<(String, String)> {
    schema
        .fields(object_name)
        .iter()
        .filter(|field| is_group_by_dimension_field(field))
        .filter_map(|field| {
            let input_type = match field.field_type {
                FieldMetadataType::Date | FieldMetadataType::DateTime => {
                    String::from("GroupByDateGranularityInput")
                }
                FieldMetadataType::Relation | FieldMetadataType::MorphRelation => {
                    let target = relation_target_object(schema, field)?;
                    format!("{}GroupByInput", pascal_case(&target.name_singular))
                }
                field_type
                    if crate::workspace_migrations::column_defs::composite_types::is_composite_field_metadata_type(
                        crate::workspace_migrations::runner::ddl_field_type(field_type),
                    ) =>
                {
                    format!("{}GroupByInput", composite_type_name(field_type))
                }
                _ => String::from("Boolean"),
            };
            Some((field.name.clone(), input_type))
        })
        .collect()
}

pub fn group_by_filter_input_fields(
    schema: &WorkspaceSchema,
    object_name: &str,
) -> Vec<(String, String)> {
    let type_name = pascal_case(object_name);
    let mut fields = vec![
        (String::from("and"), format!("[{type_name}FilterInput!]")),
        (String::from("not"), format!("{type_name}FilterInput")),
        (String::from("or"), format!("[{type_name}FilterInput!]")),
    ];
    for field in schema.fields(object_name) {
        match field.field_type {
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation => {
                let relation_type = field
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.get("relationType"))
                    .and_then(serde_json::Value::as_str);
                if relation_type == Some("ONE_TO_MANY") {
                    continue;
                }
                fields.push((
                    crate::metadata::names::compute_relation_join_column_name(&field.name),
                    String::from("UUIDFilter"),
                ));
                if let Some(target) = relation_target_object(schema, field) {
                    fields.push((
                        field.name.clone(),
                        format!("{}FilterInput", pascal_case(&target.name_singular)),
                    ));
                }
            }
            _ => fields.push((field.name.clone(), String::from("JSON"))),
        }
    }
    fields
}

pub fn group_by_order_dimension_fields(
    schema: &WorkspaceSchema,
    object_name: &str,
) -> Vec<(String, String)> {
    schema
        .fields(object_name)
        .iter()
        .filter(|field| is_group_by_dimension_field(field))
        .filter_map(|field| {
            let input_type = match field.field_type {
                FieldMetadataType::Date | FieldMetadataType::DateTime => {
                    String::from("OrderByDateGranularityInput")
                }
                FieldMetadataType::Relation | FieldMetadataType::MorphRelation => {
                    let target = relation_target_object(schema, field)?;
                    format!("{}OrderByWithGroupByInput", pascal_case(&target.name_singular))
                }
                field_type
                    if crate::workspace_migrations::column_defs::composite_types::is_composite_field_metadata_type(
                        crate::workspace_migrations::runner::ddl_field_type(field_type),
                    ) =>
                {
                    format!("{}OrderByInput", composite_type_name(field_type))
                }
                _ => String::from("OrderByDirection"),
            };
            Some((field.name.clone(), input_type))
        })
        .collect()
}

pub fn order_by_input_fields(schema: &WorkspaceSchema, object_name: &str) -> Vec<(String, String)> {
    let mut output = Vec::new();
    for field in schema.fields(object_name) {
        match field.field_type {
            FieldMetadataType::Relation | FieldMetadataType::MorphRelation => {
                let relation_type = field
                    .settings
                    .as_ref()
                    .and_then(|settings| settings.get("relationType"))
                    .and_then(serde_json::Value::as_str);
                if relation_type == Some("ONE_TO_MANY") {
                    continue;
                }
                output.push((
                    crate::metadata::names::compute_relation_join_column_name(&field.name),
                    String::from("OrderByDirection"),
                ));
                if let Some(target) = relation_target_object(schema, field) {
                    output.push((
                        field.name.clone(),
                        format!("{}OrderByInput", pascal_case(&target.name_singular)),
                    ));
                }
            }
            field_type
                if crate::workspace_migrations::column_defs::composite_types::is_composite_field_metadata_type(
                    crate::workspace_migrations::runner::ddl_field_type(field_type),
                ) =>
            {
                output.push((
                    field.name.clone(),
                    format!("{}OrderByInput", composite_type_name(field_type)),
                ));
            }
            _ => output.push((field.name.clone(), String::from("OrderByDirection"))),
        }
    }
    output
}

pub fn group_by_composite_types(schema: &WorkspaceSchema) -> Vec<FieldMetadataType> {
    let mut types = Vec::new();
    for field in schema
        .objects()
        .iter()
        .flat_map(|object| schema.fields(&object.name_singular))
    {
        if crate::workspace_migrations::column_defs::composite_types::is_composite_field_metadata_type(
            crate::workspace_migrations::runner::ddl_field_type(field.field_type),
        ) && !types.contains(&field.field_type)
        {
            types.push(field.field_type);
        }
    }
    types
}

pub fn composite_group_by_input_fields(field_type: FieldMetadataType) -> Vec<(String, String)> {
    crate::workspace_migrations::column_defs::composite_types::composite_properties(
        crate::workspace_migrations::runner::ddl_field_type(field_type),
    )
    .iter()
    .filter(|property| {
        property.field_type != crate::workspace_migrations::column_defs::FieldMetadataType::RawJson
    })
    .map(|property| (property.name.to_string(), String::from("Boolean")))
    .collect()
}

pub fn composite_order_by_input_fields(field_type: FieldMetadataType) -> Vec<(String, String)> {
    crate::workspace_migrations::column_defs::composite_types::composite_properties(
        crate::workspace_migrations::runner::ddl_field_type(field_type),
    )
    .iter()
    .map(|property| (property.name.to_string(), String::from("OrderByDirection")))
    .collect()
}

fn relation_target_object<'a>(
    schema: &'a WorkspaceSchema,
    field: &FlatFieldMetadata,
) -> Option<&'a FlatObjectMetadata> {
    field
        .relation_target_object_metadata_id
        .and_then(|target_id| schema.objects.iter().find(|object| object.id == target_id))
}

pub fn composite_type_name(field_type: FieldMetadataType) -> String {
    pascal_case(&field_type.as_str().to_ascii_lowercase())
}

pub fn aggregate_sub_fields(field_type: FieldMetadataType) -> Option<&'static [&'static str]> {
    match field_type {
        FieldMetadataType::Currency => Some(&["amountMicros", "currencyCode"]),
        FieldMetadataType::FullName => Some(&["firstName", "lastName"]),
        FieldMetadataType::Address => Some(&[
            "addressStreet1",
            "addressStreet2",
            "addressCity",
            "addressPostcode",
            "addressState",
            "addressCountry",
            "addressLat",
            "addressLng",
        ]),
        FieldMetadataType::Links => Some(&["primaryLinkUrl"]),
        FieldMetadataType::Actor => Some(&["workspaceMemberId", "source"]),
        FieldMetadataType::Emails => Some(&["primaryEmail"]),
        FieldMetadataType::Phones => Some(&[
            "primaryPhoneNumber",
            "primaryPhoneCountryCode",
            "primaryPhoneCallingCode",
        ]),
        FieldMetadataType::RichText => Some(&["blocknote", "markdown", "tiptap"]),
        _ => None,
    }
}

pub fn group_by_aggregate_output_fields(
    fields: &[FlatFieldMetadata],
) -> Vec<(String, &'static str)> {
    let mut output = vec![(String::from("totalCount"), "Int")];

    for field in fields {
        if field.field_type == FieldMetadataType::Relation {
            continue;
        }

        let suffix = capitalize_first(&field.name);
        for operation in [
            "countUniqueValues",
            "countEmpty",
            "countNotEmpty",
            "percentageEmpty",
            "percentageNotEmpty",
        ] {
            output.push((
                format!("{operation}{suffix}"),
                if operation.starts_with("percentage") {
                    "Float"
                } else {
                    "Int"
                },
            ));
        }

        if matches!(
            field.field_type,
            FieldMetadataType::Date | FieldMetadataType::DateTime
        ) {
            output.push((format!("min{suffix}"), "DateTime"));
            output.push((format!("max{suffix}"), "DateTime"));
        }

        match field.field_type {
            FieldMetadataType::Boolean => {
                output.push((format!("countTrue{suffix}"), "Int"));
                output.push((format!("countFalse{suffix}"), "Int"));
            }
            FieldMetadataType::Number => {
                output.push((format!("min{suffix}"), "Float"));
                output.push((format!("max{suffix}"), "Float"));
                output.push((format!("avg{suffix}"), "Float"));
                output.push((format!("sum{suffix}"), "Float"));
            }
            FieldMetadataType::Rating => {
                output.push((format!("min{suffix}"), "Float"));
                output.push((format!("max{suffix}"), "Float"));
                output.push((format!("avg{suffix}"), "Float"));
            }
            FieldMetadataType::Currency => {
                for operation in ["min", "max", "sum", "avg"] {
                    output.push((format!("{operation}{suffix}AmountMicros"), "Float"));
                }
            }
            _ => {}
        }
    }

    output
}

fn capitalize_first(value: &str) -> String {
    let mut characters = value.chars();
    match characters.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
    }
}

fn graphql_scalar(field_type: crate::metadata::flat::FieldMetadataType) -> &'static str {
    use crate::metadata::flat::FieldMetadataType::*;

    match field_type {
        Uuid => "ID",
        Boolean => "Boolean",
        Number | Numeric | Rating | Position => "Float",
        Date => "Date",
        DateTime => "DateTime",
        RawJson => "RawJson",
        Files => "[FileObject]",
        Array | MultiSelect => "[String!]",
        _ => "String",
    }
}

pub const INTROSPECTION_FIELDS: [&str; 2] = ["__schema", "__type"];

pub const CORE_FIELDS: [&str; 12] = [
    "currentUser",
    "currentWorkspace",
    "workspaceMember",
    "workspaceMembers",
    "user",
    "users",
    "findWorkspaceFromInviteHash",
    "validateWorkspaceInviteHash",
    "apiKey",
    "apiKeys",
    "recordPermissions",
    "__typename",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootClassification {
    Introspection,
    Workspace,
    Core,
}

pub fn classify_root(root_field: &str, schema: &WorkspaceSchema) -> RootClassification {
    if INTROSPECTION_FIELDS.contains(&root_field) {
        return RootClassification::Introspection;
    }

    if root_field == "search" || schema.resolver(root_field).is_some() {
        return RootClassification::Workspace;
    }

    RootClassification::Core
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::flat::FlatWorkspaceMaps;
    use serde_json::json;

    fn schema_with_person() -> WorkspaceSchema {
        let mut maps = FlatWorkspaceMaps::default();
        let object = FlatObjectMetadata {
            id: uuid::Uuid::from_u128(1),
            name_singular: String::from("person"),
            name_plural: String::from("people"),
            duplicate_criteria: Some(json!([["nameFirstName", "nameLastName"]])),
            ..FlatObjectMetadata::default()
        };

        let universal_identifier = object.universal_identifier.clone();

        maps.object_metadata_maps.add(
            object.id.to_string(),
            object,
            universal_identifier,
            uuid::Uuid::nil().to_string(),
        );

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn resolver_names_match_the_upstream_get_resolver_name_contract() {
        let schema = schema_with_person();

        for (root, method) in [
            ("people", ResolverMethod::FindMany),
            ("person", ResolverMethod::FindOne),
            ("personDuplicates", ResolverMethod::FindDuplicates),
            ("createPerson", ResolverMethod::CreateOne),
            ("createPeople", ResolverMethod::CreateMany),
            ("updatePerson", ResolverMethod::UpdateOne),
            ("updateManyPeople", ResolverMethod::UpdateMany),
            ("deletePerson", ResolverMethod::DeleteOne),
            ("destroyPerson", ResolverMethod::DestroyOne),
            ("restorePerson", ResolverMethod::RestoreOne),
            ("peopleGroupBy", ResolverMethod::GroupBy),
            ("mergePeople", ResolverMethod::MergeMany),
        ] {
            let resolver = schema
                .resolver(root)
                .unwrap_or_else(|| panic!("resolver {root}"));

            assert_eq!(resolver.method, method, "{root}");
            assert_eq!(resolver.object_name_singular, "person");
        }
    }

    #[test]
    fn roots_are_classified_into_the_three_upstream_execution_paths() {
        let schema = schema_with_person();

        assert_eq!(
            classify_root("__schema", &schema),
            RootClassification::Introspection
        );
        assert_eq!(
            classify_root("__type", &schema),
            RootClassification::Introspection
        );
        assert_eq!(
            classify_root("people", &schema),
            RootClassification::Workspace
        );
        assert_eq!(
            classify_root("peopleGroupBy", &schema),
            RootClassification::Workspace
        );
        assert_eq!(
            classify_root("search", &schema),
            RootClassification::Workspace
        );
        assert_eq!(
            classify_root("currentUser", &schema),
            RootClassification::Core
        );
        assert_eq!(
            classify_root("recordPermissions", &schema),
            RootClassification::Core
        );
        assert!(CORE_FIELDS.contains(&"recordPermissions"));
    }

    #[test]
    fn the_sdl_declares_files_fields_as_the_upstream_file_object_list() {
        assert_eq!(
            graphql_scalar(FieldMetadataType::Files),
            "[FileObject]",
            "upstream maps FILES to the GraphQLList of FileObject"
        );
        assert_eq!(graphql_scalar(FieldMetadataType::RawJson), "RawJson");
        assert!(schema_with_person().sdl().contains(
            "type FileObject {\n  fileId: UUID!\n  label: String!\n  extension: String\n  url: String\n}"
        ));
    }

    #[test]
    fn the_sdl_declares_the_upload_mutation_contract() {
        let sdl = schema_with_person().sdl();

        assert!(sdl.contains(
            "type FileUploadTarget {\n  fileId: UUID!\n  uploadUrl: String!\n  contentType: String!\n  expiresAt: DateTime!\n}"
        ));
        assert!(sdl.contains(
            "type FileWithSignedUrl {\n  id: UUID!\n  path: String!\n  size: Float!\n  createdAt: DateTime!\n  url: String!\n}"
        ));
        assert!(sdl.contains("type Mutation {\n  createFileUpload(filename: String!, size: Float!, fileFolder: String!, fieldMetadataId: String, fieldMetadataUniversalIdentifier: String): FileUploadTarget!\n  completeFileUpload(fileId: String!): FileWithSignedUrl!\n  abortFileUpload(fileId: String!): Boolean!\n"));
    }

    #[test]
    fn sdl_contains_the_workspace_object_and_connection_names() {
        let sdl = schema_with_person().sdl();

        assert!(sdl.contains("type Person {"));
        assert!(sdl.contains("type PersonEdge {"));
        assert!(sdl.contains("type PersonConnection {"));
        assert!(sdl.contains("input PersonGroupByInput {"));
        assert!(sdl.contains("type PersonGroupByConnection {"));
        assert!(sdl.contains("groupByDimensionValues: JSON!"));
        assert!(sdl.contains("people(first: Int"));
        assert!(sdl.contains("peopleGroupBy(groupBy: [PersonGroupByInput!]!, filter: PersonFilterInput, orderBy: [PersonOrderByWithGroupByInput!], orderByForRecords: [PersonOrderByInput!], viewId: UUID, limit: Int, offsetForRecords: Int): [PersonGroupByConnection!]!"));
        assert!(
            !sdl.contains("includeRecords"),
            "upstream publishes includeRecords only in the direct-execution argument allowlist"
        );
        assert!(sdl.contains("person(filter: JSON!"));
        assert!(sdl.contains("updateManyPeople(filter: JSON!, data: JSON!): [Person!]!"));
        assert!(sdl.contains(
            "personDuplicates(ids: [UUID], data: [PersonCreateInput]): [PersonConnection!]"
        ));
        assert!(sdl.contains(
            "mergePeople(ids: [UUID!]!, conflictPriorityIndex: Int!, dryRun: Boolean = false): Person!"
        ));
        assert!(sdl.contains("type SearchResultConnection"));
        assert!(sdl.contains("input ObjectRecordFilterInput"));
        assert!(sdl.contains("input UUIDFilter"));
        assert!(sdl.contains("input DateTimeFilter"));
        assert!(sdl.contains("input PersonFilterInput"));
        assert!(sdl.contains("input GroupByDateGranularityInput"));
        assert!(sdl.contains("input OrderByDateGranularityInput"));
        assert!(sdl.contains("input PersonOrderByWithGroupByInput"));
        assert!(sdl.contains("enum FilterIs"));
        assert!(sdl.contains("search(searchInput: String!, limit: Int!"));
        assert!(sdl.contains("filter: ObjectRecordFilterInput"));
        assert!(sdl.contains("createPerson(data: JSON"));
        assert!(schema_with_person()
            .query_root_fields()
            .contains(&String::from("peopleGroupBy")));
    }

    #[test]
    fn introspection_classifications_are_stable() {
        let schema = schema_with_person();
        let value = json!({"roots": [
            format!("{:?}", classify_root("__schema", &schema)),
            format!("{:?}", classify_root("people", &schema)),
            format!("{:?}", classify_root("currentUser", &schema)),
        ]});

        assert_eq!(
            value["roots"],
            json!(["Introspection", "Workspace", "Core"])
        );
    }

    fn field_named(
        name: &str,
        field_type: FieldMetadataType,
        is_system: bool,
    ) -> FlatFieldMetadata {
        FlatFieldMetadata {
            name: String::from(name),
            field_type,
            is_system,
            ..FlatFieldMetadata::default()
        }
    }

    #[test]
    fn aggregate_output_fields_match_the_upstream_get_available_aggregations_rule() {
        let fields = [
            field_named("id", FieldMetadataType::Uuid, true),
            field_named("name", FieldMetadataType::FullName, false),
            field_named("jobTitle", FieldMetadataType::Text, false),
            field_named("companyId", FieldMetadataType::Relation, false),
            field_named("createdAt", FieldMetadataType::DateTime, true),
            field_named("deletedAt", FieldMetadataType::DateTime, true),
            field_named("searchVector", FieldMetadataType::TsVector, true),
            field_named("position", FieldMetadataType::Position, true),
            field_named("createdBy", FieldMetadataType::Actor, true),
            field_named("amount", FieldMetadataType::Currency, false),
            field_named("archived", FieldMetadataType::Boolean, false),
            field_named("score", FieldMetadataType::Number, false),
            field_named("grade", FieldMetadataType::Rating, false),
            field_named("credits", FieldMetadataType::Numeric, false),
        ];
        let names = group_by_aggregate_output_fields(&fields)
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>();

        assert_eq!(names.first().map(String::as_str), Some("totalCount"));
        for suffix in [
            "Id",
            "Name",
            "JobTitle",
            "CreatedAt",
            "DeletedAt",
            "SearchVector",
            "Position",
            "CreatedBy",
            "Credits",
        ] {
            for operation in [
                "countUniqueValues",
                "countEmpty",
                "countNotEmpty",
                "percentageEmpty",
                "percentageNotEmpty",
            ] {
                assert!(
                    names.contains(&format!("{operation}{suffix}")),
                    "{operation}{suffix} must be declared"
                );
            }
        }
        assert!(
            !names.iter().any(|name| name.ends_with("CompanyId")),
            "relation fields get no aggregates"
        );
        assert!(names.contains(&String::from("minCreatedAt")));
        assert!(names.contains(&String::from("maxCreatedAt")));
        assert!(names.contains(&String::from("minDeletedAt")));
        assert!(names.contains(&String::from("maxDeletedAt")));
        assert!(!names.contains(&String::from("minJobTitle")));
        assert!(!names.contains(&String::from("countTrueJobTitle")));
        assert!(names.contains(&String::from("countTrueArchived")));
        assert!(names.contains(&String::from("countFalseArchived")));
        assert!(names.contains(&String::from("minScore")));
        assert!(names.contains(&String::from("sumScore")));
        assert!(names.contains(&String::from("minGrade")));
        assert!(names.contains(&String::from("avgGrade")));
        assert!(!names.contains(&String::from("sumGrade")));
        for operation in ["min", "max", "avg", "sum"] {
            assert!(
                !names.contains(&format!("{operation}Credits")),
                "NUMERIC fields only carry the count family upstream"
            );
        }
        assert!(names.contains(&String::from("minAmountAmountMicros")));
        assert!(names.contains(&String::from("maxAmountAmountMicros")));
        assert!(names.contains(&String::from("sumAmountAmountMicros")));
        assert!(names.contains(&String::from("avgAmountAmountMicros")));
    }

    fn person_connection_schema() -> WorkspaceSchema {
        let workspace_id = uuid::Uuid::new_v4();
        let object_id = uuid::Uuid::from_u128(1);
        let fields = [
            FieldMetadataType::FullName,
            FieldMetadataType::Text,
            FieldMetadataType::Relation,
            FieldMetadataType::DateTime,
        ]
        .into_iter()
        .zip(["name", "jobTitle", "companyId", "createdAt"])
        .map(|(field_type, name)| {
            let mut field = field_named(name, field_type, name == "createdAt");
            field.id = uuid::Uuid::new_v4();
            field.object_metadata_id = object_id;
            field.workspace_id = workspace_id;
            field
        })
        .collect::<Vec<_>>();
        let object = FlatObjectMetadata {
            id: object_id,
            workspace_id,
            name_singular: String::from("person"),
            name_plural: String::from("people"),
            field_ids: fields
                .iter()
                .map(|field| field.id.to_string())
                .collect::<Vec<_>>(),
            ..FlatObjectMetadata::default()
        };
        let mut maps = FlatWorkspaceMaps::default();
        for field in &fields {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        maps.object_metadata_maps.add(
            object.id.to_string(),
            object.clone(),
            object.universal_identifier.clone(),
            workspace_id.to_string(),
        );

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn the_plain_connection_sdl_declares_the_reference_aggregate_fields() {
        let sdl = person_connection_schema().sdl();
        let connection = sdl
            .split("type PersonConnection {")
            .nth(1)
            .and_then(|block| block.split("}").next())
            .expect("PersonConnection block");

        assert_eq!(
            person_connection_schema()
                .fields("person")
                .iter()
                .map(|field| field.name.as_str())
                .collect::<Vec<_>>(),
            ["name", "jobTitle", "companyId", "createdAt"],
            "the fixture carries the fields the declarations are derived from"
        );
        assert!(connection.contains("  totalCount: Int\n"));
        assert!(connection.contains("  countEmptyName: Int\n"));
        assert!(connection.contains("  countNotEmptyName: Int\n"));
        assert!(connection.contains("  countUniqueValuesName: Int\n"));
        assert!(connection.contains("  percentageEmptyName: Float\n"));
        assert!(connection.contains("  percentageNotEmptyJobTitle: Float\n"));
        assert!(connection.contains("  minCreatedAt: DateTime\n"));
        assert!(
            !connection.contains("countEmptyCompanyId"),
            "relation fields stay out of the connection's aggregate set"
        );
        assert!(connection.trim_end().ends_with("  pageInfo: PageInfo!"));
        assert!(
            connection.find("totalCount").unwrap() < connection.find("countEmptyName").unwrap()
        );
        assert!(
            connection.find("countEmptyName").unwrap() < connection.find("  edges:").unwrap(),
            "edges come after the aggregate fields like the reference introspection order"
        );
    }

    #[test]
    fn aggregate_sub_fields_match_the_upstream_concat_columns() {
        assert_eq!(
            aggregate_sub_fields(FieldMetadataType::FullName),
            Some(&["firstName", "lastName"][..])
        );
        assert_eq!(
            aggregate_sub_fields(FieldMetadataType::Currency),
            Some(&["amountMicros", "currencyCode"][..])
        );
        assert_eq!(
            aggregate_sub_fields(FieldMetadataType::Actor),
            Some(&["workspaceMemberId", "source"][..])
        );
        assert_eq!(
            aggregate_sub_fields(FieldMetadataType::Links),
            Some(&["primaryLinkUrl"][..])
        );
        assert_eq!(aggregate_sub_fields(FieldMetadataType::Text), None);
        assert_eq!(aggregate_sub_fields(FieldMetadataType::Relation), None);
    }
}
