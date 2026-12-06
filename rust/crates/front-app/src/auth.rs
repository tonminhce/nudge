use front_core::client::BrowserGraphQLClient;
use front_core::client::ClientError;
use front_core::client::Endpoint;
use front_core::client::ErrorAction;
use front_core::client::GraphQLClient;
use front_core::client::RequestOptions;
use front_core::date_format::set_user_timezone;
use front_ui::components::avatar::{get_avatar_initial, Avatar, AvatarShape, AvatarSize};
use front_ui::components::{Toast, ToastTone, ToastViewport};
use front_ui::icons::Icon;
use front_ui::icons::IconSun;
use front_ui::tokens::Scheme;
use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use serde_json::json;

use crate::app::read_storage;
use crate::app::remove_storage;
use crate::app::server_url;
use crate::app::write_storage;
use crate::app::AuthState;

#[component]
pub fn ThemeToggle() -> impl IntoView {
    let theme = expect_context::<RwSignal<Scheme>>();
    view! {
        <button class="app-icon-button theme-toggle" aria-label="Toggle theme" on:click=move |_| {
            let next = match theme.get() {
                Scheme::Light => Scheme::Dark,
                Scheme::Dark => Scheme::Light,
            };
            theme.set(next);
            write_storage("nudge.theme", match next {
                Scheme::Light => "light",
                Scheme::Dark => "dark",
            });
        }>
            <IconSun size=18 />
        </button>
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AuthStep {
    Email,
    Password,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuthMode {
    SignIn,
    SignUp,
}

fn auth_mode(user_exists: bool) -> AuthMode {
    if user_exists {
        AuthMode::SignIn
    } else {
        AuthMode::SignUp
    }
}

fn workspace_badge_seed(display_name: &str) -> String {
    get_avatar_initial(display_name)
}

pub const FALLBACK_WORKSPACE_NAME: &str = "Nudge";
pub const PRIVACY_POLICY_HREF: &str = "https://twenty.com/privacy-policy";
pub const TERMS_OF_SERVICE_HREF: &str = "https://twenty.com/terms";

fn welcome_heading(display_name: &str) -> String {
    format!("Welcome, {display_name}.")
}

fn public_workspace_display_name(response: &serde_json::Value) -> Option<String> {
    response["getPublicWorkspaceDataByDomain"]["displayName"]
        .as_str()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(ToString::to_string)
}

#[component]
pub fn AuthPage() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let navigate = use_navigate();
    let email = RwSignal::new(String::new());
    let email_input_ref = NodeRef::<leptos::html::Input>::new();
    let password = RwSignal::new(String::new());
    let step = RwSignal::new(AuthStep::Email);
    let user_exists = RwSignal::new(false);
    let password_visible = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    let loading = RwSignal::new(false);
    let notice = RwSignal::new(None::<String>);
    let pending = RwSignal::new(crate::pages::onboarding::pending_toast(read_storage(
        crate::pages::onboarding::PENDING_TOAST_STORAGE_KEY,
    )));
    if pending.get().is_some() {
        remove_storage(crate::pages::onboarding::PENDING_TOAST_STORAGE_KEY);
    }
    let workspace_name = RwSignal::new(FALLBACK_WORKSPACE_NAME.to_string());

    Effect::new(move |_| {
        crate::app::spawn_scoped(async move {
            if let Ok(display_name) = fetch_public_workspace_name().await {
                workspace_name.set(display_name);
            }
        });
    });

    Effect::new(move |_| {
        let value = email.get();
        if let Some(node) = email_input_ref.get() {
            let _ = node.set_attribute("value", &value);
        }
    });

    let submit = move || match step.get() {
        AuthStep::Email => {
            let email_value = email.get();
            if !email_value.trim().is_empty() {
                error.set(None);
                loading.set(true);
                crate::app::spawn_scoped(async move {
                    match check_user(&email_value).await {
                        Ok(exists) => {
                            user_exists.set(exists);
                            password_visible.set(false);
                            step.set(AuthStep::Password);
                            loading.set(false);
                        }
                        Err(message) => {
                            error.set(Some(message));
                            loading.set(false);
                        }
                    }
                });
            }
        }
        AuthStep::Password => {
            let email_value = email.get();
            let password_value = password.get();
            let exists = user_exists.get();
            let auth = auth.clone();
            let navigate = navigate.clone();
            error.set(None);
            loading.set(true);
            crate::app::spawn_scoped(async move {
                let result = match auth_mode(exists) {
                    AuthMode::SignUp => sign_up(&email_value, &password_value).await,
                    AuthMode::SignIn => sign_in(&email_value, &password_value).await,
                };
                match result {
                    Ok(session) => {
                        auth.token.set(Some(session.token.clone()));
                        auth.workspace_id.set(Some(session.workspace_id.clone()));
                        write_storage("nudge.token", &session.token);
                        write_storage("nudge.workspaceId", &session.workspace_id);
                        if let Ok(user) = fetch_current_user_for(&auth, &session.token).await {
                            auth.user.set(Some(user));
                        }
                        navigate("/objects/people", Default::default());
                    }
                    Err(message) => {
                        error.set(Some(message));
                        loading.set(false);
                    }
                }
            });
        }
    };
    let forgot_password = move || {
        let email_value = email.get();
        if !email_value.trim().is_empty() {
            error.set(None);
            crate::app::spawn_scoped(async move {
                match send_password_reset(&email_value).await {
                    Ok(()) => notice.set(Some(
                        "If this email is registered, a password reset link has been sent"
                            .to_string(),
                    )),
                    Err(message) => error.set(Some(message)),
                }
            });
        }
    };

    let submit_blocked = Signal::derive(move || {
        loading.get()
            || (step.get() == AuthStep::Password
                && (password.get().chars().count() < 8 || !is_valid_email(&email.get())))
    });

    Effect::new(move |_| {
        email_input_ref.get().map(|element| element.focus());
    });

    view! {
        <div class="auth-layout">
            <div class="auth-brand auth-animated" data-duration="normal">
                <div class="auth-brand-inner">
                    <a href="/welcome" class="auth-logo" data-discover="true">
                        <div class="auth-logo-mark"></div>
                    </a>
                    <div class="auth-workspace-badge-wrap" style="text-align: start">
                        {move || {
                            let display_name = workspace_name.get();
                            view! {
                                <Avatar
                                    class="auth-workspace-badge"
                                    name=display_name.clone()
                                    color_seed=workspace_badge_seed(&display_name)
                                    size=AvatarSize::Lg
                                    shape=AvatarShape::Square
                                />
                            }
                        }}
                    </div>
                </div>
            </div>
            <div class="auth-heading"><div class="auth-heading-inner"><div class="auth-heading-text auth-animated" data-duration="normal">{move || welcome_heading(&workspace_name.get())}</div></div></div>
            <div class="auth-form-wrap">
                <div class="auth-form-inner">
                    <form class="auth-form" on:submit=move |event| {
                        event.prevent_default();
                        submit();
                    }>
                        <div class="auth-field">
                            <div class="auth-input-wrap">
                                <input node_ref=email_input_ref class="t-input auth-input" autocomplete="email" tabindex="0"
                                    placeholder="Email" bind:value=email
                                    on:input=move |_| {
                                        if step.get() == AuthStep::Password {
                                            step.set(AuthStep::Email);
                                            password.set(String::new());
                                            password_visible.set(false);
                                            error.set(None);
                                        }
                                    }
                                />
                            </div>
                        </div>
                        {move || match step.get() {
                            AuthStep::Email => ().into_any(),
                            AuthStep::Password => view! {
                                <div class="auth-password">
                                    <div class="auth-password-field">
                                        <input
                                            class="t-input auth-input"
                                            type=move || if password_visible.get() { "text" } else { "password" }
                                            autocomplete="off"
                                            tabindex="0"
                                            aria-describedby=move || (!user_exists.get()).then_some("auth-password-hint")
                                            placeholder="Password"
                                            bind:value=password
                                        />
                                        <div class="auth-password-reveal">
                                            <div
                                                data-testid="reveal-password-button"
                                                class="auth-password-toggle"
                                                on:click=move |_| password_visible.update(|visible| *visible = !*visible)
                                            >
                                                {move || {
                                                    if password_visible.get() {
                                                        view! { <Icon name="eye-off" size=16/> }.into_any()
                                                    } else {
                                                        view! { <Icon name="eye" size=16/> }.into_any()
                                                    }
                                                }}
                                            </div>
                                        </div>
                                    </div>
                                </div>
                                {if user_exists.get() {
                                    None
                                } else {
                                    Some(view! { <p id="auth-password-hint" class="auth-password-hint">{"At least 8 characters long."}</p> })
                                }}
                            }.into_any(),
                        }}
                        {move || error.get().map(|message| view! { <div class="auth-error" role="alert">{message}</div> })}
                        <div class="auth-submit-row">
                            <button
                                class="t-button auth-submit"
                                type="submit"
                                tabindex="0"
                                disabled=move || submit_blocked.get()
                                data-disabled=move || submit_blocked.get().then_some("")
                                data-variant="solid"
                                data-color="neutral"
                                data-size="md"
                                data-full-width="true"
                                data-elevated="true"
                            >
                                <span class="t-button-content">
                                    <span class="t-button-label">
                                        {move || {
                                            if loading.get() {
                                                "Please wait...".to_string()
                                            } else {
                                                match step.get() {
                                                    AuthStep::Email => "Continue".to_string(),
                                                    AuthStep::Password => match auth_mode(user_exists.get()) {
                                                        AuthMode::SignIn => "Sign in".to_string(),
                                                        AuthMode::SignUp => "Sign up".to_string(),
                                                    },
                                                }
                                            }
                                        }}
                                    </span>
                                </span>
                            </button>
                        </div>
                    </form>
                </div>
                <Show when=move || step.get() == AuthStep::Password fallback=|| ()>
                    <button
                        type="button"
                        class="auth-forgot"
                        tabindex="0"
                        data-variant="link"
                        data-color="neutral"
                        data-size="md"
                        on:click=move |_| forgot_password()
                    >
                        <span class="t-button-content">
                            <span class="t-button-label">{"Forgot your password?"}</span>
                        </span>
                    </button>
                </Show>
            </div>
            <Show when=move || step.get() == AuthStep::Email fallback=|| ()>
                <div class="auth-footer">
                    <a href=PRIVACY_POLICY_HREF target="_blank" rel="noopener noreferrer">"Privacy Policy"</a>
                    <span>"•"</span>
                    <a href=TERMS_OF_SERVICE_HREF target="_blank" rel="noopener noreferrer">"Terms of Service"</a>
                </div>
            </Show>
            <Show when=move || notice.get().is_some() fallback=|| ()>
                <ToastViewport>
                    <Toast
                        title=notice.get().unwrap_or_default()
                        tone=ToastTone::Success
                        duration=6000
                        on_dismiss=move |_| notice.set(None)
                    />
                </ToastViewport>
            </Show>
            {crate::pages::onboarding::toast_view(pending)}
        </div>
    }
}

struct Session {
    token: String,
    workspace_id: String,
}

async fn fetch_public_workspace_name() -> Result<String, String> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            "query GetPublicWorkspaceDataByDomain($origin: String!) { getPublicWorkspaceDataByDomain(origin: $origin) { id displayName logo } }",
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("GetPublicWorkspaceDataByDomain")
                .variables(json!({ "origin": crate::app::current_origin() })),
        )
        .await
        .map_err(|error| error.to_string())?;
    public_workspace_display_name(&response)
        .ok_or_else(|| "Public workspace data did not include a display name".to_string())
}

