# Production Deployment

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [.github/workflows/ci.yml](file://./.github/workflows/ci.yml)
- [rust/crates/core/src/config.rs](file://rust/crates/core/src/config.rs)
- [rust/crates/core/src/error.rs](file://rust/crates/core/src/error.rs)
- [rust/crates/server/src/main.rs](file://rust/crates/server/src/main.rs)
- [rust/crates/server/src/routes/health.rs](file://rust/crates/server/src/routes/health.rs)
- [rust/crates/server/src/throttler/mod.rs](file://rust/crates/server/src/throttler/mod.rs)
- [rust/crates/server/src/api_rate_limit/mod.rs](file://rust/crates/server/src/api_rate_limit/mod.rs)
- [rust/crates/server/src/api_rate_limit/middleware.rs](file://rust/crates/server/src/api_rate_limit/middleware.rs)
- [rust/crates/server/src/webhook/queue.rs](file://rust/crates/server/src/webhook/queue.rs)
- [rust/crates/server/src/webhook/rate_limit.rs](file://rust/crates/server/src/webhook/rate_limit.rs)
- [rust/crates/server/src/webhook/service.rs](file://rust/crates/server/src/webhook/service.rs)
- [rust/infra/Dockerfile](file://rust/infra/Dockerfile)
- [rust/infra/docker-compose.prod.yml](file://rust/infra/docker-compose.prod.yml)
- [rust/infra/docker-compose.yml](file://rust/infra/docker-compose.yml)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Global Rate Limiting
6. Per-Workspace Webhook Delivery and Rate Limiting
7. Detailed Component Analysis
8. Dependency Analysis
9. Performance Considerations
10. Troubleshooting Guide
11. Conclusion
12. Appendices

## Introduction
This document describes production deployment for Nudge CRM using Docker and the provided production compose file. Nudge consists of a Rust server, a Postgres 16 database, Redis 7, and a statically served Leptos UI. The repository contains a multi-stage Docker build and a production-oriented `docker-compose.prod.yml` that connects all services. This guide explains container architecture, environment configuration, deployment topologies, scaling, backup, health checks, monitoring hooks, security hardening, performance tuning, rollback strategy, and maintenance operations. It also documents webhook delivery, Redis-backed queuing, global API rate limiting, per-workspace webhook call throttling, retry behavior, and CI test gates that expose the expected production dependency model.

## Project Structure
The production deployment is centered around three primary files:
- A multi-stage Dockerfile that builds the Rust server binary in a builder image and runs it with a minimal runtime image.
- A production compose file that launches Postgres, Redis, and the Nudge server.
- A development compose file used during local quick-start workflows but not intended as production configuration.

```mermaid
graph TB
    subgraph "Host"
        Compose["Docker Compose Runtime"]
        Proxy["Optional Reverse Proxy<br/>nginx / Caddy / Cloudflare"]
    end

    subgraph "Nudge Network"
        DB["PostgreSQL 16"]
        Cache["Redis 7"]
        Server["Nudge Server<br/>port 3000"]
        Storage["Host Volume<br/>nudge file storage"]
    end

    Proxy -->|"HTTPS termination"<br/>HTTP 3000| Server
    Server -->|"TCP 5432"<br/>PG_DATABASE_URL"| DB
    Server -->|"TCP 6379"<br/>REDIS_URL"| Cache
    Storage <---> Server
```

**Section sources**
- [rust/infra/Dockerfile:1-20](file://rust/infra/Dockerfile#L1-L20)
- [rust/infra/docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)
- [rust/infra/docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)
- [README.md:100-160](file://README.md#L100-L160)

## Core Components
Nudge's production surface area consists of:

- **Nudge Server**  
  A compiled Rust application exposing HTTP, GraphQL, and REST endpoints on an internal port, usually 3000. It initializes configuration from environment variables, connects to Postgres and Redis, applies core schema migrations, and installs background workers for email delivery, webhook dispatching, session cleanup, upload cleanup, workspace migration deferrals, and optional standard-object index backfill.

- **PostgreSQL 16**  
  Provides relational storage. Each deployment uses the default database created through the compose service. Core schema migrations run automatically at startup.

- **Redis 7**  
  Provides caching, queue-based email delivery, webhook dispatch, per-workspace token-bucket rate limiting, session-related data where applicable, and shared global and webhook rate-limit state.

- **Local File Storage**  
  Mounted into the Nudge server container through a named volume at `/var/lib/nudge-storage`. The environment variable `STORAGE_LOCAL_PATH` configures this location; it defaults to the same path inside the runtime image.

- **Health Endpoint**  
  An HTTP route returns a structured health report and validates both Postgres connectivity and Redis PING responsiveness. Logging emits errors if either backend becomes unreachable, but the response can still succeed depending on routing logic.

**Section sources**
- [rust/crates/server/src/main.rs:15-117](file://rust/crates/server/src/main.rs#L15-L117)
- [rust/crates/server/src/routes/health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)
- [rust/infra/Dockerfile:1-20](file://rust/infra/Dockerfile#L1-L20)
- [rust/infra/docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)

## Architecture Overview
The deployed topology follows a single-server model by default. Nudge's server listens on a TCP socket inside its container, and Docker publishes that port when running through the production compose file. Postgres stores persistent data via a named volume, while uploaded files are persisted under a separate named volume mounted into the server container. Redis holds transient state, caches queue items, enforces global API rate limits, and coordinates per-workspace webhook delivery.

```mermaid
sequenceDiagram
    participant Client as "Browser or API Client"
    participant Proxy as "Reverse Proxy (optional)"
    participant Server as "Nudge Server"
    participant Postgres as "PostgreSQL 16"
    participant Redis as "Redis 7"

    Client->>Proxy: Request over HTTPS
    Proxy-->>Client: TLS response

    alt With proxy
        Proxy->>Server: Forwarded HTTP request
    else Direct access
        Client->>Server: HTTP request to port 3000
    end

    Server->>Postgres: Query for application data
    Postgres-->>Server: Rows or error
    Server->>Redis: Cache, queue, rate limit, or admission operation
    Redis-->>Server: Response

    Server-->>Client: JSON or web response
```

**Section sources**
- [rust/infra/docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)
- [rust/crates/server/src/main.rs:15-117](file://rust/crates/server/src/main.rs#L15-L117)
- [rust/crates/server/src/routes/health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)

## Global Rate Limiting
Nudge implements a shared Redis-backed, token-bucket throttler for globally metering authenticated API requests. Every GraphQL and REST entry point passes through a middleware that resolves authentication context, derives spenders, consumes tokens against short and long bucket windows, and optionally tracks application spenders across workspaces.

### Shared Throttler Model
The shared throttler lives in the server's `throttler` module. Its Redis script executes atomically in Redis and reads a per-key token count and last-refill timestamp, refills tokens proportionally by elapsed time, calculates how many tokens can be admitted across multiple buckets, and updates bucket state only on success.

Key concepts:

| Concept | Meaning |
|---|---|
| Token bucket | Per-key counter holding available tokens, plus the timestamp of the last refill |
| Burst | Maximum number of tokens allowed at any instant |
| Refill per window | Number of tokens added over one window |
| Window | Bucket time period, expressed in milliseconds internally but seconds in bucket keys |
| Spender type | Distinguishes API-key spenders and application spenders |
| Counter scope | Either per-workspace or cross-workspace accounting |
| Partial admission | Whether a request may consume fewer tokens than requested when some buckets exhaust |
| Retry-After | Estimated milliseconds until enough tokens are replenished |

Bucket keys use the prefix `token-bucket:` and include scope, resource type, operation type, spender type, spender identity, and window length. For absent or unknown spenders, the identifier `-` is used.

```mermaid
flowchart TD
    A["Request arrives"] --> B["Resolve AuthContext"]
    B --> C{"Authenticated<br/>and workspace-scoped?"}
    C -->|No| F["Skip rate limiting"]
    C -->|Yes| D["Derive spenders"]
    D --> E{"Any spenders?"}
    E -->|No| F["Skip rate limiting"]
    E -->|Yes| G["Connect to Redis"]
    G --> H["Build speed buckets"]
    H --> I["Consume tokens"]
    I --> J{"Admitted?"}
    J -->|Yes| K["Run handler"]
    J -->|No| L["Return denial with Retry-After"]
    G -.-> R["Redis unavailable"]
    R --> M["Return 503 Service Unavailable"]
```

**Section sources**
- [rust/crates/server/src/throttler/mod.rs:14-200](file://rust/crates/server/src/throttler/mod.rs#L14-L200)
- [rust/crates/server/src/api_rate_limit/mod.rs:50-229](file://rust/crates/server/src/api_rate_limit/mod.rs#L50-L229)
- [rust/crates/server/src/api_rate_limit/middleware.rs:49-115](file://rust/crates/server/src/api_rate_limit/middleware.rs#L49-L115)

### Global API Surface Middleware
Global rate limiting is implemented as Axum middlewares attached to GraphQL and REST entry points. The middleware:

1. Parses authentication from request parts.
2. Skips rate limiting when authentication cannot be parsed or no workspace context is present.
3. Derives spenders from the auth context.
4. Skips rate limiting when no spenders apply.
5. Acquires a multiplexed Redis connection before performing any rate-limit check.
6. Rejects requests immediately with a surface-specific 503 response if the Redis connection fails or the bucket lookup fails.
7. Denies requests with a surface-specific denied response when all applicable buckets are exhausted.
8. Otherwise delegates to the downstream handler.

| Surface | Denied response behavior |
|---|---|
| GraphQL | Returns a GraphQL error extension carrying rate-limit details such as code, kind, scope, budget values, remaining capacity, period unit, and `retryAfterMs` |
| REST | Returns status `429 Too Many Requests`, `Retry-After`, and related rate-limit headers along with a body containing the rate-limit result |

When Redis is unavailable or the bucket query fails, both surfaces return a 503 Service Unavailable rather than allowing the request to proceed. This makes Redis a hard dependency for these protected surfaces.

### Spenders and Scoped Buckets
For API-key spenders, every request is measured against two short-term and long-term token buckets scoped per workspace. Application spenders are metered against a cross-workspace bucket keyed by the application universal identifier, but only when the token represents application identity without per-user identity.

| Spender type | Scope | Bucket dimensions |
|---|---|---|
| API key | Per workspace | Workspace, API, API_REQUEST, apiKey, absent-spender marker, configured window |
| Application | Cross workspace | Universal application identifier, API, API_REQUEST, application, absent-spender marker, configured window |

Test fixtures show that short-term buckets normally operate around a 30-second window with lower limits, while long-term and application-level limits provide broader caps. The test coverage confirms:
- API-key requests share one counter per workspace.
- Different workspaces keep separate budgets.
- Application spenders receive their own cross-workspace quota.
- Calls without applicable spenders bypass the limiter.

### Configuration
Every global API rate limit parameter is read from process environment variables by the configuration parser:

| Environment variable | Default | Meaning |
|---|---:|---|
| `API_RATE_LIMITING_SHORT_TTL_IN_MS` | `1000` | Short-term window duration |
| `API_RATE_LIMITING_SHORT_LIMIT` | `100` | Short-term burst/refill limit |
| `API_RATE_LIMITING_LONG_TTL_IN_MS` | `60000` | Long-term window duration |
| `API_RATE_LIMITING_LONG_LIMIT` | `100` | Long-term burst/refill limit |
| `APPLICATION_API_RATE_LIMITING_TTL_IN_MS` | `60000` | Application-tier window duration |
| `APPLICATION_API_RATE_LIMITING_LIMIT` | `500` | Application-tier burst/refill limit |

The application exposes these values as `Config` fields and converts them into per-surface `ApiRateLimitSettings`. When no value is present for an integer variable, negative values are rejected as invalid configuration. Duration-like values support plain seconds and durations ending in `s`, `m`, `h`, or `d`.

### Operational Guidance
- Tune short and long window sizes according to client concurrency patterns.
- Set the short limit to cap bursty spikes from individual clients or API keys.
- Set the long limit to protect overall throughput and database load.
- Reserve higher application limits for system-to-system automation while ensuring those accounts cannot overwhelm shared infrastructure.
- Monitor Redis latency; high-latency rate-limit calls add round-trip overhead because admission happens synchronously before the handler runs.
- Watch for 503 responses caused by Redis unavailability and create alerts for API-rate-limit backend failures.
- Use reverse-proxy metrics and application logs for denied-request analysis, retry-after trends, and consumer throttling visibility.

**Section sources**
- [rust/crates/server/src/throttler/mod.rs:14-200](file://rust/crates/server/src/throttler/mod.rs#L14-L200)
- [rust/crates/server/src/throttler/mod.rs:201-329](file://rust/crates/server/src/throttler/mod.rs#L201-L329)
- [rust/crates/server/src/api_rate_limit/mod.rs:50-229](file://rust/crates/server/src/api_rate_limit/mod.rs#L50-L229)
- [rust/crates/server/src/api_rate_limit/middleware.rs:25-115](file://rust/crates/server/src/api_rate_limit/middleware.rs#L25-L115)
- [rust/crates/core/src/config.rs:79-114](file://rust/crates/core/src/config.rs#L79-L114)
- [rust/crates/core/src/config.rs:131-178](file://rust/crates/core/src/config.rs#L131-L178)
- [rust/crates/server/src/api_rate_limit/middleware.rs:534-716](file://rust/crates/server/src/api_rate_limit/middleware.rs#L534-L716)

## Per-Workspace Webhook Delivery and Rate Limiting
Webhook delivery extends Nudge's Redis usage with a bounded-concurrency job queue, exponential-retry scheduling, per-workspace rate limiting, and deterministic outcome tracking.

### Concurrency Model
The webhook dispatcher starts four worker processes:
- `WEBHOOK_DELIVERY_WORKER_COUNT = 4`

Each worker repeatedly:
- Connects to Redis and reconnects with a 1-second delay after failed connections.
- Claims due jobs with lease tokens and a 30-second lease.
- Admits events through the workspace-level webhook rate limiter.
- Dispatches actual HTTP delivery attempts.
- Finishes successful deliveries, retries failed ones with exponential backoff, or discards unretryable results.

```mermaid
flowchart TD
    Start(["WebhookDispatcher::run()"]) --> Spawn["Spawn 4 workers"]
    Spawn --> Loop{"Worker loop"}
    Loop --> Claim["Claim next due job<br/>lease 30s"]
    Claim --> Success{"Job claimed?"}
    Success -->|No| Sleep["sleep 250ms"]
    Success -->|Yes| RateLimit["Admit event count"]
    RateLimit --> Execute["Call webhook URL"]
    Execute --> Outcome{"Success?"}
    Outcome -->|Yes| Finish["Finish delivery"]
    Outcome -->|No| Retry{"Retryable and under limit?"}
    Retry -->|Yes| Backoff["Release with exponential delay up to 60s"]
    Retry -->|No| Discard["Discard job"]
    Finish --> Loop
    Backoff --> Loop
    Discard --> Loop
    Sleep --> Loop
```

**Section sources**
- [rust/crates/server/src/webhook/service.rs:219-533](file://rust/crates/server/src/webhook/service.rs#L219-L533)
- [rust/crates/server/src/webhook/queue.rs:15-21](file://rust/crates/server/src/webhook/queue.rs#L15-L21)

### Redis Queue Keys and Job State
All queued webhook operations share the prefix:
- `nudge:webhook:delivery:v1`

Scheduling and durability constants:

| Symbol | Value | Meaning |
|---|---|---|
| Prefix | `nudge:webhook:delivery:v1` | Base Redis namespace |
| Poll interval | `250 ms` | Interval between unsuccessful claim attempts |
| Lease | `30000 ms` | Worker claim lifetime |
| Receipt TTL | `7 days` | Completion receipt retention |
| Max attempts | `4` | Delivery attempt cap |
| Initial retry delay | `1000 ms` | First retry base delay |
| Max retry delay | `60000 ms` | Retry delay cap |

Queue semantics include duplicate prevention, scheduled retry timestamps, active lease state, completion receipts, and discard paths that avoid leaving stale active entries.

### Redis Backend Failure Behavior
A failing Redis connection when delivering webhook events is logged but does not stop the worker:
- Connection failures cause the worker to reconnect after 1 second and continue polling.
- Claim failures break out of the inner claim loop and return to reconnection handling.
- If the workspace rate-limiter Redis call itself fails, the delivery batch is dropped entirely and zero events are dispatched, with an error log indicating the unavailable speed bucket.
- Successful deliveries finish jobs; failed deliveries schedule retries unless maximum attempts are reached.

```mermaid
stateDiagram-v2
    [*] --> Pending: Enqueue
    Pending --> Active: Claim succeeds\nlease token held
    Active --> Pending: Release for retry\nwith delay until timestamp
    Active --> Completed: Finish succeeds
    Active --> Discarded: Discard succeeds\nor max attempts reached
    Completed --> [*]
    Discarded --> [*]
```

**Section sources**
- [rust/crates/server/src/webhook/queue.rs:1-115](file://rust/crates/server/src/webhook/queue.rs#L1-L115)
- [rust/crates/server/src/webhook/service.rs:482-533](file://rust/crates/server/src/webhook/service.rs#L482-L533)

### Per-Workspace Webhook Call Rate Limiting
Before attempting delivery, the dispatcher admits webhook events through the shared token-bucket throttler. Defaults:
- `WEBHOOK_CALL_RATE_LIMITING_LIMIT = 60`
- Window: `WEBHOOK_CALL_RATE_LIMITING_TTL_IN_MS = 60000 ms`
- Key includes workspace scope and maps WEBHOOK to WEBHOOK_CALL.
- Partial admission is permitted; events are sliced to the admitted count.

When a workspace exceeds the allowed call count:
- Excess prepared webhook calls are dropped.
- A warning message is emitted with the exact number of dropped calls, target rate limit, and window length in seconds.
- Throttled calls do not increment delivery retry counters.

Important operational detail: this throttle controls the number of outbound webhook delivery calls produced per workspace, not inbound API requests. Inbound requests are covered by the global API rate limit described in the previous section.

```mermaid
flowchart TD
    Events["Prepared webhook events"] --> Admit["admit_webhook_event_count(workspace_id)"]
    Admit --> Count{"Admitted count > 0?"}
    Count -->|No| Drop["Drop calls and emit throttled delivery message"]
    Count -->|Yes| Slice["slice_admitted_events(events, admitted_count)"]
    Slice --> Dispatch["Call webhook URLs"]
    Drop --> End["Skip delivery in this iteration"]
    Dispatch --> End
```

**Section sources**
- [rust/crates/server/src/webhook/rate_limit.rs:8-50](file://rust/crates/server/src/webhook/rate_limit.rs#L8-L50)
- [rust/crates/server/src/webhook/service.rs:487-533](file://rust/crates/server/src/webhook/service.rs#L487-L533)

## Detailed Component Analysis

### Container Image and Multi-Stage Build
The production Dockerfile uses a two-stage process:

1. **Builder stage**  
   Starts from a Rust toolchain image, copies only Cargo metadata and source code, and produces a release-optimized binary for the `nudge-server` crate.

2. **Runtime stage**  
   Starts from a minimal Debian image, installs certificate trust bundles, creates an unprivileged system user, prepares a writable storage directory owned by that user, copies only the compiled binary, exposes port 3000, sets application-specific environment variables, and sets the entry point to the server binary.

This approach avoids carrying build dependencies into the runtime image and restricts execution privileges.

```mermaid
flowchart TD
    A["Source checkout<br/>Cargo.toml + crates"] --> B["Build stage<br/>cargo build --release"]
    B --> C["Produce nudge-server binary"]
    C --> D["Minimal runtime image"]
    D --> E["Create 'nudge' user"]
    E --> F["Create storage directory"]
    F --> G["Copy binary and set ENV"]
    G --> H["ENTRYPOINT nudge-server"]
```

**Section sources**
- [rust/infra/Dockerfile:1-20](file://rust/infra/Dockerfile#L1-L20)

### Service Orchestration
The production compose file defines three services:

- **PostgreSQL 16**  
  Receives credentials through environment substitution, persists data through `db-data`, and includes a `pg_isready` health check. Its readiness drives container startup ordering.

- **Redis 7**  
  Runs without explicit ports published in production and has no custom configuration in this file.

- **Nudge Server**  
  Builds the application image from the repository root, uses `depends_on` so the database must be healthy before the server starts and Redis must be available. Ports are mapped from host `NODE_PORT` to container port 3000. File storage is mounted into the expected container path.

The compose file declares shared named volumes for Postgres data and Nudge file uploads, making them independent of any particular host filesystem layout.

```mermaid
flowchart TD
    Up["docker compose -f docker-compose.prod.yml up"] --> CheckDB["Start Postgres<br/>healthcheck interval 5s<br/>retries 10"]
    CheckDB --> StartRedis["Start Redis"]
    StartRedis --> BuildServer["Build Nudge image"]
    BuildServer --> WaitDB["Wait for db: healthy"]
    WaitDB --> WaitRedis["Wait for redis: started"]
    WaitRedis --> StartServer["Start server on 3000"]
```

**Section sources**
- [rust/infra/docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)

### Application Startup Flow
At startup, Nudge reads configuration, initializes logging via tracing, connects to Postgres and Redis, runs core schema migrations, optionally installs background workers, sets up routes, binds the configured network address, and handles graceful shutdown signals.

Key behaviors relevant to production:
- Environment-driven configuration parsing occurs before background work begins.
- Database migrations are run eagerly on startup.
- Email and webhook background jobs are installed conditionally based on runtime availability.
- Signal handling captures interrupt and SIGTERM conditions.

```mermaid
sequenceDiagram
    participant Process as "Container Process"
    participant Env as "Environment Variables"
    participant Config as "Config Parser"
    participant DB as "PostgreSQL"
    participant Redis as "Redis"
    participant Workers as "Background Jobs"
    participant Router as "HTTP Router"

    Process->>Env: Load environment
    Process->>Config: Config::from_env()
    Config-->>Process: Validated configuration
    Process->>DB: Establish connection pool
    Process->>Redis: Connect client
    Process->>DB: Run core migrations
    Process->>Workers: Install email/webhook/session workers
    Process->>Router: Mount application routes
    Process->>Process: Bind listener
```

**Section sources**
- [rust/crates/server/src/main.rs:15-117](file://rust/crates/server/src/main.rs#L15-L117)
- [rust/crates/core/src/config.rs:1-178](file://rust/crates/core/src/config.rs#L1-L178)

### Health Checks
The `/healthz` route returns a JSON structure including status, informational payload, error payload, and detail payload. Internally it:
- Performs a simple query against the Postgres connection pool and logs an error if unavailable.
- Acquires an async multiplexed Redis connection and runs a PING command, logging an error if unavailable.

Operators can use this endpoint for liveness or readiness integration. Because the route currently returns success even after logging backend failures, readiness probes should ideally inspect deeper application state or rely on downstream service discovery and load balancer behavior.

```mermaid
flowchart TD
    Start(["GET /healthz"]) --> Init["Load AppState"]
    Init --> CheckDB["Run SELECT 1 on Postgres"]
    CheckDB --> DBOK{"Database OK?"}
    DBOK -->|No| LogDB["Log database health error"]
    DBOK -->|Yes| CheckRedis["Acquire Redis connection"]
    CheckRedis --> RedisPing["Execute PING"]
    RedisPing --> RedisOK{"Redis OK?"}
    RedisOK -->|No| LogRedis["Log redis health error"]
    RedisOK -->|Yes| BuildReport["Build health report"]
    LogDB --> BuildReport
    LogRedis --> BuildReport
    BuildReport --> Respond["Return HTTP 200 JSON"]
```

**Section sources**
- [rust/crates/server/src/routes/health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)

## Dependency Analysis

### Configuration-to-Dependency Map
Environment variables drive every external dependency. The configuration module reads values from the process environment and provides strongly typed fields, including strings, unsigned integers, durations, booleans, and path objects. Required variables are validated as missing and produce defined errors.

```mermaid
graph LR
    Env["Operating System Environment"]
    Config["Config::from_env()"]
    Postgres["PostgreSQL URL"]
    RedisURL["Redis URL"]
    Secrets["APP_SECRET + Encryption Keys"]
    Tokens["Token Expiry Settings"]
    Cookies["Cookie & CORS Origins"]
    Storage["File Storage Path"]
    ServerPort["Node Port"]
    RateLimits["Global API rate limit settings"]

    Env --> Config
    Config --> Postgres
    Config --> RedisURL
    Config --> Secrets
    Config --> Tokens
    Config --> Cookies
    Config --> Storage
    Config --> ServerPort
    Config --> RateLimits
```

**Section sources**
- [rust/crates/core/src/config.rs:1-178](file://rust/crates/core/src/config.rs#L1-L178)
- [rust/crates/core/src/error.rs:1-22](file://rust/crates/core/src/error.rs#L1-L22)

### Service Dependencies
| Dependency | Source in Codebase | Role in Deployment |
|---|---|---|
| PostgreSQL 16 | docker compose services | Primary relational database for workspaces and metadata |
| Redis 7 | docker compose services | Caching, queues, sessions, global API rate limiting, and webhook delivery coordination |
| Host filesystem | Named volumes in compose | Persistent database data and file uploads |
| TLS termination | Not built into the app | Provided externally by reverse proxy or edge provider |

### CI Dependency Gates
The CI workflow separates formatting and linting from database and integration tests, mirroring the production dependency model:

| CI Job | External Services | Purpose |
|---|---:|---|
| `gate` | Redis 7 | Runs formatter, Clippy, and unit/integration tests that use `TEST_REDIS_URL` or `TEST_METADATA_REDIS_URL`; intentionally skips workspace database suites and record-export fixture tests |
| `db-tests` | PostgreSQL 16 and Redis 7 | Runs workspace migrations, standard-object tests, permission/auth/middleware/test suites, webhook service tests, GROUP BY, aggregate, REST, visibility, access-group, GraphQL field masking, SSE masking, and bulk mutation publishing tests |
| `e2e` | PostgreSQL 16 and Redis 7 | Starts the built server process and runs end-to-end authentication scenarios against real Postgres and Redis |

Key environment variables exposed to tests:

| Variable | Used By | Purpose |
|---|---|---|
| `NUDGE_TEST_DATABASE_URL` | Workspace migrations, standard objects, channel visibility tests, GROUP BY tests, aggregation visibility tests, and other database-backed suites | Isolated Postgres connection for integration and workspace-seeding tests |
| `TEST_REDIS_URL` | General Redis-backed unit and integration tests | Redis instance for non-metadata test state |
| `TEST_METADATA_REDIS_URL` | Metadata-token tests, metadata-aware test helpers, and selected metadata-facing Redis tests | Separate Redis logical database used by metadata feature tests |
| `NUDGE_REQUIRE_REDIS_TESTS` | Gate-level test runner | Marks Redis-dependent tests eligible for execution in the gate job |
| `E2E_DATABASE_URL` | e2e bootstrap and server invocation | End-to-end Postgres URL |

```mermaid
flowchart TD
    Push["Push or Pull Request"] --> Gate["gate: format + clippy + unit+integration tests<br/>needs only Redis"]
    Gate --> DbTests["db-tests: workspace, standard objects, permissions, webhook, group_by, visibility, REST<br/>needs Postgres + Redis"]
    Gate --> E2E["e2e: auth end-to-end flows<br/>needs Postgres + Redis"]
```

**Section sources**
- [.github/workflows/ci.yml:1-179](file://./.github/workflows/ci.yml#L1-L179)
- [rust/crates/server/src/query/visibility.rs:2094-2097](file://rust/crates/server/src/query/visibility.rs#L2094-L2097)
- [rust/crates/server/src/query/visibility.rs:2861-2864](file://rust/crates/server/src/query/visibility.rs#L2861-L2864)
- [rust/crates/server/src/query/visibility.rs:2985-2988](file://rust/crates/server/src/query/visibility.rs#L2985-L2988)
- [rust/crates/server/src/query/runner/group_by.rs:975-976](file://rust/crates/server/src/query/runner/group_by.rs#L975-L976)
- [rust/crates/server/src/query/runner/group_by.rs:1168-1169](file://rust/crates/server/src/query/runner/group_by.rs#L1168-L1169)

## Performance Considerations
Production capacity planning should consider the Rust server's memory efficiency, Postgres workload shape, Redis usage patterns, file storage I/O, global API admission overhead, webhook worker concurrency, and per-workspace rate-limited dispatch patterns.

#### Suggested Capacity Planning Model
- **Small team or light workspace count:**  
  Single server node with modest CPU, adequate RAM for connection pools and Redis cache, and reliable local SSD-backed storage.
- **Medium workload:**  
  Dedicated managed Postgres, dedicated Redis, horizontally scaled Nudge servers behind a load balancer.
- **High workload:**  
  Replicated Postgres cluster, read replicas where supported, Redis clustering or managed Redis, multiple Nudge nodes sharing only the file storage backend if compatible.

#### Resource Allocation Recommendations
- Reserve at least enough RAM for Node.js development toolchains in CI builders; production binaries run directly on a small runtime image.
- Allocate Postgres memory according to data size, concurrent connections, queries, full-text search, and background jobs.
- Size Redis heap according to caches, queues, scheduled deliveries, active leases, and both global and webhook rate-limit bucket state.
- Keep file storage on fast disks for attachments and large records.
- Use horizontal scaling for the stateless Nudge server layer rather than increasing instance size alone.
- Tune the webhook delivery worker count and queue poll intervals according to webhook volume and recipient latency. Four workers provide controlled concurrency and avoid oversaturizing downstream webhook recipients, especially when combined with per-workspace rate limiting.
- Monitor the proportion of throttled webhook calls; sustained heavy throttling may require review of webhook subscriptions, event frequency, or recipient reliability.
- Monitor Redis latency for global API-rate-limit admission calls. Because admission happens before the handler, slow Redis can make every GraphQL or REST request appear slower.

## Troubleshooting Guide

### Startup Failures
Common causes and diagnostics:

| Symptom | Likely Cause | Resolution |
|---|---|---|
| Server fails to start immediately | Missing required environment variable | Inspect `APP_SECRET`, `POSTGRES_PASSWORD`, `PG_DATABASE_URL`, and `REDIS_URL`; ensure these are set outside compose or exposed correctly |
| Migration failure at startup | Invalid or incompatible database state | Review database version and migration history; ensure backups exist before rolling back changes |
| No database connectivity | Wrong credentials, networking issue, or Postgres not ready | Confirm `POSTGRES_PASSWORD`, service DNS names, and compose health checks pass |
| No Redis connectivity | Wrong URL, firewall policy, or Redis container not started | Confirm `REDIS_URL` matches the compose network name and protocol |
| Storage write permission error | Storage path not writable by runtime user | Ensure the named volume is mounted and readable/writable by the `nudge` UID defined in the image |
| Webhook deliveries never progress | Redis queue key collision or wrong Redis instance | Verify the queue uses the expected `nudge:webhook:delivery:v1` prefix and that Redis contains pending jobs |
| Excessive dropped webhook calls | Workspace exceeding per-window rate limit | Review webhook activity and recipient response behavior; throttling drops excess calls per `WEBHOOK_CALL_RATE_LIMITING_LIMIT` within the 60-second window |
| Global REST or GraphQL requests fail with Redis errors | Redis unavailable or bucket query failure | Investigate Redis health, permissions, and rate-limit bucket keys prefixed with `token-bucket:` |
| Global API requests return 429 or GraphQL rate-limited errors | Exceeded API-key short/long or application-level token buckets | Adjust `API_RATE_LIMITING_*` and `APPLICATION_API_RATE_LIMITING_*` variables according to expected traffic |
| Global API requests return 503 despite healthy Redis | Rate-limit middleware connection or bucket consumption error | Treat Redis as a required backend for protected surfaces; monitor for bucket lookup failures |
| CI `gate` job succeeds but `db-tests` fails | Missing Postgres or Redis configuration for database suites | Provide `NUDGE_TEST_DATABASE_URL`, `TEST_REDIS_URL`, and/or `TEST_METADATA_REDIS_URL` according to the failing suite |
| CI `visibility, group by, aggregate and rest database suites` fails | Missing isolated test database or metadata Redis | Ensure `NUDGE_TEST_DATABASE_URL` is set and that Redis is reachable via `TEST_REDIS_URL` or `TEST_METADATA_REDIS_URL` |

Error semantics for configuration parsing include missing required environment variables and invalid parsed values. These are modeled as structured errors and surfaced early during configuration reading.

```mermaid
flowchart TD
    Start(["Application Boot"]) --> ReadConfig["Read environment variables"]
    ReadConfig --> Validate["Validate configuration"]
    Validate --> Valid{"Valid?"}
    Valid -->|No| Fail["Emit error and stop"]
    Valid -->|Yes| Connect["Connect to Postgres and Redis"]
    Connect --> Migrate["Run migrations"]
    Migrate --> Ready["Start HTTP server"]
```

**Section sources**
- [rust/crates/core/src/config.rs:1-178](file://rust/crates/core/src/config.rs#L1-L178)
- [rust/crates/core/src/error.rs:1-22](file://rust/crates/core/src/error.rs#L1-L22)
- [rust/crates/server/src/main.rs:15-117](file://rust/crates/server/src/main.rs#L15-L117)
- [rust/crates/server/src/routes/health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)
- [rust/crates/server/src/webhook/service.rs:240-533](file://rust/crates/server/src/webhook/service.rs#L240-L533)

## Conclusion
Nudge's production deployment is compact and focused: one executable backed by Postgres and Redis, orchestrated with Docker Compose, and configurable almost entirely through environment variables. Global API admission protects GraphQL and REST surfaces using Redis-backed token-bucket rate limits for API-key and application spenders. Webhook delivery adds another Redis-dependent pipeline with bounded worker concurrency, per-workspace token-bucket throttling, and finite exponential backoff retries. The CI workflow reinforces the same dependency model: basic gates depend only on Redis, database-backed suites require both Postgres and Redis, and end-to-end suites spin up a real server against live Postgres and Redis. For production resilience, operators should add TLS termination, reverse proxying, secrets management, automated backups, log aggregation, metrics exposure, alerting, and infrastructure-level health probing. Scaling primarily involves adding more Nudge server instances while keeping database and Redis appropriately sized and monitored.

## Appendices

### Production Environment Variables
These variables are consumed by the application configuration parser or applied through the production compose file. Defaults shown are derived from the repository source unless noted otherwise.

| Variable | Required | Default Behavior or Value | Purpose |
|---|---:|---|---|
| `NODE_ENV` | No | `production` when absent | Selects environment mode; `development`, `production`, and `test` are recognized |
| `NODE_PORT` | No | `3000` in the runtime image | Internal HTTP binding port inside the container |
| `SERVER_URL` | In compose | Set explicitly by operator | Used for application URLs and frontend URL fallback |
| `FRONTEND_URL` | In compose | Falls back to `SERVER_URL` | Target front-end origin used by the server |
| `PG_DATABASE_URL` | Yes | None; startup fails if missing | Full Postgres connection string |
| `PG_POOL_MAX_CONNECTIONS` | No | `10` | Maximum Postgres connection pool size |
| `REDIS_URL` | Yes | None; startup fails if missing | Full Redis connection URL |
| `REDIS_CACHE_PREFIX` | No | Empty string | Optional Redis cache key prefix |
| `APP_SECRET` | Yes | None; startup fails if missing | Application secret used for signing and security-sensitive operations |
| `ENCRYPTION_KEY` | No | None | Optional primary encryption key |
| `FALLBACK_ENCRYPTION_KEY` | No | None | Optional secondary encryption key for migration scenarios |
| `ACCESS_TOKEN_EXPIRES_IN` | No | Token expiration configured by duration parser | Access token lifetime |
| `REFRESH_TOKEN_EXPIRES_IN` | No | Longer-lived refresh token lifetime | Refresh token lifetime |
| `LOGIN_TOKEN_EXPIRES_IN` | No | Login token lifetime | Temporary login/token lifetime |
| `WORKSPACE_AGNOSTIC_TOKEN_EXPIRES_IN` | No | Workspace-agnostic token lifetime | Auth scope across workspaces |
| `REFRESH_TOKEN_REUSE_GRACE_PERIOD` | No | Short reuse grace period | Controls refresh token reuse behavior |
| `AUTH_COOKIE_SAME_SITE` | No | `lax` | Cookie SameSite policy |
| `AUTH_COOKIE_ALLOWED_ORIGINS` | No | Empty | Allowed origins for authentication cookies and related policies |
| `SESSION_ABSOLUTE_LIFETIME` | No | Long absolute session lifetime | Session maximum age |
| `SESSION_IDLE_TIMEOUT` | No | Idle timeout value | Session inactivity limit |
| `IS_CLOUDFLARE_GEOLOCATION_ENABLED` | No | `false` | Opt-in Cloudflare geolocation support |
| `WORKSPACE_SCHEMA_DDL_LOCKED` | No | `false` | Restrict runtime DDL mutations where supported |
| `SEARCH_ILIKE_FALLBACK_TIMEOUT_MS` | No | Positive duration fallback timeout | Search fallback timing |
| `ALLOW_REQUESTS_TO_TWENTY_ICONS` | No | `true` | Controls whether requests to icon assets are permitted |
| `FILE_TOKEN_EXPIRES_IN` | No | 1 day equivalent via duration parser | Upload or file access token expiration |
| `STORAGE_LOCAL_PATH` | No | `/var/lib/nudge-storage` in image; `.local-storage` when parsed directly | Directory for locally stored files |
| `API_RATE_LIMITING_SHORT_TTL_IN_MS` | No | `1000` | Global API short-term window duration |
| `API_RATE_LIMITING_SHORT_LIMIT` | No | `100` | Global API short-term bucket limit |
| `API_RATE_LIMITING_LONG_TTL_IN_MS` | No | `60000` | Global API long-term window duration |
| `API_RATE_LIMITING_LONG_LIMIT` | No | `100` | Global API long-term bucket limit |
| `APPLICATION_API_RATE_LIMITING_TTL_IN_MS` | No | `60000` | Cross-workspace application-tier window duration |
| `APPLICATION_API_RATE_LIMITING_LIMIT` | No | `500` | Cross-workspace application-tier bucket limit |

Notes:
- Values such as `1d`, `2h`, `30m`, or plain seconds are supported where the configuration uses duration parsing.
- The production compose file enforces several mandatory values through shell substitution and maps those into the container environment.
- Webhook delivery rate limits use hardcoded Rust constants rather than dedicated environment variables. Operators change queue concurrency or webhook rate limits by updating the server image and redeploying.
- Redis is required not only for caching and queues but also for both global API-rate-limit admission and per-workspace webhook call rate limiting.
- Test-side environment variables (`NUDGE_TEST_DATABASE_URL`, `TEST_REDIS_URL`, `TEST_METADATA_REDIS_URL`) follow the same dependency pattern and help verify production wiring in CI.

**Section sources**
- [rust/crates/core/src/config.rs:79-178](file://rust/crates/core/src/config.rs#L79-L178)
- [rust/infra/docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)
- [rust/crates/server/src/webhook/service.rs:34-38](file://rust/crates/server/src/webhook/service.rs#L34-L38)
- [rust/crates/server/src/webhook/queue.rs:15-21](file://rust/crates/server/src/webhook/queue.rs#L15-L21)
- [rust/crates/server/src/webhook/rate_limit.rs:12-18](file://rust/crates/server/src/webhook/rate_limit.rs#L12-L18)
- [.github/workflows/ci.yml:22-34](file://./.github/workflows/ci.yml#L22-L34)
- [.github/workflows/ci.yml:61-179](file://./.github/workflows/ci.yml#L61-L179)

### Deployment Topology Options

#### Single-Server Deployment
Useful for small teams, testing near production, or self-hosting on a VPS.

1. Prepare credentials and keys.
2. Run the production compose file.
3. Access the server directly on `NODE_PORT`.
4. Add a reverse proxy or TLS termination later without changing application configuration beyond origin URLs.

#### Reverse Proxy Setup
Recommended for production because the application does not embed a production-grade TLS terminator.

- **nginx or Caddy:** Place the proxy in front of port 3000, terminate HTTPS, and forward `Host`, `X-Forwarded-Proto`, and origin headers carefully.
- Set `FRONTEND_URL` and `SERVER_URL` to public HTTPS addresses.
- Configure trusted upstream headers so cookie and CSRF validation works properly.
- Route static UI assets as part of the same public endpoint or serve them separately if required by your CDN strategy.

#### SSL Termination
- Prefer terminating TLS at the reverse proxy or an edge provider such as Cloudflare, AWS ALB, or a managed ingress controller.
- Do not rely on the application to handle TLS termination itself.
- Ensure the original protocol and origin information reach the server so signed URLs, redirects, and cookies behave correctly.

#### Load Balancing
Because Nudge servers are stateless except for file storage and background worker state that depends on Redis and Postgres, you can scale horizontally by running multiple server containers sharing the same database, Redis, and file storage volume.

- Use a load balancer or orchestrator that supports stable DNS or service discovery.
- Share only one Postgres writer unless sharding or multi-database isolation is intentionally designed.
- Keep sessions in Postgres or Redis depending on application behavior; do not assume sticky sessions unless the orchestration platform requires it.
- Monitor per-node latency and error rates independently.
- When running multiple webhook delivery workers across processes, Redis remains the single source of truth for queued and leased jobs.

**Section sources**
- [rust/infra/docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)
- [rust/crates/server/src/main.rs:15-117](file://rust/crates/server/src/main.rs#L15-L117)
- [rust/crates/server/src/webhook/service.rs:529-533](file://rust/crates/server/src/webhook/service.rs#L529-L533)

### Step-by-Step Deployment Procedure
Adapt these steps to your infrastructure:

1. **Prepare credentials**
   - Generate a strong random value for `APP_SECRET`.
   - Choose `ENCRYPTION_KEY` and optionally `FALLBACK_ENCRYPTION_KEY`.
   - Decide on a secure `POSTGRES_PASSWORD`.
   - Record public URLs for `SERVER_URL` and `FRONTEND_URL`.
   - Choose `FILE_TOKEN_EXPIRES_IN` suitable for your retention and privacy requirements.
   - Choose global API rate limit parameters appropriate for your client base.

2. **Provide environment variables securely**
   - Store secrets in your orchestrator's secret store, Docker secrets, Kubernetes secrets, or a locked environment file.
   - Avoid committing production secrets to the repository.

3. **Start dependencies first**
   - If deploying with `docker compose prod`, start Postgres and Redis. The compose file waits for Postgres health before starting the server.

4. **Build and run the server**
   - The production compose builds the application image from the repository.
   - Verify that the server binds successfully to the configured port.

5. **Verify startup**
   - Call the health endpoint.
   - Verify login flows, basic metadata creation, and file upload if enabled.
   - Test global API rate limits against an API key or application token.
   - Trigger webhook events and verify delivery through logs and destination targets.

6. **Add reverse proxy and TLS**
   - Point your domain to the Nudge server.
   - Enable HTTPS.
   - Update `FRONTEND_URL` and `SERVER_URL`.

7. **Enable backups**
   - Set up automated Postgres backups.
   - Back up the file storage volume separately.

8. **Monitor and observe**
   - Integrate health checks and logs with your observability stack.
   - Create alerts for missing secrets, migration errors, Postgres unreachable, Redis unreachable, high error rates, excessive webhook throttling, and global API 429 or 503 responses.

9. **Roll out updates**
   - Rebuild the image after applying changes.
   - Apply migrations with zero or blue-green rollout strategies as appropriate.
   - Roll back by redeploying the previous image and restoring from backups if needed.

**Section sources**
- [rust/infra/Dockerfile:1-20](file://rust/infra/Dockerfile#L1-L20)
- [rust/infra/docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)
- [rust/crates/server/src/main.rs:15-117](file://rust/crates/server/src/main.rs#L15-L117)
- [rust/crates/server/src/webhook/service.rs:34-38](file://rust/crates/server/src/webhook/service.rs#L34-L38)

### Database Backup Strategy
A safe production backup routine should cover both logical data and file storage:

- **Postgres backups:** Use `pg_dump` or a managed provider snapshot for the `default` database defined in compose. Run regular full backups and frequent incremental backups if supported.
- **File storage backups:** Copy or replicate the volume mounted at `/var/lib/nudge-storage`.
- **Consistency:** Prefer snapshots or consistent export tools that respect transactional boundaries.
- **Retention:** Apply separate retention policies for recent hot backups and cold long-term archives.
- **Restore testing:** Regularly test restoration in an isolated environment before relying on recovery procedures.

### Migration Update Process
Migrations are executed at server startup when connecting to Postgres.

Recommended update flow:
1. Tag the new server image.
2. Deploy the new image in a controlled rollout.
3. Watch logs for successful migration completion.
4. Test critical paths, including metadata, record mutation, authentication, global API rate limiting, webhook delivery, and file operations.
5. Roll back if required by stopping traffic to the updated instances and restoring the previous image plus database backup.

Risk controls:
- Always keep a recent backup before running schema migrations.
- Treat migrations as potentially expensive and coordinate with change windows when necessary.
- Keep backward-compatible clients where possible; avoid breaking API shapes without a deprecation window.
- If rollback requires data restoration, plan the restore time and downtime explicitly.

**Section sources**
- [rust/crates/server/src/main.rs:35-44](file://rust/crates/server/src/main.rs#L35-L44)

### Log Aggregation and Monitoring
Nudge's server initializes tracing through the tracing ecosystem and selects a filter based on environment variables. Logs are written to standard output by default, making them easy to collect with Docker logs, container runtimes, or sidecars.

Recommended integration points:
- Send stdout/stderr logs to a central collector such as Fluent Bit, Vector, Promtail, or a hosted logging platform.
- Correlate logs by container ID, hostname, and deployment version.
- Export application metrics where feasible and scrape through Prometheus or integrate with cloud-native telemetry pipelines.
- Use structured logs for easier querying of errors, migrations, background job activity, webhook responses, global rate-limit denials, and throttled webhook calls.
- Alert on repeated failures during startup, migration errors, missing configuration values, queue errors, Redis connectivity issues, excessive webhook throttling, and global API rate-limit backend unavailability.

**Section sources**
- [rust/crates/server/src/main.rs:86-117](file://rust/crates/server/src/main.rs#L86-L117)
- [rust/crates/server/src/webhook/service.rs:240-320](file://rust/crates/server/src/webhook/service.rs#L240-L320)

### Security Hardening Checklist
- Never commit secrets to source control.
- Rotate `APP_SECRET` and encryption keys according to a documented rotation policy.
- Store database credentials and other secrets in a protected secret manager.
- Disable unnecessary ports: only publish or expose ports through an authorized load balancer or proxy.
- Keep images updated and scan them in CI.
- Limit Postgres permissions to the minimum required role and database.
- Restrict Redis to a private network unless explicitly exposed through a secure proxy.
- Harden CORS and cookie policies through `AUTH_COOKIE_ALLOWED_ORIGINS` and `AUTH_COOKIE_SAME_SITE`.
- Disable optional attack surfaces such as allowing requests to third-party icon hosts unless needed.
- Validate all incoming requests at the reverse proxy and API boundary.
- Use HTTPS everywhere between clients and your proxy or edge.
- Audit webhook subscription destinations and signatures to prevent unauthorized delivery endpoints.
- Treat Redis as a security-sensitive backend for both API admission and webhook rate limiting because unprotected or slow Redis can alter request admission behavior.

**Section sources**
- [rust/crates/core/src/config.rs:1-178](file://rust/crates/core/src/config.rs#L1-L178)
- [rust/infra/Dockerfile:1-20](file://rust/infra/Dockerfile#L1-L20)

### Maintenance Operations
- **Log rotation:** Configure the container runtime or log aggregator to rotate and retain logs safely.
- **Cache cleanup:** Rely on Redis lifecycle management; periodically evaluate eviction policies based on workload.
- **Session cleanup:** Sessions are cleaned by a background loop installed at startup.
- **Upload cleanup:** Uploaded-file cleanup is also driven by a background loop.
- **Storage growth:** Monitor disk usage of the file storage volume and implement retention rules for expired uploads.
- **Database vacuuming:** Schedule maintenance operations such as `VACUUM ANALYZE` according to Postgres best practices and workload patterns.
- **Webhook queue hygiene:** Inspect pending, active, and retry-scheduled entries in Redis only through administrative tools. Stale leases can become irrelevant when their lease TTL expires and the scheduler resurfaces due entries.
- **Global rate-limit bucket hygiene:** Monitor Redis keys beginning with `token-bucket:` for unexpected growth and investigate bucket key construction for workloads with unusual spenders or very high concurrency.
- **Dependency updates:** Keep base images, Postgres, Redis, and Nudge versions coordinated. Test upgrades thoroughly before production rollout.

**Section sources**
- [rust/crates/server/src/main.rs:51-63](file://rust/crates/server/src/main.rs#L51-L63)
- [rust/infra/Dockerfile:1-20](file://rust/infra/Dockerfile#L1-L20)
- [rust/crates/server/src/webhook/service.rs:529-533](file://rust/crates/server/src/webhook/service.rs#L529-L533)

### Development vs Production Compose Files
The repository provides both a development and a production composition file:

| Aspect | Development (`docker-compose.yml`) | Production (`docker-compose.prod.yml`) |
|---|---|---|
| Postgres password | Hardcoded for convenience | Loaded from environment |
| Exposed ports | Database and Redis explicitly exposed | Only server port mapped through compose configuration |
| Environment enforcement | Minimal | Enforces mandatory variables via compose substitution |
| Health checks | Present | Present |
| Secrets | Not recommended for secrets storage | Requires external secret management |
| Recommended use | Local development and quick testing | Base for production-like orchestration |

**Section sources**
- [rust/infra/docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)
- [rust/infra/docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)

### Health Check Definition Reference
The health endpoint returns a status object containing:
- `status`: Application-reported operational status.
- `info`: Additional informational JSON.
- `error`: Error context when present.
- `details`: Diagnostic details.

Internally, database and Redis checks are performed on each health request. Failure logging indicates backend issues, so operators should monitor logs alongside HTTP health responses.

**Section sources**
- [rust/crates/server/src/routes/health.rs:1-61](file://rust/crates/server/src/routes/health.rs#L1-L61)

### CI Validation and Expected Test Matrix
CI gates reinforce the production dependency expectations and should be preserved when extending testing:

- `gate` uses a Redis 7 service and skips workspace database suites and record-export fixture tests. It exercises unit and integration paths that can run with just Redis.
- `db-tests` runs in sequence after `gate`, starts Postgres 16 and Redis 7, and validates workspace migrations, standard-object metadata, visibility with channel restriction, GROUP BY aggregation, access-group permissions, REST entry paths, GraphQL field/SSE masking, webhook service behavior, and bulk mutations.
- `e2e` builds the server, starts it against Postgres and Redis, performs the health probe loop, then runs authentication end-to-end scenarios twice — once with normal refresh-token reuse behavior and once with rotation behavior enabled.

Expected CI environments:

| Job | Services | Required Environment Variables |
|---|---|---|
| `gate` | Redis 7 | `TEST_METADATA_REDIS_URL`, `TEST_REDIS_URL`, `NUDGE_REQUIRE_REDIS_TESTS=1` |
| `db-tests` | Postgres 16 + Redis 7 | `NUDGE_TEST_DATABASE_URL`, and for most suites `TEST_REDIS_URL` and `TEST_METADATA_REDIS_URL` |
| `e2e` | Postgres 16 + Redis 7 | `E2E_DATABASE_URL`; server arguments also supply `PG_DATABASE_URL`, `REDIS_URL`, `APP_SECRET`, `SERVER_URL`, and `NODE_ENV` |

Failure modes specific to the new visibility and GROUP BY suites:
- Missing `NUDGE_TEST_DATABASE_URL` fails tests asserting channel visibility masking or GROUP BY relation-field visibility because they explicitly require an isolated workspace test database.
- Missing or unreachable `TEST_REDIS_URL` or `TEST_METADATA_REDIS_URL` can cause metadata-related or Redis-dependent suites to fail, including webhook queue metadata tests and metadata collection-token rotation tests.

**Section sources**
- [.github/workflows/ci.yml:1-179](file://./.github/workflows/ci.yml#L1-L179)
- [rust/crates/server/src/query/visibility.rs:2094-2097](file://rust/crates/server/src/query/visibility.rs#L2094-L2097)
- [rust/crates/server/src/query/visibility.rs:2861-2864](file://rust/crates/server/src/query/visibility.rs#L2861-L2864)
- [rust/crates/server/src/query/visibility.rs:2985-2988](file://rust/crates/server/src/query/visibility.rs#L2985-L2988)
- [rust/crates/server/src/query/runner/group_by.rs:975-976](file://rust/crates/server/src/query/runner/group_by.rs#L975-L976)
- [rust/crates/server/src/query/runner/group_by.rs:1168-1169](file://rust/crates/server/src/query/runner/group_by.rs#L1168-L1169)
- [rust/crates/server/src/webhook/queue.rs:1073-1080](file://rust/crates/server/src/webhook/queue.rs#L1073-L1080)