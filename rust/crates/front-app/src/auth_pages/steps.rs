use front_core::client::Endpoint;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use serde_json::json;
use serde_json::Value;

use crate::app::read_storage;
use crate::app::spawn_scoped;
use crate::pages::core_index::query_graph_data;
use crate::pages::utility::onboarding_status_of;
use crate::pages::utility::GatedStep;
use crate::pages::utility::HOME_TARGET;

use super::ensure_auth_pages_css;
use super::step_status_target;
use super::SIGN_IN_TARGET;

const FLOW_DOCUMENT: &str = concat!(
    "query CurrentUserOnboardingFlow { currentUser { onboardingStatus previousOnboardingStatus ",
    "firstName lastName email workspaceMember { id name { firstName lastName } avatarUrl } } }"
);
const UPDATE_PROFILE_DOCUMENT: &str = concat!(
    "mutation UpdateWorkspaceMemberSettings($input: UpdateWorkspaceMemberSettingsInput!) { ",
    "updateWorkspaceMemberSettings(input: $input) }"
);
const SKIP_SYNC_EMAIL_DOCUMENT: &str = concat!(
    "mutation SkipSyncEmailOnboardingStep($isAutoSkipped: Boolean!) { ",
    "skipSyncEmailOnboardingStep(isAutoSkipped: $isAutoSkipped) { success } }"
);
const SEND_INVITATIONS_DOCUMENT: &str = concat!(
    "mutation SendInvitations($emails: [String!]!, $roleId: UUID) { sendInvitations(",
    "emails: $emails, roleId: $roleId) { success errors result { ",
    "... on WorkspaceInvitation { id email roleId expiresAt } } } }"
);
const COMPLETE_BOOK_CALL_DOCUMENT: &str = concat!(
    "mutation CompleteBookCallOnboardingStep($hasBookedCall: Boolean!, $isAutoSkipped: Boolean!) { ",
    "completeBookCallOnboardingStep(hasBookedCall: $hasBookedCall, isAutoSkipped: $isAutoSkipped) ",
    "{ success } }"
);
const ACTIVATE_WORKSPACE_DOCUMENT: &str = concat!(
    "mutation ActivateWorkspace($input: ActivateWorkspaceInput!) { activateWorkspace(data: $input) ",
    "{ id } }"
);
const LIST_PLANS_DOCUMENT: &str = concat!(
    "query listPlans { listPlans { planKey isSellable isCheckoutDefault ",
    "upgradePlanKeys downgradePlanKeys } }"
);

pub const CREATE_PROFILE_TITLE: &str = "Create profile";
pub const CREATE_PROFILE_SUBTITLE: &str = "How you'll appear to teammates and agents.";
pub const FIRST_NAME_LABEL: &str = "First Name";
pub const LAST_NAME_LABEL: &str = "Last name";
pub const JOB_TITLE_LABEL: &str = "Job Title";
pub const FIRST_NAME_PLACEHOLDER: &str = "Tim";
pub const LAST_NAME_PLACEHOLDER: &str = "Apple";
pub const JOB_TITLE_PLACEHOLDER: &str = "Head of Partnerships";
pub const FIRST_NAME_REQUIRED: &str = "First name can not be empty";
pub const LAST_NAME_REQUIRED: &str = "Last name can not be empty";
pub const UPLOAD_PICTURE_LABEL: &str = "Upload profile picture";

pub const SYNC_EMAILS_TITLE: &str = "Import your contacts";
pub const SYNC_EMAILS_SUBTITLE: &str = concat!(
    "Connect your email and calendar to see your entire network instantly. ",
    "Takes only 30 seconds."
);
pub const SYNC_EMAILS_PRIVACY_NOTE: &str = "Only you will be able to see your emails and events";
pub const CONTINUE_WITH_MICROSOFT: &str = "Continue with Microsoft";
pub const CONTINUE_WITH_GOOGLE: &str = "Continue with Google";
pub const TRUST_BADGE_SOC2: &str = "SOC2";
pub const TRUST_BADGE_GDPR: &str = "GDPR";
pub const PREVIEW_COMPANIES: &str = "Companies";

pub const INVITE_TEAM_TITLE: &str = "Invite your team";
pub const INVITE_TEAM_SUBTITLE: &str = "Get the most out of your workspace by inviting your team.";
pub const INVITE_TEAM_ARIA_PREFIX: &str = "Teammate's email";

pub const BOOK_CALL_TITLE: &str = "Talk to our team";
pub const BOOK_CALL_SUBTITLE: &str =
    "Book a 15-minute call and we'll help you get your workspace production-ready.";

pub const PLAN_TITLE_TRIAL: &str = "Upgrade your free trial";
pub const PLAN_TITLE_SUBSCRIPTION: &str = "Start your subscription";
pub const PLAN_SUBTITLE_SUBSCRIPTION: &str = "Insert your billing details to subscribe.";
pub const PLAN_SUBTITLE_TRIAL: &str =
    "Insert your billing details to get a free trial and more AI credits";
pub const PLAN_ARIA: &str = "Trial plan";
pub const PLAN_CARD_UPGRADED: &str = "Upgraded";
pub const PLAN_CARD_FREE_SUFFIX: &str = "· FREE";
pub const PLAN_NOTE_TRIAL: &str =
    "No charge will be made. You'll receive an email reminder 7 days before it ends.";
pub const PLAN_ERROR_TITLE: &str = "We couldn't load the plans";
pub const PLAN_ERROR_SUBTITLE: &str =
    "Something went wrong while contacting our billing service. Please try again.";
pub const PLAN_ERROR_RETRY: &str = "Try again";

pub const ACTIVATION_FAILED_TITLE: &str = "Workspace creation failed";
pub const ACTIVATION_FAILED_SUBTITLE: &str =
    "Something went wrong while creating your workspace. Please try again.";
pub const ACTIVATION_RETRY: &str = "Retry";

pub const CONTINUE_LABEL: &str = "Continue";
pub const INVITE_LABEL: &str = "Invite";
pub const SKIP_LABEL: &str = "Skip";
pub const LOG_OUT_LABEL: &str = "Log out";
pub const BOOK_A_CALL_LABEL: &str = "Book a Call";
pub const GO_BACK_LABEL: &str = "Go back";

