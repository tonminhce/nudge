# coreWorkflows root family — evidence

Task #186 ports the reference's `coreWorkflows` root so `POST /graphql` `GetCoreWorkflows` answers on the
core plane. This directory holds the captures that prove it and the scripts that regenerate them.

## Why this family cannot be pinned from introspection

The reference hides the whole `CoreWorkflow*` family from introspection on both planes: `coreWorkflows`
occurs 0 times in `../workflow/reference-workflow-schema-2026-12-03.json` (664 types on `/graphql`, 730 on
`/metadata`). The differ therefore reports no rows for it, so parity here rests on wire captures plus the
tests in `crates/server/src/workflow/core_list.rs`.

Two facts that only a live capture could establish:

- `coreWorkflows` is served on `/graphql` only. On `/metadata` the reference answers
  `Cannot query field "coreWorkflows" on type "Query".` — so "declared on both planes" means *present on
  the core plane, absent on the metadata plane*. The port's `/metadata` answer carries that message at the
  same location (`line 4, column 3`), but the reference additionally reports
  `Unknown type "CoreWorkflowOrderByField".`, `Unknown type "CoreWorkflowOrderByDirection".` and
  `Unknown type "CoreWorkflowFilterInput". Did you mean …?` for the document's variable declarations, and
  answers HTTP 400 where the core plane answers 200 (see the residuals).
- The reference frontend's own document (`get-core-workflows.graphql`, captured from its network frames)
  is the contract. It does not ask for `hasPreviousPage`, `startCursor`, `applicationId`, `trigger`,
  `workflowId`, `successCount`, `failureCount` or `runtimeSeconds`.

## Environment

| side | origin | notes |
| --- | --- | --- |
| reference | `http://ws-17jjf9u2w16ju9hkk0noxopgi.localhost:3001` | **read-only** — never written, never provisioned; workspace `146e25fe-b7ca-4e0d-8e59-2c51e63d27e2`, which holds zero workflows |
| port | `http://localhost:3051` | this lane's second `nudge-server` on the parity database `nudge_ui_parity` |

`*.localhost` names resolve only when the request goes to `127.0.0.1` with the original `Host` header, so
both scripts rewrite the target that way (`request_target`). Tokens come from
`rust/tools/mint-reference-token.py` and `rust/tools/mint-port-token.py` and are written to `/tmp` with mode
`0600`; nothing here prints or stores a token.

## Scripts

| script | purpose |
| --- | --- |
| `get-core-workflows.graphql` | the reference's verbatim `GetCoreWorkflows` document, with the variables it sends |
| `capture-core-workflows.py` | replay that document against one origin/plane; writes the raw wire response plus a field-type projection. Optional 5th argument is a `{"variables": …}` override for the pagination/filter cases |
| `seed-port-workflows.py` | **port database only** — inserts four marked workflows and twelve runs, writes the expectation manifest to `/tmp/cw-parity-seed.json`, and with `--teardown` deletes every row whose name starts with `CW-PARITY` / `cw-parity` |
| `diff-reference-port.py` | compares the two empty-case envelopes (key order, `pageInfo` key order, `__typename`s, field types, HTTP status), checks the populated port-only case against the manifest, and lists the pagination/filter cases |
| `probe-wording.py` | the validation battery (30 literal + 21 variable documents) against one or more origins; with two sides it compares each case on three axes — the rendered error messages, each error's `extensions.code`, and the HTTP status |

Reproduction, in order:

```sh
python3 rust/tools/mint-reference-token.py                 # -> a token file in /tmp
python3 rust/tools/mint-port-token.py                      # -> a token file in /tmp
python3 rust/parity/workflow-roots/seed-port-workflows.py  # port database only
python3 rust/parity/workflow-roots/capture-core-workflows.py <token> <origin> /graphql <out.json>
python3 rust/parity/workflow-roots/probe-wording.py <out.json> reference <ref-token> <ref-origin> port <port-token> <port-origin>
python3 rust/parity/workflow-roots/diff-reference-port.py
python3 rust/parity/workflow-roots/seed-port-workflows.py --teardown
```

## Artifacts

Empty branch (two-sided, reference workspace holds zero workflows):
`2026-12-03-reference-graphql-empty.json`, `2026-12-03-reference-metadata-empty.json`,
`2026-12-03-port-graphql-empty.json`, `2026-12-03-port-metadata.json`, summarised by `2026-12-03-diff.json`.

