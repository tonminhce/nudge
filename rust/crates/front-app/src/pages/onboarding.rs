use front_core::client::BrowserGraphQLClient;
use front_core::client::ClientError;
use front_core::client::Endpoint;
use front_core::client::GraphQLClient;
use front_core::client::GraphQlResponse;
use front_core::client::RequestOptions;
use front_ui::components::Skeleton;
use front_ui::components::Toast;
use front_ui::components::ToastTone;
use front_ui::components::ToastViewport;
use front_ui::icons::Icon;
use front_ui::icons::IconStroke;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use leptos_router::hooks::use_params_map;
use leptos_router::hooks::use_query_map;
use serde_json::json;
use serde_json::Value;

use crate::app::current_origin;
use crate::app::read_storage;
use crate::app::server_url;
use crate::app::spawn_scoped;
use crate::app::write_storage;
use crate::app::AuthState;
use crate::auth::fetch_current_user;
use crate::auth::AuthPage;

pub const INVALID_LINK_TOAST: &str = "Invalid email verification link.";
pub const VERIFIED_TOAST: &str = "Email verified.";
pub const FAILED_HEADLINE: &str = "Email Verification Failed";
pub const FAILED_SUBTITLE: &str = "We encountered an issue verifying";
pub const TRY_OTHER_EMAIL: &str = "Try with another email";
pub const RESEND_EMAIL: &str = "Resend email";
pub const RESEND_PENDING: &str = "Sending...";
pub const RESENT_TOAST: &str = "Email verification link resent!";
pub const RESEND_FAILED_TOAST: &str = "An error occurred.";
pub const VERIFYING: &str = "Verifying your email";
pub const CHANGE_PASSWORD: &str = "Change Password";
pub const SET_PASSWORD: &str = "Set Password";
pub const EMAIL_PLACEHOLDER: &str = "Email";
pub const NEW_PASSWORD_PLACEHOLDER: &str = "New Password";
pub const PASSWORD_RULE: &str = "Password must be between 8 and 50 characters";
pub const PASSWORD_SET_TOAST: &str = "Password has been set";
pub const PASSWORD_UPDATED_TOAST: &str = "Password has been updated";
pub const PASSWORD_UPDATE_FAILED_TOAST: &str = "There was an error while updating password.";
pub const PULSE_LOGO_CLASS: &str = "auth-logo-mark onboarding-pulse";
pub const FADE_IN_CLASS: &str = "onboarding-fade-in";
pub const INVALID_LINK_TARGET: &str = "/welcome";
pub const REJECT_TARGET: &str = "/";
pub const MISSING_WORKSPACE_TOAST: &str = "Workspace does not exist.";
pub const PASSWORD_MIN_LENGTH: usize = 8;
pub const PASSWORD_MAX_LENGTH: usize = 50;

pub const SIGN_IN_MUTATION: &str = r#"mutation SignIn($email: String!, $password: String!) {
  signIn(email: $email, password: $password) {
    availableWorkspaces {
      availableWorkspacesForSignIn {
        id
        loginToken
      }
    }
  }
}"#;

pub const LOGIN_TOKEN_EXCHANGE_MUTATION: &str = r#"mutation GetAuthTokensFromLoginToken($loginToken: String!, $origin: String!) {
  getAuthTokensFromLoginToken(loginToken: $loginToken, origin: $origin) {
    tokens {
      accessOrWorkspaceAgnosticToken {
        token
      }
    }
  }
}"#;

pub const VERIFY_EMAIL_OPERATION: &str = "VerifyEmailAndGetLoginToken";
pub const VERIFY_EMAIL_MUTATION: &str = r#"
mutation VerifyEmailAndGetLoginToken($email: String!, $emailVerificationToken: String!, $origin: String!) {
  verifyEmailAndGetLoginToken(email: $email, emailVerificationToken: $emailVerificationToken, origin: $origin) {
    loginToken {
      token
    }
    workspaceUrls {
      subdomainUrl
      customUrl
    }
  }
}"#;
pub const PUBLIC_WORKSPACE_OPERATION: &str = "GetPublicWorkspaceDataByDomain";
pub const PUBLIC_WORKSPACE_QUERY: &str = r#"
query GetPublicWorkspaceDataByDomain($origin: String!) {
  getPublicWorkspaceDataByDomain(origin: $origin) {
    id
  }
}"#;
pub const RESEND_VERIFICATION_OPERATION: &str = "ResendEmailVerificationToken";
pub const RESEND_VERIFICATION_QUERY: &str = r#"
mutation ResendEmailVerificationToken($email: String!, $origin: String!) {
  resendEmailVerificationToken(email: $email, origin: $origin) {
    success
  }
}"#;
pub const VALIDATE_RESET_OPERATION: &str = "ValidatePasswordResetToken";
pub const VALIDATE_RESET_QUERY: &str = r#"
query ValidatePasswordResetToken($passwordResetToken: String!) {
  validatePasswordResetToken(passwordResetToken: $passwordResetToken) {
    id
    email
    hasPassword
  }
}"#;
pub const UPDATE_PASSWORD_OPERATION: &str = "UpdatePasswordViaResetToken";
pub const UPDATE_PASSWORD_QUERY: &str = r#"
mutation UpdatePasswordViaResetToken($passwordResetToken: String!, $newPassword: String!) {
  updatePasswordViaResetToken(passwordResetToken: $passwordResetToken, newPassword: $newPassword) {
    success
  }
}"#;
pub const WORKSPACE_FROM_INVITE_OPERATION: &str = "GetWorkspaceFromInviteHash";
pub const WORKSPACE_FROM_INVITE_QUERY: &str = r#"
query GetWorkspaceFromInviteHash($inviteHash: String!) {
  findWorkspaceFromInviteHash(inviteHash: $inviteHash) {
    id
    displayName
  }
}"#;

