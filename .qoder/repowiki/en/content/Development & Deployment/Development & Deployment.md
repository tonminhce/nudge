# Development & Deployment

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [Cargo.toml](file://rust/Cargo.toml)
- [Dockerfile](file://rust/infra/Dockerfile)
- [docker-compose.yml](file://rust/infra/docker-compose.yml)
- [docker-compose.prod.yml](file://rust/infra/docker-compose.prod.yml)
- [ci.yml](file://.github/workflows/ci.yml)
- [auth-e2e.sh](file://rust/tools/auth-e2e.sh)
- [build-frontend.sh](file://rust/tools/build-frontend.sh)
- [Trunk.toml](file://rust/crates/front-app/Trunk.toml)
- [HANDOFF-2026-11-28.md](file://rust/HANDOFF-2026-11-28.md)
- [MAP.md](file://rust/MAP.md)
- [backend-surface-audit-2026-11-30.md](file://rust/parity/backend-surface-audit-2026-11-30.md)
- [icon-color-audit-2026-11-30.md](file://rust/parity/icons/icon-color-audit-2026-11-30.md)
- [empty-state-audit-2026-11-30.md](file://rust/parity/ui/empty-state-audit-2026-11-30.md)
- [hotkey-audit-2026-11-30.md](file://rust/parity/ui/hotkey-audit-2026-11-30.md)
- [transition-keyframe-audit-2026-11-30.md](file://rust/parity/ui/transition-keyframe-audit-2026-11-30.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Development Environment Setup](#development-environment-setup)
5. [CI/CD Pipeline](#cicd-pipeline)
6. [Testing Strategy](#testing-strategy)
7. [UI Parity and Port Audit Artifacts](#ui-parity-and-port-audit-artifacts)
8. [Docker-based Deployment](#docker-based-deployment)
9. [Production Deployment Patterns](#production-deployment-patterns)
10. [Performance and Capacity Planning](#performance-and-capacity-planning)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Contribution Workflow and Code Standards](#contribution-workflow-and-code-standards)
13. [Conclusion](#conclusion)

## Introduction
Nudge is a Rust-based, self-hosted CRM. It consists of:
- A compiled server using `axum`, `tokio`, and `sqlx`.
- A Postgres 16 database holding the workspace schemas.
- Redis 7 used for caches, sessions, and coordination.
- A Leptos frontend built to static assets and served through the server during development.
- Optional Tauri desktop support that can compile alongside the main workspace once its toolchains are installed.

The project uses a Rust workspace under `rust/`, ships deployment manifests under `rust/infra/`, and runs automated checks under `.github/workflows/`.

```mermaid
graph TB
    Client["Browser or Desktop App"] --> Server["nudge-server (Rust)"]
    Server --> Postgres["Postgres 16"]
    Server --> Redis["Redis 7"]
    DevBuild["Developer Build<br/>cargo + trunk"] --> FrontendStatic["Frontend Static Assets"]
    FrontendStatic --> Client
```

[No sources needed since this diagram shows conceptual workflow, not actual code structure]

**Section sources**
- [README.md:15-65](file://README.md#L15-L65)
- [README.md:66-140](file://README.md#L66-L140)
- [MAP.md:1-25](file://rust/MAP.md#L1-L25)

## Project Structure
The repository separates infrastructure, business logic, frontend assets, CI configuration, parity audits, and developer tools:

| Area | Responsibility | Key evidence |
|---|---|---|
| `rust/Cargo.toml` | Rust workspace root, crate members, shared dependencies, release optimization | Workspace members include core, server, and front-facing crates |
| `rust/crates/server` | API server: authentication, metadata engine, queries, storage, webhooks, email, migrations | Main application source tree |
| `rust/crates/core` | Shared primitives such as configuration, errors, identifiers | Cross-crate dependency |
| `rust/crates/front-app` | Leptos frontend application with static output | `index.html` and `dist/` snapshot present |
| `rust/crates/front-core` | Frontend client library, session/query helpers | Client-side logic used by the app |
| `rust/infra` | Docker build and Compose configurations | Development and production composition files |
| `rust/parity` | Reference comparisons, UI parity audits, backend surface audit, and integration snapshots | Source-of-truth for Twenty 2.61.0 port gaps |
| `.github/workflows/ci.yml` | GitHub Actions CI pipeline | Formatting, linting, unit tests, database integration tests, authenticated e2e |
| `rust/tools/*` | Developer scripts, E2E harnesses, parity tooling, SMTP sink, seed utilities | Local and CI test automation |

```mermaid
graph TB
    Root["Repository root"] --> RustWorkspace["rust/Cargo.toml"]
    RustWorkspace --> CoreCrate["crates/core"]
    RustWorkspace --> ServerCrate["crates/server"]
    RustWorkspace --> FrontApp["crates/front-app"]
    RustWorkspace --> FrontCore["crates/front-core"]
    Root --> InfraDir["rust/infra"]
    InfraDir --> DockerfileNode["Dockerfile"]
    InfraDir --> ComposeDev["docker-compose.yml"]
    InfraDir --> ComposeProd["docker-compose.prod.yml"]
    Root --> Parity["rust/parity"]
    Parity --> BackendAudit["Backend GraphQL surface audit"]
    Parity --> IconAudit["Icon color audit"]
    Parity --> UIAudits["UI audits<br/>empty state, hotkeys, transitions"]
    Root --> CIGitHub[".github/workflows/ci.yml"]
```

**Diagram sources**
- [Cargo.toml:1-15](file://rust/Cargo.toml#L1-L15)
- [Dockerfile:1-20](file://rust/infra/Dockerfile#L1-L20)
- [docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)
- [docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)
- [ci.yml:1-15](file://.github/workflows/ci.yml#L1-L15)
- [backend-surface-audit-2026-11-30.md:1-6](file://rust/parity/backend-surface-audit-2026-11-30.md#L1-L6)
- [icon-color-audit-2026-11-30.md:1-12](file://rust/parity/icons/icon-color-audit-2026-11-30.md#L1-L12)
- [empty-state-audit-2026-11-30.md:1-8](file://rust/parity/ui/empty-state-audit-2026-11-30.md#L1-L8)
- [hotkey-audit-2026-11-30.md:1-8](file://rust/parity/ui/hotkey-audit-2026-11-30.md#L1-L8)
- [transition-keyframe-audit-2026-11-30.md:1-8](file://rust/parity/ui/transition-keyframe-audit-2026-11-30.md#L1-L8)

**Section sources**
- [Cargo.toml:1-69](file://rust/Cargo.toml#L1-L69)
- [README.md:141-207](file://README.md#L141-L207)
- [MAP.md:1-120](file://rust/MAP.md#L1-L120)

## Core Components
The runtime stack has four primary concerns:

| Layer | Purpose | Details |
|---|---|---|
| Frontend | Dynamic UI and browser/desktop experience | Built via Trunk into static assets served from the server process |
| Server | HTTP router, GraphQL and REST endpoints, authentication, metadata engine, query runner | Written in Rust on axum/tokio/sqlx |
| Database | Data persistence and schema isolation | Postgres 16, one workspace per schema plus shared `core` metadata |
| Cache and Coordination | Sessions, tokens, rate limiting, background work | Redis 7 |

Configuration is environment-driven. The quick start requires setting the database URL, Redis URL, app secret, and optionally frontend-related URLs before starting the server.

**Section sources**
- [README.md:66-103](file://README.md#L66-L103)
- [Cargo.toml:16-69](file://rust/Cargo.toml#L16-L69)
- [README.md:110-140](file://README.md#L110-L140)

## Development Environment Setup

### Required Toolchain
- **Rust toolchain:** Version 1.85+ as declared in the Cargo workspace. The README also recommends Rust 1.85+, while the handoff records a locally tested toolchain version near 1.98.
- **Docker:** Used for Postgres 16, Redis 7, and building the server container image.
- **Trunk and wasm tooling:** The frontend is built with Trunk; Tauri tooling may be installed later for the desktop target.

**Section sources**
- [Cargo.toml:1-10](file://rust/Cargo.toml#L1-L10)
- [README.md:66-83](file://README.md#L66-L83)
- [HANDOFF-2026-11-28.md:8-24](file://rust/HANDOFF-2026-11-28.md#L8-L24)

### Starting Infrastructure Locally
Run the development services first:

```sh
docker compose -f rust/infra/docker-compose.yml up -d
```

This starts:
- Postgres 16 with user `postgres`, password `postgres`, and database `default`.
- Redis 7.

Health checking is configured for the Postgres service using `pg_isready`.

**Section sources**
- [README.md:66-83](file://README.md#L66-L83)
- [docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)

### Initializing the Database
On the first run, the server applies its SQLx migrations to create the baseline `core` metadata and workspace scaffolding. In CI, migration-specific and standard-object tests require `NUDGE_TEST_DATABASE_URL`; in local manual flows, use the same connection URL pattern passed to the server.

Typical variables for local development:

| Variable | Example purpose |
|---|---|
| `PG_DATABASE_URL` | Connect string for Postgres |
| `REDIS_URL` | Connect string for Redis |
| `APP_SECRET` | Application secret used for signing and key material |
| `SERVER_URL` | Public server URL used by auth redirects and links |
| `FRONTEND_URL` | Public frontend URL for SSO and token origins |
| `ENCRYPTION_KEY` | Optional encryption envelope key |
| `FILE_TOKEN_EXPIRES_IN` | File token expiration period |
| `STORAGE_LOCAL_PATH` | Path for local file storage, default `/var/lib/nudge-storage` |
| `AUTH_COOKIE_ALLOWED_ORIGINS` | Cookie origin allowlist |

**Section sources**
- [README.md:73-83](file://README.md#L73-L83)
- [docker-compose.prod.yml:25-42](file://rust/infra/docker-compose.prod.yml#L25-L42)
- [HANDOFF-2026-11-28.md:55-110](file://rust/HANDOFF-2026-11-28.md#L55-L110)

### Building and Running the Server
From `rust/`:

```sh
cargo build
cargo run -p nudge-server
```

After the process starts, verify it with the health endpoint.

**Section sources**
- [README.md:80-83](file://README.md#L80-L83)
- [ci.yml:64-122](file://.github/workflows/ci.yml#L64-L122)

### Frontend Build Tools
The frontend is a Leptos application:
- Build command: `./rust/tools/build-frontend.sh`, which runs Trunk in release mode.
- Trunk serves the development page at `127.0.0.1:8080`.
- Font assets and markup must be copied into the generated `dist/` directory before serving.
- The final app binary also embeds WASM via `wasm-bindgen 0.2.130`.

```mermaid
sequenceDiagram
    participant Dev as "Developer"
    participant Shell as "build-frontend.sh"
    participant Trunk as "Trunk"
    participant Dist as "Frontend dist/"

    Dev->>Shell: Run frontend build script
    Shell->>Trunk: Build release frontend
    Trunk-->>Dist: Generated JavaScript and CSS
    Shell->>Dist: Copy fonts and logo
    Dev->>Server: Start server so it serves static assets
```

**Diagram sources**
- [build-frontend.sh:1-7](file://rust/tools/build-frontend.sh#L1-L7)
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)

**Section sources**
- [build-frontend.sh:1-7](file://rust/tools/build-frontend.sh#L1-L7)
- [Trunk.toml:1-9](file://rust/crates/front-app/Trunk.toml#L1-L9)
- [README.md:120-140](file://README.md#L120-L140)

## CI/CD Pipeline
The GitHub Actions pipeline runs on push to `main` and on pull requests. It executes three jobs:

| Job | Trigger condition | Responsibilities |
|---|---|---|
| `gate` | Every PR and `main` push | Install stable toolchain with `rustfmt` and `clippy`, check formatting, enforce clippy warnings as errors, run unit tests for `nudge-server` and `nudge-core` |
| `db-tests` | Runs after `gate` | Starts a temporary Postgres service and runs migration and standard-object integration suites against `NUDGE_TEST_DATABASE_URL` |
| `e2e` | Runs after `gate` | Starts Postgres and Redis, builds the debug server, boots it, polls `/healthz`, then runs the authenticated end-to-end suite twice: once with normal refresh-token reuse grace and once with grace disabled |

```mermaid
sequenceDiagram
    participant GH as "GitHub Actions"
    participant Gate as "gate"
    participant DBTests as "db-tests"
    participant E2E as "e2e"

    GH->>Gate: Check formatting and lint
    GH->>Gate: cargo test -p nudge-server -p nudge-core
    Gate-->>DBTests: Success
    GH->>DBTests: Start Postgres 16
    DBTests->>DBTests: Run workspace_migrations and standard_objects
    Gate-->>E2E: Success
    GH->>E2E: Start Postgres and Redis
    E2E->>E2E: Build nudge-server
    E2E->>E2E: Boot server and wait for /healthz
    E2E->>E2E: Run auth-e2e.sh normally
    E2E->>E2E: Restart server with zero reuse grace
    E2E->>E2E: Run auth-e2e.sh with expected rotation behavior
```

**Diagram sources**
- [ci.yml:1-122](file://.github/workflows/ci.yml#L1-L122)

**Section sources**
- [ci.yml:1-62](file://.github/workflows/ci.yml#L1-L62)
- [ci.yml:64-122](file://.github/workflows/ci.yml#L64-L122)

## Testing Strategy

### Unit Tests
Unit tests cover business logic without requiring Postgres or Redis. CI runs them under the `gate` job for `nudge-server` and `nudge-core`. These tests should remain fast, deterministic, and free of external I/O.

### Integration Tests
Database-backed integration tests execute under the `db-tests` job:
- Workspace migration tests validate applied DDL against expectations.
- Standard object tests validate metadata-driven schemas seeded or generated by the server.

They connect to the ephemeral Postgres service through `NUDGE_TEST_DATABASE_URL`.

### End-to-End Test Suite
The E2E suite validates authenticated user workflows over real HTTP:
- User registration, workspace creation, login, token exchange, refresh renewal, logout.
- Session cookie handling and CSRF protection.
- Behavior with and without refresh-token reuse grace.

It is implemented primarily in `rust/tools/auth-e2e.sh`, invoked from the CI `e2e` job.

```mermaid
flowchart TD
    Start["Start e2e"] --> AuthFlow["Register, sign in, exchange token, renew session"]
    AuthFlow --> GraceTest["Verify refresh token reuse under grace window"]
    GraceTest --> Logout["Sign out and verify rotation rules"]
    Logout --> CookieFlow["Create session cookie flow"]
    CookieFlow --> CSFSCheck{"CSRF origin valid?"}
    CSFSCheck -->|"Yes"| CookieAuth["Read profile using session cookie"]
    CSFSCheck -->|"No"| Blocked["Block foreign-origin CSRF"]
    CookieAuth --> Exit["Report test results"]
    Blocked --> Exit
```

**Diagram sources**
- [ci.yml:64-122](file://.github/workflows/ci.yml#L64-L122)
- [auth-e2e.sh:1-120](file://rust/tools/auth-e2e.sh#L1-L120)

**Section sources**
- [ci.yml:14-62](file://.github/workflows/ci.yml#L14-L62)
- [ci.yml:64-122](file://.github/workflows/ci.yml#L64-L122)
- [auth-e2e.sh:1-120](file://rust/tools/auth-e2e.sh#L1-L120)

## UI Parity and Port Audit Artifacts

This page documents the existing parity surfaces already covered in the repository’s parity documentation. The additional audit artifacts created for this slice are not new testing systems; they are reference comparisons that identify concrete differences between Nudge’s current port and Twenty 2.61.0. They should drive targeted changes and captures rather than replacing the operational guidance below.

### Backend GraphQL Surface Audit
The backend surface audit enumerates every upstream resolver query and mutation, then compares operation names with the metadata root-field allowlist in the server implementation. The outcome reports upstream resolver queries and mutations and flags operations missing from the dedicated metadata root-field allowlist. An operation not listed does not necessarily mean it is unreachable: generic object CRUD and REST routes can still expose functionality. Each gap needs a decision before being ported, either by adding a root field, routing through the appropriate generic layer, or explicitly marking it out of scope.

Current characteristics of the audit:
- Upstream resolver queries and mutations are counted and grouped.
- Missing entries are attributed to their source resolver file.
- Allowlist gaps require an explicit porting decision rather than automatic inclusion.
- Coverage continues wherever new metadata root fields or API gateways change.

**Section sources**
- [backend-surface-audit-2026-11-30.md:1-6](file://rust/parity/backend-surface-audit-2026-11-30.md#L1-L6)
- [backend-surface-audit-2026-11-30.md:6-15](file://rust/parity/backend-surface-audit-2026-11-30.md#L6-L15)

### Icon Color Audit
The icon color audit scans upstream TypeScript and TSX files for components receiving an explicit `color=` prop, buckets those values, and maps the findings to the generated Nudge icon set, which renders icons with `currentColor`. This means the parity responsibility is usually at the call site and theme-token mapping, not inside the generated SVG catalog itself.

Key conclusions:
- The dominant upstream pattern is a design-token expression supplied at the call site.
- The generated Nudge icon set expects color to come from the caller.
- A small number of call sites pass fixed colors directly and should be checked individually.
- Each divergent component call should reproduce hover, active, and disabled state behavior.

Operational use:
- Match each upstream icon usage to its Nudge call site.
- Verify that the correct design token or semantic color is passed.
- Capture reference and Nudge screenshots when transitions differ.
- Record divergences in the UI parity backlog with file and line references.

**Section sources**
- [icon-color-audit-2026-11-30.md:1-21](file://rust/parity/icons/icon-color-audit-2026-11-30.md#L1-L21)
- [icon-color-audit-2026-11-30.md:22-52](file://rust/parity/icons/icon-color-audit-2026-11-30.md#L22-L52)

### Empty-State Audit
The empty-state audit extracts empty-state component usages from the upstream frontend, including record-grid placeholders, settings placeholders, and related copy. For the objects plane, the recorded states cover:
- Plain grid empty state.
- Permission-denied state.
- Remote-table state.
- Deleted view state.
- Load-failure state.

Important limitations:
- Nudge currently covers only some of these cases, primarily the plain “no records found” scenario.
- Many upstream settings domains have not been ported yet.
- Placeholder copy should be introduced only for ported surfaces.

Operational use:
- Port the remaining record-grid empty states together with icons and actions.
- Capture reference wire, DOM, and interaction behavior.
- Compare against Nudge and record deviations with precise locations.
- When adding a settings domain, reuse the documented placeholder copy.

**Section sources**
- [empty-state-audit-2026-11-30.md:1-16](file://rust/parity/ui/empty-state-audit-2026-11-30.md#L1-L16)
- [empty-state-audit-2026-11-30.md:17-45](file://rust/parity/ui/empty-state-audit-2026-11-30.md#L17-L45)

### Hotkey Audit
The hotkey audit lists every upstream keyboard registration and maps it against Nudge’s native Leptos keyboard handling across record indices, command menu, side panels, authentication, and input components. Nudge already implements important baseline behaviors:
- Escape closes layered overlays.
- Enter activates focused rows and submits forms.
- Tab/Shift+Tab focus trapping is scoped to the routed side panel.
- The command menu uses open hotkeys and active-descendant navigation.
- Menus and tabs implement roving focus.

Open coverage areas include many record-table interactions, board-view navigation, dropdown escaping, multi-selection, form submissions, and compositional hotkeys such as sending emails or running workflows.

Operational use:
- Treat each upstream registration as a verification checklist item.
- Confirm that the same key fires the same action in Nudge with the same focus scope.
- Capture before-and-after browser scenarios for behavioral gaps.
- Track unmatched registrations in the UI parity tracker with exact source locations.

**Section sources**
- [hotkey-audit-2026-11-30.md:1-15](file://rust/parity/ui/hotkey-audit-2026-11-30.md#L1-L15)
- [hotkey-audit-2026-11-30.md:16-108](file://rust/parity/ui/hotkey-audit-2026-11-30.md#L16-L108)

### Transition and Keyframe Audit
The transition and keyframe audit compares upstream CSS transitions and `@keyframes` definitions with Nudge’s CSS and generated token outputs. Two different patterns emerge:

| Concern | Finding | Port implication |
|---|---|---|
| Interaction transitions | Upstream clusters around 0.14s–0.2s with plain `ease` | Adjust duration and easing for meaningful UI motion rather than copying ambient animations |
| Keyframe catalog | Nudge defines more keyframes after hash normalization; several missing keys belong to surfaces not yet ported | Port only keyframes exercised by ported components, label unportable or unused entries as not applicable |

Operational use:
- Group changes by whether they affect a ported surface.
- Keep timing, easing, and pixel animation aligned where the surface is active.
- Avoid attributing unported surface gaps to the current change unless the relevant feature is included.
- Capture wire, DOM, and visual behavior when introducing new motion.

**Section sources**
- [transition-keyframe-audit-2026-11-30.md:1-8](file://rust/parity/ui/transition-keyframe-audit-2026-11-30.md#L1-L8)
- [transition-keyframe-audit-2026-11-30.md:9-38](file://rust/parity/ui/transition-keyframe-audit-2026-11-30.md#L9-L38)
- [transition-keyframe-audit-2026-11-30.md:39-80](file://rust/parity/ui/transition-keyframe-audit-2026-11-30.md#L39-L80)

## Docker-based Deployment

### Image Construction
The Dockerfile performs a staged build:
1. A Rust builder image compiles `nudge-server` in release mode.
2. A slim Debian image installs certificates, creates a dedicated non-root user `nudge`, prepares `/var/lib/nudge-storage`, and copies the compiled binary.
3. The container exposes port 3000, runs as the unprivileged `nudge` user, and sets `STORAGE_LOCAL_PATH` and `NODE_PORT`.

```mermaid
flowchart TD
    Source["Cargo manifest and sources"] --> Builder["rust:1-bookworm<br/>cargo build --release"]
    Builder --> Artifact["Release binary"]
    Base["debian:bookworm-slim"] --> User["Create nudge user and storage path"]
    Artifact --> Runtime["Final image"]
    User --> Runtime
    Runtime --> Entrypoint["ENTRYPOINT nudge-server"]
```

**Diagram sources**
- [Dockerfile:1-20](file://rust/infra/Dockerfile#L1-L20)

**Section sources**
- [Dockerfile:1-20](file://rust/infra/Dockerfile#L1-L20)

### Development Composition
Use `rust/infra/docker-compose.yml` for local development. It publishes Postgres on port 5432 and Redis on port 6379 to the host.

### Production-style Composition
Use `rust/infra/docker-compose.prod.yml` when you need:
- Environment variable validation through `${VAR:?message}` patterns.
- Health-dependent startup ordering (`db` healthy before `server`; `redis` started before `server`).
- Persistent volumes for Postgres data and file storage.
- Separation between public ports and internal service discovery.

Key variables required in production:

| Variable | Notes |
|---|---|
| `POSTGRES_PASSWORD` | Required by the Postgres service definition |
| `SERVER_URL` | Required by the server; should point to the trusted public server address |
| `FRONTEND_URL` | Required by the server; should match the deployed frontend origin |
| `APP_SECRET` | Signing and application secret |
| `ENCRYPTION_KEY` | Optional encryption envelope key |
| `FILE_TOKEN_EXPIRES_IN` | Optional file token lifetime |
| `STORAGE_LOCAL_PATH` | Local file storage path; mounted as `file-storage` |
| `AUTH_COOKIE_ALLOWED_ORIGINS` | Optional cookie origin allowlist |

```mermaid
graph TB
    ProdCompose["docker-compose.prod.yml"] --> Db["db (Postgres 16)<br/>db-data volume"]
    ProdCompose --> Cache["redis (Redis 7)"]
    ProdCompose --> App["server (built image)<br/>file-storage volume"]
    App --> Db
    App --> Cache
```

**Diagram sources**
- [docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)

**Section sources**
- [docker-compose.yml:1-12](file://rust/infra/docker-compose.yml#L1-L12)
- [docker-compose.prod.yml:1-43](file://rust/infra/docker-compose.prod.yml#L1-L43)

## Production Deployment Patterns

### Reverse Proxy and SSL Termination
Nudge exposes an HTTP service on port 3000 inside its container. For production:
- Place a reverse proxy or managed ingress in front of the container.
- Terminate TLS at the edge.
- Forward `Host`, `X-Forwarded-Proto`, and `Origin` headers to preserve CSRF and redirect behavior.
- Set `FRONTEND_URL` to the public frontend domain and `SERVER_URL` to the trusted backend origin.

Do not expose Postgres or Redis directly to untrusted networks.

**Section sources**
- [docker-compose.prod.yml:14-42](file://rust/infra/docker-compose.prod.yml#L14-L42)

### Authentication Cookie Origins
CSRF checks validate request origins. When running behind a reverse proxy or subdomain layout:
- Configure `AUTH_COOKIE_ALLOWED_ORIGINS` appropriately.
- Ensure the frontend, API, and any OAuth/SAML/OIDC redirect targets share consistent trusted origins.
- Confirm that the cookie opt-in header remains consistent across all client flows.

**Section sources**
- [docker-compose.prod.yml:38-42](file://rust/infra/docker-compose.prod.yml#L38-L42)
- [README.md:141-174](file://README.md#L141-L174)

### Database Backups
Important items for backups include:
- The Postgres data volume attached to the `db` service.
- The shared `core` schema containing credentials, roles, applications, sessions, and metadata.
- Workspace schemas that hold application data.
- File attachments stored under the mounted `file-storage` volume if using local storage.

Recommended operational controls:
- Perform logical dumps of the relevant Postgres databases for restore portability.
- Snapshot persistent volumes where supported by your platform.
- Keep backup credentials separate from application secrets.
- Test restores regularly because the application depends on specific extension state and baseline schemas.

**Section sources**
- [docker-compose.prod.yml:1-12](file://rust/infra/docker-compose.prod.yml#L1-L12)
- [README.md:110-140](file://README.md#L110-L140)

### Monitoring and Observability
Current runtime components suggest these monitoring surfaces:
- HTTP health probe at `/healthz`, already used by CI and suitable as a readiness/liveness probe.
- Process-level observability through system monitors and logs emitted by the server.
- Database metrics through the Postgres exporter.
- Redis metrics through the Redis exporter.
- Disk usage for `db-data` and `file-storage`.
- Error-rate alerts for authentication endpoints based on reverse-proxy access logs.

**Section sources**
- [ci.yml:90-108](file://.github/workflows/ci.yml#L90-L108)
- [Dockerfile:10-20](file://rust/infra/Dockerfile#L10-L20)

### Scaling Considerations
Recommended scaling model:
- Run multiple horizontally scaled instances of `nudge-server` behind a load balancer.
- Externalize sessions, cache, queues, and durable operations to Redis or a dedicated queue store as workload complexity increases.
- Use a managed Postgres instance or read replicas if write volume becomes a bottleneck.
- Use an S3-compatible or distributed file driver instead of the local filesystem if multi-instance file sharing is required.
- Tune database connection pooling and worker concurrency based on CPU, memory, and disk I/O.

The current configuration documents single-process behavior around refresh token renewal and basic Redis-backed sessions. Larger deployments should evaluate message durability and queue semantics rather than relying only on in-process Tokio workers.

**Section sources**
- [HANDOFF-2026-11-28.md:79-95](file://rust/HANDOFF-2026-11-28.md#L79-L95)
- [docker-compose.prod.yml:14-42](file://rust/infra/docker-compose.prod.yml#L14-L42)

## Performance and Capacity Planning

### Release Build Optimization
The workspace uses optimized release characteristics:
- Size-oriented optimizations and LTO.
- A single code generation unit for the workspace release profile.
- Panic abort and stripping enabled.
- Extra per-package overrides for `nudge-server` and `nudge-core`.

This produces a compact, performant production binary but reduces debugging symbols compared to development builds.

### Baseline Capacity
Nudge is designed as a compiled server with Postgres as the primary data store. Expect:
- Low idle memory for simple deployments.
- Database scaling decisions to dominate capacity planning.
- Redis scaling decisions focused on session volume, cache hit rate, and event processing throughput.
- File storage capacity depending on attachment volume and retention policy.

### Tunable Parameters Worth Reviewing
| Parameter | Recommendation |
|---|---|
| `APP_SECRET` | Use a long, random, securely provisioned value |
| `ENCRYPTION_KEY` | Provision separately for encryption at rest envelopes |
| `FILE_TOKEN_EXPIRES_IN` | Shorten for sensitive environments; increase for large file downloads |
| `AUTH_COOKIE_ALLOWED_ORIGINS` | Restrict to known frontend domains |
| Postgres connection limits | Match worker concurrency and pool size |
| File storage backend | Prefer durable or distributed storage for multi-instance deployment |

**Section sources**
- [Cargo.toml:50-69](file://rust/Cargo.toml#L50-L69)
- [docker-compose.prod.yml:25-42](file://rust/infra/docker-compose.prod.yml#L25-L42)

## Troubleshooting Guide

### Common Startup Problems
| Symptom | Likely cause | Resolution |
|---|---|---|
| Server fails to connect to the database | Missing or incorrect `PG_DATABASE_URL` | Verify network reachability, credentials, and Postgres availability |
| Server reports Redis issues | Missing `REDIS_URL` or unreachable Redis | Start Redis and pass a correct connection string |
| CSRF failures behind a proxy | Wrong or missing frontend/server origins | Set `FRONTEND_URL`, `SERVER_URL`, and `AUTH_COOKIE_ALLOWED_ORIGINS` |
| File upload or download path missing | Local storage path not created or not writable | Mount `file-storage` and ensure `STORAGE_LOCAL_PATH` exists |
| Port conflict locally | Another process owns 3000, 5432, 6379, or 8080 | Change compose ports, server port, or frontend dev port |

**Section sources**
- [docker-compose.prod.yml:14-42](file://rust/infra/docker-compose.prod.yml#L14-L42)
- [Trunk.toml:3-7](file://rust/crates/front-app/Trunk.toml#L3-L7)

### Authentication Troubleshooting
| Symptom | Likely cause | Resolution |
|---|---|---|
| Login rejected after sign-up | Email verification required but user has not confirmed | Verify the verification flag, check email delivery, or configure testing mode appropriately |
| Refresh token fails after renewal | Rotation behavior differs when reuse grace is disabled | Test both normal and strict rotation modes |
| Session cookie ignored | Missing opt-in or wrong origin | Include session cookie opt-in headers consistently and set allowed origins |
| SSO callback fails | OIDC/SAML provider misconfiguration | Validate issuer, client ID, secret, and redirect URI |

**Section sources**
- [HANDOFF-2026-11-28.md:13-53](file://rust/HANDOFF-2026-11-28.md#L13-L53)
- [HANDOFF-2026-11-28.md:55-95](file://rust/HANDOFF-2026-11-28.md#L55-L95)

### Database Migration Troubleshooting
If migrations appear rerun or fail:
- Confirm the connection uses the expected database.
- Avoid modifying `_sqlx_migrations` directly.
- Compare migrated schema against the reference schema where parity checks are available.
- Ensure extensions and functions required by the baseline schema are present.

**Section sources**
- [README.md:110-140](file://README.md#L110-L140)
- [ci.yml:31-62](file://.github/workflows/ci.yml#L31-L62)

### E2E Failures
If the authenticated E2E suite flaps:
- Check whether `/healthz` becomes healthy before requests begin.
- Ensure CI does not reuse stale processes; the job kills the server after each scenario.
- Confirm `REFRESH_TOKEN_REUSE_GRACE_PERIOD` matches the expected scenario branch.
- Inspect environment variables such as `BASE`, `EMAIL`, and `SUBDOMAIN`, which are randomized per run.

**Section sources**
- [ci.yml:64-122](file://.github/workflows/ci.yml#L64-L122)
- [auth-e2e.sh:1-40](file://rust/tools/auth-e2e.sh#L1-L40)

## Contribution Workflow and Code Standards

### Repository Guidelines
- Read the project map, decisions, glossary, handoff notes, feature parity, and rules before proposing major changes.
- The port is aligned with Twenty 2.61.0; maintain compatibility unless explicitly changing scope.
- Each wave should build, pass tests, and run end-to-end validation before advancing.

### Before Submitting Changes
At least run:
```sh
cd rust
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p nudge-server -p nudge-core
```

For workspace-scale validation recorded in recent handoffs, the recommended gate includes `tools/test-workspace.sh`.

**Section sources**
- [MAP.md:1-20](file://rust/MAP.md#L1-L20)
- [MAP.md:25-52](file://rust/MAP.md#L25-L52)
- [README.md:186-200](file://README.md#L186-L200)
- [HANDOFF-2026-11-28.md:8-24](file://rust/HANDOFF-2026-11-28.md#L8-L24)

### Code Standards
Based on the repository’s established conventions:
- Do not inline comments in code when following the active goal constraints.
- Disable lints explicitly with `#[expect(...)]` including a reason rather than using blanket `#[allow]`.
- Do not use `unwrap`, `expect`, or `panic!` in functions returning errors from upstream interfaces.
- Prefer explicit error propagation and structured error types defined in `nudge-core`.

**Section sources**
- [HANDOFF-2026-11-28.md:8-24](file://rust/HANDOFF-2026-11-28.md#L8-L24)

### Pull Request and Review Expectations
- Explain the problem, referenced waves, and affected areas of the metadata, query, auth, or frontend surface.
- Attach test updates where relevant.
- If parity matters, document whether changes match Twenty 2.61.0 behavior.
- Run formatting and lint checks locally before opening a pull request.
- Anticipate review for security-sensitive changes such as authentication, permissions, cookies, SSO, CSRF, token rotation, and file storage.

When UI or API changes relate to port parity, attach evidence from the relevant audit artifact:
- Backend surface gaps should justify why a new GraphQL root field or REST route is necessary.
- Icon changes should confirm that design-token color values are passed at call sites.
- Empty-state changes should include wire, copy, icon, and action comparisons.
- Keyboard changes should demonstrate focus scope and key bindings across representative surfaces.
- Motion changes should distinguish ported surfaces from not-yet-ported features.

### Security and Secrets
- Treat `APP_SECRET`, `ENCRYPTION_KEY`, database credentials, and SSO secrets as production secrets.
- Do not log or commit credential material.
- Prefer short-lived tokens and secure file handling, consistent with the email token and session approaches documented in handoff and parity contexts.

**Section sources**
- [HANDOFF-2026-11-28.md:96-134](file://rust/HANDOFF-2026-11-28.md#L96-L134)

## Conclusion
Nudge’s development and deployment model centers on a compiled Rust server, Postgres, and Redis. Developers boot infrastructure with Docker, initialize the database through migrations, build the frontend with Trunk, and verify behavior through unit, integration, and authenticated end-to-end tests. Production deployment composes the server as a container behind a reverse proxy, with TLS terminated at the edge and secrets supplied through environment variables.

The parity audit artifacts added in this slice expand visibility into port gaps without changing how the system is developed or shipped. Use the backend surface audit for API entrypoints, the icon color audit for call-site tokens, the empty-state audit for record-grid and settings placeholders, the hotkey audit for keyboard interactions, and the transition/keyframe audit for motion. Treat these files as checklists guiding targeted implementation and capture updates rather than independent test suites.

The most important operational responsibilities are:
- Keeping database and Redis reachable and properly secured.
- Validating origins and secrets for authentication and SSO.
- Backing up both Postgres data and attached file storage.
- Monitoring health, logs, error rates, and storage capacity.
- Maintaining parity and test gates when contributing to the port and feature waves.

[No sources needed since this section summarizes without analyzing specific files]