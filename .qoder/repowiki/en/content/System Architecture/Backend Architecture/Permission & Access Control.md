# Permission & Access Control

<cite>
**Referenced Files in This Document**
- [permissions/mod.rs](file://rust/crates/server/src/permissions/mod.rs)
- [permissions/context.rs](file://rust/crates/server/src/permissions/context.rs)
- [permissions/kernel.rs](file://rust/crates/server/src/permissions/kernel.rs)
- [permissions/model.rs](file://rust/crates/server/src/permissions/model.rs)
- [permissions/settings.rs](file://rust/crates/server/src/permissions/settings.rs)
- [permissions/loader.rs](file://rust/crates/server/src/permissions/loader.rs)
- [permissions/access_group.rs](file://rust/crates/server/src/permissions/access_group.rs)
- [permissions/restrict.rs](file://rust/crates/server/src/permissions/restrict.rs)
- [query/runner/permissions.rs](file://rust/crates/server/src/query/runner/permissions.rs)
- [query/runner/rls.rs](file://rust/crates/server/src/query/runner/rls.rs)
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
10. Appendices

## Introduction

This document explains the permission and access control system implemented in the Rust server for workspace-scoped data protection. The system combines:

- Role-based permissions at the object level.
- Hierarchical permission evaluation across multiple roles, including limiting roles.
- Field-level restrictions for unreadable and uneditable attributes.
- Row-level security predicates and company access groups.
- PostgreSQL Row Level Security–style filtering applied inside the query runner rather than relying only on PostgreSQL native RLS policies.
- A permission kernel that evaluates authorization decisions using an in-memory role and workspace permission representation.

The goal is to determine whether a principal can perform operations such as create, read, update, soft delete, or destroy records; which fields may be exposed; and which rows satisfy the user’s effective access rules.

## Project Structure

Permission-related logic lives under `rust/crates/server/src/permissions`. Query enforcement integrates with `rust/crates/server/src/query/runner`, especially the permission validation layer and the row-access filter compiler.

```mermaid
graph TB
    Auth["Auth Context<br/>Token, user, agent, API key"]
    Context["PermissionsContext<br/>Principal and resolved roles"]
    Loader["Workspace Permission Loader<br/>Role + workspace set"]
    Cache["PermissionCache<br/>LRU per workspace version"]
    Settings["Settings Layer<br/>User/workspace permission builders"]
    Kernel["Kernel<br/>Role → Records Permissions"]
    AccessGroup["Access Group Strategy<br/>Company and row-level grouping"]
    Restrict["Restriction Layer<br/>Field masks, disabled actions"]
    RunnerPerm["Runner Permission Validation<br/>Read/write checks"]
    RLS["RLS Filter Compiler<br/>Row predicate generation"]
    SQL["PostgreSQL Query Execution"]

    Auth --> Context
    Context --> Loader
    Loader --> Cache
    Loader --> Kernel
    Kernel --> AccessGroup
    Kernel --> Restrict
    Settings --> Kernel
    Settings --> AccessGroup
    Kernel --> RunnerPerm
    AccessGroup --> RunnerPerm
    AccessGroup --> RLS
    RLS --> SQL
    RunnerPerm --> SQL
```

**Diagram sources**
- [permissions/context.rs:1-80](file://rust/crates/server/src/permissions/context.rs#L1-L80)
- [permissions/loader.rs:120-190](file://rust/crates/server/src/permissions/loader.rs#L120-L190)
- [permissions/kernel.rs:1-60](file://rust/crates/server/src/permissions/kernel.rs#L1-L60)
- [permissions/access_group.rs:20-80](file://rust/crates/server/src/permissions/access_group.rs#L20-L80)
- [query/runner/permissions.rs:1-60](file://rust/crates/server/src/query/runner/permissions.rs#L1-L60)
- [query/runner/rls.rs:1-50](file://rust/crates/server/src/query/runner/rls.rs#L1-L50)

The repository organizes permissions by concern:

| Area | File | Responsibility |
|---|---|---|
| Public boundary and cache | [permissions/mod.rs](file://rust/crates/server/src/permissions/mod.rs) | Exposed types, workspace permission cache, LRU eviction, workspace-version invalidation |
| Authorization context | [permissions/context.rs](file://rust/crates/server/src/permissions/context.rs) | Principal kind resolution, role loading from authentication |
| Permission model | [permissions/model.rs](file://rust/crates/server/src/permissions/model.rs) | Roles, objects, field permissions, row-level rules, predicates, groups, operation types |
| Kernel evaluation | [permissions/kernel.rs](file://rust/crates/server/src/permissions/kernel.rs) | Converts role definitions into runtime records permissions |
| Settings and builders | [permissions/settings.rs](file://rust/crates/server/src/permissions/settings.rs) | Builds user/workspace permission responses and merges feature flags |
| Data loader | [permissions/loader.rs](file://rust/crates/server/src/permissions/loader.rs) | Loads workspaces, roles, flags, objects, fields, RLS rules, predicates, predicate groups |
| Access group strategy | [permissions/access_group.rs](file://rust/crates/server/src/permissions/access_group.rs) | Company-centric access group preparation and compilation hints |
| Restrictions | [permissions/restrict.rs](file://rust/crates/server/src/permissions/restrict.rs) | Applies disabled field/object action masks, morph propagation, and field visibility |
| Query integration | [query/runner/permissions.rs](file://rust/crates/server/src/query/runner/permissions.rs) | Validates reads, filters, ordering, writes, and returns |
| Row-level security | [query/runner/rls.rs](file://rust/crates/server/src/query/runner/rls.rs) | Compiles row-access predicates and accesses fast paths through access groups |

**Section sources**
- [permissions/mod.rs:1-124](file://rust/crates/server/src/permissions/mod.rs#L1-L124)
- [permissions/context.rs:1-100](file://rust/crates/server/src/permissions/context.rs#L1-L100)
- [permissions/model.rs:1-120](file://rust/crates/server/src/permissions/model.rs#L1-L120)
- [permissions/kernel.rs:1-60](file://rust/crates/server/src/permissions/kernel.rs#L1-L60)
- [permissions/settings.rs:1-80](file://rust/crates/server/src/permissions/settings.rs#L1-L80)
- [permissions/loader.rs:1-80](file://rust/crates/server/src/permissions/loader.rs#L1-L80)
- [permissions/access_group.rs:1-80](file://rust/crates/server/src/permissions/access_group.rs#L1-L80)
- [permissions/restrict.rs:1-60](file://rust/crates/server/src/permissions/restrict.rs#L1-L60)
- [query/runner/permissions.rs:1-60](file://rust/crates/server/src/query/runner/permissions.rs#L1-L60)
- [query/runner/rls.rs:1-50](file://rust/crates/server/src/query/runner/rls.rs#L1-L50)

## Core Components

### Permission Principal and Context

A `PermissionsContext` represents the requesting principal and the workspace scope. Principal kinds include:

- Workspace member
- API key
- Agent
- Application
- System

The context resolves:

- Workspace identifier.
- User identifiers where relevant.
- Workspace member identifiers.
- API key identifiers.
- Agent identifiers.
- Main role identifiers.
- Limiting role identifiers.
- A system flag that grants broad flag behavior during permission-flag computation.

For workspace members without a direct workspace-member entry, the loader attempts to locate it and fails if missing. For agents, loaded roles are treated as limiting roles rather than main roles, which changes their effective authority.

```mermaid
classDiagram
    class PermissionsContext {
        +workspace_id
        +principal_kind
        +user_id
        +user_workspace_id
        +workspace_member_id
        +api_key_id
        +agent_id
        +application_id
        +main_role_ids
        +limiting_role_ids
        +is_system
        +from_auth_context(auth)
        +load(pool, auth)
        +role_ids()
        +system(workspace_id)
    }

    class PermissionPrincipalKind {
        <<enum>>
        WorkspaceMember
        ApiKey
        Agent
        Application
        System
    }

    PermissionsContext --> PermissionPrincipalKind : "owns"
```

**Diagram sources**
- [permissions/context.rs:1-120](file://rust/crates/server/src/permissions/context.rs#L1-L120)
- [permissions/model.rs:100-140](file://rust/crates/server/src/permissions/model.rs#L100-L140)

### Permission Flags and Object Operations

Permission flags cover workspace capabilities such as workflows, roles, security, AI features, layouts, billing, uploads, downloads, CSV import/export, connected accounts, and tool access. There is also a separate list for tool-specific flags.

Record operations are modeled explicitly:

- Create
- Read
- Update
- Soft delete
- Destroy

There is a configuration-controlled behavior where create enforcement can follow update behavior when create permissions are globally disabled. This means create-related permissions may be represented as updates internally when that setting is active.

**Section sources**
- [permissions/model.rs:1-120](file://rust/crates/server/src/permissions/model.rs#L1-L120)

### Workspace Permission Set

The workspace permission set bundles:

- Roles and role definitions.
- Object metadata.
- Field metadata.
- Feature flags.
- Object ordering information.

It is loaded per workspace, cached by workspace and cache version, and refreshed when the workspace permission cache version increments.

**Section sources**
- [permissions/loader.rs:120-190](file://rust/crates/server/src/permissions/loader.rs#L120-L190)
- [permissions/mod.rs:20-124](file://rust/crates/server/src/permissions/mod.rs#L20-L124)

## Architecture Overview

The permission flow has two main phases:

1. **Authorization decision construction:** Extract the authenticated principal, resolve roles, load metadata and permission rules, compute object- and record-level permissions, apply field masks and disabled-action restrictions, and prepare access-group strategies.
2. **Query enforcement:** Validate the requested operation and selected fields, then compile row-level access filters that restrict returned rows.

```mermaid
sequenceDiagram
    participant Request as "Incoming Request"
    participant Settings as "Permission Settings Builder"
    participant Context as "PermissionsContext"
    participant Loader as "Workspace Permission Loader"
    participant Kernel as "Permission Kernel"
    participant AccessGroup as "Access Group Preparation"
    participant Runner as "Query Runner"
    participant RLS as "Row Access Filter"

    Request->>Settings: Build workspace/user/current-user permissions
    Settings->>Context: Load context from AuthContext
    Settings->>Loader: Load flat maps and workspace permission set
    Settings->>Kernel: Compute records permissions
    Settings->>AccessGroup: Prepare company access data
    Settings-->>Request: Return permission response

    Request->>Runner: Execute read/write operation
    Runner->>Context: Validate operation against records permissions
    Runner->>RLS: Compile row-access filter
    RLS-->>Runner: Compiled SQL predicate
    Runner->>Request: Executed query with restricted rows
```

**Diagram sources**
- [permissions/settings.rs:35-110](file://rust/crates/server/src/permissions/settings.rs#L35-L110)
- [permissions/context.rs:20-150](file://rust/crates/server/src/permissions/context.rs#L20-L150)
- [query/runner/permissions.rs:10-80](file://rust/crates/server/src/query/runner/permissions.rs#L10-L80)
- [query/runner/rls.rs:15-80](file://rust/crates/server/src/query/runner/rls.rs#L15-L80)

## Detailed Component Analysis

### Permission Kernel

The permission kernel converts database-resolved role definitions into runtime structures called `RoleRecordsPermissions` and per-object `ObjectRecordsPermissions`. Its responsibilities include:

- Iterating through available objects.
- Applying role-level defaults and object overrides.
- Handling special objects such as workflow runs and workspace members differently.
- Attaching row-level permission rules for each object.
- Serializing predicates and predicate groups into JSON values.
- Computing column masks for unreadable and uneditable fields.
- Marking whether an object can be accessed through some records versus all records.

Special handling includes:

- AI and workflow-specific capability checks before granting row-level permissions.
- System-side effect considerations for application identity.
- Explicit override behavior for certain standard objects.

```mermaid
flowchart TD
    Start["Load Role Definition"] --> IterateObjects["Iterate Objects"]
    IterateObjects --> ResolveFlags["Resolve Flags, AI, Workflows, Members"]
    ResolveFlags --> ObjectOverride["Apply Object Override Permissions"]
    ObjectOverride --> ApplyDefaults["Apply Role Defaults and System Defaults"]
    ApplyDefaults --> RowRules["Load Row-Level Rules"]
    RowRules --> FieldsMasks["Build Unreadable and Uneditable Masks"]
    FieldsMasks --> SpecialObjects["Handle Workflow Run / Workspace Member"]
    SpecialObjects --> SomeAccess["Compute Can Read Some Records"]
    SomeAccess --> Result["Emit Object Records Permissions"]
```

**Diagram sources**
- [permissions/kernel.rs:10-160](file://rust/crates/server/src/permissions/kernel.rs#L10-L160)

**Section sources**
- [permissions/kernel.rs:10-160](file://rust/crates/server/src/permissions/kernel.rs#L10-L160)

### Context Construction and Principal Resolution

`PermissionsContext::load` performs these steps:

1. Require a valid workspace.
2. Determine principal kind from token type, agent presence, or default workspace membership.
3. Resolve workspace member identifier when necessary.
4. Load assigned roles from `core.roleTarget`.
5. Assign roles to either main role IDs or limiting role IDs depending on principal kind.
6. Provide a merged `role_ids()` result combining both sets for general lookup.

Errors include missing authentication context and missing user-workspace bindings.

```mermaid
sequenceDiagram
    participant Auth as "AuthContext"
    participant Ctx as "PermissionsContext"
    participant DB as "PostgreSQL"

    Auth->>Ctx: from_auth_context()
    Ctx->>Ctx: Identify principal kind
    alt Missing workspace member reference
        Ctx->>DB: Find userWorkspaceId
        DB-->>Ctx: Workspace member ID or none
    end
    Ctx->>DB: Select roleId from roleTarget
    DB-->>Ctx: Role IDs
    alt Agent principal
        Ctx->>Ctx: Assign roles to limiting_role_ids
    else Other principals
        Ctx->>Ctx: Assign roles to main_role_ids
    end
```

**Diagram sources**
- [permissions/context.rs:30-150](file://rust/crates/server/src/permissions/context.rs#L30-L150)

**Section sources**
- [permissions/context.rs:20-170](file://rust/crates/server/src/permissions/context.rs#L20-L170)

### Loader and Cache

The loader is responsible for assembling the complete workspace permission set. It uses several raw queries to collect:

- Roles.
- Object permissions.
- Field permissions.
- Row-level permission rules.
- Row-level permission predicates.
- Row-level permission predicate groups.
- Object ordering.
- Permission flags.
- Feature flags.

Results are assembled into workspace-scoped models, including roles and maps over objects and fields. The loader first checks the permission cache using the workspace ID and current cache version. On cache miss, it loads from the database and inserts the result.

The cache itself is bounded and uses least-recently-used eviction. Invalidation increments the workspace version so subsequent load calls fetch fresh data.

```mermaid
classDiagram
    class PermissionCache {
        -inner PermissionCacheState
        +new()
        +version(workspace_id)
        +get(key)
        +insert(key, value)
        +invalidate_workspace(workspace_id)
    }

    class PermissionCacheState {
        -entries HashMap
        -lru VecDeque
        -versions HashMap
    }

    PermissionCache --> PermissionCacheState : "wraps with mutex"
```

**Diagram sources**
- [permissions/mod.rs:20-124](file://rust/crates/server/src/permissions/mod.rs#L20-L124)

**Section sources**
- [permissions/loader.rs:120-200](file://rust/crates/server/src/permissions/loader.rs#L120-L200)
- [permissions/mod.rs:20-124](file://rust/crates/server/src/permissions/mod.rs#L20-L124)

### Settings Layer

The settings module provides three public authorization helpers used by API layers:

| Helper | Purpose |
|---|---|
| `user_workspace_permissions_for_auth` | Returns permission flags and records permissions for workspace-scoped clients. |
| `records_permissions_for_auth` | Returns executable role-based records permissions and prepares company access information. |
| `current_user_workspace_permissions_for_auth` | Returns current-user workspace-scoped permission data, including ordered object records permissions. |

These helpers share a common loading path:

1. Check whether an authentication context exists.
2. Build `PermissionsContext`.
3. Load flat maps for objects and fields.
4. Load the workspace permission set.
5. Compute records permissions.
6. Optionally adjust behavior based on whether create-permission enforcement is enabled.

Permission flags are computed by checking whether any main role contains a flag, applying broader grants such as “access all tools,” and treating system contexts specially.

**Section sources**
- [permissions/settings.rs:1-200](file://rust/crates/server/src/permissions/settings.rs#L1-L200)

### Row-Level Security and Predicate Evaluation

Row-level security is expressed through:

- **Rules**: Per-role, per-object permissions for create, read, update, soft delete, and destroy.
- **Predicates**: Conditions bound to fields, relation hops, values, and workspace members.
- **Predicate Groups**: Hierarchical, logically grouped conditions that can be evaluated together.

The runner compiles these into SQL-compatible predicates. Important behaviors include:

- If full-read is allowed, no row filter is required unless explicitly denied by other mechanisms.
- When company access groups are enabled, existing compact access-group identifiers can short-circuit row selection using an array-match predicate.
- The compiler tracks member variables, relation hops, and recursion constraints to avoid unsafe nested relation evaluation.
- Disabled operations and missing rules generally produce unsatisfiable filters, denying access where appropriate.

```mermaid
flowchart TD
    Entry["Compile Row Access Filter"] --> OperationCheck{"Operation Allowed?"}
    OperationCheck -->|Yes| NoFilter["Return No Filter"]
    OperationCheck -->|No| CheckAllRecords["Check Full Record Access"]
    CheckAllRecords --> CompanyFastPath["Check Company Access Group Fast Path"]
    CompanyFastPath -->|Hit| AccessGroupIdFilter["Return _accessGroupIds Filter"]
    CompanyFastPath -->|Miss| CompileRuleSet["Compile Rule Set and Predicates"]
    CompileRuleSet --> RelationHops["Handle Relation Hops and Member Values"]
    RelationHops --> PredicateFilter["Return SQL Predicate"]
    NoFilter --> Exit["Exit"]
    AccessGroupIdFilter --> Exit
    PredicateFilter --> Exit
```

**Diagram sources**
- [query/runner/rls.rs:15-140](file://rust/crates/server/src/query/runner/rls.rs#L15-L140)
- [permissions/access_group.rs:20-60](file://rust/crates/server/src/permissions/access_group.rs#L20-L60)

**Section sources**
- [query/runner/rls.rs:15-200](file://rust/crates/server/src/query/runner/rls.rs#L15-L200)

### Field-Level and Object-Level Restrictions

Field restrictions are built separately from rule-driven row masking. They account for:

- Explicit field-level permission definitions.
- Field-level disabled actions.
- Object-level disabled actions.
- Label identifier field exceptions that prefer restricting read over update.
- Morph field relationships where restrictions propagate to target fields.

The resulting masks become part of `ObjectRecordsPermissions.unreadable_fields` and `ObjectRecordsPermissions.uneditable_fields`. These lists drive:

- Whether a field can appear in query results.
- Whether a field can be written.
- Whether filter or sort operations use unreadable fields.

```mermaid
flowchart TD
    Start["Start Restrictions Pass"] --> FieldDefs["Process Field Permission Definitions"]
    FieldDefs --> DisabledFields["Process Disabled Field Actions"]
    DisabledFields --> DisabledObjects["Process Disabled Object Actions"]
    DisabledObjects --> MorphExpand["Expand Across Morph Targets"]
    MorphExpand --> ApplyMasks["Attach Unreadable and Uneditable Masks"]
    ApplyMasks --> End["End"]
```

**Diagram sources**
- [permissions/restrict.rs:10-160](file://rust/crates/server/src/permissions/restrict.rs#L10-L160)

**Section sources**
- [permissions/restrict.rs:10-200](file://rust/crates/server/src/permissions/restrict.rs#L10-L200)

### Query Integration and Enforcement Middleware

The query runner’s permission validator enforces decisions at runtime. It protects:

- Simple reads.
- Named field reads.
- Filtered reads.
- Ordered reads.
- Mutations such as update and destroy.

For reads, if company overlays are denied for the entity being accessed, the request is denied early. Otherwise, it asserts read permission for the target object and validates selected fields. If readable-field masking is applied by the caller, field-level read validation may be skipped after the top-level object check.

For writes, it asserts the mutation operation, compares updated fields against uneditable masks, and optionally validates returned fields against unreadable masks.

```mermaid
sequenceDiagram
    participant Runner as "Query Runner"
    participant Perm as "Permission Validator"
    participant Schema as "RunnerSchema"

    Runner->>Perm: validate_read(model, columns)
    Perm->>Schema: Denies company overlays?
    Schema-->>Perm: Yes or no
    Perm->>Perm: Assert read operation allowed
    Perm->>Perm: Validate selected fields if not masked
    Perm-->>Runner: Ok or permission error

    Runner->>Perm: validate_write(model, operation, data, return_fields)
    Perm->>Perm: Assert write operation allowed
    Perm->>Perm: Validate updated and return fields
    Perm-->>Runner: Ok or permission error
```

**Diagram sources**
- [query/runner/permissions.rs:10-140](file://rust/crates/server/src/query/runner/permissions.rs#L10-L140)

**Section sources**
- [query/runner/permissions.rs:10-200](file://rust/crates/server/src/query/runner/permissions.rs#L10-L200)

### Access Groups

Access groups provide a mechanism to materialize and reuse row-level security information for performance. Key concepts include:

- **Company access strategy:** Determines whether company-based access is enabled and whether fast-path reading applies.
- **Access group type:** All records, rule-generated groups, member-value-based groups, or literal-value-based groups.
- **Compact group identifiers:** Numeric IDs associated with record tuples used for fast array matching.
- **Dirty rebuilding:** A controlled process for recomputing access groups when underlying permission shape or member values change.
- **Feature gating:** Behavior guarded by flags including access groups enablement, row-level permission relation hops, private records, and record-level sharing.

At the high level, when the runner sees that access groups exist for an object and company fast-path conditions match, it emits an `_accessGroupIds` containment check instead of evaluating the full predicate tree.

**Section sources**
- [permissions/access_group.rs:1-120](file://rust/crates/server/src/permissions/access_group.rs#L1-L120)
- [query/runner/rls.rs:50-120](file://rust/crates/server/src/query/runner/rls.rs#L50-L120)

## Dependency Analysis

```mermaid
graph LR
    Model["model.rs"]
    Context["context.rs"]
    Loader["loader.rs"]
    Kernel["kernel.rs"]
    Restrict["restrict.rs"]
    Settings["settings.rs"]
    AccessGroup["access_group.rs"]
    RunnerPerm["query/runner/permissions.rs"]
    RLS["query/runner/rls.rs"]

    Context --> Settings
    Context --> Loader
    Model --> Kernel
    Model --> Loader
    Model --> Restrict
    Loader --> Kernel
    Kernel --> Restrict
    Kernel --> AccessGroup
    Settings --> Kernel
    Settings --> AccessGroup
    AccessGroup --> RLS
    AccessGroup --> RunnerPerm
    Restrict --> RunnerPerm
    Model --> RunnerPerm
    Context --> RunnerPerm
    Kernel --> RLS
    Restrict --> RLS
```

**Diagram sources**
- [permissions/model.rs:1-140](file://rust/crates/server/src/permissions/model.rs#L1-L140)
- [permissions/context.rs:1-80](file://rust/crates/server/src/permissions/context.rs#L1-L80)
- [permissions/loader.rs:1-60](file://rust/crates/server/src/permissions/loader.rs#L1-L60)
- [permissions/kernel.rs:1-60](file://rust/crates/server/src/permissions/kernel.rs#L1-L60)
- [permissions/restrict.rs:1-60](file://rust/crates/server/src/permissions/restrict.rs#L1-L60)
- [permissions/settings.rs:1-60](file://rust/crates/server/src/permissions/settings.rs#L1-L60)
- [permissions/access_group.rs:1-60](file://rust/crates/server/src/permissions/access_group.rs#L1-L60)
- [query/runner/permissions.rs:1-40](file://rust/crates/server/src/query/runner/permissions.rs#L1-L40)
- [query/runner/rls.rs:1-40](file://rust/crates/server/src/query/runner/rls.rs#L1-L40)

Coupling summary:

- The model defines shared enums and shapes consumed by most components.
- Context bridges authentication to the permission layer.
- Loader decouples SQL shape from runtime evaluation.
- Kernel transforms declarative roles into executable permission objects.
- Restrict adds schema-driven policy enforcement independent of rules.
- Access groups optimize row evaluation but still depend on model and permissions.
- Runner layers enforce decisions at query time and generate final SQL restrictions.

## Performance Considerations

- **Permission cache:** Each workspace maintains a permission version. Cache entries store `(workspace_id, cache_version)` keys. Eviction keeps the cache size below `PERMISSION_CACHE_CAPACITY`.
- **LRU policy:** Recently accessed keys move to the back of the deque; old entries are removed during insertion overflow.
- **Workspace invalidation:** Calling workspace invalidation increments the workspace cache version, causing future loader calls to bypass stale cache entries.
- **Access group fast path:** For compatible principals and objects, array containment on `_accessGroupIds` avoids expensive predicate evaluation.
- **System and limiting roles:** Separating agent limiting roles from main roles avoids accidentally granting broad read or write privileges where narrower semantics are intended.
- **Disabled actions and masks:** Precomputing unreadable and uneditable fields lets later stages skip detailed field checks when masking is applied elsewhere.

Recommendations for maintaining performance:

- Keep workspace permission sets reasonably sized by avoiding extremely large numbers of roles or overly complex row-level predicate trees without corresponding access groups.
- Use access group feature flags judiciously; they add overhead when enabling company-level precomputation and rebuild logic.
- Prefer object-level full access or denial when possible to reduce predicate traversal.
- Avoid deeply nested relation-hop evaluation unless required by business rules.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

Common issues and diagnostics:

| Symptom | Likely Cause | How to Investigate |
|---|---|---|
| Unauthorized read even though record exists | Row-level rule denies the operation, or company overlays are denied for the requesting principal | Inspect row-level rules and object permissions, then check whether the row-access filter compiled a denial. |
| Missing fields in query output | Field marked unreadable, disabled by field permissions, disabled by object metadata, or part of a morph restriction | Check `unreadable_fields`, field-level disabled actions, and morph expansion in the restriction layer. |
| Write blocked for a field | Field marked uneditable due to explicit permission or disabled object action | Compare updated field set with `uneditable_fields` from `ObjectRecordsPermissions`. |
| Permission response differs between users | Different role assignments, main vs limiting roles, or different workspace membership | Inspect `PermissionsContext.main_role_ids` and `limiting_role_ids`. |
| Permission cache returns stale data | Cache version mismatch after permission configuration changed | Verify workspace version bump and cache invalidation behavior. |
| Access group results seem incorrect | Access groups disabled, dirty rebuild pending, or incompatible principal | Check feature flags, company fast-path requirements, and access group rebuild state. |

Error propagation uses a dedicated `PermissionError` domain for permission failures. Database errors from permission queries are mapped into permission-specific errors with diagnostic codes.

**Section sources**
- [permissions/context.rs:60-170](file://rust/crates/server/src/permissions/context.rs#L60-L170)
- [permissions/error.rs:1-100](file://rust/crates/server/src/permissions/error.rs#L1-L100)
- [query/runner/permissions.rs:80-140](file://rust/crates/server/src/query/runner/permissions.rs#L80-L140)
- [permissions/mod.rs:20-124](file://rust/crates/server/src/permissions/mod.rs#L20-L124)

## Conclusion

The permission system follows a layered design:

- Authentication establishes the principal.
- Context resolves workspace and roles.
- Loader assembles a complete workspace permission model.
- Kernel computes object and row-level permissions from roles.
- Restrictions enforce object and field semantics derived from metadata and policy.
- Access groups accelerate row-level evaluation where applicable.
- Query runners validate operations and compile final row-access predicates.

This approach separates authorization policy definition from runtime enforcement while allowing strong performance characteristics through caching, precomputed access groups, and efficient field masks. Custom policy development should concentrate on role definitions, row-level rules, and predicates, letting the kernel and runner handle enforcement consistently across read, write, filter, order, and mutation paths.

## Appendices

### Level-by-Level Permission Summary

| Level | Mechanism | What It Controls |
|---|---|---|
| Workspace | Workspace permission set, flags, roles, feature flags | Global capabilities, tool access, feature availability, and workspace-scoped access |
| Object | Object-level permissions per role and override | Create, read, update, soft delete, destroy for an entire object |
| Field | Field permission definitions and disabled metadata actions | Readability and editability of individual attributes |
| Record | Row-level rules, predicates, predicate groups, and access groups | Which individual rows are visible or modifiable |

### Example Patterns for Defining Custom Permissions

Below are conceptual patterns for defining custom behavior without reproducing source code:

- **Per-role object permissions:** Assign read, update, delete, and create flags per object, optionally overridden per object in the role configuration.
- **Sensitive field hiding:** Mark specific fields as unreadable for a role while allowing others to read them.
- **Cross-object row restriction:** Bind a row-level rule to a predicate comparing record fields with workspace-member attributes, optionally using relation hops.
- **Agent-limited access:** Use limiting roles for automated or service identities to ensure they do not inherit broad workspace read or update permissions.
- **Application-owned objects:** Treat application-specific objects distinctly so application identities can bypass normal field restrictions where appropriate.
- **Business-layer integration:** After calling the permission settings helpers, read the returned records permissions to decide which UI actions, mutations, or views to expose.

When integrating with business logic layers:

1. Call `records_permissions_for_auth` for the current request.
2. Inspect the returned object permissions to determine supported operations.
3. Observe unreadable and uneditable field lists to restrict form controls and API responses.
4. Let the query runner apply row filters; avoid building ad hoc SQL joins solely to enforce permissions.
5. Respect disabled actions in metadata as hard limits, even when a role otherwise permits the object.

**Section sources**
- [permissions/model.rs:1-120](file://rust/crates/server/src/permissions/model.rs#L1-L120)
- [permissions/settings.rs:35-150](file://rust/crates/server/src/permissions/settings.rs#L35-L150)
- [permissions/restrict.rs:40-160](file://rust/crates/server/src/permissions/restrict.rs#L40-L160)
- [query/runner/permissions.rs:10-180](file://rust/crates/server/src/query/runner/permissions.rs#L10-L180)