use front_core::access_context::PermissionContext;
use front_core::access_context::PermissionFlag;
use front_core::access_context::SettingsAccessRule;
use front_core::access_context::SettingsGroup;
use front_core::access_context::SettingsSection;
use front_core::client::BrowserGraphQLClient;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::client_config::ClientConfig;
use front_core::projection::ObjectMetadata;
use front_ui::components::avatar::Avatar;
use front_ui::components::avatar::AvatarSize;
use front_ui::icons::icon_def;
use front_ui::icons::object_icon;
use front_ui::icons::render_icon;
use front_ui::icons::Icon;
use front_ui::icons::IconStroke;
use front_ui::tokens::Scheme;
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_location;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen::JsValue;

use crate::app::read_storage;
use crate::app::remove_storage;
use crate::app::server_url;
use crate::app::system_prefers_dark;
use crate::app::write_storage;
use crate::app::AuthState;
use crate::app::WorkspaceAccess;
use crate::pages::NotFoundPage;
use crate::records::WorkspaceMetadata;

const CURRENT_USER_QUERY: &str = "query { currentUser { id email firstName lastName isEmailVerified locale userVars workspaceMember { id name { firstName lastName } userEmail colorScheme uiScale openRecordIn avatarUrl locale calendarStartDay timeZone dateFormat timeFormat numberFormat roles { id label } userId userWorkspaceId } currentUserWorkspace { permissionFlags objectRecordsPermissions { objectMetadataId canCreateAllRecords canUpdateAllRecords canDestroyAllRecords uneditableFields rowLevelRecordsPermissions { canCreateRecords canUpdateRecords canDestroyRecords uneditableFields } } } } }";
const CURRENT_USER_SESSIONS_QUERY: &str = "query CurrentUserSessions { currentUserSessions { id isImpersonating isCurrent userAgent ipAddress country region city lastActiveAt } }";
const WORKSPACE_MEMBERS_QUERY: &str = "query FindManyWorkspaceMembers($filter: WorkspaceMemberFilterInput, $orderBy: [WorkspaceMemberOrderByInput], $lastCursor: String, $limit: Int) { workspaceMembers(filter: $filter orderBy: $orderBy first: $limit after: $lastCursor) { edges { node { id name { firstName lastName } userEmail avatarUrl position } } pageInfo { hasNextPage } totalCount } }";
const ROLES_QUERY: &str = "query GetRoles { getRoles { id label isEditable canUpdateAllSettings applicationId workspaceMembers { id } } }";
const FRONT_COMPONENTS_QUERY: &str = "query { frontComponents { id } }";
const LAYOUT_NAVIGATION_MENU_ITEMS_QUERY: &str = "query { navigationMenuItems { id } }";
const LAYOUT_VIEWS_QUERY: &str = "query { getViews { id } }";
const LAYOUT_PAGE_LAYOUTS_QUERY: &str = "query { getPageLayouts { id } }";
const THEME_STORAGE_KEY: &str = "nudge.theme";

fn parse_settings_section(rest: &str) -> Option<SettingsSection> {
    let leaf = rest.trim_matches('/').split('/').next().unwrap_or_default();
    SettingsSection::ALL
        .into_iter()
        .find(|section| section.as_str() == leaf)
}

fn section_allowed(
    section: SettingsSection,
    permissions: Option<&PermissionContext>,
    config: &ClientConfig,
) -> bool {
    section
        .access_rule()
        .is_none_or(|rule: SettingsAccessRule| {
            permissions.is_some_and(|permissions| rule.allows(permissions, config))
        })
}

fn allowed_settings_sections(
    permissions: Option<&PermissionContext>,
    config: &ClientConfig,
) -> Vec<SettingsSection> {
    SettingsSection::ALL
        .into_iter()
        .filter(|section| section_allowed(*section, permissions, config))
        .collect()
}

fn settings_nav_groups(
    permissions: Option<&PermissionContext>,
    config: &ClientConfig,
) -> Vec<(SettingsGroup, Vec<SettingsSection>)> {
    let visible = allowed_settings_sections(permissions, config);
    SettingsGroup::ALL
        .into_iter()
        .filter_map(|group| {
            let mut entries: Vec<(usize, SettingsSection)> = visible
                .iter()
                .copied()
                .filter(|section| section.group() == group)
                .filter_map(|section| section.nav_order().map(|order| (order, section)))
                .collect();
            entries.sort_by_key(|(order, _)| *order);
            let sections: Vec<SettingsSection> =
                entries.into_iter().map(|(_, section)| section).collect();
            (!sections.is_empty()).then_some((group, sections))
        })
        .collect()
}

fn settings_nav_icon(section: SettingsSection) -> AnyView {
    view! { <Icon name=section.nav_icon() size=16 /> }.into_any()
}

fn resolve_settings_section(
    rest: &str,
    permissions: Option<&PermissionContext>,
    config: &ClientConfig,
) -> Option<SettingsSection> {
    if rest.trim_matches('/').is_empty() {
        return allowed_settings_sections(permissions, config)
            .first()
            .copied();
    }
    parse_settings_section(rest).filter(|section| section_allowed(*section, permissions, config))
}

fn settings_crumb(
    section: SettingsSection,
    permissions: Option<&PermissionContext>,
    config: &ClientConfig,
) -> Option<(&'static str, &'static str)> {
    let group = section.group();
    allowed_settings_sections(permissions, config)
        .into_iter()
        .filter(|item| item.group() == group)
        .filter_map(|item| item.nav_order().map(|order| (order, item)))
        .min_by_key(|(order, _)| *order)
        .map(|(_, item)| (group.label(), item.route()))
}

async fn load_current_user(token: &str) -> Result<(Value, PermissionContext), String> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            CURRENT_USER_QUERY,
            RequestOptions::new(Endpoint::Metadata).bearer_token(token),
        )
        .await
        .map_err(|error| error.to_string())?;
    let user = crate::auth::current_user_from_response(&response)?;
    let permissions = PermissionContext::from_current_user(&user);
    Ok((user, permissions))
}

