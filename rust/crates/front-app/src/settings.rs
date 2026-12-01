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
use front_ui::icons::Icon;
use front_ui::tokens::Scheme;
use leptos::prelude::*;
use leptos_router::components::A;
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
use crate::records::WorkspaceMetadata;

const CURRENT_USER_QUERY: &str = "query { currentUser { id email firstName lastName isEmailVerified locale timeZone dateFormat timeFormat numberFormat colorScheme uiScale openRecordIn calendarStartDay currentUserWorkspace { permissionFlags objectRecordsPermissions { objectMetadataId canCreateAllRecords canUpdateAllRecords canDestroyAllRecords uneditableFields rowLevelRecordsPermissions { canCreateRecords canUpdateRecords canDestroyRecords uneditableFields } } } } }";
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
) -> SettingsSection {
    parse_settings_section(rest)
        .filter(|section| section_allowed(*section, permissions, config))
        .unwrap_or_else(|| {
            allowed_settings_sections(permissions, config)
                .first()
                .copied()
                .unwrap_or(SettingsSection::Experience)
        })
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
    let user = response
        .get("currentUser")
        .filter(|user| user.is_object())
        .cloned()
        .ok_or_else(|| String::from("Current user was not returned"))?;
    let permissions = PermissionContext::from_current_user(&user);
    Ok((user, permissions))
}

#[component]
pub fn SettingsPage() -> impl IntoView {
    let params = use_params_map();
    let navigate = use_navigate();
    let navigate_for_effect = navigate.clone();
    let auth = expect_context::<AuthState>();
    let access = expect_context::<WorkspaceAccess>();
    let permissions = RwSignal::new(None::<PermissionContext>);
    let user = RwSignal::new(None::<Value>);
    let loading = RwSignal::new(true);
    let error = RwSignal::new(None::<String>);
    let generation = RwSignal::new(0_u32);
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
        let requested = parse_settings_section(&rest);
        let config = access.config.get();
        let resolved = resolve_settings_section(&rest, permissions.get().as_ref(), &config);
        if requested != Some(resolved) {
            navigate_for_effect(resolved.route(), Default::default());
        }
    });

    let current_section = move || {
        let rest = params.get().get("rest").unwrap_or_default();
        let requested = parse_settings_section(&rest);
        let config = access.config.get();
        let resolved = resolve_settings_section(&rest, permissions.get().as_ref(), &config);
        (requested == Some(resolved)).then_some(resolved)
    };

    let auth_state = expect_context::<AuthState>();
    let navigate_for_signout = navigate.clone();
    let sign_out = move |_: web_sys::MouseEvent| {
        auth_state.sign_out();
        navigate_for_signout("/welcome", Default::default());
    };

    view! {
        <div class="settings-page">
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
                                <span class="settings-breadcrumb-current">{section.label()}</span>
                            </nav>
                            <h1 class="settings-page-title">{section.label()}</h1>
                        </header>
                        {(section == SettingsSection::Developers).then(|| view! { <DevelopersTabs /> })}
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
                            ExperienceSettings().into_any()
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
                                SettingsSection::Experience => ExperienceSettings().into_any(),
                                SettingsSection::Community => CommunitySettings().into_any(),
                                SettingsSection::Developers => DevelopersSettings().into_any(),
                                _ => view! { <UnavailableSettings /> }.into_any(),
                            }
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

