# Workspace Lifecycle

<cite>
**Referenced Files in This Document**  
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
- [session.rs](file://rust/crates/server/src/auth/session.rs)
- [service.rs](file://rust/crates/server/src/auth/service.rs)
- [kernel.rs](file://rust/crates/server/src/permissions/kernel.rs)
- [state.rs](file://rust/crates/server/src/state.rs)
- [ids.rs](file://rust/crates/core/src/ids.rs)
- [workspace-lifecycle.inc.sh](file://rust/tools/e2e/workspace-lifecycle.inc.sh)
- [record_merge.rs](file://rust/crates/front-app/src/record_merge.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Record Merge Integration](#record-merge-integration)
7. [Dependency Analysis](#dependency-analysis)
8. [Performance Considerations](#performance-considerations)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Best Practices for Workspace Administration](#best-practices-for-workspace-administration)
11. [Conclusion](#conclusion)

## Introduction
This document explains Nudge’s workspace lifecycle management. It covers the complete flow from workspace creation through activation and deletion-related safeguards, subdomain generation, schema isolation, multi-tenant boundaries, stale lock handling, impersonation, session integration, authentication context switching, permission enforcement, operational best practices, and the record merge feature that integrates with workspace record operations.

The implementation lives primarily in the server crate’s authentication module, with support from a core identifier helper, shared session state, role-based permissions, end-to-end test expectations, and the front-end record selection and merge flow.

## Project Structure
Nudge separates tenant workspaces into three cooperating layers:

| Layer | Responsibility | Key artifact |
|---|---|---|
| API entry points | Expose endpoints for workspace creation, activation, impersonation, token exchange, and session restoration | `router()` in `workspace_lifecycle.rs` |
| Auth and session state | Validate principals, issue tokens, maintain cookies and Redis-backed session state | `auth/service.rs`, `auth/session.rs`, `auth/workspace_lifecycle.rs` |
| Data isolation | Assign deterministic Percona-style schemas per workspace and enforce cross-tenant access only through explicit relationships | `core/ids.rs` and SQL queries inside `workspace_lifecycle.rs` |
| Permission model | Compute role-level and object-level record permissions; treat special system records differently | `permissions/kernel.rs` |
| Runtime configuration | Holds database pool, Redis client, JWT service, signing keys, caches, and event registry | `state.rs` |
| Record merge UI | Provides selection validation, duplicate normalization, per-record permission checks, preview, confirmation, and commit flows | `front-app/src/record_merge.rs` |
| Record page and metadata loading | Supplies object metadata, views, and record-loading helpers consumed by the merge flow | `front-app/src/records.rs` |
| Contract tests | Validate error codes, status codes, cookie behavior, and expected responses | `tools/e2e/workspace-lifecycle.inc.sh` |

```mermaid
graph TB
    Client["HTTP Client"]
    Router["Workspace Lifecycle Router<br/>POST /auth/workspace<br/>POST /auth/workspace/activate<br/>POST /auth/impersonate<br/>POST /auth/impersonation/tokens<br/>POST /auth/stop-impersonation"]
    Principal["Principal Guards<br/>Creator / Activator / Impersonator"]
    DB["Core PostgreSQL Pool"]
    Redis["Redis Session Store"]
    Schema["Per-Workspace Database Schema"]
    SessionMgr["Session Manager"]
    PermKernel["Permission Kernel"]
    FrontMerge["Front-end Record Merge Dialog"]

    Client --> Router
    Router --> Principal
    Principal --> DB
    Router --> SessionMgr
    SessionMgr --> Redis
    SessionMgr --> SessionMgr
    Router --> DB
    DB --> Schema
    Router --> PermKernel
    FrontMerge --> PermKernel
    FrontMerge --> Router
```

**Diagram sources**  
- [workspace_lifecycle.rs:1809-1814](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1809-L1814)
- [workspace_lifecycle.rs:450-550](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L450-L550)
- [session.rs:1-100](file://rust/crates/server/src/auth/session.rs#L1-L100)
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [record_merge.rs:185-336](file://rust/crates/front-app/src/record_merge.rs#L185-L336)
- [records.rs:1-L1971](file://rust/crates/front-app/src/records.rs#L1-L1971)

**Section sources**
- [workspace_lifecycle.rs:1809-1814](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1809-L1814)
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)

## Core Components
- **Workspace lifecycle router**: registers HTTP endpoints for workspace creation, activation, impersonation, impersonated login token exchange, and stopping impersonation.
- **Creator principal guard**: restricts workspace creation to authenticated users using an access or workspace-agnostic token, not API keys and not already impersonating sessions.
- **Activator principal guard**: restricts activation to users with an active access or playground token carrying both user identity and workspace context.
- **Impersonation guards**: restrict impersonation to human-like access tokens, prevent API-key impersonation, and preserve the separation between administrator-initiated impersonation flows and normal user operations.
- **Subdomain generator**: produces safe, reserved-free, collision-resilient workspace names derived from email, display name, and controlled random combinations.
- **Schema resolver**: converts workspace IDs into deterministic base-36 Postgres schema names for data isolation.
- **Permission kernel**: computes object-level permissions and treats special objects such as workflow runs and workspace members differently.
- **Record merge dialog**: validates object and record merge support, tracks normalized selection and search state, fetches per-record update/delete permissions, builds merge previews, enforces a nine-record maximum, renders related-record effects, and commits a merge through `query_builder::merge_many_mutation`.

**Section sources**
- [workspace_lifecycle.rs:1809-1814](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1809-L1814)
- [workspace_lifecycle.rs:720-900](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L720-L900)
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)
- [kernel.rs:1-120](file://rust/crates/server/src/permissions/kernel.rs#L1-L120)
- [record_merge.rs:1-L336](file://rust/crates/front-app/src/record_merge.rs#L1-L336)

## Architecture Overview
A workspace is created by an authenticated creator, provisioned with default roles and application metadata, then activated by an authorized activator in the same workspace. Activation is idempotent: repeated calls on an already-created workspace return the current state while seeding standard objects if needed.

At the same time, Nudge’s front-end record listing and merge facilities allow administrators and permitted users to select multiple compatible records, check their individual permissions, preview conflict resolution, confirm the operation, and commit the merge while preserving selection order and survivor routing.

```mermaid
sequenceDiagram
    participant C as "Client"
    participant R as "Lifecycle Router"
    participant G as "Principal Guard"
    participant D as "PostgreSQL"
    participant S as "Schema Isolation"
    participant J as "JWT Token Service"
    participant X as "Standard Objects Seeder"

    C->>R: Create workspace with display name and optional subdomain
    R->>G: require_creator_principal()
    G-->>R: user_id
    R->>D: Insert workspace, custom application, invite hash
    D-->>R: success
    R->>J: Issue login token for first user
    J-->>R: login_token
    R-->>C: {loginToken, workspaceId}

    C->>R: Exchange login token for access + refresh
    R-->>C: accessToken, refreshToken

    C->>R: Activate workspace
    R->>G: require_activator_principal()
    G-->>R: user_id, workspace_id
    R->>D: Lock activation with staleness check
    alt Already CREATED/ACTIVE
        R->>X: Seed standard objects (if required)
        X-->>R: seeded or error
        R-->>C: Current workspace state
    else Fresh activation
        R->>S: CREATE SCHEMA per workspace_id
        R->>D: Insert admin/member/custom-application roles
        R->>D: Assign admin role to creator
        R->>D: Update workspace with schema and CREATED status
        R->>X: Seed standard objects
        R-->>C: CREATED state
    end
```

**Diagram sources**
- [workspace_lifecycle.rs:900-1060](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L900-L1060)
- [workspace_lifecycle.rs:1060-1350](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1350)
- [service.rs:70-180](file://rust/crates/server/src/auth/service.rs#L70-L180)
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)

## Detailed Component Analysis

### Workspace Creation Workflow
The creation endpoint:

1. Requires a non-API-key access or workspace-agnostic token where the caller is not impersonating.
2. Normalizes and requires a non-empty display name.
3. Reads the requesting user’s email and locale from `core.user`.
4. Accepts an optional user-provided subdomain after validating format, reserved-word exclusion, and uniqueness.
5. If no valid subdomain is supplied, delegates to `generate_available_subdomain`, which prioritizes email domain label, display-name slug, and then random prefix/color/suffix candidates.
6. Begins a transaction that inserts:
   - The workspace row with `PENDING_CREATION` status.
   - A custom local application row.
   - A `userWorkspace` membership joining the creator with the workspace.
7. Issues a login token tied to the new workspace so the creator can exchange it for access and refresh tokens.

```mermaid
flowchart TD
    Start(["Create Workspace Request"]) --> RequireCreator["require_creator_principal()"]
    RequireCreator --> ValidToken{"Valid creator token?"}
    ValidToken -->|No| DenyCreator["Return permission denied"]
    ValidToken -->|Yes| ReadUser["Read email and locale"]
    ReadUser --> SubdomainChoice{"User provided subdomain?"}
    SubdomainChoice -->|Yes| ValidateManual["Validate format + reserved + uniqueness"]
    ValidateManual --> BadManual{"Valid and free?"}
    BadManual -->|No| RejectManual["Return invalid or taken error"]
    BadManual -->|Yes| UseManual["Use manual subdomain"]
    SubdomainChoice -->|No| GenerateAuto["Generate available subdomain"]
    GenerateAuto --> ChooseCandidate["Try email-derived, name-derived, numbered, random"]
    ChooseCandidate --> Found{"Free candidate found?"}
    Found -->|No| Fallback["Fallback to random subdomain"]
    Found -->|Yes| UseAuto["Use auto subdomain"]
    Fallback --> BeginTx["Begin database transaction"]
    UseAuto --> BeginTx
    UseManual --> BeginTx
    BeginTx --> InsertWorkspace["Insert workspace + application + member"]
    InsertWorkspace --> CommitTx["Commit transaction"]
    CommitTx --> IssueToken["Issue login token"]
    IssueToken --> Response["Return 201 with login token and workspaceId"]
```

**Diagram sources**
- [workspace_lifecycle.rs:720-900](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L720-L900)
- [workspace_lifecycle.rs:900-L1060](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L900-L1060)
- [service.rs:70-L120](file://rust/crates/server/src/auth/service.rs#L70-L120)

**Section sources**
- [workspace_lifecycle.rs:720-900](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L720-L900)
- [workspace_lifecycle.rs:900-1060](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L900-L1060)

#### Subdomain Generation Strategy
Subdomains are validated against strict rules before insertion:

| Rule | Requirement |
|---|---|
| Shape | Nonempty, ASCII lowercase alphanumeric plus hyphens, maximum length 30, starts and ends with alphanumeric |
| Reserved prefix | Does not start with `api-` |
| Reserved words | Not present in the fixed reserved-subdomain list, including entries like `admin`, `www`, `api`, `signin`, and common top-level domains |
| Uniqueness | Must not be owned by another workspace |

The generation order is:

1. Optional user-supplied value, accepted only when valid and free.
2. Domain label from the creator’s email address, lowercased.
3. Slugged workspace display name converted to lowercase, separated by hyphens, trimmed to the allowed maximum.
4. Numbered variants under `MAX_NUMBERED_SUFFIX_ATTEMPTS`, starting at `-2`.
5. Random variants up to `MAX_RANDOM_FALLBACK_ATTEMPTS`, built from one prefix, one color, and one suffix drawn from large static arrays.
6. If no free candidate is found during validation, the function falls back to generating a fresh random subdomain.

```mermaid
flowchart TD
    Input["Input email and display name"] --> EmailLabel["Extract domain label"]
    EmailLabel --> ValidEmail{"Valid and allowed?"}
    ValidEmail -->|Yes| Candidate1["base = email label"]
    ValidEmail -->|No| DisplayName["Slug display name"]
    DisplayName --> ValidName{"Nonempty slug?"}
    ValidName -->|Yes| Candidate2["base = slugged name"]
    ValidName -->|No| Candidate3["base = generate_random_subdomain()"]
    ValidEmail -->|No| Candidate3
    Candidate3 --> BuildList["Build numbered candidates up to MAX_NUMBERED_SUFFIX_ATTEMPTS"]
    Candidate2 --> BuildList
    Candidate1 --> BuildList
    BuildList --> AddRandom["Append random candidates up to MAX_RANDOM_FALLBACK_ATTEMPTS"]
    AddRandom --> CheckTaken["Check each candidate against core.workspace"]
    CheckTaken --> Free{"First free candidate?"}
    Free -->|Yes| ReturnFree["Return candidate"]
    Free -->|No| ForceRandom["Return generated_random_subdomain"]
```

**Diagram sources**
- [workspace_lifecycle.rs:450-550](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L450-L550)
- [workspace_lifecycle.rs:720-800](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L720-L800)

Constants used include:
- `SUBDOMAIN_MAX_LENGTH`: 30 characters.
- `MAX_NUMBERED_SUFFIX_ATTEMPTS`: up to 50 numbered fallbacks.
- `MAX_RANDOM_FALLBACK_ATTEMPTS`: up to 10 random fallbacks.
- Static lists for random prefixes, colors, suffixes, and reserved subdomains.

**Section sources**
- [workspace_lifecycle.rs:450-550](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L450-L550)
- [workspace_lifecycle.rs:720-800](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L720-L800)

### Schema Isolation and Multi-Tenant Boundaries
Each workspace receives its own deterministic schema name computed as `workspace_` followed by a base-36 encoding of its UUID. This provides hard logical isolation at the schema layer:

| Element | Behavior |
|---|---|
| Deterministic naming | Same workspace ID always maps to the same schema name across deployments |
| Creation timing | The per-workspace schema is created during workspace activation, not necessarily during creation |
| Default schema path | Application database connections set `search_path TO core, public`; workspace data normally lives under the workspace’s own schema |
| Tenant scope | Cross-tenant access must go through explicit foreign-key relationships in the core schema; there is no automatic cross-schema visibility |

```mermaid
graph LR
    CoreDB["core schema"]
    WS1["workspace_<id-1>"]
    WS2["workspace_<id-2>"]
    WS3["workspace_<id-3>"]

    CoreDB -->|"Membership, applications, identities, workspace metadata"| WS1
    CoreDB -->|"Explicit FKs where required"| WS2
    CoreDB -->|"Explicit FKs where required"| WS3
```

**Diagram sources**
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)
- [workspace_lifecycle.rs:1060-1260](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1260)
- [state.rs:17-35](file://rust/crates/server/src/state.rs#L17-L35)

**Section sources**
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)
- [workspace_lifecycle.rs:1060-1260](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1260)
- [state.rs:17-35](file://rust/crates/server/src/state.rs#L17-L35)

### Workspace Activation and Stale Lock Handling
Activation validates the caller via `require_activator_principal`, loads the workspace by ID and deleted-at guard, and handles two main paths:

| State | Behavior |
|---|---|
| `CREATED` or `ACTIVE` | Returns current workspace state and seeds standard objects when necessary |
| Pending or stale ongoing | Atomically updates activation status to `ONGOING_CREATION` and timestamp only when the row has not been locked recently |

The staleness window is defined by `WORKSPACE_ACTIVATION_STALE_LOCK_SECS`, equal to 300 seconds, or five minutes. An old ongoing activation can be replaced by a newer activation attempt, enabling recovery from crashed provisioning workflows.

After obtaining the exclusive lock:

1. Verifies the activating user exists in the target workspace.
2. Creates the workspace’s isolated schema.
3. Inserts core roles:
   - Admin role.
   - Member role.
   - Custom application role labeled “Workspace Custom Application.”
4. Assigns the custom application requested role to the application.
5. Grants the admin role target assignment to the activating user.
6. Sets the workspace’s default role to member, writes the database schema name, and marks the workspace as `CREATED`.
7. Seeds standard objects. On success, invalidates workspace metadata maps and rebuilds access groups. On failure, logs and returns an internal error.

```mermaid
sequenceDiagram
    participant C as "Client"
    participant A as "activate_workspace()"
    participant D as "PostgreSQL"
    participant I as "Schema Resolver"
    participant M as "Metadata Cache"

    C->>A: POST /auth/workspace/activate
    A->>D: Load workspace
    D-->>A: Workspace row
    alt Already CREATED or ACTIVE
        A->>D: Seed standard objects (optional)
        A-->>C: Current state
    else Needs activation
        A->>D: UPDATE activationStatus=ONGOONG_CREATION<br/>if PENDING or stale ONGOING
        alt Row affected
            A->>I: Build schema name from workspace_id
            A->>D: CREATE SCHEMA IF NOT EXISTS
            A->>D: Insert roles + assign admin to activator
            A->>D: Update workspace CREATED + schema
            A->>M: Invalidate + rebuild caches
            A-->>C: CREATED state
        else Row unaffected
            A-->>C: Internal error, activation already proceeding
        end
    end
```

**Diagram sources**
- [workspace_lifecycle.rs:1060-1260](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1260)
- [workspace_lifecycle.rs:186-186](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L186-L186)
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)

Important constants:
- `WORKSPACE_ACTIVATION_STALE_LOCK_SECS`: 300 seconds.
- `IMPERSONATION_REFRESH_LIFETIME_SECS`: 86,400 seconds (24 hours).
- `SUBDOMAIN_MAX_LENGTH`: 30 characters.

**Section sources**
- [workspace_lifecycle.rs:186-186](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L186-L186)
- [workspace_lifecycle.rs:1060-1260](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1260)

### Deletion and Cleanup Boundaries
Deletion is enforced at several levels:

- User rows are loaded only when their `deletedAt` field is null, protecting existing deletions during lookup.
- Workspace rows carry a `deletedAt` column that protects reads and ownership checks.
- User memberships are queried with a deleted-at guard in critical activation paths.
- Two-factor method counts exclude deleted methods when computing whether 2FA is provisioned and verified.
- Sign-up paths reject accounts with `deletedAt` not null.

The source does not implement workspace record hard deletion directly in this file; workspace data is logically isolated through schema naming and workspace-level rows, with deletion handled by additional components elsewhere in the codebase. Administrators should therefore consider workspace deactivation or soft-deletion pathways rather than schema drop unless explicitly supported by other services.

**Section sources**
- [workspace_lifecycle.rs:900-L980](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L900-L980)
- [workspace_lifecycle.rs:1060-L1260](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1260)
- [service.rs:120-L160](file://rust/crates/server/src/auth/service.rs#L120-L160)

### Impersonation System
Impersonation allows administrators or privileged workspace users to act as another user within a workspace without knowing that user’s credentials.

#### Levels and Boundaries
There are two impersonation levels:

| Level | Trigger | Requirements |
|---|---|---|
| Workspace-level impersonation | Impersonator and target belong to the same workspace | Target permits impersonation; impersonator has either the `IMPERSONATE` permission flag or a role granting `canImpersonate`; privilege parity rules apply |
| Server-level impersonation | Impersonator and target belong to different workspace memberships | `canImpersonate` and target `allowImpersonation`; development environment bypasses 2FA requirements; otherwise, configured two-factor methods must be present and verified; admins may impersonate full-admin targets only if they themselves have full admin access |

```mermaid
flowchart TD
    Start["Impersonation Request"] --> CheckProvider{"Access or playground token?"}
    CheckProvider -->|No| DenyAPI["Deny impersonation"]
    CheckProvider -->|Yes| LoadActor["Load impersonator party"]
    LoadActor --> LoadTarget["Load target party"]
    LoadTarget --> SelfCheck{"Same user?"}
    SelfCheck -->|Yes| DenySelf["Reject self-impersonation"]
    SelfCheck -->|No| DetermineLevel{"Same workspace?"}
    DetermineLevel -->|Yes| WorkspaceRules["Apply workspace permission flags<br/>and privilege parity rules"]
    DetermineLevel -->|No| ServerRules["Apply server-level gate<br/>check 2FA in production<br/>apply full-admin parity rule"]
    WorkspaceRules --> Decide{"Allowed?"}
    ServerRules --> Decide
    Decide -->|No| Forbidden["Forbidden error"]
    Decide -->|Yes| LoginToken["Issue impersonation login token"]
    LoginToken --> Exchange["Exchange for access + refresh tokens"]
```

**Diagram sources**
- [workspace_lifecycle.rs:450-550](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L450-L550)
- [workspace_lifecycle.rs:1060-1350](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1350)
- [workspace_lifecycle.rs:1350-L1420](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1350-L1420)

#### Token Flow
1. **Start impersonation**: `POST /auth/impersonate` returns an impersonation-specific login token.
2. **Exchange token**: `POST /auth/impersonation/tokens` verifies the impersonation token, ensures it has not been consumed, loads both actor and target parties again, performs final authorization checks, consumes the login token once through Redis, issues access and refresh tokens, creates a session, and returns cookies.
3. **Stop impersonation**: `POST /auth/stop-impersonation` revokes the current session if applicable, clears impersonation cookies, optionally restores the prior impersonator session, and indicates whether restoration is possible.

```mermaid
sequenceDiagram
    participant Admin as "Administrator"
    participant API as "/auth/impersonate"
    participant JWT as "JWT Service"
    participant EXCH as "/auth/impersonation/tokens"
    participant SESS as "Session Manager"
    participant REDIS as "Redis"

    Admin->>API: workspaceId, userId
    API->>API: validate access token, load actor/target
    API->>API: authorization checks
    API-->>Admin: impersonation loginToken
    Admin->>EXCH: impersonation loginToken, workspaceId
    EXCH->>JWT: verify login token
    EXCH->>REDIS: consume(jti) atomically
    EXCH->>REDIS: mark used
    EXCH->>SESS: create session for target
    EXCH-->>Admin: accessToken, refreshToken + cookies
```

**Diagram sources**
- [workspace_lifecycle.rs:1060-1420](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1420)

#### Impersonation Authorization Rules
- API keys cannot start impersonation.
- Active impersonation contexts cannot start another impersonation.
- Self-impersonation is forbidden.
- Server-level impersonation in non-development environments requires configured and verified two-factor methods unless server admin workspace gating changes behavior.
- Full-admin targets can only be impersonated by actors who also have full-admin privileges.
- Workspace-level impersonation requires explicit permission flags and maintains privilege parity between actor and target.

**Section sources**
- [workspace_lifecycle.rs:450-550](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L450-L550)
- [workspace_lifecycle.rs:720-900](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L720-L900)
- [workspace_lifecycle.rs:1060-1420](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1420)

### Session Management and Authentication Context Switching
Sessions bridge between bearer tokens, cookie persistence, and impersonation state.

Key concepts:

| Concept | Detail |
|---|---|
| Session tokens | Generated with a distinct prefix and stored hashed in persistent storage |
| Cookies | Secure and insecure variants exist, with `__Host-*` variants for tighter cookie safety |
| Origin control | Request origin headers govern when secure session cookies are issued or returned |
| Context resolution | Bearer tokens and cookie session tokens are resolved differently; session cookies are preferred when present |
| Session caching | In-memory cache TTL and max touch intervals are maintained to reduce database pressure |
| Impersonator cookies | Separate cookies identify the original administrator’s impersonator session |
| Restoration | `canRestoreImpersonatorSession` validates that a parked impersonator session is a normal access token belonging to the impersonator |

When stopping impersonation:

1. Resolve either a bearer token or a session cookie.
2. Confirm the payload type is `ACCESS` or `PLAYGROUND`.
3. Extract the impersonator’s user-workspace identifier from an impersonating payload.
4. Revoke the presented session if present.
5. Attempt to restore the parked impersonator cookie if it matches the actor’s identity and represents a non-impersonating access session.
6. Otherwise clear normal and impersonator session values.

```mermaid
flowchart TD
    Stop(["Stop Impersonation"]) --> Resolve["Resolve token or session cookie"]
    Resolve --> ValidType{"ACCESS or PLAYGROUND?"}
    ValidType -->|No| Deny["Deny request"]
    ValidType -->|Yes| ExtractImpersonator["Extract impersonator user workspace id"]
    ExtractImpersonator --> Revoke["Revoke current session if present"]
    Revoke --> Restore{"Can restore parked impersonator session?"}
    Restore -->|Yes| SetRestored["Set impersonator cookie"]
    Restore -->|No| ClearCookies["Clear normal + impersonator cookies"]
    SetRestored --> OK["OK with canRestoreImpersonatorSession true"]
    ClearCookies --> OK
```

**Diagram sources**
- [workspace_lifecycle.rs:1420-L1809](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1420-L1809)
- [session.rs:1-L120](file://rust/crates/server/src/auth/session.rs#L1-L120)

**Section sources**
- [session.rs:1-L120](file://rust/crates/server/src/auth/session.rs#L1-L120)
- [workspace_lifecycle.rs:1350-L1809](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1350-L1809)

### Permission Enforcement During Workspace Operations
Workspace lifecycle operations do not rely solely on global role labels. They use stricter principal guards and, for impersonation, explicit permission evaluation.

- Creator and activator guards disallow API keys and inappropriate token types, ensuring workspace operations require browser or interactive-token flows.
- For impersonation authorization, the code evaluates:
  - Whether both actor and target allow impersonation.
  - Whether the impersonator holds the `IMPERSONATE` permission flag or the relevant role capability.
  - Whether privilege parity is respected, especially for administrators.
  - Environment-dependent two-factor requirements for server-level impersonation.

The permission kernel further models role and object record permissions, treating special objects like `workflowRun`, `workspaceMember`, and `agentChatThread` differently. Workflows and workspace-member features can be enabled or restricted by feature-flagged permissions such as AI and WORKFLOWS.

```mermaid
classDiagram
    class RoleDefinition {
        +can_read_all_object_records
        +can_update_all_object_records
        +can_soft_delete_all_object_records
        +can_destroy_all_object_records
        +object_permissions
        +row_level_permission_rules
    }

    class ObjectRecordsPermissions {
        +object_metadata_id
        +can_create_all_records
        +can_read_all_records
        +can_update_all_records
        +can_soft_delete_all_records
        +can_destroy_all_records
        +unreadable_fields
        +uneditable_fields
        +can_read_some_records
    }

    class WorkspacePermissionSet {
        +objects
        +can_read_all_records
        +can_update_all_records
    }

    RoleDefinition --> ObjectRecordsPermissions : "produces"
    ObjectRecordsPermissions --> WorkspacePermissionSet : "aggregated"
```

**Diagram sources**
- [kernel.rs:1-L1961](file://rust/crates/server/src/permissions/kernel.rs#L1-L1961)

**Section sources**
- [workspace_lifecycle.rs:720-900](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L720-L900)
- [workspace_lifecycle.rs:1060-1350](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1350)
- [kernel.rs:1-L200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)

### Practical Workspace Provisioning Workflows

#### Manual Workspace Provisioning
Typical sequence:

1. Sign up and receive a workspace with pending creation status and a first-user login token.
2. Optionally create additional workspaces through the authenticated workspace API.
3. Exchange any workspace login token for access and refresh tokens.
4. Call `/auth/workspace/activate` from a member of that workspace.
5. Retrieve `/auth/me` and `/auth/roles` to confirm workspace state and seeded roles.

End-to-end assertions include:
- Duplicate workspace creation rejects duplicate subdomains.
- Reserved subdomains are rejected.
- Missing display name returns invalid input.
- Unauthenticated workspace creation fails with an authentication error.
- Roles are empty before activation but contain seeded admin, member, and custom-application roles after activation.

**Section sources**
- [workspace-lifecycle.inc.sh:1-L145](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L1-L145)

#### Impersonation-Assisted Administration
Typical administrative sequence:

1. Authenticate as an administrator.
2. Obtain a login token for the target workspace.
3. Verify roles, potentially create an API key scoped to an administrative role for programmatic tasks.
4. Start impersonation targeting another user in the same workspace.
5. Exchange the impersonation login token to obtain an access token acting as the target.
6. Use session cookies where appropriate and stop impersonation when finished.
7. Validate denial cases: missing authentication, insufficient permissions, unknown target, self-impersonation, server-level restrictions, and API-key impersonation attempts.

**Section sources**
- [workspace-lifecycle.inc.sh:60-L145](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L60-L145)
- [workspace_lifecycle.rs:1060-L1420](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1420)

## Record Merge Integration

### Overview
The selected change adds record merging to the frontend records route through `record_merge.rs`. The merge flow is separate from workspace CRUD, but it depends on workspace record listings, object metadata, permissions, and workspace-scoped GraphQL mutations. It supports selection validation, duplicate removal, per-record permission fetching, configurable preview, confirmation, retry handling, and survivor routing.

```mermaid
flowchart TD
    Open(["Open merge dialog"]) --> Select["Select 2–9 records"]
    Select --> Normalize["Normalize duplicates by id"]
    Normalize --> ValidateCount{"2–9 unique records?"}
    ValidateCount -->|No| BlockSelection["Block continue"]
    ValidateCount -->|Yes| CheckObject["Verify object supports merge<br/>update + destroy permissions"]
    CheckObject --> CheckRecords["Fetch per-record canUpdate/canDelete"]
    CheckRecords --> AllAllowed{"All selected records allowed?"}
    AllAllowed -->|No| HideOption["Hide merge option or disable continuation"]
    AllAllowed -->|Yes| Configure["Configure merge settings and priority record"]
    Configure --> Preview["Build dry-run merge query"]
    Preview --> Ready{"Preview succeeded?"}
    Ready -->|No| ShowError["Show preview error"]
    Ready -->|Yes| Confirm["Ask confirmation"]
    Confirm -->|Cancel| BackToConfigure["Back to configure"]
    Confirm -->|Confirm| Commit["Run commit merge mutation"]
    Commit --> Success{"Success?"}
    Success -->|No| Retry["Allow retry from confirming stage"]
    Success -->|Yes| Navigate["Navigate to merged record or index"]
```

**Diagram sources**
- [record_merge.rs:62-L105](file://rust/crates/front-app/src/record_merge.rs#L62-L105)
- [record_merge.rs:135-L195](file://rust/crates/front-app/src/record_merge.rs#L135-L195)
- [record_merge.rs:185-L336](file://rust/crates/front-app/src/record_merge.rs#L185-L336)
- [record_merge.rs:528-L1843](file://rust/crates/front-app/src/record_merge.rs#L528-L1843)

### Selection and Duplicate Search State
The merge dialog maintains a staged state machine rather than allowing arbitrary navigation. States include selecting records, configuring merge settings, previewing, confirming, committing, failed preview, failed merge, and success. Transitions strictly enforce:

- Continuing selection only proceeds when the user selects between two and nine records.
- Duplicate record IDs are deduplicated based on record identifiers.
- Ordered record IDs are validated before building a merge document.
- The priority record must be one of the selected records.
- At least two different records are required to build a merge.

`normalize_selection` keeps record selections deterministic by accepting only entries with nonempty ids and tracking seen ids through a set. `ordered_record_ids` preserves stable ordering while enforcing the same uniqueness requirement for merge payloads.

```mermaid
stateDiagram-v2
    [*] --> SelectRecords
    SelectRecords --> Configure : ContinueSelection(2..=9)
    Configure --> SelectRecords : BackToSelection
    Configure --> Previewing : BeginPreview
    Previewing --> PreviewReady : PreviewReady
    Previewing --> PreviewFailed : PreviewFailed
    PreviewFailed --> Previewing : RetryPreview
    PreviewReady --> Configure : EditSettings
    PreviewReady --> Confirming : AskConfirmation
    Confirming --> PreviewReady : CancelConfirmation
    Confirming --> Merging : ConfirmMerge
    Merging --> Succeeded : MergeSucceeded
    Merging --> Confirming : MergeFailed
    Confirming --> Confirming : RetryMerge
```

**Diagram sources**
- [record_merge.rs:62-L105](file://rust/crates/front-app/src/record_merge.rs#L62-L105)

**Section sources**
- [record_merge.rs:107-L135](file://rust/crates/front-app/src/record_merge.rs#L107-L135)
- [record_merge.rs:32-L47](file://rust/crates/front-app/src/record_merge.rs#L32-L47)

### Record Permission Checks
Each selected record carries fine-grained permission information through the `recordPermissions` field. The front-end uses a dedicated GraphQL query to fetch permissions for all selected records in bulk. Permissions are interpreted as:

| Field | Meaning in Merge Flow |
|---|---|
| `canUpdate` | Required for merge participation |
| `canDelete` | Required because merging may delete conflicting child records or related links |
| `canRead`, `canSoftDelete` | Available on the response shape but not enforced as primary merge gates in the reviewed functions |

The permission-fetch pipeline:

1. Converts selected records to ordered, deduplicated IDs.
2. Sends a `recordPermissions(targets: [...])` GraphQL request.
3. Maps results back into a map keyed by record ID.
4. Applies permissions onto the serialized record JSON.
5. Allows cancellation by revision: later generations drop stale permission updates.

```mermaid
flowchart TD
    Records["Selected record JSON"] --> IDs["Extract ordered IDs"]
    IDs --> Query["GraphQL recordPermissions query"]
    Query --> Parse["Parse per-record permissions"]
    Parse --> Map["Map by record id"]
    Map --> Apply["Insert recordPermissions(canUpdate, canDelete)"]
    Apply --> Signal["Emit updated selected_records signal"]
```

**Diagram sources**
- [record_merge.rs:148-L205](file://rust/crates/front-app/src/record_merge.rs#L148-L205)
- [record_merge.rs:228-L336](file://rust/crates/front-app/src/record_merge.rs#L228-L336)

**Section sources**
- [record_merge.rs:148-L205](file://rust/crates/front-app/src/record_merge.rs#L148-L205)
- [record_merge.rs:228-L336](file://rust/crates/front-app/src/record_merge.rs#L228-L336)

### Object-Level Merge Gate
An object supports merge when:

- The object is active.
- The object is not a system object.
- The object is neither `workflow` nor `dashboard`.

For the current permission context, merge is allowed only when:

- The object passes the generic object gate.
- The object’s record-access profile grants both `can_update` and `can_destroy`.
- Every selected record has both `canUpdate` and `canDelete` truthy.

This prevents merging when permissions permit read or update-only operations, or when a record lacks the ability to participate in destructive conflict resolution.

```mermaid
flowchart TD
    Object["ObjectMetadata"] --> Active{"Active and not system?"}
    Active -->|No| Disallowed["Merge disabled"]
    Active -->|Yes| Name{"Not workflow/dashboard?"}
    Name -->|No| Disallowed
    Name -->|Yes| Access["PermissionContext can_update + can_destroy"]
    Access -->|No| Disallowed
    Access -->|Yes| Records["Every selected record canUpdate + canDelete"]
    Records -->|No| Disallowed
    Records -->|Yes| Allowed["Merge allowed"]
```

**Diagram sources**
- [record_merge.rs:158-L220](file://rust/crates/front-app/src/record_merge.rs#L158-L220)

**Section sources**
- [record_merge.rs:158-L220](file://rust/crates/front-app/src/record_merge.rs#L158-L220)

### Preview, Configuration, and Child Effects
The preview stage builds a dry-run merge using `front_core::query_builder::merge_many_mutation`, passing:

- Deduplicated record IDs.
- Index of the chosen priority record.
- `dry_run = true`.

On successful preview, the UI presents field-level conflicts in a table and lists one-to-many relations separately as related-record effects. To-many relation fields display how many related edges move to the surviving record, with truncation summarized when too many children are listed. One-to-one and simple scalar fields are rendered as part of the comparison table.

Key behaviors:

- `merge_fields` excludes to-many relations, unsupported fields, system fields, `id`, `searchVector`, and `position`.
- `child_effect_labels` walks relation edges and displays target record labels.
- Upstream tests assert that the merge payload honors selection order, places the selected priority record at the intended index, caps merges at nine records, routes successfully merged records appropriately, and renders accessible preview markup.

```mermaid
flowchart TD
    Settings["Configure priority record and settings"] --> Build["Build merge document<br/>with priority index"]
    Build --> DryRun{"dry_run = true"}
    DryRun --> Table["Conflict field table"]
    DryRun --> Children["Related one-to-many records"]
    Table --> Review["Review differences"]
    Children --> Review
    Review --> Confirm["Request confirmation"]
```

**Diagram sources**
- [record_merge.rs:135-L170](file://rust/crates/front-app/src/record_merge.rs#L135-L170)
- [record_merge.rs:347-L446](file://rust/crates/front-app/src/record_merge.rs#L347-L446)
- [record_merge.rs:1273-L1343](file://rust/crates/front-app/src/record_merge.rs#L1273-L1343)

**Section sources**
- [record_merge.rs:135-L170](file://rust/crates/front-app/src/record_merge.rs#L135-L170)
- [record_merge.rs:347-L446](file://rust/crates/front-app/src/record_merge.rs#L347-L446)
- [record_merge.rs:1273-L1343](file://rust/crates/front-app/src/record_merge.rs#L1273-L1343)

### Failure Recovery and Routing
Merge failures preserve meaningful stages:

- Failed preview returns to a fail state where the user can retry or edit settings.
- Failed commit returns to the confirming stage, permitting a single retry rather than resetting the entire selection.
- Successful completion advances the page and navigates toward the merged survivor record or the appropriate index view.

Tests cover these recovery behaviors, including the case where canceled background searches cannot wedge a later-opened dialog, nested focus capture remains consistent, and the merged record route renders a record show page rather than the index.

**Section sources**
- [record_merge.rs:62-L105](file://rust/crates/front-app/src/record_merge.rs#L62-L105)
- [record_merge.rs:1602-L1843](file://rust/crates/front-app/src/record_merge.rs#L1602-L1843)

### Integration with Records Route and Metadata Loading
The workspace records system supplies object metadata and record-loading infrastructure. Record-page arguments describe pagination, filter, ordering, depth, and limit options. The merge dialog imports `load_records` and `records_from_response` to interact with the broader record-loading pipeline, although the reviewed source establishes the merge-specific logic rather than duplicating workspace record retrieval.

Where relevant to workspace administration, workspace metadata loading supports cached generation tokens, timeout protection, revision counters, and error propagation. The merge flow depends on correct metadata to resolve the routed plural object name and to determine supported fields, relation targets, and label identifier fields.

```mermaid
graph LR
    RecordsPage["Records Page & Metadata"]
    Args["RecordPageArgs"]
    Meta["WorkspaceMetadata"]
    MergeDialog["RecordMergeDialog"]
    Builder["query_builder::merge_many_mutation"]

    RecordsPage --> Args
    RecordsPage --> Meta
    Meta --> MergeDialog
    Args --> MergeDialog
    MergeDialog --> Builder
```

**Diagram sources**
- [records.rs:1-L1971](file://rust/crates/front-app/src/records.rs#L1-L1971)
- [record_merge.rs:1-L40](file://rust/crates/front-app/src/record_merge.rs#L1-L40)

**Section sources**
- [record_merge.rs:1-L40](file://rust/crates/front-app/src/record_merge.rs#L1-L40)
- [records.rs:1-L1971](file://rust/crates/front-app/src/records.rs#L1-L1971)

## Dependency Analysis
The major runtime dependencies are:

| Dependency | Purpose | Usage in Workspace Lifecycle |
|---|---|---|
| PostgreSQL (`core_pool`) | Stores workspace, user, membership, application, role, token, and related metadata | All lifecycle mutations, lookups, schema creation, and role assignments |
| Redis | Provides distributed lock semantics and single-use token consumption for impersonation login tokens | One-time login token consumption and session store |
| JWT Service | Signs and verifies access, refresh, workspace-agnostic, playground, and login tokens | Impersonation login tokens, access tokens, refresh tokens |
| UUID Generator | Produces unique identifiers for workspaces, applications, roles, invitations, and temporary tokens | Every resource creation step |
| Base36 ID Utility | Converts UUIDs into stable workspace schema names | Deterministic schema selection |
| Frontend GraphQL Client | Calls backend GraphQL operations such as record permission checks and merge mutations | Record permission fetching and merge preview/commit |
| End-to-End Test Suite | Encodes the external API contract and expected error envelope | Drives acceptance criteria for errors, statuses, and cookie flow |

```mermaid
graph TB
    App["AppState"]
    Pg["PgPool"]
    RD["Redis Client"]
    JWT["JwtService"]
    L["workspace_lifecycle.rs"]
    S["session.rs"]
    I["ids.rs"]
    K["kernel.rs"]
    RM["record_merge.rs"]
    RR["records.rs"]

    App --> Pg
    App --> RD
    App --> JWT
    L --> App
    L --> I
    L --> S
    L --> K
    RM --> RR
```

**Diagram sources**
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [workspace_lifecycle.rs:1-L20](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1-L20)
- [ids.rs:1-53](file://rust/crates/core/src/ids.rs#L1-L53)
- [session.rs:1-L120](file://rust/crates/server/src/auth/session.rs#L1-L120)
- [kernel.rs:1-L120](file://rust/crates/server/src/permissions/kernel.rs#L1-L120)
- [record_merge.rs:1-L40](file://rust/crates/front-app/src/record_merge.rs#L1-L40)
- [records.rs:1-L250](file://rust/crates/front-app/src/records.rs#L1-L250)

**Section sources**
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [workspace_lifecycle.rs:1-L20](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1-L20)

## Performance Considerations
- **Single-use impersonation login tokens**: Consuming the JWT ID exactly once through Redis prevents replay attacks at scale, but clients must not reuse a login token.
- **Schema creation during activation**: Activation combines multiple SQL statements, a schema creation call, role insertions, and optional standard-object seeding. It should be treated as an administrative operation rather than a high-frequency endpoint.
- **Metadata cache invalidation**: After successful activation, workspace metadata maps are invalidated and access groups rebuilt, so concurrent requests depending on cached metadata may see transient inconsistency until stabilization completes.
- **Stale lock window**: Five-minute stale locks allow crash recovery but may delay rapid re-tries. Administrators should avoid hammering the activation endpoint during provisioning.
- **Subdomain candidate validation**: Each candidate subdomain triggers a database uniqueness query. Large numbers of collisions degrade performance; keeping manual subdomain choices predictable reduces contention.
- **Cookie vs token flows**: Bearer and cookie flows share session resolution, but explicit checks prevent using raw session tokens as bearer headers. Keep these boundaries intact to avoid unnecessary token decoding paths.
- **Record merge permission batching**: Fetching per-record permissions in bulk avoids N+1 GraphQL round trips for the selected records. Generational signals ensure stale results from canceled selections are ignored.
- **Nine-record merge cap**: The limit reduces downstream mutation complexity and preview rendering costs, making bulk merges usable while avoiding oversized conflict surfaces.
- **Preview vs commit separation**: Running merge preview as a dry run lets clients validate conflicts before committing expensive write mutations.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Expected Error Behavior | Remediation |
|---|---|---|---|
| Creating a second workspace with the same subdomain returns 400 | Subdomain uniqueness validation in creation path | `SUBDOMAIN_ALREADY_TAKEN` | Choose a different subdomain or rely on auto-generation |
| Reserved subdomains are rejected | Fixed reserved list prevents naming conflicts | `SUBDOMAIN_NOT_VALID` | Avoid reserved terms like `admin`, `api`, `signin`, or other listed names |
| Missing workspace display name | Creator guard requires a trimmed nonempty name | Invalid input error | Provide a workspace display name |
| Unauthenticated workspace creation returns 401 | Principal guard requires an access or workspace-agnostic token | Unauthenticated | Authenticate as a user before creating workspaces |
| Activation repeatedly says workspace is already being created | Another request holds an `ONGOING_CREATION` status within the staleness window | Internal error about workspace creation | Wait beyond five minutes or investigate long-running activations |
| Cannot activate because user is not in workspace | `userWorkspace` row is missing or deleted | `USER_WORKSPACE_NOT_FOUND` | Invite or join the target workspace first |
| Impersonation is denied through API keys | API-key principal is explicitly blocked | Forbidden message about API-key impersonation | Use an interactive session or a legitimate workspace access token |
| Server-level impersonation requires two factors in production | Environment check blocks unverified server-level impersonation | Configuration-specific 2FA provision or verification messages | Enable and verify two-factor methods |
| Stop impersonation says not currently impersonating | Caller lacks impersonation claims in token or cookie context | Forbidden message about not impersonating | Start impersonation first or ensure impersonation cookies are present |
| Stop impersonation returns 500 for missing impersonator | Stored claim references a `userWorkspace` row that no longer exists | `USER_WORKSPACE_NOT_FOUND` | Re-authenticate and restart the impersonation session |
| Merge dialog rejects selection count | Fewer than two or more than nine unique records were selected | Client-side validation message | Select between two and nine records |
| Merge option is hidden despite object permissions | Selected records lack required `canUpdate`/`canDelete` permissions | UI disables continuation or hides merge | Request elevated permissions or choose compatible records |
| Merge preview fails | Backend rejects dry-run merge document | Preview error shown; user can edit settings | Adjust conflict-priority record or remove incompatible selections |
| Merge commit retries keep failing | Transactional merge mutation fails | Confirmation stage remains active with retry | Inspect backend error and retry carefully; do not spam submissions |
| After successful merge, wrong page shows | Survivor routing or record-metadata generation is inconsistent | Navigation may render index instead of detail | Refresh workspace metadata and confirm survivor record exists |

**Section sources**
- [workspace_lifecycle.rs:720-900](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L720-L900)
- [workspace_lifecycle.rs:1060-1420](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1060-L1420)
- [workspace_lifecycle.rs:1420-L1809](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1420-L1809)
- [workspace-lifecycle.inc.sh:1-L145](file://rust/tools/e2e/workspace-lifecycle.inc.sh#L1-L145)
- [record_merge.rs:62-L105](file://rust/crates/front-app/src/record_merge.rs#L62-L105)
- [record_merge.rs:148-L336](file://rust/crates/front-app/src/record_merge.rs#L148-L336)

## Best Practices for Workspace Administration

1. **Keep workspace naming consistent**: Prefer readable manually chosen subdomains for important tenants, and reserve random auto-generated names for automated provisioning.
2. **Avoid reserved subdomains**: Do not use platform-wide reserved names such as admin, www, api, billing, signin, or similar keywords.
3. **Activate workspaces deliberately**: Treat `/auth/workspace/activate` as an administrative step. Ensure the activating user has membership and sufficient privileges.
4. **Protect server-level impersonation**: Only expose server-level impersonation in controlled environments and keep two-factor provisioning and verification enabled in production.
5. **Never permit API-key impersonation**: Treat API keys as machine identities and do not grant them the ability to assume interactive user contexts.
6. **Use impersonation judiciously**: Record and audit impersonation events outside the reviewed source where possible; reset impersonation sessions promptly after support or investigation work.
7. **Handle stale activation safely**: If automated provisioning fails, wait past the five-minute stale window before retrying, or introduce external coordination to prevent parallel activation attempts.
8. **Validate permission flags**: Use workspace-level permission flags such as `IMPERSONATE` and role capability flags rather than relying only on label equality for security decisions.
9. **Keep schema isolation intact**: Do not rely on global search-path behavior for accessing tenant data. Use explicit workspace-scoped roles, relationships, and application boundaries.
10. **Constrain record merges to compatible records**: Only merge records that share compatible structures, grant update and delete permissions, and satisfy the object-level merge gate.
11. **Pick priority records intentionally**: The priority record determines which values win conflicts; administrators should review the merge preview before confirming.
12. **Limit merge scope**: Stay within the nine-record limit and prefer smaller, deliberate merges over large batches.
13. **Monitor merge failures**: Treat failed preview and failed commit differently; retry after fixing the underlying permission or configuration issue rather than blindly repeating the mutation.

[No sources needed since this section provides general guidance]

## Conclusion
Nudge’s workspace lifecycle combines a small set of carefully constrained endpoints with strong multi-tenant isolation. Workspaces are created as pending resources and activated into fully isolated schemas with seeded roles and application metadata. Impersonation introduces a separate authentication context with explicit authorization gates, environment-sensitive two-factor enforcement, token expiration limits, and session cookie handling that supports safe administrator workflows.

At the front end, record merging extends the workspace records experience with structured selection, duplicate normalization, per-record permission checks, preview-driven conflict resolution, explicit confirmation, retry recovery, and survivor routing. Together, these mechanisms give administrators and eligible users a controlled pathway for workspace setup, identity escalation, and complex record consolidation without compromising workspace boundaries or permission policies.

Operational correctness depends on respecting principal guards, avoiding reserved subdomains, honoring the staleness window during activation, treating impersonation as a privileged administrative operation, and applying merge gates consistently at both the object and record level. The end-to-end tests provide a practical reference contract for expected status codes, error envelopes, and cookie behavior across creation, activation, impersonation, and session restoration.

[No sources needed since this section summarizes without analyzing specific files]