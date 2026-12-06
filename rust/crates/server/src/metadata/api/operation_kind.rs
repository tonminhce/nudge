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
    let mut served: Vec<&'static str> = ROOT_KINDS
        .iter()
        .filter(|(_, root_kind)| *root_kind == kind)
        .map(|(name, _)| *name)
        .collect();
    served.extend(
        super::service::STUB_ROOTS
            .iter()
            .filter(|root| stub_kind(root.kind) == kind)
            .map(|root| root.name),
    );
    served.sort_unstable();
    served.dedup();
    let authored = root_declaration_order(kind);
    let authored_set: std::collections::HashSet<&'static str> = authored.iter().copied().collect();
    let served_set: std::collections::HashSet<&'static str> = served.iter().copied().collect();
    // The reference's declaration order is what the answer publishes. Membership stays the tables' own, so
    // this list can never name a root the port does not serve.
    let mut names: Vec<&'static str> = authored
        .iter()
        .copied()
        .filter(|name| served_set.contains(name))
        .collect();
    // A served root the order table does not name keeps the alphabetical tail rather than vanishing, so an
    // un-authored addition is still observable on the wire.
    names.extend(
        served
            .into_iter()
            .filter(|name| !authored_set.contains(name)),
    );
    names
}

/// The reference's root-field declaration order for one operation kind, `[]` when no table row exists -
/// which leaves `roots_of_kind` on its alphabetical tail, so a missing row is a lost reading, not a
/// missing root.
fn root_declaration_order(kind: OperationKind) -> &'static [&'static str] {
    let type_name = ROOT_TYPE_NAMES
        .iter()
        .find(|(_, root_kind)| *root_kind == kind)
        .map(|(name, _)| *name);
    match type_name {
        Some(name) => ROOT_DECLARATION_ORDER
            .iter()
            .find(|(tabled, _)| *tabled == name)
            .map_or(&[][..], |(_, order)| *order),
        None => &[],
    }
}

