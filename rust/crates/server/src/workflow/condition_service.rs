use std::collections::HashSet;

use serde_json::json;
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::FlatFieldMetadata;
use crate::metadata::flat::FlatObjectMetadata;
use crate::metadata::flat::FlatWorkspaceMaps;
use crate::metadata::flat::RelationType;
use crate::permissions::RoleRecordsPermissions;
use crate::query::runner::find_many;
use crate::query::runner::FindManyArgs;
use crate::query::runner::RunnerSchema;

use super::condition::filter_events_matching_database_event_trigger;
use super::condition::DatabaseEventTriggerMatch;
use super::condition::FindDatabaseEventRelatedRecords;
use super::condition::FindDatabaseEventRelatedRecordsResult;
use super::condition::RelatedRecordsFuture;
use super::expression::fields::ValidationRuleBindings;
use super::expression::fields::ValidationRuleFieldDescriptor;

const OAUTH_ONLY_APPLICATION_SOURCE_TYPE: &str = "oauth-only";
const WORKFLOW_CONDITION_EVENT: &str = "Workflow Trigger Condition";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConditionServiceError {
    Database(String),
}

impl std::fmt::Display for ConditionServiceError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Database(message) => write!(formatter, "WORKFLOW_DATABASE_ERROR: {message}"),
        }
    }
}

impl std::error::Error for ConditionServiceError {}

pub fn relation_type_of(field: &FlatFieldMetadata) -> Option<RelationType> {
    field
        .settings
        .as_ref()
        .and_then(|settings| settings.get("relationType"))
        .and_then(Value::as_str)
        .and_then(RelationType::parse)
}

fn scalar_descriptor(field: &FlatFieldMetadata) -> ValidationRuleFieldDescriptor {
    ValidationRuleFieldDescriptor {
        name: field.name.clone(),
        field_type: field.field_type,
        universal_identifier: field.universal_identifier.clone(),
        relation_type: None,
        relation_target_fields: None,
    }
}

fn fields_of_object(
    maps: &FlatWorkspaceMaps,
    object_metadata: &FlatObjectMetadata,
    include_inactive_fields: bool,
) -> Vec<FlatFieldMetadata> {
    object_metadata
        .field_ids
        .iter()
        .filter_map(|field_id| maps.field_metadata_maps.find_by_id(field_id.as_str()))
        .filter(|field| include_inactive_fields || field.is_active)
        .cloned()
        .collect()
}

pub fn build_validation_rule_field_descriptors(
    maps: &FlatWorkspaceMaps,
    object_metadata: &FlatObjectMetadata,
    include_inactive_fields: bool,
) -> Vec<ValidationRuleFieldDescriptor> {
    fields_of_object(maps, object_metadata, include_inactive_fields)
        .iter()
        .map(|field| {
            if field.field_type != FieldMetadataType::Relation {
                return scalar_descriptor(field);
            }

            let relation_type = relation_type_of(field);

            let relation_target_fields =
                match (relation_type, field.relation_target_object_metadata_id) {
                    (Some(RelationType::ManyToOne), Some(target_object_id)) => {
                        let target_object = maps
                            .object_metadata_maps
                            .find_by_id(target_object_id.to_string().as_str());

                        target_object.map(|target_object| {
                            fields_of_object(maps, target_object, include_inactive_fields)
                                .iter()
                                .map(scalar_descriptor)
                                .collect::<Vec<_>>()
                        })
                    }
                    _ => None,
                };

            ValidationRuleFieldDescriptor {
                name: field.name.clone(),
                field_type: field.field_type,
                universal_identifier: field.universal_identifier.clone(),
                relation_type,
                relation_target_fields,
            }
        })
        .collect()
}

pub struct ConditionPermissionContext {
    pub permissions: RoleRecordsPermissions,
    pub schema: RunnerSchema,
}

impl ConditionPermissionContext {
    pub fn build(
        maps: &FlatWorkspaceMaps,
        workspace_id: Uuid,
        permissions: RoleRecordsPermissions,
    ) -> Result<Self, String> {
        let objects = maps
            .object_metadata_maps
            .by_universal_identifier
            .values()
            .cloned()
            .collect::<Vec<_>>();
        let schema = RunnerSchema::build_with_permissions(
            &workspace_id,
            &objects,
            &maps.field_metadata_maps,
            &maps.index_metadata_maps,
            permissions.clone(),
            None,
        )
        .map_err(|error| error.to_string())?;

        Ok(Self {
            permissions,
            schema,
        })
    }

