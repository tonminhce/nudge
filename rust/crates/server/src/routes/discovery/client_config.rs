use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hkdf::Hkdf;
use nudge_core::Config;
use nudge_core::NodeEnv;
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::SecretKey;
use serde_json::json;
use serde_json::Map;
use serde_json::Value;
use sha2::Sha256;

use super::env_flag_or;
use super::env_number;
use super::env_optional;
use super::json_response;
use super::APP_VERSION;
use crate::auth::sso::config::is_email_verification_required;
use crate::auth::sso::config::is_google_auth_enabled;
use crate::auth::sso::config::is_microsoft_auth_enabled;
use crate::auth::sso::config::is_multiworkspace_enabled;
use crate::state::AppState;

const INTERNAL_CREDITS_PER_DISPLAY_CREDIT: i64 = 1_000_000;
const INSTANCE_HMAC_INFO_PREFIX: &str = "twenty:hmac:v1:";
const WEB_PUSH_VAPID_PURPOSE_PREFIX: &str = "web-push-vapid:";
const INSTANCE_HMAC_DERIVED_KEY_BYTES: usize = 32;

fn primary_encryption_key(config: &Config) -> &str {
    config
        .encryption_key
        .as_deref()
        .filter(|key| !key.is_empty())
        .unwrap_or(&config.app_secret)
}

fn server_origin(config: &Config) -> Option<String> {
    url::Url::parse(&config.server_url)
        .ok()
        .map(|parsed| parsed.origin().ascii_serialization())
        .filter(|origin| origin != "null")
}

fn derive_web_push_vapid_public_key(raw_key: &str, server_origin: &str) -> Option<String> {
    let info = format!("{INSTANCE_HMAC_INFO_PREFIX}{WEB_PUSH_VAPID_PURPOSE_PREFIX}{server_origin}");
    let mut derived = [0u8; INSTANCE_HMAC_DERIVED_KEY_BYTES];

    Hkdf::<Sha256>::new(
        Some(&[0u8; INSTANCE_HMAC_DERIVED_KEY_BYTES]),
        raw_key.as_bytes(),
    )
    .expand(info.as_bytes(), &mut derived)
    .ok()?;

    let secret_key = SecretKey::from_slice(&derived).ok()?;
    let point = secret_key.public_key().to_uncompressed_point();

    Some(URL_SAFE_NO_PAD.encode(&point[..]))
}

fn web_push_vapid_public_key(config: &Config) -> Option<String> {
    derive_web_push_vapid_public_key(primary_encryption_key(config), &server_origin(config)?)
}

fn display_credits(internal_credits: i64) -> Value {
    let displayed = internal_credits as f64 / INTERNAL_CREDITS_PER_DISPLAY_CREDIT as f64;
    if displayed.fract() == 0.0 {
        json!(displayed as i64)
    } else {
        json!(displayed)
    }
}

