use std::collections::HashMap;

use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::events::acl::load_permission_flag_acl;
use crate::events::constants::is_view_child_metadata_name;
use crate::events::gate::{
    resolve_broadcast_events, with_metadata_update_diff, MetadataBroadcastContext,
    MetadataBroadcastEvent, MetadataEventType,
};
use crate::events::registry::MetadataEventBatch;
use crate::metadata::names::capitalize;
use crate::webhook::dispatch::MetadataEventBatchInput;
use crate::webhook::service::spawn_metadata_event_delivery;

use super::service::OperationContext;

fn workspace_visible_metadata_events<'a>(
    metadata_name: &str,
    events: &'a [MetadataBroadcastEvent],
    resolved: &[crate::events::gate::BroadcastEvent],
) -> Vec<&'a MetadataBroadcastEvent> {
    let filter_workspace_visibility =
        metadata_name == "view" || is_view_child_metadata_name(metadata_name);

    if !filter_workspace_visibility {
        return events.iter().collect();
    }

    events
        .iter()
        .zip(resolved.iter())
        .filter_map(|(event, resolved_event)| {
            resolved_event
                .recipient_user_workspace_ids
                .is_none()
                .then_some(event)
        })
        .collect()
}

fn metadata_collection_hash_key(workspace_id: Uuid, metadata_name: &str) -> Option<String> {
    let supported = matches!(
        metadata_name,
        "fieldMetadataOption"
            | "objectMetadata"
            | "fieldMetadata"
            | "view"
            | "viewField"
            | "viewFieldGroup"
            | "viewGroup"
            | "viewSort"
            | "rowLevelPermissionPredicate"
            | "rowLevelPermissionPredicateGroup"
            | "rowLevelPermissionRule"
            | "viewFilterGroup"
            | "index"
            | "logicFunction"
            | "viewFilter"
            | "role"
            | "roleTarget"
            | "agent"
            | "skill"
            | "pageLayout"
            | "pageLayoutWidget"
            | "pageLayoutTab"
            | "commandMenuItem"
            | "navigationMenuItem"
            | "rolePermissionFlag"
            | "permissionFlag"
            | "objectPermission"
            | "fieldPermission"
            | "frontComponent"
            | "webhook"
            | "applicationVariable"
            | "connectionProvider"
            | "messagingProvider"
            | "mcpServer"
            | "searchFieldMetadata"
            | "timelineActivityType"
            | "settingsMenuItem"
            | "relatedRecordPath"
            | "validationRule"
            | "workflow"
            | "workflowVersion"
            | "agentChatChannel"
            | "agentChatChannelRole"
    );

    supported.then(|| format!("flat{}Maps:{workspace_id}:hash", capitalize(metadata_name)))
}

pub async fn rotate_updated_collection_hash(
    redis: &redis::Client,
    workspace_id: Uuid,
    metadata_name: &str,
) -> Result<Option<String>, redis::RedisError> {
    let Some(key) = metadata_collection_hash_key(workspace_id, metadata_name) else {
        return Ok(None);
    };
    let token = Uuid::new_v4().to_string();
    let mut connection = redis.get_multiplexed_async_connection().await?;
    let _: String = redis::cmd("SET")
        .arg(key)
        .arg(&token)
        .query_async(&mut connection)
        .await?;

    Ok(Some(token))
}

pub async fn current_collection_hashes(
    redis: &redis::Client,
    workspace_id: Uuid,
    metadata_names: &[&str],
) -> Vec<Value> {
    let Ok(mut connection) = redis.get_multiplexed_async_connection().await else {
        return Vec::new();
    };
    let mut hashes = Vec::new();
    for metadata_name in metadata_names {
        let Some(key) = metadata_collection_hash_key(workspace_id, metadata_name) else {
            continue;
        };
        let hash: Option<String> = redis::cmd("GET")
            .arg(&key)
            .query_async(&mut connection)
            .await
            .unwrap_or(None);
        if let Some(hash) = hash {
            hashes.push(json!({
                "__typename": "CollectionHash",
                "collectionName": metadata_name,
                "hash": hash,
            }));
        }
    }
    hashes
}