    pub fn unreadable_field_ids(&self, object_metadata_id: Uuid) -> Option<Vec<Uuid>> {
        let object = self.permissions.object(object_metadata_id)?;

        if !object.can_read_all_records && !object.can_read_some_records {
            return None;
        }

        let restricted_field_ids = object
            .row_level_records_permissions
            .iter()
            .flatten()
            .filter(|rule| rule.can_read_records)
            .flat_map(|rule| rule.unreadable_fields.iter())
            .chain(object.unreadable_fields.iter());

        Some(
            restricted_field_ids
                .filter_map(|field_id| Uuid::parse_str(field_id).ok())
                .collect(),
        )
    }

    pub fn unreadable_field_names(
        &self,
        maps: &FlatWorkspaceMaps,
        object_metadata: &FlatObjectMetadata,
    ) -> Option<HashSet<String>> {
        let unreadable_field_ids = self.unreadable_field_ids(object_metadata.id)?;

        Some(
            fields_of_object(maps, object_metadata, true)
                .iter()
                .filter(|field| unreadable_field_ids.contains(&field.id))
                .flat_map(restricted_field_names)
                .collect(),
        )
    }
}

fn restricted_field_names(field: &FlatFieldMetadata) -> Vec<String> {
    let mut names = vec![field.name.clone(), format!("{}Id", field.name)];

    if let Some(join_column_name) = field
        .settings
        .as_ref()
        .and_then(|settings| settings.get("relationOverride"))
        .and_then(|override_settings| override_settings.get("joinColumnName"))
        .and_then(Value::as_str)
    {
        names.push(join_column_name.to_string());
    }

    names
}

pub struct RelatedRecordsLoader<'a> {
    pub pool: &'a PgPool,
    pub maps: &'a FlatWorkspaceMaps,
    pub context: &'a ConditionPermissionContext,
    pub object_metadata: &'a FlatObjectMetadata,
}

impl RelatedRecordsLoader<'_> {
    fn relation_field(&self, relation_field_name: &str) -> Option<FlatFieldMetadata> {
        fields_of_object(self.maps, self.object_metadata, false)
            .into_iter()
            .find(|field| {
                field.name == relation_field_name && field.field_type == FieldMetadataType::Relation
            })
    }

    fn target_object(&self, relation_field: &FlatFieldMetadata) -> Option<&FlatObjectMetadata> {
        let target_object_id = relation_field.relation_target_object_metadata_id?;

        self.maps
            .object_metadata_maps
            .find_by_id(target_object_id.to_string().as_str())
    }

    fn unreadable_fields_of_readable_object(&self, object_metadata_id: Uuid) -> Option<Vec<Uuid>> {
        self.context.unreadable_field_ids(object_metadata_id)
    }
}

impl FindDatabaseEventRelatedRecords for RelatedRecordsLoader<'_> {
    fn find_related_records<'a>(
        &'a self,
        relation_field_name: &'a str,
        record_ids: &'a [String],
        field_names: &'a [String],
    ) -> RelatedRecordsFuture<'a> {
        let relation_field = self.relation_field(relation_field_name);

        let Some(relation_field) = relation_field else {
            return Box::pin(async move {
                FindDatabaseEventRelatedRecordsResult::Error {
                    error_message: format!("Cannot read the records of \"{relation_field_name}\""),
                }
            });
        };

        let Some(target_object) = self.target_object(&relation_field) else {
            return Box::pin(async move {
                FindDatabaseEventRelatedRecordsResult::Error {
                    error_message: format!("Cannot read the records of \"{relation_field_name}\""),
                }
            });
        };

        let target_fields = fields_of_object(self.maps, target_object, false)
            .into_iter()
            .filter(|field| field_names.contains(&field.name))
            .collect::<Vec<_>>();

        let Some(unreadable_field_ids) =
            self.unreadable_fields_of_readable_object(target_object.id)
        else {
            return Box::pin(async move {
                FindDatabaseEventRelatedRecordsResult::Error {
                    error_message: format!("Cannot read the records of \"{relation_field_name}\""),
                }
            });
        };

        let hidden_field_name = target_fields
            .iter()
            .find(|field| unreadable_field_ids.contains(&field.id))
            .map(|field| field.name.clone());

        if let Some(hidden_field_name) = hidden_field_name {
            return Box::pin(async move {
                FindDatabaseEventRelatedRecordsResult::Error {
                    error_message: format!(
                        "The condition reads \"{relation_field_name}.{hidden_field_name}\", which this trigger cannot always see"
                    ),
                }
            });
        }

        let selected_field_names = std::iter::once(String::from("id"))
            .chain(target_fields.iter().map(|field| field.name.clone()))
            .collect::<Vec<_>>();
        let ids = record_ids
            .iter()
            .filter_map(|record_id| Uuid::parse_str(record_id).ok())
            .map(|record_id| record_id.to_string())
            .collect::<Vec<String>>();
        let args = FindManyArgs {
            filter: Some(json!({ "id": { "in": ids.clone() } })),
            selected_field_names,
            first: Some(ids.len().max(1)),
            should_bypass_query_max_records: true,
            ..Default::default()
        };
        let object_name = target_object.name_singular.clone();
        let pool = self.pool;
        let schema = &self.context.schema;

        Box::pin(async move {
            match find_many(pool, schema, object_name.as_str(), &args, false, &[]).await {
                Ok(page) => FindDatabaseEventRelatedRecordsResult::RelatedRecords(page.records),
                Err(error) => FindDatabaseEventRelatedRecordsResult::Error {
                    error_message: format!(
                        "Cannot read the records of \"{relation_field_name}\": {error}"
                    ),
                },
            }
        })
    }
}

