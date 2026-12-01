# Workflow Trigger System

<cite>
**Referenced Files in This Document**
- [dispatcher.rs](file://rust/crates/server/src/workflow/dispatcher.rs)
- [trigger.rs](file://rust/crates/server/src/workflow/trigger.rs)
- [queue.rs](file://rust/crates/server/src/workflow/queue.rs)
- [repository.rs](file://rust/crates/server/src/workflow/repository.rs)
- [condition_service.rs](file://rust/crates/server/src/workflow/condition_service.rs)
- [filter.rs](file://rust/crates/server/src/workflow/filter.rs)
- [evaluator.rs](file://rust/crates/server/src/workflow/expression/evaluator.rs)
- [parser.rs](file://rust/crates/server/src/workflow/expression/parser.rs)
- [functions.rs](file://rust/crates/server/src/workflow/expression/functions.rs)
- [validation_rules.rs](file://rust/crates/front-app/src/validation_rules.rs)
- [mod.rs](file://rust/crates/server/src/workflow/mod.rs)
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
This document describes Wave 7’s first implemented workflow-trigger system: an event-driven workflow trigger pipeline that processes database record events, matches them against configured triggers, evaluates expressions and conditions, and enqueues durable workflow runs through a process-wide dispatcher backed by Redis.

At this stage, only the database-event trigger type is operational within the end-to-end path. The code also defines additional trigger types as enum values, but the dispatch pipeline uses only database-event semantics. The frontend surface documented here adds an object-level validation-rule settings page whose GraphQL endpoints are implemented elsewhere; this file wires the Leptos route and data calls to display and mutate rules for use inside workflow expressions.

## Project Structure
The workflow feature lives under `rust/crates/server/src/workflow/`. It is composed of small, focused modules:

| Layer | Responsible files | Primary role |
|---|---:|---|
| Process entry point | [`mod.rs`](file://rust/crates/server/src/workflow/mod.rs) | Exposes `install_workflow_trigger_dispatcher` and registers background recovery |
| Dispatcher and identity | [`dispatcher.rs`](file://rust/crates/server/src/workflow/dispatcher.rs) | Batch dispatch, deduplication, trigger matching, run creation, error accounting, stale-run reconciliation |
| Queue abstraction | [`queue.rs`](file://rust/crates/server/src/workflow/queue.rs) | Redis-backed enqueue, claim, retry, receipt, and exhaustion control |
| Database access | [`repository.rs`](file://rust/crates/server/src/workflow/repository.rs) | Active trigger loading, workspace enumeration, workflow run persistence, stale-enqueued job discovery |
| Trigger model | [`trigger.rs`](file://rust/crates/server/src/workflow/trigger.rs) | Event-name parsing, action semantics, wildcard expansion, trigger-type definitions |
| Condition execution | [`condition_service.rs`](file://rust/crates/server/src/workflow/condition_service.rs) | Permission-aware related-record fetching and field masking for condition evaluation |
| Filter expression layer | [`filter.rs`](file://rust/crates/server/src/workflow/filter.rs) | Step filters, variable interpolation, input resolution, step grouping |
| Rule expression engine | [`evaluator.rs`](file://rust/crates/server/src/workflow/expression/evaluator.rs), [`parser.rs`](file://rust/crates/server/src/workflow/expression/parser.rs), [`functions.rs`](file://rust/crates/server/src/workflow/expression/functions.rs) | Validation-rule expression compilation, precedence-aware parsing, date/time helpers |
| Frontend settings integration | [`validation_rules.rs`](file://rust/crates/front-app/src/validation_rules.rs) | Object-level validation rule list, detail, create, update, delete UI and queries |

```mermaid
graph TB
  subgraph "Workflow server module"
    MOD["workflow/mod.rs"]
    DISP["dispatcher.rs"]
    REPO["repository.rs"]
    QUEUE["queue.rs"]
    TRIG["trigger.rs"]
    COND["condition_service.rs"]
    FILT["filter.rs"]
  end

  subgraph "Expression engine"
    EVAL["expression/evaluator.rs"]
    PARS["expression/parser.rs"]
    FUNC["expression/functions.rs"]
  end

  subgraph "Frontend"
    FR["front-app/validation_rules.rs"]
  end

  DISC["External producer<br/>Record events"]
  DB[(PostgreSQL)]
  REDIS[(Redis)]

  DISC --> DISP
  DISP --> TRIG
  DISP --> COND
  DISP --> FILT
  DISP --> REPO
  DISP --> QUEUE
  FILTERS --> EVAL
  EVAL --> PARS
  EVAL --> FUNC

  FR -->|"GraphQL: validate rules"| SERVER["Metadata API (not shown in these files)"]

  MOD --> DISP
  MOD -->|"install/recovery"| DISP
```

**Diagram sources**
- [mod.rs:1-13](file://rust/crates/server/src/workflow/mod.rs#L1-L13)
- [dispatcher.rs:667-680](file://rust/crates/server/src/workflow/dispatcher.rs#L667-L680)
- [repository.rs:58-140](file://rust/crates/server/src/workflow/repository.rs#L58-L140)
- [queue.rs:205-221](file://rust/crates/server/src/workflow/queue.rs#L205-L221)
- [trigger.rs:12-116](file://rust/crates/server/src/workflow/trigger.rs#L12-L116)
- [condition_service.rs:177-237](file://rust/crates/server/src/workflow/condition_service.rs#L177-L237)
- [filter.rs:7-45](file://rust/crates/server/src/workflow/filter.rs#L7-L45)

**Section sources**
- [mod.rs:1-13](file://rust/crates/server/src/workflow/mod.rs#L1-L13)

## Core Components
The implementation is organized around four cooperating layers:

1. **Trigger definition and matching**
   - Parses human-readable event names such as `person.created` into an object and action.
   - Expands a concrete event name into the four trigger-patterns it can match: exact, object-wildcard, action-wildcard, and global wildcard.
   - Loads active workflow versions and picks database-event triggers from the first trigger node in each version.

2. **Batch dispatcher and idempotence**
   - Accepts a per-workspace batch of records for one action.
   - Computes a stable dispatch identity from either the event’s `eventId`, or a content fingerprint.
   - Reuses an existing workflow run for the same workflow version and dispatch identity instead of replaying identical work.

3. **Condition and filter evaluation**
   - Resolves metadata fields with permission-aware schemas.
   - Fetches related records through condition readers.
   - Applies step filters using a context where the triggering event is available as the `trigger` output.

4. **Durable queue with leases and receipts**
   - Stores pending jobs in Redis hashes and scheduled runs in sorted sets.
   - Claims jobs atomically using a time-based due score.
   - Uses short-lived lease tokens and a completion receipt key to block duplicate finish processing and repeated re-enqueueing.
   - Retries with exponential backoff up to three attempts before exhausting the run.

**Section sources**
- [trigger.rs:12-116](file://rust/crates/server/src/workflow/trigger.rs#L12-L116)
- [dispatcher.rs:84-175](file://rust/crates/server/src/workflow/dispatcher.rs#L84-L175)
- [condition_service.rs:1-70](file://rust/crates/server/src/workflow/condition_service.rs#L1-L70)
- [queue.rs:195-221](file://rust/crates/server/src/workflow/queue.rs#L195-L221)

## Architecture Overview

```mermaid
sequenceDiagram
  participant Producer as "Record-event producer"
  participant Global as "Process-wide dispatcher"
  participant Repo as "PostgreSQL repository"
  participant Meta as "Metadata & permissions"
  participant Match as "Trigger matching"
  participant Cond as "Condition service"
  participant Q as "Redis queue"

  Producer->>Global: "spawn_record_event_batch(batch)"
  Global->>Repo: "load_active_workflow_triggers(workspace_id)"
  Repo-->>Global: "active trigger definitions"
  Global->>Meta: "load flat object metadata/maps"
  Global->>Match: "expand and compare event name"
  Match-->>Global: "matched workflow version + next steps"
  Global->>Cond: "resolve related records and apply conditions"
  Cond-->>Global: "condition result"
  Global->>Repo: "create_workflow_run(event_id → run_id)"
  Repo-->>Global: "workflow_run_id"
  Global->>Q: "enqueue(job = {workspace, workflow_run})"
  Q-->>Global: "enqueued=true/false"
  Global-->>Producer: "dispatch outcome"
```

**Diagram sources**
- [dispatcher.rs:259-349](file://rust/crates/server/src/workflow/dispatcher.rs#L259-L349)
- [repository.rs:58-140](file://rust/crates/server/src/workflow/repository.rs#L58-L140)
- [condition_service.rs:177-237](file://rust/crates/server/src/workflow/condition_service.rs#L177-L237)
- [queue.rs:224-254](file://rust/crates/server/src/workflow/queue.rs#L224-L254)

## Detailed Component Analysis

### Dispatcher and Process Installation
The dispatcher owns the complete trigger lifecycle for incoming record events:

- Tracks constant outcomes for metrics: listening triggers, matching events, created runs, reused runs, and enqueued jobs.
- Builds a batch identifier from the workspace, object metadata ID, object name, and action.
- Produces a deterministic dispatch identity:
  - If the event contains a non-empty `eventId`, reuse it.
  - Otherwise, canonicalize the JSON payload (sorted keys) and hash it together with the action.
- Rejects unknown events by checking whether they map to registered database events.
- Loads active workflow versions filtered by the target workspace.
- Converts JSON triggers into typed trigger definitions and computes watched-field settings.
- Opens one workflow run per matching event, reusing an existing run when the version and dispatch identity match.
- Enqueues one job per opened run; failed enqueue marks the created run as failed.
- Installs itself once through a static `OnceLock`, then starts a background reconciler for stale enqueued runs.
- Provides `install(state)`, `dispatcher()`, `is_installed()`, and `spawn_record_event_batch(batch)` for other server components.

```mermaid
flowchart TD
  Start["spawn_record_event_batch(batch)"] --> CheckInstalled{"Dispatcher installed?"}
  CheckInstalled -->|No| Drop["Drop batch log warning"]
  CheckInstalled -->|Yes| Dispatch["dispatch_record_events(batch)"]
  Dispatch --> LoadTriggers["Load active workflow triggers"]
  LoadTriggers --> MatchEvent["Expand trigger patterns<br/>and evaluate filters"]
  MatchEvent --> HasMatch{"Any trigger matched?"}
  HasMatch -->|No| DoneNoRun["Outcome has no new runs"]
  HasMatch --> OpenRun["Open or reuse workflow run"]
  OpenRun --> Enqueue["Enqueue Redis job"]
  Enqueue --> Outcome["Return dispatch outcome"]
```

**Diagram sources**
- [dispatcher.rs:694-740](file://rust/crates/server/src/workflow/dispatcher.rs#L694-L740)
- [dispatcher.rs:259-349](file://rust/crates/server/src/workflow/dispatcher.rs#L259-L349)

Key verification points:

| Requirement | Verified behavior | Source |
|---|---|---|
| Record-event batches are process-global | Dispatcher is stored in a static cell after installation | [mod.rs:12-13](file://rust/crates/server/src/workflow/mod.rs#L12-L13) |
| Background recovery exists | `install` spawns `run_stale_run_reconciler` | [dispatcher.rs:667-680](file://rust/crates/server/src/workflow/dispatcher.rs#L667-L680) |
| Identical events do not double-create runs | `event_dispatch_id` combines explicit `eventId` or canonical JSON fingerprint with the action | [dispatcher.rs:162-185](file://rust/crates/server/src/workflow/dispatcher.rs#L162-L185) |
| Unknown actions are rejected early | `InvalidEventName` distinguishes invalid events from metadata/database errors | [dispatcher.rs:46-73](file://rust/crates/server/src/workflow/dispatcher.rs#L46-L73) |
| Only active workflow versions create runs | Query filters on active workflow version status | [repository.rs:58-116](file://rust/crates/server/src/workflow/repository.rs#L58-L116) |

**Section sources**
- [dispatcher.rs:46-185](file://rust/crates/server/src/workflow/dispatcher.rs#L46-L185)
- [dispatcher.rs:667-740](file://rust/crates/server/src/workflow/dispatcher.rs#L667-L740)
- [mod.rs:1-13](file://rust/crates/server/src/workflow/mod.rs#L1-L13)

### Trigger Model and Name Matching
The trigger layer defines the vocabulary of database changes:

- Supported actions: created, updated, deleted, destroyed, restored, upserted.
- Some actions read the record before the write; some carry previous record data.
- An event name is parsed into an object singular name and action.
- A concrete event name expands into four trigger-matching candidates, enabling exact, object-only wildcard, action-only wildcard, and global matching.
- A trigger’s `type`, `name`, `settings`, and `nextStepIds` are extracted directly from the JSON trigger structure.

```mermaid
flowchart TD
  Event["Object.action"] --> Parse["Parse event name"]
  Parse --> Exact["object.action"]
  Parse --> ObjectWildcard["object.*"]
  Parse --> ActionWildcard["*.action"]
  Parse --> GlobalWildcard["*.*"]
  Exact --> Compare["Compare trigger.event_name"]
  ObjectWildcard --> Compare
  ActionWildcard --> Compare
  GlobalWildcard --> Compare
  Compare --> Match{"Found matching trigger?"}
```

**Diagram sources**
- [trigger.rs:12-116](file://rust/crates/server/src/workflow/trigger.rs#L12-L116)

**Section sources**
- [trigger.rs:12-116](file://rust/crates/server/src/workflow/trigger.rs#L12-L116)
- [repository.rs:99-140](file://rust/crates/server/src/workflow/repository.rs#L99-L140)

### Repository, Runs, and Stale Jobs
The repository connects workflow logic to PostgreSQL:

- Loads active workflow versions and builds typed trigger definitions.
- Builds initial workflow run state that includes the trigger node and all step nodes.
- Derives stable UIDs from a workflow version and event identity so replays reuse runs.
- Creates, fails, and requeues workflow runs.
- Scans for stale enqueued runs across provisioned workspaces, supporting pagination and configurable window bounds.

Important constants and operations:

| Symbol | Meaning |
|---|---|
| `WORKFLOW_VERSION_STATUS_ACTIVE` | Filters workflow versions to published/active definitions |
| `WORKFLOW_RUN_STATUS_ENQUEUED` | Marks runs expected to be processed by a worker later |
| `WORKFLOW_RUN_STATUS_FAILED` | Terminal failure state for runs |
| `workflow_run_id_for_event(version, event_id)` | Deterministic run UID used for deduplication |
| `stale_enqueued_workflow_run_ids` | Discovers enqueued runs without recent activity |
| `provisioned_workspace_ids` | Enumerates workspaces eligible for workflow scanning |

```mermaid
flowchart TD
  Scan["Find stale enqueued runs"] --> LoadWorkspaces["Page provisioned workspaces"]
  LoadWorkspaces --> PageRuns["Scan each workspace for stale enqueued runs"]
  PageRuns --> Limit{"Reached scan limit?"}
  Limit -->|No| NextWorkspace["Continue paging"]
  Limit -->|Yes| Requeue["Requeue or mark failed based on availability"]
```

**Diagram sources**
- [repository.rs:362-424](file://rust/crates/server/src/workflow/repository.rs#L362-L424)
- [repository.rs:58-140](file://rust/crates/server/src/workflow/repository.rs#L58-L140)

**Section sources**
- [repository.rs:58-140](file://rust/crates/server/src/workflow/repository.rs#L58-L140)
- [repository.rs:362-424](file://rust/crates/server/src/workflow/repository.rs#L362-L424)

### Redis Queue: Leases, Retry Backoff, and Receipts
The queue provides an atomic, in-memory-safe interface backed by Redis scripts. Key concepts:

| Concept | Implementation detail |
|---|---|
| Job identity | A workflow run ID doubles as the job ID |
| Pending set | Hash mapping job ID to serialized `WorkflowRunJobData` |
| Due set | Sorted set scored by retry timestamp |
| Attempts | Hash counter tracking retries |
| Lease token | Opaque string identifying the current claimant |
| Completion receipt | Per-job key with TTL preventing duplicate finish and duplicate re-enqueue |

Key constants:

| Constant | Value / Meaning |
|---|---|
| `WORKFLOW_RUN_QUEUE_PREFIX` | `"nudge:workflow:run:v1"` |
| `WORKFLOW_RUN_QUEUE_LEASE_MS` | 30 seconds |
| `WORKFLOW_RUN_QUEUE_RECEIPT_TTL_MS` | 7 days |
| `WORKFLOW_RUN_MAX_ATTEMPTS` | 3 |
| `WORKFLOW_RUN_RETRY_INITIAL_DELAY_MS` | 1 second |
| `WORKFLOW_RUN_RETRY_MAX_DELAY_MS` | 60 seconds |

Retry delay is exponential, starting at 1 second and doubling while capped at 60 seconds. The test assertions confirm delays of 1,000 ms, 2,000 ms, 4,000 ms, and capping.

```mermaid
stateDiagram-v2
  [*] --> Pending : "enqueue"
  Pending --> Active : "claim"
  Active --> Pending : "release_with_retry(backoff)"
  Active --> Exhausted : "exhaust_attempts"
  Active --> Finished : "finish(lease_token)"
  Pending --> Failed : "mark_failed"
  Finished --> [*]
  Exhausted --> [*]
  Failed --> [*]
```

**Diagram sources**
- [queue.rs:195-254](file://rust/crates/server/src/workflow/queue.rs#L195-L254)
- [queue.rs:311-389](file://rust/crates/server/src/workflow/queue.rs#L311-L389)
- [queue.rs:183-190](file://rust/crates/server/src/workflow/queue.rs#L183-L190)

Error handling is modeled through `WorkflowQueueError`, which wraps Redis failures uniformly for callers. Consumers can distinguish queue failures from dispatch or repository failures because the dispatcher maps Redis errors explicitly in its queue-related paths.

**Section sources**
- [queue.rs:12-190](file://rust/crates/server/src/workflow/queue.rs#L12-L190)
- [queue.rs:224-389](file://rust/crates/server/src/workflow/queue.rs#L224-L389)

### Condition Service and Field Masking
The condition service prepares permission-aware contexts for evaluating related-record reads behind workflow triggers:

- Builds a schema from flat workspace maps and application record permissions.
- Determines unreadable field IDs and names according to row-level permissions and hidden fields.
- Describes validation-rule field descriptors including scalar fields and relation targets where supported.
- Supplies context information required by downstream trigger-condition evaluation.

This ensures that workflow trigger conditions cannot read data outside the requesting application’s effective permission boundary.

**Section sources**
- [condition_service.rs:1-70](file://rust/crates/server/src/workflow/condition_service.rs#L1-L70)
- [condition_service.rs:177-237](file://rust/crates/server/src/workflow/condition_service.rs#L177-L237)

### Step Filter Language
The step filter language powers declarative checks such as “new value is empty” or “field contains X.” Its responsibilities include:

- Defining step filters and nested groups with logical operators.
- Resolving literal values, arrays, objects, and template strings containing double-brace variable references.
- Interpreting special variables like `true`, `false`, `null`, and `undefined`.
- Providing context-relative variable access for the trigger event, typically accessed via the fixed step identifier `trigger`.
- Supporting emptiness operands such as “IS EMPTY,” “IS NOT EMPTY,” “CONTAINS,” and “DOES NOT CONTAIN.”

The filter layer resolves input before comparing values in step predicates.

**Section sources**
- [filter.rs:7-45](file://rust/crates/server/src/workflow/filter.rs#L7-L45)
- [filter.rs:78-178](file://rust/crates/server/src/workflow/filter.rs#L78-L178)

### Expression Evaluator, Parser, and Functions
Validation-rule expressions are reused for workflow trigger conditions and rules. Their implementation separates parsing, compilation, evaluation, and built-in functions.

- **Parser**
  - Tokenizes input using a tokenizer referenced by name.
  - Defines unary and binary operators with explicit precedence, including comparison, logical, bitwise, arithmetic, and power variants.
  - Returns structured syntax errors with codes such as invalid syntax or incomplete expressions.

- **Evaluator**
  - Compiles validated expressions into a `CompiledExpression`, collecting identifier paths and binding them to validation-rule field descriptors.
  - Reports validation errors rather than panicking.
  - Guards against unsupported bracket access and spaced member dots.

- **Functions**
  - Provides date-time capabilities, including parsing ISO or date-only values, computing differences, truncation, relative range checks, period start detection, and calendar-month arithmetic.
  - Validates supported units such as minute, hour, day, week, month, quarter, and year.

```mermaid
classDiagram
  class CompiledExpression {
    +bindings() ValidationRuleBindings
  }

  class ParseError {
    +message String
    +code String
  }

  class FunctionError {
    +message String
    +code String
  }

  class BinaryOperator {
    +precedence u8
  }

  class UnaryOperator {
  }

  class Expression {
    <<enum>>
  }

  CompiledExpression --> Expression : "contains"
  CompilationResult --> CompiledExpression : "Valid"
  EvaluationResult --> RuleValue : "produces"
  Expression --> Parser : "parsed by"
  Parser --> BinaryOperator : "uses"
  Parser --> UnaryOperator : "uses"
```

**Diagram sources**
- [evaluator.rs:28-78](file://rust/crates/server/src/workflow/expression/evaluator.rs#L28-L78)
- [evaluator.rs:131-177](file://rust/crates/server/src/workflow/expression/evaluator.rs#L131-L177)
- [parser.rs:8-75](file://rust/crates/server/src/workflow/expression/parser.rs#L8-L75)
- [parser.rs:127-192](file://rust/crates/server/src/workflow/expression/parser.rs#L127-L192)
- [functions.rs:16-70](file://rust/crates/server/src/workflow/expression/functions.rs#L16-L70)

Complexity notes:

- Expression parsing is linear over meaningful tokens and does not allocate complex structures beyond token lists and AST nodes.
- Identifier collection traverses the AST once and deduplicates paths.
- Date utilities are constant-time mathematical operations over chrono types and return `Option` rather than raising unhandled exceptions.

**Section sources**
- [evaluator.rs:28-177](file://rust/crates/server/src/workflow/expression/evaluator.rs#L28-L177)
- [parser.rs:8-192](file://rust/crates/server/src/workflow/expression/parser.rs#L8-L192)
- [functions.rs:16-200](file://rust/crates/server/src/workflow/expression/functions.rs#L16-L200)

### Frontend Validation Rules Settings
`front-app/src/validation_rules.rs` implements the user-facing settings route for validation rules associated with an object:

- Executes four GraphQL requests through `BrowserGraphQLClient`:
  - Read validation rules for an object metadata ID.
  - Create a rule.
  - Update a rule.
  - Delete a rule.
- Wraps the server’s error format so UI messages are more readable.
- Implements the `ObjectValidationRulesRoute` component, managing:
  - Authentication checks.
  - Loading and refreshing signals.
  - Error handling and loading indicators.
  - Selection of an existing rule for editing.
  - Routing between the rule list and rule detail/edit forms.
- Uses `Leptos` signals, scoped spawning, and a navigation hook for interaction flow.

While this file integrates rule management into settings, the actual GraphQL handlers and database rows live under the metadata API and are outside the evidence files provided. The important contract verified here is:

| Frontend contract | Implemented in this file |
|---|---|
| Request endpoint | Metadata GraphQL endpoint via `Endpoint::Metadata` |
| Required credentials | Bearer token attached to request options |
| Variables shape | `objectMetadataId` for queries and `CreateValidationRuleInput`/`UpdateValidationRuleInput`/rule ID for mutations |
| Result consumption | Reads returned rule data by snake_case JSON keys renamed to Rust fields |
| Lifecycle management | Scoped tasks prevent stale updates after component regeneration |

```mermaid
sequenceDiagram
  participant User as "Settings user"
  participant Route as "ObjectValidationRulesRoute"
  participant Client as "BrowserGraphQLClient"
  participant Server as "Metadata API"

  User->>Route: "Open object validation rules"
  Route->>Route: "Check authentication"
  Route->>Client: "query validationRules(objectMetadataId)"
  Client->>Server: "Metadata query with bearer token"
  Server-->>Client: "validationRules array"
  Client-->>Route: "deserialized ValidationRule[]"
  Route-->>User: "List and optional edit form"
```

**Diagram sources**
- [validation_rules.rs:12-68](file://rust/crates/front-app/src/validation_rules.rs#L12-L68)
- [validation_rules.rs:92-148](file://rust/crates/front-app/src/validation_rules.rs#L92-L148)

**Section sources**
- [validation_rules.rs:12-68](file://rust/crates/front-app/src/validation_rules.rs#L12-L68)
- [validation_rules.rs:92-148](file://rust/crates/front-app/src/validation_rules.rs#L92-L148)

## Dependency Analysis

```mermaid
graph LR
  TRIG["trigger.rs"] --> REPO["repository.rs"]
  REPO --> DISP["dispatcher.rs"]
  COND["condition_service.rs"] --> DISP
  FILT["filter.rs"] --> DISP
  DISP --> QUEUE["queue.rs"]
  EVAL["expression/evaluator.rs"] --> COND
  PARS["expression/parser.rs"] --> EVAL
  FUNC["expression/functions.rs"] --> EVAL
  VALID["front-app/validation_rules.rs"] -->|"GraphQL"| METADATA["metadata API (external)"]
```

**Diagram sources**
- [dispatcher.rs:24-43](file://rust/crates/server/src/workflow/dispatcher.rs#L24-L43)
- [repository.rs:8-11](file://rust/crates/server/src/workflow/repository.rs#L8-L11)
- [condition_service.rs:1-20](file://rust/crates/server/src/workflow/condition_service.rs#L1-L20)
- [filter.rs:1-14](file://rust/crates/server/src/workflow/filter.rs#L1-L14)
- [evaluator.rs:12-33](file://rust/crates/server/src/workflow/expression/evaluator.rs#L12-L33)
- [parser.rs:1-13](file://rust/crates/server/src/workflow/expression/parser.rs#L1-L13)
- [functions.rs:1-14](file://rust/crates/server/src/workflow/expression/functions.rs#L1-L14)

Coupling observations:

- The dispatcher is the highest-coupled module because it coordinates trigger lookup, metadata loading, event identity, condition evaluation, run creation, and Redis enqueueing.
- The expression subsystem is cohesive and independent until bound by `ValidationRuleFieldDescriptor`, which keeps evaluator concerns separate from trigger routing.
- The queue isolates Redis protocol details and allows workers or other consumers to manage jobs independently of the trigger dispatch path.
- The front-end validation-rules module depends only on the metadata client contract and Leptos primitives; it does not import internal workflow server modules.

Potential circular dependencies:

- None observed among the analyzed files. Imports are unidirectional: dispatcher consumes repository, trigger, queue, filter, and condition services; evaluation utilities are consumed by higher layers.

External integration points:

- PostgreSQL is accessed through `sqlx::PgPool` inside the repository.
- Redis is accessed through `redis::Client` inside the queue.
- The frontend integrates with a metadata GraphQL API not fully shown in this scope.

**Section sources**
- [dispatcher.rs:24-43](file://rust/crates/server/src/workflow/dispatcher.rs#L24-L43)
- [repository.rs:8-11](file://rust/crates/server/src/workflow/repository.rs#L8-L11)
- [queue.rs:6-14](file://rust/crates/server/src/workflow/queue.rs#L6-L14)
- [validation_rules.rs:1-11](file://rust/crates/front-app/src/validation_rules.rs#L1-L11)

## Performance Considerations

- **Batching**: Grouping records by workspace, object metadata, object singular name, and action avoids loading and matching triggers for unrelated records repeatedly.
- **Index-friendly identities**: Running uniqueness is derived deterministically from version and event identity, reducing accidental duplicates while remaining safe against reordered payloads.
- **Redis atomic scripts**: Enqueue, claim, finish, and release operations use Lua scripts to avoid races across concurrent claims and retries.
- **Bounded scans**: Stale-run recovery pages workspaces and enqueued runs, using limits and cursors instead of unbounded scans.
- **Backoff cap**: Maximum retry delay prevents runaway latency spikes from repeated failures.
- **Receipt TTL**: The seven-day completion receipt protects against late completion handling while allowing eventual consistency windows.
- **Permission scoping**: Related-record reads go through the permission-aware schema, avoiding broad unsafe reads and reducing unnecessary payload exposure.

[No sources needed since this section summarizes general guidance already grounded above]

## Troubleshooting Guide

| Symptom | Likely cause | Where to inspect |
|---|---|---|
| Event never creates a workflow run | Invalid event name, inactive workflow version, rejected step filter, or denied condition | `InvalidEventName`, active version filtering, step filter evaluation, condition evaluation |
| Same event creates multiple runs | Explicit `eventId` differs between events, or content fingerprint differs after change | `event_dispatch_id` computation |
| Run appears enqueued but never executes | Job is overdue but still locked by a stale lease, or attempt limit reached | Redis lease and attempts sets, exhausted vs active states |
| Replay of an update does nothing | Existing workflow run was reused and may still be running | `workflow_run_id_for_event` reuse logic |
| Condition silently returns no match | Restricted field or hidden related record prevented match | Condition permission context and unreadable field logic |
| Expression validation shows syntax or length error | Invalid tokens, unsupported bracket access, or expression too long | Evaluator compilation and parser error codes |
| Frontend reports “Authentication required” or missing validation rules | Missing bearer token or server GraphQL returned missing data | Route auth check and GraphQL deserialization |

Common error categories in this subsystem:

| Category | Examples |
|---|---|
| Dispatch error | Invalid event name, metadata not found, database failure during run creation |
| Queue error | Redis connection/script failure |
| Condition error | Database failure when resolving related records |
| Filter error | Malformed filter value passed forward for evaluation |
| Expression error | Empty expression, too-long expression, bracket access, incomplete parse |

Recommended diagnostic steps:

1. Verify the event name follows the `object.action` pattern and uses a known action.
2. Confirm the workflow version is active and contains a database-event trigger with matching `event_name`.
3. Check whether the event carries an `eventId`; if absent, verify whether the payload changed enough to produce a different fingerprint.
4. Inspect Redis keys under the workflow-run prefix to observe pending, due, attempt, lease, and receipt state.
5. Review workflow run state to distinguish between not started, enqueued, failing, and finished statuses.
6. Validate the condition expression independently using the expression compiler and its descriptor bindings.

**Section sources**
- [dispatcher.rs:46-73](file://rust/crates/server/src/workflow/dispatcher.rs#L46-L73)
- [queue.rs:195-389](file://rust/crates/server/src/workflow/queue.rs#L195-L389)
- [repository.rs:58-140](file://rust/crates/server/src/workflow/repository.rs#L58-L140)
- [evaluator.rs:131-177](file://rust/crates/server/src/workflow/expression/evaluator.rs#L131-L177)

## Conclusion
Wave 7’s workflow trigger system implements a robust, process-wide pipeline for database record events. It parses and matches trigger names, applies permission-scoped conditions, opens idempotent workflow runs, and delegates durable execution to a Redis-backed queue with leases, exponential backoff, attempt limits, and completion receipts. The expression subsystem provides a typed, parser-validated foundation for rule and condition evaluation, while the front-end validation rules settings module exposes GraphQL-backed CRUD operations to configure rules visible to workflow configuration.

The design intentionally partitions responsibilities:

- The dispatcher handles orchestration and identity.
- The repository persists workflow metadata and discovers workspaces and stale jobs.
- The queue owns durability and worker scheduling.
- The trigger and filter modules define matching and predicate logic.
- The condition service enforces security boundaries for related-data reads.
- The expression subsystem provides reusable, validated evaluation primitives.
- The frontend integration displays rule configuration data without tightly coupling to server internals.

Future extension points consistent with the current architecture include cron, manual, and webhook triggers; consumer workers that claim and execute queued jobs; richer step orchestration over the workflow steps declared by the loaded workflow definition; and expanded condition functions.

[No sources needed since this section summarizes without analyzing specific files]