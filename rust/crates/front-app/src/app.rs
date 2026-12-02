use front_core::access_context::PermissionContext;
use front_core::client_config::fetch_client_config;
use front_core::client_config::ClientConfig;
use front_ui::gallery::gallery_page;
use front_ui::tokens::Scheme;
use std::future::Future;

use leptos::prelude::*;
use leptos_meta::provide_meta_context;
use leptos_meta::Title;
use leptos_router::components::ParentRoute;
use leptos_router::components::Redirect;
use leptos_router::components::Route;
use leptos_router::components::Router;
use leptos_router::components::Routes;
use leptos_router::path;
use serde_json::Value;

use crate::auth::AuthPage;
use crate::command_menu::CommandMenu;
use crate::dashboard::DashboardPage;
use crate::head::PageFavicon;
use crate::head::PageHead;
use crate::head::PageTitle;
use crate::head::RoutePageTitle;
use crate::head::WorkspaceLogoEffect;
use crate::layout::WorkspaceLayout;
use crate::pages::core_index::AgentIndexPage;
use crate::pages::core_index::AgentShowPage;
use crate::pages::core_index::WorkflowIndexPage;
use crate::pages::core_index::WorkflowShowPage;
use crate::pages::onboarding::InvitePage;
use crate::pages::onboarding::PasswordResetPage;
use crate::pages::onboarding::VerifyEmailPage;
use crate::pages::utility::AuthorizeGate;
use crate::pages::utility::GatedStep;
use crate::pages::utility::HomePage;
use crate::pages::utility::InboxRedirect;
use crate::pages::utility::OnboardingStepGate;
use crate::pages::utility::PageLayoutGate;
use crate::pages::NotFoundPage;
use crate::pages::RecordShowPage;
use crate::pages::StubPage;
use crate::record_index::RecordIndexPage;
use crate::records::WorkspaceMetadata;
use crate::settings::SettingsPage;

const FALLBACK_SERVER_URL: &str = "http://127.0.0.1:3000";

#[derive(Clone)]
pub struct WorkspaceAccess {
    pub permissions: RwSignal<PermissionContext>,
    pub config: RwSignal<ClientConfig>,
}

impl WorkspaceAccess {
    pub fn new() -> Self {
        Self {
            permissions: RwSignal::new(PermissionContext::default()),
            config: RwSignal::new(ClientConfig::default()),
        }
    }
}

impl Default for WorkspaceAccess {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone)]
pub struct AuthState {
    pub token: RwSignal<Option<String>>,
    pub workspace_id: RwSignal<Option<String>>,
    pub user: RwSignal<Option<Value>>,
}

impl AuthState {
    pub fn new() -> Self {
        Self {
            token: RwSignal::new(read_storage("nudge.token")),
            workspace_id: RwSignal::new(read_storage("nudge.workspaceId")),
            user: RwSignal::new(None),
        }
    }

    pub fn is_authenticated(&self) -> bool {
        self.token.get().is_some()
    }

    pub fn sign_out(&self) {
        self.token.set(None);
        self.workspace_id.set(None);
        self.user.set(None);
        remove_storage("nudge.token");
        remove_storage("nudge.workspaceId");
    }
}

impl Default for AuthState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn read_storage(key: &str) -> Option<String> {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(key).ok().flatten())
}

pub fn write_storage(key: &str, value: &str) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = storage.set_item(key, value);
    }
}

pub fn remove_storage(key: &str) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = storage.remove_item(key);
    }
}

pub fn spawn_scoped(future: impl Future<Output = ()> + 'static) {
    leptos::task::spawn_local_scoped_with_cancellation(future);
}

#[cfg(target_arch = "wasm32")]
pub fn spawn_detached(future: impl Future<Output = ()> + 'static) {
    leptos::task::spawn_local(future);
}

pub fn current_origin() -> String {
    web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .filter(|origin| !origin.is_empty())
        .unwrap_or_default()
}

pub fn resolve_server_url(stored: Option<String>, origin: &str) -> String {
    stored
        .filter(|stored| !stored.trim().is_empty())
        .unwrap_or_else(|| {
            if origin.is_empty() {
                FALLBACK_SERVER_URL.to_string()
            } else {
                origin.to_string()
            }
        })
}

