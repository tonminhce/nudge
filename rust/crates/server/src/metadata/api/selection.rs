use serde_json::Value;

use super::errors::GraphQlError;
use super::graphql::lit_from_json;
use super::graphql::FieldSelection;
use super::graphql::Lit;
use super::graphql::OperationKind;

const TYPENAME: &str = "__typename";
const PORT_ONLY_TYPE_NAMES: &[&str] = &["Timestamp", "Void"];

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
        &[
            ("agents", "ApplicationContentItem"),
            ("commandMenuItems", "ApplicationContentItem"),
            ("connectionProviders", "ApplicationContentItem"),
            ("fields", "ApplicationContentItem"),
            ("frontComponents", "ApplicationContentItem"),
            ("indexes", "ApplicationContentItem"),
            ("logicFunctions", "ApplicationContentItem"),
            ("mcpServers", "ApplicationContentItem"),
            ("navigationMenuItems", "ApplicationContentItem"),
            ("objects", "ApplicationContentItem"),
            ("pageLayoutTabs", "ApplicationContentItem"),
            ("pageLayouts", "ApplicationContentItem"),
            ("permissionFlags", "ApplicationContentItem"),
            ("publicAssets", "ApplicationContentItem"),
            ("roles", "ApplicationContentItem"),
            ("skills", "ApplicationContentItem"),
            ("translations", "ApplicationContentItem"),
            ("viewFields", "ApplicationContentItem"),
            ("views", "ApplicationContentItem"),
            ("workflows", "ApplicationContentItem"),
        ],
    ),
    (
        "ApplicationRegistrationSummary",
        &["id", "latestAvailableVersion", "logoUrl", "sourceType"],
        &[],
    ),
    (
        "ApplicationTokenPair",
        &["applicationAccessToken", "applicationRefreshToken"],
        &[
            ("applicationAccessToken", "AuthToken"),
            ("applicationRefreshToken", "AuthToken"),
        ],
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
        &[
            ("fields", "ObjectFieldsConnection"),
            ("fieldsList", "Field"),
            ("indexMetadatas", "ObjectIndexMetadatasConnection"),
            ("indexMetadataList", "Index"),
            ("searchFieldMetadataList", "SearchField"),
        ],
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
        &[("widgets", "PageLayoutWidget")],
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
        &[
            ("agents", "Agent"),
            ("apiKeys", "ApiKeyForRole"),
            ("fieldPermissions", "FieldPermission"),
            ("objectPermissions", "ObjectPermission"),
            ("permissionFlags", "RolePermissionFlag"),
            ("rowLevelPermissionFieldPermissions", "FieldPermission"),
            (
                "rowLevelPermissionPredicateGroups",
                "RowLevelPermissionPredicateGroup",
            ),
            (
                "rowLevelPermissionPredicates",
                "RowLevelPermissionPredicate",
            ),
            ("rowLevelPermissionRules", "RowLevelPermissionRule"),
            ("workspaceMembers", "WorkspaceMember"),
        ],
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
    (
        "WorkspaceMember",
        &[
            "avatarUrl",
            "calendarStartDay",
            "colorScheme",
            "dateFormat",
            "id",
            "locale",
            "name",
            "numberFormat",
            "openRecordIn",
            "roles",
            "timeFormat",
            "timeZone",
            "uiScale",
            "userEmail",
            "userId",
            "userWorkspaceId",
        ],
        &[("name", "FullName"), ("roles", "Role")],
    ),
    (
        "RowLevelPermissionRule",
        &[
            "canCreateRecords",
            "canDestroyRecords",
            "canReadRecords",
            "canSoftDeleteRecords",
            "canUpdateRecords",
            "id",
            "objectMetadataId",
        ],
        &[],
    ),
    (
        "RowLevelPermissionPredicateGroup",
        &[
            "canDestroyRecords",
            "canReadRecords",
            "canSoftDeleteRecords",
            "canUpdateRecords",
            "id",
            "logicalOperator",
            "objectMetadataId",
            "parentRowLevelPermissionPredicateGroupId",
            "positionInRowLevelPermissionPredicateGroup",
            "roleId",
            "rowLevelPermissionRuleId",
        ],
        &[],
    ),
    (
        "RowLevelPermissionPredicate",
        &[
            "fieldMetadataId",
            "id",
            "objectMetadataId",
            "operand",
            "positionInRowLevelPermissionPredicateGroup",
            "relationFieldMetadataId",
            "roleId",
            "rowLevelPermissionPredicateGroupId",
            "rowLevelPermissionRuleId",
            "subFieldName",
            "value",
            "workspaceMemberFieldMetadataId",
            "workspaceMemberRelationFieldMetadataId",
            "workspaceMemberSubFieldName",
        ],
        &[],
    ),
    ("RolePermissionFlag", &["flag", "id", "roleId"], &[]),
    (
        "PublicConnectionParametersOutput",
        &["connectionSecurity", "host", "port", "username"],
        &[],
    ),
    (
        "ObjectPermission",
        &[
            "canDestroyObjectRecords",
            "canReadObjectRecords",
            "canSoftDeleteObjectRecords",
            "canUpdateObjectRecords",
            "objectMetadataId",
            "restrictedFields",
            "rowLevelPermissionPredicateGroups",
            "rowLevelPermissionPredicates",
            "uneditableFields",
            "unreadableFields",
        ],
        &[
            (
                "rowLevelPermissionPredicateGroups",
                "RowLevelPermissionPredicateGroup",
            ),
            (
                "rowLevelPermissionPredicates",
                "RowLevelPermissionPredicate",
            ),
        ],
    ),
    ("FullName", &["firstName", "lastName"], &[]),
    (
        "FieldPermission",
        &[
            "canReadFieldValue",
            "canUpdateFieldValue",
            "fieldMetadataId",
            "id",
            "objectMetadataId",
            "roleId",
            "rowLevelPermissionPredicateGroupId",
        ],
        &[],
    ),
    ("AuthToken", &["expiresAt", "token"], &[]),
    (
        "ApplicationContentItem",
        &[
            "color",
            "count",
            "description",
            "fieldUniversalIdentifier",
            "icon",
            "id",
            "label",
            "objectUniversalIdentifier",
            "parentLabel",
            "parentUniversalIdentifier",
            "position",
            "tag",
            "timeoutSeconds",
            "universalIdentifier",
        ],
        &[],
    ),
    (
        "ApiKeyForRole",
        &["expiresAt", "id", "name", "revokedAt"],
        &[],
    ),
    (
        "BarChartData",
        &[
            "data",
            "formattedToRawLookup",
            "groupMode",
            "hasTooManyGroups",
            "indexBy",
            "keys",
            "layout",
            "series",
            "showDataLabels",
            "showLegend",
            "xAxisLabel",
            "yAxisLabel",
        ],
        &[("series", "BarChartSeries")],
    ),
    ("BarChartSeries", &["key", "label"], &[]),
    (
        "PieChartData",
        &[
            "data",
            "formattedToRawLookup",
            "hasTooManyGroups",
            "showCenterMetric",
            "showDataLabels",
            "showLegend",
        ],
        &[("data", "PieChartDataItem")],
    ),
    ("PieChartDataItem", &["key", "value"], &[]),
    (
        "LineChartData",
        &[
            "formattedToRawLookup",
            "hasTooManyGroups",
            "series",
            "showDataLabels",
            "showLegend",
            "xAxisLabel",
            "yAxisLabel",
        ],
        &[("series", "LineChartSeries")],
    ),
    (
        "LineChartSeries",
        &["data", "key", "label"],
        &[("data", "LineChartDataPoint")],
    ),
    ("LineChartDataPoint", &["x", "y"], &[]),
    (
        "User",
        &[
            "availableWorkspaces",
            "canAccessFullAdminPanel",
            "canImpersonate",
            "createdAt",
            "currentUserWorkspace",
            "currentWorkspace",
            "deletedAt",
            "deletedWorkspaceMembers",
            "disabled",
            "email",
            "firstName",
            "hasPassword",
            "id",
            "isEmailVerified",
            "isWorkspaceCreator",
            "lastName",
            "locale",
            "onboardingStatus",
            "previousOnboardingStatus",
            "supportUserHash",
            "updatedAt",
            "userVars",
            "userWorkspaces",
            "workspaceMember",
            "workspaceMembers",
            "workspaces",
        ],
        &[
            ("availableWorkspaces", "AvailableWorkspaces"),
            ("currentUserWorkspace", "UserWorkspace"),
            ("currentWorkspace", "Workspace"),
            ("deletedWorkspaceMembers", "DeletedWorkspaceMember"),
            ("userWorkspaces", "UserWorkspace"),
            ("workspaceMember", "WorkspaceMember"),
            ("workspaceMembers", "WorkspaceMember"),
            ("workspaces", "UserWorkspace"),
        ],
    ),
    (
        "AvailableWorkspaces",
        &[
            "availableWorkspacesForSignIn",
            "availableWorkspacesForSignUp",
        ],
        &[
            ("availableWorkspacesForSignIn", "AvailableWorkspace"),
            ("availableWorkspacesForSignUp", "AvailableWorkspace"),
        ],
    ),
    (
        "AvailableWorkspace",
        &[
            "displayName",
            "id",
            "inviteHash",
            "loginToken",
            "logo",
            "personalInviteToken",
            "sso",
            "workspaceUrls",
        ],
        &[],
    ),
    (
        "DeletedWorkspaceMember",
        &["avatarUrl", "id", "name", "userEmail", "userWorkspaceId"],
        &[("name", "FullName")],
    ),
    (
        "UserWorkspace",
        &[
            "createdAt",
            "deletedAt",
            "id",
            "inboxNotificationLevel",
            "isInboxNotificationPreviewEnabled",
            "isImpersonating",
            "locale",
            "objectRecordsPermissions",
            "permissionFlags",
            "twoFactorAuthenticationMethodSummary",
            "updatedAt",
            "user",
            "userId",
        ],
        &[
            ("objectRecordsPermissions", "ObjectRecordsPermissions"),
            (
                "twoFactorAuthenticationMethodSummary",
                "TwoFactorAuthenticationMethodSummary",
            ),
            ("user", "User"),
        ],
    ),
    (
        "ObjectRecordsPermissions",
        &[
            "canCreateAllRecords",
            "canDestroyAllRecords",
            "canReadAllRecords",
            "canReadSomeRecords",
            "canSoftDeleteAllRecords",
            "canUpdateAllRecords",
            "objectMetadataId",
            "restrictedFields",
            "rowLevelRecordsPermissions",
            "uneditableFields",
            "unreadableFields",
        ],
        &[("rowLevelRecordsPermissions", "RowLevelRecordsPermissions")],
    ),
    (
        "RowLevelRecordsPermissions",
        &[
            "canCreateRecords",
            "canDestroyRecords",
            "canReadRecords",
            "canSoftDeleteRecords",
            "canUpdateRecords",
            "predicateGroups",
            "predicates",
            "ruleId",
            "uneditableFields",
            "unreadableFields",
        ],
        &[
            ("predicateGroups", "RowLevelPermissionPredicateGroup"),
            ("predicates", "RowLevelPermissionPredicate"),
        ],
    ),
    (
        "TwoFactorAuthenticationMethodSummary",
        &["status", "strategy", "twoFactorAuthenticationMethodId"],
        &[],
    ),
    (
        "Workspace",
        &[
            "activationStatus",
            "aiAdditionalInstructions",
            "aiAgentModelTier",
            "aiChatAssistantProfile",
            "aiChatDirectMessageAssistantMode",
            "aiChatInboxAssistantMode",
            "aiChatModelTier",
            "aiDataPolicy",
            "aiEvaluationModelId",
            "aiModelIdByTier",
            "allowImpersonation",
            "allowedEmbeddingOrigins",
            "billingCustomer",
            "billingEntitlements",
            "billingSubscriptions",
            "createdAt",
            "currentBillingSubscription",
            "customDomain",
            "databaseSchema",
            "defaultRole",
            "deletedAt",
            "displayName",
            "editableProfileFields",
            "eventLogRetentionDays",
            "featureFlags",
            "hasValidEnterpriseValidityToken",
            "hasValidSignedEnterpriseKey",
            "id",
            "iframeMediaPermissions",
            "installedApplications",
            "inviteHash",
            "isAutoModelSelectionEnabled",
            "isCampaignClickTrackingEnabled",
            "isCampaignOpenTrackingEnabled",
            "isCustomDomainEnabled",
            "isGoogleAuthBypassEnabled",
            "isGoogleAuthEnabled",
            "isInternalImportEnabled",
            "isInternalMessagesImportEnabled",
            "isMicrosoftAuthBypassEnabled",
            "isMicrosoftAuthEnabled",
            "isPasswordAuthBypassEnabled",
            "isPasswordAuthEnabled",
            "isPublicInviteLinkEnabled",
            "isTrialAvailable",
            "isTwoFactorAuthenticationEnforced",
            "logo",
            "logoFileId",
            "metadataVersion",
            "subdomain",
            "trashRetentionDays",
            "updatedAt",
            "viewFields",
            "viewFilterGroups",
            "viewFilters",
            "viewGroups",
            "viewSorts",
            "views",
            "workspaceCustomApplication",
            "workspaceCustomApplicationId",
            "workspaceDiscoverability",
            "workspaceMembersCount",
            "workspaceUrls",
        ],
        &[
            ("aiChatAssistantProfile", "AiChatAssistantProfile"),
            ("aiDataPolicy", "AiDataPolicy"),
            ("billingCustomer", "BillingCustomer"),
            ("billingEntitlements", "BillingEntitlement"),
            ("billingSubscriptions", "BillingSubscription"),
            ("currentBillingSubscription", "BillingSubscription"),
            ("defaultRole", "Role"),
            ("featureFlags", "FeatureFlag"),
            ("iframeMediaPermissions", "IframeMediaPermission"),
            ("installedApplications", "Application"),
            ("viewFields", "ViewField"),
            ("viewFilterGroups", "ViewFilterGroup"),
            ("viewFilters", "ViewFilter"),
            ("viewGroups", "ViewGroup"),
            ("viewSorts", "ViewSort"),
            ("views", "View"),
            ("workspaceCustomApplication", "Application"),
            ("workspaceUrls", "WorkspaceUrls"),
        ],
    ),
    ("WorkspaceUrls", &["customUrl", "subdomainUrl"], &[]),
    ("FeatureFlag", &["key", "value"], &[]),
    (
        "AiDataPolicy",
        &[
            "isProductImprovementDataSharingEnabled",
            "isZeroDataRetentionRequired",
            "requiredDataResidencyRegion",
        ],
        &[],
    ),
    (
        "AiChatAssistantProfile",
        &[
            "avatarColor",
            "avatarFace",
            "avatarShape",
            "displayName",
            "isAvatarAnimated",
        ],
        &[],
    ),
    ("BillingEntitlement", &["key", "value"], &[]),
    (
        "BillingSubscription",
        &[
            "billingSubscriptionItems",
            "cancelAt",
            "collectionMethod",
            "currentPeriodEnd",
            "hasUserCredits",
            "id",
            "interval",
            "metadata",
            "phases",
            "status",
        ],
        &[
            ("billingSubscriptionItems", "BillingSubscriptionItem"),
            ("phases", "BillingSubscriptionSchedulePhase"),
        ],
    ),
    (
        "BillingCustomer",
        &["hasPaymentMethod", "id", "userCreditsFallback"],
        &[],
    ),
];

