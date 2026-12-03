use serde_json::Value;
use uuid::Uuid;

use crate::events::payload::QueueJobEvent;
use crate::events::payload::QueueJobState;
use crate::events::registry::EventStreamRegistry;
use crate::queue::job::JobRow;
use crate::queue::worker::JobObserver;

pub struct QueueJobRecipient {
    pub workspace_id: Uuid,
    pub user_workspace_id: Option<Uuid>,
}

pub fn recipient_from_broadcast_to(broadcast_to: Option<&Value>) -> Option<QueueJobRecipient> {
    let broadcast_to = broadcast_to?;
    let workspace_id = broadcast_to
        .get("workspaceId")
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())?;
    let user_workspace_id = match broadcast_to.get("userWorkspaceId") {
        Some(Value::String(value)) => Uuid::parse_str(value).ok(),
        _ => None,
    };

    Some(QueueJobRecipient {
        workspace_id,
        user_workspace_id,
    })
}

pub fn queue_job_event_from_row(job: &JobRow) -> Option<(QueueJobRecipient, QueueJobEvent)> {
    let recipient = recipient_from_broadcast_to(job.broadcast_to.as_ref())?;
    if !job.state().is_some_and(broadcasts_driver_state) {
        return None;
    }

    Some((recipient, job.to_job_event()?))
}

fn broadcasts_driver_state(state: QueueJobState) -> bool {
    matches!(
        state,
        QueueJobState::Active | QueueJobState::Completed | QueueJobState::Failed
    )
}

pub struct QueueJobEventObserver {
    registry: EventStreamRegistry,
}

impl QueueJobEventObserver {
    pub fn new(registry: EventStreamRegistry) -> Self {
        Self { registry }
    }
}

