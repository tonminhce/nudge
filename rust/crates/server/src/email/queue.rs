use std::fmt;
use std::time::Duration;

use redis::aio::MultiplexedConnection;
use redis::Client;
use redis::Script;
use serde::{Deserialize, Serialize};

use crate::email::sender::backoff_delay_millis;
use crate::email::smtp::SendMailOptions;

pub const EMAIL_QUEUE_PREFIX: &str = "nudge:email:delivery:v1";
pub const EMAIL_QUEUE_CONCURRENCY: usize = 1;
pub const EMAIL_QUEUE_LEASE_MS: u64 = 30_000;
pub const EMAIL_QUEUE_RETENTION_SECONDS: u64 = 14_400;
pub const EMAIL_QUEUE_FAILED_RETENTION_SECONDS: u64 = 604_800;
pub const EMAIL_QUEUE_RETENTION_COUNT: usize = 1_000;
pub const EMAIL_QUEUE_COMPLETED_RETENTION_MS: u64 = EMAIL_QUEUE_RETENTION_SECONDS * 1_000;
pub const EMAIL_QUEUE_FAILED_RETENTION_MS: u64 = EMAIL_QUEUE_FAILED_RETENTION_SECONDS * 1_000;
pub const EMAIL_QUEUE_RENEW_INTERVAL: Duration = Duration::from_secs(10);
pub const EMAIL_QUEUE_WORKER_RESTART_DELAY: Duration = Duration::from_secs(1);
pub const EMAIL_QUEUE_DEFAULT_DRAIN_TIMEOUT: Duration = Duration::from_secs(30);

const ENQUEUE_SCRIPT: &str = r#"
if redis.call('HEXISTS', KEYS[1], ARGV[1]) == 1 or redis.call('EXISTS', KEYS[5]) == 1 or redis.call('EXISTS', KEYS[6]) == 1 then
  return 0
end
redis.call('HSET', KEYS[1], ARGV[1], ARGV[2])
redis.call('HSET', KEYS[4], ARGV[1], 0)
redis.call('ZADD', KEYS[2], ARGV[3], ARGV[1])
return 1
"#;

const CLAIM_SCRIPT: &str = r#"
local now = tonumber(ARGV[1])
local lease_token = ARGV[2]
local lease_ms = tonumber(ARGV[3])
while true do
  local next_due = redis.call('ZRANGEBYSCORE', KEYS[2], '-inf', now, 'LIMIT', 0, 1)
  if #next_due == 0 then
    return nil
  end
  local id = next_due[1]
  local raw = redis.call('HGET', KEYS[1], id)
  if not raw then
    redis.call('ZREM', KEYS[2], id)
    redis.call('HDEL', KEYS[3], id)
    redis.call('HDEL', KEYS[4], id)
  else
    local lease = redis.call('HGET', KEYS[3], id)
    local expiry = 0
    if lease then
      expiry = tonumber(string.match(lease, '(%d+)$')) or 0
    end
    if expiry > now then
      redis.call('ZADD', KEYS[2], expiry, id)
    else
      redis.call('HSET', KEYS[3], id, lease_token .. '|' .. tostring(now + lease_ms))
      redis.call('ZADD', KEYS[2], now + lease_ms, id)
      return { id, raw, redis.call('HGET', KEYS[4], id) or '0' }
    end
  end
end
"#;

const RENEW_SCRIPT: &str = r#"
local lease = redis.call('HGET', KEYS[1], ARGV[1])
if not lease or string.sub(lease, 1, string.len(ARGV[2])) ~= ARGV[2] then
  return 0
end
local now = tonumber(ARGV[3])
local lease_ms = tonumber(ARGV[4])
redis.call('HSET', KEYS[1], ARGV[1], ARGV[2] .. '|' .. tostring(now + lease_ms))
redis.call('ZADD', KEYS[2], now + lease_ms, ARGV[1])
return 1
"#;

const RELEASE_SCRIPT: &str = r#"
local lease = redis.call('HGET', KEYS[2], ARGV[1])
if not lease or string.sub(lease, 1, string.len(ARGV[2])) ~= ARGV[2] then
  return 0
end
redis.call('HDEL', KEYS[2], ARGV[1])
redis.call('HSET', KEYS[3], ARGV[1], ARGV[3])
redis.call('ZADD', KEYS[1], tonumber(ARGV[4]) + tonumber(ARGV[5]), ARGV[1])
return 1
"#;

const FINISH_SCRIPT: &str = r#"
local lease = redis.call('HGET', KEYS[3], ARGV[1])
if not lease or string.sub(lease, 1, string.len(ARGV[2])) ~= ARGV[2] then
  return 0