fn defined_object(entries: Vec<(&'static str, Option<Value>)>) -> Value {
    let mut document = Map::new();
    for (key, value) in entries {
        if let Some(value) = value {
            document.insert(key.to_string(), value);
        }
    }
    Value::Object(document)
}

fn hostname_of(url: &str) -> String {
    let without_scheme = url.split_once("://").map(|rest| rest.1).unwrap_or(url);
    let host = without_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or(without_scheme);
    host.rsplit_once('@')
        .map(|rest| rest.1)
        .unwrap_or(host)
        .split(':')
        .next()
        .unwrap_or(host)
        .to_string()
}

fn public_feature_flags() -> Value {
    json!([
        {
            "key": "IS_AI_CHAT_INBOX_ENABLED",
            "metadata": {
                "label": "Inbox",
                "description": "Share AI chat threads with teammates and triage them from a shared inbox",
                "icon": "IconInbox",
            },
        },
        {
            "key": "IS_REST_METADATA_API_NEW_FORMAT_DIRECT",
            "metadata": {
                "label": "New REST Metadata API Format",
                "description": "Return objects and fields from /rest/metadata without the legacy data.objects / data.fields wrapper. The legacy format will be discontinued on November 15, 2026.",
                "icon": "IconApi",
            },
        },
    ])
}

fn book_call_min_employee_count() -> Option<i64> {
    env_optional("CALENDAR_BOOKING_PAGE_ID")?;
    let count = env_number::<i64>("ONBOARDING_BOOK_CALL_MIN_EMPLOYEE_COUNT", 0);
    (count > 0).then_some(count)
}

fn is_book_call_onboarding_step_enabled() -> bool {
    book_call_min_employee_count().is_some()
}

fn is_company_enrichment_enabled() -> bool {
    let has_consumer = env_flag_or("IS_ONBOARDING_AI_CHAT_ENABLED", false)
        || is_book_call_onboarding_step_enabled();
    has_consumer && env_optional("PEOPLE_DATA_LABS_API_KEY").is_some()
}

pub(crate) fn client_config_document(state: &AppState) -> Value {
    let app_version = env_optional("APP_VERSION").unwrap_or_else(|| APP_VERSION.to_string());
    let server_url = state.config.server_url.trim_end_matches('/');
    let is_billing_enabled = env_flag_or("IS_BILLING_ENABLED", false);
    let support_driver = env_optional("SUPPORT_DRIVER");
    let captcha_provider = env_optional("CAPTCHA_DRIVER");
    let calendar_booking_page_id = env_optional("CALENDAR_BOOKING_PAGE_ID");

    let billing = defined_object(vec![
        ("isBillingEnabled", Some(json!(is_billing_enabled))),
        (
            "billingUrl",
            env_optional("BILLING_PLAN_REQUIRED_LINK").map(|value| json!(value)),
        ),
        (
            "stripePublishableKey",
            env_optional("BILLING_STRIPE_PUBLISHABLE_KEY").map(|value| json!(value)),
        ),
        (
            "trialPeriods",
            Some(json!([
                {
                    "duration": env_number::<i64>(
                        "BILLING_FREE_TRIAL_WITH_CREDIT_CARD_DURATION_IN_DAYS",
                        30,
                    ),
                    "isCreditCardRequired": true,
                },
                {
                    "duration": env_number::<i64>(
                        "BILLING_FREE_TRIAL_WITHOUT_CREDIT_CARD_DURATION_IN_DAYS",
                        7,
                    ),
                    "isCreditCardRequired": false,
                },
            ])),
        ),
    ]);

    let auth_providers = json!({
        "google": is_google_auth_enabled(),
        "magicLink": false,
        "password": env_flag_or("AUTH_PASSWORD_ENABLED", true),
        "microsoft": is_microsoft_auth_enabled(),
        "sso": [],
    });

    let support = defined_object(vec![
        (
            "supportDriver",
            Some(json!(support_driver.unwrap_or_else(|| "NONE".to_string()))),
        ),
        (
            "supportFrontChatId",
            env_optional("SUPPORT_FRONT_CHAT_ID").map(|value| json!(value)),
        ),
    ]);

    let sentry = defined_object(vec![
        (
            "environment",
            env_optional("SENTRY_ENVIRONMENT").map(|value| json!(value)),
        ),
        ("release", Some(json!(app_version.clone()))),
        (
            "dsn",
            env_optional("SENTRY_FRONT_DSN").map(|value| json!(value)),
        ),
        (
            "tracesSampleRate",
            Some(json!(env_number::<f64>(
                "SENTRY_FRONT_TRACES_SAMPLE_RATE",
                0.1,
            ))),
        ),
    ]);

    let captcha = defined_object(vec![
        ("provider", captcha_provider.map(|value| json!(value))),
        (
            "siteKey",
            env_optional("CAPTCHA_SITE_KEY").map(|value| json!(value)),
        ),
    ]);

    let onboarding = if is_billing_enabled {
        let without_card = env_number::<i64>(
            "BILLING_FREE_WORKFLOW_CREDITS_FOR_TRIAL_PERIOD_WITHOUT_CREDIT_CARD",
            500_000,
        );
        let with_card = env_number::<i64>(
            "BILLING_FREE_WORKFLOW_CREDITS_FOR_TRIAL_PERIOD_WITH_CREDIT_CARD",
            2_500_000,
        );
        defined_object(vec![
            (
                "importContactsCreditsReward",
                Some(display_credits(env_number(
                    "ONBOARDING_IMPORT_CONTACTS_CREDITS_REWARD",
                    1_000_000,
                ))),
            ),
            (
                "inviteTeamCreditsRewardPerUser",
                Some(display_credits(env_number(
                    "ONBOARDING_INVITE_TEAM_CREDITS_REWARD_PER_USER",
                    500_000,
                ))),
            ),
            (
                "createProfileCreditsReward",
                Some(display_credits(without_card)),
            ),
            (
                "upgradeCreditsReward",
                Some(display_credits((with_card - without_card).max(0))),
            ),
            (
                "inviteTeamMaxInvites",
                Some(json!(env_number::<i64>(
                    "ONBOARDING_INVITE_TEAM_MAX_INVITES",
                    5,
                ))),
            ),
        ])
    } else {
        Value::Null
    };

    let can_manage_feature_flags = matches!(state.config.node_env, NodeEnv::Development)
        || is_billing_enabled
        || env_flag_or("IS_FEATURE_FLAG_MANAGEMENT_ENABLED", false);

    defined_object(vec![
        ("appVersion", Some(json!(app_version))),
        ("billing", Some(billing)),
        ("aiModels", Some(json!([]))),
        ("aiEvaluationModels", Some(json!([]))),
        ("aiModelTiers", Some(json!([]))),
        ("authProviders", Some(auth_providers)),
        (
            "signInPrefilled",
            Some(json!(env_flag_or("SIGN_IN_PREFILLED", false))),
        ),
        (
            "isMultiWorkspaceEnabled",
            Some(json!(is_multiworkspace_enabled())),
        ),
        (
            "isEmailVerificationRequired",
            Some(json!(is_email_verification_required())),
        ),
        (
            "defaultSubdomain",
            Some(json!(
                env_optional("DEFAULT_SUBDOMAIN").unwrap_or_else(|| "app".to_string())
            )),
        ),
        (
            "frontDomain",
            Some(json!(hostname_of(&state.config.frontend_url))),
        ),
        ("serverUrl", Some(json!(server_url))),
        (
            "publicFunctionDomain",
            Some(
                env_optional("PUBLIC_DOMAIN_URL")
                    .map(|value| json!(hostname_of(&value)))
                    .unwrap_or(Value::Null),
            ),
        ),
        ("support", Some(support)),
        ("sentry", Some(sentry)),
        ("captcha", Some(captcha)),
        (
            "api",
            Some(json!({
                "mutationMaximumAffectedRecords": env_number::<i64>(
                    "MUTATION_MAXIMUM_AFFECTED_RECORDS",
                    100,
                ),
            })),
        ),
        ("onboarding", Some(onboarding)),
        (
            "isAttachmentPreviewEnabled",
            Some(json!(env_flag_or("IS_ATTACHMENT_PREVIEW_ENABLED", true))),
        ),
        (
            "analyticsEnabled",
            Some(json!(env_flag_or("ANALYTICS_ENABLED", false))),
        ),
        (
            "canManageFeatureFlags",
            Some(json!(can_manage_feature_flags)),
        ),
        ("publicFeatureFlags", Some(public_feature_flags())),
        ("isCookieSessionEnabled", Some(json!(true))),
        (
            "isMicrosoftMessagingEnabled",
            Some(json!(env_flag_or(
                "MESSAGING_PROVIDER_MICROSOFT_ENABLED",
                false
            ))),
        ),
        (
            "isMicrosoftCalendarEnabled",
            Some(json!(env_flag_or(
                "CALENDAR_PROVIDER_MICROSOFT_ENABLED",
                false
            ))),
        ),
        (
            "isGoogleMessagingEnabled",
            Some(json!(env_flag_or(
                "MESSAGING_PROVIDER_GMAIL_ENABLED",
                false
            ))),
        ),
        (
            "isGoogleCalendarEnabled",
            Some(json!(env_flag_or(
                "CALENDAR_PROVIDER_GOOGLE_ENABLED",
                false
            ))),
        ),
        (
            "isConfigVariablesInDbEnabled",
            Some(json!(env_flag_or(
                "IS_CONFIG_VARIABLES_IN_DB_ENABLED",
                true
            ))),
        ),
        (
            "isImapSmtpCaldavEnabled",
            Some(json!(env_flag_or("IS_IMAP_SMTP_CALDAV_ENABLED", true))),
        ),
        (
            "isEmailingDomainInDemoMode",
            Some(json!(
                env_optional("EMAILING_DOMAIN_DRIVER").as_deref() == Some("LOG")
            )),
        ),
        (
            "allowRequestsToTwentyIcons",
            Some(json!(state.config.allow_requests_to_twenty_icons)),
        ),
        (
            "calendarBookingPageId",
            calendar_booking_page_id
                .filter(|value| !value.is_empty())
                .map(|value| json!(value)),
        ),
        (
            "isBookCallOnboardingStepEnabled",
            Some(json!(is_book_call_onboarding_step_enabled())),
        ),
        (
            "isCompanyEnrichmentEnabled",
            Some(json!(is_company_enrichment_enabled())),
        ),
        (
            "isCloudflareIntegrationEnabled",
            Some(json!(
                env_optional("CLOUDFLARE_API_KEY").is_some()
                    && env_optional("CLOUDFLARE_ZONE_ID").is_some()
            )),
        ),
        (
            "isClickHouseConfigured",
            Some(json!(env_optional("CLICKHOUSE_URL").is_some())),
        ),
        (
            "isWorkspaceSchemaDDLLocked",
            Some(json!(state.config.workspace_schema_ddl_locked)),
        ),
        (
            "isOnboardingAiChatEnabled",
            Some(json!(env_flag_or("IS_ONBOARDING_AI_CHAT_ENABLED", false))),
        ),
        (
            "enterpriseInstanceType",
            Some(json!(env_optional("ENTERPRISE_INSTANCE_TYPE")
                .unwrap_or_else(|| "production".to_string()))),
        ),
        (
            "webPushVapidPublicKey",
            web_push_vapid_public_key(&state.config).map(|key| json!(key)),
        ),
    ])
}

pub(crate) async fn client_config(State(state): State<AppState>) -> Response {
    json_response(StatusCode::OK, &client_config_document(&state))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORIGIN: &str = "http://127.0.0.1:3000";

    #[test]
    fn vapid_public_key_matches_the_node_derivation_vectors() {
        assert_eq!(
            derive_web_push_vapid_public_key("parity-test-app-secret", ORIGIN).as_deref(),
            Some("BKClrtITdwRsRuwYsqCf8sihSgrvTIOgi1jN2zhSE_HC9HxuVZjNUuiDakjE58CoiRtVHhD84GK6MG0BWCePlGs")
        );
        assert_eq!(
            derive_web_push_vapid_public_key("another-secret", ORIGIN).as_deref(),
            Some("BOCeFOX5rIDQfS4Pb7DPm7j5Nv9ps5kqe7jCdX-pLtr684iLKepQGTRKZ1H8D2jZ1CCov5NkiABMsYIAg8d-XhA")
        );
        assert_eq!(
            derive_web_push_vapid_public_key(
                "parity-test-app-secret",
                "http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3000",
            )
            .as_deref(),
            Some("BP-Bggc2K9FwrGdtt34CNj_bse-E9rCnm2uEgvVxlxZnl6-lLAZCqypj75gigPvzGKM2TvJRZdUq9AhgnbpBlvo")
        );
    }

    #[test]
    fn vapid_public_key_is_an_uncompressed_p256_point_in_base64url() {
        let key = derive_web_push_vapid_public_key("parity-test-app-secret", ORIGIN).unwrap();
        assert_eq!(key.len(), 87);
        let bytes = URL_SAFE_NO_PAD.decode(&key).unwrap();
        assert_eq!(bytes.len(), 65);
        assert_eq!(bytes[0], 0x04);
    }

    #[test]
    fn vapid_public_key_replays_and_tracks_key_and_origin() {
        let first = derive_web_push_vapid_public_key("parity-test-app-secret", ORIGIN).unwrap();
        let replay = derive_web_push_vapid_public_key("parity-test-app-secret", ORIGIN).unwrap();
        let other_secret = derive_web_push_vapid_public_key("another-secret", ORIGIN).unwrap();
        let other_origin =
            derive_web_push_vapid_public_key("parity-test-app-secret", "http://127.0.0.1:3001")
                .unwrap();
        assert_eq!(first, replay);
        assert_ne!(first, other_secret);
        assert_ne!(first, other_origin);
    }

    #[test]
    fn vapid_hkdf_binding_matches_upstream_constants() {
        assert_eq!(INSTANCE_HMAC_INFO_PREFIX, "twenty:hmac:v1:");
        assert_eq!(WEB_PUSH_VAPID_PURPOSE_PREFIX, "web-push-vapid:");
        assert_eq!(INSTANCE_HMAC_DERIVED_KEY_BYTES, 32);
    }
}
