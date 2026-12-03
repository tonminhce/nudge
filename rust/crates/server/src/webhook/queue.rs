use std::fmt;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use redis::aio::MultiplexedConnection;
use redis::Client;
use redis::Script;
use serde::Deserialize;
use serde::Serialize;

use crate::webhook::dispatch::{
    PreparedMetadataEvent, PreparedRecordEvent, PreparedWebhookDelivery,
};

pub const WEBHOOK_QUEUE_PREFIX: &str = "nudge:webhook:delivery:v1";
pub const WEBHOOK_QUEUE_POLL_INTERVAL_MS: u64 = 250;
pub const WEBHOOK_QUEUE_LEASE_MS: u64 = 30_000;
pub const WEBHOOK_QUEUE_RECEIPT_TTL_MS: u64 = 7 * 24 * 60 * 60 * 1_000;
pub const WEBHOOK_MAX_ATTEMPTS: u32 = 4;
pub const WEBHOOK_RETRY_INITIAL_DELAY_MS: u64 = 1_000;
pub const WEBHOOK_RETRY_MAX_DELAY_MS: u64 = 60_000;

const ENQUEUE_SCRIPT: &str = r#"
if redis.call('EXISTS', KEYS[2]) == 1 or redis.call('HEXISTS', KEYS[1], ARGV[1]) == 1 then
  return 0
end
redis.call('HSET', KEYS[1], ARGV[1], ARGV[2])
redis.call('HSET', KEYS[4], ARGV[1], 0)
redis.call('ZADD', KEYS[3], ARGV[3], ARGV[1])
return 1
"#;

const CLAIM_SCRIPT: &str = r#"
local due = redis.call('ZRANGEBYSCORE', KEYS[4], '-inf', ARGV[1], 'LIMIT', 0, 1)
if #due == 0 then
  return nil
end
local id = due[1]
local raw = redis.call('HGET', KEYS[1], id)
if not raw then
  redis.call('ZREM', KEYS[4], id)
  redis.call('HDEL', KEYS[2], id)
  redis.call('HDEL', KEYS[3], id)
  return nil
end
local attempts = tonumber(redis.call('HGET', KEYS[2], id)) or 0
if redis.call('HEXISTS', KEYS[3], id) == 1 then
  attempts = redis.call('HINCRBY', KEYS[2], id, 1)
end
redis.call('HSET', KEYS[2], id, attempts)
redis.call('HSET', KEYS[3], id, ARGV[3])
redis.call('ZADD', KEYS[4], tonumber(ARGV[1]) + tonumber(ARGV[2]), id)
return { id, raw, attempts }
"#;

const RELEASE_SCRIPT: &str = r#"
if redis.call('HEXISTS', KEYS[1], ARGV[1]) == 0 then
  return 0
end
if redis.call('HGET', KEYS[3], ARGV[1]) ~= ARGV[2] then
  return 0
end
if ARGV[5] == 'retry' then
  redis.call('HINCRBY', KEYS[2], ARGV[1], 1)
end
redis.call('HDEL', KEYS[3], ARGV[1])
redis.call('ZADD', KEYS[4], tonumber(ARGV[3]) + tonumber(ARGV[4]), ARGV[1])
return 1
"#;

const FINISH_SCRIPT: &str = r#"
if redis.call('HEXISTS', KEYS[1], ARGV[1]) == 0 then
  return 0
end
if redis.call('HGET', KEYS[3], ARGV[1]) ~= ARGV[2] then
  return 0
end
redis.call('HDEL', KEYS[1], ARGV[1])
redis.call('ZREM', KEYS[4], ARGV[1])
redis.call('HDEL', KEYS[2], ARGV[1])
redis.call('HDEL', KEYS[3], ARGV[1])
redis.call('SET', KEYS[5], ARGV[3], 'PX', ARGV[4])
return 1
"#;

const DISCARD_SCRIPT: &str = r#"
if redis.call('HEXISTS', KEYS[1], ARGV[1]) == 0 then
  return 0
end
if redis.call('HGET', KEYS[3], ARGV[1]) ~= ARGV[2] then
  return 0
end
redis.call('HDEL', KEYS[1], ARGV[1])
redis.call('ZREM', KEYS[4], ARGV[1])
redis.call('HDEL', KEYS[2], ARGV[1])
redis.call('HDEL', KEYS[3], ARGV[1])
return 1
"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueuedWebhookState {
    Pending,
    Active,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedWebhookJob {
    pub id: String,
    pub workspace_id: String,
    pub webhook_id: String,
    pub event_name: String,
    pub delivery: PreparedWebhookDelivery,
    #[serde(default, skip_serializing_if = "is_false")]
    pub rate_limit_admitted: bool,
    #[serde(skip)]
    pub attempts: u32,
    #[serde(skip, default = "pending_state")]
    pub state: QueuedWebhookState,
    #[serde(skip)]
    pub lease_token: Option<String>,
    #[serde(skip)]
    pub lease_until: Option<u64>,
}

fn is_false(value: &bool) -> bool {
    !value
}

fn pending_state() -> QueuedWebhookState {
    QueuedWebhookState::Pending
}

impl QueuedWebhookJob {
    fn new(event: &PreparedRecordEvent) -> Self {
        Self::with_rate_limit_admission(event, false)
    }

    fn new_admitted(event: &PreparedRecordEvent) -> Self {
        Self::with_rate_limit_admission(event, true)
    }

    fn with_rate_limit_admission(event: &PreparedRecordEvent, rate_limit_admitted: bool) -> Self {
        Self {
            id: event.delivery_id.clone(),
            workspace_id: event.workspace_id.clone(),
            webhook_id: event.webhook_id.clone(),
            event_name: event.event_name.clone(),
            delivery: PreparedWebhookDelivery::Record(event.delivery.clone()),
            rate_limit_admitted,
            attempts: 0,
            state: QueuedWebhookState::Pending,
            lease_token: None,
            lease_until: None,
        }
    }

