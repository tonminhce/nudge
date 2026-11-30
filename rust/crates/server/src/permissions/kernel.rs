use std::collections::BTreeMap;
use std::collections::HashSet;

use serde_json::Value;
use uuid::Uuid;

use crate::metadata::flat::FieldMetadataType;
use crate::metadata::flat::FlatFieldMetadata;
use crate::metadata::flat::FlatObjectMetadata;

use super::access_group::CompanyAccessStrategy;
use super::context::PermissionsContext;
use super::model::full_access_records_permissions;
use super::model::ObjectRecordsOperationType;
use super::model::ObjectRecordsPermissions;
use super::model::PermissionPrincipalKind;
use super::model::RoleDefinition;
use super::model::RoleRecordsPermissions;
use super::model::RowLevelRecordsPermissions;
use super::model::WorkspacePermissionSet;
use super::restrict::restrict_disabled_actions;
use super::settings::has_permission_flag;

pub fn compute_role_records_permissions(
    role: &RoleDefinition,
    objects: &[FlatObjectMetadata],
    fields: &[FlatFieldMetadata],
    are_system_objects_read_only_by_default: bool,
    acting_application_id: Option<Uuid>,
) -> RoleRecordsPermissions {
    let mut object_permissions = BTreeMap::new();
    for object in objects {
        let override_permissions = role.object_permissions.get(&object.id);
        let is_special = matches!(
            object.name_singular.as_str(),
            "workflowRun" | "workspaceMember" | "agentChatThread"
        );
        let has_ai = has_permission_flag(role, "AI");
        let has_workflows = has_permission_flag(role, "WORKFLOWS");
        let has_workspace_members = has_permission_flag(role, "WORKSPACE_MEMBERS");
        let has_ai_access = object.name_singular != "agentChatThread" || has_ai;
        let row_level_records_permissions = role
            .row_level_permission_rules
            .iter()
            .filter(|rule| rule.object_metadata_id == object.id)
            .filter_map(|rule| {
                let predicates = role
                    .row_level_permission_predicates
                    .iter()
                    .filter(|predicate| predicate.row_level_permission_rule_id == Some(rule.id))
                    .collect::<Vec<_>>();
                if predicates.is_empty() {
                    return None;
                }
                let predicate_groups = role
                    .row_level_permission_predicate_groups
                    .iter()
                    .filter(|group| group.row_level_permission_rule_id == Some(rule.id))
                    .collect::<Vec<_>>();
                let (unreadable_fields, uneditable_fields) =
                    if object.name_singular == "workflowRun" {
                        (Vec::new(), Vec::new())
                    } else {
                        build_rule_field_masks(role, rule.id, fields)
                    };
                Some(RowLevelRecordsPermissions {
                    rule_id: rule.id.to_string(),
                    can_create_records: rule.can_create_records
                        && has_ai_access
                        && object_operation_enabled(
                            object,
                            ObjectRecordsOperationType::Create,
                            acting_application_id,
                        ),
                    can_read_records: rule.can_read_records
                        && has_ai_access
                        && object_operation_enabled(
                            object,
                            ObjectRecordsOperationType::Read,
                            acting_application_id,
                        ),
                    can_update_records: rule.can_update_records
                        && has_ai_access
                        && object_operation_enabled(
                            object,
                            ObjectRecordsOperationType::Update,
                            acting_application_id,
                        ),
                    can_soft_delete_records: rule.can_soft_delete_records
                        && has_ai_access
                        && object_operation_enabled(
                            object,
                            ObjectRecordsOperationType::SoftDelete,
                            acting_application_id,
                        ),
                    can_destroy_records: rule.can_destroy_records
                        && has_ai_access
                        && object_operation_enabled(
                            object,
                            ObjectRecordsOperationType::Destroy,
                            acting_application_id,
                        ),
                    predicates: predicates
                        .into_iter()
                        .map(|predicate| {
                            serde_json::to_value(predicate)
                                .expect("row-level permission predicate serializes")
                        })
                        .collect(),
                    predicate_groups: predicate_groups
                        .into_iter()
                        .map(|group| {
                            serde_json::to_value(group)
                                .expect("row-level permission predicate group serializes")
                        })
                        .collect(),
                    unreadable_fields,
                    uneditable_fields,
                })
            })
            .collect::<Vec<_>>();
        let has_row_level_records_permissions = !row_level_records_permissions.is_empty();
        let permission = ObjectRecordsPermissions {
            object_metadata_id: object.id.to_string(),
            can_create_all_records: resolve_object_flag(
                override_permissions.and_then(|permission| permission.can_create_object_records),
                role.can_create_all_object_records,
                object.is_system,
                ObjectRecordsOperationType::Create,
                are_system_objects_read_only_by_default,
            ) && (!is_special || has_ai),
            can_read_all_records: if object.name_singular == "workspaceMember" {
                true
            } else {
                resolve_object_flag(
                    override_permissions.and_then(|permission| permission.can_read_object_records),
                    role.can_read_all_object_records,
                    object.is_system,
                    ObjectRecordsOperationType::Read,
                    are_system_objects_read_only_by_default,
                ) && (!is_special || has_ai)
            },
            can_update_all_records: resolve_object_flag(
                override_permissions.and_then(|permission| permission.can_update_object_records),
                role.can_update_all_object_records,
                object.is_system,
                ObjectRecordsOperationType::Update,
                are_system_objects_read_only_by_default,
            ) && (!is_special || has_ai),
            can_soft_delete_all_records: resolve_object_flag(
                override_permissions
                    .and_then(|permission| permission.can_soft_delete_object_records),
                role.can_soft_delete_all_object_records,
                object.is_system,
                ObjectRecordsOperationType::SoftDelete,
                are_system_objects_read_only_by_default,
            ) && (!is_special || has_ai),
            can_destroy_all_records: resolve_object_flag(
                override_permissions.and_then(|permission| permission.can_destroy_object_records),
                role.can_destroy_all_object_records,
                object.is_system,
                ObjectRecordsOperationType::Destroy,
                are_system_objects_read_only_by_default,
            ) && (!is_special || has_ai),
            unreadable_fields: Vec::new(),
            uneditable_fields: Vec::new(),
            row_level_records_permissions: has_row_level_records_permissions
                .then_some(row_level_records_permissions),
            can_read_some_records: false,
        };
        let mut permission = permission;
        if object.name_singular == "workflowRun" {
            permission.can_create_all_records = has_workflows;
            permission.can_read_all_records = has_workflows;
            permission.can_update_all_records = has_workflows;
            permission.can_soft_delete_all_records = has_workflows;
            permission.can_destroy_all_records = has_workflows;
        } else if object.name_singular == "workspaceMember" {
            permission.can_create_all_records = has_workspace_members;
            permission.can_read_all_records = true;
            permission.can_update_all_records = has_workspace_members;
            permission.can_soft_delete_all_records = has_workspace_members;
            permission.can_destroy_all_records = has_workspace_members;
        }
        permission.can_read_some_records =
            permission.can_access_some_records(ObjectRecordsOperationType::Read);
        object_permissions.insert(object.id.to_string(), permission);
    }
    let mut permissions = RoleRecordsPermissions {
        can_read_all_records: role.can_read_all_object_records,
        can_update_all_records: role.can_update_all_object_records,
        can_soft_delete_all_records: role.can_soft_delete_all_object_records,
        can_destroy_all_records: role.can_destroy_all_object_records,
        objects: object_permissions,
        can_read_some_records: role.can_read_all_object_records,
        ..Default::default()
    };
    restrict_disabled_actions(
        &mut permissions,
        role,
        objects,
        fields,
        acting_application_id,
    );
    refresh_can_read_some_records(&mut permissions);
    permissions
}

fn resolve_object_flag(
    object_override: Option<bool>,
    role_flag: bool,
    is_system: bool,
    operation: ObjectRecordsOperationType,
    read_only_system_objects: bool,
) -> bool {
    if let Some(value) = object_override {
        return value;
    }
    match operation {
        ObjectRecordsOperationType::Read => is_system || role_flag,
        ObjectRecordsOperationType::Create
        | ObjectRecordsOperationType::Update
        | ObjectRecordsOperationType::SoftDelete
        | ObjectRecordsOperationType::Destroy => {
            (is_system && !read_only_system_objects) || role_flag
        }
    }
}

fn object_operation_enabled(
    object: &FlatObjectMetadata,
    operation: ObjectRecordsOperationType,
    acting_application_id: Option<Uuid>,
) -> bool {
    if acting_application_id == Some(object.application_id) {
        return true;
    }
    object
        .disabled_object_permission_actions
        .as_ref()
        .and_then(Value::as_array)
        .is_none_or(|actions| {
            let action = match operation {
                ObjectRecordsOperationType::Create => "canCreateObjectRecords",
                ObjectRecordsOperationType::Read => "canReadObjectRecords",
                ObjectRecordsOperationType::Update => "canUpdateObjectRecords",
                ObjectRecordsOperationType::SoftDelete => "canSoftDeleteObjectRecords",
                ObjectRecordsOperationType::Destroy => "canDestroyObjectRecords",
            };
            !actions
                .iter()
                .any(|disabled| disabled.as_str() == Some(action))
        })
}

