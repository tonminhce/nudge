use front_core::access_context::PermissionContext;
use front_core::access_context::SettingsSection;
use front_core::client::BrowserGraphQLClient;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::favicon::image_absolute_uri;
use front_core::projection::ObjectMetadata;
use front_ui::components::get_avatar_initial;
use front_ui::components::Avatar;
use front_ui::components::AvatarShape;
use front_ui::components::AvatarSize;
use front_ui::components::Popover;
use front_ui::components::Tooltip;
use front_ui::components::TooltipSide;
use front_ui::components::{PopoverKind, PopoverPlacement};
use front_ui::components::{Toast, ToastTone, ToastViewport};
use front_ui::icons::color::object_icon_color;
use front_ui::icons::color::FONT_SECONDARY;
use front_ui::icons::color::FONT_TERTIARY;
use front_ui::icons::icon_def;
use front_ui::icons::object_icon;
use front_ui::icons::render_icon;
use front_ui::icons::Icon;
use front_ui::icons::IconBell;
use front_ui::icons::IconChevronDown;
use front_ui::icons::IconHome;
use front_ui::icons::IconSearch;
use front_ui::icons::IconSettings;
use front_ui::icons::IconStroke;
use front_ui::icons::IconUser;
use front_ui::tokens::Scheme;
use leptos::children::ChildrenFn;
use leptos::children::ToChildren;
use leptos::prelude::*;
use leptos_router::components::Outlet;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_url;
use serde_json::Value;

use crate::app::current_origin;
use crate::app::read_storage;
use crate::app::resolve_theme;
use crate::app::server_url;
use crate::app::write_storage;
use crate::app::AuthState;
use crate::app::WorkspaceAccess;
use crate::auth::fetch_current_user;
use crate::auth::ThemeToggle;
use crate::head::PageHead;
use crate::records::WorkspaceMetadata;
use crate::side_panel::RoutedRecordSidePanel;

pub type ToastEntry = (u32, String, ToastTone);

const LOGO_LIGHT: &str = include_str!("../assets/nudge-logo-light.svg");
const LOGO_DARK: &str = include_str!("../assets/nudge-logo-dark.svg");

fn navigation_icon(object: &ObjectMetadata) -> String {
    let name = object
        .icon
        .as_deref()
        .filter(|icon| !icon.is_empty())
        .or_else(|| object_icon(&object.name_singular))
        .unwrap_or("file");
    let color = object_icon_color(&object.name_singular, None, object.is_system);
    icon_def(name)
        .or_else(|| icon_def("file"))
        .map(|def| render_icon(def, 16, IconStroke::Md, &color))
        .unwrap_or_default()
}

fn visible_navigation_objects(objects: Vec<ObjectMetadata>) -> Vec<ObjectMetadata> {
    let mut objects = objects
        .into_iter()
        .filter(|object| object.is_active && !object.is_remote && !object.is_system)
        .collect::<Vec<_>>();
    objects.sort_by(|left, right| left.label_plural.cmp(&right.label_plural));
    objects
}

fn drawer_tab_matches_path(path: &str) -> &'static str {
    if path.starts_with("/settings") {
        "settings"
    } else {
        "home"
    }
}

fn is_bare_view_path(path: &str, is_settings: bool) -> bool {
    is_settings
        || path.starts_with("/workflows")
        || path.starts_with("/agents")
        || path.starts_with("/chat")
}

fn drawer_is_collapsed_signal() -> RwSignal<bool> {
    let collapsed = RwSignal::new(false);
    #[cfg(target_arch = "wasm32")]
    {
        use leptos::wasm_bindgen::closure::Closure;
        use leptos::wasm_bindgen::JsCast;
        let media = web_sys::window()
            .and_then(|window| window.match_media("(max-width: 768px)").ok().flatten());
        if let Some(media) = media {
            collapsed.set(media.matches());
            let media_for_change = media.clone();
            let callback = Closure::wrap(Box::new(move |_: web_sys::Event| {
                collapsed.set(media_for_change.matches());
            }) as Box<dyn FnMut(web_sys::Event)>);
            let _ =
                media.add_event_listener_with_callback("change", callback.as_ref().unchecked_ref());
            callback.forget();
        }
    }
    collapsed
}

#[component]
fn DrawerTab(
    label: &'static str,
    #[prop(into)] active: Signal<bool>,
    #[prop(into)] collapsed: Signal<bool>,
    #[prop(into)] select: Callback<(), ()>,
    children: ChildrenFn,
) -> impl IntoView {
    let tooltip_content = label.to_string();
    let render_button = {
        let icon = children.clone();
        move || {
            let icon = icon.clone();
            view! {
                <button
                    type="button"
                    class="drawer-tab"
                    class:is-active=move || active.get()
                    aria-label=label
                    aria-current=move || active.get().then_some("true")
                    on:click=move |_| select.run(())
                >
                    <span class="drawer-tab-icon">{icon()}</span>
                    <span class="drawer-tab-label">{label}</span>
                </button>
            }
            .into_any()
        }
    };
    view! {
        <Show
            when=move || collapsed.get()
            fallback={
                let render = render_button.clone();
                move || render()
            }
        >
            <Tooltip
                trigger={
                    let render = render_button.clone();
                    render()
                }
                content=tooltip_content.clone()
                side=TooltipSide::Right
            />
        </Show>
    }
}

