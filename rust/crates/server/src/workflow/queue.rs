#![allow(dead_code)]

use std::collections::HashSet;

use redis::aio::MultiplexedConnection;
use redis::Client;
use redis::Script;
use serde::Deserialize;
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

pub const WORKFLOW_RUN_QUEUE_PREFIX: &str = "nudge:workflow:run:v1";
pub const WORKFLOW_RUN_QUEUE_LEASE_MS: u64 = 30_000;
pub const WORKFLOW_RUN_QUEUE_RECEIPT_TTL_MS: u64 = 7 * 24 * 60 * 60 * 1_000;
pub const WORKFLOW_RUN_MAX_ATTEMPTS: u32 = 3;
pub const WORKFLOW_RUN_RETRY_INITIAL_DELAY_MS: u64 = 1_000;
pub const WORKFLOW_RUN_RETRY_MAX_DELAY_MS: u64 = 60_000;

const ENQUEUE_SCRIPT: &str = r#"
if redis.call('HEXISTS', KEYS[1], ARGV[1]) == 1 then
  return 0
end
if redis.call('EXISTS', KEYS[4]) == 1 then
  return 0
end
redis.call('HSET', KEYS[1], ARGV[1], ARGV[2])
redis.call('HSET', KEYS[3], ARGV[1], 0)
redis.call('ZADD', KEYS[2], ARGV[3], ARGV[1])
return 1
"#;

const CLAIM_SCRIPT: &str = r#"
local due = redis.call('ZRANGEBYSCORE', KEYS[2], '-inf', ARGV[1], 'LIMIT', 0, 1)
if #due == 0 then
  return nil
end
local id = due[1]
local raw = redis.call('HGET', KEYS[1], id)
if not raw then
  redis.call('ZREM', KEYS[2], id)
  redis.call('HDEL', KEYS[3], id)
  return nil
end
local attempts = tonumber(redis.call('HGET', KEYS[3], id)) or 0
if redis.call('HEXISTS', KEYS[4], id) == 1 then
  attempts = redis.call('HINCRBY', KEYS[3], id, 1)
end
if attempts >= tonumber(ARGV[4]) then
  redis.call('HDEL', KEYS[1], id)
  redis.call('HDEL', KEYS[3], id)
  redis.call('ZREM', KEYS[2], id)
  redis.call('HDEL', KEYS[4], id)
  return { 'exhausted', id, '', attempts }
end
redis.call('HSET', KEYS[3], id, attempts)
redis.call('HSET', KEYS[4], id, ARGV[3])
redis.call('ZADD', KEYS[2], tonumber(ARGV[1]) + tonumber(ARGV[2]), id)
return { 'claimed', id, raw, attempts }
"#;

const FINISH_SCRIPT: &str = r#"
if redis.call('HEXISTS', KEYS[1], ARGV[1]) == 0 then
  return 0
end
if redis.call('HGET', KEYS[4], ARGV[1]) ~= ARGV[2] then
  return 0
end
redis.call('HDEL', KEYS[1], ARGV[1])
redis.call('ZREM', KEYS[2], ARGV[1])
redis.call('HDEL', KEYS[3], ARGV[1])
redis.call('HDEL', KEYS[4], ARGV[1])
redis.call('SET', KEYS[5], ARGV[3], 'PX', ARGV[4])
return 1
"#;

const RELEASE_SCRIPT: &str = r#"
if redis.call('HEXISTS', KEYS[1], ARGV[1]) == 0 then
  return 0
end
if redis.call('HGET', KEYS[4], ARGV[1]) ~= ARGV[2] then
  return 0
end
redis.call('HDEL', KEYS[4], ARGV[1])
if ARGV[5] == 'exhausted' then
  redis.call('HDEL', KEYS[1], ARGV[1])
  redis.call('HDEL', KEYS[3], ARGV[1])
  redis.call('ZREM', KEYS[2], ARGV[1])
  return 2
end
if ARGV[5] == 'retry' then
  redis.call('HINCRBY', KEYS[3], ARGV[1], 1)
