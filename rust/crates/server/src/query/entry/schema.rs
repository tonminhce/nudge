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
    DeleteMany,
    DestroyOne,
    DestroyMany,
    RestoreOne,
    RestoreMany,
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
            Self::DeleteMany => "deleteMany",
            Self::DestroyOne => "destroyOne",
            Self::DestroyMany => "destroyMany",
            Self::RestoreOne => "restoreOne",
            Self::RestoreMany => "restoreMany",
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
                    ResolverMethod::DeleteMany,
                    format!("delete{}", pascal_case(&object.name_plural)),
                ),
                (
                    ResolverMethod::DestroyOne,
                    format!("destroy{}", pascal_case(&object.name_singular)),
                ),
                (
                    ResolverMethod::DestroyMany,
                    format!("destroy{}", pascal_case(&object.name_plural)),
                ),
                (
                    ResolverMethod::RestoreOne,
                    format!("restore{}", pascal_case(&object.name_singular)),
                ),
                (
                    ResolverMethod::RestoreMany,
                    format!("restore{}", pascal_case(&object.name_plural)),
                ),
                (
                    ResolverMethod::UpdateMany,
                    format!("update{}", pascal_case(&object.name_plural)),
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
                    format!("update{}", pascal_case(&object.name_plural)),
                    format!("updateMany{}", pascal_case(&object.name_plural)),
                    format!("delete{}", pascal_case(&object.name_singular)),
                    format!("delete{}", pascal_case(&object.name_plural)),
                    format!("destroy{}", pascal_case(&object.name_singular)),
                    format!("destroy{}", pascal_case(&object.name_plural)),
                    format!("restore{}", pascal_case(&object.name_singular)),
                    format!("restore{}", pascal_case(&object.name_plural)),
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
        let rich_text_filter_name = String::from("RichTextFilterInput");
        sdl.push_str("input StringFilter {\n  eq: String\n  gt: String\n  gte: String\n  in: [String!]\n  lt: String\n  lte: String\n  neq: String\n  startsWith: String\n  endsWith: String\n  like: String\n  ilike: String\n  regex: String\n  iregex: String\n  is: FilterIs\n}\n\n");
        sdl.push_str(&format!(
            "input {rich_text_filter_name} {{\n  blocknote: StringFilter{}\n  markdown: StringFilter\n  tiptap: StringFilter\n}}\n\n",
            deprecation_suffix(&rich_text_filter_name, "blocknote")
        ));
        sdl.push_str("input ObjectRecordFilterInput {\n  and: [ObjectRecordFilterInput]\n  not: ObjectRecordFilterInput\n  or: [ObjectRecordFilterInput]\n  id: UUIDFilter\n  createdAt: DateTimeFilter\n  updatedAt: DateTimeFilter\n  deletedAt: DateTimeFilter\n}\n\n");
        sdl.push_str(&core_filter_sdl_block());
        sdl.push_str("type PageInfo {\n  startCursor: ConnectionCursor\n  endCursor: ConnectionCursor\n  hasNextPage: Boolean!\n  hasPreviousPage: Boolean!\n}\n\n");
        sdl.push_str("enum DateGranularityEnum {\n  DAY\n  MONTH\n  QUARTER\n  YEAR\n  WEEK\n  DAY_OF_THE_WEEK\n  MONTH_OF_THE_YEAR\n  QUARTER_OF_THE_YEAR\n  NONE\n}\n\n");
        sdl.push_str("enum FirstDayOfTheWeek {\n  MONDAY\n  SUNDAY\n  SATURDAY\n}\n\n");
        sdl.push_str("enum OrderByDirection {\n  AscNullsFirst\n  AscNullsLast\n  DescNullsFirst\n  DescNullsLast\n}\n\n");
        sdl.push_str("input GroupByDateGranularityInput {\n  granularity: DateGranularityEnum\n  weekStartDay: FirstDayOfTheWeek\n  timeZone: String\n}\n\n");
        sdl.push_str("input OrderByDateGranularityInput {\n  orderBy: OrderByDirection\n  granularity: DateGranularityEnum\n}\n\n");
        sdl.push_str("scalar Date\nscalar BigFloat\nscalar TSVector\nscalar Position\n\n");
        sdl.push_str("enum RecordShareAccessLevel {\n  NONE\n  READ\n  READ_WRITE\n  FULL\n}\n\n");
        sdl.push_str("input ShareWithInput {\n  accessLevel: RecordShareAccessLevel!\n  everyone: Boolean\n  roleId: UUID\n  workspaceMemberId: UUID\n}\n\n");
        sdl.push_str("input FileItemInput {\n  fileId: UUID!\n  label: String!\n}\n\n");
        sdl.push_str("input SecondaryLinkInput {\n  label: String\n  url: String\n}\n\n");
        sdl.push_str("input AdditionalPhoneInput {\n  callingCode: String\n  countryCode: String\n  number: String\n}\n\n");
        sdl.push_str("input ActorContextInput {\n  provider: String\n}\n\n");
        let actor_source_options =
            crate::workspace_migrations::column_defs::composite_types::FIELD_ACTOR_SOURCE_OPTIONS;
        sdl.push_str("enum ActorSourceEnum {\n");
        for option in actor_source_options {
            sdl.push_str(&format!("  {option}\n"));
        }
        sdl.push_str("}\n\n");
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
            for kind in [RecordInputKind::Create, RecordInputKind::Update] {
                let input_name = format!("{type_name}{}Input", kind.suffix());
                sdl.push_str(&format!("input {input_name} {{\n"));
                for (name, rendered) in composite_input_fields(field_type, kind) {
                    sdl.push_str(&format!(
                        "  {name}: {rendered}{}\n",
                        deprecation_suffix(&input_name, &name)
                    ));
                }
                sdl.push_str("}\n\n");
            }
        }

        let relation_targets = relation_target_names(self);
        for object in &self.objects {
            let type_name = pascal_case(&object.name_singular);
            let connection_name = format!("{type_name}Connection");
            let edge_name = format!("{type_name}Edge");

            sdl.push_str(&format!("type {type_name} {{\n"));
            sdl.push_str("  id: ID!\n");

            for field in self.fields(&object.name_singular) {
                if core_relation_field_kind(field) == CoreRelationFieldKind::MorphHead {
                    continue;
                }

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

            for (name, rendered) in relation_scalar_siblings(self.fields(&object.name_singular)) {
                sdl.push_str(&format!("  {}: {rendered}\n", name));
            }

            sdl.push_str("  createdBy: JSON\n  updatedBy: JSON\n}\n\n");
            sdl.push_str(&format!(
                "type {edge_name} {{\n  node: {type_name}!\n  cursor: Cursor!\n}}\n\n"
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
            for field in self.fields(&object.name_singular) {
                if field.field_type == FieldMetadataType::Select {
                    sdl.push_str(&format!(
                        "enum {} {{\n",
                        record_enum_type_name(&object.name_singular, &field.name)
                    ));
                    for value in record_enum_options(field) {
                        sdl.push_str(&format!("  {value}\n"));
                    }
                    sdl.push_str("}\n\n");
                }
                if field.is_unique && is_composite_input_type(field.field_type) {
                    let where_input_name =
                        record_composite_where_input_name(&object.name_singular, &field.name);
                    sdl.push_str(&format!("input {where_input_name} {{\n"));
                    for (name, rendered) in composite_where_input_fields(field.field_type) {
                        sdl.push_str(&format!("  {name}: {rendered}\n"));
                    }
                    sdl.push_str("}\n\n");
                }
            }
            for kind in [RecordInputKind::Create, RecordInputKind::Update] {
                let input_name = format!("{type_name}{}Input", kind.suffix());
                sdl.push_str(&format!("input {input_name} {{\n"));
                for (name, rendered) in record_input_fields(self, &object.name_singular, kind) {
                    sdl.push_str(&format!("  {name}: {rendered}\n"));
                }
                sdl.push_str("}\n\n");
            }
            if relation_targets.contains(&type_name) {
                sdl.push_str(&format!("input {type_name}RelationInput {{\n"));
                for (name, rendered) in record_relation_input_fields(&object.name_singular) {
                    sdl.push_str(&format!("  {name}: {rendered}\n"));
                }
                sdl.push_str("}\n\n");
                sdl.push_str(&format!("input {type_name}ConnectInput {{\n"));
                for (name, rendered) in record_connect_input_fields(&object.name_singular) {
                    sdl.push_str(&format!("  {name}: {rendered}\n"));
                }
                sdl.push_str("}\n\n");
                sdl.push_str(&format!("input {type_name}WhereUniqueInput {{\n"));
                for (name, rendered) in record_where_unique_fields(self, &object.name_singular) {
                    sdl.push_str(&format!("  {name}: {rendered}\n"));
                }
                sdl.push_str("}\n\n");
            }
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

            let filter_input = format!("{type_name}FilterInput");
            let order_input = format!("{type_name}OrderByInput");
            sdl.push_str(&format!(
                "  {plural_camel}(first: Int, last: Int, offset: Int, before: String, after: String, filter: {filter_input}, orderBy: [{order_input}]): {connection_name}!\n"
            ));
            sdl.push_str(&format!(
                "  {singular_camel}(filter: {filter_input}!): {type_name}!\n"
            ));
            let group_by_input_name = format!("{type_name}GroupByInput");
            let group_by_connection_name = format!("{type_name}GroupByConnection");
            let group_order_type = format!("{type_name}OrderByWithGroupByInput");
            let record_order_type = order_input;
            sdl.push_str(&format!(
                "  {plural_camel}GroupBy(groupBy: [{group_by_input_name}!]!, filter: {type_name}FilterInput, orderBy: [{group_order_type}], orderByForRecords: [{record_order_type}], viewId: UUID, limit: Int, offsetForRecords: Int): [{group_by_connection_name}!]!\n"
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

            let filter_input = format!("{type_name}FilterInput");
            let create_input = format!("{type_name}CreateInput");
            let update_input = format!("{type_name}UpdateInput");

            sdl.push_str(&format!(
                "  create{singular}(data: {create_input}!, upsert: Boolean, shareWith: [ShareWithInput!]): {type_name}!\n"
            ));
            sdl.push_str(&format!(
                "  update{singular}(id: UUID!, data: {update_input}!): {type_name}!\n"
            ));
            for prefix in ["delete", "destroy", "restore"] {
                let name = format!("{prefix}{singular}");

                sdl.push_str(&format!("  {name}(id: UUID!): {type_name}!\n"));
                let bulk_name = format!("{prefix}{plural}");

                sdl.push_str(&format!(
                    "  {bulk_name}(filter: {filter_input}!): [{type_name}!]\n"
                ));
            }

            let name = format!("create{plural}");
            sdl.push_str(&format!(
                "  {name}(data: [{create_input}!]!, upsert: Boolean, shareWith: [ShareWithInput!]): [{type_name}!]!\n"
            ));
            sdl.push_str(&format!(
                "  update{plural}(data: {update_input}!, filter: {filter_input}!): [{type_name}!]\n"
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

pub const REFERENCE_FILTER_TYPE_BY_FIELD_TYPE: &[(&str, &str)] = &[
    ("ACTOR", "ActorFilterInput"),
    ("ADDRESS", "AddressFilterInput"),
    ("ARRAY", "ArrayFilter"),
    ("BOOLEAN", "BooleanFilter"),
    ("CURRENCY", "CurrencyFilterInput"),
    ("DATE_TIME", "DateTimeFilter"),
    ("EMAILS", "EmailsFilterInput"),
    ("FILES", "RawJsonFilter"),
    ("FULL_NAME", "FullNameFilterInput"),
    ("LINKS", "LinksFilterInput"),
    ("NUMERIC", "BigFloatFilter"),
    ("PHONES", "PhonesFilterInput"),
    ("POSITION", "FloatFilter"),
    ("RAW_JSON", "RawJsonFilter"),
    ("RICH_TEXT", "RichTextFilterInput"),
    ("TEXT", "StringFilter"),
    ("TS_VECTOR", "TSVectorFilter"),
    ("UUID", "UUIDFilter"),
];

pub fn reference_filter_type(field_type: FieldMetadataType) -> Option<&'static str> {
    REFERENCE_FILTER_TYPE_BY_FIELD_TYPE
        .iter()
        .find(|(name, _)| *name == field_type.as_str())
        .map(|(_, filter_type)| *filter_type)
}

pub fn filter_input_member_type(object_name: &str, field: &FlatFieldMetadata) -> Option<String> {
    if let Some(filter_type) = reference_filter_type(field.field_type) {
        return Some(String::from(filter_type));
    }
    match field.field_type {
        FieldMetadataType::Number => Some(String::from(
            match field
                .settings
                .as_ref()
                .and_then(|settings| settings.get("dataType"))
                .and_then(serde_json::Value::as_str)
            {
                Some("int") => "IntFilter",
                _ => "FloatFilter",
            },
        )),
        FieldMetadataType::Select => Some(format!(
            "{}Filter",
            record_enum_type_name(object_name, &field.name)
        )),
        _ => None,
    }
}

pub fn group_by_filter_input_fields(
    schema: &WorkspaceSchema,
    object_name: &str,
) -> Vec<(String, String)> {
    let type_name = pascal_case(object_name);
    let mut fields = vec![
        (String::from("and"), format!("[{type_name}FilterInput]")),
        (String::from("not"), format!("{type_name}FilterInput")),
        (String::from("or"), format!("[{type_name}FilterInput]")),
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
            _ => match filter_input_member_type(object_name, field) {
                Some(filter_type) => fields.push((field.name.clone(), filter_type)),
                None => fields.push((field.name.clone(), String::from("JSON"))),
            },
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecordInputKind {
    Create,
    Update,
}

impl RecordInputKind {
    pub fn suffix(self) -> &'static str {
        match self {
            RecordInputKind::Create => "Create",
            RecordInputKind::Update => "Update",
        }
    }
}

fn input_scalar(field_type: FieldMetadataType) -> Option<&'static str> {
    use crate::metadata::flat::FieldMetadataType::*;

    match field_type {
        Uuid => Some("UUID"),
        Text => Some("String"),
        DateTime => Some("DateTime"),
        Date => Some("Date"),
        Boolean => Some("Boolean"),
        Numeric => Some("BigFloat"),
        RawJson => Some("JSON"),
        Array | MultiSelect => Some("[String]"),
        TsVector => Some("TSVector"),
        Rating => Some("Float"),
        Files => Some("[FileItemInput]"),
        Position => Some("Position"),
        _ => None,
    }
}

fn number_input_scalar(field: &FlatFieldMetadata) -> &'static str {
    let data_type = field
        .settings
        .as_ref()
        .and_then(|settings| settings.get("dataType"))
        .and_then(serde_json::Value::as_str);

    match data_type {
        Some("int") => "Int",
        Some("bigint") => "BigInt",
        _ => "Float",
    }
}

pub fn composite_input_fields(
    field_type: FieldMetadataType,
    kind: RecordInputKind,
) -> Vec<(String, String)> {
    let measured: &[(&str, &str)] = match field_type {
        FieldMetadataType::Links => &[
            ("primaryLinkLabel", "String"),
            ("primaryLinkUrl", "String"),
            ("secondaryLinks", "[SecondaryLinkInput!]"),
        ],
        FieldMetadataType::Currency => &[("amountMicros", "BigFloat"), ("currencyCode", "String")],
        FieldMetadataType::FullName => &[("firstName", "String"), ("lastName", "String")],
        FieldMetadataType::Address => &[
            ("addressCity", "String"),
            ("addressCountry", "String"),
            ("addressLat", "BigFloat"),
            ("addressLng", "BigFloat"),
            ("addressPostcode", "String"),
            ("addressState", "String"),
            ("addressStreet1", "String"),
            ("addressStreet2", "String"),
        ],
        FieldMetadataType::Actor => &[
            ("context", "ActorContextInput"),
            ("source", "ActorSourceEnum"),
        ],
        FieldMetadataType::Emails => &[
            ("additionalEmails", "[String!]"),
            ("primaryEmail", "String"),
        ],
        FieldMetadataType::Phones => &[
            ("additionalPhones", "[AdditionalPhoneInput!]"),
            ("primaryPhoneCallingCode", "String"),
            ("primaryPhoneCountryCode", "String"),
            ("primaryPhoneNumber", "String"),
        ],
        FieldMetadataType::RichText => &[
            ("blocknote", "String"),
            ("markdown", "String"),
            ("tiptap", "String"),
        ],
        _ => &[],
    };

    let mut fields = measured
        .iter()
        .map(|(name, rendered)| {
            let required = matches!(kind, RecordInputKind::Create)
                && field_type == FieldMetadataType::Actor
                && *name == "source";
            (
                String::from(*name),
                if required {
                    format!("{rendered}!")
                } else {
                    String::from(*rendered)
                },
            )
        })
        .collect::<Vec<_>>();
    fields.sort_by(|left, right| left.0.cmp(&right.0));
    fields
}

fn is_relation_like(field: &FlatFieldMetadata) -> bool {
    match field.field_type {
        FieldMetadataType::Relation => true,
        FieldMetadataType::MorphRelation => field.relation_target_object_metadata_id.is_some(),
        _ => false,
    }
}

fn relation_input_direction(field: &FlatFieldMetadata) -> Option<&str> {
    field
        .settings
        .as_ref()
        .and_then(|settings| settings.get("relationType"))
        .and_then(serde_json::Value::as_str)
}

fn relation_target_name(schema: &WorkspaceSchema, field: &FlatFieldMetadata) -> String {
    field
        .relation_target_object_metadata_id
        .and_then(|target_id| schema.objects.iter().find(|object| object.id == target_id))
        .map(|object| pascal_case(&object.name_singular))
        .unwrap_or_else(|| String::from("JSON"))
}

pub const RELATION_SCALAR_SIBLING_TYPE: &str = "ID";
pub const RELATION_SCALAR_SIBLING_TYPE_REQUIRED: &str = "ID!";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CoreRelationFieldKind {
    NotRelation,
    RelationColumn,
    MorphChild,
    MorphHead,
}

pub fn core_relation_field_kind(field: &FlatFieldMetadata) -> CoreRelationFieldKind {
    match field.field_type {
        FieldMetadataType::Relation => CoreRelationFieldKind::RelationColumn,
        FieldMetadataType::MorphRelation => {
            if crate::query::repository::table_shape::is_morph_relation_head(field) {
                CoreRelationFieldKind::MorphHead
            } else {
                CoreRelationFieldKind::MorphChild
            }
        }
        _ => CoreRelationFieldKind::NotRelation,
    }
}

pub fn relation_scalar_sibling(field: &FlatFieldMetadata) -> Option<(String, &'static str)> {
    if !matches!(
        core_relation_field_kind(field),
        CoreRelationFieldKind::RelationColumn | CoreRelationFieldKind::MorphChild
    ) || relation_input_direction(field) != Some("MANY_TO_ONE")
    {
        return None;
    }

    Some((
        crate::metadata::names::compute_relation_join_column_name(&field.name),
        if field.is_nullable {
            RELATION_SCALAR_SIBLING_TYPE
        } else {
            RELATION_SCALAR_SIBLING_TYPE_REQUIRED
        },
    ))
}

pub fn relation_scalar_siblings(fields: &[FlatFieldMetadata]) -> Vec<(String, &'static str)> {
    let declared = fields
        .iter()
        .map(|field| field.name.as_str())
        .collect::<std::collections::HashSet<_>>();

    fields
        .iter()
        .filter_map(relation_scalar_sibling)
        .filter(|(name, _)| !declared.contains(name.as_str()))
        .collect()
}

pub fn record_enum_type_name(object_name: &str, field_name: &str) -> String {
    format!(
        "{}{}Enum",
        pascal_case(object_name),
        capitalize_first(field_name)
    )
}

pub fn record_composite_where_input_name(object_name: &str, field_name: &str) -> String {
    format!(
        "{}{}WhereInput",
        pascal_case(object_name),
        capitalize_first(field_name)
    )
}

pub struct CoreTypeShape {
    pub name: &'static str,
    pub kind: &'static str,
    pub members: &'static [(&'static str, &'static str)],
}

pub const CORE_FILTER_SHAPES: &[CoreTypeShape] = &[
    CoreTypeShape {
        name: "ActorFilterInput",
        kind: "INPUT_OBJECT",
        members: &[
            ("source", "ActorSourceEnumFilter"),
            ("workspaceMemberId", "UUIDFilter"),
            ("name", "StringFilter"),
            ("context", "RawJsonFilter"),
        ],
    },
    CoreTypeShape {
        name: "ActorSourceEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "ActorSourceEnum"),
            ("neq", "ActorSourceEnum"),
            ("in", "[ActorSourceEnum]"),
            ("containsAny", "[ActorSourceEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "ActorSourceEnum"),
            ("gte", "ActorSourceEnum"),
            ("lt", "ActorSourceEnum"),
            ("lte", "ActorSourceEnum"),
        ],
    },
    CoreTypeShape {
        name: "AddressFilterInput",
        kind: "INPUT_OBJECT",
        members: &[
            ("addressStreet1", "StringFilter"),
            ("addressStreet2", "StringFilter"),
            ("addressCity", "StringFilter"),
            ("addressPostcode", "StringFilter"),
            ("addressState", "StringFilter"),
            ("addressCountry", "StringFilter"),
            ("addressLat", "BigFloatFilter"),
            ("addressLng", "BigFloatFilter"),
        ],
    },
    CoreTypeShape {
        name: "AgentChatThreadConversationTypeEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "AgentChatThreadConversationTypeEnum"),
            ("neq", "AgentChatThreadConversationTypeEnum"),
            ("in", "[AgentChatThreadConversationTypeEnum]"),
            ("containsAny", "[AgentChatThreadConversationTypeEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "AgentChatThreadConversationTypeEnum"),
            ("gte", "AgentChatThreadConversationTypeEnum"),
            ("lt", "AgentChatThreadConversationTypeEnum"),
            ("lte", "AgentChatThreadConversationTypeEnum"),
        ],
    },
    CoreTypeShape {
        name: "ArrayFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("containsIlike", "String"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
        ],
    },
    CoreTypeShape {
        name: "AttachmentFileCategoryEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "AttachmentFileCategoryEnum"),
            ("neq", "AttachmentFileCategoryEnum"),
            ("in", "[AttachmentFileCategoryEnum]"),
            ("containsAny", "[AttachmentFileCategoryEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "AttachmentFileCategoryEnum"),
            ("gte", "AttachmentFileCategoryEnum"),
            ("lt", "AttachmentFileCategoryEnum"),
            ("lte", "AttachmentFileCategoryEnum"),
        ],
    },
    CoreTypeShape {
        name: "BigFloatFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "BigFloat"),
            ("gt", "BigFloat"),
            ("gte", "BigFloat"),
            ("in", "[BigFloat!]"),
            ("lt", "BigFloat"),
            ("lte", "BigFloat"),
            ("neq", "BigFloat"),
            ("is", "FilterIs"),
            ("gtField", "String"),
            ("gteField", "String"),
            ("ltField", "String"),
            ("lteField", "String"),
        ],
    },
    CoreTypeShape {
        name: "BlocklistScopeEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "BlocklistScopeEnum"),
            ("neq", "BlocklistScopeEnum"),
            ("in", "[BlocklistScopeEnum]"),
            ("containsAny", "[BlocklistScopeEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "BlocklistScopeEnum"),
            ("gte", "BlocklistScopeEnum"),
            ("lt", "BlocklistScopeEnum"),
            ("lte", "BlocklistScopeEnum"),
        ],
    },
    CoreTypeShape {
        name: "BooleanFilter",
        kind: "INPUT_OBJECT",
        members: &[("eq", "Boolean"), ("is", "FilterIs")],
    },
    CoreTypeShape {
        name: "CalendarEventParticipantResponseStatusEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "CalendarEventParticipantResponseStatusEnum"),
            ("neq", "CalendarEventParticipantResponseStatusEnum"),
            ("in", "[CalendarEventParticipantResponseStatusEnum]"),
            (
                "containsAny",
                "[CalendarEventParticipantResponseStatusEnum]",
            ),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "CalendarEventParticipantResponseStatusEnum"),
            ("gte", "CalendarEventParticipantResponseStatusEnum"),
            ("lt", "CalendarEventParticipantResponseStatusEnum"),
            ("lte", "CalendarEventParticipantResponseStatusEnum"),
        ],
    },
    CoreTypeShape {
        name: "CallRecordingRecordingRequestStatusEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "CallRecordingRecordingRequestStatusEnum"),
            ("neq", "CallRecordingRecordingRequestStatusEnum"),
            ("in", "[CallRecordingRecordingRequestStatusEnum]"),
            ("containsAny", "[CallRecordingRecordingRequestStatusEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "CallRecordingRecordingRequestStatusEnum"),
            ("gte", "CallRecordingRecordingRequestStatusEnum"),
            ("lt", "CallRecordingRecordingRequestStatusEnum"),
            ("lte", "CallRecordingRecordingRequestStatusEnum"),
        ],
    },
    CoreTypeShape {
        name: "CallRecordingStatusEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "CallRecordingStatusEnum"),
            ("neq", "CallRecordingStatusEnum"),
            ("in", "[CallRecordingStatusEnum]"),
            ("containsAny", "[CallRecordingStatusEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "CallRecordingStatusEnum"),
            ("gte", "CallRecordingStatusEnum"),
            ("lt", "CallRecordingStatusEnum"),
            ("lte", "CallRecordingStatusEnum"),
        ],
    },
    CoreTypeShape {
        name: "ConnectionCursor",
        kind: "SCALAR",
        members: &[],
    },
    CoreTypeShape {
        name: "CurrencyFilterInput",
        kind: "INPUT_OBJECT",
        members: &[
            ("amountMicros", "BigFloatFilter"),
            ("currencyCode", "StringFilter"),
        ],
    },
    CoreTypeShape {
        name: "Cursor",
        kind: "SCALAR",
        members: &[],
    },
    CoreTypeShape {
        name: "EmailsFilterInput",
        kind: "INPUT_OBJECT",
        members: &[
            ("primaryEmail", "StringFilter"),
            ("additionalEmails", "RawJsonFilter"),
        ],
    },
    CoreTypeShape {
        name: "FloatFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "Float"),
            ("gt", "Float"),
            ("gte", "Float"),
            ("in", "[Float!]"),
            ("lt", "Float"),
            ("lte", "Float"),
            ("neq", "Float"),
            ("is", "FilterIs"),
            ("gtField", "String"),
            ("gteField", "String"),
            ("ltField", "String"),
            ("lteField", "String"),
        ],
    },
    CoreTypeShape {
        name: "FullNameFilterInput",
        kind: "INPUT_OBJECT",
        members: &[("firstName", "StringFilter"), ("lastName", "StringFilter")],
    },
    CoreTypeShape {
        name: "IntFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "Int"),
            ("gt", "Int"),
            ("gte", "Int"),
            ("in", "[Int!]"),
            ("lt", "Int"),
            ("lte", "Int"),
            ("neq", "Int"),
            ("is", "FilterIs"),
            ("gtField", "String"),
            ("gteField", "String"),
            ("ltField", "String"),
            ("lteField", "String"),
        ],
    },
    CoreTypeShape {
        name: "LinksFilterInput",
        kind: "INPUT_OBJECT",
        members: &[
            ("primaryLinkLabel", "StringFilter"),
            ("primaryLinkUrl", "StringFilter"),
            ("secondaryLinks", "RawJsonFilter"),
        ],
    },
    CoreTypeShape {
        name: "MessageCampaignStatusEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "MessageCampaignStatusEnum"),
            ("neq", "MessageCampaignStatusEnum"),
            ("in", "[MessageCampaignStatusEnum]"),
            ("containsAny", "[MessageCampaignStatusEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "MessageCampaignStatusEnum"),
            ("gte", "MessageCampaignStatusEnum"),
            ("lt", "MessageCampaignStatusEnum"),
            ("lte", "MessageCampaignStatusEnum"),
        ],
    },
    CoreTypeShape {
        name: "MessageChannelMessageAssociationDirectionEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "MessageChannelMessageAssociationDirectionEnum"),
            ("neq", "MessageChannelMessageAssociationDirectionEnum"),
            ("in", "[MessageChannelMessageAssociationDirectionEnum]"),
            (
                "containsAny",
                "[MessageChannelMessageAssociationDirectionEnum]",
            ),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "MessageChannelMessageAssociationDirectionEnum"),
            ("gte", "MessageChannelMessageAssociationDirectionEnum"),
            ("lt", "MessageChannelMessageAssociationDirectionEnum"),
            ("lte", "MessageChannelMessageAssociationDirectionEnum"),
        ],
    },
    CoreTypeShape {
        name: "MessageParticipantRoleEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "MessageParticipantRoleEnum"),
            ("neq", "MessageParticipantRoleEnum"),
            ("in", "[MessageParticipantRoleEnum]"),
            ("containsAny", "[MessageParticipantRoleEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "MessageParticipantRoleEnum"),
            ("gte", "MessageParticipantRoleEnum"),
            ("lt", "MessageParticipantRoleEnum"),
            ("lte", "MessageParticipantRoleEnum"),
        ],
    },
    CoreTypeShape {
        name: "OpportunityStageEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "OpportunityStageEnum"),
            ("neq", "OpportunityStageEnum"),
            ("in", "[OpportunityStageEnum]"),
            ("containsAny", "[OpportunityStageEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "OpportunityStageEnum"),
            ("gte", "OpportunityStageEnum"),
            ("lt", "OpportunityStageEnum"),
            ("lte", "OpportunityStageEnum"),
        ],
    },
    CoreTypeShape {
        name: "PhonesFilterInput",
        kind: "INPUT_OBJECT",
        members: &[
            ("primaryPhoneNumber", "StringFilter"),
            ("primaryPhoneCountryCode", "StringFilter"),
            ("primaryPhoneCallingCode", "StringFilter"),
            ("additionalPhones", "RawJsonFilter"),
        ],
    },
    CoreTypeShape {
        name: "RawJsonFilter",
        kind: "INPUT_OBJECT",
        members: &[("is", "FilterIs"), ("like", "String"), ("ilike", "String")],
    },
    CoreTypeShape {
        name: "TSVectorFilter",
        kind: "INPUT_OBJECT",
        members: &[("search", "String")],
    },
    CoreTypeShape {
        name: "TaskStatusEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "TaskStatusEnum"),
            ("neq", "TaskStatusEnum"),
            ("in", "[TaskStatusEnum]"),
            ("containsAny", "[TaskStatusEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "TaskStatusEnum"),
            ("gte", "TaskStatusEnum"),
            ("lt", "TaskStatusEnum"),
            ("lte", "TaskStatusEnum"),
        ],
    },
    CoreTypeShape {
        name: "WorkflowRunStatusEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "WorkflowRunStatusEnum"),
            ("neq", "WorkflowRunStatusEnum"),
            ("in", "[WorkflowRunStatusEnum]"),
            ("containsAny", "[WorkflowRunStatusEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "WorkflowRunStatusEnum"),
            ("gte", "WorkflowRunStatusEnum"),
            ("lt", "WorkflowRunStatusEnum"),
            ("lte", "WorkflowRunStatusEnum"),
        ],
    },
    CoreTypeShape {
        name: "WorkspaceMemberDateFormatEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "WorkspaceMemberDateFormatEnum"),
            ("neq", "WorkspaceMemberDateFormatEnum"),
            ("in", "[WorkspaceMemberDateFormatEnum]"),
            ("containsAny", "[WorkspaceMemberDateFormatEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "WorkspaceMemberDateFormatEnum"),
            ("gte", "WorkspaceMemberDateFormatEnum"),
            ("lt", "WorkspaceMemberDateFormatEnum"),
            ("lte", "WorkspaceMemberDateFormatEnum"),
        ],
    },
    CoreTypeShape {
        name: "WorkspaceMemberNumberFormatEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "WorkspaceMemberNumberFormatEnum"),
            ("neq", "WorkspaceMemberNumberFormatEnum"),
            ("in", "[WorkspaceMemberNumberFormatEnum]"),
            ("containsAny", "[WorkspaceMemberNumberFormatEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "WorkspaceMemberNumberFormatEnum"),
            ("gte", "WorkspaceMemberNumberFormatEnum"),
            ("lt", "WorkspaceMemberNumberFormatEnum"),
            ("lte", "WorkspaceMemberNumberFormatEnum"),
        ],
    },
    CoreTypeShape {
        name: "WorkspaceMemberTimeFormatEnumFilter",
        kind: "INPUT_OBJECT",
        members: &[
            ("eq", "WorkspaceMemberTimeFormatEnum"),
            ("neq", "WorkspaceMemberTimeFormatEnum"),
            ("in", "[WorkspaceMemberTimeFormatEnum]"),
            ("containsAny", "[WorkspaceMemberTimeFormatEnum]"),
            ("is", "FilterIs"),
            ("isEmptyArray", "Boolean"),
            ("gt", "WorkspaceMemberTimeFormatEnum"),
            ("gte", "WorkspaceMemberTimeFormatEnum"),
            ("lt", "WorkspaceMemberTimeFormatEnum"),
            ("lte", "WorkspaceMemberTimeFormatEnum"),
        ],
    },
];