async fn check_user(email: &str) -> Result<bool, String> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            "query CheckUserExists($email: String!) { checkUserExists(email: $email) { exists availableWorkspacesCount isEmailVerified } }",
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("CheckUserExists")
                .variables(json!({ "email": email })),
        )
        .await
        .map_err(|error| error.to_string())?;
    response["checkUserExists"]["exists"]
        .as_bool()
        .ok_or_else(|| "Unable to check account status".to_string())
}

async fn sign_up(email: &str, password: &str) -> Result<Session, String> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            "mutation SignUp($email: String!, $password: String!, $captchaToken: String!, $locale: String!, $verifyEmailRedirectPath: String!, $affiliatePartnerName: String!) { signUp(email: $email, password: $password, captchaToken: $captchaToken, locale: $locale, verifyEmailRedirectPath: $verifyEmailRedirectPath, affiliatePartnerName: $affiliatePartnerName) { tokens { accessOrWorkspaceAgnosticToken { token } } availableWorkspaces { availableWorkspacesForSignUp { id } } } }",
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("SignUp")
                .variables(json!({
                    "email": email,
                    "password": password,
                    "captchaToken": "",
                    "locale": "en",
                    "verifyEmailRedirectPath": "/verify",
                    "affiliatePartnerName": ""
                })),
        )
        .await
        .map_err(|error| error.to_string())?;
    let signed_up = &response["signUp"];
    let token = signed_up["tokens"]["accessOrWorkspaceAgnosticToken"]["token"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Sign-up response did not include an access token".to_string())?
        .to_string();
    let workspaces = &signed_up["availableWorkspaces"]["availableWorkspacesForSignUp"];
    let workspace_id = workspaces[0]["id"]
        .as_str()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Sign-up response did not include a workspace".to_string())?
        .to_string();

    Ok(Session {
        token,
        workspace_id,
    })
}

