# Import & Export

<cite>
**Referenced Files in This Document**
- [README.md](file://README.md)
- [FEATURE-PARITY.md](file://rust/FEATURE-PARITY.md)
- [dump-normalize.py](file://rust/tools/dump-normalize.py)
- [validation/mod.rs](file://rust/crates/server/src/validation/mod.rs)
- [validation/record.rs](file://rust/crates/server/src/validation/record.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [flat.rs](file://rust/crates/server/src/metadata/flat.rs)
- [builders/field.rs](file://rust/crates/server/src/metadata/builders/field.rs)
- [api/service.rs](file://rust/crates/server/src/metadata/api/service.rs)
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
10. [Appendices](#appendices)

## Introduction
This document explains Nudge’s current import and export model, focusing on data import transformations, duplicate detection, conflict resolution, normalization, batching, transactional guarantees, and relationship with the metadata system. The public feature roadmap states that CSV spreadsheet import/export is planned for Wave 6 and has a corresponding “todo” status. Consequently, this guide describes:

- What already exists and how it supports structured ingestion and export via the existing record APIs.
- How duplication and merge/conflict behavior works today.
- How to design CSV import, transformation, validation, and export implementations against the codebase without fabricating UI-specific endpoints.
- How workspace snapshots and SQL baseline normalization can be used for backup and migration tooling.

A separate but adjacent capability documented here is the public **Activity Tracking / Analytics** endpoint exposed through the same metadata API surface. Unlike CSV ingestion, analytics tracking uses typed inputs and enforces required field guards before any storage interaction. That guard is verified separately from the broader import/export pipeline because its inputs never reach a persistence layer under normal success paths.

**Section sources**
- [README.md:116-170](file://README.md#L116-L170)
- [FEATURE-PARITY.md:128-180](file://rust/FEATURE-PARITY.md#L128-L180)
- [handlers.rs:1332-1362](file://rust/crates/server/src/metadata/api/handlers.rs#L1332-L1362)
- [handlers.rs:1816-1834](file://rust/crates/server/src/metadata/api/handlers.rs#L1816-L1834)

## Project Structure
Nudge is a Rust server backed by PostgreSQL. Data modeling is dynamic through a metadata engine that generates or adapts database schema objects per workspace. Record queries and mutations pass through a runner layer that enforces permissions, visibility, batching limits, and business rules. Data tooling currently includes utilities for normalizing and comparing SQL dumps rather than built-in CSV import/export entry points.

```mermaid
graph TB
  Client["External importer or exporter"]
  API["GraphQL / REST record API surface"]
  Runner["Query mutation runner"]
  Metadata["Metadata engine<br/>object schema and fields"]
  Permission["Permissions and visibility"]
  DB["PostgreSQL"]

  Client --> API
  API --> Runner
  Runner --> Metadata
  Runner --> Permission
  Runner --> DB
```

**Diagram sources**
- [README.md:122-170](file://README.md#L122-L170)

**Section sources**
- [README.md:116-170](file://README.md#L116-L170)

## Core Components
The import/export workflow should be implemented around these subsystems:

| Component | Responsibility | Relevance |
|---|---|---|
| Record query/runner pipeline | Finds records, evaluates filters, orders, paginates, applies field selection, and enforces visibility. | CSV export uses find-many-style queries and selects only allowed fields. |
| Mutation pipeline | Applies create/update/soft-delete mutations inside transactions and recomputes access groups when required. | Bulk CSV import maps rows to mutation inputs. |
| Validation layer | Validates scalar values, composites, record-level constraints, and custom metadata rules. | Field mapping and type conversion must pass here before persisting. |
| Duplicate detection | Builds match criteria from object metadata and returns potential duplicates with pagination. | Ingestion should pre-screen candidate datasets and avoid uncontrolled duplicates. |
| Merge/conflict resolution | Merges multiple records around a priority record while re-parenting relations and updating access groups. | Defines conflict semantics for import deduplication strategies. |
| Metadata system | Holds object definitions, field types, indexes, duplicate criteria, and relation shapes. | All imports/exports are schema-aware; exports reflect live object evolution. |
| Public metadata roots | Exposes lightweight operations directly on the metadata API surface. | Includes `trackAnalytics`, whose inputs are validated at API boundary level. |
| Tooling | SQL dump comparison and normalization helpers. | Useful for snapshot baselining and migration diffs, not direct CSV tools. |

**Section sources**
- [handlers.rs:1332-1362](file://rust/crates/server/src/metadata/api/handlers.rs#L1332-L1362)
- [handlers.rs:1816-1834](file://rust/crates/server/src/metadata/api/handlers.rs#L1816-L1834)

## Architecture Overview
A safe import/export implementation should treat CSV as an input serialization format and use the same runners used by the main UI and external clients. Public metadata root operations are distinct because they are intended as thin guarded requests rather than persistent bulk workflows.

```mermaid
sequenceDiagram
  participant User as "Data operator"
  participant Service as "Import service"
  participant Parser as "CSV parser"
  participant Mapper as "Field mapper & converter"
  participant Validator as "Validation pipeline"
  participant Mutator as "Mutation runner"
  participant QueryRunner as "Duplicate checker / finder"
  participant Meta as "Metadata engine"
  participant DB as "Database"

  User->>Service: "Upload CSV"
  Service->>Parser: "Stream CSV rows"
  Parser-->>Service: "Structured records"
  Service->>Mapper: "Map fields and convert types"
  Mapper-->>Validator: "Normalized payload"
  Validator-->>Service: "Validated + errors"
  Service->>QueryRunner: "Optional duplicate check"
  QueryRunner->>Meta: "Read duplicate criteria"
  QueryRunner-->>Service: "Candidate matches"
  Service->>Mutator: "Batched create/update/delete"
  Mutator->>DB: "Transactional write"
  Mutator-->>Service: "Summary results"
  Service-->>User: "Progress + summary report"
```

Key design properties:

- Do not bypass validation; all field values must flow through the validation pipeline before persistence.
- Use batched mutations instead of one request per row for large imports.
- Resolve duplicates according to object metadata before writing.
- Preserve permission boundaries by running through authenticated mutation/query layers.
- Respect live schema changes because the metadata engine reflects current objects and fields.
- Treat public metadata root calls such as analytics tracking as shallow input-guarded operations; they do not automatically imply a stored event log unless an explicit persistence path is implemented.

## Detailed Component Analysis

### CSV Parsing and Transformation Workflow
Since CSV import/export is flagged in the parity tracker as pending, its production endpoint is not yet part of the current source tree shown above. However, any future CSV implementation should follow these principles:

1. **Parsing strategy**  
   - Parse line-by-line to bound memory usage.
   - Detect headers first, map them to object field names or internal identifiers.
   - Reject malformed rows early so downstream validation is cheaper.

2. **Field mapping**  
   - Support header-based mapping for human-readable columns.
   - Support name-to-field mapping using the metadata system’s field identity and alias information when present.
   - Preserve unknown columns in an error map but do not insert them unless explicitly allowed by a user-provided mapping definition.

3. **Type conversion**  
   - Convert CSV strings into typed values according to each field’s metadata shape.
   - Normalize whitespace, dates, times, currencies, and numbers consistently.
   - For composite fields such as full name, email, phone, link, address, or currency, split and validate subcomponents.

4. **Transformation stage**  
   - Enrich normalized rows with workspace, actor, and timestamp context if mutation requires it.
   - Defer expensive computations until after early validation failures are rejected.

```mermaid
flowchart TD
  Start(["Receive CSV"]) --> Header["Detect and normalize header row"]
  Header --> Stream["Stream rows incrementally"]
  Stream --> MapRow["Map header to metadata field identity"]
  MapRow --> Convert["Convert to target data types"]
  Convert --> Validate["Run field and record validation"]
  Validate --> Valid{"Valid?"}
  Valid -->|No| Errors["Collect row-level error"]
  Valid -->|Yes| Duplicates["Optional duplicate screening"]
  Duplicates --> Conflict{"Conflict acceptable?"}
  Conflict -->|No| KeepAsError["Record as conflict"]
  Conflict -->|Yes| Batch["Add to mutation batch"]
  Batch --> Commit["Execute transactional batch"]
  Error["Collect row-level error"] --> Report["Report to client"]
  Commit --> Report
  Report --> End(["Finish and summarize"])
```

**Section sources**
- [FEATURE-PARITY.md:128-180](file://rust/FEATURE-PARITY.md#L128-L180)

### Activity Tracking and Analytics Input Guards
The `trackAnalytics` operation is registered as a public metadata root field and takes a single `type` argument that determines which secondary payload is required:

| Analytics `type` | Required payload | Behavior when missing or blank |
|---|---|---|
| `PAGEVIEW` | `name` | Returns `GraphQlError::user_input("Invalid analytics input")` with sub-code `INVALID_TYPE`. |
| `TRACK` | `event` | Returns `GraphQlError::user_input("Invalid analytics input")` with sub-code `INVALID_TYPE`. |
| Any other value | — | No payload is selected, so the same `INVALID_TYPE` guard triggers. |

The guard runs immediately after the `type` branch chooses a payload. It treats empty and absent strings identically: the call fails before reaching storage. A successful call returns an analytics response shape indicating success.

Important implications for import/export automation:

- Do not assume that sending `PAGEVIEW` without a name silently logs an anonymous page view; the request is rejected.
- Do not assume `TRACK` without an event name writes anything; it returns an `INVALID_TYPE` user-input error.
- Clients should interpret `INVALID_TYPE` from this endpoint as malformed activity-tracking input rather than as a database or permission error.
- Current validation does not enforce additional value restrictions on `name` or `event`; blanks alone cause rejection, while non-blank content passes the guard.

```mermaid
flowchart TD
  Request["trackAnalytics(type, optional payload)"] --> ReadType["Read type argument"]
  ReadType --> Branch{"type equals<br/>PAGEVIEW or TRACK?"}
  Branch -->|PAGEVIEW| GetName["Read name argument"]
  Branch -->|TRACK| GetEvent["Read event argument"]
  Branch -->|Other| EmptyPayload["Leave payload None"]
  GetName --> Check{"Payload non-empty?"}
  GetEvent --> Check
  EmptyPayload --> Check
  Check -->|No| Invalid["Return INVALID_TYPE<br/>\"Invalid analytics input\""]
  Check -->|Yes| Success["Return Analytics { success }"]
```

**Section sources**
- [handlers.rs:1332-1362](file://rust/crates/server/src/metadata/api/handlers.rs#L1332-L1362)
- [handlers.rs:1816-1834](file://rust/crates/server/src/metadata/api/handlers.rs#L1816-L1834)

### Field Mapping Strategies
Field mapping should be driven by the metadata model rather than ad hoc string matching.

| Strategy | When to use | Behavior |
|---|---|---|
| Exact name mapping | Clean exported data | Maps canonical field names directly. |
| Alias mapping | External systems use different labels | Resolves user-defined aliases to stable field identifiers. |
| Positional mapping | Unstructured spreadsheets | Tolerates inconsistent order by requiring explicit column index mappings. |
| Composite subfield mapping | Importing structured addresses, emails, phones, etc. | Flattens composite metadata into separate input columns with per-subfield validation. |
| Relation reference mapping | Linking to other objects | Uses unique keys or IDs, validated through relation metadata. |

Field identities come from the object model and its flattened shape, including computed composite column names and relation join columns.

**Section sources**
- [flat.rs:1-L200](file://rust/crates/server/src/metadata/flat.rs#L1-L200)
- [builders/field.rs:1-L200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)

### Data Type Conversion and Validation Rules
Conversion happens before persistence and should return precise, row-scoped errors:

- Scalar types are validated through the scalar validation layer.
- Composite fields are validated both structurally and element-wise.
- Record-level constraints, uniqueness, and custom validation rules run after per-field validation.
- Invalid rows must not abort an entire bulk load unless the caller requests strict mode.

```mermaid
flowchart TD
  Value["Raw CSV value"] --> Schema["Look up metadata field shape"]
  Schema --> Cast["Coerce and normalize"]
  Cast --> FieldOK{"Field valid?"}
  FieldOK -->|No| FieldErr["Return field error"]
  FieldOK -->|Yes| Record["Assemble normalized record"]
  Record --> Rules["Apply record-level validation rules"]
  Rules --> RecordOK{"Record valid?"}
  RecordOK -->|No| RecordErr["Return record error"]
  RecordOK -->|Yes| Persist["Submit to mutation runner"]
```

**Section sources**
- [validation/mod.rs:1-L150](file://rust/crates/server/src/validation/mod.rs#L1-L150)
- [validation/record.rs:1-L200](file://rust/crates/server/src/validation/record.rs#L1-L200)

### Duplicate Detection During Imports
Deduplication can be designed around the object’s declared duplicate criteria. If no criteria exist, a CSV importer should either require an explicit key column or allow duplicates depending on configuration.

The duplicate detection implementation:

- Reads duplicate criteria from the object model.
- Builds field selectors based on readable column shapes.
- Queries related records asynchronously and returns match candidates with cursors for pagination.
- Respects field visibility during filtering.

```mermaid
classDiagram
  class DuplicateChecker {
    +findDuplicates(objectName, ids, data)
    +buildCriteria(objectModel, schema)
    +evaluateFilter(record, criteria)
  }

  class ObjectModel {
    +duplicate_criteria
    +shape
  }

  class FieldShape {
    +field_name
    +field_metadata_id
  }

  class RunnerSchema {
    +object(name)
    +is_field_unreadable(id, fieldId)
  }

  DuplicateChecker --> ObjectModel : "reads duplicate criteria"
  DuplicateChecker --> FieldShape : "selects matching columns"
  DuplicateChecker --> RunnerSchema : "resolves field readability"
```

**Section sources**
- [duplicates.rs:1-L200](file://rust/crates/server/src/query/runner/duplicates.rs#L1-L200)

### Conflict Resolution Strategies
For CSV imports that may update existing records, conflict resolution should be explicit. Existing merge logic demonstrates the preferred approach:

- Select a single priority record whose fields win over conflicting records.
- Optionally dry-run before changing data.
- Repoint related records to the priority identifier.
- Perform soft deletes of merged-away records.
- Recompute access groups when required.
- Run everything in a database transaction.

```mermaid
sequenceDiagram
  participant Caller as "Importer"
  participant Merge as "Merge runner"
  participant Txn as "Transaction"
  participant Rel as "Relations updater"
  participant Perm as "Access group recomputation"

  Caller->>Merge: "Provide IDs and conflict priority"
  Merge->>Merge: "Fetch records with permission checks"
  Merge->>Txn: "Begin transaction"
  Merge->>Rel: "Repoint relations"
  Merge->>Txn: "Soft delete non-priority records"
  Merge->>Txn: "Update priority record"
  Merge->>Perm: "Recompute affected access groups"
  Perm-->>Txn: "Success"
  Txn-->>Merge: "Commit"
  Merge-->>Caller: "Resolved record"
```

**Section sources**
- [merge.rs:1-L250](file://rust/crates/server/src/query/runner/merge.rs#L1-L250)

### Batch Processing and Transactional Integrity
Bulk import operations should use mutation batching rather than one HTTP call per row.

Guidelines derived from the mutation runner:

- Group rows into bounded batches sized for network latency and database throughput.
- Start a transaction around each logical import job so partial failures can be rolled back.
- Separate import phases: parse/validate in memory, then mutate within a transaction.
- Handle permission-bound mutations by using the mutation runner; it validates whether the actor can create, update, or delete the requested records.
- Propagate domain errors as structured responses rather than raw database exceptions.

```mermaid
flowchart TD
  Init["Start import job"] --> Parse["Parse and validate batch"]
  Parse --> Queue["Queue mutation batches"]
  Queue --> Begin["Open transaction"]
  Begin --> Apply["Apply mutations in sequence"]
  Apply --> Success{"All succeeded?"}
  Success -->|Yes| Commit["Commit transaction"]
  Success -->|No| Rollback["Rollback transaction"]
  Commit --> Summary["Emit progress and counts"]
  Rollback --> Summary
  Summary --> Done(["End job"])
```

**Section sources**
- [mutation.rs (import):1-L250](file://rust/crates/server/src/query/runner/mutation.rs#L1-L250)

### Relationship Between Import/Export and the Metadata System
The metadata system is the single source of truth for runtime schema, field types, indices, relation shapes, and duplicate criteria.

Impact on imports:

- Row normalization depends on live field definitions.
- Composite fields and computed columns have special names and validation rules.
- Relation imports require foreign-key-safe references validated by the relation metadata.
- Dynamic schema changes during migrations may affect long-running jobs unless versioning is enforced.

Impact on exports:

- Export projections select fields from the current object model.
- Relations and nested selections are governed by relation metadata.
- Field ordering and labeling may evolve without breaking callers who rely on stable identifiers.

```mermaid
graph LR
  Meta["Metadata schema<br/>objects, fields, relations,<br/>duplicate criteria"] --> Importer["CSV importer"]
  Meta --> Exporter["Structured exporter"]
  Meta --> Runner["Query and mutation runners"]
  Importer --> Runner
  Exporter --> Runner
```

**Section sources**
- [flat.rs:1-L200](file://rust/crates/server/src/metadata/flat.rs#L1-L200)
- [builders/field.rs:1-L200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)
- [api/service.rs:1-L200](file://rust/crates/server/src/metadata/api/service.rs#L1-L200)

### Export Functionality and Data Visibility
Existing export-related primitives should be implemented atop the record query path:

- Use filtered find operations to enforce data visibility at query time.
- Restrict output to readable fields.
- Serialize only selected columns and relations.
- Apply pagination cursor logic to support large result sets.
- Respect workspace isolation and channel or access-group restrictions.

```mermaid
sequenceDiagram
  participant Operator as "Exporter"
  participant Query as "find_many-style query"
  participant Access as "Permission filter"
  participant Schema as "Object field metadata"
  participant Serializer as "Export serializer"

  Operator->>Query: "Request dataset with filters and projections"
  Query->>Access: "Apply visibility and role rules"
  Access-->>Query: "Visible subset"
  Query->>Schema: "Resolve readable fields"
  Query-->>Serializer: "Filtered record pages"
  Serializer-->>Operator: "Structured export stream"
```

**Section sources**
- [find_many.rs:1-L300](file://rust/crates/server/src/query/runner/find_many.rs#L1-L300)

### Data Normalization Processes
Normalization means making imported data safe and consistent before persistence:

- Trim and normalize text.
- Standardize date, time, timezone, and numeric formats.
- Expand composites such as full name, address, email, phone, link, and currency.
- Canonicalize enums, boolean representations, and null semantics.
- Remove or escape characters unsafe for storage depending on field type.

These steps fit naturally before calling the record validator and mutation pipeline.

**Section sources**
- [validation/record.rs:1-L200](file://rust/crates/server/src/validation/record.rs#L1-L200)
- [validation/composites.rs:1-L200](file://rust/crates/server/src/validation/composites.rs#L1-L200)
- [validation/scalars.rs:1-L200](file://rust/crates/server/src/validation/scalars.rs#L1-L200)

### Backup Strategies, Database Snapshots, and Recovery
Nudge is designed so workspaces live in isolated Postgres schemas with shared core metadata. For backup and recovery:

- Use standard Postgres dump mechanisms scoped to workspace schemas where appropriate.
- Compare baseline SQL and dumped schema state using the provided normalization utility.
- Treat the baseline verification process as evidence that generated migrations still match expected structure.
- Keep a frozen baseline snapshot per release to diff incoming dumps safely.
- Avoid restoring arbitrary application-state dumps into mismatched server versions.

The `dump-normalize.py` utility removes schema-specific differences, normalizes names, ignores irrelevant statements, optionally sorts table columns, and reports only-differences between two SQL snapshots. It is useful for comparing releases and verifying integrity, not for importing CSV data.

```mermaid
flowchart TD
  Baseline["Baseline SQL + schema name"] --> Normalize["Split statements<br/>filter noise<br/>normalize names"]
  Dump["Dumped SQL + schema name"] --> Normalize
  Normalize --> Sort{"Sort columns?"}
  Sort -->|Yes| Order["Sort CREATE TABLE column lists"]
  Sort -->|No| Set["Build fact set"]
  Order --> Set
  Set --> Diff["Compare sets"]
  Diff --> Output["Report only-baseline-only-dump differences"]
```

**Section sources**
- [dump-normalize.py:1-L76](file://rust/tools/dump-normalize.py#L1-L76)
- [README.md:116-170](file://README.md#L116-L170)

### Error Handling Patterns
Robust import/export tools should distinguish between three levels of failure:

| Level | Meaning | Suggested action |
|---|---|---|
| Row error | One invalid row | Skip or quarantine the row; continue processing other rows. |
| Batch error | A transactional unit failed | Abort that batch and optionally retry smaller chunks. |
| Job error | Configuration, permissions, or schema issues | Stop the whole job and surface actionable diagnostics. |

Errors should include:

- Stable error codes rather than transient messages.
- Field names or positions for row-level problems.
- Context about which object, view, or metadata definition triggered rejection.
- Guidance on remediation when available.

Analytics input guarding follows an analogous principle: invalid activity-tracking arguments are rejected at the API boundary as `INVALID_TYPE` user-input errors rather than being forwarded to deeper services. Import/export pipelines should use the same discipline—fail fast on malformed inputs and translate low-level database errors into structured domain errors for caller clarity.

**Section sources**
- [handlers.rs:1816-1834](file://rust/crates/server/src/metadata/api/handlers.rs#L1816-L1834)
- [merge.rs:1-L250](file://rust/crates/server/src/query/runner/merge.rs#L1-L250)

### Monitoring Import/Export Progress
A production-grade importer should emit incremental progress events:

- Total rows read.
- Rows parsed.
- Rows validated successfully.
- Rows skipped due to conflicts or validation errors.
- Rows committed per batch.
- Active and failed batch counts.
- Estimated completion time.
- Final summary and persistent audit log identifier.

Progress reporting can be exposed through server-sent events or long-running operation metadata stored in a background worker, polling for completion with the standard query and mutation layers.

### Example Design Notes Without Embedding Source Code
Because this repository does not expose the final CSV import/export endpoints, this appendix documents design examples rather than exact implementation contents:

#### Conceptual Data Transformation Script Outline
- Read headers and build a user-provided mapping table from CSV column names to metadata field identities.
- Initialize per-row error accumulator.
- For each row:
  - Parse tokens and trim blank cells.
  - Map to target fields.
  - Convert values to types using metadata-defined scalar and composite validators.
  - Run record-level rules.
  - If invalid, append row number, original row id, field path, and error code.
  - If valid and duplicates exist, apply configured conflict strategy: skip, update, or escalate.
  - Add to next mutation batch.
- Commit batches in durable units.
- Emit progress, totals, and error summary.

#### Monitoring Event Template Outline
- `{event_id, operation, status, started_at, total_rows, parsed_rows, validated_rows, skipped_rows, committed_rows, failed_batches, completed_at}`

**Section sources**
- [FEATURE-PARITY.md:128-180](file://rust/FEATURE-PARITY.md#L128-L180)

## Dependency Analysis

```mermaid
graph TB
  CSV["CSV importer"]
  Parser["Text/CSV parser"]
  Converter["Type converter"]
  Validator["Validation layer"]
  DupCheck["Duplicate detector"]
  Mutator["Mutation runner"]
  Finder["Find many / query runner"]
  Meta["Metadata engine"]
  Vis["Permissions + visibility"]
  Track["Public trackAnalytics guard"]
  DB["Database"]

  CSV --> Parser --> Converter --> Validator
  Validator --> Mutator
  CSV --> DupCheck
  DupCheck --> Finder
  Mutator --> Finder
  Mutator --> Vis
  Mutator --> DB
  Finder --> Meta
  Finder --> Vis
  Track --> Meta
```

Coupling characteristics:

- The metadata system is the central dependency for import/export correctness.
- The mutation runner owns persistence and transactional consistency.
- Duplicate detection depends on the query runner and schema readability checks.
- Permissions and visibility influence both export projections and import write operations.
- Public analytics tracking depends only on the immediate GraphQL argument read path; it does not depend on the mutation runner, so its input guard remains independent of import/export batch flows.

Potential risks:

- Circular coupling should be avoided between metadata builders and runner execution layers.
- Long-running imports need resilience against metadata changes; consider locking schema state to a migration revision for critical jobs.
- Permission reevaluation cost increases with large updates; leverage access group recomputation hooks defined in the merge and permission infrastructure.
- Analytics callers expecting silent logging will fail quickly with `INVALID_TYPE` if `PAGEVIEW.name` or `TRACK.event` is empty; automation must populate those fields explicitly.

**Section sources**
- [handlers.rs:1332-1362](file://rust/crates/server/src/metadata/api/handlers.rs#L1332-L1362)
- [handlers.rs:1816-1834](file://rust/crates/server/src/metadata/api/handlers.rs#L1816-L1834)
- [duplicates.rs:1-L200](file://rust/crates/server/src/query/runner/duplicates.rs#L1-L200)
- [find_many.rs:1-L300](file://rust/crates/server/src/query/runner/find_many.rs#L1-L300)
- [mutation.rs (import):1-L250](file://rust/crates/server/src/query/runner/mutation.rs#L1-L250)
- [merge.rs:1-L250](file://rust/crates/server/src/query/runner/merge.rs#L1-L250)
- [api/service.rs:1-L200](file://rust/crates/server/src/metadata/api/service.rs#L1-L200)

## Performance Considerations
- Stream parsing avoids loading an entire CSV file into memory.
- Pre-validate lightweight properties before querying duplicates or the database.
- Use bounded batch sizes tuned to row size, network round trip, and database workload.
- Parallelize independent duplicate checks or reads where safety permits, as seen in duplicate scanning tasks.
- Serialize exports incrementally to prevent response-size spikes.
- Cache immutable metadata lookups for the duration of a long job.
- Prefer targeted field projections during exports to reduce query volume.
- Avoid unnecessary deep relation expansion in exports unless requested.
- Monitor slow queries generated by complex duplicate-filter conditions on wide composites or many relations.
- Analytics tracking requests are intentionally small and do not participate in bulk performance tuning; their guard is O(1) on argument presence, not on stored data.

## Troubleshooting Guide

| Symptom | Likely cause | Recommended investigation |
|---|---|---|
| Entire import fails on one bad row | Strict validation mode or misconfigured error policy | Switch to per-row error collection and inspect field/position diagnostics. |
| Some rows silently ignored | Missing mapping or unreadable target field | Verify metadata field identity, permissions, and visibility. |
| Records appear duplicated despite checks | No duplicate criteria configured | Configure object-level duplicate criteria or enforce a business key mapping. |
| Related records not updated after merge | Relation repoint logic not reached or permission denied | Inspect merge dry-run preview and verify write permissions. |
| Export is slower than expected | Excessive projection, deep nested relations, or missing indexes | Narrow projection and test query plan using the standard query runner. |
| Backup comparison reports many differences | Workspace-specific identifiers, ownership statements, or nondeterministic column order | Use the SQL normalization utility with sorting enabled. |
| `trackAnalytics(PAGEVIEW)` rejects the request | `name` argument is empty or absent | Provide a non-empty page name. The handler returns `INVALID_TYPE` before storing anything. |
| `trackAnalytics(TRACK)` rejects the request | `event` argument is empty or absent | Provide a non-empty event name. The handler returns `INVALID_TYPE` before storing anything. |

**Section sources**
- [dump-normalize.py:1-L76](file://rust/tools/dump-normalize.py#L1-L76)
- [merge.rs:1-L250](file://rust/crates/server/src/query/runner/merge.rs#L1-L250)
- [duplicates.rs:1-L200](file://rust/crates/server/src/query/runner/duplicates.rs#L1-L200)
- [handlers.rs:1816-1834](file://rust/crates/server/src/metadata/api/handlers.rs#L1816-L1834)

## Conclusion
Nudge’s current source shows active foundations for safe, metadata-driven data workflows even though CSV spreadsheet import/export is marked as pending in the feature parity tracker. The recommended design routes import and export traffic through the same metadata, validation, query, and mutation pipelines used by the application. This keeps imports and exports consistent with live schema changes, permissions, relationships, duplicates, and concurrency guarantees. Operational tooling around SQL snapshot normalization complements these layers for migration safety and backup reconciliation.

Separately, the public analytics endpoint already demonstrates input-guarantee discipline: `PAGEVIEW` requires a non-empty `name` argument and `TRACK` requires a non-empty `event` argument, and both produce an `INVALID_TYPE` user-input error when the corresponding payload is missing or blank. That guard belongs in the API layer, while actual import/export payloads should additionally satisfy field-level metadata validation before mutation.

## Appendices

[No additional appendix content beyond the earlier example notes]