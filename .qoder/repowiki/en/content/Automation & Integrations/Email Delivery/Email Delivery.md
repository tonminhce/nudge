# Email Delivery

<cite>
**Referenced Files in This Document**
- [mod.rs](file://rust/crates/server/src/email/mod.rs)
- [config.rs](file://rust/crates/server/src/email/config.rs)
- [smtp.rs](file://rust/crates/server/src/email/smtp.rs)
- [sender.rs](file://rust/crates/server/src/email/sender.rs)
- [service.rs](file://rust/crates/server/src/email/service.rs)
- [templates.rs](file://rust/crates/server/src/email/templates.rs)
- [queue.rs](file://rust/crates/server/src/email/queue.rs)
- [worker.rs](file://rust/crates/server/src/email/worker.rs)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Dependency Analysis
7. Performance Considerations
8. Troubleshooting Guide
9. Common Use Cases
10. Configuration Examples
11. Conclusion

## Introduction
This document explains Nudge’s Rust-based email delivery system. It covers SMTP transport configuration, TLS negotiation, authentication handling, retry logic, the optional Redis-backed async queue and worker, HTML/plain text template rendering, and operational guidance for common notification scenarios such as password resets, workspace invitations, activity notifications, and custom notification templates.

The implementation is intentionally layered:
- A small configuration module selects a logger or SMTP driver.
- An SMTP client performs RFC 822 construction and transport.
- A sender applies retry policy.
- The service layer builds messages from rendered emails and coordinates direct or queued delivery.
- An optional Redis queue stores jobs with retries and completion/failure receipts.
- A background worker processes claimed jobs until completion or final failure.

No external template engine library is used at build time; templates are static constants with token replacement. This makes them simple, predictable, and easy to test across clients and mail clients.

## Project Structure
The email subsystem lives under `rust/crates/server/src/email`. Its entry point re-exports only the environment-driven initialization helper so other server modules should generally use that path rather than importing lower layers directly.

```mermaid
graph TB
    Entry["email module entry<br/>`mod.rs`"]
    Config["Configuration<br/>`config.rs`"]
    Smtp["SMTP Client<br/>`smtp.rs`"]
    Sender["Sender + Retry<br/>`sender.rs`"]
    Service["Service Layer<br/>`service.rs`"]
    Templates["Static Templates<br/>`templates.rs`"]
    Queue["Redis Queue Types<br/>`queue.rs`"]
    Worker["Worker Lifecycle<br/>`worker.rs`"]

    Entry --> Config
    Entry --> Queue
    Entry --> Service
    Service --> Templates
    Service --> Sender
    Sender --> Smtp
    Service --> Queue
    Worker --> Queue
    Worker --> Sender
```

**Diagram sources**
- [mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)
- [config.rs:1-200](file://rust/crates/server/src/email/config.rs#L1-L200)
- [smtp.rs:1-200](file://rust/crates/server/src/email/smtp.rs#L1-L200)
- [sender.rs:1-100](file://rust/crates/server/src/email/sender.rs#L1-L100)
- [service.rs:1-120](file://rust/crates/server/src/email/service.rs#L1-L120)
- [templates.rs:1-50](file://rust/crates/server/src/email/templates.rs#L1-L50)
- [queue.rs:1-120](file://rust/crates/server/src/email/queue.rs#L1-L120)
- [worker.rs:1-60](file://rust/crates/server/src/email/worker.rs#L1-L60)

**Section sources**
- [mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)

## Core Components
This section summarizes each module’s responsibility.

| Module | Primary Role | Key Public Surface | Notes |
|---|---|---|---|
| `config` | Parse drivers, default addresses, SMTP transport options | `EmailSendConfig`, `SmtpTransportOptions`, `EmailDriver` | Driver defaults to logger if no explicit SMTP host/port is configured. |
| `smtp` | Build RFC 822 messages, connect via TCP/TLS, authenticate, send DATA | `SendMailOptions`, `send` | Uses tokio/rustls/webpki-roots; authenticates using LOGIN then PLAIN when offered. |
| `sender` | Route logger or SMTP, apply retry policy | `send`, `send_with_retry`, backoff helpers | Fixed maximum of one initial attempt plus three retries, i.e., four total attempts. |
| `service` | Global config initialization, message building, direct or queued delivery | `init_from_env`, `deliver`, `enqueue_transactional_email` | Falls back to in-process Tokio task when the worker queue is not installed. |
| `templates` | Static HTML/plain text content and renderers | `RenderedEmail`, per-use-case renderer functions | Tokens are replaced by string substitution; uses UTF-8 quoted-printable encoding on transmit. |
| `queue` | Redis job storage and lifecycle scripts | `RedisEmailQueue`, `QueuedEmailJob`, `EmailEnqueueResult` | Supports claim/release/complete/fail/retry receipt keys; uses atomic Lua scripts. |
| `worker` | Install a single worker, poll queue, renew leases, deliver | `install`, `is_installed`, `shutdown` | Runs one delivery loop per process with background lease renewal during processing. |

**Section sources**
- [config.rs:1-120](file://rust/crates/server/src/email/config.rs#L1-L120)
- [smtp.rs:1-120](file://rust/crates/server/src/email/smtp.rs#L1-L120)
- [sender.rs:1-120](file://rust/crates/server/src/email/sender.rs#L1-L120)
- [service.rs:1-160](file://rust/crates/server/src/email/service.rs#L1-L160)
- [templates.rs:1-60](file://rust/crates/server/src/email/templates.rs#L1-L60)
- [queue.rs:1-160](file://rust/crates/server/src/email/queue.rs#L1-L160)
- [worker.rs:1-90](file://rust/crates/server/src/email/worker.rs#L1-L90)

## Architecture Overview
Nudge does not force a single execution model. Applications can choose between immediate asynchronous delivery or Redis-backed job processing.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Service as "email::service"
    participant Renderer as "email::templates"
    participant Queue as "email::worker + queue"
    participant Sender as "email::sender"
    participant Smtp as "email::smtp"
    participant MailServer as "SMTP Server"

    Caller->>Renderer: "Build RenderedEmail"
    Caller->>Service: "enqueue_transactional_email(to, subject, RenderedEmail)"
    alt "Worker queue installed"
        Service->>Queue: "enqueue_job()"
        Note over Queue: "Store job in Redis"
        Queue-->>Service: "enqueued=true/false"
        opt "Fallback"
            Service->>Service: "spawn task to deliver() if enqueue fails"
        end
    else "No worker queue"
        Service->>Service: "spawn task to deliver()"
    end
    Service->>Sender: "send() / send_with_retry()"
    alt "Logger driver"
        Sender-->>Service: "success"
    else "SMTP driver"
        Sender->>Smtp: "send(transport, message)"
        Smtp->>MailServer: "TCP/TLS session, EHLO, STARTTLS, AUTH, MAIL/RCPT/DATA"
        MailServer-->>Smtp: "2xx/3xx responses"
        Smtp-->>Sender: "Ok or SmtpError"
    end
```

**Diagram sources**
- [service.rs:90-160](file://rust/crates/server/src/email/service.rs#L90-L160)
- [sender.rs:100-200](file://rust/crates/server/src/email/sender.rs#L100-L200)
- [smtp.rs:300-480](file://rust/crates/server/src/email/smtp.rs#L300-L480)
- [worker.rs:140-240](file://rust/crates/server/src/email/worker.rs#L140-L240)
- [queue.rs:430-520](file://rust/crates/server/src/email/queue.rs#L430-L520)

Key architectural notes:
- Direct delivery runs inside a spawned `tokio::task`; it does not block the caller.
- When the queue is not available, service-enqueued work immediately falls back to this same asynchronous direct path.
- The worker queue uses Redis leases and Lua scripts for safe concurrent claiming and retry placement.
- There is no separate persistence database table for email events inside the email module itself; tracking lives primarily in Redis queues and receipts.

## Detailed Component Analysis

### Configuration and Drivers
The configuration system supports two drivers:
- `LOGGER`: prints email metadata and bodies without network egress.
- `SMTP`: connects to a remote SMTP server.

Important behaviors:
- If `EMAIL_DRIVER` is omitted, the logger driver is chosen.
- With `SMTP`, host must be present and port must be a valid non-zero value.
- Port 465 forces secure mode without STARTTLS.
- `EMAIL_SMTP_NO_TLS=true` disables secure transport and sets `ignore_tls`.
- Authentication is created only when both user and password are provided.
- From headers are built with `from_name` and `from_address`, and invitation headers can include an explicit sender name.
- Debug formatting redacts credentials.

Environment variables:

| Variable | Required | Default | Meaning |
|---|---:|---|---|
| `EMAIL_DRIVER` | No | `LOGGER` | `LOGGER` or `SMTP`; invalid values return a parsing error. |
| `EMAIL_FROM_NAME` | No | `Felix from Twenty` | Display name used in the email header. |
| `EMAIL_FROM_ADDRESS` | No | `noreply@yourdomain.com` | Envelope and header address. |
| `EMAIL_SMTP_HOST` | Yes, when driver is SMTP | — | SMTP hostname. |
| `EMAIL_SMTP_PORT` | No | `587` | SMTP port; `0` is treated as missing. |
| `EMAIL_SMTP_USER` | Optional pair | None | Username when password is also present. |
| `EMAIL_SMTP_PASSWORD` | Optional pair | None | Password required alongside username. |
| `EMAIL_SMTP_NO_TLS` | No | `false` for normal ports | Disables implicit TLS and prevents STARTTLS upgrade. |
| `EMAIL_SMTP_NAME` | No | Hostname from OS when available | EHLO client identity. |

**Section sources**
- [config.rs:1-120](file://rust/crates/server/src/email/config.rs#L1-L120)
- [config.rs:201-409](file://rust/crates/server/src/email/config.rs#L201-L409)

### SMTP Transport
The SMTP module implements a tokio-based transport:
- Connects through `TcpStream`.
- For port 465, wraps the stream in TLS immediately.
- Otherwise sends `EHLO` and optionally performs a `STARTTLS` upgrade unless TLS is disabled.
- Authenticates by preferring the `LOGIN` scheme when advertised, then `PLAIN`, returning an `AuthUnsupported` error otherwise.
- Builds an RFC 822 multipart/alternative message containing both plain text and HTML bodies.
- Encodes bodies using quoted-printable encoding and performs dot-stuffing before transmission.

Supported authentication mechanisms based on server advertisement:
- `LOGIN` preferred when offered alongside another mechanism.
- `PLAIN` used when only `PLAIN` is advertised.
- `CRAM-MD5` is not explicitly negotiated by this client; attempting it would result in an authentication method mismatch because the client does not select it.

Security characteristics:
- Uses web-provided root certificates through `webpki_roots`.
- Does not configure client certificates.
- Sets TCP node delay on connections.

There is no persistent connection pool implemented in the current code. Each `send()` call creates a fresh TCP connection, negotiates TLS if needed, authenticates, transmits the full message, and then terminates the connection after `QUIT`. This avoids long-lived idle connections but means every transaction pays connect and handshake costs.

**Section sources**
- [smtp.rs:1-120](file://rust/crates/server/src/email/smtp.rs#L1-L120)
- [smtp.rs:201-360](file://rust/crates/server/src/email/smtp.rs#L201-L360)
- [smtp.rs:360-520](file://rust/crates/server/src/email/smtp.rs#L360-L520)

#### SMTP Session Sequence

```mermaid
sequenceDiagram
    participant Client as "smtp::send"
    participant Socket as "TCP/TLS Stream"
    participant Server as "SMTP Server"

    Client->>Socket: "Connect(host, port)"
    Socket-->>Client: "connection ready"
    Client->>Socket: "read greeting"
    Server-->>Client: "220 greeting"
    Client->>Socket: "EHLO name"
    Server-->>Client: "250 capabilities"
    alt "NOT secure and STARTTLS advertised"
        Client->>Socket: "STARTTLS"
        Server-->>Client: "220 ready"
        Client->>Socket: "upgrade to TLS"
        Client->>Socket: "EHLO name again"
        Server-->>Client: "250 new capabilities"
    end
    alt "Auth LOGIN advertised"
        Client->>Server: "AUTH LOGIN"
        Server-->>Client: "334 base64(username prompt)"
        Client->>Server: "base64(user)"
        Server-->>Client: "334 base64(password prompt)"
        Client->>Server: "base64(pass)"
        Server-->>Client: "235 ok"
    else "Auth PLAIN advertised"
        Client->>Server: "AUTH PLAIN <token>"
        Server-->>Client: "235 ok"
    else "No supported auth"
        Client->>Client: "return AuthUnsupported"
    end
    Client->>Server: "MAIL FROM:<...>"
    Server-->>Client: "250/251"
    Client->>Server: "RCPT TO:<...>"
    Server-->>Client: "250/251"
    Client->>Server: "DATA"
    Server-->>Client: "354 go ahead"
    Client->>Server: "RFC 822 multipart body"
    Server-->>Client: "250 accepted"
    Client->>Server: "QUIT"
    Server-->>Client: "221 bye"
```

**Diagram sources**
- [smtp.rs:360-520](file://rust/crates/server/src/email/smtp.rs#L360-L520)

### Retry and Backoff Policy
The sender enforces a fixed budget:
- `EMAIL_SEND_RETRY_LIMIT = 3`
- `EMAIL_SEND_ATTEMPTS = 4`
- Strategy name: `exponential`
- Initial delay: `5_000` milliseconds
- Jitter fraction: `0.5`

Each failed attempt sleeps using exponential growth with randomized jitter bounded between half and the full base delay. Successful attempts terminate immediately after any preceding sleeps have elapsed. The retry logic operates at the delivery function; queued jobs additionally track Redis-side attempts for longer-term scheduling and observability.

```mermaid
flowchart TD
    Start(["send_with_retry"]) --> Attempt["Attempt delivery"]
    Attempt --> Success{"Delivery succeeded?"}
    Success -->|Yes| ReturnOk["Return success"]
    Success -->|No| NextAttempt{"More attempts remaining?"}
    NextAttempt -->|Yes| Sleep["Sleep exponential + jitter"]
    Sleep --> Attempt
    NextAttempt -->|No| Fail["Return last SMTP/config error"]
```

**Diagram sources**
- [sender.rs:100-200](file://rust/crates/server/src/email/sender.rs#L100-L200)
- [sender.rs:201-317](file://rust/crates/server/src/email/sender.rs#L201-L317)

**Section sources**
- [sender.rs:1-120](file://rust/crates/server/src/email/sender.rs#L1-L120)
- [sender.rs:201-317](file://rust/crates/server/src/email/sender.rs#L201-L317)

### Service Layer and Message Building
The service layer exposes the recommended application interface:
- Initialize from environment variables once.
- Build a `RenderedEmail` from templates.
- Construct an internal `SendMailOptions` with `from`, `to`, `subject`, and dual bodies.
- Deliver immediately, spawn an asynchronous direct delivery, enqueue into Redis, or fall back depending on queue availability.

Notable paths:
- `deliver`: immediate synchronous return but may still run delivery asynchronously internally depending on whether queue fallback is triggered.
- `queue_transactional_email_*`: spawns a Tokio task outside a runtime guard or when the global queue is unavailable.
- `enqueue_transactional_email_*`: prefers the queue; if Redis queue installation failed, it automatically falls back to the direct path while logging a warning.
- Invitation flows can override the envelope `MAIL FROM` and set a display `From:` header indicating the invited sender.

Global state:
- The initialized `EmailSendConfig` is stored behind a `OnceLock` for process-wide access.

**Section sources**
- [service.rs:1-160](file://rust/crates/server/src/email/service.rs#L1-L160)
- [service.rs:201-321](file://rust/crates/server/src/email/service.rs#L201-L321)

### Template Engine
Templates are stored as constant string pairs for HTML and plain text. They are not compiled by an external engine; instead, token strings such as `{{link}}`, `{{locale}}`, `{{duration}}`, `{{workspace_name}}`, and similar placeholders are replaced before delivery.

Core rendering types:
- `RenderedEmail` carries generated `html` and `text`.
- Helper functions provide escaping, capitalization, image URI resolution, UTC date formatting, duration formatting, locale pair expansion, and base template extension.

Common built-in templates:
- Email verification link.
- New email address confirmation.
- Password reset with existing password.
- Password setup when no password exists yet.
- Workspace invitation.

Dynamic content injection:
- Application code calls the appropriate renderer function with URL links, names, workspace identifiers, locales, and flags.
- Results populate both HTML and plain text variants consistently.
- Images are resolved relative to a base application URL when not already absolute, appending `/files`.

Extensibility:
- Because templates are static constants, extending them involves adding new constants and renderer functions.
- HTML templates are designed for broad mail-client compatibility and avoid advanced CSS features where possible.
- Plain text mirrors important content to support clients that cannot render HTML.

**Section sources**
- [templates.rs:1-100](file://rust/crates/server/src/email/templates.rs#L1-L100)
- [templates.rs:201-320](file://rust/crates/server/src/email/templates.rs#L201-L320)

### Email Queue System
The queue is implemented with Redis. Its design emphasizes safe distributed ownership rather than complex priority levels.

Key concepts:
- Jobs are serialized JSON objects with a stable or random ID, optional envelope `from`, recipient, subject, plain text, and HTML body.
- Enqueue scripts prevent duplicate insertion for a given dedupe key and create completion/failure receipt records.
- Workers claim the earliest due job, extend its lease periodically, and release it with a delay on retry or finalize it on success.
- Completed and failed receipts allow callers to observe eventual outcomes.
- Retention cleanup prunes completed and failed records based on time and count thresholds.

Relevant constants:
| Constant | Meaning |
|---|---|
| `EMAIL_QUEUE_PREFIX` | Namespaces all Redis keys under `nudge:email:delivery:v1`. |
| `EMAIL_QUEUE_CONCURRENCY` | Defines conceptual worker concurrency; currently enforced by worker lease logic rather than a shared job semaphore. |
| `EMAIL_QUEUE_LEASE_MS` | Lease lifetime for a claimed job. |
| `EMAIL_QUEUE_RENEW_INTERVAL` | How often the worker refreshes its lease. |
| `EMAIL_QUEUE_WORKER_RESTART_DELAY` | Backoff between failed lease acquisition or connection restart attempts. |
| `EMAIL_QUEUE_RETENTION_SECONDS` | Time window kept for completed receipts. |
| `EMAIL_QUEUE_FAILED_RETENTION_SECONDS` | Longer retention window for failures. |
| `EMAIL_QUEUE_POLL_INTERVAL` | Idle sleep between claim attempts. |
| `EMAIL_QUEUE_PRUNE_INTERVAL` | Periodic cleanup frequency for old receipts. |

Retry tracking in the queue:
- A Redis-side attempt counter advances per claim.
- Up to four logical claims participate in retry progression before permanent failure.
- Delayed retries use the same base exponential-and-jitter formula, recalculated against completed-attempt counts.

Prioritization:
- Jobs are scheduled by score in a sorted structure based on timestamp, so earlier-due jobs are claimed first.
- There is no explicit numeric priority field for individual messages. Priority is effectively temporal order at enqueue time.

```mermaid
stateDiagram-v2
    [*] --> Pending : "enqueue()"
    Pending --> Claimed : "claim()"
    Claimed --> Completed : "delivery succeeds"
    Claimed --> Pending : "retry within budget"
    Claimed --> Failed : "final failure"
    Pending --> Failed : "invalid or unrecoverable"
```

**Diagram sources**
- [queue.rs:360-520](file://rust/crates/server/src/email/queue.rs#L360-L520)
- [worker.rs:201-330](file://rust/crates/server/src/email/worker.rs#L201-L330)

**Section sources**
- [queue.rs:1-200](file://rust/crates/server/src/email/queue.rs#L1-L200)
- [queue.rs:201-520](file://rust/crates/server/src/email/queue.rs#L201-L520)
- [queue.rs:521-1145](file://rust/crates/server/src/email/queue.rs#L521-L1145)

### Email Worker Process
The worker is installed once per process with a Redis client and a copy of the effective delivery configuration. After installation:
- It obtains a worker lease in Redis to avoid multiple workers performing the same work concurrently.
- It polls for claims.
- On claim, it delivers the message through the ordinary sender path.
- It keeps a background lease-renew task alive only during delivery work.
- On success, it marks the job complete and stores a receipt.
- On failure, it either reclaims the job later with calculated delay or moves it to a final failure bucket.
- Shutdown signals cause the worker to drain briefly until the finish channel reports completion.

Connection errors do not crash the worker loop; they log warnings and reschedule a restart delay before trying again.

**Section sources**
- [worker.rs:1-120](file://rust/crates/server/src/email/worker.rs#L1-L120)
- [worker.rs:201-416](file://rust/crates/server/src/email/worker.rs#L201-L416)

## Dependency Analysis
At the source level, dependencies flow upward:

```mermaid
graph LR
    Config["config"]
    Smtp["smtp"]
    Sender["sender"]
    Service["service"]
    Templates["templates"]
    QueueTypes["queue (types + scripts)"]
    Worker["worker"]

    Service --> Templates
    Service --> Sender
    Service --> QueueTypes
    Sender --> Smtp
    Worker --> QueueTypes
    Worker --> Sender
    Sender --> Config
    QueueTypes --> Config
```

Coupling observations:
- Low-level transport (`smtp`) depends only on configuration data structures and tokio/rustls primitives.
- `sender` abstracts logger vs SMTP routing and adds retry timing.
- `service` is the integration boundary for callers and controls initialization and delivery strategy.
- `queue` contains Redis Lua scripts and serialization; it also converts its own delivery configuration into `EmailSendConfig`.
- `worker` owns lifecycle but delegates actual delivery to the normal sender pipeline, ensuring consistent behavior between queued and direct paths.
- Circular imports are avoided by keeping shared domain shapes such as `EmailSendConfig`, `SendMailOptions`, and `RenderedEmail` in sibling modules referenced indirectly or directly without cycles.

**Diagram sources**
- [service.rs:1-80](file://rust/crates/server/src/email/service.rs#L1-L80)
- [queue.rs:240-420](file://rust/crates/server/src/email/queue.rs#L240-L420)
- [worker.rs:100-200](file://rust/crates/server/src/email/worker.rs#L100-L200)

**Section sources**
- [service.rs:1-160](file://rust/crates/server/src/email/service.rs#L1-L160)
- [queue.rs:200-420](file://rust/crates/server/src/email/queue.rs#L200-L420)
- [worker.rs:1-200](file://rust/crates/server/src/email/worker.rs#L1-L200)

## Performance Considerations
- Connection cost: Each SMTP transmission opens a new connection. This simplifies state management but may increase latency compared to a persistent pooled client.
- Serialization: Job payloads serialize both HTML and plain text into Redis. Large attachments are not represented here; attachable content should be uploaded elsewhere and linked through URLs.
- Queue scalability: Redis-backed delivery provides better resilience under load because processing is decoupled from the request thread.
- Retry storm mitigation: Exponential backoff with jitter helps avoid thundering herds on transient SMTP failures.
- Retention: Completion and failure receipts are pruned over time. Monitoring memory and disk usage around these keys is advisable when high-volume sending occurs.
- Single worker lease: The current queue design favors safe mutual exclusion more than throughput, especially with a low concurrency constant. Multiple independent processes sharing the same Redis prefix still coordinate through the worker lease.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Diagnostic Action | Resolution |
|---|---|---|---|
| Emails appear only in logs | Logger driver selected by default | Check `EMAIL_DRIVER` | Set `EMAIL_DRIVER=SMTP` and configure host/port. |
| SMTP requires host and port | Missing `EMAIL_SMTP_HOST` or invalid port | Inspect config error | Provide a valid hostname and a non-zero port. |
| SMTP authentication fails | Server did not advertise `LOGIN` or `PLAIN` | Enable verbose email and SMTP logs | Configure supported credentials; verify capabilities. `CRAM-MD5` is not negotiated. |
| TLS/STARTTLS failure | Incorrect port, certificate, or `NO_TLS` setting | Confirm port 465 vs 587; review `EMAIL_SMTP_NO_TLS` | Use port 465 with implicit TLS or 587 with STARTTLS; disable only for local debug sinks. |
| Message rejected as malformed MIME | Body encoding or dot-stuffing issue | Capture raw SMTP transcript in tests or logs | Keep body strings UTF-8; avoid sending partially constructed MIME manually through this layer. |
| Queue enqueues but no delivery | Worker not installed, Redis unavailable, or lease acquisition failed | Check worker installation and Redis connectivity | Call worker install early and monitor `not_configured`, `not_running`, or `redis` queue errors. |
| Retry loops endlessly | Retry limit exceeded only at queue-level claims | Check Redis failure receipts | Final failure occurs after the expected number of attempts; investigate destination errors and configuration. |
| From address is wrong | Custom envelope `from` not passed or `build_invitation_from_header` not used | Inspect service call site | Pass an explicit from for invitational workflows or adjust `EMAIL_FROM_NAME`/`EMAIL_FROM_ADDRESS`. |

**Section sources**
- [config.rs:100-200](file://rust/crates/server/src/email/config.rs#L100-L200)
- [smtp.rs:360-520](file://rust/crates/server/src/email/smtp.rs#L360-L520)
- [service.rs:120-240](file://rust/crates/server/src/email/service.rs#L120-L240)
- [worker.rs:60-160](file://rust/crates/server/src/email/worker.rs#L60-L160)
- [queue.rs:201-420](file://rust/crates/server/src/email/queue.rs#L201-L420)

## Common Use Cases

### Password Reset Email
- Use the password reset renderer with a temporary link and validity duration.
- The template provides both secure HTML view and plain text with the same action URL.
- Ensure the calling workflow generates a short-lived, signed link and passes the appropriate human-readable duration placeholder.

### Workspace Invitation
- Use the invitation renderer with the inviting person’s name, email, workspace identifier, workspace logo URL, invitation link, app base URL, and locale.
- The service supports overriding the email header display name so the invite appears to come from the actual sender while retaining the configured outbound sender address.

### Activity Notifications
- Extend or reuse the helper template utilities to produce localized dynamic content.
- Inject computed fields such as record names, timestamps, durations, and workspace links using the provided escape, date, and image-resolving helpers.

### Custom Notification Templates
- Add new HTML and text template constants.
- Add a renderer function that replaces tokens consistently across both variants.
- Use `RenderedEmail` to pass the resulting content through the same delivery pipeline.
- Validate output by comparing plain and HTML branches for important tokens like links and user-visible information.

[No sources needed since this section describes usage patterns without quoting specific files]

## Configuration Examples

### General Environment Setup
Set these environment variables before initializing the email driver:

| Setting | Example Value | Purpose |
|---|---|---|
| `EMAIL_DRIVER` | `SMTP` | Select SMTP delivery instead of logger. |
| `EMAIL_FROM_NAME` | `Nudge Notifications` | Outbound display name. |
| `EMAIL_FROM_ADDRESS` | `mail@yourcompany.com` | Envelope and header address. |
| `EMAIL_SMTP_HOST` | `smtp.yourprovider.com` | Target SMTP host. |
| `EMAIL_SMTP_PORT` | `587` or `465` | Choose STARTTLS or implicit TLS port. |
| `EMAIL_SMTP_USER` | App-only mailbox or API username | Credential for login or plain auth. |
| `EMAIL_SMTP_PASSWORD` | Provider-specific token or secret | Credential for login or plain auth. |
| `EMAIL_SMTP_NO_TLS` | `true` only for local debugging sink | Disable TLS and STARTTLS. |
| `EMAIL_SMTP_NAME` | `nudge.yourcompany.com` | EHLO identity sent to the server. |

**Section sources**
- [config.rs:1-120](file://rust/crates/server/src/email/config.rs#L1-L120)
- [config.rs:201-320](file://rust/crates/server/src/email/config.rs#L201-L320)

### Gmail
Use Gmail’s SMTP with proper credentials:
- Host: `smtp.gmail.com`
- Port: `587`
- Enable STARTTLS
- Authenticate using an app password or OAuth-enabled application credential as defined by the provider.
- Prefer the standard user/password fields exposed by `EMAIL_SMTP_USER`/`EMAIL_SMTP_PASSWORD`.

Note: The client negotiates `LOGIN` or `PLAIN`; if a provider restricts allowed mechanisms, ensure those mechanisms are enabled for the account.

### SendGrid
SendGrid usually expects a dedicated outbound SMTP endpoint or API integration. For SMTP-style delivery:
- Configure the SMTP host and port supplied by SendGrid.
- Use the SendGrid username/password or API-token mapping according to your provider documentation.
- Verify TLS behavior with port 587 or whichever port the provider documents.

The implementation treats provider differences as ordinary SMTP capability variations; therefore, correct host, port, and credentials matter more than provider-specific SDK calls.

### Amazon SES
For SES SMTP interface:
- Configure the SES-smtp endpoint provided for your region.
- Use the IAM-user SMTP credentials generated in SES.
- Choose the documented port, typically supporting STARTTLS on port 587 or TLS on port 465 when supported by your deployment.
- Avoid sending to addresses with invalid formats or exceeding SES limits through this module alone; validation and quotas are provider responsibilities.

[No sources needed since this section references external provider behavior rather than repository code]

### Installing the Async Queue and Worker
When using Redis-backed delivery:
- Provide a Redis client instance.
- Call the worker installer with the Redis client and the configured `EmailSendConfig`.
- Ensure the Redis prefix and configuration are identical for all worker processes.
- Monitor shutdown to allow pending deliveries to complete within the drain timeout.
- Track `EmailEnqueueResult.enqueued`; when false, the service falls back to asynchronous direct delivery, which may degrade distribution guarantees.

**Section sources**
- [worker.rs:60-140](file://rust/crates/server/src/email/worker.rs#L60-L140)
- [service.rs:160-240](file://rust/crates/server/src/email/service.rs#L160-L240)
- [queue.rs:360-520](file://rust/crates/server/src/email/queue.rs#L360-L520)

### Monitoring Delivery Status
Because tracking is Redis-centric:
- Inspect completed and failed receipt keys associated with job IDs when queue delivery was used.
- Use the worker and queue log levels to detect `not_configured`, `not_running`, `closed`, `timeout`, `invalid_job`, `delivery`, and `redis` errors.
- Review SMTP-level failures separately, since those occur during transport and may surface through sender or worker warnings.

**Section sources**
- [queue.rs:201-360](file://rust/crates/server/src/email/queue.rs#L201-L360)
- [worker.rs:140-330](file://rust/crates/server/src/email/worker.rs#L140-L330)

## Conclusion
Nudge’s email delivery system combines a small, explicit SMTP transport with configurable retry behavior, static HTML/plain text templates, and an optional Redis-backed queue with safe leased claims and receipts. It favors simplicity and observable state over hidden abstraction:

- Use `init_from_env` to bootstrap configuration.
- Generate `RenderedEmail` with built-in templates or custom ones.
- Prefer `enqueue_transactional_email` for resilient distributed delivery when Redis is available; otherwise accept the automatic fallback.
- For strict control, use direct delivery through the service layer when you do not need Redis ordering or retry state.
- Treat SMTP configuration as provider-neutral: correctness of host, port, TLS policy, and supported authentication is critical.

When designing future enhancements, consider:
- Explicit CRAM-MD5 support if an enterprise server mandates it.
- Optional connection pooling for providers that benefit from persistent sessions.
- Attachment handling through a file/storage integration with URL embedding.
- Structured delivery status events emitted to an application event bus or metrics collector.
- Per-template priority or tenant-level rate limiting in front of the Redis queue.