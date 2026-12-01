# Delivery Queue & Retry System

<cite>
**Referenced Files in This Document**
- [registry.rs](file://rust/crates/server/src/events/registry.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [payload.rs](file://rust/crates/server/src/webhook/payload.rs)
- [queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [service.rs](file://rust/crates/server/src/webhook/service.rs)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Metadata Event Path
7. Webhook Response Monitoring
8. Dependency Analysis
9. Performance Considerations
10. Troubleshooting Guide
11. Conclusion

## Introduction
This document explains Nudge’s Redis-based webhook delivery queue and retry system for both record events and metadata events. It covers how event producers prepare deliveries, how those deliveries are transformed into durable `QueuedWebhookJob` entries, serialized for webhook receivers, scheduled through Redis Lua scripts, and executed by worker loops with bounded attempts, exponential backoff, lease-based ownership, admission control, and final receipts.

Record events carry a UUIDv4 `eventId`. When producer data does not contain one, the dispatch layer produces a stable fallback identifier derived from a deterministic hash. Both record and metadata payloads serialize their identifiers consistently, while queue operations continue to follow a four-phase lifecycle: enqueue, claim, release/retry, and finish/discard. The deployment uses Postgres for main storage and Redis 7 for coordinated scheduling under the prefix `nudge:webhook:delivery:v1`.

Metadata events now use the same queue infrastructure but follow a separate admission path. They are prepared into `PreparedWebhookDelivery::Metadata`, admitted using dedicated rate-limit logic that sets `rate_limit_admitted = true` before enqueueing, and reconstructed at claim time by matching `job.event_name` against current webhook subscriptions through the metadata-specific matching function rather than only through record subscription matching.

**Section sources**
- [registry.rs:40-60](file://rust/crates/server/src/events/registry.rs#L40-L60)
- [dispatch.rs:1-47](file://rust/crates/server/src/webhook/dispatch.rs#L1-L47)
- [dispatch.rs:201-234](file://rust/crates/server/src/webhook/dispatch.rs#L201-L234)
- [service.rs:25-38](file://rust/crates/server/src/webhook/service.rs#L25-L38)
- [service.rs:384-448](file://rust/crates/server/src/webhook/service.rs#L384-L448)

## Project Structure
The webhook subsystem lives under `rust/crates/server/src/webhook`, but event preparation starts in `rust/crates/server/src/events/registry.rs`. Record producers emit events with an `eventId`; metadata producers emit metadata event batches. The dispatch layer prepares delivery contexts for both, payload encoding serializes them for receivers, the queue persists jobs in Redis, and the dispatcher coordinates workers along with admission control and response logging.

```mermaid
graph TB
    registry_rs["events/registry.rs<br/>UUIDv4 record event IDs"] --> dispatch_rs["webhook/dispatch.rs<br/>Prepared deliveries, fallback IDs"]
    dispatch_rs --> payload_rs["webhook/payload.rs<br/>record + metadata payload encoders"]
    dispatch_rs --> queue_rs["webhook/queue.rs<br/>QueuedWebhookJob & Lua scripts"]
    dispatch_rs --> service_rs["webhook/service.rs<br/>workers, admission, outcome logging"]
    service_rs --> queue_rs
    queue_rs --> redis["Redis queues & Lua scripts"]
    service_rs --> redis
```

**Diagram sources**
- [registry.rs:40-60](file://rust/crates/server/src/events/registry.rs#L40-L60)
- [dispatch.rs:48-187](file://rust/crates/server/src/webhook/dispatch.rs#L48-L187)
- [payload.rs:1-43](file://rust/crates/server/src/webhook/payload.rs#L1-L43)
- [queue.rs:1-138](file://rust/crates/server/src/webhook/queue.rs#L1-L138)
- [service.rs:161-448](file://rust/crates/server/src/webhook/service.rs#L161-L448)

## Core Components

### Redis Keys and Prefix
All queue state is namespaced under one prefix:

| Key family | Purpose |
|---|---|
| `nudge:webhook:delivery:v1:jobs` | Persistent JSON job payload by delivery ID |
| `nudge:webhook:delivery:v1:attempts` | Cumulative attempt counter per delivery ID |
| `nudge:webhook:delivery:v1:leases` | Active lease token per delivery ID |
| `nudge:webhook:delivery:v1:due` | Sorted set where scores are Unix millisecond timestamps holding pending-and-active IDs |
| `nudge:webhook:delivery:v1:receipt:<delivery-id>` | Final completion receipt with TTL |

These key names are built from shared constants so enqueue, claim, release, finish, discard, and metadata-related enqueue paths remain consistent.

**Section sources**
- [queue.rs:9-18](file://rust/crates/server/src/webhook/queue.rs#L9-L18)
- [queue.rs:401-449](file://rust/crates/server/src/webhook/queue.rs#L401-L449)

### Configuration Constants

| Constant | Value | Meaning |
|---|---:|---|
| `WEBHOOK_QUEUE_POLL_INTERVAL_MS` | 250 ms | Default wait when no jobs are immediately available |
| `WEBHOOK_QUEUE_LEASE_MS` | 30,000 ms (30 s) | Maximum worker lease lifetime |
| `WEBHOOK_QUEUE_RECEIPT_TTL_MS` | 604,800,000 ms (7 days) | Receipt retention for inspection after completion |
| `WEBHOOK_MAX_ATTEMPTS` | 4 | Maximum number of delivery attempts per job before final completion |
| `WEBHOOK_RETRY_INITIAL_DELAY_MS` | 1,000 ms | Base delay for exponential backoff |
| `WEBHOOK_RETRY_MAX_DELAY_MS` | 60,000 ms (60 s) | Backoff ceiling |
| `WEBHOOK_DELIVERY_WORKER_COUNT` | 4 | Number of delivery worker loops launched by the dispatcher |
| `WEBHOOK_WORKER_RECONNECT_DELAY` | 1 s | Delay after failed queue connection before reconnecting |
| `WEBHOOK_CALL_RATE_LIMITING_LIMIT` | 60 | Webhook call tokens allowed per sliding window |
| `WEBHOOK_CALL_RATE_LIMITING_TTL_IN_MS` | 60,000 ms | Rate-limit window duration |
| `WEBHOOK_RESPONSE_EVENT` | `"Webhook Response"` | Internal event name used to log webhook outcomes |

These values define the reliability envelope: short polling cadence, explicit lease expiration, bounded retries, slow-but-safe backoff, per-workspace admission tokens, and a four-attempt cap.

**Section sources**
- [queue.rs:9-18](file://rust/crates/server/src/webhook/queue.rs#L9-L18)
- [service.rs:25-38](file://rust/crates/server/src/webhook/service.rs#L25-L38)
- [rate_limit.rs:6-7](file://rust/crates/server/src/webhook/rate_limit.rs#L6-L7)

### Data Model

#### QueuedWebhookJob
A queued job represents one delivery target prepared from either a record or metadata event. Its persistent fields are:

| Field | Type / Semantics | Persistence / Notes |
|---|---|---|
| `id` | String | Stable hex-encoded delivery identity produced during event preparation |
| `workspace_id` | String | Workspace scope; validated against delivery context |
| `webhook_id` | String | Subscription identifier targeted for delivery |
| `event_name` | String | Event name forwarded from prepared metadata |
| `delivery` | `PreparedWebhookDelivery` | Payload metadata including workspace, optional record `eventId`, timestamps, actor hints, event snapshot, and updated fields |
| `rate_limit_admitted` | bool | Indicates whether admission was already performed before enqueue |
| `attempts` | u32 | Updated when claimed; skipped during serialization because it is runtime-only state |
| `state` | Pending or Active | Runtime-only; serialized out |
| `lease_token` | Option<String> | Ownership token during active leasing; serialized out |
| `lease_until` | Option<u64> | Millisecond deadline derived at claim time; serialized out |

Tests assert that secrets, credentials, delivery lease fields, attempt counters, runtime state, and secret-bearing values such as `targetUrl` are excluded from serialized JSON output, while normal routing information and delivery identity remain present.

#### PreparedWebhookDelivery
This enum unifies record and metadata deliveries:

- `PreparedWebhookDelivery::Record(PreparedRecordDelivery)` — carries workspace id, optional `event_id`, event name, object metadata identification, event date, actor identifiers, record snapshot, and updated fields.
- `PreparedWebhookDelivery::Metadata(PreparedMetadataDelivery)` — carries workspace id, event name, event date, user or API key identifiers, and the raw metadata event payload.

Both variants expose common accessors (`workspace_id()`, `event_name()`) and produce `WebhookDeliveryRequest` values tailored to their payload encoder.

#### ClaimedWebhookJob
An in-memory wrapper around a claimed job. It exposes the Redis lease token and the reconstructed `QueuedWebhookJob`, which includes populated `attempts`, `Active` state, the new lease token, and its expiry.

**Section sources**
- [queue.rs:79-138](file://rust/crates/server/src/webhook/queue.rs#L79-L138)
- [dispatch.rs:48-187](file://rust/crates/server/src/webhook/dispatch.rs#L48-L187)
- [queue.rs:478-506](file://rust/crates/server/src/webhook/queue.rs#L478-L506)

### Webhook Payload Shapes

#### Record Payload
Record webhooks send a JSON object through `record_event_payload`. The input struct has an optional top-level `eventId` field, which is inserted only when present:

| Top-level key | Type | Presence |
|---|---|---|
| `targetUrl` | String | Always present |
| `eventId` | String | Optional; absent when no producer-supplied or fallback identifier exists |
| `eventName` | String | Always present |
| `objectMetadata` | Object | Always present |
| `workspaceId` | String | Always present |
| `webhookId` | String | Always present |
| `eventDate` | ISO timestamp string | Always present |
| `userId` | String | Optional |
| `workspaceMemberId` | String | Optional |
| `record` | Object | Always present |
| `updatedFields` | Array of strings | Present only when supplied |

Legacy queue entries that round-trip without `eventId` deserialize successfully and omit the field from subsequent deliveries. Existing tests confirm both presence and absence paths.

#### Metadata Payload
Metadata webhooks send a different JSON shape through `metadata_event_payload`:

| Top-level key | Type | Presence |
|---|---|---|
| `targetUrl` | String | Always present |
| `eventName` | String | Always present |
| `workspaceId` | String | Always present |
| `webhookId` | String | Always present |
| `eventDate` | ISO timestamp string | Always present |
| `userId` | String | Optional |
| `apiKeyId` | String | Optional |
| `event` | Object | Always present; contains the metadata change |

Note that metadata payloads do not include `eventId` or an object-metadata block because metadata events identify targets differently from record events.

**Section sources**
- [payload.rs:1-43](file://rust/crates/server/src/webhook/payload.rs#L1-L43)
- [payload.rs:45-116](file://rust/crates/server/src/webhook/payload.rs#L45-L116)
- [queue.rs:485-526](file://rust/crates/server/src/webhook/queue.rs#L485-L526)

### Event Identity Lifecycle
When the event registry creates a webhook-oriented record event, it assigns a UUIDv4 `eventId`. Dispatch propagates this identifier through `PreparedRecordDelivery.event_id`. If the producer event lacks `eventId`, the dispatch fallback `record_event_id` computes SHA-256 over:

1. Literal version tag `"nudge-webhook-record-event-v1"`.
2. Workspace ID.
3. Event name.
4. Object metadata ID.
5. Object metadata singular name.
6. Canonicalized JSON of the record payload.

The result becomes `delivery.event_id`, giving every delivery a stable producer-side identity even when the original event does not include one. The value is carried forward into record webhook payloads but remains optional in deserialization, preserving compatibility with older queued data.

```mermaid
flowchart TD
    Start(["Record event produced"]) --> HasId{"Event contains non-empty eventId?"}
    HasId -->|Yes| CarryId["Use UUIDv4 eventId from registry"]
    HasId -->|No| Fallback["Compute SHA-256 of version tag, workspace, event, metadata, record"]
    CarryId --> Delivery["Set PreparedRecordDelivery.event_id"]
    Fallback --> Delivery
    Delivery --> Request["Build WebhookDeliveryRequest via record encoder"]
    Request --> Receiver["Send JSON with optional top-level eventId"]
```

**Diagram sources**
- [registry.rs:40-60](file://rust/crates/server/src/events/registry.rs#L40-L60)
- [dispatch.rs:306-350](file://rust/crates/server/src/webhook/dispatch.rs#L306-L350)
- [payload.rs:45-93](file://rust/crates/server/src/webhook/payload.rs#L45-L93)

**Section sources**
- [registry.rs:40-60](file://rust/crates/server/src/events/registry.rs#L40-L60)
- [dispatch.rs:306-350](file://rust/crates/server/src/webhook/dispatch.rs#L306-L350)

## Architecture Overview
Nudge’s webhook queue supports two event streams that share most of the queue machinery but diverge in preparation, admission, and replay-time subscription resolution.

Record events are matched against subscription `operations`, prepared with `PreparedRecordDelivery`, assigned delivery IDs that deduplicate identical record payloads, enqueued directly, then processed by workers subject to speed-bucket admission control.

Metadata events go through a parallel path: they are matched by the metadata-specific matching function, prepared with `PreparedMetadataDelivery`, pre-admitted via dedicated token consumption and slicing, then enqueued with `rate_limit_admitted = true`. At claim time, the worker checks that flag; if already admitted, it skips the speed bucket and proceeds directly to delivery.

```mermaid
sequenceDiagram
    participant Registry as "Event registry"
    participant Dispatcher as "WebhookDispatcher"
    participant Rate as "Rate limit / admission"
    participant Redis as "Redis + Lua scripts"
    participant Worker as "Worker loop"
    participant Sender as "HTTP sender"

    Registry->>Dispatcher: "Record or Metadata event batch"
    alt "Record events"
        Dispatcher->>Redis: "ENQUEUE_SCRIPT (duplicate prevention)"
    else "Metadata events"
        Dispatcher->>Rate: "Admit batch tokens"
        Rate-->>Dispatcher: "Allowed count"
        Dispatcher->>Redis: "enqueue_metadata_many"
    end
    loop "Each worker"
        Worker->>Redis: "CLAIM_SCRIPT (ZRANGEBYSCORE)"
        Redis-->>Worker: "job or nil"
        alt "no job"
            Worker->>Worker: "poll 250ms"
        else "job available"
            alt "metadata not pre-admitted"
                Worker->>Rate: "admit_webhook_event"
            end
            Worker->>Sender: "POST delivery"
            Sender-->>Worker: "outcome"
            alt "success"
                Worker->>Redis: "FINISH_SCRIPT delivered"
            else "SSRF blocked"
                Worker->>Redis: "FINISH_SCRIPT ssrf_blocked"
            else "rate limited"
                Worker->>Redis: "RELEASE_SCRIPT defer, do not increment"
            else "other failure"
                Worker->>Redis: "FINISH_SCRIPT rejected"
            end
        end
    end
```

**Diagram sources**
- [registry.rs:40-60](file://rust/crates/server/src/events/registry.rs#L40-L60)
- [dispatch.rs:75-187](file://rust/crates/server/src/webhook/dispatch.rs#L75-L187)
- [service.rs:309-448](file://rust/crates/server/src/webhook/service.rs#L309-L448)
- [queue.rs:19-54](file://rust/crates/server/src/webhook/queue.rs#L19-L54)

## Detailed Component Analysis

### Job Identity and Idempotency
Every delivery receives a stable hex-encoded identifier produced during the dispatch phase. Record delivery IDs are computed from the version tag, workspace ID, webhook ID, event name, object metadata identifiers, and canonicalized record content. Metadata delivery IDs similarly include event index, user ID, and API key context. The enqueue script performs duplicate prevention atomically:

1. Check whether a completed receipt already exists.
2. Check whether a live job hash entry already exists.
3. Reject insertion if either condition is true.
4. Otherwise write the payload to `jobs`, initialize `attempts` to zero, and add the ID to the `due` sorted set with the current millisecond score.

Identical prepared events therefore cannot be duplicated before completion or after receipt expiration.

**Section sources**
- [queue.rs:19-31](file://rust/crates/server/src/webhook/queue.rs#L19-L31)
- [dispatch.rs:330-396](file://rust/crates/server/src/webhook/dispatch.rs#L330-L396)
- [queue.rs:227-308](file://rust/crates/server/src/webhook/queue.rs#L227-L308)

### Four-Phase Redis Lifecycle

#### Phase 1: Enqueue
Enqueue validates the prepared event, constructs a `QueuedWebhookJob`, serializes it to JSON, and runs `ENQUEUE_SCRIPT`. For record jobs, `rate_limit_admitted` is `false`; for metadata jobs created by `QueuedWebhookJob::new_metadata`, it is `true`. On success it increments enqueued counts; otherwise duplicates are counted.

| Input | Key usage | Outcome |
|---|---|---|
| Delivery ID, serialized job payload, current timestamp | `jobs`, `receipt:id`, `attempts`, `due` | Duplicate suppression and initial scheduling |

**Section sources**
- [queue.rs:227-308](file://rust/crates/server/src/webhook/queue.rs#L227-L308)
- [queue.rs:401-449](file://rust/crates/server/src/webhook/queue.rs#L401-L449)

#### Phase 2: Claim
Claim scans the due sorted set for the earliest due-or-past entries and takes one item. It then:

1. Loads the stored payload.
2. Removes stale due, attempts, and lease entries if the payload is missing.
3. Reads and increments attempts only when an active lease already exists.
4. Writes attempts and lease token.
5. Moves the due entry forward by adding the lease duration to the current time.

Rust validation afterwards checks delivery ID length/format, empty webhook ID, workspace consistency, and matching event names across both record and metadata delivery types. Invalid jobs are discarded safely, and successful claims return a `ClaimedWebhookJob` with populated runtime state.

**Section sources**
- [queue.rs:32-54](file://rust/crates/server/src/webhook/queue.rs#L32-L54)
- [queue.rs:310-389](file://rust/crates/server/src/webhook/queue.rs#L310-L389)

#### Phase 3: Release with Retry or Rate Deferral
Release requires the job to exist and the supplied lease token to match the stored lease. It then decides between:

- **Retry:** Increment attempts and reschedule after exponential backoff.
- **Defer:** Preserve attempts and reschedule after the poll or rate-limit interval.

Rate limiting deliberately calls release with `increment_attempts = false`, leaving the attempt budget intact for real transport failures.

**Section sources**
- [queue.rs:56-68](file://rust/crates/server/src/webhook/queue.rs#L56-L68)
- [queue.rs:389-401](file://rust/crates/server/src/webhook/queue.rs#L389-L401)

#### Phase 4: Finish and Discard
Finish removes the job, due entry, attempts, and lease entries, then writes a receipt with a seven-day TTL. Discard deletes the same active structures but does not create a receipt; the Rust path uses discard internally when malformed data needs cleanup after claim.

**Section sources**
- [queue.rs:70-96](file://rust/crates/server/src/webhook/queue.rs#L70-L96)
- [queue.rs:401-421](file://rust/crates/server/src/webhook/queue.rs#L401-L421)

### State Machine
In memory, a queued job moves between two states, with several terminal outcomes managed by the worker and queue:

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Active : "claimed"
    Active --> Pending : "released_with_retry_or_defer"
    Active --> Finished : "successful"
    Active --> Completed : "rejected or ssrf_blocked"
    Active --> Exhausted : "attempt budget reached"
    Active --> Discarded : "invalid workspace or subscription"
    Finished --> [*]
    Completed --> [*]
    Exhausted --> [*]
    Discarded --> [*]
```

Important behavior boundaries:

- A job whose attempts equal `WEBHOOK_MAX_ATTEMPTS` completes immediately as `retry_exhausted`.
- Non-success outcomes are no longer retried automatically; they complete with `ssrf_blocked` or `rejected`.
- Database load errors may retry through the helper retry path, subject to the same attempt cap.
- Missing workspace IDs become `discarded`; unmatched current subscriptions also become `discarded`.
- Metadata jobs marked `rate_limit_admitted = true` skip per-delivery admission and proceed directly to HTTP delivery.

**Diagram sources**
- [queue.rs:59-88](file://rust/crates/server/src/webhook/queue.rs#L59-L88)
- [service.rs:268-379](file://rust/crates/server/src/webhook/service.rs#L268-L379)
- [service.rs:384-448](file://rust/crates/server/src/webhook/service.rs#L384-L448)

### Worker Orchestration and Retry Policy Change
The worker loop still reconnects after Redis failures and generates a unique per-claim lease token. However, `process_claimed` follows this decision path after loading current subscriptions and determining whether the webhook is still valid:

1. If attempts already equal `WEBHOOK_MAX_ATTEMPTS`, finish as `retry_exhausted`.
2. Reload subscriptions; invalid workspace → `discarded`, other database error → retry helper.
3. Resolve subscription through `current_subscription`, which matches record and metadata deliveries differently.
4. Pre-admission: if `rate_limit_admitted` is false, consult the speed bucket; exhausted → defer without consuming attempts.
5. Build delivery request, call the outbound HTTP sender, and log the response.
6. Success → `delivered`.
7. SSRF-blocked destination → `ssrf_blocked`.
8. Other failure → `rejected`.

There is no longer an automatic HTTP-response-based retry branch. Rejected outcomes represent permanent delivery failures such as client errors, unexpected responses, or any case considered final. The `retry_claimed` helper remains for pre-transport failures like database load problems, applying `webhook_attempt_has_retry` and rescheduling with exponential backoff.

**Section sources**
- [service.rs:309-379](file://rust/crates/server/src/webhook/service.rs#L309-L379)

### Retry Policy
The retry boundary is controlled by `webhook_attempt_has_retry(attempts_before_delivery)`:

| Attempts before delivery | Next attempt allowed? |
|---|---:|
| 0 | Yes |
| 1 | Yes |
| 2 | Yes |
| 3 | No — next would be attempt 4, equal to `WEBHOOK_MAX_ATTEMPTS` |
| 4+ | No |

Thus, a job can be processed up to four times. Attempt 3 is the last retry opportunity; attempting again reaches the cap and completes as `retry_exhausted`.

Exponential backoff is computed by `webhook_retry_delay_ms(failed_attempts)`:

| Failed attempts passed to function | Effective exponent | Result |
|---|---:|---|
| 0–1 | 0 | 1,000 ms |
| 2 | 1 | 2,000 ms |
| 3 | 2 | 4,000 ms |
| 4 | 3 | 8,000 ms |
| 5+ | Capped at 6 | 60,000 ms |

```mermaid
flowchart TD
    Fail(["Failed delivery or pre-transport error"]) --> MaxChecks{"Attempts >= WEBHOOK_MAX_ATTEMPTS?"}
    MaxChecks -->|Yes| Exhaust["finish(retry_exhausted)"]
    MaxChecks -->|No| Classified{"Error comes from database load?"}
    Classified -->|Yes| RetryHelper["retry_claimed applies attempt cap + backoff"]
    Classified -->|No| Rejected["finish(rejected)"]
    RetryHelper --> Defer["release(defer=true, increment_attempts=true)"]
    Rejected --> End([Final])
    Exhaust --> End
```

**Diagram sources**
- [queue.rs:460-476](file://rust/crates/server/src/webhook/queue.rs#L460-L476)
- [service.rs:309-379](file://rust/crates/server/src/webhook/service.rs#L309-L379)

### Failure Handling Strategies
The current flow distinguishes among several failure domains:

| Failure domain | Behavior |
|---|---|
| Attempt already at `WEBHOOK_MAX_ATTEMPTS` | Completes as `retry_exhausted` |
| Database load error with invalid workspace | Completes as `discarded` |
| Database load error for another reason | Uses retry helper, applying attempt cap and backoff |
| Speed limiter unavailable | Warns and allows delivery without failing hard |
| Pre-enqueued metadata: already admitted | Skips per-delivery speed bucket |
| Admission exhausted | Defers without counting toward attempts |
| Successful HTTP response | Finishes as `delivered`; logs `WEBHOOK_RESPONSE_EVENT` |
| SSRF-blocked destination | Finishes as `ssrf_blocked`; logs `WEBHOOK_RESPONSE_EVENT` |
| Other HTTP failure or error | Finishes as `rejected`; no automatic retry |
| Current subscription mismatch | Completes as `discarded` |

Stale lease tokens continue to fail release and finish at the Redis level, preventing half-dead workers from overriding newer owners.

**Section sources**
- [service.rs:268-379](file://rust/crates/server/src/webhook/service.rs#L268-L379)
- [queue.rs:310-401](file://rust/crates/server/src/webhook/queue.rs#L310-L401)

### Dead Letter Concepts
There is no dedicated dead-letter queue collection. Permanent failures are recorded as final receipts containing descriptive status strings:

- `delivered` — outbound request accepted successfully.
- `ssrf_blocked` — destination considered unsafe.
- `rejected` — non-retryable outcome or any failure not classified for retry.
- `retry_exhausted` — attempt budget reached.
- `discarded` — workspace or subscription could not support delivery.

Receipts survive for seven days under `nudge:webhook:delivery:v1:receipt:<delivery-id>`. There is no internal replay mechanism configured in this code, so external tooling should be used for audit and remediation.

**Section sources**
- [queue.rs:70-96](file://rust/crates/server/src/webhook/queue.rs#L70-L96)
- [service.rs:268-379](file://rust/crates/server/src/webhook/service.rs#L268-L379)

### Monitoring Stuck Jobs
Because retry behavior changed from outcome-based to attempt-boundary-based, operators must watch for `rejected` receipts where older systems might have expected repeated transient retrys.

| Query purpose | Recommended approach | Interpretation |
|---|---|---|
| Pending backlog | Inspect `nudge:webhook:delivery:v1:due` | Scores reflect scheduled time; very old scores indicate latency, backoff, or exhaustion |
| Active work | Inspect `nudge:webhook:delivery:v1:leases` | Lease keys imply a worker owns those jobs |
| Expired leases | Compare lease ages with 30-second timeout | Leases beyond the lease window without completion suggest abandoned ownership |
| Completion reasons | Scan `receipt:*` keys | Final strings show `delivered`, `ssrf_blocked`, `rejected`, `retry_exhausted`, or `discarded` |
| Attempt progression | Inspect `nudge:webhook:delivery:v1:attempts` | Values near 4 signal exhaustion or repeated transient errors before final rejection |
| Payload inspection | Inspect `nudge:webhook:delivery:v1:jobs` | Use for audit; avoid exposing record or metadata content in logs |

Operational guidance:

- Alert on growing due-set backlog or unusually high lease-to-due ratios.
- Investigate `rejected` distributions for endpoint saturation rather than increasing retry attempts automatically.
- Treat `ssrf_blocked` and `discarded` as manual-resolution candidates.
- Correlate the delivery ID and outgoing identifiers visible in receiver logs.
- Avoid auto-replay unless the underlying configuration or backend issue is addressed.

**Section sources**
- [queue.rs:401-449](file://rust/crates/server/src/webhook/queue.rs#L401-L449)
- [service.rs:309-379](file://rust/crates/server/src/webhook/service.rs#L309-L379)

## Metadata Event Path
Metadata events use the same Redis queue but form a separate logical pipeline with dedicated preparation, admission, and subscription reconstruction.

### Preparation and Enqueue Flow
`MetadataEventBatchInput` is consumed by `dispatch_metadata_events`, which loads workspace webhooks and matches them with `find_webhooks_matching_metadata_event_name`. Matching subscriptions are converted into `PreparedMetadataEvent` values through `prepare_metadata_events`. Before enqueueing, each batch is admitted through `admit_metadata_events`, which:

1. Returns early if there are no events.
2. Calls `admitted_event_count` with the requested count.
3. Slices the prepared events with `slice_admitted_events`, keeping only the first allowed events.

If the rate-limit token consumer returns fewer tokens than requested, the dispatcher logs a throttling message describing dropped-call pressure; if the token consumer fails, it treats the degraded mode as admitting all requested tokens and logs an error about degraded enforcement.

After admission succeeds, the accepted events are turned into `QueuedWebhookJob` entries via `enqueue_metadata_many`, which maps each prepared event through `QueuedWebhookJob::new_metadata`. Those jobs always set `rate_limit_admitted = true`, signaling the worker to skip per-delivery admission later.

```mermaid
flowchart TD
    Batch["MetadataEventBatchInput"] --> Match["find_webhooks_matching_metadata_event_name"]
    Match --> Prepare["prepare_metadata_events"]
    Prepare --> Admit["admit_metadata_events"]
    Admit --> Tokens["consume_tokens / admit_webhook_event_count"]
    Admit --> Slice["slice_admitted_events"]
    Slice --> NewMetadata["QueuedWebhookJob::new_metadata<br/>rate_limit_admitted = true"]
    NewMetadata --> Enqueue["enqueue_metadata_many -> ENQUEUE_SCRIPT"]
```

**Diagram sources**
- [dispatch.rs:398-436](file://rust/crates/server/src/webhook/dispatch.rs#L398-L436)
- [service.rs:384-448](file://rust/crates/server/src/webhook/service.rs#L384-L448)
- [queue.rs:107-122](file://rust/crates/server/src/webhook/queue.rs#L107-L122)
- [queue.rs:240-275](file://rust/crates/server/src/webhook/queue.rs#L240-L275)

### Claim-Time Subscription Reconstruction
A major design detail is that current subscription state is loaded at claim time, not permanently embedded in the job payload. The `current_subscription` helper looks up the active subscription by matching `job.event_name` against the currently loaded webhook list:

- For `PreparedWebhookDelivery::Record`, it uses `find_webhooks_matching_event_name`.
- For `PreparedWebhookDelivery::Metadata`, it uses `find_webhooks_matching_metadata_event_name`.
- From the matching set, it selects the subscription whose ID equals `job.webhook_id`.

If no matching subscription exists at claim time, the worker finishes the job as `discarded` instead of retrying indefinitely.

**Section sources**
- [service.rs:128-147](file://rust/crates/server/src/webhook/service.rs#L128-L147)
- [service.rs:320-356](file://rust/crates/server/src/webhook/service.rs#L320-L356)

### Claim-Time Admission Logic
At claim time, workers distinguish two cases:

| Condition | Action |
|---|---|
| `job.rate_limit_admitted == true` | Create an admitted `SpeedBucketOutcome` and skip speed-bucket lookup |
| `job.rate_limit_admitted == false` | Call `admit_webhook_event` and honor `exhausted_bucket_position` or `retry_after_ms` |

For record events, admission happens during delivery processing. For metadata events admitted before enqueue, admission is skipped because the batch was already filtered by `slice_admitted_events`. This avoids double-throttling metadata traffic while keeping its separate admission semantics.

**Section sources**
- [queue.rs:107-122](file://rust/crates/server/src/webhook/queue.rs#L107-L122)
- [service.rs:332-371](file://rust/crates/server/src/webhook/service.rs#L332-L371)
- [service.rs:384-448](file://rust/crates/server/src/webhook/service.rs#L384-L448)

### Metadata Delivery ID Deduplication
Metadata delivery IDs intentionally include the event index, user context, and API-key context so that identical metadata changes sent to the same webhook subscription retain distinct delivery identities. The material hashed by `metadata_delivery_id` includes:

1. Version tag `"nudge-webhook-metadata-delivery-v1"`.
2. Workspace ID.
3. Webhook subscription ID.
4. Event name.
5. Event index within the batch.
6. Optional user ID.
7. Optional API key ID.
8. Canonicalized event value.

This avoids collapsing repeated metadata updates in the same event batch and ties the delivery to caller context.

**Section sources**
- [dispatch.rs:352-369](file://rust/crates/server/src/webhook/dispatch.rs#L352-L369)

## Webhook Response Monitoring
Both successful and failed webhook calls are logged through `log_webhook_response`, which uses the constant `WEBHOOK_RESPONSE_EVENT = "Webhook Response"`. The logger builds properties from the outcome’s URL, webhook ID, event name, boolean success, HTTP status, and normalized error description.

Successful outcomes are recorded with `tracing::info!` under the `Webhook Response` event; unsuccessful outcomes are recorded with `tracing::warn!`. This makes outcome analysis independent of the Redis queue, allowing centralized monitoring of delivery success rates, endpoint health, and SSRF-blocking patterns.

```mermaid
flowchart TD
    Call["call_webhook"] --> Success{"outcome.success?"}
    Success -->|Yes| Info["info! event='Webhook Response'<br/>success=true"]
    Success -->|No| Blocked{"outcome.ssrf_blocked?"}
    Blocked -->|Yes| WarnSsrf["warn! event='Webhook Response'<br/>success=false, ssrf_blocked=true"]
    Blocked -->|No| WarnFail["warn! event='Webhook Response'<br/>success=false, other failure"]
    Info --> Decision["continue with 'delivered'"]
    WarnSsrf --> Decision
    WarnFail --> Decision
```

**Diagram sources**
- [service.rs:149-166](file://rust/crates/server/src/webhook/service.rs#L149-L166)
- [service.rs:354-356](file://rust/crates/server/src/webhook/service.rs#L354-L356)
- [service.rs:358-371](file://rust/crates/server/src/webhook/service.rs#L358-L371)

**Section sources**
- [service.rs:25-31](file://rust/crates/server/src/webhook/service.rs#L25-L31)
- [service.rs:149-166](file://rust/crates/server/src/webhook/service.rs#L149-L166)
- [service.rs:354-371](file://rust/crates/server/src/webhook/service.rs#L354-L371)

## Dependency Analysis
The dependency graph shows two delivery tracks sharing queue internals: record events take the direct enrichment path, while metadata events take a pre-admitted path that still converges into `QueuedWebhookJob`.

```mermaid
classDiagram
    class EventRegistry {
        +"webhook_record_event() adds UUIDv4 eventId"
    }

    class PreparedRecordDelivery {
        +workspace_id
        +event_id
        +event_name
        +record
        +request_for_subscription()
    }

    class PreparedMetadataDelivery {
        +workspace_id
        +event_name
        +event_date
        +event
        +request_for_subscription()
    }

    class PreparedWebhookDelivery {
        <<enum>>
        +Record
        +Metadata
        +workspace_id()
        +event_name()
        +request_for_subscription()
    }

    class QueuedWebhookJob {
        +id
        +workspace_id
        +webhook_id
        +event_name
        +delivery
        +rate_limit_admitted
        +attempts
        +state
        +lease_token
        +lease_until
        +new(), new_metadata()
    }

    class RedisWebhookQueue {
        +enqueue_many()
        +enqueue_metadata_many()
        +claim_with_connection()
        +release_with_connection()
        +finish_with_connection()
        +lua_scripts()
    }

    class WebhookDispatcher {
        +dispatch_record_events()
        +dispatch_metadata_events()
        +process_claimed()
        +retry_claimed()
        +run_worker()
    }

    EventRegistry --> PreparedRecordDelivery : "produces eventId"
    PreparedRecordDelivery --> PreparedWebhookDelivery : "Record variant"
    PreparedMetadataDelivery --> PreparedWebhookDelivery : "Metadata variant"
    QueuedWebhookJob --> PreparedWebhookDelivery : "holds delivery"
    WebhookDispatcher --> RedisWebhookQueue : "claims/releases/finishes"
    WebhookDispatcher --> PreparedWebhookDelivery : "builds requests at claim time"
```

**Diagram sources**
- [registry.rs:40-60](file://rust/crates/server/src/events/registry.rs#L40-L60)
- [dispatch.rs:48-187](file://rust/crates/server/src/webhook/dispatch.rs#L48-L187)
- [queue.rs:79-138](file://rust/crates/server/src/webhook/queue.rs#L79-L138)
- [queue.rs:227-401](file://rust/crates/server/src/webhook/queue.rs#L227-L401)
- [service.rs:161-448](file://rust/crates/server/src/webhook/service.rs#L161-L448)

## Performance Considerations

### Latency
- Claim reads one due entry using `ZRANGEBYSCORE ... LIMIT 0, 1`.
- Enqueue and claim are single Redis-script calls, avoiding multi-step races.
- Default polling is 250 ms, keeping idle workers lightweight.
- Exponential backoff avoids retry storms during transient backend distress.
- Metadata pre-admission reduces per-delivery admission overhead after batching.

### Throughput
- Four delivery workers run by default.
- Record and metadata queues share the same Redis priority structure, so they are served by the same worker loops.
- One job is processed per inner claim iteration, simplifying concurrency control.
- Admission slicing can drop lower-priority metadata events when workspace capacity is exhausted, reducing downstream work.

### Serialization and Secrets
- `QueuedWebhookJob` skips runtime-only fields during serialization.
- Record and metadata debug implementations redact sensitive payload bodies.
- Optional identifiers are omitted from payloads when absent, reducing unnecessary payload size.
- Legacy queued payloads without `eventId` still round-trip and deliver without the field.
- Metadata delivery IDs incorporate extra context such as event index and API key identity.

### Reliability Trade-offs
The shift away from automatic HTTP retry makes failures observable earlier. Instead of masking transient upstream errors behind repeat attempts, most failures complete as `rejected`. Retries are now governed by `WEBHOOK_MAX_ATTEMPTS = 4` and the pre-transport retry helper. Metadata events further separate admission from delivery, favoring predictable throughput control over per-request recheck.

[No sources needed since this section synthesizes previously analyzed behavior without introducing new implementation details]

## Troubleshooting Guide

### Symptom: Outbound Webhooks Finish as Rejected Without Retrying
This is expected under the current behavior. Only pre-transport failures such as database loading go through `retry_claimed`; HTTP failures finish as `rejected` once.

Checks:

- Inspect receipt for `rejected`.
- Review endpoint status codes, request signature, TLS/network issues in upstream logs.
- Do not increase `WEBHOOK_MAX_ATTEMPTS` to recover from application errors; fix the endpoint instead.

**Section sources**
- [service.rs:354-379](file://rust/crates/server/src/webhook/service.rs#L354-L379)

### Symptom: Same Delivery Appears More Than Once
Likely caused by lease expiration and later reclamation, meaning an earlier worker did not successfully finish the job.

Checks:

- Look for active lease entries in `leases`.
- Confirm whether receipts exist for expected delivery IDs.
- Inspect the due-set ages and attempt counters.

**Section sources**
- [queue.rs:32-54](file://rust/crates/server/src/webhook/queue.rs#L32-L54)
- [queue.rs:70-96](file://rust/crates/server/src/webhook/queue.rs#L70-L96)

### Symptom: Jobs Stop After Four Attempts
Expected behavior. Attempt 0 is the first delivery attempt; attempts 1, 2, and 3 can still retry. Attempt 3 becomes final because the next count would reach `WEBHOOK_MAX_ATTEMPTS = 4`.

Checks:

- Look for receipts with `retry_exhausted`.
- Inspect attempt counters for values near four.
- Analyze whether pre-transport failures triggered `retry_claimed` repeatedly before final exhaustion.

**Section sources**
- [queue.rs:11-18](file://rust/crates/server/src/webhook/queue.rs#L11-L18)
- [queue.rs:460-476](file://rust/crates/server/src/webhook/queue.rs#L460-L476)
- [service.rs:309-379](file://rust/crates/server/src/webhook/service.rs#L309-L379)

### Symptom: Outbound Requests Are Blocked by SSRF
Intentional security behavior blocks private or internal destinations.

Checks:

- Verify target URLs do not resolve to local, link-local, or private ranges.
- Inspect receipts for `ssrf_blocked`.

**Section sources**
- [service.rs:354-356](file://rust/crates/server/src/webhook/service.rs#L354-L356)

### Symptom: Incoming Webhooks Lack `eventId`
If the producer event does not provide a non-empty `eventId`, the fallback hash should still provide stability downstream, and the delivered record webhook payload omits the optional `eventId` field. Consumers should treat the field as optional.

Checks:

- Confirm whether the originating event payload includes `eventId`.
- Validate receiver code against an optional `eventId`.
- Inspect delivered payload via signing/signature verification or signed-log tracebacks rather than raw log bodies.

**Section sources**
- [dispatch.rs:306-350](file://rust/crates/server/src/webhook/dispatch.rs#L306-L350)
- [payload.rs:65-93](file://rust/crates/server/src/webhook/payload.rs#L65-L93)

### Symptom: Metadata Events Are Throttled or Dropped Before Queue
Metadata events pass through dedicated admission control before reaching the queue. If fewer tokens than requested are granted, `slice_admitted_events` keeps only the earliest events and drops the rest. Degraded speed buckets also log warnings or errors, depending on the failure mode.

Checks:

- Inspect throttle logs mentioning dropped webhook calls for the workspace.
- Compare batch size with `WEBHOOK_CALL_RATE_LIMITING_LIMIT = 60` over the 60-second window.
- Verify whether the batch arrived faster than workspace capacity permits.
- Review whether metadata subscriptions were changed between event creation and claim, causing `discarded` completion.

**Section sources**
- [service.rs:384-448](file://rust/crates/server/src/webhook/service.rs#L384-L448)
- [service.rs:320-356](file://rust/crates/server/src/webhook/service.rs#L320-L356)

### Remediation Playbook
- For stalled due entries caused by crashed workers: allow another worker to reclaim the job, or remove stale lease entries manually after confirming no active handler is processing.
- For rate-limited stalls: investigate upstream capacity and throttle controls.
- For repeated transient backend errors: fix the downstream dependency; repeated automatic HTTP retries are no longer performed.
- For permanently non-deliverable endpoints: use receipts and external auditing tools to identify candidates for remediation rather than auto-replay.
- For missing `eventId`: update producer payloads to include UUIDs if correlation is required; otherwise treat `eventId` as optional.
- For metadata delivery mismatches: ensure subscription operations match the metadata event name; unchanged jobs will be discarded when current subscription resolution fails.

**Section sources**
- [service.rs:309-448](file://rust/crates/server/src/webhook/service.rs#L309-L448)
- [queue.rs:401-476](file://rust/crates/server/src/webhook/queue.rs#L401-L476)

## Conclusion
Nudge’s webhook delivery queue is a compact, correctness-first system centered on a single Redis namespace and atomic Lua scripts. Record events and metadata events now share most queue mechanisms but keep distinct preparation and admission paths:

- Record events receive UUIDv4 identifiers propagated to payloads as an optional top-level `eventId`, with a stable SHA-256 fallback when the producer payload lacks one.
- Metadata events use `PreparedWebhookDelivery::Metadata`, get pre-admitted via dedicated rate-limit logic, and enqueue with `rate_limit_admitted = true`.
- Claim-time subscription resolution distinguishes records and metadata by matching `event_name` through the appropriate function and discards jobs when the current subscription no longer matches.
- Queue payload serialization continues to exclude secrets, runtime state, and sensitive record metadata.
- The worker no longer schedules automatic retries based on HTTP responses; successful, blocked, and most other failures finish the job, while rate deferral preserves the attempt budget.
- Retries are governed entirely by `WEBHOOK_MAX_ATTEMPTS = 4` and `webhook_attempt_has_retry`, producing bounded exponential backoff before final completion.
- Delivery outcomes are independently observed through `WEBHOOK_RESPONSE_EVENT`, enabling centralized monitoring alongside Redis receipts.

Operators should monitor due-backlog, lease health, receipt distribution, attempt progression, and outcome logs, treating `rejected`, `ssrf_blocked`, `retry_exhausted`, and `discarded` receipts as signals requiring investigation rather than assuming transparent retry recovery.