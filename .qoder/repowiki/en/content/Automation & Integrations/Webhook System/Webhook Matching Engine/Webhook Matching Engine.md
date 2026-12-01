# Webhook Matching Engine

<cite>
**Referenced Files in This Document**
- [matching.rs](file://rust/crates/server/src/webhook/matching.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [gate.rs](file://rust/crates/server/src/events/gate.rs)
</cite>

## Table of Contents
1. Introduction
2. Webhook Subscription Model
3. Record Operation Pattern Space
4. Wildcard Exclusion Mechanism
5. Metadata Event Naming and Matching
6. End-to-End Event Flow
7. Ordering Guarantees
8. Performance Considerations
9. Configuration Examples
10. Troubleshooting Guide
11. Conclusion

## Introduction

Nudge's webhook matching engine is a small, deterministic filter that decides which enabled webhook subscriptions should receive a given event. It lives in the server-side webhook subsystem under `rust/crates/server/src/webhook`.

The engine does not send webhooks itself. Instead, it:

1. Receives an event name.
2. Computes one or more candidate patterns derived from that event.
3. Checks each subscription's declared operations against those patterns.
4. Returns matching subscriptions in input order.

Two distinct matching strategies exist:

| Match kind | Producer | Example event | Matching space |
|---|---|---|---|
| Record operations | Record event producers | `person.created`, `company.deleted` | `{object}.{operation}` plus up to three wildcards |
| Metadata operations | Metadata broadcast pipeline | `metadata.view.updated` | `metadata.{entity}.{created\|updated\|deleted}` plus five candidate patterns |

A special exclusion list short-circuits some record events so they are not matched by broad wildcards.

**Section sources**
- [matching.rs:1-105](file://rust/crates/server/src/webhook/matching.rs#L1-L105)

## Webhook Subscription Model

A `WebhookSubscription` is a lightweight representation of one enabled webhook subscription loaded from the workspace database. Its fields are:

| Field | Type | Purpose |
|---|---|---|
| `id` | String | Stable identifier used in logs, delivery tracking, and webhook request output |
| `target_url` | String | The HTTP endpoint receiving webhook payloads |
| `operations` | Vec<String> | Declared match patterns; exact matches, wildcarded patterns, universal wildcards, or metadata namespace patterns |
| `secret` | String | Signing secret used when delivering payloads |

The subscription debug formatter intentionally redacts `target_url` and `secret` while exposing `id` and `operations`. This helps prevent accidental credential leaks during debugging without hiding routing context.

At load time, the webhook service queries the active webhook rows and converts them into subscriptions before dispatching events.

```mermaid
classDiagram
    class WebhookSubscription {
        +string id
        +string target_url
        +Vec~string~ operations
        +string secret
    }

    class RecordEventBatchInput {
        +string name
        +string workspace_id
        +string object_metadata_id
        +string object_metadata_name_singular
        +Vec~Value~ events
    }

    class MetadataEventBatchInput {
        +string name
        +string workspace_id
        +string user_id
        +string api_key_id
        +Vec~Value~ events
    }

    class PreparedMetadataDelivery {
        +string workspace_id
        +string event_name
        +DateTime event_date
        +string user_id
        +string api_key_id
        +Value event
    }

    WebhookSubscription --> PreparedMetadataDelivery : "payload uses"
```

**Diagram sources**
- [matching.rs:5-17](file://rust/crates/server/src/webhook/matching.rs#L5-L17)
- [dispatch.rs:20-50](file://rust/crates/server/src/webhook/dispatch.rs#L20-L50)
- [dispatch.rs:128-186](file://rust/crates/server/src/webhook/dispatch.rs#L128-L186)

**Section sources**
- [matching.rs:5-17](file://rust/crates/server/src/webhook/matching.rs#L5-L17)
- [dispatch.rs:12-34](file://rust/crates/server/src/webhook/dispatch.rs#L12-L34)
- [dispatch.rs:249-295](file://rust/crates/server/src/webhook/dispatch.rs#L249-L295)

## Record Operation Pattern Space

For a normal record event named `{object}.{operation}`, Nudge computes four candidate patterns:

| Priority order in generation | Generated pattern | Meaning |
|---|---|---|
| 1 | `{object}.{operation}` | Exact match |
| 2 | `*.{operation}` | Any object with this operation |
| 3 | `{object}.*` | All operations on this object |
| 4 | `*.*` | Universal wildcard |

This ordering determines preference within generated candidates, but final delivery order depends on the original subscription list because matching filters rather than reorders results.

If an event name has no operation part, such as `person`, the engine treats the operation as `undefined`. Tests confirm that only subscriptions containing `person.undefined` will match that form.

```mermaid
flowchart TD
    Start["Receive event<br/>{object}.{operation}"]
    Split["Split event name"]
    HasOp{"Operation present?"}
    Exact["Build exact pattern<br/>{object}.{operation}"]
    CheckExcluded{"Is event excluded?"}
    Exclude["Return only exact pattern"]
    Include["Build all four patterns:<br/>exact, *.<br/>, .*, *.*"]
    Match["Match subscriptions<br/>against generated patterns"]
    Order["Return matches<br/>in original subscription order"]

    Start --> Split
    Split --> HasOp
    HasOp -->|No| Undefined["Use 'undefined' operation"]
    HasOp -->|Yes| Exact
    Undefined --> CheckExcluded
    Exact --> CheckExcluded
    CheckExcluded -->|Yes| Exclude
    CheckExcluded -->|No| Include
    Include --> Match
    Match --> Order
```

**Diagram sources**
- [matching.rs:22-70](file://rust/crates/server/src/webhook/matching.rs#L22-L70)

**Section sources**
- [matching.rs:22-70](file://rust/crates/server/src/webhook/matching.rs#L22-L70)

## Wildcard Exclusion Mechanism

Not every record event name should participate in broad matching. The engine maintains a fixed exclusion list, currently:

| Excluded event | Current behavior |
|---|---|
| `workflowRun.updated` | Matches only explicit `workflowRun.updated` subscriptions |

When an event is in this list, `compute_webhook_operations_to_match` returns only its exact pattern. The following broader forms are intentionally omitted:

- `*.updated`
- `workflowRun.*`
- `*.*`

This makes `workflowRun.updated` opt-out of universal and wide-area matching. Subscribers who want that event must declare it explicitly.

```mermaid
flowchart TD
    Event["Record event: workflowRun.updated"]
    Test["Check WILDCARD_EXCLUDED_EVENT_NAMES"]
    Yes["Exact-only mode"]
    No["Wildcard mode"]
    OnlyExplicit["Match only subscriptions<br/>with 'workflowRun.updated'"]
    Broad["Match subscriptions with<br/>workflowRun.updated, *.updated,<br/>workflowRun.*, or *.*"]

    Event --> Test
    Test -->|Yes| OnlyExplicit
    Test -->|No| Broad
```

**Diagram sources**
- [matching.rs:1-21](file://rust/crates/server/src/webhook/matching.rs#L1-L21)
- [matching.rs:22-40](file://rust/crates/server/src/webhook/matching.rs#L22-L40)

**Section sources**
- [matching.rs:1-40](file://rust/crates/server/src/webhook/matching.rs#L1-L40)
- [matching.rs:41-54](file://rust/crates/server/src/webhook/matching.rs#L41-L54)

## Metadata Event Naming and Matching

Metadata events use a distinct naming convention and a separate matching function. Their source is the metadata broadcast pipeline, where event type metadata maps to a short string and the name generator produces:

```text
metadata.<entity>.<created|updated|deleted>
```

Examples include `metadata.view.updated`, `metadata.search.created`, and `metadata.workflowVersion.deleted`.

The canonical generator is [`compute_metadata_event_name`](file://rust/crates/server/src/events/gate.rs), which combines a metadata entity name with a `MetadataEventType` value (`Created`, `Updated`, or `Deleted`) to produce the `metadata.{name}.created|updated|deleted` form consumed by downstream systems including webhook dispatch.

The dedicated matcher is [`find_webhooks_matching_metadata_event_name`](file://rust/crates/server/src/webhook/matching.rs), which splits the incoming event name into `metadata`, `<entity>`, and `<operation>`, then builds five candidate patterns:

| Candidate index | Pattern | Meaning |
|---|---|---|
| 1 | `metadata.{entity}.{operation}` | Exact metadata event |
| 2 | `metadata.{entity}.*` | Any operation on this metadata entity |
| 3 | `metadata.*.{operation}` | Any metadata entity with this operation |
| 4 | `metadata.*.*` | All metadata events |
| 5 | `*.*` | Universal wildcard |

Key differences from regular record matching:

- There is no operation-defaulting behavior like `undefined`. The operation segment is taken directly from the event string.
- There is no built-in wildcard-exclusion shortcut analogous to `WILDCARD_EXCLUDED_EVENT_NAMES`.
- A subscription that contains only a record-style pattern like `view.updated` does not match a metadata event unless it also declares a matching metadata-form pattern or uses the universal `*.*`.
- The top-level `*.*` pattern remains available as the most permissive fallback because it applies across both metadata and record event namespaces.

```mermaid
flowchart TD
    MetaStart["Metadata event:<br/>metadata.<entity>.<operation>"]
    SplitMeta["Extract entity and operation"]
    MetaPatterns["Generate five patterns:<br/>1. metadata.<entity>.<operation><br/>2. metadata.<entity>.*<br/>3. metadata.*.<operation><br/>4. metadata.*.*<br/>5. *.*"]
    MetaMatch["Filter webhooks by operations"]
    MetaResult["Return matching webhooks<br/>in original order"]

    MetaStart --> SplitMeta
    SplitMeta --> MetaPatterns
    MetaPatterns --> MetaMatch
    MetaMatch --> MetaResult
```

**Diagram sources**
- [matching.rs:72-105](file://rust/crates/server/src/webhook/matching.rs#L72-L105)
- [gate.rs:36-70](file://rust/crates/server/src/events/gate.rs#L36-L70)

**Section sources**
- [matching.rs:72-105](file://rust/crates/server/src/webhook/matching.rs#L72-L105)
- [gate.rs:11-70](file://rust/crates/server/src/events/gate.rs#L11-L70)

## End-to-End Event Flow

### Record Events

1. Record event producers emit batched record events.
2. The webhook dispatcher loads the workspace's active webhook subscriptions.
3. It calls `find_webhooks_matching_event_name` with the record event name and full subscription list.
4. For matched subscriptions, it prepares and transforms records into webhook requests.
5. Requests are sent asynchronously in chunks through Tokio's task set.

```mermaid
sequenceDiagram
    participant Producer as "Record Event Producer"
    participant Service as "WebhookService"
    participant DB as "PostgreSQL"
    participant Matcher as "Matching Engine"
    participant Dispatcher as "Dispatch Layer"
    participant Sender as "HTTP Sender"

    Producer->>Service: "batch of record events"
    Service->>DB: "load active webhooks"
    DB-->>Service: "WebhookSubscription[]"
    Service->>Matcher: "find_webhooks_matching_event_name(event)"
    Matcher-->>Service: "matched webhooks"
    Service->>Dispatcher: "transform matched batch"
    Dispatcher->>Sender: "deliver webhook requests"
```

### Metadata Events

Metadata events follow a similar shape but operate through a different batch structure and payload path.

1. The metadata broadcast pipeline emits `MetadataBroadcastEvent` objects and resolves them to concrete metadata mutation events.
2. The webhook service wraps them in a `MetadataEventBatchInput` carrying the `name` produced by `compute_metadata_event_name`.
3. It calls `find_webhooks_matching_metadata_event_name` against the metadata-form event name.
4. Matched subscriptions become `PreparedMetadataDelivery` values, which carry:
   - `workspace_id`
   - `event_name` (for example `metadata.view.updated`)
   - `event_date`
   - `user_id` or `api_key_id` identifying the metadata mutator
   - the underlying metadata `event` JSON value
5. Each prepared metadata delivery is transformed into a `WebhookDeliveryRequest`.

```mermaid
sequenceDiagram
    participant MetadataPipe as "Metadata Broadcast Pipeline"
    participant Gate as "Events Gate"
    participant Service as "WebhookService"
    participant DB as "PostgreSQL"
    participant MetadataMatcher as "find_webhooks_matching_metadata_event_name"
    participant Dispatch as "prepare_metadata_events"

    MetadataPipe->>Gate: "MetadataBroadcastEvent"
    Gate->>Service: "prepared metadata mutation events"
    Service->>DB: "load active webhooks"
    DB-->>Service: "WebhookSubscription[]"
    Service->>MetadataMatcher: "match metadata event name"
    MetadataMatcher-->>Service: "matched webhooks"
    Service->>Dispatch: "build PreparedMetadataDelivery[]"
    Dispatch-->>Service: "delivery targets"
```

**Diagram sources**
- [gate.rs:36-70](file://rust/crates/server/src/events/gate.rs#L36-L70)
- [dispatch.rs:338-393](file://rust/crates/server/src/webhook/dispatch.rs#L338-L393)
- [matching.rs:72-105](file://rust/crates/server/src/webhook/matching.rs#L72-L105)

**Section sources**
- [dispatch.rs:338-393](file://rust/crates/server/src/webhook/dispatch.rs#L338-L393)
- [dispatch.rs:440-459](file://rust/crates/server/src/webhook/dispatch.rs#L440-L459)
- [matching.rs:72-105](file://rust/crates/server/src/webhook/matching.rs#L72-L105)
- [gate.rs:36-70](file://rust/crates/server/src/events/gate.rs#L36-L70)

## Ordering Guarantees

The matching engine guarantees stable subscription ordering by filtering the input collection rather than inserting matches into a prioritized map or sorting results afterwards.

For normal record events, this means:

- If two subscriptions contain exactly the same patterns, their relative position in the original subscription list determines delivery order.
- An exact subscription listed earlier appears before one subscribed only to a broader wildcard later.
- A universal `*.*` subscriber placed at index 1 may appear before a narrower subscriber at index 10.
- Input iterator order is preserved.

The same property holds for metadata events because `find_webhooks_matching_metadata_event_name` uses identical iteration-filter-collect logic.

Tests assert consistent outcomes for representative subscription lists, but callers should not infer alphabetical, lexicographic, or pattern-specific ordering beyond preservation of the provided subscription sequence.

```mermaid
flowchart TD
    Input["Original subscription list"]
    Patterns["Compute candidate patterns"]
    Filter["Filter subscriptions that contain any candidate pattern"]
    Preserve["Preserve original iteration order"]
    Output["Deliver in preserved order"]

    Input --> Patterns
    Patterns --> Filter
    Filter --> Preserve
    Preserve --> Output
```

**Diagram sources**
- [matching.rs:41-54](file://rust/crates/server/src/webhook/matching.rs#L41-L54)
- [matching.rs:87-105](file://rust/crates/server/src/webhook/matching.rs#L87-L105)

**Section sources**
- [matching.rs:41-54](file://rust/crates/server/src/webhook/matching.rs#L41-L54)
- [matching.rs:87-105](file://rust/crates/server/src/webhook/matching.rs#L87-L105)

## Performance Considerations

The current implementation is straightforward and scales linearly with the number of webhook subscriptions for each event batch.

### Matching Complexity

- Pattern generation is constant-time: four strings for record events and five strings for metadata events.
- Per-subscription matching uses vector containment over those candidate strings.
- Total matching work is approximately `O(S × P)`, where `S` is the number of loaded subscriptions and `P` is four or five depending on the matching path.
- Metadata pattern computation additionally parses the incoming event once to extract entity and operation segments.

### Memory Characteristics

- Matching borrows subscriptions via references rather than cloning the full subscription list.
- The return values allocate new vectors for matched subscriptions.
- `prepare_metadata_events` preallocates capacity bounded by `webhooks.len().saturating_mul(batch.events.len())`, producing one `PreparedMetadataEvent` per webhook-per-event combination.
- `PreparedMetadataDelivery` carries the mutable actor identifiers: `user_id` and `api_key_id`. These fields identify the mutating caller when webhook payloads are constructed.

### Scalability Notes

For very large webhook collections, the matching engine could benefit from indexing:

- An index mapping exact patterns to subscription ids for record matching.
- An index mapping operations to subscription ids for `*.{operation}` matching.
- An index mapping entities to subscription ids for `{entity}.*` matching.
- A direct reference set for `*.*`.
- A separate indexed view covering the `metadata.{entity}.{operation}` naming space.
- Special handling for exclusion-list events that bypass broad wildcard evaluation.

These optimizations are absent today; the current approach trades precomputed indexes for algorithmic simplicity and predictable correctness.

### Concurrency Outside Matching

Matching itself is synchronous and iterator-driven. Delivery concurrency exists downstream:

- HTTP delivery chunks requests using `WEBHOOK_JOBS_CHUNK_SIZE`.
- Each chunk is dispatched through Tokio's `JoinSet`.
- Outcomes are collected as tasks complete.

```mermaid
flowchart TD
    Batch["Event batch"]
    Load["Load S subscriptions"]
    Match["O(S × P) matching"]
    Build["Build delivery structures"]
    Chunk["Chunk deliveries"]
    Parallel["Parallel HTTP sends"]

    Batch --> Load
    Load --> Match
    Match --> Build
    Build --> Chunk
    Chunk --> Parallel
```

**Diagram sources**
- [matching.rs:41-105](file://rust/crates/server/src/webhook/matching.rs#L41-L105)
- [dispatch.rs:338-393](file://rust/crates/server/src/webhook/dispatch.rs#L338-L393)

**Section sources**
- [matching.rs:41-105](file://rust/crates/server/src/webhook/matching.rs#L41-L105)
- [dispatch.rs:338-393](file://rust/crates/server/src/webhook/dispatch.rs#L338-L393)
- [dispatch.rs:249-295](file://rust/crates/server/src/webhook/dispatch.rs#L249-L295)

## Configuration Examples

Below are realistic webhook subscription configurations and their behavior during matching.

### Exact Record Match

| Scenario | Subscription operation | Record event received | Result |
|---|---|---|---|
| Person creation | `person.created` | `person.created` | Match |
| Company creation | `person.created` | `company.created` | No match |

### Object-Wide Wildcard

| Scenario | Subscription operation | Record event received | Result |
|---|---|---|---|
| Person lifecycle | `person.*` | `person.created`, `person.updated`, `person.deleted` | Match |
| Company lifecycle | `person.*` | `company.created` | No match |

### Operation-Wide Wildcard

| Scenario | Subscription operation | Record event received | Result |
|---|---|---|---|
| All creators | `*.created` | `person.created`, `company.created` | Match |
| Deleters | `*.created` | `person.deleted` | No match |

### Universal Wildcard

| Scenario | Subscription operation | Record event received | Result |
|---|---|---|---|
| Catch-all receiver | `*.*` | Almost any webhook event | Match |

### Exclusion Example

| Scenario | Subscription operations | Record event received | Result |
|---|---|---|---|
| Explicit receiver | `workflowRun.updated` | `workflowRun.updated` | Match |
| Broad receivers | `*.updated`, `workflowRun.*`, `*.*` | `workflowRun.updated` | No match |

### Exact Metadata Observer

| Scenario | Subscription operations | Metadata event received | Result |
|---|---|---|---|
| View updates | `metadata.view.updated` | `metadata.view.updated` | Match |
| Search creations | `metadata.view.updated` | `metadata.search.created` | No match |

### Metadata Entity-Wide Observer

| Scenario | Subscription operations | Metadata event received | Result |
|---|---|---|---|
| All view mutations | `metadata.view.*` | `metadata.view.updated`, `metadata.view.deleted` | Match |
| Different entity | `metadata.view.*` | `metadata.table.created` | No match |

### Metadata Operation-Wide Observer

| Scenario | Subscription operations | Metadata event received | Result |
|---|---|---|---|
| All metadata deletions | `metadata.*.deleted` | `metadata.view.deleted` | Match |
| Updates | `metadata.*.deleted` | `metadata.view.updated` | No match |

### Metadata Universal Observer

| Scenario | Subscription operations | Metadata event received | Result |
|---|---|---|---|
| All metadata events | `metadata.*.*` | `metadata.workflowVersion.created` | Match |
| Narrower still | `metadata.*.*` combined with record `*.*` | Record and metadata events | Match both spaces |

### Record-Only Observer Does Not Match Metadata

| Scenario | Subscription operations | Metadata event received | Result |
|---|---|---|---|
| Record-only observer | `view.updated` | `metadata.view.updated` | No match |
| Correct observer | `metadata.view.updated` | `metadata.view.updated` | Match |

**Section sources**
- [matching.rs:41-105](file://rust/crates/server/src/webhook/matching.rs#L41-L105)

## Troubleshooting Guide

### No Webhooks Receive a Broad Wildcard Event

If `workflowRun.updated` appears unmatched even though a webhook subscribes to `*.*`, check whether the event was intended to be excluded. `workflowRun.updated` bypasses broad matching by design and matches only an exact `workflowRun.updated` subscription.

**Relevant implementation:**
- [matching.rs:1-21](file://rust/crates/server/src/webhook/matching.rs#L1-L21)
- [matching.rs:22-40](file://rust/crates/server/src/webhook/matching.rs#L22-L40)

### A Subscription Is Not Matching Because of Missing Metadata Prefix

If you configured a subscription as `view.updated` and expect it to receive metadata events, it will not. Metadata events live in the `metadata.<entity>.<created|updated|deleted>` namespace and are matched through `find_webhooks_matching_metadata_event_name`. Add either:

- An exact metadata pattern, such as `metadata.view.updated`.
- An entity-wide pattern, such as `metadata.view.*`.
- An operation-wide metadata pattern, such as `metadata.*.updated`.
- A metadata-wide pattern, such as `metadata.*.*`.
- Or the universal `*.*` fallback.

**Relevant implementation:**
- [matching.rs:72-105](file://rust/crates/server/src/webhook/matching.rs#L72-L105)

### Unexpected Delivery Order

If a webhook appears after a less-specific subscription, inspect the original subscription order. The matching engine preserves input iterator order and performs no additional sort step for either record or metadata matching.

**Relevant implementation:**
- [matching.rs:41-54](file://rust/crates/server/src/webhook/matching.rs#L41-L54)
- [matching.rs:87-105](file://rust/crates/server/src/webhook/matching.rs#L87-L105)

### Event Without an Operation

If record events arrive without an operation part, only a subscription containing `{object}.undefined` will match. Confirm whether the event producer should attach an operation field, because the defaulting behavior is part of record matching, not metadata matching.

**Relevant implementation:**
- [matching.rs:22-40](file://rust/crates/server/src/webhook/matching.rs#L22-L40)

### High CPU or Memory Use with Many Webhooks

For tens of thousands of active webhook subscriptions, linear filtering becomes noticeable. Keep subscriptions precise instead of relying exclusively on broad patterns whenever possible. Long-term scaling should add indexed lookup structures keyed by exact pattern, operation, entity, and universal wildcards.

**Relevant implementation:**
- [matching.rs:41-105](file://rust/crates/server/src/webhook/matching.rs#L41-L105)
- [dispatch.rs:338-393](file://rust/crates/server/src/webhook/dispatch.rs#L338-L393)

### Metadata Mutator Identity in Payloads

If you need to know who modified metadata, inspect `user_id` or `api_key_id` on the prepared metadata delivery. Unlike record events, whose user identity comes from individual event JSON fields, metadata delivery preparation carries the `user_id` and `api_key_id` supplied by `MetadataEventBatchInput`.

**Relevant implementation:**
- [dispatch.rs:249-295](file://rust/crates/server/src/webhook/dispatch.rs#L249-L295)
- [dispatch.rs:338-365](file://rust/crates/server/src/webhook/dispatch.rs#L338-L365)

**Section sources**
- [matching.rs:1-105](file://rust/crates/server/src/webhook/matching.rs#L1-L105)
- [dispatch.rs:249-365](file://rust/crates/server/src/webhook/dispatch.rs#L249-L365)

## Conclusion

Nudge's webhook matching engine provides two complementary matching surfaces:

- Record events use `find_webhooks_matching_event_name`, which derives an exact, operation-wide, object-wide, and universal pattern, with exclusions such as `workflowRun.updated` opting out of broad matching.
- Metadata events use `find_webhooks_matching_metadata_event_name` and the `metadata.<entity>.<created|updated|deleted>` naming convention produced by `compute_metadata_event_name`; they generate five metadata-scoped candidates and rely on `metadata.*.*` or `*.*` for breadth.

Both engines preserve subscription input order, borrow rather than copy subscriptions during matching, and scale linearly with the number of webhooks. Prepared delivery structures encode enough context for auditability—particularly `PreparedMetadataDelivery`, which carries the mutating `user_id` and `api_key_id` alongside the serialized event.

For production systems with very large webhook collections, indexed lookups would reduce scanning costs, but the current iterator-based design achieves clear correctness, simple configuration semantics, and predictable ordering.