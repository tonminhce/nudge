# Permission System

<cite>
**Referenced Files in This Document**
- [permissions.md](file://rust/research/permissions.md)
- [auth-permissions.md](file://rust/research/auth-permissions.md)
- [mod.rs](file://rust/crates/server/src/permissions/mod.rs)
- [kernel.rs](file://rust/crates/server/src/permissions/kernel.rs)
- [context.rs](file://rust/crates/server/src/permissions/context.rs)
- [model.rs](file://rust/crates/server/src/permissions/model.rs)
- [loader.rs](file://rust/crates/server/src/permissions/loader.rs)
- [settings.rs](file://rust/crates/server/src/permissions/settings.rs)
- [restrict.rs](file://rust/crates/server/src/permissions/restrict.rs)
- [validate.rs](file://rust/crates/server/src/permissions/validate.rs)
- [error.rs](file://rust/crates/server/src/permissions/error.rs)
- [access_group.rs](file://rust/crates/server/src/permissions/access_group.rs)
- [permissions.rs](file://rust/crates/server/src/standard_objects/permissions.rs)
- [runner_permissions.rs](file://rust/crates/server/src/query/runner/permissions.rs)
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
10. [Appendices](#appendices)

## Introduction

Nudge implements a hierarchical, role-based permission system with fine-grained controls over objects, fields, row-level predicates, and access groups. At the request level, authentication middleware extracts an identity; the permissions subsystem resolves that identity to main roles and optional limiting roles within a workspace, loads permission metadata, computes the effective access decision, applies field masks or query restrictions, and finally enforces per-field validation before data is returned or mutations are executed.

The system supports:

- **Role-based access control (RBAC):** roles define settings, tools, record-level object permissions, field-level read/update restrictions, feature flags, and row-level permission rules.
- **Principal hierarchy:** principal kinds include workspace members, API keys, agents, applications, and system actors. Agents are resolved as limiting roles rather than regular grants.
- **Object-level permissions:** create/read/update/soft-delete/destroy permissions per custom or standard object.
- **Field-level permissions:** independent controls for reading and updating specific fields.
- **Row-level security policies:** predicate trees scoped to objects, optionally grouped with logical operators and per-group operation gates.
- **Access group materialization:** compact group identifiers are computed from rules and principal context and attached to rows through `_accessGroupIds`, enabling efficient filtered queries when feature flags permit.
- **Permission context propagation:** contexts travel from authentication through metadata loading, kernel evaluation, runner validation, and row-access restriction building.
- **Query-time enforcement:** the query runner denies operations against inaccessible objects or fields, allows unreadable/unneditable columns to be hidden when masking is enabled, and builds RLS or access-group filters at execution time.

## Project Structure

The permission system lives primarily under `crates/server/src/permissions/` and integrates with query runners, workspace migration schema definitions, and authentication/metadata services.

```mermaid
graph TB
    Auth["Authentication Middleware<br/>AuthContext"] --> Context["PermissionsContext Loader"]
    Context --> Settings["Settings & Public APIs"]
    Context --> Loader["Workspace Permission Set Loader"]
    Settings --> Kernel["Permission Kernel"]
    Loader --> Kernel
    Kernel --> Restrict["Field Mask Builder"]
    Settings --> AccessGroup["Access Group Preparer"]
    AccessGroup --> Runner["Query Runner"]
    Kernel --> Validator["Field Validator"]
    Validator --> Runner
    StandardObjects["Standard Objects: Permission Storage"] --> AccessGroup
    Runner --> Database["PostgreSQL Workspace Tables"]
```

**Diagram sources**
- [context.rs:9-71](file://rust/crates/server/src/permissions/context.rs#L9-L71)
- [loader.rs:1-43](file://rust/crates/server/src/permissions/loader.rs#L1-L43)
- [settings.rs:40-87](file://rust/crates/server/src/permissions/settings.rs#L40-L87)
- [kernel.rs:1-28](file://rust/crates/server/src/permissions/kernel.rs#L1-L28)
- [restrict.rs:1-24](file://rust/crates/server/src/permissions/restrict.rs#L1-L24)
- [access_group.rs:1-31](file://rust/crates/server/src/permissions/access_group.rs#L1-L31)
- [permissions.rs:1-14](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L14)
- [runner_permissions.rs:1-18](file://rust/crates/server/src/query/runner/permissions.rs#L1-L18)

The directory layout has clear responsibilities:

| Path | Responsibility |
|---|---|
| `permissions/mod.rs` | Module surface, public re-exports, cache, capacity constants |
| `permissions/model.rs` | Core domain types, permission flags, operation enums, principal kinds |
| `permissions/context.rs` | Principal resolution and role assignment from authentication state |
| `permissions/loader.rs` | SQL loading of roles, object permissions, field permissions, rules, predicates |
| `permissions/kernel.rs` | Compute combined main/limiting role decisions |
| `permissions/restrict.rs` | Build field masks from field and object permission settings |
| `permissions/validate.rs` | Assert object access and field read/write permits |
| `permissions/access_group.rs` | Company-based access strategy, materialized compact groups, dirty-state detection |
| `permissions/settings.rs` | Flag resolution, payload builders, integration points for UI and runner |
| `permissions/error.rs` | Unified error codes and GraphQL/REST error mapping |
| `standard_objects/permissions.rs` | Schema statements for access group and record share tables |
| `query/runner/permissions.rs` | Per-operation gate before executing queries |

**Section sources**
- [mod.rs:1-44](file://rust/crates/server/src/permissions/mod.rs#L1-L44)
- [model.rs:1-27](file://rust/crates/server/src/permissions/model.rs#L1-L27)

## Core Components

### Role Definition Model

The central authorization model is represented by several related structs:

| Type | Purpose |
|---|---|
| `RoleDefinition` | Loaded role including object permissions, field permissions, row-level rule sets, and flag set |
| `ObjectPermissionDefinition` | Fine-grained override for create/read/update/soft-delete/destroy on a particular object |
| `FieldPermissionDefinition` | Read/update restriction per field, optionally scoped to a row-level permission rule |
| `RowLevelPermissionRuleDefinition` | Rule header defining which operations it permits on an object |
| `RowLevelPermissionPredicateDefinition` | Single comparison condition such as value equality, null checks, or relation hop comparisons |
| `RowLevelPermissionPredicateGroupDefinition` | Logical grouping of predicates with AND/OR-like composition and per-group operation gates |
| `RoleRecordsPermissions` | Computed output representing whether the whole object collection or only criteria-scoped records are accessible |
| `ObjectRecordsPermissions` | Per-object computed permissions, field masks, row-level rule outputs, and source classification |
| `RowLevelRecordsPermissions` | Compiled row-level rule shape including serialized predicates and per-rule field masks |
| `WorkspacePermissionSet` | Workspace-scoped snapshot containing role-per-object decisions, effective flags, and access group helpers |

```mermaid
classDiagram
    class RoleDefinition {
        +Uuid id
        +bool can_update_all_settings
        +bool can_access_all_tools
        +bool can_read_all_object_records
        +bool can_update_all_object_records
        +bool can_soft_delete_all_object_records
        +bool can_destroy_all_object_records
        +bool can_create_all_object_records
        +HashMap permission_flags
        +HashMap object_permissions
        +Vec field_permissions
        +Vec row_level_permission_rules
        +Vec row_level_permission_predicates
        +Vec row_level_permission_predicate_groups
    }

    class ObjectPermissionDefinition {
        +Uuid object_metadata_id
        +Option~bool~ can_read_object_records
        +Option~bool~ can_update_object_records
        +Option~bool~ can_soft_delete_object_records
        +Option~bool~ can_destroy_object_records
        +Option~bool~ can_create_object_records
    }

    class FieldPermissionDefinition {
        +Uuid object_metadata_id
        +Uuid field_metadata_id
        +Option~bool~ can_read_field_value
        +Option~bool~ can_update_field_value
        +Option~Uuid~ row_level_permission_rule_id
    }

    class RowLevelPermissionRuleDefinition {
        +Uuid id
        +Uuid object_metadata_id
        +bool can_create_records
        +bool can_read_records
        +bool can_update_records
        +bool can_soft_delete_records
        +bool can_destroy_records
    }

    class RowLevelPermissionPredicateDefinition {
        +Uuid id
        +Uuid field_metadata_id
        +Uuid object_metadata_id
        +string operand
        +string value
    }

    class RowLevelPermissionPredicateGroupDefinition {
        +Uuid id
        +Uuid object_metadata_id
        +string logical_operator
        +bool can_read_records
        +bool can_update_records
        +bool can_soft_delete_records
        +bool can_destroy_records
    }

    class RoleRecordsPermissions {
        +bool can_read_some_records
        +BTreeMap~object,id, ObjectRecordsPermissions~ objects
        +ObjectRecordsPermissions object(object_id)
    }

    class ObjectRecordsPermissions {
        +bool can_read_all_records
        +bool can_read_some_records
        +bool can_update_all_records
        +Vec unreadable_fields
        +Vec uneditable_fields
        +Vec row_level_records_permissions
        +RecordsAccessSource access_source(op)
    }

    RoleDefinition --> ObjectPermissionDefinition : "has"
    RoleDefinition --> FieldPermissionDefinition : "has"
    RoleDefinition --> RowLevelPermissionRuleDefinition : "has"
    RoleDefinition --> RowLevelPermissionPredicateDefinition : "has"
    RoleDefinition --> RowLevelPermissionPredicateGroupDefinition : "has"
    RoleDefinition --> RoleRecordsPermissions : "compiles into"
    RoleRecordsPermissions --> ObjectRecordsPermissions : "per object"
```

**Diagram sources**
- [model.rs:69-208](file://rust/crates/server/src/permissions/model.rs#L69-L208)
- [model.rs:210-287](file://rust/crates/server/src/permissions/model.rs#L210-L287)
- [model.rs:289-385](file://rust/crates/server/src/permissions/model.rs#L289-L385)

These models distinguish loaded input shapes (`*Definition` structs) from computed runtime outcomes (`RoleRecordsPermissions`, `ObjectRecordsPermissions`). The loader produces `*Definition` values directly from database rows; the kernel transforms them into compiled permissions suitable for fast evaluation during requests and queries.

**Section sources**
- [model.rs:29-208](file://rust/crates/server/src/permissions/model.rs#L29-L208)
- [model.rs:209-385](file://rust/crates/server/src/permissions/model.rs#L209-L385)

## Architecture Overview

The permission flow is organized around three layers:

1. **Identity and context layer:** converts `AuthContext` into `PermissionsContext`, resolves the principal kind and role assignments.
2. **Authorization engine layer:** loads `WorkspacePermissionSet`, computes `RoleRecordsPermissions`, builds field masks, prepares access groups, and serializes permission-aware payloads.
3. **Enforcement layer:** validates operations in the query runner, hides masked fields, and restricts database reads via RLS or access group joins.

```mermaid
flowchart TD
    Request["Incoming Request"] --> Auth["Extract AuthContext"]
    Auth --> ResolveContext["Resolve PermissionsContext<br/>Principal Kind + Role IDs"]
    ResolveContext --> LoadMaps["Load Flat Metadata Maps"]
    LoadMaps --> LoadSet["Load WorkspacePermissionSet"]
    LoadSet --> Compute["Compute RoleRecordsPermissions"]
    Compute --> PrepareGroups["Prepare Company Access Groups"]
    PrepareGroups --> BuildMasks["Build Field Masks"]
    BuildMasks --> RunnerGate["Query Runner Gate"]
    RunnerGate --> Allowed{"Operation Allowed?"}
    Allowed -->|No| Deny["Return Permission Denied"]
    Allowed -->|Yes| EnforceQuery["Apply RLS / Access Group Restrictions"]
    EnforceQuery --> Return["Return Rows With Field Restrictions"]
```

**Diagram sources**
- [context.rs:48-132](file://rust/crates/server/src/permissions/context.rs#L48-L132)
- [settings.rs:56-87](file://rust/crates/server/src/permissions/settings.rs#L56-L87)
- [kernel.rs:1-28](file://rust/crates/server/src/permissions/kernel.rs#L1-L28)
- [restrict.rs:27-98](file://rust/crates/server/src/permissions/restrict.rs#L27-L98)
- [runner_permissions.rs:21-61](file://rust/crates/server/src/query/runner/permissions.rs#L21-L61)

## Detailed Component Analysis

### Authentication Context and Principal Resolution

`PermissionsContext` carries all actor-relevant data across the authorization pipeline. It distinguishes between:

- **WorkspaceMember:** authenticated user acting within a workspace.
- **ApiKey:** server-to-server automation.
- **Agent:** automated or assistant principals.
- **Application:** programmatic application actor.
- **System:** internal service paths that may bypass normal role resolution.

For workspace members without a direct `workspace_member_id`, the loader locates the corresponding `userWorkspace` entry. For workspace members, API keys, and agents, the loader queries role targets in `core.roleTarget` using the principal identifier. Agent-assigned roles become limiting roles, while other principals become main roles.

```mermaid
sequenceDiagram
    participant Request as "Request"
    participant Middleware as "Auth Middleware"
    participant Context as "PermissionsContext"
    participant DB as "PostgreSQL"
    participant Settings as "Settings Layer"

    Request->>Middleware: "Authenticated HTTP or GraphQL call"
    Middleware-->>Context: "AuthContext"
    Context->>DB: "Load userWorkspace if needed"
    Context->>DB: "Load roleTarget rows for principal"
    DB-->>Context: "Main or limiting role UUIDs"
    Context-->>Settings: "PermissionsContext"
```

**Diagram sources**
- [context.rs:13-71](file://rust/crates/server/src/permissions/context.rs#L13-L71)
- [context.rs:75-132](file://rust/crates/server/src/permissions/context.rs#L75-L132)

If authentication context cannot be resolved — for example, when a workspace member lacks a matching workspace membership, no roles are assigned, or no workspace ID is present — the context loader returns structured `PermissionError` results instead of panicking.

**Section sources**
- [context.rs:13-155](file://rust/crates/server/src/permissions/context.rs#L13-L155)
- [error.rs:1-76](file://rust/crates/server/src/permissions/error.rs#L1-L76)

### Workspace Permission Set Loading

`load_workspace_permission_set` is the primary entry point for fetching the full authorization state for a workspace. It uses a versioned LRU cache keyed by `(workspace_id, cache_version)`. Cache invalidation bumps the workspace version, forcing reloads when workspace-wide permission data changes.

The loader performs multiple joined reads:

- Roles from `core.role`.
- Object-level permissions from `core.objectPermission`.
- Field-level permissions from `core.fieldPermission`.
- Row-level rules from `core.rowLevelPermissionRule`.
- Predicates from `core.rowLevelPermissionPredicate`.
- Predicate groups from `core.rowLevelPermissionPredicateGroup`.
- Role-level feature flags from `core.rolePermissionFlag`.
- Workspace-level feature flags from `core.featureFlag`.
- Object ordering metadata.

The resulting `WorkspacePermissionSet` contains per-role `RoleRecordsPermissions`, effective flag maps, workspace object IDs, feature flags, and the company object ID used by access group preparation.

```mermaid
flowchart TD
    Entry["load_workspace_permission_set"] --> CheckCache["Check Cache Key<br/>workspace_id + cache_version"]
    CheckCache -->|Hit| ReturnCache["Return Cached WorkspacePermissionSet"]
    CheckCache -->|Miss| Connect["Acquire Connection"]
    Connect --> LoadRoles["Load Roles"]
    LoadRoles --> LoadObjectPermissions["Load Object Permissions"]
    LoadObjectPermissions --> LoadFieldPermissions["Load Field Permissions"]
    LoadFieldPermissions --> LoadRules["Load Row-Level Rules"]
    LoadRules --> LoadPredicates["Load Predicates and Groups"]
    LoadPredicates --> LoadFlags["Load Role Flags and Feature Flags"]
    LoadFlags --> Compile["Compile RoleRecordsPermissions"]
    Compile --> InsertCache["Insert Into Cache"]
    InsertCache --> Result["Return WorkspacePermissionSet"]
```

**Diagram sources**
- [loader.rs:54-94](file://rust/crates/server/src/permissions/loader.rs#L54-L94)
- [loader.rs:96-197](file://rust/crates/server/src/permissions/loader.rs#L96-L197)
- [loader.rs:199-431](file://rust/crates/server/src/permissions/loader.rs#L199-L431)
- [mod.rs:27-95](file://rust/crates/server/src/permissions/mod.rs#L27-L95)

**Section sources**
- [loader.rs:54-431](file://rust/crates/server/src/permissions/loader.rs#L54-L431)
- [mod.rs:27-95](file://rust/crates/server/src/permissions/mod.rs#L27-L95)

### Permission Kernel: Computing Effective Access

The permission kernel takes `RoleDefinition` instances and object/field metadata to compute `RoleRecordsPermissions`. Its responsibilities include:

- Resolving object-level overrides versus defaults.
- Handling special system objects like workflows and workspace members.
- Evaluating permission flags such as AI and workflow features.
- Compiling row-level permission rules into `RowLevelRecordsPermissions`.
- Determining whether each object should grant access to all records, criteria-scoped records, or deny access.
- Merging disabled actions and field restrictions.

Object access is classified as one of:

| Access Source | Meaning |
|---|---|
| `AllRecords` | Full, unrestricted access to every row for that operation |
| `Criteria` | Only rows matching active row-level rules are allowed |
| `Denied` | No access for this operation |

```mermaid
flowchart TD
    Start["compute_role_records_permissions"] --> ForEachObject["Iterate Objects"]
    ForEachObject --> ResolveOverriden["Resolve Override vs Default"]
    ResolveOverriden --> HandleSpecial["Handle Special Objects"]
    HandleSpecial --> EvaluateOps["Evaluate Create/Read/Update/Delete Operations"]
    EvaluateOps --> BuildRLS["Build Row-Level Permissions"]
    BuildRLS --> MarkSomeReadable["Mark can_read_some_records"]
    MarkSomeReadable --> RestrictActions["Restrict Disabled Actions"]
    RestrictActions --> NextObject{"More Objects?"}
    NextObject -->|Yes| ForEachObject
    NextObject -->|No| MergeRoles["Merge Main + Limiting Roles"]
    MergeRoles --> End["Return RoleRecordsPermissions"]
```

**Diagram sources**
- [kernel.rs:23-155](file://rust/crates/server/src/permissions/kernel.rs#L23-L155)
- [kernel.rs:157-200](file://rust/crates/server/src/permissions/kernel.rs#L157-L200)
- [model.rs:29-67](file://rust/crates/server/src/permissions/model.rs#L29-L67)

#### Main Roles and Limiting Roles

The kernel supports two tiers of roles:

- **Main roles** grant permissions. If a main role has no entries for an object, the request is denied.
- **Limiting roles** narrow permissions. A missing limiting role also leads to denial because the system fails closed when a limiting principal does not resolve.
- Agents are treated as limiting roles even though their IDs are loaded from the same principal mechanism.
- When a role grants `can_read_all_object_records`, the access source becomes `AllRecords`; otherwise it falls back to `Criteria` if row-level allow rules exist, or `Denied`.

Tests confirm behavior such as:

- All-record grants override criteria-only rules for the same object.
- Criteria-only limiting roles deny collection reads entirely.
- Missing main or limiting roles deny access.
- Field-specific row-level masks do not affect label identifier fields unnecessarily.

**Section sources**
- [kernel.rs:1-200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)
- [kernel.rs:1200-1396](file://rust/crates/server/src/permissions/kernel.rs#L1200-L1396)

### Field Mask Building and Disabled Action Enforcement

Field-level restrictions are applied by `restrict_disabled_actions`. It collects:

1. Explicit `FieldPermissionDefinition` restrictions, skipping those scoped to a row-level rule until rule-specific masks are applied.
2. Object-level disabled action configuration.
3. Field-level disabled action configuration.
4. Morph-type relationship propagation, so restricting a base morph field extends the mask to its concrete target fields.

Label identifier fields receive special handling: they are marked uneditable rather than unreadable when `canReadFieldValue` is false, because they must remain readable for display purposes but should not be mutated unless permitted.

```mermaid
flowchart TD
    Start["restrict_disabled_actions"] --> IndexObjects["Index Objects by ID"]
    IndexObjects --> IndexFields["Index Fields by ID"]
    IndexFields --> CollectFieldMasks["Collect Field Permission Masks"]
    CollectFieldMasks --> ApplyDisabledObjectActions["Apply Disabled Object Actions"]
    ApplyDisabledObjectActions --> ApplyDisabledFieldActions["Apply Disabled Field Actions"]
    ApplyDisabledFieldActions --> ExpandMorph["Expand Masks Through Morph Relationships"]
    ExpandMorph --> AssignMasks["Assign Unreadable and Uneditable Field Lists"]
    AssignMasks --> End["Updated ObjectRecordsPermissions"]
```

**Diagram sources**
- [restrict.rs:13-98](file://rust/crates/server/src/permissions/restrict.rs#L13-L98)
- [restrict.rs:100-210](file://rust/crates/server/src/permissions/restrict.rs#L100-L210)

**Section sources**
- [restrict.rs:1-210](file://rust/crates/server/src/permissions/restrict.rs#L1-L210)

### Validation and Query-Time Enforcement

Two validation surfaces work together:

1. **Coarse object validation:** `assert_operation_allowed` rejects any operation where the computed access source is `Denied`.
2. **Fine field validation:** `validate_operation_is_permitted_or_throw` checks selected fields, updated fields, exempt updated fields, and field labels.

The query runner calls these helpers early:

| Operation | Enforcement Point | Behavior |
|---|---|
| Named read | Validate selected names are readable |
| Column read | Validate selected columns are readable |
| Filter read | Disallow filters that reference unreadable fields |
| Order read | Disallow ordering by unreadable fields |
| Write | Validate write targets and returning fields |
| Company overlays | Deny read operations when company overlays are enabled and principal is non-system |

```mermaid
flowchart TD
    Input["Runner receives model + operation"] --> CheckOverlay{"Company overlay denied?"}
    CheckOverlay -->|Yes| DenyOverlay["Return Permission Denied"]
    CheckOverlay -->|No| CheckObject{"Object accessible?"}
    CheckObject -->|No| DenyObject["Return Permission Denied"]
    CheckObject -->|Yes| CheckFields{"Field constraints apply?"}
    CheckFields -->|Yes| ValidateFields["Validate Selected/Updated Fields"]
    CheckFields -->|No| Proceed["Proceed to Data Execution"]
    ValidateFields --> Allow{"Allowed?"}
    Allow -->|No| DenyField["Return Permission Denied"]
    Allow -->|Yes| Proceed
```

**Diagram sources**
- [validate.rs:16-36](file://rust/crates/server/src/permissions/validate.rs#L16-L36)
- [validate.rs:38-89](file://rust/crates/server/src/permissions/validate.rs#L38-L89)
- [runner_permissions.rs:21-112](file://rust/crates/server/src/query/runner/permissions.rs#L21-L112)

**Section sources**
- [validate.rs:12-200](file://rust/crates/server/src/permissions/validate.rs#L12-L200)
- [runner_permissions.rs:18-200](file://rust/crates/server/src/query/runner/permissions.rs#L18-L200)

### Access Group System

Access groups implement row-level scoping materialized as compact integer identifiers. The key implementation is `CompanyAccessStrategy`, specialized for the company object in Nudge’s permission storage path.

Key behaviors:

- Access groups have compact IDs for join efficiency.
- Group types include all-record access, rule-based access, rule member-value access, and literal-value access.
- Materialization tracks a generation counter.
- Dirty-row detection prevents stale access group results from being trusted.
- The system supports relation-hop rules behind a feature flag.
- Private-record overlays disable the fast path for non-system actors.
- Access groups are only used when feature flags such as `IS_ACCESS_GROUPS_ENABLED` and `IS_ROW_LEVEL_PERMISSION_RELATION_HOP_ENABLED` are enabled.

```mermaid
flowchart TD
    Start["build_role_access_groups"] --> CollectGroups["Collect Group Definitions From Rules"]
    CollectGroups --> Deduplicate["Deduplicate by Rule Shape Hash"]
    Deduplicate --> Materialize["Find Existing Compact IDs or Allocate New Ones"]
    Materialize --> DirtyProbe{"Generation Stable and No Dirty Rows?"}
    DirtyProbe -->|No| FailClosed["Fail Closed Until Rebuild"]
    DirtyProbe -->|Yes| UpdateRows["Materialize _accessGroupIds on Target Records"]
    UpdateRows --> StateUpdate["Advance Generation Counter"]
    StateUpdate --> Done["Groups Ready for Query Join"]
```

**Diagram sources**
- [access_group.rs:33-67](file://rust/crates/server/src/permissions/access_group.rs#L33-L67)
- [access_group.rs:96-176](file://rust/crates/server/src/permissions/access_group.rs#L96-L176)

The underlying storage tables for permissions support are defined as standard objects, allowing them to migrate alongside workspace schemas:

| Entity | Purpose |
|---|---|
| `accessGroup` | Persistent access group entries with type, rule shape, member values, compact ID, and deduplication hash |
| `recordShare` | Record-level sharing table with principal, access level, and row cause enumeration |

Both entities are created through explicit DDL statements, indexed for lookup by group hash, rule shape plus value or member fields, and object metadata.

**Section sources**
- [access_group.rs:1-176](file://rust/crates/server/src/permissions/access_group.rs#L1-L176)
- [permissions.rs:16-113](file://rust/crates/server/src/standard_objects/permissions.rs#L16-L113)
- [permissions.rs:115-205](file://rust/crates/server/src/standard_objects/permissions.rs#L115-L205)

### Integration with Workspaces and Standard Objects

Permission metadata is tied to workspaces. The loader scopes all reads to `workspaceId`, ensuring users or systems operating inside one workspace cannot accidentally consume another workspace’s permission definitions. The loader also captures workspace feature flags, which feed into higher-level permission computations.

Standard permission objects are identified by universal identifiers and recognized by both the storage helper and the workspace migration layer. This ensures that the permission infrastructure itself is consistent across environments and reproducible through migrations.

```mermaid
erDiagram
  ACCESS_GROUP ||--o{ COMPANY_TABLE : "materializes compact group IDs on"
  RECORD_SHARE ||--o{ WORKSPACE_OBJECT_RECORDS : "scopes shared records by"

  ACCESS_GROUP {
    uuid id PK
    enum type
    string rule_shape_hash
    jsonb member_field_values
    string value
    text group_hash
    integer compact_id
  }

  RECORD_SHARE {
    uuid id PK
    uuid object_metadata_id FK
    uuid principal_id
    enum principal_type
    enum access_level
    enum row_cause
    uuid source_id
  }
```

**Diagram sources**
- [permissions.rs:6-14](file://rust/crates/server/src/standard_objects/permissions.rs#L6-L14)
- [permissions.rs:18-43](file://rust/crates/server/src/standard_objects/permissions.rs#L18-L43)
- [permissions.rs:45-65](file://rust/crates/server/src/standard_objects/permissions.rs#L45-L65)

**Section sources**
- [loader.rs:407-431](file://rust/crates/server/src/permissions/loader.rs#L407-L431)
- [permissions.rs:1-205](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L205)

### Permission Context Propagation

The permission context is constructed once per authenticated request and then reused by the settings layer:

```mermaid
sequenceDiagram
    participant Route as "API Route"
    participant Settings as "Settings Layer"
    participant Ctx as "PermissionsContext"
    participant Meta as "Metadata Service"
    participant Cache as "Permission Cache"
    participant Kernel as "Permission Kernel"
    participant Access as "Access Group Prep"

    Route->>Settings: "records_permissions_for_auth"
    Settings->>Ctx: "from_auth_context + load(pool)"
    Settings->>Meta: "load_flat_maps(workspace)"
    Settings->>Cache: "load_workspace_permission_set(workspace)"
    Cache-->>Settings: "WorkspacePermissionSet"
    Settings->>Kernel: "compute_context_records_permissions"
    Settings->>Access: "prepare_company_read"
    Access-->>Settings: "Enriched permissions"
    Settings-->>Route: "RoleRecordsPermissions"
```

**Diagram sources**
- [context.rs:71-132](file://rust/crates/server/src/permissions/context.rs#L71-L132)
- [settings.rs:56-87](file://rust/crates/server/src/permissions/settings.rs#L56-L87)
- [kernel.rs:157-200](file://rust/crates/server/src/permissions/kernel.rs#L157-L200)
- [access_group.rs:33-67](file://rust/crates/server/src/permissions/access_group.rs#L33-L67)

**Section sources**
- [settings.rs:56-87](file://rust/crates/server/src/permissions/settings.rs#L56-L87)

## Dependency Analysis

The permission subsystem has well-separated dependencies:

```mermaid
graph LR
    Model["model.rs"] --> Kernel["kernel.rs"]
    Loader["loader.rs"] --> Kernel
    Loader --> Model
    Context["context.rs"] --> Settings["settings.rs"]
    Settings --> Kernel
    Settings --> Loader
    Settings --> AccessGroup["access_group.rs"]
    Restrict["restrict.rs"] --> Kernel
    Kernel --> Validator["validate.rs"]
    Validator --> Runner["query/runner/permissions.rs"]
    AccessGroup --> StandardObjects["standard_objects/permissions.rs"]
    Error["error.rs"] --> All["Shared dependency"]
```

**Diagram sources**
- [loader.rs:1-28](file://rust/crates/server/src/permissions/loader.rs#L1-L28)
- [kernel.rs:1-20](file://rust/crates/server/src/permissions/kernel.rs#L1-L20)
- [restrict.rs:1-11](file://rust/crates/server/src/permissions/restrict.rs#L1-L11)
- [validate.rs:12-17](file://rust/crates/server/src/permissions/validate.rs#L12-L17)
- [runner_permissions.rs:1-18](file://rust/crates/server/src/query/runner/permissions.rs#L1-L18)

### Coupling Observations

- `settings.rs` depends on `context.rs`, `loader.rs`, `kernel.rs`, `access_group.rs`, and metadata loading. It acts as the boundary between the HTTP/authentication layer and the permission engine.
- `loader.rs` depends heavily on database schema and `model.rs` shape. It isolates raw SQL mappings from permission computation.
- `kernel.rs` is mostly pure logic over `model.rs` and `restrict.rs`, reducing I/O coupling and making tests more focused.
- `access_group.rs` couples deeply to query runner schema construction and standard permission tables; it is also the most likely area to grow when new row-level access strategies are added.
- `runner_permissions.rs` is thin but critical: it converts permission errors into runner errors and blocks unauthorized column selection and filtering.

### External Dependencies

External interfaces include:

- PostgreSQL via `sqlx`.
- Auth tokens and middleware via the server auth module.
- Workspace metadata maps via `metadata::api`.
- Workspace-level feature flags.
- Standard objects providing the permission storage tables.

**Section sources**
- [runner_permissions.rs:1-231](file://rust/crates/server/src/query/runner/permissions.rs#L1-L231)

## Performance Considerations

### Permission Cache

The permission cache uses a bounded LRU with capacity 256 entries. Keys combine workspace ID and cache version, so invalidation per workspace is cheap and safe. Each insertion touches the LRU tail, and removal evicts oldest entries.

Complexity characteristics:

| Operation | Time Complexity | Space Complexity |
|---|---:|---:|
| Cache get | O(1) average | - |
| Cache insert | O(1) average | - |
| Cache invalidate_workspace | O(n) worst case due to HashMap retain | Bounded by capacity |
| Version bump | O(1) amortized | O(1) |

The design trades some mutable interior locking for simple single-process caching. Tests verify that cache invalidation increments the workspace version and that eviction follows least-recently-used semantics.

**Section sources**
- [mod.rs:27-95](file://rust/crates/server/src/permissions/mod.rs#L27-L95)
- [mod.rs:97-124](file://rust/crates/server/src/permissions/mod.rs#L97-L124)

### SQL Load Paths

Workspace permission loading acquires one connection and runs a sequence of prepared queries. Each role compiles permissions separately, so permission computation complexity grows linearly with the number of roles, objects, fields, rules, predicates, and predicate groups. In large workspaces, this makes cached `WorkspacePermissionSet` important.

Recommendations:

- Keep role counts reasonable; avoid assigning a very large number of granular roles to many principals.
- Prefer broad object-level permissions for common cases and use field restrictions only where necessary.
- Use row-level rules judiciously because each rule introduces predicate and predicate-group joins.

### Access Group Materialization

Access group materialization avoids recomputation by tracking generation counters and dirty rows. It uses partial indexes to detect stale or missing access group data efficiently. Tests assert that dirty-probe queries prefer the partial index and that misaligned generations fail closed until rebuild completes.

When access group materialization is unavailable or unsafe, the row-level permission predicate slot remains correct, but queries may rely on degraded evaluation paths. According to upstream research notes, Nudge implements object-level and field-level permissions fully, keeps the row-access predicate slot live, and treats enterprise-gated row-level creation differently from self-hostable enforcement.

**Section sources**
- [access_group.rs:3169-3187](file://rust/crates/server/src/permissions/access_group.rs#L3169-L3187)
- [permissions.md:1-89](file://rust/research/permissions.md#L1-L89)

## Troubleshooting Guide

Common error categories and their meanings:

| Error Area | Typical Cause | Remediation |
|---|---|---|
| `NO_AUTHENTICATION_CONTEXT` | Request missing workspace context or unresolved principal membership | Ensure authentication includes workspace ID and valid principal |
| `USER_WORKSPACE_NOT_FOUND` | User exists but lacks workspace membership | Invite user or update workspace association |
| `PERMISSION_DENIED` | Object, field, or operation not permitted | Review main and limiting role assignments |
| `RECORD_NOT_EDITABLE` | Write attempt on non-editable entity | Check update permissions and record lifecycle state |
| `RLS_VALIDATION_FAILED` | Invalid row-level permission predicate configuration | Inspect predicate fields and operands |
| `RECORD_PERMISSION_QUERY_FAILED` | SQL execution error during permission resolution | Check workspace connection and permission-related tables |
| `FIELD_METADATA_NOT_FOUND` | Permission references unknown field | Validate field existence and migration state |

### Diagnosing Field-Related Errors

Useful diagnostics are visible through validation messages:

- “no permission to read field” indicates the caller attempted to select or return an unreadable field.
- “no permission to write field” indicates an update tried to modify an uneditable field.
- Exempt updated fields allow mutation of restricted fields when explicitly whitelisted for create/update flows.

### Diagnosing Collection Access Issues

- If `can_read_some_records` is false after computing permissions, check whether the principal has a main role referencing the object and whether limiting roles leave an unsatisfied gap.
- If access source is `Criteria`, expect query-time filtering rather than complete collection visibility.
- If access source is `Denied`, inspect missing main roles, missing limiting roles, explicit object denies, or company overlays disabling access.

### Investigating Access Group Drift

When access groups are involved:

1. Check feature flags for access groups, private records, record-level sharing, and relation hops.
2. Inspect the access group state generation compared with the materialized generation.
3. Count dirty rows where `_accessGroupIds` or `_accessGroupGeneration` are null.
4. Trigger a rebuild after correcting rule definitions or out-of-band writes.
5. Verify that relation-hop rules do not unexpectedly fall outside materialization requirements.

**Section sources**
- [error.rs:25-130](file://rust/crates/server/src/permissions/error.rs#L25-L130)
- [error.rs:132-229](file://rust/crates/server/src/permissions/error.rs#L132-L229)
- [validate.rs:47-89](file://rust/crates/server/src/permissions/validate.rs#L47-L89)

## Conclusion

Nudge’s permission system separates concerns cleanly:

- Authentication resolves identities.
- Context loading attaches principals and roles to workspace scope.
- The loader materializes permission metadata into stable domain types.
- The kernel computes effective access decisions across objects, fields, and row-level rules.
- Access groups optimize high-cardinality row-level scoping behind feature-flagged conditions.
- The query runner validates operations at runtime and enforces field-level restrictions.
- A versioned cache reduces repeated workload.

This separation makes the system understandable, testable, and extensible. Adding a new resource typically involves extending models, loader rows, kernel logic, runner validation, and storage helpers. Removing or changing enforcement rules should prioritize backward-compatible error codes and auditability, because permission denials are customer-visible and must distinguish configuration mistakes from legitimate security policy outcomes.

## Appendices

### Creating Custom Roles

A practical role hierarchy usually follows this progression:

1. **Default role:** minimal read-only or no-read default.
2. **Workspace admin role:** read/write for all objects plus management flags.
3. **Domain role:** limited to specific objects and fields.
4. **Data-entry role:** read/create/update on operational fields, hide sensitive fields.
5. **View-only role:** read-only on approved objects, no updates, minimal exposed fields.

For each role, decide:

- Which objects it can create, read, update, delete.
- Which fields are readable.
- Which fields are writable.
- Whether labels should remain readable while still preventing mutation.
- Whether row-level rules restrict visibility to owned, team-owned, or rule-scoped records.
- Whether agent principals inherit limiting-only permissions.
- Whether tool-related permission flags are required, such as API keys, webhooks, imports, exports, integrations, or AI features.

Reference the canonical permission flags list and tool permission flag list from the model definition.

**Section sources**
- [model.rs:7-27](file://rust/crates/server/src/permissions/model.rs#L7-L27)
- [settings.rs:23-36](file://rust/crates/server/src/permissions/settings.rs#L23-L36)

### Complex Permission Hierarchies

Recommended patterns:

- Use **main roles** for broad access and **limiting roles** for containment.
- Apply **object-level inheritance**, then refine with **field-level exceptions**.
- Use **row-level rules** for tenant scoping, ownership, channel or project membership, or relation-hop relationships where available.
- Use **disabled actions** on objects and fields for immutable system or compliance fields.
- Keep **label fields readable**; the field mask builder intentionally avoids marking label identifier fields as unreadable when only field read is forbidden.
- Avoid relying solely on row-level predicates for performance-critical large tables when access group materialization is available and consistent.

**Section sources**
- [kernel.rs:23-155](file://rust/crates/server/src/permissions/kernel.rs#L23-L155)
- [restrict.rs:27-98](file://rust/crates/server/src/permissions/restrict.rs#L27-L98)

### Auditing Access Decisions

Although the repository code shown here focuses on enforcement and payload generation, auditability should cover:

- **Who** performed the request: user, API key, agent, or application.
- **Which workspace** was accessed.
- **Which principal IDs** were loaded.
- **Which roles** contributed as main or limiting roles.
- **Which access source** was computed: all records, criteria, or denied.
- **Which fields** were selected, updated, or rejected.
- **Whether row-level rules or access groups** narrowed or blocked access.
- **Whether feature flags** changed behavior, especially for access groups, private records, sharing, and relation hops.

For production auditing, log the structured inputs to `PermissionsContext`, `WorkspacePermissionSet`, and the final `RoleRecordsPermissions`, without emitting secret values. Map `PermissionErrorCode` and human-readable messages into a structured event stream for SIEM consumption.

[No sources needed since this section provides general operational guidance]

### Upstream License Boundary Reference

Upstream research documents describe how Twenty’s repository splits role permission computation into community-compressed core files and enterprise-licensed wiring. Nudge adapts the self-hostable behavior: object and field permissions are enforced; row-access predicates are evaluated; `_isPrivate`, access group materialization, record sharing, and related-record paths are gated behind feature flags. RLS rule creation follows the referenced entitlement boundary.

This documentation covers Nudge’s Rust implementation; enterprise-only upstream details such as access-group sync orchestration or billing-integrated gating are referenced conceptually but not reproduced.

**Section sources**
- [permissions.md:1-89](file://rust/research/permissions.md#L1-L89)