# Signature Verification & Security

<cite>
**Referenced Files in This Document **
- [signature.rs](file://rust/crates/server/src/webhook/signature.rs)
- [sender.rs](file://rust/crates/server/src/webhook/sender.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [payload.rs](file://rust/crates/server/src/webhook/payload.rs)
- [service.rs](file://rust/crates/server/src/webhook/service.rs)
- [mod.rs](file://rust/crates/server/src/webhook/mod.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Dependency Analysis](#dependency-analysis)
7. [Performance Considerations](#performance-considerations)
8. [Security Best Practices](#security-best-practices)
9. [Client-Side Webhook Verification Guide](#client-side-webhook-verification-guide)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction
This document explains the security model behind Nudge’s webhook system. It focuses on how webhook signatures are generated, which HTTP headers are sent to webhook endpoints, and how a client should verify incoming webhooks to ensure they originate from Nudge and have not been replayed or tampered with. The verification process is based on an HMAC-SHA256 signature derived from a timestamp and a JSON payload, using per-workhook cryptographic secrets.

## Project Structure
The webhook subsystem lives under the server crate and is organized by responsibility:

- Cryptographic primitives such as signature generation, secret generation, nonce generation, and epoch-millisecond conversion are defined in `webhook/signature.rs`.
- Outbound webhook transport and header injection logic live in `webhook/sender.rs`.
- Event-to-webhook transformation and id generation are in `webhook/dispatch.rs`.
- Payload construction for record and metadata webhooks is in `webhook/payload.rs`.
- Service-level dispatch, queuing, rate limiting, and subscription loading are in `webhook/service.rs`.
- The public module surface exposing the dispatcher installer is `webhook/mod.rs`.

```mermaid
graph TB
  subgraph "Webhook Subsystem"
    Sig["webhook/signature.rs<br/>HMAC, secrets, nonces, timestamps"]
    Sender["webhook/sender.rs<br/>HTTP delivery + headers"]
    Dispatch["webhook/dispatch.rs<br/>Event → webhook request"]
    Payload["webhook/payload.rs<br/>Record & metadata payloads"]
    Service["webhook/service.rs<br/>Queues, workers, matching"]
    Mod["webhook/mod.rs<br/>Public entry"]
  end

  Service --> Dispatch
  Dispatch --> Payload
  Dispatch --> Sender
  Sender --> Sig
  Mod --> Service
```

**Diagram sources**
- [mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [sender.rs:1-463](file://rust/crates/server/src/webhook/sender.rs#L1-L463)
- [dispatch.rs:1-638](file://rust/crates/server/src/webhook/dispatch.rs#L1-L638)
- [payload.rs:1-266](file://rust/crates/server/src/webhook/payload.rs#L1-L266)
- [service.rs:1-873](file://rust/crates/server/src/webhook/service.rs#L1-L873)

**Section sources**
- [mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)

## Core Components
- **Signature engine:** Computes HMAC-SHA256 signatures, generates 32-byte webhooks secrets, generates 16-byte nonces, and formats epoch millisecond timestamps.
- **Sender:** Builds outbound HTTPS POST requests with required authentication headers when a secret is present.
- **Dispatch:** Converts internal event structures into serialized JSON payloads and creates delivery requests for subscriptions.
- **Payload builder:** Assembles canonical webhook payloads for record and metadata events.
- **Service:** Loads webhook subscriptions from storage, matches events, enqueues work, executes deliveries, tracks outcomes, and reports telemetry.

Key responsibilities:
- Correctness of the signed message: `timestamp + ":" + payload_json` before HMAC signing.
- Consistent header set: timestamp, signature, nonce, and optional delivery ID.
- Secret lifecycle: cryptographically random 32-byte values represented as 64 hexadecimal characters.
- Replay protection: client-side rejection of stale or unexpected timestamps and used nonces.

**Section sources**
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [sender.rs:1-463](file://rust/crates/server/src/webhook/sender.rs#L1-L463)
- [dispatch.rs:1-200](file://rust/crates/server/src/webhook/dispatch.rs#L1-L200)
- [payload.rs:1-200](file://rust/crates/server/src/webhook/payload.rs#L1-L200)
- [service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)

## Architecture Overview
The webhook flow involves four main phases:

1. An internal event (record or metadata) arrives at the service.
2. Matching subscriptions are loaded and transformed into queued delivery requests.
3. A delivery worker calls the endpoint via `reqwest`, injecting headers when the subscription has a secret.
4. The remote webhook consumer receives an HTTPS POST body containing JSON and must validate it using its copy of the webhook secret.

```mermaid
sequenceDiagram
    participant App as "Application Event Source"
    participant Service as "WebhookService"
    participant Dispatch as "Dispatcher"
    participant Queue as "Redis Queue"
    participant Sender as "WebhookSender"
    participant Client as "External Webhook Endpoint"

    App->>Service: "Create/Update/Delete event"
    Service->>Dispatch: "Prepare record/metadata events"
    Dispatch->>Queue: "Enqueue webhook delivery"
    Queue-->>Service: "Dequeued job"
    Service->>Sender: "call_webhook(delivery_request)"
    Sender->>Client: "POST /webhook with JSON + headers"
    Note over Sender,Client: "Headers include X-Twenty-Webhook-Timestamp,<br/>X-Twenty-Webhook-Signature, and X-Twenty-Webhook-Nonce."
    Client-->>Sender: "HTTP status code"
    Sender-->>Service: "Outcome + metadata"
    Service->>Queue: "Record success/failure/deliveries"
```

**Diagram sources**
- [service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)
- [dispatch.rs:1-200](file://rust/crates/server/src/webhook/dispatch.rs#L1-L200)
- [sender.rs:1-200](file://rust/crates/server/src/webhook/sender.rs#L1-L200)

**Section sources**
- [service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)
- [dispatch.rs:1-200](file://rust/crates/server/src/webhook/dispatch.rs#L1-L200)
- [sender.rs:1-200](file://rust/crates/server/src/webhook/sender.rs#L1-L200)

## Detailed Component Analysis

### Signature Engine
The signature module defines the cryptographic building blocks used across the webhook pipeline.

- **Message input for HMAC:** The message is the concatenation of three parts in this exact order:
  - The timestamp string in epoch milliseconds.
  - A literal colon character.
  - The fully serialized JSON payload string.
- **Algorithm:** HMAC-SHA256 (`Hmac<Sha256>`).
- **Output encoding:** Hex-encoded bytes, suitable for placement in a single HTTP header value.
- **Header constants:** The module exports names for the standard webhook headers.
- **Secret generation:** Produces a 32-byte buffer using a platform CSPRNG-backed thread RNG and hex-encodes it to obtain a 64-character hexadecimal secret.
- **Nonce generation:** Produces a 16-byte buffer using the same RNG style and hex-encodes it to obtain a 32-character hexadecimal nonce.
- **Timestamp helper:** Converts `SystemTime` to an epoch-millisecond string.

```mermaid
flowchart TD
  Start(["generate_signature(secret, timestamp, payload_json)"]) --> Key["Create HMAC key from secret"]
  Key --> MsgA["Append timestamp bytes"]
  MsgA --> Colon["Append literal ':'"]
  Colon --> MsgB["Append payload_json bytes"]
  MsgB --> Hash["Compute HMAC-SHA256"]
  Hash --> Encode["Hex-encode result"]
  Encode --> End(["Return hex string"])
```

**Diagram sources**
- [signature.rs:9-28](file://rust/crates/server/src/webhook/signature.rs#L9-L28)

#### Secret Generation Properties
- Input size: 32 bytes.
- RNG: Thread-local RNG implementation selected by `rand::thread_rng()`.
- Encoding: ASCII hexadecimal, producing exactly 64 characters.
- Tests assert both length and character validity.

#### Nonce Generation Properties
- Input size: 16 bytes.
- Encoding: ASCII hexadecimal, producing exactly 32 characters.
- Used to add per-delivery randomness to otherwise immutable request material.

#### Timestamp Property
- Value represents milliseconds since the Unix epoch.
- Must be comparable to the receiving client’s clock, usually within a small allowable window.

**Section sources**
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)

### Outbound Header Injection
When delivering a webhook whose subscription contains a secret, the sender adds the following HTTP headers:

| Header | Purpose | Value Rules |
|---|---|---|
| `X-Twenty-Webhook-Timestamp` | Indicates when the signature was generated | Epoch milliseconds as a decimal string |
| `X-Twenty-Webhook-Signature` | Authenticates the request body and timestamp | Hex-encoded HMAC-SHA256 of the canonical message |
| `X-Twenty-Webhook-Nonce` | Per-delivery randomness for replay prevention | Hex-encoded 16-byte value |
| `X-Twenty-Webhook-Delivery-Id` | Unique identifier for one delivery attempt | Application-generated delivery identifier when available |

Only the first three headers are part of the HMAC computation; the delivery ID is additional audit context.

```mermaid
flowchart TD
  Build(["Build WebhookDeliveryRequest"]) --> HasSecret{"Subscription secret present?"}
  HasSecret -->|No| NoAuth["Send body without auth headers"]
  HasSecret -->|Yes| MakeTime["Generate epoch-millisecond timestamp"]
  MakeTime --> Compute["Compute HMAC over timestamp + ':' + payload"]
  Compute --> Headers["Add X-Twenty-Webhook-Timestamp<br/>X-Twenty-Webhook-Signature<br/>X-Twenty-Webhook-Nonce"]
  Headers --> OptionalDelId{"Delivery ID present?"}
  OptionalDelId -->|Yes| AddDelId["Add X-Twenty-Webhook-Delivery-Id"]
  OptionalDelId -->|No| Send["POST request"]
  AddDelId --> Send
```

**Diagram sources**
- [sender.rs:1-200](file://rust/crates/server/src/webhook/sender.rs#L1-L200)

Important behavior:
- The request uses `application/json`.
- Redirects are capped to mitigate SSRF-related abuse vectors.
- Private/internal IP resolution is explicitly detected and normalized into a safe error path.
- Response codes in the 2xx range count as successful delivery.

**Section sources**
- [sender.rs:1-200](file://rust/crates/server/src/webhook/sender.rs#L1-L200)

### Payload Construction
Two kinds of webhook payloads are supported:

- **Record event payload:** Contains target URL, event name, object metadata, workspace information, webhook identifier, event date, optional user identifiers, the record data, and optionally updated field names.
- **Metadata event payload:** Contains similar top-level fields but includes an embedded event object instead of a record.

Both payloads are converted to a canonical JSON string through `serialize_payload`. This string is what participates in the HMAC message. The message format is:

`timestamp + ":" + serialized_record_or_metadata_json`

Secrets inside sensitive record data can be stripped during event preparation depending on the event type, reducing exposure in logs or diagnostics.

```mermaid
classDiagram
  class RecordWebhookEventInput {
    +string targetUrl
    +string eventName
    +string objectMetadataId
    +string objectMetadataNameSingular
    +string workspaceId
    +string webhookId
    +DateTime eventDate
    +string userId
    +string workspaceMemberId
    +Value record
    +Vec~string~ updatedFields
  }

  class MetadataWebhookEventInput {
    +string targetUrl
    +string eventName
    +string workspaceId
    +string webhookId
    +DateTime eventDate
    +string userId
    +string apiKeyId
    +Value event
  }

  class PayloadBuilder {
    +record_event_payload(input) Value
    +metadata_event_payload(input) Value
    +serialize_payload(value) String
    +remove_secret_from_webhook_record(record, is_webhook_event) Value
  }

  RecordWebhookEventInput --> PayloadBuilder : "serialized"
  MetadataWebhookEventInput --> PayloadBuilder : "serialized"
```

**Diagram sources**
- [payload.rs:1-200](file://rust/crates/server/src/webhook/payload.rs#L1-L200)

**Section sources**
- [payload.rs:1-200](file://rust/crates/server/src/webhook/payload.rs#L1-L200)
- [dispatch.rs:1-200](file://rust/crates/server/src/webhook/dispatch.rs#L1-L200)

### Dispatcher and Subscription Flow
The dispatcher prepares batched event inputs, constructs delivery objects, and passes them to the sender. Each delivery binds:

- Target URL
- Webhook subscription ID
- Event name
- Secret extracted from the subscription
- Serialized payload JSON
- Delivery ID

The delivery ID is derived deterministically from a fixed prefix, workspace ID, webhook ID, event name, object metadata identity, and a canonicalized version of the event content. This provides deduplication-friendly IDs for retries and observability.

```mermaid
sequenceDiagram
  participant Batch as "Event Batch"
  participant Prepare as "prepare_record_event()"
  participant Delivery as "PreparedRecordDelivery"
  participant Subscription as "WebhookSubscription"
  participant Request as "WebhookDeliveryRequest"

  Batch->>Prepare: "Transform event"
  Prepare->>Delivery: "Build prepared delivery"
  Delivery->>Subscription: "Bind to matching subscription"
  Delivery->>Request: "request_for_subscription(subscription, delivery_id)"
  Request-->>Prepare: "Ready for sender.call_webhook()"
```

**Diagram sources**
- [dispatch.rs:60-120](file://rust/crates/server/src/webhook/dispatch.rs#L60-L120)
- [dispatch.rs:120-200](file://rust/crates/server/src/webhook/dispatch.rs#L120-L200)

**Section sources**
- [dispatch.rs:1-200](file://rust/crates/server/src/webhook/dispatch.rs#L1-L200)

### Service Layer
The service layer wires together:

- Database access to load active webhook subscriptions including their secrets.
- Event matching by operation and webhook subscription identity.
- Redis-based queuing, leasing, retries, and delivery tracking.
- Rate limiting per workspace.
- Outcome logging and metrics property construction.

It loads records like `id`, `targetUrl`, `operations`, and `secret` from the webhook table, filters out deleted subscriptions, and forwards them to matching and serialization layers.

```mermaid
flowchart LR
  DB["Database: core.webhook"] --> Load["load_workspace_webhooks()"]
  Load --> Match["find_webhooks_matching_event_name()"]
  Match --> Enqueue["transform_to_webhook_requests()"]
  Enqueue --> Queue["RedisQueue.enqueue()"]
  Queue --> Worker["delivery worker"]
  Worker --> Transport["reqwest HTTP call"]
  Transport --> Outcome["Success/Failure/SSRF blocked"]
```

**Diagram sources**
- [service.rs:40-120](file://rust/crates/server/src/webhook/service.rs#L40-L120)
- [service.rs:200-350](file://rust/crates/server/src/webhook/service.rs#L200-L350)
- [service.rs:750-873](file://rust/crates/server/src/webhook/service.rs#L750-L873)

**Section sources**
- [service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)

## Dependency Analysis
The webhook subsystem has clear layering:

- `webhook/mod.rs` exposes only the installer function.
- `service.rs` coordinates higher-level orchestration.
- `dispatch.rs` depends on `matching`, `payload`, and `sender`.
- `sender.rs` depends on `signature`.
- `signature.rs` is independent except for `hmac`, `sha2`, `hex`, and `rand`.

There is no direct circular import among these files because dependency direction flows downward:
`service → dispatch → payload` and `dispatch → sender → signature`.

Potential coupling issues:
- If clients change their expectation for canonical JSON ordering, both payload serialization and any external verifier must evolve together.
- Changes to the HMAC message layout require coordinated updates to all verifier implementations.

```mermaid
graph LR
  Mod["mod.rs"] --> Service["service.rs"]
  Service --> Dispatch["dispatch.rs"]
  Dispatch --> Payload["payload.rs"]
  Dispatch --> Sender["sender.rs"]
  Sender --> Signature["signature.rs"]
```

**Diagram sources**
- [mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [service.rs:1-80](file://rust/crates/server/src/webhook/service.rs#L1-L80)
- [dispatch.rs:1-40](file://rust/crates/server/src/webhook/dispatch.rs#L1-L40)
- [sender.rs:1-20](file://rust/crates/server/src/webhook/sender.rs#L1-L20)
- [signature.rs:1-10](file://rust/crates/server/src/webhook/signature.rs#L1-L10)

**Section sources**
- [mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [dispatch.rs:1-60](file://rust/crates/server/src/webhook/dispatch.rs#L1-L60)
- [sender.rs:1-40](file://rust/crates/server/src/webhook/sender.rs#L1-L40)
- [signature.rs:1-20](file://rust/crates/server/src/webhook/signature.rs#L1-L20)

## Performance Considerations
- **Network timeout:** Each webhook delivery uses a 5-second timeout. Slow downstream endpoints will fail fast rather than hold resources indefinitely.
- **Redirect limit:** Requests follow up to five redirects, reducing unbounded network fan-out.
- **Worker pool:** Multiple workers poll the queue concurrently, allowing parallel delivery while remaining bounded.
- **Rate limiting:** Workspace-scoped throttling prevents abusive webhook volumes from overwhelming downstream systems.
- **Serialization overhead:** Every outgoing webhook serializes its payload once and then hashes that exact byte sequence; downstream consumers should cache parsed payload handling where appropriate.

[No sources needed since this section provides general guidance]

## Security Best Practices
For webhook operators hosting the secret and endpoints:

1. **Keep secrets confidential.**
   - Store secrets in a secrets manager or protected configuration store.
   - Never log the secret or include it in error messages.
   - Rotate secrets according to organizational policy; after rotation, reconfigure the webhook so the new Nudge subscription value matches your stored secret.

2. **Transmit only over TLS.**
   - Configure webhook URLs to use `https://`.
   - Validate certificates at the receiver if applicable.
   - Reject cleartext `http://` webhook callbacks unless running in a tightly controlled internal environment.

3. **Reject unauthorized payloads immediately.**
   - Always validate the signature first.
   - Only inspect or act on payloads that pass signature, timestamp, and nonce checks.

4. **Limit exposure of diagnostic output.**
   - Redact webhook bodies, secrets, nonces, and delivery identifiers in logs.
   - Avoid echoing raw headers back in responses or stack traces.

5. **Implement strict delivery validation.**
   - Do not trust `X-Twenty-Webhook-Timestamp`, `X-Twenty-Webhook-Nonce`, or `X-Twenty-Webhook-Delivery-Id` alone; always recomputed the HMAC from the raw body and timestamp.
   - Treat any mismatch between computed and provided signatures as a rejected request.

6. **Plan for future changes.**
   - If Nudge adds new signing variants, support multiple schemes temporarily and deprecate older ones safely.
   - Preserve backward compatibility until existing webhook integrations are migrated.

[No sources needed since this section provides general guidance]

## Client-Side Webhook Verification Guide

### Conceptual Flow
A webhook client should perform these steps upon receipt of a webhook POST:

1. Accept only HTTPS requests from trusted ingress paths and apply normal API authentication rules separately.
2. Read the request body as raw bytes, then serialize it to the exact JSON representation received.
3. Extract the three webhook headers:
   - `X-Twenty-Webhook-Timestamp`
   - `X-Twenty-Webhook-Signature`
   - `X-Twenty-Webhook-Nonce`
4. Fail immediately if any of those headers are missing.
5. Recompute HMAC-SHA256 over the canonical message:
   - `message = timestamp + ":" + payload_json`
   - Use the webhook secret configured for that webhook ID.
6. Compare the computed hex signature with `X-Twenty-Webhook-Signature` using constant-time comparison semantics when possible.
7. Validate the timestamp against the local time to reject stale requests.
8. Check the nonce against a short-term nonce ledger to prevent replay of identical requests within the allowed time window.

```mermaid
flowchart TD
  Receive["Receive webhook POST"] --> ReadHeaders["Read X-Twenty-Webhook-Timestamp<br/>Signature<br/>Nonce"]
  ReadHeaders --> HeadersOk{"All headers present?"}
  HeadersOk -->|No| RejectMissing["Reject with 400-like response"]
  HeadersOk -->|Yes| RawBody["Preserve raw body bytes<br/>Serialize to canonical JSON string"]
  RawBody --> Compute["Compute HMAC-SHA256<br/>secret + message:<br/>timestamp + ':' + payload_json"]
  Compute --> VerifySig{"Computed signature matches header?"}
  VerifySig -->|No| RejectBad["Reject as invalid signature"]
  VerifySig -->|Yes| CheckAge["Compare timestamp with current time"]
  CheckAge --> Fresh{"Within acceptable window?"}
  Fresh -->|No| RejectStale["Reject as replay/stale"]
  Fresh -->|Yes| CheckNonce{"Nonce seen recently?"}
  CheckNonce -->|Yes| RejectReplay["Reject as replay"]
  CheckNonce -->|No| Process["Process webhook safely"]
```

**Diagram sources**
- [signature.rs:9-28](file://rust/crates/server/src/webhook/signature.rs#L9-L28)
- [signature.rs:54-68](file://rust/crates/server/src/webhook/signature.rs#L54-L68)
- [sender.rs:100-170](file://rust/crates/server/src/webhook/sender.rs#L100-L170)

### Required Request Attributes
Clients should expect an HTTPS POST with:

| Field | Expected Value | Notes |
|---|---:|---|
| Body | JSON object | The exact JSON serialized by the payload builder |
| Content-Type | `application/json` | Server sets this header |
| `X-Twenty-Webhook-Timestamp` | Decimal epoch milliseconds | Time when signature was produced |
| `X-Twenty-Webhook-Signature` | 64 lowercase-or-uppercase hex characters | Hex-encoded HMAC-SHA256 bytes |
| `X-Twenty-Webhook-Nonce` | 32 lowercase-or-uppercase hex characters | Hex-encoded 16-byte randomness |
| `X-Twenty-Webhook-Delivery-Id` | Optional | Deterministic delivery identifier |

The HMAC covers the timestamp and payload only; it does not cover other headers, method, URL, query parameters, or request framing.

### Timestamp Validation Strategy
- Parse the timestamp as unsigned milliseconds since the Unix epoch.
- Define an acceptable skew window in milliseconds, for example a few minutes depending on application tolerance and retry guarantees.
- Reject requests outside the window even if the signature is valid.
- Prefer monotonically increasing time checks and clock synchronization monitoring on servers to avoid accepting skewed system times.

### Nonce and Replay Protection
- Store recently seen nonces in a time-bounded structure keyed by webhook ID or delivery scope.
- Expire entries after the same or slightly longer lifetime as the timestamp window.
- Reject duplicate nonces received during the valid timestamp period.
- Because the nonce contributes randomness but is not included in the HMAC, replay protection still requires signature verification plus age control.

### Secret Management in Your Implementation
- Associate each received `webhookId` with exactly one expected secret.
- Support multiple versions during rollout if needed, but sign and verify using the latest scheme.
- Never log the secret, signature, nonce, or full webhook body unless absolutely necessary for incident diagnosis.
- Restrict access to secret stores with least privilege.

### Error Handling Recommendations
Respond with a generic failure status (for example 400 or 401) when validation fails, and do not reveal whether the failure was due to a bad signature, wrong timestamp, reused nonce, or missing header. Expose detailed diagnostics only to secure internal logs.

**Section sources**
- [signature.rs:5-28](file://rust/crates/server/src/webhook/signature.rs#L5-L28)
- [signature.rs:28-68](file://rust/crates/server/src/webhook/signature.rs#L28-L68)
- [sender.rs:100-170](file://rust/crates/server/src/webhook/sender.rs#L100-L170)

## Troubleshooting Guide

### Signature Does Not Match
Possible causes:
- The client computed the HMAC over a different JSON representation than the server, such as pretty-printed JSON, differently ordered object keys, or double-encoded strings.
- The client modified the request body, headers, or URL after receiving it.
- The client used a different secret than the one attached to the webhook subscription.
- The timestamp used for verification differs from the one in `X-Twenty-Webhook-Timestamp`.

Resolution steps:
- Re-read the original request body bytes and produce exactly the same JSON serialization used by the sender.
- Confirm the secret associated with `webhookId`.
- Ensure the signature algorithm is HMAC-SHA256 and the input message is `timestamp + ":" + payload_json`.
- Compare only the final hex value and ignore surrounding whitespace.

**Section sources**
- [sender.rs:100-170](file://rust/crates/server/src/webhook/sender.rs#L100-L170)
- [payload.rs:150-200](file://rust/crates/server/src/webhook/payload.rs#L150-L200)
- [signature.rs:9-28](file://rust/crates/server/src/webhook/signature.rs#L9-L28)

### Request Appears Stale or Is Rejected as Replay
Possible causes:
- The timestamp is too old relative to the receiver’s allowed window.
- The same nonce appeared again within the allowed time window.
- Clock skew between systems exceeds the configured tolerance.

Resolution steps:
- Increase the allowed timestamp window only as much as your operational risk model allows.
- Keep nonce state bounded in time and memory.
- Synchronize server clocks using an NTP service.
- Monitor webhook latency; high-latency receivers may need shorter windows with careful retry controls.

**Section sources**
- [signature.rs:38-53](file://rust/crates/server/src/webhook/signature.rs#L38-L53)
- [sender.rs:100-170](file://rust/crates/server/src/webhook/sender.rs#L100-L170)

### SSL, Redirect, or Network Errors
Possible causes:
- Webhook URL resolves to an internal or private address blocked by server-side safety checks.
- Downstream endpoint timed out after five seconds.
- More than the allowed number of redirects occurred.
- DNS or TLS handshake failed.

Resolution steps:
- Use a publicly routable HTTPS endpoint as configured in the webhook subscription.
- Inspect the webhook delivery outcome, particularly whether it indicates SSRF blocking or transport failure.
- Limit redirect chains and prefer direct hostnames and explicit HTTPS URLs.

**Section sources**
- [sender.rs:1-60](file://rust/crates/server/src/webhook/sender.rs#L1-L60)
- [sender.rs:170-260](file://rust/crates/server/src/webhook/sender.rs#L170-L260)

### Unexpected Response Code
By design, numeric status codes from 200 to 299 are treated as successful deliveries. All other codes indicate failure, including client or server errors returned by the downstream endpoint.

**Section sources**
- [sender.rs:120-220](file://rust/crates/server/src/webhook/sender.rs#L120-L220)

## Conclusion
Nudge’s webhook security relies on deterministic, verifiable cryptography: HMAC-SHA256 over a clearly defined message composed of a timestamp, colon separator, and canonical JSON payload, accompanied by a per-delivery nonce. Subscriptions carry per-workhook secrets generated from a cryptographic random source and encoded as 64-character hexadecimal strings. Clients must verify signatures, reject stale timestamps, and track nonces to provide strong authenticity and replay resistance. When combined with TLS-only delivery, careful secret storage, minimal logging, and defensive error responses, this design helps protect webhook consumers from spoofed or tampered webhook payloads.

[No sources needed since this section summarizes without analyzing specific files]