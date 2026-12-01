use serde_json::Value;

use super::errors::GraphQlError;
use super::graphql::FieldSelection;
use super::graphql::OperationKind;

const TYPENAME: &str = "__typename";

const SCALAR_TYPES: &[&str] = &[
    "Boolean",
    "DateTime",
    "Float",
    "ID",
    "Int",
    "JSON",
    "String",
    "Timestamp",
    "UUID",
    "Void",
];

type FieldList = &'static [&'static str];
type ChildList = &'static [(&'static str, &'static str)];
type RegistryEntry = (&'static str, FieldList, ChildList);
type ArgSpec = (&'static str, &'static str, bool, &'static str);
type ArgSpecs = &'static [ArgSpec];
type ArgSet = (&'static str, ArgSpecs);
type InputSet = ArgSpecs;
type InputEntry = (&'static str, InputSet);

const TYPE_REGISTRY: &[RegistryEntry] = &[
    (
        "Agent",
        &[
            "applicationId",
            "avatarColor",
            "avatarShape",
            "createdAt",
            "description",
            "icon",
            "id",
            "isActive",
            "isCustom",
            "isPrivate",
            "isSystem",
            "label",
            "modelConfiguration",
            "modelId",
            "name",
            "prompt",
            "responseFormat",
            "roleId",
            "triggers",
            "updatedAt",
        ],
        &[],
    ),
    ("Analytics", &["success"], &[]),
    (
        "Application",
        &[
            "agents",
            "applicationRegistration",
            "applicationRegistrationId",
            "applicationVariables",
            "autoUpgrade",
            "availablePackages",
            "canBeUninstalled",
            "commandMenuItems",
            "content",
            "createdAt",
            "defaultLogicFunctionRole",
            "defaultRoleId",
            "description",
            "frontComponents",
            "grantRoleId",
            "grantedIframeMediaPermissions",
            "healthCheckLogicFunctionId",
            "id",
            "isUninstallBlockedByOtherWorkspaceInstallations",
            "logicFunctions",
            "logoFileId",
            "logoUrl",
            "name",
            "objects",
            "packageJsonChecksum",
            "packageJsonFileId",
            "requestedIframeMediaPermissions",
            "requestedRoleId",
            "runHealthCheckOnUserPreferences",
            "settingsCustomTabFrontComponentId",
            "settingsMenuItems",
            "universalIdentifier",
            "version",
            "yarnLockChecksum",
            "yarnLockFileId",
        ],
        &[
            ("agents", "Agent"),
            ("applicationRegistration", "ApplicationRegistrationSummary"),
            ("applicationVariables", "ApplicationVariable"),
            ("commandMenuItems", "CommandMenuItem"),
            ("content", "ApplicationContent"),
            ("defaultLogicFunctionRole", "Role"),
            ("frontComponents", "FrontComponent"),
            ("grantedIframeMediaPermissions", "IframeMediaPermission"),
            ("logicFunctions", "LogicFunction"),
            ("objects", "Object"),
            ("requestedIframeMediaPermissions", "IframeMediaPermission"),
            ("settingsMenuItems", "SettingsMenuItem"),
        ],
    ),
    (
        "ApplicationContent",
        &[
            "agents",
            "commandMenuItems",
            "connectionProviders",
            "fields",
            "frontComponents",
            "indexes",
            "logicFunctions",
            "mcpServers",
            "navigationMenuItems",
            "objects",
            "pageLayoutTabs",
            "pageLayouts",
            "permissionFlags",
            "publicAssets",
            "roles",
            "skills",
            "translations",
            "viewFields",
            "views",
            "workflows",
        ],
        &[],
    ),
    (
        "ApplicationRegistrationSummary",
        &["id", "latestAvailableVersion", "logoUrl", "sourceType"],
        &[],
    ),
    (
        "ApplicationTokenPair",
        &["applicationAccessToken", "applicationRefreshToken"],
        &[],
    ),
    (
        "ApplicationVariable",
        &[
            "description",
            "id",
            "isDeprecated",
            "isRequired",
            "isSecret",
            "key",
            "label",
            "options",
            "scope",
            "type",
            "value",
        ],
        &[],
    ),
    (
        "CheckUserExist",
        &["availableWorkspacesCount", "exists", "isEmailVerified"],
        &[],
    ),
    ("CollectionHash", &["collectionName", "hash"], &[]),
    (
        "CommandMenuItem",
        &[
            "applicationId",
            "availabilityCoreObjectName",
            "availabilityObjectMetadataId",
            "availabilityType",
            "conditionalAvailabilityExpression",
            "conditionalPinnedExpression",
            "coreWorkflowVersionId",
            "createdAt",
            "engineComponentKey",
            "frontComponent",
            "frontComponentId",
            "hotKeys",
            "icon",
            "id",
            "isActive",
            "isPinned",
            "label",
            "navigationTargetObjectMetadataId",
            "pageLayoutId",
            "payload",
            "position",
            "shortLabel",
            "universalIdentifier",
            "updatedAt",
            "workflowVersionId",
        ],
        &[("frontComponent", "FrontComponent")],
    ),
    (
        "ConnectedAccountPublicDTO",
        &[
            "applicationId",
            "archivedAt",
            "authFailedAt",
            "authFailedReason",
            "connectionParameters",
            "connectionProviderId",
            "createdAt",
            "handle",
            "handleAliases",
            "id",
            "lastCredentialsRefreshedAt",
            "lastSignedInAt",
            "name",
            "provider",
            "scope",
            "scopes",
            "updatedAt",
            "userWorkspaceId",
            "visibility",
        ],
        &[(
            "connectionParameters",
            "PublicImapSmtpCaldavConnectionParameters",
        )],
    ),
    (
        "UserSession",
        &[
            "authProvider",
            "city",
            "country",
            "createdAt",
            "expiresAt",
            "id",
            "ipAddress",
            "isCurrent",
            "isImpersonating",
            "lastActiveAt",
            "region",
            "userAgent",
            "workspaceId",
        ],
        &[],
    ),
    (
        "FrontComponent",
        &[
            "applicationGrantedCapabilities",
            "applicationGrantedIframeMediaPermissions",
            "applicationId",
            "applicationName",
            "applicationTokenPair",
            "applicationVariables",
            "builtComponentChecksum",
            "builtComponentPath",
            "componentName",
            "createdAt",
            "description",
            "frontComponentSharedDependenciesChecksum",
            "id",
            "isHeadless",
            "name",
            "sourceComponentPath",
            "universalIdentifier",
            "updatedAt",
            "usesSdkClient",
            "widgetAvailability",
        ],
        &[
            (
                "applicationGrantedIframeMediaPermissions",
                "IframeMediaPermission",
            ),
            ("applicationTokenPair", "ApplicationTokenPair"),
            ("widgetAvailability", "FrontComponentWidgetAvailability"),
        ],
    ),
    (
        "FrontComponentWidgetAvailability",
        &["objectMetadataId", "pageLayoutType"],
        &[],
    ),
    (
        "IframeMediaPermission",
        &["camera", "microphone", "origin"],
        &[],
    ),
    (
        "LogicFunction",
        &[
            "applicationId",
            "canRunOnDemand",
            "createdAt",
            "cronTriggerSettings",
            "databaseEventTriggerSettings",
            "description",
            "executionMode",
            "handlerName",
            "httpRouteTriggerSettings",
            "id",
            "name",
            "runtime",
            "sourceHandlerPath",
            "timeoutSeconds",
            "toolTriggerSettings",
            "universalIdentifier",
            "updatedAt",
            "workflowActionTriggerSettings",
        ],
        &[],
    ),
    (
        "MinimalMetadata",
        &["collectionHashes", "objectMetadataItems", "views"],
        &[
            ("collectionHashes", "CollectionHash"),
            ("objectMetadataItems", "MinimalObjectMetadata"),
            ("views", "MinimalView"),
        ],
    ),
    (
        "MinimalObjectMetadata",
        &[
            "color",
            "icon",
            "id",
            "isActive",
            "isRemote",
            "isSystem",
            "labelPlural",
            "labelSingular",
            "namePlural",
            "nameSingular",
        ],
        &[],
    ),
    (
        "MinimalView",
        &["id", "key", "objectMetadataId", "type"],
        &[],
    ),
    (
        "NavigationMenuItem",
        &[
            "agentChatChannelId",
            "agentId",
            "applicationId",
            "builtInSectionKey",
            "color",
            "createdAt",
            "folderId",
            "icon",
            "id",
            "isActive",
            "link",
            "name",
            "nativePageKey",
            "pageLayoutId",
            "parentId",
            "position",
            "targetObjectMetadataId",
            "targetRecordId",
            "targetRecordIdentifier",
            "type",
            "updatedAt",
            "userWorkspaceId",
            "viewId",
            "workflowId",
        ],
        &[("targetRecordIdentifier", "RecordIdentifier")],
    ),
    (
        "Object",
        &[
            "applicationId",
            "color",
            "createdAt",
            "description",
            "disabledObjectPermissionActions",
            "duplicateCriteria",
            "fields",
            "fieldsList",
            "icon",
            "id",
            "imageIdentifierFieldMetadataId",
            "indexMetadataList",
            "indexMetadatas",
            "isActive",
            "isAuditLogged",
            "isLabelSyncedWithName",
            "isRemote",
            "isSearchable",
            "isSystem",
            "isUICreatable",
            "isUIEditable",
            "isUIReadOnly",
            "labelIdentifierFieldMetadataId",
            "labelPlural",
            "labelSingular",
            "namePlural",
            "nameSingular",
            "openRecordIn",
            "searchFieldMetadataList",
            "shortcut",
            "universalIdentifier",
            "updatedAt",
        ],
        &[],
    ),
    (
        "ObjectConnection",
        &["edges", "pageInfo"],
        &[("edges", "ObjectEdge"), ("pageInfo", "PageInfo")],
    ),
    ("ObjectEdge", &["cursor", "node"], &[("node", "Object")]),
    (
        "PageInfo",
        &["endCursor", "hasNextPage", "hasPreviousPage", "startCursor"],
        &[],
    ),
    (
        "PageLayout",
        &[
            "applicationId",
            "createdAt",
            "defaultTabToFocusOnMobileAndSidePanelId",
            "deletedAt",
            "id",
            "isFirstTabPinned",
            "isSystemSideEffect",
            "name",
            "objectMetadataId",
            "tabs",
            "type",
            "universalIdentifier",
            "updatedAt",
        ],
        &[("tabs", "PageLayoutTab")],
    ),
    (
        "PageLayoutTab",
        &[
            "applicationId",
            "createdAt",
            "deletedAt",
            "icon",
            "id",
            "isActive",
            "isOverridden",
            "isSystemSideEffect",
            "layoutMode",
            "pageLayoutId",
            "position",
            "title",
            "universalIdentifier",
            "updatedAt",
            "widgets",
        ],
        &[],
    ),
    (
        "PublicImapSmtpCaldavConnectionParameters",
        &["CALDAV", "IMAP", "SMTP"],
        &[],
    ),
    (
        "RecordIdentifier",
        &["id", "imageIdentifier", "labelIdentifier"],
        &[],
    ),
    (
        "Role",
        &[
            "agents",
            "apiKeys",
            "applicationId",
            "canAccessAllAgentChatChannels",
            "canAccessAllTools",
            "canBeAssignedToAgents",
            "canBeAssignedToApiKeys",
            "canBeAssignedToUsers",
            "canDestroyAllObjectRecords",
            "canReadAllObjectRecords",
            "canSoftDeleteAllObjectRecords",
            "canUpdateAllObjectRecords",
            "canUpdateAllSettings",
            "description",
            "fieldPermissions",
            "icon",
            "id",
            "isEditable",
            "label",
            "objectPermissions",
            "permissionFlags",
            "rowLevelPermissionFieldPermissions",
            "rowLevelPermissionPredicateGroups",
            "rowLevelPermissionPredicates",
            "rowLevelPermissionRules",
            "universalIdentifier",
            "workspaceMembers",
        ],
        &[("agents", "Agent")],
    ),
    (
        "SettingsMenuItem",
        &[
            "applicationId",
            "createdAt",
            "frontComponentId",
            "icon",
            "id",
            "position",
            "scope",
            "slug",
            "title",
            "universalIdentifier",
            "updatedAt",
        ],
        &[],
    ),
    (
        "Field",
        &[
            "applicationId",
            "createdAt",
            "defaultValue",
            "description",
            "disabledFieldPermissionActions",
            "icon",
            "id",
            "isActive",
            "isAuditLogged",
            "isLabelSyncedWithName",
            "isNullable",
            "isSearchable",
            "isSystem",
            "isSystemSideEffect",
            "isUIEditable",
            "isUIReadOnly",
            "isUnique",
            "label",
            "morphId",
            "morphRelations",
            "name",
            "object",
            "objectMetadataId",
            "options",
            "relation",
            "settings",
            "type",
            "universalIdentifier",
            "updatedAt",
        ],
        &[
            ("morphRelations", "Relation"),
            ("object", "Object"),
            ("relation", "Relation"),
        ],
    ),
    ("FieldEdge", &["cursor", "node"], &[("node", "Field")]),
    (
        "GridPosition",
        &["column", "columnSpan", "row", "rowSpan"],
        &[],
    ),
    (
        "Index",
        &[
            "applicationId",
            "createdAt",
            "id",
            "indexFieldMetadataList",
            "indexType",
            "indexWhereClause",
            "isCustom",
            "isSystemSideEffect",
            "isUnique",
            "name",
            "updatedAt",
        ],
        &[("indexFieldMetadataList", "IndexField")],
    ),
    ("IndexEdge", &["cursor", "node"], &[("node", "Index")]),
    (
        "IndexField",
        &[
            "createdAt",
            "fieldMetadataId",
            "id",
            "order",
            "subFieldName",
            "updatedAt",
        ],
        &[],
    ),
    (
        "ObjectFieldsConnection",
        &["edges", "pageInfo"],
        &[("edges", "FieldEdge"), ("pageInfo", "PageInfo")],
    ),
    (
        "ObjectIndexMetadatasConnection",
        &["edges", "pageInfo"],
        &[("edges", "IndexEdge"), ("pageInfo", "PageInfo")],
    ),
    (
        "PageLayoutWidget",
        &[
            "applicationGrantedIframeMediaPermissions",
            "applicationId",
            "applicationName",
            "conditionalAvailabilityExpression",
            "conditionalDisplay",
            "configuration",
            "createdAt",
            "deletedAt",
            "gridPosition",
            "id",
            "isActive",
            "isOverridden",
            "isSystemSideEffect",
            "objectMetadataId",
            "pageLayoutTabId",
            "position",
            "title",
            "type",
            "universalIdentifier",
            "updatedAt",
        ],
        &[
            (
                "applicationGrantedIframeMediaPermissions",
                "IframeMediaPermission",
            ),
            ("configuration", "WidgetConfiguration"),
            ("gridPosition", "GridPosition"),
            ("position", "PageLayoutWidgetPosition"),
        ],
    ),
    ("PageLayoutWidgetPosition", &[], &[]),
    (
        "Relation",
        &[
            "sourceFieldMetadata",
            "sourceObjectMetadata",
            "targetFieldMetadata",
            "targetObjectMetadata",
            "type",
        ],
        &[
            ("sourceFieldMetadata", "Field"),
            ("sourceObjectMetadata", "Object"),
            ("targetFieldMetadata", "Field"),
            ("targetObjectMetadata", "Object"),
        ],
    ),
    (
        "SearchField",
        &[
            "createdAt",
            "fieldMetadataId",
            "id",
            "position",
            "tsVectorFieldMetadataId",
            "updatedAt",
        ],
        &[],
    ),
    (
        "View",
        &[
            "anyFieldFilterValue",
            "applicationId",
            "calendarEndFieldMetadataId",
            "calendarFieldMetadataId",
            "calendarLayout",
            "createdAt",
            "createdByUserWorkspaceId",
            "deletedAt",
            "groupLoadLimit",
            "icon",
            "id",
            "isActive",
            "isCompact",
            "isCustom",
            "isSystemSideEffect",
            "kanbanAggregateOperation",
            "kanbanAggregateOperationFieldMetadataId",
            "kanbanColumnWidth",
            "key",
            "mainGroupByFieldMetadataId",
            "name",
            "objectMetadataId",
            "openRecordIn",
            "position",
            "shouldDisplayGroupsAsTabs",
            "shouldHideEmptyGroups",
            "type",
            "universalIdentifier",
            "updatedAt",
            "viewFieldGroups",
            "viewFields",
            "viewFilterGroups",
            "viewFilters",
            "viewGroups",
            "viewSorts",
            "visibility",
            "workspaceId",
        ],
        &[
            ("viewFieldGroups", "ViewFieldGroup"),
            ("viewFields", "ViewField"),
            ("viewFilterGroups", "ViewFilterGroup"),
            ("viewFilters", "ViewFilter"),
            ("viewGroups", "ViewGroup"),
            ("viewSorts", "ViewSort"),
        ],
    ),
    (
        "ViewField",
        &[
            "aggregateOperation",
            "applicationId",
            "createdAt",
            "deletedAt",
            "fieldMetadataId",
            "id",
            "isActive",
            "isCanonical",
            "isOverridden",
            "isSystemSideEffect",
            "isVisible",
            "position",
            "relationTargetFieldMetadataId",
            "size",
            "universalIdentifier",
            "updatedAt",
            "viewFieldGroupId",
            "viewId",
            "workspaceId",
        ],
        &[],
    ),
    (
        "ViewFieldGroup",
        &[
            "createdAt",
            "deletedAt",
            "id",
            "isActive",
            "isOverridden",
            "isVisible",
            "name",
            "position",
            "updatedAt",
            "viewFields",
            "viewId",
            "workspaceId",
        ],
        &[("viewFields", "ViewField")],
    ),
    (
        "ViewFilter",
        &[
            "createdAt",
            "deletedAt",
            "fieldMetadataId",
            "id",
            "operand",
            "positionInViewFilterGroup",
            "relationTargetFieldMetadataId",
            "subFieldName",
            "updatedAt",
            "value",
            "viewFilterGroupId",
            "viewId",
            "workspaceId",
        ],
        &[],
    ),
    (
        "ViewFilterGroup",
        &[
            "createdAt",
            "deletedAt",
            "id",
            "logicalOperator",
            "parentViewFilterGroupId",
            "positionInViewFilterGroup",
            "updatedAt",
            "viewId",
            "workspaceId",
        ],
        &[],
    ),
    (
        "ViewGroup",
        &[
            "createdAt",
            "deletedAt",
            "fieldValue",
            "id",
            "isVisible",
            "position",
            "updatedAt",
            "viewId",
            "workspaceId",
        ],
        &[],
    ),
    (
        "ViewSort",
        &[
            "createdAt",
            "deletedAt",
            "direction",
            "fieldMetadataId",
            "id",
            "relationTargetFieldMetadataId",
            "subFieldName",
            "updatedAt",
            "viewId",
            "workspaceId",
        ],
        &[],
    ),
    ("WidgetConfiguration", &[], &[]),
];

const ROOT_FIELDS: &[(&str, &str)] = &[
    ("objects", "ObjectConnection"),
    ("getPageLayouts", "PageLayout"),
    ("findManyApplications", "Application"),
    ("myConnectedAccounts", "ConnectedAccountPublicDTO"),
    ("frontComponents", "FrontComponent"),
    ("findManyLogicFunctions", "LogicFunction"),
    ("navigationMenuItems", "NavigationMenuItem"),
    ("minimalMetadata", "MinimalMetadata"),
    ("checkUserExists", "CheckUserExist"),
    ("currentUserSessions", "UserSession"),
    ("field", "Field"),
    ("getPageLayout", "PageLayout"),
    ("getPageLayoutTab", "PageLayoutTab"),
    ("getPageLayoutTabs", "PageLayoutTab"),
    ("getPageLayoutWidget", "PageLayoutWidget"),
    ("getPageLayoutWidgets", "PageLayoutWidget"),
    ("getView", "View"),
    ("getViewField", "ViewField"),
    ("getViewFieldGroup", "ViewFieldGroup"),
    ("getViewFieldGroups", "ViewFieldGroup"),
    ("getViewFields", "ViewField"),
    ("getViewFilter", "ViewFilter"),
    ("getViewFilterGroup", "ViewFilterGroup"),
    ("getViewFilterGroups", "ViewFilterGroup"),
    ("getViewFilters", "ViewFilter"),
    ("getViewGroup", "ViewGroup"),
    ("getViewGroups", "ViewGroup"),
    ("getViewSort", "ViewSort"),
    ("getViewSorts", "ViewSort"),
    ("getViews", "View"),
    ("object", "Object"),
];

const ROOT_TYPE_TEXTS: &[(&str, &str)] = &[
    ("addQueryToEventStream", "Boolean!"),
    ("createManyViewFields", "[ViewField!]!"),
    ("createOneField", "Field!"),
    ("createOneIndex", "Index!"),
    ("createOneObject", "Object!"),
    ("createValidationRule", "ValidationRule!"),
    ("createView", "View!"),
    ("createViewField", "ViewField!"),
    ("createViewFilter", "ViewFilter!"),
    ("createViewSort", "ViewSort!"),
    ("createWebhook", "Webhook!"),
    ("deleteOneField", "Field!"),
    ("deleteOneIndex", "Index!"),
    ("deleteOneObject", "Object!"),
    ("deleteValidationRule", "ValidationRule!"),
    ("deleteViewField", "ViewField!"),
    ("deleteWebhook", "Webhook!"),
    ("removeQueryFromEventStream", "Boolean!"),
    ("signIn", "AvailableWorkspacesAndAccessTokens!"),
    ("updateOneField", "Field!"),
    ("updateOneObject", "Object!"),
    ("updateValidationRule", "ValidationRule!"),
    ("updateView", "View!"),
    ("updateViewField", "ViewField!"),
    ("updateViewFilter", "ViewFilter!"),
    ("updateViewSort", "ViewSort!"),
    ("updateWebhook", "Webhook!"),
    ("field", "Field!"),
    ("getPageLayout", "PageLayout"),
    ("getPageLayoutTab", "PageLayoutTab!"),
    ("getPageLayoutTabs", "[PageLayoutTab!]!"),
    ("getPageLayoutWidget", "PageLayoutWidget!"),
    ("getPageLayoutWidgets", "[PageLayoutWidget!]!"),
    ("getView", "View"),
    ("getViewField", "ViewField"),
    ("getViewFieldGroup", "ViewFieldGroup"),
    ("getViewFieldGroups", "[ViewFieldGroup!]!"),
    ("getViewFields", "[ViewField!]!"),
    ("getViewFilter", "ViewFilter"),
    ("getViewFilterGroup", "ViewFilterGroup"),
    ("getViewFilterGroups", "[ViewFilterGroup!]!"),
    ("getViewFilters", "[ViewFilter!]!"),
    ("getViewGroup", "ViewGroup"),
    ("getViewGroups", "[ViewGroup!]!"),
    ("getViewSort", "ViewSort"),
    ("getViewSorts", "[ViewSort!]!"),
    ("getViews", "[View!]!"),
    ("object", "Object!"),
    ("objects", "ObjectConnection!"),
];

const ARG_SPECS: &[ArgSet] = &[
    (
        "objects",
        &[
            ("paging", "CursorPaging!", false, "I:CursorPaging"),
            ("filter", "ObjectFilter!", false, "I:ObjectFilter"),
        ],
    ),
    (
        "checkUserExists",
        &[
            ("email", "String!", true, ""),
            ("captchaToken", "String", false, ""),
        ],
    ),
    (
        "getPageLayouts",
        &[
            ("objectMetadataId", "String", false, ""),
            (
                "pageLayoutType",
                "PageLayoutType",
                false,
                "E:PageLayoutType",
            ),
        ],
    ),
    (
        "trackAnalytics",
        &[
            ("type", "AnalyticsType!", true, "E:AnalyticsType"),
            ("event", "String", false, ""),
            ("name", "String", false, ""),
            ("properties", "JSON", false, ""),
        ],
    ),
    ("currentUserSessions", &[]),
    ("myConnectedAccounts", &[]),
    ("frontComponents", &[]),
    ("navigationMenuItems", &[]),
    ("findManyLogicFunctions", &[]),
    ("minimalMetadata", &[]),
    ("findManyApplications", &[]),
    ("field", &[("id", "UUID!", true, "")]),
    ("getPageLayout", &[("id", "String!", true, "")]),
    ("getPageLayoutTab", &[("id", "String!", true, "")]),
    (
        "getPageLayoutTabs",
        &[("pageLayoutId", "String!", true, "")],
    ),
    ("getPageLayoutWidget", &[("id", "String!", true, "")]),
    (
        "getPageLayoutWidgets",
        &[("pageLayoutTabId", "String!", true, "")],
    ),
    ("getView", &[("id", "String!", true, "")]),
    ("getViewField", &[("id", "String!", true, "")]),
    ("getViewFieldGroup", &[("id", "String!", true, "")]),
    ("getViewFieldGroups", &[("viewId", "String!", true, "")]),
    ("getViewFields", &[("viewId", "String!", true, "")]),
    ("getViewFilter", &[("id", "String!", true, "")]),
    ("getViewFilterGroup", &[("id", "String!", true, "")]),
    ("getViewFilterGroups", &[("viewId", "String", false, "")]),
    ("getViewFilters", &[("viewId", "String", false, "")]),
    ("getViewGroup", &[("id", "String!", true, "")]),
    ("getViewGroups", &[("viewId", "String", false, "")]),
    ("getViewSort", &[("id", "String!", true, "")]),
    ("getViewSorts", &[("viewId", "String", false, "")]),
    (
        "getViews",
        &[
            ("objectMetadataId", "String", false, ""),
            ("viewTypes", "[ViewType!]", false, "E:ViewType"),
        ],
    ),
    ("object", &[("id", "UUID!", true, "")]),
    (
        "addQueryToEventStream",
        &[(
            "input",
            "AddQuerySubscriptionInput!",
            true,
            "I:AddQuerySubscriptionInput",
        )],
    ),
    (
        "createManyViewFields",
        &[(
            "inputs",
            "[CreateViewFieldInput!]!",
            true,
            "I:CreateViewFieldInput",
        )],
    ),
    (
        "createOneField",
        &[(
            "input",
            "CreateOneFieldMetadataInput!",
            true,
            "I:CreateOneFieldMetadataInput",
        )],
    ),
    (
        "createOneIndex",
        &[(
            "input",
            "CreateOneIndexInput!",
            true,
            "I:CreateOneIndexInput",
        )],
    ),
    (
        "createOneObject",
        &[(
            "input",
            "CreateOneObjectInput!",
            true,
            "I:CreateOneObjectInput",
        )],
    ),
    (
        "createValidationRule",
        &[(
            "input",
            "CreateValidationRuleInput!",
            true,
            "I:CreateValidationRuleInput",
        )],
    ),
    (
        "createView",
        &[("input", "CreateViewInput!", true, "I:CreateViewInput")],
    ),
    (
        "createViewField",
        &[(
            "input",
            "CreateViewFieldInput!",
            true,
            "I:CreateViewFieldInput",
        )],
    ),
    (
        "createViewFilter",
        &[(
            "input",
            "CreateViewFilterInput!",
            true,
            "I:CreateViewFilterInput",
        )],
    ),
    (
        "createViewSort",
        &[(
            "input",
            "CreateViewSortInput!",
            true,
            "I:CreateViewSortInput",
        )],
    ),
    (
        "createWebhook",
        &[("input", "CreateWebhookInput!", true, "I:CreateWebhookInput")],
    ),
    (
        "deleteOneField",
        &[(
            "input",
            "DeleteOneFieldInput!",
            true,
            "I:DeleteOneFieldInput",
        )],
    ),
    (
        "deleteOneIndex",
        &[(
            "input",
            "DeleteOneIndexInput!",
            true,
            "I:DeleteOneIndexInput",
        )],
    ),
    (
        "deleteOneObject",
        &[(
            "input",
            "DeleteOneObjectInput!",
            true,
            "I:DeleteOneObjectInput",
        )],
    ),
    ("deleteValidationRule", &[("id", "UUID!", true, "")]),
    (
        "deleteViewField",
        &[(
            "input",
            "DeleteViewFieldInput!",
            true,
            "I:DeleteViewFieldInput",
        )],
    ),
    ("deleteWebhook", &[("id", "UUID!", true, "")]),
    (
        "removeQueryFromEventStream",
        &[(
            "input",
            "RemoveQueryFromEventStreamInput!",
            true,
            "I:RemoveQueryFromEventStreamInput",
        )],
    ),
    (
        "signIn",
        &[
            ("email", "String!", true, ""),
            ("password", "String!", true, ""),
            ("captchaToken", "String", false, ""),
            ("locale", "String", false, ""),
            ("verifyEmailRedirectPath", "String", false, ""),
        ],
    ),
    (
        "updateOneField",
        &[(
            "input",
            "UpdateOneFieldMetadataInput!",
            true,
            "I:UpdateOneFieldMetadataInput",
        )],
    ),
    (
        "updateOneObject",
        &[(
            "input",
            "UpdateOneObjectInput!",
            true,
            "I:UpdateOneObjectInput",
        )],
    ),
    (
        "updateValidationRule",
        &[(
            "input",
            "UpdateValidationRuleInput!",
            true,
            "I:UpdateValidationRuleInput",
        )],
    ),
    (
        "updateView",
        &[
            ("id", "String!", true, ""),
            ("input", "UpdateViewInput!", true, "I:UpdateViewInput"),
        ],
    ),
    (
        "updateViewField",
        &[(
            "input",
            "UpdateViewFieldInput!",
            true,
            "I:UpdateViewFieldInput",
        )],
    ),
    (
        "updateViewFilter",
        &[(
            "input",
            "UpdateViewFilterInput!",
            true,
            "I:UpdateViewFilterInput",
        )],
    ),
    (
        "updateViewSort",
        &[(
            "input",
            "UpdateViewSortInput!",
            true,
            "I:UpdateViewSortInput",
        )],
    ),
    (
        "updateWebhook",
        &[("input", "UpdateWebhookInput!", true, "I:UpdateWebhookInput")],
    ),
];

const ENUM_VALUES: &[(&str, &[&str])] = &[
    (
        "PageLayoutType",
        &[
            "RECORD_INDEX",
            "RECORD_PAGE",
            "DASHBOARD",
            "STANDALONE_PAGE",
            "RECORD_FORM",
        ],
    ),
    ("AnalyticsType", &["PAGEVIEW", "TRACK"]),
    (
        "AggregateOperations",
        &[
            "MIN",
            "MAX",
            "AVG",
            "SUM",
            "COUNT",
            "COUNT_UNIQUE_VALUES",
            "COUNT_EMPTY",
            "COUNT_NOT_EMPTY",
            "COUNT_TRUE",
            "COUNT_FALSE",
            "PERCENTAGE_EMPTY",
            "PERCENTAGE_NOT_EMPTY",
        ],
    ),
    (
        "FieldMetadataType",
        &[
            "ACTOR",
            "ADDRESS",
            "ARRAY",
            "BOOLEAN",
            "CURRENCY",
            "DATE",
            "DATE_TIME",
            "EMAILS",
            "FILES",
            "FULL_NAME",
            "LINKS",
            "MORPH_RELATION",
            "MULTI_SELECT",
            "NUMBER",
            "NUMERIC",
            "PHONES",
            "POSITION",
            "RATING",
            "RAW_JSON",
            "RELATION",
            "RICH_TEXT",
            "SELECT",
            "TEXT",
            "TS_VECTOR",
            "UUID",
        ],
    ),
    ("IndexType", &["BTREE", "GIN"]),
    (
        "ObjectOpenRecordIn",
        &["SIDE_PANEL", "RECORD_PAGE", "USER_CHOICE"],
    ),
    ("ViewCalendarLayout", &["DAY", "WEEK", "MONTH"]),
    (
        "ViewFilterOperand",
        &[
            "IS",
            "IS_NOT_NULL",
            "IS_NOT",
            "LESS_THAN_OR_EQUAL",
            "GREATER_THAN_OR_EQUAL",
            "IS_BEFORE",
            "IS_AFTER",
            "CONTAINS",
            "DOES_NOT_CONTAIN",
            "IS_EMPTY",
            "IS_NOT_EMPTY",
            "IS_RELATIVE",
            "IS_IN_PAST",
            "IS_IN_FUTURE",
            "IS_TODAY",
            "VECTOR_SEARCH",
        ],
    ),
    ("ViewKey", &["INDEX"]),
    ("ViewOpenRecordIn", &["SIDE_PANEL", "RECORD_PAGE"]),
    ("ViewSortDirection", &["ASC", "DESC"]),
    (
        "ViewType",
        &[
            "TABLE",
            "KANBAN",
            "CALENDAR",
            "LIST",
            "FIELDS_WIDGET",
            "TABLE_WIDGET",
            "KANBAN_WIDGET",
            "LIST_WIDGET",
            "CALENDAR_WIDGET",
        ],
    ),
    ("ViewVisibility", &["WORKSPACE", "UNLISTED"]),
];

const INPUT_TYPES: &[InputEntry] = &[
    (
        "AddQuerySubscriptionInput",
        &[
            ("eventStreamId", "String!", true, ""),
            ("queryId", "String!", true, ""),
            ("operationSignature", "JSON!", true, ""),
        ],
    ),
    (
        "BooleanFieldComparison",
        &[
            ("is", "Boolean", false, ""),
            ("isNot", "Boolean", false, ""),
        ],
    ),
    (
        "CreateFieldInput",
        &[
            ("type", "FieldMetadataType!", true, "E:FieldMetadataType"),
            ("name", "String!", true, ""),
            ("label", "String!", true, ""),
            ("description", "String", false, ""),
            ("icon", "String", false, ""),
            ("isActive", "Boolean", false, ""),
            ("isSystem", "Boolean", false, ""),
            ("isUIEditable", "Boolean", false, ""),
            ("isUIReadOnly", "Boolean", false, ""),
            ("isNullable", "Boolean", false, ""),
            ("isUnique", "Boolean", false, ""),
            ("isSearchable", "Boolean", false, ""),
            ("isAuditLogged", "Boolean", false, ""),
            ("defaultValue", "JSON", false, ""),
            ("options", "JSON", false, ""),
            ("settings", "JSON", false, ""),
            ("objectMetadataId", "UUID!", true, ""),
            ("isLabelSyncedWithName", "Boolean", false, ""),
            ("isRemoteCreation", "Boolean", false, ""),
            ("relationCreationPayload", "JSON", false, ""),
            ("morphRelationsCreationPayload", "[JSON!]", false, ""),
        ],
    ),
    (
        "CreateIndexFieldInput",
        &[
            ("fieldMetadataId", "UUID!", true, ""),
            ("subFieldName", "String", false, ""),
        ],
    ),
    (
        "CreateIndexInput",
        &[
            ("objectMetadataId", "UUID!", true, ""),
            (
                "fields",
                "[CreateIndexFieldInput!]!",
                true,
                "I:CreateIndexFieldInput",
            ),
            ("indexType", "IndexType!", false, "E:IndexType"),
        ],
    ),
    (
        "CreateObjectInput",
        &[
            ("nameSingular", "String!", true, ""),
            ("namePlural", "String!", true, ""),
            ("labelSingular", "String!", true, ""),
            ("labelPlural", "String!", true, ""),
            ("description", "String", false, ""),
            ("icon", "String", false, ""),
            ("shortcut", "String", false, ""),
            ("color", "String", false, ""),
            ("skipNameField", "Boolean", false, ""),
            ("isRemote", "Boolean", false, ""),
            ("primaryKeyColumnType", "String", false, ""),
            ("primaryKeyFieldMetadataSettings", "JSON", false, ""),
            ("isLabelSyncedWithName", "Boolean", false, ""),
        ],
    ),
    (
        "CreateOneFieldMetadataInput",
        &[("field", "CreateFieldInput!", true, "I:CreateFieldInput")],
    ),
    (
        "CreateOneIndexInput",
        &[("index", "CreateIndexInput!", true, "I:CreateIndexInput")],
    ),
    (
        "CreateOneObjectInput",
        &[("object", "CreateObjectInput!", true, "I:CreateObjectInput")],
    ),
    (
        "CreateValidationRuleInput",
        &[
            ("objectMetadataId", "UUID!", true, ""),
            ("errorFieldMetadataId", "UUID", false, ""),
            ("name", "String!", true, ""),
            ("description", "String", false, ""),
            ("icon", "String", false, ""),
            ("expression", "String!", true, ""),
            ("message", "String!", true, ""),
            ("isActive", "Boolean", false, ""),
        ],
    ),
    (
        "CreateViewFieldInput",
        &[
            ("id", "UUID", false, ""),
            ("fieldMetadataId", "UUID!", true, ""),
            ("viewId", "UUID!", true, ""),
            ("isVisible", "Boolean", false, ""),
            ("isCanonical", "Boolean", false, ""),
            ("size", "Float", false, ""),
            ("position", "Float", false, ""),
            (
                "aggregateOperation",
                "AggregateOperations",
                false,
                "E:AggregateOperations",
            ),
            ("viewFieldGroupId", "UUID", false, ""),
            ("relationTargetFieldMetadataId", "UUID", false, ""),
        ],
    ),
    (
        "CreateViewFilterInput",
        &[
            ("id", "UUID", false, ""),
            ("fieldMetadataId", "UUID!", true, ""),
            ("operand", "ViewFilterOperand", false, "E:ViewFilterOperand"),
            ("value", "JSON!", true, ""),
            ("viewFilterGroupId", "UUID", false, ""),
            ("positionInViewFilterGroup", "Float", false, ""),
            ("subFieldName", "String", false, ""),
            ("relationTargetFieldMetadataId", "UUID", false, ""),
            ("viewId", "UUID!", true, ""),
        ],
    ),
    (
        "CreateViewInput",
        &[
            ("id", "UUID", false, ""),
            ("name", "String!", true, ""),
            ("objectMetadataId", "UUID!", true, ""),
            ("type", "ViewType", false, "E:ViewType"),
            ("key", "ViewKey", false, "E:ViewKey"),
            ("icon", "String!", true, ""),
            ("position", "Float", false, ""),
            ("isCompact", "Boolean", false, ""),
            ("shouldHideEmptyGroups", "Boolean", false, ""),
            ("shouldDisplayGroupsAsTabs", "Boolean", false, ""),
            ("kanbanColumnWidth", "Int", false, ""),
            ("groupLoadLimit", "Int", false, ""),
            (
                "openRecordIn",
                "ViewOpenRecordIn",
                false,
                "E:ViewOpenRecordIn",
            ),
            (
                "kanbanAggregateOperation",
                "AggregateOperations",
                false,
                "E:AggregateOperations",
            ),
            ("kanbanAggregateOperationFieldMetadataId", "UUID", false, ""),
            ("anyFieldFilterValue", "String", false, ""),
            (
                "calendarLayout",
                "ViewCalendarLayout",
                false,
                "E:ViewCalendarLayout",
            ),
            ("calendarFieldMetadataId", "UUID", false, ""),
            ("calendarEndFieldMetadataId", "UUID", false, ""),
            ("mainGroupByFieldMetadataId", "UUID", false, ""),
            ("visibility", "ViewVisibility", false, "E:ViewVisibility"),
        ],
    ),
    (
        "CreateViewSortInput",
        &[
            ("id", "UUID", false, ""),
            ("fieldMetadataId", "UUID!", true, ""),
            (
                "direction",
                "ViewSortDirection",
                false,
                "E:ViewSortDirection",
            ),
            ("subFieldName", "String", false, ""),
            ("relationTargetFieldMetadataId", "UUID", false, ""),
            ("viewId", "UUID!", true, ""),
        ],
    ),
    (
        "CreateWebhookInput",
        &[
            ("id", "UUID", false, ""),
            ("targetUrl", "String!", true, ""),
            ("operations", "[String!]!", true, ""),
            ("description", "String", false, ""),
            ("secret", "String", false, ""),
            ("roleId", "UUID!", true, ""),
        ],
    ),
    (
        "CursorPaging",
        &[
            ("before", "ConnectionCursor", false, ""),
            ("after", "ConnectionCursor", false, ""),
            ("first", "Int", false, ""),
            ("last", "Int", false, ""),
        ],
    ),
    ("DeleteOneFieldInput", &[("id", "UUID!", true, "")]),
    ("DeleteOneIndexInput", &[("id", "UUID!", true, "")]),
    ("DeleteOneObjectInput", &[("id", "UUID!", true, "")]),
    ("DeleteViewFieldInput", &[("id", "UUID!", true, "")]),
    (
        "FieldFilter",
        &[
            ("and", "[FieldFilter!]", false, "I:FieldFilter"),
            ("or", "[FieldFilter!]", false, "I:FieldFilter"),
            (
                "id",
                "UUIDFilterComparison",
                false,
                "I:UUIDFilterComparison",
            ),
            (
                "isActive",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "isSystem",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "isUIEditable",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "isUIReadOnly",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "objectMetadataId",
                "UUIDFilterComparison",
                false,
                "I:UUIDFilterComparison",
            ),
        ],
    ),
    (
        "IndexFilter",
        &[
            ("and", "[IndexFilter!]", false, "I:IndexFilter"),
            ("or", "[IndexFilter!]", false, "I:IndexFilter"),
            (
                "id",
                "UUIDFilterComparison",
                false,
                "I:UUIDFilterComparison",
            ),
        ],
    ),
    (
        "MetadataTranslationOverrideInput",
        &[
            ("locale", "String!", true, ""),
            ("property", "String!", true, ""),
            ("value", "String", false, ""),
        ],
    ),
    (
        "ObjectFilter",
        &[
            ("and", "[ObjectFilter!]", false, "I:ObjectFilter"),
            ("or", "[ObjectFilter!]", false, "I:ObjectFilter"),
            (
                "id",
                "UUIDFilterComparison",
                false,
                "I:UUIDFilterComparison",
            ),
            (
                "universalIdentifier",
                "UUIDFilterComparison",
                false,
                "I:UUIDFilterComparison",
            ),
            (
                "isActive",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "isRemote",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "isSearchable",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "isSystem",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "isUICreatable",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "isUIEditable",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
            (
                "isUIReadOnly",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
            ),
        ],
    ),
    (
        "RemoveQueryFromEventStreamInput",
        &[
            ("eventStreamId", "String!", true, ""),
            ("queryId", "String!", true, ""),
        ],
    ),
    (
        "UUIDFilterComparison",
        &[
            ("is", "Boolean", false, ""),
            ("isNot", "Boolean", false, ""),
            ("eq", "UUID", false, ""),
            ("neq", "UUID", false, ""),
            ("gt", "UUID", false, ""),
            ("gte", "UUID", false, ""),
            ("lt", "UUID", false, ""),
            ("lte", "UUID", false, ""),
            ("like", "UUID", false, ""),
            ("notLike", "UUID", false, ""),
            ("iLike", "UUID", false, ""),
            ("notILike", "UUID", false, ""),
            ("in", "[UUID!]", false, ""),
            ("notIn", "[UUID!]", false, ""),
        ],
    ),
    (
        "UpdateFieldInput",
        &[
            ("universalIdentifier", "String", false, ""),
            ("name", "String", false, ""),
            ("label", "String", false, ""),
            ("description", "String", false, ""),
            ("icon", "String", false, ""),
            ("isActive", "Boolean", false, ""),
            ("isSystem", "Boolean", false, ""),
            ("isUIEditable", "Boolean", false, ""),
            ("isUIReadOnly", "Boolean", false, ""),
            ("isNullable", "Boolean", false, ""),
            ("isUnique", "Boolean", false, ""),
            ("isSearchable", "Boolean", false, ""),
            ("isAuditLogged", "Boolean", false, ""),
            ("defaultValue", "JSON", false, ""),
            ("options", "JSON", false, ""),
            ("settings", "JSON", false, ""),
            ("objectMetadataId", "UUID", false, ""),
            ("isLabelSyncedWithName", "Boolean", false, ""),
            ("morphRelationsUpdatePayload", "[JSON!]", false, ""),
            (
                "translations",
                "[MetadataTranslationOverrideInput!]",
                false,
                "I:MetadataTranslationOverrideInput",
            ),
        ],
    ),
    (
        "UpdateObjectPayload",
        &[
            ("labelSingular", "String", false, ""),
            ("labelPlural", "String", false, ""),
            ("nameSingular", "String", false, ""),
            ("namePlural", "String", false, ""),
            ("description", "String", false, ""),
            ("icon", "String", false, ""),
            ("shortcut", "String", false, ""),
            ("color", "String", false, ""),
            ("isActive", "Boolean", false, ""),
            ("labelIdentifierFieldMetadataId", "UUID", false, ""),
            ("imageIdentifierFieldMetadataId", "UUID", false, ""),
            ("isLabelSyncedWithName", "Boolean", false, ""),
            ("isSearchable", "Boolean", false, ""),
            (
                "openRecordIn",
                "ObjectOpenRecordIn",
                false,
                "E:ObjectOpenRecordIn",
            ),
            (
                "translations",
                "[MetadataTranslationOverrideInput!]",
                false,
                "I:MetadataTranslationOverrideInput",
            ),
        ],
    ),
    (
        "UpdateOneFieldMetadataInput",
        &[
            ("id", "UUID!", true, ""),
            ("update", "UpdateFieldInput!", true, "I:UpdateFieldInput"),
        ],
    ),
    (
        "UpdateOneObjectInput",
        &[
            (
                "update",
                "UpdateObjectPayload!",
                true,
                "I:UpdateObjectPayload",
            ),
            ("id", "UUID!", true, ""),
        ],
    ),
    (
        "UpdateValidationRuleInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateValidationRuleInputUpdates!",
                true,
                "I:UpdateValidationRuleInputUpdates",
            ),
        ],
    ),
    (
        "UpdateValidationRuleInputUpdates",
        &[
            ("errorFieldMetadataId", "UUID", false, ""),
            ("name", "String", false, ""),
            ("description", "String", false, ""),
            ("icon", "String", false, ""),
            ("expression", "String", false, ""),
            ("message", "String", false, ""),
            ("isActive", "Boolean", false, ""),
        ],
    ),
    (
        "UpdateViewFieldInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateViewFieldInputUpdates!",
                true,
                "I:UpdateViewFieldInputUpdates",
            ),
        ],
    ),
    (
        "UpdateViewFieldInputUpdates",
        &[
            ("isVisible", "Boolean", false, ""),
            ("size", "Float", false, ""),
            ("position", "Float", false, ""),
            (
                "aggregateOperation",
                "AggregateOperations",
                false,
                "E:AggregateOperations",
            ),
            ("viewFieldGroupId", "UUID", false, ""),
            ("relationTargetFieldMetadataId", "UUID", false, ""),
        ],
    ),
    (
        "UpdateViewFilterInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateViewFilterInputUpdates!",
                true,
                "I:UpdateViewFilterInputUpdates",
            ),
        ],
    ),
    (
        "UpdateViewFilterInputUpdates",
        &[
            ("fieldMetadataId", "UUID", false, ""),
            ("operand", "ViewFilterOperand", false, "E:ViewFilterOperand"),
            ("value", "JSON", false, ""),
            ("viewFilterGroupId", "UUID", false, ""),
            ("positionInViewFilterGroup", "Float", false, ""),
            ("subFieldName", "String", false, ""),
            ("relationTargetFieldMetadataId", "UUID", false, ""),
        ],
    ),
    (
        "UpdateViewInput",
        &[
            ("id", "UUID", false, ""),
            ("name", "String", false, ""),
            ("type", "ViewType", false, "E:ViewType"),
            ("icon", "String", false, ""),
            ("position", "Float", false, ""),
            ("isCompact", "Boolean", false, ""),
            (
                "openRecordIn",
                "ViewOpenRecordIn",
                false,
                "E:ViewOpenRecordIn",
            ),
            (
                "kanbanAggregateOperation",
                "AggregateOperations",
                false,
                "E:AggregateOperations",
            ),
            ("kanbanAggregateOperationFieldMetadataId", "UUID", false, ""),
            ("anyFieldFilterValue", "String", false, ""),
            (
                "calendarLayout",
                "ViewCalendarLayout",
                false,
                "E:ViewCalendarLayout",
            ),
            ("calendarFieldMetadataId", "UUID", false, ""),
            ("calendarEndFieldMetadataId", "UUID", false, ""),
            ("visibility", "ViewVisibility", false, "E:ViewVisibility"),
            ("mainGroupByFieldMetadataId", "UUID", false, ""),
            ("shouldHideEmptyGroups", "Boolean", false, ""),
            ("shouldDisplayGroupsAsTabs", "Boolean", false, ""),
            ("kanbanColumnWidth", "Int", false, ""),
            ("groupLoadLimit", "Int", false, ""),
            (
                "translations",
                "[MetadataTranslationOverrideInput!]",
                false,
                "I:MetadataTranslationOverrideInput",
            ),
        ],
    ),
    (
        "UpdateViewSortInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateViewSortInputUpdates!",
                true,
                "I:UpdateViewSortInputUpdates",
            ),
        ],
    ),
    (
        "UpdateViewSortInputUpdates",
        &[
            (
                "direction",
                "ViewSortDirection",
                false,
                "E:ViewSortDirection",
            ),
            ("subFieldName", "String", false, ""),
            ("relationTargetFieldMetadataId", "UUID", false, ""),
        ],
    ),
    (
        "UpdateWebhookInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateWebhookInputUpdates!",
                true,
                "I:UpdateWebhookInputUpdates",
            ),
        ],
    ),
    (
        "UpdateWebhookInputUpdates",
        &[
            ("targetUrl", "String", false, ""),
            ("operations", "[String!]", false, ""),
            ("description", "String", false, ""),
            ("secret", "String", false, ""),
            ("roleId", "UUID", false, ""),
        ],
    ),
];