fn build_rule_field_masks(
    role: &RoleDefinition,
    rule_id: Uuid,
    fields: &[FlatFieldMetadata],
) -> (Vec<String>, Vec<String>) {
    let mut unreadable_fields = Vec::new();
    let mut uneditable_fields = Vec::new();
    for permission in role
        .field_permissions
        .iter()
        .filter(|permission| permission.row_level_permission_rule_id == Some(rule_id))
    {
        let restrict_read = permission.can_read_field_value == Some(false);
        let restrict_update = permission.can_update_field_value == Some(false);
        for field_id in resolve_rule_field_ids(permission.field_metadata_id, fields) {
            if restrict_read {
                unreadable_fields.push(field_id.to_string());
            }
            if restrict_read || restrict_update {
                uneditable_fields.push(field_id.to_string());
            }
        }
    }
    dedup_preserving_order(&mut unreadable_fields);
    dedup_preserving_order(&mut uneditable_fields);
    (unreadable_fields, uneditable_fields)
}

fn resolve_rule_field_ids(field_id: Uuid, fields: &[FlatFieldMetadata]) -> Vec<Uuid> {
    let Some(field) = fields.iter().find(|field| field.id == field_id) else {
        return vec![field_id];
    };
    if !is_morph_relation_head(field) {
        return vec![field_id];
    }
    let mut field_ids = vec![field_id];
    field_ids.extend(
        fields
            .iter()
            .filter(|candidate| {
                candidate.morph_id == field.morph_id && !is_morph_relation_head(candidate)
            })
            .map(|candidate| candidate.id),
    );
    field_ids
}

fn is_morph_relation_head(field: &FlatFieldMetadata) -> bool {
    field.field_type == FieldMetadataType::MorphRelation
        && field
            .morph_id
            .and_then(|morph_id| {
                field
                    .universal_identifier
                    .parse::<Uuid>()
                    .ok()
                    .map(|id| id == morph_id)
            })
            .unwrap_or(false)
}

pub fn compute_permission_union(permissions: &[&RoleRecordsPermissions]) -> RoleRecordsPermissions {
    let Some(first) = permissions.first() else {
        return RoleRecordsPermissions::empty();
    };
    let mut result = (*first).clone();
    for permission in permissions.iter().skip(1) {
        result.can_read_all_records |= permission.can_read_all_records;
        result.can_update_all_records |= permission.can_update_all_records;
        result.can_soft_delete_all_records |= permission.can_soft_delete_all_records;
        result.can_destroy_all_records |= permission.can_destroy_all_records;
        for (object_id, object) in &permission.objects {
            match result.objects.get_mut(object_id) {
                Some(current) => union_object(current, object),
                None => {
                    result.objects.insert(object_id.clone(), object.clone());
                }
            }
        }
    }
    refresh_can_read_some_records(&mut result);
    result
}

fn union_object(current: &mut ObjectRecordsPermissions, other: &ObjectRecordsPermissions) {
    current.can_create_all_records |= other.can_create_all_records;
    current.can_read_all_records |= other.can_read_all_records;
    current.can_update_all_records |= other.can_update_all_records;
    current.can_soft_delete_all_records |= other.can_soft_delete_all_records;
    current.can_destroy_all_records |= other.can_destroy_all_records;
    current
        .unreadable_fields
        .extend(other.unreadable_fields.iter().cloned());
    current
        .uneditable_fields
        .extend(other.uneditable_fields.iter().cloned());
    dedup_preserving_order(&mut current.unreadable_fields);
    dedup_preserving_order(&mut current.uneditable_fields);
    let mut rules = current
        .row_level_records_permissions
        .clone()
        .unwrap_or_default();
    rules.extend(
        other
            .row_level_records_permissions
            .clone()
            .unwrap_or_default(),
    );
    current.row_level_records_permissions = (!rules.is_empty()).then_some(rules);
}

pub fn compute_permission_intersection(
    permissions: &[&RoleRecordsPermissions],
) -> RoleRecordsPermissions {
    let Some(first) = permissions.first() else {
        return RoleRecordsPermissions::empty();
    };
    let mut result = (*first).clone();
    for permission in permissions.iter().skip(1) {
        result.can_read_all_records &= permission.can_read_all_records;
        result.can_update_all_records &= permission.can_update_all_records;
        result.can_soft_delete_all_records &= permission.can_soft_delete_all_records;
        result.can_destroy_all_records &= permission.can_destroy_all_records;
        result.objects.retain(|object_id, current| {
            let Some(other) = permission.objects.get(object_id) else {
                return false;
            };
            intersect_object(current, other);
            true
        });
    }
    refresh_can_read_some_records(&mut result);
    result
}

fn intersect_object(current: &mut ObjectRecordsPermissions, other: &ObjectRecordsPermissions) {
    let current_all = object_all_record_access(current);
    let other_all = object_all_record_access(other);
    current.can_create_all_records &= other.can_create_all_records;
    current.can_read_all_records &= other.can_read_all_records;
    current.can_update_all_records &= other.can_update_all_records;
    current.can_soft_delete_all_records &= other.can_soft_delete_all_records;
    current.can_destroy_all_records &= other.can_destroy_all_records;
    current
        .unreadable_fields
        .extend(other.unreadable_fields.iter().cloned());
    current
        .uneditable_fields
        .extend(other.uneditable_fields.iter().cloned());
    dedup_preserving_order(&mut current.unreadable_fields);
    dedup_preserving_order(&mut current.uneditable_fields);
    let current_rules = current
        .row_level_records_permissions
        .clone()
        .unwrap_or_default();
    let other_rules = other
        .row_level_records_permissions
        .clone()
        .unwrap_or_default();
    let mut rules = current_rules
        .into_iter()
        .map(|rule| restrict_rule_to_all_record_access(rule, other_all))
        .collect::<Vec<_>>();
    rules.extend(
        other_rules
            .into_iter()
            .map(|rule| restrict_rule_to_all_record_access(rule, current_all)),
    );
    current.row_level_records_permissions = (!rules.is_empty()).then_some(rules);
    current.can_read_some_records =
        current.can_access_some_records(ObjectRecordsOperationType::Read);
}

fn object_all_record_access(object: &ObjectRecordsPermissions) -> [bool; 5] {
    [
        object.can_create_all_records,
        object.can_read_all_records,
        object.can_update_all_records,
        object.can_soft_delete_all_records,
        object.can_destroy_all_records,
    ]
}

fn restrict_rule_to_all_record_access(
    mut rule: RowLevelRecordsPermissions,
    all_record_access: [bool; 5],
) -> RowLevelRecordsPermissions {
    rule.can_create_records &= all_record_access[0];
    rule.can_read_records &= all_record_access[1];
    rule.can_update_records &= all_record_access[2];
    rule.can_soft_delete_records &= all_record_access[3];
    rule.can_destroy_records &= all_record_access[4];
    rule
}

pub fn compute_context_records_permissions(
    workspace: &WorkspacePermissionSet,
    context: &PermissionsContext,
) -> RoleRecordsPermissions {
    if context.is_system {
        return attach_company_access(
            full_access_records_permissions(workspace.object_ids.iter().copied()),
            workspace,
            context,
        );
    }
    let main_role_ids = context.main_role_ids.clone();
    let (Some(main_roles), Some(limiting_roles)) = (
        cached_role_permissions(workspace, &main_role_ids),
        cached_role_permissions(workspace, &context.limiting_role_ids),
    ) else {
        return attach_company_access(RoleRecordsPermissions::empty(), workspace, context);
    };
    let mut main = compute_permission_union(&main_roles);
    main.relation_hop_enabled = workspace.relation_hop_enabled();
    if limiting_roles.is_empty() {
        return attach_company_access(main, workspace, context);
    }
    let limiting_permissions = limiting_roles
        .into_iter()
        .cloned()
        .map(to_limiting_role_records_permissions)
        .collect::<Vec<_>>();
    let limiting =
        compute_permission_intersection(&limiting_permissions.iter().collect::<Vec<_>>());
    let mut permissions = compute_permission_intersection(&[&main, &limiting]);
    permissions.relation_hop_enabled = main.relation_hop_enabled;
    attach_company_access(permissions, workspace, context)
}

pub fn records_permissions_for_application_role(
    workspace: &WorkspacePermissionSet,
    context: &PermissionsContext,
    objects: &[FlatObjectMetadata],
    fields: &[FlatFieldMetadata],
) -> RoleRecordsPermissions {
    let Some(application_id) = context.application_id else {
        return RoleRecordsPermissions::empty();
    };
    let Some(role_definitions) = context
        .main_role_ids
        .iter()
        .map(|role_id| workspace.role_definition(*role_id))
        .collect::<Option<Vec<&RoleDefinition>>>()
    else {
        return RoleRecordsPermissions::empty();
    };
    let computed = role_definitions
        .iter()
        .map(|role| {
            compute_role_records_permissions(role, objects, fields, false, Some(application_id))
        })
        .collect::<Vec<_>>();
    let mut permissions = compute_permission_union(&computed.iter().collect::<Vec<_>>());
    permissions.relation_hop_enabled = workspace.relation_hop_enabled();
    attach_company_access(permissions, workspace, context)
}

fn cached_role_permissions<'a>(
    workspace: &'a WorkspacePermissionSet,
    role_ids: &[Uuid],
) -> Option<Vec<&'a RoleRecordsPermissions>> {
    role_ids
        .iter()
        .map(|role_id| workspace.role(*role_id))
        .collect()
}

