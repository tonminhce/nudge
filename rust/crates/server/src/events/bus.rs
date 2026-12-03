use std::collections::HashMap;
use std::time::Duration;

use futures_util::StreamExt;
use redis::Client;
use serde_json::json;
use serde_json::Value;
use tokio::sync::mpsc;
use tokio::sync::watch;
use uuid::Uuid;

use crate::events::constants::EVENT_STREAM_TTL_MS;
use crate::events::gate::MetadataBroadcastContext;
use crate::events::gate::MetadataBroadcastEvent;
use crate::events::gate::MetadataEventType;
use crate::events::payload::QueueJobEvent;
use crate::events::registry::MetadataEventBatch;
use crate::events::RecordBroadcastEvent;
use crate::query::runner::actors::ActorSource;
use crate::query::runner::ActorContext;
use crate::query::runner::RunnerSchema;
use crate::state::AppState;

pub const EVENT_STREAM_CHANNEL: &str = "EVENT_STREAM_CHANNEL";
pub const EVENT_STREAM_NAMESPACE: &str = "6ba7b810-9dad-11d1-80b4-00c04fd430c8";

pub fn event_stream_channel_id(event_stream_id: &str) -> String {
    let namespace = Uuid::parse_str(EVENT_STREAM_NAMESPACE)
        .expect("the upstream event stream namespace parses");
    Uuid::new_v5(&namespace, event_stream_id.as_bytes()).to_string()
}

pub fn event_stream_channel(workspace_id: Uuid, event_stream_id: &str) -> String {
    format!(
        "{EVENT_STREAM_CHANNEL}:{workspace_id}:{}",
        event_stream_channel_id(event_stream_id)
    )
}

pub fn active_streams_key(workspace_id: Uuid) -> String {
    format!("workspace:{workspace_id}:activeStreams")
}

const CHANNEL_LOOKUPS_CACHE_MS: u64 = 250;

fn record_message(
    node_id: &str,
    workspace_id: Uuid,
    object_metadata_id: Uuid,
    action: &str,
    object_name_singular: &str,
    events: &[RecordBroadcastEvent],
    actor: Option<&ActorContext>,
) -> Value {
    let (user_id, workspace_member_id) = crate::events::record::actor_ids(actor);
    json!({
        "kind": "record",
        "nodeId": node_id,
        "workspaceId": workspace_id.to_string(),
        "objectMetadataId": object_metadata_id.to_string(),
        "action": action,
        "objectNameSingular": object_name_singular,
        "events": events
            .iter()
            .map(|event| json!({ "recordId": event.record_id, "properties": event.properties }))
            .collect::<Vec<Value>>(),
        "userId": user_id,
        "workspaceMemberId": workspace_member_id,
        "actorSource": actor.map(|actor| actor.source.as_str()),
    })
}

fn context_map(entries: Option<&HashMap<String, Value>>) -> Value {
    match entries {
        Some(entries) => Value::Object(
            entries
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect::<serde_json::Map<String, Value>>(),
        ),
        None => Value::Null,
    }
}

fn context_entries(value: &Value) -> Option<HashMap<String, Value>> {
    let entries = value.as_object()?;
    Some(
        entries
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect::<HashMap<String, Value>>(),
    )
}

fn metadata_message(node_id: &str, batch: &MetadataEventBatch<'_>) -> Value {
    json!({
        "kind": "metadata",
        "nodeId": node_id,
        "workspaceId": batch.workspace_id.to_string(),
        "metadataName": batch.metadata_name,
        "updatedCollectionHash": batch.updated_collection_hash,
        "parentViews": context_map(batch.context.parent_views()),
        "parentWorkflows": context_map(batch.context.parent_workflows()),
        "morphRelationHeads": context_map(batch.context.morph_relation_heads()),
        "events": batch
            .events
            .iter()
            .map(|event| {
                json!({
                    "type": event.event_type.as_str(),
                    "recordId": event.record_id,
                    "properties": event.properties,
                })
            })
            .collect::<Vec<Value>>(),
    })
}

