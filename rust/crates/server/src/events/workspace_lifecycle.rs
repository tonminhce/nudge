use serde_json::json;
use serde_json::Value;
use uuid::Uuid;

pub const WORKSPACE_SUSPENDED_EVENT: &str = "workspace.suspended";
pub const WORKSPACE_SOFT_DELETED_EVENT: &str = "workspace.softDeleted";
pub const WORKSPACE_REACTIVATED_EVENT: &str = "workspace.reactivated";

pub const SYNC_WORKSPACE_WEBHOOK_SUBSCRIPTIONS_JOB: &str = "SyncWorkspaceWebhookSubscriptionsJob";
pub const WEBHOOK_SUBSCRIPTION_JOB_RETRY_LIMIT: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkspaceLifecycleEvent {
    Suspended,
    SoftDeleted,
    Reactivated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookSubscriptionSyncAction {
    Revoke,
    Create,
}

impl WebhookSubscriptionSyncAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Revoke => "REVOKE",
            Self::Create => "CREATE",
        }
    }
}

pub fn workspace_lifecycle_payload(workspace_id: Uuid) -> Value {
    json!({ "workspaceId": workspace_id.to_string() })
}

impl WorkspaceLifecycleEvent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Suspended => WORKSPACE_SUSPENDED_EVENT,
            Self::SoftDeleted => WORKSPACE_SOFT_DELETED_EVENT,
            Self::Reactivated => WORKSPACE_REACTIVATED_EVENT,
        }
    }

    pub fn webhook_subscription_sync_action(self) -> WebhookSubscriptionSyncAction {
        match self {
            Self::Suspended | Self::SoftDeleted => WebhookSubscriptionSyncAction::Revoke,
            Self::Reactivated => WebhookSubscriptionSyncAction::Create,
        }
    }

    pub fn sync_job_data(self, workspace_id: Uuid) -> Value {
        json!({
            "workspaceId": workspace_id.to_string(),
            "action": self.webhook_subscription_sync_action().as_str(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_event_names_match_the_upstream_constants() {
        assert_eq!(
            WorkspaceLifecycleEvent::Suspended.as_str(),
            "workspace.suspended"
        );
        assert_eq!(
            WorkspaceLifecycleEvent::SoftDeleted.as_str(),
            "workspace.softDeleted"
        );
        assert_eq!(
            WorkspaceLifecycleEvent::Reactivated.as_str(),
            "workspace.reactivated"
        );
        assert_eq!(
            SYNC_WORKSPACE_WEBHOOK_SUBSCRIPTIONS_JOB,
            "SyncWorkspaceWebhookSubscriptionsJob"
        );
        assert_eq!(WEBHOOK_SUBSCRIPTION_JOB_RETRY_LIMIT, 3);
    }

    #[test]
    fn every_lifecycle_event_carries_only_the_workspace_identifier() {
        let workspace_id = Uuid::new_v4();
        let payload = workspace_lifecycle_payload(workspace_id);

        assert_eq!(payload, json!({ "workspaceId": workspace_id.to_string() }));
        assert_eq!(
            payload
                .as_object()
                .expect("object payload")
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            vec![String::from("workspaceId")]
        );
    }

    #[test]
    fn suspension_and_soft_delete_revoke_while_reactivation_creates() {
        assert_eq!(
            WorkspaceLifecycleEvent::Suspended.webhook_subscription_sync_action(),
            WebhookSubscriptionSyncAction::Revoke
        );
        assert_eq!(
            WorkspaceLifecycleEvent::SoftDeleted.webhook_subscription_sync_action(),
            WebhookSubscriptionSyncAction::Revoke
        );
        assert_eq!(
            WorkspaceLifecycleEvent::Reactivated.webhook_subscription_sync_action(),
            WebhookSubscriptionSyncAction::Create
        );
    }

    #[test]
    fn the_sync_job_data_carries_the_workspace_and_the_action() {
        let workspace_id = Uuid::new_v4();

        assert_eq!(
            WorkspaceLifecycleEvent::Suspended.sync_job_data(workspace_id),
            json!({ "workspaceId": workspace_id.to_string(), "action": "REVOKE" })
        );
        assert_eq!(
            WorkspaceLifecycleEvent::Reactivated.sync_job_data(workspace_id),
            json!({ "workspaceId": workspace_id.to_string(), "action": "CREATE" })
        );
        assert_eq!(
            WorkspaceLifecycleEvent::SoftDeleted.sync_job_data(workspace_id),
            json!({ "workspaceId": workspace_id.to_string(), "action": "REVOKE" })
        );
    }
}
