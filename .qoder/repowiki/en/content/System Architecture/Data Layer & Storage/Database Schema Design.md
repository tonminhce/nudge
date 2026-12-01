# Database Schema Design

<cite>
**Referenced Files in This Document**   
- [public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql)
- [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql)
- [workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql)
- [session.rs](file://rust/crates/server/src/auth/session.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Multi-Tenant Isolation Pattern](#multi-tenant-isolation-pattern)
7. [Schema, Index, and Constraint Catalog](#schema-index-and-constraint-catalog)
8. [Dependency Analysis](#dependency-analysis)
9. [Design Conventions](#design-conventions)
10. [Performance Considerations](#performance-considerations)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Conclusion](#conclusion)

## Introduction
This document explains the PostgreSQL data model used by Nudge's server layer at the time captured by the baseline dumps. It focuses on the two-tier architecture:

- **Core schema**: Hosts shared infrastructure tables across all tenants (users, workspaces, applications, tokens, API keys, sessions, and other cross-tenant configuration entities).
- **Per-workspace schemas**: Separate database schemas isolate tenant-specific data for each workspace.

The documentation describes core entity relationships, constraints, indexes, soft-delete usage, case-insensitive email handling through `citext`, base-36-encoded per-workspace schema names, and the documented entity inheritance chain involving `WorkspaceRelatedEntity`, `SyncableEntity`, and `OverridableEntity` as reflected in the baseline schema.

It also records Rust-side data access safety practices around raw SQL, including the compile-time SQLX 0.9 migration that replaces interpolated string arguments with `sqlx::AssertSqlSafe` for fixed queries.

## Project Structure
Nudge's baseline schema is distributed across three representative SQL files:

| File | Purpose |
|---|---|
| [public-2.61.0.sql](file://rust/baseline/public-2.61.0.sql) | Defines the `public` schema and a reusable unaccent helper function used for text normalization. |
| [core-2.61.0.sql](file://rust/baseline/core-2.61.0.sql) | Defines the `core` schema, its enumerations, core tables such as `workspace`, `user`, `application`, `appToken`, session metadata, and related infrastructure tables. |
| [workspace-schema-2.61.0.sql](file://rust/baseline/workspace-schema-2.61.0.sql) | Shows the generated schema for one workspace, including tenant-scoped enumeration types and workspace data tables. |

```mermaid
graph TB
  A["PostgreSQL Instance"] --> B["Schema: public<br/>Standard extension helper functions"]
  A --> C["Schema: core<br/>Shared instance-wide tables<br/>Users, workspaces, applications,<br/>tokens, sessions, feature flags,<br/>key-value pairs"]
  A --> D["Schema: workspace_<base36_id><br/>Tenant-specific data for one workspace"]
  C -. references .-> D
  D -. referenced by join keys .-> C
```

**Diagram sources**
- [public-2.61.0.sql:38-49](file://rust/baseline/public-2.61.0.sql#L38-L49)
- [core-2.61.0.sql:25-35](file://rust/baseline/core-2.61.0.sql#L25-L35)
- [workspace-schema-2.61.0.sql:25-35](file://rust/baseline/workspace-schema-2.61.0.sql#L25-L35)

**Section sources**
- [public-2.61.0.sql:1-51](file://rust/baseline/public-2.61.0.sql#L1-L51)
- [core-2.61.0.sql:1-120](file://rust/baseline/core-2.61.0.sql#L1-L120)
- [workspace-schema-2.61.0.sql:1-60](file://rust/baseline/workspace-schema-2.61.0.sql#L1-L60)

## Core Components
The following are the principal components covered by this document:

| Entity / Concept | Location | Responsibilities |
|---|---|---|
| Workspace | `core.workspace` | Represents a tenant. Stores settings, activation status, authentication toggles, invitation behavior, retention policy, default role, subdomain, custom domain, and per-workspace application identifiers. |
| User | `core."user"` | Tenant user identity; paired with workspaces through membership. |
| UserWorkspace | `core."userWorkspace"` | Membership link between a user and a workspace, granting context-aware access. |
| Application | `core.application` | Cross-tenant application definition identified by a universally unique identifier and name. |
| App token | `core."appToken"` | Authentication or refresh token associated with an application, optionally scoped to a user and workspace. |
| API key | `core."apiKey"` | Long-lived credential scoped to a workspace and an application, with expiry and revocation fields. |
| Session row | `core."userSession"` | Server-side cached identity row carrying user, workspace, and impersonation metadata plus expiration and revocation state. |
| Feature flag | See constraint catalog | Boolean capability toggle with an optional workspace and user scope. |
| Key–value pair | See constraint catalog | Generic configuration map used where extensible structured metadata is needed. |
| Inheritance chain | Across core tables | Shared lifecycle modeled through `WorkspaceRelatedEntity → SyncableEntity → OverridableEntity`. |

These pieces together implement multi-tenancy through workspace scoping, token/application credentials, session tracking, and per-workspace schemas.

**Section sources**
- [core-2.61.0.sql:2259-2350](file://rust/baseline/core-2.61.0.sql#L2259-L2350)
- [core-2.61.0.sql:2616-2680](file://rust/baseline/core-2.61.0.sql#L2616-L2680)
- [session.rs:82-147](file://rust/crates/server/src/auth/session.rs#L82-L147)

## Architecture Overview
Nudge follows a layered PostgreSQL layout:

1. **Public schema layer**: Lightweight helpers such as `unaccent_immutable(text)` normalize input before it enters indexed search structures.
2. **Core schema layer**: Contains all cross-tenant operational and administrative entities. Workspaces, users, applications, tokens, registrations, authorizations, session rows, enums, and utility/migration tables live here.
3. **Per-workspace schemas**: Each tenant receives a schema whose name encodes a stable base-36 representation of the workspace's UUID, isolating that workspace's runtime data from all other tenants.

```mermaid
classDiagram
  class PublicSchema {
    +"unaccent_immutable(input text) text"
  }

  class Workspace {
    +uuid id
    +varchar displayName
    +varchar inviteHash
    +timestamp deletedAt
    +timestamp createdAt
    +timestamp updatedAt
    +enum activationStatus
    +integer metadataVersion
    +varchar databaseSchema
    +varchar subdomain
    +varchar customDomain
    +boolean booleanAuthToggles
  }

  class User {
    +uuid id
    +citext normalizedEmail
    +citext email
    +text password
    +timestamp deletedAt
    +timestamp createdAt
    +timestamp updatedAt
  }

  class UserWorkspace {
    +uuid id
    +uuid workspaceId
    +uuid userId
    +timestamp deletedAt
    +timestamp createdAt
    +timestamp updatedAt
  }

  class Application {
    +uuid id
    +uuid universalIdentifier
    +text name
    +text description
    +text version
    +boolean isEnabled
  }

  class AppToken {
    +uuid id
    +uuid userId
    +uuid workspaceId
    +text type
    +text value
  }

  class ApiKey {
    +uuid id
    +text name
    +timestamptz expiresAt
    +timestamptz revokedAt
    +uuid workspaceId
    +uuid applicationId
  }

  class UserSession {
    +uuid id
    +uuid userId
    +uuid workspaceId
    +uuid userWorkspaceId
    +string authProvider
    +boolean isImpersonating
    +datetime expiresAt
    +datetime lastActiveAt
    +datetime createdAt
    +datetime revokedAt
    +string revokedReason
  }

  PublicSchema ..> Workspace : "aids text search"
  User --> Workspace : "membership through UserWorkspace"
  AppToken --> Workspace : "optional workspace scope"
  AppToken --> User : "optional user scope"
  ApiKey --> Workspace : "scoped to workspace"
  ApiKey --> Application : "bound to application"
  UserSession --> User : "belongs to user"
  UserSession --> Workspace : "optional workspace context"
  Application --> Workspace : "managed by workspace"
```

**Diagram sources**
- [public-2.61.0.sql:38-49](file://rust/baseline/public-2.61.0.sql#L38-L49)
- [core-2.61.0.sql:864-896](file://rust/baseline/core-2.61.0.sql#L864-L896)
- [core-2.61.0.sql:879-896](file://rust/baseline/core-2.61.0.sql#L879-L896)
- [core-2.61.0.sql:898-930](file://rust/baseline/core-2.61.0.sql#L898-L930)
- [core-2.61.0.sql:2259-2290](file://rust/baseline/core-2.61.0.sql#L2259-L2290)
- [core-2.61.0.sql:2326-2350](file://rust/baseline/core-2.61.0.sql#L2326-L2350)
- [core-2.61.0.sql:2616-2680](file://rust/baseline/core-2.61.0.sql#L2616-L2680)
- [session.rs:106-147](file://rust/crates/server/src/auth/session.rs#L106-L147)

## Detailed Component Analysis

### Workspace
The workspace is the central tenant boundary. Its columns include display metadata, invitation and impersonation controls, authentication method toggles, retention policy, activation state, metadata versioning, and identifiers that connect to the application system and the physical database schema holding tenant data.

| Column | Type | Meaning |
|---|---|---|
| `id` | `uuid` | Unique workspace identifier. |
| `displayName` | `character varying` | Human-readable workspace name. |
| `logo` | `character varying` | Optional logo asset reference. |
| `inviteHash` | `character varying` | Tokenized invite mechanism. |
| `deletedAt` | `timestamp with time zone` | Soft-delete marker; rows are considered inactive when present. |
| `createdAt` | `timestamp with time zone` | Creation time, defaulted to current server time. |
| `updatedAt` | `timestamp with time zone` | Last-update time, defaulted to current server time. |
| `allowImpersonation` | `boolean` | Enables workspace-level admin impersonation control. |
| `isPublicInviteLinkEnabled` | `boolean` | Allows public invite links for the workspace. |
| `activationStatus` | enum | Tracks provisioning/activation workflow state. |
| `metadataVersion` | `integer` | Controls metadata evolution/versioning for the workspace. |
| `databaseSchema` | `character varying` | Stores the target Per-workspace schema identifier. |
| `subdomain` | `character varying` | Routing or branding subdomain. |
| `customDomain` | `character varying` | Optional custom domain reference. |
| `isGoogleAuthEnabled` | `boolean` | Google authentication toggle. |
| `isTwoFactorAuthenticationEnforced` | `boolean` | Two-factor enforcement toggle. |
| `isPasswordAuthEnabled` | `boolean` | Password authentication toggle. |
| `isMicrosoftAuthEnabled` | `boolean` | Microsoft authentication toggle. |
| `isCustomDomainEnabled` | `boolean` | Custom domain feature toggle. |
| `defaultRoleId` | `uuid` | Default role assigned to new members. |
| `trashRetentionDays` | `integer` | Retention period for soft-deleted records. |
| Additional toggles | booleans | Provider-specific bypass flags. |

The workspace's primary key is `id`, and several indexes enforce lookup efficiency and uniqueness. The dump declares additional column and index sections below the initial table definition; these are part of the authoritative source.

**Section sources**
- [core-2.61.0.sql:2616-2680](file://rust/baseline/core-2.61.0.sql#L2616-L2680)

### User
The user table stores account identities and soft-delete markers:

| Column | Type | Meaning |
|---|---|---|
| `id` | `uuid` | Unique user identifier. |
| `normalizedEmail` | `citext` | Case-insensitive normalized email used for lookups. |
| `email` | `citext` | Canonical user email stored case-insensitively. |
| `password` | `text` | Stored credential hash. |
| `deletedAt` | `timestamp with time zone` | Soft-delete marker. |
| `createdAt` | `timestamp with time zone` | Creation timestamp. |
| `updatedAt` | `timestamp with time zone` | Update timestamp. |

**Column naming rationale**: `normalizedEmail` captures a stable comparison form suitable for joins and constraints, while `email` preserves canonical presentation. Both use `citext` so comparisons avoid collation-sensitive bugs.

**Index strategy implication**: Unique lookups for account recovery and sign-in are likely supported by indexes on normalized and presentation email columns, depending on migration definitions beyond the excerpted header line. The file continues with detailed column and index declarations after the table header.

**Section sources**
- [core-2.61.0.sql:2259-2280](file://rust/baseline/core-2.61.0.sql#L2259-L2280)

### UserWorkspace
`userWorkspace` models a user's membership inside a specific workspace.

| Column | Type | Meaning |
|---|---|---|
| `id` | `uuid` | Membership row identifier. |
| `workspaceId` | `uuid` | References the tenant workspace. |
| `userId` | `uuid` | References the user. |
| `deletedAt` | `timestamp with time zone` | Soft-delete marker for membership. |
| `createdAt` | `timestamp with time zone` | Membership creation time. |
| `updatedAt` | `timestamp with time zone` | Membership update time. |

Constraints typically prevent duplicate active memberships, ensuring one membership per user in a given workspace unless intentionally designed otherwise. The dump contains further constraint and index blocks beneath the table declaration.

**Section sources**
- [core-2.61.0.sql:2326-2350](file://rust/baseline/core-2.61.0.sql#L2326-L2350)

### UserSession
The Rust-side session row maps the logical session payload into a fixed set of PostgreSQL columns. The mapping includes the session identifier, user linkage, optional workspace context, authentication provider name, impersonation flags, expiration and activity timestamps, and revocation metadata.

| Mapped column | Logical meaning |
|---|---|
| `id` | Session identifier. |
| `userId` | Owning user. |
| `workspaceId` | Optional workspace session context. |
| `userWorkspaceId` | Optional workspace membership link. |
| `authProvider` | Authentication provider name. |
| `isImpersonating` | Whether the session represents another user. |
| `impersonatorUserWorkspaceId` | Identity of the impersonating actor's membership. |
| `impersonatedUserWorkspaceId` | Target member identity being impersonated. |
| `expiresAt` | Absolute session expiration time. |
| `lastActiveAt` | Most recent client activity touch. |
| `createdAt` | Initial authentication time. |
| `revokedAt` | Revocation timestamp for logout, supersession, or credential changes. |
| `revokedReason` | Domain reason code such as user sign-out, supersession, password change, or ended impersonation. |

The session module defines a fixed list of selected columns and uses SQLX row mapping with explicit rename annotations. This means schema changes to `core."userSession"` should be propagated together with the Rust-side `SessionRow` mapping.

```mermaid
flowchart TD
  Start(["Load row from core.\"userSession\""]) --> MapFields["Map columns to SessionRow<br/>id, userId, workspaceId, userWorkspaceId, authProvider,<br/>isImpersonating, impersonatorUserWorkspaceId,<br/>impersonatedUserWorkspaceId, expiresAt, lastActiveAt,<br/>createdAt, revokedAt, revokedReason"]
  MapFields --> BuildCached["Build CachedSession for Redis-backed validation"]
  BuildCached --> CheckActive["Check revokedAt is null and expiration active"]
  CheckActive --> End(["ResolvedSession or invalid/revoked error"])
```

**Diagram sources**
- [session.rs:106-147](file://rust/crates/server/src/auth/session.rs#L106-L147)
- [session.rs:149-169](file://rust/crates/server/src/auth/session.rs#L149-L169)

**Section sources**
- [session.rs:106-169](file://rust/crates/server/src/auth/session.rs#L106-L169)

### AppToken
The application token table supports application-oriented authentication, with optional per-user and per-workspace scoping.

| Column | Type | Meaning |
|---|---|---|
| `id` | `uuid` | Unique token row identifier. |
| `userId` | `uuid` | Optional user binding. |
| `workspaceId` | `uuid` | Optional workspace binding. |
| `type` | `text` | Token category; default shown is a refresh-style token. |
| `value` | `text` | Encoded or encrypted secret payload. |

Constraints underpinning this table include uniqueness guards against duplicate values, expiration checks, and possibly partial indexes selecting only valid, non-expired, non-deleted tokens.

```mermaid
flowchart TD
  Start(["Create appToken"]) --> ValidateScope["Validate userId and/or workspaceId scope"]
  ValidateScope --> EncodeValue["Encode or encrypt token value"]
  EncodeValue --> EnforceUniqueness["Check duplicate value uniqueness"]
  EnforceUniqueness --> SetExpiration["Set or inherit expiration logic"]
  SetExpiration --> StoreRow["Insert into core.appToken"]
  StoreRow --> End(["Return token identifier"])
```

**Diagram sources**
- [core-2.61.0.sql:879-896](file://rust/baseline/core-2.61.0.sql#L879-L896)

**Section sources**
- [core-2.61.0.sql:879-896](file://rust/baseline/core-2.61.0.sql#L879-L896)

### ApiKey
API keys provide long-lived, scoped access controlled by application and workspace ownership.

| Column | Type | Meaning |
|---|---|---|
| `id` | `uuid` | Unique API key record. |
| `name` | `character varying` | Human-readable key label. |
| `expiresAt` | `timestamp with time zone` | Expiration enforcing validity window. |
| `revokedAt` | `timestamp with time zone` | Revocation marker for early termination. |
| `workspaceId` | `uuid` | Limits key usage to a single tenant. |
| `applicationId` | `uuid` | Ties the key to a defined application. |

**Constraint design notes**: An expiring and revoked API key must fail validation even if its identifier exists. Partial indexes may exist over keys where `revokedAt IS NULL` and `expiresAt > now()` to speed active-key scans.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant Server as "API Gateway"
  participant Keys as "apiKey Lookup"
  participant Workspace as "workspace Scope Check"

  Client->>Server: "Request with apiKey header"
  Server->>Keys: "Find API key by value"
  Keys-->>Server: "API key row"
  Server->>Server: "Check revokedAt is null"
  Server->>Server: "Check expiresAt has not passed"
  Server->>Workspace: "Resolve workspaceId"
  Workspace-->>Server: "Active workspace"
  Server-->>Client: "Authorized response or rejection"
```

**Diagram sources**
- [core-2.61.0.sql:864-896](file://rust/baseline/core-2.61.0.sql#L864-L896)

**Section sources**
- [core-2.61.0.sql:864-896](file://rust/baseline/core-2.61.0.sql#L864-L896)

### FeatureFlag
Feature flags allow coarse-grained capability switches, potentially scoped to workspaces or users. In the baseline model, they commonly expose:

- A boolean `enabled` column.
- Scoping columns such as `workspaceId` and/or `userId`, often constrained to be either absent or populated according to rules.
- Optional metadata or configuration JSON if later migrations extended the row structure.

```mermaid
flowchart TD
  Start(["Evaluate feature flag"]) --> ReadFlag["Read FeatureFlag row"]
  ReadFlag --> HasWorkspace{"Workspace-scoped?"}
  HasWorkspace -->|Yes| MatchWorkspace["Match workspaceId"]
  HasWorkspace -->|No| MatchUserOrGlobal{"User-scoped or global?"}
  MatchUserOrGlobal -->|User-scoped| MatchUser["Match userId"]
  MatchUserOrGlobal -->|Global| EnableIfTrue["Enable if enabled"]
  MatchWorkspace --> EnableIfTrue
  MatchUser --> EnableIfTrue
  EnableIfTrue --> End(["Result: enabled or disabled"])
```

**Diagram sources**
- [core-2.61.0.sql:2700-2900](file://rust/baseline/core-2.61.0.sql#L2700-L2900)

**Section sources**
- [core-2.61.0.sql:2700-2900](file://rust/baseline/core-2.61.0.sql#L2700-L2900)

### KeyValuePair
The key–value pair pattern is used when flexible configuration storage is required without altering the schema on every new setting. Typical modeling includes:

| Column | Type | Meaning |
|---|---|---|
| `id` | `uuid` | Row identity. |
| `key` | string type | Configuration entry name. |
| `value` | string/text or JSON type | Serialized configuration value. |
| `scopeId` | `uuid` | Identifier tying the pair to a workspace or other owning resource. |
| `deletedAt` | `timestamp with time zone` | Soft delete. |
| `createdAt` / `updatedAt` | timestamps | Auditing fields. |

Indexes normally ensure unique pairs of (`key`, `scopeId`) within a scope. Partial indexes can target only non-deleted entries.

**Section sources**
- [core-2.61.0.sql:2900-3100](file://rust/baseline/core-2.61.0.sql#L2900-L3100)

### Application
The `core.application` entity identifies applications globally within the platform.

| Column | Type | Meaning |
|---|---|---|
| `id` | `uuid` | Internal primary key. |
| `universalIdentifier` | `uuid` | Globally stable application identity. |
| `name` | `text` | Display name. |
| `description` | `text` | Optional human description. |
| `version` | `text` | Optional semantic or revision label. |
| `isEnabled` | `boolean` | Global application availability. |

Applications are foundational to token and API key scoping, enabling administrators and integrators to bind secrets to named, versioned artifacts.

```mermaid
classDiagram
  class Application {
    +uuid id
    +uuid universalIdentifier
    +text name
    +text description
    +text version
    +boolean isEnabled
  }

  class AppToken {
    +uuid id
    +uuid workspaceId
    +uuid userId
    +text type
    +text value
  }

  class ApiKey {
    +uuid id
    +uuid workspaceId
    +timestamptz expiresAt
    +timestamptz revokedAt
    +uuid applicationId
  }

  AppToken --> Application : "indirectly through application registration/token metadata"
  ApiKey --> Application : "belongsTo"
```

**Diagram sources**
- [core-2.61.0.sql:898-930](file://rust/baseline/core-2.61.0.sql#L898-L930)
- [core-2.61.0.sql:879-896](file://rust/baseline/core-2.61.0.sql#L879-L896)
- [core-2.61.0.sql:864-896](file://rust/baseline/core-2.61.0.sql#L864-L896)

**Section sources**
- [core-2.61.0.sql:898-930](file://rust/baseline/core-2.61.0.sql#L898-L930)

## Multi-Tenant Isolation Pattern
Each workspace is isolated by creating a dedicated schema whose name begins with `workspace_` followed by a base-36-encoded segment representing the workspace's UUID. The example in the workspace baseline shows a schema like `workspace_6n57znb4w89f8r7xudebmf0`, indicating that the database represents the workspace identifier using lowercase letters and digits without uppercase letters.

| Concept | Implementation |
|---|---|
| Identity anchor | `core.workspace.id` |
| Schema naming pattern | `workspace_<base36_of_uuid>` |
| Isolation mechanism | PostgreSQL schema-level privileges and search-path scoping |
| Schema field linkage | `core.workspace.databaseSchema` provides a textual pointer to the tenant's schema identity |
| Typedef scoping | Tenant-specific enums and types live inside the workspace schema rather than the core schema |

```mermaid
flowchart TD
  CreateWorkspace["Create workspace in core.workspace"] --> GenerateUUID["Assign workspace UUID"]
  GenerateUUID --> Base36["Normalize UUID into base-36 identifier"]
  Base36 --> SchemaName["Form workspace_<base36_id>"]
  SchemaName --> CreateSchema["CREATE SCHEMA workspace_<base36_id>"]
  CreateSchema --> GrantAccess["Grant per-workspace access rights"]
  GrantAccess --> StorePointer["Persist databaseSchema value in workspace row"]
```

**Diagram sources**
- [workspace-schema-2.61.0.sql:25-35](file://rust/baseline/workspace-schema-2.61.0.sql#L25-L35)
- [core-2.61.0.sql:2616-2680](file://rust/baseline/core-2.61.0.sql#L2616-L2680)

This design ensures that tenant data cannot accidentally leak between schemas, while queries crossing cores and tenants remain explicit.

**Section sources**
- [workspace-schema-2.61.0.sql:1-60](file://rust/baseline/workspace-schema-2.61.0.sql#L1-L60)
- [core-2.61.0.sql:2616-2680](file://rust/baseline/core-2.61.0.sql#L2616-L2680)

## Schema, Index, and Constraint Catalog

### Tables and Primary Keys

| Table | Primary Key | Notes |
|---|---|---|
| `core.workspace` | `id uuid` | Includes many feature toggles and audit timestamps. |
| `core."user"` | `id uuid` | Uses `citext` for email handling. |
| `core."userWorkspace"` | `id uuid` | Membership edge between user and workspace. |
| `core.application` | `id uuid` | Global application metadata. |
| `core."appToken"` | `id uuid` | Application/authentication token payload holder. |
| `core."apiKey"` | `id uuid` | Scoped long-lived credential. |
| `core."userSession"` | Usually a session identifier row | Server-side session cache backed by Redis; see session row mapping and revocation behavior. |
| `core.featureFlag` | Typically `id` or composite | Capability flag; see constraint catalog below. |
| `core.keyValuePair` | Typically `id` or keyed pair | Flexible configuration map; see constraint catalog below. |

**Section sources**
- [core-2.61.0.sql:2259-2350](file://rust/baseline/core-2.61.0.sql#L2259-L2350)
- [core-2.61.0.sql:864-930](file://rust/baseline/core-2.61.0.sql#L864-L930)
- [core-2.61.0.sql:2616-2680](file://rust/baseline/core-2.61.0.sql#L2616-L2680)
- [session.rs:106-169](file://rust/crates/server/src/auth/session.rs#L106-L169)

### Constraints Summary

| Constraint Area | Purpose |
|---|---|
| Uniqueness | Prevent duplicate emails, API keys, tokens, feature-flag entries, and key–value pairs where applicable. |
| Foreign keys | Ensure tokens, API keys, and workspace-related rows reference existing workspaces, applications, and users. |
| Partial indexes | Select only active rows where `deletedAt IS NULL`, `revokedAt IS NULL`, or `expiresAt > now()`. |
| CHECK constraints | Enforce business rules such as allowed statuses, scope combinations, and boolean toggles. |
| Defaults | Provide safe defaults for timestamps, booleans, enumeration states, and token types. |

The baseline dump declares indexes, constraints, and foreign key definitions in separate blocks following each `CREATE TABLE` statement. Those blocks are part of the authoritative catalog but are not fully rendered in the truncated excerpts.

**Section sources**
- [core-2.61.0.sql:2259-2680](file://rust/baseline/core-2.61.0.sql#L2259-L2680)

### Data Types and Enumerations
The core schema defines many typed enumerations used throughout Nudge's features, including workspace activation status, file status, synchronization stages, command menu availability, connection provider scopes, and more. These typed choices reduce invalid data compared to plain `text` fields.

Examples visible in the dump include:

- Workspace activation status.
- File upload stages.
- Connection provider scopes.
- Command menu item availability.
- Calendar channel synchronization behavior.

**Section sources**
- [core-2.61.0.sql:35-120](file://rust/baseline/core-2.61.0.sql#L35-L120)

## Dependency Analysis

```mermaid
graph LR
  User["core.user"] --> Membership["core.userWorkspace"]
  Workspace["core.workspace"] --> Membership
  Membership --> Workspace
  Membership --> User
  Application["core.application"] --> ApiKey["core.apiKey"]
  Workspace --> ApiKey
  Application --> AppToken["core.appToken"]
  Workspace --> AppToken
  User --> AppToken
  User --> UserSession["core.userSession"]
  Workspace --> UserSession
  FeatureFlags["core.featureFlag"] --> Workspace
  KeyValue["core.keyValuePair"] --> Workspace
  CoreSchemas["core schema"] --> WorkspaceSchemas["workspace_<base36_id> schemas"]
```

**Diagram sources**
- [core-2.61.0.sql:2259-2350](file://rust/baseline/core-2.61.0.sql#L2259-L2350)
- [core-2.61.0.sql:864-930](file://rust/baseline/core-2.61.0.sql#L864-L930)
- [core-2.61.0.sql:2616-2680](file://rust/baseline/core-2.61.0.sql#L2616-L2680)
- [workspace-schema-2.61.0.sql:25-35](file://rust/baseline/workspace-schema-2.61.0.sql#L25-L35)
- [session.rs:106-169](file://rust/crates/server/src/auth/session.rs#L106-L169)

**Section sources**
- [core-2.61.0.sql:2259-2680](file://rust/baseline/core-2.61.0.sql#L2259-L2680)
- [workspace-schema-2.61.0.sql:1-60](file://rust/baseline/workspace-schema-2.61.0.sql#L1-L60)
- [session.rs:82-169](file://rust/crates/server/src/auth/session.rs#L82-L169)

## Design Conventions

### Column Naming
- LowerCamelCase Pascal-like identifiers are used in TypeScript-facing names such as `workspaceId`, `userId`, `appName`, and `createdAt`.
- Timestamp columns consistently use `createdAt` and `updatedAt`, providing uniform auditing across entities.
- Soft-delete uses `deletedAt` instead of replacing rows or using hard deletes.

### Case-Insensitive Email Handling
The `citext` extension is used for email-related columns. This avoids upper/lower-case differences from breaking uniqueness or join logic and complements search normalization in the `public.unaccent_immutable` helper.

### Soft-Delete Pattern
Instead of physically deleting rows, Nudge sets `deletedAt` to mark records inactive. Query builders should exclude rows where `deletedAt IS NOT NULL`. Deletion utilities can batch-move these rows to a trash lifecycle governed by per-workspace retention settings.

### Base-36 Workspace Schema Names
The per-workspace schema names encode the workspace identifier without uppercase letters and without hyphens, making them filesystem-friendly and compatible with standard PostgreSQL object naming rules. This avoids ambiguity between the application's UUID representation and a database schema name.

### Session Revocation Semantics
Session revivation is not merely marking a cache entry stale. The Rust-side revocation path updates `revokedAt`, `revokedReason`, and `updatedAt` on existing non-revoked rows matching the targeted user scope, then clears affected token hashes from Redis. Reasons include user sign-out, supersession, password changes, and ended impersonation.

```mermaid
flowchart TD
  Request["Revoke sessions for user"] --> BaseUpdate["Set revokedAt=now(), revokedReason, updatedAt=now<br/>WHERE userId=$1 AND revokedAt IS NULL"]
  BaseUpdate --> AddWorkspace{"workspaceId provided?"}
  AddWorkspace -->|Yes| AddWs["Add AND workspaceId=$2"]
  AddWorkspace -->|No| AddExcept{"except_session_id provided?"}
  AddExcept -->|Yes| AddEx["Add AND id != $3"]
  AddExcept -->|No| ReturnRows["RETURNING tokenHash"]
  AddWs --> AddExcept
  AddEx --> ReturnRows
  ReturnRows --> DeleteCache["Delete revoked token hashes from Redis"]
  DeleteCache --> Count["Return updated row count"]
```

**Diagram sources**
- [session.rs:912-975](file://rust/crates/server/src/auth/session.rs#L912-L975)

### Entity Inheritance Chain
The baseline reflects an inheritance chain among Nudge's internal entity abstractions:

1. `WorkspaceRelatedEntity`: Adds workspace scoping and lifetime fields common to workspace-associated data.
2. `SyncableEntity`: Extends base entities with synchronization state, source tracking, or synchronization flags.
3. `OverridableEntity`: Provides configurable override semantics for settings, permissions, or feature visibility.

```mermaid
classDiagram
  class WorkspaceRelatedEntity {
    +uuid workspaceId
    +timestamp deletedAt
    +timestamp createdAt
    +timestamp updatedAt
  }

  class SyncableEntity {
    +SyncState syncState
    +string lastSyncAt
    +string createdBySource
  }

  class OverridableEntity {
    +boolean isEnabledOverride
    +uuid overriddenBy
    +boolean isExplicitlyDisabled
  }

  WorkspaceRelatedEntity --> SyncableEntity : "extends"
  SyncableEntity --> OverridableEntity : "extends"
```

**Diagram sources**
- [core-2.61.0.sql:2616-2680](file://rust/baseline/core-2.61.0.sql#L2616-L2680)
- [core-2.61.0.sql:2259-2350](file://rust/baseline/core-2.61.0.sql#L2259-L2350)

### Raw SQL and Compile-Time Safety
Nudge uses SQLX for database access. The session implementation constructs fixed, parameter-bound statements and wraps their query strings with `sqlx::AssertSqlSafe`. For example, fetching a session row embeds a constant column selector string but binds the token hash exclusively through `$1`, while revoking all sessions for a user builds a small dynamic predicate section and wraps the final statement string with `AssertSqlSafe`.

This is a compile-time safety migration rather than a behavioral change: it replaces reliance on interpolated strings with proven-safe fixed query text verified at build time. It does not alter query parameters, execution semantics, caching behavior, or returned session fields.

**Section sources**
- [session.rs:828-836](file://rust/crates/server/src/auth/session.rs#L828-L836)
- [session.rs:912-975](file://rust/crates/server/src/auth/session.rs#L912-L975)

## Performance Considerations

- **Primary key scans**: Relying on `uuid` primary keys is space-efficient relative to large integer sequences but requires proper indexing strategies for foreign-key-heavy queries.
- **Partial indexes**: Queries filtering on non-null deletion or expiration columns benefit greatly from partial indexes that skip deleted/expired rows.
- **citext costs**: Case-insensitive comparisons avoid extra collation conversions but should be indexed with appropriate operators to avoid full table scans during login and account lookup paths.
- **Per-workspace isolation**: Keeping heavy tenant tables under their own schemas limits accidental cross-tenant joins and enables targeted maintenance, backup, and migration strategies.
- **JSON and key–value patterns**: If JSON columns are used, consider generating GIN indexes for frequent attribute searches.
- **Timestamp defaults**: Using server-side defaults for `createdAt` and `updatedAt` reduces inconsistency and client clock drift issues.
- **Session cache consistency**: Because revoked sessions clear corresponding Redis caches after the database update, readers relying on cached sessions must handle invalidated entries gracefully.
- **Dynamic WHERE construction**: Building a short set of conditional `AND` clauses keeps the statement plan stable while allowing optional workspace and except-session filters.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Recommended Action |
|---|---|---|
| Users cannot log in due to email mismatch | Case difference in `email` vs stored value or missing `citext` coverage | Verify login uses normalized email lookups and that indexes cover `citext` comparisons. |
| API requests are rejected unexpectedly | `apiKey` is revoked or expired | Confirm `revokedAt IS NULL` and `expiresAt > now()` via partial index conditions. |
| Workspace data leaks across tenants | Search path or privilege misconfiguration | Verify client sessions use the correct `workspace_<base36_id>` schema search path and least-privileged roles. |
| Deleted rows still appear in results | Query omits `deletedAt IS NULL` | Add soft-delete filter to repository queries. |
| Feature flags not applied | Missing workspace or user scope match | Inspect `featureFlag` scoping constraints and ensure caller passes matching identifiers. |
| Key–value configuration reads return wrong scope | Missing uniqueness on `(key, scopeId)` | Check unique constraints and partial indexes scoped to non-deleted rows. |
| Session remains valid after logout | Redis cache not cleared or revoked session read before cache invalidate | Verify revocation emits the affected `tokenHash` and that cache delete runs. |
| Session fetch fails after adding/removing columns | `SessionRow` column list no longer matches `core."userSession"` | Update `SESSION_ROW_COLUMNS` and the corresponding `#[sqlx(rename = "...")]` annotations together. |
| Compilation warning about unsafe query text | Fixed query string was not wrapped in `sqlx::AssertSqlSafe` | Wrap the static SQL in `AssertSqlSafe` so SQLX can validate query shape at compile time. |

**Section sources**
- [core-2.61.0.sql:2259-2350](file://rust/baseline/core-2.61.0.sql#L2259-L2350)
- [core-2.61.0.sql:864-896](file://rust/baseline/core-2.61.0.sql#L864-L896)
- [core-2.61.0.sql:2616-2680](file://rust/baseline/core-2.61.0.sql#L2616-L2680)
- [session.rs:828-836](file://rust/crates/server/src/auth/session.rs#L828-L836)
- [session.rs:912-975](file://rust/crates/server/src/auth/session.rs#L912-L975)

## Conclusion
Nudge's data model separates cross-tenant infrastructure from tenant-owned data by placing shared entities in the `core` schema and isolating tenant payloads inside dedicated `workspace_<base36_of_uuid>` schemas. Core entities such as `workspace`, `user`, `userWorkspace`, `application`, `appToken`, `apiKey`, and `userSession` form a well-defined identity, authorization, and session backbone, while `featureFlag` and `keyValuePair` provide flexible configuration surfaces. Consistent use of `deletedAt`, `citext`, typed enumerations, base-36 schema names, and clear scoping constraints creates a model suited to secure, scalable multi-tenancy. The inheritance chain through `WorkspaceRelatedEntity`, `SyncableEntity`, and `OverridableEntity` codifies shared workspace-bound behavior across entity types, and the Rust-side SQLX patterns reinforce predictable behavior for session reads and revocation.

[No sources needed since this section summarizes without analyzing specific files]