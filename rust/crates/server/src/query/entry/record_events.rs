use serde_json::json;
use serde_json::Value;

use crate::events::record_mutation_properties;
use crate::events::RecordBroadcastEvent;
use crate::query::runner::ActorContext;
use crate::query::runner::MutationSnapshot;
use crate::query::runner::RunnerSchema;
use crate::state::AppState;

pub(crate) fn publish_created_records(
    state: &AppState,
    schema: &RunnerSchema,
    object_name_singular: &str,
    records: Vec<Value>,
    actor: Option<&ActorContext>,
) {
    if records.is_empty() {
        return;
    }
    let events = records
        .into_iter()
        .filter_map(|record| {
            Some(RecordBroadcastEvent {
                record_id: record.get("id")?.as_str()?.to_string(),
                properties: json!({ "after": record }),
            })
        })
        .collect::<Vec<_>>();
    publish_record_batch(
        state,
        schema,
        object_name_singular,
        "created",
        events.clone(),
        actor,
    );
    publish_record_batch(
        state,
        schema,
        object_name_singular,
        "upserted",
        events,
        actor,
    );
}

pub(crate) fn publish_mutation_snapshots(
    state: &AppState,
    schema: &RunnerSchema,
    object_name_singular: &str,
    action: &str,
    snapshots: Vec<MutationSnapshot>,
    actor: Option<&ActorContext>,
) {
    let events = snapshots
        .into_iter()
        .filter_map(|snapshot| {
            let record_id = snapshot.before.get("id")?.as_str()?.to_string();
            let properties = record_mutation_properties(&snapshot.before, snapshot.after.as_ref())?;
            Some(RecordBroadcastEvent {
                record_id,
                properties,
            })
        })
        .collect::<Vec<_>>();
    publish_record_batch(state, schema, object_name_singular, action, events, actor);
}

fn publish_record_batch(
    state: &AppState,
    schema: &RunnerSchema,
    object_name_singular: &str,
    action: &str,
    events: Vec<RecordBroadcastEvent>,
    actor: Option<&ActorContext>,
) {
    let Ok(model) = schema.object(object_name_singular) else {
        return;
    };
    state.event_streams.publish_record_batch(
        model.object.workspace_id,
        model.object.id,
        action,
        object_name_singular,
        events,
        schema,
        actor,
    );
}

pub(crate) async fn publish_outbox(
    state: &AppState,
    schema: &RunnerSchema,
    batch: Option<&crate::events::outbox::OutboxBatch>,
    actor: Option<&ActorContext>,
) {
    let Some(batch) = batch else {
        return;
    };
    for item in &batch.batches {
        let Some(object_metadata_id) = item.object_metadata_id else {
            continue;
        };
        let Some(object_name_singular) = item.object_name_singular.as_deref() else {
            continue;
        };
        let events = crate::events::outbox::record_broadcast_events(&item.events);
        if events.is_empty() {
            continue;
        }
        state.event_streams.publish_record_batch(
            batch.workspace_id,
            object_metadata_id,
            &item.action,
            object_name_singular,
            events,
            schema,
            actor,
        );
    }
    if let Err(error) =
        crate::events::outbox::mark_batch_dispatched(&state.core_pool, batch.batch_id).await
    {
        tracing::warn!(
            workspace_id = %batch.workspace_id,
            batch_id = %batch.batch_id,
            error = %error,
            "event outbox dispatch marking failed"
        );
    }
}