/// The reference's root-field DECLARATION order, captured live from `/metadata` with
/// `fields(includeDeprecated: true)` (the same projection `roots_of_kind` returns before the
/// deprecated filter runs). `roots_of_kind` answers in this order so the three root types publish
/// what the reference publishes; a name the port does not serve is skipped and a served name missing
/// here keeps the alphabetical tail, so this table can never add or lose a root.
pub const ROOT_DECLARATION_ORDER: &[(&str, &[&str])] = &[
    (
        "Query",
        &[
            "applicationSdkClientChecksums",
            "isApplicationStopped",
            "getPageLayoutWidgets",
            "getPageLayoutWidget",
            "getPageLayoutTabs",
            "getPageLayoutTab",
            "getPageLayouts",
            "getPageLayout",
            "getViews",
            "getView",
            "getViewFields",
            "getViewField",
            "getViewFieldGroups",
            "getViewFieldGroup",
            "recordSharing",
            "apiKeys",
            "getApiKeyRoles",
            "apiKey",
            "currentUserApplicationAuthorizations",
            "workspaceApplicationAuthorizations",
            "workspaceApplicationConnectedMemberCounts",
            "currentUserSessions",
            "enterprisePortalSession",
            "enterpriseCheckoutSession",
            "enterpriseSubscriptionStatus",
            "getUsageAnalytics",
            "billingPortalSession",
            "billingPartnerCode",
            "billingPlans",
            "listPlans",
            "getResourceCreditUsage",
            "usageLimits",
            "usageQuotasWithConsumption",
            "usageQuotaDefinitions",
            "usageQuotaScopeConsumption",
            "getViewFilterGroups",
            "getViewFilterGroup",
            "getViewFilters",
            "getViewFilter",
            "getInviteSuggestions",
            "applicationConnectionProviders",
            "findWorkspaceInvitations",
            "gettingStartedProgress",
            "findManyMarketplaceApps",
            "findMarketplaceAppDetail",
            "publicMarketplaceApps",
            "publicMarketplaceAppDetail",
            "findApplicationRegistrationByUniversalIdentifier",
            "findManyApplicationRegistrations",
            "findOneApplicationRegistration",
            "findApplicationRegistrationStats",
            "findApplicationRegistrationVariables",
            "applicationRegistrationTarballUrl",
            "findClaimableApplicationRegistration",
            "githubClaimAuthorizationUrl",
            "myConnectedAccounts",
            "applicationConnectedAccounts",
            "getApprovedAccessDomains",
            "frontComponents",
            "frontComponent",
            "myUserApplicationVariables",
            "navigationMenuItems",
            "navigationMenuItem",
            "findManyAgents",
            "findOneAgent",
            "getToolIndex",
            "getToolInputSchema",
            "previewMessageCampaignAudience",
            "previewMessageCampaignSend",
            "messageSuppressions",
            "unsubscribeTopics",
            "myMessageChannels",
            "appMessageChannels",
            "appMessageFolders",
            "getEmailingDomains",
            "validationRules",
            "validationRulesReadingField",
            "fields",
            "field",
            "getViewGroups",
            "getViewGroup",
            "objects",
            "object",
            "objectRecordCounts",
            "mostlyEmptyFieldMetadataIds",
            "getRoles",
            "getRole",
            "accessGroupPropagationProgress",
            "webhooks",
            "webhook",
            "getViewSorts",
            "getViewSort",
            "skills",
            "skill",
            "findOneLogicFunction",
            "findManyLogicFunctions",
            "getAvailablePackages",
            "getLogicFunctionSourceCode",
            "commandMenuItems",
            "commandMenuItem",
            "myMessageFolders",
            "myCalendarChannels",
            "calendarChannels",
            "mcpServers",
            "mcpServer",
            "getPermissionFlags",
            "minimalMetadata",
            "myApplicationPreferences",
            "appKeyValue",
            "getJobs",
            "appConnections",
            "appConnection",
            "findWorkspaceAiStats",
            "aiChatUsage",
            "aiChatUserCreditsUsage",
            "chatThread",
            "getAiSystemPromptPreview",
            "chatMessages",
            "chatStreamCatchupChunks",
            "agentChatChannelThreadIds",
            "agentChatChannelSummaries",
            "agentChatChannels",
            "agentChatChannelRoles",
            "agentChatOpenThreadsSummary",
            "agentRuns",
            "agentRunSummaries",
            "agentRunInsights",
            "relatedRecordPaths",
            "timelineActivityTypes",
            "metadataTranslations",
            "recordPermissions",
            "checkUserExists",
            "checkWorkspaceInviteHashIsValid",
            "findWorkspaceFromInviteHash",
            "checkWorkspaceSubdomainAvailability",
            "getWorkspaceCreationDefaults",
            "validatePasswordResetToken",
            "findApplicationRegistrationByClientId",
            "twoFactorAuthenticationBackupCodeStatus",
            "twoFactorAuthenticationRecoveryStatus",
            "currentUser",
            "currentWorkspace",
            "getPublicWorkspaceDataByDomain",
            "getPublicWorkspaceDataById",
            "findUpgradeApplicationJobStatus",
            "findManyApplications",
            "findOneApplication",
            "findInstallApplicationJobStatus",
            "findUninstallApplicationJobStatus",
            "getSSOIdentityProviders",
            "eventLogs",
            "getConnectedImapSmtpCaldavAccount",
            "getAutoCompleteAddress",
            "getAddressDetails",
            "gettingStartedWorkflowPreviews",
            "findManyPublicDomains",
            "exportApplication",
            "applicationCoreGraphqlSchema",
            "findApplicationRegistrationMonitoring",
            "pieChartData",
            "lineChartData",
            "barChartData",
            "callRecordingIdForCalendarEvent",
        ],
    ),
    (
        "Mutation",
        &[
            "addQueryToEventStream",
            "removeQueryFromEventStream",
            "createPageLayoutWidget",
            "updatePageLayoutWidget",
            "destroyPageLayoutWidget",
            "createPageLayoutTab",
            "updatePageLayoutTab",
            "destroyPageLayoutTab",
            "createPageLayout",
            "updatePageLayout",
            "destroyPageLayout",
            "updatePageLayoutWithTabsAndWidgets",
            "resetPageLayoutToDefault",
            "resetPageLayoutWidgetToDefault",
            "resetPageLayoutTabToDefault",
            "createView",
            "updateView",
            "deleteView",
            "destroyView",
            "upsertViewWidget",
            "updateViewField",
            "createViewField",
            "createManyViewFields",
            "deleteViewField",
            "destroyViewField",
            "updateViewFieldGroup",
            "createViewFieldGroup",
            "createManyViewFieldGroups",
            "deleteViewFieldGroup",
            "destroyViewFieldGroup",
            "upsertFieldsWidget",
            "setRecordPrivate",
            "setRecordShare",
            "removeRecordShare",
            "createApiKey",
            "updateApiKey",
            "revokeApiKey",
            "assignRoleToApiKey",
            "revokeApplicationAuthorization",
            "revokeWorkspaceApplicationAuthorization",
            "revokeUserSession",
            "revokeAllOtherUserSessions",
            "refreshEnterpriseValidityToken",
            "releaseEnterpriseServerBinding",
            "setEnterpriseKey",
            "setBillingPartnerCode",
            "checkoutSession",
            "createSubscriptionPaymentIntent",
            "createBillingPaymentMethodSetupIntent",
            "switchSubscriptionInterval",
            "switchBillingPlan",
            "cancelSwitchBillingPlan",
            "cancelSwitchBillingInterval",
            "setResourceCreditSubscriptionPrice",
            "updateUserCreditsFallback",
            "endSubscriptionTrialPeriod",
            "cancelSwitchResourceCreditPrice",
            "createUsageLimit",
            "updateUsageLimit",
            "deleteUsageLimit",
            "createViewFilterGroup",
            "updateViewFilterGroup",
            "deleteViewFilterGroup",
            "destroyViewFilterGroup",
            "createViewFilter",
            "updateViewFilter",
            "deleteViewFilter",
            "destroyViewFilter",
            "createFileUpload",
            "completeFileUpload",
            "uploadWorkspaceLogo",
            "uploadWorkspaceMemberProfilePicture",
            "completeWorkspaceLogoUpload",
            "completeWorkspaceMemberProfilePictureUpload",
            "skipSyncEmailOnboardingStep",
            "completeBookCallOnboardingStep",
            "goBackToPreviousOnboardingStep",
            "connectApplicationWithApiKey",
            "deleteWorkspaceInvitation",
            "resendWorkspaceInvitation",
            "sendInvitations",
            "updateGettingStarted",
            "syncMarketplaceCatalog",
            "createApplicationRegistration",
            "updateApplicationRegistration",
            "deleteApplicationRegistration",
            "rotateApplicationRegistrationClientSecret",
            "updateApplicationRegistrationVariable",
            "completeAppTarballUpload",
            "uploadAppTarball",
            "claimApplicationRegistrationOwnership",
            "transferApplicationRegistrationOwnership",
            "deleteConnectedAccount",
            "disconnectConnectedAccount",
            "createApprovedAccessDomain",
            "deleteApprovedAccessDomain",
            "validateApprovedAccessDomain",
            "generateFrontComponentApplicationTokenPair",
            "createFrontComponent",
            "updateFrontComponent",
            "deleteFrontComponent",
            "updateOneApplicationVariable",
            "updateMyUserApplicationVariable",
            "createManyNavigationMenuItems",
            "createNavigationMenuItem",
            "updateManyNavigationMenuItems",
            "updateNavigationMenuItem",
            "deleteManyNavigationMenuItems",
            "deleteNavigationMenuItem",
            "createOneAgent",
            "updateOneAgent",
            "deleteOneAgent",
            "runAgent",
            "generate",
            "stopGenerate",
            "sendMessageCampaign",
            "cancelMessageCampaign",
            "sendMessageCampaignTest",
            "duplicateMessageList",
            "triggerAddPeopleToMessageListJob",
            "createMessageSuppression",
            "deleteMessageSuppression",
            "createUnsubscribeTopic",
            "updateUnsubscribeTopic",
            "deleteUnsubscribeTopic",
            "updateMessageChannel",
            "createEmailGroupChannel",
            "updateEmailGroupChannel",
            "deleteEmailGroupChannel",
            "createAppMessageChannel",
            "updateAppMessageChannel",
            "deleteAppMessageChannel",
            "syncAppMessageFolders",
            "ingestAppMessages",
            "markAppChannelThreadAsRead",
            "sendAppChannelMessage",
            "uploadFilesFieldFileByUniversalIdentifier",
            "createEmailingDomain",
            "deleteEmailingDomain",
            "verifyEmailingDomain",
            "createValidationRule",
            "updateValidationRule",
            "deleteValidationRule",
            "createOneField",
            "updateOneField",
            "deleteOneField",
            "createViewGroup",
            "createManyViewGroups",
            "updateViewGroup",
            "updateManyViewGroups",
            "deleteViewGroup",
            "destroyViewGroup",
            "createOneObject",
            "deleteOneObject",
            "updateOneObject",
            "updateManyObjects",
            "createOneIndex",
            "deleteOneIndex",
            "updateWorkspaceMemberRole",
            "createOneRole",
            "updateOneRole",
            "deleteOneRole",
            "upsertObjectPermissions",
            "upsertPermissionFlags",
            "upsertFieldPermissions",
            "upsertRowLevelPermissionRules",
            "assignRoleToAgent",
            "removeRoleFromAgent",
            "createWebhook",
            "updateWebhook",
            "deleteWebhook",
            "createViewSort",
            "updateViewSort",
            "deleteViewSort",
            "destroyViewSort",
            "createSkill",
            "updateSkill",
            "deleteSkill",
            "activateSkill",
            "deactivateSkill",
            "deleteOneLogicFunction",
            "createOneLogicFunction",
            "executeOneLogicFunction",
            "updateOneLogicFunction",
            "createCommandMenuItem",
            "updateCommandMenuItem",
            "resetCommandMenuItem",
            "deleteCommandMenuItem",
            "updateMessageFolder",
            "updateMessageFolders",
            "updateCalendarChannel",
            "createMcpServer",
            "updateMcpServer",
            "syncMcpServerTools",
            "deleteMcpServer",
            "runMyApplicationHealthCheck",
            "runApplicationHealthCheck",
            "setAppKeyValue",
            "deleteAppKeyValue",
            "enqueueJob",
            "enqueueJobs",
            "reportAppConnectionAuthFailure",
            "openDirectMessage",
            "createChatThread",
            "sendChatMessage",
            "retryChatMessage",
            "stopAgentChatStream",
            "deleteQueuedChatMessage",
            "createAgentChatChannel",
            "updateAgentChatChannel",
            "deleteAgentChatChannel",
            "moveAgentChatThreadToChannel",
            "markAgentChatThreadAsDoneInChannel",
            "snoozeAgentChatThreadInChannel",
            "reopenAgentChatThreadInChannel",
            "updateAgentChatThreadInboxState",
            "assignAgentChatThread",
            "addAgentChatMessageReaction",
            "removeAgentChatMessageReaction",
            "startWorkspaceSetupChat",
            "sendInboxMessage",
            "archiveInboxThread",
            "attachRecordToInboxThread",
            "detachRecordFromInboxThread",
            "upsertWebPushSubscription",
            "updateFocusedTab",
            "updateInboxNotificationSettings",
            "createRelatedRecordPath",
            "deleteRelatedRecordPath",
            "updateTimelineActivityType",
            "resetTimelineActivityType",
            "getAuthorizationUrlForSSO",
            "getLoginTokenFromCredentials",
            "signIn",
            "verifyEmailAndGetLoginToken",
            "verifyEmailAndGetWorkspaceAgnosticToken",
            "getAuthTokensFromOTP",
            "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
            "signUp",
            "signUpInWorkspace",
            "signUpInNewWorkspace",
            "uploadNewWorkspaceLogo",
            "createNewWorkspaceLogoUpload",
            "completeNewWorkspaceLogoUpload",
            "generateTransientToken",
            "getAuthTokensFromLoginToken",
            "getAuthTokensFromSSOExchangeToken",
            "authorizeApp",
            "renewToken",
            "signOut",
            "generateApiKeyToken",
            "generatePlaygroundToken",
            "emailPasswordResetLink",
            "updatePasswordViaResetToken",
            "initiateOTPProvisioning",
            "initiateOTPProvisioningForAuthenticatedUser",
            "deleteTwoFactorAuthenticationMethod",
            "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
            "generateTwoFactorAuthenticationBackupCodes",
            "generateTwoFactorAuthenticationRecoveryCode",
            "revokeTwoFactorAuthenticationRecoveryCode",
            "deleteUser",
            "deleteUserFromWorkspace",
            "updateWorkspaceMemberSettings",
            "updateUserEmail",
            "resendEmailVerificationToken",
            "activateWorkspace",
            "updateWorkspace",
            "updateWorkspaceAllowedEmbeddingOrigins",
            "updateWorkspaceIframeMediaPermissions",
            "deleteCurrentWorkspace",
            "checkCustomDomainValidRecords",
            "resetAiChatAssistantProfile",
            "enrichWorkspaceCompany",
            "triggerUpgradeApplication",
            "grantApplicationCapabilities",
            "approveApplicationIframeMediaPermissions",
            "installMarketplaceApp",
            "installApplication",
            "triggerInstallApplication",
            "triggerUninstallApplication",
            "triggerInstallApplicationJob",
            "triggerUninstallApplicationJob",
            "updateApplication",
            "uninstallApplication",
            "createOIDCIdentityProvider",
            "createSAMLIdentityProvider",
            "deleteSSOIdentityProvider",
            "editSSOIdentityProvider",
            "createObjectEvent",
            "trackAnalytics",
            "impersonate",
            "stopImpersonation",
            "saveImapSmtpCaldavAccount",
            "updateLabPublicFeatureFlag",
            "prepareGettingStartedWorkflow",
            "createPublicDomain",
            "deletePublicDomain",
            "checkPublicDomainValidRecords",
            "createDevelopmentApplication",
            "syncApplication",
            "uploadApplicationFile",
            "createApplicationFileUploads",
            "completeApplicationFileUploads",
            "renewApplicationToken",
            "sendEmail",
            "duplicateDashboard",
            "createCalendarEvent",
            "startChannelSync",
        ],
    ),
    (
        "Subscription",
        &[
            "onEventSubscription",
            "logicFunctionLogs",
            "onAgentChatEvent",
            "eventLogsLive",
            "exportRecords",
        ],
    ),
];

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
