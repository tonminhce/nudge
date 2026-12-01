# Standard Objects

<cite>
**Referenced Files in This Document**
- [standard_objects.rs](file://rust/crates/server/src/standard_objects.rs)
- [definitions.rs](file://rust/crates/server/src/standard_objects/definitions.rs)
- [permissions.rs](file://rust/crates/server/src/standard_objects/permissions.rs)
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
Nudge’s standard objects system provides a predefined set of business entities that power user-facing workflows. The primary entities covered by this documentation are People, Companies, Deals, Activities, and Chat Threads. These objects expose fields, indexes, search configurations, permissions, duplicate detection criteria, image identifiers, and label synchronization behavior through a metadata-driven schema system.

Standard object definitions live as structured configuration data rather than ad-hoc database migrations. They can be seeded at runtime, integrated with the metadata engine, and evolved without requiring application redeployment.

## Project Structure
The implementation is organized under the server crate:

- `rust/crates/server/src/standard_objects.rs` orchestrates seed checks, application registration, and search index view generation for standard objects.
- `rust/crates/server/src/standard_objects/definitions.rs` defines field, index, and search-field constants and the full array of `StandardObjectDefinition` values.
- `rust/crates/server/src/standard_objects/permissions.rs` defines permission storage metadata such as access groups and record shares.

```mermaid
graph TB
  Server["server crate<br/>standard objects orchestration"] --> Definitions["field,<br/>object,<br/>index<br/>definitions"]
  Server --> Permissions["permission tables<br/>and helpers"]
  Definitions --> MetadataEngine["metadata engine"]
  Permissions --> MetadataEngine
```

**Diagram sources**
- [standard_objects.rs:1-50](file://rust/crates/server/src/standard_objects.rs#L1-L50)
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)

**Section sources**
- [standard_objects.rs:1-80](file://rust/crates/server/src/standard_objects.rs#L1-L80)
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)

## Core Components
The core data model centers around four key definition structures:

| Definition | Responsibility | Key Concepts |
|---|---|---|
| `StandardObjectDefinition` | Declares an entity, its labels, table mapping, audit/search settings, label/image identifier fields, and field list | Universal identifier, target table name, duplicate criteria, shortcut, open-record behavior |
| `StandardFieldDefinition` | Declares one attribute inside an object | Field type, default value, options, UI editability, system flags, relationship targets |
| `StandardIndexDefinition` | Declares indexes applied to object rows | Column order, uniqueness, partial filters, index type |
| `StandardSearchFieldDefinition` | Declares text search contributions | Object-wide search vector fields and relative search position |

These definitions are collected into a top-level registry:

- `STANDARD_OBJECTS`: ordered array of all standard objects.
- Per-object arrays such as `OBJECT_FIELDS_AGENTCHATTHREAD`, which define column schemas like `id`, `title`, or domain-specific attributes.

**Section sources**
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [definitions.rs:15130-15200](file://rust/crates/server/src/standard_objects/definitions.rs#L15130-L15200)

## Architecture Overview
Standard object seeding connects runtime application state with the metadata engine and workspace migration runner. The important flow includes:

1. Checking whether the “Standard” application has already been seeded for a workspace.
2. Ensuring the standard application exists in the core schema using a fixed universal identifier.
3. Iterating over `STANDARD_OBJECTS`.
4. Creating fields, columns, indexes, and search-related artifacts.
5. Generating global index views that summarize search-relevant information across standard objects.
6. Recording outcomes such as how many objects, fields, indexes, views, and view fields were processed.

```mermaid
sequenceDiagram
    participant Runtime as "Runtime"
    participant Seed as "standard_objects.rs"
    participant DB as "PostgreSQL"
    participant Meta as "Metadata Engine"
    participant Work as "Workspace Migration Runner"

    Runtime->>Seed: "Check if standard objects are seeded"
    Seed->>DB: "Query application metadata"
    DB-->>Seed: "Seeded status"
    Seed->>DB: "Ensure standard application exists"
    DB-->>Seed: "Application identity"
    Seed->>Meta: "Define standard objects and fields"
    Seed->>Work: "Register workspace migrations"
    Meta-->>Seed: "Schema ready"
    Seed-->>Runtime: "Seed outcome"
```

**Diagram sources**
- [standard_objects.rs:1-80](file://rust/crates/server/src/standard_objects.rs#L1-L80)
- [standard_objects.rs:484-763](file://rust/crates/server/src/standard_objects.rs#L484-L763)

**Section sources**
- [standard_objects.rs:1-80](file://rust/crates/server/src/standard_objects.rs#L1-L80)
- [standard_objects.rs:763-973](file://rust/crates/server/src/standard_objects.rs#L763-L973)
- [standard_objects.rs:1354-1355](file://rust/crates/server/src/standard_objects.rs#L1354-L1355)

## Detailed Component Analysis

### StandardObjectDefinition Registry
`StandardObjectDefinition` is the central object contract. Important concepts include:

- **Universal identifier**: stable UUID that identifies the object across deployments.
- **Name and label variants**: singular/plural names and human-readable labels.
- **Target table name**: logical SQL table mapping; several agent-chat related entries use a deprecated marker because their persistence layout differs from normal standard objects.
- **System and lifecycle flags**: `is_system`, `is_active`, `is_searchable`, `is_audit_logged`, and `is_label_synced_with_name`.
- **UI behaviors**: `open_record_in` controls where the detail interface opens records.
- **Duplicate detection**: `duplicate_criteria_json` contains machine-readable deduplication rules for the object.
- **Label and image identifiers**: `label_identifier_field_universal_identifier` determines which field represents the human-readable label, while `image_identifier_field_universal_identifier` selects an image-like identifier field used in cards and listings.
- **Fields and column plan**: the actual schema shape and ordered column expectations.

This structure appears repeatedly for every standard object in `STANDARD_OBJECTS`.

**Section sources**
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [definitions.rs:15130-15200](file://rust/crates/server/src/standard_objects/definitions.rs#L15130-L15200)

### StandardFieldDefinition Schema and Types
A `StandardFieldDefinition` defines each attribute of an object. Relevant dimensions include:

| Dimension | Meaning |
|---|---|
| `universal_identifier` | Stable UUID identifying the field within the object’s metadata. |
| `name` | Logical field name used in queries and APIs. |
| `label` | Human-readable label. |
| `field_type` | Canonical field type such as `TEXT`, `UUID`, `SELECT`, `BOOLEAN`. |
| `description` and `icon` | Optional display and semantic metadata. |
| `is_system` | Marks infrastructure fields such as identifiers and timestamps. |
| `is_nullable` | Whether null values are allowed. |
| `is_ui_editable` | Whether users can directly edit the field in standard interfaces. |
| `is_label_synced_with_name` | Controls whether a label field changes when the canonical name field changes. |
| `default_value_json` | Serialized default value. |
| `options_json` | Options for enumerated or select-like fields. |
| `relation_target_*_identifier` | Relationship metadata describing linked standard objects. |

Examples visible in the chat thread fields show:

- An `ID` field typed `UUID`, marked `is_system` and `is_ui_editable: false`.
- A `Title` field typed `TEXT`, editable by users but not a system side effect.
- A `Conversation type` field typed `SELECT` with serialized options, a system default, and no UI editability.
- UUID reference fields for first and second direct message participants.
- A `Boolean` assistant participant flag.

**Section sources**
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [definitions.rs:180-300](file://rust/crates/server/src/standard_objects/definitions.rs#L180-L300)

### Search Index Views and Global Search Indexing
Standard search indexing has two relevant layers:

1. **Field-level search configuration**: `StandardSearchFieldDefinition` maps object fields to TS vector search fields with a configured search weight position.
2. **Global index views**: `STANDARD_INDEX_VIEWS` maps common standard objects to prioritized fields for search surface generation. For example:
   - `company` emphasizes `name`, `domainName`, ownership fields, address data, and creation time.
   - `opportunity` emphasizes `name`, monetary `amount`, close date, company linkage, and contact linkage.
   - `person` emphasizes `name`, email counts, company linkage, phone coverage, creation date, job title, and LinkedIn link.
   - `messageThread` emphasizes subject, associated messages, update history, and creation date.

```mermaid
flowchart TD
  Object["Standard Object"] --> Fields["Field Schema"]
  Fields --> SearchField["Search Field Configuration"]
  SearchField --> TSVector["TS Vector Field"]
  Object --> IndexView["Global Index View"]
  IndexView --> Priority["Weighted Search Fields"]
  Priority --> SearchSurface["Search Surface"]
```

**Diagram sources**
- [standard_objects.rs:26-200](file://rust/crates/server/src/standard_objects.rs#L26-L200)

**Section sources**
- [standard_objects.rs:26-200](file://rust/crates/server/src/standard_objects.rs#L26-L200)
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)

### Permission Storage and Access Controls
Permission storage for standard object types is represented by stable universal identifiers and table definitions managed by `permissions.rs`. Key elements:

- `ACCESS_GROUP_UNIVERSAL_IDENTIFIER` identifies access group metadata.
- `RECORD_SHARE_UNIVERSAL_IDENTIFIER` identifies record share metadata.
- `PERMISSION_TABLE_NAMES` lists the `accessGroup` and `recordShare` tables.
- Helper functions validate whether a universal identifier or table belongs to permission storage.
- SQL statements describe enum types and table shapes for record sharing and access grouping.

Permissions are not declared on each standard object type in the same place as field definitions; instead, they are enforced through metadata and workspace-scoped permission tables. Tests assert that known permission-storage identifiers are recognized and unknown identifiers are rejected, showing this is an explicit boundary.

```mermaid
classDiagram
  class PermissionsStorage {
    +ACCESS_GROUP_UNIVERSAL_IDENTIFIER
    +RECORD_SHARE_UNIVERSAL_IDENTIFIER
    +create_permission_tables()
    +drop_permission_tables()
  }

  class RecordShare {
    +recordId
    +principalId
    +principalType
    +accessLevel
    +rowCause
    +sourceId
  }

  class AccessGroup {
    +type
    +ruleShapeHash
    +unreadableFieldIds
    +memberFieldValues
    +value
    +groupHash
    +compactId
  }

  PermissionsStorage --> RecordShare : "manages table and enums"
  PermissionsStorage --> AccessGroup : "manages table and enums"
```

**Diagram sources**
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)
- [permissions.rs:120-247](file://rust/crates/server/src/standard_objects/permissions.rs#L120-L247)

**Section sources**
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)
- [permissions.rs:120-247](file://rust/crates/server/src/standard_objects/permissions.rs#L120-L247)

### Pre-configured Entities: People, Companies, Deals, Activities, and Chat Threads

#### People
People represent individual contacts. The global index view shows emphasis on:

- Display name.
- Emails treated as countable unique values.
- Company association.
- Phone coverage measured as percentage-empty heuristic.
- Creation timestamp.
- Job title.
- LinkedIn link.

Field examples from other object definitions show typical patterns:

- System-managed identifier.
- Editable textual name.
- Select-based conversation or status categories.
- UUID links to owners or members.
- Boolean feature flags.

People fields follow the same `StandardFieldDefinition` contract: field type, default JSON, options JSON, relations, and editability flags.

**Section sources**
- [standard_objects.rs:147-200](file://rust/crates/server/src/standard_objects.rs#L147-L200)
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)

#### Companies
Companies represent organizations. Their global index view emphasizes:

- Name.
- Domain name with a “count” semantics hint.
- Creator and account owner relationships.
- Address field with non-empty counting semantics.
- LinkedIn link with an empty-percentage hint.

Company relationships commonly connect to opportunities (deals), people, and timeline activities.

**Section sources**
- [standard_objects.rs:80-120](file://rust/crates/server/src/standard_objects.rs#L80-L120)
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)

#### Deals
“Deals” in Nudge correspond to the Opportunity entity exposed in standard search indexes. Deal characteristics include:

- A name identifier.
- Amount field intended for aggregation such as averages.
- Close date intended for ordering such as minimum close date logic.
- Associated company and point-of-contact person references.

Deal duplicates and specific validation rules may be expressed through the object’s `duplicate_criteria_json`, but concrete rule content depends on the per-object definition entry rather than a shared textual rule format.

**Section sources**
- [standard_objects.rs:120-147](file://rust/crates/server/src/standard_objects.rs#L120-L147)
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)

#### Activities
Activities in Nudge map to task-oriented timeline behavior. The activity-related index entries emphasize:

- Linked record cached name.
- When the activity happened.
- Target associations including person, company, opportunity, task, note, workflow run, dashboard, and workspace member.

Activity behavior typically creates historical records and joins with other standard objects such as tasks, notes, and opportunities.

**Section sources**
- [standard_objects.rs:170-200](file://rust/crates/server/src/standard_objects.rs#L170-L200)
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)

#### Chat Threads
Chat threads are represented by the Agent Chat Thread family in the current codebase. These objects provide:

- Conversational identifiers.
- Title.
- Conversation category selection.
- Direct-message participant constraints.
- Assistant participation tracking.

Many of these definitions currently mark `target_table_name` as deprecated, indicating that the chat thread persistence model is transitional or handled outside the normal standard-object table convention.

```mermaid
erDiagram
  AGENT_CHAT_THREAD {
    uuid id PK
    string title
    enum conversationType
    uuid directMessageFirstWorkspaceMemberId
    uuid directMessageSecondWorkspaceMemberId
    boolean isAssistantParticipant
  }

  CHAT_PARTICIPANT {
    uuid id PK
    uuid chatThreadId
    uuid participantId
  }

  AGENT_CHAT_THREAD ||--o{ CHAT_PARTICIPANT : "has"
```

**Diagram sources**
- [definitions.rs:180-300](file://rust/crates/server/src/standard_objects/definitions.rs#L180-L300)

**Section sources**
- [definitions.rs:180-300](file://rust/crates/server/src/standard_objects/definitions.rs#L180-L300)

### Field Relationships and Reference Targets
Field-level relationships are captured through:

- `relation_target_field_universal_identifier`: the field on the target object being referenced.
- `relation_target_object_universal_identifier`: the target object’s universal identifier.

This design lets the metadata engine understand referential relationships without hardcoding foreign keys for every combination of object pair. The standard search index also reinforces relationships by referencing neighbor entities such as `targetPerson`, `targetCompany`, `targetOpportunity`, `targetTask`, and `targetNote`.

**Section sources**
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [standard_objects.rs:26-200](file://rust/crates/server/src/standard_objects.rs#L26-L200)

### Duplicate Detection Criteria
Each `StandardObjectDefinition` exposes `duplicate_criteria_json`. This field documents deduplication rules for creating or merging records. The repository evidence confirms the presence and role of this field but does not require me to render its JSON content here. In practice, deduplication is likely driven by matching canonical fields such as email addresses for people, domain names or company names for companies, and deal-specific identifiers for opportunities.

Because duplicate criteria are serialized metadata rather than plain-text descriptions, callers should rely on the metadata API or helper functions to interpret them rather than parsing JSON strings by hand.

**Section sources**
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)

### Label Synchronization and Image Identifier Fields
- `label_identifier_field_universal_identifier` specifies which field acts as the main human-readable label for the object.
- `image_identifier_field_universal_identifier` selects a field intended to identify an image-like resource, if any.
- `is_label_synced_with_name` controls whether changing a primary name field propagates to a label field.

For agent chat threads, the label identifier refers back to the `Title` field. Other objects may declare different label or image fields depending on their domain semantics.

**Section sources**
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [definitions.rs:15130-15200](file://rust/crates/server/src/standard_objects/definitions.rs#L15130-L15200)

### Integration with the Metadata Engine
Standard object definitions integrate with the metadata engine through:

- Universal identifiers that persist across migrations.
- Field types, options, defaults, and system markers consumed by metadata builders.
- Workspace migration registrations so evolving definitions are applied through the workspace migration runner.
- Enumerated `FieldMetadataType` usage elsewhere in the metadata layer.

This means new or modified fields and objects can evolve through deployment-time registration and migration execution rather than requiring manual SQL hand-editing in most cases.

**Section sources**
- [standard_objects.rs:1-50](file://rust/crates/server/src/standard_objects.rs#L1-L50)
- [standard_objects.rs:919-973](file://rust/crates/server/src/standard_objects.rs#L919-L973)

## Dependency Analysis
The following dependency diagram summarizes how the three standard-objects files interact.

```mermaid
graph LR
  StandardObjectsRS["standard_objects.rs"] --> DefinitionsRS["definitions.rs"]
  StandardObjectsRS --> PermissionsRS["permissions.rs"]
  DefinitionsRS --> StdObjectsRegistry["STANDARD_OBJECTS"]
  DefinitionsRS --> ObjectFields["OBJECT_FIELDS_*"]
  PermissionsRS --> PermHelpers["permission helpers"]
  StandardObjectsRS --> SeedOutcome["seed outcome"]
```

**Diagram sources**
- [standard_objects.rs:1-80](file://rust/crates/server/src/standard_objects.rs#L1-L80)
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)

**Section sources**
- [standard_objects.rs:1-80](file://rust/crates/server/src/standard_objects.rs#L1-L80)
- [definitions.rs:15130-15200](file://rust/crates/server/src/standard_objects/definitions.rs#L15130-L15200)
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)

## Performance Considerations
Several aspects of the standard objects design affect performance:

- **Search index weights**: Global index view entries assign priority positions, guiding relevance when multiple fields contribute to a search result.
- **Aggregation hints**: Some index entries indicate aggregation or filtering semantics such as `AVG`, `MIN`, `COUNT`, `COUNT_UNIQUE_VALUES`, `COUNT_NOT_EMPTY`, and `PERCENTAGE_EMPTY`.
- **System field optimization**: System fields are often non-editable and flagged `is_system`, reducing UI overhead and simplifying validation and auditing pipelines.
- **Indexed lookups**: Relationship-heavy objects like people, companies, and opportunities benefit from indexes that target frequently joined or searched fields.
- **Deprecated table markers**: Objects with `DEPRECATED` target tables may bypass some normal indexing assumptions and should be evaluated separately when planning query performance.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Standard Objects Are Not Seeded
If standard objects do not appear in a workspace, check:

- Whether the standard application exists for the workspace.
- Whether `is_seeded` reports false.
- Errors returned through `SeedError`, especially `INVALID_STANDARD_OBJECT_DEFINITION` and `STANDARD_OBJECT_SEED_FAILED`.

**Section sources**
- [standard_objects.rs:484-520](file://rust/crates/server/src/standard_objects.rs#L484-L520)
- [standard_objects.rs:520-600](file://rust/crates/server/src/standard_objects.rs#L520-L600)

### Invalid or Missing Field Definitions
If field-related operations fail:

- Verify that `universal_identifier`, `name`, `field_type`, and required relation identifiers are present.
- Ensure option-containing fields have valid `options_json`.
- Confirm that UI-editable and system-side-effect flags align with expected behavior.

**Section sources**
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)

### Permission Tables Fail to Initialize
When access-group or record-share tables cannot be created:

- Confirm permission schema initialization is executed against the correct workspace schema.
- Check `PermissionTableError` messages during table creation.
- Validate that helper functions recognize known permission-storage universal identifiers.

**Section sources**
- [permissions.rs:1-120](file://rust/crates/server/src/standard_objects/permissions.rs#L1-L120)
- [permissions.rs:120-247](file://rust/crates/server/src/standard_objects/permissions.rs#L120-L247)

## Conclusion
Nudge’s standard objects system models People, Companies, Deals, Activities, and Chat Threads as metadata-first entities. Each object is described by a `StandardObjectDefinition`, which declares labels, lookup behavior, duplication rules, and relationships. Fields use a small set of well-defined types and control visibility, editability, defaults, and enumeration. Search indexing combines field-level search configuration with global index views, and permission storage lives in stable, workspace-scoped tables. Together, these mechanisms support dynamic schema evolution, consistent cross-object relationships, and extensible business rules without tight coupling to hardcoded database layouts.

[No sources needed since this section summarizes without analyzing specific files]

## Appendices

### Appendix A: How to Read a Standard Object Entry
When reviewing a standard object in `STANDARD_OBJECTS`, inspect the following sequence:

1. Universal identifier to confirm stable identity.
2. Singular and plural names plus labels for presentation.
3. Target table name and deprecation status.
4. System, active, searchable, and audit flags.
5. Label and image identifier field selections.
6. Duplicate criteria metadata.
7. Field list and column plan.

**Section sources**
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [definitions.rs:15130-15200](file://rust/crates/server/src/standard_objects/definitions.rs#L15130-L15200)

### Appendix B: Relationship Checklist
Use this checklist when working with relationship fields:

- Identify `relation_target_object_universal_identifier`.
- Identify `relation_target_field_universal_identifier`.
- Confirm the target object exists in `STANDARD_OBJECTS`.
- Check search-index entries that reference related target entities.

**Section sources**
- [definitions.rs:1-180](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L180)
- [standard_objects.rs:26-200](file://rust/crates/server/src/standard_objects.rs#L26-L200)