    fn new_metadata(event: &PreparedMetadataEvent) -> Self {
        Self {
            id: event.delivery_id.clone(),
            workspace_id: event.workspace_id.clone(),
            webhook_id: event.webhook_id.clone(),
            event_name: event.event_name.clone(),
            delivery: PreparedWebhookDelivery::Metadata(event.delivery.clone()),
            rate_limit_admitted: true,
            attempts: 0,
            state: QueuedWebhookState::Pending,
            lease_token: None,
            lease_until: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClaimedWebhookJob {
    pub lease_token: String,
    pub job: QueuedWebhookJob,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WebhookEnqueueCounts {
    pub enqueued: usize,
    pub duplicates: usize,
}

#[derive(Debug)]
pub enum WebhookQueueError {
    Redis(String),
    InvalidJob,
}

impl fmt::Display for WebhookQueueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Redis(message) => write!(formatter, "WEBHOOK_QUEUE_FAILED: {message}"),
            Self::InvalidJob => formatter.write_str("WEBHOOK_QUEUE_FAILED: invalid queued job"),
        }
    }
}

impl WebhookQueueError {
    pub fn log_kind(&self) -> &'static str {
        match self {
            Self::Redis(_) => "redis",
            Self::InvalidJob => "invalid_job",
        }
    }
}

impl std::error::Error for WebhookQueueError {}

impl From<redis::RedisError> for WebhookQueueError {
    fn from(error: redis::RedisError) -> Self {
        Self::Redis(error.to_string())
    }
}

pub struct RedisWebhookQueue {
    client: Client,
    prefix: String,
}

impl RedisWebhookQueue {
    pub fn new(client: Client) -> Self {
        Self::with_prefix(
            client,
            crate::queue::consumer::namespaced(WEBHOOK_QUEUE_PREFIX),
        )
    }

    pub fn with_prefix(client: Client, prefix: String) -> Self {
        Self { client, prefix }
    }

    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    pub fn jobs_key(&self) -> String {
        format!("{}:jobs", self.prefix)
    }

    pub fn due_key(&self) -> String {
        format!("{}:due", self.prefix)
    }

    pub fn attempts_key(&self) -> String {
        format!("{}:attempts", self.prefix)
    }

    pub fn leases_key(&self) -> String {
        format!("{}:leases", self.prefix)
    }

    pub fn receipt_key(&self, id: &str) -> String {
        format!("{}:receipt:{id}", self.prefix)
    }

    pub async fn connection(&self) -> Result<MultiplexedConnection, WebhookQueueError> {
        self.client
            .get_multiplexed_async_connection()
            .await
            .map_err(WebhookQueueError::from)
    }

    pub async fn enqueue_many(
        &self,
        events: &[PreparedRecordEvent],
    ) -> Result<WebhookEnqueueCounts, WebhookQueueError> {
        if events.is_empty() {
            return Ok(WebhookEnqueueCounts::default());
        }

        let mut connection = self.connection().await?;
        self.enqueue_many_with_connection(&mut connection, events, unix_millis())
            .await
    }

    pub async fn enqueue_many_admitted(
        &self,
        events: &[PreparedRecordEvent],
    ) -> Result<WebhookEnqueueCounts, WebhookQueueError> {
        if events.is_empty() {
            return Ok(WebhookEnqueueCounts::default());
        }

        let mut connection = self.connection().await?;
        self.enqueue_many_admitted_with_connection(&mut connection, events, unix_millis())
            .await
    }

    pub async fn enqueue_metadata_many(
        &self,
        events: &[PreparedMetadataEvent],
    ) -> Result<WebhookEnqueueCounts, WebhookQueueError> {
        if events.is_empty() {
            return Ok(WebhookEnqueueCounts::default());
        }

        let mut connection = self.connection().await?;
        self.enqueue_metadata_many_with_connection(&mut connection, events, unix_millis())
            .await
    }