type UnionMember = (&'static str, &'static [&'static str]);
type UnionEntry = (&'static str, &'static [UnionMember]);

const UNION_REGISTRY: &[UnionEntry] = &[
    (
        "PageLayoutWidgetPosition",
        &[
            ("PageLayoutWidgetCanvasPosition", &["layoutMode"]),
            (
                "PageLayoutWidgetGridPosition",
                &["column", "columnSpan", "layoutMode", "row", "rowSpan"],
            ),
            (
                "PageLayoutWidgetVerticalListPosition",
                &["heightBehavior", "index", "layoutMode"],
            ),
        ],
    ),
    (
        "WidgetConfiguration",
        &[
            (
                "AggregateChartConfiguration",
                &[
                    "aggregateFieldMetadataId",
                    "aggregateOperation",
                    "configurationType",
                    "description",
                    "displayDataLabel",
                    "filter",
                    "firstDayOfTheWeek",
                    "label",
                    "numberFormat",
                    "prefix",
                    "ratioAggregateConfig",
                    "suffix",
                    "timezone",
                ],
            ),
            (
                "BarChartConfiguration",
                &[
                    "aggregateFieldMetadataId",
                    "aggregateOperation",
                    "axisNameDisplay",
                    "color",
                    "configurationType",
                    "description",
                    "displayDataLabel",
                    "displayLegend",
                    "filter",
                    "firstDayOfTheWeek",
                    "groupMode",
                    "isCumulative",
                    "layout",
                    "numberFormat",
                    "omitNullValues",
                    "primaryAxisDateGranularity",
                    "primaryAxisGroupByFieldMetadataId",
                    "primaryAxisGroupBySubFieldName",
                    "primaryAxisManualSortOrder",
                    "primaryAxisOrderBy",
                    "rangeMax",
                    "rangeMin",
                    "secondaryAxisGroupByDateGranularity",
                    "secondaryAxisGroupByFieldMetadataId",
                    "secondaryAxisGroupBySubFieldName",
                    "secondaryAxisManualSortOrder",
                    "secondaryAxisOrderBy",
                    "splitMultiValueFields",
                    "timezone",
                ],
            ),
            ("CalendarConfiguration", &["configurationType"]),
            ("CallRecordingSummaryConfiguration", &["configurationType"]),
            (
                "CallRecordingTranscriptConfiguration",
                &["configurationType"],
            ),
            ("ChatConfiguration", &["configurationType"]),
            ("ChatThreadsConfiguration", &["configurationType"]),
            ("EmailThreadConfiguration", &["configurationType"]),
            ("EmailsConfiguration", &["configurationType"]),
            (
                "FieldConfiguration",
                &[
                    "configurationType",
                    "fieldDisplayMode",
                    "fieldMetadataId",
                    "isUIEditable",
                    "nestedRelationFieldMetadataId",
                    "viewId",
                ],
            ),
            ("FieldRichTextConfiguration", &["configurationType"]),
            (
                "FieldsConfiguration",
                &[
                    "configurationType",
                    "newFieldDefaultVisibility",
                    "shouldAllowUserToSeeHiddenFields",
                    "viewId",
                ],
            ),
            ("FilesConfiguration", &["configurationType"]),
            (
                "FormFieldConfiguration",
                &["configurationType", "fieldMetadataId"],
            ),
            (
                "FrontComponentConfiguration",
                &[
                    "configurationType",
                    "frontComponentId",
                    "headerCommandMenuItemUniversalIdentifiers",
                ],
            ),
            ("IframeConfiguration", &["configurationType", "url"]),
            (
                "LineChartConfiguration",
                &[
                    "aggregateFieldMetadataId",
                    "aggregateOperation",
                    "axisNameDisplay",
                    "color",
                    "configurationType",
                    "description",
                    "displayDataLabel",
                    "displayLegend",
                    "filter",
                    "firstDayOfTheWeek",
                    "isCumulative",
                    "isStacked",
                    "numberFormat",
                    "omitNullValues",
                    "primaryAxisDateGranularity",
                    "primaryAxisGroupByFieldMetadataId",
                    "primaryAxisGroupBySubFieldName",
                    "primaryAxisManualSortOrder",
                    "primaryAxisOrderBy",
                    "rangeMax",
                    "rangeMin",
                    "secondaryAxisGroupByDateGranularity",
                    "secondaryAxisGroupByFieldMetadataId",
                    "secondaryAxisGroupBySubFieldName",
                    "secondaryAxisManualSortOrder",
                    "secondaryAxisOrderBy",
                    "splitMultiValueFields",
                    "timezone",
                ],
            ),
            ("MessageCampaignBodyConfiguration", &["configurationType"]),
            (
                "MessageCampaignDetailsConfiguration",
                &["configurationType"],
            ),
            ("NotesConfiguration", &["configurationType"]),
            (
                "PieChartConfiguration",
                &[
                    "aggregateFieldMetadataId",
                    "aggregateOperation",
                    "color",
                    "configurationType",
                    "dateGranularity",
                    "description",
                    "displayDataLabel",
                    "displayLegend",
                    "filter",
                    "firstDayOfTheWeek",
                    "groupByFieldMetadataId",
                    "groupBySubFieldName",
                    "hideEmptyCategory",
                    "manualSortOrder",
                    "numberFormat",
                    "orderBy",
                    "showCenterMetric",
                    "splitMultiValueFields",
                    "timezone",
                ],
            ),
            (
                "RecordTableConfiguration",
                &["configurationType", "isUIEditable", "recordLimit", "viewId"],
            ),
            (
                "StandaloneRichTextConfiguration",
                &["body", "configurationType"],
            ),
            ("TasksConfiguration", &["configurationType"]),
            ("TimelineConfiguration", &["configurationType"]),
            ("ViewConfiguration", &["configurationType"]),
            ("WorkflowConfiguration", &["configurationType"]),
            ("WorkflowRunConfiguration", &["configurationType"]),
            ("WorkflowVersionConfiguration", &["configurationType"]),
        ],
    ),
];
const OBJECT_FIELD_TYPES: &[(&str, &str, &str)] = &[
    ("Application", "agents", "[Agent!]!"),
    (
        "Application",
        "applicationRegistration",
        "ApplicationRegistrationSummary",
    ),
    (
        "Application",
        "applicationVariables",
        "[ApplicationVariable!]!",
    ),
    ("Application", "commandMenuItems", "[CommandMenuItem!]!"),
    ("Application", "content", "ApplicationContent"),
    ("Application", "defaultLogicFunctionRole", "Role"),
    ("Application", "frontComponents", "[FrontComponent!]!"),
    (
        "Application",
        "grantedIframeMediaPermissions",
        "[IframeMediaPermission!]!",
    ),
    ("Application", "logicFunctions", "[LogicFunction!]!"),
    ("Application", "objects", "[Object!]!"),
    (
        "Application",
        "requestedIframeMediaPermissions",
        "[IframeMediaPermission!]!",
    ),
    ("Application", "settingsMenuItems", "[SettingsMenuItem!]"),
    ("ApplicationContent", "agents", "[ApplicationContentItem!]!"),
    (
        "ApplicationContent",
        "commandMenuItems",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "connectionProviders",
        "[ApplicationContentItem!]!",
    ),
    ("ApplicationContent", "fields", "[ApplicationContentItem!]!"),
    (
        "ApplicationContent",
        "frontComponents",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "indexes",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "logicFunctions",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "mcpServers",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "navigationMenuItems",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "objects",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "pageLayoutTabs",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "pageLayouts",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "permissionFlags",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "publicAssets",
        "[ApplicationContentItem!]!",
    ),
    ("ApplicationContent", "roles", "[ApplicationContentItem!]!"),
    ("ApplicationContent", "skills", "[ApplicationContentItem!]!"),
    (
        "ApplicationContent",
        "translations",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationContent",
        "viewFields",
        "[ApplicationContentItem!]!",
    ),
    ("ApplicationContent", "views", "[ApplicationContentItem!]!"),
    (
        "ApplicationContent",
        "workflows",
        "[ApplicationContentItem!]!",
    ),
    (
        "ApplicationTokenPair",
        "applicationAccessToken",
        "AuthToken!",
    ),
    (
        "ApplicationTokenPair",
        "applicationRefreshToken",
        "AuthToken!",
    ),
    ("AvailableWorkspace", "sso", "[SSOConnection!]!"),
    ("AvailableWorkspace", "workspaceUrls", "WorkspaceUrls!"),
    (
        "AvailableWorkspaces",
        "availableWorkspacesForSignIn",
        "[AvailableWorkspace!]!",
    ),
    (
        "AvailableWorkspaces",
        "availableWorkspacesForSignUp",
        "[AvailableWorkspace!]!",
    ),
    ("BarChartData", "series", "[BarChartSeries!]!"),
    ("CommandMenuItem", "frontComponent", "FrontComponent"),
    (
        "ConnectedAccountPublicDTO",
        "connectionParameters",
        "PublicImapSmtpCaldavConnectionParameters",
    ),
    ("DeletedWorkspaceMember", "name", "FullName!"),
    ("Field", "morphRelations", "[Relation!]"),
    ("Field", "object", "Object"),
    ("Field", "relation", "Relation"),
    ("FieldEdge", "node", "Field!"),
    (
        "FrontComponent",
        "applicationGrantedIframeMediaPermissions",
        "[IframeMediaPermission!]",
    ),
    (
        "FrontComponent",
        "widgetAvailability",
        "[FrontComponentWidgetAvailability!]!",
    ),
    ("Index", "indexFieldMetadataList", "[IndexField!]!"),
    ("IndexEdge", "node", "Index!"),
    ("LineChartData", "series", "[LineChartSeries!]!"),
    ("LineChartSeries", "data", "[LineChartDataPoint!]!"),
    ("MinimalMetadata", "collectionHashes", "[CollectionHash!]!"),
    (
        "MinimalMetadata",
        "objectMetadataItems",
        "[MinimalObjectMetadata!]!",
    ),
    ("MinimalMetadata", "views", "[MinimalView!]!"),
    (
        "NavigationMenuItem",
        "targetRecordIdentifier",
        "RecordIdentifier",
    ),
    ("Object", "fields", "ObjectFieldsConnection!"),
    ("Object", "fieldsList", "[Field!]!"),
    ("Object", "indexMetadataList", "[Index!]!"),
    (
        "Object",
        "indexMetadatas",
        "ObjectIndexMetadatasConnection!",
    ),
    ("Object", "searchFieldMetadataList", "[SearchField!]!"),
    ("ObjectConnection", "edges", "[ObjectEdge!]!"),
    ("ObjectConnection", "pageInfo", "PageInfo!"),
    ("ObjectEdge", "node", "Object!"),
    ("ObjectFieldsConnection", "edges", "[FieldEdge!]!"),
    ("ObjectFieldsConnection", "pageInfo", "PageInfo!"),
    ("ObjectIndexMetadatasConnection", "edges", "[IndexEdge!]!"),
    ("ObjectIndexMetadatasConnection", "pageInfo", "PageInfo!"),
    (
        "ObjectPermission",
        "rowLevelPermissionPredicateGroups",
        "[RowLevelPermissionPredicateGroup!]",
    ),
    (
        "ObjectPermission",
        "rowLevelPermissionPredicates",
        "[RowLevelPermissionPredicate!]",
    ),
    (
        "ObjectRecordsPermissions",
        "rowLevelRecordsPermissions",
        "[RowLevelRecordsPermissions!]",
    ),
    ("PageLayout", "tabs", "[PageLayoutTab!]"),
    ("PageLayoutTab", "widgets", "[PageLayoutWidget!]"),
    (
        "PageLayoutWidget",
        "applicationGrantedIframeMediaPermissions",
        "[IframeMediaPermission!]",
    ),
    ("PieChartData", "data", "[PieChartDataItem!]!"),
    (
        "PublicImapSmtpCaldavConnectionParameters",
        "CALDAV",
        "PublicConnectionParametersOutput",
    ),
    (
        "PublicImapSmtpCaldavConnectionParameters",
        "IMAP",
        "PublicConnectionParametersOutput",
    ),
    (
        "PublicImapSmtpCaldavConnectionParameters",
        "SMTP",
        "PublicConnectionParametersOutput",
    ),
    ("Relation", "sourceFieldMetadata", "Field!"),
    ("Relation", "sourceObjectMetadata", "Object!"),
    ("Relation", "targetFieldMetadata", "Field!"),
    ("Relation", "targetObjectMetadata", "Object!"),
    ("Role", "agents", "[Agent!]!"),
    ("Role", "apiKeys", "[ApiKeyForRole!]!"),
    ("Role", "fieldPermissions", "[FieldPermission!]"),
    ("Role", "objectPermissions", "[ObjectPermission!]"),
    ("Role", "permissionFlags", "[RolePermissionFlag!]"),
    (
        "Role",
        "rowLevelPermissionFieldPermissions",
        "[FieldPermission!]",
    ),
    (
        "Role",
        "rowLevelPermissionPredicateGroups",
        "[RowLevelPermissionPredicateGroup!]",
    ),
    (
        "Role",
        "rowLevelPermissionPredicates",
        "[RowLevelPermissionPredicate!]",
    ),
    (
        "Role",
        "rowLevelPermissionRules",
        "[RowLevelPermissionRule!]",
    ),
    ("Role", "workspaceMembers", "[WorkspaceMember!]!"),
    (
        "RowLevelRecordsPermissions",
        "predicateGroups",
        "[RowLevelPermissionPredicateGroup!]!",
    ),
    (
        "RowLevelRecordsPermissions",
        "predicates",
        "[RowLevelPermissionPredicate!]!",
    ),
    ("User", "availableWorkspaces", "AvailableWorkspaces!"),
    ("User", "currentUserWorkspace", "UserWorkspace"),
    ("User", "currentWorkspace", "Workspace"),
    (
        "User",
        "deletedWorkspaceMembers",
        "[DeletedWorkspaceMember!]",
    ),
    ("User", "userWorkspaces", "[UserWorkspace!]!"),
    ("User", "workspaceMember", "WorkspaceMember"),
    ("User", "workspaceMembers", "[WorkspaceMember!]"),
    ("User", "workspaces", "[UserWorkspace!]!"),
    (
        "UserWorkspace",
        "objectRecordsPermissions",
        "[ObjectRecordsPermissions!]",
    ),
    (
        "UserWorkspace",
        "twoFactorAuthenticationMethodSummary",
        "[TwoFactorAuthenticationMethodSummary!]",
    ),
    ("UserWorkspace", "user", "User!"),
    ("View", "viewFieldGroups", "[ViewFieldGroup!]!"),
    ("View", "viewFields", "[ViewField!]!"),
    ("View", "viewFilterGroups", "[ViewFilterGroup!]!"),
    ("View", "viewFilters", "[ViewFilter!]!"),
    ("View", "viewGroups", "[ViewGroup!]!"),
    ("View", "viewSorts", "[ViewSort!]!"),
    ("ViewFieldGroup", "viewFields", "[ViewField!]!"),
    ("Workspace", "views", "[View!]"),
    ("Workspace", "viewFields", "[ViewField!]"),
    ("Workspace", "viewFilters", "[ViewFilter!]"),
    ("Workspace", "viewFilterGroups", "[ViewFilterGroup!]"),
    ("Workspace", "viewGroups", "[ViewGroup!]"),
    ("Workspace", "viewSorts", "[ViewSort!]"),
    (
        "Workspace",
        "iframeMediaPermissions",
        "[IframeMediaPermission!]",
    ),
    ("Workspace", "defaultRole", "Role"),
    (
        "Workspace",
        "aiChatAssistantProfile",
        "AiChatAssistantProfile!",
    ),
    ("Workspace", "workspaceCustomApplication", "Application"),
    ("Workspace", "featureFlags", "[FeatureFlag!]"),
    ("Workspace", "aiDataPolicy", "AiDataPolicy"),
    (
        "Workspace",
        "billingSubscriptions",
        "[BillingSubscription!]!",
    ),
    ("Workspace", "installedApplications", "[Application!]!"),
    (
        "Workspace",
        "currentBillingSubscription",
        "BillingSubscription",
    ),
    ("Workspace", "billingCustomer", "BillingCustomer"),
    ("Workspace", "billingEntitlements", "[BillingEntitlement!]!"),
    ("Workspace", "workspaceUrls", "WorkspaceUrls!"),
    (
        "BillingSubscription",
        "billingSubscriptionItems",
        "[BillingSubscriptionItem!]",
    ),
    (
        "BillingSubscription",
        "phases",
        "[BillingSubscriptionSchedulePhase!]!",
    ),
    ("WorkspaceMember", "name", "FullName!"),
    ("WorkspaceMember", "roles", "[Role!]"),
];

const SCALAR_FIELD_TYPES: &[(&str, &str, &str)] = &[
    ("Agent", "applicationId", "UUID"),
    ("Agent", "avatarColor", "String"),
    ("Agent", "avatarShape", "String"),
    ("Agent", "createdAt", "DateTime!"),
    ("Agent", "description", "String"),
    ("Agent", "icon", "String"),
    ("Agent", "id", "UUID!"),
    ("Agent", "isActive", "Boolean!"),
    ("Agent", "isPrivate", "Boolean!"),
    ("Agent", "isSystem", "Boolean!"),
    ("Agent", "label", "String!"),
    ("Agent", "modelConfiguration", "JSON"),
    ("Agent", "modelId", "String!"),
    ("Agent", "name", "String!"),
    ("Agent", "prompt", "String!"),
    ("Agent", "responseFormat", "JSON"),
    ("Agent", "roleId", "UUID"),
    ("Agent", "triggers", "[JSON!]!"),
    ("Agent", "updatedAt", "DateTime!"),
    ("Analytics", "success", "Boolean!"),
    ("ApiKeyForRole", "expiresAt", "DateTime!"),
    ("ApiKeyForRole", "id", "UUID!"),
    ("ApiKeyForRole", "name", "String!"),
    ("ApiKeyForRole", "revokedAt", "DateTime"),
    ("Application", "applicationRegistrationId", "UUID"),
    ("Application", "autoUpgrade", "Boolean!"),
    ("Application", "availablePackages", "JSON!"),
    ("Application", "canBeUninstalled", "Boolean!"),
    ("Application", "createdAt", "DateTime!"),
    ("Application", "description", "String"),
    ("Application", "grantRoleId", "UUID"),
    ("Application", "healthCheckLogicFunctionId", "UUID"),
    ("Application", "id", "UUID!"),
    (
        "Application",
        "isUninstallBlockedByOtherWorkspaceInstallations",
        "Boolean!",
    ),
    ("Application", "logoFileId", "UUID"),
    ("Application", "logoUrl", "String"),
    ("Application", "name", "String!"),
    ("Application", "packageJsonChecksum", "String"),
    ("Application", "packageJsonFileId", "UUID"),
    ("Application", "requestedRoleId", "UUID"),
    ("Application", "runHealthCheckOnUserPreferences", "Boolean!"),
    ("Application", "settingsCustomTabFrontComponentId", "UUID"),
    ("Application", "universalIdentifier", "String!"),
    ("Application", "version", "String"),
    ("Application", "yarnLockChecksum", "String"),
    ("Application", "yarnLockFileId", "UUID"),
    ("ApplicationContentItem", "color", "String"),
    ("ApplicationContentItem", "count", "Int"),
    ("ApplicationContentItem", "description", "String"),
    (
        "ApplicationContentItem",
        "fieldUniversalIdentifier",
        "String",
    ),
    ("ApplicationContentItem", "icon", "String"),
    ("ApplicationContentItem", "id", "String"),
    ("ApplicationContentItem", "label", "String!"),
    (
        "ApplicationContentItem",
        "objectUniversalIdentifier",
        "String",
    ),
    ("ApplicationContentItem", "parentLabel", "String"),
    (
        "ApplicationContentItem",
        "parentUniversalIdentifier",
        "String",
    ),
    ("ApplicationContentItem", "position", "Float"),
    ("ApplicationContentItem", "tag", "String"),
    ("ApplicationContentItem", "timeoutSeconds", "Int"),
    ("ApplicationContentItem", "universalIdentifier", "String!"),
    ("ApplicationRegistrationSummary", "id", "UUID!"),
    (
        "ApplicationRegistrationSummary",
        "latestAvailableVersion",
        "String",
    ),
    ("ApplicationRegistrationSummary", "logoUrl", "String"),
    ("ApplicationVariable", "description", "String!"),
    ("ApplicationVariable", "id", "UUID!"),
    ("ApplicationVariable", "isDeprecated", "Boolean!"),
    ("ApplicationVariable", "isRequired", "Boolean!"),
    ("ApplicationVariable", "isSecret", "Boolean!"),
    ("ApplicationVariable", "key", "String!"),
    ("ApplicationVariable", "label", "String!"),
    ("ApplicationVariable", "options", "JSON"),
    ("ApplicationVariable", "type", "String!"),
    ("ApplicationVariable", "value", "String!"),
    ("AuthToken", "expiresAt", "DateTime!"),
    ("AuthToken", "token", "String!"),
    ("AvailableWorkspace", "displayName", "String"),
    ("AvailableWorkspace", "id", "UUID!"),
    ("AvailableWorkspace", "inviteHash", "String"),
    ("AvailableWorkspace", "loginToken", "String"),
    ("AvailableWorkspace", "logo", "String"),
    ("AvailableWorkspace", "personalInviteToken", "String"),
    ("BarChartData", "data", "[JSON!]!"),
    ("BarChartData", "formattedToRawLookup", "JSON!"),
    ("BarChartData", "hasTooManyGroups", "Boolean!"),
    ("BarChartData", "indexBy", "String!"),
    ("BarChartData", "keys", "[String!]!"),
    ("BarChartData", "showDataLabels", "Boolean!"),
    ("BarChartData", "showLegend", "Boolean!"),
    ("BarChartData", "xAxisLabel", "String!"),
    ("BarChartData", "yAxisLabel", "String!"),
    ("BarChartSeries", "key", "String!"),
    ("BarChartSeries", "label", "String!"),
    ("CheckUserExist", "availableWorkspacesCount", "Float!"),
    ("CheckUserExist", "exists", "Boolean!"),
    ("CheckUserExist", "isEmailVerified", "Boolean!"),
    ("CollectionHash", "hash", "String!"),
    ("CommandMenuItem", "applicationId", "UUID"),
    ("CommandMenuItem", "availabilityCoreObjectName", "String"),
    ("CommandMenuItem", "availabilityObjectMetadataId", "UUID"),
    (
        "CommandMenuItem",
        "conditionalAvailabilityExpression",
        "String",
    ),
    ("CommandMenuItem", "conditionalPinnedExpression", "String"),
    ("CommandMenuItem", "coreWorkflowVersionId", "UUID"),
    ("CommandMenuItem", "createdAt", "DateTime!"),
    ("CommandMenuItem", "frontComponentId", "UUID"),
    ("CommandMenuItem", "hotKeys", "[String!]"),
    ("CommandMenuItem", "icon", "String"),
    ("CommandMenuItem", "id", "UUID!"),
    ("CommandMenuItem", "isActive", "Boolean!"),
    ("CommandMenuItem", "isPinned", "Boolean!"),
    ("CommandMenuItem", "label", "String!"),
    (
        "CommandMenuItem",
        "navigationTargetObjectMetadataId",
        "UUID",
    ),
    ("CommandMenuItem", "pageLayoutId", "UUID"),
    ("CommandMenuItem", "position", "Float!"),
    ("CommandMenuItem", "shortLabel", "String"),
    ("CommandMenuItem", "universalIdentifier", "UUID"),
    ("CommandMenuItem", "updatedAt", "DateTime!"),
    ("CommandMenuItem", "workflowVersionId", "UUID"),
    ("ConnectedAccountPublicDTO", "applicationId", "UUID"),
    ("ConnectedAccountPublicDTO", "archivedAt", "DateTime"),
    ("ConnectedAccountPublicDTO", "authFailedAt", "DateTime"),
    ("ConnectedAccountPublicDTO", "authFailedReason", "String"),
    ("ConnectedAccountPublicDTO", "connectionProviderId", "UUID"),
    ("ConnectedAccountPublicDTO", "createdAt", "DateTime!"),
    ("ConnectedAccountPublicDTO", "handle", "String!"),
    ("ConnectedAccountPublicDTO", "handleAliases", "[String!]"),
    ("ConnectedAccountPublicDTO", "id", "UUID!"),
    (
        "ConnectedAccountPublicDTO",
        "lastCredentialsRefreshedAt",
        "DateTime",
    ),
    ("ConnectedAccountPublicDTO", "lastSignedInAt", "DateTime"),
    ("ConnectedAccountPublicDTO", "name", "String"),
    ("ConnectedAccountPublicDTO", "provider", "String!"),
    ("ConnectedAccountPublicDTO", "scopes", "[String!]"),
    ("ConnectedAccountPublicDTO", "updatedAt", "DateTime!"),
    ("ConnectedAccountPublicDTO", "userWorkspaceId", "UUID!"),
    ("DeletedWorkspaceMember", "avatarUrl", "String"),
    ("DeletedWorkspaceMember", "id", "UUID!"),
    ("DeletedWorkspaceMember", "userEmail", "String!"),
    ("DeletedWorkspaceMember", "userWorkspaceId", "UUID"),
    ("Field", "applicationId", "UUID!"),
    ("Field", "createdAt", "DateTime!"),
    ("Field", "defaultValue", "JSON"),
    ("Field", "description", "String"),
    ("Field", "disabledFieldPermissionActions", "[String!]"),
    ("Field", "icon", "String"),
    ("Field", "id", "UUID!"),
    ("Field", "isActive", "Boolean"),
    ("Field", "isAuditLogged", "Boolean"),
    ("Field", "isLabelSyncedWithName", "Boolean"),
    ("Field", "isNullable", "Boolean"),
    ("Field", "isSearchable", "Boolean"),
    ("Field", "isSystem", "Boolean"),
    ("Field", "isSystemSideEffect", "Boolean"),
    ("Field", "isUIEditable", "Boolean"),
    ("Field", "isUnique", "Boolean"),
    ("Field", "label", "String!"),
    ("Field", "morphId", "UUID"),
    ("Field", "name", "String!"),
    ("Field", "objectMetadataId", "UUID!"),
    ("Field", "options", "JSON"),
    ("Field", "settings", "JSON"),
    ("Field", "universalIdentifier", "String!"),
    ("Field", "updatedAt", "DateTime!"),
    ("FieldEdge", "cursor", "ConnectionCursor!"),
    ("FieldPermission", "canReadFieldValue", "Boolean"),
    ("FieldPermission", "canUpdateFieldValue", "Boolean"),
    ("FieldPermission", "fieldMetadataId", "UUID!"),
    ("FieldPermission", "id", "UUID!"),
    ("FieldPermission", "objectMetadataId", "UUID!"),
    ("FieldPermission", "roleId", "UUID!"),
    (
        "FieldPermission",
        "rowLevelPermissionPredicateGroupId",
        "UUID",
    ),
    (
        "FrontComponent",
        "applicationGrantedCapabilities",
        "[String!]",
    ),
    ("FrontComponent", "applicationId", "UUID!"),
    ("FrontComponent", "applicationName", "String"),
    ("FrontComponent", "applicationVariables", "JSON"),
    ("FrontComponent", "builtComponentChecksum", "String!"),
    ("FrontComponent", "builtComponentPath", "String!"),
    ("FrontComponent", "componentName", "String!"),
    ("FrontComponent", "createdAt", "DateTime!"),
    ("FrontComponent", "description", "String"),
    (
        "FrontComponent",
        "frontComponentSharedDependenciesChecksum",
        "String",
    ),
    ("FrontComponent", "id", "UUID!"),
    ("FrontComponent", "isHeadless", "Boolean!"),
    ("FrontComponent", "name", "String!"),
    ("FrontComponent", "sourceComponentPath", "String!"),
    ("FrontComponent", "universalIdentifier", "UUID"),
    ("FrontComponent", "updatedAt", "DateTime!"),
    ("FrontComponent", "usesSdkClient", "Boolean!"),
    (
        "FrontComponentWidgetAvailability",
        "objectMetadataId",
        "UUID",
    ),
    ("FullName", "firstName", "String!"),
    ("FullName", "lastName", "String!"),
    ("GridPosition", "column", "Float!"),
    ("GridPosition", "columnSpan", "Float!"),
    ("GridPosition", "row", "Float!"),
    ("GridPosition", "rowSpan", "Float!"),
    ("IframeMediaPermission", "camera", "Boolean!"),
    ("IframeMediaPermission", "microphone", "Boolean!"),
    ("IframeMediaPermission", "origin", "String!"),
    ("Index", "applicationId", "UUID!"),
    ("Index", "createdAt", "DateTime!"),
    ("Index", "id", "UUID!"),
    ("Index", "indexWhereClause", "String"),
    ("Index", "isSystemSideEffect", "Boolean!"),
    ("Index", "isUnique", "Boolean!"),
    ("Index", "name", "String!"),
    ("Index", "updatedAt", "DateTime!"),
    ("IndexEdge", "cursor", "ConnectionCursor!"),
    ("IndexField", "createdAt", "DateTime!"),
    ("IndexField", "fieldMetadataId", "UUID!"),
    ("IndexField", "id", "UUID!"),
    ("IndexField", "order", "Float!"),
    ("IndexField", "subFieldName", "String"),
    ("IndexField", "updatedAt", "DateTime!"),
    ("LineChartData", "formattedToRawLookup", "JSON!"),
    ("LineChartData", "hasTooManyGroups", "Boolean!"),
    ("LineChartData", "showDataLabels", "Boolean!"),
    ("LineChartData", "showLegend", "Boolean!"),
    ("LineChartData", "xAxisLabel", "String!"),
    ("LineChartData", "yAxisLabel", "String!"),
    ("LineChartDataPoint", "x", "String!"),
    ("LineChartDataPoint", "y", "Float!"),
    ("LineChartSeries", "key", "String!"),
    ("LineChartSeries", "label", "String!"),
    ("LogicFunction", "applicationId", "UUID"),
    ("LogicFunction", "canRunOnDemand", "Boolean"),
    ("LogicFunction", "createdAt", "DateTime!"),
    ("LogicFunction", "cronTriggerSettings", "JSON"),
    ("LogicFunction", "databaseEventTriggerSettings", "JSON"),
    ("LogicFunction", "description", "String"),
    ("LogicFunction", "handlerName", "String!"),
    ("LogicFunction", "httpRouteTriggerSettings", "JSON"),
    ("LogicFunction", "id", "UUID!"),
    ("LogicFunction", "name", "String!"),
    ("LogicFunction", "runtime", "String!"),
    ("LogicFunction", "sourceHandlerPath", "String!"),
    ("LogicFunction", "timeoutSeconds", "Float!"),
    ("LogicFunction", "toolTriggerSettings", "JSON"),
    ("LogicFunction", "universalIdentifier", "UUID"),
    ("LogicFunction", "updatedAt", "DateTime!"),
    ("LogicFunction", "workflowActionTriggerSettings", "JSON"),
    ("MinimalObjectMetadata", "color", "String"),
    ("MinimalObjectMetadata", "icon", "String"),
    ("MinimalObjectMetadata", "id", "UUID!"),
    ("MinimalObjectMetadata", "isActive", "Boolean!"),
    ("MinimalObjectMetadata", "isRemote", "Boolean!"),
    ("MinimalObjectMetadata", "isSystem", "Boolean!"),
    ("MinimalObjectMetadata", "labelPlural", "String!"),
    ("MinimalObjectMetadata", "labelSingular", "String!"),
    ("MinimalObjectMetadata", "namePlural", "String!"),
    ("MinimalObjectMetadata", "nameSingular", "String!"),
    ("MinimalView", "id", "UUID!"),
    ("MinimalView", "objectMetadataId", "UUID!"),
    ("NavigationMenuItem", "agentChatChannelId", "UUID"),
    ("NavigationMenuItem", "agentId", "UUID"),
    ("NavigationMenuItem", "applicationId", "UUID"),
    ("NavigationMenuItem", "builtInSectionKey", "String"),
    ("NavigationMenuItem", "color", "String"),
    ("NavigationMenuItem", "createdAt", "DateTime!"),
    ("NavigationMenuItem", "icon", "String"),
    ("NavigationMenuItem", "id", "UUID!"),
    ("NavigationMenuItem", "isActive", "Boolean!"),
    ("NavigationMenuItem", "link", "String"),
    ("NavigationMenuItem", "name", "String"),
    ("NavigationMenuItem", "nativePageKey", "String"),
    ("NavigationMenuItem", "pageLayoutId", "UUID"),
    ("NavigationMenuItem", "parentId", "UUID"),
    ("NavigationMenuItem", "position", "Float!"),
    ("NavigationMenuItem", "targetObjectMetadataId", "UUID"),
    ("NavigationMenuItem", "targetRecordId", "UUID"),
    ("NavigationMenuItem", "updatedAt", "DateTime!"),
    ("NavigationMenuItem", "userWorkspaceId", "UUID"),
    ("NavigationMenuItem", "viewId", "UUID"),
    ("NavigationMenuItem", "workflowId", "UUID"),
    ("Object", "applicationId", "UUID!"),
    ("Object", "color", "String"),
    ("Object", "createdAt", "DateTime!"),
    ("Object", "description", "String"),
    ("Object", "disabledObjectPermissionActions", "[String!]"),
    ("Object", "icon", "String"),
    ("Object", "id", "UUID!"),
    ("Object", "imageIdentifierFieldMetadataId", "UUID"),
    ("Object", "isActive", "Boolean!"),
    ("Object", "isAuditLogged", "Boolean!"),
    ("Object", "isLabelSyncedWithName", "Boolean!"),
    ("Object", "isRemote", "Boolean!"),
    ("Object", "isSearchable", "Boolean!"),
    ("Object", "isSystem", "Boolean!"),
    ("Object", "isUICreatable", "Boolean!"),
    ("Object", "isUIEditable", "Boolean!"),
    ("Object", "labelIdentifierFieldMetadataId", "UUID"),
    ("Object", "labelPlural", "String!"),
    ("Object", "labelSingular", "String!"),
    ("Object", "namePlural", "String!"),
    ("Object", "nameSingular", "String!"),
    ("Object", "shortcut", "String"),
    ("Object", "universalIdentifier", "String!"),
    ("Object", "updatedAt", "DateTime!"),
    ("ObjectEdge", "cursor", "ConnectionCursor!"),
    ("ObjectPermission", "canDestroyObjectRecords", "Boolean"),
    ("ObjectPermission", "canReadObjectRecords", "Boolean"),
    ("ObjectPermission", "canSoftDeleteObjectRecords", "Boolean"),
    ("ObjectPermission", "canUpdateObjectRecords", "Boolean"),
    ("ObjectPermission", "objectMetadataId", "UUID!"),
    ("ObjectPermission", "uneditableFields", "[UUID!]"),
    ("ObjectPermission", "unreadableFields", "[UUID!]"),
    (
        "ObjectRecordsPermissions",
        "canCreateAllRecords",
        "Boolean!",
    ),
    (
        "ObjectRecordsPermissions",
        "canDestroyAllRecords",
        "Boolean!",
    ),
    ("ObjectRecordsPermissions", "canReadAllRecords", "Boolean!"),
    ("ObjectRecordsPermissions", "canReadSomeRecords", "Boolean!"),
    (
        "ObjectRecordsPermissions",
        "canSoftDeleteAllRecords",
        "Boolean!",
    ),
    (
        "ObjectRecordsPermissions",
        "canUpdateAllRecords",
        "Boolean!",
    ),
    ("ObjectRecordsPermissions", "objectMetadataId", "UUID!"),
    ("ObjectRecordsPermissions", "uneditableFields", "[UUID!]!"),
    ("ObjectRecordsPermissions", "unreadableFields", "[UUID!]!"),
    ("PageInfo", "endCursor", "ConnectionCursor"),
    ("PageInfo", "hasNextPage", "Boolean"),
    ("PageInfo", "hasPreviousPage", "Boolean"),
    ("PageInfo", "startCursor", "ConnectionCursor"),
    ("PageLayout", "applicationId", "UUID!"),
    ("PageLayout", "createdAt", "DateTime!"),
    (
        "PageLayout",
        "defaultTabToFocusOnMobileAndSidePanelId",
        "UUID",
    ),
    ("PageLayout", "deletedAt", "DateTime"),
    ("PageLayout", "id", "UUID!"),
    ("PageLayout", "isFirstTabPinned", "Boolean!"),
    ("PageLayout", "isSystemSideEffect", "Boolean!"),
    ("PageLayout", "name", "String!"),
    ("PageLayout", "objectMetadataId", "UUID"),
    ("PageLayout", "universalIdentifier", "UUID!"),
    ("PageLayout", "updatedAt", "DateTime!"),
    ("PageLayoutTab", "applicationId", "UUID!"),
    ("PageLayoutTab", "createdAt", "DateTime!"),
    ("PageLayoutTab", "deletedAt", "DateTime"),
    ("PageLayoutTab", "icon", "String"),
    ("PageLayoutTab", "id", "UUID!"),
    ("PageLayoutTab", "isActive", "Boolean!"),
    ("PageLayoutTab", "isSystemSideEffect", "Boolean!"),
    ("PageLayoutTab", "pageLayoutId", "UUID!"),
    ("PageLayoutTab", "position", "Float!"),
    ("PageLayoutTab", "title", "String!"),
    ("PageLayoutTab", "universalIdentifier", "UUID!"),
    ("PageLayoutTab", "updatedAt", "DateTime!"),
    ("PageLayoutWidget", "applicationId", "UUID!"),
    ("PageLayoutWidget", "applicationName", "String"),
    (
        "PageLayoutWidget",
        "conditionalAvailabilityExpression",
        "String",
    ),
    ("PageLayoutWidget", "conditionalDisplay", "JSON"),
    ("PageLayoutWidget", "createdAt", "DateTime!"),
    ("PageLayoutWidget", "deletedAt", "DateTime"),
    ("PageLayoutWidget", "id", "UUID!"),
    ("PageLayoutWidget", "isActive", "Boolean!"),
    ("PageLayoutWidget", "isSystemSideEffect", "Boolean!"),
    ("PageLayoutWidget", "objectMetadataId", "UUID"),
    ("PageLayoutWidget", "pageLayoutTabId", "UUID!"),
    ("PageLayoutWidget", "title", "String!"),
    ("PageLayoutWidget", "universalIdentifier", "UUID!"),
    ("PageLayoutWidget", "updatedAt", "DateTime!"),
    ("PieChartData", "formattedToRawLookup", "JSON!"),
    ("PieChartData", "hasTooManyGroups", "Boolean!"),
    ("PieChartData", "showCenterMetric", "Boolean!"),
    ("PieChartData", "showDataLabels", "Boolean!"),
    ("PieChartData", "showLegend", "Boolean!"),
    ("PieChartDataItem", "key", "String!"),
    ("PieChartDataItem", "value", "Float!"),
    ("PublicConnectionParametersOutput", "host", "String!"),
    ("PublicConnectionParametersOutput", "port", "Float!"),
    ("PublicConnectionParametersOutput", "username", "String"),
    ("RecordIdentifier", "id", "UUID!"),
    ("RecordIdentifier", "imageIdentifier", "String"),
    ("RecordIdentifier", "labelIdentifier", "String!"),
    ("Role", "applicationId", "UUID!"),
    ("Role", "canAccessAllAgentChatChannels", "Boolean!"),
    ("Role", "canAccessAllTools", "Boolean!"),
    ("Role", "canBeAssignedToAgents", "Boolean!"),
    ("Role", "canBeAssignedToApiKeys", "Boolean!"),
    ("Role", "canBeAssignedToUsers", "Boolean!"),
    ("Role", "canDestroyAllObjectRecords", "Boolean!"),
    ("Role", "canReadAllObjectRecords", "Boolean!"),
    ("Role", "canSoftDeleteAllObjectRecords", "Boolean!"),
    ("Role", "canUpdateAllObjectRecords", "Boolean!"),
    ("Role", "canUpdateAllSettings", "Boolean!"),
    ("Role", "description", "String"),
    ("Role", "icon", "String"),
    ("Role", "id", "UUID!"),
    ("Role", "isEditable", "Boolean!"),
    ("Role", "label", "String!"),
    ("Role", "universalIdentifier", "UUID"),
    ("RolePermissionFlag", "flag", "String!"),
    ("RolePermissionFlag", "id", "UUID!"),
    ("RolePermissionFlag", "roleId", "UUID!"),
    ("RowLevelPermissionPredicate", "fieldMetadataId", "String!"),
    ("RowLevelPermissionPredicate", "id", "String!"),
    ("RowLevelPermissionPredicate", "objectMetadataId", "String!"),
    (
        "RowLevelPermissionPredicate",
        "positionInRowLevelPermissionPredicateGroup",
        "Float",
    ),
    (
        "RowLevelPermissionPredicate",
        "relationFieldMetadataId",
        "String",
    ),
    ("RowLevelPermissionPredicate", "roleId", "String!"),
    (
        "RowLevelPermissionPredicate",
        "rowLevelPermissionPredicateGroupId",
        "String",
    ),
    (
        "RowLevelPermissionPredicate",
        "rowLevelPermissionRuleId",
        "String",
    ),
    ("RowLevelPermissionPredicate", "subFieldName", "String"),
    ("RowLevelPermissionPredicate", "value", "JSON"),
    (
        "RowLevelPermissionPredicate",
        "workspaceMemberFieldMetadataId",
        "String",
    ),
    (
        "RowLevelPermissionPredicate",
        "workspaceMemberRelationFieldMetadataId",
        "String",
    ),
    (
        "RowLevelPermissionPredicate",
        "workspaceMemberSubFieldName",
        "String",
    ),
    (
        "RowLevelPermissionPredicateGroup",
        "canDestroyRecords",
        "Boolean!",
    ),
    (
        "RowLevelPermissionPredicateGroup",
        "canReadRecords",
        "Boolean!",
    ),
    (
        "RowLevelPermissionPredicateGroup",
        "canSoftDeleteRecords",
        "Boolean!",
    ),
    (
        "RowLevelPermissionPredicateGroup",
        "canUpdateRecords",
        "Boolean!",
    ),
    ("RowLevelPermissionPredicateGroup", "id", "String!"),
    (
        "RowLevelPermissionPredicateGroup",
        "objectMetadataId",
        "String!",
    ),
    (
        "RowLevelPermissionPredicateGroup",
        "parentRowLevelPermissionPredicateGroupId",
        "String",
    ),
    (
        "RowLevelPermissionPredicateGroup",
        "positionInRowLevelPermissionPredicateGroup",
        "Float",
    ),
    ("RowLevelPermissionPredicateGroup", "roleId", "String!"),
    (
        "RowLevelPermissionPredicateGroup",
        "rowLevelPermissionRuleId",
        "String",
    ),
    ("RowLevelPermissionRule", "canCreateRecords", "Boolean!"),
    ("RowLevelPermissionRule", "canDestroyRecords", "Boolean!"),
    ("RowLevelPermissionRule", "canReadRecords", "Boolean!"),
    ("RowLevelPermissionRule", "canSoftDeleteRecords", "Boolean!"),
    ("RowLevelPermissionRule", "canUpdateRecords", "Boolean!"),
    ("RowLevelPermissionRule", "id", "UUID!"),
    ("RowLevelPermissionRule", "objectMetadataId", "UUID!"),
    ("RowLevelRecordsPermissions", "canCreateRecords", "Boolean!"),
    (
        "RowLevelRecordsPermissions",
        "canDestroyRecords",
        "Boolean!",
    ),
    ("RowLevelRecordsPermissions", "canReadRecords", "Boolean!"),
    (
        "RowLevelRecordsPermissions",
        "canSoftDeleteRecords",
        "Boolean!",
    ),
    ("RowLevelRecordsPermissions", "canUpdateRecords", "Boolean!"),
    ("RowLevelRecordsPermissions", "ruleId", "UUID!"),
    ("RowLevelRecordsPermissions", "uneditableFields", "[UUID!]!"),
    ("RowLevelRecordsPermissions", "unreadableFields", "[UUID!]!"),
    ("SearchField", "createdAt", "DateTime!"),
    ("SearchField", "fieldMetadataId", "UUID!"),
    ("SearchField", "id", "UUID!"),
    ("SearchField", "position", "Float!"),
    ("SearchField", "tsVectorFieldMetadataId", "UUID!"),
    ("SearchField", "updatedAt", "DateTime!"),
    ("SettingsMenuItem", "applicationId", "UUID!"),
    ("SettingsMenuItem", "createdAt", "DateTime!"),
    ("SettingsMenuItem", "frontComponentId", "UUID!"),
    ("SettingsMenuItem", "icon", "String"),
    ("SettingsMenuItem", "id", "UUID!"),
    ("SettingsMenuItem", "position", "Float!"),
    ("SettingsMenuItem", "slug", "String"),
    ("SettingsMenuItem", "title", "String!"),
    ("SettingsMenuItem", "universalIdentifier", "UUID!"),
    ("SettingsMenuItem", "updatedAt", "DateTime!"),
    ("TwoFactorAuthenticationMethodSummary", "status", "String!"),
    (
        "TwoFactorAuthenticationMethodSummary",
        "strategy",
        "String!",
    ),
    (
        "TwoFactorAuthenticationMethodSummary",
        "twoFactorAuthenticationMethodId",
        "UUID!",
    ),
    ("User", "canAccessFullAdminPanel", "Boolean!"),
    ("User", "canImpersonate", "Boolean!"),
    ("User", "createdAt", "DateTime!"),
    ("User", "deletedAt", "DateTime"),
    ("User", "disabled", "Boolean"),
    ("User", "email", "String!"),
    ("User", "firstName", "String!"),
    ("User", "hasPassword", "Boolean!"),
    ("User", "id", "UUID!"),
    ("User", "isEmailVerified", "Boolean!"),
    ("User", "isWorkspaceCreator", "Boolean"),
    ("User", "lastName", "String!"),
    ("User", "locale", "String!"),
    ("User", "supportUserHash", "String"),
    ("User", "updatedAt", "DateTime!"),
    ("User", "userVars", "JSONObject"),
    ("UserSession", "authProvider", "String!"),
    ("UserSession", "city", "String"),
    ("UserSession", "country", "String"),
    ("UserSession", "createdAt", "DateTime!"),
    ("UserSession", "expiresAt", "DateTime!"),
    ("UserSession", "id", "UUID!"),
    ("UserSession", "ipAddress", "String"),
    ("UserSession", "isCurrent", "Boolean!"),
    ("UserSession", "isImpersonating", "Boolean!"),
    ("UserSession", "lastActiveAt", "DateTime!"),
    ("UserSession", "region", "String"),
    ("UserSession", "userAgent", "String"),
    ("UserSession", "workspaceId", "UUID"),
    ("UserWorkspace", "createdAt", "DateTime!"),
    ("UserWorkspace", "deletedAt", "DateTime"),
    ("UserWorkspace", "id", "UUID!"),
    ("UserWorkspace", "inboxNotificationLevel", "String"),
    ("UserWorkspace", "isImpersonating", "Boolean"),
    (
        "UserWorkspace",
        "isInboxNotificationPreviewEnabled",
        "Boolean",
    ),
    ("UserWorkspace", "locale", "String!"),
    ("UserWorkspace", "updatedAt", "DateTime!"),
    ("UserWorkspace", "userId", "UUID!"),
    ("View", "anyFieldFilterValue", "String"),
    ("View", "applicationId", "UUID!"),
    ("View", "calendarEndFieldMetadataId", "UUID"),
    ("View", "calendarFieldMetadataId", "UUID"),
    ("View", "createdAt", "DateTime!"),
    ("View", "createdByUserWorkspaceId", "UUID"),
    ("View", "deletedAt", "DateTime"),
    ("View", "groupLoadLimit", "Int"),
    ("View", "icon", "String!"),
    ("View", "id", "UUID!"),
    ("View", "isActive", "Boolean!"),
    ("View", "isCompact", "Boolean!"),
    ("View", "isSystemSideEffect", "Boolean!"),
    ("View", "kanbanAggregateOperationFieldMetadataId", "UUID"),
    ("View", "kanbanColumnWidth", "Int"),
    ("View", "mainGroupByFieldMetadataId", "UUID"),
    ("View", "name", "String!"),
    ("View", "objectMetadataId", "UUID!"),
    ("View", "position", "Float!"),
    ("View", "shouldDisplayGroupsAsTabs", "Boolean"),
    ("View", "shouldHideEmptyGroups", "Boolean!"),
    ("View", "universalIdentifier", "UUID!"),
    ("View", "updatedAt", "DateTime!"),
    ("View", "workspaceId", "UUID!"),
    ("ViewField", "applicationId", "UUID!"),
    ("ViewField", "createdAt", "DateTime!"),
    ("ViewField", "deletedAt", "DateTime"),
    ("ViewField", "fieldMetadataId", "UUID!"),
    ("ViewField", "id", "UUID!"),
    ("ViewField", "isActive", "Boolean!"),
    ("ViewField", "isCanonical", "Boolean!"),
    ("ViewField", "isSystemSideEffect", "Boolean!"),
    ("ViewField", "isVisible", "Boolean!"),
    ("ViewField", "position", "Float!"),
    ("ViewField", "relationTargetFieldMetadataId", "UUID"),
    ("ViewField", "size", "Float!"),
    ("ViewField", "universalIdentifier", "UUID!"),
    ("ViewField", "updatedAt", "DateTime!"),
    ("ViewField", "viewFieldGroupId", "UUID"),
    ("ViewField", "viewId", "UUID!"),
    ("ViewField", "workspaceId", "UUID!"),
    ("ViewFieldGroup", "createdAt", "DateTime!"),
    ("ViewFieldGroup", "deletedAt", "DateTime"),
    ("ViewFieldGroup", "id", "UUID!"),
    ("ViewFieldGroup", "isActive", "Boolean!"),
    ("ViewFieldGroup", "isVisible", "Boolean!"),
    ("ViewFieldGroup", "name", "String!"),
    ("ViewFieldGroup", "position", "Float!"),
    ("ViewFieldGroup", "updatedAt", "DateTime!"),
    ("ViewFieldGroup", "viewId", "UUID!"),
    ("ViewFieldGroup", "workspaceId", "UUID!"),
    ("ViewFilter", "createdAt", "DateTime!"),
    ("ViewFilter", "deletedAt", "DateTime"),
    ("ViewFilter", "fieldMetadataId", "UUID!"),
    ("ViewFilter", "id", "UUID!"),
    ("ViewFilter", "positionInViewFilterGroup", "Float"),
    ("ViewFilter", "relationTargetFieldMetadataId", "UUID"),
    ("ViewFilter", "subFieldName", "String"),
    ("ViewFilter", "updatedAt", "DateTime!"),
    ("ViewFilter", "value", "JSON!"),
    ("ViewFilter", "viewFilterGroupId", "UUID"),
    ("ViewFilter", "viewId", "UUID!"),
    ("ViewFilter", "workspaceId", "UUID!"),
    ("ViewFilterGroup", "createdAt", "DateTime!"),
    ("ViewFilterGroup", "deletedAt", "DateTime"),
    ("ViewFilterGroup", "id", "UUID!"),
    ("ViewFilterGroup", "parentViewFilterGroupId", "UUID"),
    ("ViewFilterGroup", "positionInViewFilterGroup", "Float"),
    ("ViewFilterGroup", "updatedAt", "DateTime!"),
    ("ViewFilterGroup", "viewId", "UUID!"),
    ("ViewFilterGroup", "workspaceId", "UUID!"),
    ("ViewGroup", "createdAt", "DateTime!"),
    ("ViewGroup", "deletedAt", "DateTime"),
    ("ViewGroup", "fieldValue", "String!"),
    ("ViewGroup", "id", "UUID!"),
    ("ViewGroup", "isVisible", "Boolean!"),
    ("ViewGroup", "position", "Float!"),
    ("ViewGroup", "updatedAt", "DateTime!"),
    ("ViewGroup", "viewId", "UUID!"),
    ("ViewGroup", "workspaceId", "UUID!"),
    ("ViewSort", "createdAt", "DateTime!"),
    ("ViewSort", "deletedAt", "DateTime"),
    ("ViewSort", "fieldMetadataId", "UUID!"),
    ("ViewSort", "id", "UUID!"),
    ("ViewSort", "relationTargetFieldMetadataId", "UUID"),
    ("ViewSort", "subFieldName", "String"),
    ("ViewSort", "updatedAt", "DateTime!"),
    ("ViewSort", "viewId", "UUID!"),
    ("ViewSort", "workspaceId", "UUID!"),
    ("Workspace", "id", "UUID!"),
    ("Workspace", "displayName", "String"),
    ("Workspace", "logo", "String"),
    ("Workspace", "logoFileId", "UUID"),
    ("Workspace", "inviteHash", "String"),
    ("Workspace", "deletedAt", "DateTime"),
    ("Workspace", "createdAt", "DateTime!"),
    ("Workspace", "updatedAt", "DateTime!"),
    ("Workspace", "allowImpersonation", "Boolean!"),
    ("Workspace", "isPublicInviteLinkEnabled", "Boolean!"),
    ("Workspace", "isCampaignClickTrackingEnabled", "Boolean!"),
    ("Workspace", "isCampaignOpenTrackingEnabled", "Boolean!"),
    (
        "Workspace",
        "workspaceDiscoverability",
        "WorkspaceDiscoverability!",
    ),
    ("Workspace", "trashRetentionDays", "Float!"),
    ("Workspace", "eventLogRetentionDays", "Float!"),
    ("Workspace", "workspaceMembersCount", "Float"),
    (
        "Workspace",
        "activationStatus",
        "WorkspaceActivationStatus!",
    ),
    ("Workspace", "metadataVersion", "Float!"),
    ("Workspace", "databaseSchema", "String"),
    ("Workspace", "subdomain", "String!"),
    ("Workspace", "customDomain", "String"),
    ("Workspace", "isGoogleAuthEnabled", "Boolean!"),
    ("Workspace", "isGoogleAuthBypassEnabled", "Boolean!"),
    ("Workspace", "isTwoFactorAuthenticationEnforced", "Boolean!"),
    ("Workspace", "isPasswordAuthEnabled", "Boolean!"),
    ("Workspace", "isPasswordAuthBypassEnabled", "Boolean!"),
    ("Workspace", "isMicrosoftAuthEnabled", "Boolean!"),
    ("Workspace", "isMicrosoftAuthBypassEnabled", "Boolean!"),
    ("Workspace", "isCustomDomainEnabled", "Boolean!"),
    ("Workspace", "isInternalMessagesImportEnabled", "Boolean!"),
    ("Workspace", "allowedEmbeddingOrigins", "[String!]"),
    ("Workspace", "editableProfileFields", "[String!]"),
    ("Workspace", "aiChatModelTier", "AiModelTier!"),
    ("Workspace", "aiAgentModelTier", "AiModelTier!"),
    ("Workspace", "isAutoModelSelectionEnabled", "Boolean!"),
    ("Workspace", "aiModelIdByTier", "JSON!"),
    ("Workspace", "aiEvaluationModelId", "String"),
    (
        "Workspace",
        "aiChatDirectMessageAssistantMode",
        "AiChatAssistantMode!",
    ),
    (
        "Workspace",
        "aiChatInboxAssistantMode",
        "AiChatAssistantMode!",
    ),
    ("Workspace", "aiAdditionalInstructions", "String"),
    ("Workspace", "isInternalImportEnabled", "Boolean!"),
    ("Workspace", "isTrialAvailable", "Boolean!"),
    ("Workspace", "hasValidSignedEnterpriseKey", "Boolean!"),
    ("Workspace", "hasValidEnterpriseValidityToken", "Boolean!"),
    ("Workspace", "workspaceCustomApplicationId", "String!"),
    ("WorkspaceUrls", "customUrl", "String"),
    ("WorkspaceUrls", "subdomainUrl", "String!"),
    ("FeatureFlag", "key", "FeatureFlagKey!"),
    ("FeatureFlag", "value", "Boolean!"),
    ("AiDataPolicy", "requiredDataResidencyRegion", "String"),
    ("AiDataPolicy", "isZeroDataRetentionRequired", "Boolean!"),
    (
        "AiDataPolicy",
        "isProductImprovementDataSharingEnabled",
        "Boolean!",
    ),
    ("AiChatAssistantProfile", "displayName", "String!"),
    ("AiChatAssistantProfile", "avatarShape", "String!"),
    ("AiChatAssistantProfile", "avatarColor", "String!"),
    ("AiChatAssistantProfile", "avatarFace", "String!"),
    ("AiChatAssistantProfile", "isAvatarAnimated", "Boolean!"),
    ("BillingEntitlement", "key", "BillingEntitlementKey!"),
    ("BillingEntitlement", "value", "Boolean!"),
    ("BillingSubscription", "id", "UUID!"),
    ("BillingSubscription", "status", "SubscriptionStatus!"),
    ("BillingSubscription", "interval", "SubscriptionInterval"),
    ("BillingSubscription", "currentPeriodEnd", "DateTime"),
    ("BillingSubscription", "metadata", "JSON!"),
    ("BillingSubscription", "cancelAt", "DateTime"),
    (
        "BillingSubscription",
        "collectionMethod",
        "BillingSubscriptionCollectionMethod",
    ),
    ("BillingSubscription", "hasUserCredits", "Boolean"),
    ("BillingCustomer", "id", "UUID!"),
    ("BillingCustomer", "hasPaymentMethod", "Boolean"),
    (
        "BillingCustomer",
        "userCreditsFallback",
        "UserCreditsFallback!",
    ),
    ("WorkspaceMember", "avatarUrl", "String"),
    ("WorkspaceMember", "calendarStartDay", "Int"),
    ("WorkspaceMember", "colorScheme", "String!"),
    ("WorkspaceMember", "id", "UUID!"),
    ("WorkspaceMember", "locale", "String"),
    ("WorkspaceMember", "timeZone", "String"),
    ("WorkspaceMember", "uiScale", "String!"),
    ("WorkspaceMember", "userEmail", "String!"),
    ("WorkspaceMember", "userId", "UUID!"),
    ("WorkspaceMember", "userWorkspaceId", "UUID"),
];
// rows: 580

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
    ("currentUser", "User"),
    ("currentUserSessions", "UserSession"),
    ("currentWorkspace", "Workspace"),
    ("field", "Field"),
    ("getPageLayout", "PageLayout"),
    ("getPageLayoutTab", "PageLayoutTab"),
    ("getPageLayoutTabs", "PageLayoutTab"),
    ("getPageLayoutWidget", "PageLayoutWidget"),
    ("getPageLayoutWidgets", "PageLayoutWidget"),
    ("createPageLayout", "PageLayout"),
    ("createPageLayoutTab", "PageLayoutTab"),
    ("createPageLayoutWidget", "PageLayoutWidget"),
    ("updatePageLayout", "PageLayout"),
    ("updatePageLayoutTab", "PageLayoutTab"),
    ("updatePageLayoutWidget", "PageLayoutWidget"),
    ("updatePageLayoutWithTabsAndWidgets", "PageLayout"),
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
    ("createManyViewFields", "ViewField"),
    ("createOneField", "Field"),
    ("createOneIndex", "Index"),
    ("createOneObject", "Object"),
    ("createView", "View"),
    ("createViewField", "ViewField"),
    ("createViewFilter", "ViewFilter"),
    ("createViewSort", "ViewSort"),
    ("deleteOneField", "Field"),
    ("deleteOneIndex", "Index"),
    ("deleteOneObject", "Object"),
    ("deleteViewField", "ViewField"),
    ("updateOneField", "Field"),
    ("updateOneObject", "Object"),
    ("updateView", "View"),
    ("updateViewField", "ViewField"),
    ("updateViewFilter", "ViewFilter"),
    ("updateViewSort", "ViewSort"),
    ("barChartData", "BarChartData"),
    ("pieChartData", "PieChartData"),
    ("lineChartData", "LineChartData"),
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
    ("createPageLayout", "PageLayout!"),
    ("createPageLayoutTab", "PageLayoutTab!"),
    ("createPageLayoutWidget", "PageLayoutWidget!"),
    ("destroyPageLayout", "Boolean!"),
    ("destroyPageLayoutTab", "Boolean!"),
    ("destroyPageLayoutWidget", "Boolean!"),
    ("updatePageLayout", "PageLayout!"),
    ("updatePageLayoutTab", "PageLayoutTab!"),
    ("updatePageLayoutWidget", "PageLayoutWidget!"),
    ("updatePageLayoutWithTabsAndWidgets", "PageLayout!"),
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
    ("checkUserExists", "CheckUserExist!"),
    ("currentUser", "User!"),
    ("currentUserSessions", "[UserSession!]!"),
    ("currentWorkspace", "Workspace!"),
    ("findManyApplications", "[Application!]!"),
    ("findManyLogicFunctions", "[LogicFunction!]!"),
    ("frontComponents", "[FrontComponent!]!"),
    ("getPageLayouts", "[PageLayout!]!"),
    ("minimalMetadata", "MinimalMetadata!"),
    ("myConnectedAccounts", "[ConnectedAccountPublicDTO!]!"),
    ("navigationMenuItems", "[NavigationMenuItem!]!"),
    ("barChartData", "BarChartData!"),
    ("pieChartData", "PieChartData!"),
    ("lineChartData", "LineChartData!"),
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
    ("currentUser", &[]),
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
    (
        "createPageLayout",
        &[(
            "input",
            "CreatePageLayoutInput!",
            true,
            "I:CreatePageLayoutInput",
        )],
    ),
    (
        "createPageLayoutTab",
        &[(
            "input",
            "CreatePageLayoutTabInput!",
            true,
            "I:CreatePageLayoutTabInput",
        )],
    ),
    (
        "createPageLayoutWidget",
        &[(
            "input",
            "CreatePageLayoutWidgetInput!",
            true,
            "I:CreatePageLayoutWidgetInput",
        )],
    ),
    ("destroyPageLayout", &[("id", "String!", true, "")]),
    ("destroyPageLayoutTab", &[("id", "String!", true, "")]),
    ("destroyPageLayoutWidget", &[("id", "String!", true, "")]),
    (
        "updatePageLayout",
        &[
            ("id", "String!", true, ""),
            (
                "input",
                "UpdatePageLayoutInput!",
                true,
                "I:UpdatePageLayoutInput",
            ),
        ],
    ),
    (
        "updatePageLayoutTab",
        &[
            ("id", "String!", true, ""),
            (
                "input",
                "UpdatePageLayoutTabInput!",
                true,
                "I:UpdatePageLayoutTabInput",
            ),
        ],
    ),
    (
        "updatePageLayoutWidget",
        &[
            ("id", "String!", true, ""),
            (
                "input",
                "UpdatePageLayoutWidgetInput!",
                true,
                "I:UpdatePageLayoutWidgetInput",
            ),
        ],
    ),
    (
        "updatePageLayoutWithTabsAndWidgets",
        &[
            ("id", "String!", true, ""),
            (
                "input",
                "UpdatePageLayoutWithTabsInput!",
                true,
                "I:UpdatePageLayoutWithTabsInput",
            ),
        ],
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
    (
        "barChartData",
        &[("input", "BarChartDataInput!", true, "I:BarChartDataInput")],
    ),
    (
        "pieChartData",
        &[("input", "PieChartDataInput!", true, "I:PieChartDataInput")],
    ),
    (
        "lineChartData",
        &[("input", "LineChartDataInput!", true, "I:LineChartDataInput")],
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
    ("PageLayoutTabLayoutMode", &["GRID", "VERTICAL_LIST"]),
    (
        "WidgetType",
        &[
            "VIEW",
            "IFRAME",
            "FIELD",
            "FIELDS",
            "GRAPH",
            "STANDALONE_RICH_TEXT",
            "TIMELINE",
            "TASKS",
            "NOTES",
            "FILES",
            "EMAILS",
            "CALENDAR",
            "FIELD_RICH_TEXT",
            "WORKFLOW",
            "WORKFLOW_VERSION",
            "WORKFLOW_RUN",
            "FRONT_COMPONENT",
            "RECORD_TABLE",
            "EMAIL_THREAD",
            "CALL_RECORDING_SUMMARY",
            "CALL_RECORDING_TRANSCRIPT",
            "MESSAGE_CAMPAIGN_BODY",
            "MESSAGE_CAMPAIGN_DETAILS",
            "FORM_FIELD",
            "CHAT_THREADS",
            "CHAT",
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
    (
        "AiModelTier",
        &["extraFast", "fast", "balanced", "smart", "extraSmart"],
    ),
    (
        "AiChatAssistantMode",
        &["NEVER", "MENTION_ONLY", "AUTOMATIC"],
    ),
    (
        "WorkspaceActivationStatus",
        &[
            "ONGOING_CREATION",
            "PENDING_CREATION",
            "CREATED",
            "ACTIVE",
            "INACTIVE",
            "SUSPENDED",
        ],
    ),
    (
        "WorkspaceDiscoverability",
        &["PUBLIC", "MEMBERS_AND_INVITEES", "HIDDEN"],
    ),
    (
        "FeatureFlagKey",
        &[
            "IS_AI_CHAT_COMPONENT_BUILDER_ENABLED",
            "IS_CONFIGURABLE_SEARCH_FIELDS_ENABLED",
            "IS_REST_METADATA_API_NEW_FORMAT_DIRECT",
            "IS_RECORD_LEVEL_SHARING_ENABLED",
            "IS_CALENDAR_EVENT_SHARED_ACROSS_CHANNELS_ENABLED",
            "IS_AI_CHAT_INBOX_ENABLED",
            "IS_AGENT_CHAT_DIRECT_MESSAGE_IDENTITY_ENABLED",
            "IS_MCP_SERVERS_ENABLED",
            "IS_RELATED_RECORD_PATHS_ENABLED",
            "IS_ROW_LEVEL_PERMISSION_RELATION_HOP_ENABLED",
            "IS_CHANNEL_VISIBILITY_RLS_ENABLED",
            "IS_GETTING_STARTED_ENABLED",
            "IS_MESSAGE_ATTACHMENT_ENABLED",
            "IS_AI_DATA_POLICY_ENABLED",
            "IS_CREATE_RECORDS_PERMISSION_ENABLED",
            "IS_ACCESS_GROUPS_ENABLED",
            "IS_PRIVATE_RECORDS_ENABLED",
            "IS_RECORD_GROUP_TABS_ENABLED",
            "IS_CALENDAR_INTERNAL_EVENTS_FILTER_ENABLED",
            "IS_LOOKUP_COLUMNS_ENABLED",
            "IS_INTERNAL_IMPORT_COLUMN_ENABLED",
            "IS_CALENDAR_RECURRING_EVENT_HORIZON_ENABLED",
            "IS_CUSTOMIZABLE_SIDEBAR_ENABLED",
            "IS_APPLICATION_PRICE_BILLING_ENABLED",
        ],
    ),
    (
        "BillingEntitlementKey",
        &[
            "SSO",
            "CUSTOM_DOMAIN",
            "RLS",
            "RECORD_SHARING",
            "AUDIT_LOGS",
            "USAGE_LIMIT",
            "VALIDATION_RULES",
            "CUSTOM_ROLES",
        ],
    ),
    (
        "SubscriptionStatus",
        &[
            "Active",
            "Canceled",
            "Incomplete",
            "IncompleteExpired",
            "PastDue",
            "Paused",
            "Trialing",
            "Unpaid",
        ],
    ),
    ("SubscriptionInterval", &["Month", "Year"]),
    (
        "BillingSubscriptionCollectionMethod",
        &["CHARGE_AUTOMATICALLY", "SEND_INVOICE"],
    ),
    ("UserCreditsFallback", &["WORKSPACE_CREDITS", "STOP"]),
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
        "CreatePageLayoutInput",
        &[
            ("name", "String!", true, ""),
            ("type", "PageLayoutType", false, "E:PageLayoutType"),
            ("objectMetadataId", "UUID", false, ""),
        ],
    ),
    (
        "CreatePageLayoutTabInput",
        &[
            ("title", "String!", true, ""),
            ("position", "Float", false, ""),
            ("pageLayoutId", "UUID!", true, ""),
            (
                "layoutMode",
                "PageLayoutTabLayoutMode",
                false,
                "E:PageLayoutTabLayoutMode",
            ),
        ],
    ),
    (
        "CreatePageLayoutWidgetInput",
        &[
            ("pageLayoutTabId", "UUID!", true, ""),
            ("title", "String!", true, ""),
            ("type", "WidgetType!", true, "E:WidgetType"),
            ("objectMetadataId", "UUID", false, ""),
            ("position", "JSON", false, ""),
            ("configuration", "JSON!", true, ""),
        ],
    ),
    (
        "UpdatePageLayoutInput",
        &[
            ("name", "String", false, ""),
            ("type", "PageLayoutType", false, "E:PageLayoutType"),
            ("objectMetadataId", "UUID", false, ""),
        ],
    ),
    (
        "UpdatePageLayoutTabInput",
        &[
            ("title", "String", false, ""),
            ("position", "Float", false, ""),
            ("icon", "String", false, ""),
            (
                "layoutMode",
                "PageLayoutTabLayoutMode",
                false,
                "E:PageLayoutTabLayoutMode",
            ),
        ],
    ),
    (
        "UpdatePageLayoutWidgetInput",
        &[
            ("pageLayoutTabId", "UUID", false, ""),
            ("title", "String", false, ""),
            ("type", "WidgetType", false, "E:WidgetType"),
            ("objectMetadataId", "UUID", false, ""),
            ("position", "JSON", false, ""),
            ("configuration", "JSON", false, ""),
            ("conditionalDisplay", "JSON", false, ""),
            ("conditionalAvailabilityExpression", "String", false, ""),
            ("isActive", "Boolean", false, ""),
        ],
    ),
    (
        "UpdatePageLayoutWithTabsInput",
        &[
            ("name", "String!", true, ""),
            ("type", "PageLayoutType!", true, "E:PageLayoutType"),
            ("objectMetadataId", "UUID", false, ""),
            ("isFirstTabPinned", "Boolean", false, ""),
            (
                "tabs",
                "[UpdatePageLayoutTabWithWidgetsInput!]!",
                true,
                "I:UpdatePageLayoutTabWithWidgetsInput",
            ),
        ],
    ),
    (
        "UpdatePageLayoutTabWithWidgetsInput",
        &[
            ("id", "UUID!", true, ""),
            ("title", "String!", true, ""),
            ("position", "Float!", true, ""),
            ("icon", "String", false, ""),
            (
                "layoutMode",
                "PageLayoutTabLayoutMode",
                false,
                "E:PageLayoutTabLayoutMode",
            ),
            (
                "widgets",
                "[UpdatePageLayoutWidgetWithIdInput!]!",
                true,
                "I:UpdatePageLayoutWidgetWithIdInput",
            ),
        ],
    ),
    (
        "UpdatePageLayoutWidgetWithIdInput",
        &[
            ("id", "UUID!", true, ""),
            ("pageLayoutTabId", "UUID!", true, ""),
            ("title", "String!", true, ""),
            ("type", "WidgetType!", true, "E:WidgetType"),
            ("objectMetadataId", "UUID", false, ""),
            ("position", "JSON", false, ""),
            ("configuration", "JSON", false, ""),
            ("conditionalDisplay", "JSON", false, ""),
            ("conditionalAvailabilityExpression", "String", false, ""),
        ],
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
            ("isPrivate", "Boolean", false, ""),
            ("isSystemSideEffect", "Boolean", false, ""),
            ("universalIdentifier", "UUID", false, ""),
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
            ("isPrivate", "Boolean", false, ""),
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
    (
        "BarChartDataInput",
        &[
            ("objectMetadataId", "UUID!", true, ""),
            ("configuration", "JSON!", true, ""),
        ],
    ),
    (
        "PieChartDataInput",
        &[
            ("objectMetadataId", "UUID!", true, ""),
            ("configuration", "JSON!", true, ""),
        ],
    ),
    (
        "LineChartDataInput",
        &[
            ("objectMetadataId", "UUID!", true, ""),
            ("configuration", "JSON!", true, ""),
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

fn union_members(type_name: &str) -> Option<&'static [UnionMember]> {
    UNION_REGISTRY
        .iter()
        .find(|(name, _)| *name == type_name)
        .map(|(_, members)| *members)
}

fn known_type(name: &str) -> bool {
    !PORT_ONLY_TYPE_NAMES.contains(&name)
        && (TYPE_REGISTRY
            .iter()
            .any(|(candidate, _, _)| *candidate == name)
            || ENUM_VALUES.iter().any(|(candidate, _)| *candidate == name)
            || INPUT_TYPES.iter().any(|(candidate, _)| *candidate == name)
            || SCALAR_TYPES.contains(&name)
            || META_TYPES.iter().any(|(candidate, _)| *candidate == name)
            || UNION_REGISTRY.iter().any(|(union, members)| {
                *union == name || members.iter().any(|(member, _)| *member == name)
            }))
}

fn known_type_names() -> Vec<&'static str> {
    let mut names: Vec<&'static str> = Vec::new();

    names.extend(TYPE_REGISTRY.iter().map(|(name, _, _)| *name));
    names.extend(ENUM_VALUES.iter().map(|(name, _)| *name));
    names.extend(INPUT_TYPES.iter().map(|(name, _)| *name));
    names.extend(SCALAR_TYPES.iter().copied());
    names.extend(META_TYPES.iter().map(|(name, _)| *name));

    for (union, members) in UNION_REGISTRY {
        names.push(union);
        names.extend(members.iter().map(|(name, _)| *name));
    }

    names.retain(|name| !PORT_ONLY_TYPE_NAMES.contains(name));
    names.sort_unstable();
    names.dedup();

    names
}

fn unknown_type_error(name: &str) -> GraphQlError {
    GraphQlError::validation(format!(
        "Unknown type \"{name}\".{}",
        did_you_mean(name, &known_type_names())
    ))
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

fn list_item_type(type_ref: &str) -> &str {
    let inner = bare_type(type_ref);

    match inner
        .strip_prefix('[')
        .and_then(|rest| rest.strip_suffix(']'))
    {
        Some(item) => item,
        None => inner,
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

fn enum_values_of(enum_name: &str) -> &'static [&'static str] {
    ENUM_VALUES
        .iter()
        .find(|(name, _)| *name == enum_name)
        .map(|(_, values)| *values)
        .unwrap_or_default()
}

fn enum_suggestion(word: &str, enum_name: &str) -> String {
    let threshold = word.chars().count() * 2 / 5 + 1;
    let mut matches: Vec<(usize, &str)> = enum_values_of(enum_name)
        .iter()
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
    let joined = or_list(&quoted);

    if joined.is_empty() {
        return String::new();
    }

    format!(" Did you mean the enum value {joined}?")
}

fn or_list(items: &[String]) -> String {
    let Some((last, head)) = items.split_last() else {
        return String::new();
    };

    match head {
        [] => last.clone(),
        [only] => format!("{only} or {last}"),
        _ => format!("{}, or {}", head.join(", "), last),
    }
}

fn did_you_mean(word: &str, options: &[&str]) -> String {
    let threshold = word.chars().count() * 2 / 5 + 1;
    let mut matches: Vec<(usize, &str)> = options
        .iter()
        .filter(|option| !option.eq_ignore_ascii_case(word))
        .map(|option| (edit_distance(word, option, threshold), *option))
        .filter(|(distance, _)| *distance <= threshold)
        .collect();

    matches.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(right.1)));
    matches.truncate(5);

    let quoted: Vec<String> = matches
        .iter()
        .map(|(_, option)| format!("\"{option}\""))
        .collect();
    let joined = or_list(&quoted);

    if joined.is_empty() {
        return String::new();
    }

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

fn without_suggestion(message: &str) -> String {
    let mut out = String::with_capacity(message.len());
    let mut rest = message;

    while let Some(index) = rest.find(" Did you mean") {
        out.push_str(&rest[..index]);

        let Some(tail) = rest[index..].find('?') else {
            out.push_str(&rest[index..]);
            rest = "";
            break;
        };

        rest = &rest[index + tail + 1..];
    }

    out.push_str(rest);
    out
}

pub fn hide_suggestions(errors: &mut [GraphQlError]) {
    for error in errors {
        error.message = without_suggestion(&error.message);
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
    if let Some(members) = union_members(type_name) {
        validate_union_selection(selection, type_name, members, errors);

        return;
    }

    let Some((fields, children)) = registry(type_name) else {
        return;
    };

    for field in selection {
        if field.name == TYPENAME {
            continue;
        }

        if let Some(condition) = field.type_condition.as_deref() {
            if !known_type(condition) {
                errors.push(unknown_type_error(condition));
                continue;
            }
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
            if let Some(type_text) = object_field_type(type_name, &field.name) {
                errors.push(GraphQlError::validation(format!(
                    "Field \"{}\" of type \"{type_text}\" must have a selection of subfields. \
                     Did you mean \"{} {{ ... }}\"?",
                    field.name, field.name
                )));
            }
            continue;
        }

        if !field.selection.is_empty() {
            if let Some(type_text) = scalar_field_type(type_name, &field.name) {
                errors.push(GraphQlError::validation(format!(
                    "Field \"{}\" must not have a selection since type \"{type_text}\" has no subfields.",
                    field.name
                )));
                continue;
            }
        }

        if let Some(child) = child_type(children, &field.name) {
            validate_selection(&field.selection, child, errors);
        }
    }
}

fn scalar_field_type(type_name: &str, field: &str) -> Option<&'static str> {
    SCALAR_FIELD_TYPES
        .iter()
        .find(|(owner, name, _)| *owner == type_name && *name == field)
        .map(|(_, _, type_text)| *type_text)
}

fn validate_union_selection(
    selection: &[FieldSelection],
    type_name: &str,
    members: &'static [UnionMember],
    errors: &mut Vec<GraphQlError>,
) {
    for field in selection {
        if field.name == TYPENAME {
            continue;
        }

        let Some(condition) = field.type_condition.as_deref() else {
            errors.push(union_field_error(&field.name, type_name, members));
            continue;
        };

        if condition == type_name {
            errors.push(union_field_error(&field.name, type_name, members));
            continue;
        }

        let Some((_, member_fields)) = members.iter().find(|(name, _)| *name == condition) else {
            if !known_type(condition) {
                errors.push(unknown_type_error(condition));
            } else {
                errors.push(GraphQlError::validation(format!(
                    "Fragment cannot be spread here as objects of type \"{type_name}\" \
                     can never be of type \"{condition}\"."
                )));
            }
            continue;
        };

        if !member_fields.contains(&field.name.as_str()) {
            errors.push(GraphQlError::validation(format!(
                "Cannot query field \"{}\" on type \"{condition}\".{}",
                field.name,
                did_you_mean(&field.name, member_fields)
            )));
        }
    }
}

fn union_field_error(
    field_name: &str,
    type_name: &str,
    members: &'static [UnionMember],
) -> GraphQlError {
    GraphQlError::validation(format!(
        "Cannot query field \"{}\" on type \"{type_name}\".{}",
        field_name,
        union_fragment_suggestion(field_name, members)
    ))
}

fn union_fragment_suggestion(field_name: &str, members: &'static [UnionMember]) -> String {
    let mut names: Vec<&'static str> = members
        .iter()
        .filter(|(_, fields)| fields.contains(&field_name))
        .map(|(name, _)| *name)
        .collect();

    if names.is_empty() {
        return String::new();
    }

    names.sort_unstable();
    names.truncate(5);

    let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();

    format!(
        " Did you mean to use an inline fragment on {}?",
        or_list(&quoted)
    )
}

fn object_field_type(type_name: &str, field: &str) -> Option<&'static str> {
    OBJECT_FIELD_TYPES
        .iter()
        .find(|(owner, name, _)| *owner == type_name && *name == field)
        .map(|(_, _, type_text)| *type_text)
}

fn validate_input_value(
    lit: &Lit,
    type_ref: &str,
    kind: &str,
    from_var: bool,
    outcome: &mut ValidationOutcome,
) {
    if lit.value.is_null() {
        if is_required(type_ref) {
            push(
                outcome,
                from_var,
                if from_var {
                    format!("Expected non-nullable type \"{type_ref}\" not to be null.")
                } else {
                    format!("Expected value of type \"{type_ref}\", found null.")
                },
            );
        }

        return;
    }

    if is_list_type(type_ref) {
        if lit.value.is_array() {
            for item in &lit.items {
                validate_input_value(item, list_item_type(type_ref), kind, from_var, outcome);
            }
        } else {
            validate_input_value(lit, list_item_type(type_ref), kind, from_var, outcome);
        }

        return;
    }

    if let Some(enum_name) = kind.strip_prefix("E:") {
        if let Some(text) = lit.value.as_str() {
            if !from_var && lit.quoted {
                push(
                    outcome,
                    false,
                    format!(
                        "Enum \"{enum_name}\" cannot represent non-enum value: {}.",
                        lit.value
                    ),
                );
            } else if !enum_has(enum_name, text) {
                push(
                    outcome,
                    from_var,
                    format!(
                        "Value \"{text}\" does not exist in \"{enum_name}\" enum.{}",
                        enum_suggestion(text, enum_name)
                    ),
                );
            }
        } else if from_var {
            push(
                outcome,
                true,
                format!(
                    "Enum \"{enum_name}\" cannot represent non-string value: {}.",
                    lit.value
                ),
            );
        } else {
            push(
                outcome,
                false,
                format!(
                    "Enum \"{enum_name}\" cannot represent non-enum value: {}.",
                    lit.value
                ),
            );
        }

        return;
    }

    if let Some(input_name) = kind.strip_prefix("I:") {
        validate_input_object(lit, input_name, type_ref, from_var, outcome);
        return;
    }

    if let Some(message) = scalar_message(named_type(type_ref), &lit.value) {
        push(outcome, from_var, message);
    }
}

fn validate_input_object(
    lit: &Lit,
    input_name: &str,
    type_ref: &str,
    from_var: bool,
    outcome: &mut ValidationOutcome,
) {
    let Some(fields) = input_fields(input_name) else {
        return;
    };

    let Some(object) = lit.value.as_object() else {
        push(
            outcome,
            from_var,
            if from_var {
                format!("Expected type \"{input_name}\" to be an object.")
            } else {
                format!(
                    "Expected value of type \"{type_ref}\", found {}.",
                    lit.value
                )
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

    for (key, item_value) in object {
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

        match lit.fields.iter().find(|(name, _)| name == key) {
            Some((_, child)) => {
                validate_input_value(child, field_type, field_kind, from_var, outcome)
            }
            None => validate_input_value(
                &lit_from_json(item_value),
                field_type,
                field_kind,
                from_var,
                outcome,
            ),
        }
    }
}

fn validate_arguments(
    field: &FieldSelection,
    is_mutation: bool,
    raw: &str,
    variables: &Value,
    arg_lits: &[(String, Lit)],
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

        let lit = if from_var {
            lit_from_json(value)
        } else {
            arg_lits
                .iter()
                .find(|(name, _)| name == arg)
                .map(|(_, parsed)| parsed.clone())
                .unwrap_or_else(|| lit_from_json(value))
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

        if lit.value.is_null() {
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

        validate_input_value(&lit, type_ref, kind, from_var, outcome);
    }
}

const SCHEMA_FIELD: &str = "__schema";
const TYPE_FIELD: &str = "__type";

type MetaFields = &'static [(&'static str, &'static str)];

const META_TYPES: &[(&str, MetaFields)] = &[
    (
        "__Schema",
        &[
            ("description", "String"),
            ("types", "[__Type!]!"),
            ("queryType", "__Type!"),
            ("mutationType", "__Type"),
            ("subscriptionType", "__Type"),
            ("directives", "[__Directive!]!"),
        ],
    ),
    (
        "__Type",
        &[
            ("kind", "__TypeKind!"),
            ("name", "String"),
            ("description", "String"),
            ("specifiedByURL", "String"),
            ("fields", "[__Field!]"),
            ("interfaces", "[__Type!]"),
            ("possibleTypes", "[__Type!]"),
            ("enumValues", "[__EnumValue!]"),
            ("inputFields", "[__InputValue!]"),
            ("ofType", "__Type"),
            ("isOneOf", "Boolean"),
        ],
    ),
    (
        "__Field",
        &[
            ("name", "String!"),
            ("description", "String"),
            ("args", "[__InputValue!]!"),
            ("type", "__Type!"),
            ("isDeprecated", "Boolean!"),
            ("deprecationReason", "String"),
        ],
    ),
    (
        "__InputValue",
        &[
            ("name", "String!"),
            ("description", "String"),
            ("type", "__Type!"),
            ("defaultValue", "String"),
            ("isDeprecated", "Boolean!"),
            ("deprecationReason", "String"),
        ],
    ),
    (
        "__EnumValue",
        &[
            ("name", "String!"),
            ("description", "String"),
            ("isDeprecated", "Boolean!"),
            ("deprecationReason", "String"),
        ],
    ),
    (
        "__Directive",
        &[
            ("name", "String!"),
            ("description", "String"),
            ("isRepeatable", "Boolean!"),
            ("locations", "[__DirectiveLocation!]!"),
            ("args", "[__InputValue!]!"),
            ("isDeprecated", "Boolean!"),
            ("deprecationReason", "String"),
        ],
    ),
];

const ANONYMOUS_SUBSCRIPTION_INTROSPECTION: &str =
    "Anonymous Subscription must not select an introspection top level field.";

fn meta_fields(type_name: &str) -> Option<MetaFields> {
    META_TYPES
        .iter()
        .find(|(name, _)| *name == type_name)
        .map(|(_, fields)| *fields)
}

fn meta_base_type(type_ref: &str) -> &str {
    type_ref.trim_matches(|c: char| c == '!' || c == '[' || c == ']')
}

fn is_meta_ref(type_ref: &str) -> bool {
    type_ref.contains("__")
}

fn introspection_disabled(field: &FieldSelection) -> GraphQlError {
    GraphQlError::validation(format!(
        "GraphQL introspection has been disabled, but the requested query contained the field \"{}\".",
        field.name
    ))
}

fn meta_leaf_errors(field: &FieldSelection, type_ref: &str) -> Vec<GraphQlError> {
    let has_subfields = meta_fields(meta_base_type(type_ref)).is_some();

    if field.selection.is_empty() && has_subfields {
        return vec![GraphQlError::validation(format!(
            "Field \"{}\" of type \"{type_ref}\" must have a selection of subfields. Did you mean \"{} {{ ... }}\"?",
            field.name, field.name
        ))];
    }

    if !field.selection.is_empty() && !has_subfields {
        return vec![GraphQlError::validation(format!(
            "Field \"{}\" must not have a selection since type \"{type_ref}\" has no subfields.",
            field.name
        ))];
    }

    Vec::new()
}

fn collect_meta_errors(
    selection: &[FieldSelection],
    type_name: &str,
    errors: &mut Vec<GraphQlError>,
) {
    let Some(fields) = meta_fields(type_name) else {
        return;
    };
    let names: Vec<&str> = fields.iter().map(|(name, _)| *name).collect();

    for field in selection {
        if field.name == TYPENAME {
            continue;
        }

        let Some((_, type_ref)) = fields.iter().find(|(name, _)| *name == field.name) else {
            errors.push(GraphQlError::validation(format!(
                "Cannot query field \"{}\" on type \"{type_name}\".{}",
                field.name,
                did_you_mean(&field.name, &names)
            )));
            continue;
        };

        errors.extend(meta_leaf_errors(field, type_ref));

        if is_meta_ref(type_ref) {
            errors.push(introspection_disabled(field));
        }

        collect_meta_errors(&field.selection, meta_base_type(type_ref), errors);
    }
}

pub fn root_type_name(kind: OperationKind) -> &'static str {
    match kind {
        OperationKind::Query => "Query",
        OperationKind::Mutation => "Mutation",
        OperationKind::Subscription => "Subscription",
    }
}

pub fn is_root_typename(field: &FieldSelection, kind: OperationKind) -> bool {
    field.name == TYPENAME && matches!(kind, OperationKind::Query | OperationKind::Mutation)
}

pub fn introspection_errors(field: &FieldSelection, kind: OperationKind) -> Vec<GraphQlError> {
    let root_field = field.name.as_str();

    if kind == OperationKind::Subscription {
        if !matches!(root_field, SCHEMA_FIELD | TYPE_FIELD | "__typename") {
            return Vec::new();
        }

        let mut errors = vec![GraphQlError::validation(
            ANONYMOUS_SUBSCRIPTION_INTROSPECTION,
        )];

        if root_field != TYPENAME {
            errors.push(GraphQlError::validation(format!(
                "Cannot query field \"{root_field}\" on type \"Subscription\"."
            )));
        }

        return errors;
    }

    if kind != OperationKind::Query || !matches!(root_field, SCHEMA_FIELD | TYPE_FIELD) {
        return Vec::new();
    }

    let type_ref = if root_field == SCHEMA_FIELD {
        "__Schema!"
    } else {
        "__Type"
    };

    let mut errors = meta_leaf_errors(field, type_ref);
    errors.push(introspection_disabled(field));

    if root_field == TYPE_FIELD && field.argument("name").is_none() {
        errors.push(GraphQlError::validation(
            "Field \"__type\" argument \"name\" of type \"String!\" is required, but it was not provided.",
        ));
    }

    collect_meta_errors(&field.selection, meta_base_type(type_ref), &mut errors);

    errors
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
    arg_lits: &[(String, Lit)],
) -> ValidationOutcome {
    let mut outcome = ValidationOutcome {
        errors: Vec::new(),
        coerce: false,
        coercion: Vec::new(),
    };
    if let Some((_, type_ref)) = ROOT_TYPE_TEXTS.iter().find(|(name, _)| *name == field.name) {
        let leaf = SCALAR_TYPES.contains(&named_type(type_ref))
            || ENUM_VALUES
                .iter()
                .any(|(name, _)| *name == named_type(type_ref));

        if field.selection.is_empty() && !leaf {
            outcome.errors.push(GraphQlError::validation(format!(
                "Field \"{}\" of type \"{type_ref}\" must have a selection of subfields. Did you mean \"{} {{ ... }}\"?",
                field.name, field.name
            )));
        }

        if !field.selection.is_empty() && leaf {
            outcome.errors.push(GraphQlError::validation(format!(
                "Field \"{}\" must not have a selection since type \"{type_ref}\" has no subfields.",
                field.name
            )));
        }
    }

    validate_arguments(
        field,
        kind == OperationKind::Mutation,
        raw,
        variables,
        arg_lits,
        &mut outcome,
    );

    if !field.selection.is_empty() {
        if let Some((_, type_name)) = ROOT_FIELDS.iter().find(|(name, _)| *name == field.name) {
            validate_selection(&field.selection, type_name, &mut outcome.errors);
        }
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
        let outcome = validate(
            &selected.field,
            selected.kind,
            &raw,
            &request.variables,
            &selected.arg_lits,
        );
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

    fn outcome_of(query: &str, variables: Value) -> ValidationOutcome {
        let body = GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(variables),
            extensions: None,
        };
        let raw = query.to_string();
        let request = parse_request(body).expect("parse");
        let selected = select_operation(&request).expect("select");
        validate(
            &selected.field,
            selected.kind,
            &raw,
            &request.variables,
            &selected.arg_lits,
        )
    }

    fn messages(query: &str, variables: Value) -> Vec<String> {
        outcome_of(query, variables)
            .errors
            .iter()
            .map(|error| error.message.clone())
            .collect()
    }

    fn codes_and_coercion(query: &str, variables: Value) -> (Vec<&'static str>, bool) {
        let outcome = outcome_of(query, variables);
        let codes: Vec<&'static str> = outcome.errors.iter().map(|error| error.code).collect();
        (codes, outcome.coerce)
    }

    fn hidden_messages(query: &str, variables: Value) -> Vec<String> {
        let mut outcome = outcome_of(query, variables);
        hide_suggestions(&mut outcome.errors);

        outcome
            .errors
            .iter()
            .map(|error| error.message.clone())
            .collect()
    }

    #[test]
    fn requests_without_a_credential_lose_every_validation_suggestion() {
        assert_eq!(
            hidden_messages("query{ getViews(viewTypes:[KANBA]){ id } }", json!({})),
            vec!["Value \"KANBA\" does not exist in \"ViewType\" enum."]
        );
        assert_eq!(
            hidden_messages("query{ getViews(viewType:1){ id } }", json!({})),
            vec!["Unknown argument \"viewType\" on field \"Query.getViews\"."]
        );
        assert_eq!(
            hidden_messages("query{ getViews }", json!({})),
            vec!["Field \"getViews\" of type \"[View!]!\" must have a selection of subfields."]
        );
        assert_eq!(
            hidden_messages(
                "mutation{ createView(input:{namx:\"a\"}){ id } }",
                json!({})
            ),
            vec![
                "Field \"CreateViewInput.name\" of required type \"String!\" was not provided.",
                "Field \"CreateViewInput.objectMetadataId\" of required type \"UUID!\" was not provided.",
                "Field \"CreateViewInput.icon\" of required type \"String!\" was not provided.",
                "Field \"namx\" is not defined by type \"CreateViewInput\"."
            ]
        );
    }

    #[test]
    fn variable_coercion_errors_keep_their_suggestions() {
        let outcome = outcome_of(
            "query V($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }",
            json!({"viewTypes": ["KANBA"]}),
        );
        assert!(outcome.coerce);
        assert_eq!(
            outcome
                .errors
                .iter()
                .map(|error| error.message.clone())
                .collect::<Vec<String>>(),
            vec![
                "Value \"KANBA\" does not exist in \"ViewType\" enum. Did you mean the enum value \"KANBAN\"?"
            ]
        );
    }

    #[test]
    fn only_the_suggestion_clause_between_spaces_and_a_question_mark_is_cut() {
        let mut errors = vec![
            GraphQlError::validation("Field \"x\" Did you mean \"y\""),
            GraphQlError::validation("a Did you mean b? c Did you mean d? e"),
        ];
        hide_suggestions(&mut errors);
        assert_eq!(errors[0].message, "Field \"x\" Did you mean \"y\"");
        assert_eq!(errors[1].message, "a c e");
    }

    #[test]
    fn view_roots_reject_subfields_the_reference_does_not_expose() {
        assert_eq!(
            messages("query{ getViews{ edges{ node{ id } } } }", json!({})),
            vec!["Cannot query field \"edges\" on type \"View\"."]
        );
        assert_eq!(
            messages("query{ getViews{ bogusZzz } }", json!({})),
            vec!["Cannot query field \"bogusZzz\" on type \"View\"."]
        );
        assert_eq!(
            messages(
                "query{ getViewFields(viewId:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"ViewField\"."]
        );
        assert_eq!(
            messages(
                "query{ getViewFilters(viewId:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"ViewFilter\"."]
        );
        assert_eq!(
            messages(
                "query{ getViewSorts(viewId:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"ViewSort\"."]
        );
        assert_eq!(
            messages(
                "query{ getViewGroups(viewId:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"ViewGroup\"."]
        );
        assert_eq!(
            messages(
                "query{ getViewFilterGroups(viewId:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"ViewFilterGroup\"."]
        );
        assert_eq!(
            messages(
                "query{ getViewFieldGroups(viewId:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"ViewFieldGroup\"."]
        );
    }

    #[test]
    fn view_family_selections_the_reference_accepts_stay_clean() {
        for query in [
            "query{ getViews{ id name key objectMetadataId viewFields{ id } } }",
            "query{ getViewFields(viewId:\"00000000-0000-4000-8000-000000000001\"){ id fieldMetadataId viewId position } }",
            "query{ getViewFilters(viewId:\"00000000-0000-4000-8000-000000000001\"){ id viewFilterGroupId } }",
            "query{ getViewSorts(viewId:\"00000000-0000-4000-8000-000000000001\"){ id fieldMetadataId direction } }",
            "query{ getViewGroups(viewId:\"00000000-0000-4000-8000-000000000001\"){ id fieldValue position isVisible } }",
        ] {
            let (codes, coerce) = codes_and_coercion(query, json!({}));
            assert!(codes.is_empty(), "{query} -> {codes:?}");
            assert!(!coerce, "{query}");
        }
    }

    #[test]
    fn missing_view_family_arguments_report_the_reference_contract() {
        assert_eq!(
            messages("query{ getViewFields{ id } }", json!({})),
            vec![
                "Field \"getViewFields\" argument \"viewId\" of type \"String!\" is required, but it was not provided."
            ]
        );
        assert!(
            messages("query{ getViewFilters{ id } }", json!({})).is_empty(),
            "the reference declares getViewFilters(viewId: String)"
        );
        assert_eq!(
            messages("query{ getViewFilterGroup{ id } }", json!({})),
            vec![
                "Field \"getViewFilterGroup\" argument \"id\" of type \"String!\" is required, but it was not provided."
            ]
        );
        assert_eq!(
            messages("query{ getPageLayoutTabs{ id } }", json!({})),
            vec![
                "Field \"getPageLayoutTabs\" argument \"pageLayoutId\" of type \"String!\" is required, but it was not provided."
            ]
        );
        assert_eq!(
            messages("query{ getPageLayoutWidgets{ id } }", json!({})),
            vec![
                "Field \"getPageLayoutWidgets\" argument \"pageLayoutTabId\" of type \"String!\" is required, but it was not provided."
            ]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutWidgets(pageLayoutId:\"00000000-0000-4000-8000-000000000001\"){ id } }",
                json!({})
            ),
            vec![
                "Unknown argument \"pageLayoutId\" on field \"Query.getPageLayoutWidgets\". Did you mean \"pageLayoutTabId\"?",
                "Field \"getPageLayoutWidgets\" argument \"pageLayoutTabId\" of type \"String!\" is required, but it was not provided."
            ]
        );
    }

    #[test]
    fn enum_argument_literals_are_static_and_variables_coerce() {
        let literal = "query{ getViews(viewTypes:[BOGUS_VIEW_TYPE]){ id } }";
        let (codes, coerce) = codes_and_coercion(literal, json!({}));
        assert_eq!(codes, vec![GRAPHQL_VALIDATION_FAILED]);
        assert!(!coerce);
        assert_eq!(
            messages(literal, json!({})),
            vec!["Value \"BOGUS_VIEW_TYPE\" does not exist in \"ViewType\" enum."]
        );

        let variable = "query G($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }";
        let (codes, coerce) =
            codes_and_coercion(variable, json!({"viewTypes": ["BOGUS_VIEW_TYPE"]}));
        assert_eq!(codes, vec![BAD_USER_INPUT]);
        assert!(coerce);
        assert_eq!(
            messages(variable, json!({"viewTypes": ["BOGUS_VIEW_TYPE"]})),
            vec!["Value \"BOGUS_VIEW_TYPE\" does not exist in \"ViewType\" enum."]
        );
    }

    #[test]
    fn a_declared_variable_type_mismatch_is_static_and_hides_coercion() {
        let query = "query V($viewTypes: String){ getViews(viewTypes:$viewTypes){ id } }";
        let (codes, coerce) = codes_and_coercion(query, json!({"viewTypes": "TABLE"}));
        assert_eq!(codes, vec![GRAPHQL_VALIDATION_FAILED]);
        assert!(!coerce);
        assert_eq!(
            messages(query, json!({"viewTypes": "TABLE"})),
            vec![
                "Variable \"$viewTypes\" of type \"String\" used in position expecting type \"[ViewType!]\"."
            ]
        );

        let input =
            "mutation I($input: CreateOneObjectInput){ createOneObject(input:$input){ id } }";
        let (codes, coerce) = codes_and_coercion(input, json!({"input": {"object": {}}}));
        assert_eq!(codes, vec![GRAPHQL_VALIDATION_FAILED]);
        assert!(!coerce);
        assert_eq!(
            messages(input, json!({"input": {"object": {}}})),
            vec![
                "Variable \"$input\" of type \"CreateOneObjectInput\" used in position expecting type \"CreateOneObjectInput!\"."
            ]
        );
    }

    #[test]
    fn a_scalar_overflow_variable_coercion_reports_the_scalar_name() {
        let query = "query O($objectMetadataId: String){ getViews(objectMetadataId:$objectMetadataId){ id } }";
        let (codes, coerce) = codes_and_coercion(query, json!({"objectMetadataId": 12345}));
        assert_eq!(codes, vec![BAD_USER_INPUT]);
        assert!(coerce);
        assert_eq!(
            messages(query, json!({"objectMetadataId": 12345})),
            vec!["String cannot represent a non string value: 12345"]
        );
    }

    #[test]
    fn objects_arguments_stay_optional_like_the_reference() {
        for query in [
            "query{ objects{ edges{ node{ id } } } }",
            "query{ objects(paging:{first:1}){ edges{ node{ id } } } }",
            "query{ objects(paging:{first:1}, filter:{}){ edges{ node{ id } } } }",
            "query{ objects(filter:{isActive:{is:true}}){ edges{ node{ id } } } }",
        ] {
            let (codes, coerce) = codes_and_coercion(query, json!({}));
            assert!(codes.is_empty(), "{query} -> {codes:?}");
            assert!(!coerce, "{query}");
        }
    }

    #[test]
    fn input_object_field_errors_name_the_defining_type() {
        assert_eq!(
            messages(
                "query{ objects(paging:{bogusProp:1}, filter:{}){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Field \"bogusProp\" is not defined by type \"CursorPaging\"."]
        );
        assert_eq!(
            messages(
                "query{ objects(paging:{first:1}, filter:{bogusProp:1}){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Field \"bogusProp\" is not defined by type \"ObjectFilter\"."]
        );
        assert_eq!(
            messages("query{ objects(paging:{limit:10}){ edges{ node{ id } } } }", json!({})),
            vec![
                "Field \"limit\" is not defined by type \"CursorPaging\". Did you mean \"first\" or \"last\"?"
            ]
        );
        assert_eq!(
            messages(
                "query{ objects(filter:{isActive:{bogusZzz:true}}){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Field \"bogusZzz\" is not defined by type \"BooleanFieldComparison\"."]
        );
        assert_eq!(
            messages(
                "query{ objects(filter:{and:[{bogusZzz:true}]}){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Field \"bogusZzz\" is not defined by type \"ObjectFilter\"."]
        );
    }

    #[test]
    fn bare_scalars_in_a_comparison_position_keep_the_literal_and_variable_wordings() {
        let literal = "query{ objects(filter:{isActive:true}){ edges{ node{ id } } } }";
        let (codes, coerce) = codes_and_coercion(literal, json!({}));
        assert_eq!(codes, vec![GRAPHQL_VALIDATION_FAILED]);
        assert!(!coerce);
        assert_eq!(
            messages(literal, json!({})),
            vec!["Expected value of type \"BooleanFieldComparison\", found true."]
        );

        let variable =
            "query F($filter: ObjectFilter){ objects(filter:$filter){ edges{ node{ id } } } }";
        let (codes, coerce) = codes_and_coercion(variable, json!({"filter": {"isActive": true}}));
        assert_eq!(codes, vec![BAD_USER_INPUT]);
        assert!(coerce);
        assert_eq!(
            messages(variable, json!({"filter": {"isActive": true}})),
            vec!["Expected type \"BooleanFieldComparison\" to be an object."]
        );
    }

    #[test]
    fn variable_supplied_input_objects_recurse_like_literals() {
        let query =
            "query P($paging: CursorPaging){ objects(paging:$paging){ edges{ node{ id } } } }";
        let (codes, coerce) = codes_and_coercion(query, json!({"paging": {"bogusProp": 5}}));
        assert_eq!(codes, vec![BAD_USER_INPUT]);
        assert!(coerce);
        assert_eq!(
            messages(query, json!({"paging": {"bogusProp": 5}})),
            vec!["Field \"bogusProp\" is not defined by type \"CursorPaging\"."]
        );

        let nested =
            "query F($filter: ObjectFilter){ objects(filter:$filter){ edges{ node{ id } } } }";
        let (codes, _) =
            codes_and_coercion(nested, json!({"filter": {"isActive": {"bogusZzz": true}}}));
        assert_eq!(codes, vec![BAD_USER_INPUT]);
        assert_eq!(
            messages(nested, json!({"filter": {"isActive": {"bogusZzz": true}}})),
            vec!["Field \"bogusZzz\" is not defined by type \"BooleanFieldComparison\"."]
        );
    }

    #[test]
    fn required_input_fields_are_reported_in_schema_order() {
        let found = messages(
            "mutation{ createOneObject(input:{object:{nameSingular:\"probe\"}}){ id } }",
            json!({}),
        );
        assert_eq!(
            found[0],
            "Field \"CreateObjectInput.namePlural\" of required type \"String!\" was not provided."
        );
        assert_eq!(
            found[1],
            "Field \"CreateObjectInput.labelSingular\" of required type \"String!\" was not provided."
        );
        assert_eq!(
            found[2],
            "Field \"CreateObjectInput.labelPlural\" of required type \"String!\" was not provided."
        );
        assert_eq!(
            messages(
                "mutation{ createOneObject(input:{object:{id:1}}){ id } }",
                json!({})
            )[0],
            "Field \"CreateObjectInput.nameSingular\" of required type \"String!\" was not provided."
        );
        assert_eq!(
            messages("mutation{ createOneObject(input:{bogusProp:1}){ id } }", json!({})),
            vec![
                "Field \"CreateOneObjectInput.object\" of required type \"CreateObjectInput!\" was not provided.",
                "Field \"bogusProp\" is not defined by type \"CreateOneObjectInput\"."
            ]
        );
    }

    #[test]
    fn mutation_arguments_keep_their_required_contract() {
        assert_eq!(
            messages("mutation{ createOneObject{ id } }", json!({})),
            vec![
                "Field \"createOneObject\" argument \"input\" of type \"CreateOneObjectInput!\" is required, but it was not provided."
            ]
        );
        assert_eq!(
            messages("mutation{ updateOneObject{ id } }", json!({})),
            vec![
                "Field \"updateOneObject\" argument \"input\" of type \"UpdateOneObjectInput!\" is required, but it was not provided."
            ]
        );
        assert_eq!(
            messages("mutation{ createWebhook(input:{}){ id } }", json!({})),
            vec![
                "Field \"CreateWebhookInput.targetUrl\" of required type \"String!\" was not provided.",
                "Field \"CreateWebhookInput.operations\" of required type \"[String!]!\" was not provided.",
                "Field \"CreateWebhookInput.roleId\" of required type \"UUID!\" was not provided."
            ]
        );
        assert_eq!(
            messages("mutation{ createView(input:{}){ id } }", json!({})),
            vec![
                "Field \"CreateViewInput.name\" of required type \"String!\" was not provided.",
                "Field \"CreateViewInput.objectMetadataId\" of required type \"UUID!\" was not provided.",
                "Field \"CreateViewInput.icon\" of required type \"String!\" was not provided."
            ]
        );
        let (codes, coerce) = codes_and_coercion("mutation{ signIn{ accessToken } }", json!({}));
        assert_eq!(
            codes,
            vec![GRAPHQL_VALIDATION_FAILED, GRAPHQL_VALIDATION_FAILED]
        );
        assert!(!coerce);
        assert_eq!(
            messages("mutation{ signIn{ accessToken } }", json!({})),
            vec![
                "Field \"signIn\" argument \"email\" of type \"String!\" is required, but it was not provided.",
                "Field \"signIn\" argument \"password\" of type \"String!\" is required, but it was not provided."
            ]
        );
    }

    #[test]
    fn argument_carrying_roots_reject_arguments_the_reference_does_not_declare() {
        assert_eq!(
            messages("query{ currentUser(bogusArg:1){ id } }", json!({})),
            vec!["Unknown argument \"bogusArg\" on field \"Query.currentUser\"."]
        );
        assert_eq!(
            messages(
                "query{ minimalMetadata(bogusArg:1){ collectionHashes{ collectionName } } }",
                json!({})
            ),
            vec!["Unknown argument \"bogusArg\" on field \"Query.minimalMetadata\"."]
        );
        assert_eq!(
            messages(
                "query{ objects(bogusArg:1){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Unknown argument \"bogusArg\" on field \"Query.objects\"."]
        );
        assert_eq!(
            messages(
                "query{ object(universalIdentifier:\"x\"){ id } }",
                json!({})
            ),
            vec![
                "Unknown argument \"universalIdentifier\" on field \"Query.object\".",
                "Field \"object\" argument \"id\" of type \"UUID!\" is required, but it was not provided."
            ]
        );
    }

    #[test]
    fn a_root_without_a_selection_is_rejected_with_the_full_type_text() {
        assert_eq!(
            messages("query{ getViews }", json!({})),
            vec![
                "Field \"getViews\" of type \"[View!]!\" must have a selection of subfields. Did you mean \"getViews { ... }\"?"
            ]
        );
        assert_eq!(
            messages("query{ minimalMetadata }", json!({})),
            vec![
                "Field \"minimalMetadata\" of type \"MinimalMetadata!\" must have a selection of subfields. Did you mean \"minimalMetadata { ... }\"?"
            ]
        );
        for (root, type_text, extras) in [
            ("findManyApplications", "[Application!]!", &[][..]),
            ("findManyLogicFunctions", "[LogicFunction!]!", &[][..]),
            ("frontComponents", "[FrontComponent!]!", &[][..]),
            ("getPageLayouts", "[PageLayout!]!", &[][..]),
            (
                "myConnectedAccounts",
                "[ConnectedAccountPublicDTO!]!",
                &[][..],
            ),
            ("navigationMenuItems", "[NavigationMenuItem!]!", &[][..]),
            ("currentUserSessions", "[UserSession!]!", &[][..]),
            (
                "checkUserExists",
                "CheckUserExist!",
                &[
                    "Field \"checkUserExists\" argument \"email\" of type \"String!\" is required, but it was not provided."
                ][..],
            ),
        ] {
            let mut expected = vec![format!(
                "Field \"{root}\" of type \"{type_text}\" must have a selection of subfields. Did you mean \"{root} {{ ... }}\"?"
            )];
            expected.extend(extras.iter().map(|text| text.to_string()));
            assert_eq!(
                messages(&format!("query{{ {root} }}"), json!({})),
                expected,
                "{root}"
            );
        }
    }

    #[test]
    fn boolean_roots_reject_a_selection_before_their_arguments() {
        assert_eq!(
            messages("mutation{ removeQueryFromEventStream{ success } }", json!({})),
            vec![
                "Field \"removeQueryFromEventStream\" must not have a selection since type \"Boolean!\" has no subfields.",
                "Field \"removeQueryFromEventStream\" argument \"input\" of type \"RemoveQueryFromEventStreamInput!\" is required, but it was not provided."
            ]
        );
        assert_eq!(
            messages(
                "mutation{ addQueryToEventStream(input:{eventStreamId:\"s\", queryId:\"q\"}){ success } }",
                json!({})
            ),
            vec![
                "Field \"addQueryToEventStream\" must not have a selection since type \"Boolean!\" has no subfields.",
                "Field \"AddQuerySubscriptionInput.operationSignature\" of required type \"JSON!\" was not provided."
            ]
        );
        assert_eq!(
            messages("mutation{ addQueryToEventStream{ success } }", json!({})),
            vec![
                "Field \"addQueryToEventStream\" must not have a selection since type \"Boolean!\" has no subfields.",
                "Field \"addQueryToEventStream\" argument \"input\" of type \"AddQuerySubscriptionInput!\" is required, but it was not provided."
            ]
        );
    }

    #[test]
    fn the_permission_tree_rejects_fields_the_reference_does_not_expose() {
        assert_eq!(
            messages(
                "query{ findManyApplications{ defaultLogicFunctionRole{ objectPermissions{ bogusZzz } } } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"ObjectPermission\"."]
        );
        assert_eq!(
            messages(
                "query{ findManyApplications{ defaultLogicFunctionRole{ workspaceMembers{ name{ bogusZzz } } } } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"FullName\"."]
        );
        assert_eq!(
            messages(
                "query{ findManyApplications{ defaultLogicFunctionRole{ apiKeys{ bogusZzz } } } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"ApiKeyForRole\"."]
        );
        assert_eq!(
            messages(
                "query{ frontComponents{ applicationTokenPair{ applicationAccessToken{ bogusZzz } } } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"AuthToken\"."]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"00000000-0000-4000-8000-000000000001\"){ widgets{ bogusZzz } } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"PageLayoutWidget\"."]
        );
        assert!(
            messages(
                "query{ findManyApplications{ defaultLogicFunctionRole{ objectPermissions{ canReadObjectRecords restrictedFields rowLevelPermissionPredicates{ operand } } workspaceMembers{ name{ firstName } roles{ id } } } } }",
                json!({})
            )
            .is_empty(),
            "{:?}",
            messages(
                "query{ findManyApplications{ defaultLogicFunctionRole{ objectPermissions{ canReadObjectRecords restrictedFields rowLevelPermissionPredicates{ operand } } workspaceMembers{ name{ firstName } roles{ id } } } } }",
                json!({})
            )
        );
    }

    #[test]
    fn the_newly_tabled_roots_reject_fields_the_reference_does_not_expose() {
        assert_eq!(
            messages("query{ findManyApplications{ bogusZzz } }", json!({})),
            vec!["Cannot query field \"bogusZzz\" on type \"Application\"."]
        );
        assert_eq!(
            messages("query{ frontComponents{ bogusZzz } }", json!({})),
            vec!["Cannot query field \"bogusZzz\" on type \"FrontComponent\"."]
        );
        assert_eq!(
            messages("query{ getPageLayouts{ bogusZzz } }", json!({})),
            vec!["Cannot query field \"bogusZzz\" on type \"PageLayout\"."]
        );
        assert_eq!(
            messages(
                "query{ getPageLayouts(pageLayoutType:NOT_A_TYPE){ id } }",
                json!({})
            ),
            vec!["Value \"NOT_A_TYPE\" does not exist in \"PageLayoutType\" enum."]
        );
        let coercion =
            "query P($pageLayoutType: PageLayoutType){ getPageLayouts(pageLayoutType:$pageLayoutType){ id } }";
        let (codes, coerce) = codes_and_coercion(coercion, json!({"pageLayoutType": 12345}));
        assert_eq!(codes, vec![BAD_USER_INPUT]);
        assert!(coerce);
        assert_eq!(
            messages(coercion, json!({"pageLayoutType": 12345})),
            vec!["Enum \"PageLayoutType\" cannot represent non-string value: 12345."]
        );
        assert!(
            messages("query{ navigationMenuItems{ id } }", json!({})).is_empty(),
            "{:?}",
            messages("query{ navigationMenuItems{ id } }", json!({}))
        );
    }

    #[test]
    fn enum_positions_separate_undefined_names_from_non_name_values() {
        assert_eq!(
            messages("query{ getViews(viewTypes:1){ id } }", json!({})),
            vec!["Enum \"ViewType\" cannot represent non-enum value: 1."]
        );
        assert_eq!(
            messages("query{ getViews(viewTypes:[true]){ id } }", json!({})),
            vec!["Enum \"ViewType\" cannot represent non-enum value: true."]
        );
        assert_eq!(
            messages("query{ getViews(viewTypes:TABLEE){ id } }", json!({})),
            vec![
                "Value \"TABLEE\" does not exist in \"ViewType\" enum. Did you mean the enum value \"TABLE\"?"
            ]
        );

        let variable = "query V($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }";
        let (codes, coerce) = codes_and_coercion(variable, json!({"viewTypes": [1]}));
        assert_eq!(codes, vec![BAD_USER_INPUT]);
        assert!(coerce);
        assert_eq!(
            messages(variable, json!({"viewTypes": [1]})),
            vec!["Enum \"ViewType\" cannot represent non-string value: 1."]
        );
        assert_eq!(
            messages(variable, json!({"viewTypes": ["TABLEE"]})),
            vec![
                "Value \"TABLEE\" does not exist in \"ViewType\" enum. Did you mean the enum value \"TABLE\"?"
            ]
        );
    }

    #[test]
    fn quoted_enum_literals_reject_with_the_reference_non_enum_value_wording() {
        let scalar = "query{ getPageLayouts(pageLayoutType:\"SHARED\"){ id } }";
        let (codes, coerce) = codes_and_coercion(scalar, json!({}));
        assert_eq!(codes, vec![GRAPHQL_VALIDATION_FAILED]);
        assert!(!coerce);
        assert_eq!(
            messages(scalar, json!({})),
            vec!["Enum \"PageLayoutType\" cannot represent non-enum value: \"SHARED\"."]
        );

        let list = "query{ getViews(viewTypes:[\"BOGUS\"]){ id } }";
        assert_eq!(
            messages(list, json!({})),
            vec!["Enum \"ViewType\" cannot represent non-enum value: \"BOGUS\"."]
        );

        let valid_quoted = "query{ getViews(viewTypes:[\"TABLE\"]){ id } }";
        assert_eq!(
            messages(valid_quoted, json!({})),
            vec!["Enum \"ViewType\" cannot represent non-enum value: \"TABLE\"."]
        );

        let nested = "mutation{ createOneField(input:{field:{nameSingular:\"probe\", type:\"TEXT\", objectMetadataId:\"00000000-0000-4000-8000-000000000001\"}}){ id } }";
        let msgs = messages(nested, json!({}));
        assert!(msgs.contains(
            &"Enum \"FieldMetadataType\" cannot represent non-enum value: \"TEXT\".".to_string()
        ));
        assert!(msgs
            .iter()
            .all(|message| !message.contains("does not exist in \"FieldMetadataType\"")));
    }

    #[test]
    fn nulls_in_non_null_list_positions_keep_both_wordings() {
        let (codes, coerce) =
            codes_and_coercion("query{ getViews(viewTypes:[null]){ id } }", json!({}));
        assert_eq!(codes, vec![GRAPHQL_VALIDATION_FAILED]);
        assert!(!coerce);
        assert_eq!(
            messages("query{ getViews(viewTypes:[null]){ id } }", json!({})),
            vec!["Expected value of type \"ViewType!\", found null."]
        );
        assert!(messages("query{ getViews(viewTypes:null){ id } }", json!({})).is_empty());

        let variable = "query V($viewTypes: [ViewType!]){ getViews(viewTypes:$viewTypes){ id } }";
        let (codes, coerce) =
            codes_and_coercion(variable, json!({"viewTypes": ["TABLE", Value::Null]}));
        assert_eq!(codes, vec![BAD_USER_INPUT]);
        assert!(coerce);
        assert_eq!(
            messages(variable, json!({"viewTypes": ["TABLE", Value::Null]})),
            vec!["Expected non-nullable type \"ViewType!\" not to be null."]
        );
    }

    #[test]
    fn object_children_validate_through_their_reference_connection_types() {
        let id = "00000000-0000-4000-8000-000000000001";
        let cases = [
            ("fields", "ObjectFieldsConnection"),
            ("fieldsList", "Field"),
            ("indexMetadatas", "ObjectIndexMetadatasConnection"),
            ("indexMetadataList", "Index"),
            ("searchFieldMetadataList", "SearchField"),
        ];
        for (child, type_name) in cases {
            assert_eq!(
                messages(
                    &format!("query{{ object(id:\"{id}\"){{ {child}{{ bogusZzz }} }} }}"),
                    json!({})
                ),
                vec![format!(
                    "Cannot query field \"bogusZzz\" on type \"{type_name}\"."
                )]
            );
        }

        assert_eq!(
            messages(
                &format!("query{{ object(id:\"{id}\"){{ fields{{ edges{{ bogusZzz }} }} }} }}"),
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"FieldEdge\"."]
        );
        assert_eq!(
            messages(
                &format!(
                    "query{{ object(id:\"{id}\"){{ indexMetadatas{{ edges{{ bogusZzz }} }} }} }}"
                ),
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"IndexEdge\"."]
        );
        assert_eq!(
            messages(
                &format!(
                    "query{{ object(id:\"{id}\"){{ fields{{ edges{{ node{{ bogusZzz }} }} }} }} }}"
                ),
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"Field\"."]
        );
        assert_eq!(
            messages(
                &format!("query{{ object(id:\"{id}\"){{ fields{{ totalCount }} }} }}"),
                json!({})
            ),
            vec!["Cannot query field \"totalCount\" on type \"ObjectFieldsConnection\"."]
        );
        assert!(
            messages(
                &format!(
                    "query{{ object(id:\"{id}\"){{ fields{{ edges{{ node{{ id name }} }} pageInfo{{ hasNextPage }} }} }} }}"
                ),
                json!({})
            )
            .is_empty()
        );
    }

    #[test]
    fn mutation_payload_selections_are_validated_against_the_result_type() {
        assert_eq!(
            messages(
                "mutation{ createOneObject(input:{object:{nameSingular:\"p\",namePlural:\"Ps\",labelSingular:\"P\",labelPlural:\"Ps\",icon:\"x\"}}){ object{ id } } }",
                json!({}),
            ),
            vec!["Cannot query field \"object\" on type \"Object\"."]
        );
        assert_eq!(
            messages(
                "mutation{ updateOneObject(input:{id:\"00000000-0000-4000-8000-000000000001\",update:{labelSingular:\"P\"}}){ object{ id } } }",
                json!({}),
            ),
            vec!["Cannot query field \"object\" on type \"Object\"."]
        );
        assert_eq!(
            messages(
                "mutation{ updateOneObject(input:{id:\"00000000-0000-4000-8000-000000000001\",update:{labelSingular:\"P\"}}){ bogusZzz } }",
                json!({}),
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"Object\"."]
        );
        assert_eq!(
            messages(
                "mutation{ deleteOneObject(input:{id:\"00000000-0000-4000-8000-000000000001\"}){ bogusZzz } }",
                json!({}),
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"Object\"."]
        );
        assert_eq!(
            messages(
                "mutation{ createManyViewFields(inputs:[]){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"ViewField\"."]
        );
        assert_eq!(
            messages(
                "mutation{ updateOneField(input:{id:\"00000000-0000-4000-8000-000000000001\"}){ bogusZzz } }",
                json!({}),
            ),
            vec![
                "Field \"UpdateOneFieldMetadataInput.update\" of required type \"UpdateFieldInput!\" was not provided.",
                "Cannot query field \"bogusZzz\" on type \"Field\"."
            ]
        );
        assert_eq!(
            messages("mutation{ createView(input:{}){ viewGroups{ bogusZzz } } }", json!({})),
            vec![
                "Field \"CreateViewInput.name\" of required type \"String!\" was not provided.",
                "Field \"CreateViewInput.objectMetadataId\" of required type \"UUID!\" was not provided.",
                "Field \"CreateViewInput.icon\" of required type \"String!\" was not provided.",
                "Cannot query field \"bogusZzz\" on type \"ViewGroup\"."
            ]
        );
        assert_eq!(
            messages(
                "mutation{ createOneIndex(input:{objectMetadataId:\"00000000-0000-4000-8000-000000000001\",name:\"i\"}){ bogusZzz } }",
                json!({}),
            ),
            vec![
                "Field \"CreateOneIndexInput.index\" of required type \"CreateIndexInput!\" was not provided.",
                "Field \"objectMetadataId\" is not defined by type \"CreateOneIndexInput\".",
                "Field \"name\" is not defined by type \"CreateOneIndexInput\".",
                "Cannot query field \"bogusZzz\" on type \"Index\"."
            ]
        );
        assert!(
            messages(
                "mutation{ createView(input:{name:\"p\",objectMetadataId:\"00000000-0000-4000-8000-000000000001\",icon:\"List\",type:TABLE}){ id viewGroups{ id } } }",
                json!({}),
            )
            .is_empty()
        );
    }

    #[test]
    fn metadata_id_roots_validate_selections_before_dispatch() {
        assert_eq!(
            messages(
                "query{ object(id:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"Object\"."]
        );
        assert_eq!(
            messages(
                "query{ field(id:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"Field\"."]
        );
        assert_eq!(
            messages(
                "query{ getPageLayout(id:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"PageLayout\"."]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutWidget(id:\"00000000-0000-4000-8000-000000000001\"){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"PageLayoutWidget\"."]
        );
    }

    #[test]
    fn view_input_fields_the_port_handlers_read_stay_valid() {
        let document = "mutation{ createView(input:{name:\"p\",objectMetadataId:\"00000000-0000-4000-8000-000000000001\",icon:\"List\",type:TABLE,isPrivate:true,isSystemSideEffect:false,universalIdentifier:\"00000000-0000-4000-8000-000000000009\"}){ id } }";
        assert!(
            messages(document, json!({})).is_empty(),
            "{:?}",
            messages(document, json!({}))
        );
        let variable = messages(
            "mutation C($input: CreateViewInput!){ createView(input:$input){ id } }",
            json!({"input":{
                "name":"p",
                "objectMetadataId":"00000000-0000-4000-8000-000000000001",
                "icon":"List",
                "type":"TABLE",
                "isPrivate":true
            }}),
        );
        assert!(variable.is_empty(), "{variable:?}");
        let update = messages(
            "mutation U($id: String!, $input: UpdateViewInput!){ updateView(id:$id,input:$input){ id } }",
            json!({"id":"00000000-0000-4000-8000-000000000001","input":{"isPrivate":false}}),
        );
        assert!(update.is_empty(), "{update:?}");
        assert_eq!(
            messages(
                "mutation{ createView(input:{name:\"p\",objectMetadataId:\"00000000-0000-4000-8000-000000000001\",icon:\"List\",bogusZzz:true}){ id } }",
                json!({})
            ),
            vec!["Field \"bogusZzz\" is not defined by type \"CreateViewInput\"."]
        );
    }

    #[test]
    fn page_layout_create_and_destroy_roots_match_the_reference_contract() {
        assert_eq!(
            messages("mutation{ createPageLayout{ id } }", json!({})),
            vec![
                "Field \"createPageLayout\" argument \"input\" of type \"CreatePageLayoutInput!\" is required, but it was not provided."
            ]
        );
        assert_eq!(
            messages(
                "mutation{ createPageLayout(input:{}){ id name type isFirstTabPinned } }",
                json!({})
            ),
            vec!["Field \"CreatePageLayoutInput.name\" of required type \"String!\" was not provided."]
        );
        assert_eq!(
            messages(
                "mutation{ createPageLayout(input:{name:\"x\",type:NOT_A_TYPE}){ id } }",
                json!({})
            ),
            vec!["Value \"NOT_A_TYPE\" does not exist in \"PageLayoutType\" enum."]
        );
        assert_eq!(
            messages(
                "mutation{ createPageLayout(input:{name:\"x\",bogusZzz:1}){ id } }",
                json!({})
            ),
            vec!["Field \"bogusZzz\" is not defined by type \"CreatePageLayoutInput\"."]
        );
        assert_eq!(
            messages(
                "mutation{ createPageLayout(input:{name:\"x\"}){ bogusZzz } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"PageLayout\"."]
        );
        assert_eq!(
            messages("mutation{ createPageLayoutTab(input:{}){ id } }", json!({})),
            vec![
                "Field \"CreatePageLayoutTabInput.title\" of required type \"String!\" was not provided.",
                "Field \"CreatePageLayoutTabInput.pageLayoutId\" of required type \"UUID!\" was not provided."
            ]
        );
        assert_eq!(
            messages(
                "mutation{ createPageLayoutWidget(input:{}){ id } }",
                json!({})
            ),
            vec![
                "Field \"CreatePageLayoutWidgetInput.pageLayoutTabId\" of required type \"UUID!\" was not provided.",
                "Field \"CreatePageLayoutWidgetInput.title\" of required type \"String!\" was not provided.",
                "Field \"CreatePageLayoutWidgetInput.type\" of required type \"WidgetType!\" was not provided.",
                "Field \"CreatePageLayoutWidgetInput.configuration\" of required type \"JSON!\" was not provided."
            ]
        );
        assert_eq!(
            messages(
                "mutation{ createPageLayoutWidget(input:{pageLayoutTabId:\"00000000-0000-4000-8000-000000000001\",title:\"t\",type:NOT_A_TYPE,configuration:{}}){ id } }",
                json!({})
            ),
            vec!["Value \"NOT_A_TYPE\" does not exist in \"WidgetType\" enum."]
        );
        assert_eq!(
            messages(
                "mutation{ createPageLayoutTab(input:{title:\"t\",pageLayoutId:\"00000000-0000-4000-8000-000000000001\",layoutMode:NOT_A_MODE}){ id } }",
                json!({})
            ),
            vec!["Value \"NOT_A_MODE\" does not exist in \"PageLayoutTabLayoutMode\" enum."]
        );
        assert_eq!(
            messages("mutation{ updatePageLayoutWithTabsAndWidgets{ id } }", json!({})),
            vec![
                "Field \"updatePageLayoutWithTabsAndWidgets\" argument \"id\" of type \"String!\" is required, but it was not provided.",
                "Field \"updatePageLayoutWithTabsAndWidgets\" argument \"input\" of type \"UpdatePageLayoutWithTabsInput!\" is required, but it was not provided."
            ]
        );
        assert_eq!(
            messages(
                "mutation{ updatePageLayout(id:\"00000000-0000-4000-8000-000000000001\",input:{bogusZzz:1}){ id } }",
                json!({})
            ),
            vec!["Field \"bogusZzz\" is not defined by type \"UpdatePageLayoutInput\"."]
        );
        assert_eq!(
            messages(
                "mutation{ updatePageLayoutWithTabsAndWidgets(id:\"00000000-0000-4000-8000-000000000001\",input:{name:\"n\"}){ id } }",
                json!({})
            ),
            vec![
                "Field \"UpdatePageLayoutWithTabsInput.type\" of required type \"PageLayoutType!\" was not provided.",
                "Field \"UpdatePageLayoutWithTabsInput.tabs\" of required type \"[UpdatePageLayoutTabWithWidgetsInput!]!\" was not provided."
            ]
        );
        assert_eq!(
            messages(
                "mutation{ updatePageLayoutWithTabsAndWidgets(id:\"00000000-0000-4000-8000-000000000001\",input:{name:\"n\",type:DASHBOARD,tabs:[{id:\"00000000-0000-4000-8000-000000000002\",title:\"t\",position:0,widgets:[{}]}]}){ id } }",
                json!({})
            ),
            vec![
                "Field \"UpdatePageLayoutWidgetWithIdInput.id\" of required type \"UUID!\" was not provided.",
                "Field \"UpdatePageLayoutWidgetWithIdInput.pageLayoutTabId\" of required type \"UUID!\" was not provided.",
                "Field \"UpdatePageLayoutWidgetWithIdInput.title\" of required type \"String!\" was not provided.",
                "Field \"UpdatePageLayoutWidgetWithIdInput.type\" of required type \"WidgetType!\" was not provided."
            ]
        );
        for root in [
            "destroyPageLayout",
            "destroyPageLayoutTab",
            "destroyPageLayoutWidget",
        ] {
            assert_eq!(
                messages(&format!("mutation{{ {root} }}"), json!({})),
                vec![format!("Field \"{root}\" argument \"id\" of type \"String!\" is required, but it was not provided.")],
                "{root}"
            );
            assert_eq!(
                messages(
                    &format!("mutation{{ {root}(id:\"00000000-0000-4000-8000-000000000000\"){{ id }} }}"),
                    json!({})
                ),
                vec![format!("Field \"{root}\" must not have a selection since type \"Boolean!\" has no subfields.")],
                "{root}"
            );
        }
        for document in [
            "mutation{ createPageLayout(input:{name:\"x\",type:DASHBOARD,objectMetadataId:\"00000000-0000-4000-8000-000000000001\"}){ id name tabs{ id widgets{ id type } } } }",
            "mutation{ createPageLayoutTab(input:{title:\"t\",position:0,pageLayoutId:\"00000000-0000-4000-8000-000000000001\",layoutMode:VERTICAL_LIST}){ id title } }",
            "mutation{ createPageLayoutWidget(input:{pageLayoutTabId:\"00000000-0000-4000-8000-000000000001\",title:\"t\",type:GRAPH,objectMetadataId:\"00000000-0000-4000-8000-000000000002\",position:{row:0,column:0,rowSpan:4,columnSpan:6},configuration:{configurationType:\"AGGREGATE_CHART\"}}){ id title } }",
            "mutation{ destroyPageLayout(id:\"00000000-0000-4000-8000-000000000001\") }",
            "mutation{ destroyPageLayoutTab(id:\"00000000-0000-4000-8000-000000000001\") }",
            "mutation{ destroyPageLayoutWidget(id:\"00000000-0000-4000-8000-000000000001\") }",
            "mutation{ updatePageLayout(id:\"00000000-0000-4000-8000-000000000001\",input:{name:\"n\",type:DASHBOARD,objectMetadataId:\"00000000-0000-4000-8000-000000000002\"}){ id } }",
            "mutation{ updatePageLayoutTab(id:\"00000000-0000-4000-8000-000000000001\",input:{title:\"t\",position:1,icon:\"List\",layoutMode:GRID}){ id } }",
            "mutation{ updatePageLayoutWidget(id:\"00000000-0000-4000-8000-000000000001\",input:{pageLayoutTabId:\"00000000-0000-4000-8000-000000000002\",title:\"t\",type:GRAPH,position:{row:0},configuration:{configurationType:\"AGGREGATE_CHART\"},conditionalDisplay:{},conditionalAvailabilityExpression:\"x\",isActive:true}){ id } }",
            "mutation{ updatePageLayoutWithTabsAndWidgets(id:\"00000000-0000-4000-8000-000000000001\",input:{name:\"n\",type:DASHBOARD,objectMetadataId:\"00000000-0000-4000-8000-000000000002\",isFirstTabPinned:true,tabs:[{id:\"00000000-0000-4000-8000-000000000003\",title:\"t\",position:0,icon:\"List\",layoutMode:GRID,widgets:[{id:\"00000000-0000-4000-8000-000000000004\",pageLayoutTabId:\"00000000-0000-4000-8000-000000000003\",title:\"w\",type:GRAPH,position:{row:0},configuration:{configurationType:\"AGGREGATE_CHART\"},conditionalDisplay:{},conditionalAvailabilityExpression:\"x\"}]}]}){ id } }",
        ] {
            assert!(
                messages(document, json!({})).is_empty(),
                "{document}: {:?}",
                messages(document, json!({}))
            );
        }
        let variable = messages(
            "mutation W($input: CreatePageLayoutWidgetInput!){ createPageLayoutWidget(input:$input){ id } }",
            json!({"input":{
                "pageLayoutTabId":"00000000-0000-4000-8000-000000000001",
                "title":"t",
                "type":"GRAPH",
                "position":{"kind":"GRID","row":0,"column":0,"rowSpan":4,"columnSpan":6},
                "configuration":{"configurationType":"AGGREGATE_CHART"}
            }}),
        );
        assert!(variable.is_empty(), "{variable:?}");
    }

    fn selected_operation(query: &str) -> (FieldSelection, OperationKind) {
        let body = GraphqlRequestBody {
            query: Some(query.to_string()),
            operation_name: None,
            variables: Some(json!({})),
            extensions: None,
        };
        let request = parse_request(body).expect("parse");
        let selected = select_operation(&request).expect("select");

        (selected.field, selected.kind)
    }

    fn credential_less_introspection(query: &str) -> Vec<String> {
        let (field, kind) = selected_operation(query);
        let mut errors = introspection_errors(&field, kind);
        hide_suggestions(&mut errors);

        errors.iter().map(|error| error.message.clone()).collect()
    }

    fn signed_introspection(query: &str) -> Vec<String> {
        let (field, kind) = selected_operation(query);

        introspection_errors(&field, kind)
            .iter()
            .map(|error| error.message.clone())
            .collect()
    }

    fn introspection_codes(query: &str) -> Vec<&'static str> {
        let (field, kind) = selected_operation(query);

        introspection_errors(&field, kind)
            .iter()
            .map(|error| error.code)
            .collect()
    }

    fn disabled(field: &str) -> String {
        format!("GraphQL introspection has been disabled, but the requested query contained the field \"{field}\".")
    }

    fn msg(text: &str) -> String {
        text.to_string()
    }

    #[test]
    fn schema_introspection_answers_with_the_reference_disabled_message_per_meta_field() {
        assert_eq!(
            credential_less_introspection("{ __schema { queryType { name } } }"),
            vec![disabled("__schema"), disabled("queryType")]
        );
        assert_eq!(
            introspection_codes("{ __schema { queryType { name } } }"),
            vec![GRAPHQL_VALIDATION_FAILED, GRAPHQL_VALIDATION_FAILED]
        );
    }

    #[test]
    fn type_introspection_answers_with_the_reference_disabled_message() {
        assert_eq!(
            credential_less_introspection("{ __type(name:\"Query\") { name } }"),
            vec![disabled("__type")]
        );
        assert_eq!(
            introspection_codes("{ __type(name:\"Query\") { name } }"),
            vec![GRAPHQL_VALIDATION_FAILED]
        );
    }

    #[test]
    fn the_reference_allows_root_typename_on_queries_and_mutations() {
        for (query, kind, root_type) in [
            ("query { __typename }", OperationKind::Query, "Query"),
            (
                "mutation { __typename }",
                OperationKind::Mutation,
                "Mutation",
            ),
        ] {
            let (field, selected_kind) = selected_operation(query);
            assert_eq!(selected_kind, kind);
            assert!(is_root_typename(&field, kind), "{query}");
            assert_eq!(root_type_name(kind), root_type);
            assert!(introspection_errors(&field, kind).is_empty(), "{query}");
        }

        let (field, kind) = selected_operation("query { typename: __typename }");
        assert!(is_root_typename(&field, kind));
        assert_eq!(field.response_key(), "typename");
    }

    #[test]
    fn a_nested_typename_still_passes_the_selection_gate() {
        assert!(messages(
            "{ objects(paging:{first:1}) { edges { node { __typename } } } }",
            json!({})
        )
        .is_empty());
    }

    #[test]
    fn an_unknown_subfield_of_a_meta_type_names_the_meta_type() {
        assert_eq!(
            credential_less_introspection("{ __schema { bogusZzz } }"),
            vec![
                disabled("__schema"),
                msg("Cannot query field \"bogusZzz\" on type \"__Schema\"."),
            ]
        );
        assert_eq!(
            credential_less_introspection("{ __type(name:\"Query\") { bogusZzz } }"),
            vec![
                disabled("__type"),
                msg("Cannot query field \"bogusZzz\" on type \"__Type\"."),
            ]
        );
    }

    #[test]
    fn a_bare_meta_root_reports_the_leaf_rule_before_the_disabled_message() {
        assert_eq!(
            credential_less_introspection("{ __schema }"),
            vec![
                msg("Field \"__schema\" of type \"__Schema!\" must have a selection of subfields."),
                disabled("__schema"),
            ]
        );
        assert_eq!(
            signed_introspection("{ __schema }")[0],
            "Field \"__schema\" of type \"__Schema!\" must have a selection of subfields. Did you mean \"__schema { ... }\"?"
        );
    }

    #[test]
    fn a_bare_type_root_reports_the_missing_name_argument_last() {
        assert_eq!(
            credential_less_introspection("{ __type }"),
            vec![
                msg("Field \"__type\" of type \"__Type\" must have a selection of subfields."),
                disabled("__type"),
                msg(
                    "Field \"__type\" argument \"name\" of type \"String!\" is required, but it was not provided.",
                ),
            ]
        );
        assert_eq!(
            credential_less_introspection("{ __type { name } }"),
            vec![
                disabled("__type"),
                msg(
                    "Field \"__type\" argument \"name\" of type \"String!\" is required, but it was not provided.",
                ),
            ]
        );
    }

    #[test]
    fn a_selection_under_an_introspection_enum_is_a_leaf_error() {
        assert_eq!(
            credential_less_introspection("{ __schema { types { kind { name } } } }"),
            vec![
                disabled("__schema"),
                disabled("types"),
                msg("Field \"kind\" must not have a selection since type \"__TypeKind!\" has no subfields."),
                disabled("kind"),
            ]
        );
    }

    #[test]
    fn every_meta_field_returning_a_meta_type_is_reported() {
        assert_eq!(
            credential_less_introspection("{ __schema { directives { locations } } }"),
            vec![
                disabled("__schema"),
                disabled("directives"),
                disabled("locations"),
            ]
        );
        assert_eq!(
            credential_less_introspection("{ __schema { description } }"),
            vec![disabled("__schema")]
        );
        assert_eq!(
            credential_less_introspection("{ __type(name:\"Query\") { specifiedByURL } }"),
            vec![disabled("__type")]
        );
    }

    #[test]
    fn an_introspection_root_on_a_subscription_is_an_anonymous_subscription_error() {
        assert_eq!(
            credential_less_introspection("subscription { __schema { queryType { name } } }"),
            vec![
                msg(ANONYMOUS_SUBSCRIPTION_INTROSPECTION),
                msg("Cannot query field \"__schema\" on type \"Subscription\"."),
            ]
        );
        assert_eq!(
            credential_less_introspection("subscription { __typename }"),
            vec![msg(ANONYMOUS_SUBSCRIPTION_INTROSPECTION)]
        );
        let (field, kind) = selected_operation("subscription { __typename }");
        assert!(!is_root_typename(&field, kind));
    }

    #[test]
    fn a_meta_root_on_a_mutation_stays_the_unknown_root_gates_job() {
        let (field, kind) = selected_operation("mutation { __schema { queryType { name } } }");
        assert!(introspection_errors(&field, kind).is_empty());
        let (typed, _) = selected_operation("{ __Type(name:\"Query\") { name } }");
        assert!(introspection_errors(&typed, OperationKind::Query).is_empty());
        let (kind_field, _) = selected_operation("{ __TypeKind }");
        assert!(introspection_errors(&kind_field, OperationKind::Query).is_empty());
    }

    #[test]
    fn chart_data_input_matches_the_reference_shape() {
        let valid = messages(
            "query C($input: PieChartDataInput!){ pieChartData(input:$input){ data{ key value } hasTooManyGroups formattedToRawLookup } }",
            json!({"input":{
                "objectMetadataId":"00000000-0000-4000-8000-000000000001",
                "configuration":{"configurationType":"PIE_CHART"}
            }}),
        );
        assert!(valid.is_empty(), "{valid:?}");
    }

    #[test]
    fn chart_data_missing_configuration_is_the_reference_message() {
        let document = "query C($input: PieChartDataInput!){ pieChartData(input:$input){ data{ key value } } }";
        let variables =
            json!({"input": {"objectMetadataId": "00000000-0000-4000-8000-000000000001"}});
        let (codes, coerce) = codes_and_coercion(document, variables.clone());
        assert_eq!(codes, vec![BAD_USER_INPUT]);
        assert!(coerce);
        assert_eq!(
            messages(document, variables),
            vec!["Field \"configuration\" of required type \"JSON!\" was not provided."]
        );
    }

    #[test]
    fn chart_data_missing_input_argument_is_required() {
        assert_eq!(
            messages("query{ barChartData{ data } }", json!({})),
            vec![
                "Field \"barChartData\" argument \"input\" of type \"BarChartDataInput!\" is required, but it was not provided."
            ]
        );
    }

    #[test]
    fn chart_data_requires_a_selection_and_rejects_unknown_output_fields() {
        let missing = messages(
            "query C($input: BarChartDataInput!){ barChartData(input:$input) }",
            json!({"input":{
                "objectMetadataId":"00000000-0000-4000-8000-000000000001",
                "configuration":{}
            }}),
        );
        assert!(
            missing[0].starts_with(
                "Field \"barChartData\" of type \"BarChartData!\" must have a selection"
            ),
            "{missing:?}"
        );
        let unknown = hidden_messages(
            "query C($input: BarChartDataInput!){ barChartData(input:$input){ bogusZzz } }",
            json!({"input":{
                "objectMetadataId":"00000000-0000-4000-8000-000000000001",
                "configuration":{}
            }}),
        );
        assert!(unknown
            .iter()
            .any(|message| message
                .contains("Cannot query field \"bogusZzz\" on type \"BarChartData\"")));
    }

    #[test]
    fn the_user_type_is_tabled_with_the_reference_preference_block() {
        let (fields, relations) = registry("User").expect("User must be tabled in TYPE_REGISTRY");
        for field in [
            "availableWorkspaces",
            "canAccessFullAdminPanel",
            "canImpersonate",
            "createdAt",
            "currentUserWorkspace",
            "currentWorkspace",
            "deletedAt",
            "deletedWorkspaceMembers",
            "disabled",
            "email",
            "firstName",
            "hasPassword",
            "id",
            "isEmailVerified",
            "isWorkspaceCreator",
            "lastName",
            "locale",
            "onboardingStatus",
            "previousOnboardingStatus",
            "supportUserHash",
            "updatedAt",
            "userVars",
            "userWorkspaces",
            "workspaceMember",
            "workspaceMembers",
            "workspaces",
        ] {
            assert!(fields.contains(&field), "User must expose {field}");
        }
        assert!(
            relations.contains(&("workspaceMember", "WorkspaceMember")),
            "the preference block must descend to WorkspaceMember"
        );
    }

    #[test]
    fn the_user_type_rejects_the_names_the_reference_does_not_expose() {
        let (fields, _) = registry("User").expect("User must be tabled in TYPE_REGISTRY");
        for field in [
            "avatarUrl",
            "calendarStartDay",
            "colorScheme",
            "dateFormat",
            "name",
            "numberFormat",
            "openRecordIn",
            "timeFormat",
            "timeZone",
            "uiScale",
            "userEmail",
            "userId",
            "userWorkspaceId",
        ] {
            assert!(!fields.contains(&field), "User must not expose {field}");
        }
        assert_eq!(
            messages("query{ currentUser { timeZone } }", json!({})),
            vec!["Cannot query field \"timeZone\" on type \"User\"."]
        );
        assert_eq!(
            messages("query{ currentUser { uiScale } }", json!({})),
            vec!["Cannot query field \"uiScale\" on type \"User\". Did you mean \"locale\"?"]
        );
    }

    #[test]
    fn user_selections_the_reference_accepts_stay_clean() {
        for doc in [
            "query{ currentUser { workspaceMember { id name { firstName lastName } } } }",
            "query{ currentUser { workspaceMember { colorScheme uiScale openRecordIn calendarStartDay \
             timeZone dateFormat timeFormat numberFormat } } }",
            "query{ currentUser { workspaceMember { avatarUrl userEmail userId userWorkspaceId \
             locale roles { id label } } } }",
            "query{ currentUser { currentUserWorkspace { id permissionFlags } } }",
            "query{ currentUser { userWorkspaces { id userId } } }",
            "query{ currentUser { deletedWorkspaceMembers { id name { firstName } } } }",
            "query{ currentUser { availableWorkspaces { availableWorkspacesForSignIn { id } } } }",
            "query{ currentUser { onboardingStatus } }",
            "query{ currentUser { id email firstName lastName isEmailVerified locale userVars \
             previousOnboardingStatus isWorkspaceCreator supportUserHash \
             workspaceMember { id name { firstName lastName } userEmail colorScheme uiScale \
             openRecordIn avatarUrl locale calendarStartDay timeZone dateFormat timeFormat \
             numberFormat roles { id label } userId userWorkspaceId } \
             currentUserWorkspace { id permissionFlags } } }",
        ] {
            assert!(
                messages(doc, json!({})).is_empty(),
                "{doc} => {:?}",
                messages(doc, json!({}))
            );
        }
    }

    #[test]
    fn a_scalar_field_with_a_selection_reports_the_reference_wording() {
        assert_eq!(
            messages("query{ currentUser { email { x } } }", json!({})),
            vec![
                "Field \"email\" must not have a selection since type \"String!\" has no subfields."
            ]
        );
        assert_eq!(
            messages("query{ currentUser { email } }", json!({})),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_object_field_without_a_selection_reports_the_reference_wording() {
        assert_eq!(
            messages("query{ currentUser { workspaceMember } }", json!({})),
            vec![
                "Field \"workspaceMember\" of type \"WorkspaceMember\" must have a selection of \
                 subfields. Did you mean \"workspaceMember { ... }\"?"
            ]
        );
        assert_eq!(
            messages("query{ currentUser { currentUserWorkspace } }", json!({})),
            vec![
                "Field \"currentUserWorkspace\" of type \"UserWorkspace\" must have a selection of \
                 subfields. Did you mean \"currentUserWorkspace { ... }\"?"
            ]
        );
        assert_eq!(
            messages("query{ currentUser { userWorkspaces } }", json!({})),
            vec![
                "Field \"userWorkspaces\" of type \"[UserWorkspace!]!\" must have a selection of \
                 subfields. Did you mean \"userWorkspaces { ... }\"?"
            ]
        );
        assert_eq!(
            messages("query{ currentUser { availableWorkspaces } }", json!({})),
            vec![
                "Field \"availableWorkspaces\" of type \"AvailableWorkspaces!\" must have a \
                 selection of subfields. Did you mean \"availableWorkspaces { ... }\"?"
            ]
        );
        assert_eq!(
            messages("query{ currentUser { id } }", json!({})),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_bogus_field_under_the_tabled_user_reports_the_reference_wording() {
        assert_eq!(
            hidden_messages("query{ currentUser { bogusZzz } }", json!({})),
            vec!["Cannot query field \"bogusZzz\" on type \"User\"."]
        );
        assert_eq!(
            messages("query{ currentUser { emial } }", json!({})),
            vec!["Cannot query field \"emial\" on type \"User\". Did you mean \"email\"?"]
        );
        assert_eq!(
            hidden_messages(
                "query{ currentUser { workspaceMember { bogusZzz } } }",
                json!({})
            ),
            vec!["Cannot query field \"bogusZzz\" on type \"WorkspaceMember\"."]
        );
        assert_eq!(
            hidden_messages("query{ currentUser { workspaceMember { id } } }", json!({})),
            Vec::<String>::new()
        );
        assert_eq!(
            hidden_messages(
                "query{ currentUser{ id deviceSessions{ id __typename } } }",
                json!({})
            ),
            vec!["Cannot query field \"deviceSessions\" on type \"User\"."]
        );
    }

    #[test]
    fn a_union_rejects_a_plain_subfield_with_the_reference_inline_fragment_suggestion() {
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ position{ column } } } }",
                json!({})
            ),
            vec!["Cannot query field \"column\" on type \"PageLayoutWidgetPosition\". Did you mean to use an inline fragment on \"PageLayoutWidgetGridPosition\"?"]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ position{ layoutMode } } } }",
                json!({})
            ),
            vec!["Cannot query field \"layoutMode\" on type \"PageLayoutWidgetPosition\". Did you mean to use an inline fragment on \"PageLayoutWidgetCanvasPosition\", \"PageLayoutWidgetGridPosition\", or \"PageLayoutWidgetVerticalListPosition\"?"]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ configuration{ foo } } } }",
                json!({})
            ),
            vec!["Cannot query field \"foo\" on type \"WidgetConfiguration\"."]
        );
    }

    #[test]
    fn a_union_member_fragment_is_validated_against_that_member() {
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ position{ __typename ... on PageLayoutWidgetGridPosition{ column row } } } } }",
                json!({})
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ position{ ... on PageLayoutWidgetGridPosition{ nope } } } } }",
                json!({})
            ),
            vec!["Cannot query field \"nope\" on type \"PageLayoutWidgetGridPosition\"."]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ configuration{ ... on BarChartConfiguration{ bar } } } } }",
                json!({})
            ),
            vec!["Cannot query field \"bar\" on type \"BarChartConfiguration\"."]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ position{ ... on PageLayoutWidget{ id } } } } }",
                json!({})
            ),
            vec!["Fragment cannot be spread here as objects of type \"PageLayoutWidgetPosition\" can never be of type \"PageLayoutWidget\"."]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ position{ ... on Nope { column } } } } }",
                json!({})
            ),
            vec!["Unknown type \"Nope\". Did you mean \"Role\"?"]
        );
    }
}