pub async fn publish_metadata_event(
    ctx: &OperationContext<'_>,
    metadata_name: &str,
    event_type: MetadataEventType,
    record_id: &str,
    before: Option<Value>,
    after: Option<Value>,
    parent_views: Option<&HashMap<String, Value>>,
) {
    let mut properties = Map::new();

    if let Some(before) = before {
        properties.insert(String::from("before"), before);
    }
    if let Some(after) = after {
        properties.insert(String::from("after"), after);
    }

    publish_metadata_events(
        ctx,
        metadata_name,
        vec![MetadataBroadcastEvent::new(
            event_type,
            record_id,
            Value::Object(properties),
        )],
        parent_views,
    )
    .await;
}

pub async fn publish_metadata_events(
    ctx: &OperationContext<'_>,
    metadata_name: &str,
    events: Vec<MetadataBroadcastEvent>,
    parent_views: Option<&HashMap<String, Value>>,
) {
    if events.is_empty() {
        return;
    }

    let updated_collection_hash =
        match rotate_updated_collection_hash(&ctx.state.redis, ctx.workspace_id, metadata_name)
            .await
        {
            Ok(hash) => hash,
            Err(error) => {
                tracing::warn!(
                    workspace_id = %ctx.workspace_id,
                    metadata_name,
                    error = %error,
                    "loading metadata collection hash failed"
                );
                None
            }
        };
    let batch = metadata_event_batch(
        ctx.workspace_id,
        metadata_name,
        events,
        parent_views,
        updated_collection_hash.as_deref(),
    );
    let acl = load_permission_flag_acl(&ctx.state.core_pool, ctx.workspace_id, &["VIEWS"])
        .await
        .unwrap_or_default();

    ctx.state.event_streams.publish_metadata(&batch, &acl);

    let resolved = resolve_broadcast_events(
        batch.metadata_name,
        &batch.events,
        &batch.context,
        batch.updated_collection_hash,
    );
    let webhook_events = workspace_visible_metadata_events(metadata_name, &batch.events, &resolved)
        .into_iter()
        .map(|event| {
            json!({
                "metadataName": metadata_name,
                "type": event.event_type.as_str(),
                "recordId": event.record_id,
                "properties": event.properties,
            })
        })
        .collect::<Vec<_>>();

    if !webhook_events.is_empty() {
        let operation = batch
            .events
            .first()
            .expect("non-empty metadata event batches have an operation")
            .event_type
            .as_str();
        let name = format!("metadata.{metadata_name}.{operation}");
        let user_id = ctx
            .auth
            .and_then(|auth| auth.user_id.map(|id| id.to_string()));
        let api_key_id = ctx
            .auth
            .and_then(|auth| auth.api_key_id.map(|id| id.to_string()));

        spawn_metadata_event_delivery(MetadataEventBatchInput {
            name,
            workspace_id: ctx.workspace_id.to_string(),
            user_id,
            api_key_id,
            events: webhook_events,
        });
    }
}