end
local now = tonumber(ARGV[3])
local id = ARGV[1]
redis.call('HDEL', KEYS[1], id)
redis.call('HDEL', KEYS[3], id)
redis.call('ZREM', KEYS[2], id)
redis.call('HSET', KEYS[4], id, ARGV[5])
redis.call('HSET', KEYS[9], id, ARGV[5])
if ARGV[4] == 'completed' then
  redis.call('SET', KEYS[7], id, 'PX', ARGV[6])
  redis.call('ZADD', KEYS[5], now, id)
else
  redis.call('SET', KEYS[8], id, 'PX', ARGV[7])
  redis.call('ZADD', KEYS[6], now, id)
end
local completed_count = redis.call('ZCARD', KEYS[5])
if completed_count > tonumber(ARGV[8]) then
  local expired = redis.call('ZRANGE', KEYS[5], 0, completed_count - tonumber(ARGV[8]) - 1)
  for _, old_id in ipairs(expired) do
    redis.call('ZREM', KEYS[5], old_id)
    redis.call('HDEL', KEYS[9], old_id)
    redis.call('DEL', KEYS[10] .. old_id)
  end
end
local failed_count = redis.call('ZCARD', KEYS[6])
if failed_count > tonumber(ARGV[8]) then
  local expired = redis.call('ZRANGE', KEYS[6], 0, failed_count - tonumber(ARGV[8]) - 1)
  for _, old_id in ipairs(expired) do
    redis.call('ZREM', KEYS[6], old_id)
    redis.call('HDEL', KEYS[9], old_id)
    redis.call('DEL', KEYS[11] .. old_id)
  end
end
return 1
"#;

const ACK_SCRIPT: &str = r#"
local lease = redis.call('HGET', KEYS[1], ARGV[1])
if not lease or string.sub(lease, 1, string.len(ARGV[2])) ~= ARGV[2] then
  return 0
end
redis.call('HDEL', KEYS[1], ARGV[1])
redis.call('ZADD', KEYS[2], tonumber(ARGV[3]), ARGV[1])
return 1
"#;

const WORKER_LEASE_SCRIPT: &str = r#"
local now = tonumber(ARGV[2])
local current = redis.call('HGET', KEYS[1], 'worker')
if current then
  local expiry = tonumber(redis.call('ZSCORE', KEYS[2], current) or '0')
  if expiry > now then
    return 0
  end
  redis.call('ZREM', KEYS[2], current)
end
redis.call('HSET', KEYS[1], 'worker', ARGV[1])
redis.call('ZADD', KEYS[2], now + tonumber(ARGV[3]), ARGV[1])
return 1
"#;

const WORKER_RELEASE_SCRIPT: &str = r#"
local current = redis.call('HGET', KEYS[1], 'worker')
if current == ARGV[1] then
  redis.call('HDEL', KEYS[1], 'worker')
  redis.call('ZREM', KEYS[2], ARGV[1])
end
return 1
"#;

const RETENTION_SCRIPT: &str = r#"
local now = tonumber(ARGV[1])
local completed_cutoff = now - tonumber(ARGV[2])
local failed_cutoff = now - tonumber(ARGV[3])
local completed = redis.call('ZRANGEBYSCORE', KEYS[1], '-inf', completed_cutoff)
for _, id in ipairs(completed) do
  redis.call('ZREM', KEYS[1], id)
  redis.call('HDEL', KEYS[3], id)
  redis.call('DEL', KEYS[4] .. id)
end
local failed = redis.call('ZRANGEBYSCORE', KEYS[2], '-inf', failed_cutoff)
for _, id in ipairs(failed) do
  redis.call('ZREM', KEYS[2], id)
  redis.call('HDEL', KEYS[3], id)
  redis.call('DEL', KEYS[5] .. id)
end
return 1
"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EmailQueueError {
    NotConfigured,
    NotRunning,
    Closed,
    TimedOut,
    InvalidJob,
    Delivery,
    Redis,
}

impl fmt::Display for EmailQueueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConfigured => formatter.write_str("EMAIL_QUEUE_NOT_CONFIGURED"),
            Self::NotRunning => formatter.write_str("EMAIL_QUEUE_NOT_RUNNING"),
            Self::Closed => formatter.write_str("EMAIL_QUEUE_CLOSED"),
            Self::TimedOut => formatter.write_str("EMAIL_QUEUE_TIMEOUT"),
            Self::InvalidJob => formatter.write_str("EMAIL_QUEUE_INVALID_JOB"),
            Self::Delivery => formatter.write_str("EMAIL_QUEUE_DELIVERY_FAILED"),
            Self::Redis => formatter.write_str("EMAIL_QUEUE_REDIS_FAILED"),
        }
    }
}

