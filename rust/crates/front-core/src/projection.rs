use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectMetadata {
    #[serde(default)]
    pub id: String,
    pub name_singular: String,
    pub name_plural: String,
    #[serde(default)]
    pub label_singular: String,
    #[serde(default)]
    pub label_plural: String,
    #[serde(default)]
    pub label_identifier_field_metadata_id: Option<String>,
    #[serde(default)]
    pub duplicate_criteria: Option<Value>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_system: bool,
    #[serde(default)]
    pub is_remote: bool,
    #[serde(default)]
    pub is_searchable: bool,
    #[serde(default, alias = "isUIEditable")]
    pub is_ui_editable: bool,
    #[serde(default, alias = "isUICreatable")]
    pub is_ui_creatable: bool,
    #[serde(default, alias = "fields")]
    pub fields_list: Vec<FieldMetadata>,
}

impl ObjectMetadata {
    pub fn label_identifier_field(&self) -> Option<&FieldMetadata> {
        if let Some(field_id) = self.label_identifier_field_metadata_id.as_deref() {
            if !field_id.is_empty() {
                return self.fields_list.iter().find(|field| field.id == field_id);
            }
        }
        self.fields_list.iter().find(|field| field.name == "name")
    }

    pub fn from_metadata_response(data: &Value) -> Vec<Self> {
        data.get("objects")
            .or_else(|| data.get("data").and_then(|data| data.get("objects")))
            .and_then(|objects| objects.get("edges"))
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
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldMetadata {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub label: String,
    #[serde(rename = "type")]
    pub field_type: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub default_value: Option<Value>,
    #[serde(default)]
    pub options: Option<Value>,
    #[serde(default)]
    pub settings: Option<Value>,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_system: bool,
    #[serde(default = "default_true", alias = "isUIEditable")]
    pub is_ui_editable: bool,
    #[serde(default = "default_true")]
    pub is_nullable: bool,
    #[serde(default)]
    pub is_searchable: bool,
    #[serde(default)]
    pub relation: Option<RelationMetadata>,
    #[serde(default)]
    pub morph_id: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelationMetadata {
    #[serde(rename = "type")]
    pub relation_type: String,
    pub target_object_metadata: Box<ObjectMetadata>,
}

#[derive(Debug, Clone, Copy)]
pub struct ProjectionOptions {
    pub depth: usize,
    pub include_system_fields: bool,
    pub include_to_many_relations: bool,
}

impl Default for ProjectionOptions {
    fn default() -> Self {
        Self {
            depth: 0,
            include_system_fields: true,
            include_to_many_relations: false,
        }
    }
}

pub fn project_node(object: &ObjectMetadata, options: ProjectionOptions) -> String {
    object
        .fields_list
        .iter()
        .filter(|field| options.include_system_fields || !is_system_field(&field.name))
        .filter(|field| field.morph_id.is_none())
        .filter_map(|field| project_field(field, options))
        .collect::<Vec<_>>()
        .join(" ")
}

fn project_field(field: &FieldMetadata, options: ProjectionOptions) -> Option<String> {
    if let Some(properties) = composite_properties(&field.field_type) {
        return Some(format!("{} {{ {} }}", field.name, properties.join(" ")));
    }

    if matches!(field.field_type.as_str(), "RELATION" | "MORPH_RELATION")
        && field.relation.is_none()
    {
        return None;
    }

    match field
        .relation
        .as_ref()
        .map(|relation| relation.relation_type.as_str())
    {
        Some("MANY_TO_ONE") if options.depth > 0 => {
            let target = project_node(
                &field.relation.as_ref().unwrap().target_object_metadata,
                ProjectionOptions {
                    depth: options.depth - 1,
                    ..options
                },
            );
            Some(format!("{} {{ {target} }}", field.name))
        }
        Some("MANY_TO_ONE") => Some(format!("{}Id", field.name)),
        Some("ONE_TO_MANY") if options.include_to_many_relations && options.depth > 0 => Some(
            format!("{} {{ {} }}", field.name, to_many_child_selection(field)),
        ),
        Some("ONE_TO_MANY") => None,
        _ => Some(field.name.clone()),
    }
}

fn to_many_child_selection(field: &FieldMetadata) -> String {
    let Some(relation) = field.relation.as_ref() else {
        return String::from("edges { node { id } }");
    };
    let target = &relation.target_object_metadata;
    let mut columns = vec![String::from("id")];
    if let Some(label) = target.label_identifier_field() {
        if label.name != "id" {
            match composite_properties(&label.field_type) {
                Some(properties) => {
                    columns.push(format!("{} {{ {} }}", label.name, properties.join(" ")))
                }
                None => columns.push(label.name.clone()),
            }
        }
    }
    format!("edges {{ node {{ {} }} }}", columns.join(" "))
}

fn composite_properties(field_type: &str) -> Option<&'static [&'static str]> {
    match field_type {
        "FULL_NAME" => Some(&["firstName", "lastName"]),
        "LINKS" => Some(&["primaryLinkLabel", "primaryLinkUrl", "secondaryLinks"]),
        "EMAILS" => Some(&["primaryEmail", "additionalEmails"]),
        "PHONES" => Some(&[
            "primaryPhoneNumber",
            "primaryPhoneCountryCode",
            "primaryPhoneCallingCode",
            "additionalPhones",
        ]),
        "ADDRESS" => Some(&[
            "addressStreet1",
            "addressStreet2",
            "addressCity",
            "addressState",
            "addressCountry",
            "addressPostcode",
            "addressLat",
            "addressLng",
        ]),
        "CURRENCY" => Some(&["amountMicros", "currencyCode"]),
        "ACTOR" => Some(&["source", "workspaceMemberId", "name", "context"]),
        "RICH_TEXT" => Some(&["blocknote", "markdown", "tiptap"]),
        _ => None,
    }
}

fn is_system_field(name: &str) -> bool {
    matches!(
        name,
        "id" | "createdAt" | "updatedAt" | "deletedAt" | "createdBy" | "updatedBy" | "position"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn person() -> ObjectMetadata {
        serde_json::from_value(json!({
            "nameSingular": "person",
            "namePlural": "people",
            "fieldsList": [
                {"name": "id", "label": "ID", "type": "UUID"},
                {"name": "createdAt", "label": "Created at", "type": "DATE_TIME"},
                {"name": "name", "label": "Name", "type": "FULL_NAME"},
                {"name": "emails", "label": "Emails", "type": "EMAILS"},
                {"name": "phones", "label": "Phones", "type": "PHONES"},
                {"name": "linkedinLink", "label": "LinkedIn", "type": "LINKS"},
                {"name": "jobTitle", "label": "Job title", "type": "TEXT"},
                {"name": "avatarFile", "label": "Avatar", "type": "FILES"},
                {"name": "position", "label": "Position", "type": "POSITION"},
                {"name": "createdBy", "label": "Created by", "type": "ACTOR"},
                {"name": "attachments", "label": "Attachments", "type": "RELATION", "relation": {
                    "type": "ONE_TO_MANY",
                    "targetObjectMetadata": {"nameSingular": "attachment", "namePlural": "attachments", "fieldsList": [{"name": "id", "label": "ID", "type": "UUID"}]}
                }},
                {"name": "company", "label": "Company", "type": "RELATION", "relation": {
                    "type": "MANY_TO_ONE",
                    "targetObjectMetadata": {"nameSingular": "company", "namePlural": "companies", "fieldsList": [{"name": "id", "label": "ID", "type": "UUID"}, {"name": "name", "label": "Name", "type": "TEXT"}]}
                }}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn metadata_preserves_ids_and_resolves_the_label_identifier() {
        let object: ObjectMetadata = serde_json::from_value(json!({
            "id": "person-id",
            "nameSingular": "person",
            "namePlural": "people",
            "labelIdentifierFieldMetadataId": "title-id",
            "fieldsList": [
                {"id": "name-id", "name": "name", "label": "Name", "type": "TEXT"},
                {"id": "title-id", "name": "title", "label": "Title", "type": "TEXT"}
            ]
        }))
        .unwrap();
        assert_eq!(object.id, "person-id");
        assert_eq!(object.fields_list[1].id, "title-id");
        assert_eq!(
            object
                .label_identifier_field()
                .map(|field| field.name.as_str()),
            Some("title")
        );
    }

    #[test]
    fn relation_fields_without_metadata_stay_out_of_the_projection() {
        let object: ObjectMetadata = serde_json::from_value(json!({
            "nameSingular": "company",
            "namePlural": "companies",
            "fieldsList": [
                {"name": "name", "label": "Name", "type": "TEXT"},
                {"name": "annualRevenue", "label": "Annual revenue", "type": "CURRENCY"},
                {"name": "accountOwner", "label": "Account owner", "type": "RELATION"},
                {"name": "people", "label": "People", "type": "RELATION", "relation": {
                    "type": "ONE_TO_MANY",
                    "targetObjectMetadata": {"nameSingular": "person", "namePlural": "people", "fieldsList": [{"name": "id", "label": "ID", "type": "UUID"}]}
                }}
            ]
        }))
        .unwrap();

        assert_eq!(
            project_node(
                &object,
                ProjectionOptions {
                    depth: 1,
                    include_system_fields: false,
                    include_to_many_relations: false
                }
            ),
            "name annualRevenue { amountMicros currencyCode }"
        );
    }

    #[test]
    fn a_nested_target_keeps_scalars_and_drops_its_own_relations() {
        let object: ObjectMetadata = serde_json::from_value(json!({
            "nameSingular": "person",
            "namePlural": "people",
            "fieldsList": [
                {"name": "company", "label": "Company", "type": "RELATION", "relation": {
                    "type": "MANY_TO_ONE",
                    "targetObjectMetadata": {
                        "nameSingular": "company",
                        "namePlural": "companies",
                        "fieldsList": [
                            {"name": "name", "label": "Name", "type": "TEXT"},
                            {"name": "accountOwner", "label": "Account owner", "type": "RELATION"},
                            {"name": "opportunity", "label": "Opportunity", "type": "SELECT"}
                        ]
                    }
                }}
            ]
        }))
        .unwrap();

        assert_eq!(
            project_node(
                &object,
                ProjectionOptions {
                    depth: 1,
                    include_system_fields: false,
                    include_to_many_relations: false
                }
            ),
            "company { name opportunity }"
        );
    }

    #[test]
    fn missing_label_identifier_falls_back_to_the_name_field() {
        let object: ObjectMetadata = serde_json::from_value(json!({
            "nameSingular": "custom",
            "namePlural": "customs",
            "fieldsList": [{"id": "title-id", "name": "title", "label": "Title", "type": "TEXT"}, {"id": "name-id", "name": "name", "label": "Name", "type": "TEXT"}]
        }))
        .unwrap();
        assert_eq!(
            object
                .label_identifier_field()
                .map(|field| field.name.as_str()),
            Some("name")
        );
    }

    #[test]
    fn object_and_field_ui_flags_read_the_upstream_acronym_spelling() {
        let object: ObjectMetadata = serde_json::from_value(json!({
            "nameSingular": "custom",
            "namePlural": "customs",
            "isUIEditable": false,
            "isUICreatable": true,
            "fieldsList": [{"name": "title", "label": "Title", "type": "TEXT", "isUIEditable": false}]
        }))
        .unwrap();
        assert!(!object.is_ui_editable);
        assert!(object.is_ui_creatable);
        assert!(!object.fields_list[0].is_ui_editable);
    }

    #[test]
    fn field_metadata_uses_upstream_serde_defaults_and_requires_a_label() {
        let field: FieldMetadata = serde_json::from_value(json!({
            "name": "title",
            "label": "Title",
            "type": "TEXT"
        }))
        .unwrap();

        assert_eq!(field.label, "Title");
        assert!(!field.is_active);
        assert!(!field.is_system);
        assert!(field.is_ui_editable);
        assert!(field.is_nullable);
        assert!(!field.is_searchable);
        assert!(serde_json::from_value::<FieldMetadata>(json!({
            "name": "title",
            "type": "TEXT"
        }))
        .is_err());
    }

    #[test]
    fn projection_matches_the_reference_composite_field_shapes() {
        let projection = project_node(&person(), ProjectionOptions::default());
        assert!(projection.contains("name { firstName lastName }"));
        assert!(projection.contains("emails { primaryEmail additionalEmails }"));
        assert!(projection.contains("phones { primaryPhoneNumber primaryPhoneCountryCode primaryPhoneCallingCode additionalPhones }"));
        assert!(
            projection.contains("linkedinLink { primaryLinkLabel primaryLinkUrl secondaryLinks }")
        );
        assert!(projection.contains("createdBy { source workspaceMemberId name context }"));
    }

    #[test]
    fn projection_at_depth_zero_maps_many_to_one_to_the_upstream_join_column() {
        let projection = project_node(&person(), ProjectionOptions::default());
        assert!(projection.contains("companyId"));
        assert!(!projection.contains("company {"));
        assert!(!projection.contains("attachments"));
    }

    #[test]
    fn projection_at_depth_one_expands_the_company_relation() {
        let projection = project_node(
            &person(),
            ProjectionOptions {
                depth: 1,
                include_system_fields: true,
                include_to_many_relations: false,
            },
        );
        assert!(projection.contains("company { id name }"));
    }

    #[test]
    fn to_many_children_join_the_projection_only_when_the_preview_asks_for_them() {
        let preview = ProjectionOptions {
            depth: 1,
            include_system_fields: true,
            include_to_many_relations: true,
        };
        let company: ObjectMetadata = serde_json::from_value(json!({
            "nameSingular": "company",
            "namePlural": "companies",
            "fieldsList": [
                {"name": "people", "label": "People", "type": "RELATION", "relation": {
                    "type": "ONE_TO_MANY",
                    "targetObjectMetadata": {
                        "nameSingular": "person",
                        "namePlural": "people",
                        "fieldsList": [
                            {"name": "id", "label": "ID", "type": "UUID"},
                            {"name": "name", "label": "Name", "type": "FULL_NAME"}
                        ]
                    }
                }}
            ]
        }))
        .unwrap();

        assert_eq!(
            project_node(&company, preview),
            "people { edges { node { id name { firstName lastName } } } }"
        );
        assert_eq!(
            project_node(
                &company,
                ProjectionOptions {
                    include_to_many_relations: false,
                    ..preview
                }
            ),
            ""
        );
        assert_eq!(
            project_node(
                &company,
                ProjectionOptions {
                    depth: 0,
                    ..preview
                }
            ),
            ""
        );
        assert!(project_node(&person(), preview).contains("attachments { edges { node { id } } }"));
    }

    #[test]
    fn projection_can_omit_the_upstream_system_columns() {
        let projection = project_node(
            &person(),
            ProjectionOptions {
                depth: 0,
                include_system_fields: false,
                include_to_many_relations: false,
            },
        );
        assert!(!projection.contains("createdAt"));
        assert!(!projection.contains("createdBy"));
        assert!(projection.contains("jobTitle"));
    }
}
