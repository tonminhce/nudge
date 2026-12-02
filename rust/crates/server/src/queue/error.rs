use std::fmt;

pub const JOB_TOO_LARGE: &str = "JOB_TOO_LARGE";
pub const JOB_QUEUE_MEMORY_LIMIT_REACHED: &str = "JOB_QUEUE_MEMORY_LIMIT_REACHED";
pub const QUEUE_NOT_REGISTERED: &str = "QUEUE_NOT_REGISTERED";
pub const LEASE_LOST: &str = "QUEUE_LEASE_LOST";
pub const ENQUEUE_FAILED: &str = "QUEUE_ENQUEUE_FAILED";
pub const UNSAFE_JOB_ID: &str = "QUEUE_UNSAFE_JOB_ID";

pub const JOB_QUEUE_MAX_JOB_SIZE_BYTES: usize = 5_242_880;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueError {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
}

impl QueueError {
    pub fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
        }
    }

    pub fn job_too_large(message: impl Into<String>) -> Self {
        Self::new(413, JOB_TOO_LARGE, message)
    }

    pub fn memory_limit_reached(message: impl Into<String>) -> Self {
        Self::new(429, JOB_QUEUE_MEMORY_LIMIT_REACHED, message)
    }

    pub fn queue_not_registered(queue: &str) -> Self {
        Self::new(
            500,
            QUEUE_NOT_REGISTERED,
            format!(
                "Queue {queue} is not registered, make sure you have added it as a queue provider"
            ),
        )
    }

    pub fn lease_lost(job_id: &str) -> Self {
        Self::new(
            409,
            LEASE_LOST,
            format!("job {job_id} is no longer leased to this worker"),
        )
    }

    pub fn enqueue_failed(message: impl Into<String>) -> Self {
        Self::new(500, ENQUEUE_FAILED, message)
    }

    pub fn unsafe_job_id(message: impl Into<String>) -> Self {
        Self::new(400, UNSAFE_JOB_ID, message)
    }

    pub fn code(&self) -> &'static str {
        self.code
    }

    pub fn log_kind(&self) -> &'static str {
        match self.code {
            JOB_TOO_LARGE => "job_too_large",
            JOB_QUEUE_MEMORY_LIMIT_REACHED => "memory_limit_reached",
            QUEUE_NOT_REGISTERED => "queue_not_registered",
            LEASE_LOST => "lease_lost",
            UNSAFE_JOB_ID => "unsafe_job_id",
            _ => "database",
        }
    }
}

impl fmt::Display for QueueError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for QueueError {}

impl From<sqlx::Error> for QueueError {
    fn from(error: sqlx::Error) -> Self {
        Self::new(500, ENQUEUE_FAILED, error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_and_statuses_match_the_upstream_exception() {
        let too_large = QueueError::job_too_large("This job is too large to be enqueued.");

        assert_eq!(too_large.code(), "JOB_TOO_LARGE");
        assert_eq!(too_large.status, 413);
        assert_eq!(too_large.log_kind(), "job_too_large");

        let limited = QueueError::memory_limit_reached("Too many jobs are waiting.");

        assert_eq!(limited.code(), "JOB_QUEUE_MEMORY_LIMIT_REACHED");
        assert_eq!(limited.status, 429);
        assert_eq!(limited.log_kind(), "memory_limit_reached");
    }

    #[test]
    fn an_unregistered_queue_names_the_queue_that_was_missed() {
        let error = QueueError::queue_not_registered("ai-queue");

        assert_eq!(error.code(), QUEUE_NOT_REGISTERED);
        assert_eq!(
            error.message,
            "Queue ai-queue is not registered, make sure you have added it as a queue provider"
        );
        assert_eq!(error.log_kind(), "queue_not_registered");
    }

    #[test]
    fn display_prefixes_the_code_the_way_the_port_renders_errors() {
        let error = QueueError::lease_lost("job-1");

        assert_eq!(
            error.to_string(),
            "QUEUE_LEASE_LOST: job job-1 is no longer leased to this worker"
        );
    }
}
