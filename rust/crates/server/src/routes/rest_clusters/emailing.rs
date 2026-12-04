use aes_gcm::aead::Aead;
use aes_gcm::aead::Payload;
use aes_gcm::Aes256Gcm;
use aes_gcm::KeyInit;
use aes_gcm::Nonce;
use axum::body::Bytes;
use axum::extract::ConnectInfo;
use axum::extract::OriginalUri;
use axum::extract::Path;
use axum::extract::Query;
use axum::extract::State;
use axum::http::header::CACHE_CONTROL;
use axum::http::header::CONTENT_LENGTH;
use axum::http::header::CONTENT_TYPE;
use axum::http::header::LOCATION;
use axum::http::header::USER_AGENT;
use axum::http::header::VARY;
use axum::http::HeaderMap;
use axum::http::HeaderValue;
use axum::http::Method;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::response::Response;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::engine::general_purpose::STANDARD_NO_PAD;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::DateTime;
use chrono::Utc;
use serde::Deserialize;
use serde_json::Value;
use sqlx::PgPool;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::time::Duration;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;
use uuid::Uuid;

use super::escape_html;
use super::recipient_error_page;
use super::recipient_page;
use super::recipient_response;
use super::HTML_UTF8;
use super::NO_STORE;
use super::REFERRER_POLICY;
use crate::auth::crypto::derive_gcm_key;
use crate::auth::crypto::encryption_key_id;
use crate::file::FileUrlSigner;
use crate::routes::discovery::gate;
use crate::routes::discovery::nest_not_found;
use crate::routes::discovery::VARY_ORIGIN;
use crate::state::AppState;
use crate::throttler::bucket_configs_json;
use crate::throttler::throttled_cache_key;
use crate::throttler::try_consume_token_buckets;
use crate::throttler::TokenBucketConfig;

const CAMPAIGN_TRACKING_TOKEN_SEPARATOR: char = '.';
const OPEN_PIXEL_BASE64: &str = "R0lGODlhAQABAIAAAAAAAP///yH5BAEAAAAALAAAAAABAAEAAAIBRAA7";
const OPEN_PIXEL_CACHE_CONTROL: &str = "no-store, no-cache, must-revalidate, private";
const NO_REFERRER: &str = "no-referrer";
const ENVELOPE_PREFIX: &str = "enc:v2:";
const ENVELOPE_NONCE_BYTES: usize = 12;
const ENVELOPE_TAG_BYTES: usize = 16;
const ACTIVITY_UNCLASSIFIED: &str = "UNCLASSIFIED";
const ACTIVITY_SUSPECTED_AUTOMATION: &str = "SUSPECTED_AUTOMATION";
const ACTIVITY_PRIVACY_PROXY: &str = "PRIVACY_PROXY";
const AUTOMATION_USER_AGENTS: [&str; 26] = [
    "mimecast",
    "proofpoint",
    "barracuda",
    "symantec",
    "norton",
    "slackbot",
    "slack-imgproxy",
    "twitterbot",
    "facebookexternalhit",
    "linkedinbot",
    "whatsapp",
    "discordbot",
    "telegrambot",
    "applebot",
    "curl",
    "wget",
    "python-requests",
    "go-http-client",
    "okhttp",
    "headlesschrome",
    "phantomjs",
    "java/",
    "bot",
    "crawler",
    "spider",
    "scanner",
];
const AUTOMATION_EDGE_VERSION: &str = "Edge/12.246";
const SCANNER_PREFETCH_WINDOW_MS: i64 = 10_000;
const ENGAGEMENT_RELEASE_BUDGET_MS: u64 = 100;
const ENGAGEMENT_RATE_WINDOW_MS: u64 = 60_000;
const ENGAGEMENT_RATE_LIMIT_PER_LINK: u64 = 60;
const ENGAGEMENT_RATE_LIMIT_PER_REQUESTER: u64 = 600;
const UNSUBSCRIBE_TOKEN_MAX_LENGTH: usize = 1024;
const UNSUBSCRIBE_TOKEN_MAX_AGE_MS: i64 = 730 * 24 * 60 * 60 * 1000;
const RESUBSCRIBE_MAX_AGE_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const UNSUBSCRIBE_RATE_WINDOW_MS: u64 = 60_000;
const UNSUBSCRIBE_RATE_LIMIT: u64 = 120;
const UNSUBSCRIBE_SUPPRESSION_INSERT_ATTEMPTS: u64 = 2;
const UPDATE_PREFERENCES_PATH: &str = "/emailing/unsubscribe/preferences";
const UNSUBSCRIBE_ALL_PATH: &str = "/emailing/unsubscribe/all";
const REASON_UNSUBSCRIBE: &str = "UNSUBSCRIBE";
const REASON_TRACKING: &str = "TRACKING";
const SOURCE_SYSTEM: &str = "SYSTEM";
const PREVIEW_MESSAGE: &str = "This is a preview — no changes were saved.";
const PREFERENCES_PAGE_STYLE: &str = "body{font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;background:#fafafa;margin:0;padding:48px 16px;color:#1a1a1a}.card{max-width:420px;margin:0 auto;background:#fff;border:1px solid #ededed;border-radius:16px;padding:40px 32px;text-align:left}.sender{display:flex;align-items:center;gap:8px;margin:0 0 16px;font-weight:600}.logo{width:24px;height:24px;border-radius:4px;object-fit:cover}h1{font-size:28px;font-weight:700;margin:0 0 8px}.subtitle{color:#888;margin:0 0 28px}.topics{text-align:left;margin:0 0 28px}.topic{display:flex;align-items:center;gap:12px;padding:10px 0;font-size:16px}.topic input{width:18px;height:18px;accent-color:color(display-p3 0.276 0.384 0.837)}.section-title{font-weight:600;margin:0 0 4px}.hint{color:#888;font-size:14px;margin:0 0 8px}button{width:100%;border-radius:10px;padding:14px;font-size:16px;font-weight:600;cursor:pointer;border:1px solid transparent}.primary{background:#1a1a1a;color:#fff}.divider{color:#aaa;margin:16px 0;text-align:center}.secondary{background:#fff;color:#1a1a1a;border:1px solid #ddd}";

fn is_valid_uuid_identifier(identifier: &str) -> bool {
    let bytes = identifier.as_bytes();

    if bytes.len() != 36 {
        return false;
    }

    for (index, byte) in bytes.iter().enumerate() {
        if matches!(index, 8 | 13 | 18 | 23) {
            if *byte != b'-' {
                return false;
            }
            continue;
        }

        if !byte.is_ascii_hexdigit() || byte.is_ascii_uppercase() {
            return false;
        }
    }

    matches!(bytes[14], b'1'..=b'5') && matches!(bytes[19], b'8'..=b'b')
}

fn is_base64url_token(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn decode_token_parts(token: &str, expected_parts: usize) -> Option<Vec<Uuid>> {
    let decoded = URL_SAFE_NO_PAD.decode(token).ok()?;

    if URL_SAFE_NO_PAD.encode(&decoded) != token {
        return None;
    }

    let text = String::from_utf8(decoded).ok()?;
    let parts: Vec<&str> = text.split(CAMPAIGN_TRACKING_TOKEN_SEPARATOR).collect();

    if parts.len() != expected_parts {
        return None;
    }

    parts
        .iter()
        .filter(|identifier| is_valid_uuid_identifier(identifier))
        .map(|identifier| Uuid::parse_str(identifier))
        .collect::<Result<Vec<Uuid>, _>>()
        .ok()
}

fn decode_identifiers(token: &str) -> Option<[Uuid; 3]> {
    let parts = decode_token_parts(token, 3)?;
    let [workspace_id, delivery_id, short_link_id] = parts.as_slice() else {
        return None;
    };

    Some([*workspace_id, *delivery_id, *short_link_id])
}

fn decode_open_identifiers(token: &str) -> Option<[Uuid; 2]> {
    let parts = decode_token_parts(token, 2)?;
    let [workspace_id, delivery_id] = parts.as_slice() else {
        return None;
    };

    Some([*workspace_id, *delivery_id])
}

async fn short_link_destination(
    pool: &PgPool,
    workspace_id: Uuid,
    short_link_id: Uuid,
) -> Result<Option<String>, sqlx::Error> {
    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let sql = format!(
        "SELECT \"resolvedDestinationUrl\" FROM \"{schema}\".\"shortLink\" \
         WHERE id = $1 AND \"deletedAt\" IS NULL"
    );

    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(short_link_id)
        .fetch_optional(pool)
        .await
}

fn is_trackable_destination(destination: &str) -> bool {
    let lowered = destination.to_ascii_lowercase();

    !destination
        .chars()
        .any(|character| character == '\r' || character == '\n')
        && (lowered.starts_with("https://") || lowered.starts_with("http://"))
        && url::Url::parse(destination).is_ok()
}

fn open_pixel_bytes() -> Vec<u8> {
    STANDARD_NO_PAD
        .decode(OPEN_PIXEL_BASE64)
        .unwrap_or_default()
}

fn recipient_status_page(status: StatusCode, referrer_policy: bool) -> Response {
    recipient_response(status, recipient_error_page(status), referrer_policy)
}

fn redirect_response(destination: &str) -> Response {
    let location =
        HeaderValue::from_str(destination).unwrap_or_else(|_| HeaderValue::from_static("/"));
    let mut response = (StatusCode::FOUND, Vec::new()).into_response();
    let headers = response.headers_mut();
    headers.insert(LOCATION, location);
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(HTML_UTF8));
    headers.insert(VARY, HeaderValue::from_static(VARY_ORIGIN));
    headers.insert(CACHE_CONTROL, HeaderValue::from_static(NO_STORE));
    headers.insert(
        REFERRER_POLICY.clone(),
        HeaderValue::from_static(NO_REFERRER),
    );
    response
}

fn open_pixel_response() -> Response {
    let pixel = open_pixel_bytes();
    let length = pixel.len().to_string();
    let mut response = (StatusCode::OK, pixel).into_response();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("image/gif"));
    headers.insert(VARY, HeaderValue::from_static(VARY_ORIGIN));
    headers.insert(
        CACHE_CONTROL,
        HeaderValue::from_static(OPEN_PIXEL_CACHE_CONTROL),
    );
    headers.insert(
        CONTENT_LENGTH,
        HeaderValue::from_str(&length).unwrap_or_else(|_| HeaderValue::from_static("0")),
    );
    headers.insert(
        REFERRER_POLICY.clone(),
        HeaderValue::from_static(NO_REFERRER),
    );
    response
}

#[derive(Clone, Copy)]
enum Engagement {
    Open {
        workspace_id: Uuid,
        delivery_id: Uuid,
    },
    Click {
        workspace_id: Uuid,
        delivery_id: Uuid,
        short_link_id: Uuid,
    },
}

impl Engagement {
    fn workspace_id(&self) -> Uuid {
        match self {
            Self::Open { workspace_id, .. } | Self::Click { workspace_id, .. } => *workspace_id,
        }
    }

    fn delivery_id(&self) -> Uuid {
        match self {
            Self::Open { delivery_id, .. } | Self::Click { delivery_id, .. } => *delivery_id,
        }
    }
}

struct Observation {
    engagement: Engagement,
    event_id: Uuid,
    occurred_at: DateTime<Utc>,
    user_agent: Option<String>,
}

struct TrackingFlags {
    is_open_enabled: bool,
    is_click_enabled: bool,
}

fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

fn classify_engagement_user_agent(user_agent: Option<&str>) -> &'static str {
    let Some(agent) = user_agent.filter(|agent| !agent.is_empty()) else {
        return ACTIVITY_UNCLASSIFIED;
    };

    if agent == "Mozilla/5.0" {
        return ACTIVITY_PRIVACY_PROXY;
    }

    let lowered = agent.to_lowercase();

    if agent.contains(AUTOMATION_EDGE_VERSION)
        || AUTOMATION_USER_AGENTS
            .iter()
            .any(|marker| lowered.contains(marker))
    {
        return ACTIVITY_SUSPECTED_AUTOMATION;
    }

    ACTIVITY_UNCLASSIFIED
}

fn classify_campaign_open(
    sent_at: Option<DateTime<Utc>>,
    occurred_at: DateTime<Utc>,
    user_agent: Option<&str>,
) -> &'static str {
    let agent_class = classify_engagement_user_agent(user_agent);

    if agent_class != ACTIVITY_UNCLASSIFIED {
        return agent_class;
    }

    let Some(sent_at) = sent_at else {
        return agent_class;
    };

    if occurred_at
        .signed_duration_since(sent_at)
        .num_milliseconds()
        < SCANNER_PREFETCH_WINDOW_MS
    {
        return ACTIVITY_SUSPECTED_AUTOMATION;
    }

    ACTIVITY_UNCLASSIFIED
}

fn engagement_throttle_limits(
    engagement: &Engagement,
    requester_ip: Option<&str>,
) -> Vec<(String, u64)> {
    match engagement {
        Engagement::Click {
            delivery_id,
            short_link_id,
            ..
        } => {
            let mut limits = requester_ip
                .filter(|ip| !ip.is_empty())
                .map(|ip| {
                    vec![(
                        format!("campaign-engagement:requester:{ip}"),
                        ENGAGEMENT_RATE_LIMIT_PER_REQUESTER,
                    )]
                })
                .unwrap_or_default();

            limits.push((
                format!("campaign-engagement:{delivery_id}:{short_link_id}"),
                ENGAGEMENT_RATE_LIMIT_PER_LINK,
            ));

            limits
        }
        Engagement::Open { delivery_id, .. } => vec![(
            format!("campaign-engagement:{delivery_id}:open"),
            ENGAGEMENT_RATE_LIMIT_PER_LINK,
        )],
    }
}

#[derive(Debug)]
enum Throttle {
    Admitted,
    Limited,
    Unavailable,
}