pub struct ValidationOutcome {
    pub errors: Vec<GraphQlError>,
    pub coerce: bool,
    coercion: Vec<GraphQlError>,
}

fn registry(type_name: &str) -> Option<(FieldList, ChildList)> {
    TYPE_REGISTRY
        .iter()
        .find(|(name, _, _)| *name == type_name)
        .map(|(_, fields, children)| (*fields, *children))
}

fn child_type(children: ChildList, field: &str) -> Option<&'static str> {
    children
        .iter()
        .find(|(name, _)| *name == field)
        .map(|(_, child)| *child)
}

fn enum_has(enum_name: &str, value: &str) -> bool {
    ENUM_VALUES
        .iter()
        .find(|(name, _)| *name == enum_name)
        .is_some_and(|(_, values)| values.contains(&value))
}

fn owner(field: &str, is_mutation: bool) -> String {
    if is_mutation {
        format!("Mutation.{field}")
    } else {
        format!("Query.{field}")
    }
}

fn input_fields(type_name: &str) -> Option<InputSet> {
    INPUT_TYPES
        .iter()
        .find(|(name, _)| *name == type_name)
        .map(|(_, fields)| *fields)
}

fn bare_type(type_ref: &str) -> &str {
    let mut text = type_ref;
    while let Some(rest) = text.strip_suffix('!') {
        text = rest;
    }
    text
}

