use super::errors::GraphQlError;
use super::graphql::FieldSelection;
use super::graphql::OperationKind;

const TYPENAME: &str = "__typename";

type FieldList = &'static [&'static str];
type ChildList = &'static [(&'static str, &'static str)];
type RegistryEntry = (&'static str, FieldList, ChildList);
type ArgSpec = (&'static str, &'static str, bool, &'static str);
type ArgSpecs = &'static [ArgSpec];
type ArgSet = (&'static str, ArgSpecs);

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
];

const ARG_SPECS: &[ArgSet] = &[
    (
        "objects",
        &[
            ("paging", "CursorPaging!", true, ""),
            ("filter", "ObjectFilter!", true, ""),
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
            ("pageLayoutType", "PageLayoutType", false, "PageLayoutType"),
        ],
    ),
    (
        "trackAnalytics",
        &[
            ("type", "AnalyticsType!", true, "AnalyticsType"),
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
];

pub struct ValidationOutcome {
    pub errors: Vec<GraphQlError>,
    pub coerce: bool,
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

fn from_variable(raw: &str, argument: &str) -> bool {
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
                    return true;
                }
            }
        }

        search = end;
    }

    false
}

fn is_identifier_byte(byte: u8) -> bool {
    byte == b'_' || byte.is_ascii_alphanumeric()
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
                "Cannot query field \"{}\" on type \"{type_name}\".",
                field.name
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

fn validate_arguments(
    field: &FieldSelection,
    is_mutation: bool,
    raw: &str,
    outcome: &mut ValidationOutcome,
) {
    let Some(spec) = ARG_SPECS
        .iter()
        .find(|(name, _)| *name == field.name)
        .map(|(_, args)| *args)
    else {
        return;
    };

    for (name, _) in &field.arguments {
        if !spec.iter().any(|(arg, ..)| *arg == name) {
            outcome.errors.push(GraphQlError::validation(format!(
                "Unknown argument \"{name}\" on field \"{}\".",
                owner(&field.name, is_mutation)
            )));
        }
    }

    for (arg, type_ref, required, enum_name) in spec {
        let Some(value) = field.argument(arg) else {
            if *required {
                outcome.errors.push(GraphQlError::validation(format!(
                    "Field \"{}\" argument \"{arg}\" of type \"{type_ref}\" is required, but it was not provided.",
                    field.name
                )));
            }
            continue;
        };

        if !enum_name.is_empty() {
            if let Some(text) = value.as_str() {
                if !enum_has(enum_name, text) {
                    if from_variable(raw, arg) {
                        outcome.coerce = true;
                        outcome.errors.push(GraphQlError::user_input(format!(
                            "Value \"{text}\" does not exist in \"{enum_name}\" enum."
                        )));
                    } else {
                        outcome.errors.push(GraphQlError::validation(format!(
                            "Value \"{text}\" does not exist in \"{enum_name}\" enum."
                        )));
                    }
                }
            }
            continue;
        }

        if type_ref.replace('!', "") == "String"
            && !value.is_null()
            && !value.is_string()
            && from_variable(raw, arg)
        {
            outcome.coerce = true;
            outcome.errors.push(GraphQlError::user_input(format!(
                "String cannot represent a non string value: {value}"
            )));
        }
    }
}

pub fn is_validated_root(field: &str) -> bool {
    ROOT_FIELDS.iter().any(|(name, _)| *name == field) || field == "trackAnalytics"
}

pub fn validate(field: &FieldSelection, kind: OperationKind, raw: &str) -> ValidationOutcome {
    let mut outcome = ValidationOutcome {
        errors: Vec::new(),
        coerce: false,
    };
    validate_arguments(field, kind == OperationKind::Mutation, raw, &mut outcome);

    if let Some((_, type_name)) = ROOT_FIELDS.iter().find(|(name, _)| *name == field.name) {
        validate_selection(&field.selection, type_name, &mut outcome.errors);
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
        let outcome = validate(&selected.field, selected.kind, &raw);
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
    fn only_the_ten_reference_roots_are_validated() {
        assert!(is_validated_root("objects"));
        assert!(is_validated_root("trackAnalytics"));
        assert!(is_validated_root("currentUserSessions"));
        assert!(!is_validated_root("views"));
        assert!(!is_validated_root("currentUser"));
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
