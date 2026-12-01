# Permission Context Management

<cite>
**Referenced Files in This Document**
- [AuthContext definition](file://rust/crates/server/src/auth/middleware.rs)
- [Session storage and impersonation](file://rust/crates/server/src/auth/session.rs)
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)
- [Permission system module entry point](file://rust/crates/server/src/permissions/mod.rs)
- [Workspace permission model](file://rust/crates/server/src/permissions/model.rs)
- [Permission cache](file://rust/crates/server/src/permissions/mod.rs)
- [Permission flag evaluation and auth helpers](file://rust/crates/server/src/permissions/settings.rs)
- [Permission loader and caching](file://rust/crates/server/src/permissions/loader.rs)
- [Record permission computation kernel](file://rust/crates/server/src/permissions/kernel.rs)
- [Field and object restriction processor](file://rust/crates/server/src/permissions/restrict.rs)
- [Operation validators](file://rust/crates/server/src/permissions/validate.rs)
- [Permission error taxonomy](file://rust/crates/server/src/permissions/error.rs)
- [Query runner permission validation](file://rust/crates/server/src/query/runner/permissions.rs)
- [Query runner schema propagation](file://rust/crates/server/src/query/runner/base.rs)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Request-Scope Permission Architecture](#request-scope-permission-architecture)
3. [Authentication and Authorization Context Capture](#authentication-and-authorization-context-capture)
4. [PermissionsContext: Principal Identity, Workspace, and Role Capture](#permissionscontext-principal-identity-workspace-and-role-capture)
5. [Permission Computation Pipeline](#permission-computation-pipeline)
6. [Downstream Propagation Through Query Execution](#downstream-propagation-through-query-execution)
7. [Security Boundaries, Isolation, and Concurrency](#security-boundaries-isolation-and-concurrency)
8. [Validation and Error Handling](#validation-and-error-handling)
9. [Testing Strategies for Permission Scenarios](#testing-strategies-for-permission-scenarios)
10. [Adding Custom Context Attributes and Request-Scoped Permissions](#adding-custom-context-attributes-and-request-scoped-permissions)
11. [Auditing and Compliance Reporting](#auditing-and-compliance-reporting)
12. [Troubleshooting Guide](#troubleshooting-guide)
13. [Conclusion](#conclusion)

## Introduction

Nudge’s permission context system converts authentication information into a structured, request-scoped authorization state that flows from the HTTP layer into metadata, query compilation, record access checks, and result shaping. The system separates **who made the request**, **which workspace they are acting inside**, **what principal type they are**, and **what roles are assigned to that principal** from the actual permission rule engine that computes readable objects, writable fields, row-level constraints, and feature flags.

At a high level:

- **`AuthContext`** is produced by authentication middleware from either an `Authorization` bearer token or a server-managed session cookie. It captures identity tokens, workspace identifiers, agent identifiers, API key identifiers, and impersonation markers.
- **`PermissionsContext`** is derived from `AuthContext`. It resolves the effective principal kind (workspace member, API key, agent, application, or system), resolves the user’s membership in the requested workspace, and loads the principal’s roles from the database.
- **Role-based permission sets** are loaded separately per workspace and cached by version. They describe which roles can read, write, soft-delete, destroy records, restrict fields, define row-level permissions, and enable feature flags.
- **`RoleRecordsPermissions`** is the downstream artifact consumed by the query runner and handlers. It tells callers whether all records are accessible, some records are criteria-limited, and which fields are unreadable or uneditable.
- **The query runner** uses these permissions to validate reads, writes, filters, sort expressions, and returning fields.

This design keeps cross-cutting security concerns—principal resolution, workspace isolation, role assignment, field masks, and feature gates—close to the data layer where they are most actionable, while leaving presentation-layer details such as user-facing workspace permission summaries in higher-level settings helpers.

## Request-Scope Permission Architecture

The permission flow is layered:

```mermaid
flowchart TD
    A["HTTP Request"] --> B["Auth middleware parses token or session"]
    B --> C["AuthContext created with identity<br/>and workspace identifiers"]
    C --> D["PermissionsContext::load builds principal<br/>and loads roles from database"]
    D --> E["Load workspace PermissionSet from database<br/>and apply permission cache"]
    E --> F["Compute RoleRecordsPermissions from roles<br/>and flat metadata maps"]
    F --> G["Build RunnerSchema with record permissions"]
    G --> H["Validate operation against RoleRecordsPermissions"]
    H --> I{"Access allowed?"}
    I -->|"Yes"| J["Execute query with row-level restrictions"]
    I -->|"No"| K["Return permission error"]
```

**Diagram sources**
- [AuthContext definition](file://rust/crates/server/src/auth/middleware.rs)
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)
- [Permission loader and caching](file://rust/crates/server/src/permissions/loader.rs)
- [Permission flag evaluation and auth helpers](file://rust/crates/server/src/permissions/settings.rs)
- [Query runner permission validation](file://rust/crates/server/src/query/runner/permissions.rs)
- [Query runner schema propagation](file://rust/crates/server/src/query/runner/base.rs)

There are two major output paths from the permission system:

1. **Operational permission checking:** Handlers and runners call validation functions to reject unauthorized requests early.
2. **Permission serialization:** Settings helpers return serialized permission flags, record permission summaries, and workspace metadata to clients so the frontend can decide what UI controls are available.

## Authentication and Authorization Context Capture

### Tokens and Sessions

Nudge supports multiple request origins:

- **Bearer JWT tokens**: Parsed from the `Authorization` header. The middleware rejects raw session-token strings passed through this header and instead requires proper JWT format.
- **Server session cookies**: Extracted from signed, secure cookies when no valid bearer token is present. Session lookup happens only if an authorization header is absent.
- **API key bearer tokens**: Treated as a distinct token type; after initial JWT parsing, the middleware calls explicit API-key validation logic.

For JWT payloads, the middleware extracts:

| Field | Purpose |
|---|---|
| `userId` or `sub` | Human user identifier |
| `workspaceId` | Workspace scope |
| `userWorkspaceId` | User’s membership handle inside that workspace |
| `workspaceMemberId` | Legacy or alternate workspace membership identifier |
| `agentId` | Background agent identity |
| `authProvider` | Authentication provider label |
| `isImpersonating` | Indicates an administrative impersonation session |

Sessions additionally carry impersonation-related identifiers so that audit and permission systems can distinguish between the acting user and the target user when needed.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Middleware as "Auth middleware"
    participant Jwt as "JWT service"
    participant Session as "Session store"
    participant ApiKey as "API key validator"

    Client->>Middleware: Request with Authorization or cookie
    alt Bearer token present
        Middleware->>Jwt: Verify token
        Jwt-->>Middleware: Decoded payload
        opt API key token type
            Middleware->>ApiKey: Validate API key
            ApiKey-->>Middleware: Validation result
        end
    else No valid bearer token
        Middleware->>Session: Resolve session cookie
        Session-->>Middleware: Session payload
    else Missing authorization
        Middleware-->>Client: Unauthenticated error
    end
    Middleware-->>Client: AuthContext available to handlers
```

**Diagram sources**
- [AuthContext definition](file://rust/crates/server/src/auth/middleware.rs)
- [Session storage and impersonation](file://rust/crates/server/src/auth/session.rs)

### Security Boundary: Session Tokens Must Not Appear in Authorization Headers

A notable boundary is that session tokens carrying the session prefix are explicitly rejected from the `Authorization` bearer flow. This prevents client-side token confusion between browser session cookies and bearer credentials.

**Section sources**
- [AuthContext definition](file://rust/crates/server/src/auth/middleware.rs)
- [Session storage and impersonation](file://rust/crates/server/src/auth/session.rs)

## PermissionsContext: Principal Identity, Workspace, and Role Capture

`PermissionsContext` is the canonical runtime representation used by the permission layer during authorization decisions. It contains:

- `workspace_id`: Optional workspace being accessed.
- `principal_kind`: Whether the request comes from a workspace member, API key, agent, application, or system.
- `user_id`, `user_workspace_id`, `workspace_member_id`: Per-user membership identity.
- `api_key_id`, `agent_id`, `application_id`: Non-human principals.
- `main_role_ids`: Normal principal roles.
- `limiting_role_ids`: Roles that act as limits rather than grants (currently applied to agents).
- `is_system`: Marks system-originated operations.

### Principal Kind Resolution

Principal kind follows this decision order:

```mermaid
flowchart TD
    Start["Start from AuthContext"] --> Type{"Token type?"}
    Type -->|API key| ApiKey["PrincipalKind = ApiKey"]
    Type -->|Agent present| Agent["PrincipalKind = Agent"]
    Type -->|Access or Playground| Member["PrincipalKind = WorkspaceMember"]
    Member --> ValidUser{"Has user ID and workspace member link?"}
    ApiKey --> ValidApiKey{"Has API key identity?"}
    Agent --> HasAgent{"Has agent ID?"}
    ValidUser --> Ok["Build PermissionsContext"]
    ValidApiKey --> Ok
    HasAgent --> Ok
    Member --> MissingMember["Resolve userWorkspaceId"]
    MissingMember --> Ok
```

**Diagram sources**
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)
- [AuthContext definition](file://rust/crates/server/src/auth/middleware.rs)

### Database Resolution Rules

If the principal is a workspace member, `PermissionsContext::load` verifies:

1. `workspace_id` exists on the context; otherwise it returns `NoAuthenticationContext`.
2. If `user_workspace_id` is missing, it looks up the core `userWorkspace` record for the given user and workspace.
3. If no such member record exists, it returns `UserWorkspaceNotFound`.
4. For members, API keys, and agents, it loads associated role IDs from `roleTarget`, excluding system side-effect assignments.
5. Agents receive their roles into `limiting_role_ids`; other principals receive them into `main_role_ids`.
6. Applications and system contexts short-circuit role loading because they are not evaluated through ordinary role targets.

The resulting `role_ids()` helper merges both main and limiting role sets into one ordered set, allowing downstream permission logic to consider every effective role when determining flags and access.

**Section sources**
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)

## Permission Computation Pipeline

### From Context to Role-Based Permissions

Permission computation begins when a handler calls one of the public helpers:

- `user_workspace_permissions_for_auth`
- `records_permissions_for_auth`
- `current_user_workspace_permissions_for_auth`

All three follow the same internal flow:

1. Require `auth.workspace_id`; otherwise return `None`.
2. Build `PermissionsContext` using `PermissionsContext::load`.
3. Load workspace metadata maps from the metadata service.
4. Convert maps into flat object and field lists.
5. Load `WorkspacePermissionSet` through the permission loader and cache.
6. Compute `RoleRecordsPermissions` from the workspace set and context.
7. Apply additional strategies, such as company access group preparation.

```mermaid
sequenceDiagram
    participant Handler as "Handler"
    participant Settings as "settings helper"
    participant Context as "PermissionsContext::load"
    participant Loader as "Permission loader"
    participant Cache as "PermissionCache"
    participant Kernel as "Permission kernel"

    Handler->>Settings: Call permission helper with AppState and AuthContext
    Settings->>Context: build principal and load roles
    Context-->>Settings: PermissionsContext
    Settings->>Loader: Load WorkspacePermissionSet for workspace
    Loader->>Cache: Check cache by workspace and version
    alt Cache hit
        Cache-->>Loader: Cached permission set
    else Cache miss
        Loader-->>Cache: Insert computed permission set
    end
    Settings->>Kernel: Compute RoleRecordsPermissions from context and sets
    Kernel-->>Handler: Serialized or typed permission result
```

**Diagram sources**
- [Permission flag evaluation and auth helpers](file://rust/crates/server/src/permissions/settings.rs)
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)
- [Permission loader and caching](file://rust/crates/server/src/permissions/loader.rs)
- [Permission cache](file://rust/crates/server/src/permissions/mod.rs)
- [Record permission computation kernel](file://rust/crates/server/src/permissions/kernel.rs)

### Workspace Permission Set and Caching

`WorkspacePermissionSet` contains:

- Role definitions converted from rows.
- Object-level permissions.
- Field-level permissions.
- Row-level permission rules, predicates, and predicate groups.
- Feature flags.
- Object ordering information.
- Company object identifier.
- Relation-hop configuration flags.

The permission cache is process-wide, bounded by LRU eviction, and keyed by `(workspace_id, version)`. Versions bump when a workspace’s permission set changes, invalidating prior cache entries. This allows consistent behavior within a process while still responding to permission reconfiguration without restarting the server.

```mermaid
classDiagram
    class PermissionCache {
        +new() PermissionCache
        +version(workspace_id) u64
        +get(key) Option~WorkspacePermissionSet~
        +insert(key, value) void
        +invalidate_workspace(workspace_id) void
    }

    class PermissionCacheState {
        +entries HashMap<(Uuid, u64), WorkspacePermissionSet>
        +lru VecDeque<(Uuid, u64)>
        +versions HashMap~Uuid, u64~
    }

    class WorkspacePermissionSet {
        +roles
        +permission_flags
        +object_ids
        +object_order
        +feature_flags
        +company_object_id
        +relation_hop_enabled() bool
        +role(role_id) Option~RoleRecordsPermissions~
        +flags(role_id) Option~HashSet~String~~
    }

    PermissionCache --> PermissionCacheState : "LRCU container"
    PermissionCache --> WorkspacePermissionSet : "caches"
```

**Diagram sources**
- [Permission cache](file://rust/crates/server/src/permissions/mod.rs)
- [Workspace permission model](file://rust/crates/server/src/permissions/model.rs)

### Role Records Permissions and Restrictions

The kernel computes per-object permissions from role definitions, field metadata, feature flags, application ownership, and disabled actions. Key behaviors include:

- Special handling for `workflowRun` and `workspaceMember` objects.
- Application-specific overrides based on `acting_application_id`.
- Mapping row-level permission rules to serializable `RowLevelRecordsPermissions`.
- Applying field masks for unreadable and uneditable fields.
- Computing whether an object is fully readable, criteria-readable, or denied.
- Setting `can_read_some_records`, which indicates row-level permission filtering may apply.

The restriction processor walks:

1. Explicit field permission definitions.
2. Object-level disabled actions.
3. Field-level disabled actions defined in object metadata.
4. Morph-field relationships so restrictions propagate across polymorphic types.

This produces the final unreadable and uneditable field sets attached to each object’s permission entry.

```mermaid
flowchart TD
    Start["Build RoleRecordsPermissions"] --> Roles["Collect object and row-level rules"]
    Roles --> Flags["Evaluate permission flags and features"]
    Flags --> Objects["Compute per-object record permissions"]
    Objects --> Disabled["Apply disabled object and field actions"]
    Disabled --> Morph["Expand morph restrictions"]
    Morph --> Masks["Attach unreadable/uneditable field masks"]
    Masks --> Result["Final RoleRecordsPermissions"]
```

**Diagram sources**
- [Record permission computation kernel](file://rust/crates/server/src/permissions/kernel.rs)
- [Field and object restriction processor](file://rust/crates/server/src/permissions/restrict.rs)

**Section sources**
- [Permission flag evaluation and auth helpers](file://rust/crates/server/src/permissions/settings.rs)
- [Permission loader and caching](file://rust/crates/server/src/permissions/loader.rs)
- [Permission cache](file://rust/crates/server/src/permissions/mod.rs)
- [Workspace permission model](file://rust/crates/server/src/permissions/model.rs)
- [Record permission computation kernel](file://rust/crates/server/src/permissions/kernel.rs)
- [Field and object restriction processor](file://rust/crates/server/src/permissions/restrict.rs)

## Downstream Propagation Through Query Execution

Handlers and GraphQL/REST entry points obtain `RoleRecordsPermissions` and pass them into the query runner schema. The runner schema stores:

- Object and field metadata.
- Index and shape information.
- Record permissions.
- Whether unreadable fields should be masked.
- Workspace member context values.

The runner then validates operations before executing them:

| Operation | What is validated |
|---|---|
| Read | Access source, selected columns, unreadable fields |
| Named read | Field names mapped to IDs and readability |
| Filter read | Filters do not reference unreadable fields |
| Order read | Ordering does not reference unreadable fields |
| Write | Object operation permission, updated fields, returned fields |

If unreadable fields are already masked by the runner, column-level validation is relaxed because the caller cannot see restricted fields anyway. Otherwise, explicit field permission errors are produced with field-name messages.

```mermaid
sequenceDiagram
    participant Entry as "GraphQL or REST entry"
    participant Settings as "Permission helper"
    participant Schema as "RunnerSchema"
    participant Validator as "Query permission validator"
    participant Runner as "Query executor"

    Entry->>Settings: records_permissions_for_auth(auth)
    Settings-->>Entry: RoleRecordsPermissions
    Entry->>Schema: build_with_permissions(permissions)
    Entry->>Validator: validate_read / validate_write(...)
    Validator->>Schema: records_permissions()
    Validator->>Validator: assert_operation_allowed()
    alt Field selection or update checked
        Validator->>Validator: validate_operation_is_permitted_or_throw()
    end
    Validator-->>Runner: Proceed or deny
```

**Diagram sources**
- [Permission flag evaluation and auth helpers](file://rust/crates/server/src/permissions/settings.rs)
- [Query runner schema propagation](file://rust/crates/server/src/query/runner/base.rs)
- [Query runner permission validation](file://rust/crates/server/src/query/runner/permissions.rs)
- [Operation validators](file://rust/crates/server/src/permissions/validate.rs)

### Why This Matters for Isolation

Context is not shared directly between requests. Instead, each request constructs its own `PermissionsContext`, fetches or caches the corresponding workspace permission set, builds its own `RoleRecordsPermissions`, and passes a clone into the runner. Rust’s ownership model ensures that concurrent requests do not mutate each other’s context unless shared immutable state is deliberately referenced—such as the global permission cache, which is read-only after insertion.

**Section sources**
- [Query runner schema propagation](file://rust/crates/server/src/query/runner/base.rs)
- [Query runner permission validation](file://rust/crates/server/src/query/runner/permissions.rs)

## Security Boundaries, Isolation, and Concurrency

### Principal Scope Separation

The distinction between `main_role_ids` and `limiting_role_ids` provides a structural security boundary:

- Most principals use `main_role_ids`.
- Agents use `limiting_role_ids`, which suggests a more conservative intent for role influence.
- System and application contexts do not require ordinary role resolution, reducing accidental exposure through role tables.

### Token vs Cookie Boundary

Bearer tokens go through JWT verification and, for API keys, explicit API-key validation. Session cookies are parsed from request headers independently and transformed into a JSON payload that is then processed by the same `parse_payload` function. However, raw session tokens must not appear in `Authorization` headers.

### Impersonation Signals

Impersonation is captured in both session storage and the authorization context. While `PermissionsContext` currently carries principal identity and role assignments, impersonation is represented in the broader authorization chain and session records. Implementers auditing or extending context propagation should treat impersonation as a sensitive attribute requiring strict logging and policy handling.

### Cache Isolation

Permission cache entries are partitioned by workspace and version. Eviction is LRU, and invalidation increments a workspace version so stale entries are dropped automatically. There is no direct mutable mutation path from one request into another request’s owned permission set.

**Section sources**
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)
- [AuthContext definition](file://rust/crates/server/src/auth/middleware.rs)
- [Session storage and impersonation](file://rust/crates/server/src/auth/session.rs)
- [Permission cache](file://rust/crates/server/src/permissions/mod.rs)

## Validation and Error Handling

Permission errors have a dedicated error code enum. This maps into both REST status codes and GraphQL error kinds. Important codes include:

- `PermissionDenied`: General insufficient privilege.
- `NoAuthenticationContext`: Missing or invalid authentication context.
- `UserWorkspaceNotFound`: User lacks a valid workspace membership record.
- `RecordPermissionQueryFailed`: Database failure during permission loading.
- Several admin and role-management codes used by the permission management API.

### Operation-Level Validators

There are two primary validators:

| Function | Use case |
|---|---|
| `assert_operation_allowed` | Quick object-level permission gate. Rejects if access is denied. |
| `validate_operation_is_permitted_or_throw` | Detailed field-level check for selected and updated fields. Produces human-friendly field-name errors. |

These validators are invoked by the query runner for reads, named reads, filter reads, order reads, and mutations. They do not contain business logic themselves; they enforce precomputed `RoleRecordsPermissions` and flat metadata shapes.

```mermaid
flowchart TD
    Start["Check operation and fields"] --> ObjectExists{"Object has permission entry?"}
    ObjectExists -->|"No"| Denied["PermissionDenied"]
    ObjectExists -->|"Yes"| AccessSource["Determine access source"]
    AccessSource --> All["All records"]
    AccessSource --> Criteria["Criteria records"]
    AccessSource --> DeniedNode["Denied"]
    Criteria --> FieldsChecked["Check selected and updated fields"]
    All --> FieldsChecked
    FieldsChecked --> Unreadable{"Selected field unreadable?"}
    Unreadable -->|"Yes"| FieldError["Deny with field name"]
    Unreadable -->|"No"| Updatable{"Updated field uneditable?"}
    Updatable -->|"Yes"| UpdateError["Deny with field name"]
    Updatable -->|"No"| Allowed["Allow operation"]
```

**Diagram sources**
- [Operation validators](file://rust/crates/server/src/permissions/validate.rs)
- [Workspace permission model](file://rust/crates/server/src/permissions/model.rs)

**Section sources**
- [Permission error taxonomy](file://rust/crates/server/src/permissions/error.rs)
- [Operation validators](file://rust/crates/server/src/permissions/validate.rs)

## Testing Strategies for Permission Scenarios

### Unit Tests Around Context Conversion

The context module already demonstrates tests for principal-kind resolution from `AuthContext`, including access tokens, API-key tokens, and agent contexts. These tests verify the static mapping from token metadata to principal kind without involving the database.

Recommended additions:

- Test empty `PermissionsContext::system` and verify it bypasses role loading.
- Assert `role_ids()` merges both main and limiting role sets.
- Add negative-path tests for missing `workspace_id` and missing member links.

### Database-Facing Permission Tests

Use integration or unit tests with seeded data to validate:

- Workspace member role resolution.
- API-key and agent role resolution.
- Role-target exclusions for system side effects.
- Permission-set caching and invalidation.
- Row-level permission predicate grouping.
- Field mask propagation through morph types.

### Mocking Context in Unit Tests

When testing a handler or query component that consumes `RoleRecordsPermissions`, avoid constructing a full request. Instead:

- Create a test fixture containing flattened object metadata and field metadata.
- Build a minimal `RoleRecordsPermissions` with the desired read/write/read-some configuration.
- Pass the fixture into validators or runner helpers that accept typed permission objects.
- Assert error codes and error messages.

This avoids reliance on real session stores, JWT services, and databases for permission logic tests.

### Debugging Context Propagation

Common debugging steps:

1. Confirm `auth.workspace_id` is populated.
2. Confirm `PermissionsContext::load` can resolve the principal.
3. Confirm the workspace permission set was loaded rather than silently missing.
4. Confirm `RoleRecordsPermissions.object(...)` returns the expected object entry.
5. Inspect `access_source` for the target operation.
6. Inspect unreadable and uneditable field lists.
7. If running queries, confirm that unreadable fields are either filtered at the SQL layer or masked by the runner schema.

**Section sources**
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)
- [Operation validators](file://rust/crates/server/src/permissions/validate.rs)

## Adding Custom Context Attributes and Request-Scoped Permissions

### Adding a Custom Attribute to PermissionsContext

To add a new request-scoped authorization attribute:

1. Extend `PermissionsContext` with the new field.
2. Populate it in `from_auth_context` when available from `AuthContext`.
3. If it needs database-backed loading, extend `PermissionsContext::load` accordingly.
4. Add validation failures using the existing `PermissionError` and `PermissionErrorCode` pattern.
5. Expose the attribute in computed permissions only if appropriate; keep the context separate from the serialized client-facing permission model.

Example responsibilities:

- Keep request-scoped context construction close to authentication and workspace loading.
- Do not attach mutable per-request state directly into shared cache entries.
- Use immutable copies of the context for permission computations.
- Avoid exposing sensitive attributes like raw tokens or impersonation secrets in exported permission models unless necessary for controlled audit endpoints.

### Implementing Request-Scoped Permissions

Two approaches exist depending on scope:

| Need | Approach |
|---|---|
| Principal-dependent behavior | Store the attribute in `PermissionsContext` and branch logic in permission computation or runner validation. |
| Role-or-feature-dependent behavior | Add the flag to role definitions and evaluate it through the permission-flag helpers. |
| Field-level behavior | Configure field permission definitions or disabled actions in metadata. |
| Row scoping | Use row-level permission rules and predicates. |

Currently, there is no generic “context mutation hook” registry. Middleware can contribute to `AuthContext`, but the permission system derives its runtime context through `PermissionsContext::from_auth_context`. Extenders should therefore insert custom claims earlier in authentication, then translate them into a safe `PermissionsContext` attribute.

### Caution Against Treating Context Mutation as Arbitrary Side Effects

Because the permission system centralizes authority over who can access what, injecting arbitrary mutable request context into the permission layer can make it difficult to audit decisions. Prefer explicit, immutable context fields documented near the permission boundary.

**Section sources**
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)
- [AuthContext definition](file://rust/crates/server/src/auth/middleware.rs)
- [Permission flag evaluation and auth helpers](file://rust/crates/server/src/permissions/settings.rs)

## Auditing and Compliance Reporting

Permission auditability depends on capturing enough context at decision points:

1. **Authentication origin:** JWT vs session, API key vs agent, and provider labels from `AuthContext`.
2. **Identity attributes:** User ID, workspace ID, user workspace ID, and agent/application identifiers.
3. **Principal classification:** Whether the actor is a workspace member, API key, agent, application, or system.
4. **Role evidence:** Role IDs assigned to the principal, especially distinguishing limiting roles for agents.
5. **Feature-gate usage:** Which feature flags influenced the decision, particularly tools and AI-related capabilities.
6. **Result evidence:** Whether access was all, criteria, or denied, and whether fields were masked.
7. **Impersonation awareness:** Session-level impersonation state for audit trails.

Compliance reporting should combine these artifacts into immutable logs. Do not log full JWT payloads or secret tokens. Log opaque identifiers, principal kind, workspace ID, operation type, object metadata ID, field names, access source, and error codes.

The current error model already includes structured error codes and string messages. Permission errors can be mapped to GraphQL error kinds and REST statuses, which is useful for correlation in centralized monitoring.

**Section sources**
- [Permission error taxonomy](file://rust/crates/server/src/permissions/error.rs)
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)
- [Workspace permission model](file://rust/crates/server/src/permissions/model.rs)
- [Session storage and impersonation](file://rust/crates/server/src/auth/session.rs)

## Troubleshooting Guide

### Common Symptoms and Causes

| Symptom | Likely cause | Diagnostic action |
|---|---|---|
| Request fails immediately with unauthenticated | Missing bearer token, invalid bearer scheme, or malformed session lookup | Inspect authorization header and session cookie extraction path. |
| JWT error or unsupported token type | Invalid JWT claim or unexpected token type | Inspect payload structure and token-type parsing. |
| API key request fails after JWT parsing | API key validation failed | Verify API key id and workspace match persisted records. |
| Permission loading fails with `NoAuthenticationContext` | `workspace_id` missing from `AuthContext` | Confirm bearer token contains workspace, or session payload contains workspace. |
| Workspace member request fails with `UserWorkspaceNotFound` | No matching `userWorkspace` row | Check core database membership table. |
| Object access is denied even though roles exist | Role not assigned to principal, or principal type mismatch | Inspect resolved `principal_kind` and role target resolution. |
| Read succeeds but selected fields fail | Selected fields are marked unreadable | Inspect unreadable field masks and object permission entry. |
| Write fails for specific fields | Fields marked uneditable | Inspect field permission definitions and disabled action metadata. |
| Permission behavior inconsistent across processes | Global permission cache or versioning confusion | Confirm workspace cache version invalidation. |

### Step-by-Step Diagnostic Flow

```mermaid
flowchart TD
    Start["Permission error observed"] --> Phase["Identify request phase"]
    Phase -->|"Before auth"| CheckAuth["Check bearer or session parsing"]
    Phase -->|"After auth but before data"| CheckContext["Check PermissionsContext and workspace"]
    Phase -->|"During query execution"| CheckRunner["Check RunnerSchema permissions"]
    Phase -->|"UI shows wrong controls"| CheckSerialized["Check permission serialization"]
    CheckAuth --> JwtOrCookie["Verify token or session validity"]
    JwtOrCookie --> Done
    CheckContext --> Roles["Inspect principal kind and role IDs"]
    Roles --> Done
    CheckRunner --> Fields["Inspect unreadable/uneditable fields"]
    Fields --> Done
    CheckSerialized --> Flags["Inspect permission flags and object permissions"]
    Flags --> Done
```

**Diagram sources**
- [AuthContext definition](file://rust/crates/server/src/auth/middleware.rs)
- [PermissionsContext and role loading](file://rust/crates/server/src/permissions/context.rs)
- [Query runner permission validation](file://rust/crates/server/src/query/runner/permissions.rs)

**Section sources**
- [Query runner permission validation](file://rust/crates/server/src/query/runner/permissions.rs)
- [Operation validators](file://rust/crates/server/src/permissions/validate.rs)

## Conclusion

Nudge’s permission context system cleanly separates authentication input, context resolution, permission loading, and request-scoped enforcement. `AuthContext` captures the low-level identity surface, `PermissionsContext` translates it into permission-evaluated identity, and `RoleRecordsPermissions` provides a deterministic snapshot of what the authenticated actor can read, write, filter, and sort within a workspace.

The design favors immutable, copyable data structures around the permission boundary, reducing accidental cross-request leakage in concurrent environments. It also centralizes validation in well-defined modules: context loading, workspace permission loading, kernel computation, field/object restriction processing, and query-runner validation.

For maintainers extending the system, the safest pattern is:

1. Add contextual identity only after authentication validation.
2. Keep `PermissionsContext` focused on operational authority, not UI convenience.
3. Serialize client-visible permissions through the settings helpers.
4. Guard query operations through the runner validators.
5. Treat impersonation, system principals, and limiting roles as explicit security boundaries.
6. Log audit-ready identifiers and error codes without exposing secrets.