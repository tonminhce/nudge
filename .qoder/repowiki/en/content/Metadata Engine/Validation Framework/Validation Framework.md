# Validation Framework

<cite>
**Referenced Files in This Document**
- [validate.rs](file://rust/crates/server/src/metadata/validate.rs)
- [report.rs](file://rust/crates/server/src/metadata/builders/report.rs)
- [service.rs](file://rust/crates/server/src/metadata/api/service.rs)
- [handlers.rs](file://rust/crates/server/src/metadata/api/handlers.rs)
- [field.rs](file://rust/crates/server/src/metadata/builders/field.rs)
- [object.rs](file://rust/crates/server/src/metadata/builders/object.rs)
- [field_option.rs](file://rust/crates/server/src/metadata/builders/field_option.rs)
- [flat.rs](file://rust/crates/server/src/metadata/flat.rs)
- [enums.rs](file://rust/crates/server/src/metadata/flat/enums.rs)
- [validation_rule.rs](file://rust/crates/server/src/metadata/flat/validation_rule.rs)
- [maps.rs](file://rust/crates/server/src/metadata/flat/maps.rs)
- [rows.rs](file://rust/crates/server/src/metadata/flat/rows.rs)
- [actions.rs](file://rust/crates/server/src/metadata/actions.rs)
- [record.rs](file://rust/crates/server/src/validation/record.rs)
- [scalars.rs](file://rust/crates/server/src/validation/scalars.rs)
- [composites.rs](file://rust/crates/server/src/validation/composites.rs)
- [rules.rs](file://rust/crates/server/src/validation/rules.rs)
- [date.rs](file://rust/crates/server/src/validation/date.rs)
- [net.rs](file://rust/crates/server/src/validation/net.rs)
- [values.rs](file://rust/crates/server/src/validation/values.rs)
- [base.rs](file://rust/crates/server/src/query/runner/base.rs)
- [create.rs](file://rust/crates/server/src/query/runner/create.rs)
- [mutation.rs](file://rust/crates/server/src/query/runner/mutation.rs)
- [graphql.rs](file://rust/crates/server/src/query/entry/graphql.rs)
- [rest.rs](file://rust/crates/server/src/query/entry/rest.rs)
- [table_shape.rs](file://rust/crates/server/src/query/repository/table_shape.rs)
- [duplicates.rs](file://rust/crates/server/src/query/runner/duplicates.rs)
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
This document explains the validation framework that enforces data integrity across the metadata system. It covers three complementary layers:

- Metadata-level validation ensures object, field, option, index, search-field, and custom validation-rule definitions are well-formed before deployment. It validates cross-entity relationships, unique identifiers, label/image identifier compatibility, enum default-value consistency, and expression syntax.
- Schema-driven runtime record validation evaluates custom expressions against written records. Custom rules can read current and previous values, attached relations, computed dates, and selected utility functions. Failed evaluations and business violations produce structured errors instead of opaque database failures.
- Record-level value validation ensures actual data values conform to scalar constraints, composite structures, nullability, defaults, and relation-operation requirements.

The framework keeps internal diagnostics distinct from API-facing failure information and integrates into both metadata builds and mutation pipelines.

## Project Structure
Validation logic spans metadata build-time checks, schema-owned validation rules, record-level validators, and query runner execution points:

| Layer | Primary Responsibility | Key Sources |
| --- | --- | --- |
| Metadata orchestrator validation | Cross-entity validation during workspace migration builds | `metadata/validate.rs` |
| Metadata failure report model | Typed failures, summaries, and serialized API shapes | `metadata/builders/report.rs` |
| Builder-layer schema rules | Field naming, disabled action checks, option formatting | `metadata/builders/field.rs`, `object.rs`, `field_option.rs` |
| Flat model types | Enumerated field, object, option, index, and validation-rule shapes | `metadata/flat.rs`, `flat/enums.rs`, `flat/validation_rule.rs`, `flat/maps.rs`, `flat/rows.rs` |
| Custom validation-rule engine | Expression parsing, evaluation, relation attachment, and violation reporting | `validation/rules.rs` |
| Runtime record validator | Field-type dispatch, null/default/bulk handling | `validation/record.rs` |
| Scalar and primitive validators | Text, number, boolean, UUID, date/time, JSON, arrays | `validation/scalars.rs`, `date.rs`, `net.rs`, `values.rs` |
| Composite and domain validators | Emails, phones, full name, address, currency, actor, rich text, links, files | `validation/composites.rs` |
| Runner integration | Entry points for create/update mutations that invoke schema-driven rules | `query/runner/create.rs`, `query/runner/mutation.rs`, `query/runner/base.rs` |
| Transport wiring | GraphQL/REST handling for rule-violation codes | `query/entry/graphql.rs`, `query/entry/rest.rs` |
| Database shape and duplicates | Column layout, relation join behavior, duplicate discovery | `query/repository/table_shape.rs`, `query/runner/duplicates.rs` |

```mermaid
graph TB
  subgraph "Metadata Build-Time Validation"
    MV["Cross-entity metadata validation"]
    BR["Failure report model"]
    FB["Builder schema checks"]
    VRD["Custom validation-rule storage shape"]
  end

  subgraph "Schema-Driven Rule Engine"
    RULES["Expression parser & evaluator"]
    VIOL["Rule violation reporter"]
  end

  subgraph "Runtime Record Validation"
    RE["Record validator entry"]
    RS["Scalar validators"]
    RC["Composite validators"]
  end

  subgraph "Mutation Pipeline"
    CR["Create runner"]
    MU["Update mutation runner"]
    BS["Runner schema lookup"]
    TR["GraphQL/REST transport"]
  end

  MV --> BR
  FB --> MV
  VRD --> RULES
  RULES --> VIOL
  VIOL --> CR
  VIOL --> MU
  RE --> RS
  RE --> RC
  BS --> RULES
  TR --> VIOL
```

**Diagram sources**
- [validate.rs:1-120](file://rust/crates/server/src/metadata/validate.rs#L1-L120)
- [report.rs:1-120](file://rust/crates/server/src/metadata/builders/report.rs#L1-L120)
- [validation_rule.rs:1-52](file://rust/crates/server/src/metadata/flat/validation_rule.rs#L1-L52)
- [rules.rs:1-200](file://rust/crates/server/src/validation/rules.rs#L1-L200)
- [record.rs:1-120](file://rust/crates/server/src/validation/record.rs#L1-L120)
- [base.rs:60-90](file://rust/crates/server/src/query/runner/base.rs#L60-L90)
- [create.rs:120-232](file://rust/crates/server/src/query/runner/create.rs#L120-L232)
- [mutation.rs:180-611](file://rust/crates/server/src/query/runner/mutation.rs#L180-L611)

## Core Components

### Metadata Cross-Entity Validation
The metadata orchestrator performs transversal validation before applying changes. It inspects created or updated objects and fields, verifies identifier compatibility, checks default option validity, detects conflicts with existing universal identifiers, and computes which search-related entities need rebuilding.

Key responsibilities include:

- Validating label identifier and image identifier fields on objects against available field metadata.
- Enforcing that label identifiers are of supported, searchable, non-formula types.
- Verifying enum default values belong to defined option values and cannot be linked to deactivated options.
- Detecting universal identifier collisions between create actions and owned metadata.
- Tracking touched field and option actions to scope default-value validation.
- Computing affected search-field metadata when referenced fields are renamed.

Complexity characteristics:

- Universal identifier conflict detection iterates over all owned entities once and then over create actions, giving an approximate linear scan plus lookup cost proportional to the number of create actions.
- Default-value scanning groups option values by field and compares default strings; repeated scans are bounded by touched field identifiers.

**Section sources**
- [validate.rs:1-120](file://rust/crates/server/src/metadata/validate.rs#L1-L120)
- [validate.rs:201-320](file://rust/crates/server/src/metadata/validate.rs#L201-L320)
- [validate.rs:321-618](file://rust/crates/server/src/metadata/validate.rs#L321-L618)

### Custom Validation-Rule Storage Shape
Custom validation rules are persisted as flat metadata rows. A rule identifies its application, workspace, target object, optional associated error field, display properties, executable expression, arbitrary bindings, and active state.

Important fields:

- `id`, `universal_identifier`, `application_id`, `workspace_id` link the rule to workspace metadata.
- `object_metadata_id` binds the rule to one writable object.
- `error_field_metadata_id` optionally maps the rule’s failure to a visible field.
- `expression` contains the declarative validation formula.
- `bindings` supplies rule-specific configuration data.
- `message` provides the human-readable explanation returned on violation.
- `is_active` controls whether stored records are subject to the rule.

The storage type serializes with camelCase keys matching the wire format used by the rest of the system and exposes a default instance used for tests and fallbacks.

**Section sources**
- [validation_rule.rs:1-52](file://rust/crates/server/src/metadata/flat/validation_rule.rs#L1-L52)

### Failure Report Model for Metadata Builds
The metadata failure-report model provides machine-readable and serializable structures for metadata validation results.

| Structure | Purpose | Important Fields |
| --- | --- | --- |
| `FlatEntityValidationError` | One diagnostic item | code, message, optional user-friendly message, optional value |
| `FailedFlatEntityValidation` | Per-entity result | type, metadata_name, list of errors, minimal entity information |
| `OrchestratorFailureReport` | Aggregated result across entity types | grouped failures per metadata name |
| `MetadataValidationErrorResponse` | Public API shape | total-error summary and nested failure report |

Important implementation details:

- Report entries may include a human-readable `user_friendly_message` alongside a technical `message`.
- `OrchestratorFailureReport` aggregates errors by metadata name and supports merging and counting total failures.
- Tests confirm serialization matches expected camelCase API shapes such as `summary.totalErrors`, `type`, `errors`, `userFriendlyMessage`, and flat minimal entity snapshots.

**Section sources**
- [report.rs:1-120](file://rust/crates/server/src/metadata/builders/report.rs#L1-L120)

### Builder-Level Schema Rules
Several builder modules implement additional schema constraints invoked during metadata transformation.

- Field-name validation ensures generated or supplied names comply with naming requirements.
- Name availability checks prevent invalid reuse or conflicts among metadata entities.
- Option value and label formatting validate color codes, numeric labels, and option representations.
- Object builders check disabled permission-action flags and normalize or sanitize object metadata names.

These rules complement cross-entity validation and are usually evaluated before final metadata is persisted.

**Section sources**
- [field.rs:487-536](file://rust/crates/server/src/metadata/builders/field.rs#L487-L536)
- [field.rs:536-565](file://rust/crates/server/src/metadata/builders/field.rs#L536-L565)
- [field_option.rs:321-449](file://rust/crates/server/src/metadata/builders/field_option.rs#L321-L449)
- [object.rs:309-545](file://rust/crates/server/src/metadata/builders/object.rs#L309-L545)

### Runtime Record Validator Entry Points
Pre-expression record validation is exposed through functions that accept server-side `ObjectModel`, records, or raw `serde_json::Value` payloads.

Entry points:

- `validate_for_runner`: Validates batch records against a query runner model.
- `validate_record_for_runner`: Validates a single record map.
- `validate_data_for_runner`: Dispatches between object and array inputs.
- `validate_record_data`: Core function that dispatches per-field validation based on `FieldMetadataType`.

Validation flow:

1. The record field key is mapped to metadata, including special handling for relation join columns.
2. Nullability and required-default semantics are applied.
3. Each field is dispatched to its specific validator.
4. Relation fields enforce allowed operations such as connect, create, or disconnect.
5. Errors are wrapped into the runtime validation error type.

This layer runs at mutation time rather than at metadata-definition time and operates independently from the schema-driven custom rule engine.

**Section sources**
- [record.rs:1-120](file://rust/crates/server/src/validation/record.rs#L1-L120)
- [mod.rs:1-72](file://rust/crates/server/src/validation/mod.rs#L1-L72)

### Schema-Driven Custom Validation Rule Engine
The custom rule engine evaluates declarative expressions against records changed by create and update mutations. It does not replace scalar or composite validators; it adds a higher-level policy layer that can combine multiple fields, previous values, relations, and computations.

Core capabilities:

- Load rules from `RunnerSchema` for the target object.
- Skip evaluation when no rules exist or no records are being validated.
- Load the persisted IDs of affected records.
- Attach related many-to-one records declared in rule bindings.
- Parse each rule expression into an internal expression tree.
- Evaluate the expression against `now` and `previous`.
- Require boolean outcomes from rules.
- Collect either evaluation errors or validation violations.
- Return structured `RunnerError` responses with stable codes and extension data.

Evaluation limits:

- Up to 100 combined reported violations and evaluation errors are enforced to avoid unbounded error payloads.
- Expressions longer than 2000 characters are rejected early.
- Invalid arithmetic produces `Null` rather than throwing, allowing partial comparisons without failing unrelated rules.

The expression language is intentionally compact and self-contained. It is not intended to replace complex server functions.

**Section sources**
- [rules.rs:1-200](file://rust/crates/server/src/validation/rules.rs#L1-L200)

## Architecture Overview
The validation framework separates concerns by lifecycle phase, ownership, and trust boundary.

```mermaid
sequenceDiagram
  participant Client as "API client"
  participant Handler as "GraphQL/REST handler"
  participant Service as "Service and build pipeline"
  participant MetaValidator as "Metadata validator"
  participant Report as "Metadata failure report"
  participant Runner as "Query runner"
  participant RuleEngine as "Custom rule evaluator"

  Client->>Handler: "Submit metadata update"
  Handler->>Service: "Transpile and validate input"
  Service->>MetaValidator: "Run cross-entity validation"
  MetaValidator-->>Service: "Failure report or success"
  Service->>Report: "Build API error shape"
  Service-->>Handler: "Success or failure"

  Client->>Runner: "Mutate record"
  Runner->>Runner: "Field-level validation"
  Runner->>RuleEngine: "Evaluate custom rules after write"
  RuleEngine-->>Runner: "OK, violations, or evaluation failure"
  Runner-->>Client: "Mutation result or error"
```

**Diagram sources**
- [handlers.rs:185-210](file://rust/crates/server/src/metadata/api/handlers.rs#L185-L210)
- [service.rs:1-100](file://rust/crates/server/src/metadata/api/service.rs#L1-L100)
- [validate.rs:20-120](file://rust/crates/server/src/metadata/validate.rs#L20-L120)
- [report.rs:36-100](file://rust/crates/server/src/metadata/builders/report.rs#L36-L100)
- [mod.rs:40-72](file://rust/crates/server/src/validation/mod.rs#L40-L72)
- [rules.rs:37-151](file://rust/crates/server/src/validation/rules.rs#L37-L151)
- [create.rs:120-232](file://rust/crates/server/src/query/runner/create.rs#L120-L232)
- [mutation.rs:180-611](file://rust/crates/server/src/query/runner/mutation.rs#L180-L611)

## Detailed Component Analysis

### Metadata-Side Scalar and Structural Rules

#### Label and Image Identifier Validation
For each created or updated object metadata, the validator checks:

- Whether the declared label identifier field exists.
- Whether the label identifier type belongs to the allowed set: text, full name, or UUID.
- Whether the label identifier field is formula-based.
- Whether the field supports indexing/search where relevant.
- Whether the image identifier reference resolves to an existing field.

Error semantics:

- Missing references use codes indicating invalid object input.
- Incompatible or disallowed types produce a user-friendly message clarifying permitted label types.
- Formula fields are explicitly rejected as label identifiers because they do not provide stable writable identity values.

#### Field Default Value and Option Consistency
When fields or field options change, the validator:

- Tracks newly created or touched field identifiers.
- Collects option values and inactive option values.
- Determines whether a field is an enum and has a default value.
- Compares default values with active options, accounting for quoted defaults.
- Rejects defaults that reference undefined options.
- Rejects deactivation of any option still selected as the default.

This rule applies to both new fields and updates that change a default value, preventing accidental data loss caused by pointing defaults to removed or deactivated options.

#### Universal Identifier Uniqueness Across Entities
Every owned metadata entity contributes its universal identifier to a global map. For each create action carrying an explicit universal identifier:

- If it collides with an existing different entity, a failure is recorded.
- Collisions with an entity of the same metadata name are ignored because they can represent self-referencing ownership.
- The reported error includes the colliding owner and application identifier where available.

#### Search Vector Rebuild Targets
A helper identifies search-field metadata needing rebuild after field renames by linking renamed fields to their associated search fields. This helps the migration pipeline avoid unnecessary search reindexing while preserving correctness.

```mermaid
flowchart TD
  Start(["Metadata build request"]) --> LoadActions["Collect create/update/delete actions"]
  LoadActions --> CheckObjects["Validate label and image identifiers"]
  CheckObjects --> CheckDefaults["Validate enum defaults vs options"]
  CheckDefaults --> CheckIds["Check universal identifier uniqueness"]
  CheckIds --> ComputeSearchRebuild["Compute search vector rebuild targets"]
  ComputeSearchRebuild --> Aggregate["Aggregate failures"]
  Aggregate --> End(["Return report"])
```

**Diagram sources**
- [validate.rs:1-120](file://rust/crates/server/src/metadata/validate.rs#L1-L120)
- [validate.rs:201-320](file://rust/crates/server/src/metadata/validate.rs#L201-L320)
- [validate.rs:321-618](file://rust/crates/server/src/metadata/validate.rs#L321-L618)

**Section sources**
- [validate.rs:1-200](file://rust/crates/server/src/metadata/validate.rs#L1-L200)
- [validate.rs:201-320](file://rust/crates/server/src/metadata/validate.rs#L201-L320)
- [validate.rs:321-618](file://rust/crates/server/src/metadata/validate.rs#L321-L618)

### Custom Validation-Rule Evaluation Model

#### Rule Data and Field Mapping
`FlatValidationRule` is part of the flat metadata model and flows through rows and maps into `RunnerSchema`. The schema exposes them via `validation_rules_for_object(object_id)`, returning an empty slice when no rules exist.

An optional `error_field_metadata_id` can attach a rule failure to a specific field in the UI. Before attaching, the runner schema checks that the field still exists and is active. This prevents silent rule errors from being bound to deleted or disabled fields.

#### Relation Attachment
To evaluate rules that reference related records, the engine:

1. Reads root paths declared under `bindings`.
2. Ignores `previous` and `now` as relation roots.
3. Checks whether the root is a known relation in the object model.
4. Filters to one-directionally loaded many-to-one relations only.
5. Resolves referenced target IDs from join column names or relation field names.
6. Loads target records and excludes soft-deleted targets.
7. Inserts the resolved target record under the relation field name on each source record.

This means expressions can safely follow relation paths such as a customer field’s nested attributes rather than joining database tables directly at expression time.

#### Expression Language
Expression evaluation uses an internal tokenizer, parser, abstract expression tree, and evaluator. Supported constructs include:

- Literals: numbers, strings, booleans, null.
- Path access: dot-separated identifiers such as `field.nested.attr`.
- Arrays: `[a, b, c]`.
- Unary operators: `-`, `+`, `!`, `not`.
- Binary operators:
  - Logical: `or`, `and`, `&&`.
  - Comparison: `==`, `!=`, `<`, `<=`, `>`, `>=`.
  - Set membership: `in`.
  - String/array operators: `||`.
  - Arithmetic: `+`, `-`, `*`, `/`, `%`.

Function support:

- Truth and presence helpers: `isDefined`, `isEmpty`, `isNonEmptyString`, `arrayLength`, `length`.
- Numeric helpers: `abs`, `ceil`, `floor`, `round`, `trunc`.
- Text helpers: `includes`.
- Date helpers: `dateTrunc`, `datePart`, `dateDiff`, `dateAdd`, `isInRelativeDateRange`.

Special contexts:

- `now` returns the current timestamp expressed as an RFC3339 string at evaluation time.
- `previous` accesses the prior stored record and returns `Null` for create mutations where no prior row exists.
- Missing scalar fields return `Null`; missing boolean fields resolve to `false` to avoid unexpected true-y behavior.
- Unknown functions, wrong arity, malformed expressions, and non-boolean rule results become evaluation errors rather than business violations.

```mermaid
flowchart TD
  Input(["Rule expression + record + previous"]) --> Tokenize["Tokenize source text"]
  Tokenize --> Parse["Parse into expression tree"]
  Parse --> BindFields["Build field-type map"]
  Parse --> Evaluate["Evaluate with context"]
  BindFields --> Evaluate
  Evaluate --> Cast["Require boolean result"]
  Cast --> Decide{"Passed?"}
  Decide -->|No| Violation["Record validation violation"]
  Decide -->|Yes| Ok["Allow mutation"]
```

**Diagram sources**
- [rules.rs:180-520](file://rust/crates/server/src/validation/rules.rs#L180-L520)
- [rules.rs:560-740](file://rust/crates/server/src/validation/rules.rs#L560-L740)
- [rules.rs:800-940](file://rust/crates/server/src/validation/rules.rs#L800-L940)

**Section sources**
- [validation_rule.rs:1-52](file://rust/crates/server/src/metadata/flat/validation_rule.rs#L1-L52)
- [base.rs:60-90](file://rust/crates/server/src/query/runner/base.rs#L60-L90)
- [base.rs:436-449](file://rust/crates/server/src/query/runner/base.rs#L436-L449)
- [rules.rs:37-172](file://rust/crates/server/src/validation/rules.rs#L37-L172)
- [rules.rs:180-520](file://rust/crates/server/src/validation/rules.rs#L180-L520)
- [rules.rs:560-740](file://rust/crates/server/src/validation/rules.rs#L560-L740)
- [rules.rs:800-940](file://rust/crates/server/src/validation/rules.rs#L800-L940)

### Mutation Pipeline Integration

#### Create Mutations
Create runners run ordinary record validation first, normalize and resolve nested relations, inject actor and position fields, apply permissions, and persist inserts. After successful insertion, they:

- Observe whether the target object has validation rules.
- Map inserted IDs back to client input indices.
- Call `validate_written_records` with an empty previous-record map because creates have no prior row.

This order preserves fast structural validation while deferring potentially expensive custom-rule evaluation until data is safely stored.

**Section sources**
- [create.rs:54-120](file://rust/crates/server/src/query/runner/create.rs#L54-L120)
- [create.rs:120-232](file://rust/crates/server/src/query/runner/create.rs#L120-L232)

#### Update Mutations
Update mutations validate and normalize incoming data, resolve nested relation queries, enforce permissions, compute affected field locks and row-access conditions, and execute the update statement. Custom-rule evaluation is triggered when:

- The mutation kind is `FilteredMutationKind::Update`.
- The target object has at least one validation rule.

Before executing the mutation, the runner loads the previous stored records using the full column shape and passes those snapshots along with the newly written record IDs to `validate_written_records`. Updates may capture snapshots or lock candidate records for later auditing, but rule evaluation depends specifically on `validation_rules_for_object`, not snapshot or file-sync flags.

After the update returns affected IDs, the mutation runner invokes custom rule evaluation before checking row-level security constraints on the updated rows.

**Section sources**
- [mutation.rs:180-360](file://rust/crates/server/src/query/runner/mutation.rs#L180-L360)
- [mutation.rs:540-611](file://rust/crates/server/src/query/runner/mutation.rs#L540-L611)

### Error Reporting for Custom Validation Rules
Custom validation rules produce two distinct failure categories:

| Category | Trigger | Stable Code | Behavior |
| --- | --- | --- | --- |
| Evaluation failure | Malformed expression, unsupported function, arity mismatch, non-boolean result | `VALIDATION_RULE_EVALUATION_FAILED` | Returned immediately with an admin-oriented user-friendly message and detailed violation extensions |
| Business violation | Expression evaluated to `false` | `VALIDATION_RULE_VIOLATION` | Returns the deduplicated concatenated rule messages and structured `validationRuleViolations` |

Each `RecordValidationRuleViolation` includes:

- `ruleId`: the originating rule identifier.
- `message`: the rule’s stored message.
- `fieldMetadataId`: active error-field ID if provided.
- `recordId`: persisted record identifier.
- `inputIndex`: original client-side input index where available.

GraphQL and REST transports recognize these codes and treat them as normal application-level errors rather than generic database errors.

```mermaid
flowchart TD
  Run["Execute write mutation"] --> LoadRules["Load rule expressions"]
  LoadRules --> ParseAll["Parse all expressions"]
  ParseAll --> Scan["Scan records and rules"]
  Scan --> EvalOk{"Evaluation succeeded?"}
  EvalOk -->|No| EvalErr["VALIDATION_RULE_EVALUATION_FAILED"]
  EvalOk -->|Yes| Passed{"Boolean result true?"}
  Passed -->|Yes| Continue["Continue mutation"]
  Passed -->|No| Viol["VALIDATION_RULE_VIOLATION"]
```

**Diagram sources**
- [rules.rs:37-172](file://rust/crates/server/src/validation/rules.rs#L37-L172)
- [graphql.rs:393-408](file://rust/crates/server/src/query/entry/graphql.rs#L393-L408)
- [rest.rs:1610-1625](file://rust/crates/server/src/query/entry/rest.rs#L1610-L1625)

**Section sources**
- [rules.rs:100-172](file://rust/crates/server/src/validation/rules.rs#L100-L172)
- [graphql.rs:393-408](file://rust/crates/server/src/query/entry/graphql.rs#L393-L408)
- [rest.rs:1610-1625](file://rust/crates/server/src/query/entry/rest.rs#L1610-L1625)

### Existing Scalar and Domain-Specific Validation
Record-level validation still governs individual field formats and domains:

- Numeric validation rejects out-of-range, NaN, or improperly coerced values.
- Boolean validation accepts only `true`, `false`, or null.
- UUID validation enforces acceptable formats.
- Date validation matches accepted textual patterns.
- DateTime validation parses ISO-like timestamps.
- Email and phone validation inspect primary and auxiliary collections.
- Currency validation validates amount micro-units and related properties.
- Rich text, actors, addresses, links, and files validate domain schemas.

Custom validation rules operate above this layer. A successful scalar pass does not imply a custom rule will succeed, and vice versa.

**Section sources**
- [record.rs:1-200](file://rust/crates/server/src/validation/record.rs#L1-L200)
- [scalars.rs:1-120](file://rust/crates/server/src/validation/scalars.rs#L1-L120)
- [composites.rs:1-120](file://rust/crates/server/src/validation/composites.rs#L1-L120)
- [net.rs:1-100](file://rust/crates/server/src/validation/net.rs#L1-L100)
- [date.rs:1-60](file://rust/crates/server/src/validation/date.rs#L1-L60)

### Referential Integrity and Database Shape Integration
Database shape models influence mutation behavior and how validation data is attached:

- Relation shapes determine which fields load target IDs and whether they are treated as one-to-many or many-to-one relations.
- Many-to-one relations are eligible for rule-target attachment.
- Joined columns and field names are consulted depending on available record keys.
- Soft-deleted targets are excluded from attached relation data.
- Duplicate-detection utilities operate on business rules encoded in object metadata separately from custom rule expressions.

This means custom rule evaluation works with normalized runtime records, not direct SQL joins, while relation shape metadata determines which related records are safe to materialize.

**Section sources**
- [rules.rs:173-260](file://rust/crates/server/src/validation/rules.rs#L173-L260)
- [table_shape.rs:1-120](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L120)
- [duplicates.rs:1-100](file://rust/crates/server/src/query/runner/duplicates.rs#L1-L100)

### Metadata Change Lifecycle Integration
Validation now participates in two stages:

1. **Metadata definition lifecycle**: Objects, fields, options, and other schema components are validated before persistence. Custom validation-rule storage follows the shared flat metadata schema.
2. **Mutation lifecycle**: Records are validated structurally and typed, then custom rules are evaluated against committed writes.

For create operations, custom rules run after insert completion. For update operations, custom rules run after the update statement succeeds, using previously stored records as comparison context.

```mermaid
sequenceDiagram
  participant H as "Handler"
  participant S as "Service"
  participant B as "Builders"
  participant V as "Cross-entity validator"
  participant R as "Failure report"
  participant C as "Create runner"
  participant M as "Update runner"
  participant U as "Rule engine"

  H->>S: "Submit metadata mutation"
  S->>B: "Build operation matrix"
  B->>S: "Computed create/update/delete"
  S->>V: "Run cross_entity_transversal_validation"
  V->>R: "Push metadata failures"
  R-->>H: "Serialized metadata error"

  C->>U: "Evaluate rule expressions after create"
  M->>U: "Evaluate rule expressions after update"
```

**Diagram sources**
- [service.rs:100-260](file://rust/crates/server/src/metadata/api/service.rs#L100-L260)
- [handlers.rs:185-210](file://rust/crates/server/src/metadata/api/handlers.rs#L185-L210)
- [report.rs:36-100](file://rust/crates/server/src/metadata/builders/report.rs#L36-L100)
- [validate.rs:20-120](file://rust/crates/server/src/metadata/validate.rs#L20-L120)
- [create.rs:120-232](file://rust/crates/server/src/query/runner/create.rs#L120-L232)
- [mutation.rs:180-611](file://rust/crates/server/src/query/runner/mutation.rs#L180-L611)

**Section sources**
- [handlers.rs:185-210](file://rust/crates/server/src/metadata/api/handlers.rs#L185-L210)
- [service.rs:100-260](file://rust/crates/server/src/metadata/api/service.rs#L100-L260)
- [flat.rs:1-80](file://rust/crates/server/src/metadata/flat.rs#L1-L80)

## Dependency Analysis
Validation depends on strongly typed flat models, runner schema lookups, and stable transport-level error codes.

```mermaid
classDiagram
  class OrchestratorFailureReport {
    +by_metadata_name
    +push_all()
    +merge()
    +total_errors()
    +failures_for()
  }

  class FailedFlatEntityValidation {
    +validation_type
    +metadata_name
    +errors
    +flat_entity_minimal_information
  }

  class FlatEntityValidationError {
    +code
    +message
    +user_friendly_message
    +value
  }

  class FlatValidationRule {
    +id
    +universal_identifier
    +object_metadata_id
    +expression
    +bindings
    +message
    +is_active
  }

  class RecordValidationRuleViolation {
    +rule_id
    +message
    +field_metadata_id
    +record_id
    +input_index
  }

  class RunnerSchema {
    +validation_rules_for_object()
  }

  class MetadataName {
    +as_str()
    +parse()
  }

  class FieldMetadataType
  class TableShape
  class DuplicateDetection

  OrchestratorFailureReport --> FailedFlatEntityValidation : "contains"
  FailedFlatEntityValidation --> FlatEntityValidationError : "contains"
  OrchestratorFailureReport --> MetadataName : "grouped by"
  FlatValidationRule --> RunnerSchema : "loaded by"
  RecordValidationRuleViolation --> FlatValidationRule : "originates from"
  FieldMetadataType --> TableShape : "shapes columns"
  TableShape --> DuplicateDetection : "supports relation rows"
```

**Diagram sources**
- [report.rs:1-100](file://rust/crates/server/src/metadata/builders/report.rs#L1-L100)
- [actions.rs:1-180](file://rust/crates/server/src/metadata/actions.rs#L1-L180)
- [validation_rule.rs:1-52](file://rust/crates/server/src/metadata/flat/validation_rule.rs#L1-L52)
- [rules.rs:1-40](file://rust/crates/server/src/validation/rules.rs#L1-L40)
- [base.rs:60-90](file://rust/crates/server/src/query/runner/base.rs#L60-L90)
- [table_shape.rs:1-80](file://rust/crates/server/src/query/repository/table_shape.rs#L1-L80)
- [duplicates.rs:1-60](file://rust/crates/server/src/query/runner/duplicates.rs#L1-L60)

Coupling notes:

- `metadata/validate.rs` couples cross-entity business rules to the shared flat model and failure report model.
- `validation/rules.rs` couples declarative expressions to `FieldMetadataType`, stored records, relation shape knowledge, and `RunnerSchema`.
- Old scalar/composite/runtime record validation remains coupled through the common `ValidationError` and mutation entry points.
- Runner integration is deliberately narrow: `create.rs` and `mutation.rs` call the validation entry point without implementing rule parsing or evaluation.
- Database-shape knowledge is intentionally separated from runtime record validation logic.
- Custom rules depend on flat metadata loading but do not construct SQL joins, keeping evaluation independent from query compilation.

Potential circular dependencies are avoided by keeping metadata-level build validation separate from runtime record validation and rule evaluation.

## Performance Considerations

### Metadata Build Validation
- Cross-entity scans iterate once per entity category, making them approximately linear in the size of the workspace metadata snapshot.
- Universal identifier collision detection uses a hash map, offering constant-time lookups per candidate create action.
- Default-value validation limits scanning to touched fields and precomputes option sets per field.

Recommendations:

- Avoid repeating expensive option set materialization; reuse computed maps where possible.
- Keep the set of universally scoped metadata entities bounded, especially in large workspaces.
- Separate unrelated validations so early failures can short-circuit later phases.

### Schema-Driven Rule Evaluation
- No-op when an object has no rules or no record IDs.
- Relations attached for rule evaluation are limited to one-to-many relations in bindings.
- Only many-to-one relation targets are eagerly loaded and attached.
- Expression parsing happens once per rule and is reused across records.
- Evaluation is capped at 100 combined failures to bound payload size.

Recommendations:

- Keep rule expressions focused on necessary fields to minimize binding resolution.
- Prefer field-level validators for simple scalar constraints; reserve custom rules for cross-field or cross-record policies.
- Avoid overly broad relations in rule bindings when most records lack referenced targets.
- Split frequently evaluated business rules into separate rules so failures remain localized and debuggable.

### Runtime Record Validation
- Field dispatch is O(n) over record fields, with most field validators performing constant-time checks.
- Composite validators such as emails and phones may iterate nested arrays or object entries.
- JSON parsing in raw JSON validation incurs deserialization overhead per field.

Recommendations:

- Validate required fields first to fail fast on structural problems.
- Defer expensive parsing or remote-dependent checks until necessary.
- Batch-validate arrays with shared option sets where feasible.

## Troubleshooting Guide

### Common Metadata Validation Issues

| Symptom | Likely Cause | Resolution |
| --- | --- | --- |
| Object fails with label identifier error | Label identifier references a missing or invalid field type | Ensure the field exists, is searchable, and is not a formula. Use UUID, text, or full-name fields. |
| Object fails with image identifier error | Image identifier field reference is missing | Assign an existing field as the image identifier, or remove the reference. |
| Field creation or update reports invalid enum default | Default value does not match an active option | Create the missing option or adjust the default value to match an existing option. |
| Deprecation or inactivation fails | Default option was deactivated | Restore the option or set another active option as the default. |
| Cross-entity uniqueness error | Two different entities share the same universal identifier | Choose a distinct universal identifier for one of the entities. |

### Common Custom Rule Issues

| Symptom | Likely Cause | Resolution |
| --- | --- | --- |
| Rule evaluates with a syntax error | Expression violates parser rules or reaches end-of-token unexpectedly | Simplify literal quoting, parentheses, arrays, or path segments. |
| Rule reports unknown operator or function | Unsupported expression token is used | Replace with a supported operator or built-in function. |
| Rule throws `VALIDATION_RULE_EVALUATION_FAILED` | Function argument count, non-boolean result, invalid date, or malformed path | Inspect `validationRuleViolations` for the offending rule ID and ensure expressions return booleans. |
| Rule fails only on creates | Previous records are absent for new rows | Use conditional logic for `previous` paths or guard evaluation around required prior fields. |
| Rule fails against relation fields | Binding root is not a loaded many-to-one relation | Add the root path to rule bindings and ensure it maps to a valid many-to-one relation. |
| Rule shows no visible field error | Error field reference was removed or deactivated | Set `errorFieldMetadataId` to an active field, or leave it unset for object-level failures. |

### Common Runtime Record Validation Issues

| Symptom | Likely Cause | Resolution |
| --- | --- | --- |
| Numeric field reports an invalid number | Value is out of range, NaN, or improperly coerced | Supply a finite JavaScript-style number or coerce safely. |
| Boolean field rejects true/false mixed with other types | Non-boolean or non-null value received | Convert booleans to JSON `true`/`false` or null. |
| UUID field is invalid | Format, version, or variant mismatch | Provide a valid RFC 4122-compatible string. |
| Date field error mentions expected format | Input does not match accepted patterns | Supply a date string using an accepted format. |
| Date-time field parsing fails | Timestamp is not a supported format | Supply an ISO-like timestamp including timezone representation. |
| Relation field requires operation | Mutation did not include connect, create, or disconnect | Wrap relation writes in the required nested operation object. |
| One-to-many relation write fails | Write attempted on one-to-many target | Use relation-oriented mutations rather than direct scalar writes. |

### Error Diagnosis Workflow

1. Identify whether the failure comes from metadata build validation, record-level validation, or custom rule evaluation.
2. For metadata failures, locate `FailedFlatEntityValidation`, its `validation_type`, and the inner `FlatEntityValidationError` list.
3. For runtime scalar/composite validation errors, examine the field mapping and validator code.
4. For custom rule errors, inspect the `VALIDATION_RULE_EVALUATION_FAILED` or `VALIDATION_RULE_VIOLATION` payload.
5. Use `ruleId` to identify the originating rule, `message` to understand the business explanation, and `inputIndex` to map back to the original request row.
6. Confirm that the error field ID, if set, still exists and is active on the target object.

**Section sources**
- [report.rs:1-120](file://rust/crates/server/src/metadata/builders/report.rs#L1-L120)
- [validate.rs:201-618](file://rust/crates/server/src/metadata/validate.rs#L201-L618)
- [rules.rs:100-172](file://rust/crates/server/src/validation/rules.rs#L100-L172)
- [record.rs:1-200](file://rust/crates/server/src/validation/record.rs#L1-L200)

## Conclusion
Nudge’s validation framework combines three complementary integrity layers:

- Deployment-time metadata validation catches ill-formed definitions, unstable identifier choices, option-default inconsistencies, and global uniqueness errors before they reach production workspace state.
- Schema-driven custom validation rules let applications express cross-field and cross-record business policies as reusable, serializable expressions. Failures are reported as structured violations or evaluation errors with actionable codes.
- Runtime record validation guarantees individual values satisfy declared types, domain constraints, nullability, defaults, and relation-operation requirements.

Together, these layers prevent schema defects, ambiguous business-data failures, and inconsistent records from entering the system. Future extensibility should preserve clear boundaries: keep scalar and composite validators focused on field typing, grow custom rule expressions cautiously, retain stable error codes, and continue reporting enough context for operators and developers to diagnose failures quickly.