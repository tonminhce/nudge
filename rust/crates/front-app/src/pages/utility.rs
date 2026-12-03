use front_core::client::Endpoint;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use serde_json::json;
use serde_json::Value;

use crate::app::read_storage;
use crate::app::spawn_scoped;
use crate::pages::core_index::query_graph_data;
use crate::pages::onboarding::ensure_onboarding_css;
use crate::pages::onboarding::PULSE_LOGO_CLASS;

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub const MOBILE_MEDIA_QUERY: &str = "(max-width: 768px)";
pub const HOME_TARGET: &str = "/";
pub const NOT_FOUND_TARGET: &str = "/not-found";
pub const CHAT_TARGET: &str = "/chat";

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
const ONBOARDING_STATUS_DOCUMENT: &str =
    "query CurrentUserOnboardingStatus { currentUser { onboardingStatus } }";
const PAGE_LAYOUT_DOCUMENT: &str =
    "query GetPageLayout($id: String!) { getPageLayout(id: $id) { id name type } }";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GatedStep {
    SyncEmails,
    InviteTeam,
    BookCall,
    PlanRequired,
}

impl GatedStep {
    pub fn status_token(self) -> &'static str {
        match self {
            GatedStep::SyncEmails => "SYNC_EMAIL",
            GatedStep::InviteTeam => "INVITE_TEAM",
            GatedStep::BookCall => "BOOK_CALL",
            GatedStep::PlanRequired => "PLAN_REQUIRED",
        }
    }
}

pub fn step_gate_target(status: Option<&str>, step: GatedStep) -> Option<&'static str> {
    match status {
        Some(current) if current != step.status_token() => Some(HOME_TARGET),
        _ => None,
    }
}

pub fn inbox_target(tail: &str) -> String {
    if tail.is_empty() {
        CHAT_TARGET.to_string()
    } else {
        format!("{CHAT_TARGET}/{tail}")
    }
}

pub fn standalone_page_layout_present(data: &Value) -> bool {
    data.get("getPageLayout")
        .filter(|layout| layout.is_object())
        .and_then(|layout| layout.get("type"))
        .and_then(Value::as_str)
        == Some("STANDALONE_PAGE")
}