async fn throttle(state: &AppState, key: &str, max_tokens: u64, window_ms: u64) -> Throttle {
    let cache_key = throttled_cache_key(key);
    let configs = bucket_configs_json(&[TokenBucketConfig {
        burst: max_tokens,
        refill_per_window: max_tokens,
        window_ms,
    }]);
    let mut connection = match state.redis.get_multiplexed_async_connection().await {
        Ok(connection) => connection,
        Err(_) => return Throttle::Unavailable,
    };
    let outcome = match try_consume_token_buckets(
        &mut connection,
        std::slice::from_ref(&cache_key),
        1,
        &configs,
        false,
    )
    .await
    {
        Ok(outcome) => outcome,
        Err(_) => return Throttle::Unavailable,
    };

    if outcome.admitted() && outcome.admitted_count == 1 {
        return Throttle::Admitted;
    }

    Throttle::Limited
}

async fn delivery_row(
    pool: &PgPool,
    workspace_id: Uuid,
    delivery_id: Uuid,
) -> Result<Option<(Uuid, String, Option<DateTime<Utc>>)>, sqlx::Error> {
    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let sql = format!(
        "SELECT \"campaignId\", \"recipientEmail\", \"sentAt\" FROM \"{schema}\".\"campaignDelivery\" \
         WHERE id = $1 AND \"deletedAt\" IS NULL"
    );

    sqlx::query_as(sqlx::AssertSqlSafe(sql))
        .bind(delivery_id)
        .fetch_optional(pool)
        .await
}

async fn is_tracking_opted_out(
    pool: &PgPool,
    workspace_id: Uuid,
    email: &str,
) -> Result<bool, sqlx::Error> {
    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let sql = format!(
        "SELECT 1 FROM \"{schema}\".\"messageSuppression\" \
         WHERE \"emailAddress\" = $1 AND reason = '{REASON_TRACKING}' AND \"deletedAt\" IS NULL LIMIT 1"
    );

    Ok(sqlx::query_scalar::<_, i32>(sqlx::AssertSqlSafe(sql))
        .bind(email)
        .fetch_optional(pool)
        .await?
        .is_some())
}