pub const ANIMATED_ITEM_STAGGER_SECONDS: f32 = 0.07;
pub const INVITE_TEAM_ROW_COUNT: usize = 3;

const PLACEHOLDERS: [&str; 4] = [
    "tim@apple.com",
    "phil@apple.com",
    "jony@apple.com",
    "craig@apple.com",
];

const ACTIVATION_LEADS: [&str; 5] = [
    "Verifying your",
    "Creating your",
    "Setting up your",
    "Creating your",
    "Prefilling your",
];

const ACTIVATION_TAILS: [&str; 5] = [
    "login token",
    "workspace",
    "database",
    "data model",
    "workspace data",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OnboardingRoute {
    WorkspaceActivation,
    CreateProfile,
    SyncEmails,
    InviteTeam,
    BookCall,
    PlanRequired,
}

impl OnboardingRoute {
    pub fn status_token(self) -> &'static str {
        match self {
            OnboardingRoute::WorkspaceActivation => "WORKSPACE_ACTIVATION",
            OnboardingRoute::CreateProfile => "PROFILE_CREATION",
            OnboardingRoute::SyncEmails => GatedStep::SyncEmails.status_token(),
            OnboardingRoute::InviteTeam => GatedStep::InviteTeam.status_token(),
            OnboardingRoute::BookCall => GatedStep::BookCall.status_token(),
            OnboardingRoute::PlanRequired => GatedStep::PlanRequired.status_token(),
        }
    }

    pub fn path(self) -> &'static str {
        match self {
            OnboardingRoute::WorkspaceActivation => "/workspace-activation",
            OnboardingRoute::CreateProfile => "/create/profile",
            OnboardingRoute::SyncEmails => "/sync/emails",
            OnboardingRoute::InviteTeam => "/invite-team",
            OnboardingRoute::BookCall => "/book-call",
            OnboardingRoute::PlanRequired => "/plan-required",
        }
    }
}

pub fn next_status(status: Option<&str>) -> Option<&'static str> {
    match status {
        Some("WORKSPACE_ACTIVATION") => Some("SYNC_EMAIL"),
        Some("SYNC_EMAIL") => Some("PROFILE_CREATION"),
        Some("PROFILE_CREATION") => Some("INVITE_TEAM"),
        Some("INVITE_TEAM") | Some("BOOK_CALL") | Some("PLAN_REQUIRED") => Some("COMPLETED"),
        Some("COMPLETED") => Some("COMPLETED"),
        _ => None,
    }
}

pub fn onboarding_route_target(
    is_authed: bool,
    status: Option<&str>,
    route: OnboardingRoute,
) -> Option<&'static str> {
    if !is_authed {
        return Some(SIGN_IN_TARGET);
    }
    match status {
        Some("COMPLETED") => Some(HOME_TARGET),
        Some(current) if current != route.status_token() => step_status_target(current),
        _ => None,
    }
}

pub fn activation_message_count(is_activating: bool) -> usize {
    if is_activating {
        ACTIVATION_LEADS.len()
    } else {
        1
    }
}

pub fn animated_item_delay(index: usize) -> f32 {
    ANIMATED_ITEM_STAGGER_SECONDS * index.min(5) as f32
}

pub fn invite_row_placeholder(index: usize) -> &'static str {
    PLACEHOLDERS.get(index).copied().unwrap_or(PLACEHOLDERS[3])
}

pub fn invite_row_aria_label(index: usize) -> String {
    format!("{INVITE_TEAM_ARIA_PREFIX} {}", index + 1)
}

pub fn profile_error(first_name: &str, last_name: &str) -> Option<&'static str> {
    if first_name.trim().is_empty() {
        return Some(FIRST_NAME_REQUIRED);
    }
    if last_name.trim().is_empty() {
        return Some(LAST_NAME_REQUIRED);
    }
    None
}

pub fn profile_is_valid(first_name: &str, last_name: &str) -> bool {
    profile_error(first_name, last_name).is_none()
}

pub fn profile_variables(
    member_id: &str,
    first_name: &str,
    last_name: &str,
    job_title: &str,
) -> Value {
    json!({
        "input": {
            "workspaceMemberId": member_id,
            "update": {
                "name": { "firstName": first_name, "lastName": last_name },
                "jobTitle": job_title,
                "colorScheme": "System",
            },
        }
    })
}

pub fn is_email_like(value: &str) -> bool {
    let value = value.trim();
    match value.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !domain.contains('@')
        }
        None => false,
    }
}

pub fn valid_invite_emails(rows: &[String]) -> Vec<String> {
    rows.iter()
        .map(|row| row.trim().to_string())
        .filter(|row| !row.is_empty() && is_email_like(row))
        .collect()
}

pub fn invitations_sent(data: &Value) -> usize {
    data.get("sendInvitations")
        .and_then(|result| result.get("result"))
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or_default()
}