fn named_type(type_ref: &str) -> &str {
    let mut text = bare_type(type_ref);
    loop {
        let Some(rest) = text.strip_prefix('[') else {
            return text;
        };
        text = bare_type(rest.strip_suffix(']').unwrap_or(rest));
    }
}

fn element_type(type_ref: &str) -> &str {
    let mut text = bare_type(type_ref);
    loop {
        let Some(rest) = text.strip_prefix('[') else {
            return text;
        };
        text = bare_type(rest.strip_suffix(']').unwrap_or(rest));
    }
}

fn is_list_type(type_ref: &str) -> bool {
    bare_type(type_ref).starts_with('[')
}

fn is_required(type_ref: &str) -> bool {
    type_ref.ends_with('!')
}

fn variable_argument(raw: &str, argument: &str) -> Option<String> {
    let bytes = raw.as_bytes();
    let mut search = 0;

    while let Some(offset) = raw[search..].find(argument) {
        let start = search + offset;
        let end = start + argument.len();
        let boundary_before = start == 0 || !is_identifier_byte(bytes[start - 1]);
        let boundary_after = end == bytes.len() || !is_identifier_byte(bytes[end]);

        if boundary_before && boundary_after {
            let mut cursor = end;
            while cursor < bytes.len() && (bytes[cursor] as char).is_whitespace() {
                cursor += 1;
            }
            if cursor < bytes.len() && bytes[cursor] == b':' {
                cursor += 1;
                while cursor < bytes.len() && (bytes[cursor] as char).is_whitespace() {
                    cursor += 1;
                }
                if cursor < bytes.len() && bytes[cursor] == b'$' {
                    cursor += 1;
                    let name_start = cursor;
                    while cursor < bytes.len() && is_identifier_byte(bytes[cursor]) {
                        cursor += 1;
                    }
                    return Some(raw[name_start..cursor].to_string());
                }
            }
        }

        search = end;
    }

    None
}

