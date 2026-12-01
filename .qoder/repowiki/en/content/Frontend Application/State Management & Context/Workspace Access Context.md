# Workspace Access Context

<cite>
**Referenced Files in This Document**
- [access_context.rs](file://rust/crates/front-core/src/access_context.rs)
- [lib.rs](file://rust/crates/front-core/src/lib.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [auth.rs](file://rust/crates/front-app/src/auth.rs)
- [client.rs](file://rust/crates/front-core/src/client.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
- [context.rs](file://rust/crates/server/src/permissions/context.rs)
- [mod.rs](file://rust/crates/server/src/permissions/mod.rs)
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Permission Evaluation Logic](#permission-evaluation-logic)
7. [Workspace Switching and Permission Scope](#workspace-switching-and-permission-scope)
8. [Performance Considerations](#performance-considerations)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
This document explains the WorkspaceAccess permission-scoped access control system used by the frontend. It covers how permission state is created and consumed, how current workspace identity connects to a user’s permissions, how role-based feature gates are expressed and evaluated, and how the UI decides which features and operations to show or execute.

The system has two cooperating layers:

- Frontend context layer: provides reactive permission and client configuration data for UI rendering and lightweight client-side decisions.
- Server permission layer: resolves principal roles, evaluates record-level and operation permissions, and exposes a bounded in-process cache that can be invalidated when workspace state changes.

## Project Structure
The relevant code spans two crates:

- `front-core`: core runtime helpers such as permission flags, permission context, command menu context, and GraphQL transport.
- `front-app`: the application bootstrap, workspace-scoped global access signal, authentication flow, and workspace metadata loading.
- `server`: backend permission context resolution and a bounded LRU permission cache with per-workspace invalidation.

```mermaid
graph TB
  subgraph "Frontend"
    App["Application bootstrap<br/>WorkspaceAccess, AuthState"]
    Auth["Authentication flow<br/>token, workspaceId, user"]
    Records["WorkspaceMetadata loader<br/>objects, views, command menu items"]
    CoreClient["GraphQL client<br/>endpoint routing, errors"]
    AccessCtx["PermissionContext<br/>flags, settings rules"]
  end

  subgraph "Server"
    PermCache["PermissionCache<br/>LRU + versioned workspace keys"]
    PermCtx["PermissionsContext<br/>principal, roles, workspace"]
    WorkspaceLife["Workspace lifecycle<br/>session, scope constants"]
  end

  App --> Auth
  App --> Records
  Records --> CoreClient
  Auth --> App
  App --> AccessCtx
  App -.-> PermCache
  PermCache -.-> PermCtx
  WorkspaceLife -.-> PermCache
```

**Diagram sources**
- [app.rs:25-106](file://rust/crates/front-app/src/app.rs#L25-L106)
- [records.rs:24-168](file://rust/crates/front-app/src/records.rs#L24-L168)
- [client.rs:1-120](file://rust/crates/front-core/src/client.rs#L1-L120)
- [access_context.rs:20-170](file://rust/crates/front-core/src/access_context.rs#L20-L170)
- [mod.rs:13-124](file://rust/crates/server/src/permissions/mod.rs#L13-L124)
- [context.rs:12-188](file://rust/crates/server/src/permissions/context.rs#L12-L188)
- [workspace_lifecycle.rs:28-41](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L28-L41)

**Section sources**
- [lib.rs:1-16](file://rust/crates/front-core/src/lib.rs#L1-L16)
- [app.rs:25-106](file://rust/crates/front-app/src/app.rs#L25-L106)

## Core Components

### WorkspaceAccess
`WorkspaceAccess` is the root reactive workspace-scoped container. It holds:

- `permissions`: an `RwSignal<PermissionContext>` containing the effective feature flags for the current user in the current workspace.
- `config`: an `RwSignal<ClientConfig>` carrying client feature toggles loaded from the server configuration.

It is created at application bootstrap and provided through Leptos context, so child components consume it reactively without explicit prop drilling.

| Field | Type | Meaning |
|---|---|---|
| `permissions` | Reactive permission context | Effective flags derived from the current user’s workspace profile. |
| `config` | Reactive client configuration | Client feature flags and public configuration values. |

**Section sources**
- [app.rs:36-70](file://rust/crates/front-app/src/app.rs#L36-L70)

### PermissionContext and PermissionFlag
`PermissionContext` stores a set of granted `PermissionFlag` values. It supports:

- Parsing flags from JSON arrays.
- Reading flags directly from the current user’s workspace payload.
- Producing a complete flag-to-boolean map for serialization or template consumption.
- Efficient membership checking through a sorted key set.

`PermissionFlag` enumerates every UI/administrative capability exposed to the frontend. The full list contains around twenty-seven flags spanning administrative areas like workspace, members, roles, data model, security, workflows, billing, AI settings, views, file upload/download, CSV import/export, application integration, and profiles.

The flag list intentionally tolerates unknown future values in incoming JSON so older clients can coexist with newer servers.

| Capability area | Example flags |
|---|---|
| Workspace administration | `WORKSPACE`, `WORKSPACE_MEMBERS`, `ROLES`, `DATA_MODEL`, `SECURITY` |
| Feature access | `WORKFLOWS`, `APPLICATIONS`, `MARKETPLACE_APPS`, `BILLING`, `AI`, `AI_SETTINGS` |
| Views and records | `VIEWS`, `UPLOAD_FILE`, `DOWNLOAD_FILE`, `IMPORT_CSV`, `EXPORT_CSV` |
| Integrations | `CONNECTED_ACCOUNTS`, `HTTP_REQUEST_TOOL`, `SEND_EMAIL_TOOL`, `CREATE_CALENDAR_EVENT_TOOL`, `CODE_INTERPRETER_TOOL` |
| Identity and impersonation | `IMPERSONATE`, `SSO_BYPASS` |
| User-facing capabilities | `PROFILE_INFORMATION`, `READ_PRIVATE_CHANNELS` |

**Section sources**
- [access_context.rs:12-120](file://rust/crates/front-core/src/access_context.rs#L12-L120)
- [access_context.rs:233-290](file://rust/crates/front-core/src/access_context.rs#L233-L290)

### Settings Access Rules
Each `SettingsSection` maps to a stable route, label, and optional required permission:

| Section | Route | Required permission | Notes |
|---|---|---:|---|
| Profile | `/settings/profile` | `PROFILE_INFORMATION` | Profile and personal preferences. |
| Experience | `/settings/experience` | None | Always available; no permission gate. |
| Data model | `/settings/objects` | `DATA_MODEL` | Object, field, and schema configuration. |
| Members | `/settings/members` | `WORKSPACE_MEMBERS` | Member management. |
| Roles | `/settings/roles` | `ROLES` | Role and group configuration. |
| API keys | `/settings/api-keys` | `API_KEYS_AND_WEBHOOKS` | API keys and webhooks. |
| General | `/settings/general` | `WORKSPACE` | Workspace-wide settings. |

A rule may additionally require a client feature to be enabled via `ClientConfig`. This allows an admin permission to still be hidden behind a product feature flag.

**Section sources**
- [access_context.rs:122-232](file://rust/crates/front-core/src/access_context.rs#L122-L232)

### Command Menu Context
`CommandMenuContext` captures navigation and selection state for dynamic command menus, including page type, current object metadata identifier, core object name, selected record identifiers, page layout id, and whether the UI is inside a side panel. This enables command menu entries to hide themselves according to the page location and selection state.

**Section sources**
- [access_context.rs:240-320](file://rust/crates/front-core/src/access_context.rs#L240-L320)
- [records.rs:18-43](file://rust/crates/front-app/src/records.rs#L18-L43)

### AuthState
`AuthState` tracks authentication across the app:

- Stored token.
- Current workspace identifier.
- Full current-user payload, which includes the permission flag source.
- Persistence helpers for browser storage.

The sign-out routine clears all three fields and removes persisted tokens and workspace id.

| State | Purpose |
|---|---|
| `token` | Authentication bearer token. |
| `workspace_id` | Current active workspace identifier. |
| `user` | Source of `currentUserWorkspace.permissionFlags` used to build `PermissionContext`. |
| Storage helpers | Browser local storage wrapper for tokens and workspace id. |

**Section sources**
- [app.rs:72-106](file://rust/crates/front-app/src/app.rs#L72-L106)
- [app.rs:108-169](file://rust/crates/front-app/src/app.rs#L108-L169)

## Architecture Overview

```mermaid
sequenceDiagram
  participant Page as "App Page"
  participant Access as "WorkspaceAccess"
  participant Auth as "AuthState"
  participant Store as "LocalStorage"
  participant Core as "GraphQL Client"

  Page->>Access: Read permissions
  Access-->>Page: Reactive flags for current workspace
  Note over Access,Store: Permissions are not fetched directly here
  Note over Page,Auth: Pages use workspace metadata and user state separately

  Auth->>Auth: sign_in/sign_up call
  Auth->>Core: Authenticate and fetch current user
  Core-->>Auth: Session token and user payload
  Auth->>Store: Persist token and workspaceId
  Auth->>Auth: Update workspace_id and user signals
  Access-->>Page: Permissions react because config/user may change
```

The current implementation stores the authentication result into `AuthState`, while `PermissionContext` derives its flags from the `currentUserWorkspace.permissionFlags` property on the user payload. Application bootstrap also sets a default permission context and invalidates metadata when the token disappears. In this snapshot, the workspace switch itself does not perform an explicit permission reload step from `AuthState.workspace_id`; instead, permission visibility reacts to configuration and user state changes.

**Diagram sources**
- [app.rs:25-106](file://rust/crates/front-app/src/app.rs#L25-L106)
- [auth.rs:40-118](file://rust/crates/front-app/src/auth.rs#L40-L118)
- [client.rs:76-120](file://rust/crates/front-core/src/client.rs#L76-L120)

## Detailed Component Analysis

### Workspace Metadata and Command Menu Loading
Workspace metadata is encapsulated in `WorkspaceMetadata`. On load, it:

- De-duplicates concurrent requests by `loaded_token` and `loading_token`.
- Times out after repeated waits if another request takes too long.
- Publishes a single result under the matching generation marker.
- Tracks error state for the current token.
- Exposes `invalidate()` to clear cached objects, views, filters, sorts, and command menu item queries.

Command menu items are requested independently with their own query string. This query retrieves labels, availability conditions, payloads, page layout associations, and system effect markers.

| Responsibility | Implementation detail |
|---|---|
| Concurrent load handling | Generation counter and separate loading/error states. |
| Cache busting | Callers set token; invalidation clears stored token and data. |
| Command menu loading | Separate async loader uses bearer-token metadata endpoint. |
| Record loading | Uses shared GraphQL transport and query builder. |

**Section sources**
- [records.rs:46-168](file://rust/crates/front-app/src/records.rs#L46-L168)
- [records.rs:170-210](file://rust/crates/front-app/src/records.rs#L170-L210)

### Application Bootstrap and Permission Initialization
At startup, `App` creates:

- `AuthState` from persisted storage.
- Theme context.
- Workspace metadata cache.
- `WorkspaceAccess`, providing permissions and client configuration.
- A boolean context used elsewhere in routing/layout logic.

Bootstrap then:

1. Spawns initialization of the client configuration.
2. Sets up effects that invalidate metadata and reset permissions when there is no token.
3. Renders routes using `WorkspaceLayout`.

The unauthenticated-state behavior resets permission context to empty and clears workspace metadata. This prevents stale scoped UI from persisting after sign-out.

**Section sources**
- [app.rs:184-242](file://rust/crates/front-app/src/app.rs#L184-L242)

### Backend Permission Context
On the server, `PermissionsContext` models the authenticated principal and workspace:

| Field | Meaning |
|---|---|
| `workspace_id` | Target workspace scope. |
| `principal_kind` | Workspace member, API key, agent, application, or system. |
| `user_id` | End-user identifier. |
| `user_workspace_id` | User’s membership row within the target workspace. |
| `workspace_member_id` | Direct member association when present. |
| `api_key_id` | When authenticating via API key. |
| `agent_id` | When authenticating as an agent. |
| `main_role_ids` | Normal roles for members and API keys. |
| `limiting_role_ids` | Restrictive roles for agents. |
| `is_system` | Bypass flag for system principals. |

Role resolution queries the database using the principal’s workspace membership or associated identity and distinguishes between main roles and limiting roles. Agent principals populate the limiting collection rather than main roles. System principals short-circuit role loading.

**Section sources**
- [context.rs:12-188](file://rust/crates/server/src/permissions/context.rs#L12-L188)

### Backend Permission Cache
The server maintains an in-memory bounded LRU cache:

- Keys combine workspace UUID and a monotonically increasing version number.
- Reads refresh last-used ordering.
- Writes evict old entries when capacity is exceeded.
- Invalidating one workspace increments its version and removes cached entries.

```mermaid
flowchart TD
  Start(["Operation starts"]) --> CheckKey["Check cache for workspace<br/>and version"]
  CheckKey --> Hit{"Hit?"}
  Hit -->|Yes| ReturnCached["Return cached permission set"]
  Hit -->|No| LoadRoles["Resolve principal roles"]
  LoadRoles --> ComputePermissions["Compute workspace permission set"]
  ComputePermissions --> Insert["Insert with workspace and version"]
  Insert --> Evict["Evict oldest entry if over capacity"]
  Evict --> ReturnComputed["Return computed permission set"]
  ReturnCached --> End(["Operation ends"])
  ReturnComputed --> End
```

**Diagram sources**
- [mod.rs:13-124](file://rust/crates/server/src/permissions/mod.rs#L13-L124)

**Section sources**
- [mod.rs:13-124](file://rust/crates/server/src/permissions/mod.rs#L13-L124)

## Permission Evaluation Logic

### Frontend Flag Lookup
To check a permission before enabling UI:

1. Obtain `PermissionContext` from workspace-scoped context or related services.
2. Use the flag enum for a type-safe lookup rather than raw strings.
3. Prefer composite checks only after confirming the primary permission.
4. Combine with client configuration when a feature flag guards a setting.

Example patterns:

- Checking file upload support before showing an upload button.
- Checking `DATA_MODEL` before exposing schema configuration.
- Checking `WORKSPACE_MEMBERS` before exposing membership settings.
- Using `flag_map()` when a component consumes all flags declaratively.

Complexity-wise, membership checking is logarithmic relative to the number of distinct flags because `PermissionContext` uses a sorted set. Creating a full flag map is linear in the number of declared permission flags and is useful when serializing UI configuration or testing.

**Section sources**
- [access_context.rs:20-120](file://rust/crates/front-core/src/access_context.rs#L20-L120)
- [access_context.rs:233-290](file://rust/crates/front-core/src/access_context.rs#L233-L290)

### Composite Rule Evaluation
`SettingsAccessRule.allows` combines:

1. The current `PermissionContext` owning the required permission.
2. An optional client feature flag check against `ClientConfig`.

This separation allows permissions and product features to evolve independently.

```mermaid
flowchart TD
  Start(["Evaluate settings access"]) --> HasPerm{"Has required permission?"}
  HasPerm -->|No| Denied["Denied by permission"]
  HasPerm -->|Yes| HasFeature{"Optional feature enabled?"}
  HasFeature -->|No feature required| Allowed["Allowed"]
  HasFeature -->|Feature required| FeatureEnabled{"Feature enabled?"}
  FeatureEnabled -->|Yes| Allowed
  FeatureEnabled -->|No| DeniedByFeature["Denied by feature flag"]
```

**Diagram sources**
- [access_context.rs:188-232](file://rust/crates/front-core/src/access_context.rs#L188-L232)

**Section sources**
- [access_context.rs:122-232](file://rust/crates/front-core/src/access_context.rs#L122-L232)

### Backend Permission Resolution
The backend constructs a `PermissionsContext` from authentication data, determines the principal kind, validates workspace membership where necessary, and loads roles from the data store. For agents, roles are treated as restrictive; for other principals, roles are normal.

```mermaid
sequenceDiagram
  participant Request as "Incoming request"
  participant AuthCtx as "AuthContext"
  participant PermCtx as "PermissionsContext"
  participant DB as "Workspace database"

  Request->>PermCtx: Construct from authentication context
  PermCtx->>DB: Resolve membership if needed
  DB-->>PermCtx: Workspace member identifier
  PermCtx->>DB: Load roles by principal and workspace
  DB-->>PermCtx: Principal role identifiers
  PermCtx-->>Request: Context with resolved roles
```

**Diagram sources**
- [context.rs:12-188](file://rust/crates/server/src/permissions/context.rs#L12-L188)

**Section sources**
- [context.rs:12-188](file://rust/crates/server/src/permissions/context.rs#L12-L188)

## Workspace Switching and Permission Scope

### Current Frontend Behavior
In the analyzed code path:

- `AuthState` tracks the active workspace ID after successful authentication.
- Sign-in persists both token and workspace ID.
- Unauthenticated state resets permissions to the default empty context.
- Workspace metadata is invalidated when there is no token.

The current repository snapshot does not show an explicit effect in `auth.rs` or `app.rs` that re-computes `PermissionContext` based solely on the updated `workspace_id`. Instead, `PermissionContext::from_current_user` expects a user payload containing `currentUserWorkspace.permissionFlags`. The practical implication is:

- Permission visibility depends on the most recently loaded user payload and/or client configuration signals.
- If workspace switching does not refresh the current user payload, existing permission flags may remain from the previous session until a refresh occurs.
- Routing and workspace-scoped resources should be gated by both auth state and workspace presence.

### Recommended Safe Pattern
To make permission scope coherent with the active workspace:

1. After changing `workspace_id`, mark permission context as needing refresh.
2. Refetch the current user or permission flags from the server.
3. Invalidate workspace metadata and command menu items.
4. Reset any cached permissions-bound selections or views.
5. Re-evaluate routes and feature visibility reactively.

This preserves the principle that frontend UI must reflect the active workspace’s actual permissions.

**Section sources**
- [app.rs:25-106](file://rust/crates/front-app/src/app.rs#L25-L106)
- [auth.rs:78-118](file://rust/crates/front-app/src/auth.rs#L78-L118)
- [records.rs:46-168](file://rust/crates/front-app/src/records.rs#L46-L168)
- [access_context.rs:20-80](file://rust/crates/front-core/src/access_context.rs#L20-L80)

### Backend Invalidation Scope
On the server side, invalidation is explicit: `invalidate_workspace(workspace_id)` removes cached entries and bumps that workspace’s version. Consumer logic should use the latest version as part of its cache key.

```mermaid
stateDiagram-v2
  [*] --> Active
  Active --> Valid : "Cache hit"
  Active --> Miss : "Version mismatch or missing"
  Miss --> Resolved : "Load and compute permissions"
  Resolved --> Cached : "Insert with new version"
  Cached --> Active : "Use cached value"
  Valid --> Active : "Use cached value"
  Active --> Invalidate : "Workspace mutation event"
  Invalidate --> Active : "Version bumped, old entries removed"
```

**Diagram sources**
- [mod.rs:25-104](file://rust/crates/server/src/permissions/mod.rs#L25-L104)

**Section sources**
- [mod.rs:13-124](file://rust/crates/server/src/permissions/mod.rs#L13-L124)

## Performance Considerations

### Frontend
- `PermissionContext` checks are O(log n) due to the sorted flag set, where n is the number of distinct `PermissionFlag` types. The count is small and stable, so the practical cost is negligible.
- Building a full flag map is O(m), where m is the total number of declared permission flags; avoid recomputing it on every render unless you need all flags.
- `WorkspaceAccess` uses reactive signals. Child components read permissions efficiently through reactive dependencies without additional computation.
- Workspace metadata loading is cooperative: concurrent loads share a single request through generation and token tracking.
- Command menu items are fetched separately; consider batching or caching those results when frequently accessed pages update often.

### Backend
- `PermissionCache` uses a fixed-size LRU queue plus a HashMap for lookup. Capacity is bounded to 256 entries.
- Cache access acquires a mutex lock, so high-concurrency workloads should avoid holding locks longer than necessary.
- Version bumping is atomic and monotonic per workspace.
- Eviction is linear with respect to the LRU tail cleanup when inserting beyond capacity.
- Agents receive restrictive roles through a separate role collection, enabling denial-first evaluation strategies in downstream consumers.

### Memory Management Tips
- Keep `PermissionContext` small; it holds only flags and does not store raw server responses.
- Avoid holding large serialized JSON payloads in long-lived contexts unnecessarily.
- Use immutable snapshots of permission-derived UI configurations where possible.
- Clear workspace-scoped caches after sign-out or workspace invalidation to prevent memory leaks across sessions.

[No sources needed since this section provides general guidance derived from referenced files but does not analyze new specific lines]

## Troubleshooting Guide

### Symptom: Administrative UI Items Are Missing
**Likely causes:**
- The current user lacks the required permission flag.
- The corresponding client feature flag is disabled.
- The settings page uses an access rule whose permission does not match the current user.

**Checks:**
- Verify the flag used by the settings section or feature matches the intended `PermissionFlag`.
- Confirm `PermissionContext::allows` returns true for the expected flag.
- Check `ClientConfig.feature_enabled` when the rule adds a required feature.
- Review tests demonstrating expected access rules for settings sections.

**Section sources**
- [access_context.rs:122-232](file://rust/crates/front-core/src/access_context.rs#L122-L232)
- [access_context.rs:300-360](file://rust/crates/front-core/src/access_context.rs#L300-L360)

### Symptom: Command Menu Entries Appear Incorrectly
**Likely causes:**
- `CommandMenuContext.page_type` does not match the expected index, record, standalone, or settings page.
- Selection state is absent for commands requiring selected records.
- The current object metadata ID or core object name does not match availability constraints.

**Checks:**
- Inspect `CommandMenuContext.includes` conditions.
- Ensure commands requiring record context are only shown on index or record pages.
- Confirm selection arrays are non-empty when record-selection availability is used.
- Match `availability_object_metadata_id` and `availability_core_object_name` with current view context.

**Section sources**
- [access_context.rs:240-320](file://rust/crates/front-core/src/access_context.rs#L240-L320)
- [records.rs:18-43](file://rust/crates/front-app/src/records.rs#L18-L43)

### Symptom: Permissions Do Not Refresh After Workspace Change
**Observation:**
- The active workspace identifier updates in `AuthState`.
- Permission context is built from the current user’s workspace payload.
- No explicit dependency from `workspace_id` to `PermissionContext` was found in the analyzed paths.

**Recommended action:**
- Refresh the current user or permission-scoped configuration after switching workspaces.
- Clear workspace metadata through `WorkspaceMetadata.invalidate`.
- Ensure components derive their visibility from the refreshed permission context rather than stale closures.

**Section sources**
- [app.rs:72-106](file://rust/crates/front-app/src/app.rs#L72-L106)
- [auth.rs:78-118](file://rust/crates/front-app/src/auth.rs#L78-L118)
- [records.rs:46-168](file://rust/crates/front-app/src/records.rs#L46-L168)
- [access_context.rs:20-80](file://rust/crates/front-core/src/access_context.rs#L20-L80)

### Symptom: Backend Requests Fail Due to Missing or Stale Permissions
**Likely causes:**
- The workspace version in the caller differs from the current cache version.
- The principal did not resolve to a valid workspace member.
- Role query failed during context construction.

**Checks:**
- Inspect `PermissionsContext.from_auth_context` and the resulting role collections.
- Validate workspace membership resolution when the principal is a workspace member.
- Verify cache invalidation was triggered for the affected workspace.
- Inspect cache get/insert behavior and eviction boundaries.

**Section sources**
- [context.rs:43-188](file://rust/crates/server/src/permissions/context.rs#L43-L188)
- [mod.rs:25-104](file://rust/crates/server/src/permissions/mod.rs#L25-L104)

### Symptom: Permission Denial Messages Reference Admin Restrictions
**Context:**
- The workspace lifecycle module defines message constants related to impersonation, two-factor requirements, and privilege escalation.

**Checks:**
- Determine whether the operation involves impersonation.
- Confirm two-factor setup when required.
- Verify the requesting principal has administrative privileges appropriate to the target.

**Section sources**
- [workspace_lifecycle.rs:28-41](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L28-L41)

## Conclusion
The WorkspaceAccess system separates concerns cleanly:

- Frontend `WorkspaceAccess` supplies reactive permission flags and client configuration for efficient UI decisions.
- `PermissionContext` provides safe, testable flag semantics with robust tolerance for unknown flags.
- `SettingsAccessRule` composes permissions with product feature flags.
- `CommandMenuContext` enables dynamic navigation and action visibility tied to page and selection state.
- Backend `PermissionsContext` resolves principals, memberships, and roles.
- Backend `PermissionCache` bounds memory usage, accelerates repeated evaluations, and supports workspace-scoped invalidation.

For production-grade workspace switching, ensure the active workspace change triggers a permission-refresh step whenever permissions depend on the current workspace identity. Pair that with workspace metadata invalidation so command menus, objects, views, and permissions all stay consistent with the newly selected workspace.