#[cfg(target_arch = "wasm32")]
const STYLE_HOST_ATTRIBUTE: &str = "data-onboarding-styles";

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub const ONBOARDING_CSS: &str = r#"
.onboarding-layout {
  background: var(--t-background-secondary);
  display: flex;
  flex: 1 1 auto;
  flex-direction: column;
  min-height: 100vh;
  width: 100%;
}
.onboarding-content {
  align-items: center;
  display: flex;
  flex: 1 1 0%;
  flex-direction: column;
  justify-content: center;
  padding: var(--t-spacing-10);
}
.onboarding-verify-layout {
  align-items: center;
  background: var(--t-background-secondary);
  display: flex;
  flex-direction: column;
  height: 100%;
  justify-content: center;
  width: 100%;
}
.onboarding-verify-card {
  align-items: center;
  display: flex;
  flex-direction: column;
  gap: var(--t-spacing-8);
  width: 100%;
}
.onboarding-fade-in {
  --animated-ease-in-duration: calc(var(--t-animation-duration-normal) * 1s);
  animation: animated-ease-in-animatedEaseInFadeIn-f5jqen4 var(--animated-ease-in-duration) linear;
}
.onboarding-pulse {
  animation: onboardingPulsingLogo-s1dgxfx1 .8s ease-in-out infinite alternate;
  height: var(--t-spacing-12);
  margin-bottom: var(--t-spacing-8);
  width: var(--t-spacing-12);
}
@media (prefers-reduced-motion: reduce) {
  .onboarding-pulse {
    animation: none;
    opacity: 1;
  }
}
.onboarding-circular-icon {
  align-items: center;
  border: 2px solid var(--t-background-inverted-primary);
  border-radius: 100%;
  box-shadow: -4px 4px 0 -2px var(--t-background-inverted-primary);
  box-sizing: content-box;
  color: var(--t-background-inverted-primary);
  corner-shape: round;
  display: flex;
  height: 36px;
  justify-content: center;
  width: 36px;
}
.onboarding-text-card {
  align-items: center;
  display: flex;
  flex-direction: column;
  text-align: center;
}
.onboarding-title {
  color: var(--t-font-color-primary);
  font-size: var(--t-font-size-xl);
  font-weight: var(--t-font-weight-semi-bold);
  margin-bottom: var(--t-spacing-4);
  margin-top: var(--t-spacing-4);
  text-align: center;
}
.onboarding-verify-card .onboarding-title {
  margin-top: 0;
}
.onboarding-subtitle {
  color: var(--t-font-color-secondary);
  text-align: center;
}
.onboarding-email {
  font-weight: var(--t-font-weight-medium);
}
.onboarding-buttons {
  align-items: center;
  display: flex;
  flex-direction: column;
  gap: var(--t-spacing-3);
  max-width: 240px;
  width: 100%;
}
.onboarding-button {
  align-items: center;
  border-radius: var(--t-border-radius-md);
  box-shadow: var(--t-box-shadow-light);
  cursor: pointer;
  display: inline-flex;
  font-size: var(--t-font-size-md);
  font-weight: var(--t-font-weight-semi-bold);
  height: var(--t-spacing-8);
  justify-content: center;
  max-width: 100%;
  padding: 0 var(--t-spacing-3);
  transition: background 0.1s ease;
  width: 100%;
}
@media (prefers-reduced-motion: reduce) {
  .onboarding-button {
    transition: none;
  }
}
.onboarding-button[data-variant="outline"] {
  background: var(--t-background-primary);
  border: 1px solid var(--t-border-color-strong);
  color: var(--t-font-color-primary);
}
.onboarding-button[data-variant="solid"] {
  background: var(--t-font-color-primary);
  border: 1px solid var(--t-background-transparent-strong);
  color: var(--t-font-color-inverted);
}
.onboarding-button:disabled {
  cursor: not-allowed;
  opacity: .5;
}
.onboarding-button-content {
  align-items: center;
  display: flex;
  gap: var(--t-spacing-1);
}
.onboarding-button-label {
  display: block;
}
.onboarding-main {
  align-items: center;
  display: flex;
  flex-direction: column;
  justify-content: flex-start;
  width: 100%;
}
.onboarding-brand {
  height: var(--t-spacing-12);
  margin-bottom: var(--t-spacing-4);
  margin-top: var(--t-spacing-4);
  width: var(--t-spacing-12);
}
.onboarding-form-card {
  margin-bottom: var(--t-spacing-8);
  margin-top: var(--t-spacing-4);
  max-width: 100%;
  width: 440px;
}
.onboarding-form {
  align-items: center;
  display: flex;
  flex-direction: column;
  width: 100%;
}
.onboarding-field {
  margin-bottom: var(--t-spacing-3);
  width: 100%;
}
.onboarding-submit {
  margin-top: var(--t-spacing-2);
}
.onboarding-field-error {
  color: var(--t-font-color-danger);
  font-size: var(--t-font-size-xs);
  margin: 2px 0 0;
}
.onboarding-skeleton {
  display: flex;
  flex-direction: column;
  gap: var(--t-spacing-2);
  width: 100%;
}
"#;