impl EmailQueueError {
    pub fn log_kind(&self) -> &'static str {
        match self {
            Self::NotConfigured => "not_configured",
            Self::NotRunning => "not_running",
            Self::Closed => "closed",
            Self::TimedOut => "timeout",
            Self::InvalidJob => "invalid_job",
            Self::Delivery => "delivery",
            Self::Redis => "redis",
        }
    }
}

impl std::error::Error for EmailQueueError {}

#[derive(Clone)]
pub struct EmailDeliveryConfig {
    pub from_name: String,
    pub from_address: String,
    pub driver: String,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<u16>,
    pub smtp_user: Option<String>,
    pub smtp_password: Option<String>,
    pub smtp_secure: bool,
    pub smtp_ignore_tls: bool,
    pub smtp_require_tls: bool,
    pub smtp_name: Option<String>,
}

impl EmailDeliveryConfig {
    pub fn to_send_config(&self) -> crate::email::config::EmailSendConfig {
        crate::email::config::EmailSendConfig {
            driver: crate::email::config::EmailDriver::parse(&self.driver)
                .unwrap_or(crate::email::config::EmailDriver::Logger),
            from_name: self.from_name.clone(),
            from_address: self.from_address.clone(),
            smtp: self
                .smtp_host
                .as_ref()
                .map(|host| crate::email::config::SmtpTransportOptions {
                    host: host.clone(),
                    port: self.smtp_port.unwrap_or(587),
                    auth: self
                        .smtp_user
                        .as_ref()
                        .zip(self.smtp_password.as_ref())
                        .map(|(user, pass)| crate::email::config::SmtpAuth {
                            user: user.clone(),
                            pass: pass.clone(),
                        }),
                    secure: self.smtp_secure,
                    ignore_tls: self.smtp_ignore_tls,
                    require_tls: self.smtp_require_tls,
                    name: self.smtp_name.clone(),
                }),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueuedEmailJob {
    pub id: String,
    pub from: Option<String>,
    pub to: String,
    pub subject: String,
    pub text: String,
    pub html: String,
}

impl QueuedEmailJob {
    pub fn new(
        id: String,
        from: Option<&str>,
        to: &str,
        subject: &str,
        rendered: &crate::email::templates::RenderedEmail,
    ) -> Self {
        Self {
            id,
            from: from.map(str::to_string),
            to: to.to_string(),
            subject: subject.to_string(),
            text: rendered.text.clone(),
            html: rendered.html.clone(),
        }
    }

    pub fn message(&self, config: &EmailDeliveryConfig) -> SendMailOptions {
        let send_config = config.to_send_config();
        let default_from = send_config.build_from_header();

        SendMailOptions {
            from: self.from.clone().unwrap_or(default_from),
            to: vec![self.to.clone()],
            subject: self.subject.clone(),
            text: self.text.clone(),
            html: self.html.clone(),
        }
    }
}

impl fmt::Debug for EmailDeliveryConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EmailDeliveryConfig")
            .field("driver", &self.driver)
            .field("from_address", &self.from_address)
            .field("smtp_host", &self.smtp_host)
            .field("smtp_user", &self.smtp_user.as_ref().map(|_| "[redacted]"))
            .field(
                "smtp_password",
                &self.smtp_password.as_ref().map(|_| "[redacted]"),
            )
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone)]
pub struct ClaimedEmailJob {
    pub lease_token: String,
    pub job: QueuedEmailJob,
    pub attempts: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EmailEnqueueResult {
    pub enqueued: bool,
}

pub fn stable_email_job_id(key: &str) -> String {
    use sha2::{Digest, Sha256};

    hex::encode(Sha256::digest(b"nudge-email-delivery-v1\0").as_slice())
        + &hex::encode(Sha256::digest(key.as_bytes()))
}

pub fn random_email_job_id() -> String {
    use rand::RngCore;
    use sha2::{Digest, Sha256};

    let mut bytes = [0_u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);

    hex::encode(Sha256::digest(bytes).as_slice())
}

pub fn email_job_id(dedupe_key: Option<&str>) -> String {
    match dedupe_key {
        Some(key) => stable_email_job_id(key),
        None => random_email_job_id(),
    }
}

pub fn unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

pub fn email_retry_delay_ms(completed_attempts: u32, random: f64) -> u64 {
    backoff_delay_millis(completed_attempts.saturating_sub(1), 5_000, 0.5, random)
}

pub fn email_attempt_has_retry(attempts_before_delivery: u32) -> bool {
    attempts_before_delivery.saturating_add(1) < 4
}

#[derive(Clone)]
pub struct RedisEmailQueue {
    client: Client,
    prefix: String,
}

impl RedisEmailQueue {
    pub fn new(client: Client) -> Self {
        Self::with_prefix(
            client,
            crate::queue::consumer::namespaced(EMAIL_QUEUE_PREFIX),
        )
    }