async fn load_current_user_sessions(token: &str) -> Vec<Value> {
    let Ok(response) = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            CURRENT_USER_SESSIONS_QUERY,
            RequestOptions::new(Endpoint::Metadata).bearer_token(token),
        )
        .await
    else {
        return Vec::new();
    };
    response
        .get("currentUserSessions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

async fn load_workspace_members(token: &str) -> Vec<Value> {
    let variables = serde_json::json!({
        "filter": {},
        "orderBy": [],
        "lastCursor": Value::Null,
        "limit": 150,
    });
    let Ok(response) = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            WORKSPACE_MEMBERS_QUERY,
            RequestOptions::new(Endpoint::Core)
                .variables(variables)
                .bearer_token(token),
        )
        .await
    else {
        return Vec::new();
    };
    let mut members = response
        .get("workspaceMembers")
        .and_then(|connection| connection.get("edges"))
        .and_then(Value::as_array)
        .map(|edges| {
            edges
                .iter()
                .filter_map(|edge| edge.get("node"))
                .cloned()
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    members.sort_by_key(|node| {
        (
            node.get("position")
                .and_then(Value::as_i64)
                .unwrap_or(i64::MAX),
            node.get("userEmail")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        )
    });
    members
}

async fn load_roles(token: &str) -> Vec<Value> {
    let Ok(response) = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            ROLES_QUERY,
            RequestOptions::new(Endpoint::Metadata).bearer_token(token),
        )
        .await
    else {
        return Vec::new();
    };
    response
        .get("getRoles")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn member_display_name(member: &Value) -> String {
    let name = member.get("name");
    let first = name
        .and_then(|name| name.get("firstName"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    let last = name
        .and_then(|name| name.get("lastName"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    [first, last]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum MembersTab {
    Team,
    Invite,
    Roles,
}

impl MembersTab {
    fn label(self) -> &'static str {
        match self {
            MembersTab::Team => "Team",
            MembersTab::Invite => "Invite",
            MembersTab::Roles => "Roles",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            MembersTab::Team => "users",
            MembersTab::Invite => "mail",
            MembersTab::Roles => "lock",
        }
    }
}

const MEMBERS_TABS: [MembersTab; 3] = [MembersTab::Team, MembersTab::Invite, MembersTab::Roles];

#[component]
pub fn SettingsPage() -> impl IntoView {
    let params = use_params_map();
    let location = use_location();
    let navigate = use_navigate();
    let navigate_for_effect = navigate.clone();
    let auth = expect_context::<AuthState>();
    let access = expect_context::<WorkspaceAccess>();
    let permissions = RwSignal::new(None::<PermissionContext>);
    let user = RwSignal::new(None::<Value>);
    let loading = RwSignal::new(true);
    let error = RwSignal::new(None::<String>);
    let generation = RwSignal::new(0_u32);
    let members_tab = RwSignal::new(MembersTab::Team);
    let access_for_load = access.clone();

    Effect::new(move |_| {
        generation.set(generation.get_untracked() + 1);
        let current_generation = generation.get_untracked();
        let Some(token) = auth.token.get() else {
            permissions.set(None);
            user.set(None);
            error.set(Some(String::from("Authentication required")));
            loading.set(false);
            return;
        };
        permissions.set(None);
        user.set(None);
        error.set(None);
        loading.set(true);
        let access = access_for_load.clone();
        crate::app::spawn_scoped(async move {
            let result = load_current_user(&token).await;
            if generation.get_untracked() != current_generation {
                return;
            }
            match result {
                Ok((found_user, found_permissions)) => {
                    access.permissions.set(found_permissions.clone());
                    user.set(Some(found_user));
                    permissions.set(Some(found_permissions));
                }
                Err(message) => error.set(Some(message)),
            }
            loading.set(false);
        });
    });

    Effect::new(move |_| {
        if loading.get() {
            return;
        }
        let rest = params.get().get("rest").unwrap_or_default();
        let config = access.config.get();
        let Some(resolved) = resolve_settings_section(&rest, permissions.get().as_ref(), &config)
        else {
            return;
        };
        if parse_settings_section(&rest) != Some(resolved) {
            navigate_for_effect(resolved.route(), Default::default());
        }
    });

    Effect::new(move |_| {
        let rest = params.get().get("rest").unwrap_or_default();
        match parse_settings_section(&rest) {
            Some(SettingsSection::Roles) => members_tab.set(MembersTab::Roles),
            Some(SettingsSection::Members) => members_tab.set(MembersTab::Team),
            _ => {}
        }
    });

    let current_section = move || {
        let rest = params.get().get("rest").unwrap_or_default();
        let config = access.config.get();
        resolve_settings_section(&rest, permissions.get().as_ref(), &config)
    };

    let unresolvable_leaf = move || {
        let rest = params.get().get("rest").unwrap_or_default();
        if rest.trim_matches('/').is_empty() {
            return false;
        }
        let config = access.config.get();
        resolve_settings_section(&rest, permissions.get().as_ref(), &config).is_none()
    };

    let auth_state = expect_context::<AuthState>();
    let navigate_for_signout = navigate.clone();
    let sign_out = move |_: web_sys::MouseEvent| {
        auth_state.sign_out();
        navigate_for_signout("/welcome", Default::default());
    };

    view! {
        <div class="settings-page" data-page-surface="main">
            <nav class="settings-nav" aria-label="Settings">
                {move || {
                    let groups = settings_nav_groups(permissions.get().as_ref(), &access.config.get());
                    groups
                        .into_iter()
                        .map(|(group, sections)| {
                            let items = sections
                                .into_iter()
                                .map(|section| {
                                    view! {
                                        <A attr:class="settings-nav-item" href=section.route() exact=true>
                                            {settings_nav_icon(section)}
                                            <span class="settings-nav-item-label">{section.label()}</span>
                                        </A>
                                    }
                                })
                                .collect_view();
                            let footer = (group == SettingsGroup::Other).then(|| {
                                let sign_out = sign_out.clone();
                                view! {
                                    <a
                                        class="settings-nav-item"
                                        href="https://docs.nudgecrm.com"
                                        target="_blank"
                                        rel="noreferrer"
                                    >
                                        "Documentation"
                                    </a>
                                    <button class="settings-nav-item settings-nav-logout" on:click=sign_out>"Logout"</button>
                                }
                            });
                            view! {
                                <div class="settings-nav-group">
                                    <div class="settings-nav-group-label">{group.label()}</div>
                                    {items}
                                    {footer}
                                </div>
                            }
                        })
                        .collect_view()
                }}
            </nav>
            <section class="settings-content">
                {move || {
                    let section = current_section()?;
                    let permissions = permissions.get();
                    let config = access.config.get();
                    let crumb = settings_crumb(section, permissions.as_ref(), &config);
                    Some(view! {
                        <header class="settings-page-header">
                            <nav class="settings-breadcrumb" aria-label="Breadcrumb">
                                {crumb.map(|(label, route)| {
                                    view! {
                                        <A href=route>{label}</A>
                                        <span class="settings-breadcrumb-separator">"/"</span>
                                    }
                                })}
                                <span class="settings-breadcrumb-current">{leaf_crumb(section)}</span>
                            </nav>
                            <h1 class="settings-page-title">{leaf_title(section)}</h1>
                            {leaf_action(section).map(|action| view! {
                                <button class="t-button settings-page-action" type="button">
                                    <span class="t-button-label">{action}</span>
                                </button>
                            })}
                        </header>
                        {(section == SettingsSection::Developers).then(|| view! { <DevelopersTabs /> })}
                        {matches!(section, SettingsSection::Members | SettingsSection::Roles)
                            .then(|| view! { <MembersTabs tab=members_tab /> })}
                        {(section == SettingsSection::Apps)
                            .then(|| view! {
                                <LeafTabs
                                    tabs=&APP_TABS
                                    overflow=APP_TAB_OVERFLOW
                                    active=leaf_tab_index(
                                        &params.get().get("rest").unwrap_or_default(),
                                        &APP_TABS,
                                    )
                                />
                            })}
                        {(section == SettingsSection::Ai)
                            .then(|| view! {
                                <LeafTabs
                                    tabs=&AI_TABS
                                    overflow=AI_TAB_OVERFLOW
                                    active=hash_tab_index(&location.hash.get(), &AI_TABS)
                                />
                            })}
                        {(section == SettingsSection::Communication)
                            .then(|| view! {
                                <LeafTabs
                                    tabs=&COMMUNICATION_TABS
                                    overflow=COMMUNICATION_TAB_OVERFLOW
                                    active=leaf_tab_index(
                                        &params.get().get("rest").unwrap_or_default(),
                                        &COMMUNICATION_TABS,
                                    )
                                />
                            })}
                    })
                }}
                <div class="settings-leaf">
                    {move || error.get().map(|message| view! {
                        <div class="record-error" role="alert">
                            {format!("Unable to load settings access: {message}")}
                        </div>
                    })}
                    {move || {
                        if current_section() == Some(SettingsSection::Experience) {
                            view! { <ExperienceSettings user=user /> }.into_any()
                        } else if loading.get() {
                            view! {
                                <div class="record-loading" role="status">"Loading settings..."</div>
                            }.into_any()
                        } else if let Some(section) = current_section() {
                            match section {
                                SettingsSection::Profile => {
                                    view! { <ProfileSettings user=user /> }.into_any()
                                }
                                SettingsSection::DataModel => DataModelSettings().into_any(),
                                SettingsSection::Experience => {
                                    view! { <ExperienceSettings user=user /> }.into_any()
                                }
                                SettingsSection::Community => CommunitySettings().into_any(),
                                SettingsSection::Developers => DevelopersSettings().into_any(),
                                SettingsSection::Members | SettingsSection::Roles => {
                                    view! { <MembersSettings tab=members_tab /> }.into_any()
                                }
                                SettingsSection::Layout => LayoutSettings().into_any(),
                                SettingsSection::Apps => ApplicationsSettings().into_any(),
                                SettingsSection::Ai => AiSettings().into_any(),
                                SettingsSection::Communication => {
                                    CommunicationsSettings().into_any()
                                }
                                _ => view! { <UnavailableSettings /> }.into_any(),
                            }
                        } else if unresolvable_leaf() {
                            NotFoundPage().into_any()
                        } else {
                            view! {
                                <div class="record-loading" role="status">"Opening settings..."</div>
                            }.into_any()
                        }
                    }}
                </div>
            </section>
        </div>
    }
}

fn profile_field(user: &Value, key: &str) -> String {
    user[key]
        .as_str()
        .filter(|value| !value.is_empty())
        .unwrap_or_default()
        .to_string()
}

const DEVICE_BROWSERS: [(&str, &[&str]); 6] = [
    ("Edge", &["Edg/", "EdgA/", "EdgiOS/"]),
    ("Opera", &["OPR/", "Opera/"]),
    ("Samsung Internet", &["SamsungBrowser/"]),
    ("Firefox", &["Firefox/", "FxiOS/"]),
    ("Chrome", &["Chrome/", "CriOS/"]),
    ("Safari", &["Safari/"]),
];

const DEVICE_OPERATING_SYSTEMS: [(&str, &[&str]); 6] = [
    ("Android", &["Android"]),
    ("iOS", &["iPhone", "iPad", "iPod"]),
    ("Windows", &["Windows"]),
    ("macOS", &["Mac OS X", "Macintosh"]),
    ("Chrome OS", &["CrOS"]),
    ("Linux", &["Linux"]),
];

fn matched_device_label(
    catalog: &'static [(&'static str, &'static [&'static str])],
    user_agent: &str,
) -> Option<&'static str> {
    catalog
        .iter()
        .find(|(_, needles)| needles.iter().any(|needle| user_agent.contains(needle)))
        .map(|(label, _)| *label)
}

fn device_session_label(user_agent: &str) -> String {
    match (
        matched_device_label(&DEVICE_BROWSERS, user_agent),
        matched_device_label(&DEVICE_OPERATING_SYSTEMS, user_agent),
    ) {
        (Some(browser), Some(operating_system)) => {
            format!("{browser} on {operating_system}")
        }
        (Some(browser), None) => browser.to_string(),
        (None, Some(operating_system)) => operating_system.to_string(),
        (None, None) => String::from("Unknown device"),
    }
}

fn device_session_relative(seconds_since_active: i64) -> String {
    let seconds = seconds_since_active.max(0);
    if seconds < 30 {
        return String::from("now");
    }
    if seconds < 45 {
        return String::from("half a minute ago");
    }
    let minutes = ((seconds + 30) / 60).max(1);
    if minutes < 45 {
        return format!("{minutes} minute{} ago", plural_suffix(minutes));
    }
    let hours = (minutes + 30) / 60;
    if hours < 24 {
        return format!("about {hours} hour{} ago", plural_suffix(hours));
    }
    let days = (hours + 12) / 24;
    if days < 30 {
        return format!("{days} day{} ago", plural_suffix(days));
    }
    let months = (days + 15) / 30;
    if months < 12 {
        return format!("about {months} month{} ago", plural_suffix(months));
    }
    let years = (days + 182) / 365;
    format!("about {years} year{} ago", plural_suffix(years))
}

fn plural_suffix(count: i64) -> &'static str {
    if count == 1 {
        ""
    } else {
        "s"
    }
}

fn device_session_location(place: &str, country: &str) -> String {
    match (place.is_empty(), country.is_empty()) {
        (true, true) => String::new(),
        (true, false) => country.to_string(),
        (false, true) => place.to_string(),
        (false, false) => format!("{place}, {country}"),
    }
}

fn device_session_description(relative: &str, location: &str, ip_address: &str) -> String {
    let head = format!("Last active {relative}");
    let details = [location, ip_address]
        .into_iter()
        .filter(|detail| !detail.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if details.is_empty() {
        head
    } else {
        join_option(&head, &details)
    }
}

fn session_field_text(session: &Value, key: &str) -> String {
    session
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn session_field_flag(session: &Value, key: &str) -> bool {
    session.get(key).and_then(Value::as_bool).unwrap_or(false)
}

fn session_seconds_since_active(session: &Value, now_millis: i64) -> i64 {
    let last_active = session.get("lastActiveAt").and_then(Value::as_str);
    let Some(timestamp) = last_active else {
        return 0;
    };
    let parsed = chrono::DateTime::parse_from_rfc3339(timestamp)
        .map(|timestamp| timestamp.timestamp_millis())
        .or_else(|_| {
            chrono::NaiveDateTime::parse_from_str(timestamp, "%Y-%m-%dT%H:%M:%S")
                .map(|timestamp| timestamp.and_utc().timestamp_millis())
        });
    match parsed {
        Ok(millis) => ((now_millis - millis) / 1000).max(0),
        Err(_) => 0,
    }
}

fn has_other_device_sessions(sessions: &[Value]) -> bool {
    sessions
        .iter()
        .any(|session| session_field_flag(session, "isCurrent"))
        && sessions
            .iter()
            .any(|session| !session_field_flag(session, "isCurrent"))
}

#[component]
fn ProfileSection(
    title: &'static str,
    #[prop(optional)] description: Option<&'static str>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <section class="settings-section">
            <div class="settings-section-header">
                <h2 class="settings-section-title">{title}</h2>
                {description.map(|text| view! { <p class="settings-section-description">{text}</p> })}
            </div>
            {children.map(|child| child())}
        </section>
    }
}

fn region_name(code: &str, locale: &str) -> String {
    if code.is_empty() {
        return String::new();
    }
    let tag = if locale.is_empty() {
        String::from("en")
    } else {
        locale.replace('_', "-")
    };
    let locale = JsValue::from_str(&tag);
    let formatter = construct(
        "Intl",
        "DisplayNames",
        &[
            js_sys::Array::of(std::slice::from_ref(&locale)).into(),
            js_options(&[("type", JsValue::from_str("region"))]),
        ],
    );
    formatter
        .as_ref()
        .and_then(|formatter| call_method(formatter, "of", Some(JsValue::from_str(code))))
        .and_then(|value| value.as_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| code.to_string())
}

#[component]
fn DeviceSessionRow(
    session: Value,
    locale: String,
    now_millis: i64,
    #[prop(optional)] last: bool,
) -> impl IntoView {
    let city = session_field_text(&session, "city");
    let place = if city.is_empty() {
        session_field_text(&session, "region")
    } else {
        city
    };
    let location = device_session_location(
        &place,
        &region_name(&session_field_text(&session, "country"), &locale),
    );
    let relative = device_session_relative(session_seconds_since_active(&session, now_millis));
    let label = device_session_label(&session_field_text(&session, "userAgent"));
    let description = device_session_description(
        &relative,
        &location,
        &session_field_text(&session, "ipAddress"),
    );
    let is_current = session_field_flag(&session, "isCurrent");
    let is_impersonating = session_field_flag(&session, "isImpersonating");
    view! {
        <div class="device-session-row" data-divider=(!last).then_some("true")>
            <Icon name="device-desktop" size=16 />
            <div class="device-session-content">
                <span class="device-session-label">{label}</span>
                <span class="device-session-description">{description}</span>
            </div>
            <div class="device-session-control">
                {is_impersonating.then(|| {
                    view! {
                        <span class="device-session-status device-session-status-orange">
                            <span class="device-session-status-content">"Impersonation"</span>
                        </span>
                    }
                })}
                {is_current.then(|| {
                    view! {
                        <span class="device-session-status device-session-status-turquoise">
                            <span class="device-session-status-content">"This device"</span>
                        </span>
                    }
                })}
                {(!is_current).then(|| {
                    view! {
                        <button
                            class="device-session-menu"
                            type="button"
                            aria-label="More options"
                        >
                            <Icon name="dots-vertical" size=14 />
                        </button>
                    }
                })}
            </div>
        </div>
    }
}

#[component]
fn DeviceSessionsCard(sessions: Vec<Value>, locale: String) -> impl IntoView {
    let now_millis = js_sys::Date::now() as i64;
    let show_logout = has_other_device_sessions(&sessions);
    let total = sessions.len();
    view! {
        <div class="device-sessions">
            <div class="device-sessions-card">
                {sessions
                    .into_iter()
                    .enumerate()
                    .map(|(index, session)| {
                        let locale = locale.clone();
                        view! {
                            <DeviceSessionRow
                                session=session
                                locale=locale
                                now_millis=now_millis
                                last=index + 1 == total
                            />
                        }
                    })
                    .collect_view()}
            </div>
            {show_logout.then(|| {
                view! {
                    <div class="device-sessions-actions">
                        <button class="t-button" type="button">
                            <Icon name="logout" size=16 />
                            <span class="t-button-label">"Log out all other devices"</span>
                        </button>
                    </div>
                }
            })}
        </div>
    }
}

#[component]
fn ProfileSettings(user: RwSignal<Option<Value>>) -> impl IntoView {
    let token = expect_context::<AuthState>().token;
    let sessions = RwSignal::new(Vec::<Value>::new());
    Effect::new(move |_| {
        let Some(token) = token.get() else {
            return;
        };
        crate::app::spawn_scoped(async move {
            sessions.set(load_current_user_sessions(&token).await);
        });
    });
    view! {
        {move || match user.get() {
            Some(user) => {
                let first_name = profile_field(&user, "firstName");
                let last_name = profile_field(&user, "lastName");
                let email = profile_field(&user, "email");
                let locale = profile_field(&user, "locale");
                view! {
                <>
                    <ProfileSection title="Picture">
                        <div class="profile-picture">
                            <button
                                class="profile-picture-preview"
                                type="button"
                                aria-label="Upload"
                            >
                                <Icon name="photo-plus" size=24 />
                            </button>
                            <div class="profile-picture-content">
                                <div class="profile-picture-actions">
                                    <button class="t-button" type="button">
                                        <Icon name="upload" size=16 />
                                        <span class="t-button-label">"Upload"</span>
                                    </button>
                                    <button class="t-button" type="button">
                                        <Icon name="trash" size=16 />
                                        <span class="t-button-label">"Remove"</span>
                                    </button>
                                </div>
                                <p class="profile-helper">
                                    "We support your square PNGs, JPEGs and GIFs under 10MB"
                                </p>
                            </div>
                        </div>
                    </ProfileSection>
                    <ProfileSection title="Name" description="Your name as it will be displayed">
                        <div class="profile-field-row">
                            <label class="profile-field">
                                <span class="profile-field-label">"First Name"</span>
                                <input
                                    class="t-input"
                                    type="text"
                                    placeholder="Tim"
                                    value=first_name
                                />
                            </label>
                            <label class="profile-field">
                                <span class="profile-field-label">"Last Name"</span>
                                <input
                                    class="t-input"
                                    type="text"
                                    placeholder="Cook"
                                    value=last_name
                                />
                            </label>
                        </div>
                    </ProfileSection>
                    <ProfileSection title="Email" description="The email associated to your account">
                        <div class="profile-email-row">
                            <input
                                class="t-input"
                                type="email"
                                readonly=true
                                value=email
                            />
                            <button
                                class="t-button profile-icon-button"
                                type="button"
                                aria-label="Edit"
                            >
                                <Icon name="pencil" size=16 />
                            </button>
                        </div>
                    </ProfileSection>
                    <ProfileSection
                        title="Two Factor Authentication"
                        description="Enhances security by requiring a code along with your password"
                    >
                        <div class="settings-card-shell">
                            <A
                                attr:class="settings-card"
                                href="/settings/profile/two-factor-authentication/TOTP"
                            >
                                <span class="settings-card-icon"><Icon name="shield" size=24 /></span>
                                <span class="settings-card-title">"Authenticator App"</span>
                                <span class="settings-card-status settings-card-status-gray">
                                    "Deactivated"
                                </span>
                                <span class="settings-card-chevron">
                                    <Icon name="chevron-right" size=14 />
                                </span>
                            </A>
                        </div>
                    </ProfileSection>
                    <ProfileSection
                        title="Change Password"
                        description="Receive an email containing password update link"
                    >
                        <button class="t-button" type="button">
                            <span class="t-button-label">"Change Password"</span>
                        </button>
                    </ProfileSection>
                    <ProfileSection
                        title="Devices"
                        description="Devices with an active session on your account"
                    >
                        {move || {
                            let rows = sessions.get();
                            if rows.is_empty() {
                                return ().into_any();
                            }
                            view! {
                                <DeviceSessionsCard sessions=rows locale=locale.clone() />
                            }
                            .into_any()
                        }}
                    </ProfileSection>
                    <ProfileSection
                        title="Danger zone"
                        description="Delete account and all the associated data"
                    >
                        <div class="profile-danger-actions">
                            <button class="t-button t-button-danger" type="button">
                                <span class="t-button-label">"Delete account"</span>
                            </button>
                        </div>
                    </ProfileSection>
                </>
                }
                .into_any()
            }
            None => view! {
                <p class="settings-section-description">"Profile information is unavailable."</p>
            }
            .into_any(),
        }}
    }
}

const SYSTEM_SETTINGS_LABEL: &str = "System settings";
const PREVIEW_INSTANT_MS: f64 = 1_710_235_800_000.0;
const INTL_LOCALE: &str = "en-US";
const SPACE_SEPARATORS: [&str; 6] = [
    " ", "\u{00A0}", "\u{2007}", "\u{2009}", "\u{202F}", "\u{205F}",
];
const APOSTROPHE_SEPARATORS: [&str; 3] = ["'", "\u{02B9}", "\u{2019}"];
const MONTH_ABBREVIATIONS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AppearanceMode {
    Light,
    Dark,
    System,
}

impl AppearanceMode {
    fn value(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System settings",
        }
    }

    fn storage_value(self) -> Option<&'static str> {
        match self {
            Self::Light => Some("light"),
            Self::Dark => Some("dark"),
            Self::System => None,
        }
    }
}

const APPEARANCE_MODES: [AppearanceMode; 3] = [
    AppearanceMode::Light,
    AppearanceMode::Dark,
    AppearanceMode::System,
];

const RECORD_OPEN_TARGETS: [(&str, &str, &str, &str); 2] = [
    (
        "SIDE_PANEL",
        "Side panel",
        "Open records alongside the current page",
        "side",
    ),
    (
        "RECORD_PAGE",
        "Full page",
        "Open records on a dedicated page",
        "full",
    ),
];

const SALESFARCE_VALUE: &str = "Salesfarce";
const SALESFARCE_BADGE: &str = "Enterprise only";

fn appearance_segments(mode: AppearanceMode) -> &'static [&'static str] {
    match mode {
        AppearanceMode::Light => &["light"],
        AppearanceMode::Dark => &["dark"],
        AppearanceMode::System => &["light", "dark"],
    }
}

fn resolve_appearance_mode(stored: Option<&str>) -> AppearanceMode {
    match stored {
        Some("dark") => AppearanceMode::Dark,
        Some("light") => AppearanceMode::Light,
        _ => AppearanceMode::System,
    }
}

fn join_option(label: &str, contextual: &str) -> String {
    if contextual.is_empty() {
        label.to_string()
    } else {
        format!("{label} · {contextual}")
    }
}

fn is_system_setting(value: &str) -> bool {
    value.is_empty() || value.eq_ignore_ascii_case("system")
}

fn last_iana_segment(zone: &str) -> Option<String> {
    if zone.contains('/') {
        zone.rsplit('/').next().map(|city| city.replace('_', " "))
    } else {
        None
    }
}

fn gmt_offset_label(raw: &str) -> String {
    let body = raw.trim().trim_start_matches('(').trim_end_matches(')');
    let body = body.strip_prefix("GMT").unwrap_or("GMT+00:00");
    if body.is_empty() {
        return "(GMT+00:00)".to_string();
    }
    let (sign, digits) = match body.chars().next() {
        Some('-') => ('-', &body[1..]),
        Some('+') => ('+', &body[1..]),
        _ => ('+', body),
    };
    let mut parts = digits.split(':');
    let hours = parts
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    let minutes = parts
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    format!("(GMT{sign}{hours:02}:{minutes:02})")
}

fn zone_option_label(offset: &str, name: &str, zone: &str) -> String {
    if name.is_empty() {
        return offset.to_string();
    }
    match last_iana_segment(zone) {
        Some(city) if !city.is_empty() && !name.contains(city.as_str()) => {
            format!("{offset} {name} - {city}")
        }
        _ => format!("{offset} {name}"),
    }
}

fn month_abbreviation(month: u32) -> &'static str {
    MONTH_ABBREVIATIONS
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("Jan")
}

fn date_example(format: &str, month: u32, day: u32, year: u32) -> String {
    let name = month_abbreviation(month);
    match format {
        "DAY_FIRST" => format!("{day} {name}, {year}"),
        "YEAR_FIRST" => format!("{year} {name} {day}"),
        _ => format!("{name} {day}, {year}"),
    }
}

fn time_example(hour: u32, minute: u32, hour12: bool) -> String {
    if !hour12 {
        return format!("{hour:02}:{minute:02}");
    }
    let suffix = if hour < 12 { "AM" } else { "PM" };
    let display = match hour % 12 {
        0 => 12,
        value => value,
    };
    format!("{display}:{minute:02} {suffix}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NumberFormatKind {
    CommasAndDot,
    SpacesAndComma,
    DotsAndComma,
    ApostropheAndDot,
}

impl NumberFormatKind {
    fn from_separators(group: &str, decimal: &str) -> Self {
        if group == "." && decimal == "," {
            Self::DotsAndComma
        } else if SPACE_SEPARATORS.contains(&group) && decimal == "," {
            Self::SpacesAndComma
        } else if APOSTROPHE_SEPARATORS.contains(&group) && decimal == "." {
            Self::ApostropheAndDot
        } else {
            Self::CommasAndDot
        }
    }

    fn from_wire(value: &str) -> Option<Self> {
        match value {
            "COMMAS_AND_DOT" => Some(Self::CommasAndDot),
            "SPACES_AND_COMMA" => Some(Self::SpacesAndComma),
            "DOTS_AND_COMMA" => Some(Self::DotsAndComma),
            "APOSTROPHE_AND_DOT" => Some(Self::ApostropheAndDot),
            _ => None,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::CommasAndDot => "Commas and dot",
            Self::SpacesAndComma => "Spaces and comma",
            Self::DotsAndComma => "Dots and comma",
            Self::ApostropheAndDot => "Apostrophe and dot",
        }
    }

    fn separators(self) -> (&'static str, &'static str) {
        match self {
            Self::CommasAndDot => (",", "."),
            Self::SpacesAndComma => (" ", ","),
            Self::DotsAndComma => (".", ","),
            Self::ApostropheAndDot => ("'", "."),
        }
    }

    fn example(self) -> String {
        let (group, decimal) = self.separators();
        format!("1{group}234{decimal}56")
    }
}

fn calendar_day_name(first_day: u32) -> &'static str {
    match first_day {
        1 => "Monday",
        6 => "Saturday",
        _ => "Sunday",
    }
}

