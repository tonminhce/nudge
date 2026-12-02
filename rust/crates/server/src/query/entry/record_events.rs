use serde_json::json;
use serde_json::Value;

use crate::events::record_mutation_properties;
use crate::events::RecordBroadcastEvent;
use crate::query::runner::ActorContext;
use crate::query::runner::MutationSnapshot;
use crate::query::runner::RunnerSchema;
use crate::state::AppState;

pub(crate) async fn publish_created_records(
    state: &AppState,
    schema: &RunnerSchema,
    object_name_singular: &str,
    records: Vec<Value>,
    outbox: Option<&crate::events::outbox::OutboxBatch>,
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
    mark_outbox(state, outbox).await;
}

pub(crate) async fn publish_mutation_snapshots(
    state: &AppState,
    schema: &RunnerSchema,
    object_name_singular: &str,
    action: &str,
    snapshots: Vec<MutationSnapshot>,
    outbox: Option<&crate::events::outbox::OutboxBatch>,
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
    mark_outbox(state, outbox).await;
}

pub(crate) async fn mark_outbox(
    state: &AppState,
    outbox: Option<&crate::events::outbox::OutboxBatch>,
) {
    let Some(outbox) = outbox else {
        return;
    };
    if let Err(error) =
        crate::events::outbox::mark_batch_dispatched(&state.core_pool, outbox.batch_id).await
    {
        tracing::warn!(
            workspace_id = %outbox.workspace_id,
            batch_id = %outbox.batch_id,
            error = %error,
            "event outbox dispatch marking failed"
        );
    }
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
