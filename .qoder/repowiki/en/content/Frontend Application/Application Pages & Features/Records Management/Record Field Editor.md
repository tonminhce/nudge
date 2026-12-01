# Record Field Editor

<cite>
**Referenced Files in This Document**
- [record_field_editor.rs](file://rust/crates/front-app/src/record_field_editor.rs)
- [file_field.rs](file://rust/crates/front-app/src/file_field.rs)
- [record_index.rs](file://rust/crates/front-app/src/record_index.rs)
- [pages.rs](file://rust/crates/front-app/src/pages.rs)
- [records.rs](file://rust/crates/front-app/src/records.rs)
- [app.rs](file://rust/crates/front-app/src/app.rs)
- [projection.rs](file://rust/crates/front-core/src/projection.rs)
- [record_fields.rs](file://rust/crates/front-core/src/record_fields.rs)
- [metadata_store.rs](file://rust/crates/front-core/src/metadata_store.rs)
- [query_builder.rs](file://rust/crates/front-core/src/query_builder.rs)
- [query_cache.rs](file://rust/crates/front-core/src/query_cache.rs)
- [mutation.rs](file://rust/crates/server/src/query/runner/mutation.rs)
- [files_field_sync.rs](file://rust/crates/server/src/query/runner/files_field_sync.rs)
- [validation_mod.rs](file://rust/crates/server/src/validation/mod.rs)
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

## Introduction

The Record Field Editor is a dynamic form component that renders editable fields for database records by reading object metadata at runtime rather than using hardcoded forms. It lives inside the application's record show page and drives three major behaviors:

- **Dynamic rendering**: The editor switches between text inputs, number inputs, checkboxes, selects, date pickers, relationship selectors, file attachment controls, composite structures such as full name or address, and a generic JSON fallback based on each field's declared type.
- **Draft-based editing**: Fields update an in-memory draft object before being persisted to the backend. This avoids unnecessary writes while typing and allows the UI to react instantly to user input.
- **Metadata-driven relationships and attachments**: Relationship selectors use target object metadata fetched through relation options, while file attachment fields synchronize temporary uploads with permanent stored records under a `jsonb` array structure per record.

This document explains how these pieces connect from the rendered field inputs through metadata discovery, form construction, validation rules, and backend mutations.

## Project Structure

At a high level, the Record Field Editor is part of the Rust/WASM frontend but relies on shared front-end core modules for domain logic, projection rules, and metadata models. The page controller initializes loading, draft state, relation options, saving state, and error states around the editor itself. The server layer provides mutation runners, field validators, and specialized synchronization logic for file attachment fields.

```mermaid
graph TB
    App["App Router<br/>and Context Providers"] --> Pages["RecordShowPage Controller"]
    Pages --> Editor["RecordFieldEditor Component"]
    Pages --> RecordsModule["Records Module"]
    Editor --> FieldTypes["Field Type Switcher"]
    Editor --> CompositeInputs["Composite Inputs"]
    Editor --> FileAttachments["File Attachment Control"]
    Editor --> DraftMap["Draft Map<String, Value>"]
    Pages --> QueryBuilder["GraphQL Query Builder"]
    QueryBuilder --> Projection["Projection Rules"]
    QueryBuilder --> GraphQLClient["GraphQL Client Layer"]
    GraphQLClient --> ServerMutations["Server Mutation Runner"]
    ServerMutations --> FileSync["File Field Synchronization"]
```

**Diagram sources**
- [app.rs:84-140](file://rust/crates/front-app/src/app.rs#L84-L140)
- [pages.rs:1-60](file://rust/crates/front-app/src/pages.rs#L1-L60)
- [record_field_editor.rs:12-95](file://rust/crates/front-app/src/record_field_editor.rs#L12-L95)
- [file_field.rs:1-120](file://rust/crates/front-app/src/file_field.rs#L1-L120)
- [files_field_sync.rs:1-60](file://rust/crates/server/src/query/runner/files_field_sync.rs#L1-L60)

The repository organizes this area by feature role:

- `front-app` contains user-facing components and page controllers, including the new file attachment upload control.
- `front-core` holds reusable domain logic such as projection building, field helpers, metadata parsing, query building, caching, and file upload coordination.
- `server` hosts GraphQL resolvers, metadata builders, field validation, query execution, persistence, and specialized file field synchronization.

**Section sources**
- [app.rs:84-140](file://rust/crates/front-app/src/app.rs#L84-L140)
- [record_field_editor.rs:1-22](file://rust/crates/front-app/src/record_field_editor.rs#L1-L22)

## Core Components

### RecordFieldEditor Component

The main component maps a `FieldMetadata` instance into a view using the field's `field_type`. It supports many structured field types:

| Field type | Editor behavior |
|---|---|
| `TEXT` | Plain text input backed by the draft map. |
| `UUID` | Text input with no special transformation. |
| `FULL_NAME` | Two subfields: first name and last name under a composite structure. |
| `EMAILS` | Primary email input mapped to the primary email subfield. |
| `LINKS` | Label and URL subfields under a primary link composite. |
| `PHONES` | Primary phone number input mapped to its primary phone subfield. |
| `ADDRESS` | Multiple street, city, state, country, postcode, latitude, and longitude subfields. |
| `CURRENCY` | Numeric amount micro value input. |
| `ACTOR` | Name input backed by the actor name subfield. |
| `SELECT` | Select component driven by field options. |
| `BOOLEAN` | Checkbox whose checked state comes from a boolean draft value. |
| `DATE` / `DATE_TIME` | Dedicated date picker inputs where time formatting depends on the declared type. |
| `NUMBER` | Numeric input accepting integer or floating point values. |
| `RELATION` (many-to-one) | Relationship selector populated by preloaded relation options. |
| `FILES` / `FILE_ATTACHMENT` | Drag-and-drop file attachment control with progress tracking and draft synchronization. |
| Other types | Fallback JSON editor component. |

The component composes a small helper model:

- `default_field_value`: Creates a default initial value from field metadata.
- `current_field_value`: Reads the current draft value, including nested subfield access.
- `set_field_value`: Writes a new value into the draft map, handling both flat and composite subfields.

**Section sources**
- [record_field_editor.rs:12-95](file://rust/crates/front-app/src/record_field_editor.rs#L12-L95)
- [record_field_editor.rs:101-148](file://rust/crates/front-app/src/record_field_editor.rs#L101-L148)
- [record_field_editor.rs:250-257](file://rust/crates/front-app/src/record_field_editor.rs#L250-L257)

### File Attachment Control

The `FileFieldEditor` component provides a dedicated interface for managing multiple file attachments under a `FILES` field. It exposes a draggable dropzone, native file selection, real-time upload progress, row-level status reporting, cancellation support, and automatic cleanup when the component unmounts or when removed files disappear from the draft.

Key responsibilities:

- **Upload coordination**: Queues selected files after checking the workspace permission flag, authentication state, upload limit, file size validation, and MIME type acceptance.
- **Progress tracking**: Assigns a local `id` to each pending upload, shows progress through a row-based list, and updates global pending upload counters.
- **Abort handling**: Wraps concurrent uploads in a browser `AbortController`; cancellation cancels ongoing requests and marks queued rows as cancelled instead of completed or failed.
- **Draft synchronization**: After a successful upload, appends an item shaped as `{ fileId, label, extension }` to the draft map under the field's name.
- **Capacity enforcement**: Uses `maxNumberOfValues` from the field settings (default 10) and queues rejected files as failed rows when the limit is exceeded.
- **Cleanup lifecycle**: On component destruction, aborts active uploads, releases pending upload counters, clears unattached tracked uploads, and calls `abort_all_uploads` for any remaining attached uploads.

The display mode `FileAttachmentDisplay` reads the same `Value::Array` shape and renders attached items without removing permissions.

```mermaid
flowchart TD
    Select(["User Selects/Drops Files"]) --> Validate["Validate Permission,<br/>Auth, Size, MIME Type, Limit"]
    Validate --> Queue{"Valid Upload?"}
    Queue -->|No| ShowError["Add Failed Row<br/>with Error Message"]
    Queue -->|Yes| StartUpload["Start Background Task"]
    StartUpload --> Progress["Report Progress<br/>via Tracked Upload"]
    Progress --> Complete{"Upload Success?"}
    Complete -->|Yes| AppendToDraft["Append {fileId,label,extension}<br/>to Draft Array"]
    Complete -->|Cancel| MarkCancelled["Mark Row as Cancelled"]
    Complete -->|Error| MarkFailed["Mark Row as Failed<br/>with Error Message"]
    AppendToDraft --> Cleanup["Complete Row &amp; Update Counters"]
    MarkCancelled --> Cleanup
    MarkFailed --> Cleanup
```

**Diagram sources**
- [file_field.rs:61-120](file://rust/crates/front-app/src/file_field.rs#L61-L120)
- [file_field.rs:121-290](file://rust/crates/front-app/src/file_field.rs#L121-L290)
- [file_field.rs:300-390](file://rust/crates/front-app/src/file_field.rs#L300-L390)

**Section sources**
- [file_field.rs:1-869](file://rust/crates/front-app/src/file_field.rs#L1-L869)

### Page Controller: RecordShowPage

The page controller owns more responsibilities than just rendering the editor. It coordinates:

- Loading the workspace metadata cache.
- Fetching a specific record by ID using a filtered GraphQL query.
- Building an initial draft for editing.
- Preloading available relation options for relationship fields.
- Transitioning the UI from display mode into edit mode.
- Sending updates to the backend after composing a valid payload.
- Managing optimistic-looking states like `saving`, `edit_error`, duplicates search state, and revision generation counters.

```mermaid
sequenceDiagram
    participant User as "User"
    participant Page as "RecordShowPage"
    participant Cache as "WorkspaceMetadata"
    participant Builder as "Query Builder"
    participant GraphQl as "GraphQL Client"
    participant Server as "Backend API"

    User->>Page: Open record page
    Page->>Cache: Load workspace metadata
    Page->>Builder: Build find-one style query
    Builder-->>Page: GraphQL document
    Page->>GraphQl: Execute query with token and variables
    GraphQl->>Server: Send request
    Server-->>GraphQl: Return record data
    GraphQl-->>Page: Response
    Page->>Page: Initialize draft and view state
```

**Diagram sources**
- [pages.rs:30-162](file://rust/crates/front-app/src/pages.rs#L30-L162)
- [query_builder.rs:21-89](file://rust/crates/front-core/src/query_builder.rs#L111-L183)
- [records.rs:110-158](file://rust/crates/front-app/src/records.rs#L110-L158)

**Section sources**
- [pages.rs:1-162](file://rust/crates/front-app/src/pages.rs#L1-L162)

### Field Rendering and Validation Helpers

The `front-core` module `record_fields.rs` contains utility functions used by the editor and related display logic:

- `field_label`: Uses field label when present, otherwise falls back to the field name.
- `is_field_supported`: Filters out inactive fields, unsupported positions, system-only columns, and invalid relationships.
- `editable_fields`: Produces the set of fields eligible for the record form based on editability, non-system status, excluded IDs, field-type support, and allowed relations.
- `display_field_value`: Converts stored values to user-visible strings for previews.
- `create_default_value`: Generates schema-aware defaults for fields without explicit default metadata values.

These utilities enable the editor to stay declarative: it reads metadata and delegates formatting and filtering to shared helpers.

**Section sources**
- [record_fields.rs:1-25](file://rust/crates/front-core/src/record_fields.rs#L1-L25)
- [record_fields.rs:27-65](file://rust/crates/front-core/src/record_fields.rs#L27-L65)
- [record_fields.rs:167-177](file://rust/crates/front-core/src/record_fields.rs#L167-L177)
- [record_fields.rs:179-203](file://rust/crates/front-core/src/record_fields.rs#L179-L203)
- [record_fields.rs:461-481](file://rust/crates/front-core/src/record_fields.rs#L461-L481)

### Metadata and Object Models

`ObjectMetadata` describes an object's identity, labels, visibility flags, creatable/editable flags, and its list of fields. `FieldMetadata` includes type information, whether it is active, nullable, searchable, has default values or static options, and optional relational configuration.

```mermaid
classDiagram
    class ObjectMetadata {
        +string id
        +string name_singular
        +string name_plural
        +boolean is_active
        +boolean is_system
        +boolean is_ui_editable
        +boolean is_ui_creatable
        +Vec~FieldMetadata~ fields_list
    }

    class FieldMetadata {
        +string id
        +string name
        +string label
        +string field_type
        +boolean is_active
        +boolean is_nullable
        +boolean is_searchable
        +Option~Value~ default_value
        +Option~Value~ options
        +Option~RelationMetadata~ relation
        +Option~Value~ settings
    }

    class RelationMetadata {
        +string relation_type
        +ObjectMetadata target_object_metadata
    }

    ObjectMetadata --> FieldMetadata : "contains"
    FieldMetadata --> RelationMetadata : "optional"
```

**Diagram sources**
- [projection.rs:5-88](file://rust/crates/front-core/src/projection.rs#L5-L88)
- [projection.rs:90-127](file://rust/crates/front-core/src/projection.rs#L90-L127)

**Section sources**
- [projection.rs:5-127](file://rust/crates/front-core/src/projection.rs#L5-L127)

### Draft Map and Composite Subfields

Most editors write values into a `draft: RwSignal<Map<String, Value>>`. When a field needs multiple subfields, such as `FULL_NAME`, `LINKS`, `EMAILS`, `PHONES`, or `ADDRESS`, the editor stores a JSON object under the top-level field key and reads/writes by subfield name. For file attachments, the draft stores a JSON array of file items instead of a nested object.

```mermaid
flowchart TD
    Start([Field Input Change]) --> ReadCurrent["Read Current Field Value<br/>from Draft Map"]
    ReadCurrent --> IsComposite{"Is Subfield Used?"}
    IsComposite -->|Yes| LoadComposite["Load Existing Composite Object"]
    LoadComposite --> UpdateSubfield["Insert or Replace Subfield"]
    IsComposite -->|No| CheckType{"Is FILES Field?"}
    CheckType -->|Yes| AppendArray["Append File Item to Array"]
    CheckType -->|No| WriteScalar["Write Scalar Value"]
    AppendArray --> SaveDraft["Update Draft Signal"]
    UpdateSubfield --> SaveDraft
    WriteScalar --> SaveDraft
    SaveDraft --> End([UI Re-renders Field])
```

**Diagram sources**
- [record_field_editor.rs:101-148](file://rust/crates/front-app/src/record_field_editor.rs#L101-L148)
- [file_field.rs:230-300](file://rust/crates/front-app/src/file_field.rs#L230-L300)

**Section sources**
- [record_field_editor.rs:101-148](file://rust/crates/front-app/src/record_field_editor.rs#L101-L148)
- [file_field.rs:300-390](file://rust/crates/front-app/src/file_field.rs#L300-L390)

## Architecture Overview

The architecture follows a clear split between reactive UI state, metadata-driven field rendering, GraphQL query composition, server-side persistence, and specialized file attachment synchronization.

```mermaid
graph TB
    subgraph Frontend
        AppProvider["App Contexts<br/>Auth, Config, WorkspaceMetadata"]
        RecordShow["RecordShowPage"]
        Editor["RecordFieldEditor"]
        FileControl["FileFieldEditor"]
        Controls["Input Components"]
        Draft["Draft Map"]
        Track["Unattached Upload Tracking"]
    end

    subgraph Core
        Projection["Projection Rules"]
        Fields["Field Helpers<br/>Labels, Defaults, Display"]
        QueryBuilder["GraphQL Query Builder"]
        FileCore["File Upload Coordination"]
    end

    subgraph Backend
        GraphQlResolver["GraphQL Resolver"]
        Validators["Field Validators"]
        Mutations["Mutation Runner"]
        FileSync["File Field Sync"]
        Database["Persistent Storage"]
    end

    AppProvider --> RecordShow
    RecordShow --> Editor
    Editor --> Controls
    Editor --> FileControl
    FileControl --> Draft
    FileControl --> Track
    RecordShow --> QueryBuilder
    QueryBuilder --> Projection
    RecordShow --> RecordsApi["Records API Layer"]
    RecordsApi --> GraphQlResolver
    GraphQlResolver --> Mutations
    Mutations --> FileSync
    FileSync --> Validators
    Mutations --> Database
```

**Diagram sources**
- [app.rs:84-140](file://rust/crates/front-app/src/app.rs#L84-L140)
- [pages.rs:1-100](file://rust/crates/front-app/src/pages.rs#L1-L100)
- [record_field_editor.rs:12-95](file://rust/crates/front-app/src/record_field_editor.rs#L12-L95)
- [file_field.rs:1-120](file://rust/crates/front-app/src/file_field.rs#L1-L120)
- [files_field_sync.rs:1-60](file://rust/crates/server/src/query/runner/files_field_sync.rs#L1-L60)
- [mutation.rs:128-200](file://rust/crates/server/src/query/runner/mutation.rs#L128-L200)

**Section sources**
- [pages.rs:1-100](file://rust/crates/front-app/src/pages.rs#L1-L100)

## Detailed Component Analysis

### Field Type Mapping

The editor uses a match on `field_type.as_str()` to select rendering logic. This is a central extension point: adding new field support means either updating this dispatch or extending fallback JSON handling.

Important patterns:

- Simple scalar types (`TEXT`, `UUID`) reuse a text input wrapper.
- Structured composite types render multiple labeled inputs tied to subfields.
- Specialized components handle numeric parsing, selection lists, date inputs, relations, and file attachments.
- Unrecognized or complex JSON shapes fall back to a generic JSON editor.

```mermaid
flowchart TD
    Field["FieldMetadata"] --> Dispatch{"Dispatch by field_type"}
    Dispatch -->|TEXT| Text["Text Input"]
    Dispatch -->|FULL_NAME| FullName["First + Last Subfields"]
    Dispatch -->|EMAILS| Email["Primary Email Subfield"]
    Dispatch -->|LINKS| Links["Label + URL Subfields"]
    Dispatch -->|PHONES| Phone["Primary Phone Subfield"]
    Dispatch -->|ADDRESS| Address["Address Subfields"]
    Dispatch -->|CURRENCY| Currency["Micro Amount Number"]
    Dispatch -->|ACTOR| Actor["Name Subfield"]
    Dispatch -->|SELECT| Select["Select Options"]
    Dispatch -->|BOOLEAN| Boolean["Checkbox"]
    Dispatch -->|DATE/DATETIME| DatePicker["Date Picker"]
    Dispatch -->|NUMBER| Number["Numeric Input"]
    Dispatch -->|RELATION ManyToOne| Relation["Relation Selector"]
    Dispatch -->|FILES| FileAttach["File Attachment Control"]
    Dispatch -->|Other| JsonFallback["JSON Editor"]
```

**Diagram sources**
- [record_field_editor.rs:12-95](file://rust/crates/front-app/src/record_field_editor.rs#L12-L95)
- [file_field.rs:61-120](file://rust/crates/front-app/src/file_field.rs#L61-L120)

**Section sources**
- [record_field_editor.rs:12-95](file://rust/crates/front-app/src/record_field_editor.rs#L12-L95)

### File Attachment Field Family

The `FILES` field family introduces a two-stage attachment lifecycle:

1. **Frontend stage**: The client validates selected files against upload limits, size constraints, and supported MIME types. Each accepted file begins a background upload and is inserted into the draft as a growing array of item objects containing `fileId`, `label`, and `extension`.
2. **Backend stage**: The server claims only temporary uploads belonging to the correct field and application, rejects incomplete uploads, verifies ownership, preserves already-permanent attachments in-place, enriches submitted items with the server-derived extension, and soft-deletes removed files together with their owning record if appropriate.

Validation rules enforced by the server include:

- Maximum number of files per field, taken from field settings and defaulted to 10.
- File row must exist in `core.file` and belong to the target workspace and application.
- File path must start with `files-field/{applicationUniversalIdentifier}/`.
- Temporary uploads cannot be reattached to another record once claimed as permanent.
- Pending uploads cannot be attached until completion.
- Updates involving already-stored non-temporary files require ownership verification but do not treat them as new temporary uploads.
- Removed items are soft-deleted in the same database transaction as their record destruction.

The stored representation per record is a JSONB array:

```json
[
  { "fileId": "<uuid>", "label": "<original filename>", "extension": ".png" },
  { "fileId": "<uuid>", "label": "report.pdf", "extension": ".pdf" }
]
```

The file column appears alongside the identifier column for snapshots and read operations when file fields exist on the object.

```mermaid
sequenceDiagram
    participant Browser as "Browser"
    participant FileControl as "FileFieldEditor"
    participant GraphQL as "GraphQL Client"
    participant Sync as "Files Field Sync"
    participant DB as "core.file"

    Browser->>FileControl: Select/Drop Files
    FileControl->>FileControl: Validate size, MIME type, limit
    FileControl->>GraphQL: upload_file_with_progress(fieldMetadataId, token)
    GraphQL->>DB: Create temporary file row
    DB-->>GraphQL: Uploaded file reference
    GraphQL-->>FileControl: Uploaded result
    FileControl->>FileControl: Append {fileId,label,extension} to Draft
    FileControl->>Sync: Submit record mutation with FILES array
    Sync->>DB: Claim temporary upload and validate ownership
    DB-->>Sync: Permanent attachment state
    Sync-->>FileControl: Enriched FILES array
```

**Diagram sources**
- [file_field.rs:200-300](file://rust/crates/front-app/src/file_field.rs#L200-L300)
- [files_field_sync.rs:60-140](file://rust/crates/server/src/query/runner/files_field_sync.rs#L60-L140)
- [files_field_sync.rs:360-430](file://rust/crates/server/src/query/runner/files_field_sync.rs#L360-L430)

**Section sources**
- [file_field.rs:1-869](file://rust/crates/front-app/src/file_field.rs#L1-L869)
- [files_field_sync.rs:1-600](file://rust/crates/server/src/query/runner/files_field_sync.rs#L1-L600)
- [record_index.rs:1-60](file://rust/crates/front-app/src/record_index.rs#L1-L60)

### Relationship Selection Interface

Relationship fields are only shown for many-to-one relations in this editor implementation. When entering edit mode, the page loads relationship options keyed by target object names, then passes them into the relation field component.

Key flow:

1. A relationship field is discovered through editable metadata.
2. Relation options are requested asynchronously when starting an edit session.
3. The relation selector component receives those options and binds the selected record identifier to the draft map.
4. During save, only editable field payloads are written to the backend.

```mermaid
sequenceDiagram
    participant User as "User"
    participant Page as "RecordShowPage"
    participant Api as "Records Module"
    participant Editor as "RecordFieldEditor"

    User->>Page: Enable edit mode
    Page->>Api: load_relation_options(token, object)
    Api-->>Page: HashMap<object, Vec<options>>
    Page->>Editor: Render relation field with options
    Editor->>Editor: Set relationId in draft
```

**Diagram sources**
- [pages.rs:116-162](file://rust/crates/front-app/src/pages.rs#L116-L162)
- [record_field_editor.rs:85-90](file://rust/crates/front-app/src/record_field_editor.rs#L85-L90)
- [record_field_editor.rs:325-386](file://rust/crates/front-app/src/record_field_editor.rs#L325-L386)

**Section sources**
- [pages.rs:116-162](file://rust/crates/front-app/src/pages.rs#L116-L162)
- [record_field_editor.rs:85-90](file://rust/crates/front-app/src/record_field_editor.rs#L85-L90)
- [record_field_editor.rs:325-386](file://rust/crates/front-app/src/record_field_editor.rs#L325-L386)

### Dynamic Field Rendering Based on Object Metadata

Two layers drive field visibility and ordering:

1. **Metadata store and views**: Views define visible and ordered fields per object. The metadata store parses view metadata returned by the GraphQL service.
2. **Field filters**: The editor shows only fields accepted by `editable_fields`, which excludes system identifiers, unsupported positions, non-editable fields, non-form field types, and disallowed relations.

Additionally, `show_fields` returns inline fields for display panels, while `index_fields` selects useful index labels such as the label identifier and creation timestamp.

**Section sources**
- [record_fields.rs:27-137](file://rust/crates/front-core/src/record_fields.rs#L27-L137)
- [metadata_store.rs:86-125](file://rust/crates/front-core/src/metadata_store.rs#L86-L125)
- [metadata_store.rs:143-165](file://rust/crates/front-core/src/metadata_store.rs#L143-L165)

### Live Preview and Inline Display

Live preview is handled mainly by displaying computed or formatted values from the draft instead of writing immediately to storage. For example:

- `current_field_value` supplies the displayed value to input controls.
- `display_field_value` formats stored values for read-only surfaces.
- Composite fields render human-friendly representations for full names, emails, links, phones, addresses, currencies, actors, and select options.
- File attachment display renders attached file items and shows an empty-state message when no files are present.

There is no separate real-time synchronization pipeline connected directly to the editor inputs themselves in this code snapshot. Real-time behavior is present elsewhere in the core via SSE and optimistic update helpers, but editor inputs update local draft state first.

**Section sources**
- [record_field_editor.rs:131-148](file://rust/crates/front-app/src/record_field_editor.rs#L131-L148)
- [file_field.rs:420-480](file://rust/crates/front-app/src/file_field.rs#L420-L480)
- [record_fields.rs:123-155](file://rust/crates/front-core/src/record_fields.rs#L123-L155)

### Form Submission Flow

Saving an edited record involves converting the draft map into a backend-friendly payload. For file attachment fields, submission triggers server-side synchronization before the record is committed.

The page controller:

1. Retrieves the current object and existing record.
2. Extracts the record ID.
3. Computes editable fields.
4. Builds the update payload.
5. Marks saving state as true and clears previous edit errors.
6. Calls the update function, then responds to success or error.

For file fields, the backend runner:

1. Detects presence of `FILES` arrays during create and updates.
2. Parses items requiring `fileId` and `label`.
3. Validates maximum count per field.
4. Claims temporary uploads bound to the target field.
5. Rejects uploads that are pending, permanently associated elsewhere, or unauthorized for the current field.
6. Enriches the payload with a stable server-provided `extension`.
7. Soft-deletes detached or destroyed file rows within the same database transaction.

```mermaid
sequenceDiagram
    participant User as "User"
    participant Page as "RecordShowPage"
    participant Helpers as "Editable Fields Helper"
    participant Payload as "Payload Builder"
    participant RecordsApi as "update_record"
    participant FileSync as "Files Field Sync"
    participant Server as "Backend"

    User->>Page: Submit changes
    Page->>Helpers: Compute editable fields
    Page->>Payload: Convert draft to update payload
    Page->>RecordsApi: Call update_record(object, id, data)
    RecordsApi->>FileSync: Process FILES arrays
    FileSync->>Server: Claim, validate, detach, destroy files
    FileSync-->>RecordsApi: Enriched files payload
    RecordsApi->>Server: Commit record mutation
    Server-->>RecordsApi: Return updated record or error
    RecordsApi-->>Page: Success or failure result
    Page->>Page: Update saving state and errors
```

**Diagram sources**
- [pages.rs:164-212](file://rust/crates/front-app/src/pages.rs#L164-L212)
- [record_fields.rs:167-177](file://rust/crates/front-core/src/record_fields.rs#L167-L177)
- [records.rs:159-212](file://rust/crates/front-app/src/records.rs#L159-L212)
- [files_field_sync.rs:60-200](file://rust/crates/server/src/query/runner/files_field_sync.rs#L60-L200)

**Section sources**
- [pages.rs:164-212](file://rust/crates/front-app/src/pages.rs#L164-L212)
- [files_field_sync.rs:1-200](file://rust/crates/server/src/query/runner/files_field_sync.rs#L1-L200)

### Optimistic Updates and Error Handling

Optimistic UI patterns in this snapshot appear as immediate draft updates on input change, background upload tasks, and UI state flags during asynchronous operations:

- Input events immediately write to the draft signal.
- Editing toggles disable stale drafts from earlier navigation generations.
- Saving sets a temporary `saving` flag.
- Errors populate an `edit_error` message and stop processing when newer requests supersede older ones.
- Relation option fetching is cancellation-safe by comparing generation counters.
- File uploads run as scoped background tasks and expose row-level progress and failure messages.
- Component cleanup cancels active uploads and resets pending upload counts.
- Draft removal watches trigger cleanup of uploads missing from the new draft.

However, there is no explicit rollback mechanism in the editor file itself after a failed update. Failure appears to restore UI state to the previous successful record rather than reverting typed inputs incrementally unless callers implement additional undo/restore behavior outside the editor.

```mermaid
flowchart TD
    UserEdit["User Changes Field"] --> Draft["Immediate Draft Update"]
    UserEdit --> FileUpload["Background File Upload"]
    FileUpload --> Progress["Row Progress Report"]
    Draft --> SaveAttempt["User Triggers Save"]
    SaveAttempt --> SaveState["Set saving=true"]
    SaveState --> Network["Send Update Mutation"]
    Network --> Success{"Success?"}
    Success -->|Yes| ClearError["Clear Edit Errors"]
    ClearError --> Refresh["Use Returned Updated Record"]
    Success -->|No| ShowError["Show Edit Error"]
    ShowError --> ResetSaving["Reset Saving State"]
```

**Diagram sources**
- [pages.rs:116-212](file://rust/crates/front-app/src/pages.rs#L116-L212)
- [record_field_editor.rs:131-148](file://rust/crates/front-app/src/record_field_editor.rs#L131-L148)
- [file_field.rs:200-300](file://rust/crates/front-app/src/file_field.rs#L200-L300)

**Section sources**
- [pages.rs:116-212](file://rust/crates/front-app/src/pages.rs#L116-L212)
- [record_field_editor.rs:131-148](file://rust/crates/front-app/src/record_field_editor.rs#L131-L148)
- [file_field.rs:200-300](file://rust/crates/front-app/src/file_field.rs#L200-L300)

### Error Handling Patterns

Frontend error handling is centralized in page state signals and file attachment row state:

- Initial record loading sets general `error`.
- Relation option loading populates `edit_error`.
- Updating a record clears edit errors before sending and displays messages on failure.
- File attachment selections report validation errors through a controlled error signal in the component.
- File upload failures are shown per row, and cancellations replace failed rows with cancelled state.
- Missing permission, expired or incomplete uploads, wrong field associations, and exceeding max files all produce descriptive errors.

Backend field validation uses a layered validator module that exports per-field validators for scalars, composites, arrays, and records. File synchronization adds object-level validations through runner-specific errors.

```mermaid
classDiagram
    class ValidationErrorHandlers {
        +handle_load_error(message)
        +handle_relation_options_error(message)
        +handle_save_error(message)
        +clear_edit_errors()
        +show_upload_error(message)
        +add_failed_row(filename, error)
        +mark_cancelled_rows()
    }

    class FieldValidators {
        +validate_text()
        +validate_number()
        +validate_boolean()
        +validate_emails()
        +validate_address()
        +validate_currency()
        +validate_full_name()
        +validate_records_data()
        +validate_max_files()
        +claim_temporary_files()
        +soft_delete_destroyed_files()
    }

    ValidationErrorHandlers <.. PageController : "updates error signals"
    ValidationErrorHandlers <.. FileFieldEditor : "row-level errors"
    FieldValidators <.. MutationRunner : "enforced by server logic"
```

**Diagram sources**
- [pages.rs:30-212](file://rust/crates/front-app/src/pages.rs#L30-L212)
- [file_field.rs:61-180](file://rust/crates/front-app/src/file_field.rs#L61-L180)
- [validation_mod.rs:1-72](file://rust/crates/server/src/validation/mod.rs#L1-L72)
- [files_field_sync.rs:430-520](file://rust/crates/server/src/query/runner/files_field_sync.rs#L430-L520)

**Section sources**
- [pages.rs:30-212](file://rust/crates/front-app/src/pages.rs#L30-L212)
- [file_field.rs:61-180](file://rust/crates/front-app/src/file_field.rs#L61-L180)
- [validation_mod.rs:1-72](file://rust/crates/server/src/validation/mod.rs#L1-L72)

## Dependency Analysis

The editor depends on several modules with distinct concerns:

| Dependency | Purpose | Direction |
|---|---|---|
| `front-core::projection` | Defines `FieldMetadata`, object metadata, and projection rules for GraphQL queries. | Read metadata and field relationships. |
| `front-core::record_fields` | Provides label helpers, default values, display formatting, editable field lists, and form field type support. | Drives rendering decisions and payload filtering. |
| `front-core::metadata_store` | Parses view-related metadata including visible fields, filters, sorts, and groups. | Supplies view context for display and indexing. |
| `front-core::query_builder` | Builds GraphQL documents for queries and mutations, projecting the correct fields. | Used by page controller to fetch records and construct mutations. |
| `front-core::query_cache` | Tracks query statuses, subscriptions, and indexed record references across client caches. | Useful for global cache and optimization, but not directly invoked by the editor. |
| `front-core::file_upload` | Upload coordination, MIME type checking, value shaping, tracked uploads, and progress helpers. | Supports the FILE_ATTACHMENT control. |
| `server::query::runner::mutation` | Executes filtered mutations against persistent storage. | Receives transformed update payloads. |
| `server::query::runner::files_field_sync` | Claims temporary uploads, validates ownership, enforces max file counts, enriches extensions, detaches removed files, and destroys files with records. | Integrates file synchronization into record mutations. |
| `server::validation` | Central export of field validators used by query runners. | Validates submitted record data. |

```mermaid
graph LR
    Editor["RecordFieldEditor"] --> RecordFields["record_fields"]
    Editor --> Projection["projection"]
    Editor --> Draft["Local Draft Map"]
    FileCtrl["FileFieldEditor"] --> FileUpload["file_upload helpers"]
    FileCtrl --> Draft
    Page["RecordShowPage"] --> Records["records"]
    Records --> QueryBuilder["query_builder"]
    QueryBuilder --> Projection
    Records --> ServerMutations["server mutation layer"]
    ServerMutations --> FileSync["files_field_sync"]
    FileSync --> Validation["field validation"]
```

**Diagram sources**
- [record_field_editor.rs:1-22](file://rust/crates/front-app/src/record_field_editor.rs#L1-L22)
- [file_field.rs:1-40](file://rust/crates/front-app/src/file_field.rs#L1-L40)
- [pages.rs:1-100](file://rust/crates/front-app/src/pages.rs#L1-L100)
- [records.rs:1-39](file://rust/crates/front-app/src/records.rs#L1-L39)
- [query_builder.rs:1-30](file://rust/crates/front-core/src/query_builder.rs#L1-L30)
- [mutation.rs:1-35](file://rust/crates/server/src/query/runner/mutation.rs#L1-L35)
- [files_field_sync.rs:1-40](file://rust/crates/server/src/query/runner/files_field_sync.rs#L1-L40)
- [validation_mod.rs:1-72](file://rust/crates/server/src/validation/mod.rs#L1-L72)

**Section sources**
- [record_field_editor.rs:1-22](file://rust/crates/front-app/src/record_field_editor.rs#L1-L22)
- [file_field.rs:1-869](file://rust/crates/front-app/src/file_field.rs#L1-L869)
- [pages.rs:1-100](file://rust/crates/front-app/src/pages.rs#L1-L100)
- [records.rs:1-39](file://rust/crates/front-app/src/records.rs#L1-L39)

## Performance Considerations

Several areas affect performance:

- **Immediate draft updates**: Every keystroke writes to the draft map. This keeps the UI responsive but increases signal churn.
- **Background file uploads**: File selection spawns scoped async tasks so each upload does not block the UI thread. Global pending counters avoid starting uploads while another batch is active.
- **Per-row upload rows**: The file component tracks upload rows locally and updates only matching entries using the assigned upload `id`, minimizing full-view re-render work.
- **Relation options loading**: Relation selectors preload target options once per edit session, reducing repeated lookups while editing.
- **Generation counters**: The page controller compares generation markers before applying late results, preventing stale responses from overriding newer UI state.
- **Metadata caching**: Workspace metadata is loaded asynchronously and cached with loading/error/loaded tokens, avoiding concurrent duplicate requests.
- **GraphQL projections**: The query builder constructs projections according to projection rules so only relevant fields are requested and returned.
- **Field filtering**: Only editable fields participate in payload computation, minimizing unnecessary serialization and backend validation.
- **Transactional file changes**: Destruction and detachment of file rows happen in the same database transaction as related record operations.

Recommendations derived from the code:

1. Avoid heavy synchronous work inside event handlers; keep draft updates cheap and move async side effects into spawned tasks.
2. Continue relying on generation counters to prevent race conditions between rapid edits and background data loading.
3. Keep field rendering focused on simple state access; push expensive formatting into memoized computations if needed.
4. Extend relation option caching beyond a single edit session if users frequently toggle edit mode.
5. Use the existing projection system for any future nested relationship reads to avoid requesting excessive data.
6. Treat file attachment validation as potentially expensive; prefer early client checks against known limits and reject oversized or unsupported files before starting network uploads.

## Troubleshooting Guide

### Relationship Fields Do Not Appear

Possible causes:

- The field type is not recognized as an editable form field.
- The relation does not resolve to a supported `MANY_TO_ONE` relation.
- The target object lacks usable identifying fields.
- The field is marked system-only, inactive, or unsupported.

Checkpoints:

1. Verify the field appears in `editable_fields`.
2. Confirm the relation has a `MANY_TO_ONE` type.
3. Confirm relation options were successfully loaded in edit mode.
4. Inspect target object metadata for readable label identification.

**Section sources**
- [record_fields.rs:9-25](file://rust/crates/front-core/src/record_fields.rs#L9-L25)
- [record_fields.rs:167-177](file://rust/crates/front-core/src/record_fields.rs#L167-L177)
- [pages.rs:116-162](file://rust/crates/front-app/src/pages.rs#L116-L162)

### File Uploads Never Start

Possible causes:

- User is not signed in.
- Workspace permission flag for uploading files is disabled.
- An upload is already in progress and the component refuses overlapping submissions.
- The input is disabled because the user lacks upload permission.
- All selected files failed client-side validation before queuing.

Checkpoints:

1. Verify auth token exists before upload initiation.
2. Check workspace permission flags.
3. Inspect the component's `is_uploading` and `upload_rows` state.
4. Look for queued rows with a failed status and examine the reported validation reason.

**Section sources**
- [file_field.rs:61-120](file://rust/crates/front-app/src/file_field.rs#L61-L120)

### File Attachments Disappear After Submit

Possible causes:

- The uploaded file did not reach a completed status before submitting the record.
- The file was not uploaded for the same field and application identified by the backend.
- The field setting restricts too few files.
- The backend could not claim the temporary upload.
- The submitted payload omitted required `fileId` or `label` properties.

Checkpoints:

1. Verify the client constructed a draft array containing items with `fileId`, `label`, and a resolved `extension`.
2. Confirm the file upload reached success rather than being cancelled.
3. Inspect server-side synchronization error messages about missing, pending, or unauthorized files.
4. Verify `maxNumberOfValues` allows the expected number of attachments.

**Section sources**
- [file_field.rs:230-300](file://rust/crates/front-app/src/file_field.rs#L230-L300)
- [files_field_sync.rs:100-200](file://rust/crates/server/src/query/runner/files_field_sync.rs#L100-L200)
- [files_field_sync.rs:460-520](file://rust/crates/server/src/query/runner/files_field_sync.rs#L460-L520)

### Numbers Become Empty or Invalid

The numeric input converts empty strings to null and attempts to parse integers first, falling back to floating-point values. If parsing fails, the field becomes null.

Checkpoints:

1. Check whether the user entered whitespace-only input.
2. Confirm the field is declared as a numeric type and accepts nullable values.
3. Validate server-side numeric validators if the backend rejects values.

**Section sources**
- [record_field_editor.rs:150-186](file://rust/crates/front-app/src/record_field_editor.rs#L150-L186)
- [validation_mod.rs:20-35](file://rust/crates/server/src/validation/mod.rs#L20-L35)

### Composites Do Not Persist All Subfields

Composite fields are stored as objects under their top-level field key. A missing subfield may remain unset if no editor writes it.

Checkpoints:

1. Ensure the composite has corresponding editors for every required subfield.
2. Check `current_field_value` and `set_field_value` subfield access paths.
3. Verify defaults exist for expected subfields.

**Section sources**
- [record_field_editor.rs:101-148](file://rust/crates/front-app/src/record_field_editor.rs#L101-L148)
- [record_fields.rs:179-203](file://rust/crates/front-core/src/record_fields.rs#L179-L203)

### Save Fails Without Clear Error Message

The page clears previous edit errors before calling the update function. If submission fails, check:

- Whether `saving` remains stuck.
- Whether a newer request overwrote an older response due to generation checks.
- Whether the payload included only editable fields.
- Whether backend field validation rejected input.
- Whether file attachment synchronization rejected a temporary or unauthorized file.

Debugging steps:

1. Inspect the final update payload built from editable fields and draft values.
2. Verify authentication token and endpoint configuration.
3. Check server validation errors for the affected fields.
4. For file attachments, inspect `files_field_sync` errors about ownership, completeness, or incorrect field binding.

**Section sources**
- [pages.rs:164-212](file://rust/crates/front-app/src/pages.rs#L164-L212)
- [validation_mod.rs:41-72](file://rust/crates/server/src/validation/mod.rs#L41-L72)
- [mutation.rs:128-200](file://rust/crates/server/src/query/runner/mutation.rs#L128-L200)
- [files_field_sync.rs:430-520](file://rust/crates/server/src/query/runner/files_field_sync.rs#L430-L520)

### File Attachment Fields Are Missing

If `FILES` or `FILE_ATTACHMENT` fields do not appear in the editor, verify:

1. The field is defined with the files metadata type rather than falling back to JSON.
2. The field is included in `editable_fields` on the target object.
3. The frontend matches on the correct field type before delegating to `FileFieldEditor`.
4. The workspace user has file upload permission and is authenticated.
5. The object metadata carries the expected universal identifier so server-side file paths align.

**Section sources**
- [files_field_sync.rs:160-190](file://rust/crates/server/src/query/runner/files_field_sync.rs#L160-L190)
- [record_fields.rs:9-25](file://rust/crates/front-core/src/record_fields.rs#L9-L25)

## How to Extend the Record Field Editor

### Adding a Custom Field Validator

Custom validation belongs primarily on the server side. Recommended approach:

1. Create a validator function matching the exported pattern in the server validation module.
2. Export it under the shared validator surface.
3. Wire it into the record or scalar validation path depending on whether the field is primitive or composite.
4. Return meaningful validation errors for bad input.

The existing validator module already exposes validators for many scalar and composite types, showing the expected shape.

**Section sources**
- [validation_mod.rs:1-72](file://rust/crates/server/src/validation/mod.rs#L1-L72)

### Implementing Complex Field Interactions

Interdependencies between fields should be modeled in the draft map because the editor is already designed around direct key/subfield updates.

Recommended patterns:

1. Use effect watchers to listen to one draft field and compute another.
2. Avoid blocking user input with long-running operations; spawn local tasks for network requests.
3. Apply computed values to the same draft path that backend expects.
4. Guard dependent fields by hiding or disabling them until prerequisites are satisfied.
5. For multi-stage flows such as file uploads, separate local drafting from backend commitment, similar to the file attachment design.

**Section sources**
- [file_field.rs:230-390](file://rust/crates/front-app/src/file_field.rs#L230-L390)

### Handling Optimistic Updates Carefully

The editor already writes to draft immediately. For stronger optimism:

1. Clone the current record before editing to enable rollback.
2. On save failure, restore the previous record state or reset the draft to a safe copy.
3. Use the existing generation counters to suppress stale network responses.
4. Clearly mark optimistic state separately from server confirmation.
5. For file uploads, treat client-side draft additions as transient until the server acknowledges a stable file reference.

**Section sources**
- [pages.rs:30-162](file://rust/crates/front-app/src/pages.rs#L30-L162)
- [record_field_editor.rs:131-148](file://rust/crates/front-app/src/record_field_editor.rs#L131-L148)
- [files_field_sync.rs:100-200](file://rust/crates/server/src/query/runner/files_field_sync.rs#L100-L200)

### Debugging Common Form Submission Issues

Use this checklist:

| Symptom | Likely Area | Action |
|---|---|---|
| Field never appears | Metadata filtering | Inspect `editable_fields` output. |
| Field always blank | Default value mapping | Check `create_default_value` and draft initialization. |
| Relation dropdown empty | Relation options loading | Inspect relation API response and target metadata. |
| Submit silently fails | Error signals | Read `edit_error` and check saving flag. |
| JSON-like value breaks submission | Shape mismatch | Compare draft shape with server projection expectations. |
| Date/time invalid | Backend format | Confirm the date field type and serializer expectations. |
| File upload starts but disappears | Draft sync or server claim | Inspect file row status, temporary vs permanent state, and ownership. |
| Max-file limit blocks attachment | Files field settings | Check `maxNumberOfValues` and compare draft array length. |
| Cancelled file rows appear | Upload abort lifecycle | Review aborted transport state and queued rows cleanup. |

**Section sources**
- [record_fields.rs:167-177](file://rust/crates/front-core/src/record_fields.rs#L167-L177)
- [pages.rs:164-212](file://rust/crates/front-app/src/pages.rs#L164-L212)
- [file_field.rs:200-390](file://rust/crates/front-app/src/file_field.rs#L200-L390)
- [files_field_sync.rs:430-520](file://rust/crates/server/src/query/runner/files_field_sync.rs#L430-L520)

## Conclusion

The Record Field Editor is a metadata-driven, draft-first form renderer. Its strength lies in delegating field semantics to backend object metadata while keeping the React-like components thin and composable. It supports most common field types explicitly and gracefully falls back to JSON editing for custom shapes. Relationship selection integrates with dynamically fetched target options, and the surrounding page controller manages lifecycle, relation loading, saving, and error presentation.

The added `FILES` field family extends the editor with a durable file attachment model. The frontend controls selection, validation, upload progress, cancellation, and draft-array synchronization, while the server claims only valid temporary uploads, verifies ownership, prevents cross-field misuse, persists a stable per-item shape, and ensures deleted files are cleaned up in the same database transaction as their owner record. Extending the editor usually means either adding a new field dispatch branch for richer UI components or improving server-side validation and projection rules so the frontend can continue to rely on metadata alone. Where file uploads or advanced custom interactions are required, adding dedicated components and validation pathways will extend the current draft-and-metadata design without disrupting existing field editors.