# Row-Level Security (RLS) Policies

<cite>
**Referenced Files in This Document**
- [rls.rs](file://rust/crates/server/src/query/runner/rls.rs)
- [permissions.rs](file://rust/crates/server/src/query/runner/permissions.rs)
- [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs)
- [mutation.rs](file://rust/crates/server/src/query/runner/mutation.rs)
- [model.rs](file://rust/crates/server/src/permissions/model.rs)
- [kernel.rs](file://rust/crates/server/src/permissions/kernel.rs)
- [settings.rs](file://rust/crates/server/src/permissions/settings.rs)
- [loader.rs](file://rust/crates/server/src/permissions/loader.rs)
- [restrict.rs](file://rust/crates/server/src/permissions/restrict.rs)
- [sql.rs](file://rust/crates/server/src/query/filter/sql.rs)
- [snapshot.rs](file://rust/crates/server/src/query/filter/snapshot.rs)
- [compile.rs](file://rust/crates/server/src/query/compile.rs)
- [visibility.rs](file://rust/crates/server/src/query/visibility.rs)
- [access_group.rs](file://rust/crates/server/src/permissions/access_group.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Relation Filter Semantics](#relation-filter-semantics)
7. [Dependency Analysis](#dependency-analysis)
8. [Performance Considerations](#performance-considerations)
9. [Troubleshooting Guide](#troubleshooting-guide)
10. [Conclusion](#conclusion)

## Introduction
Nudge implements row-level security by compiling role-based access policies into SQL where-clauses at query time. Rather than relying only on traditional PostgreSQL row-security facilities, Nudge centralizes policy resolution in its Rust query runner and injects database predicates into every data-access path: reads and mutations.

At a high level:
- Workspace roles define row-level permission rules, predicates, and predicate groups.
- The permissions kernel compiles those definitions into in-memory record-permission structures per object.
- The query runner's RLS compiler evaluates the current user's role, field metadata, relation shapes, member values, and business rules to generate a SQL filter.
- Every database read merges RLS filters with application filters; every write constrains affected rows through matching post-execution validation or direct SQL filtering.
- Relation filters do not immediately enforce full-object read authorization before the query executes. Instead, the target object's RLS policies are folded into the generated SQL, so partial visibility yields matching rows and complete denial yields an empty result set.

This document explains how policies are defined, how they compile into SQL predicates, how they integrate with the query compilation pipeline, and what behavior to expect when relation filters traverse RLS-restricted objects. It also provides guidance for common patterns, performance tuning, migration from application-level checks, and troubleshooting permission-related query issues.

## Project Structure
The RLS implementation spans three main layers:

| Layer | Responsibility | Key files |
|---|---|---|
| Policy definition | Role model, rule structure, predicate shape, and group logic | [model.rs](file://rust/crates/server/src/permissions/model.rs), [kernel.rs](file://rust/crates/server/src/permissions/kernel.rs), [loader.rs](file://rust/crates/server/src/permissions/loader.rs) |
| Query-time enforcement | Building SQL where clauses for reads and writes | [rls.rs](file://rust/crates/server/src/query/runner/rls.rs), [find_many.rs](file://rust/crates/server/src/query/runner/find_many.rs), [mutation.rs](file://rust/crates/server/src/query/runner/mutation.rs) |
| Predicate generation and preflight | Converting expressions, operators, and types into parameterized SQL, plus permission preflight checks | [sql.rs](file://rust/crates/server/src/query/filter/sql.rs), [compile.rs](file://rust/crates/server/src/query/compile.rs), [permissions.rs](file://rust/crates/server/src/query/runner/permissions.rs) |

```mermaid
graph TB
  subgraph "Permission Model"
    M["Role Definition"]
    K["Permissions Kernel"]
    L["Loader"]
    S["Settings / Context"]
  end

  subgraph "Query Runner"
    F["Find Many"]
    MU["Mutations"]
    P["Preflight Validation"]
    R["RLS Compiler"]
  end

  subgraph "Filter Pipeline"
    FS["Filter SQL Generator"]
    C["Named Parameter Compiler"]
  end

  subgraph "Domain Visibility"
    V["Visibility Restrictions"]
    AG["Access Group Matrix Tests"]
  end

  M --> K
  L --> K
  S --> K
  F --> P
  P --> R
  MU --> R
  R --> FS
  FS --> C
  F --> V
  AG --> F
```

**Diagram sources**
- [model.rs:180-210](file://rust/crates/server/src/permissions/model.rs#L180-L210)
- [kernel.rs:1-200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)
- [rls.rs:60-141](file://rust/crates/server/src/query/runner/rls.rs#L60-L141)
- [permissions.rs:218-370](file://rust/crates/server/src/query/runner/permissions.rs#L218-L370)
- [access_group.rs:3307-3566](file://rust/crates/server/src/permissions/access_group.rs#L3307-L3566)

**Section sources**
- [model.rs:180-210](file://rust/crates/server/src/permissions/model.rs#L180-L210)
- [kernel.rs:1-200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)
- [rls.rs:60-141](file://rust/crates/server/src/query/runner/rls.rs#L60-L141)
- [find_many.rs:120-220](file://rust/crates/server/src/query/runner/find_many.rs#L120-L220)
- [mutation.rs:100-220](file://rust/crates/server/src/query/runner/mutation.rs#L100-L220)
- [permissions.rs:218-370](file://rust/crates/server/src/query/runner/permissions.rs#L218-L370)
- [visibility.rs:1-120](file://rust/crates/server/src/query/visibility.rs#L1-L120)

## Core Components
Nudge's RLS system is driven by four interacting components.

### Permission Model
The permission model defines:
- Role-level row-level permission rules.
- Predicates that bind fields, relations, workspace members, values, and operand logic.
- Predicate groups with logical operator grouping and per-operation visibility.
- Record-permission structures that carry compiled predicate JSON for enforcement.

Key concepts:
- `ObjectRecordsOperationType`: create, read, update, soft-delete, destroy.
- `RowLevelPermissionRuleDefinition`: scope of allowed operations per rule.
- `RowLevelPermissionPredicateDefinition`: column, relation, workspace member, value, and operand metadata.
- `RowLevelPermissionPredicateGroupDefinition`: parent-child group hierarchy and operation-specific flags.

These structures are assembled by the loader and then evaluated by the kernel into runtime record-permission objects used later by the query runner.

**Section sources**
- [model.rs:100-210](file://rust/crates/server/src/permissions/model.rs#L100-L210)
- [kernel.rs:1-120](file://rust/crates/server/src/permissions/kernel.rs#L1-L120)

### Permissions Kernel and Loader
The kernel computes effective record permissions per object using:
- Role flags such as AI or workflow-related features.
- Object-specific overrides.
- Rule-to-predicate and rule-to-group associations.
- Field mask calculations for unreadable/uneditable fields.

The loader maps persisted predicates, predicate groups, and rule identifiers into the in-memory role structure needed for kernel computation.

**Section sources**
- [kernel.rs:1-200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)
- [loader.rs:260-380](file://rust/crates/server/src/permissions/loader.rs#L260-L380)

### Settings and Context Injection
Contextual permission information is exposed to clients and query runners through settings helpers that:
- Load core context and flat workspace maps.
- Build records permissions with company access strategy prepared.
- Apply default behavior when create permissions are disabled.
- Provide flag maps and readable-object summaries.

**Section sources**
- [settings.rs:70-160](file://rust/crates/server/src/permissions/settings.rs#L70-L160)

### Query Runner Preflight Validation
Before building RLS SQL, filter validation performs lightweight permission preflight checks:
- Company-overlay denial raises `PERMISSION_DENIED` for read and write paths when configured.
- Filter and order-by values recursively validate field visibility.
- Relation and morph-relation names without a resolvable schema relation raise `PERMISSION_DENIED`, treating them as unauthorized relation references.
- Filters referencing unreadable field names raise `PERMISSION_DENIED`.
- Unreadable relation field references are rejected by checking whether the field appears in the role's unreadable-field list.

Importantly, this layer does not enforce the related object's own row-level policies before constructing the query. Those policies are handled during SQL generation and execution, which allows partial visibility to remain queryable.

**Section sources**
- [permissions.rs:60-130](file://rust/crates/server/src/query/runner/permissions.rs#L60-L130)
- [permissions.rs:218-370](file://rust/crates/server/src/query/runner/permissions.rs#L218-L370)
- [permissions.rs:310-360](file://rust/crates/server/src/query/runner/permissions.rs#L310-L360)

### Query Runner RLS Compiler
The RLS compiler is the enforcement layer. It turns abstract predicates into concrete SQL where-clauses. It supports:
- Scalar field comparisons.
- Relation joins between objects.
- Workspace member attribute lookup.
- Composite fields and full-name handling.
- Relative-date expressions.
- Grouped logical predicates.
- Read-only and write-only filters.
- Organization/company overlay denial and access-group shortcuts.

**Section sources**
- [rls.rs:60-208](file://rust/crates/server/src/query/runner/rls.rs#L60-L208)

## Architecture Overview
The end-to-end flow converts human-readable access rules into database constraints, while keeping relation filtering flexible across different visibility levels.

```mermaid
sequenceDiagram
  participant Client as "Client"
  participant API as "GraphQL/REST Entry"
  participant Runner as "Query Runner"
  participant Preflight as "Filter Validation"
  participant RLS as "RLS Compiler"
  participant Filter as "Filter SQL Generator"
  participant DB as "PostgreSQL"

  Client->>API: "Data request with relation filter"
  API->>Runner: "Execute with schema + permissions"
  Runner->>Preflight: "Validate filter fields & relations"
  Preflight-->>Runner: "Allow or raise PERMISSION_DENIED"
  Runner->>RLS: "Generate row access filter"
  RLS->>RLS: "Load role permissions & rules"
  RLS->>Filter: "Translate predicates to SQL"
  Filter-->>RLS: "Parameterized WHERE clause"
  RLS-->>Runner: "Compiled filter or deny"
  Runner->>DB: "Execute final query with WHERE"
  DB-->>Runner: "Authorized rows or empty set"
  Runner-->>Client: "Rows filtered by RLS"
```

**Diagram sources**
- [find_many.rs:120-220](file://rust/crates/server/src/query/runner/find_many.rs#L120-L220)
- [permissions.rs:218-370](file://rust/crates/server/src/query/runner/permissions.rs#L218-L370)
- [rls.rs:60-141](file://rust/crates/server/src/query/runner/rls.rs#L60-L141)
- [sql.rs:1-80](file://rust/crates/server/src/query/filter/sql.rs#L1-L80)

## Detailed Component Analysis

### Permission Model and Rule Evaluation
The permission model connects role definitions to per-object record permissions. For each object:
- Rules scoped by object metadata ID are selected.
- Predicates attached to those rules are serialized into JSON.
- Predicate groups preserve hierarchical grouping and ordering.
- Operation capability flags determine whether create/read/update/soft-delete/destroy predicates apply.
- Special cases adjust behavior for objects like `workflowRun` and `workspaceMember`.

The kernel also builds field masks for unreadable and uneditable fields, which interact with the runner's read-column selection and mutation input validation.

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
    +vec~FieldPermissionDefinition~ field_permissions
    +vec~RowLevelPermissionRuleDefinition~ row_level_permission_rules
    +vec~RowLevelPermissionPredicateDefinition~ row_level_permission_predicates
    +vec~RowLevelPermissionPredicateGroupDefinition~ row_level_permission_predicate_groups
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

  class RowLevelPermissionPredicateDefinition {
    +uuid id
    +uuid field_metadata_id
    +uuid relation_field_metadata_id
    +uuid object_metadata_id
    +string operand
    +string sub_field_name
    +uuid workspace_member_field_metadata_id
    +string workspace_member_sub_field_name
    +uuid workspace_member_relation_field_metadata_id
    +uuid row_level_permission_predicate_group_id
    +number position_in_row_level_permission_predicate_group
    +uuid role_id
    +json value
    +uuid row_level_permission_rule_id
  }

  class RowLevelPermissionPredicateGroupDefinition {
    +uuid id
    +uuid parent_row_level_permission_predicate_group_id
    +string logical_operator
    +number position_in_row_level_permission_predicate_group
    +bool can_read_records
    +bool can_update_records
    +bool can_soft_delete_records
    +bool can_destroy_records
    +uuid role_id
    +uuid object_metadata_id
    +uuid row_level_permission_rule_id
  }

  RoleDefinition --> RowLevelPermissionRuleDefinition : "contains"
  RoleDefinition --> RowLevelPermissionPredicateDefinition : "contains"
  RoleDefinition --> RowLevelPermissionPredicateGroupDefinition : "contains"
```

**Diagram sources**
- [model.rs:100-210](file://rust/crates/server/src/permissions/model.rs#L100-L210)

**Section sources**
- [model.rs:100-210](file://rust/crates/server/src/permissions/model.rs#L100-L210)
- [kernel.rs:1-200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)

### RLS Query Enforcement Pipeline
#### Read Access
Read paths compile the user-provided filter, collect join requirements, add RLS filters, merge cursor pagination, resolve deleted-row filtering, and execute the generated SQL.

Key steps:
1. Validate filter fields are readable.
2. Compile the application filter into clauses and parameters.
3. Collect relation joins required by filters.
4. Call the RLS compiler for read access.
5. Combine RLS clauses with application clauses into a single WHERE expression.
6. Add soft-deleted row exclusion unless explicitly requested.
7. Execute the query with generated pagination and ordering.

```mermaid
flowchart TD
  Start(["FindMany Request"]) --> Validate["Validate filter fields"]
  Validate --> CompileApp["Compile application filter"]
  CompileApp --> CollectJoins["Collect relation joins"]
  CollectJoins --> RLSCall["Call RLS compiler"]
  RLSCall --> NoRules{"Any applicable rules?"}
  NoRules -->|No| DenyRead["Return unsatisfiable filter"]
  NoRules -->|Yes| MergeClauses["Merge application + RLS clauses"]
  MergeClauses --> DeleteFilter["Apply soft-delete filter if needed"]
  DeleteFilter --> WhereExpr["Resolve WHERE expression"]
  WhereExpr --> Cursor["Handle cursor pagination"]
  Cursor --> Exec["Execute SQL"]
  DenyRead --> End(["Empty Result"])
  Exec --> End
```

**Diagram sources**
- [find_many.rs:120-220](file://rust/crates/server/src/query/runner/find_many.rs#L120-L220)
- [rls.rs:60-208](file://rust/crates/server/src/query/runner/rls.rs#L60-L208)

**Section sources**
- [find_many.rs:120-220](file://rust/crates/server/src/query/runner/find_many.rs#L120-L220)
- [rls.rs:60-208](file://rust/crates/server/src/query/runner/rls.rs#L60-L208)

#### Write Access
Write paths use `row_write_access_filter`, which behaves similarly but enforces mutation-specific semantics. Mutations may return snapshots before and after change, validate updated rows, and map mutation kinds (`update`, `softDelete`, `destroy`, `restore`) to repository mutation operations.

Mutation permission validation separates:
- Operation authorization at object scope.
- Input field update authorization.
- Returning field read authorization.
- Integration with snapshot and stored-record behavior.

**Section sources**
- [mutation.rs:1-120](file://rust/crates/server/src/query/runner/mutation.rs#L1-L120)

### RLS Compiler: From Abstract Rules to SQL
The RLS compiler has several responsibilities:

| Responsibility | Implementation detail |
|---|---|
| Role-scoped evaluation | Filters rules by object and operation; denies missing scopes when required. |
| Operator translation | Converts operands such as comparison operators, null checks, emptiness, relative date, and membership tests into SQL conditions. |
| Field resolution | Handles scalar fields, composite fields, full names, and morph relations. |
| Member value resolution | Loads related workspace member values when a predicate references another field in the workspace member record. |
| Relation traversal | Generates EXISTS-style joins through child relationships. |
| Grouping | Evaluates grouped predicates with logical operators while respecting position ordering within groups. |
| Short-circuit optimization | Returns an unsatisfiable filter when predicates become impossible or cannot evaluate due to null or empty inputs. |
| Logging | Emits debug logs for generated row access predicates when tracing is enabled. |

```mermaid
classDiagram
  class AccessCompiler {
    +PgPool pool
    +RunnerSchema schema
    +Suffixes suffixes
    +map~String,json~ member_values
    +set~Uuid~ relation_stack
    +compile_access(object, operation, alias, deny_missing) CompiledFilter
    +compile_rules(object, alias, rules) CompiledFilter
    +compile_rule(object, alias, rule) CompiledFilter
    +compile_predicate(object, alias, predicate) CompiledFilter
    +compile_relation_predicate(object, alias, relation) CompiledFilter
  }

  class AliasedFilterSchema {
    +RunnerSchema schema
    +string object_name
    +lookup(object, key) FilterKeyInfo
  }

  class RelationPredicate {
    +field FlatFieldMetadata
    +uuid relation_field_id
    +bool full_name
    +string operand
    +json value
    +json raw_filter
    +json top_level_filter
    +string sub_field_name
  }

  AccessCompiler --> AliasedFilterSchema : "uses for key lookups"
  AccessCompiler --> RelationPredicate : "creates"
```

**Diagram sources**
- [rls.rs:143-208](file://rust/crates/server/src/query/runner/rls.rs#L143-L208)
- [rls.rs:209-420](file://rust/crates/server/src/query/runner/rls.rs#L209-L420)
- [rls.rs:420-520](file://rust/crates/server/src/query/runner/rls.rs#L420-L520)

**Section sources**
- [rls.rs:143-520](file://rust/crates/server/src/query/runner/rls.rs#L143-L520)

### Filter SQL Generation
After the RLS compiler selects predicates, individual conditions are converted to parameterized SQL through the filter SQL generator. Important characteristics:

- Date-time comparisons use narrow intervals.
- Null-equivalent handling widens some operators to include or exclude NULL semantics.
- UUID fields receive explicit casting.
- Array membership uses Postgres array syntax and spread-array parameters.
- Identifiers are escaped; DDL injection attempts are removed from dynamic keys.
- Named parameters are substituted by the named-parameter compiler.

```mermaid
flowchart TD
  Start(["Condition Input"]) --> TypeCheck["Identify field type"]
  TypeCheck --> DateTime{"DateTime field?"}
  DateTime -->|Yes| DateInterval["Create bounded interval condition"]
  DateTime -->|No| NormalOp["Apply operator logic"]
  DateInterval --> Params["Bind parameters"]
  NormalOp --> Params
  Params --> SqlParts["Build SQL parts"]
  SqlParts --> End(["SQL Condition + Parameters"])
```

**Diagram sources**
- [sql.rs:1-120](file://rust/crates/server/src/query/filter/sql.rs#L1-L120)
- [compile.rs:1-120](file://rust/crates/server/src/query/compile.rs#L1-L120)

**Section sources**
- [sql.rs:1-200](file://rust/crates/server/src/query/filter/sql.rs#L1-L200)
- [compile.rs:1-200](file://rust/crates/server/src/query/compile.rs#L1-L200)

### Policy Syntax and Supported Filtering Patterns
Based on the predicate definitions and compiler behavior, policies support these dimensions:

| Dimension | What it allows | Typical usage |
|---|---|---|
| Scalar field | Compare field values using supported operators | Status, ownership identifiers, timestamps |
| Composite field | Filter by structured fields and sub-fields | Addresses, objects, nested metadata |
| Relation | Join to child or related objects | Parent-child visibility, approval chains |
| Workspace member | Bind predicate value to fields on the authenticated workspace member | User-owned or collaborator-owned records |
| Full-name field | Special handling for display-friendly name fields | Display vs technical lookup scenarios |
| Morph relation | Handle polymorphic relations | Flexible reference targets |
| Relative date | Resolve expressions against the current timestamp | Past/future/today rules |
| Logical grouping | Combine predicates and groups using hierarchical logic | Business rule packages |

Common patterns:

- **User-owned records**: Bind workspace member fields so only records linked to the current user are visible.
- **Team-scoped visibility**: Use workspace member attributes and relation fields tied to a team identifier, or organization attributes.
- **Hierarchical parent-child access**: Follow child records through relation predicates and enforce access through parent state.
- **Status-gated access**: Combine owner/team predicates with status checks using groups.
- **Time-based visibility**: Use relative date predicates to allow or restrict access to records created before or after a threshold.

**Section sources**
- [model.rs:120-170](file://rust/crates/server/src/permissions/model.rs#L120-L170)
- [rls.rs:280-420](file://rust/crates/server/src/query/runner/rls.rs#L280-L420)

### Access-Group Shortcut Optimization
For read operations, when a role does not grant broad object-read access but includes specific access-group IDs, the RLS compiler can short-circuit into a compact array membership check against the `_accessGroupIds` column instead of compiling complex predicate graphs.

This improves performance for organization or company-scoped visibility based on precomputed group assignments.

**Section sources**
- [rls.rs:86-119](file://rust/crates/server/src/query/runner/rls.rs#L86-L119)

### Company Overlay Denial
When company overlays are denied for a workspace, any attempt to read the `company` object returns either an unsatisfiable filter or a `PERMISSION_DENIED` error depending on the access path. The domain-layer visibility subsystem additionally tracks message, attachment, calendar event, and channel restrictions, which are combined with RLS in higher-level queries.

**Section sources**
- [rls.rs:80-85](file://rust/crates/server/src/query/runner/rls.rs#L80-L85)
- [permissions.rs:60-130](file://rust/crates/server/src/query/runner/permissions.rs#L60-L130)
- [permissions.rs:148-190](file://rust/crates/server/src/query/runner/permissions.rs#L148-L190)
- [visibility.rs:1-120](file://rust/crates/server/src/query/visibility.rs#L1-L120)

## Relation Filter Semantics
This section documents the current behavior when a client filters records through a relation pointing to an object with its own RLS policies.

### Changed Behavior Summary
Filtering by a related object now folds the target object's RLS into the generated SQL query rather than failing early with `PERMISSION_DENIED`. The observable behavior depends on the target's visibility:

| Target visibility | Relation filter result | Error? |
|---|---|---|
| Fully accessible | Rows where the target satisfies both the application filter and the target's RLS are returned. | No |
| Partially visible | Only matching rows whose target is allowed by the target's RLS are returned. | No |
| Fully denied | The filter matches no rows. | No for the filtered request; reading the denied target object directly raises `PERMISSION_DENIED`. |

### Current Validation Layers
The filter-validation stage still rejects clearly invalid or explicitly forbidden cases:

- Filtering by a relation name without a resolvable schema relationship raises `PERMISSION_DENIED`.
- Referencing an unreadable relation field explicitly raises `PERMISSION_DENIED`.
- Referring to an unreadable scalar field raises `PERMISSION_DENIED`.
- Company-overlay denial raises `PERMISSION_DENIED` for the restricted object's direct access path.

After these preflight checks pass, the RLS compiler generates SQL predicates that enforce the target object's row rules at database level.

**Section sources**
- [permissions.rs:310-360](file://rust/crates/server/src/query/runner/permissions.rs#L310-L360)
- [permissions.rs:218-370](file://rust/crates/server/src/query/runner/permissions.rs#L218-L370)

### Verified Examples from Live Tests
Three live integration tests pin the expected behavior:

1. **Partial target visibility**: With a role allowing one company by value and hiding another, filtering people by their company should return only people whose company is visible. A filter matching the hidden company returns zero rows.

2. **Fully denied target object**: When the role lacks any row-level permission over the `company` object, reading `company` directly raises `PERMISSION_DENIED`. A relation filter on the parent object remains successful but returns an empty result set.

3. **Related-object permission matrix**: After removing all row-level grants for the target object, the relation filter should consistently match nothing rather than suddenly returning rows or raising a new kind of permission error.

```mermaid
flowchart TD
  Client["Request: person.filter.company.name = 'Hidden'"] --> Preflight["Preflight validation"]
  Preflight --> Valid{"Valid relation field?"}
  Valid -->|No| Error403["PERMISSION_DENIED"]
  Valid -->|Yes| Generate["Generate SQL with RLS fold-in"]
  Generate --> Partial{"Target partially visible?"}
  Partial -->|Yes| ReturnMatch["Return matching rows only"]
  Partial -->|No| DenyAll{"Target fully denied?"}
  DenyAll -->|Yes| Empty["Return empty result"]
  DenyAll -->|No| AllVisible["Return normal RLS-filtered results"]
```

**Diagram sources**
- [permissions.rs:310-360](file://rust/crates/server/src/query/runner/permissions.rs#L310-L360)
- [access_group.rs:3307-3566](file://rust/crates/server/src/permissions/access_group.rs#L3307-L3566)

**Section sources**
- [access_group.rs:3307-3392](file://rust/crates/server/src/permissions/access_group.rs#L3307-L3392)
- [access_group.rs:3393-3459](file://rust/crates/server/src/permissions/access_group.rs#L3393-L3459)
- [access_group.rs:3460-3566](file://rust/crates/server/src/permissions/access_group.rs#L3460-L3566)

## Dependency Analysis
The RLS feature depends on both permission metadata and the general query-filter subsystem.

```mermaid
graph LR
  Model["permissions.model"] --> Kernel["permissions.kernel"]
  Loader["permissions.loader"] --> Kernel
  Settings["permissions.settings"] --> Kernel
  Kernel --> RunnerSchema["query.runner.base::RunnerSchema"]
  RunnerSchema --> FindMany["query.runner.find_many"]
  RunnerSchema --> Mutation["query.runner.mutation"]
  RunnerSchema --> RLS["query.runner.rls"]
  RunnerSchema --> Preflight["query.runner.permissions"]
  Preflight --> RLS
  RLS --> SQLGen["query.filter.sql"]
  SQLGen --> ParamComp["query.compile"]
  FindMany --> Visibility["query.visibility"]
  AccessTests["permissions.access_group"] --> FindMany
```

**Diagram sources**
- [model.rs:180-210](file://rust/crates/server/src/permissions/model.rs#L180-L210)
- [kernel.rs:1-200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)
- [settings.rs:70-160](file://rust/crates/server/src/permissions/settings.rs#L70-L160)
- [find_many.rs:120-220](file://rust/crates/server/src/query/runner/find_many.rs#L120-L220)
- [mutation.rs:100-220](file://rust/crates/server/src/query/runner/mutation.rs#L100-L220)
- [rls.rs:60-208](file://rust/crates/server/src/query/runner/rls.rs#L60-L208)
- [permissions.rs:218-370](file://rust/crates/server/src/query/runner/permissions.rs#L218-L370)
- [sql.rs:1-120](file://rust/crates/server/src/query/filter/sql.rs#L1-L120)
- [compile.rs:1-120](file://rust/crates/server/src/query/compile.rs#L1-L120)
- [access_group.rs:3307-3566](file://rust/crates/server/src/permissions/access_group.rs#L3307-L3566)

### Coupling Notes
- RLS relies heavily on `RunnerSchema` for field, relation, object, and company-access metadata.
- Permission preflight validation occurs in `query/runner/permissions.rs`; it performs object-operation authorization and rejects malformed or explicitly blocked relation/filter references.
- Channel/message/calendar visibility in `visibility.rs` is a domain-layer restriction separate from RLS but often combined in higher-level queries.
- The access-group test suite validates RLS behavior against real workspace fixtures, including the new relation-filter folding semantics.

**Section sources**
- [permissions.rs:60-370](file://rust/crates/server/src/query/runner/permissions.rs#L60-L370)
- [visibility.rs:1-120](file://rust/crates/server/src/query/visibility.rs#L1-L120)
- [access_group.rs:3307-3566](file://rust/crates/server/src/permissions/access_group.rs#L3307-L3566)

## Performance Considerations
Complex policies can degrade query performance if they expand into many joins, subqueries, or non-sargable predicates.

Recommended practices:

1. **Use access-group shortcuts whenever possible.**
   - Precomputed `_accessGroupIds` avoids expensive predicate graphs.

2. **Prefer scalar equality and indexed columns for predicates.**
   - Direct field comparisons usually scale better than computed expression-heavy conditions.

3. **Limit unnecessary relation traversal.**
   - Deep nested relations can introduce `EXISTS` subqueries; verify whether the join is actually required for the permission rule.

4. **Keep predicate groups focused.**
   - Large groups increase the complexity of the generated WHERE expression. Split unrelated rules into separate rules.

5. **Be careful with full-name and morph-relation predicates.**
   - These require special handling and may limit index utilization.

6. **Inspect logged predicates during development.**
   - The RLS compiler emits debug traces for generated row access predicates when tracing is enabled.

7. **Use snapshots and server-side filtering judiciously.**
   - The snapshot filter evaluator exists primarily for local/in-memory evaluation and should not replace database-level enforcement for performance-sensitive paths.

8. **Avoid empty-or-null shortcut surprises.**
   - When predicate values are null, empty strings, empty arrays, or otherwise invalid for their operand, the compiler returns an unsatisfiable filter. Design rules defensively to avoid unintentionally denying access.

9. **Account for relation-filter SQL expansion.**
   - Folding the target object's RLS into the query means the resulting predicate may contain additional joins or subqueries for the target object's rules. Monitor query plans when adding policies on frequently traversed relations.

[No sources needed since this section provides general guidance derived from earlier code analysis]

## Troubleshooting Guide

### Relation Filters Now Return Empty Results Instead of Errors
This is expected when filtering by a related object that the requesting actor cannot read at all:

- Reading the target object directly still raises `PERMISSION_DENIED`.
- A relation filter applied to a parent object instead matches nothing, preventing leaked data exposure.
- If the target object is partially readable, only matching rows pass through the target's RLS filter.

To diagnose:
1. Confirm the target object's direct read behavior.
2. Inspect the filter being sent by the client.
3. Check whether the target object has row-level permissions or access-group constraints.
4. Enable tracing/debug logging around RLS compilation to inspect the generated predicate.

**Section sources**
- [access_group.rs:3307-3459](file://rust/crates/server/src/permissions/access_group.rs#L3307-L3459)
- [access_group.rs:3460-3566](file://rust/crates/server/src/permissions/access_group.rs#L3460-L3566)

### Rows Disappear After Adding a Policy
Possible causes:
- The rule set became unsatisfiable because all applicable rules failed.
- A predicate value resolved to null, empty string, empty array, or empty list.
- Missing workspace member attribute means member-bound predicate cannot be satisfied.
- Company-overlay denial blocks the object entirely.
- A relation filter's target object is fully denied, causing the relation match to return no rows.

What to check:
- Confirm which rules and predicates match the object and operation.
- Verify that workspace member attribute references resolve to usable values.
- Inspect the generated row-access predicate through tracing/debug logs.
- Test both direct access to the target object and relation-filter access to the parent.

**Section sources**
- [rls.rs:190-208](file://rust/crates/server/src/query/runner/rls.rs#L190-L208)
- [rls.rs:320-370](file://rust/crates/server/src/query/runner/rls.rs#L320-L370)
- [rls.rs:80-85](file://rust/crates/server/src/query/runner/rls.rs#L80-L85)
- [permissions.rs:218-370](file://rust/crates/server/src/query/runner/permissions.rs#L218-L370)
- [access_group.rs:3393-3566](file://rust/crates/server/src/permissions/access_group.rs#L3393-L3566)

### Unexpected Empty Results from Queries
Likely areas:
- Application filter excludes rows before RLS is applied.
- Soft-deleted rows are excluded by default on reads unless `with_deleted` is set.
- Pagination or cursor filters further narrow results.
- Organization/access-group restrictions produce a filtered array-match predicate.
- A relation filter traverses an RLS-denied target object.

**Section sources**
- [find_many.rs:120-220](file://rust/crates/server/src/query/runner/find_many.rs#L120-L220)
- [rls.rs:90-119](file://rust/crates/server/src/query/runner/rls.rs#L90-L119)
- [access_group.rs:3307-3566](file://rust/crates/server/src/permissions/access_group.rs#L3307-L3566)

### Mutation Affects Fewer Rows Than Expected
Reasons:
- Write RLS may constrain affected rows differently than read RLS.
- Update validation denies operations on fields the actor cannot modify.
- Snapshot-based mutation flows compare before and after states and may reject updates that do not match expected snapshots.

**Section sources**
- [mutation.rs:1-120](file://rust/crates/server/src/query/runner/mutation.rs#L1-L120)

### Field-Level Access Errors
If you see permission-denied errors tied to fields:
- Read paths reject filters that reference unreadable fields.
- Write paths validate update fields and returning fields.
- Company-overlay denial rejects the entire operation for restricted objects.
- Filtering by a relation field marked unreadable raises `PERMISSION_DENIED` before RLS SQL generation.

**Section sources**
- [permissions.rs:148-190](file://rust/crates/server/src/query/runner/permissions.rs#L148-L190)
- [permissions.rs:218-370](file://rust/crates/server/src/query/runner/permissions.rs#L218-L370)

### Migrating from Application-Level Security
When migrating existing application checks to database-level RLS:

1. **Map every application check to a predicate or rule.**
   - Ownership checks become workspace-member field bindings.
   - Team/organization checks become relation or attribute-based predicates.
   - State checks become scalar field comparisons.
   - Relation-based checks become RLS policies on the target object combined with relation-filter requests on the parent object.

2. **Preserve group semantics.**
   - If multiple checks must OR together, place them in separate rules.
   - If checks must AND together, combine them into one group or predicate sequence as appropriate.

3. **Start with read-only rollout.**
   - Validate that existing GET endpoints still return the same rows after enabling RLS predicates.
   - Pay special attention to relation filters, which now rely on target-object RLS instead of early hardening errors.

4. **Enable snapshot-based mutation testing.**
   - Use mutation snapshot flows to verify before/after state and confirm affected rows.

5. **Add write-only RLS filters last.**
   - Write paths can have stricter behavior than read paths depending on operation mapping.

6. **Monitor performance.**
   - Check query plans where policies add joins or array membership checks.
   - Introduce indexing strategies for columns referenced in predicates.
   - Monitor relation filters that may cause extra subqueries against RLS-restricted targets.

7. **Audit edge cases.**
   - Empty/null predicate values deny access rather than skipping rules.
   - Compound predicates require all bound values to exist before generating usable SQL.
   - Fully denied target relations return empty results rather than exposing data, while direct access to the target still raises `PERMISSION_DENIED`.

**Section sources**
- [kernel.rs:1-200](file://rust/crates/server/src/permissions/kernel.rs#L1-L200)
- [rls.rs:280-420](file://rust/crates/server/src/query/runner/rls.rs#L280-L420)
- [find_many.rs:120-220](file://rust/crates/server/src/query/runner/find_many.rs#L120-L220)
- [mutation.rs:100-220](file://rust/crates/server/src/query/runner/mutation.rs#L100-L220)
- [permissions.rs:218-370](file://rust/crates/server/src/query/runner/permissions.rs#L218-L370)
- [access_group.rs:3307-3566](file://rust/crates/server/src/permissions/access_group.rs#L3307-L3566)

## Conclusion
Nudge's RLS implementation centralizes row-level access control around role-defined rules and compiled SQL predicates. Rather than delegating all security to database policies alone, it integrates role metadata, relationship shapes, workspace member context, and business-rule expressions into the query runner.

The most reliable approach is to treat RLS as a layered contract:
- Define clear role-backed rules.
- Map application-level security checks directly to predicates.
- Keep predicates simple, indexed, and scannable.
- Use access-group shortcuts for organizational scoping.
- Treat relation filters as SQL-folded RLS requests, not early-hardened authorization gates.
- Expect fully denied target relations to return no rows, while direct access to those targets still raises `PERMISSION_DENIED`.
- Test reads first, then mutations with snapshots.
- Monitor generated predicates and query performance under realistic workload patterns, especially for deeply traversed relations.