# Report & Aggregation Metadata

<cite>
**Referenced Files in This Document**
- [aggregate.rs](file://rust/crates/server/src/query/runner/aggregate.rs)
- [group_by.rs](file://rust/crates/server/src/query/runner/group_by.rs)
- [query_runner_mod.rs](file://rust/crates/server/src/query/runner/mod.rs)
- [schema.rs](file://rust/crates/server/src/query/entry/schema.rs)
- [field.rs](file://rust/crates/server/src/metadata/flat/field.rs)
- [report_builder_report.rs](file://rust/crates/server/src/metadata/builders/report.rs)
- [metadata_builders.rs](file://rust/crates/server/src/metadata/builders.rs)
- [metadata_order.rs](file://rust/crates/server/src/metadata/order.rs)
- [README.md](file://README.md)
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
This document explains the report metadata and aggregation capabilities exposed by Nudge’s server metadata engine and query runner. It covers:

- How aggregate functions are defined, validated, transformed into database expressions, and returned to clients.
- How group-by aggregations define grouping columns, time granularities, limits, and result ordering.
- How view, filter, sort, and grouping references in field metadata participate in higher-level reporting features such as dashboards and analytical views.
- The migration action order used when reports or related metadata change schema-level dependencies.
- How GraphQL and REST entry points expose `findMany`, `groupById`, and aggregate-like operations against workspaces.

The emphasis is on dataflow, model shapes, SQL translation, errors, and consistent ordering across contexts. Where the repository does not yet implement a complete user-facing “Report Builder” object (no standalone `FlatReport` struct was found), this document distinguishes between existing aggregation primitives and the higher-level presentation constructs available through field, view, and workspace metadata.

## Project Structure
The relevant code is concentrated in two areas:

| Area | Responsibility | Key files |
|---|---|---|
| Query runner | Executes aggregates and group-by queries against Postgres; builds `SELECT` statements from Rust models. | `aggregate.rs`, `group_by.rs`, `mod.rs`, `find_many.rs` integration via imports |
| Metadata and builders | Defines flat entities, build orchestration, validation output, and dependency ordering. | `field.rs`, `builders.rs`, `builders/report.rs`, `order.rs` |
| API entry shaping | Maps object models to GraphQL/REST roots, including group-by endpoints. | `schema.rs` |
| Top-level documentation | High-level project purpose and architecture. | `README.md` |

```mermaid
graph TB
    Client["Client"]
    GraphQL["GraphQL / REST Layer"]
    RunnerMod["Query Runner Exports"]
    AggregateRunner["Aggregate Runner"]
    GroupByRunner["Group By Runner"]
    Schema["Object Model & Shape"]
    Database["Postgres"]

    Client --> GraphQL
    GraphQL --> RunnerMod
    RunnerMod --> AggregateRunner
    RunnerMod --> GroupByRunner
    AggregateRunner --> Schema
    GroupByRunner --> Schema
    AggregateRunner --> Database
    GroupByRunner --> Database
```

**Diagram sources**
- [query_runner_mod.rs:1-60](file://rust/crates/server/src/query/runner/mod.rs#L1-L60)
- [aggregate.rs:1-80](file://rust/crates/server/src/query/runner/aggregate.rs#L1-L80)
- [group_by.rs:1-60](file://rust/crates/server/src/query/runner/group_by.rs#L1-L60)

**Section sources**
- [README.md:1-120](file://README.md#L1-L120)
- [query_runner_mod.rs:1-60](file://rust/crates/server/src/query/runner/mod.rs#L1-L60)

## Core Components
The most important pieces for report-style metadata are:

- **Aggregate operation set**: A closed enum of supported aggregate operations, with parsing from string values and deterministic column aliases.
- **Aggregate definition**: An abstract request describing an operation and an optional target field, including composite sub-fields.
- **Group-by definition**: A grouping dimension over a field, its composite sub-field, and time granularity.
- **Granularity type**: A domain model for date/time truncation levels, including timezone requirements.
- **Field metadata shape**: Flat field records carry view IDs, sort IDs, group-by IDs, and relation links that connect data fields to reporting surfaces.
- **Build/report failure structure**: Validation reporting types used during metadata construction, which also support richer diagnostic responses for report configuration changes.

**Section sources**
- [aggregate.rs:1-80](file://rust/crates/server/src/query/runner/aggregate.rs#L1-L80)
- [group_by.rs:1-80](file://rust/crates/server/src/query/runner/group_by.rs#L1-L80)
- [field.rs:10-120](file://rust/crates/server/src/metadata/flat/field.rs#L10-L120)
- [report_builder_report.rs:10-80](file://rust/crates/server/src/metadata/builders/report.rs#L10-L80)

## Architecture Overview
Reports in this codebase are best understood as combinations of:

1. **Metadata definitions**, usually stored through the metadata layer, that describe objects, fields, views, filters, sorts, and relations.
2. **Query-time aggregation**, driven by explicit `Aggregate` and `GroupByDefinition` structures.
3. **SQL generation**, which converts those definitions into typed PostgreSQL expressions.
4. **Result mapping**, which returns structured JSON rows grouped by key and aggregated values.

```mermaid
sequenceDiagram
    participant Client as "Client"
    participant GraphqlRest as "GraphQL / REST Entry"
    participant Runner as "Query Runner"
    participant Agg as "Aggregate Engine"
    participant Grp as "Group By Engine"
    participant DB as "PostgreSQL"

    Client->>GraphqlRest: "Request find / group / aggregate"
    GraphqlRest->>Runner: "Resolve resolver and validate"
    Runner->>Agg: "Compute scalar aggregates"
    Agg->>DB: "Run SELECT with aggregate expressions"
    Runner->>Grp: "Compute grouped aggregates"
    Grp->>DB: "Run SELECT GROUP BY with aggregates"
    DB-->>Grp: "Rows"
    Grp-->>Runner: "Grouped result rows"
    Agg-->>Runner: "Single aggregated row"
    Runner-->>Client: "Structured results"
```

**Diagram sources**
- [schema.rs:10-80](file://rust/crates/server/src/query/entry/schema.rs#L10-L80)
- [aggregate.rs:80-160](file://rust/crates/server/src/query/runner/aggregate.rs#L80-L160)
- [group_by.rs:60-160](file://rust/crates/server/src/query/runner/group_by.rs#L60-L160)

## Detailed Component Analysis

### Aggregate Function Support
The aggregate system supports these operations:

| Operation name string | Internal value | Meaning | Output alias behavior |
|---|---|---|---|
| `totalCount` | `TotalCount` | Counts all selected rows. | Always named `totalCount`. |
| `countEmpty` | `CountEmpty` | Count null or empty values. | Prefix `countEmpty`, then capitalized field name. |
| `countNotEmpty` | `CountNotEmpty` | Count non-null and non-empty values. | Prefix `countNotEmpty`, then capitalized field name. |
| `countUniqueValues` | `CountUniqueValues` | Distinct count of the field. | Prefix `countUniqueValues`, then capitalized field name. |
| `percentageEmpty` | `PercentageEmpty` | Proportion of null or empty values. | Prefix `percentageEmpty`, then capitalized field name. |
| `percentageNotEmpty` | `PercentageNotEmpty` | Proportion of non-null and non-empty values. | Prefix `percentageNotEmpty`, then capitalized field name. |
| `countTrue` | `CountTrue` | Boolean true count. | Prefix `countTrue`, then capitalized field name. |
| `countFalse` | `CountFalse` | Boolean false count. | Prefix `countFalse`, then capitalized field name. |
| `min` | `Min` | Minimum of numeric/date/timestamp fields. | Prefix `min`, then capitalized field name. |
| `max` | `Max` | Maximum of numeric/date/timestamp fields. | Prefix `max`, then capitalized field name. |
| `avg` | `Average` | Average, with special handling for rating-type fields. | Prefix `avg`, then capitalized field name. |
| `sum` | `Sum` | Sum, with special handling for rating-type fields. | Prefix `sum`, then capitalized field name. |

The aggregate engine parses string operation names, produces deterministic aliases, resolves either a plain field or a composite sub-field, and generates safe SQL. For total-count requests without a specific field, it emits `count(*)::bigint`. For most other field-based operations, it computes a column reference based on physical metadata before wrapping it in `COUNT`, `MIN`, `MAX`, `AVG`, or `SUM` forms. Ratings are handled by extracting an integer portion because their stored representation uses a compound text format.

```mermaid
flowchart TD
    Start(["Aggregate Call"]) --> ValidateFilter["Validate read access on filter"]
    ValidateFilter --> ResolveAccess["Resolve row-level access filter"]
    ResolveAccess --> ResolveJoins["Collect relation joins required by filter"]
    ResolveJoins --> BuildWhere["Build WHERE clause"]
    BuildWhere --> EmitExpressions["Emit per-aggregate SQL expression"]
    EmitExpressions --> SelectAll["Build SELECT list"]
    SelectAll --> Execute["Execute single-row aggregation query"]
    Execute --> MapResults["Map result columns to aggregate names"]
    MapResults --> End(["Return AggregateValue list"])
```

**Diagram sources**
- [aggregate.rs:80-200](file://rust/crates/server/src/query/runner/aggregate.rs#L80-L200)
- [aggregate.rs:201-360](file://rust/crates/server/src/query/runner/aggregate.rs#L201-L360)

**Section sources**
- [aggregate.rs:1-80](file://rust/crates/server/src/query/runner/aggregate.rs#L1-L80)
- [aggregate.rs:80-200](file://rust/crates/server/src/query/runner/aggregate.rs#L80-L200)
- [aggregate.rs:201-360](file://rust/crates/server/src/query/runner/aggregate.rs#L201-L360)

#### Supported Aggregates and Field Resolution
- Total count does not require a field and always represents the overall selection size.
- Empty/non-empty counts are specialized around null checks and empty-string logic.
- Percentage aggregates operate as decimal ratios derived from count and total counts.
- Boolean aggregates use conditional counting.
- Numeric and timestamp aggregates resolve the physical column; rating aggregates extract the underlying integer segment before averaging or summing.
- Composite fields can be targeted using a main field name plus a sub-field name, which translates into computed composite column names.

**Section sources**
- [aggregate.rs:201-420](file://rust/crates/server/src/query/runner/aggregate.rs#L201-L420)

### Grouping Expressions and Time Granularity
Grouping introduces a dimension beyond a single aggregate row. Each group-by definition specifies:

| Property | Purpose |
|---|---|
| `field_name` | Target column for grouping. |
| `sub_field_name` | Optional component of a composite field. |
| `granularity` | Date/time rounding mode; defaults to no truncation. |

Supported granularity values include:

| String value | Meaning | SQL truncation strategy | Requires timezone? |
|---|---|---|---|
| `NONE` | No truncation; group by the raw value. | Falls back to day-level truncation behavior but effectively groups by value. | No |
| `DAY_OF_THE_WEEK` | Groups by localized weekday label. | Text formatting with trimmed weekday. | No |
| `MONTH_OF_THE_YEAR` | Groups by localized month label. | Text formatting with trimmed month. | No |
| `DAY` | Calendar-day grouping. | Truncates to day. | Yes |
| `WEEK` | Calendar-week grouping. | Shifts by two days for ISO week behavior, then truncates to week. | Yes |
| `MONTH` | Calendar-month grouping. | Truncates to month. | Yes |
| `QUARTER` | Calendar-quarter grouping. | Truncates to quarter. | Yes |
| `YEAR` | Calendar-year grouping. | Truncates to year. | Yes |

For date groupings, the engine validates the requested timezone against PostgreSQL’s known timezone table. If the field type requires timezone handling but none is supplied, it returns `MISSING_TIMEZONE_FOR_DATE_GROUP_BY`. If a timezone cannot be resolved, it returns `INVALID_TIMEZONE`.

Multi-select arrays are normalized to text before grouping so multiple selections produce stable labels. Non-date, non-multi-select fields are grouped directly by their column.

```mermaid
flowchart TD
    Start(["GroupBy Call"]) --> ValidateRead["Validate filter and named read access"]
    ValidateRead --> ResolveRLS["Apply row-level access filter"]
    ResolveRLS --> ValidateDefinitions["Validate grouping fields and timezone"]
    ValidateDefinitions --> BuildGroupExpression["Build each group key expression"]
    BuildGroupExpression --> EmitSelect["Emit group keys and aggregates"]
    EmitSelect --> ApplyLimit["Apply group limit"]
    ApplyLimit --> OrderAndExecute["ORDER BY group key ASC NULLS LAST, execute"]
    OrderAndExecute --> MapRows["Map grouped row + aggregated values + totalCount"]
    MapRows --> End(["GroupByRow"])
```

**Diagram sources**
- [group_by.rs:60-240](file://rust/crates/server/src/query/runner/group_by.rs#L60-L240)
- [group_by.rs:241-352](file://rust/crates/server/src/query/runner/group_by.rs#L241-L352)

**Section sources**
- [group_by.rs:1-80](file://rust/crates/server/src/query/runner/group_by.rs#L1-L80)
- [group_by.rs:60-240](file://rust/crates/server/src/query/runner/group_by.rs#L60-L240)
- [group_by.rs:241-352](file://rust/crates/server/src/query/runner/group_by.rs#L241-L352)

### Building Complex Reports
A complex report can combine multiple dimensions and summaries:

1. **Define grouping axes:** one or more group-by definitions.
2. **Attach summary metrics:** one or more aggregate definitions per metric.
3. **Add filtering criteria:** apply filters before aggregation; relation joins are added transitively based on filter requirements.
4. **Control result set size:** use the group-limit parameter so large dimensional datasets do not return too many groups.
5. **Ensure deterministic ordering:** group results are ordered by grouped key ascending with NULLS LAST. Scalars totals are returned as part of each grouped row.

Example scenario described in terms of the model:

- Group people by job title.
- Count people per role title bucket.
- Count only people who have a completed status.
- Return a total count alongside each group.

Concrete steps:

| Step | Corresponding structure | Notes |
|---|---|---|
| Define group axis | `GroupByDefinition` | Choose field and optional granularity. |
| Define metrics | `Aggregate` | Combine `totalCount`, `countNotEmpty`, `countTrue`, numeric min/max/avg/sum where applicable. |
| Attach filters | Filter input passed to runners | Relations may be joined automatically. |
| Limit output | `limit` argument on group-by | Defaults to 50 groups unless explicitly changed. |
| Read results | `GroupByRow` | Contains group key and a map of aggregate names to values. |

Because there is no top-level `FlatReport` entity defined in the analyzed code, complex reports are currently composed at query execution time rather than persisted as a single dedicated report record. Higher-level presentation still relies on metadata relationships such as view identifiers, field sort identifiers, and main-group-by identifiers.

**Section sources**
- [aggregate.rs:201-420](file://rust/crates/server/src/query/runner/aggregate.rs#L201-L420)
- [group_by.rs:60-352](file://rust/crates/server/src/query/runner/group_by.rs#L60-L352)
- [field.rs:40-120](file://rust/crates/server/src/metadata/flat/field.rs#L40-L120)

### Field Metadata and Reporting Relationships
Field metadata is the primary link between data fields and reporting surfaces. Important relationship-bearing fields include:

| Field in `FlatFieldMetadata` | Role in reports and analytics |
|---|---|
| `kanban_aggregate_operation_view_ids` | Links a field to kanban views that compute aggregates over it. |
| `calendar_view_ids` | Links a field to calendar views. |
| `calendar_end_view_ids` | Links a field to calendar end-date views. |
| `main_group_by_field_metadata_view_ids` | Indicates that this field acts as a main grouping dimension in certain views. |
| `view_sort_ids` | Records view sorts referencing this field. |
| `view_filter_ids` | Records view filters referencing this field. |
| `view_field_universal_identifiers` | Associates this field with view columns. |
| `view_filter_universal_identifiers` | Associates this field with saved filter conditions. |

These relationships allow the metadata system to understand how changing a field impacts view rendering, aggregation display, sorting, filtering, and possibly index or search behavior.

**Section sources**
- [field.rs:10-200](file://rust/crates/server/src/metadata/flat/field.rs#L10-L200)

### Presentation Formats: Charts and Dashboards
The repository contains chart-related frontend icon assets and UI components, but the analyzed source files do not define a single `ChartConfiguration` or `AnalyticalDashboard` metadata model as part of the backend. The closest presentation-aware elements are:

- Frontend icon definitions for chart bars and chart area visuals, showing that the application expects chart-oriented UI concepts.
- Field metadata view associations indicating that specific views render charts or aggregate values tied to fields.
- GraphQL schema construction, which exposes group-by resolvers for each object.

If a later implementation adds a chart configuration object, it should reuse:

- The same aggregate function names produced by `AggregateOperation`.
- The same grouping expressions produced by `GroupByDefinition` and `Granularity`.
- The same field resolution logic through `physical_field`, which understands both simple and composite fields.
- The same timezone rules enforced by group-by validation.

**Section sources**
- [schema.rs:10-120](file://rust/crates/server/src/query/entry/schema.rs#L10-L120)
- [field.rs:40-200](file://rust/crates/server/src/metadata/flat/field.rs#L40-L200)

### Validation and Report Builder Failure Reporting
The builders subsystem exposes reusable failure-report types used when metadata creation fails:

| Structure | Purpose |
|---|---|
| `FlatEntityValidationError` | Represents a single validation error, including machine-readable code, message, optional user-friendly message, and offending value. |
| `FailedFlatEntityValidation` | Groups validation failures by metadata name and validation type. |
| `OrchestratorFailureReport` | Aggregates all failures by metadata type, supports merging, and exposes total error counts. |
| `MetadataValidationErrorResponse` | Converts a builder failure report into an API response shape. |

While this is primarily metadata construction infrastructure, it is useful as the base for validating report configurations that depend on objects, fields, views, sorts, and filters.

```mermaid
classDiagram
    class FlatEntityValidationError {
        +string code
        +string message
        +string user_friendly_message
        +json value
    }

    class FailedFlatEntityValidation {
        +string validation_type
        +MetadataName metadata_name
        +Vec~FlatEntityValidationError~ errors
        +json flat_entity_minimal_information
    }

    class OrchestratorFailureReport {
        +HashMap~MetadataName, Vec~FailedFlatEntityValidation~~ by_metadata_name
        +push_all(metadata_name, failures)
        +merge(other)
        +total_errors() usize
        +failures_for(metadata_name)
    }

    class MetadataValidationErrorResponse {
        +MetadataValidationSummary summary
        +OrchestratorFailureReport errors
        +from_report(report)
    }

    OrchestratorFailureReport --> FailedFlatEntityValidation : "contains"
    MetadataValidationErrorResponse --> OrchestratorFailureReport : "wraps"
    FailedFlatEntityValidation --> FlatEntityValidationError : "contains"
```

**Diagram sources**
- [report_builder_report.rs:10-90](file://rust/crates/server/src/metadata/builders/report.rs#L10-L90)

**Section sources**
- [report_builder_report.rs:10-90](file://rust/crates/server/src/metadata/builders/report.rs#L10-L90)
- [metadata_builders.rs:1-60](file://rust/crates/server/src/metadata/builders.rs#L1-L60)

## Dependency Analysis
The aggregation and reporting stack has clear internal boundaries:

```mermaid
graph LR
    AggregateRunner["Aggregate Runner"] --> BaseRunner["Base Runner Helpers"]
    AggregateRunner --> FindManyHelpers["Find Many Helpers"]
    GroupByRunner["Group By Runner"] --> BaseRunner
    GroupByRunner --> AggregateRunner
    GroupByRunner --> FindManyHelpers
    QueryEntry["Query Entry Schema"] --> ResolverNames["Resolver Names"]
    MetadataOrder["Metadata Order"] --> ActionsReport["Actions Report"]
```

Key relationships:

- Both aggregate and group-by runners reuse shared helpers for filters, permissions, row-level security, relation joins, parameter compilation, and JSON row execution.
- Group-by depends on aggregate helpers to translate aggregate definitions into SQL expressions and to normalize result aliases.
- GraphQL/REST exposure is driven by generated resolver names derived from object metadata.
- Metadata order ensures deletions, creates, and updates happen in a deterministic sequence across types such as views, fields, indexes, and workflows.

**Diagram sources**
- [aggregate.rs:1-80](file://rust/crates/server/src/query/runner/aggregate.rs#L1-L80)
- [group_by.rs:1-60](file://rust/crates/server/src/query/runner/group_by.rs#L1-L60)
- [schema.rs:10-120](file://rust/crates/server/src/query/entry/schema.rs#L10-L120)

**Section sources**
- [aggregate.rs:1-80](file://rust/crates/server/src/query/runner/aggregate.rs#L1-L80)
- [group_by.rs:1-60](file://rust/crates/server/src/query/runner/group_by.rs#L1-L60)
- [schema.rs:10-120](file://rust/crates/server/src/query/entry/schema.rs#L10-L120)

## Performance Considerations
- Use aggregate-only queries when you need overall metrics instead of expensive grouping.
- Restrict grouping dimensions: every unique group becomes a result row. The default group-by limit is 50, which protects dashboards and tables from returning excessive group sets.
- Prefer exact groupable fields (such as foreign keys and enums) where possible; grouping multi-select arrays transforms values into text, which is less selective and can increase grouping cost.
- Avoid unnecessary depth in filters if they trigger many relation joins. The join collector gathers relations required by filters, so overly broad filters can make aggregate or group-by queries heavier.
- Use timezone-safe date grouping when needed, but be aware that `AT TIME ZONE` and truncation add database-side computation.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Common Aggregate Issues
| Problem | Likely cause | Suggested fix |
|---|---|---|
| Unknown field error | The aggregate references a field that does not exist on the target object. | Validate the field name against the object’s metadata; check relation joins if filtering by a related field. |
| Unknown sub-field error | Composite aggregate targets a missing sub-field. | Verify the parent composite field and sub-field combination matches the schema. |
| Unexpected null totals | Empty selection or filtered-out rows. | Check whether the aggregate applies to zero rows; distinguish between true empty sets and valid zero-sized groups. |
| Rating averages look wrong | Ratings may be stored as text pairs and parsed differently. | Ensure the aggregate uses fields recognized as ratings in the runner; confirm business expectations match the internal cast behavior. |

**Section sources**
- [aggregate.rs:201-420](file://rust/crates/server/src/query/runner/aggregate.rs#L201-L420)

### Common Grouping Issues
| Problem | Error code or behavior | Fix |
|---|---|---|
| Missing timezone for date grouping | `MISSING_TIMEZONE_FOR_DATE_GROUP_BY` | Supply a timezone string when grouping dates by day, week, month, quarter, or year. |
| Invalid timezone | `INVALID_TIMEZONE` | Use a timezone name accepted by PostgreSQL (`pg_timezone_names`). |
| Too many groups | Implicit limit applied after execution | Lower dimension cardinality or accept the configured limit; use drill-down facets in the UI. |
| Null group keys | Values are genuinely null | Results use `NULLS LAST`; handle nulls in client logic if necessary. |

**Section sources**
- [group_by.rs:200-352](file://rust/crates/server/src/query/runner/group_by.rs#L200-L352)

## Conclusion
Nudge’s report and aggregation capability is built on explicit runtime models rather than one monolithic “report” object in the current analyzed state:

- `AggregateOperation` defines a closed set of aggregation semantics.
- `Aggregate` describes per-metric computations over zero or one field, including composite sub-fields.
- `GroupByDefinition` and `Granularity` define dimensionality and temporal grouping.
- Grouping results are deterministically ordered by group key, with a configurable upper bound to protect performance.
- Field metadata carries rich pointers to views, sorts, filters, and aggregation surfaces, making it the foundation for higher-level dashboard configurations.
- Migration ordering ensures that schema changes affecting views, fields, and related metadata are applied safely.

When extending the system toward fully persistent report definitions, chart configurations, or analytical dashboards, align new types with these existing aggregation and grouping models so that presentation layers can reuse SQL-safe expressions, aliases, and validation behavior.