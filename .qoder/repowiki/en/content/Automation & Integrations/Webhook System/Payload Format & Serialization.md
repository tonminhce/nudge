# Payload Format & Serialization

<cite>
**Referenced Files in This Document**
- [payload.rs](file://rust/crates/server/src/webhook/payload.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [signature.rs](file://rust/crates/server/src/webhook/signature.rs)
- [matching.rs](file://rust/crates/server/src/webhook/matching.rs)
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
This document describes the webhook payload formats used by Nudge for both record events and metadata events, explains how those payloads are constructed, serialized, redacted, and used for signature computation, and provides type specifications and deterministic behavior notes. It is aimed at integrators building webhook consumers and implementers who need to understand the exact wire format.

Key concepts covered:
- `RecordWebhookEventInput` schema and JSON structure.
- `MetadataWebhookEventInput` variant and its event payload wrapper.
- Record serialization with secret removal.
- Canonical JSON sorting for stable delivery identifiers.
- HMAC signature inputs, headers, and timestamp semantics.

## Project Structure
The webhook subsystem relevant to payload format and serialization lives under the Rust server crate:

```mermaid
graph TB
  subgraph "Server Webhook System"
    P["webhook/payload.rs"]
    D["webhook/dispatch.rs"]
    S["webhook/signature.rs"]
    M["webhook/matching.rs"]
  end

  D --> P
  S -->|headers and signing| D
  M --> D
```

**Diagram sources**
- [payload.rs:1-120](file://rust/crates/server/src/webhook/payload.rs#L1-L120)
- [dispatch.rs:1-90](file://rust/crates/server/src/webhook/dispatch.rs#L1-L90)
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [matching.rs:1-35](file://rust/crates/server/src/webhook/matching.rs#L1-L35)

**Section sources**
- [payload.rs:1-120](file://rust/crates/server/src/webhook/payload.rs#L1-L120)
- [dispatch.rs:1-90](file://rust/crates/server/src/webhook/dispatch.rs#L1-L90)
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [matching.rs:1-35](file://rust/crates/server/src/webhook/matching.rs#L1-L35)

## Core Components
Nudge defines two primary webhook input structures and supporting helpers:

### Record Webhook Event
The record event represents changes to domain records such as persons or companies.

| Field | Type | Presence | Description |
|---|---|---|---|
| `targetUrl` | String | Required | The webhook subscription URL that should receive this event. |
| `eventName` | String | Required | Fully qualified event name (for example, `person.created`). |
| `objectMetadata.id` | String | Required | Identifier of the object metadata being modified. |
| `objectMetadata.nameSingular` | String | Required | Singular name of the object (for example, `person`). |
| `workspaceId` | String | Required | Workspace identifier where the record belongs. |
| `webhookId` | String | Required | Identifier of the webhook subscription delivering this payload. |
| `eventDate` | String | Required | RFC3339 timestamp with milliseconds and UTC offset (for example, `2026-07-02T10:00:00.000Z`). |
| `userId` | String | Optional | Identifies the user responsible for triggering the change when available. |
| `workspaceMemberId` | String | Optional | Identifies the workspace member responsible for triggering the change when available. |
| `record` | Object | Required | Record snapshot containing the affected record values. For webhook-related object metadata, sensitive fields can be redacted. |
| `updatedFields` | Array[String] | Optional | Array of field names that changed during an update operation. Absent for create, delete, or when unavailable. |

#### Canonical example shape
Below is a human-readable description of the canonical record payload. No raw JSON code block is included; integrate this shape into your own examples:

- Top-level string fields: `targetUrl`, `eventName`, `workspaceId`, `webhookId`.
- Timestamp string: `eventDate` as RFC3339 with millisecond precision.
- Nested object: `objectMetadata` with fields `id` and `nameSingular`.
- Snapshot object: `record` carrying record-specific fields.
- Optional array: `updatedFields` when present.
- Optional user identity fields: `userId` and `workspaceMemberId`.

**Section sources**
- [payload.rs:1-46](file://rust/crates/server/src/webhook/payload.rs#L1-L46)
- [payload.rs:47-108](file://rust/crates/server/src/webhook/payload.rs#L47-L108)
- [dispatch.rs:214-312](file://rust/crates/server/src/webhook/dispatch.rs#L214-L312)
- [dispatch.rs:366-420](file://rust/crates/server/src/webhook/dispatch.rs#L366-L420)

### Metadata Webhook Event
The metadata event is sent when Nudge metadata changes, such as updating a view definition or collection structure.

| Field | Type | Presence | Description |
|---|---|---|---|
| `targetUrl` | String | Required | Destination webhook URL. |
| `eventName` | String | Required | Metadata event name, commonly under the `metadata.*` namespace. |
| `workspaceId` | String | Required | Workspace scope for the metadata change. |
| `webhookId` | String | Required | Originating webhook subscription identifier. |
| `eventDate` | String | Required | RFC3339 timestamp with milliseconds. |
| `userId` | String | Optional | User responsible for the metadata mutation, when known. |
| `apiKeyId` | String | Optional | API key used for the request if the mutation was authenticated via an API key. |
| `event` | Object | Required | Generic event payload describing the metadata mutation. Its internal fields vary by metadata event type. |

#### Canonical example shape
A metadata event wraps the concrete mutation inside the top-level webhook envelope:

- Envelope fields mirror the record event, except `objectMetadata` and `record` are replaced by `event`.
- Identity may include either `userId` or `apiKeyId`, depending on how the mutation occurred.
- The nested `event` object carries metadata-specific properties such as entity name, mutation kind, identifiers, and property diffs.

**Section sources**
- [payload.rs:11-28](file://rust/crates/server/src/webhook/payload.rs#L11-L28)
- [payload.rs:109-147](file://rust/crates/server/src/webhook/payload.rs#L109-L147)
- [dispatch.rs:312-365](file://rust/crates/server/src/webhook/dispatch.rs#L312-L365)

## Architecture Overview
The webhook processing pipeline transforms incoming event batches into per-webhook HTTP delivery requests:

```mermaid
sequenceDiagram
  participant Batch as "Event batch"
  participant Match as "Matching logic"
  participant Dispatch as "Dispatch preparation"
  participant Pay as "Payload builder"
  participant Sign as "Signature utilities"
  participant Sender as "HTTP sender"

  Batch->>Match: "Find webhooks matching eventName"
  Match-->>Dispatch: "Subscribed WebhookSubscription[]"
  Dispatch->>Pay: "Build RecordWebhookEventInput or MetadataWebhookEventInput"
  Pay->>Pay: "Serialize payload to canonical JSON"
  Pay->>Pay: "Remove secret from webhook records"
  Dispatch->>Sign: "Generate HMAC signature using secret + timestamp + payload JSON"
  Dispatch->>Sender: "Deliver HTTP request with signature headers"
```

**Diagram sources**
- [dispatch.rs:181-365](file://rust/crates/server/src/webhook/dispatch.rs#L181-L365)
- [payload.rs:47-168](file://rust/crates/server/src/webhook/payload.rs#L47-L168)
- [signature.rs:11-33](file://rust/crates/server/src/webhook/signature.rs#L11-L33)
- [matching.rs:1-68](file://rust/crates/server/src/webhook/matching.rs#L1-L68)

## Detailed Component Analysis

### Record Webhook Event Schema
The record payload is produced by constructing a typed input value and serializing it through the payload serializer.

Schema overview:

- Common envelope:
  - `targetUrl`: destination URL.
  - `eventName`: event kind.
  - `objectMetadata.id` and `objectMetadata.nameSingular`: object identity and singular name.
  - `workspaceId` and `webhookId`: scoping identifiers.
  - `eventDate`: timestamp.
- Record-specific fields:
  - `record`: the serialized record object.
  - `updatedFields`: optional list of mutated field names.
- Optional identity fields:
  - `userId`.
  - `workspaceMemberId`.

#### Data flow for record payloads
```mermaid
flowchart TD
  Start(["Incoming internal record event"]) --> ExtractProperties["Extract after/before and updatedFields"]
  ExtractProperties --> ExtractIdentity["Extract userId and workspaceMemberId"]
  ExtractIdentity --> SanitizeRecord["Remove secret field for webhook object metadata"]
  SanitizeRecord --> BuildObjectMetadata["Construct objectMetadata { id, nameSingular }"]
  BuildObjectMetadata --> BuildEnvelope["Build envelope with targetUrl, eventName, workspaceId, webhookId, eventDate"]
  BuildEnvelope --> MergeRecord["Attach record and optional updatedFields"]
  MergeRecord --> Serialize["Serialize to JSON"]
  Serialize --> End(["WebhookDeliveryRequest payload_json"])
```

**Diagram sources**
- [dispatch.rs:146-238](file://rust/crates/server/src/webhook/dispatch.rs#L146-L238)
- [dispatch.rs:240-312](file://rust/crates/server/src/webhook/dispatch.rs#L240-L312)
- [payload.rs:47-147](file://rust/crates/server/src/webhook/payload.rs#L47-L147)

**Section sources**
- [payload.rs:1-46](file://rust/crates/server/src/webhook/payload.rs#L1-L46)
- [payload.rs:47-108](file://rust/crates/server/src/webhook/payload.rs#L47-L108)
- [dispatch.rs:131-238](file://rust/crates/server/src/webhook/dispatch.rs#L131-L238)

### Metadata Webhook Event Schema
Metadata events reuse the same envelope pattern but replace record data with a generic `event` object.

Key differences from record events:
- No `objectMetadata` or `record`.
- Contains `event`, which is supplied by the caller and varies by metadata event type.
- May carry `apiKeyId` instead of record-oriented identity fields.

#### Data flow for metadata payloads
```mermaid
flowchart TD
  Start(["Metadata mutation event"]) --> AssembleInput["Assemble MetadataWebhookEventInput"]
  AssembleInput --> BuildMetadataEnvelope["Build envelope: targetUrl, eventName, workspaceId, webhookId, eventDate"]
  BuildMetadataEnvelope --> AttachIdentity["Attach userId and apiKeyId"]
  AttachIdentity --> AttachEvent["Attach generic event payload"]
  AttachEvent --> Serialize["Serialize to JSON"]
  Serialize --> End(["WebhookDeliveryRequest payload_json"])
```

**Diagram sources**
- [payload.rs:11-28](file://rust/crates/server/src/webhook/payload.rs#L11-L28)
- [payload.rs:109-147](file://rust/crates/server/src/webhook/payload.rs#L109-L147)
- [dispatch.rs:312-365](file://rust/crates/server/src/webhook/dispatch.rs#L312-L365)

**Section sources**
- [payload.rs:109-147](file://rust/crates/server/src/webhook/payload.rs#L109-L147)
- [dispatch.rs:312-365](file://rust/crates/server/src/webhook/dispatch.rs#L312-L365)

### Record Serialization and Secret Removal
Nudge deliberately avoids leaking secrets by sanitizing records before they reach subscribers.

Sanitization rules:
- The removal applies only when processing a webhook event for the `webhook` object metadata.
- If enabled, any `secret` field in the record object is removed.
- Non-object values are returned unchanged.
- Other objects are not sanitized unless their object metadata singular name matches `webhook`.

Security note:
- Do not rely solely on application-side checks to prevent leakage. The implementation enforces removal during transformation for webhook object metadata.

#### Sanitization decision flow
```mermaid
flowchart TD
  Entry(["Receive record for webhook payload"]) --> CheckMode{"Is webhook event for webhook object metadata?"}
  CheckMode -->|"No"| ReturnOriginal["Return record unchanged"]
  CheckMode -->|"Yes"| RemoveSecret["Remove 'secret' field from record object"]
  RemoveSecret --> ReturnClean["Return sanitized record"]
```

**Diagram sources**
- [dispatch.rs:131-165](file://rust/crates/server/src/webhook/dispatch.rs#L131-L165)
- [payload.rs:147-200](file://rust/crates/server/src/webhook/payload.rs#L147-L200)

Serialization details:
- `serialize_payload` performs JSON serialization of the built `Value`.
- Timestamps are rendered using RFC3339 with milliseconds and explicit timezone representation.
- Optional fields (`userId`, `workspaceMemberId`, `updatedFields`) are omitted when absent rather than serialized as nulls.

**Section sources**
- [payload.rs:10-28](file://rust/crates/server/src/webhook/payload.rs#L10-L28)
- [payload.rs:30-46](file://rust/crates/server/src/webhook/payload.rs#L30-L46)
- [payload.rs:47-108](file://rust/crates/server/src/webhook/payload.rs#L47-L108)
- [payload.rs:147-168](file://rust/crates/server/src/webhook/payload.rs#L147-L168)

### Canonical JSON Sorting for Deterministic Signature Computation
Although signature computation combines the payload string with additional headers, the payload itself follows a deterministic ordering policy through recursive canonicalization of map keys.

Behavior:
- Map/object values have their keys sorted lexicographically.
- Array values preserve element order.
- Scalar values are preserved unchanged.
- This canonicalization is especially important for stable delivery ID generation.

Delivery IDs:
- Delivery IDs are computed over a materialization including constant prefix, workspace ID, webhook ID, event name, object metadata identifiers, and the canonicalized event.
- This guarantees that reordering object keys in upstream events does not produce different delivery IDs.

Recommended consumer behavior:
- Treat JSON payloads as unordered maps.
- Do not assume field order beyond documented semantics.
- Compare payloads semantically when deduplicating or verifying content.

**Section sources**
- [dispatch.rs:166-213](file://rust/crates/server/src/webhook/dispatch.rs#L166-L213)

### Signature and Headers
HMAC-based signatures protect webhook responses against tampering and replay.

Headers:
- `X-Twenty-Webhook-Timestamp`: current epoch milliseconds.
- `X-Twenty-Webhook-Signature`: hexadecimal HMAC-SHA256 digest.
- `X-Twenty-Webhook-Nonce`: random hex nonce for replay protection.
- `X-Twenty-Webhook-Delivery-Id`: unique delivery identifier for the specific request.

Signing formula:
- Compute HMAC-SHA256 over the byte sequence: `timestamp`, followed by a colon, followed by the already-serialized payload JSON string.
- Encode the result as lowercase hexadecimal.

Secret management:
- Use the webhook subscription’s configured secret.
- Regenerate secrets according to your rotation policy.
- Validate timestamps locally to accept only recent deliveries.
- Reject duplicate nonces within your accepted time window.

**Section sources**
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)

### Matching Context for Payload Routing
While not part of the payload schema itself, understanding matching is useful because `eventName` drives selection:
- Events match subscriptions exactly, by operation wildcard, by object wildcard, or by universal wildcard.
- Some operations such as workflow updates are matched exactly to avoid unintentional broadcasts.
- Metadata events use dedicated wildcard patterns under the `metadata.*` namespace.

This confirms why payload `eventName` must remain consistent with subscription filters.

**Section sources**
- [matching.rs:1-110](file://rust/crates/server/src/webhook/matching.rs#L1-L110)

## Dependency Analysis
The following diagram shows how the core modules collaborate during webhook payload construction:

```mermaid
graph LR
  M["matching.rs"] --> D["dispatch.rs"]
  P["payload.rs"] --> D
  D --> S["signature.rs"]
```

Relationships:
- `dispatch.rs` consumes `payload.rs` types and builders.
- `dispatch.rs` calls matching logic to find applicable webhook subscriptions.
- `dispatch.rs` builds serialized JSON strings consumed by signature computation and transport.
- `signature.rs` exports header constants, timestamp formatting, and HMAC helpers.

**Diagram sources**
- [dispatch.rs:1-90](file://rust/crates/server/src/webhook/dispatch.rs#L1-L90)
- [payload.rs:47-168](file://rust/crates/server/src/webhook/payload.rs#L47-L168)
- [signature.rs:1-33](file://rust/crates/server/src/webhook/signature.rs#L1-L33)
- [matching.rs:1-68](file://rust/crates/server/src/webhook/matching.rs#L1-L68)

## Performance Considerations
- Payload serialization is direct: the implemented serializer does not add extra canonicalization for webhook envelopes. Canonicalization is mainly used for stable delivery IDs.
- Batch delivery splits webhook dispatch into chunks of twenty concurrent requests to limit concurrency while still delivering work efficiently.
- Optional fields are omitted rather than represented as null, keeping payloads small and unambiguous.
- Duplicate-safe delivery IDs depend on canonicalized event shapes, so downstream callers can normalize large events if needed before comparison.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide
Common issues and recommended remedies:

| Symptom | Likely cause | Recommended action |
|---|---|---|
| Missing `userId` or `workspaceMemberId` | These fields were not provided by the originating event. | Verify the internal event source supplies these identifiers only when available. |
| Missing `updatedFields` | Not all operations carry updated field names. | Only treat presence as informative; absence does not necessarily mean no changes occurred. |
| Unexpected secret appearing in record | Incorrectly treating a webhook-event record or applying sanitization outside the intended path. | Confirm that record transformation applies only to webhook object metadata and that `remove_secret_from_webhook_record` is used. |
| Signature verification fails | Timestamp expired, nonce reuse, payload mismatch, or wrong secret. | Validate timestamp within an acceptable window, reject reused nonces, verify exact serialized payload bytes, and confirm subscription secret equality. |
| Consumer treats field order as stable | Assuming JSON map ordering. | Normalize and compare payloads semantically. |
| Metadata event not delivered | Subscription filter does not cover the metadata event name or wildcard. | Review `metadata.*` matching patterns and adjust webhook subscription operations accordingly. |

**Section sources**
- [payload.rs:147-200](file://rust/crates/server/src/webhook/payload.rs#L147-L200)
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [matching.rs:1-110](file://rust/crates/server/src/webhook/matching.rs#L1-L110)
- [dispatch.rs:312-365](file://rust/crates/server/src/webhook/dispatch.rs#L312-L365)

## Conclusion
Nudge’s webhook payload format separates a common envelope from event-specific bodies:
- Record events contain a record snapshot, optional changed-field list, and optional user/member identity.
- Metadata events wrap a generic event payload with optional user or API key identity.
- All timestamps are RFC3339 with milliseconds.
- Sensitive secret fields are removed from webhook object records during transformation.
- Canonical JSON is used for stable delivery ID computation, and signed delivery uses HMAC-SHA256 over the serialized payload, timestamp, and subscription secret.

Integrators should parse payloads semantically, validate signature headers, respect field presence rules, and handle optional identity and update-field data robustly.