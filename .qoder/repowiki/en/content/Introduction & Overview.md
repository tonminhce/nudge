# Introduction & Overview

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [rust/Cargo.toml](file://rust/Cargo.toml)
- [rust/FEATURE-PARITY.md](file://rust/FEATURE-PARITY.md)
- [rust/PORTING_STATUS.md](file://rust/PORTING_STATUS.md)
- [rust/HANDOFF-2026-11-28.md](file://rust/HANDOFF-2026-11-28.md)
- [rust/MAP.md](file://rust/MAP.md)
- [rust/DECISIONS.md](file://rust/DECISIONS.md)
- [rust/GLOSSARY.md](file://rust/GLOSSARY.md)
- [rust/research/data-model.md](file://rust/research/data-model.md)
- [rust/research/workspace-migrations.md](file://rust/research/workspace-migrations.md)
- [rust/research/frontend-architecture.md](file://rust/research/frontend-architecture.md)
- [rust/baseline/public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [rust/baseline/core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [rust/baseline/workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [rust/parity/ui/nudge-people-wire-2026-11-30.json](file://rust/parity/ui/nudge-people-wire-2026-11-30.json)
- [rust/parity/backend/after-live-root-probe.json](file://rust/parity/backend/after-live-root-probe.json)
- [rust/UI_PARITY.md](file://rust/UI_PARITY.md)
- [rust/parity/settings/leaf/leaf-diff.json](file://rust/parity/settings/leaf/leaf-diff.json)
- [rust/parity/settings/leaf/leaf-diff.md](file://rust/parity/settings/leaf/leaf-diff.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Current Development Status](#current-development-status)
3. [Project Structure](#project-structure)
4. [Core Components](#core-components)
5. [Architecture Overview](#architecture-overview)
6. [Live Backend Surface Probe](#live-backend-surface-probe)
7. [Detailed Component Analysis](#detailed-component-analysis)
8. [Dependency Analysis](#dependency-analysis)
9. [Performance Considerations](#performance-considerations)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)
12. [Appendices](#appendices)

## Introduction
Nudge is a high-performance, self-hosted customer relationship management platform with the explicit goal of matching the feature set and behavior of the Twenty CRM reference implementation. It is being built from scratch in Rust so that teams can run an instant-loading CRM on minimal hardware while retaining full ownership of their data, schema, API, integrations, and deployment.

At its core, Nudge manages people, companies, deals, activities, permissions, file storage, search, workflows, and automation. Those business concerns are layered over a dynamic metadata engine that turns runtime object and field definitions into real Postgres tables, columns, indexes, views, GraphQL resolvers, REST endpoints, and UI screens—without requiring redeployment for ordinary schema changes.

The project currently references the `twenty/v2.61.0` release as its feature and behavior benchmark. The port targets maximum parity with that upstream version rather than defining its own reduced surface area. Where parity differs, it is measured through live database comparisons, GraphQL and REST scenario probes, frontend screenshot and DOM differencing, SQL baseline verification, workspace test suites, and browser evidence artifacts.

### Purpose and Positioning
| Dimension | Description |
|---|---|
| **Primary domain** | People, company, deal, activity, permission, workflow, integration, and search management |
| **Target users** | Teams that want an open, self-hosted CRM that loads quickly, uses modest resources, and exposes a complete API surface |
| **Reference target** | Twenty CRM `twenty/v2.61.0`, commit `4bac2940dcdcbf4bb4c974b628cd5e1b0a2e37e0` |
| **Licensing stance** | Open source product where every listed wave contributes to one shared codebase instead of paywall-gated features |
| **Deployment model** | Self-hosted server, Postgres, Redis, optional S3-compatible storage; desktop app through Tauri |

**Section sources**
- [README.md:34-70](file://README.md#L34-L70)
- [rust/PORTING_STATUS.md:1-8](file://rust/PORTING_STATUS.md#L1-L8)
- [rust/RULES.md:52-54](file://rust/RULES.md#L52-L54)

### Key Differentiators
- **Compiled Rust backend:** A compiled server running under Tokio provides low cold-start latency, small idle memory usage, predictable tail latency, and concurrency that scales across CPU cores rather than relying on multiple interpreted Node or PHP processes.
- **Workspace-per-schema multi-tenancy:** Each workspace lives in its own Postgres schema, with shared metadata stored separately in the `core` schema. Records are isolated at the database level.
- **Dynamic metadata engine:** Users can create objects, fields, relations, indices, aggregations, validations, names, search terms, orders, and other structure through the platform, and the query layer, API layer, permissions layer, and UI adapt at runtime.
- **Real-time collaboration foundation:** Server-sent events power live records updates, presence, command-menu queries, optimistic mutation responses, cache invalidation, and query projection updates on the front end.
- **Measured parity process:** Features are classified by evidence, not status claims. Tests, checksums, baseline SQL, parity scripts, browser snapshots, wire captures, and end-to-end scripts anchor each verified claim.

**Section sources**
- [README.md:70-155](file://README.md#L70-L155)
- [rust/research/workspace-migrations.md:1-50](file://rust/research/workspace-migrations.md#L1-L50)
- [rust/research/frontend-architecture.md:1-50](file://rust/research/frontend-architecture.md#L1-L50)
- [rust/FEATURE-PARITY.md:1-15](file://rust/FEATURE-PARITY.md#L1-L15)

## Current Development Status
Nudge’s progress is organized as waves: research, server foundation, authentication and access control, the metadata engine, record APIs, user interfaces, files/search/import-export, then automations and AI agents. The current baseline emphasizes verified parity rather than incomplete visual similarity.

| Wave | Current intent |
|---|---|
| Wave 0 | Research and architecture decisions |
| Wave 1 | Server foundation, configuration, Postgres/Redis, migrations, health endpoint |
| Wave 2 | Authentication, workspaces, roles, permissions, SSO, invitations, session security |
| Wave 3 | Metadata engine and live schema management |
| Wave 4 | GraphQL and REST record APIs |
| Wave 5 | Web UI and Tauri desktop application |
| Wave 6 | Files, webhooks, search, import/export, activities |
| Wave 7 | Workflows, email/calendar sync, AI agents |

At the latest recorded baseline, the repository contains substantial working implementations across the server, metadata validation, standard objects, record read/write pathways, permissions, transactional email templates, webhook dispatch, and several Leptos-based frontend modules—but not all Twenty 2.61.0 product screens, workflows, integrations, or platform surfaces have been closed.

**Section sources**
- [README.md:155-174](file://README.md#L155-L174)
- [rust/PORTING_STATUS.md:9-23](file://rust/PORTING_STATUS.md#L9-L23)
- [rust/FEATURE-PARITY.md:5-23](file://rust/FEATURE-PARITY.md#L5-L23)

### UI Parity Tracking Dashboards
The repository ships multiple parity dashboards under `rust/parity` that track the ongoing port from Twenty 2.61.0 into Nudge’s Rust + Leptos stack:

- **Backend shape diffs:** Live backend root probes and wire comparison artifacts verify authenticated `/metadata` and `/graphql` roots, upstream-only field contracts, nested record paths, and object-name accuracy against a scratch database and captured Twenty sessions.
- **Icon and design-token audits:** Tabler catalogs, custom SVG assets, generator regeneration checks, icon contract tests, and computed geometry/capability evidence compare generated icon components against the upstream catalog.
- **Settings-leaf diff reports:** Automated leaf-level rendering comparisons cover `settings-profile`, `settings-community`, and `settings-experience`, reporting missing/extra nodes and style/geometry deltas between the reference Twenty experience and Nudge’s rendered view.
- **Command-menu, drawer-tabs, empty-state, head-record-show, hotkey, and objects-plane captures:** Browser recordings, DOM diffs, JSON assertions, screenshot comparators, pixel-region tools, and text diffs exercise navigation, menus, filters, layout grids, hotkeys, settings shells, and screen-specific behavior.

Two notable merged efforts affect what is visible under these dashboards:

1. **Command-menu object-filter restyling against the Twenty reference popup.** Command-menu behavior, portal wrapping, item metrics, focus behavior, and computed styles are documented through command-menu evidence files, while icon and port audit artifacts in `rust/parity/icons` anchor the visual vocabulary used by the menu.
2. **Settings-experience leaf port closing all visible-node differences.** The automated leaf diff shows equal reference and Nudge node counts (`reference 49`, `nudge 49`) for the settings-experience route, with only non-visible-node residuals remaining (for example, a localized day-name text difference). Residual style/geometry deltas around labels, inputs, headings, and formatting previews still exist, but they no longer represent missing or extra interactive setting nodes.

Readers should use the following evidence paths rather than assuming the page itself enumerates every parity artifact:
- Command-menu and UI parity summaries: [`rust/UI_PARITY.md`](file://rust/UI_PARITY.md)
- Settings leaf comparison script input routes and artifacts: [`rust/tools/diff-settings-leaf.mjs`](file://rust/tools/diff-settings-leaf.mjs), [`rust/parity/settings/leaf/leaf-diff.json`](file://rust/parity/settings/leaf/leaf-diff.json), [`rust/parity/settings/leaf/leaf-diff.md`](file://rust/parity/settings/leaf/leaf-diff.md)
- Icon/port comparison outputs: [`rust/parity/icons/`](file://rust/parity/icons/)
- Command-menu/browser/UI capture entries: [`rust/parity/ui/`](file://rust/parity/ui/)

These dashboards complement broader documentation like `FEATURE-PARITY.md` and `PORTING_STATUS.md` by tying status claims to concrete measurements instead of narrative checkmarks.

**Section sources**
- [rust/UI_PARITY.md:1-40](file://rust/UI_PARITY.md#L1-L40)
- [rust/UI_PARITY.md:1371-1422](file://rust/UI_PARITY.md#L1371-L1422)
- [rust/parity/settings/leaf/leaf-diff.json:1-80](file://rust/parity/settings/leaf/leaf-diff.json#L1-L80)
- [rust/parity/settings/leaf/leaf-diff.md:1-100](file://rust/parity/settings/leaf/leaf-diff.md#L1-L100)
- [rust/tools/diff-settings-leaf.mjs:1-12](file://rust/tools/diff-settings-leaf.mjs#L1-L12)

## Project Structure
The repository separates platform-wide documentation and Docker configuration from the Rust workspace that implements the actual system. The Rust workspace contains:
- Shared primitives (`crates/core`)
- The production API server (`crates/server`)
- Frontend packages including the app shell, core client library, and component design system (`crates/front-app`, `crates/front-core`, `crates/front-ui`)
- Baseline SQL dumps from the Twenty reference (`rust/baseline`)
- Parity tools, E2E helpers, schema verification scripts, and research notes (`rust/tools`, `rust/research`, `rust/parity`)

```mermaid
graph TB
    Root["Repository root"] --> Readme["README.md"]
    Root --> Rust["Rust workspace"]
    Rust --> Core["crates/core<br/>shared primitives"]
    Rust --> Server["crates/server<br/>API server, metadata, query, permissions"]
    Rust --> FrontApp["crates/front-app<br/>Leptos application"]
    Rust --> FrontCore["crates/front-core<br/>client, SSE, metadata cache, query builder"]
    Rust --> FrontUI["crates/front-ui<br/>components, tokens, icons"]
    Rust --> Baseline["baseline<br/>reference Twenty 2.61.0 SQL"]
    Rust --> Tools["tools<br/>parity, e2e, verification"]
    Rust --> Research["research<br/>architecture and parity notes"]
    Rust --> Docs["Cargo.toml, feature parity, porting status, rules"]
```

**Diagram sources**
- [README.md:155-174](file://README.md#L155-L174)
- [rust/PORTING_STATUS.md:24-40](file://rust/PORTING_STATUS.md#L24-L40)

The project treats the Twenty 2.61.0 container as an authoritative runtime reference rather than only comparing documentation. Baseline public and workspace schemas are preserved as plain SQL so upgrade and parity checks remain deterministic.

```mermaid
flowchart TD
    Start(["Reference v2.61.0"]) --> BaselineSQL["Baseline SQL dumps"]
    BaselineSQL --> Verification["Schema verification and comparison"]
    Verification --> Nudge["Nudge implementation"]
    Nudge --> ParityTests["Live parity scripts and tests"]
    ParityTests --> GapList["Open gaps and diffs"]
    GapList --> PrioritizedWork["Wave-prioritized implementation"]
```

**Diagram sources**
- [rust/baseline/public-2.61.0.sql:1-20](file://rust/baseline/public-2.61.0.sql#L1-L20)
- [rust/baseline/core-2.61.0.sql:1-20](file://rust/baseline/core-2.61.0.sql#L1-L20)
- [rust/baseline/workspace-schema-2.61.0.sql:1-20](file://rust/baseline/workspace-schema-2.61.0.sql#L1-L20)
- [rust/FEATURE-PARITY.md:5-23](file://rust/FEATURE-PARITY.md#L5-L23)

**Section sources**
- [README.md:155-207](file://README.md#L155-L207)
- [rust/Cargo.toml:1-30](file://rust/Cargo.toml#L1-L30)
- [rust/FEATURE-PARITY.md:5-23](file://rust/FEATURE-PARITY.md#L5-L23)

## Core Components
The platform can be understood through seven primary responsibilities:

1. **Runtime configuration and environment** — Environment-driven settings with sensible defaults, such as database URLs, Redis URLs, secrets, and feature flags.
2. **Metadata engine** – Defines objects, fields, options, relations, indices, aggregations, validations, names, search terms, orders, and flat projections. It drives database DDL, query compilation, GraphQL/REST exposure, and UI generation.
3. **Query execution and persistence** – Compiles, filters, orders, groups, paginates, projects, validates, and executes queries against a Postgres backend while honoring visibility and row-level security.
4. **Authentication and authorization** – Password, OAuth, OIDC, SAML, two-factor, invitations, CSRF, sessions, signing keys, JWT, account tokens, and role/access-group policies scoped per principal, workspace, object, field, and row.
5. **Standard business entities** – People, companies, deals, activities, settings, permissions, files, webhooks, and other domain objects seeded or created through the metadata and migration systems.
6. **Integration surfaces** – Dynamic GraphQL, REST, server-sent events, signed webhooks, email sending, S3/local file drivers, calendar and messaging connectors (planned/waved).
7. **Frontend and desktop experience** – A Leptos WebAssembly application with a command menu, metadata-aware record screens, side panels, filter builders, theming, optimistic UI, and a Tauri-native desktop wrapper.

```mermaid
graph TB
    Client["Leptos frontend<br/>wasm application"]
    Desktop["Tauri desktop shell"]
    Server["Nudge server<br/>axum · tokio · sqlx"]
    Metadata["Metadata engine"]
    QueryLayer["Query compiler and runners"]
    Database["Postgres 16"]
    Cache["Redis 7"]
    Storage["Local or S3 storage"]
    Email["Email queue and sender"]
    Webhooks["Webhook queue and sender"]
    SSE["Server-sent events"]

    Client --> Server
    Desktop --> Client
    Server --> Metadata
    Server --> QueryLayer
    QueryLayer --> Database
    Server --> Cache
    Server --> Storage
    Server --> Email
    Server --> Webhooks
    Client -. "real-time" .-> SSE
```

**Diagram sources**
- [README.md:160-174](file://README.md#L160-L174)
- [rust/research/data-model.md:1-50](file://rust/research/data-model.md#L1-L50)
- [rust/research/frontend-architecture.md:1-50](file://rust/research/frontend-architecture.md#L1-L50)

**Section sources**
- [README.md:34-70](file://README.md#L34-L70)
- [README.md:160-174](file://README.md#L160-L174)

## Architecture Overview
Nudge separates platform concerns into clear layers:

- **Presentation layer:** The Leptos SPA runs in the browser and communicates through HTTP, GraphQL, REST, and Server-Sent Events. The same UI can also be embedded in the Tauri desktop application.
- **Application and API layer:** Axum serves routes, handles authentication, applies CSRF protections, serializes errors, maps messages to event payloads, and enforces access policy before data reaches persistence logic.
- **Metadata layer:** Runtime metadata describes objects, fields, constraints, views, relationships, indices, and behavior. It generates table/column types, view structures, query inputs, output projections, and UI descriptions.
- **Query and permissions layer:** Queries are compiled into Postgres-friendly statements. Filters, ordering, pagination, grouping, aggregation, relation resolution, deduplication, and nested operations are applied safely. Permissions use role, access-group, and row-level rules, with optional relational visibility.
- **Persistence layer:** Real Postgres schemas live per workspace, plus a shared core schema for system metadata. Migrations and workspace DDL are generated and verified.
- **External services:** Redis backs event queues and durable deliveries. External storage holds files. Optional SMTP/IMAP, OAuth, OIDC, SAML, and third-party messaging providers integrate through dedicated modules.

```mermaid
sequenceDiagram
    participant Browser as "Browser App"
    participant Tauri as "Tauri Shell"
    participant API as "Axum Server"
    participant Auth as "Auth Service"
    participant Meta as "Metadata Engine"
    participant Query as "Query Runner"
    participant Store as "Postgres"
    participant Cache as "Redis"

    Browser->>API: "HTTP/GraphQL/REST request"
    API->>Auth: "Validate identity and workspace"
    Auth-->>API: "Principal + permissions"
    API->>Meta: "Resolve metadata"
    Meta-->>API: "Object, fields, views"
    API->>Query: "Compile and run query"
    Query->>Store: "Execute validated SQL"
    Store-->>Query: "Result rows"
    Query->>Cache: "Optionally update caches/SSE"
    Query-->>API: "Structured response"
    API-->>Browser: "Response or stream"
```

**Diagram sources**
- [README.md:160-174](file://README.md#L160-L174)
- [rust/server/src/main.rs:1-80](file://rust/server/src/main.rs#L1-L80)
- [rust/server/src/state.rs:1-60](file://rust/server/src/state.rs#L1-L60)
- [rust/server/src/events/registry.rs:1-60](file://rust/server/src/events/registry.rs#L1-L60)
- [rust/server/src/metadata/api/service.rs:1-60](file://rust/server/src/metadata/api/service.rs#L1-L60)
- [rust/server/src/query/runner/base.rs:1-60](file://rust/server/src/query/runner/base.rs#L1-L60)

**Section sources**
- [README.md:160-207](file://README.md#L160-L207)
- [rust/research/data-model.md:1-50](file://rust/research/data-model.md#L1-L50)
- [rust/research/workspace-migrations.md:1-50](file://rust/research/workspace-migrations.md#L1-L50)

## Live Backend Surface Probe
A live backend root probe exercises selected authenticated root operations after Nudge boots against a scratch workspace database. It captures both `/metadata` and `/graphql` requests, verifies their HTTP responses, and compares upstream-only fields that reveal whether the implemented graph matches Twenty’s contract beyond generic success results.

The probe covers these twelve roots:

| # | Root | Endpoint category | Verified aspect |
|---|---|---|---|
| 1 | `trackAnalytics` | `/metadata` | Analytics initialization returns `{ success: true }`. |
| 2 | `findManyApplications` | `/metadata` | Applications list includes aggregated and standard application entries. |
| 3 | `myConnectedAccounts` | `/metadata` | Authenticated connector listing returns an empty array in the probe workspace. |
| 4 | `frontComponents` | `/metadata` | Front-end components list is loaded without error. |
| 5 | `findManyLogicFunctions` | `/metadata` | Logic function listing responds correctly. |
| 6 | `navigationMenuItems` | `/metadata` | Navigation menu items include native pages, object links, sections, folders, and ordered positions. |
| 7 | `minimalMetadata` | `/metadata` | Minimal object metadata enumerates expected system objects such as workflow, message, timeline, agent, call-recording, calendar, task, and workspace-member shapes. |
| 8 | `objects` | `/metadata` | Full objects tree enumerates edges and field names, used to validate upstream-only metadata names like `nameSingular`. |
| 9 | `getPageLayouts` | `/metadata` | Page layout retrieval succeeds. |
| 10 | `checkUserExists` | `/metadata` | Unauthenticated existence check returns `exists`, `availableWorkspacesCount`, and `isEmailVerified`. |
| 11 | `aggregatePeople` | `/graphql` | Top-level `people totalCount` path exists and responds deterministically. |
| 12 | `findOneWorkspaceMember` | `/graphql` | The logged-in user’s workspace member node includes nested `name.firstName` and `name.lastName` values. |

The first six probes authenticate through the Two Factor Login Flow endpoint flow: the client calls `getLoginTokenFromCredentials` and then exchanges the returned login token with `getAuthTokensFromLoginToken` before issuing the remaining requests. After authentication, the probe sends metadata bootstrap queries followed by lightweight GraphQL probes for the people aggregate and the current workspace member.

Validation focuses on upstream-only differences between Nudge and the Twenty reference:
- Metadata-root names must match the upstream schema exactly (for example, the object name `workspaceMember`).
- Record-read paths such as `people.totalCount` and `workspaceMember.name.firstName` / `lastName` must preserve the same nested shape and scalar type contracts.
- Response categories and top-level roots should remain present even when collection sizes differ.

This probe complements broader wire capture artifacts, such as the browser-recorded initial Twenty GraphQL session, by validating the server surface directly against the scratch database instead of relying only on frontend-generated recordings.

```mermaid
sequenceDiagram
    participant Harness as "Probe harness"
    participant Scratch as "Scratch database"
    participant Server as "Built Nudge server"
    participant GraphQl as "/metadata or /graphql"

    Harness->>Scratch: "Initialize workspace state"
    Harness->>Server: "Boot configured binary"
    Harness->>GraphQl: "getLoginTokenFromCredentials"
    GraphQl-->>Harness: "Login token"
    Harness->>GraphQl: "getAuthTokensFromLoginToken"
    GraphQl-->>Harness: "Authenticated tokens"
    Harness->>GraphQl: "Twelve authenticated root probes"
    GraphQl-->>Harness: "Responses and sampled data"
    Harness->>Harness: "Verify upstream-only fields"
```

**Diagram sources**
- [rust/parity/backend/after-live-root-probe.json:1-20](file://rust/parity/backend/after-live-root-probe.json#L1-L20)
- [rust/parity/backend/after-live-root-probe.json:309-313](file://rust/parity/backend/after-live-root-probe.json#L309-L313)
- [rust/parity/backend/after-live-root-probe.json:513-539](file://rust/parity/backend/after-live-root-probe.json#L513-L539)
- [rust/parity/backend/after-live-root-probe.json:671-683](file://rust/parity/backend/after-live-root-probe.json#L671-L683)
- [rust/parity/backend/after-live-root-probe.json:685-716](file://rust/parity/backend/after-live-root-probe.json#L685-L716)

**Section sources**
- [rust/parity/backend/after-live-root-probe.json:1-717](file://rust/parity/backend/after-live-root-probe.json#L1-L717)

## Detailed Component Analysis

### Metadata Engine
The metadata engine is the bridge between user-defined data models and concrete storage and API shapes. It tracks object definitions, field types and validators, indices, matrix and report metadata, names, orders, aggregation expressions, search-field configurations, and flat column projections used for composite fields such as names, phone numbers, emails, links, and addresses.

Key characteristics:
- Objects and fields are declared centrally and exposed via the metadata API.
- Field values pass through structured validation before reaching the database.
- Composite fields are represented as flat database columns alongside JSON representations when needed.
- Metadata drives dynamic GraphQL schema generation, REST entry normalization, and UI editors.

```mermaid
classDiagram
    class ObjectDefinition {
        +string name
        +string label
        +bool indexed
        +metadata indices
        +field[] fields
    }
    class Field {
        +string type
        +bool required
        +bool searchable
        +option[] options
        +relation relationRef
        +validation constraints
    }
    class MetadataService {
        +loadObjects() ObjectDefinition[]
        +validateField(field)
        +generateViews() View[]
    }
    class GraphQLGenerator {
        +buildTypes() Types
        +buildResolvers() Resolvers
    }
    class RESTGenerator {
        +normalizeEntry(record) Record
        +buildEndpoints() Endpoints
    }
    ObjectDefinition --> Field : "has many"
    MetadataService --> ObjectDefinition : "owns"
    MetadataService --> GraphQLGenerator : "drives"
    MetadataService --> RESTGenerator : "drives"
```

**Diagram sources**
- [rust/server/src/metadata/mod.rs:1-120](file://rust/server/src/metadata/mod.rs#L1-L120)
- [rust/server/src/metadata/builders/object.rs:1-80](file://rust/server/src/metadata/builders/object.rs#L1-L80)
- [rust/server/src/metadata/builders/field.rs:1-80](file://rust/server/src/metadata/builders/field.rs#L1-L80)
- [rust/server/src/metadata/api/graphql.rs:1-60](file://rust/server/src/metadata/api/graphql.rs#L1-L60)
- [rust/server/src/metadata/api/rest.rs:1-60](file://rust/server/src/metadata/api/rest.rs#L1-L60)

**Section sources**
- [rust/server/src/metadata/mod.rs:1-120](file://rust/server/src/metadata/mod.rs#L1-L120)
- [rust/FEATURE-PARITY.md:5-15](file://rust/FEATURE-PARITY.md#L5-L15)

### Workspace Per Schema Multi-tenancy
Multi-tenancy is implemented by isolating each workspace in its own Postgres schema while keeping shared metadata in a common schema. This approach provides strong tenant isolation at the database layer, supports workspace-scoped migrations, and keeps record boundaries explicit in the database diagram and queries.

```mermaid
erDiagram
  CORE_SCHEMA {
    string id PK
    string key
    text configuration
  }

  WORKSPACE_PUBLIC_SCHEMA {
    string id PK
    uuid workspace_id FK
  }

  WORKSPACE_A_SCHEMA {
    string id PK
    uuid workspace_id FK
  }

  CORE_SCHEMA ||--o{ WORKSPACE_PUBLIC_SCHEMA : "system metadata"
  CORE_SCHEMA ||--o{ WORKSPACE_A_SCHEMA : "tenant metadata"
```

**Diagram sources**
- [rust/baseline/public-2.61.0.sql:1-40](file://rust/baseline/public-2.61.0.sql#L1-L40)
- [rust/baseline/workspace-schema-2.61.0.sql:1-40](file://rust/baseline/workspace-schema-2.61.0.sql#L1-L40)
- [README.md:170-178](file://README.md#L170-L178)

**Section sources**
- [README.md:170-178](file://README.md#L170-L178)
- [rust/research/workspace-migrations.md:1-60](file://rust/research/workspace-migrations.md#L1-L60)

### Authentication and Authorization
Authentication covers passwords, sign-up flows, invitation handling, two-factor verification, email verification flags, session cookies, CSRF origin checks, API keys, signed JWK-based signatures, OIDC, SAML, Google and Microsoft OAuth, impersonation, and workspace lifecycle hooks. Authorization uses a kernel of roles, access groups, principal contexts, restriction rules, settings, and loaders.

```mermaid
flowchart TD
    Start(["Login attempt"]) --> ParseCredentials["Parse and validate credentials"]
    ParseCredentials --> CheckFlags{"Email verification required?"}
    CheckFlags -->|No| VerifyPassword["Verify password hash"]
    CheckFlags -->|Yes| RequireVerified{"Account verified?"}
    RequireVerified -->|No| DenyUnverified["Return EMAIL_NOT_VERIFIED"]
    RequireVerified -->|Yes| VerifyPassword
    VerifyPassword --> IssueTokens["Issue session and token pair"]
    IssueTokens --> ApplyCSRF["Apply CSRF origin check"]
    ApplyCSRF --> GrantAccess["Create authenticated context"]
    DenyUnverified --> End(["Access denied"])
    GrantAccess --> End(["Success"])
```

**Diagram sources**
- [rust/server/src/auth/routes.rs:1-60](file://rust/server/src/auth/routes.rs#L1-L60)
- [rust/server/src/auth/service.rs:1-120](file://rust/server/src/auth/service.rs#L1-L120)
- [rust/server/src/auth/jwt_service.rs:1-80](file://rust/server/src/auth/jwt_service.rs#L1-L80)
- [rust/server/src/auth/session.rs:1-60](file://rust/server/src/auth/session.rs#L1-L60)
- [rust/server/src/permissions/kernel.rs:1-80](file://rust/server/src/permissions/kernel.rs#L1-L80)

**Section sources**
- [rust/PORTING_STATUS.md:24-40](file://rust/PORTING_STATUS.md#L24-L40)
- [rust/HANDOFF-2026-11-28.md:39-89](file://rust/HANDOFF-2026-11-28.md#L39-L89)

### Real-Time Collaboration Surface
Real-time interaction depends on Server-Sent Events for live record updates and collaborative state, paired with an optimistic client-side cache. The frontend stores cached metadata, query results, pending mutations, and active subscriptions, then merges server deltas deterministically.

```mermaid
sequenceDiagram
    participant Client as "Frontend Client"
    participant Store as "Optimistic Cache"
    participant API as "GraphQL/REST Server"
    participant SSE as "Event Stream"

    Client->>Store: "Optimistic write"
    Store-->>Client: "Immediate UI update"
    Client->>API: "Persisted mutation"
    API-->>SSE: "Record change event"
    SSE-->>Client: "Stream delta"
    Client->>Store: "Merge confirmed state"
    Store-->>Client: "Stable view after convergence"
```

**Diagram sources**
- [rust/server/src/events/payload.rs:1-60](file://rust/server/src/events/payload.rs#L1-L60)
- [rust/server/src/events/registry.rs:1-60](file://rust/server/src/events/registry.rs#L1-L60)
- [rust/crates/front-core/src/sse.rs:1-60](file://rust/crates/front-core/src/sse.rs#L1-L60)
- [rust/crates/front-core/src/optimistic.rs:1-60](file://rust/crates/front-core/src/optimistic.rs#L1-L60)
- [rust/crates/front-core/src/metadata_store.rs:1-60](file://rust/crates/front-core/src/metadata_store.rs#L1-L60)

**Section sources**
- [rust/crates/front-core/src/lib.rs:1-40](file://rust/crates/front-core/src/lib.rs#L1-L40)
- [rust/FEATURE-PARITY.md:5-15](file://rust/FEATURE-PARITY.md#L5-L15)

### Frontend Application Layers
The Leptos frontend is split into:
- `front-ui`: Reusable UI components, tokens, icons, theme generators, and accessibility contracts.
- `front-core`: Client wiring, metadata extraction, cache, projection, query building, optimistic state, SSE connection, and conditional availability.
- `front-app`: Application shell, routing, layout, authentication, settings, record index/show, filters, views, and page-specific logic.

```mermaid
graph TB
    FrontApp["front-app<br/>routes, pages, command menu, record screens"]
    FrontCore["front-core<br/>client, cache, SSE, metadata store"]
    FrontUI["front-ui<br/>components, tokens, icons"]
    Backend["Backend metadata and API"]

    FrontApp --> FrontCore
    FrontApp --> FrontUI
    FrontCore --> FrontUI
    FrontCore --> Backend
    FrontApp --> Backend
```

**Diagram sources**
- [rust/crates/front-app/src/main.rs:1-60](file://rust/crates/front-app/src/main.rs#L1-L60)
- [rust/crates/front-core/src/lib.rs:1-60](file://rust/crates/front-core/src/lib.rs#L1-L60)
- [rust/crates/front-ui/src/lib.rs:1-60](file://rust/crates/front-ui/src/lib.rs#L1-L60)

**Section sources**
- [rust/PORTING_STATUS.md:41-60](file://rust/PORTING_STATUS.md#L41-L60)
- [rust/research/frontend-architecture.md:1-60](file://rust/research/frontend-architecture.md#L1-L60)

## Dependency Analysis
High-level module dependencies show a decoupled but cohesive Rust workspace.

```mermaid
graph LR
    Cargo["Cargo.toml"]
    Core["crates/core"]
    Server["crates/server"]
    FrontCore["crates/front-core"]
    FrontUI["crates/front-ui"]
    FrontApp["crates/front-app"]
    Baseline["Baseline 2.61.0 SQL"]

    Core --> Server
    Core --> FrontCore
    FrontUI --> FrontCore
    FrontUI --> FrontApp
    FrontCore --> FrontApp
    Server --> Baseline
    FrontApp --> BackendAPI["GraphQL / REST / SSE"]
    Server --> BackendAPI
```

**Diagram sources**
- [rust/Cargo.toml:1-80](file://rust/Cargo.toml#L1-L80)
- [rust/core/Cargo.toml:1-40](file://rust/core/Cargo.toml#L1-L40)
- [rust/server/Cargo.toml:1-60](file://rust/server/Cargo.toml#L1-L60)
- [rust/crates/front-app/Cargo.toml:1-40](file://rust/crates/front-app/Cargo.toml#L1-L40)
- [rust/crates/front-core/Cargo.toml:1-40](file://rust/crates/front-core/Cargo.toml#L1-L40)
- [rust/crates/front-ui/Cargo.toml:1-40](file://rust/crates/front-ui/Cargo.toml#L1-L40)

**Section sources**
- [rust/Cargo.toml:1-80](file://rust/Cargo.toml#L1-L80)
- [rust/PORTING_STATUS.md:24-69](file://rust/PORTING_STATUS.md#L24-L69)

## Performance Considerations
Nudge’s performance profile comes from both the stack choice and the way it designs around a single compiled process plus Postgres.

- **Cold start and memory footprint:** Compiled binaries avoid long interpreter startup chains and typically consume less idle memory than interpreted servers.
- **Concurrency:** Tokio-based async I/O lets a single server handle many concurrent connections using threads and channels rather than spawning heavy native processes.
- **Predictable latency:** Without JIT compilation pauses or unpredictable garbage collection in the application server, tail latencies are generally more consistent.
- **Database-bound operations:** Most heavy lifting still occurs in Postgres, especially for filtering, sorting, indexing, full-text search, aggregates, and multi-workspace partitions.
- **Frontend cost:** The Leptos frontend is compiled to WebAssembly and shipped as static assets, reducing server-render overhead and letting the browser render rapidly with a lightweight client cache.

These characteristics make Nudge attractive for teams hosting on constrained infrastructure, local laptops, small cloud instances, or private environments where operator overhead must stay low.

[No sources needed since this section provides general guidance grounded by previously cited repository sections]

## Troubleshooting Guide
When investigating parity or development issues, the repository points contributors to its measurement tooling rather than ad-hoc guesses.

| Area | Recommended starting point | What to verify |
|---|---|---|
| Feature gaps | `rust/FEATURE-PARITY.md` | Which areas are marked done, part, or todo |
| Port snapshot and goals | `rust/HANDOFF-2026-11-28.md` | Current operating rules and known open items |
| Verified vs. unimplemented behavior | `rust/PORTING_STATUS.md` | Test counts, wire checks, and next ordered work |
| Exact Twenty target version | Repository header of parity docs and `rust/PORTING_STATUS.md` | Reference container and commit identifiers |
| UI parity defects | `rust/FEATURE-PARITY.md` and UI parity tools | Screenshots, DOM diffs, computed styles, and animation timing |
| Live auth or email discrepancies | `rust/HANDOFF-2026-11-28.md` and parity scripts | SMTP sink logs, server logs, token expiry, and verification flag behavior |
| Schema mismatch or migration concern | Baseline SQL and verification scripts | Byte-level schema equivalence between reference and Nudge |
| Backend root operation shape | `rust/parity/backend/after-live-root-probe.json` | Twelve authenticated roots, upstream-only fields, and `totalCount`/nested `name` paths |
| Settings-leaf differences | `rust/parity/settings/leaf/leaf-diff.{json,md}` | Missing/extra leaves, container deltas, and style/geometry offsets |
| Command-menu and icon parity | `rust/parity/ui/command-menu-evidence.json` and `rust/parity/icons/` | Menu behavior, focus, portal wrappers, icon catalogs, and port audits |

Important operational practices include:
- Running workspace tests through the provided harness, not pointing gated tests directly at shared parity databases.
- Avoiding guesswork for upstream behavior and validating against live Twenty 2.61.0 when possible.
- Keeping zero comments in source code while putting reasoning into documentation files.
- Pinning reference commits and containers explicitly, because UI and API surfaces evolve outside the scope of this repository.
- Treating `VERIFIED` rows as backed by evidence, not as narrative claims.
- Using parity dashboards under `rust/parity/ui` and `rust/parity/settings/leaf` as the detailed source of truth when reviewing recent command-menu or settings-port changes.

**Section sources**
- [rust/RULES.md:1-54](file://rust/RULES.md#L1-L54)
- [rust/PORTING_STATUS.md:1-69](file://rust/PORTING_STATUS.md#L1-L69)
- [rust/HANDOFF-2026-11-28.md:1-38](file://rust/HANDOFF-2026-11-28.md#L1-L38)

## Conclusion
Nudge is an ambitious, evidence-driven Rust reimplementation of the Twenty CRM 2.61.0 platform. Its introduction promise is clear: fast loading, low resource consumption, true self-hosting, complete API coverage, workspace-per-schema tenancy, and a metadata-driven design that adapts to real business data at runtime.

Its main challenge is breadth. Matching the reference means implementing not only the daily-user screens but also metadata DDL, query language compatibility, permissions, error codes, event delivery, file operations, workflows, AI integrations, and exact frontend behavior. The project approaches this with measured parity: baseline SQL, live scenarios, repository tests, parity scripts, wire comparisons, and browser differencing rather than marketing-only status updates.

For newcomers, the recommended path is:
1. Read `README.md` for the platform overview and quick start.
2. Consult `rust/MAP.md`, `rust/DECISIONS.md`, and `rust/GLOSSARY.md` for the project vocabulary and architectural decisions.
3. Review `rust/FEATURE-PARITY.md` and `rust/PORTING_STATUS.md` to understand what exists, what is partially implemented, and what remains.
4. Inspect parity dashboards under `rust/parity/ui`, `rust/parity/backend`, and `rust/parity/settings/leaf` for recent command-menu, settings, icon, or backend-contract changes.
5. Use parity and workspace-test scripts when evaluating any new change.
6. Treat the Twenty 2.61.0 container and baseline SQL as the ground truth until Nudge closes the specific gap.

**Section sources**
- [README.md:1-70](file://README.md#L1-L70)
- [rust/MAP.md:1-60](file://rust/MAP.md#L1-L60)
- [rust/DECISIONS.md:1-40](file://rust/DECISIONS.md#L1-L40)
- [rust/GLOSSARY.md:1-60](file://rust/GLOSSARY.md#L1-L60)
- [rust/FEATURE-PARITY.md:1-23](file://rust/FEATURE-PARITY.md#L1-L23)

## Appendices

### Technology Stack Summary
- **Backend language:** Rust
- **Web framework:** axum
- **Async runtime:** Tokio
- **Database driver:** sqlx
- **Frontend framework:** Leptos
- **Desktop wrapper:** Tauri
- **Primary datastore:** Postgres 16
- **Event/cache store:** Redis 7
- **File backends:** Local filesystem and S3-compatible storage
- **Reference product:** Twenty CRM v2.61.0

```mermaid
graph TB
    App["Leptos WebAssembly app"]
    Desktop["Tauri"]
    Server["Rust / axum / tokio / sqlx"]
    Postgres["Postgres 16"]
    Redis["Redis 7"]
    Reference["Twenty 2.61.0 reference"]

    App --> Server
    Desktop --> App
    Server --> Postgres
    Server --> Redis
    Server -. "parity target" .-> Reference
```

**Diagram sources**
- [README.md:120-174](file://README.md#L120-L174)
- [rust/PORTING_STATUS.md:1-12](file://rust/PORTING_STATUS.md#L1-L12)

### Vision and Migration Context
Nudge’s vision is to make enterprise-grade CRM capability available to anyone who wants control over their stack and data. Rather than adopting another interpreted server farm, it chooses Rust and Postgres for predictability, safety, and operational simplicity.

The migration effort is intentionally large:
- Every data model shape must reconcile with the baseline reference schema.
- Every API contract should reproduce the reference’s behavior under parity checks.
- Every important UI surface requires live behavioral verification against Twenty 2.61.0.
- New features arrive in waves, each gated by build success, tests, parity measures, and documentation discipline.

This keeps the product from drifting away from what organizations already know in Twenty while allowing Nudge to bring faster performance, cleaner operations, and stronger ownership over the platform.

**Section sources**
- [README.md:10-25](file://README.md#L10-L25)
- [rust/FEATURE-PARITY.md:1-15](file://rust/FEATURE-PARITY.md#L1-L15)
- [rust/PORTING_STATUS.md:1-12](file://rust/PORTING_STATUS.md#L1-L12)
- [rust/research/data-model.md:1-50](file://rust/research/data-model.md#L1-L50)

### Artifact Index
Parity evidence across this repository includes database baselines, query result probes, GraphQL and REST request/response recordings, workspace test outputs, UI screenshots and DOM diffs, and live browser operation captures. The most relevant groups are:

- **SQL baselines:** `rust/baseline/public-2.61.0.sql`, `rust/baseline/core-2.61.0.sql`, and `rust/baseline/workspace-schema-2.61.0.sql` establish the structural reference shape.
- **Live parity queries and wire data:** `rust/parity/people-index`, `rust/parity/reference`, `rust/parity/performance/backend-2026-11-29.json`, `rust/parity/record-show`, and related overlays describe recorded input/output states for targeted scenarios.
- **UI parity and browser recordings:** `rust/parity/ui` documents UI gaps and captures browser interactions.
- **Operational parity scripts:** `rust/tools` contains Python, JavaScript, shell, and SQL helpers for generating artifacts, comparing schemas, verifying assertions, and capturing reference wire data.

New parity capture added in this update:

- [`rust/parity/ui/nudge-people-wire-2026-11-30.json`](file://rust/parity/ui/nudge-people-wire-2026-11-30.json): Live Chromium recording captured from the upstream Twenty 2.61.0 front end at `http://127.0.0.1:3000`. It documents initial GraphQL operations against the `/metadata` endpoint during people-view navigation, including:
  - Current-user and workspace identity queries with permission scopes.
  - Public workspace data retrieval for branding.
  - Object, view, view-field, view-filter, view-sort, and command-menu metadata fetches.
  - Subscription setup on `onEventSubscription` for real-time record and metadata updates.
  - Registration of a concrete query signature via `addQueryToEventStream`, showing how the frontend binds the person list (ordered by first name, last name, position, limited to 200) to the real-time event stream.
  - Captured at Chrome for Testing with a 756×356 viewport and no custom view label loaded; useful for auditing the sign-in and operations-plane GraphQL contract expected by Twenty’s frontend.

- [`rust/parity/backend/after-live-root-probe.json`](file://rust/parity/backend/after-live-root-probe.json): Twelve authenticated backend root probes executed against `/metadata` and `/graphql` after authenticating through `getLoginTokenFromCredentials` → `getAuthTokensFromLoginToken`. The probe boots the built server against a scratch database, asserts that each root answers successfully, and validates upstream-only fields such as object `nameSingular` names under `objects`, the people aggregate `totalCount`, and the logged-in workspace member’s nested `name.firstName` / `name.lastName`. It covers analytics initialization, applications, connected accounts, front components, logic functions, navigation menu items, minimal metadata, full objects, page layouts, user-existence checks, the people aggregate, and the current workspace member—forming an operational contract check that sits between database baselines and browser-generated wire captures.

**Section sources**
- [rust/FEATURE-PARITY.md:5-23](file://rust/FEATURE-PARITY.md#L5-L23)
- [rust/PORTING_STATUS.md:24-69](file://rust/PORTING_STATUS.md#L24-L69)
- [rust/parity/ui/nudge-people-wire-2026-11-30.json:1-40](file://rust/parity/ui/nudge-people-wire-2026-11-30.json#L1-L40)
- [rust/parity/ui/nudge-people-wire-2026-11-30.json:120-210](file://rust/parity/ui/nudge-people-wire-2026-11-30.json#L120-L210)
- [rust/parity/backend/after-live-root-probe.json:1-717](file://rust/parity/backend/after-live-root-probe.json#L1-L717)