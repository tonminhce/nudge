# Role-Based Access Control (RBAC)

<cite>
**Referenced Files in This Document**
- [permissions.md](file://rust/research/permissions.md)
- [auth-permissions.md](file://rust/research/auth-permissions.md)
- [data-model.md](file://rust/research/data-model.md)
- [mod.rs](file://rust/crates/server/src/permissions/mod.rs)
- [model.rs](file://rust/crates/server/src/permissions/model.rs)
- [context.rs](file://rust/crates/server/src/permissions/context.rs)
- [kernel.rs](file://rust/crates/server/src/permissions/kernel.rs)
- [loader.rs](file://rust/crates/server/src/permissions/loader.rs)
- [restrict.rs](file://rust/crates/server/src/permissions/restrict.rs)
- [access_group.rs](file://rust/crates/server/src/permissions/access_group.rs)
- [settings.rs](file://rust/crates/server/src/permissions/settings.rs)
- [permissions.rs](file://rust/crates/server/src/query/runner/permissions.rs)
- [permissions.rs](file://rust/crates/server/src/standard_objects/permissions.rs)
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
- [api.rs](file://rust/crates/server/src/metadata/api.rs)
</cite>

## Table of Contents
1. Introduction
2. Project Structure
3. Core Components
4. Architecture Overview
5. Detailed Component Analysis
6. Row-Level Security and Metadata Authentication Boundaries
7. Dependency Analysis
8. Performance Considerations
9. Troubleshooting Guide
10. Conclusion
11. Appendices

## Introduction
This document explains Nudge’s role-based access control system as implemented in the Rust server under `crates/server/src/permissions`. It describes how permissions are loaded, how roles map to workspace membership, how object and field permissions are enforced, how row-level rules and access groups participate in record access, and how the query runner enforces these decisions before data reaches the client.

Nudge’s RBAC is derived from Twenty CRM’s v2.61 authorization model and has been ported into Rust. The core concepts — roles, targets, permission flags, per-object and per-field permissions, disabled actions, row-level predicates, access groups, and record sharing — remain consistent with the documented upstream design, while the runtime enforcement path in Nudge focuses on the self-hosted CC-equivalent feature set and leaves enterprise-gated behavior behind its corresponding feature checks.

An important authentication boundary for metadata operations is that a bearer token without any value is not treated as authenticated. Empty `Authorization: Bearer ` requests therefore fail credential checks earlier than ordinary authenticated calls would, which affects whether anonymous validation feedback is returned or credentials are required before suggestion-aware output is considered safe.

## Project Structure
The RBAC implementation lives primarily in `rust/crates/server/src/permissions`, with supporting pieces in the query runner, standard objects catalog, authentication layer, and metadata entry points:

- **Model**: Data structures for roles, permission flags, object and field permission definitions, row-level rule shapes, and aggregated workspace permissions.
- **Context**: Resolution of the authenticated principal (user workspace member, API key, agent, application, or system), loading of associated role IDs from `core.roleTarget`.
- **Loader**: SQL-backed loading of a complete `WorkspacePermissionSet` plus an in-process LRU `PermissionCache`.
- **Kernel**: Computation of `RoleRecordsPermissions` across all flat objects, including special handling for `workflowRun`, `workspaceMember`, AI-related flags, and disabled actions.
- **Restrictor**: Field masks produced by explicit field permissions, object-level disabled action flags, and morph relationships.
- **Access Group Engine**: Materialized company-linked access group strategy that can produce access-group conditions for efficient row filtering where enabled.
- **Settings**: High-level APIs used by REST/GraphQL handlers, combining context, cache-aware loading, metadata maps, access-group preparation, and serialized response shape.
- **Query Runner Gate**: Final validation of object operations and field selection/order/filter exposure against computed permissions.
- **Standard Objects**: Persistence tables for `accessGroup` and `recordShare`, created at workspace schema bootstrap.
- **Metadata HTTP Boundary**: GraphQL endpoint gating that validates request roots, public visibility, credential presence, and whether validation errors may include richer hints when no valid bearer token is present.

```mermaid
graph TB
  subgraph "Auth Layer"
    Auth["Auth Context<br/>User / API Key / Agent"]
  end

  subgraph "Metadata Endpoint"
    Router["Metadata Router"]
    RootFilter["Public Metadata Roots"]
    CredentialCheck{"Has non-empty Bearer token?"}
  end

  subgraph "Permissions Layer"
    Context["PermissionsContext<br/>role resolution"]
    Loader["Permission Set Loader"]
    Cache["PermissionCache<br/>LRU + versioning"]
    Kernel["Role Permission Kernel"]
    Restrict["Field Mask Restrictor"]
    AG["Access Group Strategy"]
  end

  subgraph "Persistence"
    DB["Postgres `core` Schema<br/>roles, targets,<br/>object/field permissions,<br/>row-level predicates"]
  end

  subgraph "Query Runner"
    Runner["Runner Permission Gate"]
  end

  subgraph "Workspace"
    WorkspaceSchema["Workspace Schema Tables"]
  end

  Auth --> Context
  Router --> RootFilter
  RootFilter --> CredentialCheck
  CredentialCheck --> Context
  Context --> Loader
  Loader --> Cache
  Loader --> DB
  Kernel --> WorkspaceSchema
  Restrict --> Kernel
  Runner --> Kernel
  Runner --> AG
  AG --> WorkspaceSchema
```

**Diagram sources**
- [context.rs:1-120](file://rust/crates/server/src/permissions/context.rs#L1-L120)
- [loader.rs:1-120](file://rust/crates/server/src/permissions/loader.rs#L1-L120)
- [kernel.rs:1-120](file://rust/crates/server/src/permissions/kernel.rs#L1-L120)
- [restrict.rs:1-120](file://rust/crates/server/src/permissions/restrict.rs#L1-L120)
- [access_group.rs:1-120](file://rust/crates/server/src/permissions/access_group.rs#L1-L120)
- [permissions.rs:1-80](file://rust/crates/server/src/query/runner/permissions.rs#L1-L80)
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)
- [api.rs:140-240](file://rust/crates/server/src/metadata/api.rs#L140-L240)
- [api.rs:656-668](file://rust/crates/server/src/metadata/api.rs#L656-L668)

**Section sources**
- [permissions.md:1-120](file://rust/research/permissions.md#L1-L120)
- [auth-permissions.md:1-120](file://rust/research/auth-permissions.md#L1-L120)
- [data-model.md:1-80](file://rust/research/data-model.md#L1-L80)
- [api.rs:140-240](file://rust/crates/server/src/metadata/api.rs#L140-L240)

## Core Components
### Role Definition Schema
A `RoleDefinition` represents the complete RBAC profile attached to a single role ID:

- **Identity and scope**
  - `id`
- **Global capabilities**
  - `can_update_all_settings`: enables privileged settings access.
  - `can_access_all_tools`: acts as a shortcut for tool-specific permission flags.
- **Default record posture**
  - `can_read_all_object_records`
  - `can_update_all_object_records`
  - `can_soft_delete_all_object_records`
  - `can_destroy_all_object_records`
  - `can_create_all_object_records`
- **Granular controls**
  - `permission_flags`: named capability keys such as security, workflows, SSO bypass, file upload/export, AI tools, layouts, billing, views, connected accounts, profile information, and private channel read.
  - `object_permissions`: per-object overrides allowing fine-tuned boolean overrides for create/read/update/soft-delete/destroy.
  - `field_permissions`: per-object-and-field overrides for reading or updating field values; each entry may also reference a row-level permission rule it participates in.
  - Row-level permission definitions:
    - `row_level_permission_rules`: per-object operation switches for a rule.
    - `row_level_permission_predicates`: individual predicates describing which records satisfy the rule.
    - `row_level_permission_predicate_groups`: optional logical grouping of predicates with parent-child nesting and logical operator.

The list of known permission flag keys is maintained explicitly, along with the subset interpreted as “tool” flags when `can_access_all_tools` is true; otherwise privileged global settings gate applies.

```mermaid
classDiagram
  class RoleDefinition {
    +uuid id
    +bool can_update_all_settings
    +bool can_access_all_tools
    +bool can_read_all_object_records
    +bool can_update_all_object_records
    +bool can_soft_delete_all_object_records
    +bool can_destroy_all_object_records
    +bool can_create_all_object_records
    +set permission_flags
    +map~uuid,ObjectPermissionDefinition~ object_permissions
    +list field_permissions
    +list row_level_permission_rules
    +list row_level_permission_predicates
    +list row_level_permission_predicate_groups
  }

  class ObjectPermissionDefinition {
    +uuid object_metadata_id
    +bool can_read_object_records?
    +bool can_update_object_records?
    +bool can_soft_delete_object_records?
    +bool can_destroy_object_records?
    +bool can_create_object_records?
  }

  class FieldPermissionDefinition {
    +uuid object_metadata_id
    +uuid field_metadata_id
    +bool can_read_field_value?
    +bool can_update_field_value?
    +uuid row_level_permission_rule_id?
  }

  class RowLevelPermissionRuleDefinition {
    +uuid id
    +uuid object_metadata_id
    +bool can_create_records
    +bool can_read_records
    +bool can_update_records
    +bool can_soft_delete_records
    +bool can_destroy_records
  }

  RoleDefinition --> ObjectPermissionDefinition : "has many"
  RoleDefinition --> FieldPermissionDefinition : "has many"
  RoleDefinition --> RowLevelPermissionRuleDefinition : "has many"
```

**Diagram sources**
- [model.rs:1-180](file://rust/crates/server/src/permissions/model.rs#L1-L180)

**Section sources**
- [model.rs:1-200](file://rust/crates/server/src/permissions/model.rs#L1-L200)

### Principal and Authentication Context
A `PermissionsContext` captures who is acting within a given workspace:

- Principal kinds: workspace member, API key, agent, application, and system.
- Resolved identifiers: user, user-workspace membership, workspace member, API key, agent, and application.
- Role resolution result:
  - `main_role_ids` for regular principals.
  - `limiting_role_ids` for agents, meaning their assigned roles narrow rather than broaden permissions.
  - A combined `role_ids()` view merges both sets, useful for computing union-derived flags.

Loading the context performs several steps:

1. Ensure `workspace_id` is present.
2. Resolve the effective `user_workspace_id` if missing.
3. Query `core.roleTarget` for non-system-side-effect roles assigned to the resolved target.
4. Fail fast when there is no valid authentication context.
5. Differentiate between agents (limiting roles) and other principals (main roles).

| Principal Kind | Source Column in `core.roleTarget` | Role Effect |
|---|---|---|
| Workspace Member | `userWorkspaceId` | Aggregates main roles |
| API Key | `apiKeyId` | Aggregates main roles |
| Agent | `agentId` | Assigns limiting roles |
| Application | `targetApplicationId` | Does not load roles through this path |
| System | Not applicable | Short-circuits with empty role lists |

```mermaid
flowchart TD
  Start(["Load PermissionsContext"]) --> CheckWorkspace["Validate workspace_id"]
  CheckWorkspace --> MissingWS{"Missing workspace?"}
  MissingWS -->|Yes| RejectNoContext["Reject: No authentication context"]
  MissingWS -->|No| ResolveMember["Resolve userWorkspaceId if needed"]
  ResolveMember --> MissingMember{"Missing user-workspace?"}
  MissingMember -->|Yes| RejectMissingMember["Reject: User workspace not found"]
  MissingMember -->|No| DetermineKind{"Principal kind"}
  DetermineKind -->|ApiKey| QueryKey["Query roleTarget by apiKeyId"]
  DetermineKind -->|Agent| QueryAgent["Query roleTarget by agentId<br/>→ limiting roles"]
  DetermineKind -->|WorkspaceMember| QueryMember["Query roleTarget by userWorkspaceId<br/>→ main roles"]
  DetermineKind -->|App| SkipRoles["Skip role loading"]
  DetermineKind -->|System| ReturnSystem["Return system context"]
  QueryKey --> LoadRoles["Aggregate role IDs"]
  QueryAgent --> LoadRoles
  QueryMember --> LoadRoles
  LoadRoles --> Complete(["Ready for permission computation"])
```

**Diagram sources**
- [context.rs:1-180](file://rust/crates/server/src/permissions/context.rs#L1-L180)

**Section sources**
- [context.rs:1-205](file://rust/crates/server/src/permissions/context.rs#L1-L205)

### Permission Flag Resolution
Flags follow a deliberate precedence:

1. Explicit role flag assignment takes precedence for general flags.
2. Tool-specific flags are satisfied when `can_access_all_tools` is true.
3. Other privileged settings flags are satisfied via `can_update_all_settings`.
4. The helper produces a normalized boolean map for every known flag key.
5. When exposing current-user workspace permissions, only granted flags are exposed to the caller.

The default `RoleDefinition::empty(...)` initialization zeroes every global capability and starts with empty flag, object, field, and row-level collections, so custom roles must be configured explicitly to obtain elevated behavior.

**Section sources**
- [settings.rs:1-120](file://rust/crates/server/src/permissions/settings.rs#L1-L120)
- [model.rs:1-40](file://rust/crates/server/src/permissions/model.rs#L1-L40)
- [model.rs:180-230](file://rust/crates/server/src/permissions/model.rs#L180-L230)

### Role Hierarchy and Inheritance
Nudge models role membership, not strict hierarchical inheritance:

- Roles themselves do not inherit fields by name from other roles.
- Each principal may have multiple roles.
- The kernel computes merged per-object permissions using role overrides and defaults.
- Agents receive their roles as *limiting*, so an agent cannot gain broader access than its own baseline allows unless additional system wiring grants it.

There is no direct code path showing a base-role-to-derived-role inheritance link. Instead, hierarchy is represented at runtime by composition: an Admin might have roles granting global read/update plus specific object overrides; an Editor might have fewer flags plus per-object edit permissions; a Viewer typically receives read-oriented object coverage and limited operational flags. Administrators configure these mappings through role-target bindings in `core.roleTarget`, and the loader resolves them during permission computation.

Therefore:

- **Composition replaces single-inheritance.** Multiple roles compose into effective permissions.
- **Limiting roles narrow behavior** for agents.
- **Flag aggregation unions granted capabilities**, especially when roles overlap.

The configuration surface for default roles and workspace application roles exists at the workspace level, indicating where administrators assign default role assignments.

```mermaid
flowchart TD
  Principals["Principal<br/>Main + Limiting Roles"] --> Aggregate["Effective Flags<br/>Union Across Main Roles"]
  Principal --> Aggregate
  Aggregate --> ObjectDecisions["Per-Object Permitted Operations"]
  ObjectDecisions --> FieldMasks["Field Masks<br/>Explicit Fields + Disabled Actions"]
  FieldMasks --> RecordAccess["Record-Level Access<br/>Plus Row-Level Rules"]
```

**Diagram sources**
- [kernel.rs:1-140](file://rust/crates/server/src/permissions/kernel.rs#L1-L140)
- [context.rs:70-180](file://rust/crates/server/src/permissions/context.rs#L70-L180)
- [restrict.rs:1-120](file://rust/crates/server/src/permissions/restrict.rs#L1-L120)

**Section sources**
- [context.rs:1-180](file://rust/crates/server/src/permissions/context.rs#L1-L180)
- [kernel.rs:1-200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)
- [workspace_lifecycle.rs:1-60](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1-L60)

### Permission Cascading Through Objects and Fields
Permission cascading proceeds through well-defined layers:

1. **Role defaults**: `*all_object_records` booleans define coarse-grained access to all objects.
2. **Object overrides**: `ObjectPermissionDefinition` entries selectively override those defaults per object.
3. **Disabled action propagation**:
   - Object metadata may declare disabled object operations; these remove corresponding capabilities even if granted by defaults.
   - Field metadata may declare disabled field operations; these remove field read or update capabilities unless the field is the object’s primary label identifier, in which case update denial is more conservative.
4. **Field permission overrides**: Explicit deny on field read or write creates a field mask. Morph targets propagate masks where appropriate.
5. **Row-level permissions**: Rules may attach field masks for unreadable and uneditable fields scoped to matched rows.
6. **Aggregation**: All restrictions merge, producing the final object’s permitted operations and masked fields.

This cascading ensures that fine-grained denials override broader grants without requiring manual negation everywhere.

```mermaid
flowchart TD
  Defaults["Role Default Object Abilities"] --> Overrides["Object-Specific Overrides"]
  Overrides --> DisabledObj["Object Disabled Actions"]
  DisabledObj --> FieldRules["Field Permission Denials"]
  FieldRules --> DisabledFields["Field Disabled Actions"]
  DisabledFields --> MorphPropagation["Morph Target Propagation"]
  MorphPropagation --> RLSMasks["Row-Level Rule Field Masks"]
  RLSMasks --> Result["Final Field Masks<br/>+ Record Capability Flags"]
```

**Diagram sources**
- [kernel.rs:1-120](file://rust/crates/server/src/permissions/kernel.rs#L1-L120)
- [restrict.rs:1-200](file://rust/crates/server/src/permissions/restrict.rs#L1-L200)

**Section sources**
- [restrict.rs:1-332](file://rust/crates/server/src/permissions/restrict.rs#L1-L332)
- [kernel.rs:120-200](file://rust/crates/server/src/permissions/kernel.rs#L120-L200)

### Standard Roles and Custom Role Creation
The documented default roles are:

- **Admin**
  - Expected to hold broad global capability flags, such as workspace administration, security, workflows, layouts, and possibly advanced tool flags.
  - Grants object-level read/update/delete/destroy defaults for business objects.
  - May assign lower-privileged roles to other members.
- **Editor**
  - Typically holds read-plus-update permissions for owned or team-scoped objects.
  - May lack workspace administration, billings, or deployment-focused flags.
- **Viewer**
  - Usually granted read access and minimal operational flags.
  - Cannot usually modify records, configurations, or sensitive workspace data.

Custom roles should start from a clear policy:

- Begin with the lowest globally dangerous privilege set.
- Grant object-level permissions only for the data the principal must see or touch.
- Add targeted field permissions instead of opening entire objects to editing.
- Avoid granting security-related flags unless absolutely required.
- Use workspace default roles sparingly; prefer explicit targets whenever organizational policies change over time.

The seed identity constants referenced in the workspace lifecycle indicate that default role identities exist so platform features can bootstrap baseline permissions. Custom roles should not mutate those canonical defaults but rather extend them through dedicated role definitions.

**Section sources**
- [auth-permissions.md:1-120](file://rust/research/auth-permissions.md#L1-L120)
- [workspace_lifecycle.rs:1-120](file://rust/crates/server/src/auth/workspace_lifecycle.rs#L1-L120)
- [permissions.md:1-60](file://rust/research/permissions.md#L1-L60)

### Organization Units, Workspaces, and Access Groups
A workspace provides one logical tenancy boundary, backed by its own PostgreSQL schema. Access control is primarily scoped to:

- Workspace-level roles and flags.
- Object- and field-level roles.
- Optional enterprise-grade mechanisms behind feature-flag checks.

Nudge implements workspace isolation through separate schemas while integrating the authorization engine at runtime. Enterprise-gated materialization around `_isPrivate`, `_accessGroupIds`, record sharing, and related-record paths is controlled by feature flags and licensing according to the research documentation.

`CompanyAccessStrategy` encapsulates one concrete access group evaluation path. Its readiness depends on feature flags such as access groups, row-level relation hops, private records, and record-level sharing. When enabled for workspace members without limiting roles, it supports a fast-path optimization that can avoid expensive repeated evaluations.

#### Access Group Types
| Type | Meaning |
|---|---|
| `ALL_RECORDS` | Unconditional access for the evaluated role/object combination. |
| `RLS_RULE` | Conditional access based on row-level rule shape and predicate evaluation. |
| `RLS_MEMBER_VALUE` | Rule value bound to a workspace member’s field value. |
| `RLS_LITERAL_VALUE` | Rule value bound to a concrete literal. |

#### Persistence for Access Groups and Sharing
Nudge’s standard object permissions layer bootstraps two important workspace-schema resources:

- `accessGroup`: materialized groups representing compact IDs and hash-based grouping for efficient evaluation.
- `recordShare`: record-level shares associating principals and access levels with specific records.

These tables are always created by the standard permissions DDL helper, enabling storage compatibility even when runtime enforcement behavior remains feature-flag gated.

```mermaid
erDiagram
  WORKSPACE_MEMBERS {
    uuid workspace_member_id PK
    string principal_kind
    uuid user_id
  }

  ROLES {
    uuid id PK
    string label
  }

  ROLE_TARGET {
    uuid id PK
    uuid workspace_id
    uuid role_id FK
    uuid user_workspace_id
    uuid api_key_id
    uuid agent_id
    uuid webhook_id
    uuid target_application_id
    bool is_system_side_effect
  }

  OBJECT_PERMISSION {
    uuid id PK
    uuid role_id FK
    uuid object_metadata_id
    bool can_read_object_records
    bool can_update_object_records
    bool can_soft_delete_object_records
    bool can_destroy_object_records
    bool can_create_object_records
  }

  FIELD_PERMISSION {
    uuid id PK
    uuid role_id FK
    uuid object_metadata_id
    uuid field_metadata_id
    bool can_read_field_value
    bool can_update_field_value
    uuid row_level_permission_rule_id
  }

  ACCESS_GROUP {
    uuid id PK
    uuid object_metadata_id
    enum type
    text rule_shape_hash
    array unreadable_field_ids
    jsonb member_field_values
    varchar value
    text group_hash
    int compact_id
  }

  RECORD_SHARE {
    uuid id PK
    uuid record_id
    uuid object_metadata_id
    uuid principal_id
    enum principal_type
    enum access_level
    enum row_cause
    uuid source_id
  }

  ROLES ||--o{ ROLE_TARGET : "assigned to"
  WORKSPACE_MEMBERS ||--o{ ROLE_TARGET : "member target"
  ROLES ||--o{ OBJECT_PERMISSION : "grants object access"
  ROLES ||--o{ FIELD_PERMISSION : "grants field access"
```

**Diagram sources**
- [context.rs:90-170](file://rust/crates/server/src/permissions/context.rs#L90-L170)
- [permissions.rs:1-160](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L160)
- [access_group.rs:120-260](file://rust/crates/server/src/permissions/access_group.rs#L120-L260)

**Section sources**
- [permissions.rs:1-200](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L200)
- [access_group.rs:1-200](file://rust/crates/server/src/permissions/access_group.rs#L1-L200)
- [permissions.md:100-180](file://rust/research/permissions.md#L100-L180)

### Bulk Permission Assignments and Dynamic Membership
The repository defines the data structures required for bulk role assignment because `core.roleTarget` supports assigning roles to user workspaces, API keys, agents, webhooks, or applications in a single table.

However, the RBAC module itself does not implement high-level mutation logic for bulk updates. Bulk creation is therefore best understood as:

- Preparing multiple target rows binding a single role or multiple roles to many principals.
- Using administrative tools or external automation to insert `core.roleTarget` rows.
- Invalidating the permission cache for the affected workspace so subsequent permission computations rebuild the effective set.

Dynamic membership is modeled by dynamic associations through `roleTarget`:

- Adding or removing a role assignment changes future permission resolution.
- For agents, new assignments affect limiting role sets.
- Because the cache is keyed by workspace and cache version, any state-changing operation that affects roles should increment the workspace cache version.

**Section sources**
- [context.rs:60-180](file://rust/crates/server/src/permissions/context.rs#L60-L180)
- [mod.rs:25-124](file://rust/crates/server/src/permissions/mod.rs#L25-L124)

## Architecture Overview
Nudge integrates RBAC at three major points:

1. **Request processing**: The request enters with an `AuthContext` carrying token type, user/workspace information, and principal identifiers.
2. **Permission computation**: The permissions layer constructs a workspace-wide permission set from persisted roles, object/field definitions, and row-level rules.
3. **Query execution**: The runner validates requested object operations and fields before permitting reads and mutations.

For metadata GraphQL endpoints, the request flow additionally validates selected roots, determines whether root fields are publicly served, treats empty bearer schemes as unauthenticated, and uses that decision to control whether validated error responses carry suggestions.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant MetadataRouter as "Metadata Router"
  participant Settings as "Permission Settings"
  participant Context as "PermissionsContext"
  participant Loader as "Permission Set Loader"
  participant Kernel as "Role Permission Kernel"
  participant Runner as "Query Runner Gate"

  Client->>MetadataRouter: "Authenticated GraphQL request"
  MetadataRouter->>MetadataRouter: "Validate root and visibility"
  MetadataRouter->>MetadataRouter: "Treat empty Bearer as anonymous"
  MetadataRouter->>Settings: "Fetch records permissions"
  Settings->>Context: "Load context and resolve roles"
  Context->>Loader: "Load workspace permission set"
  Loader->>Loader: "Check permission cache"
  Loader-->>Settings: "WorkspacePermissionSet"
  Settings->>Kernel: "Compute per-object + field permissions"
  Kernel-->>Settings: "RoleRecordsPermissions"
  Settings-->>MetadataRouter: "Effective permissions"
  MetadataRouter->>Runner: "Execute query"
  Runner->>Runner: "Validate object operation"
  Runner->>Runner: "Validate field selection / filter / order"
  Runner-->>Client: "Allowed results or permission error"
```

**Diagram sources**
- [settings.rs:60-140](file://rust/crates/server/src/permissions/settings.rs#L60-L140)
- [context.rs:40-180](file://rust/crates/server/src/permissions/context.rs#L40-L180)
- [loader.rs:120-200](file://rust/crates/server/src/permissions/loader.rs#L120-L200)
- [kernel.rs:1-160](file://rust/crates/server/src/permissions/kernel.rs#L1-L160)
- [permissions.rs:1-160](file://rust/crates/server/src/query/runner/permissions.rs#L1-L160)
- [api.rs:140-240](file://rust/crates/server/src/metadata/api.rs#L140-L240)
- [api.rs:656-668](file://rust/crates/server/src/metadata/api.rs#L656-L668)

**Section sources**
- [settings.rs:60-160](file://rust/crates/server/src/permissions/settings.rs#L60-L160)
- [query/runner/permissions.rs:1-200](file://rust/crates/server/src/query/runner/permissions.rs#L1-L200)
- [api.rs:140-240](file://rust/crates/server/src/metadata/api.rs#L140-L240)

## Detailed Component Analysis

### Permission Loading and Caching
The loader builds a `WorkspacePermissionSet`:

- Reads roles, object permissions, field permissions, feature flags, and row-level definitions.
- Converts database rows into domain model structures.
- Invokes the kernel to compute object and row-level record permissions.
- Caches the resulting workspace permission set.
- Uses `PermissionCache::invalidate_workspace` after mutating role/target or permission-state data.

The cache stores `WorkspacePermissionSet` instances keyed by `(workspace_id, cache_version)`. It uses an LRU strategy capped by `PERMISSION_CACHE_CAPACITY` and tracks monotonic workspace versions to force invalidation after writes.

```mermaid
flowchart TD
  Request["load_workspace_permission_set"] --> CacheCheck["Lookup by workspace + version"]
  CacheCheck --> Hit{"Cache hit?"}
  Hit -->|Yes| ReturnCached["Return cached set"]
  Hit -->|No| Build["Build permission set from DB"]
  Build --> KernelCall["Compute role-based permissions"]
  KernelCall --> Insert["Insert into LRU cache"]
  Insert --> ReturnFresh["Return fresh set"]
```

**Diagram sources**
- [loader.rs:120-200](file://rust/crates/server/src/permissions/loader.rs#L120-L200)
- [mod.rs:1-124](file://rust/crates/server/src/permissions/mod.rs#L1-L124)

**Section sources**
- [loader.rs:1-200](file://rust/crates/server/src/permissions/loader.rs#L1-L200)
- [mod.rs:1-124](file://rust/crates/server/src/permissions/mod.rs#L1-L124)

### Role Permission Kernel
The kernel computes:

- For every flattened object metadata:
  - Effective operation flags after applying object overrides and special-case handling.
  - Special handling for `workflowRun`, governed by workflow capability flags.
  - Special handling for `workspaceMember`, governed by workspace member capability flags.
  - Row-level permission contributions, serialized as rules, predicates, predicate groups, and field masks.
- Global aggregated capabilities for the full role, such as `can_read_all_records` and `can_read_some_records`.
- Disabled-action reduction applied after kernel computation.

Special objects like `workflowRun`, `workspaceMember`, and `agentChatThread` interact with AI or workspace capabilities and may override default behavior even when broader record permissions appear granted.

```mermaid
flowchart TD
  Role["RoleDefinition"] --> Objects["Iterate Flat Objects"]
  Objects --> ApplyOverrides["Apply Object Permission Overrides"]
  ApplyOverrides --> SpecialCases["Handle workflowRun,<br/>workspaceMember,<br/>agentChatThread"]
  SpecialCases --> RLS["Assemble Row-Level Rules<br/>+ Predicates + Groups"]
  RLS --> FieldMasks["Compute Unreadable / Uneditable Masks"]
  FieldMasks --> ObjectPerm["Build ObjectRecordsPermissions"]
  ObjectPerm --> Aggregate["Aggregate Role-Wide Capabilities"]
```

**Diagram sources**
- [kernel.rs:1-160](file://rust/crates/server/src/permissions/kernel.rs#L1-L160)

**Section sources**
- [kernel.rs:1-200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)

### Field Masking and Action Restrictions
Field masking handles nuanced denial cases:

- Explicit `canReadFieldValue = false` denies read exposure except for the object’s label identifier field.
- Explicit `canUpdateFieldValue = false` denies updates.
- Object disabled actions reduce record-level capabilities, including `can_read_some_records` where reads are denied.
- Field disabled actions similarly restrict read and update.
- Morph relationships expand restrictions to related target fields.
- Row-level rules add rule-scoped unreadable/uneditable masks.

This mechanism is essential for privacy-sensitive fields (such as internal notes, personal data, or secret-like metadata) and aligns with the research description that field-level permission enforcement is fully self-hostable.

**Section sources**
- [restrict.rs:1-332](file://rust/crates/server/src/permissions/restrict.rs#L1-L332)
- [kernel.rs:80-160](file://rust/crates/server/src/permissions/kernel.rs#L80-L160)

### Query Runner Enforcement
Every relevant read/write operation passes through the runner permission gate:

- **Read validation**
  - Enforces object-level read permission.
  - Honors unreadable field masks when selected columns would violate policy.
  - Validates filters and ordering expressions against unreadable fields, preventing accidental leakage through query construction.
- **Write validation**
  - Enforces object-level write operation permission.
  - Validates returned or selected field exposure against masks.
  - Verifies updated fields against permission requirements.

If company overlays are denied for an object, the runner rejects the operation early.

```mermaid
flowchart TD
  Enter["Runner Operation"] --> CompanyOverlayCheck{"Company overlay denied?"}
  CompanyOverlayCheck -->|Yes| Deny["Permission Denied"]
  CompanyOverlayCheck -->|No| GetPerm["Get effective permissions"]
  GetPerm --> NoPerm{"No permissions?"}
  NoPerm -->|Yes| AllowBypass["Allow without per-field check"]
  NoPerm -->|No| ValidateOp["Assert object operation allowed"]
  ValidateOp --> ReadOrWrite{"Operation kind?"}
  ReadOrWrite -->|Read| ValidateSelected["Validate selected columns<br/>and filters/order against unreadable fields"]
  ReadOrWrite -->|Write| ValidateUpdated["Validate updated and returned fields"]
  ValidateSelected --> Done["Proceed or deny"]
  ValidateUpdated --> Done
  AllowBypass --> Done
```

**Diagram sources**
- [permissions.rs:1-200](file://rust/crates/server/src/query/runner/permissions.rs#L1-L200)

**Section sources**
- [permissions.rs:1-231](file://rust/crates/server/src/query/runner/permissions.rs#L1-L231)

### Access Group Strategy and Row-Level Rules
Access groups provide scalable evaluation of complex row-level access criteria, especially when linked to organizational entities like companies. The access group strategy tracks:

- Whether the overall feature is enabled.
- Whether relation-hop evaluation is available.
- Whether overlays are denied for non-system principals.
- Whether a fast-path read is possible for workspace-member principals without limiting roles.

Type-based classification (`ALL_RECORDS`, `RLS_RULE`, `RLS_MEMBER_VALUE`, `RLS_LITERAL_VALUE`) supports deterministic evaluation paths. The persistence layer exposes the underlying storage, while the runtime strategy prepares data for efficient lookup and condition construction.

When enterprise features such as row-level rule creation or access-group propagation are disabled, Nudge follows documented degraded behavior: the permission pipeline may still carry row-level permission slots correctly, but rule creation remains gated through enterprise entitlement checks.

```mermaid
classDiagram
  class CompanyAccessStrategy {
    +uuid workspace_id
    +uuid company_object_id
    +permission_principal_kind principal_kind
    +uuid workspace_member_id?
    +list role_permissions
    +bool enabled
    +bool relation_hop_enabled
    +bool overlays_enabled
    +bool limiting_roles
    +denies_overlays() bool
    +can_fast_path_read() bool
  }

  class AccessGroupType {
    <<enum>>
    +ALL_RECORDS
    +RLS_RULE
    +RLS_MEMBER_VALUE
    +RLS_LITERAL_VALUE
    +as_str() string
  }

  class AccessGroupWithoutCompactId {
    +uuid object_metadata_id
    +AccessGroupType group_type
    +string rule_shape_hash
    +list unreadable_field_ids
    +jsonb member_field_values?
    +string value?
    +string group_hash
  }

  CompanyAccessStrategy --> AccessGroupType : "evaluates"
  CompanyAccessStrategy --> AccessGroupWithoutCompactId : "plans and uses"
```

**Diagram sources**
- [access_group.rs:1-180](file://rust/crates/server/src/permissions/access_group.rs#L1-L180)

**Section sources**
- [access_group.rs:1-200](file://rust/crates/server/src/permissions/access_group.rs#L1-L200)
- [permissions.md:60-140](file://rust/research/permissions.md#L60-L140)

## Row-Level Security and Metadata Authentication Boundaries
Row-level security in Nudge is expressed through per-object rules, predicates, grouped predicates, and field masks rather than a generic SQL-only hook. The RBAC module computes readable and writable masks and attaches rule-related metadata, while the query runner blocks unsafe use of unreadable fields. At the same time, the metadata HTTP boundary makes a stricter bearer-token determination about which callers should be treated as authenticated.

`has_bearer_token` inspects the `Authorization` header, requires the scheme prefix `Bearer `, and then returns `true` only if the remaining token portion is non-empty. Consequently, an empty bearer token is not authenticated. Any metadata root requiring credentials will treat that request as anonymous, and anonymous metadata endpoints do not receive the Do-you-mean suggestion stripping applied later for validated queries whose inputs are rejected.

```mermaid
flowchart TD
  Headers["HTTP Authorization Header"] --> Scheme["Strip 'Bearer ' prefix"]
  Scheme --> NonEmpty{"Remaining token non-empty?"}
  NonEmpty -->|Yes| Authenticated["Considered authenticated"]
  NonEmpty -->|No| Anonymous["Treated as anonymous"]
  Anonymous --> CredentialGatedRoots["Credential-gated roots require real credentials"]
  Anonymous --> ValidationErrors["Anonymous validation errors skip suggestion hiding"]
  Authenticated --> CredentialedPaths["Authenticated validation and role loading"]
```

**Diagram sources**
- [api.rs:656-668](file://rust/crates/server/src/metadata/api.rs#L656-L668)
- [api.rs:140-240](file://rust/crates/server/src/metadata/api.rs#L140-L240)

| Condition | Bearer Token Status | Metadata Behavior |
|---|---|---|
| Valid token supplied | Authenticated | Credentials are satisfied and role resolution proceeds afterward. |
| Empty `Authorization: Bearer ` | Anonymous | Credential-checking roots remain unauthenticated; error paths differ depending on whether the root is public. |
| Missing `Authorization` header | Anonymous | Same anonymous handling applies. |
| Public metadata root | Irrelevant to auth status | Served without credential checks after root selection. |

The practical implications are:

- Clients must supply meaningful bearer tokens when calling protected metadata roots, not merely a bearer scheme header.
- Endpoints returning sensitive workspace context, records, or validation surfaces behave more securely because malformed or empty credentials are not upgraded to authenticated sessions.
- Validation failures originating from anonymous or anonymous-treated requests may expose richer input-error detail, whereas authenticated requests can be subject to suggestion-hiding branches for selected validations.
- This bearer boundary sits alongside ordinary workspace-level RBAC checks: meeting the empty-token requirement is necessary for credential-required metadata roots, but full RBAC is still enforced inside the request handler, permissions loader, kernel, and runner.

**Section sources**
- [api.rs:140-240](file://rust/crates/server/src/metadata/api.rs#L140-L240)
- [api.rs:656-668](file://rust/crates/server/src/metadata/api.rs#L656-L668)

## Dependency Analysis
At the crate level, RBAC touches several subsystems:

- **Authentication middleware** supplies token and principal information.
- **Metadata service** supplies flat object and field metadata used to apply permissions against real object schemas.
- **State management** supplies the persistent connection pool and shared permission cache.
- **Query runner** calls the permission validators as part of record CRUD execution.
- **Standard objects** manage the underlying permission storage tables.

```mermaid
graph LR
  Auth["Auth Middleware"] --> PermContext["Permissions Context"]
  PermContext --> PermSettings["Permissions Settings"]
  PermSettings --> PermLoader["Permission Loader"]
  PermLoader --> Cache["Permission Cache"]
  PermSettings --> PermKernel["Permission Kernel"]
  PermKernel --> Runner["Query Runner"]
  State["AppState"] --> PermSettings
  Metadata["Flat Object & Field Metadata"] --> PermKernel
  DB["Core Database"] --> PermLoader
  StdObjects["Standard Permission Tables"] --> WorkspaceDB["Workspace Schema"]
  Runner --> WorkspaceDB
```

**Diagram sources**
- [context.rs:1-80](file://rust/crates/server/src/permissions/context.rs#L1-L80)
- [settings.rs:1-120](file://rust/crates/server/src/permissions/settings.rs#L1-L120)
- [loader.rs:1-120](file://rust/crates/server/src/permissions/loader.rs#L1-L120)
- [kernel.rs:1-60](file://rust/crates/server/src/permissions/kernel.rs#L1-L60)
- [permissions.rs:1-80](file://rust/crates/server/src/query/runner/permissions.rs#L1-L80)
- [permissions.rs:1-60](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L60)

**Section sources**
- [context.rs:1-120](file://rust/crates/server/src/permissions/context.rs#L1-L120)
- [settings.rs:1-120](file://rust/crates/server/src/permissions/settings.rs#L1-L120)
- [loader.rs:1-120](file://rust/crates/server/src/permissions/loader.rs#L1-L120)
- [kernel.rs:1-80](file://rust/crates/server/src/permissions/kernel.rs#L1-L80)
- [permissions.rs:1-120](file://rust/crates/server/src/query/runner/permissions.rs#L1-L120)
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)

## Performance Considerations
- **Cache keying by workspace version** prevents stale reads after role or permission mutations.
- **LRU eviction caps memory usage** at `PERMISSION_CACHE_CAPACITY`.
- **Fast-path optimizations** exist for workspace-member principals in access group evaluation when overlays are permitted and no limiting roles are present.
- **Compound indexes** on access group hash and rule shape fields reduce repeated scanning.
- **Field mask expansion through morph types** occurs once during permission computation; it is not recomputed per query.
- **Unreadable field validation** occurs both in the runner and earlier permission computation so that clients cannot infer restricted data through queries.
- **Empty bearer-token rejection** short-circuits credential-required metadata roots earlier than normal authenticated routes, avoiding unnecessary role loading for clearly unauthenticated requests.

Optimization recommendations aligned with the implementation include:

- Invalidate the workspace permission cache eagerly when roles or targets are changed.
- Prefer aggregate roles over overly granular per-field roles for common read-only users, reserving field-level masks for exceptional cases.
- Keep row-level predicate complexity focused on indexed or frequently filtered fields to support efficient condition rendering.
- Use explicit object-level disabled actions for sensitive objects rather than relying solely on global defaults.
- Audit tool-specific permission flags carefully because they can expose powerful functionality under `can_access_all_tools`.
- Treat empty bearer headers as unauthenticated in integration tests and production deployments to match the intended metadata gateway behavior.

**Section sources**
- [mod.rs:15-120](file://rust/crates/server/src/permissions/mod.rs#L15-L120)
- [access_group.rs:1-120](file://rust/crates/server/src/permissions/access_group.rs#L1-L120)
- [permissions.rs:1-160](file://rust/crates/server/src/query/runner/permissions.rs#L1-L160)
- [api.rs:656-668](file://rust/crates/server/src/metadata/api.rs#L656-L668)

## Troubleshooting Guide
Common RBAC issues and their likely causes:

| Symptom | Likely Cause | Recommended Investigation |
|---|---|---|
| Requests fail with “Entity performing the request does not have permission.” | Object-level operation denied by role defaults, overrides, disabled actions, or runner validation. | Check whether the principal has main roles for the workspace and verify object operation allowance. |
| Read succeeds but some fields are missing. | Field masks from explicit field permissions, disabled field actions, morph propagation, or row-level rules. | Inspect field-level role definitions and object field configuration. |
| Filters or ordering against sensitive fields are rejected. | Runner blocks use of unreadable fields in query construction. | Remove fields from filters/order and rely on backend-enforced visibility. |
| Agent lacks expected write ability. | Agent roles are treated as limiting roles. | Review agent target bindings and ensure baseline privileges are sufficient. |
| New role changes are not observed immediately. | Cached workspace permission set still active. | Invalidate the workspace cache version after role/target changes. |
| Row-level or private-record behavior differs from expected. | Feature flags or enterprise entitlements are disabled. | Verify access group, private records, record share, and relation-hop flags. |
| Audit log or workflow run access behaves unexpectedly. | Special-case object gating tied to workflows, AI, or workspace member permissions. | Check capability flags alongside object-specific overrides. |
| Protected metadata root rejects empty bearer headers. | `Authorization: Bearer ` without a token is not considered authenticated. | Supply a valid bearer token before invoking credential-required metadata roots. |
| Validation error response contains unexpected hints for anonymous callers. | Anonymity caused by empty bearer headers skips suggestion-stripping for selected validations. | Send proper credentials if the metadata root requires authentication, or expect richer anonymous-validation detail when anonymity is intentional. |

Error pathways commonly surface through:

- `PermissionError` variants raised during context loading or database queries.
- `AccessGroupError` converted into a permission error for access-group resolution failures.
- Runner-denied permission errors for final read/write/validation gates.
- Metadata-auth boundary rejections for credential-required roots receiving an empty bearer token.

**Section sources**
- [error.rs](file://rust/crates/server/src/permissions/error.rs)
- [context.rs:140-205](file://rust/crates/server/src/permissions/context.rs#L140-L205)
- [access_group.rs:180-320](file://rust/crates/server/src/permissions/access_group.rs#L180-L320)
- [permissions.rs:160-231](file://rust/crates/server/src/query/runner/permissions.rs#L160-L231)
- [api.rs:140-240](file://rust/crates/server/src/metadata/api.rs#L140-L240)
- [api.rs:656-668](file://rust/crates/server/src/metadata/api.rs#L656-L668)

## Conclusion
Nudge’s RBAC implements a layered, composition-based access model rooted in workspace, role, target, object, field, and row-level dimensions. Its core strengths include:

- Clear separation between principal identification, permission loading, role computation, and query enforcement.
- Fine-grained protection through object overrides, field masks, disabled action flags, and morph-aware restriction propagation.
- Scalability support via access group planning and caching strategies.
- Compatibility with the documented Twenty v2.61 architecture while exposing the CC-equivalent self-hosted feature set by default.
- A tighter metadata authentication boundary that treats empty bearer tokens as unauthenticated, preventing accidental upgrades from anonymous requests to authenticated sessions.

Operational guidance should emphasize minimal principle, explicit role definitions, careful tool-flag governance, cache-aware mutations, disciplined row-level rules, and correct bearer-token usage for credential-gated metadata roots.

[No sources needed since this section summarizes without analyzing specific files]

## Appendices

### Appendix A: Practical Team-Based Access Control Example
- Create an **Admin** role for workspace operators, holding broad flags.
- Create an **Editor** role with object-level read/update permissions for customer or project objects.
- Create a **Viewer** role with read-only object permissions.
- Assign users through `core.roleTarget`, choosing workspace membership as the target.
- Apply specialized field masks for sensitive customer data.
- Use object-disabled actions for audit-sensitive systems unless a workflow capability explicitly requires modification.

### Appendix B: Department-Level Isolation
- Define departments as organizational units.
- Map each department to specific roles and targeted row-level rules.
- Use row-level rules bound to department-representative fields where supported.
- Combine with access group strategies when company- or account-scoped visibility is required.
- Keep cross-department access minimal by avoiding shared object-level read-all privileges.

### Appendix C: Contractor Access With Time-Limited Permissions
- Create a contractor-specific role or reuse a restrictive role.
- Bind contractors temporarily through `core.roleTarget`.
- Treat removal of the binding as the expiration event.
- Invalidate the workspace permission cache after deletion.
- Monitor audit activity and revoke API keys or agent bindings separately if long-lived credentials were issued.

**Section sources**
- [model.rs:1-200](file://rust/crates/server/src/permissions/model.rs#L1-L200)
- [context.rs:60-180](file://rust/crates/server/src/permissions/context.rs#L60-L180)
- [loader.rs:120-200](file://rust/crates/server/src/permissions/loader.rs#L120-L200)
- [access_group.rs:1-200](file://rust/crates/server/src/permissions/access_group.rs#L1-L200)
- [api.rs:656-668](file://rust/crates/server/src/metadata/api.rs#L656-L668)