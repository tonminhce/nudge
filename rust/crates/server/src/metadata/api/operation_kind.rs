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
    ("emailPasswordResetLink", OperationKind::Mutation),
    ("eventLogsLive", OperationKind::Subscription),
    ("exportRecords", OperationKind::Subscription),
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
    ("logicFunctionLogs", OperationKind::Subscription),
    ("minimalMetadata", OperationKind::Query),
    ("myConnectedAccounts", OperationKind::Query),
    ("navigationMenuItem", OperationKind::Query),
    ("navigationMenuItems", OperationKind::Query),
    ("object", OperationKind::Query),
    ("objectRecordCounts", OperationKind::Query),
    ("objects", OperationKind::Query),
    ("onAgentChatEvent", OperationKind::Subscription),
    ("onEventSubscription", OperationKind::Subscription),
    ("pieChartData", OperationKind::Query),
    ("removeQueryFromEventStream", OperationKind::Mutation),
    ("renewToken", OperationKind::Mutation),
    ("resendEmailVerificationToken", OperationKind::Mutation),
    ("resendWorkspaceInvitation", OperationKind::Mutation),
    ("resetCommandMenuItem", OperationKind::Mutation),
    ("signIn", OperationKind::Mutation),
    ("signUp", OperationKind::Mutation),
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
    ("updatePasswordViaResetToken", OperationKind::Mutation),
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
    ("validatePasswordResetToken", OperationKind::Query),
    ("validationRules", OperationKind::Query),
    ("validationRulesReadingField", OperationKind::Query),
    ("verifyEmailAndGetLoginToken", OperationKind::Mutation),
    ("webhook", OperationKind::Query),
    ("webhooks", OperationKind::Query),
];

pub const SUBSCRIPTION_ROOTS: &[&str] = &[
    "eventLogsLive",
    "exportRecords",
    "logicFunctionLogs",
    "onAgentChatEvent",
    "onEventSubscription",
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
    Some(stub_kind(stub.kind))
}

fn stub_kind(kind: super::service::StubRootKind) -> OperationKind {
    match kind {
        super::service::StubRootKind::Query => OperationKind::Query,
        super::service::StubRootKind::Mutation => OperationKind::Mutation,
        super::service::StubRootKind::Subscription => OperationKind::Subscription,
    }
}

pub fn roots_of_kind(kind: OperationKind) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = ROOT_KINDS
        .iter()
        .filter(|(_, root_kind)| *root_kind == kind)
        .map(|(name, _)| *name)
        .collect();
    names.extend(
        super::service::STUB_ROOTS
            .iter()
            .filter(|root| stub_kind(root.kind) == kind)
            .map(|root| root.name),
    );
    names.sort_unstable();
    names.dedup();
    names
}

pub const ROOT_TYPE_NAMES: &[(&str, OperationKind)] = &[
    ("Query", OperationKind::Query),
    ("Mutation", OperationKind::Mutation),
    ("Subscription", OperationKind::Subscription),
];

pub fn roots_of_type_name(type_name: &str) -> Option<Vec<&'static str>> {
    let kind = ROOT_TYPE_NAMES
        .iter()
        .find(|(name, _)| *name == type_name)
        .map(|(_, kind)| *kind)?;
    Some(roots_of_kind(kind))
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
        let mut shared = std::collections::HashSet::new();
        for root in service::STUB_ROOTS {
            if !declared.insert(root.name) {
                shared.insert(root.name);
                assert_eq!(
                    root_kind(root.name),
                    Some(match root.kind {
                        service::StubRootKind::Query => OperationKind::Query,
                        service::StubRootKind::Mutation => OperationKind::Mutation,
                        service::StubRootKind::Subscription => OperationKind::Subscription,
                    }),
                    "{} is declared by both tables with different kinds",
                    root.name
                );
            }
        }
        assert_eq!(
            shared,
            SUBSCRIPTION_ROOTS
                .iter()
                .copied()
                .collect::<std::collections::HashSet<_>>(),
            "only the Subscription roots may appear in both tables"
        );
        assert_eq!(
            declared.len(),
            477,
            "the reference metadata schema declares 477 root fields"
        );
    }

    #[test]
    fn the_subscription_roots_answer_no_other_operation_kind() {
        for name in SUBSCRIPTION_ROOTS {
            assert_eq!(
                port_root_kind(name),
                Some(OperationKind::Subscription),
                "{name} must be carried by ROOT_KINDS itself, not only by the generated stubs"
            );
            assert!(
                !serves_root(name, OperationKind::Query),
                "{name} under Query"
            );
            assert!(
                !serves_root(name, OperationKind::Mutation),
                "{name} under Mutation"
            );
            assert!(
                serves_root(name, OperationKind::Subscription),
                "{name} under Subscription"
            );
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
