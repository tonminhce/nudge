# Field Types Framework

<cite>
**Referenced Files in This Document**
- [flat.rs](file://rust/crates/server/src/metadata/flat.rs)
- [field.rs](file://rust/crates/server/src/metadata/flat/field.rs)
- [enums.rs](file://rust/crates/server/src/metadata/flat/enums.rs)
- [builders_field.rs](file://rust/crates/server/src/metadata/builders/field.rs)
- [builders_field_option.rs](file://rust/crates/server/src/metadata/builders/field_option.rs)
- [record_fields.rs](file://rust/crates/front-core/src/record_fields.rs)
- [projection.rs](file://rust/crates/front-core/src/projection.rs)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Project Structure](#project-structure)
3. [Core Components](#core-components)
4. [Architecture Overview](#architecture-overview)
5. [Detailed Component Analysis](#detailed-component-analysis)
6. [Field Builder Pattern](#field-builder-pattern)
7. [Flat Field Representation](#flat-field-representation)
8. [Field Options and Enum Fields](#field-options-and-enum-fields)
9. [Frontend Type Mapping](#frontend-type-mapping)
10. [Supported Field Types Reference](#supported-field-types-reference)
11. [Constraint Rules](#constraint-rules)
12. [Examples of Complex Field Definitions](#examples-of-complex-field-definitions)
13. [Dependency Analysis](#dependency-analysis)
14. [Performance Considerations](#performance-considerations)
15. [Troubleshooting Guide](#troubleshooting-guide)
16. [Conclusion](#conclusion)

## Introduction
This document explains the field types framework that powers Nudge’s rich data modeling. It covers every major layer involved in describing, validating, serializing, and rendering record fields:

- The server-side field metadata model.
- The flat storage representation used for persistence and serialization.
- The builder/validation system for creating, updating, and deleting fields.
- Enum-based options with strict value and label validation.
- Frontend field support, display, default values, projection behavior, and editable form selection.
- Composite (nested structure) fields such as names, emails, phones, addresses, currency, links, actors, and rich text.

The goal is to let both platform builders and application developers define stable schemas that can be stored, queried, mutated, and rendered consistently across the backend and frontend.

## Project Structure
The field types framework lives primarily across three layers:

| Layer | Responsibility | Key files |
| --- | --- | --- |
| Server flat metadata | Canonical wire and persistent schema for fields | `rust/crates/server/src/metadata/flat.rs`, `rust/crates/server/src/metadata/flat/field.rs`, `rust/crates/server/src/metadata/flat/enums.rs` |
| Server builders and validators | Construction rules, uniqueness, relation protections, enum option validation | `rust/crates/server/src/metadata/builders/field.rs`, `rust/crates/server/src/metadata/builders/field_option.rs` |
| Frontend core | Field support rules, form editing eligibility, default values, display formatting, GraphQL projection | `rust/crates/front-core/src/record_fields.rs`, `rust/crates/front-core/src/projection.rs` |

```mermaid
graph TB
  subgraph "Server"
    FLAT["Flat Field Metadata"]
    ENUMS["Field Types<br/>and Relation Types"]
    BUILDERS["Field Builders<br/>and Validators"]
    OPTION_BUILDERS["Field Option Builders"]
  end

  subgraph "Frontend Core"
    RECORD_FIELDS["Record Field Utilities"]
    PROJECTION["GraphQL Projection Logic"]
  end

  ENUMS --> FLAT
  FLAT --> BUILDERS
  BUILDERS --> OPTION_BUILDERS
  FLAT --> RECORD_FIELDS
  RECORD_FIELDS --> PROJECTION
```

**Diagram sources**
- [flat.rs:1-200](file://rust/crates/server/src/metadata/flat.rs#L1-L200)
- [field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [enums.rs:1-200](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L200)
- [builders_field.rs:1-200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)
- [builders_field_option.rs:1-200](file://rust/crates/server/src/metadata/builders/field_option.rs#L1-L200)
- [record_fields.rs:1-200](file://rust/crates/front-core/src/record_fields.rs#L1-L200)
- [projection.rs:120-190](file://rust/crates/front-core/src/projection.rs#L120-L190)

**Section sources**
- [flat.rs:1-200](file://rust/crates/server/src/metadata/flat.rs#L1-L200)
- [field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [enums.rs:1-200](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L200)
- [record_fields.rs:1-200](file://rust/crates/front-core/src/record_fields.rs#L1-L200)
- [projection.rs:120-190](file://rust/crates/front-core/src/projection.rs#L120-L190)

## Core Components
The framework separates concerns cleanly:

1. **Field type taxonomy**: A central enum lists every supported metadata type, including scalars, composites, enums, relations, and search helpers.
2. **Flat field definition**: `FlatFieldMetadata` is the canonical serialized shape for a field. It includes identity, name, label, type, flags, options, defaults, settings, relation references, and view/performance associations.
3. **Builder validation**: Field creation, update, and deletion go through `FieldActionsBuilder`. It enforces availability, naming, mutability, system-field rules, relation constraints, and enum option requirements.
4. **Enum option model**: Field options are managed separately through `UniversalFlatFieldMetadataOption` builders. They enforce value format, uniqueness per field, allowed colors, label rules, and ownership protection.
5. **Frontend interpretation**: The frontend uses `FieldMetadataType` strings and helper functions to decide whether a field is supported, displayable, editable, or projected by GraphQL.

**Section sources**
- [enums.rs:1-120](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L120)
- [field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [builders_field.rs:1-200](file://rust/crates/server/src/metadata/builders/field.rs#L1-L200)
- [builders_field_option.rs:1-200](file://rust/crates/server/src/metadata/builders/field_option.rs#L1-L200)
- [record_fields.rs:1-120](file://rust/crates/front-core/src/record_fields.rs#L1-L120)

## Architecture Overview
The field lifecycle spans schema construction, validation, persistence, client consumption, and UI rendering.

```mermaid
sequenceDiagram
  participant Client as "Client or Migration Build"
  participant Builder as "Field Actions Builder"
  participant Maps as "Workspace Maps"
  participant Flat as "Flat Field Metadata"
  participant Front as "Frontend Record Fields"

  Client->>Builder: "Create / Update / Delete Field"
  Builder->>Maps: "Look up parent object"
  Builder->>Builder: "Validate name, uniqueness, system fields"
  Builder-->>Client: "Action or validation error"
  Builder->>Flat: "Store canonical field metadata"
  Flat-->>Front: "Field metadata available via workspace maps"
  Front->>Front: "Check support, editability, display, defaults"
  Front-->>Client: "Rendered form, index, or table data"
```

**Diagram sources**
- [builders_field.rs:60-180](file://rust/crates/server/src/metadata/builders/field.rs#L60-L180)
- [field.rs:1-120](file://rust/crates/server/src/metadata/flat/field.rs#L1-L120)
- [record_fields.rs:1-120](file://rust/crates/front-core/src/record_fields.rs#L1-L120)

**Section sources**
- [builders_field.rs:60-180](file://rust/crates/server/src/metadata/builders/field.rs#L60-L180)
- [record_fields.rs:1-120](file://rust/crates/front-core/src/record_fields.rs#L1-L120)

## Detailed Component Analysis

### Field Metadata Model
`FlatFieldMetadata` is the canonical representation of a field. Its most important responsibilities are:

- Identity fields: local ID, universal identifier, application/workspace IDs, and parent object identifier.
- Semantic identity: field `name`, `label`, optional `description`, optional icon.
- Type descriptor: `field_type` is always one of the defined `FieldMetadataType` values.
- Mutability and presentation flags: active/system status, nullability, uniqueness, searchability, audit logging, UI editability, permission controls, label/name sync behavior, overrides, and universal settings.
- Data payload fields: `default_value`, arbitrary JSON `settings`, and arbitrary JSON `options`.
- Relation descriptors: target field/object references, and morph target head marker.
- View and performance bindings: many arrays of view/filter/sort/search/permission identifier sets for various UI views and row-level permissions.
- Timestamps and cross-system identifiers: creation/update times and application-wide universal identifiers.

It exposes helper methods:
- `is_relation_or_morph()` delegates to the field type.
- `is_enum_type()` delegates to the field type.
- `universal_information()` builds a workspace-portable `UniversalFlatFieldMetadata`, preserving relation and permission context while dropping storage-only IDs.

```mermaid
classDiagram
  class FlatFieldMetadata {
    +uuid id
    +string universal_identifier
    +uuid application_id
    +uuid workspace_id
    +uuid object_metadata_id
    +FieldMetadataType field_type
    +string name
    +string label
    +bool is_nullable
    +bool is_unique
    +bool is_searchable
    +bool is_ui_editable
    +json default_value
    +json settings
    +json options
    +boolean is_relation_or_morph()
    +boolean is_enum_type()
    +UniversalFlatFieldMetadata universal()
  }

  class UniversalFlatFieldMetadata {
    +string universal_identifier
    +string object_metadata_universal_identifier
    +FieldMetadataType field_type
    +string name
    +string label
    +json default_value
    +json options
    +boolean is_relation_or_morph()
    +boolean is_enum_type()
    +boolean is_morph_relation_head()
  }

  class FieldMetadataType {
    <<enumeration>>
  }

  FlatFieldMetadata --> FieldMetadataType : "declares type"
  FlatFieldMetadata --> UniversalFlatFieldMetadata : "converts to"
```

**Diagram sources**
- [field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [field.rs:201-386](file://rust/crates/server/src/metadata/flat/field.rs#L201-L386)
- [enums.rs:1-120](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L120)

**Section sources**
- [field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [field.rs:201-386](file://rust/crates/server/src/metadata/flat/field.rs#L201-L386)

### Field Type Taxonomy
`FieldMetadataType` defines the complete field type set:

| Category | Supported type constant | Interpretation |
| --- | ---: | --- |
| Scalars | `TEXT` | Plain free-form string |
| Scalars | `NUMBER` | Numeric value |
| Scalars | `NUMERIC` | Numeric value |
| Scalars | `BOOLEAN` | Boolean value |
| Scalars | `DATE` | Calendar date without time zone |
| Scalars | `DATE_TIME` | Date with time |
| Scalars | `UUID` | Universally unique identifier |
| Composites | `FULL_NAME` | Structured first and last name |
| Composites | `EMAILS` | Primary email plus additional list |
| Composites | `PHONES` | Primary phone plus additional phones |
| Composites | `ADDRESS` | Street, city, state, country, postcode, coordinates |
| Composites | `LINKS` | Primary link and secondary links |
| Composites | `CURRENCY` | Micros amount plus currency code |
| Composites | `ACTOR` | Actor source, name, context, associated user |
| Composites | `RICH_TEXT` | Multi-format rich content blocks |
| Arrays | `ARRAY` | Generic JSON array field |
| Enums | `SELECT` | Single choice from field options |
| Enums | `MULTI_SELECT` | Multiple choice from field options |
| Enums | `RATING` | Enum-like rating backed by field options |
| Relations | `RELATION` | Linked records |
| Relations | `MORPH_RELATION` | Polymorphic linked records |
| Raw | `RAW_JSON` | Unstructured JSON |
| Search helpers | `TS_VECTOR` | Full-text search vector |
| Specialized | `POSITION` | Internal ordering position |
| Specialized | `FILES` | File reference collection |
| Specialized | `ACTOR` | Repeated here; also composite actor shape |

Key classification helpers on `FieldMetadataType`:

- `is_relation_or_morph()` returns true for `RELATION` and `MORPH_RELATION`.
- `is_enum_type()` returns true for `SELECT`, `MULTI_SELECT`, and `RATING`.
- `is_composite()` returns true for structured fields like name, emails, phones, address, links, currency, files, actor, and rich text.

**Section sources**
- [enums.rs:1-120](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L120)
- [enums.rs:121-180](file://rust/crates/server/src/metadata/flat/enums.rs#L121-L180)

### Field Mutability and System Constraints
The field builder enforces these mutation rules:

- Remote objects are read-only at the field level.
- Duplicate universal identifiers under one object are rejected during creation.
- Name availability against the parent object is checked.
- Non-platform caller cannot change searchable field management unless it is the label identifier field.
- System fields have a restricted set of mutable properties: universal settings, active flag, and a small predefined update surface.
- Deleting system fields is forbidden outside system builds.
- Label identifier fields cannot be deactivated directly without special handling.
- Relation field updates are limited to a curated property set: label, description, icon, active flag, label/name sync, searchability, audit logging, overrides, universal settings, UI editability, and disabled permission actions.

**Section sources**
- [builders_field.rs:60-180](file://rust/crates/server/src/metadata/builders/field.rs#L60-L180)
- [builders_field.rs:200-450](file://rust/crates/server/src/metadata/builders/field.rs#L200-L450)

## Field Builder Pattern
Nudge uses a unified action-builder model for metadata entities. Field metadata is handled by `FieldActionsBuilder`, which implements:

| Interface method | Purpose |
| --- | --- |
| `metadata_name()` | Identifies this builder as operating over field metadata. |
| `maps_of()` / `maps_of_mut()` | Reads and mutates workspace-level entity maps. |
| `validate_creation()` | Validates new field payloads before storing them. |
| `validate_update()` | Validates partial updates, enforcing property allowlists. |
| `validate_deletion()` | Prevents destructive changes when related data would become invalid. |

```mermaid
flowchart TD
  Start(["Field Action Request"]) --> ResolveParent["Resolve Parent Object"]
  ResolveParent --> CheckRemote{"Is Parent Object Remote?"}
  CheckRemote -->|"Yes"| ErrorRemote["Reject Mutation"]
  CheckRemote -->|"No"| CheckDuplicate{"Universal Identifier Already Exists?"}
  CheckDuplicate -->|"Yes"| ErrorDuplicate["Reject Duplicate Field"]
  CheckDuplicate -->|"No"| ValidateName["Validate Name and Availability"]
  ValidateName --> CheckSearchable{"Can Caller Modify Searchable Fields?"}
  CheckSearchable -->|"No"| ErrorSearchable["Reject Searchable Field Change"]
  CheckSearchable --> ValidateLabels{"Label and Name Sync Consistent?"}
  ValidateLabels --> EnumChecks{"Enum Field Has Required Options?"}
  EnumChecks -->|"Missing"| ErrorEnum["Reject Invalid Enum Field"]
  EnumChecks --> Success["Return Create Action"]
```

**Diagram sources**
- [builders_field.rs:40-140](file://rust/crates/server/src/metadata/builders/field.rs#L40-L140)

**Section sources**
- [builders_field.rs:1-180](file://rust/crates/server/src/metadata/builders/field.rs#L1-L180)

## Flat Field Representation
The flat representation is optimized for persistence and API exchange. Its key characteristics are:

- **JSON-friendly:** Fields use camelCase during serialization.
- **Nullable defaults:** Several boolean flags default to `true`, particularly where backward compatibility favors enabled behavior.
- **Typed type descriptor:** `type` stores the string-based field type from `FieldMetadataType`.
- **Untyped payload fields:** `default_value`, `settings`, and `options` are JSON `Value`s, enabling flexible per-type payloads.
- **Relation linkage:** Direct and universal-identifier references connect field metadata to related fields and objects.
- **Presentation bindings:** Separate identifier arrays map fields to tables, filters, sorts, Kanban operations, calendar views, and other UI elements.
- **Permission linkage:** Arrays store row-level predicate references for both the field and its relation targets.
- **Workspace transportability:** `universal()` strips storage-only identifiers and keeps only portable context.

### Flat Field Definition Attributes

| Attribute group | Representative attributes | Purpose |
| --- | --- | --- |
| Identity | `id`, `universal_identifier`, `application_id`, `workspace_id`, `object_metadata_id` | Locational and cross-system identification |
| Semantics | `name`, `label`, `description`, `icon` | Human-readable identity and documentation |
| Type | `type` | Central discriminator for value semantics |
| Mutability | `is_active`, `is_system`, `is_system_side_effect`, `is_nullable`, `is_unique`, `is_ui_editable` | Controls data entry and visibility rules |
| Indexing | `is_searchable` | Indicates platform-managed search indexing eligibility |
| Audit and override | `is_audit_logged`, `overrides`, `is_label_synced_with_name` | Control side effects, external override payloads, and metadata synchronization |
| Data | `default_value`, `settings`, `options` | Value factory, runtime configuration, and enum option references |
| Relations | `relation_target_field_metadata_*`, `morph_id` | Store relation shape and polymorphic head association |
| Views and filters | Various `*_view_ids` and `*_filter_ids` arrays | Connect fields to UI presentation and filtering |
| Permissions | `row_level_permission_predicate_ids` variants | Wire row-level access predicates |
| Timestamps | `created_at`, `updated_at` | Track metadata lifetime |

**Section sources**
- [field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [field.rs:201-386](file://rust/crates/server/src/metadata/flat/field.rs#L201-L386)
- [flat.rs:1-80](file://rust/crates/server/src/metadata/flat.rs#L1-L80)

## Field Options and Enum Fields
Enum fields share a dedicated validation and storage path. The enum-equivalent family includes `SELECT`, `MULTI_SELECT`, and `RATING`. These fields derive their available choices from separate `field_metadata_options` rather than embedding full choice definitions directly inside the field.

### Enum Option Validation Rules
Field options must satisfy several rules enforced by the option builders:

1. The owning field must exist and be an enum type.
2. Option value must be non-empty, between allowed lengths, uppercase snake-case, and globally unique within its field.
3. Option label must be non-empty, between allowed lengths, not contain commas, and not be a blank space.
4. Option color must either be absent or selected from an allowed palette.
5. Some built-in options owned by the platform field cannot be removed or revalued by application callers.
6. Ownership is determined by comparing the calling application’s universal identifier with the field’s application identifier in system builds.

```mermaid
flowchart TD
  Start(["Field Option Mutation"]) --> LookupField["Lookup Owning Field"]
  LookupField --> IsEnum{"Owning Field Is Enum Type?"}
  IsEnum -->|"No"| ErrorNotEnum["Reject: Options Only for Enum Fields"]
  IsEnum -->|"Yes"| ValidateValue["Validate Option Value Format"]
  ValidateValue --> ValidateLabel["Validate Option Label"]
  ValidateLabel --> ValidateColor["Validate Option Color If Provided"]
  ValidateColor --> CheckDuplication["Check Duplicate Value Within Field"]
  CheckDuplication --> OwnershipCheck{"Caller Allowed to Remove or Revalue?"}
  OwnershipCheck -->|"No"| ErrorOwnership["Reject Restricted Built-In Option"]
  OwnershipCheck -->|"Yes"| Accept["Accept Option Action"]
  CheckDuplication -->|"Duplicate"| ErrorDuplicate["Reject Duplicate Option Value"]
  IsEnum -->|"No"| ReturnError["Return Validation Errors"]
```

**Diagram sources**
- [builders_field_option.rs:1-200](file://rust/crates/server/src/metadata/builders/field_option.rs#L1-L200)
- [builders_field_option.rs:200-472](file://rust/crates/server/src/metadata/builders/field_option.rs#L200-L472)

**Section sources**
- [builders_field_option.rs:1-200](file://rust/crates/server/src/metadata/builders/field_option.rs#L1-L200)
- [builders_field_option.rs:200-472](file://rust/crates/server/src/metadata/builders/field_option.rs#L200-L472)
- [enums.rs:170-242](file://rust/crates/server/src/metadata/flat/enums.rs#L170-L242)

## Frontend Type Mapping
The frontend core interprets flat field metadata to determine what is displayed, searched, created, updated, or projected:

- `is_field_supported()` excludes inactive fields, internal `POSITION` fields, some system fields, and relation fields whose target is missing required information.
- `editable_fields()` selects active, UI-editable, non-system fields that are record-form compatible and restricts relation edits to many-to-one relationships.
- `display_field_value()` converts raw JSON into human-readable text per field type.
- `create_default_value()` generates a safe initial value when no explicit default exists.
- `is_record_form_field_type()` lists all frontend-supported field types for record forms.
- `composite_properties()` tells the GraphQL projection how to request nested fields from structured types.

```mermaid
graph TB
  Meta["Flat Field Metadata"] --> Support["Field Support Check"]
  Meta --> Editable["Editable Form Selection"]
  Meta --> Display["Display Formatting"]
  Meta --> Defaults["Default Value Generation"]
  Meta --> Projection["GraphQL Projection"]
```

**Diagram sources**
- [record_fields.rs:1-200](file://rust/crates/front-core/src/record_fields.rs#L1-L200)
- [projection.rs:120-190](file://rust/crates/front-core/src/projection.rs#L120-L190)

**Section sources**
- [record_fields.rs:1-200](file://rust/crates/front-core/src/record_fields.rs#L1-L200)
- [record_fields.rs:200-420](file://rust/crates/front-core/src/record_fields.rs#L200-L420)
- [projection.rs:120-190](file://rust/crates/front-core/src/projection.rs#L120-L190)

## Supported Field Types Reference

### Scalar-Like Types

| Field type | Storage/value shape | Default frontend behavior | Notes |
| --- | --- | --- | --- |
| `TEXT` | String | Displays plain text | Basic free-form text |
| `NUMBER` | Number | Displays numeric value | Commonly mapped to integer or floating numeric usage depending on context |
| `NUMERIC` | Number | Displays numeric value | Numeric type with the same semantic intent as number in Nudge’s model |
| `BOOLEAN` | Boolean | Uses boolean display logic | Often toggled with switch-style UIs |
| `DATE` | Date value | Date-aware formatting | No timezone attached in scalar contract |
| `DATE_TIME` | DateTime value | Timestamp-aware formatting | Used for creation timestamps and datetime fields |
| `UUID` | UUID value | Usually not editable in forms | Primary identifier style |
| `RAW_JSON` | Arbitrary JSON | JSON-native | Useful when typed structure is unnecessary |
| `TS_VECTOR` | Platform search structure | Not shown normally | Managed platform full-text search index |

### Composite Field Types
Composite fields store richer structures and are projected as nested objects:

| Field type | Nested payload properties | Usage |
| --- | --- | --- |
| `FULL_NAME` | `firstName`, `lastName` | Person or organization contact names |
| `EMAILS` | `primaryEmail`, `additionalEmails` | One primary and zero-or-more additional email addresses |
| `PHONES` | `primaryPhoneNumber`, `primaryPhoneCountryCode`, `primaryPhoneCallingCode`, `additionalPhones[]` | Localizable phone numbers |
| `ADDRESS` | `addressStreet1`, `addressStreet2`, `addressCity`, `addressState`, `addressCountry`, `addressPostcode`, `addressLat`, `addressLng` | Geocoded and postal address |
| `LINKS` | `primaryLinkLabel`, `primaryLinkUrl`, `secondaryLinks[]` | Website URLs and bookmark labels |
| `CURRENCY` | `amountMicros`, `currencyCode` | Micro-precision currency amounts with ISO currency code |
| `ACTOR` | `source`, `context`, `name`, `workspaceMemberId` | Auditable actor attribution or manual actor input |
| `RICH_TEXT` | `blocknote`, `markdown`, `tiptap` | Multi-format rich document content |
| `FILES` | File collection payload | Stored and linked file references |
| `ARRAY` | JSON array | General-purpose list container |

**Section sources**
- [enums.rs:1-120](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L120)
- [projection.rs:150-190](file://rust/crates/front-core/src/projection.rs#L150-L190)
- [record_fields.rs:200-280](file://rust/crates/front-core/src/record_fields.rs#L200-L280)
- [record_fields.rs:280-679](file://rust/crates/front-core/src/record_fields.rs#L280-L679)

### Enum-Based Field Types
The enum-backed field types do not embed options in the field itself. Instead, they point to independent `FieldMetadataOption` entries:

| Field type | Choice model | UI expectation |
| --- | --- | --- |
| `SELECT` | One value from validated options | Dropdown with single selection |
| `MULTI_SELECT` | Set of values from validated options | Checkbox or tag selector |
| `RATING` | Rating values from validated options | Star-rating or equivalent UI |

**Section sources**
- [enums.rs:140-180](file://rust/crates/server/src/metadata/flat/enums.rs#L140-L180)
- [builders_field_option.rs:300-472](file://rust/crates/server/src/metadata/builders/field_option.rs#L300-L472)

### Relation Types
Relations represent connections between objects:

| Field type | Relation direction | Frontend projection rule |
| --- | --- | --- |
| `RELATION` | Many-to-one, one-to-many, many-to-many | Many-to-one is often represented as `fieldNameId`; deeper relations use nested projection |
| `MORPH_RELATION` | Polymorphic relation | Requires matching morph target head and does not render standard display output in generic formatters |

**Section sources**
- [enums.rs:181-242](file://rust/crates/server/src/metadata/flat/enums.rs#L181-L242)
- [projection.rs:130-170](file://rust/crates/front-core/src/projection.rs#L130-L170)
- [record_fields.rs:1-60](file://rust/crates/front-core/src/record_fields.rs#L1-L60)

## Constraint Rules
Nudge combines several orthogonal constraint categories:

| Constraint category | Where it applies | Rule summary |
| --- | --- | --- |
| Name availability | Field creation and update | Prevents duplicate field names within the same parent object |
| Duplicate universal identifier | Field creation | Rejects repeated universal identifiers |
| Namespace and reserved keywords | Field name validation | Protects system names and platform keywords |
| System field mutability | Field updates | Limits editable properties to a controlled list |
| Searchable field control | Field mutations | Restricts modification to platform-managed logic |
| Enum option existence | Field creation | Every enum field must have at least one option |
| Enum option uniqueness | Option create/update | Values must be unique per field |
| Enum option format | Option mutation | Enforces length, casing, character set, and comma restrictions |
| Enum option color | Option mutation | Allows only configured color values |
| Enum option ownership | Option deletion/update | Built-in platform options cannot be removed or revalued by applications |
| Relation editability | Relation field updates | Restrictive property allowlist for relation fields |
| Label identifier safety | Field delete/update | Prevents unsafe removal or deactivation of label identifiers |

```mermaid
flowchart TD
  Input["Field Input"] --> Availability["Check Name Availability"]
  Availability --> Dup["Check Duplicate Universal Identifier"]
  Dup --> SystemRule["Apply System Field Rules"]
  SystemRule --> EnumCheck{"Is Enum Field?"}
  EnumCheck -->|"Yes"| EnumOptions["Require At Least One Valid Option"]
  EnumCheck -->|"No"| NormalField["Proceed With Normal Field"]
  EnumOptions --> Result["Accept or Return Errors"]
  NormalField --> Result
```

**Diagram sources**
- [builders_field.rs:80-160](file://rust/crates/server/src/metadata/builders/field.rs#L80-L160)
- [builders_field_option.rs:320-472](file://rust/crates/server/src/metadata/builders/field_option.rs#L320-L472)

**Section sources**
- [builders_field.rs:60-180](file://rust/crates/server/src/metadata/builders/field.rs#L60-L180)
- [builders_field.rs:200-450](file://rust/crates/server/src/metadata/builders/field.rs#L200-L450)
- [builders_field_option.rs:200-472](file://rust/crates/server/src/metadata/builders/field_option.rs#L200-L472)

## Examples of Complex Field Definitions
Below are conceptual examples of defining complex fields using Nudge’s framework. These illustrate how types, options, defaults, and constraints combine.

### Example 1: Rich Contact Person Model
A person object might include:

- `id`: `UUID`, system primary identifier.
- `createdAt`: `DATE_TIME`, system timestamp.
- `fullName`: `FULL_NAME`, composite with first and last name.
- `primaryEmail`: `EMAILS`, with primary email and additional emails.
- `linkedinLink`: `LINKS`, primary link and secondary links.
- `monthlyCompensation`: `CURRENCY`, micro amount and currency code.
- `status`: `SELECT`, enum field backed by validated option values such as `ACTIVE`, `INACTIVE`, `PENDING`.
- `relationship`: `RELATION` many-to-one, pointing to another object, with the target having a label identifier field.

Constraints applied:

- `fullName`, `primaryEmail`, and `linkedinLink` are composite and project as nested objects.
- `status` requires at least one valid option, with uppercase snake-case values.
- `relationship` must reference a real target object with a label identifier field to be supported in indexes and show views.

### Example 2: Address and Location Model
An address object might include:

- `streetLine1`: text part of `ADDRESS` composite.
- `city`: text part of `ADDRESS` composite.
- `stateOrProvince`: text part of `ADDRESS` composite.
- `postalCode`: text part of `ADDRESS` composite.
- `country`: text part of `ADDRESS` composite.
- `coordinatesLatitude`: numeric part of `ADDRESS` composite.
- `coordinatesLongitude`: numeric part of `ADDRESS` composite.

These should be modeled as a single `ADDRESS` field so Nudge knows how to serialize, display, and validate the grouped location values.

### Example 3: Audit Trail Actor Field
An audit trail could use an `ACTOR` composite field with:

- `source`: who performed the action, such as manual or automated process.
- `context`: contextual metadata tied to the actor.
- `name`: human-readable actor name when present.
- `workspaceMemberId`: optional associated user reference.

This allows consistent traceability across system and user-initiated changes.

### Example 4: Enum Field With Controlled Palette
A `priority` field declared as `SELECT` should have options:

- `HIGH`
- `MEDIUM`
- `LOW`

Each option must have a non-empty uppercase snake-case value, a non-empty human-readable label, and optionally a color from the allowed palette. Duplicates are rejected.

### Example 5: Array and Raw JSON Mixed With Typed Fields
When a schema needs both typed structure and flexibility:

- Use `FULL_NAME`, `EMAILS`, `CURRENCY`, `ACTOR`, or `ADDRESS` for predictable UI and query behavior.
- Use `RAW_JSON` only when downstream consumers need fully flexible payloads.
- Use `ARRAY` when the element structure is uniform but not covered by the specialized composite types.

**Section sources**
- [record_fields.rs:200-280](file://rust/crates/front-core/src/record_fields.rs#L200-L280)
- [projection.rs:150-190](file://rust/crates/front-core/src/projection.rs#L150-L190)
- [builders_field_option.rs:300-472](file://rust/crates/server/src/metadata/builders/field_option.rs#L300-L472)

## Dependency Analysis

```mermaid
graph LR
  ENUMS["flat/enums.rs"] --> FIELD["flat/field.rs"]
  FIELD --> BUILDER["builders/field.rs"]
  BUILDER --> OPTION_BUILDER["builders/field_option.rs"]
  FIELD --> FRONT["front-core/record_fields.rs"]
  FRONT --> PROJECTION["front-core/projection.rs"]
```

**Diagram sources**
- [enums.rs:1-120](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L120)
- [field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [builders_field.rs:1-180](file://rust/crates/server/src/metadata/builders/field.rs#L1-L180)
- [builders_field_option.rs:1-200](file://rust/crates/server/src/metadata/builders/field_option.rs#L1-L200)
- [record_fields.rs:1-200](file://rust/crates/front-core/src/record_fields.rs#L1-L200)
- [projection.rs:120-190](file://rust/crates/front-core/src/projection.rs#L120-L190)

Key dependency observations:

- `FieldMetadataType` is the shared vocabulary across flat metadata and frontend logic.
- The builder depends on flat metadata to produce and validate `UniversalFlatEntityLike` representations.
- The frontend depends on flat metadata to decide support, editability, defaults, and projection.
- Option builders depend on field metadata to verify ownership and enum membership.

**Section sources**
- [enums.rs:1-120](file://rust/crates/server/src/metadata/flat/enums.rs#L1-L120)
- [field.rs:1-200](file://rust/crates/server/src/metadata/flat/field.rs#L1-L200)
- [builders_field.rs:1-180](file://rust/crates/server/src/metadata/builders/field.rs#L1-L180)
- [record_fields.rs:1-120](file://rust/crates/front-core/src/record_fields.rs#L1-L120)
- [projection.rs:120-190](file://rust/crates/front-core/src/projection.rs#L120-L190)

## Performance Considerations
From the perspective of the field types framework:

- Composite fields increase payload size because the entire nested object is usually fetched and formatted together.
- Enum fields shift option storage out of the field definition but require option resolution if human-readable labels are needed.
- Searchable fields are generally managed by the platform and may carry additional indexing overhead.
- Relation projections can expand queries significantly when nesting depth exceeds zero, especially for many-to-one joins.
- Many UI bindings and permission attribute vectors increase metadata size; avoid attaching unrelated UI references to fields that are never presented.
- Using structured composite fields instead of raw JSON improves queryability and UI behavior but reduces untyped flexibility.

[No sources needed since this section provides general guidance]

## Troubleshooting Guide

### Cannot Create Enum Field Because It Requires Options
**Symptom:** Creating a `SELECT`, `MULTI_SELECT`, or `RATING` field fails with a validation error about required options.  
**Cause:** Enum fields must declare at least one option.  
**Resolution:** Create field option entries for each allowed value before completing the field definition.

**Section sources**
- [builders_field.rs:100-160](file://rust/crates/server/src/metadata/builders/field.rs#L100-L160)

### Enum Option Value Is Rejected
**Symptom:** Option mutation reports a format error.  
**Cause:** Option values must be non-empty, fit within allowed length limits, follow uppercase snake-case conventions, and be unique within the field.  
**Resolution:** Rename the value to uppercase snake case and remove duplicates.

**Section sources**
- [builders_field_option.rs:320-400](file://rust/crates/server/src/metadata/builders/field_option.rs#L320-L400)

### Cannot Remove or Rename a Built-In Enum Option
**Symptom:** Deletion or value reassignment of an option is denied.  
**Cause:** Some options are owned by the platform or the field creator and cannot be removed or reassigned by unrelated callers.  
**Resolution:** Use deactivation or appropriate system-build mechanisms, or operate as the owning application.

**Section sources**
- [builders_field_option.rs:200-320](file://rust/crates/server/src/metadata/builders/field_option.rs#L200-L320)

### System Field Update Fails
**Symptom:** Updating a system field with unexpected properties fails.  
**Cause:** System fields allow only a fixed set of writable properties.  
**Resolution:** Limit updates to the allowed properties such as `isActive`, `universalSettings`, and similar permitted keys.

**Section sources**
- [builders_field.rs:260-360](file://rust/crates/server/src/metadata/builders/field.rs#L260-L360)

### Relation Field Shows No Frontend Support
**Symptom:** A relation field is hidden or unsupported.  
**Cause:** The target object lacks sufficient metadata, such as a missing label identifier field.  
**Resolution:** Ensure the target object has an active, supported label identifier field.

**Section sources**
- [record_fields.rs:1-60](file://rust/crates/front-core/src/record_fields.rs#L1-L60)

### Composite Field Does Not Appear Correctly in Forms or Tables
**Symptom:** A structured field displays unexpectedly.  
**Cause:** The frontend expects specific nested property keys for composite types.  
**Resolution:** Verify the payload matches documented composite fields such as `FULL_NAME`, `EMAILS`, `PHONES`, `ADDRESS`, `CURRENCY`, `LINKS`, `ACTOR`, and `RICH_TEXT`.

**Section sources**
- [projection.rs:150-190](file://rust/crates/front-core/src/projection.rs#L150-L190)
- [record_fields.rs:280-679](file://rust/crates/front-core/src/record_fields.rs#L280-L679)

## Conclusion
Nudge’s field types framework is a layered model that separates definition, validation, storage, and rendering:

- `FieldMetadataType` defines the schema vocabulary.
- `FlatFieldMetadata` is the canonical persistent and wire shape.
- Builders enforce creation/update/delete safety, naming, mutability, and enum option integrity.
- Enum fields rely on independent validated options.
- The frontend interprets field metadata to support form editing, searchability, defaults, display formatting, and efficient GraphQL projection.

When designing rich records, prefer typed composite fields over raw JSON whenever predictable presentation and querying matter. Use enum fields for controlled vocabularies and keep relation definitions aligned with the target object’s label identifier strategy. Always run field and option definitions through the builder validation path before deployment to catch constraint violations early.