impl JobObserver for QueueJobEventObserver {
    fn job_state_changed(&self, job: &JobRow) {
        let Some((recipient, event)) = queue_job_event_from_row(job) else {
            return;
        };
        self.registry.publish_queue_job(
            recipient.workspace_id,
            recipient.user_workspace_id,
            &event,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use chrono::Utc;
    use serde_json::json;

    fn auth_with(user_workspace_id: Option<Uuid>) -> crate::auth::middleware::AuthContext {
        crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(Uuid::new_v4()),
            user_workspace_id,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    fn row(status: &str, broadcast_to: Value) -> JobRow {
        JobRow {
            id: Uuid::new_v4(),
            queue: "campaign-queue".to_string(),
            name: "AddPeopleToMessageListJob".to_string(),
            payload: json!({}),
            status: status.to_string(),
            attempts: 1,
            max_attempts: 3,
            priority: 5,
            backoff_type: None,
            backoff_delay_milliseconds: None,
            backoff_jitter: None,
            dedupe_key: None,
            is_system_job: false,
            workspace_id: None,
            application_universal_identifier: None,
            broadcast_to: Some(broadcast_to),
            group_key: None,
            lease_token: Some("lease-1".to_string()),
            worker_id: Some("worker-1".to_string()),
            stalled_count: 0,
            progress: Some(42.0),
            failed_reason: None,
            return_value: None,
            run_at: Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap(),
            locked_at: None,
            started_at: None,
            finished_at: None,
            created_at: Utc.with_ymd_and_hms(2026, 12, 3, 9, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap(),
        }
    }

    #[test]
    fn a_job_without_a_recipient_never_reaches_the_stream() {
        assert!(recipient_from_broadcast_to(None).is_none());
        assert!(recipient_from_broadcast_to(Some(&json!({}))).is_none());
        assert!(recipient_from_broadcast_to(Some(&json!({"workspaceId": "not-a-uuid"}))).is_none());
        assert!(
            recipient_from_broadcast_to(Some(&json!({"userWorkspaceId": Uuid::new_v4()})))
                .is_none()
        );

        let workspace_id = Uuid::new_v4();
        let recipient =
            recipient_from_broadcast_to(Some(&json!({ "workspaceId": workspace_id }))).unwrap();
        assert_eq!(recipient.workspace_id, workspace_id);
        assert_eq!(recipient.user_workspace_id, None);

        let user_workspace_id = Uuid::new_v4();
        let recipient = recipient_from_broadcast_to(Some(&json!({
            "workspaceId": workspace_id,
            "userWorkspaceId": user_workspace_id,
        })))
        .unwrap();
        assert_eq!(recipient.user_workspace_id, Some(user_workspace_id));
    }

    #[test]
    fn only_the_driver_states_the_worker_publishes_are_broadcast() {
        let workspace_id = Uuid::new_v4();
        let broadcast_to = json!({ "workspaceId": workspace_id });

        for status in ["active", "completed", "failed"] {
            let (recipient, event) =
                queue_job_event_from_row(&row(status, broadcast_to.clone())).unwrap();
            assert_eq!(recipient.workspace_id, workspace_id);
            assert_eq!(
                event.state,
                QueueJobState::from_driver_state(status).unwrap()
            );
        }

        for status in ["waiting", "delayed", "prioritized", "waiting-children"] {
            assert!(queue_job_event_from_row(&row(status, broadcast_to.clone())).is_none());
        }

        assert!(queue_job_event_from_row(&row("completed", json!({}))).is_none());
    }

    #[test]
    fn the_observer_carries_the_frame_only_to_the_recipient_user_workspace() {
        let registry = EventStreamRegistry::new();
        let workspace_id = Uuid::new_v4();
        let owner = Uuid::new_v4();
        let other = Uuid::new_v4();
        let mut owner_stream = registry
            .open(
                workspace_id,
                String::from("qs-owner"),
                &auth_with(Some(owner)),
            )
            .expect("owner stream");
        let mut other_stream = registry
            .open(
                workspace_id,
                String::from("qs-other"),
                &auth_with(Some(other)),
            )
            .expect("other stream");
        let observer = QueueJobEventObserver::new(registry.clone());
        let job = row(
            "completed",
            json!({ "workspaceId": workspace_id, "userWorkspaceId": owner }),
        );

        observer.job_state_changed(&job);
        let frame = owner_stream.try_recv().expect("the owner receives");
        assert!(other_stream.try_recv().is_err());
        assert_eq!(frame["eventStreamId"], "qs-owner");
        assert_eq!(frame["objectRecordEventsWithQueryIds"], json!([]));
        assert_eq!(frame["metadataEvents"], json!([]));
        assert_eq!(frame["queueJobEvents"][0]["jobId"], job.id.to_string());
        assert_eq!(frame["queueJobEvents"][0]["state"], "COMPLETED");

        let workspace_wide = row("active", json!({ "workspaceId": workspace_id }));
        observer.job_state_changed(&workspace_wide);
        assert_eq!(
            other_stream
                .try_recv()
                .expect("an unscoped recipient reaches every stream")["queueJobEvents"][0]["state"],
            "ACTIVE"
        );
    }

    #[test]
    fn a_row_without_a_recipient_is_not_broadcast() {
        let registry = EventStreamRegistry::new();
        let workspace_id = Uuid::new_v4();
        let mut stream = registry
            .open(workspace_id, String::from("qs-quiet"), &auth_with(None))
            .expect("stream");
        let observer = QueueJobEventObserver::new(registry.clone());
        let mut unaddressed = row("completed", json!({ "workspaceId": workspace_id }));
        unaddressed.broadcast_to = None;

        observer.job_state_changed(&unaddressed);

        assert!(stream.try_recv().is_err());
    }

    #[test]
    fn the_frame_matches_the_reference_job_status_fields() {
        let workspace_id = Uuid::new_v4();
        let mut job = row("failed", json!({ "workspaceId": workspace_id }));
        job.failed_reason = Some("boom".to_string());
        job.started_at = Some(Utc.with_ymd_and_hms(2026, 12, 3, 9, 30, 0).unwrap());
        job.finished_at = Some(Utc.with_ymd_and_hms(2026, 12, 3, 10, 0, 0).unwrap());
        let (_, event) = queue_job_event_from_row(&job).unwrap();
        let frame = event.to_json();
        let keys = frame
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>();

        assert_eq!(
            keys,
            [
                "jobId",
                "state",
                "attemptsMade",
                "failedReason",
                "progress",
                "enqueuedAt",
                "startedAt",
                "finishedAt",
            ]
        );
        assert_eq!(frame["state"], "FAILED");
        assert_eq!(frame["attemptsMade"], 1);
        assert_eq!(frame["progress"], 42);
        assert_eq!(
            frame["enqueuedAt"],
            Utc.with_ymd_and_hms(2026, 12, 3, 9, 0, 0)
                .unwrap()
                .timestamp_millis()
        );
        assert_eq!(QueueJobEvent::from_json(&frame).unwrap(), event);

        let minimal_event = QueueJobEvent {
            job_id: Uuid::new_v4().to_string(),
            state: QueueJobState::Active,
            attempts_made: 0,
            failed_reason: None,
            progress: None,
            enqueued_at: 1,
            started_at: None,
            finished_at: None,
        };
        let minimal = minimal_event.to_json();
        let minimal_keys = minimal
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>();

        assert_eq!(keys.len(), 8);
        assert_eq!(minimal_keys, keys);
        assert!(minimal["failedReason"].is_null());
        assert!(minimal["progress"].is_null());
        assert!(minimal["startedAt"].is_null());
        assert!(minimal["finishedAt"].is_null());
        assert_eq!(QueueJobEvent::from_json(&minimal).unwrap(), minimal_event);
    }
}
