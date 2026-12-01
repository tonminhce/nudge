# Standard Application Content Catalogue

<cite>
**Referenced Files in This Document**   
- [standard-application-content-2.61.0.json](file://rust/baseline/standard-application-content-2.61.0.json)
- [standard_application.rs](file://rust/crates/server/src/standard_application.rs)
- [generate-standard-application-content.py](file://rust/tools/generate-standard-application-content.py)
- [capture-standard-application-content.py](file://rust/tools/capture-standard-application-content.py)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Catalogue Composition](#catalogue-composition)
3. [Capture Pipeline](#capture-pipeline)
4. [Generation and Validation Pipeline](#generation-and-validation-pipeline)
5. [Rust Seed Implementation](#rust-seed-implementation)
6. [Workspace-Seeded Bootstrap](#workspace-seeded-bootstrap)
7. [Parity Gate](#parity-gate)
8. [Error Handling](#error-handling)
9. [Newly Captured Families](#newly-captured-families)
10. [Performance Characteristics](#performance-characteristics)
11. [Troubleshooting Guide](#troubleshooting-guide)
12. [Conclusion](#conclusion)

## Introduction

The standard application content catalogue is a pinned, Twenty-compatible workspace bootstrap payload representing the runtime UI and navigation content for the standard application at Twenty 2.61.0. Its authoritative source artifact is `rust/baseline/standard-application-content-2.61.0.json`; it is converted into typed Rust constants that seed rows into the `core` schema, and it is produced from the upstream reference installation through the capture tooling.

At its highest level, the catalogue represents:

| Kind | Meaning |
|---|---|
| Views | Index pages, record details, configuration screens, and other views belonging to the standard application |
| View fields | Columns, labels, groupings, filter bindings, sort, search, and kanban/calendar field selections exposed by views |
| View field groups | Organized sections within a view’s field configuration |
| Page layouts, tabs, and widgets | Workspace-scoped page structure defining where view content appears |
| Command menu items | Context-sensitive actions such as exporting records or navigating between records |
| Navigation menu items | Top-level menu entries visible in the side navigation |
| Timeline activity types | Built-in timeline event categories used across objects |
| Admin role | A workspace-owned role whose identifier is linked as the standard application’s default role |

The captured JSON does not contain raw database `id` values. Instead, it records universal identifiers and nested markers that anchor references back to upstream rows, enabling reproducible parity checks across environments and preventing partial or inconsistent catalogue snapshots from entering the seed pipeline.

**Section sources**
- [standard-application-content-2.61.0.json:1-20](file://rust/baseline/standard-application-content-2.61.0.json#L1-L20)
- [standard_application.rs:12-35](file://rust/crates/server/src/standard_application.rs#L12-L35)

## Catalogue Composition

The baseline snapshot includes three structural layers:

1. `nestedIdentifiers`: counts per path/table, markers mapping raw uuids to canonical `@@nudge:<table>:<universalIdentifier>@@` tokens, and a sorted list of all replaced UUIDs.
2. `standardApplicationUniversalIdentifier`: the fixed Twenty application UUID under which all catalogued rows are inserted.
3. `tables`: one ordered entry per metadata table containing the selected workspace-scoped rows.

| Table group | Purpose in the catalogue |
|---|---|
| `view`, `viewField`, `viewFieldGroup`, `viewGroup`, `viewFilter`, `viewFilterGroup` | The Twenty view model, its columns, grouping layout, and built-in filters |
| `pageLayout`, `pageLayoutTab`, `pageLayoutWidget` | Object page shells, tabs, and embedded widgets |
| `commandMenuItem`, `navigationMenuItem` | Command palette actions and menu entries |
| `timelineActivityType` | Activity entries shown on timelines |
| `role` | The standard admin role row owned by workspace activation |

The seed omits `role` from the main insert iterator via `CATALOGUE_TABLES_OWNED_BY_WORKSPACE_ACTIVATION`. Its row is expected to exist already, and the seeder instead uses it to link the standard application’s default role without duplicating ownership semantics.

```mermaid
flowchart TD
    Start["Standard Application Content Snapshot"] --> Nested["Nested Identifiers<br/>Counts and Markers"]
    Start --> Tables["Tables Payload"]
    Tables --> Views["View Models<br/>Fields, Groups, Filters"]
    Tables --> Layouts["Page Layouts<br/>Tabs, Widgets"]
    Tables --> Menus["Command and Navigation Items"]
    Tables --> Timeline["Timeline Activity Types"]
    Tables --> Role["Admin Role Reference"]
    Views --> Seeds["Typed Rust Constants"]
    Layouts --> Seeds
    Menus --> Seeds
    Timeline --> Seeds
    Role --> Seeds
```

**Diagram sources**
- [standard-application-content-2.61.0.json:1-20](file://rust/baseline/standard-application-content-2.61.0.json#L1-L20)
- [standard_application.rs:12-35](file://rust/crates/server/src/standard_application.rs#L12-L35)

The baseline file begins with nested identifier accounting rather than rows; this guarantees that every UUID substituted during capture can be cross-checked when generating the Rust definitions.

**Section sources**
- [standard-application-content-2.61.0.json:1-20](file://rust/baseline/standard-application-content-2.61.0.json#L1-L20)
- [standard_application.rs:12-25](file://rust/crates/server/src/standard_application.rs#L12-L25)

## Capture Pipeline

### Source of Truth

The capture tool connects to an upstream Twenty reference installation described by `NUDGE_REFERENCE_DATABASE` (or a CLI-provided database URL). It executes queries against the `infra-db-1` Docker container unless overridden by `NUDGE_REFERENCE_CONTAINER`. Database credentials are redacted before error output.

The target workspace is located using the pinned `STANDARD_APPLICATION_UNIVERSAL_IDENTIFIER`, then only rows belonging to that workspace-scoped standard application row are serialized:

```python
"where \"applicationId\" = '%s'" % application_id
```

### Tables and Relations

The capture declares a fixed set of tables and two kinds of relation mappings:

| Mapping kind | Meaning |
|---|---|
| `RELATIONS` | Foreign-id columns translated into the downstream `<column>UniversalIdentifier` form |
| `ORDERING` | Stable field-order rules applied after translation so deterministic baselines survive re-runs |

For each foreign column declared in `RELATIONS`, the capture looks up the referenced row’s universal identifier in a map of ids to `(table, uid)` pairs. If the referenced id cannot be resolved, capture fails early with an explicit missing-relation error.

```python
raise SystemExit(
    "missing universal identifier for %s.%s" % (table, column)
)
```

### Nested Identifier Remapping

After primary columns are translated, any remaining UUID strings inside `jsonb` or `text` payload columns are scanned by `remap_nested`. Every matched UUID is checked against the scoped `nested_identifier_maps`, which also distinguishes scoped core tables from non-scoped ones:

| Scope condition | Source used for mapping |
|---|---|
| Table has `workspaceId` | Only rows for the capture workspace |
| Table lacks `workspaceId` | Full `core.<table>` |

Each replacement emits a marker in the form `@@nudge:<table>:<canonical_uid>@@`. The original uuid string is added to `referenceIdentifiers`, and the replacement path plus table pair is counted. If a uuid does not match a known referenced row, it stays unchanged—therefore no unknown downstream uuid can sneak into the catalogue unnoticed.

```mermaid
sequenceDiagram
    participant Capture as "capture-standard-application-content.py"
    participant RefDB as "Upstream Reference Database"
    participant Maps as "Identifier Maps"
    participant Tally as "Nested Identifier Tally"

    Capture->>RefDB: Find standard application by universalIdentifier
    Capture->>RefDB: Query selected tables for applicationId
    Capture->>RefDB: Build scoped vs global id-to-universal maps
    Capture->>Maps: Record each foreign id lookup
    Capture->>RefDB: Read objectMetadata, view, pageLayout, pageLayoutTab
    Capture->>Tally: Start count, marker, and replaced sets
    Capture->>Capture: Translate Id columns to UniversalIdentifier
    Capture->>Tally: Replace UUID strings with @@nudge markers
    Capture->>Capture: Sort tables by stable order keys
    Capture-->>Output: Write baseline JSON with nestedIdentifiers
```

**Diagram sources**
- [capture-standard-application-content.py:10-82](file://rust/tools/capture-standard-application-content.py#L10-L82)
- [capture-standard-application-content.py:214-334](file://rust/tools/capture-standard-application-content.py#L214-L334)
- [capture-standard-application-content.py:336-472](file://rust/tools/capture-standard-application-content.py#L336-L472)

### Output Structure

The final payload written by the capture tool contains:

- `standardApplicationUniversalIdentifier`
- `nestedIdentifiers` with `counts`, `markers`, and `referenceIdentifiers`
- `tables` mapping each metadata name to its translated, reordered rows
- `workspaceId`, retained by the tool but filtered out by the generator

This JSON is the input passed to the Rust code generator.

**Section sources**
- [capture-standard-application-content.py:10-82](file://rust/tools/capture-standard-application-content.py#L10-L82)
- [capture-standard-application-content.py:114-171](file://rust/tools/capture-standard-application-content.py#L114-L171)
- [capture-standard-application-content.py:200-290](file://rust/tools/capture-standard-application-content.py#L200-L290)
- [capture-standard-application-content.py:292-472](file://rust/tools/capture-standard-application-content.py#L292-L472)

## Generation and Validation Pipeline

### Input Contract

`generate-standard-application-content.py` reads:

- `baseline/standard-application-content-2.61.0.json`
- `baseline/core-2.61.0.sql`, used to determine each column’s declared SQL type
- It writes `crates/server/src/standard_application/definitions.rs`

Its validation is strict:

1. Missing tables raise an error.
2. Extra unlisted tables raise an error.
3. Empty tables fail generation.
4. Column types must resolve from the pinned core schema.
5. Every column classified as either a reference or a value must correspond to a real column in `core.<table>`.
6. Null values reaching the generator are rejected because null handling was modeled differently upstream.

### Reference Classification

Reference targets are inferred through `REFERENCE_TARGETS` and optional prefix overrides. A column ending in `UniversalIdentifier` is treated as a reference if the corresponding `<prefix>Id` column exists in the parsed schema; otherwise classification raises an error. This prevents silently treating unexpected schema changes as plain text or JSON.

```mermaid
flowchart TD
    Start["Baseline Table Row"] --> Scan["Scan Present Columns"]
    Scan --> Classify{"Column is UniversalIdentifier?"}
    Classify -->|Yes| Skip["Skip - identifies the row"]
    Classify -->|No| CheckSuffix{"Ends with UniversalIdentifier?"}
    CheckSuffix -->|No| Value["Classify as scalar or structured value"]
    CheckSuffix -->|Yes| ResolveTarget["Resolve target from reference_metadata()"]
    ResolveTarget --> HasId{"<prefix>Id column exists?"}
    HasId -->|Yes| Reference["Classify as reference"]
    HasId -->|No| Fallback{"Declared column?"}
    Fallback -->|Yes| TextOrJson["Use declared scalar/type form"]
    Fallback -->|No| Error["Schema mismatch"]
```

**Diagram sources**
- [generate-standard-application-content.py:26-82](file://rust/tools/generate-standard-application-content.py#L26-L82)
- [generate-standard-application-content.py:145-164](file://rust/tools/generate-standard-application-content.py#L145-L164)

### Deferred References

References pointing to tables later in `TABLE_ORDER` become deferred. For example, `navigationMenuItem.parent` is overridden to resolve against `navigationMenuItem`, and some page-layout references may point to a tab table indexed after layouts. The generator produces both rows and deferred reference descriptions:

```rust
pub struct StandardApplicationDeferredReference {
    pub row_universal_identifier: &'static str,
    pub name: &'static str,
    pub target_metadata_name: &'static str,
    pub target_universal_identifier: &'static str,
}
```

Within a single table, self-references are detected through a cycle guard; if an identifier depends on another identifier that forms a cycle, generation aborts.

### Marker Parity

The generator computes all occurrences of the marker pattern inside the emitted Rust code and compares them to the captured `nestedIdentifiers.markers`:

- No extra markers may appear.
- No declared marker may be missing.
- The total captured count must equal the number of markers found.
- No raw reference workspace identifiers may remain in the definitions.
- The number of raw reference uuids must exactly match the marker count.

If these checks pass, the generator emits `NESTED_REFERENCE_TABLES`, listing the table names present among the markers. At runtime, this constant limits the parser to known nested reference families.

```mermaid
flowchart TD
    Emit["Emit Definitions.rs"] --> CountMarkers["Count Generated Markers"]
    Emit --> SerializeJSON["Serialize Baseline JSON"]
    CountMarkers --> CompareSet["Compare Marker Sets"]
    CompareSet --> SameCount{"Same Number?"}
    SameCount -->|No| Fail["Fail Generation"]
    SameCount -->|Yes| ValidateTypes["Validate Column Type Classification"]
    ValidateTypes --> Defer["Compute Deferred References"]
    Defer --> Finalize["Write File and Report Statistics"]
```

**Diagram sources**
- [generate-standard-application-content.py:383-508](file://rust/tools/generate-standard-application-content.py#L383-L508)

**Section sources**
- [generate-standard-application-content.py:1-40](file://rust/tools/generate-standard-application-content.py#L1-L40)
- [generate-standard-application-content.py:145-250](file://rust/tools/generate-standard-application-content.py#L145-L250)
- [generate-standard-application-content.py:250-380](file://rust/tools/generate-standard-application-content.py#L250-L380)
- [generate-standard-application-content.py:383-508](file://rust/tools/generate-standard-application-content.py#L383-L508)

## Rust Seed Implementation

### Entry Point and Ownership

`seed_standard_application_content(state, workspace_id)` owns the entire seeding transaction. It:

1. Parses the standard application identifier.
2. Locks the workspace row for update.
3. Locates the standard application row for that workspace.
4. Iterates over `STANDARD_APPLICATION_TABLES`, skipping `role`.
5. Generates one `INSERT ... ON CONFLICT DO NOTHING` statement per row.
6. Applies deferred foreign-link updates after main inserts.
7. Links the workspace-owned admin role to the standard application.
8. Increments the workspace metadata version.
9. Invalidates the workspace metadata cache whenever any change occurs.

### Typed Rows and Values

Each generated Rust row consists of a static universal identifier and a slice of static columns. Each column records:

- the SQL column name
- an empty cast or a `::type` suffix for types such as `jsonb`, `uuid[]`, `text[]`, or custom Postgres types
- a typed `StandardApplicationValue`

The value enum covers:

| Variant | Serialized form |
|---|---|
| `Text` | Literal PostgreSQL text string |
| `Uuid` | UUID literal |
| `Boolean` | Boolean bind |
| `Float` | Float bind |
| `Integer` | Integer bind |
| `Json` | Compact JSON string stored in `jsonb` |
| `TextList` | PostgreSQL `text[]` bind |
| `UuidList` | PostgreSQL `uuid[]` bind |
| `Reference` | Resolved target uuid at runtime |

Null fields are simply omitted from the generated column slice, so the base `id`, `universalIdentifier`, `workspaceId`, and `applicationId` columns are always provided explicitly.

### Row Resolution

Before inserting, the seeder builds workspace- and application-scoped row id caches keyed by `(metadata_name, universal_identifier)`. For soft-delete tables (`pageLayout`, `pageLayoutTab`, `pageLayoutWidget`, `view`, `viewField`, `viewFieldGroup`, `viewFilter`, `viewFilterGroup`, `viewGroup`), resolution requires the row to still be active:

```sql
AND "deletedAt" IS NULL
```

Non-soft-deleted tables do not impose the deleted-at filter during resolution.

```mermaid
flowchart TD
    Begin["Seed a Row"] --> Parse["Parse Row Universal Identifier"]
    Parse --> BindColumns["Bind Each Column"]
    BindColumns --> IsReference{"Is Reference?"}
    IsReference -->|Yes| ResolveTarget["Look Up Target Row By Universal Identifier"]
    ResolveTarget --> TargetFound{"Target Exists?"}
    TargetFound -->|No| MissingTarget["Plan::MissingTarget"]
    TargetFound -->|Yes| BindUUID["Bind Resolved Uuid"]
    IsReference -->|No| IsText{"Is Text or Json?"}
    IsText -->|Yes| ExpandMarkers["Expand Nested Marker Strings"]
    ExpandMarkers --> MarkerFound{"All Markers Resolved?"}
    MarkerFound -->|No| MissingTarget
    MarkerFound -->|Yes| BindText["Bind Expanded Text"]
    IsText -->|No| BindScalar["Bind Native Scalar Type"]
    MissingTarget --> Retry["Later Or Abort"]
    BindUUID --> Upsert["Insert On Conflict Do Nothing"]
    BindText --> Upsert
    BindScalar --> Upsert
```

**Diagram sources**
- [standard_application.rs:126-232](file://rust/crates/server/src/standard_application.rs#L126-L232)
- [standard_application.rs:234-315](file://rust/crates/server/src/standard_application.rs#L234-L315)

### Deferred Link Updates

Second-pass logic iterates over `deferred` references. Each deferred reference becomes an `UPDATE` that fills the specific `<prefix>Id` column only where the current row still needs it:

```sql
UPDATE core."<table>" SET "<column>" = $4 WHERE "id" = $1 AND "universalIdentifier" = $2 AND "applicationId" = $3
```

Only successfully updated rows increment the deferred count.

### Role Linking

After all main and deferred rows have been processed, the seeder selects the workspace-owned admin role using its constant universal identifier. The query prefers the row matching the standard application’s own id, falling back to other workspaces’ roles. If none is found, seeding fails with a descriptive error.

On success, it attempts an upsert-style assignment of both `defaultRoleId` and `requestedRoleId`, only updating when they differ. The outcome reports whether a change occurred, and a subsequent successful run leaves the role linkage untouched.

```mermaid
sequenceDiagram
    participant Client as "Caller"
    participant Seeder as "seed_standard_application_content"
    participant Tx as "Core Transaction"
    participant DB as "PostgreSQL"
    participant Cache as "Row ID Cache"

    Client->>Seeder: workspace_id
    Seeder->>Tx: BEGIN
    Seeder->>DB: Lock workspace
    Seeder->>DB: Find standard application by universalIdentifier
    Seeder->>Tx: Iterate STANDARD_APPLICATION_TABLES
    loop For each row
        Seeder->>Cache: Lookup nested references
        alt Reference or marker unresolved
            Seeder->>Cache: Record None
        else Normal row
            Seeder->>DB: INSERT ON CONFLICT DO NOTHING
            alt New row
                Note over Seeder: outcome.rows += 1
            else Existing row
                Seeder->>DB: Verify row owner and id
            end
        end
    end
    loop Deferred references
        Seeder->>DB: UPDATE missing foreign ids
        alt Updated
            Seeder->>Cache: Increment deferred
        end
    end
    Seeder->>DB: Select admin role universalIdentifier
    Seeder->>DB: Assign default/requested role
    Seeder->>Db: Update workspace metadataVersion if changed
    Tx->>Client: COMMIT
```

**Diagram sources**
- [standard_application.rs:317-621](file://rust/crates/server/src/standard_application.rs#L317-L621)

**Section sources**
- [standard_application.rs:12-105](file://rust/crates/server/src/standard_application.rs#L12-L105)
- [standard_application.rs:126-315](file://rust/crates/server/src/standard_application.rs#L126-L315)
- [standard_application.rs:317-488](file://rust/crates/server/src/standard_application.rs#L317-L488)
- [standard_application.rs:520-621](file://rust/crates/server/src/standard_application.rs#L520-L621)

## Workspace-Seeded Bootstrap

The standard application content seed is part of existing standard-object workspace lifecycle behavior. Workspace activation inserts the standard admin role row using the constant `STANDARD_ADMIN_ROLE_UNIVERSAL_IDENTIFIER`, and the seed expects that same row to exist before linking the application role.

This separation is important:

- `role` is included in the generated Rust catalogue data for completeness and identity tracking.
- The seed skips `role` in the main insertion loop.
- Seeding only links the existing role as the default/requested role of the standard application.
- If workspace activation had not created the admin role, the application seed fails rather than creating the role itself.

Integration is verified in tests that assert:

- Exactly one admin role row exists for the workspace.
- The standard application’s default role resolves to that admin role.
- Re-seeding finds every catalogue row as already present.
- A complete re-seed leaves `rows` and `deferred` at zero.
- A fully seeded metadata catalogue is recognized as complete.

**Section sources**
- [standard_application.rs:17-25](file://rust/crates/server/src/standard_application.rs#L17-L25)
- [standard_application.rs:520-621](file://rust/crates/server/src/standard_application.rs#L520-L621)
- [standard_objects.rs:1510-1530](file://rust/crates/server/src/standard_objects.rs#L1510-L1530)

## Parity Gate

The pipeline provides multiple independent parity guarantees:

| Stage | What is verified |
|---|---|
| Capture | All referenced foreign ids map to rows in the upstream reference database; unknown uuids in payloads are kept unchanged rather than silently accepted |
| Nested identifier tally | Every replaced uuid has a corresponding marker and a unique captured reference identifier |
| Generation | Baseline tables match the declared order; no unknown tables enter the definition |
| Schema validation | Every baseline column corresponds to a declared column in `core-2.61.0.sql` |
| Definition check | Every nested marker counted by capture appears exactly once in the generated Rust code |
| No leakage | Raw reference workspace identifiers do not appear in generated code |
| Runtime seeding | Upserts use `ON CONFLICT DO NOTHING`; second-pass deferrals fix late-resolved links; missing targets abort seeding |
| Re-seed stability | Existing rows are recognized and inserted again only as conflicts |

The parity gate is strongest around nested identifiers: capturing and generating are mutually dependent steps. If either step changes how markers are produced, generation will fail until the baseline or the generator is aligned.

**Section sources**
- [capture-standard-application-content.py:114-214](file://rust/tools/capture-standard-application-content.py#L114-L214)
- [generate-standard-application-content.py:260-508](file://rust/tools/generate-standard-application-content.py#L260-L508)
- [standard_application.rs:234-315](file://rust/crates/server/src/standard_application.rs#L234-L315)

## Error Handling

### Unresolved References

When a normal reference or a nested marker cannot be resolved, the row does not succeed. The plan switches to `RowPlan::MissingTarget`, carrying the failing target table, its universal identifier, and the column needing the link. The seeder:

1. Skips the row.
2. Records the error only once per skipped row.
3. Caches the missing target as `None`.
4. Continues processing other rows.

After the first and second passes, any accumulated missing-row list aborts the entire transaction with a descriptive error message. Partial catalogue content is therefore not allowed to persist.

```mermaid
flowchart TD
    Resolve["Resolve Reference or Marker"] --> Found{"Resolved?"}
    Found -->|Yes| Proceed["Bind Value and Insert"]
    Found -->|No| MarkMissing["Queue Missing Target"]
    MarkMissing --> SkipRow["Skip Current Row"]
    SkipRow --> Next["Process Remaining Rows"]
    Next --> PassComplete{"First or Second Pass Complete?"}
    PassComplete -->|No| Continue["Continue Seeding"]
    PassComplete -->|Yes| Abort["Abort With Missing Row Errors"]
```

**Diagram sources**
- [standard_application.rs:234-315](file://rust/crates/server/src/standard_application.rs#L234-L315)
- [standard_application.rs:488-521](file://rust/crates/server/src/standard_application.rs#L488-L521)

### Other Failure Paths

| Condition | Result |
|---|---|
| Workspace row not found or deleted | Seeding aborts |
| Standard application row absent | Seeding aborts |
| Admin role absent for the workspace | Seeding aborts |
| Nested marker never closed or invalid | Seeding aborts with a clear diagnostic |
| Unknown nested reference table | Seeding aborts during marker parsing |
| Baseline missing or extra tables | Generation aborts |
| Reference target missing in relational mapping | Capture aborts immediately |
| Duplicate claim on a raw reference uuid in mapping | Capture aborts |

### Soft-Delete Awareness

Soft-deleted rows in the view/layout hierarchy block resolution. A soft-deleted view, for instance, cannot serve as the parent for a view field or widget until restored or recreated, and downstream catalogue rows referencing it are skipped and recorded as unresolved.

**Section sources**
- [standard_application.rs:61-105](file://rust/crates/server/src/standard_application.rs#L61-L105)
- [standard_application.rs:234-315](file://rust/crates/server/src/standard_application.rs#L234-L315)
- [standard_application.rs:488-571](file://rust/crates/server/src/standard_application.rs#L488-L571)

## Newly Captured Families

The new families identified by the requirement analysis are `viewGroup` and `viewFilter`. Both belong to the view family and join against `core.view` via their `viewId` columns.

| Family | Joined row | Joined column | Purpose |
|---|---|---|---|
| `viewFieldGroup` | `view` | `viewFieldGroup.viewId` | Section headers organizing fields in a view editor |
| `viewField` | `view` | `viewField.viewId` | Fields presented in views |
| `viewFilterGroup` | `view` | `viewFilterGroup.viewId` | Group containers for view filters |
| `viewFilter` | `view`, `fieldMetadata` | `viewFilter.viewId`, `viewFilter.fieldMetadataId` | Built-in predicates bound to particular views and fields |
| `viewGroup` | `view` | `viewGroup.viewId` | High-level grouping metadata for views |
| `viewFieldGroup.groupByFieldMetadataId` | `fieldMetadata` | Group-by association | Controls groupable display of fields |
| `viewFilter.relationTargetFieldMetadataId` | `fieldMetadata` | Target of relationship-based filter clauses | Describes the related field evaluated by complex filters |

The relational mapping makes `viewId` translate to `viewUniversalIdentifier`, while child field references such as `kanbanAggregateOperationFieldMetadataId`, `mainGroupByFieldMetadataId`, and calendar-related field columns translate to field metadata universal identifiers. Filter payloads and composite expressions use nested markers when they embed references.

```mermaid
graph TB
    View["core.view"] --> VFG["core.viewFieldGroup"]
    View --> VF["core.viewField"]
    View --> VGr["core.viewGroup"]
    View --> VFilt["core.viewFilter"]
    View --> VFilGr["core.viewFilterGroup"]
    Field["core.fieldMetadata"] --> VF
    Field --> VFilt
    VF --> VFG
    VF --> VGr
    VF --> VFilt
    VFilGr --> VFilt
```

**Diagram sources**
- [capture-standard-application-content.py:28-56](file://rust/tools/capture-standard-application-content.py#L28-L56)
- [capture-standard-application-content.py:288-352](file://rust/tools/capture-standard-application-content.py#L288-L352)

**Section sources**
- [capture-standard-application-content.py:28-82](file://rust/tools/capture-standard-application-content.py#L28-L82)
- [capture-standard-application-content.py:336-390](file://rust/tools/capture-standard-application-content.py#L336-L390)

## Performance Characteristics

The seed is designed to be idempotent and safe for repeated workspace bootstrap runs:

- Each row uses `INSERT ... ON CONFLICT DO NOTHING`.
- Existing rows are detected by universal identifier + workspace/application scope.
- The cached row id avoids repeated lookups for the same target during nested reference expansion.
- Deferred references are collected and applied in a single second pass.
- The workspace metadata version is incremented only if actual work was done.
- The metadata cache is invalidated only when rows, deferred links, or role linkage change.

The dominant costs are database round trips proportional to catalogue rows plus nested markers. Because markers are rewritten into expanded identifiers before SQL binding, large expression or label payloads can cause nested reference scans over the cached identifier maps, but those maps remain bounded by the upstream fixture size.

**Section sources**
- [standard_application.rs:199-315](file://rust/crates/server/src/standard_application.rs#L199-L315)
- [standard_application.rs:488-621](file://rust/crates/server/src/standard_application.rs#L488-L621)

## Troubleshooting Guide

| Symptom | Likely Cause | Recommended Action |
|---|---|---|
| Generation fails with “baseline is missing tables” or “unhandled tables” | The baseline JSON no longer matches the generator’s `TABLE_ORDER` | Re-run the Twenty 2.61.0 capture to regenerate the baseline and review `TABLE_ORDER` |
| Generation fails with “core.X is not part of the captured schema” | The generated baseline includes a table absent from `core-2.61.0.sql` | Refresh the pinned core SQL and re-run generation |
| Generation fails with “reference cycle” | A table’s self-reference ordering cannot be satisfied | Adjust capture/generator dependency ordering or redesign self-references |
| Generation fails with “nested identifiers captured but absent from the definitions” | Capture emitted markers the generator did not reproduce | Inspect how nested marker patterns are serialized in Rust string literals |
| Seeding fails with “the standard application catalogue cannot resolve X rows” | A required foreign row or nested marker is missing | Restore or recreate the referenced standard-object row at the correct workspace/application scope |
| Seeding fails because the admin role is absent | Workspace activation did not create the admin role | Re-run workspace initialization before invoking catalogue seeding |
| Capture fails with “missing universal identifier” | A referenced foreign id does not exist in the upstream reference installation | Ensure the upstream fixtures include the target row or add it to the reference installation |
| Capture fails with a duplicate claim on a reference identifier | The same uuid belongs to different core tables | Inspect the upstream reference database for duplicate identities |

A useful diagnostic order is:

1. Verify the upstream reference database contains the standard application row for the requested workspace.
2. Confirm all relational ids in capture mappings exist.
3. Run capture and inspect the generated marker and reference lists.
4. Run generation to ensure the baseline compiles into Rust constants.
5. Run the seed in isolation after workspace activation to isolate missing role issues.
6. Inspect the `missing` error message, which shows up to ten failed rows and counts additional ones.

**Section sources**
- [generate-standard-application-content.py:383-508](file://rust/tools/generate-standard-application-content.py#L383-L508)
- [standard_application.rs:488-621](file://rust/crates/server/src/standard_application.rs#L488-L621)
- [standard_application.rs:740-870](file://rust/crates/server/src/standard_application.rs#L740-L870)

## Conclusion

The standard application content catalogue is a tightly controlled bridge between upstream Twenty 2.61.0 and Nudge’s workspace seeder. Its design separates concerns cleanly:

- The capture tool extracts workspace-scoped Twenty fixture data from a read-only reference database.
- The generator translates that snapshot into strongly typed Rust constants validated against a pinned core schema.
- The Rust seed applies the catalogue safely, idempotently, and with awareness of soft deletes and nested identifiers.
- The admin role is excluded from catalogue insertion and wired as a workspace-owned bootstrap prerequisite.
- The nested identifier parity gate ensures that every uuid substituted during capture remains represented in the generated code, rejecting partial or drifted snapshots before they can reach production seeding.

This architecture makes the catalogue reproducible, auditable, and resilient to upstream schema or fixture drift.