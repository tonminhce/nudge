use std::collections::HashMap;

use serde_json::{json, Map, Value};
use uuid::Uuid;

use crate::events::acl::load_permission_flag_acl;
use crate::events::constants::is_view_child_metadata_name;
use crate::events::gate::{
    resolve_broadcast_events, with_metadata_update_diff, MetadataBroadcastContext,
    MetadataBroadcastEvent, MetadataEventType,
};
use crate::events::outbox::{self, OutboxBatch, OutboxEventBatch};
use crate::events::registry::MetadataEventBatch;
use crate::metadata::names::capitalize;
use crate::query::runner::actors::ActorContext;
use crate::webhook::dispatch::MetadataEventBatchInput;
use crate::webhook::service::{enqueue_metadata_event_batch, spawn_metadata_event_delivery};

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

fn metadata_outbox_batches(
    metadata_name: &str,
    events: &[MetadataBroadcastEvent],
    updated_collection_hash: Option<&str>,
) -> Vec<OutboxEventBatch> {
    let mut groups: Vec<(MetadataEventType, Vec<Value>)> = Vec::new();

    for event in events {
        let payload = json!({
            "recordId": event.record_id,
            "properties": event.properties,
        });
        match groups
            .iter_mut()
            .find(|(event_type, _)| *event_type == event.event_type)
        {
            Some((_, group)) => group.push(payload),
            None => groups.push((event.event_type, vec![payload])),
        }
    }

    groups
        .into_iter()
        .map(|(event_type, group)| {
            OutboxEventBatch::metadata(
                metadata_name,
                event_type,
                group,
                updated_collection_hash.map(str::to_string),
            )
        })
        .collect()
}