Populated branch (**port-only** — the reference is read-only and cannot be given rows):
`2026-12-03-port-graphql-populated-port-only.json` plus the pagination/filter cases
`…-page1-first-1-…`, `…-page2-after-1-…`, `…-name-filter-…`, `…-statuses-filter-…`, `…-asc-order-…`.
The seeded rows are marked (`CW-PARITY …`) and torn down afterwards; the parity database was returned to
`0` workflows and `0` seeded runs.

Contract probes, current build: `2026-12-03-wording-probes.json` (51 cases per side, the three-axis
comparison described above) plus the reference-side probes
`2026-12-03-reference-{filter-input,filter-order,enum-value-enumeration,arg-edge,literal-arg,isrelative,operand-value-requirements}-probes.json`,
`2026-12-03-unauthenticated-gate.json`.

The battery's verdict on the current build: **42/51 cases match the reference's messages**, 9 differ,
**15 differ on `extensions.code`** and **32 differ on HTTP status**. The message differences are the
literal/variable provenance split listed under residuals; the code differences are every `var-*` case
(the reference tags request-level coercion `BAD_USER_INPUT`, the port tags it
`GRAPHQL_VALIDATION_FAILED`) plus `lit-rule-missing-fieldkey`, where the reference reports two errors and
the port one.

Four port-side captures predate the validation-wording alignment commit (`af03aaf8`) and are kept as the
before side of that change, not as current state: `2026-12-03-argument-surface-probes.json`,
`2026-12-03-variable-coercion-probes.json`, `2026-12-03-port-filter-input-probes.json` and
`2026-12-03-port-value-matrix-probes.json`. They record the port answering
`Enum "CoreWorkflowOrderByField" cannot represent non-enum value: "NOT_A_FIELD".` and
`Field Key: NOT_A_KEY not found`; the same documents now produce the reference's
`Value "NOT_A_FIELD" does not exist in "CoreWorkflowOrderByField" enum.` and
`Field "bogus" is not defined by type "CoreWorkflowFilterRuleInput".` The operand/value half was
re-checked against both sides after the alignment and agrees message-for-message
(`Operand CONTAINS on field NAME requires a value`,
`Operand IS_BEFORE on field UPDATED_AT requires a value`,
`Operand CONTAINS on field STATUSES requires workflow statuses among DRAFT, ACTIVE, DEACTIVATED`).

## Residuals this evidence does not close

- **No `CoreWorkflowVersion`.** The version types and version roots (`publishCoreWorkflowVersion`,
  `deactivateCoreWorkflowVersion`, `coreWorkflowVersions`, …) have no port counterpart, so a workflow's
  version list and the editor's version switching stay unbacked.
- **HTTP status, error count and `extensions.code` on the core plane.** The reference answers request-level
  coercion with 400 and reports every validation error at once; the core plane
  (`crates/server/src/query/entry/graphql.rs`) always answers 200 with the first error. The same split puts
  the code for a variable-coercion failure on `BAD_USER_INPUT` there while the port reports
  `GRAPHQL_VALIDATION_FAILED` for all of them (15 of 51 battery cases). Owned by the error-transport lane.
- **Literal versus variable wording.** For a literal the reference qualifies required fields with the input
  type (`Field "CoreWorkflowFilterInput.logicalOperator" of required type …`), prints scalar violations from
  the source text (`String cannot represent a non string value: {a: 1}`,
  `Expected value of type "CoreWorkflowFilterRuleInput!", found null.`) and says
  `Enum "…" cannot represent non-enum value: 5.`; for a variable it uses the unqualified
  `Field "logicalOperator" …`, `Expected type "CoreWorkflowFilterRuleInput" to be an object.`,
  `Expected non-nullable type "CoreWorkflowFilterRuleInput!" not to be null.` and
  `Enum "…" cannot represent non-string value: 5.`. By the time a resolver runs, arguments are plain JSON,
  so provenance is gone; the port pins the variable forms.
- **No `Unknown type` diagnostics.** The port does not report unknown variable-declaration types, which is
  why its `/metadata` rejection carries one error where the reference carries four.

## What the port-only ceiling means

Everything about a *populated* list — `statuses` aggregation, the 14-day `runCountLast14Days` window,
`isRunCountLowerBound`, the `recentRuns` cap, keyset continuation across `after`, and the visibility gate
that hides another userWorkspace's `PRIVATE` workflow — is proven against the port's own rows and the
reference's *code-level* contract as observed through its empty response and its error messages. It is not
two-sided pixel/row evidence, because the reference database cannot be written. A future capture against a
reference workspace that has workflows would replace it.