pub struct WorkflowTriggerConditionService<'a> {
    pub pool: &'a PgPool,
    pub maps: &'a FlatWorkspaceMaps,
    pub context: &'a ConditionPermissionContext,
    pub object_metadata: &'a FlatObjectMetadata,
}

impl WorkflowTriggerConditionService<'_> {
    pub async fn readable_events(&self, events: Vec<Value>, action: &str) -> Vec<Value> {
        let Some(unreadable_field_names) = self
            .context
            .unreadable_field_names(self.maps, self.object_metadata)
        else {
            tracing::warn!(
                workspace_id = %self.object_metadata.workspace_id,
                object_metadata_id = %self.object_metadata.id,
                WORKFLOW_CONDITION_EVENT,
                "the acting application cannot read the trigger object, the events are dropped"
            );
            return Vec::new();
        };
        let readable_record_ids = self.readable_record_ids(events.as_slice(), action).await;

        events
            .into_iter()
            .filter(|event| match readable_record_ids.as_ref() {
                Some(readable_record_ids) => event
                    .get("recordId")
                    .and_then(Value::as_str)
                    .and_then(normalize_record_id)
                    .is_none_or(|record_id| readable_record_ids.contains(&record_id)),
                None => true,
            })
            .filter_map(|event| strip_unreadable_fields(event, &unreadable_field_names))
            .collect()
    }

    async fn readable_record_ids(&self, events: &[Value], action: &str) -> Option<HashSet<String>> {
        let can_read_all_records = self
            .context
            .permissions
            .object(self.object_metadata.id)
            .is_some_and(|object| object.can_read_all_records);

        if action == "destroyed" {
            if can_read_all_records {
                return None;
            }
            tracing::warn!(
                workspace_id = %self.object_metadata.workspace_id,
                object_metadata_id = %self.object_metadata.id,
                WORKFLOW_CONDITION_EVENT,
                "a destroyed record cannot be checked against the row level rules, the events are dropped"
            );
            return Some(HashSet::new());
        }
        if can_read_all_records {
            return None;
        }
        let record_ids = events
            .iter()
            .filter_map(|event| event.get("recordId").and_then(Value::as_str))
            .filter_map(normalize_record_id)
            .collect::<Vec<_>>();

        if record_ids.is_empty() {
            return None;
        }

        let args = FindManyArgs {
            filter: Some(json!({ "id": { "in": record_ids.clone() } })),
            selected_field_names: vec![String::from("id")],
            first: Some(record_ids.len().max(1)),
            with_deleted: true,
            should_bypass_query_max_records: true,
            ..Default::default()
        };

        match find_many(
            self.pool,
            &self.context.schema,
            self.object_metadata.name_singular.as_str(),
            &args,
            false,
            &[],
        )
        .await
        {
            Ok(page) => Some(
                page.records
                    .iter()
                    .filter_map(|record| record.get("id").and_then(Value::as_str))
                    .filter_map(normalize_record_id)
                    .collect(),
            ),
            Err(error) => {
                tracing::warn!(
                    object_metadata_id = %self.object_metadata.id,
                    error = error.to_string().as_str(),
                    WORKFLOW_CONDITION_EVENT,
                    "the readable record ids of the trigger object could not be resolved"
                );
                Some(HashSet::new())
            }
        }
    }

    pub async fn filter_matching_events(
        &self,
        events: Vec<Value>,
        event_name: &str,
        watched_fields: Option<&[String]>,
        condition: Option<&str>,
        condition_bindings: Option<&ValidationRuleBindings>,
    ) -> DatabaseEventTriggerMatch {
        let fields =
            build_validation_rule_field_descriptors(self.maps, self.object_metadata, false);

        let loader = RelatedRecordsLoader {
            pool: self.pool,
            maps: self.maps,
            context: self.context,
            object_metadata: self.object_metadata,
        };

        filter_events_matching_database_event_trigger(
            events,
            event_name,
            watched_fields,
            condition,
            condition_bindings,
            &fields,
            Some(&loader),
        )
        .await
    }
}