#[component]
fn ProfileSettings(user: RwSignal<Option<Value>>) -> impl IntoView {
    view! {
        {move || match user.get() {
            Some(user) => {
                let first_name = profile_field(&user, "firstName");
                let last_name = profile_field(&user, "lastName");
                let email = profile_field(&user, "email");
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
                                        "Upload"
                                    </button>
                                    <button class="t-button" type="button">
                                        <Icon name="trash" size=16 />
                                        "Remove"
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
                        <button class="t-button" type="button">"Change Password"</button>
                    </ProfileSection>
                    <ProfileSection
                        title="Devices"
                        description="Devices with an active session on your account"
                    />
                    <ProfileSection
                        title="Danger zone"
                        description="Delete account and all the associated data"
                    >
                        <div class="profile-danger-actions">
                            <button class="t-button t-button-danger" type="button">
                                "Delete account"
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

#[component]
fn ExperienceSettings() -> impl IntoView {
    let theme = expect_context::<RwSignal<Scheme>>();
    view! {
        <p class="settings-section-description">"Choose how Nudge appears on this device."</p>
        <label class="record-field-editor">
            "Theme"
            <select
                class="t-input"
                aria-label="Theme"
                on:change=move |event| {
                    let value = event
                        .target()
                        .and_then(|target| target.dyn_into::<web_sys::HtmlSelectElement>().ok())
                        .map(|select| select.value())
                        .unwrap_or_default();
                    let next = if value == "dark" { Scheme::Dark } else { Scheme::Light };
                    theme.set(next);
                    write_storage(THEME_STORAGE_KEY, next.as_str());
                }
            >
                <option value="light" selected=move || theme.get() == Scheme::Light>"Light"</option>
                <option value="dark" selected=move || theme.get() == Scheme::Dark>"Dark"</option>
            </select>
        </label>
    }
}

fn object_label(object: &ObjectMetadata) -> String {
    if object.label_plural.is_empty() {
        object.name_plural.clone()
    } else {
        object.label_plural.clone()
    }
}

#[component]
fn DataModelSettings() -> impl IntoView {
    let params = use_params_map();
    let auth = expect_context::<AuthState>();
    let access = expect_context::<WorkspaceAccess>();
    let metadata_cache = expect_context::<WorkspaceMetadata>();
    let objects = RwSignal::new(Vec::<ObjectMetadata>::new());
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
        error.set(None);
        loading.set(true);
        let metadata_cache = metadata_cache.clone();
        crate::app::spawn_scoped(async move {
            let result = metadata_cache.load(&token).await;
            if generation.get_untracked() != current_generation {
                return;
            }
            match result {
                Ok(metadata) => objects.set(
                    metadata
                        .objects
                        .into_iter()
                        .filter(|object| object.is_active)
                        .collect(),
                ),
                Err(message) => error.set(Some(message)),
            }
            loading.set(false);
        });
    });

    view! {
        <p class="settings-section-description">"Active objects in this workspace."</p>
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
                    view! {
                        <div class="record-duplicates-list">
                            <For
                                each=move || objects.get()
                                key=|object| object.id.clone()
                                let(object)
                            >
                                <div class="record-duplicates-row">
                                    {
                                        let object_route = format!("/objects/{}", object.name_plural);
                                        let rules_route = format!("/settings/objects/{}/validation-rules", object.name_plural);
                                        let label = object_label(&object);
                                        view! {
                                            <A href=object_route>{label}</A>
                                            <A href=rules_route>"Validation rules"</A>
                                        }
                                    }
                                </div>
                            </For>
                        </div>
                    }.into_any()
                }
            }
        }}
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
fn DevelopersHero() -> impl IntoView {
    let open_demo = move |_| {
        if let Some(window) = web_sys::window() {
            let _ = window.open_with_url_and_target_and_features(
                API_DEMO_VIDEO_URL,
                "_blank",
                "noreferrer",
            );
        }
    };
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
                <div class="settings-hero-overlay">
                    <button
                        class="settings-hero-play"
                        type="button"
                        aria-label="Watch API demo"
                        on:click=open_demo
                    >
                        <Icon name="player-play" size=16 />
                    </button>
                </div>
            </div>
        </div>
    }
}

#[component]
fn DevelopersSettings() -> impl IntoView {
    view! {
        <DevelopersHero />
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
                        "Launch"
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
    fn section_gating_keeps_profile_experience_and_community_open_and_fails_closed_without_flags() {
        let config = ClientConfig::default();
        for section in SettingsSection::ALL {
            assert_eq!(
                section_allowed(section, None, &config),
                matches!(
                    section,
                    SettingsSection::Profile
                        | SettingsSection::Experience
                        | SettingsSection::Community
                )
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
            (SettingsSection::Ai, "AI"),
            (SettingsSection::Communication, "CONNECTED_ACCOUNTS"),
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
                SettingsSection::Community
            ]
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
            "AI",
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
                ("Other", vec!["Community"]),
            ]
        );
        assert!(groups
            .iter()
            .all(|(_, sections)| !sections.contains(&SettingsSection::Roles)));
    }

    #[test]
    fn invalid_and_denied_leaves_fall_back_to_the_first_allowed_section() {
        let config = ClientConfig::default();
        let access = permissions(&["PROFILE_INFORMATION", "ROLES", "API_KEYS_AND_WEBHOOKS"]);
        assert_eq!(
            resolve_settings_section("missing", Some(&access), &config),
            SettingsSection::Profile
        );
        assert_eq!(
            resolve_settings_section("members", Some(&access), &config),
            SettingsSection::Profile
        );
        assert_eq!(
            resolve_settings_section("developers", Some(&access), &config),
            SettingsSection::Developers
        );
        assert_eq!(
            resolve_settings_section("members", None, &config),
            SettingsSection::Profile
        );
        assert_eq!(
            resolve_settings_section("", Some(&permissions(&["PROFILE_INFORMATION"])), &config),
            SettingsSection::Profile
        );
    }
}
