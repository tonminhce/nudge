use serde_json::{json, Map, Value};

use super::errors::GraphQlError;
use super::graphql::lit_from_json;
use super::graphql::ArgumentNode;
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
            "id",
            "name",
            "label",
            "icon",
            "avatarColor",
            "avatarShape",
            "description",
            "prompt",
            "modelId",
            "responseFormat",
            "roleId",
            "isSystem",
            "isActive",
            "isPrivate",
            "applicationId",
            "createdAt",
            "updatedAt",
            "modelConfiguration",
            "triggers",
            "isCustom",
        ],
        &[],
    ),
    ("Analytics", &["success"], &[]),
    (
        "Application",
        &[
            "id",
            "name",
            "description",
            "logoFileId",
            "version",
            "universalIdentifier",
            "packageJsonChecksum",
            "packageJsonFileId",
            "yarnLockChecksum",
            "yarnLockFileId",
            "availablePackages",
            "applicationRegistrationId",
            "canBeUninstalled",
            "autoUpgrade",
            "createdAt",
            "requestedRoleId",
            "settingsCustomTabFrontComponentId",
            "healthCheckLogicFunctionId",
            "runHealthCheckOnUserPreferences",
            "defaultLogicFunctionRole",
            "agents",
            "frontComponents",
            "commandMenuItems",
            "settingsMenuItems",
            "logicFunctions",
            "objects",
            "applicationVariables",
            "content",
            "applicationRegistration",
            "requestedIframeMediaPermissions",
            "grantedIframeMediaPermissions",
            "logoUrl",
            "grantRoleId",
            "defaultRoleId",
            "isUninstallBlockedByOtherWorkspaceInstallations",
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
            "objects",
            "fields",
            "indexes",
            "views",
            "viewFields",
            "pageLayouts",
            "pageLayoutTabs",
            "navigationMenuItems",
            "commandMenuItems",
            "frontComponents",
            "workflows",
            "logicFunctions",
            "agents",
            "skills",
            "roles",
            "permissionFlags",
            "connectionProviders",
            "mcpServers",
            "publicAssets",
            "translations",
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
        &["id", "latestAvailableVersion", "sourceType", "logoUrl"],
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
            "id",
            "key",
            "value",
            "description",
            "label",
            "isSecret",
            "isDeprecated",
            "isRequired",
            "type",
            "options",
            "scope",
        ],
        &[],
    ),
    (
        "CheckUserExist",
        &["exists", "availableWorkspacesCount", "isEmailVerified"],
        &[],
    ),
    ("CollectionHash", &["collectionName", "hash"], &[]),
    (
        "CommandMenuItem",
        &[
            "id",
            "workflowVersionId",
            "coreWorkflowVersionId",
            "frontComponentId",
            "frontComponent",
            "engineComponentKey",
            "label",
            "icon",
            "shortLabel",
            "position",
            "isPinned",
            "availabilityType",
            "payload",
            "hotKeys",
            "conditionalAvailabilityExpression",
            "conditionalPinnedExpression",
            "availabilityObjectMetadataId",
            "availabilityCoreObjectName",
            "navigationTargetObjectMetadataId",
            "pageLayoutId",
            "universalIdentifier",
            "applicationId",
            "isActive",
            "createdAt",
            "updatedAt",
        ],
        &[
            ("frontComponent", "FrontComponent"),
            ("payload", "CommandMenuItemPayload"),
        ],
    ),
    (
        "ConnectedAccountPublicDTO",
        &[
            "id",
            "handle",
            "provider",
            "lastCredentialsRefreshedAt",
            "authFailedAt",
            "authFailedReason",
            "archivedAt",
            "handleAliases",
            "scopes",
            "lastSignedInAt",
            "userWorkspaceId",
            "connectionProviderId",
            "applicationId",
            "name",
            "scope",
            "visibility",
            "createdAt",
            "updatedAt",
            "connectionParameters",
        ],
        &[(
            "connectionParameters",
            "PublicImapSmtpCaldavConnectionParameters",
        )],
    ),
    ("EnqueuedJob", &["jobId", "sizeBytes"], &[]),
    ("EventLogPageInfo", &["endCursor", "hasNextPage"], &[]),
    (
        "MarketplaceAppRoleFieldPermission",
        &[
            "universalIdentifier",
            "objectUniversalIdentifier",
            "fieldUniversalIdentifier",
            "canReadFieldValue",
            "canUpdateFieldValue",
        ],
        &[],
    ),
    (
        "MarketplaceAppRoleObjectPermission",
        &[
            "universalIdentifier",
            "objectUniversalIdentifier",
            "canReadObjectRecords",
            "canUpdateObjectRecords",
            "canSoftDeleteObjectRecords",
            "canDestroyObjectRecords",
        ],
        &[],
    ),
    (
        "MetadataEvent",
        &[
            "type",
            "metadataName",
            "recordId",
            "properties",
            "updatedCollectionHash",
        ],
        &[("properties", "ObjectRecordEventProperties")],
    ),
    (
        "ObjectRecordEvent",
        &[
            "action",
            "objectNameSingular",
            "recordId",
            "userId",
            "workspaceMemberId",
            "properties",
        ],
        &[("properties", "ObjectRecordEventProperties")],
    ),
    (
        "ObjectRecordEventProperties",
        &["updatedFields", "before", "after", "diff"],
        &[],
    ),
    (
        "ObjectRecordEventWithQueryIds",
        &["queryIds", "objectRecordEvent"],
        &[("objectRecordEvent", "ObjectRecordEvent")],
    ),
    (
        "PermissionFlag",
        &[
            "id",
            "universalIdentifier",
            "key",
            "label",
            "description",
            "icon",
            "permissionType",
            "applicationId",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "UpsertRowLevelPermissionRulesResult",
        &["rules", "predicates", "predicateGroups"],
        &[
            ("predicateGroups", "RowLevelPermissionPredicateGroup"),
            ("predicates", "RowLevelPermissionPredicate"),
            ("rules", "RowLevelPermissionRule"),
        ],
    ),
    (
        "UserSession",
        &[
            "id",
            "workspaceId",
            "authProvider",
            "isImpersonating",
            "userAgent",
            "ipAddress",
            "country",
            "region",
            "city",
            "createdAt",
            "lastActiveAt",
            "expiresAt",
            "isCurrent",
        ],
        &[],
    ),
    (
        "FrontComponent",
        &[
            "id",
            "name",
            "description",
            "sourceComponentPath",
            "builtComponentPath",
            "componentName",
            "builtComponentChecksum",
            "universalIdentifier",
            "applicationId",
            "createdAt",
            "updatedAt",
            "isHeadless",
            "widgetAvailability",
            "usesSdkClient",
            "applicationTokenPair",
            "applicationVariables",
            "frontComponentSharedDependenciesChecksum",
            "applicationName",
            "applicationGrantedCapabilities",
            "applicationGrantedIframeMediaPermissions",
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
        &["pageLayoutType", "objectMetadataId"],
        &[],
    ),
    (
        "IframeMediaPermission",
        &["origin", "microphone", "camera"],
        &[],
    ),
    (
        "LogicFunction",
        &[
            "id",
            "name",
            "description",
            "runtime",
            "timeoutSeconds",
            "executionMode",
            "sourceHandlerPath",
            "handlerName",
            "cronTriggerSettings",
            "databaseEventTriggerSettings",
            "httpRouteTriggerSettings",
            "toolTriggerSettings",
            "workflowActionTriggerSettings",
            "applicationId",
            "universalIdentifier",
            "createdAt",
            "updatedAt",
            "canRunOnDemand",
        ],
        &[],
    ),
    (
        "MinimalMetadata",
        &["objectMetadataItems", "views", "collectionHashes"],
        &[
            ("collectionHashes", "CollectionHash"),
            ("objectMetadataItems", "MinimalObjectMetadata"),
            ("views", "MinimalView"),
        ],
    ),
    (
        "MinimalObjectMetadata",
        &[
            "id",
            "nameSingular",
            "namePlural",
            "labelSingular",
            "labelPlural",
            "icon",
            "color",
            "isActive",
            "isSystem",
            "isRemote",
        ],
        &[],
    ),
    (
        "MinimalView",
        &["id", "type", "key", "objectMetadataId"],
        &[],
    ),
    (
        "NavigationMenuItem",
        &[
            "id",
            "userWorkspaceId",
            "targetRecordId",
            "targetObjectMetadataId",
            "viewId",
            "type",
            "name",
            "link",
            "nativePageKey",
            "builtInSectionKey",
            "icon",
            "color",
            "parentId",
            "folderId",
            "pageLayoutId",
            "agentChatChannelId",
            "workflowId",
            "agentId",
            "position",
            "applicationId",
            "isActive",
            "createdAt",
            "updatedAt",
            "targetRecordIdentifier",
        ],
        &[("targetRecordIdentifier", "RecordIdentifier")],
    ),
    (
        "Object",
        &[
            "id",
            "universalIdentifier",
            "nameSingular",
            "namePlural",
            "labelSingular",
            "labelPlural",
            "description",
            "icon",
            "shortcut",
            "color",
            "isRemote",
            "isActive",
            "isSystem",
            "isAuditLogged",
            "isUIEditable",
            "isUICreatable",
            "isUIReadOnly",
            "isSearchable",
            "openRecordIn",
            "disabledObjectPermissionActions",
            "applicationId",
            "createdAt",
            "updatedAt",
            "labelIdentifierFieldMetadataId",
            "imageIdentifierFieldMetadataId",
            "isLabelSyncedWithName",
            "duplicateCriteria",
            "fields",
            "indexMetadatas",
            "fieldsList",
            "indexMetadataList",
            "searchFieldMetadataList",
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
        &["pageInfo", "edges"],
        &[("edges", "ObjectEdge"), ("pageInfo", "PageInfo")],
    ),
    ("ObjectEdge", &["node", "cursor"], &[("node", "Object")]),
    (
        "PageInfo",
        &["hasNextPage", "hasPreviousPage", "startCursor", "endCursor"],
        &[],
    ),
    (
        "PageLayout",
        &[
            "id",
            "name",
            "type",
            "objectMetadataId",
            "tabs",
            "defaultTabToFocusOnMobileAndSidePanelId",
            "universalIdentifier",
            "applicationId",
            "isSystemSideEffect",
            "isFirstTabPinned",
            "createdAt",
            "updatedAt",
            "deletedAt",
        ],
        &[("tabs", "PageLayoutTab")],
    ),
    (
        "PageLayoutTab",
        &[
            "id",
            "universalIdentifier",
            "isSystemSideEffect",
            "applicationId",
            "title",
            "position",
            "pageLayoutId",
            "widgets",
            "icon",
            "layoutMode",
            "createdAt",
            "updatedAt",
            "isActive",
            "deletedAt",
            "isOverridden",
        ],
        &[("widgets", "PageLayoutWidget")],
    ),
    (
        "PublicImapSmtpCaldavConnectionParameters",
        &["IMAP", "SMTP", "CALDAV"],
        &[],
    ),
    (
        "RecordIdentifier",
        &["id", "labelIdentifier", "imageIdentifier"],
        &[],
    ),
    ("RichTextBody", &["blocknote", "markdown", "tiptap"], &[]),
    (
        "Role",
        &[
            "id",
            "universalIdentifier",
            "applicationId",
            "label",
            "description",
            "icon",
            "isEditable",
            "canBeAssignedToUsers",
            "canBeAssignedToAgents",
            "canBeAssignedToApiKeys",
            "workspaceMembers",
            "agents",
            "apiKeys",
            "canUpdateAllSettings",
            "canAccessAllTools",
            "canAccessAllAgentChatChannels",
            "canReadAllObjectRecords",
            "canUpdateAllObjectRecords",
            "canSoftDeleteAllObjectRecords",
            "canDestroyAllObjectRecords",
            "permissionFlags",
            "objectPermissions",
            "fieldPermissions",
            "rowLevelPermissionFieldPermissions",
            "rowLevelPermissionPredicates",
            "rowLevelPermissionPredicateGroups",
            "rowLevelPermissionRules",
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
            "id",
            "frontComponentId",
            "title",
            "icon",
            "position",
            "scope",
            "slug",
            "universalIdentifier",
            "applicationId",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "Field",
        &[
            "id",
            "universalIdentifier",
            "type",
            "name",
            "label",
            "description",
            "icon",
            "isActive",
            "isSystem",
            "isUIEditable",
            "isSystemSideEffect",
            "disabledFieldPermissionActions",
            "isUIReadOnly",
            "isNullable",
            "isUnique",
            "isSearchable",
            "isAuditLogged",
            "defaultValue",
            "options",
            "settings",
            "objectMetadataId",
            "isLabelSyncedWithName",
            "morphId",
            "createdAt",
            "updatedAt",
            "applicationId",
            "object",
            "relation",
            "morphRelations",
        ],
        &[
            ("morphRelations", "Relation"),
            ("object", "Object"),
            ("relation", "Relation"),
        ],
    ),
    ("FieldEdge", &["node", "cursor"], &[("node", "Field")]),
    (
        "GridPosition",
        &["row", "column", "rowSpan", "columnSpan"],
        &[],
    ),
    (
        "Index",
        &[
            "id",
            "name",
            "isUnique",
            "applicationId",
            "isSystemSideEffect",
            "indexWhereClause",
            "indexType",
            "createdAt",
            "updatedAt",
            "isCustom",
            "indexFieldMetadataList",
        ],
        &[("indexFieldMetadataList", "IndexField")],
    ),
    ("IndexEdge", &["node", "cursor"], &[("node", "Index")]),
    (
        "IndexField",
        &[
            "id",
            "fieldMetadataId",
            "order",
            "subFieldName",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "ObjectFieldsConnection",
        &["pageInfo", "edges"],
        &[("edges", "FieldEdge"), ("pageInfo", "PageInfo")],
    ),
    (
        "ObjectIndexMetadatasConnection",
        &["pageInfo", "edges"],
        &[("edges", "IndexEdge"), ("pageInfo", "PageInfo")],
    ),
    (
        "PageLayoutWidget",
        &[
            "id",
            "universalIdentifier",
            "isSystemSideEffect",
            "applicationId",
            "pageLayoutTabId",
            "title",
            "type",
            "objectMetadataId",
            "gridPosition",
            "position",
            "configuration",
            "conditionalDisplay",
            "conditionalAvailabilityExpression",
            "createdAt",
            "updatedAt",
            "isActive",
            "deletedAt",
            "isOverridden",
            "applicationName",
            "applicationGrantedIframeMediaPermissions",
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
            "type",
            "sourceObjectMetadata",
            "targetObjectMetadata",
            "sourceFieldMetadata",
            "targetFieldMetadata",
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
            "id",
            "fieldMetadataId",
            "tsVectorFieldMetadataId",
            "position",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "View",
        &[
            "id",
            "universalIdentifier",
            "applicationId",
            "isSystemSideEffect",
            "name",
            "objectMetadataId",
            "type",
            "key",
            "icon",
            "position",
            "isCompact",
            "openRecordIn",
            "kanbanAggregateOperation",
            "kanbanAggregateOperationFieldMetadataId",
            "mainGroupByFieldMetadataId",
            "shouldHideEmptyGroups",
            "shouldDisplayGroupsAsTabs",
            "kanbanColumnWidth",
            "groupLoadLimit",
            "calendarFieldMetadataId",
            "calendarEndFieldMetadataId",
            "workspaceId",
            "anyFieldFilterValue",
            "calendarLayout",
            "createdAt",
            "updatedAt",
            "deletedAt",
            "viewFields",
            "viewFilters",
            "viewFilterGroups",
            "viewSorts",
            "viewGroups",
            "viewFieldGroups",
            "visibility",
            "createdByUserWorkspaceId",
            "isActive",
            "isCustom",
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
            "id",
            "universalIdentifier",
            "applicationId",
            "isSystemSideEffect",
            "isCanonical",
            "fieldMetadataId",
            "isVisible",
            "size",
            "position",
            "aggregateOperation",
            "viewId",
            "viewFieldGroupId",
            "relationTargetFieldMetadataId",
            "workspaceId",
            "createdAt",
            "updatedAt",
            "isActive",
            "deletedAt",
            "isOverridden",
        ],
        &[],
    ),
    (
        "ViewFieldGroup",
        &[
            "id",
            "name",
            "position",
            "isVisible",
            "viewId",
            "workspaceId",
            "createdAt",
            "updatedAt",
            "isActive",
            "deletedAt",
            "viewFields",
            "isOverridden",
        ],
        &[("viewFields", "ViewField")],
    ),
    (
        "ViewFilter",
        &[
            "id",
            "fieldMetadataId",
            "operand",
            "value",
            "viewFilterGroupId",
            "positionInViewFilterGroup",
            "subFieldName",
            "relationTargetFieldMetadataId",
            "viewId",
            "workspaceId",
            "createdAt",
            "updatedAt",
            "deletedAt",
        ],
        &[],
    ),
    (
        "ViewFilterGroup",
        &[
            "id",
            "parentViewFilterGroupId",
            "logicalOperator",
            "positionInViewFilterGroup",
            "viewId",
            "workspaceId",
            "createdAt",
            "updatedAt",
            "deletedAt",
        ],
        &[],
    ),
    (
        "ViewGroup",
        &[
            "id",
            "isVisible",
            "fieldValue",
            "position",
            "viewId",
            "workspaceId",
            "createdAt",
            "updatedAt",
            "deletedAt",
        ],
        &[],
    ),
    (
        "ViewSort",
        &[
            "id",
            "fieldMetadataId",
            "direction",
            "subFieldName",
            "relationTargetFieldMetadataId",
            "viewId",
            "workspaceId",
            "createdAt",
            "updatedAt",
            "deletedAt",
        ],
        &[],
    ),
    (
        "Webhook",
        &[
            "id",
            "targetUrl",
            "operations",
            "description",
            "secret",
            "applicationId",
            "createdAt",
            "updatedAt",
            "deletedAt",
            "role",
        ],
        &[("role", "Role")],
    ),
    ("WidgetConfiguration", &[], &[]),
    (
        "WorkspaceMember",
        &[
            "id",
            "name",
            "userEmail",
            "colorScheme",
            "uiScale",
            "openRecordIn",
            "avatarUrl",
            "locale",
            "calendarStartDay",
            "timeZone",
            "dateFormat",
            "timeFormat",
            "roles",
            "userId",
            "userWorkspaceId",
            "numberFormat",
        ],
        &[("name", "FullName"), ("roles", "Role")],
    ),
    (
        "RowLevelPermissionRule",
        &[
            "id",
            "objectMetadataId",
            "canCreateRecords",
            "canReadRecords",
            "canUpdateRecords",
            "canSoftDeleteRecords",
            "canDestroyRecords",
        ],
        &[],
    ),
    (
        "RowLevelPermissionPredicateGroup",
        &[
            "id",
            "parentRowLevelPermissionPredicateGroupId",
            "logicalOperator",
            "positionInRowLevelPermissionPredicateGroup",
            "canReadRecords",
            "canUpdateRecords",
            "canSoftDeleteRecords",
            "canDestroyRecords",
            "roleId",
            "objectMetadataId",
            "rowLevelPermissionRuleId",
        ],
        &[],
    ),
    (
        "RowLevelPermissionPredicate",
        &[
            "id",
            "fieldMetadataId",
            "relationFieldMetadataId",
            "objectMetadataId",
            "operand",
            "subFieldName",
            "workspaceMemberFieldMetadataId",
            "workspaceMemberSubFieldName",
            "workspaceMemberRelationFieldMetadataId",
            "rowLevelPermissionPredicateGroupId",
            "positionInRowLevelPermissionPredicateGroup",
            "roleId",
            "value",
            "rowLevelPermissionRuleId",
        ],
        &[],
    ),
    ("RolePermissionFlag", &["id", "roleId", "flag"], &[]),
    (
        "PublicConnectionParametersOutput",
        &["host", "port", "username", "connectionSecurity"],
        &[],
    ),
    (
        "ObjectPermission",
        &[
            "objectMetadataId",
            "canReadObjectRecords",
            "canUpdateObjectRecords",
            "canSoftDeleteObjectRecords",
            "canDestroyObjectRecords",
            "restrictedFields",
            "unreadableFields",
            "uneditableFields",
            "rowLevelPermissionPredicates",
            "rowLevelPermissionPredicateGroups",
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
            "id",
            "objectMetadataId",
            "fieldMetadataId",
            "roleId",
            "rowLevelPermissionPredicateGroupId",
            "canReadFieldValue",
            "canUpdateFieldValue",
        ],
        &[],
    ),
    ("AuthToken", &["token", "expiresAt"], &[]),
    (
        "ApplicationContentItem",
        &[
            "universalIdentifier",
            "id",
            "label",
            "icon",
            "color",
            "description",
            "objectUniversalIdentifier",
            "parentLabel",
            "parentUniversalIdentifier",
            "fieldUniversalIdentifier",
            "tag",
            "count",
            "position",
            "timeoutSeconds",
        ],
        &[],
    ),
    (
        "ApiKeyForRole",
        &["id", "name", "expiresAt", "revokedAt"],
        &[],
    ),
    (
        "BarChartData",
        &[
            "data",
            "indexBy",
            "keys",
            "series",
            "xAxisLabel",
            "yAxisLabel",
            "showLegend",
            "showDataLabels",
            "layout",
            "groupMode",
            "hasTooManyGroups",
            "formattedToRawLookup",
        ],
        &[("series", "BarChartSeries")],
    ),
    ("BarChartSeries", &["key", "label"], &[]),
    (
        "PieChartData",
        &[
            "data",
            "showLegend",
            "showDataLabels",
            "showCenterMetric",
            "hasTooManyGroups",
            "formattedToRawLookup",
        ],
        &[("data", "PieChartDataItem")],
    ),
    ("PieChartDataItem", &["key", "value"], &[]),
    (
        "LineChartData",
        &[
            "series",
            "xAxisLabel",
            "yAxisLabel",
            "showLegend",
            "showDataLabels",
            "hasTooManyGroups",
            "formattedToRawLookup",
        ],
        &[("series", "LineChartSeries")],
    ),
    (
        "LineChartSeries",
        &["key", "label", "data"],
        &[("data", "LineChartDataPoint")],
    ),
    ("LineChartDataPoint", &["x", "y"], &[]),
    (
        "User",
        &[
            "id",
            "firstName",
            "lastName",
            "email",
            "isEmailVerified",
            "disabled",
            "canImpersonate",
            "canAccessFullAdminPanel",
            "createdAt",
            "updatedAt",
            "deletedAt",
            "locale",
            "workspaceMember",
            "userWorkspaces",
            "onboardingStatus",
            "previousOnboardingStatus",
            "currentWorkspace",
            "currentUserWorkspace",
            "userVars",
            "workspaceMembers",
            "deletedWorkspaceMembers",
            "hasPassword",
            "supportUserHash",
            "isWorkspaceCreator",
            "workspaces",
            "availableWorkspaces",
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
            "id",
            "displayName",
            "loginToken",
            "personalInviteToken",
            "inviteHash",
            "workspaceUrls",
            "logo",
            "sso",
        ],
        &[],
    ),
    (
        "DeletedWorkspaceMember",
        &["id", "name", "userEmail", "avatarUrl", "userWorkspaceId"],
        &[("name", "FullName")],
    ),
    (
        "UserWorkspace",
        &[
            "id",
            "user",
            "userId",
            "locale",
            "inboxNotificationLevel",
            "isInboxNotificationPreviewEnabled",
            "createdAt",
            "updatedAt",
            "deletedAt",
            "permissionFlags",
            "objectRecordsPermissions",
            "twoFactorAuthenticationMethodSummary",
            "isImpersonating",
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
            "objectMetadataId",
            "canCreateAllRecords",
            "canReadAllRecords",
            "canUpdateAllRecords",
            "canSoftDeleteAllRecords",
            "canDestroyAllRecords",
            "restrictedFields",
            "unreadableFields",
            "uneditableFields",
            "rowLevelRecordsPermissions",
            "canReadSomeRecords",
        ],
        &[("rowLevelRecordsPermissions", "RowLevelRecordsPermissions")],
    ),
    (
        "RowLevelRecordsPermissions",
        &[
            "ruleId",
            "canCreateRecords",
            "canReadRecords",
            "canUpdateRecords",
            "canSoftDeleteRecords",
            "canDestroyRecords",
            "predicates",
            "predicateGroups",
            "unreadableFields",
            "uneditableFields",
        ],
        &[
            ("predicateGroups", "RowLevelPermissionPredicateGroup"),
            ("predicates", "RowLevelPermissionPredicate"),
        ],
    ),
    (
        "TwoFactorAuthenticationMethodSummary",
        &["twoFactorAuthenticationMethodId", "status", "strategy"],
        &[],
    ),
    (
        "Workspace",
        &[
            "id",
            "displayName",
            "logo",
            "logoFileId",
            "inviteHash",
            "deletedAt",
            "createdAt",
            "updatedAt",
            "allowImpersonation",
            "isPublicInviteLinkEnabled",
            "isCampaignClickTrackingEnabled",
            "isCampaignOpenTrackingEnabled",
            "workspaceDiscoverability",
            "trashRetentionDays",
            "eventLogRetentionDays",
            "workspaceMembersCount",
            "activationStatus",
            "views",
            "viewFields",
            "viewFilters",
            "viewFilterGroups",
            "viewGroups",
            "viewSorts",
            "metadataVersion",
            "databaseSchema",
            "subdomain",
            "customDomain",
            "isGoogleAuthEnabled",
            "isGoogleAuthBypassEnabled",
            "isTwoFactorAuthenticationEnforced",
            "isPasswordAuthEnabled",
            "isPasswordAuthBypassEnabled",
            "isMicrosoftAuthEnabled",
            "isMicrosoftAuthBypassEnabled",
            "isCustomDomainEnabled",
            "isInternalMessagesImportEnabled",
            "allowedEmbeddingOrigins",
            "iframeMediaPermissions",
            "editableProfileFields",
            "defaultRole",
            "aiChatModelTier",
            "aiAgentModelTier",
            "isAutoModelSelectionEnabled",
            "aiModelIdByTier",
            "aiEvaluationModelId",
            "aiChatDirectMessageAssistantMode",
            "aiChatInboxAssistantMode",
            "aiChatAssistantProfile",
            "aiAdditionalInstructions",
            "workspaceCustomApplication",
            "featureFlags",
            "isInternalImportEnabled",
            "aiDataPolicy",
            "billingSubscriptions",
            "installedApplications",
            "currentBillingSubscription",
            "isTrialAvailable",
            "billingCustomer",
            "billingEntitlements",
            "hasValidSignedEnterpriseKey",
            "hasValidEnterpriseValidityToken",
            "workspaceUrls",
            "workspaceCustomApplicationId",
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
            "requiredDataResidencyRegion",
            "isZeroDataRetentionRequired",
            "isProductImprovementDataSharingEnabled",
        ],
        &[],
    ),
    (
        "AiChatAssistantProfile",
        &[
            "displayName",
            "avatarShape",
            "avatarColor",
            "avatarFace",
            "isAvatarAnimated",
        ],
        &[],
    ),
    ("BillingEntitlement", &["key", "value"], &[]),
    (
        "BillingSubscription",
        &[
            "id",
            "status",
            "interval",
            "billingSubscriptionItems",
            "currentPeriodEnd",
            "metadata",
            "phases",
            "cancelAt",
            "collectionMethod",
            "hasUserCredits",
        ],
        &[
            ("billingSubscriptionItems", "BillingSubscriptionItem"),
            ("phases", "BillingSubscriptionSchedulePhase"),
        ],
    ),
    (
        "BillingCustomer",
        &["id", "hasPaymentMethod", "userCreditsFallback"],
        &[],
    ),
    (
        "AgentChatChannel",
        &[
            "id",
            "name",
            "icon",
            "color",
            "position",
            "roleIds",
            "applicationId",
            "isAccessible",
            "isCustom",
        ],
        &[],
    ),
    (
        "AgentChatChannelRole",
        &["id", "label", "icon", "canAccessAllAgentChatChannels"],
        &[],
    ),
    (
        "AgentChatChannelSummary",
        &[
            "channelId",
            "openCount",
            "needsInputCount",
            "mentionedCount",
            "assignedToMeCount",
            "assignedCount",
            "unassignedCount",
            "snoozedCount",
            "doneCount",
            "hasUnreadOpen",
            "hasUnreadAssignedToMe",
        ],
        &[],
    ),
    (
        "AgentChatChannelThreadIds",
        &["threadIds", "hasNextPage", "endCursor"],
        &[],
    ),
    ("AgentChatEvent", &["threadId", "event"], &[]),
    (
        "AgentChatOpenThreadsSummary",
        &[
            "openThreadCount",
            "unreadOpenThreadCount",
            "needsInputThreadCount",
            "mentionThreadCount",
            "assignedToMeThreadCount",
            "assignedThreadCount",
            "unassignedThreadCount",
            "hasUnreadOpenThread",
            "hasUnreadMentionThread",
            "hasUnreadAssignedThread",
        ],
        &[],
    ),
    (
        "AgentChatThread",
        &[
            "id",
            "title",
            "isAssistantParticipant",
            "totalCacheReadTokens",
            "totalInputTokens",
            "totalOutputTokens",
            "contextWindowTokens",
            "conversationSize",
            "totalInputCredits",
            "totalOutputCredits",
            "createdAt",
            "updatedAt",
            "deletedAt",
        ],
        &[],
    ),
    (
        "AgentChatThreadParticipant",
        &[
            "id",
            "threadId",
            "lastReadAt",
            "archivedAt",
            "snoozedUntil",
            "isSubscribed",
            "lastMentionedAt",
            "mentionsResolvedAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "AgentMessage",
        &[
            "id",
            "threadId",
            "turnId",
            "agentId",
            "isBuiltInAssistant",
            "senderApplicationId",
            "senderUserWorkspaceId",
            "senderWorkspaceMemberId",
            "role",
            "status",
            "parts",
            "reactions",
            "processedAt",
            "createdAt",
        ],
        &[],
    ),
    (
        "AgentMessageReactionSummary",
        &[
            "emoji",
            "workspaceMemberIds",
            "agentIds",
            "hasAssistantReacted",
        ],
        &[],
    ),
    (
        "AgentRun",
        &[
            "id",
            "threadId",
            "threadTitle",
            "canReadThread",
            "status",
            "errorMessage",
            "createdAt",
            "startedAt",
            "endedAt",
            "modelId",
            "inputTokens",
            "outputTokens",
            "credits",
            "creatorSource",
            "creatorName",
            "input",
            "reply",
            "toolNames",
        ],
        &[],
    ),
    (
        "AgentRunInsights",
        &[
            "agentId",
            "runCount",
            "tokenCount",
            "credits",
            "averageDurationInMs",
            "dailyRunCounts",
        ],
        &[],
    ),
    (
        "AgentRunSummary",
        &["agentId", "runCountLast14Days", "recentRuns"],
        &[],
    ),
    (
        "AiChatUsage",
        &["limitValue", "consumedValue", "periodEnd", "kind"],
        &[],
    ),
    (
        "AiChatUserCreditsUsage",
        &["limitValue", "consumedValue", "periodEnd"],
        &[],
    ),
    (
        "AiSystemPromptPreview",
        &["sections", "estimatedTokenCount"],
        &[],
    ),
    (
        "ApiKey",
        &[
            "id",
            "name",
            "expiresAt",
            "revokedAt",
            "createdAt",
            "updatedAt",
            "role",
        ],
        &[],
    ),
    ("ApiKeyToken", &["token"], &[]),
    (
        "AppConnection",
        &[
            "id",
            "providerName",
            "name",
            "handle",
            "externalAccountId",
            "scope",
            "visibility",
            "userWorkspaceId",
            "workspaceMemberId",
            "providerType",
            "accessToken",
            "scopes",
            "authFailedAt",
            "authFailedReason",
        ],
        &[],
    ),
    ("AppKeyValue", &["key", "value", "scope"], &[]),
    (
        "ApplicationAuthorization",
        &[
            "id",
            "applicationId",
            "workspaceId",
            "userId",
            "applicationName",
            "applicationUniversalIdentifier",
            "marketplaceAppUniversalIdentifier",
            "scopes",
            "lastAuthorizedAt",
            "lastUsedAt",
            "createdAt",
        ],
        &[],
    ),
    (
        "ApplicationCapabilityGrant",
        &["id", "grantedCapabilities"],
        &[],
    ),
    (
        "ApplicationConnectedAccountDTO",
        &[
            "id",
            "handle",
            "provider",
            "lastCredentialsRefreshedAt",
            "authFailedAt",
            "authFailedReason",
            "archivedAt",
            "handleAliases",
            "scopes",
            "lastSignedInAt",
            "userWorkspaceId",
            "connectionProviderId",
            "applicationId",
            "name",
            "scope",
            "visibility",
            "createdAt",
            "updatedAt",
            "connectionParameters",
            "isOwnedByCurrentUser",
        ],
        &[],
    ),
    (
        "ApplicationConnectedMemberCount",
        &["applicationId", "connectedMemberCount"],
        &[],
    ),
    (
        "ApplicationConnectionProvider",
        &[
            "id",
            "applicationId",
            "type",
            "name",
            "displayName",
            "scope",
            "oauth",
            "logoUrl",
        ],
        &[],
    ),
    (
        "ApplicationExport",
        &["application", "manifest", "coverage", "files"],
        &[],
    ),
    (
        "ApplicationHealthCheckResult",
        &["status", "title", "description", "action"],
        &[],
    ),
    (
        "ApplicationMonitoring",
        &[
            "periodStart",
            "periodEnd",
            "bucketSizeInSeconds",
            "lookbackInHours",
            "runCount",
            "failedRunCount",
            "lifecycleFailureCount",
            "rateLimitEventCount",
            "creditsUsed",
            "activity",
            "lifecycle",
            "creditUsage",
            "issues",
            "versions",
            "functions",
        ],
        &[],
    ),
    (
        "ApplicationPreferences",
        &[
            "applicationId",
            "settingsMenuItems",
            "variables",
            "connectionProviders",
        ],
        &[],
    ),
    (
        "ApplicationRegistration",
        &[
            "id",
            "universalIdentifier",
            "name",
            "oAuthClientId",
            "oAuthRedirectUris",
            "oAuthScopes",
            "ownerWorkspaceId",
            "sourceType",
            "sourcePackage",
            "latestAvailableVersion",
            "isListed",
            "isPreInstalled",
            "createdAt",
            "updatedAt",
            "isConfigured",
            "logoUrl",
            "galleryImagesUrls",
        ],
        &[],
    ),
    (
        "ApplicationRegistrationStats",
        &[
            "totalCreditsUsed",
            "creditsUsedBreakdown",
            "activeInstalls",
            "autoUpdateEnabled",
            "suspendedInstalls",
            "mostInstalledVersion",
            "versionDistribution",
        ],
        &[],
    ),
    (
        "ApplicationRegistrationVariable",
        &[
            "id",
            "key",
            "value",
            "description",
            "isSecret",
            "isRequired",
            "isDeprecated",
            "isFilled",
            "type",
            "options",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "ApprovedAccessDomain",
        &["id", "domain", "isValidated", "createdAt"],
        &[],
    ),
    ("AuthTokens", &["tokens"], &[]),
    ("AuthorizeApp", &["redirectUrl"], &[]),
    ("AutocompleteResult", &["text", "placeId"], &[]),
    (
        "AvailableWorkspacesAndAccessTokens",
        &["tokens", "availableWorkspaces"],
        &[],
    ),
    (
        "BillingEndTrialPeriod",
        &[
            "status",
            "hasPaymentMethod",
            "billingPortalUrl",
            "currentBillingSubscription",
            "billingSubscriptions",
        ],
        &[],
    ),
    ("BillingPartnerCode", &["partnerCode", "isEditable"], &[]),
    (
        "BillingPaymentIntent",
        &["clientSecret", "paymentIntentType"],
        &[],
    ),
    (
        "BillingPlan",
        &[
            "planKey",
            "isSellable",
            "isCheckoutDefault",
            "upgradePlanKeys",
            "downgradePlanKeys",
            "baseProducts",
            "resourceCreditProducts",
        ],
        &[],
    ),
    (
        "BillingResourceCreditUsage",
        &[
            "productKey",
            "periodStart",
            "periodEnd",
            "workspaceCreditsUsed",
            "userCreditsUsed",
            "workspaceCreditsGranted",
            "workspaceCreditsGrantedForSeats",
            "workspaceCreditsSeats",
            "workspaceCreditsExtraGranted",
            "workspaceCreditsTotalGranted",
            "unitPriceCents",
        ],
        &[],
    ),
    ("BillingSession", &["url"], &[]),
    (
        "BillingUpdate",
        &["currentBillingSubscription", "billingSubscriptions"],
        &[],
    ),
    (
        "CalendarChannel",
        &[
            "id",
            "handle",
            "syncStatus",
            "syncStage",
            "visibility",
            "isContactAutoCreationEnabled",
            "contactAutoCreationPolicy",
            "excludePrivateEvents",
            "isSyncEnabled",
            "syncedAt",
            "syncStageStartedAt",
            "throttleFailureCount",
            "connectedAccountId",
            "createdAt",
            "updatedAt",
            "connectedAccount",
        ],
        &[],
    ),
    (
        "CampaignAudiencePreviewDTO",
        &[
            "totalMembers",
            "withoutEmail",
            "duplicateEmails",
            "hardSuppressed",
            "globallyUnsubscribed",
            "topicUnsubscribed",
            "trackingRefused",
            "sendable",
        ],
        &[],
    ),
    (
        "CancelMessageCampaignOutputDTO",
        &["campaignId", "canceledMessageCount"],
        &[],
    ),
    ("ChannelSyncSuccess", &["success"], &[]),
    (
        "ChatStreamCatchupChunks",
        &["chunks", "maxSeq", "error"],
        &[],
    ),
    (
        "ClaimableApplicationRegistration",
        &[
            "id",
            "universalIdentifier",
            "name",
            "sourcePackage",
            "logoUrl",
            "description",
            "author",
            "isOwned",
        ],
        &[],
    ),
    (
        "CompleteApplicationFileUploadsResult",
        &["files", "errors"],
        &[],
    ),
    (
        "ConnectedImapSmtpCaldavAccount",
        &[
            "id",
            "handle",
            "provider",
            "userWorkspaceId",
            "connectionParameters",
        ],
        &[],
    ),
    (
        "CreateApplicationFileUploadsResult",
        &["targets", "errors"],
        &[],
    ),
    (
        "CreateApplicationRegistration",
        &["applicationRegistration", "clientSecret"],
        &[],
    ),
    (
        "CreateCalendarEventOutput",
        &[
            "success",
            "iCalUid",
            "calendarEventId",
            "conferenceLink",
            "error",
        ],
        &[],
    ),
    (
        "CreateEmailGroupChannelOutput",
        &["messageChannel", "forwardingAddress"],
        &[],
    ),
    ("DeleteSso", &["identityProviderId"], &[]),
    ("DeleteTwoFactorAuthenticationMethod", &["success"], &[]),
    (
        "DevelopmentApplication",
        &["id", "universalIdentifier"],
        &[],
    ),
    (
        "DomainValidRecords",
        &["id", "domain", "records", "isCustomDomainEnabled"],
        &[],
    ),
    (
        "DuplicatedDashboard",
        &[
            "id",
            "title",
            "pageLayoutId",
            "position",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "DuplicatedMessageList",
        &[
            "id",
            "name",
            "description",
            "position",
            "memberCount",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    ("EditSso", &["id", "type", "issuer", "name", "status"], &[]),
    ("EmailPasswordResetLink", &["success"], &[]),
    (
        "EmailingDomain",
        &[
            "id",
            "createdAt",
            "updatedAt",
            "domain",
            "status",
            "tenantStatus",
            "unsubscribeHostnameStatus",
            "verificationRecords",
            "verifiedAt",
        ],
        &[],
    ),
    (
        "EnqueueJobResult",
        &["enqueued", "logicFunctionUniversalIdentifier", "jobId"],
        &[],
    ),
    (
        "EnqueueJobsResult",
        &[
            "enqueued",
            "logicFunctionUniversalIdentifier",
            "enqueuedJobsCount",
            "jobIds",
            "jobs",
            "availableBytes",
        ],
        &[],
    ),
    (
        "EnterpriseLicenseInfoDTO",
        &["isValid", "licensee", "expiresAt", "subscriptionId"],
        &[],
    ),
    (
        "EnterpriseSubscriptionStatusDTO",
        &[
            "status",
            "licensee",
            "expiresAt",
            "cancelAt",
            "currentPeriodEnd",
            "isCancellationScheduled",
        ],
        &[],
    ),
    (
        "EventLogQueryResult",
        &["records", "totalCount", "pageInfo"],
        &[],
    ),
    (
        "EventLogRecord",
        &[
            "event",
            "timestamp",
            "userId",
            "properties",
            "recordId",
            "objectMetadataId",
            "isCustom",
        ],
        &[],
    ),
    (
        "EventSubscription",
        &[
            "eventStreamId",
            "objectRecordEventsWithQueryIds",
            "metadataEvents",
            "queueJobEvents",
        ],
        &[],
    ),
    ("File", &["id", "path", "size", "createdAt"], &[]),
    (
        "FileUploadTarget",
        &["fileId", "uploadUrl", "contentType", "expiresAt"],
        &[],
    ),
    (
        "FileWithSignedUrl",
        &["id", "path", "size", "createdAt", "url"],
        &[],
    ),
    (
        "FindAvailableSSOIDP",
        &["type", "id", "issuer", "name", "status", "workspace"],
        &[],
    ),
    (
        "GenerateResult",
        &["success", "text", "object", "error", "runId", "usage"],
        &[],
    ),
    (
        "GetAuthorizationUrlForSSO",
        &["authorizationURL", "type", "id"],
        &[],
    ),
    (
        "GettingStartedProgress",
        &[
            "steps",
            "completedStepActionKeys",
            "selectedStepActionKey",
            "snoozedUntil",
            "isHidden",
        ],
        &[],
    ),
    ("GettingStartedWorkflow", &["workflowId", "versionId"], &[]),
    (
        "GettingStartedWorkflowPreview",
        &["stepActionKey", "trigger", "actions"],
        &[],
    ),
    (
        "ImapSmtpCaldavConnectionSuccess",
        &["success", "connectedAccountId"],
        &[],
    ),
    ("Impersonate", &["loginToken", "workspace"], &[]),
    ("IngestAppMessagesOutput", &["messages"], &[]),
    ("InitiateTwoFactorAuthenticationProvisioning", &["uri"], &[]),
    ("InvalidatePassword", &["success"], &[]),
    ("InviteSuggestion", &["email", "displayName"], &[]),
    (
        "JobStatus",
        &[
            "jobId",
            "state",
            "attemptsMade",
            "failedReason",
            "progress",
            "enqueuedAt",
            "startedAt",
            "finishedAt",
        ],
        &[],
    ),
    (
        "LogicFunctionExecutionResult",
        &["data", "logs", "duration", "status", "error"],
        &[],
    ),
    (
        "LogicFunctionLogs",
        &["logs", "name", "universalIdentifier"],
        &[],
    ),
    ("LoginToken", &["loginToken"], &[]),
    (
        "MarketplaceApp",
        &[
            "id",
            "name",
            "description",
            "author",
            "category",
            "logoUrl",
            "sourcePackage",
            "connectUrl",
            "isListed",
            "hasMcpServers",
        ],
        &[],
    ),
    (
        "MarketplaceAppDetail",
        &[
            "universalIdentifier",
            "id",
            "name",
            "sourceType",
            "sourcePackage",
            "latestAvailableVersion",
            "isListed",
            "description",
            "author",
            "category",
            "logoUrl",
            "websiteUrl",
            "connectUrl",
            "aboutDescription",
            "pricingDescription",
            "termsUrl",
            "emailSupport",
            "issueReportUrl",
            "screenshots",
            "galleryImages",
            "installCount",
            "defaultRoleUniversalIdentifier",
            "roles",
            "objects",
            "requestedCapabilities",
            "requestedIframeMediaPermissions",
            "billsCredits",
            "content",
            "manifest",
        ],
        &[],
    ),
    (
        "McpServer",
        &[
            "id",
            "name",
            "label",
            "url",
            "connectionProviderId",
            "signInScope",
            "isActive",
            "tools",
            "toolsSyncedAt",
            "toolsSyncError",
            "applicationId",
            "createdAt",
            "updatedAt",
        ],
        &[("tools", "McpServerTool")],
    ),
    (
        "McpServerTool",
        &["name", "description", "inputSchema", "annotations"],
        &[],
    ),
    (
        "MessageChannel",
        &[
            "id",
            "visibility",
            "handle",
            "displayName",
            "type",
            "participantHandleFieldUniversalIdentifier",
            "isContactAutoCreationEnabled",
            "contactAutoCreationPolicy",
            "messageFolderImportPolicy",
            "excludeNonProfessionalEmails",
            "excludeGroupEmails",
            "pendingGroupEmailsAction",
            "isSyncEnabled",
            "syncedAt",
            "syncStatus",
            "syncStage",
            "syncStageStartedAt",
            "throttleFailureCount",
            "throttleRetryAfter",
            "connectedAccountId",
            "messagingProviderUniversalIdentifier",
            "createdAt",
            "updatedAt",
            "importProgress",
            "connectedAccount",
        ],
        &[],
    ),
    (
        "MessageFolder",
        &[
            "id",
            "name",
            "isSentFolder",
            "isSynced",
            "parentFolderId",
            "externalId",
            "pendingSyncAction",
            "messageChannelId",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "MessageSuppression",
        &[
            "id",
            "createdAt",
            "emailAddress",
            "reason",
            "source",
            "unsubscribeTopicId",
        ],
        &[],
    ),
    ("MessageSuppressionList", &["records", "totalCount"], &[]),
    (
        "MetadataTranslation",
        &[
            "metadataName",
            "recordId",
            "objectMetadataId",
            "property",
            "locale",
            "sourceValue",
            "canonicalValue",
            "value",
            "provenance",
        ],
        &[],
    ),
    (
        "ObjectRecordCount",
        &["objectNamePlural", "totalCount"],
        &[],
    ),
    (
        "OnboardingStepNavigation",
        &["onboardingStatus", "previousOnboardingStatus"],
        &[],
    ),
    ("OnboardingStepSuccess", &["success"], &[]),
    (
        "PlaceDetailsResult",
        &["street", "state", "postcode", "city", "country", "location"],
        &[],
    ),
    (
        "PreviewMessageCampaignSendOutputDTO",
        &["audience", "blockers"],
        &[],
    ),
    (
        "PublicApplicationRegistration",
        &[
            "id",
            "name",
            "logoUrl",
            "websiteUrl",
            "oAuthScopes",
            "isVerified",
            "isClaimingVerifiedClientName",
        ],
        &[],
    ),
    (
        "PublicCalendarChannel",
        &[
            "id",
            "handle",
            "visibility",
            "connectedAccountId",
            "connectedAccount",
        ],
        &[],
    ),
    (
        "PublicDomain",
        &["id", "domain", "isValidated", "applicationId", "createdAt"],
        &[],
    ),
    (
        "PublicWorkspaceData",
        &[
            "id",
            "authProviders",
            "authBypassProviders",
            "logo",
            "displayName",
            "workspaceUrls",
        ],
        &[],
    ),
    (
        "PublicWorkspaceDataSummary",
        &["id", "logo", "displayName"],
        &[],
    ),
    (
        "RecordExport",
        &["id", "filename", "progress", "errorMessage", "downloadPath"],
        &[],
    ),
    (
        "RecordPermissionsDTO",
        &["canRead", "canUpdate", "canDelete", "canSoftDelete"],
        &[],
    ),
    (
        "RecordPermissionsResult",
        &["objectMetadataId", "recordId", "permissions"],
        &[("permissions", "RecordPermissionsDTO")],
    ),
    (
        "RecordSharingDTO",
        &[
            "isShareable",
            "isPrivate",
            "canManageSharing",
            "permissions",
            "hasManagedGeneralAccess",
            "roles",
            "shares",
        ],
        &[],
    ),
    (
        "RelatedRecordPath",
        &[
            "id",
            "objectMetadataId",
            "firstFieldMetadataId",
            "secondFieldMetadataId",
            "thirdFieldMetadataId",
            "isInherent",
        ],
        &[],
    ),
    ("ResendEmailVerificationToken", &["success"], &[]),
    ("RotateClientSecret", &["clientSecret"], &[]),
    (
        "RunAgentResult",
        &["threadId", "runId", "status", "result", "error", "success"],
        &[],
    ),
    ("SdkClientChecksums", &["core", "metadata"], &[]),
    (
        "SendAppChannelMessageOutput",
        &["messageId", "messageThreadId"],
        &[],
    ),
    (
        "SendChatMessageResult",
        &[
            "messageId",
            "queued",
            "streamId",
            "mentionedParticipantWorkspaceMemberIds",
            "recipientParticipantWorkspaceMemberIds",
        ],
        &[],
    ),
    (
        "SendEmailOutput",
        &["success", "error", "messageThreadId"],
        &[],
    ),
    ("SendEmailViaDomainOutput", &["messageId"], &[]),
    ("SendInboxMessageResult", &["threadId"], &[]),
    ("SendInvitations", &["success", "errors", "result"], &[]),
    (
        "SendMessageCampaignOutputDTO",
        &["campaignId", "queuedCount", "audience"],
        &[],
    ),
    ("SetupSso", &["id", "type", "issuer", "name", "status"], &[]),
    ("SignUp", &["loginToken", "workspace"], &[]),
    (
        "Skill",
        &[
            "id",
            "name",
            "label",
            "icon",
            "description",
            "content",
            "isSystem",
            "isActive",
            "applicationId",
            "createdAt",
            "updatedAt",
            "isCustom",
        ],
        &[],
    ),
    ("StartWorkspaceSetupChatResult", &["outcome", "thread"], &[]),
    ("StopImpersonation", &["canRestoreImpersonatorSession"], &[]),
    (
        "SubdomainAvailabilityDTO",
        &[
            "isValid",
            "available",
            "suggestedSubdomain",
            "suggestedSubdomains",
        ],
        &[],
    ),
    (
        "TimelineActivityType",
        &[
            "id",
            "universalIdentifier",
            "name",
            "label",
            "emit",
            "action",
            "icon",
            "frontComponentUniversalIdentifier",
            "objectUniversalIdentifier",
            "replacesTimelineActivityTypeUniversalIdentifier",
            "isActive",
            "applicationId",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "ToolIndexEntry",
        &[
            "name",
            "label",
            "description",
            "category",
            "objectName",
            "icon",
            "widgetName",
            "frontComponentId",
            "inputSchema",
        ],
        &[],
    ),
    ("TransientToken", &["transientToken"], &[]),
    ("TriggerAddPeopleToMessageListJobResult", &["jobId"], &[]),
    ("TriggerInstallApplicationJobResult", &["jobId"], &[]),
    ("TriggerInstallApplicationResult", &["jobId"], &[]),
    ("TriggerUninstallApplicationJobResult", &["jobId"], &[]),
    ("TriggerUninstallApplicationResult", &["jobId"], &[]),
    ("TriggerUpgradeApplicationResult", &["jobId"], &[]),
    (
        "TwoFactorAuthenticationBackupCodeStatus",
        &["remainingBackupCodeCount"],
        &[],
    ),
    ("TwoFactorAuthenticationBackupCodes", &["backupCodes"], &[]),
    (
        "TwoFactorAuthenticationRecoveryCode",
        &["recoveryCode", "expiresAt"],
        &[],
    ),
    (
        "TwoFactorAuthenticationRecoveryCodeRedemption",
        &[
            "tokens",
            "provisioningUri",
            "isTwoFactorAuthenticationReset",
        ],
        &[],
    ),
    (
        "TwoFactorAuthenticationRecoveryStatus",
        &[
            "hasVerifiedTwoFactorAuthenticationMethod",
            "isAwaitingRecoveryEnrollment",
            "pendingRecoveryCodeExpiresAt",
        ],
        &[],
    ),
    (
        "UnsubscribeTopic",
        &[
            "id",
            "createdAt",
            "updatedAt",
            "name",
            "description",
            "visibility",
        ],
        &[],
    ),
    (
        "UsageAnalytics",
        &[
            "usageByUser",
            "usageByOperationType",
            "usageByApplication",
            "usageByModel",
            "timeSeries",
            "periodStart",
            "periodEnd",
            "userDailyUsage",
        ],
        &[],
    ),
    (
        "UsageLimit",
        &[
            "id",
            "resourceType",
            "operationType",
            "spenderType",
            "spenderId",
            "limitKind",
            "periodCount",
            "periodUnit",
            "unit",
            "limitValue",
            "burstValue",
            "createdAt",
            "updatedAt",
        ],
        &[],
    ),
    (
        "UsageQuotaDefinitions",
        &[
            "definitions",
            "isIntraWorkspaceLimitEntitled",
            "hasAllowancePeriod",
        ],
        &[],
    ),
    (
        "UsageQuotaScopeConsumption",
        &["consumedValue", "periodStart", "periodEnd"],
        &[],
    ),
    (
        "UsageQuotaWithConsumption",
        &[
            "id",
            "resourceType",
            "operationType",
            "spenderType",
            "spenderId",
            "spenderLabel",
            "periodUnit",
            "unit",
            "limitValue",
            "isEnforced",
            "consumedValue",
            "remainingValue",
            "periodStart",
            "periodEnd",
        ],
        &[],
    ),
    (
        "ValidatePasswordResetToken",
        &["id", "email", "hasPassword"],
        &[],
    ),
    (
        "VerifyEmailAndGetLoginToken",
        &["loginToken", "workspaceUrls"],
        &[],
    ),
    (
        "VerifyTwoFactorAuthenticationMethod",
        &["success", "backupCodes"],
        &[],
    ),
    (
        "WorkspaceAiStats",
        &["conversationsCount", "skillsCount", "toolsCount"],
        &[],
    ),
    (
        "WorkspaceCompanyEnrichmentResult",
        &[
            "outcome",
            "enrichment",
            "personOutcome",
            "personEnrichment",
            "isBookCallOnboardingStepPending",
        ],
        &[],
    ),
    (
        "WorkspaceCreationDefaultsDTO",
        &["displayName", "subdomain"],
        &[],
    ),
    (
        "WorkspaceFromInviteHash",
        &["id", "displayName", "logo", "allowImpersonation"],
        &[],
    ),
    (
        "WorkspaceInvitation",
        &["id", "email", "roleId", "expiresAt"],
        &[],
    ),
    ("WorkspaceInviteHashValid", &["isValid"], &[]),
    (
        "WorkspaceMemberApplicationVariables",
        &["userWorkspaceId", "workspaceMemberId", "variables"],
        &[],
    ),
    (
        "WorkspaceMigration",
        &["applicationUniversalIdentifier", "actions"],
        &[],
    ),
    (
        "AccessGroupPropagationProgress",
        &["isInProgress", "remainingRecordCount", "totalRecordCount"],
        &[
            ("isInProgress", "Boolean"),
            ("remainingRecordCount", "Int"),
            ("totalRecordCount", "Int"),
        ],
    ),
    (
        "FieldConnection",
        &["edges", "pageInfo"],
        &[("edges", "FieldEdge"), ("pageInfo", "PageInfo")],
    ),
    (
        "ValidationRule",
        &[
            "description",
            "errorFieldMetadataId",
            "expression",
            "icon",
            "id",
            "isActive",
            "message",
            "name",
            "objectMetadataId",
        ],
        &[
            ("description", "String"),
            ("errorFieldMetadataId", "UUID"),
            ("expression", "String"),
            ("icon", "String"),
            ("id", "UUID"),
            ("isActive", "Boolean"),
            ("message", "String"),
            ("name", "String"),
            ("objectMetadataId", "UUID"),
        ],
    ),
];

type UnionMember = (&'static str, &'static [&'static str]);
type UnionEntry = (&'static str, &'static [UnionMember]);

const UNION_REGISTRY: &[UnionEntry] = &[
    (
        "CommandMenuItemPayload",
        &[
            ("PathCommandMenuItemPayload", &["path"]),
            (
                "ObjectMetadataCommandMenuItemPayload",
                &["objectMetadataItemId"],
            ),
        ],
    ),
    (
        "PageLayoutWidgetPosition",
        &[
            (
                "PageLayoutWidgetGridPosition",
                &["column", "columnSpan", "layoutMode", "row", "rowSpan"],
            ),
            (
                "PageLayoutWidgetVerticalListPosition",
                &["heightBehavior", "index", "layoutMode"],
            ),
            ("PageLayoutWidgetCanvasPosition", &["layoutMode"]),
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
                "StandaloneRichTextConfiguration",
                &["body", "configurationType"],
            ),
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
            ("IframeConfiguration", &["configurationType", "url"]),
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
            (
                "FrontComponentConfiguration",
                &[
                    "configurationType",
                    "frontComponentId",
                    "headerCommandMenuItemUniversalIdentifiers",
                ],
            ),
            ("EmailsConfiguration", &["configurationType"]),
            ("EmailThreadConfiguration", &["configurationType"]),
            ("CallRecordingSummaryConfiguration", &["configurationType"]),
            (
                "CallRecordingTranscriptConfiguration",
                &["configurationType"],
            ),
            ("ChatThreadsConfiguration", &["configurationType"]),
            ("ChatConfiguration", &["configurationType"]),
            ("MessageCampaignBodyConfiguration", &["configurationType"]),
            (
                "MessageCampaignDetailsConfiguration",
                &["configurationType"],
            ),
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
            (
                "FormFieldConfiguration",
                &["configurationType", "fieldMetadataId"],
            ),
            ("FilesConfiguration", &["configurationType"]),
            ("NotesConfiguration", &["configurationType"]),
            ("TasksConfiguration", &["configurationType"]),
            ("TimelineConfiguration", &["configurationType"]),
            ("ViewConfiguration", &["configurationType"]),
            (
                "RecordTableConfiguration",
                &["configurationType", "isUIEditable", "recordLimit", "viewId"],
            ),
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
    ("CommandMenuItem", "payload", "CommandMenuItemPayload"),
    (
        "ConnectedAccountPublicDTO",
        "connectionParameters",
        "PublicImapSmtpCaldavConnectionParameters",
    ),
    ("DeletedWorkspaceMember", "name", "FullName!"),
    ("EnqueueJobsResult", "jobs", "[EnqueuedJob!]!"),
    ("EventLogQueryResult", "pageInfo", "EventLogPageInfo!"),
    ("EventSubscription", "metadataEvents", "[MetadataEvent!]!"),
    (
        "EventSubscription",
        "objectRecordEventsWithQueryIds",
        "[ObjectRecordEventWithQueryIds!]!",
    ),
    ("Field", "morphRelations", "[Relation!]"),
    ("Field", "object", "Object"),
    ("Field", "relation", "Relation"),
    ("FieldConnection", "edges", "[FieldEdge!]!"),
    ("FieldConnection", "pageInfo", "PageInfo!"),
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
    ("McpServer", "tools", "[McpServerTool!]!"),
    (
        "MetadataEvent",
        "properties",
        "ObjectRecordEventProperties!",
    ),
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
        "ObjectRecordEvent",
        "properties",
        "ObjectRecordEventProperties!",
    ),
    (
        "ObjectRecordEventWithQueryIds",
        "objectRecordEvent",
        "ObjectRecordEvent!",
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
    ("PageLayoutWidget", "configuration", "WidgetConfiguration!"),
    ("PageLayoutWidget", "position", "PageLayoutWidgetPosition"),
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
    (
        "RecordPermissionsResult",
        "permissions",
        "RecordPermissionsDTO!",
    ),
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
        "RowLevelPermissionPredicate",
        "operand",
        "RowLevelPermissionPredicateOperand!",
    ),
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
    (
        "UpsertRowLevelPermissionRulesResult",
        "predicateGroups",
        "[RowLevelPermissionPredicateGroup!]!",
    ),
    (
        "UpsertRowLevelPermissionRulesResult",
        "predicates",
        "[RowLevelPermissionPredicate!]!",
    ),
    (
        "UpsertRowLevelPermissionRulesResult",
        "rules",
        "[RowLevelPermissionRule!]!",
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
    ("Webhook", "role", "Role"),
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
    ("EnqueuedJob", "jobId", "String!"),
    ("EnqueuedJob", "sizeBytes", "Int!"),
    ("EventLogPageInfo", "endCursor", "String"),
    ("EventLogPageInfo", "hasNextPage", "Boolean!"),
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
    (
        "MarketplaceAppRoleFieldPermission",
        "canReadFieldValue",
        "Boolean",
    ),
    (
        "MarketplaceAppRoleFieldPermission",
        "canUpdateFieldValue",
        "Boolean",
    ),
    (
        "MarketplaceAppRoleFieldPermission",
        "fieldUniversalIdentifier",
        "String!",
    ),
    (
        "MarketplaceAppRoleFieldPermission",
        "objectUniversalIdentifier",
        "String!",
    ),
    (
        "MarketplaceAppRoleFieldPermission",
        "universalIdentifier",
        "String!",
    ),
    (
        "MarketplaceAppRoleObjectPermission",
        "canDestroyObjectRecords",
        "Boolean",
    ),
    (
        "MarketplaceAppRoleObjectPermission",
        "canReadObjectRecords",
        "Boolean",
    ),
    (
        "MarketplaceAppRoleObjectPermission",
        "canSoftDeleteObjectRecords",
        "Boolean",
    ),
    (
        "MarketplaceAppRoleObjectPermission",
        "canUpdateObjectRecords",
        "Boolean",
    ),
    (
        "MarketplaceAppRoleObjectPermission",
        "objectUniversalIdentifier",
        "String!",
    ),
    (
        "MarketplaceAppRoleObjectPermission",
        "universalIdentifier",
        "String!",
    ),
    ("MetadataEvent", "metadataName", "String!"),
    ("MetadataEvent", "recordId", "String!"),
    ("MetadataEvent", "type", "MetadataEventAction!"),
    ("MetadataEvent", "updatedCollectionHash", "String"),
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
    ("McpServerTool", "annotations", "JSON"),
    ("McpServerTool", "description", "String"),
    ("McpServerTool", "inputSchema", "JSON!"),
    ("McpServerTool", "name", "String!"),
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
    ("ObjectRecordCount", "objectNamePlural", "String!"),
    ("ObjectRecordCount", "totalCount", "Int!"),
    ("ObjectRecordEvent", "action", "DatabaseEventAction!"),
    ("ObjectRecordEvent", "objectNameSingular", "String!"),
    ("ObjectRecordEvent", "recordId", "String!"),
    ("ObjectRecordEvent", "userId", "String"),
    ("ObjectRecordEvent", "workspaceMemberId", "String"),
    ("ObjectRecordEventProperties", "after", "JSON"),
    ("ObjectRecordEventProperties", "before", "JSON"),
    ("ObjectRecordEventProperties", "diff", "JSON"),
    ("ObjectRecordEventProperties", "updatedFields", "[String!]"),
    ("ObjectRecordEventWithQueryIds", "queryIds", "[String!]!"),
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
    ("PermissionFlag", "applicationId", "UUID!"),
    ("PermissionFlag", "createdAt", "DateTime!"),
    ("PermissionFlag", "description", "String"),
    ("PermissionFlag", "icon", "String"),
    ("PermissionFlag", "id", "UUID!"),
    ("PermissionFlag", "key", "String!"),
    ("PermissionFlag", "label", "String!"),
    ("PermissionFlag", "permissionType", "String!"),
    ("PermissionFlag", "universalIdentifier", "UUID!"),
    ("PermissionFlag", "updatedAt", "DateTime!"),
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
    ("RecordPermissionsDTO", "canDelete", "Boolean!"),
    ("RecordPermissionsDTO", "canRead", "Boolean!"),
    ("RecordPermissionsDTO", "canSoftDelete", "Boolean!"),
    ("RecordPermissionsDTO", "canUpdate", "Boolean!"),
    ("RecordPermissionsResult", "objectMetadataId", "UUID!"),
    ("RecordPermissionsResult", "recordId", "UUID!"),
    ("RichTextBody", "blocknote", "String"),
    ("RichTextBody", "markdown", "String"),
    ("RichTextBody", "tiptap", "String"),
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
    ("ViewField", "aggregateOperation", "AggregateOperations"),
    ("ViewField", "applicationId", "UUID!"),
    ("ViewField", "createdAt", "DateTime!"),
    ("ViewField", "deletedAt", "DateTime"),
    ("ViewField", "fieldMetadataId", "UUID!"),
    ("ViewField", "id", "UUID!"),
    ("ViewField", "isActive", "Boolean!"),
    ("ViewField", "isCanonical", "Boolean!"),
    ("ViewField", "isOverridden", "Boolean"),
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
    ("Webhook", "applicationId", "UUID!"),
    ("Webhook", "createdAt", "DateTime!"),
    ("Webhook", "deletedAt", "DateTime"),
    ("Webhook", "description", "String"),
    ("Webhook", "id", "UUID!"),
    ("Webhook", "operations", "[String!]!"),
    ("Webhook", "secret", "String!"),
    ("Webhook", "targetUrl", "String!"),
    ("Webhook", "updatedAt", "DateTime!"),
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
    ("ValidationRule", "description", "String"),
    ("ValidationRule", "errorFieldMetadataId", "UUID"),
    ("ValidationRule", "expression", "String!"),
    ("ValidationRule", "icon", "String"),
    ("ValidationRule", "id", "UUID!"),
    ("ValidationRule", "isActive", "Boolean!"),
    ("ValidationRule", "message", "String!"),
    ("ValidationRule", "name", "String!"),
    ("ValidationRule", "objectMetadataId", "UUID!"),
    ("AccessGroupPropagationProgress", "isInProgress", "Boolean!"),
    (
        "AccessGroupPropagationProgress",
        "remainingRecordCount",
        "Int!",
    ),
    ("AccessGroupPropagationProgress", "totalRecordCount", "Int!"),
];
// rows: 594

const ROOT_FIELDS: &[(&str, &str)] = &[
    ("objects", "ObjectConnection"),
    ("getPageLayouts", "PageLayout"),
    ("findManyApplications", "Application"),
    ("myConnectedAccounts", "ConnectedAccountPublicDTO"),
    ("frontComponents", "FrontComponent"),
    ("findManyLogicFunctions", "LogicFunction"),
    ("navigationMenuItems", "NavigationMenuItem"),
    ("commandMenuItems", "CommandMenuItem"),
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
    ("agentChatChannelRoles", "AgentChatChannelRole"),
    ("agentChatChannelSummaries", "AgentChatChannelSummary"),
    ("agentChatChannelThreadIds", "AgentChatChannelThreadIds"),
    ("agentChatChannels", "AgentChatChannel"),
    ("agentChatOpenThreadsSummary", "AgentChatOpenThreadsSummary"),
    ("agentRunInsights", "AgentRunInsights"),
    ("agentRunSummaries", "AgentRunSummary"),
    ("agentRuns", "AgentRun"),
    ("aiChatUsage", "AiChatUsage"),
    ("aiChatUserCreditsUsage", "AiChatUserCreditsUsage"),
    ("apiKey", "ApiKey"),
    ("apiKeys", "ApiKey"),
    ("appConnection", "AppConnection"),
    ("appConnections", "AppConnection"),
    ("appKeyValue", "AppKeyValue"),
    ("appMessageChannels", "MessageChannel"),
    ("appMessageFolders", "MessageFolder"),
    (
        "applicationConnectedAccounts",
        "ApplicationConnectedAccountDTO",
    ),
    (
        "applicationConnectionProviders",
        "ApplicationConnectionProvider",
    ),
    ("applicationCoreGraphqlSchema", "String"),
    ("applicationRegistrationTarballUrl", "String"),
    ("applicationSdkClientChecksums", "SdkClientChecksums"),
    ("billingPartnerCode", "BillingPartnerCode"),
    ("billingPlans", "BillingPlan"),
    ("billingPortalSession", "BillingSession"),
    ("calendarChannels", "PublicCalendarChannel"),
    ("callRecordingIdForCalendarEvent", "UUID"),
    ("chatMessages", "AgentMessage"),
    ("chatStreamCatchupChunks", "ChatStreamCatchupChunks"),
    ("chatThread", "AgentChatThread"),
    (
        "checkWorkspaceInviteHashIsValid",
        "WorkspaceInviteHashValid",
    ),
    (
        "checkWorkspaceSubdomainAvailability",
        "SubdomainAvailabilityDTO",
    ),
    (
        "currentUserApplicationAuthorizations",
        "ApplicationAuthorization",
    ),
    ("enterpriseCheckoutSession", "String"),
    ("enterprisePortalSession", "String"),
    (
        "enterpriseSubscriptionStatus",
        "EnterpriseSubscriptionStatusDTO",
    ),
    ("eventLogs", "EventLogQueryResult"),
    ("exportApplication", "ApplicationExport"),
    (
        "findApplicationRegistrationByClientId",
        "PublicApplicationRegistration",
    ),
    (
        "findApplicationRegistrationByUniversalIdentifier",
        "ApplicationRegistration",
    ),
    (
        "findApplicationRegistrationMonitoring",
        "ApplicationMonitoring",
    ),
    (
        "findApplicationRegistrationStats",
        "ApplicationRegistrationStats",
    ),
    (
        "findApplicationRegistrationVariables",
        "ApplicationRegistrationVariable",
    ),
    (
        "findClaimableApplicationRegistration",
        "ClaimableApplicationRegistration",
    ),
    ("findInstallApplicationJobStatus", "JobStatus"),
    ("findManyAgents", "Agent"),
    (
        "findManyApplicationRegistrations",
        "ApplicationRegistration",
    ),
    ("findManyMarketplaceApps", "MarketplaceApp"),
    ("findManyPublicDomains", "PublicDomain"),
    ("findMarketplaceAppDetail", "MarketplaceAppDetail"),
    ("findOneAgent", "Agent"),
    ("findOneApplication", "Application"),
    ("findOneApplicationRegistration", "ApplicationRegistration"),
    ("findOneLogicFunction", "LogicFunction"),
    ("findUninstallApplicationJobStatus", "JobStatus"),
    ("findUpgradeApplicationJobStatus", "JobStatus"),
    ("findWorkspaceAiStats", "WorkspaceAiStats"),
    ("findWorkspaceFromInviteHash", "WorkspaceFromInviteHash"),
    ("findWorkspaceInvitations", "WorkspaceInvitation"),
    ("frontComponent", "FrontComponent"),
    ("getAddressDetails", "PlaceDetailsResult"),
    ("getAiSystemPromptPreview", "AiSystemPromptPreview"),
    ("getApiKeyRoles", "Role"),
    ("getApprovedAccessDomains", "ApprovedAccessDomain"),
    ("getAutoCompleteAddress", "AutocompleteResult"),
    ("getAvailablePackages", "JSON"),
    (
        "getConnectedImapSmtpCaldavAccount",
        "ConnectedImapSmtpCaldavAccount",
    ),
    ("getEmailingDomains", "EmailingDomain"),
    ("getInviteSuggestions", "InviteSuggestion"),
    ("getJobs", "JobStatus"),
    ("getLogicFunctionSourceCode", "String"),
    ("getPublicWorkspaceDataByDomain", "PublicWorkspaceData"),
    ("getPublicWorkspaceDataById", "PublicWorkspaceDataSummary"),
    ("getResourceCreditUsage", "BillingResourceCreditUsage"),
    ("getRoles", "Role"),
    ("getSSOIdentityProviders", "FindAvailableSSOIDP"),
    ("getToolIndex", "ToolIndexEntry"),
    ("getToolInputSchema", "JSON"),
    ("getUsageAnalytics", "UsageAnalytics"),
    (
        "getWorkspaceCreationDefaults",
        "WorkspaceCreationDefaultsDTO",
    ),
    ("gettingStartedProgress", "GettingStartedProgress"),
    (
        "gettingStartedWorkflowPreviews",
        "GettingStartedWorkflowPreview",
    ),
    ("githubClaimAuthorizationUrl", "String"),
    ("getPermissionFlags", "PermissionFlag"),
    ("getRoles", "Role"),
    ("isApplicationStopped", "Boolean"),
    ("listPlans", "BillingPlan"),
    ("mcpServer", "McpServer"),
    ("mcpServers", "McpServer"),
    ("messageSuppressions", "MessageSuppressionList"),
    ("metadataTranslations", "MetadataTranslation"),
    ("mostlyEmptyFieldMetadataIds", "UUID"),
    ("myApplicationPreferences", "ApplicationPreferences"),
    ("myCalendarChannels", "CalendarChannel"),
    ("myMessageChannels", "MessageChannel"),
    ("myMessageFolders", "MessageFolder"),
    (
        "myUserApplicationVariables",
        "WorkspaceMemberApplicationVariables",
    ),
    ("objectRecordCounts", "ObjectRecordCount"),
    (
        "previewMessageCampaignAudience",
        "CampaignAudiencePreviewDTO",
    ),
    (
        "previewMessageCampaignSend",
        "PreviewMessageCampaignSendOutputDTO",
    ),
    ("publicMarketplaceAppDetail", "MarketplaceAppDetail"),
    ("publicMarketplaceApps", "MarketplaceApp"),
    ("recordPermissions", "RecordPermissionsResult"),
    ("recordSharing", "RecordSharingDTO"),
    ("relatedRecordPaths", "RelatedRecordPath"),
    ("skill", "Skill"),
    ("skills", "Skill"),
    ("timelineActivityTypes", "TimelineActivityType"),
    (
        "twoFactorAuthenticationBackupCodeStatus",
        "TwoFactorAuthenticationBackupCodeStatus",
    ),
    (
        "twoFactorAuthenticationRecoveryStatus",
        "TwoFactorAuthenticationRecoveryStatus",
    ),
    ("unsubscribeTopics", "UnsubscribeTopic"),
    (
        "upsertRowLevelPermissionRules",
        "UpsertRowLevelPermissionRulesResult",
    ),
    ("usageLimits", "UsageLimit"),
    ("usageQuotaDefinitions", "UsageQuotaDefinitions"),
    ("usageQuotaScopeConsumption", "UsageQuotaScopeConsumption"),
    ("usageQuotasWithConsumption", "UsageQuotaWithConsumption"),
    ("validatePasswordResetToken", "ValidatePasswordResetToken"),
    ("webhooks", "Webhook"),
    (
        "workspaceApplicationAuthorizations",
        "ApplicationAuthorization",
    ),
    (
        "workspaceApplicationConnectedMemberCounts",
        "ApplicationConnectedMemberCount",
    ),
    ("activateSkill", "Skill"),
    ("activateWorkspace", "Workspace"),
    ("addAgentChatMessageReaction", "AgentMessageReactionSummary"),
    ("approveApplicationIframeMediaPermissions", "Application"),
    ("archiveInboxThread", "Boolean"),
    ("assignAgentChatThread", "Boolean"),
    ("assignRoleToAgent", "Boolean"),
    ("assignRoleToApiKey", "Boolean"),
    ("attachRecordToInboxThread", "Boolean"),
    ("authorizeApp", "AuthorizeApp"),
    ("cancelMessageCampaign", "CancelMessageCampaignOutputDTO"),
    ("cancelSwitchBillingInterval", "BillingUpdate"),
    ("cancelSwitchBillingPlan", "BillingUpdate"),
    ("cancelSwitchResourceCreditPrice", "BillingUpdate"),
    ("checkCustomDomainValidRecords", "DomainValidRecords"),
    ("checkPublicDomainValidRecords", "DomainValidRecords"),
    ("checkoutSession", "BillingSession"),
    (
        "claimApplicationRegistrationOwnership",
        "ApplicationRegistration",
    ),
    ("completeAppTarballUpload", "ApplicationRegistration"),
    (
        "completeApplicationFileUploads",
        "CompleteApplicationFileUploadsResult",
    ),
    ("completeBookCallOnboardingStep", "OnboardingStepSuccess"),
    ("completeFileUpload", "FileWithSignedUrl"),
    ("completeNewWorkspaceLogoUpload", "FileWithSignedUrl"),
    ("completeWorkspaceLogoUpload", "FileWithSignedUrl"),
    (
        "completeWorkspaceMemberProfilePictureUpload",
        "FileWithSignedUrl",
    ),
    ("connectApplicationWithApiKey", "UUID"),
    ("createAgentChatChannel", "AgentChatChannel"),
    ("createApiKey", "ApiKey"),
    ("createAppMessageChannel", "MessageChannel"),
    (
        "createApplicationFileUploads",
        "CreateApplicationFileUploadsResult",
    ),
    (
        "createApplicationRegistration",
        "CreateApplicationRegistration",
    ),
    ("createApprovedAccessDomain", "ApprovedAccessDomain"),
    (
        "createBillingPaymentMethodSetupIntent",
        "BillingPaymentIntent",
    ),
    ("createCalendarEvent", "CreateCalendarEventOutput"),
    ("createChatThread", "AgentChatThread"),
    ("createDevelopmentApplication", "DevelopmentApplication"),
    ("createEmailGroupChannel", "CreateEmailGroupChannelOutput"),
    ("createEmailingDomain", "EmailingDomain"),
    ("createFileUpload", "FileUploadTarget"),
    ("createFrontComponent", "FrontComponent"),
    ("createMcpServer", "McpServer"),
    ("createMessageSuppression", "MessageSuppression"),
    ("createNewWorkspaceLogoUpload", "FileUploadTarget"),
    ("createOIDCIdentityProvider", "SetupSso"),
    ("createObjectEvent", "Analytics"),
    ("createOneAgent", "Agent"),
    ("createOneLogicFunction", "LogicFunction"),
    ("createPublicDomain", "PublicDomain"),
    ("createRelatedRecordPath", "RelatedRecordPath"),
    ("createSAMLIdentityProvider", "SetupSso"),
    ("createSkill", "Skill"),
    ("createSubscriptionPaymentIntent", "BillingPaymentIntent"),
    ("createUnsubscribeTopic", "UnsubscribeTopic"),
    ("createUsageLimit", "UsageLimit"),
    ("deactivateSkill", "Skill"),
    ("deleteAgentChatChannel", "Boolean"),
    ("deleteAppKeyValue", "Boolean"),
    ("deleteAppMessageChannel", "MessageChannel"),
    ("deleteApplicationRegistration", "Boolean"),
    ("deleteApprovedAccessDomain", "Boolean"),
    ("deleteConnectedAccount", "ConnectedAccountPublicDTO"),
    ("deleteCurrentWorkspace", "Workspace"),
    ("deleteEmailGroupChannel", "MessageChannel"),
    ("deleteEmailingDomain", "Boolean"),
    ("deleteFrontComponent", "FrontComponent"),
    ("deleteMcpServer", "McpServer"),
    ("deleteMessageSuppression", "Boolean"),
    ("deleteOneAgent", "Agent"),
    ("deleteOneLogicFunction", "LogicFunction"),
    ("deletePublicDomain", "Boolean"),
    ("deleteQueuedChatMessage", "Boolean"),
    ("deleteRelatedRecordPath", "RelatedRecordPath"),
    ("deleteSSOIdentityProvider", "DeleteSso"),
    ("deleteSkill", "Skill"),
    (
        "deleteTwoFactorAuthenticationMethod",
        "DeleteTwoFactorAuthenticationMethod",
    ),
    ("deleteUnsubscribeTopic", "Boolean"),
    ("deleteUsageLimit", "Boolean"),
    ("deleteUser", "User"),
    ("deleteUserFromWorkspace", "UserWorkspace"),
    ("deleteWorkspaceInvitation", "String"),
    ("detachRecordFromInboxThread", "Boolean"),
    ("disconnectConnectedAccount", "ConnectedAccountPublicDTO"),
    ("duplicateDashboard", "DuplicatedDashboard"),
    ("duplicateMessageList", "DuplicatedMessageList"),
    ("editSSOIdentityProvider", "EditSso"),
    ("emailPasswordResetLink", "EmailPasswordResetLink"),
    ("endSubscriptionTrialPeriod", "BillingEndTrialPeriod"),
    ("enqueueJob", "EnqueueJobResult"),
    ("enqueueJobs", "EnqueueJobsResult"),
    ("enrichWorkspaceCompany", "WorkspaceCompanyEnrichmentResult"),
    ("executeOneLogicFunction", "LogicFunctionExecutionResult"),
    ("generate", "GenerateResult"),
    ("generateApiKeyToken", "ApiKeyToken"),
    (
        "generateFrontComponentApplicationTokenPair",
        "ApplicationTokenPair",
    ),
    ("generatePlaygroundToken", "AuthToken"),
    ("generateTransientToken", "TransientToken"),
    (
        "generateTwoFactorAuthenticationBackupCodes",
        "TwoFactorAuthenticationBackupCodes",
    ),
    (
        "generateTwoFactorAuthenticationRecoveryCode",
        "TwoFactorAuthenticationRecoveryCode",
    ),
    ("getAuthTokensFromLoginToken", "AuthTokens"),
    ("getAuthTokensFromOTP", "AuthTokens"),
    ("getAuthTokensFromSSOExchangeToken", "AuthTokens"),
    (
        "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
        "TwoFactorAuthenticationRecoveryCodeRedemption",
    ),
    ("getAuthorizationUrlForSSO", "GetAuthorizationUrlForSSO"),
    ("getLoginTokenFromCredentials", "LoginToken"),
    ("goBackToPreviousOnboardingStep", "OnboardingStepNavigation"),
    ("grantApplicationCapabilities", "ApplicationCapabilityGrant"),
    ("impersonate", "Impersonate"),
    ("ingestAppMessages", "IngestAppMessagesOutput"),
    (
        "initiateOTPProvisioning",
        "InitiateTwoFactorAuthenticationProvisioning",
    ),
    (
        "initiateOTPProvisioningForAuthenticatedUser",
        "InitiateTwoFactorAuthenticationProvisioning",
    ),
    ("installApplication", "Application"),
    ("installMarketplaceApp", "Boolean"),
    ("markAgentChatThreadAsDoneInChannel", "Boolean"),
    ("markAppChannelThreadAsRead", "Boolean"),
    ("moveAgentChatThreadToChannel", "Boolean"),
    ("openDirectMessage", "UUID"),
    ("prepareGettingStartedWorkflow", "GettingStartedWorkflow"),
    ("refreshEnterpriseValidityToken", "Boolean"),
    ("releaseEnterpriseServerBinding", "EnterpriseLicenseInfoDTO"),
    (
        "removeAgentChatMessageReaction",
        "AgentMessageReactionSummary",
    ),
    ("removeRecordShare", "RecordSharingDTO"),
    ("removeRoleFromAgent", "Boolean"),
    ("renewApplicationToken", "ApplicationTokenPair"),
    ("renewToken", "AuthTokens"),
    ("reopenAgentChatThreadInChannel", "Boolean"),
    ("reportAppConnectionAuthFailure", "Boolean"),
    (
        "resendEmailVerificationToken",
        "ResendEmailVerificationToken",
    ),
    ("resendWorkspaceInvitation", "SendInvitations"),
    ("resetAiChatAssistantProfile", "AiChatAssistantProfile"),
    ("resetPageLayoutTabToDefault", "PageLayoutTab"),
    ("resetPageLayoutToDefault", "PageLayout"),
    ("resetPageLayoutWidgetToDefault", "PageLayoutWidget"),
    ("resetTimelineActivityType", "TimelineActivityType"),
    ("retryChatMessage", "SendChatMessageResult"),
    ("revokeAllOtherUserSessions", "Int"),
    ("revokeApiKey", "ApiKey"),
    ("revokeApplicationAuthorization", "Boolean"),
    ("revokeTwoFactorAuthenticationRecoveryCode", "Boolean"),
    ("revokeUserSession", "Boolean"),
    ("revokeWorkspaceApplicationAuthorization", "Boolean"),
    (
        "rotateApplicationRegistrationClientSecret",
        "RotateClientSecret",
    ),
    ("runAgent", "RunAgentResult"),
    ("runApplicationHealthCheck", "ApplicationHealthCheckResult"),
    (
        "runMyApplicationHealthCheck",
        "ApplicationHealthCheckResult",
    ),
    (
        "saveImapSmtpCaldavAccount",
        "ImapSmtpCaldavConnectionSuccess",
    ),
    ("sendAppChannelMessage", "SendAppChannelMessageOutput"),
    ("sendChatMessage", "SendChatMessageResult"),
    ("sendEmail", "SendEmailOutput"),
    ("sendInboxMessage", "SendInboxMessageResult"),
    ("sendInvitations", "SendInvitations"),
    ("sendMessageCampaign", "SendMessageCampaignOutputDTO"),
    ("sendMessageCampaignTest", "SendEmailViaDomainOutput"),
    ("setAppKeyValue", "AppKeyValue"),
    ("setBillingPartnerCode", "BillingPartnerCode"),
    ("setEnterpriseKey", "EnterpriseLicenseInfoDTO"),
    ("setRecordPrivate", "RecordSharingDTO"),
    ("setRecordShare", "RecordSharingDTO"),
    ("setResourceCreditSubscriptionPrice", "BillingUpdate"),
    ("signOut", "Boolean"),
    ("signUp", "AvailableWorkspacesAndAccessTokens"),
    ("signUpInNewWorkspace", "SignUp"),
    ("signUpInWorkspace", "SignUp"),
    ("skipSyncEmailOnboardingStep", "OnboardingStepSuccess"),
    ("snoozeAgentChatThreadInChannel", "Boolean"),
    ("startChannelSync", "ChannelSyncSuccess"),
    ("startWorkspaceSetupChat", "StartWorkspaceSetupChatResult"),
    ("stopAgentChatStream", "Boolean"),
    ("stopGenerate", "Boolean"),
    ("stopImpersonation", "StopImpersonation"),
    ("switchBillingPlan", "BillingUpdate"),
    ("switchSubscriptionInterval", "BillingUpdate"),
    ("syncAppMessageFolders", "MessageFolder"),
    ("syncApplication", "WorkspaceMigration"),
    ("syncMarketplaceCatalog", "Boolean"),
    ("syncMcpServerTools", "McpServer"),
    (
        "transferApplicationRegistrationOwnership",
        "ApplicationRegistration",
    ),
    (
        "triggerAddPeopleToMessageListJob",
        "TriggerAddPeopleToMessageListJobResult",
    ),
    (
        "triggerInstallApplication",
        "TriggerInstallApplicationResult",
    ),
    (
        "triggerInstallApplicationJob",
        "TriggerInstallApplicationJobResult",
    ),
    (
        "triggerUninstallApplication",
        "TriggerUninstallApplicationResult",
    ),
    (
        "triggerUninstallApplicationJob",
        "TriggerUninstallApplicationJobResult",
    ),
    (
        "triggerUpgradeApplication",
        "TriggerUpgradeApplicationResult",
    ),
    ("uninstallApplication", "Boolean"),
    ("updateAgentChatChannel", "AgentChatChannel"),
    (
        "updateAgentChatThreadInboxState",
        "AgentChatThreadParticipant",
    ),
    ("updateApiKey", "ApiKey"),
    ("updateAppMessageChannel", "MessageChannel"),
    ("updateApplication", "Application"),
    ("updateApplicationRegistration", "ApplicationRegistration"),
    (
        "updateApplicationRegistrationVariable",
        "ApplicationRegistrationVariable",
    ),
    ("updateCalendarChannel", "CalendarChannel"),
    ("updateEmailGroupChannel", "MessageChannel"),
    ("updateFocusedTab", "Boolean"),
    ("updateFrontComponent", "FrontComponent"),
    ("updateGettingStarted", "GettingStartedProgress"),
    ("updateInboxNotificationSettings", "UserWorkspace"),
    ("updateLabPublicFeatureFlag", "FeatureFlag"),
    ("updateMcpServer", "McpServer"),
    ("updateMessageChannel", "MessageChannel"),
    ("updateMessageFolder", "MessageFolder"),
    ("updateMessageFolders", "MessageFolder"),
    ("updateMyUserApplicationVariable", "Boolean"),
    ("updateOneAgent", "Agent"),
    ("updateOneApplicationVariable", "Boolean"),
    ("updateOneLogicFunction", "Boolean"),
    ("updatePasswordViaResetToken", "InvalidatePassword"),
    ("updateSkill", "Skill"),
    ("updateTimelineActivityType", "TimelineActivityType"),
    ("updateUnsubscribeTopic", "UnsubscribeTopic"),
    ("updateUsageLimit", "UsageLimit"),
    ("updateUserCreditsFallback", "BillingCustomer"),
    ("updateUserEmail", "Boolean"),
    ("updateWorkspace", "Workspace"),
    ("updateWorkspaceAllowedEmbeddingOrigins", "Workspace"),
    ("updateWorkspaceIframeMediaPermissions", "Workspace"),
    ("uploadAppTarball", "ApplicationRegistration"),
    ("uploadApplicationFile", "File"),
    (
        "uploadFilesFieldFileByUniversalIdentifier",
        "FileWithSignedUrl",
    ),
    ("uploadNewWorkspaceLogo", "FileWithSignedUrl"),
    ("uploadWorkspaceLogo", "FileWithSignedUrl"),
    ("uploadWorkspaceMemberProfilePicture", "FileWithSignedUrl"),
    ("upsertFieldsWidget", "View"),
    ("upsertViewWidget", "View"),
    ("upsertWebPushSubscription", "Boolean"),
    ("validateApprovedAccessDomain", "ApprovedAccessDomain"),
    ("verifyEmailAndGetLoginToken", "VerifyEmailAndGetLoginToken"),
    (
        "verifyEmailAndGetWorkspaceAgnosticToken",
        "AvailableWorkspacesAndAccessTokens",
    ),
    ("verifyEmailingDomain", "EmailingDomain"),
    (
        "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
        "VerifyTwoFactorAuthenticationMethod",
    ),
    ("eventLogsLive", "EventLogRecord"),
    ("exportRecords", "RecordExport"),
    ("logicFunctionLogs", "LogicFunctionLogs"),
    ("onAgentChatEvent", "AgentChatEvent"),
    ("onEventSubscription", "EventSubscription"),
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
    ("webhooks", "[Webhook!]!"),
    ("getPermissionFlags", "[PermissionFlag!]!"),
    (
        "upsertRowLevelPermissionRules",
        "UpsertRowLevelPermissionRulesResult!",
    ),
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
    ("commandMenuItems", "[CommandMenuItem!]!"),
    ("barChartData", "BarChartData!"),
    ("pieChartData", "PieChartData!"),
    ("lineChartData", "LineChartData!"),
    ("agentChatChannelRoles", "[AgentChatChannelRole!]!"),
    ("agentChatChannelSummaries", "[AgentChatChannelSummary!]!"),
    ("agentChatChannelThreadIds", "AgentChatChannelThreadIds!"),
    ("agentChatChannels", "[AgentChatChannel!]!"),
    (
        "agentChatOpenThreadsSummary",
        "AgentChatOpenThreadsSummary!",
    ),
    ("agentRunInsights", "AgentRunInsights!"),
    ("agentRunSummaries", "[AgentRunSummary!]!"),
    ("agentRuns", "[AgentRun!]!"),
    ("aiChatUsage", "AiChatUsage"),
    ("aiChatUserCreditsUsage", "AiChatUserCreditsUsage"),
    ("apiKey", "ApiKey"),
    ("apiKeys", "[ApiKey!]!"),
    ("appConnection", "AppConnection!"),
    ("appConnections", "[AppConnection!]!"),
    ("appKeyValue", "AppKeyValue"),
    ("appMessageChannels", "[MessageChannel!]!"),
    ("appMessageFolders", "[MessageFolder!]!"),
    (
        "applicationConnectedAccounts",
        "[ApplicationConnectedAccountDTO!]!",
    ),
    (
        "applicationConnectionProviders",
        "[ApplicationConnectionProvider!]!",
    ),
    ("applicationCoreGraphqlSchema", "String!"),
    ("applicationRegistrationTarballUrl", "String"),
    ("applicationSdkClientChecksums", "SdkClientChecksums"),
    ("billingPartnerCode", "BillingPartnerCode!"),
    ("billingPlans", "[BillingPlan!]!"),
    ("billingPortalSession", "BillingSession!"),
    ("calendarChannels", "[PublicCalendarChannel!]!"),
    ("callRecordingIdForCalendarEvent", "UUID"),
    ("chatMessages", "[AgentMessage!]!"),
    ("chatStreamCatchupChunks", "ChatStreamCatchupChunks!"),
    ("chatThread", "AgentChatThread!"),
    (
        "checkWorkspaceInviteHashIsValid",
        "WorkspaceInviteHashValid!",
    ),
    (
        "checkWorkspaceSubdomainAvailability",
        "SubdomainAvailabilityDTO!",
    ),
    (
        "currentUserApplicationAuthorizations",
        "[ApplicationAuthorization!]!",
    ),
    ("enterpriseCheckoutSession", "String"),
    ("enterprisePortalSession", "String"),
    (
        "enterpriseSubscriptionStatus",
        "EnterpriseSubscriptionStatusDTO",
    ),
    ("eventLogs", "EventLogQueryResult!"),
    ("exportApplication", "ApplicationExport!"),
    (
        "findApplicationRegistrationByClientId",
        "PublicApplicationRegistration",
    ),
    (
        "findApplicationRegistrationByUniversalIdentifier",
        "ApplicationRegistration",
    ),
    (
        "findApplicationRegistrationMonitoring",
        "ApplicationMonitoring!",
    ),
    (
        "findApplicationRegistrationStats",
        "ApplicationRegistrationStats!",
    ),
    (
        "findApplicationRegistrationVariables",
        "[ApplicationRegistrationVariable!]!",
    ),
    (
        "findClaimableApplicationRegistration",
        "ClaimableApplicationRegistration",
    ),
    ("findInstallApplicationJobStatus", "JobStatus"),
    ("findManyAgents", "[Agent!]!"),
    (
        "findManyApplicationRegistrations",
        "[ApplicationRegistration!]!",
    ),
    ("findManyMarketplaceApps", "[MarketplaceApp!]!"),
    ("findManyPublicDomains", "[PublicDomain!]!"),
    ("findMarketplaceAppDetail", "MarketplaceAppDetail!"),
    ("findOneAgent", "Agent!"),
    ("findOneApplication", "Application!"),
    ("findOneApplicationRegistration", "ApplicationRegistration!"),
    ("findOneLogicFunction", "LogicFunction!"),
    ("findUninstallApplicationJobStatus", "JobStatus"),
    ("findUpgradeApplicationJobStatus", "JobStatus"),
    ("findWorkspaceAiStats", "WorkspaceAiStats!"),
    ("findWorkspaceFromInviteHash", "WorkspaceFromInviteHash!"),
    ("findWorkspaceInvitations", "[WorkspaceInvitation!]!"),
    ("frontComponent", "FrontComponent"),
    ("getAddressDetails", "PlaceDetailsResult!"),
    ("getAiSystemPromptPreview", "AiSystemPromptPreview!"),
    ("getApiKeyRoles", "[Role!]!"),
    ("getApprovedAccessDomains", "[ApprovedAccessDomain!]!"),
    ("getAutoCompleteAddress", "[AutocompleteResult!]!"),
    ("getAvailablePackages", "JSON!"),
    (
        "getConnectedImapSmtpCaldavAccount",
        "ConnectedImapSmtpCaldavAccount!",
    ),
    ("getEmailingDomains", "[EmailingDomain!]!"),
    ("getInviteSuggestions", "[InviteSuggestion!]!"),
    ("getJobs", "[JobStatus!]!"),
    ("getLogicFunctionSourceCode", "String"),
    ("getPublicWorkspaceDataByDomain", "PublicWorkspaceData!"),
    ("getPublicWorkspaceDataById", "PublicWorkspaceDataSummary!"),
    ("getResourceCreditUsage", "[BillingResourceCreditUsage!]!"),
    ("getSSOIdentityProviders", "[FindAvailableSSOIDP!]!"),
    ("getToolIndex", "[ToolIndexEntry!]!"),
    ("getToolInputSchema", "JSON"),
    ("getUsageAnalytics", "UsageAnalytics!"),
    (
        "getWorkspaceCreationDefaults",
        "WorkspaceCreationDefaultsDTO!",
    ),
    ("gettingStartedProgress", "GettingStartedProgress!"),
    (
        "gettingStartedWorkflowPreviews",
        "[GettingStartedWorkflowPreview!]!",
    ),
    ("githubClaimAuthorizationUrl", "String!"),
    ("isApplicationStopped", "Boolean!"),
    ("listPlans", "[BillingPlan!]!"),
    ("mcpServer", "McpServer"),
    ("mcpServers", "[McpServer!]!"),
    ("messageSuppressions", "MessageSuppressionList!"),
    ("metadataTranslations", "[MetadataTranslation!]!"),
    ("mostlyEmptyFieldMetadataIds", "[UUID!]!"),
    ("myApplicationPreferences", "[ApplicationPreferences!]!"),
    ("myCalendarChannels", "[CalendarChannel!]!"),
    ("myMessageChannels", "[MessageChannel!]!"),
    ("myMessageFolders", "[MessageFolder!]!"),
    (
        "myUserApplicationVariables",
        "[WorkspaceMemberApplicationVariables!]!",
    ),
    ("objectRecordCounts", "[ObjectRecordCount!]!"),
    (
        "previewMessageCampaignAudience",
        "CampaignAudiencePreviewDTO!",
    ),
    (
        "previewMessageCampaignSend",
        "PreviewMessageCampaignSendOutputDTO!",
    ),
    ("publicMarketplaceAppDetail", "MarketplaceAppDetail!"),
    ("publicMarketplaceApps", "[MarketplaceApp!]!"),
    ("recordPermissions", "[RecordPermissionsResult!]!"),
    ("recordSharing", "RecordSharingDTO!"),
    ("relatedRecordPaths", "[RelatedRecordPath!]!"),
    ("skill", "Skill"),
    ("skills", "[Skill!]!"),
    ("timelineActivityTypes", "[TimelineActivityType!]!"),
    (
        "twoFactorAuthenticationBackupCodeStatus",
        "TwoFactorAuthenticationBackupCodeStatus!",
    ),
    (
        "twoFactorAuthenticationRecoveryStatus",
        "TwoFactorAuthenticationRecoveryStatus!",
    ),
    ("unsubscribeTopics", "[UnsubscribeTopic!]!"),
    ("usageLimits", "[UsageLimit!]!"),
    ("usageQuotaDefinitions", "UsageQuotaDefinitions!"),
    ("usageQuotaScopeConsumption", "UsageQuotaScopeConsumption"),
    (
        "usageQuotasWithConsumption",
        "[UsageQuotaWithConsumption!]!",
    ),
    ("validatePasswordResetToken", "ValidatePasswordResetToken!"),
    (
        "workspaceApplicationAuthorizations",
        "[ApplicationAuthorization!]!",
    ),
    (
        "workspaceApplicationConnectedMemberCounts",
        "[ApplicationConnectedMemberCount!]!",
    ),
    ("activateSkill", "Skill!"),
    ("activateWorkspace", "Workspace!"),
    (
        "addAgentChatMessageReaction",
        "[AgentMessageReactionSummary!]!",
    ),
    ("approveApplicationIframeMediaPermissions", "Application!"),
    ("archiveInboxThread", "Boolean!"),
    ("assignAgentChatThread", "Boolean!"),
    ("assignRoleToAgent", "Boolean!"),
    ("assignRoleToApiKey", "Boolean!"),
    ("attachRecordToInboxThread", "Boolean!"),
    ("authorizeApp", "AuthorizeApp!"),
    ("cancelMessageCampaign", "CancelMessageCampaignOutputDTO!"),
    ("cancelSwitchBillingInterval", "BillingUpdate!"),
    ("cancelSwitchBillingPlan", "BillingUpdate!"),
    ("cancelSwitchResourceCreditPrice", "BillingUpdate!"),
    ("checkCustomDomainValidRecords", "DomainValidRecords"),
    ("checkPublicDomainValidRecords", "DomainValidRecords"),
    ("checkoutSession", "BillingSession!"),
    (
        "claimApplicationRegistrationOwnership",
        "ApplicationRegistration!",
    ),
    ("completeAppTarballUpload", "ApplicationRegistration!"),
    (
        "completeApplicationFileUploads",
        "CompleteApplicationFileUploadsResult!",
    ),
    ("completeBookCallOnboardingStep", "OnboardingStepSuccess!"),
    ("completeFileUpload", "FileWithSignedUrl!"),
    ("completeNewWorkspaceLogoUpload", "FileWithSignedUrl!"),
    ("completeWorkspaceLogoUpload", "FileWithSignedUrl!"),
    (
        "completeWorkspaceMemberProfilePictureUpload",
        "FileWithSignedUrl!",
    ),
    ("connectApplicationWithApiKey", "UUID!"),
    ("createAgentChatChannel", "AgentChatChannel!"),
    ("createApiKey", "ApiKey!"),
    ("createAppMessageChannel", "MessageChannel!"),
    (
        "createApplicationFileUploads",
        "CreateApplicationFileUploadsResult!",
    ),
    (
        "createApplicationRegistration",
        "CreateApplicationRegistration!",
    ),
    ("createApprovedAccessDomain", "ApprovedAccessDomain!"),
    (
        "createBillingPaymentMethodSetupIntent",
        "BillingPaymentIntent!",
    ),
    ("createCalendarEvent", "CreateCalendarEventOutput!"),
    ("createChatThread", "AgentChatThread!"),
    ("createDevelopmentApplication", "DevelopmentApplication!"),
    ("createEmailGroupChannel", "CreateEmailGroupChannelOutput!"),
    ("createEmailingDomain", "EmailingDomain!"),
    ("createFileUpload", "FileUploadTarget!"),
    ("createFrontComponent", "FrontComponent!"),
    ("createMcpServer", "McpServer!"),
    ("createMessageSuppression", "MessageSuppression!"),
    ("createNewWorkspaceLogoUpload", "FileUploadTarget!"),
    ("createOIDCIdentityProvider", "SetupSso!"),
    ("createObjectEvent", "Analytics!"),
    ("createOneAgent", "Agent!"),
    ("createOneLogicFunction", "LogicFunction!"),
    ("createPublicDomain", "PublicDomain!"),
    ("createRelatedRecordPath", "RelatedRecordPath!"),
    ("createSAMLIdentityProvider", "SetupSso!"),
    ("createSkill", "Skill!"),
    ("createSubscriptionPaymentIntent", "BillingPaymentIntent!"),
    ("createUnsubscribeTopic", "UnsubscribeTopic!"),
    ("createUsageLimit", "UsageLimit!"),
    ("deactivateSkill", "Skill!"),
    ("deleteAgentChatChannel", "Boolean!"),
    ("deleteAppKeyValue", "Boolean!"),
    ("deleteAppMessageChannel", "MessageChannel!"),
    ("deleteApplicationRegistration", "Boolean!"),
    ("deleteApprovedAccessDomain", "Boolean!"),
    ("deleteConnectedAccount", "ConnectedAccountPublicDTO!"),
    ("deleteCurrentWorkspace", "Workspace!"),
    ("deleteEmailGroupChannel", "MessageChannel!"),
    ("deleteEmailingDomain", "Boolean!"),
    ("deleteFrontComponent", "FrontComponent!"),
    ("deleteMcpServer", "McpServer!"),
    ("deleteMessageSuppression", "Boolean!"),
    ("deleteOneAgent", "Agent!"),
    ("deleteOneLogicFunction", "LogicFunction!"),
    ("deletePublicDomain", "Boolean!"),
    ("deleteQueuedChatMessage", "Boolean!"),
    ("deleteRelatedRecordPath", "RelatedRecordPath!"),
    ("deleteSSOIdentityProvider", "DeleteSso!"),
    ("deleteSkill", "Skill!"),
    (
        "deleteTwoFactorAuthenticationMethod",
        "DeleteTwoFactorAuthenticationMethod!",
    ),
    ("deleteUnsubscribeTopic", "Boolean!"),
    ("deleteUsageLimit", "Boolean!"),
    ("deleteUser", "User!"),
    ("deleteUserFromWorkspace", "UserWorkspace!"),
    ("deleteWorkspaceInvitation", "String!"),
    ("detachRecordFromInboxThread", "Boolean!"),
    ("disconnectConnectedAccount", "ConnectedAccountPublicDTO!"),
    ("duplicateDashboard", "DuplicatedDashboard!"),
    ("duplicateMessageList", "DuplicatedMessageList!"),
    ("editSSOIdentityProvider", "EditSso!"),
    ("emailPasswordResetLink", "EmailPasswordResetLink!"),
    ("endSubscriptionTrialPeriod", "BillingEndTrialPeriod!"),
    ("enqueueJob", "EnqueueJobResult!"),
    ("enqueueJobs", "EnqueueJobsResult!"),
    (
        "enrichWorkspaceCompany",
        "WorkspaceCompanyEnrichmentResult!",
    ),
    ("executeOneLogicFunction", "LogicFunctionExecutionResult!"),
    ("generate", "GenerateResult!"),
    ("generateApiKeyToken", "ApiKeyToken!"),
    (
        "generateFrontComponentApplicationTokenPair",
        "ApplicationTokenPair!",
    ),
    ("generatePlaygroundToken", "AuthToken!"),
    ("generateTransientToken", "TransientToken!"),
    (
        "generateTwoFactorAuthenticationBackupCodes",
        "TwoFactorAuthenticationBackupCodes!",
    ),
    (
        "generateTwoFactorAuthenticationRecoveryCode",
        "TwoFactorAuthenticationRecoveryCode!",
    ),
    ("getAuthTokensFromLoginToken", "AuthTokens!"),
    ("getAuthTokensFromOTP", "AuthTokens!"),
    ("getAuthTokensFromSSOExchangeToken", "AuthTokens!"),
    (
        "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
        "TwoFactorAuthenticationRecoveryCodeRedemption!",
    ),
    ("getAuthorizationUrlForSSO", "GetAuthorizationUrlForSSO!"),
    ("getLoginTokenFromCredentials", "LoginToken!"),
    (
        "goBackToPreviousOnboardingStep",
        "OnboardingStepNavigation!",
    ),
    (
        "grantApplicationCapabilities",
        "ApplicationCapabilityGrant!",
    ),
    ("impersonate", "Impersonate!"),
    ("ingestAppMessages", "IngestAppMessagesOutput!"),
    (
        "initiateOTPProvisioning",
        "InitiateTwoFactorAuthenticationProvisioning!",
    ),
    (
        "initiateOTPProvisioningForAuthenticatedUser",
        "InitiateTwoFactorAuthenticationProvisioning!",
    ),
    ("installApplication", "Application!"),
    ("installMarketplaceApp", "Boolean!"),
    ("markAgentChatThreadAsDoneInChannel", "Boolean!"),
    ("markAppChannelThreadAsRead", "Boolean!"),
    ("moveAgentChatThreadToChannel", "Boolean!"),
    ("openDirectMessage", "UUID!"),
    ("prepareGettingStartedWorkflow", "GettingStartedWorkflow!"),
    ("refreshEnterpriseValidityToken", "Boolean!"),
    (
        "releaseEnterpriseServerBinding",
        "EnterpriseLicenseInfoDTO!",
    ),
    (
        "removeAgentChatMessageReaction",
        "[AgentMessageReactionSummary!]!",
    ),
    ("removeRecordShare", "RecordSharingDTO!"),
    ("removeRoleFromAgent", "Boolean!"),
    ("renewApplicationToken", "ApplicationTokenPair!"),
    ("renewToken", "AuthTokens!"),
    ("reopenAgentChatThreadInChannel", "Boolean!"),
    ("reportAppConnectionAuthFailure", "Boolean!"),
    (
        "resendEmailVerificationToken",
        "ResendEmailVerificationToken!",
    ),
    ("resendWorkspaceInvitation", "SendInvitations!"),
    ("resetAiChatAssistantProfile", "AiChatAssistantProfile!"),
    ("resetPageLayoutTabToDefault", "PageLayoutTab!"),
    ("resetPageLayoutToDefault", "PageLayout!"),
    ("resetPageLayoutWidgetToDefault", "PageLayoutWidget!"),
    ("resetTimelineActivityType", "TimelineActivityType!"),
    ("retryChatMessage", "SendChatMessageResult!"),
    ("revokeAllOtherUserSessions", "Int!"),
    ("revokeApiKey", "ApiKey"),
    ("revokeApplicationAuthorization", "Boolean!"),
    ("revokeTwoFactorAuthenticationRecoveryCode", "Boolean!"),
    ("revokeUserSession", "Boolean!"),
    ("revokeWorkspaceApplicationAuthorization", "Boolean!"),
    (
        "rotateApplicationRegistrationClientSecret",
        "RotateClientSecret!",
    ),
    ("runAgent", "RunAgentResult!"),
    ("runApplicationHealthCheck", "ApplicationHealthCheckResult"),
    (
        "runMyApplicationHealthCheck",
        "ApplicationHealthCheckResult",
    ),
    (
        "saveImapSmtpCaldavAccount",
        "ImapSmtpCaldavConnectionSuccess!",
    ),
    ("sendAppChannelMessage", "SendAppChannelMessageOutput!"),
    ("sendChatMessage", "SendChatMessageResult!"),
    ("sendEmail", "SendEmailOutput!"),
    ("sendInboxMessage", "SendInboxMessageResult!"),
    ("sendInvitations", "SendInvitations!"),
    ("sendMessageCampaign", "SendMessageCampaignOutputDTO!"),
    ("sendMessageCampaignTest", "SendEmailViaDomainOutput!"),
    ("setAppKeyValue", "AppKeyValue!"),
    ("setBillingPartnerCode", "BillingPartnerCode!"),
    ("setEnterpriseKey", "EnterpriseLicenseInfoDTO!"),
    ("setRecordPrivate", "RecordSharingDTO!"),
    ("setRecordShare", "RecordSharingDTO!"),
    ("setResourceCreditSubscriptionPrice", "BillingUpdate!"),
    ("signOut", "Boolean!"),
    ("signUp", "AvailableWorkspacesAndAccessTokens!"),
    ("signUpInNewWorkspace", "SignUp!"),
    ("signUpInWorkspace", "SignUp!"),
    ("skipSyncEmailOnboardingStep", "OnboardingStepSuccess!"),
    ("snoozeAgentChatThreadInChannel", "Boolean!"),
    ("startChannelSync", "ChannelSyncSuccess!"),
    ("startWorkspaceSetupChat", "StartWorkspaceSetupChatResult!"),
    ("stopAgentChatStream", "Boolean!"),
    ("stopGenerate", "Boolean!"),
    ("stopImpersonation", "StopImpersonation!"),
    ("switchBillingPlan", "BillingUpdate!"),
    ("switchSubscriptionInterval", "BillingUpdate!"),
    ("syncAppMessageFolders", "[MessageFolder!]!"),
    ("syncApplication", "WorkspaceMigration!"),
    ("syncMarketplaceCatalog", "Boolean!"),
    ("syncMcpServerTools", "McpServer!"),
    (
        "transferApplicationRegistrationOwnership",
        "ApplicationRegistration!",
    ),
    (
        "triggerAddPeopleToMessageListJob",
        "TriggerAddPeopleToMessageListJobResult!",
    ),
    (
        "triggerInstallApplication",
        "TriggerInstallApplicationResult!",
    ),
    (
        "triggerInstallApplicationJob",
        "TriggerInstallApplicationJobResult!",
    ),
    (
        "triggerUninstallApplication",
        "TriggerUninstallApplicationResult!",
    ),
    (
        "triggerUninstallApplicationJob",
        "TriggerUninstallApplicationJobResult!",
    ),
    (
        "triggerUpgradeApplication",
        "TriggerUpgradeApplicationResult!",
    ),
    ("uninstallApplication", "Boolean!"),
    ("updateAgentChatChannel", "AgentChatChannel!"),
    (
        "updateAgentChatThreadInboxState",
        "[AgentChatThreadParticipant!]!",
    ),
    ("updateApiKey", "ApiKey"),
    ("updateAppMessageChannel", "MessageChannel!"),
    ("updateApplication", "Application!"),
    ("updateApplicationRegistration", "ApplicationRegistration!"),
    (
        "updateApplicationRegistrationVariable",
        "ApplicationRegistrationVariable!",
    ),
    ("updateCalendarChannel", "CalendarChannel!"),
    ("updateEmailGroupChannel", "MessageChannel!"),
    ("updateFocusedTab", "Boolean!"),
    ("updateFrontComponent", "FrontComponent!"),
    ("updateGettingStarted", "GettingStartedProgress!"),
    ("updateInboxNotificationSettings", "UserWorkspace!"),
    ("updateLabPublicFeatureFlag", "FeatureFlag!"),
    ("updateMcpServer", "McpServer!"),
    ("updateMessageChannel", "MessageChannel!"),
    ("updateMessageFolder", "MessageFolder!"),
    ("updateMessageFolders", "[MessageFolder!]!"),
    ("updateMyUserApplicationVariable", "Boolean!"),
    ("updateOneAgent", "Agent!"),
    ("updateOneApplicationVariable", "Boolean!"),
    ("updateOneLogicFunction", "Boolean!"),
    ("updatePasswordViaResetToken", "InvalidatePassword!"),
    ("updateSkill", "Skill!"),
    ("updateTimelineActivityType", "TimelineActivityType!"),
    ("updateUnsubscribeTopic", "UnsubscribeTopic!"),
    ("updateUsageLimit", "UsageLimit!"),
    ("updateUserCreditsFallback", "BillingCustomer!"),
    ("updateUserEmail", "Boolean!"),
    ("updateWorkspace", "Workspace!"),
    ("updateWorkspaceAllowedEmbeddingOrigins", "Workspace!"),
    ("updateWorkspaceIframeMediaPermissions", "Workspace!"),
    ("uploadAppTarball", "ApplicationRegistration!"),
    ("uploadApplicationFile", "File!"),
    (
        "uploadFilesFieldFileByUniversalIdentifier",
        "FileWithSignedUrl!",
    ),
    ("uploadNewWorkspaceLogo", "FileWithSignedUrl!"),
    ("uploadWorkspaceLogo", "FileWithSignedUrl!"),
    ("uploadWorkspaceMemberProfilePicture", "FileWithSignedUrl!"),
    ("upsertFieldsWidget", "View!"),
    ("upsertViewWidget", "View!"),
    ("upsertWebPushSubscription", "Boolean!"),
    ("validateApprovedAccessDomain", "ApprovedAccessDomain!"),
    (
        "verifyEmailAndGetLoginToken",
        "VerifyEmailAndGetLoginToken!",
    ),
    (
        "verifyEmailAndGetWorkspaceAgnosticToken",
        "AvailableWorkspacesAndAccessTokens!",
    ),
    ("verifyEmailingDomain", "EmailingDomain!"),
    (
        "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
        "VerifyTwoFactorAuthenticationMethod!",
    ),
    ("eventLogsLive", "[EventLogRecord!]"),
    ("exportRecords", "RecordExport!"),
    ("logicFunctionLogs", "LogicFunctionLogs!"),
    ("onAgentChatEvent", "AgentChatEvent!"),
    ("onEventSubscription", "EventSubscription"),
    // The roots the reference names a return type for and this table did not, so the served plane
    // answered them with no type at all. Each text is the reference's own
    // `__schema.queryType.fields{type{name ofType{name ofType{name}}}}` rendering, captured in
    // `rust/parity/dto-field-parity/root-return-type-two-sided-2026-12-06.json`.
    (
        "accessGroupPropagationProgress",
        "AccessGroupPropagationProgress!",
    ),
    ("commandMenuItem", "CommandMenuItem"),
    ("createCommandMenuItem", "CommandMenuItem!"),
    ("createManyNavigationMenuItems", "[NavigationMenuItem!]!"),
    ("createManyViewFieldGroups", "[ViewFieldGroup!]!"),
    ("createManyViewGroups", "[ViewGroup!]!"),
    ("createNavigationMenuItem", "NavigationMenuItem!"),
    ("createOneRole", "Role!"),
    ("createViewFieldGroup", "ViewFieldGroup!"),
    ("createViewFilterGroup", "ViewFilterGroup!"),
    ("createViewGroup", "ViewGroup!"),
    ("deleteCommandMenuItem", "CommandMenuItem!"),
    ("deleteManyNavigationMenuItems", "[NavigationMenuItem!]!"),
    ("deleteNavigationMenuItem", "NavigationMenuItem!"),
    ("deleteViewFieldGroup", "ViewFieldGroup!"),
    ("deleteViewFilter", "ViewFilter!"),
    ("deleteViewGroup", "ViewGroup!"),
    ("destroyViewField", "ViewField!"),
    ("destroyViewFieldGroup", "ViewFieldGroup!"),
    ("destroyViewFilter", "ViewFilter!"),
    ("destroyViewGroup", "ViewGroup!"),
    ("fields", "FieldConnection!"),
    ("getRole", "Role!"),
    ("getRoles", "[Role!]!"),
    ("navigationMenuItem", "NavigationMenuItem"),
    ("resetCommandMenuItem", "CommandMenuItem!"),
    ("trackAnalytics", "Analytics!"),
    ("updateCommandMenuItem", "CommandMenuItem!"),
    ("updateManyNavigationMenuItems", "[NavigationMenuItem!]!"),
    ("updateManyObjects", "[Object!]!"),
    ("updateManyViewGroups", "[ViewGroup!]!"),
    ("updateNavigationMenuItem", "NavigationMenuItem!"),
    ("updateOneRole", "Role!"),
    ("updateViewFieldGroup", "ViewFieldGroup!"),
    ("updateViewFilterGroup", "ViewFilterGroup!"),
    ("updateViewGroup", "ViewGroup!"),
    ("updateWorkspaceMemberRole", "WorkspaceMember!"),
    ("upsertFieldPermissions", "[FieldPermission!]!"),
    ("upsertObjectPermissions", "[ObjectPermission!]!"),
    ("upsertPermissionFlags", "[RolePermissionFlag!]!"),
    ("validationRules", "[ValidationRule!]!"),
    ("validationRulesReadingField", "[ValidationRule!]!"),
    ("webhook", "Webhook"),
    // The eight scalar roots the reference names on `/metadata` and the port left without a return
    // type; each text is the reference's own `Field.type` rendering, wrapper included.
    ("deleteOneRole", "String!"),
    ("deleteView", "Boolean!"),
    ("deleteViewFilterGroup", "Boolean!"),
    ("deleteViewSort", "Boolean!"),
    ("destroyView", "Boolean!"),
    ("destroyViewFilterGroup", "Boolean!"),
    ("destroyViewSort", "Boolean!"),
    ("updateWorkspaceMemberSettings", "Boolean!"),
];

const ARG_SPECS: &[ArgSet] = &[
    (
        "objects",
        &[
            ("paging", "CursorPaging!", true, "I:CursorPaging"),
            ("filter", "ObjectFilter!", true, "I:ObjectFilter"),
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
            ("name", "String", false, ""),
            ("event", "String", false, ""),
            ("properties", "JSON", false, ""),
        ],
    ),
    ("currentUser", &[]),
    ("currentUserSessions", &[]),
    ("myConnectedAccounts", &[]),
    ("frontComponents", &[]),
    ("navigationMenuItems", &[]),
    ("commandMenuItems", &[]),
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
    ("agentChatChannelRoles", &[]),
    ("agentChatChannelSummaries", &[]),
    (
        "agentChatChannelThreadIds",
        &[
            ("channelId", "UUID!", true, ""),
            (
                "status",
                "AgentChatChannelThreadStatus",
                false,
                "E:AgentChatChannelThreadStatus",
            ),
            (
                "assignment",
                "AgentChatChannelAssignmentFilter",
                false,
                "E:AgentChatChannelAssignmentFilter",
            ),
            (
                "filter",
                "AgentChatChannelThreadFilter",
                false,
                "E:AgentChatChannelThreadFilter",
            ),
            ("first", "Int", false, ""),
            ("after", "String", false, ""),
        ],
    ),
    ("agentChatChannels", &[]),
    ("agentChatOpenThreadsSummary", &[]),
    (
        "agentRunInsights",
        &[
            ("agentId", "UUID!", true, ""),
            ("timeZone", "String!", true, ""),
        ],
    ),
    ("agentRunSummaries", &[]),
    (
        "agentRuns",
        &[("agentId", "UUID!", true, ""), ("limit", "Int!", true, "")],
    ),
    ("aiChatUsage", &[]),
    ("aiChatUserCreditsUsage", &[]),
    (
        "apiKey",
        &[("input", "GetApiKeyInput!", true, "I:GetApiKeyInput")],
    ),
    ("apiKeys", &[]),
    ("appConnection", &[("id", "ID!", true, "")]),
    (
        "appConnections",
        &[(
            "filter",
            "ListAppConnectionsInput",
            false,
            "I:ListAppConnectionsInput",
        )],
    ),
    (
        "appKeyValue",
        &[
            ("key", "String!", true, ""),
            ("scope", "AppKeyValueScope", false, "E:AppKeyValueScope"),
        ],
    ),
    (
        "appMessageChannels",
        &[(
            "filter",
            "ListAppMessageChannelsInput",
            false,
            "I:ListAppMessageChannelsInput",
        )],
    ),
    (
        "appMessageFolders",
        &[(
            "filter",
            "ListAppMessageFoldersInput",
            false,
            "I:ListAppMessageFoldersInput",
        )],
    ),
    (
        "applicationConnectedAccounts",
        &[("applicationId", "UUID!", true, "")],
    ),
    (
        "applicationConnectionProviders",
        &[("applicationId", "UUID!", true, "")],
    ),
    (
        "applicationCoreGraphqlSchema",
        &[("applicationUniversalIdentifier", "String!", true, "")],
    ),
    (
        "applicationRegistrationTarballUrl",
        &[("id", "String!", true, "")],
    ),
    (
        "applicationSdkClientChecksums",
        &[("applicationId", "UUID!", true, "")],
    ),
    ("billingPartnerCode", &[]),
    ("billingPlans", &[]),
    (
        "billingPortalSession",
        &[
            ("returnUrlPath", "String", false, ""),
            ("forPaymentMethodUpdate", "Boolean", false, ""),
        ],
    ),
    ("calendarChannels", &[]),
    (
        "callRecordingIdForCalendarEvent",
        &[("calendarEventId", "UUID!", true, "")],
    ),
    (
        "chatMessages",
        &[
            ("threadId", "UUID", false, ""),
            ("agentUniversalIdentifier", "UUID", false, ""),
            ("threadKey", "String", false, ""),
        ],
    ),
    (
        "chatStreamCatchupChunks",
        &[
            ("threadId", "UUID", false, ""),
            ("agentUniversalIdentifier", "UUID", false, ""),
            ("threadKey", "String", false, ""),
        ],
    ),
    ("chatThread", &[("id", "UUID!", true, "")]),
    (
        "checkWorkspaceInviteHashIsValid",
        &[("inviteHash", "String!", true, "")],
    ),
    (
        "checkWorkspaceSubdomainAvailability",
        &[("subdomain", "String!", true, "")],
    ),
    ("currentUserApplicationAuthorizations", &[]),
    (
        "enterpriseCheckoutSession",
        &[("billingInterval", "String", false, "")],
    ),
    (
        "enterprisePortalSession",
        &[("returnUrlPath", "String", false, "")],
    ),
    ("enterpriseSubscriptionStatus", &[]),
    (
        "eventLogs",
        &[("input", "EventLogQueryInput!", true, "I:EventLogQueryInput")],
    ),
    (
        "exportApplication",
        &[
            ("universalIdentifier", "UUID!", true, ""),
            ("shouldIncludeDependencies", "Boolean", false, ""),
            ("shouldIncludeSourceFiles", "Boolean", false, ""),
            ("shouldIncludeSourceDependencies", "Boolean", false, ""),
            ("shouldIncludeLogicFunctionSources", "Boolean", false, ""),
            ("shouldIncludePublicAssets", "Boolean", false, ""),
        ],
    ),
    (
        "findApplicationRegistrationByClientId",
        &[("clientId", "String!", true, "")],
    ),
    (
        "findApplicationRegistrationByUniversalIdentifier",
        &[("universalIdentifier", "String!", true, "")],
    ),
    (
        "findApplicationRegistrationMonitoring",
        &[
            ("id", "String!", true, ""),
            ("periodStart", "DateTime", false, ""),
            ("periodEnd", "DateTime", false, ""),
        ],
    ),
    (
        "findApplicationRegistrationStats",
        &[
            ("id", "String!", true, ""),
            ("periodStart", "DateTime", false, ""),
            ("periodEnd", "DateTime", false, ""),
        ],
    ),
    (
        "findApplicationRegistrationVariables",
        &[("applicationRegistrationId", "String!", true, "")],
    ),
    (
        "findClaimableApplicationRegistration",
        &[
            ("sourcePackage", "String", false, ""),
            ("universalIdentifier", "String", false, ""),
        ],
    ),
    (
        "findInstallApplicationJobStatus",
        &[
            ("universalIdentifier", "String!", true, ""),
            ("jobId", "String", false, ""),
        ],
    ),
    ("findManyAgents", &[]),
    ("findManyApplicationRegistrations", &[]),
    (
        "findManyMarketplaceApps",
        &[("universalIdentifiers", "[String!]", false, "")],
    ),
    ("findManyPublicDomains", &[]),
    (
        "findMarketplaceAppDetail",
        &[("universalIdentifier", "String!", true, "")],
    ),
    (
        "findOneAgent",
        &[("input", "AgentIdInput!", true, "I:AgentIdInput")],
    ),
    (
        "findOneApplication",
        &[
            ("id", "UUID", false, ""),
            ("universalIdentifier", "UUID", false, ""),
        ],
    ),
    (
        "findOneApplicationRegistration",
        &[("id", "String!", true, "")],
    ),
    (
        "findOneLogicFunction",
        &[(
            "input",
            "LogicFunctionIdInput!",
            true,
            "I:LogicFunctionIdInput",
        )],
    ),
    (
        "findUninstallApplicationJobStatus",
        &[
            ("universalIdentifier", "String!", true, ""),
            ("jobId", "String", false, ""),
        ],
    ),
    (
        "findUpgradeApplicationJobStatus",
        &[
            ("universalIdentifier", "String!", true, ""),
            ("jobId", "String", false, ""),
        ],
    ),
    ("findWorkspaceAiStats", &[]),
    (
        "findWorkspaceFromInviteHash",
        &[("inviteHash", "String!", true, "")],
    ),
    ("findWorkspaceInvitations", &[]),
    ("frontComponent", &[("id", "UUID!", true, "")]),
    (
        "getAddressDetails",
        &[
            ("placeId", "String!", true, ""),
            ("token", "String!", true, ""),
        ],
    ),
    ("getAiSystemPromptPreview", &[]),
    ("getApiKeyRoles", &[]),
    ("getApprovedAccessDomains", &[]),
    (
        "getAutoCompleteAddress",
        &[
            ("address", "String!", true, ""),
            ("token", "String!", true, ""),
            ("country", "String", false, ""),
            ("isFieldCity", "Boolean", false, ""),
        ],
    ),
    (
        "getAvailablePackages",
        &[(
            "input",
            "LogicFunctionIdInput!",
            true,
            "I:LogicFunctionIdInput",
        )],
    ),
    (
        "getConnectedImapSmtpCaldavAccount",
        &[("id", "UUID!", true, "")],
    ),
    ("getEmailingDomains", &[]),
    ("getInviteSuggestions", &[]),
    ("getJobs", &[("jobIds", "[String!]!", true, "")]),
    (
        "getLogicFunctionSourceCode",
        &[(
            "input",
            "LogicFunctionIdInput!",
            true,
            "I:LogicFunctionIdInput",
        )],
    ),
    (
        "getPublicWorkspaceDataByDomain",
        &[("origin", "String", false, "")],
    ),
    ("getPublicWorkspaceDataById", &[("id", "UUID!", true, "")]),
    ("getResourceCreditUsage", &[]),
    ("getSSOIdentityProviders", &[]),
    ("getToolIndex", &[]),
    ("getToolInputSchema", &[("toolName", "String!", true, "")]),
    (
        "getUsageAnalytics",
        &[(
            "input",
            "UsageAnalyticsInput",
            false,
            "I:UsageAnalyticsInput",
        )],
    ),
    ("getWorkspaceCreationDefaults", &[]),
    ("gettingStartedProgress", &[]),
    ("gettingStartedWorkflowPreviews", &[]),
    (
        "githubClaimAuthorizationUrl",
        &[("applicationRegistrationId", "String!", true, "")],
    ),
    (
        "isApplicationStopped",
        &[("applicationUniversalIdentifier", "String!", true, "")],
    ),
    ("listPlans", &[]),
    ("mcpServer", &[("id", "UUID!", true, "")]),
    ("mcpServers", &[]),
    (
        "messageSuppressions",
        &[(
            "input",
            "FindMessageSuppressionsInput!",
            true,
            "I:FindMessageSuppressionsInput",
        )],
    ),
    (
        "metadataTranslations",
        &[(
            "input",
            "MetadataTranslationsInput!",
            true,
            "I:MetadataTranslationsInput",
        )],
    ),
    (
        "mostlyEmptyFieldMetadataIds",
        &[("objectMetadataId", "UUID!", true, "")],
    ),
    ("myApplicationPreferences", &[]),
    (
        "myCalendarChannels",
        &[("connectedAccountId", "UUID", false, "")],
    ),
    (
        "myMessageChannels",
        &[("connectedAccountId", "UUID", false, "")],
    ),
    (
        "myMessageFolders",
        &[("messageChannelId", "UUID", false, "")],
    ),
    ("myUserApplicationVariables", &[]),
    ("objectRecordCounts", &[]),
    (
        "previewMessageCampaignAudience",
        &[(
            "input",
            "PreviewMessageCampaignAudienceInput!",
            true,
            "I:PreviewMessageCampaignAudienceInput",
        )],
    ),
    (
        "previewMessageCampaignSend",
        &[(
            "input",
            "PreviewMessageCampaignSendInput!",
            true,
            "I:PreviewMessageCampaignSendInput",
        )],
    ),
    (
        "publicMarketplaceAppDetail",
        &[("universalIdentifier", "String!", true, "")],
    ),
    ("publicMarketplaceApps", &[]),
    (
        "recordPermissions",
        &[(
            "targets",
            "[RecordTargetInput!]!",
            true,
            "I:RecordTargetInput",
        )],
    ),
    (
        "recordSharing",
        &[("target", "RecordTargetInput!", true, "I:RecordTargetInput")],
    ),
    ("relatedRecordPaths", &[]),
    ("skill", &[("id", "UUID!", true, "")]),
    ("skills", &[]),
    ("timelineActivityTypes", &[]),
    ("twoFactorAuthenticationBackupCodeStatus", &[]),
    (
        "twoFactorAuthenticationRecoveryStatus",
        &[("userId", "UUID!", true, "")],
    ),
    ("unsubscribeTopics", &[]),
    ("usageLimits", &[]),
    ("usageQuotaDefinitions", &[]),
    (
        "usageQuotaScopeConsumption",
        &[(
            "input",
            "UsageQuotaScopeInput!",
            true,
            "I:UsageQuotaScopeInput",
        )],
    ),
    ("usageQuotasWithConsumption", &[]),
    (
        "validatePasswordResetToken",
        &[("passwordResetToken", "String!", true, "")],
    ),
    (
        "workspaceApplicationAuthorizations",
        &[("applicationId", "UUID", false, "")],
    ),
    ("workspaceApplicationConnectedMemberCounts", &[]),
    ("activateSkill", &[("id", "UUID!", true, "")]),
    (
        "activateWorkspace",
        &[(
            "data",
            "ActivateWorkspaceInput!",
            true,
            "I:ActivateWorkspaceInput",
        )],
    ),
    (
        "addAgentChatMessageReaction",
        &[
            ("messageId", "UUID!", true, ""),
            ("emoji", "String!", true, ""),
        ],
    ),
    (
        "approveApplicationIframeMediaPermissions",
        &[
            ("applicationId", "UUID!", true, ""),
            (
                "approvedIframeMediaPermissions",
                "[IframeMediaPermissionInput!]!",
                true,
                "I:IframeMediaPermissionInput",
            ),
        ],
    ),
    (
        "archiveInboxThread",
        &[(
            "input",
            "ArchiveInboxThreadInput!",
            true,
            "I:ArchiveInboxThreadInput",
        )],
    ),
    (
        "assignAgentChatThread",
        &[
            ("threadId", "UUID!", true, ""),
            ("assigneeWorkspaceMemberId", "UUID", false, ""),
        ],
    ),
    (
        "assignRoleToAgent",
        &[
            ("agentId", "UUID!", true, ""),
            ("roleId", "UUID!", true, ""),
        ],
    ),
    (
        "assignRoleToApiKey",
        &[
            ("apiKeyId", "UUID!", true, ""),
            ("roleId", "UUID!", true, ""),
        ],
    ),
    (
        "attachRecordToInboxThread",
        &[(
            "input",
            "InboxThreadRecordInput!",
            true,
            "I:InboxThreadRecordInput",
        )],
    ),
    (
        "authorizeApp",
        &[
            ("clientId", "String!", true, ""),
            ("codeChallenge", "String", false, ""),
            ("redirectUrl", "String!", true, ""),
            ("state", "String", false, ""),
            ("scope", "String", false, ""),
            ("issuer", "String", false, ""),
            ("resource", "String", false, ""),
        ],
    ),
    (
        "cancelMessageCampaign",
        &[(
            "input",
            "CancelMessageCampaignInput!",
            true,
            "I:CancelMessageCampaignInput",
        )],
    ),
    ("cancelSwitchBillingInterval", &[]),
    ("cancelSwitchBillingPlan", &[]),
    ("cancelSwitchResourceCreditPrice", &[]),
    ("checkCustomDomainValidRecords", &[]),
    (
        "checkPublicDomainValidRecords",
        &[("domain", "String!", true, "")],
    ),
    (
        "checkoutSession",
        &[
            (
                "recurringInterval",
                "SubscriptionInterval!",
                true,
                "E:SubscriptionInterval",
            ),
            ("plan", "BillingPlanKey!", true, "E:BillingPlanKey"),
            ("requirePaymentMethod", "Boolean!", true, ""),
            ("successUrlPath", "String", false, ""),
        ],
    ),
    (
        "claimApplicationRegistrationOwnership",
        &[("applicationRegistrationId", "String!", true, "")],
    ),
    ("completeAppTarballUpload", &[("fileId", "UUID!", true, "")]),
    (
        "completeApplicationFileUploads",
        &[
            ("applicationUniversalIdentifier", "String!", true, ""),
            ("fileIds", "[UUID!]!", true, ""),
        ],
    ),
    (
        "completeBookCallOnboardingStep",
        &[
            ("hasBookedCall", "Boolean!", true, ""),
            ("isAutoSkipped", "Boolean!", true, ""),
        ],
    ),
    ("completeFileUpload", &[("fileId", "String!", true, "")]),
    (
        "completeNewWorkspaceLogoUpload",
        &[
            ("workspaceId", "String!", true, ""),
            ("fileId", "String!", true, ""),
        ],
    ),
    (
        "completeWorkspaceLogoUpload",
        &[("fileId", "String!", true, "")],
    ),
    (
        "completeWorkspaceMemberProfilePictureUpload",
        &[("fileId", "String!", true, "")],
    ),
    (
        "connectApplicationWithApiKey",
        &[(
            "input",
            "ConnectApplicationWithApiKeyInput!",
            true,
            "I:ConnectApplicationWithApiKeyInput",
        )],
    ),
    (
        "createAgentChatChannel",
        &[(
            "input",
            "CreateAgentChatChannelInput!",
            true,
            "I:CreateAgentChatChannelInput",
        )],
    ),
    (
        "createApiKey",
        &[("input", "CreateApiKeyInput!", true, "I:CreateApiKeyInput")],
    ),
    (
        "createAppMessageChannel",
        &[(
            "input",
            "CreateAppMessageChannelInput!",
            true,
            "I:CreateAppMessageChannelInput",
        )],
    ),
    (
        "createApplicationFileUploads",
        &[
            ("applicationUniversalIdentifier", "String!", true, ""),
            (
                "files",
                "[ApplicationFileUploadRequestInput!]!",
                true,
                "I:ApplicationFileUploadRequestInput",
            ),
        ],
    ),
    (
        "createApplicationRegistration",
        &[(
            "input",
            "CreateApplicationRegistrationInput!",
            true,
            "I:CreateApplicationRegistrationInput",
        )],
    ),
    (
        "createApprovedAccessDomain",
        &[(
            "input",
            "CreateApprovedAccessDomainInput!",
            true,
            "I:CreateApprovedAccessDomainInput",
        )],
    ),
    ("createBillingPaymentMethodSetupIntent", &[]),
    (
        "createCalendarEvent",
        &[(
            "input",
            "CreateCalendarEventInput!",
            true,
            "I:CreateCalendarEventInput",
        )],
    ),
    ("createChatThread", &[("channelId", "UUID", false, "")]),
    (
        "createDevelopmentApplication",
        &[
            ("universalIdentifier", "String!", true, ""),
            ("name", "String!", true, ""),
        ],
    ),
    (
        "createEmailGroupChannel",
        &[(
            "input",
            "CreateEmailGroupChannelInput!",
            true,
            "I:CreateEmailGroupChannelInput",
        )],
    ),
    (
        "createEmailingDomain",
        &[(
            "input",
            "CreateEmailingDomainInput!",
            true,
            "I:CreateEmailingDomainInput",
        )],
    ),
    (
        "createFileUpload",
        &[
            ("filename", "String!", true, ""),
            ("size", "Float!", true, ""),
            ("fileFolder", "FileFolder!", true, "E:FileFolder"),
            ("fieldMetadataId", "String", false, ""),
            ("fieldMetadataUniversalIdentifier", "String", false, ""),
        ],
    ),
    (
        "createFrontComponent",
        &[(
            "input",
            "CreateFrontComponentInput!",
            true,
            "I:CreateFrontComponentInput",
        )],
    ),
    (
        "createMcpServer",
        &[(
            "input",
            "CreateMcpServerInput!",
            true,
            "I:CreateMcpServerInput",
        )],
    ),
    (
        "createMessageSuppression",
        &[(
            "input",
            "CreateMessageSuppressionInput!",
            true,
            "I:CreateMessageSuppressionInput",
        )],
    ),
    (
        "createNewWorkspaceLogoUpload",
        &[
            ("workspaceId", "String!", true, ""),
            ("filename", "String!", true, ""),
            ("size", "Float!", true, ""),
        ],
    ),
    (
        "createOIDCIdentityProvider",
        &[("input", "SetupOIDCSsoInput!", true, "I:SetupOIDCSsoInput")],
    ),
    (
        "createObjectEvent",
        &[
            ("event", "String!", true, ""),
            ("recordId", "UUID!", true, ""),
            ("objectMetadataId", "UUID!", true, ""),
            ("properties", "JSON", false, ""),
        ],
    ),
    (
        "createOneAgent",
        &[("input", "CreateAgentInput!", true, "I:CreateAgentInput")],
    ),
    (
        "createOneLogicFunction",
        &[(
            "input",
            "CreateLogicFunctionFromSourceInput!",
            true,
            "I:CreateLogicFunctionFromSourceInput",
        )],
    ),
    (
        "createPublicDomain",
        &[
            ("domain", "String!", true, ""),
            ("applicationId", "String!", true, ""),
        ],
    ),
    (
        "createRelatedRecordPath",
        &[(
            "input",
            "CreateRelatedRecordPathInput!",
            true,
            "I:CreateRelatedRecordPathInput",
        )],
    ),
    (
        "createSAMLIdentityProvider",
        &[("input", "SetupSAMLSsoInput!", true, "I:SetupSAMLSsoInput")],
    ),
    (
        "createSkill",
        &[("input", "CreateSkillInput!", true, "I:CreateSkillInput")],
    ),
    (
        "createSubscriptionPaymentIntent",
        &[
            (
                "recurringInterval",
                "SubscriptionInterval!",
                true,
                "E:SubscriptionInterval",
            ),
            ("plan", "BillingPlanKey!", true, "E:BillingPlanKey"),
            ("requirePaymentMethod", "Boolean!", true, ""),
            ("successUrlPath", "String", false, ""),
            ("idempotencyKey", "String!", true, ""),
        ],
    ),
    (
        "createUnsubscribeTopic",
        &[(
            "input",
            "CreateUnsubscribeTopicInput!",
            true,
            "I:CreateUnsubscribeTopicInput",
        )],
    ),
    (
        "createUsageLimit",
        &[(
            "input",
            "CreateUsageLimitInput!",
            true,
            "I:CreateUsageLimitInput",
        )],
    ),
    ("deactivateSkill", &[("id", "UUID!", true, "")]),
    (
        "deleteAgentChatChannel",
        &[
            ("channelId", "UUID!", true, ""),
            ("destinationChannelId", "UUID", false, ""),
        ],
    ),
    (
        "deleteAppKeyValue",
        &[
            ("key", "String!", true, ""),
            ("scope", "AppKeyValueScope", false, "E:AppKeyValueScope"),
        ],
    ),
    ("deleteAppMessageChannel", &[("id", "UUID!", true, "")]),
    (
        "deleteApplicationRegistration",
        &[("id", "String!", true, "")],
    ),
    (
        "deleteApprovedAccessDomain",
        &[(
            "input",
            "DeleteApprovedAccessDomainInput!",
            true,
            "I:DeleteApprovedAccessDomainInput",
        )],
    ),
    ("deleteConnectedAccount", &[("id", "UUID!", true, "")]),
    ("deleteCurrentWorkspace", &[]),
    ("deleteEmailGroupChannel", &[("id", "UUID!", true, "")]),
    ("deleteEmailingDomain", &[("id", "String!", true, "")]),
    ("deleteFrontComponent", &[("id", "UUID!", true, "")]),
    ("deleteMcpServer", &[("id", "UUID!", true, "")]),
    ("deleteMessageSuppression", &[("id", "UUID!", true, "")]),
    (
        "deleteOneAgent",
        &[("input", "AgentIdInput!", true, "I:AgentIdInput")],
    ),
    (
        "deleteOneLogicFunction",
        &[(
            "input",
            "LogicFunctionIdInput!",
            true,
            "I:LogicFunctionIdInput",
        )],
    ),
    ("deletePublicDomain", &[("domain", "String!", true, "")]),
    (
        "deleteQueuedChatMessage",
        &[("messageId", "UUID!", true, "")],
    ),
    ("deleteRelatedRecordPath", &[("id", "UUID!", true, "")]),
    (
        "deleteSSOIdentityProvider",
        &[("input", "DeleteSsoInput!", true, "I:DeleteSsoInput")],
    ),
    ("deleteSkill", &[("id", "UUID!", true, "")]),
    (
        "deleteTwoFactorAuthenticationMethod",
        &[("twoFactorAuthenticationMethodId", "UUID!", true, "")],
    ),
    ("deleteUnsubscribeTopic", &[("id", "String!", true, "")]),
    ("deleteUsageLimit", &[("usageLimitId", "UUID!", true, "")]),
    ("deleteUser", &[]),
    (
        "deleteUserFromWorkspace",
        &[("workspaceMemberIdToDelete", "String!", true, "")],
    ),
    (
        "deleteWorkspaceInvitation",
        &[("appTokenId", "String!", true, "")],
    ),
    (
        "detachRecordFromInboxThread",
        &[(
            "input",
            "InboxThreadRecordInput!",
            true,
            "I:InboxThreadRecordInput",
        )],
    ),
    ("disconnectConnectedAccount", &[("id", "UUID!", true, "")]),
    ("duplicateDashboard", &[("id", "UUID!", true, "")]),
    ("duplicateMessageList", &[("id", "UUID!", true, "")]),
    (
        "editSSOIdentityProvider",
        &[("input", "EditSsoInput!", true, "I:EditSsoInput")],
    ),
    (
        "emailPasswordResetLink",
        &[
            ("email", "String!", true, ""),
            ("workspaceId", "UUID", false, ""),
            ("captchaToken", "String", false, ""),
        ],
    ),
    ("endSubscriptionTrialPeriod", &[]),
    (
        "enqueueJob",
        &[("input", "EnqueueJobInput!", true, "I:EnqueueJobInput")],
    ),
    (
        "enqueueJobs",
        &[("input", "EnqueueJobsInput!", true, "I:EnqueueJobsInput")],
    ),
    ("enrichWorkspaceCompany", &[]),
    (
        "executeOneLogicFunction",
        &[(
            "input",
            "ExecuteOneLogicFunctionInput!",
            true,
            "I:ExecuteOneLogicFunctionInput",
        )],
    ),
    (
        "generate",
        &[("input", "GenerateInput!", true, "I:GenerateInput")],
    ),
    (
        "generateApiKeyToken",
        &[
            ("apiKeyId", "UUID!", true, ""),
            ("expiresAt", "String!", true, ""),
        ],
    ),
    (
        "generateFrontComponentApplicationTokenPair",
        &[("applicationId", "UUID!", true, "")],
    ),
    ("generatePlaygroundToken", &[]),
    ("generateTransientToken", &[]),
    (
        "generateTwoFactorAuthenticationBackupCodes",
        &[("otp", "String", false, "")],
    ),
    (
        "generateTwoFactorAuthenticationRecoveryCode",
        &[("userId", "UUID!", true, ""), ("otp", "String", false, "")],
    ),
    (
        "getAuthTokensFromLoginToken",
        &[
            ("loginToken", "String!", true, ""),
            ("origin", "String!", true, ""),
        ],
    ),
    (
        "getAuthTokensFromOTP",
        &[
            ("otp", "String!", true, ""),
            ("loginToken", "String!", true, ""),
            ("captchaToken", "String", false, ""),
            ("origin", "String!", true, ""),
        ],
    ),
    (
        "getAuthTokensFromSSOExchangeToken",
        &[("ssoExchangeToken", "String!", true, "")],
    ),
    (
        "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
        &[
            ("recoveryCode", "String!", true, ""),
            ("loginToken", "String!", true, ""),
            ("captchaToken", "String", false, ""),
            ("origin", "String!", true, ""),
        ],
    ),
    (
        "getAuthorizationUrlForSSO",
        &[(
            "input",
            "GetAuthorizationUrlForSSOInput!",
            true,
            "I:GetAuthorizationUrlForSSOInput",
        )],
    ),
    (
        "getLoginTokenFromCredentials",
        &[
            ("email", "String!", true, ""),
            ("password", "String!", true, ""),
            ("captchaToken", "String", false, ""),
            ("locale", "String", false, ""),
            ("verifyEmailRedirectPath", "String", false, ""),
            ("origin", "String!", true, ""),
        ],
    ),
    ("goBackToPreviousOnboardingStep", &[]),
    (
        "grantApplicationCapabilities",
        &[(
            "input",
            "GrantApplicationCapabilitiesInput!",
            true,
            "I:GrantApplicationCapabilitiesInput",
        )],
    ),
    (
        "impersonate",
        &[
            ("userId", "UUID!", true, ""),
            ("workspaceId", "UUID!", true, ""),
        ],
    ),
    (
        "ingestAppMessages",
        &[(
            "input",
            "IngestAppMessagesInput!",
            true,
            "I:IngestAppMessagesInput",
        )],
    ),
    (
        "initiateOTPProvisioning",
        &[
            ("loginToken", "String!", true, ""),
            ("origin", "String!", true, ""),
        ],
    ),
    ("initiateOTPProvisioningForAuthenticatedUser", &[]),
    (
        "installApplication",
        &[
            ("universalIdentifier", "String!", true, ""),
            ("version", "String", false, ""),
        ],
    ),
    (
        "installMarketplaceApp",
        &[
            ("universalIdentifier", "String!", true, ""),
            ("version", "String", false, ""),
        ],
    ),
    (
        "markAgentChatThreadAsDoneInChannel",
        &[("threadId", "UUID!", true, "")],
    ),
    (
        "markAppChannelThreadAsRead",
        &[(
            "input",
            "MarkAppChannelThreadAsReadInput!",
            true,
            "I:MarkAppChannelThreadAsReadInput",
        )],
    ),
    (
        "moveAgentChatThreadToChannel",
        &[
            ("threadId", "UUID!", true, ""),
            ("channelId", "UUID", false, ""),
        ],
    ),
    (
        "openDirectMessage",
        &[("workspaceMemberId", "UUID!", true, "")],
    ),
    (
        "prepareGettingStartedWorkflow",
        &[(
            "stepActionKey",
            "GettingStartedStepActionKey!",
            true,
            "E:GettingStartedStepActionKey",
        )],
    ),
    ("refreshEnterpriseValidityToken", &[]),
    ("releaseEnterpriseServerBinding", &[]),
    (
        "removeAgentChatMessageReaction",
        &[
            ("messageId", "UUID!", true, ""),
            ("emoji", "String!", true, ""),
        ],
    ),
    (
        "removeRecordShare",
        &[
            ("target", "RecordTargetInput!", true, "I:RecordTargetInput"),
            (
                "principal",
                "RecordSharePrincipalInput!",
                true,
                "I:RecordSharePrincipalInput",
            ),
        ],
    ),
    ("removeRoleFromAgent", &[("agentId", "UUID!", true, "")]),
    (
        "renewApplicationToken",
        &[("applicationRefreshToken", "String!", true, "")],
    ),
    ("renewToken", &[("appToken", "String!", true, "")]),
    (
        "reopenAgentChatThreadInChannel",
        &[("threadId", "UUID!", true, "")],
    ),
    (
        "reportAppConnectionAuthFailure",
        &[(
            "input",
            "ReportAppConnectionAuthFailureInput!",
            true,
            "I:ReportAppConnectionAuthFailureInput",
        )],
    ),
    (
        "resendEmailVerificationToken",
        &[
            ("email", "String!", true, ""),
            ("affiliatePartnerName", "String", false, ""),
            ("origin", "String!", true, ""),
        ],
    ),
    (
        "resendWorkspaceInvitation",
        &[("appTokenId", "String!", true, "")],
    ),
    ("resetAiChatAssistantProfile", &[]),
    (
        "resetPageLayoutTabToDefault",
        &[("id", "String!", true, "")],
    ),
    ("resetPageLayoutToDefault", &[("id", "String!", true, "")]),
    (
        "resetPageLayoutWidgetToDefault",
        &[("id", "String!", true, "")],
    ),
    ("resetTimelineActivityType", &[("id", "UUID!", true, "")]),
    (
        "retryChatMessage",
        &[
            ("threadId", "UUID!", true, ""),
            ("modelId", "String", false, ""),
        ],
    ),
    ("revokeAllOtherUserSessions", &[]),
    (
        "revokeApiKey",
        &[("input", "RevokeApiKeyInput!", true, "I:RevokeApiKeyInput")],
    ),
    (
        "revokeApplicationAuthorization",
        &[("applicationAuthorizationId", "UUID!", true, "")],
    ),
    (
        "revokeTwoFactorAuthenticationRecoveryCode",
        &[("userId", "UUID!", true, "")],
    ),
    ("revokeUserSession", &[("userSessionId", "UUID!", true, "")]),
    (
        "revokeWorkspaceApplicationAuthorization",
        &[("applicationAuthorizationId", "UUID!", true, "")],
    ),
    (
        "rotateApplicationRegistrationClientSecret",
        &[("id", "String!", true, "")],
    ),
    (
        "runAgent",
        &[("input", "RunAgentInput!", true, "I:RunAgentInput")],
    ),
    (
        "runApplicationHealthCheck",
        &[("applicationId", "UUID!", true, "")],
    ),
    (
        "runMyApplicationHealthCheck",
        &[("applicationId", "UUID!", true, "")],
    ),
    (
        "saveImapSmtpCaldavAccount",
        &[
            ("handle", "String!", true, ""),
            (
                "connectionParameters",
                "EmailAccountConnectionParameters!",
                true,
                "I:EmailAccountConnectionParameters",
            ),
            ("id", "UUID", false, ""),
        ],
    ),
    (
        "sendAppChannelMessage",
        &[(
            "input",
            "SendAppChannelMessageInput!",
            true,
            "I:SendAppChannelMessageInput",
        )],
    ),
    (
        "sendChatMessage",
        &[
            ("threadId", "UUID!", true, ""),
            ("text", "String!", true, ""),
            ("messageId", "UUID!", true, ""),
            ("browsingContext", "JSON", false, ""),
            ("modelId", "String", false, ""),
            (
                "fileAttachments",
                "[FileAttachmentInput!]",
                false,
                "I:FileAttachmentInput",
            ),
            ("mentionedWorkspaceMemberIds", "[UUID!]", false, ""),
            ("channelId", "UUID", false, ""),
            ("shouldAssistantReply", "Boolean", false, ""),
            ("isAssistantParticipant", "Boolean", false, ""),
            ("isAssistantMentioned", "Boolean", false, ""),
            ("recipientWorkspaceMemberIds", "[UUID!]", false, ""),
        ],
    ),
    (
        "sendEmail",
        &[("input", "SendEmailInput!", true, "I:SendEmailInput")],
    ),
    (
        "sendInboxMessage",
        &[(
            "input",
            "SendInboxMessageInput!",
            true,
            "I:SendInboxMessageInput",
        )],
    ),
    (
        "sendInvitations",
        &[
            ("emails", "[String!]!", true, ""),
            ("roleId", "UUID", false, ""),
        ],
    ),
    (
        "sendMessageCampaign",
        &[(
            "input",
            "SendMessageCampaignInput!",
            true,
            "I:SendMessageCampaignInput",
        )],
    ),
    (
        "sendMessageCampaignTest",
        &[(
            "input",
            "SendMessageCampaignTestInput!",
            true,
            "I:SendMessageCampaignTestInput",
        )],
    ),
    (
        "setAppKeyValue",
        &[(
            "input",
            "SetAppKeyValueInput!",
            true,
            "I:SetAppKeyValueInput",
        )],
    ),
    (
        "setBillingPartnerCode",
        &[("partnerCode", "String!", true, "")],
    ),
    (
        "setEnterpriseKey",
        &[("enterpriseKey", "String!", true, "")],
    ),
    (
        "setRecordPrivate",
        &[
            ("target", "RecordTargetInput!", true, "I:RecordTargetInput"),
            ("isPrivate", "Boolean!", true, ""),
        ],
    ),
    (
        "setRecordShare",
        &[
            ("target", "RecordTargetInput!", true, "I:RecordTargetInput"),
            (
                "principal",
                "RecordSharePrincipalInput!",
                true,
                "I:RecordSharePrincipalInput",
            ),
            (
                "accessLevel",
                "RecordShareAccessLevel!",
                true,
                "E:RecordShareAccessLevel",
            ),
        ],
    ),
    (
        "setResourceCreditSubscriptionPrice",
        &[("priceId", "String!", true, "")],
    ),
    ("signOut", &[("refreshToken", "String", false, "")]),
    (
        "signUp",
        &[
            ("email", "String!", true, ""),
            ("password", "String!", true, ""),
            ("captchaToken", "String", false, ""),
            ("locale", "String", false, ""),
            ("verifyEmailRedirectPath", "String", false, ""),
            ("affiliatePartnerName", "String", false, ""),
        ],
    ),
    (
        "signUpInNewWorkspace",
        &[(
            "input",
            "SignUpInNewWorkspaceInput",
            false,
            "I:SignUpInNewWorkspaceInput",
        )],
    ),
    (
        "signUpInWorkspace",
        &[
            ("email", "String!", true, ""),
            ("password", "String!", true, ""),
            ("workspaceId", "UUID", false, ""),
            ("workspaceInviteHash", "String", false, ""),
            ("workspacePersonalInviteToken", "String", false, ""),
            ("captchaToken", "String", false, ""),
            ("locale", "String", false, ""),
            ("verifyEmailRedirectPath", "String", false, ""),
        ],
    ),
    (
        "skipSyncEmailOnboardingStep",
        &[("isAutoSkipped", "Boolean!", true, "")],
    ),
    (
        "snoozeAgentChatThreadInChannel",
        &[
            ("threadId", "UUID!", true, ""),
            ("snoozedUntil", "DateTime!", true, ""),
        ],
    ),
    (
        "startChannelSync",
        &[("connectedAccountId", "UUID!", true, "")],
    ),
    (
        "startWorkspaceSetupChat",
        &[
            ("companyContext", "JSON", false, ""),
            ("personContext", "JSON", false, ""),
        ],
    ),
    ("stopAgentChatStream", &[("threadId", "UUID!", true, "")]),
    (
        "stopGenerate",
        &[("input", "StopGenerateInput!", true, "I:StopGenerateInput")],
    ),
    ("stopImpersonation", &[]),
    (
        "switchBillingPlan",
        &[("plan", "BillingPlanKey", false, "E:BillingPlanKey")],
    ),
    ("switchSubscriptionInterval", &[]),
    (
        "syncAppMessageFolders",
        &[(
            "input",
            "SyncAppMessageFoldersInput!",
            true,
            "I:SyncAppMessageFoldersInput",
        )],
    ),
    (
        "syncApplication",
        &[
            ("manifest", "JSON!", true, ""),
            ("dryRun", "Boolean", false, ""),
            ("inferDeletionFromMissingEntities", "Boolean", false, ""),
        ],
    ),
    ("syncMarketplaceCatalog", &[]),
    ("syncMcpServerTools", &[("id", "UUID!", true, "")]),
    (
        "transferApplicationRegistrationOwnership",
        &[
            ("applicationRegistrationId", "String!", true, ""),
            ("targetWorkspaceSubdomain", "String!", true, ""),
        ],
    ),
    (
        "triggerAddPeopleToMessageListJob",
        &[(
            "input",
            "TriggerAddPeopleToMessageListJobInput!",
            true,
            "I:TriggerAddPeopleToMessageListJobInput",
        )],
    ),
    (
        "triggerInstallApplication",
        &[(
            "input",
            "TriggerInstallApplicationInput!",
            true,
            "I:TriggerInstallApplicationInput",
        )],
    ),
    (
        "triggerInstallApplicationJob",
        &[(
            "input",
            "TriggerInstallApplicationJobInput!",
            true,
            "I:TriggerInstallApplicationJobInput",
        )],
    ),
    (
        "triggerUninstallApplication",
        &[(
            "input",
            "TriggerUninstallApplicationInput!",
            true,
            "I:TriggerUninstallApplicationInput",
        )],
    ),
    (
        "triggerUninstallApplicationJob",
        &[(
            "input",
            "TriggerUninstallApplicationJobInput!",
            true,
            "I:TriggerUninstallApplicationJobInput",
        )],
    ),
    (
        "triggerUpgradeApplication",
        &[(
            "input",
            "TriggerUpgradeApplicationInput!",
            true,
            "I:TriggerUpgradeApplicationInput",
        )],
    ),
    (
        "uninstallApplication",
        &[("universalIdentifier", "String!", true, "")],
    ),
    (
        "updateAgentChatChannel",
        &[
            ("channelId", "UUID!", true, ""),
            (
                "input",
                "UpdateAgentChatChannelInput!",
                true,
                "I:UpdateAgentChatChannelInput",
            ),
        ],
    ),
    (
        "updateAgentChatThreadInboxState",
        &[
            ("threadIds", "[UUID!]!", true, ""),
            (
                "action",
                "AgentChatInboxAction!",
                true,
                "E:AgentChatInboxAction",
            ),
            ("snoozedUntil", "DateTime", false, ""),
        ],
    ),
    (
        "updateApiKey",
        &[("input", "UpdateApiKeyInput!", true, "I:UpdateApiKeyInput")],
    ),
    (
        "updateAppMessageChannel",
        &[(
            "input",
            "UpdateAppMessageChannelInput!",
            true,
            "I:UpdateAppMessageChannelInput",
        )],
    ),
    (
        "updateApplication",
        &[
            ("id", "UUID!", true, ""),
            (
                "input",
                "UpdateApplicationInput!",
                true,
                "I:UpdateApplicationInput",
            ),
        ],
    ),
    (
        "updateApplicationRegistration",
        &[(
            "input",
            "UpdateApplicationRegistrationInput!",
            true,
            "I:UpdateApplicationRegistrationInput",
        )],
    ),
    (
        "updateApplicationRegistrationVariable",
        &[(
            "input",
            "UpdateApplicationRegistrationVariableInput!",
            true,
            "I:UpdateApplicationRegistrationVariableInput",
        )],
    ),
    (
        "updateCalendarChannel",
        &[(
            "input",
            "UpdateCalendarChannelInput!",
            true,
            "I:UpdateCalendarChannelInput",
        )],
    ),
    (
        "updateEmailGroupChannel",
        &[(
            "input",
            "UpdateEmailGroupChannelInput!",
            true,
            "I:UpdateEmailGroupChannelInput",
        )],
    ),
    (
        "updateFocusedTab",
        &[(
            "input",
            "UpdateFocusedTabInput!",
            true,
            "I:UpdateFocusedTabInput",
        )],
    ),
    (
        "updateFrontComponent",
        &[(
            "input",
            "UpdateFrontComponentInput!",
            true,
            "I:UpdateFrontComponentInput",
        )],
    ),
    (
        "updateGettingStarted",
        &[(
            "input",
            "UpdateGettingStartedInput!",
            true,
            "I:UpdateGettingStartedInput",
        )],
    ),
    (
        "updateInboxNotificationSettings",
        &[(
            "input",
            "UpdateInboxNotificationSettingsInput!",
            true,
            "I:UpdateInboxNotificationSettingsInput",
        )],
    ),
    (
        "updateLabPublicFeatureFlag",
        &[(
            "input",
            "UpdateLabPublicFeatureFlagInput!",
            true,
            "I:UpdateLabPublicFeatureFlagInput",
        )],
    ),
    (
        "updateMcpServer",
        &[(
            "input",
            "UpdateMcpServerInput!",
            true,
            "I:UpdateMcpServerInput",
        )],
    ),
    (
        "updateMessageChannel",
        &[(
            "input",
            "UpdateMessageChannelInput!",
            true,
            "I:UpdateMessageChannelInput",
        )],
    ),
    (
        "updateMessageFolder",
        &[(
            "input",
            "UpdateMessageFolderInput!",
            true,
            "I:UpdateMessageFolderInput",
        )],
    ),
    (
        "updateMessageFolders",
        &[(
            "input",
            "UpdateMessageFoldersInput!",
            true,
            "I:UpdateMessageFoldersInput",
        )],
    ),
    (
        "updateMyUserApplicationVariable",
        &[
            ("applicationUniversalIdentifier", "String!", true, ""),
            ("key", "String!", true, ""),
            ("value", "String!", true, ""),
        ],
    ),
    (
        "updateOneAgent",
        &[("input", "UpdateAgentInput!", true, "I:UpdateAgentInput")],
    ),
    (
        "updateOneApplicationVariable",
        &[
            ("key", "String!", true, ""),
            ("value", "String!", true, ""),
            ("applicationId", "UUID", false, ""),
        ],
    ),
    (
        "updateOneLogicFunction",
        &[(
            "input",
            "UpdateLogicFunctionFromSourceInput!",
            true,
            "I:UpdateLogicFunctionFromSourceInput",
        )],
    ),
    (
        "updatePasswordViaResetToken",
        &[
            ("passwordResetToken", "String!", true, ""),
            ("newPassword", "String!", true, ""),
        ],
    ),
    (
        "updateSkill",
        &[("input", "UpdateSkillInput!", true, "I:UpdateSkillInput")],
    ),
    (
        "updateTimelineActivityType",
        &[(
            "input",
            "UpdateTimelineActivityTypeInput!",
            true,
            "I:UpdateTimelineActivityTypeInput",
        )],
    ),
    (
        "updateUnsubscribeTopic",
        &[(
            "input",
            "UpdateUnsubscribeTopicInput!",
            true,
            "I:UpdateUnsubscribeTopicInput",
        )],
    ),
    (
        "updateUsageLimit",
        &[(
            "input",
            "UpdateUsageLimitInput!",
            true,
            "I:UpdateUsageLimitInput",
        )],
    ),
    (
        "updateUserCreditsFallback",
        &[(
            "userCreditsFallback",
            "UserCreditsFallback!",
            true,
            "E:UserCreditsFallback",
        )],
    ),
    (
        "updateUserEmail",
        &[
            ("newEmail", "String!", true, ""),
            ("verifyEmailRedirectPath", "String", false, ""),
        ],
    ),
    (
        "updateWorkspace",
        &[(
            "data",
            "UpdateWorkspaceInput!",
            true,
            "I:UpdateWorkspaceInput",
        )],
    ),
    (
        "updateWorkspaceAllowedEmbeddingOrigins",
        &[(
            "data",
            "UpdateWorkspaceAllowedEmbeddingOriginsInput!",
            true,
            "I:UpdateWorkspaceAllowedEmbeddingOriginsInput",
        )],
    ),
    (
        "updateWorkspaceIframeMediaPermissions",
        &[(
            "data",
            "UpdateWorkspaceIframeMediaPermissionsInput!",
            true,
            "I:UpdateWorkspaceIframeMediaPermissionsInput",
        )],
    ),
    (
        "uploadAppTarball",
        &[
            ("file", "Upload!", true, ""),
            ("universalIdentifier", "String", false, ""),
        ],
    ),
    (
        "uploadApplicationFile",
        &[
            ("file", "Upload!", true, ""),
            ("applicationUniversalIdentifier", "String!", true, ""),
            ("fileFolder", "FileFolder!", true, "E:FileFolder"),
            ("filePath", "String!", true, ""),
        ],
    ),
    (
        "uploadFilesFieldFileByUniversalIdentifier",
        &[
            ("file", "Upload!", true, ""),
            ("fieldMetadataUniversalIdentifier", "String!", true, ""),
        ],
    ),
    (
        "uploadNewWorkspaceLogo",
        &[
            ("workspaceId", "String!", true, ""),
            ("file", "Upload!", true, ""),
        ],
    ),
    ("uploadWorkspaceLogo", &[("file", "Upload!", true, "")]),
    (
        "uploadWorkspaceMemberProfilePicture",
        &[("file", "Upload!", true, "")],
    ),
    (
        "upsertFieldsWidget",
        &[(
            "input",
            "UpsertFieldsWidgetInput!",
            true,
            "I:UpsertFieldsWidgetInput",
        )],
    ),
    (
        "upsertViewWidget",
        &[(
            "input",
            "UpsertViewWidgetInput!",
            true,
            "I:UpsertViewWidgetInput",
        )],
    ),
    (
        "upsertWebPushSubscription",
        &[(
            "input",
            "UpsertWebPushSubscriptionInput!",
            true,
            "I:UpsertWebPushSubscriptionInput",
        )],
    ),
    (
        "validateApprovedAccessDomain",
        &[(
            "input",
            "ValidateApprovedAccessDomainInput!",
            true,
            "I:ValidateApprovedAccessDomainInput",
        )],
    ),
    (
        "verifyEmailAndGetLoginToken",
        &[
            ("emailVerificationToken", "String!", true, ""),
            ("email", "String!", true, ""),
            ("captchaToken", "String", false, ""),
            ("origin", "String!", true, ""),
        ],
    ),
    (
        "verifyEmailAndGetWorkspaceAgnosticToken",
        &[
            ("emailVerificationToken", "String!", true, ""),
            ("email", "String!", true, ""),
            ("captchaToken", "String", false, ""),
        ],
    ),
    ("verifyEmailingDomain", &[("id", "String!", true, "")]),
    (
        "verifyTwoFactorAuthenticationMethodForAuthenticatedUser",
        &[("otp", "String!", true, "")],
    ),
    (
        "eventLogsLive",
        &[
            ("table", "EventLogTable!", true, "E:EventLogTable"),
            (
                "fieldFilters",
                "[EventLogFieldFilterInput!]",
                false,
                "I:EventLogFieldFilterInput",
            ),
        ],
    ),
    (
        "exportRecords",
        &[(
            "input",
            "CreateRecordExportInput!",
            true,
            "I:CreateRecordExportInput",
        )],
    ),
    (
        "logicFunctionLogs",
        &[(
            "input",
            "LogicFunctionLogsInput!",
            true,
            "I:LogicFunctionLogsInput",
        )],
    ),
    (
        "onAgentChatEvent",
        &[
            ("threadId", "UUID", false, ""),
            ("agentUniversalIdentifier", "UUID", false, ""),
            ("threadKey", "String", false, ""),
            ("runId", "UUID", false, ""),
        ],
    ),
    (
        "onEventSubscription",
        &[("eventStreamId", "String!", true, "")],
    ),
    ("commandMenuItem", &[("id", "UUID!", true, "")]),
    ("navigationMenuItem", &[("id", "UUID!", true, "")]),
    ("getRole", &[("id", "UUID!", true, "")]),
    ("webhook", &[("id", "UUID!", true, "")]),
    (
        "fields",
        &[
            ("paging", "CursorPaging!", true, "I:CursorPaging"),
            ("filter", "FieldFilter!", true, "I:FieldFilter"),
        ],
    ),
    (
        "validationRules",
        &[("objectMetadataId", "UUID!", true, "")],
    ),
    (
        "validationRulesReadingField",
        &[("fieldMetadataId", "UUID!", true, "")],
    ),
    (
        "createCommandMenuItem",
        &[(
            "input",
            "CreateCommandMenuItemInput!",
            true,
            "I:CreateCommandMenuItemInput",
        )],
    ),
    (
        "updateCommandMenuItem",
        &[(
            "input",
            "UpdateCommandMenuItemInput!",
            true,
            "I:UpdateCommandMenuItemInput",
        )],
    ),
    ("deleteCommandMenuItem", &[("id", "UUID!", true, "")]),
    ("resetCommandMenuItem", &[("id", "UUID!", true, "")]),
    (
        "createNavigationMenuItem",
        &[(
            "input",
            "CreateNavigationMenuItemInput!",
            true,
            "I:CreateNavigationMenuItemInput",
        )],
    ),
    (
        "createManyNavigationMenuItems",
        &[(
            "inputs",
            "[CreateNavigationMenuItemInput!]!",
            true,
            "I:CreateNavigationMenuItemInput",
        )],
    ),
    (
        "updateNavigationMenuItem",
        &[(
            "input",
            "UpdateOneNavigationMenuItemInput!",
            true,
            "I:UpdateOneNavigationMenuItemInput",
        )],
    ),
    (
        "updateManyNavigationMenuItems",
        &[(
            "inputs",
            "[UpdateOneNavigationMenuItemInput!]!",
            true,
            "I:UpdateOneNavigationMenuItemInput",
        )],
    ),
    ("deleteNavigationMenuItem", &[("id", "UUID!", true, "")]),
    (
        "deleteManyNavigationMenuItems",
        &[("ids", "[UUID!]!", true, "")],
    ),
    (
        "createOneRole",
        &[(
            "createRoleInput",
            "CreateRoleInput!",
            true,
            "I:CreateRoleInput",
        )],
    ),
    (
        "updateOneRole",
        &[(
            "updateRoleInput",
            "UpdateRoleInput!",
            true,
            "I:UpdateRoleInput",
        )],
    ),
    ("deleteOneRole", &[("roleId", "UUID!", true, "")]),
    (
        "updateWorkspaceMemberRole",
        &[
            ("workspaceMemberId", "UUID!", true, ""),
            ("roleId", "UUID!", true, ""),
        ],
    ),
    (
        "updateWorkspaceMemberSettings",
        &[(
            "input",
            "UpdateWorkspaceMemberSettingsInput!",
            true,
            "I:UpdateWorkspaceMemberSettingsInput",
        )],
    ),
    (
        "upsertObjectPermissions",
        &[(
            "upsertObjectPermissionsInput",
            "UpsertObjectPermissionsInput!",
            true,
            "I:UpsertObjectPermissionsInput",
        )],
    ),
    (
        "upsertFieldPermissions",
        &[(
            "upsertFieldPermissionsInput",
            "UpsertFieldPermissionsInput!",
            true,
            "I:UpsertFieldPermissionsInput",
        )],
    ),
    (
        "upsertPermissionFlags",
        &[(
            "upsertPermissionFlagsInput",
            "UpsertPermissionFlagsInput!",
            true,
            "I:UpsertPermissionFlagsInput",
        )],
    ),
    (
        "upsertRowLevelPermissionRules",
        &[(
            "input",
            "UpsertRowLevelPermissionRulesInput!",
            true,
            "I:UpsertRowLevelPermissionRulesInput",
        )],
    ),
    (
        "updateManyObjects",
        &[(
            "inputs",
            "[UpdateOneObjectInput!]!",
            true,
            "I:UpdateOneObjectInput",
        )],
    ),
    ("deleteView", &[("id", "String!", true, "")]),
    ("destroyView", &[("id", "String!", true, "")]),
    (
        "createViewFilterGroup",
        &[(
            "input",
            "CreateViewFilterGroupInput!",
            true,
            "I:CreateViewFilterGroupInput",
        )],
    ),
    (
        "updateViewFilterGroup",
        &[
            ("id", "String!", true, ""),
            (
                "input",
                "UpdateViewFilterGroupInput!",
                true,
                "I:UpdateViewFilterGroupInput",
            ),
        ],
    ),
    ("deleteViewFilterGroup", &[("id", "String!", true, "")]),
    ("destroyViewFilterGroup", &[("id", "String!", true, "")]),
    (
        "deleteViewFilter",
        &[(
            "input",
            "DeleteViewFilterInput!",
            true,
            "I:DeleteViewFilterInput",
        )],
    ),
    (
        "destroyViewFilter",
        &[(
            "input",
            "DestroyViewFilterInput!",
            true,
            "I:DestroyViewFilterInput",
        )],
    ),
    (
        "destroyViewField",
        &[(
            "input",
            "DestroyViewFieldInput!",
            true,
            "I:DestroyViewFieldInput",
        )],
    ),
    (
        "createViewGroup",
        &[(
            "input",
            "CreateViewGroupInput!",
            true,
            "I:CreateViewGroupInput",
        )],
    ),
    (
        "createManyViewGroups",
        &[(
            "inputs",
            "[CreateViewGroupInput!]!",
            true,
            "I:CreateViewGroupInput",
        )],
    ),
    (
        "updateViewGroup",
        &[(
            "input",
            "UpdateViewGroupInput!",
            true,
            "I:UpdateViewGroupInput",
        )],
    ),
    (
        "updateManyViewGroups",
        &[(
            "inputs",
            "[UpdateViewGroupInput!]!",
            true,
            "I:UpdateViewGroupInput",
        )],
    ),
    (
        "deleteViewGroup",
        &[(
            "input",
            "DeleteViewGroupInput!",
            true,
            "I:DeleteViewGroupInput",
        )],
    ),
    (
        "destroyViewGroup",
        &[(
            "input",
            "DestroyViewGroupInput!",
            true,
            "I:DestroyViewGroupInput",
        )],
    ),
    (
        "createViewFieldGroup",
        &[(
            "input",
            "CreateViewFieldGroupInput!",
            true,
            "I:CreateViewFieldGroupInput",
        )],
    ),
    (
        "createManyViewFieldGroups",
        &[(
            "inputs",
            "[CreateViewFieldGroupInput!]!",
            true,
            "I:CreateViewFieldGroupInput",
        )],
    ),
    (
        "updateViewFieldGroup",
        &[(
            "input",
            "UpdateViewFieldGroupInput!",
            true,
            "I:UpdateViewFieldGroupInput",
        )],
    ),
    (
        "deleteViewFieldGroup",
        &[(
            "input",
            "DeleteViewFieldGroupInput!",
            true,
            "I:DeleteViewFieldGroupInput",
        )],
    ),
    (
        "destroyViewFieldGroup",
        &[(
            "input",
            "DestroyViewFieldGroupInput!",
            true,
            "I:DestroyViewFieldGroupInput",
        )],
    ),
    (
        "deleteViewSort",
        &[(
            "input",
            "DeleteViewSortInput!",
            true,
            "I:DeleteViewSortInput",
        )],
    ),
    (
        "destroyViewSort",
        &[(
            "input",
            "DestroyViewSortInput!",
            true,
            "I:DestroyViewSortInput",
        )],
    ),
];

const ARG_DEFAULTS: &[(&str, &[(&str, &str)])] = &[
    (
        "objects",
        &[("filter", "{}"), ("paging", r#"{"first": 10}"#)],
    ),
    (
        "fields",
        &[("filter", "{}"), ("paging", r#"{"first": 10}"#)],
    ),
    ("agentRuns", &[("limit", "100")]),
    ("appKeyValue", &[("scope", r#""WORKSPACE""#)]),
    ("deleteAppKeyValue", &[("scope", r#""WORKSPACE""#)]),
    (
        "exportApplication",
        &[
            ("shouldIncludeDependencies", "false"),
            ("shouldIncludeLogicFunctionSources", "false"),
            ("shouldIncludePublicAssets", "false"),
            ("shouldIncludeSourceDependencies", "false"),
            ("shouldIncludeSourceFiles", "false"),
        ],
    ),
    ("checkoutSession", &[("requirePaymentMethod", "true")]),
    (
        "createSubscriptionPaymentIntent",
        &[("requirePaymentMethod", "true")],
    ),
    (
        "completeBookCallOnboardingStep",
        &[("hasBookedCall", "false"), ("isAutoSkipped", "false")],
    ),
    ("skipSyncEmailOnboardingStep", &[("isAutoSkipped", "false")]),
];

const ENUM_VALUE_DEPRECATIONS: &[(&str, &str, &str)] = &[(
    "PageLayoutTabLayoutMode",
    "CANVAS",
    "Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior.",
)];

const FIELD_DEPRECATIONS: &[(&str, &str, &str)] = &[
    ("Agent", "isCustom", "Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead."),
    ("AgentChatChannel", "isCustom", "Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead."),
    ("AppConnection", "visibility", "Use scope instead."),
    ("Application", "defaultRoleId", "Use requestedRoleId instead"),
    ("ApplicationConnectedAccountDTO", "isOwnedByCurrentUser", "Ownership no longer gates connection actions, every application admin manages a workspace-shared connection"),
    ("ApplicationConnectedAccountDTO", "visibility", "Use scope instead."),
    ("ConnectedAccountPublicDTO", "visibility", "Use scope instead."),
    ("Field", "isUIReadOnly", "Use isUIEditable"),
    ("FrontComponent", "applicationTokenPair", "Use generateFrontComponentApplicationTokenPair"),
    ("Index", "isCustom", "Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead."),
    ("MarketplaceAppDetail", "manifest", "Use the explicit MarketplaceAppDetail fields (description, author, roles, ...) instead"),
    ("MarketplaceAppDetail", "screenshots", "Use galleryImages instead"),
    ("NavigationMenuItem", "folderId", "Use parentId instead."),
    ("Object", "isUIReadOnly", "Use isUIEditable"),
    ("ObjectMetadataCommandMenuItemPayload", "objectMetadataItemId", "Never returned anymore: navigation targets moved to CommandMenuItem.navigationTargetObjectMetadataId. This variant only remains one release so frontends deployed after the server keep validating; it will be removed in the next release."),
    ("ObjectPermission", "restrictedFields", "Use unreadableFields and uneditableFields"),
    ("ObjectRecordsPermissions", "restrictedFields", "Use unreadableFields and uneditableFields"),
    ("PageLayoutTab", "isOverridden", "isOverridden is deprecated"),
    ("PageLayoutWidget", "gridPosition", "Use `position` instead."),
    ("PageLayoutWidget", "isOverridden", "isOverridden is deprecated"),
    ("RichTextBody", "blocknote", "Use markdown or tiptap instead. This value is cleared whenever the field is written in another format."),
    ("Skill", "isCustom", "Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead."),
    ("TimelineActivityType", "action", "Use emit.on"),
    ("TimelineActivityType", "objectUniversalIdentifier", "Use emit.objectUniversalIdentifier"),
    ("View", "isCustom", "Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead."),
    ("View", "openRecordIn", "Superseded by objectMetadata.openRecordIn and the workspace member preference; kept one release for API compatibility, no longer read by the frontend."),
    ("ViewField", "isOverridden", "isOverridden is deprecated"),
    ("ViewFieldGroup", "isOverridden", "isOverridden is deprecated"),
    ("Workspace", "isInternalMessagesImportEnabled", "Use isInternalImportEnabled"),
    ("Workspace", "metadataVersion", "No longer used for metadata cache invalidation, will be removed"),
];

const ROOT_FIELD_DEPRECATIONS: &[(&str, &str, &str)] = &[
    ("Mutation", "enqueueJob", "Use enqueueJobs instead."),
    ("Mutation", "installMarketplaceApp", "Use installApplication instead"),
    ("Mutation", "triggerInstallApplicationJob", "Use triggerInstallApplication instead"),
    ("Mutation", "triggerUninstallApplicationJob", "Use triggerUninstallApplication instead"),
    ("Mutation", "uploadAppTarball", "Use createFileUpload with the AppTarball folder and completeAppTarballUpload, which send the tarball straight to file storage."),
    ("Mutation", "uploadApplicationFile", "Use createApplicationFileUploads and completeApplicationFileUploads, which send the files straight to file storage."),
    ("Mutation", "uploadFilesFieldFileByUniversalIdentifier", "Use createFileUpload with the FilesField folder and the fieldMetadataUniversalIdentifier, then completeFileUpload, which send the file straight to file storage."),
    ("Mutation", "uploadNewWorkspaceLogo", "Use createNewWorkspaceLogoUpload and completeNewWorkspaceLogoUpload, which send the logo straight to file storage."),
    ("Mutation", "uploadWorkspaceLogo", "Use createFileUpload with the CorePicture folder and completeWorkspaceLogoUpload, which send the logo straight to file storage."),
    ("Mutation", "uploadWorkspaceMemberProfilePicture", "Use createFileUpload with the CorePicture folder and completeWorkspaceMemberProfilePictureUpload, which send the picture straight to file storage."),
    ("Query", "listPlans", "Use billingPlans instead."),
];

const ARGUMENT_DEPRECATIONS: &[(&str, &str, &str, &str)] = &[(
    "Mutation",
    "uploadAppTarball",
    "universalIdentifier",
    "Ignored: the application universalIdentifier is read from the tarball manifest.",
)];

const INPUT_FIELD_DEPRECATIONS: &[(&str, &str, &str)] = &[
    (
        "CreateNavigationMenuItemInput",
        "folderId",
        "Use parentId instead.",
    ),
    ("EnqueueJobsInput", "payloads", "Use jobs instead."),
    (
        "IndexFilter",
        "isCustom",
        "Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead.",
    ),
    (
        "ListAppConnectionsInput",
        "visibility",
        "Use scope instead.",
    ),
    ("RunAgentInput", "messages", "Use input instead."),
    ("RunAgentInput", "prompt", "Use input instead."),
    (
        "UpdateNavigationMenuItemInput",
        "folderId",
        "Use parentId instead.",
    ),
    (
        "UpdateViewFieldGroupInputUpdates",
        "deletedAt",
        "Ignored: view field groups are no longer soft-deleted. Use destroyViewFieldGroup instead.",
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
    (
        "PageLayoutTabLayoutMode",
        &["GRID", "VERTICAL_LIST", "CANVAS"],
    ),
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
    (
        "AgentChatChannelAssignmentFilter",
        &["ANY", "ASSIGNED", "UNASSIGNED", "ASSIGNED_TO_ME"],
    ),
    (
        "AgentChatChannelThreadFilter",
        &["ANY", "NEEDS_INPUT", "MENTIONED"],
    ),
    ("AgentChatChannelThreadStatus", &["OPEN", "SNOOZED", "DONE"]),
    (
        "AgentChatInboxAction",
        &[
            "READ",
            "UNREAD",
            "ARCHIVE",
            "SNOOZE",
            "MOVE_TO_INBOX",
            "SUBSCRIBE",
            "UNSUBSCRIBE",
        ],
    ),
    (
        "AgentTurnStatus",
        &[
            "RUNNING",
            "WAITING_FOR_INPUT",
            "COMPLETED",
            "CANCELLED",
            "FAILED",
        ],
    ),
    (
        "AllMetadataName",
        &[
            "fieldMetadata",
            "fieldMetadataOption",
            "objectMetadata",
            "view",
            "viewField",
            "viewFieldGroup",
            "viewGroup",
            "viewSort",
            "rowLevelPermissionPredicate",
            "rowLevelPermissionPredicateGroup",
            "rowLevelPermissionRule",
            "viewFilterGroup",
            "index",
            "logicFunction",
            "viewFilter",
            "role",
            "roleTarget",
            "agent",
            "skill",
            "pageLayout",
            "pageLayoutWidget",
            "pageLayoutTab",
            "commandMenuItem",
            "navigationMenuItem",
            "rolePermissionFlag",
            "permissionFlag",
            "objectPermission",
            "fieldPermission",
            "frontComponent",
            "webhook",
            "applicationVariable",
            "connectionProvider",
            "messagingProvider",
            "mcpServer",
            "searchFieldMetadata",
            "timelineActivityType",
            "settingsMenuItem",
            "relatedRecordPath",
            "validationRule",
            "workflow",
            "workflowVersion",
            "agentChatChannel",
            "agentChatChannelRole",
        ],
    ),
    ("AppKeyValueScope", &["WORKSPACE", "SERVER"]),
    (
        "ApplicationExportCoverageStatus",
        &[
            "EXPORTED",
            "ENGINE_DERIVED",
            "EXCLUDED",
            "UNSUPPORTED",
            "FOREIGN_OWNED",
        ],
    ),
    (
        "ApplicationHealthStatus",
        &[
            "OK", "SUCCESS", "INFO", "WARNING", "ERROR", "NEUTRAL", "UNKNOWN",
        ],
    ),
    (
        "ApplicationRegistrationSourceType",
        &["NPM", "TARBALL", "LOCAL", "OAUTH_ONLY", "BUNDLED"],
    ),
    ("ApplicationVariableScope", &["WORKSPACE", "USER"]),
    ("AxisNameDisplay", &["NONE", "X", "Y", "BOTH"]),
    ("BarChartGroupMode", &["STACKED", "GROUPED"]),
    ("BarChartLayout", &["VERTICAL", "HORIZONTAL"]),
    (
        "BillingPlanKey",
        &["PRO", "ENTERPRISE", "PRO_V2", "ORGANIZATION_V2"],
    ),
    (
        "BillingProductKey",
        &["BASE_PRODUCT", "RESOURCE_CREDIT", "APPLICATION"],
    ),
    (
        "CalendarChannelContactAutoCreationPolicy",
        &[
            "AS_PARTICIPANT_AND_ORGANIZER",
            "AS_PARTICIPANT",
            "AS_ORGANIZER",
            "NONE",
        ],
    ),
    (
        "CalendarChannelSyncStage",
        &[
            "PENDING_CONFIGURATION",
            "CALENDAR_EVENT_LIST_FETCH_PENDING",
            "CALENDAR_EVENT_LIST_FETCH_SCHEDULED",
            "CALENDAR_EVENT_LIST_FETCH_ONGOING",
            "CALENDAR_EVENTS_IMPORT_PENDING",
            "CALENDAR_EVENTS_IMPORT_SCHEDULED",
            "CALENDAR_EVENTS_IMPORT_ONGOING",
            "FAILED",
        ],
    ),
    (
        "CalendarChannelSyncStatus",
        &[
            "NOT_SYNCED",
            "ONGOING",
            "ACTIVE",
            "FAILED_INSUFFICIENT_PERMISSIONS",
            "FAILED_UNKNOWN",
        ],
    ),
    (
        "CalendarChannelVisibility",
        &["METADATA", "SHARE_EVERYTHING"],
    ),
    ("CaptchaDriverType", &["GOOGLE_RECAPTCHA", "TURNSTILE"]),
    ("ChartNumberFormat", &["SHORT", "FULL"]),
    (
        "CommandMenuItemAvailabilityType",
        &[
            "GLOBAL",
            "GLOBAL_OBJECT_CONTEXT",
            "RECORD_SELECTION",
            "FALLBACK",
        ],
    ),
    ("ConnectedAccountScope", &["USER", "WORKSPACE"]),
    ("ConnectionProviderScope", &["WORKSPACE", "USER"]),
    (
        "DatabaseEventAction",
        &[
            "CREATED",
            "UPDATED",
            "DELETED",
            "DESTROYED",
            "RESTORED",
            "UPSERTED",
        ],
    ),
    ("EmailConnectionSecurity", &["NONE", "STARTTLS", "SSL_TLS"]),
    (
        "EmailingDomainStatus",
        &["PENDING", "VERIFIED", "FAILED", "TEMPORARY_FAILURE"],
    ),
    (
        "EmailingDomainTenantStatus",
        &["ACTIVE", "PAUSED", "SANDBOX"],
    ),
    (
        "EngineComponentKey",
        &[
            "NAVIGATE_TO_NEXT_RECORD",
            "NAVIGATE_TO_PREVIOUS_RECORD",
            "CREATE_NEW_RECORD",
            "DELETE_RECORDS",
            "RESTORE_RECORDS",
            "DESTROY_RECORDS",
            "ADD_TO_FAVORITES",
            "REMOVE_FROM_FAVORITES",
            "EXPORT_RECORDS",
            "UPDATE_MULTIPLE_RECORDS",
            "MERGE_MULTIPLE_RECORDS",
            "MERGE_WITH_RECORD",
            "IMPORT_RECORDS",
            "EXPORT_VIEW",
            "SEE_DELETED_RECORDS",
            "CREATE_NEW_VIEW",
            "HIDE_DELETED_RECORDS",
            "EDIT_RECORD_PAGE_LAYOUT",
            "EDIT_DASHBOARD_LAYOUT",
            "SAVE_DASHBOARD_LAYOUT",
            "CANCEL_DASHBOARD_LAYOUT",
            "DUPLICATE_DASHBOARD",
            "DUPLICATE_MESSAGE_LIST",
            "ADD_TO_MESSAGE_LIST",
            "ADD_VIEW_TO_MESSAGE_LIST",
            "ACTIVATE_WORKFLOW",
            "DEACTIVATE_WORKFLOW",
            "DISCARD_DRAFT_WORKFLOW",
            "TEST_WORKFLOW",
            "SEE_ACTIVE_VERSION_WORKFLOW",
            "SEE_RUNS_WORKFLOW",
            "SEE_VERSIONS_WORKFLOW",
            "ADD_NODE_WORKFLOW",
            "TIDY_UP_WORKFLOW",
            "DUPLICATE_WORKFLOW",
            "TOGGLE_WORKFLOW_VISIBILITY",
            "SEE_WORKFLOW_WORKFLOW_RUN",
            "STOP_WORKFLOW_RUN",
            "RETRY_WORKFLOW_RUN",
            "SEE_RUNS_WORKFLOW_VERSION",
            "SEE_WORKFLOW_WORKFLOW_VERSION",
            "USE_AS_DRAFT_WORKFLOW_VERSION",
            "SEE_VERSIONS_WORKFLOW_VERSION",
            "SEARCH_RECORDS",
            "SEARCH_RECORDS_FALLBACK",
            "ASK_AI",
            "VIEW_PREVIOUS_AI_CHATS",
            "NEW_AI_CHAT",
            "SHARE_RECORD",
            "MARK_AI_CHAT_AS_READ",
            "MARK_AI_CHAT_AS_UNREAD",
            "MARK_AI_CHAT_AS_DONE",
            "REOPEN_AI_CHAT",
            "SNOOZE_AI_CHAT",
            "SUBSCRIBE_TO_AI_CHAT",
            "UNSUBSCRIBE_FROM_AI_CHAT",
            "ASSIGN_AI_CHAT",
            "NAVIGATION",
            "TRIGGER_WORKFLOW_VERSION",
            "FRONT_COMPONENT_RENDERER",
            "REPLY_TO_EMAIL_THREAD",
            "COMPOSE_EMAIL",
            "COMPOSE_CAMPAIGN",
            "SEND_MESSAGE_CAMPAIGN",
            "SEND_MESSAGE_CAMPAIGN_TEST",
            "CANCEL_MESSAGE_CAMPAIGN",
            "DUPLICATE_MESSAGE_CAMPAIGN",
            "EMAIL_BLOCK_SETTINGS",
            "EMAIL_PAGE_STYLE",
            "GO_TO_PEOPLE",
            "GO_TO_COMPANIES",
            "GO_TO_DASHBOARDS",
            "GO_TO_OPPORTUNITIES",
            "GO_TO_SETTINGS",
            "GO_TO_TASKS",
            "GO_TO_NOTES",
            "GO_TO_WORKFLOWS",
            "GO_TO_RUNS",
            "DELETE_SINGLE_RECORD",
            "DELETE_MULTIPLE_RECORDS",
            "RESTORE_SINGLE_RECORD",
            "RESTORE_MULTIPLE_RECORDS",
            "DESTROY_SINGLE_RECORD",
            "DESTROY_MULTIPLE_RECORDS",
            "EXPORT_FROM_RECORD_INDEX",
            "EXPORT_FROM_RECORD_SHOW",
            "EXPORT_MULTIPLE_RECORDS",
        ],
    ),
    ("EventLogFilterOperand", &["IS", "IS_NOT"]),
    (
        "EventLogTable",
        &[
            "WORKSPACE_EVENT",
            "PAGEVIEW",
            "OBJECT_EVENT",
            "USAGE_EVENT",
            "APPLICATION_LOG",
        ],
    ),
    (
        "FieldDisplayMode",
        &["CARD", "EDITOR", "FIELD", "VIEW", "TABLE"],
    ),
    (
        "FileFolder",
        &[
            "RecordExport",
            "CorePicture",
            "AgentChat",
            "BuiltLogicFunction",
            "BuiltFrontComponent",
            "PublicAsset",
            "Source",
            "FilesField",
            "Dependencies",
            "Workflow",
            "EmailAttachment",
            "EmailImage",
            "AppTarball",
            "GeneratedSdkClient",
            "Dpa",
            "WorkspaceDataExport",
        ],
    ),
    (
        "GettingStartedStepActionKey",
        &[
            "CONNECT_MAILBOX",
            "IMPORT_DATA",
            "CUSTOMIZE_DATA_MODEL",
            "INSTALL_APP",
            "INVITE_TEAM",
            "BOOK_CALL",
            "HANDOVER_DEALS",
            "FOLLOW_UP_DEALS",
        ],
    ),
    ("GettingStartedStepKind", &["CUSTOM", "PROMPT", "WORKFLOW"]),
    (
        "GraphOrderBy",
        &[
            "FIELD_ASC",
            "FIELD_DESC",
            "FIELD_POSITION_ASC",
            "FIELD_POSITION_DESC",
            "VALUE_ASC",
            "VALUE_DESC",
            "MANUAL",
        ],
    ),
    ("IdentityProviderType", &["OIDC", "SAML"]),
    (
        "JobState",
        &[
            "COMPLETED",
            "FAILED",
            "ACTIVE",
            "WAITING",
            "DELAYED",
            "PRIORITIZED",
            "WAITING_CHILDREN",
        ],
    ),
    ("LogicFunctionExecutionMode", &["LIVE", "PREBUILT"]),
    (
        "LogicFunctionExecutionStatus",
        &["IDLE", "SUCCESS", "ERROR"],
    ),
    (
        "MessageChannelContactAutoCreationPolicy",
        &["SENT_AND_RECEIVED", "SENT", "NONE"],
    ),
    (
        "MessageChannelPendingGroupEmailsAction",
        &["GROUP_EMAILS_DELETION", "GROUP_EMAILS_IMPORT", "NONE"],
    ),
    (
        "MessageChannelSyncStage",
        &[
            "PENDING_CONFIGURATION",
            "MESSAGE_LIST_FETCH_PENDING",
            "MESSAGE_LIST_FETCH_SCHEDULED",
            "MESSAGE_LIST_FETCH_ONGOING",
            "MESSAGES_IMPORT_PENDING",
            "MESSAGES_IMPORT_SCHEDULED",
            "MESSAGES_IMPORT_ONGOING",
            "FAILED",
        ],
    ),
    (
        "MessageChannelSyncStatus",
        &[
            "NOT_SYNCED",
            "ONGOING",
            "ACTIVE",
            "FAILED_INSUFFICIENT_PERMISSIONS",
            "FAILED_UNKNOWN",
        ],
    ),
    (
        "MessageChannelType",
        &["EMAIL", "SMS", "EMAIL_GROUP", "APP"],
    ),
    (
        "MessageChannelVisibility",
        &["METADATA", "SUBJECT", "SHARE_EVERYTHING"],
    ),
    (
        "MessageFolderImportPolicy",
        &["ALL_FOLDERS", "SELECTED_FOLDERS"],
    ),
    (
        "MessageFolderPendingSyncAction",
        &["FOLDER_DELETION", "FOLDER_IMPORT", "NONE"],
    ),
    (
        "MessageParticipantRole",
        &["FROM", "TO", "CC", "BCC", "REPLY_TO"],
    ),
    (
        "MessageSuppressionReason",
        &["BOUNCE", "COMPLAINT", "UNSUBSCRIBE", "TRACKING"],
    ),
    ("MessageSuppressionSource", &["WEBHOOK", "SYSTEM"]),
    ("MetadataEventAction", &["CREATED", "UPDATED", "DELETED"]),
    (
        "MetadataTranslationProvenance",
        &["WORKSPACE", "SHIPPED", "INHERITED"],
    ),
    (
        "ModelFamily",
        &["GPT", "CLAUDE", "GEMINI", "MISTRAL", "GROK"],
    ),
    (
        "NavigationMenuItemType",
        &[
            "VIEW",
            "FOLDER",
            "LINK",
            "OBJECT",
            "RECORD",
            "PAGE_LAYOUT",
            "AGENT_CHAT_CHANNEL",
            "NATIVE_PAGE",
            "WORKFLOW",
            "AGENT",
            "TAB",
            "SECTION",
        ],
    ),
    (
        "ObjectRecordGroupByDateGranularity",
        &[
            "DAY",
            "MONTH",
            "QUARTER",
            "YEAR",
            "WEEK",
            "DAY_OF_THE_WEEK",
            "MONTH_OF_THE_YEAR",
            "QUARTER_OF_THE_YEAR",
            "NONE",
        ],
    ),
    (
        "OnboardingStatus",
        &[
            "PLAN_REQUIRED",
            "WORKSPACE_ACTIVATION",
            "PROFILE_CREATION",
            "SYNC_EMAIL",
            "INVITE_TEAM",
            "BOOK_CALL",
            "COMPLETED",
        ],
    ),
    ("OpenRecordIn", &["SIDE_PANEL", "RECORD_PAGE"]),
    (
        "PageLayoutWidgetVerticalListHeightBehavior",
        &["FIT_CONTENT", "TAB_VIEWPORT"],
    ),
    (
        "PermissionFlagType",
        &[
            "API_KEYS_AND_WEBHOOKS",
            "WORKSPACE",
            "WORKSPACE_MEMBERS",
            "ROLES",
            "DATA_MODEL",
            "SECURITY",
            "WORKFLOWS",
            "IMPERSONATE",
            "SSO_BYPASS",
            "APPLICATIONS",
            "MARKETPLACE_APPS",
            "LAYOUTS",
            "BILLING",
            "AI_SETTINGS",
            "AI",
            "VIEWS",
            "UPLOAD_FILE",
            "DOWNLOAD_FILE",
            "SEND_EMAIL_TOOL",
            "CREATE_CALENDAR_EVENT_TOOL",
            "HTTP_REQUEST_TOOL",
            "CODE_INTERPRETER_TOOL",
            "IMPORT_CSV",
            "EXPORT_CSV",
            "CONNECTED_ACCOUNTS",
            "PROFILE_INFORMATION",
            "READ_PRIVATE_CHANNELS",
        ],
    ),
    (
        "RecordShareAccessLevel",
        &["NONE", "READ", "READ_WRITE", "FULL"],
    ),
    (
        "RecordSharePrincipalType",
        &["EVERYONE", "WORKSPACE_MEMBER", "ROLE"],
    ),
    (
        "RecordShareRowCause",
        &["OWNER", "MANUAL", "RULE", "APPLICATION"],
    ),
    ("RelationType", &["ONE_TO_MANY", "MANY_TO_ONE"]),
    (
        "RowLevelPermissionPredicateGroupLogicalOperator",
        &["AND", "OR"],
    ),
    (
        "RowLevelPermissionPredicateOperand",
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
    ("RunAgentMessageRole", &["user", "assistant"]),
    (
        "SSOIdentityProviderStatus",
        &["Active", "Inactive", "Error"],
    ),
    ("SettingsMenuItemScope", &["WORKSPACE", "USER"]),
    ("SupportDriver", &["NONE", "FRONT"]),
    (
        "UnsubscribeHostnameStatus",
        &["PENDING", "ACTIVE", "FAILED"],
    ),
    ("UnsubscribeTopicVisibility", &["PUBLIC", "PRIVATE"]),
    (
        "UsageOperationType",
        &[
            "ALL",
            "AI_CHAT_TOKEN",
            "AI_WORKFLOW_TOKEN",
            "WORKFLOW_EXECUTION",
            "CODE_EXECUTION",
            "WEB_SEARCH",
            "AI_WORKFLOW_WEB_SEARCH",
            "CALL_RECORDING",
            "EMAIL_SEND",
            "MESSAGE_CAMPAIGN_SEND",
            "APP_OPERATION",
            "API_REQUEST",
            "WEBHOOK_CALL",
            "STORAGE_FILE",
            "RECORD_WRITE",
            "SUBSCRIPTION",
        ],
    ),
    (
        "UsageResourceType",
        &[
            "ALL",
            "AI",
            "WORKFLOW",
            "APP",
            "STORAGE",
            "API",
            "LOGIC_FUNCTION",
            "EMAIL",
            "WEBHOOK",
            "RECORD",
        ],
    ),
    (
        "UsageUnit",
        &[
            "CREDIT",
            "USER_CREDIT",
            "TOKEN",
            "INVOCATION",
            "MINUTE",
            "MILLISECOND",
            "BYTE",
            "FILE",
            "REQUEST",
            "SEAT",
            "RECORD",
            "COMPLEXITY",
        ],
    ),
    ("ViewFilterGroupLogicalOperator", &["AND", "OR", "NOT"]),
    (
        "WidgetConfigurationType",
        &[
            "AGGREGATE_CHART",
            "PIE_CHART",
            "BAR_CHART",
            "LINE_CHART",
            "IFRAME",
            "STANDALONE_RICH_TEXT",
            "VIEW",
            "FIELD",
            "FIELDS",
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
    (
        "WorkflowActionType",
        &[
            "CODE",
            "LOGIC_FUNCTION",
            "MCP_TOOL",
            "SEND_EMAIL",
            "SEND_CHAT_MESSAGE",
            "DRAFT_EMAIL",
            "CREATE_CALENDAR_EVENT",
            "CREATE_RECORD",
            "UPDATE_RECORD",
            "DELETE_RECORD",
            "UPSERT_RECORD",
            "FIND_RECORDS",
            "PICK_RECORD",
            "FORM",
            "FILTER",
            "IF_ELSE",
            "HTTP_REQUEST",
            "AI_AGENT",
            "CLASSIFY",
            "ITERATOR",
            "EMPTY",
            "DELAY",
            "WAIT_FOR_EVENT",
        ],
    ),
    (
        "WorkspaceCompanyEnrichmentOutcome",
        &["matched", "unavailable", "transientError"],
    ),
    (
        "WorkspaceMemberDateFormatEnum",
        &["SYSTEM", "MONTH_FIRST", "DAY_FIRST", "YEAR_FIRST"],
    ),
    (
        "WorkspaceMemberNumberFormatEnum",
        &[
            "SYSTEM",
            "COMMAS_AND_DOT",
            "SPACES_AND_COMMA",
            "DOTS_AND_COMMA",
            "APOSTROPHE_AND_DOT",
        ],
    ),
    (
        "WorkspaceMemberTimeFormatEnum",
        &["SYSTEM", "HOUR_12", "HOUR_24"],
    ),
    (
        "WorkspacePersonEnrichmentOutcome",
        &["matched", "unavailable", "transientError"],
    ),
    (
        "WorkspaceSetupChatOutcome",
        &["STARTED", "ALREADY_STARTED", "UNAVAILABLE"],
    ),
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
            (
                "isCustom",
                "BooleanFieldComparison",
                false,
                "I:BooleanFieldComparison",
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
    (
        "ActivateWorkspaceInput",
        &[("displayName", "String", false, "")],
    ),
    ("AgentIdInput", &[("id", "UUID!", true, "")]),
    (
        "AiChatAssistantProfileInput",
        &[
            ("displayName", "String", false, ""),
            ("avatarShape", "String", false, ""),
            ("avatarColor", "String", false, ""),
            ("avatarFace", "String", false, ""),
            ("isAvatarAnimated", "Boolean", false, ""),
        ],
    ),
    (
        "AiDataPolicyInput",
        &[
            ("requiredDataResidencyRegion", "String", false, ""),
            ("isZeroDataRetentionRequired", "Boolean!", true, ""),
            (
                "isProductImprovementDataSharingEnabled",
                "Boolean",
                false,
                "",
            ),
        ],
    ),
    (
        "AppMessageAttachmentInput",
        &[
            ("fileId", "UUID!", true, ""),
            ("label", "String!", true, ""),
        ],
    ),
    (
        "AppMessageFolderInput",
        &[
            ("externalId", "String!", true, ""),
            ("name", "String!", true, ""),
            ("isSynced", "Boolean", false, ""),
        ],
    ),
    (
        "AppMessageInput",
        &[
            ("externalId", "String!", true, ""),
            ("threadExternalId", "String!", true, ""),
            ("subject", "String", false, ""),
            ("text", "String!", true, ""),
            ("receivedAt", "DateTime!", true, ""),
            (
                "participants",
                "[AppMessageParticipantInput!]!",
                true,
                "I:AppMessageParticipantInput",
            ),
            ("folderExternalIds", "[String!]", false, ""),
            (
                "attachments",
                "[AppMessageAttachmentInput!]",
                false,
                "I:AppMessageAttachmentInput",
            ),
        ],
    ),
    (
        "AppMessageParticipantInput",
        &[
            (
                "role",
                "MessageParticipantRole!",
                true,
                "E:MessageParticipantRole",
            ),
            ("handle", "String!", true, ""),
            ("displayName", "String", false, ""),
            ("personId", "UUID", false, ""),
            ("workspaceMemberId", "UUID", false, ""),
        ],
    ),
    (
        "ApplicationFileUploadRequestInput",
        &[
            ("fileFolder", "FileFolder!", true, "E:FileFolder"),
            ("filePath", "String!", true, ""),
            ("size", "Int!", true, ""),
        ],
    ),
    (
        "ArchiveInboxThreadInput",
        &[
            ("threadId", "UUID!", true, ""),
            ("workspaceMemberIds", "[UUID!]", false, ""),
        ],
    ),
    (
        "CancelMessageCampaignInput",
        &[("campaignId", "String!", true, "")],
    ),
    (
        "ConnectApplicationWithApiKeyInput",
        &[
            ("applicationId", "UUID!", true, ""),
            ("providerName", "String!", true, ""),
            ("apiKey", "String!", true, ""),
            ("reconnectingConnectedAccountId", "UUID", false, ""),
        ],
    ),
    (
        "ConnectionParametersInput",
        &[
            ("host", "String!", true, ""),
            ("port", "Float!", true, ""),
            ("username", "String", false, ""),
            ("password", "String", false, ""),
            (
                "connectionSecurity",
                "EmailConnectionSecurity",
                false,
                "E:EmailConnectionSecurity",
            ),
        ],
    ),
    (
        "CreateAgentChatChannelInput",
        &[
            ("name", "String!", true, ""),
            ("icon", "String", false, ""),
            ("color", "String", false, ""),
            ("roleIds", "[UUID!]!", true, ""),
        ],
    ),
    (
        "CreateAgentInput",
        &[
            ("name", "String", false, ""),
            ("label", "String!", true, ""),
            ("icon", "String", false, ""),
            ("avatarColor", "String", false, ""),
            ("avatarShape", "String", false, ""),
            ("description", "String", false, ""),
            ("prompt", "String!", true, ""),
            ("modelId", "String!", true, ""),
            ("roleId", "UUID", false, ""),
            ("responseFormat", "JSON", false, ""),
            ("modelConfiguration", "JSON", false, ""),
            ("triggers", "[JSON!]", false, ""),
            ("isPrivate", "Boolean", false, ""),
        ],
    ),
    (
        "CreateApiKeyInput",
        &[
            // The order is the reference's own `__type(name: "CreateApiKeyInput").inputFields` order,
            // which is what decides the sentence its validator answers for an empty input:
            // `Field "CreateApiKeyInput.name" of required type "String!" was not provided.`
            ("name", "String!", true, ""),
            ("expiresAt", "String!", true, ""),
            ("revokedAt", "String", false, ""),
            ("roleId", "UUID!", true, ""),
        ],
    ),
    (
        "CreateAppMessageChannelInput",
        &[
            ("connectedAccountId", "UUID!", true, ""),
            ("handle", "String!", true, ""),
            ("displayName", "String", false, ""),
            (
                "visibility",
                "MessageChannelVisibility!",
                true,
                "E:MessageChannelVisibility",
            ),
            (
                "participantHandleFieldUniversalIdentifier",
                "UUID",
                false,
                "",
            ),
            ("messagingProviderUniversalIdentifier", "UUID", false, ""),
        ],
    ),
    (
        "CreateApplicationRegistrationInput",
        &[
            ("name", "String!", true, ""),
            ("universalIdentifier", "String", false, ""),
            ("oAuthRedirectUris", "[String!]", false, ""),
            ("oAuthScopes", "[String!]", false, ""),
        ],
    ),
    (
        "CreateApprovedAccessDomainInput",
        &[
            ("domain", "String!", true, ""),
            ("email", "String!", true, ""),
        ],
    ),
    (
        "CreateCalendarEventInput",
        &[
            ("connectedAccountId", "String!", true, ""),
            ("title", "String!", true, ""),
            ("description", "String", false, ""),
            ("location", "String", false, ""),
            ("startsAt", "String!", true, ""),
            ("endsAt", "String!", true, ""),
            ("isFullDay", "Boolean", false, ""),
            ("timeZone", "String", false, ""),
            ("attendees", "String", false, ""),
            ("sendInvitations", "Boolean", false, ""),
            ("addConferencing", "Boolean", false, ""),
        ],
    ),
    (
        "CreateCommandMenuItemInput",
        &[
            ("workflowVersionId", "UUID", false, ""),
            ("coreWorkflowVersionId", "UUID", false, ""),
            ("frontComponentId", "UUID", false, ""),
            (
                "engineComponentKey",
                "EngineComponentKey!",
                true,
                "E:EngineComponentKey",
            ),
            ("label", "String!", true, ""),
            ("icon", "String", false, ""),
            ("shortLabel", "String", false, ""),
            ("position", "Float", false, ""),
            ("isPinned", "Boolean", false, ""),
            (
                "availabilityType",
                "CommandMenuItemAvailabilityType",
                false,
                "E:CommandMenuItemAvailabilityType",
            ),
            ("hotKeys", "[String!]", false, ""),
            ("conditionalAvailabilityExpression", "String", false, ""),
            ("conditionalPinnedExpression", "String", false, ""),
            ("availabilityObjectMetadataId", "UUID", false, ""),
            ("availabilityCoreObjectName", "String", false, ""),
            ("payload", "JSON", false, ""),
            ("navigationTargetObjectMetadataId", "UUID", false, ""),
            ("pageLayoutId", "UUID", false, ""),
        ],
    ),
    (
        "CreateEmailGroupChannelInput",
        &[
            ("handle", "String!", true, ""),
            ("displayName", "String", false, ""),
        ],
    ),
    (
        "CreateEmailingDomainInput",
        &[("domain", "String!", true, "")],
    ),
    (
        "CreateFrontComponentInput",
        &[
            ("id", "UUID", false, ""),
            ("name", "String!", true, ""),
            ("description", "String", false, ""),
            ("sourceComponentPath", "String!", true, ""),
            ("builtComponentPath", "String!", true, ""),
            ("componentName", "String!", true, ""),
            ("builtComponentChecksum", "String!", true, ""),
        ],
    ),
    (
        "CreateLogicFunctionFromSourceInput",
        &[
            ("id", "UUID", false, ""),
            ("universalIdentifier", "UUID", false, ""),
            ("name", "String!", true, ""),
            ("description", "String", false, ""),
            ("timeoutSeconds", "Float", false, ""),
            ("source", "JSON", false, ""),
            ("cronTriggerSettings", "JSON", false, ""),
            ("databaseEventTriggerSettings", "JSON", false, ""),
            ("httpRouteTriggerSettings", "JSON", false, ""),
            ("serverRouteTriggerSettings", "JSON", false, ""),
            ("toolTriggerSettings", "JSON", false, ""),
            ("workflowActionTriggerSettings", "JSON", false, ""),
        ],
    ),
    (
        "CreateMcpServerInput",
        &[
            ("id", "UUID", false, ""),
            ("name", "String!", true, ""),
            ("label", "String!", true, ""),
            ("url", "String!", true, ""),
            ("connectionProviderId", "UUID", false, ""),
            ("isActive", "Boolean", false, ""),
            (
                "signInScope",
                "ConnectionProviderScope",
                false,
                "E:ConnectionProviderScope",
            ),
        ],
    ),
    (
        "CreateMessageSuppressionInput",
        &[
            ("emailAddress", "String!", true, ""),
            ("unsubscribeTopicId", "UUID", false, ""),
        ],
    ),
    (
        "CreateNavigationMenuItemInput",
        &[
            ("id", "UUID", false, ""),
            ("userWorkspaceId", "UUID", false, ""),
            ("targetRecordId", "UUID", false, ""),
            ("targetObjectMetadataId", "UUID", false, ""),
            ("viewId", "UUID", false, ""),
            (
                "type",
                "NavigationMenuItemType!",
                true,
                "E:NavigationMenuItemType",
            ),
            ("name", "String", false, ""),
            ("link", "String", false, ""),
            ("nativePageKey", "String", false, ""),
            ("builtInSectionKey", "String", false, ""),
            ("icon", "String", false, ""),
            ("color", "String", false, ""),
            ("parentId", "UUID", false, ""),
            ("folderId", "UUID", false, ""),
            ("pageLayoutId", "UUID", false, ""),
            ("agentChatChannelId", "UUID", false, ""),
            ("workflowId", "UUID", false, ""),
            ("agentId", "UUID", false, ""),
            ("position", "Float", false, ""),
        ],
    ),
    (
        "CreateRecordExportInput",
        &[
            ("objectMetadataId", "UUID!", true, ""),
            ("fieldMetadataIds", "[UUID!]!", true, ""),
            ("filter", "JSON", false, ""),
            ("orderBy", "JSON", false, ""),
        ],
    ),
    (
        "CreateRelatedRecordPathInput",
        &[
            ("objectMetadataId", "UUID", false, ""),
            ("firstFieldMetadataId", "UUID", false, ""),
            ("secondFieldMetadataId", "UUID", false, ""),
            ("thirdFieldMetadataId", "UUID", false, ""),
            ("isInherent", "Boolean", false, ""),
        ],
    ),
    (
        "CreateRoleInput",
        &[
            ("id", "String", false, ""),
            ("label", "String!", true, ""),
            ("description", "String", false, ""),
            ("icon", "String", false, ""),
            ("canUpdateAllSettings", "Boolean", false, ""),
            ("canAccessAllTools", "Boolean", false, ""),
            ("canAccessAllAgentChatChannels", "Boolean", false, ""),
            ("canReadAllObjectRecords", "Boolean", false, ""),
            ("canUpdateAllObjectRecords", "Boolean", false, ""),
            ("canSoftDeleteAllObjectRecords", "Boolean", false, ""),
            ("canDestroyAllObjectRecords", "Boolean", false, ""),
            ("canBeAssignedToUsers", "Boolean", false, ""),
            ("canBeAssignedToAgents", "Boolean", false, ""),
            ("canBeAssignedToApiKeys", "Boolean", false, ""),
        ],
    ),
    (
        "CreateSkillInput",
        &[
            ("id", "UUID", false, ""),
            ("name", "String!", true, ""),
            ("label", "String!", true, ""),
            ("icon", "String", false, ""),
            ("description", "String", false, ""),
            ("content", "String!", true, ""),
        ],
    ),
    (
        "CreateUnsubscribeTopicInput",
        &[
            ("name", "String!", true, ""),
            ("description", "String", false, ""),
            (
                "visibility",
                "UnsubscribeTopicVisibility",
                false,
                "E:UnsubscribeTopicVisibility",
            ),
        ],
    ),
    (
        "CreateUsageLimitInput",
        &[
            (
                "resourceType",
                "UsageResourceType!",
                true,
                "E:UsageResourceType",
            ),
            (
                "operationType",
                "UsageOperationType!",
                true,
                "E:UsageOperationType",
            ),
            ("spenderType", "String!", true, ""),
            ("spenderId", "String", false, ""),
            ("limitKind", "String!", true, ""),
            ("periodCount", "Int!", true, ""),
            ("periodUnit", "String!", true, ""),
            ("unit", "UsageUnit!", true, "E:UsageUnit"),
            ("limitValue", "BigInt!", true, ""),
            ("burstValue", "BigInt", false, ""),
        ],
    ),
    (
        "CreateViewFieldGroupInput",
        &[
            ("id", "UUID", false, ""),
            ("name", "String!", true, ""),
            ("viewId", "UUID!", true, ""),
            ("position", "Float", false, ""),
            ("isVisible", "Boolean", false, ""),
        ],
    ),
    (
        "CreateViewFilterGroupInput",
        &[
            ("id", "UUID", false, ""),
            ("parentViewFilterGroupId", "UUID", false, ""),
            (
                "logicalOperator",
                "ViewFilterGroupLogicalOperator",
                false,
                "E:ViewFilterGroupLogicalOperator",
            ),
            ("positionInViewFilterGroup", "Float", false, ""),
            ("viewId", "UUID!", true, ""),
        ],
    ),
    (
        "CreateViewGroupInput",
        &[
            ("id", "UUID", false, ""),
            ("isVisible", "Boolean", false, ""),
            ("fieldValue", "String!", true, ""),
            ("position", "Float", false, ""),
            ("viewId", "UUID!", true, ""),
        ],
    ),
    (
        "DeleteApprovedAccessDomainInput",
        &[("id", "UUID!", true, "")],
    ),
    (
        "DeleteSsoInput",
        &[("identityProviderId", "UUID!", true, "")],
    ),
    ("DeleteViewFieldGroupInput", &[("id", "UUID!", true, "")]),
    ("DeleteViewFilterInput", &[("id", "UUID!", true, "")]),
    ("DeleteViewGroupInput", &[("id", "UUID!", true, "")]),
    ("DeleteViewSortInput", &[("id", "UUID!", true, "")]),
    ("DestroyViewFieldGroupInput", &[("id", "UUID!", true, "")]),
    ("DestroyViewFieldInput", &[("id", "UUID!", true, "")]),
    ("DestroyViewFilterInput", &[("id", "UUID!", true, "")]),
    ("DestroyViewGroupInput", &[("id", "UUID!", true, "")]),
    ("DestroyViewSortInput", &[("id", "UUID!", true, "")]),
    (
        "EditSsoInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "status",
                "SSOIdentityProviderStatus!",
                true,
                "E:SSOIdentityProviderStatus",
            ),
        ],
    ),
    (
        "EmailAccountConnectionParameters",
        &[
            ("name", "String", false, ""),
            (
                "IMAP",
                "ConnectionParametersInput",
                false,
                "I:ConnectionParametersInput",
            ),
            (
                "SMTP",
                "ConnectionParametersInput",
                false,
                "I:ConnectionParametersInput",
            ),
            (
                "CALDAV",
                "ConnectionParametersInput",
                false,
                "I:ConnectionParametersInput",
            ),
        ],
    ),
    (
        "EnqueueJobInput",
        &[
            ("logicFunctionUniversalIdentifier", "String!", true, ""),
            ("payload", "JSON", false, ""),
            ("jobId", "String", false, ""),
            ("retryLimit", "Int", false, ""),
            ("delayMs", "Int", false, ""),
        ],
    ),
    (
        "EnqueueJobItemInput",
        &[
            ("payload", "JSON", false, ""),
            ("jobId", "String", false, ""),
        ],
    ),
    (
        "EnqueueJobsInput",
        &[
            ("logicFunctionUniversalIdentifier", "String!", true, ""),
            ("payloads", "[JSON!]", false, ""),
            (
                "jobs",
                "[EnqueueJobItemInput!]",
                false,
                "I:EnqueueJobItemInput",
            ),
            ("retryLimit", "Int", false, ""),
            ("delayMs", "Int", false, ""),
        ],
    ),
    (
        "EventLogDateRangeInput",
        &[
            ("start", "DateTime", false, ""),
            ("end", "DateTime", false, ""),
        ],
    ),
    (
        "EventLogFieldFilterInput",
        &[
            ("field", "String!", true, ""),
            (
                "operand",
                "EventLogFilterOperand!",
                true,
                "E:EventLogFilterOperand",
            ),
            ("values", "[String!]!", true, ""),
        ],
    ),
    (
        "EventLogFiltersInput",
        &[
            ("eventType", "String", false, ""),
            ("userWorkspaceId", "String", false, ""),
            (
                "dateRange",
                "EventLogDateRangeInput",
                false,
                "I:EventLogDateRangeInput",
            ),
            ("recordId", "String", false, ""),
            ("objectMetadataId", "String", false, ""),
            (
                "fieldFilters",
                "[EventLogFieldFilterInput!]",
                false,
                "I:EventLogFieldFilterInput",
            ),
        ],
    ),
    (
        "EventLogQueryInput",
        &[
            ("table", "EventLogTable!", true, "E:EventLogTable"),
            (
                "filters",
                "EventLogFiltersInput",
                false,
                "I:EventLogFiltersInput",
            ),
            ("first", "Int", false, ""),
            ("after", "String", false, ""),
        ],
    ),
    (
        "ExecuteOneLogicFunctionInput",
        &[("id", "UUID!", true, ""), ("payload", "JSON!", true, "")],
    ),
    (
        "FieldPermissionInput",
        &[
            ("objectMetadataId", "UUID!", true, ""),
            ("fieldMetadataId", "UUID!", true, ""),
            ("rowLevelPermissionPredicateGroupId", "UUID", false, ""),
            ("canReadFieldValue", "Boolean", false, ""),
            ("canUpdateFieldValue", "Boolean", false, ""),
        ],
    ),
    (
        "FileAttachmentInput",
        &[("id", "UUID!", true, ""), ("filename", "String!", true, "")],
    ),
    (
        "FindMessageSuppressionsInput",
        &[
            (
                "reason",
                "MessageSuppressionReason",
                false,
                "E:MessageSuppressionReason",
            ),
            ("searchTerm", "String", false, ""),
            ("unsubscribeTopicId", "UUID", false, ""),
            ("limit", "Int!", true, ""),
            ("offset", "Int!", true, ""),
        ],
    ),
    (
        "GenerateInput",
        &[
            (
                "input",
                "[RunAgentMessageInput!]!",
                true,
                "I:RunAgentMessageInput",
            ),
            ("instructions", "String", false, ""),
            ("modelId", "String", false, ""),
            ("responseFormat", "JSON", false, ""),
            ("scope", "JSON", false, ""),
            ("runId", "UUID", false, ""),
        ],
    ),
    ("GetApiKeyInput", &[("id", "UUID!", true, "")]),
    (
        "GetAuthorizationUrlForSSOInput",
        &[
            ("identityProviderId", "UUID!", true, ""),
            ("workspaceInviteHash", "String", false, ""),
            ("workspacePersonalInviteToken", "String", false, ""),
        ],
    ),
    (
        "GrantApplicationCapabilitiesInput",
        &[
            ("applicationId", "UUID!", true, ""),
            ("capabilities", "[String!]!", true, ""),
        ],
    ),
    (
        "IframeMediaPermissionInput",
        &[
            ("origin", "String!", true, ""),
            ("microphone", "Boolean!", true, ""),
            ("camera", "Boolean!", true, ""),
        ],
    ),
    (
        "InboxThreadRecordInput",
        &[
            ("threadId", "UUID!", true, ""),
            ("objectNameSingular", "String!", true, ""),
            ("recordId", "UUID!", true, ""),
        ],
    ),
    (
        "IngestAppMessagesInput",
        &[
            ("messageChannelId", "UUID!", true, ""),
            ("messages", "[AppMessageInput!]!", true, "I:AppMessageInput"),
        ],
    ),
    (
        "ListAppConnectionsInput",
        &[
            ("providerName", "String", false, ""),
            ("userWorkspaceId", "String", false, ""),
            (
                "scope",
                "ConnectedAccountScope",
                false,
                "E:ConnectedAccountScope",
            ),
            ("visibility", "String", false, ""),
        ],
    ),
    (
        "ListAppMessageChannelsInput",
        &[("connectedAccountId", "UUID", false, "")],
    ),
    (
        "ListAppMessageFoldersInput",
        &[("messageChannelId", "UUID", false, "")],
    ),
    ("LogicFunctionIdInput", &[("id", "ID!", true, "")]),
    (
        "LogicFunctionLogsInput",
        &[
            ("applicationId", "UUID", false, ""),
            ("applicationUniversalIdentifier", "UUID", false, ""),
            ("name", "String", false, ""),
            ("id", "UUID", false, ""),
            ("universalIdentifier", "UUID", false, ""),
        ],
    ),
    (
        "MarkAppChannelThreadAsReadInput",
        &[
            ("messageChannelId", "UUID!", true, ""),
            ("messageThreadId", "UUID!", true, ""),
        ],
    ),
    (
        "MetadataTranslationsInput",
        &[
            ("objectMetadataId", "UUID", false, ""),
            ("fieldMetadataId", "UUID", false, ""),
            ("locale", "String", false, ""),
        ],
    ),
    (
        "ObjectPermissionInput",
        &[
            ("objectMetadataId", "UUID!", true, ""),
            ("canReadObjectRecords", "Boolean", false, ""),
            ("canUpdateObjectRecords", "Boolean", false, ""),
            ("canSoftDeleteObjectRecords", "Boolean", false, ""),
            ("canDestroyObjectRecords", "Boolean", false, ""),
        ],
    ),
    (
        "PreviewMessageCampaignAudienceInput",
        &[
            ("listId", "String!", true, ""),
            ("unsubscribeTopicId", "String", false, ""),
        ],
    ),
    (
        "PreviewMessageCampaignSendInput",
        &[
            ("campaignId", "String!", true, ""),
            ("scheduledAt", "DateTime", false, ""),
        ],
    ),
    (
        "RecordSharePrincipalInput",
        &[
            ("workspaceMemberId", "UUID", false, ""),
            ("roleId", "UUID", false, ""),
        ],
    ),
    (
        "RecordTargetInput",
        &[
            ("objectMetadataId", "UUID!", true, "UUID"),
            ("recordId", "UUID!", true, "UUID"),
        ],
    ),
    (
        "ReportAppConnectionAuthFailureInput",
        &[("id", "ID!", true, ""), ("reason", "String", false, "")],
    ),
    ("RevokeApiKeyInput", &[("id", "UUID!", true, "")]),
    (
        "RowLevelPermissionRuleInput",
        &[
            ("id", "UUID", false, ""),
            ("canReadRecords", "Boolean", false, ""),
            ("canCreateRecords", "Boolean", false, ""),
            ("canUpdateRecords", "Boolean", false, ""),
            ("canSoftDeleteRecords", "Boolean", false, ""),
            ("canDestroyRecords", "Boolean", false, ""),
            (
                "predicates",
                "[RowLevelPermissionRulePredicateInput!]",
                false,
                "I:RowLevelPermissionRulePredicateInput",
            ),
            (
                "predicateGroups",
                "[RowLevelPermissionRulePredicateGroupInput!]",
                false,
                "I:RowLevelPermissionRulePredicateGroupInput",
            ),
        ],
    ),
    (
        "RowLevelPermissionRulePredicateGroupInput",
        &[
            ("id", "UUID", false, ""),
            (
                "logicalOperator",
                "RowLevelPermissionPredicateGroupLogicalOperator!",
                true,
                "E:RowLevelPermissionPredicateGroupLogicalOperator",
            ),
            ("position", "Float", false, ""),
            (
                "predicates",
                "[RowLevelPermissionRulePredicateInput!]",
                false,
                "I:RowLevelPermissionRulePredicateInput",
            ),
            (
                "predicateGroups",
                "[RowLevelPermissionRulePredicateGroupInput!]",
                false,
                "I:RowLevelPermissionRulePredicateGroupInput",
            ),
        ],
    ),
    (
        "RowLevelPermissionRulePredicateInput",
        &[
            ("id", "UUID", false, ""),
            ("fieldMetadataId", "UUID!", true, ""),
            ("relationFieldMetadataId", "UUID", false, ""),
            (
                "operand",
                "RowLevelPermissionPredicateOperand!",
                true,
                "E:RowLevelPermissionPredicateOperand",
            ),
            ("value", "JSON", false, ""),
            ("subFieldName", "String", false, ""),
            ("workspaceMemberFieldMetadataId", "String", false, ""),
            ("workspaceMemberSubFieldName", "String", false, ""),
            ("workspaceMemberRelationFieldMetadataId", "UUID", false, ""),
            ("position", "Float", false, ""),
        ],
    ),
    (
        "RunAgentInput",
        &[
            ("agentUniversalIdentifier", "String!", true, ""),
            ("prompt", "String", false, ""),
            ("runAsWorkspaceMemberId", "UUID", false, ""),
            (
                "messages",
                "[RunAgentMessageInput!]",
                false,
                "I:RunAgentMessageInput",
            ),
            (
                "input",
                "[RunAgentMessageInput!]",
                false,
                "I:RunAgentMessageInput",
            ),
            ("additionalInstructions", "String", false, ""),
            ("responseFormat", "JSON", false, ""),
            (
                "thread",
                "RunAgentThreadInput",
                false,
                "I:RunAgentThreadInput",
            ),
            ("waitForCompletion", "Boolean", false, ""),
        ],
    ),
    (
        "RunAgentMessageAttachmentInput",
        &[
            ("fileId", "UUID!", true, ""),
            ("filename", "String", false, ""),
        ],
    ),
    (
        "RunAgentMessageInput",
        &[
            (
                "role",
                "RunAgentMessageRole!",
                true,
                "E:RunAgentMessageRole",
            ),
            ("content", "String!", true, ""),
            (
                "attachments",
                "[RunAgentMessageAttachmentInput!]",
                false,
                "I:RunAgentMessageAttachmentInput",
            ),
        ],
    ),
    (
        "RunAgentThreadInput",
        &[("key", "String!", true, ""), ("title", "String", false, "")],
    ),
    (
        "SendAppChannelMessageAttachmentInput",
        &[("id", "UUID!", true, ""), ("name", "String!", true, "")],
    ),
    (
        "SendAppChannelMessageEmailInput",
        &[
            ("to", "String!", true, ""),
            ("cc", "String", false, ""),
            ("bcc", "String", false, ""),
            ("subject", "String!", true, ""),
            ("body", "String!", true, ""),
            ("inReplyTo", "String", false, ""),
        ],
    ),
    (
        "SendAppChannelMessageInput",
        &[
            ("messageChannelId", "UUID!", true, ""),
            ("messageThreadId", "UUID!", true, ""),
            ("text", "String", false, ""),
            (
                "email",
                "SendAppChannelMessageEmailInput",
                false,
                "I:SendAppChannelMessageEmailInput",
            ),
            ("idempotencyKey", "UUID!", true, ""),
            (
                "attachments",
                "[SendAppChannelMessageAttachmentInput!]",
                false,
                "I:SendAppChannelMessageAttachmentInput",
            ),
        ],
    ),
    (
        "SendEmailAttachmentInput",
        &[("id", "String!", true, ""), ("name", "String!", true, "")],
    ),
    (
        "SendEmailInput",
        &[
            ("connectedAccountId", "String!", true, ""),
            ("fromHandle", "String", false, ""),
            ("to", "String!", true, ""),
            ("cc", "String", false, ""),
            ("bcc", "String", false, ""),
            ("subject", "String!", true, ""),
            ("body", "String!", true, ""),
            ("inReplyTo", "String", false, ""),
            ("draftMessageId", "String", false, ""),
            (
                "files",
                "[SendEmailAttachmentInput!]",
                false,
                "I:SendEmailAttachmentInput",
            ),
            (
                "targetRecord",
                "SendEmailTargetRecordInput",
                false,
                "I:SendEmailTargetRecordInput",
            ),
        ],
    ),
    (
        "SendEmailTargetRecordInput",
        &[
            ("objectNameSingular", "String!", true, ""),
            ("recordId", "UUID!", true, ""),
        ],
    ),
    (
        "SendInboxMessageInput",
        &[
            ("workspaceMemberIds", "[UUID!]!", true, ""),
            ("threadKey", "String!", true, ""),
            ("idempotencyKey", "String!", true, ""),
            ("title", "String!", true, ""),
            ("text", "String!", true, ""),
            ("toolCall", "JSON", false, ""),
        ],
    ),
    (
        "SendMessageCampaignInput",
        &[
            ("campaignId", "String!", true, ""),
            ("scheduledAt", "DateTime", false, ""),
        ],
    ),
    (
        "SendMessageCampaignTestInput",
        &[
            ("toAddress", "String!", true, ""),
            ("unsubscribeTopicId", "String", false, ""),
            ("subject", "String!", true, ""),
            ("body", "String!", true, ""),
            ("fromAddress", "String!", true, ""),
        ],
    ),
    (
        "SetAppKeyValueInput",
        &[
            ("key", "String!", true, ""),
            ("value", "JSON", false, ""),
            ("scope", "AppKeyValueScope", false, "E:AppKeyValueScope"),
        ],
    ),
    (
        "SetupOIDCSsoInput",
        &[
            ("name", "String!", true, ""),
            ("issuer", "String!", true, ""),
            ("clientID", "String!", true, ""),
            ("clientSecret", "String!", true, ""),
        ],
    ),
    (
        "SetupSAMLSsoInput",
        &[
            ("name", "String!", true, ""),
            ("issuer", "String!", true, ""),
            ("id", "UUID!", true, ""),
            ("ssoURL", "String!", true, ""),
            ("certificate", "String!", true, ""),
            ("fingerprint", "String", false, ""),
        ],
    ),
    (
        "SignUpInNewWorkspaceInput",
        &[
            ("displayName", "String", false, ""),
            ("subdomain", "String", false, ""),
            ("affiliatePartnerName", "String", false, ""),
            ("captchaToken", "String", false, ""),
        ],
    ),
    ("StopGenerateInput", &[("runId", "UUID!", true, "")]),
    (
        "SyncAppMessageFoldersInput",
        &[
            ("messageChannelId", "UUID!", true, ""),
            (
                "folders",
                "[AppMessageFolderInput!]!",
                true,
                "I:AppMessageFolderInput",
            ),
        ],
    ),
    (
        "TriggerAddPeopleToMessageListJobInput",
        &[
            ("messageListId", "UUID!", true, ""),
            ("personFilter", "JSON!", true, ""),
        ],
    ),
    (
        "TriggerInstallApplicationInput",
        &[("universalIdentifier", "String!", true, "")],
    ),
    (
        "TriggerInstallApplicationJobInput",
        &[("universalIdentifier", "String!", true, "")],
    ),
    (
        "TriggerUninstallApplicationInput",
        &[("universalIdentifier", "String!", true, "")],
    ),
    (
        "TriggerUninstallApplicationJobInput",
        &[("universalIdentifier", "String!", true, "")],
    ),
    (
        "TriggerUpgradeApplicationInput",
        &[
            ("universalIdentifier", "String!", true, ""),
            ("targetVersion", "String!", true, ""),
        ],
    ),
    (
        "UpdateAgentChatChannelInput",
        &[
            ("name", "String", false, ""),
            ("icon", "String", false, ""),
            ("color", "String", false, ""),
            ("position", "Float", false, ""),
            ("roleIds", "[UUID!]", false, ""),
        ],
    ),
    (
        "UpdateAgentInput",
        &[
            ("id", "UUID!", true, ""),
            ("name", "String", false, ""),
            ("label", "String", false, ""),
            ("icon", "String", false, ""),
            ("avatarColor", "String", false, ""),
            ("avatarShape", "String", false, ""),
            ("description", "String", false, ""),
            ("prompt", "String", false, ""),
            ("modelId", "String", false, ""),
            ("roleId", "UUID", false, ""),
            ("responseFormat", "JSON", false, ""),
            ("modelConfiguration", "JSON", false, ""),
            ("isActive", "Boolean", false, ""),
            ("isPrivate", "Boolean", false, ""),
            ("triggers", "[JSON!]", false, ""),
        ],
    ),
    (
        "UpdateApiKeyInput",
        &[
            ("id", "UUID!", true, ""),
            ("name", "String", false, ""),
            ("expiresAt", "String", false, ""),
            ("revokedAt", "String", false, ""),
        ],
    ),
    (
        "UpdateAppMessageChannelInput",
        &[
            ("id", "UUID!", true, ""),
            ("displayName", "String", false, ""),
            (
                "visibility",
                "MessageChannelVisibility",
                false,
                "E:MessageChannelVisibility",
            ),
            ("isSyncEnabled", "Boolean", false, ""),
            ("messagingProviderUniversalIdentifier", "UUID", false, ""),
        ],
    ),
    (
        "UpdateApplicationInput",
        &[("autoUpgrade", "Boolean", false, "")],
    ),
    (
        "UpdateApplicationRegistrationInput",
        &[
            ("id", "String!", true, ""),
            (
                "update",
                "UpdateApplicationRegistrationPayload!",
                true,
                "I:UpdateApplicationRegistrationPayload",
            ),
        ],
    ),
    (
        "UpdateApplicationRegistrationPayload",
        &[
            ("name", "String", false, ""),
            ("oAuthRedirectUris", "[String!]", false, ""),
            ("oAuthScopes", "[String!]", false, ""),
        ],
    ),
    (
        "UpdateApplicationRegistrationVariableInput",
        &[
            ("id", "String!", true, ""),
            (
                "update",
                "UpdateApplicationRegistrationVariablePayload!",
                true,
                "I:UpdateApplicationRegistrationVariablePayload",
            ),
        ],
    ),
    (
        "UpdateApplicationRegistrationVariablePayload",
        &[
            ("value", "String", false, ""),
            ("resetValue", "Boolean", false, ""),
            ("description", "String", false, ""),
        ],
    ),
    (
        "UpdateCalendarChannelInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateCalendarChannelInputUpdates!",
                true,
                "I:UpdateCalendarChannelInputUpdates",
            ),
        ],
    ),
    (
        "UpdateCalendarChannelInputUpdates",
        &[
            (
                "visibility",
                "CalendarChannelVisibility",
                false,
                "E:CalendarChannelVisibility",
            ),
            ("isContactAutoCreationEnabled", "Boolean", false, ""),
            (
                "contactAutoCreationPolicy",
                "CalendarChannelContactAutoCreationPolicy",
                false,
                "E:CalendarChannelContactAutoCreationPolicy",
            ),
            ("excludePrivateEvents", "Boolean", false, ""),
            ("isSyncEnabled", "Boolean", false, ""),
        ],
    ),
    (
        "UpdateCommandMenuItemInput",
        &[
            ("id", "UUID!", true, ""),
            ("label", "String", false, ""),
            ("icon", "String", false, ""),
            ("shortLabel", "String", false, ""),
            ("position", "Float", false, ""),
            ("isPinned", "Boolean", false, ""),
            (
                "availabilityType",
                "CommandMenuItemAvailabilityType",
                false,
                "E:CommandMenuItemAvailabilityType",
            ),
            ("availabilityObjectMetadataId", "UUID", false, ""),
            ("availabilityCoreObjectName", "String", false, ""),
            (
                "engineComponentKey",
                "EngineComponentKey",
                false,
                "E:EngineComponentKey",
            ),
            ("hotKeys", "[String!]", false, ""),
            ("pageLayoutId", "UUID", false, ""),
        ],
    ),
    (
        "UpdateEmailGroupChannelInput",
        &[
            ("id", "UUID!", true, ""),
            ("displayName", "String", false, ""),
        ],
    ),
    (
        "UpdateFocusedTabInput",
        &[
            ("tabId", "String!", true, ""),
            ("isFocused", "Boolean!", true, ""),
        ],
    ),
    (
        "UpdateFrontComponentInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateFrontComponentInputUpdates!",
                true,
                "I:UpdateFrontComponentInputUpdates",
            ),
        ],
    ),
    (
        "UpdateFrontComponentInputUpdates",
        &[
            ("name", "String", false, ""),
            ("description", "String", false, ""),
        ],
    ),
    (
        "UpdateGettingStartedInput",
        &[
            (
                "selectedStepActionKey",
                "GettingStartedStepActionKey",
                false,
                "E:GettingStartedStepActionKey",
            ),
            ("snoozedUntil", "String", false, ""),
            ("isHidden", "Boolean", false, ""),
            (
                "completedStepActionKey",
                "GettingStartedStepActionKey",
                false,
                "E:GettingStartedStepActionKey",
            ),
            ("completedStepChatThreadId", "String", false, ""),
        ],
    ),
    (
        "UpdateInboxNotificationSettingsInput",
        &[
            ("inboxNotificationLevel", "String!", true, ""),
            ("isInboxNotificationPreviewEnabled", "Boolean!", true, ""),
        ],
    ),
    (
        "UpdateLabPublicFeatureFlagInput",
        &[
            ("publicFeatureFlag", "String!", true, ""),
            ("value", "Boolean!", true, ""),
        ],
    ),
    (
        "UpdateLogicFunctionFromSourceInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateLogicFunctionFromSourceInputUpdates!",
                true,
                "I:UpdateLogicFunctionFromSourceInputUpdates",
            ),
        ],
    ),
    (
        "UpdateLogicFunctionFromSourceInputUpdates",
        &[
            ("name", "String", false, ""),
            ("description", "String", false, ""),
            ("timeoutSeconds", "Float", false, ""),
            ("sourceHandlerCode", "String", false, ""),
            ("handlerName", "String", false, ""),
            ("sourceHandlerPath", "String", false, ""),
            ("cronTriggerSettings", "JSON", false, ""),
            ("databaseEventTriggerSettings", "JSON", false, ""),
            ("httpRouteTriggerSettings", "JSON", false, ""),
            ("toolTriggerSettings", "JSON", false, ""),
            ("workflowActionTriggerSettings", "JSON", false, ""),
        ],
    ),
    (
        "UpdateMcpServerInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateMcpServerInputUpdates!",
                true,
                "I:UpdateMcpServerInputUpdates",
            ),
        ],
    ),
    (
        "UpdateMcpServerInputUpdates",
        &[
            ("name", "String", false, ""),
            ("label", "String", false, ""),
            ("url", "String", false, ""),
            ("connectionProviderId", "UUID", false, ""),
            ("isActive", "Boolean", false, ""),
            (
                "signInScope",
                "ConnectionProviderScope",
                false,
                "E:ConnectionProviderScope",
            ),
        ],
    ),
    (
        "UpdateMessageChannelInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateMessageChannelInputUpdates!",
                true,
                "I:UpdateMessageChannelInputUpdates",
            ),
        ],
    ),
    (
        "UpdateMessageChannelInputUpdates",
        &[
            (
                "visibility",
                "MessageChannelVisibility",
                false,
                "E:MessageChannelVisibility",
            ),
            ("isContactAutoCreationEnabled", "Boolean", false, ""),
            (
                "contactAutoCreationPolicy",
                "MessageChannelContactAutoCreationPolicy",
                false,
                "E:MessageChannelContactAutoCreationPolicy",
            ),
            (
                "messageFolderImportPolicy",
                "MessageFolderImportPolicy",
                false,
                "E:MessageFolderImportPolicy",
            ),
            ("isSyncEnabled", "Boolean", false, ""),
            ("excludeNonProfessionalEmails", "Boolean", false, ""),
            ("excludeGroupEmails", "Boolean", false, ""),
        ],
    ),
    (
        "UpdateMessageFolderInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateMessageFolderInputUpdates!",
                true,
                "I:UpdateMessageFolderInputUpdates",
            ),
        ],
    ),
    (
        "UpdateMessageFolderInputUpdates",
        &[("isSynced", "Boolean!", true, "")],
    ),
    (
        "UpdateMessageFoldersInput",
        &[
            ("ids", "[UUID!]!", true, ""),
            (
                "update",
                "UpdateMessageFolderInputUpdates!",
                true,
                "I:UpdateMessageFolderInputUpdates",
            ),
        ],
    ),
    (
        "UpdateNavigationMenuItemInput",
        &[
            ("parentId", "UUID", false, ""),
            ("folderId", "UUID", false, ""),
            ("position", "Float", false, ""),
            ("name", "String", false, ""),
            ("link", "String", false, ""),
            ("icon", "String", false, ""),
            ("color", "String", false, ""),
            ("pageLayoutId", "UUID", false, ""),
            ("isActive", "Boolean", false, ""),
        ],
    ),
    (
        "UpdateOneNavigationMenuItemInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateNavigationMenuItemInput!",
                true,
                "I:UpdateNavigationMenuItemInput",
            ),
        ],
    ),
    (
        "UpdateRoleInput",
        &[
            ("update", "UpdateRolePayload!", true, "I:UpdateRolePayload"),
            ("id", "UUID!", true, ""),
        ],
    ),
    (
        "UpdateRolePayload",
        &[
            ("label", "String", false, ""),
            ("description", "String", false, ""),
            ("icon", "String", false, ""),
            ("canUpdateAllSettings", "Boolean", false, ""),
            ("canAccessAllTools", "Boolean", false, ""),
            ("canAccessAllAgentChatChannels", "Boolean", false, ""),
            ("canReadAllObjectRecords", "Boolean", false, ""),
            ("canUpdateAllObjectRecords", "Boolean", false, ""),
            ("canSoftDeleteAllObjectRecords", "Boolean", false, ""),
            ("canDestroyAllObjectRecords", "Boolean", false, ""),
            ("canBeAssignedToUsers", "Boolean", false, ""),
            ("canBeAssignedToAgents", "Boolean", false, ""),
            ("canBeAssignedToApiKeys", "Boolean", false, ""),
        ],
    ),
    (
        "UpdateSkillInput",
        &[
            ("id", "UUID!", true, ""),
            ("name", "String", false, ""),
            ("label", "String", false, ""),
            ("icon", "String", false, ""),
            ("description", "String", false, ""),
            ("content", "String", false, ""),
            ("isActive", "Boolean", false, ""),
        ],
    ),
    (
        "UpdateTimelineActivityTypeInput",
        &[
            ("id", "UUID!", true, ""),
            ("label", "String", false, ""),
            ("icon", "String", false, ""),
            ("isActive", "Boolean", false, ""),
            (
                "translations",
                "[MetadataTranslationOverrideInput!]",
                false,
                "I:MetadataTranslationOverrideInput",
            ),
        ],
    ),
    (
        "UpdateUnsubscribeTopicInput",
        &[
            ("id", "String!", true, ""),
            ("name", "String", false, ""),
            ("description", "String", false, ""),
            (
                "visibility",
                "UnsubscribeTopicVisibility",
                false,
                "E:UnsubscribeTopicVisibility",
            ),
        ],
    ),
    (
        "UpdateUsageLimitInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "payload",
                "CreateUsageLimitInput!",
                true,
                "I:CreateUsageLimitInput",
            ),
        ],
    ),
    (
        "UpdateViewFieldGroupInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateViewFieldGroupInputUpdates!",
                true,
                "I:UpdateViewFieldGroupInputUpdates",
            ),
        ],
    ),
    (
        "UpdateViewFieldGroupInputUpdates",
        &[
            ("name", "String", false, ""),
            ("position", "Float", false, ""),
            ("isVisible", "Boolean", false, ""),
            ("deletedAt", "String", false, ""),
        ],
    ),
    (
        "UpdateViewFilterGroupInput",
        &[
            ("id", "UUID", false, ""),
            ("parentViewFilterGroupId", "UUID", false, ""),
            (
                "logicalOperator",
                "ViewFilterGroupLogicalOperator",
                false,
                "E:ViewFilterGroupLogicalOperator",
            ),
            ("positionInViewFilterGroup", "Float", false, ""),
            ("viewId", "UUID", false, ""),
        ],
    ),
    (
        "UpdateViewGroupInput",
        &[
            ("id", "UUID!", true, ""),
            (
                "update",
                "UpdateViewGroupInputUpdates!",
                true,
                "I:UpdateViewGroupInputUpdates",
            ),
        ],
    ),
    (
        "UpdateViewGroupInputUpdates",
        &[
            ("fieldMetadataId", "UUID", false, ""),
            ("isVisible", "Boolean", false, ""),
            ("fieldValue", "String", false, ""),
            ("position", "Float", false, ""),
        ],
    ),
    (
        "UpdateWorkspaceAllowedEmbeddingOriginsInput",
        &[
            ("operation", "String!", true, ""),
            ("origin", "String!", true, ""),
        ],
    ),
    (
        "UpdateWorkspaceIframeMediaPermissionsInput",
        &[
            ("origin", "String!", true, ""),
            ("microphone", "Boolean!", true, ""),
            ("camera", "Boolean!", true, ""),
        ],
    ),
    (
        "UpdateWorkspaceInput",
        &[
            ("subdomain", "String", false, ""),
            ("customDomain", "String", false, ""),
            ("displayName", "String", false, ""),
            ("logo", "String", false, ""),
            ("inviteHash", "String", false, ""),
            ("isPublicInviteLinkEnabled", "Boolean", false, ""),
            ("isCampaignClickTrackingEnabled", "Boolean", false, ""),
            ("isCampaignOpenTrackingEnabled", "Boolean", false, ""),
            (
                "workspaceDiscoverability",
                "WorkspaceDiscoverability",
                false,
                "E:WorkspaceDiscoverability",
            ),
            ("allowImpersonation", "Boolean", false, ""),
            ("isGoogleAuthEnabled", "Boolean", false, ""),
            ("isMicrosoftAuthEnabled", "Boolean", false, ""),
            ("isPasswordAuthEnabled", "Boolean", false, ""),
            ("isGoogleAuthBypassEnabled", "Boolean", false, ""),
            ("isMicrosoftAuthBypassEnabled", "Boolean", false, ""),
            ("isPasswordAuthBypassEnabled", "Boolean", false, ""),
            ("defaultRoleId", "UUID", false, ""),
            ("isTwoFactorAuthenticationEnforced", "Boolean", false, ""),
            ("trashRetentionDays", "Float", false, ""),
            ("eventLogRetentionDays", "Float", false, ""),
            ("aiChatModelTier", "AiModelTier", false, "E:AiModelTier"),
            ("aiAgentModelTier", "AiModelTier", false, "E:AiModelTier"),
            ("isAutoModelSelectionEnabled", "Boolean", false, ""),
            ("aiModelIdByTier", "JSON", false, ""),
            ("aiEvaluationModelId", "String", false, ""),
            (
                "aiChatDirectMessageAssistantMode",
                "AiChatAssistantMode",
                false,
                "E:AiChatAssistantMode",
            ),
            (
                "aiChatInboxAssistantMode",
                "AiChatAssistantMode",
                false,
                "E:AiChatAssistantMode",
            ),
            (
                "aiChatAssistantProfile",
                "AiChatAssistantProfileInput",
                false,
                "I:AiChatAssistantProfileInput",
            ),
            ("aiAdditionalInstructions", "String", false, ""),
            (
                "aiDataPolicy",
                "AiDataPolicyInput",
                false,
                "I:AiDataPolicyInput",
            ),
            ("editableProfileFields", "[String!]", false, ""),
            ("isInternalMessagesImportEnabled", "Boolean", false, ""),
            ("isInternalImportEnabled", "Boolean", false, ""),
        ],
    ),
    (
        "UpdateWorkspaceMemberSettingsInput",
        &[
            ("workspaceMemberId", "UUID!", true, ""),
            ("update", "JSON!", true, ""),
        ],
    ),
    (
        "UpsertFieldPermissionsInput",
        &[
            ("roleId", "UUID!", true, ""),
            (
                "fieldPermissions",
                "[FieldPermissionInput!]!",
                true,
                "I:FieldPermissionInput",
            ),
        ],
    ),
    (
        "UpsertFieldsWidgetFieldInput",
        &[
            ("viewFieldId", "UUID", false, ""),
            ("fieldMetadataId", "UUID", false, ""),
            ("isVisible", "Boolean!", true, ""),
            ("position", "Float!", true, ""),
        ],
    ),
    (
        "UpsertFieldsWidgetGroupInput",
        &[
            ("id", "UUID!", true, ""),
            ("name", "String!", true, ""),
            ("position", "Float!", true, ""),
            ("isVisible", "Boolean!", true, ""),
            (
                "fields",
                "[UpsertFieldsWidgetFieldInput!]!",
                true,
                "I:UpsertFieldsWidgetFieldInput",
            ),
        ],
    ),
    (
        "UpsertFieldsWidgetInput",
        &[
            ("widgetId", "UUID!", true, ""),
            (
                "groups",
                "[UpsertFieldsWidgetGroupInput!]",
                false,
                "I:UpsertFieldsWidgetGroupInput",
            ),
            (
                "fields",
                "[UpsertFieldsWidgetFieldInput!]",
                false,
                "I:UpsertFieldsWidgetFieldInput",
            ),
        ],
    ),
    (
        "UpsertObjectPermissionsInput",
        &[
            ("roleId", "UUID!", true, ""),
            (
                "objectPermissions",
                "[ObjectPermissionInput!]!",
                true,
                "I:ObjectPermissionInput",
            ),
        ],
    ),
    (
        "UpsertPermissionFlagsInput",
        &[
            ("roleId", "UUID!", true, ""),
            ("permissionFlagKeys", "[String!]!", true, ""),
        ],
    ),
    (
        "UpsertRowLevelPermissionRulesInput",
        &[
            ("roleId", "UUID!", true, ""),
            ("objectMetadataId", "UUID!", true, ""),
            (
                "rules",
                "[RowLevelPermissionRuleInput!]!",
                true,
                "I:RowLevelPermissionRuleInput",
            ),
        ],
    ),
    (
        "UpsertViewWidgetInput",
        &[
            ("widgetId", "UUID!", true, ""),
            (
                "view",
                "UpsertViewWidgetViewSettingsInput",
                false,
                "I:UpsertViewWidgetViewSettingsInput",
            ),
            (
                "viewFields",
                "[UpsertViewWidgetViewFieldInput!]",
                false,
                "I:UpsertViewWidgetViewFieldInput",
            ),
            (
                "viewFilters",
                "[UpsertViewWidgetViewFilterInput!]",
                false,
                "I:UpsertViewWidgetViewFilterInput",
            ),
            (
                "viewFilterGroups",
                "[UpsertViewWidgetViewFilterGroupInput!]",
                false,
                "I:UpsertViewWidgetViewFilterGroupInput",
            ),
            (
                "viewSorts",
                "[UpsertViewWidgetViewSortInput!]",
                false,
                "I:UpsertViewWidgetViewSortInput",
            ),
        ],
    ),
    (
        "UpsertViewWidgetViewFieldInput",
        &[
            ("viewFieldId", "UUID", false, ""),
            ("fieldMetadataId", "UUID", false, ""),
            ("isVisible", "Boolean!", true, ""),
            ("position", "Float!", true, ""),
            ("size", "Float", false, ""),
            (
                "aggregateOperation",
                "AggregateOperations",
                false,
                "E:AggregateOperations",
            ),
        ],
    ),
    (
        "UpsertViewWidgetViewFilterGroupInput",
        &[
            ("id", "UUID", false, ""),
            ("parentViewFilterGroupId", "UUID", false, ""),
            (
                "logicalOperator",
                "ViewFilterGroupLogicalOperator",
                false,
                "E:ViewFilterGroupLogicalOperator",
            ),
            ("positionInViewFilterGroup", "Float", false, ""),
        ],
    ),
    (
        "UpsertViewWidgetViewFilterInput",
        &[
            ("id", "UUID", false, ""),
            ("fieldMetadataId", "UUID!", true, ""),
            ("operand", "ViewFilterOperand", false, "E:ViewFilterOperand"),
            ("value", "JSON!", true, ""),
            ("viewFilterGroupId", "UUID", false, ""),
            ("positionInViewFilterGroup", "Float", false, ""),
            ("subFieldName", "String", false, ""),
            ("relationTargetFieldMetadataId", "UUID", false, ""),
        ],
    ),
    (
        "UpsertViewWidgetViewSettingsInput",
        &[
            ("type", "ViewType", false, "E:ViewType"),
            ("mainGroupByFieldMetadataId", "UUID", false, ""),
            ("shouldHideEmptyGroups", "Boolean", false, ""),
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
            ("kanbanColumnWidth", "Int", false, ""),
            (
                "calendarLayout",
                "ViewCalendarLayout",
                false,
                "E:ViewCalendarLayout",
            ),
            ("calendarFieldMetadataId", "UUID", false, ""),
            ("calendarEndFieldMetadataId", "UUID", false, ""),
        ],
    ),
    (
        "UpsertViewWidgetViewSortInput",
        &[
            ("id", "UUID", false, ""),
            ("fieldMetadataId", "UUID!", true, ""),
            (
                "direction",
                "ViewSortDirection",
                false,
                "E:ViewSortDirection",
            ),
        ],
    ),
    (
        "UpsertWebPushSubscriptionInput",
        &[
            ("endpoint", "String!", true, ""),
            ("browserPublicKey", "String!", true, ""),
            ("browserAuthSecret", "String!", true, ""),
            ("vapidPublicKey", "String!", true, ""),
        ],
    ),
    (
        "UsageAnalyticsInput",
        &[
            ("periodStart", "DateTime", false, ""),
            ("periodEnd", "DateTime", false, ""),
            ("userWorkspaceId", "String", false, ""),
            (
                "operationTypes",
                "[UsageOperationType!]",
                false,
                "E:UsageOperationType",
            ),
        ],
    ),
    (
        "UsageQuotaScopeInput",
        &[
            (
                "resourceType",
                "UsageResourceType!",
                true,
                "E:UsageResourceType",
            ),
            (
                "operationType",
                "UsageOperationType!",
                true,
                "E:UsageOperationType",
            ),
            ("spenderType", "String!", true, ""),
            ("spenderId", "String", false, ""),
            ("periodUnit", "String!", true, ""),
            ("unit", "UsageUnit!", true, "E:UsageUnit"),
        ],
    ),
    (
        "ValidateApprovedAccessDomainInput",
        &[
            ("validationToken", "String!", true, ""),
            ("approvedAccessDomainId", "UUID!", true, ""),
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

fn union_member_fields(type_name: &str) -> Option<&'static [&'static str]> {
    UNION_REGISTRY
        .iter()
        .find_map(|(_, members)| members.iter().find(|(member, _)| *member == type_name))
        .map(|(_, fields)| *fields)
}

/// The member type names of a declared union, the list `__Type.possibleTypes`
/// answers. Names live inside `(name, fields)` tuples, so the list is collected
/// rather than borrowed. `None` means the name is not a union at all.
pub fn union_member_types(type_name: &str) -> Option<Vec<&'static str>> {
    union_members(type_name).map(|members| members.iter().map(|(name, _)| *name).collect())
}

/// The `__Type.possibleTypes` answer for a declared union: every member as the OBJECT node the spec
/// says a union member is, in registry order. A name that is not a union answers `None` upstream, which
/// is the same frame the reference returns for a non-union type.
fn union_possible_types_answer(type_name: &str, selection: &FieldSelection) -> Value {
    let Some(members) = union_member_types(type_name) else {
        return Value::Null;
    };

    Value::Array(
        members
            .into_iter()
            .map(|member| union_possible_type_answer(member, &selection.selection))
            .collect(),
    )
}

fn union_possible_type_answer(member: &str, selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();

    for selection in selections {
        let field_value = match selection.name.as_str() {
            "kind" => json!("OBJECT"),
            "name" => json!(member),
            _ => Value::Null,
        };

        output.insert(selection.response_key().to_string(), field_value);
    }

    Value::Object(output)
}

/// Name the `WidgetConfiguration` member a stored `configurationType` resolves
/// to, the same way the reference's `resolveType` reads the discriminator. The
/// candidate is checked against the union registry so a configuration type the
/// reference does not expose as a member answers with no `__typename` instead
/// of inventing a type.
pub fn widget_configuration_typename(configuration_type: &str) -> Option<&'static str> {
    let mut candidate = String::with_capacity(configuration_type.len() + "Configuration".len());
    for segment in configuration_type.split('_') {
        let mut chars = segment.chars();
        match chars.next() {
            Some(first) => {
                candidate.extend(first.to_uppercase());
                candidate.extend(chars.flat_map(|char| char.to_lowercase()));
            }
            None => continue,
        }
    }
    candidate.push_str("Configuration");
    union_members("WidgetConfiguration")?
        .iter()
        .find(|(name, _)| *name == candidate)
        .map(|(name, _)| *name)
}

pub(super) fn known_type(name: &str) -> bool {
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

pub(super) fn known_type_names() -> Vec<&'static str> {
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

fn unknown_type_error(name: &str, position: Option<(usize, usize)>) -> GraphQlError {
    unknown_type_error_on(name, position, &known_type_names())
}

pub(super) fn unknown_type_error_on(
    name: &str,
    position: Option<(usize, usize)>,
    candidates: &[&str],
) -> GraphQlError {
    let error = GraphQlError::validation(format!(
        "Unknown type \"{name}\".{}",
        did_you_mean(name, candidates)
    ));

    match position {
        Some((line, column)) => error.with_locations(&[(line, column)]),
        None => error,
    }
}

fn type_condition_position(
    raw: &str,
    condition: &str,
    field: &FieldSelection,
) -> Option<(usize, usize)> {
    let before = field_start_offset(raw, field.line, field.column)?;
    let found = raw.get(..before)?.rfind(&format!("on {condition}"))?;

    Some(source_position(raw, found + 3))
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

pub(super) fn named_type(type_ref: &str) -> &str {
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

fn arg_default_text(root: &str, arg: &str) -> Option<&'static str> {
    ARG_DEFAULTS
        .iter()
        .find(|(name, _)| *name == root)
        .and_then(|(_, args)| {
            args.iter()
                .find(|(name, _)| *name == arg)
                .map(|(_, text)| *text)
        })
}

pub fn argument_default(root: &str, arg: &str) -> Option<Value> {
    arg_default_text(root, arg).and_then(|text| serde_json::from_str(text).ok())
}

fn variable_argument(raw: &str, argument: &str) -> Option<(String, usize)> {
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
                    let dollar = cursor;
                    cursor += 1;
                    let name_start = cursor;
                    while cursor < bytes.len() && is_identifier_byte(bytes[cursor]) {
                        cursor += 1;
                    }
                    return Some((raw[name_start..cursor].to_string(), dollar));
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

fn declared_type(raw: &str, variable: &str) -> Option<(String, usize)> {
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
                return Some((raw[type_start..cursor].to_string(), start));
            }
        }
        search = end;
    }

    None
}

fn source_position(raw: &str, offset: usize) -> (usize, usize) {
    let before = &raw[..offset];
    let line = before.matches('\n').count() + 1;
    let column = before.len() - before.rfind('\n').map(|index| index + 1).unwrap_or(0) + 1;
    (line, column)
}

fn field_start_offset(raw: &str, line: usize, column: usize) -> Option<usize> {
    let mut start = 0;
    for _ in 1..line {
        let newline = raw.get(start..)?.find('\n')?;
        start += newline + 1;
    }
    let offset = start + column.saturating_sub(1);
    if offset > raw.len() {
        return None;
    }
    Some(offset)
}

fn selection_set_offset(raw: &str, start: usize) -> Option<usize> {
    let bytes = raw.as_bytes();

    fn skip_insignificant(bytes: &[u8], mut cursor: usize) -> usize {
        loop {
            while cursor < bytes.len()
                && (bytes[cursor].is_ascii_whitespace() || bytes[cursor] == b',')
            {
                cursor += 1;
            }
            if cursor < bytes.len() && bytes[cursor] == b'#' {
                while cursor < bytes.len() && bytes[cursor] != b'\n' {
                    cursor += 1;
                }
                continue;
            }
            return cursor;
        }
    }

    fn skip_name(bytes: &[u8], mut cursor: usize) -> usize {
        while cursor < bytes.len() && is_identifier_byte(bytes[cursor]) {
            cursor += 1;
        }
        cursor
    }

    fn skip_string(bytes: &[u8], mut cursor: usize) -> usize {
        if bytes.get(cursor..cursor + 3) == Some(b"\"\"\"".as_slice()) {
            cursor += 3;
            while cursor + 2 < bytes.len() && bytes[cursor..cursor + 3] != *"\"\"\"".as_bytes() {
                cursor += 1;
            }
            return (cursor + 3).min(bytes.len());
        }
        cursor += 1;
        while cursor < bytes.len() {
            if bytes[cursor] == b'\\' {
                cursor += 2;
                continue;
            }
            if bytes[cursor] == b'"' {
                return cursor + 1;
            }
            cursor += 1;
        }
        cursor
    }

    fn skip_group(bytes: &[u8], mut cursor: usize, open: u8, close: u8) -> usize {
        let mut depth = 0;
        while cursor < bytes.len() {
            let byte = bytes[cursor];
            if byte == b'"' {
                cursor = skip_string(bytes, cursor);
                continue;
            }
            if byte == open {
                depth += 1;
            } else if byte == close {
                depth -= 1;
                cursor += 1;
                if depth == 0 {
                    return cursor;
                }
                continue;
            }
            cursor += 1;
        }
        cursor
    }

    let mut cursor = skip_name(bytes, start);
    cursor = skip_insignificant(bytes, cursor);
    if bytes.get(cursor) == Some(&b':') {
        cursor = skip_name(bytes, skip_insignificant(bytes, cursor + 1));
        cursor = skip_insignificant(bytes, cursor);
    }
    if bytes.get(cursor) == Some(&b'(') {
        cursor = skip_insignificant(bytes, skip_group(bytes, cursor, b'(', b')'));
    }
    while bytes.get(cursor) == Some(&b'@') {
        cursor = skip_name(bytes, skip_insignificant(bytes, cursor + 1));
        cursor = skip_insignificant(bytes, cursor);
        if bytes.get(cursor) == Some(&b'(') {
            cursor = skip_insignificant(bytes, skip_group(bytes, cursor, b'(', b')'));
        }
    }
    if bytes.get(cursor) == Some(&b'{') {
        Some(cursor)
    } else {
        None
    }
}

fn is_identifier_byte(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric()
}

fn type_compatible(declared: &str, expected: &str) -> bool {
    let declared = declared.trim();
    let expected = expected.trim();

    if is_list_type(expected) {
        return is_list_type(declared)
            && type_compatible(element_type(declared), element_type(expected));
    }
    if is_list_type(declared) {
        return false;
    }
    if is_required(expected) {
        return is_required(declared)
            && type_compatible(element_type(declared), element_type(expected));
    }
    if is_required(declared) {
        return type_compatible(bare_type(declared), expected);
    }
    declared == expected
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

fn enum_value_deprecation(enum_name: &str, value: &str) -> Option<&'static str> {
    ENUM_VALUE_DEPRECATIONS
        .iter()
        .find(|(name, entry, _)| *name == enum_name && *entry == value)
        .map(|(_, _, reason)| *reason)
}

fn field_deprecation(type_name: &str, field_name: &str) -> Option<&'static str> {
    FIELD_DEPRECATIONS
        .iter()
        .find(|(name, field, _)| *name == type_name && *field == field_name)
        .map(|(_, _, reason)| *reason)
}

fn root_field_deprecation(type_name: &str, field_name: &str) -> Option<&'static str> {
    ROOT_FIELD_DEPRECATIONS
        .iter()
        .find(|(name, field, _)| *name == type_name && *field == field_name)
        .map(|(_, _, reason)| *reason)
}

fn argument_deprecation(type_name: &str, field_name: &str, arg_name: &str) -> Option<&'static str> {
    ARGUMENT_DEPRECATIONS
        .iter()
        .find(|(name, field, arg, _)| {
            *name == type_name && *field == field_name && *arg == arg_name
        })
        .map(|(_, _, _, reason)| *reason)
}

fn input_field_deprecation(type_name: &str, field_name: &str) -> Option<&'static str> {
    INPUT_FIELD_DEPRECATIONS
        .iter()
        .find(|(name, field, _)| *name == type_name && *field == field_name)
        .map(|(_, _, reason)| *reason)
}

fn enum_values_view(enum_name: &str, include_deprecated: bool) -> Vec<&'static str> {
    enum_values_of(enum_name)
        .iter()
        .filter(|value| include_deprecated || enum_value_deprecation(enum_name, value).is_none())
        .copied()
        .collect()
}

fn enum_value_projection(
    enum_name: &str,
    include_deprecated: bool,
) -> Vec<(&'static str, bool, Option<&'static str>)> {
    enum_values_view(enum_name, include_deprecated)
        .into_iter()
        .map(|value| {
            let reason = enum_value_deprecation(enum_name, value);
            (value, reason.is_some(), reason)
        })
        .collect()
}

fn enum_suggestion(word: &str, enum_name: &str) -> String {
    enum_suggestion_from(word, enum_values_of(enum_name))
}

pub(crate) fn enum_suggestion_from(word: &str, options: &[&str]) -> String {
    let threshold = word.chars().count() * 2 / 5 + 1;
    let mut matches: Vec<(usize, &str)> = options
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

fn push(
    outcome: &mut ValidationOutcome,
    from_var: bool,
    message: String,
    location: Option<(usize, usize)>,
) {
    if from_var {
        outcome.coercion.push(GraphQlError::user_input(message));
        return;
    }

    let error = GraphQlError::validation(message);

    if let Some((line, column)) = location {
        outcome.errors.push(error.with_locations(&[(line, column)]));
    } else {
        outcome.errors.push(error);
    }
}

fn validate_selection(
    selection: &[FieldSelection],
    type_name: &str,
    raw: &str,
    errors: &mut Vec<GraphQlError>,
) {
    if let Some(members) = union_members(type_name) {
        validate_union_selection(selection, type_name, members, raw, errors);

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
                errors.push(unknown_type_error(
                    condition,
                    type_condition_position(raw, condition, field),
                ));
                continue;
            }
        }

        if !fields.contains(&field.name.as_str()) {
            errors.push(
                GraphQlError::validation(format!(
                    "Cannot query field \"{}\" on type \"{type_name}\".{}",
                    field.name,
                    did_you_mean(&field.name, fields)
                ))
                .with_locations(&[(field.line, field.column)]),
            );
            continue;
        }

        if field.selection.is_empty() {
            if let Some(type_text) = object_field_type(type_name, &field.name) {
                errors.push(
                    GraphQlError::validation(format!(
                        "Field \"{}\" of type \"{type_text}\" must have a selection of subfields. \
                         Did you mean \"{} {{ ... }}\"?",
                        field.name, field.name
                    ))
                    .with_locations(&[(field.line, field.column)]),
                );
            }
            continue;
        }

        if !field.selection.is_empty() {
            if let Some(type_text) = scalar_field_type(type_name, &field.name) {
                let locations: Vec<(usize, usize)> =
                    field_start_offset(raw, field.line, field.column)
                        .and_then(|start| selection_set_offset(raw, start))
                        .map(|offset| source_position(raw, offset))
                        .into_iter()
                        .collect();
                errors.push(
                    GraphQlError::validation(format!(
                        "Field \"{}\" must not have a selection since type \"{type_text}\" has no subfields.",
                        field.name
                    ))
                    .with_locations(&locations),
                );
                continue;
            }
        }

        if let Some(child) = child_type(children, &field.name) {
            validate_selection(&field.selection, child, raw, errors);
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
    raw: &str,
    errors: &mut Vec<GraphQlError>,
) {
    for field in selection {
        if field.name == TYPENAME {
            continue;
        }

        let Some(condition) = field.type_condition.as_deref() else {
            errors.push(
                union_field_error(&field.name, type_name, members)
                    .with_locations(&[(field.line, field.column)]),
            );
            continue;
        };

        if condition == type_name {
            errors.push(
                union_field_error(&field.name, type_name, members)
                    .with_locations(&[(field.line, field.column)]),
            );
            continue;
        }

        let Some((_, member_fields)) = members.iter().find(|(name, _)| *name == condition) else {
            if !known_type(condition) {
                errors.push(unknown_type_error(
                    condition,
                    type_condition_position(raw, condition, field),
                ));
            } else {
                errors.push(GraphQlError::validation(format!(
                    "Fragment cannot be spread here as objects of type \"{type_name}\" \
                     can never be of type \"{condition}\"."
                )));
            }
            continue;
        };

        if !member_fields.contains(&field.name.as_str()) {
            errors.push(
                GraphQlError::validation(format!(
                    "Cannot query field \"{}\" on type \"{condition}\".{}",
                    field.name,
                    did_you_mean(&field.name, member_fields)
                ))
                .with_locations(&[(field.line, field.column)]),
            );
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
    position: Option<(usize, usize)>,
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
                position,
            );
        }

        return;
    }

    if is_list_type(type_ref) {
        if lit.value.is_array() {
            for item in &lit.items {
                validate_input_value(
                    item,
                    list_item_type(type_ref),
                    kind,
                    from_var,
                    None,
                    outcome,
                );
            }
        } else {
            validate_input_value(lit, list_item_type(type_ref), kind, from_var, None, outcome);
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
                    position,
                );
            } else if !enum_has(enum_name, text) {
                push(
                    outcome,
                    from_var,
                    format!(
                        "Value \"{text}\" does not exist in \"{enum_name}\" enum.{}",
                        enum_suggestion(text, enum_name)
                    ),
                    position,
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
                position,
            );
        } else {
            push(
                outcome,
                false,
                format!(
                    "Enum \"{enum_name}\" cannot represent non-enum value: {}.",
                    lit.value
                ),
                position,
            );
        }

        return;
    }

    if let Some(input_name) = kind.strip_prefix("I:") {
        validate_input_object(lit, input_name, type_ref, from_var, outcome);
        return;
    }

    if kind == "UUID" && from_var {
        if let Some(error) = uuid_variable_refusal(&lit.value) {
            outcome.coercion.push(error);
        }

        return;
    }

    if let Some(message) = scalar_message(named_type(type_ref), &lit.value) {
        push(outcome, from_var, message, position);
    }
}

/// The reference's `UUID` scalar rejects a variable before the operation executes, which is why the
/// answer is a pre-execution frame: http 400, no `data` key, `GRAPHQL_VALIDATION_FAILED`, and the
/// offending document in `value` only when the value was a string. An inline literal is refused
/// inside execution instead — see `handlers::record_permissions_root`.
///
/// Measured frames: `rust/parity/meta-converge-2/record-permissions-2026-12-06/ref-frames.json`.
fn uuid_variable_refusal(value: &Value) -> Option<GraphQlError> {
    let Some(raw) = value.as_str() else {
        return Some(
            GraphQlError::validation("UUID must be a string").with_extensions(json!({
                "http": { "status": 400 },
                "userFriendlyMessage": "An error occurred.",
            })),
        );
    };

    if is_canonical_uuid(raw) {
        return None;
    }

    Some(
        GraphQlError::validation(format!("Invalid UUID: '{raw}'")).with_extensions(json!({
            "value": raw,
            "http": { "status": 400 },
            "userFriendlyMessage": "An error occurred.",
        })),
    )
}

/// Measured against the live reference: the hyphenated 36-character form, a version nibble of 1-8 and a
/// variant nibble of 8/9/a/b, with the all-zero nil UUID accepted as the one version-0 exception. The
/// simple (dashless), urn and braced spellings are refused even though they parse as UUIDs.
pub(crate) fn is_canonical_uuid(raw: &str) -> bool {
    let bytes = raw.as_bytes();

    if bytes.len() != 36 {
        return false;
    }

    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 8 | 13 | 18 | 23) {
            if *byte != b'-' {
                return false;
            }
        } else if !byte.is_ascii_hexdigit() {
            return false;
        }
    }

    if raw.eq_ignore_ascii_case("00000000-0000-0000-0000-000000000000") {
        return true;
    }

    (b'1'..=b'8').contains(&bytes[14].to_ascii_lowercase())
        && matches!(bytes[19].to_ascii_lowercase(), b'8' | b'9' | b'a' | b'b')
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
            None,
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
                None,
            );
        }
    }

    for (key, item_value) in object {
        let child = lit.fields.iter().find(|(name, _)| name == key);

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
                child.and_then(|(_, lit)| lit.key_position()),
            );
            continue;
        };

        match child {
            Some((_, lit)) => validate_input_value(
                lit,
                field_type,
                field_kind,
                from_var,
                lit.position(),
                outcome,
            ),
            None => validate_input_value(
                &lit_from_json(item_value),
                field_type,
                field_kind,
                from_var,
                None,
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
    arg_lits: &[ArgumentNode],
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
            push(
                outcome,
                false,
                format!(
                    "Unknown argument \"{name}\" on field \"{}\".{}",
                    owner(&field.name, is_mutation),
                    did_you_mean(name, &known)
                ),
                arg_lits
                    .iter()
                    .find(|node| node.name == *name)
                    .map(|node| (node.line, node.column)),
            );
        }
    }

    for (arg, type_ref, required, kind) in spec {
        let variable = variable_argument(raw, arg);
        let from_var = variable.is_some();

        let Some(value) = field.argument(arg) else {
            if *required && arg_default_text(&field.name, arg).is_none() {
                push(
                    outcome,
                    false,
                    format!(
                        "Field \"{}\" argument \"{arg}\" of type \"{type_ref}\" is required, but it was not provided.",
                        field.name
                    ),
                    Some((field.line, field.column)),
                );
            }
            continue;
        };

        let inline = arg_lits.iter().find(|node| node.name == *arg);
        let lit = if from_var {
            lit_from_json(value)
        } else {
            inline
                .map(|node| node.value.clone())
                .unwrap_or_else(|| lit_from_json(value))
        };
        let literal_position = if from_var {
            None
        } else {
            inline.map(|node| (node.value_line, node.value_column))
        };

        if let Some((name, use_offset)) = &variable {
            if let Some((declared, definition_offset)) = declared_type(raw, name) {
                let position_has_default = arg_default_text(&field.name, arg).is_some();

                if !position_compatible(&declared, type_ref, position_has_default) {
                    let (use_line, use_column) = source_position(raw, *use_offset);
                    let (definition_line, definition_column) =
                        source_position(raw, definition_offset);
                    outcome.errors.push(
                        GraphQlError::validation(format!(
                            "Variable \"${name}\" of type \"{declared}\" used in position expecting type \"{type_ref}\"."
                        ))
                        .with_locations(&[
                            (definition_line, definition_column),
                            (use_line, use_column),
                        ]),
                    );
                }
            }
        }

        if lit.value.is_null() {
            if !is_required(type_ref) {
                continue;
            }
            let Some((name, _)) = &variable else {
                push(
                    outcome,
                    false,
                    format!("Expected value of type \"{type_ref}\", found null."),
                    literal_position,
                );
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

        validate_input_value(&lit, type_ref, kind, from_var, literal_position, outcome);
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
    refuse: bool,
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
            errors.push(
                GraphQlError::validation(format!(
                    "Cannot query field \"{}\" on type \"{type_name}\".{}",
                    field.name,
                    did_you_mean(&field.name, &names)
                ))
                .with_locations(&[(field.line, field.column)]),
            );
            continue;
        };

        errors.extend(meta_leaf_errors(field, type_ref));

        if refuse && is_meta_ref(type_ref) {
            errors.push(introspection_disabled(field));
        }

        collect_meta_errors(&field.selection, meta_base_type(type_ref), refuse, errors);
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
    introspection_errors_inner(field, kind, true)
}

pub fn introspection_errors_signed(
    field: &FieldSelection,
    kind: OperationKind,
) -> Vec<GraphQlError> {
    if kind == OperationKind::Query && matches!(field.name.as_str(), TYPE_FIELD | SCHEMA_FIELD) {
        introspection_errors_inner(field, kind, false)
    } else {
        introspection_errors(field, kind)
    }
}

pub fn type_introspection_root(field: &FieldSelection) -> bool {
    field.name == TYPE_FIELD
}

fn introspection_errors_inner(
    field: &FieldSelection,
    kind: OperationKind,
    refuse: bool,
) -> Vec<GraphQlError> {
    let root_field = field.name.as_str();

    if kind == OperationKind::Subscription {
        if !matches!(root_field, SCHEMA_FIELD | TYPE_FIELD | "__typename") {
            return Vec::new();
        }

        let mut errors = vec![
            GraphQlError::validation(ANONYMOUS_SUBSCRIPTION_INTROSPECTION)
                .with_locations(&[(field.line, field.column)]),
        ];

        if root_field != TYPENAME {
            errors.push(
                GraphQlError::validation(format!(
                    "Cannot query field \"{root_field}\" on type \"Subscription\"."
                ))
                .with_locations(&[(field.line, field.column)]),
            );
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

    if refuse {
        errors.push(introspection_disabled(field));
    }

    if root_field == TYPE_FIELD && field.argument("name").is_none() {
        errors.push(GraphQlError::validation(
            "Field \"__type\" argument \"name\" of type \"String!\" is required, but it was not provided.",
        ));
    }

    collect_meta_errors(
        &field.selection,
        meta_base_type(type_ref),
        refuse,
        &mut errors,
    );

    errors
}

pub fn introspection_type_answer(name: Option<&Value>, selections: &[FieldSelection]) -> Value {
    let Some((kind, type_name)) = name
        .and_then(Value::as_str)
        .and_then(resolve_introspected_type)
    else {
        return Value::Null;
    };

    let mut output = Map::new();

    for selection in selections {
        let value = match selection.name.as_str() {
            "kind" => json!(kind),
            "name" => json!(type_name),
            "enumValues" if kind == "ENUM" => enum_values_answer(type_name, selection),
            "fields" if kind == "OBJECT" => type_fields_answer(type_name, selection),
            "possibleTypes" if kind == "UNION" => union_possible_types_answer(type_name, selection),
            "inputFields" if kind == "INPUT_OBJECT" => input_fields_answer(type_name, selection),
            _ => Value::Null,
        };

        output.insert(selection.response_key().to_string(), value);
    }

    Value::Object(output)
}

pub fn schema_introspection_root(field: &FieldSelection) -> bool {
    field.name == SCHEMA_FIELD
}

fn schema_type_universe() -> Vec<(&'static str, &'static str)> {
    let mut types: Vec<(&'static str, &'static str)> = Vec::new();

    for name in SCALAR_TYPES {
        types.push((*name, "SCALAR"));
    }
    for (name, _) in ENUM_VALUES {
        types.push((*name, "ENUM"));
    }
    for (name, _) in INPUT_TYPES {
        types.push((*name, "INPUT_OBJECT"));
    }
    for (name, _) in UNION_REGISTRY {
        types.push((*name, "UNION"));
    }
    // A union member list can be authored as an object-shaped entry too, but a second row for the union
    // NAME would make `__schema.types` report one name under two kinds. The union row above is the truth
    // the reference gives; `resolve_introspected_type` already prefers UNION over TYPE_REGISTRY, so this
    // only aligns the list with what the single-type lookup answers.
    let union_names: std::collections::HashSet<&'static str> =
        UNION_REGISTRY.iter().map(|(name, _)| *name).collect();
    for (name, _, _) in TYPE_REGISTRY {
        if union_names.contains(name) {
            continue;
        }
        types.push((*name, "OBJECT"));
    }
    for (name, _) in super::operation_kind::ROOT_TYPE_NAMES {
        types.push((*name, "OBJECT"));
    }
    for (name, _) in META_TYPES {
        types.push((*name, "OBJECT"));
    }

    types
}

pub fn introspection_schema_answer(selections: &[FieldSelection]) -> Value {
    let mut output = Map::new();

    for selection in selections {
        let value = match selection.name.as_str() {
            "queryType" => introspection_type_answer(Some(&json!("Query")), &selection.selection),
            "mutationType" => {
                introspection_type_answer(Some(&json!("Mutation")), &selection.selection)
            }
            "subscriptionType" => {
                introspection_type_answer(Some(&json!("Subscription")), &selection.selection)
            }
            "types" => Value::Array(
                schema_type_universe()
                    .into_iter()
                    .map(|(name, kind)| {
                        let mut node = Map::new();
                        for sub in &selection.selection {
                            let v = match sub.name.as_str() {
                                "name" => json!(name),
                                "kind" => json!(kind),
                                _ => Value::Null,
                            };
                            node.insert(sub.response_key().to_string(), v);
                        }
                        Value::Object(node)
                    })
                    .collect(),
            ),
            "directives" => Value::Array(
                ["include", "skip", "deprecated", "specifiedBy", "oneOf"]
                    .into_iter()
                    .map(|name| {
                        let mut node = Map::new();
                        for sub in &selection.selection {
                            let v = match sub.name.as_str() {
                                "name" => json!(name),
                                _ => Value::Null,
                            };
                            node.insert(sub.response_key().to_string(), v);
                        }
                        Value::Object(node)
                    })
                    .collect(),
            ),
            "description" => Value::Null,
            _ => Value::Null,
        };
        output.insert(selection.response_key().to_string(), value);
    }

    Value::Object(output)
}

fn resolve_introspected_type(name: &str) -> Option<(&'static str, &'static str)> {
    if let Some((candidate, _)) = ENUM_VALUES.iter().find(|(candidate, _)| *candidate == name) {
        return Some(("ENUM", *candidate));
    }

    if let Some(candidate) = SCALAR_TYPES.iter().find(|candidate| **candidate == name) {
        return Some(("SCALAR", *candidate));
    }

    if let Some((candidate, _)) = super::operation_kind::ROOT_TYPE_NAMES
        .iter()
        .find(|(candidate, _)| *candidate == name)
    {
        return Some(("OBJECT", *candidate));
    }

    if let Some((candidate, _)) = UNION_REGISTRY
        .iter()
        .find(|(candidate, _)| *candidate == name)
    {
        return Some(("UNION", *candidate));
    }

    if let Some((candidate, _, _)) = TYPE_REGISTRY
        .iter()
        .find(|(candidate, _, _)| *candidate == name)
    {
        return Some(("OBJECT", *candidate));
    }

    // `__schema.types` already lists these six (the universe loop pushes META_TYPES as OBJECT), so a
    // `__type(name: "__Type")` that answered null was resolving less than the list it belongs to.
    if let Some((candidate, _)) = META_TYPES.iter().find(|(candidate, _)| *candidate == name) {
        return Some(("OBJECT", *candidate));
    }

    if let Some((member, _)) = UNION_REGISTRY
        .iter()
        .flat_map(|(_, members)| members.iter())
        .find(|(member, _)| *member == name)
    {
        return Some(("OBJECT", *member));
    }

    INPUT_TYPES
        .iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(candidate, _)| ("INPUT_OBJECT", *candidate))
}

fn include_deprecated(selection: &FieldSelection) -> bool {
    selection
        .argument("includeDeprecated")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn type_fields_answer(type_name: &str, selection: &FieldSelection) -> Value {
    let roots = crate::metadata::api::operation_kind::roots_of_type_name(type_name);
    let from_roots = roots.is_some();
    let entries: Vec<(&'static str, Option<&'static str>)> = if let Some(names) = roots {
        names
            .into_iter()
            .map(|name| (name, root_field_deprecation(type_name, name)))
            .collect()
    } else if let Some((fields, children)) = registry(type_name) {
        let mut names: Vec<&'static str> = fields.to_vec();
        for (child, _) in children {
            if !names.contains(child) {
                names.push(child);
            }
        }
        names
            .into_iter()
            .map(|name| (name, field_deprecation(type_name, name)))
            .collect()
    } else if let Some(fields) = meta_fields(type_name) {
        // The six spec meta types are authored in `META_TYPES` with their field lists and their type
        // references, so an OBJECT answer for them comes from the same table the aggregate `__schema`
        // list already uses. None of them carries a deprecated member, which is why the reason is None.
        fields.iter().map(|(name, _)| (*name, None)).collect()
    } else if let Some(fields) = union_member_fields(type_name) {
        fields
            .iter()
            .copied()
            .map(|name| (name, field_deprecation(type_name, name)))
            .collect()
    } else {
        return Value::Null;
    };
    let keep = include_deprecated(selection);

    Value::Array(
        entries
            .into_iter()
            .filter(|(_, reason)| keep || reason.is_none())
            .map(|(name, reason)| {
                let declared = if from_roots {
                    ROOT_TYPE_TEXTS
                        .iter()
                        .find(|(root, _)| *root == name)
                        .map(|(_, text)| *text)
                } else if let Some(fields) = meta_fields(type_name) {
                    fields
                        .iter()
                        .find(|(field, _)| *field == name)
                        .map(|(_, text)| *text)
                } else {
                    object_field_type(type_name, name)
                        .or_else(|| scalar_field_type(type_name, name))
                };

                member_answer(
                    name,
                    reason,
                    Some(type_name),
                    declared,
                    &selection.selection,
                )
            })
            .collect(),
    )
}

fn input_fields_answer(type_name: &str, selection: &FieldSelection) -> Value {
    let Some(fields) = input_fields(type_name) else {
        return Value::Null;
    };
    let keep = include_deprecated(selection);

    Value::Array(
        fields
            .iter()
            .filter(|(name, _, _, _)| keep || input_field_deprecation(type_name, name).is_none())
            .map(|(name, type_text, _, _)| {
                member_answer(
                    name,
                    input_field_deprecation(type_name, name),
                    None,
                    Some(type_text),
                    &selection.selection,
                )
            })
            .collect(),
    )
}

fn introspected_type_ref_answer(type_text: &str, selections: &[FieldSelection]) -> Value {
    let (kind, name, inner) = if let Some(stripped) = type_text.strip_suffix('!') {
        ("NON_NULL", None, stripped)
    } else if let Some(rest) = type_text
        .strip_prefix('[')
        .and_then(|value| value.strip_suffix(']'))
    {
        ("LIST", None, rest)
    } else {
        match resolve_introspected_type(type_text) {
            Some((kind, leaf)) => (kind, Some(leaf), ""),
            None => return Value::Null,
        }
    };
    let mut output = Map::new();

    for selection in selections {
        let value = match selection.name.as_str() {
            "kind" => json!(kind),
            "name" => name.map(|name| json!(name)).unwrap_or(Value::Null),
            "ofType" => {
                if inner.is_empty() {
                    Value::Null
                } else {
                    introspected_type_ref_answer(inner, &selection.selection)
                }
            }
            _ => Value::Null,
        };

        output.insert(selection.response_key().to_string(), value);
    }

    Value::Object(output)
}

fn member_answer(
    name: &str,
    reason: Option<&'static str>,
    root_type: Option<&str>,
    declared_type: Option<&'static str>,
    selections: &[FieldSelection],
) -> Value {
    let mut output = Map::new();

    for selection in selections {
        let field_value = match selection.name.as_str() {
            "name" => json!(name),
            "isDeprecated" => json!(reason.is_some()),
            "deprecationReason" => reason.map(|reason| json!(reason)).unwrap_or(Value::Null),
            "type" => declared_type
                .map(|text| introspected_type_ref_answer(text, &selection.selection))
                .unwrap_or(Value::Null),
            "args" => {
                let Some(type_name) = root_type else {
                    output.insert(
                        selection.response_key().to_string(),
                        Value::Array(Vec::new()),
                    );
                    continue;
                };
                field_arguments_answer(type_name, name, selection)
            }
            _ => Value::Null,
        };

        output.insert(selection.response_key().to_string(), field_value);
    }

    Value::Object(output)
}

fn field_arguments_answer(root_name: &str, field_name: &str, selection: &FieldSelection) -> Value {
    let Some(args) = ARG_SPECS
        .iter()
        .find(|(name, _)| *name == field_name)
        .map(|(_, specs)| *specs)
    else {
        return Value::Array(Vec::new());
    };
    let keep = include_deprecated(selection);

    Value::Array(
        args.iter()
            .filter(|(arg, _, _, _)| {
                keep || argument_deprecation(root_name, field_name, arg).is_none()
            })
            .map(|(arg, type_text, _, _)| {
                member_answer(
                    arg,
                    argument_deprecation(root_name, field_name, arg),
                    None,
                    Some(type_text),
                    &selection.selection,
                )
            })
            .collect(),
    )
}

fn enum_values_answer(enum_name: &str, selection: &FieldSelection) -> Value {
    let include_deprecated = include_deprecated(selection);
    let Some((_, values)) = ENUM_VALUES.iter().find(|(name, _)| *name == enum_name) else {
        return Value::Null;
    };
    let values: &[&str] = values;

    Value::Array(
        values
            .iter()
            .copied()
            .filter(|value| {
                include_deprecated
                    || !ENUM_VALUE_DEPRECATIONS
                        .iter()
                        .any(|dep| dep.0 == enum_name && dep.1 == *value)
            })
            .map(|value| enum_value_answer(value, enum_name, &selection.selection))
            .collect(),
    )
}

fn enum_value_answer(value: &str, enum_name: &str, selections: &[FieldSelection]) -> Value {
    let deprecation = ENUM_VALUE_DEPRECATIONS
        .iter()
        .find(|dep| dep.0 == enum_name && dep.1 == value);
    let mut output = Map::new();

    for selection in selections {
        let field_value = match selection.name.as_str() {
            "name" => json!(value),
            "isDeprecated" => json!(deprecation.is_some()),
            "deprecationReason" => deprecation
                .map(|(_, _, reason)| json!(reason))
                .unwrap_or(Value::Null),
            _ => Value::Null,
        };

        output.insert(selection.response_key().to_string(), field_value);
    }

    Value::Object(output)
}

pub fn is_validated_root(field: &str) -> bool {
    ROOT_FIELDS.iter().any(|(name, _)| *name == field)
        || ARG_SPECS.iter().any(|(name, _)| *name == field)
}

pub fn root_declares_nullable_data(field: &str) -> bool {
    ROOT_TYPE_TEXTS
        .iter()
        .find(|(name, _)| *name == field)
        .is_some_and(|(_, type_ref)| !type_ref.ends_with('!'))
}

pub fn validate(
    field: &FieldSelection,
    kind: OperationKind,
    raw: &str,
    variables: &Value,
    arg_lits: &[ArgumentNode],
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
            outcome.errors.push(
                GraphQlError::validation(format!(
                    "Field \"{}\" of type \"{type_ref}\" must have a selection of subfields. Did you mean \"{} {{ ... }}\"?",
                    field.name, field.name
                ))
                .with_locations(&[(field.line, field.column)]),
            );
        }

        if !field.selection.is_empty() && leaf {
            let locations: Vec<(usize, usize)> = field_start_offset(raw, field.line, field.column)
                .and_then(|start| selection_set_offset(raw, start))
                .map(|offset| source_position(raw, offset))
                .into_iter()
                .collect();
            outcome.errors.push(
                GraphQlError::validation(format!(
                    "Field \"{}\" must not have a selection since type \"{type_ref}\" has no subfields.",
                    field.name
                ))
                .with_locations(&locations),
            );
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
        let root_type = ROOT_FIELDS
            .iter()
            .find(|(name, _)| *name == field.name)
            .map(|(_, type_name)| *type_name)
            .or_else(|| {
                ROOT_TYPE_TEXTS
                    .iter()
                    .find(|(name, _)| *name == field.name)
                    .map(|(_, type_ref)| named_type(type_ref))
            });
        if let Some(type_name) = root_type {
            validate_selection(&field.selection, type_name, raw, &mut outcome.errors);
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
        assert!(is_validated_root("destroyView"));
        assert!(is_validated_root("upsertPermissionFlags"));
        assert!(!is_validated_root("views"));
        assert!(!is_validated_root("viewFields"));
        assert!(is_validated_root("commandMenuItems"));
    }

    #[test]
    fn the_live_command_menu_document_passes_the_selection_validator() {
        let document = concat!(
            "query FindManyCommandMenuItems { commandMenuItems { ...CommandMenuItemFields __typename } } ",
            "fragment CommandMenuItemFields on CommandMenuItem { id universalIdentifier applicationId ",
            "coreWorkflowVersionId workflowVersionId frontComponentId frontComponent { id name isHeadless ",
            "__typename } engineComponentKey label icon shortLabel position isPinned payload { ",
            "... on PathCommandMenuItemPayload { path __typename } __typename } hotKeys ",
            "conditionalAvailabilityExpression conditionalPinnedExpression availabilityType ",
            "availabilityObjectMetadataId availabilityCoreObjectName navigationTargetObjectMetadataId ",
            "pageLayoutId isActive __typename }",
        );
        let (codes, coerce) = probe(document, json!({}));
        assert!(
            codes.is_empty(),
            "the front-app document must validate: {codes:?}"
        );
        assert!(!coerce);
    }

    #[test]
    fn a_subfield_the_reference_command_menu_type_lacks_is_rejected_on_the_root() {
        assert_eq!(
            messages("query{ commandMenuItems { bogusZzz } }", json!({})),
            vec!["Cannot query field \"bogusZzz\" on type \"CommandMenuItem\"."]
        );
    }

    #[test]
    fn the_command_menu_root_rejects_the_legacy_connection_caller() {
        assert_eq!(
            messages(
                "query{ commandMenuItems(paging: { first: 500 }, filter: {}) { edges { node { id label } } totalCount } }",
                json!({})
            ),
            vec![
                "Unknown argument \"paging\" on field \"Query.commandMenuItems\".",
                "Unknown argument \"filter\" on field \"Query.commandMenuItems\".",
                "Cannot query field \"edges\" on type \"CommandMenuItem\".",
                "Cannot query field \"totalCount\" on type \"CommandMenuItem\".",
            ]
        );
    }

    #[test]
    fn every_declared_default_names_a_tabled_argument() {
        for (root, args) in ARG_DEFAULTS {
            let (_, specs) = ARG_SPECS
                .iter()
                .find(|(name, _)| *name == *root)
                .unwrap_or_else(|| panic!("{root} declares defaults but no argument specs"));
            for (arg, _) in *args {
                assert!(
                    specs.iter().any(|(name, ..)| *name == *arg),
                    "{root}.{arg} has a default but no argument spec"
                );
            }
        }
        assert!(ARG_SPECS
            .iter()
            .any(|(name, _)| *name == "webhook" || *name == "createOneRole"));
    }

    #[test]
    fn declared_argument_defaults_are_the_values_the_reference_omits() {
        assert_eq!(
            argument_default("objects", "paging"),
            Some(json!({ "first": 10 }))
        );
        assert_eq!(argument_default("objects", "filter"), Some(json!({})));
        assert_eq!(
            argument_default("fields", "paging"),
            Some(json!({ "first": 10 }))
        );
        assert_eq!(argument_default("agentRuns", "limit"), Some(json!(100)));
        assert_eq!(
            argument_default("appKeyValue", "scope"),
            Some(json!("WORKSPACE"))
        );
        assert_eq!(
            argument_default("deleteAppKeyValue", "scope"),
            Some(json!("WORKSPACE"))
        );
        assert_eq!(
            argument_default("exportApplication", "shouldIncludeSourceFiles"),
            Some(json!(false))
        );
        assert_eq!(
            argument_default("checkoutSession", "requirePaymentMethod"),
            Some(json!(true))
        );
        assert_eq!(
            argument_default("completeBookCallOnboardingStep", "hasBookedCall"),
            Some(json!(false))
        );
        assert_eq!(
            argument_default("skipSyncEmailOnboardingStep", "isAutoSkipped"),
            Some(json!(false))
        );
        assert_eq!(argument_default("getRole", "id"), None);
        assert_eq!(argument_default("objects", "nope"), None);
    }

    #[test]
    fn every_argument_default_parses_and_agrees_with_its_declared_type() {
        let mut offenders: Vec<String> = Vec::new();
        let mut seen_roots: Vec<&str> = Vec::new();
        let mut checked = 0usize;

        for (root, args) in ARG_DEFAULTS {
            if seen_roots.contains(root) {
                offenders.push(format!("{root} appears twice in the ARG_DEFAULTS table"));
            }
            seen_roots.push(root);

            let Some((_, specs)) = ARG_SPECS.iter().find(|(name, _)| *name == *root) else {
                offenders.push(format!("{root} declares defaults but no argument specs"));
                continue;
            };

            let mut seen_args: Vec<&str> = Vec::new();

            for (arg, text) in *args {
                checked += 1;

                if seen_args.contains(arg) {
                    offenders.push(format!(
                        "{root}.{arg} appears twice in its ARG_DEFAULTS row"
                    ));
                }
                seen_args.push(arg);

                let Some(spec) = specs.iter().find(|(name, ..)| *name == *arg) else {
                    offenders.push(format!("{root}.{arg} has a default but no argument spec"));
                    continue;
                };

                let value = match serde_json::from_str::<Value>(text) {
                    Ok(value) => value,
                    Err(error) => {
                        offenders.push(format!(
                            "{root}.{arg} default {text:?} is not valid JSON: {error}"
                        ));
                        continue;
                    }
                };

                if argument_default(root, arg).as_ref() != Some(&value) {
                    offenders.push(format!(
                        "{root}.{arg} default {text:?} parses but the lookup answers no value"
                    ));
                }

                let declared = if spec.3.starts_with("I:") {
                    "object"
                } else if spec.3.starts_with("E:") {
                    "string"
                } else if is_list_type(spec.1) {
                    "array"
                } else {
                    match bare_type(spec.1) {
                        "Boolean" => "bool",
                        "Int" | "Float" => "number",
                        "String" | "ID" | "UUID" | "DateTime" | "Timestamp" => "string",
                        _ => "any",
                    }
                };

                let actual = match &value {
                    Value::Object(_) => "object",
                    Value::Array(_) => "array",
                    Value::Bool(_) => "bool",
                    Value::Number(_) => "number",
                    Value::String(_) => "string",
                    Value::Null => "null",
                };

                if declared != "any" && declared != actual {
                    offenders.push(format!(
                        "{root}.{arg} default {text:?} is {actual} but the spec declares {}",
                        spec.1
                    ));
                }
            }
        }

        assert!(
            checked > 0,
            "the ARG_DEFAULTS table carries no argument entries at all"
        );
        assert_eq!(
            offenders,
            Vec::<String>::new(),
            "an ARG_DEFAULTS entry the lookup drops without an error"
        );
    }

    #[test]
    fn defaulted_arguments_stay_omittable_and_still_type_check() {
        for query in [
            "query{ objects{ edges{ node{ id } } } }",
            "query{ fields{ edges{ node{ id } } } }",
            "query{ objects(paging:{first:1}, filter:{}){ edges{ node{ id } } } }",
            "query{ fields(paging:{first:1}, filter:{}){ edges{ node{ id } } } }",
        ] {
            let (codes, coerce) = codes_and_coercion(query, json!({}));
            assert!(codes.is_empty(), "{query} -> {codes:?}");
            assert!(!coerce, "{query}");
        }

        assert_eq!(
            messages(
                "query{ objects(paging:5){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Expected value of type \"CursorPaging!\", found 5."]
        );
        assert_eq!(
            messages(
                "query{ objects(filter:{nope:1}){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Field \"nope\" is not defined by type \"ObjectFilter\"."]
        );
        assert_eq!(
            messages(
                "query{ fields(filter:null){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Expected value of type \"FieldFilter!\", found null."]
        );
        assert_eq!(
            messages("mutation{ deleteView(id:5) }", json!({})),
            vec!["String cannot represent a non string value: 5"]
        );
        assert_eq!(
            messages(
                "mutation D($id: UUID!){ deleteView(id:$id) }",
                json!({ "id": "00000000-0000-0000-0000-000000000000" })
            ),
            vec!["Variable \"$id\" of type \"UUID!\" used in position expecting type \"String!\"."]
        );
    }

    #[test]
    fn a_list_variable_at_a_scalar_position_carries_the_type_mismatch_refusal() {
        let (codes, coerce) = codes_and_coercion(
            "mutation D($id: [String!]!){ deleteView(id:$id) }",
            json!({ "id": ["x"] }),
        );
        assert_eq!(codes, vec!["GRAPHQL_VALIDATION_FAILED"]);
        assert!(!coerce);
        assert_eq!(
            messages(
                "mutation D($id: [String!]!){ deleteView(id:$id) }",
                json!({ "id": ["x"] })
            ),
            vec!["Variable \"$id\" of type \"[String!]!\" used in position expecting type \"String!\"."]
        );
    }

    #[test]
    fn variable_type_mismatches_carry_the_definition_and_use_locations() {
        let outcome = outcome_of(
            "query($id: UUID!){getPageLayout(id:$id){id}}",
            json!({ "id": "not-a-uuid" }),
        );
        assert_eq!(outcome.errors.len(), 1);
        assert_eq!(
            outcome.errors[0].locations.as_deref(),
            Some(&json!([
                { "line": 1, "column": 7 },
                { "line": 1, "column": 36 }
            ]))
        );

        let outcome = outcome_of(
            "query X(\n  $id: UUID!\n){getPageLayout(id:$id){id}}",
            json!({ "id": "not-a-uuid" }),
        );
        assert_eq!(outcome.errors.len(), 1);
        assert_eq!(
            outcome.errors[0].locations.as_deref(),
            Some(&json!([
                { "line": 2, "column": 3 },
                { "line": 3, "column": 20 }
            ]))
        );
    }

    #[test]
    fn validation_errors_carry_the_reference_positions() {
        let cases = [
            (
                "query{getPageLayout(id:\"not-a-uuid\", bogusArg:1){id}}",
                1,
                38,
            ),
            (
                "query{getPageLayout(id:\"x\", pageLayoutType:5){id}}",
                1,
                29,
            ),
            ("query{getPageLayout{id}}", 1, 7),
            ("query{getPageLayout(id:5){id}}", 1, 24),
            ("query{getPageLayout(id:[\"x\"]){id}}", 1, 24),
            ("query{getPageLayout(id:null){id}}", 1, 24),
            ("query{getPageLayout(id:\"not-a-uuid\"){bogusField}}", 1, 38),
            ("query{currentUser}", 1, 7),
            ("query{currentUser{id{x}}}", 1, 21),
            ("mutation{trackAnalytics(type:5){success}}", 1, 30),
        ];

        for (document, line, column) in cases {
            let outcome = outcome_of(document, json!({}));

            assert_eq!(
                outcome.errors.len(),
                1,
                "expected exactly one refusal for {document}"
            );
            assert_eq!(
                outcome.errors[0].locations.as_deref(),
                Some(&json!([{ "line": line, "column": column }])),
                "location mismatch for {document}"
            );
        }
    }

    #[test]
    fn missing_required_metadata_arguments_answer_the_reference_wording() {
        let cases = [
            (
                "query{ getRole{ id } }",
                "Field \"getRole\" argument \"id\" of type \"UUID!\" is required, but it was not provided.",
            ),
            (
                "query{ webhook{ url } }",
                "Field \"webhook\" argument \"id\" of type \"UUID!\" is required, but it was not provided.",
            ),
            (
                "query{ commandMenuItem{ id } }",
                "Field \"commandMenuItem\" argument \"id\" of type \"UUID!\" is required, but it was not provided.",
            ),
            (
                "query{ navigationMenuItem{ id } }",
                "Field \"navigationMenuItem\" argument \"id\" of type \"UUID!\" is required, but it was not provided.",
            ),
            (
                "query{ validationRules{ id } }",
                "Field \"validationRules\" argument \"objectMetadataId\" of type \"UUID!\" is required, but it was not provided.",
            ),
            (
                "query{ validationRulesReadingField{ id } }",
                "Field \"validationRulesReadingField\" argument \"fieldMetadataId\" of type \"UUID!\" is required, but it was not provided.",
            ),
            (
                "mutation{ deleteOneRole{ id } }",
                "Field \"deleteOneRole\" argument \"roleId\" of type \"UUID!\" is required, but it was not provided.",
            ),
            (
                "mutation{ createOneRole{ id } }",
                "Field \"createOneRole\" argument \"createRoleInput\" of type \"CreateRoleInput!\" is required, but it was not provided.",
            ),
            (
                "mutation{ updateOneRole{ id } }",
                "Field \"updateOneRole\" argument \"updateRoleInput\" of type \"UpdateRoleInput!\" is required, but it was not provided.",
            ),
            (
                "mutation{ updateWorkspaceMemberRole{ id } }",
                "Field \"updateWorkspaceMemberRole\" argument \"workspaceMemberId\" of type \"UUID!\" is required, but it was not provided.",
            ),
            (
                "mutation{ updateWorkspaceMemberRole{ id } }",
                "Field \"updateWorkspaceMemberRole\" argument \"roleId\" of type \"UUID!\" is required, but it was not provided.",
            ),
            (
                "mutation{ updateManyObjects{ id } }",
                "Field \"updateManyObjects\" argument \"inputs\" of type \"[UpdateOneObjectInput!]!\" is required, but it was not provided.",
            ),
            (
                "mutation{ upsertPermissionFlags{ id } }",
                "Field \"upsertPermissionFlags\" argument \"upsertPermissionFlagsInput\" of type \"UpsertPermissionFlagsInput!\" is required, but it was not provided.",
            ),
            (
                "mutation{ createViewGroup{ id } }",
                "Field \"createViewGroup\" argument \"input\" of type \"CreateViewGroupInput!\" is required, but it was not provided.",
            ),
            (
                "mutation{ deleteView{ id } }",
                "Field \"deleteView\" argument \"id\" of type \"String!\" is required, but it was not provided.",
            ),
            (
                "mutation{ destroyView{ id } }",
                "Field \"destroyView\" argument \"id\" of type \"String!\" is required, but it was not provided.",
            ),
            (
                "mutation{ deleteViewFilterGroup{ id } }",
                "Field \"deleteViewFilterGroup\" argument \"id\" of type \"String!\" is required, but it was not provided.",
            ),
            (
                "mutation{ updateViewFilterGroup{ id } }",
                "Field \"updateViewFilterGroup\" argument \"id\" of type \"String!\" is required, but it was not provided.",
            ),
            (
                "mutation{ updateViewFilterGroup{ id } }",
                "Field \"updateViewFilterGroup\" argument \"input\" of type \"UpdateViewFilterGroupInput!\" is required, but it was not provided.",
            ),
        ];
        for (query, expected) in cases {
            let errors = messages(query, json!({}));
            assert!(
                errors.contains(&expected.to_string()),
                "{query} answered {errors:?}, expected {expected:?}"
            );
        }
    }

    #[test]
    fn unknown_arguments_on_newly_tabled_roots_are_reported_with_the_reference_text() {
        let errors = hidden_messages("query{ getRole(nope:1){ id } }", json!({}));
        assert!(
            errors.contains(&"Unknown argument \"nope\" on field \"Query.getRole\".".to_string()),
            "{errors:?}"
        );
        assert!(
            errors.contains(
                &"Field \"getRole\" argument \"id\" of type \"UUID!\" is required, but it was not provided."
                    .to_string()
            ),
            "{errors:?}"
        );
        assert_eq!(
            messages(
                "query{ fields(nonsense:1){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Unknown argument \"nonsense\" on field \"Query.fields\"."]
        );
        assert_eq!(
            messages(
                "query{ objects(nonsense:1){ edges{ node{ id } } } }",
                json!({})
            ),
            vec!["Unknown argument \"nonsense\" on field \"Query.objects\"."]
        );
        assert_eq!(
            messages(
                "mutation{ createOneRole(createRoleInput:{nope:1}){ id } }",
                json!({})
            ),
            vec![
                "Field \"CreateRoleInput.label\" of required type \"String!\" was not provided.",
                "Field \"nope\" is not defined by type \"CreateRoleInput\".",
            ]
        );
    }

    #[test]
    fn newly_tabled_roots_keep_the_reference_argument_declaration_order() {
        let expected: &[(&str, &[&str])] = &[
            ("objects", &["paging", "filter"]),
            ("fields", &["paging", "filter"]),
            (
                "exportApplication",
                &[
                    "universalIdentifier",
                    "shouldIncludeDependencies",
                    "shouldIncludeSourceFiles",
                    "shouldIncludeSourceDependencies",
                    "shouldIncludeLogicFunctionSources",
                    "shouldIncludePublicAssets",
                ],
            ),
            (
                "checkoutSession",
                &[
                    "recurringInterval",
                    "plan",
                    "requirePaymentMethod",
                    "successUrlPath",
                ],
            ),
            (
                "createSubscriptionPaymentIntent",
                &[
                    "recurringInterval",
                    "plan",
                    "requirePaymentMethod",
                    "successUrlPath",
                    "idempotencyKey",
                ],
            ),
            (
                "updateWorkspaceMemberRole",
                &["workspaceMemberId", "roleId"],
            ),
        ];

        for (root, names) in expected {
            let (_, specs) = ARG_SPECS
                .iter()
                .find(|(name, _)| name == root)
                .unwrap_or_else(|| panic!("{root} has no argument specs"));
            let declared: Vec<&str> = specs.iter().map(|(name, ..)| *name).collect();
            assert_eq!(declared, names.to_vec(), "{root} argument order drifted");
        }
    }

    #[test]
    fn the_reordered_roots_keep_the_reference_argument_declaration_order() {
        let expected: &[(&str, &[&str])] = &[
            ("addAgentChatMessageReaction", &["messageId", "emoji"]),
            (
                "agentChatChannelThreadIds",
                &[
                    "channelId",
                    "status",
                    "assignment",
                    "filter",
                    "first",
                    "after",
                ],
            ),
            (
                "assignAgentChatThread",
                &["threadId", "assigneeWorkspaceMemberId"],
            ),
            (
                "authorizeApp",
                &[
                    "clientId",
                    "codeChallenge",
                    "redirectUrl",
                    "state",
                    "scope",
                    "issuer",
                    "resource",
                ],
            ),
            (
                "billingPortalSession",
                &["returnUrlPath", "forPaymentMethodUpdate"],
            ),
            (
                "chatMessages",
                &["threadId", "agentUniversalIdentifier", "threadKey"],
            ),
            (
                "chatStreamCatchupChunks",
                &["threadId", "agentUniversalIdentifier", "threadKey"],
            ),
            ("completeNewWorkspaceLogoUpload", &["workspaceId", "fileId"]),
            (
                "createDevelopmentApplication",
                &["universalIdentifier", "name"],
            ),
            (
                "createFileUpload",
                &[
                    "filename",
                    "size",
                    "fileFolder",
                    "fieldMetadataId",
                    "fieldMetadataUniversalIdentifier",
                ],
            ),
            (
                "createNewWorkspaceLogoUpload",
                &["workspaceId", "filename", "size"],
            ),
            (
                "createObjectEvent",
                &["event", "recordId", "objectMetadataId", "properties"],
            ),
            ("createPublicDomain", &["domain", "applicationId"]),
            (
                "emailPasswordResetLink",
                &["email", "workspaceId", "captchaToken"],
            ),
            ("eventLogsLive", &["table", "fieldFilters"]),
            (
                "findApplicationRegistrationMonitoring",
                &["id", "periodStart", "periodEnd"],
            ),
            (
                "findApplicationRegistrationStats",
                &["id", "periodStart", "periodEnd"],
            ),
            (
                "findInstallApplicationJobStatus",
                &["universalIdentifier", "jobId"],
            ),
            (
                "findUninstallApplicationJobStatus",
                &["universalIdentifier", "jobId"],
            ),
            (
                "findUpgradeApplicationJobStatus",
                &["universalIdentifier", "jobId"],
            ),
            (
                "generateTwoFactorAuthenticationRecoveryCode",
                &["userId", "otp"],
            ),
            (
                "getAuthTokensFromOTP",
                &["otp", "loginToken", "captchaToken", "origin"],
            ),
            (
                "getAuthTokensFromTwoFactorAuthenticationRecoveryCode",
                &["recoveryCode", "loginToken", "captchaToken", "origin"],
            ),
            (
                "getAutoCompleteAddress",
                &["address", "token", "country", "isFieldCity"],
            ),
            (
                "getLoginTokenFromCredentials",
                &[
                    "email",
                    "password",
                    "captchaToken",
                    "locale",
                    "verifyEmailRedirectPath",
                    "origin",
                ],
            ),
            ("moveAgentChatThreadToChannel", &["threadId", "channelId"]),
            (
                "onAgentChatEvent",
                &["threadId", "agentUniversalIdentifier", "threadKey", "runId"],
            ),
            ("removeAgentChatMessageReaction", &["messageId", "emoji"]),
            ("removeRecordShare", &["target", "principal"]),
            (
                "resendEmailVerificationToken",
                &["email", "affiliatePartnerName", "origin"],
            ),
            ("retryChatMessage", &["threadId", "modelId"]),
            (
                "saveImapSmtpCaldavAccount",
                &["handle", "connectionParameters", "id"],
            ),
            (
                "sendChatMessage",
                &[
                    "threadId",
                    "text",
                    "messageId",
                    "browsingContext",
                    "modelId",
                    "fileAttachments",
                    "mentionedWorkspaceMemberIds",
                    "channelId",
                    "shouldAssistantReply",
                    "isAssistantParticipant",
                    "isAssistantMentioned",
                    "recipientWorkspaceMemberIds",
                ],
            ),
            ("setRecordPrivate", &["target", "isPrivate"]),
            ("setRecordShare", &["target", "principal", "accessLevel"]),
            (
                "signUp",
                &[
                    "email",
                    "password",
                    "captchaToken",
                    "locale",
                    "verifyEmailRedirectPath",
                    "affiliatePartnerName",
                ],
            ),
            (
                "signUpInWorkspace",
                &[
                    "email",
                    "password",
                    "workspaceId",
                    "workspaceInviteHash",
                    "workspacePersonalInviteToken",
                    "captchaToken",
                    "locale",
                    "verifyEmailRedirectPath",
                ],
            ),
            (
                "snoozeAgentChatThreadInChannel",
                &["threadId", "snoozedUntil"],
            ),
            (
                "syncApplication",
                &["manifest", "dryRun", "inferDeletionFromMissingEntities"],
            ),
            ("trackAnalytics", &["type", "name", "event", "properties"]),
            (
                "updateAgentChatThreadInboxState",
                &["threadIds", "action", "snoozedUntil"],
            ),
            (
                "updateOneApplicationVariable",
                &["key", "value", "applicationId"],
            ),
            (
                "updatePasswordViaResetToken",
                &["passwordResetToken", "newPassword"],
            ),
            (
                "uploadApplicationFile",
                &[
                    "file",
                    "applicationUniversalIdentifier",
                    "fileFolder",
                    "filePath",
                ],
            ),
            (
                "uploadFilesFieldFileByUniversalIdentifier",
                &["file", "fieldMetadataUniversalIdentifier"],
            ),
            ("uploadNewWorkspaceLogo", &["workspaceId", "file"]),
            (
                "verifyEmailAndGetLoginToken",
                &["emailVerificationToken", "email", "captchaToken", "origin"],
            ),
            (
                "verifyEmailAndGetWorkspaceAgnosticToken",
                &["emailVerificationToken", "email", "captchaToken"],
            ),
        ];

        for (root, names) in expected {
            let (_, specs) = ARG_SPECS
                .iter()
                .find(|(name, _)| name == root)
                .unwrap_or_else(|| panic!("{root} has no argument specs"));
            let declared: Vec<&str> = specs.iter().map(|(name, ..)| *name).collect();
            assert_eq!(declared, names.to_vec(), "{root} argument order drifted");
        }
    }

    #[test]
    fn the_enum_value_registries_keep_the_reference_value_declaration_order() {
        let expected: &[(&str, &[&str])] = &[
            (
                "AgentChatChannelAssignmentFilter",
                &["ANY", "ASSIGNED", "UNASSIGNED", "ASSIGNED_TO_ME"],
            ),
            (
                "AgentChatChannelThreadFilter",
                &["ANY", "NEEDS_INPUT", "MENTIONED"],
            ),
            ("AgentChatChannelThreadStatus", &["OPEN", "SNOOZED", "DONE"]),
            (
                "AgentChatInboxAction",
                &[
                    "READ",
                    "UNREAD",
                    "ARCHIVE",
                    "SNOOZE",
                    "MOVE_TO_INBOX",
                    "SUBSCRIBE",
                    "UNSUBSCRIBE",
                ],
            ),
            (
                "AgentTurnStatus",
                &[
                    "RUNNING",
                    "WAITING_FOR_INPUT",
                    "COMPLETED",
                    "CANCELLED",
                    "FAILED",
                ],
            ),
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
                "AiChatAssistantMode",
                &["NEVER", "MENTION_ONLY", "AUTOMATIC"],
            ),
            (
                "AiModelTier",
                &["extraFast", "fast", "balanced", "smart", "extraSmart"],
            ),
            (
                "AllMetadataName",
                &[
                    "fieldMetadata",
                    "fieldMetadataOption",
                    "objectMetadata",
                    "view",
                    "viewField",
                    "viewFieldGroup",
                    "viewGroup",
                    "viewSort",
                    "rowLevelPermissionPredicate",
                    "rowLevelPermissionPredicateGroup",
                    "rowLevelPermissionRule",
                    "viewFilterGroup",
                    "index",
                    "logicFunction",
                    "viewFilter",
                    "role",
                    "roleTarget",
                    "agent",
                    "skill",
                    "pageLayout",
                    "pageLayoutWidget",
                    "pageLayoutTab",
                    "commandMenuItem",
                    "navigationMenuItem",
                    "rolePermissionFlag",
                    "permissionFlag",
                    "objectPermission",
                    "fieldPermission",
                    "frontComponent",
                    "webhook",
                    "applicationVariable",
                    "connectionProvider",
                    "messagingProvider",
                    "mcpServer",
                    "searchFieldMetadata",
                    "timelineActivityType",
                    "settingsMenuItem",
                    "relatedRecordPath",
                    "validationRule",
                    "workflow",
                    "workflowVersion",
                    "agentChatChannel",
                    "agentChatChannelRole",
                ],
            ),
            ("AppKeyValueScope", &["WORKSPACE", "SERVER"]),
            (
                "ApplicationExportCoverageStatus",
                &[
                    "EXPORTED",
                    "ENGINE_DERIVED",
                    "EXCLUDED",
                    "UNSUPPORTED",
                    "FOREIGN_OWNED",
                ],
            ),
            (
                "ApplicationHealthStatus",
                &[
                    "OK", "SUCCESS", "INFO", "WARNING", "ERROR", "NEUTRAL", "UNKNOWN",
                ],
            ),
            (
                "ApplicationRegistrationSourceType",
                &["NPM", "TARBALL", "LOCAL", "OAUTH_ONLY", "BUNDLED"],
            ),
            ("ApplicationVariableScope", &["WORKSPACE", "USER"]),
            ("AxisNameDisplay", &["NONE", "X", "Y", "BOTH"]),
            ("BarChartGroupMode", &["STACKED", "GROUPED"]),
            ("BarChartLayout", &["VERTICAL", "HORIZONTAL"]),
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
                "BillingPlanKey",
                &["PRO", "ENTERPRISE", "PRO_V2", "ORGANIZATION_V2"],
            ),
            (
                "BillingProductKey",
                &["BASE_PRODUCT", "RESOURCE_CREDIT", "APPLICATION"],
            ),
            (
                "CalendarChannelContactAutoCreationPolicy",
                &[
                    "AS_PARTICIPANT_AND_ORGANIZER",
                    "AS_PARTICIPANT",
                    "AS_ORGANIZER",
                    "NONE",
                ],
            ),
            (
                "CalendarChannelSyncStage",
                &[
                    "PENDING_CONFIGURATION",
                    "CALENDAR_EVENT_LIST_FETCH_PENDING",
                    "CALENDAR_EVENT_LIST_FETCH_SCHEDULED",
                    "CALENDAR_EVENT_LIST_FETCH_ONGOING",
                    "CALENDAR_EVENTS_IMPORT_PENDING",
                    "CALENDAR_EVENTS_IMPORT_SCHEDULED",
                    "CALENDAR_EVENTS_IMPORT_ONGOING",
                    "FAILED",
                ],
            ),
            (
                "CalendarChannelSyncStatus",
                &[
                    "NOT_SYNCED",
                    "ONGOING",
                    "ACTIVE",
                    "FAILED_INSUFFICIENT_PERMISSIONS",
                    "FAILED_UNKNOWN",
                ],
            ),
            ("ChartNumberFormat", &["SHORT", "FULL"]),
            (
                "CommandMenuItemAvailabilityType",
                &[
                    "GLOBAL",
                    "GLOBAL_OBJECT_CONTEXT",
                    "RECORD_SELECTION",
                    "FALLBACK",
                ],
            ),
            ("ConnectionProviderScope", &["WORKSPACE", "USER"]),
            (
                "DatabaseEventAction",
                &[
                    "CREATED",
                    "UPDATED",
                    "DELETED",
                    "DESTROYED",
                    "RESTORED",
                    "UPSERTED",
                ],
            ),
            ("EmailConnectionSecurity", &["NONE", "STARTTLS", "SSL_TLS"]),
            (
                "EmailingDomainStatus",
                &["PENDING", "VERIFIED", "FAILED", "TEMPORARY_FAILURE"],
            ),
            (
                "EngineComponentKey",
                &[
                    "NAVIGATE_TO_NEXT_RECORD",
                    "NAVIGATE_TO_PREVIOUS_RECORD",
                    "CREATE_NEW_RECORD",
                    "DELETE_RECORDS",
                    "RESTORE_RECORDS",
                    "DESTROY_RECORDS",
                    "ADD_TO_FAVORITES",
                    "REMOVE_FROM_FAVORITES",
                    "EXPORT_RECORDS",
                    "UPDATE_MULTIPLE_RECORDS",
                    "MERGE_MULTIPLE_RECORDS",
                    "MERGE_WITH_RECORD",
                    "IMPORT_RECORDS",
                    "EXPORT_VIEW",
                    "SEE_DELETED_RECORDS",
                    "CREATE_NEW_VIEW",
                    "HIDE_DELETED_RECORDS",
                    "EDIT_RECORD_PAGE_LAYOUT",
                    "EDIT_DASHBOARD_LAYOUT",
                    "SAVE_DASHBOARD_LAYOUT",
                    "CANCEL_DASHBOARD_LAYOUT",
                    "DUPLICATE_DASHBOARD",
                    "DUPLICATE_MESSAGE_LIST",
                    "ADD_TO_MESSAGE_LIST",
                    "ADD_VIEW_TO_MESSAGE_LIST",
                    "ACTIVATE_WORKFLOW",
                    "DEACTIVATE_WORKFLOW",
                    "DISCARD_DRAFT_WORKFLOW",
                    "TEST_WORKFLOW",
                    "SEE_ACTIVE_VERSION_WORKFLOW",
                    "SEE_RUNS_WORKFLOW",
                    "SEE_VERSIONS_WORKFLOW",
                    "ADD_NODE_WORKFLOW",
                    "TIDY_UP_WORKFLOW",
                    "DUPLICATE_WORKFLOW",
                    "TOGGLE_WORKFLOW_VISIBILITY",
                    "SEE_WORKFLOW_WORKFLOW_RUN",
                    "STOP_WORKFLOW_RUN",
                    "RETRY_WORKFLOW_RUN",
                    "SEE_RUNS_WORKFLOW_VERSION",
                    "SEE_WORKFLOW_WORKFLOW_VERSION",
                    "USE_AS_DRAFT_WORKFLOW_VERSION",
                    "SEE_VERSIONS_WORKFLOW_VERSION",
                    "SEARCH_RECORDS",
                    "SEARCH_RECORDS_FALLBACK",
                    "ASK_AI",
                    "VIEW_PREVIOUS_AI_CHATS",
                    "NEW_AI_CHAT",
                    "SHARE_RECORD",
                    "MARK_AI_CHAT_AS_READ",
                    "MARK_AI_CHAT_AS_UNREAD",
                    "MARK_AI_CHAT_AS_DONE",
                    "REOPEN_AI_CHAT",
                    "SNOOZE_AI_CHAT",
                    "SUBSCRIBE_TO_AI_CHAT",
                    "UNSUBSCRIBE_FROM_AI_CHAT",
                    "ASSIGN_AI_CHAT",
                    "NAVIGATION",
                    "TRIGGER_WORKFLOW_VERSION",
                    "FRONT_COMPONENT_RENDERER",
                    "REPLY_TO_EMAIL_THREAD",
                    "COMPOSE_EMAIL",
                    "COMPOSE_CAMPAIGN",
                    "SEND_MESSAGE_CAMPAIGN",
                    "SEND_MESSAGE_CAMPAIGN_TEST",
                    "CANCEL_MESSAGE_CAMPAIGN",
                    "DUPLICATE_MESSAGE_CAMPAIGN",
                    "EMAIL_BLOCK_SETTINGS",
                    "EMAIL_PAGE_STYLE",
                    "GO_TO_PEOPLE",
                    "GO_TO_COMPANIES",
                    "GO_TO_DASHBOARDS",
                    "GO_TO_OPPORTUNITIES",
                    "GO_TO_SETTINGS",
                    "GO_TO_TASKS",
                    "GO_TO_NOTES",
                    "GO_TO_WORKFLOWS",
                    "GO_TO_RUNS",
                    "DELETE_SINGLE_RECORD",
                    "DELETE_MULTIPLE_RECORDS",
                    "RESTORE_SINGLE_RECORD",
                    "RESTORE_MULTIPLE_RECORDS",
                    "DESTROY_SINGLE_RECORD",
                    "DESTROY_MULTIPLE_RECORDS",
                    "EXPORT_FROM_RECORD_INDEX",
                    "EXPORT_FROM_RECORD_SHOW",
                    "EXPORT_MULTIPLE_RECORDS",
                ],
            ),
            (
                "EventLogTable",
                &[
                    "WORKSPACE_EVENT",
                    "PAGEVIEW",
                    "OBJECT_EVENT",
                    "USAGE_EVENT",
                    "APPLICATION_LOG",
                ],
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
                "FieldDisplayMode",
                &["CARD", "EDITOR", "FIELD", "VIEW", "TABLE"],
            ),
            (
                "FileFolder",
                &[
                    "RecordExport",
                    "CorePicture",
                    "AgentChat",
                    "BuiltLogicFunction",
                    "BuiltFrontComponent",
                    "PublicAsset",
                    "Source",
                    "FilesField",
                    "Dependencies",
                    "Workflow",
                    "EmailAttachment",
                    "EmailImage",
                    "AppTarball",
                    "GeneratedSdkClient",
                    "Dpa",
                    "WorkspaceDataExport",
                ],
            ),
            (
                "GettingStartedStepActionKey",
                &[
                    "CONNECT_MAILBOX",
                    "IMPORT_DATA",
                    "CUSTOMIZE_DATA_MODEL",
                    "INSTALL_APP",
                    "INVITE_TEAM",
                    "BOOK_CALL",
                    "HANDOVER_DEALS",
                    "FOLLOW_UP_DEALS",
                ],
            ),
            (
                "GraphOrderBy",
                &[
                    "FIELD_ASC",
                    "FIELD_DESC",
                    "FIELD_POSITION_ASC",
                    "FIELD_POSITION_DESC",
                    "VALUE_ASC",
                    "VALUE_DESC",
                    "MANUAL",
                ],
            ),
            (
                "JobState",
                &[
                    "COMPLETED",
                    "FAILED",
                    "ACTIVE",
                    "WAITING",
                    "DELAYED",
                    "PRIORITIZED",
                    "WAITING_CHILDREN",
                ],
            ),
            (
                "LogicFunctionExecutionStatus",
                &["IDLE", "SUCCESS", "ERROR"],
            ),
            (
                "MessageChannelContactAutoCreationPolicy",
                &["SENT_AND_RECEIVED", "SENT", "NONE"],
            ),
            (
                "MessageChannelSyncStage",
                &[
                    "PENDING_CONFIGURATION",
                    "MESSAGE_LIST_FETCH_PENDING",
                    "MESSAGE_LIST_FETCH_SCHEDULED",
                    "MESSAGE_LIST_FETCH_ONGOING",
                    "MESSAGES_IMPORT_PENDING",
                    "MESSAGES_IMPORT_SCHEDULED",
                    "MESSAGES_IMPORT_ONGOING",
                    "FAILED",
                ],
            ),
            (
                "MessageChannelSyncStatus",
                &[
                    "NOT_SYNCED",
                    "ONGOING",
                    "ACTIVE",
                    "FAILED_INSUFFICIENT_PERMISSIONS",
                    "FAILED_UNKNOWN",
                ],
            ),
            (
                "MessageChannelType",
                &["EMAIL", "SMS", "EMAIL_GROUP", "APP"],
            ),
            (
                "MessageChannelVisibility",
                &["METADATA", "SUBJECT", "SHARE_EVERYTHING"],
            ),
            (
                "MessageParticipantRole",
                &["FROM", "TO", "CC", "BCC", "REPLY_TO"],
            ),
            (
                "MessageSuppressionReason",
                &["BOUNCE", "COMPLAINT", "UNSUBSCRIBE", "TRACKING"],
            ),
            ("MessageSuppressionSource", &["WEBHOOK", "SYSTEM"]),
            ("MetadataEventAction", &["CREATED", "UPDATED", "DELETED"]),
            (
                "MetadataTranslationProvenance",
                &["WORKSPACE", "SHIPPED", "INHERITED"],
            ),
            (
                "ModelFamily",
                &["GPT", "CLAUDE", "GEMINI", "MISTRAL", "GROK"],
            ),
            (
                "NavigationMenuItemType",
                &[
                    "VIEW",
                    "FOLDER",
                    "LINK",
                    "OBJECT",
                    "RECORD",
                    "PAGE_LAYOUT",
                    "AGENT_CHAT_CHANNEL",
                    "NATIVE_PAGE",
                    "WORKFLOW",
                    "AGENT",
                    "TAB",
                    "SECTION",
                ],
            ),
            (
                "ObjectOpenRecordIn",
                &["SIDE_PANEL", "RECORD_PAGE", "USER_CHOICE"],
            ),
            (
                "ObjectRecordGroupByDateGranularity",
                &[
                    "DAY",
                    "MONTH",
                    "QUARTER",
                    "YEAR",
                    "WEEK",
                    "DAY_OF_THE_WEEK",
                    "MONTH_OF_THE_YEAR",
                    "QUARTER_OF_THE_YEAR",
                    "NONE",
                ],
            ),
            (
                "OnboardingStatus",
                &[
                    "PLAN_REQUIRED",
                    "WORKSPACE_ACTIVATION",
                    "PROFILE_CREATION",
                    "SYNC_EMAIL",
                    "INVITE_TEAM",
                    "BOOK_CALL",
                    "COMPLETED",
                ],
            ),
            ("OpenRecordIn", &["SIDE_PANEL", "RECORD_PAGE"]),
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
            (
                "PageLayoutTabLayoutMode",
                &["GRID", "VERTICAL_LIST", "CANVAS"],
            ),
            (
                "PermissionFlagType",
                &[
                    "API_KEYS_AND_WEBHOOKS",
                    "WORKSPACE",
                    "WORKSPACE_MEMBERS",
                    "ROLES",
                    "DATA_MODEL",
                    "SECURITY",
                    "WORKFLOWS",
                    "IMPERSONATE",
                    "SSO_BYPASS",
                    "APPLICATIONS",
                    "MARKETPLACE_APPS",
                    "LAYOUTS",
                    "BILLING",
                    "AI_SETTINGS",
                    "AI",
                    "VIEWS",
                    "UPLOAD_FILE",
                    "DOWNLOAD_FILE",
                    "SEND_EMAIL_TOOL",
                    "CREATE_CALENDAR_EVENT_TOOL",
                    "HTTP_REQUEST_TOOL",
                    "CODE_INTERPRETER_TOOL",
                    "IMPORT_CSV",
                    "EXPORT_CSV",
                    "CONNECTED_ACCOUNTS",
                    "PROFILE_INFORMATION",
                    "READ_PRIVATE_CHANNELS",
                ],
            ),
            (
                "RecordShareAccessLevel",
                &["NONE", "READ", "READ_WRITE", "FULL"],
            ),
            (
                "RecordSharePrincipalType",
                &["EVERYONE", "WORKSPACE_MEMBER", "ROLE"],
            ),
            (
                "RecordShareRowCause",
                &["OWNER", "MANUAL", "RULE", "APPLICATION"],
            ),
            ("RelationType", &["ONE_TO_MANY", "MANY_TO_ONE"]),
            (
                "RowLevelPermissionPredicateOperand",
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
            ("RunAgentMessageRole", &["user", "assistant"]),
            (
                "SSOIdentityProviderStatus",
                &["Active", "Inactive", "Error"],
            ),
            ("SettingsMenuItemScope", &["WORKSPACE", "USER"]),
            ("SupportDriver", &["NONE", "FRONT"]),
            (
                "UnsubscribeHostnameStatus",
                &["PENDING", "ACTIVE", "FAILED"],
            ),
            ("UnsubscribeTopicVisibility", &["PUBLIC", "PRIVATE"]),
            (
                "UsageOperationType",
                &[
                    "ALL",
                    "AI_CHAT_TOKEN",
                    "AI_WORKFLOW_TOKEN",
                    "WORKFLOW_EXECUTION",
                    "CODE_EXECUTION",
                    "WEB_SEARCH",
                    "AI_WORKFLOW_WEB_SEARCH",
                    "CALL_RECORDING",
                    "EMAIL_SEND",
                    "MESSAGE_CAMPAIGN_SEND",
                    "APP_OPERATION",
                    "API_REQUEST",
                    "WEBHOOK_CALL",
                    "STORAGE_FILE",
                    "RECORD_WRITE",
                    "SUBSCRIPTION",
                ],
            ),
            (
                "UsageResourceType",
                &[
                    "ALL",
                    "AI",
                    "WORKFLOW",
                    "APP",
                    "STORAGE",
                    "API",
                    "LOGIC_FUNCTION",
                    "EMAIL",
                    "WEBHOOK",
                    "RECORD",
                ],
            ),
            (
                "UsageUnit",
                &[
                    "CREDIT",
                    "USER_CREDIT",
                    "TOKEN",
                    "INVOCATION",
                    "MINUTE",
                    "MILLISECOND",
                    "BYTE",
                    "FILE",
                    "REQUEST",
                    "SEAT",
                    "RECORD",
                    "COMPLEXITY",
                ],
            ),
            ("UserCreditsFallback", &["WORKSPACE_CREDITS", "STOP"]),
            ("ViewCalendarLayout", &["DAY", "WEEK", "MONTH"]),
            ("ViewFilterGroupLogicalOperator", &["AND", "OR", "NOT"]),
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
            ("ViewOpenRecordIn", &["SIDE_PANEL", "RECORD_PAGE"]),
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
                "WidgetConfigurationType",
                &[
                    "AGGREGATE_CHART",
                    "PIE_CHART",
                    "BAR_CHART",
                    "LINE_CHART",
                    "IFRAME",
                    "STANDALONE_RICH_TEXT",
                    "VIEW",
                    "FIELD",
                    "FIELDS",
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
            (
                "WorkflowActionType",
                &[
                    "CODE",
                    "LOGIC_FUNCTION",
                    "MCP_TOOL",
                    "SEND_EMAIL",
                    "SEND_CHAT_MESSAGE",
                    "DRAFT_EMAIL",
                    "CREATE_CALENDAR_EVENT",
                    "CREATE_RECORD",
                    "UPDATE_RECORD",
                    "DELETE_RECORD",
                    "UPSERT_RECORD",
                    "FIND_RECORDS",
                    "PICK_RECORD",
                    "FORM",
                    "FILTER",
                    "IF_ELSE",
                    "HTTP_REQUEST",
                    "AI_AGENT",
                    "CLASSIFY",
                    "ITERATOR",
                    "EMPTY",
                    "DELAY",
                    "WAIT_FOR_EVENT",
                ],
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
                "WorkspaceCompanyEnrichmentOutcome",
                &["matched", "unavailable", "transientError"],
            ),
            (
                "WorkspaceDiscoverability",
                &["PUBLIC", "MEMBERS_AND_INVITEES", "HIDDEN"],
            ),
            (
                "WorkspaceMemberDateFormatEnum",
                &["SYSTEM", "MONTH_FIRST", "DAY_FIRST", "YEAR_FIRST"],
            ),
            (
                "WorkspaceMemberNumberFormatEnum",
                &[
                    "SYSTEM",
                    "COMMAS_AND_DOT",
                    "SPACES_AND_COMMA",
                    "DOTS_AND_COMMA",
                    "APOSTROPHE_AND_DOT",
                ],
            ),
            (
                "WorkspaceMemberTimeFormatEnum",
                &["SYSTEM", "HOUR_12", "HOUR_24"],
            ),
            (
                "WorkspacePersonEnrichmentOutcome",
                &["matched", "unavailable", "transientError"],
            ),
            (
                "WorkspaceSetupChatOutcome",
                &["STARTED", "ALREADY_STARTED", "UNAVAILABLE"],
            ),
        ];

        for (enum_name, values) in expected {
            let (_, declared) = ENUM_VALUES
                .iter()
                .find(|(name, _)| name == enum_name)
                .unwrap_or_else(|| panic!("{enum_name} has no enum value registry"));
            assert_eq!(
                values.to_vec(),
                declared.to_vec(),
                "{enum_name} value order drifted"
            );
        }
    }

    #[test]
    fn the_enum_value_deprecation_registry_holds_only_the_reference_deprecated_value() {
        let reason = "Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior.";
        assert_eq!(
            ENUM_VALUE_DEPRECATIONS,
            &[("PageLayoutTabLayoutMode", "CANVAS", reason)]
        );
        assert_eq!(
            enum_value_deprecation("PageLayoutTabLayoutMode", "CANVAS"),
            Some(reason)
        );
    }

    #[test]
    fn enum_values_view_hides_the_deprecated_value_until_include_deprecated() {
        let reason = "Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior.";
        assert_eq!(
            enum_values_view("PageLayoutTabLayoutMode", false),
            vec!["GRID", "VERTICAL_LIST"]
        );
        assert_eq!(
            enum_values_view("PageLayoutTabLayoutMode", true),
            vec!["GRID", "VERTICAL_LIST", "CANVAS"]
        );
        assert_eq!(
            enum_value_projection("PageLayoutTabLayoutMode", false),
            vec![("GRID", false, None), ("VERTICAL_LIST", false, None)]
        );
        assert_eq!(
            enum_value_projection("PageLayoutTabLayoutMode", true),
            vec![
                ("GRID", false, None),
                ("VERTICAL_LIST", false, None),
                ("CANVAS", true, Some(reason)),
            ]
        );
    }

    #[test]
    fn no_other_registry_enum_declares_a_deprecated_value() {
        for (enum_name, values) in ENUM_VALUES {
            assert_eq!(
                enum_values_view(enum_name, true).as_slice(),
                *values,
                "{enum_name} include-deprecated view drifted from the registry"
            );
            if *enum_name == "PageLayoutTabLayoutMode" {
                continue;
            }
            assert_eq!(
                enum_values_view(enum_name, false).as_slice(),
                *values,
                "{enum_name} default view must equal the registry"
            );
            for value in *values {
                assert!(
                    enum_value_deprecation(enum_name, value).is_none(),
                    "{enum_name}.{value} unexpectedly deprecated"
                );
            }
        }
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
            vec![
                GRAPHQL_VALIDATION_FAILED,
                GRAPHQL_VALIDATION_FAILED,
                GRAPHQL_VALIDATION_FAILED
            ],
            "the two required arguments, and now the subfield the return type does not carry"
        );
        assert!(!coerce);
        assert_eq!(
            messages("mutation{ signIn{ accessToken } }", json!({})),
            vec![
                "Field \"signIn\" argument \"email\" of type \"String!\" is required, but it was not provided.",
                "Field \"signIn\" argument \"password\" of type \"String!\" is required, but it was not provided.",
                "Cannot query field \"accessToken\" on type \"AvailableWorkspacesAndAccessTokens\"."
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
            ("commandMenuItems", "[CommandMenuItem!]!", &[][..]),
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

    fn signed_type_answer(query: &str) -> Vec<String> {
        let (field, kind) = selected_operation(query);

        introspection_errors_signed(&field, kind)
            .iter()
            .map(|error| error.message.clone())
            .collect()
    }

    #[test]
    fn a_signed_type_root_validates_without_the_disabled_refusal() {
        assert_eq!(
            signed_type_answer(
                "query T { __type(name: \"WorkflowActionType\") { kind name enumValues { name } } }"
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            signed_type_answer("query T { __type(name: \"X\") { bogusZzz } }"),
            vec![msg("Cannot query field \"bogusZzz\" on type \"__Type\".")]
        );
        assert_eq!(
            signed_type_answer("query T { __type { name } }"),
            vec![msg(
                "Field \"__type\" argument \"name\" of type \"String!\" is required, but it was not provided."
            )]
        );
        assert_eq!(
            signed_type_answer("query T { __type }"),
            vec![
                msg(
                    "Field \"__type\" of type \"__Type\" must have a selection of subfields. Did you mean \"__type { ... }\"?"
                ),
                msg(
                    "Field \"__type\" argument \"name\" of type \"String!\" is required, but it was not provided."
                ),
            ]
        );
        assert_eq!(
            signed_type_answer("query T { __schema { queryType { name } } }"),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_signed_schema_answer_carries_the_reference_shape() {
        let (field, _) = selected_operation(
            "query T { __schema { queryType { name } types { name kind } directives { name } } }",
        );

        let answer = introspection_schema_answer(&field.selection);

        assert_eq!(answer["queryType"], json!({ "name": "Query" }));

        let types = answer["types"].as_array().expect("types is an array");
        assert!(types
            .iter()
            .any(|t| t["name"] == json!("Query") && t["kind"] == json!("OBJECT")));
        assert!(types
            .iter()
            .any(|t| t["name"] == json!("Mutation") && t["kind"] == json!("OBJECT")));
        assert!(types
            .iter()
            .any(|t| t["name"] == json!("String") && t["kind"] == json!("SCALAR")));

        let directives: Vec<&str> = answer["directives"]
            .as_array()
            .expect("directives is an array")
            .iter()
            .map(|d| d["name"].as_str().unwrap_or(""))
            .collect();
        assert_eq!(
            directives,
            vec!["include", "skip", "deprecated", "specifiedBy", "oneOf"]
        );
    }

    #[test]
    fn a_signed_type_answer_carries_the_reference_enum_shape() {
        let (field, _) = selected_operation(
            "query T { __type(name: \"WorkflowActionType\") { kind name enumValues { name } } }",
        );

        assert_eq!(
            introspection_type_answer(field.argument("name"), &field.selection),
            json!({
                "kind": "ENUM",
                "name": "WorkflowActionType",
                "enumValues": [
                    {"name": "CODE"},
                    {"name": "LOGIC_FUNCTION"},
                    {"name": "MCP_TOOL"},
                    {"name": "SEND_EMAIL"},
                    {"name": "SEND_CHAT_MESSAGE"},
                    {"name": "DRAFT_EMAIL"},
                    {"name": "CREATE_CALENDAR_EVENT"},
                    {"name": "CREATE_RECORD"},
                    {"name": "UPDATE_RECORD"},
                    {"name": "DELETE_RECORD"},
                    {"name": "UPSERT_RECORD"},
                    {"name": "FIND_RECORDS"},
                    {"name": "PICK_RECORD"},
                    {"name": "FORM"},
                    {"name": "FILTER"},
                    {"name": "IF_ELSE"},
                    {"name": "HTTP_REQUEST"},
                    {"name": "AI_AGENT"},
                    {"name": "CLASSIFY"},
                    {"name": "ITERATOR"},
                    {"name": "EMPTY"},
                    {"name": "DELAY"},
                    {"name": "WAIT_FOR_EVENT"},
                ]
            })
        );
    }

    #[test]
    fn the_metadata_plane_declares_mcp_server_tool_the_way_the_reference_does() {
        // rust/parity/meta-converge-2/mcp-type-gate/ref-mcpserver-tool-kind.json: OBJECT, no
        // interfaces, four fields. CC-2 measures the reference declaring them in the order
        // `name description inputSchema annotations`, and the registry now lists them in that
        // order, so the frame is compared as an ordered list rather than as a set.
        let (field, _) = selected_operation(
            "query T { __type(name: \"McpServerTool\") { kind name fields { name } } }",
        );

        assert_eq!(
            introspection_type_answer(field.argument("name"), &field.selection),
            json!({
                "kind": "OBJECT",
                "name": "McpServerTool",
                "fields": [
                    {"name": "name"},
                    {"name": "description"},
                    {"name": "inputSchema"},
                    {"name": "annotations"},
                ]
            }),
            "the census measured this type absent on the port: mcp-ai/McpServerTool.port.json"
        );

        // the only path that reaches the type is McpServer.tools, and the reference declares it
        // [McpServerTool!]! (ref-mcp-types.json), which is what a bare `tools` must name.
        let (_, children) = registry("McpServer").expect("McpServer is tabled");
        assert_eq!(child_type(children, "tools"), Some("McpServerTool"));
        assert_eq!(
            object_field_type("McpServer", "tools"),
            Some("[McpServerTool!]!")
        );
        for (field_name, type_text) in [
            ("name", "String!"),
            ("description", "String"),
            ("inputSchema", "JSON!"),
            ("annotations", "JSON"),
        ] {
            assert_eq!(
                scalar_field_type("McpServerTool", field_name),
                Some(type_text),
                "the reference's declared type text for McpServerTool.{field_name}"
            );
        }

        // the other direction: an undeclared name still answers null, so the answer above comes
        // from the registry rather than from a permissive fallback.
        let (absent, _) =
            selected_operation("query T { __type(name: \"McpServerToolX\") { name } }");
        assert_eq!(
            introspection_type_answer(absent.argument("name"), &absent.selection),
            Value::Null
        );
    }

    /// The field-order tier, in-tree. `ref-field-order.json` is the reference half of the same
    /// two-sided capture the ledger scores
    /// (rust/parity/coverage-census-2026-12-05/field-order/emit-field-order-rows.py), and the
    /// instrument reads a live server, so nothing but this pin keeps the authored lists in
    /// declaration order between measurements. Only name-set comparable lists are checked - a set
    /// divergence belongs to another row - and for `INPUT_TYPES` the comparable form is the
    /// non-deprecated projection, because the walk never asks for the omitted arguments. The three
    /// root types are compared too, against `operation_kind::ROOT_DECLARATION_ORDER` rather than the
    /// registry. The counters below are the coverage claim: they fail the leg if the captures stop
    /// deciding the tables, and `order_witnesses` is how many of the compared lists actually carry an
    /// order obligation rather than agreeing with the alphabetical default.
    #[test]
    fn the_metadata_registry_publishes_field_lists_in_the_reference_declaration_order() {
        let capture: Value = serde_json::from_str(include_str!(
            "../../../../../parity/coverage-census-2026-12-05/field-order/ref-field-order.json"
        ))
        .expect("the reference field-order capture parses");
        let types = capture["types"]
            .as_object()
            .expect("capture has a types map");
        // The halves carry the 480 names shared at capture time. The shape capture adds the types the
        // port registered after that window (Webhook, PermissionFlag, EnqueuedJob and the rest of
        // the CC-19..CC-22 family), so their lists are under the same obligation.
        let shapes: Value = serde_json::from_str(include_str!(
            "../../../../../parity/metadata-missing-types/ref-type-shapes.json"
        ))
        .expect("the reference type-shape capture parses");
        let shapes = shapes["types"]
            .as_object()
            .expect("type-shape capture has a types map");
        let mut universe: std::collections::HashMap<&str, &Value> = types
            .iter()
            .map(|(name, entry)| (name.as_str(), entry))
            .collect();
        for (name, entry) in shapes {
            universe.entry(name.as_str()).or_insert(entry);
        }

        fn member_names<'a>(entry: &'a Value, key: &str) -> Vec<&'a str> {
            entry[key].as_array().map_or_else(Vec::new, |rows| {
                rows.iter()
                    .filter_map(|row| {
                        row.as_str()
                            .or_else(|| row.get("name").and_then(Value::as_str))
                    })
                    .collect()
            })
        }

        let same_set = |a: &[&str], b: &[&str]| {
            let mut x = a.to_vec();
            let mut y = b.to_vec();
            x.sort_unstable();
            y.sort_unstable();
            x == y
        };

        let mut object_comparable = 0usize;
        let mut input_comparable = 0usize;
        let mut order_witnesses = 0usize;
        for (name, fields, _) in TYPE_REGISTRY {
            let Some(entry) = universe.get(*name) else {
                continue;
            };
            let wanted = member_names(entry, "fields");
            let mut sorted_wanted = wanted.clone();
            sorted_wanted.sort_unstable();
            let mut sorted_served = fields.to_vec();
            sorted_served.sort_unstable();
            if wanted.is_empty() || sorted_wanted != sorted_served {
                continue;
            }
            object_comparable += 1;
            let served = *fields;
            assert_eq!(
                served,
                wanted.as_slice(),
                "{name}.fields must publish the reference's declaration order"
            );
            let mut alphabetical = served.to_vec();
            alphabetical.sort_unstable();
            if served != alphabetical.as_slice() {
                order_witnesses += 1;
            }
        }
        for (name, specs) in INPUT_TYPES {
            let Some(entry) = universe.get(*name) else {
                continue;
            };
            let wanted = member_names(entry, "inputFields");
            let full: Vec<&str> = specs.iter().map(|(field, _, _, _)| *field).collect();
            // The tracked walk asks `inputFields { name }`, which omits deprecated arguments, while the
            // authored array keeps them so the plane can still serve them on request. An input type with
            // a deprecated argument is therefore never set-equal with its own capture, and a raw compare
            // skips it - six were skipped that way and stayed alphabetical. Compare the projection the
            // capture actually measured whenever only that matches.
            let served = if same_set(&full, &wanted) {
                full.clone()
            } else {
                full.iter()
                    .copied()
                    .filter(|field| input_field_deprecation(name, field).is_none())
                    .collect()
            };
            if wanted.is_empty() || !same_set(&served, &wanted) {
                continue;
            }
            input_comparable += 1;
            assert_eq!(
                served, wanted,
                "{name}.inputFields must publish the reference's declaration order"
            );
            let mut alphabetical = served.clone();
            alphabetical.sort_unstable();
            if served != alphabetical {
                order_witnesses += 1;
            }
        }

        // McpServerTool is in neither capture: the reference half was walked over the 480 names
        // shared before the port registered the type, and the shape capture lists the eleven CC-19..
        // CC-22 types without it. CC-2 measured its declaration order live off the reference's
        // /metadata, and `the_metadata_plane_declares_mcp_server_tool_the_way_the_reference_does`
        // pins the served frame, so the authored list is pinned here as well.
        const SUPPLEMENTAL_ORDER: &[(&str, &[&str])] = &[(
            "McpServerTool",
            &["name", "description", "inputSchema", "annotations"],
        )];
        for (name, order) in SUPPLEMENTAL_ORDER {
            let (fields, _) = registry(name).expect("type is tabled");
            assert_eq!(
                fields, *order,
                "{name}.fields must publish the order CC-2 measured on the reference"
            );
            let mut alphabetical = fields.to_vec();
            alphabetical.sort_unstable();
            assert_ne!(
                fields,
                alphabetical.as_slice(),
                "{name}.fields must not be the alphabetical default"
            );
        }

        // The projection compare above cannot decide where a DEPRECATED argument sits, so the six types it
        // exists for are also checked against the reference's full declaration order - captured live with
        // `inputFields(includeDeprecated: true)`, which is the shape the FO walk never asks for.
        let input_capture: Value = serde_json::from_str(include_str!(
            "../../../../../parity/meta-converge-2/field-order-2026-12-06/ref-input-full.json"
        ))
        .expect("the reference deprecated-inclusive input capture parses");
        let input_types = input_capture["types"]
            .as_object()
            .expect("capture has a types map");
        let mut full_input_compared = 0usize;
        for (name, entry) in input_types {
            let wanted = member_names(entry, "order");
            let (_, specs) = INPUT_TYPES
                .iter()
                .find(|(tabled, _)| *tabled == name.as_str())
                .unwrap_or_else(|| panic!("{name} is tabled in INPUT_TYPES"));
            let full: Vec<&str> = specs.iter().map(|(field, _, _, _)| *field).collect();
            assert!(
                !wanted.is_empty() && same_set(&full, &wanted),
                "{name}: the capture must decide this array, got authored={full:?} reference={wanted:?}"
            );
            assert_eq!(
                full, wanted,
                "{name} must publish the reference's full argument order, deprecated included"
            );
            full_input_compared += 1;
        }
        assert_eq!(
            full_input_compared, 6,
            "the six deprecated-carrying inputs must all be compared"
        );

        // The three root types are not in `TYPE_REGISTRY` at all: `type_fields_answer` routes their names to
        // `operation_kind::roots_of_kind`, which until this leg existed ended in a `sort_unstable`. Their
        // order is authored in `ROOT_DECLARATION_ORDER` now, so the same reference capture decides them, and
        // the alphabetical guard below is what stops the sort coming back.
        let mut roots_compared = 0usize;
        for root in ["Query", "Mutation", "Subscription"] {
            let wanted = member_names(universe[root], "fields");
            let served = crate::metadata::api::operation_kind::roots_of_type_name(root)
                .unwrap_or_else(|| panic!("{root} must answer as a root type name"));
            assert!(
                !wanted.is_empty() && same_set(&served, &wanted),
                "{root}: the capture must decide the root order, got served={} wanted={}",
                served.len(),
                wanted.len()
            );
            assert_eq!(
                served, wanted,
                "{root}.fields must publish the reference's root declaration order"
            );
            let mut alphabetical = served.clone();
            alphabetical.sort_unstable();
            assert_ne!(
                alphabetical, served,
                "{root}.fields must not fall back to a runtime sort"
            );
            roots_compared += 1;
        }
        assert_eq!(
            roots_compared, 3,
            "all three root lists must be compared against the capture"
        );

        // Floors sit below the current reading (objects=257 inputs=223 witnesses=335) by enough slack that a
        // wider capture set cannot trip them, but high enough that a leg which silently stops comparing —
        // a universe that stops resolving, a filter that skips every entry — goes red instead of green.
        assert!(
            object_comparable >= 245 && input_comparable >= 210,
            "the leg must actually compare the tables: got objects={object_comparable} inputs={input_comparable}"
        );
        assert!(
            order_witnesses >= 320,
            "the compared lists must carry a real order obligation: got {order_witnesses} non-alphabetical lists"
        );
    }

    // One __type frame per type, captured read-only from the reference's /metadata by
    // rust/tools/capture-missing-type-shapes.py into
    // rust/parity/metadata-missing-types/ref-type-shapes.json. These lists are held in the
    // reference's declaration order so the registry's emission order is checked, not just the set.
    const REF_ABSENT_TYPES: &[(&str, &[&str])] = &[
        ("EnqueuedJob", &["jobId", "sizeBytes"]),
        ("EventLogPageInfo", &["endCursor", "hasNextPage"]),
        (
            "MarketplaceAppRoleFieldPermission",
            &[
                "universalIdentifier",
                "objectUniversalIdentifier",
                "fieldUniversalIdentifier",
                "canReadFieldValue",
                "canUpdateFieldValue",
            ],
        ),
        (
            "MarketplaceAppRoleObjectPermission",
            &[
                "universalIdentifier",
                "objectUniversalIdentifier",
                "canReadObjectRecords",
                "canUpdateObjectRecords",
                "canSoftDeleteObjectRecords",
                "canDestroyObjectRecords",
            ],
        ),
        (
            "MetadataEvent",
            &[
                "type",
                "metadataName",
                "recordId",
                "properties",
                "updatedCollectionHash",
            ],
        ),
        (
            "ObjectRecordEvent",
            &[
                "action",
                "objectNameSingular",
                "recordId",
                "userId",
                "workspaceMemberId",
                "properties",
            ],
        ),
        (
            "ObjectRecordEventProperties",
            &["updatedFields", "before", "after", "diff"],
        ),
        (
            "ObjectRecordEventWithQueryIds",
            &["queryIds", "objectRecordEvent"],
        ),
        (
            "PermissionFlag",
            &[
                "id",
                "universalIdentifier",
                "key",
                "label",
                "description",
                "icon",
                "permissionType",
                "applicationId",
                "createdAt",
                "updatedAt",
            ],
        ),
        (
            "UpsertRowLevelPermissionRulesResult",
            &["rules", "predicates", "predicateGroups"],
        ),
        (
            "Webhook",
            &[
                "id",
                "targetUrl",
                "operations",
                "description",
                "secret",
                "applicationId",
                "createdAt",
                "updatedAt",
                "deletedAt",
                "role",
            ],
        ),
    ];

    const REF_ABSENT_TYPE_SHAPES: &[(&str, &str, &str)] = &[
        ("EnqueuedJob", "jobId", "NON_NULL/SCALAR:String"),
        ("EnqueuedJob", "sizeBytes", "NON_NULL/SCALAR:Int"),
        ("EventLogPageInfo", "endCursor", "SCALAR:String"),
        ("EventLogPageInfo", "hasNextPage", "NON_NULL/SCALAR:Boolean"),
        (
            "MarketplaceAppRoleFieldPermission",
            "universalIdentifier",
            "NON_NULL/SCALAR:String",
        ),
        (
            "MarketplaceAppRoleFieldPermission",
            "objectUniversalIdentifier",
            "NON_NULL/SCALAR:String",
        ),
        (
            "MarketplaceAppRoleFieldPermission",
            "fieldUniversalIdentifier",
            "NON_NULL/SCALAR:String",
        ),
        (
            "MarketplaceAppRoleFieldPermission",
            "canReadFieldValue",
            "SCALAR:Boolean",
        ),
        (
            "MarketplaceAppRoleFieldPermission",
            "canUpdateFieldValue",
            "SCALAR:Boolean",
        ),
        (
            "MarketplaceAppRoleObjectPermission",
            "universalIdentifier",
            "NON_NULL/SCALAR:String",
        ),
        (
            "MarketplaceAppRoleObjectPermission",
            "objectUniversalIdentifier",
            "NON_NULL/SCALAR:String",
        ),
        (
            "MarketplaceAppRoleObjectPermission",
            "canReadObjectRecords",
            "SCALAR:Boolean",
        ),
        (
            "MarketplaceAppRoleObjectPermission",
            "canUpdateObjectRecords",
            "SCALAR:Boolean",
        ),
        (
            "MarketplaceAppRoleObjectPermission",
            "canSoftDeleteObjectRecords",
            "SCALAR:Boolean",
        ),
        (
            "MarketplaceAppRoleObjectPermission",
            "canDestroyObjectRecords",
            "SCALAR:Boolean",
        ),
        ("MetadataEvent", "type", "NON_NULL/ENUM:MetadataEventAction"),
        ("MetadataEvent", "metadataName", "NON_NULL/SCALAR:String"),
        ("MetadataEvent", "recordId", "NON_NULL/SCALAR:String"),
        (
            "MetadataEvent",
            "properties",
            "NON_NULL/OBJECT:ObjectRecordEventProperties",
        ),
        ("MetadataEvent", "updatedCollectionHash", "SCALAR:String"),
        (
            "ObjectRecordEvent",
            "action",
            "NON_NULL/ENUM:DatabaseEventAction",
        ),
        (
            "ObjectRecordEvent",
            "objectNameSingular",
            "NON_NULL/SCALAR:String",
        ),
        ("ObjectRecordEvent", "recordId", "NON_NULL/SCALAR:String"),
        ("ObjectRecordEvent", "userId", "SCALAR:String"),
        ("ObjectRecordEvent", "workspaceMemberId", "SCALAR:String"),
        (
            "ObjectRecordEvent",
            "properties",
            "NON_NULL/OBJECT:ObjectRecordEventProperties",
        ),
        (
            "ObjectRecordEventProperties",
            "updatedFields",
            "LIST/NON_NULL/SCALAR:String",
        ),
        ("ObjectRecordEventProperties", "before", "SCALAR:JSON"),
        ("ObjectRecordEventProperties", "after", "SCALAR:JSON"),
        ("ObjectRecordEventProperties", "diff", "SCALAR:JSON"),
        (
            "ObjectRecordEventWithQueryIds",
            "queryIds",
            "NON_NULL/LIST/NON_NULL/SCALAR:String",
        ),
        (
            "ObjectRecordEventWithQueryIds",
            "objectRecordEvent",
            "NON_NULL/OBJECT:ObjectRecordEvent",
        ),
        ("PermissionFlag", "id", "NON_NULL/SCALAR:UUID"),
        (
            "PermissionFlag",
            "universalIdentifier",
            "NON_NULL/SCALAR:UUID",
        ),
        ("PermissionFlag", "key", "NON_NULL/SCALAR:String"),
        ("PermissionFlag", "label", "NON_NULL/SCALAR:String"),
        ("PermissionFlag", "description", "SCALAR:String"),
        ("PermissionFlag", "icon", "SCALAR:String"),
        ("PermissionFlag", "permissionType", "NON_NULL/SCALAR:String"),
        ("PermissionFlag", "applicationId", "NON_NULL/SCALAR:UUID"),
        ("PermissionFlag", "createdAt", "NON_NULL/SCALAR:DateTime"),
        ("PermissionFlag", "updatedAt", "NON_NULL/SCALAR:DateTime"),
        (
            "UpsertRowLevelPermissionRulesResult",
            "rules",
            "NON_NULL/LIST/NON_NULL/OBJECT:RowLevelPermissionRule",
        ),
        (
            "UpsertRowLevelPermissionRulesResult",
            "predicates",
            "NON_NULL/LIST/NON_NULL/OBJECT:RowLevelPermissionPredicate",
        ),
        (
            "UpsertRowLevelPermissionRulesResult",
            "predicateGroups",
            "NON_NULL/LIST/NON_NULL/OBJECT:RowLevelPermissionPredicateGroup",
        ),
        ("Webhook", "id", "NON_NULL/SCALAR:UUID"),
        ("Webhook", "targetUrl", "NON_NULL/SCALAR:String"),
        (
            "Webhook",
            "operations",
            "NON_NULL/LIST/NON_NULL/SCALAR:String",
        ),
        ("Webhook", "description", "SCALAR:String"),
        ("Webhook", "secret", "NON_NULL/SCALAR:String"),
        ("Webhook", "applicationId", "NON_NULL/SCALAR:UUID"),
        ("Webhook", "createdAt", "NON_NULL/SCALAR:DateTime"),
        ("Webhook", "updatedAt", "NON_NULL/SCALAR:DateTime"),
        ("Webhook", "deletedAt", "SCALAR:DateTime"),
        ("Webhook", "role", "OBJECT:Role"),
    ];

    fn answered_field_chains(type_name: &str) -> Vec<(String, String)> {
        let query = format!(
            "query T {{ __type(name: \"{type_name}\") {{ kind fields {{ name type {{ kind name \
             ofType {{ kind name ofType {{ kind name ofType {{ kind name }} }} }} }} }} }} }}"
        );
        let (field, _) = selected_operation(&query);
        let answer = introspection_type_answer(field.argument("name"), &field.selection);
        let Some(fields) = answer.get("fields").and_then(Value::as_array) else {
            return Vec::new();
        };
        fields
            .iter()
            .map(|entry| {
                (
                    entry["name"].as_str().unwrap_or_default().to_string(),
                    type_ref_chain(&entry["type"]),
                )
            })
            .collect()
    }

    fn type_ref_chain(mut node: &Value) -> String {
        let mut parts: Vec<String> = Vec::new();
        loop {
            let Some(kind) = node.get("kind").and_then(Value::as_str) else {
                parts.push("MISSING".to_string());
                break;
            };
            if kind == "NON_NULL" || kind == "LIST" {
                parts.push(kind.to_string());
            } else {
                let name = node.get("name").and_then(Value::as_str).unwrap_or("?");
                parts.push(format!("{kind}:{name}"));
                break;
            }
            match node.get("ofType") {
                Some(child) if !child.is_null() => node = child,
                _ => break,
            }
        }
        parts.join("/")
    }

    #[test]
    fn the_metadata_plane_declares_the_eleven_object_types_the_census_found_absent() {
        for (type_name, expected) in REF_ABSENT_TYPES {
            let (field, _) = selected_operation(&format!(
                "query T {{ __type(name: \"{type_name}\") {{ kind name fields {{ name }} }} }}"
            ));
            let answer = introspection_type_answer(field.argument("name"), &field.selection);
            assert_eq!(
                answer.get("kind"),
                Some(&json!("OBJECT")),
                "{type_name} must resolve as an OBJECT the way ref-type-shapes.json says"
            );
            let answered: Vec<&str> = answer
                .get("fields")
                .and_then(Value::as_array)
                .expect("an answered fields list")
                .iter()
                .map(|entry| entry["name"].as_str().unwrap_or_default())
                .collect();
            assert_eq!(
                answered,
                expected.to_vec(),
                "{type_name} must answer exactly the reference field set, so a dropped \
                 declaration turns this RED"
            );
        }
    }

    #[test]
    fn the_declared_object_types_answer_the_reference_wrapper_chain_per_field() {
        for type_name in REF_ABSENT_TYPES {
            let answered = answered_field_chains(type_name.0);
            for (parent, field_name, expected) in REF_ABSENT_TYPE_SHAPES {
                if *parent != type_name.0 {
                    continue;
                }
                let actual = answered
                    .iter()
                    .find(|(name, _)| name == field_name)
                    .map(|(_, chain)| chain.as_str());
                assert_eq!(
                    actual,
                    Some(*expected),
                    "{parent}.{field_name} must resolve the reference's nullability, list and \
                     leaf-type chain"
                );
            }
        }
    }

    #[test]
    fn the_new_object_types_reach_the_registry_through_their_carrier_fields() {
        for (parent, child, base, text) in [
            (
                "MetadataEvent",
                "properties",
                "ObjectRecordEventProperties",
                "ObjectRecordEventProperties!",
            ),
            (
                "ObjectRecordEvent",
                "properties",
                "ObjectRecordEventProperties",
                "ObjectRecordEventProperties!",
            ),
            (
                "ObjectRecordEventWithQueryIds",
                "objectRecordEvent",
                "ObjectRecordEvent",
                "ObjectRecordEvent!",
            ),
            (
                "UpsertRowLevelPermissionRulesResult",
                "rules",
                "RowLevelPermissionRule",
                "[RowLevelPermissionRule!]!",
            ),
            (
                "UpsertRowLevelPermissionRulesResult",
                "predicates",
                "RowLevelPermissionPredicate",
                "[RowLevelPermissionPredicate!]!",
            ),
            (
                "UpsertRowLevelPermissionRulesResult",
                "predicateGroups",
                "RowLevelPermissionPredicateGroup",
                "[RowLevelPermissionPredicateGroup!]!",
            ),
            ("Webhook", "role", "Role", "Role"),
        ] {
            assert_eq!(
                object_field_type(parent, child),
                Some(text),
                "the reference declares {parent}.{child} as \"{text}\""
            );
            let (fields, children) = registry(parent).expect("the carrier type is tabled");
            assert!(
                fields.contains(&child),
                "validate_selection gates on the field list, so {parent} must name {child} there \
                 too"
            );
            assert_eq!(child_type(children, child), Some(base));
        }
    }

    fn introspected_type_text(typed: &Value) -> String {
        match typed["kind"].as_str() {
            Some("NON_NULL") => introspected_type_text(&typed["ofType"]) + "!",
            Some("LIST") => format!("[{}]", introspected_type_text(&typed["ofType"])),
            _ => typed["name"].as_str().unwrap_or("<none>").to_string(),
        }
    }

    #[test]
    fn the_paths_the_reference_walks_to_the_new_types_answer_the_reference_chain_when_introspected()
    {
        const TYPE_SEL: &str = "kind name ofType { kind name ofType { kind name ofType \
             { kind name ofType { kind name } } } }";
        for (owner, field, text) in [
            ("EnqueueJobsResult", "jobs", "[EnqueuedJob!]!"),
            ("EventLogQueryResult", "pageInfo", "EventLogPageInfo!"),
            ("EventSubscription", "metadataEvents", "[MetadataEvent!]!"),
            (
                "EventSubscription",
                "objectRecordEventsWithQueryIds",
                "[ObjectRecordEventWithQueryIds!]!",
            ),
            ("Query", "webhooks", "[Webhook!]!"),
            ("Query", "getPermissionFlags", "[PermissionFlag!]!"),
            (
                "Mutation",
                "upsertRowLevelPermissionRules",
                "UpsertRowLevelPermissionRulesResult!",
            ),
        ] {
            let query = format!(
                "query T {{ __type(name: \"{owner}\") {{ fields {{ name type {{ {TYPE_SEL} }} \
                 }} }} }}"
            );
            let (typed, _) = selected_operation(&query);
            let answer = introspection_type_answer(typed.argument("name"), &typed.selection);
            let entry = member_entry(&answer, "fields", field);
            assert_ne!(
                entry,
                Value::Null,
                "{owner} must name {field} in its introspected field list, otherwise the type it \
                 returns is unreachable from the served schema"
            );
            assert_eq!(
                introspected_type_text(&entry["type"]),
                text,
                "the reference introspects {owner}.{field} as \"{text}\" and the plane renders the \
                 same wrapper chain"
            );
        }
    }

    #[test]
    fn the_event_action_enums_answer_the_reference_labels_in_the_reference_order() {
        for (type_name, expected) in [
            (
                "DatabaseEventAction",
                &[
                    "CREATED",
                    "UPDATED",
                    "DELETED",
                    "DESTROYED",
                    "RESTORED",
                    "UPSERTED",
                ][..],
            ),
            (
                "MetadataEventAction",
                &["CREATED", "UPDATED", "DELETED"][..],
            ),
        ] {
            let (field, _) = selected_operation(&format!(
                "query T {{ __type(name: \"{type_name}\") {{ kind enumValues {{ name }} }} }}"
            ));
            let answer = introspection_type_answer(field.argument("name"), &field.selection);
            assert_eq!(answer.get("kind"), Some(&json!("ENUM")));
            let values: Vec<&str> = answer
                .get("enumValues")
                .and_then(Value::as_array)
                .expect("an answered enum")
                .iter()
                .map(|entry| entry["name"].as_str().unwrap_or_default())
                .collect();
            assert_eq!(
                values,
                expected.to_vec(),
                "enumscan.ref.metadata.json lists {type_name} with these labels in this order"
            );
        }
    }

    #[test]
    fn a_root_missing_from_the_validation_table_escapes_the_selection_gate() {
        for name in ["WebhookX", "ObjectRecordEventX", "EnqueuedJobX"] {
            let (field, _) = selected_operation(&format!(
                "query T {{ __type(name: \"{name}\") {{ kind name fields {{ name }} }} }}"
            ));
            assert_eq!(
                introspection_type_answer(field.argument("name"), &field.selection),
                Value::Null,
                "an undeclared name has no answer, so the eleven above come from the registry"
            );
        }

        assert!(
            ROOT_FIELDS
                .iter()
                .all(|(_, text)| !text.contains('!') && !text.contains('[')),
            "every validated root tables a bare type name, so the gap below is table membership \
             rather than a wrapper the validator fails to strip"
        );
        assert_eq!(root_return_text("deleteWebhook"), None);
        assert_eq!(root_return_text("createWebhook"), None);
        let outside = "mutation { deleteWebhook(id: \"00000000-0000-0000-0000-000000000000\") \
             { zzzq } }";
        assert_eq!(
            messages(outside, json!({})),
            vec!["Cannot query field \"zzzq\" on type \"Webhook\"."],
            "a root carried only by ROOT_TYPE_TEXTS reaches the same subfield gate the reference \
             applies, so the Webhook declaration alone no longer leaves the invented field accepted"
        );

        assert_eq!(root_return_text("mcpServers"), Some("McpServer"));
        assert_eq!(
            messages("query { mcpServers { tools { id } } }", json!({})),
            vec![msg("Cannot query field \"id\" on type \"McpServerTool\".")],
            "the same validator does gate a subtree reached through a tabled root"
        );
    }

    fn root_return_text(root: &str) -> Option<&'static str> {
        ROOT_FIELDS
            .iter()
            .find(|(name, _)| *name == root)
            .map(|(_, text)| *text)
    }

    #[test]
    fn the_mcp_tool_selection_errors_match_the_measured_reference_frames() {
        // every expectation is the reference's own message from
        // rust/parity/meta-converge-2/mcp-type-gate/ref-mcp-validation-frames.json. The flag is
        // off on the reference, so these prove validation runs before the feature guard there and
        // must on this plane too.
        for (query, expected) in [
            (
                "query { mcpServers { tools { id } } }",
                vec![msg("Cannot query field \"id\" on type \"McpServerTool\".")],
            ),
            (
                "query { mcpServers { tools { nam } } }",
                vec![msg(
                    "Cannot query field \"nam\" on type \"McpServerTool\". Did you mean \"name\"?",
                )],
            ),
            (
                "query { mcpServers { tools { zzzq } } }",
                vec![msg("Cannot query field \"zzzq\" on type \"McpServerTool\".")],
            ),
            (
                "query { mcpServers { tools } }",
                vec![msg(
                    "Field \"tools\" of type \"[McpServerTool!]!\" must have a selection of \
                     subfields. Did you mean \"tools { ... }\"?",
                )],
            ),
            (
                "query { mcpServers { tools { name { x } } } }",
                vec![msg(
                    "Field \"name\" must not have a selection since type \"String!\" has no subfields.",
                )],
            ),
            (
                "query { mcpServers { tools { inputSchema { x } } } }",
                vec![msg(
                    "Field \"inputSchema\" must not have a selection since type \"JSON!\" has no subfields.",
                )],
            ),
            (
                "query { mcpServers { labl } }",
                vec![msg(
                    "Cannot query field \"labl\" on type \"McpServer\". Did you mean \"label\"?",
                )],
            ),
        ] {
            assert_eq!(
                messages(query, json!({})),
                expected,
                "the reference answers this document with exactly one frame"
            );
        }
    }

    #[test]
    fn the_mcp_roots_declare_the_probed_reference_argument_shapes() {
        // rust/parity/meta-converge-2/mcp-type-gate/ref-mcp-arg-shapes.json: the two Query roots
        // differ (mcpServers is argumentless, mcpServer takes a required UUID), and the Mutation
        // side splits the same way between the id-only sync/delete pair and the input-object pair.
        let expected: &[(&str, &[(&str, &str)])] = &[
            ("mcpServers", &[]),
            ("mcpServer", &[("id", "UUID!")]),
            ("deleteMcpServer", &[("id", "UUID!")]),
            ("syncMcpServerTools", &[("id", "UUID!")]),
            ("createMcpServer", &[("input", "CreateMcpServerInput!")]),
            ("updateMcpServer", &[("input", "UpdateMcpServerInput!")]),
        ];

        for (root, args) in expected {
            let (_, specs) = ARG_SPECS
                .iter()
                .find(|(name, _)| name == root)
                .unwrap_or_else(|| panic!("{root} has no argument specs"));
            let declared: Vec<(&str, &str)> =
                specs.iter().map(|(name, ty, ..)| (*name, *ty)).collect();

            assert_eq!(
                declared,
                args.to_vec(),
                "{root} drifted from the argument list the reference introspects for it"
            );
        }
    }

    #[test]
    fn a_signed_type_answer_filters_deprecated_enum_values_until_asked() {
        let (plain, _) = selected_operation(
            "query T { __type(name: \"PageLayoutTabLayoutMode\") { kind name enumValues { name isDeprecated deprecationReason } } }",
        );
        let (asked, _) = selected_operation(
            "query T { __type(name: \"PageLayoutTabLayoutMode\") { enumValues(includeDeprecated: true) { name isDeprecated deprecationReason } } }",
        );

        assert_eq!(
            introspection_type_answer(plain.argument("name"), &plain.selection),
            json!({
                "kind": "ENUM",
                "name": "PageLayoutTabLayoutMode",
                "enumValues": [
                    {"name": "GRID", "isDeprecated": false, "deprecationReason": null},
                    {"name": "VERTICAL_LIST", "isDeprecated": false, "deprecationReason": null},
                ]
            })
        );
        assert_eq!(
            introspection_type_answer(asked.argument("name"), &asked.selection),
            json!({
                "enumValues": [
                    {"name": "GRID", "isDeprecated": false, "deprecationReason": null},
                    {"name": "VERTICAL_LIST", "isDeprecated": false, "deprecationReason": null},
                    {"name": "CANVAS", "isDeprecated": true, "deprecationReason": "Use VERTICAL_LIST with TAB_VIEWPORT widget height behavior."},
                ]
            })
        );
    }

    fn deprecated_members(answer: &Value, list: &str) -> Vec<String> {
        answer[list]
            .as_array()
            .unwrap_or(&Vec::new())
            .iter()
            .filter(|entry| entry["isDeprecated"] == json!(true))
            .map(|entry| {
                format!(
                    "{}={}",
                    entry["name"].as_str().unwrap_or_default(),
                    entry["deprecationReason"].as_str().unwrap_or_default()
                )
            })
            .collect()
    }

    fn member_entry(answer: &Value, list: &str, name: &str) -> Value {
        answer[list]
            .as_array()
            .expect("the introspected list must be an array")
            .iter()
            .find(|entry| entry["name"] == json!(name))
            .cloned()
            .unwrap_or(Value::Null)
    }

    #[test]
    fn a_signed_type_answer_publishes_object_field_deprecation_on_the_wire() {
        let (plain, _) = selected_operation(
            "query T { __type(name: \"View\") { kind name fields { name isDeprecated deprecationReason } } }",
        );
        let (asked, _) = selected_operation(
            "query T { __type(name: \"View\") { fields(includeDeprecated: true) { name isDeprecated deprecationReason } } }",
        );
        assert!(signed_type_answer(
            "query T { __type(name: \"View\") { fields(includeDeprecated: true) { name isDeprecated deprecationReason } } }"
        )
        .is_empty());

        let plain_answer = introspection_type_answer(plain.argument("name"), &plain.selection);
        assert_eq!(plain_answer["kind"], json!("OBJECT"));
        assert_eq!(
            member_entry(&plain_answer, "fields", "isCustom"),
            Value::Null,
            "a deprecated field must stay out of the default field list"
        );
        assert_eq!(
            member_entry(&plain_answer, "fields", "key"),
            json!({"name": "key", "isDeprecated": false, "deprecationReason": null})
        );

        let asked_answer = introspection_type_answer(asked.argument("name"), &asked.selection);
        assert_eq!(
            member_entry(&asked_answer, "fields", "isCustom"),
            json!({
                "name": "isCustom",
                "isDeprecated": true,
                "deprecationReason": "Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead."
            })
        );
        // Emission follows the registry, so the pair order is the reference's
        // declaration order: View lists openRecordIn before isCustom.
        assert_eq!(
            deprecated_members(&asked_answer, "fields"),
            vec![
                format!(
                    "openRecordIn={}",
                    field_deprecation("View", "openRecordIn").unwrap_or_default()
                ),
                format!(
                    "isCustom={}",
                    field_deprecation("View", "isCustom").unwrap_or_default()
                ),
            ]
        );
        let plain_count = plain_answer["fields"].as_array().map_or(0, Vec::len);
        let asked_count = asked_answer["fields"].as_array().map_or(0, Vec::len);
        assert_eq!(
            asked_count - plain_count,
            FIELD_DEPRECATIONS
                .iter()
                .filter(|(name, _, _)| *name == "View")
                .count()
        );
        assert!(
            deprecated_members(&plain_answer, "fields").is_empty(),
            "the default list must not carry a deprecation pair"
        );
    }

    #[test]
    fn a_signed_type_answer_publishes_root_field_and_argument_deprecation() {
        let (asked, _) = selected_operation(
            "query T { __type(name: \"Mutation\") { kind name fields(includeDeprecated: true) { name isDeprecated deprecationReason args(includeDeprecated: true) { name isDeprecated deprecationReason } } } }",
        );
        assert!(signed_type_answer(
            "query T { __type(name: \"Mutation\") { fields(includeDeprecated: true) { name args(includeDeprecated: true) { name isDeprecated deprecationReason } } } }"
        )
        .is_empty());

        let answer = introspection_type_answer(asked.argument("name"), &asked.selection);
        assert_eq!(answer["kind"], json!("OBJECT"));
        let upload = member_entry(&answer, "fields", "uploadAppTarball");
        assert_eq!(upload["isDeprecated"], json!(true));
        assert_eq!(
            upload["deprecationReason"],
            json!(root_field_deprecation("Mutation", "uploadAppTarball").unwrap_or_default())
        );
        assert_eq!(
            deprecated_members(&upload, "args"),
            vec![format!(
                "universalIdentifier={}",
                argument_deprecation("Mutation", "uploadAppTarball", "universalIdentifier")
                    .unwrap_or_default()
            )]
        );
        assert_eq!(
            member_entry(&answer, "fields", "createOneObject")["isDeprecated"],
            json!(false)
        );
        let (plain, _) =
            selected_operation("query T { __type(name: \"Mutation\") { fields { name } } }");
        let plain_answer = introspection_type_answer(plain.argument("name"), &plain.selection);
        assert_eq!(
            member_entry(&plain_answer, "fields", "uploadAppTarball"),
            Value::Null,
            "a deprecated root must stay out of the default root list"
        );
        let plain_len = plain_answer["fields"].as_array().map_or(0, Vec::len);
        let asked_len = answer["fields"].as_array().map_or(0, Vec::len);
        let flagged = answer["fields"].as_array().map_or(0, |entries| {
            entries
                .iter()
                .filter(|entry| entry["isDeprecated"] == json!(true))
                .count()
        });
        assert_eq!(plain_len + flagged, asked_len);
        assert_eq!(
            flagged,
            ROOT_FIELD_DEPRECATIONS
                .iter()
                .filter(|(name, _, _)| *name == "Mutation")
                .count()
        );
        assert_eq!(
            crate::metadata::api::operation_kind::roots_of_type_name("Mutation")
                .map_or(0, |r| r.len()),
            asked_len
        );
    }

    #[test]
    fn a_signed_type_answer_publishes_input_field_deprecation() {
        let (plain, _) = selected_operation(
            "query T { __type(name: \"RunAgentInput\") { kind name inputFields { name isDeprecated deprecationReason } } }",
        );
        let (asked, _) = selected_operation(
            "query T { __type(name: \"RunAgentInput\") { inputFields(includeDeprecated: true) { name isDeprecated deprecationReason } } }",
        );
        assert_eq!(
            introspection_type_answer(plain.argument("name"), &plain.selection)["kind"],
            json!("INPUT_OBJECT")
        );
        assert_eq!(
            member_entry(
                &introspection_type_answer(plain.argument("name"), &plain.selection),
                "inputFields",
                "prompt"
            ),
            Value::Null,
            "a deprecated input field must stay out of the default input list"
        );

        let answer = introspection_type_answer(asked.argument("name"), &asked.selection);
        assert_eq!(
            deprecated_members(&answer, "inputFields"),
            // Declaration order, not alphabetical: the reference declares `prompt` before `messages` in
            // `RunAgentInput`, and the registry array now preserves that, so the deprecated pair surfaces
            // prompt-first. Pinning the pair order is what makes an accidental re-sort visible here.
            vec![
                format!(
                    "prompt={}",
                    input_field_deprecation("RunAgentInput", "prompt").unwrap_or_default()
                ),
                format!(
                    "messages={}",
                    input_field_deprecation("RunAgentInput", "messages").unwrap_or_default()
                ),
            ]
        );
    }

    #[test]
    fn a_union_member_publishes_its_deprecated_field_on_the_type_answer() {
        let (plain, _) = selected_operation(
            "query T { __type(name: \"ObjectMetadataCommandMenuItemPayload\") { kind name fields { name isDeprecated deprecationReason } } }",
        );
        let (asked, _) = selected_operation(
            "query T { __type(name: \"ObjectMetadataCommandMenuItemPayload\") { fields(includeDeprecated: true) { name isDeprecated deprecationReason } } }",
        );
        let plain_answer = introspection_type_answer(plain.argument("name"), &plain.selection);
        assert_eq!(plain_answer["kind"], json!("OBJECT"));
        assert_eq!(
            plain_answer["name"],
            json!("ObjectMetadataCommandMenuItemPayload")
        );
        assert_eq!(
            member_entry(&plain_answer, "fields", "objectMetadataItemId"),
            Value::Null,
            "a deprecated field must stay out of the default field list"
        );

        let asked_answer = introspection_type_answer(asked.argument("name"), &asked.selection);
        assert_eq!(
            member_entry(&asked_answer, "fields", "objectMetadataItemId"),
            json!({
                "name": "objectMetadataItemId",
                "isDeprecated": true,
                "deprecationReason": "Never returned anymore: navigation targets moved to CommandMenuItem.navigationTargetObjectMetadataId. This variant only remains one release so frontends deployed after the server keep validating; it will be removed in the next release."
            })
        );
        assert_eq!(
            deprecated_members(&asked_answer, "fields"),
            vec![format!(
                "objectMetadataItemId={}",
                field_deprecation(
                    "ObjectMetadataCommandMenuItemPayload",
                    "objectMetadataItemId"
                )
                .unwrap_or_default()
            )],
            "the member's only deprecated field must come from the registry the reference dictates"
        );
    }

    #[test]
    fn the_type_answer_publishes_the_rich_text_body_and_index_filter_contracts() {
        let (body_plain, _) = selected_operation(
            "query T { __type(name: \"RichTextBody\") { kind name fields { name isDeprecated deprecationReason } } }",
        );
        let (body_asked, _) = selected_operation(
            "query T { __type(name: \"RichTextBody\") { fields(includeDeprecated: true) { name isDeprecated deprecationReason } } }",
        );
        let body_default =
            introspection_type_answer(body_plain.argument("name"), &body_plain.selection);
        assert_eq!(body_default["kind"], json!("OBJECT"));
        assert_eq!(
            body_default["name"],
            json!("RichTextBody"),
            "the metadata plane names the type the reference names it there"
        );
        assert_eq!(
            body_default["fields"],
            json!([
                {"name": "markdown", "isDeprecated": false, "deprecationReason": null},
                {"name": "tiptap", "isDeprecated": false, "deprecationReason": null}
            ]),
            "the default view must show only the two live members, in the reference order"
        );
        assert_eq!(
            introspection_type_answer(body_asked.argument("name"), &body_asked.selection)["fields"],
            json!([
                {
                    "name": "blocknote",
                    "isDeprecated": true,
                    "deprecationReason": "Use markdown or tiptap instead. This value is cleared whenever the field is written in another format."
                },
                {"name": "markdown", "isDeprecated": false, "deprecationReason": null},
                {"name": "tiptap", "isDeprecated": false, "deprecationReason": null}
            ]),
            "the deprecated member must lead the full list the way the reference orders it"
        );
        for (field, type_ref) in [
            ("blocknote", "String"),
            ("markdown", "String"),
            ("tiptap", "String"),
        ] {
            assert_eq!(
                scalar_field_type("RichTextBody", field),
                Some(type_ref),
                "each rich-text member must carry the nullable scalar ref the reference gives it"
            );
        }

        let (filter_plain, _) = selected_operation(
            "query T { __type(name: \"IndexFilter\") { kind inputFields { name isDeprecated deprecationReason } } }",
        );
        let (filter_asked, _) = selected_operation(
            "query T { __type(name: \"IndexFilter\") { inputFields(includeDeprecated: true) { name isDeprecated deprecationReason } } }",
        );
        let filter_default =
            introspection_type_answer(filter_plain.argument("name"), &filter_plain.selection);
        assert_eq!(filter_default["kind"], json!("INPUT_OBJECT"));
        assert_eq!(
            filter_default["inputFields"],
            json!([
                {"name": "and", "isDeprecated": false, "deprecationReason": null},
                {"name": "or", "isDeprecated": false, "deprecationReason": null},
                {"name": "id", "isDeprecated": false, "deprecationReason": null}
            ]),
            "the default input list must keep the self-referencing pair ahead of the id comparison"
        );
        assert_eq!(
            introspection_type_answer(filter_asked.argument("name"), &filter_asked.selection)
                ["inputFields"],
            json!([
                {"name": "and", "isDeprecated": false, "deprecationReason": null},
                {"name": "or", "isDeprecated": false, "deprecationReason": null},
                {"name": "id", "isDeprecated": false, "deprecationReason": null},
                {
                    "name": "isCustom",
                    "isDeprecated": true,
                    "deprecationReason": "Derived from applicationId and removed in 2.54: compare applicationId with the workspace custom application instead."
                }
            ]),
            "the deprecated isCustom comparison must trail the list it is deprecated in"
        );
        assert_eq!(
            input_fields("IndexFilter")
                .unwrap_or_default()
                .iter()
                .map(|(name, type_ref, _, _)| format!("{name}:{type_ref}"))
                .collect::<Vec<String>>(),
            vec![
                "and:[IndexFilter!]",
                "or:[IndexFilter!]",
                "id:UUIDFilterComparison",
                "isCustom:BooleanFieldComparison"
            ],
            "the and/or members must recurse on the current type and id/isCustom must resolve to filter comparisons"
        );

        let (core_name, _) = selected_operation("query T { __type(name: \"RichText\") { kind } }");
        assert_eq!(
            introspection_type_answer(core_name.argument("name"), &core_name.selection),
            Value::Null,
            "the metadata plane must not borrow the core plane's shorter name for the same shape"
        );
    }

    #[test]
    fn a_signed_type_answer_names_the_kind_of_every_introspected_type() {
        for (type_name, kind) in [
            ("WorkflowActionType", "ENUM"),
            ("UUID", "SCALAR"),
            ("Query", "OBJECT"),
            ("View", "OBJECT"),
            ("CommandMenuItemPayload", "UNION"),
            ("ObjectMetadataCommandMenuItemPayload", "OBJECT"),
            ("RunAgentInput", "INPUT_OBJECT"),
        ] {
            let (asked, _) = selected_operation(&format!(
                "query T {{ __type(name: \"{type_name}\") {{ kind }} }}"
            ));
            assert_eq!(
                introspection_type_answer(asked.argument("name"), &asked.selection)["kind"],
                json!(kind),
                "an introspected type must report the kind its registry tables it under"
            );
        }
    }

    #[test]
    fn every_deprecation_entry_names_a_member_the_port_declares() {
        let mut dangling = Vec::new();

        for entry in FIELD_DEPRECATIONS {
            let (type_name, field) = (entry.0, entry.1);
            let declared = registry(type_name).is_some_and(|(fields, _)| fields.contains(&field))
                || union_member_fields(type_name).is_some_and(|fields| fields.contains(&field));
            if !declared {
                dangling.push(format!("FIELD_DEPRECATIONS {type_name}.{field}"));
            }
        }
        for entry in INPUT_FIELD_DEPRECATIONS {
            let (type_name, field) = (entry.0, entry.1);
            if !input_fields(type_name)
                .is_some_and(|fields| fields.iter().any(|(name, _, _, _)| *name == field))
            {
                dangling.push(format!("INPUT_FIELD_DEPRECATIONS {type_name}.{field}"));
            }
        }
        for entry in ROOT_FIELD_DEPRECATIONS {
            let (type_name, field) = (entry.0, entry.1);
            if !crate::metadata::api::operation_kind::roots_of_type_name(type_name)
                .is_some_and(|roots| roots.contains(&field))
            {
                dangling.push(format!("ROOT_FIELD_DEPRECATIONS {type_name}.{field}"));
            }
        }
        for entry in ARGUMENT_DEPRECATIONS {
            let (type_name, field, arg) = (entry.0, entry.1, entry.2);
            let arg_declared = ARG_SPECS
                .iter()
                .find(|(root, _)| *root == field)
                .is_some_and(|(_, specs)| specs.iter().any(|(name, _, _, _)| *name == arg));
            let root_declared = crate::metadata::api::operation_kind::roots_of_type_name(type_name)
                .is_some_and(|roots| roots.contains(&field));
            if !arg_declared || !root_declared {
                dangling.push(format!("ARGUMENT_DEPRECATIONS {type_name}.{field}.{arg}"));
            }
        }

        assert_eq!(
            dangling,
            Vec::<String>::new(),
            "a deprecation entry that names no declared member validates nothing"
        );
    }

    #[test]
    fn the_deprecation_registries_carry_the_reference_capture_verbatim() {
        let capture: Value = serde_json::from_str(include_str!(
            "../../../../../parity/deprecation/reference-live-2026-12-03.json"
        ))
        .expect("the tracked reference capture must parse");
        let meta = &capture["planes"]["/metadata"]["deprecations"];
        let mut mismatched = Vec::new();
        let mut paired = 0usize;

        for row in meta["objectFields"].as_array().expect("objectFields") {
            let (Some(type_name), Some(field)) = (row["type"].as_str(), row["field"].as_str())
            else {
                continue;
            };
            let declared = registry(type_name).is_some_and(|(fields, _)| fields.contains(&field))
                || union_member_fields(type_name).is_some_and(|fields| fields.contains(&field));
            if !declared {
                continue;
            }
            paired += 1;
            if field_deprecation(type_name, field) != row["reason"].as_str() {
                mismatched.push(format!("{type_name}.{field}"));
            }
        }
        for row in meta["rootFields"].as_array().expect("rootFields") {
            let (Some(type_name), Some(field)) = (row["type"].as_str(), row["field"].as_str())
            else {
                continue;
            };
            if !crate::metadata::api::operation_kind::roots_of_type_name(type_name)
                .is_some_and(|roots| roots.contains(&field))
            {
                continue;
            }
            paired += 1;
            if root_field_deprecation(type_name, field) != row["reason"].as_str() {
                mismatched.push(format!("{type_name}.{field}"));
            }
        }
        for row in meta["arguments"].as_array().expect("arguments") {
            let (Some(type_name), Some(field), Some(arg)) = (
                row["type"].as_str(),
                row["field"].as_str(),
                row["arg"].as_str(),
            ) else {
                continue;
            };
            let declared = ARG_SPECS
                .iter()
                .find(|(root, _)| *root == field)
                .is_some_and(|(_, specs)| specs.iter().any(|(name, _, _, _)| *name == arg));
            if !declared {
                continue;
            }
            paired += 1;
            if argument_deprecation(type_name, field, arg) != row["reason"].as_str() {
                mismatched.push(format!("{type_name}.{field}/arg:{arg}"));
            }
        }
        for row in meta["inputFields"].as_array().expect("inputFields") {
            let (Some(type_name), Some(field)) = (row["type"].as_str(), row["inputField"].as_str())
            else {
                continue;
            };
            if !input_fields(type_name)
                .is_some_and(|fields| fields.iter().any(|(name, _, _, _)| *name == field))
            {
                continue;
            }
            paired += 1;
            if input_field_deprecation(type_name, field) != row["reason"].as_str() {
                mismatched.push(format!("{type_name}.{field}"));
            }
        }

        assert_eq!(
            mismatched,
            Vec::<String>::new(),
            "every reference-deprecated member the port declares must carry the reference reason verbatim"
        );
        assert_eq!(paired, 50);
        assert_eq!(
            FIELD_DEPRECATIONS.len()
                + ROOT_FIELD_DEPRECATIONS.len()
                + ARGUMENT_DEPRECATIONS.len()
                + INPUT_FIELD_DEPRECATIONS.len(),
            paired,
            "the registries must carry no member the reference does not deprecate"
        );
    }

    #[test]
    fn a_signed_type_answer_resolves_scalars_and_nulls_unknown_names() {
        let (scalar, _) = selected_operation("query T { __type(name: \"UUID\") { kind name } }");

        assert_eq!(
            introspection_type_answer(scalar.argument("name"), &scalar.selection),
            json!({"kind": "SCALAR", "name": "UUID"})
        );

        let (unknown, _) =
            selected_operation("query T { __type(name: \"NotARealTypeZzz\") { kind name } }");

        assert_eq!(
            introspection_type_answer(unknown.argument("name"), &unknown.selection),
            Value::Null
        );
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
    fn the_view_field_keys_the_reference_answers_report_their_measured_types() {
        let view_id = "11111111-1111-1111-1111-111111111111";

        assert_eq!(
            messages(
                &format!("query{{ getViewFields(viewId:\"{view_id}\"){{ isOverridden{{ x }} }} }}"),
                json!({})
            ),
            vec![
                "Field \"isOverridden\" must not have a selection since type \"Boolean\" has no subfields."
            ]
        );
        assert_eq!(
            messages(
                &format!(
                    "query{{ getViewFields(viewId:\"{view_id}\"){{ aggregateOperation{{ x }} }} }}"
                ),
                json!({})
            ),
            vec![
                "Field \"aggregateOperation\" must not have a selection since type \"AggregateOperations\" has no subfields."
            ]
        );
        assert_eq!(
            messages(
                &format!(
                    "query{{ getViewFields(viewId:\"{view_id}\"){{ id isOverridden \
                     aggregateOperation workspaceId applicationId universalIdentifier \
                     isSystemSideEffect createdAt updatedAt deletedAt }} }}"
                ),
                json!({})
            ),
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

    #[test]
    fn configuration_requires_a_member_selection() {
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ configuration } } }",
                json!({})
            ),
            vec!["Field \"configuration\" of type \"WidgetConfiguration!\" must have a selection of subfields. Did you mean \"configuration { ... }\"?"]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ configuration{ url } } } }",
                json!({})
            ),
            vec!["Cannot query field \"url\" on type \"WidgetConfiguration\". Did you mean to use an inline fragment on \"IframeConfiguration\"?"]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ configuration{ __typename } } } }",
                json!({})
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ configuration{ ... on BarChartConfiguration{ configurationType layout } } } } }",
                json!({})
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ configuration{ ... on NopeConfiguration{ bar } } } } }",
                json!({})
            ),
            vec!["Unknown type \"NopeConfiguration\". Did you mean \"NotesConfiguration\", \"ChatConfiguration\", \"FilesConfiguration\", \"ViewConfiguration\", or \"FieldConfiguration\"?"]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ configuration{ ... on PageLayoutWidget{ id } } } } }",
                json!({})
            ),
            vec!["Fragment cannot be spread here as objects of type \"WidgetConfiguration\" can never be of type \"PageLayoutWidget\"."]
        );
    }

    #[test]
    fn position_requires_a_member_selection() {
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ position } } }",
                json!({})
            ),
            vec!["Field \"position\" of type \"PageLayoutWidgetPosition\" must have a selection of subfields. Did you mean \"position { ... }\"?"]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ position{ column } } } }",
                json!({})
            ),
            vec!["Cannot query field \"column\" on type \"PageLayoutWidgetPosition\". Did you mean to use an inline fragment on \"PageLayoutWidgetGridPosition\"?"]
        );
        assert_eq!(
            messages(
                "query{ getPageLayoutTabs(pageLayoutId:\"11111111-1111-1111-1111-111111111111\"){ widgets{ position{ ... on PageLayoutWidgetGridPosition{ column row } } } } }",
                json!({})
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn only_the_roots_declared_nullable_answer_partial_data() {
        assert!(root_declares_nullable_data("getPageLayout"));
        assert!(root_declares_nullable_data("getView"));
        assert!(root_declares_nullable_data("eventLogsLive"));
        assert!(!root_declares_nullable_data("getPageLayoutTab"));
        assert!(!root_declares_nullable_data("getPageLayoutWidget"));
        assert!(!root_declares_nullable_data("getViews"));
        assert!(!root_declares_nullable_data("commandMenuItems"));
    }

    #[test]
    fn widget_configuration_typename_tracks_the_reference_discriminator() {
        assert_eq!(
            widget_configuration_typename("BAR_CHART"),
            Some("BarChartConfiguration")
        );
        assert_eq!(
            widget_configuration_typename("STANDALONE_RICH_TEXT"),
            Some("StandaloneRichTextConfiguration")
        );
        assert_eq!(
            widget_configuration_typename("AGGREGATE_CHART"),
            Some("AggregateChartConfiguration")
        );
        assert_eq!(
            widget_configuration_typename("VIEW"),
            Some("ViewConfiguration")
        );
        assert_eq!(
            widget_configuration_typename("NOPE"),
            None,
            "a discriminator with no union member answers without a __typename"
        );
    }

    #[test]
    fn command_menu_item_payload_selections_are_validated_against_the_union_members() {
        assert_eq!(
            messages(
                "query{ findManyApplications{ commandMenuItems{ payload } } }",
                json!({})
            ),
            vec!["Field \"payload\" of type \"CommandMenuItemPayload\" must have a selection of subfields. Did you mean \"payload { ... }\"?"]
        );
        assert_eq!(
            messages(
                "query{ findManyApplications{ commandMenuItems{ payload{ path } } } }",
                json!({})
            ),
            vec!["Cannot query field \"path\" on type \"CommandMenuItemPayload\". Did you mean to use an inline fragment on \"PathCommandMenuItemPayload\"?"]
        );
        assert_eq!(
            messages(
                "query{ findManyApplications{ commandMenuItems{ payload{ ... on PathCommandMenuItemPayload{ path } } } } }",
                json!({})
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            messages(
                "query{ findManyApplications{ commandMenuItems{ payload{ ... on ObjectMetadataCommandMenuItemPayload{ objectMetadataItemId } } } } }",
                json!({})
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            messages(
                "query{ findManyApplications{ commandMenuItems{ payload{ __typename } } } }",
                json!({})
            ),
            Vec::<String>::new()
        );
        assert_eq!(
            messages(
                "query{ findManyApplications{ commandMenuItems{ payload{ ... on PathCommandMenuItemPayload{ nope } } } } }",
                json!({})
            ),
            vec!["Cannot query field \"nope\" on type \"PathCommandMenuItemPayload\"."]
        );
        assert_eq!(
            messages(
                "query{ findManyApplications{ commandMenuItems{ payload{ ... on Nope{ x } } } } }",
                json!({})
            ),
            vec!["Unknown type \"Nope\". Did you mean \"Role\"?"]
        );
        assert_eq!(
            messages(
                "query{ findManyApplications{ commandMenuItems{ payload{ ... on CommandMenuItem{ id } } } } }",
                json!({})
            ),
            vec!["Fragment cannot be spread here as objects of type \"CommandMenuItemPayload\" can never be of type \"CommandMenuItem\"."]
        );
    }

    fn front_metadata_inventory() -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../parity/front-queries-26-2026-12-04/frontend-metadata-queries.json");
        let raw = std::fs::read_to_string(&path).expect("frontend metadata query inventory");
        serde_json::from_str(&raw).expect("frontend metadata query inventory json")
    }

    fn squashed(text: &str) -> String {
        text.chars().filter(|c| !c.is_whitespace()).collect()
    }

    fn selection_patterns() -> [&'static str; 6] {
        [
            "Cannot query field",
            "Unknown argument",
            "is required, but it was not provided",
            "must have a selection of subfields",
            "Unknown type name",
            "Unknown fragment name",
        ]
    }

    fn selection_errors(query: &str) -> Vec<String> {
        let patterns = selection_patterns();
        messages(query, json!({}))
            .into_iter()
            .filter(|message| patterns.iter().any(|pattern| message.contains(pattern)))
            .collect()
    }

    fn front_root_span(query: &str) -> (usize, usize) {
        let open = query.find('{').expect("an operation selection set");
        let body = &query[open + 1..];
        let lead = body.len() - body.trim_start().len();
        let tail = &body[lead..];
        let length = tail
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(tail.len());
        (open + 1 + lead, open + 1 + lead + length)
    }

    fn bogus_field_probe(query: &str) -> Option<String> {
        let (_, end) = front_root_span(query);
        let mut depth = 0i32;
        for (index, ch) in query[end..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => depth -= 1,
                '{' if depth == 0 => {
                    let insert = end + index + 1;
                    return Some(format!(
                        "{} zzzFrontendInventoryProbe {}",
                        &query[..insert],
                        &query[insert..]
                    ));
                }
                _ => {}
            }
        }
        None
    }

    #[test]
    fn every_metadata_query_the_frontend_emits_meets_the_selection_validator() {
        let inventory = front_metadata_inventory();
        let rows = inventory["rows"]
            .as_array()
            .expect("inventory rows")
            .iter()
            .filter(|row| row["endpoint"] == json!("Metadata"))
            .collect::<Vec<&Value>>();
        let roots = rows
            .iter()
            .map(|row| row["root"].as_str().expect("row root"))
            .collect::<std::collections::BTreeSet<&str>>();
        let expected_roots = [
            "activateWorkspace",
            "commandMenuItems",
            "completeBookCallOnboardingStep",
            "createManyViewFields",
            "createOneAgent",
            "createValidationRule",
            "createView",
            "createViewField",
            "createViewFilter",
            "createViewFilterGroup",
            "createViewSort",
            "currentUser",
            "currentUserSessions",
            "deleteValidationRule",
            "destroyView",
            "destroyViewFilter",
            "destroyViewSort",
            "findApplicationRegistrationByClientId",
            "findManyAgents",
            "findOneAgent",
            "frontComponents",
            "getAuthTokensFromLoginToken",
            "getPageLayout",
            "getPageLayouts",
            "getPublicWorkspaceDataByDomain",
            "getRoles",
            "getViewFields",
            "getViews",
            "gettingStartedProgress",
            "listPlans",
            "navigationMenuItems",
            "objects",
            "sendInvitations",
            "signIn",
            "skipSyncEmailOnboardingStep",
            "updateGettingStarted",
            "updatePageLayoutWithTabsAndWidgets",
            "updateValidationRule",
            "updateView",
            "updateViewField",
            "updateWorkspaceMemberSettings",
            "validationRules",
        ]
        .into_iter()
        .collect::<std::collections::BTreeSet<&str>>();

        assert_eq!(
            roots, expected_roots,
            "the frontend's metadata-plane root inventory changed"
        );
        assert_eq!(rows.len(), 50, "metadata-plane query constant count");

        let mut outside_the_validator = Vec::<String>::new();
        let mut subfield_unverified = Vec::<String>::new();
        for row in rows.iter() {
            let file = row["file"].as_str().expect("row file");
            let name = row["const"].as_str().expect("row const");
            let query = row["query"].as_str().expect("row query");
            let root = row["root"].as_str().expect("row root");
            let key = format!("{file}::{name}");
            let source = std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../{file}")),
            )
            .unwrap_or_else(|error| panic!("reading {file}: {error}"));

            let pieces = row["pieces"]
                .as_array()
                .expect("row pieces")
                .iter()
                .map(|piece| piece.as_str().expect("piece text"))
                .collect::<Vec<&str>>();
            let squashed_source = squashed(&source);
            let mut cursor = 0usize;
            for (index, piece) in pieces.iter().enumerate() {
                let text = squashed(piece);
                let offset = squashed_source[cursor..].find(&text).unwrap_or_else(|| {
                    panic!("{key} no longer sends the inventoried piece: {piece}")
                });
                if index > 0 {
                    let gap = &squashed_source[cursor..cursor + offset];
                    assert!(
                        gap.chars().all(|c| matches!(c, '"' | ',' | '(')),
                        "{key} pieces are not adjacent source literals: {gap:?}"
                    );
                }
                cursor += offset + text.len();
            }
            assert_eq!(
                squashed(&pieces.concat()),
                squashed(query),
                "{key} inventory text is not the join of the pieces read from {file}"
            );

            match bogus_field_probe(query) {
                Some(nested) => {
                    let flagged = selection_errors(&nested)
                        .into_iter()
                        .filter(|message| message.contains("zzzFrontendInventoryProbe"))
                        .collect::<Vec<String>>();
                    if flagged.is_empty() {
                        subfield_unverified.push(format!("{file}::{name}"));
                    } else {
                        assert_eq!(
                            flagged.len(),
                            1,
                            "{key} the invented subfield must be reported once"
                        );
                    }
                }
                None => subfield_unverified.push(format!("{file}::{name}")),
            }

            if !is_validated_root(root) {
                outside_the_validator.push(root.to_string());
                continue;
            }

            let patterns = selection_patterns();
            let other = messages(query, json!({}))
                .into_iter()
                .filter(|message| !patterns.iter().any(|pattern| message.contains(pattern)))
                .collect::<Vec<String>>();

            assert_eq!(
                selection_errors(query),
                Vec::<String>::new(),
                "{key} selection layer"
            );
            assert!(
                other.iter().all(|message| {
                    message.contains("of required type")
                        || message.starts_with("Variable \"")
                        || message.starts_with("Expected value")
                }),
                "{key} unexpected validator output: {other:?}"
            );
        }

        assert_eq!(
            outside_the_validator
                .into_iter()
                .collect::<std::collections::BTreeSet<String>>()
                .into_iter()
                .collect::<Vec<String>>(),
            Vec::<String>::new(),
            "metadata roots the router never sends through validate - `getRoles` was the last one, and \
             the `ROOT_FIELDS` entry for the DT-4 roots put it inside the gate"
        );
        assert_eq!(
            subfield_unverified
                .into_iter()
                .collect::<std::collections::BTreeSet<String>>()
                .into_iter()
                .collect::<Vec<String>>(),
            vec![
                "crates/front-app/src/auth_pages/steps.rs::UPDATE_PROFILE_DOCUMENT".to_string(),
                "crates/front-app/src/dashboard.rs::DESTROY_VIEW_MUTATION".to_string(),
                "crates/front-app/src/records.rs::DESTROY_VIEW_MUTATION".to_string(),
                "crates/front-app/src/records.rs::DESTROY_VIEW_SORT_MUTATION".to_string(),
            ],
            "inventoried reads whose invented subfield the validator leaves unreported"
        );
    }

    #[test]
    fn a_declared_union_answers_its_member_names_and_an_unknown_type_answers_nothing() {
        assert_eq!(
            union_member_types("CommandMenuItemPayload"),
            Some(vec![
                "PathCommandMenuItemPayload",
                "ObjectMetadataCommandMenuItemPayload"
            ]),
            "CommandMenuItemPayload keeps both members in the reference's declaration order"
        );
        assert_eq!(
            union_member_types("PageLayoutWidgetPosition"),
            Some(vec![
                "PageLayoutWidgetGridPosition",
                "PageLayoutWidgetVerticalListPosition",
                "PageLayoutWidgetCanvasPosition"
            ]),
            "PageLayoutWidgetPosition keeps its three position members in that order"
        );
        let widget_members = union_member_types("WidgetConfiguration")
            .expect("WidgetConfiguration is a declared union");
        assert_eq!(
            widget_members.len(),
            29,
            "the registry carries 29 WidgetConfiguration members"
        );
        assert_eq!(widget_members[0], "AggregateChartConfiguration");
        assert_eq!(widget_members[28], "WorkflowVersionConfiguration");

        assert_eq!(
            union_member_types("Person"),
            None,
            "an object type is not a union"
        );
        assert_eq!(
            union_member_types("BarChartConfiguration"),
            None,
            "a member answers as a member, not as a union of itself"
        );

        let mut registry_members = 0usize;
        for &(union, members) in UNION_REGISTRY {
            let resolved =
                union_member_types(union).expect("every registry union resolves by name");
            assert_eq!(
                resolved,
                members.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
                "{union} answers its members in registry order"
            );
            registry_members += resolved.len();
        }
        assert_eq!(
            registry_members, 34,
            "total members across the declared unions"
        );
    }

    #[test]
    fn a_declared_union_answers_possible_types_and_is_listed_once_in_the_schema_universe() {
        let (field, _) = selected_operation(
            "query T { __type(name: \"WidgetConfiguration\") { kind possibleTypes { name kind } } }",
        );
        let answer = introspection_type_answer(field.argument("name"), &field.selection);

        assert_eq!(
            answer["kind"],
            json!("UNION"),
            "WidgetConfiguration introspects as the union the reference declares"
        );
        let members = answer["possibleTypes"]
            .as_array()
            .expect("a union answers a possibleTypes list");
        let served: Vec<&str> = members
            .iter()
            .map(|node| {
                assert_eq!(
                    node["kind"],
                    json!("OBJECT"),
                    "a union member is a concrete object type, not another union"
                );
                node["name"]
                    .as_str()
                    .expect("every possibleTypes node carries a name")
            })
            .collect();
        assert_eq!(
            served,
            union_member_types("WidgetConfiguration").expect("declared union"),
            "possibleTypes answers the registry members, in registry order"
        );
        assert_eq!(
            served.len(),
            29,
            "the union the dashboard reads has 29 members"
        );

        // The member ORDER is the second half of CC-31. `union_members` answers in registry order, so a
        // registry authored alphabetically answers a list the reference never served. The expected lists
        // below are the live reference `possibleTypes` order captured at
        // rust/parity/meta-converge-2/cc31-28-2026-12-06/ref-probe.json (2026-12-06T13:22:14Z), and the
        // anti-sort leg proves the table is not merely an alphabetical list renamed.
        let reference_order: &[(&str, &[&str])] = &[
            (
                "CommandMenuItemPayload",
                &[
                    "PathCommandMenuItemPayload",
                    "ObjectMetadataCommandMenuItemPayload",
                ],
            ),
            (
                "PageLayoutWidgetPosition",
                &[
                    "PageLayoutWidgetGridPosition",
                    "PageLayoutWidgetVerticalListPosition",
                    "PageLayoutWidgetCanvasPosition",
                ],
            ),
            (
                "WidgetConfiguration",
                &[
                    "AggregateChartConfiguration",
                    "StandaloneRichTextConfiguration",
                    "PieChartConfiguration",
                    "LineChartConfiguration",
                    "IframeConfiguration",
                    "BarChartConfiguration",
                    "CalendarConfiguration",
                    "FrontComponentConfiguration",
                    "EmailsConfiguration",
                    "EmailThreadConfiguration",
                    "CallRecordingSummaryConfiguration",
                    "CallRecordingTranscriptConfiguration",
                    "ChatThreadsConfiguration",
                    "ChatConfiguration",
                    "MessageCampaignBodyConfiguration",
                    "MessageCampaignDetailsConfiguration",
                    "FieldConfiguration",
                    "FieldRichTextConfiguration",
                    "FieldsConfiguration",
                    "FormFieldConfiguration",
                    "FilesConfiguration",
                    "NotesConfiguration",
                    "TasksConfiguration",
                    "TimelineConfiguration",
                    "ViewConfiguration",
                    "RecordTableConfiguration",
                    "WorkflowConfiguration",
                    "WorkflowRunConfiguration",
                    "WorkflowVersionConfiguration",
                ],
            ),
        ];
        let mut unions_compared = 0usize;
        for (union, declared) in reference_order {
            let (probe, _) = selected_operation(&format!(
                "query T {{ __type(name: \"{union}\") {{ kind possibleTypes {{ name }} }} }}"
            ));
            let answer = introspection_type_answer(probe.argument("name"), &probe.selection);
            let served: Vec<&str> = answer["possibleTypes"]
                .as_array()
                .unwrap_or_else(|| panic!("{union} must answer a possibleTypes list"))
                .iter()
                .map(|node| node["name"].as_str().expect("a named member"))
                .collect();
            assert_eq!(
                served, *declared,
                "{union} answers possibleTypes in the reference's declaration order"
            );
            let mut alphabetical = declared.to_vec();
            alphabetical.sort();
            assert_ne!(
                *declared, &alphabetical[..],
                "{union}'s expected list is the reference's declaration order, not that list renamed \
                 from an alphabetical one - otherwise the equality above would be satisfiable by a sort"
            );
            unions_compared += 1;
        }
        assert_eq!(
            unions_compared, 3,
            "every declared union is walked, so no union can drop out of the comparison silently"
        );

        let (object, _) = selected_operation(
            "query T { __type(name: \"PageLayoutWidget\") { kind possibleTypes { name } fields { name } } }",
        );
        let widget_type = introspection_type_answer(object.argument("name"), &object.selection);
        assert_eq!(
            widget_type["kind"],
            json!("OBJECT"),
            "PageLayoutWidget is an object type, so the same code path answers it without a union list"
        );
        // Indexing a Value answers Null for a MISSING key, which would make this leg pass on an answer
        // that never considered possibleTypes at all. The key's presence is the part that discriminates.
        let widget_row = widget_type
            .as_object()
            .expect("an introspection answer is an object");
        assert!(
            widget_row.contains_key("possibleTypes"),
            "the selection asked for possibleTypes, so the answer must carry the key"
        );
        assert_eq!(
            widget_row["possibleTypes"],
            Value::Null,
            "an object type answers no possibleTypes, so the leg cannot be satisfied by a fallback list"
        );
        assert!(
            widget_row.contains_key("fields") && widget_row["fields"].as_array().is_some(),
            "the same answer still carries its fields"
        );

        // The reference's own captured answer for these three names is 2 / 3 / 29 members
        // (`rust/parity/coverage-census-2026-12-05/ledger-rows.md`, CC-31, reference leg at 01:44:21Z),
        // so the counts below are the other side of the contract rather than a restatement of the registry.
        for (union, reference_members) in [
            ("CommandMenuItemPayload", 2usize),
            ("PageLayoutWidgetPosition", 3usize),
            ("WidgetConfiguration", 29usize),
        ] {
            let (asked, _) = selected_operation(&format!(
                "query T {{ __type(name: \"{union}\") {{ kind possibleTypes {{ name kind }} }} }}"
            ));
            let answer = introspection_type_answer(asked.argument("name"), &asked.selection);
            let rows = answer["possibleTypes"]
                .as_array()
                .unwrap_or_else(|| panic!("{union} must answer a possibleTypes list"));
            assert_eq!(
                rows.len(),
                reference_members,
                "{union} answers the member count the reference reports"
            );
            assert_eq!(
                answer["kind"],
                json!("UNION"),
                "{union} is listed as the kind the reference gives it"
            );
            for row in rows {
                assert_eq!(
                    row["kind"],
                    json!("OBJECT"),
                    "{union} member {} is a concrete object type",
                    row["name"].as_str().unwrap_or("?")
                );
            }
        }

        let (schema, _) = selected_operation("query T { __schema { types { name kind } } }");
        let universe = introspection_schema_answer(&schema.selection);
        let rows = universe["types"].as_array().expect("types is an array");
        let listed: Vec<&str> = rows
            .iter()
            .map(|row| row["name"].as_str().expect("a listed type carries a name"))
            .collect();
        let unique: std::collections::HashSet<&str> = listed.iter().copied().collect();
        assert_eq!(
            listed.len(),
            unique.len(),
            "__schema.types must not list one name under two kinds"
        );
        for &(union, _) in UNION_REGISTRY {
            let as_union = rows
                .iter()
                .filter(|row| row["name"] == json!(union))
                .count();
            assert_eq!(as_union, 1, "{union} is listed once");
            assert!(
                rows.iter()
                    .any(|row| row["name"] == json!(union) && row["kind"] == json!("UNION")),
                "{union} is listed as the kind the single-type lookup answers"
            );
        }
    }

    #[test]
    fn every_spec_meta_type_resolves_as_an_object_and_answers_its_own_field_list() {
        // CC-28 measured the reference resolving all six spec meta types into full field lists. The port
        // listed them in `__schema{types}` but `__type(name: ...)` answered null for every one of them, so
        // the same name resolved less than the list it appeared in. The counts below are the reference's.
        for (name, reference_fields) in [
            ("__Schema", 6usize),
            ("__Type", 11),
            ("__InputValue", 6),
            ("__EnumValue", 4),
            ("__Directive", 7),
        ] {
            let (asked, _) = selected_operation(&format!(
                "query T {{ __type(name: \"{name}\") {{ kind name fields {{ name type {{ kind name ofType {{ kind }} }} }} }} }}"
            ));
            let answer = introspection_type_answer(asked.argument("name"), &asked.selection);
            assert_eq!(
                answer["kind"],
                json!("OBJECT"),
                "{name} resolves as the OBJECT the reference gives it"
            );
            assert_eq!(answer["name"], json!(name), "{name} echoes the asked name");
            let fields = answer["fields"]
                .as_array()
                .unwrap_or_else(|| panic!("{name} must answer a field list"));
            assert_eq!(
                fields.len(),
                reference_fields,
                "{name} answers the field count the reference reports"
            );
            for field in fields {
                let label = field["name"].as_str().unwrap_or("?");
                let declared = &field["type"];
                assert_ne!(
                    declared,
                    &Value::Null,
                    "{name}.{label} must answer its declared type, not the catch-all null"
                );
                assert!(
                    declared["kind"].is_string(),
                    "{name}.{label} carries a type kind"
                );
            }
        }

        // `__Field` is the one name where the port's table is short: the reference measured 7 fields, no
        // tracked capture holds the seventh name, and the reference is unreachable while the docker daemon
        // is down. The gap is pinned at the port's own list rather than asserted away - this leg goes red
        // the moment the name lands, which is the reminder to close CC-28, not a claim that it is closed.
        let (asked, _) =
            selected_operation("query T { __type(name: \"__Field\") { fields { name } } }");
        let answer = introspection_type_answer(asked.argument("name"), &asked.selection);
        assert_eq!(
            answer["fields"]
                .as_array()
                .expect("__Field answers a field list")
                .iter()
                .map(|field| field["name"].as_str().expect("a named field"))
                .collect::<Vec<_>>(),
            vec![
                "name",
                "description",
                "args",
                "type",
                "isDeprecated",
                "deprecationReason"
            ],
            "__Field answers the port's six names until the reference's seventh is captured"
        );
    }
    #[test]
    fn every_reference_located_metadata_error_reports_the_same_line_and_column() {
        let union = |root: &str, field: &str| {
            format!("query{{ {root}{{ {field} {{ ... on Nope {{ x }} }} }} }}")
        };
        let page_layout = "getPageLayoutWidget(id:\"11111111-1111-1111-1111-111111111111\")";
        let unknown_type = "Unknown type \"Nope\". Did you mean \"Role\"?";

        for (query, message, column) in [
            (
                "query{ objects(paging: { bogusZzz: 1 }){ edges{ node{ id } } } }".to_string(),
                "Field \"bogusZzz\" is not defined by type \"CursorPaging\".".to_string(),
                26,
            ),
            (
                "query{ objects(paging: { first: \"one\" }){ edges{ node{ id } } } }".to_string(),
                "Int cannot represent non-integer value: \"one\"".to_string(),
                33,
            ),
            (union(page_layout, "position"), unknown_type.to_string(), 90),
            (
                union(page_layout, "configuration"),
                unknown_type.to_string(),
                95,
            ),
            (
                union("commandMenuItems", "payload"),
                unknown_type.to_string(),
                43,
            ),
            (
                "query{ objects(paging:{first:1}){ edges { node { ... on Nope { id } } } } }"
                    .to_string(),
                unknown_type.to_string(),
                57,
            ),
        ] {
            let outcome = outcome_of(&query, json!({}));
            let first = outcome
                .errors
                .first()
                .expect("each reference-located document answers an error");

            assert_eq!(first.message, message, "first error of {query}");
            assert_eq!(
                first.locations.as_deref(),
                Some(&json!([
                    { "line": 1, "column": column }
                ])),
                "the error must carry the reference location for {query}"
            );
        }

        let subscription = "subscription { __schema { queryType { name } } }";
        let (field, kind) = selected_operation(subscription);
        let errors = introspection_errors(&field, kind);
        let first = errors
            .first()
            .expect("the anonymous subscription introspection refusal is the first error");

        assert_eq!(
            first.message, ANONYMOUS_SUBSCRIPTION_INTROSPECTION,
            "first error of {subscription}"
        );
        assert_eq!(
            first.locations.as_deref(),
            Some(&json!([
                { "line": 1, "column": 16 }
            ])),
            "the introspection refusal locates the top level field the way the reference does"
        );
    }

    #[test]
    fn record_permissions_targets_the_reference_permission_dto() {
        assert_eq!(
            object_field_type("RecordPermissionsResult", "permissions"),
            Some("RecordPermissionsDTO!")
        );
        assert_eq!(
            messages(
                "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions } }",
                json!({})
            ),
            vec![
                "Field \"permissions\" of type \"RecordPermissionsDTO!\" must have a selection of subfields. Did you mean \"permissions { ... }\"?"
            ]
        );
        assert_eq!(
            messages(
                "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { notAFlag } } }",
                json!({})
            ),
            vec!["Cannot query field \"notAFlag\" on type \"RecordPermissionsDTO\"."]
        );
        assert_eq!(
            messages(
                "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { canRed } } }",
                json!({})
            ),
            vec![
                "Cannot query field \"canRed\" on type \"RecordPermissionsDTO\". Did you mean \"canRead\"?"
            ]
        );
        assert_eq!(
            messages(
                "query{ recordPermissions(targets: []) { objectMetadataId { x } recordId permissions } }",
                json!({})
            ),
            vec![
                "Field \"objectMetadataId\" must not have a selection since type \"UUID!\" has no subfields.",
                "Field \"permissions\" of type \"RecordPermissionsDTO!\" must have a selection of subfields. Did you mean \"permissions { ... }\"?",
            ]
        );
        assert_eq!(
            messages(
                "query{ recordPermissions(targets: []) { objectMetadataId recordId permissions { canRead { y } } } }",
                json!({})
            ),
            vec![
                "Field \"canRead\" must not have a selection since type \"Boolean!\" has no subfields."
            ]
        );
        assert_eq!(
            messages(
                "query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }",
                json!({"targets": []})
            ),
            Vec::<String>::new()
        );
    }

    /// The frames, the accepted spellings and the refused spellings come from the live reference:
    /// `rust/parity/meta-converge-2/record-permissions-2026-12-06/ref-frames.json`.
    #[test]
    fn a_record_permissions_uuid_target_refuses_before_the_operation_runs() {
        let document = "query RecordPermissions($targets: [RecordTargetInput!]!) { recordPermissions(targets: $targets) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }";
        let good = "3fa85f64-5717-4562-b3fc-2c963f66afa6";
        let nil = "00000000-0000-0000-0000-000000000000";
        let targets = |object: Value, record: Value| json!({ "targets": [{ "objectMetadataId": object, "recordId": record }] });
        let frames = |variables: Value| {
            outcome_of(document, variables)
                .errors
                .iter()
                .map(|error| {
                    (
                        error.code.to_string(),
                        error.message.clone(),
                        (*error.extensions).clone(),
                        error.locations.is_some(),
                    )
                })
                .collect::<Vec<_>>()
        };

        assert!(
            outcome_of(document, targets(json!("not-a-uuid"), json!(good))).coerce,
            "the reference answers http 400, which is the pre-execution status"
        );
        assert_eq!(
            frames(targets(json!("not-a-uuid"), json!(good))),
            vec![(
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                "Invalid UUID: 'not-a-uuid'".to_string(),
                json!({
                    "value": "not-a-uuid",
                    "http": { "status": 400 },
                    "userFriendlyMessage": "An error occurred.",
                }),
                false,
            )],
            "the refusal names the offending document, carries no location, and lands on the field that failed"
        );
        assert_eq!(
            frames(targets(json!("nope"), json!("nah")))
                .into_iter()
                .map(|(_, message, _, _)| message)
                .collect::<Vec<_>>(),
            vec!["Invalid UUID: 'nope'", "Invalid UUID: 'nah'"],
            "both bad fields refuse in declaration order rather than only the first"
        );
        assert_eq!(
            frames(targets(json!(5), json!(good))),
            vec![(
                "GRAPHQL_VALIDATION_FAILED".to_string(),
                "UUID must be a string".to_string(),
                json!({
                    "http": { "status": 400 },
                    "userFriendlyMessage": "An error occurred.",
                }),
                false,
            )],
            "a non-string has no string document, so the reference omits `value`"
        );

        for accepted in [good.to_string(), good.to_uppercase(), nil.to_string()] {
            assert!(
                messages(document, targets(json!(&accepted), json!(good))).is_empty(),
                "{accepted} is a spelling the reference's scalar accepts"
            );
        }

        for refused in [
            "3fa85f6457174562b3fc2c963f66afa6",
            "urn:uuid:3fa85f64-5717-4562-b3fc-2c963f66afa6",
            "{3fa85f64-5717-4562-b3fc-2c963f66afa6}",
            "00000000-0000-4000-0000-000000000000",
            "ffffffff-ffff-ffff-bfff-ffffffffffff",
            "",
        ] {
            assert_eq!(
                messages(document, targets(json!(refused), json!(good))),
                vec![format!("Invalid UUID: '{refused}'")],
                "the reference's scalar refuses {refused} even where it parses as a UUID"
            );
        }

        assert!(
            messages(
                "query{ recordPermissions(targets: [{objectMetadataId: \"not-a-uuid\", recordId: \"not-a-uuid\"}]) { objectMetadataId recordId permissions { canRead canUpdate canDelete canSoftDelete } } }",
                json!({})
            )
            .is_empty(),
            "an inline literal is refused in the resolver phase, which the reference answers at http 200, so the gate must stay silent on it"
        );
    }

    #[test]
    fn the_metadata_plane_keeps_the_roots_the_reference_declares_on_metadata() {
        for (root, caller) in [
            ("currentWorkspace", "server/src/query/entry/graphql.rs:3729"),
            ("recordPermissions", "front-app/src/record_merge.rs:250"),
            ("completeFileUpload", "front-core/src/file_upload.rs:258"),
            ("createFileUpload", "front-core/src/file_upload.rs:246"),
        ] {
            assert!(
                ROOT_FIELDS.iter().any(|(name, _type_name)| *name == root),
                "{root} is declared by the live reference /metadata and reached through {caller}, \
                 so it stays in ROOT_FIELDS even though the reference core /graphql omits it"
            );
        }
    }

    #[test]
    fn the_over_served_metadata_roots_publish_the_reference_type_text_on_their_plane() {
        let (query_op, _) = selected_operation(
            "query T { __type(name: \"Query\") { fields { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } } } }",
        );
        let query_answer =
            introspection_type_answer(query_op.argument("name"), &query_op.selection);
        assert_eq!(
            member_entry(&query_answer, "fields", "recordPermissions")["type"],
            json!({"kind": "NON_NULL", "name": null, "ofType": {
                "kind": "LIST", "name": null, "ofType": {
                    "kind": "NON_NULL", "name": null, "ofType": {
                        "kind": "OBJECT", "name": "RecordPermissionsResult"
                    }
                }
            }}),
            "the live reference declares recordPermissions as [RecordPermissionsResult!]! on /metadata, so the metadata Query type must carry that wrapper"
        );

        let (mutation_op, _) = selected_operation(
            "query T { __type(name: \"Mutation\") { fields { name type { kind name ofType { kind name } } } } }",
        );
        let mutation_answer =
            introspection_type_answer(mutation_op.argument("name"), &mutation_op.selection);
        assert_eq!(
            member_entry(&mutation_answer, "fields", "createFileUpload")["type"],
            json!({"kind": "NON_NULL", "name": null, "ofType": {
                "kind": "OBJECT", "name": "FileUploadTarget"
            }}),
            "the live reference declares createFileUpload as FileUploadTarget! on /metadata"
        );
        assert_eq!(
            member_entry(&mutation_answer, "fields", "completeFileUpload")["type"],
            json!({"kind": "NON_NULL", "name": null, "ofType": {
                "kind": "OBJECT", "name": "FileWithSignedUrl"
            }}),
            "the live reference declares completeFileUpload as FileWithSignedUrl! on /metadata"
        );
    }

    #[test]
    fn search_is_absent_from_the_metadata_query_the_way_the_reference_places_it() {
        let (query_op, _) =
            selected_operation("query T { __type(name: \"Query\") { fields { name } } }");
        let query_answer =
            introspection_type_answer(query_op.argument("name"), &query_op.selection);
        assert_eq!(
            member_entry(&query_answer, "fields", "search"),
            Value::Null,
            "the reference serves search on /graphql and omits it from /metadata, so the metadata Query type must not declare it"
        );
    }

    #[test]
    fn find_workspace_invitations_publishes_the_measured_list_shape_not_a_relay_connection() {
        let (query_op, _) = selected_operation(
            "query T { __type(name: \"Query\") { fields { name type { kind name ofType { kind name ofType { kind name ofType { kind name } } } } } } }",
        );
        let query_answer =
            introspection_type_answer(query_op.argument("name"), &query_op.selection);
        assert_eq!(
            member_entry(&query_answer, "fields", "findWorkspaceInvitations")["type"],
            json!({"kind": "NON_NULL", "name": null, "ofType": {
                "kind": "LIST", "name": null, "ofType": {
                    "kind": "NON_NULL", "name": null, "ofType": {
                        "kind": "OBJECT", "name": "WorkspaceInvitation"
                    }
                }
            }}),
            "the reference rejects `edges` on WorkspaceInvitation with GRAPHQL_VALIDATION_FAILED \
             because findWorkspaceInvitations is [WorkspaceInvitation!]!, so the metadata plane must \
             publish the list shape rather than a relay connection"
        );
    }

    #[test]
    fn an_introspected_member_publishes_the_reference_type_reference_on_metadata() {
        let (object, _) = selected_operation(
            "query T { __type(name: \"CheckUserExist\") { fields { name type { kind name ofType { kind name ofType { kind name } } } } } }",
        );
        let answer = introspection_type_answer(object.argument("name"), &object.selection);

        assert_eq!(
            member_entry(&answer, "fields", "exists")["type"],
            json!({"kind": "NON_NULL", "name": null, "ofType": {
                "kind": "SCALAR", "name": "Boolean", "ofType": null
            }}),
            "the reference declares CheckUserExist.exists as Boolean! and the plane must carry the wrapper"
        );

        let (application, _) = selected_operation(
            "query T { __type(name: \"Application\") { fields { name type { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } } } } } }",
        );
        let application_answer =
            introspection_type_answer(application.argument("name"), &application.selection);

        assert_eq!(
            member_entry(&application_answer, "fields", "agents")["type"],
            json!({"kind": "NON_NULL", "name": null, "ofType": {
                "kind": "LIST", "name": null, "ofType": {
                    "kind": "NON_NULL", "name": null, "ofType": {
                        "kind": "OBJECT", "name": "Agent", "ofType": null
                    }
                }
            }}),
            "a list member keeps its own NON_NULL wrapper the way the reference renders [Agent!]!"
        );

        let (root, _) = selected_operation(
            "query T { __type(name: \"Query\") { fields { name type { kind name ofType { kind name ofType { kind name } } } } } }",
        );
        let root_answer = introspection_type_answer(root.argument("name"), &root.selection);

        assert_eq!(
            member_entry(&root_answer, "fields", "checkUserExists")["type"],
            json!({"kind": "NON_NULL", "name": null, "ofType": {
                "kind": "OBJECT", "name": "CheckUserExist", "ofType": null
            }}),
            "a root field resolves through ROOT_TYPE_TEXTS, not only an object field"
        );

        let (input, _) = selected_operation(
            "query T { __type(name: \"CreateApiKeyInput\") { inputFields { name type { kind name ofType { kind name ofType { kind name } } } } } }",
        );
        let input_answer = introspection_type_answer(input.argument("name"), &input.selection);

        assert_eq!(
            member_entry(&input_answer, "inputFields", "name")["type"],
            json!({"kind": "NON_NULL", "name": null, "ofType": {
                "kind": "SCALAR", "name": "String", "ofType": null
            }}),
            "an input object field carries its type reference too"
        );

        let (mutation, _) = selected_operation(
            "query T { __type(name: \"Mutation\") { fields { name args { name type { kind name ofType { kind name ofType { kind name } } } } } } }",
        );
        let mutation_answer =
            introspection_type_answer(mutation.argument("name"), &mutation.selection);
        let renew = member_entry(&mutation_answer, "fields", "renewToken");

        assert_eq!(
            renew["args"].as_array().map(|args| args.len()),
            Some(1),
            "renewToken declares only appToken on the reference plane"
        );
        assert_eq!(
            renew["args"][0]["name"],
            json!("appToken"),
            "the argument name the reference declares, which the REST step does not use"
        );
        assert_eq!(
            renew["args"][0]["type"],
            json!({"kind": "NON_NULL", "name": null, "ofType": {
                "kind": "SCALAR", "name": "String", "ofType": null
            }}),
            "an introspected argument carries the same wrapper chain as a field"
        );
    }

    #[test]
    fn served_roots_render_the_return_type_the_reference_names() {
        fn node(text: &str) -> Value {
            if let Some(rest) = text.strip_suffix('!') {
                json!({"kind": "NON_NULL", "name": null, "ofType": node(rest)})
            } else if let Some(rest) = text
                .strip_prefix('[')
                .and_then(|value| value.strip_suffix(']'))
            {
                json!({"kind": "LIST", "name": null, "ofType": node(rest)})
            } else {
                json!({"kind": "OBJECT", "name": text, "ofType": null})
            }
        }

        let (query, _) = selected_operation(
            "query T { __type(name: \"Query\") { fields { name type { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } } } } } }",
        );
        let query_answer = introspection_type_answer(query.argument("name"), &query.selection);
        let (mutation, _) = selected_operation(
            "query T { __type(name: \"Mutation\") { fields { name type { kind name ofType { kind name ofType { kind name ofType { kind name ofType { kind name } } } } } } } }",
        );
        let mutation_answer =
            introspection_type_answer(mutation.argument("name"), &mutation.selection);

        // Each text is the reference's own rendering from
        // rust/parity/dto-field-parity/root-return-type-two-sided-2026-12-06.json, and the leaf kind is
        // OBJECT only if the name resolves in the port's own registry, so the three types this row needs
        // cannot pass by leaving the type text out.
        for (answer, root, text) in [
            (&query_answer, "webhook", "Webhook"),
            (&query_answer, "webhooks", "[Webhook!]!"),
            (&query_answer, "getRole", "Role!"),
            (&query_answer, "getPermissionFlags", "[PermissionFlag!]!"),
            (&query_answer, "validationRules", "[ValidationRule!]!"),
            (&query_answer, "fields", "FieldConnection!"),
            (
                &query_answer,
                "accessGroupPropagationProgress",
                "AccessGroupPropagationProgress!",
            ),
            (&mutation_answer, "trackAnalytics", "Analytics!"),
            (
                &mutation_answer,
                "createManyNavigationMenuItems",
                "[NavigationMenuItem!]!",
            ),
            (
                &mutation_answer,
                "upsertObjectPermissions",
                "[ObjectPermission!]!",
            ),
            (&mutation_answer, "updateManyObjects", "[Object!]!"),
        ] {
            assert_eq!(
                member_entry(answer, "fields", root)["type"],
                node(text),
                "`{root}` must render the reference's `{text}` through the served roots"
            );
        }
    }

    #[test]
    fn scalar_roots_render_the_reference_scalar_type_the_way_the_reference_names_it() {
        // Each expected node is the reference's own `/metadata` rendering captured in
        // rust/parity/dto-field-parity/dto-reference-metadata-2026-12-06-recap.json, written out as a
        // literal rather than built from the table under test, so deleting a `ROOT_TYPE_TEXTS` edge
        // turns this red instead of silently agreeing with itself.
        let (mutation, _) = selected_operation(
            "query T { __type(name: \"Mutation\") { fields { name type { kind name ofType { kind name ofType { kind name } } } } } }",
        );
        let answer = introspection_type_answer(mutation.argument("name"), &mutation.selection);
        let string_leaf = json!({"kind": "NON_NULL", "name": null, "ofType": {
            "kind": "SCALAR", "name": "String", "ofType": null
        }});
        let boolean_leaf = json!({"kind": "NON_NULL", "name": null, "ofType": {
            "kind": "SCALAR", "name": "Boolean", "ofType": null
        }});

        for (root, expected) in [
            ("deleteOneRole", &string_leaf),
            ("deleteView", &boolean_leaf),
            ("deleteViewFilterGroup", &boolean_leaf),
            ("deleteViewSort", &boolean_leaf),
            ("destroyView", &boolean_leaf),
            ("destroyViewFilterGroup", &boolean_leaf),
            ("destroyViewSort", &boolean_leaf),
            ("updateWorkspaceMemberSettings", &boolean_leaf),
        ] {
            assert_eq!(
                member_entry(&answer, "fields", root)["type"],
                *expected,
                "`{root}` publishes no scalar return type where the reference names one"
            );
            assert_eq!(
                member_entry(&answer, "fields", root)["type"]["ofType"]["kind"],
                json!("SCALAR"),
                "`{root}` must resolve to a scalar leaf, not an object the port invents"
            );
        }
    }

    #[test]
    fn a_root_linked_only_through_root_type_texts_still_rejects_an_unknown_subfield() {
        // The reference rejects the subfield itself (`Cannot query field "zzzBogus" on type "Role".`),
        // measured live against /metadata; the port reached the same rule only for roots listed in
        // ROOT_FIELDS, so a root declared only in ROOT_TYPE_TEXTS projected the invented key as null.
        for (query, root, type_name) in [
            ("query T { getRoles { id zzzBogus } }", "getRoles", "Role"),
            ("query T { getRole { id zzzBogus } }", "getRole", "Role"),
            (
                "query T { webhooks { id zzzBogus } }",
                "webhooks",
                "Webhook",
            ),
            (
                "query T { validationRules { id zzzBogus } }",
                "validationRules",
                "ValidationRule",
            ),
            (
                "query T { navigationMenuItem { id zzzBogus } }",
                "navigationMenuItem",
                "NavigationMenuItem",
            ),
            (
                "query T { fields { totalCount zzzBogus } }",
                "fields",
                "FieldConnection",
            ),
        ] {
            let flagged = selection_errors(query)
                .into_iter()
                .filter(|message| message.contains("zzzBogus"))
                .collect::<Vec<String>>();
            assert_eq!(
                flagged.len(),
                1,
                "`{root}` must reject the subfield the reference rejects, once, naming `{type_name}`: {flagged:?}"
            );
            assert!(
                flagged[0].starts_with(&format!(
                    "Cannot query field \"zzzBogus\" on type \"{type_name}\"."
                )),
                "`{root}` reports the refusal in the reference's own words: {}",
                flagged[0]
            );
        }

        // The router reaches `validate` only for a name `is_validated_root` admits
        // (`metadata/api.rs:631`), so the descent above stayed unreachable on the live plane for the two
        // argument-less roots until they were tabled here. `commandMenuItems` needs no entry: it carries
        // an empty `ARG_SPECS` row (`:5619`) and is already pinned IN at `:14037`, so this widening cannot
        // change how that root is gated.
        assert!(
            is_validated_root("getRoles") && is_validated_root("webhooks"),
            "the roots the reference refuses a subfield on must be visible to the router's gate"
        );
    }
}