async fn send_password_reset(email: &str) -> Result<(), String> {
    BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            "mutation EmailPasswordResetLink($email: String!) { emailPasswordResetLink(email: $email) { success } }",
            RequestOptions::new(Endpoint::Metadata)
                .operation_name("EmailPasswordResetLink")
                .variables(json!({ "email": email })),
        )
        .await
        .map(|_| ())
        .map_err(|error| error.to_string())
}

async fn sign_in(email: &str, password: &str) -> Result<Session, String> {
    let base_url = server_url();
    let client = BrowserGraphQLClient::new();
    let email_json = serde_json::to_string(email).map_err(|error| error.to_string())?;
    let password_json = serde_json::to_string(password).map_err(|error| error.to_string())?;
    let query = format!(
        "mutation signIn {{ signIn(email: {email_json}, password: {password_json}) {{ availableWorkspaces {{ availableWorkspacesForSignIn {{ id loginToken }} }} }} }}"
    );
    let response = client
        .execute_data(
            &base_url,
            &query,
            RequestOptions::new(Endpoint::Metadata).operation_name("signIn"),
        )
        .await
        .map_err(|error| error.to_string())?;
    let workspace = &response["signIn"]["availableWorkspaces"]["availableWorkspacesForSignIn"][0];
    let workspace_id = workspace["id"].as_str().unwrap_or_default().to_string();
    let login_token = workspace["loginToken"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let origin = web_sys::window()
        .and_then(|window| window.location().origin().ok())
        .unwrap_or_else(|| base_url.clone());
    let exchange = format!(
        "mutation ex {{ getAuthTokensFromLoginToken(loginToken: {}, origin: {}) {{ tokens {{ accessOrWorkspaceAgnosticToken {{ token }} }} }} }}",
        serde_json::to_string(&login_token).map_err(|error| error.to_string())?,
        serde_json::to_string(&origin).map_err(|error| error.to_string())?
    );
    let exchanged = client
        .execute_data(
            &base_url,
            &exchange,
            RequestOptions::new(Endpoint::Metadata).operation_name("ex"),
        )
        .await
        .map_err(|error| error.to_string())?;
    let token = exchanged["getAuthTokensFromLoginToken"]["tokens"]
        ["accessOrWorkspaceAgnosticToken"]["token"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    if token.is_empty() || workspace_id.is_empty() {
        return Err(String::from("Unable to sign in to this workspace"));
    }
    Ok(Session {
        token,
        workspace_id,
    })
}

pub(crate) async fn fetch_current_user(token: &str) -> Result<serde_json::Value, String> {
    match current_user_request(token).await {
        Ok(response) => current_user_from_response(&response),
        Err(error) => Err(error.to_string()),
    }
}

pub(crate) async fn fetch_current_user_for(
    auth: &AuthState,
    token: &str,
) -> Result<serde_json::Value, String> {
    match current_user_request(token).await {
        Ok(response) => current_user_from_response(&response),
        Err(error) => {
            if error.action() == Some(ErrorAction::ReAuthenticate) {
                auth.sign_out();
            }

            Err(error.to_string())
        }
    }
}

async fn current_user_request(token: &str) -> Result<serde_json::Value, ClientError> {
    let response = BrowserGraphQLClient::new()
        .execute_data(
            &server_url(),
            "query { currentUser { id email firstName lastName isEmailVerified locale userVars workspaceMember { id name { firstName lastName } userEmail colorScheme uiScale openRecordIn avatarUrl locale calendarStartDay timeZone dateFormat timeFormat numberFormat roles { id label } userId userWorkspaceId } currentUserWorkspace { id permissionFlags objectRecordsPermissions { objectMetadataId canCreateAllRecords canUpdateAllRecords canDestroyAllRecords uneditableFields rowLevelRecordsPermissions { canCreateRecords canUpdateRecords canDestroyRecords uneditableFields } } } } }",
            RequestOptions::new(Endpoint::Metadata).bearer_token(token),
        )
        .await?;

    Ok(response)
}

pub(crate) fn current_user_from_response(
    response: &serde_json::Value,
) -> Result<serde_json::Value, String> {
    let user = response
        .get("currentUser")
        .filter(|user| user.is_object())
        .cloned()
        .ok_or_else(|| "Current user was not returned".to_string())?;

    apply_workspace_member_timezone(&user);

    Ok(user)
}

pub(crate) fn apply_workspace_member_timezone(user: &serde_json::Value) {
    if let Some(member) = user
        .get("workspaceMember")
        .filter(|member| member.is_object())
    {
        set_user_timezone(member.get("timeZone").and_then(|zone| zone.as_str()));
    }
}

fn is_valid_email(email: &str) -> bool {
    let trimmed = email.trim();
    !trimmed.is_empty()
        && trimmed.contains('@')
        && !trimmed.starts_with('@')
        && !trimmed.ends_with('@')
        && !trimmed.contains(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::apply_workspace_member_timezone;
    use super::auth_mode;
    use super::current_user_from_response;
    use super::is_valid_email;
    use super::public_workspace_display_name;
    use super::welcome_heading;
    use super::workspace_badge_seed;
    use super::AuthMode;
    use super::FALLBACK_WORKSPACE_NAME;
    use super::PRIVACY_POLICY_HREF;
    use super::TERMS_OF_SERVICE_HREF;
    use front_ui::components::avatar::string_to_theme_color_p3;
    use front_ui::tokens::Scheme;

    #[test]
    fn account_status_selects_the_matching_auth_action() {
        assert_eq!(auth_mode(true), AuthMode::SignIn);
        assert_eq!(auth_mode(false), AuthMode::SignUp);
    }

    #[test]
    fn the_blocked_submit_marks_its_state_on_the_element() {
        let product = {
            let source = include_str!("auth.rs");
            &source[..source.find("#[cfg(test)]").expect("test module boundary")]
        };
        assert_eq!(
            product
                .matches("let submit_blocked = Signal::derive(")
                .count(),
            1,
            "one derived condition owns the incomplete-form state"
        );
        assert_eq!(
            product.matches("=move || submit_blocked.get()").count(),
            2,
            "the property binding and the data-disabled binding both read the derived signal"
        );
        assert_eq!(
            product
                .matches("data-disabled=move || submit_blocked.get().then_some(\"\")")
                .count(),
            1,
            "the attribute is written empty while blocked and removed once the form is complete"
        );
    }

    #[test]
    fn the_email_input_reflects_the_typed_value_onto_its_attribute() {
        let product = {
            let source = include_str!("auth.rs");
            &source[..source.find("#[cfg(test)]").expect("test module boundary")]
        };
        assert_eq!(
            product.matches("node.set_attribute(\"value\", &value)").count(),
            1,
            "the attribute is rewritten on every change, the way the reference's controlled input does"
        );
        assert_eq!(
            product.matches("let value = email.get();").count(),
            1,
            "the writer tracks the email signal rather than reading it once"
        );
        assert!(
            !product.contains("value=\"\""),
            "no mount-time empty value attribute is left on the email input"
        );
    }

    #[test]
    fn the_account_status_probe_reads_the_metadata_plane_and_labels_its_own_operation() {
        let product = {
            let source = include_str!("auth.rs");
            &source[..source.find("#[cfg(test)]").expect("test module boundary")]
        };
        assert!(
            !product.contains("\"/auth/check-user\""),
            "the account status probe must not stay on the REST transport"
        );
        assert_eq!(
            product.matches("query CheckUserExists").count(),
            1,
            "the document declares exactly one operation named CheckUserExists"
        );
        assert_eq!(
            product
                .matches(".operation_name(\"CheckUserExists\")")
                .count(),
            1,
            "the label sent matches the operation the document declares"
        );
        assert_eq!(
            product
                .matches("response[\"checkUserExists\"][\"exists\"]")
                .count(),
            1,
            "the accessor reads the field the root answers under data"
        );
    }

    #[test]
    fn the_password_reset_link_requests_the_metadata_root_with_its_own_label() {
        let product = {
            let source = include_str!("auth.rs");
            &source[..source.find("#[cfg(test)]").expect("test module boundary")]
        };
        assert!(
            !product.contains("\"/auth/email-password-reset-link\""),
            "the reset-link call must not stay on the REST transport"
        );
        assert_eq!(
            product.matches("mutation EmailPasswordResetLink(").count(),
            1,
            "the document declares exactly one operation named EmailPasswordResetLink"
        );
        assert_eq!(
            product
                .matches(".operation_name(\"EmailPasswordResetLink\")")
                .count(),
            1,
            "the label sent matches the operation the document declares"
        );
        assert_eq!(
            product
                .matches("emailPasswordResetLink(email: $email)")
                .count(),
            1,
            "the accessor reads the field the root answers under data"
        );
    }

    #[test]
    fn the_sign_up_call_requests_the_metadata_root_with_its_own_label() {
        let product = {
            let source = include_str!("auth.rs");
            &source[..source.find("#[cfg(test)]").expect("test module boundary")]
        };
        assert!(
            !product.contains("\"/auth/sign-up\""),
            "the sign-up call must not stay on the REST transport"
        );
        assert_eq!(
            product.matches("mutation SignUp(").count(),
            1,
            "the document declares exactly one operation named SignUp"
        );
        assert_eq!(
            product.matches(".operation_name(\"SignUp\")").count(),
            1,
            "the label sent matches the operation the document declares"
        );
        for argument in [
            "email: $email",
            "password: $password",
            "captchaToken: $captchaToken",
            "locale: $locale",
            "verifyEmailRedirectPath: $verifyEmailRedirectPath",
            "affiliatePartnerName: $affiliatePartnerName",
        ] {
            assert!(
                product.contains(argument),
                "the root is not called with {argument}, one of the six arguments the reference \
                 declares non-null on Mutation.signUp \
                 (rust/parity/auth-transport-2/reference-auth-mutation-contracts.md)"
            );
        }
        assert_eq!(
            product
                .matches(
                    "mutation SignUp($email: String!, $password: String!, $captchaToken: String!, $locale: String!, $verifyEmailRedirectPath: String!, $affiliatePartnerName: String!)"
                )
                .count(),
            1,
            "the operation declares all six variables as non-null, which is what lets the same \
             document run against the reference"
        );
        for supplied in [
            "\"captchaToken\": \"\"",
            "\"verifyEmailRedirectPath\": \"/verify\"",
            "\"affiliatePartnerName\": \"\"",
        ] {
            assert!(
                product.contains(supplied),
                "the variables omit {supplied}, so the request would answer the required-argument \
                 refusal instead of signing the account up"
            );
        }
        assert_eq!(
            product
                .matches("signed_up[\"tokens\"][\"accessOrWorkspaceAgnosticToken\"][\"token\"]")
                .count(),
            1,
            "the accessor reads the token field the node answers under data"
        );
        assert_eq!(
            product.matches("workspaces[0][\"id\"]").count(),
            1,
            "the accessor reads the workspace the node answers under data"
        );
        assert_eq!(
            product.matches("availableWorkspacesForSignUp").count(),
            2,
            "the document selects the sign-up workspace list and the accessor reads that one key"
        );
    }

    #[test]
    fn current_user_is_unwrapped_from_the_graphql_data_envelope() {
        let user = current_user_from_response(&serde_json::json!({
            "currentUser": {"id": "user-1", "firstName": "Ada", "email": "ada@example.com"}
        }))
        .expect("current user");
        assert_eq!(user["firstName"], "Ada");
        assert!(current_user_from_response(&serde_json::json!({"currentUser": null})).is_err());
    }

    #[test]
    fn the_current_user_member_zone_reaches_the_formatter() {
        apply_workspace_member_timezone(&serde_json::json!({
            "workspaceMember": {"id": "member-1", "timeZone": "Asia/Tokyo"}
        }));
        assert_eq!(
            front_core::date_format::user_timezone().as_deref(),
            Some("Asia/Tokyo")
        );
    }

    #[test]
    fn the_current_user_fetch_applies_the_member_zone() {
        let user = current_user_from_response(&serde_json::json!({
            "currentUser": {"id": "user-1", "workspaceMember": {"id": "member-1", "timeZone": "Asia/Saigon"}}
        }))
        .expect("current user");
        assert_eq!(user["workspaceMember"]["timeZone"], "Asia/Saigon");
        assert_eq!(
            front_core::date_format::user_timezone().as_deref(),
            Some("Asia/Saigon")
        );
    }

    #[test]
    fn a_system_member_zone_leaves_the_browser_zone_in_charge() {
        apply_workspace_member_timezone(&serde_json::json!({
            "workspaceMember": {"id": "member-1", "timeZone": "America/Los_Angeles"}
        }));
        apply_workspace_member_timezone(&serde_json::json!({
            "workspaceMember": {"id": "member-1", "timeZone": "system"}
        }));
        assert_eq!(front_core::date_format::user_timezone(), None);
        assert_eq!(
            front_core::date_format::GridTimezone::viewer(),
            front_core::date_format::GridTimezone::OffsetMinutes(0)
        );
    }

    #[test]
    fn an_empty_member_zone_behaves_like_system() {
        apply_workspace_member_timezone(&serde_json::json!({
            "workspaceMember": {"id": "member-1", "timeZone": "Europe/Paris"}
        }));
        apply_workspace_member_timezone(&serde_json::json!({
            "workspaceMember": {"id": "member-1", "timeZone": ""}
        }));
        assert_eq!(front_core::date_format::user_timezone(), None);
    }

    #[test]
    fn a_user_without_a_member_record_keeps_the_resolved_zone() {
        apply_workspace_member_timezone(&serde_json::json!({
            "workspaceMember": {"id": "member-1", "timeZone": "Asia/Tokyo"}
        }));
        apply_workspace_member_timezone(
            &serde_json::json!({"id": "user-1", "email": "ada@example.com"}),
        );
        assert_eq!(
            front_core::date_format::user_timezone().as_deref(),
            Some("Asia/Tokyo")
        );
        apply_workspace_member_timezone(
            &serde_json::json!({"id": "user-1", "workspaceMember": null}),
        );
        assert_eq!(
            front_core::date_format::user_timezone().as_deref(),
            Some("Asia/Tokyo")
        );
    }

    #[test]
    fn email_validation_matches_the_auth_service() {
        assert!(is_valid_email("person@example.com"));
        assert!(is_valid_email(" person@example.com "));
        assert!(!is_valid_email("bad-email"));
        assert!(!is_valid_email("@example.com"));
        assert!(!is_valid_email("person@"));
        assert!(!is_valid_email("person @example.com"));
    }

    #[test]
    fn badge_color_seed_is_the_workspace_initial_like_upstream() {
        assert_eq!(workspace_badge_seed("My Workspace"), "M".to_string());
        assert_eq!(workspace_badge_seed("Nudge"), "N".to_string());
        assert_eq!(workspace_badge_seed("  nudge "), "N".to_string());
        assert_eq!(workspace_badge_seed(""), String::new());
        assert_eq!(
            string_to_theme_color_p3(&workspace_badge_seed("My Workspace"), 12, Scheme::Light),
            Some(" color(display-p3 0.352 0.111 0.221)"),
        );
        assert_eq!(
            string_to_theme_color_p3(&workspace_badge_seed("My Workspace"), 4, Scheme::Light),
            Some(" color(display-p3 0.975 0.866 0.904)"),
        );
        assert_eq!(
            string_to_theme_color_p3(&workspace_badge_seed("Nudge"), 4, Scheme::Light),
            Some(" color(display-p3 0.996 0.868 0.835)"),
        );
        assert_ne!(
            string_to_theme_color_p3("Nudge", 4, Scheme::Light),
            string_to_theme_color_p3(&workspace_badge_seed("Nudge"), 4, Scheme::Light),
        );
    }

    #[test]
    fn welcome_heading_names_the_workspace_from_public_data() {
        assert_eq!(
            welcome_heading("My Workspace"),
            "Welcome, My Workspace.".to_string()
        );
        assert_eq!(
            welcome_heading(FALLBACK_WORKSPACE_NAME),
            "Welcome, Nudge.".to_string()
        );
        let fetched = public_workspace_display_name(&serde_json::json!({
            "getPublicWorkspaceDataByDomain": {
                "id": "workspace-1",
                "displayName": "  My Workspace  ",
                "logo": ""
            }
        }))
        .expect("public display name");
        assert_eq!(fetched, "My Workspace");
        assert_eq!(
            workspace_badge_seed(&fetched),
            workspace_badge_seed("My Workspace")
        );
        assert!(public_workspace_display_name(&serde_json::json!({
            "getPublicWorkspaceDataByDomain": {"displayName": "   "}
        }))
        .is_none());
        assert!(public_workspace_display_name(&serde_json::json!({})).is_none());
    }

    #[test]
    fn footer_legal_links_are_absolute_targets_not_app_routes() {
        assert_eq!(PRIVACY_POLICY_HREF, "https://twenty.com/privacy-policy");
        assert_eq!(TERMS_OF_SERVICE_HREF, "https://twenty.com/terms");
        assert!(!PRIVACY_POLICY_HREF.starts_with('/'));
        assert!(!TERMS_OF_SERVICE_HREF.starts_with('/'));
    }
}
