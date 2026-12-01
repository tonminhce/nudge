# Standard Objects Setup

<cite>
**Referenced Files in This Document**
- [standard_objects.rs](file://rust/crates/server/src/standard_objects.rs)
- [definitions.rs](file://rust/crates/server/src/standard_objects/definitions.rs)
- [permissions.rs](file://rust/crates/server/src/standard_objects/permissions.rs)
- [main.rs](file://rust/crates/server/src/main.rs)
- [state.rs](file://rust/crates/server/src/state.rs)
- [workspace_lifecycle.rs](file://rust/crates/server/src/auth/workspace_lifecycle.rs)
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

## Introduction
This document explains how Nudge initializes standard CRM entities—People, Companies, Deals, and Activities—when a new workspace is created. It covers the definitions system that produces object schemas, fields, indexes, search fields, relationship targets, and index views; the permission table provisioning logic; the seeding workflow and its idempotent design; customization extension points; and the distinction between standard objects and custom objects.

The implementation is Rust-based: default object and field definitions are static data structures, while runtime services create or repair workspace metadata through the workspace migration runner. A background backfill process can restore missing standard index views for already activated workspaces.

## Project Structure
The standard objects setup lives under the server crate:

- `rust/crates/server/src/standard_objects.rs` — orchestration, seeding pipeline, index view planning, and background backfill.
- `rust/crates/server/src/standard_objects/definitions.rs` — canonical object, field, index, search field, and option definitions.
- `rust/crates/server/src/standard_objects/permissions.rs` — permission storage schema initialization for `accessGroup` and `recordShare`.
- `rust/crates/server/src/main.rs` — application startup and optional index view backfill worker.
- `rust/crates/server/src/state.rs` — shared `AppState`, database pool, cache references used by seeding.
- `rust/crates/server/src/auth/workspace_lifecycle.rs` — workspace activation flow that may trigger standard object seeding.

```mermaid
graph TB
    Main["Server main<br/>Startup"] --> AppState["Shared state<br/>AppPool, caches"]
    Main --> Backfill["Backfill worker<br/>index views (optional)"]
    AppState --> SeedPipeline["Standard objects seeding"]
    SeedPipeline --> Definitions["Canonical definitions"]
    SeedPipeline --> PermissionsSchema["Permission tables"]
    SeedPipeline --> Runner["Workspace migration runner"]
    Runner --> MetadataAPI["Metadata layer"]
    SeedPipeline --> IndexViews["Standard index views"]
```

**Diagram sources**
- [main.rs:1-117](file://rust/crates/server/src/main.rs#L1-L117)
- [standard_objects.rs:1237-1310](file://rust/crates/server/src/standard_objects.rs#L1237-L1310)
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)

**Section sources**
- [standard_objects.rs:1-120](file://rust/crates/server/src/standard_objects.rs#L1-L120)
- [definitions.rs:1-40](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L40)
- [permissions.rs:1-80](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L80)
- [main.rs:1-117](file://rust/crates/server/src/main.rs#L1-L117)
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)

## Core Components
The standard objects setup revolves around four pieces:

| Component | Responsibility |
|---|---|
| Canonical definitions | Static descriptions of standard objects, fields, indexes, search fields, options, and index views. |
| Seeding pipeline | Ensures an application record exists, creates permission tables when enabled, builds a migration, executes it, then reconciles index views. |
| Permission tables | Defines the Postgres types and tables for `accessGroup` and `recordShare`, including enums, uniqueness, and supporting indexes. |
| Index view backfill | Optionally detects workspaces with missing `INDEX` views and recreates them. |

Key outcomes are reported by `SeedOutcome`, including whether seeding occurred, plus counts of seeded objects, fields, indexes, views, and view fields.

**Section sources**
- [standard_objects.rs:315-357](file://rust/crates/server/src/standard_objects.rs#L315-L357)
- [standard_objects.rs:1280-1340](file://rust/crates/server/src/standard_objects.rs#L1280-L1340)

## Architecture Overview
The lifecycle for initializing standard objects consists of:

1. **Activation or registration path:** Workspace creation or user login may attempt to seed standard objects.
2. **Application identity:** The system ensures a “Standard” application record exists for the workspace.
3. **Permission provisioning:** If enabled, `accessGroup` and `recordShare` schema elements are created.
4. **Migration build:** Object metadata, fields, indexes, and search fields are converted into workspace migration actions.
5. **Migration execution:** A workspace migration runner applies the changes to the workspace’s data model.
6. **Index view reconciliation:** A derived “All <plural>” INDEX view is planned and persisted per indexed standard object.
7. **Background recovery:** If configured, a spawned worker scans created workspaces without index views and repairs them.

```mermaid
sequenceDiagram
    participant Caller as "Caller"
    participant Seed as "seed_standard_objects"
    participant Application as "ensure_standard_application"
    participant Permissions as "permission table provisioning"
    participant MigrationBuilder as "build_standard_seed_migration"
    participant Runner as "run_workspace_migration"
    participant IndexViews as "seed_standard_index_views"

    Caller->>Seed: invoke with AppState and workspace_id
    Seed->>Seed: check is_seeded(workspace_id)
    alt already seeded
        Seed->>IndexViews: reconcile index views only
        IndexViews-->>Seed: outcome
        Seed-->>Caller: partial SeedOutcome
    else not seeded
        Seed->>Application: ensure Standard application
        Seed->>Permissions: create permission tables if enabled
        Seed->>MigrationBuilder: build WorkspaceMigration
        Seed->>Runner: execute migration
        Seed->>IndexViews: plan and persist INDEX views
        IndexViews-->>Seed: counts
        Seed-->>Caller: full SeedOutcome
    end
```

**Diagram sources**
- [standard_objects.rs:360-430](file://rust/crates/server/src/standard_objects.rs#L360-L430)
- [standard_objects.rs:1280-1340](file://rust/crates/server/src/standard_objects.rs#L1280-L1340)
- [main.rs:1-117](file://rust/crates/server/src/main.rs#L1-L117)

## Detailed Component Analysis

### Standard Object and Field Definitions
The definitions module exposes static shapes for every standard entity:

- `StandardObjectDefinition`: identity, labels, target table name, audit/search flags, UI settings, icon/color hints, duplicate criteria, overrides, shortcut, label and image identifier fields, concrete fields list, and column plan.
- `StandardFieldDefinition`: universal identifier, name, label, type, description, icon, active/system/audit/editable/nullability flags, default value, JSON options/settings/overrides, morph relation identifiers, and relation target identifiers.
- `StandardFieldOptionDefinition`, `StandardIndexDefinition`, `StandardIndexColumnDefinition`, and `StandardSearchFieldDefinition` provide schema, indexing, and search configuration.

These are consumed by the seeding pipeline to construct `UniversalFlatObjectMetadata` and related flat metadata records. The reference tests assert there are 37 standard objects, 636 fields, 123 standard indexes, and 34 search field definitions.

Common field families across People, Companies, Opportunities, Tasks, Notes, and Timeline Activity include primary keys, creator tracking, timestamps, domain-specific text, selection fields, relationships such as `company`, `pointOfContact`, `assignee`, and targets like `targetPerson`, `targetCompany`, `targetOpportunity`, `targetTask`, `targetNote`.

**Section sources**
- [definitions.rs:1-120](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L120)
- [standard_objects.rs:38-118](file://rust/crates/server/src/standard_objects.rs#L38-L118)
- [standard_objects.rs:201-315](file://rust/crates/server/src/standard_objects.rs#L201-L315)
- [standard_objects.rs:1581-1590](file://rust/crates/server/src/standard_objects.rs#L1581-L1590)

### Seeding Pipeline
`seed_standard_objects` is the central entry point:

- **Idempotency:** `is_seeded` checks whether any standard-application-owned object metadata exists under the workspace. If present, seeding returns quickly, performing only index view reconciliation.
- **Standard application record:** `ensure_standard_application` creates or reuses a local “Standard” application with source path `cli-sync`, version `1.0.1`, and a stable universal identifier.
- **Permission table gating:** When `IS_PERMISSION_TABLES_ENABLED` is true at workspace feature flag or environment level, the function creates the permission schema inside the workspace schema.
- **Migration assembly:** `build_standard_seed_migration` translates definitions into `UniversalAction`s. It creates deterministic IDs for each object and field, builds object metadata, indexes, search fields, and other actions, then runs the migration through the workspace migration runner.
- **Index view planning:** After successful seeding, `seed_standard_index_views` plans derived INDEX views named “All <objectLabelPlural>” with ordered visible fields, aggregate support, and stable positions.
- **Recovery behavior:** On subsequent calls after seeding, the pipeline still updates missing view fields and increments `metadataVersion` so dependent caches can refresh.

```mermaid
flowchart TD
    Start(["Enter seed_standard_objects"]) --> CheckSeeded["Check is_seeded(workspace_id)"]
    CheckSeeded -->|Already seeded| IndexOnly["Reconcile index views only"]
    CheckSeeded -->|Not seeded| EnsureApp["Ensure 'Standard' application"]
    EnsureApp --> PermissionsGate{"Permission tables enabled?"}
    PermissionsGate -->|Yes| CreatePermTables["Create accessGroup and recordShare schema"]
    PermissionsGate -->|No| BuildMigration["Build standard seed migration"]
    CreatePermTables --> BuildMigration
    BuildMigration --> ExecuteMigration["Run workspace migration"]
    ExecuteMigration --> ReconcileViews["Plan and persist INDEX views"]
    IndexOnly --> Done["Return SeedOutcome"]
    ReconcileViews --> Done
```

**Diagram sources**
- [standard_objects.rs:360-430](file://rust/crates/server/src/standard_objects.rs#L360-L430)
- [standard_objects.rs:1280-1340](file://rust/crates/server/src/standard_objects.rs#L1280-L1340)

**Section sources**
- [standard_objects.rs:360-430](file://rust/crates/server/src/standard_objects.rs#L360-L430)
- [standard_objects.rs:914-973](file://rust/crates/server/src/standard_objects.rs#L914-L973)
- [standard_objects.rs:1280-1340](file://rust/crates/server/src/standard_objects.rs#L1280-L1340)

### Relationship Mappings and Target Fields
Relationships are expressed through field-level relation configuration. Many fields explicitly set relation target identifiers, such as people/company/opportunity/task/note linkage fields on activity-like entities and target junction entities like `noteTarget` and `taskTarget`. This lets the query and UI layers resolve bidirectional views and nested queries without hardcoding relationship names in runtime code.

Examples observable from definitions and index view fields include:

- Person-to-company linkage through a `company` relation.
- Deal opportunities linked to a company and pointing to a `pointOfContact`.
- Task linkage through `taskTargets` and `assignee`.
- Cross-entity timeline activity using multiple `target*` fields for person, company, opportunity, task, note, dashboard, and workflow run entities.

For many-to-many and junction semantics, dedicated target entities such as `calendarEventParticipant`, `messageListMember`, `messageChannelMessageAssociation`, and `noteTarget` store normalized relationships.

```mermaid
graph LR
    Person["Person"] --- Company["Company"]
    Opportunity["Opportunity"] --- Company
    Opportunity --- PointOfContact["Point of contact (Person)"]
    Task["Task"] --- Assignee["Assignee (User)"]
    Task --- TaskTarget["TaskTarget"]
    Note["Note"] --- NoteTarget["NoteTarget"]
    Timeline["TimelineActivity"] --- TargetPerson["targetPerson"]
    Timeline --- TargetCompany["targetCompany"]
    Timeline --- TargetOpportunity["targetOpportunity"]
    Timeline --- TargetTask["targetTask"]
    Timeline --- TargetNote["targetNote"]
```

**Diagram sources**
- [standard_objects.rs:201-315](file://rust/crates/server/src/standard_objects.rs#L201-L315)
- [definitions.rs:201-400](file://rust/crates/server/src/standard_objects/definitions.rs#L201-L400)

**Section sources**
- [standard_objects.rs:201-315](file://rust/crates/server/src/standard_objects.rs#L201-L315)

### Permission Configuration for Standard Objects
Permission-related setup is separate from object definition but is coordinated during standard object seeding:

- **Conditional provisioning:** During seeding, the pipeline reads a workspace feature flag `IS_PERMISSION_TABLES_ENABLED`, falls back to the environment variable if needed, and defaults to enabled unless explicitly disabled.
- **Schema types and tables:** The permission module creates Postgres enum types for principal type, row cause, access level, and access group type, then creates `recordShare` and `accessGroup` tables with appropriate unique constraints and indexes.
- **Table identification:** `permission_storage_object` and `is_permission_storage_table` expose stable universal identifiers and table names for external tools.
- **Lifecycle helpers:** Creation validates whether enum types exist before issuing DDL, drops use cascade, and enumerates index names for cleanup or parity tools.

The permission schema is part of the workspace schema used by standard objects, not the object definition itself. Therefore, standard object CRUD can be restricted by row-level policies, access groups, and explicit record shares once the permission storage is installed.

```mermaid
classDiagram
    class PermissionModule {
        +create_permission_tables(connection, schema_name) Result
        +drop_permission_tables(pool, schema_name) Result
        +permission_table_index_names(pool, schema_name) Vec<String>
        +permission_storage_universal_identifiers() Array<String>
        +is_permission_storage_object(uid) bool
        +is_permission_storage_table(table_name) bool
    }

    class AccessGroupEnum {
        "ALL_RECORDS"
        "RLS_RULE"
        "RLS_MEMBER_VALUE"
        "RLS_LITERAL_VALUE"
    }

    class RecordSharePrincipalType {
        "EVERYONE"
        "WORKSPACE_MEMBER"
        "ROLE"
    }

    class RecordShareAccessLevel {
        "READ"
        "READ_WRITE"
        "FULL"
        "NONE"
    }

    class RecordShareRowCause {
        "OWNER"
        "MANUAL"
        "RULE"
        "APPLICATION"
    }

    PermissionModule --> AccessGroupEnum : "creates type"
    PermissionModule --> RecordSharePrincipalType : "creates type"
    PermissionModule --> RecordShareAccessLevel : "creates type"
    PermissionModule --> RecordShareRowCause : "creates type"
```

**Diagram sources**
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)

**Section sources**
- [permissions.rs:1-200](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L200)
- [standard_objects.rs:1300-1330](file://rust/crates/server/src/standard_objects.rs#L1300-L1330)

### Customization Options and Extension Points

#### Extending Existing Standard Objects
Standard objects include several places where values can be adjusted without modifying core definitions:

- Default values: defined as JSON strings on fields, parsed into metadata defaults during seeding.
- Field options: static `options_json` entries on select-like fields define allowed values, labels, colors, and positions.
- Settings and overrides: `settings_json` and `overrides_json` are passed to the flat metadata layer for field-wide and global tweaks.
- Label synchronization: `is_label_synced_with_name` determines whether an object label tracks its canonical name automatically.
- Audit logging: `is_audit_logged` marks auditable field mutations.

Because fields are referenced by stable universal identifiers and relation target identifiers, extensions should preserve those values rather than relying on generated internal IDs.

#### Creating Derived Objects
Derived objects differ from plain custom objects because they inherit or compose relationships with existing objects. In this repository, derived behavior is most visible in:

- Junction entities like `noteTarget` and `taskTarget`, which connect activities to their polymorphic targets.
- Index views called “All <plural>”, which derive searchable surface areas for each standard object.

A derived object would typically:

1. Add new fields referencing existing standard objects via relation target identifiers.
2. Use consistent naming against the canonical definitions to remain compatible with index views and search fields.
3. Avoid overriding stable `universal_identifier` values that are used for uniqueness or cross-layer lookup.

#### Managing Object Hierarchies
The standard objects hierarchy includes:

- Primary CRM entities: Person, Company, Opportunity, Task, Note.
- Activity and integration entities: CallRecording, Attachment, Message, MessageCampaign, MessageThread, MessageList, WorkflowRun.
- Coordination entities: CalendarEvent, CalendarEventParticipant, Blocklist, Dashboard, TimelineActivity.
- Relationship intermediaries: NoteTarget, TaskTarget, and various message/calendar associations.

Hierarchical design relies on:

- Stable universal identifiers across application boundaries.
- Explicit relation target objects and fields.
- Separate search fields for discoverability.
- Index views that expose important label, timestamp, and association columns.

#### Relationship Between Standard Objects and Custom Objects
Standard objects are identified by belonging to the “Standard” application with a fixed universal identifier, a local source path, and built-in definitions. Custom objects generally belong to other applications or workspace-scoped metadata. The seeding pipeline treats standard objects specially:

- It installs a dedicated `Standard` application record.
- It derives `STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER` consistently.
- It seeds predefined indexes, search fields, and standard index views.
- It enforces stable definition counts through tests.

Custom object creation follows the normal metadata API/migration pathway and is not generated by `build_standard_seed_migration`.

```mermaid
flowchart TD
    Definition["Static StandardFieldDefinition"] --> Parse["Parse JSON defaults/options/settings/overrides"]
    Parse --> FlatField["UniversalFlatFieldMetadata"]
    FlatField --> ObjectMetadata["Object metadata actions"]
    ObjectMetadata --> Migration["Workspace migration runner"]
    Migration --> LiveSchema["Live object schema and relationships"]
    LiveSchema --> Views["Standard index views"]
```

**Diagram sources**
- [standard_objects.rs:430-500](file://rust/crates/server/src/standard_objects.rs#L430-L500)
- [standard_objects.rs:914-973](file://rust/crates/server/src/standard_objects.rs#L914-L973)

**Section sources**
- [definitions.rs:1-120](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L120)
- [standard_objects.rs:38-118](file://rust/crates/server/src/standard_objects.rs#L38-L118)
- [standard_objects.rs:914-973](file://rust/crates/server/src/standard_objects.rs#L914-L973)

### Standard Index View Backfill
After objects are seeded, the system plans per-object “All <objectLabelPlural>” index views. These views:

- Map to existing standard objects through singular names.
- Select a fixed ordered subset of object fields.
- Support visibility, position, size, and aggregate operations.
- Recompute positions when fields already occupy reserved slots.
- Update workspace metadata version and invalidate cached maps when modified.

A background worker can optionally scan all active workspaces without an `INDEX` view and recreate them. The backfill is governed by the `NUDGE_STANDARD_VIEW_BACKFILL` environment variable and is installed as a Tokio-spawned task during server startup when enabled.

```mermaid
sequenceDiagram
    participant Scheduler as "Server startup"
    participant Backfill as "backfill_missing_index_views"
    participant WorkspaceDB as "Postgres core_pool"
    participant Seeder as "seed_standard_index_views"

    Scheduler->>Scheduler: evaluate NUDGE_STANDARD_VIEW_BACKFILL
    Scheduler->>Backfill: spawn worker if enabled
    loop found workspaces with missing INDEX views
        Backfill->>WorkspaceDB: query created workspaces missing index views
        WorkspaceDB-->>Backfill: workspace_ids
        Backfill->>Seeder: reconcile per workspace
        Seeder->>WorkspaceDB: insert/reorder view fields
        WorkspaceDB-->>Seeder: affected rows
    end
```

**Diagram sources**
- [main.rs:1-117](file://rust/crates/server/src/main.rs#L1-L117)
- [standard_objects.rs:1237-1279](file://rust/crates/server/src/standard_objects.rs#L1237-L1279)
- [standard_objects.rs:1180-1236](file://rust/crates/server/src/standard_objects.rs#L1180-L1236)

**Section sources**
- [standard_objects.rs:38-88](file://rust/crates/server/src/standard_objects.rs#L38-L88)
- [standard_objects.rs:1180-1279](file://rust/crates/server/src/standard_objects.rs#L1180-L1279)
- [main.rs:20-45](file://rust/crates/server/src/main.rs#L20-L45)

## Dependency Analysis
The following diagram shows how standard object seeding depends on configuration, persistence, permissions, and metadata infrastructure.

```mermaid
graph TB
    Config["Config and environment"] --> State["AppState"]
    Config --> SeedPipeline["seed_standard_objects"]
    State --> Database["core_pool"]
    SeedPipeline --> FeatureFlag["Feature flag IS_PERMISSION_TABLES_ENABLED"]
    SeedPipeline --> EnvFlag["Environment variables"]
    SeedPipeline --> Definitions["definitions.rs"]
    SeedPipeline --> Permissions["permissions.rs"]
    SeedPipeline --> Runner["Workspace migration runner"]
    Runner --> Metadata["Metadata layer"]
    SeedPipeline --> Cache["WorkspaceFlatMapsCache"]
```

**Diagram sources**
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [standard_objects.rs:1280-1340](file://rust/crates/server/src/standard_objects.rs#L1280-L1340)
- [main.rs:20-45](file://rust/crates/server/src/main.rs#L20-L45)

**Section sources**
- [state.rs:1-71](file://rust/crates/server/src/state.rs#L1-L71)
- [standard_objects.rs:1237-1340](file://rust/crates/server/src/standard_objects.rs#L1237-L1340)

## Performance Considerations
- **Idempotent seeding:** Once standard objects are present, `seed_standard_objects` avoids rebuilding the whole schema and only reconciles index views. This reduces latency for repeated workspace invocations.
- **Batched migration construction:** `build_standard_seed_migration` constructs `UniversalAction` collections sequentially, keeping object and field mappings in memory before sending them to the runner.
- **Transaction safety for permissions:** Permission table creation is wrapped in a transaction when enabled, reducing inconsistent states between enum DDL and table DDL.
- **Incremental index view maintenance:** Missing view fields get assigned the next available position rather than reserving globally, minimizing expensive reorder operations.
- **Optional background repair:** The backfill worker isolates slow restoration of index views from main request paths, controlled by an environment flag.
- **Cache invalidation:** When index views change, workspace maps are invalidated so downstream metadata consumers see updated layouts.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

| Symptom | Likely Cause | Recommended Action |
|---|---|---|
| Workspaces start without People, Companies, Deals, or Activities | Workspace does not have a seeded Standard application, or seeding failed early. | Inspect `SeedError` logs for invalid definitions, runner errors, or SQL failures. Confirm the workspace is activated and that `seed_standard_objects` was invoked. |
| Permissions are not applied | `IS_PERMISSION_TABLES_ENABLED` evaluated false. | Check workspace feature flag `IS_PERMISSION_TABLES_ENABLED`, fallback environment variable, and default behavior. Ensure the permission module succeeded before mutating permissions. |
| Permission tables exist but queries fail later | Enum or table DDL partially applied. | Use the permission module helpers to verify table existence and drop/recreate if repairing a corrupted workspace; review enum existence checks during creation. |
| Search and filters do not show standard entities | Standard index views are missing or incomplete. | Run `backfill_is_enabled()` check and enable `NUDGE_STANDARD_VIEW_BACKFILL=true` for recovery. Verify the workspace has `INDEX` views and ordered view fields. |
| New fields appear but views do not render them | Index views select only predefined field subsets. | Extend index view definitions carefully; position conflicts are resolved dynamically, but unexpected ordering may require manual verification. |
| Seeding reports no fields or indexes | Definitions parsing or JSON metadata failed. | Validate `default_value_json`, `options_json`, `settings_json`, `overrides_json`, `morph_id`, and relation target identifiers. Check reference count assertions for 37 objects, 636 fields, 123 indexes, and 34 search fields. |

**Section sources**
- [standard_objects.rs:315-357](file://rust/crates/server/src/standard_objects.rs#L315-L357)
- [standard_objects.rs:1581-1590](file://rust/crates/server/src/standard_objects.rs#L1581-L1590)
- [permissions.rs:80-200](file://rust/crates/server/src/standard_objects/permissions.rs#L80-L200)

## Conclusion
Nudge’s standard objects setup is a deterministic, idempotent bootstrapping layer. Canonical definitions describe standard CRM entities, while runtime services assemble workspace migrations, provision permission storage conditionally, and maintain derived index views. The design separates immutable canonical metadata from mutable workspace state, allowing consistent cross-object relationships, extensible fields, and optional permission enforcement. Extensions should respect stable identifiers, focus customization through defaults, options, settings, and overrides, and rely on existing relationship fields and target entities rather than introducing opaque custom joins.