    pub fn with_prefix(client: Client, prefix: String) -> Self {
        Self { client, prefix }
    }

    pub async fn connection(&self) -> Result<MultiplexedConnection, EmailQueueError> {
        self.client
            .get_multiplexed_async_connection()
            .await
            .map_err(|_| EmailQueueError::Redis)
    }

    pub async fn enqueue_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        job: &QueuedEmailJob,
        now_ms: u64,
    ) -> Result<EmailEnqueueResult, EmailQueueError> {
        validate_job(job)?;
        let raw = serde_json::to_vec(job).map_err(|_| EmailQueueError::InvalidJob)?;
        let inserted: u8 = Script::new(ENQUEUE_SCRIPT)
            .key(jobs_key(&self.prefix))
            .key(due_key(&self.prefix))
            .key(leases_key(&self.prefix))
            .key(attempts_key(&self.prefix))
            .key(completed_receipt_key(&self.prefix, &job.id))
            .key(failed_receipt_key(&self.prefix, &job.id))
            .arg(&job.id)
            .arg(raw)
            .arg(now_ms)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;

        Ok(EmailEnqueueResult {
            enqueued: inserted == 1,
        })
    }

    pub async fn claim_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        now_ms: u64,
        lease_ms: u64,
        lease_token: String,
    ) -> Result<Option<ClaimedEmailJob>, EmailQueueError> {
        let claimed: Option<(String, String, String)> = Script::new(CLAIM_SCRIPT)
            .key(jobs_key(&self.prefix))
            .key(due_key(&self.prefix))
            .key(leases_key(&self.prefix))
            .key(attempts_key(&self.prefix))
            .arg(now_ms)
            .arg(&lease_token)
            .arg(lease_ms)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;

        let Some((id, raw, attempts)) = claimed else {
            return Ok(None);
        };
        let job = serde_json::from_slice::<QueuedEmailJob>(raw.as_bytes())
            .map_err(|_| EmailQueueError::InvalidJob)?;
        validate_job(&job)?;
        if job.id != id {
            return Err(EmailQueueError::InvalidJob);
        }
        let attempts = attempts.parse::<u32>().unwrap_or(0);

        Ok(Some(ClaimedEmailJob {
            lease_token,
            job,
            attempts,
        }))
    }