const DEFAULT_WORKSPACE_NAME: &str = "Nudge workspace";
const THEME_STORAGE_KEY: &str = "nudge.theme";
const OPEN_RECORD_STORAGE_KEY: &str = "nudge.open_record_in";
const WORKSPACE_NAME_QUERY: &str = r#"query PublicWorkspaceData($origin: String!) { getPublicWorkspaceDataByDomain(origin: $origin) { id displayName } }"#;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WorkspaceMenuPage {
    Root,
    Themes,
    OpenIn,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAction {
    OpenThemes,
    OpenOpenIn,
    Back,
    Theme(ThemeChoice),
    OpenTarget(OpenTarget),
    Invite,
    Settings,
    CreateWorkspace,
    SignOut,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MenuRowKind {
    #[default]
    Item,
    Choice,
    Back,
}

impl MenuRowKind {
    pub fn role(self) -> Option<&'static str> {
        match self {
            MenuRowKind::Item => Some("menuitem"),
            MenuRowKind::Choice | MenuRowKind::Back => None,
        }
    }

    pub fn indicator(self) -> &'static str {
        match self {
            MenuRowKind::Choice => "check",
            MenuRowKind::Item | MenuRowKind::Back => "none",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeChoice {
    System,
    Dark,
    Light,
}

impl ThemeChoice {
    pub fn from_text(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "system" => Some(Self::System),
            "dark" => Some(Self::Dark),
            "light" => Some(Self::Light),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ThemeChoice::System => "System",
            ThemeChoice::Dark => "Dark",
            ThemeChoice::Light => "Light",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            ThemeChoice::System => "sun-moon",
            ThemeChoice::Dark => "moon",
            ThemeChoice::Light => "sun",
        }
    }

    pub fn storage_value(self) -> &'static str {
        match self {
            ThemeChoice::System => "system",
            ThemeChoice::Dark => "dark",
            ThemeChoice::Light => "light",
        }
    }
}

pub const THEME_CHOICES: [ThemeChoice; 3] =
    [ThemeChoice::System, ThemeChoice::Dark, ThemeChoice::Light];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpenTarget {
    SidePanel,
    FullPage,
}

impl OpenTarget {
    pub fn from_text(text: &str) -> Option<Self> {
        match text
            .trim()
            .to_ascii_lowercase()
            .replace([' ', '_', '-'], "")
            .as_str()
        {
            "sidepanel" => Some(Self::SidePanel),
            "fullpage" | "recordpage" => Some(Self::FullPage),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            OpenTarget::SidePanel => "Side panel",
            OpenTarget::FullPage => "Full page",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            OpenTarget::SidePanel => "layout-sidebar-right",
            OpenTarget::FullPage => "address-book",
        }
    }

    pub fn storage_value(self) -> &'static str {
        match self {
            OpenTarget::SidePanel => "SIDE_PANEL",
            OpenTarget::FullPage => "RECORD_PAGE",
        }
    }
}

pub const OPEN_TARGETS: [OpenTarget; 2] = [OpenTarget::SidePanel, OpenTarget::FullPage];

fn workspace_display_name(response: &Value) -> Option<String> {
    response
        .get("getPublicWorkspaceDataByDomain")?
        .get("displayName")?
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
}

async fn fetch_workspace_display_name(base_url: &str, origin: &str) -> Option<String> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            base_url,
            WORKSPACE_NAME_QUERY,
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("PublicWorkspaceData")
                .variables(serde_json::json!({ "origin": Value::String(origin.to_string()) })),
        )
        .await
        .ok()?;
    workspace_display_name(&response)
}

fn theme_choice_from(stored: Option<&str>) -> ThemeChoice {
    stored
        .and_then(ThemeChoice::from_text)
        .unwrap_or(ThemeChoice::System)
}

fn open_target_from(stored: Option<&str>) -> OpenTarget {
    stored
        .and_then(OpenTarget::from_text)
        .unwrap_or(OpenTarget::SidePanel)
}

fn avatar_image_url(logo: &str, base_url: &str) -> String {
    if logo.trim().is_empty() {
        return String::new();
    }
    image_absolute_uri(logo, base_url).unwrap_or_default()
}

fn menu_icon(name: &str, size: u16, stroke: IconStroke) -> String {
    icon_def(name)
        .or_else(|| icon_def("file"))
        .map(|def| render_icon(def, size, stroke, "currentColor"))
        .unwrap_or_default()
}