fn queue_job_message(
    node_id: &str,
    workspace_id: Uuid,
    user_workspace_id: Option<Uuid>,
    event: &QueueJobEvent,
) -> Value {
    json!({
        "kind": "queue-job",
        "nodeId": node_id,
        "workspaceId": workspace_id.to_string(),
        "userWorkspaceId": user_workspace_id.map(|id| id.to_string()),
        "job": event.to_json(),
    })
}

pub(crate) struct FanOut {
    node_id: String,
    sender: mpsc::UnboundedSender<Value>,
}
impl FanOut {
    pub(crate) fn node_id(&self) -> &str {
        &self.node_id
    }

    fn send(&self, message: Value) {
        let _ = self.sender.send(message);
    }

    pub(crate) fn publish_record_batch(
        &self,
        workspace_id: Uuid,
        object_metadata_id: Uuid,
        action: &str,
        object_name_singular: &str,
        events: &[RecordBroadcastEvent],
        actor: Option<&ActorContext>,
    ) {
        self.send(record_message(
            &self.node_id,
            workspace_id,
            object_metadata_id,
            action,
            object_name_singular,
            events,
            actor,
        ));
    }

    pub(crate) fn publish_metadata_batch(&self, batch: &MetadataEventBatch<'_>) {
        self.send(metadata_message(&self.node_id, batch));
    }

    pub(crate) fn publish_queue_job(
        &self,
        workspace_id: Uuid,
        user_workspace_id: Option<Uuid>,
        event: &QueueJobEvent,
    ) {
        self.send(queue_job_message(
            &self.node_id,
            workspace_id,
            user_workspace_id,
            event,
        ));
    }
}

pub(crate) fn attach(state: &AppState) {
    if state.event_streams.fan_out().is_some() {
        return;
    }
    if tokio::runtime::Handle::try_current().is_err() {
        return;
    }
    let (sender, receiver) = mpsc::unbounded_channel();
    let fan_out = FanOut {
        node_id: Uuid::new_v4().to_string(),
        sender,
    };
    if !state.event_streams.attach_bus(fan_out) {
        return;
    }
    tokio::spawn(run_drain(state.redis.clone(), receiver));
}

async fn run_drain(client: Client, mut receiver: mpsc::UnboundedReceiver<Value>) {
    let mut known: HashMap<Uuid, (std::time::Instant, Vec<String>)> = HashMap::new();
    while let Some(message) = receiver.recv().await {
        let Some(workspace_id) = message
            .get("workspaceId")
            .and_then(Value::as_str)
            .and_then(|value| Uuid::parse_str(value).ok())
        else {
            continue;
        };
        let fresh = known.get(&workspace_id).is_some_and(|(fetched_at, _)| {
            fetched_at.elapsed() < Duration::from_millis(CHANNEL_LOOKUPS_CACHE_MS)
        });
        if !fresh {
            let Ok(mut connection) = client.get_multiplexed_async_connection().await else {
                continue;
            };
            let members = redis::cmd("SMEMBERS")
                .arg(active_streams_key(workspace_id))
                .query_async::<Vec<String>>(&mut connection)
                .await
                .unwrap_or_default();
            known.insert(workspace_id, (std::time::Instant::now(), members));
        }
        let Some(members) = known.get(&workspace_id).cloned() else {
            continue;
        };
        let (_, members) = members;
        if members.is_empty() {
            continue;
        }
        let Ok(mut connection) = client.get_multiplexed_async_connection().await else {
            continue;
        };
        let payload = message.to_string();
        for channel_id in members {
            let channel = format!("{EVENT_STREAM_CHANNEL}:{workspace_id}:{channel_id}");
            if let Err(error) = redis::cmd("PUBLISH")
                .arg(&channel)
                .arg(&payload)
                .query_async::<i64>(&mut connection)
                .await
            {
                tracing::warn!(channel, error = %error, "event stream fan out publish failed");
            }
        }
    }
}

pub(crate) struct BusSubscription {
    stop: Option<watch::Sender<bool>>,
    reader: Option<tokio::task::JoinHandle<()>>,
    removal: Option<(Client, String, String)>,
}

