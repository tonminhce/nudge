# Unified Event Gateway and Webhook Delivery

<cite>
**Referenced Files in This Document**
- [gate.rs](file://rust/crates/server/src/events/gate.rs)
- [registry.rs](file://rust/crates/server/src/events/registry.rs)
- [events.rs](file://rust/crates/server/src/metadata/api/events.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [service.rs](file://rust/crates/server/src/webhook/service.rs)
</cite>

## Table of Contents
1. Overview
2. End-to-End Flow
3. Payload Construction
4. Access-Eviction Events
5. SSE Stream Publishing
6. Webhook Batch Delivery
7. Prepared Delivery Types
8. Observability and Reliability
9. Operational Notes

## Overview
The Nudge server exposes a single event origin point for record and metadata mutations while fanning out those events to two independent downstream consumers:

1. **SSE stream subscribers**: real-time clients registered with `EventStreamRegistry`.
2. **Webhook subscribers**: external HTTP endpoints configured per workspace.

For record mutations, the flow passes through `EventStreamRegistry::publish_record`, which optionally enqueues a webhook batch. For metadata mutations, the handler constructs a `MetadataEventBatch`, persists a rotated collection hash, resolves audience and eviction information, publishes the resolved broadcast events to SSE streams, and then dispatches a separate metadata webhook batch.

```mermaid
flowchart TD
    Mutation["Metadata mutation"] --> Gate["events/gate::resolve_broadcast_events"]
    Mutation --> RegistryPublish["events/registry::publish_metadata"]
    Mutation --> ApiEvents["metadata/api/events.rs"]

    ApiEvents --> Rotate["Rotate updatedCollectionHash"]
    Rotate --> PublishMetadata["registry.publish_metadata(batch, acl)"]
    PublishMetadata --> SseStreams["Registered SSE consumers"]
    ApiEvents --> BuildWebhookEvents["Build workspace-visible webhook payload"]
    BuildWebhookEvents --> Dispatch["webhook.service::spawn_metadata_event_delivery"]
    Dispatch --> Workers["Webhook worker pool"]
    Workers --> ExternalEndpoint["External webhook URL"]

    Mutation -.-> RecordPublish["publish_record()"]
    RecordPublish --> OptionalWebhook{"is_installed()?"}
    OptionalWebhook -->|Yes| RecordDispatch["spawn_record_event_batch"]
    RecordDispatch --> Workers
```

**Section sources**
- [events.rs:1-100](file://rust/crates/server/src/metadata/api/events.rs#L1-L100)
- [events.rs:120-205](file://rust/crates/server/src/metadata/api/events.rs#L120-L205)
- [events.rs:200-240](file://rust/crates/server/src/metadata/api/events.rs#L200-L240)
- [registry.rs:300-420](file://rust/crates/server/src/events/registry.rs#L300-L420)

## End-to-End Flow

### Metadata Mutation Path
A caller invokes either `publish_metadata_event` or `publish_metadata_events`:

1. Before constructing the event properties, the API rotates a UUID-scoped `updatedCollectionHash` token for the affected metadata name.
2. A `MetadataEventBatch` is assembled containing the workspace ID, metadata name, event list, parent-view context, and optional collection hash.
3. Permission flags required by gated entities are loaded from the core database.
4. `event_streams.publish_metadata` pushes the computed broadcast events into SSE streams.
5. Resolved broadcast events are reconstructed to build workspace-visible webhook payloads.
6. For each non-empty metadata webhook batch, the handler spawns metadata event delivery.

Record mutations follow a simpler path: if the webhook dispatcher is installed and the mutation is not a timeline activity record, `publish_record` directly enqueues a record event batch before publishing to SSE streams.

```mermaid
sequenceDiagram
    participant Caller as "Mutation handler"
    participant Api as "metadata::api::events"
    participant Redis as "Redis collection hash"
    participant Registry as "events::registry"
    participant Webhook as "webhook::service"
    participant Consumer as "Webhook workers + endpoint"

    Caller->>Api: publish_metadata_event/events(...)
    Api->>Redis: rotate_updated_collection_hash(metadata_name)
    Redis-->>Api: token
    Api->>Registry: publish_metadata(batch, acl)
    Registry->>Registry: resolve_broadcast_events_with_access_evictions
    Registry->>Consumer: send SSE payload
    Api->>Api: filter workspace-visible events
    alt Events visible outside workspace
        Api->>Webhook: spawn_metadata_event_delivery(batch)
        Webhook->>Consumer: enqueue & deliver asynchronously
    end
```

**Diagram sources**
- [events.rs:120-205](file://rust/crates/server/src/metadata/api/events.rs#L120-L205)
- [events.rs:200-240](file://rust/crates/server/src/metadata/api/events.rs#L200-L240)
- [registry.rs:360-420](file://rust/crates/server/src/events/registry.rs#L360-L420)
- [service.rs:536-565](file://rust/crates/server/src/webhook/service.rs#L536-L565)

### Record Mutation Path
Record events do not pass through the metadata gate when they originate from `publish_record`. Instead:

1. If webhook delivery is installed and the object is not a timeline activity, a lightweight event JSON is created immediately.
2. That event batch is queued for webhook delivery using `spawn_record_event_batch`.
3. The mutation then continues into SSE stream publication, preserving backward compatibility with direct stream consumers.

**Section sources**
- [registry.rs:260-360](file://rust/crates/server/src/events/registry.rs#L260-L360)
- [registry.rs:300-360](file://rust/crates/server/src/events/registry.rs#L300-L360)

## Payload Construction

### MetadataBroadcastEvent
Metadata mutations enter the pipeline as:

```text
MetadataBroadcastEvent {
    event_type: Created | Updated | Deleted,
    record_id,
    properties: JSON object containing `before`, `after`, `updatedFields`,
                and entity-specific fields.
}
```

The metadata API builds these properties around supplied `before` and `after` values; callers may additionally include localization, permission-targeting, workspace branding, sender identity, user-facing content, security tokens, expiration durations, or other application data depending on the originating mutation.

### BroadcastEvent
The gateway converts metadata broadcasts into `BroadcastEvent`, adding:

| Field | Source or Meaning |
|---|---|
| `entity_name` | The metadata name. |
| `record_id` | Carried forward. |
| `properties` | Picked via `pick_broadcast_event_properties` to expose only keys relevant to the gated entity. |
| `updated_collection_hash` | Optional client-side cache invalidation token. |
| `recipient_user_workspace_ids` | Audience derived from visibility and ownership rules. |
| `excluded_user_workspace_ids` | Used for access-eviction audiences. |
| `required_permission_flag` | Loaded for gated entity types. |

The picked property subset commonly includes `updatedFields`, sanitized `before`, and sanitized `after` records rather than the full unfiltered metadata document.

```mermaid
graph LR
    Raw["Raw metadata<br/>MetadataBroadcastEvent"] --> Gate["resolve_broadcast_event"]
    Gate --> Filtered["Picked properties<br/>BroadcastEvent"]
    Raw --> Eviction["Access eviction check<br/>(Updated only)"]
    Eviction --> ExtraEvent["Deleted-type eviction event"]
    Filtered --> Outgoing["SSE / Webhook payload"]
    ExtraEvent --> Outgoing
```

**Diagram sources**
- [gate.rs:250-340](file://rust/crates/server/src/events/gate.rs#L250-L340)
- [gate.rs:340-430](file://rust/crates/server/src/events/gate.rs#L340-L430)

### Webhook Event Payloads
Metadata webhook payloads contain:

```json
{
  "metadataName": "<metadata-name>",
  "type": "created" | "updated" | "deleted",
  "recordId": "<string>",
  "properties": "<BroadcastEvent.properties>"
}
```

These entries come from workspace-visible resolved broadcast events and therefore preserve the gate’s audience decisions before webhook dispatch.

Record webhook payloads use `RecordWebhookEventInput`, built from a transformed record representation extracted from the incoming event’s `properties.after` or `properties.before` value.

**Section sources**
- [events.rs:170-240](file://rust/crates/server/src/metadata/api/events.rs#L170-L240)
- [dispatch.rs:10-45](file://rust/crates/server/src/webhook/dispatch.rs#L10-L45)
- [dispatch.rs:350-520](file://rust/crates/server/src/webhook/dispatch.rs#L350-L520)

## Access-Eviction Events
Only `Updated` metadata events produce access-eviction records. The gateway compares:

- `recipients_before`: derived from the `before` audit record through `resolve_recipient_user_workspace_ids`.
- `recipients_after`: derived from the normal broadcast event resolution.

When recipients exist in the old view but not in the new one, an additional `BroadcastEvent` is inserted with:

- `event_type: Deleted`.
- `entity_name` carried from the original mutation.
- `record_id` carried from the original mutation.
- `properties.before` copied from the mutation’s original `before` value.
- `recipient_user_workspace_ids` set to the users who lost visibility.
- Appropriate exclusion fields to ensure only those affected users receive it.

This protects downstream subscribers from having to compare pre-change and post-change state themselves. Consumers must treat eviction events as removals of visibility even when the source operation was not a delete.

```mermaid
flowchart TD
    Start["Updated event"] --> CheckBefore{"Has non-null<br/>before record?"}
    CheckBefore -->|No| Skip["Skip eviction logic"]
    CheckBefore -->|Yes| Compare["Compare recipient sets"]
    Compare --> AnyLost{"Any recipients lost<br/>visibility?"}
    AnyLost -->|No| Continue["Deliver original event only"]
    AnyLost -->|Yes| CreateEviction["Create Deleted-type eviction event"]
    CreateEviction --> Emit["Add eviction event after original"]
```

**Diagram sources**
- [gate.rs:200-260](file://rust/crates/server/src/events/gate.rs#L200-L260)
- [gate.rs:260-320](file://rust/crates/server/src/events/gate.rs#L260-L320)

**Section sources**
- [gate.rs:200-320](file://rust/crates/server/src/events/gate.rs#L200-L320)
- [gate.rs:320-380](file://rust/crates/server/src/events/gate.rs#L320-L380)

## SSE Stream Publishing
`EventStreamRegistry::publish_metadata` is responsible for pushing resolved broadcast events into active SSE receivers:

1. Empty batches are short-circuited.
2. `resolve_broadcast_events_with_access_evictions` produces the final candidate set, including any eviction records.
3. Only streams registered under the same workspace ID participate.
4. Each stream evaluates whether its principal may receive the event through `BroadcastEvent::may_reach`.
5. Allowed events are packaged through `metadata_payload` and sent down the channel.

Authorization checks account for:

- Scope to specific users.
- Exclusion lists.
- Required permission flags such as views-related access controls.
- Whether the consumer is scoped to its own user versus an application or API-key principal.

**Section sources**
- [registry.rs:360-420](file://rust/crates/server/src/events/registry.rs#L360-L420)
- [gate.rs:100-170](file://rust/crates/server/src/events/gate.rs#L100-L170)

## Webhook Batch Delivery
For metadata mutations, the API separately prepares webhook deliveries after resolving broadcast events:

1. Resolve broadcast events to apply the same gate-based filtering used by SSE.
2. Keep only events whose resulting audience is unrestricted (`recipient_user_workspace_ids.is_none()`), because workspace-visible metadata events are considered appropriate for webhook consumers.
3. Transform each retained metadata event into `{ metadataName, type, recordId, properties }`.
4. Name the webhook event as `metadata.<name>.<operation>`.
5. Attach authenticated actor information when present.
6. Spawn asynchronous metadata event delivery.

Record mutation hookups use a similar principle without the metadata gate: if webhooks are installed, `publish_record` emits an event envelope carrying record ID, actor identifiers, and the mutation properties, then delegates to `spawn_record_event_batch`.

Both record and metadata delivery share the same worker pool and Redis-backed queue, with retry logic and rate limiting handled inside the webhook subsystem.

**Section sources**
- [events.rs:170-240](file://rust/crates/server/src/metadata/api/events.rs#L170-L240)
- [registry.rs:300-360](file://rust/crates/server/src/events/registry.rs#L300-L360)
- [service.rs:536-565](file://rust/crates/server/src/webhook/service.rs#L536-L565)

## Prepared Delivery Types
Webhook delivery supports two distinct prepared event shapes, wrapped by a single enum:

| Type | Purpose | Key Fields |
|---|---|---|
| `PreparedRecordDelivery` | Application records created, updated, or deleted | Workspace ID, event ID, record data, updated fields, user and workspace-member IDs |
| `PreparedMetadataDelivery` | Schema-level or configuration metadata changes | Workspace ID, event date, user/API key ID, raw metadata event |

They are combined into `PreparedWebhookDelivery::Record` or `PreparedWebhookDelivery::Metadata`, which exposes shared helper methods like `workspace_id`, `event_name`, and subscription request construction. The distinction matters during dispatch and subscription matching:

- Record events match against `operations` names such as `person.created`.
- Metadata events match against `metadata.*.created` / `metadata.*.updated` / `metadata.*.deleted`.
- Re-loading a subscription during retry resolves which variant applies to the stored job.

```mermaid
classDiagram
    class PreparedWebhookDelivery {
        <<enum>>
        Record(PreparedRecordDelivery)
        Metadata(PreparedMetadataDelivery)
        +workspace_id()
        +event_name()
        +request_for_subscription(subscription, delivery_id)
    }

    class PreparedRecordDelivery {
        +workspace_id
        +event_id
        +event_name
        +object_metadata_id
        +object_metadata_name_singular
        +event_date
        +user_id
        +workspace_member_id
        +record
        +updated_fields
    }

    class PreparedMetadataDelivery {
        +workspace_id
        +event_name
        +event_date
        +user_id
        +api_key_id
        +event
    }

    PreparedWebhookDelivery --> PreparedRecordDelivery
    PreparedWebhookDelivery --> PreparedMetadataDelivery
```

**Diagram sources**
- [dispatch.rs:30-170](file://rust/crates/server/src/webhook/dispatch.rs#L30-L170)
- [dispatch.rs:160-240](file://rust/crates/server/src/webhook/dispatch.rs#L160-L240)
- [dispatch.rs:350-430](file://rust/crates/server/src/webhook/dispatch.rs#L350-L430)
- [service.rs:120-170](file://rust/crates/server/src/webhook/service.rs#L120-L170)

**Section sources**
- [dispatch.rs:30-170](file://rust/crates/server/src/webhook/dispatch.rs#L30-L170)
- [dispatch.rs:240-300](file://rust/crates/server/src/webhook/dispatch.rs#L240-L300)
- [dispatch.rs:300-520](file://rust/crates/server/src/webhook/dispatch.rs#L300-L520)
- [service.rs:494-565](file://rust/crates/server/src/webhook/service.rs#L494-L565)

## Observability and Reliability

### SSE Side
- `publish_metadata` returns unit results over channels, so transient subscriber drops do not block the mutating thread.
- Stream TTL refresh and heartbeat keep live connections alive until idle expiration.
- Invalid event-stream IDs or unauthorized principals cause registration or query operations to fail safely.

### Webhook Side
- `spawn_metadata_event_delivery` and `spawn_record_event_batch` launch background tasks only when a dispatcher instance exists and a Tokio runtime handle is available.
- Enqueue failures are logged and dropped at spawn time; successful enqueues rely on dedicated webhook workers.
- Worker retries cap at the configured maximum attempts before marking a job finished with a failure reason.
- Rate limiting tracks workspace-level admission counts and logs warnings when events are throttled beyond the allowed speed bucket.
- Response outcomes are recorded as informational success or warning-level failure events.

### Collection Hash Rotation
Each supported metadata collection stores a new UUID under a Redis key such as `flat{name}Maps:<workspace>:hash`. Unsupported metadata names return no hash and bypass cache-invalidation signaling for clients that depend on `updatedCollectionHash`.

**Section sources**
- [registry.rs:300-420](file://rust/crates/server/src/events/registry.rs#L300-L420)
- [events.rs:100-160](file://rust/crates/server/src/metadata/api/events.rs#L100-L160)
- [service.rs:398-465](file://rust/crates/server/src/webhook/service.rs#L398-L465)
- [service.rs:536-565](file://rust/crates/server/src/webhook/service.rs#L536-L565)

## Operational Notes

- Metadata mutations emit to SSE and webhook delivery independently; a failed webhook enqueue does not invalidate the SSE broadcast.
- Access-eviction events are synthetic deletions generated only for mutated metadata where recipients changed.
- Workspace-private metadata is filtered before webhook dispatch, while SSE delivery still obeys its own per-stream permission gating.
- Timeline activities are intentionally excluded from automatic webhook recording in `publish_record` to prevent circular logging.
- Adding a new webhook consumer requires registering subscriptions under the correct workspace; record and metadata consumers match different naming schemes.
- Troubleshooting should distinguish between SSE delivery failures (client/connection/TTL issues) and webhook delivery failures (HTTP status codes, network errors, retry exhaustion, rate-limiting, or subscription load problems).
- Inspecting webhook delivery behavior requires the webhook dispatcher to be installed, whereas SSE-only workflows do not require webhook subsystem initialization.

**Section sources**
- [registry.rs:260-360](file://rust/crates/server/src/events/registry.rs#L260-L360)
- [events.rs:140-240](file://rust/crates/server/src/metadata/api/events.rs#L140-L240)
- [dispatch.rs:240-520](file://rust/crates/server/src/webhook/dispatch.rs#L240-L520)
- [service.rs:465-609](file://rust/crates/server/src/webhook/service.rs#L465-L609)