    pub async fn renew_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedEmailJob,
        now_ms: u64,
        lease_ms: u64,
    ) -> Result<bool, EmailQueueError> {
        let renewed: u8 = Script::new(RENEW_SCRIPT)
            .key(leases_key(&self.prefix))
            .key(due_key(&self.prefix))
            .arg(&claimed.job.id)
            .arg(&claimed.lease_token)
            .arg(now_ms)
            .arg(lease_ms)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;

        Ok(renewed == 1)
    }

    pub async fn release_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedEmailJob,
        attempts: u32,
        now_ms: u64,
        delay_ms: u64,
    ) -> Result<bool, EmailQueueError> {
        let released: u8 = Script::new(RELEASE_SCRIPT)
            .key(due_key(&self.prefix))
            .key(leases_key(&self.prefix))
            .key(attempts_key(&self.prefix))
            .arg(&claimed.job.id)
            .arg(&claimed.lease_token)
            .arg(attempts)
            .arg(now_ms)
            .arg(delay_ms)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;

        Ok(released == 1)
    }

    pub async fn complete_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedEmailJob,
        attempts: u32,
        now_ms: u64,
    ) -> Result<bool, EmailQueueError> {
        let finished: u8 = Script::new(FINISH_SCRIPT)
            .key(jobs_key(&self.prefix))
            .key(due_key(&self.prefix))
            .key(leases_key(&self.prefix))
            .key(attempts_key(&self.prefix))
            .key(completed_key(&self.prefix))
            .key(failed_key(&self.prefix))
            .key(completed_receipt_key(&self.prefix, &claimed.job.id))
            .key(failed_receipt_key(&self.prefix, &claimed.job.id))
            .key(metadata_key(&self.prefix))
            .key(completed_receipt_prefix(&self.prefix))
            .key(failed_receipt_prefix(&self.prefix))
            .arg(&claimed.job.id)
            .arg(&claimed.lease_token)
            .arg(now_ms)
            .arg("completed")
            .arg(attempts)
            .arg(EMAIL_QUEUE_COMPLETED_RETENTION_MS)
            .arg(EMAIL_QUEUE_FAILED_RETENTION_MS)
            .arg(EMAIL_QUEUE_RETENTION_COUNT)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;

        Ok(finished == 1)
    }

    pub async fn fail_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedEmailJob,
        attempts: u32,
        now_ms: u64,
    ) -> Result<bool, EmailQueueError> {
        let failed: u8 = Script::new(FINISH_SCRIPT)
            .key(jobs_key(&self.prefix))
            .key(due_key(&self.prefix))
            .key(leases_key(&self.prefix))
            .key(attempts_key(&self.prefix))
            .key(completed_key(&self.prefix))
            .key(failed_key(&self.prefix))
            .key(completed_receipt_key(&self.prefix, &claimed.job.id))
            .key(failed_receipt_key(&self.prefix, &claimed.job.id))
            .key(metadata_key(&self.prefix))
            .key(completed_receipt_prefix(&self.prefix))
            .key(failed_receipt_prefix(&self.prefix))
            .arg(&claimed.job.id)
            .arg(&claimed.lease_token)
            .arg(now_ms)
            .arg("failed")
            .arg(attempts)
            .arg(EMAIL_QUEUE_COMPLETED_RETENTION_MS)
            .arg(EMAIL_QUEUE_FAILED_RETENTION_MS)
            .arg(EMAIL_QUEUE_RETENTION_COUNT)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;

        Ok(failed == 1)
    }

    pub async fn prune_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        now_ms: u64,
    ) -> Result<(), EmailQueueError> {
        let pruned: i64 = Script::new(RETENTION_SCRIPT)
            .key(completed_key(&self.prefix))
            .key(failed_key(&self.prefix))
            .key(metadata_key(&self.prefix))
            .key(completed_receipt_prefix(&self.prefix))
            .key(failed_receipt_prefix(&self.prefix))
            .arg(now_ms)
            .arg(EMAIL_QUEUE_COMPLETED_RETENTION_MS)
            .arg(EMAIL_QUEUE_FAILED_RETENTION_MS)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;
        let _ = pruned;

        Ok(())
    }

    pub async fn ack_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedEmailJob,
        now_ms: u64,
    ) -> Result<bool, EmailQueueError> {
        let acknowledged: u8 = Script::new(ACK_SCRIPT)
            .key(leases_key(&self.prefix))
            .key(due_key(&self.prefix))
            .arg(&claimed.job.id)
            .arg(&claimed.lease_token)
            .arg(now_ms)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;

        Ok(acknowledged == 1)
    }

    pub async fn enqueue(
        &self,
        job: QueuedEmailJob,
    ) -> Result<EmailEnqueueResult, EmailQueueError> {
        let mut connection = self.connection().await?;
        self.enqueue_with_connection(&mut connection, &job, unix_millis())
            .await
    }

    pub async fn acquire_worker_lease(
        &self,
        connection: &mut MultiplexedConnection,
        worker_id: &str,
        now_ms: u64,
        lease_ms: u64,
    ) -> Result<bool, EmailQueueError> {
        let acquired: u8 = Script::new(WORKER_LEASE_SCRIPT)
            .key(worker_key(&self.prefix))
            .key(worker_leases_key(&self.prefix))
            .arg(worker_id)
            .arg(now_ms)
            .arg(lease_ms)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;

        Ok(acquired == 1)
    }

    pub async fn release_worker_lease(
        &self,
        connection: &mut MultiplexedConnection,
        worker_id: &str,
    ) -> Result<bool, EmailQueueError> {
        let released: u8 = Script::new(WORKER_RELEASE_SCRIPT)
            .key(worker_key(&self.prefix))
            .key(worker_leases_key(&self.prefix))
            .arg(worker_id)
            .invoke_async(connection)
            .await
            .map_err(|_| EmailQueueError::Redis)?;

        Ok(released == 1)
    }
}

fn validate_job(job: &QueuedEmailJob) -> Result<(), EmailQueueError> {
    let valid_id =
        matches!(job.id.len(), 64 | 128) && job.id.bytes().all(|byte| byte.is_ascii_hexdigit());
    if !valid_id || job.to.is_empty() || job.subject.is_empty() {
        return Err(EmailQueueError::InvalidJob);
    }

    Ok(())
}

fn jobs_key(prefix: &str) -> String {
    format!("{prefix}:jobs")
}

fn due_key(prefix: &str) -> String {
    format!("{prefix}:due")
}

fn attempts_key(prefix: &str) -> String {
    format!("{prefix}:attempts")
}

fn leases_key(prefix: &str) -> String {
    format!("{prefix}:leases")
}

fn worker_key(prefix: &str) -> String {
    format!("{prefix}:worker")
}

fn worker_leases_key(prefix: &str) -> String {
    format!("{prefix}:worker-leases")
}

fn completed_key(prefix: &str) -> String {
    format!("{prefix}:completed")
}

fn failed_key(prefix: &str) -> String {
    format!("{prefix}:failed")
}

fn metadata_key(prefix: &str) -> String {
    format!("{prefix}:metadata")
}

fn completed_receipt_prefix(prefix: &str) -> String {
    format!("{prefix}:completed:")
}