impl Drop for BusSubscription {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(true);
        }
        if let Some(reader) = self.reader.take() {
            reader.abort();
        }
        let Some((client, key, channel_id)) = self.removal.take() else {
            return;
        };
        if tokio::runtime::Handle::try_current().is_err() {
            return;
        }
        tokio::spawn(async move {
            if let Ok(mut connection) = client.get_multiplexed_async_connection().await {
                let _ = redis::cmd("SREM")
                    .arg(&key)
                    .arg(&channel_id)
                    .query_async::<i64>(&mut connection)
                    .await;
            }
        });
    }
}

async fn refresh_active_streams(
    client: &Client,
    workspace_id: Uuid,
    channel_id: &str,
) -> redis::RedisResult<()> {
    let key = active_streams_key(workspace_id);
    let mut connection = client.get_multiplexed_async_connection().await?;
    redis::cmd("SADD")
        .arg(&key)
        .arg(channel_id)
        .query_async::<i64>(&mut connection)
        .await?;
    redis::cmd("EXPIRE")
        .arg(&key)
        .arg((EVENT_STREAM_TTL_MS / 1_000) as i64)
        .query_async::<bool>(&mut connection)
        .await?;
    Ok(())
}

pub(crate) async fn subscribe(
    state: &AppState,
    workspace_id: Uuid,
    event_stream_id: &str,
) -> Option<BusSubscription> {
    let node_id = state.event_streams.fan_out()?.node_id().to_string();
    let channel_id = event_stream_channel_id(event_stream_id);
    if refresh_active_streams(&state.redis, workspace_id, &channel_id)
        .await
        .is_err()
    {
        return None;
    }
    let Ok(mut pubsub) = state.redis.get_async_pubsub().await else {
        return None;
    };
    let channel = event_stream_channel(workspace_id, event_stream_id);
    if pubsub.subscribe(&channel).await.is_err() {
        return None;
    }
    let (stop_tx, stop_rx) = watch::channel(false);
    let reader = tokio::spawn(run_reader(
        state.clone(),
        workspace_id,
        event_stream_id.to_string(),
        node_id,
        pubsub,
        stop_rx,
    ));
    Some(BusSubscription {
        stop: Some(stop_tx),
        reader: Some(reader),
        removal: Some((
            state.redis.clone(),
            active_streams_key(workspace_id),
            channel_id,
        )),
    })
}

async fn run_reader(
    state: AppState,
    workspace_id: Uuid,
    event_stream_id: String,
    node_id: String,
    mut pubsub: redis::aio::PubSub,
    mut stop: watch::Receiver<bool>,
) {
    let mut messages = pubsub.on_message();
    let mut ttl = tokio::time::interval(Duration::from_millis(EVENT_STREAM_TTL_MS / 5));
    ttl.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            stopped = stop.changed() => {
                if stopped.is_err() || *stop.borrow_and_update() {
                    break;
                }
            }
            _ = ttl.tick() => {
                let _ = refresh_active_streams(
                    &state.redis,
                    workspace_id,
                    &event_stream_channel_id(&event_stream_id),
                )
                .await;
            }
            message = messages.next() => {
                let Some(message) = message else {
                    break;
                };
                let Ok(payload) = message.get_payload::<String>() else {
                    continue;
                };
                let Ok(value) = serde_json::from_str::<Value>(&payload) else {
                    continue;
                };
                if value.get("nodeId").and_then(Value::as_str) == Some(node_id.as_str()) {
                    continue;
                }
                deliver(&state, &event_stream_id, &value).await;
            }
        }
    }
}

async fn deliver(state: &AppState, event_stream_id: &str, message: &Value) {
    match message.get("kind").and_then(Value::as_str) {
        Some("record") => deliver_record(state, event_stream_id, message).await,
        Some("metadata") => deliver_metadata(state, event_stream_id, message).await,
        Some("queue-job") => deliver_queue_job(state, event_stream_id, message),
        _ => {}
    }
}

fn deliver_queue_job(state: &AppState, event_stream_id: &str, message: &Value) {
    let Some(workspace_id) = message_uuid(message, "workspaceId") else {
        return;
    };
    let Some(event) = message.get("job").and_then(QueueJobEvent::from_json) else {
        return;
    };
    state.event_streams.deliver_queue_job_from_bus(
        workspace_id,
        event_stream_id,
        message_uuid(message, "userWorkspaceId"),
        &event,
    );
}