fn calendar_wire_day(value: &Value) -> Option<&'static str> {
    match value {
        Value::Number(day) => match day.as_u64() {
            Some(0) => Some("Sunday"),
            Some(1) => Some("Monday"),
            Some(6) => Some("Saturday"),
            _ => None,
        },
        Value::String(day) => match day.as_str() {
            "SUNDAY" => Some("Sunday"),
            "MONDAY" => Some("Monday"),
            "SATURDAY" => Some("Saturday"),
            _ => None,
        },
        _ => None,
    }
}

fn ui_scale_option(value: &str) -> (&'static str, &'static str) {
    match value {
        "Smaller" => ("Smaller", "90%"),
        "Large" => ("Large", "110%"),
        "Larger" => ("Larger", "120%"),
        _ => ("Default", "100%"),
    }
}

#[derive(Clone, Default)]
struct ZoneSnapshot {
    offset: String,
    name: String,
    month: u32,
    day: u32,
    year: u32,
    hour: u32,
    minute: u32,
}

impl ZoneSnapshot {
    fn label(&self, zone: &str) -> String {
        zone_option_label(&self.offset, &self.name, zone)
    }
}

#[derive(Clone)]
struct SystemPreferences {
    zone: String,
    snapshot: ZoneSnapshot,
    hour12: bool,
    date_format: &'static str,
    number_format: NumberFormatKind,
    calendar_start_day: &'static str,
}

fn time_zone_text(stored: &str, preview: &SystemPreferences) -> String {
    let label = preview.snapshot.label(&preview.zone);
    if is_system_setting(stored) {
        join_option(SYSTEM_SETTINGS_LABEL, &label)
    } else {
        label
    }
}

fn date_format_text(stored: &str, preview: &SystemPreferences) -> String {
    let example = date_example(
        if is_system_setting(stored) {
            preview.date_format
        } else {
            stored
        },
        preview.snapshot.month,
        preview.snapshot.day,
        preview.snapshot.year,
    );
    if is_system_setting(stored) {
        join_option(SYSTEM_SETTINGS_LABEL, &example)
    } else {
        example
    }
}

fn time_format_text(stored: &str, preview: &SystemPreferences) -> String {
    let hour12 = match stored {
        "HOUR_12" => true,
        "HOUR_24" => false,
        _ => preview.hour12,
    };
    let example = time_example(preview.snapshot.hour, preview.snapshot.minute, hour12);
    match stored {
        "HOUR_12" => join_option("12h", &example),
        "HOUR_24" => join_option("24h", &example),
        _ => join_option(SYSTEM_SETTINGS_LABEL, &example),
    }
}

fn number_format_text(stored: &str, preview: &SystemPreferences) -> String {
    match NumberFormatKind::from_wire(stored) {
        Some(kind) => join_option(kind.label(), &kind.example()),
        None => join_option(SYSTEM_SETTINGS_LABEL, &preview.number_format.example()),
    }
}

fn calendar_start_day_text(stored: &Value, preview: &SystemPreferences) -> String {
    match calendar_wire_day(stored) {
        Some(day) => day.to_string(),
        None => join_option(SYSTEM_SETTINGS_LABEL, preview.calendar_start_day),
    }
}

fn browser_locale() -> String {
    js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("navigator"))
        .ok()
        .and_then(|navigator| {
            js_sys::Reflect::get(&navigator, &JsValue::from_str("language"))
                .ok()
                .and_then(|value| value.as_string())
        })
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| INTL_LOCALE.to_string())
}

fn language_text(stored: &str) -> String {
    let code = if stored.is_empty() {
        "en".to_string()
    } else {
        stored.replace('_', "-")
    };
    let locale = JsValue::from_str(&code);
    let display_names = construct(
        "Intl",
        "DisplayNames",
        &[
            js_sys::Array::of(std::slice::from_ref(&locale)).into(),
            js_options(&[("type", JsValue::from_str("language"))]),
        ],
    );
    let label = display_names
        .as_ref()
        .and_then(|formatter| {
            let method = js_sys::Reflect::get(formatter, &JsValue::from_str("of"))
                .ok()?
                .dyn_into::<js_sys::Function>()
                .ok()?;
            method
                .call1(formatter, &locale)
                .ok()?
                .as_string()
                .filter(|value| !value.is_empty())
        })
        .unwrap_or_else(|| code.clone());
    let mut characters = label.chars();
    let capitalized: String = match characters.next() {
        Some(first) => first.to_uppercase().chain(characters).collect(),
        None => String::new(),
    };
    if capitalized.is_empty() {
        label
    } else {
        capitalized
    }
}

fn js_constructor(namespace: &str, name: &str) -> Option<js_sys::Function> {
    let namespace = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str(namespace)).ok()?;
    js_sys::Reflect::get(&namespace, &JsValue::from_str(name))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()
}

fn js_options(pairs: &[(&str, JsValue)]) -> JsValue {
    let object = js_sys::Object::new();
    for (key, value) in pairs {
        let _ = js_sys::Reflect::set(&object, &JsValue::from_str(key), value);
    }
    object.into()
}

fn construct(namespace: &str, name: &str, args: &[JsValue]) -> Option<js_sys::Object> {
    let constructor = js_constructor(namespace, name)?;
    let argv = js_sys::Array::new();
    for arg in args {
        argv.push(arg);
    }
    js_sys::Reflect::construct(&constructor, &argv)
        .ok()?
        .dyn_into::<js_sys::Object>()
        .ok()
}

fn call_method(target: &js_sys::Object, name: &str, argument: Option<JsValue>) -> Option<JsValue> {
    let function = js_sys::Reflect::get(target, &JsValue::from_str(name))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    match argument {
        Some(argument) => function.call1(target, &argument).ok(),
        None => function.call0(target).ok(),
    }
}

fn part_text(parts: &js_sys::Array, kind: &str) -> Option<String> {
    for part in parts.iter() {
        let part_type = js_sys::Reflect::get(&part, &JsValue::from_str("type"))
            .ok()?
            .as_string()?;
        if part_type == kind {
            return js_sys::Reflect::get(&part, &JsValue::from_str("value"))
                .ok()?
                .as_string();
        }
    }
    None
}

fn part_types(parts: &js_sys::Array) -> Vec<String> {
    parts
        .iter()
        .filter_map(|part| {
            js_sys::Reflect::get(&part, &JsValue::from_str("type"))
                .ok()?
                .as_string()
        })
        .collect()
}

fn timestamp_parts(zone: &str, name: Option<&str>) -> Option<js_sys::Array> {
    let instant = js_sys::Date::new(&JsValue::from(PREVIEW_INSTANT_MS));
    let options = [
        ("year", JsValue::from_str("numeric")),
        ("month", JsValue::from_str("numeric")),
        ("day", JsValue::from_str("numeric")),
        ("hour", JsValue::from_str("2-digit")),
        ("minute", JsValue::from_str("2-digit")),
        ("hourCycle", JsValue::from_str("h23")),
        ("timeZone", JsValue::from_str(zone)),
        (
            "timeZoneName",
            JsValue::from_str(name.unwrap_or("longOffset")),
        ),
    ];
    let formatter = construct(
        "Intl",
        "DateTimeFormat",
        &[JsValue::from_str(INTL_LOCALE), js_options(&options)],
    )?;
    let parts = call_method(&formatter, "formatToParts", Some(instant.into()))?;
    parts.dyn_into::<js_sys::Array>().ok()
}

fn numeric_part(parts: &js_sys::Array, kind: &str) -> u32 {
    part_text(parts, kind)
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or_default()
}

fn snapshot_zone(zone: &str) -> ZoneSnapshot {
    let mut snapshot = ZoneSnapshot::default();
    let Some(parts) = timestamp_parts(zone, None) else {
        return snapshot;
    };
    snapshot.month = numeric_part(&parts, "month");
    snapshot.day = numeric_part(&parts, "day");
    snapshot.year = numeric_part(&parts, "year");
    snapshot.hour = numeric_part(&parts, "hour") % 24;
    snapshot.minute = numeric_part(&parts, "minute");
    snapshot.offset = gmt_offset_label(&part_text(&parts, "timeZoneName").unwrap_or_default());
    if let Some(named) = timestamp_parts(zone, Some("long")) {
        snapshot.name = part_text(&named, "timeZoneName").unwrap_or_default();
    }
    snapshot
}

fn detected_zone() -> String {
    construct("Intl", "DateTimeFormat", &[])
        .as_ref()
        .and_then(|formatter| call_method(formatter, "resolvedOptions", None))
        .and_then(|options| js_sys::Reflect::get(&options, &JsValue::from_str("timeZone")).ok())
        .and_then(|value| value.as_string())
        .unwrap_or_else(|| "UTC".to_string())
}

fn detect_hour12() -> bool {
    construct(
        "Intl",
        "DateTimeFormat",
        &[
            JsValue::from_str(&browser_locale()),
            js_options(&[("hour", JsValue::from_str("numeric"))]),
        ],
    )
    .as_ref()
    .and_then(|formatter| call_method(formatter, "resolvedOptions", None))
    .and_then(|options| js_sys::Reflect::get(&options, &JsValue::from_str("hour12")).ok())
    .and_then(|value| value.as_bool())
    .unwrap_or(false)
}

fn detect_date_format() -> &'static str {
    let formatter = construct(
        "Intl",
        "DateTimeFormat",
        &[JsValue::from_str(&browser_locale())],
    );
    let parts = formatter
        .as_ref()
        .and_then(|formatter| {
            call_method(
                formatter,
                "formatToParts",
                Some(js_sys::Date::new(&JsValue::from(PREVIEW_INSTANT_MS)).into()),
            )
        })
        .and_then(|parts| parts.dyn_into::<js_sys::Array>().ok());
    let order = parts.map(|parts| part_types(&parts)).unwrap_or_default();
    for kind in order.iter().map(String::as_str) {
        match kind {
            "year" => return "YEAR_FIRST",
            "month" => return "MONTH_FIRST",
            "day" => return "DAY_FIRST",
            _ => {}
        }
    }
    "MONTH_FIRST"
}

fn detect_number_format() -> NumberFormatKind {
    let formatter = construct(
        "Intl",
        "NumberFormat",
        &[
            JsValue::from_str(&browser_locale()),
            js_options(&[
                ("minimumFractionDigits", JsValue::from(2)),
                ("maximumFractionDigits", JsValue::from(2)),
            ]),
        ],
    );
    let parts = formatter
        .as_ref()
        .and_then(|formatter| {
            call_method(formatter, "formatToParts", Some(JsValue::from(1234567.89)))
        })
        .and_then(|parts| parts.dyn_into::<js_sys::Array>().ok());
    match parts {
        Some(parts) => NumberFormatKind::from_separators(
            &part_text(&parts, "group").unwrap_or_default(),
            &part_text(&parts, "decimal").unwrap_or_default(),
        ),
        None => NumberFormatKind::CommasAndDot,
    }
}

const MONDAY_LOCALES: [&str; 15] = [
    "de", "fr", "es", "it", "pt", "nl", "sv", "no", "da", "fi", "pl", "ru", "en-gb", "en-au",
    "en-nz",
];
const SATURDAY_LOCALES: [&str; 3] = ["ar", "he", "fa"];

fn locale_calendar_start_day(language: &str) -> &'static str {
    let language = language.to_lowercase();
    if MONDAY_LOCALES
        .iter()
        .any(|prefix| language.starts_with(prefix))
    {
        "Monday"
    } else if SATURDAY_LOCALES
        .iter()
        .any(|prefix| language.starts_with(prefix))
    {
        "Saturday"
    } else {
        "Sunday"
    }
}

fn detect_calendar_start_day() -> &'static str {
    let language = browser_locale();
    let locale = construct("Intl", "Locale", &[JsValue::from_str(&language)]);
    locale
        .as_ref()
        .and_then(|locale| js_sys::Reflect::get(locale, &JsValue::from_str("weekInfo")).ok())
        .filter(|week| !week.is_undefined() && !week.is_null())
        .and_then(|week| js_sys::Reflect::get(&week, &JsValue::from_str("firstDay")).ok())
        .and_then(|first_day| first_day.as_f64())
        .map(|first_day| calendar_day_name(first_day as u32))
        .unwrap_or_else(|| locale_calendar_start_day(&language))
}

fn detect_system_preferences() -> SystemPreferences {
    let zone = detected_zone();
    let snapshot = snapshot_zone(&zone);
    SystemPreferences {
        hour12: detect_hour12(),
        date_format: detect_date_format(),
        number_format: detect_number_format(),
        calendar_start_day: detect_calendar_start_day(),
        zone,
        snapshot,
    }
}

fn effective_preferences(user: RwSignal<Option<Value>>) -> SystemPreferences {
    let mut preview = detect_system_preferences();
    let stored_zone = setting_text(user, "timeZone");
    if !is_system_setting(&stored_zone) && stored_zone != preview.zone {
        preview.snapshot = snapshot_zone(&stored_zone);
        preview.zone = stored_zone;
    }
    preview
}

fn setting_text(user: RwSignal<Option<Value>>, key: &str) -> String {
    user.get()
        .map(|value| {
            member_field(&value, key)
                .as_str()
                .filter(|text| !text.is_empty())
                .unwrap_or_default()
                .to_string()
        })
        .unwrap_or_default()
}

fn setting_value(user: RwSignal<Option<Value>>, key: &str) -> Value {
    user.get()
        .map(|value| member_field(&value, key))
        .unwrap_or(Value::Null)
}

fn member_field(user: &Value, key: &str) -> Value {
    user.get("workspaceMember")
        .filter(|member| member.is_object())
        .and_then(|member| member.get(key))
        .cloned()
        .unwrap_or_else(|| user.get(key).cloned().unwrap_or(Value::Null))
}

#[component]
fn ExperienceField(label: &'static str, value: String) -> impl IntoView {
    view! {
        <div class="experience-field">
            <span class="experience-field-label">{label}</span>
            <div class="experience-field-trigger">
                <div class="experience-field-value">{value}</div>
                <div class="experience-field-icon">
                    <Icon name="chevron-down" size=16 />
                </div>
            </div>
        </div>
    }
}

#[component]
fn AppearanceChoice(
    mode: AppearanceMode,
    appearance: RwSignal<AppearanceMode>,
    on_select: Callback<AppearanceMode>,
) -> impl IntoView {
    view! {
        <label class="appearance-choice">
            <div class="appearance-tile">
                <div class="appearance-preview" aria-hidden="true">
                    {appearance_segments(mode)
                        .iter()
                        .map(|segment| view! {
                            <div class=format!("appearance-segment appearance-segment-{segment}")>
                                <div class="appearance-content">"Aa"</div>
                            </div>
                        })
                        .collect_view()}
                </div>
                <div
                    class="appearance-check"
                    data-checked=move || (appearance.get() == mode).to_string()
                >
                    <Icon name="check" size=14 />
                </div>
            </div>
            <input
                class="appearance-radio"
                type="radio"
                name="appearance"
                value=mode.value()
                checked=move || appearance.get() == mode
                on:click=move |_| on_select.run(mode)
            />
            <span class="appearance-caption">{mode.label()}</span>
        </label>
    }
}

#[component]
fn EnterpriseChoice() -> impl IntoView {
    view! {
        <label class="appearance-choice appearance-choice-disabled">
            <div class="appearance-tile">
                <div class="appearance-preview" aria-hidden="true">
                    <div class="appearance-segment appearance-segment-brand">
                        <div class="appearance-content">"Aa"</div>
                    </div>
                </div>
                <span class="appearance-badge">{SALESFARCE_BADGE}</span>
            </div>
            <input
                class="appearance-radio"
                type="radio"
                name="appearance"
                value=SALESFARCE_VALUE
                aria-disabled="true"
                tabindex="-1"
                on:click=move |ev| ev.prevent_default()
            />
            <span class="appearance-caption">{SALESFARCE_VALUE}</span>
        </label>
    }
}

#[component]
fn RecordOpenRow(
    value: &'static str,
    title: &'static str,
    description: &'static str,
    preview: &'static str,
    selected: bool,
    on_select: Callback<&'static str>,
) -> impl IntoView {
    let side_panel = preview == "side";
    let input_id = format!("record-open-in-{preview}");
    view! {
        <div class="record-open-row">
            <label class="record-open-action" for=input_id.clone()></label>
            <label class="record-open-header">
                <div class="record-open-media">
                    <div class="record-open-canvas">
                        {side_panel.then(|| view! {
                            <div class="record-open-side">
                                <div class="record-open-content"></div>
                                <div class="record-open-strip"></div>
                            </div>
                        })}
                        {(!side_panel).then(|| view! {
                            <div class="record-open-fill">
                                <Icon name="arrows-diagonal" size=14 />
                            </div>
                        })}
                    </div>
                </div>
                <div class="record-open-text">
                    <div class="record-open-title">{title}</div>
                    <div class="record-open-description">{description}</div>
                </div>
                <span class="record-open-control">
                    <span class="record-open-radio" data-checked=selected.to_string()>
                        <span class="record-open-dot"></span>
                    </span>
                    <input
                        id=input_id
                        type="radio"
                        name="open-record-in-preference"
                        value=value
                        checked=selected
                        on:change=move |_| on_select.run(value)
                    />
                </span>
            </label>
        </div>
    }
}

