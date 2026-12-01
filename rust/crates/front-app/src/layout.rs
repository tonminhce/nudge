use front_core::access_context::PermissionContext;
use front_core::projection::ObjectMetadata;
use front_ui::components::Tooltip;
use front_ui::components::TooltipSide;
use front_ui::icons::color::object_icon_color;
use front_ui::icons::color::FONT_SECONDARY;
use front_ui::icons::color::FONT_TERTIARY;
use front_ui::icons::icon_def;
use front_ui::icons::object_icon;
use front_ui::icons::render_icon;
use front_ui::icons::IconBell;
use front_ui::icons::IconChevronDown;
use front_ui::icons::IconChevronRight;
use front_ui::icons::IconChevronsLeft;
use front_ui::icons::IconHome;
use front_ui::icons::IconPencil;
use front_ui::icons::IconSearch;
use front_ui::icons::IconSettings;
use front_ui::icons::IconStroke;
use front_ui::icons::IconUser;
use front_ui::tokens::Scheme;
use leptos::children::ChildrenFn;
use leptos::prelude::*;
use leptos_router::components::Outlet;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_url;

use crate::app::AuthState;
use crate::app::WorkspaceAccess;
use crate::auth::fetch_current_user;
use crate::auth::ThemeToggle;
use crate::records::WorkspaceMetadata;
use crate::side_panel::RoutedRecordSidePanel;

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

#[component]
pub fn WorkspaceLayout() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let metadata_cache = expect_context::<WorkspaceMetadata>();
    let access = expect_context::<WorkspaceAccess>();
    let command_menu_open = expect_context::<RwSignal<bool>>();
    let theme = expect_context::<RwSignal<Scheme>>();
    let navigate = use_navigate();
    let url = use_url();
    let is_settings_tab = Memo::new(move |_| {
        let path = url.with(|url| url.path().to_string());
        drawer_tab_matches_path(&path) == "settings"
    });
    let is_home_tab = Memo::new(move |_| !is_settings_tab.get());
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
                class:is-settings-view=move || is_settings_tab.get()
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
                    <button class="global-search" on:click=move |_| command_menu_open.set(true)>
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
                        <button class="workspace-switcher">
                            <span class="workspace-avatar">"N"</span>
                            <span>"Nudge workspace"</span>
                            <IconChevronDown size=16 color=FONT_TERTIARY />
                        </button>
                        <div class="drawer-header-actions">
                            <button class="drawer-header-button" aria-label="Search" title="Search" on:click=move |_| command_menu_open.set(true)>
                                <IconSearch size=14 color=FONT_SECONDARY />
                            </button>
                            <button
                                class="drawer-header-button"
                                aria-label=move || if drawer_collapsed.get() { "Expand sidebar" } else { "Collapse sidebar" }
                                title=move || if drawer_collapsed.get() { "Expand sidebar" } else { "Collapse sidebar" }
                                on:click=move |_| drawer_collapsed.update(|collapsed| *collapsed = !*collapsed)
                            >
                                {move || if drawer_collapsed.get() {
                                    view! { <IconChevronRight size=14 color=FONT_SECONDARY /> }.into_any()
                                } else {
                                    view! { <IconChevronsLeft size=14 color=FONT_SECONDARY /> }.into_any()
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
                                    <IconPencil size=14 color=FONT_TERTIARY />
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
}
