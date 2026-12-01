# Live Record Validation Harness

<cite>
**Referenced Files in This Document**  
- [record-validation-live.py](file://rust/tools/record-validation-live.py)
- [ts_value_loader.py](file://rust/tools/ts_value_loader.py)
- [FEATURE-PARITY.md](file://rust/FEATURE-PARITY.md)
</cite>

## Table of Contents

1. [Introduction](#introduction)
2. [Purpose and Scope](#purpose-and-scope)
3. [Architecture Overview](#architecture-overview)
4. [Configuration](#configuration)
5. [Validation Phases](#validation-phases)
6. [Field Types and Data Boundaries](#field-types-and-data-boundaries)
7. [Runtime Field Validation Rules](#runtime-field-validation-rules)
8. [Custom Validation Rule Verification](#custom-validation-rule-verification)
9. [Evidence Model](#evidence-model)
10. [Execution Flow](#execution-flow)
11. [Integration with the Parity Toolchain](#integration-with-the-parity-toolchain)
12. [Operational Requirements](#operational-requirements)
13. [Troubleshooting Guide](#troubleshooting-guide)
14. [Performance and Safety Characteristics](#performance-and-safety-characteristics)
15. [Conclusion](#conclusion)

## Introduction

`rust/tools/record-validation-live.py` is an end-to-end live test harness for Nudge’s runtime field validation rules. Instead of merely compiling metadata or inspecting query plans, it starts a running backend and exercises actual create, update, read-back, delete, REST, and GraphQL flows against fields that exist on real objects in a target workspace database.

Its central goal is to make rule enforcement observable: invalid inputs must be rejected before they can persist, valid inputs must round-trip through GraphQL and REST, and custom validation rules must reject violating records without leaving residual state. It validates number and phone boundary values explicitly, but its scope covers many more scalar, composite, relation, and option-backed field types.

The harness is part of the broader parity effort described in `FEATURE-PARITY.md`. It focuses on wave 6 coverage for record field validation rather than general UI automation.

**Section sources**  
- [record-validation-live.py:1-33](file://rust/tools/record-validation-live.py#L1-L33)
- [FEATURE-PARITY.md:175-181](file://rust/FEATURE-PARITY.md#L175-L181)

## Purpose and Scope

| Area | What the harness verifies |
|---|---|
| GraphQL create/update | Backend rejects malformed values and persists well-formed ones. |
| GraphQL read-back | Values returned by selection queries match what was sent. |
| REST create/read/update/delete | Same data contract holds outside GraphQL. |
| Scalar boundaries | Number extremes, numeric strings, UUIDs, dates, timestamps, positions, boolean variants, text length. |
| Composite values | Address, currency, emails, links, full name, actor, files array, rich text, raw JSON. |
| Option-backed fields | Select, MultiSelect, and Rating are validated against stored options or generated probe options. |
| Relation targets | Relations resolve to company IDs when configured as company-only round-trips. |
| Custom validation rules | The harness injects a temporary `person.jobTitle` rule and asserts rejection semantics. |
| Error contract | GraphQL uses a user-facing code hierarchy; REST exposes status codes, messages, and violation identifiers. |
| Cleanup invariant | Rejected records do not remain behind after failures. |

This makes the harness especially useful during reference-to-Nudge migration work when developers need confirmation that schema rules, metadata definitions, GraphQL resolvers, REST handlers, and persistence behavior are consistent with the current implementation.

**Section sources**  
- [record-validation-live.py:161-270](file://rust/tools/record-validation-live.py#L161-L270)
- [record-validation-live.py:465-587](file://rust/tools/record-validation-live.py#L465-L587)
- [record-validation-live.py:780-904](file://rust/tools/record-validation-live.py#L780-L904)

## Architecture Overview

```mermaid
flowchart TB
    Runner["Python Harness<br/>record-validation-live.py"]
    Login["Auth Token Flow<br/>login-token + tokens"]
    PSQL["PostgreSQL via Docker<br/>core.objectMetadata, core.fieldMetadata,<br/>core.fieldMetadataOption, core.validationRule,<br/>core.workspace, workspace.person"]
    MetadataAPI["Nudge /metadata GraphQL<br/>CreateValidationProbe/DeleteValidationProbe/createOneField/deleteOneField"]
    AppGraphQL["Nudge /graphql<br/>createPerson/company<br/>update*<br/>destroy*<br/>person/company filter"]
    RestAPI["Nude /rest<br/>POST/PATCH/GET/DELETE"]
    Database["PostgreSQL"]

    Runner --> Login
    Runner --> MetadataAPI
    Runner --> AppGraphQL
    Runner --> RestAPI
    Runner --> PSQL
    PSQL --> Database
```

At a high level:

1. The runner loads test state from a JSON file and authenticates against the backend.
2. It reads object and field metadata through direct SQL because field discovery is tightly tied to the workspace being tested.
3. It creates missing probe fields and custom validation rules through the metadata GraphQL API.
4. It drives application mutations, reads, and deletions over both GraphQL and REST.
5. It inspects the PostgreSQL workspace schema to enforce cleanliness and avoid accidental cleanup against the shared reference database.
6. It prints structured JSON evidence describing which field types were exercised and whether each phase passed.

```mermaid
sequenceDiagram
    participant Harness as "Harness"
    participant Auth as "Authentication"
    participant Metadata as "Metadata API"
    participant App as "App GraphQL/REST"
    participant DB as "PostgreSQL"

    Harness->>Auth: POST login-token + POST tokens
    Auth-->>Harness: Access token
    Harness->>DB: Read object and field metadata
    DB-->>Harness: Field rows
    Harness->>Metadata: Create validation probe fields
    Metadata->>DB: Persist field definitions
    Harness->>App: Create/update/read/delete records
    App->>DB: Apply runtime validation and persistence
    DB-->>App: Persistence result
    App-->>Harness: Response body or error payload
    Harness->>DB: Verify cleanup after failed rule
```

**Diagram sources**  
- [record-validation-live.py:35-103](file://rust/tools/record-validation-live.py#L35-L103)
- [record-validation-live.py:120-183](file://rust/tools/record-validation-live.py#L120-L183)
- [record-validation-live.py:780-904](file://rust/tools/record-validation-live.py#L780-L904)

## Configuration

The harness derives almost all external state from environment variables:

| Variable | Default | Meaning |
|---|---:|---|
| `NUDGE_RECORD_VALIDATION_BASE_URL` | `http://127.0.0.1:3012` | Base URL for `/graphql`, `/metadata`, `/auth`, and `/rest` endpoints. |
| `NUDGE_RECORD_VALIDATION_DB_CONTAINER` | `infra-db-1` | Docker container name used to execute `psql`. |
| `NUDGE_RECORD_VALIDATION_DB_NAME` | Empty string | Isolated target database name; non-empty is required for SQL execution. |
| `NUDGE_RECORD_PARITY_STATE` | `/tmp/nudge-record-parity-state.json` | Path to the persisted test state containing credentials, workspace ID, and related IDs. |

The state file supplies email, password, workspace identifier, company identifiers, and any other fixtures needed to authenticate and identify existing object graph relationships.

Important operational constraints are explicit:

- When `NUDGE_RECORD_VALIDATION_DB_NAME` is empty, direct database access raises an error.
- When the database name equals `twenty_ref`, the harness refuses to run.
- Only one workspace and its associated objects are exercised per process invocation.

**Section sources**  
- [record-validation-live.py:7-20](file://rust/tools/record-validation-live.py#L7-L20)
- [record-validation-live.py:95-103](file://rust/tools/record-validation-live.py#L95-L103)
- [record-validation-live.py:874-877](file://rust/tools/record-validation-live.py#L874-L877)

## Validation Phases

### Phase 1: Authentication and Field Discovery

The harness logs in through the backend’s two-step login flow, exchanging `login-token` for an access token. That token is then attached to subsequent GraphQL and REST requests.

After authentication it queries the live workspace’s object and field metadata:

- Object singular names, identifiers, and workspace membership.
- Field identifiers, universal identifiers, names, types, system-side-effect flags, options, settings, and relation target IDs.
- Stored `fieldMetadataOption` rows when available; otherwise embedded list or dictionary options.

Fields discovered here determine what the rest of the harness can exercise. If a required field type does not already exist on known round-trip objects, the harness may create probe fields.

```mermaid
flowchart TD
    Start(["Startup"]) --> LoadState["Load parity state JSON"]
    LoadState --> Authenticate["Exchange login token for access token"]
    Authenticate --> ConnectDB["Connect to isolated Postgres"]
    ConnectDB --> LoadFields["Query object and field metadata"]
    LoadFields --> MissingTypes{"Missing required types?"}
    MissingTypes -->|No| ProbeTypes{"Missing round-trip probe types?"}
    MissingTypes -->|Yes| Fail["Fail fast except DATE/MULTI_SELECT/RATING"]
    ProbeTypes -->|No| ValidateInvalid["Run invalid-input checks"]
    ProbeTypes -->|Yes| CreateProbes["Create probe fields through metadata API"]
    CreateProbes --> ReloadFields["Reload live fields"]
    ReloadFields --> ValidateInvalid
```

**Diagram sources**  
- [record-validation-live.py:874-904](file://rust/tools/record-validation-live.py#L874-L904)
- [record-validation-live.py:105-159](file://rust/tools/record-validation-live.py#L105-L159)
- [record-validation-live.py:201-244](file://rust/tools/record-validation-live.py#L201-L244)

**Section sources**  
- [record-validation-live.py:83-159](file://rust/tools/record-validation-live.py#L83-L159)
- [record-validation-live.py:874-904](file://rust/tools/record-validation-live.py#L874-L904)

### Phase 2: Invalid Input Enforcement

For every field type tracked by the harness, it attempts to insert a single invalid value into an existing object field using GraphQL. Expected outcome:

- The response contains at least one error.
- The error carries extensions with code `BAD_USER_INPUT` and subcode `INVALID_ARGS_DATA`.
- A user-friendly message is present.
- The field name appears in the error message.

This confirms that runtime field validation occurs at the GraphQL layer and returns structured user-facing diagnostics rather than silently accepting malformed data.

### Phase 3: Valid Field Acceptance

The harness also validates that legitimate values are not accidentally rejected by overly strict or misapplied validation logic. For reachable field types, it constructs a valid value, issues an update mutation targeting a nonexistent ID, and asserts that no `INVALID_ARGS_DATA` subcode is returned. This branch intentionally accepts normal application errors while guarding against false positives caused by rejecting valid field formats.

### Phase 4: GraphQL Round-Trip Validation

For selected scalar and composite types—including NUMBER, NUMERIC, SELECT, UUID, ARRAY, BOOLEAN, RAW_JSON, RICH_TEXT, ACTOR, POSITION, and DATE_TIME—the harness performs a complete create → read → update → read cycle:

1. Build a minimal record including the object’s canonical name field.
2. Insert the field under test.
3. Read back the same field and assert identity.
4. Replace the value with an alternate representation.
5. Update and read again to confirm persistence changed the value.
6. Delete the created record.

Relation targets that point to a company object are accepted as-is; relation targets pointing elsewhere are treated cautiously depending on the configuration passed to round-trip filtering.

### Phase 5: REST Invariant Validation

The harness sends invalid payloads directly to the REST layer and expects HTTP 400 responses whose body includes:

- A `messages` list.
- The offending field name within those messages.

It asserts that every invalid field type covered by the harness is exercised. This prevents regression where GraphQL validation improves but REST remains inconsistent.

### Phase 6: REST Round-Trip Validation

Again for supported round-trip candidates, the harness:

1. POSTs a record with a valid field value.
2. Reads the record by ID.
3. Validates flat relation ID columns when applicable.
4. PATCHes an alternate value.
5. Reads the updated record.
6. Deletes the record.

### Phase 7: Custom Validation Rule Verification

The harness creates a one-off validation rule for `person.jobTitle` that rejects records whose job title equals a chosen trigger value. It then verifies:

- GraphQL returns a structured validation rule violation rather than a generic user input error.
- REST rejects with HTTP 400.
- The REST rejection has the expected code, message, violation identity, and field association.
- No persisted record survives either rejection path.
- The injected validation rule is deleted after testing.

**Section sources**  
- [record-validation-live.py:465-587](file://rust/tools/record-validation-live.py#L465-L587)
- [record-validation-live.py:589-690](file://rust/tools/record-validation-live.py#L589-L690)
- [record-validation-live.py:692-779](file://rust/tools/record-validation-live.py#L692-L779)
- [record-validation-live.py:780-904](file://rust/tools/record-validation-live.py#L780-L904)

## Field Types and Data Boundaries

The harness maintains a comprehensive mapping between unsupported invalid payloads and expected successful payloads. Representative boundary cases include:

| Field Type | Invalid Value Semantics | Valid Boundary Emphasis |
|---|---|---|
| `NUMBER` | Non-number string | Largest representable finite float near machine limits. |
| `NUMERIC` | Non-number string | Decimal-like string value. |
| `PHONES` | Numeric placeholder instead of phone structure | International-formatted primary phone number. |
| `SELECT` | Arbitrary string | First stored option value. |
| `MULTI_SELECT` | Invalid option label list | Subset of stored option values. |
| `RATING` | Arbitrary label | First stored rating option. |
| `TEXT` | Integer | Maximum-length valid text content. |
| `UUID` | Non-UUID string | Randomly generated valid UUID. |
| `BOOLEAN` | String boolean instead of native boolean | Native true value. |
| `CURRENCY` | Invalid ISO-style currency code | Micro amount with recognized currency code. |
| `EMAILS` | Invalid email string | Structured email object with primary address. |
| `DATE` | Invalid date string | Fixed date literal. |
| `DATE_TIME` | Invalid datetime string | ISO-aware timestamp. |
| `FILES` | Scalar integer | File records limited by the field’s settings. |
| `RELATION`, `MORPH_RELATION` | Invalid relation reference | Connection object targeting an allowed company. |
| `RAW_JSON` | Primitive scalar | Arbitrary serializable object. |

Option-backed fields resolve their valid values from either:

1. Stored metadata option rows for the field, ordered by position and universal identifier, or
2. Embedded options provided through `createTestField` for newly generated probes.

If a field requires options but none are available, the harness fails loudly rather than hiding the gap behind a silent skip.

**Section sources**  
- [record-validation-live.py:25-41](file://rust/tools/record-validation-live.py#L25-L41)
- [record-validation-live.py:140-159](file://rust/tools/record-validation-live.py#L140-L159)
- [record-validation-live.py:175-244](file://rust/tools/record-validation-live.py#L175-L244)
- [record-validation-live.py:317-338](file://rust/tools/record-validation-live.py#L317-L338)

## Runtime Field Validation Rules

The harness does not implement validation itself. Instead, it drives the backend’s runtime validation through live requests. Its expectations encode what correctness should look like across interfaces:

- Scalar type mismatches raise GraphQL `BAD_USER_INPUT` with `INVALID_ARGS_DATA`.
- Option-backed fields require a value present in the effective option set.
- REST rejects invalid field shapes with HTTP 400 and a human-readable message containing the field name.
- Custom validation rules attach structured violations rather than collapsing into generic validation failures.
- Validation rejections are clean: no partially written record is left behind.

This distinction matters: tests must reflect the runtime validation surface rather than the internal representation. For example, a relation field may arrive as a nested `connect` object but appear flattened as an ID column in some read responses. The harness accounts for that contract difference.

```mermaid
flowchart TD
    Input["Client Request<br/>GraphQL/REST"]
    Validator["Backend Field Validator"]
    OptionValidator["Option Set Validator"]
    RuleEvaluator["Custom Validation Rule Evaluator"]
    Persist["Persistence Layer"]
    Output["Response or Error"]

    Input --> Validator
    Validator -->|Scalar/type mismatch| Output
    Validator --> OptionsCheck{"Has options?"}
    OptionsCheck -->|Yes| OptionValidator
    OptionsCheck -->|No| RuleEvaluator
    OptionValidator -->|Invalid option| Output
    OptionValidator --> RuleEvaluator
    RuleEvaluator -->|Violated| Output
    RuleEvaluator -->|Valid| Persist
    Persist --> Output
```

**Diagram sources**  
- [record-validation-live.py:589-630](file://rust/tools/record-validation-live.py#L589-L630)
- [record-validation-live.py:722-752](file://rust/tools/record-validation-live.py#L722-L752)
- [record-validation-live.py:780-904](file://rust/tools/record-validation-live.py#L780-L904)

**Section sources**  
- [record-validation-live.py:465-587](file://rust/tools/record-validation-live.py#L465-L587)
- [record-validation-live.py:692-779](file://rust/tools/record-validation-live.py#L692-L779)
- [record-validation-live.py:780-904](file://rust/tools/record-validation-live.py#L780-L904)

## Custom Validation Rule Verification

The harness seeds a temporary `validationRule` row by executing SQL directly. This design choice reflects the complexity of constructing a fully typed mutation through GraphQL or REST alone. It selects the `person` object and its `jobTitle` field from the live workspace, then inserts a rule with:

- A generated rule UUID.
- An expression rejecting records where job title equals `RuleTrip`.
- A binding referencing the selected field’s universal identifier.
- A fixed failure message.
- Active status.

When testing, the harness creates a new `person` record with the triggering job title and asserts:

- GraphQL rejects the creation attempt.
- The error extension identifies `VALIDATION_RULE_VIOLATION`.
- The violation includes the correct rule ID, field metadata ID, input index, and message.
- REST rejects the same scenario with matching code, message, and violation identity.
- No record with the test-generated name is found in the target schema.
- Generated records are destroyed even when intermediate assertions fail.

Crucially, the harness does not assume ownership over arbitrary pre-existing person rows. After deletion paths run, it scans only rows whose first and last name match the harness-specific marker pattern.

```mermaid
flowchart TD
    Seed["Seed Custom Validation Rule<br/>via psql"]
    CreateAttempt["Create person with forbidden job title"]
    GraphQLResult{"GraphQL error?"}
    RESTAttempt["REST create with forbidden job title"]
    CheckDB["Check no residual record in workspace schema"]
    Cleanup["Delete generated records and rule"]

    Seed --> CreateAttempt
    CreateAttempt --> GraphQLResult
    GraphQLResult -->|No| FailGraphQL["Assert rule did not allow failing record"]
    GraphQLResult -->|Yes| RESTAttempt
    RESTAttempt --> CheckDB
    CheckDB --> Cleanup
```

**Diagram sources**  
- [record-validation-live.py:780-831](file://rust/tools/record-validation-live.py#L780-L831)
- [record-validation-live.py:833-904](file://rust/tools/record-validation-live.py#L833-L904)

**Section sources**  
- [record-validation-live.py:780-831](file://rust/tools/record-validation-live.py#L780-L831)
- [record-validation-live.py:833-904](file://rust/tools/record-validation-live.py#L833-L904)

## Evidence Model

The harness emits structured JSON evidence through standard output at the end of `main()`. The shape is deliberately stable enough to drive automated comparison:

| Field | Meaning |
|---|---|
| `invalidFieldTypes` | GraphQL field type categories rejected with the expected validation error structure. |
| `acceptedFieldTypes` | Field categories accepted as valid during write validation. |
| `graphqlRoundTrip` | Mapping from field type to operation result: either `persisted` or `updated`. |
| `customRule` | Status of the injected custom rule validation, currently `"passed"` when assertions pass. |
| `restInvalidFieldTypes` | REST-rejected field type categories. |
| `restRoundTrip` | Mapping from field type to operation result for REST create/update/read/delete cycles. |
| `restCustomRule` | REST custom rule status, currently `"passed"` when assertions pass. |

Because the harness prints this map after all phases have completed successfully, reviewers and CI scripts can diff versions across references or compare a new build against a baseline.

Note that the current implementation focuses on standard output; repository snapshots of generated fixtures referenced by other parity tools follow different naming conventions and artifact locations. This harness’s immediate evidence is process output rather than standalone JSON fixture files unless another orchestrator writes them elsewhere.

**Section sources**  
- [record-validation-live.py:892-903](file://rust/tools/record-validation-live.py#L892-L903)

## Execution Flow

```mermaid
flowchart TD
    Main["main()"]
    LoadState["Load STATE_PATH JSON"]
    Login["login()"]
    IsolateDB["Reject shared or missing database"]
    LoadFields["load_fields()"]
    SeedRule["seed_custom_rule()"]
    CreateProbes["create_test_field()"]
    ReloadFields["load_fields()"]
    InvalidChecks["check_invalid_fields()"]
    ValidChecks["check_valid_fields()"]
    GraphQLRT["check_graphql_round_trip()"]
    CustomRule["check_custom_rule()"]
    RESTInvalid["check_rest_invalid_fields()"]
    RESTRT["check_rest_round_trip()"]
    RESTRule["check_rest_custom_rule()"]
    Report["Print structured evidence"]
    Cleanup["delete_custom_rule(), delete_test_field()"]

    Main --> LoadState --> Login --> IsolateDB --> LoadFields --> SeedRule --> CreateProbes --> ReloadFields
    ReloadFields --> InvalidChecks --> ValidChecks --> GraphQLRT --> CustomRule --> RESTInvalid --> RESTRT --> RESTRule --> Report --> Cleanup
```

**Diagram sources**  
- [record-validation-live.py:874-939](file://rust/tools/record-validation-live.py#L874-L939)

Key sequencing properties:

- Authentication precedes every service call.
- Metadata changes (probe fields, custom rule) happen before payload validation.
- Invalid-input checks run before acceptance checks so known-bad scenarios do not obscure later assertion messages.
- Cleanup runs in a final block, ensuring generated resources are removed even if validation phases raise exceptions.

**Section sources**  
- [record-validation-live.py:874-939](file://rust/tools/record-validation-live.py#L874-L939)

## Integration with the Parity Toolchain

The harness lives among Python tooling alongside utilities such as `parity-compare.py`, `parity-bench.py`, `record-parity.py`, and TypeScript-driven parity helpers. `ts_value_loader.py` serves a different purpose: it is a minimal JavaScript/TypeScript value loader used by the standard-application generator, not by this harness itself. It supports expression evaluation used when consuming upstream Twenty source metadata, while the live harness consumes an already-built, running Nudge backend.

This separation clarifies the toolchain split:

| Tool | Role | Runtime Dependency |
|---|---|---|
| `ts_value_loader.py` | Evaluates small subsets of TypeScript literals inside upstream standard-application sources. | Local filesystem paths under `packages/twenty-shared/src` and `packages/twenty-server/src`. |
| `record-validation-live.py` | Exercises runtime field validation against a live Nudge backend and database. | Running HTTP server, Dockerized PostgreSQL, active workspace, authenticated parity state. |

**Section sources**  
- [ts_value_loader.py:1-20](file://rust/tools/ts_value_loader.py#L1-L20)
- [FEATURE-PARITY.md:175-181](file://rust/FEATURE-PARITY.md#L175-L181)

## Operational Requirements

To run the harness successfully, an operator must provide:

1. A running Nudge backend exposing `/graphql`, `/metadata`, `/auth`, and `/rest`.
2. A Docker container running PostgreSQL accessible as `NUDGE_RECORD_VALIDATION_DB_CONTAINER`.
3. An isolated test database distinct from the shared reference database.
4. A state file containing a valid account, workspace, and company identifier.
5. At least one `company` relationship target when testing relations.
6. Sufficient permissions to:
   - Call the metadata GraphQL API to create and drop probe fields.
   - Call application GraphQL and REST mutations.
   - Execute privileged `psql` commands inside the database container.
   - Inspect the workspace’s dynamic schema.

The harness guards against writing to the reference database and requires the workspace schema identifier to consist of a safe alphanumeric and underscore pattern before inserting or scanning record tables.

**Section sources**  
- [record-validation-live.py:7-20](file://rust/tools/record-validation-live.py#L7-L20)
- [record-validation-live.py:95-103](file://rust/tools/record-validation-live.py#L95-L103)
- [record-validation-live.py:874-882](file://rust/tools/record-validation-live.py#L874-L882)
- [record-validation-live.py:833-897](file://rust/tools/record-validation-live.py#L833-L897)

## Troubleshooting Guide

| Symptom | Likely Cause | Recommended Check |
|---|---|---|
| Direct database calls raise an error | Database name environment variable is empty or set to `twenty_ref`. | Set `NUDGE_RECORD_VALIDATION_DB_NAME` to a private test database. Do not use `twenty_ref`. |
| GraphQL create accepts an invalid value | The backend is not running on the configured base URL. | Inspect `NUDGE_RECORD_VALIDATION_BASE_URL` and confirm the GraphQL endpoint responds. |
| Metadata probe field creation fails | Test account lacks metadata write access or the object cannot accept dynamic fields. | Verify the parity state’s workspace role and object capabilities. |
| Option-backed validation skips unexpected types | Required SELECT, MULTI_SELECT, or RATING fields are missing from live objects. | Ensure these types are already present or let the harness create them; it allows creating missing probe types except DATE, MULTI_SELECT, and RATING without options. |
| GraphQL error does not contain expected code | Backend response format changed, possibly due to environment-specific error handling. | Compare the captured GraphQL error extensions with the expected `BAD_USER_INPUT` and `INVALID_ARGS_DATA`. |
| REST returns something other than 400 for bad input | Route, middleware, or serializer behavior diverges between interfaces. | Inspect the full REST response body printed by the harness failure. |
| Custom rule leaves records behind | Exception raised after creation but before cleanup. | Verify workspace scoping; the harness deletes only generated rows based on deterministic prefixes. |
| Workspace schema validation fails | The dynamic workspace schema contains unsafe characters. | Investigate workspace setup; the harness will not inspect or mutate schema-qualified table names in that case. |

**Section sources**  
- [record-validation-live.py:95-103](file://rust/tools/record-validation-live.py#L95-L103)
- [record-validation-live.py:589-630](file://rust/tools/record-validation-live.py#L589-L630)
- [record-validation-live.py:692-752](file://rust/tools/record-validation-live.py#L692-L752)
- [record-validation-live.py:833-904](file://rust/tools/record-validation-live.py#L833-L904)

## Performance and Safety Characteristics

The harness prioritizes reliability and traceability over benchmarking speed. It processes field types in sorted order, deliberately filters out `TS_VECTOR` from round-trips, and avoids heavy collection queries by selecting one representative candidate per field type. Where necessary, it uses direct SQL to read low-level metadata quickly and consistently.

Safety mechanisms include:

- Environment-based isolation for the target database.
- Explicit refusal to operate against the named reference database.
- Safe schema-name pattern matching before issuing dynamic table scans.
- Deterministic record markers for generated rows.
- `try/finally` blocks to ensure generated fields and rules are removed.
- Structured error reporting that preserves the original field and workspace context rather than swallowing failure reasons.

These characteristics make the harness suitable as a regression gate when migrating validation behavior between implementations, while remaining unsuitable as a microbenchmark for throughput or latency.

**Section sources**  
- [record-validation-live.py:539-690](file://rust/tools/record-validation-live.py#L539-L690)
- [record-validation-live.py:874-939](file://rust/tools/record-validation-live.py#L874-L939)

## Conclusion

The live record validation harness is a focused integration test for Nudge’s runtime field validation. It bridges the gap between static metadata and a live system by exercising create/update/read/delete workflows, REST consistency, option-backed validation, number and phone boundary values, and custom validation rule enforcement.

Its most valuable contribution is making field validation visible across the full stack: metadata definitions propagate into GraphQL errors, REST responses, custom rule violations, and final database state. By printing a compact structured summary, it also provides a clear artifact for parity comparisons and automated review.

Future maintenance should keep its interface contracts stable: expected GraphQL error codes, REST status codes and message structures, generated record markers, and emitted JSON evidence shape are all implicit assumptions held by downstream tools and operators.

[No sources needed since this section summarizes without analyzing specific files]