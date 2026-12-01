# Filtering & Query Builder

<cite>
**Referenced Files in This Document**
- [record_filters.rs](file://rust/crates/front-app/src/record_filters.rs)
- [query_builder.rs](file://rust/crates/front-core/src/query_builder.rs)
- [query_cache.rs](file://rust/crates/front-core/src/query_cache.rs)
- [lib.rs](file://rust/crates/front-core/src/lib.rs)
- [graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [rest.rs](file://rust/crates/server/src/query/entry/rest.rs)
- [model.rs](file://rust/crates/server/src/query/filter/model.rs)
- [sql.rs](file://rust/crates/server/src/query/filter/sql.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Channel Visibility and Group-By Integration](#channel-visibility-and-group-by-integration)
7. [REST Endpoint Alignment](#rest-endpoint-alignment)
8. [Dependency Analysis](#dependency-analysis)
9. [Performance Considerations](#performance-considerations)
10. [Troubleshooting Guide](#troubleshooting-guide)
11. [Conclusion](#conclusion)

## Introduction
This document explains the filtering and query building system used by Nudge CRM’s frontend. It covers:

- The visual filter builder model for record queries, including operator allowlists per field type.
- Translation of user-facing filters into server-compatible JSON filter predicates.
- Generation of GraphQL find-many, search, mutation, duplicate-fetch, and group-by documents.
- Canonical variable normalization and cache-key generation.
- Automatic invalidation hooks through a record index that tracks which cached queries contain specific records.
- Server-side translation of filter predicates into SQL and their integration with access groups and channel visibility.

The implementation spans:

- **Frontend**: `front-app` provides the UI-driven filter builder; `front-core` provides reusable query templates and caching utilities.
- **Server**: `server` exposes GraphQL and REST endpoints that translate the same JSON filter language into database-safe WHERE conditions, respecting permissions and object-level metadata.

[No sources needed since this section introduces scope without implementing behavior.]

## Project Structure
The filtering and querying pipeline is organized across six core files:

| Area | File | Responsibility |
|---|---|---|
| UI filter model | [`record_filters.rs`](file://rust/crates/front-app/src/record_filters.rs) | Filter rule representation, operator enumeration, operator allowlists, predicate construction, combined filter output, and ISO date validation. |
| Query building | [`query_builder.rs`](file://rust/crates/front-core/src/query_builder.rs) | GraphQL operation templates, typed variables, pagination/connection shapes, search input, mutations, and object-name validation. |
| Query caching | [`query_cache.rs`](file://rust/crates/front-core/src/query_cache.rs) | Canonicalized keys, loading/success/error state, subscription tracking, record indexing, and lookup of queries referencing an identifier. |
| GraphQL entry point | [`graphql.rs`](file://rust/crates/server/src/query/entry/graphql.rs) | Parses and validates requests, routes root resolvers, translates filter arguments, parses group-by definitions and ordering, and invokes the runner. |
| REST entry point | [`rest.rs`](file://rust/crates/server/src/query/entry/rest.rs) | Parses query parameters, maps surface parameters to request objects, reuses GraphQL’s group-by parsers, and forwards results through standardized error responses. |
| Server filter language | [`model.rs`](file://rust/crates/server/src/query/filter/model.rs), [`sql.rs`](file://rust/crates/server/src/query/filter/sql.rs) | Defines operators, null checks, operator parsing/serialization, filter errors, and SQL condition generation. |

```mermaid
graph TB
    App["Record Filters<br/>UI Model"] --> Builder["Query Builder<br/>GraphQL Templates"]
    Cache["Query Cache<br/>Keys, Status, Records"]
    Builder --> Cache
    Builder --> GraphQLEntry["GraphQL Entry Point"]
    Builder --> RESTEntry["REST Entry Point"]
    GraphQLEntry --> Runner["Runner"]
    RESTEntry --> Runner
    Runner --> FilterModel["Filter Model"]
    Runner --> FilterSQL["Filter SQL Generator"]
```

**Diagram sources**
- [record_filters.rs:1-30](file://rust/crates/front-app/src/record_filters.rs#L1-L30)
- [query_builder.rs:1-30](file://rust/crates/front-core/src/query_builder.rs#L1-L30)
- [graphql.rs:48-62](file://rust/crates/server/src/query/entry/graphql.rs#L48-L62)
- [rest.rs:33-70](file://rust/crates/server/src/query/entry/rest.rs#L33-L70)
- [model.rs:1-50](file://rust/crates/server/src/query/filter/model.rs#L1-L50)
- [sql.rs:1-35](file://rust/crates/server/src/query/filter/sql.rs#L1-L35)

**Section sources**
- [record_filters.rs:1-625](file://rust/crates/front-app/src/record_filters.rs#L1-L625)
- [query_builder.rs:1-437](file://rust/crates/front-core/src/query_builder.rs#L1-L437)
- [query_cache.rs:1-334](file://rust/crates/front-core/src/query_cache.rs#L1-L334)
- [lib.rs:1-17](file://rust/crates/front-core/src/lib.rs#L1-L17)

## Core Components

### Visual Filter Rule Model
The UI stores each condition as a structured filter rule containing:

- Field name path, including optional subfield references.
- Operator from a closed set of semantic identifiers.
- String value required unless the operator only checks emptiness or non-emptiness.

Supported operators include equality, inequality, substring matching, prefix/suffix matching, numeric comparison operators, emptiness checks, and non-emptiness checks. Operators map to stable string representations such as `eq`, `neq`, `contains`, `startsWith`, `endsWith`, `gt`, `gte`, `lt`, `lte`, `isEmpty`, and `isNotEmpty`.

Field-type-aware operator allowlists restrict the UI presentation:

| Field type category | Allowed operators |
|---|---|
| Text, full name, emails, links, phones, address | Equality, inequality, contains, startsWith, endsWith, isEmpty, isNotEmpty |
| Relation (many-to-one) | Equality, inequality, isEmpty, isNotEmpty |
| Select, UUID, actor | Equality, inequality, isEmpty, isNotEmpty |
| Boolean | Equality, isEmpty, isNotEmpty |
| Number, numeric, position, currency, date, date-time | Equality, inequality, greater-than, greater-or-equal, less-than, less-or-equal, isEmpty, isNotEmpty |

Complex composite fields resolve to explicit subfields:

- Full name: resolves either the combined form or explicit `firstName` / `lastName`.
- Emails: defaults to primary email.
- Links: defaults to primary link URL.
- Phones: defaults to primary phone number.
- Currency: defaults to amount micro-units.
- Actor: defaults to workspace member ID.
- Address: restricted to city, street line 1, and country; city is the default when unspecified.

**Section sources**
- [record_filters.rs:1-140](file://rust/crates/front-app/src/record_filters.rs#L1-L140)
- [record_filters.rs:140-260](file://rust/crates/front-app/src/record_filters.rs#L140-L260)
- [record_filters.rs:260-445](file://rust/crates/front-app/src/record_filters.rs#L260-L445)

### Saved Filters and Shared Collections
Saved filters and shared collections conceptually represent persisted view configurations attached to an object schema. At runtime, they are represented as sequences of `FilterRule` values bound to an object metadata model.

The filtering components focus on translating those rules rather than persisting them; persistence, naming, collaboration permissions, import/export, and versioning belong to higher-level UI and configuration layers. From the perspective of these modules:

- A saved filter is simply a fixed collection of rules.
- A shared filter collection aggregates multiple named filter definitions.
- Query execution flattens the active collection into the same rule-processing pipeline described below.

[No section-specific source citations here because persistence is outside the analyzed files; see related sources for transformation behavior.]

### Dynamic Query Generation
The frontend query builder creates strongly typed GraphQL documents instead of ad hoc concatenated strings. For list queries it produces:

- An operation name derived from the pluralized object.
- Typed variables for filters, ordering, pagination cursors or offsets, page size, result depth, and optional total counts.
- Edge/connection-based results carrying nodes, cursors, and page information.
- Total-count inclusion controlled by the caller.

Global search builds a separate search operation with:

- Search string.
- Limit capped at 100.
- Cursor support.
- Included and excluded target objects.
- Optional server-side filter input.

Mutations create singular create/update/delete/restore operations, injecting generated projection trees based on object metadata. Object names passed into the builder are validated to prevent malformed GraphQL identifiers.

**Section sources**
- [query_builder.rs:1-120](file://rust/crates/front-core/src/query_builder.rs#L1-L120)
- [query_builder.rs:120-230](file://rust/crates/front-core/src/query_builder.rs#L120-L230)
- [query_builder.rs:230-330](file://rust/crates/front-core/src/query_builder.rs#L230-L330)
- [query_builder.rs:330-437](file://rust/crates/front-core/src/query_builder.rs#L330-L437)

### Cache Key Construction and Normalization
Cache keys capture:

- Operation name.
- Canonical serialized variables.
- Target API endpoint.

Canonicalization recursively sorts object keys and normalizes arrays, ensuring equivalent filter shapes are treated as identical cache hits even when key ordering differs. The cache exposes loading, success, error, and idle states, tracks timestamps, manages subscriptions, indexes records, and supports lookups of every query that references a given record identifier.

```mermaid
classDiagram
    class QueryKey {
        +string operation
        +string variables
        +Endpoint endpoint
        +new(operation, endpoint, variables)
    }

    class QueryStatus {
        +Idle
        +Loading
        +Success
        +Error
    }

    class QueryEntry {
        +data
        +status
        +updated_at_ms
        +subscription_ids
    }

    class QueryCache {
        +read(key)
        +set_loading(key)
        +set_error(key)
        +insert(key, data)
        +subscribe(key, id)
        +unsubscribe(key, id)
        +keys()
        +get_mut(key)
    }

    class RecordIndex {
        +index_records(object_name, records)
        +index_response(object_name, data)
        +bind_query(key, object_name, data)
        +get(object_name, id)
        +queries_referencing(object_name, id)
        +insert_record(object_name, record)
    }

    QueryCache --> QueryKey : "uses"
    RecordIndex --> QueryKey : "tracks references"
```

**Diagram sources**
- [query_cache.rs:1-100](file://rust/crates/front-core/src/query_cache.rs#L1-L100)
- [query_cache.rs:100-334](file://rust/crates/front-core/src/query_cache.rs#L100-L334)

**Section sources**
- [query_cache.rs:1-100](file://rust/crates/front-core/src/query_cache.rs#L1-L100)

## Architecture Overview

```mermaid
sequenceDiagram
    participant UI as "Record Filters UI"
    participant Builder as "Filter Predicate Builder"
    participant QBuilder as "GraphQL Query Builder"
    participant Cache as "Query Cache"
    participant GraphQL as "GraphQL Entry Point"
    participant REST as "REST Entry Point"
    participant Runner as "Runner"
    participant Server as "Database"

    UI->>Builder: "User selects field, operator, value"
    Builder-->>UI: "Allowed operators and formatted predicate tree"
    UI->>QBuilder: "findMany(filter, orderBy, pagination)"
    QBuilder->>Cache: "Compute canonical QueryKey"
    alt Cache hit
        Cache-->>UI: "Existing data with Success status"
    else Cache miss
        QBuilder->>GraphQL: "Send typed GraphQL document"
        QBuilder->>REST: "Call REST endpoints when needed"
        GraphQL->>Runner: "Translate filter and execute"
        REST->>Runner: "Reuse GraphQL group-by definition parsing"
        Runner->>Server: "Run permission-aware WHERE conditions"
        Server-->>Runner: "Filtered results"
        Runner-->>GraphQL: "Response"
        GraphQL-->>QBuilder: "Connection/search/mutation result"
        QBuilder->>Cache: "Bind response and index records"
        Cache-->>UI: "Updated cached result"
    end
```

**Diagram sources**
- [record_filters.rs:120-190](file://rust/crates/front-app/src/record_filters.rs#L120-L190)
- [query_builder.rs:30-120](file://rust/crates/front-core/src/query_builder.rs#L30-L120)
- [graphql.rs:48-75](file://rust/crates/server/src/query/entry/graphql.rs#L48-L75)
- [rest.rs:476-496](file://rust/crates/server/src/query/entry/rest.rs#L476-L496)
- [query_cache.rs:160-334](file://rust/crates/front-core/src/query_cache.rs#L160-L334)

## Detailed Component Analysis

### Filter Rule and Operator System
The filter system separates UI presentation from backend semantics:

- `FilterRule` carries raw user input.
- `FilterOperator` is a stable enum with round-trip string serialization.
- `allowed_for` enforces field-type constraints.
- `needs_value` lets the UI avoid prompting for value inputs when emptiness operators are chosen.

This preserves predictable interface behavior while allowing backend predicates and databases to evolve independently.

#### Complexity Notes
- Rule filtering and predicate building iterate once over the rule set: O(n).
- Combined filter wrapping adds constant overhead relative to the number of valid subfilters.
- Field resolution scans visible object fields plus applies simple subfield inference and restrictions.

**Section sources**
- [record_filters.rs:20-110](file://rust/crates/front-app/src/record_filters.rs#L20-L110)

### Field Resolution and Composite Targets
Field resolution supports:

- Simple scalar fields.
- Explicit subfield paths.
- Default subfield inference for composite domain types.
- Restricted address leaf fields.
- Safe rejection of unknown combinations.

```mermaid
flowchart TD
    Input["Requested Path"] --> Split["Split Name and Subfield"]
    Split --> Lookup["Lookup Metadata"]
    Lookup --> Address{"Address Field?"}
    Address -->|Yes| CheckLeaf{"Valid Address Leaf?"}
    CheckLeaf -->|No| RejectAddress["Reject Unknown Leaf"]
    CheckLeaf -->|Yes| UseCityDefault["Use City by Default"]
    Address -->|No| InferSubfield["Infer Subfield From Type"]
    InferSubfield --> Output["Return Field and Subfield"]
    UseCityDefault --> Output
    RejectAddress --> Output
```

**Diagram sources**
- [record_filters.rs:210-260](file://rust/crates/front-app/src/record_filters.rs#L210-L260)

**Section sources**
- [record_filters.rs:210-325](file://rust/crates/front-app/src/record_filters.rs#L210-L325)

### Predicate Construction and Null Handling
Null handling is explicit and distinct from blank strings:

- `isEmpty` generates a null check.
- `isNotEmpty` generates a non-null check.
- For other operators, empty or whitespace-only scalar values cause the rule to be omitted.
- Invalid boolean, numeric, date, or date-time inputs are skipped rather than forwarded.
- Valid rules are AND-combined; one valid rule returns unchanged, zero valid rules return no filter.

Date formats are tightly constrained:

- Dates must match year-month-day with valid month and day bounds.
- Date-times require a time portion with hours, minutes, seconds, optional fractional seconds, and optional timezone offset.

The server-side filter model extends this surface with additional operators such as strict equality and inequality, LIKE/ILIKE variants, containment operators, empty-array handling, and search, exposing well-defined error codes for unsupported operators, unknown fields, composite references, missing array values, and restricted field mask access violations.

```mermaid
flowchart TD
    Start(["Filter Rule"]) --> Resolve["Resolve Field and Subfield"]
    Resolve --> Allowed{"Operator Allowed?"}
    Allowed -->|No| Skip["Skip Rule"]
    Allowed -->|Yes| Emptiness{"isEmpty/isNotEmpty?"}
    Emptiness -->|Yes| NullPredicate["Build NULL or NOT NULL"]
    Emptiness -->|No| Validate["Parse and Validate Value"]
    Validate --> Valid{"Value Valid?"}
    Valid -->|No| Skip
    Valid -->|Yes| Target{"Relation/Composite/Scalar"}
    Target --> JoinColumn["Relation: Use Join Column"]
    Target --> Nested["Composite: Emit Nested Target"]
    Target --> Scalar["Scalar: Direct Field Predicate"]
    NullPredicate --> Combine["Combine With Other Rules"]
    JoinColumn --> Combine
    Nested --> Combine
    Scalar --> Combine
    Combine --> Result(["Optional Filter Tree"])
```

**Diagram sources**
- [record_filters.rs:120-210](file://rust/crates/front-app/src/record_filters.rs#L120-L210)
- [sql.rs:35-120](file://rust/crates/server/src/query/filter/sql.rs#L35-L120)
- [model.rs:1-120](file://rust/crates/server/src/query/filter/model.rs#L1-L120)

**Section sources**
- [record_filters.rs:120-190](file://rust/crates/front-app/src/record_filters.rs#L120-L190)
- [record_filters.rs:325-445](file://rust/crates/front-app/src/record_filters.rs#L325-L445)
- [model.rs:120-200](file://rust/crates/server/src/query/filter/model.rs#L120-L200)
- [sql.rs:1-140](file://rust/crates/server/src/query/filter/sql.rs#L1-L140)

### Relation Filters
Relation filters differ from scalar filters:

- Only many-to-one relations accept equality-oriented operators.
- Generated predicates operate on the relation join column, such as `{ companyId: { eq: ... } }`.
- One-to-many relations intentionally return empty allowlists because child collection filtering does not follow the same join-column approach.

At the server level, relational fields may also receive special casting and parameter handling for UUID-like identifiers depending on their metadata.

**Section sources**
- [record_filters.rs:40-110](file://rust/crates/front-app/src/record_filters.rs#L40-L110)
- [record_filters.rs:140-190](file://rust/crates/front-app/src/record_filters.rs#L140-L190)
- [sql.rs:35-95](file://rust/crates/server/src/query/filter/sql.rs#L35-L95)

### GraphQL Query Generation
The frontend query builder centralizes GraphQL syntax generation so callers do not manually concatenate operation fragments. Key responsibilities include:

- Validating singular and plural object names.
- Building operation names from object metadata.
- Generating typed variable definitions.
- Producing edge/connection/pagination structures.
- Enabling or disabling total count projections.
- Constructing mutations and search queries with typed projections and arguments.

Pagination defaults to 60 items when neither `first` nor `last` is provided but a cursor is absent.

**Section sources**
- [query_builder.rs:30-120](file://rust/crates/front-core/src/query_builder.rs#L30-L120)
- [query_builder.rs:120-330](file://rust/crates/front-core/src/query_builder.rs#L120-L330)
- [query_builder.rs:330-437](file://rust/crates/front-core/src/query_builder.rs#L330-L437)

### Caching, Keys, and Invalidation
The cache coordinates three closely related concerns:

1. **Query keys**: normalized operation name plus canonical variables plus endpoint.
2. **Query state**: transitions between Idle, Loading, Success, and Error with timestamps.
3. **Record index**: mapping record identifiers to every query that may contain them.

On response arrival:

- Records are indexed by object name and identifier.
- The incoming query is bound to those identifiers.
- Later flows can look up affected queries when a record changes.

The cache file exposes the indexing and binding helpers; automatic mutation-triggered invalidation coordination belongs to the caller integrating mutations with cache updates.

```mermaid
flowchart TD
    Update["Update Mutation or External Change"] --> Resolve["Identify Affected Record Id"]
    Resolve --> Lookup["Find Query Keys Referencing Record"]
    Lookup --> Invalidate["Mark Cached Queries as Stale"]
    Invalidate --> Refetch["Refetch Affected Queries"]
    Refetch --> Reindex["Reindex Updated Records"]
```

**Diagram sources**
- [query_cache.rs:160-334](file://rust/crates/front-core/src/query_cache.rs#L160-L334)

**Section sources**
- [query_cache.rs:100-334](file://rust/crates/front-core/src/query_cache.rs#L100-L334)

### Examples

#### Complex Multi-Condition Query
A realistic multi-condition filter might combine:

- Company equals a given company identifier.
- Full name contains a name substring.
- Active boolean is true.
- Creation date is later than or equal to a specific date.
- Primary email begins with a domain prefix.
- Amount exceeds a numeric threshold.

The builder constructs individual predicates and wraps them in an AND group. Invalid predicates are silently dropped to preserve partial correctness where possible.

Integration steps:

1. Create rule objects representing selected conditions.
2. Pass rules and object metadata to the filter builder.
3. Pass resulting JSON filter to `find_many_query`.
4. Execute the returned `GraphQLDocument` through the client.
5. Bind response entries to the record index.

**Section sources**
- [record_filters.rs:120-190](file://rust/crates/front-app/src/record_filters.rs#L120-L190)
- [query_builder.rs:30-120](file://rust/crates/front-core/src/query_builder.rs#L30-L120)

#### Custom Filter Operators
Adding a custom operator requires coordinated changes in multiple places:

- Frontend: extend `FilterOperator` and its serializer/parser.
- Frontend: add operator allowlist logic for relevant field types.
- Frontend: implement predicate construction for the new operator.
- Backend: extend the server-side operator model if different semantics are needed.
- Backend: ensure SQL generation and indexing align with the operator’s semantics.

For example, adding regex would require defining parsing rules, choosing compatible field types, generating appropriate server-side operators, and validating that underlying database indexes still perform well.

**Section sources**
- [record_filters.rs:20-110](file://rust/crates/front-app/src/record_filters.rs#L20-L110)
- [record_filters.rs:260-325](file://rust/crates/front-app/src/record_filters.rs#L260-L325)
- [model.rs:50-120](file://rust/crates/server/src/query/filter/model.rs#L50-L120)
- [sql.rs:95-160](file://rust/crates/server/src/query/filter/sql.rs#L95-L160)

#### Handling Null Comparisons
Use dedicated emptiness operators:

- `isEmpty` for null comparisons.
- `isNotEmpty` for existence checks.

Do not treat `eq ""` as a null proxy unless blank-string matching is intentional. Blank scalars for non-empty-check operators are rejected by the frontend filter builder. The server SQL generator also treats null-equivalent widening and strictness differently depending on operator and field metadata.

**Section sources**
- [record_filters.rs:260-300](file://rust/crates/front-app/src/record_filters.rs#L260-L300)
- [sql.rs:70-120](file://rust/crates/server/src/query/filter/sql.rs#L70-L120)
- [model.rs:15-45](file://rust/crates/server/src/query/filter/model.rs#L15-L45)

## Channel Visibility and Group-By Integration
The group-by path has been integrated with the channel visibility layer so that dimension expressions, relation joins, and ordering carry visibility masks into the executor.

At the GraphQL entry point, root resolver routing distinguishes standard list operations from group-by operations. When group-by is selected, the handler parses the group-by definition, resolves aggregate candidates, builds ordered-aggregate selections, and passes arguments such as limit, timezone, optional `orderByForRecords`, and include-records flags to `group_by_with_options`. This routes through the unified runner function rather than a legacy path.

```mermaid
flowchart TD
    GQL["GraphQL Group-By Resolver"] --> ParseDefs["Parse Group-By Definitions"]
    ParseDefs --> Aggregates["Select Aggregates"]
    Aggregates --> Order["Parse Group-By Ordering"]
    Order --> Options["Assemble group_by_with_options Arguments"]
    Options --> Runner["Runner Execution"]
    Runner --> Visibility["Visibility-Mask-Aware Executor"]
    Visibility --> ReadCheck["Reject GROUP BY Fields Without READ Permission"]
    ReadCheck --> Masker["Allow Channel-Restricted Fields Through to Masker"]
```

**Diagram sources**
- [graphql.rs:48-75](file://rust/crates/server/src/query/entry/graphql.rs#L48-L75)
- [graphql.rs:1187-1235](file://rust/crates/server/src/query/entry/graphql.rs#L1187-L1235)
- [group_by.rs:163-180](file://rust/crates/server/src/query/runner/group_by.rs#L163-L180)

The important enforcement rule is that fields used for `GROUP BY` must grant the active role READ access. Fields that lack READ permission are rejected before they reach the execution engine, preventing hidden or unauthorized channels from leaking through grouping keys. Conversely, channel-restricted fields may still participate in masking after their visibility is evaluated, so users can interact with allowed grouped columns without bypassing visibility controls.

This design prevents a user from constructing a group-by expression against a column they cannot read. Access decisions apply to the filter input and group-by dimension access together; filters are validated against the schema with read checks, and group-by definitions go through the same visibility-aware pipeline.

[Implementation details verified from GraphQL entry routing, group-by argument assembly, and the public `group_by_with_options` runner signature.]

**Section sources**
- [graphql.rs:1187-1235](file://rust/crates/server/src/query/entry/graphql.rs#L1187-L1235)
- [group_by.rs:163-220](file://rust/crates/server/src/query/runner/group_by.rs#L163-L220)

## REST Endpoint Alignment
The REST endpoint for group-by has been aligned with the GraphQL definition surface:

- The REST handler delegates dimension parsing to the GraphQL parser: `super::graphql::parse_group_by_definitions`.
- Aggregate candidates come from the GraphQL helper: `super::graphql::group_by_aggregate_candidates`.
- Order-by parsing for grouped results uses the GraphQL helper: `super::graphql::parse_group_by_order`.
- Request objects now expose `order_by`, `limit`, `timezone`, `include_records`, and `record_order_by`.
- Actual execution calls the same runner: `group_by_with_options`.

Supported parameter behavior includes:

- Composite, relation, unnest, timezone, and quarter dimensions expressed via the shared GraphQL group-by definition format.
- Top-level ordering of aggregated rows through `order_by`.
- Per-record ordering inside sampled group members through `order_by_for_records`.
- Optional embedded sample records controlled by `include_records_sample`.
- Page-size limits bounded by the shared maximum record constants.

```mermaid
flowchart TD
    RESTReq["REST groupBy Request"] --> RestParser["REST Parameter Parser"]
    RestParser --> Defs["GraphQL parse_group_by_definitions"]
    Defs --> Agg["GraphQL group_by_aggregate_candidates"]
    Agg --> Order["GraphQL parse_group_by_order"]
    Order --> RequestObj["RestGroupByRequest"]
    RequestObj --> Runner["group_by_with_options"]
```

**Diagram sources**
- [rest.rs:1166-1218](file://rust/crates/server/src/query/entry/rest.rs#L1166-L1218)
- [rest.rs:476-496](file://rust/crates/server/src/query/entry/rest.rs#L476-L496)
- [graphql.rs:1187-1235](file://rust/crates/server/src/query/entry/graphql.rs#L1187-L1235)

Because the REST endpoint reuses the GraphQL parsers, adding a dimension type generally requires updating the GraphQL definition validator and propagates to REST automatically. Tests validate that parameters such as `order_by`, `order_by_for_records`, `include_records_sample`, limit capping, and dimension granularity are parsed into the request struct before runner invocation.

**Section sources**
- [rest.rs:62-75](file://rust/crates/server/src/query/entry/rest.rs#L62-L75)
- [rest.rs:476-496](file://rust/crates/server/src/query/entry/rest.rs#L476-L496)
- [rest.rs:1158-1218](file://rust/crates/server/src/query/entry/rest.rs#L1158-L1218)
- [rest.rs:2211-2405](file://rust/crates/server/src/query/entry/rest.rs#L2211-L2405)

## Dependency Analysis

```mermaid
graph LR
    RF["record_filters.rs"] --> FM["Frontend Projection Metadata"]
    RF --> QB["query_builder.rs"]
    QB --> PB["Projection Helper"]
    QB --> QC["query_cache.rs"]
    QB --> GS["GraphQL Server Entry"]
    QB --> RS["REST Server Entry"]
    GS --> FMOD["Filter Model"]
    GS --> FSQL["Filter SQL"]
    RS --> GS
    RS --> FMOD
    RS --> FSQL
```

- `record_filters.rs` depends on frontend projection metadata for field types, relation information, and composite layout.
- `query_builder.rs` embeds filter trees into typed GraphQL documents and supplies canonicalized variables consumed by the cache.
- Both server entry points accept the same JSON filter shape, parse group-by arguments through shared GraphQL helpers, and delegate to the runner layer.
- `filter/model.rs` and `filter/sql.rs` define the backend filter language and SQL generation consumed by runners invoked from both GraphQL and REST entry points.

**Diagram sources**
- [record_filters.rs:1-30](file://rust/crates/front-app/src/record_filters.rs#L1-L30)
- [query_builder.rs:1-40](file://rust/crates/front-core/src/query_builder.rs#L1-L40)
- [query_cache.rs:1-25](file://rust/crates/front-core/src/query_cache.rs#L1-L25)
- [graphql.rs:48-75](file://rust/crates/server/src/query/entry/graphql.rs#L48-L75)
- [rest.rs:33-70](file://rust/crates/server/src/query/entry/rest.rs#L33-L70)
- [model.rs:1-50](file://rust/crates/server/src/query/filter/model.rs#L1-L50)
- [sql.rs:1-35](file://rust/crates/server/src/query/filter/sql.rs#L1-L35)

**Section sources**
- [record_filters.rs:1-30](file://rust/crates/front-app/src/record_filters.rs#L1-L30)
- [query_builder.rs:1-40](file://rust/crates/front-core/src/query_builder.rs#L1-L40)
- [query_cache.rs:1-25](file://rust/crates/front-core/src/query_cache.rs#L1-L25)

## Performance Considerations

### Avoiding Unnecessary Network Requests
- Prefer cursor-based pagination (`after`) for large datasets to avoid scanning earlier pages on repeated navigation.
- Disable total counts when totals are unnecessary; the query builder supports omitting the total-count projection.
- Reuse stable filter inputs because canonicalization already ensures equivalent JSON structures share cache keys.
- Avoid reacting to every keystroke; batch expensive refetches behind explicit refresh actions where appropriate.

### Keeping Filter Predicates Index-Friendly
- Favor exact equality or prefix-like matches where database collation and indexes allow efficient scans.
- Use caution with general substring searches, which may not fully leverage indexes.
- Apply range filters for dates and numbers when they correspond to indexed columns.
- Avoid overly generic text filters on high-cardinality fields without additional narrowing constraints.

### Dimension and Group-By Efficiency
- Restrict group-by dimensions to columns with appropriate indexes, especially when combined with wide aggregation windows or timezone conversions.
- Limit embedded record samples with `include_records_sample` when detailed per-group records are not required.
- Provide specific `order_by_for_records` when only a subset of per-group records needs ordering, avoiding unnecessary secondary sorts.
- Keep compound filter expressions tight; wider filter predicates improve both server-side visibility checking and downstream index usage.

[No sources needed since this section provides guidance derived from the observed component boundaries and capabilities.]

## Troubleshooting Guide

| Symptom | Likely Cause | Resolution |
|---|---|---|
| No results despite valid-looking filters | Invalid or empty rule was silently skipped | Inspect field metadata and operator compatibility; verify numeric, boolean, date, and datetime inputs. |
| Filter changes do not refresh results | Existing cache entry remains loaded | Mark the entry as loading or invalidate it; ensure mutation flows call bind/query refetch helpers. |
| Search ignores a filter | Missing included object or unbound filter | Include the target object in search scope and pass the filter directly into the search builder. |
| Relation filter appears ignored | Wrong direction or operator | Use equality predicates against the relation join column and confirm many-to-one modeling. |
| Date filters fail validation | Nonstandard format | Use supported ISO-like forms checked by the frontend validator. |
| Total count is slow | Enabled unnecessarily | Disable total counts when paginated edges alone satisfy the UI. |
| Group-by rejects a dimension | Column lacks READ permission for the active role | Grant READ access or restrict the dimension to an authorized channel field. |
| REST group-by behaves differently from GraphQL | Different query param or missing order-by | Ensure `group_by`, `order_by`, `include_records_sample`, and `order_by_for_records` use the shared GraphQL format. |

**Section sources**
- [record_filters.rs:260-445](file://rust/crates/front-app/src/record_filters.rs#L260-L445)
- [query_builder.rs:60-120](file://rust/crates/front-core/src/query_builder.rs#L60-L120)
- [query_cache.rs:1-100](file://rust/crates/front-core/src/query_cache.rs#L1-L100)
- [rest.rs:1166-1218](file://rust/crates/server/src/query/entry/rest.rs#L1166-L1218)

## Conclusion
Nudge CRM’s frontend filtering system cleanly separates user-facing filter input from server-compatible predicate generation. The frontend validates operators per field type, resolves composite targets, constructs normalized JSON filter trees, and embeds those trees into well-formed GraphQL operations. The cache normalizes variables, tracks state, indexes records, and exposes lookup tools for downstream mutation flows.

On the server side, filters follow a common JSON-language representation translated into database-safe SQL. The group-by path has been consolidated through `group_by_with_options`, giving GraphQL and REST consistent access to dimension definitions, aggregation selection, ordering, timezone handling, and optional per-record sampling. Channel visibility integrates into this path by requiring READ access for grouped fields while preserving masked channel fields through the execution pipeline.

To extend this system safely:

- Add filter operators consistently across frontend enums, parsing, allowlisting, predicate construction, and server-side SQL generation.
- Preserve composite field defaults instead of inventing custom string routing wherever possible.
- Prefer exact and prefix-like predicates for better index utilization.
- Extend group-by dimensions through the shared GraphQL definition parser so REST stays synchronized.
- Respect READ permission rules for grouped fields and rely on visibility masks rather than bypassing them.
- Bind mutation outcomes to the cache’s record index and trigger refetches only for affected queries.

[No sources needed since this section summarizes without analyzing specific files]