pub fn server_url() -> String {
    resolve_server_url(read_storage("nudge.serverUrl"), &current_origin())
}

pub fn system_prefers_dark() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|window| {
                window
                    .match_media("(prefers-color-scheme: dark)")
                    .ok()
                    .flatten()
            })
            .map(|query| query.matches())
            .unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

pub fn resolve_theme(stored: Option<&str>) -> Scheme {
    match stored {
        Some("dark") => Scheme::Dark,
        Some("light") => Scheme::Light,
        _ if system_prefers_dark() => Scheme::Dark,
        _ => Scheme::Light,
    }
}

#[component]
pub fn App() -> impl IntoView {
    let auth = AuthState::new();
    let theme = RwSignal::new(resolve_theme(read_storage("nudge.theme").as_deref()));
    provide_meta_context();
    provide_context(auth.clone());
    provide_context(theme);
    let metadata_cache = WorkspaceMetadata::new();
    provide_context(metadata_cache.clone());
    let access = WorkspaceAccess::new();
    provide_context(access.clone());
    provide_context(RwSignal::new(false));
    let access_for_config = access.clone();
    Effect::new(move |_| {
        if auth.token.get().is_none() {
            metadata_cache.invalidate();
            access.permissions.set(PermissionContext::default());
        }
    });
    let auth_for_user = auth.clone();
    Effect::new(move |_| {
        let Some(token) = auth.token.get() else {
            return;
        };
        if auth.user.get().is_some() {
            return;
        }
        let auth = auth_for_user.clone();
        spawn_scoped(async move {
            let result = crate::auth::fetch_current_user(&token).await;
            if let Some(window) = web_sys::window() {
                if let Some(document) = window.document() {
                    if let Some(root) = document.document_element() {
                        let _ = root.set_attribute(
                            "data-auth-result",
                            if result.is_ok() { "ok" } else { "err" },
                        );
                    }
                }
            }
            if let Ok(user) = result {
                auth.user.set(Some(user));
                if let Some(window) = web_sys::window() {
                    if let Some(document) = window.document() {
                        if let Some(root) = document.document_element() {
                            let _ = root.set_attribute("data-auth-user", "loaded");
                        }
                    }
                }
            }
        });
    });
    spawn_scoped(async move {
        if let Ok(config) = fetch_client_config(&server_url()).await {
            access_for_config.config.set(config);
        }
    });
    PageHead::new().provide();

    Effect::new(move |_| {
        let class = match theme.get() {
            Scheme::Light => "light",
            Scheme::Dark => "dark",
        };
        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            if let Some(root) = document.document_element() {
                root.set_class_name(class);
                let _ = root.set_attribute("style", &format!("color-scheme: {class};"));
            }
        }
    });

    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        let theme_for_change = theme;
        let callback =
            wasm_bindgen::closure::Closure::wrap(Box::new(move |event: web_sys::Event| {
                if read_storage("nudge.theme").is_some() {
                    return;
                }
                if let Some(target) = event.target() {
                    let query: web_sys::MediaQueryList = target.unchecked_into();
                    theme_for_change.set(if query.matches() {
                        Scheme::Dark
                    } else {
                        Scheme::Light
                    });
                }
            }) as Box<dyn FnMut(web_sys::Event)>);
        if let Some(query) = web_sys::window().and_then(|window| {
            window
                .match_media("(prefers-color-scheme: dark)")
                .ok()
                .flatten()
        }) {
            let _ =
                query.add_event_listener_with_callback("change", callback.as_ref().unchecked_ref());
            callback.forget();
        }
    }

    view! {
        <Router>
            <RoutePageTitle />
            <PageFavicon />
            <WorkspaceLogoEffect />
            <Routes fallback=NotFoundPage>
                <Route path=path!("/welcome") view=AuthPage />
                <Route path=path!("/verify-email") view=VerifyEmailPage />
                <Route path=path!("/reset-password/:token") view=PasswordResetPage />
                <Route path=path!("/invite/:hash") view=InvitePage />
                <Route path=path!("/workspace-activation") view=|| view! { <StubPage title="Activate workspace" /> } />
                <Route path=path!("/create/profile") view=|| view! { <StubPage title="Create profile" /> } />
                <Route path=path!("/sync/emails") view=|| view! { <OnboardingStepGate step=GatedStep::SyncEmails /> } />
                <Route path=path!("/invite-team") view=|| view! { <OnboardingStepGate step=GatedStep::InviteTeam /> } />
                <Route path=path!("/book-call") view=|| view! { <OnboardingStepGate step=GatedStep::BookCall /> } />
                <Route path=path!("/plan-required") view=|| view! { <OnboardingStepGate step=GatedStep::PlanRequired /> } />
                <Route path=path!("/authorize") view=AuthorizeGate />
                <Route path=path!("/gallery") view=GalleryPage />
                <ParentRoute path=path!("") view=WorkspaceLayout>
                    <Route path=path!("") view=IndexRedirect />
                    <Route path=path!("/objects/:plural") view=RecordIndexPage />
                    <Route path=path!("/objects/:plural/:id") view=RecordIndexPage />
                    <Route path=path!("/object/dashboard/:id") view=DashboardPage />
                    <Route path=path!("/object/:singular/:id") view=RecordShowPage />
                    <Route path=path!("/settings/*rest") view=SettingsPage />
                    <Route path=path!("/getting-started") view=|| view! { <PageTitle title="Getting started" /> <StubPage title="Getting started" /> } />
                    <Route path=path!("/workflows") view=WorkflowIndexPage />
                    <Route path=path!("/workflow/:id") view=WorkflowShowPage />
                    <Route path=path!("/agents") view=AgentIndexPage />
                    <Route path=path!("/agent/:id") view=AgentShowPage />
                    <Route path=path!("/chat/*rest") view=|| view! { <StubPage title="Chat" /> } />
                    <Route path=path!("/inbox/*rest") view=InboxRedirect />
                    <Route path=path!("/home") view=HomePage />
                    <Route path=path!("/page/:id") view=PageLayoutGate />
                    <Route path=path!("/dpa") view=|| view! { <StubPage title="Data processing" /> } />
                    <Route path=path!("*rest") view=NotFoundPage />
                </ParentRoute>
                <Route path=path!("*rest") view=NotFoundPage />
            </Routes>
        </Router>
        <CommandMenu />
    }
}

