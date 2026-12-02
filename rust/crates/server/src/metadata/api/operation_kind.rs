use super::graphql::OperationKind;

pub const ROOT_KINDS: &[(&str, OperationKind)] = &[
    ("accessGroupPropagationProgress", OperationKind::Query),
    ("addQueryToEventStream", OperationKind::Mutation),
    ("barChartData", OperationKind::Query),
    ("checkUserExists", OperationKind::Query),
    ("commandMenuItem", OperationKind::Query),
    ("commandMenuItems", OperationKind::Query),
    ("createCommandMenuItem", OperationKind::Mutation),
    ("createManyNavigationMenuItems", OperationKind::Mutation),
    ("createManyViewFieldGroups", OperationKind::Mutation),
    ("createManyViewFields", OperationKind::Mutation),
    ("createManyViewGroups", OperationKind::Mutation),
    ("createNavigationMenuItem", OperationKind::Mutation),
    ("createOneField", OperationKind::Mutation),
    ("createOneIndex", OperationKind::Mutation),
    ("createOneObject", OperationKind::Mutation),
    ("createOneRole", OperationKind::Mutation),
    ("createPageLayout", OperationKind::Mutation),
    ("createPageLayoutTab", OperationKind::Mutation),
    ("createPageLayoutWidget", OperationKind::Mutation),
    ("createValidationRule", OperationKind::Mutation),
    ("createView", OperationKind::Mutation),
    ("createViewField", OperationKind::Mutation),
    ("createViewFieldGroup", OperationKind::Mutation),
    ("createViewFilter", OperationKind::Mutation),
    ("createViewFilterGroup", OperationKind::Mutation),
    ("createViewGroup", OperationKind::Mutation),
    ("createViewSort", OperationKind::Mutation),
    ("createWebhook", OperationKind::Mutation),
    ("currentUser", OperationKind::Query),
    ("currentUserSessions", OperationKind::Query),
    ("currentWorkspace", OperationKind::Query),
    ("deleteCommandMenuItem", OperationKind::Mutation),
    ("deleteManyNavigationMenuItems", OperationKind::Mutation),
    ("deleteNavigationMenuItem", OperationKind::Mutation),
    ("deleteOneField", OperationKind::Mutation),
    ("deleteOneIndex", OperationKind::Mutation),
    ("deleteOneObject", OperationKind::Mutation),
    ("deleteOneRole", OperationKind::Mutation),
    ("deleteValidationRule", OperationKind::Mutation),
    ("deleteView", OperationKind::Mutation),
    ("deleteViewField", OperationKind::Mutation),
    ("deleteViewFieldGroup", OperationKind::Mutation),
    ("deleteViewFilter", OperationKind::Mutation),
    ("deleteViewFilterGroup", OperationKind::Mutation),
    ("deleteViewGroup", OperationKind::Mutation),
    ("deleteViewSort", OperationKind::Mutation),
    ("deleteWebhook", OperationKind::Mutation),
    ("destroyPageLayout", OperationKind::Mutation),
    ("destroyPageLayoutTab", OperationKind::Mutation),
    ("destroyPageLayoutWidget", OperationKind::Mutation),
    ("destroyView", OperationKind::Mutation),
    ("destroyViewField", OperationKind::Mutation),
    ("destroyViewFieldGroup", OperationKind::Mutation),
    ("destroyViewFilter", OperationKind::Mutation),
    ("destroyViewFilterGroup", OperationKind::Mutation),
    ("destroyViewGroup", OperationKind::Mutation),
    ("destroyViewSort", OperationKind::Mutation),
    ("field", OperationKind::Query),
    ("fields", OperationKind::Query),
    ("findManyApplications", OperationKind::Query),
    ("findManyLogicFunctions", OperationKind::Query),
    ("frontComponents", OperationKind::Query),
    ("getPageLayout", OperationKind::Query),
    ("getPageLayoutTab", OperationKind::Query),
    ("getPageLayoutTabs", OperationKind::Query),
    ("getPageLayoutWidget", OperationKind::Query),
    ("getPageLayoutWidgets", OperationKind::Query),
    ("getPageLayouts", OperationKind::Query),
    ("getPermissionFlags", OperationKind::Query),
    ("getRole", OperationKind::Query),
    ("getRoles", OperationKind::Query),
    ("getView", OperationKind::Query),
    ("getViewField", OperationKind::Query),
    ("getViewFieldGroup", OperationKind::Query),
    ("getViewFieldGroups", OperationKind::Query),
    ("getViewFields", OperationKind::Query),
    ("getViewFilter", OperationKind::Query),
    ("getViewFilterGroup", OperationKind::Query),
    ("getViewFilterGroups", OperationKind::Query),
    ("getViewFilters", OperationKind::Query),
    ("getViewGroup", OperationKind::Query),
    ("getViewGroups", OperationKind::Query),
    ("getViewSort", OperationKind::Query),
    ("getViewSorts", OperationKind::Query),
    ("getViews", OperationKind::Query),
    ("lineChartData", OperationKind::Query),
    ("minimalMetadata", OperationKind::Query),
    ("myConnectedAccounts", OperationKind::Query),
    ("navigationMenuItem", OperationKind::Query),
    ("navigationMenuItems", OperationKind::Query),
    ("object", OperationKind::Query),
    ("objects", OperationKind::Query),
    ("pieChartData", OperationKind::Query),
    ("removeQueryFromEventStream", OperationKind::Mutation),
    ("resetCommandMenuItem", OperationKind::Mutation),
    ("signIn", OperationKind::Mutation),
    ("trackAnalytics", OperationKind::Mutation),
    ("updateCommandMenuItem", OperationKind::Mutation),
    ("updateManyNavigationMenuItems", OperationKind::Mutation),
    ("updateManyObjects", OperationKind::Mutation),
    ("updateManyViewGroups", OperationKind::Mutation),
    ("updateNavigationMenuItem", OperationKind::Mutation),
    ("updateOneField", OperationKind::Mutation),
    ("updateOneObject", OperationKind::Mutation),
    ("updateOneRole", OperationKind::Mutation),
    ("updatePageLayout", OperationKind::Mutation),
    ("updatePageLayoutTab", OperationKind::Mutation),
    ("updatePageLayoutWidget", OperationKind::Mutation),
    (
        "updatePageLayoutWithTabsAndWidgets",
        OperationKind::Mutation,
    ),
    ("updateValidationRule", OperationKind::Mutation),
    ("updateView", OperationKind::Mutation),
    ("updateViewField", OperationKind::Mutation),
    ("updateViewFieldGroup", OperationKind::Mutation),
    ("updateViewFilter", OperationKind::Mutation),
    ("updateViewFilterGroup", OperationKind::Mutation),
    ("updateViewGroup", OperationKind::Mutation),
    ("updateViewSort", OperationKind::Mutation),
    ("updateWebhook", OperationKind::Mutation),
    ("updateWorkspaceMemberRole", OperationKind::Mutation),
    ("updateWorkspaceMemberSettings", OperationKind::Mutation),
    ("upsertFieldPermissions", OperationKind::Mutation),
    ("upsertObjectPermissions", OperationKind::Mutation),
    ("upsertPermissionFlags", OperationKind::Mutation),
    ("upsertRowLevelPermissionRules", OperationKind::Mutation),
    ("validationRules", OperationKind::Query),
    ("validationRulesReadingField", OperationKind::Query),
    ("webhook", OperationKind::Query),
    ("webhooks", OperationKind::Query),
];