#[component]
fn InterfaceFields(user: RwSignal<Option<Value>>) -> impl IntoView {
    view! {
        <div class="experience-fields">
            {move || {
                let language = language_text(&setting_text(user, "locale"));
                let (scale_label, scale_percent) = ui_scale_option(&setting_text(user, "uiScale"));
                view! {
                    <>
                        <ExperienceField label="Language" value=language />
                        <ExperienceField label="Scale" value=join_option(scale_label, scale_percent) />
                    </>
                }
            }}
        </div>
    }
}

#[component]
fn NavigationFields(user: RwSignal<Option<Value>>) -> impl IntoView {
    let choice: RwSignal<Option<String>> = RwSignal::new(None);
    let select = Callback::new(move |value: &'static str| choice.set(Some(value.to_string())));
    view! {
        <div class="record-open-card">
            {move || {
                let stored = setting_text(user, "openRecordIn");
                let chosen = choice.get();
                let current = chosen.as_deref().unwrap_or(stored.as_str());
                RECORD_OPEN_TARGETS
                    .iter()
                    .map(|(value, title, description, preview)| {
                        let (value, title, description, preview) = (*value, *title, *description, *preview);
                        let selected = current == value;
                        view! {
                            <RecordOpenRow
                                value=value
                                title=title
                                description=description
                                preview=preview
                                selected=selected
                                on_select=select
                            />
                        }
                    })
                    .collect_view()
            }}
        </div>
    }
}

#[component]
fn FormatFields(user: RwSignal<Option<Value>>) -> impl IntoView {
    view! {
        <div class="experience-fields">
            {move || {
                let preview = effective_preferences(user);
                let rows = [
                    ("Time zone", time_zone_text(&setting_text(user, "timeZone"), &preview)),
                    ("Date format", date_format_text(&setting_text(user, "dateFormat"), &preview)),
                    ("Time format", time_format_text(&setting_text(user, "timeFormat"), &preview)),
                    ("Number format", number_format_text(&setting_text(user, "numberFormat"), &preview)),
                    ("Calendar start day", calendar_start_day_text(&setting_value(user, "calendarStartDay"), &preview)),
                ];
                rows.into_iter()
                    .map(|(label, value)| view! { <ExperienceField label=label value=value /> })
                    .collect_view()
            }}
        </div>
    }
}

#[component]
fn ExperienceSettings(user: RwSignal<Option<Value>>) -> impl IntoView {
    let theme = expect_context::<RwSignal<Scheme>>();
    let appearance = RwSignal::new(resolve_appearance_mode(
        read_storage(THEME_STORAGE_KEY).as_deref(),
    ));
    let apply_mode = Callback::new(move |mode: AppearanceMode| {
        appearance.set(mode);
        match mode.storage_value() {
            Some(value) => write_storage(THEME_STORAGE_KEY, value),
            None => remove_storage(THEME_STORAGE_KEY),
        }
        let dark = mode == AppearanceMode::Dark
            || (mode == AppearanceMode::System && system_prefers_dark());
        theme.set(if dark { Scheme::Dark } else { Scheme::Light });
    });
    view! {
        <ProfileSection title="Appearance">
            <div class="appearance-choices" role="radiogroup" aria-label="Appearance">
                {APPEARANCE_MODES
                    .iter()
                    .map(|mode| {
                        view! {
                            <AppearanceChoice
                                mode=*mode
                                appearance=appearance
                                on_select=apply_mode
                            />
                        }
                    })
                    .collect_view()}
                <EnterpriseChoice />
            </div>
        </ProfileSection>
        <ProfileSection
            title="Interface"
            description="Select your language and adjust the size of the interface"
        >
            <InterfaceFields user=user />
        </ProfileSection>
        <ProfileSection
            title="Navigation"
            description="Choose where records open by default. Some objects may use a workspace setting"
        >
            <NavigationFields user=user />
        </ProfileSection>
        <ProfileSection
            title="Formats"
            description="Configure date, time, number, timezone, and calendar start day"
        >
            <FormatFields user=user />
        </ProfileSection>
    }
}

fn object_label(object: &ObjectMetadata) -> String {
    if object.label_plural.is_empty() {
        object.name_plural.clone()
    } else {
        object.label_plural.clone()
    }
}

fn object_settings_route(object: &ObjectMetadata) -> String {
    format!("/settings/objects/{}", object.name_plural)
}

fn object_sort_key(object: &ObjectMetadata) -> String {
    object_label(object).to_lowercase()
}

async fn load_record_counts(token: &str, objects: &[ObjectMetadata]) -> Vec<(String, u64)> {
    let client = BrowserGraphQLClient::new();
    let mut counts = Vec::new();
    for object in objects {
        let plural = object.name_plural.clone();
        if !is_graphql_identifier(&plural) {
            continue;
        }
        let query = format!("query {{ {plural}(paging: {{ first: 1 }}) {{ totalCount }} }}");
        let Ok(response) = client
            .execute_data(
                &server_url(),
                &query,
                RequestOptions::new(Endpoint::Core).bearer_token(token),
            )
            .await
        else {
            continue;
        };
        if let Some(total) = response
            .get(&plural)
            .and_then(|records| records.get("totalCount"))
            .and_then(Value::as_u64)
        {
            counts.push((plural, total));
        }
    }
    counts
}

fn is_graphql_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(first) if first.is_ascii_alphabetic())
        && chars.all(|char| char.is_ascii_alphanumeric())
}

async fn load_collection_count(token: &str, operation: &str) -> u32 {
    let query = format!("query {{ {operation}(paging: {{ first: 500 }}) {{ totalCount }} }}");
    let Ok(response) = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            &query,
            RequestOptions::new(Endpoint::Metadata).bearer_token(token),
        )
        .await
    else {
        return 0;
    };
    response
        .get(operation)
        .and_then(|collection| collection.get("totalCount"))
        .and_then(Value::as_u64)
        .unwrap_or_default() as u32
}

async fn load_layout_collection_length(token: &str, query: &str, root: &str) -> u32 {
    let Ok(response) = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            query,
            RequestOptions::new(Endpoint::Metadata).bearer_token(token),
        )
        .await
    else {
        return 0;
    };
    response
        .get(root)
        .and_then(Value::as_array)
        .map_or(0, Vec::len) as u32
}

async fn load_layout_counts(token: &str) -> (u32, u32, u32, u32, u32) {
    let commands = load_collection_count(token, "commandMenuItems").await;
    let sidebar = load_layout_collection_length(
        token,
        LAYOUT_NAVIGATION_MENU_ITEMS_QUERY,
        "navigationMenuItems",
    )
    .await;
    let views = load_layout_collection_length(token, LAYOUT_VIEWS_QUERY, "getViews").await;
    let pages =
        load_layout_collection_length(token, LAYOUT_PAGE_LAYOUTS_QUERY, "getPageLayouts").await;
    let widgets =
        load_layout_collection_length(token, FRONT_COMPONENTS_QUERY, "frontComponents").await;
    (commands, sidebar, views, pages, widgets)
}

#[component]
fn ObjectRow(object: ObjectMetadata, records: u64) -> impl IntoView {
    let route = object_settings_route(&object);
    let label = object_label(&object);
    let fields = object.fields_list.len().to_string();
    let icon = object
        .icon
        .clone()
        .or_else(|| object_icon(&object.name_singular).map(String::from))
        .unwrap_or_else(|| String::from("hash"));
    let icon_svg = icon_def(&icon)
        .or_else(|| icon_def("hash"))
        .map(|def| render_icon(def, 16, IconStroke::Sm, "currentColor"))
        .unwrap_or_default();
    view! {
        <a class="objects-row" href=route>
            <div class="objects-cell objects-cell-name">
                <div class="objects-cell-icon" inner_html=icon_svg></div>
                <div class="objects-row-label">{label}</div>
            </div>
            <div class="objects-cell objects-cell-app">
                <span class="objects-app-chip-media">
                    <img class="objects-app-chip-image" src="/nudge-mark.svg" alt="" />
                </span>
                <span class="objects-app-chip-label">"Standard"</span>
            </div>
            <div class="objects-cell objects-cell-count">{fields}</div>
            <div class="objects-cell objects-cell-count">{records.to_string()}</div>
            <div class="objects-cell objects-cell-trailing">
                <Icon name="chevron-right" size=16 />
            </div>
        </a>
    }
}

#[component]
fn DataModelSettings() -> impl IntoView {
    let params = use_params_map();
    let auth = expect_context::<AuthState>();
    let access = expect_context::<WorkspaceAccess>();
    let metadata_cache = expect_context::<WorkspaceMetadata>();
    let objects = RwSignal::new(Vec::<ObjectMetadata>::new());
    let records = RwSignal::new(Vec::<(String, u64)>::new());
    let loading = RwSignal::new(true);
    let error = RwSignal::new(None::<String>);
    let generation = RwSignal::new(0_u32);

    Effect::new(move |_| {
        let _ = metadata_cache.revision.get();
        generation.set(generation.get_untracked() + 1);
        let current_generation = generation.get_untracked();
        let Some(token) = auth.token.get() else {
            error.set(Some(String::from("Authentication required")));
            loading.set(false);
            return;
        };
        objects.set(Vec::new());
        records.set(Vec::new());
        error.set(None);
        loading.set(true);
        let metadata_cache = metadata_cache.clone();
        crate::app::spawn_scoped(async move {
            let result = metadata_cache.load(&token).await;
            if generation.get_untracked() != current_generation {
                return;
            }
            match result {
                Ok(metadata) => {
                    let mut active = metadata
                        .objects
                        .into_iter()
                        .filter(|object| object.is_active && !object.is_system && !object.is_remote)
                        .collect::<Vec<_>>();
                    active.sort_by_key(object_sort_key);
                    let counts = load_record_counts(&token, &active).await;
                    if generation.get_untracked() != current_generation {
                        return;
                    }
                    records.set(counts);
                    objects.set(active);
                }
                Err(message) => error.set(Some(message)),
            }
            loading.set(false);
        });
    });

    view! {
        <LeafHero demo=Some("Watch data model demo") />
        <ProfileSection
            title="Objects"
            description="Manage objects, fields and relationships"
        >
            <LeafToolbar
                placeholder="Search for an object..."
                filter_label="Filter"
            />
            {move || {
                if loading.get() {
                    view! { <div class="record-loading" role="status">"Loading data model..."</div> }.into_any()
                } else if let Some(message) = error.get() {
                    view! { <div class="record-error" role="alert">{message}</div> }.into_any()
                } else if objects.get().is_empty() {
                    view! {
                        <SettingsEmptyPlaceholder>"No active objects are available."</SettingsEmptyPlaceholder>
                    }
                    .into_any()
                } else {
                    let rest = params.get().get("rest").unwrap_or_default();
                    let segments = rest.trim_matches('/').split('/').collect::<Vec<_>>();
                    if segments.len() >= 3 && segments[0] == "objects" && segments[2] == "validation-rules" {
                        let selected = objects.get().into_iter().find(|object| object.name_plural == segments[1]);
                        match selected {
                            Some(object) => view! {
                                <crate::validation_rules::ObjectValidationRulesRoute
                                    object=object.clone()
                                    validation_rule_id=segments.get(3).map(|id| (*id).to_string())
                                    is_read_only=!object.is_ui_editable || !access.permissions.get().allows(PermissionFlag::DataModel)
                                />
                            }.into_any(),
                            None => view! { <div class="record-error" role="alert">"Object metadata was not found."</div> }.into_any(),
                        }
                    } else {
                        let rows = objects.get();
                        let counts = records.get();
                        view! {
                            <div class="objects-table">
                                <div class="objects-table-header">
                                    <div class="objects-table-header-cell">
                                        <div class="objects-table-header-sort">
                                            <div class="objects-table-header-label">"Name"</div>
                                            <div class="objects-table-header-sort-icon">
                                                <Icon name="arrow-up" size=14 />
                                            </div>
                                        </div>
                                    </div>
                                    <div class="objects-table-header-cell">
                                        <div class="objects-table-header-label">"App"</div>
                                    </div>
                                    <div class="objects-table-header-cell objects-table-header-cell-end">
                                        <div class="objects-table-header-label">"Fields"</div>
                                    </div>
                                    <div class="objects-table-header-cell objects-table-header-cell-end">
                                        <div class="objects-table-header-label">"Records"</div>
                                    </div>
                                    <div class="objects-table-header-cell"></div>
                                </div>
                                <div class="objects-table-body">
                                    {rows
                                        .into_iter()
                                        .map(|object| {
                                            let records = counts
                                                .iter()
                                                .find(|(plural, _)| *plural == object.name_plural)
                                                .map(|(_, total)| *total)
                                                .unwrap_or_default();
                                            view! { <ObjectRow object=object records=records /> }
                                        })
                                        .collect_view()}
                                </div>
                            </div>
                        }.into_any()
                    }
                }
            }}
        </ProfileSection>
        <ProfileSection
            title="Visualize data model"
            description="See your data structure as an interactive diagram"
        >
            <div class="leaf-section-action">
                <a class="t-button leaf-button" href="/settings/objects/overview">
                    <span class="leaf-button-content">
                        <Icon name="eye" size=14 />
                        <span class="t-button-label">"Visualize"</span>
                    </span>
                </a>
            </div>
        </ProfileSection>
    }
}

#[component]
fn SettingsLinkCard(title: &'static str, href: &'static str, icon: &'static str) -> impl IntoView {
    view! {
        <div class="settings-card-shell">
            <a class="settings-card" href=href target="_blank" rel="noreferrer">
                <span class="settings-card-icon"><Icon name=icon size=24 /></span>
                <span class="settings-card-title">{title}</span>
                <span class="settings-card-chevron">
                    <Icon name="chevron-right" size=14 />
                </span>
            </a>
        </div>
    }
}

#[component]
fn CommunitySettings() -> impl IntoView {
    view! {
        <ProfileSection
            title="Join the community"
            description="Stay up to date with product news and community updates."
        >
            <div class="settings-cards-grid">
                <SettingsLinkCard
                    title="Join our Discord"
                    href="https://discord.com/invite/cx5n4Jzs57"
                    icon="brand-discord"
                />
                <SettingsLinkCard
                    title="Follow us on X"
                    href="https://x.com/twentycrm"
                    icon="brand-x"
                />
            </div>
        </ProfileSection>
        <ProfileSection
            title="Partners"
            description="Hire a partner to help you implement and customize Twenty."
        >
            <SettingsLinkCard
                title="Browse partners"
                href="https://twenty.com/partners/list"
                icon="briefcase"
            />
        </ProfileSection>
        <ProfileSection
            title="Features"
            description="Try our upcoming features. Note they are still in beta. Please bear with us and report any issues you find."
        >
            <SettingsLinkCard
                title="Read changelog"
                href="https://twenty.com/releases"
                icon="transform"
            />
        </ProfileSection>
    }
}

#[component]
fn SettingsTab(
    label: &'static str,
    href: &'static str,
    icon: &'static str,
    active: bool,
) -> impl IntoView {
    view! {
        <A
            href=href
            attr:class=if active {
                "settings-tab settings-tab-active"
            } else {
                "settings-tab"
            }
        >
            <Icon name=icon size=16 />
            <span class="settings-tab-label">{label}</span>
        </A>
    }
}

#[component]
fn SettingsPicker(label: &'static str, icon: &'static str, value: &'static str) -> impl IntoView {
    view! {
        <div class="profile-field">
            <span class="profile-field-label">{label}</span>
            <button class="t-button settings-picker" type="button">
                <Icon name=icon size=16 />
                <span class="settings-picker-value">{value}</span>
                <Icon name="chevron-down" size=14 />
            </button>
        </div>
    }
}

const DEVELOPERS_TABS: [(&str, &str, &str); 4] = [
    ("API", "/settings/developers", "code"),
    ("Webhooks", "/settings/developers/webhooks", "webhook"),
    ("Apps", "/settings/developers/apps", "apps"),
    ("CLI", "/settings/developers/cli", "terminal"),
];

#[component]
fn DevelopersTabs() -> impl IntoView {
    view! {
        <nav class="settings-tabs">
            {DEVELOPERS_TABS
                .iter()
                .enumerate()
                .map(|(index, tab)| {
                    let (label, href, icon) = tab;
                    view! {
                        <SettingsTab label=label href=href icon=icon active=index == 0 />
                    }
                })
                .collect_view()}
        </nav>
    }
}

const API_DEMO_VIDEO_URL: &str = "https://player.vimeo.com/video/1217967646";

