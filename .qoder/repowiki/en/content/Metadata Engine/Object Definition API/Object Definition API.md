# Object Definition API

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [mod.rs (metadata module)](file://rust/crates/server/src/metadata/mod.rs)
- [builders.rs (builder orchestration layer)](file://rust/crates/server/src/metadata/builders.rs)
- [object.rs (object actions builder)](file://rust/crates/server/src/metadata/builders/object.rs)
- [index.rs (index actions builder)](file://rust/crates/server/src/metadata/builders/index.rs)
- [field.rs (field actions builder)](file://rust/crates/server/src/metadata/builders/field.rs)
- [field_option.rs (field option actions builder)](file://rust/crates/server/src/metadata/builders/field_option.rs)
- [search_field.rs (search field actions builder)](file://rust/crates/server/src/metadata/builders/search_field.rs)
- [report.rs (builder validation report types)](file://rust/crates/server/src/metadata/builders/report.rs)
- [api.rs (GraphQL endpoint routing and pre-dispatch validator selection)](file://rust/crates/server/src/metadata/api.rs)
- [handlers.rs (GraphQL handlers, including getViews and view loading)](file://rust/crates/server/src/metadata/api/handlers.rs)
- [views.rs (view DTOs, query shapes, and mutations)](file://rust/crates/server/src/metadata/api/views.rs)
- [selection.rs (pre-dispatch selection, argument, and variable coercion validator)](file://rust/crates/server/src/metadata/api/selection.rs)
- [flat.rs (flat module reexports)](file://rust/crates/server/src/metadata/flat.rs)
- [enums.rs (field, index, relation, and object UI enums)](file://rust/crates/server/src/metadata/flat/enums.rs)
- [object.rs (object metadata schema)](file://rust/crates/server/src/metadata/flat/object.rs)
- [index.rs (index metadata schema)](file://rust/crates/server/src/metadata/flat/index.rs)
- [rows.rs (database row models and workspace maps loader)](file://rust/crates/server/src/metadata/flat/rows.rs)
- [validate.rs (cross-entity metadata validation utilities)](file://rust/crates/server/src/metadata/validate.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Pre-Dispatch Reference-Type Validation](#pre-dispatch-reference-type-validation)
7. [View Contract and Loading Behavior](#view-contract-and-loading-behavior)
8. [Dependency Analysis](#dependency-analysis)
9. [Performance Considerations](#performance-considerations)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction
This document explains the object definition API used at runtime to create and manage custom data objects in Nudge. The system lets applications describe entities such as customers, projects, tickets, or invoices, define their fields, relationships, indexes, permissions, search behavior, and business rules, and then materialize those definitions as live Postgres-backed records.

At a high level:
- Developers construct **metadata descriptors** describing objects, fields, options, indexes, and search configurations.
- A **pre-dispatch validator** inspects mutation payloads and nested GraphQL selections before variable coercion. Static reference failures answer `200 OK` without executing the mutation; coercable variable problems are returned with HTTP `400 Bad Request` after being collected.
- A **builder pipeline** validates descriptors against shared constraints and emits concrete actions.
- Validated builders produce **orchestration actions**, including metadata persistence and downstream migration effects such as DDL changes, search-vector rebuilds, and permission updates.
- The flat metadata model and its associated **row mappings** load workspace state from Postgres and assemble in-memory maps by universal identifiers, enabling efficient cross-entity references across the application.
- Queries that return views use a consolidated graph where parent view nodes carry nested `viewFields`, `viewFieldGroups`, `viewFilters`, `viewFilterGroups`, `viewSorts`, and `viewGroups`.

This capability is part of the metadata engine surface described in the repository README, which emphasizes a self-hosted Rust server backed by Postgres and an editable live data model.

**Section sources**
- [README.md:1-60](file://README.md#L1-L60)
- [README.md:110-180](file://README.md#L110-L180)
- [api.rs:195-235](file://rust/crates/server/src/metadata/api.rs#L195-L235)
- [selection.rs:2583-2641](file://rust/crates/server/src/metadata/api/selection.rs#L2583-L2641)

## Project Structure
The object definition API lives primarily under `rust/crates/server/src/metadata`. Its key subdirectories and files are:

| Area | Purpose | Key files |
|---|---|---|
| Metadata module entry | Declares public submodules for builders, flat model, validation, IDs, names, orders, and error handling | [`mod.rs`](file://rust/crates/server/src/metadata/mod.rs) |
| Builder orchestration | Defines the generic entity builder trait, validation contexts, diffing, and action construction helpers | [`builders.rs`](file://rust/crates/server/src/metadata/builders.rs) |
| Entity-specific builders | Validates and transforms inputs for objects, fields, field options, indexes, and search fields | [`builders/object.rs`](file://rust/crates/server/src/metadata/builders/object.rs), [`builders/field.rs`](file://rust/crates/server/src/metadata/builders/field.rs), [`builders/field_option.rs`](file://rust/crates/server/src/metadata/builders/field_option.rs), [`builders/index.rs`](file://rust/crates/server/src/metadata/builders/index.rs), [`builders/search_field.rs`](file://rust/crates/server/src/metadata/builders/search_field.rs) |
| Validation reporting | Produces structured per-entity validation errors consumed by API layers | [`builders/report.rs`](file://rust/crates/server/src/metadata/builders/report.rs) |
| GraphQL endpoint and pre-dispatch gate | Routes GraphQL requests, performs request-wide type checks, selects operations, and runs pre-dispatch validation | [`api.rs`](file://rust/crates/server/src/metadata/api.rs) |
| Pre-dispatch validator | Walks selection trees, input objects, enum values, scalar types, required arguments, and variables against a registry before coercion | [`api/selection.rs`](file://rust/crates/server/src/metadata/api/selection.rs) |
| GraphQL handlers | Dispatches operation names and implements view fetching, child loading, and view mutations | [`api/handlers.rs`](file://rust/crates/server/src/metadata/api/handlers.rs) |
| View contract | Exposes view DTOs, query shapes, and dedicated view mutations | [`api/views.rs`](file://rust/crates/server/src/metadata/api/views.rs) |
| Flat metadata model | Runtime-friendly schemas for objects, fields, options, indexes, and related types | [`flat/object.rs`](file://rust/crates/server/src/metadata/flat/object.rs), [`flat/index.rs`](file://rust/crates/server/src/metadata/flat/index.rs), [`flat/enums.rs`](file://rust/crates/server/src/metadata/flat/enums.rs) |
| Row-to-model mapping | Loads raw database rows and builds in-memory universal-identifier-based maps | [`flat/rows.rs`](file://rust/crates/server/src/metadata/flat/rows.rs) |
| Cross-entity validation | Shared rules for label identifiers, searchable fields, type compatibility, and permission-related references | [`validate.rs`](file://rust/crates/server/src/metadata/validate.rs) |

```mermaid
graph TB
    MetadataMod["Metadata module<br/>rust/crates/server/src/metadata/mod.rs"] --> ApiEntrypoint["GraphQL endpoint and pre-dispatch gate<br/>api.rs"]
    MetadataMod --> BuildersEntry["Builders orchestration<br/>rust/crates/server/src/metadata/builders.rs"]
    MetadataMod --> FlatModel["Flat model<br/>rust/crates/server/src/metadata/flat.rs"]
    MetadataMod --> Validate["Validation utilities<br/>rust/crates/server/src/metadata/validate.rs"]

    ApiEntrypoint --> SelectionValidator["Reference-type validator<br/>api/selection.rs"]
    ApiEntrypoint --> Handlers["GraphQL handlers<br/>api/handlers.rs"]
    Handlers --> Views["View contract<br/>api/views.rs"]

    BuildersEntry --> ObjectBuilder["Object builder<br/>builders/object.rs"]
    BuildersEntry --> FieldBuilder["Field builder<br/>builders/field.rs"]
    BuildersEntry --> OptionBuilder["Field option builder<br/>builders/field_option.rs"]
    BuildersEntry --> IndexBuilder["Index builder<br/>builders/index.rs"]
    BuildersEntry --> SearchFieldBuilder["Search field builder<br/>builders/search_field.rs"]

    FlatModel --> FlatEnums["Enums<br/>flat/enums.rs"]
    FlatModel --> FlatObject["Object schema<br/>flat/object.rs"]
    FlatModel --> FlatIndex["Index schema<br/>flat/index.rs"]
    FlatModel --> Rows["Row mapping<br/>flat/rows.rs"]
```

**Diagram sources**
- [mod.rs (metadata module):1-11](file://rust/crates/server/src/metadata/mod.rs#L1-L11)
- [api.rs:195-235](file://rust/crates/server/src/metadata/api.rs#L195-L235)
- [handlers.rs (GraphQL handlers):130-200](file://rust/crates/server/src/metadata/api/handlers.rs#L130-L200)
- [builders.rs (builder orchestration layer):1-40](file://rust/crates/server/src/metadata/builders.rs#L1-L40)
- [flat.rs (flat module reexports):1-40](file://rust/crates/server/src/metadata/flat.rs#L1-L40)
- [validate.rs (cross-entity metadata validation utilities):250-340](file://rust/crates/server/src/metadata/validate.rs#L250-L340)

**Section sources**
- [mod.rs (metadata module):1-11](file://rust/crates/server/src/metadata/mod.rs#L1-L11)
- [builders.rs (builder orchestration layer):1-40](file://rust/crates/server/src/metadata/builders.rs#L1-L40)
- [flat.rs (flat module reexports):1-40](file://rust/crates/server/src/metadata/flat.rs#L1-L40)

## Core Components
The object definition API is built around five foundational ideas:

| Concept | Description | Primary files |
|---|---|---|
| Entity builders | Each metadata entity type implements an action-builder trait for creation, update, and deletion | [`builders.rs`](file://rust/crates/server/src/metadata/builders.rs), [`object.rs`](file://rust/crates/server/src/metadata/builders/object.rs), [`field.rs`](file://rust/crates/server/src/metadata/builders/field.rs), [`index.rs`](file://rust/crates/server/src/metadata/builders/index.rs), [`field_option.rs`](file://rust/crates/server/src/metadata/builders/field_option.rs), [`search_field.rs`](file://rust/crates/server/src/metadata/builders/search_field.rs) |
| Validation context | Builder calls receive typed contexts holding current workspace maps and the incoming flat entity | [`builders.rs`](file://rust/crates/server/src/metadata/builders.rs) |
| Error reports | Failures include codes, messages, user-friendly hints, and minimal entity snapshots | [`builders/report.rs`](file://rust/crates/server/src/metadata/builders/report.rs), [`validate.rs`](file://rust/crates/server/src/metadata/validate.rs) |
| Flat metadata schemas | Serializable Rust structures representing objects, fields, indexes, and related concepts | [`flat/object.rs`](file://rust/crates/server/src/metadata/flat/object.rs), [`flat/index.rs`](file://rust/crates/server/src/metadata/flat/index.rs), [`flat/enums.rs`](file://rust/crates/server/src/metadata/flat/enums.rs) |
| Database rows and maps | Raw rows loaded from SQL are assembled into maps keyed by universal identifiers | [`flat/rows.rs`](file://rust/crates/server/src/metadata/flat/rows.rs) |

### Builder Pattern Overview
An entity builder is responsible for:
1. Mapping itself to a workspace-wide map storage location.
2. Validating the incoming flat entity during creation, update, or deletion.
3. Returning a strongly typed action rather than directly mutating state.

For example, the object builder returns a create action carrying the validated object metadata when creation succeeds, or collects validation failures when required checks fail. The same shape applies to fields, field options, indexes, and search fields.

Key responsibilities visible in the codebase include:
- Rejecting duplicate universal identifiers for objects and indexes.
- Disallowing remote object creation and mutation.
- Protecting system and standard application objects from unrestricted deletion.
- Checking that indexes reference valid objects and fields.
- Building universal-flattened representations suitable for cross-workspace or API exposure.

**Section sources**
- [builders.rs (builder orchestration layer):240-320](file://rust/crates/server/src/metadata/builders.rs#L240-L320)
- [object.rs (object actions builder):22-90](file://rust/crates/server/src/metadata/builders/object.rs#L22-L90)
- [index.rs (index actions builder):20-70](file://rust/crates/server/src/metadata/builders/index.rs#L20-L70)
- [report.rs (builder validation report types):1-30](file://rust/crates/server/src/metadata/builders/report.rs#L1-L30)

## Architecture Overview
The object definition API is best understood as a layered transformation pipeline with two validation phases before work reaches the metadata store:

1. **Input**: A client or internal caller constructs a GraphQL request describing one or more metadata entities.
2. **Pre-dispatch validation**: If the selected root field is exposed for reference checking, the selection tree, nested input objects, arguments, and variables are validated against a static registry. Only purely coercable variable problems set `coerce = true`; static failures do not.
3. **Response shaping**: Static failures answer HTTP `200 OK` with a JSON `errors` array while coercable variable failures answer HTTP `400 Bad Request`. Requests without a credential-less header are allowed to include GraphQL-style `Did you mean ...?` suggestions.
4. **Operation dispatch**: After authentication and authorization, the dispatcher routes mutation and query roots to specialized handlers.
5. **Builder validation**: Per-entity builders inspect inputs against workspace context, rejecting invalid shapes early.
6. **Action output**: Success results become concrete actions, such as creating, updating, or deleting a flat entity, or scheduling downstream migrations and validations.
7. **Execution**: A higher-level orchestrator uses actions to persist metadata, run DDL changes, refresh search indexes, and apply permission/state updates.
8. **Loading**: At startup or during background work, the system loads database rows and constructs in-memory maps keyed by universal identifiers.
9. **Runtime access**: Other subsystems resolve relationships using universal identifier maps rather than direct foreign keys alone.
10. **GraphQL responses**: View queries fetch parent view nodes and then attach only the requested child collections, keeping payloads focused while supporting complex nested view definitions.

```mermaid
sequenceDiagram
    participant Client as "Caller"
    participant Endpoint as "GraphQL endpoint<br/>api.rs"
    participant Validator as "Selection validator<br/>api/selection.rs"
    participant Handler as "Mutation handler"
    participant Builder as "Entity Actions Builder"
    participant Maps as "Workspace Maps"
    participant Loader as "Row Loader"
    participant Store as "Metadata Store"

    Client->>Endpoint: GraphQL request with object/field/index payload
    Endpoint->>Validator: Validate selection, arguments, and variables
    alt Selected root requires validation
        Validator-->>Client: 200 OK with errors when static failures exist
        Note over Validator,Client: Did-you-mean hints preserved unless<br/>Authorization lacks a non-empty Bearer token
    else Only coercable variable problems exist
        Validator-->>Client: 400 Bad Request
    end
    Endpoint->>Handler: Dispatch authenticated mutation
    Handler->>Store: Fetch base view or object rows
    Builder->>Maps: Read existing objects, fields, indexes
    Builder->>Builder: Validate input and references
    alt Validation fails
        Builder-->>Client: FailedFlatEntityValidation
    else Validation succeeds
        Builder-->>Client: UniversalCreateAction / UpdateAction / DeleteAction
        Client->>Store: Persist action
        Store->>Store: Apply metadata and side effects
        Store->>Loader: Optionally refresh loaded maps
        Loader-->>Store: Updated in-memory maps
        Handler->>Handler: Attach requested view children
        Handler-->>Client: View nodes with nested viewFields, viewFieldGroups,<br/>viewFilters, viewFilterGroups, viewSorts, viewGroups
    end
```

**Diagram sources**
- [api.rs:195-235](file://rust/crates/server/src/metadata/api.rs#L195-L235)
- [api.rs:656-665](file://rust/crates/server/src/metadata/api.rs#L656-L665)
- [selection.rs:2583-2641](file://rust/crates/server/src/metadata/api/selection.rs#L2583-L2641)
- [handlers.rs (GraphQL handlers):143-200](file://rust/crates/server/src/metadata/api/handlers.rs#L143-L200)
- [handlers.rs (GraphQL handlers):1960-2035](file://rust/crates/server/src/metadata/api/handlers.rs#L1960-L2035)
- [builders.rs (builder orchestration layer):316-520](file://rust/crates/server/src/metadata/builders.rs#L316-L520)
- [object.rs (object actions builder):60-120](file://rust/crates/server/src/metadata/builders/object.rs#L60-L120)
- [index.rs (index actions builder):55-120](file://rust/crates/server/src/metadata/builders/index.rs#L55-L120)
- [rows.rs (database row models and workspace maps loader):210-310](file://rust/crates/server/src/metadata/flat/rows.rs#L210-L310)

## Detailed Component Analysis

### Object Definition Schema
An object represents a custom record type such as a customer, project, or invoice. The primary schema is defined in the flat object metadata model.

Key aspects:
- **Identity and ownership**: Each object has an internal ID, universal identifier, application ID, and workspace ID.
- **Naming**: Singular and plural names and labels support both technical and user-facing representations.
- **UI configuration**: Objects can control whether they appear in side panels, full record pages, or leave it to user choice; UI read-only and creatable flags also exist.
- **Behavior flags**: Objects are marked active, system-defined, audit-logged, search-enabled, editable, creatable, optional read-only, and optionally custom or remotely synchronized.
- **Permissions and rules**: Objects declare disabled permission actions, duplicate detection criteria, overrides, shortcut hints, relations to label/image identifier fields, row-level permission rules, and views.
- **Relationships and links**: Objects carry collection IDs and universal identifiers for fields, indexes, views, page layouts, permissions, navigation menu items, command menu items, and search fields.

```mermaid
classDiagram
    class FlatObjectMetadata {
        +uuid id
        +string universal_identifier
        +uuid application_id
        +uuid workspace_id
        +string name_singular
        +string name_plural
        +string label_singular
        +string label_plural
        +bool is_remote
        +bool is_active
        +bool is_system
        +bool is_searchable
        +bool is_audit_logged
        +bool is_ui_editable
        +bool is_ui_creatable
        +Option<ObjectOpenRecordIn> open_record_in
        +Option<string> target_table_name
        +List~string~ field_ids
        +List~string~ index_metadata_ids
        +List~string~ row_level_permission_rule_ids
        +List~string~ view_ids
        +List~string~ page_layout_ids
    }

    class IndexType {
        <<enumeration>>
        +BTREE
        +GIN
    }

    class ObjectOpenRecordIn {
        <<enumeration>>
        +SIDE_PANEL
        +RECORD_PAGE
        +USER_CHOICE
    }

    FlatObjectMetadata --> IndexType : "indexes belong to objects"
    FlatObjectMetadata --> ObjectOpenRecordIn : "controls record UI flow"
```

**Diagram sources**
- [object.rs (object metadata schema):10-160](file://rust/crates/server/src/metadata/flat/object.rs#L10-L160)
- [enums.rs (field, index, relation, and object UI enums):120-190](file://rust/crates/server/src/metadata/flat/enums.rs#L120-L190)

#### Practical Guidance for Complex Objects
When defining complex objects, keep these patterns in mind based on available schema features:
- Use **label identifier fields** for human-readable record titles and **image identifier fields** for previews. These are optional field-level links on the object.
- Use **duplicate criteria** and **overrides** to express business uniqueness or customization without hard-coding them in application logic where possible.
- Combine **select and multi-select fields** for controlled values, optionally enriched by field options such as labels and colors.
- Use **relation fields** to connect records between objects.
- Mark an object **searchable** when you intend to expose it through full-text queries and make sure its label field is compatible with supported searchable and formula constraints.

**Section sources**
- [object.rs (object metadata schema):10-160](file://rust/crates/server/src/metadata/flat/object.rs#L10-L160)
- [validate.rs (cross-entity metadata validation utilities):250-340](file://rust/crates/server/src/metadata/validate.rs#L250-L340)
- [enums.rs (field, index, relation, and object UI enums):180-242](file://rust/crates/server/src/metadata/flat/enums.rs#L180-L242)

### Fields, Relationships, and Computed Fields
Fields are first-class metadata entities. Their builder participates in the same pattern as other builders, validating names, types, settings, options, and references.

Important concepts visible in this repository:
- Field types include scalars such as text, number, numeric, boolean, date, datetime, uuid, currency, rating, and position; composites such as address, emails, phones, fullName, richText, links, actor, files, and array; plus enumeration-like select variants, raw JSON, and special types like TS_VECTOR.
- Relation and morph relation fields encode relationships to other objects or polymorphic targets.
- Select, multi-select, and rating fields are enum-compatible and can be paired with explicit field options containing value, label, color, and ordering.
- Formula-style computed fields are detected through settings rather than a dedicated formula field type; validation explicitly guards against using formula fields as label identifiers.
- Settings, default values, overrides, and nullable semantics are preserved for each field.

```mermaid
flowchart TD
    Start(["Define object and fields"]) --> TypeCheck["Resolve field type"]
    TypeCheck --> IsEnum{"Select, MultiSelect,<br/>or Rating?"}
    IsEnum -->|Yes| Options["Attach field options<br/>with values, labels, positions"]
    IsEnum -->|No| Continue["Continue definition"]
    Options --> Continue
    Continue --> IsRelation{"Relation or MorphRelation?"}
    IsRelation -->|Yes| LinkTarget["Set target object and target field"]
    IsRelation -->|No| SettingsCheck{"Has formula or composite settings?"}
    LinkTarget --> SettingsCheck
    SettingsCheck -->|Formula| LabelWarning["Do not use as label identifier"]
    SettingsCheck -->|No| Done(["Field complete"])
    LabelWarning --> Done
```

**Diagram sources**
- [enums.rs (field, index, relation, and object UI enums):8-120](file://rust/crates/server/src/metadata/flat/enums.rs#L8-L120)
- [field.rs (field actions builder):25-60](file://rust/crates/server/src/metadata/builders/field.rs#L25-L60)
- [validate.rs (cross-entity metadata validation utilities):250-340](file://rust/crates/server/src/metadata/validate.rs#L250-L340)

#### Defining Relationships Across Multiple Objects
A typical multi-object relationship looks like this:
1. Define an object such as `Deal` with identifier, label, status, amount, and owner fields.
2. Define related objects such as `Company`, `Person`, and `Task`.
3. Add relation fields on `Deal` pointing to `Company` or `Person`.
4. Optionally add reverse or morph relationships where multiple object types can participate.
5. Add indexes on lookup fields to support joins, filters, and relational lookups.
6. Configure view, filter, search, and permission metadata to match the business workflow.

The implementation uses universal identifiers to connect metadata across entities even when underlying database IDs vary by workspace or application scope.

**Section sources**
- [enums.rs (field, index, relation, and object UI enums):8-120](file://rust/crates/server/src/metadata/flat/enums.rs#L8-L120)
- [field.rs (field actions builder):25-60](file://rust/crates/server/src/metadata/builders/field.rs#L25-L60)
- [rows.rs (database row models and workspace maps loader):250-360](file://rust/crates/server/src/metadata/flat/rows.rs#L250-L360)
- [validate.rs (cross-entity metadata validation utilities):250-340](file://rust/crates/server/src/metadata/validate.rs#L250-L340)

### Index Definition Syntax
Indexes improve query performance by supporting repeated filters, sorts, and uniqueness enforcement on specific columns.

The core index schema includes:
- `name`: Human-visible index identifier.
- `object_metadata_universal_identifier`: Target object.
- `is_unique`: Whether the index enforces uniqueness.
- `index_where_clause`: An optional conditional clause.
- `index_type`: Either B-tree or GIN.
- `flat_index_field_metadatas`: The list of indexed fields, with order and optional nested sub-field names for composite or structured fields.

Supported index types are explicitly enumerated:
- **B-tree**: The default general-purpose index type, useful for equality and ordered scans.
- **GIN**: Appropriate for complex values such as arrays or JSON-like content.

Single-column indexes are represented by a single field entry, while multi-column indexes use multiple `UniversalFlatIndexFieldMetadata` entries. Nested composite fields can additionally specify a `sub_field_name`.

```mermaid
flowchart TD
    DefineIndex["Define index metadata"] --> ChooseColumns["Choose one or more fields"]
    ChooseColumns --> OrderCheck["Set column order"]
    OrderCheck --> CompositeCheck{"Is field composite<br/>or structured?"}
    CompositeCheck -->|Yes| SubField["Add sub_field_name if needed"]
    CompositeCheck -->|No| UniqueCheck{"Should it enforce uniqueness?"}
    UniqueCheck --> TypeChoice{"B-tree or GIN?"}
    TypeChoice --> WhereClause["Optional filtered index condition"]
    WhereClause --> SaveIndex["Save index metadata"]
```

**Diagram sources**
- [index.rs (index metadata schema):1-142](file://rust/crates/server/src/metadata/flat/index.rs#L1-L142)
- [enums.rs (field, index, relation, and object UI enums):180-L210](file://rust/crates/server/src/metadata/flat/enums.rs#L180-L210)

#### Index Validation Rules
The index builder performs several important checks:
- Reject duplicate index universal identifiers.
- Ensure the target object exists and is valid.
- Ensure each indexed field belongs to the correct object.
- Validate field references and type assumptions, especially when unique or filtered indexes are involved.
- Support both simple and filtered indexes via the `index_where_clause`.

When creating or updating an index, temporary map mutations ensure that comparisons do not accidentally consider the index being replaced.

**Section sources**
- [index.rs (index actions builder):55-120](file://rust/crates/server/src/metadata/builders/index.rs#L55-L120)
- [index.rs (index actions builder):184-240](file://rust/crates/server/src/metadata/builders/index.rs#L184-L240)
- [index.rs (index metadata schema):1-142](file://rust/crates/server/src/metadata/flat/index.rs#L1-L142)

### Rows Mapping System
The rows mapping system bridges persisted database rows and runtime metadata objects.

It defines raw row structs for:
- Object metadata.
- Field metadata.
- Index metadata and per-index field entries.
- Field options.
- Search field mappings.
- Validation rules.

The loader `assemble_workspace_maps` does important work beyond simple loading:
- Builds universal-identifier lookups between UUID IDs and string identifiers.
- Groups index fields by index.
- Derives which fields are unique because they correspond to system-side-effect unique indexes.
- Derives searchable fields from search field mappings.
- Resolves label identifier and image identifier field universal identifiers on objects.
- Parses field types and throws an internal error when unknown types are encountered.
- Produces fully populated flat object and field records that other layers consume.

```mermaid
flowchart TD
    LoadRows["Load raw rows from database"] --> BuildIdMaps["Build ID-to-universal-id maps"]
    BuildIdMaps --> GroupIndexFields["Group index fields by index"]
    GroupIndexFields --> InferUnique["Infer unique fields<br/>from system side-effect indexes"]
    BuildIdMaps --> InferSearchable["Infer searchable fields<br/>from search field mappings"]
    GroupIndexFields --> AssembleObjects["Assemble objects<br/>and resolve identifier fields"]
    InferUnique --> AssembleFields["Assemble fields<br/>with is_unique, is_searchable"]
    InferSearchable --> AssembleFields
    Assembled["Complete workspace maps"] --> RuntimeAccess["Query layer and builders use maps"]
```

**Diagram sources**
- [rows.rs (database row models and workspace maps loader):210-360](file://rust/crates/server/src/metadata/flat/rows.rs#L210-L360)

**Section sources**
- [rows.rs (database row models and workspace maps loader):1-120](file://rust/crates/server/src/metadata/flat/rows.rs#L1-L120)
- [rows.rs (database row models and workspace maps loader):210-500](file://rust/crates/server/src/metadata/flat/rows.rs#L210-L500)

### Validation and Cross-Entity Rules
Cross-entity validation ensures that metadata remains consistent across objects, fields, indexes, and derived attributes.

Notable rules include:
- A label identifier field must exist, be of a compatible type, and must not be a formula field.
- Image identifier fields must point to a valid field.
- Field types drive compatibility for many behaviors, including searchable fields, enum-like selections, composites, and relations.
- Validation functions collect multiple errors so callers can return a single consolidated response instead of failing on the first problem.

Error reporting distinguishes machine-oriented codes, developer-facing messages, user-friendly messages, and minimal entity snapshots, making API integration clearer for clients.

**Section sources**
- [validate.rs (cross-entity metadata validation utilities):250-340](file://rust/crates/server/src/metadata/validate.rs#L250-L340)
- [report.rs (builder validation report types):1-40](file://rust/crates/server/src/metadata/builders/report.rs#L1-L40)
- [builders.rs (builder orchestration layer):460-520](file://rust/crates/server/src/metadata/builders.rs#L460-L520)

## Pre-Dispatch Reference-Type Validation

Mutation payloads and nested selections for views, page layouts, objects, fields, and paging or filter arguments are checked before variable coercion. The endpoint extracts the selected GraphQL operation, determines the kind, selects the target operation, and then runs reference validation only for roots included in the validated root registry.

### Which roots are validated

Root fields that should be rejected immediately when a caller asks about them use `selection::is_validated_root`. It matches both top-level `ROOT_FIELDS` and argument-specification root names from `ARG_SPECS`. Examples include object, field, index, webhook, validation-rule, view-family, page-layout, role, permission, command-menu, and navigation-menu operations. Query endpoints that do not expose reference contracts, such as `views`, `viewFields`, `commandMenuItems`, and `destroyView`, are excluded.

```mermaid
flowchart TD
    Request["GraphQL request"] --> Parse["Parse request and select operation"]
    Parse --> KindCheck{"Subscription,<br/>subscription-scoped route,<br/>or known metadata root?"}
    KindCheck -->|No| RootError["Return validation error"]
    KindCheck -->|Yes| RootMatch{"is_validated_root(field.name)?"}
    RootMatch -->|No| PublicOrAuthRoute["Public metadata root or authenticated route"]
    RootMatch -->|Yes| Validate["Run selection + argument + variable<br/>reference validation"]
    Validate --> HasErrors{"Any outcome.errors?"}
    HasErrors -->|Yes| CoerceCheck{"outcome.coerce?"}
    CoerceCheck -->|true| Http400["HTTP 400 Bad Request"]
    CoerceCheck -->|false| HideHint{"Credential-less request?"}
    HideHint -->|Yes| StripHints["Remove Did-you-mean clauses"]
    HideHint -->|No| KeepHints["Keep suggestions"]
    StripHints --> Return200["HTTP 200 OK with errors"]
    KeepHints --> Return200
    HasErrors -->|No| Continue["Proceed to operation dispatch"]
```

**Diagram sources**
- [api.rs:195-235](file://rust/crates/server/src/metadata/api.rs#L195-L235)
- [api.rs:656-665](file://rust/crates/server/src/metadata/api.rs#L656-L665)
- [selection.rs:2578-2641](file://rust/crates/server/src/metadata/api/selection.rs#L2578-L2641)

### What is validated

The validator walks three dimensions:

| Dimension | Checked by | Behavior |
|---|---|---|
| Top-level root shape | `validate` | For leaf-typed or enum-typed roots, rejects missing subfield selections or unexpected subfields. |
| Input object fields | `validate_input_object` | Reports missing required fields before reporting undefined input fields inside the same input object. |
| Arguments | `validate_arguments` | Unknown arguments come before required-argument errors, and `Did you mean ...?` hints are attached when possible. |
| Selection tree | `validate_selection` | Unknown leaf selections are rejected per node, with `Did you mean ...?` hints from GraphQL enums. |
| Variables and literals | `validate_input_value` | Literal enum failures are static; variable enum, nullability, and scalar coercion failures are coercible. |

### Selection-order behavior

The validator builds `outcome.errors` and `outcome.coercion` separately. Static failure categories—such as unknown field names, unknown arguments, required-argument absence, unsupported root selection shape, and literal enum violations—are appended directly to `outcome.errors`. Variable-driven coercion issues, including null non-null variables, unknown variable declaration positions, enum variable values, and scalar overflow, are appended to `outcome.coercion`.

Once all dimensions have been inspected, empty-error outcomes adopt any accumulated coercion errors and set `coerce = true`. Non-empty error outcomes never move coercion failures forward. This produces a predictable order:

1. **Leaf-selection and argument errors appear before required-field errors within the same phase.** Unknown input fields are reported after required input fields because required checks iterate the field list first, while unknown-key handling iterates the object afterwards. For arguments, unknown argument names are pushed while iterating the supplied arguments, before the argument specification iteration that reports required arguments. For leaf selections, unknown fields are appended as they are traversed, so earlier tree nodes win over later nodes.
2. **Required-field errors follow SDL definition order.** Required checks use the field declarations from the registry, so clients can expect deterministic ordering among fields declared by the same input type.
3. **Static failures take priority.** Because coercion results are appended only when `outcome.errors` remains empty, a pure static failure keeps the original static message instead of replacing it with a later coercion message.

### Credential-less hint suppression

The helper `has_bearer_token` treats `Authorization` as credential-less when the header is absent, when parsing fails, or when the header does not start with exactly `"Bearer "` followed by a non-empty token. When the request is credential-less and the pre-dispatch outcome has static failures (`!outcome.coerce`), the call removes `Did you mean ...` suggestion clauses from every error message through `selection::hide_suggestions`. A malformed credential header without an actual token still counts as credential-less and suppresses suggestions. Coercable variable mistakes remain unchanged by this step, and their messages are already kept by the fact that `outcome.coerce` is `true`.

Tests verify:
- An empty `Bearer ` scheme leaves the request credential-less.
- A real `Bearer token` header keeps it authenticated for suggestion purposes.
- Enum argument literals are static while the corresponding variable form becomes a user-input coercion error.
- A declared variable type mismatch stays static.
- Scalar variable overflow remains coercable.
- Required mutation arguments such as `input` or `email`/`password` are reported according to the mutation contract.
- Missing required arguments for view-family operations such as `getViewFields(viewId: String!)` or `getPageLayoutWidgets(pageLayoutTabId: String!)` are surfaced correctly, including mixed unknown-argument and required-argument scenarios.

```mermaid
flowchart TD
    Root["Selected root"] --> Registry{"Known validated root?"}
    Registry -->|No| AuthRoute["Authenticate and dispatch"]
    Registry -->|Yes| Walk["Walk selection, arguments, and variables"]
    Walk --> Static["Static failures<br/>→ outcome.errors"]
    Walk --> Coercion["Variable coercion failures<br/>→ outcome.coercion"]
    Static --> Merge{"errors empty?"}
    Coercion --> Merge
    Merge -->|No| Response[Return outcome.errors]
    Merge -->|Yes| SetCoerce["coerce = true and append coercion"]
    SetCoerce --> Response
    Response --> Status{coerce ?}
    Status -->|true| Http400["HTTP 400 Bad Request"]
    Status -->|false| CheckCred{"Credential-less?"}
    CheckCred -->|Yes| Strip["hide_suggestions"]
    CheckCred -->|No| Keep["Keep Did you mean"]
    Strip --> Http200["HTTP 200 OK with errors"]
    Keep --> Http200
```

**Diagram sources**
- [api.rs:210-235](file://rust/crates/server/src/metadata/api.rs#L210-L235)
- [api.rs:656-665](file://rust/crates/server/src/metadata/api.rs#L656-L665)
- [selection.rs:2319-2324](file://rust/crates/server/src/metadata/api/selection.rs#L2319-L2324)
- [selection.rs:2466-2539](file://rust/crates/server/src/metadata/api/selection.rs#L2466-L2539)
- [selection.rs:2578-2641](file://rust/crates/server/src/metadata/api/selection.rs#L2578-L2641)

### Why static and coercable failures behave differently

Static validation tells a caller that the documented GraphQL contract cannot represent the request at all. Those errors therefore answer `200 OK` with `errors`, avoiding unnecessary 4xx treatment of purely descriptive reference mismatches. Coercable variable failures indicate that a typed value can be fixed without changing query structure; they answer `400 Bad Request` so HTTP-layer tooling can distinguish recoverable input problems.

For example:
- A literal unknown enum value such as `[BOGUS_VIEW_TYPE]` is static and returns `GRAPHQL_VALIDATION_FAILED`.
- The equivalent variable `{ "viewTypes": ["BOGUS_VIEW_TYPE"] }` is coercable and returns `BAD_USER_INPUT` with `coerce = true`.
- A required argument left out is always a static error.
- A required argument provided but null becomes a variable coercion error.
- `Did you mean` enum suggestions travel through both paths because `enum_has` failure formatting embeds the same friendly suggestion regardless of whether the value came from a literal or a variable.

**Section sources**
- [api.rs:195-235](file://rust/crates/server/src/metadata/api.rs#L195-L235)
- [api.rs:656-665](file://rust/crates/server/src/metadata/api.rs#L656-L665)
- [api.rs:725-740](file://rust/crates/server/src/metadata/api.rs#L725-L740)
- [selection.rs:2248-2260](file://rust/crates/server/src/metadata/api/selection.rs#L2248-L2260)
- [selection.rs:2319-2324](file://rust/crates/server/src/metadata/api/selection.rs#L2319-L2324)
- [selection.rs:2466-2539](file://rust/crates/server/src/metadata/api/selection.rs#L2466-L2539)
- [selection.rs:2578-2641](file://rust/crates/server/src/metadata/api/selection.rs#L2578-L2641)
- [selection.rs:2869-2905](file://rust/crates/server/src/metadata/api/selection.rs#L2869-L2905)
- [selection.rs:3010-3037](file://rust/crates/server/src/metadata/api/selection.rs#L3010-L3037)
- [selection.rs:3200-3250](file://rust/crates/server/src/metadata/api/selection.rs#L3200-L3250)

## View Contract and Loading Behavior
The view contract returned by the metadata API centers on the `getViews(objectMetadataId?, viewTypes?)` operation. It accepts:

- An optional `objectMetadataId` filter to restrict results to a particular object.
- An optional array `viewTypes` filtering allowed values such as `TABLE`, `KANBAN`, `CALENDAR`, `LIST`, `FIELDS_WIDGET`, `TABLE_WIDGET`, `KANBAN_WIDGET`, `LIST_WIDGET`, and `CALENDAR_WIDGET`.
- Visibility filtering applied per authenticated request, allowing `WORKSPACE` visibility broadly and restricting `UNLISTED` views to those created by the requesting user’s workspace when authorization information is available.

Instead of requiring separate calls to fetch view configuration, a successful `getViews` call returns an array of view nodes whose selected nested properties are resolved automatically by the handler:

| Child | Meaning | Notes |
|---|---|---|
| `viewFields` | Columns shown in the view | May carry aggregate operations, sizes, canonical flags, group membership, and relation target information. |
| `viewFieldGroups` | Named groups that organize `viewFields` | When `viewFieldGroups.viewFields` is requested, each group receives its matched fields grouped by `viewFieldGroupId`. |
| `viewFilters` | Conditions applied to records displayed by the view | Includes operand, value, optional sub-field name, relative-date options, and relation target field references. |
| `viewFilterGroups` | Logical containers grouping `viewFilters`, typically with AND/OR semantics | Position within the group controls evaluation order. |
| `viewSorts` | Record ordering applied after filtering and grouping | Direction, field, and optional sub-field are included. |
| `viewGroups` | Aggregation group configuration for views such as Kanban or grouped table layouts | Controlled by group visibility, field values, position, and load limits. |

The GraphQL routing registers `getViews` alongside older convenience endpoints such as `views`, `viewFields`, `viewFilters`, `viewSorts`, `viewGroups`, and `viewFieldGroups`, preserving backward compatibility while centralizing the primary tree-fetching operation under `getViews`.

```mermaid
flowchart TD
    Request["getViews(objectMetadataId?, viewTypes[])"] --> BaseQuery["Fetch visible view nodes<br/>filtered by object, visibility, type, and position"]
    BaseQuery --> SelectionCheck["Inspect requested child fields:<br/>viewFields, viewFieldGroups,<br/>viewFilters, viewFilterGroups,<br/>viewSorts, viewGroups"]
    SelectionCheck --> LoadChildren["Batch-load child rows by view IDs"]
    LoadChildren --> GroupFields["Attach viewFields to viewFieldGroups<br/>by viewFieldGroupId"]
    GroupFields --> AttachNodes["Attach nested children back onto view nodes"]
    AttachNodes --> Response["Return view nodes with resolved children"]
```

**Diagram sources**
- [handlers.rs (GraphQL handlers):143-200](file://rust/crates/server/src/metadata/api/handlers.rs#L143-L200)
- [handlers.rs (GraphQL handlers):1960-2035](file://rust/crates/server/src/metadata/api/handlers.rs#L1960-L2035)
- [handlers.rs (GraphQL handlers):2120-2440](file://rust/crates/server/src/metadata/api/handlers.rs#L2120-L2440)
- [views.rs (view DTOs and constants):32-75](file://rust/crates/server/src/metadata/api/views.rs#L32-L75)
- [views.rs (view DTOs and constants):100-160](file://rust/crates/server/src/metadata/api/views.rs#L100-L160)
- [views.rs (view DTOs and constants):165-230](file://rust/crates/server/src/metadata/api/views.rs#L165-L230)

The handler identifies requested child names from the GraphQL selection set and expands only those children. If `viewFieldGroups` is requested together with `viewFieldGroups.viewFields`, the loader automatically asks for `viewFields` as well, then attaches child fields to their corresponding groups before returning the full view node structure.

**Section sources**
- [handlers.rs (GraphQL handlers):130-200](file://rust/crates/server/src/metadata/api/handlers.rs#L130-L200)
- [handlers.rs (GraphQL handlers):1960-2035](file://rust/crates/server/src/metadata/api/handlers.rs#L1960-L2035)
- [handlers.rs (GraphQL handlers):2120-2440](file://rust/crates/server/src/metadata/api/handlers.rs#L2120-L2440)
- [views.rs (view DTOs and constants):32-160](file://rust/crates/server/src/metadata/api/views.rs#L32-L160)

## Dependency Analysis
The builder layer depends heavily on shared infrastructure, while the API layer adds graph traversal and child loading over the same metadata model. The new pre-dispatch stage depends on the same GraphQL operation model used by the rest of the endpoint.

- **Action model dependencies**: Builders emit `UniversalAction` instances and refer to metadata names.
- **Map dependencies**: Builders read from `UniversalWorkspaceMaps`, which contains all flat entities for the current workspace build context.
- **Validation dependencies**: Object and index builders call shared validation routines to avoid duplicating rules for label identifiers, searchable fields, and type compatibility.
- **Flat model dependencies**: Builders validate against and mutate flat metadata structures, while loaders transform raw rows into those structures.
- **GraphQL dependencies**: Handlers depend on view DTOs, SQL column selectors, and helper methods that extract arguments, validate types, and format timestamps.
- **Pre-dispatch dependencies**: The endpoint depends on operation parsing, operation selection, `is_validated_root`, `selection::validate`, `response_status`, `hide_suggestions`, and `has_bearer_token`.

```mermaid
graph TB
    ActionModel["Action model<br/>UniversalAction, MetadataName"]
    WorkspaceMaps["Workspace maps<br/>UniversalWorkspaceMaps"]
    ObjectBuilder["ObjectActionsBuilder"]
    IndexBuilder["IndexActionsBuilder"]
    FieldBuilder["FieldActionsBuilder"]
    OptionBuilder["FieldMetadataOptionActionsBuilder"]
    SearchFieldBuilder["SearchFieldMetadataActionsBuilder"]
    Handlers["GraphQL handlers"]
    ViewsModule["View DTOs<br/>api/views.rs"]
    ApiEntrypoint["Endpoint<br/>api.rs"]
    SelectionValidator["Selection validator<br/>api/selection.rs"]
    FlatSchema["Flat metadata schemas"]
    RowsMapper["Rows mapper"]

    ObjectBuilder --> ActionModel
    IndexBuilder --> ActionModel
    FieldBuilder --> ActionModel
    OptionBuilder --> ActionModel
    SearchFieldBuilder --> ActionModel

    ObjectBuilder --> WorkspaceMaps
    IndexBuilder --> WorkspaceMaps
    FieldBuilder --> WorkspaceMaps

    Handlers --> ViewsModule
    ApiEntrypoint --> SelectionValidator
    ApiEntrypoint --> Handlers
    ViewsModule --> FlatSchema
    WorkspaceMaps --> FlatSchema
    RowsMapper --> FlatSchema
```

**Diagram sources**
- [builders.rs (builder orchestration layer):1-40](file://rust/crates/server/src/metadata/builders.rs#L1-L40)
- [builders.rs (builder orchestration layer):240-320](file://rust/crates/server/src/metadata/builders.rs#L240-L320)
- [handlers.rs (GraphQL handlers):130-200](file://rust/crates/server/src/metadata/api/handlers.rs#L130-L200)
- [views.rs (view DTOs and constants):32-75](file://rust/crates/server/src/metadata/api/views.rs#L32-L75)
- [api.rs:195-235](file://rust/crates/server/src/metadata/api.rs#L195-L235)
- [flat.rs (flat module reexports):15-40](file://rust/crates/server/src/metadata/flat.rs#L15-L40)

**Section sources**
- [builders.rs (builder orchestration layer):1-120](file://rust/crates/server/src/metadata/builders.rs#L1-L120)
- [builders.rs (builder orchestration layer):240-320](file://rust/crates/server/src/metadata/builders.rs#L240-L320)

## Performance Considerations
Although the repository documentation focuses on correctness and architectural clarity, the following guidance aligns with the observed index and search design:

1. **Use indexes on frequently filtered or sorted fields.**
   - Equality filters often benefit from B-tree indexes.
   - Queries against arrays or complex JSON-like structures may favor GIN indexes.
2. **Reserve uniqueness only where required.**
   - Unique indexes impose write-time checks and space overhead.
   - In this codebase, some uniqueness is inferred from system-generated side-effect indexes, indicating that uniqueness should be modeled intentionally in metadata.
3. **Prefer narrow targeted indexes over overly broad composite indexes.**
   - Multi-column indexes should mirror actual query patterns; extra leading columns can still help but increase maintenance cost.
4. **Treat search metadata separately from general indexes.**
   - Searchable fields are tracked through search field mappings, which influence runtime is-searchable flags. Full-text search usually requires appropriate search vectors and index strategies rather than ordinary B-tree indexes.
5. **Avoid formula fields for fields that must also serve as labels or searchable identifiers.**
   - Validation explicitly rejects formula fields as label identifiers, indicating additional runtime complexity for evaluation and indexing.
6. **Request only necessary view children.**
   - Because children are batched but still fetched based on the GraphQL selection set, omitting unused `viewFields`, `viewFieldGroups`, `viewFilters`, `viewFilterGroups`, `viewSorts`, or `viewGroups` reduces database round-trips and payload size.
7. **Filter by object and view type at the top level.**
   - Passing `objectMetadataId` and `viewTypes` to `getViews` narrows the initial row scan and avoids downstream processing for irrelevant nodes.
8. **Avoid sending untrusted nested selections for sensitive metadata mutations.**
   - Pre-dispatch validation walks every registered root, including mutation input trees. Sending deeply nested or unusual selections increases CPU spent validating input objects, selecting arguments, and generating suggestions before the mutation proceeds.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Common Builder Validation Problems

| Problem | Likely Cause | Resolution |
|---|---|---|
| Object already exists | Duplicate universal identifier or unsupported remote object | Check the object's universal identifier and ensure it is local. Remove duplicates or change the identifier. |
| System or standard objects cannot be deleted | Built-in protection rules prevent unauthorized changes | Do not attempt to delete system objects or standard application objects outside allowed build paths. |
| Index already exists | Duplicate index universal identifier | Use a new index identifier or delete the conflicting index. |
| Indexed field not found | Wrong field reference or wrong object | Confirm the field belongs to the intended object and matches the declared field universal identifier. |
| Label identifier field incompatible | Field missing, wrong type, formula, or not searchable | Use a supported non-formula field type and ensure it is compatible with labeling and search behavior. |
| Unknown field type after loading | Database stores a type not recognized by `FieldMetadataType::parse` | Investigate stored metadata and rebuild workspace maps safely. The loader treats unknown types as an internal error. |

### Pre-Dispatch Validation Problems

| Problem | Likely Cause | Resolution |
|---|---|---|
| Mutation returns `200 OK` with `errors` instead of being rejected outright | Only static reference failures answer `200 OK`; coercable variable errors answer `400 Bad Request` | Treat `GraphQlValidationError` codes as validation, and `BadUserInput` codes as variable-coercion failures. |
| `Did you mean` hints appear in some responses but not others | Suggestions are suppressed when `Authorization` is absent or only `Bearer ` without a token | Include a real non-empty bearer token when you want GraphQL-style hints for static reference errors. |
| Argument-required errors arrive after unknown-argument suggestions | Unknown argument checks run before required-argument checks | Inspect `Unknown argument "X". Did you mean "Y"?` before required-argument messages and fix spelling first. |
| Required field errors appear before unknown field errors inside one input object | Required checks iterate field declarations before unknown-key handling | Report missing required fields first, then undefined fields. |
| Enum variable mistakes are `400 Bad Request` while literal mistakes are `200 OK` | Literal enum failures are static; variable enum values are coercable | Normalize client behavior to accept both error codes for enum mismatches. |
| Required mutation `input` argument is missing | Mutation argument validation preserves the SDL contract | Add the required `input` variable or inline input object. |
| Static coercion failures still report the expected type | A declared variable type mismatch prevents normal coercion | Make the variable type match the argument position, or provide a matching literal. |

### View Query Issues

| Problem | Likely Cause | Resolution |
|---|---|---|
| `getViews` returns no unlisted views | Authentication did not supply a matching user workspace ID | Verify that the request carries authorization and that the view was created by the expected user workspace. |
| Views contain no children | Child names were not present in the GraphQL selection set | Request `viewFields`, `viewFieldGroups`, `viewFilters`, `viewFilterGroups`, `viewSorts`, or `viewGroups` explicitly. |
| `viewFieldGroups` has no fields inside | `viewFields` was not selected alongside `viewFieldGroups.viewFields` | Request `viewFields`; the loader automatically requests it when nested group fields are asked for. |
| View result does not match expected type | `viewTypes` filter excluded the desired view kind | Include the required view kinds such as `TABLE`, `KANBAN`, or `FIELDS_WIDGET` in the `viewTypes` argument. |
| View appears visible but shows different name | Name resolution uses label singular/plural from the linked object | Ensure the object's labels are correctly maintained; the view DTO resolves its display name accordingly. |

### Debugging Steps
1. Inspect the returned `FailedFlatEntityValidation` response for code, message, user-friendly message, and minimal flat entity information.
2. Inspect pre-dispatch responses for `code`, `message`, `location`, and `extensions.subCode`.
3. Determine whether the operation returned `400 Bad Request` or `200 OK` with errors to identify whether the failure was coercable or static.
4. Verify workspace maps by reviewing the loaded object, field, and index universals.
5. Check whether unique or searchable flags were inferred from system side-effect indexes and search field mappings.
6. Reconstruct the minimal object or index state that failed and compare it with successful baseline definitions.
7. For view issues, print the GraphQL selection passed to `getViews`, confirm the presence of required child fields, and verify authentication and object-filter parameters.
8. For argument issues, compare the message order with the expected order: unknown arguments and required arguments appear before nested required-field errors, while sibling required fields follow SDL definition order.

**Section sources**
- [object.rs (object actions builder):60-120](file://rust/crates/server/src/metadata/builders/object.rs#L60-L120)
- [index.rs (index actions builder):55-120](file://rust/crates/server/src/metadata/builders/index.rs#L55-L120)
- [report.rs (builder validation report types):1-40](file://rust/crates/server/src/metadata/builders/report.rs#L1-L40)
- [validate.rs (cross-entity metadata validation utilities):250-340](file://rust/crates/server/src/metadata/validate.rs#L250-L340)
- [rows.rs (database row models and workspace maps loader):250-310](file://rust/crates/server/src/metadata/flat/rows.rs#L250-L310)
- [handlers.rs (GraphQL handlers):1960-2035](file://rust/crates/server/src/metadata/api/handlers.rs#L1960-L2035)
- [handlers.rs (GraphQL handlers):2120-2440](file://rust/crates/server/src/metadata/api/handlers.rs#L2120-L2440)
- [api.rs:210-235](file://rust/crates/server/src/metadata/api.rs#L210-L235)
- [selection.rs:2578-2641](file://rust/crates/server/src/metadata/api/selection.rs#L2578-L2641)

## Conclusion
The object definition API in this repository centers on a robust builder-driven metadata system protected by a deliberate two-stage validation pipeline. Applications define objects, fields, indexes, search fields, and related resources as flat metadata structures. A pre-dispatch validator checks exposed GraphQL selections, arguments, and variables against a static registry before normal variable coercion, returning `200 OK` with static reference failures and `400 Bad Request` with coercable variable failures. Static failures preserve friendly GraphQL-style `Did you mean` suggestions unless the request lacks a credential-less bearer token; credential-less requests suppress those hints through `has_bearer_token` and `hide_suggestions`. Errors produced in that phase also honor a deterministic order: leaf-selection and argument errors precede required-field errors, required-field errors follow SDL definition order, and static reference failures take priority over variable coercion failures.

Builders then validate descriptors, enforce safety constraints, and emit actionable changes. The rows mapping system loads persisted definitions and converts them into highly usable universal-identifier-mapped objects for runtime access.

The view contract further ties object metadata to presentation and query behavior. Rather than scattering view configuration across many unrelated endpoints, the primary `getViews` operation returns parent view nodes and attaches nested children only when the caller asks for them. This supports complex view definitions including fields, field groups, filters, filter groups, sorts, and aggregation groups.

To model complex domains:
- Define each core concept as an object.
- Connect them with relation fields and explicit identifier fields.
- Use select options for controlled enumerations and business values.
- Express computation through formula settings where appropriate, recognizing validation restrictions.
- Design indexes around real query patterns and distinguish between general indexes, GIN indexes, unique constraints, and full-text search indexes.
- Define views that mirror real workflows, then request only the nested view children your frontend needs.
- Rely on cross-entity validation to catch inconsistencies early, especially around label identifiers and searchable field usage.
- Treat pre-dispatch `200 OK` with `errors` as a static validation boundary, and treat `400 Bad Request` as the path for variable coercion fixes.
- Expect deterministic error ordering so clients can parse unknown arguments and required fields predictably.

This approach keeps the data model live and programmatically manageable while preserving clear boundaries between validation, persistence, and runtime data access.

[No sources needed since this section summarizes without analyzing specific files]