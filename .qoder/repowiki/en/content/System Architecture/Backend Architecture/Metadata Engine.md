# Metadata Engine

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [mod.rs](file://rust/crates/server/src/metadata/mod.rs)
- [api.rs](file://rust/crates/server/src/metadata/api.rs)
- [builders.rs](file://rust/crates/server/src/metadata/builders.rs)
- [validate.rs](file://rust/crates/server/src/metadata/validate.rs)
- [flat.rs](file://rust/crates/server/src/metadata/flat.rs)
- [names.rs](file://rust/crates/server/src/metadata/names.rs)
- [object_actions.rs](file://rust/crates/server/src/metadata/builders/object.rs)
- [field_actions.rs](file://rust/crates/server/src/metadata/builders/field.rs)
- [index_actions.rs](file://rust/crates/server/src/metadata/builders/index.rs)
- [standard_objects.rs](file://rust/crates/server/src/standard_objects.rs)
- [standard_definitions.rs](file://rust/crates/server/src/standard_objects/definitions.rs)
- [workspace_migrations_mod.rs](file://rust/crates/server/src/workspace_migrations/mod.rs)
- [runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [worker.rs](file://rust/crates/server/src/workspace_migrations/worker.rs)
- [column_defs.rs](file://rust/crates/server/src/workspace_migrations/column_defs.rs)
- [ddl_mod.rs](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs)
- [ddl_column.rs](file://rust/crates/server/src/workspace_migrations/ddl/column.rs)
- [ddl_table.rs](file://rust/crates/server/src/workspace_migrations/ddl/table.rs)
- [ddl_index.rs](file://rust/crates/server/src/workspace_migrations/ddl/index.rs)
- [ddl_foreign_key.rs](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs)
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
This document explains the Nudge metadata engine: how runtime schema evolution enables custom objects, fields, indexes, and relationships without redeploying the server. It covers the metadata API entry point, builder-driven validation, flat metadata models, DDL generation, workspace migration execution, deferred work, and standard pre-configured objects such as People, Companies, and Deals.

The system is built into the Rust server with a Postgres backend. Workspaces are isolated by database schema, and metadata-driven records can be added dynamically at runtime. The README emphasizes that the data model is editable live: adding an object or field updates the API, views, and UI immediately.

**Section sources**
- [README.md:1-207](file://README.md#L1-L207)

## Project Structure
The metadata engine lives under `rust/crates/server/src` and follows a layered organization:

| Layer | Purpose | Representative modules |
|---|---|---|
| API entry point | HTTP/GraphQL boundary for metadata operations | `metadata/api` |
| Builders | Per-entity mutation validation producing canonical actions | `metadata/builders/*` |
| Validation | Cross-entity rules, uniqueness, and search-index consistency | `metadata/validate.rs`, `metadata/names.rs` |
| Flat models | Serializable object/field/index/entity maps used by APIs and migrations | `metadata/flat.*` |
| Standard definitions | Predefined application, objects, fields, and indexes | `standard_objects.*` |
| Workspace migrations | Runschema-affecting metadata changes against Postgres | `workspace_migrations/*` |
| DDL generator | Column, table, index, foreign-key, and enum SQL generation | `workspace_migrations/ddl/*` |
| Deferred executor | Background worker that replays delayed schema tasks | `workspace_migrations/worker.rs` |

```mermaid
graph TB
  Client["Client or Admin UI"]
  Api["Metadata API Router"]
  Builder["Builder and Validation Layer"]
  Runner["Workspace Migration Runner"]
  Worker["Deferred Worker"]
  Ddl["DDL Generator"]
  Db["Postgres Workspace Schema"]

  Client --> Api
  Api --> Builder
  Builder --> Runner
  Builder --> Worker
  Runner --> Ddl
  Ddl --> Db
  Worker --> Db
```

**Diagram sources**
- [api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)
- [builders.rs:1-200](file://rust/crates/server/src/metadata/builders.rs#L1-L200)
- [runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)
- [worker.rs:1-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L197)
- [ddl_column.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L1-L200)
- [ddl_table.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L1-L200)

**Section sources**
- [mod.rs:1-11](file://rust/crates/server/src/metadata/mod.rs#L1-L11)
- [workspace_migrations_mod.rs:1-6](file://rust/crates/server/src/workspace_migrations/mod.rs#L1-L6)

## Core Components
- **Metadata API router**: exposes GraphQL endpoints and routes all requests through parsing, operation selection, authorization checks, and dispatch to internal handlers.
- **Builders**: implement per-entity mutation validation (create, update, delete) for objects, fields, and indexes, returning canonical `UniversalAction` values consumed by the migration runner.
- **Validator and name utilities**: enforce cross-entity uniqueness, searchable-field constraints, label/name synchronization, and naming conventions including reserved keywords and identifiers.
- **Flat metadata models**: represent objects, fields, options, indexes, and workspace maps as serializable structures suitable for persistence, API payloads, and DDL generation.
- **Standard definitions**: declare static metadata for the “Standard” application, including standard object and field definitions.
- **Runner**: transforms validated metadata actions into ordered, executable DDL, handles locks, errors, versioning, and deferred jobs.
- **Worker**: background task that polls, claims, retries, backoffs, and completes deferred workspace schema operations.

These components combine to make runtime schema evolution safe, observable, and deterministic.

**Section sources**
- [api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)
- [builders.rs:1-200](file://rust/crates/server/src/metadata/builders.rs#L1-L200)
- [validate.rs:1-200](file://rust/crates/server/src/metadata/validate.rs#L1-L200)
- [flat.rs:1-200](file://rust/crates/server/src/metadata/flat.rs#L1-L200)
- [standard_definitions.rs:1-200](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L200)
- [runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)
- [worker.rs:1-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L197)

## Architecture Overview
The metadata engine converts user or system intentions into PostgreSQL schema changes without requiring a deployment.

```mermaid
sequenceDiagram
    participant C as "Client"
    participant R as "Metadata API Router"
    participant B as "Builder and Validator"
    participant W as "Deferred Worker"
    participant Ru as "Migration Runner"
    participant D as "DDL Generator"
    participant DB as "Postgres Workspace Schema"

    C->>R: "Create object/field/index via GraphQL"
    R->>B: "Parse, authorize, build action"
    alt "Schema-affecting request"
        B-->>Ru: "UniversalAction"
        Ru->>D: "Generate column/table/index/FK DDL"
        D-->>DB: "Execute ALTER/CREATE statements"
    else "Deferred or non-blocking change"
        B-->>W: "Enqueue deferred workspace operation"
        W->>DB: "Execute delayed DDL"
    end
```

**Diagram sources**
- [api.rs:60-200](file://rust/crates/server/src/metadata/api.rs#L60-L200)
- [builders.rs:1-200](file://rust/crates/server/src/metadata/builders.rs#L1-L200)
- [runner.rs:100-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L100-L200)
- [worker.rs:40-160](file://rust/crates/server/src/workspace_migrations/worker.rs#L40-L160)
- [column_defs.rs:1-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L200)

The README confirms this pattern: the metadata engine turns objects and fields into real Postgres schemas, and changing the data model live updates APIs and interfaces.

**Section sources**
- [README.md:120-207](file://README.md#L120-L207)
- [api.rs:100-200](file://rust/crates/server/src/metadata/api.rs#L100-L200)

## Detailed Component Analysis

### Metadata API Entry Point
The metadata API module exposes a GraphQL endpoint mounted through Axum. It parses incoming requests, validates content type and body size, resolves query parameters for GET operations, selects the appropriate GraphQL operation, enforces metadata root-field access rules, and returns structured JSON error responses with codes.

Key responsibilities:
- HTTP routing for metadata GraphQL `/`.
- Request size limits and body validation.
- Mapping authentication and authorization errors to GraphQL errors.
- Dispatching public vs. authenticated metadata queries.
- Returning `application/graphql-response+json` or JSON where applicable.

```mermaid
flowchart TD
  Start["Receive HTTP request"] --> Parse["Parse body or query"]
  Parse --> ValidBody{"Valid GraphQL payload?"}
  ValidBody -->|No| BadRequest["Return GraphQL validation error"]
  ValidBody --> Select["Select GraphQL operation"]
  Select --> Authorized{"Is root field allowed?"}
  Authorized -->|No| Forbidden["Return GraphQL validation failed"]
  Authorized --> PublicCheck{"Public metadata root field?"}
  PublicCheck -->|Yes| DispatchPublic["Dispatch public handler"]
  PublicCheck -->|No| Dispatch["Dispatch authenticated handler"]
  DispatchPublic --> Json["GraphQL response JSON"]
  Dispatch --> Json
```

**Diagram sources**
- [api.rs:60-200](file://rust/crates/server/src/metadata/api.rs#L60-L200)

Practical implications for extending the metadata API:
- Add new root fields only after validating they should be public or require authentication.
- Keep JSON serialization consistent so frontend tools can parse error extensions.
- Maintain a single source of truth for error mapping from authentication errors.

**Section sources**
- [api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)

### Builder Pattern for Schema Definitions
The builder layer implements entity-specific mutation logic through a shared pattern: each entity has an actions builder implementing create/update/delete validation. For objects, fields, and indexes, validation rejects illegal mutations, checks references, applies naming rules, and produces `UniversalAction` outputs rather than executing DDL directly.

#### Entity Actions Builder Relationship
```mermaid
classDiagram
  class ObjectActionsBuilder {
    +metadata_name()
    +validate_creation(context)
    +validate_update(context)
    +validate_deletion(context)
  }

  class FieldActionsBuilder {
    +metadata_name()
    +validate_creation(context)
    +validate_update(context)
    +validate_deletion(context)
  }

  class IndexActionsBuilder {
    +metadata_name()
    +validate_creation(context)
    +validate_update(context)
    +validate_deletion(context)
  }

  ObjectActionsBuilder <.. FieldActionsBuilder : "shared builder interface"
  ObjectActionsBuilder <.. IndexActionsBuilder : "shared builder interface"
```

**Diagram sources**
- [object_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/object.rs#L1-L200)
- [field_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)
- [index_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/index.rs#L1-L200)
- [builders.rs:1-200](file://rust/crates/server/src/metadata/builders.rs#L1-L200)

#### Object Builder Rules
Object creation and deletion enforce:
- Uniqueness of object universal identifiers.
- Support restrictions for remote objects.
- Name and label validation using the name utilities.
- Protection of system objects and standard-application objects from deletion.
- Control over disabled object permission actions.

Validation failures are collected and returned with human-readable messages plus minimal serialized entity information.

#### Field Builder Rules
Field validation enforces:
- Parent object existence and read-only behavior for remote objects.
- Uniqueness of field universal identifiers within the parent object.
- Availability of field names.
- Synchronization between field label and name when required.
- Enum fields having at least one option.
- Controlled modification of system fields and relation-editable properties.
- Platform-managed searchable-field restrictions.

#### Index Builder Rules
Index validation ensures:
- Uniqueness of index universal identifiers.
- Existing object metadata reference.
- Correct object membership of referenced fields.
- Safe configuration for unique constraints and default values.
- Proper state transitions for update operations after temporarily removing the existing index.

These builders keep DDL generation separate from business validation, improving testability and making it possible to replay or abort migrations consistently.

**Section sources**
- [builders.rs:1-200](file://rust/crates/server/src/metadata/builders.rs#L1-L200)
- [object_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/object.rs#L1-L200)
- [field_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)
- [index_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/index.rs#L1-L200)

### Validation Rules and Cross-Entity Guarantees
Cross-entity validation runs across the optimistic workspace maps and the action report to catch problems that span multiple entities.

Important constraints include:
- Label-identifier field type restrictions.
- Searchable field types restricted to text-oriented metadata types.
- Universal identifier uniqueness across entities.
- Default value and option validation across related field metadata and options.
- Object metadata cross-entity dependency checks.

Search vector rebuild targets are computed to ensure full-text search indexes stay coherent when schema-affecting changes occur.

```mermaid
flowchart TD
  Start["Collect optimistic maps and actions"] --> Objects["Validate object metadata"]
  Objects --> Fields["Validate field defaults and options"]
  Fields --> Uuids["Enforce universal identifier uniqueness"]
  Uuids --> SearchRebuild["Compute search vector rebuild targets"]
  SearchRebuild --> Report["Build OrchestratorFailureReport"]
```

**Diagram sources**
- [validate.rs:1-200](file://rust/crates/server/src/metadata/validate.rs#L1-L200)

Practical extension guidance:
- When adding a new field type, extend searchable-field type lists if the type contributes to search vectors.
- Update cross-entity validation when a new metadata relationship requires referential guarantees.

**Section sources**
- [validate.rs:1-200](file://rust/crates/server/src/metadata/validate.rs#L1-L200)

### Flat Metadata Models
The flat metadata subsystem defines the stable, serializable shapes used by both API clients and migration pipelines. It exports object metadata, field metadata, index metadata, field options, search field metadata, maps, enums, rows loaders, and timestamps.

Key design points:
- `UniversalFlat*` entities drop internal identity keys like database IDs during universal serialization, exposing stable identifiers instead.
- Workspace maps provide efficient lookups by universal identifier across objects, fields, indexes, and related metadata.
- Tests assert upstream compatibility of the serialized object shape, ensuring forward compatibility with legacy tooling.

This layer is central to extending the system: a new custom field type typically adds representation in the flat model, in builders, in validation, and in DDL generation.

```mermaid
erDiagram
  OBJECT_METADATA ||--o{ FIELD_METADATA : "owns"
  OBJECT_METADATA ||--o{ INDEX_METADATA : "owns"
  FIELD_METADATA ||--o{ FIELD_METADATA_OPTION : "defines options"
  OBJECT_METADATA ||--o{ SEARCH_FIELD_METADATA : "indexes text fields"
  FIELD_METADATA ||--o{ SEARCH_FIELD_METADATA : "referenced by"
```

**Diagram sources**
- [flat.rs:1-200](file://rust/crates/server/src/metadata/flat.rs#L1-L200)

**Section sources**
- [flat.rs:1-200](file://rust/crates/server/src/metadata/flat.rs#L1-L200)

### Names and Naming Conventions
Name utilities determine safe and predictable identifiers for tables, columns, join columns, and Postgres enums. Custom objects use a prefix strategy that distinguishes them from platform-owned metadata. Reserved keyword sets prevent metadata names from colliding with system surface vocabulary.

Naming responsibilities include:
- Computing target table names based on whether the object belongs to the standard application or a workspace-created application.
- Ensuring identifier length bounds and escaping safety.
- Providing utilities for Pascal-case, camel-case transformations used by labels and UI-facing identifiers.

Extending with custom objects:
- Give objects clear singular/plural names because they affect generated table names.
- Avoid names matching reserved metadata vocabulary.
- Ensure field labels align with field names when name-label synchronization is enabled.

**Section sources**
- [names.rs:1-200](file://rust/crates/server/src/metadata/names.rs#L1-L200)

### Standard Objects Pre-Configuration
The standard application provides predefined metadata for out-of-the-box entities. The standard objects file declares constants and aggregates standard index view definitions, while the static definitions file contains strongly typed object and field definition structures.

Highlights:
- A standard application universal identifier separates platform-generated metadata from user-defined metadata.
- `StandardObjectDefinition` and `StandardFieldDefinition` capture names, labels, types, audit flags, UI editing flags, defaults, options, overrides, morph relations, and relation targets.
- Index definitions include unique flags, optional indexed where clauses, and explicit column ordering.
- Search field definitions tie field-level metadata to text-search vector targets and relative positions.
- The standard object registry also wires up workspace migration actions and standard application lifecycle entries.

This pre-configuration is not hard-coded DDL; it is declarative metadata that flows through the same builders, validators, and migration pipeline as user-defined objects.

**Section sources**
- [standard_objects.rs:1-200](file://rust/crates/server/src/standard_objects.rs#L1-L200)
- [standard_definitions.rs:1-200](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L200)

### Relationship Between Metadata Definitions and Physical Database Tables
The migration pipeline translates flat metadata into physical Postgres schema elements.

#### Column Generation
`WorkspaceSchemaColumnDefinition` captures the physical shape of a column:
- Name
- PostgreSQL column type
- Nullability
- Default expression
- Primary key flag
- Array nature
- Generated-column expressions and generation style
- Identity generation flags

`FieldMetadataType` maps metadata field categories such as text, UUID, number, select, multi-select, relation, rich text, array, composite types, date/time variants, phone/email/link collections, rating, currency, position, raw JSON, actor fields, and tsvector-based search fields. Unsupported or invalid inputs produce typed column-generation errors.

#### Table Generation
Table DDL generation composes escaped qualified table names with column definitions. If no column definitions are supplied, it falls back to a bare UUID primary key column to keep created tables structurally complete.

#### Index Creation
Index generation supports:
- Unique indexes
- BTREE, HASH, GIST, SPGIST, GIN, BRIN
- Optional partial WHERE clauses restricted to a small whitelist
- Concurrent and transaction-safe creation modes

Foreign-key generation supports:
- Referencing another table/column pair
- ON DELETE and ON UPDATE actions selected from an allow-list
- NOT VALID constraints for backfill scenarios
- Constraint validation and deferrability control
- Named foreign keys derived from table and column identities

```mermaid
flowchart TD
  Meta["Flat metadata<br/>Objects + Fields + Indexes"] --> Types["FieldMetadataType mapping"]
  Types --> Columns["WorkspaceSchemaColumnDefinition"]
  Columns --> TableSql["CREATE TABLE / ALTER TABLE ADD COLUMN"]
  Columns --> IndexDef["WorkspaceSchemaIndexDefinition"]
  Columns --> ForeignKeyDef["WorkspaceSchemaForeignKeyDefinition"]
  IndexDef --> IndexSql["CREATE INDEX"]
  ForeignKeyDef --> FKSql["ADD CONSTRAINT FOREIGN KEY"]
  TableSql --> Db["Postgres workspace schema"]
  IndexSql --> Db
  FKSql --> Db
```

**Diagram sources**
- [column_defs.rs:1-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L200)
- [ddl_table.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L1-L200)
- [ddl_index.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L200)
- [ddl_foreign_key.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs#L1-L200)
- [ddl_column.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L1-L200)

Operational consequences:
- Changes to flat metadata types must propagate to DDL generation functions.
- New constraints should add explicit validation rather than relying solely on Postgres.
- Backfills and generated columns need explicit treatment so migration order remains correct.

**Section sources**
- [column_defs.rs:1-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L200)
- [ddl_table.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L1-L200)
- [ddl_column.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L1-L200)
- [ddl_index.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L200)
- [ddl_foreign_key.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs#L1-L200)

### Workspace Migration System and Runtime Evolution
Workspace migrations are the runtime mechanism that applies schema changes derived from metadata updates. They operate against Postgres using prepared connection helpers, return typed runner errors, and distinguish schema-affecting from non-schema-affecting metadata names.

#### Runner Responsibilities
The runner:
- Identifies schema-affecting metadata names.
- Detects whether a workspace migration affects access-group metadata.
- Creates typed errors for locked DDL, missing applications/workspaces, unsupported metadata names, and generic execution failures.
- Converts DDL and SQLX errors into runner errors.
- Supports preallocated identifiers to stabilize UUID assignments during migrations.
- Accepts deferred-workspace-operation mode for long-running or delayed operations.

#### Worker Responsibilities
The deferred worker:
- Spawns a Tokio task polling for pending deferred operations.
- Applies jitter to poll intervals.
- Recovers stale in-progress operations periodically.
- Claims batches of pending operations per workspace.
- Records retries and logs failures gracefully.

```mermaid
stateDiagram-v2
  [*] --> Pending
  Pending --> Claimed : "Poll and claim batch"
  Claimed --> Executing : "Begin execution"
  Executing --> Completed : "Success"
  Executing --> Failed : "Error with retry metadata"
  Completed --> Pending
  Failed --> Pending : "Backoff schedule"
```

**Diagram sources**
- [runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)
- [worker.rs:40-160](file://rust/crates/server/src/workspace_migrations/worker.rs#L40-L160)

Runtime evolution flow:
1. Client calls metadata API to create, update, or delete an object, field, index, or relationship.
2. Builder validates the request and emits a `UniversalAction`.
3. Runner determines whether the change is schema-affecting and either executes DDL directly or queues a deferred operation.
4. Worker executes delayed DDL after backoff, with retry and staleness recovery.

This separation allows immediate schema effects while avoiding blocking long-running operations like rebuilding large indexes.

**Section sources**
- [runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)
- [worker.rs:1-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L197)

### Extending the System with Custom Field Types
Adding a custom field involves coordination across multiple layers:

1. Define the flat metadata type.
   - Extend the metadata field type enumeration.
   - Provide a string representation if API consumers compare raw types.
2. Map the field type to physical storage.
   - Implement column generation for arrays, defaults, generated expressions, and nullability.
   - Handle unsafe expressions safely.
3. Decide validation rules.
   - Determine whether the field can be searchable.
   - Validate default values and stored options.
   - Restrict editable attributes if the field is platform-managed.
4. Optionally add builders or augment existing ones.
   - Create per-field mutation rules in the relevant actions builder.
   - Add cross-entity validation if the field introduces new references.
5. Generate DDL.
   - Produce `ALTER TABLE ... ADD COLUMN`, indexes, foreign keys, or enum values as needed.
6. Test parity.
   - Check that generated SQL matches expected output.
   - Verify round-tripping of flat metadata serialization.

Example directions supported by existing types:
- Composite-like collections (`Emails`, `Phones`, `Links`) map to structured storage or arrays depending on implementation.
- Select and MultiSelect fields associate with field metadata options.
- Relation and MorphRelation fields require additional join columns, foreign keys, or discriminator handling.
- RichText and TsVector fields influence search indexing and may require special escaping.

**Section sources**
- [column_defs.rs:1-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L1-L200)
- [validate.rs:1-200](file://rust/crates/server/src/metadata/validate.rs#L1-L200)
- [index_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/index.rs#L1-L200)
- [ddl_index.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L200)

### Complex Data Relationships
Relationships in Nudge are represented through metadata types and translated into database constraints:
- One-to-one and many-to-one associations often use join columns.
- Many-to-many or reverse relationships can use additional join tables or symmetric metadata fields.
- Foreign-key definitions constrain referenced tables and columns, support optional ON DELETE/ON UPDATE policies, and allow deferring validity until data is clean.

Guidance:
- Prefer unique, stable names for relation columns because they become physical join columns.
- Use deferred validation when inserting bulk historical data before enabling strong referential integrity.
- Keep builder-level validation aligned with database foreign-key rules to avoid runtime mismatches.

**Section sources**
- [names.rs:150-220](file://rust/crates/server/src/metadata/names.rs#L150-L220)
- [ddl_foreign_key.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/foreign_key.rs#L1-L200)

## Dependency Analysis
High-level dependencies among core metadata components:

```mermaid
graph LR
  Api["metadata/api.rs"] --> Builders["metadata/builders.rs"]
  Builders --> Object["builders/object.rs"]
  Builders --> Field["builders/field.rs"]
  Builders --> Index["builders/index.rs"]
  Builders --> Validate["metadata/validate.rs"]
  Validate --> Names["metadata/names.rs"]
  Validate --> Flat["metadata/flat.rs"]
  Builders --> Runner["workspace_migrations/runner.rs"]
  Runner --> ColumnDefs["workspace_migrations/column_defs.rs"]
  Runner --> Ddl["workspace_migrations/ddl/*"]
  Runner --> Worker["workspace_migrations/worker.rs"]
  Standard["standard_objects.rs"] --> Runner
```

**Diagram sources**
- [api.rs:1-120](file://rust/crates/server/src/metadata/api.rs#L1-L120)
- [builders.rs:1-120](file://rust/crates/server/src/metadata/builders.rs#L1-L120)
- [object_actions.rs:1-120](file://rust/crates/server/src/metadata/builders/object.rs#L1-L120)
- [field_actions.rs:1-120](file://rust/crates/server/src/metadata/builders/field.rs#L1-L120)
- [index_actions.rs:1-120](file://rust/crates/server/src/metadata/builders/index.rs#L1-L120)
- [validate.rs:1-120](file://rust/crates/server/src/metadata/validate.rs#L1-L120)
- [runner.rs:1-150](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L150)
- [worker.rs:1-120](file://rust/crates/server/src/workspace_migrations/worker.rs#L1-L120)

Coupling and cohesion observations:
- Builders depend heavily on flat maps for optimistic validation but remain decoupled from Postgres execution.
- DDL generators are intentionally low-level, accepting quoted identifiers and validated definitions.
- The runner coordinates both immediate and deferred paths, keeping schema-affecting logic cohesive.
- Standard objects integrate into the runner as part of application bootstrap or migration setup.

Circular risks:
- The metadata layer should not import database-layer code directly; database concerns remain in `workspace_migrations`.
- Shared enums and names must be imported carefully to avoid circular module boundaries.

**Section sources**
- [mod.rs:1-11](file://rust/crates/server/src/metadata/mod.rs#L1-L11)
- [workspace_migrations_mod.rs:1-6](file://rust/crates/server/src/workspace_migrations/mod.rs#L1-L6)

## Performance Considerations
- **Concurrent index creation**: DDL supports creating indexes concurrently to avoid holding long table locks, though concurrent creation cannot run inside an active transaction.
- **Deferred work**: Long-running or expensive schema operations can be queued and retried with backoff, allowing immediate metadata mutations without blocking the calling request.
- **Lock timeouts**: Runner constants define DDL lock behavior, reducing deadlock risk across instances.
- **Optimistic builds**: Builders validate against in-memory maps first, avoiding repeated database reads during mutation planning.
- **Batch processing**: The worker processes operations in configurable batches and recovers stale executions periodically.

Best practices:
- Use deferred execution for large backfills, full reindexes, or heavy constraint validations.
- Prefer selective WHERE-based partial indexes for filtered subsets of data.
- Keep metadata mutation payloads small and idempotent where practical.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

Common failure categories and their likely locations:

| Symptom | Likely area | What to inspect |
|---|---|---|
| GraphQL request rejected before reaching business logic | Metadata API | Request size, body parsing, operation selection, public-root-field policy |
| Validation says object already exists | Object builder | Universal identifier uniqueness check |
| Field creation fails due to missing parent | Field builder | Parent object lookup and remote-object rules |
| Enum field rejected | Field builder | Requirement for at least one option |
| Index creation fails with unsupported type or clause | Index builder and DDL index module | Allowed index types and allowed WHERE clauses |
| DDL lock timeout or schema locked | Runner | Workspace migration execution and DDL lock handling |
| Deferred operation never runs | Worker | Pending queue status, backoff schedule, stale recovery |
| Column type unknown during migration | Column definitions | Supported `FieldMetadataType` mapping |

Recommended debugging steps:
1. Inspect builder validation errors, which contain error codes and minimal serialized entity context.
2. Confirm the field type is supported by the column definition mapper.
3. Check whether the change is schema-affecting and therefore routed through the runner.
4. Look at deferred operation status and retry counts when a migration appears stalled.
5. Validate generated SQL against known-good patterns in DDL tests.

**Section sources**
- [api.rs:60-200](file://rust/crates/server/src/metadata/api.rs#L60-L200)
- [object_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/object.rs#L1-L200)
- [field_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)
- [index_actions.rs:1-200](file://rust/crates/server/src/metadata/builders/index.rs#L1-L200)
- [column_defs.rs:120-200](file://rust/crates/server/src/workspace_migrations/column_defs.rs#L120-L200)
- [ddl_index.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L200)
- [runner.rs:1-120](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L120)
- [worker.rs:80-197](file://rust/crates/server/src/workspace_migrations/worker.rs#L80-L197)

## Conclusion
The Nudge metadata engine turns declarative metadata into durable Postgres schemas at runtime. Builders validate intentions, flat models carry stable identifiers, DDL generates safe and tested SQL, and the workspace migration runner coordinates execution—either immediately or deferred—so teams can evolve objects, fields, indexes, and relationships without redeploying the server.

To extend the system safely:
- Model the new concept first in flat metadata and builders.
- Validate relationships and uniqueness explicitly.
- Map field types to robust PostgreSQL storage representations.
- Generate DDL through the DDL layer to preserve escaping, constraints, and naming semantics.
- Defer expensive schema operations and rely on the worker for reliable background completion.

[No sources needed since this section summarizes without analyzing specific files]