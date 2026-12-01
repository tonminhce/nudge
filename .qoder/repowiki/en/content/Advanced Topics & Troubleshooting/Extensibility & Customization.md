# Extensibility & Customization

<cite>
**Referenced Files in This Document**   
- [README.md](file://README.md)
- [FEATURE-PARITY.md](file://rust/FEATURE-PARITY.md)
- [DECISIONS.md](file://rust/DECISIONS.md)
- [MAP.md](file://rust/MAP.md)
- [HANDOFF-2026-11-28.md](file://rust/HANDOFF-2026-11-28.md)
- [workers-workflows-integrations.md](file://rust/research/workers-workflows-integrations.md)
- [storage.rs](file://rust/crates/server/src/file/storage.rs)
- [local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- [s3.rs](file://rust/crates/server/src/file/drivers/s3.rs)
- [field.rs](file://rust/crates/server/src/metadata/builders/field.rs)
- [validate.rs](file://rust/crates/server/src/metadata/validate.rs)
- [sender.rs](file://rust/crates/server/src/email/sender.rs)
- [smtp.rs](file://rust/crates/server/src/email/smtp.rs)
- [config.rs](file://rust/crates/server/src/email/config.rs)
- [service.rs](file://rust/crates/server/src/webhook/service.rs)
- [queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [signature.rs](file://rust/crates/server/src/webhook/signature.rs)
- [sso.rs](file://rust/crates/server/src/auth/sso.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Extension Points](#core-extension-points)
4. [Architecture Overview](#architecture-overview)
5. [Custom Field Types](#custom-field-types)
6. [Storage Backend Extension](#storage-backend-extension)
7. [Email System Customization](#email-system-customization)
8. [Webhook Customization](#webhook-customization)
9. [Authentication Provider Extension](#authentication-provider-extension)
10. [Permissions Extension](#permissions-extension)
11. [Plugin Architecture Considerations](#plugin-architecture-considerations)
12. [Performance Considerations](#performance-considerations)
13. [Troubleshooting Guide](#troubleshooting-guide)
14. [Conclusion](#conclusion)

## Introduction
Nudge is a high-performance, self-hosted CRM implemented as a Rust service plus a static Leptos UI. At present, it is porting Twenty CRM 2.61.0 in waves: the server foundation, authentication, metadata engine foundations, query surface, and selected integration surfaces are under active development, while some higher-level features are still open.

From an extensibility standpoint, Nudge already exposes several concrete customization points through its file storage layer, email drivers, webhook queue and delivery pipeline, authentication routes, metadata field definitions, and validation layers. This document focuses on where to extend the codebase for custom field types, alternative storage backends, alternative email providers, transformed webhook payloads, signature verification, new OAuth or SSO integrations, custom permission logic, and plugin-oriented future directions.

[No sources needed since this section summarizes without analyzing specific files]

## Project Structure
The repository is organized around three major Rust crates:

- `crates/core` — shared primitives such as environment-driven configuration, error types, and identifiers.
- `crates/server` — the axum + tokio + sqlx service: database migrations, the dynamic metadata engine, GraphQL/REST record API entry points, files, webhooks, authentication, permissions, email, and queue-related subsystems.
- The Leptos UI lives elsewhere in this port and is served by Tauri in production, but most extensibility occurs at the server level because clients use the HTTP/GraphQL contract rather than directly modifying the UI build.

```mermaid
graph TB
    Client["HTTP/GraphQL/REST Client"] --> Server["Nudge Server<br/>axum · tokio · sqlx"]
    Server --> MetadataEngine["Metadata Engine<br/>Objects, Fields, Indexes"]
    Server --> Auth["Authentication<br/>Passwords, API Keys, SSO, 2FA"]
    Server --> Storage["File Storage<br/>Local / S3"]
    Server --> Email["Email Service<br/>Logger / SMTP"]
    Server --> Webhooks["Webhook Pipeline<br/>Queue, Dispatch, Signature"]
    Server --> Permissions["Permissions Kernel"]
    Server --> DB["PostgreSQL"]
    Server --> Redis["Redis<br/>Cache, Queues, Tokens"]
```

**Diagram sources**
- [README.md:160-200](file://README.md#L160-L200)
- [MAP.md:55-95](file://rust/MAP.md#L55-L95)
- [workers-workflows-integrations.md:15-80](file://rust/research/workers-workflows-integrations.md#L15-L80)

### Key Source Modules Used Here
| Area | Relevant Paths | Extensibility Role |
|---|---|---|
| Files | `crates/server/src/file/storage.rs`, `local.rs`, `s3.rs` | Driver abstraction for persistent blob storage |
| Fields | `crates/server/src/metadata/builders/field.rs`, `validate.rs` | Runtime object and field metadata validation and mutation flow |
| Email | `crates/server/src/email/sender.rs`, `smtp.rs`, `config.rs` | Driver selection, retry, SMTP transport, and configuration |
| Webhooks | `crates/server/src/webhook/service.rs`, `queue.rs`, `dispatch.rs`, `signature.rs` | Queue-backed delivery, payload transformation, rate limiting, HMAC signatures |
| Auth SSO | `crates/server/src/auth/sso.rs` | Route assembly and exchange-token endpoint |
| Planning | `DECISIONS.md`, `FEATURE-PARITY.md`, `MAP.md`, research docs | Wave boundaries and architectural guarantees |

**Section sources**
- [README.md:135-200](file://README.md#L135-L200)
- [MAP.md:55-110](file://rust/MAP.md#L55-L110)
- [DECISIONS.md:1-79](file://rust/DECISIONS.md#L1-L79)

## Core Extension Points
Nudge does not currently implement a generic runtime plugin loader. Instead, extensions are applied either by editing the Rust source tree and rebuilding the server or by configuring existing pluggable subsystems:

| Extension Type | Current Extension Model | Recommended Approach |
|---|---|---|
| Custom field type | Edit metadata builders and validators; map to existing flat types when parity requires it | Add field metadata shape, validation rules, DDL mapping, serialization, and UI renderer together |
| Custom file backend | Add a new Rust driver and register it through the storage factory | Implement read, write, metadata, rename, delete, and optional presigned URL behavior |
| Custom email provider | Use driver selection today; add another provider if the logger and SMTP drivers are insufficient | Create a new `EmailDriver` variant with typed transport options |
| Webhook transformations | Customize dispatch transformers and queue workers before HTTP send | Extend preparation functions and signing configuration |
| Authentication provider | Register routes and stateful flows under the SSO module | Implement a provider module and wire it into route assembly and token issuance |
| Permission rule | Modify the kernel, model, and loader under the permissions module | Respect existing workspace-scoped rules and PostgreSQL row-level security constraints |

**Section sources**
- [FEATURE-PARITY.md:1-27](file://rust/FEATURE-PARITY.md#L1-L27)
- [DECISIONS.md:10-42](file://rust/DECISIONS.md#L10-L42)
- [MAP.md:76-110](file://rust/MAP.md#L76-L110)

## Architecture Overview
Most extensibility paths funnel through well-defined server modules. The following diagram maps extension areas to their primary implementation files.

```mermaid
graph LR
    FE["Client / Frontend / Desktop App"] --> API["Server Entry<br/>GraphQL / REST"]

    subgraph "Extensible Layers"
      API --> Meta["Field Metadata Builders<br/>field.rs, validate.rs"]
      API --> File["File Storage<br/>storage.rs, local.rs, s3.rs"]
      API --> Mail["Email Service<br/>sender.rs, smtp.rs, config.rs"]
      API --> Web["Webhook Service<br/>service.rs, queue.rs, dispatch.rs, signature.rs"]
      API --> Sso["Auth SSO Router<br/>sso.rs"]
      API --> Perm["Permissions Kernel"]
    end

    subgraph "Backends"
      Pg["PostgreSQL"]
      Rd["Redis"]
      FS["Local Filesystem"]
      ObjectStore["Object Store (S3-compatible)"]
      SMTP["SMTP Server"]
      Target["Webhook Target Endpoint"]
    end

    Meta --> Pg
    File --> FS
    File --> ObjectStore
    Mail --> SMTP
    Web --> Rd
    Web --> Target
    Sso --> Pg
    Sso --> Rd
    Perm --> Pg
```

**Diagram sources**
- [storage.rs:1-120](file://rust/crates/server/src/file/storage.rs#L1-L120)
- [sender.rs:1-80](file://rust/crates/server/src/email/sender.rs#L1-L80)
- [service.rs:1-120](file://rust/crates/server/src/webhook/service.rs#L1-L120)
- [sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)

**Section sources**
- [service.rs:100-200](file://rust/crates/server/src/webhook/service.rs#L100-L200)
- [storage.rs:120-250](file://rust/crates/server/src/file/storage.rs#L120-L250)
- [sender.rs:80-150](file://rust/crates/server/src/email/sender.rs#L80-L150)

## Custom Field Types
Nudge’s data model is driven by runtime metadata: objects, fields, indexes, search fields, matrix relations, reports, and related entities are managed through flat metadata shapes and builders. New field types require coordination between:

1. **Flat metadata representation:** the field metadata structure includes identifiers, parent object association, label/name sync, enum values, searchability, audit logging, UI editability, overrides, universal settings, and type information.
2. **Validation logic:** creation and deletion of fields check owner object presence, remote-object mutability, duplicate universal identifiers, label-name alignment, enum option requirements, system field protections, morph-relation head behavior, label identifier references, and cross-entity uniqueness.
3. **Database mapping:** standard objects, field flattening, composite column naming, and DDL generation are part of the metadata and query layer; adding a custom field generally means ensuring that the database column layout, serialization, filtering, ordering, and query projections match upstream expectations when maximum parity is required.
4. **Serialization and deserialization:** field values are represented in flat JSON-like structures so they can be validated, migrated, projected, and returned over GraphQL or REST.
5. **UI rendering:** while front-end UI files live outside this Rust crate list, the metadata builder shows explicit control surfaces such as whether a field is searchable, audit-logged, UI-editable, or controlled by overrides—this is typically where UI renderer registration or editor metadata would be coordinated in a full product extension.

```mermaid
flowchart TD
    Start["Create or Update Field Metadata"] --> ResolveParent["Resolve Parent Object"]
    ResolveParent --> CheckRemote{"Is Remote Object?"}
    CheckRemote -->|Yes| Reject["Reject Write"]
    CheckRemote -->|No| DuplicateCheck["Check Universal Identifier Duplication"]
    DuplicateCheck --> NameSync{"Label Name Synced?"}
    NameSync -->|No| LabelError["Validate Label vs Name"]
    NameSync --> EnumCheck{"Is Enum Type With Options?"}
    EnumCheck -->|Empty| InvalidEnum["Reject Missing Enum Values"]
    EnumCheck --> ValidationComplete["Collect Validation Errors"]
    LabelError --> ValidationComplete
    InvalidEnum --> ValidationComplete
    ValidationComplete --> HasErrors{"Errors Present?"}
    HasErrors -->|Yes| Fail["Return Failed Flat Entity Validation"]
    HasErrors -->|No| CreateAction["Build Creation Action"]
    CreateAction --> Persist["Persist Through Metadata Orchestrator"]
```

**Diagram sources**
- [field.rs:60-150](file://rust/crates/server/src/metadata/builders/field.rs#L60-L150)
- [validate.rs:1-80](file://rust/crates/server/src/metadata/validate.rs#L1-L80)

### Data Validation Guidelines
- Do not treat every field value as a free-form string: use the metadata-provided `field_type` and option set to constrain inputs.
- Preserve upstream type compatibility because the project targets parity with a live reference schema; introducing arbitrary JSON-only columns can break generated GraphQL or database queries.
- Validate both single-record mutations and cross-entity actions: a field may look valid locally but violate object label identifier or uniqueness rules.
- Treat system fields and morph heads as protected: these restrictions prevent breaking platform-controlled labels or compound relation graphs.
- Reuse existing validation errors consistently so operators see predictable codes like missing field metadata, invalid field input, disallowed mutations, or entity existence conflicts.

### Serialization and Database Mapping Guidance
- Map readable/writable scalar types through the metadata engine’s flat representation rather than bypassing it.
- Ensure composite fields continue producing flat columns instead of opaque nested JSON unless the design explicitly supports polymorphic blobs.
- Keep index and search configuration aligned with allowed label-identifier and searchable field types.
- When extending serializers, test both reads and writes because metadata-driven schemas drive generated database tables.

**Section sources**
- [field.rs:1-170](file://rust/crates/server/src/metadata/builders/field.rs#L1-L170)
- [validate.rs:1-120](file://rust/crates/server/src/metadata/validate.rs#L1-L120)

## Storage Backend Extension
Nudge’s file system is intentionally small but layered: public operations flow through `ValidatedDriver` and `Writer`, which delegate to a raw driver, typically `LocalDriver` or `S3Driver`. This makes it straightforward to add another protocol adapter.

### Existing Abstractions
- `StoredFile` represents size and optional checksum.
- `StorageError` expresses “not found”, “access denied”, “invalid path”, “precondition failed”, and backend errors.
- `FileLocation` identifies storage scope using workspace ID, application universal identifier, and folder.
- `RawDriver` and `ValidatedDriver` expose start-write, metadata lookup, prefix scan, range-open reads, rename, delete, and presigned URL helpers.
- `Writer` abstracts chunked writing and lifecycle methods like finish and abort.

```mermaid
classDiagram
    class StoredFile {
        +u64 size
        +string checksum
    }

    class StorageError {
        <<enum>>
        FileNotFound
        AccessDenied
        InvalidPath
        PreconditionFailed
        Backend
    }

    class FileLocation {
        +uuid workspace_id
        +uuid application_universal_identifier
        +FileFolder folder
    }

    class ValidatedDriver {
        +start_write(file_path, content_type) Writer
        +metadata(file_path) StoredFile
        +read_prefix(file_path, byte_count) Vec<u8>
        +open_read(file_path, start, length) Body
        +rename(from, to, if_match_checksum) void
        +delete(file_path) void
        +presigned_upload_url(...) String?
        +presigned_download_url(...) String?
    }

    class LocalDriver
    class S3Driver
    class Writer {
        +write(chunk) void
        +finish() void
        +abort() void
    }

    ValidatedDriver --> LocalDriver : "delegates"
    ValidatedDriver --> S3Driver : "delegates"
    ValidatedDriver --> Writer : "returns"
```

**Diagram sources**
- [storage.rs:1-120](file://rust/crates/server/src/file/storage.rs#L1-L120)

### Adding a New Driver
To add a new backend:

1. Create a new driver module, such as `drivers/custom_store.rs`, implementing the same logical capabilities as `LocalDriver` and `S3Driver`: start streaming writes, stream or copy downloads, inspect metadata, rename files atomically when supported, and delete safely.
2. Add it to the `RawDriver` enum alongside `Local` and `S3`.
3. Update `ValidatedDriver` method arms so every public operation delegates to the new variant.
4. Enforce path safety in the driver as the local driver does: resolve canonical roots, reject unsafe components, verify expected directory layouts, and deny symlinks crossing into unintended scopes.
5. If pre-signed URLs are useful, implement upload/download URL generation conditionally the way the S3 driver does.
6. Configure the driver through the server’s environment-driven configuration, keeping credentials out of logs.

```mermaid
sequenceDiagram
    participant Caller as "File Upload Handler"
    participant Storage as "FileStorage"
    participant Driver as "ValidatedDriver"
    participant NewDriver as "New Driver Adapter"
    participant Writer as "Writer"
    participant Backend as "Custom Storage Protocol"

    Caller->>Storage: validate(location, resource_path)
    Storage-->>Caller: resource storage path
    Caller->>Driver: start_write(storage_path, content_type)
    Driver->>NewDriver: delegated start_write(path, content_type)
    NewDriver-->>Driver: Writer instance
    Driver-->>Caller: Writer instance
    loop Upload chunks
        Caller->>Writer: write(chunk)
        Writer->>Backend: protocol write call
    end
    Caller->>Writer: finish()
    Writer->>Backend: finalize upload
    Caller-->>Caller: receive stored file metadata
```

**Diagram sources**
- [storage.rs:60-210](file://rust/crates/server/src/file/storage.rs#L60-L210)

### Important Security Boundaries
- Path validation is central: both the storage factory and individual drivers must ensure requests cannot escape workspace/application/folder boundaries.
- Symbolic links should not allow access outside the configured root scope.
- Rename operations should preserve conditional integrity via precondition checks when possible.
- Credentials and endpoints for S3-compatible backends must be validated, sanitized, and never logged as plain URLs.

**Section sources**
- [storage.rs:1-250](file://rust/crates/server/src/file/storage.rs#L1-L250)
- [local.rs:1-120](file://rust/crates/server/src/file/drivers/local.rs#L1-L120)
- [s3.rs:1-120](file://rust/crates/server/src/file/drivers/s3.rs#L1-L120)

## Email System Customization
The email system is currently configurable between a logger driver for testing and an SMTP sender for production-like delivery. Retry behavior and transport options are explicitly modeled.

### Configuration Model
- `EmailDriver` distinguishes `Logger` from `SMTP`.
- `SmtpTransportOptions` holds host, port, optional user/password, TLS-related flags, and optional SMTP client name.
- `EmailSendConfig` contains the selected driver, default sender name/address, and SMTP options.
- Environment variables include `EMAIL_DRIVER`, `EMAIL_SMTP_HOST`, `EMAIL_SMTP_PORT`, `EMAIL_SMTP_USER`, `EMAIL_SMTP_PASSWORD`, `EMAIL_SMTP_NO_TLS`, `EMAIL_SMTP_NAME`, `EMAIL_FROM_NAME`, and `EMAIL_FROM_ADDRESS`.

```mermaid
stateDiagram-v2
    [*] --> Initialized
    Initialized --> LoggerDriver : "EMAIL_DRIVER=LOGGER"
    Initialized --> SmtpDriver : "EMAIL_DRIVER=SMTP"
    SmtpDriver --> Sent : "send succeeded"
    SmtpDriver --> Retrying : "temporary failure"
    Retrying --> SmtpDriver : "retry limit not reached"
    Retrying --> Failed : "attempt budget exhausted"
    LoggerDriver --> Sent : "always succeeds"
    Failed --> [*]
```

**Diagram sources**
- [sender.rs:1-150](file://rust/crates/server/src/email/sender.rs#L1-L150)
- [config.rs:1-120](file://rust/crates/server/src/email/config.rs#L1-L120)

### SMTP Provider Integration
The current SMTP implementation talks directly to a TCP-based SMTP server using a minimal async reader/writer layer, supporting plain and TLS connections. It validates multi-line replies, handles EHLO responses, normalizes headers, and formats RFC 822 messages with quoted-printable body handling.

To integrate a different provider today, there are two practical options:

1. **Use an external relay:** keep `EmailDriver::Smtp`, point it at a compliant MTA such as Postfix, Exim, Amazon SES relay, SendGrid relay, or another TLS-enabled SMTP endpoint.
2. **Add a new driver:** extend `EmailDriver` and add corresponding transport options, then branch the dispatcher similarly to logger and SMTP variants. This keeps provider-specific TLS, authentication mechanisms, message encoding, rate-limiting, or regional endpoints isolated.

```mermaid
sequenceDiagram
    participant Service as "Email Service"
    participant Sender as "sender.rs"
    participant Config as "EmailSendConfig"
    participant SMTP as "smtp.rs"
    participant Relay as "SMTP Server"

    Service->>Sender: send(config, message)
    Sender->>Config: inspect driver
    alt Logger Driver
        Sender->>Service: log formatted message
    else SMTP Driver
        Sender->>SMTP: send(options, message)
        SMTP->>Relay: establish connection and handshake
        SMTP->>Relay: authenticate when supported
        SMTP->>Relay: deliver RFC 822 message
        Relay-->>SMTP: accept reply
        SMTP-->>Sender: success or protocol/TLS error
    end
```

**Diagram sources**
- [sender.rs:80-150](file://rust/crates/server/src/email/sender.rs#L80-L150)
- [smtp.rs:1-120](file://rust/crates/server/src/email/smtp.rs#L1-L120)
- [config.rs:100-200](file://rust/crates/server/src/email/config.rs#L100-L200)

### Retry and Backoff
- The default retry limit is 3 attempts, giving a total of 4 sends.
- Strategy is exponential backoff with a base delay of 5 seconds and jitter up to half the base delay.
- A helper returns a `Duration` per attempt, making it easy to swap strategies if a later worker layer introduces job queues.

```mermaid
flowchart TD
    Start["Attempt Send"] --> TrySend["Call Driver"]
    TrySend --> Success{"Delivery Success?"}
    Success -->|Yes| Done["Return Ok"]
    Success -->|No| AttemptLimit{"More Attempts Allowed?"}
    AttemptLimit -->|No| Fail["Return Last Error"]
    AttemptLimit -->|Yes| Wait["Exponential Backoff + Jitter"]
    Wait --> TrySend
```

**Diagram sources**
- [sender.rs:1-80](file://rust/crates/server/src/email/sender.rs#L1-L80)

**Section sources**
- [config.rs:1-200](file://rust/crates/server/src/email/config.rs#L1-L200)
- [smtp.rs:1-150](file://rust/crates/server/src/email/smtp.rs#L1-L150)
- [sender.rs:1-150](file://rust/crates/server/src/email/sender.rs#L1-L150)

## Webhook Customization
Webhooks are event-aware, queued, retried, signed, and rate-limited. The current Rust server uses Redis-backed queuing with Lua scripts rather than BullMQ.

### Payload Transformation Flow
Event batches pass through matching and preparation before being enqueued as webhook delivery jobs. Record events carry object identifiers, timestamps, actor context, record snapshot, updated fields, and per-subscription target URL, webhook ID, secret, and delivery identifier. Signatures are generated from the configured secret, timestamp, payload JSON, nonce, and delivery identifier.

```mermaid
sequenceDiagram
    participant EventProducer as "Record Workflow"
    participant Dispatcher as "WebhookDispatcher"
    participant Matching as "Matching Layer"
    participant Transform as "Preparation/Transform"
    participant Queue as "RedisWebhookQueue"
    participant Worker as "Worker Loop"
    participant Sig as "Signature Module"
    participant Target as "Customer Endpoint"

    EventProducer->>Dispatcher: batch event
    Dispatcher->>Matching: find subscriptions
    Matching-->>Dispatcher: matching webhooks
    Dispatcher->>Transform: prepare deliveries
    Transform->>Queue: enqueue many jobs
    Queue-->>Worker: claim due job
    Worker->>Sig: generate timestamp + signature
    Worker->>Target: HTTP POST with signature headers
    Target-->>Worker: HTTP status/response
    Worker->>Queue: finish or retry
```

**Diagram sources**
- [service.rs:120-250](file://rust/crates/server/src/webhook/service.rs#L120-L250)
- [dispatch.rs:1-150](file://rust/crates/server/src/webhook/dispatch.rs#L1-L150)
- [queue.rs:1-120](file://rust/crates/server/src/webhook/queue.rs#L1-L120)
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)

### Payload Transformation Guidance
- The preparation step is the safest place to transform outbound payloads for subscribers without altering internal event shapes.
- Keep original event semantics stable: do not mutate the event that caused the webhook unless you also normalize what downstream subscribers expect.
- Separate metadata-event records from record-event records, since they carry different input shapes.
- Avoid sending sensitive secrets inside delivered payloads; store them server-side and use them only for signature construction.

### Retry Logic Configuration
Current retry behavior is defined by:

| Setting | Meaning |
|---|---|
| `WEBHOOK_QUEUE_PREFIX` | Redis key namespace |
| `WEBHOOK_QUEUE_POLL_INTERVAL_MS` | Idle polling interval |
| `WEBHOOK_QUEUE_LEASE_MS` | Lease lifetime for claimed jobs |
| `WEBHOOK_QUEUE_RECEIPT_TTL_MS` | Receipt TTL window |
| `WEBHOOK_MAX_ATTEMPTS` | Maximum delivery attempts |
| `WEBHOOK_RETRY_INITIAL_DELAY_MS` | Initial backoff |
| `WEBHOOK_RETRY_MAX_DELAY_MS` | Upper bound for retries |

Queuing uses Redis hash, sorted set, and Lua scripts for atomic enqueue, claim, release, finish, and discard operations. Retries are tracked by incrementing an attempts counter and scheduling due times.

```mermaid
flowchart TD
    Enqueue["Enqueue Prepared Delivery"] --> CheckDuplicate{"Duplicate Exists?"}
    CheckDuplicate -->|Yes| Drop["Skip Insertion"]
    CheckDuplicate -->|No| HashJob["Store Job Hash"]
    HashJob --> DueQueue["Schedule Due Time"]
    DueQueue --> Claim["Worker Claims Due Job"]
    Claim --> Deliver["Call Target Endpoint"]
    Deliver --> Outcome{"Success?"}
    Outcome -->|Yes| Finish["Remove From Active"]
    Outcome -->|No| Attempts{"Attempts < Max?"}
    Attempts -->|Yes| Reschedule["Increase Delay and Schedule Again"]
    Attempts -->|No| Expire["Leave As Failed For Operator Review"]
```

**Diagram sources**
- [queue.rs:120-300](file://rust/crates/server/src/webhook/queue.rs#L120-L300)
- [service.rs:120-250](file://rust/crates/server/src/webhook/service.rs#L120-L250)

### Signature Verification Setup
For consumers verifying incoming Nudge webhooks:

| Header | Purpose |
|---|---|
| `X-Twenty-Webhook-Timestamp` | Millisecond epoch timestamp used in the signature |
| `X-Twenty-Webhook-Signature` | Hex-encoded HMAC-SHA256 digest |
| `X-Twenty-Webhook-Nonce` | Random nonce associated with the delivery |
| `X-Twenty-Webhook-Delivery-Id` | Idempotent delivery identifier |

Verification procedure:

1. Reject requests older than your configured tolerance.
2. Read the plaintext request body exactly as received.
3. Compute HMAC-SHA256 over `timestamp:predicate_or_payload`, using the subscriber’s stored webhook secret.
4. Compare the resulting hex string with the `X-Twenty-Webhook-Signature` header.
5. Optionally compare the nonce or delivery identifier for replay protection on idempotent receivers.

```mermaid
flowchart TD
    Receive["Receive Webhook Request"] --> ValidateTimestamp["Check Timestamp Window"]
    ValidateTimestamp -->|Expired| RejectOld["Reject"]
    ValidateTimestamp --> ReadBody["Read Raw Body"]
    ReadBody --> ComputeHmac["Compute HMAC(secret, timestamp+:+payload)"]
    ComputeHmac --> Compare["Compare Hex Signature"]
    Compare -->|Mismatch| RejectInvalid["Reject"]
    Compare -->|Match| Accept["Accept Request"]
```

**Diagram sources**
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [dispatch.rs:1-100](file://rust/crates/server/src/webhook/dispatch.rs#L1-L100)

**Section sources**
- [service.rs:120-250](file://rust/crates/server/src/webhook/service.rs#L120-L250)
- [queue.rs:1-250](file://rust/crates/server/src/webhook/queue.rs#L1-L250)
- [dispatch.rs:1-150](file://rust/crates/server/src/webhook/dispatch.rs#L1-L150)
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)

## Authentication Provider Extension
Nudge implements password, API key, session cookie, JWT, invitation and exchange-token workflows, and several SSO strategies. The SSO router registers Google, Microsoft, OpenID Connect, and SAML handlers, plus a unified exchange-token endpoint that converts an SSO exchange token into workspace-agnostic tokens and cookies.

### SSO Routes and Token Exchange
The SSO module exposes:

- `/auth/google` and `/auth/google/redirect`
- `/auth/microsoft` and `/auth/microsoft/redirect`
- `/auth/oidc/login/{identityProviderId}` and `/auth/oidc/callback`
- `/auth/saml/metadata/{identityProviderId}`, `/auth/saml/login/{identityProviderId}`, `/auth/saml/callback/{identityProviderId}`
- `/auth/sso/exchange-token`

Exchange flow consumes a stored SSO exchange token, issues a workspace-agnostic access token and refresh token, creates a session, and returns normalized token fields compatible with the rest of the authentication pipeline.

```mermaid
sequenceDiagram
    participant Client as "Third-party Client"
    participant SSO as "SSO Router"
    participant Flow as "SSO Flow State"
    participant Auth as "Auth Token Service"
    participant Session as "Session Manager"

    Client->>SSO: POST /auth/sso/exchange-token
    SSO->>Flow: consume_sso_exchange_token(token)
    Flow-->>SSO: consumed principal info
    SSO->>Auth: issue workspace-agnostic access token
    SSO->>Auth: issue refresh token
    SSO->>Session: issue session cookies
    Session-->>SSO: cookies
    SSO-->>Client: access token, refresh token, normalized token pair
```

**Diagram sources**
- [sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)

### Adding a New OAuth or OIDC Provider
Recommended steps:

1. Create a new provider module such as `auth/sso/new_provider.rs`, modeling identity discovery, authorization redirect, callback parsing, token exchange, user profile extraction, and error propagation similar to the existing OIDC/Google/Microsoft implementations referenced by the SSO router.
2. Wire the new routes into the SSO router’s `Router` so providers can be discovered by their identity provider identifiers.
3. Ensure state handling matches existing patterns: PKCE verifier, relay parameters, workspace invite information, locale, return path, and retry counters must remain deterministic.
4. Reuse token issuance through the existing auth services; do not bypass JWT or refresh token creation.
5. Test both redirect failure and callback failure paths before considering the provider production-ready.

### Current ADR Constraints Worth Noting
- OIDC id-token verification is RS256 only against cached JWKS discovery.
- SAML support includes SP metadata, login, assertion parsing, audience/recipient checks, and replay protection, but signature verification is guarded by an explicit configuration flag and defaults to disabled.
- These limitations make sense to consider before adding enterprise-grade SSO integrations.

**Section sources**
- [sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)
- [DECISIONS.md:72-79](file://rust/DECISIONS.md#L72-L79)

## Permissions Extension
Permissions are enforced through a kernel and model in the server crate. Row-level security policies, context construction, access groups, and validation rules determine whether a principal can access workspaces, objects, fields, or rows. Extending permission rules involves more than changing an in-memory predicate: database-level RLS and audit consequences must align.

### Extension Guidance
- Prefer declarative rules where possible, using workspace membership, roles, access groups, and built-in policy conditions.
- When adding object-specific rules, update the kernel and model layers consistently so generated GraphQL and REST execution paths enforce the same constraints.
- Respect reserved permission flags and workspace-wide settings; avoid hardcoding bypasses.
- Be cautious with relation-hop visibility and channel-redaction surfaces; parity notes indicate certain sensitive redaction differences between community and enterprise products.

**Section sources**
- [MAP.md:95-110](file://rust/MAP.md#L95-L110)
- [FEATURE-PARITY.md:8-18](file://rust/FEATURE-PARITY.md#L8-L18)

## Plugin Architecture Considerations
Today, Nudge’s primary extension boundary is the Rust service itself: extensions are added as server modules, configuration, or database schema changes, not as dynamically loaded plugins. Research documents describe planning for workers, workflows, queues, cron, and integrations, indicating that a richer worker and workflow ecosystem is intended—but wave 7 remains open.

### Planned Background Processing and Queues
Upstream Twenty uses BullMQ with multiple queues and custom Lua-based fairness and memory-limiting layers. Nudge explicitly plans its own queue implementation and is not reproducing BullMQ internals merely for compatibility; it targets compatible queue names and job payloads so handler migration is manageable.

| Area | Current Nudge State | Future Plan |
|---|---|---|
| Jobs | Limited per-feature background processing and queue-backed webhooks | Full queue system for workflows, messaging, calendar sync, AI agents, billing |
| Queues | Redis-backed webhook delivery queue with Lua scripts | Own queue layer replacing BullMQ usage |
| Workflows | Planned | Visual automation triggers and actions |
| External Integrations | Files, SMTP/S3, webhooks, auth providers | Workers and workflow-based integrations |

```mermaid
graph LR
    Admin["Admin Configuration"] --> Workflow["Workflow Definition"]
    Workflow --> Trigger["Trigger Layer<br/>Webhook / Cron / Record / Manual"]
    Trigger --> Queue["Future Worker Queue"]
    Queue --> StepA["Action Step A"]
    Queue --> StepB["Action Step B"]
    StepA --> ExternalA["External Service A"]
    StepB --> ExternalB["External Service B"]
```

**Diagram sources**
- [workers-workflows-integrations.md:15-120](file://rust/research/workers-workflows-integrations.md#L15-L120)
- [FEATURE-PARITY.md:18-27](file://rust/FEATURE-PARITY.md#L18-L27)
- [MAP.md:80-110](file://rust/MAP.md#L80-L110)

### Plugin Design Recommendations for Future Phases
When a true plugin mechanism lands, it should isolate:

- Lifecycle hooks: startup, shutdown, hot-reload, migration, and tenant initialization.
- Capability interfaces: clearly typed traits for field types, email transports, file stores, webhook destinations, permission predicates, and workflow actions.
- Configuration isolation: plugin configuration scoped to applications and workspaces.
- Safety boundaries: no direct access to unrelated tenant schemas, credential stores, or global mutable state unless explicitly granted.
- Observability: structured logs, telemetry-safe metrics, and audit trails for plugin-triggered mutations.

**Section sources**
- [workers-workflows-integrations.md:15-120](file://rust/research/workers-workflows-integrations.md#L15-L120)
- [DECISIONS.md:28-42](file://rust/DECISIONS.md#L28-L42)
- [FEATURE-PARITY.md:18-27](file://rust/FEATURE-PARITY.md#L18-L27)

## Performance Considerations
Extensibility choices have real performance implications:

- Custom database-facing field types should map efficiently to Postgres and avoid unindexed opaque JSON blobs unless specifically searchable.
- Large custom storage drivers should stream data rather than buffering entire files in memory.
- Email retry loops should bound CPU and network usage; future queue workers should serialize retries across processes or nodes.
- Webhook bursts should respect rate limits and redis-backed lease lifetimes to avoid overwhelming slow third-party endpoints.
- Sensitive I/O paths—file listing, email bodies, webhook payloads, and token exchanges—should avoid logging full values or credentials.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Custom Field Migration Problems
Symptoms often involve unknown columns, null-type mismatches, or GraphQL/REST validation failures. Verify:

- The field exists in both metadata and generated database columns.
- Composite fields produce flat column names consistent with the builder and query projection layers.
- Relation writes use the supported key shapes for the API surface.
- Cast expressions carry correct Postgres types during inserts and updates.

**Section sources**
- [FEATURE-PARITY.md:28-145](file://rust/FEATURE-PARITY.md#L28-L145)
- [field.rs:60-150](file://rust/crates/server/src/metadata/builders/field.rs#L60-L150)

### Email Delivery Failures
Common issues:

- Using `Smtp` without host/port configuration.
- TLS mode mismatch between client and SMTP server.
- Expecting retry durability that currently exists mainly as per-attempt exponential backoff.
- Comparing non-normalized quoted-printable email content.

**Section sources**
- [config.rs:100-200](file://rust/crates/server/src/email/config.rs#L100-L200)
- [smtp.rs:1-150](file://rust/crates/server/src/email/smtp.rs#L1-L150)
- [HANDOFF-2026-11-28.md:53-95](file://rust/HANDOFF-2026-11-28.md#L53-L95)

### Webhook Non-Deliveries or Retries
Check:

- Redis connectivity and queue key prefix.
- Whether claims are expiring before the worker completes.
- Whether the target endpoint is rejecting requests due to wrong timestamps or signatures.
- Rate limiting windows that drop events.

**Section sources**
- [queue.rs:120-300](file://rust/crates/server/src/webhook/queue.rs#L120-L300)
- [service.rs:120-250](file://rust/crates/server/src/webhook/service.rs#L120-L250)
- [signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)

### SSO Callback Errors
Likely causes include misconfigured identity provider identifiers, unsupported algorithms, signature verification gaps, or exchange-token misuse. For SAML, remember that unverified assertions require an explicit operator opt-in and should not be enabled casually in production.

**Section sources**
- [sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)
- [DECISIONS.md:72-79](file://rust/DECISIONS.md#L72-L79)

## Conclusion
Nudge’s extensibility surface currently centers on well-defined Rust modules rather than a dynamic plugin system. Operators can customize field definitions through the metadata engine, add file backends by implementing protocol adapters, select or replace email transport drivers, transform and sign webhook payloads, integrate additional authentication flows, and evolve permission rules through the kernel.

Because the port targets maximum parity with Twenty 2.61.0, any extension should preserve the existing GraphQL, database, and queue contracts whenever possible. Future waves add planned queue systems, workflows, and broader integrations, which will likely introduce stronger interface abstractions suitable for a safer plugin architecture. Until then, structured module boundaries, tests, and careful adherence to existing error and configuration patterns provide the clearest path for reliable extensions.