fn metadata_event_batch<'a>(
    workspace_id: Uuid,
    metadata_name: &'a str,
    events: Vec<MetadataBroadcastEvent>,
    parent_views: Option<&'a HashMap<String, Value>>,
    updated_collection_hash: Option<&'a str>,
) -> MetadataEventBatch<'a> {
    MetadataEventBatch::new(
        workspace_id,
        metadata_name,
        events
            .into_iter()
            .map(|event| with_metadata_update_diff(&event))
            .collect::<Vec<_>>(),
    )
    .with_context(MetadataBroadcastContext::workspace_wide().with_parent_views(parent_views))
    .with_updated_collection_hash(updated_collection_hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::payload::metadata_event_json;
    use crate::events::role_access::channel_grants_rewrite_is_needed;

    fn assert_uuid_v4(token: &str) {
        assert_eq!(
            Uuid::parse_str(token)
                .expect("collection token is a UUID")
                .get_version_num(),
            4
        );
    }

    #[test]
    fn metadata_collection_hash_reaches_the_sse_event_payload() {
        let hash = Uuid::new_v4().to_string();
        assert_uuid_v4(&hash);
        let batch = metadata_event_batch(
            Uuid::new_v4(),
            "view",
            vec![MetadataBroadcastEvent::new(
                MetadataEventType::Created,
                Uuid::new_v4().to_string(),
                json!({ "after": { "name": "Accounts" } }),
            )],
            None,
            Some(&hash),
        );
        let resolved = resolve_broadcast_events(
            batch.metadata_name,
            &batch.events,
            &batch.context,
            batch.updated_collection_hash,
        );
        let payload = metadata_event_json(&resolved[0]);

        assert_eq!(payload["updatedCollectionHash"], hash);
    }

    #[test]
    fn private_view_metadata_events_are_excluded_from_webhook_jobs() {
        let workspace_id = Uuid::new_v4();
        let creator_id = Uuid::new_v4().to_string();
        let private_event = MetadataBroadcastEvent::new(
            MetadataEventType::Created,
            Uuid::new_v4().to_string(),
            json!({
                "after": {
                    "visibility": "UNLISTED",
                    "createdByUserWorkspaceId": creator_id
                }
            }),
        );
        let private_hash = Uuid::new_v4().to_string();
        let private_batch = metadata_event_batch(
            workspace_id,
            "view",
            vec![private_event],
            None,
            Some(&private_hash),
        );
        let private_resolved = resolve_broadcast_events(
            private_batch.metadata_name,
            &private_batch.events,
            &private_batch.context,
            private_batch.updated_collection_hash,
        );

        assert!(workspace_visible_metadata_events(
            "view",
            &private_batch.events,
            &private_resolved
        )
        .is_empty());

        let workspace_event = MetadataBroadcastEvent::new(
            MetadataEventType::Created,
            Uuid::new_v4().to_string(),
            json!({ "after": { "visibility": "WORKSPACE" } }),
        );
        let workspace_hash = Uuid::new_v4().to_string();
        let workspace_batch = metadata_event_batch(
            workspace_id,
            "view",
            vec![workspace_event],
            None,
            Some(&workspace_hash),
        );
        let workspace_resolved = resolve_broadcast_events(
            workspace_batch.metadata_name,
            &workspace_batch.events,
            &workspace_batch.context,
            workspace_batch.updated_collection_hash,
        );

        assert_eq!(
            workspace_visible_metadata_events("view", &workspace_batch.events, &workspace_resolved)
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation() {
        let url = std::env::var("TEST_METADATA_REDIS_URL")
            .expect("test-workspace.sh configures metadata token Redis");
        let redis = redis::Client::open(url).expect("opening metadata token Redis");
        let workspace_id = Uuid::new_v4();
        let first_view = rotate_updated_collection_hash(&redis, workspace_id, "view")
            .await
            .expect("rotating view collection token")
            .expect("view collection is supported");
        assert_uuid_v4(&first_view);
        let expected_view_key = format!("flatViewMaps:{workspace_id}:hash");
        assert_eq!(
            metadata_collection_hash_key(workspace_id, "view").as_deref(),
            Some(expected_view_key.as_str())
        );

        let field_token = rotate_updated_collection_hash(&redis, workspace_id, "fieldMetadata")
            .await
            .expect("rotating field metadata collection token")
            .expect("field metadata collection is supported");
        assert_uuid_v4(&field_token);
        assert_ne!(first_view, field_token);

        let mut connection = redis
            .get_multiplexed_async_connection()
            .await
            .expect("connecting to metadata token Redis");
        let stored_view_token: String = redis::cmd("GET")
            .arg(&expected_view_key)
            .query_async(&mut connection)
            .await
            .expect("reading the unchanged view token");
        assert_eq!(stored_view_token, first_view);

        let second_view = rotate_updated_collection_hash(&redis, workspace_id, "view")
            .await
            .expect("rotating view token after mutation")
            .expect("view collection is supported");
        assert_uuid_v4(&second_view);
        assert_ne!(first_view, second_view);

        let stored_field_token: String = redis::cmd("GET")
            .arg(metadata_collection_hash_key(workspace_id, "fieldMetadata").unwrap())
            .query_async(&mut connection)
            .await
            .expect("reading field metadata token");
        assert_eq!(stored_field_token, field_token);
        let stored_view_token: String = redis::cmd("GET")
            .arg(expected_view_key)
            .query_async(&mut connection)
            .await
            .expect("reading the rotated view token");
        assert_eq!(stored_view_token, second_view);

        assert!(
            rotate_updated_collection_hash(&redis, workspace_id, "unsupportedName")
                .await
                .expect("unsupported names do not need a cache token")
                .is_none()
        );
        assert!(metadata_collection_hash_key(workspace_id, "indexMetadata").is_none());
        assert_eq!(
            metadata_collection_hash_key(workspace_id, "agent").as_deref(),
            Some(format!("flatAgentMaps:{workspace_id}:hash").as_str())
        );
    }

    #[test]
    fn a_role_update_publishes_the_upstream_diff_for_the_sse_and_webhook_copies() {
        let before = json!({
            "id": "role-1",
            "label": "Admin",
            "canAccessAllAgentChatChannels": false,
        });
        let after = json!({
            "id": "role-1",
            "label": "Admin",
            "canAccessAllAgentChatChannels": true,
        });
        let hash = Uuid::new_v4().to_string();
        let batch = metadata_event_batch(
            Uuid::new_v4(),
            "role",
            vec![MetadataBroadcastEvent::new(
                MetadataEventType::Updated,
                "role-1",
                json!({ "before": before, "after": after }),
            )],
            None,
            Some(&hash),
        );
        let resolved = resolve_broadcast_events(
            batch.metadata_name,
            &batch.events,
            &batch.context,
            batch.updated_collection_hash,
        );
        let frame = metadata_event_json(&resolved[0]);
        let webhook_body = json!({
            "metadataName": batch.metadata_name,
            "type": batch.events[0].event_type.as_str(),
            "recordId": batch.events[0].record_id,
            "properties": batch.events[0].properties,
        });

        assert_eq!(
            frame["properties"]["updatedFields"],
            json!(["canAccessAllAgentChatChannels"])
        );
        assert_eq!(
            frame["properties"]["diff"]["canAccessAllAgentChatChannels"],
            json!({ "before": false, "after": true })
        );
        assert_eq!(frame["type"], "updated");
        assert_eq!(
            webhook_body["properties"]["diff"]["canAccessAllAgentChatChannels"]["after"],
            json!(true)
        );
        assert!(channel_grants_rewrite_is_needed(&batch.events));
    }

    #[test]
    fn a_gated_workflow_update_broadcast_keeps_the_picker_keys_without_the_diff() {
        let hash = Uuid::new_v4().to_string();
        let batch = metadata_event_batch(
            Uuid::new_v4(),
            "workflow",
            vec![MetadataBroadcastEvent::new(
                MetadataEventType::Updated,
                "workflow-1",
                json!({
                    "before": { "id": "workflow-1", "name": "first", "status": "ACTIVE" },
                    "after": { "id": "workflow-1", "name": "second", "status": "ACTIVE" },
                }),
            )],
            None,
            Some(&hash),
        );
        let resolved = resolve_broadcast_events(
            batch.metadata_name,
            &batch.events,
            &batch.context,
            batch.updated_collection_hash,
        );

        assert_eq!(
            resolved[0].properties,
            json!({
                "updatedFields": ["name"],
                "before": { "id": "workflow-1" },
                "after": { "id": "workflow-1" },
            })
        );
    }
}