#[component]
fn GalleryPage() -> impl IntoView {
    view! {
        <>
            <Title text="Nudge front-ui gallery" />
            <header class="record-index-header">
                <div class="record-title">
                    <h1>{"Nudge front-ui gallery"}</h1>
                </div>
                <div class="record-actions">
                    <a href="/" class="t-button">{"Back to app"}</a>
                </div>
            </header>
            {gallery_page()}
        </>
    }
}

#[component]
fn IndexRedirect() -> impl IntoView {
    view! { <Redirect path="/objects/people" /> }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_url_prefers_the_stored_override_then_the_page_origin() {
        assert_eq!(
            resolve_server_url(
                Some(String::from("http://127.0.0.1:3015")),
                "http://127.0.0.1:3001"
            ),
            "http://127.0.0.1:3015"
        );
        assert_eq!(
            resolve_server_url(Some(String::from("  ")), "http://127.0.0.1:3001"),
            "http://127.0.0.1:3001"
        );
        assert_eq!(resolve_server_url(None, ""), FALLBACK_SERVER_URL);
    }

    #[test]
    fn gallery_route_renders_title_link_and_both_themes() {
        let owner = Owner::default();
        let html = owner.with(|| {
            provide_meta_context();
            GalleryPage().into_view().to_html()
        });
        assert!(html.contains("<h1>Nudge front-ui gallery</h1>"));
        assert!(html.contains("href=\"/\""));
        assert!(html.contains(">Back to app<"));
        assert!(html.contains("class=\"light gallery\""));
        assert!(html.contains("class=\"dark gallery\""));
        assert!(html.contains(">Accent solid<"));
    }

    #[test]
    fn a_stored_choice_overrides_the_system_scheme() {
        assert_eq!(resolve_theme(Some("dark")), Scheme::Dark);
        assert_eq!(resolve_theme(Some("light")), Scheme::Light);
        assert_eq!(resolve_theme(Some("System")), Scheme::Light);
        assert_eq!(
            resolve_theme(None),
            if system_prefers_dark() {
                Scheme::Dark
            } else {
                Scheme::Light
            }
        );
    }
}