#[cfg(target_arch = "wasm32")]
fn rove_menu(event: &web_sys::KeyboardEvent) {
    use leptos::wasm_bindgen::JsCast;

    let key = event.key();
    if !matches!(key.as_str(), "ArrowDown" | "ArrowUp" | "Home" | "End") {
        return;
    }
    let Some(container) = event
        .current_target()
        .and_then(|target| target.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    let Ok(nodes) = container.query_selector_all("[data-dropdown-item]") else {
        return;
    };
    let items: Vec<web_sys::HtmlElement> = (0..nodes.length())
        .filter_map(|index| nodes.item(index))
        .filter_map(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
        .collect();
    if items.is_empty() {
        return;
    }
    let active = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.active_element());
    let active_node = active
        .as_ref()
        .map(|element| -> &web_sys::Node { element.unchecked_ref() });
    let current = items
        .iter()
        .position(|item| item.contains(active_node))
        .unwrap_or(0);
    let last = items.len() - 1;
    let next = match key.as_str() {
        "ArrowDown" => {
            if current == last {
                0
            } else {
                current + 1
            }
        }
        "ArrowUp" => {
            if current == 0 {
                last
            } else {
                current - 1
            }
        }
        "Home" => 0,
        _ => last,
    };
    event.prevent_default();
    event.stop_propagation();
    for (index, item) in items.iter().enumerate() {
        let _ = item.set_attribute("tabindex", if index == next { "0" } else { "-1" });
    }
    let _ = items[next].focus();
}

#[cfg(not(target_arch = "wasm32"))]
fn rove_menu(event: &web_sys::KeyboardEvent) {
    let _ = event;
}

#[component]
fn WorkspaceMenuRow(
    icon: &'static str,
    label: &'static str,
    action: MenuAction,
    on_select: Callback<MenuAction>,
    #[prop(optional)] description: Option<&'static str>,
    #[prop(optional)] submenu_page: Option<&'static str>,
    #[prop(optional)] selected: bool,
    #[prop(optional)] kind: MenuRowKind,
    #[prop(optional)] autofocus: bool,
    #[prop(default = "-1")] tabindex: &'static str,
    #[prop(optional, into)] href: Option<String>,
) -> impl IntoView {
    let row_icon = menu_icon(icon, 16, IconStroke::Sm);
    let submenu_icon = submenu_page.map(|_| menu_icon("chevron-right", 14, IconStroke::Md));
    let check_icon = selected.then(|| menu_icon("check", 16, IconStroke::Md));
    let row_label = label.to_string();
    let is_back = kind == MenuRowKind::Back;
    let is_choice = kind == MenuRowKind::Choice;
    let role = kind.role();
    let indicator = kind.indicator();
    let pressed = is_choice.then(|| selected.to_string());
    let link = href.clone();
    let row_data = move |event: web_sys::MouseEvent| {
        if link.is_some() {
            event.prevent_default();
        }
        on_select.run(action);
    };
    let icon_html = row_icon.clone();
    let label_html = row_label.clone();
    let row_body = view! {
        <span class="t-menu-itemStartIcon" inner_html=row_icon></span>
        <span class="t-menu-itemLabel workspace-menu-row-label">
            <span class="workspace-menu-row-text">{row_label}</span>
            {description.map(|text| view! { <span class="workspace-menu-row-description">{text}</span> }.into_any())}
        </span>
        {submenu_icon.map(|svg| view! { <span class="t-menu-itemEnd workspace-menu-row-chevron" inner_html=svg></span> }.into_any())}
        {check_icon.map(|svg| view! { <span class="t-menu-itemEnd workspace-menu-row-check" inner_html=svg></span> }.into_any())}
    };
    match href {
        Some(target) => view! {
            <a
                class="t-menu-item workspace-menu-row"
                href=target
                data-discover="true"
                data-color="neutral"
                data-indicator=indicator
                data-dropdown-item=""
                data-actions-visibility="hover"
                data-actions-placement="auto"
                data-description-placement="inline"
                data-selection-appearance="default"
                role=role
                tabindex=tabindex
                aria-pressed=pressed
                data-selected=selected.then_some("")
                autofocus=autofocus.then_some("")
                on:click=row_data
            >
                <span class="t-menu-itemStartIcon" inner_html=icon_html></span>
                <span class="t-menu-itemLabel workspace-menu-row-label">
                    <span class="workspace-menu-row-text">{label_html}</span>
                </span>
            </a>
        }
        .into_any(),
        None => view! {
            <button
                type="button"
                class="t-menu-item workspace-menu-row"
                class:workspace-menu-back=is_back
                role=role
                tabindex=tabindex
                aria-pressed=pressed
                data-color="neutral"
                data-indicator=indicator
                data-dropdown-item=""
                data-dropdown-back=is_back.then_some("")
                data-actions-visibility="hover"
                data-actions-placement="auto"
                data-description-placement="inline"
                data-selection-appearance="default"
                data-selected=selected.then_some("")
                data-dropdown-page=submenu_page
                autofocus=autofocus.then_some("")
                on:click=row_data
            >
                {row_body}
            </button>
        }
        .into_any(),
    }
}

#[component]
pub fn WorkspaceSwitcher(#[prop(into)] collapsed: Signal<bool>) -> impl IntoView {
    let access = expect_context::<WorkspaceAccess>();
    let auth = expect_context::<AuthState>();
    let head = expect_context::<PageHead>();
    let theme = expect_context::<RwSignal<Scheme>>();
    let navigate = use_navigate();
    let open = RwSignal::new(false);
    let page = RwSignal::new(WorkspaceMenuPage::Root);
    let more_open = RwSignal::new(false);
    let display_name = RwSignal::new(DEFAULT_WORKSPACE_NAME.to_string());
    let multi_workspace = Memo::new(move |_| access.config.get().is_multi_workspace_enabled);
    let menu_logo = Memo::new(move |_| {
        let logo = head.workspace_logo.get().unwrap_or_default();
        avatar_image_url(&logo, &server_url())
    });
    let theme_choice = RwSignal::new(theme_choice_from(
        read_storage(THEME_STORAGE_KEY).as_deref(),
    ));
    let open_target = RwSignal::new(open_target_from(
        read_storage(OPEN_RECORD_STORAGE_KEY).as_deref(),
    ));

    Effect::new(move |_| {
        let query_base_url = server_url();
        let origin = current_origin();
        crate::app::spawn_scoped(async move {
            if let Some(name) = fetch_workspace_display_name(&query_base_url, &origin).await {
                display_name.set(name);
            }
        });
    });

    let request_open = Callback::new(move |next: bool| {
        open.set(next);
        if !next {
            page.set(WorkspaceMenuPage::Root);
            more_open.set(false);
        }
    });
    let select = Callback::new(move |action: MenuAction| match action {
        MenuAction::OpenThemes => page.set(WorkspaceMenuPage::Themes),
        MenuAction::OpenOpenIn => page.set(WorkspaceMenuPage::OpenIn),
        MenuAction::Back => page.set(WorkspaceMenuPage::Root),
        MenuAction::Theme(choice) => {
            write_storage(THEME_STORAGE_KEY, choice.storage_value());
            theme_choice.set(choice);
            theme.set(resolve_theme(Some(choice.storage_value())));
        }
        MenuAction::OpenTarget(target) => {
            write_storage(OPEN_RECORD_STORAGE_KEY, target.storage_value());
            open_target.set(target);
        }
        MenuAction::Invite => {
            request_open.run(false);
            navigate(
                &format!("{}#invite", SettingsSection::Members.route()),
                Default::default(),
            );
        }
        MenuAction::Settings => {
            request_open.run(false);
            navigate(SettingsSection::Profile.route(), Default::default());
        }
        MenuAction::CreateWorkspace => {
            request_open.run(false);
            navigate("/welcome?action=create-new-workspace", Default::default());
        }
        MenuAction::SignOut => {
            request_open.run(false);
            auth.sign_out();
            navigate("/welcome", Default::default());
        }
    });
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let current = page.get();
        if current == WorkspaceMenuPage::Root {
            return;
        }
        request_animation_frame(move || {
            use leptos::wasm_bindgen::JsCast;
            let element = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| {
                    document
                        .query_selector(".workspace-switcher-popover [data-selected]")
                        .ok()
                        .flatten()
                });
            if let Some(html) =
                element.and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
            {
                let _ = html.focus();
            }
        });
    });

    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        if !more_open.get() {
            return;
        }
        request_animation_frame(move || {
            use leptos::wasm_bindgen::JsCast;
            let element = web_sys::window()
                .and_then(|window| window.document())
                .and_then(|document| {
                    document
                        .query_selector(".workspace-menu-nested [data-selected]")
                        .ok()
                        .flatten()
                        .or_else(|| {
                            document
                                .query_selector(".workspace-menu-nested [data-dropdown-item]")
                                .ok()
                                .flatten()
                        })
                });
            if let Some(html) =
                element.and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
            {
                let _ = html.focus();
            }
        });
    });

    let toggle_more = {
        let more_open_for_toggle = more_open;
        move |_: web_sys::MouseEvent| more_open_for_toggle.update(|more| *more = !*more)
    };
    let show_open_in = move || !collapsed.get();

    view! {
        <Popover
            open=move || open.get()
            on_open_change=request_open
            kind=PopoverKind::Menu
            native_button=false
            placement=PopoverPlacement::BottomStart
            side_offset=-31.0
            align_offset=5.0
            class="workspace-switcher-popover"
            trigger=view! {
                <div class="workspace-switcher" data-testid="workspace-dropdown">
                    {move || {
                        let name = display_name.get();
                        view! {
                            <Avatar
                                name=name.clone()
                                color_seed=get_avatar_initial(&name)
                                size=AvatarSize::Md
                                shape=AvatarShape::Square
                                image_url=menu_logo.get()
                            />
                        }
                    }}
                    <span class="workspace-switcher-label">
                        {move || display_name.get()}
                    </span>
                    <IconChevronDown size=16 color=FONT_TERTIARY />
                </div>
            }
            .into_any()
            content=ChildrenFn::to_children(move || {
                let current_theme = theme_choice.get();
                let current_target = open_target.get();
                let header = {
                    let name_for_header = display_name;
                    let more_open_for_header = more_open;
                    let page_for_header = page;
                    view! {
                        <Show when=move || page_for_header.get() == WorkspaceMenuPage::Root>
                        <div class="workspace-menu-header">
                            {move || {
                                let name = name_for_header.get();
                                view! {
                                    <Avatar
                                        name=name.clone()
                                        color_seed=get_avatar_initial(&name)
                                        size=AvatarSize::Md
                                        shape=AvatarShape::Square
                                        image_url=menu_logo.get()
                                    />
                                }
                            }}
                            <div class="workspace-menu-title">{move || display_name.get()}</div>
                            <button
                                type="button"
                                class="workspace-menu-more"
                                aria-label="More options"
                                aria-haspopup="menu"
                                aria-expanded=move || more_open_for_header.get().to_string()
                                on:click=toggle_more
                            >
                                <span
                                    class="workspace-menu-more-icon"
                                    inner_html=menu_icon("dots-vertical", 14, IconStroke::Sm)
                                ></span>
                            </button>
                        </div>
                        </Show>
                    }
                    .into_any()
                };
                let more_panel = {
                    let multi_for_more = multi_workspace;
                    let select_for_more = select;
                    view! {
                        <Show when=move || more_open.get()>
                            <div
                                class="workspace-menu-nested"
                                role="menu"
                                aria-label="More options"
                                on:keydown=move |event| rove_menu(&event)
                            >
                                <div class="workspace-menu-section">
                                    <Show when=move || multi_for_more.get()>
                                        <WorkspaceMenuRow
                                            icon="plus"
                                            label="Create Workspace"
                                            action=MenuAction::CreateWorkspace
                                            on_select=select_for_more
                                        />
                                    </Show>
                                    <WorkspaceMenuRow
                                        icon="logout"
                                        label="Log out"
                                        action=MenuAction::SignOut
                                        on_select=select_for_more
                                        autofocus=true
                                        tabindex="0"
                                    />
                                </div>
                            </div>
                        </Show>
                    }
                    .into_any()
                };
                let body = match page.get() {
                    WorkspaceMenuPage::Root => view! {
                        <div class="workspace-menu-section">
                            <Show when=move || collapsed.get()>
                                <WorkspaceMenuRow
                                    icon="settings"
                                    label="Settings"
                                    action=MenuAction::Settings
                                    on_select=select
                                    autofocus=collapsed.get()
                                    tabindex=if collapsed.get() { "0" } else { "-1" }
                                />
                            </Show>
                            <WorkspaceMenuRow
                                icon=current_theme.icon()
                                label="Theme"
                                description=current_theme.label()
                                submenu_page="themes"
                                action=MenuAction::OpenThemes
                                on_select=select
                                autofocus=!collapsed.get()
                                tabindex=if collapsed.get() { "-1" } else { "0" }
                            />
                            <Show when=show_open_in>
                                <WorkspaceMenuRow
                                    icon=current_target.icon()
                                    label="Open in"
                                    description=current_target.label()
                                    submenu_page="open-record-in"
                                    action=MenuAction::OpenOpenIn
                                    on_select=select
                                    tabindex="-1"
                                />
                            </Show>
                            <WorkspaceMenuRow
                                icon="user-plus"
                                label="Invite user"
                                action=MenuAction::Invite
                                on_select=select
                                href=format!("{}#invite", SettingsSection::Members.route())
                                tabindex="-1"
                            />
                        </div>
                    }
                        .into_any(),
                    WorkspaceMenuPage::Themes => view! {
                        <>
                            <WorkspaceMenuRow
                                icon="chevron-left"
                                label="Theme"
                                action=MenuAction::Back
                                on_select=select
                                kind=MenuRowKind::Back
                            />
                            <div class="workspace-menu-section">
                                {THEME_CHOICES
                                    .iter()
                                    .map(|choice| {
                                        let is_current = current_theme == *choice;
                                        view! {
                                            <WorkspaceMenuRow
                                                icon=choice.icon()
                                                label=choice.label()
                                                action=MenuAction::Theme(*choice)
                                                on_select=select
                                                kind=MenuRowKind::Choice
                                                selected=is_current
                                                autofocus=is_current
                                                tabindex=if is_current { "0" } else { "-1" }
                                            />
                                        }
                                    })
                                    .collect::<Vec<_>>()}
                            </div>
                        </>
                    }
                        .into_any(),
                    WorkspaceMenuPage::OpenIn => view! {
                        <>
                            <WorkspaceMenuRow
                                icon="chevron-left"
                                label="Open records in"
                                action=MenuAction::Back
                                on_select=select
                                kind=MenuRowKind::Back
                            />
                            <div class="workspace-menu-section">
                                {OPEN_TARGETS
                                    .iter()
                                    .map(|target| {
                                        let is_current = current_target == *target;
                                        view! {
                                            <WorkspaceMenuRow
                                                icon=target.icon()
                                                label=target.label()
                                                action=MenuAction::OpenTarget(*target)
                                                on_select=select
                                                kind=MenuRowKind::Choice
                                                selected=is_current
                                                autofocus=is_current
                                                tabindex=if is_current { "0" } else { "-1" }
                                            />
                                        }
                                    })
                                    .collect::<Vec<_>>()}
                            </div>
                        </>
                    }
                        .into_any(),
                };
                view! {
                    <div
                        class="workspace-menu"
                        role="menu"
                        on:keydown=move |event| rove_menu(&event)
                    >
                        {header}
                        {more_panel}
                        {body}
                    </div>
                }
                .into_any()
            })
        />
    }
}

