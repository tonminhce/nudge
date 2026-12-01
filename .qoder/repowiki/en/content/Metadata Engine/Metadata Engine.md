# Metadata Engine

<cite>
**Referenced Files in This Document**   
- [metadata/mod.rs](file://rust/crates/server/src/metadata/mod.rs)
- [metadata/api.rs](file://rust/crates/server/src/metadata/api.rs)
- [metadata/actions.rs](file://rust/crates/server/src/metadata/actions.rs)
- [metadata/builders.rs](file://rust/crates/server/src/metadata/builders.rs)
- [metadata/builders/object.rs](file://rust/crates/server/src/metadata/builders/object.rs)
- [metadata/builders/field.rs](file://rust/crates/server/src/metadata/builders/field.rs)
- [metadata/builders/index.rs](file://rust/crates/server/src/metadata/builders/index.rs)
- [metadata/builders/matrix.rs](file://rust/crates/server/src/metadata/builders/matrix.rs)
- [metadata/flat/object.rs](file://rust/crates/server/src/metadata/flat/object.rs)
- [metadata/flat/field.rs](file://rust/crates/server/src/metadata/flat/field.rs)
- [metadata/flat/index.rs](file://rust/crates/server/src/metadata/flat/index.rs)
- [metadata/flat/enums.rs](file://rust/crates/server/src/metadata/flat/enums.rs)
- [metadata/validate.rs](file://rust/crates/server/src/metadata/validate.rs)
- [validation/mod.rs](file://rust/crates/server/src/validation/mod.rs)
- [validation/scalars.rs](file://rust/crates/server/src/validation/scalars.rs)
- [validation/composites.rs](file://rust/crates/server/src/validation/composites.rs)
- [workspace_migrations/runner.rs](file://rust/crates/server/src/workspace_migrations/runner.rs)
- [workspace_migrations/ddl/mod.rs](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs)
- [workspace_migrations/ddl/table.rs](file://rust/crates/server/src/workspace_migrations/ddl/table.rs)
- [workspace_migrations/ddl/column.rs](file://rust/crates/server/src/workspace_migrations/ddl/column.rs)
- [workspace_migrations/ddl/index.rs](file://rust/crates/server/src/workspace_migrations/ddl/index.rs)
- [workspace_migrations/ddl/enum_types.rs](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [System Architecture](#system-architecture)
3. [Metadata Model and Builder Layer](#metadata-model-and-builder-layer)
4. [Field Type System](#field-type-system)
5. [Validation Framework](#validation-framework)
6. [DDL and Workspace Migration System](#ddl-and-workspace-migration-system)
7. [Runtime Query and API Integration](#runtime-query-and-api-integration)
8. [Examples](#examples)
9. [Performance and Operational Considerations](#performance-and-operational-considerations)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction

Nudge's metadata engine is a runtime system that lets applications define custom objects, fields, relationships, indexes, and related business rules without redeploying server code. Instead of hard-coded data models, object definitions live as flat metadata entities. Those definitions are validated, turned into executable migration operations, applied to the PostgreSQL workspace schema, and then exposed through query interfaces such as GraphQL.

At its core, the system separates four concerns:

- **Metadata model**: A flat, serializable representation of objects, fields, indices, and related entities.
- **Builder layer**: Programmatic builders that create metadata actions while enforcing validation and side effects.
- **Workspace migration system**: Code that translates metadata actions into safe PostgreSQL DDL changes.
- **Runtime layer**: Validation, query execution, and an API boundary through which clients modify and consume dynamic schemas.

The primary goal is dynamic extensibility with strong safety guarantees: invalid configurations fail early during metadata construction or cross-entity validation, and schema mutations go through controlled migration logic rather than ad-hoc SQL generation at runtime.

**Section sources**
- [metadata/mod.rs:1-11](file://rust/crates/server/src/metadata/mod.rs#L1-L11)

## System Architecture

The metadata engine lives inside the server crate. Its structure is layered by responsibility rather than by feature monoliths:

| Layer | Directory | Purpose |
|---|---|---|
| API boundary | `metadata/api` | GraphQL request routing, error mapping, public/private field enforcement |
| Metadata types | `metadata/flat` | Flat domain structures for objects, fields, indices, enums, maps, and timestamps |
| Builders | `metadata/builders` | Programmatic construction, per-entity validation, update/delete handling, and cascading side effects |
| Orchestration and validation | `metadata/aggregate.rs`, `metadata/validate.rs`, `metadata/actions.rs` | Cross-entity validation, action enumeration, metadata name registry |
| Schema migration | `workspace_migrations` | Runner, column definitions, DDL generators, enum types, index DDL, deferred execution |
| Data validation | `validation` | Field-level validators for scalar, composite, network, date, and record payloads |

```mermaid
graph TB
    Client["Client"]
    Api["Metadata GraphQL API"]
    Handlers["Request Handlers"]
    Builders["Metadata Builders"]
    Validator["Cross-Entity Validator"]
    Actions["Action Registry"]
    Runner["Workspace Migration Runner"]
    Ddl["DDL Generators"]
    Postgres["PostgreSQL Workspace Schema"]
    QueryLayer["Query Runner and Repository Layer"]

    Client --> Api
    Api --> Handlers
    Handlers --> Builders
    Builders --> Validator
    Builders --> Actions
    Actions --> Runner
    Runner --> Ddl
    Ddl --> Postgres
    Runner --> Postgres
    Postgres --> QueryLayer
    QueryLayer --> Client
```

**Diagram sources**
- [metadata/api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)
- [metadata/builders/object.rs:1-200](file://rust/crates/server/src/metadata/builders/object.rs#L1-L200)
- [metadata/builders/matrix.rs:1-200](file://rust/crates/server/src/metadata/builders/matrix.rs#L1-L200)
- [metadata/validate.rs:1-200](file://rust/crates/server/src/metadata/validate.rs#L1-L200)
- [workspace_migrations/runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)
- [workspace_migrations/ddl/table.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L1-L200)

### Entry Points

The metadata subsystem exposes itself primarily as a GraphQL endpoint. The router mounts a root route that accepts both GET and POST requests, reads request bodies safely, parses GraphQL payloads, selects operations, and dispatches them through handlers. It also validates that only configured metadata root fields can be queried or mutated.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Router as "GraphQL Router"
    participant Parser as "Request Parser"
    participant Dispatcher as "Handler Dispatcher"
    participant Runner as "Migration Runner"
    participant Db as "PostgreSQL"

    Client->>Router: HTTP request
    Router->>Parser: Parse body and variables
    Parser-->>Router: Execution request
    Router->>Router: Validate operation kind and root field
    Router->>Dispatcher: Dispatch selected operation
    Dispatcher->>Runner: Create metadata actions when needed
    Runner->>Db: Apply DDL changes
    Db-->>Runner: Outcome
    Runner-->>Dispatcher: Action report or error
    Dispatcher-->>Client: GraphQL response
```

**Diagram sources**
- [metadata/api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)
- [workspace_migrations/runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)

**Section sources**
- [metadata/api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)

## Metadata Model and Builder Layer

### Metadata Types and Names

The metadata layer treats everything as a flat entity keyed by universal identifiers. Central enumerations include:

- `MetadataName`: the canonical name of a metadata entity such as object, field, option, view, permission, index, workflow, or search field metadata.
- `FieldMetadataType`: the field type enum used across definitions.
- `IndexType`: supported PostgreSQL index implementation, currently including B-tree and GIN-like representations.
- `ObjectOpenRecordIn`: how an object record is opened in the UI, such as side panel or record page.

These types are defined under `metadata/flat/enums.rs` and referenced throughout builders, validation, and DDL generation.

### Flat Model Structure

#### Objects

A flat object definition includes identifiers, application/workspace context, singular/plural names, labels, visibility flags, UI behavior flags, relationship to a label identifier field, optional image identifier field, audit logging configuration, duplicate criteria, shortcut configuration, and associations such as fields, indices, search fields, views, permissions, and page layout entries.

It also contains a deprecated target table name marker so old references do not accidentally become production defaults.

#### Fields

A flat field definition includes:

- Identifier and scope fields.
- Field type.
- Human-facing name and label.
- Description, icon, and display configuration.
- Lifecycle flags: active, system-owned, system-side-effect, nullable, unique, searchable, audit-logged, UI-editable.
- Optional default value, overrides, and settings.
- Relation pointers for typed relations or morph relations.
- Associations for search indexing and row-level permissions.
- Timestamps and application identity.

#### Indices

Flat index metadata includes:

- Universal identifier and application/workspace context.
- Target object identifier.
- Uniqueness flag.
- Optional filtered index where clause.
- Index type.
- Whether the index is generated by the system as a side effect.
- Ordered collection of indexed field references, optionally including sub-field paths.

```mermaid
erDiagram
  OBJECT_METADATA {
    uuid id PK
    string universal_identifier UK
    uuid application_id
    uuid workspace_id
    string name_singular
    string name_plural
    boolean is_system
    boolean is_active
    boolean is_searchable
    string application_universal_identifier
  }

  FIELD_METADATA {
    uuid id PK
    string universal_identifier UK
    uuid object_metadata_id FK
    string field_type
    string name
    string label
    boolean is_nullable
    boolean is_unique
    boolean is_relation_or_morph
    string application_universal_identifier
  }

  INDEX_METADATA {
    uuid id PK
    string universal_identifier UK
    uuid object_metadata_id FK
    boolean is_unique
    string index_type
    boolean is_system_side_effect
  }

  OBJECT_METADATA ||--o{ FIELD_METADATA : "contains"
  OBJECT_METADATA ||--o{ INDEX_METADATA : "owns"
```

**Diagram sources**
- [metadata/flat/object.rs:1-200](file://rust/crates/server/src/metadata/flat/object.rs#L1-L200)
- [metadata/flat/field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [metadata/flat/index.rs:1-142](file://rust/crates/server/src/metadata/flat/index.rs#L1-L142)
- [metadata/flat/enums.rs:1-120](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L120)

### Builder Pattern

Each mutable metadata category has a dedicated builder implementation. They share a common interface:

| Component | Responsibility |
|---|---|
| `ObjectActionsBuilder` | Validates and transforms object metadata CRUD inputs |
| `FieldActionsBuilder` | Validates fields against parent objects, names, availability, enums, and platform constraints |
| `IndexActionsBuilder` | Validates index uniqueness, ownership, field existence, and configuration consistency |
| `FlatEntityOperationsMatrix` | Buckets all proposed create, update, and delete operations by metadata name |
| `expand_matrix_with_side_effects` | Derives dependent deletions when related fields disappear |

Builders return `UniversalAction` variants wrapped in results or failure reports. They receive build options describing whether a request comes from a system build, the standard application, or another caller.

#### Object Builder

The object builder enforces:

- Duplicate universal identifier rejection on creation.
- Remote object limitations.
- Name and label validation tied to parent object context.
- Disabled object permission actions validation.
- Deletion restrictions for remote objects, system-owned objects, and standard application objects.
- Update path transformation when existing records are being modified.

#### Field Builder

The field builder enforces:

- Parent object existence.
- Duplicate field universal identifiers within an object.
- Read-only mutation of remote object fields.
- Name availability validation relative to existing fields.
- Platform control over searchable fields unless explicitly allowed.
- Synchronization between field label and name when requested.
- Enum fields requiring at least one option value.

#### Index Builder

The index builder enforces:

- Unique index identifiers.
- Correct association with an existing object.
- Referential validity for indexed fields.
- Safe index updates by removing the current version before validating the replacement.

#### Side Effect Matrix

When fields are deleted, dependent metadata may also need deletion:

- Field option entries referencing the field.
- Search field entries referencing the field or its search vector column.
- System-generated unique indexes backing a now-removed unique field.

```mermaid
flowchart TD
    Start(["Proposed Mutation"]) --> BuildActions["Build Flat Entity Actions"]
    BuildActions --> Bucket["Bucket by Metadata Name"]
    Bucket --> Expand["Expand Side Effects"]
    Expand --> FieldDelete{"Field Deletions?"}
    FieldDelete -->|No| FinalMatrix["Final Operation Matrix"]
    FieldDelete -->|Yes| DependentDeletes["Compute Option/Delete/Search/Index Dependents"]
    DependentDeletes --> AddDependencies["Add to Matrix Buckets"]
    AddDependencies --> FinalMatrix
```

**Diagram sources**
- [metadata/builders/matrix.rs:1-200](file://rust/crates/server/src/metadata/builders/matrix.rs#L1-L200)

**Section sources**
- [metadata/builders.rs:1-200](file://rust/crates/server/src/metadata/builders.rs#L1-L200)
- [metadata/builders/object.rs:1-200](file://rust/crates/server/src/metadata/builders/object.rs#L1-L200)
- [metadata/builders/field.rs:1-200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)
- [metadata/builders/index.rs:1-200](file://rust/crates/server/src/metadata/builders/index.rs#L1-L200)
- [metadata/builders/matrix.rs:1-200](file://rust/crates/server/src/metadata/builders/matrix.rs#L1-L200)

## Field Type System

The field type system is central to Nudge’s dynamic schema because it determines how values are stored, validated, indexed, and presented. The canonical enum includes scalars, composites, selection-based enums, relations, morph relations, JSON, search vectors, and auxiliary types such as full name, actor, currency, position, rating, array, rich text, emails, phones, links, address, files, UUID, and text.

| Category | Examples | Semantic Meaning |
|---|---|---|
| Scalar-like | Text, Number, Numeric, Boolean, Date, DateTime, Uuid, RawJson, Position | Stores a single simple value |
| Composite | FullName, Actor, Address, Currency, Emails, Phones, Links, Files, RichText | Stores structured nested data |
| Selection enums | Select, MultiSelect, Rating | Stores user-constrained textual or enumerated choices |
| Relations | Relation, MorphRelation | Connects to another object or polymorphic target |
| Auxiliary | Array, TsVector | Internal or platform-assisted types |
| Storage/search | TsVector | Generated PostgreSQL search column |

The type provides helpers:

- String serialization and parsing.
- Relation detection via `is_relation_or_morph`.
- Enum detection via `is_enum_type`.
- Composite detection via `is_composite`.

This matters during builder validation, DDL column generation, composite value validation, and search index construction.

### Field Metadata Shape vs Runtime Value Shape

Field metadata describes schema structure: type, nullability, uniqueness, searchability, relation targets, defaults, and options. Runtime field values are separate payloads validated by the validation layer. A field’s metadata tells the runner and validator what shape to expect, while the validators enforce actual incoming JSON.

```mermaid
classDiagram
    class FieldMetadataType {
        +as_str() string
        +parse(raw) FieldMetadataType
        +is_relation_or_morph() bool
        +is_enum_type() bool
        +is_composite() bool
    }

    class FlatFieldMetadata {
        +string universal_identifier
        +string field_type
        +bool is_nullable
        +bool is_unique
        +bool is_searchable
        +json options
        +json default_value
        +json settings
        +uuid relation_target_field_metadata_id
    }

    class RecordValidator {
        +validate_for_runner(model, records)
        +validate_record_for_runner(model, record)
        +validate_data_for_runner(model, data)
    }

    FieldMetadataType --> FlatFieldMetadata : "describes"
    FlatFieldMetadata --> RecordValidator : "controls runtime validation"
```

**Diagram sources**
- [metadata/flat/enums.rs:1-242](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L242)
- [metadata/flat/field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [validation/mod.rs:1-72](file://rust/crates/server/src/validation/mod.rs#L1-L72)

**Section sources**
- [metadata/flat/enums.rs:1-242](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L242)
- [metadata/flat/field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)

## Validation Framework

Validation operates at two levels:

1. **Metadata-level validation**: Ensures programmatic definitions are well-formed and consistent before they are persisted as part of the schema design.
2. **Data-level validation**: Ensures runtime record values match field metadata and business rules.

### Metadata-Level Validation

Metadata validation includes:

- Per-entity builder checks described above.
- Cross-entity transversal validation, including universal identifier uniqueness across entity kinds.
- Default value and option integrity for fields.
- Special rules for label identifier and searchable field types.

The cross-entity validator collects failures into an orchestrator failure report and groups them by metadata name. This makes it possible to present clean diagnostics even when many related entities are involved in one mutation.

### Data-Level Validation

The data validation layer exports a unified set of validators for runners and other consumers:

| Validator | Input Behavior |
|---|---|
| Scalar validators | Enforce strings, numbers, booleans, UUIDs, dates, date-times, raw JSON, arrays |
| Composite validators | Enforce structured payloads like emails, phones, addresses, currency, links, files, rich text, full name, actors |
| Record validators | Walk a record map according to an `ObjectModel`, applying field-specific validation |
| Network/date/helpers | Provide reusable utilities for URL/domain/email/UUID formats and numeric inspection |

Key runtime entry points are:

- `validate_for_runner`
- `validate_record_for_runner`
- `validate_records_data`
- `validate_data_for_runner`

These wrap field validation errors into runner-aware errors, allowing query operations to reject malformed input consistently regardless of origin.

```mermaid
flowchart TD
    Request["Incoming Record Data"] --> LookupModel["Resolve Object Model from Metadata"]
    LookupModel --> ValidateData["Run Validation Pipeline"]
    ValidateData --> ScalarChecks["Validate Scalars"]
    ValidateData --> CompositeChecks["Validate Composites"]
    ScalarChecks --> Valid{"Valid?"}
    CompositeChecks --> Valid
    Valid -->|Yes| Accept["Accept Record"]
    Valid -->|No| Error["Return ValidationError"]
```

**Diagram sources**
- [validation/mod.rs:1-72](file://rust/crates/server/src/validation/mod.rs#L1-L72)
- [validation/scalars.rs:1-200](file://rust/crates/server/src/validation/scalars.rs#L1-L200)
- [validation/composites.rs:1-200](file://rust/crates/server/src/validation/composites.rs#L1-L200)

**Section sources**
- [metadata/validate.rs:1-200](file://rust/crates/server/src/metadata/validate.rs#L1-L200)
- [validation/mod.rs:1-72](file://rust/crates/server/src/validation/mod.rs#L1-L72)
- [validation/scalars.rs:1-200](file://rust/crates/server/src/validation/scalars.rs#L1-L200)
- [validation/composites.rs:1-200](file://rust/crates/server/src/validation/composites.rs#L1-L200)

## DDL and Workspace Migration System

The DDL generation system converts metadata into PostgreSQL changes. It does not blindly generate SQL strings; it goes through typed definitions and guarded generators.

### Runner Responsibilities

The workspace migration runner:

- Determines whether a metadata change is schema-affecting.
- Converts `WorkspaceMigration` actions into concrete PostgreSQL operations.
- Uses column definitions, enum type generators, table generators, column alter helpers, and index generators.
- Produces structured errors such as locked DDL operations, missing applications/workspaces, unsupported metadata names, and deferred operation conflicts.
- Integrates with composite column generation and search vector computation helpers.

The runner identifies schema-affecting metadata types explicitly, focusing on objects, fields, field options, and indices.

### DDL Modules

| Module | Role |
|---|---|
| `table.rs` | Creates, drops, and renames tables; adds primary key fallback for empty tables |
| `column.rs` | Adds/drops/renames columns, alters defaults, backfills nullable changes |
| `index.rs` | Creates/drops/rename indexes with concurrency and transaction awareness |
| `enum_types.rs` | Creates, drops, renames enums and values; upserts enum values safely |
| `error.rs` and `escape.rs` | Encapsulate DDL-specific errors and identifier/literal quoting |

### Table Generation Rules

Table creation uses generated column definitions, and if no columns are provided, it falls back to a bare schema-compliant primary key column. This ensures even newly created placeholder tables remain structurally valid.

### Index Generation Rules

Index creation supports:

- Unique indexes.
- Configurable index types with an allowlist.
- Allowed filtered `WHERE` clauses for partial indexes.
- Concurrent and non-concurrent index creation modes.
- Transaction safety: concurrent index creation is rejected while a transaction is active.

### Enum Type Generation

For selection-style fields, enum values become PostgreSQL enum types. The generator supports:

- Creation with sanitized literal values.
- Dropping and renaming enums.
- Adding enum values with ordering hints.
- Upserting enum values.
- Renaming enum values.

This lets dynamic selection fields evolve without recreating database types manually.

```mermaid
flowchart TD
    MetaChange["Metadata Change"] --> Categorize["Categorize by MetadataName"]
    Categorize --> ColumnDef["Generate Column Definitions"]
    Categorize --> EnumGen["Generate Enum Definitions"]
    Categorize --> TableGen["Generate Table Operations"]
    Categorize --> IndexGen["Generate Index Operations"]
    ColumnDef --> Sql["PostgreSQL DDL"]
    EnumGen --> Sql
    TableGen --> Sql
    IndexGen --> Sql
    Sql --> ExecutedSchema["Workspace PostgreSQL Schema"]
```

**Diagram sources**
- [workspace_migrations/runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)
- [workspace_migrations/ddl/table.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L1-L200)
- [workspace_migrations/ddl/column.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L1-L200)
- [workspace_migrations/ddl/index.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L200)
- [workspace_migrations/ddl/enum_types.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L1-L200)

**Section sources**
- [workspace_migrations/runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)
- [workspace_migrations/ddl/mod.rs:1-106](file://rust/crates/server/src/workspace_migrations/ddl/mod.rs#L1-L106)
- [workspace_migrations/ddl/table.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/table.rs#L1-L200)
- [workspace_migrations/ddl/column.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/column.rs#L1-L200)
- [workspace_migrations/ddl/index.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L200)
- [workspace_migrations/ddl/enum_types.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/enum_types.rs#L1-L200)

## Runtime Query and API Integration

The metadata engine is consumed by the runtime through several layers:

1. **GraphQL API**: Routes request bodies, maps authentication errors, and enforces that only permitted metadata root fields are accessible.
2. **Handlers and service layer**: Dispatches specific GraphQL operations to metadata builders or readers.
3. **Query layer**: Uses compiled object models and repository/SQL generation to execute queries against dynamically created tables and columns.
4. **Validation middleware**: Applies runtime field validation before persistence operations.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant Graphql as "GraphQL Endpoint"
    participant Handler as "Metadata Handler"
    participant Builder as "Object/Field/Index Builder"
    participant Validator as "Data Validator"
    participant Runner as "Migration Runner"
    participant Repo as "Query Repository"

    Client->>Graphql: Mutation to create/update metadata
    Graphql->>Handler: Parse operation
    Handler->>Builder: Validate and build actions
    Builder-->>Handler: Action matrix or errors
    Handler->>Runner: Apply schema-affecting actions
    Runner-->>Handler: Migration result
    Handler->>Repo: Execute runtime query
    Repo->>Validator: Validate record data
    Validator-->>Repo: Validated data or error
    Repo-->>Client: Response
```

**Diagram sources**
- [metadata/api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)
- [metadata/builders/object.rs:1-200](file://rust/crates/server/src/metadata/builders/object.rs#L1-L200)
- [workspace_migrations/runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)
- [validation/mod.rs:1-72](file://rust/crates/server/src/validation/mod.rs#L1-L72)

**Section sources**
- [metadata/api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)
- [metadata/actions.rs:1-200](file://rust/crates/server/src/metadata/actions.rs#L1-L200)

## Examples

### Defining a Custom Object

To define a new business object programmatically:

1. Construct a flat object metadata structure with:
   - A unique universal identifier.
   - Application and workspace identifiers.
   - Singular and plural names and labels.
   - Visibility and UI flags.
   - Optional label and image identifier field associations.
2. Use the object action builder to validate creation.
3. Reject duplicates, remote objects, reserved keywords, and protected system or standard application objects as required by builder rules.

Example conceptual shape:

- Universal identifier: application-scoped stable ID.
- Name singular: e.g., `Project`.
- Name plural: e.g., `Projects`.
- Label singular: e.g., `Project`.
- Label plural: e.g., `Projects`.
- Is system: `false`.
- Is active: `true`.
- Is searchable: determined based on object needs.
- Is UI editable/creatable: enabled for custom business entities.

**Section sources**
- [metadata/flat/object.rs:1-200](file://rust/crates/server/src/metadata/flat/object.rs#L1-L200)
- [metadata/builders/object.rs:1-200](file://rust/crates/server/src/metadata/builders/object.rs#L1-L200)

### Defining Fields and Field Validations

Fields are attached to a parent object using the field builder. Validation covers:

- Parent object existence.
- Field name availability.
- Label/name synchronization requirement when requested.
- Enum constraint requiring at least one option.
- Platform-controlled searchable fields.

Concrete field examples:

| Field Purpose | Recommended Type | Notes |
|---|---|---|
| Short descriptive text | Text or String-like type | Nullable, optional length constraints may come from higher-level rules |
| Numeric amount | Number/Numeric | Use numeric validator behavior depending on precision expectations |
| Email address | Composite Emails | Validated as structured payload |
| Phone number | Composite Phones | Structured primary/additional phone data |
| Status choice | Select/MultiSelect/Rating | Requires explicit option values |
| Relationship link | Relation | Requires target object and relation target field |
| Generic document | Files | Composite file metadata, subject to additional validators |

For scalar validation, use the exported field validators. For composite validation, use composite validators such as email, phone, currency, address, rich text, links, and file metadata handlers.

**Section sources**
- [metadata/builders/field.rs:1-200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)
- [metadata/flat/field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [metadata/flat/enums.rs:1-242](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L242)
- [validation/scalars.rs:1-200](file://rust/crates/server/src/validation/scalars.rs#L1-L200)
- [validation/composites.rs:1-200](file://rust/crates/server/src/validation/composites.rs#L1-L200)

### Defining Index Specifications

Indices should describe performance and uniqueness constraints rather than internal implementation details. Example patterns:

| Index Scenario | Configuration Recommendation |
|---|---|
| Simple lookup performance | BTREE index on one or more fields |
| Full-text-like search vector filtering | Appropriate index type selected by metadata configuration |
| Soft-delete optimization | Filtered index with a restricted where clause |
| Business uniqueness | Unique index over one field when the database needs uniqueness enforcement beyond constraints |

Index builder rules require the target object to exist, the indexed field to exist, and the index identifier to be unique. Unique system-generated indexes are tracked separately so they can be safely dropped when the underlying field is removed.

**Section sources**
- [metadata/builders/index.rs:1-200](file://rust/crates/server/src/metadata/builders/index.rs#L1-L200)
- [metadata/flat/index.rs:1-142](file://rust/crates/server/src/metadata/flat/index.rs#L1-L142)
- [workspace_migrations/ddl/index.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L200)

### End-to-End Dynamic Definition Flow

A typical runtime flow for adding a custom object:

```mermaid
flowchart LR
    Client["Client"] --> BuildObj["Create Object Metadata"]
    BuildObj --> BuildField["Create Field Metadata"]
    BuildField --> BuildIndex["Create Index Metadata"]
    BuildIndex --> Validate["Cross-Entity Validation"]
    Validate --> Matrix["Side Effect Expansion"]
    Matrix --> Apply["Apply Workspace Migration"]
    Apply --> Schema["PostgreSQL Workspace Schema"]
```

**Diagram sources**
- [metadata/builders.rs:1-200](file://rust/crates/server/src/metadata/builders.rs#L1-L200)
- [metadata/validate.rs:1-200](file://rust/crates/server/src/metadata/validate.rs#L1-L200)
- [metadata/builders/matrix.rs:1-200](file://rust/crates/server/src/metadata/builders/matrix.rs#L1-L200)
- [workspace_migrations/runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)

## Performance and Operational Considerations

### Validation Cost

Metadata builders perform repeated lookups in optimistic maps. Most maps are keyed by universal identifiers, giving efficient lookup characteristics. Cross-entity validation and side effect expansion operate over collections of metadata entities, so large deployments with many objects, fields, options, search fields, and indices should be tested for batch mutation cost.

### DDL Concurrency and Transactions

Index creation supports concurrent builds but rejects concurrent index creation inside active transactions. This avoids PostgreSQL operational issues and keeps migrations predictable. Table and column operations follow safer incremental patterns, especially through generated column definitions and conditional addition helpers.

### Search Indexing

Search-related metadata requires special handling because it may involve generated search vector columns, additional indexes, and search vector rebuilding targets. When fields change, search dependencies must be accounted for to keep search capability consistent.

### Cache and Maps

Metadata builders and matrices depend on in-memory map structures for optimistic state during validation. Changes to these maps must remain consistent after each mutation step so downstream builders see accurate referential context.

### Operational Errors

The runner distinguishes operational scenarios:

- DDL locks held by other instances.
- Deferred workspace migration operations still in progress.
- Missing application or workspace identifiers.
- Unsupported metadata name transitions.
- Database or DDL execution failures.

These codes help operators diagnose infrastructure and deployment problems separate from user input errors.

**Section sources**
- [workspace_migrations/runner.rs:1-200](file://rust/crates/server/src/workspace_migrations/runner.rs#L1-L200)
- [workspace_migrations/ddl/index.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L200)
- [metadata/builders/matrix.rs:1-200](file://rust/crates/server/src/metadata/builders/matrix.rs#L1-L200)

## Troubleshooting Guide

### Cannot Create Object Because Universal Identifier Already Exists

**Likely cause:** A different metadata entity already owns the same universal identifier.  
**Relevant checks:**

- Confirm the intended object universal identifier does not conflict with existing objects, fields, indices, options, or search fields.
- Review cross-entity universal identifier uniqueness validation.
- Check that applications and workspaces are correctly scoped.

**Section sources**
- [metadata/validate.rs:1-200](file://rust/crates/server/src/metadata/validate.rs#L1-L200)
- [metadata/actions.rs:1-200](file://rust/crates/server/src/metadata/actions.rs#L1-L200)

### Field Creation Fails With Object Metadata Not Found

**Likely cause:** The parent object metadata was not loaded or does not exist in the optimistic maps.  
**Relevant checks:**

- Verify the parent object exists before creating fields.
- Ensure object mutations have been applied successfully prior to field mutations.
- Check that the object belongs to the expected application and workspace.

**Section sources**
- [metadata/builders/field.rs:1-200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)

### Enum Field Requires Options

**Likely cause:** A select, multi-select, or rating field has no enum option values.  
**Relevant checks:**

- Add at least one option for enum-style fields.
- Ensure options belong to the correct field.
- Validate options before finalizing the field definition.

**Section sources**
- [metadata/builders/field.rs:1-200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)
- [metadata/flat/enums.rs:1-242](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L242)

### Index Creation Fails With Invalid Where Clause or Index Type

**Likely cause:** The index where clause or index type is not allowed by the DDL generator.  
**Relevant checks:**

- Use only allowed filtered index where clauses.
- Use supported index types.
- Avoid concurrent index creation inside transactions.

**Section sources**
- [workspace_migrations/ddl/index.rs:1-200](file://rust/crates/server/src/workspace_migrations/ddl/index.rs#L1-L200)

### GraphQL Metadata Requests Are Rejected for Unknown Root Fields

**Likely cause:** Only configured metadata root fields are exposed at the GraphQL root.  
**Relevant checks:**

- Use supported metadata query/mutation root fields.
- Verify client requests are targeting the correct endpoint.
- Check authentication and authorization mappings when requests appear unauthorized.

**Section sources**
- [metadata/api.rs:1-200](file://rust/crates/server/src/metadata/api.rs#L1-L200)

## Conclusion

Nudge’s metadata engine separates schema design from runtime application code. Developers define objects, fields, relations, and indexes as flat metadata; builders enforce correctness and derive safe side effects; the workspace migration system turns those definitions into robust PostgreSQL changes; and the validation and query layers expose a consistent runtime contract.

This architecture supports dynamic object and field creation without redeployment, while keeping database schema evolution auditable, constrained, and safe. By following the builder contracts, respecting field types, and using the provided DDL and validation APIs, teams can evolve their data model rapidly while retaining strong consistency guarantees.