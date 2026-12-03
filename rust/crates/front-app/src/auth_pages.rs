use front_core::client::Endpoint;
use front_ui::components::Avatar;
use front_ui::components::AvatarShape;
use front_ui::components::AvatarSize;
use front_ui::components::Button;
use front_ui::components::ButtonVariant;
use front_ui::icons::Icon;
use front_ui::icons::IconStroke;
use leptos::prelude::*;
use leptos::web_sys::KeyboardEvent;
use leptos_router::hooks::use_navigate;
use serde_json::json;
use serde_json::Value;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

use crate::app::current_origin;
use crate::app::read_storage;
use crate::app::spawn_scoped;
use crate::pages::core_index::query_graph_data;
use crate::pages::utility::HOME_TARGET;
use crate::pages::utility::NOT_FOUND_TARGET;

mod steps;

pub use steps::BookCallPage;
pub use steps::CreateProfilePage;
pub use steps::InviteTeamPage;
pub use steps::PlanRequiredPage;
pub use steps::SyncEmailsPage;
pub use steps::WorkspaceActivationPage;

const STYLE_HOST_ATTRIBUTE: &str = "data-auth-page-styles";
const AUTH_PAGES_CSS: &str = include_str!("../assets/auth-pages.css");

pub(super) const SIGN_IN_TARGET: &str = "/welcome";
const LEGAL_DPA_TARGET: &str = "/settings/legal/dpa";
const WORKSPACE_ACTIVATION_TARGET: &str = "/workspace-activation";
const CREATE_PROFILE_TARGET: &str = "/create/profile";
const SYNC_EMAILS_TARGET: &str = "/sync/emails";
const INVITE_TEAM_TARGET: &str = "/invite-team";
const BOOK_CALL_TARGET: &str = "/book-call";
const PLAN_REQUIRED_TARGET: &str = "/plan-required";

const ONBOARDING_STATUS_DOCUMENT: &str =
    "query CurrentUserOnboardingStatus { currentUser { onboardingStatus } }";
const REGISTRATION_DOCUMENT: &str = concat!(
    "query FindApplicationRegistrationByClientId($clientId: String!) { ",
    "findApplicationRegistrationByClientId(clientId: $clientId) { ",
    "id name logoUrl isVerified isClaimingVerifiedClientName oAuthScopes } }"
);
const WORKSPACE_DOCUMENT: &str = concat!(
    "query PublicWorkspaceData($origin: String!) { getPublicWorkspaceDataByDomain(origin: $origin) ",
    "{ id displayName logo } }"
);
const GETTING_STARTED_PROGRESS_DOCUMENT: &str = concat!(
    "query GettingStartedProgress { gettingStartedProgress { ",
    "steps { actionKey kind title doneTitle description doneDescription } ",
    "completedStepActionKeys selectedStepActionKey isHidden } }"
);
const UPDATE_GETTING_STARTED_DOCUMENT: &str = concat!(
    "mutation UpdateGettingStarted($input: UpdateGettingStartedInput!) { ",
    "updateGettingStarted(input: $input) { ",
    "steps { actionKey kind title doneTitle description doneDescription } ",
    "completedStepActionKeys selectedStepActionKey isHidden } }"
);

pub const SCOPE_API: &str = "api";
pub const SCOPE_PROFILE: &str = "profile";
pub const CONNECT_TITLE_PREFIX: &str = "Connect";
pub const CONNECT_TITLE_ACCOUNT_SUFFIX: &str = "to your account";
pub const VERIFIED_NOTICE_PREFIX: &str = "Registered with Twenty as the official";
pub const PERMISSIONS_INTRO: &str = " would like to:";
pub const REDIRECT_NOTICE_PREFIX: &str = "After you connect, you will be redirected to ";
pub const AUTHORIZING_LABEL: &str = "Authorizing...";
pub const AUTHORIZATION_FAILED: &str = "Authorization failed. Please try again.";
pub const SOMETHING_WENT_WRONG: &str = "Something went wrong";
pub const REGISTRATION_LOAD_ERROR: &str =
    "Unable to load application details. Please try again later.";

pub fn scope_label(scope: &str) -> String {
    match scope {
        SCOPE_API => "Access your workspace data".to_string(),
        SCOPE_PROFILE => "Read your profile".to_string(),
        other => other.to_string(),
    }
}

pub fn scope_icon(scope: &str) -> &'static str {
    match scope {
        SCOPE_PROFILE => "IconUserCircle",
        _ => "IconDatabase",
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthorizeRequest {
    pub client_id: String,
    pub redirect_uri: String,
    pub code_challenge: Option<String>,
    pub state: Option<String>,
    pub issuer: Option<String>,
    pub resource: Option<String>,
}

impl AuthorizeRequest {
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let lookup = |snake: &str, camel: &str| {
            pairs
                .iter()
                .find(|(key, _)| key == snake)
                .or_else(|| pairs.iter().find(|(key, _)| key == camel))
                .map(|(_, value)| value.clone())
        };
        Self {
            client_id: lookup("client_id", "clientId").unwrap_or_default(),
            redirect_uri: lookup("redirect_uri", "redirectUrl").unwrap_or_default(),
            code_challenge: lookup("code_challenge", "codeChallenge")
                .filter(|value| !value.is_empty()),
            state: lookup("state", "state").filter(|value| !value.is_empty()),
            issuer: lookup("iss", "iss").filter(|value| !value.is_empty()),
            resource: lookup("resource", "resource").filter(|value| !value.is_empty()),
        }
    }

    pub fn is_actionable(&self) -> bool {
        !self.client_id.is_empty() && !self.redirect_uri.is_empty()
    }
}

