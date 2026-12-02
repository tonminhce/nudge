use serde_json::Value;

use super::gate::MetadataBroadcastEvent;
use super::gate::MetadataEventType;

pub const ALL_CHANNELS_ACCESS_PROPERTY: &str = "canAccessAllAgentChatChannels";

fn has_all_channels_access(record: Option<&Value>) -> bool {
    record
        .and_then(|record| record.get(ALL_CHANNELS_ACCESS_PROPERTY))
        .and_then(Value::as_bool)
        == Some(true)
}

fn is_all_channels_access_changed(event: &MetadataBroadcastEvent) -> bool {
    match event.event_type {
        MetadataEventType::Created => has_all_channels_access(event.properties.get("after")),
        MetadataEventType::Updated => event
            .properties
            .get("diff")
            .and_then(Value::as_object)
            .is_some_and(|diff| diff.contains_key(ALL_CHANNELS_ACCESS_PROPERTY)),
        MetadataEventType::Deleted => has_all_channels_access(event.properties.get("before")),
    }
}

pub fn channel_grants_rewrite_is_needed(events: &[MetadataBroadcastEvent]) -> bool {
    events.iter().any(is_all_channels_access_changed)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use uuid::Uuid;

    use super::*;

    fn role_event(event_type: MetadataEventType, properties: Value) -> MetadataBroadcastEvent {
        MetadataBroadcastEvent::new(event_type, Uuid::new_v4().to_string(), properties)
    }

    #[test]
    fn a_created_role_with_all_channels_access_needs_the_rewrite() {
        assert!(channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Created,
            json!({ "after": { "canAccessAllAgentChatChannels": true } }),
        )]));
        assert!(!channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Created,
            json!({ "after": { "canAccessAllAgentChatChannels": false } }),
        )]));
        assert!(!channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Created,
            json!({ "after": { "name": "Admin" } }),
        )]));
        assert!(!channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Created,
            json!({ "before": { "canAccessAllAgentChatChannels": true } }),
        )]));
    }

    #[test]
    fn a_deleted_role_that_held_all_channels_access_needs_the_rewrite() {
        assert!(channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Deleted,
            json!({ "before": { "canAccessAllAgentChatChannels": true } }),
        )]));
        assert!(!channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Deleted,
            json!({ "before": { "canAccessAllAgentChatChannels": false } }),
        )]));
        assert!(!channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Deleted,
            json!({ "after": { "canAccessAllAgentChatChannels": true } }),
        )]));
    }

    #[test]
    fn an_updated_role_needs_the_rewrite_on_the_diff_key_alone() {
        assert!(channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Updated,
            json!({
                "updatedFields": ["canAccessAllAgentChatChannels"],
                "diff": { "canAccessAllAgentChatChannels": { "before": true, "after": true } },
                "before": { "canAccessAllAgentChatChannels": true },
                "after": { "canAccessAllAgentChatChannels": true },
            }),
        )]));
        assert!(channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Updated,
            json!({
                "updatedFields": ["canAccessAllAgentChatChannels", "label"],
                "diff": {
                    "canAccessAllAgentChatChannels": { "before": true, "after": false },
                    "label": { "before": "Admin", "after": "Owner" }
                },
                "before": { "canAccessAllAgentChatChannels": true, "label": "Admin" },
                "after": { "canAccessAllAgentChatChannels": false, "label": "Owner" },
            }),
        )]));
        assert!(!channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Updated,
            json!({
                "updatedFields": ["label"],
                "diff": { "label": { "before": "Admin", "after": "Owner" } },
                "before": { "canAccessAllAgentChatChannels": true, "label": "Admin" },
                "after": { "canAccessAllAgentChatChannels": true, "label": "Owner" },
            }),
        )]));
        assert!(!channel_grants_rewrite_is_needed(&[role_event(
            MetadataEventType::Updated,
            json!({
                "before": { "canAccessAllAgentChatChannels": false },
                "after": { "canAccessAllAgentChatChannels": true },
            }),
        )]));
    }

    #[test]
    fn one_matching_role_in_a_batch_covers_the_whole_batch() {
        let events = vec![
            role_event(
                MetadataEventType::Updated,
                json!({
                    "updatedFields": ["label"],
                    "diff": { "label": { "before": "a", "after": "b" } },
                    "before": { "label": "a" },
                    "after": { "label": "b" },
                }),
            ),
            role_event(
                MetadataEventType::Updated,
                json!({
                    "updatedFields": ["canAccessAllAgentChatChannels"],
                    "diff": { "canAccessAllAgentChatChannels": { "before": false, "after": true } },
                    "before": { "canAccessAllAgentChatChannels": false },
                    "after": { "canAccessAllAgentChatChannels": true },
                }),
            ),
            role_event(
                MetadataEventType::Updated,
                json!({
                    "updatedFields": ["description"],
                    "diff": { "description": { "before": null, "after": "x" } },
                    "before": { "description": null },
                    "after": { "description": "x" },
                }),
            ),
        ];

        assert!(channel_grants_rewrite_is_needed(&events));
        assert!(!channel_grants_rewrite_is_needed(&events[..1]));
        assert!(!channel_grants_rewrite_is_needed(&events[2..]));
        assert!(!channel_grants_rewrite_is_needed(&[]));
    }
}