fn from_variable(raw: &str, argument: &str) -> bool {
    variable_argument(raw, argument).is_some()
}

fn declared_type(raw: &str, variable: &str) -> Option<String> {
    let mut search = 0;

    while let Some(offset) = raw[search..].find('$') {
        let start = search + offset;
        let end = start + 1 + variable.len();
        if raw.get(start + 1..end) != Some(variable) {
            search = end;
            continue;
        }
        let mut cursor = end;
        while cursor < raw.len() && raw.as_bytes()[cursor] == b':' {
            cursor += 1;
            while cursor < raw.len() && raw.as_bytes()[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            let type_start = cursor;
            let bytes = raw.as_bytes();
            while cursor < bytes.len()
                && (is_identifier_byte(bytes[cursor])
                    || bytes[cursor] == b'!'
                    || bytes[cursor] == b'['
                    || bytes[cursor] == b']')
            {
                cursor += 1;
            }
            if cursor > type_start {
                return Some(raw[type_start..cursor].to_string());
            }
        }
        search = end;
    }

    None
}

fn is_identifier_byte(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric()
}

fn type_compatible(declared: &str, expected: &str) -> bool {
    let declared = declared.trim();
    let expected = expected.trim();

    if is_required(expected) {
        return is_required(declared)
            && type_compatible(element_type(declared), element_type(expected));
    }
    if is_required(declared) {
        return type_compatible(bare_type(declared), expected);
    }
    if is_list_type(expected) {
        return is_list_type(declared)
            && type_compatible(element_type(declared), element_type(expected));
    }
    !is_list_type(declared) && declared == expected
}

fn position_compatible(declared: &str, expected: &str, location_has_default: bool) -> bool {
    if type_compatible(declared, expected) {
        return true;
    }

    location_has_default && !is_required(declared) && type_compatible(declared, bare_type(expected))
}

fn edit_distance(word: &str, option: &str, limit: usize) -> usize {
    let left: Vec<char> = word.chars().flat_map(char::to_lowercase).collect();
    let right: Vec<char> = option.chars().flat_map(char::to_lowercase).collect();

    if left.len().abs_diff(right.len()) > limit {
        return limit + 1;
    }

    let mut previous: Vec<usize> = (0..=right.len()).collect();
    let mut current = vec![0usize; right.len() + 1];

    for (row, left_char) in left.iter().enumerate() {
        current[0] = row + 1;

        for (column, right_char) in right.iter().enumerate() {
            let substitution = previous[column] + usize::from(left_char != right_char);
            let deletion = previous[column + 1] + 1;
            let insertion = current[column] + 1;
            current[column + 1] = substitution.min(deletion).min(insertion);
        }

        std::mem::swap(&mut previous, &mut current);
    }

    previous[right.len()]
}

fn did_you_mean(word: &str, options: &[&str]) -> String {
    let threshold = word.chars().count() / 2 + 1;
    let mut matches: Vec<(usize, &str)> = options
        .iter()
        .filter(|option| !option.eq_ignore_ascii_case(word))
        .map(|option| (edit_distance(word, option, threshold), *option))
        .filter(|(distance, _)| *distance <= threshold)
        .collect();

    matches.sort_by(|left, right| {
        left.0
            .cmp(&right.0)
            .then(right.1.chars().count().cmp(&left.1.chars().count()))
            .then(left.1.cmp(right.1))
    });
    matches.truncate(5);

    let quoted: Vec<String> = matches
        .iter()
        .map(|(_, option)| format!("\"{option}\""))
        .collect();
    let Some((last, head)) = quoted.split_last() else {
        return String::new();
    };
    let joined = match head {
        [] => last.clone(),
        [only] => format!("{only} or {last}"),
        _ => format!("{}, or {}", head.join(", "), last),
    };

    format!(" Did you mean {joined}?")
}

fn scalar_message(type_name: &str, value: &Value) -> Option<String> {
    match type_name {
        "String" if !value.is_string() => Some(format!(
            "String cannot represent a non string value: {value}"
        )),
        "Int" if !value.is_i64() && !value.is_u64() => {
            Some(format!("Int cannot represent non-integer value: {value}"))
        }
        "Float" if !value.is_number() => {
            Some(format!("Float cannot represent non numeric value: {value}"))
        }
        "Boolean" if !value.is_boolean() => Some(format!(
            "Boolean cannot represent a non boolean value: {value}"
        )),
        "ID" if !value.is_string() && !value.is_i64() && !value.is_u64() => Some(format!(
            "ID cannot represent a non-string and non-integer value: {value}"
        )),
        _ => None,
    }
}

fn push(outcome: &mut ValidationOutcome, from_var: bool, message: String) {
    if from_var {
        outcome.coercion.push(GraphQlError::user_input(message));
    } else {
        outcome.errors.push(GraphQlError::validation(message));
    }
}

fn validate_selection(
    selection: &[FieldSelection],
    type_name: &str,
    errors: &mut Vec<GraphQlError>,
) {
    let Some((fields, children)) = registry(type_name) else {
        return;
    };

    for field in selection {
        if field.name == TYPENAME {
            continue;
        }

        if !fields.contains(&field.name.as_str()) {
            errors.push(GraphQlError::validation(format!(
                "Cannot query field \"{}\" on type \"{type_name}\".{}",
                field.name,
                did_you_mean(&field.name, fields)
            )));
            continue;
        }

        if field.selection.is_empty() {
            continue;
        }

        if let Some(child) = child_type(children, &field.name) {
            validate_selection(&field.selection, child, errors);
        }
    }
}

fn validate_input_value(
    value: &Value,
    type_ref: &str,
    kind: &str,
    from_var: bool,
    outcome: &mut ValidationOutcome,
) {
    if value.is_null() {
        return;
    }

    if is_list_type(type_ref) {
        match value {
            Value::Array(items) => {
                for item in items {
                    validate_input_value(item, element_type(type_ref), kind, from_var, outcome);
                }
            }
            other => validate_input_value(other, element_type(type_ref), kind, from_var, outcome),
        }

        return;
    }

    if let Some(enum_name) = kind.strip_prefix("E:") {
        if let Some(text) = value.as_str() {
            if !enum_has(enum_name, text) {
                push(
                    outcome,
                    from_var,
                    format!("Value \"{text}\" does not exist in \"{enum_name}\" enum."),
                );
            }
        } else {
            push(
                outcome,
                from_var,
                format!("Expected value of type \"{type_ref}\", found {value}."),
            );
        }

        return;
    }

    if let Some(input_name) = kind.strip_prefix("I:") {
        validate_input_object(value, input_name, type_ref, from_var, outcome);
        return;
    }

    if let Some(message) = scalar_message(named_type(type_ref), value) {
        push(outcome, from_var, message);
    }
}

fn validate_input_object(
    value: &Value,
    input_name: &str,
    type_ref: &str,
    from_var: bool,
    outcome: &mut ValidationOutcome,
) {
    let Some(fields) = input_fields(input_name) else {
        return;
    };

    let Some(object) = value.as_object() else {
        push(
            outcome,
            from_var,
            if from_var {
                format!("Expected type \"{input_name}\" to be an object.")
            } else {
                format!("Expected value of type \"{type_ref}\", found {value}.")
            },
        );

        return;
    };

    let known: Vec<&str> = fields.iter().map(|(name, _, _, _)| *name).collect();

    for (name, type_ref, required, _) in fields {
        if *required && !object.contains_key(*name) {
            push(
                outcome,
                from_var,
                format!(
                    "Field \"{}\" of required type \"{type_ref}\" was not provided.",
                    if from_var {
                        name.to_string()
                    } else {
                        format!("{input_name}.{name}")
                    }
                ),
            );
        }
    }

    for (key, item) in object {
        let Some(&(_, field_type, _, field_kind)) =
            fields.iter().find(|(name, _, _, _)| *name == key)
        else {
            push(
                outcome,
                from_var,
                format!(
                    "Field \"{key}\" is not defined by type \"{input_name}\".{}",
                    did_you_mean(key, &known)
                ),
            );
            continue;
        };

        validate_input_value(item, field_type, field_kind, from_var, outcome);
    }
}

fn validate_arguments(
    field: &FieldSelection,
    is_mutation: bool,
    raw: &str,
    variables: &Value,
    outcome: &mut ValidationOutcome,
) {
    let Some(spec) = ARG_SPECS
        .iter()
        .find(|(name, _)| *name == field.name)
        .map(|(_, args)| *args)
    else {
        return;
    };

    let known: Vec<&str> = spec.iter().map(|(name, _, _, _)| *name).collect();

    for (name, _) in &field.arguments {
        if !spec.iter().any(|(arg, ..)| *arg == name) {
            outcome.errors.push(GraphQlError::validation(format!(
                "Unknown argument \"{name}\" on field \"{}\".{}",
                owner(&field.name, is_mutation),
                did_you_mean(name, &known)
            )));
        }
    }

    for (arg, type_ref, required, kind) in spec {
        let variable = variable_argument(raw, arg);
        let from_var = variable.is_some();

        let Some(value) = field.argument(arg) else {
            if *required {
                outcome.errors.push(GraphQlError::validation(format!(
                    "Field \"{}\" argument \"{arg}\" of type \"{type_ref}\" is required, but it was not provided.",
                    field.name
                )));
            }
            continue;
        };

        if let Some(name) = &variable {
            if let Some(declared) = declared_type(raw, name) {
                if !position_compatible(&declared, type_ref, is_required(type_ref) && !*required) {
                    outcome.errors.push(GraphQlError::validation(format!(
                        "Variable \"${name}\" of type \"{declared}\" used in position expecting type \"{type_ref}\"."
                    )));
                }
            }
        }

        if value.is_null() {
            if !is_required(type_ref) {
                continue;
            }
            let Some(name) = &variable else {
                outcome.errors.push(GraphQlError::validation(format!(
                    "Expected value of type \"{type_ref}\", found null."
                )));
                continue;
            };
            let message = if variables.get(name).is_some() {
                format!("Variable \"${name}\" of non-null type \"{type_ref}\" must not be null.")
            } else {
                format!("Variable \"${name}\" of required type \"{type_ref}\" was not provided.")
            };
            outcome.coercion.push(GraphQlError::user_input(message));
            continue;
        }

        validate_input_value(value, type_ref, kind, from_var, outcome);
    }
}

pub fn is_validated_root(field: &str) -> bool {
    ROOT_FIELDS.iter().any(|(name, _)| *name == field)
        || ARG_SPECS.iter().any(|(name, _)| *name == field)
}

pub fn validate(
    field: &FieldSelection,
    kind: OperationKind,
    raw: &str,
    variables: &Value,
) -> ValidationOutcome {
    let mut outcome = ValidationOutcome {
        errors: Vec::new(),
        coerce: false,
        coercion: Vec::new(),
    };
    validate_arguments(
        field,
        kind == OperationKind::Mutation,
        raw,
        variables,
        &mut outcome,
    );

    if field.selection.is_empty() {
        if let Some((_, type_ref)) = ROOT_TYPE_TEXTS.iter().find(|(name, _)| *name == field.name) {
            if !SCALAR_TYPES.contains(&named_type(type_ref)) {
                outcome.errors.push(GraphQlError::validation(format!(
                    "Field \"{}\" of type \"{type_ref}\" must have a selection of subfields. Did you mean \"{} {{ ... }}\"?",
                    field.name, field.name
                )));
            }
        }
    } else if let Some((_, type_name)) = ROOT_FIELDS.iter().find(|(name, _)| *name == field.name) {
        validate_selection(&field.selection, type_name, &mut outcome.errors);
    }

    if outcome.errors.is_empty() {
        outcome.coerce = !outcome.coercion.is_empty();
        outcome.errors.append(&mut outcome.coercion);
    }

    outcome
}

pub fn response_status(coerce: bool) -> axum::http::StatusCode {
    if coerce {
        axum::http::StatusCode::BAD_REQUEST
    } else {
        axum::http::StatusCode::OK
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use serde_json::Value;

    use super::*;
    use crate::metadata::api::errors::BAD_USER_INPUT;
    use crate::metadata::api::errors::GRAPHQL_VALIDATION_FAILED;
    use crate::metadata::api::graphql::parse_request;
    use crate::metadata::api::graphql::select_operation;
    use crate::metadata::api::graphql::GraphqlRequestBody;

    fn probe(query: &str, variables: Value) -> (Vec<(String, Option<String>)>, bool) {
        let body = GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(variables),
            extensions: None,
        };
        let raw = query.to_string();
        let request = parse_request(body).expect("parse");
        let selected = select_operation(&request).expect("select");
        let outcome = validate(&selected.field, selected.kind, &raw, &request.variables);
        let shaped = outcome
            .errors
            .iter()
            .map(|error| {
                (
                    error.code.to_string(),
                    error
                        .extensions
                        .get("subCode")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                )
            })
            .collect();
        (shaped, outcome.coerce)
    }

    #[test]
    fn unknown_subfield_is_rejected_with_the_concrete_type_name() {
        let (codes, coerce) = probe(
            "query{ objects(paging:{first:1}, filter:{}){ bogusZzz } }",
            json!({}),
        );
        assert_eq!(codes[0].0, GRAPHQL_VALIDATION_FAILED);
        assert!(!coerce);
    }

    #[test]
    fn total_count_is_rejected_on_the_metadata_object_connection() {
        let (codes, coerce) = probe(
            "query{ objects(paging:{first:1}, filter:{}){ totalCount } }",
            json!({}),
        );
        assert_eq!(codes[0].0, GRAPHQL_VALIDATION_FAILED);
        assert!(!coerce);
    }

    #[test]
    fn navigation_menu_items_is_a_plain_list_and_rejects_edges() {
        let (codes, _) = probe(
            "query{ navigationMenuItems{ edges{ node{ id } } } }",
            json!({}),
        );
        assert_eq!(codes[0].0, GRAPHQL_VALIDATION_FAILED);
    }

    #[test]
    fn a_missing_required_argument_is_a_validation_error() {
        let (codes, coerce) = probe("query{ checkUserExists{ exists } }", json!({}));
        assert_eq!(codes[0].0, GRAPHQL_VALIDATION_FAILED);
        assert!(!coerce);
    }

    #[test]
    fn an_invalid_enum_literal_is_a_validation_error_not_a_coercion() {
        let (codes, coerce) = probe(
            "query{ getPageLayouts(pageLayoutType: NOT_A_TYPE){ id } }",
            json!({}),
        );
        assert_eq!(codes[0].0, GRAPHQL_VALIDATION_FAILED);
        assert!(!coerce);
    }

    #[test]
    fn an_invalid_enum_variable_is_a_bad_user_input_coercion() {
        let (codes, coerce) = probe(
            "query G($t: PageLayoutType){ getPageLayouts(pageLayoutType:$t){ id } }",
            json!({"t": "NOT_A_TYPE"}),
        );
        assert_eq!(codes[0].0, BAD_USER_INPUT);
        assert!(coerce);
    }

    #[test]
    fn a_non_string_variable_for_a_string_argument_is_a_coercion() {
        let (codes, coerce) = probe(
            "query C($email: String!){ checkUserExists(email:$email){ exists } }",
            json!({"email": 12345}),
        );
        assert_eq!(codes[0].0, BAD_USER_INPUT);
        assert!(coerce);
    }

    #[test]
    fn an_unknown_root_argument_is_a_validation_error() {
        let (codes, _) = probe(
            "query{ findManyApplications(bogusArg: 1){ id } }",
            json!({}),
        );
        assert_eq!(codes[0].0, GRAPHQL_VALIDATION_FAILED);
    }

    #[test]
    fn a_valid_selection_produces_no_errors() {
        let (codes, coerce) = probe(
            "query{ objects(paging:{first:1}, filter:{}){ edges{ node{ id nameSingular } } pageInfo{ hasNextPage } } }",
            json!({}),
        );
        assert!(codes.is_empty());
        assert!(!coerce);
    }

    #[test]
    fn coercion_failures_map_to_http_400() {
        assert_eq!(response_status(true), axum::http::StatusCode::BAD_REQUEST);
        assert_eq!(response_status(false), axum::http::StatusCode::OK);
    }

    #[test]
    fn only_reference_exposed_roots_are_validated() {
        assert!(is_validated_root("objects"));
        assert!(is_validated_root("trackAnalytics"));
        assert!(is_validated_root("currentUserSessions"));
        assert!(is_validated_root("getViews"));
        assert!(is_validated_root("getPageLayoutTabs"));
        assert!(is_validated_root("deleteWebhook"));
        assert!(!is_validated_root("views"));
        assert!(!is_validated_root("viewFields"));
        assert!(!is_validated_root("commandMenuItems"));
        assert!(!is_validated_root("destroyView"));
    }

    #[test]
    fn user_session_selection_accepts_exposed_fields_and_rejects_token_hash() {
        let (codes, _) = probe(
            "query{ currentUserSessions{ id isCurrent authProvider lastActiveAt } }",
            json!({}),
        );
        assert!(codes.is_empty(), "{codes:?}");

        let (codes, _) = probe("query{ currentUserSessions{ tokenHash } }", json!({}));
        assert_eq!(codes[0].0, GRAPHQL_VALIDATION_FAILED);
    }
}
