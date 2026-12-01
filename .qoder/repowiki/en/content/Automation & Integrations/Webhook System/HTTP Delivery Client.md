# HTTP Delivery Client

<cite>
**Referenced Files in This Document**
- [sender.rs](file://rust/crates/server/src/webhook/sender.rs)
- [rate_limit.rs](file://rust/crates/server/src/webhook/rate_limit.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [queue.rs](file://rust/crates/server/src/webhook/queue.rs)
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
This document explains Nudge’s webhook delivery pipeline focused on the HTTP webhook delivery client and its rate limiting mechanisms. It covers:

- The `WebhookDeliveryRequest` data shape, including target URL, subscription identifiers, event payload, optional secret, and delivery identity.
- How `call_webhook` prepares, signs, sends, classifies, and reports webhook deliveries.
- URL normalization, JSON content type, signing headers, timeout configuration, redirect limits, and private/internal IP protection for webhook requests.
- Redis-backed per-workspace token-bucket admission controlling both queued and metadata deliveries.
- Error classification distinguishing network failures, HTTP status failures, and SSRF-blocked requests.
- Queue behavior showing that HTTP delivery failures are recorded as rejected jobs after a single call, without outcome-based retry gating.
- Webhook consumer implementation guidance covering receipt handling, signature verification over payloads that may contain `eventId`, idempotency, retry semantics, and response status codes.

## Project Structure
The relevant code spans several webhook subsystems:

| Layer | Responsibility | Key files |
|---|---|---|
| Payload preparation | Builds record and metadata payloads, derives delivery IDs, normalizes events | `webhook/dispatch.rs` |
| HTTP sender | Builds outbound POST requests, signs payloads, inspects responses | `webhook/sender.rs` |
| Admission control | Token-bucket limits per workspace using Lua scripts in Redis | `webhook/rate_limit.rs` |
| Delivery queue | Enqueues, claims, leases, retries, discards, and records receipts | `webhook/queue.rs` |
| Service dispatch | Matches subscriptions, applies rate limits, processes queued or direct calls, logs outcomes | `webhook/service.rs` |
| Signing helpers | Generates signatures, timestamps, nonces, and header constants | `webhook/signature.rs` |

```mermaid
graph TB
    Dispatcher["Service dispatcher"] --> RateLimiter["Per-workspace admission<br/>Redis token bucket"]
    Dispatcher --> QueueWorker["Queue worker"]
    QueueWorker --> Sender["HTTP sender.call_webhook"]
    QueueWorker --> MetadataDirect["Metadata direct delivery"]
    MetadataDirect --> Sender
    Sender --> Http["reqwest HTTP client<br/>policy + redirects + timeout"]
    Http --> Target["External webhook endpoint"]
```

**Diagram sources**
- [service.rs:270-404](file://rust/crates/server/src/webhook/service.rs#L270-L404)
- [service.rs:409-460](file://rust/crates/server/src/webhook/service.rs#L409-L460)
- [queue.rs:306-422](file://rust/crates/server/src/webhook/queue.rs#L306-L422)
- [rate_limit.rs:201-306](file://rust/crates/server/src/webhook/rate_limit.rs#L201-L306)
- [sender.rs:13-25](file://rust/crates/server/src/webhook/sender.rs#L13-L25)

**Section sources**
- [dispatch.rs:36-105](file://rust/crates/server/src/webhook/dispatch.rs#L36-L105)
- [sender.rs:55-110](file://rust/crates/server/src/webhook/sender.rs#L55-L110)
- [queue.rs:35-137](file://rust/crates/server/src/webhook/queue.rs#L35-L137)
- [service.rs:244-404](file://rust/crates/server/src/webhook/service.rs#L244-L404)
- [rate_limit.rs:1-60](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L60)

## Core Components

### `WebhookDeliveryRequest`
The struct passed into the webhook sender describes one outbound delivery attempt. Its fields have the following responsibilities:

| Field | Type | Purpose |
|---|---|---|
| `target_url` | String | Destination URL; normalized before sending so missing schemes receive `https://` |
| `webhook_id` | String | Subscription identifier used for correlation |
| `event_name` | String | Domain event name such as a record or metadata operation |
| `secret` | `Option<String>` | Optional webhook signing secret attached when building record or metadata requests |
| `payload_json` | String | Pre-serialized JSON request body containing the webhook envelope |
| `delivery_id` | `Option<String>` | Optional unique delivery identifier sent as an HTTP header |

Record deliveries set `delivery_id` deterministically. Metadata deliveries do not include a delivery ID.

`Debug` representations redact sensitive values such as the target URL, secret, payload body, and error messages.

```mermaid
classDiagram
    class WebhookDeliveryRequest {
        +String target_url
        +String webhook_id
        +String event_name
        +Option~String~ secret
        +String payload_json
        +Option~String~ delivery_id
    }
```

**Diagram sources**
- [sender.rs:55-95](file://rust/crates/server/src/webhook/sender.rs#L55-L95)

**Section sources**
- [sender.rs:55-95](file://rust/crates/server/src/webhook/sender.rs#L55-L95)
- [dispatch.rs:46-105](file://rust/crates/server/src/webhook/dispatch.rs#L46-L105)
- [dispatch.rs:289-316](file://rust/crates/server/src/webhook/dispatch.rs#L289-L316)

### `WebhookDeliveryOutcome`
The sender wraps every delivery result, including successful responses, network errors, and blocked SSRF requests. Its important fields are:

| Field | Meaning |
|---|---|
| `url` | Redacted origin of the target URL for safe logging |
| `webhook_id` | Subscription identifier |
| `event_name` | Event name |
| `status` | HTTP status code when available |
| `success` | Whether the status was in the 2xx range |
| `error` | Safe error message if the delivery failed |
| `ssrf_blocked` | Whether the failure came from an internal/private address policy block |

Success is determined strictly from HTTP status: only codes 200–299 are treated as successful. The `event_log_error` method returns a standardized “internal/IP address … not allowed” message when SSRF blocking is detected, keeping logs free of raw policy diagnostics.

```mermaid
classDiagram
    class WebhookDeliveryOutcome {
        +String url
        +String webhook_id
        +String event_name
        +Option~u16~ status
        +bool success
        +Option~String~ error
        +bool ssrf_blocked
        +event_log_error()
    }
```

**Diagram sources**
- [sender.rs:96-148](file://rust/crates/server/src/webhook/sender.rs#L96-L148)

**Section sources**
- [sender.rs:96-148](file://rust/crates/server/src/webhook/sender.rs#L96-L148)

## Architecture Overview
Nudge provides two delivery paths:

### Queued Record Deliveries
1. Record events are transformed into `PreparedRecordEvent` objects with deterministic delivery IDs.
2. Jobs are enqueued into a Redis-backed queue.
3. A background worker claims jobs, loads the matching subscription, checks per-workspace admission, then builds and sends one `WebhookDeliveryRequest`.
4. Success finishes the job. SSRF blocks mark it rejected with a specialized status. Other failures finish the job as rejected immediately without further retry based on the HTTP result.
5. Transient worker problems (such as Redis claim errors) can trigger limited requeueing with bounded exponential backoff.

### Direct Metadata Deliveries
1. Metadata events are converted into `WebhookDeliveryRequest` objects without a delivery ID.
2. Requests go through per-workspace admission.
3. They are sent directly via the shared HTTP client.
4. Outcomes are logged and returned to the caller. Failed HTTP calls do not automatically resubmit metadata events to the queue.

```mermaid
sequenceDiagram
    participant Consumer as "Webhook consumer"
    participant Service as "Service dispatcher"
    participant Limiter as "Rate limiter"
    participant Queue as "Delivery queue"
    participant Worker as "Queue worker"
    participant Sender as "Sender.call_webhook"
    participant Target as "Target endpoint"

    Consumer->>Service: "Record or metadata event batch"
    Service->>Limiter: "Admit per workspace"
    Limiter-->>Service: "Admitted count"
    alt Record events
        Service->>Queue: "Enqueue PreparedRecordEvent"
        Queue->>Worker: "Claim due job"
        Worker->>Limiter: "Admit delivery"
        Limiter-->>Worker: "Allow or throttle"
        Worker->>Sender: "Send WebhookDeliveryRequest"
    else Metadata events
        Service->>Sender: "Send WebhookDeliveryRequest"
    end
    Sender->>Target: "POST JSON"
    Target-->>Sender: "Response or transport error"
    Sender-->>Worker: "WebhookDeliveryOutcome"
    Worker-->>Queue: "Finish delivered, rejected, or ssrf_blocked"
```

**Diagram sources**
- [service.rs:270-404](file://rust/crates/server/src/webhook/service.rs#L270-L404)
- [service.rs:409-460](file://rust/crates/server/src/webhook/service.rs#L409-L460)
- [dispatch.rs:359-385](file://rust/crates/server/src/webhook/dispatch.rs#L359-L385)
- [queue.rs:306-422](file://rust/crates/server/src/webhook/queue.rs#L306-L422)

## Detailed Component Analysis

### URL Normalization and Transport Construction
Before making the outgoing request, `call_webhook` normalizes `target_url`:

- Leading and trailing whitespace is trimmed.
- If the value already starts with `http://` or `https://`, it is kept unchanged.
- Otherwise, `https://` is prefixed automatically.

The request is built with:

- Method: POST
- Content type: `application/json`
- Body: serialized `payload_json`
- Timeout: 5 seconds (`WEBHOOK_REQUEST_TIMEOUT_MS`)
- Redirect limit: 5 hops (`WEBHOOK_MAX_REDIRECTS`)

These defaults come from the webhook sender’s own reqwest client. SSRF-style private/internal IP detection is performed by inspecting transport errors whose message contains both an “internal IP address” marker and the “not allowed” denial marker; such messages are classified as SSRF-blocked even though the webhook sender does not directly wrap the SecureHttpClient.

```mermaid
flowchart TD
    Start(["Call call_webhook"]) --> Normalize["Normalize target_url"]
    Normalize --> BuildPost["Build POST builder"]
    BuildPost --> Timeout["Apply 5-second timeout"]
    Timeout --> Headers["Add application/json"]
    Headers --> Signing{"Optional secret present?"}
    Signing -->|Yes| Sign["Generate timestamp, nonce, HMAC signature"]
    Signing -->|No| DeliveryId{"Optional delivery_id present?"}
    Sign --> DeliveryId
    DeliveryId -->|Yes| AddHeader["Add x-twenty-webhook-delivery-id"]
    DeliveryId -->|No| Send["Send body"]
    AddHeader --> Send
    Send --> Outcome["Classify HTTP or transport result"]
```

**Diagram sources**
- [sender.rs:25-70](file://rust/crates/server/src/webhook/sender.rs#L25-L70)
- [sender.rs:111-147](file://rust/crates/server/src/webhook/sender.rs#L111-L147)
- [sender.rs:150-195](file://rust/crates/server/src/webhook/sender.rs#L150-L195)

**Section sources**
- [sender.rs:13-25](file://rust/crates/server/src/webhook/sender.rs#L13-L25)
- [sender.rs:25-70](file://rust/crates/server/src/webhook/sender.rs#L25-L70)
- [sender.rs:111-195](file://rust/crates/server/src/webhook/sender.rs#L111-L195)

### Signing and Headers
For each delivery with a non-empty secret:

1. Timestamp is generated in milliseconds since Unix epoch.
2. Signature is computed by concatenating `timestamp`, a colon separator, and the exact `payload_json` body, then applying HMAC-SHA256 keyed by the webhook secret.
3. Three headers are added:
   - `X-Twenty-Webhook-Timestamp`
   - `X-Twenty-Webhook-Signature`
   - `X-Twenty-Webhook-Nonce` (32 hexadecimal characters)

If an explicit delivery ID is present and non-empty, the header `X-Twenty-Webhook-Delivery-Id` is also added. Content type remains `application/json`.

Consumers must verify the signature over the same canonical form—exact timestamp, separator, and payload text. Because the payload itself may now contain a top-level `eventId`, consumers should not assume the entire incoming JSON represents only the historical `before`/`after` record snapshot.

```mermaid
flowchart LR
    Secret["Secret, timestamp, payload_json"] --> Hmac["HMAC-SHA256(timestamp : payload_json)"]
    Hmac --> Headers["Timestamp, Signature, Nonce headers"]
```

**Diagram sources**
- [sender.rs:120-147](file://rust/crates/server/src/webhook/sender.rs#L120-L147)
- [signature.rs:11-32](file://rust/crates/server/src/webhook/signature.rs#L11-L32)

**Section sources**
- [sender.rs:120-147](file://rust/crates/server/src/webhook/sender.rs#L120-L147)
- [signature.rs:1-38](file://rust/crates/server/src/webhook/signature.rs#L1-L38)
- [dispatch.rs:239-287](file://rust/crates/server/src/webhook/dispatch.rs#L239-L287)

### HTTP Statuses, Errors, and SSRF Blocking
`call_webhook` produces a `WebhookDeliveryOutcome`:

| Outcome | Signals |
|---|---|
| Successful response | `success=true`, `status` in 200–299 |
| Non-success HTTP response | `success=false`, optional embedded status code |
| Network/transport error | `success=false`, possibly no status, generic safe message |
| SSRF block | `ssrf_blocked=true`, safe normalized error indicating internal/private access denial |

Only network-layer failures produce the generic “webhook transport failed” message. Protocol or host blocks are distinguished by whether the lower transport error contains the expected SSRF denial markers.

**Section sources**
- [sender.rs:111-195](file://rust/crates/server/src/webhook/sender.rs#L111-L195)

### Queue Delivery Behavior and Rejection Semantics
The queue worker implements a finite attempt lifecycle:

| Condition | Result |
|---|---|
| Attempts reach the configured maximum | Job finished with `retry_exhausted` |
| Subscription load fails due to invalid workspace | Finished with `discarded` |
| Subscription reload fails transiently | May be retried with bounded exponential backoff |
| Admission count is zero | Released back into the queue with a delay derived from the limiter |
| Delivery succeeds | Finished with `delivered` |
| Delivery fails because of SSRF blocking | Finished with `ssrf_blocked` |
| Delivery fails for any other reason | Finished with `rejected` after a single call |

The default limit is four attempts. Bounded exponential-backoff delays start at one second and cap at 60 seconds. Importantly, an unsuccessful HTTP response alone does not cause another delivery attempt; once `outcome.success` is false and the request is not SSRF-blocked, the worker finishes the job as rejected immediately.

Retry-related logic is retained for transient operational failures such as Redis unavailability and subscription lookup failures, not for webhook endpoint responsiveness.

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Active : Claimed
    Active --> Delivered : Success
    Active --> SsrfBlocked : SSRF-blocked
    Active --> Rejected : Other HTTP failure
    Active --> Throttled : Admission denied
    Throttled --> Pending : Retry delay
    Active --> Discarded : Invalid or unsubscribed webhook
    Active --> Retrying : Operational failure with retries remaining
    Retrying --> Active : Backoff elapsed
    Discarded --> [*]
    Delivered --> [*]
    SsrfBlocked --> [*]
    Rejected --> [*]
```

**Diagram sources**
- [service.rs:292-404](file://rust/crates/server/src/webhook/service.rs#L292-L404)
- [queue.rs:603-654](file://rust/crates/server/src/webhook/queue.rs#L603-L654)

**Section sources**
- [service.rs:292-404](file://rust/crates/server/src/webhook/service.rs#L292-L404)
- [queue.rs:555-654](file://rust/crates/server/src/webhook/queue.rs#L555-L654)

### Metadata Delivery Does Not Retry HTTP Failures
Metadata events follow a simpler path:

1. Load current workspace webhooks.
2. Convert batches into `WebhookDeliveryRequest` objects.
3. Apply per-workspace admission.
4. Call `deliver_webhook_requests`, which spawns concurrent requests and collects outcomes.
5. Log each outcome and return them to the caller.

There is no automatic re-enqueue for failed metadata HTTP calls. If loading subscriptions fails, the batch is dropped safely.

**Section sources**
- [dispatch.rs:289-316](file://rust/crates/server/src/webhook/dispatch.rs#L289-L316)
- [dispatch.rs:359-385](file://rust/crates/server/src/webhook/dispatch.rs#L359-L385)
- [service.rs:409-460](file://rust/crates/server/src/webhook/service.rs#L409-L460)
- [service.rs:461-557](file://rust/crates/server/src/webhook/service.rs#L461-L557)

### Rate Limiting
Per-workspace webhook admission uses a Redis Lua script implementing a token bucket. Defaults are:

| Setting | Value |
|---|---|
| Window | 60,000 ms |
| Burst/limit | 60 calls |
| Refill rate | Equal to burst per window |
| Partial admission | Allowed |
| Redis key prefix | `token-bucket:...` |
| Workspace bucket scope | `WEBHOOK::WEBHOOK_CALL::workspace` |

When admitted tokens exceed zero, the first `admitted_count` requests are forwarded. Partial admission preserves the original event order: earlier events are kept while later ones are dropped. The limiter emits throttling warnings when fewer requests are admitted than requested. If Redis becomes unavailable during admission, the worker warns and allows the delivery to proceed to avoid a hard outage.

For queued deliveries, admission is checked just before the single HTTP call. For metadata deliveries, admission gates the entire request slice before invoking the concurrent send loop.

```mermaid
flowchart TD
    Requests["N requests"] --> Lua["Lua token-bucket script"]
    Lua --> Count{"admitted_count > 0?"}
    Count -->|No| Drop["Drop or defer all N"]
    Count -->|Yes| Slice["Keep first admitted_count"]
    Slice --> Send["Send admitted requests"]
```

**Diagram sources**
- [rate_limit.rs:9-180](file://rust/crates/server/src/webhook/rate_limit.rs#L9-L180)
- [rate_limit.rs:201-234](file://rust/crates/server/src/webhook/rate_limit.rs#L201-L234)
- [service.rs:429-460](file://rust/crates/server/src/webhook/service.rs#L429-L460)

**Section sources**
- [rate_limit.rs:1-60](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L60)
- [rate_limit.rs:90-180](file://rust/crates/server/src/webhook/rate_limit.rs#L90-L180)
- [rate_limit.rs:201-306](file://rust/crates/server/src/webhook/rate_limit.rs#L201-L306)
- [service.rs:429-460](file://rust/crates/server/src/webhook/service.rs#L429-L460)

### Webhook Consumer Guidelines
When implementing a webhook endpoint:

#### Request Receipt and Idempotence
- Treat each inbound POST as one delivery attempt.
- For record deliveries, use the `X-Twenty-Webhook-Delivery-Id` header for deduplication.
- Persist delivery identifiers where retries are possible through unrelated operational requeue paths.
- For metadata deliveries, there is no delivery-ID header; idempotence must rely on application-level ordering, record/event identifiers inside the payload, or upstream coordination.

#### Event Payload Shape
Record envelopes contain at least:

- `targetUrl`
- `eventId` (present when supplied, otherwise omitted)
- `eventName`
- `objectMetadata`
- `workspaceId`
- `webhookId`
- `eventDate`
- `record` with historical state
- Optional user identity fields and `updatedFields`

Because record deliveries may carry an `eventId` field, consumers should extract that value explicitly rather than assuming the payload only contains before/after state.

#### Signature Verification
Verify signatures when they are present:

1. Read the three headers:
   - `X-Twenty-Webhook-Timestamp`
   - `X-Twenty-Webhook-Signature`
   - `X-Twenty-Webhook-Nonce`
2. Reconstruct the canonical string as `timestamp + ":" + payload_json`.
3. Compute HMAC-SHA256 over the canonical string using the stored webhook secret.
4. Compare hex-encoded signatures securely.
5. Accept reasonable clock skew around the millisecond timestamp.
6. Track nonces if replay prevention is required.

Do not silently ignore a mismatch; unauthorized requests should be rejected distinctly from malformed signatures.

#### Handling `eventId` and Record State
Record payloads may include:

| Field | Availability | Meaning |
|---|---|---|
| `eventId` | Present when provided by upstream events | Stable event identifier |
| `record` | Always present | Historical snapshot extracted from `after` when available, otherwise `before` |
| `updatedFields` | Present for operations exposing updated field lists | Ordered list of changed properties |
| `userId` / `workspaceMemberId` | Optional | Identity attributes propagated into the delivery |
| `targetUrl` | Present | Echoed destination for receiver awareness |

The `record` field should not be treated as live mutable state; it is a snapshot representing the state associated with the delivered event.

#### Status Codes
Respond according to delivery semantics:

| Desired behavior | Recommended response |
|---|---|
| Message successfully processed | Any 2xx status, typically 200, 201, or 204 |
| Temporary processing failure | Non-2xx status without exposing internal details; do not expect Nudge’s HTTP failure to auto-requeue unless the failure occurs before the HTTP call completes |
| Permanent configuration or validation failure | Non-2xx status appropriate to the client error, such as 400 or similar |
| SSRF-blocked request | Do not process these targets; they will already be marked rejected by Nudge |

Avoid returning temporary 5xx responses for permanent misconfiguration.

#### Logging Security
- Log URL origin, webhook ID, event name, delivery ID, and status for correlation.
- Never log the webhook secret, raw signature, full nonce usage, or sensitive payload contents.
- Surface actionable error reasons at a high level.
- Avoid echoing connection addresses into public logs when transport failures occur.

```mermaid
flowchart TD
    Receive["Receive webhook POST"] --> Parse["Parse JSON body"]
    Parse --> Verify["Verify signature and timestamp"]
    Verify --> Valid{"Valid?"}
    Valid -->|No| Unauthorized["Reject unauthorized"]
    Valid --> Dedup["Check delivery-id and eventId idempotency"]
    Dedup --> Process["Process event"]
    Process --> Success{"Fully processed?"}
    Success -->|Yes| Respond2xx["Return 2xx"]
    Success -->|No| Classify["Permanent vs temporary"]
    Classify --> RespPermanent["Return client/failure status"]
    Classify --> RespTemporary["Return server/retryable status"]
```

[Conceptual workflow diagram; no direct code mapping]

**Section sources**
- [dispatch.rs:36-105](file://rust/crates/server/src/webhook/dispatch.rs#L36-L105)
- [dispatch.rs:239-287](file://rust/crates/server/src/webhook/dispatch.rs#L239-L287)
- [dispatch.rs:462-527](file://rust/crates/server/src/webhook/dispatch.rs#L462-L527)
- [signature.rs:1-38](file://rust/crates/server/src/webhook/signature.rs#L1-L38)
- [sender.rs:120-147](file://rust/crates/server/src/webhook/sender.rs#L120-L147)

## Dependency Analysis

```mermaid
graph LR
    Service["service.rs"] --> Dispatch["dispatch.rs"]
    Service --> RateLimit["rate_limit.rs"]
    Service --> Queue["queue.rs"]
    Service --> Sender["sender.rs"]
    Sender --> Reqwest["reqwest HTTP client"]
    Sender --> Signature["signature.rs"]
    Queue --> Redis["Redis queues"]
    RateLimit --> Redis
```

**Diagram sources**
- [service.rs:1-62](file://rust/crates/server/src/webhook/service.rs#L1-L62)
- [dispatch.rs:1-15](file://rust/crates/server/src/webhook/dispatch.rs#L1-L15)
- [queue.rs:1-24](file://rust/crates/server/src/webhook/queue.rs#L1-L24)
- [rate_limit.rs:1-13](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L13)
- [sender.rs:1-11](file://rust/crates/server/src/webhook/sender.rs#L1-L11)

**Section sources**
- [service.rs:244-404](file://rust/crates/server/src/webhook/service.rs#L244-L404)
- [dispatch.rs:359-385](file://rust/crates/server/src/webhook/dispatch.rs#L359-L385)
- [queue.rs:306-422](file://rust/crates/server/src/webhook/queue.rs#L306-L422)
- [rate_limit.rs:90-180](file://rust/crates/server/src/webhook/rate_limit.rs#L90-L180)
- [sender.rs:111-195](file://rust/crates/server/src/webhook/sender.rs#L111-L195)
- [signature.rs:1-38](file://rust/crates/server/src/webhook/signature.rs#L1-L38)

## Performance Considerations
- **Queued concurrency**: Record deliveries are processed by workers claiming individually due jobs, providing controlled throughput under a Redis lease model.
- **Batched direct delivery**: Metadata and queued admission batching admit multiple requests at once, but the final HTTP phase runs concurrently in chunks of up to twenty per dispatch loop.
- **Short webhook timeout**: The 5-second request timeout protects against slow listeners accumulating outstanding connections.
- **Limited redirects**: Five hops prevents redirection loops and long chains of endpoints.
- **Redis token bucket**: A Lua script evaluates refill, admission cost, and retry-after atomically across all buckets, preserving accurate accounting.
- **Partial admission**: Earlier events are preserved while later ones are dropped, reducing load while maintaining order for accepted events.
- **Connection pooling**: Both the shared reqwest client created by the webhook service and the separate queue-based worker share stable clients, allowing TCP keepalive reuse.
- **Payload serialisation**: Payloads are prepared once during request creation, avoiding repeated JSON work inside the hot delivery loop.

[Guidance section supported by surrounding implementation evidence]

## Troubleshooting Guide

### Delivery Is Immediately Rejected After One Attempt
Symptoms:
- A job reaches the worker.
- The request is sent once.
- It finishes as `rejected` instead of retrying again.

Explanation:
- HTTP delivery failures are not retried based on the endpoint’s response.
- Only transient worker-side failures and early admission denials can cause re-queuing.
- Configuration mismatches, unavailable webhooks, or non-successful HTTP responses finish the job.

Actions:
- Inspect `WebhookDeliveryOutcome.status`, `success`, and `error`.
- Check whether the issue is an SSRF block, a 4xx/5xx response, or a transport failure.
- Fix subscription routing, target URLs, and backend response semantics.
- Do not rely on hidden retry loops for HTTP endpoint availability.

**Section sources**
- [service.rs:334-404](file://rust/crates/server/src/webhook/service.rs#L334-L404)
- [queue.rs:603-654](file://rust/crates/server/src/webhook/queue.rs#L603-L654)

### Metadata Events Are Not Retried When the Endpoint Fails
Symptoms:
- A metadata webhook fails.
- No new queue entry appears.
- The failure is visible only in logs and returned outcomes.

Explanation:
- `dispatch_metadata_events` converts events to requests, admits them, calls `deliver_webhook_requests`, and returns the outcomes.
- There is no queue-based fallback for failed HTTP calls.

Actions:
- Improve endpoint reliability or accept that failures are observed but not automatically resubmitted.
- Wrap or adapt callers when durable metadata delivery is required.

**Section sources**
- [service.rs:409-460](file://rust/crates/server/src/webhook/service.rs#L409-L460)

### Signature Validation Fails With Newer Payloads
Symptoms:
- Signature mismatches appear after changes involving `eventId`.
- Local computation differs from the server-derived expectation.

Likely causes:
- Using a payload representation different from the exact `payload_json` sent to the endpoint.
- Including or omitting `eventId` incorrectly during local verification.
- Incorrect case handling, newline differences, or altered serialization.

Actions:
- Use the exact `X-Twenty-Webhook-Timestamp`, colon separator, and raw JSON body.
- Preserve the presence of `eventId` exactly as received.
- Validate both timestamp recency and HMAC output against the configured secret.

**Section sources**
- [signature.rs:11-32](file://rust/crates/server/src/webhook/signature.rs#L11-L32)
- [dispatch.rs:239-287](file://rust/crates/server/src/webhook/dispatch.rs#L239-L287)
- [sender.rs:120-147](file://rust/crates/server/src/webhook/sender.rs#L120-L147)

### Too Many Webhooks Are Admitted or Throttled
Symptoms:
- Some requests are admitted while others are dropped.
- Logs show throttling messages.
- Delivery volume appears limited per workspace.

What to inspect:
- Per-workspace bucket keys under the token-bucket namespace.
- Admitted counts versus requested counts.
- Whether partial admission is being used.

Actions:
- Adjust workload distribution across workspaces.
- Tune or replace the Redis-backed limiter where permitted.
- Ensure consumers can handle admitted bursts quickly enough to stay within the 5-second request deadline.

**Section sources**
- [rate_limit.rs:201-234](file://rust/crates/server/src/webhook/rate_limit.rs#L201-L234)
- [rate_limit.rs:269-306](file://rust/crates/server/src/webhook/rate_limit.rs#L269-L306)
- [service.rs:429-460](file://rust/crates/server/src/webhook/service.rs#L429-L460)

### Delivery Times Out After Five Seconds
Symptoms:
- Failure indicates a transport problem.
- No usable HTTP status is present.

Likely causes:
- Endpoint accepts the connection but does not read or respond promptly.
- Backend latency exceeds the webhook timeout.
- Connection path is congested or unstable.

Actions:
- Ensure the listener reads and acknowledges the JSON body quickly.
- Separate ingestion from long-running processing behind an internal queue.
- Monitor timeout patterns per endpoint.

**Section sources**
- [sender.rs:13-19](file://rust/crates/server/src/webhook/sender.rs#L13-L19)
- [sender.rs:188-L195](file://rust/crates/server/src/webhook/sender.rs#L188-L195)

### Rate Limiting Is Too Restrictive
Symptoms:
- Admitted counts fall short of the batch size.
- Events are throttled even though endpoints are healthy.

What the limiter exposes:
- Default capacity of 60 per 60 seconds per workspace.
- Token-bucket refill aligned with the window.
- Partial admission keeping earliest events.

Actions:
- Inspect Redis buckets and admission logs.
- Balance event volume across workspaces.
- Ensure listeners consume admissions efficiently.

**Section sources**
- [rate_limit.rs:1-L60](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L60)
- [rate_limit.rs:201-L234](file://rust/crates/server/src/webhook/rate_limit.rs#L201-L234)

## Conclusion
Nudge’s HTTP webhook delivery client combines a small, explicit request structure, strict request construction, signed JSON bodies, short timeouts, limited redirects, and safe logging. The queue-based record delivery path gives one attempted HTTP call followed by a final decision: delivered, ssrf_blocked, discarded, or rejected. HTTP endpoint failures alone do not reopen the delivery loop. Metadata deliveries take a more direct route and do not retry failed HTTP calls either.

For reliable integrations:

- Implement strict signature verification over the canonical timestamp-payload form.
- Handle `eventId` explicitly when present; do not treat the whole payload as only a record snapshot.
- Treat 2xx responses as success and non-2xx as application-defined failure.
- Use delivery IDs for idempotent record processing.
- Keep endpoints fast enough to respond well within five seconds.
- Configure publicly reachable webhook endpoints to avoid rejection.
- Observe admission metrics and rejected outcomes when debugging throughput or downstream reliability.
- Design metadata handlers to tolerate a single-call delivery model.