fn message_uuid(message: &Value, field: &str) -> Option<Uuid> {
    message
        .get(field)
        .and_then(Value::as_str)
        .and_then(|value| Uuid::parse_str(value).ok())
}

fn message_actor(message: &Value) -> Option<ActorContext> {
    let user_id = message
        .get("userId")
        .and_then(Value::as_str)
        .map(str::to_string);
    let workspace_member_id = message
        .get("workspaceMemberId")
        .and_then(Value::as_str)
        .map(str::to_string);
    if user_id.is_none() && workspace_member_id.is_none() {
        return None;
    }
    let source = message
        .get("actorSource")
        .and_then(Value::as_str)
        .and_then(ActorSource::parse)
        .unwrap_or(ActorSource::Manual);
    Some(ActorContext {
        user_id,
        workspace_member_id,
        source,
        name: None,
        context: Value::Null,
    })
}

async fn deliver_record(state: &AppState, event_stream_id: &str, message: &Value) {
    let Some(workspace_id) = message_uuid(message, "workspaceId") else {
        return;
    };
    let Some(object_metadata_id) = message_uuid(message, "objectMetadataId") else {
        return;
    };
    let Some(action) = message.get("action").and_then(Value::as_str) else {
        return;
    };
    let Some(object_name_singular) = message.get("objectNameSingular").and_then(Value::as_str)
    else {
        return;
    };
    let events = message
        .get("events")
        .and_then(Value::as_array)
        .map(|events| {
            events
                .iter()
                .filter_map(|event| {
                    Some(RecordBroadcastEvent {
                        record_id: event.get("recordId")?.as_str()?.to_string(),
                        properties: event.get("properties")?.clone(),
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if events.is_empty() {
        return;
    }
    let Ok(cached) =
        crate::query::entry::workspace_cache::cached_workspace(state, workspace_id).await
    else {
        return;
    };
    let actor = message_actor(message);
    let schema = RunnerSchema::from_blueprint(
        cached.blueprint(),
        None,
        false,
        actor
            .as_ref()
            .and_then(|actor| actor.workspace_member_id.as_deref())
            .and_then(|id| Uuid::parse_str(id).ok()),
    );
    state.event_streams.deliver_record_batch_from_bus(
        workspace_id,
        event_stream_id,
        object_metadata_id,
        action,
        object_name_singular,
        &events,
        &schema,
        actor.as_ref(),
    );
}

async fn deliver_metadata(state: &AppState, event_stream_id: &str, message: &Value) {
    let Some(workspace_id) = message_uuid(message, "workspaceId") else {
        return;
    };
    let Some(metadata_name) = message.get("metadataName").and_then(Value::as_str) else {
        return;
    };
    let events = message
        .get("events")
        .and_then(Value::as_array)
        .map(|events| {
            events
                .iter()
                .filter_map(|event| {
                    Some(MetadataBroadcastEvent::new(
                        MetadataEventType::parse(event.get("type")?.as_str()?)?,
                        event.get("recordId")?.as_str()?.to_string(),
                        event.get("properties")?.clone(),
                    ))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if events.is_empty() {
        return;
    }
    let parent_views = context_entries(&message["parentViews"]);
    let parent_workflows = context_entries(&message["parentWorkflows"]);
    let morph_relation_heads = context_entries(&message["morphRelationHeads"]);
    let updated_collection_hash = message
        .get("updatedCollectionHash")
        .and_then(Value::as_str)
        .map(str::to_string);
    let acl =
        crate::events::acl::load_permission_flag_acl(&state.core_pool, workspace_id, &["VIEWS"])
            .await
            .unwrap_or_default();
    let context = MetadataBroadcastContext::workspace_wide()
        .with_parent_views(parent_views.as_ref())
        .with_parent_workflows(parent_workflows.as_ref())
        .with_morph_relation_heads(morph_relation_heads.as_ref());
    let batch = MetadataEventBatch::new(workspace_id, metadata_name, events)
        .with_context(context)
        .with_updated_collection_hash(updated_collection_hash.as_deref());
    state
        .event_streams
        .deliver_metadata_from_bus(&batch, event_stream_id, &acl);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_ids_use_the_upstream_v5_namespace() {
        assert_eq!(
            event_stream_channel_id("stream-1"),
            "3fb56d58-2b0d-53c3-ba22-c6c483f3bc9c"
        );
        assert_eq!(
            event_stream_channel_id("stream-2"),
            "8c9d166e-ce8f-56de-877b-342a8c35ca6e"
        );
        let channel = event_stream_channel(
            Uuid::parse_str("11111111-1111-1111-1111-111111111111").expect("workspace uuid"),
            "stream-1",
        );
        assert_eq!(
            channel,
            "EVENT_STREAM_CHANNEL:11111111-1111-1111-1111-111111111111:3fb56d58-2b0d-53c3-ba22-c6c483f3bc9c"
        );
        assert_ne!(
            event_stream_channel_id("stream-1"),
            event_stream_channel_id("stream-2")
        );
        assert_eq!(
            active_streams_key(
                Uuid::parse_str("11111111-1111-1111-1111-111111111111").expect("workspace uuid")
            ),
            "workspace:11111111-1111-1111-1111-111111111111:activeStreams"
        );
    }

    fn bus_auth(workspace_id: Uuid) -> crate::auth::middleware::AuthContext {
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

    fn readable_companies(object_metadata_id: Uuid) -> crate::permissions::RoleRecordsPermissions {
        let mut permissions = crate::permissions::RoleRecordsPermissions::default();
        permissions.objects.insert(
            object_metadata_id.to_string(),
            crate::permissions::ObjectRecordsPermissions {
                object_metadata_id: object_metadata_id.to_string(),
                can_read_all_records: true,
                ..Default::default()
            },
        );
        permissions
    }

    async fn active_stream_members(state: &AppState, workspace_id: Uuid) -> Vec<String> {
        let mut connection = state
            .redis
            .get_multiplexed_async_connection()
            .await
            .expect("bus lane redis");
        redis::cmd("SMEMBERS")
            .arg(active_streams_key(workspace_id))
            .query_async::<Vec<String>>(&mut connection)
            .await
            .expect("reading the active stream set")
    }

    #[tokio::test]
    async fn a_record_batch_published_on_another_node_reaches_this_nodes_stream() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL")
            .ok()
            .filter(|url| !url.trim().is_empty())
        else {
            eprintln!("skipping the cross node bus test: NUDGE_TEST_DATABASE_URL is unset");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let Some(seeded) = crate::query::runner::test_support::seeded_workspace(&url).await else {
            eprintln!("skipping the cross node bus test: the lane workspace did not seed");
            return;
        };
        let workspace_id = seeded.workspace_id;
        let subscriber = seeded.state.clone();
        let publisher = crate::state::AppState::connect(
            &crate::query::runner::test_support::test_config(url.clone()),
        )
        .await
        .expect("connecting the publishing node");

        let subscriber_node = subscriber
            .event_streams
            .fan_out()
            .expect("the subscriber node attaches a bus on connect")
            .node_id()
            .to_string();
        let publisher_node = publisher
            .event_streams
            .fan_out()
            .expect("the publisher node attaches a bus on connect")
            .node_id()
            .to_string();
        assert_ne!(
            subscriber_node, publisher_node,
            "two AppState instances are two bus nodes"
        );

        let schema = crate::query::runner::test_support::runner_schema(&seeded).await;
        let object_metadata_id = schema
            .object("company")
            .expect("company object metadata")
            .object
            .id;
        let auth = bus_auth(workspace_id);
        let event_stream_id = format!("bus-{}", Uuid::new_v4().simple());
        let mut receiver = subscriber
            .event_streams
            .open(workspace_id, event_stream_id.clone(), &auth)
            .expect("opening the subscriber node event stream");
        let signature = crate::events::record::RecordOperationSignature::parse(json!({
            "objectNameSingular": "company",
            "variables": {},
            "fields": { "id": true, "name": true },
        }))
        .expect("company record operation signature");
        assert!(
            subscriber.event_streams.add_query(
                workspace_id,
                &event_stream_id,
                &auth,
                String::from("bus-query"),
                signature,
                crate::events::record::RecordEventMask::from_records_permissions(
                    &readable_companies(object_metadata_id)
                ),
            ),
            "the subscriber node registers a readable company query"
        );
        let bus = subscribe(&subscriber, workspace_id, &event_stream_id)
            .await
            .expect("subscribing the subscriber node to the bus channel");
        assert_eq!(
            active_stream_members(&publisher, workspace_id).await,
            vec![event_stream_channel_id(&event_stream_id)],
            "the publisher node sees the subscriber stream through the shared active set"
        );

        let record_id = Uuid::new_v4().to_string();
        publisher.event_streams.publish_record_batch(
            workspace_id,
            object_metadata_id,
            "created",
            "company",
            vec![RecordBroadcastEvent {
                record_id: record_id.clone(),
                properties: json!({
                    "after": { "id": record_id, "name": "Cross node company" },
                }),
            }],
            &schema,
            None,
        );

        let frame = tokio::time::timeout(Duration::from_secs(30), receiver.recv())
            .await
            .expect("a frame published on the other node reaches this node")
            .expect("the subscriber event stream stays open");
        assert_eq!(
            frame["objectRecordEventsWithQueryIds"][0]["objectRecordEvent"]["action"].as_str(),
            Some("created")
        );
        assert_eq!(
            frame["objectRecordEventsWithQueryIds"][0]["objectRecordEvent"]["recordId"].as_str(),
            Some(record_id.as_str()),
            "the record published on the other node is the record delivered here"
        );
        assert_eq!(
            frame["objectRecordEventsWithQueryIds"][0]["queryIds"]
                .as_array()
                .expect("query ids on the crossed frame")
                .len(),
            1,
            "the crossed frame is matched to the query registered on this node"
        );

        drop(bus);
        let cleared = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                if active_stream_members(&publisher, workspace_id)
                    .await
                    .is_empty()
                {
                    return true;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
        .await
        .expect("dropping the bus subscription leaves the active set");
        assert!(
            cleared,
            "the dropped subscription is removed from the shared active set"
        );

        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_batch_published_on_this_node_does_not_echo_back_from_the_bus() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL")
            .ok()
            .filter(|url| !url.trim().is_empty())
        else {
            eprintln!("skipping the bus echo test: NUDGE_TEST_DATABASE_URL is unset");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let Some(seeded) = crate::query::runner::test_support::seeded_workspace(&url).await else {
            eprintln!("skipping the bus echo test: the lane workspace did not seed");
            return;
        };
        let workspace_id = seeded.workspace_id;
        let other = crate::state::AppState::connect(
            &crate::query::runner::test_support::test_config(url.clone()),
        )
        .await
        .expect("connecting the second node");
        let schema = crate::query::runner::test_support::runner_schema(&seeded).await;
        let object_metadata_id = schema
            .object("company")
            .expect("company object metadata")
            .object
            .id;
        let auth = bus_auth(workspace_id);
        let event_stream_id = format!("bus-echo-{}", Uuid::new_v4().simple());
        let mut receiver = seeded
            .state
            .event_streams
            .open(workspace_id, event_stream_id.clone(), &auth)
            .expect("opening the local event stream");
        let signature = crate::events::record::RecordOperationSignature::parse(json!({
            "objectNameSingular": "company",
            "variables": {},
            "fields": { "id": true, "name": true },
        }))
        .expect("company record operation signature");
        seeded.state.event_streams.add_query(
            workspace_id,
            &event_stream_id,
            &auth,
            String::from("bus-echo-query"),
            signature,
            crate::events::record::RecordEventMask::from_records_permissions(&readable_companies(
                object_metadata_id,
            )),
        );
        let _bus = subscribe(&seeded.state, workspace_id, &event_stream_id)
            .await
            .expect("subscribing the local node to the bus channel");

        let record_id = Uuid::new_v4().to_string();
        seeded.state.event_streams.publish_record_batch(
            workspace_id,
            object_metadata_id,
            "created",
            "company",
            vec![RecordBroadcastEvent {
                record_id: record_id.clone(),
                properties: json!({
                    "after": { "id": record_id, "name": "Local company" },
                }),
            }],
            &schema,
            None,
        );

        let local = receiver.recv().await.expect("local delivery");
        assert_eq!(
            local["objectRecordEventsWithQueryIds"][0]["objectRecordEvent"]["recordId"].as_str(),
            Some(record_id.as_str()),
            "the local registry still delivers its own batch"
        );
        let duplicate = tokio::time::timeout(Duration::from_secs(3), receiver.recv()).await;
        assert!(
            duplicate.is_err(),
            "the node drops the frame it published itself, got {duplicate:?}"
        );
        assert_eq!(
            active_stream_members(&other, workspace_id).await,
            vec![event_stream_channel_id(&event_stream_id)],
            "the second node reads the same active set entry"
        );

        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }

    #[tokio::test]
    async fn a_queue_job_published_on_another_node_reaches_the_owner_stream_only() {
        let Some(url) = std::env::var("NUDGE_TEST_DATABASE_URL")
            .ok()
            .filter(|url| !url.trim().is_empty())
        else {
            eprintln!("skipping the cross node queue job test: NUDGE_TEST_DATABASE_URL is unset");
            return;
        };
        let _guard = crate::query::runner::test_support::DB_TEST_LOCK
            .lock()
            .await;
        let Some(seeded) = crate::query::runner::test_support::seeded_workspace(&url).await else {
            eprintln!("skipping the cross node queue job test: the lane workspace did not seed");
            return;
        };
        let workspace_id = seeded.workspace_id;
        let subscriber = seeded.state.clone();
        let publisher = crate::state::AppState::connect(
            &crate::query::runner::test_support::test_config(url.clone()),
        )
        .await
        .expect("connecting the publishing node");
        let owner = Uuid::new_v4();
        let mut owner_auth = bus_auth(workspace_id);
        owner_auth.user_workspace_id = Some(owner);
        let mut stranger_auth = bus_auth(workspace_id);
        stranger_auth.user_workspace_id = Some(Uuid::new_v4());
        let owner_id = format!("bus-job-{}", Uuid::new_v4().simple());
        let stranger_id = format!("bus-job-{}", Uuid::new_v4().simple());
        let mut owner_stream = subscriber
            .event_streams
            .open(workspace_id, owner_id.clone(), &owner_auth)
            .expect("opening the owner stream");
        let mut stranger_stream = subscriber
            .event_streams
            .open(workspace_id, stranger_id.clone(), &stranger_auth)
            .expect("opening the stranger stream");
        let owner_bus = subscribe(&subscriber, workspace_id, &owner_id)
            .await
            .expect("subscribing the owner stream to the bus");
        let stranger_bus = subscribe(&subscriber, workspace_id, &stranger_id)
            .await
            .expect("subscribing the stranger stream to the bus");
        let job = QueueJobEvent {
            job_id: Uuid::new_v4().to_string(),
            state: crate::events::payload::QueueJobState::Completed,
            attempts_made: 2,
            failed_reason: None,
            progress: Some(100),
            enqueued_at: 1_700_000_000_000,
            started_at: Some(1_700_000_001_000),
            finished_at: Some(1_700_000_002_000),
        };

        publisher
            .event_streams
            .publish_queue_job(workspace_id, Some(owner), &job);

        let frame = tokio::time::timeout(Duration::from_secs(30), owner_stream.recv())
            .await
            .expect("a job transitioned on the other node reaches the owner stream")
            .expect("the owner event stream stays open");
        assert_eq!(frame["eventStreamId"].as_str(), Some(owner_id.as_str()));
        assert_eq!(
            frame["queueJobEvents"][0]["jobId"].as_str(),
            Some(job.job_id.as_str()),
            "the crossed frame carries the job published on the other node"
        );
        assert_eq!(
            frame["queueJobEvents"][0]["state"].as_str(),
            Some("COMPLETED")
        );
        assert_eq!(frame["queueJobEvents"][0]["attemptsMade"].as_i64(), Some(2));
        assert_eq!(frame["queueJobEvents"][0]["progress"].as_i64(), Some(100));
        assert_eq!(
            frame["objectRecordEventsWithQueryIds"].as_array(),
            Some(&Vec::new())
        );
        assert_eq!(frame["metadataEvents"].as_array(), Some(&Vec::new()));
        assert!(
            tokio::time::timeout(Duration::from_secs(3), stranger_stream.recv())
                .await
                .is_err(),
            "a user scoped job does not reach another user's stream on the other node"
        );

        drop(owner_bus);
        drop(stranger_bus);
        crate::query::runner::test_support::drop_workspace(&seeded).await;
    }
}