async fn campaign_tracking_flags(
    pool: &PgPool,
    workspace_id: Uuid,
) -> Result<TrackingFlags, sqlx::Error> {
    let flags: Option<(bool, bool)> = sqlx::query_as(
        "SELECT \"isCampaignOpenTrackingEnabled\", \"isCampaignClickTrackingEnabled\" \
         FROM core.\"workspace\" WHERE id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(pool)
    .await?;
    let (is_open_enabled, is_click_enabled) = flags.unwrap_or((false, false));

    Ok(TrackingFlags {
        is_open_enabled,
        is_click_enabled,
    })
}

async fn insert_open(
    pool: &PgPool,
    observation: &Observation,
    campaign_id: Uuid,
    activity_class: &str,
) -> Result<(), sqlx::Error> {
    let workspace_id = observation.engagement.workspace_id();

    sqlx::query(
        "INSERT INTO core.\"messageView\" \
         (\"workspaceId\", \"messageCampaignId\", \"deliveryId\", \"eventId\", \"occurredAt\", \
          \"activityClass\") \
         VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT DO NOTHING",
    )
    .bind(workspace_id)
    .bind(campaign_id)
    .bind(observation.engagement.delivery_id())
    .bind(observation.event_id)
    .bind(observation.occurred_at)
    .bind(activity_class)
    .execute(pool)
    .await
    .map(|_| ())
}

async fn insert_click(
    pool: &PgPool,
    observation: &Observation,
    campaign_id: Uuid,
    short_link_id: Uuid,
    activity_class: &str,
) -> Result<(), sqlx::Error> {
    let workspace_id = observation.engagement.workspace_id();

    sqlx::query(
        "INSERT INTO core.\"shortLinkClick\" \
         (\"workspaceId\", \"messageCampaignId\", \"shortLinkId\", \"deliveryId\", \"eventId\", \
          \"occurredAt\", \"activityClass\") \
         VALUES ($1, $2, $3, $4, $5, $6, $7) ON CONFLICT DO NOTHING",
    )
    .bind(workspace_id)
    .bind(campaign_id)
    .bind(short_link_id)
    .bind(observation.engagement.delivery_id())
    .bind(observation.event_id)
    .bind(observation.occurred_at)
    .bind(activity_class)
    .execute(pool)
    .await
    .map(|_| ())
}

async fn record_observation(
    state: &AppState,
    observation: &Observation,
) -> Result<(), sqlx::Error> {
    let workspace_id = observation.engagement.workspace_id();
    let Some((campaign_id, recipient_email, sent_at)) = delivery_row(
        &state.core_pool,
        workspace_id,
        observation.engagement.delivery_id(),
    )
    .await?
    else {
        return Ok(());
    };

    if is_tracking_opted_out(
        &state.core_pool,
        workspace_id,
        &normalize_email(&recipient_email),
    )
    .await?
    {
        return Ok(());
    }

    let flags = campaign_tracking_flags(&state.core_pool, workspace_id).await?;

    match observation.engagement {
        Engagement::Open { .. } => {
            if !flags.is_open_enabled {
                return Ok(());
            }

            let activity_class = classify_campaign_open(
                sent_at,
                observation.occurred_at,
                observation.user_agent.as_deref(),
            );

            insert_open(&state.core_pool, observation, campaign_id, activity_class).await
        }
        Engagement::Click { short_link_id, .. } => {
            if !flags.is_click_enabled {
                return Ok(());
            }

            let activity_class = classify_engagement_user_agent(observation.user_agent.as_deref());

            insert_click(
                &state.core_pool,
                observation,
                campaign_id,
                short_link_id,
                activity_class,
            )
            .await
        }
    }
}

async fn capture(state: &AppState, observation: &Observation, requester_ip: Option<&str>) {
    for (key, max_tokens) in engagement_throttle_limits(&observation.engagement, requester_ip) {
        match throttle(state, &key, max_tokens, ENGAGEMENT_RATE_WINDOW_MS).await {
            Throttle::Admitted => {}
            Throttle::Limited => return,
            Throttle::Unavailable => {
                tracing::warn!(
                    key,
                    "the engagement throttle was unreachable, capture dropped"
                );
                return;
            }
        }
    }

    if let Err(error) = record_observation(state, observation).await {
        tracing::warn!(%error, "the engagement capture was dropped");
    }
}

async fn capture_within_budget(state: &AppState, observation: &Observation, ip: &str) {
    let _ = tokio::time::timeout(
        Duration::from_millis(ENGAGEMENT_RELEASE_BUDGET_MS),
        capture(state, observation, Some(ip)),
    )
    .await;
}

fn user_agent_of(headers: &HeaderMap) -> Option<String> {
    headers
        .get(USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
}

struct UnsubscribePayload {
    workspace_id: Uuid,
    email_address: String,
    is_preview: bool,
    issued_at: i64,
}

struct TopicState {
    unsubscribe_topic_id: Uuid,
    topic_name: Option<String>,
    is_opted_out: bool,
}

struct TrackingState {
    is_opted_out: bool,
    is_open_enabled: bool,
    is_click_enabled: bool,
}

struct Sender {
    name: Option<String>,
    logo_url: Option<String>,
}

#[derive(Debug)]
enum SuppressionError {
    Unreachable,
    Conflict,
}

#[derive(Default)]
struct UnsubscribeForm {
    token: Option<String>,
    topic_ids: Vec<String>,
    tracking: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct UnsubscribeQuery {
    t: Option<String>,
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
        .try_into()
        .unwrap_or(i64::MAX)
}

fn is_unsubscribe_token_expired(issued_at: i64, now: i64, max_age_ms: i64) -> bool {
    now - issued_at > max_age_ms
}

fn is_well_formed_token(token: &str) -> bool {
    is_base64url_token(token) && token.len() <= UNSUBSCRIBE_TOKEN_MAX_LENGTH
}

fn raw_encryption_keys(state: &AppState) -> Vec<String> {
    let mut keys = vec![match &state.config.encryption_key {
        Some(key) => key.clone(),
        None => state.config.app_secret.clone(),
    }];

    if let Some(fallback) = &state.config.fallback_encryption_key {
        keys.push(fallback.clone());
    }

    keys
}

fn decrypt_envelope(keys: &[String], workspace_id: Uuid, envelope: &str) -> Option<String> {
    let rest = envelope.strip_prefix(ENVELOPE_PREFIX)?;
    let (key_id, payload_b64) = rest.split_once(':')?;
    let sealed = BASE64.decode(payload_b64).ok()?;

    if sealed.len() < ENVELOPE_NONCE_BYTES + ENVELOPE_TAG_BYTES {
        return None;
    }

    let (nonce_bytes, ciphertext) = sealed.split_at(ENVELOPE_NONCE_BYTES);

    for raw_key in keys {
        if encryption_key_id(raw_key) != key_id {
            continue;
        }

        let key = derive_gcm_key(raw_key, Some(workspace_id));
        let cipher = Aes256Gcm::new((&key).into());

        if let Ok(plaintext) = cipher.decrypt(
            Nonce::from_slice(nonce_bytes),
            Payload {
                msg: ciphertext,
                aad: &[],
            },
        ) {
            if let Ok(text) = String::from_utf8(plaintext) {
                return Some(text);
            }
        }
    }

    None
}

fn payload_of(value: &Value) -> Option<UnsubscribePayload> {
    let object = value.as_object()?;
    let workspace_id = object
        .get("workspaceId")
        .and_then(Value::as_str)
        .filter(|identifier| !identifier.is_empty())
        .and_then(|identifier| Uuid::parse_str(identifier).ok())?;
    let email_address = object
        .get("emailAddress")
        .and_then(Value::as_str)
        .filter(|email| !email.is_empty())?
        .to_string();
    let issued_at = object.get("issuedAt").and_then(Value::as_f64)?;
    let is_preview = match object.get("preview") {
        Some(Value::Bool(true)) => true,
        None => false,
        Some(_) => return None,
    };

    Some(UnsubscribePayload {
        workspace_id,
        email_address,
        is_preview,
        issued_at: issued_at as i64,
    })
}

fn verify_unsubscribe_token(
    keys: &[String],
    token: &str,
    now: i64,
) -> Option<(UnsubscribePayload, bool)> {
    if !is_well_formed_token(token) {
        return None;
    }

    let decoded = URL_SAFE_NO_PAD.decode(token).ok()?;
    let text = String::from_utf8(decoded).ok()?;
    let (prefix, envelope) = text.split_once(CAMPAIGN_TRACKING_TOKEN_SEPARATOR)?;

    if !envelope.starts_with(ENVELOPE_PREFIX) {
        return None;
    }

    let workspace_id = Uuid::parse_str(prefix).ok()?;
    let plaintext = decrypt_envelope(keys, workspace_id, envelope)?;
    let payload = payload_of(&serde_json::from_str::<Value>(&plaintext).ok()?);

    if payload
        .as_ref()
        .is_none_or(|payload| payload.workspace_id != workspace_id)
    {
        return None;
    }

    let payload = payload?;
    let is_expired =
        is_unsubscribe_token_expired(payload.issued_at, now, UNSUBSCRIBE_TOKEN_MAX_AGE_MS);

    Some((payload, is_expired))
}

async fn public_topics(
    pool: &PgPool,
    workspace_id: Uuid,
) -> Result<Vec<(Uuid, Option<String>)>, sqlx::Error> {
    sqlx::query_as(
        "SELECT id, name FROM core.\"unsubscribeTopic\" WHERE \"workspaceId\" = $1 \
         AND visibility = 'PUBLIC' ORDER BY name ASC",
    )
    .bind(workspace_id)
    .fetch_all(pool)
    .await
}

async fn topic_opt_out_state(
    pool: &PgPool,
    workspace_id: Uuid,
    email: &str,
) -> Result<Vec<TopicState>, sqlx::Error> {
    let email = normalize_email(email);

    if email.is_empty() {
        return Ok(Vec::new());
    }

    let topics = public_topics(pool, workspace_id).await?;

    if topics.is_empty() {
        return Ok(Vec::new());
    }

    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let topic_ids: Vec<Uuid> = topics.iter().map(|(id, _)| *id).collect();
    let sql = format!(
        "SELECT \"unsubscribeTopicId\" FROM \"{schema}\".\"messageSuppression\" \
         WHERE \"emailAddress\" = $1 AND reason = '{REASON_UNSUBSCRIBE}' AND \"deletedAt\" IS NULL \
         AND (\"unsubscribeTopicId\" IS NULL OR \"unsubscribeTopicId\" = ANY($2::uuid[]))"
    );
    let opt_outs: Vec<Option<Uuid>> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .bind(&email)
        .bind(&topic_ids)
        .fetch_all(pool)
        .await?;
    let has_global_opt_out = opt_outs.iter().any(|topic_id| topic_id.is_none());
    let opted_out: HashSet<Uuid> = opt_outs.into_iter().flatten().collect();

    Ok(topics
        .into_iter()
        .map(|(id, name)| TopicState {
            unsubscribe_topic_id: id,
            topic_name: name,
            is_opted_out: has_global_opt_out || opted_out.contains(&id),
        })
        .collect())
}

async fn page_tracking(
    state: &AppState,
    workspace_id: Uuid,
    email: &str,
) -> Result<Option<TrackingState>, sqlx::Error> {
    let flags = campaign_tracking_flags(&state.core_pool, workspace_id).await?;

    if !flags.is_open_enabled && !flags.is_click_enabled {
        return Ok(None);
    }

    Ok(Some(TrackingState {
        is_opted_out: is_tracking_opted_out(
            &state.core_pool,
            workspace_id,
            &normalize_email(email),
        )
        .await?,
        is_open_enabled: flags.is_open_enabled,
        is_click_enabled: flags.is_click_enabled,
    }))
}

async fn page_sender(state: &AppState, workspace_id: Uuid) -> Result<Sender, sqlx::Error> {
    let workspace: Option<(Option<String>, Option<Uuid>)> = sqlx::query_as(
        "SELECT \"displayName\", \"logoFileId\" FROM core.\"workspace\" WHERE id = $1",
    )
    .bind(workspace_id)
    .fetch_optional(&state.core_pool)
    .await?;
    let Some((name, logo_file_id)) = workspace else {
        return Ok(Sender {
            name: None,
            logo_url: None,
        });
    };
    let logo_url = match logo_file_id {
        Some(file_id) => {
            let signer = FileUrlSigner::new(
                state.jwt.clone(),
                state.config.server_url.clone(),
                state.config.file_token_expires_in_secs,
            );

            signer.signed_url(file_id, workspace_id).await.ok()
        }
        None => None,
    };

    Ok(Sender { name, logo_url })
}

fn is_hard_reason(reason: &str) -> bool {
    reason == "BOUNCE" || reason == "COMPLAINT"
}

fn should_escalate(existing_reason: &str, incoming_reason: &str) -> bool {
    !is_hard_reason(existing_reason) && is_hard_reason(incoming_reason)
}

async fn find_suppression(
    pool: &PgPool,
    workspace_id: Uuid,
    email: &str,
    reason: &str,
    topic_id: Option<Uuid>,
) -> Result<Option<(Uuid, String)>, sqlx::Error> {
    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);

    if reason == REASON_TRACKING {
        let sql = format!(
            "SELECT id, reason FROM \"{schema}\".\"messageSuppression\" \
             WHERE \"emailAddress\" = $1 AND reason = '{REASON_TRACKING}' \
             AND \"deletedAt\" IS NULL LIMIT 1"
        );

        return sqlx::query_as::<_, (Uuid, String)>(sqlx::AssertSqlSafe(sql))
            .bind(email)
            .fetch_optional(pool)
            .await;
    }

    let sql = format!(
        "SELECT id, reason FROM \"{schema}\".\"messageSuppression\" \
         WHERE \"emailAddress\" = $1 AND \"unsubscribeTopicId\" IS NOT DISTINCT FROM $2 \
         AND reason <> '{REASON_TRACKING}' AND \"deletedAt\" IS NULL LIMIT 1"
    );

    sqlx::query_as::<_, (Uuid, String)>(sqlx::AssertSqlSafe(sql))
        .bind(email)
        .bind(topic_id)
        .fetch_optional(pool)
        .await
}

async fn escalate_suppression(
    pool: &PgPool,
    workspace_id: Uuid,
    suppression_id: Uuid,
    reason: &str,
) -> Result<(), sqlx::Error> {
    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let sql = format!(
        "UPDATE \"{schema}\".\"messageSuppression\" \
         SET reason = $2, source = '{SOURCE_SYSTEM}', \"providerEventId\" = NULL WHERE id = $1"
    );

    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(suppression_id)
        .bind(reason)
        .execute(pool)
        .await
        .map(|_| ())
}

async fn insert_suppression(
    pool: &PgPool,
    workspace_id: Uuid,
    email: &str,
    reason: &str,
    topic_id: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let sql = format!(
        "INSERT INTO \"{schema}\".\"messageSuppression\" \
         (id, \"emailAddress\", reason, source, \"providerEventId\", \"unsubscribeTopicId\") \
         VALUES ($1, $2, $3, '{SOURCE_SYSTEM}', NULL, $4) ON CONFLICT DO NOTHING RETURNING id"
    );

    Ok(sqlx::query_scalar::<_, Uuid>(sqlx::AssertSqlSafe(sql))
        .bind(Uuid::new_v4())
        .bind(email)
        .bind(reason)
        .bind(topic_id)
        .fetch_optional(pool)
        .await?
        .is_some())
}

async fn suppress(
    state: &AppState,
    workspace_id: Uuid,
    email: &str,
    reason: &str,
    topic_id: Option<Uuid>,
) -> Result<(), SuppressionError> {
    let email = normalize_email(email);

    if email.is_empty() {
        return Ok(());
    }

    let effective_topic_id = if is_hard_reason(reason) {
        None
    } else {
        topic_id
    };

    for _ in 0..UNSUBSCRIBE_SUPPRESSION_INSERT_ATTEMPTS {
        let existing = find_suppression(
            &state.core_pool,
            workspace_id,
            &email,
            reason,
            effective_topic_id,
        )
        .await
        .map_err(|_| SuppressionError::Unreachable)?;

        if let Some((suppression_id, existing_reason)) = existing {
            if should_escalate(&existing_reason, reason) {
                escalate_suppression(&state.core_pool, workspace_id, suppression_id, reason)
                    .await
                    .map_err(|_| SuppressionError::Unreachable)?;
            }

            return Ok(());
        }

        if insert_suppression(
            &state.core_pool,
            workspace_id,
            &email,
            reason,
            effective_topic_id,
        )
        .await
        .map_err(|_| SuppressionError::Unreachable)?
        {
            return Ok(());
        }
    }

    Err(SuppressionError::Conflict)
}

async fn lift_opt_out(
    state: &AppState,
    workspace_id: Uuid,
    email: &str,
    topic_id: Option<Uuid>,
) -> Result<(), SuppressionError> {
    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let sql = format!(
        "DELETE FROM \"{schema}\".\"messageSuppression\" \
         WHERE \"emailAddress\" = $1 AND \"unsubscribeTopicId\" IS NOT DISTINCT FROM $2 \
         AND reason = '{REASON_UNSUBSCRIBE}'"
    );

    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(email)
        .bind(topic_id)
        .execute(&state.core_pool)
        .await
        .map(|_| ())
        .map_err(|_| SuppressionError::Unreachable)
}

async fn unsubscribe_from_everything(
    state: &AppState,
    workspace_id: Uuid,
    email: &str,
) -> Result<(), SuppressionError> {
    suppress(state, workspace_id, email, REASON_UNSUBSCRIBE, None).await
}

async fn set_topic_opt_outs(
    state: &AppState,
    workspace_id: Uuid,
    email: &str,
    kept_topic_ids: &[Uuid],
    can_resubscribe: bool,
) -> Result<(), SuppressionError> {
    let topics = public_topics(&state.core_pool, workspace_id)
        .await
        .map_err(|_| SuppressionError::Unreachable)?;

    if topics.is_empty() {
        return Ok(());
    }

    let visible: HashSet<Uuid> = topics.iter().map(|(id, _)| *id).collect();
    let kept: Vec<Uuid> = kept_topic_ids
        .iter()
        .filter(|id| visible.contains(id))
        .copied()
        .collect();

    for (id, _) in &topics {
        if !kept.contains(id) {
            suppress(state, workspace_id, email, REASON_UNSUBSCRIBE, Some(*id)).await?;
        }
    }

    if !can_resubscribe || kept.is_empty() {
        return Ok(());
    }

    lift_opt_out(state, workspace_id, &normalize_email(email), None).await?;

    for id in &kept {
        lift_opt_out(state, workspace_id, &normalize_email(email), Some(*id)).await?;
    }

    Ok(())
}

async fn set_tracking_opt_out(
    state: &AppState,
    workspace_id: Uuid,
    email: &str,
    is_opted_out: bool,
) -> Result<(), SuppressionError> {
    if is_opted_out {
        return suppress(state, workspace_id, email, REASON_TRACKING, None).await;
    }

    let email = normalize_email(email);

    if email.is_empty() {
        return Ok(());
    }

    let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
    let sql = format!(
        "DELETE FROM \"{schema}\".\"messageSuppression\" \
         WHERE \"emailAddress\" = $1 AND reason = '{REASON_TRACKING}'"
    );

    sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(email)
        .execute(&state.core_pool)
        .await
        .map(|_| ())
        .map_err(|_| SuppressionError::Unreachable)
}

fn sender_header(sender: &Sender) -> String {
    let name = sender.name.as_deref().filter(|name| !name.is_empty());
    let logo_url = sender.logo_url.as_deref().filter(|url| !url.is_empty());

    if name.is_none() && logo_url.is_none() {
        return String::new();
    }

    let logo = match logo_url {
        Some(url) => format!(
            "<img class=\"logo\" src=\"{}\" alt=\"\" />",
            escape_html(url)
        ),
        None => String::new(),
    };
    let label = match name {
        Some(name) => format!("<span>{}</span>", escape_html(name)),
        None => String::new(),
    };

    format!("<div class=\"sender\">{logo}{label}</div>")
}

fn topic_checkbox(topic: &TopicState) -> String {
    let label = escape_html(topic.topic_name.as_deref().unwrap_or("Untitled topic"));
    let value = escape_html(&topic.unsubscribe_topic_id.to_string());
    let checked = if topic.is_opted_out { "" } else { " checked" };

    format!(
        "<label class=\"topic\"><input type=\"checkbox\" name=\"unsubscribeTopicId\" \
         value=\"{value}\"{checked} />{label}</label>"
    )
}

fn tracking_copy(tracking: &TrackingState) -> (&'static str, &'static str) {
    if tracking.is_open_enabled && tracking.is_click_enabled {
        return (
            "when you open its emails and which links you click",
            "Keep tracking my opens and clicks",
        );
    }

    if tracking.is_open_enabled {
        return ("when you open its emails", "Keep tracking my opens");
    }

    (
        "which links you click in its emails",
        "Keep tracking my clicks",
    )
}

fn tracking_section(tracking: &TrackingState, sender_name: Option<&str>) -> String {
    let (phrase, keep_label) = tracking_copy(tracking);
    let sender_label = match sender_name.filter(|name| !name.is_empty()) {
        Some(name) => escape_html(name),
        None => "This sender".to_string(),
    };
    let tracked_checked = if tracking.is_opted_out {
        ""
    } else {
        " checked"
    };
    let opted_out_checked = if tracking.is_opted_out {
        " checked"
    } else {
        ""
    };

    format!(
        concat!(
            "<div class=\"topics\"><p class=\"section-title\">Email tracking</p>",
            "<p class=\"hint\">{sender_label} may record {phrase}. ",
            "You can opt out for this email address.</p>",
            "<label class=\"topic\"><input type=\"radio\" name=\"tracking\" ",
            "value=\"TRACKED\"{tracked_checked} />{keep_label}</label>",
            "<label class=\"topic\"><input type=\"radio\" name=\"tracking\" ",
            "value=\"OPTED_OUT\"{opted_out_checked} />Opt out of tracking</label></div>"
        ),
        sender_label = sender_label,
        phrase = phrase,
        tracked_checked = tracked_checked,
        keep_label = keep_label,
        opted_out_checked = opted_out_checked,
    )
}

fn preferences_page(
    token: &str,
    sender: &Sender,
    email: &str,
    topics: &[TopicState],
    tracking: Option<&TrackingState>,
) -> String {
    let safe_token = escape_html(token);
    let safe_email = escape_html(email);
    let token_field = format!("<input type=\"hidden\" name=\"t\" value=\"{safe_token}\" />");
    let mut sections = Vec::new();

    if !topics.is_empty() {
        let rendered: String = topics.iter().map(topic_checkbox).collect();
        sections.push(format!("<div class=\"topics\">{rendered}</div>"));
    }

    if let Some(tracking) = tracking {
        sections.push(tracking_section(tracking, sender.name.as_deref()));
    }

    let subtitle = if sections.is_empty() {
        format!("You will stop receiving these emails at {safe_email}.")
    } else if topics.is_empty() {
        format!("Email preferences for {safe_email}")
    } else {
        format!("Uncheck the emails you no longer want at {safe_email}.")
    };
    let body = if sections.is_empty() {
        format!(
            "<p class=\"subtitle\">{subtitle}</p><form method=\"post\" \
             action=\"{UNSUBSCRIBE_ALL_PATH}\">{token_field}<button type=\"submit\" \
             class=\"primary\">Unsubscribe</button></form>"
        )
    } else {
        let joined = sections.concat();

        format!(
            concat!(
                "<p class=\"subtitle\">{subtitle}</p><form method=\"post\" ",
                "action=\"{UPDATE_PREFERENCES_PATH}\">{token_field}{joined}",
                "<button type=\"submit\" class=\"primary\">Update</button></form>",
                "<p class=\"divider\">Or</p><form method=\"post\" ",
                "action=\"{UNSUBSCRIBE_ALL_PATH}\">{token_field}<button type=\"submit\" ",
                "class=\"secondary\">Unsubscribe all</button></form>"
            ),
            subtitle = subtitle,
            token_field = token_field,
            joined = joined,
            UPDATE_PREFERENCES_PATH = UPDATE_PREFERENCES_PATH,
            UNSUBSCRIBE_ALL_PATH = UNSUBSCRIBE_ALL_PATH,
        )
    };

    format!(
        concat!(
            "<!doctype html><html><head><meta charset=\"utf-8\" />",
            "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />",
            "<title>Email preferences</title><style>{style}</style></head><body>",
            "<div class=\"card\">{header}<h1>Do you want to unsubscribe?</h1>{body}",
            "</div></body></html>"
        ),
        style = PREFERENCES_PAGE_STYLE,
        header = sender_header(sender),
        body = body,
    )
}

fn form_from_json(text: &str) -> UnsubscribeForm {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return UnsubscribeForm::default();
    };
    let topic_ids = match value.get("unsubscribeTopicId") {
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        Some(Value::String(item)) => vec![item.clone()],
        _ => Vec::new(),
    };

    UnsubscribeForm {
        token: value.get("t").and_then(Value::as_str).map(str::to_string),
        topic_ids,
        tracking: value
            .get("tracking")
            .and_then(Value::as_str)
            .map(str::to_string),
    }
}

fn parse_unsubscribe_form(body: &[u8]) -> UnsubscribeForm {
    if body.iter().any(|byte| !byte.is_ascii_whitespace())
        && String::from_utf8_lossy(body).trim_start().starts_with('{')
    {
        return form_from_json(&String::from_utf8_lossy(body));
    }

    let mut form = UnsubscribeForm::default();

    for (key, value) in url::form_urlencoded::parse(body) {
        match key.as_ref() {
            "t" => form.token = Some(value.to_string()),
            "unsubscribeTopicId" => form.topic_ids.push(value.to_string()),
            "tracking" => form.tracking = Some(value.to_string()),
            _ => {}
        }
    }

    form
}

fn kept_topic_ids(values: &[String]) -> Vec<Uuid> {
    let mut ids: Vec<Uuid> = Vec::new();

    for value in values {
        if value.is_empty() {
            continue;
        }

        if let Ok(id) = Uuid::parse_str(value) {
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
    }

    ids
}

fn tracking_choice(tracking: Option<&str>) -> Option<bool> {
    match tracking {
        Some("TRACKED") => Some(false),
        Some("OPTED_OUT") => Some(true),
        _ => None,
    }
}

fn result_response(title: &str, message: &str) -> Response {
    recipient_response(StatusCode::OK, recipient_page(title, message), false)
}

fn requester_throttle_key(addr: &SocketAddr) -> String {
    format!("unsubscribe:requester:{}", addr.ip())
}

async fn unsubscribe_throttle(state: &AppState, key: &str) -> Option<Response> {
    match throttle(
        state,
        key,
        UNSUBSCRIBE_RATE_LIMIT,
        UNSUBSCRIBE_RATE_WINDOW_MS,
    )
    .await
    {
        Throttle::Admitted => None,
        Throttle::Limited => Some(recipient_status_page(StatusCode::TOO_MANY_REQUESTS, false)),
        Throttle::Unavailable => Some(recipient_status_page(
            StatusCode::INTERNAL_SERVER_ERROR,
            false,
        )),
    }
}

async fn one_click_unsubscribe(
    state: &AppState,
    token: &str,
    payload: &UnsubscribePayload,
) -> Response {
    if let Some(response) = unsubscribe_throttle(state, &format!("unsubscribe:token:{token}")).await
    {
        return response;
    }

    if payload.is_preview {
        return recipient_response(StatusCode::OK, String::new(), false);
    }

    match unsubscribe_from_everything(state, payload.workspace_id, &payload.email_address).await {
        Ok(()) => recipient_response(StatusCode::OK, String::new(), false),
        Err(_) => recipient_status_page(StatusCode::INTERNAL_SERVER_ERROR, false),
    }
}

async fn preferences_page_response(
    state: &AppState,
    token: &str,
    payload: &UnsubscribePayload,
    is_expired: bool,
) -> Response {
    let sender = match page_sender(state, payload.workspace_id).await {
        Ok(sender) => sender,
        Err(_) => return recipient_status_page(StatusCode::INTERNAL_SERVER_ERROR, false),
    };
    let (topics, tracking) = if is_expired {
        (Vec::new(), None)
    } else {
        let topics = match topic_opt_out_state(
            &state.core_pool,
            payload.workspace_id,
            &payload.email_address,
        )
        .await
        {
            Ok(topics) => topics,
            Err(_) => return recipient_status_page(StatusCode::INTERNAL_SERVER_ERROR, false),
        };
        let tracking =
            match page_tracking(state, payload.workspace_id, &payload.email_address).await {
                Ok(tracking) => tracking,
                Err(_) => return recipient_status_page(StatusCode::INTERNAL_SERVER_ERROR, false),
            };

        (topics, tracking)
    };

    recipient_response(
        StatusCode::OK,
        preferences_page(
            token,
            &sender,
            &payload.email_address,
            &topics,
            tracking.as_ref(),
        ),
        false,
    )
}

pub(crate) async fn tracked_link_route(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    method: Method,
    Path(token): Path<String>,
    OriginalUri(original_uri): OriginalUri,
) -> Response {
    let user_agent = user_agent_of(&headers);

    gate(&method, original_uri.path(), Method::GET, move || {
        tracked_link(state, token, user_agent, addr)
    })
    .await
}

async fn tracked_link(
    state: AppState,
    token: String,
    user_agent: Option<String>,
    addr: SocketAddr,
) -> Response {
    if !is_base64url_token(&token) {
        return recipient_status_page(StatusCode::BAD_REQUEST, true);
    }

    let Some([workspace_id, delivery_id, short_link_id]) = decode_identifiers(&token) else {
        return recipient_status_page(StatusCode::BAD_REQUEST, true);
    };

    match short_link_destination(&state.core_pool, workspace_id, short_link_id).await {
        Ok(Some(destination)) if is_trackable_destination(&destination) => {
            let observation = Observation {
                engagement: Engagement::Click {
                    workspace_id,
                    delivery_id,
                    short_link_id,
                },
                event_id: Uuid::new_v4(),
                occurred_at: Utc::now(),
                user_agent,
            };
            capture_within_budget(&state, &observation, &addr.ip().to_string()).await;

            redirect_response(&destination)
        }
        Ok(_) => recipient_status_page(StatusCode::NOT_FOUND, true),
        Err(_) => recipient_status_page(StatusCode::INTERNAL_SERVER_ERROR, true),
    }
}

pub(crate) async fn open_pixel_route(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    method: Method,
    Path(token): Path<String>,
    OriginalUri(uri): OriginalUri,
) -> Response {
    let user_agent = user_agent_of(&headers);

    gate(&method, uri.path(), Method::GET, move || {
        open_pixel(state, token, user_agent, addr)
    })
    .await
}

async fn open_pixel(
    state: AppState,
    token: String,
    user_agent: Option<String>,
    addr: SocketAddr,
) -> Response {
    if is_base64url_token(&token) {
        if let Some([workspace_id, delivery_id]) = decode_open_identifiers(&token) {
            let observation = Observation {
                engagement: Engagement::Open {
                    workspace_id,
                    delivery_id,
                },
                event_id: Uuid::new_v4(),
                occurred_at: Utc::now(),
                user_agent,
            };
            capture_within_budget(&state, &observation, &addr.ip().to_string()).await;
        }
    }

    open_pixel_response()
}

pub(crate) async fn unsubscribe_route(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    method: Method,
    Query(query): Query<UnsubscribeQuery>,
    OriginalUri(uri): OriginalUri,
) -> Response {
    if method != Method::GET && method != Method::POST {
        return nest_not_found(&method, uri.path());
    }

    let Some(token) = query.t else {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    };

    if !is_well_formed_token(&token) {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    }

    if let Some(response) = unsubscribe_throttle(&state, &requester_throttle_key(&addr)).await {
        return response;
    }

    let Some((payload, is_expired)) =
        verify_unsubscribe_token(&raw_encryption_keys(&state), &token, now_millis())
    else {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    };

    if method == Method::POST {
        return one_click_unsubscribe(&state, &token, &payload).await;
    }

    preferences_page_response(&state, &token, &payload, is_expired).await
}

pub(crate) async fn unsubscribe_preferences_route(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    method: Method,
    OriginalUri(uri): OriginalUri,
    body: Bytes,
) -> Response {
    gate(&method, uri.path(), Method::POST, move || {
        update_preferences(state, addr, body)
    })
    .await
}

async fn update_preferences(state: AppState, addr: SocketAddr, body: Bytes) -> Response {
    let form = parse_unsubscribe_form(&body);

    let Some(token) = form.token else {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    };

    if !is_well_formed_token(&token) {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    }

    if let Some(response) = unsubscribe_throttle(&state, &requester_throttle_key(&addr)).await {
        return response;
    }

    let now = now_millis();
    let Some((payload, is_expired)) =
        verify_unsubscribe_token(&raw_encryption_keys(&state), &token, now)
    else {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    };

    if is_expired {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    }

    if payload.is_preview {
        return result_response("Preview", PREVIEW_MESSAGE);
    }

    let can_resubscribe =
        !is_unsubscribe_token_expired(payload.issued_at, now, RESUBSCRIBE_MAX_AGE_MS);
    let topic_ids = kept_topic_ids(&form.topic_ids);

    if let Err(error) = set_topic_opt_outs(
        &state,
        payload.workspace_id,
        &payload.email_address,
        &topic_ids,
        can_resubscribe,
    )
    .await
    {
        return suppression_failure(&error);
    }

    if let Some(is_opted_out) = tracking_choice(form.tracking.as_deref()) {
        if let Err(error) = set_tracking_opt_out(
            &state,
            payload.workspace_id,
            &payload.email_address,
            is_opted_out,
        )
        .await
        {
            return suppression_failure(&error);
        }
    }

    result_response(
        "Preferences updated",
        "Your email preferences have been saved.",
    )
}

pub(crate) async fn unsubscribe_all_route(
    State(state): State<AppState>,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    method: Method,
    OriginalUri(uri): OriginalUri,
    body: Bytes,
) -> Response {
    gate(&method, uri.path(), Method::POST, move || {
        unsubscribe_everything(state, addr, body)
    })
    .await
}

async fn unsubscribe_everything(state: AppState, addr: SocketAddr, body: Bytes) -> Response {
    let form = parse_unsubscribe_form(&body);

    let Some(token) = form.token else {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    };

    if !is_well_formed_token(&token) {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    }

    if let Some(response) = unsubscribe_throttle(&state, &requester_throttle_key(&addr)).await {
        return response;
    }

    let Some((payload, _is_expired)) =
        verify_unsubscribe_token(&raw_encryption_keys(&state), &token, now_millis())
    else {
        return recipient_status_page(StatusCode::BAD_REQUEST, false);
    };

    if payload.is_preview {
        return result_response("Preview", PREVIEW_MESSAGE);
    }

    match unsubscribe_from_everything(&state, payload.workspace_id, &payload.email_address).await {
        Ok(()) => result_response(
            "You have been unsubscribed",
            "You will no longer receive marketing emails from this sender.",
        ),
        Err(error) => suppression_failure(&error),
    }
}

fn suppression_failure(error: &SuppressionError) -> Response {
    tracing::warn!(?error, "unsubscribe could not settle the suppression row");
    recipient_status_page(StatusCode::INTERNAL_SERVER_ERROR, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::crypto::encrypt_versioned_for_workspace;
    use axum::body::to_bytes;
    use axum::http::HeaderMap;
    use axum::http::Uri;

    async fn measured(response: Response) -> (HeaderMap, usize) {
        let headers = response.headers().clone();
        let body = to_bytes(response.into_body(), 8_192).await.expect("body");

        (headers, body.len())
    }

    fn state_without_services() -> AppState {
        crate::app_billing::test_support::redis_only_state("redis://127.0.0.1:1")
    }

    fn requester() -> ConnectInfo<SocketAddr> {
        ConnectInfo(SocketAddr::from(([203, 0, 113, 7], 51_423)))
    }

    fn no_token() -> Query<UnsubscribeQuery> {
        Query(UnsubscribeQuery { t: None })
    }

    fn tracking_token(parts: usize) -> String {
        let joined = (0..parts)
            .map(|_| Uuid::new_v4().to_string())
            .collect::<Vec<String>>()
            .join(&CAMPAIGN_TRACKING_TOKEN_SEPARATOR.to_string());

        URL_SAFE_NO_PAD.encode(joined)
    }

    #[test]
    fn decode_answers_the_three_canonical_uuids_only() {
        let three = tracking_token(3);
        let identifiers = decode_identifiers(&three).expect("the triple decodes");
        let expected: Vec<String> = String::from_utf8(
            URL_SAFE_NO_PAD
                .decode(&three)
                .expect("the token is base64url"),
        )
        .expect("utf8")
        .split(CAMPAIGN_TRACKING_TOKEN_SEPARATOR)
        .map(str::to_string)
        .collect();

        assert_eq!(
            identifiers
                .iter()
                .map(|identifier| identifier.to_string())
                .collect::<Vec<String>>(),
            expected
        );
        assert_eq!(decode_identifiers(&tracking_token(2)), None);
        assert_eq!(decode_identifiers(&tracking_token(4)), None);
    }

    #[test]
    fn decode_rejects_non_canonical_and_non_uuid_payloads() {
        assert_eq!(decode_identifiers(""), None);
        assert_eq!(decode_identifiers("bad!token"), None);
        assert_eq!(decode_identifiers("zzzzzzzzzzzz"), None);
        assert_eq!(decode_identifiers(&format!("{}=", tracking_token(3))), None);
        let not_uuid = URL_SAFE_NO_PAD.encode("nope.nope.nope");
        assert_eq!(decode_identifiers(&not_uuid), None);
        let hyphenless = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}.{}",
            Uuid::new_v4().simple(),
            Uuid::new_v4(),
            Uuid::new_v4()
        ));
        assert_eq!(decode_identifiers(&hyphenless), None);
        let mixed = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}.{}",
            Uuid::new_v4(),
            "not-a-uuid",
            Uuid::new_v4()
        ));
        assert_eq!(decode_identifiers(&mixed), None);
        let uppercase = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}.{}",
            Uuid::new_v4().to_string().to_uppercase(),
            Uuid::new_v4(),
            Uuid::new_v4()
        ));
        assert_eq!(decode_identifiers(&uppercase), None);
    }

    #[test]
    fn a_version_seven_identifier_is_not_a_tracking_uuid() {
        let mut raw = [7u8; 16];
        raw[6] = (raw[6] & 0x0f) | 0x70;
        raw[8] = (raw[8] & 0x3f) | 0x80;
        let seven = Uuid::from_bytes(raw);
        let token =
            URL_SAFE_NO_PAD.encode(format!("{}.{}.{}", seven, Uuid::new_v4(), Uuid::new_v4()));

        assert_eq!(seven.get_version_num(), 7);
        assert_eq!(
            decode_identifiers(&token),
            None,
            "the reference's isValidUuid only allows versions 1 to 5"
        );

        let four = Uuid::new_v4();

        assert_eq!(four.get_version_num(), 4);
        assert!(is_valid_uuid_identifier(&four.to_string()));
    }

    #[test]
    fn the_open_leg_takes_two_identifiers_and_the_click_leg_three() {
        let two = URL_SAFE_NO_PAD.encode(format!("{}.{}", Uuid::new_v4(), Uuid::new_v4()));
        let three = tracking_token(3);

        assert!(decode_open_identifiers(&two).is_some());
        assert_eq!(decode_identifiers(&two), None);
        assert!(decode_open_identifiers(&three).is_none());
        assert!(decode_identifiers(&three).is_some());
    }

    #[test]
    fn pixel_is_the_upstream_one_by_one_gif() {
        let bytes = open_pixel_bytes();

        assert_eq!(bytes.len(), 42);
        assert_eq!(&bytes[..6], b"GIF89a");
        assert_eq!(bytes[41], 0x3b);
    }

    #[test]
    fn open_pixel_response_carries_the_measured_headers() {
        let response = open_pixel_response();

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_TYPE], "image/gif");
        assert_eq!(response.headers()[CACHE_CONTROL], OPEN_PIXEL_CACHE_CONTROL);
        assert_eq!(response.headers()[VARY], VARY_ORIGIN);
        assert_eq!(response.headers()[CONTENT_LENGTH], "42");
        assert_eq!(response.headers()[REFERRER_POLICY.clone()], NO_REFERRER);
    }

    #[tokio::test]
    async fn non_get_methods_answer_the_nest_not_found_shape() {
        let pixel = open_pixel_route(
            State(state_without_services()),
            requester(),
            HeaderMap::new(),
            Method::DELETE,
            Path("anything".to_string()),
            OriginalUri(Uri::from_static("/emailing/o/anything")),
        )
        .await;

        assert_eq!(pixel.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            pixel.headers()[CONTENT_TYPE],
            crate::routes::discovery::JSON_UTF8
        );
    }

    #[tokio::test]
    async fn unsubscribe_methods_answer_the_measured_pages() {
        for method in [Method::GET, Method::POST] {
            let response = unsubscribe_route(
                State(state_without_services()),
                requester(),
                method,
                no_token(),
                OriginalUri(Uri::from_static("/emailing/unsubscribe")),
            )
            .await;

            let (headers, length) = measured(response).await;

            assert_eq!(length, 685);
            assert_eq!(headers[CONTENT_TYPE], HTML_UTF8);
            assert_eq!(headers[CACHE_CONTROL], NO_STORE);
            assert_eq!(headers[VARY], VARY_ORIGIN);
            assert!(headers.get(REFERRER_POLICY.clone()).is_none());
        }

        let deleted = unsubscribe_route(
            State(state_without_services()),
            requester(),
            Method::DELETE,
            no_token(),
            OriginalUri(Uri::from_static("/emailing/unsubscribe")),
        )
        .await;

        let (deleted_headers, deleted_length) = measured(deleted).await;

        assert_eq!(
            deleted_headers[CONTENT_TYPE],
            crate::routes::discovery::JSON_UTF8
        );
        assert_eq!(deleted_length, 86);

        let preferences = unsubscribe_preferences_route(
            State(state_without_services()),
            requester(),
            Method::GET,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/preferences")),
            Bytes::new(),
        )
        .await;

        let (_, preferences_length) = measured(preferences).await;

        assert_eq!(preferences_length, 95);

        let posted = unsubscribe_preferences_route(
            State(state_without_services()),
            requester(),
            Method::POST,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/preferences")),
            Bytes::new(),
        )
        .await;

        assert_eq!(posted.status(), StatusCode::BAD_REQUEST);

        let unsubscribed = unsubscribe_all_route(
            State(state_without_services()),
            requester(),
            Method::POST,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/all")),
            Bytes::new(),
        )
        .await;

        assert_eq!(unsubscribed.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn an_undecodable_token_maps_to_the_measured_bad_request_page() {
        assert_eq!(decode_identifiers("not-base64!!!"), None);

        let response = recipient_status_page(StatusCode::BAD_REQUEST, true);
        let (headers, length) = measured(response).await;

        assert_eq!(length, 685);
        assert_eq!(headers[CONTENT_TYPE], HTML_UTF8);
        assert_eq!(headers[CACHE_CONTROL], NO_STORE);
        assert_eq!(headers[VARY], VARY_ORIGIN);
        assert_eq!(headers[REFERRER_POLICY.clone()], NO_REFERRER);
    }

    #[tokio::test]
    async fn an_unreachable_database_answers_the_measured_error_page() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .acquire_timeout(std::time::Duration::from_secs(1))
            .connect_lazy("postgres://127.0.0.1:1/none")
            .expect("lazy pool");
        let response = recipient_status_page(StatusCode::INTERNAL_SERVER_ERROR, true);

        let (headers, length) = measured(response).await;

        assert_eq!(length, 616);
        assert_eq!(headers[REFERRER_POLICY.clone()], NO_REFERRER);
        assert_eq!(headers[CACHE_CONTROL], NO_STORE);
        assert!(
            short_link_destination(&pool, Uuid::new_v4(), Uuid::new_v4())
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn a_missing_short_link_answers_the_measured_not_found_page() {
        let response = recipient_status_page(StatusCode::NOT_FOUND, true);
        let (headers, length) = measured(response).await;
        let body = recipient_error_page(StatusCode::NOT_FOUND);

        assert_eq!(headers[CONTENT_TYPE], HTML_UTF8);
        assert_eq!(length, 632);
        assert!(body.contains("<title>Link not found</title>"));
        assert!(body.contains("This link does not exist or is no longer available."));
    }

    #[test]
    fn redirect_carries_destination_and_declared_headers() {
        let response = redirect_response("https://example.com/a");

        assert_eq!(response.status(), StatusCode::FOUND);
        assert_eq!(response.headers()[LOCATION], "https://example.com/a");
        assert_eq!(response.headers()[CACHE_CONTROL], NO_STORE);
        assert_eq!(response.headers()[CONTENT_TYPE], HTML_UTF8);
        assert_eq!(response.headers()[VARY], VARY_ORIGIN);
        assert_eq!(response.headers()[REFERRER_POLICY.clone()], NO_REFERRER);
    }

    #[test]
    fn destinations_are_filtered_like_upstream() {
        assert!(is_trackable_destination("https://example.com/a"));
        assert!(is_trackable_destination("HTTPS://example.com/a"));
        assert!(is_trackable_destination("http://example.com"));
        assert!(!is_trackable_destination("ftp://example.com"));
        assert!(!is_trackable_destination("javascript:alert(1)"));
        assert!(!is_trackable_destination("example.com/a"));
        assert!(!is_trackable_destination(""));
        assert!(!is_trackable_destination("https://example.com/a\nx"));
    }

    fn fixed_time() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2026-12-03T10:00:00Z")
            .expect("rfc3339")
            .with_timezone(&Utc)
    }

    #[test]
    fn the_bare_gecko_agent_is_a_privacy_proxy_and_not_an_automation() {
        assert_eq!(
            classify_engagement_user_agent(Some("Mozilla/5.0")),
            ACTIVITY_PRIVACY_PROXY
        );
        assert_eq!(
            classify_engagement_user_agent(Some(
                "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0 Safari/537.36"
            )),
            ACTIVITY_UNCLASSIFIED
        );
        assert_eq!(
            classify_engagement_user_agent(None),
            ACTIVITY_UNCLASSIFIED,
            "an absent header cannot be classified"
        );
        assert_eq!(
            classify_engagement_user_agent(Some("")),
            ACTIVITY_UNCLASSIFIED,
            "an empty header is not a defined string upstream"
        );
    }

    #[test]
    fn automation_markers_ignore_case_except_the_edge_build() {
        assert_eq!(
            classify_engagement_user_agent(Some("curl/8.7.1")),
            ACTIVITY_SUSPECTED_AUTOMATION
        );
        assert_eq!(
            classify_engagement_user_agent(Some("Python-Requests/2.31.0")),
            ACTIVITY_SUSPECTED_AUTOMATION
        );
        assert_eq!(
            classify_engagement_user_agent(Some("MailRU-Bot/1.0")),
            ACTIVITY_SUSPECTED_AUTOMATION
        );
        assert_eq!(
            classify_engagement_user_agent(Some("Mozilla/5.0 (compatible) SLACK-IMGPROXY/1.0")),
            ACTIVITY_SUSPECTED_AUTOMATION
        );
        assert_eq!(
            classify_engagement_user_agent(Some(
                "Mozilla/5.0 (Windows NT 10.0; Trident/7.0; rv:11.0) like Gecko Edge/12.246"
            )),
            ACTIVITY_SUSPECTED_AUTOMATION
        );
        assert_eq!(
            classify_engagement_user_agent(Some("Mozilla/5.0 (Windows NT 10.0) edge/12.246")),
            ACTIVITY_UNCLASSIFIED,
            "the Edge/12.246 pattern is case-sensitive upstream"
        );
    }

    #[test]
    fn an_open_inside_the_prefetch_window_is_suspected_automation() {
        let sent_at = fixed_time();
        let browser = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)";

        assert_eq!(
            classify_campaign_open(
                Some(sent_at),
                sent_at + chrono::Duration::milliseconds(SCANNER_PREFETCH_WINDOW_MS - 1),
                Some(browser)
            ),
            ACTIVITY_SUSPECTED_AUTOMATION
        );
        assert_eq!(
            classify_campaign_open(
                Some(sent_at),
                sent_at + chrono::Duration::milliseconds(SCANNER_PREFETCH_WINDOW_MS),
                Some(browser)
            ),
            ACTIVITY_UNCLASSIFIED,
            "the window is exclusive at ten seconds"
        );
        assert_eq!(
            classify_campaign_open(None, sent_at, Some(browser)),
            ACTIVITY_UNCLASSIFIED,
            "a delivery that was never sent carries no prefetch evidence"
        );
        assert_eq!(
            classify_campaign_open(Some(sent_at), sent_at, Some("Mozilla/5.0")),
            ACTIVITY_PRIVACY_PROXY,
            "a proxy class wins over the window"
        );
        assert_eq!(
            classify_campaign_open(Some(sent_at), sent_at, Some("curl/8")),
            ACTIVITY_SUSPECTED_AUTOMATION
        );
    }

    #[test]
    fn a_click_throttles_the_requester_before_its_own_link() {
        let delivery_id = Uuid::new_v4();
        let short_link_id = Uuid::new_v4();
        let limits = engagement_throttle_limits(
            &Engagement::Click {
                workspace_id: Uuid::new_v4(),
                delivery_id,
                short_link_id,
            },
            Some("203.0.113.7"),
        );

        assert_eq!(
            limits,
            vec![
                (
                    "campaign-engagement:requester:203.0.113.7".to_string(),
                    ENGAGEMENT_RATE_LIMIT_PER_REQUESTER
                ),
                (
                    format!("campaign-engagement:{delivery_id}:{short_link_id}"),
                    ENGAGEMENT_RATE_LIMIT_PER_LINK
                ),
            ]
        );
    }

    #[test]
    fn an_open_throttles_its_delivery_without_a_requester_bucket() {
        let delivery_id = Uuid::new_v4();
        let limits = engagement_throttle_limits(
            &Engagement::Open {
                workspace_id: Uuid::new_v4(),
                delivery_id,
            },
            Some("203.0.113.7"),
        );

        assert_eq!(
            limits,
            vec![(
                format!("campaign-engagement:{delivery_id}:open"),
                ENGAGEMENT_RATE_LIMIT_PER_LINK
            )]
        );
    }

    #[test]
    fn an_open_token_carries_the_workspace_and_the_delivery_only() {
        let pair = tracking_token(2);
        let identifiers = decode_open_identifiers(&pair).expect("the pair decodes");

        assert_eq!(identifiers.len(), 2);
        assert_eq!(decode_open_identifiers(&tracking_token(3)), None);
        assert_eq!(decode_open_identifiers(""), None);
        assert_eq!(decode_open_identifiers("bad!token"), None);
        assert_eq!(decode_identifiers(&pair), None);
    }

    async fn mint_token(workspace_id: Uuid, payload: &str) -> String {
        let state = state_without_services();
        let raw_key = state
            .config
            .encryption_key
            .clone()
            .unwrap_or_else(|| state.config.app_secret.clone());
        let envelope = encrypt_versioned_for_workspace(&raw_key, Some(workspace_id), payload);

        URL_SAFE_NO_PAD.encode(format!(
            "{workspace_id}{CAMPAIGN_TRACKING_TOKEN_SEPARATOR}{envelope}"
        ))
    }

    async fn test_keys() -> Vec<String> {
        raw_encryption_keys(&state_without_services())
    }

    async fn sealed(issued_at: i64, extra: &str) -> (Uuid, String) {
        let workspace_id = Uuid::new_v4();

        (
            workspace_id,
            mint_token(
                workspace_id,
                &format!(
                    "{{\"workspaceId\":\"{workspace_id}\",\"emailAddress\":\"bob@example.com\",\
                     {extra}\"issuedAt\":{issued_at}}}"
                ),
            )
            .await,
        )
    }

    #[tokio::test]
    async fn a_workspace_sealed_token_round_trips_to_its_payload() {
        let issued_at = now_millis();
        let (workspace_id, token) = sealed(issued_at, "").await;
        let (payload, is_expired) = verify_unsubscribe_token(&test_keys().await, &token, issued_at)
            .expect("a token sealed with the workspace key opens");

        assert_eq!(payload.workspace_id, workspace_id);
        assert_eq!(payload.email_address, "bob@example.com");
        assert!(!payload.is_preview, "an absent preview field is undefined");
        assert!(
            !is_expired,
            "a token issued now sits inside the {UNSUBSCRIBE_TOKEN_MAX_AGE_MS} ms window"
        );
    }

    #[tokio::test]
    async fn the_expiry_window_is_exclusive_at_seven_hundred_thirty_days() {
        let now = now_millis();
        let (_, boundary) = sealed(now - UNSUBSCRIBE_TOKEN_MAX_AGE_MS, "").await;
        let (_, past) = sealed(now - UNSUBSCRIBE_TOKEN_MAX_AGE_MS - 1, "").await;
        let (_payload, at_boundary) =
            verify_unsubscribe_token(&test_keys().await, &boundary, now).expect("boundary opens");
        let (_payload, beyond) =
            verify_unsubscribe_token(&test_keys().await, &past, now).expect("past opens");

        assert!(!at_boundary, "now minus the age is not yet expired");
        assert!(beyond, "one millisecond past the age is expired");
    }

    #[tokio::test]
    async fn a_token_is_rejected_before_decryption_when_its_shape_is_wrong() {
        assert!(!is_well_formed_token(""));
        assert!(!is_well_formed_token("has a space"));
        assert!(!is_well_formed_token("dots.are.not.in.the.alphabet"));
        assert!(!is_well_formed_token(
            &"a".repeat(UNSUBSCRIBE_TOKEN_MAX_LENGTH + 1)
        ));
        assert!(is_well_formed_token(
            &"a".repeat(UNSUBSCRIBE_TOKEN_MAX_LENGTH)
        ));
        assert!(
            verify_unsubscribe_token(&test_keys().await, &"a".repeat(64), now_millis()).is_none(),
            "a well formed alphabet with no envelope separator cannot be verified"
        );
        assert!(verify_unsubscribe_token(&test_keys().await, "bmFobg", now_millis()).is_none());
    }

    #[tokio::test]
    async fn a_payload_naming_another_workspace_is_rejected() {
        let prefix_id = Uuid::new_v4();
        let payload_id = Uuid::new_v4();
        let token = mint_token(
            prefix_id,
            &format!(
                "{{\"workspaceId\":\"{payload_id}\",\"emailAddress\":\"bob@example.com\",\
                 \"issuedAt\":{}}}",
                now_millis()
            ),
        )
        .await;

        assert!(
            verify_unsubscribe_token(&test_keys().await, &token, now_millis()).is_none(),
            "the sealed workspaceId must equal the token prefix"
        );
    }

    #[tokio::test]
    async fn the_preview_field_only_accepts_the_true_literal() {
        let (workspace_id, truthy) = sealed(now_millis(), "\"preview\":true,").await;
        let (payload, _expired) =
            verify_unsubscribe_token(&test_keys().await, &truthy, now_millis())
                .expect("true opens");

        assert_eq!(payload.workspace_id, workspace_id);
        assert!(payload.is_preview);

        let (_, numeric) = sealed(now_millis(), "\"preview\":1,").await;

        assert!(
            verify_unsubscribe_token(&test_keys().await, &numeric, now_millis()).is_none(),
            "zod rejects a preview that is not the true literal"
        );
    }

    #[test]
    fn a_blank_or_missing_schema_field_invalidates_the_payload() {
        let workspace_id = Uuid::new_v4().to_string();
        let now = now_millis();

        assert!(payload_of(&serde_json::json!({
            "workspaceId": "", "emailAddress": "bob@example.com", "issuedAt": now
        }))
        .is_none());
        assert!(payload_of(&serde_json::json!({
            "workspaceId": workspace_id, "emailAddress": "", "issuedAt": now
        }))
        .is_none());
        assert!(
            payload_of(&serde_json::json!({
                "workspaceId": workspace_id, "emailAddress": "bob@example.com"
            }))
            .is_none(),
            "issuedAt is required"
        );
        assert!(
            payload_of(&serde_json::json!({
                "workspaceId": workspace_id, "emailAddress": "bob@example.com", "issuedAt": "1700000000000"
            }))
            .is_none(),
            "a string stamp is not a number"
        );
        assert!(payload_of(&serde_json::json!({
            "workspaceId": "not-a-uuid", "emailAddress": "bob@example.com", "issuedAt": now
        }))
        .is_none());
    }

    #[test]
    fn the_nest_form_body_and_its_json_twin_reach_the_same_shape() {
        let form = parse_unsubscribe_form(
            b"t=abc&unsubscribeTopicId=one&unsubscribeTopicId=&tracking=OPTED_OUT",
        );

        assert_eq!(form.token.as_deref(), Some("abc"));
        assert_eq!(form.topic_ids, vec!["one".to_string(), String::new()]);
        assert_eq!(form.tracking.as_deref(), Some("OPTED_OUT"));

        let json_form = parse_unsubscribe_form(
            br#"{"t":"abc","unsubscribeTopicId":["one","two"],"tracking":"TRACKED"}"#,
        );

        assert_eq!(json_form.token.as_deref(), Some("abc"));
        assert_eq!(
            json_form.topic_ids,
            vec!["one".to_string(), "two".to_string()]
        );
        assert_eq!(json_form.tracking.as_deref(), Some("TRACKED"));

        let single = parse_unsubscribe_form(br#"{"t":"abc","unsubscribeTopicId":"one"}"#);

        assert_eq!(single.topic_ids, vec!["one".to_string()]);
        assert!(single.tracking.is_none());
        assert!(parse_unsubscribe_form(b"").token.is_none());
        assert!(
            parse_unsubscribe_form(br#"{"t":123}"#).token.is_none(),
            "a numeric token is not a string"
        );
        assert!(
            parse_unsubscribe_form(b"{not=form&data").token.is_none(),
            "a body opening with a brace is read as json, never as a form"
        );
    }

    #[test]
    fn kept_topic_ids_drop_blanks_and_duplicates_and_keep_order() {
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let ids = kept_topic_ids(&[
            String::new(),
            "not-a-uuid".to_string(),
            first.to_string(),
            first.to_string(),
            second.to_string(),
        ]);

        assert_eq!(ids, vec![first, second]);
    }

    #[test]
    fn only_the_two_known_tracking_choices_touch_the_tracking_row() {
        assert_eq!(tracking_choice(Some("TRACKED")), Some(false));
        assert_eq!(tracking_choice(Some("OPTED_OUT")), Some(true));
        assert_eq!(tracking_choice(Some("MAYBE")), None);
        assert_eq!(tracking_choice(None), None);
    }

    #[test]
    fn the_suppression_key_is_the_trimmed_lowercase_address() {
        assert_eq!(normalize_email("  Bob@Example.COM "), "bob@example.com");
        assert_eq!(normalize_email(""), "");
    }

    #[test]
    fn the_resubscribe_window_is_strictly_shorter_than_the_token_window() {
        let now = now_millis();
        let fresh = now - RESUBSCRIBE_MAX_AGE_MS;
        let stale = now - RESUBSCRIBE_MAX_AGE_MS - 1;

        assert!(!is_unsubscribe_token_expired(
            fresh,
            now,
            RESUBSCRIBE_MAX_AGE_MS
        ));
        assert!(is_unsubscribe_token_expired(
            stale,
            now,
            RESUBSCRIBE_MAX_AGE_MS
        ));
        assert!(
            !is_unsubscribe_token_expired(stale, now, UNSUBSCRIBE_TOKEN_MAX_AGE_MS),
            "a token that cannot resubscribe is still valid for the unsubscribe itself"
        );
    }

    fn topic(id: Uuid, name: Option<&str>, opted_out: bool) -> TopicState {
        TopicState {
            unsubscribe_topic_id: id,
            topic_name: name.map(str::to_string),
            is_opted_out: opted_out,
        }
    }

    #[test]
    fn the_preferences_page_offers_every_visible_topic_and_the_tracking_choice() {
        let kept = Uuid::new_v4();
        let dropped = Uuid::new_v4();
        let page = preferences_page(
            "tok<en",
            &Sender {
                name: Some("Acme <Sales>".to_string()),
                logo_url: Some("https://cdn/acme.png?a=1&b=2".to_string()),
            },
            "bob@example.com",
            &[
                topic(kept, Some("Newsletter"), false),
                topic(dropped, None, true),
            ],
            Some(&TrackingState {
                is_opted_out: false,
                is_open_enabled: true,
                is_click_enabled: true,
            }),
        );

        assert!(page.contains("<title>Email preferences</title>"));
        assert!(page.contains("<h1>Do you want to unsubscribe?</h1>"));
        assert!(page.contains("<span>Acme &lt;Sales&gt;</span>"));
        assert!(page.contains("src=\"https://cdn/acme.png?a=1&amp;b=2\""));
        assert!(page.contains("Uncheck the emails you no longer want at bob@example.com."));
        assert!(page.contains(&format!("value=\"{kept}\" checked />Newsletter</label>")));
        assert!(page.contains(&format!("value=\"{dropped}\" />Untitled topic</label>")));
        assert!(
            page.contains("value=\"TRACKED\" checked />Keep tracking my opens and clicks</label>")
        );
        assert!(page.contains("value=\"OPTED_OUT\" />Opt out of tracking</label>"));
        assert!(page.contains(&format!(
            "<form method=\"post\" action=\"{UPDATE_PREFERENCES_PATH}\">"
        )));
        assert!(page.contains(&format!(
            "<form method=\"post\" action=\"{UNSUBSCRIBE_ALL_PATH}\">"
        )));
        assert!(page.contains("<p class=\"divider\">Or</p>"));
        assert!(page.contains(">Update</button>"));
        assert!(page.contains(">Unsubscribe all</button>"));
        assert_eq!(
            page.matches("<input type=\"hidden\" name=\"t\" value=\"tok&lt;en\" />")
                .count(),
            2,
            "both forms carry the token field"
        );
    }

    #[test]
    fn a_page_with_nothing_to_pick_collapses_to_one_confirmation() {
        let page = preferences_page(
            "tok",
            &Sender {
                name: None,
                logo_url: None,
            },
            "bob@example.com",
            &[],
            None,
        );

        assert!(page.contains(
            "<p class=\"subtitle\">You will stop receiving these emails at bob@example.com.</p>"
        ));
        assert!(page.contains(&format!(
            "<form method=\"post\" action=\"{UNSUBSCRIBE_ALL_PATH}\">"
        )));
        assert!(page.contains(">Unsubscribe</button>"));
        assert!(!page.contains("<div class=\"sender\">"));
        assert!(!page.contains(">Update</button>"));
        assert!(!page.contains("Email tracking"));
    }

    #[test]
    fn a_tracking_only_page_uses_the_preferences_subtitle_without_topics() {
        let page = preferences_page(
            "tok",
            &Sender {
                name: Some("Acme".to_string()),
                logo_url: None,
            },
            "bob@example.com",
            &[],
            Some(&TrackingState {
                is_opted_out: true,
                is_open_enabled: false,
                is_click_enabled: true,
            }),
        );

        assert!(page.contains("<p class=\"subtitle\">Email preferences for bob@example.com</p>"));
        assert!(page.contains("Acme may record which links you click in its emails."));
        assert!(page.contains("value=\"TRACKED\" />Keep tracking my clicks</label>"));
        assert!(page.contains("value=\"OPTED_OUT\" checked />Opt out of tracking</label>"));
    }

    #[test]
    fn the_tracking_copy_names_only_the_enabled_legs() {
        let copy = |open, click| {
            tracking_copy(&TrackingState {
                is_opted_out: false,
                is_open_enabled: open,
                is_click_enabled: click,
            })
        };

        assert_eq!(
            copy(true, true),
            (
                "when you open its emails and which links you click",
                "Keep tracking my opens and clicks"
            )
        );
        assert_eq!(
            copy(true, false),
            ("when you open its emails", "Keep tracking my opens")
        );
        assert_eq!(
            copy(false, true),
            (
                "which links you click in its emails",
                "Keep tracking my clicks"
            )
        );
    }

    #[test]
    fn an_unnamed_sender_renders_whichever_header_half_exists() {
        assert_eq!(
            sender_header(&Sender {
                name: None,
                logo_url: None
            }),
            ""
        );
        assert_eq!(
            sender_header(&Sender {
                name: Some(String::new()),
                logo_url: Some(String::new())
            }),
            "",
            "an empty string is not a defined sender name upstream"
        );
        assert_eq!(
            sender_header(&Sender {
                name: Some("Acme".to_string()),
                logo_url: None
            }),
            "<div class=\"sender\"><span>Acme</span></div>"
        );
        assert_eq!(
            sender_header(&Sender {
                name: None,
                logo_url: Some("https://cdn/a.png".to_string())
            }),
            "<div class=\"sender\"><img class=\"logo\" src=\"https://cdn/a.png\" alt=\"\" /></div>"
        );
    }

    #[test]
    fn only_a_hard_reason_may_replace_an_existing_suppression() {
        assert!(
            should_escalate(REASON_UNSUBSCRIBE, "COMPLAINT"),
            "a complaint outranks a voluntary unsubscribe"
        );
        assert!(should_escalate(REASON_TRACKING, "BOUNCE"));
        assert!(!should_escalate("BOUNCE", REASON_UNSUBSCRIBE));
        assert!(
            !should_escalate(REASON_UNSUBSCRIBE, REASON_TRACKING),
            "neither side of a soft escalation moves"
        );
        assert!(is_hard_reason("COMPLAINT"));
        assert!(is_hard_reason("BOUNCE"));
        assert!(!is_hard_reason(REASON_UNSUBSCRIBE));
        assert!(!is_hard_reason(REASON_TRACKING));
    }

    #[test]
    fn the_preferences_style_matches_the_upstream_block() {
        assert_eq!(
            PREFERENCES_PAGE_STYLE.len(),
            1_067,
            "the style block is upstream's PAGE_STYLE byte for byte"
        );
        assert!(PREFERENCES_PAGE_STYLE.starts_with(
            "body{font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif;background:#fafafa"
        ));
        assert!(PREFERENCES_PAGE_STYLE.contains(
            ".topic input{width:18px;height:18px;accent-color:color(display-p3 0.276 0.384 0.837)}"
        ));
        assert!(
            PREFERENCES_PAGE_STYLE.contains(".topics{text-align:left;margin:0 0 28px}"),
            "the topic list stays left aligned"
        );
        assert_eq!(
            PREFERENCES_PAGE_STYLE.matches("text-align:center}").count(),
            1,
            "the divider is the only centred rule in the block"
        );
    }

    #[tokio::test]
    async fn an_unreachable_throttle_answers_before_the_token_is_opened() {
        let response = unsubscribe_route(
            State(state_without_services()),
            requester(),
            Method::GET,
            Query(UnsubscribeQuery {
                t: Some("a-token-in-the-right-alphabet".to_string()),
            }),
            OriginalUri(Uri::from_static("/emailing/unsubscribe")),
        )
        .await;
        let (headers, length) = measured(response).await;

        assert_eq!(
            length, 616,
            "the requester bucket is consulted first, so a dead cache answers the server-error page"
        );
        assert_eq!(headers[CONTENT_TYPE], HTML_UTF8);
        assert!(headers.get(REFERRER_POLICY.clone()).is_none());
    }
}

#[cfg(test)]
mod db_tests {
    use super::*;
    use crate::app_billing::test_support::test_database_url;
    use crate::app_billing::test_support::test_redis_url;
    use crate::auth::crypto::encrypt_versioned_for_workspace;
    use crate::query::runner::test_support::drop_workspace;
    use crate::query::runner::test_support::seeded_workspace;
    use crate::query::runner::test_support::SeededWorkspace;
    use crate::query::runner::test_support::DB_TEST_LOCK;
    use axum::body::to_bytes;
    use axum::http::Uri;

    const BROWSER: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36";

    async fn seeded_emailing() -> Option<(SeededWorkspace, AppState)> {
        let database_url = test_database_url()?;
        let redis_url = test_redis_url()?;
        let seeded = seeded_workspace(&database_url).await?;
        let state = AppState {
            redis: redis::Client::open(redis_url).expect("opening the test Redis client"),
            ..seeded.state.clone()
        };

        sqlx::query(
            "UPDATE core.\"workspace\" SET \"isCampaignOpenTrackingEnabled\" = true, \
             \"isCampaignClickTrackingEnabled\" = true WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("enable both tracking legs");

        Some((seeded, state))
    }

    async fn finish(seeded: &SeededWorkspace) {
        let pool = &seeded.state.core_pool;
        let workspace_id = seeded.workspace_id;

        sqlx::query("DELETE FROM core.\"messageView\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(pool)
            .await
            .expect("clean the messageView rows");
        sqlx::query("DELETE FROM core.\"shortLinkClick\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(pool)
            .await
            .expect("clean the shortLinkClick rows");
        sqlx::query("DELETE FROM core.\"unsubscribeTopic\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(pool)
            .await
            .expect("clean the topic rows");
        sqlx::query("DELETE FROM core.\"workspace\" WHERE id = $1")
            .bind(workspace_id)
            .execute(pool)
            .await
            .expect("clean the workspace row");

        drop_workspace(seeded).await;
    }

    async fn insert_delivery(
        state: &AppState,
        workspace_id: Uuid,
        recipient_email: &str,
        sent_at: Option<DateTime<Utc>>,
    ) -> (Uuid, Uuid) {
        let campaign_id = Uuid::new_v4();
        let delivery_id = Uuid::new_v4();
        let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
        let sql = format!(
            "INSERT INTO \"{schema}\".\"campaignDelivery\" \
             (id, \"campaignId\", \"personId\", \"recipientEmail\", \"sentAt\") \
             VALUES ($1, $2, $3, $4, $5)"
        );

        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(delivery_id)
            .bind(campaign_id)
            .bind(Uuid::new_v4())
            .bind(recipient_email)
            .bind(sent_at)
            .execute(&state.core_pool)
            .await
            .expect("insert a campaign delivery");

        (campaign_id, delivery_id)
    }

    async fn insert_short_link(state: &AppState, workspace_id: Uuid, destination: &str) -> Uuid {
        let short_link_id = Uuid::new_v4();
        let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
        let sql = format!(
            "INSERT INTO \"{schema}\".\"shortLink\" \
             (id, \"authoredTemplateUrl\", \"resolvedDestinationUrl\", \"templateAndResolvedUrlHash\") \
             VALUES ($1, $2, $2, $3)"
        );

        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(short_link_id)
            .bind(destination)
            .bind(Uuid::new_v4().to_string())
            .execute(&state.core_pool)
            .await
            .expect("insert a short link");

        short_link_id
    }

    async fn insert_topic(
        state: &AppState,
        workspace_id: Uuid,
        name: &str,
        is_public: bool,
    ) -> Uuid {
        let topic_id = Uuid::new_v4();
        let sql = if is_public {
            "INSERT INTO core.\"unsubscribeTopic\" (id, name, visibility, \"workspaceId\") \
             VALUES ($1, $2, 'PUBLIC', $3)"
        } else {
            "INSERT INTO core.\"unsubscribeTopic\" (id, name, visibility, \"workspaceId\") \
             VALUES ($1, $2, 'PRIVATE', $3)"
        };

        sqlx::query(sql)
            .bind(topic_id)
            .bind(name)
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("insert an unsubscribe topic");

        topic_id
    }

    async fn insert_suppression_row(
        state: &AppState,
        workspace_id: Uuid,
        email: &str,
        reason: &str,
        topic_id: Option<Uuid>,
    ) {
        let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
        let sql = format!(
            "INSERT INTO \"{schema}\".\"messageSuppression\" \
             (id, \"emailAddress\", reason, source, \"providerEventId\", \"unsubscribeTopicId\") \
             VALUES ($1, $2, $3, 'SYSTEM', NULL, $4)"
        );

        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(Uuid::new_v4())
            .bind(email)
            .bind(reason)
            .bind(topic_id)
            .execute(&state.core_pool)
            .await
            .expect("insert a suppression row");
    }

    async fn open_rows(state: &AppState, campaign_id: Uuid) -> Vec<(Uuid, String)> {
        sqlx::query_as(
            "SELECT \"eventId\", \"activityClass\" FROM core.\"messageView\" \
             WHERE \"messageCampaignId\" = $1 ORDER BY \"occurredAt\" ASC, \"eventId\" ASC",
        )
        .bind(campaign_id)
        .fetch_all(&state.core_pool)
        .await
        .expect("read the messageView rows")
    }

    fn classes_of(rows: &[(Uuid, String)]) -> Vec<&str> {
        rows.iter()
            .map(|(_, activity_class)| activity_class.as_str())
            .collect()
    }

    fn sorted_rows(rows: &[(String, Option<Uuid>)]) -> Vec<(String, Option<Uuid>)> {
        let mut sorted = rows.to_vec();

        sorted.sort();
        sorted
    }

    async fn click_rows(state: &AppState, campaign_id: Uuid) -> Vec<(Uuid, Uuid)> {
        sqlx::query_as(
            "SELECT \"eventId\", \"shortLinkId\" FROM core.\"shortLinkClick\" \
             WHERE \"messageCampaignId\" = $1",
        )
        .bind(campaign_id)
        .fetch_all(&state.core_pool)
        .await
        .expect("read the shortLinkClick rows")
    }

    async fn suppressions(
        state: &AppState,
        workspace_id: Uuid,
        email: &str,
    ) -> Vec<(String, Option<Uuid>)> {
        let schema = nudge_core::ids::workspace_schema_name(&workspace_id);
        let sql = format!(
            "SELECT reason, \"unsubscribeTopicId\" FROM \"{schema}\".\"messageSuppression\" \
             WHERE \"emailAddress\" = $1 ORDER BY reason ASC, \"unsubscribeTopicId\" ASC NULLS FIRST"
        );

        sqlx::query_as(sqlx::AssertSqlSafe(sql))
            .bind(email)
            .fetch_all(&state.core_pool)
            .await
            .expect("read the suppression rows")
    }

    fn open_observation(
        workspace_id: Uuid,
        delivery_id: Uuid,
        occurred_at: DateTime<Utc>,
        user_agent: &str,
    ) -> Observation {
        Observation {
            engagement: Engagement::Open {
                workspace_id,
                delivery_id,
            },
            event_id: Uuid::new_v4(),
            occurred_at,
            user_agent: Some(user_agent.to_string()),
        }
    }

    #[tokio::test]
    async fn an_open_writes_one_message_view_row_and_the_dedup_key_absorbs_the_replay() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let (campaign_id, delivery_id) =
            insert_delivery(&state, seeded.workspace_id, "bob@example.com", None).await;
        let observation = open_observation(seeded.workspace_id, delivery_id, Utc::now(), BROWSER);

        record_observation(&state, &observation)
            .await
            .expect("the open leg records");

        assert_eq!(
            classes_of(&open_rows(&state, campaign_id).await),
            vec![ACTIVITY_UNCLASSIFIED]
        );

        record_observation(&state, &observation)
            .await
            .expect("the replay records");

        assert_eq!(
            open_rows(&state, campaign_id).await.len(),
            1,
            "the second insert hit PK_messageView_engagement_key and was dropped"
        );

        let fresh = open_observation(seeded.workspace_id, delivery_id, Utc::now(), BROWSER);

        record_observation(&state, &fresh)
            .await
            .expect("a distinct event records");

        assert_eq!(
            open_rows(&state, campaign_id).await.len(),
            2,
            "eventId is part of the dedup key, so a new event is a new row"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn a_click_writes_its_short_link_row() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let (campaign_id, delivery_id) =
            insert_delivery(&state, seeded.workspace_id, "bob@example.com", None).await;
        let short_link_id = Uuid::new_v4();
        let observation = Observation {
            engagement: Engagement::Click {
                workspace_id: seeded.workspace_id,
                delivery_id,
                short_link_id,
            },
            event_id: Uuid::new_v4(),
            occurred_at: Utc::now(),
            user_agent: Some("curl/8.7.1".to_string()),
        };

        record_observation(&state, &observation)
            .await
            .expect("the click leg records");
        record_observation(&state, &observation)
            .await
            .expect("the click replay records");

        let rows = click_rows(&state, campaign_id).await;

        assert_eq!(
            rows.len(),
            1,
            "the replay collided with PK_shortLinkClick_engagement_key"
        );
        assert_eq!(rows[0].1, short_link_id);

        let other_link = Uuid::new_v4();
        let second = Observation {
            engagement: Engagement::Click {
                workspace_id: seeded.workspace_id,
                delivery_id,
                short_link_id: other_link,
            },
            event_id: Uuid::new_v4(),
            occurred_at: observation.occurred_at,
            user_agent: observation.user_agent.clone(),
        };

        record_observation(&state, &second)
            .await
            .expect("a second link records");

        assert_eq!(
            click_rows(&state, campaign_id).await.len(),
            2,
            "shortLinkId is part of the dedup key, so another link is another row"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn the_click_route_records_before_it_redirects() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let (campaign_id, delivery_id) =
            insert_delivery(&state, seeded.workspace_id, "bob@example.com", None).await;
        let destination = "https://example.com/pricing";
        let short_link_id = insert_short_link(&state, seeded.workspace_id, destination).await;
        let token = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}.{}",
            seeded.workspace_id, delivery_id, short_link_id
        ));
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(BROWSER));

        let response = tracked_link_route(
            State(state.clone()),
            ConnectInfo(SocketAddr::from(([203, 0, 113, 9], 49_312))),
            headers,
            Method::GET,
            Path(token),
            OriginalUri(Uri::from_static("/emailing/c/placeholder")),
        )
        .await;

        assert_eq!(response.status(), StatusCode::FOUND);
        assert_eq!(response.headers()[LOCATION], destination);

        let rows = click_rows(&state, campaign_id).await;

        assert_eq!(
            rows.len(),
            1,
            "the click route recorded once for a request it answered with a redirect"
        );
        assert_eq!(
            rows[0].1, short_link_id,
            "the row is keyed to the shortLink the route resolved"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn the_pixel_route_answers_the_gif_after_writing_the_row() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let (campaign_id, delivery_id) =
            insert_delivery(&state, seeded.workspace_id, "bob@example.com", None).await;
        let token = URL_SAFE_NO_PAD.encode(format!("{}.{}", seeded.workspace_id, delivery_id));
        let mut headers = HeaderMap::new();
        headers.insert(USER_AGENT, HeaderValue::from_static(BROWSER));

        let response = open_pixel_route(
            State(state.clone()),
            ConnectInfo(SocketAddr::from(([203, 0, 113, 10], 49_313))),
            headers,
            Method::GET,
            Path(token),
            OriginalUri(Uri::from_static("/emailing/o/placeholder")),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_TYPE], "image/gif");
        assert_eq!(response.headers()[CONTENT_LENGTH], "42");

        let body = to_bytes(response.into_body(), usize::MAX)
            .await
            .expect("read the pixel");

        assert_eq!(
            body.len(),
            42,
            "the open leg answers the same gif byte-for-byte whether or not it recorded"
        );
        assert_eq!(
            classes_of(&open_rows(&state, campaign_id).await),
            vec![ACTIVITY_UNCLASSIFIED],
            "the pixel route records the open it answers"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn an_unknown_delivery_and_a_disabled_leg_record_nothing() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let (campaign_id, delivery_id) =
            insert_delivery(&state, seeded.workspace_id, "bob@example.com", None).await;

        record_observation(
            &state,
            &open_observation(seeded.workspace_id, Uuid::new_v4(), Utc::now(), BROWSER),
        )
        .await
        .expect("an unknown delivery is not an error");
        assert!(open_rows(&state, campaign_id).await.is_empty());

        sqlx::query(
            "UPDATE core.\"workspace\" SET \"isCampaignOpenTrackingEnabled\" = false WHERE id = $1",
        )
        .bind(seeded.workspace_id)
        .execute(&state.core_pool)
        .await
        .expect("disable the open leg");

        record_observation(
            &state,
            &open_observation(seeded.workspace_id, delivery_id, Utc::now(), BROWSER),
        )
        .await
        .expect("a disabled leg is not an error");

        assert!(
            open_rows(&state, campaign_id).await.is_empty(),
            "the open leg only records while the workspace enables it"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn a_tracking_opt_out_drops_the_capture() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let (campaign_id, delivery_id) =
            insert_delivery(&state, seeded.workspace_id, "  Bob@Example.com ", None).await;

        insert_suppression_row(
            &state,
            seeded.workspace_id,
            "bob@example.com",
            REASON_TRACKING,
            None,
        )
        .await;

        record_observation(
            &state,
            &open_observation(seeded.workspace_id, delivery_id, Utc::now(), BROWSER),
        )
        .await
        .expect("an opted out recipient is not an error");

        assert!(
            open_rows(&state, campaign_id).await.is_empty(),
            "the TRACKING suppression wins before the engagement row"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn an_open_inside_the_prefetch_window_lands_in_the_automation_class() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let occurred_at = Utc::now();
        let sent_at = occurred_at - chrono::Duration::milliseconds(SCANNER_PREFETCH_WINDOW_MS / 2);
        let (campaign_id, delivery_id) = insert_delivery(
            &state,
            seeded.workspace_id,
            "bob@example.com",
            Some(sent_at),
        )
        .await;

        record_observation(
            &state,
            &open_observation(seeded.workspace_id, delivery_id, occurred_at, BROWSER),
        )
        .await
        .expect("the prefetch open records");

        assert_eq!(
            classes_of(&open_rows(&state, campaign_id).await),
            vec![ACTIVITY_SUSPECTED_AUTOMATION]
        );

        let proxy_at = occurred_at + chrono::Duration::seconds(60);

        record_observation(
            &state,
            &open_observation(seeded.workspace_id, delivery_id, proxy_at, "Mozilla/5.0"),
        )
        .await
        .expect("the proxy open records");

        assert_eq!(
            classes_of(&open_rows(&state, campaign_id).await)
                .last()
                .copied(),
            Some(ACTIVITY_PRIVACY_PROXY),
            "a late open from a privacy proxy keeps its class, not the window"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn unsubscribing_from_everything_writes_one_global_suppression_row() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };

        unsubscribe_from_everything(&state, seeded.workspace_id, "  Bob@Example.COM ")
            .await
            .expect("the first unsubscribe settles");
        unsubscribe_from_everything(&state, seeded.workspace_id, "bob@example.com")
            .await
            .expect("the replay settles through the conflict path");

        let rows = suppressions(&state, seeded.workspace_id, "bob@example.com").await;

        assert_eq!(
            rows,
            vec![(REASON_UNSUBSCRIBE.to_string(), None)],
            "the normalized address keeps one global row guarded by \
             IDX_UNIQUE_14866214efbeb5ae8a79feac12d"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn set_topic_opt_outs_suppresses_dropped_topics_and_lifts_kept_ones() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let kept = insert_topic(&state, seeded.workspace_id, "Product", true).await;
        let dropped = insert_topic(&state, seeded.workspace_id, "Digest", true).await;
        let hidden = insert_topic(&state, seeded.workspace_id, "Internal", false).await;
        let email = "bob@example.com";

        set_topic_opt_outs(&state, seeded.workspace_id, email, &[hidden], true)
            .await
            .expect("the first save settles");

        let after_drop = suppressions(&state, seeded.workspace_id, email).await;
        let expected_drop = vec![
            (REASON_UNSUBSCRIBE.to_string(), Some(dropped)),
            (REASON_UNSUBSCRIBE.to_string(), Some(kept)),
        ];

        assert_eq!(
            sorted_rows(&after_drop),
            sorted_rows(&expected_drop),
            "a topic id outside the public set is not a kept topic"
        );
        assert_eq!(
            after_drop.len(),
            expected_drop.len(),
            "no third suppression row appeared"
        );

        set_topic_opt_outs(&state, seeded.workspace_id, email, &[kept], true)
            .await
            .expect("the resubscribe save settles");

        let after_keep = suppressions(&state, seeded.workspace_id, email).await;

        assert_eq!(
            after_keep,
            vec![(REASON_UNSUBSCRIBE.to_string(), Some(dropped))],
            "the kept topic was lifted while the unchecked one stayed suppressed"
        );

        unsubscribe_from_everything(&state, seeded.workspace_id, email)
            .await
            .expect("the global unsubscribe settles");
        set_topic_opt_outs(&state, seeded.workspace_id, email, &[kept], false)
            .await
            .expect("a save inside the token age but past the resubscribe age settles");

        let after_global = suppressions(&state, seeded.workspace_id, email).await;

        assert!(
            after_global.contains(&(REASON_UNSUBSCRIBE.to_string(), None)),
            "canResubscribe=false must not lift the global row: {after_global:?}"
        );
        assert!(
            after_global.contains(&(REASON_UNSUBSCRIBE.to_string(), Some(dropped))),
            "the unchecked topic is re-suppressed even without a resubscribe"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn a_global_suppression_opts_out_every_public_topic_in_the_state() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let first = insert_topic(&state, seeded.workspace_id, "Product", true).await;
        let second = insert_topic(&state, seeded.workspace_id, "Digest", true).await;
        insert_topic(&state, seeded.workspace_id, "Internal", false).await;

        let states =
            topic_opt_out_state(&state.core_pool, seeded.workspace_id, " bob@example.com ")
                .await
                .expect("the opt out state reads");

        assert_eq!(
            states
                .iter()
                .map(|topic| topic.topic_name.as_deref())
                .collect::<Vec<_>>(),
            vec![Some("Digest"), Some("Product")],
            "the state is the public topics ordered by name"
        );
        assert!(
            states.iter().all(|topic| !topic.is_opted_out),
            "nothing is opted out yet"
        );

        unsubscribe_from_everything(&state, seeded.workspace_id, "bob@example.com")
            .await
            .expect("the global unsubscribe settles");

        let after = topic_opt_out_state(&state.core_pool, seeded.workspace_id, "bob@example.com")
            .await
            .expect("the opt out state reads again");

        assert!(
            after.iter().all(|topic| topic.is_opted_out),
            "the global row opts out every topic"
        );
        assert_eq!(after[0].unsubscribe_topic_id, second);
        assert_eq!(after[1].unsubscribe_topic_id, first);

        insert_suppression_row(
            &state,
            seeded.workspace_id,
            "other@example.com",
            REASON_UNSUBSCRIBE,
            Some(first),
        )
        .await;

        let scoped =
            topic_opt_out_state(&state.core_pool, seeded.workspace_id, "other@example.com")
                .await
                .expect("the scoped opt out reads");

        assert_eq!(
            scoped
                .iter()
                .map(|topic| (topic.unsubscribe_topic_id, topic.is_opted_out))
                .collect::<Vec<_>>(),
            vec![(second, false), (first, true)],
            "a topic scoped row leaves the other topics subscribed"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn a_sealed_token_renders_the_preferences_page_over_the_seeded_workspace() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let topic_id = insert_topic(&state, seeded.workspace_id, "Product", true).await;
        let email = "bob@example.com";
        let issued_at = now_millis();
        let raw_key = state
            .config
            .encryption_key
            .clone()
            .unwrap_or_else(|| state.config.app_secret.clone());
        let token = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}",
            seeded.workspace_id,
            encrypt_versioned_for_workspace(
                &raw_key,
                Some(seeded.workspace_id),
                &format!(
                    "{{\"workspaceId\":\"{}\",\"emailAddress\":\"{email}\",\"issuedAt\":{issued_at}}}",
                    seeded.workspace_id
                ),
            )
        ));
        let addr = SocketAddr::from(([203, 0, 113, 7], 51_423));

        let response = unsubscribe_route(
            State(state.clone()),
            ConnectInfo(addr),
            Method::GET,
            Query(UnsubscribeQuery {
                t: Some(token.clone()),
            }),
            OriginalUri(Uri::from_static("/emailing/unsubscribe")),
        )
        .await;

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[CONTENT_TYPE], HTML_UTF8);
        let page = String::from_utf8(
            to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("read the page")
                .to_vec(),
        )
        .expect("utf8 page");

        assert!(page.contains("<h1>Do you want to unsubscribe?</h1>"));
        assert!(page.contains("Uncheck the emails you no longer want at bob@example.com."));
        assert!(page.contains(&format!("value=\"{topic_id}\" checked />Product</label>")));

        let posted = unsubscribe_all_route(
            State(state.clone()),
            ConnectInfo(addr),
            Method::POST,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/all")),
            Bytes::from(format!("t={token}")),
        )
        .await;

        assert_eq!(posted.status(), StatusCode::OK);
        let body = String::from_utf8(
            to_bytes(posted.into_body(), usize::MAX)
                .await
                .expect("read the result")
                .to_vec(),
        )
        .expect("utf8 result");

        assert!(body.contains("<title>You have been unsubscribed</title>"));
        assert_eq!(
            suppressions(&state, seeded.workspace_id, email).await,
            vec![(REASON_UNSUBSCRIBE.to_string(), None)],
            "the one-shot unsubscribe wrote the global suppression row"
        );

        let saved = unsubscribe_preferences_route(
            State(state.clone()),
            ConnectInfo(addr),
            Method::POST,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/preferences")),
            Bytes::from(format!("t={token}&unsubscribeTopicId={topic_id}")),
        )
        .await;

        assert_eq!(saved.status(), StatusCode::OK);
        assert!(
            suppressions(&state, seeded.workspace_id, email)
                .await
                .is_empty(),
            "the kept topic lifted the global row inside the resubscribe window"
        );

        let preview = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}",
            seeded.workspace_id,
            encrypt_versioned_for_workspace(
                &raw_key,
                Some(seeded.workspace_id),
                &format!(
                    "{{\"workspaceId\":\"{}\",\"emailAddress\":\"{email}\",\"preview\":true,\
                     \"issuedAt\":{}}}",
                    seeded.workspace_id,
                    now_millis()
                ),
            )
        ));

        let previewed = unsubscribe_all_route(
            State(state.clone()),
            ConnectInfo(addr),
            Method::POST,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/all")),
            Bytes::from(format!("t={preview}")),
        )
        .await;

        let preview_body = String::from_utf8(
            to_bytes(previewed.into_body(), usize::MAX)
                .await
                .expect("read the preview")
                .to_vec(),
        )
        .expect("utf8 preview");

        assert!(preview_body.contains("<title>Preview</title>"));
        assert!(preview_body.contains("This is a preview — no changes were saved."));
        assert!(
            suppressions(&state, seeded.workspace_id, email)
                .await
                .is_empty(),
            "a preview token performs no write"
        );

        let one_click = unsubscribe_route(
            State(state.clone()),
            ConnectInfo(addr),
            Method::POST,
            Query(UnsubscribeQuery { t: Some(preview) }),
            OriginalUri(Uri::from_static("/emailing/unsubscribe")),
        )
        .await;
        let one_click_body = to_bytes(one_click.into_body(), usize::MAX)
            .await
            .expect("read the one click body");

        assert!(
            one_click_body.is_empty(),
            "the one click POST answers an empty 200"
        );

        let expired = URL_SAFE_NO_PAD.encode(format!(
            "{}.{}",
            seeded.workspace_id,
            encrypt_versioned_for_workspace(
                &raw_key,
                Some(seeded.workspace_id),
                &format!(
                    "{{\"workspaceId\":\"{}\",\"emailAddress\":\"{email}\",\"issuedAt\":{}}}",
                    seeded.workspace_id,
                    issued_at - UNSUBSCRIBE_TOKEN_MAX_AGE_MS - 1
                ),
            )
        ));

        let collapsed = unsubscribe_route(
            State(state.clone()),
            ConnectInfo(addr),
            Method::GET,
            Query(UnsubscribeQuery {
                t: Some(expired.clone()),
            }),
            OriginalUri(Uri::from_static("/emailing/unsubscribe")),
        )
        .await;

        assert_eq!(collapsed.status(), StatusCode::OK);
        let collapsed_body = String::from_utf8(
            to_bytes(collapsed.into_body(), usize::MAX)
                .await
                .expect("read the collapsed page")
                .to_vec(),
        )
        .expect("utf8 page");

        assert!(
            collapsed_body.contains("You will stop receiving these emails at bob@example.com."),
            "an expired token still renders, collapsed to the one-shot form"
        );
        assert!(
            !collapsed_body.contains(&format!("value=\"{topic_id}\"")),
            "the collapsed page shows no topic checkboxes"
        );

        let expired_save = unsubscribe_preferences_route(
            State(state.clone()),
            ConnectInfo(addr),
            Method::POST,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/preferences")),
            Bytes::from(format!("t={expired}&unsubscribeTopicId={topic_id}")),
        )
        .await;

        assert_eq!(
            expired_save.status(),
            StatusCode::BAD_REQUEST,
            "the preferences POST rejects a token past its 730 day age"
        );
        assert!(
            suppressions(&state, seeded.workspace_id, email)
                .await
                .is_empty(),
            "the expired rejection happens before any write"
        );

        let expired_all = unsubscribe_all_route(
            State(state.clone()),
            ConnectInfo(addr),
            Method::POST,
            OriginalUri(Uri::from_static("/emailing/unsubscribe/all")),
            Bytes::from(format!("t={expired}")),
        )
        .await;

        assert_eq!(
            expired_all.status(),
            StatusCode::OK,
            "the one-shot unsubscribe ignores token age, as the reference does"
        );
        assert_eq!(
            suppressions(&state, seeded.workspace_id, email).await,
            vec![(REASON_UNSUBSCRIBE.to_string(), None)],
            "the expired one-shot POST still wrote the global row"
        );

        finish(&seeded).await;
    }

    #[tokio::test]
    async fn an_exhausted_requester_bucket_answers_the_rate_limited_page() {
        let _guard = DB_TEST_LOCK.lock().await;
        let Some((seeded, state)) = seeded_emailing().await else {
            return;
        };
        let addr = SocketAddr::from(([203, 0, 113, 9], 51_423));
        let key = requester_throttle_key(&addr);

        for _ in 0..UNSUBSCRIBE_RATE_LIMIT {
            let admitted = throttle(
                &state,
                &key,
                UNSUBSCRIBE_RATE_LIMIT,
                UNSUBSCRIBE_RATE_WINDOW_MS,
            )
            .await;
            assert!(
                matches!(admitted, Throttle::Admitted),
                "the bucket admits {UNSUBSCRIBE_RATE_LIMIT} requests per window, got {admitted:?}"
            );
        }

        let mut seed_conn = state
            .redis
            .get_multiplexed_async_connection()
            .await
            .expect("test redis");
        let (seconds, micros): (i64, i64) = redis::cmd("TIME")
            .query_async(&mut seed_conn)
            .await
            .expect("the test redis clock");
        let future_refill_at = seconds * 1000 + micros / 1000 + 3_600_000;
        let _: u64 = redis::cmd("HSET")
            .arg(throttled_cache_key(&key))
            .arg("t")
            .arg("0")
            .arg("ts")
            .arg(future_refill_at.to_string())
            .query_async(&mut seed_conn)
            .await
            .expect("seeding the exhausted bucket");

        let after_burst = throttle(
            &state,
            &key,
            UNSUBSCRIBE_RATE_LIMIT,
            UNSUBSCRIBE_RATE_WINDOW_MS,
        )
        .await;
        assert!(
            matches!(after_burst, Throttle::Limited),
            "the request after the burst is refused, got {after_burst:?}"
        );

        let response = unsubscribe_route(
            State(state.clone()),
            ConnectInfo(addr),
            Method::GET,
            Query(UnsubscribeQuery {
                t: Some("a-token-in-the-right-alphabet".to_string()),
            }),
            OriginalUri(Uri::from_static("/emailing/unsubscribe")),
        )
        .await;

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        let body = String::from_utf8(
            to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("read the throttled page")
                .to_vec(),
        )
        .expect("utf8 body");

        assert!(body.contains("<title>Too many requests</title>"));

        let mut conn = state
            .redis
            .get_multiplexed_async_connection()
            .await
            .expect("test redis");
        let _: u64 = redis::cmd("DEL")
            .arg(throttled_cache_key(&key))
            .query_async(&mut conn)
            .await
            .expect("dropping the bucket");

        finish(&seeded).await;
    }
}
