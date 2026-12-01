# Queue Processing & Workers

<cite>
**Referenced Files in This Document**
- [email/mod.rs](file://rust/crates/server/src/email/mod.rs)
- [email/service.rs](file://rust/crates/server/src/email/service.rs)
- [email/queue.rs](file://rust/crates/server/src/email/queue.rs)
- [email/worker.rs](file://rust/crates/server/src/email/worker.rs)
- [email/config.rs](file://rust/crates/server/src/email/config.rs)
- [email/sender.rs](file://rust/crates/server/src/email/sender.rs)
- [email/templates.rs](file://rust/crates/server/src/email/templates.rs)
- [events/payload.rs](file://rust/crates/server/src/events/payload.rs)
- [events/record.rs](file://rust/crates/server/src/events/record.rs)
- [events/registry.rs](file://rust/crates/server/src/events/registry.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Template Rendering and Output Equivalence Verification](#template-rendering-and-output-equivalence-verification)
7. [Integration with the Event System](#integration-with-the-event-system)
8. [Dependency Analysis](#dependency-analysis)
9. [Performance Considerations](#performance-considerations)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction

Nudge’s email queue processing system delivers transactional emails asynchronously through a Redis-backed queue, a single concurrent worker process, and a separate retry-and-delivery layer. The design emphasizes reliability over throughput: it deduplicates queued jobs, uses atomic Lua scripts for lease, retry, completion, and failure handling, persists short histories of completed and failed deliveries, and exposes manual acknowledgment primitives.

The broader event subsystem that emits record events to SSE subscribers, webhooks, and workflow workers also applies per-subscriber read permissions and field masking, batches upserted records separately from matching record queries, and excludes unknown object names from subscription delivery. This document updates its integration section to cover those changes while keeping the existing email queue architecture documentation unchanged.

## Project Structure

The implementation lives under `rust/crates/server/src/email`:

| Module | Responsibility |
| --- | --- |
| `mod.rs` | Exposes the email module and the process-wide configuration initializer. |
| `config.rs` | Reads environment-driven configuration, selects drivers, and validates SMTP settings. |
| `templates.rs` | Defines rendered email content models, template helpers, and parity tests that assert upstream HTML/text equivalence. |
| `sender.rs` | Sends email payloads with retry and exponential backoff; switches between logger and SMTP drivers. |
| `queue.rs` | Implements Redis-based queues, job types, atomic operations, retention policies, and delivery metadata keys. |
| `worker.rs` | Installs and runs an exclusive Redis worker, claims work, retries failures, and drains on shutdown. |
| `service.rs` | Bridges callers into direct synchronous delivery or asynchronous queue submission and builds message structures from rendered email content. |

```mermaid
graph TB
    Service["service.rs<br/>Caller-facing API + build_message"] --> Sender["sender.rs<br/>Retry + Driver Dispatch"]
    Service --> Worker["worker.rs<br/>Single worker process"]
    Worker --> Queue["queue.rs<br/>Redis queue primitives"]
    Queue --> Redis["External Redis"]
    Sender --> SmtpConfig["config.rs<br/>SMTP driver config"]
    Service --> Templates["templates.rs<br/>RenderedEmail + parity tests"]
```

**Diagram sources**
- [email/mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)
- [email/service.rs:1-L100](file://rust/crates/server/src/email/service.rs#L1-L100)
- [email/worker.rs:1-L60](file://rust/crates/server/src/email/worker.rs#L1-L60)
- [email/queue.rs:201-L260](file://rust/crates/server/src/email/queue.rs#L201-L260)
- [email/config.rs:1-L120](file://rust/crates/server/src/email/config.rs#L1-L120)
- [email/sender.rs:1-L60](file://rust/crates/server/src/email/sender.rs#L1-L60)

**Section sources**
- [email/mod.rs:1-11](file://rust/crates/server/src/email/mod.rs#L1-L11)

## Core Components

### Email Configuration

Email transport is configured through environment variables. Valid drivers are:

| Value | Behavior |
| --- | --- |
| `LOGGER` | Logs message contents; never requires SMTP configuration. Used by default and testing. |
| `SMTP` | Requires host and port. Defaults to port `587`. TLS selection is influenced by port `465` or `EMAIL_SMTP_NO_TLS`. |

Environment variables include:

| Variable | Purpose | Notes |
| --- | --- | --- |
| `EMAIL_DRIVER` | Transport driver. | Default is `LOGGER`; invalid values produce a configuration error. |
| `EMAIL_FROM_NAME` | Sender display name. | Has defaults used throughout tests. |
| `EMAIL_FROM_ADDRESS` | Sender email address. | Has defaults used throughout tests. |
| `EMAIL_SMTP_HOST` | SMTP hostname. | Required for `SMTP` mode. |
| `EMAIL_SMTP_PORT` | SMTP port. | Defaults to `587`; must be nonzero. |
| `EMAIL_SMTP_USER` | SMTP username. | Optional. |
| `EMAIL_SMTP_PASSWORD` | SMTP password. | Optional. |
| `EMAIL_SMTP_NO_TLS` | Disables implicit TLS and ignores TLS negotiation errors. | Truthy values set insecure options. |
| `EMAIL_SMTP_NAME` | SMTP EHLO/HELO identifier. | Falls back to the OS hostname if absent. |

`init_from_env` logs the driver, sender address, and SMTP host when available, and warns if configuration is incomplete. Process-wide access is guarded by `OnceLock`, so callers can query current configuration after initialization.

**Section sources**
- [email/config.rs:1-L120](file://rust/crates/server/src/email/config.rs#L1-L120)
- [email/config.rs:121-L200](file://rust/crates/server/src/email/config.rs#L121-L200)
- [email/config.rs:201-L250](file://rust/crates/server/src/email/config.rs#L201-L250)
- [email/service.rs:1-L45](file://rust/crates/server/src/email/service.rs#L1-L45)

### Job Model and Idempotent Submission

A queued job contains:

| Field | Description |
| --- | --- |
| `id` | Unique delivery identifier. Supports stable or random formats. |
| `from` | Optional override sender address. |
| `to` | Single recipient address. |
| `subject` | Message subject. |
| `text` | Plaintext body. |
| `html` | HTML body. |

Job IDs have two generation modes:

| Mode | Property |
| --- | --- |
| Random | SHA-256 of 16 random bytes. Suitable when the caller cannot supply a deduplication key. |
| Stable | Preimage is hashed twice together with a version salt. Useful for exact-idempotency against a business key. |

Deduplication occurs atomically at enqueue time. If a job already exists in the active job store or if there is already a completed receipt or failed receipt for that ID, the enqueue operation returns `false` instead of duplicating it.

```mermaid
flowchart TD
    Start["Caller requests enqueue"] --> Validate["Validate job fields"]
    Validate --> Exists{"Existing job,<br/>completed receipt,<br/>or failed receipt?"}
    Exists -->|Yes| Reject["Return enqueued=false"]
    Exists -->|No| StoreJob["Store serialized job"]
    StoreJob --> SetAttempts["Initialize attempt counter"]
    SetAttempts --> ScoreDue["Score due-time Redis sorted set"]
    ScoreDue --> Success["Return enqueued=true"]
```

**Diagram sources**
- [email/queue.rs:1-L80](file://rust/crates/server/src/email/queue.rs#L1-L80)
- [email/queue.rs:550-L620](file://rust/crates/server/src/email/queue.rs#L550-L620)

**Section sources**
- [email/queue.rs:261-L360](file://rust/crates/server/src/email/queue.rs#L261-L360)
- [email/queue.rs:361-L430](file://rust/crates/server/src/email/queue.rs#L361-L430)
- [email/queue.rs:530-L620](file://rust/crates/server/src/email/queue.rs#L530-L620)

### Delivery Tracking Keys and History

The queue uses a shared Redis prefix, normally `nudge:email:delivery:v1`, and organizes state as follows:

| Redis Key Pattern | Purpose |
| --- | --- |
| `{prefix}:jobs` | Active job payload map. |
| `{prefix}:due` | Sorted set used to schedule claimable and renewed work. |
| `{prefix}:leases` | Active lease tokens. |
| `{prefix}:attempts` | Total completed attempts per delivered job. |
| `{prefix}:worker` | Current exclusive worker identity. |
| `{prefix}:worker-leases` | Lease expiry scores for workers. |
| `{prefix}:completed` | Time-scored history of completed delivery outcomes. |
| `{prefix}:failed` | Time-scored history of terminal failures. |
| `{prefix}:metadata` | Shared metadata storage used by completion and pruning logic. |
| `{prefix}:completed:{id}` | Completeness receipt record keyed by delivery ID. |
| `{prefix}:failed:{id}` | Terminal failure receipt record keyed by delivery ID. |

Completion and failure events update both ordered time series and receipt records. Retention periodically removes older entries based on configured expiration windows and a bounded history size.

**Section sources**
- [email/queue.rs:1-L80](file://rust/crates/server/src/email/queue.rs#L1-L80)
- [email/queue.rs:700-L780](file://rust/crates/server/src/email/queue.rs#L700-L780)

## Architecture Overview

Nudge provides two delivery paths. Callers choose between immediate execution and queue scheduling.

```mermaid
sequenceDiagram
    participant Caller as "Application code"
    participant Service as "service.rs"
    participant Worker as "worker.rs"
    participant Queue as "queue.rs"
    participant Redis as "Redis"
    participant Sender as "sender.rs"
    
    Caller->>Service: "enqueue_transactional_email(...)"
    Service->>Worker: "queue()"
    alt Worker installed
        Service->>Queue: "enqueue(job)"
        Queue->>Redis: "Insert via ENQUEUE_SCRIPT"
        Redis-->>Queue: "Success or duplicate"
        Queue-->>Service: "enqueued result"
        Service-->>Caller: "true/false"
    else No worker installed
        Service->>Sender: "deliver(...) directly"
        Sender-->>Caller: "Result"
    end
    
    Note over Worker,Redis: "Worker loop acquires worker lease, claims jobs, processes them."
    Worker->>Queue: "claim_with_connection(...)"
    Queue->>Redis: "CLAIM_SCRIPT"
    Redis-->>Queue: "Claimed job"
    Queue-->>Worker: "ClaimedEmailJob"
    Worker->>Sender: "send(...)"
    alt Success
        Worker->>Queue: "complete_with_connection(...)"
    else Retryable failure
        Worker->>Queue: "release_with_connection(..., delay)"
    else Final failure
        Worker->>Queue: "fail_with_connection(...)"
    end
```

**Diagram sources**
- [email/service.rs:100-L200](file://rust/crates/server/src/email/service.rs#L100-L200)
- [email/worker.rs:100-L200](file://rust/crates/server/src/email/worker.rs#L100-L200)
- [email/queue.rs:320-L450](file://rust/crates/server/src/email/queue.rs#L320-L450)
- [email/sender.rs:1-L80](file://rust/crates/server/src/email/sender.rs#L1-L80)

**Section sources**
- [email/service.rs:1-L100](file://rust/crates/server/src/email/service.rs#L1-L100)
- [email/worker.rs:1-L120](file://rust/crates/server/src/email/worker.rs#L1-L120)
- [email/queue.rs:1-L160](file://rust/crates/server/src/email/queue.rs#L1-L160)

## Detailed Component Analysis

### Direct vs Asynchronous Delivery

The service layer offers several delivery entry points:

| Function | Scheduling | Fallback | Notes |
| --- | --- | --- | --- |
| `send_transactional_email` / `send_transactional_email_with_from` | Direct synchronous delivery | Returns error immediately. | Suitable for simple flows where the caller manages async boundaries. |
| `queue_transactional_email` / `with_from` | Background task using the same Tokio runtime handle | None. | Logs failure but does not expose it to the original call site. |
| `enqueue_transactional_email` / `with_from` | Redis queue if worker is installed | Direct background delivery via `queue_transactional_email`. | Preferred durable path when the worker is available. |

Important behavior:

- Direct synchronous delivery validates the SMTP driver configuration before attempting to send. Missing SMTP options when using `SMTP` produce a `MissingSmtpOptions` error.
- Enqueuing first checks whether a worker has been installed through the process-global worker registry.
- If no worker is installed, the service falls back to background delivery rather than failing outright.
- If enqueueing fails, the service logs an error and falls back to direct background delivery.
- Background queue submission requires an active Tokio runtime handle; otherwise, the method returns `false`.

```mermaid
flowchart TD
    Entry["Caller chooses send or enqueue"] --> CheckRuntime{"Tokio runtime present?"}
    CheckRuntime -->|No| ReturnFalse["Return false for queued variants"]
    CheckRuntime -->|Yes| CheckWorker{"Email worker installed?"}
    CheckWorker -->|No| DirectBackground["Launch background direct delivery"]
    CheckWorker -->|Yes| Enqueue["Attempt Redis enqueue"]
    Enqueue --> EnqueueOk{"Enqueue succeeded?"}
    EnqueueOk -->|Yes| Queued["Return enqueued=true"]
    EnqueueOk -->|No| DirectBackgroundFallback["Log error and deliver directly"]
```

**Diagram sources**
- [email/service.rs:85-L200](file://rust/crates/server/src/email/service.rs#L85-L200)

**Section sources**
- [email/service.rs:1-L100](file://rust/crates/server/src/email/service.rs#L1-L100)
- [email/service.rs:100-L200](file://rust/crates/server/src/email/service.rs#L100-L200)

### Priority-Based Ordering

The queue stores due timestamps as Redis sorted-set scores. Jobs are claimed from the earliest score. By construction, this gives approximate FIFO ordering for jobs without scheduled delays and supports priority-style ordering when a caller supplies earlier due times.

Relevant characteristics:

- Jobs are scored by their due timestamp at enqueue time.
- During claim, the worker reads the lowest due timestamp candidates.
- Renewed leases rescore the job by adding the lease window.
- There is no separate priority field in the job model; priority is effectively expressed through due time.
- The constant concurrency is fixed at one job per worker.

```mermaid
flowchart TD
    EnqueueTime["Enqueue timestamp"] --> DueScore["Redis due-time sorted set"]
    DueScore --> ClaimOrder["Earliest due time claimed first"]
    Renew["Lease renewal"] --> Rescore["Rescore by new due time"]
    FailedRetry["Retry delay"] --> NewDue["New future due time"]
```

**Diagram sources**
- [email/queue.rs:1-L80](file://rust/crates/server/src/email/queue.rs#L1-L80)
- [email/queue.rs:320-L450](file://rust/crates/server/src/email/queue.rs#L320-L450)

**Section sources**
- [email/queue.rs:1-L120](file://rust/crates/server/src/email/queue.rs#L1-L120)

### Concurrency, Worker Processes, and Distributed Processing

The worker subsystem currently supports one effective worker because:

- A process installs a single global worker instance.
- Workers acquire an exclusive Redis lock under a worker-specific key.
- The next worker only takes over after the previous worker’s lease expires.
- Claim concurrency is `EMAIL_QUEUE_CONCURRENCY`, which defaults to `1`.

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Leasing : "acquire_worker_lease"
    Leasing --> Running : "lease acquired"
    Leasing --> Idle : "another worker holds lease"
    Running --> Pruning : "periodic prune"
    Pruning --> Running
    Running --> Working : "claim job"
    Working --> Running : "acknowledge, complete, or fail"
    Running --> Relocking : "shutdown drain or lease loss"
    Relocking --> Idle : "release_worker_lease"
```

**Diagram sources**
- [email/worker.rs:60-L140](file://rust/crates/server/src/email/worker.rs#L60-L140)
- [email/queue.rs:720-L780](file://rust/crates/server/src/email/queue.rs#L720-L780)

Scaling implication: horizontal scaling requires multiple independent queue namespaces or multiple queues behind a coordinator. With the current single-worker-per-namespace design, placing multiple workers on the same Redis prefix ensures only one wins the lease while others poll. This is safe for correctness but does not increase throughput unless queue isolation is applied across separate prefixes.

There is no built-in load balancing policy beyond first-wins Redis locking. Operators who need more parallelism should deploy multiple isolated delivery queues and fan out work accordingly.

**Section sources**
- [email/queue.rs:1-L40](file://rust/crates/server/src/email/queue.rs#L1-L40)
- [email/worker.rs:1-L80](file://rust/crates/server/src/email/worker.rs#L1-L80)
- [email/worker.rs:120-L200](file://rust/crates/server/src/email/worker.rs#L120-L200)
- [email/queue.rs:720-L780](file://rust/crates/server/src/email/queue.rs#L720-L780)

### Retry Logic and Exponential Backoff

There are two related retry layers:

| Layer | Scope | Strategy |
| --- | --- | --- |
| Upstream transport retry | Individual `send` call | At least one initial attempt plus up to three retries, totaling four attempts. |
| Queue-level retry | Completed attempts tracked in Redis | Allows up to four total delivery attempts before moving to terminal failure. |

Transport retry:

- Uses constants: `EMAIL_SEND_RETRY_LIMIT = 3`, initial delay `5,000 ms`, jitter up to `0.5`.
- Base delay doubles each attempt.
- Jitter adds randomized variance within `[base × (1 − jitter), base × (1 + jitter)]`.
- The retry wrapper stops early on success.

Queue-level retry:

- A failed delivery updates the attempt count.
- If another attempt remains, the job is rescheduled after a computed delay.
- After four total delivery attempts, the job transitions to terminal failure.
- Retry delay reuse calls the same exponential backoff helper.

```mermaid
flowchart TD
    Begin(["Delivery attempt"]) --> Send["Send email"]
    Send --> Sent{"Succeeded?"}
    Sent -->|Yes| Finish["Mark completed"]
    Sent -->|No| Attempts{"More attempts allowed?"}
    Attempts -->|Yes| ComputeDelay["Compute exponential-backoff delay with jitter"]
    ComputeDelay --> Reschedule["Release with delayed due time"]
    Reschedule --> Schedule["Wait until due time"]
    Schedule --> Send
    Attempts -->|No| Fail["Mark failed"]
```

**Diagram sources**
- [email/sender.rs:1-L100](file://rust/crates/server/src/email/sender.rs#L1-L100)
- [email/worker.rs:201-L300](file://rust/crates/server/src/email/worker.rs#L201-L300)
- [email/queue.rs:400-L450](file://rust/crates/server/src/email/queue.rs#L400-L450)

**Section sources**
- [email/sender.rs:1-L100](file://rust/crates/server/src/email/sender.rs#L1-L100)
- [email/sender.rs:201-L317](file://rust/crates/server/src/email/sender.rs#L201-L317)
- [email/worker.rs:201-L300](file://rust/crates/server/src/email/worker.rs#L201-L300)
- [email/queue.rs:380-L450](file://rust/crates/server/src/email/queue.rs#L380-L450)

### Error Categories

Errors fall into three primary categories:

| Category | Example Source | Meaning | Recovery |
| --- | --- | --- | --- |
| Configuration | `EmailConfigError`, missing SMTP options | Incorrect or incomplete setup. | Fix environment variables or driver configuration; do not treat as a transient network failure. |
| Transient queue or upstream | Network timeouts, connection drops, temporary SMTP failures | May resolve without intervention. | Transport retry and queue retry may succeed automatically. |
| Permanent delivery problem | Invalid recipient, final SMTP rejection, invalid job structure | Unlikely to recover without changing payload or configuration. | After exhausting retries, the job becomes terminal failure. |

The Rust error models are:

| Type | Usage |
| --- | --- |
| `EmailConfigError` | Configuration parsing failures, including missing SMTP host/port and unknown driver names. |
| `EmailSendError` | Top-level send failures, including missing SMTP options, wrapped configuration errors, and SMTP transport errors. |
| `EmailQueueError` | Queue operation failures such as missing configuration, closed worker, timeout, invalid jobs, delivery exceptions, and Redis failures. |

Note that there is no explicit database bounce event handler wired into these files. Bounce detection would require consuming failure receipts or external SMTP bounce feeds and updating downstream systems.

**Section sources**
- [email/config.rs:50-L110](file://rust/crates/server/src/email/config.rs#L50-L110)
- [email/sender.rs:1-L60](file://rust/crates/server/src/email/sender.rs#L1-L60)
- [email/queue.rs:201-L260](file://rust/crates/server/src/email/queue.rs#L201-L260)

### Dead Letter Handling

Terminal failures are stored under:

- Ordered history: `{prefix}:failed`.
- Failure receipt: `{prefix}:failed:{id}`.
- Metadata table containing per-ID status.

Retries continue while the attempt budget permits. Once all retries are exhausted, the worker invokes the failure path and writes terminal failure data into Redis.

Operational use:

- Consumers can inspect `{prefix}:failed` for recent terminal failures.
- Receipt existence for a job ID indicates that its delivery lifecycle reached a terminal outcome.
- There is no automatic re-enqueueing of dead letters. Operators must manually reconstruct jobs, generate new IDs, and enqueue them if recovery is needed.
- Manual acknowledgment can move a claimed job back into the due queue by invoking `ack_with_connection`.

```mermaid
flowchart TD
    AttemptFail["Delivery attempt fails"] --> RetryLeft{"Retry remaining?"}
    RetryLeft -->|Yes| Reschedule["Delay + reschedule"]
    RetryLeft -->|No| TerminalFail["Mark failed"]
    TerminalFail --> FailedHistory["Update failed history set"]
    TerminalFail --> FailedReceipt["Write failed receipt"]
    FailedReceipt --> Inspection["Operator inspection"]
    Inspection --> ManualFix["Fix payload or configuration"]
    ManualFix --> Reenqueue["Create new job and enqueue"]
```

**Diagram sources**
- [email/worker.rs:201-L260](file://rust/crates/server/src/email/worker.rs#L201-L260)
- [email/queue.rs:490-L540](file://rust/crates/server/src/email/queue.rs#L490-L540)

**Section sources**
- [email/worker.rs:201-L260](file://rust/crates/server/src/email/worker.rs#L201-L260)
- [email/queue.rs:451-L540](file://rust/crates/server/src/email/queue.rs#L451-L540)

### Delivery Status Monitoring and Open/Click Tracking

Status monitoring surfaces through Redis state:

| Signal | Mechanism |
| --- | --- |
| Pending or scheduled jobs | Entries in `{prefix}:due`. |
| Currently held jobs | Entries in `{prefix}:leases`. |
| Completion receipts | `{prefix}:completed:{id}` exists. |
| Failure receipts | `{prefix}:failed:{id}` exists. |
| Recent completions | `{prefix}:completed`, pruned after the configured completed retention period. |
| Recent failures | `{prefix}:failed`, pruned after the configured failed retention period. |

The implementation does not show automatic open or click tracking. There are no embedded link handlers, tracking endpoints, pixel trackers, or webhook callbacks visible in the analyzed files. Any open/click tracking would need to be implemented around URL insertion into templates and a receiver endpoint that emits events to other systems.

Template rendering produces `RenderedEmail` structures with `text` and `html`, but there is no template engine mutation that injects analytics identifiers in the referenced source files.

**Section sources**
- [email/queue.rs:680-L780](file://rust/crates/server/src/email/queue.rs#L680-L780)
- [email/templates.rs:7-L25](file://rust/crates/server/src/email/templates.rs#L7-L25)

### Worker Lifecycle and Shutdown

Installation:

1. Checks that a Tokio runtime exists.
2. Derives an internal delivery configuration from `EmailSendConfig`.
3. Creates a `RedisEmailQueue`.
4. Generates a random worker identity.
5. Spawns the worker loop.
6. Stores the worker handle in a process-global registry.

Worker loop:

1. Acquires an exclusive worker lease.
2. Periodically prunes completed/failure history.
3. Claims a job using an atomic Lua script.
4. If none is available, sleeps briefly and polls again.
5. Renews the lease repeatedly while processing.
6. Records completion or failure.
7. Releases the worker lease during restart or shutdown.
8. Restarts the worker loop if Redis connections fail.

Shutdown:

- Sends a shutdown signal.
- Waits until the spawned worker signals completion.
- Honors a drain timeout.
- Returns success if the worker finished draining within the timeout.

```mermaid
sequenceDiagram
    participant Runtime as "Tokio runtime"
    participant Registry as "Process registry"
    participant Worker as "worker.rs"
    participant Queue as "queue.rs"
    participant Redis as "Redis"
    
    Runtime->>Registry: "install(client, config)"
    Registry->>Worker: "spawn(run)"
    loop Until shutdown
        Worker->>Queue: "acquire_worker_lease"
        Queue->>Redis: "WORKER_LEASE_SCRIPT"
        Redis-->>Queue: "acquired or lost"
        Worker->>Queue: "prune completed/failed"
        Worker->>Queue: "claim_with_connection"
        Queue->>Redis: "CLAIM_SCRIPT"
        Redis-->>Queue: "job or nil"
        Worker->>Worker: "renew lease in background"
        Worker->>Queue: "complete / release / fail"
    end
    Worker->>Queue: "release_worker_lease"
```

**Diagram sources**
- [email/worker.rs:40-L120](file://rust/crates/server/src/email/worker.rs#L40-L120)
- [email/worker.rs:260-L340](file://rust/crates/server/src/email/worker.rs#L260-L340)
- [email/queue.rs:720-L780](file://rust/crates/server/src/email/queue.rs#L720-L780)

**Section sources**
- [email/worker.rs:1-L100](file://rust/crates/server/src/email/worker.rs#L1-L100)
- [email/worker.rs:100-L200](file://rust/crates/server/src/email/worker.rs#L100-L200)
- [email/worker.rs:260-L340](file://rust/crates/server/src/email/worker.rs#L260-L340)

### Redis Data Durability and Retention

Key retention behavior:

| Area | Policy |
| --- | --- |
| Active jobs | Cleared after claim/release/ack or termination. |
| Lease entries | Cleared when the matching token succeeds during release or ack. |
| Completed history | Retained for `EMAIL_QUEUE_COMPLETED_RETENTION_MS`. |
| Failed history | Retained for `EMAIL_QUEUE_FAILED_RETENTION_MS`. |
| Per-ID receipt payloads | Removed once historical counts exceed `EMAIL_QUEUE_RETENTION_COUNT`. |
| Completed receipts | Expired by Redis TTL. |
| Failed receipts | Expired by Redis TTL. |

Pruning is periodic, not continuous:

- The worker prunes approximately every five minutes, checking elapsed time since the last prune.
- If pruning fails, the worker logs a warning and continues.
- The Lua pruning script scans expired ranges and removes related metadata and receipt payloads.

```mermaid
flowchart TD
    TimeCheck["Elapsed ≥ prune interval?"] --> IsYes{"Yes"}
    TimeCheck -->|No| NextLoop["Continue polling"]
    IsYes --> TryPrune["Run PRUNE_SCRIPT"]
    TryPrune --> Result{"Success?"}
    Result -->|Yes| UpdateLast["Record last prune time"]
    Result -->|No| Warn["Log warning"]
    Warn --> NextLoop
    UpdateLast --> NextLoop
```

**Diagram sources**
- [email/worker.rs:120-L180](file://rust/crates/server/src/email/worker.rs#L120-L180)
- [email/queue.rs:560-L620](file://rust/crates/server/src/email/queue.rs#L560-L620)

**Section sources**
- [email/queue.rs:1-L40](file://rust/crates/server/src/email/queue.rs#L1-L40)
- [email/queue.rs:560-L620](file://rust/crates/server/src/email/queue.rs#L560-L620)
- [email/worker.rs:120-L180](file://rust/crates/server/src/email/worker.rs#L120-L180)

## Template Rendering and Output Equivalence Verification

### Rendered Email Content Model

Template rendering in Nudge produces a `RenderedEmail` value containing:

| Field | Type | Meaning |
| --- | --- | --- |
| `html` | `String` | HTML body produced by a template function. |
| `text` | `String` | Plaintext body produced by the same template function. |

HTML values escape dangerous characters using dedicated escaping utilities, while text bodies preserve user input in plain form. Helper functions such as `escape_react`, `capitalize`, and `image_absolute_uri` support consistent template rendering.

The full message sent by the worker goes through `crate::email::service::build_message`, which consumes `RenderedEmail`, a sender configuration, a recipient, and a subject and constructs the final outbound message.

**Section sources**
- [email/templates.rs:7-L25](file://rust/crates/server/src/email/templates.rs#L7-L25)
- [email/templates.rs:100-L130](file://rust/crates/server/src/email/templates.rs#L100-L130)
- [email/templates.rs:1-L120](file://rust/crates/server/src/email/templates.rs#L1-L120)

### Template Rendering Test Harness

`templates.rs` includes a test harness that guarantees upstream template output equivalence at render time. Its components are:

1. **Canonical renderers:** For each supported template variant, a `canonical(key)` function constructs representative inputs and calls the corresponding template renderer.
2. **Golden hashes:** A `golden_hashes()` table records the expected SHA-256 digest of the generated HTML and text for every template variant.
3. **Renderer hash check:** `canonical_renders_match_upstream_sha256` asserts that every canonical renderer still produces the same HTML and text digests as recorded.
4. **Service-layer rendering check:** `assert_template_rendered_by_service` uses `EmailDriver::Logger`, `EmailSendConfig`, and `crate::email::service::build_message` to construct a real message from `RenderedEmail` and then compares the resulting `message.html` and `message.text` against the golden hashes.

#### Covered Template Variants

The parity coverage includes:

| Variant Group | Test Keys Covered | What Is Verified |
| --- | --- | --- |
| Verification | `verification`, `verificationUpdate` | Initial email verification and new-address verification flows render consistently. |
| Password reset | `passwordReset`, `passwordResetNoPassword` | Reset links render with and without password context and different base URLs. |
| Invitations | `invite`, `inviteNameOnly`, `inviteLogoOnly`, `inviteNoLogo` | Invitation content renders correctly with various combinations of workspace name, logo, and recipient details. |
| Password update | `passwordUpdate` | Notification about password changes renders deterministically. |
| Two-factor authentication | `twoFactorBackupUsed`, `twoFactorCodesRegen`, `twoFactorRecoveryIssued`, `twoFactorRemoved`, `twoFactorReset` | Backup-code usage, regeneration, recovery, removal, and reset workflows render deterministically. |
| Server administration | `serverAdmin` | Access-change notifications render correctly. |
| Approved domain | `approvedDomain`, `approvedDomainFull`, `approvedDomainLogoOnly`, `approvedDomainEmpty` | Domain validation messages render with optional organization and logo metadata. |
| Suspension notifications | `warnSuspended`, `cleanSuspended` | Workspace suspension warnings and clean-up notices render deterministically. |
| Billing subscription renewing | `billingRenewing`, `billingRenewingHello` | Subscription renewal notices render with or without a user name. |
| Billing trial converting | `billingConvertingMonth`, `billingConvertingYear` | Trial conversion notices render consistently for month and year cadences. |
| Billing trial ending | `billingEnding` | Trial-ending notices render deterministically. |

```mermaid
flowchart TD
    Canonical["canonical(key) produces RenderedEmail"] --> BuildMessage["service::build_message(config, recipient, subject, rendered)"]
    BuildMessage --> Message["Final message.html and message.text"]
    Golden["golden_hashes() SHA-256 expectations"] --> AssertHtml["Assert message.html SHA-256"]
    Golden --> AssertText["Assert message.text SHA-256"]
    Message --> AssertHtml
    Message --> AssertText
```

**Diagram sources**
- [email/templates.rs:1576-L1630](file://rust/crates/server/src/email/templates.rs#L1576-L1630)
- [email/templates.rs:1755-L1880](file://rust/crates/server/src/email/templates.rs#L1755-L1880)
- [email/templates.rs:1950-L2000](file://rust/crates/server/src/email/templates.rs#L1950-L2000)

**Section sources**
- [email/templates.rs:1576-L1957](file://rust/crates/server/src/email/templates.rs#L1576-L1957)

### Why the Test Harness Matters

The harness closes a gap between static template output and the actual message shape produced by `service::build_message`. Without it, a change could:

- Modify a template string without failing existing callers.
- Alter headers, wrapping, MIME layout, or encoding behavior inside the service layer.
- Introduce subtle differences between the expected email and what operators actually receive.
- Break visual or text parity without triggering a test failure.

By asserting SHA-256 hashes, changes to either the template output or the service-layer message construction become intentional and auditable regression targets.

**Section sources**
- [email/templates.rs:1950-L2000](file://rust/crates/server/src/email/templates.rs#L1950-L2000)

### Dynamic Values and Safety Properties

Beyond golden-hash rendering, the tests also verify safety properties that affect queue payloads:

| Property | Evidence |
| --- | --- |
| HTML dynamic values are escaped | Invite HTML escapes `<b>Q&</b>` and query-string ampersands. |
| Plaintext preserves raw content | Plaintext keeps `<b>Q&</b>` unescaped. |
| Capitalization matches upstream semantics | Tested for empty strings, normal words, and Unicode capitalization. |
| Image absolute-URL resolution is deterministic | Relative, absolute, protocol-relative, data, and HTTPS image URLs are tested. |
| Suspension messaging clamps negative gaps | Negative days become zero-day wording. |
| Server-admin wording switches correctly | Admin panel access and impersonation labels switch according to boolean flags. |
| Approved-domain fallback logo applies | Missing logo falls back to the documented default workspace logo URL. |

These properties are important for queue processing because malformed or unsafe HTML in a queued payload can affect message rendering, spam filtering, client-side interpretation, and downstream observability.

**Section sources**
- [email/templates.rs:2000-L2178](file://rust/crates/server/src/email/templates.rs#L2000-L2178)

## Integration with the Event System

Nudge’s mutation pipeline emits record events through a central `EventStreamRegistry`. While email queue processing uses Redis for durable delivery, record events are emitted to three consumer groups:

| Consumer | Path | Permission/Masking Behavior |
| --- | --- | --- |
| Webhook dispatcher | `publish_record_batch` → `webhook::service::spawn_record_event_batch` | Shares the masked event properties constructed for subscriptions. |
| Workflow dispatcher | `publish_record_batch` → `workflow::dispatcher::spawn_record_event_batch` | Shares the masked event properties constructed for subscriptions. |
| SSE subscriber stream | `EventStreamRegistry` per-workspace channel | Uses per-subscriber `RecordEventMask` derived from its `RoleRecordsPermissions`. |

### Per-Subscriber `RecordEventMask`

Each registered SSE stream carries a `RecordEventMask` populated from the subscriber’s `RoleRecordsPermissions`. The mask encodes two concerns:

1. **Unreadable fields:** Object-level `unreadable_fields` are converted from metadata field IDs into an unreadable-field index keyed by object metadata ID. Those field names are excluded from event property snapshots before delivery.
2. **Record read access:** The mask stores whether the subscriber has `All`, `Denied`, or `Rules(Vec<RowLevelRecordsPermissions>)` access to each object.

For an SSE stream, `RecordReadAccess::All` means the object itself is readable, while `Rules(...)` enables row-level evaluation of the incoming event properties using `row_level_rule_filter`. An object omitted from the permission set is treated as unreadable for that object’s metadata ID.

```mermaid
flowchart TD
    Subscribe["Register SSE stream"] --> Permissions["From RoleRecordsPermissions"]
    Permissions --> Mask["RecordEventMask"]
    Mask --> Unreadable["Unreadable field indices"]
    Mask --> Access["Per-object ReadAccess<br/>All / Denied / Rules"]
    Mutate["Mutation emits RecordBroadcastEvents"] --> Filter{"Object in subscription permissions?"}
    Filter -->|No| Drop["Drop object-level event"]
    Filter -->|Yes| Row["Apply row-level rule filter"]
    Row --> Pass{"Matches any rule?"}
    Pass -->|No| Drop
    Pass -->|Yes| HideFields["Hide unreadable fields"]
    HideFields --> MatchQuery["Match subscribed RecordOperationSignature"]
    MatchQuery -->|Yes| Emit["Emit batched record event"]
    MatchQuery -->|No| Skip["Skip for this query"]
```

**Diagram sources**
- [events/record.rs:252-L420](file://rust/crates/server/src/events/record.rs#L252-L420)
- [events/registry.rs:390-L520](file://rust/crates/server/src/events/registry.rs#L390-L520)

### Field-Level Masking

The masking implementation operates on the `before`, `after`, `diff`, and `updatedFields` portions of an event:

- Hidden fields are removed from `before` and `after` object snapshots.
- Hidden field names are filtered out of `updatedFields`.
- If all updated field names are hidden, the entire `updatedFields` value is suppressed so the consumer does not see an empty list that could imply “no fields changed.”
- Non-property fields such as `action`, `objectNameSingular`, `recordId`, `userId`, and `workspaceMemberId` remain intact.

This is important for compliance and security: an SSE subscriber receives enough structural information about what changed, but it never learns field values that belong to another role’s restriction boundary.

**Section sources**
- [events/record.rs:420-L525](file://rust/crates/server/src/events/record.rs#L420-L525)

### Unknown Objects Are Rejected Before Query Matching

During SSE delivery, the registry filters events first by the per-subscriber `RecordEventMask`, then by subscribed `RecordOperationSignature` patterns. An object that does not appear in the stream’s permission set is rejected as unreadable and never passes through to query matching. In practice, this means record events for objects outside a subscription’s granted object scope are silently dropped before being included in the SSE payload.

This differs from the broader queue system, where jobs can survive terminal failure until explicitly handled; record event consumers instead observe nothing for inaccessible objects.

### Batched Record Events and Upserted Records

Record events are no longer delivered as one payload per record in the SSE path. Instead, events grouped by object are built into `RecordEvent` structs and collected into a vector, then encoded as a single payload through `payload::record_event_batch_payload`. Each event in the resulting array contains:

- An inner `objectRecordEvent` with action, object name, record ID, actor IDs, and masked properties.
- A `queryIds` array listing query signatures that matched that record.

A convenience constructor wraps a single `RecordEvent` through `record_event_payload`, preserving backward-compatible semantics for callers that emit exactly one event at a time.

The `event_stream_id` is attached at the top level of the payload along with arrays for object record events, metadata events, and queue job events. Empty arrays are returned when a group has no events.

A deliberate exception applies to the `upserted` action: a test confirms that `upserted` does not match standard record-operation signatures. As a result, `upserted` records reach neither subscribed record queries nor the SSE stream’s filtered batch. Consumers relying on query-based filtering should treat `upserted` as not delivered through this path.

```mermaid
flowchart TD
    Events["Vec<RecordBroadcastEvent>"] --> Allowed["Filter by RecordEventMask"]
    Allowed --> Masked["mask_event_properties for unreadable fields"]
    Masked --> Queries["Match RecordOperationSignature"]
    Queries --> Collect["Collect matching RecordEvent structs"]
    Collect --> Batch["record_event_batch_payload"]
    Batch --> StreamChannel["sse mpsc::UnboundedSender"]
```

**Diagram sources**
- [events/registry.rs:390-L520](file://rust/crates/server/src/events/registry.rs#L390-L520)
- [events/payload.rs:130-L165](file://rust/crates/server/src/events/payload.rs#L130-L165)

**Section sources**
- [events/payload.rs:120-L200](file://rust/crates/server/src/events/payload.rs#L120-L200)
- [events/record.rs:252-L525](file://rust/crates/server/src/events/record.rs#L252-L525)
- [events/record.rs:1160-L1175](file://rust/crates/server/src/events/record.rs#L1160-L1175)
- [events/registry.rs:31-L55](file://rust/crates/server/src/events/registry.rs#L31-L55)
- [events/registry.rs:390-L520](file://rust/crates/server/src/events/registry.rs#L390-L520)

### Operational Consequences

When integrating queue-style processing or monitoring with the event system:

- Do not assume every mutation produces an SSE record event for every subscriber. Row-level rules and unreadable-field restrictions can reduce or eliminate delivery.
- Do not derive full audit data from event payloads alone; sensitive fields may be intentionally absent even though the event was delivered.
- Treat empty `objectRecordEventsWithQueryIds` arrays as legitimate results of permission filtering, not necessarily as empty events.
- Use webhook or workflow dispatchers for side effects rather than assuming a local queue will always observe every mutation.
- For audit-grade durability, persist terminal delivery outcomes externally; the event registry itself is in-process and relies on Redis/SSE/webhook/workflow sinks rather than persistent queue receipts.

**Section sources**
- [events/record.rs:525-L615](file://rust/crates/server/src/events/record.rs#L525-L615)
- [events/registry.rs:390-L520](file://rust/crates/server/src/events/registry.rs#L390-L520)
- [events/payload.rs:1-L120](file://rust/crates/server/src/events/payload.rs#L1-L120)

## Dependency Analysis

```mermaid
graph LR
    Config["config.rs"] --> Service["service.rs"]
    Config --> Sender["sender.rs"]
    Templates["templates.rs"] --> Service["service.rs"]
    Templates --> Queue["queue.rs"]
    Queue --> Worker["worker.rs"]
    Sender --> Worker["worker.rs"]
    Worker --> Queue["queue.rs"]
    Queue --> Redis["External Redis"]
    Sender --> Smtp["SMTP driver"]
    Payload["events/payload.rs"] --> Registry["events/registry.rs"]
    Record["events/record.rs"] --> Registry["events/registry.rs"]
    Registry --> Webhook["webhook::service"]
    Registry --> Workflow["workflow::dispatcher"]
```

**Diagram sources**
- [email/mod.rs:1-L11](file://rust/crates/server/src/email/mod.rs#L1-L11)
- [email/service.rs:1-L60](file://rust/crates/server/src/email/service.rs#L1-L60)
- [email/worker.rs:1-L40](file://rust/crates/server/src/email/worker.rs#L1-L40)
- [email/queue.rs:1-L40](file://rust/crates/server/src/email/queue.rs#L1-L40)
- [email/sender.rs:1-L20](file://rust/crates/server/src/email/sender.rs#L1-L20)
- [events/registry.rs:1-L40](file://rust/crates/server/src/events/registry.rs#L1-L40)

Coupling highlights:

- `service.rs` depends on configuration, the worker registry, the queue API, sender functions, and the `RenderedEmail` model used to build outbound messages.
- `worker.rs` depends on queue primitives and the low-level sender dispatch function.
- `queue.rs` defines durable data contracts consumed by the worker and the service’s receipt polling.
- `sender.rs` isolates transport concerns and retry behavior from Redis persistence.
- `config.rs` is a leaf dependency providing configuration and SMTP validation.
- `templates.rs` is primarily consumed for content modeling and serves as the boundary for verified template output before service-layer message construction.
- The event payload and record-mask modules provide immutable shapes consumed by the event registry, which then fans events into webhooks, workflows, and SSE channels.

Potential risks:

- The process-global worker install introduces singletons and makes installation order important.
- Redis Lua scripts centralize critical state transitions; changes there are sensitive even though the surrounding API remains consistent.
- The fallback paths allow direct background sending when queues are unavailable, which reduces availability of queuing but increases risk of bypassing queue observability.
- Golden-hash tests couple published email output to concrete SHA-256 values; any formatting, localization, timestamp, or whitespace change requires explicit updates to those expectations.
- Event delivery can omit sensitive fields or drop whole records based on authorization; consumers must not infer full record visibility from the presence or absence of an event.

**Section sources**
- [email/service.rs:1-L100](file://rust/crates/server/src/email/service.rs#L1-L100)
- [email/worker.rs:1-L80](file://rust/crates/server/src/email/worker.rs#L1-L80)
- [email/queue.rs:201-L260](file://rust/crates/server/src/email/queue.rs#L201-L260)
- [email/sender.rs:1-L60](file://rust/crates/server/src/email/sender.rs#L1-L60)
- [events/registry.rs:350-L520](file://rust/crates/server/src/events/registry.rs#L350-L520)

## Performance Considerations

### Throughput and Concurrency

- Queue concurrency is fixed at `EMAIL_QUEUE_CONCURRENCY = 1`.
- SMTP transport is asynchronous, but the worker processes one claim at a time.
- Increasing throughput horizontally requires multiple Redis queue partitions; the current single namespace serializes ownership via the worker lease.

Optimization opportunities:

- Introduce a configurable concurrency parameter per queue partition.
- Separate urgent versus normal priority queues backed by different due sets or namespaces.
- Use multiple worker namespaces when scaling out.

### Latency

- Worker poll interval is `250 ms`.
- Claim retries wait for job due time, enabling controlled backoff for transient failures.
- Lease renewals occur every `10 seconds`.
- Worker restart and reconnect backoff is `1 second`.
- Pruning runs every `300 seconds`.

Tuning guidance:

- Decreasing poll interval reduces latency but increases Redis command load.
- Reducing lease lifetime improves responsiveness after crash but increases renewal traffic.
- Extending retention windows increases Redis memory usage.

### Memory and Storage

- Completed and failed history is bounded by both time TTLs and maximum retained receipt count.
- Receipt payloads are removed beyond the retention limit.
- Job payloads are kept only while active or during the small completion/failure observation periods.
- Template rendering itself operates in-process and produces owned HTML/text strings; parity tests exercise these renderers frequently but do not introduce network or Redis overhead.

[No sources needed since this section aggregates previously cited behavior rather than analyzing new code sections]

## Troubleshooting Guide

### No Emails Are Delivered

Symptoms:

- Application reports successful enqueues, but downstream SMTP servers receive no mail.
- Completion receipts exist, but no actual outbound mail is observed.
- Logs point to SMTP configuration problems.

Likely causes:

- `EMAIL_DRIVER` is set to `SMTP` but required host or port is missing.
- SMTP authentication credentials are missing or incorrect.
- TLS configuration forces insecure transport unexpectedly.
- No Redis worker is installed, and the application is relying solely on queue delivery.

Actions:

1. Confirm `EMAIL_DRIVER=SMTP`.
2. Ensure `EMAIL_SMTP_HOST` and `EMAIL_SMTP_PORT` are present.
3. Set `EMAIL_SMTP_USER` and `EMAIL_SMTP_PASSWORD` if required by the SMTP server.
4. Verify whether `EMAIL_SMTP_NO_TLS=true` is intentionally disabling TLS.
5. Confirm that the worker was installed by checking process-global worker state.
6. Inspect failed receipts and recent failure history.

**Section sources**
- [email/config.rs:1-L120](file://rust/crates/server/src/email/config.rs#L1-L120)
- [email/service.rs:1-L100](file://rust/crates/server/src/email/service.rs#L1-L100)
- [email/worker.rs:1-L60](file://rust/crates/server/src/email/worker.rs#L1-L60)

### Jobs Never Leave Redis

Symptoms:

- Redis shows pending jobs in the due set.
- No completion or failure receipt exists.
- Logs mention queue connection or worker lease problems.

Likely causes:

- Redis is unreachable.
- The worker process crashed without releasing its worker lease.
- Another worker owns the lease; this one cannot acquire ownership.
- Job payloads are malformed and rejected during claim.

Actions:

1. Restore Redis connectivity.
2. Restart worker processes so they can reacquire the lease.
3. Inspect `{prefix}:leases` and `{prefix}:worker` to determine outstanding ownership.
4. For known-stale jobs, use manual acknowledge semantics to reschedule them.
5. Check Redis audit trails for the Lua scripts used in enqueue, claim, renew, release, complete, and fail.

**Section sources**
- [email/queue.rs:1-L160](file://rust/crates/server/src/email/queue.rs#L1-L160)
- [email/worker.rs:80-L140](file://rust/crates/server/src/email/worker.rs#L80-L140)
- [email/queue.rs:720-L780](file://rust/crates/server/src/email/queue.rs#L720-L780)

### Duplicate Emails Appear

Symptoms:

- Recipients receive the same email more than once.
- Same job ID appears multiple times in Redis.

Likely causes:

- Caller provided a non-idempotent input but did not pass a deduplicate key.
- Application retried enqueue without supplying a stable dedupe key.
- Manual reenqueue created a fresh job ID.

Actions:

1. Supply a stable dedupe key through the stable job ID generator when business semantics require idempotence.
2. Avoid calling enqueue redundantly from callers.
3. Inspect completed and failed receipts before reinjecting failed messages.

**Section sources**
- [email/queue.rs:361-L430](file://rust/crates/server/src/email/queue.rs#L361-L430)
- [email/queue.rs:431-L500](file://rust/crates/server/src/email/queue.rs#L431-L500)

### Template Rendering Parity Tests Fail

Symptoms:

- Tests report that one or more template variants produced unexpected HTML or text hashes.
- The failure identifies specific template keys, such as `invitation`, `twoFactorBackupUsed`, or `billingRenewing`.
- Visual or textual differences appear in email clients after deployment.

Likely causes:

- A template string, localized label, date format, fallback logo, or escaping helper changed.
- `RenderedEmail` construction changed in a way that propagates through `service::build_message`.
- A service-layer message builder changed headers, line endings, or message layout.
- The developer intended to change output but forgot to update the corresponding golden hashes.

Actions:

1. Identify the failing template key reported by the test.
2. Review the corresponding renderer called by `canonical(key)`.
3. Confirm whether the change is intentional.
4. If intentional, update the expected HTML and text SHA-256 hashes in `golden_hashes()`.
5. Run the suite to verify that both `canonical_renders_match_upstream_sha256` and the relevant `*_is_rendered_by_email_service` test pass.

**Section sources**
- [email/templates.rs:1576-L1957](file://rust/crates/server/src/email/templates.rs#L1576-L1957)

### Event Subscriptions Receive No Record Events

Symptoms:

- Mutations are performed and logged, but an SSE subscriber sees no record event.
- The same mutation is visible in admin tools but not delivered through the client’s event stream.
- Query metadata exists, but the `objectRecordEventsWithQueryIds` array is empty.

Likely causes:

- The event’s object is missing from the subscriber’s `RoleRecordsPermissions`.
- Row-level filter rules do not match the mutated record.
- All updated field names belong to the reader’s unreadable-field set, suppressing `updatedFields` entirely.
- The mutation’s action is `upserted`, which does not match ordinary record-query signatures.

Actions:

1. Inspect the subscriber’s `RoleRecordsPermissions` for the target object.
2. Compare the mutation action, object name, record ID, and properties against the query signature.
3. Treat unreadable-field masking as correct security behavior; do not expect full property values.
4. Do not rely on `upserted` to propagate through record-query matching; investigate the intended consumer for creation/merge/reconcile semantics.

**Section sources**
- [events/record.rs:525-L615](file://rust/crates/server/src/events/record.rs#L525-L615)
- [events/record.rs:1160-L1175](file://rust/crates/server/src/events/record.rs#L1160-L1175)
- [events/registry.rs:390-L520](file://rust/crates/server/src/events/registry.rs#L390-L520)

### Performance Tuning Checklist

| Area | Parameter or Behavior | Recommendation |
| --- | --- | --- |
| Concurrency | Fixed at `1` per queue namespace. | Use multiple queue namespaces if parallelism is required. |
| Polling interval | Every `250 ms` when idle. | Do not reduce excessively without capacity planning. |
| Lease duration | `30,000 ms`. | Increase for very slow SMTP responses; decrease for tighter failover. |
| Lease renewal interval | `10 s`. | Align with expected maximum request latency. |
| Worker restart delay | `1 s`. | Tune only if Redis flapping causes excessive restart loops. |
| Prune interval | `300 s`. | Reduce if Redis memory grows quickly under high churn. |
| Retention limits | Completed and failed time windows plus maximum receipt count. | Review against compliance and incident investigation needs. |
| Template output stability | Golden SHA-256 hashes. | Treat parity test failures as deliberate regressions requiring explicit review. |
| Event masking | Per-subscriber unreadable fields and row-level rules. | Investigate permission definitions before assuming missing events are bugs. |
| Batch delivery | One SSE payload per filtered object with multiple `RecordEvent`s. | Monitor downstream receivers for serialization costs of large event batches. |

**Section sources**
- [email/queue.rs:1-L40](file://rust/crates/server/src/email/queue.rs#L1-L40)
- [email/worker.rs:120-L180](file://rust/crates/server/src/email/worker.rs#L120-L180)
- [email/templates.rs:1755-L1957](file://rust/crates/server/src/email/templates.rs#L1755-L1957)
- [events/registry.rs:390-L520](file://rust/crates/server/src/events/registry.rs#L390-L520)
- [events/payload.rs:130-L165](file://rust/crates/server/src/events/payload.rs#L130-L165)

## Conclusion

Nudge’s email queue combines durability, retries, and limited visibility through Redis, while its template layer provides a narrow, verifiable contract for rendered email output. Its strongest properties are idempotent enqueueing, atomic lease management, bounded completion and failure histories, explicit retry budgets, and parity tests asserting SHA-256 stability of HTML and text output across template renderers and the service-layer message builder. Its current limitations include single-concurrency delivery, absence of automatic bounce or open/click tracking, and a conservative scaling model that favors simplicity and safety over high throughput.

The event integration complements this by emitting record mutations through a centralized registry that applies strong per-subscriber authorization: unreadable fields are masked, entire records are dropped when an object is absent from permissions, row-level filters govern record inclusion, and upserted events do not match ordinary record-query signatures. Record events are batched per filtered object and encoded through `record_event_batch_payload`, while webhook and workflow consumers share the same masked event preparation.

For production:

- Install and monitor the email worker process and Redis.
- Treat Redis as the authoritative delivery ledger for transactional email.
- Use stable job IDs for idempotent workflows.
- Investigate failed receipts before reinjection.
- Plan email queue scaling around queue partitioning rather than running competing workers on the same prefix.
- Monitor event subscription health separately from email queue health.
- Treat unreadable-field masking and object-access filtering as security-correct behavior.
- Extend monitoring to observe queue depth, attempt counts, completion/failure ratios, SMTP connection health, SSE delivery rates, webhook dispatch results, and workflow worker throughput.
- Treat email template golden-hash failures as actionable regression signals; validate whether the change belongs in the template, the renderer inputs, or the service message constructor before updating the expected digests.