#[cfg(target_arch = "wasm32")]
pub(crate) fn ensure_onboarding_css() {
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
    let Some(head) = document.head() else { return };
    let Ok(style) = document.create_element("style") else {
        return;
    };
    let _ = style.set_attribute(STYLE_HOST_ATTRIBUTE, "");
    style.set_text_content(Some(ONBOARDING_CSS));
    let _ = head.append_child(&style);
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn ensure_onboarding_css() {}

fn auth_error_message(error: ClientError) -> String {
    match &error {
        ClientError::Response { message, .. } => message.clone(),
        ClientError::GraphQl(errors) => errors
            .first()
            .map(|error| error.message.clone())
            .unwrap_or_else(|| error.to_string()),
        other => other.to_string(),
    }
}

const EMAIL_VERIFICATION_FRIENDLY_MESSAGES: &[(&str, &str)] = &[
    (
        "EMAIL_VERIFICATION_NOT_REQUIRED",
        "Email verification is not required.",
    ),
    (
        "INVALID_TOKEN",
        "There is an issue with your token. Please try again.",
    ),
    (
        "INVALID_APP_TOKEN_TYPE",
        "There is an issue with your token. Please try again.",
    ),
    (
        "TOKEN_EXPIRED",
        "There is an issue with your token. Please try again.",
    ),
    ("EMAIL_MISSING", "Email is required."),
    ("EMAIL_ALREADY_VERIFIED", "Email is already verified."),
    ("INVALID_EMAIL", "Invalid email address."),
    (
        "RATE_LIMIT_EXCEEDED",
        "Too many requests. Please try again later.",
    ),
];

fn friendly_message_for_code(code: Option<&str>) -> Option<String> {
    code.and_then(|code| {
        EMAIL_VERIFICATION_FRIENDLY_MESSAGES
            .iter()
            .find(|(name, _)| *name == code)
            .map(|(_, message)| (*message).to_string())
    })
}

async fn execute_metadata(operation: &str, query: &str, variables: Value) -> Result<Value, String> {
    execute_metadata_response(operation, query, variables)
        .await
        .map_err(auth_error_message)?
        .into_data()
        .map_err(auth_error_message)
}

async fn execute_metadata_response(
    operation: &str,
    query: &str,
    variables: Value,
) -> Result<GraphQlResponse, ClientError> {
    let mut options = RequestOptions::new(Endpoint::Metadata)
        .operation_name(operation)
        .variables(variables);
    if let Some(token) = read_storage("nudge.token") {
        if !token.is_empty() {
            options = options.bearer_token(token);
        }
    }
    BrowserGraphQLClient::new()
        .execute(&server_url(), query, options)
        .await
}

fn metadata_error_code(error: &ClientError) -> Option<&str> {
    let ClientError::GraphQl(errors) = error else {
        return None;
    };
    errors
        .first()?
        .extensions
        .as_ref()?
        .get("subCode")?
        .as_str()
}

fn metadata_user_friendly_message(error: &ClientError) -> Option<String> {
    let ClientError::GraphQl(errors) = error else {
        return None;
    };
    let rendered = errors
        .first()?
        .extensions
        .as_ref()?
        .get("userFriendlyMessage")?;
    match rendered {
        Value::String(message) if !message.is_empty() => Some(message.clone()),
        Value::Object(_) => rendered
            .get("message")
            .and_then(Value::as_str)
            .filter(|message| !message.is_empty())
            .map(str::to_owned),
        _ => None,
    }
}

async fn metadata_flow_node(
    operation: &str,
    query: &str,
    root: &str,
    variables: Value,
) -> Result<Value, String> {
    let response = execute_metadata_response(operation, query, variables)
        .await
        .map_err(auth_error_message)?;
    let data = response.into_data().map_err(|error| {
        metadata_user_friendly_message(&error)
            .or_else(|| friendly_message_for_code(metadata_error_code(&error)))
            .unwrap_or_else(|| auth_error_message(error))
    })?;
    data.get(root)
        .filter(|node| !node.is_null())
        .cloned()
        .ok_or_else(|| format!("{root} returned no account node"))
}

fn access_token_from(exchanged: &Value) -> Option<String> {
    exchanged
        .get("getAuthTokensFromLoginToken")?
        .get("tokens")?
        .get("accessOrWorkspaceAgnosticToken")?
        .get("token")?
        .as_str()
        .filter(|token| !token.is_empty())
        .map(str::to_string)
}

async fn apply_login_token(login_token: &str) -> Result<String, String> {
    let exchanged = execute_metadata(
        "GetAuthTokensFromLoginToken",
        LOGIN_TOKEN_EXCHANGE_MUTATION,
        json!({ "loginToken": login_token, "origin": current_origin() }),
    )
    .await?;
    access_token_from(&exchanged).ok_or_else(|| String::from("Unable to sign in to this workspace"))
}

fn workspace_id_from(node: &Value) -> Option<String> {
    node.get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
}

async fn apply_session(auth: AuthState, token: String, workspace_id: String) {
    auth.token.set(Some(token.clone()));
    auth.workspace_id.set(Some(workspace_id.clone()));
    write_storage("nudge.token", &token);
    write_storage("nudge.workspaceId", &workspace_id);
    if let Ok(user) = fetch_current_user(&token).await {
        auth.user.set(Some(user));
    }
}

async fn sign_in_after_reset(email: &str, password: &str) -> Result<(String, String), String> {
    let signed = execute_metadata(
        "SignIn",
        SIGN_IN_MUTATION,
        json!({ "email": email, "password": password }),
    )
    .await?;
    let workspace = signed
        .get("signIn")
        .and_then(|sign_in| sign_in.get("availableWorkspaces"))
        .and_then(|workspaces| workspaces.get("availableWorkspacesForSignIn"))
        .and_then(Value::as_array)
        .and_then(|workspaces| workspaces.first())
        .cloned()
        .ok_or_else(|| String::from("No workspace to sign in to"))?;
    let workspace_id = workspace
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let login_token = workspace
        .get("loginToken")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let token = apply_login_token(&login_token).await?;
    if workspace_id.is_empty() {
        return Err(String::from("No workspace to sign in to"));
    }
    Ok((token, workspace_id))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum VerifyStage {
    Pending,
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ResetStage {
    Validating,
    Ready,
    Rejected,
}

pub const PENDING_TOAST_STORAGE_KEY: &str = "nudge.onboardingToast";

fn toast_payload(message: &str, tone: ToastTone) -> String {
    json!({ "message": message, "tone": tone.as_str() }).to_string()
}

pub(crate) fn stash_toast(message: &str, tone: ToastTone) {
    write_storage(PENDING_TOAST_STORAGE_KEY, &toast_payload(message, tone));
}

pub(crate) fn pending_toast(raw: Option<String>) -> Option<(String, ToastTone)> {
    let value: Value = serde_json::from_str(&raw?).ok()?;
    let message = value.get("message")?.as_str()?.to_string();
    if message.is_empty() {
        return None;
    }
    let tone = match value.get("tone").and_then(Value::as_str) {
        Some("success") => ToastTone::Success,
        Some("warning") => ToastTone::Warning,
        Some("info") => ToastTone::Info,
        _ => ToastTone::Error,
    };
    Some((message, tone))
}

pub(crate) fn toast_view(toast: RwSignal<Option<(String, ToastTone)>>) -> impl IntoView {
    view! {
        <Show when=move || toast.get().is_some()>
            <ToastViewport>
                {move || {
                    toast.get().map(|(message, tone)| {
                        view! {
                            <Toast
                                title=message
                                tone=tone
                                duration=6000
                                on_dismiss=move |_| toast.set(None)
                            />
                        }
                    })
                }}
            </ToastViewport>
        </Show>
    }
}

#[component]
fn OnboardingLoader() -> impl IntoView {
    view! {
        <div class="onboarding-layout">
            <div class="onboarding-verify-layout">
                <div class={PULSE_LOGO_CLASS}></div>
            </div>
        </div>
    }
}

#[component]
fn OnboardingPending(label: &'static str) -> impl IntoView {
    view! {
        <div class="onboarding-verify-layout">
            <div class={PULSE_LOGO_CLASS}></div>
            <div class="onboarding-subtitle">{label}</div>
        </div>
    }
}

#[component]
fn EmailVerificationFailed(
    email: RwSignal<String>,
    toast: RwSignal<Option<(String, ToastTone)>>,
) -> impl IntoView {
    let navigate = use_navigate();
    let resending = RwSignal::new(false);
    let resend_email = email.get_untracked();

    let on_other_email = move |_| navigate(INVALID_LINK_TARGET, Default::default());
    let on_resend = move |_| {
        if resending.get_untracked() {
            return;
        }
        resending.set(true);
        let email = resend_email.clone();
        spawn_scoped(async move {
            let result = metadata_flow_node(
                RESEND_VERIFICATION_OPERATION,
                RESEND_VERIFICATION_QUERY,
                "resendEmailVerificationToken",
                json!({ "email": email, "origin": current_origin() }),
            )
            .await;
            resending.set(false);
            let (message, tone) = match result {
                Ok(data) if success_flag(&data) => (String::from(RESENT_TOAST), ToastTone::Success),
                Ok(_) => (String::from(RESEND_FAILED_TOAST), ToastTone::Error),
                Err(message) => (message, ToastTone::Error),
            };
            toast.set(Some((message, tone)));
        });
    };

    view! {
        <div class="onboarding-verify-card">
            <div class={FADE_IN_CLASS} data-duration="normal">
                <div class="onboarding-circular-icon">
                    <Icon
                        name="mail-x"
                        size=24
                        stroke=IconStroke::Lg
                        color="var(--t-background-inverted-primary)"
                    />
                </div>
            </div>
            <div class="onboarding-text-card">
                <div class="onboarding-title">
                    <div class={FADE_IN_CLASS} data-duration="normal">{FAILED_HEADLINE}</div>
                </div>
                <div class="onboarding-subtitle">
                    {FAILED_SUBTITLE}
                    {" "}
                    <span class="onboarding-email">{email}</span>
                </div>
            </div>
            <div class="onboarding-buttons">
                <button
                    type="button"
                    class="onboarding-button"
                    data-variant="outline"
                    on:click=on_other_email
                >
                    <span class="onboarding-button-content">
                        <span class="onboarding-button-label">{TRY_OTHER_EMAIL}</span>
                    </span>
                </button>
                <button
                    type="button"
                    class="onboarding-button"
                    data-variant="solid"
                    disabled=move || resending.get()
                    on:click=on_resend
                >
                    <span class="onboarding-button-content">
                        <span class="onboarding-button-label">
                            {move || if resending.get() { RESEND_PENDING } else { RESEND_EMAIL }}
                        </span>
                    </span>
                </button>
            </div>
        </div>
    }
}

#[component]
pub fn VerifyEmailPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let navigate = use_navigate();
    let stage = RwSignal::new(VerifyStage::Pending);
    let email = RwSignal::new(String::new());
    let toast = RwSignal::new(None::<(String, ToastTone)>);
    let query = use_query_map();

    Effect::new(move |_| ensure_onboarding_css());
    Effect::new(move |_| {
        let params = query.get();
        let email_value = params.get("email").unwrap_or_default();
        let token_value = params.get("emailVerificationToken").unwrap_or_default();
        if email_value.is_empty() || token_value.is_empty() {
            toast.set(Some((String::from(INVALID_LINK_TOAST), ToastTone::Error)));
            let navigate = navigate.clone();
            spawn_scoped(async move {
                navigate(INVALID_LINK_TARGET, Default::default());
            });
            return;
        }
        email.set(email_value.clone());
        let auth = auth.clone();
        let navigate = navigate.clone();
        spawn_scoped(async move {
            let workspace_id = metadata_flow_node(
                PUBLIC_WORKSPACE_OPERATION,
                PUBLIC_WORKSPACE_QUERY,
                "getPublicWorkspaceDataByDomain",
                json!({ "origin": current_origin() }),
            )
            .await
            .ok()
            .and_then(|workspace| workspace_id_from(&workspace));
            let result = metadata_flow_node(
                VERIFY_EMAIL_OPERATION,
                VERIFY_EMAIL_MUTATION,
                "verifyEmailAndGetLoginToken",
                json!({
                    "email": email_value,
                    "emailVerificationToken": token_value,
                    "origin": current_origin()
                }),
            )
            .await;
            match result {
                Ok(data) => {
                    toast.set(Some((String::from(VERIFIED_TOAST), ToastTone::Success)));
                    let login_token = data
                        .get("loginToken")
                        .and_then(|token| token.get("token"))
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    if login_token.is_empty() {
                        return;
                    }
                    let Some(workspace_id) = workspace_id else {
                        return;
                    };
                    if let Ok(access_token) = apply_login_token(&login_token).await {
                        apply_session(auth.clone(), access_token, workspace_id).await;
                        navigate(REJECT_TARGET, Default::default());
                    }
                }
                Err(message) => {
                    stage.set(VerifyStage::Failed);
                    toast.set(Some((message, ToastTone::Error)));
                }
            }
        });
    });

    view! {
        <div class="onboarding-layout">
            <Show
                when=move || stage.get() == VerifyStage::Failed
                fallback=|| view! { <OnboardingPending label=VERIFYING /> }
            >
                <div class="onboarding-content">
                    <EmailVerificationFailed email=email toast=toast />
                </div>
            </Show>
            {toast_view(toast)}
        </div>
    }
}

fn success_flag(data: &Value) -> bool {
    data.get("success").and_then(Value::as_bool) == Some(true)
}

pub fn password_length_is_valid(password: &str) -> bool {
    (PASSWORD_MIN_LENGTH..=PASSWORD_MAX_LENGTH).contains(&password.chars().count())
}

#[component]
pub fn PasswordResetPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let navigate = use_navigate();
    let stage = RwSignal::new(ResetStage::Validating);
    let email = RwSignal::new(String::new());
    let had_password = RwSignal::new(false);
    let password = RwSignal::new(String::new());
    let field_error = RwSignal::new(None::<String>);
    let submitting = RwSignal::new(false);
    let toast = RwSignal::new(None::<(String, ToastTone)>);
    let params = use_params_map();

    Effect::new(move |_| ensure_onboarding_css());
    let validate_navigate = navigate.clone();
    Effect::new(move |_| {
        let token = params.get().get("token").unwrap_or_default();
        if token.is_empty() {
            stage.set(ResetStage::Rejected);
            return;
        }
        let navigate = validate_navigate.clone();
        spawn_scoped(async move {
            let result = metadata_flow_node(
                VALIDATE_RESET_OPERATION,
                VALIDATE_RESET_QUERY,
                "validatePasswordResetToken",
                json!({ "passwordResetToken": token }),
            )
            .await;
            match result {
                Ok(data) => {
                    email.set(
                        data.get("email")
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_string(),
                    );
                    if data
                        .get("hasPassword")
                        .and_then(Value::as_bool)
                        .unwrap_or(false)
                    {
                        had_password.set(true);
                    }
                    stage.set(ResetStage::Ready);
                }
                Err(message) => {
                    stage.set(ResetStage::Rejected);
                    toast.set(Some((message, ToastTone::Error)));
                    navigate(REJECT_TARGET, Default::default());
                }
            }
        });
    });

    let heading = move || {
        if had_password.get() {
            CHANGE_PASSWORD
        } else {
            SET_PASSWORD
        }
    };

    let submit = Callback::new(move |_: ()| {
        if submitting.get_untracked() {
            return;
        }
        let token = params.get_untracked().get("token").unwrap_or_default();
        let next_password = password.get_untracked();
        if !password_length_is_valid(&next_password) {
            field_error.set(Some(String::from(PASSWORD_RULE)));
            return;
        }
        field_error.set(None);
        submitting.set(true);
        let auth = auth.clone();
        let navigate = navigate.clone();
        let email_value = email.get_untracked();
        let updating = had_password.get_untracked();
        spawn_scoped(async move {
            let result = metadata_flow_node(
                UPDATE_PASSWORD_OPERATION,
                UPDATE_PASSWORD_QUERY,
                "updatePasswordViaResetToken",
                json!({ "passwordResetToken": token, "newPassword": next_password.clone() }),
            )
            .await;
            submitting.set(false);
            match result {
                Ok(data) if success_flag(&data) => {
                    let message = if updating {
                        PASSWORD_UPDATED_TOAST
                    } else {
                        PASSWORD_SET_TOAST
                    };
                    toast.set(Some((String::from(message), ToastTone::Success)));
                    if let Ok((access_token, workspace_id)) =
                        sign_in_after_reset(&email_value, &next_password).await
                    {
                        apply_session(auth.clone(), access_token, workspace_id).await;
                    }
                    navigate(REJECT_TARGET, Default::default());
                }
                Ok(_) => toast.set(Some((
                    String::from(PASSWORD_UPDATE_FAILED_TOAST),
                    ToastTone::Error,
                ))),
                Err(message) => toast.set(Some((message, ToastTone::Error))),
            }
        });
    });

    view! {
        <div class="onboarding-layout">
            <Show when=move || stage.get() == ResetStage::Ready>
                <div class="onboarding-content">
                    <div class="onboarding-main">
                        <div class={FADE_IN_CLASS} data-duration="normal">
                            <div class="onboarding-brand">
                                <a href=INVALID_LINK_TARGET class="auth-logo">
                                    <div class="auth-logo-mark"></div>
                                </a>
                            </div>
                        </div>
                        <div class="onboarding-title">
                            <div class={FADE_IN_CLASS} data-duration="normal">{heading}</div>
                        </div>
                        <div class="onboarding-form-card">
                            <Show
                                when=move || !email.get().is_empty()
                                fallback=|| view! {
                                    <div class="onboarding-skeleton">
                                        <Skeleton
                                            height="24px"
                                            base_color="var(--t-background-quaternary)"
                                            highlight_color="var(--t-background-secondary)"
                                        />
                                        <Skeleton
                                            height="24px"
                                            base_color="var(--t-background-quaternary)"
                                            highlight_color="var(--t-background-secondary)"
                                        />
                                    </div>
                                }
                            >
                                <form
                                    class="onboarding-form"
                                    on:submit=move |event| {
                                        event.prevent_default();
                                        submit.run(());
                                    }
                                >
                                    <div class="onboarding-field">
                                        <div class="auth-input-wrap">
                                            <input
                                                class="t-input auth-input"
                                                placeholder=EMAIL_PLACEHOLDER
                                                disabled=true
                                                value=move || email.get()
                                            />
                                        </div>
                                    </div>
                                    <div class="onboarding-field">
                                        <div class="auth-input-wrap">
                                            <input
                                                class="t-input auth-input"
                                                type="password"
                                                autocomplete="new-password"
                                                placeholder=NEW_PASSWORD_PLACEHOLDER
                                                bind:value=password
                                            />
                                        </div>
                                        {move || {
                                            field_error.get().map(|message| {
                                                view! { <p class="onboarding-field-error">{message}</p> }
                                            })
                                        }}
                                    </div>
                                    <div class="onboarding-submit">
                                        <button
                                            type="submit"
                                            class="onboarding-button"
                                            data-variant="outline"
                                            disabled=move || submitting.get()
                                        >
                                            <span class="onboarding-button-content">
                                                <span class="onboarding-button-label">{heading}</span>
                                            </span>
                                        </button>
                                    </div>
                                </form>
                            </Show>
                        </div>
                    </div>
                </div>
            </Show>
            {toast_view(toast)}
        </div>
    }
}

#[component]
pub fn InvitePage() -> impl IntoView {
    let navigate = use_navigate();
    let ready = RwSignal::new(false);
    let toast = RwSignal::new(None::<(String, ToastTone)>);
    let params = use_params_map();

    Effect::new(move |_| ensure_onboarding_css());
    Effect::new(move |_| {
        let hash = params.get().get("hash").unwrap_or_default();
        if hash.is_empty() {
            ready.set(true);
            return;
        }
        let navigate = navigate.clone();
        spawn_scoped(async move {
            let result = execute_metadata(
                WORKSPACE_FROM_INVITE_OPERATION,
                WORKSPACE_FROM_INVITE_QUERY,
                json!({ "inviteHash": hash }),
            )
            .await;
            match result {
                Ok(data) if workspace_exists(invite_workspace(&data)) => ready.set(true),
                Ok(_) => {
                    toast.set(Some((
                        String::from(MISSING_WORKSPACE_TOAST),
                        ToastTone::Error,
                    )));
                    stash_toast(MISSING_WORKSPACE_TOAST, ToastTone::Error);
                    navigate(INVALID_LINK_TARGET, Default::default());
                }
                Err(message) => {
                    toast.set(Some((message.clone(), ToastTone::Error)));
                    stash_toast(&message, ToastTone::Error);
                    navigate(INVALID_LINK_TARGET, Default::default());
                }
            }
        });
    });

    view! {
        <Show when=move || ready.get() fallback=|| OnboardingLoader()>
            <AuthPage />
        </Show>
    }
}

fn invite_workspace(data: &Value) -> &Value {
    data.get("findWorkspaceFromInviteHash").unwrap_or(data)
}

fn workspace_exists(data: &Value) -> bool {
    !data
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANIMATED_EASE_IN_KEYFRAMES: &str = "animated-ease-in-animatedEaseInFadeIn-f5jqen4";
    const PULSING_LOGO_KEYFRAMES: &str = "onboardingPulsingLogo-s1dgxfx1";
    const REFERENCE_VERIFY_EMAIL_DOCUMENT: &str = "VerifyEmailAndGetLoginToken";
    const REFERENCE_VALIDATE_RESET_DOCUMENT: &str = "ValidatePasswordResetToken";
    const REFERENCE_INVITE_DOCUMENT: &str = "GetWorkspaceFromInviteHash";

    fn reference_documents() -> Value {
        serde_json::from_str(include_str!(
            "../../../../parity/frontend/reference-graphql-documents.json"
        ))
        .expect("reference graphql documents")
    }

    fn rule_block(selector: &str) -> String {
        let start = ONBOARDING_CSS
            .find(selector)
            .unwrap_or_else(|| panic!("missing rule {selector}"));
        let end = ONBOARDING_CSS[start..]
            .find('}')
            .unwrap_or_else(|| panic!("unterminated rule {selector}"));
        ONBOARDING_CSS[start..start + end].to_string()
    }

    #[test]
    fn the_email_verification_codes_render_the_reference_user_friendly_copy() {
        let response = |code: &str| ClientError::Response {
            status: 403,
            message: String::from("Invalid email verification token"),
            code: Some(code.to_string()),
        };
        assert_eq!(
            friendly_message_for_code(Some("INVALID_TOKEN")).as_deref(),
            Some("There is an issue with your token. Please try again.")
        );
        assert_eq!(
            friendly_message_for_code(Some("TOKEN_EXPIRED")).as_deref(),
            Some("There is an issue with your token. Please try again.")
        );
        assert_eq!(
            friendly_message_for_code(Some("RATE_LIMIT_EXCEEDED")).as_deref(),
            Some("Too many requests. Please try again later.")
        );
        assert_eq!(
            friendly_message_for_code(Some("PASSWORD_TOO_SHORT")),
            None,
            "a code outside the upstream email-verification table must fall through to the server message"
        );
        assert_eq!(
            auth_error_message(response("INVALID_TOKEN")),
            "Invalid email verification token"
        );
        let source = include_str!("onboarding.rs");
        let product = &source[..source.find("#[cfg(test)]").expect("test module boundary")];
        assert!(
            product.contains("friendly_message_for_code(metadata_error_code(&error))"),
            "the metadata error path no longer consults the upstream email-verification table"
        );
        assert!(
            !product.contains("post_email_verification_json"),
            "a REST caller for the verify-email flow is back"
        );
    }

    #[test]
    fn the_rest_bodies_use_the_argument_names_captured_from_the_reference() {
        let documents = reference_documents();
        let validate = documents
            .get(REFERENCE_VALIDATE_RESET_DOCUMENT)
            .expect("ValidatePasswordResetToken capture");
        assert_eq!(validate["plane"].as_str(), Some("metadata"));
        assert!(validate["query"]
            .as_str()
            .unwrap_or_default()
            .contains("validatePasswordResetToken(passwordResetToken: $token)"));
        assert_eq!(
            validate["variables"]
                .as_object()
                .map(|vars| vars.keys().cloned().collect::<Vec<_>>()),
            Some(vec![String::from("token")])
        );
        let invite = documents
            .get(REFERENCE_INVITE_DOCUMENT)
            .expect("GetWorkspaceFromInviteHash capture");
        assert!(invite["query"]
            .as_str()
            .unwrap_or_default()
            .contains("findWorkspaceFromInviteHash(inviteHash: $inviteHash)"));
        let verify = documents
            .get(REFERENCE_VERIFY_EMAIL_DOCUMENT)
            .expect("VerifyEmailAndGetLoginToken capture");
        let verify_query = verify["query"].as_str().unwrap_or_default();
        assert!(verify_query.contains("mutation VerifyEmailAndGetLoginToken"));
        assert!(verify_query.contains("verifyEmailAndGetLoginToken("));
        assert_eq!(
            verify["variables"].as_object().map(|vars| {
                let mut keys = vars.keys().cloned().collect::<Vec<_>>();
                keys.sort();
                keys
            }),
            Some(vec![
                String::from("email"),
                String::from("emailVerificationToken"),
                String::from("origin")
            ])
        );
        assert_eq!(
            serde_json::to_string(&json!({ "passwordResetToken": "t" })).unwrap(),
            r#"{"passwordResetToken":"t"}"#
        );
        assert_eq!(
            serde_json::to_string(&json!({ "inviteHash": "h" })).unwrap(),
            r#"{"inviteHash":"h"}"#
        );
    }

    #[test]
    fn the_login_token_exchange_reads_the_reference_response_shape() {
        let exchanged = json!({
            "getAuthTokensFromLoginToken": {
                "tokens": { "accessOrWorkspaceAgnosticToken": { "token": "jwt" } }
            }
        });
        assert_eq!(access_token_from(&exchanged).as_deref(), Some("jwt"));
        let empty = json!({
            "getAuthTokensFromLoginToken": {
                "tokens": { "accessOrWorkspaceAgnosticToken": { "token": "" } }
            }
        });
        assert_eq!(access_token_from(&empty), None);
        assert_eq!(access_token_from(&json!({ "errors": [] })), None);
    }

    #[test]
    fn the_password_rule_matches_the_reference_validation_bounds() {
        assert!(!password_length_is_valid("1234567"));
        assert!(password_length_is_valid("12345678"));
        assert!(password_length_is_valid(&"1".repeat(50)));
        assert!(!password_length_is_valid(&"1".repeat(51)));
        assert_eq!(
            PASSWORD_RULE,
            "Password must be between 8 and 50 characters"
        );
    }

    #[test]
    fn the_reset_answers_use_the_reference_success_and_failure_copy() {
        assert!(success_flag(&json!({ "success": true })));
        assert!(!success_flag(&json!({ "success": false })));
        assert!(!success_flag(&json!({})));
        assert!(!workspace_exists(&json!({ "id": "" })));
        assert!(workspace_exists(&json!({ "id": "workspace-1" })));
    }

    #[test]
    fn the_error_card_reproduces_the_measured_reference_geometry() {
        let content = rule_block(".onboarding-content {");
        assert!(
            content.contains("padding: var(--t-spacing-10)"),
            "{content}"
        );
        assert!(content.contains("flex: 1 1 0%"), "{content}");
        let card = rule_block(".onboarding-verify-card {");
        assert!(card.contains("gap: var(--t-spacing-8)"), "{card}");
        let icon = rule_block(".onboarding-circular-icon {");
        assert!(icon.contains("border: 2px solid"), "{icon}");
        assert!(icon.contains("border-radius: 100%"), "{icon}");
        assert!(icon.contains("box-shadow: -4px 4px 0 -2px"), "{icon}");
        assert!(icon.contains("box-sizing: content-box"), "{icon}");
        assert!(icon.contains("corner-shape: round"), "{icon}");
        assert!(icon.contains("height: 36px"), "{icon}");
        let buttons = rule_block(".onboarding-buttons {");
        assert!(buttons.contains("gap: var(--t-spacing-3)"), "{buttons}");
        assert!(buttons.contains("max-width: 240px"), "{buttons}");
        let button = rule_block(".onboarding-button {");
        assert!(button.contains("height: var(--t-spacing-8)"), "{button}");
        assert!(
            button.contains("border-radius: var(--t-border-radius-md)"),
            "{button}"
        );
        let content_span = rule_block(".onboarding-button-content {");
        assert!(
            content_span.contains("gap: var(--t-spacing-1)"),
            "{content_span}"
        );
        assert!(
            content_span.contains("align-items: center"),
            "{content_span}"
        );
        let label_span = rule_block(".onboarding-button-label {");
        assert!(label_span.contains("display: block"), "{label_span}");
        assert!(
            button.contains("font-weight: var(--t-font-weight-semi-bold)"),
            "{button}"
        );
        assert!(
            button.contains("transition: background 0.1s ease"),
            "{button}"
        );
        assert!(
            ONBOARDING_CSS.contains("@media (prefers-reduced-motion: reduce) {\n  .onboarding-button {\n    transition: none;"),
            "missing reduced-motion button rule"
        );
        let disabled = rule_block(".onboarding-button:disabled {");
        assert!(disabled.contains("opacity: .5"), "{disabled}");
    }

    #[test]
    fn the_reset_form_reproduces_the_measured_reference_geometry() {
        let title = rule_block(".onboarding-title {");
        assert!(
            title.contains("font-size: var(--t-font-size-xl)"),
            "{title}"
        );
        assert!(title.contains("margin-top: var(--t-spacing-4)"), "{title}");
        let card = rule_block(".onboarding-form-card {");
        assert!(card.contains("width: 440px"), "{card}");
        assert!(card.contains("margin-top: var(--t-spacing-4)"), "{card}");
        assert!(card.contains("margin-bottom: var(--t-spacing-8)"), "{card}");
        let brand = rule_block(".onboarding-brand {");
        assert!(brand.contains("height: var(--t-spacing-12)"), "{brand}");
        let field = rule_block(".onboarding-field {");
        assert!(
            field.contains("margin-bottom: var(--t-spacing-3)"),
            "{field}"
        );
        let pulse = rule_block(".onboarding-pulse {");
        assert!(
            pulse.contains("margin-bottom: var(--t-spacing-8)"),
            "{pulse}"
        );
        assert!(
            PULSE_LOGO_CLASS.contains("auth-logo-mark"),
            "{PULSE_LOGO_CLASS}"
        );
    }

    #[test]
    fn the_animations_reuse_the_keyframes_bundled_from_the_reference() {
        assert!(ONBOARDING_CSS.contains(ANIMATED_EASE_IN_KEYFRAMES));
        assert!(ONBOARDING_CSS.contains(PULSING_LOGO_KEYFRAMES));
        assert!(ONBOARDING_CSS.contains(
            "--animated-ease-in-duration: calc(var(--t-animation-duration-normal) * 1s)"
        ));
    }

    #[test]
    fn the_redirect_targets_match_the_reference_routes() {
        assert_eq!(INVALID_LINK_TARGET, "/welcome");
        assert_eq!(REJECT_TARGET, "/");
        assert!(VERIFY_EMAIL_MUTATION.contains(
            "verifyEmailAndGetLoginToken(email: $email, emailVerificationToken: $emailVerificationToken, origin: $origin)"
        ));
        assert!(RESEND_VERIFICATION_QUERY
            .contains("resendEmailVerificationToken(email: $email, origin: $origin)"));
        assert!(VALIDATE_RESET_QUERY
            .contains("validatePasswordResetToken(passwordResetToken: $passwordResetToken)"));
        assert!(UPDATE_PASSWORD_QUERY.contains(
            "updatePasswordViaResetToken(passwordResetToken: $passwordResetToken, newPassword: $newPassword)"
        ));
        let source = include_str!("onboarding.rs");
        let product = &source[..source.find("#[cfg(test)]").expect("test module boundary")];
        assert!(product.contains("findWorkspaceFromInviteHash(inviteHash: $inviteHash)"));
        assert!(product.contains("getPublicWorkspaceDataByDomain(origin: $origin)"));
        assert!(!product.contains("WORKSPACE_FROM_INVITE_REST_PATH"));
        for retired in [
            "/auth/verify-email",
            "/auth/resend-email-verification-token",
            "/auth/validate-password-reset-token",
            "/auth/update-password-via-reset-token",
        ] {
            assert!(
                !product.contains(retired),
                "{retired} is still called by the onboarding pages"
            );
        }
    }

    #[test]
    fn every_metadata_label_names_an_operation_its_document_declares() {
        let source = include_str!("onboarding.rs");
        let product = &source[..source.find("#[cfg(test)]").expect("test module boundary")];
        let declared = WORKSPACE_FROM_INVITE_QUERY
            .trim_start()
            .strip_prefix("query ")
            .and_then(|rest| rest.split('(').next())
            .unwrap_or_default();
        assert_eq!(declared, WORKSPACE_FROM_INVITE_OPERATION);
        assert_eq!(WORKSPACE_FROM_INVITE_OPERATION, REFERENCE_INVITE_DOCUMENT);
        for (document, label) in [
            (VERIFY_EMAIL_MUTATION, VERIFY_EMAIL_OPERATION),
            (PUBLIC_WORKSPACE_QUERY, PUBLIC_WORKSPACE_OPERATION),
            (RESEND_VERIFICATION_QUERY, RESEND_VERIFICATION_OPERATION),
            (VALIDATE_RESET_QUERY, VALIDATE_RESET_OPERATION),
            (UPDATE_PASSWORD_QUERY, UPDATE_PASSWORD_OPERATION),
        ] {
            let declared = document
                .split_whitespace()
                .nth(1)
                .and_then(|name| name.split('(').next())
                .unwrap_or_default();
            assert_eq!(declared, label, "{label} is not the declared operation");
        }
        assert!(!product.contains("FindWorkspaceFromInviteHash\""));
        assert!(product.contains("mutation GetAuthTokensFromLoginToken("));
        assert!(product.contains("mutation SignIn("));
    }

    #[test]
    fn a_stashed_toast_survives_the_redirect_to_the_auth_page() {
        assert_eq!(PENDING_TOAST_STORAGE_KEY, "nudge.onboardingToast");
        assert_eq!(
            toast_payload(MISSING_WORKSPACE_TOAST, ToastTone::Error),
            "{\"message\":\"Workspace does not exist.\",\"tone\":\"error\"}"
        );
        assert_eq!(
            pending_toast(Some(toast_payload("Bad link", ToastTone::Warning))),
            Some((String::from("Bad link"), ToastTone::Warning))
        );
        assert_eq!(pending_toast(None), None);
        assert_eq!(pending_toast(Some(String::from("not json"))), None);
        assert_eq!(
            pending_toast(Some(String::from("{\"message\":\"\",\"tone\":\"error\"}"))),
            None,
            "an empty message must not mount a toast on the auth page"
        );
        assert_eq!(
            pending_toast(Some(String::from("{\"message\":\"x\"}"))),
            Some((String::from("x"), ToastTone::Error))
        );
        let source = include_str!("onboarding.rs");
        let product = &source[..source.find("#[cfg(test)]").expect("test module boundary")];
        assert_eq!(
            product.matches("stash_toast").count(),
            3,
            "one writer plus the workspace-not-found and error arms"
        );
        let auth = include_str!("../auth.rs");
        let auth_product = &auth[..auth.find("#[cfg(test)]").expect("test module boundary")];
        assert!(auth_product.contains("pending_toast(read_storage("));
        assert!(auth_product.contains("toast_view(pending)"));
    }
}