pub fn invitation_errors(data: &Value) -> Vec<String> {
    data.get("sendInvitations")
        .and_then(|result| result.get("errors"))
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .filter_map(|row| match row {
                    Value::String(message) => Some(message.clone()),
                    other => other.as_str().map(str::to_string).or_else(|| {
                        other
                            .get("message")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    }),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn plan_title(is_trial_available: bool) -> &'static str {
    if is_trial_available {
        PLAN_TITLE_TRIAL
    } else {
        PLAN_TITLE_SUBSCRIPTION
    }
}

pub fn plan_subtitle(is_trial_available: bool, trial_duration: Option<u32>) -> String {
    if !is_trial_available {
        return PLAN_SUBTITLE_SUBSCRIPTION.to_string();
    }
    match trial_duration {
        Some(duration) => format!(
            "Insert your billing details to get a {duration}-day free trial and more AI credits"
        ),
        None => PLAN_SUBTITLE_TRIAL.to_string(),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flow {
    pub status: Option<String>,
    pub previous_status: Option<String>,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub member_id: Option<String>,
    pub avatar_url: Option<String>,
}

fn text(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|entry| !entry.is_empty())
        .map(str::to_string)
}

fn string_of(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

pub fn flow_from(data: &Value) -> Flow {
    let user = data.get("currentUser").cloned().unwrap_or(Value::Null);
    let member = user.get("workspaceMember").cloned().unwrap_or(Value::Null);
    let member_name = member.get("name").cloned().unwrap_or(Value::Null);
    Flow {
        status: onboarding_status_of(data),
        previous_status: text(user.get("previousOnboardingStatus")),
        first_name: string_of(member_name.get("firstName")),
        last_name: string_of(member_name.get("lastName")),
        email: string_of(user.get("email")),
        member_id: text(member.get("id")),
        avatar_url: text(member.get("avatarUrl")),
    }
}

fn flow_payload(flow: &Flow) -> Value {
    json!({
        "currentUser": {
            "onboardingStatus": flow.status,
            "previousOnboardingStatus": flow.previous_status,
            "email": flow.email,
            "workspaceMember": {
                "id": flow.member_id,
                "name": { "firstName": flow.first_name, "lastName": flow.last_name },
                "avatarUrl": flow.avatar_url,
            },
        }
    })
}

struct StepFlow {
    flow: RwSignal<Flow>,
    settling: RwSignal<bool>,
}

fn use_step_flow(route: OnboardingRoute) -> StepFlow {
    let flow = RwSignal::new(Flow::default());
    let settling = RwSignal::new(true);
    let navigate = use_navigate();
    Effect::new(move |_| {
        let token = read_storage("nudge.token").unwrap_or_default();
        if token.is_empty() {
            navigate(SIGN_IN_TARGET, Default::default());
            return;
        }
        let flow_signal = flow;
        let settling_signal = settling;
        let navigate_for_result = navigate.clone();
        spawn_scoped(async move {
            let result = query_graph_data(
                FLOW_DOCUMENT,
                "CurrentUserOnboardingFlow",
                Endpoint::Metadata,
                json!({}),
                &token,
            )
            .await;
            match result {
                Ok(data) => {
                    let loaded = flow_from(&data);
                    if let Some(target) =
                        onboarding_route_target(true, loaded.status.as_deref(), route)
                    {
                        navigate_for_result(target, Default::default());
                        return;
                    }
                    flow_signal.set(loaded);
                }
                Err(_) => settling_signal.set(false),
            }
            settling_signal.set(false);
        });
    });
    StepFlow { flow, settling }
}

#[component]
fn StepItem(index: usize, children: Children) -> impl IntoView {
    let delay = animated_item_delay(index);
    view! {
        <div class="auth-step-item" style:animation-delay=format!("{delay:.2}s")>
            {children()}
        </div>
    }
}

#[component]
fn StepHeading(title: &'static str, subtitle: String) -> impl IntoView {
    view! {
        <div class="auth-step-heading">
            <StepItem index=0>
                <h1 class="auth-step-title">{title}</h1>
            </StepItem>
            <StepItem index=1>
                <p class="auth-step-subtitle">{subtitle}</p>
            </StepItem>
        </div>
    }
}

#[component]
fn StepShell(route: OnboardingRoute, children: Children) -> impl IntoView {
    let step = use_step_flow(route);
    let show_back = move || step.flow.get().previous_status.is_some();
    let back = {
        let navigate = use_navigate();
        move |_| navigate(HOME_TARGET, Default::default())
    };
    view! {
        <div class="auth-step-page" data-step-route=route.path()>
            <div class="auth-step-header">
                <div class="auth-step-header-left">
                    {move || {
                        show_back().then(|| {
                            view! {
                                <button
                                    type="button"
                                    class="auth-step-back"
                                    aria-label=GO_BACK_LABEL
                                    on:click=back.clone()
                                >
                                    <span class="auth-step-back-chevron"></span>
                                </button>
                            }
                        })
                    }}
                </div>
                <div class="auth-step-header-center">
                    <div class="auth-step-logo"></div>
                </div>
                <div class="auth-step-header-right"></div>
            </div>
            <div class="auth-step-body">
                <div class="auth-step-block">{children()}</div>
            </div>
        </div>
    }
}

#[component]
pub fn CreateProfilePage() -> impl IntoView {
    ensure_auth_pages_css();
    let first = RwSignal::new(String::new());
    let last = RwSignal::new(String::new());
    let job = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let submitting = RwSignal::new(false);
    let navigate = use_navigate();
    let StepFlow { flow, settling } = use_step_flow(OnboardingRoute::CreateProfile);

    Effect::new(move |_| {
        let current = flow.get();
        if current.member_id.is_none() {
            return;
        }
        if first.get_untracked().is_empty() {
            first.set(current.first_name);
        }
        if last.get_untracked().is_empty() {
            last.set(current.last_name);
        }
    });

    let on_submit = move |_| {
        if submitting.get_untracked() {
            return;
        }
        if let Some(message) = profile_error(&first.get_untracked(), &last.get_untracked()) {
            error.set(Some(message.to_string()));
            return;
        }
        let token = read_storage("nudge.token").unwrap_or_default();
        let member_id = flow.get_untracked().member_id.unwrap_or_default();
        let variables = profile_variables(
            &member_id,
            &first.get_untracked(),
            &last.get_untracked(),
            &job.get_untracked(),
        );
        submitting.set(true);
        let navigate_for_result = navigate.clone();
        let submitting_for_result = submitting;
        let flow_for_result = flow;
        spawn_scoped(async move {
            let result = query_graph_data(
                UPDATE_PROFILE_DOCUMENT,
                "UpdateWorkspaceMemberSettings",
                Endpoint::Metadata,
                variables,
                &token,
            )
            .await;
            submitting_for_result.set(false);
            match result {
                Ok(_) => {
                    let reloaded = query_graph_data(
                        FLOW_DOCUMENT,
                        "CurrentUserOnboardingFlow",
                        Endpoint::Metadata,
                        json!({}),
                        &token,
                    )
                    .await
                    .unwrap_or_else(|_| flow_payload(&flow_for_result.get_untracked()));
                    let status = flow_from(&reloaded).status;
                    let target = onboarding_route_target(
                        true,
                        status.as_deref(),
                        OnboardingRoute::CreateProfile,
                    )
                    .unwrap_or_else(|| next_status_path(status.as_deref()));
                    navigate_for_result(target, Default::default());
                }
                Err(message) => error.set(Some(message)),
            }
        });
    };

    view! {
        <StepShell route=OnboardingRoute::CreateProfile>
            <StepHeading
                title=CREATE_PROFILE_TITLE
                subtitle=CREATE_PROFILE_SUBTITLE.to_string()
            />
            <StepItem index=2>
                <div class="auth-step-form">
                    <div class="auth-step-name-row">
                        <button type="button" class="auth-step-avatar" aria-label=UPLOAD_PICTURE_LABEL>
                            {move || {
                                flow.get().avatar_url.map(|src| {
                                    view! { <img class="auth-step-avatar-image" src=src alt="" /> }
                                })
                            }}
                            <span class="auth-step-avatar-fallback"></span>
                        </button>
                        <div class="auth-step-name-fields">
                            <div class="auth-step-field">
                                <label class="auth-step-field-label">{FIRST_NAME_LABEL}</label>
                                <div class="auth-step-field-input-wrap">
                                    <input
                                        class="t-input auth-step-field-input"
                                        placeholder=FIRST_NAME_PLACEHOLDER
                                        autocomplete="off"
                                        autofocus=true
                                        bind:value=first
                                        on:input=move |_| error.set(None)
                                    />
                                </div>
                            </div>
                            <div class="auth-step-field">
                                <label class="auth-step-field-label">{LAST_NAME_LABEL}</label>
                                <div class="auth-step-field-input-wrap">
                                    <input
                                        class="t-input auth-step-field-input"
                                        placeholder=LAST_NAME_PLACEHOLDER
                                        autocomplete="off"
                                        bind:value=last
                                        on:input=move |_| error.set(None)
                                    />
                                </div>
                            </div>
                        </div>
                    </div>
                    <div class="auth-step-field">
                        <label class="auth-step-field-label">{JOB_TITLE_LABEL}</label>
                        <div class="auth-step-field-input-wrap">
                            <input
                                class="t-input auth-step-field-input"
                                placeholder=JOB_TITLE_PLACEHOLDER
                                autocomplete="off"
                                bind:value=job
                            />
                        </div>
                    </div>
                    {move || {
                        error.get().map(|message| {
                            view! { <p class="onboarding-field-error" aria-live="polite">{message}</p> }
                        })
                    }}
                </div>
            </StepItem>
            <StepItem index=3>
                <div class="auth-step-actions">
                    <button
                        type="button"
                        class="onboarding-button auth-step-button"
                        data-variant="solid"
                        disabled=move || {
                            submitting.get()
                                || settling.get()
                                || !profile_is_valid(&first.get(), &last.get())
                        }
                        on:click=on_submit
                    >
                        <span class="onboarding-button-content">
                            <span class="onboarding-button-label">{CONTINUE_LABEL}</span>
                        </span>
                    </button>
                </div>
            </StepItem>
        </StepShell>
    }
}

fn next_status_path(status: Option<&str>) -> &'static str {
    next_status(status)
        .and_then(step_status_target)
        .unwrap_or(HOME_TARGET)
}

pub fn connect_target(provider: &str) -> String {
    format!("/onboarding/credentials?provider={provider}&callbackPath=/goto/sync-emails")
}

#[component]
pub fn SyncEmailsPage() -> impl IntoView {
    ensure_auth_pages_css();
    let navigate = use_navigate();
    let skipping = RwSignal::new(false);
    let _step = use_step_flow(OnboardingRoute::SyncEmails);

    let navigate_for_skip = navigate.clone();
    let on_skip = move |_| {
        if skipping.get_untracked() {
            return;
        }
        let token = read_storage("nudge.token").unwrap_or_default();
        skipping.set(true);
        let navigate_for_result = navigate_for_skip.clone();
        spawn_scoped(async move {
            let result = query_graph_data(
                SKIP_SYNC_EMAIL_DOCUMENT,
                "SkipSyncEmailOnboardingStep",
                Endpoint::Metadata,
                json!({ "isAutoSkipped": false }),
                &token,
            )
            .await;
            skipping.set(false);
            if result.is_ok() {
                if let Some(target) = step_status_target("PROFILE_CREATION") {
                    navigate_for_result(target, Default::default());
                }
            }
        });
    };

    let microsoft = {
        let navigate = navigate.clone();
        move |_| navigate(&connect_target("MICROSOFT"), Default::default())
    };
    let google = move |_| navigate(&connect_target("GOOGLE"), Default::default());

    view! {
        <StepShell route=OnboardingRoute::SyncEmails>
            <StepHeading
                title=SYNC_EMAILS_TITLE
                subtitle=SYNC_EMAILS_SUBTITLE.to_string()
            />
            <StepItem index=2>
                <div class="auth-import-middle">
                    <div class="auth-trust-row">
                        <div class="auth-trust-badge">
                            <span class="auth-trust-seal" data-badge="soc2"></span>
                            <span class="auth-trust-label">{TRUST_BADGE_SOC2}</span>
                        </div>
                        <div class="auth-trust-badge">
                            <span class="auth-trust-seal" data-badge="gdpr"></span>
                            <span class="auth-trust-label">{TRUST_BADGE_GDPR}</span>
                        </div>
                    </div>
                    <div class="auth-import-card">
                        <div class="auth-import-columns">
                            <div class="auth-import-column">
                                <div class="auth-import-email-row" data-selected="true">
                                    <span class="auth-import-checkbox" data-selected="true"></span>
                                    <span class="auth-import-star" data-selected="true"></span>
                                    <span class="auth-import-sender" data-emphasis="medium">
                                        "Tim Cook"
                                    </span>
                                    <span class="auth-import-subject">"Q4 roadmap"</span>
                                </div>
                                <div class="auth-import-email-row">
                                    <span class="auth-import-checkbox"></span>
                                    <span class="auth-import-star"></span>
                                    <span class="auth-import-sender">"Phil Schiller"</span>
                                    <span class="auth-import-subject">"Design review"</span>
                                </div>
                                <div class="auth-import-email-row">
                                    <span class="auth-import-checkbox"></span>
                                    <span class="auth-import-star"></span>
                                    <span class="auth-import-sender">"Craig Federighi"</span>
                                    <span class="auth-import-subject">"Platform notes"</span>
                                </div>
                                <div class="auth-import-event-card" data-color="sky">
                                    <span class="auth-import-event-title">"Weekly sync"</span>
                                    <span class="auth-import-event-time">"10:00"</span>
                                </div>
                                <div class="auth-import-event-card" data-color="orange">
                                    <span class="auth-import-event-title">"Design review"</span>
                                    <span class="auth-import-event-time">"14:30"</span>
                                </div>
                            </div>
                            <div class="auth-import-column">
                                <div class="auth-import-company-row">
                                    <span class="auth-import-checkbox"></span>
                                    <div class="auth-import-header-title">
                                        <span class="auth-import-building-icon"></span>
                                        {PREVIEW_COMPANIES}
                                    </div>
                                    <div class="auth-import-header-action">
                                        <span class="auth-import-plus-icon"></span>
                                    </div>
                                </div>
                                <div class="auth-import-company-row">
                                    <div class="auth-import-company-cell">"Apple"</div>
                                </div>
                                <div class="auth-import-company-row">
                                    <div class="auth-import-company-cell">"Stripe"</div>
                                </div>
                            </div>
                            <div class="auth-import-sync-badge">
                                <span class="auth-import-provider" data-provider="google"></span>
                                <span class="auth-import-provider" data-provider="microsoft"></span>
                                <span class="auth-import-divider"></span>
                                <span class="auth-import-arrow"></span>
                                <span class="auth-import-logo"></span>
                            </div>
                        </div>
                        <div class="auth-import-note">
                            <span class="auth-import-lock-icon"></span>
                            <span class="auth-import-note-text">{SYNC_EMAILS_PRIVACY_NOTE}</span>
                        </div>
                    </div>
                </div>
            </StepItem>
            <StepItem index=3>
                <div class="auth-import-footer">
                    <div class="auth-import-buttons">
                        <button
                            type="button"
                            class="onboarding-button auth-step-button"
                            data-variant="outline"
                            on:click=microsoft
                        >
                            <span class="onboarding-button-content">
                                <span class="onboarding-button-label">{CONTINUE_WITH_MICROSOFT}</span>
                            </span>
                        </button>
                        <button
                            type="button"
                            class="onboarding-button auth-step-button"
                            data-variant="outline"
                            on:click=google
                        >
                            <span class="onboarding-button-content">
                                <span class="onboarding-button-label">{CONTINUE_WITH_GOOGLE}</span>
                            </span>
                        </button>
                    </div>
                    <button
                        type="button"
                        class="auth-step-skip"
                        disabled=move || skipping.get()
                        on:click=on_skip
                    >
                        {SKIP_LABEL}
                    </button>
                </div>
            </StepItem>
        </StepShell>
    }
}

#[component]
pub fn InviteTeamPage() -> impl IntoView {
    ensure_auth_pages_css();
    let navigate = use_navigate();
    let submitting = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let step = use_step_flow(OnboardingRoute::InviteTeam);
    let flow_for_invite = step.flow;
    let rows: Vec<RwSignal<String>> = (0..INVITE_TEAM_ROW_COUNT)
        .map(|_| RwSignal::new(String::new()))
        .collect();

    let rows_for_emails = rows.clone();
    let emails = move || {
        rows_for_emails
            .iter()
            .map(|row| row.get_untracked())
            .collect::<Vec<String>>()
    };

    let navigate_for_invite = navigate.clone();
    let on_invite = move |_| {
        if submitting.get_untracked() {
            return;
        }
        let valid = valid_invite_emails(&emails());
        if valid.is_empty() {
            error.set(None);
            return;
        }
        let token = read_storage("nudge.token").unwrap_or_default();
        submitting.set(true);
        let status = flow_for_invite.get_untracked().status.clone();
        let navigate_for_result = navigate_for_invite.clone();
        spawn_scoped(async move {
            let result = query_graph_data(
                SEND_INVITATIONS_DOCUMENT,
                "SendInvitations",
                Endpoint::Metadata,
                json!({ "emails": valid }),
                &token,
            )
            .await;
            submitting.set(false);
            match result {
                Ok(data) => {
                    let sent = invitations_sent(&data);
                    let errors = invitation_errors(&data);
                    if sent == 0 && !errors.is_empty() {
                        error.set(Some(errors.join(", ")));
                        return;
                    }
                    navigate_for_result(next_status_path(status.as_deref()), Default::default());
                }
                Err(message) => error.set(Some(message)),
            }
        });
    };

    let on_skip = move |_| {
        if submitting.get_untracked() {
            return;
        }
        submitting.set(true);
        let status = flow_for_invite.get_untracked().status.clone();
        let navigate_for_result = navigate.clone();
        spawn_scoped(async move {
            submitting.set(false);
            navigate_for_result(next_status_path(status.as_deref()), Default::default());
        });
    };

    view! {
        <StepShell route=OnboardingRoute::InviteTeam>
            <StepHeading
                title=INVITE_TEAM_TITLE
                subtitle=INVITE_TEAM_SUBTITLE.to_string()
            />
            <StepItem index=2>
                <div class="auth-invite-form">
                    {rows
                        .iter()
                        .enumerate()
                        .map(|(index, row)| {
                            let row_signal = *row;
                            view! {
                                <div class="auth-step-field">
                                    <div class="auth-step-field-input-wrap">
                                        <input
                                            class="t-input auth-step-field-input"
                                            type="email"
                                            placeholder=invite_row_placeholder(index)
                                            aria-label=invite_row_aria_label(index)
                                            autocomplete="off"
                                            autofocus=index == 0
                                            bind:value=row_signal
                                            on:input=move |_| error.set(None)
                                        />
                                    </div>
                                </div>
                            }
                        })
                        .collect_view()}
                </div>
            </StepItem>
            <StepItem index=3>
                <div class="auth-invite-footer">
                    <button
                        type="button"
                        class="onboarding-button auth-step-button"
                        data-variant="solid"
                        disabled=move || submitting.get()
                        on:click=on_invite
                    >
                        <span class="onboarding-button-content">
                            <span class="onboarding-button-label">{INVITE_LABEL}</span>
                        </span>
                    </button>
                    <button
                        type="button"
                        class="auth-step-skip"
                        disabled=move || submitting.get()
                        on:click=on_skip
                    >
                        {SKIP_LABEL}
                    </button>
                </div>
            </StepItem>
            {move || {
                error.get().map(|message| {
                    view! { <p class="onboarding-field-error" aria-live="polite">{message}</p> }
                })
            }}
        </StepShell>
    }
}

#[component]
pub fn BookCallPage() -> impl IntoView {
    ensure_auth_pages_css();
    let navigate = use_navigate();
    let completing = RwSignal::new(false);
    let _step = use_step_flow(OnboardingRoute::BookCall);

    let complete = move |has_booked_call: bool| {
        if completing.get_untracked() {
            return;
        }
        let token = read_storage("nudge.token").unwrap_or_default();
        completing.set(true);
        let navigate_for_result = navigate.clone();
        spawn_scoped(async move {
            let result = query_graph_data(
                COMPLETE_BOOK_CALL_DOCUMENT,
                "CompleteBookCallOnboardingStep",
                Endpoint::Metadata,
                json!({ "hasBookedCall": has_booked_call, "isAutoSkipped": false }),
                &token,
            )
            .await;
            completing.set(false);
            if result.is_ok() {
                if let Some(target) = step_status_target("PLAN_REQUIRED") {
                    navigate_for_result(target, Default::default());
                }
            }
        });
    };

    let on_skip = move |_| complete(false);

    view! {
        <StepShell route=OnboardingRoute::BookCall>
            <StepHeading
                title=BOOK_CALL_TITLE
                subtitle=BOOK_CALL_SUBTITLE.to_string()
            />
            <StepItem index=2>
                <iframe
                    class="auth-book-call-frame"
                    title=BOOK_CALL_TITLE
                    src="https://call.twenty.com/axel-maillard-18415"
                />
            </StepItem>
            <StepItem index=3>
                <div class="auth-book-call-footer">
                    <button
                        type="button"
                        class="auth-step-skip"
                        disabled=move || completing.get()
                        on:click=on_skip
                    >
                        {SKIP_LABEL}
                    </button>
                </div>
            </StepItem>
        </StepShell>
    }
}

#[component]
pub fn PlanRequiredPage() -> impl IntoView {
    ensure_auth_pages_css();
    let plans_failed = RwSignal::new(false);
    let submitting = RwSignal::new(false);
    let flow = use_step_flow(OnboardingRoute::PlanRequired).flow;

    let load = Callback::new(move |_| {
        let token = read_storage("nudge.token").unwrap_or_default();
        if token.is_empty() {
            return;
        }
        let failed_signal = plans_failed;
        spawn_scoped(async move {
            let result = query_graph_data(
                LIST_PLANS_DOCUMENT,
                "listPlans",
                Endpoint::Metadata,
                json!({}),
                &token,
            )
            .await;
            if result.is_err() {
                failed_signal.set(true);
            }
        });
    });
    Effect::new(move |_| load.run(()));

    view! {
        <StepShell route=OnboardingRoute::PlanRequired>
            {move || {
                if plans_failed.get() {
                    view! { <PlanErrorCard load=load failed=plans_failed /> }.into_any()
                } else {
                    view! { <PlanCards submitting=submitting flow=flow /> }.into_any()
                }
            }}
        </StepShell>
    }
}

#[component]
fn PlanErrorCard(load: Callback<()>, failed: RwSignal<bool>) -> impl IntoView {
    let navigate = use_navigate();
    let retry = move |_| {
        failed.set(false);
        load.run(());
    };
    let log_out = move |_| navigate(SIGN_IN_TARGET, Default::default());
    view! {
        <StepHeading title=PLAN_ERROR_TITLE subtitle=PLAN_ERROR_SUBTITLE.to_string() />
        <StepItem index=2>
            <div class="auth-step-actions">
                <button
                    type="button"
                    class="onboarding-button auth-step-button"
                    data-variant="solid"
                    on:click=retry
                >
                    <span class="onboarding-button-content">
                        <span class="onboarding-button-label">{PLAN_ERROR_RETRY}</span>
                    </span>
                </button>
                <button type="button" class="auth-step-skip" on:click=log_out>
                    {LOG_OUT_LABEL}
                </button>
            </div>
        </StepItem>
    }
}

#[component]
fn PlanCards(submitting: RwSignal<bool>, flow: RwSignal<Flow>) -> impl IntoView {
    let navigate = use_navigate();
    let navigate_for_continue = navigate.clone();
    let on_continue = move |_| {
        if submitting.get_untracked() {
            return;
        }
        let status = flow.get_untracked().status.clone();
        let target = next_status_path(status.as_deref());
        navigate_for_continue(target, Default::default());
    };
    let log_out = {
        let navigate = navigate.clone();
        move |_| navigate(SIGN_IN_TARGET, Default::default())
    };
    let book_call = move |_| navigate("/book-call", Default::default());
    view! {
        <StepHeading title=plan_title(true) subtitle=plan_subtitle(true, None).to_string() />
        <StepItem index=2>
            <div class="auth-plan-cards" role="radiogroup" aria-label=PLAN_ARIA>
                <div class="auth-plan-card">
                    <div class="auth-plan-card-header">
                        <div class="auth-plan-title-row">
                            <div class="auth-plan-title-text">
                                <span class="auth-plan-title">{PLAN_CARD_UPGRADED}</span>
                                <span class="auth-plan-title-suffix">{PLAN_CARD_FREE_SUFFIX}</span>
                            </div>
                            <div class="auth-plan-radio-container">
                                <span class="auth-plan-radio" data-checked="true"></span>
                            </div>
                        </div>
                    </div>
                    <span class="auth-plan-note">{PLAN_NOTE_TRIAL}</span>
                </div>
            </div>
        </StepItem>
        <StepItem index=3>
            <div class="auth-plan-footer">
                <button
                    type="button"
                    class="onboarding-button auth-step-button"
                    data-variant="solid"
                    disabled=move || submitting.get()
                    on:click=on_continue
                >
                    <span class="onboarding-button-content">
                        <span class="onboarding-button-label">{CONTINUE_LABEL}</span>
                    </span>
                </button>
                <div class="auth-plan-links">
                    <button type="button" class="auth-plan-link" on:click=log_out>
                        {LOG_OUT_LABEL}
                    </button>
                    <span class="auth-plan-link-dot"></span>
                    <button type="button" class="auth-plan-link" on:click=book_call>
                        {BOOK_A_CALL_LABEL}
                    </button>
                </div>
            </div>
        </StepItem>
    }
}

#[component]
pub fn WorkspaceActivationPage() -> impl IntoView {
    ensure_auth_pages_css();
    let step = use_step_flow(OnboardingRoute::WorkspaceActivation);
    let StepFlow { flow, settling } = step;
    let failed = RwSignal::new(false);
    let activating = RwSignal::new(false);

    let activate = Callback::new(move |_| {
        let token = read_storage("nudge.token").unwrap_or_default();
        if token.is_empty() {
            return;
        }
        activating.set(true);
        let flow_signal = flow;
        let failed_signal = failed;
        let activating_signal = activating;
        spawn_scoped(async move {
            let result = query_graph_data(
                ACTIVATE_WORKSPACE_DOCUMENT,
                "ActivateWorkspace",
                Endpoint::Metadata,
                json!({ "input": {} }),
                &token,
            )
            .await;
            match result {
                Ok(_) => {
                    let reloaded = query_graph_data(
                        FLOW_DOCUMENT,
                        "CurrentUserOnboardingFlow",
                        Endpoint::Metadata,
                        json!({}),
                        &token,
                    )
                    .await;
                    if let Ok(data) = reloaded {
                        flow_signal.set(flow_from(&data));
                    }
                    activating_signal.set(false);
                }
                Err(_) => {
                    failed_signal.set(true);
                    activating_signal.set(false);
                }
            }
        });
    });

    Effect::new(move |_| {
        if settling.get() {
            activate.run(());
        }
    });

    view! {
        <div class="auth-step-page" data-step-route=OnboardingRoute::WorkspaceActivation.path()>
            {move || {
                if failed.get() {
                    view! {
                        <div class="auth-step-body">
                            <div class="auth-step-block">
                                <StepHeading
                                    title=ACTIVATION_FAILED_TITLE
                                    subtitle=ACTIVATION_FAILED_SUBTITLE.to_string()
                                />
                                <StepItem index=2>
                                    <div class="auth-activation-retry">
                                        <button
                                            type="button"
                                            class="onboarding-button auth-step-button"
                                            data-variant="solid"
                                            disabled=move || activating.get()
                                            on:click=move |_| activate.run(())
                                        >
                                            <span class="onboarding-button-content">
                                                <span class="onboarding-button-label">{ACTIVATION_RETRY}</span>
                                            </span>
                                        </button>
                                    </div>
                                </StepItem>
                            </div>
                        </div>
                    }
                        .into_any()
                } else {
                    let _ = flow.get();
                    view! {
                        <div class="auth-activation-pending">
                            <div class="auth-step-logo-mark"></div>
                            <div class="auth-activation-steps">
                                {move || {
                                    let count = activation_message_count(true);
                                    (0..count)
                                        .map(|index| {
                                            view! {
                                                <p class="auth-activation-step">
                                                    {ACTIVATION_LEADS[index]}
                                                    <span class="auth-activation-emphasis">
                                                        {ACTIVATION_TAILS[index]}
                                                    </span>
                                                </p>
                                            }
                                        })
                                        .collect_view()
                                }}
                            </div>
                        </div>
                    }
                        .into_any()
                }
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guest_on_any_step_route_goes_to_sign_in() {
        for route in [
            OnboardingRoute::WorkspaceActivation,
            OnboardingRoute::CreateProfile,
            OnboardingRoute::SyncEmails,
            OnboardingRoute::InviteTeam,
            OnboardingRoute::BookCall,
            OnboardingRoute::PlanRequired,
        ] {
            assert_eq!(
                onboarding_route_target(false, Some(route.status_token()), route),
                Some(SIGN_IN_TARGET),
                "guest on {}",
                route.path()
            );
        }
    }

    #[test]
    fn completed_user_is_bounced_to_landing() {
        for route in [
            OnboardingRoute::SyncEmails,
            OnboardingRoute::CreateProfile,
            OnboardingRoute::PlanRequired,
        ] {
            assert_eq!(
                onboarding_route_target(true, Some("COMPLETED"), route),
                Some(HOME_TARGET)
            );
        }
    }

    #[test]
    fn mismatched_step_route_redirects_to_the_step_the_user_is_on() {
        assert_eq!(
            onboarding_route_target(true, Some("BOOK_CALL"), OnboardingRoute::SyncEmails),
            Some("/book-call")
        );
        assert_eq!(
            onboarding_route_target(
                true,
                Some("PROFILE_CREATION"),
                OnboardingRoute::PlanRequired
            ),
            Some("/create/profile")
        );
    }

    #[test]
    fn matching_step_route_renders_and_unknown_status_stays() {
        assert_eq!(
            onboarding_route_target(true, Some("SYNC_EMAIL"), OnboardingRoute::SyncEmails),
            None
        );
        assert_eq!(
            onboarding_route_target(true, None, OnboardingRoute::BookCall),
            None
        );
    }

    #[test]
    fn status_tokens_agree_with_the_gated_step_table() {
        assert_eq!(
            OnboardingRoute::SyncEmails.status_token(),
            GatedStep::SyncEmails.status_token()
        );
        assert_eq!(
            OnboardingRoute::InviteTeam.status_token(),
            GatedStep::InviteTeam.status_token()
        );
        assert_eq!(
            OnboardingRoute::BookCall.status_token(),
            GatedStep::BookCall.status_token()
        );
        assert_eq!(
            OnboardingRoute::PlanRequired.status_token(),
            GatedStep::PlanRequired.status_token()
        );
    }

    #[test]
    fn next_status_follows_the_upstream_order() {
        assert_eq!(next_status(None), None);
        assert_eq!(
            next_status(Some("WORKSPACE_ACTIVATION")),
            Some("SYNC_EMAIL")
        );
        assert_eq!(next_status(Some("SYNC_EMAIL")), Some("PROFILE_CREATION"));
        assert_eq!(next_status(Some("PROFILE_CREATION")), Some("INVITE_TEAM"));
        assert_eq!(next_status(Some("INVITE_TEAM")), Some("COMPLETED"));
        assert_eq!(next_status(Some("PLAN_REQUIRED")), Some("COMPLETED"));
        assert_eq!(next_status(Some("COMPLETED")), Some("COMPLETED"));
    }

    #[test]
    fn next_status_target_resolves_to_a_step_path() {
        assert_eq!(next_status_path(Some("SYNC_EMAIL")), "/create/profile");
        assert_eq!(next_status_path(Some("INVITE_TEAM")), HOME_TARGET);
        assert_eq!(next_status_path(None), HOME_TARGET);
    }

    #[test]
    fn activation_message_list_is_whole_while_activating_and_single_after() {
        assert_eq!(activation_message_count(true), 5);
        assert_eq!(activation_message_count(false), 1);
    }

    #[test]
    fn animated_items_stagger_and_cap() {
        assert_eq!(animated_item_delay(0), 0.0);
        assert_eq!(animated_item_delay(2), 0.14);
        assert_eq!(animated_item_delay(5), 0.35);
        assert_eq!(animated_item_delay(9), animated_item_delay(5));
    }

    #[test]
    fn invite_rows_use_the_reference_placeholders_and_labels() {
        assert_eq!(invite_row_placeholder(0), "tim@apple.com");
        assert_eq!(invite_row_placeholder(4), "craig@apple.com");
        assert_eq!(invite_row_aria_label(0), "Teammate's email 1".to_string());
    }

    #[test]
    fn profile_requires_both_names_and_sends_the_reference_dto() {
        assert_eq!(profile_error("", "Cook"), Some(FIRST_NAME_REQUIRED));
        assert_eq!(profile_error("Tim ", ""), Some(LAST_NAME_REQUIRED));
        assert!(profile_error("Tim", "Cook").is_none());
        assert!(!profile_is_valid("Tim", " "));
        let variables = profile_variables("member-1", "Tim", "Cook", "CEO");
        assert_eq!(variables["input"]["workspaceMemberId"], json!("member-1"));
        assert_eq!(
            variables["input"]["update"]["name"]["firstName"],
            json!("Tim")
        );
        assert_eq!(variables["input"]["update"]["jobTitle"], json!("CEO"));
        assert_eq!(variables["input"]["update"]["colorScheme"], json!("System"));
    }

    #[test]
    fn invite_emails_are_trimmed_and_filtered() {
        let rows = vec![
            " tim@apple.com ".to_string(),
            String::new(),
            "no-at-sign".to_string(),
            "phil@apple".to_string(),
            "a@b.co".to_string(),
        ];
        assert_eq!(
            valid_invite_emails(&rows),
            vec!["tim@apple.com".to_string(), "a@b.co".to_string()]
        );
        assert!(!is_email_like("tim@"));
        assert!(!is_email_like("@apple.com"));
    }

    #[test]
    fn plan_copy_switches_on_trial_availability() {
        assert_eq!(plan_title(true), PLAN_TITLE_TRIAL);
        assert_eq!(plan_title(false), PLAN_TITLE_SUBSCRIPTION);
        assert_eq!(
            plan_subtitle(false, Some(90)),
            PLAN_SUBTITLE_SUBSCRIPTION.to_string()
        );
        assert_eq!(
            plan_subtitle(true, Some(90)),
            "Insert your billing details to get a 90-day free trial and more AI credits"
        );
        assert_eq!(plan_subtitle(true, None), PLAN_SUBTITLE_TRIAL.to_string());
    }

    #[test]
    fn flow_reads_the_wire_shape_and_round_trips() {
        let wire = json!({
            "currentUser": {
                "onboardingStatus": "INVITE_TEAM",
                "previousOnboardingStatus": "PROFILE_CREATION",
                "email": "tim@apple.com",
                "workspaceMember": {
                    "id": "member-1",
                    "name": { "firstName": "Tim", "lastName": "Cook" },
                    "avatarUrl": "",
                },
            }
        });
        let flow = flow_from(&wire);
        assert_eq!(flow.status.as_deref(), Some("INVITE_TEAM"));
        assert_eq!(flow.previous_status.as_deref(), Some("PROFILE_CREATION"));
        assert_eq!(flow.first_name, "Tim");
        assert_eq!(flow.last_name, "Cook");
        assert_eq!(flow.member_id.as_deref(), Some("member-1"));
        assert_eq!(flow.avatar_url, None);
        assert_eq!(flow_from(&flow_payload(&flow)), flow);
    }

    #[test]
    fn flow_of_a_missing_user_reads_as_unknown() {
        let flow = flow_from(&json!({ "currentUser": null }));
        assert_eq!(flow.status, None);
        assert_eq!(flow.member_id, None);
        assert!(flow.first_name.is_empty());
    }

    #[test]
    fn connect_buttons_point_at_the_credentials_route_with_a_return_path() {
        assert_eq!(
            connect_target("GOOGLE"),
            "/onboarding/credentials?provider=GOOGLE&callbackPath=/goto/sync-emails"
        );
        assert!(connect_target("MICROSOFT").contains("provider=MICROSOFT"));
    }

    #[test]
    fn invitation_counts_and_errors_come_from_the_mutation_payload() {
        let sent = json!({
            "sendInvitations": {
                "success": true,
                "errors": [],
                "result": [{ "id": "i1", "email": "a@b.co" }, { "id": "i2", "email": "c@d.co" }]
            }
        });
        assert_eq!(invitations_sent(&sent), 2);
        assert!(invitation_errors(&sent).is_empty());

        let failed = json!({
            "sendInvitations": { "success": false, "errors": ["already invited"], "result": [] }
        });
        assert_eq!(invitations_sent(&failed), 0);
        assert_eq!(
            invitation_errors(&failed),
            vec!["already invited".to_string()]
        );

        let empty = json!({ "sendInvitations": null });
        assert_eq!(invitations_sent(&empty), 0);
        assert!(invitation_errors(&empty).is_empty());
    }

    #[test]
    fn skipping_a_step_targets_the_status_that_follows_it() {
        assert_eq!(next_status_path(Some("INVITE_TEAM")), "/");
        assert_eq!(next_status_path(Some("PROFILE_CREATION")), "/invite-team");
        assert_eq!(next_status_path(Some("SYNC_EMAIL")), "/create/profile");
        assert_eq!(next_status_path(Some("BOOK_CALL")), "/");
        assert_eq!(next_status_path(None), "/");
    }
}