pub fn core_filter_sdl_block() -> String {
    let mut sdl = String::new();
    for shape in CORE_FILTER_SHAPES {
        if shape.kind == "SCALAR" {
            sdl.push_str(&format!("scalar {}\n\n", shape.name));
            continue;
        }
        sdl.push_str(&format!("input {} {{\n", shape.name));
        for (name, rendered) in shape.members {
            sdl.push_str(&format!("  {}: {}\n", name, rendered));
        }
        sdl.push_str("}\n\n");
    }
    sdl
}

pub fn is_composite_input_type(field_type: FieldMetadataType) -> bool {
    crate::workspace_migrations::column_defs::composite_types::is_composite_field_metadata_type(
        crate::workspace_migrations::runner::ddl_field_type(field_type),
    )
}

pub fn record_input_fields(
    schema: &WorkspaceSchema,
    object_name: &str,
    kind: RecordInputKind,
) -> Vec<(String, String)> {
    let names = schema
        .fields(object_name)
        .iter()
        .map(|field| field.name.clone())
        .collect::<std::collections::HashSet<_>>();
    let mut fields: Vec<(String, String)> = Vec::new();

    for field in schema.fields(object_name) {
        if field.name == "id" {
            fields.push((String::from("id"), String::from("ID")));
            continue;
        }

        match field.field_type {
            _ if is_relation_like(field) => {
                if relation_input_direction(field) == Some("ONE_TO_MANY") {
                    continue;
                }
                let target = relation_target_name(schema, field);
                fields.push((field.name.clone(), format!("{target}RelationInput")));
                let foreign_key = format!("{}Id", field.name);
                if !names.contains(&foreign_key) {
                    fields.push((foreign_key, String::from("ID")));
                }
            }
            FieldMetadataType::MorphRelation => continue,
            FieldMetadataType::Select => {
                let base = record_enum_type_name(object_name, &field.name);
                fields.push((field.name.clone(), qualify(&base, field, kind)));
            }
            FieldMetadataType::Number => {
                let base = number_input_scalar(field);
                fields.push((field.name.clone(), qualify(base, field, kind)));
            }
            field_type if is_composite_input_type(field_type) => {
                let composite = composite_type_name(field_type);
                let base = format!("{}{}Input", composite, kind.suffix());
                fields.push((field.name.clone(), qualify(&base, field, kind)));
            }
            field_type => {
                let base = input_scalar(field_type).unwrap_or("String");
                fields.push((field.name.clone(), qualify(base, field, kind)));
            }
        }
    }

    fields.sort_by(|left, right| left.0.cmp(&right.0));
    fields.dedup_by(|left, right| left.0 == right.0);
    fields
}

