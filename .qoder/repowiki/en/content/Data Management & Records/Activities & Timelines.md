# Activities & Timelines

<cite>
**Referenced Files in This Document**
- [definitions.rs](file://rust/crates/server/src/standard_objects/definitions.rs)
- [data-model.md](file://rust/research/data-model.md)
- [actions.rs](file://rust/crates/server/src/metadata/actions.rs)
- [order.rs](file://rust/crates/server/src/metadata/order.rs)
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

The activities and timeline system is the chronological memory layer for records in Nudge. An activity represents a meaningful temporal event about a record: it can be a note, a task transition, an attachment change, a conversation update, or a domain-specific interaction. The timeline presents these events chronologically across related records so that users and services can see how a business object evolved over time.

At its core, activities are **time-stamped metadata-driven objects**. They are associated with records through polymorphic relationships, making it possible to attach notes, updates, tasks, links, comments, integrations, and custom actions to any supported standard record such as companies, persons, opportunities, tasks, messages, calendar events, or attachments.

Key goals:
- Provide a stable, queryable timeline for each record.
- Allow multiple record types to share a unified timeline model.
- Support structured `properties` per activity type.
- Maintain consistent ordering and caching-friendly labels.
- Integrate with Nudge’s metadata, queries, permissions, and standard object lifecycle.

[No sources needed since this section provides conceptual context]

## Project Structure

Activities are part of the server-side data model surface exposed by the standard objects subsystem. In this repository, the primary location for understanding built-in entities and fields is:

- Standard object definitions, including whether standard objects are audit-logged.
- Research documentation describing the canonical record model, including `timelineActivities`.
- Metadata helpers that influence naming and ordering of standard objects.

```mermaid
graph TB
    A["Standard Object Definitions<br/>Built-in object schemas and flags"] --> B["Research Data Model<br/>Canonical entity descriptions"]
    B --> C["Timeline Activity Type<br/>Named, timestamped event template"]
    B --> D["Polymorphic Timeline Link<br/>One or many timelines per record"]
    A --> E["Metadata Naming & Ordering"]
```

**Diagram sources**
- [definitions.rs:1-50](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L50)
- [data-model.md:499-541](file://rust/research/data-model.md#L499-L541)
- [data-model.md:812-878](file://rust/research/data-model.md#L812-L878)

**Section sources**
- [definitions.rs:1-50](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L50)
- [data-model.md:499-541](file://rust/research/data-model.md#L499-L541)
- [data-model.md:812-878](file://rust/research/data-model.md#L812-L878)

## Core Components

### Record-to-Timeline Relationship

Every major record family carries a one-to-many relationship with `timelineActivities`. Examples include:

- Companies.
- Persons.
- Opportunities.
- Tasks.
- Calendar events and participants.
- Messages and conversations.
- Attachments.

This means that timeline events are not free-standing notes but contextual events tied to specific records.

**Section sources**
- [data-model.md:812-878](file://rust/research/data-model.md#L812-L878)

### Activity Entity

The research model identifies the timeline activity as a distinct entity with:

| Field | Meaning |
|---|---|
| `happensAt` | Chronological position of the event; used for timeline sorting. |
| `timelineActivityTypeId` | Identifier selecting the activity schema or behavior from a system-defined set. |
| `timelineActivityTypeSnapshot` | Persisted snapshot of the activity type metadata at creation or publish time. |
| `properties` | Flexible JSON payload carrying activity-specific data. |
| `linkedRecordCachedName` | Human-readable cached display name for the linked record. |

This structure makes activities lightweight enough for high-volume timelines while retaining rich, typed details through the `properties` payload.

**Section sources**
- [data-model.md:876-878](file://rust/research/data-model.md#L876-L878)

### Timeline Activity Types

A timeline activity type is a system-level descriptor that controls:

- How the system interprets `properties`.
- Which fields are relevant for search or presentation.
- Whether the activity type contributes to system-wide indexes and labels.
- How activity names and labels appear in UIs and reports.

In the codebase, timeline activity types are referenced alongside other system descriptors such as validation rules, metadata builders, and order configurations.

**Section sources**
- [actions.rs:1-50](file://rust/crates/server/src/metadata/actions.rs#L1-L50)
- [order.rs:1-50](file://rust/crates/server/src/metadata/order.rs#L1-L50)
- [data-model.md:499-541](file://rust/research/data-model.md#L499-L541)

### Audit Logging Context

Nudge’s standard object model includes an `is_audit_logged` flag on standard objects. Although many entries are marked `false`, some standard objects are marked `true`, indicating which records participate in broader audit logging. This concept is relevant when planning activity archival and compliance visibility: activities themselves carry timestamps, but audit-log readiness should be considered when designing sensitive workflows.

**Section sources**
- [definitions.rs:1-50](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L50)
- [definitions.rs:1320-1390](file://rust/crates/server/src/standard_objects/definitions.rs#L1320-L1390)
- [definitions.rs:2960-3140](file://rust/crates/server/src/standard_objects/definitions.rs#L2960-L3140)

## Architecture Overview

The activity and timeline architecture connects the data model, metadata, standard objects, queries, and the frontend timeline layer.

```mermaid
flowchart TD
    User["User or External System"] --> Mutation["Record Mutation"]
    Mutation --> CreateActivity["Create or Update Activity"]
    CreateActivity --> Store["Store Timeline Activity"]
    Store --> Index["Update Time-Based Indexes"]
    Store --> QueryCache["Update Query Cache"]
    User --> TimelineQuery["Query Timeline for Record"]
    TimelineQuery --> Aggregation["Aggregate Related Records’ Activities"]
    Aggregation --> Sort["Sort by Happens At"]
    Sort --> Presentation["Present Activity Timeline"]
```

Conceptually:

1. A mutation creates or updates a record.
2. The system emits a corresponding activity or allows explicit activity creation.
3. Activities persist with `happensAt`, a typed identifier, snapshot metadata, properties, and cached display data.
4. Queries aggregate activities across related records.
5. The timeline sorts them chronologically and renders each activity according to its type.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant API as "Server API"
    participant Model as "Data Model"
    participant Index as "Index Layer"
    participant View as "Timeline View"

    Client->>API: "Create or update activity"
    API->>Model: "Persist timeline activity"
    Model-->>API: "Stored activity"
    API->>Index: "Update time-based index"
    Client->>API: "Query timeline"
    API->>Model: "Find activities for record"
    Model->>Index: "Use indexed time ordering"
    Model-->>API: "Chronologically sorted activities"
    API-->>View: "Rendered activity timeline"
```

[No sources needed since this diagram shows conceptual workflow, not exact function call chains]

## Detailed Component Analysis

### Activity Lifecycle

The activity lifecycle covers creation, updates, archival, and retrieval:

```mermaid
stateDiagram-v2
    [*] --> PendingCreation : "Activity created"
    PendingCreation --> Stored : "Persisted with happensAt"
    Stored --> Updated : "Properties or metadata updated"
    Updated --> Stored : "New stored revision"
    Stored --> Archived : "Archived or hidden"
    Archived --> Stored : "Restored if allowed"
    Stored --> [*] : "Queried from timeline"
```

- **Creation**: An activity requires `happensAt`, an activity type ID, a type snapshot, and properties. The cached linked record name helps avoid expensive resolution during rendering.
- **Updates**: Updates may change properties, adjust timing within constraints, or alter derived labels. Because `happensAt` drives chronology, changes to it affect sort order.
- **Archival**: Archival is best treated as a visibility or retention operation rather than hard deletion, because timelines need historical continuity.
- **Retrieval**: Clients request the timeline for a record or related record group; results are filtered, merged, and sorted by time.

**Section sources**
- [data-model.md:876-878](file://rust/research/data-model.md#L876-L878)

### Polymorphic Relationships Across Records

Timeline activities support polymorphic linking through a common pattern:

| Dimension | Description |
|---|---|
| Linked target | Each activity associates with exactly one business entity through the existing one-to-many relation, such as company, person, opportunity, task, message, or attachment. |
| Activity type | The same activity model can represent different meanings based on `timelineActivityTypeId`. |
| Properties | Each activity type supplies its own property shape inside `properties`. |
| Cached label | `linkedRecordCachedName` provides stable display text without repeatedly resolving relationships. |

This approach avoids a separate timeline table per record type and lets the query layer compose timelines flexibly.

```mermaid
erDiagram
  RECORD ||--o{ TIMELINE_ACTIVITY : "has many"
  RECORD {
    uuid id PK
    enum type
  }
  TIMELINE_ACTIVITY {
    uuid id PK
    datetime happensAt
    uuid timeline_activity_type_id
    json timeline_activity_type_snapshot
    json properties
    string linked_record_cached_name
  }
```

**Diagram sources**
- [data-model.md:812-878](file://rust/research/data-model.md#L812-L878)

**Section sources**
- [data-model.md:812-878](file://rust/research/data-model.md#L812-L878)

### Activity Composition Patterns

An activity can be thought of as having three layers:

1. **System identity layer**: type ID and snapshot.
2. **Temporal layer**: `happensAt`.
3. **Domain layer**: `properties` and cached display text.

Recommended composition patterns:

- Keep `happensAt` precise but stable once published where appropriate.
- Use `timelineActivityTypeSnapshot` to freeze structural expectations, even if future versions evolve activity types.
- Partition complex interactions into multiple focused activities instead of one monolithic payload. For example:
  - A note activity.
  - A status transition activity.
  - An integration-sync activity.
  - A user-initiated action activity.

Benefits:
- Simpler timelines.
- Better filtering by type.
- Easier auditing and analysis.
- Clearer UI rendering.

**Section sources**
- [data-model.md:876-878](file://rust/research/data-model.md#L876-L878)

### Nested Relationship Support

Although timeline activities point to a single linked record, they can still represent nested contexts through their properties:

- Reference sibling records indirectly through IDs.
- Embed lightweight nested values inside `properties`.
- Derive richer display text using the cache and snapshot.

However, deep nesting beyond what fits naturally into `properties` should generally be modeled as related activities rather than deeply embedded structures. This preserves query performance and timeline readability.

**Section sources**
- [data-model.md:876-878](file://rust/research/data-model.md#L876-L878)

### Complex Queries Spanning Multiple Activity Types

Timelines often need to answer questions such as:

- What happened to this contact across notes, opportunities, and related tasks?
- Which activities occurred around a specific date range?
- Which records changed after a given activity?
- Which activity types are most frequent for this owner?

Suggested query strategies:

- Filter by `happensAt` ranges first for time-bound views.
- Group or filter by `timelineActivityTypeId` for type-focused panels.
- Merge results from all one-to-many `timelineActivities` relationships for a record tree.
- Preserve order primarily by `happendsAt`, then by insertion or secondary ordering when timestamps collide.

```mermaid
flowchart TD
    Start["Start timeline query"] --> Scope["Resolve linked record scope"]
    Scope --> FetchActivities["Fetch related timeline activities"]
    FetchActivities --> FilterTime["Apply happensAt filter"]
    FilterTime --> FilterType["Apply activity type filter"]
    FilterType --> Merge["Merge related record timelines"]
    Merge --> Sort["Sort chronologically"]
    Sort --> Enrich["Enrich with cached names and snapshots"]
    Enrich --> Return["Return timeline entries"]
```

[No sources needed since this diagram shows conceptual query flow]

## Dependency Analysis

Activities depend on several parts of the standard object ecosystem:

| Dependency | Responsibility |
|---|---|
| Standard object metadata | Defines which records expose `timelineActivities`. |
| Activity type metadata | Describes activity semantics and labeling. |
| Search field metadata | Determines searchable labels for timeline activity types. |
| Order metadata | Influences default display and navigation among standard objects, including those contributing timelines. |

```mermaid
graph LR
    Meta["Metadata Objects"] --> ActivityType["Timeline Activity Type"]
    ActivityType --> Properties["Activity Properties"]
    Relations["Standard Object Relations"] --> Timeline["Timeline Activities"]
    ActivityType --> Timeline
    Properties --> Timeline
    Search["Search Fields"] --> ActivityType
    Ordering["Ordering"] --> Relations
```

**Diagram sources**
- [data-model.md:499-541](file://rust/research/data-model.md#L499-L541)
- [data-model.md:812-878](file://rust/research/data-model.md#L812-L878)
- [actions.rs:1-50](file://rust/crates/server/src/metadata/actions.rs#L1-L50)
- [order.rs:1-50](file://rust/crates/server/src/metadata/order.rs#L1-L50)

**Section sources**
- [data-model.md:499-541](file://rust/research/data-model.md#L499-L541)
- [data-model.md:812-878](file://rust/research/data-model.md#L812-L878)
- [actions.rs:1-50](file://rust/crates/server/src/metadata/actions.rs#L1-L50)
- [order.rs:1-50](file://rust/crates/server/src/metadata/order.rs#L1-L50)

## Performance Considerations

Optimizing the timeline depends largely on keeping the model efficient and leveraging indexing:

- Use `happensAt` consistently so time-based filters and scans remain fast.
- Avoid excessive embedding of large documents in `properties`; store attachments elsewhere and link by reference.
- Prefer atomic activity creations over batch updates to reduce cache invalidation noise.
- Use the cached linked record name for heavy or expensive display derivations.
- Limit deep aggregation by scoping timelines to a small related record graph before merging.
- Separate real-time-heavy operations (such as live collaboration) from bulk history imports to protect timeline responsiveness.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

Common issues and diagnostic approaches:

| Symptom | Likely Cause | Recommended Action |
|---|---|---|
| Missing timeline items | Activity was not attached to the expected linked record. | Verify the one-to-many relationship between the record and its `timelineActivities`. |
| Wrong chronology | `happensAt` is inconsistent or mutated after creation. | Inspect activity timestamps and prefer immutable timestamps where historical accuracy matters. |
| Generic or missing labels | Cached linked record name is stale or absent. | Refresh derived caches or regenerate cached display names after record updates. |
| Unstructured timeline | Too many combined properties make activities hard to read. | Split composite changes into smaller, focused activities. |
| Search not matching activity content | The activity type is not included in search-relevant metadata. | Confirm the activity type appears in searchable metadata and that relevant fields are projected appropriately. |
| Unclear audit trail | Important mutations are not enabled for audit logging. | Review `is_audit_logged` flags for critical standard objects and ensure sensitive activities retain long-term records. |

**Section sources**
- [data-model.md:876-878](file://rust/research/data-model.md#L876-L878)
- [definitions.rs:1-50](file://rust/crates/server/src/standard_objects/definitions.rs#L1-L50)

## Conclusion

Nudge’s activities and timelines provide a flexible, time-based representation of record history. The system centers on a compact, metadata-driven activity entity that supports polymorphic association with many standard records, typed properties, and strong chronological ordering. Through standardized relationships, metadata-driven types, and cached display values, Nudge can build rich interaction histories without tying the timeline tightly to any single record structure.

For customization, developers should extend activity types and property shapes while respecting the shared model’s time-first, type-driven, and relation-scoped design. For production use cases involving compliance or sensitive operations, pair timeline storage with deliberate archival strategies and appropriate audit logging settings across the affected standard objects.

[No sources needed since this section summarizes without analyzing specific files]