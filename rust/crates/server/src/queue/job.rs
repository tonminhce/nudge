use chrono::DateTime;
use chrono::Utc;
use serde_json::Value;
use uuid::Uuid;

use crate::events::payload::queue_job_progress_percentage;
use crate::events::payload::QueueJobEvent;
use crate::events::payload::QueueJobState;
use crate::queue::backoff::Backoff;
use crate::queue::backoff::BackoffStrategy;
use crate::queue::registry::Queue;
use crate::queue::registry::DEFAULT_JOB_PRIORITY;

pub const WAITING: &str = "waiting";
pub const DELAYED: &str = "delayed";
pub const ACTIVE: &str = "active";
pub const PRIORITIZED: &str = "prioritized";
pub const WAITING_CHILDREN: &str = "waiting-children";
pub const COMPLETED: &str = "completed";
pub const FAILED: &str = "failed";

pub const OPEN_STATUSES: [&str; 4] = [WAITING, DELAYED, PRIORITIZED, WAITING_CHILDREN];
pub const TERMINAL_STATUSES: [&str; 2] = [COMPLETED, FAILED];

pub fn state_of(status: &str) -> Option<QueueJobState> {
    QueueJobState::from_driver_state(status)
}

pub fn is_terminal(status: &str) -> bool {
    TERMINAL_STATUSES.contains(&status)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobScope {
    System,
    Workspace { workspace_id: Uuid },
    Application { workspace_id: Uuid },
}

impl JobScope {
    pub fn is_system(self) -> bool {
        matches!(self, JobScope::System)
    }

    pub fn workspace_id(self) -> Option<Uuid> {
        match self {
            JobScope::System => None,
            JobScope::Workspace { workspace_id } | JobScope::Application { workspace_id } => {
                Some(workspace_id)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct JobOptions {
    pub priority: i32,
    pub retry_limit: u32,
    pub backoff: Option<Backoff>,
    pub delay_milliseconds: u64,
    pub dedupe_key: Option<String>,
    pub scope: JobScope,
    pub application_universal_identifier: Option<Uuid>,
    pub group_key: Option<String>,
    pub broadcast_to: Option<Value>,
}

impl Default for JobOptions {
    fn default() -> Self {
        Self {
            priority: DEFAULT_JOB_PRIORITY,
            retry_limit: 0,
            backoff: None,
            delay_milliseconds: 0,
            dedupe_key: None,
            scope: JobScope::System,
            application_universal_identifier: None,
            group_key: None,
            broadcast_to: None,
        }
    }
}

impl JobOptions {
    pub fn workspace(workspace_id: Uuid) -> Self {
        Self {
            scope: JobScope::Workspace { workspace_id },
            ..Self::default()
        }
    }

    pub fn with_retry(mut self, retry_limit: u32, backoff: Option<Backoff>) -> Self {
        self.retry_limit = retry_limit;
        self.backoff = backoff;
        self
    }

    pub fn with_delay(mut self, delay_milliseconds: u64) -> Self {
        self.delay_milliseconds = delay_milliseconds;
        self
    }

    pub fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_dedupe_key(mut self, dedupe_key: impl Into<String>) -> Self {
        self.dedupe_key = Some(dedupe_key.into());
        self
    }

    pub fn with_group_key(mut self, group_key: impl Into<String>) -> Self {
        self.group_key = Some(group_key.into());
        self
    }

    pub fn with_broadcast_to(mut self, broadcast_to: Value) -> Self {
        self.broadcast_to = Some(broadcast_to);
        self
    }

    pub fn max_attempts(&self) -> i32 {
        1 + self.retry_limit as i32
    }

    pub fn initial_status(&self) -> &'static str {
        if self.delay_milliseconds > 0 {
            DELAYED
        } else {
            WAITING
        }
    }
}

#[derive(Debug, Clone)]
pub struct JobInput<'a> {
    pub queue: Queue,
    pub name: &'a str,
    pub payload: &'a Value,
    pub options: JobOptions,
}

impl<'a> JobInput<'a> {
    pub fn new(queue: Queue, name: &'a str, payload: &'a Value) -> Self {
        Self {
            queue,
            name,
            payload,
            options: JobOptions::default(),
        }
    }

    pub fn with_options(mut self, options: JobOptions) -> Self {
        self.options = options;
        self
    }
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct JobRow {
    pub id: Uuid,
    pub queue: String,
    pub name: String,
    pub payload: Value,
    pub status: String,
    pub attempts: i32,
    #[sqlx(rename = "maxAttempts")]
    pub max_attempts: i32,
    pub priority: i32,
    #[sqlx(rename = "backoffType")]
    pub backoff_type: Option<String>,
    #[sqlx(rename = "backoffDelayMilliseconds")]
    pub backoff_delay_milliseconds: Option<i64>,
    #[sqlx(rename = "backoffJitter")]
    pub backoff_jitter: Option<f64>,
    #[sqlx(rename = "dedupeKey")]
    pub dedupe_key: Option<String>,
    #[sqlx(rename = "isSystemJob")]
    pub is_system_job: bool,
    #[sqlx(rename = "workspaceId")]
    pub workspace_id: Option<Uuid>,
    #[sqlx(rename = "applicationUniversalIdentifier")]
    pub application_universal_identifier: Option<Uuid>,
    #[sqlx(rename = "broadcastTo")]
    pub broadcast_to: Option<Value>,
    #[sqlx(rename = "groupKey")]
    pub group_key: Option<String>,
    #[sqlx(rename = "leaseToken")]
    pub lease_token: Option<String>,
    #[sqlx(rename = "workerId")]
    pub worker_id: Option<String>,
    #[sqlx(rename = "stalledCount")]
    pub stalled_count: i32,
    pub progress: Option<f64>,
    #[sqlx(rename = "failedReason")]
    pub failed_reason: Option<String>,
    #[sqlx(rename = "returnValue")]
    pub return_value: Option<String>,
    #[sqlx(rename = "runAt")]
    pub run_at: DateTime<Utc>,
    #[sqlx(rename = "lockedAt")]
    pub locked_at: Option<DateTime<Utc>>,
    #[sqlx(rename = "startedAt")]
    pub started_at: Option<DateTime<Utc>>,
    #[sqlx(rename = "finishedAt")]
    pub finished_at: Option<DateTime<Utc>>,
    #[sqlx(rename = "createdAt")]
    pub created_at: DateTime<Utc>,
    #[sqlx(rename = "updatedAt")]
    pub updated_at: DateTime<Utc>,
}

impl JobRow {
    pub fn queue(&self) -> Option<Queue> {
        Queue::from_name(&self.queue)
    }

    pub fn backoff(&self) -> Option<Backoff> {
        let strategy = BackoffStrategy::from_name(self.backoff_type.as_deref()?)?;
        let initial_delay_milliseconds = self.backoff_delay_milliseconds.unwrap_or(0).max(0) as u64;

        Some(Backoff {
            strategy,
            initial_delay_milliseconds,
            jitter: self.backoff_jitter.unwrap_or(0.0),
        })
    }

    pub fn has_retry_available(&self) -> bool {
        self.attempts < self.max_attempts
    }

    pub fn is_claimed(&self) -> bool {
        self.status == ACTIVE
    }

    pub fn is_open(&self) -> bool {
        !is_terminal(&self.status)
    }

    pub fn state(&self) -> Option<QueueJobState> {
        state_of(&self.status)
    }

    pub fn to_job_event(&self) -> Option<QueueJobEvent> {
        Some(QueueJobEvent {
            job_id: self.id.to_string(),
            state: self.state()?,
            attempts_made: i64::from(self.attempts),
            failed_reason: self.failed_reason.clone(),
            progress: queue_job_progress_percentage(self.progress),
            enqueued_at: self.created_at.timestamp_millis(),
            started_at: self.started_at.map(|started| started.timestamp_millis()),
            finished_at: self.finished_at.map(|finished| finished.timestamp_millis()),
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClaimedJob {
    pub row: JobRow,
    pub lease_token: String,
}

impl ClaimedJob {
    pub fn id(&self) -> Uuid {
        self.row.id
    }

    pub fn attempts(&self) -> i32 {
        self.row.attempts
    }

    pub fn payload(&self) -> &Value {
        &self.row.payload
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnqueueOutcome {
    Enqueued { id: Uuid },
    Duplicate,
}

impl EnqueueOutcome {
    pub fn is_enqueued(self) -> bool {
        matches!(self, EnqueueOutcome::Enqueued { .. })
    }

    pub fn id(self) -> Option<Uuid> {
        match self {
            EnqueueOutcome::Enqueued { id } => Some(id),
            EnqueueOutcome::Duplicate => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Completion {
    Completed,
    Retried { delay_milliseconds: u64 },
    Failed,
    Ignored,
}

impl Completion {
    pub fn is_terminal(&self) -> bool {
        matches!(self, Completion::Completed | Completion::Failed)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StaleRecovery {
    pub requeued: u64,
    pub failed: u64,
}

impl StaleRecovery {
    pub fn total(&self) -> u64 {
        self.requeued + self.failed
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn statuses_use_the_bullmq_driver_strings_the_event_layer_maps() {
        let cases = [
            (WAITING, "WAITING"),
            (DELAYED, "DELAYED"),
            (ACTIVE, "ACTIVE"),
            (PRIORITIZED, "PRIORITIZED"),
            (WAITING_CHILDREN, "WAITING_CHILDREN"),
            (COMPLETED, "COMPLETED"),
            (FAILED, "FAILED"),
        ];

        for (driver, graphql) in cases {
            assert_eq!(state_of(driver).map(QueueJobState::as_str), Some(graphql));
        }

        assert_eq!(state_of("moved"), None);
        assert!(is_terminal(COMPLETED));
        assert!(is_terminal(FAILED));
        assert!(!is_terminal(ACTIVE));
        assert!(!is_terminal(WAITING));
    }

    #[test]
    fn attempts_is_one_plus_the_retry_limit() {
        assert_eq!(JobOptions::default().max_attempts(), 1);
        assert_eq!(
            JobOptions::default().with_retry(3, None).max_attempts(),
            4,
            "the webhook and email producers both enqueue retryLimit 3"
        );
    }

    #[test]
    fn a_delay_lands_the_job_in_the_delayed_state() {
        assert_eq!(JobOptions::default().initial_status(), WAITING);
        assert_eq!(
            JobOptions::default().with_delay(1).initial_status(),
            DELAYED
        );
    }

    #[test]
    fn scopes_carry_the_upstream_job_identity_fields() {
        let workspace_id = Uuid::new_v4();

        assert!(JobOptions::default().scope.is_system());
        assert_eq!(
            JobScope::Workspace { workspace_id }.workspace_id(),
            Some(workspace_id)
        );
        assert!(!JobScope::Application { workspace_id }.is_system());
        assert_eq!(JobScope::System.workspace_id(), None);
    }

    #[test]
    fn a_row_without_a_backoff_column_reads_as_no_backoff() {
        let mut row = sample_row(WAITING);
        row.backoff_type = Some("exponential".to_string());
        row.backoff_delay_milliseconds = Some(5_000);
        row.backoff_jitter = Some(0.5);

        assert_eq!(
            row.backoff(),
            Some(Backoff {
                strategy: BackoffStrategy::Exponential,
                initial_delay_milliseconds: 5_000,
                jitter: 0.5,
            })
        );

        row.backoff_type = Some("quadratic".to_string());
        assert_eq!(row.backoff(), None);

        row.backoff_type = None;
        assert_eq!(row.backoff(), None);
    }

    #[test]
    fn the_retry_window_closes_at_the_attempt_ceiling() {
        let mut row = sample_row(ACTIVE);
        row.max_attempts = 4;

        for attempt in 1..4 {
            row.attempts = attempt;
            assert!(
                row.has_retry_available(),
                "attempt {attempt} of 4 still has a retry left"
            );
        }

        row.attempts = 4;
        assert!(!row.has_retry_available());
    }

    #[test]
    fn job_event_uses_the_upstream_field_names_and_clamped_progress() {
        let mut row = sample_row(FAILED);
        row.id = Uuid::nil();
        row.attempts = 4;
        row.max_attempts = 4;
        row.failed_reason = Some("retry_exhausted".to_string());
        row.progress = Some(140.0);

        let event = row.to_job_event().expect("a failed row has a state");

        assert_eq!(event.state, QueueJobState::Failed);
        assert_eq!(event.attempts_made, 4);
        assert_eq!(event.progress, Some(100));

        let json = event.to_json();

        assert_eq!(json["jobId"], Uuid::nil().to_string());
        assert_eq!(json["state"], "FAILED");
        assert_eq!(json["attemptsMade"], 4);
        assert_eq!(json["failedReason"], "retry_exhausted");
        assert_eq!(json["progress"], 100);
        assert_eq!(json["enqueuedAt"], row.created_at.timestamp_millis());

        row.status = "moved".to_string();
        assert_eq!(row.to_job_event(), None);
    }

    fn sample_row(status: &str) -> JobRow {
        JobRow {
            id: Uuid::new_v4(),
            queue: Queue::Email.as_str().to_string(),
            name: "EmailSenderJob".to_string(),
            payload: json!({ "to": ["user@target.test"] }),
            status: status.to_string(),
            attempts: 0,
            max_attempts: 1,
            priority: DEFAULT_JOB_PRIORITY,
            backoff_type: None,
            backoff_delay_milliseconds: None,
            backoff_jitter: None,
            dedupe_key: None,
            is_system_job: true,
            workspace_id: None,
            application_universal_identifier: None,
            broadcast_to: None,
            group_key: None,
            lease_token: None,
            worker_id: None,
            stalled_count: 0,
            progress: None,
            failed_reason: None,
            return_value: None,
            run_at: Utc::now(),
            locked_at: None,
            started_at: None,
            finished_at: None,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }
}
