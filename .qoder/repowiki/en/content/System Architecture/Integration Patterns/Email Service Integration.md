# Email Service Integration

<cite>
**Referenced Files in This Document**
- [mod.rs](file://rust/crates/server/src/email/mod.rs)
- [config.rs](file://rust/crates/server/src/email/config.rs)
- [service.rs](file://rust/crates/server/src/email/service.rs)
- [queue.rs](file://rust/crates/server/src/email/queue.rs)
- [sender.rs](file://rust/crates/server/src/email/sender.rs)
- [smtp.rs](file://rust/crates/server/src/email/smtp.rs)
- [templates.rs](file://rust/crates/server/src/email/templates.rs)
- [worker.rs](file://rust/crates/server/src/email/worker.rs)
- [email-flow-e2e.py](file://rust/tools/email-flow-e2e.py)
- [smtp-sink.py](file://rust/tools/smtp-sink.py)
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
9. Conclusion

## Introduction
Nudge’s email service is a server-side email delivery subsystem that renders application messages, persists them to a Redis-backed queue when available, and sends them over SMTP. It supports two drivers:
- Logger driver for local testing and diagnostics.
- SMTP driver for actual delivery through any provider-compatible SMTP server.

The system provides:
- Environment-driven configuration via environment variables.
- HTML and plain-text templates with token-based replacement.
- A background worker using Redis for reliable delivery with retries.
- Exponential backoff retry logic for direct sender calls.
- Test tooling for capturing SMTP traffic and validating end-to-end workflows such as email verification and password resets.

This document explains the SMTP backend, template rendering, worker pipeline, queue semantics, configuration, bulk sending approach, analytics observations available from logs and Redis state, and security considerations based on implementation evidence.

## Project Structure
The email module exposes a small public surface and delegates most behavior to internal modules:
- `config` parses and validates environment configuration.
- `service` constructs messages, exposes direct and queued entry points, and initializes the process-wide configuration.
- `templates` renders application emails as HTML and text pairs.
- `sender` dispatches to either the logger or SMTP driver and applies upstream retry with jitter.
- `smtp` implements an RFC-compliant SMTP client with TLS, EHLO capabilities, STARTTLS upgrade, LOGIN/PLAIN authentication, dot-stuffing, quoted-printable encoding, and multipart MIME bodies.
- `queue` persists jobs to Redis with Lua scripts for claims, renewals, releases, completion/failure, retention pruning, and worker leases.
- `worker` owns a long-running Redis-based worker that processes one job at a time.

```mermaid
graph TB
  Client["Caller Code"] --> Service["service.rs"]
  Service --> Templates["templates.rs"]
  Service --> Sender["sender.rs"]
  Service --> Worker["worker.rs"]
  Worker --> QueueMod["queue.rs"]
  Sender --> Smtp["smtp.rs"]
  Config["config.rs"] --> Service
  Config --> QueueMod
  QueueMod --> Smtp
```

**Diagram sources**
- [mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)
- [config.rs:1-120](file://rust/crates/server/src/email/config.rs#L1-L120)
- [service.rs:1-100](file://rust/crates/server/src/email/service.rs#L1-L100)
- [queue.rs:1-120](file://rust/crates/server/src/email/queue.rs#L1-L120)
- [sender.rs:1-100](file://rust/crates/server/src/email/sender.rs#L1-L100)
- [smtp.rs:1-80](file://rust/crates/server/src/email/smtp.rs#L1-L80)
- [worker.rs:1-40](file://rust/crates/server/src/email/worker.rs#L1-L40)

**Section sources**
- [mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)

## Core Components
This section outlines responsibilities and integration points.

- Configuration model
  - Driver selection between `Logger` and `Smtp`.
  - SMTP transport options including host, port, optional user/password authentication, TLS controls derived from the default 587 port behavior, and an optional HELO/EHLO name.
  - From header defaults and validation errors when required fields are missing.

- Message construction
  - Translates rendered templates and subject/to lines into an SMTP-friendly `SendMailOptions`.
  - Respects an explicit per-call `from` override when provided by callers.

- Template engine
  - Supplies a set of built-in application messages such as verification, password reset, and workspace invites.
  - Produces paired HTML and plain-text output.
  - Escapes values, normalizes image paths relative to a base URL, formats dates/durations, and replaces template tokens using string substitution helpers.

- Sending abstraction
  - Direct sender routes to logger or SMTP implementations.
  - Wraps repeated attempts with configurable exponential backoff and jitter.
  - Logger driver prints a structured log; SMTP driver performs network I/O.

- SMTP client
  - Connects via TCP and optionally upgrades to TLS using Rustls with system root certificates.
  - Sends EHLO and inspects advertised capabilities for STARTTLS, AUTH LOGIN, and AUTH PLAIN.
  - Performs AUTH LOGIN with Base64-encoded username/password steps, or AUTH PLAIN with a zero-padded identity format.
  - Builds RFC 822-style MIME multipart messages with text/plain and text/html parts encoded as quoted-printable.
  - Applies dot-stuffing before DATA transmission and properly handles QUIT.

- Redis-backed queue and worker
  - Job schema holds envelope metadata and rendered body.
  - Atomic claim/renew/release/complete/fail flows implemented with embedded Lua scripts.
  - Worker acquisition lease ensures only one active worker instance processes the queue.
  - Per-job attempt tracking with bounded retries.

```mermaid
classDiagram
    class EmailSendConfig {
        +driver
        +from_name
        +from_address
        +smtp
    }

    class SmtpTransportOptions {
        +host
        +port
        +auth
        +secure
        +ignore_tls
        +require_tls
        +name
    }

    class SendMailOptions {
        +from
        +to
        +subject
        +text
        +html
    }

    class RenderedEmail {
        +html
        +text
    }

    class QueuedEmailJob {
        +id
        +from
        +to
        +subject
        +text
        +html
    }

    EmailSendConfig --> SmtpTransportOptions : "optional"
    RenderedEmail --> SendMailOptions : "constructed into"
    QueuedEmailJob --> SendMailOptions : "recreates on delivery"
```

**Diagram sources**
- [config.rs:20-120](file://rust/crates/server/src/email/config.rs#L20-L120)
- [smtp.rs:60-95](file://rust/crates/server/src/email/smtp.rs#L60-L95)
- [queue.rs:245-365](file://rust/crates/server/src/email/queue.rs#L245-L365)
- [templates.rs:7-25](file://rust/crates/server/src/email/templates.rs#L7-L25)

**Section sources**
- [config.rs:1-180](file://rust/crates/server/src/email/config.rs#L1-L180)
- [service.rs:1-120](file://rust/crates/server/src/email/service.rs#L1-L120)
- [templates.rs:1-100](file://rust/crates/server/src/email/templates.rs#L1-L100)
- [sender.rs:1-120](file://rust/crates/server/src/email/sender.rs#L1-L120)
- [smtp.rs:60-205](file://rust/crates/server/src/email/smtp.rs#L60-L205)
- [queue.rs:240-470](file://rust/crates/server/src/email/queue.rs#L240-L470)
- [worker.rs:1-120](file://rust/crates/server/src/email/worker.rs#L1-L120)

## Architecture Overview
The high-level architecture separates concerns across four layers.

```mermaid
sequenceDiagram
  participant App as "Application Caller"
  participant Svc as "EmailService"
  participant Tpl as "Templates"
  participant Wkr as "Worker"
  participant Q as "Redis Queue"
  participant Sen as "Sender"
  participant Sm as "SMTP"

  App->>Svc: "send_transactional_email(...) | enqueue_transactional_email(...)"
  alt Direct mode
    Svc->>Tpl: "render template"
    Svc->>Sen: "deliver message"
    Sen-->>App: "success or error"
    Sen->>Sm: "transmit over SMTP if configured"
  else Queue mode
    Svc->>Wkr: "install queue with Redis client"
    Svc->>Q: "enqueue job"
    Note over Q: "Atomic Lua operations<br/>claim/renew/release/finish"
    Q-->>Wkr: "next due job"
    Wkr->>Sen: "send(job)"
    Sen->>Sm: "transmit over SMTP if configured"
    Wkr->>Q: "complete or schedule retry/fail"
  end
```

**Diagram sources**
- [service.rs:40-205](file://rust/crates/server/src/email/service.rs#L40-L205)
- [worker.rs:1-180](file://rust/crates/server/src/email/worker.rs#L1-L180)
- [queue.rs:120-220](file://rust/crates/server/src/email/queue.rs#L120-L220)
- [sender.rs:80-160](file://rust/crates/server/src/email/sender.rs#L80-L160)
- [smtp.rs:205-415](file://rust/crates/server/src/email/smtp.rs#L205-L415)

**Section sources**
- [service.rs:1-205](file://rust/crates/server/src/email/service.rs#L1-L205)
- [worker.rs:1-240](file://rust/crates/server/src/email/worker.rs#L1-L240)
- [queue.rs:1-220](file://rust/crates/server/src/email/queue.rs#L1-L220)
- [sender.rs:60-180](file://rust/crates/server/src/email/sender.rs#L60-L180)
- [smtp.rs:190-420](file://rust/crates/server/src/email/smtp.rs#L190-L420)

## Detailed Component Analysis

### SMTP Backend Implementation
The SMTP backend connects to arbitrary SMTP servers following this sequence:
1. Establish TCP connection.
2. Optionally wrap the stream with TLS immediately when the configured port indicates secure mode.
3. Expect the initial banner and send EHLO with a hostname.
4. If not already secured, automatically attempt STARTTLS when advertised and re-announce EHLO after upgrading.
5. Negotiate authentication if credentials were supplied:
   - Prefer AUTH LOGIN when supported, performing the standard two-step challenge exchange.
   - Fall back to AUTH PLAIN when LOGIN is absent but PLAIN is advertised.
   - Fail with an authentication support error when credentials are present but neither mechanism is offered.
6. Perform MAIL FROM, RCPT TO, and DATA commands.
7. Encode both plain and HTML bodies as quoted-printable inside a multipart/alternative MIME message with random boundary markers.
8. Apply dot-stuffing on outgoing data so literal single-line terminators do not interfere with SMTP protocol framing.
9. Terminate the session with QUIT.

```mermaid
flowchart TD
  Start(["SMTP send"]) --> Tcp["Open TCP connection"]
  Tcp --> Secure{"Port implies implicit TLS?"}
  Secure -- Yes --> TLSConnect["Wrap socket with TLS"]
  Secure -- No --> Banner["Read 220 banner"]
  TLSConnect --> Banner
  Banner --> Ehlo["Send EHLO"]
  Ehlo --> StartTls{"STARTTLS advertised?"}
  StartTls -- Yes --> Upgrade["StartTLS and re-EHLO"]
  StartTls -- No --> AuthCheck{"Auth credentials configured?"}
  Upgrade --> AuthCheck
  AuthCheck -- Yes --> ChooseAuth{"LOGIN or PLAIN?"}
  AuthCheck -- No --> MailFrom["MAIL FROM"]
  ChooseAuth --> Login["AUTH LOGIN or AUTH PLAIN"]
  Login --> MailFrom
  MailFrom --> Recipients["RCPT TO for each recipient"]
  Recipients --> Data["DATA"]
  Data --> BuildMime["Build multipart/alternative<br/>quoted-printable bodies"]
  BuildMime --> DotStuff["Apply dot-stuffing"]
  DotStuff --> Accept250["Expect final 250 success"]
  Accept250 --> Quit["QUIT"]
  Quit --> End(["Success"])
```

**Diagram sources**
- [smtp.rs:205-415](file://rust/crates/server/src/email/smtp.rs#L205-L415)
- [smtp.rs:505-643](file://rust/crates/server/src/email/smtp.rs#L505-L643)

Key implementation characteristics:
- Uses async Rust I/O via Tokio and buffered streams.
- Verifies server TLS certificates against root certificate trust stores provided by the webpki roots crate.
- Reports distinct error types for I/O, protocol anomalies, TLS failures, and unsupported authentication.
- Provides test utilities for asserting transcript correctness and capability negotiation.

Provider connectivity notes grounded in the code:
- The implementation is generic and works with any provider that follows standard SMTP command/response behavior.
- Gmail and similar providers can be reached by supplying their SMTP host, port, user/password credentials, and respecting TLS requirements.
- Outlook and Exchange systems can be used where SMTP access is enabled; some enterprise setups may rely on OAuth-only endpoints, which are not modeled here because SMTP requires username/password or platform-managed credentials over SMTP.
- Custom SMTP servers require correct HOST, PORT, optional TLS flags, and compatible AUTH methods.

**Section sources**
- [smtp.rs:1-205](file://rust/crates/server/src/email/smtp.rs#L1-L205)
- [smtp.rs:205-415](file://rust/crates/server/src/email/smtp.rs#L205-L415)
- [smtp.rs:505-643](file://rust/crates/server/src/email/smtp.rs#L505-L643)

### Template Rendering System
Template rendering produces a `RenderedEmail` containing HTML and text variants suitable for multipart delivery. Built-in templates cover:
- Email address verification.
- Password reset and account setup messages.
- Workspace invitations with dynamic sender, workspace name, and logo.

Rendering features include:
- Token substitution for locale, links, display names, workspace identifiers, and other business data.
- HTML-safe escaping utilities for untrusted content.
- Absolute path resolution for images hosted under the application file storage area, ensuring email clients can load assets.
- UTC date formatting utilities producing human-readable calendar strings and timestamps.
- Humanized duration formatting for messages mentioning link validity windows.

Template authoring guidelines observed in the codebase:
- Prefer stable `{{token}}` placeholders rather than raw concatenation.
- Escape user-provided values through the provided escaper.
- Use absolute URLs for static assets to avoid client-relative path failures.
- Provide both HTML and plaintext variants for maximum compatibility.
- Keep sensitive data out of subject lines unless necessary; prefer link-based actions.

Current built-in templates live alongside helper utilities in the same module. New email types should add paired HTML/text constants and expose factory functions that accept context arguments and return `RenderedEmail`.

**Section sources**
- [templates.rs:1-100](file://rust/crates/server/src/email/templates.rs#L1-L100)
- [templates.rs:201-290](file://rust/crates/server/src/email/templates.rs#L201-L290)

### Worker-Based Processing Pipeline
Nudge includes a background Redis worker that transforms enqueued jobs into real SMTP delivery attempts.

Process overview:
- Installation creates a named worker handle, spawns a loop, and records shutdown/finished signaling channels.
- The worker periodically acquires a distributed lease on the queue to prevent concurrent processing.
- In each cycle, it attempts to claim one eligible job by due-time score.
- Before delivering, it starts a lease-renew task that continually refreshes the lease.
- On successful delivery, it marks the job completed.
- On failure, it checks whether retries remain:
  - If retries remain, it releases the job with a computed backoff delay.
  - Otherwise, it marks the job failed.
- Periodic pruning removes completed and failed receipts and history beyond configured retention limits.

```mermaid
stateDiagram-v2
  [*] --> Idle
  Idle --> Claimed : "acquire worker lease"
  Claimed --> Delivering : "claim next due job"
  Delivering --> Completed : "delivery succeeded"
  Delivering --> RetryScheduled : "retry remains"
  Delivering --> Failed : "no retries left"
  RetryScheduled --> Idle : "lease released with delay"
  Completed --> Idle : "prune retained results"
  Failed --> Idle : "prune retained results"
```

**Diagram sources**
- [worker.rs:120-290](file://rust/crates/server/src/email/worker.rs#L120-L290)
- [queue.rs:1-120](file://rust/crates/server/src/email/queue.rs#L1-L120)

Retry policy details:
- Direct sending uses up to four total attempts derived from a retry limit plus the initial attempt, applying exponential backoff with jitter.
- Redis worker treats each claim as one delivery attempt. Jobs are allowed multiple tries until the attempt counter reaches the design boundary.
- Queue-level retry delays use the same backoff mathematically, scaled by the completed-attempts value.

Delivery status tracking:
- Success leaves a completion receipt keyed by job identifier.
- Failure records a failure receipt along with the final attempt count.
- These receipts persist according to configured completion and failure retention policies.
- Workers prune old entries regularly to avoid unbounded growth.

Reliability guarantees:
- At-least-once delivery semantics because claims can renew while a worker processes.
- Loss protection is bounded by Redis persistence configuration; Nudge defines its own logical states and timers atop Redis rather than a transactional message broker.
- Deduplication of queue inserts is supported through stable job IDs derived from an optional deduplication key.

Operational note:
- When no Redis worker is installed, queuing falls back to spawning a Tokio task and calling direct delivery. This fallback intentionally logs errors instead of failing silently when a queue backend is unavailable.

**Section sources**
- [worker.rs:1-290](file://rust/crates/server/src/email/worker.rs#L1-L290)
- [queue.rs:1-220](file://rust/crates/server/src/email/queue.rs#L1-L220)
- [queue.rs:365-708](file://rust/crates/server/src/email/queue.rs#L365-L708)

### Configuration and Providers
Configuration comes from environment variables read during process initialization. The exposed API returns `EmailSendConfig`, which selects a driver and supplies sender identity and SMTP settings.

Important configuration elements observable in the code:
- Driver selection: logger or smtp.
- Default from-name and from-address with documented defaults for development.
- SMTP host and port, with a default SMTP port constant.
- Optional SMTP user and password.
- TLS-related flags influenced by whether the port indicates implicit TLS or the explicit no-TLS setting.
- Optional server name used during EHLO.

Example configuration shapes are illustrated below. Replace placeholder values with actual provider endpoints.

- Developer logger driver
  ```yaml
  EMAIL_DRIVER: LOGGER
  # EMAIL_FROM_NAME and EMAIL_FROM_ADDRESS have defaults but can be overridden
  ```

- Generic SMTP provider
  ```yaml
  EMAIL_DRIVER: SMTP
  EMAIL_SMTP_HOST: smtp.provider.example
  EMAIL_SMTP_PORT: 587
  EMAIL_SMTP_USER: your.smtp.user
  EMAIL_SMTP_PASSWORD: your.smtp.password
  ```

- Implicit TLS SMTP provider, commonly port 465
  ```yaml
  EMAIL_DRIVER: SMTP
  EMAIL_SMTP_HOST: smtp.provider.example
  EMAIL_SMTP_PORT: 465
  EMAIL_SMTP_USER: your.smtp.user
  EMAIL_SMTP_PASSWORD: your.smtp.password
  ```

- Provider requiring explicit STARTTLS
  ```yaml
  EMAIL_DRIVER: SMTP
  EMAIL_SMTP_HOST: smtp.provider.example
  EMAIL_SMTP_PORT: 587
  EMAIL_SMTP_NO_TLS: false
  EMAIL_SMTP_USER: your.smtp.user
  EMAIL_SMTP_PASSWORD: your.smtp.password
  ```

Notes:
- Port 465 triggers implicit TLS handling in the configuration layer.
- Port 587 typically corresponds to STARTTLS; the SMTP client auto-negotiates STARTTLS when advertised unless explicitly disabled.
- For custom corporate SMTP gateways, ensure the server advertises AUTH LOGIN or AUTH PLAIN if credentials are configured.
- There is no native OAuth-through-SMTP implementation in this module. Provider-specific OAuth integration would need to be added separately or delegated to the provider’s recommended integration method (for example, app passwords or SMTP relay services where permitted).

**Section sources**
- [config.rs:1-180](file://rust/crates/server/src/email/config.rs#L1-L180)

### Bulk Email Operations
The queue and sender models currently assume one recipient per email. Bulk sending therefore means generating one job per destination address. Recommended operational approaches:
- Generate one `QueuedEmailJob` per unique recipient.
- Use a stable deduplication key if the same logical operation should not be inserted more than once.
- Enqueue jobs in batches by repeatedly calling the queue enqueue function; avoid blocking the caller thread by preferring the asynchronous queue path.
- Avoid constructing extremely large payloads; keep the rendered body size reasonable for SMTP providers and Redis persistence.

The current data model does not expose an array-of-recipients field in the queue schema, even though the lower SMTP options support recipient lists. Queue serialization targets single recipients per job.

Bulk best practices grounded in implementation evidence:
- Do not exceed job payload sizes without confirming Redis memory capacity.
- Track job identifiers returned or constructed externally to correlate deliveries.
- Monitor completion and failure receipts rather than relying on transient worker logs alone.
- Be mindful of SMTP rate limits and provider quotas when emitting many jobs concurrently.

**Section sources**
- [queue.rs:245-365](file://rust/crates/server/src/email/queue.rs#L245-L365)
- [sender.rs:80-160](file://rust/crates/server/src/email/sender.rs#L80-L160)

### Bounce Handling and Delivery Status Tracking
Bounces:
- The SMTP client treats non-success responses during SMTP command sequences as protocol errors.
- The queue worker records a delivery failure when the sender cannot deliver a job.
- There is no explicit parsing of provider bounce responses or classification into hard/soft bounces. Providers may also queue delivery and report bounces asynchronously after acceptance, which cannot be reflected by synchronous SMTP commands.

Status tracking:
- Successful delivery leaves a completed receipt in Redis.
- Failed delivery leaves a failed receipt and updates the attempt counter.
- Retention policies bound the number of recorded completions and failures.
- Workers periodically prune stale result sets.

Recommended external monitoring:
- Surface completion and failure counts from Redis keys as metrics.
- Correlate completion receipts with application events if stronger auditing is needed.
- Introduce provider-specific webhook or logging mechanisms outside Nudge if bounce categorization is required.

**Section sources**
- [queue.rs:1-120](file://rust/crates/server/src/email/queue.rs#L1-L120)
- [queue.rs:520-708](file://rust/crates/server/src/email/queue.rs#L520-L708)
- [worker.rs:201-290](file://rust/crates/server/src/email/worker.rs#L201-L290)

### Security and Privacy Considerations
Credentialed configuration:
- SMTP user and password are read from environment variables and stored in the in-process configuration object.
- Debug representations redact SMTP password fields.
- Redis delivery configuration created for workers also redacts credential printing and never leaks secrets in structured debug output.

Credential handling guidance based on the code:
- Do not embed credentials directly in source code; always supply via environment variables.
- Protect the runtime environment with least-privilege operating-system permissions and secret management tooling.
- Prefer TLS-enabled SMTP connections; implicit TLS is detected by the port default, and STARTTLS is automatically negotiated when the server advertises it.
- Validate that provider SMTP endpoints are reachable through your network policy and DNS resolvers.

Privacy:
- Emails may contain links and identifiers. Ensure that generated tokens, user names, and workspace links are scoped appropriately.
- Avoid logging full message bodies unless debugging a specific issue. The logger driver intentionally prints sent-message structure, so treat that output as potentially sensitive.
- Limit audit logs and Redis keys to what operators require. Complete/failure receipt retention should be balanced against privacy obligations.

Authentication model:
- SMTP authentication uses username/password. Provider-specific OAuth flows are not part of this SMTP implementation.
- If your provider forbids password-based SMTP, configure an approved SMTP relay or app-password workflow as documented by the provider.

**Section sources**
- [config.rs:1-120](file://rust/crates/server/src/email/config.rs#L1-L120)
- [queue.rs:305-345](file://rust/crates/server/src/email/queue.rs#L305-L345)
- [worker.rs:290-340](file://rust/crates/server/src/email/worker.rs#L290-L340)

### Analytics Observations
Analytics must be assembled from available signals because there is no dedicated email analytics database in this module:
- Process logs from the logger driver record outbound headers and body fragments.
- Worker and sender logs include error kinds and contextual identifiers for failures.
- Redis queue state captures completed versus failed statuses, attempt counts, and latest processed IDs.
- End-to-end tests validate verification and password-reset flows and can be extended to assert additional operational outcomes.

Suggested analytics build-out:
- Export completion and failure receipt counts as time-series metrics.
- Record average delivery latency between enqueue and complete status.
- Group failures by error categories such as network, protocol, TLS, and authentication.
- Preserve correlation IDs so downstream audit systems can trace jobs through Nudge and provider mailboxes.

[No sources needed since this section synthesizes existing signal sources without analyzing new files]

## Dependency Analysis
High-level dependencies among email components:

```mermaid
graph LR
  Config["email::config"] --> Service["email::service"]
  Templates["email::templates"] --> Service
  Service --> Sender["email::sender"]
  Service --> Worker["email::worker"]
  Worker --> QueueMod["email::queue"]
  QueueMod --> Smtp["email::smtp"]
  Sender --> Smtp
```

**Diagram sources**
- [service.rs:1-60](file://rust/crates/server/src/email/service.rs#L1-L60)
- [worker.rs:1-40](file://rust/crates/server/src/email/worker.rs#L1-L40)
- [queue.rs:1-30](file://rust/crates/server/src/email/queue.rs#L1-L30)
- [sender.rs:1-30](file://rust/crates/server/src/email/sender.rs#L1-L30)

Coupling observations:
- The service layer depends on templates, sender, config, and queue/worker integration points.
- The queue layer depends on sender and config only indirectly by converting stored job metadata back into a delivery configuration.
- The SMTP module is leaf infrastructure and has no inward imports from higher layers.
- The worker coordinates queue and sender without embedding SMTP protocol details.

External integrations:
- Redis for durable queue state.
- TLS library rooted in system trust stores.
- Any SMTP provider that follows RFC behavior.

Potential circularities:
- None observed; all edges point toward configuration, transport, persistence, or worker coordination.

**Section sources**
- [service.rs:1-205](file://rust/crates/server/src/email/service.rs#L1-L205)
- [queue.rs:200-470](file://rust/crates/server/src/email/queue.rs#L200-L470)
- [worker.rs:1-240](file://rust/crates/server/src/email/worker.rs#L1-L240)
- [sender.rs:1-160](file://rust/crates/server/src/email/sender.rs#L1-L160)
- [smtp.rs:1-205](file://rust/crates/server/src/email/smtp.rs#L1-L205)

## Performance Considerations
Observed performance characteristics and recommendations:
- Worker concurrency is limited to one active worker lease and one claimed job per worker, keeping ordering simple and reducing contention. Adjusting this constraint requires changing both the queue constants and worker scheduling assumptions.
- Lease renewal runs every fixed interval while a job is being processed, preventing long-running tasks from losing ownership prematurely.
- Redis Lua scripts perform atomic operations, avoiding race conditions around due lists, attempts, and receipts.
- Retention is bounded by both time and count; completed and failed histories are periodically pruned.
- Sender retry adds exponential delays with jitter, which reduces thundering herd effects when the upstream SMTP provider is temporarily degraded.
- SMTP sends occur sequentially per connection in the current flow; horizontal scaling of delivery can be achieved by running multiple worker processes sharing the same Redis queue.

Optimization opportunities visible from the code:
- Configure Redis connection pooling appropriately for multi-worker deployments.
- Tune worker polling and pruning intervals according to expected throughput.
- Monitor Redis memory usage and adjust completion/failure retention thresholds based on compliance and observability needs.
- Consider batching template rendering for bulk campaigns to reduce per-job CPU overhead.

**Section sources**
- [queue.rs:1-120](file://rust/crates/server/src/email/queue.rs#L1-L120)
- [sender.rs:80-160](file://rust/crates/server/src/email/sender.rs#L80-L160)
- [worker.rs:1-240](file://rust/crates/server/src/email/worker.rs#L1-L240)

## Troubleshooting Guide
Common issues and how the implementation responds:

| Symptom | Likely Cause | Evidence and Guidance |
| --- | --- | --- |
| Direct send fails with missing SMTP options | SMTP driver selected but no transport configured | Service validation rejects delivery and returns a missing-options error when SMTP is required but absent. |
| SMTP connection refused or timed out | Host/port misconfiguration or firewall rule blocking traffic | SmtpError reports IO failures; verify host, port, and network egress rules. |
| Authentication fails | Missing or unsupported AUTH methods | SMTP implementation checks for AUTH LOGIN or PLAIN after EHLO and returns an unsupported-auth error if credentials exist but neither is advertised. |
| TLS handshake failure | Incorrect hostname, provider chain mismatch, or wrong port mode | TLS connector wraps system roots; check server name resolution and implicit-vs-starttls port choice. |
| Worker stops processing | Redis connection loss or lost worker lease | Worker logs warnings and retries lease acquisition after a short restart delay. |
| Jobs never complete | Redis down, Lua script error, or malformed job payload | Queue operations map Redis failures to a redis error kind; validate job ID length and hex digits. |
| Email appears twice | Multiple enqueue calls without deduplication key | Use stable job IDs for idempotent submissions when possible. |
| Body contains extra line terminator | Data not passed through SMTP builder | Confirm message building goes through `build_rfc822` and uses quoted-printable transport encoding. |

Relevant diagnostic artifacts:
- E2E test harness reads the SMTP sink log to verify headers, body content, token presence, and subsequent workflow transitions.
- SMTP sink utility accepts SMTP traffic and records commands and message content for inspection.

**Section sources**
- [service.rs:20-60](file://rust/crates/server/src/email/service.rs#L20-L60)
- [smtp.rs:20-45](file://rust/crates/server/src/email/smtp.rs#L20-L45)
- [queue.rs:430-708](file://rust/crates/server/src/email/queue.rs#L430-L708)
- [email-flow-e2e.py:1-200](file://rust/tools/email-flow-e2e.py#L1-L200)
- [smtp-sink.py:1-80](file://rust/tools/smtp-sink.py#L1-L80)

## Conclusion
Nudge’s email subsystem combines straightforward configuration, robust SMTP transport, safe template rendering, and a deterministic Redis-based worker queue. It prioritizes reliability through atomic queue operations, retry backoff, bounded retention, and clear error signaling. The SMTP backend is provider-agnostic and relies on standard protocols rather than vendor-specific SDKs. Operators should:
- Provide SMTP credentials securely through environment variables.
- Prefer TLS-enabled connections and review STARTTLS negotiation.
- Monitor Redis queues for completion, failure, and retention.
- Extend analytics by exporting queue state and sender logs.
- Handle bounces through provider-side mechanisms and external logging, since the SMTP client does not parse bounces.
- Plan bulk campaigns as many single-recipient jobs with appropriate rate limiting.

[No sources needed since this section summarizes without analyzing specific files]