#[component]
fn LeafHero(
    demo: Option<&'static str>,
    #[prop(optional)] footer_icon: Option<&'static str>,
    #[prop(optional)] footer_title: Option<&'static str>,
    #[prop(optional)] footer_description: Option<&'static str>,
    #[prop(optional)] footer_action: Option<&'static str>,
) -> impl IntoView {
    let open_demo = move |_| {
        if let Some(window) = web_sys::window() {
            let _ = window.open_with_url_and_target_and_features(
                API_DEMO_VIDEO_URL,
                "_blank",
                "noreferrer",
            );
        }
    };
    let footer = footer_title.map(|title| {
        let description = footer_description.unwrap_or_default();
        let icon = footer_icon.unwrap_or("layout-dashboard");
        let action = footer_action.unwrap_or("Customize");
        view! {
            <div class="settings-hero-footer">
                <div class="settings-hero-footer-icon"><Icon name=icon size=21 /></div>
                <div class="settings-hero-footer-text">
                    <div class="settings-hero-footer-title">{title}</div>
                    <div class="settings-hero-footer-description">{description}</div>
                </div>
                <button
                    class="t-button leaf-button leaf-button-small settings-hero-footer-action"
                    type="button"
                    data-variant="solid"
                    data-color="accent"
                >
                    <span class="leaf-button-content">
                        <Icon name="pencil" size=14 />
                        <span class="t-button-label">{action}</span>
                    </span>
                </button>
            </div>
        }
    });
    view! {
        <div class="settings-card-shell settings-hero">
            <div class="settings-hero-cover">
                <img
                    class="settings-hero-image settings-hero-image-light"
                    src="/settings-developers-cover-light.png"
                    alt=""
                />
                <img
                    class="settings-hero-image settings-hero-image-dark"
                    src="/settings-developers-cover-dark.png"
                    alt=""
                />
                {demo.map(|label| view! {
                    <div class="settings-hero-overlay">
                        <button
                            class="settings-hero-play"
                            type="button"
                            aria-label=label
                            on:click=open_demo
                        >
                            <Icon name="player-play" size=16 />
                        </button>
                    </div>
                })}
            </div>
            {footer}
        </div>
    }
}

#[component]
fn DevelopersSettings() -> impl IntoView {
    view! {
        <LeafHero demo=Some("Watch API demo") />
        <div class="settings-tab-content">
            <ProfileSection
                title="Documentation"
                description="Try our REST or GraphQL API playgrounds"
            >
                <div class="settings-picker-row">
                    <SettingsPicker label="Schema" icon="database" value="Core" />
                    <SettingsPicker label="API" icon="code" value="REST" />
                    <button
                        class="t-button"
                        type="button"
                        data-variant="solid"
                        data-color="accent"
                    >
                        <span class="t-button-label">"Launch"</span>
                    </button>
                </div>
            </ProfileSection>
            <ProfileSection
                title="API Keys"
                description="Active API keys created by you or your team."
            >
                <div class="settings-table-header">
                    <span class="settings-table-cell">"Name"</span>
                    <span class="settings-table-cell">"Role"</span>
                    <span class="settings-table-cell">"Expiration"</span>
                </div>
                <div class="settings-table-actions">
                    <A
                        attr:class="t-button settings-table-action"
                        href="/settings/developers/apis/new"
                    >
                        <Icon name="plus" size=16 />
                        <span class="settings-table-action-label">"Create API key"</span>
                    </A>
                </div>
            </ProfileSection>
        </div>
    }
}

#[component]
fn MembersTabs(tab: RwSignal<MembersTab>) -> impl IntoView {
    view! {
        <nav class="settings-tabs">
            {move || {
                MEMBERS_TABS
                    .iter()
                    .map(|entry| {
                        let entry = *entry;
                        let active = tab.get() == entry;
                        view! {
                            <button
                                type="button"
                                class=if active {
                                    "settings-tab settings-tab-active"
                                } else {
                                    "settings-tab"
                                }
                                on:click=move |_| tab.set(entry)
                            >
                                <Icon name=entry.icon() size=16 />
                                <span class="settings-tab-label">{entry.label()}</span>
                            </button>
                        }
                    })
                    .collect_view()
            }}
        </nav>
    }
}

#[component]
fn MembersSettings(tab: RwSignal<MembersTab>) -> impl IntoView {
    let token = expect_context::<AuthState>().token;
    let members = RwSignal::new(Vec::<Value>::new());
    let roles = RwSignal::new(Vec::<Value>::new());
    Effect::new(move |_| {
        let Some(token) = token.get() else {
            return;
        };
        let members_token = token.clone();
        crate::app::spawn_scoped(async move {
            members.set(load_workspace_members(&members_token).await);
        });
        let roles_token = token.clone();
        crate::app::spawn_scoped(async move {
            roles.set(load_roles(&roles_token).await);
        });
    });
    view! {
        <LeafHero demo=None />
        <div class="settings-tab-content settings-tab-content-members">
            {move || match tab.get() {
                MembersTab::Team => view! { <MembersTeam members=members /> }.into_any(),
                MembersTab::Invite => MembersInvite().into_any(),
                MembersTab::Roles => view! { <MembersRoles roles=roles members=members /> }.into_any(),
            }}
        </div>
    }
}