end
redis.call('ZADD', KEYS[2], tonumber(ARGV[3]) + tonumber(ARGV[4]), ARGV[1])
return 1
"#;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowQueueError {
    Redis(String),
}

impl std::fmt::Display for WorkflowQueueError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Redis(message) => write!(formatter, "WORKFLOW_QUEUE_ERROR: {message}"),
        }
    }
}

impl std::error::Error for WorkflowQueueError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AwaitedStepOutput {
    pub step_id: String,
    pub wake_up_id: String,
    pub action_output: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowRunJobData {
    pub workspace_id: String,
    pub workflow_run_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awaited_step_output: Option<AwaitedStepOutput>,
}

impl WorkflowRunJobData {
    pub fn job_id(&self) -> &str {
        self.workflow_run_id.as_str()
    }

    pub fn queue_job_id(&self) -> String {
        match self.awaited_step_output.as_ref() {
            Some(awaited) => format!("{}:wake:{}", self.workflow_run_id, awaited.wake_up_id),
            None => self.workflow_run_id.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueuedWorkflowRunState {
    #[default]
    Pending,
    Active,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedWorkflowRunJob {
    pub id: String,
    pub workspace_id: String,
    pub workflow_run_id: String,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub state: QueuedWorkflowRunState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub awaited_step_output: Option<AwaitedStepOutput>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaimedWorkflowRunJob {
    pub job: QueuedWorkflowRunJob,
    pub lease_token: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WorkflowRunClaim {
    Empty,
    Job(ClaimedWorkflowRunJob),
    Exhausted {
        workflow_run_id: String,
        attempts: u32,
    },
}

impl WorkflowRunClaim {
    pub fn into_job(self) -> Option<ClaimedWorkflowRunJob> {
        match self {
            Self::Job(claimed) => Some(claimed),
            _ => None,
        }
    }

    pub fn exhausted_run_id(&self) -> Option<&str> {
        match self {
            Self::Exhausted {
                workflow_run_id, ..
            } => Some(workflow_run_id.as_str()),
            _ => None,
        }
    }
}

pub fn unix_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}

pub fn workflow_run_retry_delay_ms(attempts: u32) -> u64 {
    let exponent = attempts.saturating_sub(1).min(6);
    let delay = WORKFLOW_RUN_RETRY_INITIAL_DELAY_MS.saturating_mul(1_u64 << exponent);

    delay.min(WORKFLOW_RUN_RETRY_MAX_DELAY_MS)
}

pub fn workflow_run_should_retry(attempts: u32) -> bool {
    attempts < WORKFLOW_RUN_MAX_ATTEMPTS
}

fn run_id_of_job_id(job_id: &str) -> Option<&str> {
    let head = job_id.split(':').next().unwrap_or(job_id);

    if Uuid::parse_str(head).is_ok() {
        return Some(head);
    }

    None
}

pub fn in_flight_workflow_run_ids(job_ids: &[String]) -> HashSet<String> {
    let mut run_ids = HashSet::new();

    for job_id in job_ids {
        if let Some(run_id) = run_id_of_job_id(job_id.as_str()) {
            run_ids.insert(run_id.to_string());
        }
    }

    run_ids
}

#[derive(Clone)]
pub struct WorkflowRunQueue {
    redis: Client,
}

impl WorkflowRunQueue {
    pub fn new(redis: Client) -> Self {
        Self { redis }
    }

    pub fn redis_client(&self) -> Client {
        self.redis.clone()
    }

    pub fn wake_queue(&self) -> WorkflowWakeQueue {
        WorkflowWakeQueue::new(self.redis.clone())
    }

    fn jobs_key(&self) -> String {
        format!("{WORKFLOW_RUN_QUEUE_PREFIX}:jobs")
    }

    fn due_key(&self) -> String {
        format!("{WORKFLOW_RUN_QUEUE_PREFIX}:due")
    }

    fn attempts_key(&self) -> String {
        format!("{WORKFLOW_RUN_QUEUE_PREFIX}:attempts")
    }

    fn leases_key(&self) -> String {
        format!("{WORKFLOW_RUN_QUEUE_PREFIX}:leases")
    }

    fn receipt_key(&self, job_id: &str) -> String {
        format!("{WORKFLOW_RUN_QUEUE_PREFIX}:receipt:{job_id}")
    }

    pub async fn queued_job_ids(&self) -> Result<Vec<String>, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.queued_job_ids_with_connection(&mut connection).await
    }

    pub async fn queued_job_ids_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
    ) -> Result<Vec<String>, WorkflowQueueError> {
        let ids = redis::cmd("HKEYS")
            .arg(self.jobs_key())
            .query_async::<Vec<String>>(connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        Ok(ids)
    }

    pub async fn in_flight_workflow_run_ids(&self) -> Result<HashSet<String>, WorkflowQueueError> {
        let job_ids = self.queued_job_ids().await?;

        Ok(in_flight_workflow_run_ids(job_ids.as_slice()))
    }

    pub async fn enqueue(&self, job: &WorkflowRunJobData) -> Result<bool, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.enqueue_with_connection(&mut connection, job, unix_millis())
            .await
    }

    pub async fn enqueue_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        job: &WorkflowRunJobData,
        now_ms: u64,
    ) -> Result<bool, WorkflowQueueError> {
        let payload = serde_json::to_string(job).map_err(|error| {
            WorkflowQueueError::Redis(format!("serializing the job failed: {error}"))
        })?;

        let script = Script::new(ENQUEUE_SCRIPT);
        let enqueued: i64 = script
            .key(self.jobs_key())
            .key(self.due_key())
            .key(self.attempts_key())
            .key(self.receipt_key(job.queue_job_id().as_str()))
            .arg(job.queue_job_id())
            .arg(payload)
            .arg(now_ms)
            .invoke_async(connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        Ok(enqueued > 0)
    }

    pub async fn claim(&self, lease_token: &str) -> Result<WorkflowRunClaim, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.claim_with_connection(&mut connection, unix_millis(), lease_token)
            .await
    }

    pub async fn claim_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        now_ms: u64,
        lease_token: &str,
    ) -> Result<WorkflowRunClaim, WorkflowQueueError> {
        let script = Script::new(CLAIM_SCRIPT);
        let claimed: Option<(String, String, String, u64)> = script
            .key(self.jobs_key())
            .key(self.due_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .arg(now_ms)
            .arg(WORKFLOW_RUN_QUEUE_LEASE_MS)
            .arg(lease_token)
            .arg(WORKFLOW_RUN_MAX_ATTEMPTS)
            .invoke_async(connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        let Some((status, id, payload, attempts)) = claimed else {
            return Ok(WorkflowRunClaim::Empty);
        };

        if status == "exhausted" {
            return Ok(WorkflowRunClaim::Exhausted {
                workflow_run_id: id,
                attempts: attempts as u32,
            });
        }

        let job: WorkflowRunJobData = serde_json::from_str(payload.as_str()).map_err(|error| {
            WorkflowQueueError::Redis(format!("reading the job payload failed: {error}"))
        })?;

        Ok(WorkflowRunClaim::Job(ClaimedWorkflowRunJob {
            job: QueuedWorkflowRunJob {
                id,
                workspace_id: job.workspace_id,
                workflow_run_id: job.workflow_run_id,
                attempts: attempts as u32,
                state: QueuedWorkflowRunState::Active,
                awaited_step_output: job.awaited_step_output,
            },
            lease_token: lease_token.to_string(),
        }))
    }

    pub async fn finish(
        &self,
        claimed: &ClaimedWorkflowRunJob,
        outcome: &str,
    ) -> Result<bool, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.finish_with_connection(&mut connection, claimed, outcome)
            .await
    }

    pub async fn finish_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedWorkflowRunJob,
        outcome: &str,
    ) -> Result<bool, WorkflowQueueError> {
        let script = Script::new(FINISH_SCRIPT);
        let finished: i64 = script
            .key(self.jobs_key())
            .key(self.due_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .key(self.receipt_key(claimed.job.id.as_str()))
            .arg(claimed.job.id.as_str())
            .arg(claimed.lease_token.as_str())
            .arg(outcome)
            .arg(WORKFLOW_RUN_QUEUE_RECEIPT_TTL_MS)
            .invoke_async(connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        Ok(finished > 0)
    }

    pub async fn release(
        &self,
        claimed: &ClaimedWorkflowRunJob,
        retry: bool,
    ) -> Result<bool, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.release_with_connection(&mut connection, claimed, unix_millis(), retry)
            .await
    }

    pub async fn release_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedWorkflowRunJob,
        now_ms: u64,
        retry: bool,
    ) -> Result<bool, WorkflowQueueError> {
        let attempts = claimed.job.attempts.saturating_add(1);
        let delay = workflow_run_retry_delay_ms(attempts);
        let mode = if !retry {
            "release"
        } else if workflow_run_should_retry(attempts) {
            "retry"
        } else {
            "exhausted"
        };

        let script = Script::new(RELEASE_SCRIPT);
        let released: i64 = script
            .key(self.jobs_key())
            .key(self.due_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .arg(claimed.job.id.as_str())
            .arg(claimed.lease_token.as_str())
            .arg(now_ms)
            .arg(delay)
            .arg(mode)
            .invoke_async(connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        Ok(released == 1)
    }

    pub async fn retry_after(
        &self,
        claimed: &ClaimedWorkflowRunJob,
        delay_ms: u64,
    ) -> Result<bool, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.retry_after_with_connection(&mut connection, claimed, unix_millis(), delay_ms)
            .await
    }

    pub async fn retry_after_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedWorkflowRunJob,
        now_ms: u64,
        delay_ms: u64,
    ) -> Result<bool, WorkflowQueueError> {
        let script = Script::new(RELEASE_SCRIPT);
        let released: i64 = script
            .key(self.jobs_key())
            .key(self.due_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .arg(claimed.job.id.as_str())
            .arg(claimed.lease_token.as_str())
            .arg(now_ms)
            .arg(delay_ms)
            .arg("release")
            .invoke_async(connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        Ok(released == 1)
    }

    pub async fn connection(&self) -> Result<MultiplexedConnection, WorkflowQueueError> {
        self.redis
            .get_multiplexed_async_connection()
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))
    }
}

pub const WORKFLOW_WAKE_QUEUE_PREFIX: &str = "nudge:workflow:wake:v1";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowWakeJobData {
    pub workspace_id: String,
    pub wake_up_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer: Option<Value>,
    #[serde(default)]
    pub attempt: u32,
    #[serde(default)]
    pub record_read_attempt: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dedup_id: Option<String>,
}

impl WorkflowWakeJobData {
    pub fn new(workspace_id: Uuid, wake_up_id: Uuid) -> Self {
        Self {
            workspace_id: workspace_id.to_string(),
            wake_up_id: wake_up_id.to_string(),
            event: None,
            answer: None,
            attempt: 0,
            record_read_attempt: 0,
            dedup_id: None,
        }
    }