fn attach_company_access(
    mut permissions: RoleRecordsPermissions,
    workspace: &WorkspacePermissionSet,
    context: &PermissionsContext,
) -> RoleRecordsPermissions {
    let Some(company_object_id) = workspace.company_object_id else {
        return permissions;
    };
    let main_role_ids = context.main_role_ids.clone();
    let role_permissions = main_role_ids
        .iter()
        .filter_map(|role_id| workspace.role(*role_id))
        .filter_map(|role| role.object(company_object_id).cloned())
        .collect();
    permissions.company_access = Some(CompanyAccessStrategy {
        workspace_id: context.workspace_id.unwrap_or_default(),
        company_object_id,
        principal_kind: context.principal_kind,
        workspace_member_id: context.workspace_member_id,
        role_permissions,
        enabled: workspace
            .feature_flags
            .get("IS_ACCESS_GROUPS_ENABLED")
            .copied()
            .unwrap_or(false),
        relation_hop_enabled: workspace.relation_hop_enabled(),
        overlays_enabled: workspace
            .feature_flags
            .get("IS_PRIVATE_RECORDS_ENABLED")
            .copied()
            .unwrap_or(false)
            || workspace
                .feature_flags
                .get("IS_RECORD_LEVEL_SHARING_ENABLED")
                .copied()
                .unwrap_or(false),
        limiting_roles: !context.limiting_role_ids.is_empty(),
    });
    permissions
}

pub fn webhook_role_records_permissions(
    workspace: &WorkspacePermissionSet,
    workspace_id: Uuid,
    role_id: Uuid,
) -> Option<RoleRecordsPermissions> {
    let mut permissions = workspace.role(role_id).cloned()?;
    let relation_hop_enabled = workspace.relation_hop_enabled();
    permissions.relation_hop_enabled = relation_hop_enabled;
    let Some(company_object_id) = workspace.company_object_id else {
        return Some(permissions);
    };
    permissions.company_access = Some(CompanyAccessStrategy {
        workspace_id,
        company_object_id,
        principal_kind: PermissionPrincipalKind::Webhook,
        workspace_member_id: None,
        role_permissions: permissions
            .object(company_object_id)
            .cloned()
            .map(|object| vec![object])
            .unwrap_or_default(),
        enabled: workspace
            .feature_flags
            .get("IS_ACCESS_GROUPS_ENABLED")
            .copied()
            .unwrap_or(false),
        relation_hop_enabled,
        overlays_enabled: workspace
            .feature_flags
            .get("IS_PRIVATE_RECORDS_ENABLED")
            .copied()
            .unwrap_or(false)
            || workspace
                .feature_flags
                .get("IS_RECORD_LEVEL_SHARING_ENABLED")
                .copied()
                .unwrap_or(false),
        limiting_roles: false,
    });
    Some(permissions)
}

fn to_limiting_role_records_permissions(
    mut permissions: RoleRecordsPermissions,
) -> RoleRecordsPermissions {
    for object in permissions.objects.values_mut() {
        object.row_level_records_permissions = None;
    }
    refresh_can_read_some_records(&mut permissions);
    permissions
}

fn refresh_can_read_some_records(permissions: &mut RoleRecordsPermissions) {
    for object in permissions.objects.values_mut() {
        object.can_read_some_records =
            object.can_access_some_records(ObjectRecordsOperationType::Read);
    }
    permissions.can_read_some_records = permissions
        .objects
        .values()
        .any(ObjectRecordsPermissions::can_read_some_records);
}

fn dedup_preserving_order(values: &mut Vec<String>) {
    let mut seen = HashSet::new();
    values.retain(|value| seen.insert(value.clone()));
}

#[cfg(test)]
mod tests {
    use super::super::error::PermissionErrorCode;
    use super::super::model::FieldPermissionDefinition;
    use super::super::model::ObjectPermissionDefinition;
    use super::super::model::PermissionPrincipalKind;
    use super::super::model::RecordsAccessSource;
    use super::super::model::RowLevelPermissionPredicateDefinition;
    use super::super::model::RowLevelPermissionPredicateGroupDefinition;
    use super::super::model::RowLevelPermissionRuleDefinition;
    use super::super::validate::assert_operation_allowed;
    use super::*;
    use serde_json::json;

    fn object(id: Uuid, name: &str, is_system: bool) -> FlatObjectMetadata {
        FlatObjectMetadata {
            id,
            name_singular: name.to_string(),
            name_plural: format!("{name}s"),
            is_system,
            ..Default::default()
        }
    }

    fn rule_definition(
        id: Uuid,
        object_id: Uuid,
        can_read_records: bool,
        can_update_records: bool,
    ) -> RowLevelPermissionRuleDefinition {
        RowLevelPermissionRuleDefinition {
            id,
            object_metadata_id: object_id,
            can_create_records: false,
            can_read_records,
            can_update_records,
            can_soft_delete_records: false,
            can_destroy_records: false,
        }
    }

