# Webhook & Event System

<cite>
**Referenced Files in This Document**
- [service.rs](file://rust/crates/server/src/webhook/service.rs)
- [queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [matching.rs](file://rust/crates/server/src/webhook/matching.rs)
- [payload.rs](file://rust/crates/server/src/webhook/payload.rs)
- [sender.rs](file://rust/crates/server/src/webhook/sender.rs)
- [signature.rs](file://rust/crates/server/src/webhook/signature.rs)
- [rate_limit.rs](file://rust/crates/server/src/webhook/rate_limit.rs)
- [mod.rs](file://rust/crates/server/src/webhook/mod.rs)
- [registry.rs](file://rust/crates/server/src/events/registry.rs)
- [gate.rs](file://rust/crates/server/src/events/gate.rs)
- [payload.rs](file://rust/crates/server/src/events/payload.rs)
- [constants.rs](file://rust/crates/server/src/events/constants.rs)
- [record.rs](file://rust/crates/server/src/events/record.rs)
- [mod.rs](file://rust/crates/server/src/throttler/mod.rs)
- [main.rs](file://rust/crates/server/src/main.rs)
- [state.rs](file://rust/crates/server/src/state.rs)
- [Cargo.toml](file://rust/crates/server/Cargo.toml)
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
This document explains the webhook and event system that turns business record and metadata events into secure, reliable HTTP deliveries to external receivers. It covers how system components publish events, how those events are matched against subscriptions, how payloads are serialized and signed, how Redis-backed queueing and delivery workers handle retries and rate limits, and how the broader in-process event registry supports live streaming for the application itself.

The system is part of a Rust server using Tokio and Axum, with Postgres storing webhook subscription configuration and Redis powering durable enqueueing, leasing, retry scheduling, shared token-bucket throttling, and delivery state receipts.

## Project Structure
The webhook implementation lives under `rust/crates/server/src/webhook`, while the in-process event broadcast stream lives under `rust/crates/server/src/events`. A shared Redis-backed throttler under `rust/crates/server/src/throttler` provides token-bucket primitives reused by both API request limiting and webhook dispatch. The server bootstraps both systems through shared application state and worker installation hooks.

```mermaid
graph TB
  App["Application Process<br/>Axum Server"] --> State["AppState<br/>Postgres Pool + Redis Client"]
  App --> EventsRegistry["Event Stream Registry"]
  App --> WebhookModule["Webhook Module"]
  WebhookModule --> Dispatcher["WebhookDispatcher Worker"]
  Dispatcher --> SubscriptionStore["core.webhook Table"]
  Dispatcher --> Queue["Redis Queue"]
  Dispatcher --> Throttler["Shared Token-Bucket Throttler"]
  Throttler --> RedisTokens["Redis Scripted Buckets"]
  Dispatcher --> HttpClient["HTTP Outbound Client"]
  HttpClient --> External["External Webhook Receiver"]
```

**Diagram sources**
- [main.rs:26-57](file://rust/crates/server/src/main.rs#L26-L57)
- [state.rs:9-70](file://rust/crates/server/src/state.rs#L9-L70)
- [mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [service.rs:158-204](file://rust/crates/server/src/webhook/service.rs#L158-L204)
- [queue.rs:41-91](file://rust/crates/server/src/webhook/queue.rs#L41-L91)
- [sender.rs:75-112](file://rust/crates/server/src/webhook/sender.rs#L75-L112)
- [rate_limit.rs:23-77](file://rust/crates/server/src/webhook/rate_limit.rs#L23-L77)
- [mod.rs:1-146](file://rust/crates/server/src/throttler/mod.rs#L1-L146)

**Section sources**
- [main.rs:1-57](file://rust/crates/server/src/main.rs#L1-L57)
- [state.rs:1-70](file://rust/crates/server/src/state.rs#L1-L70)
- [Cargo.toml:1-55](file://rust/crates/server/Cargo.toml#L1-L55)

## Core Components
- **Event input models**: Record and metadata batches carry raw JSON events from business operations.
- **Subscription matching**: A rule set converts event names into matchable patterns such as exact object-operation pairs, operation-wide wildcards, object-wide wildcards, and a global wildcard.
- **Payload serialization**: The webhook payload adds envelope fields such as target URL, event name, workspace ID, webhook ID, event timestamp, optional actor IDs, sanitized record data, and optional updated field lists.
- **Signature generation**: Secrets generate HMAC-SHA256 signatures over a normalized string combining a millisecond timestamp and payload text.
- **Redis queue**: A Lua-script-driven job model tracks pending jobs, active leases, attempt counts, due times, and final receipts.
- **Delivery worker**: Background workers claim jobs, reload subscriptions, apply rate admission checks, send HTTP POSTs, and either finish or schedule retries.
- **Shared throttler**: A centralized token-bucket module exposes Redis scripts, key construction, partial-admission semantics, and reusable outcomes consumed by webhook dispatch and API rate limiting.
- **In-process event registry**: An internal registry broadcasts change-stream messages to client subscribers without involving the outbound webhook pipeline.

**Section sources**
- [dispatch.rs:17-95](file://rust/crates/server/src/webhook/dispatch.rs#L17-L95)
- [matching.rs:1-120](file://rust/crates/server/src/webhook/matching.rs#L1-L120)
- [payload.rs:7-156](file://rust/crates/server/src/webhook/payload.rs#L7-L156)
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [queue.rs:15-91](file://rust/crates/server/src/webhook/queue.rs#L15-L91)
- [service.rs:158-204](file://rust/crates/server/src/webhook/service.rs#L158-L204)
- [rate_limit.rs:1-112](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L112)
- [mod.rs:1-146](file://rust/crates/server/src/throttler/mod.rs#L1-L146)

## Architecture Overview
The outbound webhook pipeline has two flows:

1. **Publish-and-enqueue flow**: Business logic publishes a record or metadata event batch. The dispatcher loads active subscriptions for the workspace, matches them, prepares one delivery request per matching webhook-per-event pair, applies shared rate admission checks, and enqueues durable jobs when needed.
2. **Outbound delivery flow**: One or more worker processes poll the Redis queue, lease a single job, reload the current subscription snapshot, ask the shared Redis token-bucket throttler whether the workspace may emit the call, send a signed HTTP request, record success or failure, and then either complete the job or schedule it again with exponential backoff until the maximum attempts are reached.

The inbound event broadcast layer is separate: business code emits streams for the application’s WebSocket-like channels, including live record changes and metadata updates. Those streams do not directly call webhooks; they exist for real-time client UI state synchronization.

```mermaid
sequenceDiagram
  participant Caller as "Business Logic"
  participant Service as "WebhookDispatcher.dispatch_record_events"
  participant Matching as "Subscription Matcher"
  participant Rate as "Rate Limiter Adapter"
  participant Throttler as "Shared Token-Bucket Throttler"
  participant RedisQ as "Redis Queue"
  participant Worker as "WebhookDispatcher.run_worker"
  participant Sender as "HTTP Sender"
  participant Target as "External Webhook Receiver"

  Caller->>Service: Record event batch
  Service->>Matching: Load subscriptions and match event
  Matching-->>Service: Matching webhook subscriptions
  Service->>Rate: Admit event count by workspace
  Rate->>Throttler: try_consume_token_buckets
  Throttler-->>Rate: Partial or full admission
  Service->>RedisQ: Enqueue prepared delivery jobs
  Note over Service,RedisQ: Deduplication keys prevent duplicate deliveries
  Worker->>RedisQ: Claim job with lease
  Worker->>Rate: Admit webhook call by workspace
  Rate->>Throttler: Consume bucket tokens
  alt Allowed
    Worker->>Sender: Signed HTTP POST with payload
    Sender-->>Worker: Success or failure outcome
    alt Success
      Worker->>RedisQ: Finish job with delivery receipt
    else Retryable failure
      Worker->>RedisQ: Release with increased backoff delay
    else Non-retryable
      Worker->>RedisQ: Finish job as rejected
    end
  else Rate limited
    Worker->>RedisQ: Release and defer until retry window
  end
```

**Diagram sources**
- [service.rs:196-204](file://rust/crates/server/src/webhook/service.rs#L196-L204)
- [service.rs:213-404](file://rust/crates/server/src/webhook/service.rs#L213-L404)
- [rate_limit.rs:23-77](file://rust/crates/server/src/webhook/rate_limit.rs#L23-L77)
- [mod.rs:102-146](file://rust/crates/server/src/throttler/mod.rs#L102-L146)
- [queue.rs:211-394](file://rust/crates/server/src/webhook/queue.rs#L211-L394)
- [sender.rs:115-200](file://rust/crates/server/src/webhook/sender.rs#L115-L200)

**Section sources**
- [service.rs:158-404](file://rust/crates/server/src/webhook/service.rs#L158-L404)
- [main.rs:39-49](file://rust/crates/server/src/main.rs#L39-L49)

## Detailed Component Analysis

### Event Publishing and Dispatch Entry Points
The webhook subsystem exposes a module entry point that installs the background dispatcher. The server startup routine conditionally installs it after connecting to Postgres and Redis.

| Area | Behavior |
|---|---|
| Module export | `webhook::install_webhook_dispatcher` is re-exported by `webhook/mod.rs` |
| Application bootstrap | `main.rs` installs the email worker and the webhook dispatcher, then starts the HTTP server |
| Shared resources | Both workers use `AppState.core_pool` and `AppState.redis` |
| Error handling at install time | Installation returns a boolean so startup can log whether the dispatcher started successfully |

```mermaid
flowchart TD
  Start(["Server start"]) --> Connect["Connect AppState"]
  Connect --> Email["Install email worker"]
  Email --> Webhook["Install webhook dispatcher"]
  Webhook --> Routes["Build and serve routes"]
  Routes --> Exit(["Run until shutdown signal"])
```

**Diagram sources**
- [mod.rs:11-12](file://rust/crates/server/src/webhook/mod.rs#L11-L12)
- [main.rs:26-57](file://rust/crates/server/src/main.rs#L26-L57)

**Section sources**
- [mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [main.rs:1-57](file://rust/crates/server/src/main.rs#L1-L57)
- [state.rs:9-70](file://rust/crates/server/src/state.rs#L9-L70)

### Event Input Models
Record and metadata event batches are JSON-heavy structures passed through the dispatch and transformation layers before becoming webhook requests.

| Model | Purpose |
|---|---|
| `RecordEventBatchInput` | Holds the event type, workspace ID, object metadata identifiers, and a list of raw JSON record event values |
| `MetadataEventBatchInput` | Holds metadata-level events such as view or field changes, together with optional caller identity |
| `PreparedRecordEvent` | Immutable queued delivery representation derived from an input event and subscription |
| `PreparedRecordDelivery` | Serializable delivery payload including workspace, event name, timestamps, actor IDs, record, and changed fields |
| `QueuedWebhookJob` | Redis-persisted job containing delivery context plus runtime tracking fields skipped during serialization |
| `ClaimedWebhookJob` | In-memory ownership of a claimed job with its lease token |

Complexity notes:
- Preparing record events is O(`number_of_matching_webhooks × number_of_events`) because each pairing creates a separate delivery.
- Duplicate detection relies on canonicalized event content hashed into a fixed-length delivery ID.

**Section sources**
- [dispatch.rs:17-112](file://rust/crates/server/src/webhook/dispatch.rs#L17-L112)
- [queue.rs:93-170](file://rust/crates/server/src/webhook/queue.rs#L93-L170)

### Subscription Loading and Matching
Subscriptions are loaded per workspace from the `core.webhook` table. Each subscription stores the webhook identifier, target URL, list of operations, and secret. Matching uses operation names built from the event hierarchy.

Matching rules include:
- Exact match on `<object>.<operation>`
- Operation-wide wildcard `*.<operation>`
- Object-wide wildcard `<object>.*`
- Global wildcard `*.*`

A special case excludes workflow run update events from wildcards to avoid accidental broad matching. Metadata events have their own prefix-based pattern set including metadata-specific scopes.

```mermaid
flowchart TD
  Name["Event name"] --> Split["Split into object and operation"]
  Split --> Exact["Exact object.operation"]
  Split --> OpWildcard["*.operation"]
  Split --> ObjWildcard["object.*"]
  Exact --> Patterns["Patterns to check"]
  OpWildcard --> Patterns
  ObjWildcard --> Patterns
  Patterns --> Check["Check against subscribed operations"]
  Check --> Match["Matched subscriptions"]
```

**Diagram sources**
- [matching.rs:1-120](file://rust/crates/server/src/webhook/matching.rs#L1-L120)

**Section sources**
- [service.rs:132-175](file://rust/crates/server/src/webhook/service.rs#L132-L175)
- [matching.rs:1-120](file://rust/crates/server/src/webhook/matching.rs#L1-L120)

### Payload Serialization and Sanitization
The outbound payload wraps the record change in a stable envelope. Required envelope fields include:
- `targetUrl`
- `eventName`
- `objectMetadata.id` and `objectMetadata.nameSingular`
- `workspaceId`
- `webhookId`
- `eventDate` in ISO-8601 format with milliseconds and UTC timezone
- Optional `userId`
- Optional `workspaceMemberId`
- `record`: sanitized business object
- Optional `updatedFields` array

For metadata events, the envelope includes a generic `event` value instead of a structured record.

Security sanitization removes the `secret` property from webhook records when the event targets the webhook object.

```mermaid
flowchart TD
  Input["Raw event JSON"] --> Extract["Extract record and changed fields"]
  Extract --> RecordSanitize{"Is this a webhook secret event?"}
  RecordSanitize -->|Yes| RemoveSecret["Remove 'secret' from record"]
  RecordSanitize -->|No| KeepRecord["Keep record unchanged"]
  RemoveSecret --> BuildEnvelope["Build webhook envelope"]
  KeepRecord --> BuildEnvelope
  BuildEnvelope --> Serialize["JSON serialize payload"]
```

**Diagram sources**
- [dispatch.rs:114-170](file://rust/crates/server/src/webhook/dispatch.rs#L114-L170)
- [payload.rs:7-156](file://rust/crates/server/src/webhook/payload.rs#L7-L156)

**Section sources**
- [payload.rs:7-156](file://rust/crates/server/src/webhook/payload.rs#L7-L156)
- [dispatch.rs:114-170](file://rust/crates/server/src/webhook/dispatch.rs#L114-L170)

### Request Signing and Security Headers
Each outbound webhook request carries signing headers when a secret is available.

| Header | Value | Purpose |
|---|---|---|
| `X-Twenty-Webhook-Timestamp` | Current Unix millisecond string | Prevents simple replay attacks through freshness |
| `X-Twenty-Webhook-Signature` | Hex-encoded HMAC-SHA256 | Proves message integrity and authenticity |
| `X-Twenty-Webhook-Nonce` | Random hex nonce | Adds randomness per request |
| `X-Twenty-Webhook-Delivery-Id` | Delivery ID | Correlates a receiver response with processing state |

Signing material is a concatenation of timestamp, colon, and canonical JSON payload. Nonces and secrets are generated through seeded random bytes.

```mermaid
flowchart TD
  Secret["Webhook secret"] --> Signer["HMAC-SHA256"]
  TimeStamp["Timestamp"] --> Signer
  Payload["Canonical JSON payload"] --> Signer
  Signer --> Signature["Hex signature"]
  Request["HTTP POST request"] --> Headers["Add signing headers"]
  Headers --> Send["Send to target URL"]
```

**Diagram sources**
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [sender.rs:143-200](file://rust/crates/server/src/webhook/sender.rs#L143-L200)

**Section sources**
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [sender.rs:21-112](file://rust/crates/server/src/webhook/sender.rs#L21-L112)
- [sender.rs:143-200](file://rust/crates/server/src/webhook/sender.rs#L143-L200)

### Outbound Request Handling and SSRF Protection
The default HTTP client configures a redirect limit and timeout. Requests force HTTPS for relative-looking URLs, add JSON content type, include signed headers, and return an outcome object describing status, success, error text, and SSRF blocking.

Important safety measures:
- Redirects are limited rather than unrestricted.
- Timeout prevents unbounded waiting.
- Internal IP access errors are normalized and exposed as a distinct SSRF flag.
- Full URLs are redacted in debug logging; origins may be included, but sensitive payload parts are hidden.

```mermaid
flowchart TD
  Start["call_webhook"] --> EnsureURL["Normalize target URL"]
  EnsureURL --> Builder["Build POST request"]
  Builder --> AddHeaders{"Has secret?"}
  AddHeaders -->|Yes| SignHeaders["Add timestamp, signature, nonce"]
  AddHeaders -->|No| SkipSign["Skip signing headers"]
  SignHeaders --> SendReq["Send HTTP request"]
  SkipSign --> SendReq
  SendReq --> Response{"Response received?"}
  Response -->|Success| Outcome["Build success/failure outcome"]
  Response -->|Error| NormalizeError["Normalize transport or SSRF error"]
  NormalizeError --> Outcome
```

**Diagram sources**
- [sender.rs:115-200](file://rust/crates/server/src/webhook/sender.rs#L115-L200)

**Section sources**
- [sender.rs:21-112](file://rust/crates/server/src/webhook/sender.rs#L21-L112)
- [sender.rs:143-200](file://rust/crates/server/src/webhook/sender.rs#L143-L200)

### Delivery Status Tracking
Delivery outcomes are tracked through Redis job states and receipts.

| Final state | Meaning |
|---|---|
| `delivered` | Successful HTTP response in the 2xx range |
| `rejected` | Non-successful response that does not justify retry |
| `retry_exhausted` | Maximum attempts exceeded |
| `discarded` | Subscription disappeared or record is invalid |
| `ssrf_blocked` | Delivery was blocked because the target resolves to internal/private addresses |
| Receipt key | Stores final status for up to seven days |

The outcome also distinguishes between temporary network failures (including timeouts, specific 4xx codes, and all 5xx responses) and permanent failures such as non-retryable client errors.

**Section sources**
- [queue.rs:346-452](file://rust/crates/server/src/webhook/queue.rs#L346-L452)
- [sender.rs:75-142](file://rust/crates/server/src/webhook/sender.rs#L75-L142)

### Retry Logic and Exponential Backoff
Retry behavior follows bounded exponential backoff.

| Concept | Rule |
|---|---|
| Maximum attempts | Four |
| Initial delay | One second |
| Scaling | Doubles per failed attempt with exponent clamped |
| Maximum delay | One minute |
| Retryable statuses | Timeout-like cases, status 408, 425, 429, and all 500–599 responses |
| Non-retryable cases | Successful responses, transport failures marked as SSRF-blocked, and other non-matching statuses |

The worker first determines whether a delivery should trigger another attempt. If yes, it releases the job with the next backoff delay and increments the attempt counter.

```mermaid
flowchart TD
  Attempt["Attempts before delivery"] --> CanRetry{"More attempts allowed?"}
  CanRetry -->|No| Exhaust["Finish as retry exhausted"]
  CanRetry -->|Yes| Failure["Non-success outcome"]
  Failure --> RetryStatus{"Status or transport failure allows retry?"}
  RetryStatus -->|No| Reject["Finish as rejected"]
  RetryStatus -->|Yes| Backoff["Compute next delay"]
  Backoff --> Reenqueue["Release job with incremented attempt count"]
```

**Diagram sources**
- [queue.rs:420-452](file://rust/crates/server/src/webhook/queue.rs#L420-L452)
- [service.rs:318-358](file://rust/crates/server/src/webhook/service.rs#L318-L358)

**Section sources**
- [queue.rs:404-452](file://rust/crates/server/src/webhook/queue.rs#L404-L452)
- [service.rs:318-358](file://rust/crates/server/src/webhook/service.rs#L318-L358)

### Redis Queue Implementation
The queue uses Redis hashes for jobs and attempt counts, sorted sets for due time scheduling, hashes for lease tokens, and short-lived receipt keys. All critical mutations are Lua scripts to maintain consistency.

Key data structures:

| Key family | Role |
|---|---|
| `jobs` | Serialized job payload mapped by delivery ID |
| `due` | Job ID mapped by retry timestamp for scheduling |
| `attempts` | Current attempt count per job |
| `leases` | Active lease token per job |
| Receipt keys | Final delivery result stored with expiration |

Queue constants:
- Poll interval: 250 milliseconds
- Lease duration: 30 seconds
- Max attempts: four
- Receipt TTL: seven days
- Queue prefix: `nudge:webhook:delivery:v1`

```mermaid
classDiagram
  class QueuedWebhookJob {
    +string id
    +string workspace_id
    +string webhook_id
    +string event_name
    +PreparedRecordDelivery delivery
    +u32 attempts
    +QueuedWebhookState state
  }

  class ClaimedWebhookJob {
    +string lease_token
    +QueuedWebhookJob job
  }

  class RedisWebhookQueue {
    -Client client
    +enqueue_many(events) Result
    +claim_with_connection() Option~Claimed~
    +release_with_connection() Result
    +finish_with_connection() Result
  }

  RedisWebhookQueue --> QueuedWebhookJob : "serializes / validates"
  RedisWebhookQueue --> ClaimedWebhookJob : "returns claimed item"
```

**Diagram sources**
- [queue.rs:93-170](file://rust/crates/server/src/webhook/queue.rs#L93-L170)
- [queue.rs:200-452](file://rust/crates/server/src/webhook/queue.rs#L200-L452)

**Section sources**
- [queue.rs:15-91](file://rust/crates/server/src/webhook/queue.rs#L15-L91)
- [queue.rs:200-452](file://rust/crates/server/src/webhook/queue.rs#L200-L452)

### Shared Redis Token-Bucket Throttler
The common throttling subsystem lives under `throttler` and is used by the API request limiter and the webhook call limiter. It implements an atomic Redis-backed token-bucket algorithm that can admit multiple workloads together and optionally allow partial admission.

The central implementation provides:

| Element | Meaning |
|---|---|
| `TRY_CONSUME_TOKEN_BUCKETS_SCRIPT` | Single Redis Lua script that reads multiple bucket keys, refills tokens by elapsed time, computes admitted cost across all buckets, persists new bucket state, and returns `{admitted_count, exhausted_bucket_position, retry_after_ms}` |
| `TokenBucketConfig` | Bucket capacity defined as burst size, refill amount per window, and window length in milliseconds |
| `CounterScope` | Whether a bucket is scoped per workspace or globally under a server tag |
| `build_speed_bucket_key` | Deterministic key path including scope, resource type, operation type, spender type, spender identifier, and window duration |
| `throttled_cache_key` | Prefixed helper used to wrap Redis bucket keys |
| `bucket_configs_json` | Serializer for the Lua argument shape expected by the script |
| `try_consume_token_buckets` | Async wrapper that executes the Lua script with the configured keys, tokens, bucket JSON, and partial-admission flag |
| `SpeedBucketOutcome` | Parsed admission result with a convenience method for checking whether no bucket was exhausted |

The Lua script processes every bucket in order. For each bucket it reads current token and timestamp values, normalizes missing state to the configured burst capacity, calculates refilled tokens, caps them at burst, computes what can be admitted for that bucket, finds the smallest admitted cost across buckets, remembers the first exhausted bucket, and accumulates the longest required wait. If partial admission is disallowed and any bucket is exhausted, the admitted cost is reduced to zero so the whole operation fails atomically. Otherwise, it writes back updated bucket state with an expiry proportional to `burst / refill × window_ms`.

```mermaid
flowchart TD
  Call["try_consume_token_buckets(keys, cost, buckets, allow_partial)"] --> ReadBuckets["Read HMGET t,ts for each KEY"]
  ReadBuckets --> Refill["Refill tokens based on elapsed wall-clock time"]
  Refill --> ComputeAdmitted["Compute per-bucket and minimum admitted cost"]
  ComputeAdmitted --> Partial{"allowPartial == false<br/>and any exhausted bucket?"}
  Partial -->|Yes| Deny["Set admitted_cost = 0"]
  Partial -->|No| Proceed["Keep computed admitted_cost"]
  Deny --> ReturnZero["Return {0, exhaustedIndex, retryAfterMs}"]
  Proceed --> Persist["Write HSET t, ts and PEXPIRE per bucket"]
  Persist --> ReturnAll["Return {admittedCost, exhaustedIndex, retryAfterMs}"]
```

**Diagram sources**
- [mod.rs:1-146](file://rust/crates/server/src/throttler/mod.rs#L1-L146)

**Section sources**
- [mod.rs:1-146](file://rust/crates/server/src/throttler/mod.rs#L1-L146)

### Webhook-Specific Rate Limiting Adapter
The webhook package imports shared throttler utilities and adapts them to webhook-specific concerns. Its `admit_webhook_event` function:
- Uses `CounterScope::PerWorkspace` so webhooks are capped per workspace.
- Constructs a speed-bucket key with resource `WEBHOOK`, operation `WEBHOOK_CALL`, spender type `workspace`, and no spender ID.
- Wraps that key with the shared `throttled_cache_key` so throttled storage keys are prefixed consistently.
- Passes a 60-second window and a limit of 60 calls per window.
- Allows partial admission through `allow_partial = true`, so some webhook deliveries in a request batch can proceed even if others must wait.

The resulting `SpeedBucketOutcome` reports how many events were admitted and which bucket was first exhausted. When no events are requested, the adapter returns a zero-cost outcome immediately without calling Redis. The adapter also exposes helpers for counting admitted events and slicing an ordered event collection by the admitted prefix.

```mermaid
flowchart TD
  Admit["admit_webhook_event(workspace_id, requested)"] --> Zero{"requested == 0?"}
  Zero -->|Yes| AllowZero["Return zero admitted outcome"]
  Zero -->|No| BucketKey["build_speed_bucket_key + throttled_cache_key"]
  BucketKey --> Config["bucket_config_json(60_000, 60)"]
  Config --> Consume["try_consume_token_buckets(..., allow_partial=true)"]
  Consume --> Outcome["SpeedBucketOutcome"]
```

**Diagram sources**
- [rate_limit.rs:23-77](file://rust/crates/server/src/webhook/rate_limit.rs#L23-L77)
- [mod.rs:1-146](file://rust/crates/server/src/throttler/mod.rs#L1-L146)

**Section sources**
- [rate_limit.rs:1-112](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L112)
- [mod.rs:1-146](file://rust/crates/server/src/throttler/mod.rs#L1-L146)

### Event Registry and In-Process Streaming
The event registry manages per-user or per-application streaming channels for live record and metadata changes. Unlike the webhook system, this registry keeps subscriptions in process using a channel map protected by a mutex and cleans entries past their expiry timestamp.

Key responsibilities:
- Open read-write streams scoped by workspace and stream ID.
- Validate whether an incoming principal is authorized for an existing stream.
- Track query signatures so subscribers receive relevant record events.
- Emit empty payloads, object record events, metadata events, and queue job progress updates.

```mermaid
classDiagram
  class EventStreamRegistry {
    +open(workspace_id, event_stream_id, auth) Option~Receiver~
    +ttl_refresh_is_due(now_ms, last_refresh_ms) bool
    -streams HashMap
    -clock EventStreamClock
  }

  class RegisteredStream {
    +principal StreamPrincipal
    +queries HashMap
    +expires_at u64
  }

  class StreamPrincipal {
    +user_workspace_id
    +api_key_id
    +user_id
    +application_id
    +is_scoped_to_its_user() bool
    +is_authorized_for(incoming) bool
  }

  EventStreamRegistry --> RegisteredStream : "stores per stream"
  RegisteredStream --> StreamPrincipal : "scopes access"
```

**Diagram sources**
- [registry.rs:57-120](file://rust/crates/server/src/events/registry.rs#L57-L120)
- [registry.rs:142-200](file://rust/crates/server/src/events/registry.rs#L142-L200)
- [payload.rs:7-214](file://rust/crates/server/src/events/payload.rs#L7-L214)

**Section sources**
- [registry.rs:57-200](file://rust/crates/server/src/events/registry.rs#L57-L200)
- [payload.rs:7-214](file://rust/crates/server/src/events/payload.rs#L7-L214)
- [constants.rs:1-142](file://rust/crates/server/src/events/constants.rs#L1-L142)

### Business Event Emission and Workflows Integration
Business logic transforms row mutations and metadata changes into event objects for both in-process streams and, where applicable, external integrations. The recording path extracts actor information and derives mutation properties from before-and-after record snapshots.

Workflow-related broadcasting respects feature flags and restricts which properties are exposed in gated entities like workflows and workflow versions. View children are identified by metadata name and propagated with parent context.

```mermaid
flowchart TD
  Mutation["Record or metadata mutation"] --> ActorInfo["Resolve actor IDs"]
  Mutation --> BeforeAfter["Capture before and after record state"]
  BeforeAfter --> ChangeProperties["Build mutation properties"]
  ChangeProperties --> Broadcast["Broadcast through event layer"]
  Broadcast --> Streams["Live streams for clients"]
  Broadcast --> WebhookPath["Optional webhook integration"]
```

**Diagram sources**
- [record.rs:444-500](file://rust/crates/server/src/events/record.rs#L444-L500)
- [gate.rs:119-200](file://rust/crates/server/src/events/gate.rs#L119-L200)

**Section sources**
- [record.rs:1-200](file://rust/crates/server/src/events/record.rs#L1-L200)
- [record.rs:444-500](file://rust/crates/server/src/events/record.rs#L444-L500)
- [gate.rs:1-200](file://rust/crates/server/src/events/gate.rs#L1-L200)

## Dependency Analysis
The webhook package depends on:
- Postgres pool for subscription configuration
- Redis client for queueing and rate limiting
- HTTP client library for outbound delivery
- Cryptography and hashing crates for HMAC signatures, nonces, and delivery IDs
- The shared throttler module for token-bucket admission and key construction

The API rate limiter is another sibling subsystem under `api_rate_limit` that also consumes the same throttler primitives. The webhook rate limiter delegates to `throttler` instead of duplicating the Redis Lua script, key generation, or parsing logic. The broader server depends on these packages only through the dispatcher installation, the HTTP route middleware, and related helpers. The in-process event system is independent of the outbound webhook stack except through shared workspace and application concepts.

```mermaid
graph LR
  Main["main.rs"] --> State["state.rs"]
  Main --> WebhookModule["webhook/mod.rs"]
  Main --> ApiRateLimit["api_rate_limit/mod.rs"]
  WebhookModule --> Service["service.rs"]
  Service --> Matching["matching.rs"]
  Service --> Queue["queue.rs"]
  Service --> Rate["webhook/rate_limit.rs"]
  Service --> Sender["sender.rs"]
  Sender --> Signature["signature.rs"]
  Service --> Dispatch["dispatch.rs"]
  Dispatch --> WPayload["webhook/payload.rs"]
  Rate --> Throttler["throttler/mod.rs"]
  ApiRateLimit --> Throttler
  State --> EventsRegistry["events/registry.rs"]
```

**Diagram sources**
- [main.rs:1-57](file://rust/crates/server/src/main.rs#L1-L57)
- [state.rs:9-70](file://rust/crates/server/src/state.rs#L9-L70)
- [service.rs:1-45](file://rust/crates/server/src/webhook/service.rs#L1-L45)
- [queue.rs:1-45](file://rust/crates/server/src/webhook/queue.rs#L1-L45)
- [rate_limit.rs:1-12](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L12)
- [mod.rs:1-146](file://rust/crates/server/src/throttler/mod.rs#L1-L146)
- [dispatch.rs:1-17](file://rust/crates/server/src/webhook/dispatch.rs#L1-L17)

**Section sources**
- [Cargo.toml:1-55](file://rust/crates/server/Cargo.toml#L1-L55)
- [main.rs:1-57](file://rust/crates/server/src/main.rs#L1-L57)
- [rate_limit.rs:1-12](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L12)
- [mod.rs:1-146](file://rust/crates/server/src/throttler/mod.rs#L1-L146)

## Performance Considerations
- **Batch preparation complexity**: Creating delivery requests is proportional to matching webhooks and events. Applications with many webhooks per workspace should monitor subscription cardinality and event burst size.
- **Chunked outbound delivery**: Direct delivery runs in chunks to balance concurrency with resource usage.
- **Lease-based workers**: Workers poll every 250 milliseconds and hold jobs for 30 seconds, reducing lock contention and allowing safe restarts.
- **Bounded retries**: Exponential backoff caps delays at one minute and attempts at four, limiting long-tail queue growth.
- **Redis-native control**: Critical enqueue, claim, release, and finish operations run as Lua scripts, avoiding race conditions under concurrent workers.
- **Shared throttle script**: The webhook limiter and the API limiter share a single Redis Lua script through `throttler::try_consume_token_buckets`, reducing duplication and ensuring consistent token-bucket semantics across subsystems.
- **Per-workspace webhook budget**: Webhook call limiting defaults to 60 calls per 60-second window per workspace and supports partial admission, allowing subsets of a request batch to proceed under load.
- **Key scoping consistency**: Bucket keys incorporate scope, resource, operation, spender type, spender identifier, and window size so rate limits cannot accidentally collide across tenants or subsystems.
- **Connection recovery**: Workers reconnect to Redis with a small delay after connection failures, minimizing noisy error storms.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Recommended Action |
|---|---|---|
| Webhook dispatcher does not start | Missing database, Redis, or installation failure | Check application logs and verify PostgreSQL and Redis connectivity before server startup |
| No webhook deliveries for an event | Subscription does not match operation pattern | Verify webhook subscription includes exact, operation-wide, object-wide, or global matching patterns |
| Duplicate webhook deliveries seen by consumer | No deduplication at the consumer | Use `X-Twenty-Webhook-Delivery-Id` or delivery ID in your own store |
| Webhooks rate limited frequently | Workspace exceeds configured call budget | Reduce event frequency or adjust capacity at the workspace level if supported |
| Retries continue indefinitely | Incorrect classification of non-retryable status | Inspect HTTP response code; 4xx client errors are generally rejected after attempted retry logic |
| Webhook always fails with SSRF error | Target URL resolves to internal or private address | Change the webhook endpoint to a public-facing URL |
| Delivery receipt is missing | Processing crashed before finishing or TTL expired | Check Redis receipt keys; final status expires after seven days |
| Queue becomes busy | Too many retryable failures or large backlog | Investigate transient failures and reduce event bursts; check worker logs |
| Event streams drop quickly | Stream TTL exceeded or unauthorized principal | Extend client keepalive and ensure proper authorization context |
| Mixed webhook deliveries in a batch | Partial rate-limited admission succeeded for some events | Confirm that the client handles partial delivery; use `slice_admitted_events` or equivalent ordering-safe truncation |
| Redis throttler errors | Malformed Lua invocation or unexpected outcome | Verify bucket keys, bucket configs, and that the throttler script returns exactly three numeric values |

**Section sources**
- [service.rs:213-404](file://rust/crates/server/src/webhook/service.rs#L213-L404)
- [queue.rs:346-452](file://rust/crates/server/src/webhook/queue.rs#L346-L452)
- [sender.rs:21-112](file://rust/crates/server/src/webhook/sender.rs#L21-L112)
- [rate_limit.rs:23-112](file://rust/crates/server/src/webhook/rate_limit.rs#L23-L112)
- [mod.rs:102-146](file://rust/crates/server/src/throttler/mod.rs#L102-L146)

## Conclusion
The Nudge webhook and event system combines precise event subscription matching, strongly typed payload envelopes, request signing, Redis-backed durable queuing, bounded retry with exponential backoff, and a shared Redis token-bucket throttler for consistent rate limiting. Business code emits structured event batches; the webhook dispatcher decides which external webhooks care about them and schedules reliable, observable deliveries. The throttler abstracts away Redis scripting, bucket keys, and admission results so that both the webhook caller and the API request limiter reuse identical semantics rather than duplicating rate-limit state management. Meanwhile, the in-process event registry powers low-latency live streaming for the application UI. Together, these systems provide a secure, scalable foundation for external integrations and internal real-time coordination.

[No sources needed since this section summarizes without analyzing specific files]