    pub fn job_id(&self) -> String {
        match self.dedup_id.as_ref() {
            Some(dedup_id) => dedup_id.clone(),
            None => format!(
                "{}:{}:{}",
                self.wake_up_id, self.attempt, self.record_read_attempt
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaimedWorkflowWakeJob {
    pub job: WorkflowWakeJobData,
    pub id: String,
    pub attempts: u32,
    pub lease_token: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WorkflowWakeClaim {
    Empty,
    Job(Box<ClaimedWorkflowWakeJob>),
    Exhausted { wake_up_id: String, attempts: u32 },
}

impl WorkflowWakeClaim {
    pub fn into_job(self) -> Option<ClaimedWorkflowWakeJob> {
        match self {
            Self::Job(claimed) => Some(*claimed),
            _ => None,
        }
    }
}

#[derive(Clone)]
pub struct WorkflowWakeQueue {
    redis: Client,
}

impl WorkflowWakeQueue {
    pub fn new(redis: Client) -> Self {
        Self { redis }
    }

    fn jobs_key(&self) -> String {
        format!("{WORKFLOW_WAKE_QUEUE_PREFIX}:jobs")
    }

    fn due_key(&self) -> String {
        format!("{WORKFLOW_WAKE_QUEUE_PREFIX}:due")
    }

    fn attempts_key(&self) -> String {
        format!("{WORKFLOW_WAKE_QUEUE_PREFIX}:attempts")
    }

    fn leases_key(&self) -> String {
        format!("{WORKFLOW_WAKE_QUEUE_PREFIX}:leases")
    }

    fn receipt_key(&self, job_id: &str) -> String {
        format!("{WORKFLOW_WAKE_QUEUE_PREFIX}:receipt:{job_id}")
    }

    pub async fn enqueue(&self, job: &WorkflowWakeJobData) -> Result<bool, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.enqueue_with_connection(&mut connection, job, unix_millis())
            .await
    }

    pub async fn enqueue_delayed(
        &self,
        job: &WorkflowWakeJobData,
        delay_ms: u64,
    ) -> Result<bool, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.enqueue_with_connection(&mut connection, job, unix_millis().saturating_add(delay_ms))
            .await
    }

    pub async fn enqueue_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        job: &WorkflowWakeJobData,
        now_ms: u64,
    ) -> Result<bool, WorkflowQueueError> {
        let payload = serde_json::to_string(job).map_err(|error| {
            WorkflowQueueError::Redis(format!("serializing the wake job failed: {error}"))
        })?;
        let script = Script::new(ENQUEUE_SCRIPT);
        let enqueued: i64 = script
            .key(self.jobs_key())
            .key(self.due_key())
            .key(self.attempts_key())
            .key(self.receipt_key(job.job_id().as_str()))
            .arg(job.job_id())
            .arg(payload)
            .arg(now_ms)
            .invoke_async(connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        Ok(enqueued > 0)
    }

    pub async fn claim(&self, lease_token: &str) -> Result<WorkflowWakeClaim, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.claim_with_connection(&mut connection, unix_millis(), lease_token)
            .await
    }

    pub async fn claim_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        now_ms: u64,
        lease_token: &str,
    ) -> Result<WorkflowWakeClaim, WorkflowQueueError> {
        let script = Script::new(CLAIM_SCRIPT);
        let claimed: Option<(String, String, String, u64)> = script
            .key(self.jobs_key())
            .key(self.due_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .arg(now_ms)
            .arg(WORKFLOW_RUN_QUEUE_LEASE_MS)
            .arg(lease_token)
            .arg(WORKFLOW_RUN_MAX_ATTEMPTS)
            .invoke_async(connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        let Some((status, id, payload, attempts)) = claimed else {
            return Ok(WorkflowWakeClaim::Empty);
        };

        if status == "exhausted" {
            return Ok(WorkflowWakeClaim::Exhausted {
                wake_up_id: id,
                attempts: attempts as u32,
            });
        }

        let job: WorkflowWakeJobData = serde_json::from_str(payload.as_str()).map_err(|error| {
            WorkflowQueueError::Redis(format!("reading the wake job payload failed: {error}"))
        })?;

        Ok(WorkflowWakeClaim::Job(Box::new(ClaimedWorkflowWakeJob {
            id,
            attempts: attempts as u32,
            job,
            lease_token: lease_token.to_string(),
        })))
    }

    pub async fn finish(
        &self,
        claimed: &ClaimedWorkflowWakeJob,
        outcome: &str,
    ) -> Result<bool, WorkflowQueueError> {
        let mut connection = self.connection().await?;

        self.finish_with_connection(&mut connection, claimed, outcome)
            .await
    }

    pub async fn finish_with_connection(
        &self,
        connection: &mut MultiplexedConnection,
        claimed: &ClaimedWorkflowWakeJob,
        outcome: &str,
    ) -> Result<bool, WorkflowQueueError> {
        let script = Script::new(FINISH_SCRIPT);
        let finished: i64 = script
            .key(self.jobs_key())
            .key(self.due_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .key(self.receipt_key(claimed.id.as_str()))
            .arg(claimed.id.as_str())
            .arg(claimed.lease_token.as_str())
            .arg(outcome)
            .arg(WORKFLOW_RUN_QUEUE_RECEIPT_TTL_MS)
            .invoke_async(connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        Ok(finished > 0)
    }

    pub async fn release(
        &self,
        claimed: &ClaimedWorkflowWakeJob,
        retry: bool,
    ) -> Result<bool, WorkflowQueueError> {
        let mut connection = self.connection().await?;
        let attempts = claimed.attempts.saturating_add(1);
        let mode = if !retry {
            "release"
        } else if workflow_run_should_retry(attempts) {
            "retry"
        } else {
            "exhausted"
        };
        let script = Script::new(RELEASE_SCRIPT);
        let released: i64 = script
            .key(self.jobs_key())
            .key(self.due_key())
            .key(self.attempts_key())
            .key(self.leases_key())
            .arg(claimed.id.as_str())
            .arg(claimed.lease_token.as_str())
            .arg(unix_millis())
            .arg(workflow_run_retry_delay_ms(attempts))
            .arg(mode)
            .invoke_async(&mut connection)
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))?;

        Ok(released == 1)
    }

    pub async fn connection(&self) -> Result<MultiplexedConnection, WorkflowQueueError> {
        self.redis
            .get_multiplexed_async_connection()
            .await
            .map_err(|error| WorkflowQueueError::Redis(error.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_job_id_is_the_workflow_run_id() {
        let job = WorkflowRunJobData {
            workspace_id: String::from("workspace-1"),
            workflow_run_id: String::from("run-1"),
            awaited_step_output: None,
        };
        assert_eq!(job.job_id(), "run-1");
        assert_eq!(job.queue_job_id(), "run-1");
    }

    #[test]
    fn a_wake_job_is_keyed_apart_from_the_run_it_resumes() {
        let job = WorkflowRunJobData {
            workspace_id: String::from("workspace-1"),
            workflow_run_id: String::from("run-1"),
            awaited_step_output: Some(AwaitedStepOutput {
                step_id: String::from("step-1"),
                wake_up_id: String::from("wake-1"),
                action_output: Value::Null,
            }),
        };
        assert_eq!(job.job_id(), "run-1");
        assert_eq!(job.queue_job_id(), "run-1:wake:wake-1");
    }

    #[test]
    fn the_retry_delay_grows_and_is_capped() {
        assert_eq!(workflow_run_retry_delay_ms(1), 1_000);
        assert_eq!(workflow_run_retry_delay_ms(2), 2_000);
        assert_eq!(workflow_run_retry_delay_ms(3), 4_000);
        assert_eq!(
            workflow_run_retry_delay_ms(30),
            WORKFLOW_RUN_RETRY_MAX_DELAY_MS
        );
    }

    #[test]
    fn the_attempt_limit_ends_the_retry_chain() {
        assert!(workflow_run_should_retry(0));
        assert!(workflow_run_should_retry(WORKFLOW_RUN_MAX_ATTEMPTS - 1));
        assert!(!workflow_run_should_retry(WORKFLOW_RUN_MAX_ATTEMPTS));
        assert!(!workflow_run_should_retry(WORKFLOW_RUN_MAX_ATTEMPTS + 5));
    }

    async fn connected_queue() -> Option<(WorkflowRunQueue, MultiplexedConnection)> {
        let url = crate::test_support::test_redis_url()?;
        let client = Client::open(url).expect("opening the test Redis client");
        let queue = WorkflowRunQueue::new(client.clone());
        let mut connection = client
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to test Redis");

        let _: i64 = redis::cmd("DEL")
            .arg(queue.jobs_key())
            .arg(queue.due_key())
            .arg(queue.attempts_key())
            .arg(queue.leases_key())
            .query_async(&mut connection)
            .await
            .expect("clearing the workflow queue keys");

        Some((queue, connection))
    }

    fn job(workspace_id: &str, workflow_run_id: &str) -> WorkflowRunJobData {
        WorkflowRunJobData {
            workspace_id: workspace_id.to_string(),
            workflow_run_id: workflow_run_id.to_string(),
            awaited_step_output: None,
        }
    }

    #[tokio::test]
    async fn a_queued_run_is_claimed_once_and_carries_its_attempt_count() {
        let Some((queue, mut connection)) = connected_queue().await else {
            return;
        };
        let run_id = uuid::Uuid::new_v4().to_string();
        let job = job(&uuid::Uuid::new_v4().to_string(), &run_id);

        assert!(queue
            .enqueue_with_connection(&mut connection, &job, 100)
            .await
            .expect("enqueueing the run"));
        assert!(!queue
            .enqueue_with_connection(&mut connection, &job, 101)
            .await
            .expect("deduplicating the run"));

        let claimed = queue
            .claim_with_connection(&mut connection, 102, "lease-1")
            .await
            .expect("claiming the run")
            .into_job()
            .expect("the queued run");

        assert_eq!(claimed.job.id, run_id);
        assert_eq!(claimed.job.workflow_run_id, run_id);
        assert_eq!(claimed.job.workspace_id, job.workspace_id);
        assert_eq!(claimed.job.attempts, 0);
        assert_eq!(claimed.job.state, QueuedWorkflowRunState::Active);
        assert!(queue
            .claim_with_connection(&mut connection, 103, "lease-2")
            .await
            .expect("claiming again")
            .into_job()
            .is_none());
    }

    #[tokio::test]
    async fn a_released_run_waits_out_its_backoff_before_the_next_attempt() {
        let Some((queue, mut connection)) = connected_queue().await else {
            return;
        };
        let job = job(
            &uuid::Uuid::new_v4().to_string(),
            &uuid::Uuid::new_v4().to_string(),
        );

        queue
            .enqueue_with_connection(&mut connection, &job, 100)
            .await
            .expect("enqueueing the run");
        let first = queue
            .claim_with_connection(&mut connection, 100, "lease-1")
            .await
            .expect("claiming the run")
            .into_job()
            .expect("the queued run");

        assert!(queue
            .release_with_connection(&mut connection, &first, 101, true)
            .await
            .expect("releasing for a retry"));
        assert!(!queue
            .release_with_connection(&mut connection, &first, 102, true)
            .await
            .expect("a released lease cannot release again"));
        assert!(queue
            .claim_with_connection(&mut connection, 1_099, "too-early")
            .await
            .expect("checking the backoff")
            .into_job()
            .is_none());

        let second = queue
            .claim_with_connection(&mut connection, 1_101, "lease-2")
            .await
            .expect("claiming the retry")
            .into_job()
            .expect("the retried run");

        assert_eq!(second.job.id, first.job.id);
        assert_eq!(second.job.attempts, 1);
    }

    #[tokio::test]
    async fn a_run_that_runs_out_of_attempts_leaves_the_queue() {
        let Some((queue, mut connection)) = connected_queue().await else {
            return;
        };
        let job = job(
            &uuid::Uuid::new_v4().to_string(),
            &uuid::Uuid::new_v4().to_string(),
        );
        let id = job.workflow_run_id.clone();
        let mut now = 100_u64;

        queue
            .enqueue_with_connection(&mut connection, &job, now)
            .await
            .expect("enqueueing the run");

        for attempt in 0..WORKFLOW_RUN_MAX_ATTEMPTS {
            let claimed = queue
                .claim_with_connection(&mut connection, now, format!("lease-{attempt}").as_str())
                .await
                .expect("claiming the attempt")
                .into_job()
                .expect("the queued run");
            let requeued = queue
                .release_with_connection(&mut connection, &claimed, now, true)
                .await
                .expect("releasing the attempt");

            assert_eq!(claimed.job.attempts, attempt);
            assert_eq!(requeued, attempt + 1 < WORKFLOW_RUN_MAX_ATTEMPTS);
            now += workflow_run_retry_delay_ms(attempt + 1);
        }

        let exists: i64 = redis::cmd("HEXISTS")
            .arg(queue.jobs_key())
            .arg(id.as_str())
            .query_async(&mut connection)
            .await
            .expect("reading the exhausted job");
        let due_count: i64 = redis::cmd("ZCARD")
            .arg(queue.due_key())
            .query_async(&mut connection)
            .await
            .expect("counting the due jobs");

        assert_eq!(exists, 0);
        assert_eq!(due_count, 0);
    }

    #[tokio::test]
    async fn a_run_leased_past_its_attempt_limit_is_exhausted_not_handed_out() {
        let Some((queue, mut connection)) = connected_queue().await else {
            return;
        };
        let run_id = uuid::Uuid::new_v4().to_string();
        let job = job(&uuid::Uuid::new_v4().to_string(), &run_id);
        let mut now = 100_u64;

        queue
            .enqueue_with_connection(&mut connection, &job, now)
            .await
            .expect("enqueueing the run");

        for lease in 0..WORKFLOW_RUN_MAX_ATTEMPTS {
            now += WORKFLOW_RUN_QUEUE_LEASE_MS + 1;

            let claimed = queue
                .claim_with_connection(&mut connection, now, format!("dead-lease-{lease}").as_str())
                .await
                .expect("claiming the takeover");

            assert!(
                claimed.into_job().is_some(),
                "attempt {lease} is still handed out"
            );
        }

        now += WORKFLOW_RUN_QUEUE_LEASE_MS + 1;

        let exhausted = queue
            .claim_with_connection(&mut connection, now, "lease-after-the-limit")
            .await
            .expect("claiming past the limit");

        assert_eq!(exhausted.exhausted_run_id(), Some(run_id.as_str()));
        assert!(
            matches!(
                queue
                    .claim_with_connection(&mut connection, now, "lease-after-the-sweep")
                    .await
                    .expect("claiming after the exhaustion"),
                WorkflowRunClaim::Empty
            ),
            "the exhausted run leaves the queue"
        );
    }

    #[tokio::test]
    async fn a_finished_run_leaves_a_receipt_that_blocks_the_same_job() {
        let Some((queue, mut connection)) = connected_queue().await else {
            return;
        };
        let job = job(
            &uuid::Uuid::new_v4().to_string(),
            &uuid::Uuid::new_v4().to_string(),
        );
        let id = job.workflow_run_id.clone();

        queue
            .enqueue_with_connection(&mut connection, &job, 100)
            .await
            .expect("enqueueing the run");
        let claimed = queue
            .claim_with_connection(&mut connection, 100, "lease-1")
            .await
            .expect("claiming the run")
            .into_job()
            .expect("the queued run");
        let foreign = ClaimedWorkflowRunJob {
            job: claimed.job.clone(),
            lease_token: String::from("not-the-lease"),
        };

        assert!(!queue
            .finish_with_connection(&mut connection, &foreign, "succeeded")
            .await
            .expect("finishing with a foreign lease"));
        assert!(queue
            .finish_with_connection(&mut connection, &claimed, "succeeded")
            .await
            .expect("finishing the run"));

        let ttl: i64 = redis::cmd("TTL")
            .arg(queue.receipt_key(&id))
            .query_async(&mut connection)
            .await
            .expect("reading the receipt TTL");

        assert!(ttl > 0);
        assert!(!queue
            .enqueue_with_connection(&mut connection, &job, 200)
            .await
            .expect("re-enqueueing a finished run"));

        let due_count: i64 = redis::cmd("ZCARD")
            .arg(queue.due_key())
            .query_async(&mut connection)
            .await
            .expect("counting the due jobs");

        assert_eq!(due_count, 0);
    }
}