#[component]
fn MembersTeam(members: RwSignal<Vec<Value>>) -> impl IntoView {
    view! {
        <ProfileSection
            title="Manage Members"
            description="Manage the members of your workspace here"
        >
            <div class="members-toolbar">
                <div class="members-search">
                    <Icon name="search" size=16 class_name="members-search-icon" />
                    <input
                        class="members-search-input"
                        type="text"
                        placeholder="Search a team member..."
                    />
                </div>
                <button class="t-button members-open leaf-button" type="button">
                    <span class="leaf-button-content">
                        <Icon name="arrow-up-right" size=14 />
                        <span class="t-button-label">"Open"</span>
                    </span>
                </button>
            </div>
            <div class="members-table">
                <div class="members-table-header">
                    <span class="members-table-cell">"Name"</span>
                    <span class="members-table-cell">"Email"</span>
                    <span class="members-table-cell members-table-cell-trailing"></span>
                </div>
                <div class="members-table-body">
                    {move || {
                        members
                            .get()
                            .into_iter()
                            .map(|member| {
                                let name = member_display_name(&member);
                                let email = member
                                    .get("userEmail")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string();
                                let avatar_url = member
                                    .get("avatarUrl")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string();
                                view! {
                                    <div class="members-row">
                                        <div class="members-cell members-cell-name">
                                            <Avatar
                                                name=name.clone()
                                                image_url=avatar_url
                                                size=AvatarSize::Sm
                                            />
                                            <span class="members-cell-text">{name}</span>
                                        </div>
                                        <div class="members-cell members-cell-email">
                                            <span class="members-cell-text">{email}</span>
                                        </div>
                                        <div class="members-cell members-cell-trailing">
                                            <Icon name="chevron-right" size=16 />
                                        </div>
                                    </div>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </div>
        </ProfileSection>
    }
}

#[component]
fn MembersRoles(roles: RwSignal<Vec<Value>>, members: RwSignal<Vec<Value>>) -> impl IntoView {
    view! {
        <ProfileSection
            title="All roles"
            description="Assign roles to specify access permissions"
        >
            <div class="members-toolbar">
                <div class="members-search members-search-roles">
                    <span class="members-search-icon">
                        <Icon name="search" size=16 />
                    </span>
                    <input
                        class="members-search-input roles-search-input"
                        type="text"
                        placeholder="Search a role..."
                    />
                </div>
                <button class="t-button members-open leaf-button" type="button" aria-label="Filter">
                    <Icon name="filter" size=14 />
                </button>
            </div>
            <div class="roles-table">
                <div class="roles-table-header">
                    <span class="roles-table-cell">"Name"</span>
                    <span class="roles-table-cell">"App"</span>
                    <span class="roles-table-cell">"Assigned to"</span>
                    <span class="roles-table-cell roles-table-cell-trailing"></span>
                </div>
                <div class="roles-table-body">
                    {move || {
                        roles
                            .get()
                            .into_iter()
                            .map(|role| {
                                let label = role
                                    .get("label")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string();
                                let href = format!(
                                    "/settings/members/roles/{}",
                                    role
                                        .get("id")
                                        .and_then(Value::as_str)
                                        .unwrap_or_default()
                                );
                                let assigned = assigned_members(&role, &members.get());
                                view! {
                                    <a class="roles-row" href=href>
                                        <div class="roles-cell roles-cell-name">
                                            <Icon name="user" size=16 />
                                            {label}
                                        </div>
                                        <div class="roles-cell roles-cell-app">
                                            <span class="roles-app-chip-media">
                                                <img
                                                    class="roles-app-chip-image"
                                                    src="/nudge-mark.svg"
                                                    alt=""
                                                />
                                            </span>
                                            <span class="roles-app-chip-label">"Custom"</span>
                                        </div>
                                        <div class="roles-cell roles-cell-assigned">
                                            <div class="roles-assigned">
                                                {assigned
                                                    .into_iter()
                                                    .map(|member| {
                                                        view! {
                                                            <span class="roles-assigned-item">
                                                                <Avatar
                                                                    name=member.0
                                                                    image_url=member.1
                                                                    size=AvatarSize::Md
                                                                />
                                                            </span>
                                                        }
                                                    })
                                                    .collect_view()}
                                            </div>
                                        </div>
                                        <div class="roles-cell roles-cell-trailing">
                                            <Icon name="chevron-right" size=16 />
                                        </div>
                                    </a>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </div>
            <div class="settings-table-actions">
                <button
                    class="t-button settings-table-action leaf-button"
                    type="button"
                >
                    <span class="leaf-button-content">
                        <Icon name="plus" size=14 />
                        <span class="t-button-label">"Create Role"</span>
                    </span>
                </button>
            </div>
        </ProfileSection>
    }
}

fn assigned_members(role: &Value, members: &[Value]) -> Vec<(String, String)> {
    role.get("workspaceMembers")
        .and_then(Value::as_array)
        .map(|assigned| {
            assigned
                .iter()
                .filter_map(|entry| {
                    let id = entry.get("id").and_then(Value::as_str)?;
                    members
                        .iter()
                        .find(|member| member.get("id").and_then(Value::as_str) == Some(id))
                        .map(|member| {
                            (
                                member_display_name(member),
                                member
                                    .get("avatarUrl")
                                    .and_then(Value::as_str)
                                    .unwrap_or_default()
                                    .to_string(),
                            )
                        })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[component]
fn MembersInvite() -> impl IntoView {
    view! {
        <ProfileSection
            title="Invite by link"
            description="Share this link to invite users to join your workspace"
        >
            <div class="members-toolbar">
                <input class="t-input members-invite-link" type="text" value="" />
                <button
                    class="t-button"
                    type="button"
                    data-variant="solid"
                    data-color="accent"
                >
                    <Icon name="copy" size=16 />
                    <span class="t-button-label">"Copy link"</span>
                </button>
            </div>
        </ProfileSection>
        <ProfileSection
            title="Invite by email"
            description="Send an invite email to your team"
        >
            <div class="members-toolbar members-invite-email-row">
                <input
                    class="t-input members-invite-email"
                    type="text"
                    placeholder="tim@apple.com, jony.ive@apple.dev"
                />
                <div class="invite-role-picker">
                    <Icon name="users" size=16 />
                    <span class="invite-role-label">"Default role"</span>
                    <Icon name="chevron-down" size=14 />
                </div>
                <button
                    class="t-button"
                    type="submit"
                    data-variant="solid"
                    data-color="accent"
                >
                    <span class="t-button-label">"Invite"</span>
                </button>
            </div>
        </ProfileSection>
        <ProfileSection
            title="Approved Domains"
            description="Anyone with an email address at these domains is allowed to sign up for this workspace."
        >
            <A attr:class="invite-domain-add" href="/settings/security/approved-access-domain/new">
                <Icon name="plus" size=16 />
                <span class="invite-domain-add-label">"Add Approved Access Domain"</span>
            </A>
        </ProfileSection>
    }
}

fn leaf_crumb(section: SettingsSection) -> &'static str {
    match section {
        SettingsSection::DataModel => "Objects",
        _ => section.label(),
    }
}

fn leaf_title(section: SettingsSection) -> &'static str {
    match section {
        SettingsSection::Apps => "Applications",
        _ => section.label(),
    }
}

fn leaf_action(section: SettingsSection) -> Option<&'static str> {
    match section {
        SettingsSection::DataModel => Some("Add object"),
        _ => None,
    }
}

fn hash_tab_index(
    hash: &str,
    tabs: &[(&'static str, &'static str, Option<&'static str>, bool)],
) -> usize {
    let wanted = hash.trim_start_matches('#');
    tabs.iter()
        .position(|(_, href, _, _)| *href == format!("#{wanted}") || *href == wanted)
        .unwrap_or(0)
}

fn leaf_tab_index(
    rest: &str,
    tabs: &[(&'static str, &'static str, Option<&'static str>, bool)],
) -> usize {
    let leaf = format!("settings/{}", rest.trim_matches('/'));
    tabs.iter()
        .position(|(_, href, _, _)| *href == format!("/{leaf}"))
        .unwrap_or(0)
}

const APP_DIRECTORY: [(&str, &str, &str, &str, &str); 3] = [
    (
        "Claude",
        "Search, create and update your Twenty records from a Claude conversation.",
        "by Anthropic",
        "20202020-b759-4b27-9593-4d075aea79ed",
        "sparkles",
    ),
    (
        "ChatGPT",
        "Search, create and update your Twenty records from a ChatGPT conversation.",
        "by OpenAI",
        "20202020-2cef-4d6c-9c88-05b40177ce9e",
        "brand-openai",
    ),
    (
        "Twenty CLI",
        "Build, run and deploy Twenty apps from your terminal.",
        "by Twenty",
        "20202020-82da-4d5a-afd2-53c52090f5e1",
        "terminal-2",
    ),
];

const APP_TABS: [(&str, &str, Option<&str>, bool); 2] = [
    ("Marketplace", "/settings/applications", Some("Beta"), false),
    ("Installed", "/settings/applications/installed", None, false),
];

const AI_TABS: [(&str, &str, Option<&str>, bool); 5] = [
    ("MCP", "#mcp", None, false),
    ("Models", "#models", None, false),
    ("Skills", "#skills", None, false),
    ("Tools", "#tools", None, false),
    ("Usage", "#usage", None, false),
];

const COMMUNICATION_TABS: [(&str, &str, Option<&str>, bool); 3] = [
    ("Emails", "/settings/communications", None, false),
    (
        "Whatsapp",
        "/settings/communications/whatsapp",
        Some("Soon"),
        true,
    ),
    (
        "Calls",
        "/settings/communications/calls",
        Some("Soon"),
        true,
    ),
];

const APP_TAB_OVERFLOW: &str = "+2 More";
const AI_TAB_OVERFLOW: &str = "+5 More";
const COMMUNICATION_TAB_OVERFLOW: &str = "+3 More";

const AI_QUICK_INSTALL: [(&str, &str, &str, &str, &str, &str); 2] = [
    (
        "ChatGPT",
        "Official app",
        "Open",
        "external-link",
        "Open Twenty's official ChatGPT integration for your workspace.",
        "https://chatgpt.com/apps/twenty/asdk_app_6a0ac8d7e28c8191a58ea65bb0ca3d5c",
    ),
    (
        "Claude",
        "Preset link",
        "Install",
        "external-link",
        "Open Claude with the Twenty connector name and MCP URL prefilled.",
        "",
    ),
];

const AI_CLIENTS: [(&str, &str, &str, &str, &str, &str); 14] = [
    (
        "Cursor",
        "Install link",
        "Install",
        "external-link",
        "Open Cursor's MCP installer with the Twenty remote server config.",
        "https://cursor.com/en/install-mcp?name=twenty&config={config}",
    ),
    (
        "VS Code",
        "Install link",
        "Install",
        "external-link",
        "Install the remote MCP server into a VS Code profile.",
        "vscode:mcp/install?{vscode}",
    ),
    (
        "Goose",
        "Install link",
        "Install",
        "external-link",
        "Add Twenty as a Streamable HTTP extension in Goose.",
        "goose://extension?url={mcp}&type=streamable_http&timeout=300&id=twenty&name=Twenty&description=Access+your+Twenty+workspace+through+MCP&header=Authorization%3DBearer+%3CYOUR_API_KEY%3E",
    ),
    (
        "Replit Agent",
        "Install link",
        "",
        "external-link",
        "Open Replit with the Twenty remote server config.",
        "",
    ),
    (
        "LM Studio",
        "Install link",
        "Install",
        "external-link",
        "Add the Twenty remote server with LM Studio's install link.",
        "lmstudio://add_mcp?name=twenty&config={config}",
    ),
    (
        "Cline",
        "Manual",
        "Docs",
        "book",
        "Configure the Twenty MCP server manually in Cline.",
        "https://docs.cline.bot/mcp/mcp-overview",
    ),
    (
        "Zed",
        "Manual",
        "Docs",
        "book",
        "Add the Twenty MCP server as a remote context server in Zed.",
        "https://zed.dev/docs/ai/mcp",
    ),
    (
        "Windsurf / Cascade",
        "Manual",
        "Docs",
        "book",
        "Configure the Twenty MCP server manually in Cascade.",
        "https://docs.devin.ai/desktop/cascade/mcp",
    ),
    (
        "Raycast",
        "Settings",
        "Docs",
        "book",
        "Add the Twenty MCP server from Raycast's MCP commands or settings.",
        "https://manual.raycast.com/ai/model-context-protocol",
    ),
    (
        "Warp",
        "Settings",
        "Docs",
        "book",
        "Configure the remote MCP server through Warp's agent settings.",
        "https://docs.warp.dev/agent-platform/capabilities/mcp/",
    ),
    (
        "JetBrains AI / Junie",
        "Settings",
        "Docs",
        "book",
        "Import or add the MCP configuration from JetBrains settings.",
        "https://www.jetbrains.com/help/ai-assistant/mcp.html",
    ),
    (
        "Gemini CLI",
        "CLI config",
        "Docs",
        "book",
        "Add the Twenty MCP server in Gemini CLI settings.",
        "https://geminicli.com/docs/tools/mcp-server/",
    ),
    (
        "Amazon Q Developer CLI",
        "CLI config",
        "Docs",
        "book",
        "Configure the remote server in Amazon Q Developer's MCP settings.",
        "https://docs.aws.amazon.com/amazonq/latest/qdeveloper-ug/qdev-mcp.html",
    ),
    (
        "LibreChat",
        "YAML config",
        "Docs",
        "book",
        "Add the Twenty MCP server to your LibreChat configuration file.",
        "https://www.librechat.ai/docs/features/mcp",
    ),
];

const AI_EXTRA_CLIENTS: [(&str, &str, &str, &str, &str, &str); 1] = [(
    "Augment Code",
    "Settings",
    "Docs",
    "book",
    "Add the Twenty MCP server from Augment Code settings.",
    "https://docs.augmentcode.com/setup-augment/mcp",
)];

#[component]
fn CodeLine(depth: usize, tokens: Vec<(String, &'static str)>) -> impl IntoView {
    let class = format!("code-line code-line-{depth}");
    view! {
        <div class=class>
            {tokens
                .into_iter()
                .map(|(token, kind)| view! { <span class=kind>{token}</span> })
                .collect_view()}
        </div>
    }
}

#[component]
fn McpConfigEditor(origin: String) -> impl IntoView {
    let mcp_url = format!("{origin}/mcp");
    let copy = move |_| {
        let navigator = js_sys::global();
        let Ok(navigator) = js_sys::Reflect::get(&navigator, &JsValue::from_str("navigator"))
        else {
            return;
        };
        let Ok(clipboard) = js_sys::Reflect::get(&navigator, &JsValue::from_str("clipboard"))
        else {
            return;
        };
        let Ok(write_text) = js_sys::Reflect::get(&clipboard, &JsValue::from_str("writeText"))
        else {
            return;
        };
        let Ok(write_text) = write_text.dyn_into::<js_sys::Function>() else {
            return;
        };
        let _ = write_text.call1(&clipboard, &JsValue::from_str(&mcp_url));
    };
    let quoted = |value: &str| format!("\"{value}\"");
    let key = |value: &str| (quoted(value), "code-key");
    let text = |value: &str| (String::from(value), "code-string");
    let punct = |value: &str| (String::from(value), "code-punct");
    let brace = |level: usize, open: bool| {
        (
            String::from(if open { "{" } else { "}" }),
            match level % 3 {
                1 => "code-brace-1",
                2 => "code-brace-2",
                _ => "code-brace-0",
            },
        )
    };
    view! {
        <div class="leaf-editor">
            <div class="leaf-editor-header">
                <div class="leaf-editor-title">
                    <Icon name="outer-link" size=16 />
                    <span class="leaf-editor-title-label">"MCP client configuration"</span>
                </div>
                <div class="leaf-editor-actions">
                    <div class="leaf-editor-action-pad">
                        <button
                            class="t-button leaf-editor-copy"
                            type="button"
                            aria-label="Copy to Clipboard"
                            on:click=copy
                        >
                            <Icon name="copy" size=14 />
                        </button>
                    </div>
                </div>
            </div>
            <div class="leaf-editor-body">
                <textarea class="leaf-editor-input" aria-label="Editor content" rows=1></textarea>
                <div class="leaf-editor-code">
                    <CodeLine depth=0 tokens=vec![brace(0, true)] />
                    <CodeLine
                        depth=1
                        tokens=vec![key("mcpServers"), punct(":"), brace(1, true)]
                    />
                    <CodeLine depth=2 tokens=vec![key("twenty"), punct(":"), brace(2, true)] />
                    <CodeLine
                        depth=3
                        tokens=vec![
                            key("url"),
                            punct(":"),
                            text("\""),
                            text(&origin),
                            text("/mcp"),
                            text("\""),
                            punct(","),
                        ]
                    />
                    <CodeLine depth=3 tokens=vec![key("headers"), punct(":"), brace(3, true)] />
                    <CodeLine
                        depth=4
                        tokens=vec![
                            key("Authorization"),
                            punct(":"),
                            text("\"Bearer\u{00A0}<YOUR_API_KEY>\""),
                        ]
                    />
                    <CodeLine depth=3 tokens=vec![brace(3, false)] />
                    <CodeLine depth=2 tokens=vec![brace(2, false)] />
                    <CodeLine depth=1 tokens=vec![brace(1, false)] />
                    <CodeLine depth=0 tokens=vec![brace(0, false)] />
                </div>
            </div>
        </div>
    }
}

#[component]
fn LeafTabs(
    tabs: &'static [(&'static str, &'static str, Option<&'static str>, bool)],
    overflow: &'static str,
    active: usize,
) -> impl IntoView {
    view! {
        <nav class="settings-tabs">
            {tabs
                .iter()
                .enumerate()
                .map(|(index, (label, href, badge, disabled))| {
                    let label = *label;
                    let href = *href;
                    let badge = *badge;
                    let disabled = *disabled;
                    let is_active = index == active;
                    view! {
                        <A
                            href=href
                            attr:class=if is_active {
                                "settings-tab settings-tab-active"
                            } else {
                                "settings-tab"
                            }
                            attr:data-active=if is_active { Some("true") } else { None }
                            attr:aria-disabled=if disabled { Some("true") } else { None }
                            attr:tabindex=if disabled { Some("-1") } else { None }
                            attr:data-disabled=if disabled { Some("true") } else { None }
                        >
                            <span class="settings-tab-label">{label}</span>
                            {badge.map(|badge| view! {
                                <span class="settings-tab-badge">{badge}</span>
                            })}
                        </A>
                    }
                })
                .collect_view()}
            <button class="settings-tab settings-tab-more" type="button">{overflow}</button>
        </nav>
    }
}

#[component]
fn LeafToolbar(placeholder: &'static str, filter_label: &'static str) -> impl IntoView {
    view! {
        <div class="members-toolbar">
            <div class="members-search">
                <Icon name="search" size=16 />
                <input
                    class="members-search-input"
                    type="text"
                    aria-label=placeholder
                    placeholder=placeholder
                />
            </div>
            <button class="t-button members-open members-open-icon" type="button" aria-label=filter_label>
                <Icon name="filter" size=16 />
            </button>
        </div>
    }
}

#[component]
fn LeafToggleRow(
    icon: &'static str,
    title: &'static str,
    description: &'static str,
) -> impl IntoView {
    let input_id = format!("leaf-toggle-{title}");
    view! {
        <div class="leaf-card-shell">
            <div class="leaf-card">
                <label class="leaf-card-click" r#for=input_id.clone()></label>
                <div class="leaf-card-row">
                    <div class="leaf-card-icon-box">
                        <div class="leaf-card-icon"><Icon name=icon size=21 /></div>
                    </div>
                    <div class="leaf-card-text">
                        <div class="leaf-card-title-row">
                            <label class="leaf-card-title" r#for=input_id.clone()>{title}</label>
                        </div>
                        <div class="leaf-card-description-row">
                            <label class="leaf-card-description" r#for=input_id.clone()>
                                <span class="leaf-card-description-text">{description}</span>
                            </label>
                        </div>
                    </div>
                    <span class="leaf-switch-control">
                        <span class="leaf-switch">
                            <span class="leaf-switch-thumb"></span>
                        </span>
                    </span>
                    <input id=input_id class="leaf-switch-input" type="checkbox" />
                </div>
            </div>
        </div>
    }
}

#[component]
fn LeafActionRow(icon: &'static str, title: &'static str) -> impl IntoView {
    view! {
        <div class="leaf-card-shell">
            <button class="leaf-action-button" type="button">
                <span class="leaf-action-media"><Icon name=icon size=20 /></span>
                <span class="leaf-action-title">{title}</span>
                <span class="leaf-action-chevron"><Icon name="chevron-right" size=14 /></span>
            </button>
        </div>
    }
}

#[component]
fn LayoutStatRow(
    icon: &'static str,
    label: &'static str,
    #[prop(into)] value: Signal<String>,
) -> impl IntoView {
    view! {
        <div class="layout-stat-row">
            <Icon name=icon size=16 />
            <div class="layout-stat-label">{label}</div>
            <div class="layout-stat-value">{move || value.get()}</div>
        </div>
    }
}

#[component]
fn LayoutOverviewCounts() -> impl IntoView {
    let token = expect_context::<AuthState>().token;
    let counts = RwSignal::new((0_u32, 0_u32, 0_u32, 0_u32, 0_u32));
    Effect::new(move |_| {
        let Some(token) = token.get() else {
            return;
        };
        let token = token.clone();
        crate::app::spawn_scoped(async move {
            counts.set(load_layout_counts(&token).await);
        });
    });
    let commands = Signal::derive(move || counts.get().0.to_string());
    let sidebar = Signal::derive(move || counts.get().1.to_string());
    let views = Signal::derive(move || counts.get().2.to_string());
    let pages = Signal::derive(move || counts.get().3.to_string());
    let widgets = Signal::derive(move || counts.get().4.to_string());
    view! {
        <div class="layout-stats">
            <div class="layout-stat-col">
                <LayoutStatRow icon="command" label="Commands" value=commands />
                <LayoutStatRow icon="compass" label="Sidebar items" value=sidebar />
            </div>
            <div class="layout-stat-divider"></div>
            <div class="layout-stat-col">
                <LayoutStatRow icon="table" label="Views" value=views />
                <LayoutStatRow icon="perspective" label="Pages" value=pages />
            </div>
            <div class="layout-stat-divider"></div>
            <div class="layout-stat-col">
                <LayoutStatRow icon="layout-grid-add" label="Widgets" value=widgets />
            </div>
        </div>
    }
}

#[component]
fn LayoutSettings() -> impl IntoView {
    view! {
        <LeafHero
            demo=Some("Watch customization demo")
            footer_icon="layout-dashboard"
            footer_title="Customize layout"
            footer_description="Customize how your workspace looks."
            footer_action="Customize"
        />
        <ProfileSection
            title="Overview"
            description="All the layout items declared on your workspace"
        >
            <LayoutOverviewCounts />
        </ProfileSection>
    }
}

#[component]
fn ApplicationsSettings() -> impl IntoView {
    view! {
        <LeafHero demo=Some("Watch apps demo") />
        <div class="apps-content">
            <LeafToolbar placeholder="Search an application" filter_label="Filter applications" />
            <div class="app-grid">
                {APP_DIRECTORY
                    .iter()
                    .map(|(title, description, vendor, identifier, icon)| {
                        let title = *title;
                        let description = *description;
                        let vendor = *vendor;
                        let href = format!("/settings/applications/available/{identifier}");
                        view! {
                            <a class="app-card" href=href>
                                <div class="app-card-content">
                                    <span class="app-card-icon"><Icon name=icon size=24 /></span>
                                    <div class="app-card-text">
                                        <div class="app-card-title">{title}</div>
                                        <div class="app-card-description">{description}</div>
                                        <div class="app-card-vendor">{vendor}</div>
                                    </div>
                                </div>
                            </a>
                        }
                    })
                    .collect_view()}
            </div>
        </div>
    }
}

fn mcp_install_href(template: &str, origin: &str) -> String {
    let encode = |value: &str| String::from(js_sys::encode_uri_component(value));
    let endpoint = format!("{origin}/mcp");
    let config = web_sys::window()
        .and_then(|window| {
            window
                .btoa(&format!(
                    "{{\"url\":\"{endpoint}\",\"headers\":{{\"Authorization\":\"Bearer <YOUR_API_KEY>\"}}}}"
                ))
                .ok()
        })
        .unwrap_or_default();
    template
        .replace("{mcp}", &encode(&endpoint))
        .replace("{config}", &encode(&config))
        .replace(
            "{vscode}",
            &encode(&format!(
                "{{\"name\":\"twenty\",\"type\":\"http\",\"url\":\"{endpoint}\",\"headers\":{{\"Authorization\":\"Bearer <YOUR_API_KEY>\"}}}}"
            )),
        )
}

#[component]
fn AiClientCard(
    name: &'static str,
    badge: &'static str,
    action: &'static str,
    icon: &'static str,
    description: &'static str,
    href: &'static str,
    origin: String,
) -> impl IntoView {
    let href = mcp_install_href(href, &origin);
    view! {
        <div class="leaf-card-shell">
            <div class="ai-card-content">
                <div class="ai-card-media"><img class="ai-card-image" src="/nudge-mark.svg" alt="" /></div>
                <div class="ai-card-text">
                    <div class="ai-card-header">
                        <div class="ai-card-title">{name}</div>
                        <span class="ai-card-badge">{badge}</span>
                        {(!action.is_empty()).then(|| view! {
                            <div class="ai-card-action">
                                {if href.is_empty() {
                                    view! {
                                        <span class="ai-card-link ai-card-link-disabled">
                                            <Icon name=icon size=14 />
                                            {action}
                                        </span>
                                    }
                                        .into_any()
                                } else {
                                    view! {
                                        <a class="ai-card-link" href=href target="_blank" rel="noreferrer">
                                            <Icon name=icon size=14 />
                                            {action}
                                        </a>
                                    }
                                        .into_any()
                                }}
                            </div>
                        })}
                    </div>
                    <div class="ai-card-description">{description}</div>
                </div>
            </div>
        </div>
    }
}

#[component]
fn AiSettings() -> impl IntoView {
    let origin = server_url();
    let quick_cards: Vec<_> = AI_QUICK_INSTALL
        .iter()
        .map(|(name, badge, action, icon, description, href)| {
            view! {
                <AiClientCard
                    name=name
                    badge=badge
                    action=action
                    icon=icon
                    description=description
                    href=href
                    origin=origin.clone()
                />
            }
        })
        .collect();
    let client_cards: Vec<_> = AI_CLIENTS
        .iter()
        .chain(AI_EXTRA_CLIENTS.iter())
        .map(|(name, badge, action, icon, description, href)| {
            view! {
                <AiClientCard
                    name=name
                    badge=badge
                    action=action
                    icon=icon
                    description=description
                    href=href
                    origin=origin.clone()
                />
            }
        })
        .collect();
    let editor = view! { <McpConfigEditor origin=origin /> };
    view! {
        <LeafHero demo=None />
        <div class="ai-content">
            <ProfileSection
                title="Quick install"
                description="Open a maintained integration or prefill clients that accept MCP install links."
            >
                <div class="ai-grid">{quick_cards}</div>
            </ProfileSection>
            <ProfileSection
                title="Manual configuration"
                description="Access your workspace data from your favorite MCP client like Claude, Codex or Cursor."
            >
                {editor}
            </ProfileSection>
            <ProfileSection
                title="Other clients"
                description="Connect additional MCP clients using install links or client docs."
            >
                <div class="ai-grid">{client_cards}</div>
            </ProfileSection>
        </div>
    }
}

#[component]
fn CommunicationsSettings() -> impl IntoView {
    view! {
        <LeafHero demo=None />
        <ProfileSection
            title="Channels"
            description="Addresses your workspace uses to send and receive email from shared inboxes"
        >
            <div class="leaf-section-action leaf-section-action-end">
                <button class="t-button leaf-button leaf-button-small" type="button">
                    <span class="leaf-button-content">
                        <Icon name="plus" size=14 />
                        <span class="t-button-label">"Add email channel"</span>
                    </span>
                </button>
            </div>
        </ProfileSection>
        <ProfileSection
            title="Sync"
            description="Control what the workspace imports from connected mailboxes and calendars"
        >
            <div class="leaf-card-stack">
                <LeafToggleRow
                    icon="mail"
                    title="Sync Internal Emails"
                    description="Include emails where all participants share the same domain."
                />
            </div>
        </ProfileSection>
        <ProfileSection
            title="Blocklist"
            description="Exclude the following people and domains from the email and calendar sync of every workspace member"
        >
            <div class="leaf-card-stack">
                <LeafActionRow icon="forbid" title="Manage blocklist" />
            </div>
        </ProfileSection>
        <ProfileSection
            title="Tracking"
            description="Measure engagement on the campaigns this workspace sends"
        >
            <div class="leaf-card-stack">
                <LeafToggleRow
                    icon="eye"
                    title="Track opens"
                    description="Count opens with an invisible image. Mail apps can block or preload it."
                />
                <LeafToggleRow
                    icon="link"
                    title="Track link clicks"
                    description="Count clicks by routing campaign links through Twenty before the original page."
                />
            </div>
        </ProfileSection>
        <ProfileSection
            title="Unsubscribe"
            description="Manage unsubscribers, opt-out topics, and the page recipients see"
        >
            <div class="leaf-card-stack">
                <LeafActionRow icon="mail" title="Manage unsubscribe" />
            </div>
        </ProfileSection>
    }
}

#[component]
fn UnavailableSettings() -> impl IntoView {
    view! {
        <p class="settings-section-description">"Not available in this build."</p>
    }
}

#[component]
fn SettingsEmptyPlaceholder(
    children: Children,
    #[prop(optional)] align: Option<&'static str>,
) -> impl IntoView {
    view! {
        <div class="settings-empty-placeholder" data-align=align.unwrap_or("center")>
            {children()}
        </div>
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn the_chat_and_drawer_css_carry_the_reference_motion_and_geometry() {
        let chat = include_str!("../assets/chat.css");
        let drawer = include_str!("../assets/drawer-tabs.css");
        let leaf = include_str!("../assets/settings-leaf.css");
        assert!(
            chat.contains("transition: background 0.1s ease;"),
            "the reference chat controls transition their background over 0.1s"
        );
        assert!(
            chat.contains("cursor: text;"),
            "the reference composer editor shows a text caret"
        );
        assert!(
            drawer.contains("border-radius: var(--t-border-radius-sm-round);"),
            "the drawer rail rows keep the radius the existing switcher token pin holds"
        );
        assert!(
            leaf.contains("min-height: 40px;"),
            "the reference settings tabs are 40px tall"
        );
    }

    #[test]
    fn the_ai_tabs_are_hash_addressed_like_the_reference() {
        assert_eq!(
            AI_TABS[0].1, "#mcp",
            "the reference addresses the AI tabs by hash"
        );
        assert_eq!(AI_TABS[1].1, "#models");
        assert_eq!(AI_TABS[4].1, "#usage");
        assert_eq!(
            hash_tab_index("#models", &AI_TABS),
            1,
            "the hash must select the matching AI tab"
        );
        assert_eq!(
            hash_tab_index("", &AI_TABS),
            0,
            "without a hash the first AI tab is active"
        );
        assert_eq!(hash_tab_index("#usage", &AI_TABS), 4);
    }

    #[test]
    fn the_settings_page_emits_the_reference_surface_and_active_markers() {
        let markup = include_str!("settings.rs");
        assert!(
            markup.contains("data-page-surface=\"main\""),
            "the settings page must emit the surface marker the DOM projection scopes to"
        );
        assert!(
            markup.contains("attr:data-active=if is_active { Some(\"true\") } else { None }"),
            "the active settings tab must carry the reference data-active marker"
        );
    }
    use super::*;

    fn permissions(flags: &[&str]) -> PermissionContext {
        PermissionContext::from_permission_flags(
            &flags
                .iter()
                .map(|flag| Value::String((*flag).to_string()))
                .collect::<Vec<_>>(),
        )
    }

    #[test]
    fn developers_tabs_render_reference_order_with_api_active() {
        let labels: Vec<&str> = DEVELOPERS_TABS.iter().map(|tab| tab.0).collect();
        assert_eq!(labels, ["API", "Webhooks", "Apps", "CLI"]);
        for (index, (_, href, icon)) in DEVELOPERS_TABS.iter().enumerate() {
            assert!(href.starts_with("/settings/developers"), "{href}");
            assert!(!icon.is_empty(), "{href} has no icon");
            assert_eq!(
                *href == "/settings/developers",
                index == 0,
                "only the first tab is the section root: {href}"
            );
        }
    }

    #[test]
    fn profile_copy_helpers_use_reference_section_text() {
        assert_eq!(profile_field(&json_placeholder(), "firstName"), "Ada");
        assert_eq!(profile_field(&json_placeholder(), "lastName"), "Lovelace");
        assert_eq!(
            profile_field(&json_placeholder(), "email"),
            "ada@example.com"
        );
        assert_eq!(profile_field(&json_placeholder(), "missing"), "");
    }

    fn json_placeholder() -> Value {
        serde_json::json!({
            "firstName": "Ada", "lastName": "Lovelace", "email": "ada@example.com",
        })
    }

    #[test]
    fn settings_routes_parse_all_twelve_leaves_and_reject_invalid_paths() {
        for section in SettingsSection::ALL {
            assert_eq!(parse_settings_section(section.as_str()), Some(section));
            assert_eq!(
                parse_settings_section(&format!("/{}/", section.as_str())),
                Some(section)
            );
        }
        for rest in ["", "/", "unknown", "data-model", "api-keys"] {
            assert_eq!(parse_settings_section(rest), None);
        }
        assert_eq!(
            parse_settings_section("objects/companies/validation-rules"),
            Some(SettingsSection::DataModel)
        );
    }

    #[test]
    fn section_gating_keeps_profile_experience_communication_and_community_open() {
        let config = ClientConfig::default();
        for section in SettingsSection::ALL {
            assert_eq!(
                section_allowed(section, None, &config),
                matches!(
                    section,
                    SettingsSection::Profile
                        | SettingsSection::Experience
                        | SettingsSection::Communication
                        | SettingsSection::Community
                ),
                "{section:?} must fail closed without flags unless the reference serves it ungated — \
                 the reference renders /settings/communications for an account whose permissionFlags \
                 carry no CONNECTED_ACCOUNTS entry (parity/frontui/cc4-9/perm-flags-compare.py)"
            );
        }
        assert!(section_allowed(
            SettingsSection::Experience,
            Some(&PermissionContext::default()),
            &config
        ));
        assert_eq!(
            allowed_settings_sections(None, &config),
            vec![
                SettingsSection::Profile,
                SettingsSection::Experience,
                SettingsSection::Communication,
                SettingsSection::Community
            ]
        );
    }

    #[test]
    fn section_gating_uses_each_permission_flag() {
        let config = ClientConfig::default();
        let cases = [
            (SettingsSection::DataModel, "DATA_MODEL"),
            (SettingsSection::Members, "WORKSPACE_MEMBERS"),
            (SettingsSection::Roles, "ROLES"),
            (SettingsSection::Developers, "API_KEYS_AND_WEBHOOKS"),
            (SettingsSection::General, "WORKSPACE"),
            (SettingsSection::Layout, "LAYOUTS"),
            (SettingsSection::Apps, "APPLICATIONS"),
            (SettingsSection::Ai, "AI_SETTINGS"),
        ];
        for (section, flag) in cases {
            assert!(!section_allowed(
                section,
                Some(&PermissionContext::default()),
                &config
            ));
            assert!(section_allowed(
                section,
                Some(&permissions(&[flag])),
                &config
            ));
        }
        assert_eq!(
            allowed_settings_sections(
                Some(&permissions(&["DATA_MODEL", "WORKSPACE_MEMBERS"])),
                &config
            ),
            vec![
                SettingsSection::Profile,
                SettingsSection::Experience,
                SettingsSection::DataModel,
                SettingsSection::Members,
                SettingsSection::Communication,
                SettingsSection::Community
            ]
        );
    }

    #[test]
    fn the_communication_section_needs_no_connected_accounts_flag() {
        let config = ClientConfig::default();
        assert_eq!(
            parse_settings_section("/communications"),
            Some(SettingsSection::Communication),
            "the reference nav links /settings/communications, so the slug must resolve"
        );
        assert!(
            section_allowed(SettingsSection::Communication, None, &config),
            "an account with no permission payload at all still gets the section, as the reference does"
        );
        let without_connected_accounts = permissions(&["DATA_MODEL"]);
        assert!(
            section_allowed(
                SettingsSection::Communication,
                Some(&without_connected_accounts),
                &config
            ),
            "CONNECTED_ACCOUNTS is not what gates this route: {without_connected_accounts:?}"
        );
        let visible = allowed_settings_sections(Some(&without_connected_accounts), &config);
        assert!(
            visible.contains(&SettingsSection::Communication),
            "the nav must carry the entry, not only the route: {visible:?}"
        );
    }

    #[test]
    fn settings_nav_groups_render_in_reference_order() {
        let config = ClientConfig::default();
        let admin = permissions(&[
            "PROFILE_INFORMATION",
            "WORKSPACE",
            "DATA_MODEL",
            "LAYOUTS",
            "WORKSPACE_MEMBERS",
            "API_KEYS_AND_WEBHOOKS",
            "APPLICATIONS",
            "AI_SETTINGS",
            "CONNECTED_ACCOUNTS",
        ]);
        let groups = settings_nav_groups(Some(&admin), &config);
        let labeled: Vec<(&str, Vec<&str>)> = groups
            .iter()
            .map(|(group, sections)| (group.label(), sections.iter().map(|s| s.label()).collect()))
            .collect();
        assert_eq!(
            labeled,
            vec![
                ("User", vec!["Profile", "Experience"]),
                (
                    "Workspace",
                    vec![
                        "General",
                        "Data model",
                        "Layout",
                        "Members",
                        "Developers",
                        "Apps",
                        "AI",
                        "Communication"
                    ]
                ),
                ("Other", vec!["Community"]),
            ]
        );
    }

    #[test]
    fn settings_nav_groups_drop_empty_groups_and_omit_roles() {
        let config = ClientConfig::default();
        let groups = settings_nav_groups(None, &config);
        let labeled: Vec<(&str, Vec<&str>)> = groups
            .iter()
            .map(|(group, sections)| (group.label(), sections.iter().map(|s| s.label()).collect()))
            .collect();
        assert_eq!(
            labeled,
            vec![
                ("User", vec!["Profile", "Experience"]),
                ("Workspace", vec!["Communication"]),
                ("Other", vec!["Community"]),
            ],
            "the Workspace group is only empty while the port gates Communications behind a flag the \
             reference never asks for, so the nav must carry it"
        );
        assert!(groups
            .iter()
            .all(|(_, sections)| !sections.contains(&SettingsSection::Roles)));
    }

    #[test]
    fn a_denied_or_unknown_leaf_resolves_to_no_section_and_bare_settings_to_the_first_allowed() {
        let config = ClientConfig::default();
        let access = permissions(&["PROFILE_INFORMATION", "ROLES", "API_KEYS_AND_WEBHOOKS"]);
        assert_eq!(
            resolve_settings_section("missing", Some(&access), &config),
            None,
            "the reference answers an unknown settings slug with its not-found card, not another section"
        );
        assert_eq!(
            resolve_settings_section("members", Some(&access), &config),
            None
        );
        assert_eq!(
            resolve_settings_section("developers", Some(&access), &config),
            Some(SettingsSection::Developers)
        );
        assert_eq!(resolve_settings_section("members", None, &config), None);
        assert_eq!(
            resolve_settings_section("", Some(&permissions(&["PROFILE_INFORMATION"])), &config),
            Some(SettingsSection::Profile)
        );
        assert_eq!(
            resolve_settings_section("/", Some(&access), &config),
            Some(SettingsSection::Profile)
        );
        assert_eq!(
            resolve_settings_section(
                "roles",
                Some(&permissions(&["PROFILE_INFORMATION", "ROLES"])),
                &config
            ),
            Some(SettingsSection::Roles)
        );
    }

    #[test]
    fn an_unresolved_settings_leaf_renders_the_not_found_card() {
        let source = include_str!("settings.rs");
        let product = source.split("#[cfg(test)]").next().unwrap_or(source);
        assert_eq!(
            product.matches("} else if unresolvable_leaf() {").count(),
            1,
            "the settings content must branch to the not-found card, not only to a loading state"
        );
        assert_eq!(product.matches("NotFoundPage().into_any()").count(), 1);
        assert_eq!(
            product.matches("let unresolvable_leaf = move || {").count(),
            1
        );
        assert!(!product.contains("unwrap_or(SettingsSection::Experience)"));
    }

    #[test]
    fn appearance_modes_map_storage_values_and_preview_segments() {
        assert_eq!(resolve_appearance_mode(Some("dark")), AppearanceMode::Dark);
        assert_eq!(
            resolve_appearance_mode(Some("light")),
            AppearanceMode::Light
        );
        assert_eq!(resolve_appearance_mode(None), AppearanceMode::System);
        assert_eq!(
            resolve_appearance_mode(Some("System")),
            AppearanceMode::System
        );
        assert_eq!(AppearanceMode::Light.storage_value(), Some("light"));
        assert_eq!(AppearanceMode::Dark.storage_value(), Some("dark"));
        assert_eq!(AppearanceMode::System.storage_value(), None);
        assert_eq!(AppearanceMode::System.value(), "System");
        assert_eq!(AppearanceMode::System.label(), "System settings");
        assert_eq!(
            appearance_segments(AppearanceMode::System),
            ["light", "dark"]
        );
        assert_eq!(appearance_segments(AppearanceMode::Light), ["light"]);
        assert_eq!(
            APPEARANCE_MODES.map(|mode| mode.label()),
            ["Light", "Dark", "System settings"]
        );
    }

    #[test]
    fn salesfarce_is_only_the_enterprise_card() {
        assert_eq!(SALESFARCE_VALUE, "Salesfarce");
        assert_eq!(SALESFARCE_BADGE, "Enterprise only");
        assert_eq!(APPEARANCE_MODES.len(), 3);
        assert!(!APPEARANCE_MODES
            .iter()
            .any(|mode| mode.value() == SALESFARCE_VALUE));
    }

    #[test]
    fn option_text_joins_the_contextual_example_with_a_middle_dot() {
        assert_eq!(join_option("Default", "100%"), "Default · 100%");
        assert_eq!(join_option("English", ""), "English");
        assert_eq!(ui_scale_option("Default"), ("Default", "100%"));
        assert_eq!(ui_scale_option("Larger"), ("Larger", "120%"));
        assert_eq!(ui_scale_option(""), ("Default", "100%"));
        assert_eq!(
            RECORD_OPEN_TARGETS
                .iter()
                .map(|(value, title, description, _)| (*value, *title, *description))
                .collect::<Vec<_>>(),
            vec![
                (
                    "SIDE_PANEL",
                    "Side panel",
                    "Open records alongside the current page"
                ),
                (
                    "RECORD_PAGE",
                    "Full page",
                    "Open records on a dedicated page"
                ),
            ]
        );
    }

    #[test]
    fn zone_labels_follow_the_reference_shape() {
        assert_eq!(gmt_offset_label("GMT+07:00"), "(GMT+07:00)");
        assert_eq!(gmt_offset_label("GMT+7"), "(GMT+07:00)");
        assert_eq!(gmt_offset_label("GMT-09:30"), "(GMT-09:30)");
        assert_eq!(gmt_offset_label("GMT"), "(GMT+00:00)");
        assert_eq!(
            last_iana_segment("Asia/Ho_Chi_Minh"),
            Some("Ho Chi Minh".to_string())
        );
        assert_eq!(last_iana_segment("UTC"), None);
        assert_eq!(
            zone_option_label("(GMT+07:00)", "Indochina Time", "Asia/Saigon"),
            "(GMT+07:00) Indochina Time - Saigon"
        );
        assert_eq!(
            zone_option_label("(GMT+00:00)", "Coordinated Universal Time", "Etc/UTC"),
            "(GMT+00:00) Coordinated Universal Time - UTC"
        );
        assert_eq!(
            zone_option_label("(GMT+00:00)", "Coordinated Universal Time", "UTC"),
            "(GMT+00:00) Coordinated Universal Time"
        );
        assert_eq!(
            zone_option_label("(GMT+09:00)", "", "Asia/Tokyo"),
            "(GMT+09:00)"
        );
    }

    #[test]
    fn previews_render_the_reference_instant_in_the_detected_formats() {
        assert_eq!(date_example("MONTH_FIRST", 3, 12, 2024), "Mar 12, 2024");
        assert_eq!(date_example("DAY_FIRST", 3, 12, 2024), "12 Mar, 2024");
        assert_eq!(date_example("YEAR_FIRST", 3, 12, 2024), "2024 Mar 12");
        assert_eq!(date_example("MONTH_FIRST", 13, 1, 2024), "Jan 1, 2024");
        assert_eq!(time_example(16, 30, false), "16:30");
        assert_eq!(time_example(16, 30, true), "4:30 PM");
        assert_eq!(time_example(0, 5, true), "12:05 AM");
        assert_eq!(time_example(12, 0, true), "12:00 PM");
        assert_eq!(NumberFormatKind::CommasAndDot.example(), "1,234.56");
        assert_eq!(NumberFormatKind::DotsAndComma.example(), "1.234,56");
        assert_eq!(
            NumberFormatKind::from_separators("\u{202F}", ","),
            NumberFormatKind::SpacesAndComma
        );
        assert_eq!(
            NumberFormatKind::from_separators("\u{2019}", "."),
            NumberFormatKind::ApostropheAndDot
        );
        assert_eq!(
            NumberFormatKind::from_separators(" ", "."),
            NumberFormatKind::CommasAndDot
        );
        assert_eq!(
            NumberFormatKind::from_wire("SPACES_AND_COMMA"),
            Some(NumberFormatKind::SpacesAndComma)
        );
        assert_eq!(
            NumberFormatKind::from_wire("COMMAS_AND_DOT"),
            Some(NumberFormatKind::CommasAndDot)
        );
        assert_eq!(
            NumberFormatKind::from_wire("APOSTROPHE_AND_DOT"),
            Some(NumberFormatKind::ApostropheAndDot)
        );
        assert_eq!(NumberFormatKind::from_wire("SYSTEM"), None);
        assert_eq!(calendar_day_name(7), "Sunday");
        assert_eq!(calendar_day_name(1), "Monday");
        assert_eq!(calendar_day_name(6), "Saturday");
        assert_eq!(calendar_day_name(0), "Sunday");
        assert_eq!(
            calendar_wire_day(&serde_json::json!("MONDAY")),
            Some("Monday")
        );
        assert_eq!(calendar_wire_day(&serde_json::json!("SYSTEM")), None);
        assert_eq!(calendar_wire_day(&serde_json::json!(7)), None);
        assert_eq!(calendar_wire_day(&serde_json::json!(0)), Some("Sunday"));
        assert_eq!(calendar_wire_day(&serde_json::json!(1)), Some("Monday"));
        assert_eq!(calendar_wire_day(&serde_json::json!(6)), Some("Saturday"));
        assert_eq!(calendar_wire_day(&Value::Null), None);
        assert!(is_system_setting("system") && is_system_setting("SYSTEM"));
        assert!(is_system_setting(""));
        assert!(!is_system_setting("MONDAY"));
    }

    #[test]
    fn formats_rows_prefix_the_preview_only_for_system_settings() {
        let preview = SystemPreferences {
            zone: "Asia/Saigon".to_string(),
            snapshot: ZoneSnapshot {
                offset: "(GMT+07:00)".to_string(),
                name: "Indochina Time".to_string(),
                month: 3,
                day: 12,
                year: 2024,
                hour: 16,
                minute: 30,
            },
            hour12: true,
            date_format: "MONTH_FIRST",
            number_format: NumberFormatKind::CommasAndDot,
            calendar_start_day: "Sunday",
        };
        assert_eq!(
            time_zone_text("system", &preview),
            "System settings · (GMT+07:00) Indochina Time - Saigon"
        );
        assert_eq!(
            time_zone_text("Asia/Saigon", &preview),
            "(GMT+07:00) Indochina Time - Saigon"
        );
        assert_eq!(
            date_format_text("SYSTEM", &preview),
            "System settings · Mar 12, 2024"
        );
        assert_eq!(date_format_text("YEAR_FIRST", &preview), "2024 Mar 12");
        assert_eq!(
            time_format_text("SYSTEM", &preview),
            "System settings · 4:30 PM"
        );
        assert_eq!(time_format_text("HOUR_24", &preview), "24h · 16:30");
        assert_eq!(
            number_format_text("SYSTEM", &preview),
            "System settings · 1,234.56"
        );
        assert_eq!(
            number_format_text("DOTS_AND_COMMA", &preview),
            "Dots and comma · 1.234,56"
        );
        assert_eq!(
            calendar_start_day_text(&serde_json::json!("SYSTEM"), &preview),
            "System settings · Sunday"
        );
        assert_eq!(
            calendar_start_day_text(&serde_json::json!("MONDAY"), &preview),
            "Monday"
        );
    }

    #[test]
    fn calendar_start_day_follows_the_reference_int_contract() {
        let sunday = SystemPreferences {
            zone: "America/New_York".to_string(),
            snapshot: ZoneSnapshot::default(),
            hour12: true,
            date_format: "MONTH_FIRST",
            number_format: NumberFormatKind::CommasAndDot,
            calendar_start_day: "Sunday",
        };
        let monday = SystemPreferences {
            calendar_start_day: "Monday",
            ..sunday.clone()
        };
        assert_eq!(
            calendar_start_day_text(&serde_json::json!(7), &sunday),
            "System settings · Sunday"
        );
        assert_eq!(
            calendar_start_day_text(&serde_json::json!(0), &sunday),
            "Sunday"
        );
        assert_eq!(
            calendar_start_day_text(&serde_json::json!(1), &sunday),
            "Monday"
        );
        assert_eq!(
            calendar_start_day_text(&serde_json::json!(6), &sunday),
            "Saturday"
        );
        assert_eq!(
            calendar_start_day_text(&serde_json::json!(1), &monday),
            "Monday"
        );
        assert_eq!(
            calendar_start_day_text(&serde_json::json!(7), &monday),
            "System settings · Monday"
        );
        assert_eq!(
            calendar_start_day_text(&Value::Null, &monday),
            "System settings · Monday"
        );
        assert_eq!(
            calendar_start_day_text(&serde_json::json!(""), &monday),
            "System settings · Monday"
        );
    }

    #[test]
    fn system_calendar_start_day_falls_back_to_the_language_prefix() {
        assert_eq!(locale_calendar_start_day("de-DE"), "Monday");
        assert_eq!(locale_calendar_start_day("fi"), "Monday");
        assert_eq!(locale_calendar_start_day("en-GB"), "Monday");
        assert_eq!(locale_calendar_start_day("en-AU"), "Monday");
        assert_eq!(locale_calendar_start_day("ar"), "Saturday");
        assert_eq!(locale_calendar_start_day("he-IL"), "Saturday");
        assert_eq!(locale_calendar_start_day("en-US"), "Sunday");
        assert_eq!(locale_calendar_start_day("ja"), "Sunday");
        assert_eq!(locale_calendar_start_day(""), "Sunday");
    }

    #[test]
    fn device_label_prefers_the_earliest_browser_and_system_matchers() {
        assert_eq!(
            device_session_label(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36"
            ),
            "Chrome on macOS"
        );
        assert_eq!(
            device_session_label(
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36 Edg/120.0.0.0"
            ),
            "Edge on Windows"
        );
        assert_eq!(
            device_session_label(
                "Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/24.0 Chrome/115.0.0.0 Mobile Safari/537.36"
            ),
            "Samsung Internet on Android"
        );
        assert_eq!(
            device_session_label(
                "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"
            ),
            "Safari on iOS"
        );
        assert_eq!(device_session_label("Python-urllib/3.15"), "Unknown device");
        assert_eq!(device_session_label(""), "Unknown device");
    }

    #[test]
    fn last_active_label_matches_the_reference_capture() {
        assert_eq!(device_session_relative(0), "now");
        assert_eq!(device_session_relative(29), "now");
        assert_eq!(device_session_relative(30), "half a minute ago");
        assert_eq!(device_session_relative(44), "half a minute ago");
        assert_eq!(device_session_relative(45), "1 minute ago");
        assert_eq!(device_session_relative(89), "1 minute ago");
        assert_eq!(device_session_relative(90), "2 minutes ago");
        assert_eq!(device_session_relative(2_640), "44 minutes ago");
        assert_eq!(device_session_relative(2_700), "about 1 hour ago");
        assert_eq!(device_session_relative(5_340), "about 1 hour ago");
        assert_eq!(device_session_relative(5_400), "about 2 hours ago");
        assert_eq!(device_session_relative(18_000), "about 5 hours ago");
        assert_eq!(device_session_relative(90_000), "1 day ago");
        assert_eq!(device_session_relative(172_800), "2 days ago");
        assert_eq!(device_session_relative(-5), "now");
    }

    #[test]
    fn device_session_description_joins_the_measured_parts() {
        assert_eq!(
            device_session_description("now", "", "::ffff:192.168.65.1"),
            "Last active now · ::ffff:192.168.65.1"
        );
        assert_eq!(
            device_session_description(
                "about 1 hour ago",
                "Mountain View, United States",
                "203.0.113.9"
            ),
            "Last active about 1 hour ago · Mountain View, United States · 203.0.113.9"
        );
        assert_eq!(
            device_session_description("1 minute ago", "Hanoi, Vietnam", ""),
            "Last active 1 minute ago · Hanoi, Vietnam"
        );
        assert_eq!(
            device_session_description("2 minutes ago", "", ""),
            "Last active 2 minutes ago"
        );
        assert_eq!(
            device_session_location("Hanoi", "Vietnam"),
            "Hanoi, Vietnam"
        );
        assert_eq!(device_session_location("Hanoi", ""), "Hanoi");
        assert_eq!(device_session_location("", "Vietnam"), "Vietnam");
        assert_eq!(device_session_location("", ""), "");
    }

    #[test]
    fn session_age_and_logout_gate_follow_the_wire() {
        let session = serde_json::json!({
            "id": "b1",
            "isCurrent": true,
            "userAgent": "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36",
            "ipAddress": "::ffff:192.168.65.1",
            "lastActiveAt": "2026-12-01T08:10:56.829Z",
        });
        let now = 1_796_116_256_829;
        assert_eq!(session_seconds_since_active(&session, now), 3_600);
        assert_eq!(
            session_seconds_since_active(&serde_json::json!({ "lastActiveAt": null }), now),
            0
        );
        assert_eq!(
            session_seconds_since_active(&serde_json::json!({ "lastActiveAt": "nope" }), now),
            0
        );
        let other = serde_json::json!({ "id": "b2", "isCurrent": false });
        assert!(!has_other_device_sessions(std::slice::from_ref(&session)));
        assert!(!has_other_device_sessions(std::slice::from_ref(&other)));
        assert!(has_other_device_sessions(&[session, other]));
    }

    #[test]
    fn device_rows_carry_the_measured_reference_geometry() {
        let css = include_str!("../assets/settings-leaf.css");
        let row = css
            .split(".device-session-row {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default();
        for measured in [
            "height: 40px",
            "gap: var(--t-spacing-2)",
            "var(--t-spacing-2) var(--t-spacing-2) var(--t-spacing-2) var(--t-spacing-3)",
            "background: var(--t-background-secondary)",
        ] {
            assert!(row.contains(measured), "row rule missing {measured}: {row}");
        }
        let card = css
            .split(".device-sessions-card {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default();
        assert!(
            card.contains("border-radius: var(--t-border-radius-md)")
                && card.contains("overflow: hidden"),
            "{card}"
        );
        assert!(
            css.contains(".device-session-row[data-divider] {\n  border-bottom: 1px solid var(--t-border-color-medium);"),
            "divider rule missing"
        );
        let description = css
            .split(".device-session-description {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default();
        for measured in [
            "color: var(--t-font-color-light)",
            "font-weight: var(--t-font-weight-regular)",
            "line-height: var(--t-text-line-height-lg)",
            "padding-left: var(--t-spacing-1)",
        ] {
            assert!(
                description.contains(measured),
                "description rule missing {measured}: {description}"
            );
        }
        let status = css
            .split(".device-session-status {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default();
        for measured in [
            "border-radius: var(--t-border-radius-pill)",
            "height: var(--t-spacing-5)",
            "gap: var(--t-spacing-1)",
            "padding: 0 var(--t-spacing-2)",
        ] {
            assert!(
                status.contains(measured),
                "status rule missing {measured}: {status}"
            );
        }
        assert!(
            css.contains("background: var(--t-tag-background-turquoise)")
                && css.contains("color: var(--t-tag-text-turquoise)"),
            "turquoise status tokens missing"
        );
        let menu = css
            .split(".device-session-menu {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default();
        for measured in ["height: 24px", "width: 24px", "padding: 0"] {
            assert!(
                menu.contains(measured),
                "menu rule missing {measured}: {menu}"
            );
        }
    }

    #[test]
    fn members_tabs_render_team_invite_roles_with_icons() {
        let labels: Vec<&str> = MEMBERS_TABS.iter().map(|tab| tab.label()).collect();
        assert_eq!(labels, ["Team", "Invite", "Roles"]);
        for tab in MEMBERS_TABS {
            assert!(!tab.icon().is_empty(), "{:?} tab has no icon", tab);
        }
        assert_eq!(MEMBERS_TABS[0].icon(), "users");
        assert_eq!(MEMBERS_TABS[1].icon(), "mail");
        assert_eq!(MEMBERS_TABS[2].icon(), "lock");
    }

    #[test]
    fn member_display_name_joins_trimmed_name_parts() {
        assert_eq!(
            member_display_name(&serde_json::json!({
                "name": { "firstName": " Ada ", "lastName": "Lovelace" }
            })),
            "Ada Lovelace"
        );
        assert_eq!(
            member_display_name(&serde_json::json!({
                "name": { "firstName": "Ada", "lastName": "" }
            })),
            "Ada"
        );
        assert_eq!(member_display_name(&serde_json::json!({})), "");
    }

    fn rule_declaring(css: &str, selector: &str, declaration: &str) -> String {
        css.split(&format!("{selector} {{"))
            .skip(1)
            .filter_map(|rest| rest.split('}').next())
            .find(|body| body.contains(declaration))
            .unwrap_or_default()
            .trim()
            .to_string()
    }

    #[test]
    fn members_and_roles_tables_carry_the_measured_reference_geometry() {
        let css = include_str!("../assets/settings-leaf.css");
        let search = css
            .split(".members-search {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default();
        for measured in [
            "height: 32px",
            "border: 1px solid var(--t-border-color-medium)",
            "border-radius: var(--t-border-radius-md)",
        ] {
            assert!(search.contains(measured), "search rule missing {measured}");
        }
        for selector in [".members-table-header", ".members-row"] {
            let rule = rule_declaring(css, selector, "grid-template-columns");
            assert!(
                rule.contains("grid-template-columns: 150px 506px 40px"),
                "{selector} grid wrong: {rule}"
            );
        }
        for selector in [".roles-table-header", ".roles-row"] {
            let rule = rule_declaring(css, selector, "grid-template-columns");
            assert!(
                rule.contains("grid-template-columns: 332px 156px 156px 52px"),
                "{selector} grid wrong: {rule}"
            );
        }
        let chip = css
            .split(".roles-app-chip {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default();
        let media = css
            .split(".roles-app-chip-media {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default();
        let image = css
            .split(".roles-app-chip-image {")
            .nth(1)
            .and_then(|rest| rest.split('}').next())
            .unwrap_or_default();
        assert!(
            chip.contains("font-size: var(--t-font-size-sm)")
                && chip.contains("display: inline-block"),
            "app chip should be flat text: {chip}"
        );
        assert!(
            !chip.contains("border-radius:") && !chip.contains("background:"),
            "app chip should not be a filled pill: {chip}"
        );
        assert!(
            media.contains("width: 16px")
                && media.contains("height: 16px")
                && image.contains("border-radius: var(--t-border-radius-xs)"),
            "app chip geometry wrong: {media} / {image}"
        );
    }

    #[test]
    fn ai_chatgpt_open_link_carries_the_reference_app_segment() {
        let (name, badge, action, icon, description, href) = AI_QUICK_INSTALL[0];
        assert_eq!(
            (name, badge, action, icon),
            ("ChatGPT", "Official app", "Open", "external-link")
        );
        assert_eq!(
            description,
            "Open Twenty's official ChatGPT integration for your workspace."
        );
        assert_eq!(
            href, "https://chatgpt.com/apps/twenty/asdk_app_6a0ac8d7e28c8191a58ea65bb0ca3d5c",
            "reference ships this literal as MCP_SETUP.chatGptTwentyAppUrl"
        );
    }

    #[test]
    fn ai_manual_config_bearer_value_carries_the_reference_nbsp() {
        let source = include_str!("settings.rs");
        let editor = source
            .split("fn McpConfigEditor")
            .nth(1)
            .and_then(|rest| rest.split("fn LeafTabs").next())
            .unwrap_or_default();
        assert!(
            editor.contains("Bearer\\u{00A0}<YOUR_API_KEY>"),
            "the visible Authorization value renders U+00A0 to match the reference Monaco DOM"
        );
        assert!(
            !editor.contains("Bearer <YOUR_API_KEY>"),
            "the visible code token must not regress to a plain space"
        );
    }

    #[test]
    fn layout_stats_read_the_reference_verified_roots() {
        let rows = [
            (
                LAYOUT_NAVIGATION_MENU_ITEMS_QUERY,
                "query { navigationMenuItems { id } }",
                "\"navigationMenuItems\"",
            ),
            (
                LAYOUT_VIEWS_QUERY,
                "query { getViews { id } }",
                "\"getViews\"",
            ),
            (
                LAYOUT_PAGE_LAYOUTS_QUERY,
                "query { getPageLayouts { id } }",
                "\"getPageLayouts\"",
            ),
            (
                FRONT_COMPONENTS_QUERY,
                "query { frontComponents { id } }",
                "\"frontComponents\"",
            ),
        ];
        let source = include_str!("settings.rs");
        let loaders = source
            .split("async fn load_layout_counts")
            .nth(1)
            .and_then(|rest| rest.split("fn LayoutOverviewCounts").next())
            .unwrap_or_default();
        for (query, reference_shape, root) in rows {
            assert_eq!(query, reference_shape);
            assert!(
                !query.contains("paging") && !query.contains("totalCount"),
                "the reference declares {root} as an argument-less array root"
            );
            assert!(loaders.contains(root), "missing {root} in {loaders}");
        }
        assert!(
            loaders.contains("load_collection_count(token, \"commandMenuItems\")"),
            "the arg-less command list is capped by the server default page size: {loaders}"
        );
        let stats = source
            .split("fn LayoutOverviewCounts")
            .nth(1)
            .and_then(|rest| rest.split("fn LayoutSettings").next())
            .unwrap_or_default();
        assert!(
            stats.contains("counts.get().4"),
            "widgets must render the queried count: {stats}"
        );
        assert!(
            !stats.contains("String::from(\"0\")"),
            "no layout stat may stay a literal: {stats}"
        );
    }
}