fn qualify(base: &str, field: &FlatFieldMetadata, kind: RecordInputKind) -> String {
    let required = matches!(kind, RecordInputKind::Create)
        && !field.is_nullable
        && field.default_value.is_none();
    if required {
        format!("{base}!")
    } else {
        String::from(base)
    }
}

pub fn composite_where_input_fields(field_type: FieldMetadataType) -> Vec<(String, String)> {
    crate::workspace_migrations::column_defs::composite_types::composite_properties(
        crate::workspace_migrations::runner::ddl_field_type(field_type),
    )
    .iter()
    .filter(|property| property.is_included_in_unique_constraint)
    .map(|property| {
        let property_type = FieldMetadataType::parse(property.field_type.as_str())
            .unwrap_or(FieldMetadataType::Text);
        let base = input_scalar(property_type).unwrap_or("String");
        (String::from(property.name), String::from(base))
    })
    .collect()
}

pub fn record_where_unique_fields(
    schema: &WorkspaceSchema,
    object_name: &str,
) -> Vec<(String, String)> {
    let mut fields: Vec<(String, String)> = vec![(String::from("id"), String::from("ID"))];

    for field in schema.fields(object_name) {
        if !field.is_unique {
            continue;
        }
        if is_relation_like(field) {
            fields.push((field.name.clone(), String::from("ID")));
            continue;
        }
        if field.field_type == FieldMetadataType::MorphRelation {
            continue;
        }
        if is_composite_input_type(field.field_type) {
            fields.push((
                field.name.clone(),
                record_composite_where_input_name(object_name, &field.name),
            ));
            continue;
        }
        let base = input_scalar(field.field_type).unwrap_or("String");
        fields.push((field.name.clone(), String::from(base)));
    }

    fields.sort_by(|left, right| left.0.cmp(&right.0));
    fields.dedup_by(|left, right| left.0 == right.0);
    fields
}

