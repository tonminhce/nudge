use std::collections::BTreeMap;
use std::collections::BTreeSet;

use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;

use crate::client_config::ClientConfig;
use crate::metadata_store::CommandMenuAvailabilityType;
use crate::metadata_store::CommandMenuItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PermissionFlag {
    ApiKeysAndWebhooks,
    Workspace,
    WorkspaceMembers,
    Roles,
    DataModel,
    Security,
    Workflows,
    Impersonate,
    SsoBypass,
    Applications,
    MarketplaceApps,
    Layouts,
    Billing,
    AiSettings,
    Ai,
    Views,
    UploadFile,
    DownloadFile,
    SendEmailTool,
    CreateCalendarEventTool,
    HttpRequestTool,
    CodeInterpreterTool,
    ImportCsv,
    ExportCsv,
    ConnectedAccounts,
    ProfileInformation,
    ReadPrivateChannels,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PermissionContext {
    flags: BTreeSet<PermissionFlag>,
    object_records: BTreeMap<String, ObjectRecordAccess>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ObjectRecordAccess {
    pub can_create: bool,
    pub can_update: bool,
    pub can_destroy: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecordAccessPermissions {
    pub can_update: Option<bool>,
    pub can_delete: Option<bool>,
}

impl PermissionContext {
    pub fn from_permission_flags(flags: &[Value]) -> Self {
        Self {
            flags: flags
                .iter()
                .filter_map(|flag| flag.as_str())
                .filter_map(|flag| serde_json::from_value(Value::String(flag.to_string())).ok())
                .collect(),
            object_records: BTreeMap::new(),
        }
    }

    pub fn flag_map(&self) -> BTreeMap<String, bool> {
        PermissionFlag::ALL
            .into_iter()
            .map(|flag| (flag.as_str().to_string(), self.allows(flag)))
            .collect()
    }

    pub fn from_current_user(user: &Value) -> Self {
        let flags = user["currentUserWorkspace"]["permissionFlags"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut context = Self::from_permission_flags(&flags);
        if let Some(object_records_permissions) =
            user["currentUserWorkspace"]["objectRecordsPermissions"].as_array()
        {
            for permission in object_records_permissions {
                let Some(object_metadata_id) = permission["objectMetadataId"].as_str() else {
                    continue;
                };
                let row_permissions = permission["rowLevelRecordsPermissions"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>();
                let can_create = permission["canCreateAllRecords"] == true
                    || row_permissions
                        .iter()
                        .any(|rule| rule["canCreateRecords"] == true);
                let can_update = permission["canUpdateAllRecords"] == true
                    || row_permissions
                        .iter()
                        .any(|rule| rule["canUpdateRecords"] == true);
                let can_destroy = permission["canDestroyAllRecords"] == true
                    || row_permissions
                        .iter()
                        .any(|rule| rule["canDestroyRecords"] == true);
                context.object_records.insert(
                    object_metadata_id.to_string(),
                    ObjectRecordAccess {
                        can_create,
                        can_update,
                        can_destroy,
                    },
                );
            }
        }
        context
    }

    pub fn allows(&self, flag: PermissionFlag) -> bool {
        self.flags.contains(&flag)
    }

    pub fn object_record_access(&self, object_metadata_id: &str) -> Option<&ObjectRecordAccess> {
        self.object_records.get(object_metadata_id)
    }

    pub fn allows_create_object_records(&self, object_metadata_id: &str) -> bool {
        self.object_record_access(object_metadata_id)
            .is_some_and(|access| access.can_create)
    }

    pub fn allows_merge_records(
        &self,
        object_metadata_id: &str,
        records: &[RecordAccessPermissions],
    ) -> bool {
        self.object_record_access(object_metadata_id)
            .is_some_and(|access| access.can_update && access.can_destroy)
            && records.len() >= 2
            && records
                .iter()
                .all(|record| record.can_update == Some(true) && record.can_delete == Some(true))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsGroup {
    User,
    Workspace,
    Other,
}

impl SettingsGroup {
    pub const ALL: [Self; 3] = [Self::User, Self::Workspace, Self::Other];

    pub fn label(self) -> &'static str {
        match self {
            Self::User => "User",
            Self::Workspace => "Workspace",
            Self::Other => "Other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    Profile,
    Experience,
    General,
    DataModel,
    Layout,
    Members,
    Developers,
    Apps,
    Ai,
    Communication,
    Community,
    Roles,
}

impl SettingsSection {
    pub const ALL: [Self; 12] = [
        Self::Profile,
        Self::Experience,
        Self::General,
        Self::DataModel,
        Self::Layout,
        Self::Members,
        Self::Developers,
        Self::Apps,
        Self::Ai,
        Self::Communication,
        Self::Community,
        Self::Roles,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Profile => "profile",
            Self::Experience => "experience",
            Self::General => "general",
            Self::DataModel => "objects",
            Self::Layout => "layout",
            Self::Members => "members",
            Self::Developers => "developers",
            Self::Apps => "applications",
            Self::Ai => "ai",
            Self::Communication => "communications",
            Self::Community => "community",
            Self::Roles => "roles",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Profile => "Profile",
            Self::Experience => "Experience",
            Self::General => "General",
            Self::DataModel => "Data model",
            Self::Layout => "Layout",
            Self::Members => "Members",
            Self::Developers => "Developers",
            Self::Apps => "Apps",
            Self::Ai => "AI",
            Self::Communication => "Communication",
            Self::Community => "Community",
            Self::Roles => "Roles",
        }
    }

    pub fn route(self) -> &'static str {
        match self {
            Self::Profile => "/settings/profile",
            Self::Experience => "/settings/experience",
            Self::General => "/settings/general",
            Self::DataModel => "/settings/objects",
            Self::Layout => "/settings/layout",
            Self::Members => "/settings/members",
            Self::Developers => "/settings/developers",
            Self::Apps => "/settings/applications",
            Self::Ai => "/settings/ai",
            Self::Communication => "/settings/communications",
            Self::Community => "/settings/community",
            Self::Roles => "/settings/roles",
        }
    }

    pub fn group(self) -> SettingsGroup {
        match self {
            Self::Profile | Self::Experience => SettingsGroup::User,
            Self::General
            | Self::DataModel
            | Self::Layout
            | Self::Members
            | Self::Developers
            | Self::Apps
            | Self::Ai
            | Self::Communication => SettingsGroup::Workspace,
            Self::Community | Self::Roles => SettingsGroup::Other,
        }
    }

    pub fn nav_order(self) -> Option<usize> {
        match self {
            Self::Profile => Some(0),
            Self::Experience => Some(1),
            Self::General => Some(0),
            Self::DataModel => Some(1),
            Self::Layout => Some(2),
            Self::Members => Some(3),
            Self::Developers => Some(4),
            Self::Apps => Some(5),
            Self::Ai => Some(6),
            Self::Communication => Some(7),
            Self::Community => Some(0),
            Self::Roles => None,
        }
    }

    pub fn nav_icon(self) -> &'static str {
        match self {
            Self::Profile => "user-circle",
            Self::Experience => "color-swatch",
            Self::General => "settings-2",
            Self::DataModel => "hierarchy",
            Self::Layout => "app-window",
            Self::Members => "users",
            Self::Developers => "code",
            Self::Apps => "apps",
            Self::Ai => "sparkles",
            Self::Communication => "message-circle",
            Self::Community => "users",
            Self::Roles => "lock",
        }
    }

    pub fn access_rule(self) -> Option<SettingsAccessRule> {
        let permission = match self {
            Self::Profile | Self::Experience => None,
            Self::General => Some(PermissionFlag::Workspace),
            Self::DataModel => Some(PermissionFlag::DataModel),
            Self::Layout => Some(PermissionFlag::Layouts),
            Self::Members => Some(PermissionFlag::WorkspaceMembers),
            Self::Developers => Some(PermissionFlag::ApiKeysAndWebhooks),
            Self::Apps => Some(PermissionFlag::Applications),
            Self::Ai => Some(PermissionFlag::AiSettings),
            // The reference serves /settings/communications for an account whose
            // `currentUserWorkspace.permissionFlags` has no CONNECTED_ACCOUNTS entry, with every messaging
            // client-config boolean false on both surfaces (parity/frontui/cc4-9/perm-flags-compare.py), so
            // the section carries no gate of this kind upstream.
            Self::Communication | Self::Community => None,
            Self::Roles => Some(PermissionFlag::Roles),
        }?;
        Some(SettingsAccessRule {
            permission,
            required_feature: None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsAccessRule {
    pub permission: PermissionFlag,
    pub required_feature: Option<&'static str>,
}

impl SettingsAccessRule {
    pub fn allows(&self, permissions: &PermissionContext, config: &ClientConfig) -> bool {
        permissions.allows(self.permission)
            && self
                .required_feature
                .is_none_or(|feature| config.feature_enabled(feature))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CommandMenuPageType {
    Index,
    Record,
    #[default]
    Standalone,
    Settings,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandMenuContext {
    pub page_type: CommandMenuPageType,
    pub object_metadata_id: Option<String>,
    pub core_object_name: Option<String>,
    pub selected_record_ids: Vec<String>,
    pub page_layout_id: Option<String>,
    pub is_in_side_panel: bool,
}

impl CommandMenuContext {
    pub fn includes(&self, item: &CommandMenuItem) -> bool {
        if !item.is_active {
            return false;
        }
        if item.availability_object_metadata_id.is_some()
            && self.object_metadata_id.as_ref() != item.availability_object_metadata_id.as_ref()
        {
            return false;
        }
        if item.availability_core_object_name.is_some()
            && self.core_object_name.as_ref() != item.availability_core_object_name.as_ref()
        {
            return false;
        }
        if item.page_layout_id.is_some()
            && self.page_layout_id.as_ref() != item.page_layout_id.as_ref()
        {
            return false;
        }
        let requires_record_context = matches!(
            item.availability_type,
            CommandMenuAvailabilityType::GlobalObjectContext
                | CommandMenuAvailabilityType::RecordSelection
        );
        if requires_record_context
            && !matches!(
                self.page_type,
                CommandMenuPageType::Index | CommandMenuPageType::Record
            )
        {
            return false;
        }
        if requires_record_context
            && self.object_metadata_id.is_none()
            && item.availability_core_object_name.is_none()
        {
            return false;
        }
        if item.availability_type == CommandMenuAvailabilityType::RecordSelection
            && self.selected_record_ids.is_empty()
        {
            return false;
        }
        true
    }
}

impl PermissionFlag {
    pub const ALL: [Self; 27] = [
        Self::ApiKeysAndWebhooks,
        Self::Workspace,
        Self::WorkspaceMembers,
        Self::Roles,
        Self::DataModel,
        Self::Security,
        Self::Workflows,
        Self::Impersonate,
        Self::SsoBypass,
        Self::Applications,
        Self::MarketplaceApps,
        Self::Layouts,
        Self::Billing,
        Self::AiSettings,
        Self::Ai,
        Self::Views,
        Self::UploadFile,
        Self::DownloadFile,
        Self::SendEmailTool,
        Self::CreateCalendarEventTool,
        Self::HttpRequestTool,
        Self::CodeInterpreterTool,
        Self::ImportCsv,
        Self::ExportCsv,
        Self::ConnectedAccounts,
        Self::ProfileInformation,
        Self::ReadPrivateChannels,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ApiKeysAndWebhooks => "API_KEYS_AND_WEBHOOKS",
            Self::Workspace => "WORKSPACE",
            Self::WorkspaceMembers => "WORKSPACE_MEMBERS",
            Self::Roles => "ROLES",
            Self::DataModel => "DATA_MODEL",
            Self::Security => "SECURITY",
            Self::Workflows => "WORKFLOWS",
            Self::Impersonate => "IMPERSONATE",
            Self::SsoBypass => "SSO_BYPASS",
            Self::Applications => "APPLICATIONS",
            Self::MarketplaceApps => "MARKETPLACE_APPS",
            Self::Layouts => "LAYOUTS",
            Self::Billing => "BILLING",
            Self::AiSettings => "AI_SETTINGS",
            Self::Ai => "AI",
            Self::Views => "VIEWS",
            Self::UploadFile => "UPLOAD_FILE",
            Self::DownloadFile => "DOWNLOAD_FILE",
            Self::SendEmailTool => "SEND_EMAIL_TOOL",
            Self::CreateCalendarEventTool => "CREATE_CALENDAR_EVENT_TOOL",
            Self::HttpRequestTool => "HTTP_REQUEST_TOOL",
            Self::CodeInterpreterTool => "CODE_INTERPRETER_TOOL",
            Self::ImportCsv => "IMPORT_CSV",
            Self::ExportCsv => "EXPORT_CSV",
            Self::ConnectedAccounts => "CONNECTED_ACCOUNTS",
            Self::ProfileInformation => "PROFILE_INFORMATION",
            Self::ReadPrivateChannels => "READ_PRIVATE_CHANNELS",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn permissions(flags: &[&str]) -> PermissionContext {
        PermissionContext::from_permission_flags(
            &flags
                .iter()
                .map(|flag| Value::String((*flag).to_string()))
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn permission_context_keeps_known_flags_and_ignores_unknown_values() {
        let context = PermissionContext::from_permission_flags(&[
            json!("DATA_MODEL"),
            json!("WORKSPACE_MEMBERS"),
            json!("FUTURE_FLAG"),
            json!(42),
        ]);
        assert!(context.allows(PermissionFlag::DataModel));
        assert!(context.allows(PermissionFlag::WorkspaceMembers));
        assert!(!context.allows(PermissionFlag::Roles));
    }

    #[test]
    fn current_user_permission_flags_are_read_from_the_workspace_context() {
        let context = PermissionContext::from_current_user(&json!({
            "currentUserWorkspace": {"permissionFlags": ["DATA_MODEL", "WORKSPACE_MEMBERS"]}
        }));
        assert!(context.allows(PermissionFlag::DataModel));
        assert!(context.allows(PermissionFlag::WorkspaceMembers));
        assert!(!context.allows(PermissionFlag::Roles));
        assert!(!PermissionContext::from_current_user(&json!({})).allows(PermissionFlag::Workspace));
    }

    #[test]
    fn current_user_object_permissions_include_all_record_and_row_level_grants() {
        let context = PermissionContext::from_current_user(&json!({
            "currentUserWorkspace": {
                "objectRecordsPermissions": [
                    {
                        "objectMetadataId": "all-access",
                        "canCreateAllRecords": true,
                        "canUpdateAllRecords": true,
                        "canDestroyAllRecords": true,
                        "rowLevelRecordsPermissions": []
                    },
                    {
                        "objectMetadataId": "row-access",
                        "canCreateAllRecords": false,
                        "canUpdateAllRecords": false,
                        "canDestroyAllRecords": false,
                        "rowLevelRecordsPermissions": [
                            {"canCreateRecords": true, "canUpdateRecords": true, "canDestroyRecords": false},
                            {"canCreateRecords": false, "canUpdateRecords": false, "canDestroyRecords": true}
                        ]
                    },
                    {
                        "objectMetadataId": "read-only",
                        "canCreateAllRecords": false,
                        "canUpdateAllRecords": false,
                        "canDestroyAllRecords": false,
                        "rowLevelRecordsPermissions": []
                    }
                ]
            }
        }));

        assert_eq!(
            context.object_record_access("all-access"),
            Some(&ObjectRecordAccess {
                can_create: true,
                can_update: true,
                can_destroy: true
            })
        );
        assert_eq!(
            context.object_record_access("row-access"),
            Some(&ObjectRecordAccess {
                can_create: true,
                can_update: true,
                can_destroy: true
            })
        );
        assert_eq!(
            context.object_record_access("read-only"),
            Some(&ObjectRecordAccess::default())
        );
        assert!(context.allows_create_object_records("all-access"));
        assert!(context.allows_create_object_records("row-access"));
        assert!(!context.allows_create_object_records("read-only"));
        assert!(!context.allows_create_object_records("unknown-object"));
    }

    #[test]
    fn merge_permission_requires_object_update_destroy_and_every_record_action() {
        let context = PermissionContext::from_current_user(&json!({
            "currentUserWorkspace": {
                "objectRecordsPermissions": [{
                    "objectMetadataId": "person-object",
                    "canUpdateAllRecords": true,
                    "canDestroyAllRecords": true,
                    "rowLevelRecordsPermissions": []
                }]
            }
        }));
        let allowed = [
            RecordAccessPermissions {
                can_update: Some(true),
                can_delete: Some(true),
            },
            RecordAccessPermissions {
                can_update: Some(true),
                can_delete: Some(true),
            },
        ];

        assert!(context.allows_merge_records("person-object", &allowed));
        assert!(!context.allows_merge_records("company-object", &allowed));
        assert!(!context.allows_merge_records("person-object", &allowed[..1]));

        let update_denied = [
            allowed[0],
            RecordAccessPermissions {
                can_update: Some(false),
                can_delete: Some(true),
            },
        ];
        assert!(!context.allows_merge_records("person-object", &update_denied));

        let delete_denied = [
            allowed[0],
            RecordAccessPermissions {
                can_update: Some(true),
                can_delete: Some(false),
            },
        ];
        assert!(!context.allows_merge_records("person-object", &delete_denied));
        assert!(!context.allows_merge_records(
            "person-object",
            &[RecordAccessPermissions::default(), allowed[1]]
        ));
    }

    #[test]
    fn permission_flag_map_exposes_the_complete_context_shape() {
        let context = permissions(&["DATA_MODEL"]);
        let map = context.flag_map();
        assert_eq!(map.len(), PermissionFlag::ALL.len());
        assert_eq!(map.get("DATA_MODEL"), Some(&true));
        assert_eq!(map.get("ROLES"), Some(&false));
    }

    #[test]
    fn settings_rules_match_the_upstream_permission_vocabulary() {
        let cases = [
            (SettingsSection::DataModel, PermissionFlag::DataModel),
            (SettingsSection::Members, PermissionFlag::WorkspaceMembers),
            (SettingsSection::Roles, PermissionFlag::Roles),
            (
                SettingsSection::Developers,
                PermissionFlag::ApiKeysAndWebhooks,
            ),
            (SettingsSection::General, PermissionFlag::Workspace),
            (SettingsSection::Layout, PermissionFlag::Layouts),
            (SettingsSection::Apps, PermissionFlag::Applications),
            (SettingsSection::Ai, PermissionFlag::AiSettings),
        ];
        let config = ClientConfig::default();
        for (section, permission) in cases {
            let rule = section.access_rule().unwrap();
            assert_eq!(rule.permission, permission);
            assert!(!rule.allows(&PermissionContext::default(), &config));
            assert!(rule.allows(&permissions(&[rule.permission.as_str()]), &config));
        }
        assert!(!SettingsSection::Ai
            .access_rule()
            .unwrap()
            .allows(&permissions(&[PermissionFlag::Ai.as_str()]), &config));
        assert!(SettingsSection::Profile.access_rule().is_none());
        assert!(SettingsSection::Experience.access_rule().is_none());
        assert!(SettingsSection::Community.access_rule().is_none());
        assert!(SettingsSection::Communication.access_rule().is_none());
    }

    #[test]
    fn settings_nav_groups_follow_the_reference_sidebar_shape() {
        let user = [
            (SettingsSection::Profile, 0),
            (SettingsSection::Experience, 1),
        ];
        for (section, order) in user {
            assert_eq!(section.group(), SettingsGroup::User);
            assert_eq!(section.nav_order(), Some(order));
        }
        let workspace = [
            SettingsSection::General,
            SettingsSection::DataModel,
            SettingsSection::Layout,
            SettingsSection::Members,
            SettingsSection::Developers,
            SettingsSection::Apps,
            SettingsSection::Ai,
            SettingsSection::Communication,
        ];
        for (index, section) in workspace.iter().enumerate() {
            assert_eq!(section.group(), SettingsGroup::Workspace);
            assert_eq!(section.nav_order(), Some(index));
        }
        assert_eq!(SettingsSection::Community.group(), SettingsGroup::Other);
        assert_eq!(SettingsSection::Community.nav_order(), Some(0));
        assert_eq!(SettingsSection::Roles.group(), SettingsGroup::Other);
        assert_eq!(SettingsSection::Roles.nav_order(), None);
    }

    #[test]
    fn settings_nav_routes_match_the_reference_pathnames() {
        let routes = [
            (SettingsSection::Profile, "/settings/profile"),
            (SettingsSection::Experience, "/settings/experience"),
            (SettingsSection::General, "/settings/general"),
            (SettingsSection::DataModel, "/settings/objects"),
            (SettingsSection::Layout, "/settings/layout"),
            (SettingsSection::Members, "/settings/members"),
            (SettingsSection::Developers, "/settings/developers"),
            (SettingsSection::Apps, "/settings/applications"),
            (SettingsSection::Ai, "/settings/ai"),
            (SettingsSection::Communication, "/settings/communications"),
            (SettingsSection::Community, "/settings/community"),
        ];
        for (section, route) in routes {
            assert_eq!(section.route(), route);
            assert_eq!(section.as_str(), route.trim_start_matches("/settings/"));
        }
        assert_eq!(SettingsSection::Developers.label(), "Developers");
    }

    #[test]
    fn settings_rules_honor_an_explicit_feature_requirement() {
        let rule = SettingsAccessRule {
            permission: PermissionFlag::Workspace,
            required_feature: Some("IS_AI_CHAT_INBOX_ENABLED"),
        };
        let context = permissions(&["WORKSPACE"]);
        let enabled = ClientConfig {
            public_feature_flags: vec![json!({"key": "IS_AI_CHAT_INBOX_ENABLED"})],
            ..Default::default()
        };
        let disabled = ClientConfig::default();
        assert!(rule.allows(&context, &enabled));
        assert!(!rule.allows(&context, &disabled));
        assert!(!rule.allows(&PermissionContext::default(), &enabled));
    }

    #[test]
    fn command_menu_availability_uses_object_and_selection_context() {
        let global = CommandMenuItem {
            is_active: true,
            ..Default::default()
        };
        let object = CommandMenuItem {
            is_active: true,
            availability_type: CommandMenuAvailabilityType::GlobalObjectContext,
            availability_object_metadata_id: Some("person-id".to_string()),
            ..Default::default()
        };
        let selection = CommandMenuItem {
            is_active: true,
            availability_type: CommandMenuAvailabilityType::RecordSelection,
            ..Default::default()
        };
        let fallback = CommandMenuItem {
            is_active: true,
            availability_type: CommandMenuAvailabilityType::Fallback,
            ..Default::default()
        };
        let empty = CommandMenuContext::default();
        let person = CommandMenuContext {
            page_type: CommandMenuPageType::Index,
            object_metadata_id: Some("person-id".to_string()),
            ..Default::default()
        };
        let selected = CommandMenuContext {
            page_type: CommandMenuPageType::Record,
            object_metadata_id: Some("person-id".to_string()),
            selected_record_ids: vec!["record-id".to_string()],
            ..Default::default()
        };
        assert!(empty.includes(&global));
        assert!(empty.includes(&fallback));
        assert!(!empty.includes(&object));
        assert!(person.includes(&object));
        assert!(person.includes(&fallback));
        assert!(selected.includes(&selection));
        assert!(!person.includes(&selection));
    }

    #[test]
    fn command_menu_filters_match_object_core_name_page_type_and_layout() {
        let item = CommandMenuItem {
            is_active: true,
            availability_type: CommandMenuAvailabilityType::GlobalObjectContext,
            availability_object_metadata_id: Some("workflow-id".to_string()),
            availability_core_object_name: Some("workflow".to_string()),
            page_layout_id: Some("layout-id".to_string()),
            ..Default::default()
        };
        let context = CommandMenuContext {
            page_type: CommandMenuPageType::Index,
            object_metadata_id: Some("workflow-id".to_string()),
            core_object_name: Some("workflow".to_string()),
            page_layout_id: Some("layout-id".to_string()),
            ..Default::default()
        };
        assert!(context.includes(&item));
        assert!(!CommandMenuContext {
            object_metadata_id: Some("other-id".to_string()),
            ..context.clone()
        }
        .includes(&item));
        assert!(!CommandMenuContext {
            core_object_name: Some("other".to_string()),
            ..context.clone()
        }
        .includes(&item));
        assert!(!CommandMenuContext {
            page_layout_id: Some("other-layout".to_string()),
            ..context.clone()
        }
        .includes(&item));
        assert!(!CommandMenuContext {
            page_type: CommandMenuPageType::Standalone,
            ..context
        }
        .includes(&item));
    }
}
