# Automation & Integrations

<cite>
**Referenced Files in This Document**
- [webhook service.rs](file://rust/crates/server/src/webhook/service.rs)
- [webhook signature.rs](file://rust/crates/server/src/webhook/signature.rs)
- [webhook queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [webhook dispatch.rs](file://rust/crates/server/src/webhook/dispatch.rs)
- [webhook matching.rs](file://rust/crates/server/src/webhook/matching.rs)
- [webhook payload.rs](file://rust/crates/server/src/webhook/payload.rs)
- [email config.rs](file://rust/crates/server/src/email/config.rs)
- [email queue.rs](file://rust/crates/server/src/email/queue.rs)
- [file mod.rs](file://rust/crates/server/src/file/mod.rs)
- [file storage.rs](file://rust/crates/server/src/file/storage.rs)
- [file drivers local.rs](file://rust/crates/server/src/file/drivers/local.rs)
- [secure_http client.rs](file://rust/crates/server/src/secure_http/client.rs)
- [secure_http ip_range.rs](file://rust/crates/server/src/secure_http/ip_range.rs)
- [secure_http policy.rs](file://rust/crates/server/src/secure_http/policy.rs)
- [workflow module.rs](file://rust/crates/server/src/workflow/mod.rs)
- [workflow trigger.rs](file://rust/crates/server/src/workflow/trigger.rs)
- [workflow dispatcher.rs](file://rust/crates/server/src/workflow/dispatcher.rs)
- [workflow queue.rs](file://rust/crates/server/src/workflow/queue.rs)
- [workflow repository.rs](file://rust/crates/server/src/workflow/repository.rs)
- [workflow condition_service.rs](file://rust/crates/server/src/workflow/condition_service.rs)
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
This document explains Nudge’s automation and integration capabilities with a focus on:

- Webhook delivery triggered by record and metadata events
- Workflow trigger pipeline driven by database events, including trigger matching, condition evaluation, durable queuing, and dispatcher coordination
- Email delivery using SMTP with template rendering and queue processing
- File storage abstraction supporting local filesystem and S3 backends with upload workflows and security controls
- Secure outbound HTTP client for webhook calls with IP range restrictions and TLS-related configuration
- Integration patterns for external services, including authentication headers, retry behavior, rate limiting, and error handling

The goal is to help operators configure reliable integrations and implement safe custom backends without exposing secrets or unintended network paths.

## Project Structure
The automation surface lives primarily under the server crate:

| Area | Responsibility | Key Files |
|---|---|---|
| Webhooks | Event matching, payload preparation, Redis queueing, delivery, signing, rate limiting | `webhook/{service,dispatch,matching,payload,queue,signature,sender,rate_limit}.rs` |
| Workflow Triggers | Record-event dispatching, trigger matching, expression/condition evaluation, durable queue, dispatcher, repository access | `workflow/{mod,trigger,dispatcher,queue,repository,condition_service}.rs` |
| Email | Driver selection, SMTP transport, queue processing, template context | `email/{config,queue,smtp,sender,service,templates,worker}.rs` |
| Files | Storage abstraction, secure download URLs, local and S3 driver implementations | `file/{mod,storage,drivers/local.rs,drivers/s3.rs,upload,folder,sanitizer,mime,validation}.rs` |
| Secure HTTP | Outbound request safety, IP range enforcement, per-call policy | `secure_http/{client,ip_range,policy,resolver,error}.rs` |

```mermaid
graph TB
  subgraph "Webhook System"
    WH_M["Event Matching<br/>matching.rs"]
    WH_P["Payload Preparation<br/>dispatch.rs / payload.rs"]
    WH_S["Signature & Headers<br/>signature.rs"]
    WH_Q["Redis Queue<br/>queue.rs"]
    WH_D["Delivery Client<br/>sender.rs"]
  end

  subgraph "Workflow Trigger Pipeline"
    WF_T["Trigger Model<br/>trigger.rs"]
    WF_Dp["Dispatcher<br/>dispatcher.rs"]
    WF_Q["Run Queue<br/>queue.rs"]
    WF_Repo["Repository Access<br/>repository.rs"]
    WF_Cond["Condition Evaluation<br/>condition_service.rs"]
  end

  subgraph "Email System"
    EM_C["SMTP Config<br/>config.rs"]
    EM_Q["Redis Queue<br/>queue.rs"]
    EM_W["Worker & Sender<br/>worker.rs / sender.rs / smtp.rs"]
  end

  subgraph "File System"
    FI_A["Abstraction<br/>storage.rs"]
    FI_L["Local Driver<br/>drivers/local.rs"]
    FI_S["S3 Driver<br/>drivers/s3.rs"]
    FI_URL["Signed URL Download<br/>mod.rs"]
  end

  subgraph "Secure Outbound HTTP"
    SEC_H["HTTP Client Wrapper<br/>client.rs"]
    SEC_I["IP Range Policy<br/>ip_range.rs / policy.rs"]
  end

  WH_M --> WH_P --> WH_Q --> WH_D
  WH_S --> WH_D
  WF_T --> WF_Dp --> WF_Repo --> WF_Q
  WF_Dp --> WF_Cond
  EM_C --> EM_Q --> EM_W
  FI_A --> FI_L
  FI_A --> FI_S
  FI_URL --> FI_A
  WH_D --> SEC_H
  SEC_H --> SEC_I
```

**Diagram sources**
- [webhook service.rs:1-12](file://rust/crates/server/src/webhook/service.rs#L1-L12)
- [workflow module.rs:1-13](file://rust/crates/server/src/workflow/mod.rs#L1-L13)
- [workflow dispatcher.rs:250-266](file://rust/crates/server/src/workflow/dispatcher.rs#L250-L266)
- [webhook signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [email config.rs:1-409](file://rust/crates/server/src/email/config.rs#L1-L409)
- [file mod.rs:1-120](file://rust/crates/server/src/file/mod.rs#L1-L120)
- [secure_http client.rs:1-80](file://rust/crates/server/src/secure_http/client.rs#L1-L80)

**Section sources**
- [workflow module.rs:1-13](file://rust/crates/server/src/workflow/mod.rs#L1-L13)
- [webhook service.rs:1-12](file://rust/crates/server/src/webhook/service.rs#L1-L12)
- [email config.rs:1-80](file://rust/crates/server/src/email/config.rs#L1-L80)
- [file mod.rs:1-120](file://rust/crates/server/src/file/mod.rs#L1-L120)
- [secure_http client.rs:1-80](file://rust/crates/server/src/secure_http/client.rs#L1-L80)

## Core Components
Nudge exposes five major automation and integration subsystems:

| Subsystem | What It Does | Reliability Controls |
|---|---|---|
| Webhooks | Matches workspace webhooks to incoming event batches, prepares payloads, signs requests, queues delivery, retries failures, and records outcomes | Redis queue with lease-based job claiming, attempt counting, exponential-capable retry delays, response property logging |
| Workflow Triggers | Converts record/database events into structured workflow run jobs through event name parsing, trigger matching, optional filter/condition evaluation, and a Redis-backed execution queue | Redis-run queue with uniqueness, lease expiration, attempt tracking, capped retries, stale-run recovery, and database persistence for runs and trigger definitions |
| Email | Selects logger or SMTP delivery, constructs SMTP transports from environment configuration, and processes queued messages | Redis queue with leases, renewal, completion/failure lists, retention bounds, concurrency control |
| Files | Abstracts persistent storage behind a driver interface; supports local filesystem and S3; issues time-bound signed download tokens | Path validation, scope checks, optional presigned URLs, MIME/type hints, secure read boundaries |
| Secure HTTP | Provides an outbound HTTP client wrapper used by integration points such as webhook delivery | Enforce allowed IP ranges, reject unsafe connections, apply per-request security policies |

**Section sources**
- [webhook queue.rs:1-40](file://rust/crates/server/src/webhook/queue.rs#L1-L40)
- [workflow trigger.rs:1-200](file://rust/crates/server/src/workflow/trigger.rs#L1-L200)
- [workflow dispatcher.rs:120-170](file://rust/crates/server/src/workflow/dispatcher.rs#L120-L170)
- [workflow queue.rs:1-200](file://rust/crates/server/src/workflow/queue.rs#L1-L200)
- [email queue.rs:1-60](file://rust/crates/server/src/email/queue.rs#L1-L60)
- [file storage.rs:1-40](file://rust/crates/server/src/file/storage.rs#L1-L40)
- [secure_http client.rs:1-80](file://rust/crates/server/src/secure_http/client.rs#L1-L80)

## Architecture Overview
The automation flow can be viewed as layered:

- Event producers (record mutation handlers, metadata builders) emit batched events.
- The webhook layer consumes those events, resolves active workspace subscriptions, builds delivery jobs, signs payloads, enqueues them in Redis, and dispatches them asynchronously.
- The workflow trigger pipeline receives record/event batches, loads active workflow triggers for the workspace, computes matching event names, evaluates step filters and optional trigger conditions, creates durable workflow runs, and enqueues workflow execution jobs.
- Email callers enqueue deliverable mail messages; dedicated workers claim jobs, render templates, select SMTP configuration, and send messages.
- File operations route through the file abstraction, which delegates to either the local filesystem driver or the S3 driver, while download endpoints use short-lived JWT-signed URLs.
- Outbound integrations go through the secure HTTP client, which validates network targets before issuing actual network requests.

```mermaid
sequenceDiagram
  participant Producer as "Event Producer"
  participant WebhookSvc as "WebhookService"
  participant Match as "Webhook Matching"
  participant Sig as "Webhook Signature"
  participant WfDisp as "Workflow Trigger Dispatcher"
  participant Repo as "Workflow Repository"
  participant WfQ as "Workflow Run Queue"
  participant WHQueue as "Webhook Delivery Queue"
  participant WHWorker as "Webhook Dispatch Worker"
  participant HTTP as "Secure HTTP Client"
  participant Target as "External Endpoint"

  Producer->>WebhookSvc: "Record or metadata event batch"
  WebhookSvc->>Match: "Find matching webhook subscriptions"
  Match-->>WebhookSvc: "Subscriptions"
  WebhookSvc->>Sig: "Generate timestamp, nonce, signature"
  Sig-->>WebhookSvc: "Headers"
  WebhookSvc->>WHQueue: "Enqueue webhook delivery"
  Producer->>WfDisp: "Spawn record event batch"
  WfDisp->>Repo: "Load active workflow triggers"
  Repo-->>WfDisp: "Database event triggers"
  WfDisp->>WfDisp: "Evaluate filters and conditions"
  WfDisp->>WfQ: "Create workflow run and enqueue"
  WHWorker->>WHQueue: "Claim webhook job"
  WHWorker->>HTTP: "Send webhook request"
  HTTP->>Target: "Outbound call with security checks"
  Target-->>HTTP: "Response"
  HTTP-->>WHWorker: "Outcome"
  WHWorker->>WHQueue: "Finish or retry"
```

**Diagram sources**
- [webhook service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)
- [webhook signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [workflow dispatcher.rs:667-750](file://rust/crates/server/src/workflow/dispatcher.rs#L667-L750)
- [workflow repository.rs:1-200](file://rust/crates/server/src/workflow/repository.rs#L1-L200)
- [workflow queue.rs:1-200](file://rust/crates/server/src/workflow/queue.rs#L1-L200)
- [secure_http client.rs:1-80](file://rust/crates/server/src/secure_http/client.rs#L1-L80)

## Detailed Component Analysis

### Webhook System
The webhook system provides durable, signed delivery of Nudge events to external endpoints.

#### How Webhooks Are Triggered
- Event batches are accepted at the webhook service layer.
- Active workspace webhooks are loaded from the database and matched by operation name.
- Record or metadata event batches are transformed into discrete webhook delivery requests.

```mermaid
flowchart TD
  Start(["Incoming Event Batch"]) --> Load["Load Workspace Webhooks"]
  Load --> Match{"Matching Subscriptions?"}
  Match -->|No| Skip["Skip No Delivery"]
  Match -->|Yes| Build["Build Delivery Requests"]
  Build --> Sign["Add Signed Headers"]
  Sign --> Enqueue["Enqueue in Redis"]
  Enqueue --> Dispatch["Dispatch Workers Claim Jobs"]
  Dispatch --> Send["Send via Secure HTTP Client"]
  Send --> Outcome{"Success?"}
  Outcome -->|Yes| Finish["Mark Completed"]
  Outcome -->|Retryable| Retry["Schedule Retry"]
  Outcome -->|Fatal| Fail["Discard or Log Failure"]
```

**Diagram sources**
- [webhook service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)
- [webhook matching.rs:1-200](file://rust/crates/server/src/webhook/matching.rs#L1-L200)
- [webhook signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [webhook queue.rs:1-120](file://rust/crates/server/src/webhook/queue.rs#L1-L120)

#### Payload Format and Security Headers
Each webhook delivery request carries structured data suitable for the matched event type. Before sending, the signature module generates additional security headers:

| Header | Purpose | Value Generation |
|---|---|---|
| `X-Twenty-Webhook-Timestamp` | Indicates when the request was signed | Milliseconds since epoch generated at send time |
| `X-Twenty-Webhook-Nonce` | Prevents replay attacks | Randomly generated hexadecimal nonce |
| `X-Twenty-Webhook-Signature` | HMAC-based integrity verification | HMAC-SHA256 computed over timestamp and JSON payload, using the workspace webhook secret |
| `X-Twenty-Webhook-Delivery-Id` | Unique identifier for one delivery attempt | Assigned per queued delivery |

Recipients should:
1. Validate the delivery ID matches their expected workflow.
2. Compare the timestamp against an acceptable freshness window.
3. Recompute the HMAC signature using the stored webhook secret.
4. Reject the request if the signature does not match.

#### Queue Processing and Retry Logic
Webhook deliveries use Redis as a durable work queue:

- Jobs are unique per delivery ID to avoid duplicate dispatch.
- Workers claim jobs by score-based scheduling, storing a lease token and expiry.
- On failure, jobs may be retried up to a configured maximum number of attempts.
- Successful deliveries remove pending state and retain outcome metrics.
- Lease renewals prevent lost work if workers restart or become slow.

Key reliability constants include queue polling intervals, lease durations, receipt TTL, maximum attempts, initial retry delay, and capped retry delay values.

```mermaid
stateDiagram-v2
  [*] --> Pending : "Enqueued"
  Pending --> Active : "Claimed by worker"
  Active --> Completed : "Final success"
  Active --> Pending : "Retry within cap"
  Active --> Failed : "Max attempts exceeded or final failure"
  Completed --> [*]
  Failed --> [*]
```

**Diagram sources**
- [webhook queue.rs:1-120](file://rust/crates/server/src/webhook/queue.rs#L1-L120)

#### Configuration Guidance
To enable webhooks:

- Ensure the webhook dispatcher is installed so that record and metadata events are routed into the queue.
- Store workspace webhook records containing:
  - A unique subscription ID
  - A target URL accepting HTTPS
  - One or more matching operations
  - A symmetric secret used to generate and verify signatures
- Configure any outbound integration to validate webhook headers and signatures exactly as described above.
- Use the internal dispatch and service methods rather than directly calling the external endpoint when integrating with Nudge’s delivery pipeline.

**Section sources**
- [webhook service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)
- [webhook signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [webhook queue.rs:1-180](file://rust/crates/server/src/webhook/queue.rs#L1-L180)

### Workflow Trigger Pipeline
Nudge currently ports the workflow trigger lifecycle responsible for converting record/database events into durable workflow run jobs. The existing implementation includes trigger model parsing, event-name matching, filter and condition evaluation, Redis-backed queuing, a global dispatcher, and repository access for active workflow triggers and workflow runs. The broader workflow editing surface—workflows editor, individual workflow steps/actions, manual run execution, scheduled cron runs, and full workflow run history UI—is not part of the implemented trigger pipeline documented here.

#### Trigger Model and Event Names
Workflows define triggers through a JSON-like structure containing:

- A trigger name
- A trigger type, including `DATABASE_EVENT`, `CRON`, `MANUAL`, and `WEBHOOK`
- Structured settings, with database-event triggers carrying `eventName`, optional watched fields, step filters, optional condition expressions, and condition bindings
- Links to subsequent step IDs
- Raw trigger data for auditability

Database-event action names supported by the trigger model are:

| Action | Meaning | Reads Previous Record | Carries Previous Record |
|---|---|---:|---:|
| `created` | Record created | No | No |
| `updated` | Record updated | No | Yes |
| `deleted` | Record deleted | Yes | No |
| `destroyed` | Record destroyed | Yes | No |
| `restored` | Record restored | No | Yes |
| `upserted` | Record upserted | No | Yes |

An event name consists of a singular object name and an action, separated by a period. Unknown actions or empty object names are rejected. When resolving which named trigger rules should listen to a concrete event, the engine expands `object.action` into four possible listener forms: exact match, wildcard action, wildcard object, and universal wildcard.

```mermaid
flowchart TD
  Event["Database Event Name"] --> Parse["Parse Object + Action"]
  Parse --> Validate{"Valid event name?"}
  Validate -->|No| Error["Invalid Event Name"]
  Validate -->|Yes| Expand["Expand Listener Names"]
  Expand --> Exact["object.action"]
  Expand --> ActionWildcard["*.action"]
  Expand --> ObjectWildcard["object.*"]
  Expand --> UniversalWildcard["*.*"]
```

**Diagram sources**
- [workflow trigger.rs:1-200](file://rust/crates/server/src/workflow/trigger.rs#L1-L200)

#### Record-Event Dispatch Lifecycle
The workflow trigger dispatcher is installed as a process-global component through `install`, which:

1. Verifies a Tokio runtime handle exists.
2. Stores a shared `WorkflowTriggerDispatcher`.
3. Spawns a reconciler task that recovers stale workflow runs.
4. Exposes a dispatcher accessor and installation state predicate.

Application code submits record/event batches using `spawn_record_event_batch`, which creates a `WorkflowRecordEventBatch`, spawns asynchronous dispatch work, and logs either successful outcomes with counts for listening triggers, matching events, newly created runs, reused runs, and queued jobs, or errors indicating invalid event names, missing workflow metadata, or run creation failures.

```mermaid
sequenceDiagram
  participant App as "Application"
  participant Disp as "WorkflowTriggerDispatcher"
  participant Repo as "Repository"
  participant Cond as "Condition Service"
  participant Queue as "Workflow Run Queue"

  App->>Disp: "spawn_record_event_batch(...)"
  Disp->>Disp: "dispatch_record_events(&batch)"
  Disp->>Repo: "Load active workflow triggers for workspace"
  Repo-->>Disp: "Active triggers"
  loop For Each Trigger
    Disp->>Cond: "Evaluate step filters"
    Cond-->>Disp: "Matches?"
    Disp->>Cond: "Evaluate optional trigger condition"
    Cond-->>Disp: "Allowed?"
    alt Allowed
      Disp->>Queue: "Persist run and enqueue job"
      Queue-->>Disp: "Success"
    else Blocked or Invalid
      Disp->>Disp: "Do not enqueue run"
    end
  end
  Disp-->>App: "Spawn completed"
```

**Diagram sources**
- [workflow dispatcher.rs:667-750](file://rust/crates/server/src/workflow/dispatcher.rs#L667-L750)
- [workflow repository.rs:120-200](file://rust/crates/server/src/workflow/repository.rs#L120-L200)
- [workflow condition_service.rs:1-150](file://rust/crates/server/src/workflow/condition_service.rs#L1-L150)

#### Filter and Condition Evaluation
A database-event trigger can specify:

- `stepFilters`: array filters applied to individual event rows
- `stepFilterGroups`: grouped filters evaluated together
- `condition`: an optional workflow expression governing whether a trigger should proceed
- `conditionBindings`: data bindings for evaluating that condition

Step filter parsing returns normalized filter representations. The trigger condition service integrates with Nudge’s metadata schema, flat object metadata, and query runner to build permission-aware condition contexts. Its main responsibilities for the trigger path are:

- Loading application and workspace metadata maps
- Building validation-rule field descriptors for scalar and relation fields
- Constructing a permission context containing role-based record permissions and a query runner schema
- Performing record lookups needed by trigger conditions when required

Operators should treat trigger condition expressions as user-authored logic that runs in the workflow evaluation context; avoid trusting unvalidated inputs and test complex conditions against representative record shapes.

#### Durable Queue for Workflow Runs
Workflow run execution uses its own Redis-backed queue separate from webhook delivery and email queues:

| Setting | Value | Behavior |
|---|---:|---|
| Prefix | `nudge:workflow:run:v1` | Namespace Redis keys for workflow run jobs |
| Lease duration | 30,000 ms | Maximum time a claimed job remains owned by a worker |
| Receipt TTL | 7 days | Retention window for completed or failed results |
| Maximum attempts | 3 | Hard limit after which an exhausted run is reported |
| Initial retry delay | 1,000 ms | Base delay before the next retry |
| Maximum retry delay | 60,000 ms | Cap on exponential retry delay |

The Lua scripts govern:

- Enqueueing, which avoids duplicates and ensures pending jobs are tracked consistently
- Claiming due jobs, incrementing attempt counters, checking exhaustion thresholds, and setting a lease token
- Finishing jobs, validating ownership with the lease token, and recording results
- Releasing leased jobs with explicit retry or exhaustion semantics

```mermaid
stateDiagram-v2
  [*] --> Pending : "Enqueued in Redis map+scoreboard"
  Pending --> Active : "Claimed with lease token"
  Active --> Completed : "Finished successfully"
  Active --> Pending : "Released with retry and rescheduled"
  Active --> Exhausted : "Attempts >= max"
  Exhausted --> Failed : "Reported as exhausted run"
  Completed --> [*]
  Failed --> [*]
```

**Diagram sources**
- [workflow queue.rs:1-200](file://rust/crates/server/src/workflow/queue.rs#L1-L200)

#### Repository and Run Persistence
The workflow repository loads active workflow versions and extracts the first database-event trigger from each workflow’s trigger set. For each row, it persists information about the core workflow and version identifiers, associated application ID, and raw step layout.

When constructing initial run state:

- The trigger step is always recorded as `NOT_STARTED` and contains the original trigger payload.
- Existing workflow steps are reflected as initial states so downstream run execution can track progress.
- An optional error value can mark the run as failed immediately during creation.
- Run IDs are deterministically derived from the workflow version and the event ID using SHA-256 and version-biased UUID construction.
- Duplicate-safe event-to-run mapping allows the same event to reuse an existing run instead of creating redundant work.

Key status constants include active workflow version status, enqueued and failed run statuses, source metadata identifying workflow-triggered runs, default run naming, and step-not-started markers.

```mermaid
flowchart TD
  Trigger["Active Workflow Trigger"] --> State["build_workflow_run_state(...)"]
  State --> TriggerInfo["Record trigger payload and status"]
  State --> Steps["Enumerate step definitions"]
  Steps --> StepInfos["Initialize step states as NOT_STARTED"]
  Trigger --> RunId["Compute deterministic run ID"]
  RunId --> Persist["Insert workflow run record"]
  Persist --> QueueJob["Enqueue execution job"]
```

**Diagram sources**
- [workflow repository.rs:60-200](file://rust/crates/server/src/workflow/repository.rs#L60-L200)

#### Current Scope and Pending Work
The current implementation covers the trigger lifecycle:

- Trigger definition model and event-name parsing
- Database-event action enum and semantic properties
- Trigger event-name expansion and matching helpers
- Record event batching and global dispatcher installation
- Metadata loading, step-filter parsing, and conditional evaluation
- Workflow run creation, deterministic run ID computation, and repository queries
- Redis-backed run queue with leases, attempts, and capped retries
- Stale-run reconciliation and recovery constants

What is explicitly outside the current trigger implementation scope is the broader workflow authoring surface:

- Full workflow editor and step/action definition UI
- Manual trigger execution flows beyond programmatic dispatch
- Workflow scheduling UI
- End-to-end run orchestration for arbitrary steps and actions

Therefore, webhook-style external-service invocation is still primarily the responsibility of the webhook subsystem; the workflow trigger subsystem converts applicable record events into durable workflow runs that future workflow steps may then execute.

**Section sources**
- [workflow trigger.rs:1-231](file://rust/crates/server/src/workflow/trigger.rs#L1-L231)
- [workflow dispatcher.rs:120-170](file://rust/crates/server/src/workflow/dispatcher.rs#L120-L170)
- [workflow dispatcher.rs:667-750](file://rust/crates/server/src/workflow/dispatcher.rs#L667-L750)
- [workflow queue.rs:1-200](file://rust/crates/server/src/workflow/queue.rs#L1-L200)
- [workflow repository.rs:1-200](file://rust/crates/server/src/workflow/repository.rs#L1-L200)
- [workflow condition_service.rs:1-150](file://rust/crates/server/src/workflow/condition_service.rs#L1-L150)

### Email Delivery System
Email support provides a configurable path from application logic to real SMTP providers.

#### Drivers and Configuration
The email module selects between:

- Logger driver: prints messages instead of sending them, useful for development
- SMTP driver: sends email through an SMTP server

Configuration is loaded from named getters or environment variables. Required settings include at least the SMTP host and port. Optional settings include user/password credentials, TLS behavior, display name, and derived hostname information. Default sender identity values exist but should be overridden for production.

| Setting | Behavior |
|---|---|
| `EMAIL_DRIVER` | Selects `LOGGER` or `SMTP` |
| `EMAIL_SMTP_HOST` | SMTP host; required when using SMTP |
| `EMAIL_SMTP_PORT` | SMTP port; defaults to a standard non-TLS-like default when missing |
| `EMAIL_SMTP_USER` / `EMAIL_SMTP_PASSWORD` | SMTP username and password pair |
| `EMAIL_SMTP_NO_TLS` | Disables implicit secure mode and ignores TLS when true |
| `EMAIL_FROM_NAME` / `EMAIL_FROM_ADDRESS` | Default message sender identity |

#### Templates and Rendering
The templates module supplies the rendering infrastructure for email bodies. Applications compose template contexts and pass them through the email service so workers can render HTML and text representations before sending.

#### Queue Processing
Email messages are processed by a Redis-backed queue with:

- Concurrency controls ensuring controlled parallelism
- Lease-based claim/renew/release semantics
- Retention windows for completed and failed messages
- Dedicated structures for tracking delivery status and errors
- Exponential or bounded backoff helpers for temporary delivery failures

```mermaid
sequenceDiagram
  participant App as "Application"
  participant EmSvc as "Email Service"
  participant EmQ as "Email Redis Queue"
  participant Worker as "Email Worker"
  participant Smtp as "SMTP Transport"

  App->>EmSvc: "Compose and enqueue message"
  EmSvc->>EmQ: "Store job"
  loop Worker Lifecycle
    Worker->>EmQ: "Claim next due job"
    EmQ-->>Worker: "Leased job"
    Worker->>Worker: "Render templates"
    Worker->>Smtp: "Send via selected SMTP config"
    Smtp-->>Worker: "Success or transient error"
    Worker->>EmQ: "Finish, renew, or reschedule"
  end
```

**Diagram sources**
- [email config.rs:1-409](file://rust/crates/server/src/email/config.rs#L1-L409)
- [email queue.rs:1-160](file://rust/crates/server/src/email/queue.rs#L1-L160)

#### Operator Setup Steps
1. Set `EMAIL_DRIVER=SMTP` in deployment configuration.
2. Provide a valid `EMAIL_SMTP_HOST` and appropriate port.
3. Supply `EMAIL_SMTP_USER` and `EMAIL_SMTP_PASSWORD` if authentication is required.
4. Configure TLS behavior based on your provider:
   - Keep TLS enabled unless the provider requires plaintext only.
   - Use `EMAIL_SMTP_NO_TLS=true` only when explicitly supported by the destination server.
5. Override `EMAIL_FROM_NAME` and `EMAIL_FROM_ADDRESS` to match your brand and domain.
6. Verify queuing works by observing worker logs and Redis job transitions.

**Section sources**
- [email config.rs:1-200](file://rust/crates/server/src/email/config.rs#L1-L200)
- [email queue.rs:1-200](file://rust/crates/server/src/email/queue.rs#L1-L200)

### File Storage Abstraction
Nudge abstracts file storage behind a single interface supporting local and S3 backends. The abstraction handles safe path validation, writing, reading, renaming, deleting, metadata retrieval, and optional presigned URLs.

#### Driver Model
```mermaid
classDiagram
  class ValidatedDriver {
    +start_write(file_path, content_type) Writer
    +metadata(file_path) StoredFile?
    +read_prefix(file_path, byte_count) Vec<u8>
    +open_read(file_path, start, length) Body
    +rename(from, to, if_match_checksum) void
    +delete(file_path) void
    +presigned_upload_url(file_path, content_type, length, expires) string?
    +presigned_download_url(file_path, expires, content_type, disposition, cache_control) string?
  }

  class LocalDriver {
    +start_write(file_path) LocalWriter
    +metadata(file_path) StoredFile?
    +read_prefix(file_path, count) Vec<u8>
    +open_read(file_path, start, len) Body
    +rename(from, to, checksum) void
    +delete(file_path) void
  }

  class S3Driver {
    +start_write(file_path, content_type) S3Writer
    +metadata(file_path) StoredFile?
    +read_prefix(file_path, count) Vec<u8>
    +open_read(file_path, start, len) Body
    +rename(from, to, checksum) void
    +delete(file_path) void
    +presigned_upload_url(...) String?
    +presigned_download_url(...) String?
  }

  class Writer {
    <<enum>>
    +write(chunk) void
    +finish() void
  }

  ValidatedDriver --> LocalDriver : "uses"
  ValidatedDriver --> S3Driver : "uses"
  Writer <.. LocalDriver
  Writer <.. S3Driver
```

**Diagram sources**
- [file storage.rs:1-200](file://rust/crates/server/src/file/storage.rs#L1-L200)
- [file drivers local.rs:1-120](file://rust/crates/server/src/file/drivers/local.rs#L1-L120)

#### Security Controls
The local filesystem driver enforces several safeguards:

- Paths must pass validation before being considered safe.
- Readable scopes are canonicalized and restricted to the expected workspace/application/folder prefix.
- Writable scopes prevent directory traversal and symlink escape scenarios.
- Intermediate path components are validated as directories.
- Final target files cannot resolve through symlinks outside the scope.
- S3 operations receive similar logical constraints through the same validation layer.

#### Upload Workflows
Uploads have two primary models:

| Upload Type | Flow | Notes |
|---|---|---|
| Server-mediated upload | Client uploads to Nudge, which streams bytes through `Writer.write` and completes the operation | Useful for small files, server-side transformation, or strict control |
| Client-to-cloud upload | For S3, Nudge returns a presigned upload URL; the client uploads directly to storage | Reduces Nudge bandwidth and latency for large objects |

Presigned URL generation is supported for S3 and returns `None` for the local backend because direct cloud-level presigning is not applicable there.

#### Secure File Access
Download requests do not serve files by bare file ID. Instead, they require:

- A signed JWT with the correct token type
- Claims for workspace and file identifiers
- A folder parameter mapped to a permitted pattern
- Verification of expiration when configured
- Database validation that the file is uploaded, not a static asset, and belongs to a valid application/workspace combination

```mermaid
flowchart TD
  Request["GET /file/{folder}/{id}?token={jwt}"] --> Parse["Parse folder and file ID"]
  Parse --> VerifyToken["Verify JWT expiration and claims"]
  VerifyToken --> AuthCheck{"Claims valid?"}
  AuthCheck -->|No| Forbidden["Forbidden"]
  AuthCheck -->|Yes| Lookup["Query file record and workspace state"]
  Lookup --> Allowed{"Allowed path pattern?"}
  Allowed -->|No| Forbidden
  Allowed -->|Yes| Read["Read via storage driver"]
  Read --> Stream["Stream response body"]
```

**Diagram sources**
- [file mod.rs:1-120](file://rust/crates/server/src/file/mod.rs#L1-L120)

#### Implementing a Custom Storage Backend
When extending storage beyond local and S3:

1. Implement the backend driver type exposed by the storage layer.
2. Ensure all public operations accept validated file paths and return standardized `StorageError` values.
3. Respect workspace/application/folder scoping rules already enforced by the validator.
4. If you need direct client-to-storage transfer, expose presigned upload and download capability.
5. Register your driver in the storage wiring so it is selectable by deployment configuration.
6. Test path escaping, symlink safety, metadata consistency, and concurrent writes.

**Section sources**
- [file storage.rs:1-200](file://rust/crates/server/src/file/storage.rs#L1-L200)
- [file drivers local.rs:1-120](file://rust/crates/server/src/file/drivers/local.rs#L1-L120)
- [file mod.rs:1-120](file://rust/crates/server/src/file/mod.rs#L1-L120)

### Secure HTTP Client
Nudge separates outgoing network calls from business logic by routing requests through a secure HTTP client wrapper. This is particularly important for webhook delivery and other outbound integrations.

#### Security Policy
The secure HTTP layer enforces policy around:

- Allowed IP ranges
- Rejection of potentially unsafe destinations
- Per-request policy decisions before DNS resolution or connection
- TLS configuration appropriate for outbound calls

The IP range module defines matching logic for allowed address prefixes, while the policy module coordinates evaluation across resolver and client layers.

```mermaid
flowchart TD
  Call["Integration Calls Secure HTTP"] --> Policy["Evaluate Policy"]
  Policy --> IpRange["Check IP range allowlist"]
  IpRange --> Safe{"Destination allowed?"}
  Safe -->|No| Block["Reject Request"]
  Safe -->|Yes| Resolve["Resolve and Connect"]
  Resolve --> Tls["Apply TLS Configuration"]
  Tls --> Send["Send Request With Headers"]
  Send --> Response["Receive and Wrap Result"]
```

**Diagram sources**
- [secure_http client.rs:1-80](file://rust/crates/server/src/secure_http/client.rs#L1-L80)
- [secure_http ip_range.rs:1-120](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L120)
- [secure_http policy.rs:1-120](file://rust/crates/server/src/secure_http/policy.rs#L1-L120)

#### Recommended Practices
- Maintain a conservative allowlist of trusted CIDR blocks for webhook receivers where feasible.
- Never bypass the policy layer for integration calls.
- Prefer HTTPS endpoints and validate certificates at the TLS stack level.
- Avoid embedding sensitive query parameters in webhook payloads; sign and scope them instead.
- Apply outbound timeouts and retry strategies consistent with external service SLAs.

**Section sources**
- [secure_http client.rs:1-80](file://rust/crates/server/src/secure_http/client.rs#L1-L80)
- [secure_http ip_range.rs:1-120](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L120)
- [secure_http policy.rs:1-120](file://rust/crates/server/src/secure_http/policy.rs#L1-L120)

## Dependency Analysis
At a component level, Nudge’s automation layer exhibits moderate coupling focused on shared infrastructure:

```mermaid
graph LR
  Events["Event Handlers"] --> WebhookService["Webhook Service"]
  Events --> WorkflowDisp["Workflow Trigger Dispatcher"]
  WebhookService --> Matching["Webhook Matching"]
  WebhookService --> Dispatcher["Dispatch/Payload"]
  WebhookService --> Signature["Signature"]
  WebhookService --> WebhookQueue["Webhook Redis Queue"]
  WebhookQueue --> WebhookSender["Webhook Sender"]
  WorkflowDisp --> WorkflowRepo["Workflow Repository"]
  WorkflowDisp --> WorkflowQueue["Workflow Run Queue"]
  WorkflowDisp --> ConditionSvc["Condition Service"]
  WebhookSender --> SecureHTTP["Secure HTTP Client"]
  SecureHTTP --> IPRange["IP Range Policy"]
  EmailSender["Email Service"] --> EmailQueue["Email Redis Queue"]
  EmailQueue --> EmailWorker["Email Worker"]
  FilesApi["Files API"] --> Storage["ValidatedDriver"]
  Storage --> LocalDriver["LocalDriver"]
  Storage --> S3Driver["S3Driver"]
```

**Diagram sources**
- [webhook service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)
- [workflow dispatcher.rs:667-750](file://rust/crates/server/src/workflow/dispatcher.rs#L667-L750)
- [workflow repository.rs:60-200](file://rust/crates/server/src/workflow/repository.rs#L60-L200)
- [workflow queue.rs:1-200](file://rust/crates/server/src/workflow/queue.rs#L1-L200)
- [email queue.rs:1-160](file://rust/crates/server/src/email/queue.rs#L1-L160)
- [file storage.rs:1-200](file://rust/crates/server/src/file/storage.rs#L1-L200)
- [secure_http client.rs:1-80](file://rust/crates/server/src/secure_http/client.rs#L1-L80)

Key observations:

- Redis is the central durability backbone for webhooks, email, and workflow runs, though each subsystem maintains separate namespaces and lifecycle guarantees.
- The workflow trigger dispatcher sits alongside the webhook service as a consumer of database events, with distinct goals: delivering signed external HTTP requests versus persisting and queuing workflow runs.
- The secure HTTP client isolates security-sensitive outbound requests.
- File storage is decoupled through a validated driver so new backends do not rewrite core APIs.
- Webhook signature logic is reusable wherever signed outbound payloads are built.
- Rate-limiting, response properties, and workspace-scoped lookups keep webhook dispatch observable and controllable.

**Section sources**
- [webhook service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)
- [workflow dispatcher.rs:667-750](file://rust/crates/server/src/workflow/dispatcher.rs#L667-L750)
- [workflow repository.rs:60-200](file://rust/crates/server/src/workflow/repository.rs#L60-L200)
- [email queue.rs:1-160](file://rust/crates/server/src/email/queue.rs#L1-L160)
- [file storage.rs:1-200](file://rust/crates/server/src/file/storage.rs#L1-L200)

## Performance Considerations
- **Webhook dispatch:** Multiple dispatch workers reduce latency, but ensure downstream endpoints can handle concurrent loads. Adjust worker counts, queue poll intervals, and retry caps according to recipient capacity.
- **Workflow trigger dispatch:** Dispatcher batches are submitted asynchronously; avoid overwhelming the database when high-frequency record mutations occur. Tune stale-run recovery batch size, interval, and workspace limits to balance throughput with load.
- **Workflow run queue:** Default retry parameters provide modest backoff with a maximum of three attempts. Monitor retry spikes and tail latencies separately from webhook or email queues.
- **Email delivery:** The email queue defaults to low concurrency. Increase worker scaling only after verifying SMTP provider limits and avoiding credential contention.
- **File I/O:** Local reads stream content for large files, reducing memory pressure. For S3, presigned URLs offload transfer volume away from Nudge.
- **Rate limiting:** When integrating with third-party APIs, implement application-side rate limiters aligned with provider quotas, not just Redis counters, to prevent soft throttling responses.
- **Database queries:** Webhook and workflow trigger loading both operate per workspace. Cache or paginate where multiple subscriptions or workflow triggers are involved to avoid repeated heavy queries during bursts.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Webhook Deliveries Not Arriving
Check the following in order:

1. Confirm the workspace has an active webhook record with the correct operations and secret.
2. Verify the event name matches the webhook’s matching rule.
3. Inspect Redis for pending or active webhook jobs.
4. Look for delivery outcomes indicating transient network failures versus permanent client or server errors.
5. Validate that the recipient verifies webhook signatures using the same secret and header names.

**Section sources**
- [webhook service.rs:1-200](file://rust/crates/server/src/webhook/service.rs#L1-L200)
- [webhook signature.rs:1-68](file://rust/crates/server/src/webhook/signature.rs#L1-L68)
- [webhook queue.rs:1-180](file://rust/crates/server/src/webhook/queue.rs#L1-L180)

### Workflow Triggers Do Not Create Runs
Diagnose workflow trigger problems by inspecting:

1. Whether the dispatcher has been installed (`install` returns `true` only when a Tokio runtime is available).
2. Whether the incoming event name uses a supported database-event action.
3. Whether the workflow version has an active trigger whose `eventName` matches the expanded listener names.
4. Whether step filters or condition evaluation reject the event.
5. Whether the workflow repository finds an active workflow version for the workspace.
6. Whether the run queue reports exhausted attempts or Redis connectivity errors.
7. Whether stale-run recovery is configured and observing the expected batch and interval constants.

**Section sources**
- [workflow dispatcher.rs:667-750](file://rust/crates/server/src/workflow/dispatcher.rs#L667-L750)
- [workflow trigger.rs:1-200](file://rust/crates/server/src/workflow/trigger.rs#L1-L200)
- [workflow repository.rs:60-200](file://rust/crates/server/src/workflow/repository.rs#L60-L200)
- [workflow queue.rs:1-200](file://rust/crates/server/src/workflow/queue.rs#L1-L200)
- [workflow condition_service.rs:1-150](file://rust/crates/server/src/workflow/condition_service.rs#L1-L150)

### Emails Remain Queued
Diagnose email problems by inspecting:

- Whether `EMAIL_DRIVER=SMTP` is set correctly
- Whether SMTP host, port, and credentials are present
- Whether TLS settings match the provider expectations
- Whether the email queue contains leased jobs stuck due to lock expiry or worker restarts
- Whether completed or failed lists exceed retention bounds and need cleanup

**Section sources**
- [email config.rs:1-200](file://rust/crates/server/src/email/config.rs#L1-L200)
- [email queue.rs:1-200](file://rust/crates/server/src/email/queue.rs#L1-L200)

### File Downloads Return Forbidden
When file downloads fail with forbidden responses:

1. Verify the JWT token is still valid.
2. Ensure the token claims include the correct workspace and file IDs.
3. Confirm the requested folder matches the permitted pattern.
4. Confirm the file is not excluded as a static asset or owned by a suspended workspace.
5. Check whether the file exists in the configured storage backend.

**Section sources**
- [file mod.rs:1-120](file://rust/crates/server/src/file/mod.rs#L1-L120)

### Outbound Integration Calls Are Blocked
If outbound requests are blocked:

1. Confirm the destination IP address resolves into an allowed CIDR range.
2. Review the security policy configuration applied to the HTTP client.
3. Avoid relying solely on DNS aliases without validating resolved addresses.
4. Enable observability around the secure HTTP client to capture rejected destinations.

**Section sources**
- [secure_http client.rs:1-80](file://rust/crates/server/src/secure_http/client.rs#L1-L80)
- [secure_http ip_range.rs:1-120](file://rust/crates/server/src/secure_http/ip_range.rs#L1-L120)
- [secure_http policy.rs:1-120](file://rust/crates/server/src/secure_http/policy.rs#L1-L120)

## Conclusion
Nudge’s automation and integration layer is designed around durability, explicit security, and clear extension points:

- Webhooks provide signed, queued, and retriable delivery of workspace-scoped events.
- The workflow trigger pipeline converts database record events into durable runs through parsed event names, trigger matching, optional step and condition evaluation, and Redis-backed queuing with deterministic run IDs and stale-run recovery.
- Email delivery uses environment-driven SMTP configuration and a robust Redis-backed queue with leases and retention.
- File storage hides implementation details behind a validated driver, offering local persistence and S3-presigned transfers while enforcing safe access boundaries.
- Outbound calls go through a security-conscious HTTP client that enforces network destination policies before touching the wire.

For safe integrations, operators should treat webhook secrets, SMTP credentials, S3 keys, destination IP allowlists, and workflow trigger conditions as operational concerns, observe webhook, email, and workflow queue depths and outcomes independently, validate every inbound webhook signature, and ensure every outbound integration respects the secure HTTP policy.