pub fn relation_target_names(schema: &WorkspaceSchema) -> Vec<String> {
    let mut targets = schema
        .objects
        .iter()
        .flat_map(|object| schema.fields(&object.name_singular))
        .filter(|field| is_relation_like(field))
        .map(|field| relation_target_name(schema, field))
        .filter(|target| target != "JSON")
        .collect::<Vec<_>>();
    targets.sort();
    targets.dedup();
    targets
}

pub fn record_relation_input_fields(object_name: &str) -> Vec<(String, String)> {
    let type_name = pascal_case(object_name);

    vec![
        (String::from("connect"), format!("{type_name}ConnectInput")),
        (String::from("create"), format!("{type_name}CreateInput")),
        (String::from("disconnect"), String::from("Boolean")),
    ]
}

pub fn record_connect_input_fields(object_name: &str) -> Vec<(String, String)> {
    vec![(
        String::from("where"),
        format!("{}WhereUniqueInput", pascal_case(object_name)),
    )]
}

pub const RICH_TEXT_BLOCKNOTE_DEPRECATION_REASON: &str = "Use markdown or tiptap instead. This value is cleared whenever the field is written in another format.";

pub fn input_field_deprecation(type_name: &str, field_name: &str) -> Option<&'static str> {
    if field_name == "blocknote" && type_name.starts_with("RichText") {
        Some(RICH_TEXT_BLOCKNOTE_DEPRECATION_REASON)
    } else {
        None
    }
}

fn deprecation_suffix(type_name: &str, field_name: &str) -> String {
    match input_field_deprecation(type_name, field_name) {
        Some(reason) => format!(" @deprecated(reason: \"{reason}\")"),
        None => String::new(),
    }
}

