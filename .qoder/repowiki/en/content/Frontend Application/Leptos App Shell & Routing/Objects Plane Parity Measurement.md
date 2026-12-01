# Objects Plane Parity Measurement

<cite>
**Referenced Files in This Document**
- [compare-objects-plane-wire.py](file://rust/tools/compare-objects-plane-wire.py)
- [redact-capture.py](file://rust/tools/redact-capture.py)
- [reference-people-wire-2026-11-30.json](file://rust/parity/reference/reference-people-wire-2026-11-30.json)
- [nudge-people-wire-2026-11-30.json](file://rust/parity/ui/nudge-people-wire-2026-11-30.json)
- [nudge-people-wire-final-2026-11-30.json](file://rust/parity/ui/nudge-people-wire-final-2026-11-30.json)
- [objects-diff.json](file://rust/parity/ui/objects-diff.json)
</cite>

## Table of Contents
1. [Introduction](#introduction)
2. [Purpose and Scope](#purpose-and-scope)
3. [Evidence Pipeline](#evidence-pipeline)
4. [Wire Comparison Harness](#wire-comparison-harness)
5. [DOM-Selector Parity Artifacts](#dom-selector-parity-artifacts)
6. [Measured Transport Finding](#measured-transport-finding)
7. [People Record Loading and totalCount Regression](#people-record-loading-and-totalcount-regression)
8. [Redaction Policy](#redaction-policy)
9. [Operational Notes](#operational-notes)
10. [Conclusion](#conclusion)

## Introduction
This document describes the objects-plane parity measurement surface that compares Twenty 2.61.0 reference traffic with Nudge’s equivalent traffic around people records, metadata, authentication events, views, navigation/command menu items, and event subscriptions. It covers:

- The wire comparison harness `rust/tools/compare-objects-plane-wire.py`, which maps paired GraphQL operations between the two captures, summarizes each operation, checks parity against a fixed role map, and writes `objects-plane-wire-diff` artifacts.
- The parallel DOM-selector capture pipeline producing `nudge-people-wire-2026-11-30.json` / `reference-people-wire-2026-11-30.json` and resulting `objects-diff.json`.
- The observed transport shape: both systems load the People grid using `POST /graphql` with operation name `FindManyPeople`, while only the document request itself uses `/objects/people`; therefore the wire shapes are functionally equivalent despite different URLs.
- The final verified people plane behavior after correcting the `totalCount` regression.
- Redaction behavior applied by `rust/tools/redact-capture.py` before commits.

## Purpose and Scope
The objects plane is the part of the application focused on object-level data: fetching record collections (such as `FindManyPeople`), computing counts (`AggregatePeople`), loading workspace and user context, viewing metadata, loading views and their fields/filters/sorts, loading command-menu/navigation entries, subscribing to live events, and navigating to object pages.

The measurement approach compares the *behavior* visible from the browser — what requests are made, under what roles, and whether the same GraphQL operations are sent — rather than comparing rendered pixels alone.

## Evidence Pipeline
Objects-plane parity has three related layers:

1. **Captured HTTP traces**: Browser-network JSON containing every request, including GraphQL payloads, selected headers, URL, timestamps, and auxiliary capture metadata.
2. **Parity comparison**: The harness groups requests into roles and compares one representative or per-operation summary from the reference and Nudge captures.
3. **Artifacts committed alongside parity prose**: Wire diff reports, selector-based DOM comparisons, and screenshots when relevant.

```mermaid
flowchart TD
    Browser["Reference/Nudge Frontend"] --> Capture["Network capture tool"]
    Capture --> ReferenceCapture["reference-people-wire-2026-11-30.json"]
    Capture --> NudgeCapture["nudge-people-wire-2026-11-30.json"]
    NudgeCapture --> FinalCapture["nudge-people-wire-final-2026-11-30.json"]
    ReferenceCapture --> Harness["compare-objects-plane-wire.py"]
    NudgeCapture --> Harness
    FinalCapture --> Harness
    Harness --> OutputDiff["objects-plane-wire-diff-2026-11-30.json"]
    Capture --> Selectors["objects-diff.json"]
```

[No sources needed since this diagram shows conceptual workflow, not actual code structure]

## Wire Comparison Harness

### Role Mapping
The harness defines a fixed set of roles mapping paired operation names to an internal category used during comparison. Notable mappings include:

| Role | Reference operations | Nudge operations |
|---|---|---|
| `workspace-by-domain` | `GetPublicWorkspaceDataByDomain` | `PublicWorkspaceData` |
| `user-exists` | `CheckUserExists` | none |
| `login-token` | `GetLoginTokenFromCredentials` | `signIn` |
| `token-exchange` | `getAuthTokensFromLoginToken` | `ex` |
| `current-user` | `GetCurrentUser` | `currentUser` |
| `minimal-metadata` | `FindMinimalMetadata` | `objects` |
| `views` | `FindAllViews`, `FindFieldsWidgetViews`, `FindTableWidgetViews` | `views`, `viewFields`, `viewFilters`, `viewSorts` |
| `command-menu-items` | `FindManyCommandMenuItems` | `commandMenuItems` |
| `records` | `FindManyPeople` | `FindManyPeople` |
| `record-total-count` | `AggregatePeople` | none |
| `event-stream` | `AddQueryToEventStream` | `AddQueryToEventStream` |

Operations without explicit pairing can still fall back to an anonymous prefix such as `commandMenuItems` → `command-menu-items` so they are grouped during analysis even if the underlying server field differs. Unmapped names become roles prefixed with `unmapped:`; they do not break the comparison.

**Section sources**
- [compare-objects-plane-wire.py:1-67](file://rust/tools/compare-objects-plane-wire.py#L1-L67)

### Operation Extraction
For each captured request, the harness determines the operation name by preferring `operationName` or `operation`, then falling back to parsing the GraphQL query body through `postData`. Supported GraphQL roots handled by that parser are `query`, `mutation`, and `subscription`, with either an explicit operation name or an inline anonymous selection block.

It also computes:

- Endpoint path extracted from the request URL.
- Raw query text, collapsed to normalized whitespace.
- Variables, excluding the synthetic `__typename` field.
- Declared variables derived from `$name: Type` syntax.
- Top-level fields by walking the masked query string at selection depth.
- Argument names found anywhere in the query after literal masking.

Literal values in the query are masked with empty-string tokens before top-level-field extraction and argument collection. This prevents variable content differences from changing structural queries that happen to contain string literals.

**Section sources**
- [compare-objects-plane-wire.py:77-140](file://rust/tools/compare-objects-plane-wire.py#L77-L140)
- [compare-objects-plane-wire.py:159-199](file://rust/tools/compare-objects-plane-wire.py#L159-L199)

### Comparison Model
Each side contributes zero or more requests. Requests are indexed first by role, then by operation name within that role. For each operation occurring on either side:

- If both sides have the operation, the harness compares endpoint, declared variables, variable keys, top-level fields, and arguments.
- If only one side has it, the pair is marked `sent-by-one-side-only`.
- One sample request per role is compared at the role level as well.

The report contains:

- Shared, reference-only, and Nudge-only roles.
- Per-role counts, sorted operation names, and one representative query sample.
- Per-operation difference lists.
- A flat list of all one-sided operations, including the exact summarized query text.

**Section sources**
- [compare-objects-plane-wire.py:201-285](file://rust/tools/compare-objects-plane-wire.py#L201-L285)
- [compare-objects-plane-wire.py:286-368](file://rust/tools/compare-objects-plane-wire.py#L286-L368)

## DOM-Selector Parity Artifacts
In addition to wire comparison, the objects-plane measurement produces DOM selector parity artifacts:

- `nudge-people-wire-2026-11-30.json`: browser capture of the Nudge frontend rendering the People plane.
- `reference-people-wire-2026-11-30.json`: browser capture of the Twenty 2.61.0 reference frontend rendering the corresponding plane.
- `objects-diff.json`: selector-mapped DOM diff describing matched elements, selectors, ignored attributes, and layout-related properties.

These files support visual or DOM-level interpretation of parity beyond raw HTTP payloads. The `matched: false` flag indicates divergence was detected after applying the configured tolerance and ignore set.

**Section sources**
- [objects-diff.json:1-40](file://rust/parity/ui/objects-diff.json#L1-L40)

## Measured Transport Finding
Both captured wires share the key transport contract for People record loading:

- The People grid fetches its rows with `POST /graphql` and the GraphQL operation named `FindManyPeople`.
- The Nudge capture contains multiple `FindManyPeople` operations targeting `http://127.0.0.1:3000/graphql`, each requesting the people edge/nodes, cursor, page info, and total count.
- The Twenty reference capture also identifies the operation as `FindManyPeople` for its relevant GraphQL payload.

The only request carrying `/objects/people` in the Nudge capture is the document request that loads the page itself:

```text
GET http://127.0.0.1:3000/objects/people
```

That is a page document request, not a row-loading GraphQL call. The row data continues to come from the standard GraphQL endpoint. Thus, despite differing routing URLs, the operational GraphQL transport shape — especially the use of `FindManyPeople` — is equivalent.

```mermaid
sequenceDiagram
    participant RefFront as "Twenty 2.61.0 Frontend"
    participant RefServer as "Reference Server"
    participant NudgeFront as "Nudge Frontend"
    participant NudgeServer as "Nudge Server"

    NudgeFront->>NudgeServer: GET "/objects/people"
    NudgeFront->>NudgeServer: POST "/graphql"<br/>FindManyPeople(orderBy, first)

    RefFront->>RefServer: POST "/graphql"<br/>FindManyPeople(...)
```

**Diagram sources**
- [nudge-people-wire-2026-11-30.json:462-486](file://rust/parity/ui/nudge-people-wire-2026-11-30.json#L462-L486)

**Section sources**
- [nudge-people-wire-2026-11-30.json:462-486](file://rust/parity/ui/nudge-people-wire-2026-11-30.json#L462-L486)
- [reference-people-wire-2026-11-30.json:610-622](file://rust/parity/reference/reference-people-wire-2026-11-30.json#L610-L622)

## People Record Loading and totalCount Regression
After the initial `totalCount` regression was identified — where the Nudge side had no `AggregatePeople` role but retained `FindManyPeople` total count behavior — the root cause was corrected in the server and the wire capture was repeated.

The latest verification artifact is `nudge-people-wire-final-2026-11-30.json`, captured after restarting the fixed server and re-entering the People view under authenticated conditions. Its captured state confirms:

- The People grid renders correctly with `totalCount: 2`.
- Exactly two record rows are displayed, matching the expected People fixture population.
- Relative Creation date formatting comes from the ported date logic rather than failing or displaying raw values.
- The footer reads “Showing 2 of 2”, with no console or server errors visible during the People plane visit.
- The earlier issue where the grid failed to render rows because `totalCount` was missing or incorrect is resolved.

This artifact is intentionally separate from the original `nudge-people-wire-2026-11-30.json`. The original file remains useful as historical evidence of the regression, while the `-final` file documents the verified post-fix behavior for the same objects-plane scenario.

**Section sources**
- [nudge-people-wire-final-2026-11-30.json:1-20](file://rust/parity/ui/nudge-people-wire-final-2026-11-30.json#L1-L20)

## Redaction Policy
Before capturing wire evidence is committed, `rust/tools/redact-capture.py` masks sensitive values in captured JSON:

| What | How |
|---|---|
| Secret-like variables | Keys whose lowercase form contains `pass`, contains `token`, or equals `secret` are replaced with `<redacted>` in `variables`. |
| Top-level secrets | Same matching logic applies to the entire captured entry’s top-level keys. |
| Request and response bodies | `postData` and `body` are scanned for substring redaction across the explicit secret-key list. |
| Selection sets | Both request and response `selectionSet` values are also scanned for substrings. |
| Explicit secret list | `password`, `loginToken`, `accessToken`, `refreshToken`, and `token`. |

The result is visible in the captured artifacts: `password`, login token values, and access/refresh tokens appear as `<redacted>` strings rather than plaintext credentials.

```mermaid
flowchart TD
    Input["Capture JSON"] --> WalkEntry["Walk each capture entry"]
    WalkEntry --> PostData["Mask postData/body substrings"]
    PostData --> SelectionSet["Mask selectionSet substrings"]
    WalkEntry --> Variables["Walk variable keys"]
    Variables --> SecretKey{"Key matches secret pattern?"}
    SecretKey -->|Yes| RedactValue["Replace value with <redacted>"]
    SecretKey -->|No| Skip["Leave value"]
    RedactValue --> Write["Write redacted JSON"]
    Skip --> Write
```

**Diagram sources**
- [redact-capture.py:1-67](file://rust/tools/redact-capture.py#L1-L67)

**Section sources**
- [redact-capture.py:6-67](file://rust/tools/redact-capture.py#L6-L67)

## Operational Notes

- The harness operates only over the two input captures defined at module scope: the reference trace under `parity/reference` and the Nudge trace under `parity/ui`.
- Unpaired GraphQL operations still appear in the output as separate roles; this is useful for auditing divergence but may require manual correlation with the role map.
- Literal masking is applied before structural comparisons. This makes equality comparisons insensitive to variable runtime values embedded directly in query strings, but does not imply that the full captured request bodies were sanitized before comparison — the comparison reads the already-loaded capture structures.
- Endpoint comparison is path-sensitive: `/metadata` versus `/graphql` will be reported as a difference, even when the semantic payload is the same operation. The human reader should interpret this alongside the known transport finding that Nudge routes its People grid through `/graphql` but otherwise preserves the same `FindManyPeople` operation contract.
- Event-stream roles use `AddQueryToEventStream` on both sides. Subscription payloads themselves are represented separately in the harness through the `event-subscription` role, which currently maps no operation names and is intended to allow future expansion where subscription messages differ structurally.
- When evaluating `totalCount` parity, compare behavioral results — visible row count, footer message, and absence of failure paths — against the latest verified capture artifact (`nudge-people-wire-final-2026-11-30.json`) rather than treating the presence of `AggregatePeople` on only the reference side as definitive evidence.

**Section sources**
- [compare-objects-plane-wire.py:10-24](file://rust/tools/compare-objects-plane-wire.py#L10-L24)
- [compare-objects-plane-wire.py:68-76](file://rust/tools/compare-objects-plane-wire.py#L68-L76)
- [compare-objects-plane-wire.py:184-199](file://rust/tools/compare-objects-plane-wire.py#L184-L199)
- [compare-objects-plane-wire.py:201-285](file://rust/tools/compare-objects-plane-wire.py#L201-L285)

## Conclusion
The objects-plane parity lane provides a focused bridge between Twenty 2.61.0 reference traffic and Nudge traffic. Its core contribution here is proving that the primary data-loading contract for the People plane — `FindManyPeople` via GraphQL — is preserved, even though the page document route (`/objects/people`) and GraphQL endpoint details differ between capture contexts. The harness further categorizes workspace metadata, authentication flows, views, navigation, command menus, aggregates, and event subscriptions so new discrepancies can be isolated by role. Sensitive values are consistently redacted in committed capture artifacts, keeping credential exposure out of parity evidence.

The latest verified state also closes the documented `totalCount` regression: after restarting the corrected server, the final People capture demonstrates correct row loading, relative date formatting from the ported date logic, and accurate pagination/footer reporting.