use std::sync::OnceLock;

use serde_json::json;
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::PgPool;
use tokio::sync::watch;
use uuid::Uuid;

use crate::events::gate::MetadataEventType;
use crate::query::runner::actors::ActorSource;
use crate::query::runner::ActorContext;

pub const CREATED: &str = "created";
pub const UPDATED: &str = "updated";
pub const DELETED: &str = "deleted";
pub const DESTROYED: &str = "destroyed";
pub const RESTORED: &str = "restored";
pub const UPSERTED: &str = "upserted";

pub const DATABASE_EVENT_ACTIONS: [&str; 6] =
    [CREATED, UPDATED, DELETED, DESTROYED, RESTORED, UPSERTED];

pub const STATUS_PENDING: &str = "PENDING";
pub const STATUS_DISPATCHED: &str = "DISPATCHED";

pub const RELAY_GRACE_SECONDS: i32 = 5;
pub const RELAY_LEASE_SECONDS: i32 = 30;
pub const RELAY_RETENTION_SECONDS: i32 = 3_600;
pub const RELAY_BATCH_LIMIT: i64 = 256;
pub const RELAY_TICK_MS: u64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MutationKind {
    Create,
    Update,
    SoftDelete,
    Delete,
    Restore,
}

pub fn mutation_actions(kind: MutationKind) -> &'static [&'static str] {
    match kind {
        MutationKind::Create => &[CREATED, UPSERTED],
        MutationKind::Update => &[UPDATED],
        MutationKind::SoftDelete => &[DELETED],
        MutationKind::Delete => &[DESTROYED],
        MutationKind::Restore => &[RESTORED],
    }
}

