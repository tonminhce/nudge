use std::time::Duration;

pub const DEFAULT_JOB_PRIORITY: i32 = 5;
pub const DEFAULT_JOB_RETRY_LIMIT: u32 = 0;
pub const QUEUE_RETENTION_COMPLETED_MAX_AGE: Duration = Duration::from_secs(14_400);
pub const QUEUE_RETENTION_COMPLETED_MAX_COUNT: i64 = 1_000;
pub const QUEUE_RETENTION_FAILED_MAX_AGE: Duration = Duration::from_secs(604_800);
pub const QUEUE_RETENTION_FAILED_MAX_COUNT: i64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Queue {
    RecordExport,
    WorkspaceDataExport,
    TaskAssigned,
    Messaging,
    Webhook,
    Cron,
    Email,
    Campaign,
    CampaignSend,
    CampaignEngagement,
    Calendar,
    ConnectedAccountSyncWebhook,
    ContactCreation,
    Billing,
    Workspace,
    WorkspaceDestroy,
    EntityEventsToDb,
    EventLog,
    Workflow,
    DelayedJobs,
    DeleteCascade,
    LogicFunction,
    LambdaManagement,
    ApplicationLifecycleHook,
    ApplicationUpgrade,
    Trigger,
    Ai,
    AiStream,
    AccessGroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueWorkerOptions {
    pub concurrency: usize,
    pub global_concurrency: Option<usize>,
    pub lock_duration: Duration,
    pub max_stalled_count: u32,
}

impl Queue {
    pub const ALL: [Queue; 29] = [
        Queue::RecordExport,
        Queue::WorkspaceDataExport,
        Queue::TaskAssigned,
        Queue::Messaging,
        Queue::Webhook,
        Queue::Cron,
        Queue::Email,
        Queue::Campaign,
        Queue::CampaignSend,
        Queue::CampaignEngagement,
        Queue::Calendar,
        Queue::ConnectedAccountSyncWebhook,
        Queue::ContactCreation,
        Queue::Billing,
        Queue::Workspace,
        Queue::WorkspaceDestroy,
        Queue::EntityEventsToDb,
        Queue::EventLog,
        Queue::Workflow,
        Queue::DelayedJobs,
        Queue::DeleteCascade,
        Queue::LogicFunction,
        Queue::LambdaManagement,
        Queue::ApplicationLifecycleHook,
        Queue::ApplicationUpgrade,
        Queue::Trigger,
        Queue::Ai,
        Queue::AiStream,
        Queue::AccessGroup,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Queue::RecordExport => "record-export-queue",
            Queue::WorkspaceDataExport => "workspace-data-export-queue",
            Queue::TaskAssigned => "task-assigned-queue",
            Queue::Messaging => "messaging-queue",
            Queue::Webhook => "webhook-queue",
            Queue::Cron => "cron-queue",
            Queue::Email => "email-queue",
            Queue::Campaign => "campaign-queue",
            Queue::CampaignSend => "campaign-send-queue",
            Queue::CampaignEngagement => "campaign-engagement-queue",
            Queue::Calendar => "calendar-queue",
            Queue::ConnectedAccountSyncWebhook => "connected-account-sync-webhook-queue",
            Queue::ContactCreation => "contact-creation-queue",
            Queue::Billing => "billing-queue",
            Queue::Workspace => "workspace-queue",
            Queue::WorkspaceDestroy => "workspace-destroy-queue",
            Queue::EntityEventsToDb => "entity-events-to-db-queue",
            Queue::EventLog => "event-log-queue",
            Queue::Workflow => "workflow-queue",
            Queue::DelayedJobs => "delayed-jobs-queue",
            Queue::DeleteCascade => "delete-cascade-queue",
            Queue::LogicFunction => "logic-function-queue",
            Queue::LambdaManagement => "lambda-management-queue",
            Queue::ApplicationLifecycleHook => "application-lifecycle-hook-queue",
            Queue::ApplicationUpgrade => "application-upgrade-queue",
            Queue::Trigger => "trigger-queue",
            Queue::Ai => "ai-queue",
            Queue::AiStream => "ai-stream-queue",
            Queue::AccessGroup => "access-group-queue",
        }
    }

    pub fn from_name(name: &str) -> Option<Queue> {
        Queue::ALL.into_iter().find(|queue| queue.as_str() == name)
    }

    pub fn worker_options(self) -> QueueWorkerOptions {
        let concurrency = match self {
            Queue::RecordExport
            | Queue::WorkspaceDataExport
            | Queue::TaskAssigned
            | Queue::Messaging
            | Queue::Webhook
            | Queue::Cron
            | Queue::Email
            | Queue::Calendar
            | Queue::ContactCreation
            | Queue::Billing
            | Queue::Workspace
            | Queue::WorkspaceDestroy
            | Queue::EntityEventsToDb
            | Queue::Workflow
            | Queue::DelayedJobs
            | Queue::DeleteCascade
            | Queue::ApplicationLifecycleHook
            | Queue::Trigger => 1,
            Queue::Campaign | Queue::CampaignSend => 10,
            Queue::CampaignEngagement => 50,
            Queue::ConnectedAccountSyncWebhook => 5,
            Queue::EventLog => 3,
            Queue::LogicFunction => 20,
            Queue::LambdaManagement | Queue::ApplicationUpgrade | Queue::AccessGroup => 2,
            Queue::Ai => 10,
            Queue::AiStream => 20,
        };

        let global_concurrency = match self {
            Queue::RecordExport => Some(2),
            Queue::WorkspaceDataExport | Queue::WorkspaceDestroy => Some(1),
            _ => None,
        };

        let lock_duration = match self {
            Queue::RecordExport
            | Queue::WorkspaceDataExport
            | Queue::LambdaManagement
            | Queue::ApplicationUpgrade => Duration::from_secs(60),
            Queue::AiStream => Duration::from_secs(600),
            _ => Duration::from_secs(30),
        };

        let max_stalled_count = match self {
            Queue::RecordExport | Queue::AiStream => 0,
            Queue::WorkspaceDataExport => 2,
            _ => 1,
        };

        QueueWorkerOptions {
            concurrency,
            global_concurrency,
            lock_duration,
            max_stalled_count,
        }
    }

    pub fn group_limiter(self) -> Option<RateLimit> {
        match self {
            Queue::Workflow => Some(RateLimit {
                max: 100,
                duration: Duration::from_secs(60),
            }),
            _ => None,
        }
    }

    pub fn global_limiter(self) -> Option<RateLimit> {
        match self {
            Queue::LambdaManagement => Some(RateLimit {
                max: 2,
                duration: Duration::from_millis(1_000),
            }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimit {
    pub max: u64,
    pub duration: Duration,
}

impl std::fmt::Display for Queue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_carries_the_twenty_six_one_queue_names() {
        let expected = [
            "record-export-queue",
            "workspace-data-export-queue",
            "task-assigned-queue",
            "messaging-queue",
            "webhook-queue",
            "cron-queue",
            "email-queue",
            "campaign-queue",
            "campaign-send-queue",
            "campaign-engagement-queue",
            "calendar-queue",
            "connected-account-sync-webhook-queue",
            "contact-creation-queue",
            "billing-queue",
            "workspace-queue",
            "workspace-destroy-queue",
            "entity-events-to-db-queue",
            "event-log-queue",
            "workflow-queue",
            "delayed-jobs-queue",
            "delete-cascade-queue",
            "logic-function-queue",
            "lambda-management-queue",
            "application-lifecycle-hook-queue",
            "application-upgrade-queue",
            "trigger-queue",
            "ai-queue",
            "ai-stream-queue",
            "access-group-queue",
        ];

        assert_eq!(Queue::ALL.len(), expected.len());

        for (queue, name) in Queue::ALL.iter().zip(expected) {
            assert_eq!(queue.as_str(), name, "queue name drift for {queue:?}");
            assert_eq!(Queue::from_name(name), Some(*queue));
        }

        assert_eq!(Queue::from_name("no-such-queue"), None);
        assert_eq!(Queue::from_name(""), None);
    }

    #[test]
    fn worker_options_match_the_upstream_per_queue_table() {
        let cases = [
            (Queue::RecordExport, 1, Some(2), 60_000, 0),
            (Queue::WorkspaceDataExport, 1, Some(1), 60_000, 2),
            (Queue::Webhook, 1, None, 30_000, 1),
            (Queue::Email, 1, None, 30_000, 1),
            (Queue::Campaign, 10, None, 30_000, 1),
            (Queue::CampaignEngagement, 50, None, 30_000, 1),
            (Queue::ConnectedAccountSyncWebhook, 5, None, 30_000, 1),
            (Queue::EventLog, 3, None, 30_000, 1),
            (Queue::LogicFunction, 20, None, 30_000, 1),
            (Queue::LambdaManagement, 2, None, 60_000, 1),
            (Queue::ApplicationUpgrade, 2, None, 60_000, 1),
            (Queue::Ai, 10, None, 30_000, 1),
            (Queue::AiStream, 20, None, 600_000, 0),
            (Queue::AccessGroup, 2, None, 30_000, 1),
        ];

        for (queue, concurrency, global_concurrency, lock_duration, max_stalled_count) in cases {
            let options = queue.worker_options();

            assert_eq!(
                options.concurrency, concurrency,
                "concurrency drift for {queue}"
            );
            assert_eq!(
                options.global_concurrency, global_concurrency,
                "global concurrency drift for {queue}"
            );
            assert_eq!(
                options.lock_duration.as_millis() as u64,
                lock_duration,
                "lock duration drift for {queue}"
            );
            assert_eq!(
                options.max_stalled_count, max_stalled_count,
                "max stalled count drift for {queue}"
            );
        }
    }

    #[test]
    fn only_the_upstream_limited_queues_declare_limiters() {
        assert_eq!(
            Queue::Workflow.group_limiter(),
            Some(RateLimit {
                max: 100,
                duration: Duration::from_secs(60),
            })
        );
        assert_eq!(
            Queue::LambdaManagement.global_limiter(),
            Some(RateLimit {
                max: 2,
                duration: Duration::from_millis(1_000),
            })
        );
        assert_eq!(Queue::Email.group_limiter(), None);
        assert_eq!(Queue::Email.global_limiter(), None);
        assert_eq!(Queue::Webhook.group_limiter(), None);
    }
}