pub fn record_enum_options(field: &FlatFieldMetadata) -> Vec<String> {
    let mut options = field
        .options
        .as_ref()
        .and_then(serde_json::Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| {
                    let value = entry.get("value").and_then(serde_json::Value::as_str)?;
                    let position = entry
                        .get("position")
                        .and_then(serde_json::Value::as_i64)
                        .unwrap_or(i64::MAX);
                    Some((position, String::from(value)))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    options.sort_by_key(|(position, value)| (*position, value.clone()));
    options.into_iter().map(|(_, value)| value).collect()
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
        if matches!(
            core_relation_field_kind(field),
            CoreRelationFieldKind::RelationColumn | CoreRelationFieldKind::MorphHead
        ) {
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
            ("updatePeople", ResolverMethod::UpdateMany),
            ("deletePerson", ResolverMethod::DeleteOne),
            ("deletePeople", ResolverMethod::DeleteMany),
            ("destroyPerson", ResolverMethod::DestroyOne),
            ("destroyPeople", ResolverMethod::DestroyMany),
            ("restorePerson", ResolverMethod::RestoreOne),
            ("restorePeople", ResolverMethod::RestoreMany),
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
        assert!(sdl.contains("peopleGroupBy(groupBy: [PersonGroupByInput!]!, filter: PersonFilterInput, orderBy: [PersonOrderByWithGroupByInput], orderByForRecords: [PersonOrderByInput], viewId: UUID, limit: Int, offsetForRecords: Int): [PersonGroupByConnection!]!"));
        assert!(sdl.contains("people(first: Int, last: Int, offset: Int, before: String, after: String, filter: PersonFilterInput, orderBy: [PersonOrderByInput]): PersonConnection!"));
        assert!(
            !sdl.contains("includeRecords"),
            "upstream publishes includeRecords only in the direct-execution argument allowlist"
        );
        assert!(sdl.contains("person(filter: PersonFilterInput!)"));
        assert!(sdl.contains("updateManyPeople(filter: JSON!, data: JSON!): [Person!]!"));
        assert!(sdl.contains(
            "updatePeople(data: PersonUpdateInput!, filter: PersonFilterInput!): [Person!]"
        ));
        assert!(sdl.contains("deletePeople(filter: PersonFilterInput!): [Person!]"));
        assert!(sdl.contains("destroyPeople(filter: PersonFilterInput!): [Person!]"));
        assert!(sdl.contains("restorePeople(filter: PersonFilterInput!): [Person!]"));
        assert!(sdl.contains("deletePerson(id: UUID!): Person!"));
        assert!(sdl.contains("destroyPerson(id: UUID!): Person!"));
        assert!(sdl.contains("restorePerson(id: UUID!): Person!"));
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
        assert!(sdl.contains("createPerson(data: PersonCreateInput!, upsert: Boolean, shareWith: [ShareWithInput!]): Person!"));
        assert!(sdl.contains("createPeople(data: [PersonCreateInput!]!, upsert: Boolean, shareWith: [ShareWithInput!]): [Person!]!"));
        assert!(sdl.contains("updatePerson(id: UUID!, data: PersonUpdateInput!): Person!"));
        assert!(schema_with_person()
            .query_root_fields()
            .contains(&String::from("peopleGroupBy")));
        let mutations = schema_with_person().mutation_root_fields();
        for root in [
            "deletePeople",
            "destroyPeople",
            "restorePeople",
            "updatePeople",
        ] {
            assert!(mutations.iter().any(|field| field == root), "{root}");
        }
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

    fn filter_member_field(
        name: &str,
        field_type: FieldMetadataType,
        settings: Option<serde_json::Value>,
    ) -> FlatFieldMetadata {
        FlatFieldMetadata {
            name: String::from(name),
            field_type,
            settings,
            ..FlatFieldMetadata::default()
        }
    }

    fn filter_member_type_schema() -> WorkspaceSchema {
        let workspace_id = uuid::Uuid::from_u128(71);
        let task_id = uuid::Uuid::from_u128(72);
        let company_id = uuid::Uuid::from_u128(73);
        let mut fields = vec![
            filter_member_field("id", FieldMetadataType::Uuid, None),
            filter_member_field("title", FieldMetadataType::Text, None),
            filter_member_field("dueAt", FieldMetadataType::DateTime, None),
            filter_member_field("completedAt", FieldMetadataType::Date, None),
            filter_member_field("archived", FieldMetadataType::Boolean, None),
            filter_member_field(
                "orderIndex",
                FieldMetadataType::Number,
                Some(json!({"dataType": "int"})),
            ),
            filter_member_field("hours", FieldMetadataType::Number, None),
            filter_member_field("weight", FieldMetadataType::Numeric, None),
            filter_member_field("rank", FieldMetadataType::Rating, None),
            filter_member_field("tags", FieldMetadataType::Array, None),
            filter_member_field("categories", FieldMetadataType::MultiSelect, None),
            filter_member_field("payload", FieldMetadataType::RawJson, None),
            filter_member_field("attachment", FieldMetadataType::Files, None),
            filter_member_field("position", FieldMetadataType::Position, None),
            filter_member_field("searchVector", FieldMetadataType::TsVector, None),
            filter_member_field("name", FieldMetadataType::FullName, None),
            filter_member_field("emails", FieldMetadataType::Emails, None),
            filter_member_field("phones", FieldMetadataType::Phones, None),
            filter_member_field("links", FieldMetadataType::Links, None),
            filter_member_field("address", FieldMetadataType::Address, None),
            filter_member_field("amount", FieldMetadataType::Currency, None),
            filter_member_field("bodyV2", FieldMetadataType::RichText, None),
            filter_member_field("createdBy", FieldMetadataType::Actor, None),
            filter_member_field("status", FieldMetadataType::Select, None),
            filter_member_field(
                "company",
                FieldMetadataType::Relation,
                Some(json!({"relationType": "MANY_TO_ONE"})),
            ),
        ];
        for field in &mut fields {
            field.id = uuid::Uuid::new_v4();
            field.workspace_id = workspace_id;
            field.object_metadata_id = task_id;
            if field.field_type == FieldMetadataType::Relation {
                field.relation_target_object_metadata_id = Some(company_id);
            }
        }
        let mut company_field = filter_member_field("id", FieldMetadataType::Uuid, None);
        company_field.id = uuid::Uuid::new_v4();
        company_field.workspace_id = workspace_id;
        company_field.object_metadata_id = company_id;
        let objects = [
            FlatObjectMetadata {
                id: task_id,
                workspace_id,
                universal_identifier: String::from("task-object"),
                name_singular: String::from("task"),
                name_plural: String::from("tasks"),
                field_ids: fields
                    .iter()
                    .map(|field| field.id.to_string())
                    .collect::<Vec<_>>(),
                ..FlatObjectMetadata::default()
            },
            FlatObjectMetadata {
                id: company_id,
                workspace_id,
                universal_identifier: String::from("company-object"),
                name_singular: String::from("company"),
                name_plural: String::from("companies"),
                field_ids: vec![company_field.id.to_string()],
                ..FlatObjectMetadata::default()
            },
        ];
        let mut maps = FlatWorkspaceMaps::default();
        maps.field_metadata_maps.add(
            company_field.id.to_string(),
            company_field.clone(),
            company_field.id.to_string(),
            workspace_id.to_string(),
        );
        for field in &fields {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        for object in &objects {
            maps.object_metadata_maps.add(
                object.id.to_string(),
                object.clone(),
                object.universal_identifier.clone(),
                workspace_id.to_string(),
            );
        }

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn the_filter_member_table_matches_the_measured_reference_mapping() {
        for (field_type, expected) in [
            (FieldMetadataType::Actor, "ActorFilterInput"),
            (FieldMetadataType::Address, "AddressFilterInput"),
            (FieldMetadataType::Array, "ArrayFilter"),
            (FieldMetadataType::Boolean, "BooleanFilter"),
            (FieldMetadataType::Currency, "CurrencyFilterInput"),
            (FieldMetadataType::DateTime, "DateTimeFilter"),
            (FieldMetadataType::Emails, "EmailsFilterInput"),
            (FieldMetadataType::Files, "RawJsonFilter"),
            (FieldMetadataType::FullName, "FullNameFilterInput"),
            (FieldMetadataType::Links, "LinksFilterInput"),
            (FieldMetadataType::Numeric, "BigFloatFilter"),
            (FieldMetadataType::Phones, "PhonesFilterInput"),
            (FieldMetadataType::Position, "FloatFilter"),
            (FieldMetadataType::RawJson, "RawJsonFilter"),
            (FieldMetadataType::RichText, "RichTextFilterInput"),
            (FieldMetadataType::Text, "StringFilter"),
            (FieldMetadataType::TsVector, "TSVectorFilter"),
            (FieldMetadataType::Uuid, "UUIDFilter"),
        ] {
            assert_eq!(
                reference_filter_type(field_type),
                Some(expected),
                "the live reference types every {} field as {expected}, so the filter member table must carry that pair",
                field_type.as_str()
            );
        }

        assert_eq!(
            REFERENCE_FILTER_TYPE_BY_FIELD_TYPE.len(),
            18,
            "the two-sided member census measured 18 field metadata types with one filter type each"
        );

        for (field_type, reason) in [
            (
                FieldMetadataType::Number,
                "NUMBER splits on settings.dataType, so it cannot be a flat table entry",
            ),
            (
                FieldMetadataType::Select,
                "SELECT names the per-object enum filter, so it cannot be a flat table entry",
            ),
            (
                FieldMetadataType::Relation,
                "RELATION resolves through the target object, not the table",
            ),
            (
                FieldMetadataType::MorphRelation,
                "MORPH_RELATION resolves through the target object, not the table",
            ),
            (
                FieldMetadataType::Date,
                "the reference declares no DateFilter type, so a DATE member has no measured filter type",
            ),
            (
                FieldMetadataType::MultiSelect,
                "the reference declares no MultiSelectFilter type, so a MULTI_SELECT member has no measured filter type",
            ),
            (
                FieldMetadataType::Rating,
                "the reference declares no RatingFilter type, so a RATING member has no measured filter type",
            ),
        ] {
            assert!(
                reference_filter_type(field_type).is_none(),
                "{reason}",
            );
        }
    }

    #[test]
    fn filter_input_members_take_the_measured_reference_filter_type_per_field() {
        let schema = filter_member_type_schema();
        let members = group_by_filter_input_fields(&schema, "task")
            .into_iter()
            .collect::<HashMap<String, String>>();

        for (name, expected) in [
            ("id", "UUIDFilter"),
            ("title", "StringFilter"),
            ("dueAt", "DateTimeFilter"),
            ("archived", "BooleanFilter"),
            ("orderIndex", "IntFilter"),
            ("hours", "FloatFilter"),
            ("weight", "BigFloatFilter"),
            ("tags", "ArrayFilter"),
            ("payload", "RawJsonFilter"),
            ("attachment", "RawJsonFilter"),
            ("position", "FloatFilter"),
            ("searchVector", "TSVectorFilter"),
            ("name", "FullNameFilterInput"),
            ("emails", "EmailsFilterInput"),
            ("phones", "PhonesFilterInput"),
            ("links", "LinksFilterInput"),
            ("address", "AddressFilterInput"),
            ("amount", "CurrencyFilterInput"),
            ("bodyV2", "RichTextFilterInput"),
            ("createdBy", "ActorFilterInput"),
            ("status", "TaskStatusEnumFilter"),
            ("companyId", "UUIDFilter"),
            ("company", "CompanyFilterInput"),
        ] {
            assert_eq!(
                members.get(name).map(String::as_str),
                Some(expected),
                "TaskFilterInput.{name} publishes {:?} where the live reference measures {expected}",
                members.get(name)
            );
        }

        for name in ["completedAt", "categories", "rank"] {
            assert_eq!(
                members.get(name).map(String::as_str),
                Some("JSON"),
                "TaskFilterInput.{name} keeps the JSON fallback only while the reference ships no filter type for it"
            );
        }

        for (name, expected) in [
            ("and", "[TaskFilterInput]"),
            ("not", "TaskFilterInput"),
            ("or", "[TaskFilterInput]"),
        ] {
            assert_eq!(
                members.get(name).map(String::as_str),
                Some(expected),
                "the live reference declares TaskFilterInput.{name} as {expected}, with a nullable list element"
            );
        }

        assert_eq!(
            members
                .values()
                .filter(|value| value.contains("[TaskFilterInput!]"))
                .count(),
            0,
            "no FilterInput member may type the self-reference with a non-null list element"
        );

        assert_eq!(
            members
                .values()
                .filter(|value| value.as_str() == "JSON")
                .count(),
            3,
            "the unmeasurable DATE, MULTI_SELECT and RATING members are the only JSON-typed ones"
        );
    }

    #[test]
    fn the_sdl_surface_types_filter_input_members_as_the_reference_does() {
        let sdl = filter_member_type_schema().sdl();
        let block = sdl
            .split("input TaskFilterInput {")
            .nth(1)
            .and_then(|rest| rest.split("}").next())
            .expect("TaskFilterInput block in the SDL surface");

        for line in [
            "  and: [TaskFilterInput]",
            "  not: TaskFilterInput",
            "  or: [TaskFilterInput]",
            "  id: UUIDFilter",
            "  title: StringFilter",
            "  dueAt: DateTimeFilter",
            "  archived: BooleanFilter",
            "  orderIndex: IntFilter",
            "  hours: FloatFilter",
            "  weight: BigFloatFilter",
            "  tags: ArrayFilter",
            "  payload: RawJsonFilter",
            "  attachment: RawJsonFilter",
            "  position: FloatFilter",
            "  searchVector: TSVectorFilter",
            "  name: FullNameFilterInput",
            "  emails: EmailsFilterInput",
            "  phones: PhonesFilterInput",
            "  links: LinksFilterInput",
            "  address: AddressFilterInput",
            "  amount: CurrencyFilterInput",
            "  bodyV2: RichTextFilterInput",
            "  createdBy: ActorFilterInput",
            "  status: TaskStatusEnumFilter",
            "  companyId: UUIDFilter",
            "  company: CompanyFilterInput",
        ] {
            assert!(
                block.contains(line),
                "the SDL surface is missing the reference member line {line}: {block}"
            );
        }

        assert_eq!(
            block
                .lines()
                .filter(|line| line.ends_with(": JSON"))
                .count(),
            3,
            "only the three unmeasurable members may keep the JSON fallback in the SDL surface"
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

    type FieldSpec = (
        &'static str,
        FieldMetadataType,
        Option<serde_json::Value>,
        bool,
        bool,
        Option<uuid::Uuid>,
        Option<serde_json::Value>,
    );

    fn input_contract_schema() -> WorkspaceSchema {
        let workspace_id = uuid::Uuid::from_u128(7);
        let person_id = uuid::Uuid::from_u128(1);
        let company_id = uuid::Uuid::from_u128(2);
        let task_id = uuid::Uuid::from_u128(3);
        let note_target_id = uuid::Uuid::from_u128(4);
        let many_to_one = || json!({"relationType": "MANY_TO_ONE"});
        let status_options = json!([
            {"value": "DONE", "position": 2},
            {"value": "TODO", "position": 0},
            {"value": "IN_PROGRESS", "position": 1},
        ]);

        let plan: Vec<(uuid::Uuid, &str, &str, Vec<FieldSpec>)> = vec![
            (
                person_id,
                "person",
                "people",
                vec![
                    (
                        "id",
                        FieldMetadataType::Uuid,
                        None,
                        false,
                        true,
                        None,
                        Some(json!("uuid")),
                    ),
                    (
                        "avatarUrl",
                        FieldMetadataType::Text,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "avatarFile",
                        FieldMetadataType::Files,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "jobTitle",
                        FieldMetadataType::Text,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "name",
                        FieldMetadataType::FullName,
                        None,
                        false,
                        false,
                        None,
                        None,
                    ),
                    (
                        "emails",
                        FieldMetadataType::Emails,
                        None,
                        true,
                        true,
                        None,
                        None,
                    ),
                    (
                        "phones",
                        FieldMetadataType::Phones,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "linkedinLink",
                        FieldMetadataType::Links,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "position",
                        FieldMetadataType::Position,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "searchVector",
                        FieldMetadataType::TsVector,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "createdAt",
                        FieldMetadataType::DateTime,
                        None,
                        false,
                        false,
                        None,
                        Some(json!("now")),
                    ),
                    (
                        "updatedAt",
                        FieldMetadataType::DateTime,
                        None,
                        false,
                        false,
                        None,
                        Some(json!("now")),
                    ),
                    (
                        "deletedAt",
                        FieldMetadataType::DateTime,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "createdBy",
                        FieldMetadataType::Actor,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "updatedBy",
                        FieldMetadataType::Actor,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "company",
                        FieldMetadataType::Relation,
                        Some(many_to_one()),
                        true,
                        false,
                        Some(company_id),
                        None,
                    ),
                ],
            ),
            (
                company_id,
                "company",
                "companies",
                vec![
                    (
                        "id",
                        FieldMetadataType::Uuid,
                        None,
                        false,
                        true,
                        None,
                        Some(json!("uuid")),
                    ),
                    (
                        "name",
                        FieldMetadataType::Text,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "domainName",
                        FieldMetadataType::Links,
                        None,
                        true,
                        true,
                        None,
                        None,
                    ),
                    (
                        "address",
                        FieldMetadataType::Address,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "annualRevenue",
                        FieldMetadataType::Currency,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "headcount",
                        FieldMetadataType::Number,
                        Some(json!({"dataType": "int"})),
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "size",
                        FieldMetadataType::Number,
                        Some(json!({"dataType": "float"})),
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "followerCount",
                        FieldMetadataType::Number,
                        Some(json!({"dataType": "bigint"})),
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "yearFounded",
                        FieldMetadataType::Number,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "position",
                        FieldMetadataType::Position,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "searchVector",
                        FieldMetadataType::TsVector,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "createdAt",
                        FieldMetadataType::DateTime,
                        None,
                        false,
                        false,
                        None,
                        Some(json!("now")),
                    ),
                    (
                        "updatedAt",
                        FieldMetadataType::DateTime,
                        None,
                        false,
                        false,
                        None,
                        Some(json!("now")),
                    ),
                    (
                        "deletedAt",
                        FieldMetadataType::DateTime,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "createdBy",
                        FieldMetadataType::Actor,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "updatedBy",
                        FieldMetadataType::Actor,
                        None,
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "people",
                        FieldMetadataType::Relation,
                        Some(json!({"relationType": "ONE_TO_MANY"})),
                        true,
                        false,
                        Some(person_id),
                        None,
                    ),
                ],
            ),
            (
                task_id,
                "task",
                "tasks",
                vec![
                    (
                        "id",
                        FieldMetadataType::Uuid,
                        None,
                        false,
                        true,
                        None,
                        Some(json!("uuid")),
                    ),
                    (
                        "title",
                        FieldMetadataType::Text,
                        None,
                        false,
                        false,
                        None,
                        None,
                    ),
                    (
                        "status",
                        FieldMetadataType::Select,
                        None,
                        false,
                        false,
                        None,
                        Some(json!("\"TODO\"")),
                    ),
                    (
                        "sourceRecordId",
                        FieldMetadataType::Uuid,
                        None,
                        false,
                        false,
                        None,
                        None,
                    ),
                ],
            ),
            (
                note_target_id,
                "noteTarget",
                "noteTargets",
                vec![
                    (
                        "id",
                        FieldMetadataType::Uuid,
                        None,
                        false,
                        true,
                        None,
                        Some(json!("uuid")),
                    ),
                    (
                        "target",
                        FieldMetadataType::MorphRelation,
                        Some(many_to_one()),
                        true,
                        false,
                        None,
                        None,
                    ),
                    (
                        "targetPerson",
                        FieldMetadataType::MorphRelation,
                        Some(many_to_one()),
                        true,
                        true,
                        Some(person_id),
                        None,
                    ),
                    (
                        "targetCompany",
                        FieldMetadataType::MorphRelation,
                        Some(many_to_one()),
                        true,
                        true,
                        Some(company_id),
                        None,
                    ),
                    (
                        "targetTask",
                        FieldMetadataType::MorphRelation,
                        Some(many_to_one()),
                        true,
                        false,
                        Some(task_id),
                        None,
                    ),
                ],
            ),
        ];

        let mut maps = FlatWorkspaceMaps::default();
        for (object_id, name_singular, name_plural, specs) in &plan {
            let mut field_ids = Vec::new();
            for (name, field_type, settings, is_nullable, is_unique, target, default_value) in specs
            {
                let mut field = field_named(name, *field_type, false);
                field.id = uuid::Uuid::new_v4();
                field.object_metadata_id = *object_id;
                field.workspace_id = workspace_id;
                field.is_nullable = *is_nullable;
                field.is_unique = *is_unique;
                field.settings = settings.clone();
                field.default_value = default_value.clone();
                field.relation_target_object_metadata_id = *target;
                if *name == "status" {
                    field.options = Some(status_options.clone());
                }
                maps.field_metadata_maps.add(
                    field.id.to_string(),
                    field.clone(),
                    field.id.to_string(),
                    workspace_id.to_string(),
                );
                field_ids.push(field.id.to_string());
            }
            let object = FlatObjectMetadata {
                id: *object_id,
                workspace_id,
                universal_identifier: format!("acs-{name_singular}"),
                name_singular: String::from(*name_singular),
                name_plural: String::from(*name_plural),
                field_ids,
                ..FlatObjectMetadata::default()
            };
            maps.object_metadata_maps.add(
                object.id.to_string(),
                object.clone(),
                object.universal_identifier.clone(),
                workspace_id.to_string(),
            );
        }

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn record_create_inputs_match_the_measured_reference_field_types() {
        let schema = input_contract_schema();

        assert_eq!(
            record_input_fields(&schema, "person", RecordInputKind::Create),
            vec![
                (String::from("avatarFile"), String::from("[FileItemInput]")),
                (String::from("avatarUrl"), String::from("String")),
                (
                    String::from("company"),
                    String::from("CompanyRelationInput")
                ),
                (String::from("companyId"), String::from("ID")),
                (String::from("createdAt"), String::from("DateTime")),
                (String::from("createdBy"), String::from("ActorCreateInput")),
                (String::from("deletedAt"), String::from("DateTime")),
                (String::from("emails"), String::from("EmailsCreateInput")),
                (String::from("id"), String::from("ID")),
                (String::from("jobTitle"), String::from("String")),
                (
                    String::from("linkedinLink"),
                    String::from("LinksCreateInput")
                ),
                (String::from("name"), String::from("FullNameCreateInput!")),
                (String::from("phones"), String::from("PhonesCreateInput")),
                (String::from("position"), String::from("Position")),
                (String::from("searchVector"), String::from("TSVector")),
                (String::from("updatedAt"), String::from("DateTime")),
                (String::from("updatedBy"), String::from("ActorCreateInput")),
            ]
        );

        assert_eq!(
            record_input_fields(&schema, "company", RecordInputKind::Create),
            vec![
                (String::from("address"), String::from("AddressCreateInput")),
                (
                    String::from("annualRevenue"),
                    String::from("CurrencyCreateInput")
                ),
                (String::from("createdAt"), String::from("DateTime")),
                (String::from("createdBy"), String::from("ActorCreateInput")),
                (String::from("deletedAt"), String::from("DateTime")),
                (String::from("domainName"), String::from("LinksCreateInput")),
                (String::from("followerCount"), String::from("BigInt")),
                (String::from("headcount"), String::from("Int")),
                (String::from("id"), String::from("ID")),
                (String::from("name"), String::from("String")),
                (String::from("position"), String::from("Position")),
                (String::from("searchVector"), String::from("TSVector")),
                (String::from("size"), String::from("Float")),
                (String::from("updatedAt"), String::from("DateTime")),
                (String::from("updatedBy"), String::from("ActorCreateInput")),
                (String::from("yearFounded"), String::from("Float")),
            ]
        );

        assert_eq!(
            record_input_fields(&schema, "task", RecordInputKind::Create),
            vec![
                (String::from("id"), String::from("ID")),
                (String::from("sourceRecordId"), String::from("UUID!")),
                (String::from("status"), String::from("TaskStatusEnum")),
                (String::from("title"), String::from("String!")),
            ]
        );
        assert_eq!(
            record_input_fields(&schema, "task", RecordInputKind::Update),
            vec![
                (String::from("id"), String::from("ID")),
                (String::from("sourceRecordId"), String::from("UUID")),
                (String::from("status"), String::from("TaskStatusEnum")),
                (String::from("title"), String::from("String")),
            ]
        );
        assert_eq!(
            record_enum_options(
                schema
                    .fields("task")
                    .iter()
                    .find(|field| field.name == "status")
                    .expect("status field"),
            ),
            vec![
                String::from("TODO"),
                String::from("IN_PROGRESS"),
                String::from("DONE"),
            ]
        );
    }

    #[test]
    fn record_update_inputs_drop_the_create_nullability_and_retarget_composites() {
        let schema = input_contract_schema();
        let create = record_input_fields(&schema, "person", RecordInputKind::Create);
        let update = record_input_fields(&schema, "person", RecordInputKind::Update);

        assert_eq!(
            update
                .iter()
                .map(|(name, _)| name.clone())
                .collect::<Vec<_>>(),
            create
                .iter()
                .map(|(name, _)| name.clone())
                .collect::<Vec<_>>()
        );
        assert!(
            update.iter().all(|(_, rendered)| !rendered.ends_with('!')),
            "{update:?}"
        );
        assert!(update.contains(&(String::from("name"), String::from("FullNameUpdateInput"))));
        assert!(update.contains(&(String::from("createdBy"), String::from("ActorUpdateInput"))));
    }

    #[test]
    fn composite_and_relation_input_families_match_the_measured_reference_shapes() {
        let schema = input_contract_schema();

        assert_eq!(
            composite_input_fields(FieldMetadataType::Actor, RecordInputKind::Create),
            vec![
                (String::from("context"), String::from("ActorContextInput")),
                (String::from("source"), String::from("ActorSourceEnum!")),
            ]
        );
        assert_eq!(
            composite_input_fields(FieldMetadataType::Actor, RecordInputKind::Update),
            vec![
                (String::from("context"), String::from("ActorContextInput")),
                (String::from("source"), String::from("ActorSourceEnum")),
            ]
        );
        assert_eq!(
            composite_input_fields(FieldMetadataType::Emails, RecordInputKind::Create),
            vec![
                (String::from("additionalEmails"), String::from("[String!]")),
                (String::from("primaryEmail"), String::from("String")),
            ]
        );
        assert_eq!(
            composite_input_fields(FieldMetadataType::Links, RecordInputKind::Create),
            vec![
                (String::from("primaryLinkLabel"), String::from("String")),
                (String::from("primaryLinkUrl"), String::from("String")),
                (
                    String::from("secondaryLinks"),
                    String::from("[SecondaryLinkInput!]")
                ),
            ]
        );
        assert_eq!(
            composite_input_fields(FieldMetadataType::Currency, RecordInputKind::Create),
            vec![
                (String::from("amountMicros"), String::from("BigFloat")),
                (String::from("currencyCode"), String::from("String")),
            ]
        );
        assert_eq!(
            composite_input_fields(FieldMetadataType::Phones, RecordInputKind::Create),
            vec![
                (
                    String::from("additionalPhones"),
                    String::from("[AdditionalPhoneInput!]")
                ),
                (
                    String::from("primaryPhoneCallingCode"),
                    String::from("String")
                ),
                (
                    String::from("primaryPhoneCountryCode"),
                    String::from("String")
                ),
                (String::from("primaryPhoneNumber"), String::from("String")),
            ]
        );
        assert_eq!(
            composite_input_fields(FieldMetadataType::RichText, RecordInputKind::Create),
            vec![
                (String::from("blocknote"), String::from("String")),
                (String::from("markdown"), String::from("String")),
                (String::from("tiptap"), String::from("String")),
            ]
        );
        assert_eq!(
            composite_where_input_fields(FieldMetadataType::Emails),
            vec![(String::from("primaryEmail"), String::from("String"))]
        );
        assert_eq!(
            record_where_unique_fields(&schema, "person"),
            vec![
                (
                    String::from("emails"),
                    String::from("PersonEmailsWhereInput")
                ),
                (String::from("id"), String::from("ID")),
            ]
        );
        assert_eq!(
            record_where_unique_fields(&schema, "company"),
            vec![
                (
                    String::from("domainName"),
                    String::from("CompanyDomainNameWhereInput")
                ),
                (String::from("id"), String::from("ID")),
            ]
        );
        assert_eq!(
            record_relation_input_fields("person"),
            vec![
                (String::from("connect"), String::from("PersonConnectInput")),
                (String::from("create"), String::from("PersonCreateInput")),
                (String::from("disconnect"), String::from("Boolean")),
            ]
        );
        assert_eq!(
            record_connect_input_fields("person"),
            vec![(
                String::from("where"),
                String::from("PersonWhereUniqueInput")
            )]
        );
        assert_eq!(
            record_input_fields(&schema, "noteTarget", RecordInputKind::Create),
            vec![
                (String::from("id"), String::from("ID")),
                (
                    String::from("targetCompany"),
                    String::from("CompanyRelationInput")
                ),
                (String::from("targetCompanyId"), String::from("ID")),
                (
                    String::from("targetPerson"),
                    String::from("PersonRelationInput")
                ),
                (String::from("targetPersonId"), String::from("ID")),
                (
                    String::from("targetTask"),
                    String::from("TaskRelationInput")
                ),
                (String::from("targetTaskId"), String::from("ID")),
            ]
        );
        assert_eq!(
            record_where_unique_fields(&schema, "noteTarget"),
            vec![
                (String::from("id"), String::from("ID")),
                (String::from("targetCompany"), String::from("ID")),
                (String::from("targetPerson"), String::from("ID")),
            ]
        );
        assert_eq!(
            relation_target_names(&schema),
            vec![
                String::from("Company"),
                String::from("Person"),
                String::from("Task")
            ]
        );
    }

    #[test]
    fn sdl_declares_the_measured_input_families() {
        let sdl = input_contract_schema().sdl();

        for declaration in [
            "input ShareWithInput {\n  accessLevel: RecordShareAccessLevel!\n  everyone: Boolean\n  roleId: UUID\n  workspaceMemberId: UUID\n}",
            "enum RecordShareAccessLevel {\n  NONE\n  READ\n  READ_WRITE\n  FULL\n}",
            "input FileItemInput {\n  fileId: UUID!\n  label: String!\n}",
            "input SecondaryLinkInput {\n  label: String\n  url: String\n}",
            "input AdditionalPhoneInput {\n  callingCode: String\n  countryCode: String\n  number: String\n}",
            "input ActorContextInput {\n  provider: String\n}",
            "scalar BigFloat",
            "scalar TSVector",
            "scalar Position",
            "input ActorCreateInput {\n  context: ActorContextInput\n  source: ActorSourceEnum!\n}",
            "input ActorUpdateInput {\n  context: ActorContextInput\n  source: ActorSourceEnum\n}",
            "input PersonCreateInput {\n  avatarFile: [FileItemInput]",
            "  company: CompanyRelationInput\n  companyId: ID\n",
            "  name: FullNameCreateInput!\n",
            "input PersonUpdateInput {\n  avatarFile: [FileItemInput]",
            "  name: FullNameUpdateInput\n",
            "input PersonRelationInput {\n  connect: PersonConnectInput\n  create: PersonCreateInput\n  disconnect: Boolean\n}",
            "input PersonConnectInput {\n  where: PersonWhereUniqueInput\n}",
            "input PersonWhereUniqueInput {\n  emails: PersonEmailsWhereInput\n  id: ID\n}",
            "input PersonEmailsWhereInput {\n  primaryEmail: String\n}",
            "enum TaskStatusEnum {\n  TODO\n  IN_PROGRESS\n  DONE\n}",
            "enum ActorSourceEnum {\n  EMAIL\n  CALENDAR\n  WORKFLOW\n  AGENT\n  API\n  IMPORT\n  MANUAL\n  SYSTEM\n  WEBHOOK\n  APPLICATION\n}",
        ] {
            assert!(sdl.contains(declaration), "missing SDL: {declaration}");
        }
        assert!(sdl.contains("input CompanyCreateInput"));
        assert!(
            sdl.contains("input TaskCreateInput {\n  id: ID\n  sourceRecordId: UUID!\n  status: TaskStatusEnum\n  title: String!\n}"),
            "{sdl}"
        );
        assert!(
            sdl.contains("input TaskUpdateInput {\n  id: ID\n  sourceRecordId: UUID\n  status: TaskStatusEnum\n  title: String\n}"),
            "{sdl}"
        );
        assert!(sdl.contains("input TaskRelationInput"));
        assert!(sdl.contains("input TaskWhereUniqueInput"));
        assert!(
            sdl.contains("input NoteTargetCreateInput {\n  id: ID\n  targetCompany: CompanyRelationInput\n  targetCompanyId: ID\n  targetPerson: PersonRelationInput\n  targetPersonId: ID\n  targetTask: TaskRelationInput\n  targetTaskId: ID\n}"),
            "{sdl}"
        );
    }

    fn object_sdl_block(sdl: &str, header: &str) -> String {
        sdl.split(header)
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default()
            .to_string()
    }

    fn sibling_fixture_schema(extra_relation: Option<&str>) -> WorkspaceSchema {
        let workspace_id = uuid::Uuid::new_v4();
        let person_id = uuid::Uuid::from_u128(21);
        let company_id = uuid::Uuid::from_u128(22);
        let many_to_one = || json!({"relationType": "MANY_TO_ONE"});
        let mut specs = vec![
            ("id", FieldMetadataType::Uuid, None, false, Some(company_id)),
            ("name", FieldMetadataType::FullName, None, true, None),
            ("jobTitle", FieldMetadataType::Text, None, true, None),
            (
                "company",
                FieldMetadataType::Relation,
                Some(many_to_one()),
                true,
                Some(company_id),
            ),
            (
                "people",
                FieldMetadataType::Relation,
                Some(json!({"relationType": "ONE_TO_MANY"})),
                true,
                Some(person_id),
            ),
            (
                "note",
                FieldMetadataType::Relation,
                Some(many_to_one()),
                true,
                Some(company_id),
            ),
            ("noteId", FieldMetadataType::Uuid, None, true, None),
        ];
        if let Some(name) = extra_relation {
            specs.push((
                name,
                FieldMetadataType::Relation,
                Some(many_to_one()),
                true,
                Some(company_id),
            ));
        }

        let mut fields = Vec::new();
        for (name, field_type, settings, is_nullable, target) in specs {
            let mut field = field_named(name, field_type, name == "id");
            field.id = uuid::Uuid::new_v4();
            field.object_metadata_id = person_id;
            field.workspace_id = workspace_id;
            field.is_nullable = is_nullable;
            field.settings = settings;
            field.relation_target_object_metadata_id = target;
            fields.push(field);
        }

        let mut company_fields = Vec::new();
        let mut company_name = field_named("name", FieldMetadataType::Text, false);
        company_name.id = uuid::Uuid::new_v4();
        company_name.object_metadata_id = company_id;
        company_name.workspace_id = workspace_id;
        company_fields.push(company_name);
        let mut company_owner = field_named("accountOwner", FieldMetadataType::Relation, false);
        company_owner.id = uuid::Uuid::new_v4();
        company_owner.object_metadata_id = company_id;
        company_owner.workspace_id = workspace_id;
        company_owner.settings = Some(many_to_one());
        company_owner.relation_target_object_metadata_id = Some(person_id);
        company_fields.push(company_owner);

        let objects = [
            (
                person_id,
                "person",
                "people",
                fields
                    .iter()
                    .map(|field| field.id.to_string())
                    .collect::<Vec<_>>(),
            ),
            (
                company_id,
                "company",
                "companies",
                company_fields
                    .iter()
                    .map(|field| field.id.to_string())
                    .collect::<Vec<_>>(),
            ),
        ];

        let mut maps = FlatWorkspaceMaps::default();
        for field in fields.iter().chain(company_fields.iter()) {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        for (object_id, name_singular, name_plural, field_ids) in objects {
            let object = FlatObjectMetadata {
                id: object_id,
                workspace_id,
                universal_identifier: format!("acs-{name_singular}"),
                name_singular: String::from(name_singular),
                name_plural: String::from(name_plural),
                field_ids,
                ..FlatObjectMetadata::default()
            };
            maps.object_metadata_maps.add(
                object.id.to_string(),
                object.clone(),
                object.universal_identifier.clone(),
                workspace_id.to_string(),
            );
        }

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn relation_scalar_siblings_apply_the_measured_many_to_one_rule() {
        let head_id = uuid::Uuid::new_v4();
        let many_to_one = || json!({"relationType": "MANY_TO_ONE"});
        let mut optional = field_named("company", FieldMetadataType::Relation, false);
        optional.settings = Some(many_to_one());
        let mut required = field_named("thread", FieldMetadataType::Relation, false);
        required.settings = Some(many_to_one());
        required.is_nullable = false;
        let one_to_many = {
            let mut field = field_named("people", FieldMetadataType::Relation, false);
            field.settings = Some(json!({"relationType": "ONE_TO_MANY"}));
            field
        };
        let morph_head = {
            let mut field = field_named("target", FieldMetadataType::MorphRelation, false);
            field.settings = Some(many_to_one());
            field.universal_identifier = head_id.to_string();
            field.morph_id = Some(head_id);
            field
        };
        let morph_child = {
            let mut field = field_named("targetPerson", FieldMetadataType::MorphRelation, false);
            field.settings = Some(many_to_one());
            field.morph_id = Some(head_id);
            field
        };
        let already_declared = {
            let mut field = field_named("note", FieldMetadataType::Relation, false);
            field.settings = Some(many_to_one());
            field
        };
        let sibling = field_named("noteId", FieldMetadataType::Uuid, false);
        let scalar = field_named("jobTitle", FieldMetadataType::Text, false);
        let fields = [
            optional,
            required,
            one_to_many,
            morph_head,
            morph_child,
            already_declared,
            sibling,
            scalar,
        ];

        assert_eq!(
            relation_scalar_siblings(&fields),
            vec![
                (String::from("companyId"), RELATION_SCALAR_SIBLING_TYPE),
                (
                    String::from("threadId"),
                    RELATION_SCALAR_SIBLING_TYPE_REQUIRED
                ),
                (String::from("targetPersonId"), RELATION_SCALAR_SIBLING_TYPE),
            ]
        );
    }

    #[test]
    fn the_core_object_sdl_gains_a_sibling_for_every_new_many_to_one_relation() {
        let plain = object_sdl_block(&sibling_fixture_schema(None).sdl(), "type Person {\n");

        assert!(
            plain.contains("  companyId: ID\n"),
            "the relation sibling is missing: {plain}"
        );
        assert!(
            !plain.contains("peopleId"),
            "a ONE_TO_MANY relation has no sibling upstream: {plain}"
        );
        assert!(
            !plain.contains("nameId"),
            "a composite field has no sibling upstream: {plain}"
        );
        assert_eq!(
            plain.matches("  noteId: ").count(),
            1,
            "an explicitly declared sibling is not doubled: {plain}"
        );
        assert_eq!(
            plain.matches("  company: ").count(),
            1,
            "the relation object field is declared once: {plain}"
        );

        let grown = object_sdl_block(
            &sibling_fixture_schema(Some("accountOwner")).sdl(),
            "type Person {\n",
        );

        assert!(
            grown.contains("  companyId: ID\n"),
            "the first sibling disappeared: {grown}"
        );
        assert!(
            grown.contains("  accountOwnerId: ID\n"),
            "a newly added relation gained no sibling: {grown}"
        );
        assert!(
            object_sdl_block(&sibling_fixture_schema(None).sdl(), "type Company {\n")
                .contains("  accountOwnerId: ID\n"),
            "the target object keeps its own relation sibling"
        );
    }

    fn morph_target_fixture_schema() -> WorkspaceSchema {
        let workspace_id = uuid::Uuid::new_v4();
        let note_target_id = uuid::Uuid::new_v4();
        let company_id = uuid::Uuid::new_v4();
        let morph_id = uuid::Uuid::new_v4();
        let many_to_one = || json!({"relationType": "MANY_TO_ONE"});
        let mut fields = Vec::new();

        for (name, field_type, target) in [
            ("company", FieldMetadataType::Relation, Some(company_id)),
            ("target", FieldMetadataType::MorphRelation, None),
            (
                "targetCompany",
                FieldMetadataType::MorphRelation,
                Some(company_id),
            ),
            ("position", FieldMetadataType::Position, None),
        ] {
            let mut field = field_named(name, field_type, false);
            field.id = uuid::Uuid::new_v4();
            field.object_metadata_id = note_target_id;
            field.workspace_id = workspace_id;
            field.settings = Some(many_to_one());
            field.relation_target_object_metadata_id = target;
            if name == "target" {
                field.universal_identifier = morph_id.to_string();
                field.morph_id = Some(morph_id);
            } else if name == "targetCompany" {
                field.morph_id = Some(morph_id);
            }
            fields.push(field);
        }

        let mut company_name = field_named("name", FieldMetadataType::Text, false);
        company_name.id = uuid::Uuid::new_v4();
        company_name.object_metadata_id = company_id;
        company_name.workspace_id = workspace_id;
        let company_fields = [company_name];

        let objects = [
            (
                note_target_id,
                "noteTarget",
                "noteTargets",
                fields
                    .iter()
                    .map(|field| field.id.to_string())
                    .collect::<Vec<_>>(),
            ),
            (
                company_id,
                "company",
                "companies",
                company_fields
                    .iter()
                    .map(|field| field.id.to_string())
                    .collect::<Vec<_>>(),
            ),
        ];

        let mut maps = FlatWorkspaceMaps::default();
        for field in fields.iter().chain(company_fields.iter()) {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        for (object_id, name_singular, name_plural, field_ids) in objects {
            let object = FlatObjectMetadata {
                id: object_id,
                workspace_id,
                universal_identifier: format!("acs-{name_singular}"),
                name_singular: String::from(name_singular),
                name_plural: String::from(name_plural),
                field_ids,
                ..FlatObjectMetadata::default()
            };
            maps.object_metadata_maps.add(
                object.id.to_string(),
                object.clone(),
                object.universal_identifier.clone(),
                workspace_id.to_string(),
            );
        }

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn the_relation_classifier_splits_heads_from_children_and_plain_relations() {
        let schema = morph_target_fixture_schema();
        let fields = schema.fields("noteTarget");
        let field = |name: &str| {
            fields
                .iter()
                .find(|candidate| candidate.name == name)
                .unwrap_or_else(|| panic!("{name} is missing from the fixture"))
        };

        assert_eq!(
            core_relation_field_kind(field("company")),
            CoreRelationFieldKind::RelationColumn
        );
        assert_eq!(
            core_relation_field_kind(field("target")),
            CoreRelationFieldKind::MorphHead
        );
        assert_eq!(
            core_relation_field_kind(field("targetCompany")),
            CoreRelationFieldKind::MorphChild
        );
        assert_eq!(
            core_relation_field_kind(field("position")),
            CoreRelationFieldKind::NotRelation
        );
        assert_eq!(
            relation_scalar_sibling(field("target")),
            None,
            "the morph head owns no column"
        );
        assert_eq!(
            relation_scalar_sibling(field("targetCompany"))
                .map(|(name, _)| name)
                .as_deref(),
            Some("targetCompanyId")
        );

        let names = group_by_aggregate_output_fields(fields)
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>();

        assert!(
            !names.iter().any(|name| name.ends_with("Target")),
            "the morph head gets no aggregate family: {names:?}"
        );
        for operation in [
            "countUniqueValues",
            "countEmpty",
            "countNotEmpty",
            "percentageEmpty",
            "percentageNotEmpty",
        ] {
            assert!(
                names.contains(&format!("{operation}TargetCompany")),
                "a morph child keeps {operation}"
            );
            assert!(
                !names.contains(&format!("{operation}Company")),
                "a plain relation keeps no {operation}"
            );
        }
        assert!(names.contains(&String::from("countEmptyPosition")));
    }

    #[test]
    fn the_morph_head_stays_out_of_the_core_sdl_declarations() {
        let sdl = morph_target_fixture_schema().sdl();
        let object = object_sdl_block(&sdl, "type NoteTarget {\n");
        let blocks = [
            object_sdl_block(&sdl, "type NoteTargetConnection {\n"),
            object_sdl_block(&sdl, "type NoteTargetGroupByConnection {\n"),
            object_sdl_block(&sdl, "input NoteTargetOrderByWithGroupByAggregateInput {\n"),
        ];

        assert!(
            !object.contains("  target: "),
            "the polymorphic head is not a core DTO field: {object}"
        );
        assert!(
            object.contains("  targetCompany: "),
            "the morph child stayed declared out: {object}"
        );
        assert!(
            object.contains("  targetCompanyId: ID\n"),
            "the morph child keeps its scalar sibling: {object}"
        );
        assert!(
            object.contains("  companyId: ID\n"),
            "the plain relation keeps its scalar sibling: {object}"
        );
        assert!(
            !object.contains("targetId"),
            "the morph head gains no scalar sibling: {object}"
        );
        for block in &blocks {
            for operation in [
                "countUniqueValues",
                "countEmpty",
                "countNotEmpty",
                "percentageEmpty",
                "percentageNotEmpty",
            ] {
                assert!(
                    !block.contains(&format!("  {operation}Target: ")),
                    "{operation}Target is declared by the port only: {block}"
                );
            }
        }
        assert!(
            blocks[0].contains("  countEmptyTargetCompany: Int\n"),
            "the connection lost the morph child aggregates: {}",
            blocks[0]
        );
    }

    fn custom_target_morph_fixture_schema() -> WorkspaceSchema {
        let workspace_id = uuid::Uuid::new_v4();
        let note_target_id = uuid::Uuid::new_v4();
        let probe_id = uuid::Uuid::new_v4();
        let morph_id = uuid::Uuid::new_v4();
        let many_to_one = || json!({"relationType": "MANY_TO_ONE"});
        let mut fields = Vec::new();

        for (name, field_type, target) in [
            ("target", FieldMetadataType::MorphRelation, None),
            (
                "targetProbe",
                FieldMetadataType::MorphRelation,
                Some(probe_id),
            ),
            ("probePlain", FieldMetadataType::Relation, Some(probe_id)),
        ] {
            let mut field = field_named(name, field_type, false);
            field.id = uuid::Uuid::new_v4();
            field.object_metadata_id = note_target_id;
            field.workspace_id = workspace_id;
            field.settings = Some(many_to_one());
            field.relation_target_object_metadata_id = target;
            if name == "target" {
                field.universal_identifier = morph_id.to_string();
                field.morph_id = Some(morph_id);
            } else if name == "targetProbe" {
                field.morph_id = Some(morph_id);
            }
            fields.push(field);
        }

        let mut probe_name = field_named("name", FieldMetadataType::Text, false);
        probe_name.id = uuid::Uuid::new_v4();
        probe_name.object_metadata_id = probe_id;
        probe_name.workspace_id = workspace_id;
        let probe_fields = [probe_name];

        let objects = [
            (
                note_target_id,
                "noteTarget",
                "noteTargets",
                fields
                    .iter()
                    .map(|field| field.id.to_string())
                    .collect::<Vec<_>>(),
            ),
            (
                probe_id,
                "probe",
                "probes",
                probe_fields
                    .iter()
                    .map(|field| field.id.to_string())
                    .collect::<Vec<_>>(),
            ),
        ];

        let mut maps = FlatWorkspaceMaps::default();
        for field in fields.iter().chain(probe_fields.iter()) {
            maps.field_metadata_maps.add(
                field.id.to_string(),
                field.clone(),
                field.id.to_string(),
                workspace_id.to_string(),
            );
        }
        for (object_id, name_singular, name_plural, field_ids) in objects {
            let object = FlatObjectMetadata {
                id: object_id,
                workspace_id,
                universal_identifier: format!("acs-{name_singular}"),
                name_singular: String::from(name_singular),
                name_plural: String::from(name_plural),
                field_ids,
                ..FlatObjectMetadata::default()
            };
            maps.object_metadata_maps.add(
                object.id.to_string(),
                object.clone(),
                object.universal_identifier.clone(),
                workspace_id.to_string(),
            );
        }

        WorkspaceSchema::build(&maps)
    }

    #[test]
    fn a_morph_child_over_a_custom_object_carries_the_target_probe_aggregate_family() {
        let schema = custom_target_morph_fixture_schema();
        let fields = schema.fields("noteTarget");
        let field = |name: &str| {
            fields
                .iter()
                .find(|candidate| candidate.name == name)
                .unwrap_or_else(|| panic!("{name} is missing from the fixture"))
        };

        assert_eq!(
            core_relation_field_kind(field("targetProbe")),
            CoreRelationFieldKind::MorphChild,
            "a relation to a custom object sharing the target head is a morph child"
        );
        assert_eq!(
            core_relation_field_kind(field("probePlain")),
            CoreRelationFieldKind::RelationColumn,
            "a plain relation to the custom object stays a column"
        );

        let names = group_by_aggregate_output_fields(fields)
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
        for operation in [
            "countUniqueValues",
            "countEmpty",
            "countNotEmpty",
            "percentageEmpty",
            "percentageNotEmpty",
        ] {
            assert!(
                names.contains(&format!("{operation}TargetProbe")),
                "the inverse morph child over the custom object keeps {operation}: {names:?}"
            );
            assert!(
                !names.contains(&format!("{operation}ProbePlain")),
                "a plain relation to the custom object keeps no {operation}: {names:?}"
            );
        }

        let sdl = schema.sdl();
        for header in [
            "type NoteTargetConnection {\n",
            "type NoteTargetGroupByConnection {\n",
        ] {
            let block = object_sdl_block(&sdl, header);
            assert!(
                block.contains("  countEmptyTargetProbe: Int\n"),
                "{header} lost countEmptyTargetProbe: {block}"
            );
            assert!(
                block.contains("  percentageNotEmptyTargetProbe: Float\n"),
                "{header} lost percentageNotEmptyTargetProbe: {block}"
            );
            assert!(
                !block.contains("countEmptyProbePlain"),
                "{header} gained aggregates for a plain relation: {block}"
            );
        }
    }
}