fn normalize_record_id(record_id: &str) -> Option<String> {
    if record_id.is_empty() {
        return None;
    }

    Some(
        Uuid::parse_str(record_id)
            .map_or_else(|_| record_id.to_string(), |record_id| record_id.to_string()),
    )
}

fn strip_unreadable_fields(
    mut event: Value,
    unreadable_field_names: &HashSet<String>,
) -> Option<Value> {
    let Some(properties) = event.get_mut("properties").and_then(Value::as_object_mut) else {
        return Some(event);
    };
    let updated_fields = properties
        .get("updatedFields")
        .and_then(Value::as_array)
        .cloned();
    let hidden_names = [
        String::from("after"),
        String::from("before"),
        String::from("diff"),
    ];

    for name in hidden_names {
        if let Some(object) = properties
            .get_mut(name.as_str())
            .and_then(Value::as_object_mut)
        {
            object.retain(|field, _| !unreadable_field_names.contains(field));
        }
    }

    if let Some(updated_fields) = updated_fields {
        let readable = updated_fields
            .iter()
            .filter_map(Value::as_str)
            .filter(|field| !unreadable_field_names.contains(*field))
            .collect::<Vec<_>>();

        if !updated_fields.is_empty() && readable.is_empty() {
            return None;
        }

        if let Some(updated) = properties.get_mut("updatedFields") {
            *updated = Value::Array(
                readable
                    .into_iter()
                    .map(|field| Value::String(field.to_string()))
                    .collect(),
            );
        }
    }

    Some(event)
}

