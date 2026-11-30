use std::collections::HashMap;

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::events::acl::load_permission_flag_acl;
use crate::events::constants::is_view_child_metadata_name;
use crate::events::gate::{
    resolve_broadcast_events, MetadataBroadcastContext, MetadataBroadcastEvent, MetadataEventType,
};
use crate::events::registry::MetadataEventBatch;
use crate::webhook::dispatch::MetadataEventBatchInput;
use crate::webhook::service::spawn_metadata_event_delivery;
use sqlx::PgPool;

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

fn metadata_collection_table(metadata_name: &str) -> Option<&'static str> {
    match metadata_name {
        "objectMetadata" => Some("\"objectMetadata\""),
        "fieldMetadata" => Some("\"fieldMetadata\""),
        "index" | "indexMetadata" => Some("\"indexMetadata\""),
        "view" => Some("view"),
        "viewField" => Some("\"viewField\""),
        "viewFieldGroup" => Some("\"viewFieldGroup\""),
        "viewFilter" => Some("\"viewFilter\""),
        "viewFilterGroup" => Some("\"viewFilterGroup\""),
        "viewGroup" => Some("\"viewGroup\""),
        "viewSort" => Some("\"viewSort\""),
        _ => None,
    }
}

fn hash_metadata_collection(metadata_name: &str, rows: &mut [Value]) -> String {
    rows.sort_by(|left, right| {
        left.get("id")
            .and_then(Value::as_str)
            .cmp(&right.get("id").and_then(Value::as_str))
    });
    let payload = serde_json::to_vec(&(metadata_name, rows))
        .expect("metadata collection rows are JSON serializable");
    hex::encode(Sha256::digest(payload))
}

async fn load_updated_collection_hash(
    pool: &PgPool,
    workspace_id: Uuid,
    metadata_name: &str,
) -> Result<Option<String>, sqlx::Error> {
    if metadata_name == "index" {
        let statement = "SELECT COALESCE(jsonb_agg( \
             to_jsonb(index_entity) || jsonb_build_object( \
                 'universalFlatIndexFieldMetadatas', \
                 COALESCE((SELECT jsonb_agg(to_jsonb(index_field) \
                     ORDER BY index_field.\"order\", index_field.id) \
                     FROM core.\"indexFieldMetadata\" AS index_field \
                     WHERE index_field.\"indexMetadataId\" = index_entity.id \
                       AND index_field.\"workspaceId\" = index_entity.\"workspaceId\"), \
                     '[]'::jsonb) \
             ) ORDER BY index_entity.id), '[]'::jsonb) \
             FROM core.\"indexMetadata\" AS index_entity \
             WHERE index_entity.\"workspaceId\" = $1";
        let rows: Value = sqlx::query_scalar(statement)
            .bind(workspace_id)
            .fetch_one(pool)
            .await?;
        let mut rows = rows.as_array().cloned().unwrap_or_default();
        return Ok(Some(hash_metadata_collection(metadata_name, &mut rows)));
    }

    let Some(table_name) = metadata_collection_table(metadata_name) else {
        return Ok(None);
    };
    let statement = format!(
        "SELECT COALESCE(jsonb_agg(to_jsonb(metadata_entity) ORDER BY metadata_entity.id), \
         '[]'::jsonb) FROM core.{table_name} AS metadata_entity \
         WHERE metadata_entity.\"workspaceId\" = $1"
    );
    let rows: Value = sqlx::query_scalar(&statement)
        .bind(workspace_id)
        .fetch_one(pool)
        .await?;
    let mut rows = rows.as_array().cloned().unwrap_or_default();

    Ok(Some(hash_metadata_collection(metadata_name, &mut rows)))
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

    let event = MetadataBroadcastEvent::new(event_type, record_id, Value::Object(properties));
    let updated_collection_hash =
        match load_updated_collection_hash(&ctx.state.core_pool, ctx.workspace_id, metadata_name)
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
        event,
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
        let operation = batch.events[0].event_type.as_str();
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
    event: MetadataBroadcastEvent,
    parent_views: Option<&'a HashMap<String, Value>>,
    updated_collection_hash: Option<&'a str>,
) -> MetadataEventBatch<'a> {
    MetadataEventBatch::new(workspace_id, metadata_name, vec![event])
        .with_context(MetadataBroadcastContext::workspace_wide().with_parent_views(parent_views))
        .with_updated_collection_hash(updated_collection_hash)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::payload::metadata_event_json;

    #[test]
    fn metadata_collection_hash_reaches_the_sse_event_payload() {
        let hash = hash_metadata_collection(
            "view",
            &mut [
                json!({ "id": "view-2", "name": "People" }),
                json!({ "id": "view-1", "name": "Accounts" }),
            ],
        );
        let batch = metadata_event_batch(
            Uuid::new_v4(),
            "view",
            MetadataBroadcastEvent::new(
                MetadataEventType::Created,
                Uuid::new_v4().to_string(),
                json!({ "after": { "name": "Accounts" } }),
            ),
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
        let private_hash = hash_metadata_collection(
            "view",
            &mut [json!({ "id": "private-view", "visibility": "UNLISTED" })],
        );
        let private_batch = metadata_event_batch(
            workspace_id,
            "view",
            private_event,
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
        let workspace_hash = hash_metadata_collection(
            "view",
            &mut [json!({ "id": "workspace-view", "visibility": "WORKSPACE" })],
        );
        let workspace_batch = metadata_event_batch(
            workspace_id,
            "view",
            workspace_event,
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

    #[test]
    fn metadata_collection_hash_is_stable_and_changes_with_persisted_rows() {
        let mut first = [
            json!({ "id": "row-2", "updatedAt": "2026-11-30T00:00:00Z" }),
            json!({ "id": "row-1", "updatedAt": "2026-11-29T00:00:00Z" }),
        ];
        let mut reordered = [first[1].clone(), first[0].clone()];
        let expected = hash_metadata_collection("view", &mut first);

        assert_eq!(hash_metadata_collection("view", &mut reordered), expected);
        reordered[0]["updatedAt"] = json!("2026-11-30T01:00:00Z");
        assert_ne!(hash_metadata_collection("view", &mut reordered), expected);
        assert_ne!(hash_metadata_collection("index", &mut reordered), expected);
    }
}