async fn record_metadata_outbox(
    state: &crate::state::AppState,
    batch: &OutboxBatch,
) -> Option<Uuid> {
    let Ok(mut connection) = state.core_pool.acquire().await else {
        tracing::warn!(
            workspace_id = %batch.workspace_id,
            "acquiring the metadata outbox connection failed"
        );

        return None;
    };

    match outbox::insert(&mut connection, batch).await {
        Ok(rows) if rows > 0 => Some(batch.batch_id),
        Ok(_) => None,
        Err(error) => {
            tracing::warn!(
                workspace_id = %batch.workspace_id,
                error = %error,
                "metadata event outbox insert failed"
            );

            None
        }
    }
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
    let actor = ctx.auth.map(ActorContext::from_auth);
    let outbox_batch = OutboxBatch::new(
        ctx.workspace_id,
        actor.as_ref(),
        metadata_outbox_batches(
            metadata_name,
            &batch.events,
            updated_collection_hash.as_deref(),
        ),
    );
    let persisted = if outbox_batch.is_empty() {
        None
    } else {
        record_metadata_outbox(ctx.state, &outbox_batch).await
    };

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
    let mut relay_rows = false;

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
        let input = MetadataEventBatchInput {
            name,
            workspace_id: ctx.workspace_id.to_string(),
            user_id,
            api_key_id,
            events: webhook_events,
        };

        if enqueue_metadata_event_batch(&input).await {
            relay_rows = true;
        } else {
            spawn_metadata_event_delivery(input);
        }
    } else {
        relay_rows = true;
    }

    if relay_rows {
        if let Some(batch_id) = persisted {
            if let Err(error) = outbox::mark_batch_dispatched(&ctx.state.core_pool, batch_id).await
            {
                tracing::warn!(
                    workspace_id = %ctx.workspace_id,
                    metadata_name,
                    error = %error,
                    "marking the metadata outbox batch dispatched failed"
                );
            }
        }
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

    use crate::metadata::api::graphql::FieldSelection;

    type OutboxRow = (Option<String>, Option<String>, String, Option<String>);

    fn lane_auth(workspace_id: Uuid) -> crate::auth::middleware::AuthContext {
        crate::auth::middleware::AuthContext {
            token_type: crate::auth::jwt_service::TokenType::Access,
            user_id: Some(Uuid::new_v4()),
            workspace_id: Some(workspace_id),
            user_workspace_id: None,
            workspace_member_id: None,
            api_key_id: None,
            api_key_name: None,
            agent_id: None,
            auth_provider: None,
            application: None,
            is_impersonating: false,
        }
    }

    fn lane_selection(name: &str) -> FieldSelection {
        FieldSelection {
            alias: None,
            name: name.to_string(),
            line: 1,
            column: 1,
            arguments: Vec::new(),
            selection: Vec::new(),
            spreads: Vec::new(),
            type_condition: None,
        }
    }

    fn created_view_event(record_id: &str) -> MetadataBroadcastEvent {
        MetadataBroadcastEvent::new(
            MetadataEventType::Created,
            record_id,
            json!({
                "after": {
                    "id": record_id,
                    "name": "Durable view",
                    "visibility": "WORKSPACE",
                }
            }),
        )
    }

    async fn lane_state() -> Option<(
        crate::state::AppState,
        Uuid,
        crate::queue::QueueInstallGuard,
    )> {
        let url = std::env::var("NUDGE_TEST_DATABASE_URL")
            .ok()
            .filter(|url| !url.trim().is_empty())?;
        let redis_url = crate::test_support::test_redis_url()?;
        crate::workspace_migrations::ddl::test_support::migrate_core(&url)
            .await
            .expect("applying the core migrations");
        let mut config = crate::query::runner::test_support::test_config(url);
        config.redis_url = redis_url;
        let state = crate::state::AppState::connect(&config)
            .await
            .expect("connecting the metadata durability lane");
        let queue = crate::queue::install_scoped(state.core_pool.clone());

        Some((state, Uuid::new_v4(), queue))
    }

    async fn outbox_rows(pool: &sqlx::PgPool, workspace_id: Uuid) -> Vec<OutboxRow> {
        sqlx::query_as(
            "SELECT \"eventName\", \"metadataName\", status, \
             payload->'events'->0->>'recordId' FROM core.\"databaseEvent\" \
             WHERE \"workspaceId\" = $1 ORDER BY \"createdAt\"",
        )
        .bind(workspace_id)
        .fetch_all(pool)
        .await
        .expect("reading the metadata outbox rows")
    }

    fn rows_with_status<'a>(rows: &'a [OutboxRow], status: &str) -> Vec<&'a OutboxRow> {
        rows.iter().filter(|row| row.2 == status).collect()
    }

    async fn queued_metadata_batch(
        pool: &sqlx::PgPool,
        payload: &Value,
    ) -> Option<(String, Value, i32, bool)> {
        let workspace_id = payload["workspaceId"]
            .as_str()
            .expect("the batch input carries the workspace id");
        let record_id = payload["events"][0]["recordId"]
            .as_str()
            .expect("the batch input carries the record id");
        sqlx::query_as(
            "SELECT status, payload, \"maxAttempts\", \"isSystemJob\" FROM core.\"queueJob\" \
             WHERE name = $1 AND payload->>'workspaceId' = $2 \
               AND payload->'events'->0->>'recordId' = $3",
        )
        .bind(crate::webhook::service::DURABLE_METADATA_BATCH_JOB)
        .bind(workspace_id)
        .bind(record_id)
        .fetch_optional(pool)
        .await
        .expect("reading the queued metadata batch")
    }

    #[tokio::test]
    async fn a_published_metadata_event_is_written_before_it_is_broadcast() {
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let Some((state, workspace_id, _queue)) = lane_state().await else {
            eprintln!(
                "skipping the metadata write-order test: NUDGE_TEST_DATABASE_URL or TEST_REDIS_URL is unset"
            );
            return;
        };
        let auth = lane_auth(workspace_id);
        let selection = lane_selection("createOneView");
        let variables = json!({});
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &selection,
            variables: &variables,
            is_query: false,
        };
        let record_id = Uuid::new_v4().to_string();
        let event_id = format!("meta-order-{}", Uuid::new_v4().simple());
        let mut receiver = state
            .event_streams
            .open(workspace_id, event_id, &auth)
            .expect("opening the metadata durability lane stream");
        let stale_record_id = Uuid::new_v4().to_string();
        let prewritten = OutboxBatch::new(
            workspace_id,
            Some(&ActorContext::from_auth(&auth)),
            vec![OutboxEventBatch::metadata(
                "view",
                MetadataEventType::Created,
                vec![json!({ "recordId": stale_record_id, "properties": json!({}) })],
                None,
            )],
        );
        let mut connection = state
            .core_pool
            .acquire()
            .await
            .expect("lane connection for the pre-committed batch");
        outbox::insert(&mut connection, &prewritten)
            .await
            .expect("pre-committing a metadata outbox batch");
        drop(connection);

        publish_metadata_events(&ctx, "view", vec![created_view_event(&record_id)], None).await;

        let rows = outbox_rows(&state.core_pool, workspace_id).await;
        let pending = rows_with_status(&rows, "PENDING");
        assert_eq!(
            pending.len(),
            1,
            "the batch written before a crash stays recoverable while the live publish runs, \
             got {rows:?}"
        );
        assert_eq!(pending[0].3.as_deref(), Some(stale_record_id.as_str()));
        let dispatched = rows_with_status(&rows, "DISPATCHED");
        assert_eq!(
            dispatched.len(),
            1,
            "the live publish marks its own batch dispatched once the durable enqueue answers, \
             got {rows:?}"
        );
        assert_eq!(dispatched[0].3.as_deref(), Some(record_id.as_str()));
        assert!(
            rows.iter()
                .all(|(event_name, metadata_name, _, _)| event_name.as_deref()
                    == Some("metadata.view.created")
                    && metadata_name.as_deref() == Some("view")),
            "the metadata rows carry the upstream event name and metadata name, got {rows:?}"
        );

        let frame = tokio::time::timeout(std::time::Duration::from_secs(5), receiver.recv())
            .await
            .expect("the broadcast reaches the subscriber")
            .expect("the event stream stays open");
        assert_eq!(
            frame["metadataEvents"][0]["recordId"].as_str(),
            Some(record_id.as_str()),
            "the observer consumed the published metadata event"
        );
        assert_eq!(
            frame["metadataEvents"][0]["type"].as_str(),
            Some(MetadataEventType::Created.as_str())
        );

        let mut redis = state
            .redis
            .get_multiplexed_async_connection()
            .await
            .expect("the lane redis is reachable");
        let token: Option<String> = redis::cmd("GET")
            .arg(format!("flatViewMaps:{workspace_id}:hash"))
            .query_async(&mut redis)
            .await
            .expect("reading the rotated view collection token");
        assert_eq!(
            token.as_deref(),
            frame["metadataEvents"][0]["updatedCollectionHash"].as_str(),
            "the broadcast carries the token the collection key now holds"
        );

        sqlx::query("DELETE FROM core.\"databaseEvent\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("cleaning the metadata durability lane rows");
    }

    #[tokio::test]
    async fn a_published_metadata_event_reaches_the_durable_webhook_queue_not_a_detached_task() {
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let Some((state, workspace_id, _queue)) = lane_state().await else {
            eprintln!(
                "skipping the metadata queue test: NUDGE_TEST_DATABASE_URL or TEST_REDIS_URL is unset"
            );
            return;
        };
        let auth = lane_auth(workspace_id);
        let selection = lane_selection("createOneView");
        let variables = json!({});
        let ctx = OperationContext {
            state: &state,
            workspace_id,
            auth: Some(&auth),
            selection: &selection,
            variables: &variables,
            is_query: false,
        };
        let record_id = Uuid::new_v4().to_string();
        let queue_pool = crate::queue::pool().expect("the lane installs the durable queue pool");

        publish_metadata_events(&ctx, "view", vec![created_view_event(&record_id)], None).await;

        let input = json!({
            "workspaceId": workspace_id.to_string(),
            "events": [ { "recordId": record_id } ],
        });
        let (status, payload, max_attempts, is_system_job) =
            queued_metadata_batch(&queue_pool, &input).await.expect(
                "the metadata webhook batch is a core.queueJob row so it outlives the request",
            );
        assert_eq!(status, "waiting");
        assert_eq!(
            payload["name"].as_str(),
            Some("metadata.view.created"),
            "the queued job carries the upstream metadata event name"
        );
        assert_eq!(
            payload["events"][0]["metadataName"].as_str(),
            Some("view"),
            "the queued job keeps the metadata payload the webhook matches on"
        );
        assert_eq!(
            payload["events"][0]["type"].as_str(),
            Some(MetadataEventType::Created.as_str())
        );
        assert_eq!(
            max_attempts,
            1 + crate::webhook::service::DURABLE_BATCH_RETRY_LIMIT as i32,
            "the metadata batch gets the same retry window as the record batch"
        );
        assert!(
            is_system_job,
            "the queue row is written with the default system scope the record batch uses"
        );
        assert_eq!(
            rows_with_status(
                &outbox_rows(&state.core_pool, workspace_id).await,
                "DISPATCHED"
            )
            .len(),
            1,
            "the outbox row only stops being recoverable after the durable enqueue"
        );

        sqlx::query("DELETE FROM core.\"databaseEvent\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&state.core_pool)
            .await
            .expect("cleaning the metadata durability lane rows");
        sqlx::query("DELETE FROM core.\"queueJob\" WHERE name = $1")
            .bind(crate::webhook::service::DURABLE_METADATA_BATCH_JOB)
            .execute(&queue_pool)
            .await
            .expect("cleaning the queued metadata batches");
    }

    #[test]
    fn metadata_outbox_batches_group_events_by_type_and_keep_the_record_payload() {
        let hash = Uuid::new_v4().to_string();
        let groups = metadata_outbox_batches(
            "view",
            &[
                created_view_event("view-1"),
                MetadataBroadcastEvent::new(
                    MetadataEventType::Deleted,
                    "view-2",
                    json!({ "before": { "id": "view-2" } }),
                ),
                created_view_event("view-3"),
            ],
            Some(&hash),
        );

        assert_eq!(groups.len(), 2, "events group by type in first-seen order");
        assert_eq!(groups[0].metadata_name.as_deref(), Some("view"));
        assert_eq!(groups[0].action, MetadataEventType::Created.as_str());
        assert_eq!(groups[0].events.len(), 2);
        assert_eq!(groups[1].action, MetadataEventType::Deleted.as_str());
        assert_eq!(
            groups[0].updated_collection_hash.as_deref(),
            Some(hash.as_str())
        );
        assert_eq!(
            groups[0].event_name().as_deref(),
            Some("metadata.view.created"),
            "the outbox row is written with the upstream metadata event name"
        );
        assert_eq!(
            groups[0].events[0]["recordId"].as_str(),
            Some("view-1"),
            "the relay re-reads the record id and properties from the outbox payload"
        );
        assert_eq!(
            groups[0].events[0]["properties"]["after"]["name"].as_str(),
            Some("Durable view")
        );
    }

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