pub fn compute_event_name(object_name_singular: &str, action: &str) -> Option<String> {
    if object_name_singular.is_empty() || !DATABASE_EVENT_ACTIONS.contains(&action) {
        return None;
    }
    Some(format!("{object_name_singular}.{action}"))
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutboxEventBatch {
    pub action: String,
    pub events: Vec<Value>,
    pub object_name_singular: Option<String>,
    pub object_metadata_id: Option<Uuid>,
    pub metadata_name: Option<String>,
    pub updated_collection_hash: Option<String>,
}

impl OutboxEventBatch {
    pub fn record(
        action: &str,
        object_name_singular: &str,
        object_metadata_id: Uuid,
        events: Vec<Value>,
    ) -> Self {
        Self {
            action: action.to_string(),
            events,
            object_name_singular: Some(object_name_singular.to_string()),
            object_metadata_id: Some(object_metadata_id),
            metadata_name: None,
            updated_collection_hash: None,
        }
    }

    pub fn metadata(
        metadata_name: &str,
        event_type: MetadataEventType,
        events: Vec<Value>,
        updated_collection_hash: Option<String>,
    ) -> Self {
        Self {
            action: event_type.as_str().to_string(),
            events,
            object_name_singular: None,
            object_metadata_id: None,
            metadata_name: Some(metadata_name.to_string()),
            updated_collection_hash,
        }
    }

    pub fn event_name(&self) -> Option<String> {
        match (&self.metadata_name, &self.object_name_singular) {
            (Some(metadata_name), _) => MetadataEventType::parse(&self.action).map(|event_type| {
                crate::events::gate::compute_metadata_event_name(metadata_name, event_type)
            }),
            (None, Some(object_name_singular)) => {
                compute_event_name(object_name_singular, &self.action)
            }
            (None, None) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OutboxBatch {
    pub batch_id: Uuid,
    pub workspace_id: Uuid,
    pub actor: Option<ActorContext>,
    pub batches: Vec<OutboxEventBatch>,
}

impl OutboxBatch {
    pub fn new(
        workspace_id: Uuid,
        actor: Option<&ActorContext>,
        batches: Vec<OutboxEventBatch>,
    ) -> Self {
        Self {
            batch_id: Uuid::new_v4(),
            workspace_id,
            actor: actor.cloned(),
            batches,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.delivery_batches().is_empty()
    }

    pub fn delivery_batches(&self) -> Vec<&OutboxEventBatch> {
        self.batches
            .iter()
            .filter(|batch| !batch.events.is_empty() && batch.event_name().is_some())
            .collect()
    }
}

fn actor_uuids(actor: Option<&ActorContext>) -> (Option<Uuid>, Option<Uuid>) {
    let Some(actor) = actor else {
        return (None, None);
    };
    if actor.source == ActorSource::ApiKey {
        return (None, None);
    }
    (
        actor
            .user_id
            .as_deref()
            .and_then(|id| Uuid::parse_str(id).ok()),
        actor
            .workspace_member_id
            .as_deref()
            .and_then(|id| Uuid::parse_str(id).ok()),
    )
}

pub async fn insert(
    connection: &mut PgConnection,
    batch: &OutboxBatch,
) -> Result<usize, sqlx::Error> {
    let mut inserted = 0_usize;
    let (user_id, workspace_member_id) = actor_uuids(batch.actor.as_ref());
    let actor_source = batch.actor.as_ref().map(|actor| actor.source.as_str());
    for item in batch.delivery_batches() {
        let event_name = item
            .event_name()
            .expect("delivery batches carry a resolvable event name");
        let payload = json!({
            "events": item.events,
            "updatedCollectionHash": item.updated_collection_hash,
        });
        let result = sqlx::query(
            "INSERT INTO core.\"databaseEvent\" \
             (id, \"workspaceId\", \"batchId\", \"eventName\", \"metadataName\", \"objectNameSingular\", \
              \"objectMetadataId\", action, \"userId\", \"workspaceMemberId\", \"actorSource\", payload, status) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12::jsonb, 'PENDING')",
        )
        .bind(Uuid::new_v4())
        .bind(batch.workspace_id)
        .bind(batch.batch_id)
        .bind(&event_name)
        .bind(item.metadata_name.as_deref())
        .bind(item.object_name_singular.as_deref())
        .bind(item.object_metadata_id)
        .bind(&item.action)
        .bind(user_id)
        .bind(workspace_member_id)
        .bind(actor_source)
        .bind(payload.to_string())
        .execute(&mut *connection)
        .await?;
        inserted += result.rows_affected() as usize;
    }
    Ok(inserted)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingEvent {
    pub id: Uuid,
    pub workspace_id: Uuid,
    pub event_name: String,
    pub action: String,
    pub object_name_singular: Option<String>,
    pub object_metadata_id: Option<Uuid>,
    pub metadata_name: Option<String>,
    pub actor: Option<ActorContext>,
    pub events: Vec<Value>,
    pub updated_collection_hash: Option<String>,
}

impl PendingEvent {
    pub fn is_metadata(&self) -> bool {
        self.metadata_name.is_some()
    }
}

#[derive(Debug, sqlx::FromRow)]
struct PendingEventRow {
    id: Uuid,
    workspace_id: Uuid,
    event_name: String,
    action: String,
    object_name_singular: Option<String>,
    object_metadata_id: Option<Uuid>,
    metadata_name: Option<String>,
    user_id: Option<Uuid>,
    workspace_member_id: Option<Uuid>,
    actor_source: Option<String>,
    payload: Value,
}

fn row_actor(row: &PendingEventRow) -> Option<ActorContext> {
    if row.user_id.is_none() && row.workspace_member_id.is_none() {
        return None;
    }
    let source = match row.actor_source.as_deref() {
        Some("MANUAL") => ActorSource::Manual,
        Some("API") => ActorSource::ApiKey,
        Some("APPLICATION") => ActorSource::Application,
        Some("AGENT") => ActorSource::Agent,
        _ => ActorSource::Manual,
    };
    Some(ActorContext {
        user_id: row.user_id.map(|id| id.to_string()),
        workspace_member_id: row.workspace_member_id.map(|id| id.to_string()),
        source,
        name: None,
        context: Value::Object(serde_json::Map::new()),
    })
}

impl PendingEventRow {
    fn into_pending(self) -> PendingEvent {
        let events = self
            .payload
            .get("events")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let updated_collection_hash = self
            .payload
            .get("updatedCollectionHash")
            .and_then(Value::as_str)
            .map(str::to_string);
        PendingEvent {
            actor: row_actor(&self),
            id: self.id,
            workspace_id: self.workspace_id,
            event_name: self.event_name,
            action: self.action,
            object_name_singular: self.object_name_singular,
            object_metadata_id: self.object_metadata_id,
            metadata_name: self.metadata_name,
            events,
            updated_collection_hash,
        }
    }
}

pub fn metadata_batches_from_actions(
    actions: &[crate::metadata::actions::UniversalAction],
) -> Vec<OutboxEventBatch> {
    let mut groups: Vec<(String, MetadataEventType, Vec<Value>)> = Vec::new();
    for action in actions {
        let metadata_name = action.metadata_name().as_str().to_string();
        let (event_type, properties) = match action {
            crate::metadata::actions::UniversalAction::Create(create) => {
                let after = create
                    .flat_entity
                    .as_ref()
                    .and_then(|entity| entity.to_value().ok())
                    .unwrap_or_else(|| json!({ "id": create.id }));
                (MetadataEventType::Created, json!({ "after": after }))
            }
            crate::metadata::actions::UniversalAction::Update(update) => {
                let after = update
                    .flat_entity
                    .as_ref()
                    .and_then(|entity| entity.to_value().ok())
                    .unwrap_or_else(|| update.update.clone());
                let diff = update.diff.clone().unwrap_or_else(|| json!({}));
                let updated_fields = diff
                    .as_object()
                    .map(|diff| diff.keys().cloned().collect::<Vec<_>>())
                    .unwrap_or_else(|| {
                        after
                            .as_object()
                            .map(|after| {
                                after
                                    .keys()
                                    .filter(|key| key.as_str() != "id")
                                    .cloned()
                                    .collect::<Vec<_>>()
                            })
                            .unwrap_or_default()
                    });
                (
                    MetadataEventType::Updated,
                    json!({
                        "after": after,
                        "before": {},
                        "updatedFields": updated_fields,
                        "diff": diff,
                    }),
                )
            }
            crate::metadata::actions::UniversalAction::Delete(delete) => {
                let before = delete
                    .flat_entity
                    .as_ref()
                    .and_then(|entity| entity.to_value().ok())
                    .unwrap_or_else(
                        || json!({ "universalIdentifier": delete.universal_identifier }),
                    );
                (MetadataEventType::Deleted, json!({ "before": before }))
            }
        };
        let record_id = properties
            .get(if matches!(event_type, MetadataEventType::Deleted) {
                "before"
            } else {
                "after"
            })
            .and_then(|image| image.get("id"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| action.universal_identifier().map(str::to_string));
        let Some(record_id) = record_id else {
            continue;
        };
        let event = json!({
            "metadataName": metadata_name,
            "recordId": record_id,
            "type": event_type.as_str(),
            "properties": properties,
        });
        match groups
            .iter_mut()
            .find(|(name, kind, _)| *name == metadata_name && *kind == event_type)
        {
            Some((_, _, events)) => events.push(event),
            None => groups.push((metadata_name, event_type, vec![event])),
        }
    }
    groups
        .into_iter()
        .map(|(metadata_name, event_type, events)| {
            OutboxEventBatch::metadata(&metadata_name, event_type, events, None)
        })
        .collect()
}

pub async fn claim(
    pool: &PgPool,
    limit: i64,
    lease_seconds: i32,
) -> Result<Vec<PendingEvent>, sqlx::Error> {
    let rows = sqlx::query_as::<_, PendingEventRow>(
        "WITH picked AS ( \
           SELECT id FROM core.\"databaseEvent\" \
           WHERE status = 'PENDING' AND \"availableAt\" <= now() \
           ORDER BY \"createdAt\" LIMIT $1 \
           FOR UPDATE SKIP LOCKED \
         ) \
         UPDATE core.\"databaseEvent\" AS e \
         SET attempts = e.attempts + 1, \"availableAt\" = now() + make_interval(secs => $2) \
         FROM picked WHERE e.id = picked.id \
         RETURNING e.id, e.\"workspaceId\" AS workspace_id, e.\"eventName\" AS event_name, \
                   e.action, e.\"objectNameSingular\" AS object_name_singular, \
                   e.\"objectMetadataId\" AS object_metadata_id, e.\"metadataName\" AS metadata_name, \
                   e.\"userId\" AS user_id, e.\"workspaceMemberId\" AS workspace_member_id, \
                   e.\"actorSource\" AS actor_source, e.payload",
    )
    .bind(limit)
    .bind(lease_seconds)
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(PendingEventRow::into_pending)
        .collect())
}

pub async fn mark_dispatched(pool: &PgPool, ids: &[Uuid]) -> Result<u64, sqlx::Error> {
    if ids.is_empty() {
        return Ok(0);
    }
    let result = sqlx::query(
        "UPDATE core.\"databaseEvent\" SET status = 'DISPATCHED', \"dispatchedAt\" = now() \
         WHERE id = ANY($1)",
    )
    .bind(ids)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub async fn mark_batch_dispatched(pool: &PgPool, batch_id: Uuid) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE core.\"databaseEvent\" SET status = 'DISPATCHED', \"dispatchedAt\" = now() \
         WHERE \"batchId\" = $1 AND status = 'PENDING'",
    )
    .bind(batch_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub async fn purge(pool: &PgPool, retention_seconds: i32) -> Result<u64, sqlx::Error> {
    let result = sqlx::query(
        "DELETE FROM core.\"databaseEvent\" \
         WHERE status = 'DISPATCHED' AND \"dispatchedAt\" < now() - make_interval(secs => $1)",
    )
    .bind(retention_seconds)
    .execute(pool)
    .await?;
    Ok(result.rows_affected())
}

pub async fn count_pending(pool: &PgPool, workspace_id: Option<Uuid>) -> Result<i64, sqlx::Error> {
    let count = match workspace_id {
        Some(workspace_id) => {
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*)::bigint FROM core.\"databaseEvent\" \
             WHERE status = 'PENDING' AND \"workspaceId\" = $1",
            )
            .bind(workspace_id)
            .fetch_one(pool)
            .await?
        }
        None => {
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*)::bigint FROM core.\"databaseEvent\" WHERE status = 'PENDING'",
            )
            .fetch_one(pool)
            .await?
        }
    };
    Ok(count)
}

pub fn record_event_value(record_id: &str, properties: Value) -> Value {
    json!({ "recordId": record_id, "properties": properties })
}

pub fn record_batches(
    kind: MutationKind,
    object_name_singular: &str,
    object_metadata_id: Uuid,
    snapshots: &[Value],
) -> Vec<OutboxEventBatch> {
    mutation_actions(kind)
        .iter()
        .filter_map(|action| {
            let events = snapshots
                .iter()
                .filter_map(|snapshot| {
                    let record_id = snapshot.get("recordId").and_then(Value::as_str)?;
                    let properties = properties_for_action(action, snapshot)?;
                    Some(record_event_value(record_id, properties))
                })
                .collect::<Vec<_>>();
            if events.is_empty() {
                return None;
            }
            Some(OutboxEventBatch::record(
                action,
                object_name_singular,
                object_metadata_id,
                events,
            ))
        })
        .collect()
}

fn properties_for_action(action: &str, snapshot: &Value) -> Option<Value> {
    let before = snapshot
        .get("before")
        .filter(|value| !value.is_null())
        .cloned();
    let after = snapshot
        .get("after")
        .filter(|value| !value.is_null())
        .cloned();
    match action {
        CREATED => after.map(|after| json!({ "after": after })),
        DESTROYED => before.map(|before| json!({ "before": before })),
        UPSERTED => match (before, after) {
            (Some(before), Some(after)) => {
                crate::events::record::record_mutation_properties(&before, Some(&after))
            }
            (None, Some(after)) => {
                crate::events::record::record_mutation_properties(&json!({}), Some(&after))
                    .map(|properties| {
                        let mut properties = properties.as_object().cloned().unwrap_or_default();
                        properties.remove("before");
                        Value::Object(properties)
                    })
                    .or_else(|| Some(json!({ "after": after })))
            }
            (Some(before), None) => Some(json!({ "before": before, "after": Value::Null })),
            (None, None) => None,
        },
        UPDATED | DELETED | RESTORED => {
            let left = before.unwrap_or(Value::Null);
            match after {
                Some(after) if !left.is_null() => {
                    crate::events::record::record_mutation_properties(&left, Some(&after))
                }
                _ => (!left.is_null()).then(|| json!({ "before": left })),
            }
        }
        _ => None,
    }
}

pub fn record_broadcast_events(events: &[Value]) -> Vec<crate::events::RecordBroadcastEvent> {
    events
        .iter()
        .filter_map(|event| {
            Some(crate::events::RecordBroadcastEvent {
                record_id: event.get("recordId")?.as_str()?.to_string(),
                properties: event.get("properties")?.clone(),
            })
        })
        .collect()
}

pub async fn deliver(state: &crate::state::AppState, event: &PendingEvent) -> bool {
    if event.is_metadata() {
        return deliver_metadata(state, event).await;
    }
    let Some(object_name_singular) = event.object_name_singular.as_deref() else {
        return true;
    };
    let Some(object_metadata_id) = event.object_metadata_id else {
        return true;
    };
    let Ok(cached) =
        crate::query::entry::workspace_cache::cached_workspace(state, event.workspace_id).await
    else {
        return false;
    };
    let schema = crate::query::runner::RunnerSchema::from_blueprint(
        cached.blueprint(),
        None,
        false,
        event
            .actor
            .as_ref()
            .and_then(|actor| actor.workspace_member_id.as_deref())
            .and_then(|id| Uuid::parse_str(id).ok()),
    );
    let events = record_broadcast_events(&event.events);
    if events.is_empty() {
        return true;
    }
    state.event_streams.publish_record_batch(
        event.workspace_id,
        object_metadata_id,
        &event.action,
        object_name_singular,
        events,
        &schema,
        event.actor.as_ref(),
    );
    true
}

async fn deliver_metadata(state: &crate::state::AppState, event: &PendingEvent) -> bool {
    let Some(metadata_name) = event.metadata_name.as_deref() else {
        return true;
    };
    let Some(event_type) = MetadataEventType::parse(&event.action) else {
        return true;
    };
    let events = event
        .events
        .iter()
        .filter_map(|value| {
            Some(crate::events::gate::MetadataBroadcastEvent {
                event_type,
                record_id: value.get("recordId")?.as_str()?.to_string(),
                properties: value.get("properties")?.clone(),
            })
        })
        .collect::<Vec<_>>();
    if events.is_empty() {
        return true;
    }
    let acl = crate::events::acl::load_permission_flag_acl(
        &state.core_pool,
        event.workspace_id,
        &["VIEWS"],
    )
    .await
    .unwrap_or_default();
    let batch =
        crate::events::registry::MetadataEventBatch::new(event.workspace_id, metadata_name, events)
            .with_updated_collection_hash(event.updated_collection_hash.as_deref());
    state.event_streams.publish_metadata(&batch, &acl);
    true
}

pub async fn tick(state: &crate::state::AppState) -> Result<usize, sqlx::Error> {
    let pending = claim(&state.core_pool, RELAY_BATCH_LIMIT, RELAY_LEASE_SECONDS).await?;
    let mut delivered = Vec::with_capacity(pending.len());
    for event in &pending {
        if deliver(state, event).await {
            delivered.push(event.id);
        }
    }
    mark_dispatched(&state.core_pool, &delivered).await?;
    Ok(delivered.len())
}

struct RelayHandle {
    shutdown: watch::Sender<bool>,
    finished: std::sync::Mutex<Option<tokio::task::JoinHandle<()>>>,
}

static RELAY: OnceLock<RelayHandle> = OnceLock::new();

pub fn is_installed() -> bool {
    RELAY.get().is_some()
}

pub fn install_relay(state: crate::state::AppState) {
    if tokio::runtime::Handle::try_current().is_err() || RELAY.get().is_some() {
        return;
    }
    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
    let handle = tokio::spawn(async move {
        let mut ticks = 0_u64;
        loop {
            if *shutdown_rx.borrow_and_update() {
                break;
            }
            if let Err(error) = tick(&state).await {
                tracing::warn!(error = %error, "event outbox relay tick failed");
            }
            ticks += 1;
            if ticks.is_multiple_of(PURGE_EVERY_TICKS) {
                if let Err(error) = purge(&state.core_pool, RELAY_RETENTION_SECONDS).await {
                    tracing::warn!(error = %error, "event outbox purge failed");
                }
            }
            tokio::select! {
                _ = tokio::time::sleep(std::time::Duration::from_millis(RELAY_TICK_MS)) => {}
                changed = shutdown_rx.changed() => {
                    if changed.is_err() || *shutdown_rx.borrow_and_update() {
                        break;
                    }
                }
            }
        }
    });
    let _ = RELAY.set(RelayHandle {
        shutdown: shutdown_tx,
        finished: std::sync::Mutex::new(Some(handle)),
    });
}

pub const PURGE_EVERY_TICKS: u64 = 300;

pub async fn shutdown_relay() {
    let Some(handle) = RELAY.get() else {
        return;
    };
    let _ = handle.shutdown.send(true);
    let joined = handle
        .finished
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some(joined) = joined {
        let _ = tokio::time::timeout(std::time::Duration::from_secs(5), joined).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_match_the_upstream_object_dot_action_shape() {
        let objects = [
            "person",
            "company",
            "workspaceMember",
            "timelineActivity",
            "task",
            "note",
        ];
        let expected = [
            "created",
            "updated",
            "deleted",
            "destroyed",
            "restored",
            "upserted",
        ];
        for object in objects {
            for action in expected {
                assert_eq!(
                    compute_event_name(object, action).as_deref(),
                    Some(format!("{object}.{action}").as_str())
                );
            }
        }
    }

    #[test]
    fn event_names_reject_actions_outside_the_database_event_enum() {
        assert_eq!(compute_event_name("person", "hardDeleted"), None);
        assert_eq!(compute_event_name("person", "CREATED"), None);
        assert_eq!(compute_event_name("person", ""), None);
        assert_eq!(compute_event_name("", "created"), None);
    }

    #[test]
    fn mutation_kinds_raise_the_actions_the_port_delivers() {
        assert_eq!(mutation_actions(MutationKind::Create), [CREATED, UPSERTED]);
        assert_eq!(mutation_actions(MutationKind::Update), [UPDATED]);
        assert!(
            !mutation_actions(MutationKind::Update).contains(&UPSERTED),
            "upstream maps update to UPDATED+UPSERTED in workspace-repository.ts:99-107, but its
             webhook listener registers UPSERTED separately in entity-events-to-db.listener.ts:83,
             so the port keeps upserted on the create path only until a two-sided capture settles it"
        );
        assert_eq!(mutation_actions(MutationKind::SoftDelete), [DELETED]);
        assert_eq!(mutation_actions(MutationKind::Delete), [DESTROYED]);
        assert_eq!(mutation_actions(MutationKind::Restore), [RESTORED]);
    }

    #[test]
    fn record_batches_carry_only_the_images_each_action_needs() {
        let snapshots = vec![json!({
            "recordId": "11111111-1111-1111-1111-111111111111",
            "before": { "id": "11111111-1111-1111-1111-111111111111", "name": "Ada" },
            "after": { "id": "11111111-1111-1111-1111-111111111111", "name": "Grace" },
        })];
        let object_id = Uuid::parse_str("22222222-2222-2222-2222-222222222222").expect("uuid");
        let batches = record_batches(MutationKind::Update, "person", object_id, &snapshots);
        let actions = batches
            .iter()
            .map(|batch| batch.action.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            actions,
            [UPDATED],
            "the update path keeps the event names the entry layer delivers"
        );
        let updated = &batches[0].events[0]["properties"];
        assert_eq!(updated["before"]["name"], json!("Ada"));
        assert_eq!(updated["after"]["name"], json!("Grace"));
        assert_eq!(updated["updatedFields"], json!(["name"]));
        assert_eq!(updated["diff"]["name"]["before"], json!("Ada"));
        assert_eq!(batches[0].event_name().as_deref(), Some("person.updated"));
        assert_eq!(
            batches.len(),
            1,
            "no person.upserted row is stored for an update: upstream maps update to              UPDATED+UPSERTED in workspace-repository.ts:99-107 but registers the UPSERTED              consumer separately in entity-events-to-db.listener.ts:83, and the port bundles              webhook, workflow and stream delivery into one call"
        );
    }

    #[test]
    fn destroy_batches_keep_the_before_image_only() {
        let snapshots = vec![json!({
            "recordId": "33333333-3333-3333-3333-333333333333",
            "before": { "id": "33333333-3333-3333-3333-333333333333", "name": "Lost" },
            "after": null,
        })];
        let object_id = Uuid::parse_str("44444444-4444-4444-4444-444444444444").expect("uuid");
        let batches = record_batches(MutationKind::Delete, "person", object_id, &snapshots);
        assert_eq!(batches.len(), 1);
        assert_eq!(batches[0].action, DESTROYED);
        assert_eq!(batches[0].event_name().as_deref(), Some("person.destroyed"));
        let properties = &batches[0].events[0]["properties"];
        assert_eq!(properties["before"]["name"], json!("Lost"));
        assert!(properties.get("after").is_none());
        assert!(properties.get("diff").is_none());
    }

    #[test]
    fn metadata_batches_use_the_dotted_metadata_event_name() {
        let batch = OutboxEventBatch::metadata(
            "fieldMetadata",
            MetadataEventType::Updated,
            vec![record_event_value(
                "55555555-5555-5555-5555-555555555555",
                json!({}),
            )],
            Some("hash-1".to_string()),
        );
        assert_eq!(
            batch.event_name().as_deref(),
            Some("metadata.fieldMetadata.updated")
        );
    }

    #[test]
    fn delivery_batches_drop_empty_and_unnamed_entries() {
        let object_id = Uuid::parse_str("66666666-6666-6666-6666-666666666666").expect("uuid");
        let batch = OutboxBatch::new(
            Uuid::new_v4(),
            None,
            vec![
                OutboxEventBatch::record(CREATED, "person", object_id, Vec::new()),
                OutboxEventBatch::record("archived", "person", object_id, vec![json!({})]),
                OutboxEventBatch::record(CREATED, "person", object_id, vec![json!({})]),
            ],
        );
        assert_eq!(batch.delivery_batches().len(), 1);
    }

    #[test]
    fn metadata_migration_actions_group_into_the_dotted_upstream_event_names() {
        use crate::metadata::actions::MetadataName;
        use crate::metadata::actions::UniversalAction;
        use crate::metadata::actions::UniversalCreateAction;
        use crate::metadata::actions::UniversalDeleteAction;
        use crate::metadata::actions::UniversalFlatEntity;
        use crate::metadata::actions::UniversalUpdateAction;
        let view_id = "11111111-1111-1111-1111-111111111111";
        let other = |entity: Value| UniversalFlatEntity::Other {
            metadata_name: MetadataName::View,
            entity,
        };
        let actions = vec![
            UniversalAction::Create(UniversalCreateAction {
                metadata_name: MetadataName::View,
                flat_entity: Some(other(json!({ "id": view_id, "name": "Pipeline" }))),
                id: Some(view_id.to_string()),
                universal_flat_field_metadatas: Vec::new(),
                field_id_by_universal_identifier: None,
                related_universal_flat_field_metadata: None,
                related_field_id: None,
                column_plan: None,
            }),
            UniversalAction::Create(UniversalCreateAction {
                metadata_name: MetadataName::View,
                flat_entity: Some(other(
                    json!({ "id": "22222222-2222-2222-2222-222222222222", "name": "Board" }),
                )),
                id: None,
                universal_flat_field_metadatas: Vec::new(),
                field_id_by_universal_identifier: None,
                related_universal_flat_field_metadata: None,
                related_field_id: None,
                column_plan: None,
            }),
            UniversalAction::Update(UniversalUpdateAction {
                metadata_name: MetadataName::View,
                universal_identifier: String::from("view:pipeline"),
                update: json!({ "name": "Renamed" }),
                flat_entity: Some(other(json!({ "id": view_id, "name": "Renamed" }))),
                diff: Some(json!({ "name": { "before": "Pipeline", "after": "Renamed" } })),
                rebuild_search_vector: None,
                updated_universal_flat_index: None,
            }),
            UniversalAction::Delete(UniversalDeleteAction {
                metadata_name: MetadataName::View,
                universal_identifier: String::from("view:board"),
                flat_entity: Some(other(
                    json!({ "id": "22222222-2222-2222-2222-222222222222" }),
                )),
            }),
        ];
        let batches = metadata_batches_from_actions(&actions);
        let names = batches
            .iter()
            .map(|batch| batch.event_name())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            vec![
                Some(String::from("metadata.view.created")),
                Some(String::from("metadata.view.updated")),
                Some(String::from("metadata.view.deleted")),
            ],
            "the two creates for one metadata name share a single batch, like the upstream grouping"
        );
        assert_eq!(batches[0].events.len(), 2);
        assert_eq!(batches[0].events[0]["recordId"], view_id);
        assert_eq!(batches[0].events[0]["metadataName"], "view");
        assert_eq!(batches[0].events[0]["type"], "created");
        assert_eq!(
            batches[0].events[0]["properties"]["after"]["name"],
            "Pipeline"
        );
        assert_eq!(
            batches[1].events[0]["properties"]["updatedFields"],
            json!(["name"])
        );
        assert_eq!(
            batches[1].events[0]["properties"]["diff"]["name"]["before"],
            "Pipeline"
        );
        assert_eq!(
            batches[2].events[0]["properties"]["before"]["id"],
            "22222222-2222-2222-2222-222222222222"
        );
        assert!(
            batches[2].events[0]["properties"].get("after").is_none(),
            "a delete carries only the before image"
        );
        let names = batches
            .iter()
            .map(|batch| (batch.metadata_name.clone(), batch.action.clone()))
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            vec![
                (Some(String::from("view")), String::from(CREATED)),
                (Some(String::from("view")), String::from(UPDATED)),
                (Some(String::from("view")), String::from(DELETED)),
            ],
            "the relay reads a metadata batch back through the same action verbs it stores"
        );
    }

    async fn lane_database() -> Option<sqlx::PgPool> {
        let Ok(url) = std::env::var("NUDGE_TEST_DATABASE_URL") else {
            eprintln!("skipping the outbox database tests: NUDGE_TEST_DATABASE_URL is unset");
            return None;
        };
        if url.trim().is_empty() {
            return None;
        }
        let pool = sqlx::PgPool::connect(&url)
            .await
            .expect("connecting the lane database");
        crate::workspace_migrations::ddl::test_support::migrate_core(&url)
            .await
            .expect("applying the core migrations, including the outbox table");
        Some(pool)
    }

    fn lane_batch(workspace_id: Uuid, object_metadata_id: Uuid, record_id: &str) -> OutboxBatch {
        let events = vec![json!({
            "recordId": record_id,
            "properties": {
                "after": { "id": record_id, "name": { "firstName": "Ada", "lastName": "Lovelace" } },
                "updatedFields": ["name"],
                "diff": {},
            },
        })];
        OutboxBatch::new(
            workspace_id,
            None,
            vec![
                OutboxEventBatch::record(CREATED, "company", object_metadata_id, events.clone()),
                OutboxEventBatch::record(UPSERTED, "company", object_metadata_id, events),
            ],
        )
    }

    async fn lane_row_count(pool: &sqlx::PgPool, batch_id: Uuid) -> i64 {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*)::bigint FROM core.\"databaseEvent\" WHERE \"batchId\" = $1",
        )
        .bind(batch_id)
        .fetch_one(pool)
        .await
        .expect("counting the outbox rows")
    }

    struct LaneSchema;

    impl crate::query::filter::SnapshotFilterSchema for LaneSchema {
        fn snapshot_filter_key(
            &self,
            _object_name: &str,
            _key: &str,
        ) -> Option<crate::query::filter::SnapshotFilterKey> {
            None
        }

        fn event_property_names(
            &self,
            _field_metadata_ids: &std::collections::HashSet<Uuid>,
        ) -> Vec<String> {
            Vec::new()
        }

        fn row_level_predicate_field(
            &self,
            _object_metadata_id: Uuid,
            _field_metadata_id: Uuid,
        ) -> Option<crate::query::filter::SnapshotCompositeSubField> {
            None
        }
    }

    #[tokio::test]
    async fn outbox_rows_commit_atomically_with_the_mutation_transaction() {
        let Some(pool) = lane_database().await else {
            return;
        };
        let workspace_id = Uuid::new_v4();
        let object_metadata_id = Uuid::new_v4();
        let record_id = Uuid::new_v4().to_string();

        let rolled_back = lane_batch(workspace_id, object_metadata_id, &record_id);
        let mut transaction = pool.begin().await.expect("begin");
        let inserted = insert(&mut transaction, &rolled_back)
            .await
            .expect("inserting on the transaction connection");
        assert_eq!(inserted, 2, "one row per upstream event name");
        let inside_transaction = sqlx::query_scalar::<_, i64>(
            "SELECT count(*)::bigint FROM core.\"databaseEvent\" WHERE \"batchId\" = $1",
        )
        .bind(rolled_back.batch_id)
        .fetch_one(&mut *transaction)
        .await
        .expect("counting inside the transaction");
        assert_eq!(
            inside_transaction, 2,
            "the event rows are written on the mutation transaction itself"
        );
        transaction.rollback().await.expect("rollback");
        assert_eq!(
            lane_row_count(&pool, rolled_back.batch_id).await,
            0,
            "a mutation that does not commit must leave no event rows behind"
        );

        let committed = lane_batch(workspace_id, object_metadata_id, &record_id);
        let mut transaction = pool.begin().await.expect("begin");
        insert(&mut transaction, &committed)
            .await
            .expect("inserting on the transaction connection");
        assert_eq!(
            lane_row_count(&pool, committed.batch_id).await,
            0,
            "the relay cannot read rows before the mutation commits"
        );
        transaction.commit().await.expect("commit");
        assert_eq!(
            lane_row_count(&pool, committed.batch_id).await,
            2,
            "the commit publishes the event rows to the relay"
        );
        assert_eq!(
            count_pending(&pool, Some(workspace_id))
                .await
                .expect("counting pending rows"),
            2
        );
        assert_eq!(
            mark_batch_dispatched(&pool, committed.batch_id)
                .await
                .expect("marking the batch dispatched"),
            2
        );
        assert_eq!(
            count_pending(&pool, Some(workspace_id))
                .await
                .expect("counting pending rows"),
            0,
            "a delivered batch stops being re-claimable"
        );
        sqlx::query("DELETE FROM core.\"databaseEvent\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&pool)
            .await
            .expect("cleaning the lane rows");
    }

    #[tokio::test]
    async fn outbox_rows_reach_a_subscriber_as_record_event_frames() {
        let Some(pool) = lane_database().await else {
            return;
        };
        let workspace_id = Uuid::new_v4();
        let object_metadata_id = Uuid::new_v4();
        let record_id = Uuid::new_v4().to_string();
        let batch = lane_batch(workspace_id, object_metadata_id, &record_id);

        let mut connection = pool.acquire().await.expect("connection");
        insert(&mut connection, &batch)
            .await
            .expect("inserting the committed create batch");
        drop(connection);

        let pending = claim(&pool, 1_000, RELAY_LEASE_SECONDS)
            .await
            .expect("claiming pending rows");
        let mine = pending
            .iter()
            .filter(|event| event.workspace_id == workspace_id)
            .collect::<Vec<_>>();
        assert_eq!(mine.len(), 2, "the relay reads back both event names");
        assert!(
            mine.iter()
                .all(|event| event.event_name.starts_with("company.")),
            "stored names carry the upstream object.action shape"
        );
        assert_eq!(
            mine.iter()
                .map(|event| event.action.as_str())
                .collect::<Vec<_>>(),
            vec![CREATED, UPSERTED],
            "the claim keeps insertion order so the relay cannot reorder a batch"
        );

        let registry = crate::events::registry::EventStreamRegistry::new();
        let auth = crate::auth::middleware::AuthContext {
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
        };
        let event_stream_id = format!("lane-{}", Uuid::new_v4().simple());
        let mut receiver = registry
            .open(workspace_id, event_stream_id.clone(), &auth)
            .expect("opening the event stream");
        let mut permissions = crate::permissions::RoleRecordsPermissions::default();
        permissions.objects.insert(
            object_metadata_id.to_string(),
            crate::permissions::ObjectRecordsPermissions {
                object_metadata_id: object_metadata_id.to_string(),
                can_read_all_records: true,
                ..Default::default()
            },
        );
        let signature = crate::events::record::RecordOperationSignature::parse(json!({
            "objectNameSingular": "company",
            "variables": {},
            "fields": { "id": true, "name": { "firstName": true } },
        }))
        .expect("record operation signature");
        assert!(
            registry.add_query(
                workspace_id,
                &event_stream_id,
                &auth,
                String::from("lane-query"),
                signature,
                crate::events::record::RecordEventMask::from_records_permissions(&permissions),
            ),
            "the subscriber registers a readable query"
        );

        for event in &mine {
            let events = record_broadcast_events(&event.events);
            assert_eq!(events.len(), 1, "one broadcast event per stored row");
            registry.publish_record_batch(
                event.workspace_id,
                event.object_metadata_id.expect("object metadata id"),
                &event.action,
                event.object_name_singular.as_deref().expect("object name"),
                events,
                &LaneSchema,
                event.actor.as_ref(),
            );
        }

        let frame = tokio::time::timeout(std::time::Duration::from_secs(5), receiver.recv())
            .await
            .expect("a frame reaches the subscriber")
            .expect("the stream stays open");
        assert_eq!(frame["eventStreamId"], event_stream_id.as_str());
        assert!(frame["metadataEvents"]
            .as_array()
            .expect("metadata events")
            .is_empty());
        let rows = frame["objectRecordEventsWithQueryIds"]
            .as_array()
            .expect("object record events");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["objectRecordEvent"]["action"], CREATED);
        assert_eq!(
            rows[0]["objectRecordEvent"]["objectNameSingular"],
            "company"
        );
        assert_eq!(rows[0]["objectRecordEvent"]["recordId"], record_id.as_str());
        assert_eq!(
            rows[0]["objectRecordEvent"]["properties"]["after"]["name"]["firstName"],
            "Ada"
        );
        assert_eq!(
            rows[0]["queryIds"].as_array().expect("query ids"),
            &["lane-query"]
        );
        assert_eq!(
            mark_batch_dispatched(&pool, batch.batch_id)
                .await
                .expect("marking the delivered batch"),
            2
        );
        sqlx::query("DELETE FROM core.\"databaseEvent\" WHERE \"workspaceId\" = $1")
            .bind(workspace_id)
            .execute(&pool)
            .await
            .expect("cleaning the lane rows");
    }
}
