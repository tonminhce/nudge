use serde::Deserialize;
use serde::Serialize;

pub const RUN_STATUS_NOT_STARTED: &str = "NOT_STARTED";
pub const RUN_STATUS_RUNNING: &str = "RUNNING";
pub const RUN_STATUS_COMPLETED: &str = "COMPLETED";
pub const RUN_STATUS_FAILED: &str = "FAILED";
pub const RUN_STATUS_ENQUEUED: &str = "ENQUEUED";
pub const RUN_STATUS_STOPPING: &str = "STOPPING";
pub const RUN_STATUS_STOPPED: &str = "STOPPED";

pub const RUN_STATUSES: [&str; 7] = [
    RUN_STATUS_NOT_STARTED,
    RUN_STATUS_RUNNING,
    RUN_STATUS_COMPLETED,
    RUN_STATUS_FAILED,
    RUN_STATUS_ENQUEUED,
    RUN_STATUS_STOPPING,
    RUN_STATUS_STOPPED,
];

pub const STEP_STATUS_NOT_STARTED: &str = "NOT_STARTED";
pub const STEP_STATUS_RUNNING: &str = "RUNNING";
pub const STEP_STATUS_SUCCESS: &str = "SUCCESS";
pub const STEP_STATUS_STOPPED: &str = "STOPPED";
pub const STEP_STATUS_FAILED: &str = "FAILED";
pub const STEP_STATUS_FAILED_SAFELY: &str = "FAILED_SAFELY";
pub const STEP_STATUS_PENDING: &str = "PENDING";
pub const STEP_STATUS_SKIPPED: &str = "SKIPPED";

pub const STEP_STATUSES: [&str; 8] = [
    STEP_STATUS_NOT_STARTED,
    STEP_STATUS_RUNNING,
    STEP_STATUS_SUCCESS,
    STEP_STATUS_STOPPED,
    STEP_STATUS_FAILED,
    STEP_STATUS_FAILED_SAFELY,
    STEP_STATUS_PENDING,
    STEP_STATUS_SKIPPED,
];

pub const TERMINAL_STEP_STATUSES: [&str; 4] = [
    STEP_STATUS_SUCCESS,
    STEP_STATUS_STOPPED,
    STEP_STATUS_SKIPPED,
    STEP_STATUS_FAILED_SAFELY,
];

pub const STEP_RETRY_DELAYS_MS: [u64; 3] = [1_000, 5_000, 15_000];
pub const MAX_STEP_RETRY_COUNT: u32 = STEP_RETRY_DELAYS_MS.len() as u32;
pub const TRIGGER_STEP_ID: &str = "trigger";

pub fn is_terminal_step_status(status: &str) -> bool {
    TERMINAL_STEP_STATUSES.contains(&status)
}

pub fn is_run_terminal_status(status: &str) -> bool {
    matches!(
        status,
        RUN_STATUS_COMPLETED | RUN_STATUS_FAILED | RUN_STATUS_STOPPED
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepStatus {
    #[serde(rename = "NOT_STARTED")]
    NotStarted,
    #[serde(rename = "RUNNING")]
    Running,
    #[serde(rename = "SUCCESS")]
    Success,
    #[serde(rename = "STOPPED")]
    Stopped,
    #[serde(rename = "FAILED")]
    Failed,
    #[serde(rename = "FAILED_SAFELY")]
    FailedSafely,
    #[serde(rename = "PENDING")]
    Pending,
    #[serde(rename = "SKIPPED")]
    Skipped,
}

impl StepStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => STEP_STATUS_NOT_STARTED,
            Self::Running => STEP_STATUS_RUNNING,
            Self::Success => STEP_STATUS_SUCCESS,
            Self::Stopped => STEP_STATUS_STOPPED,
            Self::Failed => STEP_STATUS_FAILED,
            Self::FailedSafely => STEP_STATUS_FAILED_SAFELY,
            Self::Pending => STEP_STATUS_PENDING,
            Self::Skipped => STEP_STATUS_SKIPPED,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Some(match value {
            STEP_STATUS_NOT_STARTED => Self::NotStarted,
            STEP_STATUS_RUNNING => Self::Running,
            STEP_STATUS_SUCCESS => Self::Success,
            STEP_STATUS_STOPPED => Self::Stopped,
            STEP_STATUS_FAILED => Self::Failed,
            STEP_STATUS_FAILED_SAFELY => Self::FailedSafely,
            STEP_STATUS_PENDING => Self::Pending,
            STEP_STATUS_SKIPPED => Self::Skipped,
            _ => return None,
        })
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Success | Self::Stopped | Self::Skipped | Self::FailedSafely
        )
    }
}

pub fn step_retry_delay_ms(retry_attempt: u32) -> Option<u64> {
    if retry_attempt == 0 || retry_attempt > MAX_STEP_RETRY_COUNT {
        return None;
    }

    STEP_RETRY_DELAYS_MS
        .get((retry_attempt - 1) as usize)
        .copied()
}

pub fn next_step_retry_attempt(current: u32) -> u32 {
    current.saturating_add(1).min(MAX_STEP_RETRY_COUNT)
}

pub fn has_retry_attempts_left(configured_retry_count: u32, attempt: u32) -> bool {
    attempt < configured_retry_count.min(MAX_STEP_RETRY_COUNT)
}
