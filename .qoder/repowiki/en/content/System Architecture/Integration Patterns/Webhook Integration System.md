# Webhook Integration System

<cite>
**Referenced Files in This Document**   
- [webhook/mod.rs](file://rust/crates/server/src/webhook/mod.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [matching.rs](file://rust/crates/server/src/webhook/matching.rs)
- [payload.rs](file://rust/crates/server/src/webhook/payload.rs)
- [queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [rate_limit.rs](file://rust/crates/server/src/webhook/rate_limit.rs)
- [sender.rs](file://rust/crates/server/src/webhook/sender.rs)
- [service.rs](file://rust/crates/server/src/webhook/service.rs)
- [signature.rs](file://rust/crates/server/src/webhook/signature.rs)
- [core schema](file://rust/baseline/core-2.61.0.sql)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Event Matching Engine](#event-matching-engine)
7. [Webhook Payload Generation](#webhook-payload-generation)
8. [Queue-Based Delivery and Retry Logic](#queue-based-delivery-and-retry-logic)
9. [Rate Limiting](#rate-limiting)
10. [Signature Verification and Security](#signature-verification-and-security)
11. [Data Model and Persistence](#data-model-and-persistence)
12. [Practical Configuration and Use Cases](#practical-configuration-and-use-cases)
13. [Performance Considerations](#performance-considerations)
14. [Troubleshooting Guide](#troubleshooting-guide)
15. [Conclusion](#conclusion)

## Introduction

The webhook integration system is an event-driven outbound messaging layer built into Nudge's server. It observes internal changes to records and metadata, converts those changes into structured webhook payloads, identifies which configured webhooks should receive the events, and delivers HTTP requests over a resilient Redis-backed queue.

At a high level:

- **Records changed:** Record lifecycle or update events are batched with object identifiers, user context, and field-level change information.
- **Metadata changed:** Metadata operations such as view index updates are dispatched through the same system.
- **Matching engine:** Subscriptions are matched against event names using exact, object-level, operation-level, and global wildcards.
- **Payload generation:** Record and metadata payloads are built from structured inputs; secret-containing fields are sanitized where needed.
- **Queue delivery:** Redis persists jobs, supports claiming and leasing, retries transient failures with exponential backoff, and limits per-workspace call throughput.
- **Security:** Outbound requests are optionally signed using HMAC-SHA256 with timestamps and nonces, and private/internal endpoint access is blocked.

This document explains each stage, including data structures, code boundaries, error handling, operational concerns, and practical configuration guidance.

**Section sources**
- [webhook/mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [service.rs:1-100](file://rust/crates/server/src/webhook/service.rs#L1-L100)

## Project Structure

The webhook system is implemented under `rust/crates/server/src/webhook`. The module exposes a public dispatcher installer and several subsystems responsible for distinct stages of event dispatching.

| Module | Responsibility |
|---|---|
| `mod.rs` | Module declarations and dispatcher installation export. |
| `service.rs` | Orchestrates loading subscriptions, dispatching batches, worker lifecycle, rate limiting, retry paths, and event spawn helpers. |
| `dispatch.rs` | Converts event batches into prepared record deliveries and HTTP delivery requests. |
| `matching.rs` | Implements wildcard matching for both record and metadata events. |
| `payload.rs` | Builds serialized payload JSON, handles record extraction, updated-field propagation, and secret sanitization. |
| `queue.rs` | Redis-backed persistent queue with atomic scripts for enqueueing, claiming, releasing, finishing, and discarding work. |
| `rate_limit.rs` | Redis token-bucket throttling implementation used by direct deliver flows. |
| `sender.rs` | HTTP client construction, SSRF protection, signature header injection, and outcome modeling. |
| `signature.rs` | HMAC signing, secret generation, nonce generation, and millisecond timestamps. |

```mermaid
graph TB
    A["Event Producer<br/>record or metadata batch"] --> B["Dispatcher Service"]
    B --> C["Matching Engine"]
    C --> D["Dispatch Pipeline"]
    D --> E["Payload Builder"]
    E --> F["Redis Queue"]
    F --> G["Delivery Workers"]
    G --> H["Rate Limiter"]
    G --> I["HTTP Sender"]
    I --> J["Webhook Target"]
```

**Diagram sources**
- [service.rs:1-100](file://rust/crates/server/src/webhook/service.rs#L1-L100)
- [dispatch.rs:201-280](file://rust/crates/server/src/webhook/dispatch.rs#L201-L280)
- [payload.rs:1-120](file://rust/crates/server/src/webhook/payload.rs#L1-L120)
- [queue.rs:1-80](file://rust/crates/server/src/webhook/queue.rs#L1-L80)
- [sender.rs:1-80](file://rust/crates/server/src/webhook/sender.rs#L1-L80)
- [signature.rs:1-40](file://rust/crates/server/src/webhook/signature.rs#L1-L40)

**Section sources**
- [webhook/mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [service.rs:1-100](file://rust/crates/server/src/webhook/service.rs#L1-L100)

## Core Components

### WebhookDispatcher

`WebhookDispatcher` is the central orchestrator. It owns:

- A PostgreSQL pool for loading active webhook subscriptions.
- A Redis client used by both the queue and the token-bucket rate limiter.
- A `RedisWebhookQueue` for durable delivery.
- An HTTP client for outbound webhook calls.

It provides:

- `dispatch_record_events` — enqueues record delivery jobs after subscription matching and preparation.
- `dispatch_metadata_events` — builds and sends metadata requests immediately without queue persistence.
- Worker loop logic that claims queued jobs, revalidates subscriptions, applies rate limiting, sends requests, and updates queue state.

```mermaid
classDiagram
    class WebhookDispatcher {
        +pool PgPool
        +redis Client
        +queue RedisWebhookQueue
        +http reqwest::Client
        +dispatch_record_events(batch)
        +dispatch_metadata_events(batch)
        +run_worker()
        +process_claimed(connection, claimed)
        +retry_claimed(connection, claimed)
    }

    class RedisWebhookQueue {
        +enqueue_many(events)
        +claim_with_connection(...)
        +release_with_connection(...)
        +finish_with_connection(...)
    }

    WebhookDispatcher --> RedisWebhookQueue : "uses"
```

**Diagram sources**
- [service.rs:100-220](file://rust/crates/server/src/webhook/service.rs#L100-L220)
- [queue.rs:120-220](file://rust/crates/server/src/webhook/queue.rs#L120-L220)

**Section sources**
- [service.rs:100-220](file://rust/crates/server/src/webhook/service.rs#L100-L220)

## Architecture Overview

The complete webhook lifecycle follows one of two primary paths.

### Record event path

Record events enter through `spawn_record_event_delivery`, which constructs a `RecordEventBatchInput`, spawns async dispatch work, loads workspace subscriptions, filters matching webhooks, prepares delivery requests, and enqueues them into Redis.

### Metadata event path

Metadata events enter through `spawn_metadata_event_delivery`, which constructs a `MetadataEventBatchInput`, loads subscriptions, transforms events directly into delivery requests, applies admission control, and sends HTTP requests synchronously through `deliver_webhook_requests`.

```mermaid
sequenceDiagram
    participant Producer as "Event Producer"
    participant Service as "Webhook Dispatcher"
    participant DB as "PostgreSQL"
    participant Queue as "Redis Queue"
    participant Worker as "Delivery Worker"
    participant RateLimit as "Rate Limiter"
    participant Sender as "HTTP Sender"
    participant Target as "External Webhook Target"

    Producer->>Service: "spawn_record_event_delivery"
    Service->>DB: "load_workspace_webhooks"
    DB-->>Service: "active subscriptions"
    Service->>Service: "find_webhooks_matching_event_name"
    Service->>Queue: "enqueue_many"
    Queue-->>Service: "enqueued counts"

    Worker->>Queue: "claim job"
    Queue-->>Worker: "claimed job"
    Worker->>DB: "reload workspace subscriptions"
    Worker->>RateLimit: "admit webhook event"
    RateLimit-->>Worker: "admitted or throttled"
    Worker->>Sender: "call_webhook"
    Sender->>Target: "POST JSON request"
    Target-->>Sender: "HTTP status"
    Sender-->>Worker: "delivery outcome"
    Worker->>Queue: "finish, reject, or retry"
```

**Diagram sources**
- [service.rs:450-600](file://rust/crates/server/src/webhook/service.rs#L450-L600)
- [queue.rs:200-420](file://rust/crates/server/src/webhook/queue.rs#L200-L420)
- [sender.rs:80-170](file://rust/crates/server/src/webhook/sender.rs#L80-L170)

**Section sources**
- [service.rs:450-600](file://rust/crates/server/src/webhook/service.rs#L450-L600)

## Detailed Component Analysis

### Dispatch Pipeline

The dispatch pipeline is responsible for turning raw internal events into transport-ready delivery requests.

Key concepts:

- `RecordEventBatchInput` groups a batch of record events for one object and workspace.
- `PreparedRecordDelivery` represents a reusable payload shape scoped to one workspace, event name, object, and record.
- `PreparedRecordEvent` adds delivery identity, webhook identity, and event identity to a delivery so it can be persisted atomically.

Important behaviors:

- Record payloads extract `after` or `before` properties, with `after` preferred when available.
- Updated field lists are propagated when present.
- Delivery IDs are deterministic and scoped to batch, workspace, webhook, event name, and canonicalized event content.
- Multiple webhook subscriptions produce multiple delivery requests per event.

```mermaid
flowchart TD
    A["RecordEventBatchInput"] --> B["Filter matching subscriptions"]
    B --> C{"For each event"}
    C --> D["Extract record properties"]
    D --> E["Sanitize secrets for webhook object"]
    E --> F["Build PreparedRecordDelivery"]
    F --> G["Create deterministic delivery ID"]
    G --> H["Build WebhookDeliveryRequest"]
    H --> I["Enqueue into Redis"]
```

**Diagram sources**
- [dispatch.rs:1-200](file://rust/crates/server/src/webhook/dispatch.rs#L1-L200)
- [dispatch.rs:201-280](file://rust/crates/server/src/webhook/dispatch.rs#L201-L280)

**Section sources**
- [dispatch.rs:1-200](file://rust/crates/server/src/webhook/dispatch.rs#L1-L200)
- [dispatch.rs:201-320](file://rust/crates/server/src/webhook/dispatch.rs#L201-L320)

### Service Orchestration

`WebhookDispatcher` implements the end-to-end flow:

1. Load active webhook subscriptions from `core.webhook`.
2. Match subscription operations against the incoming event name.
3. Build prepared record events or direct metadata requests.
4. Enqueue record deliveries.
5. For metadata deliveries, admit requests through the token bucket and send them directly.
6. Worker consumers claim, validate, throttle, send, and reconcile outcomes.

Error cases include:

- Invalid workspace ID format.
- Database load failure.
- Redis connection errors during enqueue or claim.
- Subscription removal or renaming before delivery.
- Rate limiter unavailability, which degrades to allowing deliveries rather than dropping them.

**Section sources**
- [service.rs:1-220](file://rust/crates/server/src/webhook/service.rs#L1-L220)
- [service.rs:450-873](file://rust/crates/server/src/webhook/service.rs#L450-L873)

## Event Matching Engine

The matching engine determines whether a webhook subscription should process an event name.

Subscription model:

| Field | Meaning |
|---|---|
| `id` | Unique webhook identifier. |
| `target_url` | Destination endpoint. |
| `operations` | Set of subscribed pattern strings. |
| `secret` | HMAC signing secret stored securely in the database. |

Record event patterns support four matching scopes:

1. Exact match: `object.operation`.
2. Operation-level wildcard: `*.operation`.
3. Object-level wildcard: `object.*`.
4. Global wildcard: `*.*`.

Metadata events use a different matching space:

1. Exact: `metadata.{name}.{operation}`.
2. Metadata object wildcard: `metadata.{name}.*`.
3. Metadata operation wildcard: `metadata.*.{operation}`.
4. Metadata global wildcard: `metadata.*.*`.
5. Global wildcard: `*.*`.

An important exception exists for `workflowRun.updated`: its wildcard expansion is disabled, so only an explicit subscription to that exact event matches it.

```mermaid
flowchart TD
    Start["Event Name"] --> Split["Split into object and operation"]
    Split --> Compute["Compute matching patterns"]
    Compute --> Special{"Special case?"}
    Special -->|workflowRun.updated| ExactOnly["Use exact event only"]
    Special -->|Other| Wildcards["Add wildcard patterns"]
    ExactOnly --> Match["Compare against subscription operations"]
    Wildcards --> Match
    Match --> Result["Return matching webhooks"]
```

**Diagram sources**
- [matching.rs:1-120](file://rust/crates/server/src/webhook/matching.rs#L1-L120)

Complexity considerations:

- Matching is linear over subscribed webhooks and comparison patterns.
- Operations are stored as vector strings and compared using set containment checks.
- Matching does not perform regex evaluation, keeping overhead low.

**Section sources**
- [matching.rs:1-120](file://rust/crates/server/src/webhook/matching.rs#L1-L120)

## Webhook Payload Generation

### Record Payload Shape

A record webhook payload contains:

- `targetUrl`
- `eventName`
- `objectMetadata.id`
- `objectMetadata.nameSingular`
- `workspaceId`
- `webhookId`
- `eventDate` in RFC 3339 with millisecond precision
- `userId` (optional)
- `workspaceMemberId` (optional)
- `record`
- `updatedFields` (optional)

Record values are extracted from event properties, preferring `after`; if absent, `before` is used. Fields considered sensitive are removed from webhook records when the affected object is itself `webhook`.

### Metadata Payload Shape

Metadata payloads contain:

- `targetUrl`
- `eventName`
- `workspaceId`
- `webhookId`
- `eventDate`
- `userId` (optional)
- `apiKeyId` (optional)
- `event`

This design keeps metadata events generic enough to represent metadata mutation types while still including context such as workspace identity and calling principal.

```mermaid
flowchart LR
    A["Record Event"] --> B["Properties After or Before"]
    B --> C["Extract Record Object"]
    C --> D{"Is Webhook Object?"}
    D -->|Yes| E["Remove Secret Field"]
    D -->|No| F["Keep Original Record"]
    E --> G["Serialize Payload"]
    F --> G
    G --> H["Optional Updated Fields"]
```

**Diagram sources**
- [payload.rs:1-180](file://rust/crates/server/src/webhook/payload.rs#L1-L180)

**Section sources**
- [payload.rs:1-180](file://rust/crates/server/src/webhook/payload.rs#L1-L180)
- [payload.rs:180-266](file://rust/crates/server/src/webhook/payload.rs#L180-L266)

## Queue-Based Delivery and Retry Logic

The delivery queue uses Redis with five core key families:

| Key Family | Purpose |
|---|---|
| `nudge:webhook:delivery:v1:jobs` | Job payloads. |
| `nudge:webhook:delivery:v1:due` | Sorted set of delayed delivery times. |
| `nudge:webhook:delivery:v1:attempts` | Attempt counters per job. |
| `nudge:webhook:delivery:v1:leases` | Lease tokens mapping to job IDs. |
| `nudge:webhook:delivery:v1:receipt:{delivery_id}` | Delivery receipts with expiration TTL. |

Atomic Lua scripts govern:

- Enqueuing duplicate-safe jobs.
- Claiming the next due job.
- Releasing a job with optional attempt increment.
- Finalizing delivery receipts.
- Discarding invalid leases.

Queue constants define behavior:

| Constant | Value | Meaning |
|---|---:|---|
| Poll interval | 250 ms | Idle workers pause briefly between claims. |
| Lease duration | 30,000 ms | Work item lease lifetime. |
| Receipt TTL | 7 days | Successful delivery receipt retention period. |
| Maximum attempts | 4 | Total allowed delivery attempts. |
| Initial retry delay | 1,000 ms | First delay boundary. |
| Maximum retry delay | 60,000 ms | Backoff cap. |

### Retry Policy

Retries apply only to non-successful outcomes and are excluded for:

- Successful responses.
- SSRF-blocked requests.

Retryable HTTP statuses include:

- Connection timeouts or equivalent server-side issues.
- `408` Request Timeout.
- `425` Too Early.
- `429` Too Many Requests.
- Any `5xx` server error.

Delays grow exponentially:

- Attempt 0 → 1,000 ms
- Attempt 1 → 1,000 ms
- Attempt 2 → 2,000 ms
- Attempt 3 → 4,000 ms
- Attempt 4+ → up to 60,000 ms

After reaching the maximum attempts, the final state is marked `retry_exhausted`.

```mermaid
flowchart TD
    Start["Claimed Job"] --> CheckAttempts{"Attempts >= Max Attempts?"}
    CheckAttempts -->|Yes| FinishExhausted["Finish as retry_exhausted"]
    CheckAttempts -->|No| LoadSubs["Reload Subscriptions"]
    LoadSubs --> Valid{"Subscription Still Exists?"}
    Valid -->|No| FinishDiscarded["Finish as discarded"]
    Valid -->|Yes| RateLimit["Apply Rate Limiter"]
    RateLimit --> Throttled{"Throttled?"}
    Throttled -->|Yes| ReleaseDeferred["Release deferred"]
    Throttled -->|No| Send["Send HTTP Request"]
    Send --> Success{"Successful Response?"}
    Success -->|Yes| FinishDelivered["Finish as delivered"]
    Success -->|No| Ssrf{"SSRF Blocked?"}
    Ssrf -->|Yes| FinishSSRF["Finish as ssrf_blocked"]
    Ssrf -->|No| Retryable{"Retryable Outcome?"}
    Retryable -->|Yes| Backoff["Exponential Backoff"]
    Retryable -->|No| FinishRejected["Finish as rejected"]
```

**Diagram sources**
- [queue.rs:80-300](file://rust/crates/server/src/webhook/queue.rs#L80-L300)
- [service.rs:450-600](file://rust/crates/server/src/webhook/service.rs#L450-L600)

**Section sources**
- [queue.rs:1-200](file://rust/crates/server/src/webhook/queue.rs#L1-L200)
- [queue.rs:200-600](file://rust/crates/server/src/webhook/queue.rs#L200-L600)
- [service.rs:450-600](file://rust/crates/server/src/webhook/service.rs#L450-L600)

## Rate Limiting

The rate limiter implements a distributed token bucket held in Redis. Its default policy applies to webhook calls at the workspace level:

- Window: 60 seconds.
- Burst limit: 60 calls per window.
- Refill strategy aligned with burst and window.

The Lua script computes available tokens per bucket, admits requested costs, optionally rejects partial admission, and sets appropriate expiry to avoid lost keys.

When the token bucket is unavailable, the service logs degraded usage enforcement but allows deliveries to proceed rather than blocking normal operation.

The metadata delivery path applies admission before sending requests. For asynchronous record queue deliveries, individual attempts also pass through the rate limiter during processing.

```mermaid
flowchart TD
    A["Admit Request"] --> B["Build Workspace Speed Bucket Key"]
    B --> C["Execute Token Bucket Script"]
    C --> D{"Admission Result"}
    D -->|Tokens Available| E["Deduct Tokens and Allow"]
    D -->|No Tokens| F["Set Retry-After Interval"]
    E --> G["Proceed With Delivery"]
    F --> H["Delay or Drop Request"]
```

**Diagram sources**
- [rate_limit.rs:1-200](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L200)
- [rate_limit.rs:200-380](file://rust/crates/server/src/webhook/rate_limit.rs#L200-L380)

**Section sources**
- [rate_limit.rs:1-200](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L200)
- [service.rs:600-750](file://rust/crates/server/src/webhook/service.rs#L600-L750)

## Signature Verification and Security

### Outbound Signatures

When a webhook has a secret, the sender includes:

| Header | Content |
|---|---|
| `X-Twenty-Webhook-Timestamp` | Current time in epoch milliseconds. |
| `X-Twenty-Webhook-Signature` | Hex-encoded HMAC-SHA256 over timestamp and payload body. |
| `X-Twenty-Webhook-Nonce` | Random hexadecimal value to prevent replay reuse. |
| `X-Twenty-Webhook-Delivery-Id` | Stable delivery identifier. |

The signature input is constructed by concatenating:

1. Timestamp string.
2. Literal colon separator.
3. Exact delivered JSON payload.

Secrets are generated using 32 random bytes converted to hex, producing a 64-character secret string. Nonces are 16 random bytes as hex.

### Endpoint Security

Outbound delivery uses:

- Default HTTP client with limited redirects.
- 5-second request timeout.
- SSRF blocking detection based on downstream error messages indicating private or internal IP resolution.
- URL normalization to ensure absolute protocols; missing schemes default to HTTPS.

The HTTP client redacts credentials, query strings, and opaque portions when generating logging output.

```mermaid
sequenceDiagram
    participant Sender as "Webhook Sender"
    participant Signature as "HMAC SHA256"
    participant Network as "HTTP Transport"
    participant Receiver as "Webhook Receiver"

    Sender->>Signature: "Generate signature(timestamp, payload)"
    Signature-->>Sender: "hex signature"
    Sender->>Network: "POST target URL<br/>JSON body<br/>Signed headers"
    Network-->>Receiver: "Deliver request"
    Receiver->>Receiver: "Validate timestamp, nonce, signature"
```

**Diagram sources**
- [signature.rs:1-40](file://rust/crates/server/src/webhook/signature.rs#L1-L40)
- [sender.rs:80-170](file://rust/crates/server/src/webhook/sender.rs#L80-L170)

**Section sources**
- [signature.rs:1-40](file://rust/crates/server/src/webhook/signature.rs#L1-L40)
- [sender.rs:1-170](file://rust/crates/server/src/webhook/sender.rs#L1-L170)

## Data Model and Persistence

The webhook configuration is stored in the `core.webhook` table.

### `core.webhook` Schema Summary

| Column | Type | Purpose |
|---|---|---|
| `id` | UUID | Primary key. |
| `targetUrl` | Text | Destination endpoint. |
| `operations` | Array of text | Subscribed operation patterns; defaults to `*.*`. |
| `description` | Nullable text | Human-readable note. |
| `secret` | Text | Signing secret required for webhook security. |
| `workspaceId` | UUID | Scoped tenant owner. |
| `createdAt` | Timestamp | Creation time. |
| `updatedAt` | Timestamp | Update time. |
| `deletedAt` | Nullable timestamp | Soft-delete indicator. |
| `universalIdentifier` | UUID | Additional unique identity. |

Active subscriptions are selected by filtering out rows where `deletedAt` is set. Deletion cascades to associated workspace resources because the foreign key deletes via `ON DELETE CASCADE`.

Operational notes:

- Subscriptions are loaded per workspace.
- A workspace must be a valid UUID before the database is queried.
- If a subscription disappears or no longer matches an event during delivery, the queued job is completed as `discarded`.

```mermaid
erDiagram
  WORKSPACE {
    uuid id PK
    timestamp created_at
    timestamp updated_at
  }

  WEBHOOK {
    uuid id PK
    varchar target_url
    text[] operations
    varchar description
    varchar secret
    uuid workspace_id FK
    timestamp created_at
    timestamp updated_at
    timestamp deleted_at
    uuid universal_identifier
  }

  WORKSPACE ||--o{ WEBHOOK : "has"
```

**Diagram sources**
- [core schema:2551-2564](file://rust/baseline/core-2.61.0.sql#L2551-L2564)
- [core schema:6097-6101](file://rust/baseline/core-2.61.0.sql#L6097-L6101)

**Section sources**
- [core schema:2551-2564](file://rust/baseline/core-2.61.0.sql#L2551-L2564)
- [core schema:3479-3485](file://rust/baseline/core-2.61.0.sql#L3479-L3485)
- [core schema:6097-6101](file://rust/baseline/core-2.61.0.sql#L6097-L6101)

## Practical Configuration and Use Cases

### Webhook Configuration Model

To configure a webhook endpoint, you create a row in `core.webhook` with:

- A valid workspace UUID.
- A destination URL.
- One or more operation patterns.
- A strong signing secret.

The default operation list permits all record events. Operators can restrict delivery to specific objects and operations.

Recommended operation patterns:

| Pattern | Scope | Example Use |
|---|---|---|
| `person.created` | Specific object and event | Create-only notifications. |
| `person.updated` | Field changes or updates | CRM updates or audit logging. |
| `person.deleted` | Removal lifecycle | Cleanup synchronization. |
| `person.*` | All person actions | Person-domain integrations. |
| `*.created` | Creation events across objects | Broad creation pipelines. |
| `*.*` | All supported events | General-purpose observability targets. |

### Recommended Practices

- Store secrets using a secrets manager and persist only derived or encrypted forms where possible.
- Prefer narrow operation subscriptions instead of `*.*` unless collecting comprehensive audit trails.
- Validate webhook endpoints from controlled environments.
- Treat every webhook endpoint as a trusted consumer that should still perform independent validation.

### Common Use Cases

#### CRM Notifications

Use `person.created`, `person.updated`, and `person.deleted` to keep an external CRM in sync with Nudge contact data. Filter updates to only meaningful records and inspect `updatedFields` when available to reduce unnecessary writes.

#### Audit Log Forwarding

Use a broad subscription like `*.*` or `metadata.*.*` when forwarding structural and user-triggered mutations to centralized logging systems. Combine with authentication and TLS inspection on the receiving side.

#### Workflow Triggering

Use metadata events such as view updates when workflow engines watch structured metadata state changes. Remember that some events such as `workflowRun.updated` bypass wildcard matching and require explicit subscriptions.

#### Data Enrichment

Use `person.updated` or other domain events to enrich records in analytics stores or search indexes. Apply idempotency policies because retries may recreate identical payloads.

[No sources needed since this section provides configuration and use-case guidance grounded in previously analyzed files]

## Performance Considerations

### Throughput and Concurrency

- Direct metadata delivery sends all admitted requests concurrently using chunked tasks.
- Chunk size for concurrent delivery is 20 requests.
- Record delivery is persisted first, then processed by four delivery workers.
- Redis scripts provide atomic enqueue and claim semantics.

### Latency Characteristics

- Poll interval is 250 ms, so workers do not spin aggressively.
- Initial HTTP timeout is 5 seconds.
- Queue delays grow with retries but are capped at 60 seconds.
- Successful receipts are retained for seven days, supporting post-delivery investigation.

### Bottleneck Awareness

- PostgreSQL lookups per attempted delivery add latency for every claim.
- Redis network round trips occur for both queue operations and rate-limit checks.
- Large record payloads increase serialization cost and network bandwidth.
- Excessive `*.*` subscriptions multiply outgoing requests.

### Optimization Recommendations

- Keep operation subscriptions narrowly scoped.
- Avoid sending large binary blobs inside webhooks.
- Use `updatedFields` selectively in downstream consumers.
- Monitor Redis latency and PostgreSQL subscription reload frequency.
- Separate high-volume and low-volume webhook targets.
- Scale receiver endpoints independently rather than scaling webhook producers indiscriminately.

[No sources needed since this section provides general performance guidance grounded by previously cited modules]

## Troubleshooting Guide

### No Webhook Delivered

Check the following:

1. The webhook is active (`deletedAt` is null).
2. The event name matches one of the subscription's operations.
3. The workspace ID is valid.
4. For metadata workflows, verify explicit subscriptions for special events.

Relevant paths:

- `load_workspace_webhooks` validates workspace ID format before querying the database.
- `compute_webhook_operations_to_match` controls wildcard expansion rules.
- `current_subscription` performs delivery-time revalidation, completing jobs as `discarded` when a target no longer matches.

**Section sources**
- [service.rs:160-220](file://rust/crates/server/src/webhook/service.rs#L160-L220)
- [matching.rs:1-90](file://rust/crates/server/src/webhook/matching.rs#L1-L90)
- [queue.rs:350-420](file://rust/crates/server/src/webhook/queue.rs#L350-L420)

### Webhook Always Retries

Likely causes:

- The receiver returns 408, 425, 429, or any 5xx status.
- The HTTP transport fails without a successful response.
- The receiver is overloaded and rate-limits deliveries.
- The receiver drops connections or responds slowly.

Inspect outcomes through delivery states:

- `delivered`: successful HTTP response.
- `rejected`: successful response with a non-retryable status.
- `retry_exhausted`: maximum attempts reached.
- `ssrf_blocked`: request resolved to a private or internal address.
- `discarded`: subscription no longer exists or no longer matches.

**Section sources**
- [queue.rs:500-600](file://rust/crates/server/src/webhook/queue.rs#L500-L600)
- [sender.rs:120-170](file://rust/crates/server/src/webhook/sender.rs#L120-L170)

### Signature Validation Failed

Common problems:

- Missing or incorrect secret on the receiver.
- Timestamp drift beyond acceptable window.
- Different payload representation due to formatting differences.
- Nonce already used if replay protection is enforced.
- The received signature was not computed over the exact body sent.

Validation contract:

- Input is `timestamp + ":" + payload_json`.
- Algorithm is HMAC-SHA256.
- Output is hex-encoded.

**Section sources**
- [signature.rs:1-40](file://rust/crates/server/src/webhook/signature.rs#L1-L40)
- [payload.rs:240-266](file://rust/crates/server/src/webhook/payload.rs#L240-L266)

### Delivery Is Throttled

If too many webhook calls are made in a minute for a workspace, excess calls may be dropped or delayed. Look for throttling warnings and confirm that receivers are honoring expected rates. Rate limiter unavailability degrades to permit delivery rather than fail closed.

**Section sources**
- [rate_limit.rs:200-380](file://rust/crates/server/src/webhook/rate_limit.rs#L200-L380)
- [service.rs:600-750](file://rust/crates/server/src/webhook/service.rs#L600-L750)

### SSRF Blocked

Endpoints resolving to local, link-local, cloud metadata, or internal IPs are blocked. Configure your webhook receiver publicly, use proper domain names, and avoid exposing Nudge infrastructure endpoints through third-party proxy URLs.

**Section sources**
- [sender.rs:1-120](file://rust/crates/server/src/webhook/sender.rs#L1-L120)

### Monitoring and Observability

Use these signals for operational monitoring:

- `webhook responded` for successful deliveries.
- `webhook call failed` for unsuccessful deliveries.
- Dropped-call warnings showing workspace, count, and rate limits.
- Warning messages about redis queue or speed-bucket failures.
- Receipt retention for investigating last-known delivery status.

Recommended dashboard metrics:

- Delivery success rate.
- Retry exhaustion rate.
- SSRF block rate.
- Average claim-to-send latency.
- Redis queue depth and claim latency.
- Per-workspace call volume versus rate limits.

**Section sources**
- [service.rs:220-330](file://rust/crates/server/src/webhook/service.rs#L220-L330)

## Conclusion

Nudge's webhook integration system separates concerns across matching, payload generation, durability, delivery, rate limiting, and security. Its strength lies in deterministic delivery identities, Redis-backed retry resilience, careful subscription revalidation, and signed outbound requests with SSRF protection.

For reliable integrations:

- Define precise subscription patterns.
- Preserve signing secrets securely.
- Build idempotent webhook receivers.
- Inspect payloads carefully and guard secrets.
- Monitor queue health, delivery outcomes, throttling, and SSRF blocks.
- Treat retries as expected behavior and plan consumer-side deduplication accordingly.