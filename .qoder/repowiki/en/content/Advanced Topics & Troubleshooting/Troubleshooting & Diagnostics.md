# Troubleshooting & Diagnostics

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [KNOWN_ISSUES.md](file://rust/KNOWN_ISSUES.md)
- [PERFORMANCE.md](file://rust/PERFORMANCE.md)
- [smtp-sink.py](file://rust/tools/smtp-sink.py)
- [error.rs](file://rust/crates/core/src/error.rs)
- [health.rs](file://rust/crates/server/src/routes/health.rs)
- [middleware.rs](file://rust/crates/server/src/auth/middleware.rs)
- [error.rs](file://rust/crates/server/src/auth/error.rs)
- [sender.rs](file://rust/crates/server/src/email/sender.rs)
- [worker.rs](file://rust/crates/server/src/email/worker.rs)
- [registry.rs](file://rust/crates/server/src/events/registry.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [client.rs](file://rust/crates/front-core/src/client.rs)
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
10. [Appendices](#appendices)

## Introduction
This document provides a practical troubleshooting and diagnostic guide for Nudge, focusing on production-ready investigation workflows for authentication, database connectivity, workspace access, API requests, email delivery, event streaming, and query execution. It explains how to read structured logs, analyze GraphQL responses, use the SMTP sink, profile database queries, and work through stack traces and state inspection without inspecting internal code.

Nudge is an Rust-based server that uses Postgres and Redis, exposes REST, GraphQL, and metadata endpoints, and includes authentication, multi-workspace isolation, events, email, webhooks, and file storage. The health endpoint, structured error types, Redis-backed queues, and tracing integration form the backbone of observability.

**Section sources**
- [README.md:1-207](file://README.md#L1-L207)

## Project Structure
The system relevant to diagnostics lives across a small set of clearly separated layers:

- Server runtime and HTTP surface
- Authentication and session handling
- Database and Redis health checks
- Email sending and queue processing
- Events and live streaming
- Metadata and GraphQL handler layer
- Frontend client library
- Tooling such as the SMTP sink

```mermaid
graph TB
  FE["Frontend<br/>Leptos UI"] --> GH["GraphQL /metadata + /graphql"]
  FE --> RH["Health endpoint"]
  GH --> AuthMw["Auth middleware"]
  GH --> MetaApi["Metadata API handlers"]
  MetaApi --> QE["Query runner"]
  QE --> DB["Postgres"]
  QE --> RP["Redis queues"]
  EMW["Email worker"] --> RP
  EMS["Email sender"] --> STMP["SMTP or logger driver"]
  RH --> DB
  RH --> RP
```

**Diagram sources**
- [health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [handlers.rs:1-200](file://rust/crates/server/src/metadata/api/handlers.rs#L1-L200)
- [sender.rs:1-200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [worker.rs:1-200](file://rust/crates/server/src/email/worker.rs#L1-L200)
- [client.rs:1-200](file://rust/crates/front-core/src/client.rs#L1-L200)

## Core Components
The components most often involved in troubleshooting are:

| Component | Responsibility | Primary diagnostic signals |
|---|---|---|
| Health endpoint | Probes database and Redis | HTTP status, `ok`, errors, details |
| Authentication middleware | Validates Bearer tokens, session cookies, API keys | Unauthenticated, forbidden, invalid token type |
| Metadata/GraphQL handlers | Dispatch metadata operations | GraphQL `errors` array and operation name |
| Query runner | Executes record find/create/update/search/aggregate | Runner codes such as unknown object or permission denied |
| Email sender and worker | Sends email directly or via Redis queue | SMTP/network errors, queue lease failures, retry behavior |
| Event registry | Manages live event-stream registrations | Principal authorization, stream TTL expiry |
| Core errors and HTTP responses | Wrap environment, migration, IO, SQL, and Redis problems | Tracing errors and user-facing HTTP bodies |

**Section sources**
- [health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [handlers.rs:1-200](file://rust/crates/server/src/metadata/api/handlers.rs#L1-L200)
- [client.rs:1-200](file://rust/crates/front-core/src/client.rs#L1-L200)

## Architecture Overview
The end-to-end request path typically looks like this:

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Api as "Axum server"
  participant Auth as "Authentication middleware"
  participant Meta as "Metadata API handler"
  participant Q as "Query runner"
  participant DB as "Postgres"
  participant R as "Redis"

  Client->>Api: "HTTP request"
  Api->>Auth: "Extract authorization"
  Auth-->>Api: "Auth context or AuthError"
  Api->>Meta: "Dispatch selected operation"
  Meta->>Q: "Run query or mutation"
  Q->>DB: "Execute SQL"
  DB-->>Q: "Row or error"
  Q-->>Meta: "Data or RunnerError"
  Meta-->>Api: "GraphQL ResponsePayload"
  Api-->>Client: "JSON response"
```

**Diagram sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [handlers.rs:1-200](file://rust/crates/server/src/metadata/api/handlers.rs#L1-L200)

## Detailed Component Analysis

### Authentication Failures
Symptoms:
- 401 or 403 HTTP responses from protected routes.
- Frontend clients receive client-side GraphQL errors or generic transport errors.
- API-key or Bearer token usage returns unexpected unauthorized responses.

Root causes traced through the code:
- Missing authorization header.
- Using a session token where only a session cookie is accepted.
- Session not resolved.
- Unsupported or invalid JWT token type.
- API key validation failure.

Recommended investigation steps:
1. Check whether the request carries either a `Bearer` header or a session cookie.
2. For Bearer tokens, verify it is not a session token; session tokens must come from cookies.
3. Inspect JWT payload claims for required fields such as user ID, workspace ID, token type, API key identifiers, agent IDs, impersonation flags, and auth provider values.
4. For API key requests, confirm that the supplied key and its workspace are valid at verification time.
5. In the server logs, search for authentication-related tracing lines, because low-level core errors are logged as internal errors.

Resolution checklist:
- Ensure the correct authorization method: `Authorization: Bearer <JWT>` for API keys or interactive flows, or rely on session cookies for browser flows.
- Regenerate or rotate signing keys if JWT signatures are rejected.
- Validate the token claim structure rather than changing application logic.
- If using impersonation, ensure the flag and principal identity are deliberate and authorized.

```mermaid
flowchart TD
  Start(["Request arrives"]) --> Header["Check Authorization header"]
  Header --> HasHeader{"Has Bearer?"}
  HasHeader -- No --> Cookie["Check session cookie"]
  Cookie --> FoundCookie{"Session token present?"}
  FoundCookie -- No --> DenyMissing["Return unauthenticated"]
  FoundCookie -- Yes --> Resolve["Resolve session payload"]
  HasHeader -- Yes --> RejectSession{"Is session token over bearer?"}
  RejectSession -- Yes --> DenyBadScheme["Reject wrong scheme"]
  RejectSession -- No --> Verify["Verify JWT and extract payload"]
  Verify --> Kind{"Token kind"}
  Kind --> ApiKey["API key requires workspace + key validation"]
  Kind --> WorkspaceAgnostic["Workspace-agnostic may include agent/provided info"]
  Kind --> AccessOrPlayground["Access/playground require userId and workspaceId"]
  ApiKey --> Allow["Build AuthContext"]
  WorkspaceAgnostic --> Allow
  AccessOrPlayground --> Allow
  Resolve --> Parse["Parse token payload"]
  Parse --> Allow
  Allow --> Next["Continue to route handler"]
```

**Diagram sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)

Common authentication errors and their meanings:
- `UNAUTHENTICATED`: Missing header, missing session, or rejected credentials.
- `INVALID_JWT_TOKEN_TYPE`: Token lacks required claims or has an unsupported type.
- `USER_NOT_FOUND`: Credential lookup failed or expired.
- `WORKSPACE_NOT_FOUND`: Request targets a workspace not associated with the authenticated actor.
- `FORBIDDEN_EXCEPTION`: Permission or policy check failed.
- `INTERNAL_SERVER_ERROR`: An unexpected core, SQL, migration, I/O, or Redis error was logged by tracing before wrapping.

**Section sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [error.rs:auth:1-101](file://rust/crates/server/src/auth/error.rs#L1-L101)
- [error.rs:core:1-22](file://rust/crates/core/src/error.rs#L1-L22)

### Database Connection Problems
Symptoms:
- Health endpoint remains healthy but query operations fail.
- Health endpoint begins failing after deployment or configuration changes.
- Startup migrations or pool initialization issues show database errors.

How diagnostics work:
- `/healthz` runs two probes concurrently:
  - A simple scalar query against the Postgres core connection pool.
  - A Redis `PING` over a multiplexed async connection.
- Failures emit tracing errors labeled `database health check failed` or `redis health check failed`.
- Top-level core error types cover `sqlx::Error` and `redis::RedisError`, plus missing environment variables, invalid environment values, migration errors, and general I/O errors.

Investigation workflow:
1. Call `/healthz`.
2. Inspect log entries tagged by the health probe failures.
3. Confirm environment variables for database URLs and Redis URLs.
4. Validate firewall rules, DNS resolution, SSL/TLS options, connection pool sizing, and Postgres readiness.
5. Check migration errors if database errors also appear during setup or upgrades.

Resolution checklist:
- Verify `PG_DATABASE_URL` and other database-related settings.
- Verify `REDIS_URL`.
- Check network policies and port exposure.
- Review migration logs if startup fails.
- Re-examine SQL pool availability after scaling or cluster topology changes.

**Section sources**
- [health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)
- [error.rs:core:1-22](file://rust/crates/core/src/error.rs#L1-L22)

### Workspace Access Errors
Symptoms:
- Requests fail because no workspace is associated with the current identity.
- Workspace-specific metadata, records, views, or permissions cannot be found.
- Operations return workspace-not-found, unknown-object, unknown-column, or permission-denied errors.

Likely causes:
- Wrong workspace scope in the JWT or API key.
- User does not have workspace membership or sufficient role grants.
- Target object/schema was not created or migrated.
- Column or relation names do not match workspace metadata.
- Permission kernel denies access at object, field, or row level.

Investigation workflow:
1. Extract the `workspace_id` from the active token or API key context.
2. Confirm the frontend session resolves to the same workspace.
3. Use the metadata APIs to list objects, fields, views, and roles for that workspace.
4. Reproduce the failing GraphQL operation and capture the exact query and variables.
5. Check whether the object name, column name, relation name, or filter expression exists.
6. Inspect roles, access groups, and permission rules for the target workspace and actor.

Resolution checklist:
- Fix JWT or API key workspace scoping.
- Create or activate the workspace schema.
- Align model definitions with actual queries.
- Adjust roles and access control rules instead of bypassing authorization.

**Section sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [handlers.rs:1-200](file://rust/crates/server/src/metadata/api/handlers.rs#L1-L200)

### API Request Failures
Two main API surfaces exist:

| Surface | Base path | Diagnostic focus |
|---|---|---|
| Metadata API | `/metadata` | Operation dispatch, GraphQL selection projection, input validation |
| Record/query API | `/graphql` | Query complexity limits, unknown objects, relationships, permissions, cursor pagination |

#### GraphQL Error Investigation
Frontend and external clients deserialize standard GraphQL responses containing `data`, optional `errors`, optional `extensions`, and per-error locations. When errors are present, the client library rejects the operation.

Steps:
1. Send the request to `/metadata` or `/graphql`.
2. Inspect the JSON body for the top-level `errors` array.
3. Capture each error’s `message`, `locations`, and `extensions`.
4. Correlate `operationName` in the request with the handler dispatch table.
5. Look for matching server logs with the operation name and actor identity.

Common GraphQL or metadata error categories:
- Validation errors on required inputs.
- Forbidden or unauthenticated operations.
- Unknown metadata fields or operations.
- Invalid workspace or principal context.

**Section sources**
- [client.rs:1-200](file://rust/crates/front-core/src/client.rs#L1-L200)
- [handlers.rs:1-200](file://rust/crates/server/src/metadata/api/handlers.rs#L1-L200)

#### Query Runner Errors
The query runner translates lower-level problems into structured codes such as:
- `UNKNOWN_OBJECT`
- `UNKNOWN_RELATION`
- `UNKNOWN_COLUMN`
- `UNKNOWN_SUB_FIELD`
- `INVALID_QUERY_INPUT`
- `INVALID_PARAMETER`
- `ARGS_CONFLICT`
- `INVALID_ARGS`
- `TOO_COMPLEX_QUERY`
- `RECORD_NOT_FOUND`
- `PERMISSION_DENIED`

These codes carry both a machine-readable message and sometimes a user-friendly hint. Internal database errors fall under a dedicated variant and expose the underlying message.

Investigation workflow:
1. Reproduce the query and record its exact parameters, filters, ordering, grouping, aggregation, and relations.
2. Confirm all referenced objects, columns, composite subfields, and relations exist.
3. Reduce nested joins or aggregations when encountering complexity errors.
4. Verify page arguments and cursors are consistent with limit bounds.
5. Check permissions for reading or mutating the affected rows and objects.

**Section sources**
- [mod.rs:query-runner:1-200](file://rust/crates/server/src/query/runner/mod.rs#L1-L200)

### Email Delivery Issues
Email can be delivered:
- Directly through SMTP.
- Through a Redis-backed worker with bounded attempts, retries, and graceful drain.
- Through the logger driver during development or testing.

Key behaviors:
- Retry count and backoff strategy are configurable through constants.
- Logger driver writes structured output including recipients, sender, subject, text, and HTML content.
- SMTP delivery wraps transport-level errors.
- Worker processes leases from Redis, polls for jobs, prunes stale items periodically, handles shutdown gracefully, and renews leases.

Diagnostic symptoms:
- Emails never arrive even though enqueue succeeds.
- SMTP handshake or TLS errors.
- Missing SMTP host/port.
- Worker appears stopped or not renewing leases.
- Redis connectivity warnings.

Investigation workflow:
1. Determine which driver is configured: logger or SMTP.
2. For logger mode, inspect structured logs under the logger driver target.
3. For SMTP mode, use the SMTP sink tool to intercept messages and validate encoding, headers, and data segments.
4. Verify Redis availability and worker installation.
5. Watch for queue lease acquisition failures and worker restarts.
6. Confirm SMTP credentials, hostname, port, TLS settings, and trusted certificates.

```mermaid
flowchart TD
  Start(["Email send requested"]) --> Driver{"Driver?"}
  Driver -- Logger["Logger driver"] --> LogOut["Write message fields to structured logs"]
  Driver -- SMTP["SMTP driver"] --> Send["Connect and send through SMTP transport"]
  Send --> Result{"Success?"}
  Result -- Yes --> Done(["Done"])
  Result -- No --> RetryCount{"Attempts left?"}
  RetryCount -- Yes --> Backoff["Compute exponential jittered backoff"]
  Backoff --> Send
  RetryCount -- No --> Failed["Return last SMTP/send error"]
  QueueMode["Worker mode"] --> Lease["Acquire Redis lease"]
  Lease --> Claim["Claim job"]
  Claim --> Deliver["Send email with retry delay function"]
  Deliver --> Prune["Prune stale queue items"]
```

**Diagram sources**
- [sender.rs:1-200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [worker.rs:1-200](file://rust/crates/server/src/email/worker.rs#L1-L200)

Common SMTP and email symptoms:
- Missing SMTP options: host and port must be provided when using the SMTP driver.
- Network refusal or TLS handshakes failing: verify SMTP server reachability and certificate trust.
- Messages queued but not delivered: check Redis connectivity, worker lease status, queue pruning, and shutdown drain.
- Repeated retries: expected under exponential backoff unless the underlying error is permanent.

**Section sources**
- [sender.rs:1-200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [worker.rs:1-200](file://rust/crates/server/src/email/worker.rs#L1-L200)

### Event Stream and Live Updates
Symptoms:
- Real-time updates do not appear on the dashboard.
- Streams close unexpectedly.
- Cross-origin or cross-workspace subscriptions are rejected.

Relevant mechanics:
- Event-stream principals are derived from auth context and include user workspace, API key, user identity, and application identity.
- Streams are scoped by workspace and a unique event stream identifier.
- Stream registration checks principal authorization before creating or sharing receivers.
- Streams expire after a TTL interval; idle streams are pruned.
- Adding and removing queries from a stream goes through the metadata API’s event-stream helpers.

Investigation workflow:
1. Confirm the client opens an event stream with a non-empty event stream ID.
2. Validate that the client principal matches existing registrations.
3. Check stream expiration relative to refresh intervals.
4. Inspect metadata API calls used to add or remove queries.
5. Trace principal-based access decisions in the registry.

**Section sources**
- [registry.rs:1-200](file://rust/crates/server/src/events/registry.rs#L1-L200)
- [handlers.rs:1-200](file://rust/crates/server/src/metadata/api/handlers.rs#L1-L200)

### Frontend Client-Side Errors
The frontend client models several failure modes:
- Network request failures.
- Invalid JSON response.
- GraphQL response containing one or more errors.
- Missing data in GraphQL response.
- Transport or SSE failures.
- Browser-specific transport issues.
- HTTP status and response message.
- Invalid base URL.

Diagnostics:
- Capture the network request, including endpoint and query variables.
- Inspect the full GraphQL response, especially `errors`.
- Confirm the base URL is absolute and starts with `http://` or `https://`.
- Distinguish between transport-level and GraphQL-layer failures.

**Section sources**
- [client.rs:1-200](file://rust/crates/front-core/src/client.rs#L1-L200)

## Dependency Analysis
High-level diagnostic dependencies:

```mermaid
graph LR
  Middleware["Auth middleware"] --> Jwt["JWT verification"]
  Middleware --> Sessions["Session resolution"]
  Handlers["Metadata handlers"] --> Queries["Query runner"]
  Queries --> Sql["Postgres via sqlx"]
  Sender["Email sender"] --> Smtp["SMTP transport"]
  Sender --> Logger["Logger driver"]
  Worker["Email worker"] --> RedisQueue["Redis queue"]
  Health["Health endpoint"] --> Sql
  Health --> Redis
```

**Diagram sources**
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [handlers.rs:1-200](file://rust/crates/server/src/metadata/api/handlers.rs#L1-L200)
- [sender.rs:1-200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [worker.rs:1-200](file://rust/crates/server/src/email/worker.rs#L1-L200)
- [health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)

Key observations:
- Authentication failures usually occur early, before heavy database or metadata work.
- Email delivery introduces three observable systems: application logs, Redis, and SMTP.
- GraphQL failures may originate from validation, authorization, query runner codes, or downstream SQL errors.
- Health endpoint isolates connectivity concerns versus application-level failures.

## Performance Considerations
Use the performance guidance before optimizing infrastructure or code:

- Always compare release builds. Debug builds are not comparable.
- Measure backend p50/p95/p99 latency, throughput, error rate, CPU, RSS, database time, and pool saturation.
- Count N+1 queries and collect `EXPLAIN (ANALYZE, BUFFERS)` for problematic paths.
- Monitor queue latency, worker throughput, and retry behavior for email and webhooks.
- Track frontend WASM size, initialization time, long lists, layout shifts, DOM mutations, animation frame timing, and duplicate network requests.

Current known overlay and metadata concerns:
- Dialog and Popover listeners may multiply per instance.
- Record index/show load object, view, and field metadata in multiple requests per page, without shared cross-route cache in the front-end path described.
- Icon catalog embedding increases bundle completeness and potentially size.

Recommendations:
- Establish baselines with a fixed binary/build, dataset, hardware, concurrency, command, and date.
- Attribute any regression to recent changes before applying speculative optimizations.
- Prefer visibility into what is measured before assuming listener or icon-bundle changes are safe.

**Section sources**
- [PERFORMANCE.md:1-59](file://rust/PERFORMANCE.md#L1-L59)

## Troubleshooting Guide

### Step-by-step Common Issue Resolution

#### Authentication Failures
1. Identify whether the failure is missing authentication or insufficient privileges.
2. For browser flows, check session cookie presence and validity.
3. For programmatic flows, verify the `Authorization` header contains `Bearer <token>`.
4. Decode the JWT payload and ensure required claims match the intended token type.
5. If using API keys, confirm key identity and workspace association.
6. Search logs for `unauthenticated`, `invalid_jwt_token_type`, and internal database/tracing lines.

Errors to map:
- `UNAUTHENTICATED` → Missing or rejected credentials.
- `INVALID_JWT_TOKEN_TYPE` → Malformed or incompatible token claim structure.
- `USER_NOT_FOUND` / `WORKSPACE_NOT_FOUND` → Identity or workspace mismatch.
- `FORBIDDEN_EXCEPTION` → Insufficient roles or permission rules.

#### Database Connection Problems
1. Run `curl http://127.0.0.1:3000/healthz` or the equivalent deployed health address.
2. Inspect tracing logs for `database health check failed`.
3. Confirm database URLs, credentials, timeouts, TLS configuration, and pool limits.
4. Restart the service after correcting configuration and verify connectivity.
5. If migration-related SQL errors appear, examine migration history and target database version.

#### Workspace Access Errors
1. Verify the effective `workspace_id` associated with the request.
2. List available metadata and records within that workspace.
3. Reproduce the failing operation and compare names in the request to actual schema metadata.
4. Fix object, column, relation, or filter naming issues.
5. Adjust role assignments and permission settings if access is intentionally blocked.

#### API Request Failures
1. Capture the exact endpoint: `/metadata` for metadata operations or `/graphql` for records.
2. Save the request body, operation name, and variables.
3. Inspect `errors`, their messages, and locations.
4. Check for validation, unknown object/column/relation, complexity, or permission failures.
5. Compare with successful baseline requests when possible.

#### Email Delivery Failures
1. Set SMTP sink to verify SMTP exchange independently of the real mail server.
2. Configure the server logger or SMTP driver as appropriate.
3. Verify Redis availability for queued delivery workers.
4. Watch for lease acquisition, renewal, and prune failures.
5. Resolve SMTP connectivity, authentication, or TLS errors.
6. After fixing the root cause, verify that retries do not mask intermittent infrastructure issues.

### Log Analysis Techniques

#### Structured Logs
Key tracing points:
- Core errors from environment, database, Redis, migration, and I/O.
- Database and Redis health check failures.
- Database and authentication mapping errors converted into internal responses.
- Email senders logging logger-driver payloads.
- Email worker queue connect, lease, prune, and delivery failures.
- Health report generation for operational automation.

Suggested log search keywords:
- `database health check failed`
- `redis health check failed`
- `unexpected error`
- `database error`
- `the email delivery queue connection failed`
- `the email delivery worker lease failed`
- `pruning the email delivery queue failed`

#### Event Trace Debugging
- Confirm event stream ID is non-empty.
- Check principal-based authorization: user workspace, API key, user identity, or application identity.
- Validate stream TTL refresh and expiration behavior.
- Verify metadata API calls that register or deregister queries.

#### Performance Bottleneck Identification
- Measure end-to-end request latency for the critical path: authentication, metadata load, query execution, rendering.
- Compare backend benchmark scenarios when available, remembering these reference numbers are historical and should be remeasured.
- Isolate frontend metrics separately: WASM initialization, long tasks, memory, network waterfalls, and redundant requests.

### Diagnostic Tools Usage

#### SMTP Sink Testing
The SMTP sink is a minimal local SMTP emulator that:
- Lists on a configurable host and port.
- Accepts standard SMTP commands.
- Logs commands and message data to a file.
- Prints process-start logs indicating listening address and log destination.

Environment variables:
- `SMTP_SINK_LOG`: Append log file path.
- `SMTP_SINK_HOST`: Bind host, default `127.0.0.1`.
- `SMTP_SINK_PORT`: Bind port, default `2525`.

Usage pattern:
1. Start the sink.
2. Point Nudge SMTP settings to the sink host and port.
3. Trigger password reset, invitation, verification, or notification emails.
4. Inspect the log file for command transcripts and message sections.
5. Confirm SMTP handshake, AUTH behavior, and DATA segment if enabled by the server configuration.

Notes:
- Each connection is handled in a thread per the sink implementation.
- The sink responds generically for most SMTP commands; focus on traffic patterns and received message content.
- It is useful to validate protocol-level success independent of a real SMTP server.

**Section sources**
- [smtp-sink.py:1-80](file://rust/tools/smtp-sink.py#L1-L80)

#### GraphQL Query Analysis
For `/metadata`:
- Use operation names such as `objects`, `fields`, `views`, `viewFields`, `viewFilters`, `viewSorts`, `object`, `field`, `currentUser`, `webhooks`, and related mutation names visible in the dispatch table.
- Validate input arguments for required fields and permitted value shapes.
- Inspect projection results with the minimal selection needed to reproduce the issue.

For `/graphql`:
- Start with `findOne` and `findMany` against known objects.
- Add filters, ordering, grouping, aggregates, and nested relations incrementally.
- Check complexity limits and pagination cursors when queries grow.

#### Database Query Profiling
- Collect PGO or EXPLAIN plans for hot queries identified in slow GraphQL or metadata operations.
- Look for missing indexes, full-table scans, expensive expressions, and unnecessary nested relations.
- Inspect connection pool saturation when concurrent high-cardinality queries spike.

### Error Investigation Workflows

#### Stack Trace Analysis
Because many low-level errors are wrapped into user-facing responses, start from the user-visible error and trace inward:
- Client error → GraphQL error → Metadata handler or query runner → SQL or Redis error → Core error.
- For authentication, distinguish between client transport errors and server authentication response bodies.
- For email, distinguish sender errors from worker queue errors.

Recommended order:
1. Capture client-side error type and message.
2. Inspect server HTTP status and response body.
3. Search server logs by correlation identifiers where available.
4. Narrow to component subsystems: auth, database, Redis, metadata, query, email, events.
5. Apply targeted fixes rather than broad log volume increases.

#### Request Tracing
For GraphQL and metadata requests:
- Correlate operation name, workspace ID, user identity, and principal type.
- Trace request lifecycle from routing, through auth, into metadata dispatch, then query execution.

For API key vs session flows:
- Confirm the chosen flow matches the client architecture.
- Avoid mixing session tokens over bearer authorization.
- Validate that API keys resolve correctly at request time.

#### State Inspection Methods
- Health endpoint: database and Redis readiness.
- Email worker installation and shutdown signals.
- Event stream principal and TTL behavior.
- Metadata object, field, and view existence.
- Role and permission assignments tied to workspace and actor identities.

### Known Limitations and Workarounds

#### Critical Correctness and Security
- Transactional email delivery uses Redis queuing with leasing and bounded attempts; parity tests use isolated Redis 7, but live SMTP delivery parity is explicitly unmeasured.
- Webhook delivery uses a Redis queue; enqueue/retry/deduplication/lease fencing passed against isolated Redis 7, but live failover, receipt expiry, and reference delivery parity remain unmeasured.
- Existing UI evidence may contain stale or mis-routed captures and should not be treated as authoritative parity proof.

Workarounds:
- Treat email and webhook reliability as area requiring careful production validation.
- Instrument external dependency response rates and retry outcomes.
- Do not treat UI parity JSON alone as complete evidence.

#### Frontend Gaps
- Some visual and behavioral parity remains open, including authenticated side-by-side visual parity, groups, aggregates, drag-and-drop, authenticated record search, permission-gated command menu, members/settings pages, and comprehensive live storage-provider coverage.
- A previous metadata null-response behavior is fixed for some fields, but unresolved nested fields can still fail silently into empty metadata sets.

Workarounds:
- Check every unsupported frontend feature individually.
- Guard against metadata selection gaps by ensuring nested fields are bound.
- Test storage drivers under failure conditions.

#### Data and Cleanup Restrictions
- Test fixtures and probes may block clean measurements.
- Database destruction requires approval.

Workarounds:
- Obtain explicit approval before deleting test data or databases.
- Avoid destructive cleanup in production environments.

**Section sources**
- [KNOWN_ISSUES.md:1-55](file://rust/KNOWN_ISSUES.md#L1-L55)

## Conclusion
Effective troubleshooting in Nudge relies on combining the health endpoint, structured logs, authentication context, GraphQL diagnostics, Redis-backed queue inspection, SMTP sink testing, and disciplined performance measurement. Start with the simplest observable: HTTP status and health. Then follow the chain from authentication and workspace identity through metadata and query execution into database and Redis. Use the SMTP sink to separate SMTP transport problems from application queuing issues, and always correlate frontend errors with server-side event traces. Treat the documented limitations as active areas requiring validation rather than guarantees, and avoid large-scale configuration changes until current baselines are established and stable.

## Appendices

### Quick Reference: Where Errors Appear

| Area | Where to look | Typical indicator |
|---|---|---|
| Connectivity | `/healthz` and logs | `database health check failed`, `redis health check failed` |
| Authentication | Auth middleware and response body | `UNAUTHENTICATED`, `INVALID_JWT_TOKEN_TYPE`, `USER_NOT_FOUND`, `WORKSPACE_NOT_FOUND`, `FORBIDDEN_EXCEPTION` |
| Workspace model | Metadata endpoints | Unknown object/column/relation/subfield |
| Queries | GraphQL/REST responses and query runner errors | Complexity too high, invalid arguments, record not found, permission denied |
| Email | Sender logs and SMTP sink | Missing SMTP options, network/transport errors, lease/connection failures |
| Event streams | Registry and metadata stream helpers | Principal authorization, empty stream ID, TTL expiry |
| Frontend | Client library and network tab | HTTP status, GraphQL `errors`, missing data, transport/SSE failure |

**Section sources**
- [health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)
- [middleware.rs:1-150](file://rust/crates/server/src/auth/middleware.rs#L1-L150)
- [error.rs:auth:1-101](file://rust/crates/server/src/auth/error.rs#L1-L101)
- [mod.rs:query-runner:1-200](file://rust/crates/server/src/query/runner/mod.rs#L1-L200)
- [sender.rs:1-200](file://rust/crates/server/src/email/sender.rs#L1-L200)
- [worker.rs:1-200](file://rust/crates/server/src/email/worker.rs#L1-L200)
- [registry.rs:1-200](file://rust/crates/server/src/events/registry.rs#L1-L200)
- [client.rs:1-200](file://rust/crates/front-core/src/client.rs#L1-L200)
- [smtp-sink.py:1-80](file://rust/tools/smtp-sink.py#L1-L80)
- [KNOWN_ISSUES.md:1-55](file://rust/KNOWN_ISSUES.md#L1-L55)
- [PERFORMANCE.md:1-59](file://rust/PERFORMANCE.md#L1-L59)