    fn predicate_definition(
        id: Uuid,
        object_id: Uuid,
        role_id: Uuid,
        rule_id: Uuid,
        group_id: Option<Uuid>,
        position: Option<f64>,
    ) -> RowLevelPermissionPredicateDefinition {
        RowLevelPermissionPredicateDefinition {
            id,
            field_metadata_id: Uuid::new_v4(),
            relation_field_metadata_id: None,
            object_metadata_id: object_id,
            operand: "IS".to_string(),
            sub_field_name: None,
            workspace_member_field_metadata_id: None,
            workspace_member_sub_field_name: None,
            workspace_member_relation_field_metadata_id: None,
            row_level_permission_predicate_group_id: group_id,
            position_in_row_level_permission_predicate_group: position,
            role_id,
            value: Some(json!("active")),
            row_level_permission_rule_id: Some(rule_id),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn predicate_group_definition(
        id: Uuid,
        object_id: Uuid,
        role_id: Uuid,
        rule_id: Uuid,
        parent_id: Option<Uuid>,
        logical_operator: &str,
        position: f64,
        can_update_records: bool,
    ) -> RowLevelPermissionPredicateGroupDefinition {
        RowLevelPermissionPredicateGroupDefinition {
            id,
            parent_row_level_permission_predicate_group_id: parent_id,
            logical_operator: logical_operator.to_string(),
            position_in_row_level_permission_predicate_group: Some(position),
            can_read_records: true,
            can_update_records,
            can_soft_delete_records: false,
            can_destroy_records: false,
            role_id,
            object_metadata_id: object_id,
            row_level_permission_rule_id: Some(rule_id),
        }
    }

    fn role_with_read_rule(role_id: Uuid, object_id: Uuid, rule_id: Uuid) -> RoleDefinition {
        let mut role = RoleDefinition::empty(role_id);
        role.row_level_permission_rules
            .push(rule_definition(rule_id, object_id, true, false));
        role.row_level_permission_predicates
            .push(predicate_definition(
                Uuid::new_v4(),
                object_id,
                role_id,
                rule_id,
                None,
                None,
            ));
        role
    }

    #[test]
    fn empty_string_predicates_keep_their_rule() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let rule_id = Uuid::new_v4();
        let mut role = role_with_read_rule(role_id, object_id, rule_id);
        role.row_level_permission_predicates[0].value = Some(json!(""));
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        let object = &permissions.objects[&object_id.to_string()];
        let rules = object
            .row_level_records_permissions
            .as_ref()
            .expect("empty-string rule remains attached");
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].predicates[0]["value"], json!(""));
        assert!(object.can_read_some_records);
    }

    #[test]
    fn mixed_groups_preserve_empty_and_non_empty_predicates() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let rule_id = Uuid::new_v4();
        let group_id = Uuid::new_v4();
        let mut role = role_with_read_rule(role_id, object_id, rule_id);
        let mut invalid = role.row_level_permission_predicates[0].clone();
        invalid.row_level_permission_predicate_group_id = Some(group_id);
        invalid.position_in_row_level_permission_predicate_group = Some(0.0);
        invalid.value = Some(json!(""));
        let mut valid = predicate_definition(
            Uuid::new_v4(),
            object_id,
            role_id,
            rule_id,
            Some(group_id),
            Some(1.0),
        );
        valid.value = Some(json!("active"));
        role.row_level_permission_predicates = vec![invalid, valid];
        role.row_level_permission_predicate_groups
            .push(predicate_group_definition(
                group_id, object_id, role_id, rule_id, None, "OR", 0.0, false,
            ));
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        let rules = permissions.objects[&object_id.to_string()]
            .row_level_records_permissions
            .as_ref()
            .expect("mixed rule remains attached");
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].predicates.len(), 2);
    }

    #[test]
    fn member_substitution_rules_are_not_dropped_for_null_literals() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let rule_id = Uuid::new_v4();
        let mut role = role_with_read_rule(role_id, object_id, rule_id);
        role.row_level_permission_predicates[0].workspace_member_field_metadata_id =
            Some(Uuid::new_v4());
        role.row_level_permission_predicates[0].value = None;
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        assert!(permissions.objects[&object_id.to_string()]
            .row_level_records_permissions
            .is_some());
    }

    #[test]
    fn system_objects_default_to_read_write_for_a_member() {
        let object_id = Uuid::new_v4();
        let role = RoleDefinition::empty(Uuid::new_v4());
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "custom", true)],
            &[],
            false,
            None,
        );
        let object = &permissions.objects[&object_id.to_string()];
        assert!(object.can_read_all_records);
        assert!(object.can_update_all_records);
        assert!(object.can_create_all_records);
    }

    #[test]
    fn non_system_objects_default_to_denied_for_a_member() {
        let object_id = Uuid::new_v4();
        let role = RoleDefinition::empty(Uuid::new_v4());
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        let object = &permissions.objects[&object_id.to_string()];
        assert!(!object.can_read_all_records);
        assert!(!object.can_update_all_records);
        assert!(!object.can_read_some_records);
    }

    #[test]
    fn object_override_denies_even_an_admin_role() {
        let object_id = Uuid::new_v4();
        let mut role = RoleDefinition::empty(Uuid::new_v4());
        role.can_read_all_object_records = true;
        role.object_permissions.insert(
            object_id,
            super::super::model::ObjectPermissionDefinition {
                object_metadata_id: object_id,
                can_read_object_records: Some(false),
                can_update_object_records: None,
                can_soft_delete_object_records: None,
                can_destroy_object_records: None,
                can_create_object_records: None,
            },
        );
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        assert!(!permissions.objects[&object_id.to_string()].can_read_all_records);
    }

    #[test]
    fn workspace_members_are_readable_but_writes_require_the_flag() {
        let object_id = Uuid::new_v4();
        let role = RoleDefinition::empty(Uuid::new_v4());
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "workspaceMember", false)],
            &[],
            false,
            None,
        );
        let object = &permissions.objects[&object_id.to_string()];
        assert!(object.can_read_all_records);
        assert!(!object.can_update_all_records);
    }

    #[test]
    fn workflow_runs_follow_the_workflows_flag() {
        let object_id = Uuid::new_v4();
        let mut role = RoleDefinition::empty(Uuid::new_v4());
        role.permission_flags.insert("WORKFLOWS".to_string());
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "workflowRun", false)],
            &[],
            false,
            None,
        );
        assert!(permissions.objects[&object_id.to_string()].can_read_all_records);
        assert!(permissions.objects[&object_id.to_string()].can_destroy_all_records);
    }

    #[test]
    fn union_grants_when_any_role_grants_and_unions_field_masks() {
        let object_id = Uuid::new_v4();
        let first_field = Uuid::new_v4();
        let second_field = Uuid::new_v4();
        let first = RoleRecordsPermissions {
            can_read_all_records: true,
            objects: [(
                object_id.to_string(),
                ObjectRecordsPermissions {
                    can_read_all_records: true,
                    unreadable_fields: vec![first_field.to_string()],
                    ..Default::default()
                },
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        let second = RoleRecordsPermissions {
            objects: [(
                object_id.to_string(),
                ObjectRecordsPermissions {
                    unreadable_fields: vec![second_field.to_string()],
                    ..Default::default()
                },
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        let union = compute_permission_union(&[&first, &second]);
        assert!(union.can_read_all_records);
        assert_eq!(
            union.objects[&object_id.to_string()]
                .unreadable_fields
                .len(),
            2
        );
    }

    #[test]
    fn intersection_requires_every_limiting_role_to_grant() {
        let object_id = Uuid::new_v4();
        let first = RoleRecordsPermissions {
            can_read_all_records: true,
            can_update_all_records: false,
            can_soft_delete_all_records: false,
            can_destroy_all_records: false,
            objects: [(
                object_id.to_string(),
                ObjectRecordsPermissions {
                    can_read_all_records: true,
                    can_read_some_records: true,
                    ..Default::default()
                },
            )]
            .into_iter()
            .collect(),
            can_read_some_records: true,
            ..Default::default()
        };
        let second = RoleRecordsPermissions::empty();
        let intersection = compute_permission_intersection(&[&first, &second]);
        assert!(!intersection.can_read_all_records);
        assert!(intersection.objects.is_empty());
    }

    #[test]
    fn disabled_object_actions_override_role_flags() {
        let object_id = Uuid::new_v4();
        let mut role = RoleDefinition::empty(Uuid::new_v4());
        role.can_read_all_object_records = true;
        let objects = vec![FlatObjectMetadata {
            id: object_id,
            name_singular: "person".to_string(),
            name_plural: "people".to_string(),
            disabled_object_permission_actions: Some(json!(["canReadObjectRecords"])),
            ..Default::default()
        }];
        let permissions = compute_role_records_permissions(&role, &objects, &[], false, None);
        assert!(!permissions.objects[&object_id.to_string()].can_read_all_records);
        assert!(!permissions.objects[&object_id.to_string()].can_read_some_records);
    }

    #[test]
    fn rule_predicate_groups_preserve_the_upstream_and_or_json_shape() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let rule_id = Uuid::new_v4();
        let root_group_id = Uuid::new_v4();
        let child_group_id = Uuid::new_v4();
        let root_predicate =
            predicate_definition(Uuid::new_v4(), object_id, role_id, rule_id, None, None);
        let child_predicate = predicate_definition(
            Uuid::new_v4(),
            object_id,
            role_id,
            rule_id,
            Some(child_group_id),
            Some(1.0),
        );
        let root_group = predicate_group_definition(
            root_group_id,
            object_id,
            role_id,
            rule_id,
            None,
            "AND",
            0.0,
            true,
        );
        let child_group = predicate_group_definition(
            child_group_id,
            object_id,
            role_id,
            rule_id,
            Some(root_group_id),
            "OR",
            0.0,
            false,
        );
        let mut role = RoleDefinition::empty(role_id);
        role.row_level_permission_rules
            .push(rule_definition(rule_id, object_id, true, true));
        role.row_level_permission_predicates
            .extend([root_predicate.clone(), child_predicate.clone()]);
        role.row_level_permission_predicate_groups
            .extend([root_group.clone(), child_group.clone()]);
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        let object = &permissions.objects[&object_id.to_string()];
        assert!(object.can_read_some_records);
        let actual = serde_json::to_value(
            object
                .row_level_records_permissions
                .as_ref()
                .unwrap()
                .first()
                .unwrap(),
        )
        .unwrap();
        let expected = json!({
            "ruleId": rule_id,
            "canCreateRecords": false,
            "canReadRecords": true,
            "canUpdateRecords": true,
            "canSoftDeleteRecords": false,
            "canDestroyRecords": false,
            "predicates": [
                {
                    "id": root_predicate.id,
                    "fieldMetadataId": root_predicate.field_metadata_id,
                    "relationFieldMetadataId": null,
                    "objectMetadataId": object_id,
                    "operand": "IS",
                    "subFieldName": null,
                    "workspaceMemberFieldMetadataId": null,
                    "workspaceMemberSubFieldName": null,
                    "workspaceMemberRelationFieldMetadataId": null,
                    "rowLevelPermissionPredicateGroupId": null,
                    "positionInRowLevelPermissionPredicateGroup": null,
                    "roleId": role_id,
                    "value": "active",
                    "rowLevelPermissionRuleId": rule_id
                },
                {
                    "id": child_predicate.id,
                    "fieldMetadataId": child_predicate.field_metadata_id,
                    "relationFieldMetadataId": null,
                    "objectMetadataId": object_id,
                    "operand": "IS",
                    "subFieldName": null,
                    "workspaceMemberFieldMetadataId": null,
                    "workspaceMemberSubFieldName": null,
                    "workspaceMemberRelationFieldMetadataId": null,
                    "rowLevelPermissionPredicateGroupId": child_group_id,
                    "positionInRowLevelPermissionPredicateGroup": 1.0,
                    "roleId": role_id,
                    "value": "active",
                    "rowLevelPermissionRuleId": rule_id
                }
            ],
            "predicateGroups": [
                {
                    "id": root_group.id,
                    "parentRowLevelPermissionPredicateGroupId": null,
                    "logicalOperator": "AND",
                    "positionInRowLevelPermissionPredicateGroup": 0.0,
                    "canReadRecords": true,
                    "canUpdateRecords": true,
                    "canSoftDeleteRecords": false,
                    "canDestroyRecords": false,
                    "roleId": role_id,
                    "objectMetadataId": object_id,
                    "rowLevelPermissionRuleId": rule_id
                },
                {
                    "id": child_group.id,
                    "parentRowLevelPermissionPredicateGroupId": root_group_id,
                    "logicalOperator": "OR",
                    "positionInRowLevelPermissionPredicateGroup": 0.0,
                    "canReadRecords": true,
                    "canUpdateRecords": false,
                    "canSoftDeleteRecords": false,
                    "canDestroyRecords": false,
                    "roleId": role_id,
                    "objectMetadataId": object_id,
                    "rowLevelPermissionRuleId": rule_id
                }
            ],
            "unreadableFields": [],
            "uneditableFields": []
        });
        assert_eq!(actual, expected);
    }

    #[test]
    fn main_role_union_concatenates_rules_without_reordering() {
        let object_id = Uuid::new_v4();
        let first_rule_id = Uuid::parse_str("00000000-0000-0000-0000-000000000002").unwrap();
        let second_rule_id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let first_role = role_with_read_rule(Uuid::new_v4(), object_id, first_rule_id);
        let second_role = role_with_read_rule(Uuid::new_v4(), object_id, second_rule_id);
        let first = compute_role_records_permissions(
            &first_role,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        let second = compute_role_records_permissions(
            &second_role,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        let union = compute_permission_union(&[&first, &second]);
        let object = &union.objects[&object_id.to_string()];
        let rule_ids = object
            .row_level_records_permissions
            .as_ref()
            .unwrap()
            .iter()
            .map(|rule| rule.rule_id.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            rule_ids,
            vec![first_rule_id.to_string(), second_rule_id.to_string()]
        );
        assert!(object.can_read_some_records);
        assert!(union.can_read_some_records);
    }

    #[test]
    fn limiting_roles_discard_rules_and_gate_main_rules_by_object_access() {
        let object_id = Uuid::new_v4();
        let main_role_id = Uuid::new_v4();
        let limiting_role_id = Uuid::new_v4();
        let main_rule_id = Uuid::new_v4();
        let limiting_rule_id = Uuid::new_v4();
        let rule_field_id = Uuid::new_v4();
        let mut main_definition = role_with_read_rule(main_role_id, object_id, main_rule_id);
        main_definition.row_level_permission_rules[0].can_update_records = true;
        main_definition
            .field_permissions
            .push(FieldPermissionDefinition {
                object_metadata_id: object_id,
                field_metadata_id: rule_field_id,
                can_read_field_value: Some(false),
                can_update_field_value: None,
                row_level_permission_rule_id: Some(main_rule_id),
            });
        let main = compute_role_records_permissions(
            &main_definition,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        let mut limiting_definition = RoleDefinition::empty(limiting_role_id);
        limiting_definition.can_read_all_object_records = false;
        limiting_definition.can_update_all_object_records = true;
        limiting_definition.object_permissions.insert(
            object_id,
            super::super::model::ObjectPermissionDefinition {
                object_metadata_id: object_id,
                can_read_object_records: Some(true),
                can_update_object_records: Some(false),
                can_soft_delete_object_records: None,
                can_destroy_object_records: None,
                can_create_object_records: None,
            },
        );
        limiting_definition
            .row_level_permission_rules
            .push(rule_definition(limiting_rule_id, object_id, true, false));
        limiting_definition
            .row_level_permission_predicates
            .push(predicate_definition(
                Uuid::new_v4(),
                object_id,
                limiting_role_id,
                limiting_rule_id,
                None,
                None,
            ));
        let limiting = compute_role_records_permissions(
            &limiting_definition,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        let workspace = WorkspacePermissionSet {
            roles: [(main_role_id, main), (limiting_role_id, limiting)]
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let context = PermissionsContext {
            workspace_id: None,
            principal_kind: PermissionPrincipalKind::WorkspaceMember,
            user_id: None,
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            agent_id: None,
            application_id: None,
            main_role_ids: vec![main_role_id],
            limiting_role_ids: vec![limiting_role_id],
            is_system: false,
        };
        let permissions = compute_context_records_permissions(&workspace, &context);
        let object = &permissions.objects[&object_id.to_string()];
        let rules = object.row_level_records_permissions.as_ref().unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].rule_id, main_rule_id.to_string());
        assert!(rules[0].can_read_records);
        assert!(!rules[0].can_update_records);
        assert_eq!(rules[0].unreadable_fields, vec![rule_field_id.to_string()]);
        assert!(!object.can_read_all_records);
        assert!(!object.can_update_all_records);
        assert!(object.can_read_some_records);
        assert!(permissions.can_read_some_records);
    }

    #[test]
    fn rules_without_predicates_are_omitted() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let rule_id = Uuid::new_v4();
        let mut role = RoleDefinition::empty(role_id);
        role.row_level_permission_rules
            .push(rule_definition(rule_id, object_id, true, true));
        role.row_level_permission_predicate_groups
            .push(predicate_group_definition(
                Uuid::new_v4(),
                object_id,
                role_id,
                rule_id,
                None,
                "AND",
                0.0,
                true,
            ));
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "person", false)],
            &[],
            false,
            None,
        );
        let object = &permissions.objects[&object_id.to_string()];
        assert!(object.row_level_records_permissions.is_none());
        assert!(!object.can_read_some_records);
        assert!(!permissions.can_read_some_records);
    }

    #[test]
    fn rule_field_permissions_create_rule_specific_masks() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let rule_id = Uuid::new_v4();
        let role_field_id = Uuid::new_v4();
        let label_field_id = Uuid::new_v4();
        let update_only_field_id = Uuid::new_v4();
        let mut role = role_with_read_rule(role_id, object_id, rule_id);
        role.field_permissions.extend([
            FieldPermissionDefinition {
                object_metadata_id: object_id,
                field_metadata_id: role_field_id,
                can_read_field_value: Some(false),
                can_update_field_value: None,
                row_level_permission_rule_id: None,
            },
            FieldPermissionDefinition {
                object_metadata_id: object_id,
                field_metadata_id: label_field_id,
                can_read_field_value: Some(false),
                can_update_field_value: None,
                row_level_permission_rule_id: Some(rule_id),
            },
            FieldPermissionDefinition {
                object_metadata_id: object_id,
                field_metadata_id: update_only_field_id,
                can_read_field_value: None,
                can_update_field_value: Some(false),
                row_level_permission_rule_id: Some(rule_id),
            },
        ]);
        let object_metadata = FlatObjectMetadata {
            label_identifier_field_metadata_id: Some(label_field_id),
            ..object(object_id, "person", false)
        };
        let permissions =
            compute_role_records_permissions(&role, &[object_metadata], &[], false, None);
        let object = &permissions.objects[&object_id.to_string()];
        assert_eq!(object.unreadable_fields, vec![role_field_id.to_string()]);
        assert_eq!(object.uneditable_fields, vec![role_field_id.to_string()]);
        let rule = object
            .row_level_records_permissions
            .as_ref()
            .unwrap()
            .first()
            .unwrap();
        assert_eq!(rule.unreadable_fields, vec![label_field_id.to_string()]);
        assert_eq!(
            rule.uneditable_fields,
            vec![label_field_id.to_string(), update_only_field_id.to_string()]
        );
    }

    fn context_with_roles(
        main_role_ids: Vec<Uuid>,
        limiting_role_ids: Vec<Uuid>,
    ) -> PermissionsContext {
        PermissionsContext {
            workspace_id: Some(Uuid::new_v4()),
            principal_kind: PermissionPrincipalKind::WorkspaceMember,
            user_id: None,
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            agent_id: None,
            application_id: None,
            main_role_ids,
            limiting_role_ids,
            is_system: false,
        }
    }

    #[test]
    fn an_all_records_main_role_reads_the_collection_unfiltered_despite_a_rule() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let mut definition = role_with_read_rule(role_id, object_id, Uuid::new_v4());
        definition.can_read_all_object_records = true;
        let permissions = compute_role_records_permissions(
            &definition,
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        let object = permissions.object(object_id).expect("company entry");
        assert_eq!(
            object.access_source(ObjectRecordsOperationType::Read),
            RecordsAccessSource::AllRecords
        );
        assert!(object.operation_allowed(ObjectRecordsOperationType::Read));
    }

    #[test]
    fn a_criteria_only_main_role_without_limiting_roles_keeps_the_filter() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let definition = role_with_read_rule(role_id, object_id, Uuid::new_v4());
        let permissions = compute_role_records_permissions(
            &definition,
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        assert_eq!(
            permissions
                .object(object_id)
                .expect("company entry")
                .access_source(ObjectRecordsOperationType::Read),
            RecordsAccessSource::Criteria
        );
        assert!(assert_operation_allowed(
            &permissions,
            object_id,
            ObjectRecordsOperationType::Read
        )
        .is_ok());
    }

    #[test]
    fn criteria_rules_survive_the_all_records_boolean() {
        let object_id = Uuid::new_v4();
        let mut role = role_with_read_rule(Uuid::new_v4(), object_id, Uuid::new_v4());
        role.can_read_all_object_records = true;
        let permissions = compute_role_records_permissions(
            &role,
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        let object_permissions = permissions.object(object_id).expect("company entry");
        assert_eq!(
            object_permissions
                .row_level_records_permissions
                .as_ref()
                .map(Vec::len),
            Some(1)
        );
        assert_eq!(
            object_permissions.access_source(ObjectRecordsOperationType::Read),
            RecordsAccessSource::AllRecords
        );
    }

    #[test]
    fn a_criteria_only_limiting_role_denies_the_whole_collection_read() {
        let object_id = Uuid::new_v4();
        let main_role_id = Uuid::new_v4();
        let limiting_role_id = Uuid::new_v4();
        let mut main_definition = role_with_read_rule(main_role_id, object_id, Uuid::new_v4());
        main_definition.can_read_all_object_records = true;
        let limiting_definition = role_with_read_rule(limiting_role_id, object_id, Uuid::new_v4());
        let workspace = WorkspacePermissionSet {
            roles: [
                (
                    main_role_id,
                    compute_role_records_permissions(
                        &main_definition,
                        &[object(object_id, "company", false)],
                        &[],
                        false,
                        None,
                    ),
                ),
                (
                    limiting_role_id,
                    compute_role_records_permissions(
                        &limiting_definition,
                        &[object(object_id, "company", false)],
                        &[],
                        false,
                        None,
                    ),
                ),
            ]
            .into_iter()
            .collect(),
            ..Default::default()
        };
        let context = context_with_roles(vec![main_role_id], vec![limiting_role_id]);
        let permissions = compute_context_records_permissions(&workspace, &context);
        assert_eq!(
            permissions
                .object(object_id)
                .expect("company entry")
                .access_source(ObjectRecordsOperationType::Read),
            RecordsAccessSource::Denied
        );
        let error =
            assert_operation_allowed(&permissions, object_id, ObjectRecordsOperationType::Read)
                .expect_err("limiting role narrows the collection read away");
        assert_eq!(
            error.message,
            "Entity performing the request does not have permission"
        );
    }

    fn role_with_object_read_grant(role_id: Uuid, object_id: Uuid) -> RoleDefinition {
        let mut role = RoleDefinition::empty(role_id);
        role.can_read_all_object_records = true;
        role.object_permissions.insert(
            object_id,
            ObjectPermissionDefinition {
                object_metadata_id: object_id,
                can_read_object_records: Some(true),
                can_update_object_records: None,
                can_soft_delete_object_records: None,
                can_destroy_object_records: None,
                can_create_object_records: None,
            },
        );
        role
    }

    fn criteria_limiting_role(role_id: Uuid, object_id: Uuid, rule_id: Uuid) -> RoleDefinition {
        let mut role = role_with_read_rule(role_id, object_id, rule_id);
        role.can_read_all_object_records = false;
        role.object_permissions.insert(
            object_id,
            ObjectPermissionDefinition {
                object_metadata_id: object_id,
                can_read_object_records: Some(false),
                can_update_object_records: None,
                can_soft_delete_object_records: None,
                can_destroy_object_records: None,
                can_create_object_records: None,
            },
        );
        role
    }

    fn workspace_with_roles(roles: Vec<(Uuid, RoleRecordsPermissions)>) -> WorkspacePermissionSet {
        WorkspacePermissionSet {
            roles: roles.into_iter().collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_criteria_limiting_role_denies_the_whole_object_read() {
        let object_id = Uuid::new_v4();
        let main_role_id = Uuid::new_v4();
        let limiting_role_id = Uuid::new_v4();
        let limiting_rule_id = Uuid::new_v4();
        let main = compute_role_records_permissions(
            &role_with_object_read_grant(main_role_id, object_id),
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        let limiting = compute_role_records_permissions(
            &criteria_limiting_role(limiting_role_id, object_id, limiting_rule_id),
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        let workspace =
            workspace_with_roles(vec![(main_role_id, main), (limiting_role_id, limiting)]);
        let permissions = compute_context_records_permissions(
            &workspace,
            &context_with_roles(vec![main_role_id], vec![limiting_role_id]),
        );
        let object = permissions.object(object_id).expect("company entry");
        assert!(!object.can_read_all_records);
        assert!(!object.can_read_some_records());
        assert!(!permissions.can_read_some_records);
        let error =
            assert_operation_allowed(&permissions, object_id, ObjectRecordsOperationType::Read)
                .expect_err("criteria limiting role denies the read");
        assert_eq!(error.code, PermissionErrorCode::PermissionDenied);
        assert_eq!(
            error.message,
            "Entity performing the request does not have permission"
        );
    }

    #[test]
    fn an_all_records_limiting_role_leaves_the_read_unfiltered() {
        let object_id = Uuid::new_v4();
        let main_role_id = Uuid::new_v4();
        let limiting_role_id = Uuid::new_v4();
        let limiting_rule_id = Uuid::new_v4();
        let main = compute_role_records_permissions(
            &role_with_object_read_grant(main_role_id, object_id),
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        let mut limiting_definition =
            criteria_limiting_role(limiting_role_id, object_id, limiting_rule_id);
        limiting_definition.can_read_all_object_records = true;
        limiting_definition
            .object_permissions
            .get_mut(&object_id)
            .expect("company object permission")
            .can_read_object_records = Some(true);
        let limiting = compute_role_records_permissions(
            &limiting_definition,
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        let workspace =
            workspace_with_roles(vec![(main_role_id, main), (limiting_role_id, limiting)]);
        let permissions = compute_context_records_permissions(
            &workspace,
            &context_with_roles(vec![main_role_id], vec![limiting_role_id]),
        );
        let object = permissions.object(object_id).expect("company entry");
        assert!(object.can_read_all_records);
        assert!(object.can_read_some_records());
        assert!(permissions.can_read_some_records);
        assert!(assert_operation_allowed(
            &permissions,
            object_id,
            ObjectRecordsOperationType::Read
        )
        .is_ok());
    }

    #[test]
    fn a_missing_main_role_denies_every_object() {
        let object_id = Uuid::new_v4();
        let unknown_role_id = Uuid::new_v4();
        let workspace = workspace_with_roles(vec![]);
        let permissions = compute_context_records_permissions(
            &workspace,
            &context_with_roles(vec![unknown_role_id], vec![]),
        );
        assert!(permissions.objects.is_empty());
        assert!(!permissions.can_read_some_records);
        let error =
            assert_operation_allowed(&permissions, object_id, ObjectRecordsOperationType::Read)
                .expect_err("a missing main role denies the read");
        assert_eq!(error.code, PermissionErrorCode::PermissionDenied);
        assert_eq!(
            error.message,
            "Entity performing the request does not have permission"
        );
    }

    #[test]
    fn a_missing_limiting_role_denies_even_alongside_an_all_records_main_role() {
        let object_id = Uuid::new_v4();
        let main_role_id = Uuid::new_v4();
        let unknown_role_id = Uuid::new_v4();
        let main = compute_role_records_permissions(
            &role_with_object_read_grant(main_role_id, object_id),
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        let workspace = workspace_with_roles(vec![(main_role_id, main)]);
        let permissions = compute_context_records_permissions(
            &workspace,
            &context_with_roles(vec![main_role_id], vec![unknown_role_id]),
        );
        assert!(permissions.objects.is_empty());
        assert!(!permissions.can_read_some_records);
    }

    #[test]
    fn a_limiting_role_without_the_object_entry_denies_the_read() {
        let object_id = Uuid::new_v4();
        let main_role_id = Uuid::new_v4();
        let limiting_role_id = Uuid::new_v4();
        let main = compute_role_records_permissions(
            &role_with_object_read_grant(main_role_id, object_id),
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        let workspace = workspace_with_roles(vec![
            (main_role_id, main),
            (
                limiting_role_id,
                RoleRecordsPermissions {
                    can_read_all_records: false,
                    ..Default::default()
                },
            ),
        ]);
        let permissions = compute_context_records_permissions(
            &workspace,
            &context_with_roles(vec![main_role_id], vec![limiting_role_id]),
        );
        assert!(!permissions
            .object(object_id)
            .is_some_and(|object| object.can_read_some_records()));
    }

    fn criteria_probe_role(
        role_id: Uuid,
        object_id: Uuid,
        rule_id: Uuid,
        can_read_records: bool,
    ) -> RoleDefinition {
        let mut role = role_with_read_rule(role_id, object_id, rule_id);
        role.can_read_all_object_records = true;
        role.row_level_permission_rules[0].can_read_records = can_read_records;
        role.object_permissions.insert(
            object_id,
            ObjectPermissionDefinition {
                object_metadata_id: object_id,
                can_read_object_records: Some(false),
                can_update_object_records: Some(false),
                can_soft_delete_object_records: Some(false),
                can_destroy_object_records: Some(false),
                can_create_object_records: Some(false),
            },
        );
        role
    }

    fn criteria_probe_permissions(
        role_id: Uuid,
        object_id: Uuid,
        rule_id: Uuid,
        can_read_records: bool,
    ) -> RoleRecordsPermissions {
        let permissions = compute_role_records_permissions(
            &criteria_probe_role(role_id, object_id, rule_id, can_read_records),
            &[object(object_id, "company", false)],
            &[],
            false,
            None,
        );
        compute_context_records_permissions(
            &workspace_with_roles(vec![(role_id, permissions)]),
            &context_with_roles(vec![role_id], vec![]),
        )
    }

    #[test]
    fn a_criteria_rule_keeps_the_company_read_allowed_and_filtered() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let rule_id = Uuid::new_v4();
        let permissions = criteria_probe_permissions(role_id, object_id, rule_id, true);
        let object = permissions
            .object(object_id)
            .expect("company entry with criteria");
        assert!(!object.can_read_all_records);
        assert_eq!(
            object
                .row_level_records_permissions
                .as_ref()
                .expect("criteria attached")
                .len(),
            1
        );
        assert!(object.can_read_some_records());
        assert!(matches!(
            assert_operation_allowed(&permissions, object_id, ObjectRecordsOperationType::Read),
            Ok(())
        ));
    }

    #[test]
    fn the_same_role_without_a_readable_rule_denies_the_company_read() {
        let object_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let rule_id = Uuid::new_v4();
        let permissions = criteria_probe_permissions(role_id, object_id, rule_id, false);
        let object = permissions
            .object(object_id)
            .expect("company entry without readable criteria");
        assert!(!object.can_read_all_records);
        assert!(!object.can_read_some_records());
        let error =
            assert_operation_allowed(&permissions, object_id, ObjectRecordsOperationType::Read)
                .expect_err("the read is denied once the rule stops allowing it");
        assert_eq!(error.code, PermissionErrorCode::PermissionDenied);
        assert_eq!(
            error.message,
            "Entity performing the request does not have permission"
        );
    }
}

#[cfg(test)]
mod db_tests {
    use super::super::error::PermissionErrorCode;
    use super::super::validate::assert_operation_allowed;
    use super::*;
    use crate::auth::jwt_service::TokenType;
    use crate::auth::middleware::AuthContext;
    use crate::query::runner::test_support::DB_TEST_LOCK;

    async fn grant_company_read(
        pool: &sqlx::PgPool,
        role_id: Uuid,
        workspace_id: Uuid,
        application_id: Uuid,
        company_object_id: Uuid,
    ) {
        sqlx::query("UPDATE core.role SET \"canReadAllObjectRecords\" = true WHERE id = $1")
            .bind(role_id)
            .execute(pool)
            .await
            .expect("granting all records read");
        sqlx::query(
            "INSERT INTO core.\"objectPermission\" \
             (id, \"universalIdentifier\", \"roleId\", \"objectMetadataId\", \"workspaceId\", \"applicationId\", \
              \"canReadObjectRecords\") \
             VALUES ($1, $2, $3, $4, $5, $6, true)",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(role_id)
        .bind(company_object_id)
        .bind(workspace_id)
        .bind(application_id)
        .execute(pool)
        .await
        .expect("granting company read");
    }

    struct Member {
        user_id: Uuid,
        user_workspace_id: Uuid,
        role_target_id: Uuid,
    }

    async fn seed_member(
        pool: &sqlx::PgPool,
        workspace_id: Uuid,
        application_id: Uuid,
        role_id: Uuid,
    ) -> Member {
        let user_id = Uuid::new_v4();
        sqlx::query("INSERT INTO core.user (id, email) VALUES ($1, $2)")
            .bind(user_id)
            .bind(format!("kernel-{}@example.test", user_id.simple()))
            .execute(pool)
            .await
            .expect("inserting kernel member user");
        let user_workspace_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"userWorkspace\" (\"userId\", \"workspaceId\") \
             VALUES ($1, $2) RETURNING id",
        )
        .bind(user_id)
        .bind(workspace_id)
        .fetch_one(pool)
        .await
        .expect("inserting kernel membership");
        let role_target_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \
              \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5) RETURNING id",
        )
        .bind(workspace_id)
        .bind(role_id)
        .bind(user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .fetch_one(pool)
        .await
        .expect("inserting kernel role target");
        Member {
            user_id,
            user_workspace_id,
            role_target_id,
        }
    }

    async fn seed_foreign_role(pool: &sqlx::PgPool) -> Uuid {
        let workspace_id = Uuid::new_v4();
        let application_id = Uuid::new_v4();
        let role_id = Uuid::new_v4();
        let mut tx = pool
            .begin()
            .await
            .expect("starting foreign role transaction");
        sqlx::query(
            "INSERT INTO core.\"workspace\" \
             (id, \"displayName\", \"inviteHash\", \"activationStatus\", subdomain, \
              \"workspaceCustomApplicationId\", \"isPasswordAuthEnabled\", \"databaseSchema\") \
             VALUES ($1, 'Kernel Foreign', $2, 'PENDING_CREATION', $3, $4, true, $5)",
        )
        .bind(workspace_id)
        .bind(Uuid::new_v4())
        .bind(format!(
            "kernel-{}",
            &workspace_id.simple().to_string()[..8]
        ))
        .bind(application_id)
        .bind(nudge_core::ids::workspace_schema_name(&workspace_id))
        .execute(&mut *tx)
        .await
        .expect("inserting foreign workspace");
        sqlx::query(
            "INSERT INTO core.\"application\" \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $2, 'Kernel Foreign Application', 'LOCAL', 'INSTALLED', '', $3)",
        )
        .bind(application_id)
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .execute(&mut *tx)
        .await
        .expect("inserting foreign application");
        sqlx::query(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\", \
              \"canReadAllObjectRecords\") \
             VALUES ($1, $2, 'Kernel Foreign Role', $3, $4, true)",
        )
        .bind(role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(&mut *tx)
        .await
        .expect("inserting foreign role");
        tx.commit()
            .await
            .expect("committing foreign role transaction");
        role_id
    }

    #[tokio::test]
    async fn a_role_outside_the_cached_maps_denies_an_otherwise_readable_company() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded kernel workspace");
        let (role_id, application_id): (Uuid, Uuid) = sqlx::query_as(
            "SELECT id, \"applicationId\" FROM core.role WHERE \"workspaceId\" = $1 ORDER BY id LIMIT 1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading kernel fixture role");
        let company_object_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 AND \"nameSingular\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind("company")
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading company object metadata");
        grant_company_read(
            &seeded.state.core_pool,
            role_id,
            seeded.workspace_id,
            application_id,
            company_object_id,
        )
        .await;
        let member = seed_member(
            &seeded.state.core_pool,
            seeded.workspace_id,
            application_id,
            role_id,
        )
        .await;
        let auth = AuthContext {
            token_type: TokenType::Access,
            user_id: Some(member.user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(member.user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let readable =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &auth)
                .await
                .expect("loading readable permissions")
                .expect("readable permissions");
        assert!(readable
            .object(company_object_id)
            .is_some_and(|object| object.can_read_all_records));
        assert_operation_allowed(
            &readable,
            company_object_id,
            ObjectRecordsOperationType::Read,
        )
        .expect("company read is allowed while the role is cached");
        let foreign_role_id = seed_foreign_role(&seeded.state.core_pool).await;
        sqlx::query("UPDATE core.\"roleTarget\" SET \"roleId\" = $2 WHERE id = $1")
            .bind(member.role_target_id)
            .bind(foreign_role_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("repointing the role target outside the workspace");
        seeded
            .state
            .permission_cache
            .invalidate_workspace(seeded.workspace_id);
        let denied =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &auth)
                .await
                .expect("loading denied permissions")
                .expect("denied permissions");
        assert!(!denied.can_read_some_records);
        let error =
            assert_operation_allowed(&denied, company_object_id, ObjectRecordsOperationType::Read)
                .expect_err("a role outside the cached maps denies the read");
        assert_eq!(error.code, PermissionErrorCode::PermissionDenied);
        assert_eq!(
            error.message,
            "Entity performing the request does not have permission"
        );
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    async fn seed_granted_application(
        pool: &sqlx::PgPool,
        workspace_id: Uuid,
        company_object_id: Uuid,
    ) -> Uuid {
        let application_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.application \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \"workspaceId\") \
             VALUES ($1, $2, 'Kernel Granted Application', 'LOCAL', 'INSTALLED', '', $3)",
        )
        .bind(application_id)
        .bind(Uuid::new_v4())
        .bind(workspace_id)
        .execute(pool)
        .await
        .expect("inserting granted application");

        let requested_role_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Requested Role', $3, $4)",
        )
        .bind(requested_role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(pool)
        .await
        .expect("inserting the requested application role");

        let grant_role_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Application Role', $3, $4)",
        )
        .bind(grant_role_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .bind(workspace_id)
        .execute(pool)
        .await
        .expect("inserting the granted application role");
        grant_company_read(
            pool,
            grant_role_id,
            workspace_id,
            application_id,
            company_object_id,
        )
        .await;
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"targetApplicationId\", \"universalIdentifier\", \
              \"applicationId\") \
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(workspace_id)
        .bind(grant_role_id)
        .bind(application_id)
        .bind(Uuid::new_v4())
        .bind(application_id)
        .execute(pool)
        .await
        .expect("granting the application its role");

        sqlx::query("UPDATE core.application SET \"requestedRoleId\" = $2 WHERE id = $1")
            .bind(application_id)
            .bind(requested_role_id)
            .execute(pool)
            .await
            .expect("setting the requested role");
        application_id
    }

    fn own_name_application_auth(workspace_id: Uuid, application_id: Uuid) -> AuthContext {
        AuthContext {
            token_type: TokenType::Application,
            user_id: None,
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: Some(crate::auth::middleware::ApplicationIdentity {
                application_id,
                application_authorization_id: None,
                universal_identifier: None,
                name: None,
            }),
            is_impersonating: false,
        }
    }

    #[tokio::test]
    async fn an_own_name_application_token_reads_through_its_application_roles() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded application workspace");
        let company_object_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 AND \"nameSingular\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind("company")
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading company object metadata");
        let application_id = seed_granted_application(
            &seeded.state.core_pool,
            seeded.workspace_id,
            company_object_id,
        )
        .await;
        let auth = own_name_application_auth(seeded.workspace_id, application_id);
        let readable =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &auth)
                .await
                .expect("loading readable permissions")
                .expect("readable permissions");
        assert!(readable.can_read_all_records);
        assert!(readable
            .object(company_object_id)
            .is_some_and(|object| object.can_read_all_records));
        assert_operation_allowed(
            &readable,
            company_object_id,
            ObjectRecordsOperationType::Read,
        )
        .expect("company read is allowed through the application role");
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_user_bearing_application_token_cannot_borrow_the_application_roles() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded borrowing workspace");
        let (seeded_application_id,): (Uuid,) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading seeded custom application");
        let (seeded_role_id,): (Uuid,) =
            sqlx::query_as("SELECT id FROM core.role WHERE \"applicationId\" = $1 LIMIT 1")
                .bind(seeded_application_id)
                .fetch_one(&seeded.state.core_pool)
                .await
                .expect("loading seeded member role");
        let company_object_id: Uuid = sqlx::query_scalar(
            "SELECT id FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 AND \"nameSingular\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind("company")
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading company object metadata");
        let application_id = seed_granted_application(
            &seeded.state.core_pool,
            seeded.workspace_id,
            company_object_id,
        )
        .await;
        let member = seed_member(
            &seeded.state.core_pool,
            seeded.workspace_id,
            seeded_application_id,
            seeded_role_id,
        )
        .await;
        let auth = AuthContext {
            token_type: TokenType::Application,
            user_id: Some(member.user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(member.user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: Some(crate::auth::middleware::ApplicationIdentity {
                application_id,
                application_authorization_id: None,
                universal_identifier: None,
                name: None,
            }),
            is_impersonating: false,
        };
        let denied =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &auth)
                .await
                .expect("loading denied permissions")
                .expect("denied permissions");
        assert!(!denied.can_read_all_records);
        assert!(!denied.can_update_all_records);
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_user_context_application_token_intersects_its_oauth_role_with_the_member_roles() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded intersection workspace");
        let (seeded_application_id,): (Uuid,) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading seeded custom application");

        let broad_role_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\", \
              \"canReadAllObjectRecords\", \"canUpdateAllObjectRecords\") \
             VALUES ($1, $2, 'Broad Role', $3, $4, true, true) RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(seeded_application_id)
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("inserting the broad member role");

        let narrow_role_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Narrow OAuth Role', $3, $4) RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(seeded_application_id)
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("inserting the narrow oauth role");

        let oauth_application_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.application \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \
             \"workspaceId\", \"requestedRoleId\") \
             VALUES ($1, $2, 'Narrow OAuth Application', 'oauth-only', 'INSTALLED', '', $3, $4)",
        )
        .bind(oauth_application_id)
        .bind(Uuid::new_v4())
        .bind(seeded.workspace_id)
        .bind(narrow_role_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting the oauth-only application");

        let member = seed_member(
            &seeded.state.core_pool,
            seeded.workspace_id,
            seeded_application_id,
            broad_role_id,
        )
        .await;

        let member_auth = AuthContext {
            token_type: TokenType::Access,
            user_id: Some(member.user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(member.user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let member_only =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &member_auth)
                .await
                .expect("loading member permissions")
                .expect("member permissions");
        assert!(member_only.can_read_all_records);
        assert!(member_only.can_update_all_records);

        let application_auth = AuthContext {
            token_type: TokenType::Application,
            user_id: Some(member.user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(member.user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: Some(crate::auth::middleware::ApplicationIdentity {
                application_id: oauth_application_id,
                application_authorization_id: None,
                universal_identifier: None,
                name: None,
            }),
            is_impersonating: false,
        };
        let intersected = crate::permissions::settings::records_permissions_for_auth(
            &seeded.state,
            &application_auth,
        )
        .await
        .expect("loading intersected permissions")
        .expect("intersected permissions");
        assert!(!intersected.can_read_all_records);
        assert!(!intersected.can_update_all_records);
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_pending_workspace_grants_its_members_no_record_permissions() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded pending workspace");
        let (seeded_application_id,): (Uuid,) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading seeded custom application");
        let broad_role_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\", \
              \"canReadAllObjectRecords\") \
             VALUES ($1, $2, 'Pending Broad Role', $3, $4, true) RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(seeded_application_id)
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("inserting the pending broad role");
        let member = seed_member(
            &seeded.state.core_pool,
            seeded.workspace_id,
            seeded_application_id,
            broad_role_id,
        )
        .await;
        let auth = AuthContext {
            token_type: TokenType::Access,
            user_id: Some(member.user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(member.user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };

        let active =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &auth)
                .await
                .expect("loading active workspace permissions")
                .expect("active workspace permissions");
        assert!(active.can_read_all_records);

        sqlx::query(
            "UPDATE core.\"workspace\" SET \"activationStatus\" = 'PENDING_CREATION' WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("reverting the workspace to pending creation");

        let pending =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &auth)
                .await
                .expect("loading pending workspace permissions")
                .expect("pending workspace permissions");
        assert!(!pending.can_read_some_records);
        let (company_object_id,): (Uuid,) = sqlx::query_as(
            "SELECT id FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 AND \"nameSingular\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind("company")
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading company object metadata");
        let error = assert_operation_allowed(
            &pending,
            company_object_id,
            ObjectRecordsOperationType::Read,
        )
        .expect_err("a pending workspace denies record reads");
        assert_eq!(error.code, PermissionErrorCode::PermissionDenied);

        sqlx::query(
            "UPDATE core.\"workspace\" SET \"activationStatus\" = 'ONGOING_CREATION' WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("moving the workspace to ongoing creation");

        let ongoing =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &auth)
                .await
                .expect("loading ongoing workspace permissions")
                .expect("ongoing workspace permissions");
        assert!(!ongoing.can_read_some_records);
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn an_application_token_collapses_the_main_roles_when_the_member_holds_the_application_role(
    ) {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded collapse workspace");
        let (seeded_application_id,): (Uuid,) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading seeded custom application");

        let broad_role_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\", \
              \"canReadAllObjectRecords\", \"canUpdateAllObjectRecords\") \
             VALUES ($1, $2, 'Collapse Broad Role', $3, $4, true, true) RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(seeded_application_id)
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("inserting the broad member role");

        let narrow_role_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Collapse Narrow Role', $3, $4) RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(seeded_application_id)
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("inserting the narrow application role");

        let oauth_application_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO core.application \
             (id, \"universalIdentifier\", name, \"sourceType\", state, \"sourcePath\", \
             \"workspaceId\", \"requestedRoleId\") \
             VALUES ($1, $2, 'Collapse OAuth Application', 'oauth-only', 'INSTALLED', '', $3, $4)",
        )
        .bind(oauth_application_id)
        .bind(Uuid::new_v4())
        .bind(seeded.workspace_id)
        .bind(narrow_role_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("inserting the oauth-only application");

        let member = seed_member(
            &seeded.state.core_pool,
            seeded.workspace_id,
            seeded_application_id,
            broad_role_id,
        )
        .await;
        sqlx::query(
            "INSERT INTO core.\"roleTarget\" \
             (\"workspaceId\", \"roleId\", \"userWorkspaceId\", \"universalIdentifier\", \
              \"applicationId\", \"isSystemSideEffect\") \
             VALUES ($1, $2, $3, $4, $5, true)",
        )
        .bind(seeded.workspace_id)
        .bind(narrow_role_id)
        .bind(member.user_workspace_id)
        .bind(Uuid::new_v4())
        .bind(seeded_application_id)
        .execute(&seeded.state.core_pool)
        .await
        .expect("granting the member the application role");

        let member_auth = AuthContext {
            token_type: TokenType::Access,
            user_id: Some(member.user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(member.user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let member_only =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &member_auth)
                .await
                .expect("loading member permissions")
                .expect("member permissions");
        assert!(member_only.can_read_all_records);
        assert!(member_only.can_update_all_records);

        let application_auth = AuthContext {
            token_type: TokenType::Application,
            user_id: Some(member.user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(member.user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: Some(crate::auth::middleware::ApplicationIdentity {
                application_id: oauth_application_id,
                application_authorization_id: None,
                universal_identifier: None,
                name: None,
            }),
            is_impersonating: false,
        };
        let collapsed = crate::permissions::settings::records_permissions_for_auth(
            &seeded.state,
            &application_auth,
        )
        .await
        .expect("loading collapsed permissions")
        .expect("collapsed permissions");
        assert!(!collapsed.can_read_all_records);
        assert!(!collapsed.can_update_all_records);
        let strategy = collapsed
            .company_access
            .as_ref()
            .expect("company access strategy");
        assert!(!strategy.limiting_roles);
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_member_without_roles_is_denied_record_access() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL").ok() else {
            return;
        };
        let _guard = DB_TEST_LOCK.lock().await;
        let seeded = crate::query::runner::test_support::seeded_workspace(&url)
            .await
            .expect("seeded roleless workspace");
        let (seeded_application_id,): (Uuid,) = sqlx::query_as(
            "SELECT \"workspaceCustomApplicationId\" FROM core.\"workspace\" WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading seeded custom application");
        let spare_role_id: Uuid = sqlx::query_scalar(
            "INSERT INTO core.\"role\" \
             (id, \"universalIdentifier\", label, \"applicationId\", \"workspaceId\") \
             VALUES ($1, $2, 'Roleless Spare Role', $3, $4) RETURNING id",
        )
        .bind(Uuid::new_v4())
        .bind(Uuid::new_v4())
        .bind(seeded_application_id)
        .bind(seeded.workspace_id)
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("inserting the spare role");
        let member = seed_member(
            &seeded.state.core_pool,
            seeded.workspace_id,
            seeded_application_id,
            spare_role_id,
        )
        .await;
        sqlx::query("DELETE FROM core.\"roleTarget\" WHERE id = $1")
            .bind(member.role_target_id)
            .execute(&seeded.state.core_pool)
            .await
            .expect("removing the member's role target");
        seeded
            .state
            .permission_cache
            .invalidate_workspace(seeded.workspace_id);
        let auth = AuthContext {
            token_type: TokenType::Access,
            user_id: Some(member.user_id),
            workspace_id: Some(seeded.workspace_id),
            user_workspace_id: Some(member.user_workspace_id),
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        };
        let denied =
            crate::permissions::settings::records_permissions_for_auth(&seeded.state, &auth)
                .await
                .expect("loading roleless permissions")
                .expect("roleless permissions");
        assert!(!denied.can_read_some_records);
        let (company_object_id,): (Uuid,) = sqlx::query_as(
            "SELECT id FROM core.\"objectMetadata\" WHERE \"workspaceId\" = $1 AND \"nameSingular\" = $2",
        )
        .bind(seeded.workspace_id)
        .bind("company")
        .fetch_one(&seeded.state.core_pool)
        .await
        .expect("loading company object metadata");
        let error =
            assert_operation_allowed(&denied, company_object_id, ObjectRecordsOperationType::Read)
                .expect_err("a member without roles denies record reads");
        assert_eq!(error.code, PermissionErrorCode::PermissionDenied);
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }
}
