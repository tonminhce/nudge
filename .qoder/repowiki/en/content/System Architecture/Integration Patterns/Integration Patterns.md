# Integration Patterns

<cite>
**Referenced Files in This Document**
- [webhook/mod.rs](file://rust/crates/server/src/webhook/mod.rs)
- [webhook/service.rs](file://rust/crates/server/src/webhook/service.rs)
- [webhook/dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [webhook/payload.rs](file://rust/crates/server/src/webhook/payload.rs)
- [webhook/queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [webhook/rate_limit.rs](file://rust/crates/server/src/webhook/rate_limit.rs)
- [webhook/signature.rs](file://rust/crates/server/src/webhook/signature.rs)
- [webhook/sender.rs](file://rust/crates/server/src/webhook/sender.rs)
- [email/mod.rs](file://rust/crates/server/src/email/mod.rs)
- [email/service.rs](file://rust/crates/server/src/email/service.rs)
- [email/sender.rs](file://rust/crates/server/src/email/sender.rs)
- [email/smtp.rs](file://rust/crates/server/src/email/smtp.rs)
- [email/worker.rs](file://rust/crates/server/src/email/worker.rs)
- [email/queue.rs](file://rust/crates/server/src/email/queue.rs)
- [email/templates.rs](file://rust/crates/server/src/email/templates.rs)
- [file/mod.rs](file://rust/crates/server/src/file/mod.rs)
- [file/storage.rs](file://rust/crates/server/src/file/storage.rs)
- [file/drivers/local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- [file/drivers/s3.rs](file://rust/crates/server/src/file/drivers/s3.rs)
- [file/upload.rs](file://rust/crates/server/src/file/upload.rs)
- [auth/sso.rs](file://rust/crates/server/src/auth/sso.rs)
- [auth/sso/flow.rs](file://rust/crates/server/src/auth/sso/flow.rs)
- [auth/sso/config.rs](file://rust/crates/server/src/auth/sso/config.rs)
- [auth/sso/state_store.rs](file://rust/crates/server/src/auth/sso/state_store.rs)
- [auth/sso/google.rs](file://rust/crates/server/src/auth/sso/google.rs)
- [auth/sso/microsoft.rs](file://rust/crates/server/src/auth/sso/microsoft.rs)
- [auth/sso/oidc.rs](file://rust/crates/server/src/auth/sso/oidc.rs)
- [auth/sso/saml.rs](file://rust/crates/server/src/auth/sso/saml.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure for External Integrations](#project-structure-for-external-integrations)
3. [Core Integration Components](#core-integration-components)
4. [Architecture Overview](#architecture-overview)
5. [Webhook Event-Driven Integration System](#webhook-event-driven-integration-system)
6. [Email Service and SMTP Integration](#email-service-and-smtp-integration)
7. [File Storage Abstraction](#file-storage-abstraction)
8. [Single Sign-On Authentication Flows](#single-sign-on-authentication-flows)
9. [Dependency Analysis](#dependency-analysis)
10. [Performance Characteristics](#performance-characteristics)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Conclusion](#conclusion)

## Introduction
Nudge integrates with external systems through four main integration patterns:
- Webhooks for event-driven external system notifications.
- Email delivery through an SMTP driver and template rendering.
- A pluggable file storage abstraction supporting local filesystem and S3-compatible object stores.
- Single sign-on flows for OAuth 2.0/OpenID Connect, including Google, Microsoft, generic OpenID Connect, and SAML enterprise authentication.

Each integration uses dedicated modules under the server crate, shares common infrastructure such as Redis, PostgreSQL, secure HTTP clients, and JWT-based authorization where applicable, and exposes clear error types and retry mechanisms.

## Project Structure for External Integrations
The relevant implementation lives primarily under `rust/crates/server/src`.

```mermaid
graph TB
    Server["Server runtime"]
    WebhookMod["Webhook module"]
    WebhookService["Webhook dispatcher"]
    WebhookQueue["Redis webhook queue"]
    WebhookSender["HTTP sender"]
    EmailMod["Email module"]
    EmailWorker["Redis email worker"]
    EmailSMTP["SMTP transport"]
    FileMod["File module"]
    FileStorage["File storage facade"]
    LocalDriver["Local filesystem driver"]
    S3Driver["S3 driver"]
    AuthRouter["Auth routes"]
    SsoFlow["SSO orchestration"]
    OidcIdp["OIDC providers"]
    SamlIdp["SAML provider"]
    SecHttp["Secure HTTP client"]

    Server --> WebhookMod
    Server --> EmailMod
    Server --> FileMod
    Server --> AuthRouter

    WebhookMod --> WebhookService
    WebhookService --> WebhookQueue
    WebhookService --> WebhookSender

    EmailMod --> EmailWorker
    EmailWorker --> EmailSMTP

    FileMod --> FileStorage
    FileStorage --> LocalDriver
    FileStorage --> S3Driver

    AuthRouter --> SsoFlow
    SsoFlow --> OidcIdp
    SsoFlow --> SamlIdp
    WebhookSender --> SecHttp
    OidcIdp --> SecHttp
```

**Diagram sources**
- [webhook/mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [webhook/service.rs:1-100](file://rust/crates/server/src/webhook/service.rs#L1-L100)
- [email/mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)
- [file/mod.rs:1-20](file://rust/crates/server/src/file/mod.rs#L1-L20)
- [auth/sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)

## Core Integration Components
| Integration | Primary responsibility | Key external dependency | Delivery/retry model |
|---|---|---|---|
| Webhook | Match internal events to registered subscriptions, serialize payloads, sign requests, enqueue deliveries | External HTTP endpoints, Redis, PostgreSQL | At-least-once via Redis, bounded retries, rate limiting |
| Email | Render transactional emails and send them over SMTP or log driver | SMTP servers, optional Redis worker | Immediate retry backoff; queued worker optional |
| File storage | Upload, read, rename, and download files behind signed access URLs | Local disk or S3-compatible API | Direct I/O; presigned uploads supported for S3 |
| SSO | Start provider redirects, process callbacks, exchange codes, issue application tokens | OAuth/OIDC/SAML identity providers | State stored in Redis; token exchange via app tokens |

**Section sources**
- [webhook/mod.rs:1-12](file://rust/crates/server/src/webhook/mod.rs#L1-L12)
- [email/mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)
- [file/mod.rs:1-20](file://rust/crates/server/src/file/mod.rs#L1-L20)
- [auth/sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)

## Architecture Overview
At runtime, request handlers publish events, render templates, construct upload operations, or begin SSO flows. Backing services handle persistence, network egress, signing, and state coordination.

```mermaid
sequenceDiagram
    participant App as "Application handler"
    participant Web as "Webhook dispatcher"
    participant Queue as "Redis webhook queue"
    participant Sender as "Webhook HTTP sender"
    participant Target as "External webhook endpoint"

    App->>Web: Deliver internal event batch
    Web->>Queue: Enqueue matching subscription deliveries
    Note over Queue: Deduplicate, store attempts, schedule due time
    loop Retry loop
        Queue-->>Sender: Claim next job
        Sender->>Target: POST JSON with HMAC headers
        alt Success
            Target-->>Sender: 2xx status
            Sender->>Queue: Finish success
        else Retryable failure
            Target-->>Sender: Non-2xx/network failure
            Sender->>Queue: Schedule retry
        end
    end
```

**Diagram sources**
- [webhook/service.rs:100-220](file://rust/crates/server/src/webhook/service.rs#L100-L220)
- [webhook/queue.rs:1-140](file://rust/crates/server/src/webhook/queue.rs#L1-L140)
- [webhook/sender.rs:1-140](file://rust/crates/server/src/webhook/sender.rs#L1-L140)

## Webhook Event-Driven Integration System

### Webhook subsystem layout
```mermaid
classDiagram
    class WebhookDispatcher {
        +new(pool, redis)
        +dispatch_record_events(batch)
        +record_requests_for_webhooks(batch, subscriptions)
        +metadata_requests_for_webhooks(batch, subscriptions)
    }

    class WebhookSubscription {
        +id
        +target_url
        +operations
        +secret
    }

    class QueuedWebhookJob {
        +id
        +workspace_id
        +webhook_id
        +event_name
        +delivery
        +attempts
    }

    class RedisWebhookQueue {
        +enqueue(job)
        +claim()
        +finish(id, outcome)
        +schedule_retry(id, delay)
    }

    class WebhookDeliveryRequest {
        +target_url
        +webhook_id
        +event_name
        +secret
        +payload_json
        +delivery_id
    }

    class WebhookDeliveryOutcome {
        +url
        +webhook_id
        +event_name
        +status
        +success
        +ssrf_blocked
    }

    WebhookDispatcher --> WebhookSubscription : "loads from database"
    WebhookDispatcher --> RedisWebhookQueue : "enqueues/claims jobs"
    WebhookDispatcher --> WebhookDeliveryRequest : "builds"
    RedisWebhookQueue --> QueuedWebhookJob : "persists"
    WebhookDeliveryRequest --> WebhookDeliveryOutcome : "transmitted"
```

**Diagram sources**
- [webhook/service.rs:150-200](file://rust/crates/server/src/webhook/service.rs#L150-L200)
- [webhook/queue.rs:120-220](file://rust/crates/server/src/webhook/queue.rs#L120-L220)
- [webhook/sender.rs:100-180](file://rust/crates/server/src/webhook/sender.rs#L100-L180)

### Payload format
For record-related events, each outgoing payload contains:
- `targetUrl`: configured destination URL.
- `eventName`: matched webhook operation name.
- `objectMetadata.id` and `objectMetadata.nameSingular`.
- `workspaceId`, `webhookId`, `eventDate`.
- Optional `userId`, `workspaceMemberId`.
- `record`: sanitized event record, removing sensitive webhook secrets when appropriate.
- Optional `updatedFields`.

For metadata events, the payload contains `targetUrl`, `eventName`, `workspaceId`, `webhookId`, `eventDate`, optional `userId` and `apiKeyId`, and an `event` field carrying the raw metadata change.

**Section sources**
- [webhook/payload.rs:1-120](file://rust/crates/server/src/webhook/payload.rs#L1-L120)

### Security and signing
Outgoing webhooks add three security headers when a subscription secret is configured:
- `X-Twenty-Webhook-Timestamp`: millisecond epoch timestamp of request creation.
- `X-Twenty-Webhook-Signature`: HMAC-SHA256 digest computed over the concatenation of the timestamp, a colon separator, and the serialized JSON body.
- `X-Twenty-Webhook-Nonce`: random hex nonce.

A delivery ID header is included when a deduplicated delivery identifier is available. The sender treats network errors indicating resolution to private or internal IP addresses as SSRF-blocked failures, while successful responses use standard HTTP `2xx` classification.

**Section sources**
- [webhook/signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [webhook/sender.rs:1-140](file://rust/crates/server/src/webhook/sender.rs#L1-L140)

### Queue model and retry semantics
Deliveries are persisted in Redis using atomic Lua scripts:
- Enqueue uses a hash keyed by delivery ID to prevent duplicate work, a second hash for attempt counts, a sorted set ordered by due timestamps, and a completion tracking key.
- Claim finds due jobs and transfers them into an active set with a lease token and expiration timestamp.
- Release moves failed jobs back to the due queue after incrementing attempts and computing a new due time.
- Finish records successful results and prunes completed/failed history beyond retention thresholds.

Defaults include up to four delivery attempts, an initial retry delay of one second, maximum delay of sixty seconds, a thirty-second job lease, and a 7×24×60×60×1000-millisecond receipt TTL.

**Section sources**
- [webhook/queue.rs:1-140](file://rust/crates/server/src/webhook/queue.rs#L1-L140)

### Rate limiting
Webhook dispatching enforces per-workspace throughput using a Redis-backed token bucket script:
- By default, the limit window is 60 milliseconds with a refill and burst count that maps to the service constant used for admission checks.
- A workspace-level speed bucket key is built and consumed atomically.
- Admitting zero-cost events is fast-pathed without touching Redis.

**Section sources**
- [webhook/rate_limit.rs:1-160](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L160)

### Dispatch flow
```mermaid
sequenceDiagram
    participant Core as "Internal event producer"
    participant Dispatcher as "WebhookDispatcher"
    participant Subscriptions as "Webhook subscriptions"
    participant Queue as "Redis queue"
    participant Worker as "Webhook worker"
    participant Sender as "Webhook sender"

    Core->>Dispatcher: Record or metadata event batch
    Dispatcher->>Subscriptions: Load workspace subscriptions
    Dispatcher->>Dispatcher: Match event names
    Dispatcher->>Queue: Enqueue delivery requests
    Worker->>Queue: Claim next due job
    Worker->>Sender: Send signed HTTP POST
    Sender-->>Worker: Outcome
    Worker->>Queue: Complete, retry, or discard
```

**Diagram sources**
- [webhook/service.rs:200-360](file://rust/crates/server/src/webhook/service.rs#L200-L360)
- [webhook/dispatch.rs:1-200](file://rust/crates/server/src/webhook/dispatch.rs#L1-L200)
- [webhook/queue.rs:300-500](file://rust/crates/server/src/webhook/queue.rs#L300-L500)

## Email Service and SMTP Integration

### Component overview
```mermaid
classDiagram
    class EmailConfig {
        +driver
        +from_address
        +smtp
    }

    class EmailService {
        +init_from_env()
        +send_transactional_email()
        +enqueue_transactional_email()
        +deliver_with_from()
    }

    class EmailWorker {
        +install(redis, config)
        +shutdown()
        -run()
        -deliver()
    }

    class EmailQueue {
        +enqueue(job)
        +claim_with_connection(now, lease_token)
        +renew_lease()
        +release_with_connection()
        +finish_or_reschedule()
    }

    class SmtpTransport {
        +SendMailOptions
        +send(options)
        -read_reply()
        -ehlo()
        -tls_connector()
    }

    EmailService --> EmailQueue : "optional Redis-backed queue"
    EmailService --> SmtpTransport : "SMTP driver"
    EmailWorker --> EmailQueue : "consumes jobs"
    EmailWorker --> SmtpTransport : "delivers messages"
```

**Diagram sources**
- [email/service.rs:1-120](file://rust/crates/server/src/email/service.rs#L1-L120)
- [email/worker.rs:1-180](file://rust/crates/server/src/email/worker.rs#L1-L180)
- [email/smtp.rs:1-200](file://rust/crates/server/src/email/smtp.rs#L1-L200)

### Configuration and routing
The email module initializes either a logger driver for development or an SMTP driver. `EmailService` provides direct delivery, optional background Tokio task delivery, and asynchronous queue-backed delivery. When a Redis worker is installed, jobs are enqueued; if enqueue fails, the implementation falls back to synchronous delivery.

**Section sources**
- [email/mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)
- [email/service.rs:1-120](file://rust/crates/server/src/email/service.rs#L1-L120)

### SMTP transport
The SMTP implementation connects over plain TCP or TLS, negotiates EHLO capabilities, base64-encodes mail data lines, handles authentication errors explicitly, and validates server replies line-by-line. Error types separate I/O, protocol, TLS, and unsupported authentication issues.

**Section sources**
- [email/smtp.rs:1-200](file://rust/crates/server/src/email/smtp.rs#L1-L200)

### Retry behavior
Email sending supports configurable exponential backoff:
- Default retry limit is three additional attempts, yielding up to four total attempts.
- Initial delay is five seconds.
- Jitter is applied to reduce synchronized retry bursts.
- The retry loop sleeps between failed attempts before final failure.

**Section sources**
- [email/sender.rs:1-160](file://rust/crates/server/src/email/sender.rs#L1-L160)

### Template rendering
Transactional email templates produce HTML and text bodies, escape unsafe characters, resolve relative images against the application base URL, format dates, durations, and provide reusable helpers. Built-in templates cover verification links, update confirmations, invitations, and related account messages.

**Section sources**
- [email/templates.rs:1-120](file://rust/crates/server/src/email/templates.rs#L1-L120)

### Email queue worker
A single-concurrency Redis-based worker claims leases, polls for due email jobs, renews lease ownership, processes deliverability updates, and prunes completed or failed histories according to retention configuration.

**Section sources**
- [email/worker.rs:1-220](file://rust/crates/server/src/email/worker.rs#L1-L220)
- [email/queue.rs:1-180](file://rust/crates/server/src/email/queue.rs#L1-L180)

## File Storage Abstraction

### Facade and drivers
```mermaid
classDiagram
    class FileLocation {
        +workspace_id
        +application_universal_identifier
        +folder
    }

    class ValidatedDriver {
        +start_write(file_path, content_type) Writer
        +metadata(file_path) StoredFile
        +read_prefix(file_path, byte_count) Vec<u8>
        +open_read(file_path, start, length) Body
        +rename(from, to, if_match_checksum)
        +delete(file_path)
        +presigned_upload_url(...)
        +presigned_download_url(...)
    }

    class RawDriver {
        <<enum>>
        Local(LocalDriver)
        S3(S3Driver)
    }

    class LocalDriver {
        +root
        +start_write(file_path)
        +metadata(file_path)
        +open_read(file_path, start, length)
        +rename(from, to, if_match)
        +delete(path)
    }

    class S3Driver {
        +bucket
        +region
        +endpoint
        +presign_base
        +presign_enabled
        +start_write(file_path, content_type)
        +presigned_upload_url(...)
        +presigned_download_url(...)
    }

    ValidatedDriver --> RawDriver
    RawDriver --> LocalDriver
    RawDriver --> S3Driver
```

**Diagram sources**
- [file/storage.rs:1-200](file://rust/crates/server/src/file/storage.rs#L1-L200)
- [file/drivers/local.rs:1-120](file://rust/crates/server/src/file/drivers/local.rs#L1-L120)
- [file/drivers/s3.rs:1-160](file://rust/crates/server/src/file/drivers/s3.rs#L1-L160)

### Local filesystem driver
The local driver resolves paths under a canonical root, validates UTF-8 path segments, prevents directory traversal, rejects symlinks outside the writable scope, creates nested scopes as needed, computes checksums from inode/metadata on Unix, and streams reads through async I/O.

**Section sources**
- [file/drivers/local.rs:1-200](file://rust/crates/server/src/file/drivers/local.rs#L1-L200)

### S3-compatible driver
The S3 driver builds base URLs, chooses virtual-hosted or path-style addressing, encodes object keys, signs AWS v4 requests through a secure HTTP client, supports multipart part sizes, conditional copy behavior, and presigned upload/download URLs. It validates bucket, region, and endpoint constraints.

**Section sources**
- [file/drivers/s3.rs:1-200](file://rust/crates/server/src/file/drivers/s3.rs#L1-L200)

### Upload and signed access URLs
Uploaded files are associated with a workspace and application scope. Public-facing downloads require a signed JWT containing file ID, workspace ID, expiration behavior, and role information. Signed search avatar utilities replace image URLs with short-lived signed links while rejecting unauthorized entries.

```mermaid
flowchart TD
    Client["Client"] --> Api["Upload or download API"]
    Api --> Storage["ValidatedDriver"]
    Storage -->|S3| Presign["Generate presigned URL"]
    Presign --> Client
    Storage -->|Local| LocalStore["Filesystem"]
    Api --> Signer["File URL signer"]
    Signer --> Jwt["JWT with file and workspace context"]
    Jwt --> Client["Signed download URL"]
```

**Diagram sources**
- [file/mod.rs:20-120](file://rust/crates/server/src/file/mod.rs#L20-L120)
- [file/upload.rs:1-120](file://rust/crates/server/src/file/upload.rs#L1-L120)
- [file/storage.rs:120-220](file://rust/crates/server/src/file/storage.rs#L120-L220)

**Section sources**
- [file/mod.rs:20-200](file://rust/crates/server/src/file/mod.rs#L20-L200)
- [file/storage.rs:1-220](file://rust/crates/server/src/file/storage.rs#L1-L220)
- [file/upload.rs:1-180](file://rust/crates/server/src/file/upload.rs#L1-L180)

## Single Sign-On Authentication Flows

### Route layout
SSO endpoints cover Google, Microsoft, generic OpenID Connect, and SAML:
- Google and Microsoft OAuth 2.0 authorization starts and redirect callbacks.
- OIDC discovers issuer endpoints, caches discovery documents and JWKS, performs PKCE, exchanges tokens, and validates ID tokens.
- SAML generates metadata, accepts POST responses, parses assertions, and processes relay state.
- A shared exchange endpoint converts frontend SSO exchange tokens into server session tokens.

```mermaid
graph LR
    Router["SSO router"]
    Google["Google OAuth"]
    Microsoft["Microsoft OAuth"]
    Oidc["Generic OIDC"]
    Saml["SAML"]
    Flow["SSO flow helpers"]

    Router --> Google
    Router --> Microsoft
    Router --> Oidc
    Router --> Saml
    Google --> Flow
    Microsoft --> Flow
    Oidc --> Flow
    Saml --> Flow
```

**Diagram sources**
- [auth/sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)

### Shared SSO state and exchange tokens
Authorization state payloads carry workspace invite hashes, billing session state, locale, return path, and provider-specific values such as PKCE code verifiers. Stateless round-trip is handled by Redis-backed state storage with a 30-minute TTL. Frontend-to-backend trust is established through a server-side exchange token stored in the application token table with a five-minute lifetime and provider metadata.

**Section sources**
- [auth/sso/state_store.rs:1-200](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L200)
- [auth/sso/flow.rs:1-120](file://rust/crates/server/src/auth/sso/flow.rs#L1-L120)

### OAuth flows

#### Google
- Authorization URL construction includes client ID, callback, state encoding, standard scopes, offline access, and account selection prompt.
- Token exchange uses the Google token endpoint with client credentials and authorization code.
- User info is fetched via the Google userinfo endpoint and requires verified email.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant Nudge as "Google handler"
    participant Google as "Google OAuth"
    participant Nudge as "Redirect handler"
    participant App as "Token exchange"

    Browser->>Nudge: GET /auth/google
    Nudge->>Google: Redirect to authorization URL
    Google-->>Browser: Redirect with authorization code
    Browser->>Nudge: GET /auth/google/redirect
    Nudge->>Google: Exchange code for access token
    Nudge->>Google: Fetch user info
    Nudge->>Nudge: Build social profile
    Nudge->>App: Issue exchange token and session
```

**Diagram sources**
- [auth/sso/google.rs:1-180](file://rust/crates/server/src/auth/sso/google.rs#L1-L180)
- [auth/sso/flow.rs:80-160](file://rust/crates/server/src/auth/sso/flow.rs#L80-L160)

**Section sources**
- [auth/sso/google.rs:1-200](file://rust/crates/server/src/auth/sso/google.rs#L1-L200)

#### Microsoft
- Uses Microsoft’s common authority authorization and token endpoints.
- Requests `User.Read` and fetches `/v1.0/me`.
- Reuses the shared SocialState parsing and flow helper.

**Section sources**
- [auth/sso/microsoft.rs:1-200](file://rust/crates/server/src/auth/sso/microsoft.rs#L1-L200)

### Generic OpenID Connect
OpenID Connect support:
- Resolves `.well-known/openid-configuration` from the issuer.
- Caches discovery and JWKS for a bounded TTL.
- Parses issuer and endpoint validation rules.
- Generates PKCE verifier and challenge.
- Accepts signed ID tokens, preferring RS256 but selecting another supported RSA algorithm when necessary.

```mermaid
flowchart TD
    Login["OIDC login"] --> Discovery["Resolve discovery document"]
    Discovery --> CacheCheck{"Discovery cached?"}
    CacheCheck -->|Yes| UseDoc["Use cached document"]
    CacheCheck -->|No| Fetch["Fetch with SecureHttpClient"]
    Fetch --> UpdateCache["Update cache TTL"]
    UseDoc --> Authorize["Build authorize URL"]
    UpdateCache --> Authorize
    Authorize --> Callback["Receive callback with code"]
    Callback --> Exchange["Exchange code for tokens"]
    Exchange --> ValidateIdToken["Validate ID token signature"]
    ValidateIdToken --> Session["Issue application tokens"]
```

**Diagram sources**
- [auth/sso/oidc.rs:1-200](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L200)
- [auth/sso/state_store.rs:160-220](file://rust/crates/server/src/auth/sso/state_store.rs#L160-L220)

**Section sources**
- [auth/sso/oidc.rs:1-220](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L220)

### SAML enterprise integration
SAML handling:
- Decodes Base64-encoded SAML responses, with support for both padded and unpadded encodings.
- Parses XML through a lightweight element structure.
- Extracts assertion identity attributes, validates bearer confirmation method, and tracks assertion validity.
- Stores relay state and returns an error path when configuration flags permit unverified assertions.

**Section sources**
- [auth/sso/saml.rs:1-200](file://rust/crates/server/src/auth/sso/saml.rs#L1-L200)

## Dependency Analysis

```mermaid
graph TB
    Webhook["Webhook module"]
    Email["Email module"]
    Files["File module"]
    Sso["SSO module"]
    Redis["Redis"]
    Postgres["PostgreSQL"]
    Network["External HTTP"]
    FileSystem["Disk"]
    ObjectStore["S3-compatible storage"]
    Idp["OAuth/OIDC/SAML providers"]

    Webhook --> Redis
    Webhook --> Postgres
    Webhook --> Network
    Email --> Redis
    Email --> Postgres
    Email --> Network
    Files --> Postgres
    Files --> FileSystem
    Files --> ObjectStore
    Sso --> Redis
    Sso --> Postgres
    Sso --> Network
    Network --> Idp
```

**Diagram sources**
- [webhook/service.rs:1-100](file://rust/crates/server/src/webhook/service.rs#L1-L100)
- [email/worker.rs:1-120](file://rust/crates/server/src/email/worker.rs#L1-L120)
- [file/mod.rs:1-120](file://rust/crates/server/src/file/mod.rs#L1-L120)
- [auth/sso/oidc.rs:1-120](file://rust/crates/server/src/auth/sso/oidc.rs#L1-L120)

**Section sources**
- [webhook/service.rs:1-120](file://rust/crates/server/src/webhook/service.rs#L1-L120)
- [email/service.rs:1-120](file://rust/crates/server/src/email/service.rs#L1-L120)
- [file/storage.rs:1-200](file://rust/crates/server/src/file/storage.rs#L1-L200)
- [auth/sso.rs:1-136](file://rust/crates/server/src/auth/sso.rs#L1-L136)

## Performance Characteristics
- **Webhooks**: Batch processing of incoming events, per-workspace rate limiting, concurrent Redis queue operations, and bounded retry attempts reduce tail latency while preserving at-least-once guarantees.
- **Email**: Immediate delivery with exponential backoff minimizes average latency; optional single-worker Redis queue isolates delivery workload during high load.
- **File storage**: Path validation and local I/O are synchronous within async handlers but bounded by size limits; S3 path validation, presigns, and streaming downloads avoid unnecessary server-side data movement.
- **SSO**: Provider discovery and JWKS caching reduce repeated network and cryptographic work during peak traffic.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Webhook delivery issues
- **Missing destination**: Validate configured target URL and secret settings.
- **Repeated throttling**: Check workspace-level rate limits and consider lowering call volume or spreading operations across workspaces.
- **Failed delivery signatures**: Ensure the consumer verifies `X-Twenty-Webhook-Signature`, `X-Twenty-Webhook-Timestamp`, and `X-Twenty-Webhook-Nonce`.
- **SSRF blocks**: If responses report blocked internal IP access, verify endpoint resolution to public networks.

**Section sources**
- [webhook/signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [webhook/sender.rs:1-140](file://rust/crates/server/src/webhook/sender.rs#L1-L140)
- [webhook/rate_limit.rs:1-160](file://rust/crates/server/src/webhook/rate_limit.rs#L1-L160)

### Email delivery problems
- **Missing SMTP options**: The SMTP driver requires host and port configuration when used.
- **Protocol errors**: Check EHLO capability advertising, STARTTLS/TLS configuration, and username/password pairing.
- **Stuck queue**: Verify Redis availability, worker installation, and worker lease renewal.

**Section sources**
- [email/service.rs:120-240](file://rust/crates/server/src/email/service.rs#L120-L240)
- [email/smtp.rs:160-320](file://rust/crates/server/src/email/smtp.rs#L160-L320)
- [email/worker.rs:180-360](file://rust/crates/server/src/email/worker.rs#L180-L360)

### File access and upload errors
- **Forbidden downloads**: Ensure valid file-signed JWT, correct file ID, workspace ID, and expiration requirements.
- **Invalid path**: Confirm paths respect workspace/application/folder/file scoping.
- **Backend failures**: S3 endpoint, bucket, region, and credential configuration must be valid; local root directories must exist and be canonicalizable.

**Section sources**
- [file/mod.rs:20-140](file://rust/crates/server/src/file/mod.rs#L20-L140)
- [file/drivers/local.rs:60-180](file://rust/crates/server/src/file/drivers/local.rs#L60-L180)
- [file/drivers/s3.rs:80-220](file://rust/crates/server/src/file/drivers/s3.rs#L80-L220)

### SSO authentication failures
- **Provider not enabled**: Google/Microsoft flows check their own enablement flags and route to error pages when disabled.
- **Invalid state**: Missing or expired Redis state causes callback rejection.
- **Token exchange failures**: Exchange tokens are one-time, time-bounded, and tied to an auth provider; missing or invalid values fail with specific input errors.

**Section sources**
- [auth/sso/config.rs:1-71](file://rust/crates/server/src/auth/sso/config.rs#L1-L71)
- [auth/sso/state_store.rs:1-160](file://rust/crates/server/src/auth/sso/state_store.rs#L1-L160)
- [auth/sso/flow.rs:120-240](file://rust/crates/server/src/auth/sso/flow.rs#L120-L240)

## Conclusion
Nudge’s integration layer separates concerns by protocol and destination:
- Webhooks provide durable, signed, rate-limited outbound event delivery.
- Email provides immediate SMTP transmission with robust retry and optional Redis queuing.
- File storage abstracts safe local or S3-backed persistence with signed URL access control.
- SSO unifies provider-specific OAuth and OpenID Connect flows and adds enterprise SAML support.

This design allows operators to configure reliability and security trade-offs per integration while keeping caller interfaces stable and predictable.

[No sources needed since this section summarizes without analyzing specific files]