pub fn onboarding_status_of(data: &Value) -> Option<String> {
    data.get("currentUser")
        .and_then(|user| user.get("onboardingStatus"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

#[component]
fn UtilityPending() -> impl IntoView {
    view! {
        <div class="onboarding-layout">
            <div class="onboarding-verify-layout">
                <div class={PULSE_LOGO_CLASS}></div>
            </div>
        </div>
    }
}

pub fn mobile_viewport_matches() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        web_sys::window()
            .and_then(|window| window.match_media(MOBILE_MEDIA_QUERY).ok().flatten())
            .map(|query| query.matches())
            .unwrap_or(false)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        false
    }
}

#[component]
pub fn HomePage() -> impl IntoView {
    let navigate = use_navigate();
    Effect::new(move |_| {
        if !mobile_viewport_matches() {
            navigate(HOME_TARGET, Default::default());
        }
    });

    view! { <div class="route-gate" data-route-gate="home" /> }
}

#[component]
pub fn InboxRedirect() -> impl IntoView {
    let params = use_params_map();
    let navigate = use_navigate();
    Effect::new(move |_| {
        let tail = params.get().get("rest").unwrap_or_default();
        navigate(&inbox_target(&tail), Default::default());
    });

    view! { <div class="route-gate" data-route-gate="inbox" /> }
}

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[component]
pub fn OnboardingStepGate(step: GatedStep) -> impl IntoView {
    let status = RwSignal::new(None::<String>);
    let navigate = use_navigate();

    Effect::new(move |_| {
        ensure_onboarding_css();
        let token = read_storage("nudge.token").unwrap_or_default();
        if token.is_empty() {
            return;
        }
        spawn_scoped(async move {
            let result = query_graph_data(
                ONBOARDING_STATUS_DOCUMENT,
                "CurrentUserOnboardingStatus",
                Endpoint::Metadata,
                json!({}),
                &token,
            )
            .await;
            if let Ok(data) = result {
                status.set(onboarding_status_of(&data));
            }
        });
    });

    Effect::new(move |_| {
        if let Some(target) = step_gate_target(status.get().as_deref(), step) {
            navigate(target, Default::default());
        }
    });

    view! { <UtilityPending /> }
}

#[component]
pub fn AuthorizeGate() -> impl IntoView {
    let navigate = use_navigate();

    Effect::new(move |_| {
        navigate(NOT_FOUND_TARGET, Default::default());
    });

    view! { <div class="route-gate" data-route-gate="authorize" /> }
}

#[component]
pub fn PageLayoutGate() -> impl IntoView {
    let params = use_params_map();
    let navigate = use_navigate();
    let layout = RwSignal::new(None::<Value>);
    let settled = RwSignal::new(false);
    let navigate_for_param = navigate.clone();

    Effect::new(move |_| {
        let id = params
            .get()
            .get("id")
            .filter(|id| !id.is_empty())
            .unwrap_or_default();
        let token = read_storage("nudge.token").unwrap_or_default();
        if id.is_empty() {
            navigate_for_param(NOT_FOUND_TARGET, Default::default());
            return;
        }
        if token.is_empty() {
            settled.set(true);
            return;
        }
        spawn_scoped(async move {
            let result = query_graph_data(
                PAGE_LAYOUT_DOCUMENT,
                "GetPageLayout",
                Endpoint::Metadata,
                json!({ "id": id }),
                &token,
            )
            .await;
            if let Ok(data) = result {
                layout.set(Some(data));
            }
            settled.set(true);
        });
    });

    Effect::new(move |_| {
        if settled.get() && !standalone_page_layout_present(&layout.get().unwrap_or_default()) {
            navigate(NOT_FOUND_TARGET, Default::default());
        }
    });

    view! { <div class="route-gate" data-route-gate="page-layout" /> }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const REFERENCE_ROUTES: &str =
        include_str!("../../../../parity/frontend/utility/reference-routes.json");

    fn reference_url(name: &str) -> String {
        let document: Value = serde_json::from_str(REFERENCE_ROUTES).unwrap();
        document
            .get(name)
            .unwrap_or_else(|| panic!("reference capture for {name} is missing"))
            .get("url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    fn reference_path(name: &str) -> String {
        let url = reference_url(name);
        let after_authority = url.split_once("://").map(|(_, rest)| rest).unwrap_or(&url);
        let path = match after_authority.split_once('/') {
            Some((_, rest)) => format!("/{rest}"),
            None => String::new(),
        };
        path.split('?').next().unwrap_or_default().to_string()
    }

    #[test]
    fn inbox_tail_is_carried_to_the_chat_surface() {
        assert_eq!(inbox_target(""), "/chat");
        assert_eq!(inbox_target("thread-0001"), "/chat/thread-0001");
        assert_eq!(
            inbox_target("thread-0001/message/9"),
            "/chat/thread-0001/message/9"
        );
    }

    #[test]
    fn step_gate_releases_only_users_past_the_step() {
        assert_eq!(
            step_gate_target(Some("SYNC_EMAIL"), GatedStep::SyncEmails),
            None
        );
        assert_eq!(
            step_gate_target(Some("COMPLETED"), GatedStep::SyncEmails),
            Some("/")
        );
        assert_eq!(
            step_gate_target(Some("INVITE_TEAM"), GatedStep::InviteTeam),
            None
        );
        assert_eq!(
            step_gate_target(Some("COMPLETED"), GatedStep::BookCall),
            Some("/")
        );
        assert_eq!(
            step_gate_target(Some("BOOK_CALL"), GatedStep::BookCall),
            None
        );
        assert_eq!(
            step_gate_target(Some("COMPLETED"), GatedStep::PlanRequired),
            Some("/")
        );
        assert_eq!(step_gate_target(None, GatedStep::PlanRequired), None);
    }

    #[test]
    fn only_a_standalone_page_layout_keeps_the_route() {
        assert!(standalone_page_layout_present(&json!({
            "getPageLayout": { "id": "p1", "type": "STANDALONE_PAGE" }
        })));
        assert!(!standalone_page_layout_present(&json!({
            "getPageLayout": { "id": "p1", "type": "DASHBOARD" }
        })));
        assert!(!standalone_page_layout_present(&json!({
            "getPageLayout": { "id": "p1" }
        })));
        assert!(!standalone_page_layout_present(
            &json!({ "getPageLayout": null })
        ));
        assert!(!standalone_page_layout_present(&json!({})));
        assert!(!standalone_page_layout_present(&Value::Null));
    }

    #[test]
    fn the_mobile_breakpoint_is_the_reference_media_query() {
        assert_eq!(MOBILE_MEDIA_QUERY, "(max-width: 768px)");
        assert!(!mobile_viewport_matches());
    }

    #[test]
    fn onboarding_status_reads_the_current_user_field() {
        assert_eq!(
            onboarding_status_of(&json!({ "currentUser": { "onboardingStatus": "COMPLETED" } }))
                .as_deref(),
            Some("COMPLETED")
        );
        assert_eq!(
            onboarding_status_of(&json!({ "currentUser": { "onboardingStatus": null } })),
            None
        );
        assert_eq!(onboarding_status_of(&json!({})), None);
    }

    #[test]
    fn reference_sends_finished_steps_to_the_default_home_page() {
        for name in [
            "sync-emails",
            "invite-team",
            "book-call",
            "plan-required",
            "home",
        ] {
            let path = reference_path(name);
            assert!(path.starts_with("/objects/"), "{name} landed on {path}");
        }
    }

    #[test]
    fn reference_moves_inbox_to_chat_and_unknown_targets_to_not_found() {
        assert_eq!(reference_path("inbox"), "/chat");
        assert_eq!(reference_path("inbox-thread"), "/chat/thread-0001");
        assert_eq!(reference_path("page-id"), "/not-found");
        assert_eq!(reference_path("page-dashboard"), "/not-found");
        assert_eq!(reference_path("authorize"), "/not-found");
        assert_eq!(reference_path("authorize-client"), "/not-found");
        assert_eq!(reference_path("home-mobile"), "/home");
        assert_eq!(reference_path("dpa"), "/settings/legal/dpa");
    }
}
