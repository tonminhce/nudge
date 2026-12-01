# Webhook System

<cite>
**Referenced Files in This Document**
- [mod.rs](file://rust/crates/server/src/webhook/mod.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [matching.rs](file://rust/crates/server/src/webhook/matching.rs)
- [payload.rs](file://rust/crates/server/src/webhook/payload.rs)
- [queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [rate_limit.rs](file://rust/crates/server/src/webhook/rate_limit.rs)
- [sender.rs](file://rust/crates/server/src/webhook/sender.rs)
- [service.rs](file://rust/crates/server/src/webhook/service.rs)
- [signature.rs](file://rust/crates/server/src/webhook/signature.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Troubleshooting Guide](#troubleshooting-guide)
9. [Conclusion](#conclusion)

## Introduction
Nudge's webhook system delivers event-driven notifications to external service endpoints. It converts record and metadata events into HTTP requests, determines which webhooks should receive each event, constructs a signed payload, queues deliveries durably, enforces workspace-level rate limits, retries transient failures with exponential backoff, and logs delivery outcomes.

This document explains:
- How webhook matching decides which subscriptions receive an event.
- How webhook roles determine which records in a batch are readable.
- The structure of webhook payloads and how unreadable fields are hidden.
- How the Redis-backed delivery queue works, including retry policy.
- HMAC-SHA256 signature construction so receivers can verify authenticity.
- Rate-limit behavior that protects external services from overload.
- Practical guidance for creating webhooks, filtering events, debugging failures, and building secure webhook consumers.

## Project Structure
The webhook feature lives under `rust/crates/server/src/webhook`. Each file represents a layer in the delivery pipeline:

```mermaid
graph TB
  Mod["webhook/mod.rs<br/>Module entry point"] --> Dispatch["dispatch.rs<br/>Event preparation and batching"]
  Mod --> Matching["matching.rs<br/>Subscription matcher"]
  Mod --> Payload["payload.rs<br/>Payload builders"]
  Mod --> Queue["queue.rs<br/>Redis delivery queue"]
  Mod --> RateLimit["rate_limit.rs<br/>Token-bucket rate limiter"]
  Mod --> Sender["sender.rs<br/>HTTP transport and signing headers"]
  Mod --> Service["service.rs<br/>Dispatcher lifecycle"]
  Mod --> Signature["signature.rs<br/>HMAC-SHA256 utilities"]
```

**Diagram sources**
- [mod.rs:4-12](file://rust/crates/server/src/webhook/mod.rs#L4-L12)

The module declares public submodules and exposes `install_webhook_dispatcher`, which is the main installer used by the server.

**Section sources**
- [mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)

## Core Components
| Component | Responsibility | Key Data Types | Important Constants |
|---|---|---|---|
| Match engine | Computes pattern matches for record and metadata events | `WebhookSubscription` | Excluded names include `workflowRun.updated` |
| Dispatcher | Converts records and metadata batches into delivery requests | `RecordEventBatchInput`, `MetadataEventBatchInput`, `PreparedRecordDelivery` | Chunk size is 20 concurrent requests per batch chunk |
| Role-based filter | Determines which events in a batch are readable under each webhook subscription's role | `RecordEventBatchInput`, `RecordEventMask` | Uses field-level unreadable lists and row-level rules |
| Payload builder | Creates structured JSON bodies | `RecordWebhookEventInput`, `MetadataWebhookEventInput` | RFC3339 millisecond timestamps |
| Queue | Stores durable attempts with leases and expiry | `QueuedWebhookJob`, `ClaimedWebhookJob` | Max attempts is 4; initial delay is 1 second |
| Rate limiter | Enforces token-bucket limits per workspace | `SpeedBucketOutcome` | 60 calls per 60 seconds at default configuration |
| Sender | Sends HTTPS POSTs with optional HMAC-SHA256 headers | `WebhookDeliveryRequest`, `WebhookDeliveryOutcome` | 5-second request timeout, max 5 redirects |
| Signature utility | Produces HMAC digest, random nonces, and timestamps | Constants for header names | Secret length is 32 bytes, nonce is 16 bytes |
| Service | Coordinates loading subscriptions, masking records, enqueueing, worker dispatch, and logging | `WebhookDispatcher` | Four delivery workers |

**Section sources**
- [matching.rs:3-24](file://rust/crates/server/src/webhook/matching.rs#L3-L24)
- [dispatch.rs:15-41](file://rust/crates/server/src/webhook/dispatch.rs#L15-L41)
- [dispatch.rs:435-475](file://rust/crates/server/src/webhook/dispatch.rs#L435-L475)
- [dispatch.rs:477-512](file://rust/crates/server/src/webhook/dispatch.rs#L477-L512)
- [payload.rs:5-24](file://rust/crates/server/src/webhook/payload.rs#L5-L24)
- [queue.rs:16-24](file://rust/crates/server/src/webhook/queue.rs#L16-L24)
- [rate_limit.rs:5-13](file://rust/crates/server/src/webhook/rate_limit.rs#L5-L13)
- [sender.rs:17-48](file://rust/crates/server/src/webhook/sender.rs#L17-L48)
- [signature.rs:5-32](file://rust/crates/server/src/webhook/signature.rs#L5-L32)
- [service.rs:32-44](file://rust/crates/server/src/webhook/service.rs#L32-L44)

## Architecture Overview
Nudge integrates the webhook subsystem around three stages: ingestion, persistence, and delivery. Record events now pass through a permission boundary before being queued for webhook consumers.

```mermaid
sequenceDiagram
  participant App as "Caller"
  participant Service as "WebhookDispatcher"
  participant DB as "PostgreSQL"
  participant Masks as "Permission Masks"
  participant Queue as "Redis"
  participant Limiter as "Rate Limiter"
  participant Transport as "Outbound HTTP"
  participant Consumer as "External Webhook Endpoint"

  App->>Service: spawn_record_event_delivery(batch)
  Service->>DB: load_workspace_webhooks()
  DB-->>Service: subscriptions
  Service->>Masks: resolve RoleRecordsPermissions per webhook role
  Masks-->>Service: ReadEventMask maps
  Service->>Service: mask readable events per webhook role
  Service->>Queue: enqueue_many(events)
  Queue-->>Service: enqueued counts

  Note over Queue,Service: Delivery workers poll later

  Service->>Queue: claim_with_connection(now, lease, token)
  Queue-->>Service: claimed job

  Service->>DB: reload current subscription (revalidation)
  Service->>Limiter: admit_webhook_event(workspace, cost=1)
  Limiter-->>Service: admitted or throttled
  Service->>Transport: call_webhook(request)
  Transport->>Consumer: POST JSON with signature headers
  Consumer-->>Transport: status code
  Transport-->>Service: outcome
  Service->>Queue: finish delivered, rejected, ssrf_blocked, or retry_exhausted
```

**Diagram sources**
- [service.rs:244-307](file://rust/crates/server/src/webhook/service.rs#L244-L307)
- [service.rs:499-569](file://rust/crates/server/src/webhook/service.rs#L499-L569)
- [service.rs:717-769](file://rust/crates/server/src/webhook/service.rs#L717-L769)
- [queue.rs:215-328](file://rust/crates/server/src/webhook/queue.rs#L215-L328)
- [sender.rs:138-179](file://rust/crates/server/src/webhook/sender.rs#L138-L179)

### Control Flow Summary
1. Callers submit record or metadata event batches through the dispatcher API.
2. Subscriptions are loaded from the database and filtered by event name patterns.
3. For record events, each webhook subscription selects only records readable under its associated role using `RoleRecordsPermissions`.
4. Events not readable under the role are dropped; unreadable field values are removed from retained event snapshots.
5. Prepared jobs are deduplicated and stored in Redis with a scheduled due time.
6. Workers claim jobs, refresh their target subscription, enforce rate limits, and post HTTP requests.
7. Outcomes are logged, persisted in receipts, and either marked complete or rescheduled.

## Detailed Component Analysis

### Webhook Matching Engine
The match engine selects webhooks based on dotted operation names such as `person.created`. For a given event, it computes multiple candidate patterns and returns subscriptions whose configured operations contain any candidate.

Key behaviors:
- Exact names are preferred.
- Object-wide wildcards like `person.*` match all operations on that object.
- Operation-wide wildcards like `*.created` match created events across objects.
- Global wildcards `*.*` match everything.
- Certain events are excluded from broad wildcard expansion.
- Metadata events use separate `metadata.view.updated` style rules.

```mermaid
flowchart TD
  Start(["Compute operations_to_match"]) --> Split["Split event_name into singular and operation"]
  Split --> CheckExclusion{"Is exact name excluded?"}
  CheckExclusion -->|Yes| ReturnExact["Return only exact operation"]
  CheckExclusion -->|No| BuildPatterns["Build exact, operation-wildcard,<br/>object-wildcard, global-wildcard patterns"]
  BuildPatterns --> Filter["Filter webhooks by subscribed operations"]
  ReturnExact --> Filter
  Filter --> End(["Return matched subscriptions"])
```

**Diagram sources**
- [matching.rs:20-67](file://rust/crates/server/src/webhook/matching.rs#L20-L67)

Matching includes additional rules for metadata events. These distinguish metadata scope, metadata object, operation, broader metadata wildcard, and global wildcard.

**Section sources**
- [matching.rs:3-24](file://rust/crates/server/src/webhook/matching.rs#L3-L24)
- [matching.rs:20-123](file://rust/crates/server/src/webhook/matching.rs#L20-L123)
- [matching.rs:125-185](file://rust/crates/server/src/webhook/matching.rs#L125-L185)
- [service.rs:215-238](file://rust/crates/server/src/webhook/service.rs#L215-L238)

### Record Event Permission Boundary
The central change is that record event batches are no longer treated as universally readable by every matched webhook subscription. Instead, each webhook subscription carries an associated role through `WebhookSubscription.role_id`, and the dispatcher resolves per-role `RoleRecordsPermissions` before preparing delivery records.

#### How the permission boundary is applied
When a record event batch arrives:
1. The dispatcher finds webhooks matching the batch's event name.
2. It collects every distinct `role_id` among the matched subscriptions.
3. If no webhook has a role, the batch produces no enqueue work.
4. `permissions::webhook_record_read_access` loads workspace metadata and resolves `RoleRecordsPermissions` for each role.
5. Permissions are converted to `RecordEventMask` objects that track:
   - Field-level unreadable fields per object.
   - Row-level rule sets determining whether individual records may be read.
6. Each webhook subscription contributes only the subset of events readable under its own role.
7. Retained events have unreadable property fields masked before they become part of the queued delivery.

```mermaid
flowchart TD
  Batch(["RecordEventBatchInput"]) --> LoadWebhooks["Load workspace webhook subscriptions"]
  LoadWebhooks --> MatchEvents["Match subscriptions by event name"]
  MatchEvents --> CollectRoles["Collect distinct role_ids"]
  CollectRoles --> NoRoles{"Any roles present?"}
  NoRoles -->|No| DropAll["Drop batch silently"]
  NoRoles -->|Yes| ResolvePermissions["Resolve RoleRecordsPermissions per role"]
  ResolvePermissions --> MakeMasks["Convert to RecordEventMask per role"]
  MakeMasks --> PerRole{"For each webhook subscription"}
  PerRole --> SelectReadable["Select events readable under subscription role"]
  SelectReadable --> MaskFields["Remove unreadable fields from properties"]
  MaskFields --> Prepare["Create PreparedRecordEvent"]
  Prepare --> Admit["Apply workspace rate admission"]
  Admit --> Enqueue["Enqueue into Redis"]
```

**Diagram sources**
- [service.rs:257-307](file://rust/crates/server/src/webhook/service.rs#L257-L307)
- [dispatch.rs:477-512](file://rust/crates/server/src/webhook/dispatch.rs#L477-L512)
- [dispatch.rs:435-475](file://rust/crates/server/src/webhook/dispatch.rs#L435-L475)
- [settings.rs:64-105](file://rust/crates/server/src/permissions/settings.rs#L64-L105)
- [record.rs:251-285](file://rust/crates/server/src/events/record.rs#L251-L285)

#### What changes for webhook consumers
- A webhook may receive fewer events than in an earlier model where matched webhooks could access every record and all hidden fields.
- Unreadable fields are no longer exposed in the `properties` snapshot; only fields allowed by the role's `unreadable_fields` list remain visible.
- Row-level rules can remove records entirely when the role does not satisfy the required conditions for the given action.
- Webhooks without a role attached to their subscription are skipped for record event delivery.

This replaces the earlier expectation that matched webhooks received complete event data regardless of webhook access. The new model enforces that webhook-delivered data respects the permission boundary defined by the webhook role.

**Section sources**
- [service.rs:257-307](file://rust/crates/server/src/webhook/service.rs#L257-L307)
- [dispatch.rs:435-512](file://rust/crates/server/src/webhook/dispatch.rs#L435-L512)
- [dispatch.rs:477-512](file://rust/crates/server/src/webhook/dispatch.rs#L477-L512)
- [matching.rs:7-24](file://rust/crates/server/src/webhook/matching.rs#L7-L24)
- [record.rs:251-285](file://rust/crates/server/src/events/record.rs#L251-L285)
- [record.rs:288-311](file://rust/crates/server/src/events/record.rs#L288-L311)

### Payload Format Structure
Record events construct a structured JSON body with envelope metadata and a record snapshot.

**Envelope fields:**
| Field | Type | Meaning |
|---|---|---|
| `targetUrl` | string | Destination URL provided by the subscription |
| `eventName` | string | Dotted operation, e.g., `person.created` |
| `objectMetadata.id` | string | Internal identifier for the affected object type |
| `objectMetadata.nameSingular` | string | Object class label |
| `workspaceId` | string | Workspace owning the webhook |
| `webhookId` | string | Subscription identifier |
| `eventDate` | RFC3339 millisecond string | Server event timestamp |
| `userId` | optional string | Actor who triggered the change |
| `workspaceMemberId` | optional string | Associated workspace member |
| `record` | object | Sanitized and role-mapped record snapshot |
| `updatedFields` | optional array of strings | Changed field names, present when available |

For metadata events, `record` is replaced by an `event` field carrying the raw metadata change.

Important payload details:
- Timestamps use RFC3339 with milliseconds.
- Optional identity fields are omitted rather than set to null.
- When the event source is a webhook record itself, the `secret` field is removed from the record payload before serialization.
- Payloads are serialized once into a stable JSON string; signature computation uses this string representation.
- Records delivered through webhooks do not carry hidden fields that were masked by the webhook role's `RoleRecordsPermissions`.

```mermaid
erDiagram
  WEBHOOK_PAYLOAD {
    string targetUrl
    string eventName
    object objectMetadata
    string workspaceId
    string webhookId
    string eventDate
    string userId
    string workspaceMemberId
    object record
    string[] updatedFields
  }

  OBJECT_METADATA {
    string id
    string nameSingular
  }

  WEBHOOK_PAYLOAD ||--|| OBJECT_METADATA : "contains"
```

**Diagram sources**
- [payload.rs:26-98](file://rust/crates/server/src/webhook/payload.rs#L26-L98)
- [payload.rs:101-139](file://rust/crates/server/src/webhook/payload.rs#L101-L139)
- [payload.rs:164-188](file://rust/crates/server/src/webhook/payload.rs#L164-L188)

Record record construction prefers `properties.after` over `properties.before`, then falls back to an empty object when neither exists. Updated fields come from `properties.updatedFields` when present.

**Section sources**
- [payload.rs:5-24](file://rust/crates/server/src/webhook/payload.rs#L5-L24)
- [payload.rs:26-98](file://rust/crates/server/src/webhook/payload.rs#L26-L98)
- [payload.rs:101-139](file://rust/crates/server/src/webhook/payload.rs#L101-L139)
- [payload.rs:164-188](file://rust/crates/server/src/webhook/payload.rs#L164-L188)
- [dispatch.rs:94-160](file://rust/crates/server/src/webhook/dispatch.rs#L94-L160)

### Event Preparation and Request Building
Record event preparation derives:
- A deterministic delivery ID scoped to workspace, webhook, object, and normalized record content.
- The canonical record snapshot.
- Changed-field list.
- Identity attributes exposed in the delivery request.

Once prepared, each `(subscription, event)` pair becomes a delivery request containing:
- Target URL.
- Webhook ID.
- Event name.
- Optional secret for signing.
- Pre-serialized payload string.
- Optional delivery ID for idempotent tracking.

Batches are processed in chunks of 20 concurrent requests using a task join set. Metadata batches produce one request per webhook per event but do not include a persistent delivery ID.

**Section sources**
- [dispatch.rs:15-92](file://rust/crates/server/src/webhook/dispatch.rs#L15-L92)
- [dispatch.rs:180-256](file://rust/crates/server/src/webhook/dispatch.rs#L180-L256)
- [dispatch.rs:258-311](file://rust/crates/server/src/webhook/dispatch.rs#L258-L311)
- [dispatch.rs:477-512](file://rust/crates/server/src/webhook/dispatch.rs#L477-L512)

### Delivery Queue, Retry Logic, and Backoff
Deliveries are backed by Redis hashes, sorted sets, and Lua scripts. The design emphasizes:
- Idempotent enqueueing.
- Atomic claim, lease, release, discard, and finish operations.
- Persistent receipt state for completed deliveries.
- Exponential backoff with bounded delays.
- Maximum retry count.

**Queue constants:**

| Name | Value | Meaning |
|---|---:|---|
| `WEBHOOK_QUEUE_PREFIX` | `nudge:webhook:delivery:v1` | Namespace prefix for keys |
| `WEBHOOK_QUEUE_POLL_INTERVAL_MS` | 250 ms | Idle worker sleep between claims |
| `WEBHOOK_QUEUE_LEASE_MS` | 30,000 ms | Job lease lifetime |
| `WEBHOOK_QUEUE_RECEIPT_TTL_MS` | 7 days | Completed receipt expiry |
| `WEBHOOK_MAX_ATTEMPTS` | 4 | Hard cap on retryable attempts |
| `WEBHOOK_RETRY_INITIAL_DELAY_MS` | 1,000 ms | Base exponential base delay |
| `WEBHOOK_RETRY_MAX_DELAY_MS` | 60,000 ms | Maximum backoff delay |

**Retry decision logic:**
- Success is final.
- SSRF-blocked deliveries are never retried.
- Missing status codes are treated as potentially transient and may be retried.
- Retriable statuses are request timeouts, certain client-side server-selection errors, rate limit indicators, and server errors from 500 through 599.
- Other client error codes reject permanently.
- Attempts grow exponentially up to a capped maximum delay.
- When maximum attempts are exceeded, the job is finished with `retry_exhausted`.

```mermaid
flowchart TD
  Claim(["Claim job"]) --> AttemptCap{"Attempts >= max attempts?"}
  AttemptCap -->|Yes| FinishExhausted["Finish as retry_exhausted"]
  AttemptCap -->|No| LoadSub["Reload webhook subscription"]
  LoadSub --> Exists{"Current subscription still exists?"}
  Exists -->|No| Discard("Finish as discarded")
  Exists -->|Yes| Admit["Check workspace rate limit"]
  Admit --> Throttled{"Admitted count zero?"}
  Throttled -->|Yes| Defer["Release with short defer delay"]
  Throttled -->|No| Deliver["POST HTTP request"]
  Deliver --> Ok{"Status success?"}
  Ok -->|Yes| FinishDelivered("Finish as delivered")
  Ok -->|No| Blocked{"SSRF blocked?"}
  Blocked -->|Yes| FinishBlocked("Finish as ssrf_blocked")
  Blocked -->|No| Retryable{"Retryable outcome?"}
  Retryable -->|Yes| ReleaseRetry["Release with exponential delay, increment attempt"]
  Retryable -->|No| FinishRejected("Finish as rejected")
```

**Diagram sources**
- [service.rs:284-397](file://rust/crates/server/src/webhook/service.rs#L284-L397)
- [queue.rs:240-328](file://rust/crates/server/src/webhook/queue.rs#L240-L328)
- [queue.rs:329-411](file://rust/crates/server/src/webhook/queue.rs#L329-L411)

Key data structures:
- `QueuedWebhookJob`: serializable queued state, deliberately excluding sensitive delivery credentials and runtime lease fields from logs and payload.
- `ClaimedWebhookJob`: live execution state holding the lease token, current attempts, and temporary lease deadline.
- Delivery IDs are validated as 64 hexadecimal characters produced by hashing a materialized event material.

```mermaid
classDiagram
  class QueuedWebhookJob {
    +string id
    +string workspace_id
    +string webhook_id
    +string event_name
    +PreparedWebhookDelivery delivery
  }

  class ClaimedWebhookJob {
    +string lease_token
    +QueuedWebhookJob job
  }

  class WebhookEnqueueCounts {
    +usize enqueued
    +usize duplicates
  }

  ClaimedWebhookJob --> QueuedWebhookJob : "wraps"
```

**Diagram sources**
- [queue.rs:117-150](file://rust/crates/server/src/webhook/queue.rs#L117-L150)
- [queue.rs:167-171](file://rust/crates/server/src/webhook/queue.rs#L167-L171)
- [dispatch.rs:59-89](file://rust/crates/server/src/webhook/dispatch.rs#L59-L89)

**Section sources**
- [queue.rs:16-24](file://rust/crates/server/src/webhook/queue.rs#L16-L24)
- [queue.rs:117-171](file://rust/crates/server/src/webhook/queue.rs#L117-L171)
- [queue.rs:215-411](file://rust/crates/server/src/webhook/queue.rs#L215-L411)
- [queue.rs:421-481](file://rust/crates/server/src/webhook/queue.rs#L421-L481)

### HTTP Transport and Signature Verification
Outbound delivery uses a dedicated HTTP client:
- Content type is `application/json`.
- Default timeout is 5 seconds.
- Redirects are limited to five.
- URLs without protocol are prefixed with HTTPS.
- Logged URLs strip credentials, paths, and query strings.
- Connection failures, including SSRF protections blocking private/internal addresses, are converted into a generic transport error.

When a webhook has a secret, sender attaches:
| Header | Meaning |
|---|---|
| `X-Twenty-Webhook-Timestamp` | Milliseconds since Unix epoch |
| `X-Twenty-Webhook-Signature` | Hex-encoded HMAC-SHA256 |
| `X-Twenty-Webhook-Nonce` | Random 16-byte nonce for replay resistance |
| `X-Twenty-Webhook-Delivery-Id` | Delivery ID when present |

The signature input is constructed by concatenating:
1. The timestamp string.
2. A literal colon.
3. The exact serialized JSON payload.

```mermaid
flowchart TD
  Start(["Send webhook request"]) --> Absolute["Normalize URL to absolute form"]
  Absolute --> Authenticated{"Has webhook secret?"}
  Authenticated -->|No| Post["POST application/json body"]
  Authenticated -->|Yes| Sign["Build timestamp and HMAC-SHA256(payload)"]
  Sign --> Headers["Add signature, timestamp, nonce headers"]
  Headers --> Post
  Post --> Response{"Response received?"}
  Response -->|Ok| Outcome["Create successful delivery outcome"]
  Response -->|Error| Ssrf{"Is SSRF blocked error?"}
  Ssrf -->|Yes| SsrfOutcome["Mark ssrf_blocked and normalize message"]
  Ssrf -->|No| TransportError["Mark generic transport failed"]
```

**Diagram sources**
- [sender.rs:49-136](file://rust/crates/server/src/webhook/sender.rs#L49-L136)
- [sender.rs:138-179](file://rust/crates/server/src/webhook/sender.rs#L138-L179)
- [signature.rs:11-19](file://rust/crates/server/src/webhook/signature.rs#L11-L19)

Consumers must:
1. Verify `Content-Type` is JSON if needed.
2. Compare `X-Twenty-Webhook-Signature` computed over the exact received body using the shared secret.
3. Optionally validate timestamp freshness and nonce uniqueness against a small recent-window cache.
4. Trust the delivery ID for idempotent processing.

```mermaid
sequenceDiagram
  participant Sender as "Nudge Worker"
  participant Receiver as "Consumer Endpoint"
  Sender->>Receiver: "POST /webhook-endpoint with JSON body and signature headers"
  Receiver->>Receiver: "Compute HMAC_SHA256(secret, timestamp + ':' + body)"
  Receiver->>Receiver: "Compare computed digest with X-Twenty-Webhook-Signature"
  Receiver->>Sender: "Return 2xx on success"
```

**Diagram sources**
- [signature.rs:11-19](file://rust/crates/server/src/webhook/signature.rs#L11-L19)
- [sender.rs:138-179](file://rust/crates/server/src/webhook/sender.rs#L138-L179)

**Section sources**
- [signature.rs:5-32](file://rust/crates/server/src/webhook/signature.rs#L5-L32)
- [sender.rs:17-179](file://rust/crates/server/src/webhook/sender.rs#L17-L179)
- [sender.rs:201-463](file://rust/crates/server/src/webhook/sender.rs#L201-L463)

### Rate Limiting Mechanisms
Workspace-scoped rate limiting uses a single Redis-backed token bucket tuned for webhook calls:
- Window: 60 seconds.
- Burst capacity: 60 calls.
- Refill rate equals burst over window, producing a smooth average rate.
- Partial admission is allowed during enqueue/batch admission so downstream delivery remains fair.
- If the token bucket implementation fails, the system degrades safely by allowing requests rather than losing webhook deliveries.

A helper also produces logging properties describing whether a webhook response succeeded, the status code, URL context, webhook ID, event name, and failure reason where applicable.

**Section sources**
- [rate_limit.rs:5-13](file://rust/crates/server/src/webhook/rate_limit.rs#L5-L13)
- [rate_limit.rs:14-165](file://rust/crates/server/src/webhook/rate_limit.rs#L14-L165)
- [rate_limit.rs:167-248](file://rust/crates/server/src/webhook/rate_limit.rs#L167-L248)
- [rate_limit.rs:249-296](file://rust/crates/server/src/webhook/rate_limit.rs#L249-L296)
- [service.rs:456-569](file://rust/crates/server/src/webhook/service.rs#L456-L569)
- [service.rs:607-634](file://rust/crates/server/src/webhook/service.rs#L607-L634)

### Dispatcher Lifecycle and Entry Points
The dispatcher installs four background workers that continuously:
1. Connect to Redis.
2. Claim one job at a time.
3. Reload and revalidate the current webhook subscription.
4. Apply workspace rate limiting.
5. Make exactly one outbound request per queued delivery.
6. Persist final states and receipts.
7. Handle transient Redis or database errors with logging and reconnect loops.

Public installation and invocation helpers include:
- `install_webhook_dispatcher(pool, redis)`: creates and starts workers.
- `spawn_record_event_delivery(batch)`: enqueues a batch asynchronously.
- `spawn_metadata_event_delivery(batch)`: sends metadata batch immediately.

```mermaid
flowchart TD
  Install["Install dispatcher(pool, redis)"] --> Spawn["Spawn WEBHOOK_DELIVERY_WORKER_COUNT workers"]
  Spawn --> Loop["Each worker enters main loop"]
  Loop --> Connect["Connect to Redis queue"]
  Connect --> Claim["Claim one leased job"]
  Claim --> Process["Process: revalidate, throttle, deliver"]
  Process --> Reconnect["Reconnect after error or idle wait"]
```

**Diagram sources**
- [service.rs:717-769](file://rust/crates/server/src/webhook/service.rs#L717-L769)
- [service.rs:254-307](file://rust/crates/server/src/webhook/service.rs#L254-L307)

**Section sources**
- [service.rs:244-307](file://rust/crates/server/src/webhook/service.rs#L244-L307)
- [service.rs:499-569](file://rust/crates/server/src/webhook/service.rs#L499-L569)
- [service.rs:643-769](file://rust/crates/server/src/webhook/service.rs#L643-L769)

## Dependency Analysis

```mermaid
graph LR
  Dispatch["dispatch.rs"] --> Matching["matching.rs"]
  Dispatch --> Payload["payload.rs"]
  Dispatch --> Sender["sender.rs"]
  Dispatch -. permission boundary .-> EventsRecord["events/record.rs"]
  Service["service.rs"] --> Matching
  Service --> Dispatch
  Service --> Queue["queue.rs"]
  Service --> RateLimit["rate_limit.rs"]
  Service --> Sender
  Service -. resolves permissions .-> Settings["permissions/settings.rs"]
  Queue --> Dispatch
  Sender --> Signature["signature.rs"]
  Service -. installs .-> Mod["mod.rs"]
```

**Diagram sources**
- [mod.rs:4-12](file://rust/crates/server/src/webhook/mod.rs#L4-L12)
- [dispatch.rs:5-12](file://rust/crates/server/src/webhook/dispatch.rs#L5-L12)
- [service.rs:11-21](file://rust/crates/server/src/webhook/service.rs#L11-L21)
- [queue.rs:8-14](file://rust/crates/server/src/webhook/queue.rs#L8-L14)
- [sender.rs:7-12](file://rust/crates/server/src/webhook/sender.rs#L7-L12)

Coupling characteristics:
- The dispatcher depends on matching, payload, and sender. Record event preparation additionally depends on `RecordEventMask` and snapshot schema interfaces to apply the permission boundary.
- The service orchestrates database access, permission resolution, rate limiting, queue interaction, and direct synchronous delivery of metadata events.
- The queue encapsulates Redis layout and Lua-based atomic operations.
- Sender depends only on signature utilities for header construction.
- The module entry point centralizes public exports.

There is no visible circular import relationship among these files; the dependency flow moves toward lower-level transport, persistence, cryptography, and permission utilities.

## Performance Considerations
- **Batch-to-request growth**: Each matching webhook × event pair produces one delivery request, so large objects or many subscriptions increase memory and work linearly with that product.
- **Permission resolution cost**: The dispatcher resolves `RoleRecordsPermissions` for each distinct webhook role before queuing, adding database and metadata lookups proportional to the number of roles represented by matching webhooks.
- **Concurrent delivery chunks**: Record delivery groups outbound HTTP requests in chunks of 20, preventing unbounded concurrency spikes.
- **Worker parallelism**: Four worker threads/processes pull from the same queue, providing moderate throughput.
- **Redis Lua scripts**: Enqueue, claim, release, finish, and discard are atomic, reducing race conditions under contention.
- **Lease-and-retry model**: Jobs remain in-flight only briefly while a worker holds a lease, improving recovery after worker restarts.
- **Backoff bounds**: Delay grows exponentially but is capped to avoid excessive waiting.
- **Deduplication**: Identical delivery IDs prevent duplicate enqueueing, useful when upstream events can arrive twice.
- **Graceful degradation**: If rate limiting or queue connectivity fails, the system logs warnings or allows processing instead of failing hard, which reduces risk of lost events.

## Troubleshooting Guide

### Common Failure Symptoms and Causes
| Symptom | Likely Cause | Recommended Action |
|---|---|---|
| Endpoint never receives the event | No matching webhook subscription or incorrect operation filter | Inspect the webhook's `operations` values and confirm they include the expected dotted event name |
| Endpoint rejects the request | Signature mismatch | Verify your consumer uses the same secret, the exact JSON body, and the correct timestamp plus colon separator |
| Requests stop temporarily | Workspace rate limit exceeded | Observe warning messages indicating dropped calls; scale consumer throughput or reduce workload |
| Requests keep retrying | Transient network issue or server error | Wait for exponential backoff; check endpoint health, DNS, and upstream rate limits |
| Delivery never completes and appears stuck | Lease expired or worker crashed | Check Redis queue state, worker process availability, and queue receipts |
| Delivery ends in SSRC failure | Target resolved to internal/private address | Update webhook target to a publicly reachable URL |
| Metadata delivery fails silently on startup | Database subscription load failed | Review loader logs and workspace ID validity |
| Record events are missing under a webhook | Webhook role cannot read the record or the record was not attributable | Inspect the webhook's associated role's `RoleRecordsPermissions` and row-level access rules |
| Fields are absent from `record.properties` | The webhook role treats those fields as unreadable | Review the object-level `unreadable_fields` definition for the webhook's role |
| Webhook record with no role is ignored | The subscription's `role_id` is missing | Attach a workspace role through `roleTarget` so `load_workspace_webhooks` can return a usable role |

**Section sources**
- [dispatch.rs:486-512](file://rust/crates/server/src/webhook/dispatch.rs#L486-L512)
- [dispatch.rs:435-475](file://rust/crates/server/src/webhook/dispatch.rs#L435-L475)
- [record.rs:251-311](file://rust/crates/server/src/events/record.rs#L251-L311)

### Debugging Failed Deliveries
1. Check delivery logs emitted through the dispatcher's response logger:
   - Successful deliveries log a response event including status and confirmation.
   - Failures warn with the URL, webhook ID, event name, status when available, and normalized error.
2. Inspect Redis receipt state for completion status such as `delivered`, `rejected`, `ssrf_blocked`, or `retry_exhausted`.
3. Validate signatures locally by comparing the expected HMAC over `timestamp + ":" + body`.
4. Confirm the webhook was not deleted between enqueueing and execution; the worker reloads the subscription before sending.
5. If rate limiting is active, note the warning message that reports how many calls were dropped and the configured limit per window.
6. If a webhook role is absent, expect the matching webhook to be skipped during record event delivery preparation.

**Section sources**
- [service.rs:239-243](file://rust/crates/server/src/webhook/service.rs#L239-L243)
- [service.rs:284-397](file://rust/crates/server/src/webhook/service.rs#L284-L397)
- [queue.rs:421-481](file://rust/crates/server/src/webhook/queue.rs#L421-L481)
- [sender.rs:155-179](file://rust/crates/server/src/webhook/sender.rs#L155-L179)

### Secure Webhook Consumer Checklist
- Store the webhook secret securely, separate from endpoint configuration or version control.
- Compute `HMAC-SHA256(secret, timestamp + ":" + body)` using hex output.
- Compare using constant-time equality where possible.
- Reject responses when timestamp deviation exceeds a short threshold.
- Track recent nonces to avoid replays within a small rolling window.
- Treat missing status as potentially retryable upstream-side only after validating signature.
- Use the `X-Twenty-Webhook-Delivery-Id` header for idempotent processing of repeated deliveries.
- Account for the possibility that some fields or entire records may be absent because the webhook role does not grant read access under Nudge's permission model.

**Section sources**
- [signature.rs:5-32](file://rust/crates/server/src/webhook/signature.rs#L5-L32)
- [sender.rs:138-179](file://rust/crates/server/src/webhook/sender.rs#L138-L179)

## Conclusion
Nudge's webhook system separates concerns clearly: matching filters events by subscription patterns, the permission boundary restricts webhook-delivered records to what the webhook role can read, preparation builds safe record payloads, Redis provides durable and retryable delivery, outbound transport signs requests, and the dispatcher coordinates lifecycle and observability. Operators should configure precise operation filters, attach appropriate workspace roles to webhook subscriptions, protect targets with HMAC signature verification, monitor retry and SSRF logs, and rely on the built-in rate limiter and backoff policies to maintain stable external integrations.