pub async fn resolve_application_role_id(
    pool: &PgPool,
    workspace_id: Uuid,
    application_id: Uuid,
) -> Result<Option<Uuid>, ConditionServiceError> {
    let application = sqlx::query_as::<_, (Option<Uuid>, String, bool)>(
        "SELECT a.\"requestedRoleId\", a.\"sourceType\", \
                (w.\"workspaceCustomApplicationId\" = a.id) \
         FROM core.application a \
         JOIN core.workspace w ON w.id = a.\"workspaceId\" \
         WHERE a.id = $1 AND a.\"workspaceId\" = $2",
    )
    .bind(application_id)
    .bind(workspace_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| ConditionServiceError::Database(error.to_string()))?;

    let Some((requested_role_id, source_type, is_workspace_application)) = application else {
        return Ok(None);
    };

    if source_type.eq_ignore_ascii_case(OAUTH_ONLY_APPLICATION_SOURCE_TYPE) {
        return Ok(requested_role_id);
    }

    let Some(requested_role_id) = requested_role_id else {
        return Ok(None);
    };

    if is_workspace_application {
        return Ok(Some(requested_role_id));
    }

    let grant_role_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT \"roleId\" FROM core.\"roleTarget\" \
         WHERE \"workspaceId\" = $1 AND \"targetApplicationId\" = $2 \
         AND \"isSystemSideEffect\" = false \
         ORDER BY \"createdAt\" ASC LIMIT 1",
    )
    .bind(workspace_id)
    .bind(application_id)
    .fetch_optional(pool)
    .await
    .map_err(|error| ConditionServiceError::Database(error.to_string()))?;

    if grant_role_id.is_none() {
        tracing::warn!(
            %workspace_id,
            %application_id,
            WORKFLOW_CONDITION_EVENT,
            "the application has no grant role, it runs with its requested role"
        );
    }

    Ok(Some(grant_role_id.unwrap_or(requested_role_id)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(name: &str, field_type: FieldMetadataType) -> FlatFieldMetadata {
        FlatFieldMetadata {
            name: name.to_string(),
            field_type,
            universal_identifier: format!("uid-{name}"),
            ..Default::default()
        }
    }

    #[test]
    fn a_scalar_field_descriptor_carries_its_universal_identifier() {
        let descriptor = scalar_descriptor(&field("employees", FieldMetadataType::Number));
        assert_eq!(descriptor.name, "employees");
        assert_eq!(descriptor.universal_identifier, "uid-employees");
        assert_eq!(descriptor.relation_target_fields, None);
    }
}

#[cfg(test)]
mod db_tests {
    use uuid::Uuid;

    use super::resolve_application_role_id;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use crate::workflow::test_support::drop_workflow_workspace;
    use crate::workflow::test_support::grant_application_role;
    use crate::workflow::test_support::insert_application;
    use crate::workflow::test_support::insert_role;
    use crate::workflow::test_support::seeded_workflow_workspace;
    use crate::workflow::test_support::set_application_roles;
    use crate::workflow::test_support::set_application_source_type;
    use crate::workflow::test_support::WorkflowWorkspace;

    async fn resolve(workspace: &WorkflowWorkspace, application_id: uuid::Uuid) -> Option<Uuid> {
        resolve_application_role_id(workspace.pool(), workspace.workspace_id(), application_id)
            .await
            .expect("resolving the application role")
    }

    #[tokio::test]
    async fn the_workspace_custom_application_runs_with_the_role_it_requests() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let requested = insert_role(&workspace, "Requested").await;
        let default = insert_role(&workspace, "Default").await;

        set_application_roles(
            &workspace,
            workspace.application_id,
            Some(requested),
            Some(default),
        )
        .await;
        assert_eq!(
            resolve(&workspace, workspace.application_id).await,
            Some(requested)
        );

        set_application_roles(&workspace, workspace.application_id, None, Some(default)).await;
        assert_eq!(
            resolve(&workspace, workspace.application_id).await,
            None,
            "the stored default role is a migration input, not a runtime fallback"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn an_application_grant_wins_over_the_role_it_requests() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let declared = insert_role(&workspace, "Declared").await;
        let granted = insert_role(&workspace, "Granted").await;
        let default = insert_role(&workspace, "Standalone default").await;
        let application_id = insert_application(&workspace, "Standalone").await;

        set_application_roles(&workspace, application_id, Some(declared), Some(default)).await;
        assert_eq!(resolve(&workspace, application_id).await, Some(declared));

        grant_application_role(&workspace, application_id, granted).await;
        assert_eq!(resolve(&workspace, application_id).await, Some(granted));

        set_application_roles(&workspace, application_id, None, Some(default)).await;
        assert_eq!(
            resolve(&workspace, application_id).await,
            None,
            "an application that requests no role cannot run a workflow"
        );

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn an_oauth_only_application_ignores_the_role_granted_to_it() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let requested = insert_role(&workspace, "OAuth requested").await;
        let granted = insert_role(&workspace, "OAuth granted").await;
        let application_id = insert_application(&workspace, "OAuth only").await;

        set_application_roles(&workspace, application_id, Some(requested), None).await;
        set_application_source_type(&workspace, application_id, "oauth-only").await;
        grant_application_role(&workspace, application_id, granted).await;

        assert_eq!(
            resolve(&workspace, application_id).await,
            Some(requested),
            "an oauth-only application keeps the role of the user who approved it"
        );

        set_application_roles(&workspace, application_id, None, None).await;
        assert_eq!(resolve(&workspace, application_id).await, None);

        drop_workflow_workspace(&workspace).await;
    }

    #[tokio::test]
    async fn a_standalone_application_without_any_role_resolves_to_none() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let workspace = seeded_workflow_workspace(&url)
            .await
            .expect("workflow workspace");
        let application_id = insert_application(&workspace, "Roleless").await;

        set_application_roles(&workspace, application_id, None, None).await;

        assert_eq!(resolve(&workspace, application_id).await, None);

        drop_workflow_workspace(&workspace).await;
    }
}
