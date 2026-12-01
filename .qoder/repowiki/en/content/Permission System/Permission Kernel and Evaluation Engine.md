# Permission Kernel and Evaluation Engine

<cite>
**Referenced Files in This Document**
- [permissions.md](file://rust/research/permissions.md)
- [query-layer.md](file://rust/research/query-layer.md)
- [mod.rs](file://rust/crates/server/src/permissions/mod.rs)
- [kernel.rs](file://rust/crates/server/src/permissions/kernel.rs)
- [model.rs](file://rust/crates/server/src/permissions/model.rs)
- [context.rs](file://rust/crates/server/src/permissions/context.rs)
- [loader.rs](file://rust/crates/server/src/permissions/loader.rs)
- [settings.rs](file://rust/crates/server/src/permissions/settings.rs)
- [restrict.rs](file://rust/crates/server/src/permissions/restrict.rs)
- [error.rs](file://rust/crates/server/src/permissions/error.rs)
- [permissions.rs](file://rust/crates/server/src/query/runner/permissions.rs)
- [rls.rs](file://rust/crates/server/src/query/runner/rls.rs)
- [acl.rs](file://rust/crates/server/src/events/acl.rs)
- [payload.rs](file://rust/crates/server/src/events/payload.rs)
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

## Introduction
This document explains Nudge’s permission kernel—the core engine that evaluates authorization for workspace-level, object-level, field-level, and row-level access across the record query layer. It describes the decision tree that resolves permissions from broad role flags down to per-record criteria, including how conflicting rules are merged or restricted, which scopes override each other, and how company-wide access strategies influence the final outcome.

The evaluation pipeline also integrates with:

- The query runner’s request validators and RLS compiler, which translate policy decisions into SQL filters and runtime denials.
- The cached workspace permission model, including an LRU cache keyed by workspace and cache version.
- The event-driven notification and audit subsystem, which broadcasts mutations and metadata changes associated with authenticated requests.

The repository’s research spec characterizes the upstream Twenty implementation as having a clear license boundary: the rule-computation kernel is self-hosted, while some orchestration around access groups, private records, and row-level security creation/enforcement was marked enterprise in the reference codebase. The Nudge design implements the self-hosted semantics and exposes the row-access predicate slot so enforcement can be layered on top without conflating schema storage with runtime gating.

## Project Structure
The permission kernel lives under `crates/server/src/permissions/`, and its main integration points are:

| Area | Repository location | Responsibility |
|---|---|---|
| Public API surface | `permissions/mod.rs` | Exports error types, operation enums, validation helpers, and the process-wide `PermissionCache`. |
| Data model | `permissions/model.rs` | Defines roles, objects, fields, row-level rules, predicates, group metadata, and composite permission aggregates. |
| Request context | `permissions/context.rs` | Builds a canonical `PermissionsContext` whose identity and assigned roles are resolved against a central `core.roleTarget` table. |
| Data loader | `permissions/loader.rs` | Loads roles, object/field permissions, row-level rules, predicates, groups, flags, and feature flags from the database. |
| Evaluation kernel | `permissions/kernel.rs` | Computes union/intersection of role permissions and attaches company/access-group strategy. |
| Field/action restriction | `permissions/restrict.rs` | Applies disabled actions, morph-field expansion, and unreadable/uneditable field masks. |
| Feature/flag settings | `permissions/settings.rs` | Resolves effective permission flags and exposes higher-level authentication-facing helpers. |
| Error mapping | `permissions/error.rs` | Maps internal codes to HTTP REST and GraphQL error shapes. |
| Query validator integration | `query/runner/permissions.rs` | Denies unauthorized reads/writes and validates selected/filter/order fields against unreadable masks. |
| Row-level filter compilation | `query/runner/rls.rs` | Compiles permitted row-level access into SQL filters or denies access when no matching rule exists. |
| Audit/event payload | `events/acl.rs` and `events/payload.rs` | Maps permission flag grants into broadcast events and serializes record/metadata/queue updates. |

```mermaid
graph TB
  subgraph "Permission Kernel"
    Context["PermissionsContext<br/>principal identity & roles"]
    Loader["WorkspacePermissionSet loader<br/>roles, rules, predicates, flags"]
    Cache["PermissionCache<br/>LRU (workspace + version)"]
    Kernel["Kernel<br/>union, intersection, company access"]
    Model["Model<br/>RoleRecordsPermissions, Object/RLS structures"]
    Restrict["Restrictions<br/>disabled actions, morph masks"]
  end

  subgraph "Query Layer"
    RunnerPerm["Runner Permission Validator"]
    Rls["Row-Level Security Compiler"]
  end

  subgraph "Events"
    Acl["ACL Broadcast Builder"]
    Payload["Event Payload Serializer"]
  end

  RunnerPerm --> Kernel
  Rls --> Model
  Context --> Loader
  Loader --> Kernel
  Cache --> Loader
  Kernel --> Model
  Restrict --> Kernel
  RunnerPerm --> Model
  RunnerPerm --> Acl
  Acl --> Payload
```

**Diagram sources**
- [mod.rs:13-117](file://rust/crates/server/src/permissions/mod.rs#L13-L117)
- [context.rs:9-60](file://rust/crates/server/src/permissions/context.rs#L9-L60)
- [loader.rs:136-213](file://rust/crates/server/src/permissions/loader.rs#L136-L213)
- [kernel.rs:435-546](file://rust/crates/server/src/permissions/kernel.rs#L435-L546)
- [permissions.rs:16-59](file://rust/crates/server/src/query/runner/permissions.rs#L16-L59)
- [rls.rs:24-74](file://rust/crates/server/src/query/runner/rls.rs#L24-L74)
- [acl.rs:39-83](file://rust/crates/server/src/events/acl.rs#L39-L83)
- [payload.rs:104-180](file://rust/crates/server/src/events/payload.rs#L104-L180)

**Section sources**
- [permissions.md:39-117](file://rust/research/permissions.md#L39-L117)
- [query-layer.md:20-180](file://rust/research/query-layer.md#L20-L180)
- [mod.rs:1-124](file://rust/crates/server/src/permissions/mod.rs#L1-L124)

## Core Components
The permission kernel is composed of five coordinated concerns:

1. **Authentication context:** identifies whether the principal is a workspace member, API key, agent, application, system, or webhook actor; builds a canonical principal identity; and resolves their assigned role IDs from `core.roleTarget`.
2. **Workspace permission model:** materializes all loaded policies—including role flags, object-level permissions, field-level restrictions, row-level rules and predicates, feature flags, and company object mapping—into an in-memory structure.
3. **Kernel evaluator:** merges multiple roles using a precedence model: permissive union across main roles, restrictive intersection with limiting roles, optional company-access enrichment, and field/action masking.
4. **Query integration:** applies object-level and field-level checks during reads and writes, then asks the RLS compiler to add row-level SQL filters.
5. **Persistence and caching:** keeps one global, thread-safe LRU cache of workspace permission sets, evicted by least-recently used entries and invalidated per workspace on mutation.

Key operations exposed publicly include:

| Entry point | Purpose |
|---|---|
| `validate_operation_is_permitted_or_throw` | Fails fast before mutation when a combined operation is not allowed. |
| `assert_operation_allowed` | Returns `access_source` so queries know whether to allow all records, apply criteria, or deny. |
| `records_permissions_for_auth` | Computes serialized record permissions for API surfaces. |
| `load_workspace_permission_set` | Loads and caches a workspace permission set for a given workspace and cache version. |

These helpers make the kernel callable from both GraphQL and REST resolvers as well as internal runners.

**Section sources**
- [mod.rs:13-49](file://rust/crates/server/src/permissions/mod.rs#L13-L49)
- [context.rs:9-60](file://rust/crates/server/src/permissions/context.rs#L9-L60)
- [loader.rs:136-213](file://rust/crates/server/src/permissions/loader.rs#L136-L213)
- [kernel.rs:435-546](file://rust/crates/server/src/permissions/kernel.rs#L435-L546)
- [permissions.rs:16-141](file://rust/crates/server/src/query/runner/permissions.rs#L16-L141)

## Architecture Overview
The full authorization flow starts when a request reaches the record query layer. Authentication and workspace resolution occur before permission evaluation; once the kernel has a `PermissionsContext`, it builds a per-workspace `WorkspacePermissionSet`, then computes an aggregated `RoleRecordsPermissions` result. That result is used:

- To reject unauthorized operations entirely.
- To decide whether a query may read all records, needs row-level filters, or is denied.
- To mask unreadable or uneditable fields when returning results.
- To derive company access information when the configured company object exists.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant QueryRunner as "Query Runner"
  participant PermValidator as "Permission Validator"
  participant Kernel as "Evaluation Kernel"
  participant Loader as "Loader + Cache"
  participant RlsCompiler as "RLS Compiler"
  participant DB as "Database"

  Client->>QueryRunner: "Read or write request"
  QueryRunner->>PermValidator: "Validate operation"
  PermValidator->>Kernel: "Compute context + role permissions"
  Kernel->>Loader: "LoadWorkspacePermissionSet(workspaceId, cacheVersion)"
  Loader->>DB: "Load roles, permissions, rules, predicates"
  DB-->>Loader: "Policy rows"
  Loader-->>Kernel: "WorkspacePermissionSet"
  Kernel-->>PermValidator: "RoleRecordsPermissions"
  PermValidator->>PermValidator: "Check object + field access"
  PermValidator-->>QueryRunner: "Allowed / Criteria / Denied"
  QueryRunner->>RlsCompiler: "Compile row-level filter if needed"
  RlsCompiler->>DB: "Run RLS predicates or deny"
  DB-->>Client: "Filtered rows or denial"
```

**Diagram sources**
- [settings.rs:71-162](file://rust/crates/server/src/permissions/settings.rs#L71-L162)
- [loader.rs:136-213](file://rust/crates/server/src/permissions/loader.rs#L136-L213)
- [kernel.rs:435-546](file://rust/crates/server/src/permissions/kernel.rs#L435-L546)
- [permissions.rs:16-141](file://rust/crates/server/src/query/runner/permissions.rs#L16-L141)
- [rls.rs:24-74](file://rust/crates/server/src/query/runner/rls.rs#L24-L74)

**Section sources**
- [permissions.md:39-117](file://rust/research/permissions.md#L39-L117)
- [query-layer.md:20-180](file://rust/research/query-layer.md#L20-L180)

## Detailed Component Analysis

### WorkspacePermissionSet and Role Model
The model captures the raw policy data required to evaluate authorization. Roles carry workwide operation flags, tool and settings overrides, plus three related data layers:

- **Object permissions:** per-object read, create, update, soft-delete, destroy flags.
- **Field permissions:** per-field read/write restrictions and optional linkage to a row-level rule.
- **Row-level policies:** rules with per-operation enablement, predicates, predicate groups, and per-rule field masks.

At runtime these become `RoleRecordsPermissions`, where object-level booleans are joined with `can_read_some_records` and per-object `unreadable_fields`/`uneditable_fields` lists. Specialized structs describe row-level results (`RowLevelRecordsPermissions`) and aggregate workspace state (`WorkspacePermissionSet`).

A notable modeling detail is `ObjectRecordsOperationType::enforced()`: when the `CREATE_RECORDS_PERMISSION_ENABLED` flag is false, creation requests are treated as update requests. This preserves backward compatibility by routing “create” through the existing update gate until the dedicated create permission path is enabled.

Complexity considerations:

- Loading collects many flat tables, hashes them by role, and constructs nested maps. Overall behavior is roughly linear in the number of loaded roles and policy rows for each workspace load.
- Post-loading computation iterates objects and fields to build field masks and row-level predicate collections. Morph-field propagation expands restrictions across targets sharing a morph target type.

**Section sources**
- [model.rs:11-200](file://rust/crates/server/src/permissions/model.rs#L11-L200)
- [model.rs:200-513](file://rust/crates/server/src/permissions/model.rs#L200-L513)
- [loader.rs:200-486](file://rust/crates/server/src/permissions/loader.rs#L200-L486)
- [restrict.rs:13-136](file://rust/crates/server/src/permissions/restrict.rs#L13-L136)

#### Class Model
```mermaid
classDiagram
  class RoleDefinition {
    +id
    +permission_flags
    +object_permissions
    +field_permissions
    +row_level_permission_rules
    +row_level_permission_predicates
    +row_level_permission_predicate_groups
  }

  class WorkspacePermissionSet {
    +roles
    +permission_flags
    +object_ids
    +object_order
    +feature_flags
    +company_object_id
  }

  class RoleRecordsPermissions {
    +can_read_all_records
    +objects
    +can_read_some_records
    +relation_hop_enabled
    +company_access
    +access_group_ids_by_object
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
    +row_level_records_permissions
    +can_read_some_records
  }

  class RowLevelRecordsPermissions {
    +rule_id
    +predicates
    +predicate_groups
    +unreadable_fields
    +uneditable_fields
  }

  WorkspacePermissionSet --> RoleRecordsPermissions : "maps role id -> computed result"
  RoleRecordsPermissions --> ObjectRecordsPermissions : "per object"
  ObjectRecordsPermissions --> RowLevelRecordsPermissions : "optional rules"
```

**Diagram sources**
- [model.rs:11-200](file://rust/crates/server/src/permissions/model.rs#L11-L200)
- [model.rs:200-420](file://rust/crates/server/src/permissions/model.rs#L200-L420)

### PermissionsContext and Canonical Principal Resolution
`PermissionsContext` normalizes token-derived authentication information into a canonical principal model rather than retaining separate `Role`/`Actor` or member-role pairs. It supports workspace members, API keys, agents, applications, webhooks, and a special system principal.

Resolution steps:

1. Copy workspace identifiers and token-derived IDs into the context.
2. Determine the `principal_kind` from `TokenType` and presence of agent/application context:
   - API-key tokens → `ApiKey`.
   - Application tokens acting as an agent → `Agent`.
   - Application tokens acting as themselves → `Application`.
   - All other cases → `WorkspaceMember`.
3. Validate that a workspace exists in the context.
4. For workspace-member principals, resolve the `core.userWorkspace` row only when a member ID is absent, translating a plain user ID into `user_workspace_id` and `workspace_member_id`.
5. Return immediately with empty role sets for pending workspaces whose activation status is `PENDING_CREATION` or `ONGOING_CREATION`.
6. Resolve assigned role IDs from `core.roleTarget`:
   - Member, API-key, and agent identities populate `main_role_ids`.
   - If the same agent also appears as a limiting agent in `roleTarget`, those role IDs are appended to `limiting_role_ids`.
   - Application identities use a single granted role instead of assignment lookup.
   - System and webhook principals bypass all assignment queries.

Errors raised include missing workspace, missing user workspace, unresolved principal target, agent without roles, application without a granted role, and general database failures wrapped in `PermissionError`.

```mermaid
flowchart TD
  Start(["AuthContext"]) --> DetectKind["Detect principal_kind from token + agent"]
  DetectKind --> HasWorkspace{"Has workspace id?"}
  HasWorkspace -->|No| NoCtx["NoAuthenticationContext"]
  HasWorkspace -->|Yes| NormalizeMember["Normalize userWorkspace for workspace members"]
  NormalizeMember --> Pending{"Workspace pending creation?"}
  Pending -->|Yes| EmptyRoles["Return empty main + limiting roles"]
  Pending -->|No| LoadMainRoles["Load main role ids from core.roleTarget"]
  LoadMainRoles --> ApplyLimiting["Apply agent-limiting roles"]
  ApplyLimiting --> MaybeApplication["Apply application principal role"]
  MaybeApplication --> Ready["PermissionsContext ready"]
  NoCtx --> End([Exit])
  EmptyRoles --> Ready
  Ready --> End
```

**Diagram sources**
- [context.rs:9-60](file://rust/crates/server/src/permissions/context.rs#L9-L60)
- [context.rs:61-205](file://rust/crates/server/src/permissions/context.rs#L61-L205)
- [context.rs:201-371](file://rust/crates/server/src/permissions/context.rs#L201-L371)
- [error.rs:155-165](file://rust/crates/server/src/permissions/error.rs#L155-L165)

The current canonical model does not retain a `role_id` column on workspace members. Instead, every member role, API-key role, agent role, and application role is looked up via one of four parameterized queries against `core.roleTarget`:

| Query constant | Used for principal identifier |
|---|---|
| `MEMBER_ROLE_TARGET_QUERY` | `(workspaceId, userWorkspaceId)` |
| `API_KEY_ROLE_TARGET_QUERY` | `(workspaceId, apiKeyId)` |
| `AGENT_ROLE_TARGET_QUERY` | `(workspaceId, agentId)` |
| Application grant query | `(workspaceId, targetApplicationId)` in `resolve_application_principal_role` |

For non-application principals, role resolution happens in three phases inside `load`:

1. `load_principal_role_ids` fills `main_role_ids` from the relevant principal column in `roleTarget`.
2. `apply_agent_limiting` adds any additional role assignments for the same `agent_id` into `limiting_role_ids`.
3. `apply_application_principal` overwrites main roles with a single granted application role when the same role already belongs to main; otherwise, application-granted roles are restrictive.

**Section sources**
- [context.rs:9-205](file://rust/crates/server/src/permissions/context.rs#L9-L205)
- [context.rs:201-445](file://rust/crates/server/src/permissions/context.rs#L201-L445)
- [error.rs:155-213](file://rust/crates/server/src/permissions/error.rs#L155-L213)

### Loading and Caching the Workspace Permission Set
`load_workspace_permission_set` is the single entry point used by public helpers. It:

1. Checks the cache using `(workspace_id, cache.version(workspace_id))`.
2. On a cache miss, loads every relevant policy table in a connection.
3. Rebuilds per-role definitions.
4. Runs `compute_role_records_permissions` for every role.
5. Builds `WorkspacePermissionSet` with role mappings, permission flags, object order, feature flags, and company object discovery.
6. Inserts the result into the cache.

The LRU cache is bounded at 256 entries. Each insertion touches its key and pushes it to the back of a deque. When capacity is exceeded, the oldest key is evicted and removed from the map. Workspaces can invalidate their entire namespace via `invalidate_workspace`, which removes both entries and LRU indices and increments a monotonic saturating counter. Readers use the counter as a cache-version key, so any change automatically invalidates stale permission snapshots.

Key properties:

- Cache lookup is O(1).
- Insertion is O(1) amortized for hash-map insertion plus O(k) eviction trimming to the fixed capacity.
- LRU touch is proportional to position lookup but bounded by the small constant capacity.
- Version bumping avoids per-entry timestamp management.

**Section sources**
- [mod.rs:29-117](file://rust/crates/server/src/permissions/mod.rs#L29-L117)
- [loader.rs:136-213](file://rust/crates/server/src/permissions/loader.rs#L136-L213)
- [loader.rs:200-486](file://rust/crates/server/src/permissions/loader.rs#L200-L486)

#### Cache State Diagram
```mermaid
stateDiagram-v2
  [*] --> Valid
  Valid --> Evicted : "LRU over capacity"
  Valid --> InMemory : "get or insert"
  InMemory --> Valid : "version unchanged"
  InMemory --> Evicted : "LRU over capacity"
  [*] --> Invalidated : "invalidate_workspace"
  Invalidated --> [*]
```

**Diagram sources**
- [mod.rs:29-88](file://rust/crates/server/src/permissions/mod.rs#L29-L88)

### Decision Tree and Precedence Model
The kernel’s decision tree evaluates permissions in this order:

1. **System shortcut:** A system principal receives full access across all objects.
2. **Main role aggregation:** All main role policies are combined via *permissive union*. If any main role permits an operation or object rule, the union allows it.
3. **Limiting role filtering:** If there are agent-specific limiting roles, they are converted into restrictive permissions—without row-level rules—and intersected with the main union.
4. **Final principal intersection:** The result is the intersection of the union of main roles and the limiting roles. If there are no limiting roles, the main union remains the base.
5. **Company access strategy:** If a company object exists, company access is attached with capability flags, relation-hop availability, overlay/gate feature flags, principal scope, and resolved role permissions.
6. **Field-mask post-processing:** Disabled object/field actions, morph-type propagation, and per-row-rule masks are applied last.

```mermaid
flowchart TN
  Start(["Compute context records permissions"]) --> CheckSystem{"Is system principal?"}
  CheckSystem -->|Yes| FullAccess["Full access + company strategy"]
  CheckSystem -->|No| LoadMain["Resolve main role ids"]
  LoadMain --> EmptyMain{"Any main roles?"}
  EmptyMain -->|No| FallbackRoles["Fall back to all resolved role ids"]
  FallbackRoles --> ComputeUnion["Compute union across roles"]
  EmptyMain --> ComputeUnion
  ComputeUnion --> Limiting{"Any limiting roles?"}
  Limiting -->|No| AttachCompany["Attach company access"]
  Limiting --> ComputeLimiting["Intersection across limiting roles<br/>(rules cleared)"]
  ComputeLimiting --> Intersect["Intersect main union with limiting result"]
  Intersect --> AttachCompany
  AttachCompany --> ApplyMasks["Apply disabled actions and field masks"]
  ApplyMasks --> Done(["RoleRecordsPermissions"])
  FullAccess --> Done
```

**Diagram sources**
- [kernel.rs:435-546](file://rust/crates/server/src/permissions/kernel.rs#L435-L546)
- [kernel.rs:271-379](file://rust/crates/server/src/permissions/kernel.rs#L271-L379)
- [model.rs:300-420](file://rust/crates/server/src/permissions/model.rs#L300-L420)
- [restrict.rs:13-136](file://rust/crates/server/src/permissions/restrict.rs#L13-L136)

Important precedence behaviors:

- **Object-wide access wins over criteria.** `access_source` returns `AllRecords` when the object-level flag allows the operation, even if row-level criteria also exist.
- **Criteria-only read still triggers row filters.** If object-level read is denied but a row-level rule permits read, the source is `Criteria`.
- **Denied path requires explicit access.** Without object-level or row-level allow rules, access is `Denied`.
- **Creating is currently mapped to updating unless explicitly enabled.** This comes from the enforced-operation transformation rather than the precedence logic itself.
- **Pending workspaces receive no roles.** Principal resolution returns an empty-context result for workspaces whose activation status is `PENDING_CREATION` or `ONGOING_CREATION`, so later evaluation falls back to denying or relying solely on the system shortcut.

**Section sources**
- [kernel.rs:271-546](file://rust/crates/server/src/permissions/kernel.rs#L271-L546)
- [model.rs:200-420](file://rust/crates/server/src/permissions/model.rs#L200-L420)
- [context.rs:124-188](file://rust/crates/server/src/permissions/context.rs#L124-L188)
- [context.rs:287-371](file://rust/crates/server/src/permissions/context.rs#L287-L371)

### Row-Level Security Integration
RLS integration is implemented in the query runner rather than inside the kernel’s role merge logic. This separation lets the kernel remain a policy-to-permissions compiler while the runner translates those permissions into execution constraints.

For a normal read:

1. The permission validator ensures the object-level read is allowed or scoped to criteria.
2. If the principal lacks object-wide read access, the RLS compiler extracts applicable row-level rules.
3. If no rule permits the requested operation, RLS emits an unsatisfiable filter.
4. If an accessible rule exists, RLS compiles predicates and/or access-group membership checks into SQL.
5. Company overlay objects are short-circuited when overlays are explicitly denied for the requesting entity.

For writes:

- The same precedence model applies, but write operations are validated and compiled separately. Access-group filters are added for company-related writes when enabled.
- RLS predicates derived from row-level rules are rendered as SQL conditions rather than enforced solely at the application level.

```mermaid
flowchart TL
  Req["Read request"] --> CheckObj["Object-level read allowed?"]
  CheckObj -->|Yes| NoRls["Skip RLS filter"]
  CheckObj -->|No| HasRule{"Any row-level rule permits read?"}
  HasRule -->|No| Deny["Deny access"]
  HasRule -->|Yes| Compile["Compile predicates and access-group filters"]
  Compile --> SqlFilter["Inject WHERE condition(s)"]
  SqlFilter --> Rows["Return filtered rows"]
  NoRls --> Rows
  Deny --> Fail["Raise permission-denied error"]
```

**Diagram sources**
- [rls.rs:24-74](file://rust/crates/server/src/query/runner/rls.rs#L24-L74)
- [rls.rs:76-165](file://rust/crates/server/src/query/runner/rls.rs#L76-L165)
- [permissions.rs:16-59](file://rust/crates/server/src/query/runner/permissions.rs#L16-L59)

**Section sources**
- [rls.rs:24-2085](file://rust/crates/server/src/query/runner/rls.rs#L24-L2085)
- [permissions.rs:16-141](file://rust/crates/server/src/query/runner/permissions.rs#L16-L141)

### Field-Level Restrictions and Morph Propagation
Field restrictions are computed in two stages:

1. **Explicit field permissions** disable read/update on specific fields when their boolean flags are false.
2. **Disabled actions** on fields and objects remove broader capabilities.

Additionally:

- Label identifier fields are handled specially: disallowing read of a label field disables update instead of marking it completely unreadable, because clients may need the label to function correctly.
- Morph relations propagate restrictions from a head field to its typed targets. Reading or writing the head propagates to the corresponding target fields.
- Restrictions expand until no new masks appear.

These masks are then attached to each object’s permissions, producing final `unreadable_fields` and `uneditable_fields` lists that feed the query validator and serialization layer.

```mermaid
flowchart TR
  Start["Field and object policies"] --> CollectRules["Collect field permissions + disabled actions"]
  CollectRules --> BuildMasks["Build per-object unreadable/uneditable masks"]
  BuildMasks --> ExpandMorph{"Has morph head?"}
  ExpandMorph -->|Yes| Propagate["Propagate masks to all morph targets"]
  ExpandMorph -->|No| Assign["Assign masks to object permissions"]
  Propagate --> LoopCheck{"More changes?"}
  LoopCheck -->|Yes| ExpandMorph
  LoopCheck -->|No| Assign
  Assign --> Final["ObjectRecordsPermissions updated"]
```

**Diagram sources**
- [restrict.rs:13-215](file://rust/crates/server/src/permissions/restrict.rs#L13-L215)
- [kernel.rs:221-270](file://rust/crates/server/src/permissions/kernel.rs#L221-L270)

**Section sources**
- [restrict.rs:13-332](file://rust/crates/server/src/permissions/restrict.rs#L13-L332)
- [kernel.rs:221-270](file://rust/crates/server/src/permissions/kernel.rs#L221-L270)

### Query Validator Integration
The query runner uses the kernel to gate requests:

| Phase | Validation performed |
|---|---|
| Read selection | Verifies the object-level read operation; skips additional field validation if the runner will already mask unreadable fields. |
| Named field read | Validates selected field names against unreadable-field masks. |
| Filter and ordering values | Rejects expressions that reference unreadable fields. |
| Write | Validates the operation and field-level read/update permissions against updated fields and returned fields. |

When company overlays are explicitly denied, reads fail early. Otherwise, readable object and field restrictions are extracted from `RoleRecordsPermissions` and translated into runtime errors.

```mermaid
flowchart LR
  Request["Runner input"] --> CompanyGate{"Company overlay denied?"}
  CompanyGate -->|Yes| Err["Permission denied"]
  CompanyGate -->|No| OpCheck["Assert operation allowed"]
  OpCheck --> FieldMaskCheck{"Should runner mask unreadable fields?"}
  FieldMaskCheck -->|Yes| Ok("Allow query")
  FieldMaskCheck -->|No| ValidateFields["Validate selected/updated/filter fields"]
  ValidateFields --> Allowed{"All fields allowed?"}
  Allowed -->|Yes| Ok
  Allowed -->|No| Err
```

**Diagram sources**
- [permissions.rs:16-141](file://rust/crates/server/src/query/runner/permissions.rs#L16-L141)
- [permissions.rs:142-231](file://rust/crates/server/src/query/runner/permissions.rs#L142-L231)

**Section sources**
- [permissions.rs:1-231](file://rust/crates/server/src/query/runner/permissions.rs#L1-L231)

### Event-Driven Notification and Audit Integration
Authorization-related events are serialized through an event payload builder. Record events capture action, object name, record identifier, properties, user identifiers, and associated query IDs. Metadata events and queue job events are carried alongside.

Permission ACL broadcasting converts database-side role-grant and role-target rows into a `PermissionFlagAcl`, which maps permission-flag names to the set of targeted workspace member IDs. Granting rules respect:

- Explicit `permissionFlag` entries tied to a role.
- Tool flags being granted when the role has “access all tools.”
- Non-tool flags being granted when the role has “update all settings.”

Audit integration is centered on recording what changed and who caused it. The event payload carries `userId` and `workspaceMemberId`, making it possible to correlate permission-sensitive mutations with the requesting principal.

```mermaid
sequenceDiagram
  participant Mutation as "Record Mutation"
  participant Kernel as "Permission Evaluator"
  participant Events as "ACL + Payload Builder"
  participant Stream as "Event Stream"

  Mutation->>Kernel: "Authorize and execute"
  Kernel-->>Mutation: "Authorized state"
  Mutation->>Events: "Create RecordEvent"
  Events->>Events: "Serialize payload"
  Events->>Stream: "Broadcast to subscribers"
```

**Diagram sources**
- [acl.rs:39-172](file://rust/crates/server/src/events/acl.rs#L39-L172)
- [payload.rs:104-180](file://rust/crates/server/src/events/payload.rs#L104-L180)

**Section sources**
- [acl.rs:1-261](file://rust/crates/server/src/events/acl.rs#L1-L261)
- [payload.rs:1-214](file://rust/crates/server/src/events/payload.rs#L1-L214)

## Dependency Analysis
The following diagram summarizes the strongest structural dependencies in the permission kernel and its surrounding modules.

```mermaid
graph RL
  Settings["settings.rs"] --> Kernel["kernel.rs"]
  Context["context.rs"] --> Loader["loader.rs"]
  Loader --> Kernel
  Model["model.rs"] --> Kernel
  Kernel --> Model
  Restrict["restrict.rs"] --> Kernel
  Mod["mod.rs"] --> Loader
  Mod --> Kernel
  Mod --> Settings
  RunnerPerm["query/runner/permissions.rs"] --> Mod
  RunnerPerm --> Kernel
  Rls["query/runner/rls.rs"] --> Model
  Events["events/acl.rs + payload.rs"] --> RunnerPerm
```

**Diagram sources**
- [settings.rs:1-80](file://rust/crates/server/src/permissions/settings.rs#L1-L80)
- [context.rs:9-60](file://rust/crates/server/src/permissions/context.rs#L9-L60)
- [loader.rs:136-213](file://rust/crates/server/src/permissions/loader.rs#L136-L213)
- [kernel.rs:435-546](file://rust/crates/server/src/permissions/kernel.rs#L435-L546)
- [permissions.rs:16-59](file://rust/crates/server/src/query/runner/permissions.rs#L16-L59)
- [rls.rs:24-74](file://rust/crates/server/src/query/runner/rls.rs#L24-L74)
- [acl.rs:39-83](file://rust/crates/server/src/events/acl.rs#L39-L83)
- [payload.rs:104-148](file://rust/crates/server/src/events/payload.rs#L104-L148)

Observations:

- Coupling between `kernel.rs` and `model.rs` is high because the kernel transforms raw models into evaluated permissions.
- `loader.rs` is intentionally data-centric; most policy logic lives in `kernel.rs` and `restrict.rs`.
- The query runner depends on the kernel’s public APIs rather than on database loading directly.
- Errors are centralized in `error.rs` so REST and GraphQL error shape conversion does not duplicate code paths.
- Event integration is orthogonal: permission decisions drive mutations, and mutations publish events rather than the kernel publishing audit entries directly.
- `context.rs` owns the only place that binds request identity to `core.roleTarget`; neither `loader.rs` nor `kernel.rs` should assume ownership of principal identity anymore.

Potential circular or tightly coupled risks:

- `settings.rs` calls back into the kernel through `compute_context_records_permissions`. This is acceptable because it composes higher-level auth responses around the kernel result, but callers should avoid recursive invocation loops.
- `rls.rs` reads `RoleRecordsPermissions` directly. Any change to field naming or structure there should be reflected consistently in both loader and kernel consumers.

**Section sources**
- [kernel.rs:200-546](file://rust/crates/server/src/permissions/kernel.rs#L200-L546)
- [loader.rs:136-486](file://rust/crates/server/src/permissions/loader.rs#L136-L486)
- [permissions.rs:1-231](file://rust/crates/server/src/query/runner/permissions.rs#L1-L231)
- [rls.rs:24-2085](file://rust/crates/server/src/query/runner/rls.rs#L24-L2085)
- [error.rs:1-264](file://rust/crates/server/src/permissions/error.rs#L1-L264)

## Performance Considerations

### LRU Cache Design
The cache uses:

- A hashmap keyed by `(workspace_id, cache_version)` for O(1) lookup/insert.
- A deque for LRU tracking.
- A saturating version counter per workspace for efficient invalidation.

Expected performance characteristics:

- Read hit: O(1).
- Insert with typical eviction cost: O(1) amortized, plus bounded eviction loop up to capacity.
- Invalidation: O(n) over the number of entries retained; however, HashMap retains preserve non-evicted entries efficiently.

Optimization opportunities:

- Replace the O(k) deque search in `touch` with a linked-hash structure backed by index handles if hot-path tracing shows frequent re-touches of cached entries.
- Consider concurrent-read-friendly architecture by sharding the cache by workspace prefix or using read-write locks, because the current design holds a process-wide mutex around state mutations.
- Add cache-miss and cache-hit counters per workspace to validate whether the 256-capacity bound matches workload diversity.

### Database Loading Cost
A fresh load performs several queries per workspace:

- Roles
- Object permissions
- Field permissions
- Row-level rules
- Row-level predicates
- Predicate groups
- Permission flags
- Feature flags
- Object order

Optimization opportunities:

- Combine related lookups into partitioned batches when safe.
- Use indexed joins and covering indexes on foreign keys such as `roleId`, `objectMetadataId`, and `workspaceId`.
- Pre-materialize frequently read subsets such as active roles and enabled feature flags for high-throughput tenants.

### Role Assignment Cost
Principal role resolution introduced extra queries outside the permission-set loader:

| Lookup | Principal category |
|---|---|
| User workspace normalization | Workspace members without a direct `workspace_member_id` |
| Member role target lookup | Members |
| Agent-limiting role target lookup | Agents |
| Application principal role lookup | Applications |
| Workspace activation-status check | All workspace members |

Because `PermissionsContext::load` runs before workspace permission loading, the main cost is additional round trips during context construction, especially for members without a direct member-ID token.

Optimization opportunities:

- Coalesce identity normalization and role assignment into fewer batched queries when a caller expects many permission evaluations in the same request.
- Short-circuit `workspace_is_pending_activation` for already-authenticated sessions when the workspace lifecycle guarantees do not require repeated scans.
- Consider indexing `core.roleTarget` on composite keys `(workspaceId, userId/userWorkspaceId/apiKeyId/agentId/targetApplicationId)`.

### Kernel Computation Cost
Per-request evaluation computes unions and intersections across roles and applies field masks. Complexity grows with:

- Number of roles assigned to a principal.
- Number of objects.
- Number of fields and morph targets.

Optimization opportunities:

- Memoize role-aggregated results when the same roles are queried repeatedly within a single request batch.
- Short-circuit field-morph expansion once stable.
- Avoid recomputing company access when context and workspace do not change.

**Section sources**
- [mod.rs:29-117](file://rust/crates/server/src/permissions/mod.rs#L29-L117)
- [loader.rs:200-486](file://rust/crates/server/src/permissions/loader.rs#L200-L486)
- [kernel.rs:271-546](file://rust/crates/server/src/permissions/kernel.rs#L271-L546)
- [model.rs:300-420](file://rust/crates/server/src/permissions/model.rs#L300-L420)
- [context.rs:61-205](file://rust/crates/server/src/permissions/context.rs#L61-L205)

## Troubleshooting Guide

### Common Failure Modes

| Symptom | Likely cause | Where to inspect |
|---|---|---|
| Request is rejected before any data is returned | Object-level operation denied by main/limiting role combination | `validate_operation_allowed`, `compute_context_records_permissions` |
| Query succeeds but returns no rows | Row-level rules exist but none permit the requested operation | RLS compiler output and `unsatisfiable_filter` path |
| Some fields are missing from response | Fields are in `unreadable_fields` | `restrict.rs` masks and `model.ObjectRecordsPermissions.unreadable_fields` |
| Filter or order-by rejects a field | Filter references an unreadable field | `validate_filter_value` |
| Workspace permission set appears stale | Cache version did not bump or mutation did not call invalidation | `PermissionCache.invalidate_workspace` |
| Agent can do nothing unexpectedly | Agent role IDs are placed into limiting roles and intersect, not unioned with main roles | `apply_agent_limiting`, `compute_limiting` branch |
| Create behaves like Update | Creation flag is disabled | `ObjectRecordsOperationType::enforced()` |
| Member cannot use any role after login | Role assignments were not created in `core.roleTarget` | `MEMBER_ROLE_TARGET_QUERY` |
| Request fails immediately for a newly created workspace | Workspace activation status is `PENDING_CREATION` or `ONGOING_CREATION` | `workspace_is_pending_activation` |
| Application acts without permissions | Application granted role is missing or OAuth-only without a `requestedRoleId` | `resolve_application_principal_role` |
| Agent-based limiting is unexpected | The same agent contributed both to main and limiting roles, narrowing the result | `apply_agent_limiting` and principal resolution |

### Debugging Failed Authorization Decisions

1. **Confirm principal identity.** Verify `principal_kind`, workspace identifiers, and whether the principal is a workspace member, API key, agent, or application.
   - File: [context.rs:9-60](file://rust/crates/server/src/permissions/context.rs#L9-L60)

2. **Check the canonical principal model.** Ensure `workspace_member_id`, `user_workspace_id`, `api_key_id`, `agent_id`, and `application_id` are populated according to the token type.
   - File: [context.rs:54-90](file://rust/crates/server/src/permissions/context.rs#L54-L90)

3. **Check role assignment in `core.roleTarget`.** Confirm that the correct principal identifier produced role rows:
   - Members: `(workspaceId, userWorkspaceId)`.
   - API keys: `(workspaceId, apiKeyId)`.
   - Agents: `(workspaceId, agentId)`.
   - Applications: `(workspaceId, targetApplicationId)` or workspace custom-application configuration.
   - File: [context.rs:201-249](file://rust/crates/server/src/permissions/context.rs#L201-L249)

4. **Trace the pending-workspace short-circuit.** Membership roles are intentionally empty for `PENDING_CREATION` and `ONGOING_CREATION` workspaces.
   - File: [context.rs:124-128](file://rust/crates/server/src/permissions/context.rs#L124-L128), [context.rs:287-304](file://rust/crates/server/src/permissions/context.rs#L287-L304)

5. **Inspect the workspace permission set.** Print role IDs, object permissions, field masks, row-level rules, and feature flags.
   - File: [loader.rs:200-486](file://rust/crates/server/src/permissions/loader.rs#L200-L486)

6. **Trace the precedence path.** Determine whether the principal is system, whether main union is sufficient, whether limiting roles shrink the result, and whether company access contributes.
   - File: [kernel.rs:435-546](file://rust/crates/server/src/permissions/kernel.rs#L435-L546)

7. **Validate field and action masks.** Ensure morph propagation did not unintentionally restrict unexpected targets.
   - File: [restrict.rs:13-215](file://rust/crates/server/src/permissions/restrict.rs#L13-L215)

8. **Examine query-layer rejection.** Distinguish object-level denial from field-level denial and from RLS-generated empty results.
   - File: [permissions.rs:16-231](file://rust/crates/server/src/query/runner/permissions.rs#L16-L231)

9. **Inspect RLS output.** For row-level issues, enable debug logging around the RLS compilation target to see the generated predicate or denial.
   - File: [rls.rs:24-74](file://rust/crates/server/src/query/runner/rls.rs#L24-L74)

10. **Verify error mapping.** Check whether `PermissionError` produces the expected REST status or GraphQL error kind.
    - File: [error.rs:155-264](file://rust/crates/server/src/permissions/error.rs#L155-L264)

### Optimizing Complex Permission Hierarchies

- Minimize overlapping main roles by consolidating permissions where possible. Unioning many roles multiplies object and field analysis cost.
- Keep limiting roles narrow and purpose-built. Every limiting role participates in an intersection pass.
- Prefer object-wide flags for high-throughput objects; criteria-only rules force the query layer to compile RLS predicates.
- Reduce excessive morph relationships with wide field masks because mask propagation can scan multiple target fields.
- Enable company access only when necessary, since it adds workspace-scoped access-group strategy construction.
- Keep feature flags aligned with intended defaults so the kernel does unnecessary work behind disabled gates.
- Assign roles centrally through `core.roleTarget` using consistent principal identifiers, avoiding ad hoc role assumptions in higher layers.

**Section sources**
- [context.rs:9-205](file://rust/crates/server/src/permissions/context.rs#L9-L205)
- [context.rs:201-371](file://rust/crates/server/src/permissions/context.rs#L201-L371)
- [loader.rs:200-486](file://rust/crates/server/src/permissions/loader.rs#L200-L486)
- [kernel.rs:271-546](file://rust/crates/server/src/permissions/kernel.rs#L271-L546)
- [restrict.rs:13-332](file://rust/crates/server/src/permissions/restrict.rs#L13-L332)
- [permissions.rs:1-231](file://rust/crates/server/src/query/runner/permissions.rs#L1-L231)
- [rls.rs:24-2085](file://rust/crates/server/src/query/runner/rls.rs#L24-L2085)
- [error.rs:155-264](file://rust/crates/server/src/permissions/error.rs#L155-L264)

## Conclusion
Nudge’s permission kernel separates policy loading, role merging, and execution-time enforcement into clear layers:

- The model and loader collect workspace configuration and roles.
- The context layer owns canonical principal identity and resolves all role assignments from `core.roleTarget`, cleanly separating main, agent-limiting, and application-granted roles.
- The kernel applies a transparent precedence model: permissive union for main roles, restrictive intersection with limiting roles, company-access augmentation, and final field-action masking.
- The query runner enforces object and field access and compiles row-level permissions into SQL, denying access only after all evaluation paths have been checked.
- The LRU cache speeds repeated evaluations of the same workspace snapshot and uses a monotonic version for clean invalidation.
- Audit and event serialization remain decoupled, enabling consistent publication of record changes and permission-affecting events without embedding auditing responsibilities inside the evaluator.

The design provides strong foundations for expanding custom policy implementations while preserving deterministic, traceable authorization decisions across workspace, object, field, and row scopes—and ensuring that principal-to-role binding stays in one authoritative location rather than scattered across member records and legacy lookup paths.