    pub async fn enqueue_many_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        events: &[PreparedRecordEvent],
        now_ms: u64,
    ) -> Result<WebhookEnqueueCounts, WebhookQueueError> {
        let jobs = events.iter().map(QueuedWebhookJob::new).collect::<Vec<_>>();
        self.enqueue_jobs_with_connection(connection, &jobs, now_ms)
            .await
    }

    pub async fn enqueue_many_admitted_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        events: &[PreparedRecordEvent],
        now_ms: u64,
    ) -> Result<WebhookEnqueueCounts, WebhookQueueError> {
        let jobs = events
            .iter()
            .map(QueuedWebhookJob::new_admitted)
            .collect::<Vec<_>>();
        self.enqueue_jobs_with_connection(connection, &jobs, now_ms)
            .await
    }

    pub async fn enqueue_metadata_many_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        events: &[PreparedMetadataEvent],
        now_ms: u64,
    ) -> Result<WebhookEnqueueCounts, WebhookQueueError> {
        let jobs = events
            .iter()
            .map(QueuedWebhookJob::new_metadata)
            .collect::<Vec<_>>();
        self.enqueue_jobs_with_connection(connection, &jobs, now_ms)
            .await
    }

    async fn enqueue_jobs_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        jobs: &[QueuedWebhookJob],
        now_ms: u64,
    ) -> Result<WebhookEnqueueCounts, WebhookQueueError> {
        if jobs.is_empty() {
            return Ok(WebhookEnqueueCounts::default());
        }

        let mut counts = WebhookEnqueueCounts::default();
        let script = Script::new(ENQUEUE_SCRIPT);

        for job in jobs {
            validate_queued_job(job)?;
            let payload = serde_json::to_vec(job).map_err(|_| WebhookQueueError::InvalidJob)?;
            let inserted: u8 = script
                .key(self.jobs_key())
                .key(self.receipt_key(&job.id))
                .key(self.due_key())
                .key(self.attempts_key())
                .arg(&job.id)
                .arg(payload)
                .arg(now_ms)
                .invoke_async(connection)
                .await?;

            if inserted == 1 {
                counts.enqueued += 1;
            } else {
                counts.duplicates += 1;
            }
        }

        Ok(counts)
    }

    pub async fn claim_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        now_ms: u64,
        lease_ms: u64,
        lease_token: String,
    ) -> Result<Option<ClaimedWebhookJob>, WebhookQueueError> {
        let claimed: Option<(String, String, u32)> = Script::new(CLAIM_SCRIPT)
            .key(self.jobs_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .key(self.due_key())
            .arg(now_ms)
            .arg(lease_ms)
            .arg(&lease_token)
            .invoke_async(connection)
            .await?;

        let Some((id, raw, attempts)) = claimed else {
            return Ok(None);
        };
        let invalid_id = !valid_delivery_id(&id);
        let job = if invalid_id {
            None
        } else {
            serde_json::from_slice::<QueuedWebhookJob>(raw.as_bytes()).ok()
        };
        if job.as_ref().is_none_or(|job| {
            job.id != id
                || job.webhook_id.is_empty()
                || job.workspace_id != job.delivery.workspace_id()
                || job.event_name != job.delivery.event_name()
        }) {
            self.discard_claimed_id(connection, &id, &lease_token)
                .await?;
            return Err(WebhookQueueError::InvalidJob);
        }
        let mut job = job.expect("validated queued job");
        job.attempts = attempts;
        job.state = QueuedWebhookState::Active;
        job.lease_token = Some(lease_token.clone());
        job.lease_until = Some(now_ms.saturating_add(lease_ms));

        Ok(Some(ClaimedWebhookJob { lease_token, job }))
    }

    pub async fn release_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedWebhookJob,
        now_ms: u64,
        delay_ms: u64,
        increment_attempts: bool,
    ) -> Result<bool, WebhookQueueError> {
        let released: u8 = Script::new(RELEASE_SCRIPT)
            .key(self.jobs_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .key(self.due_key())
            .arg(&claimed.job.id)
            .arg(&claimed.lease_token)
            .arg(now_ms)
            .arg(delay_ms)
            .arg(if increment_attempts { "retry" } else { "defer" })
            .invoke_async(connection)
            .await?;

        Ok(released == 1)
    }

    async fn discard_claimed_id(
        &self,
        connection: &mut MultiplexedConnection,
        id: &str,
        lease_token: &str,
    ) -> Result<bool, WebhookQueueError> {
        let discarded: u8 = Script::new(DISCARD_SCRIPT)
            .key(self.jobs_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .key(self.due_key())
            .arg(id)
            .arg(lease_token)
            .invoke_async(connection)
            .await?;

        Ok(discarded == 1)
    }

    pub async fn finish_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedWebhookJob,
        status: &str,
    ) -> Result<bool, WebhookQueueError> {
        let finished: u8 = Script::new(FINISH_SCRIPT)
            .key(self.jobs_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .key(self.due_key())
            .key(self.receipt_key(&claimed.job.id))
            .arg(&claimed.job.id)
            .arg(&claimed.lease_token)
            .arg(status)
            .arg(WEBHOOK_QUEUE_RECEIPT_TTL_MS)
            .invoke_async(connection)
            .await?;

        Ok(finished == 1)
    }
}

pub fn valid_delivery_id(id: &str) -> bool {
    id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn validate_prepared_event(event: &PreparedRecordEvent) -> Result<(), WebhookQueueError> {
    if !valid_delivery_id(&event.delivery_id)
        || event.webhook_id.is_empty()
        || event.workspace_id != event.delivery.workspace_id
        || event.event_name != event.delivery.event_name
    {
        return Err(WebhookQueueError::InvalidJob);
    }

    Ok(())
}

fn validate_queued_job(job: &QueuedWebhookJob) -> Result<(), WebhookQueueError> {
    if !valid_delivery_id(&job.id)
        || job.webhook_id.is_empty()
        || job.workspace_id != job.delivery.workspace_id()
        || job.event_name != job.delivery.event_name()
    {
        return Err(WebhookQueueError::InvalidJob);
    }

    Ok(())
}

pub(crate) fn unix_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

pub fn webhook_retry_delay_ms(failed_attempts: u32) -> u64 {
    let exponent = failed_attempts.saturating_sub(1).min(6);
    (WEBHOOK_RETRY_INITIAL_DELAY_MS << exponent).min(WEBHOOK_RETRY_MAX_DELAY_MS)
}

pub fn webhook_attempt_has_retry(attempts_before_delivery: u32) -> bool {
    attempts_before_delivery.saturating_add(1) < WEBHOOK_MAX_ATTEMPTS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet, HashMap};
    use std::sync::Arc;
    use std::sync::Mutex;

    use chrono::TimeZone;
    use chrono::Utc;
    use serde_json::{json, Value};

    use crate::webhook::matching::WebhookSubscription;
    use crate::webhook::sender::WebhookDeliveryRequest;
    use crate::webhook::signature::generate_signature;

    fn unique_delivery_id() -> String {
        let id = uuid::Uuid::new_v4().simple().to_string();
        format!("{id}{id}")
    }

    fn prepared_event(id: &str, workspace_id: &str) -> PreparedRecordEvent {
        PreparedRecordEvent {
            delivery_id: id.to_string(),
            workspace_id: workspace_id.to_string(),
            webhook_id: "webhook-1".to_string(),
            event_name: "person.updated".to_string(),
            delivery: crate::webhook::dispatch::PreparedRecordDelivery {
                workspace_id: workspace_id.to_string(),
                event_id: Some("event-1".to_string()),
                event_name: "person.updated".to_string(),
                object_metadata_id: "object-1".to_string(),
                object_metadata_name_singular: "person".to_string(),
                event_date: Utc.with_ymd_and_hms(2026, 7, 2, 10, 0, 0).unwrap(),
                user_id: Some("user-1".to_string()),
                workspace_member_id: None,
                record: json!({"id": "record-1", "name": "Ada"}),
                updated_fields: Some(vec!["name".to_string()]),
            },
        }
    }

    fn prepared_metadata_event(id: &str, workspace_id: &str) -> PreparedMetadataEvent {
        let event_name = "metadata.view.updated".to_string();
        PreparedMetadataEvent {
            delivery_id: id.to_string(),
            workspace_id: workspace_id.to_string(),
            webhook_id: "metadata-webhook".to_string(),
            event_name: event_name.clone(),
            delivery: crate::webhook::dispatch::PreparedMetadataDelivery {
                workspace_id: workspace_id.to_string(),
                event_name,
                event_date: Utc.with_ymd_and_hms(2026, 7, 2, 10, 0, 0).unwrap(),
                user_id: Some("user-1".to_string()),
                api_key_id: None,
                event: json!({
                    "metadataName": "view",
                    "type": "updated",
                    "recordId": "view-1",
                    "properties": {
                        "before": { "name": "Accounts" },
                        "after": { "name": "People" }
                    }
                }),
            },
        }
    }

    #[test]
    fn retry_policy_uses_bounded_exponential_backoff() {
        assert_eq!(webhook_retry_delay_ms(0), 1_000);
        assert_eq!(webhook_retry_delay_ms(1), 1_000);
        assert_eq!(webhook_retry_delay_ms(2), 2_000);
        assert_eq!(webhook_retry_delay_ms(3), 4_000);
        assert_eq!(webhook_retry_delay_ms(4), 8_000);
        assert_eq!(webhook_retry_delay_ms(20), 60_000);
    }

    #[test]
    fn queued_job_serialization_excludes_delivery_credentials_and_runtime_state() {
        let event = prepared_event(&"a".repeat(64), "11111111-1111-1111-1111-111111111111");
        let serialized = serde_json::to_string(&QueuedWebhookJob::new(&event)).unwrap();

        assert!(!serialized.contains("targetUrl"));
        assert!(!serialized.contains("secret"));
        assert!(!serialized.contains("leaseToken"));
        assert!(!serialized.contains("attempts"));
        assert!(!serialized.contains("state"));
    }

    #[test]
    fn legacy_queued_job_without_event_id_deserializes_and_omits_the_id() {
        let event = prepared_event(&"a".repeat(64), "11111111-1111-1111-1111-111111111111");
        let mut legacy_payload = serde_json::to_value(QueuedWebhookJob::new(&event)).unwrap();
        legacy_payload["delivery"]
            .as_object_mut()
            .unwrap()
            .remove("eventId");

        let job: QueuedWebhookJob = serde_json::from_value(legacy_payload).unwrap();
        let PreparedWebhookDelivery::Record(delivery) = &job.delivery else {
            panic!("legacy queue job retains its record delivery payload");
        };
        assert_eq!(delivery.event_id, None);

        let subscription = WebhookSubscription {
            id: job.webhook_id.clone(),
            target_url: "https://receiver.test/hook".to_string(),
            operations: vec!["person.updated".to_string()],
            secret: "secret".to_string(),
            role_id: Some(uuid::Uuid::new_v4()),
        };
        let request = job
            .delivery
            .request_for_subscription(&subscription, &job.id);
        let payload: Value = serde_json::from_str(&request.payload_json).unwrap();

        assert!(payload.get("eventId").is_none());
    }

    #[test]
    fn prepared_jobs_must_keep_delivery_identity_consistent() {
        let mut event = prepared_event(&"a".repeat(64), "11111111-1111-1111-1111-111111111111");
        assert!(validate_prepared_event(&event).is_ok());

        event.delivery.workspace_id = "22222222-2222-2222-2222-222222222222".to_string();
        assert!(validate_prepared_event(&event).is_err());
        event.delivery.workspace_id = event.workspace_id.clone();
        event.delivery.event_name = "person.created".to_string();
        assert!(validate_prepared_event(&event).is_err());
        event.delivery.event_name = event.event_name.clone();
        event.webhook_id.clear();
        assert!(validate_prepared_event(&event).is_err());
    }

    #[test]
    fn queue_job_failures_allow_three_retries() {
        assert!(webhook_attempt_has_retry(0));
        assert!(webhook_attempt_has_retry(1));
        assert!(webhook_attempt_has_retry(2));
        assert!(!webhook_attempt_has_retry(3));
        assert!(!webhook_attempt_has_retry(WEBHOOK_MAX_ATTEMPTS));
    }

    #[test]
    fn queued_job_debug_never_renders_record_data() {
        let job = QueuedWebhookJob::new(&prepared_event(
            &"a".repeat(64),
            "11111111-1111-1111-1111-111111111111",
        ));
        let rendered = format!("{job:?}");

        assert!(rendered.contains("person.updated"));
        assert!(!rendered.contains("Ada"));
        assert!(!rendered.contains("record-1"));
    }

    #[derive(Default)]
    struct MemoryState {
        jobs: HashMap<String, QueuedWebhookJob>,
        due: BTreeSet<(u64, String)>,
        receipts: BTreeMap<String, u64>,
    }

    #[derive(Default)]
    struct MemoryQueue {
        state: Mutex<MemoryState>,
    }

    impl MemoryQueue {
        fn enqueue(&self, event: &PreparedRecordEvent, now_ms: u64) -> bool {
            if validate_prepared_event(event).is_err() {
                return false;
            }
            let mut state = self.state.lock().unwrap();
            state.receipts.retain(|_, expires_at| *expires_at > now_ms);
            if state.jobs.contains_key(&event.delivery_id)
                || state.receipts.contains_key(&event.delivery_id)
            {
                return false;
            }
            let job = QueuedWebhookJob::new(event);
            state.jobs.insert(job.id.clone(), job.clone());
            state.due.insert((now_ms, job.id));
            true
        }

        fn claim(&self, now_ms: u64, lease_ms: u64, token: &str) -> Option<ClaimedWebhookJob> {
            let mut state = self.state.lock().unwrap();
            let (due_at, id) = state
                .due
                .iter()
                .find(|(due_at, _)| *due_at <= now_ms)
                .cloned()?;
            state.due.remove(&(due_at, id.clone()));
            let job = state.jobs.get_mut(&id)?;
            if job.state == QueuedWebhookState::Active {
                job.attempts = job.attempts.saturating_add(1);
            }
            job.state = QueuedWebhookState::Active;
            job.lease_token = Some(token.to_string());
            job.lease_until = Some(now_ms + lease_ms);
            let claimed = ClaimedWebhookJob {
                lease_token: token.to_string(),
                job: job.clone(),
            };
            let job_id = claimed.job.id.clone();
            state.due.insert((now_ms + lease_ms, job_id));
            Some(claimed)
        }

        fn release(
            &self,
            claimed: &ClaimedWebhookJob,
            now_ms: u64,
            delay_ms: u64,
            increment_attempts: bool,
        ) -> bool {
            let mut state = self.state.lock().unwrap();
            let (job_id, lease_until) = {
                let Some(job) = state.jobs.get_mut(&claimed.job.id) else {
                    return false;
                };
                if job.lease_token.as_deref() != Some(claimed.lease_token.as_str()) {
                    return false;
                }
                let lease_until = job.lease_until;
                if increment_attempts {
                    job.attempts += 1;
                }
                job.state = QueuedWebhookState::Pending;
                job.lease_token = None;
                job.lease_until = None;
                (claimed.job.id.clone(), lease_until)
            };
            if let Some(lease_until) = lease_until {
                state.due.remove(&(lease_until, job_id.clone()));
            }
            state.due.insert((now_ms + delay_ms, job_id));
            true
        }

        fn finish(&self, claimed: &ClaimedWebhookJob, now_ms: u64) -> bool {
            let mut state = self.state.lock().unwrap();
            let lease_until = {
                let Some(job) = state.jobs.get_mut(&claimed.job.id) else {
                    return false;
                };
                if job.lease_token.as_deref() != Some(claimed.lease_token.as_str()) {
                    return false;
                }
                job.lease_until
            };
            if let Some(lease_until) = lease_until {
                state.due.remove(&(lease_until, claimed.job.id.clone()));
            }
            state.jobs.remove(&claimed.job.id);
            state.receipts.insert(
                claimed.job.id.clone(),
                now_ms + WEBHOOK_QUEUE_RECEIPT_TTL_MS,
            );
            true
        }
    }

    #[test]
    fn duplicate_enqueue_is_suppressed_before_and_after_completion() {
        let queue = MemoryQueue::default();
        let event = prepared_event(&"b".repeat(64), "11111111-1111-1111-1111-111111111111");

        assert!(queue.enqueue(&event, 100));
        assert!(!queue.enqueue(&event, 100));
        let first = queue.claim(100, 30_000, "lease-1").unwrap();
        assert!(queue.finish(&first, 101));
        assert!(!queue.enqueue(&event, 102));
        assert!(queue.claim(102, 30_000, "lease-2").is_none());

        let other_workspace =
            prepared_event(&"f".repeat(64), "22222222-2222-2222-2222-222222222222");
        assert!(queue.enqueue(&other_workspace, 102));
    }

    #[test]
    fn retry_waits_for_backoff_and_preserves_the_same_job() {
        let queue = MemoryQueue::default();
        let event = prepared_event(&"c".repeat(64), "11111111-1111-1111-1111-111111111111");
        assert!(queue.enqueue(&event, 0));
        let first = queue.claim(0, 30_000, "lease-1").unwrap();
        let delay = webhook_retry_delay_ms(first.job.attempts + 1);
        assert!(queue.release(&first, 1, delay, true));
        assert!(queue.claim(1 + delay - 1, 30_000, "lease-2").is_none());

        let second = queue.claim(1 + delay, 30_000, "lease-2").unwrap();
        assert_eq!(second.job.id, first.job.id);
        assert_eq!(second.job.attempts, 1);
        let (
            PreparedWebhookDelivery::Record(second_delivery),
            PreparedWebhookDelivery::Record(first_delivery),
        ) = (second.job.delivery, first.job.delivery)
        else {
            panic!("record retries retain record delivery payloads");
        };
        assert_eq!(second_delivery.record, first_delivery.record);
    }

    #[test]
    fn rate_limit_deferral_does_not_consume_an_attempt() {
        let queue = MemoryQueue::default();
        let event = prepared_event(&"c".repeat(64), "11111111-1111-1111-1111-111111111111");
        assert!(queue.enqueue(&event, 0));

        let first = queue.claim(0, 30_000, "lease-1").unwrap();
        assert!(queue.release(&first, 1, WEBHOOK_QUEUE_POLL_INTERVAL_MS, false));
        assert!(queue
            .claim(1 + WEBHOOK_QUEUE_POLL_INTERVAL_MS - 1, 30_000, "lease-2")
            .is_none());
        let second = queue
            .claim(1 + WEBHOOK_QUEUE_POLL_INTERVAL_MS, 30_000, "lease-2")
            .unwrap();

        assert_eq!(second.job.attempts, first.job.attempts);
        assert!(queue.finish(&second, 2));
    }

    #[test]
    fn queue_job_retries_stop_after_four_claims() {
        let queue = MemoryQueue::default();
        let event = prepared_event(&"c".repeat(64), "11111111-1111-1111-1111-111111111111");
        assert!(queue.enqueue(&event, 0));
        let mut now = 0;

        for expected_attempts in 0..WEBHOOK_MAX_ATTEMPTS {
            let claimed = queue.claim(now, 30_000, "lease").unwrap();
            assert_eq!(claimed.job.attempts, expected_attempts);
            if expected_attempts + 1 < WEBHOOK_MAX_ATTEMPTS {
                let delay = webhook_retry_delay_ms(claimed.job.attempts + 1);
                assert!(queue.release(&claimed, now + 1, delay, true));
                now += 1 + delay;
            } else {
                assert!(queue.finish(&claimed, now + 1));
            }
        }

        assert!(queue.claim(now + 1, 30_000, "late").is_none());
        assert!(!queue.enqueue(&event, now + 1));
    }

    #[test]
    fn expired_leases_are_reclaimed_and_stale_workers_cannot_finish() {
        let queue = MemoryQueue::default();
        let event = prepared_event(&"d".repeat(64), "11111111-1111-1111-1111-111111111111");
        assert!(queue.enqueue(&event, 0));
        let stale = queue.claim(0, 30_000, "lease-1").unwrap();
        let current = queue.claim(30_000, 30_000, "lease-2").unwrap();

        assert_eq!(current.job.attempts, stale.job.attempts + 1);
        assert!(!queue.finish(&stale, 30_001));
        assert!(!queue.release(&stale, 30_001, 0, true));
        assert!(queue.finish(&current, 30_002));
    }

    #[tokio::test]
    async fn local_receiver_failure_completes_without_http_retry() {
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        use tokio::net::TcpListener;

        let queue = MemoryQueue::default();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let received = Arc::new(Mutex::new(0usize));
        let counter = Arc::clone(&received);
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buffer = [0_u8; 4096];
            while let Ok(read) = socket.read(&mut buffer).await {
                if read == 0 {
                    break;
                }
                if buffer[..read]
                    .windows(4)
                    .any(|window| window == b"\r\n\r\n")
                {
                    *counter.lock().unwrap() += 1;
                    socket
                        .write_all(
                            b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\n\r\n",
                        )
                        .await
                        .unwrap();
                    break;
                }
            }
        });

        let event = prepared_event(&"e".repeat(64), "11111111-1111-1111-1111-111111111111");
        assert!(queue.enqueue(&event, 0));
        assert!(!queue.enqueue(&event, 0));
        let subscription = WebhookSubscription {
            id: "webhook-1".to_string(),
            target_url: format!("http://{address}/hook"),
            operations: vec!["person.*".to_string()],
            secret: "local-test-secret".to_string(),
            role_id: Some(uuid::Uuid::new_v4()),
        };

        let claimed = queue.claim(0, 30_000, "lease-1").unwrap();
        let request = claimed
            .job
            .delivery
            .request_for_subscription(&subscription, &event.delivery_id);
        let outcome = crate::webhook::sender::call_webhook(
            &crate::webhook::sender::default_webhook_client(),
            &request,
        )
        .await;

        assert!(!outcome.success);
        assert_eq!(outcome.status, Some(500));
        assert!(queue.finish(&claimed, 1));
        assert!(!queue.enqueue(&event, 2));
        server.await.unwrap();
        assert_eq!(*received.lock().unwrap(), 1);
    }

    #[tokio::test]
    async fn redis_scripts_enqueue_retry_finish_deduplicate_and_fence_leases() {
        let Some(url) = crate::test_support::test_redis_url() else {
            return;
        };
        let client = Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to test Redis");
        let queue = RedisWebhookQueue::new(client);
        let event = prepared_event(&unique_delivery_id(), &uuid::Uuid::new_v4().to_string());

        let counts = queue
            .enqueue_many_with_connection(&mut connection, std::slice::from_ref(&event), 100)
            .await
            .expect("enqueueing the event");
        assert_eq!(counts.enqueued, 1);
        let duplicate = queue
            .enqueue_many_with_connection(&mut connection, std::slice::from_ref(&event), 100)
            .await
            .expect("deduplicating the event");
        assert_eq!(duplicate.enqueued, 0);
        assert_eq!(duplicate.duplicates, 1);

        let first = queue
            .claim_with_connection(&mut connection, 100, 30_000, "lease-1".to_string())
            .await
            .expect("claiming the event")
            .expect("queued event");
        assert_eq!(first.job.attempts, 0);
        assert!(queue
            .release_with_connection(&mut connection, &first, 101, 1_000, true)
            .await
            .expect("releasing the retry"));
        assert!(queue
            .claim_with_connection(&mut connection, 1_099, 30_000, "early".to_string())
            .await
            .expect("checking backoff")
            .is_none());
        let second = queue
            .claim_with_connection(&mut connection, 1_101, 30_000, "lease-2".to_string())
            .await
            .expect("claiming the retry")
            .expect("retried event");
        assert_eq!(second.job.id, first.job.id);
        assert_eq!(second.job.attempts, 1);
        assert!(queue
            .finish_with_connection(&mut connection, &second, "delivered")
            .await
            .expect("finishing the delivery"));
        let after_finish = queue
            .enqueue_many_with_connection(&mut connection, std::slice::from_ref(&event), 1_101)
            .await
            .expect("checking the receipt");
        assert_eq!(after_finish.enqueued, 0);
        let ttl: i64 = redis::cmd("TTL")
            .arg(queue.receipt_key(&event.delivery_id))
            .query_async(&mut connection)
            .await
            .expect("reading the receipt TTL");
        assert!(ttl > 0);

        let stale_event = prepared_event(&unique_delivery_id(), &uuid::Uuid::new_v4().to_string());
        queue
            .enqueue_many_with_connection(&mut connection, std::slice::from_ref(&stale_event), 0)
            .await
            .expect("enqueueing the lease event");
        let stale = queue
            .claim_with_connection(&mut connection, 0, 30_000, "stale".to_string())
            .await
            .expect("claiming with the stale lease")
            .expect("stale job");
        let current = queue
            .claim_with_connection(&mut connection, 30_000, 30_000, "current".to_string())
            .await
            .expect("reclaiming the expired lease")
            .expect("current job");
        assert_eq!(current.job.attempts, stale.job.attempts + 1);
        assert!(!queue
            .finish_with_connection(&mut connection, &stale, "stale")
            .await
            .expect("fencing the stale worker"));
        assert!(queue
            .finish_with_connection(&mut connection, &current, "delivered")
            .await
            .expect("finishing the current worker"));
    }

    #[test]
    fn every_key_of_the_default_consumer_stays_under_the_released_prefix() {
        let client = Client::open("redis://127.0.0.1:1").expect("building a redis client");
        let queue = RedisWebhookQueue::new(client);
        let expected = crate::queue::consumer::namespaced(WEBHOOK_QUEUE_PREFIX);

        assert_eq!(queue.prefix(), expected);
        assert_eq!(queue.jobs_key(), format!("{expected}:jobs"));
        assert_eq!(queue.due_key(), format!("{expected}:due"));
        assert_eq!(queue.attempts_key(), format!("{expected}:attempts"));
        assert_eq!(queue.leases_key(), format!("{expected}:leases"));
        assert_eq!(
            queue.receipt_key("abc123"),
            format!("{expected}:receipt:abc123")
        );
    }

    #[test]
    fn two_consumer_namespaces_never_collide_on_a_key() {
        let client = Client::open("redis://127.0.0.1:1").expect("building a redis client");
        let first = RedisWebhookQueue::with_prefix(client.clone(), String::from("queue:a"));
        let second = RedisWebhookQueue::with_prefix(client, String::from("queue:b"));

        assert_ne!(first.jobs_key(), second.jobs_key());
        assert_ne!(first.due_key(), second.due_key());
        assert_ne!(first.attempts_key(), second.attempts_key());
        assert_ne!(first.leases_key(), second.leases_key());
        assert_ne!(first.receipt_key("x"), second.receipt_key("x"));
    }

    #[tokio::test]
    async fn a_second_consumer_on_the_same_redis_never_claims_the_firsts_jobs() {
        let Some(url) = crate::test_support::test_redis_url() else {
            return;
        };
        let client = Client::open(url).expect("opening the test Redis client");
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to test Redis");
        let first = RedisWebhookQueue::with_prefix(
            client.clone(),
            format!("{WEBHOOK_QUEUE_PREFIX}:consumer-a"),
        );
        let second =
            RedisWebhookQueue::with_prefix(client, format!("{WEBHOOK_QUEUE_PREFIX}:consumer-b"));
        let event = prepared_event(&unique_delivery_id(), &uuid::Uuid::new_v4().to_string());

        let counts = first
            .enqueue_many_with_connection(&mut connection, std::slice::from_ref(&event), 100)
            .await
            .expect("enqueueing on the first consumer");
        assert_eq!(counts.enqueued, 1);

        let stolen = second
            .claim_with_connection(&mut connection, 100, 30_000, String::from("consumer-b"))
            .await
            .expect("claiming as the second consumer");
        assert!(stolen.is_none());
        let foreign_jobs: i64 = redis::cmd("HLEN")
            .arg(second.jobs_key())
            .query_async(&mut connection)
            .await
            .expect("counting the second consumer's jobs");
        assert_eq!(foreign_jobs, 0);

        let claimed = first
            .claim_with_connection(&mut connection, 100, 30_000, String::from("consumer-a"))
            .await
            .expect("claiming as the first consumer")
            .expect("the queued event");
        assert!(first
            .finish_with_connection(&mut connection, &claimed, "delivered")
            .await
            .expect("finishing the delivery"));

        let foreign_receipt: i64 = redis::cmd("EXISTS")
            .arg(second.receipt_key(&event.delivery_id))
            .query_async(&mut connection)
            .await
            .expect("checking the second consumer's receipt space");
        assert_eq!(foreign_receipt, 0);
        let receipt: Option<String> = redis::cmd("GET")
            .arg(first.receipt_key(&event.delivery_id))
            .query_async(&mut connection)
            .await
            .expect("reading the first consumer's receipt");
        assert_eq!(receipt.as_deref(), Some("delivered"));
    }

    #[tokio::test]
    async fn record_jobs_enqueued_after_dispatch_admission_skip_worker_admission() {
        let Some(url) = crate::test_support::test_redis_url() else {
            return;
        };
        let client = Client::open(url).expect("opening the test Redis client");
        let queue = RedisWebhookQueue::new(client);
        let mut connection = queue.connection().await.expect("connecting to test Redis");
        let event = prepared_event(&unique_delivery_id(), &uuid::Uuid::new_v4().to_string());
        let counts = queue
            .enqueue_many_admitted_with_connection(
                &mut connection,
                std::slice::from_ref(&event),
                unix_millis(),
            )
            .await
            .expect("enqueueing the admitted event");
        assert_eq!(counts.enqueued, 1);
        let claimed = queue
            .claim_with_connection(
                &mut connection,
                unix_millis(),
                30_000,
                "admitted-dispatch".to_string(),
            )
            .await
            .expect("claiming the admitted event")
            .expect("queued admitted event");
        assert!(claimed.job.rate_limit_admitted);
        assert!(queue
            .finish_with_connection(&mut connection, &claimed, "delivered")
            .await
            .expect("finishing the admitted event"));
    }

    #[tokio::test]
    async fn redis_metadata_jobs_are_enqueued_claimed_and_delivered() {
        let url = std::env::var("TEST_METADATA_REDIS_URL")
            .expect("the standard test harness configures metadata test Redis");
        use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
        use tokio::net::TcpListener;

        let client = Client::open(url).expect("opening metadata test Redis");
        let queue = RedisWebhookQueue::new(client);
        let mut connection = queue
            .connection()
            .await
            .expect("connecting to metadata test Redis");
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("binding metadata delivery listener");
        let address = listener.local_addr().expect("metadata listener address");
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener
                .accept()
                .await
                .expect("accepting metadata delivery");
            let mut request = Vec::new();
            let mut buffer = [0_u8; 4096];
            loop {
                let read = socket.read(&mut buffer).await.expect("reading request");
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..read]);
                let Some(header_end) = request
                    .windows(4)
                    .position(|window| window == b"\r\n\r\n")
                    .map(|index| index + 4)
                else {
                    continue;
                };
                let headers = String::from_utf8_lossy(&request[..header_end]).to_lowercase();
                let content_length = headers
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: "))
                    .and_then(|value| value.trim().parse::<usize>().ok())
                    .unwrap_or(0);
                if request.len() >= header_end + content_length {
                    break;
                }
            }
            socket
                .write_all(b"HTTP/1.1 204 No Content\r\nContent-Length: 0\r\n\r\n")
                .await
                .expect("responding to delivery");
            request
        });

        let webhook = WebhookSubscription {
            id: uuid::Uuid::new_v4().to_string(),
            target_url: format!("http://{address}/metadata"),
            operations: vec!["metadata.view.updated".to_string()],
            secret: uuid::Uuid::new_v4().to_string(),
            role_id: Some(uuid::Uuid::new_v4()),
        };
        let batch = crate::webhook::dispatch::MetadataEventBatchInput {
            name: "metadata.view.updated".to_string(),
            workspace_id: uuid::Uuid::new_v4().to_string(),
            user_id: Some(uuid::Uuid::new_v4().to_string()),
            api_key_id: None,
            events: vec![json!({
                "metadataName": "view",
                "type": "updated",
                "recordId": "view-1",
                "properties": {
                    "before": { "name": "Accounts" },
                    "after": { "name": "People" }
                }
            })],
        };
        let prepared = crate::webhook::dispatch::prepare_metadata_events(
            &batch,
            std::slice::from_ref(&webhook),
        );
        let counts = queue
            .enqueue_metadata_many_with_connection(&mut connection, &prepared, unix_millis())
            .await
            .expect("enqueueing metadata webhook job");
        assert_eq!(counts.enqueued, 1);
        assert_eq!(counts.duplicates, 0);

        let claimed = queue
            .claim_with_connection(
                &mut connection,
                unix_millis(),
                WEBHOOK_QUEUE_LEASE_MS,
                "metadata-lease".to_string(),
            )
            .await
            .expect("claiming metadata webhook job")
            .expect("metadata webhook job is queued");
        assert_eq!(claimed.job.id, prepared[0].delivery_id);
        assert!(claimed.job.rate_limit_admitted);
        assert!(matches!(
            &claimed.job.delivery,
            PreparedWebhookDelivery::Metadata(_)
        ));

        let request = claimed
            .job
            .delivery
            .request_for_subscription(&webhook, &claimed.job.id);
        let outcome = crate::webhook::sender::call_webhook(
            &crate::webhook::sender::default_webhook_client(),
            &request,
        )
        .await;
        let raw_request = server.await.expect("metadata listener task");
        assert!(outcome.success);
        assert_eq!(outcome.status, Some(204));
        let header_end = raw_request
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("metadata request headers")
            + 4;
        let header_text = String::from_utf8_lossy(&raw_request[..header_end]).to_lowercase();
        let timestamp = header_text
            .lines()
            .find_map(|line| line.strip_prefix("x-twenty-webhook-timestamp: "))
            .expect("metadata timestamp header");
        let signature = header_text
            .lines()
            .find_map(|line| line.strip_prefix("x-twenty-webhook-signature: "))
            .expect("metadata signature header");
        let body = &raw_request[header_end..];
        assert_eq!(body, request.payload_json.as_bytes());
        assert_eq!(
            signature,
            generate_signature(&webhook.secret, timestamp, &request.payload_json)
        );
        let payload: Value =
            serde_json::from_str(&request.payload_json).expect("metadata request body JSON");
        assert_eq!(payload["eventName"], "metadata.view.updated");
        assert_eq!(payload["event"]["metadataName"], "view");
        assert_eq!(payload["event"]["recordId"], "view-1");
        assert_eq!(payload["userId"], batch.user_id.as_deref().unwrap());
        assert!(payload["event"].get("updatedCollectionHash").is_none());
        assert!(request.delivery_id.is_none());
        assert!(queue
            .finish_with_connection(&mut connection, &claimed, "delivered")
            .await
            .expect("finishing metadata webhook job"));
    }

    #[test]
    fn delivery_request_without_an_id_remains_supported() {
        let request = WebhookDeliveryRequest {
            target_url: "http://127.0.0.1/hook".to_string(),
            webhook_id: "webhook-1".to_string(),
            event_name: "person.updated".to_string(),
            secret: None,
            payload_json: "{}".to_string(),
            delivery_id: None,
        };

        assert_eq!(request.delivery_id, None);
    }
}