const DRAWER_ICON_SIZE: u16 = 14;
const DRAWER_SEARCH_GLYPH: &str = "search";
const DRAWER_EDIT_GLYPH: &str = "tool";
const DRAWER_COLLAPSE_GLYPH: &str = "layout-sidebar-left-collapse";
const DRAWER_EXPAND_GLYPH: &str = "layout-sidebar-right-collapse";

fn drawer_toggle_glyph(collapsed: bool) -> &'static str {
    if collapsed {
        DRAWER_EXPAND_GLYPH
    } else {
        DRAWER_COLLAPSE_GLYPH
    }
}

#[component]
fn DrawerButtonIcon(name: &'static str, color: &'static str) -> impl IntoView {
    view! {
        <span class="drawer-button-icon" aria-hidden="true">
            <span>
                <Icon name=name size=DRAWER_ICON_SIZE color=color />
            </span>
        </span>
    }
}

#[component]
pub fn WorkspaceLayout() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let metadata_cache = expect_context::<WorkspaceMetadata>();
    let access = expect_context::<WorkspaceAccess>();
    let command_menu_open = expect_context::<RwSignal<bool>>();
    let theme = expect_context::<RwSignal<Scheme>>();
    let toasts = RwSignal::new(Vec::<ToastEntry>::new());
    provide_context(toasts);
    let navigate = use_navigate();
    let url = use_url();
    let is_settings_tab = Memo::new(move |_| {
        let path = url.with(|url| url.path().to_string());
        drawer_tab_matches_path(&path) == "settings"
    });
    let is_home_tab = Memo::new(move |_| !is_settings_tab.get());
    let is_bare_view = Memo::new(move |_| {
        let path = url.with(|url| url.path().to_string());
        is_bare_view_path(&path, is_settings_tab.get())
    });
    let is_record_band = Memo::new(move |_| {
        let path = url.with(|url| url.path().to_string());
        path.strip_prefix("/objects/")
            .is_some_and(|rest| !rest.is_empty() && !rest.contains('/'))
    });
    let active_nav_path = Memo::new(move |_| url.with(|url| url.path().to_string()));
    let drawer_collapsed = drawer_is_collapsed_signal();
    let navigate_for_home = navigate.clone();
    let select_home = Callback::new(move |_: ()| {
        if !is_settings_tab.get_untracked() {
            return;
        }
        navigate_for_home("/objects/people", Default::default());
    });
    let navigate_for_settings = navigate.clone();
    let select_settings = Callback::new(move |_: ()| {
        if is_settings_tab.get_untracked() {
            return;
        }
        navigate_for_settings("/settings", Default::default());
    });
    let objects = RwSignal::new(Vec::<ObjectMetadata>::new());
    let metadata_generation = RwSignal::new(0_usize);
    let navigation_objects = Memo::new(move |_| visible_navigation_objects(objects.get()));
    let opened_objects = Memo::new(move |_| {
        let path = active_nav_path.get();
        navigation_objects
            .get()
            .into_iter()
            .filter(|object| format!("/objects/{}", object.name_plural) == path)
            .collect::<Vec<_>>()
    });
    let user_name = Memo::new(move |_| {
        let user = auth.user.get();
        let first = user
            .as_ref()
            .and_then(|user| user["firstName"].as_str())
            .unwrap_or_default()
            .trim();
        let last = user
            .as_ref()
            .and_then(|user| user["lastName"].as_str())
            .unwrap_or_default()
            .trim();
        let name = format!("{first} {last}").trim().to_string();
        if name.is_empty() {
            user.as_ref()
                .and_then(|user| user["email"].as_str())
                .map(|email| email.split('@').next().unwrap_or(email).to_string())
                .unwrap_or_else(|| "Workspace member".to_string())
        } else {
            name
        }
    });
    let auth_for_metadata = auth.clone();
    Effect::new(move |_| {
        let _ = metadata_cache.revision.get();
        metadata_generation.update(|generation| *generation += 1);
        let generation = metadata_generation.get_untracked();
        objects.set(Vec::new());
        let Some(token) = auth_for_metadata.token.get() else {
            return;
        };
        let auth_for_user = auth_for_metadata.clone();
        let access_for_user = access.clone();
        let user_token = token.clone();
        crate::app::spawn_scoped(async move {
            if let Ok(user) = fetch_current_user(&user_token).await {
                if metadata_generation.get_untracked() == generation {
                    access_for_user
                        .permissions
                        .set(PermissionContext::from_current_user(&user));
                    auth_for_user.user.set(Some(user));
                }
            }
        });
        let metadata_cache = metadata_cache.clone();
        crate::app::spawn_scoped(async move {
            if let Ok(metadata) = metadata_cache.load(&token).await {
                if metadata_generation.get_untracked() == generation {
                    objects.set(metadata.objects);
                }
            }
        });
    });
    let auth_for_effect = auth.clone();
    let navigate_for_effect = navigate.clone();
    Effect::new(move |_| {
        if !auth_for_effect.is_authenticated() {
            navigate_for_effect("/welcome", Default::default());
        }
    });
    let auth_for_show = auth.clone();
    let auth_for_signout = auth.clone();
    let navigate_for_signout = navigate.clone();
    let sign_out = move |_: web_sys::MouseEvent| {
        auth_for_signout.sign_out();
        navigate_for_signout("/welcome", Default::default());
    };

    view! {
        <Show
            when=move || auth_for_show.is_authenticated()
            fallback=|| view! { <div class="app-loading">Loading workspace...</div> }
        >
            <div
                class="workspace-shell"
                class:is-rail=move || drawer_collapsed.get()
                class:is-bare-view=move || is_bare_view.get()
                class:is-record-band=move || is_record_band.get()
            >
                <header class="app-header">
                    <div class="header-brand">
                        <A href="/objects/people" attr:class="header-logo">
                            <span class="header-logo-art" inner_html=move || match theme.get() {
                                Scheme::Light => LOGO_LIGHT,
                                Scheme::Dark => LOGO_DARK,
                            }></span>
                        </A>
                    </div>
                    <button class="global-search" tabindex="0" on:click=move |_| command_menu_open.set(true)>
                        <IconSearch size=16 color=FONT_SECONDARY />
                        <span>"Search"</span>
                        <kbd>"⌘ K"</kbd>
                    </button>
                    <div class="header-actions">
                        <button class="app-icon-button" aria-label="Notifications"><IconBell size=18 /></button>
                        <ThemeToggle />
                        <button class="user-avatar" aria-label=move || format!("Sign out {}", user_name.get()) title=move || user_name.get() on:click=sign_out.clone()><IconUser size=14 /></button>
                    </div>
                </header>
                <aside class="navigation-drawer">
                    <div class="drawer-header">
                        <WorkspaceSwitcher collapsed=drawer_collapsed />
                        <div class="drawer-header-actions">
                            <button class="drawer-header-button" aria-label="Search" title="Search" tabindex="0" on:click=move |_| command_menu_open.set(true)>
                                <DrawerButtonIcon name=DRAWER_SEARCH_GLYPH color=FONT_SECONDARY />
                            </button>
                            <button
                                class="drawer-header-button"
                                aria-label=move || if drawer_collapsed.get() { "Expand sidebar" } else { "Collapse sidebar" }
                                title=move || if drawer_collapsed.get() { "Expand sidebar" } else { "Collapse sidebar" }
                                on:click=move |_| drawer_collapsed.update(|collapsed| *collapsed = !*collapsed)
                            >
                                {move || {
                                    let glyph = drawer_toggle_glyph(drawer_collapsed.get());
                                    view! { <DrawerButtonIcon name=glyph color=FONT_SECONDARY /> }
                                        .into_any()
                                }}
                            </button>
                        </div>
                    </div>
                    <div class="drawer-tab-switcher" role="group" aria-label="Navigation modes">
                        <DrawerTab label="Home" active=is_home_tab collapsed=drawer_collapsed select=select_home>
                            <IconHome size=16 />
                        </DrawerTab>
                        <DrawerTab label="Settings" active=is_settings_tab collapsed=drawer_collapsed select=select_settings>
                            <IconSettings size=16 />
                        </DrawerTab>
                    </div>
                    <nav class="drawer-nav">
                        <Show when=move || !opened_objects.get().is_empty()>
                            <div class="drawer-section">
                                <div class="drawer-section-label">"Opened"</div>
                                <For each=move || opened_objects.get() key=|object| object.id.clone() let(object)>
                                    {
                                        let href = format!("/objects/{}", object.name_plural);
                                        let active_href = href.clone();
                                        let icon = navigation_icon(&object);
                                        view! {
                                            <A href=href attr:class=move || {
                                                if active_nav_path
                                                    .get()
                                                    .eq_ignore_ascii_case(&active_href)
                                                {
                                                    "drawer-item is-active"
                                                } else {
                                                    "drawer-item"
                                                }
                                            }>
                                                <span class="drawer-item-icon" inner_html=icon></span>
                                                <span>{object.label_plural.clone()}</span>
                                            </A>
                                        }
                                    }
                                </For>
                            </div>
                        </Show>
                        <div class="drawer-section">
                            <div class="drawer-section-label">
                                <span>"Workspace"</span>
                                <button class="drawer-section-action" aria-label="Edit navigation" title="Edit navigation">
                                    <DrawerButtonIcon name=DRAWER_EDIT_GLYPH color=FONT_TERTIARY />
                                </button>
                            </div>
                            <For each=move || navigation_objects.get() key=|object| object.id.clone() let(object)>
                                {
                                    let href = format!("/objects/{}", object.name_plural);
                                    let active_href = href.clone();
                                    let icon = navigation_icon(&object);
                                    view! {
                                        <A href=href attr:class=move || {
                                            if active_nav_path
                                                .get()
                                                .eq_ignore_ascii_case(&active_href)
                                            {
                                                "drawer-item is-active"
                                            } else {
                                                "drawer-item"
                                            }
                                        }>
                                            <span class="drawer-item-icon" inner_html=icon></span>
                                            <span>{object.label_plural}</span>
                                        </A>
                                    }
                                }
                            </For>
                        </div>
                    </nav>
                </aside>
                <main class="workspace-main"><Outlet /></main>
                <RoutedRecordSidePanel />
                <ToastViewport>
                    {move || {
                        toasts
                            .get()
                            .into_iter()
                            .map(|(id, title, tone)| {
                                view! {
                                    <Toast
                                        title=title
                                        tone=tone
                                        duration=6000
                                        on_dismiss=move |_| {
                                            toasts
                                                .update(|items| {
                                                    items.retain(|(current, _, _)| *current != id)
                                                });
                                        }
                                    />
                                }
                            })
                            .collect::<Vec<_>>()
                    }}
                </ToastViewport>
                <div class="mobile-nav-bar">
                    <nav class="mobile-nav-pill">
                        <A href="/getting-started" attr:class="mobile-nav-button" attr:aria-label="Home">
                            <IconHome size=20 color=FONT_TERTIARY />
                        </A>
                        <span class="mobile-nav-separator"></span>
                        <button
                            type="button"
                            class="mobile-nav-button"
                            aria-label="Search"
                            tabindex="0"
                            on:click=move |_| command_menu_open.set(true)
                        >
                            <IconSearch size=20 color=FONT_TERTIARY />
                        </button>
                    </nav>
                </div>
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn drawer_tab_follows_the_route_prefix() {
        assert_eq!(drawer_tab_matches_path("/objects/people"), "home");
        assert_eq!(drawer_tab_matches_path("/getting-started"), "home");
        assert_eq!(drawer_tab_matches_path("/settings"), "settings");
        assert_eq!(drawer_tab_matches_path("/settings/profile"), "settings");
    }

    #[test]
    fn bare_view_paths_drop_the_global_header_band() {
        assert!(is_bare_view_path("/chat", false));
        assert!(is_bare_view_path("/chat/thread-id", false));
        assert!(is_bare_view_path("/workflows", false));
        assert!(is_bare_view_path("/agents", false));
        assert!(is_bare_view_path("/settings/profile", true));
        assert!(!is_bare_view_path("/inbox", false));
        assert!(!is_bare_view_path("/objects/people", false));
        assert!(!is_bare_view_path("/getting-started", false));
    }

    #[test]
    fn navigation_uses_active_local_non_system_objects_in_label_order() {
        let objects = vec![
            serde_json::from_value(json!({
                "id": "company", "nameSingular": "company", "namePlural": "companies",
                "labelPlural": "Companies", "isActive": true, "isSystem": false
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "id": "person", "nameSingular": "person", "namePlural": "people",
                "labelPlural": "People", "isActive": true, "isSystem": false
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "id": "hidden", "nameSingular": "hidden", "namePlural": "hiddens",
                "labelPlural": "Hidden", "isActive": false, "isSystem": false
            }))
            .unwrap(),
            serde_json::from_value(json!({
                "id": "system", "nameSingular": "system", "namePlural": "systems",
                "labelPlural": "System", "isActive": true, "isSystem": true
            }))
            .unwrap(),
        ];
        let visible = visible_navigation_objects(objects);
        assert_eq!(visible.len(), 2);
        assert_eq!(visible[0].name_plural, "companies");
        assert_eq!(visible[1].name_plural, "people");
    }

    #[test]
    fn the_menu_name_only_comes_from_a_usable_public_payload() {
        assert_eq!(
            workspace_display_name(&json!({
                "getPublicWorkspaceDataByDomain": { "id": "ws-1", "displayName": " Acme " }
            }))
            .as_deref(),
            Some("Acme")
        );
        assert_eq!(
            workspace_display_name(&json!({
                "getPublicWorkspaceDataByDomain": { "displayName": "   " }
            })),
            None
        );
        assert_eq!(
            workspace_display_name(&json!({ "getPublicWorkspaceDataByDomain": { "id": "ws-1" } })),
            None
        );
        assert_eq!(workspace_display_name(&json!({})), None);
        assert_eq!(DEFAULT_WORKSPACE_NAME, "Nudge workspace");
    }

    #[test]
    fn each_theme_choice_survives_a_storage_round_trip() {
        for choice in THEME_CHOICES {
            assert_eq!(ThemeChoice::from_text(choice.storage_value()), Some(choice));
            assert_eq!(theme_choice_from(Some(choice.storage_value())), choice);
        }
        assert_eq!(ThemeChoice::from_text("  DARK  "), Some(ThemeChoice::Dark));
        assert_eq!(
            THEME_CHOICES
                .iter()
                .map(|choice| (choice.label(), choice.icon()))
                .collect::<Vec<_>>(),
            vec![("System", "sun-moon"), ("Dark", "moon"), ("Light", "sun"),]
        );
    }

    #[test]
    fn an_absent_or_unusable_theme_falls_back_to_the_system_choice() {
        assert_eq!(theme_choice_from(None), ThemeChoice::System);
        assert_eq!(theme_choice_from(Some("")), ThemeChoice::System);
        assert_eq!(theme_choice_from(Some("sepia")), ThemeChoice::System);
    }

    #[test]
    fn each_open_target_survives_a_storage_round_trip() {
        for target in OPEN_TARGETS {
            assert_eq!(OpenTarget::from_text(target.storage_value()), Some(target));
            assert_eq!(open_target_from(Some(target.storage_value())), target);
        }
        assert_eq!(
            OPEN_TARGETS
                .iter()
                .map(|target| (target.label(), target.icon()))
                .collect::<Vec<_>>(),
            vec![
                ("Side panel", "layout-sidebar-right"),
                ("Full page", "address-book"),
            ]
        );
    }

    #[test]
    fn the_open_target_accepts_the_upstream_spacings_and_names() {
        for spelling in ["SIDE PANEL", "side_panel", "side-panel", "SidePanel"] {
            assert_eq!(OpenTarget::from_text(spelling), Some(OpenTarget::SidePanel));
        }
        for spelling in ["Full  Page", "record_page", "RECORD_PAGE"] {
            assert_eq!(OpenTarget::from_text(spelling), Some(OpenTarget::FullPage));
        }
        assert_eq!(open_target_from(None), OpenTarget::SidePanel);
        assert_eq!(open_target_from(Some("new_tab")), OpenTarget::SidePanel);
    }

    #[test]
    fn submenu_rows_carry_the_reference_attribute_contract() {
        assert_eq!(MenuRowKind::Item.role(), Some("menuitem"));
        assert_eq!(MenuRowKind::Choice.role(), None);
        assert_eq!(MenuRowKind::Back.role(), None);
        assert_eq!(MenuRowKind::Item.indicator(), "none");
        assert_eq!(MenuRowKind::Back.indicator(), "none");
        assert_eq!(MenuRowKind::Choice.indicator(), "check");
    }

    #[test]
    fn the_menu_avatar_only_renders_a_configured_logo() {
        assert_eq!(avatar_image_url("", "http://127.0.0.1:3000"), "");
        assert_eq!(avatar_image_url("   ", "http://127.0.0.1:3000"), "");
        assert_eq!(
            avatar_image_url("/uploads/acme.png", "http://127.0.0.1:3000"),
            "http://127.0.0.1:3000/files/uploads/acme.png"
        );
        assert_eq!(
            avatar_image_url("https://cdn.example.com/a.png", "http://127.0.0.1:3000"),
            "https://cdn.example.com/a.png"
        );
        assert_eq!(avatar_image_url("/uploads/acme.png", "no-base-url"), "");
    }

    #[test]
    fn menu_icons_stroke_in_the_row_colour_and_fall_back_to_a_neutral_glyph() {
        let plus = menu_icon("plus", 16, IconStroke::Sm);
        assert!(plus.contains("tabler-icon-plus"), "{plus}");
        assert!(plus.contains("stroke=\"currentColor\""), "{plus}");
        assert!(plus.contains("stroke-width=\"1.6\""), "{plus}");
        assert!(menu_icon("chevron-right", 14, IconStroke::Md).contains("stroke-width=\"2\""));
        let fallback = menu_icon("not-an-icon", 16, IconStroke::Sm);
        assert!(fallback.contains("tabler-icon-file"), "{fallback}");
    }

    fn drawer_icon_html(name: &'static str, color: &'static str) -> String {
        let owner = Owner::default();
        owner.with(|| {
            view! { <DrawerButtonIcon name=name color=color /> }
                .into_view()
                .to_html()
        })
    }

    fn drawer_icon_leg(name: &'static str, color: &'static str, paths: usize) {
        let html = drawer_icon_html(name, color);
        let nodes = crate::rendered_dom::rendered_nodes(&html);
        let wrappers = nodes
            .iter()
            .filter(|node| node.has_class("drawer-button-icon"))
            .collect::<Vec<_>>();
        assert_eq!(wrappers.len(), 1, "one hidden wrapper expected: {html}");
        assert_eq!(wrappers[0].tag, "span", "{html}");
        assert_eq!(
            wrappers[0].attribute("aria-hidden"),
            Some("true"),
            "the reference hides the icon from assistive tech on the outer wrapper: {html}"
        );
        let svg = nodes
            .iter()
            .find(|node| node.tag == "svg")
            .expect("the rendered drawer icon contains an svg");
        assert!(
            svg.has_ancestor_class("drawer-button-icon"),
            "the svg must sit inside the hidden wrapper: {html}"
        );
        assert_eq!(svg.attribute("aria-hidden"), None, "{html}");
        assert!(
            svg.has_class(&format!("tabler-icon-{name}")),
            "the reference glyph {name} must be the one rendered: {html}"
        );
        assert_eq!(svg.attribute("stroke-width"), Some("2"), "{html}");
        assert_eq!(svg.attribute("width"), Some("14"), "{html}");
        assert_eq!(svg.attribute("height"), Some("14"), "{html}");
        assert_eq!(
            nodes.iter().filter(|node| node.tag == "path").count(),
            paths,
            "the reference {name} glyph carries {paths} paths: {html}"
        );
    }

    #[test]
    fn the_drawer_button_icons_use_the_reference_glyphs_behind_a_hidden_wrapper() {
        assert_eq!(drawer_toggle_glyph(false), "layout-sidebar-left-collapse");
        assert_eq!(drawer_toggle_glyph(true), "layout-sidebar-right-collapse");
        drawer_icon_leg(DRAWER_SEARCH_GLYPH, FONT_SECONDARY, 2);
        drawer_icon_leg(DRAWER_COLLAPSE_GLYPH, FONT_SECONDARY, 3);
        drawer_icon_leg(DRAWER_EXPAND_GLYPH, FONT_SECONDARY, 3);
        drawer_icon_leg(DRAWER_EDIT_GLYPH, FONT_TERTIARY, 1);
    }

    #[test]
    fn every_search_trigger_is_an_explicit_tab_stop() {
        let source = include_str!("layout.rs");
        let product = &source[..source.find("#[cfg(test)]").expect("test module boundary")];
        let tags: Vec<&str> = product
            .split("<button")
            .map(|after| after.split('>').next().unwrap_or_default())
            .filter(|head| head.contains("global-search") || head.contains("aria-label=\"Search\""))
            .collect();
        assert_eq!(
            tags.len(),
            3,
            "the layout ships three search triggers: {tags:?}"
        );
        for tag in &tags {
            assert!(
                tag.contains("tabindex=\"0\""),
                "the reference's search control carries tabindex=0 in its rendered attributes: {tag}"
            );
        }
    }
}
