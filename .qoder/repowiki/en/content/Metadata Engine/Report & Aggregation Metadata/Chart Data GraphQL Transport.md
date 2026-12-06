# Chart Data GraphQL Transport

<cite>
**Referenced Files in This Document**
- [chart_data.rs](file://rust/crates/server/src/metadata/api/chart_data.rs)
- [api.rs](file://rust/crates/server/src/metadata/api.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [selection.rs](file://rust/crates/server/src/metadata/api/selection.rs)
- [dashboard.rs](file://rust/crates/front-app/src/dashboard.rs)
- [chart-data-reference-2026-12-01.json](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json)
- [chart-data-port-2026-12-02.json](file://rust/parity/dashboards/chart-data-port-2026-12-02.json)
- [chart-data-reference-bar-rules-2026-12-02.json](file://rust/parity/dashboards/chart-data-reference-bar-rules-2026-12-02.json)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Endpoint Entry Points and Registration](#endpoint-entry-points-and-registration)
3. [GraphQL Schema Contract](#graphql-schema-contract)
4. [Request Processing Flow](#request-processing-flow)
5. [Chart Types and Output Models](#chart-types-and-output-models)
6. [Configuration, Validation, and Error Behavior](#configuration-validation-and-error-behavior)
7. [Data Access and Grouping Strategy](#data-access-and-grouping-strategy)
8. [Boundary Limits and Serialization](#boundary-limits-and-serialization)
9. [Widget Defaults and Timezone Preferences](#widget-defaults-and-timezone-preferences)
10. [Tests and Parity Artifacts](#tests-and-parity-artifacts)
11. [Open Work and Limitations](#open-work-and-limitations)

## Introduction

This document describes the `/metadata` chart data transport introduced into the Nudge codebase as a new port for Twenty’s `barChartData`, `pieChartData`, and `lineChartData` operations. The transport lives under the metadata GraphQL layer and is implemented as a single dispatch point that parses request configuration, resolves field metadata, executes a one-dimensional group-by aggregation against the shared query runner, and renders a chart-specific DTO shape intended for dashboards.

At runtime, chart queries enter through the metadata API handlers, pass into a `dispatch` function in `chart_data.rs`, construct a `GroupByDefinition` plus a single aggregate definition from the input, and delegate to `crate::query::runner::group_by`.

On the front end, dashboards no longer create bar or pie charts with empty field identifiers. When a user adds a new chart widget, `ChartDefaults` derives the object, aggregate, and grouping fields from the Opportunity object’s `amount` and `stage` fields; per-user `timeZone` and `calendarStartDay` are then merged into the default configuration via `chart_user_preferences`.

```mermaid
flowchart TD
    Client["Client GraphQL Request"] --> Handlers["Metadata API Handlers"]
    Handlers --> Dispatch["Dispatch by Operation Name"]
    Dispatch --> Build["Build Chart Payload"]
    Build --> ResolveConfig["Parse and Validate Configuration"]
    ResolveConfig --> LoadMeta["Load Object and Field Metadata"]
    LoadMeta --> Permissions["Resolve Record Permissions"]
    Permissions --> RunnerSchema["Build RunnerSchema"]
    RunnerSchema --> GroupBy["Execute group_by With One Dimension + One Aggregate"]
    GroupBy --> Entries["Normalize, Sort, Truncate Entries"]
    Entries --> Render["Render Chart-Specific DTO"]
    Render --> Response["Serialized JSON Response"]

    WidgetAdd["User Adds New Chart Widget"] --> Defaults["Derive defaults<br/>from Opportunity.amount/stage"]
    Defaults --> UserPrefs["Merge timeZone/calendarStartDay"]
    UserPrefs --> Config["default_widget_configuration(...)"]
    Config --> DashboardSave["Persisted Dashboard Widget"]
```

**Section sources**
- [handlers.rs:244-246](file://rust/crates/server/src/metadata/api/handlers.rs#L244-L246)
- [chart_data.rs:28-80](file://rust/crates/server/src/metadata/api/chart_data.rs#L28-L80)
- [dashboard.rs:537-694](file://rust/crates/front-app/src/dashboard.rs#L537-L694)

## Endpoint Entry Points and Registration

The three chart operations are exposed as top-level GraphQL fields on the metadata schema. The handler routing checks each operation name only when the parent operation is a query, then calls the shared `dispatch` function.

| Operation name | Resolved Rust variant | Chart GraphQL typename | Dimension key used by the runner |
|---|---:|---:|---:|
| `barChartData` | `Chart::Bar` | `BarChartData` | `primaryAxisGroupByFieldMetadataId` |
| `pieChartData` | `Chart::Pie` | `PieChartData` | `groupByFieldMetadataId` |
| `lineChartData` | `Chart::Line` | `LineChartData` | `primaryAxisGroupByFieldMetadataId` |

The handler dispatch entry is at [handlers.rs:244-246](file://rust/crates/server/src/metadata/api/handlers.rs#L244-L246). The `dispatch` function forwards an unknown operation name to a validation error instead of allowing the operation to run or returning success with a null payload.

```mermaid
sequenceDiagram
    participant Client as "GraphQL Client"
    participant Handler as "Metadata Handlers"
    participant Dispatcher as "chart_data.dispatch"
    participant Builder as "build(ctx, chart)"
    participant Runner as "group_by"
    participant Renderer as "render(chart, ...)"

    Client->>Handler: Query including barChartData / pieChartData / lineChartData
    Handler->>Dispatcher: Check context.is_query and operation name
    Dispatcher->>Builder: build(...)
    Builder->>Runner: Execute one-dimension aggregation
    Runner-->>Builder: Grouped rows
    Builder->>Renderer: Normalize entries per chart
    Renderer-->>Client: Chart DTO
```

**Diagram sources**
- [handlers.rs:244-246](file://rust/crates/server/src/metadata/api/handlers.rs#L244-L246)
- [chart_data.rs:498-579](file://rust/crates/server/src/metadata/api/chart_data.rs#L498-L579)

**Section sources**
- [handlers.rs:244-246](file://rust/crates/server/src/metadata/api/handlers.rs#L244-L246)
- [chart_data.rs:28-80](file://rust/crates/server/src/metadata/api/chart_data.rs#L28-L80)

## GraphQL Schema Contract

### Input Types

The reference contract defines three equivalent input types:

| Input type | Required fields | Notes |
|---|---|---|
| `BarChartDataInput` | `objectMetadataId`, `configuration` | Both are non-null; `configuration` is typed as JSON |
| `PieChartDataInput` | `objectMetadataId`, `configuration` | Same shape as Bar |
| `LineChartDataInput` | `objectMetadataId`, `configuration` | Same shape as Bar |

These appear in the live parity artifact at [chart-data-reference-2026-12-01.json:3-27](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L3-L27), [30-54](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L30-L54), and [57-81](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L57-L81). The test suite asserts the same structure using `input` arguments named `BarChartDataInput!`, `PieChartDataInput!`, and `LineChartDataInput!`, which confirms the registration locations referenced by the implementation plan even if exact line numbers differ across branches.

### Output Types

Each chart returns its own object type:

| Output type | Meaning |
|---|---:|
| `BarChartData` | Tabular bars keyed by dimension name and measure |
| `PieChartData` | Items with string keys and numeric values |
| `LineChartData` | Time-like series built from dimension labels and measures |

Common output fields include:

- `hasTooManyGroups` — signals whether more groups were present than allowed
- `formattedToRawLookup` — maps formatted labels back to raw grouped keys
- Labeling fields such as `xAxisLabel` and `yAxisLabel`, where applicable
- Visibility flags such as `showLegend` and `showDataLabels`
- Series- or item-shaped `data` collections

For example, Line chart series and data-point types are recorded in the parity artifact at [chart-data-reference-2026-12-01.json:524-599](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L524-L599).

### Registration Locations

According to the implementation specification:

- Chart object types are defined in `api.rs` at lines 1026–1075.
- Input definitions are registered at lines 2475–2489.
- Field-to-root mappings use selection registrations around lines 1135–1137 and 1210–1212.
- Top-level selection support appears around lines 557–559.
- Handler wiring for the three operations is at [handlers.rs:244-246](file://rust/crates/server/src/metadata/api/handlers.rs#L244-L246).

The codebase uses `api.rs` as the GraphQL module entrypoint and registers chart types and argument specifications in its selection registry. For this document, those ranges describe where the schema artifacts must exist rather than asserting current branch line positions exactly.

**Section sources**
- [chart-data-reference-2026-12-01.json:3-27](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L3-L27)
- [chart-data-reference-2026-12-01.json:524-599](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L524-L599)
- [selection.rs:1583-1591](file://rust/crates/server/src/metadata/api/selection.rs#L1583-L1591)
- [selection.rs:2475-2489](file://rust/crates/server/src/metadata/api/selection.rs#L2475-L2489)
- [handlers.rs:244-246](file://rust/crates/server/src/metadata/api/handlers.rs#L244-L246)

## Request Processing Flow

A successful chart request follows these stages:

1. **Authentication check.** The builder obtains authentication from the operation context. If missing, it returns an unauthenticated error.
2. **Input extraction.** It reads the first argument as the chart input value.
3. **Object resolution.** It extracts `objectMetadataId` from the input and looks up the corresponding flat object metadata.
4. **Active field discovery.** It collects all active fields belonging to the resolved object.
5. **Configuration parsing.** It validates `configurationType`, aggregate operation, required UUID fields, date granularity, timezone, and other optional visualization options.
6. **Permission integration.** It constructs record permissions and builds a `RunnerSchema` suitable for the REST-backed query runner.
7. **Aggregation execution.** It performs one group-by dimension with one aggregate.
8. **Normalization and rendering.** It formats dimension labels, sorts them, limits the group count, and produces chart-specific JSON.

```mermaid
flowchart TD
    Start([Chart GraphQL Call]) --> AuthCheck["Unauthenticated?"]
    AuthCheck -->|Yes| UnauthErr["Return Unauthenticated Error"]
    AuthCheck -->|No| ReadInput["Read input.Argument"]
    ReadInput --> ObjectId["Parse objectMetadataId"]
    ObjectId --> ObjectFound{"Object Found?"}
    ObjectFound -->|No| NotFound["Return Not Found Error"]
    ObjectFound -->|Yes| LoadFields["Load Active Fields"]
    LoadFields --> ParseConfig["parse_configuration(...)"]
    ParseConfig --> ConfigOk{"Configuration Valid?"}
    ConfigOk -->|No| UserErr["Return User-Input Validation Errors"]
    ConfigOk --> BuildSchema["Build RunnerSchema With Permissions"]
    BuildSchema --> GroupByRun["group_by(One Dimension, One Aggregate)"]
    GroupByRun --> FormatEntries["format_dimension + sort"]
    FormatEntries --> Limit["Truncate to MAX_GROUPS"]
    Limit --> RenderJson["Render Chart DTO"]
    RenderJson --> End([Response])
```

**Diagram sources**
- [chart_data.rs:162-205](file://rust/crates/server/src/metadata/api/chart_data.rs#L162-L205)
- [chart_data.rs:240-471](file://rust/crates/server/src/metadata/api/chart_data.rs#L240-L471)

**Section sources**
- [chart_data.rs:162-205](file://rust/crates/server/src/metadata/api/chart_data.rs#L162-L205)
- [chart_data.rs:240-471](file://rust/crates/server/src/metadata/api/chart_data.rs#L240-L471)

## Chart Types and Output Models

### Common Elements

Every rendered chart includes:

| Shared field | Purpose |
|---|---|
| `__typename` | Explicitly identifies the response type as requested |
| `formattedToRawLookup` | Maps human-readable labels back to raw grouped values |
| `hasTooManyGroups` | Allows clients to indicate that results were truncated |
| `showLegend` | Controls visual legend display |
| `showDataLabels` | Controls display of inline measurement values |

### Pie Chart

A pie chart represents categories and values without a tabular row model. Its `data` array contains objects with `key` and `value`, and it additionally supports `showCenterMetric`.

| Output field | Type description | Default behavior when not supplied |
|---|---|---:|
| `data` | List of items | Always produced |
| `indexBy` | Not present | Pie charts do not expose index-based row layout |
| `series` | Not present | Pie charts use simple items |
| `showCenterMetric` | Boolean control | Defined in the renderer but not part of every parity object |

### Bar Chart

Bar charts use a row-oriented model indexed by the dimension field name:

- `indexBy` holds the dimension field name.
- `keys` lists the aggregate field name.
- `series` contains a single series whose key is the aggregate field name.
- Each `data` row contains a label for the dimension column and a measure value under the aggregate column name.
- `layout` defaults to `VERTICAL`.
- `groupMode` defaults to `GROUPED`.

When the bar axis’s aggregate field ID equals its primary axis dimension field ID, both axis references resolve to the same field. In that case, the implementation reuses the dimension field’s name with an `-aggregate` suffix for the aggregate-side surface:

- `indexBy` keeps the plain dimension field name.
- `keys` contains `<dimension-field>-aggregate`.
- The series key is also `<dimension-field>-aggregate`.
- Every `data` row carries both the dimension label and the aggregated measure under the suffixed key.

This matches the parity rules and unit tests, including examples such as `createdAt-aggregate`, `name-aggregate`, and `jobTitle-aggregate`.

### Line Chart

Line charts serialize one series per call:

- A deterministic series key is produced from the object ID and serialized configuration using a SHA-256 hash prefix.
- `data` contains points with formatted x-axis labels and numeric y-axis values.
- Date fields use granularity-aware formatting; other fields render option labels where available.

Unlike bar charts, line charts do not apply the same `-aggregate` suffix rule to their series key when both axis IDs refer to the same dimension. The tests assert that pie and line ignore bar-specific axes (`layout`, `groupMode`, and the bar dimension key), while the parity artifact records that the line series retains the plain dimension name in its series key even when both axis IDs match.

```mermaid
graph TB
    Rows["Grouped Database Rows"] --> Normalize["Normalize Dimension + Measure"]
    Normalize --> Sort["Sort Null Last, Otherwise Lexicographic"]
    Sort --> PieModel["Pie Model<br/>key/value items"]
    Normalize --> BarModel["Bar Model<br/>dimension-indexed rows"]
    BarModel --> SuffixCheck{"Dimension field ID == Aggregate field ID?"}
    SuffixCheck -->|Yes| SuffixKey["Use <field>-aggregate<br/>for keys and series key"]
    SuffixCheck -->|No| PlainKey["Use measure field name<br/>for keys and series key"]
    SuffixKey --> BarOutput["BarChartData"]
    PlainKey --> BarOutput
    Normalize --> LineModel["Line Model<br/>x/y data points"]
    LineModel --> LineOutput["LineChartData"]
    PieModel --> PieOutput["PieChartData"]
```

**Diagram sources**
- [chart_data.rs:341-471](file://rust/crates/server/src/metadata/api/chart_data.rs#L341-L471)
- [chart_data.rs:498-579](file://rust/crates/server/src/metadata/api/chart_data.rs#L498-L579)
- [chart-data-reference-bar-rules-2026-12-02.json:250-359](file://rust/parity/dashboards/chart-data-reference-bar-rules-2026-12-02.json#L250-L359)

**Section sources**
- [chart_data.rs:498-579](file://rust/crates/server/src/metadata/api/chart_data.rs#L498-L579)
- [chart-data-reference-2026-12-01.json:524-599](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L524-L599)
- [chart-data-reference-bar-rules-2026-12-02.json:14-53](file://rust/parity/dashboards/chart-data-reference-bar-rules-2026-12-02.json#L14-L53)

## Configuration, Validation, and Error Behavior

### Configuration Shape

The `configuration` object is validated inside `parse_configuration`. Required inputs are enforced before field lookup so that invalid configuration can be rejected quickly.

| Configuration field | Meaning | Validation behavior |
|---|---|---|
| `configurationType` | Must match `BAR_CHART`, `PIE_CHART`, or `LINE_CHART` based on the operation | Missing or wrong type records an error |
| `aggregateOperation` | Selects the aggregation strategy | Unknown values produce a user-input error describing accepted operations |
| `aggregateFieldMetadataId` | Identifies the measure field | Must be present, valid, and active |
| `primaryAxisGroupByFieldMetadataId` | Dimension field for bar and line charts | Required when configured for that chart type |
| `groupByFieldMetadataId` | Dimension field for pie charts | Required when configured for that chart type |
| `primaryAxisDateGranularity` | Controls date label formatting | Defaults to no grouping when absent |
| `dateGroupingTz` | Timezone applied during group-by | Defaults to UTC when absent |
| `showLegend` | Bar/pie/line legend visibility flag | Defaults appropriately per chart |
| `showDataLabels` | Shows measurement labels | Defaults appropriately per chart |
| `layout` | Bar layout mode | Required for bar charts; defaults to `VERTICAL` for pie and line |
| `groupMode` | Bar grouping mode | Optional for bar charts; defaults to `GROUPED` |

### Bar Chart Axis Validation Order

Bar chart validation collects errors in a fixed sequence that mirrors the reference system:

1. `configurationType`
2. `aggregateFieldMetadataId`
3. `aggregateOperation`
4. `primaryAxisGroupByFieldMetadataId`
5. `groupMode`
6. `layout`

The expected combined error message starts with the configuration type violation, followed by aggregate UUID presence and syntax errors, then the list of supported aggregate operations, then the primary axis UUID requirement, and finally the bar-axis enum constraints. This ordering ensures the server DTO no longer diverges from the reference contract and gives clients a predictable diagnostic sequence.

Within that sequence, `groupMode` is treated as optional but validated when supplied, whereas `layout` is required for bar charts:

| Bar layout / groupMode condition | Expected behavior |
|---|---|
| Both absent | Returns a “layout should not be empty” validation error |
| `layout` absent, `groupMode` supplied and invalid | Returns only the `groupMode` enum error |
| `groupMode` absent, `layout` absent | Returns only the combined “layout should not be empty, layout must be one of the following values: VERTICAL, HORIZONTAL” error |
| Either is out of set | Returns the corresponding enum error for that field |
| `groupMode` is null or absent in accepted requests | Defaults to `GROUPED` |
| `layout` is null or absent in accepted requests | Produces a required-layout error |

The parity capture records one notable divergence for the case where only an invalid `groupMode` is supplied: the port omits `should not be empty` from its message because the validator sees a concrete (invalid) value rather than a missing one. The parity comparison marks that specific case as `messageMatch: false`, confirming that the remaining bar-axis message order still needs review.

### Pie and Line Ignore Bar-Axis Fields

Pie and line configurations intentionally ignore `layout`, `groupMode`, and `primaryAxisGroupByFieldMetadataId`. Tests assert that passing an invalid bar layout such as `DIAGONAL` to a pie chart does not fail configuration parsing; instead, the field is ignored and defaults (`VERTICAL` for `layout`, `GROUPED` for `groupMode`) apply.

The parity artifact also captures line variants sending `groupMode` and `layout`, recording that they are ignored rather than validated for line or pie operations. This separation clarifies that the bar axis validation scope belongs to bar-chart processing only.

### Error Categories

| Condition | Category | Example message concept |
|---|---|---|
| Unknown operation name sent to `dispatch` | GraphQL validation error | Indicates that the requested field cannot be queried |
| Missing authentication | GraphQL unauthenticated error | Authentication required |
| Invalid `objectMetadataId` | GraphQlError wrapping an invalid-UUID message | Includes original value |
| Object metadata not found | GraphQL not-found error | Reports the object ID |
| Unknown field metadata ID | GraphQL not-found error | Reports the field ID |
| Missing required UUID configuration fields | GraphQL user-input error | Messages list both “should not be empty” and “must be a UUID” |
| Invalid aggregate operation | GraphQL user-input error | Lists supported operations |
| Invalid or missing bar `layout` | GraphQL user-input error | Requires VERTICAL or HORIZONTAL |
| Invalid bar `groupMode` | GraphQL user-input error | Requires STACKED or GROUPED |
| Unknown output field selected by client | GraphQL validation error | Says the field cannot be queried on the chart type |
| Missing required selection for a chart type | GraphQL validation error | Says the type must have a selection |
| Runner errors | GraphQL internal error | Passes the runner error message |

The validator therefore protects two layers:

1. **Input/configuration layer:** Validates UUID syntax, presence, chart-type requirements, and bar-axis enums in a documented deterministic order.
2. **GraphQL schema layer:** Requires selected output fields and rejects names not registered on each chart type.

**Section sources**
- [chart_data.rs:105-161](file://rust/crates/server/src/metadata/api/chart_data.rs#L105-L161)
- [chart_data.rs:201-238](file://rust/crates/server/src/metadata/api/chart_data.rs#L201-L238)
- [chart_data.rs:699-840](file://rust/crates/server/src/metadata/api/chart_data.rs#L699-L840)
- [chart-data-port-2026-12-02.json:10-53](file://rust/parity/dashboards/chart-data-port-2026-12-02.json#L10-L53)
- [chart-data-reference-bar-rules-2026-12-02.json:250-359](file://rust/parity/dashboards/chart-data-reference-bar-rules-2026-12-02.json#L250-L359)

## Data Access and Grouping Strategy

### One-Dimensional Aggregation

The implementation does not implement complex multi-series or multi-dimension logic per chart kind. Instead, it converts the chart configuration into a single `GroupByDefinition` and a single `Aggregate`:

| Chart kind | Dimension field source | Aggregate source |
|---|---|---|
| Bar | `primaryAxisGroupByFieldMetadataId` | `aggregateFieldMetadataId` |
| Pie | `groupByFieldMetadataId` | `aggregateFieldMetadataId` |
| Line | `primaryAxisGroupByFieldMetadataId` | `aggregateFieldMetadataId` |

The resulting `GroupByDefinition` carries:

- `field_name` — the dimension field’s SQL-compatible name.
- `sub_field_name` — derived from the dimension field’s metadata type.
- Granularity.
- Week start day — not set.
- Unnest setting — not set.
- Time zone — converted from the configuration value and passed to the runner.

Composite sub-field mapping supports:

- `FullName` → `firstName`
- `Currency` → `value`
- `Number`, `Date`, `DateTime` → none
- Other field types → none

The aggregate similarly applies the aggregate field’s sub-field semantics.

```mermaid
flowchart TD
    Config["Chart Configuration"] --> Resolver["Resolved Fields"]
    Resolver --> DimDef["GroupByDefinition<br/>Dimension Field"]
    Resolver --> AggDef["Aggregate<br/>Measure Field"]
    DimDef --> RunnerCall["group_by(rows, definitions)"]
    AggDef --> RunnerCall
    RunnerCall --> GroupRows["GroupByRow Objects"]
```

**Diagram sources**
- [chart_data.rs:240-471](file://rust/crates/server/src/metadata/api/chart_data.rs#L240-L471)

### Permission-Aware Execution

The query runner receives permission information constructed from the authenticated caller and workspace. This ensures chart data respects record-level access rules when reading from the database.

**Section sources**
- [chart_data.rs:240-471](file://rust/crates/server/src/metadata/api/chart_data.rs#L240-L471)

## Boundary Limits and Serialization

### Maximum Groups

The constant `MAX_GROUPS` is set to `100`. The group-by call requests up to `MAX_GROUPS + 1`, allowing the builder to detect overflow. When more than 100 groups are returned:

1. `hasTooManyGroups` is set to true.
2. Results are truncated to 100 entries.
3. A formatted-to-raw lookup is still constructed over the truncated set.

Clients should treat `hasTooManyGroups` as a signal that additional pagination, filtering, or broader grouping may be needed.

### Sorting

Entries are sorted using:

- Null dimension values last.
- Non-null string representations ordered lexicographically.

This affects label order for select, multiselect, text, and related dimensions.

### Date Formatting

Date fields generate formatted labels based on granularity:

- Month names for monthly views.
- Quarter strings for quarterly grouping.
- Year-only labels for annual grouping.
- Short month day combinations for daily grouping.
- Preserved labels for predefined values like days of the week and months of the year.

The parity artifact confirms that types such as `hasTooManyGroups` and `formattedToRawLookup` belong to the chart outputs.

```mermaid
flowchart TD
    Row["GroupByRow"] --> Extract["Extract Group Key and Measure"]
    Extract --> IsDate{"Dimension is Date or DateTime?"}
    IsDate -->|Yes| DateFormat["Format With Granularity and Timezone"]
    IsDate -->|No| OptionOrText["Use Raw Text or Option Label"]
    DateFormat --> SortKey["Produce Sort Key"]
    OptionOrText --> SortKey
    SortKey --> Limit100["Truncate After More Than 100 Groups"]
```

**Diagram sources**
- [chart_data.rs:341-471](file://rust/crates/server/src/metadata/api/chart_data.rs#L341-L471)
- [chart-data-reference-2026-12-01.json:472-499](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L472-L499)

**Section sources**
- [chart_data.rs:1-14](file://rust/crates/server/src/metadata/api/chart_data.rs#L1-L14)
- [chart_data.rs:341-471](file://rust/crates/server/src/metadata/api/chart_data.rs#L341-L471)

## Widget Defaults and Timezone Preferences

Before this change, adding a new bar or pie dashboard widget created configuration entries with empty `objectMetadataId`, `aggregateFieldMetadataId`, and either `primaryAxisGroupByFieldMetadataId` or `groupByFieldMetadataId`. The current implementation replaces that pattern with explicit default derivation sourced from workspace metadata and member preferences.

### Default Source: Opportunity Object

`ChartDefaults` holds the persistent default identifiers that a newly added chart widget inherits:

| Field | Meaning | Default behavior |
|---|---|---|
| `object_metadata_id` | Selected object for the widget | Derived from the Opportunity object’s ID |
| `aggregate_field_metadata_id` | Measure or aggregate field | First matching Opportunity `amount` field ID |
| `group_by_field_metadata_id` | Dimension or grouping field | First matching Opportunity `stage` field ID |
| `timezone` | Per-user timezone propagated to chart configuration | Resolved later from the authenticated member |
| `first_day_of_the_week` | Per-user calendar weekday preference | Resolved later from the authenticated member |

`chart_defaults_from_objects` searches the provided object list for an object whose singular name equals `opportunity`. If no Opportunity object exists, it returns a fully defaulted `ChartDefaults` value containing empty IDs and unset timezone fields. If the Opportunity object exists, it finds fields by their `name` property and inserts the matched field IDs:

- `amount` becomes `aggregate_field_metadata_id`.
- `stage` becomes `group_by_field_metadata_id`.

### User Preferences: Timezone and Calendar Start Day

`chart_user_preferences` reads the authenticated member profile contained in the user JSON value:

- `workspaceMember.timeZone` → `Option<String>`
- `workspaceMember.calendarStartDay` → `Option<i64>`

These preferences are not computed from `ChartDefaults`; instead, they are returned alongside the defaults and later merged into the mutable `ChartDefaults` instance used when constructing widgets.

### Widget Creation Flow

The widget creation flow is:

1. `fetch_dashboard` loads the authenticated dashboard, page layout, and workspace metadata.
2. `chart_defaults_from_objects(&metadata.objects)` derives Opportunity-based object, amount, and stage defaults.
3. The component effect reads the current user, calls `chart_user_preferences`, and assigns the resulting `timezone` and `first_day_of_the_week` back into the fetched `ChartDefaults`.
4. `state.set_chart_defaults` stores the populated defaults in the edit state.
5. `widget_from_picker` forwards those defaults to `default_widget_configuration`.
6. `default_widget_configuration` creates:
   - Bar and aggregate charts with `primaryAxisGroupByFieldMetadataId`, `aggregateFieldMetadataId`, `aggregateOperation: "SUM"`, and persisted `timezone`/`firstDayOfTheWeek`.
   - Pie charts with `groupByFieldMetadataId` and `orderBy: "FIELD_POSITION_ASC"`.
   - Line charts with the default bar base, including the dimension and aggregate field defaults.
   - iFrame and rich-text configurations for their respective widget types.

```mermaid
flowchart TD
    Load["Load Workspace Metadata"] --> Defaults["chart_defaults_from_objects(objects)"]
    Defaults --> Opportunity{"Opportunity Object Exists?"}
    Opportunity -->|No| EmptyDefaults["Empty ChartDefaults"]
    Opportunity -->|Yes| MapFields["Map<br/>amount → aggregateFieldMetadataId<br/>stage → group_by_fieldMetadataId"]
    MapFields --> Prefs["chart_user_preferences(auth.user)"]
    EmptyDefaults --> Prefs
    Prefs --> Merge["Merge timezone/firstDayOfTheWeek into ChartDefaults"]
    Merge --> Widget["default_widget_configuration(item, defaults)"]
    Widget --> BarCfg["Bar/AAggregate:<br/>amount SUM,<br/>stage dimension"]
    Widget --> PieCfg["Pie:<br/>stage groupBy,<br/>order by field position"]
    Widget --> LineCfg["Line:<br/>same dimension + amount aggregate"]
```

**Diagram sources**
- [dashboard.rs:537-569](file://rust/crates/front-app/src/dashboard.rs#L537-L569)
- [dashboard.rs:669-694](file://rust/crates/front-app/src/dashboard.rs#L669-L694)
- [dashboard.rs:2611-2629](file://rust/crates/front-app/src/dashboard.rs#L2611-L2629)
- [dashboard.rs:2680-2740](file://rust/crates/front-app/src/dashboard.rs#L2680-L2740)

### Before-and-After Behavior

| Scenario | Previous behavior | Current behavior |
|---|---|---|
| Add vertical bar chart | Created chart with empty field IDs | Creates chart with Opportunity object ID, `amount` aggregate, `stage` dimension, SUM aggregation, timezone, and weekday preference |
| Add horizontal bar chart | Created chart with empty field IDs | Same defaults, different `bar_layout` and icon rotation |
| Add line chart | Created chart with empty field IDs | Same object and field defaults, line configuration type |
| Add pie chart | Created chart with empty field IDs | Uses Opportunity `stage` as `groupByFieldMetadataId`, preserves SUM amount through common configuration generation, and sets `orderBy: FIELD_POSITION_ASC` |
| Add aggregate chart | Used common configuration path | Inherits amount and stage defaults like other graph widgets |
| No authenticated member available | User defaults were omitted | `chart_user_preferences` treats a null user as `{}` and returns `None` for both fields; existing defaults remain unaffected |
| No Opportunity object available | Existing widget defaults path was already empty | `chart_defaults_from_objects` returns empty IDs; newly created widgets remain unconfigured until the user selects object and fields manually |

The implementation places these concerns in `dashboard.rs`, not in the metadata chart-data transport. The transport remains responsible for parsing and validating chart configuration sent by the client; this section documents the front-end default values that populate those configurations when a widget is first added.

**Section sources**
- [dashboard.rs:537-694](file://rust/crates/front-app/src/dashboard.rs#L537-L694)
- [dashboard.rs:2611-2629](file://rust/crates/front-app/src/dashboard.rs#L2611-L2629)
- [dashboard.rs:2680-2740](file://rust/crates/front-app/src/dashboard.rs#L2680-L2740)

## Tests and Parity Artifacts

### Local Unit Tests

The `chart_data.rs` module includes local unit tests covering both data output and configuration validation:

| Test | Verified behavior |
|---|---|
| Date label formatting tests | Month, quarter, year, day, weekday, and month-of-year granities produce the expected format strings |
| Line series prefix test | SHA-256 of `object_id:configuration` generates a deterministic prefixed series key |
| Aggregate operation tests | Operations map correctly to runner constants and descriptive labels |
| `bar_validation_follows_the_reference_message_order` | All invalid bar fields are collected in the reference order: configuration type, aggregate field, aggregate operation, primary axis, group mode, layout |
| `bar_requires_layout_and_leaves_group_mode_optional` | Missing or null bar layout produces a required-message plus enum error; `groupMode` remains optional |
| `pie_and_line_ignore_the_bar_axis_fields` | Bar-specific fields (`layout`, `groupMode`, `primaryAxisGroupByFieldMetadataId`) are ignored for pie and line |
| `bar_reuses_the_dimension_name_with_an_aggregate_suffix_when_fields_match` | Matching dimension and aggregate IDs produce `<field>-aggregate` keys, series key, and row columns |

The dashboard unit tests cover default behavior in the front end:

| Test scenario | Verified behavior |
|---|---|
| Default widget configuration from picker items | Bar picker item produces correct `configurationType`, `layout`, color, legend, data-label, dimension, aggregate, and SUM aggregate settings |
| Opportunity-derived defaults | `ChartDefaults` picks the first Opportunity `amount` field as aggregate and the first Opportunity `stage` field as group-by dimension |
| Bar defaults propagation | Bar configuration’s `primaryAxisGroupByFieldMetadataId` and `aggregateFieldMetadataId` equal the computed defaults |
| Pie defaults propagation | Pie configuration’s `groupByFieldMetadataId` equals the computed defaults and `orderBy` is `FIELD_POSITION_ASC` |
| Per-user timezone merge | `chart_user_preferences` retrieves `timeZone` and `calendarStartDay` from the member object |

### Selection Registry Tests

The selection registry covers chart data behavior at the GraphQL boundary:

- `chart_data_input_matches_the_reference_shape` asserts the shape of chart input usage in a GraphQL query.
- `chart_data_missing_configuration_is_the_reference_message` verifies the validation wording when `configuration` is absent.
- `chart_data_missing_input_argument_is_required` ensures that omitting the `input` argument returns the required-argument error message.
- `chart_data_requires_a_selection_and_rejects_unknown_output_fields` ensures:
  - Every chart type requires a selection.
  - Selecting an unknown field returns a GraphQL validation error naming the chart type and field.

### Live Parity Capture

#### Reference Shape Artifact

The file [chart-data-reference-2026-12-01.json](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json) captures the wire shape produced by the reference system. It includes:

- `BarChartDataInput`, `PieChartDataInput`, `LineChartDataInput`
- `BarChartData`, `PieChartData`, `LineChartData`
- Line chart helper types `LineChartSeries` and `LineChartDataPoint`
- Common fields such as `hasTooManyGroups` and `formattedToRawLookup`

#### Bar-Rules Artifact

The reference bar-rule artifact [chart-data-reference-bar-rules-2026-12-02.json](file://rust/parity/dashboards/chart-data-reference-bar-rules-2026-12-02.json) documents and captures:

- Bar probe outputs for cases such as `bar_avg_on_created`, `bar_sum_on_name`, `bar_both`, `bar_groupmode_only_bad`, `bar_no_layout`, and `bar_null_layout`.
- The explicit rule table:
  - `bar.groupMode`: optional; null or absent defaults to `GROUPED`; out-of-set yields a group-mode enum message.
  - `bar.layout`: required; missing or null yields “layout should not be empty, layout must be one of the following values”; out-of-set yields the enum message.
  - `bar.measureKey`: matching dimension and aggregate fields use `<field>-aggregate`.
  - `bar.messageOrder`: configuration type, aggregate field, aggregate operation, primary axis, group mode, layout.
  - `http`: scalar UUID rejection returns HTTP 400; execution-stage rejections return HTTP 200.
  - `numericAggregates`: sum over text returns zero per group; max over datetime returns epoch milliseconds.
  - `pie.line`: layout and groupMode are unvalidated for pie and line, and the line series preserves the plain dimension name when both IDs match.

#### Port vs Reference Comparison Artifact

The port comparison artifact [chart-data-port-2026-12-02.json](file://rust/parity/dashboards/chart-data-port-2026-12-02.json) runs the port live against the lane build and compares it to the stored reference probe expectations. Relevant observations include:

- The `all_invalid_bar` case expects the full concatenated message starting with configuration type and ending with the layout enum message.
- The `bar_bad_groupmode` case records `messageMatch: false` because the port reports only the group-mode enum message rather than including “layout should not be empty”.
- The `bar_groupmode_null` case shows the port defaulting to `GROUPED` when the reference also defaults it, with a structural match on the data payload.
- The `bar_same_field` case notes structural equivalence of `keys == [indexBy + "-aggregate"]` and row columns containing both dimension and suffixed aggregate values, even though port and reference fixtures use different actual dimension fields.
- The `pie_with_layout` case shows the payload matching while the reference message is nil, meaning layout is silently ignored.
- Known open divergences cover endpoint error extensions, scalar UUID handling, maximum datetime serialization, and text field summation behavior; these are separate from the verified bar-axis validation changes described here.

```mermaid
flowchart TD
    Probes["Bar Probe Cases"] --> ReferenceRules["Reference Rules and Expected Messages"]
    Probes --> PortLive["Port Live Response"]
    ReferenceRules --> Compare["Compare Message Order<br/>Default Values<br/>Aggregate Suffix"]
    PortLive --> Compare
    Compare --> StructuralMatch["Accept Matching DTO Structure"]
    Compare --> Divergence["Record Mismatches"]
```

**Diagram sources**
- [chart-data-port-2026-12-02.json:1-200](file://rust/parity/dashboards/chart-data-port-2026-12-02.json#L1-L200)
- [chart-data-reference-bar-rules-2026-12-02.json:250-359](file://rust/parity/dashboards/chart-data-reference-bar-rules-2026-12-02.json#L250-L359)

**Section sources**
- [chart_data.rs:581-628](file://rust/crates/server/src/metadata/api/chart_data.rs#L581-L628)
- [chart_data.rs:699-840](file://rust/crates/server/src/metadata/api/chart_data.rs#L699-L840)
- [dashboard.rs:3860-3951](file://rust/crates/front-app/src/dashboard.rs#L3860-L3951)
- [selection.rs:4898-4958](file://rust/crates/server/src/metadata/api/selection.rs#L4898-L4958)
- [chart-data-reference-2026-12-01.json:3-27](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L3-L27)
- [chart-data-reference-2026-12-01.json:472-599](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L472-L599)
- [chart-data-port-2026-12-02.json:10-200](file://rust/parity/dashboards/chart-data-port-2026-12-02.json#L10-L200)
- [chart-data-reference-bar-rules-2026-12-02.json:250-359](file://rust/parity/dashboards/chart-data-reference-bar-rules-2026-12-02.json#L250-L359)

## Open Work and Limitations

### Line Chart Dimension Support

Line chart dimension support is treated as open parity work relative to the upstream reference system. In Nudge’s current implementation, Line charts reuse the bar-chart dimension key (`primaryAxisGroupByFieldMetadataId`) and perform the same one-dimensional group-by strategy as Bars. The parity capture also exposes Line helper types, but the core transport focuses on the basic dimension-plus-measure scenario rather than advanced multi-series or time-axis behavior.

Importantly, the line-series name rule diverges from the bar rule: even when both axis IDs match, the line series key stays plain rather than receiving the `-aggregate` suffix.

### Front-End Defaults Are Opportunitiy-Centric

The default-widget mechanism assumes an Opportunity object exists. If the Opportunity object is absent, `chart_defaults_from_objects` returns empty IDs and the generated widget remains unconfigured until the user edits it. Likewise, `amount` and `stage` are hard-coded by field name; customizing those default choices would require updating `chart_defaults_from_objects`.

### Unsupported Scenarios

Current behavior makes these implicit boundaries clear:

- No multi-dimension axes are constructed.
- No dynamic multi-series configuration is parsed.
- Only one aggregate is evaluated.
- Too-many-groups handling truncates results rather than paginating them.
- Unknown chart configuration fields are silently ignored unless the known parser rejects them.
- Bar-specific axes (`layout`, `groupMode`, `primaryAxisGroupByFieldMetadataId`) are deliberately ignored for pie and line.
- The port’s public API surface is restricted to bar, pie, and line chart operations wired in the metadata dispatcher.
- Known differences remain between the port and reference endpoints for error extension fields, scalar UUID HTTP status, maximum datetime values, and text-sum behavior.
- Widget defaults derive from the Opportunity object rather than being configurable per workspace.
- Unauthenticated or incomplete member profiles produce `None` timezone and weekday preferences, leaving those configuration fields unset.

### Port Checklist Summary

- GraphQL types are registered in the metadata API schema.
- Input types register `objectMetadataId` and `configuration`.
- Operation names are dispatched by the metadata handlers.
- Configuration validation enforces required UUID fields, chart type, and aggregate operation.
- Missing or malformed input returns descriptive GraphQL validation or user-input errors.
- Bar axis validation collects errors in a deterministic reference-mirrored order and distinguishes required-layout errors from optional group-mode violations.
- Bar charts reuse the dimension name with an `-aggregate` suffix when aggregate and dimension field IDs are identical; pie and line do not apply this rule.
- Pie and line ignore bar-specific layout, group-mode, and primary-axis fields.
- Missing or malformed selection data is rejected earlier by the selection validator.
- The query runner performs one-dimensional grouping with record permissions.
- Output DTOs mirror the reference contract captured for bar, pie, and line charts where parity has been verified.
- New bar/pie/line widget defaults now derive from Opportunity `amount` and `stage` instead of being empty.
- Per-user `timeZone` and `calendarStartDay` are merged into generated widget configuration through `chart_user_preferences`.

**Section sources**
- [chart_data.rs:28-104](file://rust/crates/server/src/metadata/api/chart_data.rs#L28-L104)
- [chart_data.rs:699-840](file://rust/crates/server/src/metadata/api/chart_data.rs#L699-L840)
- [dashboard.rs:537-694](file://rust/crates/front-app/src/dashboard.rs#L537-L694)
- [chart-data-reference-2026-12-01.json:524-599](file://rust/parity/dashboards/chart-data-reference-2026-12-01.json#L524-L599)
- [chart-data-port-2026-12-02.json:180-569](file://rust/parity/dashboards/chart-data-port-2026-12-02.json#L180-L569)
- [chart-data-reference-bar-rules-2026-12-02.json:250-359](file://rust/parity/dashboards/chart-data-reference-bar-rules-2026-12-02.json#L250-L359)