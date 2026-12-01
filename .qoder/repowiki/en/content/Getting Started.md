# Getting Started

<cite>
**Referenced Files in This Document**   
- [README.md](file://README.md)
- [docker-compose.yml](file://rust/infra/docker-compose.yml)
- [Dockerfile](file://rust/infra/Dockerfile)
- [Cargo.toml](file://rust/Cargo.toml)
- [main.rs](file://rust/crates/server/src/main.rs)
- [config.rs](file://rust/crates/core/src/config.rs)
- [routes.rs](file://rust/crates/server/src/auth/routes.rs)
- [migrate.rs](file://rust/crates/server/src/db/migrate.rs)
- [FEATURE-PARITY.md](file://rust/FEATURE-PARITY.md)
- [KNOWN_ISSUES.md](file://rust/KNOWN_ISSUES.md)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [System Requirements](#system-requirements)
3. [Project Structure](#project-structure)
4. [Quick Start Overview](#quick-start-overview)
5. [Environment Setup](#environment-setup)
6. [Running Infrastructure with Docker Compose](#running-infrastructure-with-docker-compose)
7. [Starting the Rust Backend](#starting-the-rust-backend)
8. [Working With the Frontend](#working-with-the-frontend)
9. [First User Registration and Default Workspace](#first-user-registration-and-default-workspace)
10. [Basic Navigation and First Operations](#basic-navigation-and-first-operations)
11. [Configuration Reference](#configuration-reference)
12. [API Quick Start](#api-quick-start)
13. [Troubleshooting](#troubleshooting)
14. [Known Limitations](#known-limitations)
15. [Next Steps](#next-steps)

## Introduction

Nudge is a self-hosted, high-performance customer relationship manager written in Rust. It combines a compiled server, PostgreSQL, and Redis into a fast CRM whose UI is built with Leptos as client-side WebAssembly. The project ships as one binary rather than a large interpreted runtime stack, which gives it fast startup, low memory use, and predictable latency.

For new contributors, the most important ideas to keep in mind are:

- Nudge is under active development and organized by feature crates.
- The backend lives in `rust/`; the workspace root for all Rust tooling is `rust/`.
- Database migrations and schema bootstrapping run against PostgreSQL.
- Redis is used for sessions, caching, queued email delivery, and webhooks.
- The default health endpoint confirms that the server started successfully.
- Many product features are still landing incrementally; check the parity documentation before depending on advanced behavior.

**Section sources**
- [README.md:26-70](file://README.md#L26-L70)
- [README.md:103-139](file://README.md#L103-L139)
- [FEATURE-PARITY.md:12-19](file://rust/FEATURE-PARITY.md#L12-L19)

## System Requirements

### Required Software

| Component | Version or Capability | Why It Is Needed |
|---|---:|---|
| Git | Current stable | Clone and manage the repository |
| Docker and Docker Compose | Available locally | Run PostgreSQL 16 and Redis 7 during local development |
| Rust toolchain | 1.85 or newer | Build the Rust workspace and its packages |
| Cargo package manager | Included with Rust | Run the server and install dependencies |

The workspace declares `rust-version = "1.85"`, so using an older Rust toolchain can fail before you even reach the application code. The recommended setup path is:

1. Install Rust through the official installer if you do not already have it.
2. Ensure `cargo` reports a compatible version.
3. Install Docker Desktop or your preferred Docker engine with compose support.

If you prefer to build the container image instead of running the backend locally, you also need a system where `cargo build` can compile the release binary for the target platform.

### Service Dependencies

| Dependency | Default Port | Purpose |
|---|---:|---|
| PostgreSQL 16 | `5432` | Persistent schema, workspace data, migrations |
| Redis 7 | `6379` | Sessions, caching, queues, background workers |
| Nudge server | `3000` | HTTP API and frontend asset hosting when embedded |

These ports are declared by the development docker compose file and are exposed on the local loopback interface by default.

**Section sources**
- [README.md:109-126](file://README.md#L109-L126)
- [Cargo.toml:1-8](file://rust/Cargo.toml#L1-L8)
- [Cargo.toml:9-12](file://rust/Cargo.toml#L9-L12)
- [docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)

## Project Structure

At a high level, the repository contains:

- Top-level documentation, configuration, and CI workflows.
- `rust/`, which holds the entire implementation.
- `rust/infra/`, which contains Docker configuration.
- `rust/crates/`, which divides responsibilities between shared core code, the server, the frontend application, frontend shared logic, and the design-system crate.
- Documentation and research materials directly inside `rust/`.

```mermaid
graph TB
    Root["Repository Root"] --> Docs["Documentation and Research"]
    Root --> RustWorkspace["Rust Workspace"]
    RustWorkspace --> Core["Shared Core Crate"]
    RustWorkspace --> Server["Nudge Server Crate"]
    RustWorkspace --> FrontCore["Frontend Core Crate"]
    RustWorkspace --> FrontApp["Leptos Frontend App Crate"]
    RustWorkspace --> Infra["Docker Compose and Image"]
    Server --> Postgres["PostgreSQL 16"]
    Server --> Redis["Redis 7"]
    FrontApp --> Server
```

**Diagram sources**
- [Cargo.toml:1-6](file://rust/Cargo.toml#L1-L6)
- [README.md:128-139](file://README.md#L128-L139)

This getting started guide focuses on the four files most relevant to a first successful launch:

| File | Responsibility |
|---|---|
| `rust/Cargo.toml` | Defines the workspace, crate members, and dependency versions |
| `rust/infra/docker-compose.yml` | Starts Postgres 16 and Redis 7 locally |
| `rust/crates/server/src/main.rs` | Boots the server, initializes services, and starts listening |
| `rust/crates/core/src/config.rs` | Reads environment variables into a strongly typed configuration object |

**Section sources**
- [Cargo.toml:1-12](file://rust/Cargo.toml#L1-L12)
- [docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)
- [main.rs:1-20](file://rust/crates/server/src/main.rs#L1-L20)
- [config.rs:18-58](file://rust/crates/core/src/config.rs#L18-L58)

## Quick Start Overview

The fastest way to run Nudge is to start the database and cache, set three required environment variables, then run the server from the `rust/` directory. The repository's quick start command does exactly this:

1. Clone the repository.
2. Change into the repository root.
3. Start infrastructure with the compose file at `rust/infra/docker-compose.yml`.
4. Set `PG_DATABASE_URL`, `REDIS_URL`, and `APP_SECRET`.
5. Run the server package `nudge-server`.
6. Call `http://127.0.0.1:3000/healthz`.

```mermaid
flowchart TD
    Step1["Clone Repository"] --> Step2["Start Docker Compose"]
    Step2 --> Step3["Set Required Environment Variables"]
    Step3 --> Step4["Run nudge-server"]
    Step4 --> Step5{"Server Healthy?"}
    Step5 -->|"Yes"| Step6["Open http://127.0.0.1:3000"]
    Step5 -->|"No"| Troubleshoot["Check Ports and Configuration"]
    Troubleshoot --> Step4
```

**Diagram sources**
- [README.md:109-126](file://README.md#L109-L126)
- [docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)

**Section sources**
- [README.md:109-126](file://README.md#L109-L126)

## Environment Setup

### Verify Prerequisites

Before running anything, confirm that both your Rust toolchain and Docker compose are available:

- Check Rust version and ensure it is at least 1.85.
- Confirm `cargo` runs from the command line.
- Confirm Docker is running and can pull images.
- Confirm compose supports the `-f` option.

A compatible output from `cargo --version` helps diagnose problems early; otherwise, a missing or wrong `cargo` will surface only after more steps.

### Choose a Development Approach

There are two common paths:

| Path | When to Use It | What You Build |
|---|---|---|
| Local development | Actively changing Rust backend code | Runs `nudge-server` directly through Cargo |
| Containerized development | Testing the same deployment artifact as production | Builds the release binary and runs it inside a container |

For most new developers, start with local development because it gives faster feedback during iteration.

### Set Required Environment Variables

Every environment variable shown below must be exported before starting the server.

| Variable | Required Value Example | Purpose |
|---|---|---|
| `PG_DATABASE_URL` | `postgres://postgres:postgres@127.0.0.1:5432/default` | Tells the server where PostgreSQL is running |
| `REDIS_URL` | `redis://127.0.0.1:6379` | Tells the server where Redis is running |
| `APP_SECRET` | A long random string | Used for cryptographic signing and session security |

You should generate your own `APP_SECRET` for every installation. Do not share secrets in commits or logs. For development, any sufficiently long random value is acceptable; for production, rotate it securely.

When running from your own shell, export them explicitly. If building the Docker image, you can pass values through compose override files or your deployment configuration, but the internal defaults still require these values to be present at runtime.

**Section sources**
- [README.md:109-126](file://README.md#L109-L126)
- [config.rs:40-90](file://rust/crates/core/src/config.rs#L40-L90)

## Running Infrastructure with Docker Compose

The provided compose file starts two services:

| Service | Image | Port Mapping | Important Details |
|---|---|---:|---|
| `db` | `postgres:16` | `5432:5432` | Creates the `default` database, `postgres` user, and `postgres` password |
| `redis` | `redis:7` | `6379:6379` | Provides an in-memory cache and queue store |
| Volume `db-data` | - | - | Persists Postgres data across restarts |

The Postgres container includes a health check using `pg_isready`, polling every five seconds with up to ten retries. This means the container may report as running while the database is still accepting connections; allow a short delay after `up` before starting the server if you see transient connection errors.

### Bring Up the Services

Run the infrastructure from the repository root:

```sh
docker compose -f rust/infra/docker-compose.yml up -d
```

### Verify Infrastructure

Validate both services without assuming compose finished preparing the Postgres process:

- Check that port `5432` is listening.
- Check that port `6379` is listening.
- Optionally inspect compose logs for either service if they exit immediately.

If you already run PostgreSQL or Redis on the default ports, stop or reconfigure those services before running this compose file.

### Stop and Clean Infrastructure

To stop the containers without deleting stored database content:

```sh
docker compose -f rust/infra/docker-compose.yml down
```

To remove the persistent Postgres volume, remove the `volumes:` section from the file or delete it manually. This is destructive and will erase all Nudge data.

**Section sources**
- [docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)

## Starting the Rust Backend

### Boot Process Summary

When you run the server, the main function performs these key operations:

1. Load configuration from environment variables.
2. Initialize logging.
3. Connect to PostgreSQL and Redis.
4. Run core schema migrations.
5. Configure optional email worker and webhook dispatcher.
6. Start background cleanup tasks.
7. Mount routes and bind the HTTP listener.
8. Handle graceful shutdown on interrupt signals.

```mermaid
sequenceDiagram
    participant User as "Developer"
    participant Main as "main() entrypoint"
    participant Config as "Config::from_env()"
    participant State as "AppState::connect()"
    participant Migrate as "Migration Runner"
    participant Http as "HTTP Listener"

    User->>Main: cargo run -p nudge-server
    Main->>Config: Load environment variables
    Config-->>Main: Typed configuration
    Main->>State: Connect to Postgres and Redis
    State-->>Main: Application state handle
    Main->>Migrate: Run core schema migrations
    Migrate-->>Main: Migration result
    Main->>Http: Bind address and serve routes
    Http-->>User: Application ready
```

**Diagram sources**
- [main.rs:12-70](file://rust/crates/server/src/main.rs#L12-L70)
- [config.rs:40-90](file://rust/crates/core/src/config.rs#L40-L90)

### Start the Server Locally

From `rust/`:

```sh
cd rust
export PG_DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/default
export REDIS_URL=redis://127.0.0.1:6379
export APP_SECRET=change-me-to-a-long-random-value

cargo run -p nudge-server
```

If everything starts successfully, the server binds to `0.0.0.0:{port}` and logs the configured `node_port`. By default that is `3000`.

### Validate Health

Call the built-in health endpoint:

```sh
curl http://127.0.0.1:3000/healthz
```

A healthy response indicates that the server process started and reached its HTTP listener. It does not prove that every optional subsystem such as email delivery is fully functioning.

### Restart Safely

Because the server installs signal handlers for interrupt and terminate events, a normal stop usually allows background work to drain. After fixing a misconfiguration or restarting infrastructure, stop the previous process, correct the environment, and start a fresh instance.

**Section sources**
- [main.rs:12-70](file://rust/crates/server/src/main.rs#L12-L70)
- [config.rs:40-58](file://rust/crates/core/src/config.rs#L40-L58)

## Working With the Frontend

The project includes a Leptos frontend located under `rust/crates/front-app`. Its Cargo manifest identifies it as a client-side-rendered (CSR) Leptos application. In the current repository layout, that crate is part of the workspace alongside `core`, `server`, `front-core`, and `front-ui`.

In many development flows, the backend serves the compiled static assets after the frontend has been built separately. The `nude-front-app` binary remains in the workspace and can be used by build and tooling steps, but the primary integration point for a developer working on the backend is still the Rust backend itself.

### Typical Workflow

1. Start PostgreSQL and Redis.
2. Start the Rust backend.
3. Open the backend URL in a browser.
4. Register a user or sign in.
5. Use the web interface to create objects, records, views, and explore navigation.

When changes to frontend code are made, follow the project conventions described in the repository before proposing larger contributions. The workspace comment notes that additional UI and desktop targets may need additional toolchains once their environments are installed.

**Section sources**
- [README.md:128-139](file://README.md#L128-L139)
- [Cargo.toml:1-6](file://rust/Cargo.toml#L1-L6)
- [front-app/Cargo.toml:1-23](file://rust/crates/front-app/Cargo.toml#L1-L23)

## First User Registration and Default Workspace

### What Happens During Sign-Up

The authentication router defines endpoints for checking whether a user exists, signing up, obtaining a login token, exchanging that token for access credentials, renewing tokens, signing out, and managing roles, API keys, two-factor authentication, account tokens, SSO, and workspace lifecycle.

On successful sign-up:

1. The backend creates the user record.
2. A first workspace is created.
3. Session cookies are issued.
4. The response includes the created user ID and workspace identifier, including the `workspaceId` field used by the frontend.
5. Access and refresh tokens are returned.

This makes sign-up suitable for initial setup: a single registration call can establish both your identity and your first workspace.

### Create Your First User

Use your favorite HTTP client or the front end:

```sh
curl -X POST http://127.0.0.1:3000/auth/sign-up \
  -H "Content-Type: application/json" \
  -d '{"email":"you@example.com","password":"your-safe-password"}'
```

The exact JSON fields match the documented input shape expected by the sign-up handler. On success, the backend returns a `201 Created` response containing your user identifier, workspace identifier, and token pair.

After signing up, the first user receives administrative permissions in the backend's permission model. This lets you explore the admin settings, workspace lifecycle, roles, and related surfaces.

### Understand Email Verification

Email verification behavior depends on configuration and the current backend flow. The repository documents that when email verification is required, login may be refused until the registered email is verified, and a separate token-based verification flow exists. Keep these practical rules in mind:

- If you enable strict email verification in development, make sure an SMTP destination is configured.
- Without a properly configured mailer, verification requests may fail.
- The repository ships helpers for testing email delivery, including an SMTP sink script and an email flow test driver, rather than expecting external mail servers by default.

For a simple local trial where you do not want email gates to block sign-in and registration, start with the default configuration and focus on core sign-up and workspace creation. Then experiment with `EMAIL_VERIFICATION_REQUIRED` and SMTP settings later.

**Section sources**
- [routes.rs:20-40](file://rust/crates/server/src/auth/routes.rs#L20-L40)
- [routes.rs:58-90](file://rust/crates/server/src/auth/routes.rs#L58-L90)
- [features-parity description in HANDOFF.md](file://rust/HANDOFF.md#L1-L40)
- [KNOWN_ISSUES.md:3-16](file://rust/KNOWN_ISSUES.md#L3-L16)

## Basic Navigation and First Operations

### Default Interface Features Available Today

Nudge is intended to feel instant and keyboard-first. The front-end implementation currently includes:

- Authentication routing and session handling.
- An app shell and layout components.
- Record indexing, filtering, ordering, views, command menu, and side panel primitives.
- Settings routes that are permission-gated and display real profile and data-model information.

Not every upstream product screen is complete. Members, Roles, API keys, and General pages may show explicit unavailable states, and some behaviors around authenticated visual parity are still open. Treat the UI as a rapidly evolving surface: the data model, auth, workspace boundaries, and record basics are what matter most for early exploration.

### Explore the Workspace

After signing up:

1. Open the backend URL.
2. Locate the first workspace created during registration.
3. Navigate to standard objects such as People, Companies, or Deals when the metadata layer is available.
4. Create a custom object if you want to define your own fields.
5. Inspect views, saved filters, sorting, and basic navigation.

Because much of the product experience derives from runtime metadata, adding or editing an object often updates the API and the UI automatically, without a redeploy.

**Section sources**
- [README.md:51-98](file://README.md#L51-L98)
- [feature-parity note about the frontend](file://rust/FEATURE-PARITY.md#L17-L19)
- [KNOWN_ISSUES.md:16-31](file://rust/KNOWN_ISSUES.md#L16-L31)

## Configuration Reference

### Required Environment Variables

| Variable | Type | Default | Notes |
|---|---|---:|---|
| `NODE_ENV` | Enum string | `production` | Acceptable values: `development`, `production`, `test` |
| `NODE_PORT` | Integer | `3000` | TCP port bound by the HTTP server |
| `SERVER_URL` | String | `http://localhost:3000` | Base server address used in responses and references |
| `PG_DATABASE_URL` | Connection string | None | PostgreSQL DSN with read/write access |
| `PG_POOL_MAX_CONNECTIONS` | Integer | `10` | Size of the Postgres connection pool |
| `REDIS_URL` | Connection string | None | Redis DSN |
| `REDIS_CACHE_PREFIX` | String | Empty string | Optional prefix for Redis cache keys |
| `APP_SECRET` | String | None | Cryptographic secret; must be long and unique |
| `FRONTEND_URL` | String | Falls back to `SERVER_URL` | Frontend base URL for links and cookie origins |

Other environment variables control sessions, token lifetimes, encryption keys, email, search timeouts, storage location, and cookie policy. See the full `Config` structure for details.

### Most Important Defaults

- The server listens on `0.0.0.0:NODE_PORT`.
- Development uses production-like defaults unless `NODE_ENV` overrides behavior.
- Missing required variables produce configuration errors at startup.
- The frontend URL influences where email links and cookies are directed.

**Section sources**
- [config.rs:40-140](file://rust/crates/core/src/config.rs#L40-L140)

## API Quick Start

### Health Endpoint

Use this to verify that the process is alive and responding:

```sh
curl http://127.0.0.1:3000/healthz
```

It is especially useful after Docker Compose starts, because compose considers the service launched while the Postgres process may still be initializing.

### Create a Workspace Manually

Workspace lifecycle routes are registered under `/auth/workspace/*`. These routes exist because the backend manages creation and activation of multiple isolated workspaces within the same deployment.

When exploring them programmatically:

1. Start PostgreSQL and Redis.
2. Set configuration and start the server.
3. Authenticate using the sign-up or login flow.
4. Call the workspace lifecycle route appropriate for creating and activating a second workspace.
5. Persist and use the returned workspace identifiers.

Keep in mind that workspace isolation is implemented as separate PostgreSQL schemas per workspace, backed by shared core metadata.

### Basic Authentication Endpoints

| Route | Method | Purpose | Notes |
|---|---|---|---|
| `/auth/check-user` | POST | Check whether an email exists | Normalizes the supplied email before lookup |
| `/auth/sign-up` | POST | Register a user and first workspace | Returns user and workspace IDs plus tokens |
| `/auth/login-token` | POST | Exchange username/password for a login token | Two-step login flow |
| `/auth/tokens` | POST | Exchange login token for access credentials | Issues session cookies |
| `/auth/token` | POST | Renew an expiring refresh token | Issues renewed session cookies |
| `/auth/sign-out` | POST | End a session | Clears session cookies when applicable |
| `/auth/me` | GET | Read the authenticated user | Requires authentication |
| `/auth/roles` | GET | Read roles for the current workspace or principal | Authenticated workspace context |
| `/auth/api-keys/*` | POST | Create, retrieve, or revoke API keys | Authentication and authorization enforced |

These endpoints integrate with session management, CSRF origin checks, role evaluation, and workspace-scoped identity.

### GraphQL and REST Surfaces

The project provides both GraphQL and REST capabilities. GraphQL exposes a dynamic schema generated from the data model, while REST covers query, create, update, pagination, group-by, and related operations. Because these interfaces derive from the workspace metadata layer, their behavior evolves with the object definitions you create.

For concrete playground examples, consult the repository's API parity and testing resources. They exercise:

- Health checking.
- Authentication and workspace lifecycle.
- REST find-many, create, update, delete, restore, and group-by operations.
- GraphQL introspection and record queries.
- Error contracts and validation.

**Section sources**
- [README.md:120-126](file://README.md#L120-L126)
- [routes.rs:20-40](file://rust/crates/server/src/auth/routes.rs#L20-L40)
- [routes.rs:58-200](file://rust/crates/server/src/auth/routes.rs#L58-L200)

## Troubleshooting

### Postgres Cannot Connect

**Symptoms:**

- Server logs mention connecting to Postgres.
- Migrations fail or the process exits during initialization.
- PostgreSQL appears reachable but queries still fail.

**Likely Causes:**

- The Postgres container has not finished starting.
- `PG_DATABASE_URL` points to the wrong host, port, database, or password.
- The `public` schema path is not writable for the connecting user.
- Another Postgres instance is intercepting port `5432`.

**What to Check:**

1. Verify that compose shows the Postgres service running.
2. Confirm the `PG_DATABASE_URL` matches `POSTGRES_USER`, `POSTGRES_PASSWORD`, and `POSTGRES_DB` in the compose file.
3. Wait briefly after compose starts before launching the server.
4. Inspect `docker compose -f rust/infra/docker-compose.yml logs db`.

The migration runner explicitly sets the search path to `public` and runs compiled migrations from `./migrations/core`.

```mermaid
flowchart TD
    Start["Server Startup Fails Connecting to Postgres"] --> CheckCompose{"Postgres Service Running?"}
    CheckCompose -->|No| FixCompose["Check compose logs and port mapping"]
    CheckCompose -->|Yes| CheckUrl{"PG_DATABASE_URL Correct?"}
    CheckUrl -->|No| FixUrl["Fix host, port, database, username, password"]
    CheckUrl -->|Yes| CheckSchema{"Migrations Can Run?"}
    CheckSchema -->|No| CheckPermissions["Verify schema ownership and access"]
    CheckSchema -->|Yes| Retry["Restart server"]
```

**Diagram sources**
- [docker-compose.yml:1-8](file://rust/infra/docker-compose.yml#L1-L8)
- [migrate.rs:8-29](file://rust/crates/server/src/db/migrate.rs#L8-L29)

**Section sources**
- [main.rs:18-27](file://rust/crates/server/src/main.rs#L18-L27)
- [migrate.rs:8-29](file://rust/crates/server/src/db/migrate.rs#L8-L29)

### Redis Cannot Connect

**Symptoms:**

- Background workers for emails or webhooks fail to install.
- Session storage or cache-related errors appear.
- Commands succeed initially but later fail intermittently.

**Likely Causes:**

- Redis is not running.
- `REDIS_URL` is incorrect.
- Redis rejected the connection due to network policy or authentication.

**Remediation:**

1. Run `redis-cli ping` against localhost or `nc -zv 127.0.0.1 6379`.
2. Re-run `docker compose -f rust/infra/docker-compose.yml up -d redis`.
3. Verify `REDIS_URL=redis://127.0.0.1:6379`.
4. Restart the server.

### Port Conflicts

**Affected Ports:**

| Port | Default Consumer | Resolution |
|---|---:|---|
| `3000` | Nudge HTTP server | Change `NODE_PORT` or stop another process using it |
| `5432` | Postgres | Stop existing Postgres or add a compose port override |
| `6379` | Redis | Stop existing Redis or add a compose port override |

The Dockerfile exposes port `3000` and sets `NODE_PORT=3000`. The compose file maps container ports to the same host ports. If you change compose mappings, remember to update the corresponding environment variables.

### Invalid Configuration Errors

**Symptoms:**

- Startup fails before listing the HTTP port.
- Errors mention missing or invalid environment values.

**Common Fixes:**

| Error Signal | Likely Missing or Bad Value | Fix |
|---|---|---|
| Missing env error | `PG_DATABASE_URL`, `REDIS_URL`, or `APP_SECRET` | Export the value and restart |
| Invalid `NODE_ENV` | Not one of `development`, `production`, or `test` | Use one of the allowed values |
| Invalid duration | Token or session expiration string is malformed | Use integer seconds or values ending with `s`, `m`, `h`, or `d` |
| Zero value where positive is required | Some timeout or size was set to `0` | Set a strictly positive number |

The configuration loader reads values from `std::env`, coerces them, validates ranges, and returns structured errors rather than crashing with raw panics in normal parsing paths.

**Section sources**
- [config.rs:60-140](file://rust/crates/core/src/config.rs#L60-L140)

### Server Stops Quickly or Does Not Log Listening Port

**Symptoms:**

- No log line mentions the bound address.
- The process exits before serving requests.

**Diagnostic Steps:**

1. Check whether `NODE_PORT` is valid.
2. Verify no other process owns `3000`.
3. Capture server logs rather than relying on daemon mode alone.
4. Review the `main()` startup sequence.

The main function prints the configured node port once the listener is bound. If that line never appears, the failure occurred earlier—usually configuration, connection, or migration startup.

**Section sources**
- [main.rs:12-70](file://rust/crates/server/src/main.rs#L12-L70)

### Sign-Up Succeeds But Login Is Refused

This usually relates to email verification or session state.

**Checks:**

1. Determine whether email verification is enabled.
2. Check whether a mailer is configured.
3. Confirm the login endpoint being called matches the documented flow.
4. Inspect session cookies and CSRF-related headers when troubleshooting the frontend.

The authentication layer separates login-token issuance from final token exchange, which helps isolate credential validation, workspace membership, and email verification decisions.

**Section sources**
- [routes.rs:58-120](file://rust/crates/server/src/auth/routes.rs#L58-L120)
- [KNOWN_ISSUES.md:3-16](file://rust/KNOWN_ISSUES.md#L3-L16)

## Known Limitations

Some behaviors deserve extra attention when setting up or testing Nudge:

- Transactional email persistence and webhook queuing were validated against isolated Redis 7, but full live delivery parity is still open.
- Stale UI evidence captures should not be treated as proof of current UI behavior.
- Certain authenticated visual parities remain open.
- Test artifacts may remain in reference databases if E2E drivers have run previously.

These limitations mostly affect testing depth and advanced product surfaces. They should not prevent a clean local bootstrap of Postgres, Redis, and the backend.

**Section sources**
- [KNOWN_ISSUES.md:3-31](file://rust/KNOWN_ISSUES.md#L3-L31)

## Next Steps

After the server responds to the health check and you can register a user, the natural next steps depend on your goals.

| Goal | Recommended Action |
|---|---|
| Explore the CRM UI | Register the first user, select the workspace, and create a record or custom object |
| Contribute to the backend | Start with Cargo tests, formatting, and linting as defined by the workspace |
| Test authentication flows | Run the auth end-to-end scripts from `rust/tools/` |
| Compare behavior against the reference implementation | Use the parity tools referenced in `rust/FEATURE-PARITY.md` |
| Ship locally | Build the release binary and run it with secure `APP_SECRET` and persistent storage |

The repository tracks completion wave by wave. Before implementing major features, review the handoff and feature-parity files so you understand what has been measured, what is experimental, and what still needs parity testing.

**Section sources**
- [HANDOFF.md:140-184](file://rust/HANDOFF.md#L140-L184)
- [FEATURE-PARITY.md:12-19](file://rust/FEATURE-PARITY.md#L12-L19)