pub fn parse_query(query: &str) -> Vec<(String, String)> {
    let query = query.strip_prefix('?').unwrap_or(query);
    if query.is_empty() {
        return Vec::new();
    }
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(key), percent_decode(value))
        })
        .collect()
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' if index + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[index + 1..index + 3]).unwrap_or_default();
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        index += 3;
                    }
                    Err(_) => {
                        out.push(bytes[index]);
                        index += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                index += 1;
            }
            byte => {
                out.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| value.to_string())
}

pub fn url_host(url: &str) -> Option<String> {
    let without_scheme = match url.split_once("://") {
        Some((_, rest)) => rest,
        None if url.starts_with("//") => &url[2..],
        None => return None,
    };
    let authority = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(without_scheme)
        .rsplit('@')
        .next()
        .unwrap_or_default();
    let host = match authority.rsplit_once(':') {
        Some((left, port))
            if !left.is_empty()
                && !left.contains(']')
                && port.chars().all(|c| c.is_ascii_digit()) =>
        {
            left
        }
        _ => authority,
    };
    (!host.is_empty()).then(|| host.to_string())
}

pub fn append_theme(url: &str, theme: &str) -> String {
    if url.is_empty() || theme.is_empty() {
        return url.to_string();
    }
    let (base, fragment) = match url.split_once('#') {
        Some((base, fragment)) => (base, Some(fragment)),
        None => (url, None),
    };
    let separator = if base.contains('?') { '&' } else { '?' };
    let mut out = format!("{base}{separator}theme={theme}");
    if let Some(fragment) = fragment {
        out = format!("{out}#{fragment}");
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registration {
    pub name: String,
    pub logo_url: Option<String>,
    pub is_verified: bool,
    pub is_claiming_verified_client_name: bool,
    pub scopes: Vec<String>,
}

pub fn registration_from(data: &Value) -> Option<Registration> {
    let registration = data.get("findApplicationRegistrationByClientId")?;
    let name = registration.get("name")?.as_str()?.to_string();
    let scopes = registration
        .get("oAuthScopes")
        .and_then(Value::as_array)
        .map(|scopes| {
            scopes
                .iter()
                .filter_map(|scope| scope.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    Some(Registration {
        name,
        logo_url: registration
            .get("logoUrl")
            .and_then(Value::as_str)
            .filter(|url| !url.is_empty())
            .map(str::to_string),
        is_verified: registration
            .get("isVerified")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        is_claiming_verified_client_name: registration
            .get("isClaimingVerifiedClientName")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        scopes,
    })
}

pub fn connect_title(app_name: &str, workspace_name: Option<&str>) -> String {
    match workspace_name {
        Some(workspace) if !workspace.is_empty() => {
            format!("{CONNECT_TITLE_PREFIX} {app_name} to {workspace}")
        }
        _ => format!("{CONNECT_TITLE_PREFIX} {app_name} {CONNECT_TITLE_ACCOUNT_SUFFIX}"),
    }
}

pub fn verified_notice(app_name: &str) -> String {
    format!("{VERIFIED_NOTICE_PREFIX} {app_name}")
}

pub fn verified_notice_hint(app_name: &str) -> String {
    format!("Only continue if you started this connection from {app_name}.")
}

pub fn claim_warning(app_name: &str) -> String {
    format!(
        "This app calls itself {app_name}, but Twenty could not confirm it is. {}",
        verified_notice_hint(app_name)
    )
}

pub fn authorize_variables(request: &AuthorizeRequest) -> Value {
    json!({
        "clientId": request.client_id,
        "codeChallenge": request.code_challenge,
        "redirectUrl": request.redirect_uri,
        "state": request.state,
        "issuer": request.issuer,
        "resource": request.resource,
    })
}

pub fn redirect_url_from(data: &Value) -> Option<String> {
    data.get("authorizeApp")?
        .get("redirectUrl")?
        .as_str()
        .filter(|url| !url.is_empty())
        .map(str::to_string)
}

pub fn step_status_target(status: &str) -> Option<&'static str> {
    match status {
        "WORKSPACE_ACTIVATION" => Some(WORKSPACE_ACTIVATION_TARGET),
        "PROFILE_CREATION" => Some(CREATE_PROFILE_TARGET),
        "SYNC_EMAIL" => Some(SYNC_EMAILS_TARGET),
        "INVITE_TEAM" => Some(INVITE_TEAM_TARGET),
        "BOOK_CALL" => Some(BOOK_CALL_TARGET),
        "PLAN_REQUIRED" => Some(PLAN_REQUIRED_TARGET),
        _ => None,
    }
}

pub fn dpa_target(status: Option<&str>) -> &'static str {
    status
        .and_then(step_status_target)
        .unwrap_or(LEGAL_DPA_TARGET)
}

pub(super) fn current_theme() -> String {
    read_storage("nudge.theme")
        .filter(|theme| theme == "dark")
        .unwrap_or_else(|| "light".to_string())
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(super) fn ensure_auth_pages_css() {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    if document
        .query_selector(&format!("style[{STYLE_HOST_ATTRIBUTE}]"))
        .ok()
        .flatten()
        .is_some()
    {
        return;
    }
    let Some(head) = document.head() else {
        return;
    };
    let Ok(style) = document.create_element("style") else {
        return;
    };
    let _ = style.set_attribute(STYLE_HOST_ATTRIBUTE, "");
    style.set_text_content(Some(AUTH_PAGES_CSS));
    let _ = head.append_child(&style);
}

#[component]
pub fn DpaPage() -> impl IntoView {
    let navigate = use_navigate();
    let token = read_storage("nudge.token").unwrap_or_default();

    Effect::new(move |_| {
        if token.is_empty() {
            navigate(SIGN_IN_TARGET, Default::default());
            return;
        }
        let navigate_for_result = navigate.clone();
        let token_for_query = token.clone();
        spawn_scoped(async move {
            let result = query_graph_data(
                ONBOARDING_STATUS_DOCUMENT,
                "CurrentUserOnboardingStatus",
                Endpoint::Metadata,
                json!({}),
                &token_for_query,
            )
            .await;
            let target = match result {
                Ok(data) => dpa_target(
                    data.get("currentUser")
                        .and_then(|user| user.get("onboardingStatus"))
                        .and_then(Value::as_str),
                ),
                Err(_) => LEGAL_DPA_TARGET,
            };
            navigate_for_result(target, Default::default());
        });
    });

    view! { <div class="route-gate" data-route-gate="dpa" /> }
}

#[component]
pub fn AuthorizePage() -> impl IntoView {
    ensure_auth_pages_css();
    let navigate = use_navigate();
    let registration = RwSignal::new(None::<Registration>);
    let load_failed = RwSignal::new(false);
    let authorizing = RwSignal::new(false);
    let authorize_error = RwSignal::new(None::<String>);
    let workspace = RwSignal::new(None::<(String, Option<String>)>);
    let request = StoredValue::new(AuthorizeRequest::default());

    Effect::new(move |_| {
        let parsed = AuthorizeRequest::from_pairs(&parse_query(&current_search()));
        request.set_value(parsed);
    });

    let navigate_for_effect = navigate.clone();
    Effect::new(move |_| {
        let navigate = navigate_for_effect.clone();
        let token = read_storage("nudge.token").unwrap_or_default();
        if token.is_empty() {
            navigate(SIGN_IN_TARGET, Default::default());
            return;
        }
        if !request.get_value().is_actionable() {
            navigate(NOT_FOUND_TARGET, Default::default());
            return;
        }
        let client_id = request.get_value().client_id.clone();
        let origin = current_origin();
        let token_for_query = token.clone();
        spawn_scoped(async move {
            let result = query_graph_data(
                REGISTRATION_DOCUMENT,
                "FindApplicationRegistrationByClientId",
                Endpoint::Metadata,
                json!({ "clientId": client_id }),
                &token_for_query,
            )
            .await;
            match result {
                Ok(data) => match registration_from(&data) {
                    Some(parsed) => registration.set(Some(parsed)),
                    None => registration.set(None),
                },
                Err(_) => load_failed.set(true),
            }
        });
        spawn_scoped(async move {
            if let Ok(data) = query_graph_data(
                WORKSPACE_DOCUMENT,
                "PublicWorkspaceData",
                Endpoint::Metadata,
                json!({ "origin": origin }),
                &token,
            )
            .await
            {
                let workspace_data = data.get("getPublicWorkspaceDataByDomain");
                let name = workspace_data
                    .and_then(|value| value.get("displayName"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|name| !name.is_empty())
                    .map(str::to_string);
                let logo = workspace_data
                    .and_then(|value| value.get("logo"))
                    .and_then(Value::as_str)
                    .filter(|logo| !logo.is_empty())
                    .map(str::to_string);
                if let Some(name) = name {
                    workspace.set(Some((name, logo)));
                }
            }
        });
    });

    let authorize = Callback::new(move |_: ()| {
        if authorizing.get() || registration.get().is_none() {
            return;
        }
        let token = read_storage("nudge.token").unwrap_or_default();
        if token.is_empty() {
            return;
        }
        let params = request.get_value();
        if !params.is_actionable() {
            return;
        }
        authorizing.set(true);
        authorize_error.set(None);
        spawn_scoped(async move {
            let result = query_graph_data(
                "mutation AuthorizeApp($clientId: String!, $redirectUrl: String!, $codeChallenge: String, $state: String, $issuer: String, $resource: String) { authorizeApp(clientId: $clientId, redirectUrl: $redirectUrl, codeChallenge: $codeChallenge, state: $state, issuer: $issuer, resource: $resource) { redirectUrl } }",
                "AuthorizeApp",
                Endpoint::Metadata,
                authorize_variables(&params),
                &token,
            )
            .await;
            match result {
                Ok(data) => match redirect_url_from(&data) {
                    Some(url) => navigate_external(&append_theme(&url, &current_theme())),
                    None => {
                        authorizing.set(false);
                        authorize_error.set(Some(AUTHORIZATION_FAILED.to_string()));
                    }
                },
                Err(_) => {
                    authorizing.set(false);
                    authorize_error.set(Some(AUTHORIZATION_FAILED.to_string()));
                }
            }
        });
    });

    let authorize_for_hotkey = authorize;
    let hotkey_store = StoredValue::new_local(Closure::<dyn FnMut(&KeyboardEvent)>::new(
        move |event: &KeyboardEvent| {
            if event.key() != "Enter" {
                return;
            }
            let target_is_button = event
                .target()
                .and_then(|target| target.dyn_ref::<web_sys::Element>().cloned())
                .is_some_and(|element| element.tag_name().eq_ignore_ascii_case("button"));
            if target_is_button
                || authorizing.get_untracked()
                || registration.get_untracked().is_none()
            {
                return;
            }
            authorize_for_hotkey.run(());
        },
    ));
    if let Some(window) = web_sys::window() {
        hotkey_store.with_value(|callback| {
            let _ = window
                .add_event_listener_with_callback("keydown", callback.as_ref().unchecked_ref());
        });
    }
    on_cleanup(move || {
        if let Some(window) = web_sys::window() {
            hotkey_store.with_value(|callback| {
                let _ = window.remove_event_listener_with_callback(
                    "keydown",
                    callback.as_ref().unchecked_ref(),
                );
            });
        }
    });

    let cancel = Callback::new(move |_: ()| {
        navigate(HOME_TARGET, Default::default());
    });

    view! {
        <div class="authorize-page">
            {move || {
                if load_failed.get() {
                    return view! {
                        <div class="authorize-content">
                            <div class="authorize-card">
                                <div class="authorize-content authorize-content-stretch">
                                    <h2 class="authorize-title">{SOMETHING_WENT_WRONG.to_string()}</h2>
                                    <div class="authorize-error">{REGISTRATION_LOAD_ERROR.to_string()}</div>
                                </div>
                            </div>
                        </div>
                    }
                    .into_any();
                }
                let Some(current) = registration.get() else {
                    return ().into_any();
                };
                let params = request.get_value();
                let workspace_data = workspace.get();
                let workspace_name = workspace_data.as_ref().map(|(name, _)| name.clone());
                let workspace_logo = workspace_data.and_then(|(_, logo)| logo);
                let title = connect_title(&current.name, workspace_name.as_deref());
                let redirect_host = url_host(&params.redirect_uri);
                let identity = if current.is_verified {
                    Some(
                        view! {
                            <div class="authorize-identity" title={verified_notice_hint(&current.name.clone())}>
                                <span class="authorize-identity-icon" aria-hidden="true">
                                    <Icon name="IconCircleCheck" size=14 stroke=IconStroke::Md aria_hidden=true />
                                </span>
                                <div class="authorize-identity-text">{verified_notice(&current.name.clone())}</div>
                            </div>
                        }
                        .into_any(),
                    )
                } else if current.is_claiming_verified_client_name {
                    Some(
                        view! {
                            <div class="authorize-warning">
                                <div class="authorize-banner">
                                    <div class="authorize-banner-content">
                                        <span class="authorize-banner-icon" aria-hidden="true">
                                            <Icon name="IconAlertTriangle" size=16 stroke=IconStroke::Md aria_hidden=true />
                                        </span>
                                        <div class="authorize-banner-text">
                                            {claim_warning(&current.name.clone())}
                                        </div>
                                    </div>
                                </div>
                            </div>
                        }
                        .into_any(),
                    )
                } else {
                    None
                };
                let scopes = current.scopes.clone();
                let scope_items: Vec<_> = scopes
                    .iter()
                    .map(|scope| {
                        view! {
                            <li class="authorize-scope-item">
                                <div class="authorize-scope-icon">
                                    <Icon
                                        name=scope_icon(scope)
                                        size=16
                                        stroke=IconStroke::Sm
                                        aria_hidden=true
                                    />
                                </div>
                                <span>{scope_label(scope)}</span>
                            </li>
                        }
                        .into_any()
                    })
                    .collect();
                let app_name = current.name.clone();
                view! {
                    <div class="authorize-content">
                        <div class="authorize-card">
                            <div class="authorize-header">
                                <div class="authorize-logo-tile">
                                    <img class="authorize-logo" src="/images/integrations/twenty-logo.svg" alt="" />
                                    {workspace_name.clone().map(|name| view! {
                                        <div class="authorize-logo-badge">
                                            <Avatar
                                                name=name.clone()
                                                color_seed=name
                                                size=AvatarSize::Lg
                                                shape=AvatarShape::Square
                                                image_url=workspace_logo.clone().unwrap_or_default()
                                            />
                                        </div>
                                    })}
                                </div>
                                <div class="authorize-link-tile" aria-hidden="true">
                                    <Icon name="IconRefresh" size=16 stroke=IconStroke::Lg />
                                </div>
                                <div class="authorize-logo-tile">
                                    {current.logo_url.clone().map(|url| view! {
                                        <img class="authorize-logo" src=url alt="" />
                                    })}
                                    {current.logo_url.is_none().then(|| view! {
                                        <Avatar
                                            name=app_name.clone()
                                            color_seed=app_name.clone()
                                            size=AvatarSize::Xxl
                                            shape=AvatarShape::Square
                                        />
                                    })}
                                </div>
                            </div>
                            <div class="authorize-content authorize-content-stretch">
                                <h2 class="authorize-title">{title}</h2>
                                {identity}
                                {(!scopes.is_empty()).then(|| view! {
                                    <div class="authorize-permissions">
                                        <p class="authorize-permissions-intro">
                                            {format!("{}{PERMISSIONS_INTRO}", app_name.clone())}
                                        </p>
                                        <ul class="authorize-scope-list">{scope_items}</ul>
                                    </div>
                                })}
                                {redirect_host.clone().map(|host| view! {
                                    <p class="authorize-redirect">
                                        {REDIRECT_NOTICE_PREFIX}
                                        <span class="authorize-redirect-host">{host}</span>
                                    </p>
                                })}
                                {move || authorize_error.get().map(|message| view! {
                                    <div class="authorize-error">{message}</div>
                                })}
                                <div class="authorize-actions">
                                    {move || {
                                        let busy = authorizing.get();
                                        let label = if busy {
                                            AUTHORIZING_LABEL
                                        } else {
                                            "Authorize"
                                        };
                                        view! {
                                            <Button
                                                variant=ButtonVariant::Outline
                                                full_width=true
                                                disabled=busy
                                                on_click=Callback::new(move |_: leptos::web_sys::MouseEvent| cancel.run(()))
                                            >
                                                {"Cancel"}
                                            </Button>
                                            <Button
                                                variant=ButtonVariant::Solid
                                                full_width=true
                                                disabled=busy
                                                loading=busy
                                                on_click=Callback::new(move |_: leptos::web_sys::MouseEvent| authorize.run(()))
                                            >
                                                {label}
                                            </Button>
                                        }
                                    }}
                                </div>
                            </div>
                        </div>
                    </div>
                }
                .into_any()
            }}
        </div>
    }
}

pub const GETTING_STARTED_HEADING: &str = "Finish your setup";
pub const GETTING_STARTED_TRIAL_SINGULAR: &str = "day left in your trial";
pub const GETTING_STARTED_TRIAL_PLURAL: &str = "days left in your trial";
pub const GETTING_STARTED_LOADING_LABEL: &str = "Loading your progress";
pub const GETTING_STARTED_ERROR_TITLE: &str = "Could not load Getting started.";
pub const GETTING_STARTED_RETRY_LABEL: &str = "Try again";
pub const GETTING_STARTED_STEPS_LABEL: &str = "Getting started steps";
pub const GETTING_STARTED_STACK_MAX: usize = 3;

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct GettingStartedStep {
    pub action_key: String,
    pub title: String,
    pub done_title: String,
    pub description: String,
    pub done_description: String,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct GettingStartedProgress {
    pub steps: Vec<GettingStartedStep>,
    pub completed: Vec<String>,
    pub selected: Option<String>,
}

impl GettingStartedProgress {
    pub fn action_keys(&self) -> Vec<String> {
        self.steps
            .iter()
            .map(|step| step.action_key.clone())
            .collect()
    }

    pub fn step(&self, action_key: Option<&str>) -> Option<&GettingStartedStep> {
        let action_key = action_key?;
        self.steps.iter().find(|step| step.action_key == action_key)
    }

    pub fn is_completed(&self, action_key: Option<&str>) -> bool {
        action_key.is_some_and(|key| self.completed.iter().any(|done| done == key))
    }
}

pub fn trial_heading(days_left: Option<u32>) -> String {
    match days_left {
        None => GETTING_STARTED_HEADING.to_string(),
        Some(1) => format!("1 {}", GETTING_STARTED_TRIAL_SINGULAR),
        Some(days) => format!("{} {}", days, GETTING_STARTED_TRIAL_PLURAL),
    }
}

pub fn displayed_step(
    keys: &[String],
    completed: &[String],
    selected: Option<&str>,
) -> Option<String> {
    let current = keys
        .iter()
        .find(|key| !completed.iter().any(|done| done == *key))
        .or_else(|| keys.first())
        .cloned();
    selected.map(str::to_string).or(current)
}

pub struct StackedStep {
    pub depth: usize,
    pub step: GettingStartedStep,
}

pub fn stacked_steps(steps: &[GettingStartedStep], selected: Option<&str>) -> Vec<StackedStep> {
    let index = selected
        .and_then(|key| steps.iter().position(|step| step.action_key == key))
        .unwrap_or_default();
    let mut rotated: Vec<&GettingStartedStep> = steps[index + 1..].iter().collect();
    rotated.extend(steps[..index].iter());
    rotated
        .into_iter()
        .take(GETTING_STARTED_STACK_MAX)
        .enumerate()
        .map(|(depth, step)| StackedStep {
            depth: depth + 1,
            step: step.clone(),
        })
        .collect()
}

pub fn progress_from(data: &Value) -> GettingStartedProgress {
    let progress = data
        .get("gettingStartedProgress")
        .cloned()
        .unwrap_or_default();
    let text = |step: &Value, key: &str| {
        step.get(key)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let steps = progress
        .get("steps")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|step| GettingStartedStep {
                    action_key: text(step, "actionKey"),
                    title: text(step, "title"),
                    done_title: text(step, "doneTitle"),
                    description: text(step, "description"),
                    done_description: text(step, "doneDescription"),
                })
                .collect()
        })
        .unwrap_or_default();
    GettingStartedProgress {
        steps,
        completed: progress
            .get("completedStepActionKeys")
            .and_then(Value::as_array)
            .map(|rows| {
                rows.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        selected: progress
            .get("selectedStepActionKey")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

#[component]
fn GettingStartedSteps(progress: RwSignal<GettingStartedProgress>) -> impl IntoView {
    let select = Callback::new(move |key: String| {
        let token = read_storage("nudge.token").unwrap_or_default();
        if token.is_empty() {
            return;
        }
        spawn_scoped(async move {
            let result = query_graph_data(
                UPDATE_GETTING_STARTED_DOCUMENT,
                "UpdateGettingStarted",
                Endpoint::Metadata,
                json!({ "input": { "selectedStepActionKey": key } }),
                &token,
            )
            .await;
            if let Ok(data) = result {
                progress.set(progress_from(&data));
            }
        });
    });

    view! {
        <div class="getting-started-body">
            {move || {
                let current = progress.get();
                let keys = current.action_keys();
                let selected = displayed_step(&keys, &current.completed, current.selected.as_deref());
                let stack = stacked_steps(&current.steps, selected.as_deref());
                let active = current.step(selected.as_deref());
                let active_done = current.is_completed(selected.as_deref());
                let active_title = active
                    .map(|step| {
                        if active_done {
                            step.done_title.clone()
                        } else {
                            step.title.clone()
                        }
                    })
                    .unwrap_or_default();
                let active_description = active
                    .map(|step| {
                        if active_done {
                            step.done_description.clone()
                        } else {
                            step.description.clone()
                        }
                    })
                    .unwrap_or_default();
                view! {
                    <nav class="getting-started-stack" aria-label=GETTING_STARTED_STEPS_LABEL>
                        {stack
                            .into_iter()
                            .map(|item| {
                                let done = current.is_completed(Some(&item.step.action_key));
                                let label = if done {
                                    item.step.done_title.clone()
                                } else {
                                    item.step.title.clone()
                                };
                                let key = item.step.action_key.clone();
                                let on_click = move |_| select.run(key.clone());
                                view! {
                                    <button
                                        type="button"
                                        class="getting-started-stacked-step"
                                        data-depth=item.depth.to_string()
                                        data-completed=done.then_some("true")
                                        on:click=on_click
                                    >
                                        <span class="getting-started-step-icon"></span>
                                        <span class="getting-started-step-label">{label}</span>
                                    </button>
                                }
                            })
                            .collect_view()}
                    </nav>
                    <div class="getting-started-active">
                        <p class="getting-started-active-title">{active_title}</p>
                        <p class="getting-started-active-description">{active_description}</p>
                    </div>
                }
            }}
        </div>
    }
}

#[component]
pub fn GettingStartedPage() -> impl IntoView {
    ensure_auth_pages_css();
    let navigate = use_navigate();
    let progress = RwSignal::new(GettingStartedProgress::default());
    let settled = RwSignal::new(false);
    let failed = RwSignal::new(false);
    let reload = RwSignal::new(0_u32);

    let navigate_for_effect = navigate.clone();
    Effect::new(move |_| {
        reload.get();
        failed.set(false);
        settled.set(false);
        let token = read_storage("nudge.token").unwrap_or_default();
        if token.is_empty() {
            navigate_for_effect(SIGN_IN_TARGET, Default::default());
            return;
        }
        spawn_scoped(async move {
            let result = query_graph_data(
                GETTING_STARTED_PROGRESS_DOCUMENT,
                "GettingStartedProgress",
                Endpoint::Metadata,
                json!({}),
                &token,
            )
            .await;
            match result {
                Ok(data) => progress.set(progress_from(&data)),
                Err(_) => failed.set(true),
            }
            settled.set(true);
        });
    });

    view! {
        <div class="getting-started-page">
            <div class="getting-started-content">
                <div class="getting-started-heading">
                    <div class="getting-started-countdown">
                        <p class="getting-started-step-title">{trial_heading(None)}</p>
                    </div>
                </div>
                {move || {
                    if failed.get() {
                        return view! {
                            <div class="getting-started-error" role="alert">
                                <p class="getting-started-error-title">{GETTING_STARTED_ERROR_TITLE}</p>
                                <Button
                                    variant=ButtonVariant::Outline
                                    on_click=Callback::new(move |_: leptos::web_sys::MouseEvent| {
                                        reload.update(|count| *count += 1)
                                    })
                                >
                                    {GETTING_STARTED_RETRY_LABEL}
                                </Button>
                            </div>
                        }
                        .into_any();
                    }
                    if !settled.get() {
                        return view! {
                            <div class="getting-started-loader" role="status" aria-label={GETTING_STARTED_LOADING_LABEL}>
                            </div>
                        }
                        .into_any();
                    }
                    view! { <GettingStartedSteps progress=progress /> }.into_any()
                }}
            </div>
        </div>
    }
}

#[cfg(target_arch = "wasm32")]
fn current_search() -> String {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn current_search() -> String {
    String::new()
}

fn navigate_external(url: &str) {
    if let Some(window) = web_sys::window() {
        let _ = window.location().assign(url);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authorize_request_accepts_snake_and_camel_case_params() {
        let snake =
            parse_query("?client_id=abc&redirect_uri=https%3A%2F%2Fapp.example%2Fcb&state=s");
        let request = AuthorizeRequest::from_pairs(&snake);
        assert_eq!(request.client_id, "abc");
        assert_eq!(request.redirect_uri, "https://app.example/cb");
        assert_eq!(request.state.as_deref(), Some("s"));
        assert!(request.is_actionable());

        let camel = parse_query("?clientId=abc&redirectUrl=https%3A%2F%2Fapp.example%2Fcb");
        let camel = AuthorizeRequest::from_pairs(&camel);
        assert_eq!(camel.client_id, request.client_id);
        assert_eq!(camel.redirect_uri, request.redirect_uri);
        assert_eq!(camel.state, None);
        assert!(camel.is_actionable());
    }

    #[test]
    fn authorize_request_missing_redirect_uri_is_not_actionable() {
        let pairs = parse_query("?client_id=abc");
        let request = AuthorizeRequest::from_pairs(&pairs);
        assert_eq!(request.client_id, "abc");
        assert!(!request.is_actionable());
        assert!(AuthorizeRequest::default().client_id.is_empty());
    }

    #[test]
    fn url_host_drops_scheme_credentials_and_port() {
        assert_eq!(
            url_host("https://connect.example.invalid/callback").as_deref(),
            Some("connect.example.invalid")
        );
        assert_eq!(
            url_host("http://user:pass@localhost:3000/x?y=1").as_deref(),
            Some("localhost")
        );
        assert_eq!(url_host("not a url").as_deref(), None);
    }

    #[test]
    fn append_theme_preserves_existing_query_and_fragment() {
        assert_eq!(
            append_theme("https://app.example/cb?code=1", "dark"),
            "https://app.example/cb?code=1&theme=dark"
        );
        assert_eq!(
            append_theme("https://app.example/cb#frag", "light"),
            "https://app.example/cb?theme=light#frag"
        );
        assert_eq!(append_theme("", "light"), "");
    }

    #[test]
    fn registration_parses_reference_shape_and_ignores_null() {
        let data = json!({
            "findApplicationRegistrationByClientId": {
                "id": "r1",
                "name": "Twenty CLI",
                "logoUrl": null,
                "isVerified": true,
                "isClaimingVerifiedClientName": false,
                "oAuthScopes": ["api", "profile"]
            }
        });
        let parsed = registration_from(&data).expect("registration");
        assert_eq!(parsed.name, "Twenty CLI");
        assert!(parsed.is_verified);
        assert_eq!(
            parsed.scopes,
            vec!["api".to_string(), "profile".to_string()]
        );
        assert_eq!(parsed.logo_url, None);
        assert_eq!(
            registration_from(&json!({ "findApplicationRegistrationByClientId": null })),
            None
        );
    }

    #[test]
    fn connect_title_falls_back_to_account_when_workspace_missing() {
        assert_eq!(
            connect_title("Twenty CLI", Some("My Workspace")),
            "Connect Twenty CLI to My Workspace"
        );
        assert_eq!(
            connect_title("Twenty CLI", None),
            "Connect Twenty CLI to your account"
        );
        assert_eq!(
            connect_title("Twenty CLI", Some("")),
            "Connect Twenty CLI to your account"
        );
    }

    #[test]
    fn scope_labels_and_icons_match_reference() {
        assert_eq!(scope_label("api"), "Access your workspace data");
        assert_eq!(scope_label("profile"), "Read your profile");
        assert_eq!(scope_label("unknown"), "unknown");
        assert_eq!(scope_icon("api"), "IconDatabase");
        assert_eq!(scope_icon("profile"), "IconUserCircle");
        assert_eq!(scope_icon("unknown"), "IconDatabase");
    }

    #[test]
    fn dpa_target_follows_onboarding_status_order() {
        assert_eq!(dpa_target(None), LEGAL_DPA_TARGET);
        assert_eq!(dpa_target(Some("COMPLETED")), LEGAL_DPA_TARGET);
        assert_eq!(
            dpa_target(Some("WORKSPACE_ACTIVATION")),
            WORKSPACE_ACTIVATION_TARGET
        );
        assert_eq!(dpa_target(Some("PROFILE_CREATION")), CREATE_PROFILE_TARGET);
        assert_eq!(dpa_target(Some("SYNC_EMAIL")), SYNC_EMAILS_TARGET);
        assert_eq!(dpa_target(Some("INVITE_TEAM")), INVITE_TEAM_TARGET);
        assert_eq!(dpa_target(Some("BOOK_CALL")), BOOK_CALL_TARGET);
        assert_eq!(dpa_target(Some("PLAN_REQUIRED")), PLAN_REQUIRED_TARGET);
    }

    #[test]
    fn authorize_variables_send_optional_parameters_only_when_present() {
        let request = AuthorizeRequest {
            client_id: "client".to_string(),
            redirect_uri: "https://app.example/cb".to_string(),
            code_challenge: Some("challenge".to_string()),
            state: None,
            issuer: None,
            resource: None,
        };
        let variables = authorize_variables(&request);
        assert_eq!(variables["clientId"], json!("client"));
        assert_eq!(variables["codeChallenge"], json!("challenge"));
        assert!(variables["state"].is_null());
    }

    #[test]
    fn redirect_url_is_read_from_the_authorize_mutation_envelope() {
        let data = json!({ "authorizeApp": { "redirectUrl": "https://app.example/cb?code=1" } });
        assert_eq!(
            redirect_url_from(&data).as_deref(),
            Some("https://app.example/cb?code=1")
        );
        assert_eq!(
            redirect_url_from(&json!({ "authorizeApp": { "redirectUrl": "" } })),
            None
        );
    }

    #[test]
    fn getting_started_heading_follows_the_trial_visibility_rule() {
        assert_eq!(trial_heading(None), "Finish your setup");
        assert_eq!(trial_heading(Some(1)), "1 day left in your trial");
        assert_eq!(trial_heading(Some(12)), "12 days left in your trial");
    }

    #[test]
    fn getting_started_selection_prefers_the_first_remaining_step() {
        let keys: Vec<String> = ["a", "b", "c"].iter().map(ToString::to_string).collect();
        let one_done = vec![String::from("a")];
        assert_eq!(displayed_step(&keys, &one_done, None).as_deref(), Some("b"));
        assert_eq!(
            displayed_step(&keys, &one_done, Some("c")).as_deref(),
            Some("c")
        );
        let all_done: Vec<String> = ["a", "b", "c"].iter().map(ToString::to_string).collect();
        assert_eq!(displayed_step(&keys, &all_done, None).as_deref(), Some("a"));
        assert_eq!(displayed_step(&[], &[], None), None);
    }

    #[test]
    fn getting_started_progress_reads_the_progress_envelope() {
        let data = json!({
            "gettingStartedProgress": {
                "steps": [
                    { "actionKey": "CONNECT_GMAIL", "title": "Connect Gmail",
                      "doneTitle": "Gmail connected", "description": "Read your inbox",
                      "doneDescription": "Inbox is syncing" },
                    { "actionKey": "CREATE_WORKFLOW", "title": "Create a workflow",
                      "doneTitle": "Workflow created", "description": "Automate a task",
                      "doneDescription": "Workflow is live" }
                ],
                "completedStepActionKeys": ["CONNECT_GMAIL"],
                "selectedStepActionKey": null
            }
        });
        let progress = progress_from(&data);
        assert_eq!(progress.steps.len(), 2);
        assert_eq!(
            progress.action_keys(),
            vec!["CONNECT_GMAIL", "CREATE_WORKFLOW"]
        );
        assert!(progress.is_completed(Some("CONNECT_GMAIL")));
        assert!(!progress.is_completed(Some("CREATE_WORKFLOW")));
        assert_eq!(
            progress
                .step(Some("CONNECT_GMAIL"))
                .map(|s| s.done_title.as_str()),
            Some("Gmail connected")
        );
        assert_eq!(progress.selected, None);
    }

    #[test]
    fn getting_started_stack_rotates_after_the_active_step() {
        let steps: Vec<GettingStartedStep> = ["a", "b", "c", "d", "e"]
            .iter()
            .map(|key| GettingStartedStep {
                action_key: (*key).to_string(),
                ..Default::default()
            })
            .collect();
        let stack = stacked_steps(&steps, Some("b"));
        assert_eq!(
            stack
                .iter()
                .map(|item| (item.step.action_key.as_str(), item.depth))
                .collect::<Vec<_>>(),
            vec![("c", 1), ("d", 2), ("e", 3)]
        );
        let from_last = stacked_steps(&steps, Some("e"));
        assert_eq!(
            from_last
                .iter()
                .map(|item| item.step.action_key.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "b", "c"]
        );
        assert_eq!(stacked_steps(&steps, None).len(), GETTING_STARTED_STACK_MAX);
    }

    #[test]
    fn an_empty_or_absent_progress_answer_yields_no_steps() {
        for data in [
            json!({ "gettingStartedProgress": null }),
            json!({ "gettingStartedProgress": { "steps": [] } }),
            json!({}),
        ] {
            let progress = progress_from(&data);
            assert!(progress.steps.is_empty());
            assert_eq!(
                displayed_step(&progress.action_keys(), &progress.completed, None),
                None
            );
        }
    }
}