pub fn port_root_kind(name: &str) -> Option<OperationKind> {
    ROOT_KINDS
        .iter()
        .find(|(root, _)| *root == name)
        .map(|(_, kind)| *kind)
}

pub fn root_kind(name: &str) -> Option<OperationKind> {
    if let Some(kind) = port_root_kind(name) {
        return Some(kind);
    }
    let stub = super::service::stub_root(name)?;
    match stub.kind {
        super::service::StubRootKind::Query => Some(OperationKind::Query),
        super::service::StubRootKind::Mutation => Some(OperationKind::Mutation),
        super::service::StubRootKind::Subscription => Some(OperationKind::Subscription),
    }
}

pub fn serves_root(name: &str, kind: OperationKind) -> bool {
    root_kind(name) == Some(kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::api::service;

    #[test]
    fn every_metadata_root_resolves_to_exactly_one_operation_kind() {
        let mut declared = std::collections::HashSet::new();
        for (name, kind) in ROOT_KINDS {
            assert!(
                declared.insert(*name),
                "{name} is declared by two operation-kind tables"
            );
            assert_eq!(root_kind(name), Some(*kind), "{name}");
        }
        for root in service::STUB_ROOTS {
            assert!(
                declared.insert(root.name),
                "{} is declared by both STUB_ROOTS and ROOT_KINDS",
                root.name
            );
        }
        assert_eq!(
            declared.len(),
            477,
            "the reference metadata schema declares 477 root fields"
        );
        for name in [
            "eventLogsLive",
            "exportRecords",
            "logicFunctionLogs",
            "onAgentChatEvent",
            "onEventSubscription",
        ] {
            assert_eq!(root_kind(name), Some(OperationKind::Subscription), "{name}");
        }
    }

    #[test]
    fn a_root_kind_is_never_inferred_from_the_verb() {
        for (name, kind) in [
            ("validationRules", OperationKind::Query),
            ("createValidationRule", OperationKind::Mutation),
            ("deleteViewField", OperationKind::Mutation),
            ("getViewField", OperationKind::Query),
            ("exportRecords", OperationKind::Subscription),
            ("trackAnalytics", OperationKind::Mutation),
            ("checkUserExists", OperationKind::Query),
        ] {
            assert_eq!(root_kind(name), Some(kind), "{name}");
        }
    }
}