fn failed_receipt_prefix(prefix: &str) -> String {
    format!("{prefix}:failed:")
}

pub fn completed_receipt_key(prefix: &str, id: &str) -> String {
    format!("{prefix}:completed:{id}")
}

pub fn failed_receipt_key(prefix: &str, id: &str) -> String {
    format!("{prefix}:failed:{id}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};
    use uuid::Uuid;

    fn job(id: &str) -> QueuedEmailJob {
        QueuedEmailJob::new(
            id.to_string(),
            None,
            "user@example.test",
            "Welcome",
            &crate::email::templates::send_email_verification_link_email(
                "https://app.test/verify?token=secret",
                "en",
                false,
            ),
        )
    }

    #[test]
    fn job_ids_are_stable_and_do_not_expose_keys_or_tokens() {
        let first = stable_email_job_id("verification:user@example.test:token-a");
        let second = stable_email_job_id("verification:user@example.test:token-a");

        assert_eq!(first, second);
        assert_eq!(first.len(), 128);
        assert!(!first.contains("token-a"));
        assert!(!first.contains("user@example.test"));
        assert_ne!(
            first,
            stable_email_job_id("verification:user@example.test:token-b")
        );
    }

    #[test]
    fn retry_policy_has_four_total_attempts_and_upstream_jitter() {
        assert!(email_attempt_has_retry(0));
        assert!(email_attempt_has_retry(2));
        assert!(!email_attempt_has_retry(3));
        assert_eq!(email_retry_delay_ms(1, 0.0), 2_500);
        assert_eq!(email_retry_delay_ms(2, 0.5), 7_500);
        assert_eq!(email_retry_delay_ms(3, 1.0), 20_000);
        assert_eq!(email_retry_delay_ms(4, 0.0), 20_000);
    }

    #[test]
    fn queued_payload_omits_smtp_credentials_and_runtime_leases() {
        let value = serde_json::to_value(job(&"a".repeat(64))).unwrap();
        let raw = value.to_string();

        assert!(!raw.contains("smtp"));
        assert!(!raw.contains("password"));
        assert!(!raw.contains("leaseToken"));
        assert!(!raw.contains("attempts"));
    }

    #[test]
    fn delivery_config_debug_redacts_smtp_credentials() {
        let config = EmailDeliveryConfig {
            from_name: "Nudge".to_string(),
            from_address: "noreply@example.test".to_string(),
            driver: "SMTP".to_string(),
            smtp_host: Some("smtp.example.test".to_string()),
            smtp_port: Some(587),
            smtp_user: Some("smtp-user".to_string()),
            smtp_password: Some("smtp-secret".to_string()),
            smtp_secure: false,
            smtp_ignore_tls: true,
            smtp_require_tls: false,
            smtp_name: None,
        };
        let rendered = format!("{config:?}");

        assert!(!rendered.contains("smtp-user"));
        assert!(!rendered.contains("smtp-secret"));
        assert!(rendered.contains("[redacted]"));
    }

    type MemoryJob = (QueuedEmailJob, u32, Option<(String, u64)>);

    #[derive(Default)]
    struct MemoryState {
        jobs: BTreeMap<String, MemoryJob>,
        due: BTreeSet<(u64, String)>,
        completed: BTreeMap<String, u64>,
        failed: BTreeMap<String, u64>,
    }

    #[derive(Default)]
    struct MemoryQueue {
        state: std::sync::Mutex<MemoryState>,
    }

    impl MemoryQueue {
        fn enqueue(&self, job: &QueuedEmailJob, now: u64) -> bool {
            let mut state = self.state.lock().unwrap();
            state.completed.retain(|_, expires| *expires > now);
            state.failed.retain(|_, expires| *expires > now);
            if state.jobs.contains_key(&job.id)
                || state.completed.contains_key(&job.id)
                || state.failed.contains_key(&job.id)
            {
                return false;
            }
            state.jobs.insert(job.id.clone(), (job.clone(), 0, None));
            state.due.insert((now, job.id.clone()));
            true
        }

        fn claim(&self, now: u64, lease_ms: u64, token: &str) -> Option<(ClaimedEmailJob, u32)> {
            let mut state = self.state.lock().unwrap();
            let (due_at, id) = state
                .due
                .iter()
                .find(|(due_at, _)| *due_at <= now)
                .cloned()?;
            state.due.remove(&(due_at, id.clone()));
            let (job, attempts, lease) = {
                let entry = state.jobs.get_mut(&id)?;
                (entry.0.clone(), entry.1, entry.2.clone())
            };
            if lease.as_ref().is_some_and(|(_, until)| *until > now) {
                state
                    .due
                    .insert((lease.map(|(_, until)| until).unwrap_or(now), id));
                return None;
            }
            if let Some(entry) = state.jobs.get_mut(&id) {
                entry.2 = Some((token.to_string(), now + lease_ms));
            }
            state.due.insert((now + lease_ms, id));
            Some((
                ClaimedEmailJob {
                    lease_token: token.to_string(),
                    job,
                    attempts,
                },
                attempts,
            ))
        }

        fn release(&self, claimed: &ClaimedEmailJob, now: u64, delay: u64, attempts: u32) -> bool {
            let mut state = self.state.lock().unwrap();
            let id = claimed.job.id.clone();
            let Some(entry) = state.jobs.get_mut(&id) else {
                return false;
            };
            if entry.2.as_ref().map(|(token, _)| token.as_str())
                != Some(claimed.lease_token.as_str())
            {
                return false;
            }
            entry.2 = None;
            entry.1 = attempts;
            state.due.insert((now + delay, id));
            true
        }

        fn complete(&self, claimed: &ClaimedEmailJob, now: u64) -> bool {
            let mut state = self.state.lock().unwrap();
            let id = claimed.job.id.clone();
            let Some((_, _, lease)) = state.jobs.get(&id) else {
                return false;
            };
            if lease.as_ref().map(|(token, _)| token.as_str()) != Some(claimed.lease_token.as_str())
            {
                return false;
            }
            state.due.retain(|(_, due_id)| due_id != &id);
            state.completed.insert(id.clone(), now + 14_400_000);
            state.jobs.remove(&id);
            true
        }

        fn fail(&self, claimed: &ClaimedEmailJob, now: u64) -> bool {
            let mut state = self.state.lock().unwrap();
            let id = claimed.job.id.clone();
            let Some((_, _, lease)) = state.jobs.get(&id) else {
                return false;
            };
            if lease.as_ref().map(|(token, _)| token.as_str()) != Some(claimed.lease_token.as_str())
            {
                return false;
            }
            state.due.retain(|(_, due_id)| due_id != &id);
            state.failed.insert(id.clone(), now + 604_800_000);
            state.jobs.remove(&id);
            true
        }
    }

    #[test]
    fn duplicate_enqueue_is_suppressed_while_active_and_after_completion() {
        let queue = MemoryQueue::default();
        let job = job(&"b".repeat(64));
        assert!(queue.enqueue(&job, 0));
        assert!(!queue.enqueue(&job, 1));
        let (claimed, attempts) = queue.claim(1, 30_000, "lease").unwrap();
        assert_eq!(attempts, 0);
        assert!(queue.complete(&claimed, 2));
        assert!(!queue.enqueue(&job, 3));
    }

    #[test]
    fn failed_jobs_are_retained_for_seven_days() {
        let queue = MemoryQueue::default();
        let job = job(&"c".repeat(64));
        assert!(queue.enqueue(&job, 0));
        let (claimed, _) = queue.claim(0, 30_000, "lease").unwrap();
        assert!(queue.fail(&claimed, 1));
        assert!(!queue.enqueue(&job, 604_799_999));
        assert!(queue.enqueue(&job, 604_800_001));
    }

    #[test]
    fn expired_leases_are_recovered_and_stale_workers_are_fenced() {
        let queue = MemoryQueue::default();
        let job = job(&"d".repeat(64));
        assert!(queue.enqueue(&job, 0));
        let (stale, _) = queue.claim(0, 30_000, "stale").unwrap();
        let (current, attempts) = queue.claim(30_000, 30_000, "current").unwrap();
        assert_eq!(attempts, 0);
        assert!(!queue.complete(&stale, 30_001));
        assert!(!queue.release(&stale, 30_001, 0, 1));
        assert!(queue.complete(&current, 30_002));
    }

    #[tokio::test]
    async fn redis_scripts_cover_retention_idempotency_and_fencing() {
        let Some(url) = crate::test_support::test_redis_url() else {
            return;
        };
        let client = Client::open(url).unwrap();
        let mut connection = client.get_multiplexed_async_connection().await.unwrap();
        let prefix = format!("email-test-{}", Uuid::new_v4());
        let queue = RedisEmailQueue::with_prefix(client, prefix.clone());
        let queued = job(&"e".repeat(64));

        assert!(
            queue
                .enqueue_with_connection(&mut connection, &queued, 0)
                .await
                .unwrap()
                .enqueued
        );
        assert!(
            !queue
                .enqueue_with_connection(&mut connection, &queued, 1)
                .await
                .unwrap()
                .enqueued
        );
        let first = queue
            .claim_with_connection(&mut connection, 1, 30_000, "first".to_string())
            .await
            .unwrap()
            .unwrap();
        let attempts: u32 = redis::cmd("HGET")
            .arg(attempts_key(&prefix))
            .arg(&queued.id)
            .query_async(&mut connection)
            .await
            .unwrap();
        assert_eq!(attempts, 0);
        assert!(!queue
            .claim_with_connection(&mut connection, 2, 30_000, "early".to_string())
            .await
            .unwrap()
            .is_some());
        assert!(queue
            .renew_with_connection(&mut connection, &first, 10_000, 30_000)
            .await
            .unwrap());
        let recovered = queue
            .claim_with_connection(&mut connection, 40_000, 30_000, "recovered".to_string())
            .await
            .unwrap()
            .unwrap();
        assert!(!queue
            .complete_with_connection(&mut connection, &first, 1, 40_001)
            .await
            .unwrap());
        assert!(queue
            .complete_with_connection(&mut connection, &recovered, 1, 40_002)
            .await
            .unwrap());
        assert!(
            !queue
                .enqueue_with_connection(&mut connection, &queued, 40_003)
                .await
                .unwrap()
                .enqueued
        );
        let completed_ttl: i64 = redis::cmd("PTTL")
            .arg(completed_receipt_key(&prefix, &queued.id))
            .query_async(&mut connection)
            .await
            .unwrap();
        assert!(completed_ttl > 14_399_000 && completed_ttl <= 14_400_000);

        let failed_job = job(&"f".repeat(64));
        queue
            .enqueue_with_connection(&mut connection, &failed_job, 0)
            .await
            .unwrap();
        let failed = queue
            .claim_with_connection(&mut connection, 0, 30_000, "failed".to_string())
            .await
            .unwrap()
            .unwrap();
        assert!(queue
            .fail_with_connection(&mut connection, &failed, 4, 1)
            .await
            .unwrap());
        let failed_ttl: i64 = redis::cmd("PTTL")
            .arg(failed_receipt_key(&prefix, &failed_job.id))
            .query_async(&mut connection)
            .await
            .unwrap();
        assert!(failed_ttl > 604_799_000 && failed_ttl <= 604_800_000);

        let keys: Vec<String> = redis::cmd("KEYS")
            .arg(format!("{prefix}:*"))
            .query_async(&mut connection)
            .await
            .unwrap();
        if !keys.is_empty() {
            redis::cmd("DEL")
                .arg(keys)
                .exec_async(&mut connection)
                .await
                .unwrap();
        }
    }

    #[tokio::test]
    async fn redis_scripts_release_for_retry_and_fence_a_second_worker() {
        let Some(url) = crate::test_support::test_redis_url() else {
            return;
        };
        let client = Client::open(url).unwrap();
        let mut connection = client.get_multiplexed_async_connection().await.unwrap();
        let prefix = format!("email-retry-test-{}", Uuid::new_v4());
        let queue = RedisEmailQueue::with_prefix(client.clone(), prefix.clone());
        let queued = job(&"1".repeat(64));

        assert!(
            queue
                .enqueue_with_connection(&mut connection, &queued, 0)
                .await
                .unwrap()
                .enqueued
        );
        let claimed = queue
            .claim_with_connection(&mut connection, 1, 30_000, "lease-1".to_string())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(claimed.attempts, 0);
        assert!(queue
            .release_with_connection(&mut connection, &claimed, 1, 2, 1_000)
            .await
            .unwrap());
        assert!(queue
            .claim_with_connection(&mut connection, 500, 30_000, "early".to_string())
            .await
            .unwrap()
            .is_none());
        let retried = queue
            .claim_with_connection(&mut connection, 1_002, 30_000, "lease-2".to_string())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(retried.attempts, 1);
        assert!(!queue
            .complete_with_connection(&mut connection, &claimed, 2, 1_003)
            .await
            .unwrap());
        assert!(queue
            .ack_with_connection(&mut connection, &retried, 1_004)
            .await
            .unwrap());
        let requeued = queue
            .claim_with_connection(&mut connection, 1_005, 30_000, "lease-3".to_string())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(requeued.job.id, queued.id);

        assert!(queue
            .acquire_worker_lease(&mut connection, "worker-1", 2_000, 30_000)
            .await
            .unwrap());
        assert!(!queue
            .acquire_worker_lease(&mut connection, "worker-2", 2_001, 30_000)
            .await
            .unwrap());
        assert!(queue
            .acquire_worker_lease(&mut connection, "worker-2", 32_001, 30_000)
            .await
            .unwrap());
        assert!(queue
            .release_worker_lease(&mut connection, "worker-2")
            .await
            .unwrap());

        let keys: Vec<String> = redis::cmd("KEYS")
            .arg(format!("{prefix}:*"))
            .query_async(&mut connection)
            .await
            .unwrap();
        if !keys.is_empty() {
            redis::cmd("DEL")
                .arg(keys)
                .exec_async(&mut connection)
                .await
                .unwrap();
        }
    }
}
