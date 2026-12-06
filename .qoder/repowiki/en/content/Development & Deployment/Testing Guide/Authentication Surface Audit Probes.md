# Authentication Surface Audit Probes

<cite>
**Referenced Files in This Document**   
- [auth-credential-probe.py](file://rust/tools/auth-credential-probe.py)
- [credential-verdict.py](file://rust/tools/credential-verdict.py)
- [ref-user-shape-probe.py](file://rust/tools/ref-user-shape-probe.py)
- [registry-coverage.py](file://rust/tools/registry-coverage.py)
- [auth-reference-probe-2026-12-01.json](file://rust/parity/backend/auth-reference-probe-2026-12-01.json)
- [auth-probe-verdict-2026-12-01.json](file://rust/parity/backend/auth-probe-verdict-2026-12-01.json)
- [introspection-contract-2026-12-01.json](file://rust/parity/backend/introspection-contract-2026-12-01.json)
- [introspection-contract-2026-12-02-before.json](file://rust/parity/backend/introspection-contract-2026-12-02-before.json)
- [user-preference-shape-2026-12-01.json](file://rust/parity/backend/user-preference-shape-2026-12-01.json)
- [user-preference-shape-2026-12-02-before.json](file://rust/parity/backend/user-preference-shape-2026-12-02-before.json)
- [deep-selection-2026-12-01.json](file://rust/parity/backend/deep-selection-2026-12-01.json)
- [view-root-args-2026-12-01.json](file://rust/parity/backend/view-root-args-2026-12-01.json)
- [auth-credential-contract-2026-12-01.json](file://rust/parity/backend/auth-credential-contract-2026-12-01.json)
- [objective-completion-audit.md](file://rust/parity/objective-completion-audit.md)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Audit Surface Overview](#audit-surface-overview)
3. [Credential-Equivalence Probes](#credential-equivalence-probes)
4. [Credential Verdict Scoring](#credential-verdict-scoring)
5. [User Shape, Registry Coverage, and Current-User Projection](#user-shape-registry-coverage-and-current-user-projection)
6. [Introspection Error Contract](#introspection-error-contract)
7. [Deep Selection, Root Arguments, and User Preference Outputs](#deep-selection-root-arguments-and-user-preference-outputs)
8. [End-to-End Credential Contract](#end-to-end-credential-contract)
9. [Architecture and Data Flow](#architecture-and-data-flow)
10. [Operational Notes](#operational-notes)
11. [Conclusion](#conclusion)

## Introduction
This document audits the repository's credential-aware parity probes used to compare a Nudge server port against a Twenty reference implementation. Its focus is how HTTP authentication, GraphQL authentication errors, validation failures, REST authorization boundaries, current-user metadata shapes, registry coverage, and the restricted-introspection surface are captured, normalized, and scored.

The probe suite has five overlapping responsibilities:
- **Behavioral equivalence**: ensure every malformed or unauthenticated request is handled consistently between reference and port builds.
- **Schema shape auditing**: record which `currentUser` fields the reference exposes, whether they resolve, or are rejected by GraphQL validation.
- **Current-user projection auditing**: measure the full `User`/`WorkspaceMember` response shape behind authenticated queries and track null leaves across both sides.
- **Registry coverage accounting**: compare Rust-side `TYPE_REGISTRY` entries with introspected object types to find missing or dead graph edges.
- **Introspection contract auditing**: verify that the port respects Twenty's disabled-`__schema`/`__type` error behavior while correctly accepting root `__typename` and validating required `__type(name:)`.

Two scoring modes exist for credential probing:
- **Verdict basis**: match by HTTP status, presence of a GraphQL `data` key, and structured error tuples without requiring exact human-visible message equality.
- **Strict basis**: require identical user-friendly message identity plus text when present, and parse REST bodies as JSON objects rather than comparing raw truncated strings.

A separate, richer comparison mode is used by the user-shape probe: it records each case under four labels per side (`referenceAnonymous`, `referenceGarbageBearer`, `referenceJwtShapedBearer`, `referenceSigned`) and can replay them against a port build with optional tokenized credentials.

## Audit Surface Overview
The primary artifacts split into executable probes under `rust/tools/` and static comparison artifacts under `rust/parity/backend/`.

| Artifact | Purpose | Owning lane |
|---|---|---|
| `auth-credential-probe.py` | Generates read-only or credential-malformed cases across `/metadata`, `/graphql`, and `/rest/*`; scrubs UUIDs and JWTs | Auth-wording probe |
| `auth-reference-probe-2026-12-01.json` | Canonical reference responses collected against `http://127.0.0.1:3001` | Reference baseline |
| `auth-port-probe-*.json` | Port build responses captured during before/after/final phases | Port artifact (referenced by verdict output) |
| `credential-verdict.py` | Scores each case on verdict and strict bases | Score aggregator |
| `auth-probe-verdict-2026-12-01.json` | Final verdict summary including total cases, commit IDs, matched counts, newly matched cases, regressions, and remaining diffs | Verdict report |
| `ref-user-shape-probe.py` | Records reference/metadata schema inspection, current-user credential ordering, payload shape, null leaves, and optional two-sided matches | User-shape auditor |
| `user-preference-shape-2026-12-01.json` | Earlier field-level comparison of current-user fields between reference and tokened port | Legacy shape audit result |
| `user-preference-shape-2026-12-02-before.json` | Updated User/WorkspaceMember reference baseline and two-sided case rows recorded at `measuredAt: 2026-12-02` | Updated user-shape baseline |
| `registry-coverage.py` | Parses Rust source registry declarations and diffs them against an introspected schema | Static registry auditor |
| `introspection-contract-2026-12-01.json` | Older three-way snapshot showing the port rejecting unknown `__schema`/`__type`/`__typename` paths | Outdated introspection contract |
| `introspection-contract-2026-12-02-before.json` | December 2 reference-aligned measurement of disabled introspection, root `__typename` acceptance, and subscription rules | Closed introspection contract evidence |
| `deep-selection-2026-12-01.json` | Records error behavior for invalid inputs, unknown subfields, missing required arguments, and similar deep GraphQL selection scenarios | Behavior audit result |
| `view-root-args-2026-12-01.json` | Documents argument names and serialized GraphQL types for view-related root fields | Argument contract audit result |
| `auth-credential-contract-2026-12-01.json` | High-level expected error code, data-key state, body keys, and representative messages per endpoint family | Human-readable contract snapshot |

**Section sources**
- [auth-credential-probe.py:1-231](file://rust/tools/auth-credential-probe.py#L1-L231)
- [auth-reference-probe-2026-12-01.json:1-50](file://rust/parity/backend/auth-reference-probe-2026-12-01.json#L1-L50)
- [auth-probe-verdict-2026-12-01.json:1-30](file://rust/parity/backend/auth-probe-verdict-2026-12-01.json#L1-L30)
- [ref-user-shape-probe.py:1-58](file://rust/tools/ref-user-shape-probe.py#L1-L58)
- [registry-coverage.py:1-26](file://rust/tools/registry-coverage.py#L1-L26)
- [introspection-contract-2026-12-01.json:1-20](file://rust/parity/backend/introspection-contract-2026-12-01.json#L1-L20)
- [introspection-contract-2026-12-02-before.json:1-60](file://rust/parity/backend/introspection-contract-2026-12-02-before.json#L1-L60)
- [user-preference-shape-2026-12-01.json:1-30](file://rust/parity/backend/user-preference-shape-2026-12-01.json#L1-L30)
- [user-preference-shape-2026-12-02-before.json:1-20](file://rust/parity/backend/user-preference-shape-2026-12-02-before.json#L1-L20)
- [deep-selection-2026-12-01.json:1-40](file://rust/parity/backend/deep-selection-2026-12-01.json#L1-L40)
- [view-root-args-2026-12-01.json:1-30](file://rust/parity/backend/view-root-args-2026-12-01.json#L1-L30)
- [auth-credential-contract-2026-12-01.json:1-30](file://rust/parity/backend/auth-credential-contract-2026-12-01.json#L1-L30)

## Credential-Equivalence Probes
### Probe Generation
`auth-credential-probe.py` enumerates test cases over three URL families:

- `/metadata`: POST and query-string GET variants.
- `/graphql`: POST documents and one query-string GET form.
- `/rest/people`, `/rest/by-id/<uuid>`, `/rest/bogus-object-zzz`.

For each path/document combination, it applies seven credential variants:
- No `Authorization` header.
- Empty bearer scheme.
- Malformed bearer.
- JWT-shaped but unsigned bearer.
- Schemeless value.
- `Basic` credentials.
- A token placeholder mapped to a live token through the optional token file.

GraphQL bodies cover:
- `getViews`
- `currentUser`
- `objects`
- `currentUser.bogusZzz`

REST requests exercise:
- List people.
- Lookup by fixed UUID.
- Invalid object type.
- Malformed pagination parameter.
- PATCH against people.
- Invalid JSON POST.
- Valid JSON POST.

Transport behavior remains intentionally conservative:
- Requests use a 30-second timeout.
- Responses are decoded with replacement characters when UTF-8 fails.
- Transport exceptions are recorded as `{ http: 0, transport_error }`.
- UUIDs and JWTs are redacted from summary outputs using regular expressions.

```mermaid
flowchart TD
    Start["Start auth-credential-probe.py"] --> BuildCases["Build cases:<br/>paths × documents × credentials"]
    BuildCases --> LoopCases["Iterate generated cases"]
    LoopCases --> ClassifyPath{"Path family?"}
    ClassifyPath -->|GraphQL| PostGraphQLOrGet["POST /graphql<br/>or GET /graphql?<br/>with document"]
    ClassifyPath -->|Metadata| PostMetadata["POST /metadata<br/>with document"]
    ClassifyPath -->|REST| RestRequest["GET/PATCH/POST /rest/*"]
    PostGraphQLOrGet --> ApplyAuth["Apply Authorization header if present"]
    PostMetadata --> ApplyAuth
    RestRequest --> ApplyAuth
    ApplyAuth --> Send["Send request with 30-second timeout"]
    Send --> ResponseType{"HTTPError or success?"}
    ResponseType -->|Success| Summarize["Parse JSON summary"]
    ResponseType -->|HTTPError| Summarize
    ResponseType -->|Transport exception| RecordTransport["Record { http: 0, transport_error }"]
    Summarize --> Redact["Redact UUIDs/JWTs"]
    Redact --> NextCase["Next case"]
    RecordTransport --> NextCase
    NextCase --> Done["Write port probe artifact"]
```

**Diagram sources**
- [auth-credential-probe.py:61-170](file://rust/tools/auth-credential-probe.py#L61-L170)
- [auth-credential-probe.py:172-205](file://rust/tools/auth-credential-probe.py#L172-L205)
- [auth-credential-probe.py:207-231](file://rust/tools/auth-credential-probe.py#L207-L231)

**Section sources**
- [auth-credential-probe.py:1-231](file://rust/tools/auth-credential-probe.py#L1-L231)

## Credential Verdict Scoring
### Comparison Contracts
`credential-verdict.py` compares `auth-reference-probe-2026-12-01.json` with a matching port artifact. It normalizes each case through a `view()` function that routes behavior depending on the response shape.

#### GraphQL comparison
Reference rows containing `"errors"` become tuples of:
- HTTP status
- Whether a `data` key was present
- Ordered error elements composed from extensions and message fields

On the **verdict** basis:
- Error identity is `(code, subCode, message, userFriendlyMessageDescriptor)`.
- A descriptor object contributes only its `"id"`.
- A plain string becomes `"bare-string"`.
- Missing or unusual values become `"none"`.

On the **strict** basis:
- A descriptor contributes a tuple of its id and message.
- A plain string is compared verbatim.

#### Non-GraphQL comparison
- Rows with `"body"` represent REST payloads parsed from JSON on the strict basis; the verdict basis retains `(http,)` without parsing.
- Rows with `"raw"` compare raw truncated response text.
- Other rows compare `(http, dataKeyPresent, hasData)`.

Differences list each mismatching case name along with reference and port views.

```mermaid
flowchart TD
    Load["Load reference + port cases"] --> BasisLoop{"Compare on both bases"}
    BasisLoop -->|Verdict| NormalizeRef["Normalize reference row"]
    BasisLoop -->|Strict| NormalizePort["Normalize port row"]
    NormalizeRef --> CheckType{"Row shape?"}
    CheckType -->|Errors| GraphQLError["Build error tuple with friendly descriptor"]
    CheckType -->|Body| RestBody["Strict: parse REST JSON<br/>Verdict: keep http only"]
    CheckType -->|Raw| RawResponse["Use truncated raw body"]
    CheckType -->|Other| DataSummary["HTTP + data keys"]
    GraphQLError --> Match["Compare tuples"]
    RestBody --> Match
    RawResponse --> Match
    DataSummary --> Match
    Match --> CountDiff["Count differing case names"]
    CountDiff --> PrintScore["Print matched out of total per basis"]
```

**Diagram sources**
- [credential-verdict.py:24-76](file://rust/tools/credential-verdict.py#L24-L76)

### Observed Score Interpretation
The file `auth-probe-verdict-2026-12-01.json` declares `cases: 80`. Its public metrics show 65 matched after progress, 23 matched before, six contributing commits, no regressions, 15 remaining diffs, and a long list of newly matched cases such as `/metadata currentUser ...`, `/metadata objects ...`, `/rest/people ...`, and several mutation-like paths.

The higher-number "69/80" wording appears in a different objective-closure artifact where a final probe file is mentioned; the authoritative verdict report currently linked here uses the 65-match count. Differences should be treated as run-specific normalization outcomes unless a fresh tool execution reproduces them.

**Section sources**
- [credential-verdict.py:1-83](file://rust/tools/credential-verdict.py#L1-L83)
- [auth-probe-verdict-2026-12-01.json:1-120](file://rust/parity/backend/auth-probe-verdict-2026-12-01.json#L1-L120)

## User Shape, Registry Coverage, and Current-User Projection
### Current-User Field Audit
`ref-user-shape-probe.py` inspects the reference metadata schema and optionally replays documents against a port build with a token loaded from JSON. Unlike the legacy single-row `user-preference-shape-2026-12-01.json`, the December 2 artifact captures four credential labels per side: anonymous, garbage bearer, JWT-shaped bearer, and signed.

Each case stores a uniform result with:
- `status`: `ok`, `error`, or `empty`.
- `httpStatus`.
- For errors: `code`, `subCode`, `message`, and whether `data` was present.
- For `ok`: sorted null leaves under the returned data.
- The source GraphQL `query`.

It explicitly exercises:
- Scalar fields listed under `USER_SCALARS` and `PREF_FIELDS`.
- Nested access under `currentUser.workspaceMember`.
- Root typing via `__typename`.
- Unknown subfield rejection.
- Near-miss spelling variations.
- Bare nested roots.
- Unknown root fields.
- Parse errors.
- Port-sign-in and port-settings queries.

| Case group | What it measures | Relevance to the audit |
|---|---|---|
| Scalars and preferences | Presence/resolution/rejection of fields such as email, locale, timezone, formats, color scheme, ui scale, name, avatarUrl | Establishes `currentUser` surface parity |
| `__typename` and unknown roots | GraphQL validation vs. authentication ordering | Validates the introspection/selection contract |
| Workspace member nesting | Nested object projection behavior | Supports `User`/`WorkspaceMember` projection auditing |
| Signed vs. anonymous/junk tokens | Credential-gating vs. document-validation precedence | Ensures closed gates reject early in both directions |

**Section sources**
- [ref-user-shape-probe.py:1-149](file://rust/tools/ref-user-shape-probe.py#L1-L149)
- [ref-user-shape-probe.py:151-313](file://rust/tools/ref-user-shape-probe.py#L151-L313)

### TYPE_REGISTRY Coverage
`registry-coverage.py` parses a Rust source file containing `const TYPE_REGISTRY: &[RegistryEntry] = &...`. For each registry entry, it extracts:
- An array of field names declared for that entry.
- A child table mapping parent names to target names where available.

It then loads a JSON introspection schema, indexes object types, and computes:
- Registered names not present in the reference schema.
- Field-list mismatches between port registration and upstream schema.
- Reachable object types through registered edges.
- Objects reachable but never explicitly registered.
- Object types never touched by the registered surface.
- Empty registry entries carrying neither fields nor children.

```mermaid
graph TB
    Src["Rust TYPE_REGISTRY declaration"] --> Parse["Extract named entries,<br/>field arrays, child mappings"]
    Schema["Introspected schema JSON"] --> Objects["Index OBJECT types<br/>+ their fields"]
    Parse --> Diff["Compare port-only vs reference-only fields"]
    Parse --> Reach["BFS reachability through children"]
    Objects --> Diff
    Objects --> Reach
    Diff --> Report["Report mismatches"]
    Reach --> Report
```

**Diagram sources**
- [registry-coverage.py:18-123](file://rust/tools/registry-coverage.py#L18-L123)

**Section sources**
- [registry-coverage.py:1-123](file://rust/tools/registry-coverage.py#L1-L123)

## Introspection Error Contract
### Previous Mismatch
The older `introspection-contract-2026-12-01.json` shows the port responding to `__schema`, `__type`, and root `__typename` with generic GraphQL validation errors such as `Cannot query field ... on type "Query"`. At that point, the gate was considered open because it did not match the reference's disabled-introspection policy.

### Closed Contract State
The December 2 artifact `introspection-contract-2026-12-02-before.json` records the closed state:
- Queries requesting `__schema` or `__type` now return the reference-aligned message: `"GraphQL introspection has been disabled, but the requested query contained the field \"__schema\""` or `"__type"`, with `GRAPHQL_VALIDATION_FAILED`.
- Root-level `__typename` is accepted for both signed and anonymous requests, returning `{ __typename: "Query" }` and `{ __typename: "Mutation" }` accordingly.
- `__type` without a required `name:` argument still produces a validation failure.
- Subscription paths continue to apply the same subscription rule.
- The reference host is recorded explicitly as `ws-17jjf9u2w16juhkk0noxopgi.localhost:3001`, anchoring the measurement to the correct Twenty service instance.

The closure is also noted in the objective-completion audit: the gate is marked CLOSED, with evidence tied to `introspection-contract-2026-12-02-before.json` and the selection implementation in `crates/server/src/metadata/api/selection.rs`.

| Request category | Reference expectation | Port obligation | Status |
|---|---|---|---|
| Disabled `__schema` | Validation error identifying disabled introspection | Same error contract | CLOSED |
| Disabled `__type` with selected fields | Validation error identifying disabled introspection | Same error contract | CLOSED |
| Root `__typename` | Allowed and returns operation type | Must accept | CLOSED |
| Required `__type(name:)` | Rejects missing argument as validation failure | Must validate | CLOSED |
| Subscription-related introspection | Applies subscription rule | Same rule | CLOSED |

```mermaid
flowchart TD
    Input["GraphQL query against /metadata"] --> Guard["Disabled-introspection guard"]
    Guard -->|--schema/--type--> Disabled["Return disabled-introspection<br/>validation error"]
    Guard -->|Root __typename| Accept["Accept and resolve operation type"]
    Guard -->|__type without required name| Validate["Reject with validation failure"]
    Guard -->|Subscription context| SubscriptionRule["Apply subscription rule"]
    Disabled --> Output["Uniform GRAPHQL_VALIDATION_FAILED contract"]
    Accept --> Output
    Validate --> Output
    SubscriptionRule --> Output
```

**Diagram sources**
- [introspection-contract-2026-12-02-before.json:55-170](file://rust/parity/backend/introspection-contract-2026-12-02-before.json#L55-L170)
- [objective-completion-audit.md:42-45](file://rust/parity/objective-completion-audit.md#L42-L45)

**Section sources**
- [introspection-contract-2026-12-01.json:1-80](file://rust/parity/backend/introspection-contract-2026-12-01.json#L1-L80)
- [introspection-contract-2026-12-02-before.json:1-200](file://rust/parity/backend/introspection-contract-2026-12-02-before.json#L1-L200)
- [objective-completion-audit.md:42-45](file://rust/parity/objective-completion-audit.md#L42-L45)

## Deep Selection, Root Arguments, and User Preference Outputs
### Deep Selection Output
The artifact `deep-selection-2026-12-01.json` captures behavior around invalid analytics input, unknown subfields on derived types, missing required arguments, invalid enum literals, and other deep-query faults. The common pattern is an HTTP 200 GraphQL response carrying an `errors` array whose elements identify issues through codes and subCodes such as `BAD_USER_INPUT`, `INVALID_TYPE`, or `GRAPHQL_VALIDATION_FAILED`.

This supports audit claims about:
- Validation failures being expressed as GraphQL errors rather than opaque transport errors.
- Unknown subfields producing validation errors.
- Required arguments producing validation errors.
- Enum mismatch producing structured validation errors.

**Section sources**
- [deep-selection-2026-12-01.json:1-40](file://rust/parity/backend/deep-selection-2026-12-01.json#L1-L40)

### View Root Arguments Output
`view-root-args-2026-12-01.json` documents selected view-related root fields with their argument names and serialized type strings. Examples shown in the artifact include:
- `getViews` with `objectMetadataId` and `viewTypes`.
- `getView` with an `id` argument.
- Several `getView*` roots exposing typed `id` or `viewId` arguments.

These rows are intended to prevent accidental changes to root argument contracts when porting GraphQL resolvers.

**Section sources**
- [view-root-args-2026-12-01.json:1-30](file://rust/parity/backend/view-root-args-2026-12-01.json#L1-L30)

### User Preference Shapes
The earlier `user-preference-shape-2026-12-01.json` records simpler classification differences between a tokened port and the reference, flagging ports that accept and serve fields absent from the reference's current schema.

The newer `user-preference-shape-2026-12-02-before.json` replaces that legacy scope with:
- A reference-measurement timestamp of `2026-12-02`.
- Full case rows combining query text, reference results, and port results.
- Four labeled environments per side tracking anonymous, garbage bearer, JWT-shaped bearer, and signed credentials.
- Consistent `shape(...)` diagnostics covering status, HTTP code, extension-based codes, messages, null leaves, and raw bodies.
- Nested fields for `User` and `WorkspaceMember`, including roles and preference projections exercised by the `REFERENCE_DOCUMENT`.

Together these files establish a reference baseline for the current-user projection and provide the controlled evidence needed to triage divergence between port and Twenty under multiple credential states.

**Section sources**
- [user-preference-shape-2026-12-01.json:1-30](file://rust/parity/backend/user-preference-shape-2026-12-01.json#L1-L30)
- [user-preference-shape-2026-12-02-before.json:1-120](file://rust/parity/backend/user-preference-shape-2026-12-02-before.json#L1-L120)

## End-to-End Credential Contract
### Stable Behaviors Across Protocols
The artifact `auth-credential-contract-2026-12-01.json` summarizes expected behaviors for credential-less or malformed requests:

| Protocol area | Expected contract signal |
|---|---|
| GraphQL core | Unauthenticated error code with `data` absent |
| Metadata endpoint | UNAUTHENTICATED error with a data key that is null; message indicates missing authentication |
| REST | 401 or 403 with a structured error object including status, messages, and error code |

The reference shows:
- GraphQL authentication failures returning error extensions with an `id` plus message in `userFriendlyMessage`.
- Metadata authentication failures returning a plaintext user-friendly message instead of a descriptor object.
- REST unauthorized or forbidden responses carrying `statusCode`, `messages`, and `error`.

**Section sources**
- [auth-credential-contract-2026-12-01.json:1-30](file://rust/parity/backend/auth-credential-contract-2026-12-01.json#L1-L30)

## Architecture and Data Flow
The audit pipeline connects live server calls, normalized artifacts, and static analysis into a single comparison workflow.

```mermaid
sequenceDiagram
    participant Operator as "Developer"
    participant CredentialProbe as "auth-credential-probe.py"
    participant Reference as "Reference Server<br/>3001"
    participant Port as "Port Server"
    participant Verdict as "credential-verdict.py"
    participant Report as "auth-probe-verdict-2026-12-01.json"

    Operator->>CredentialProbe: Run credential probe
    CredentialProbe->>Reference: Read-only and malformed<br/>/metadata, /graphql, /rest/*
    Reference-->>CredentialProbe: HTTP status + parsed summary
    CredentialProbe->>Port: Repeat cases against port
    Port-->>CredentialProbe: HTTP status + parsed summary
    CredentialProbe-->>Operator: Port probe JSON
    Operator->>Verdict: Reference JSON + port JSON
    Verdict-->>Verdict: Normalize verdict/strict tuples
    Verdict-->>Report: Matched count and diffs
```

**Diagram sources**
- [auth-credential-probe.py:61-231](file://rust/tools/auth-credential-probe.py#L61-L231)
- [credential-verdict.py:24-83](file://rust/tools/credential-verdict.py#L24-L83)
- [auth-reference-probe-2026-12-01.json:1-50](file://rust/parity/backend/auth-reference-probe-2026-12-01.json#L1-L50)

A parallel audit focuses on GraphQL schema and registry shape:

```mermaid
flowchart TD
    ShapeProbe["ref-user-shape-probe.py"] --> RefMeta["Call reference /metadata<br/>without credentials"]
    ShapeProbe --> PortMeta["Optional: call port /metadata<br/>with token"]
    RegistryTool["registry-coverage.py"] --> RustSrc["Parse TYPE_REGISTRY"]
    RefMeta --> ShapeOutput["user-preference-shape-2026-12-02-before.json"]
    PortMeta --> ShapeOutput
    RustSrc --> SchemaJson["Introspected schema JSON"]
    ShapeOutput --> Triage["Triaging fields where<br/>port differs under a credential label"]
    SchemaJson --> CoverageReport["Reachability + field mismatches"]
```

**Diagram sources**
- [ref-user-shape-probe.py:20-313](file://rust/tools/ref-user-shape-probe.py#L20-L313)
- [registry-coverage.py:18-123](file://rust/tools/registry-coverage.py#L18-L123)
- [user-preference-shape-2026-12-02-before.json:1-20](file://rust/parity/backend/user-preference-shape-2026-12-02-before.json#L1-L20)

## Operational Notes
- The reference base URL defaults to `http://127.0.0.1:3001`; `ref-user-shape-probe.py` additionally fixes a custom Host header pointing at `ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001`.
- Token files consumed by probe helpers must follow the expected JSON structure containing a top-level token value; passing a malformed token file will raise at runtime when attempting to load it.
- Credential artifacts deliberately redact JWTs and UUIDs, so the same filename suffixes can be safely stored as version-controlled evidence.
- REST differences in JSON key order are acceptable under the verdict basis; the strict basis compares parsed objects, so stable backend ordering is still preferable.
- A higher number of matches does not by itself imply correctness: false-positive matches can hide small differences in human-facing error texts. Use the strict basis as a supplementary check.
- The introspection contract files distinguish between the older three-way shape and the December 2 reference-host–anchored measurement; treat the `2026-12-02-before` artifact as the closer-to-correct benchmark.
- When interpreting multi-label user-shape rows, consider all four credential combinations. Two sides may agree on anonymous behavior but diverge only under a garbage bearer or JWT-shaped bearer.

[No sources needed since this section provides general guidance]

## Conclusion
The Nudge authentication surface audit relies on complementary layers:

1. **Credential-equivalence probing** across read-only GraphQL/metadata requests, malformed REST requests, and mutations restricted to safe credential sets.
2. **Two-tier scoring** distinguishing broad contract stability from strict human-visible and payload-normalization agreement.
3. **Current-user shape auditing** through `ref-user-shape-probe.py`, producing multi-label evidence that separates document validation from credential gating under anonymous, garbage, JWT-shaped, and signed sessions.
4. **Static registry coverage auditing** ensuring `TYPE_REGISTRY` declarations remain coherent with the reference introspection schema.
5. **Closed introspection error contracting**, confirming that the port no longer rejects root `__typename`, serves the reference's disabled-`__schema`/`__type` message, validates required `__type(name:)`, and applies subscription constraints.

The authoritative verdict remains anchored by `rust/parity/backend/auth-probe-verdict-2026-12-01.json` (80 cases), while the evolving behavioral contracts—deep selection errors, view root arguments, user preference/current-user projection shapes, credential contracts, and the introspection error contract—are best treated as measured baselines that improve incrementally toward Twenty parity.

**Section sources**
- [auth-probe-verdict-2026-12-01.json:1-120](file://rust/parity/backend/auth-probe-verdict-2026-12-01.json#L1-L120)
- [auth-credential-probe.py:1-231](file://rust/tools/auth-credential-probe.py#L1-L231)
- [credential-verdict.py:1-83](file://rust/tools/credential-verdict.py#L1-L83)
- [ref-user-shape-probe.py:1-313](file://rust/tools/ref-user-shape-probe.py#L1-L313)
- [registry-coverage.py:1-123](file://rust/tools/registry-coverage.py#L1-L123)
- [introspection-contract-2026-12-02-before.json:1-200](file://rust/parity/backend/introspection-contract-2026-12-02-before.json#L1-L200)
- [user-preference-shape-2026-12-02-before.json:1-120](file://rust/parity/backend/user-preference-shape-2026-12-02-before.json#L1-L120)
- [objective-completion-audit.md:42-45](file://rust/parity/objective-completion-audit.md#L42-L45)