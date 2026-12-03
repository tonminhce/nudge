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
| reference | `http://ws-17jjf9u2wv32bxbtqgcxdrib6x.localhost:3001` | **read-only** — never written, never provisioned |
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
| `probe-wording.py` | the validation battery (30 literal + 21 variable documents) against one or more origins; with two sides it reports which cases agree on error messages and which differ on HTTP status |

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

Contract probes: `2026-12-03-argument-surface-probes.json`, `2026-12-03-variable-coercion-probes.json`,
`2026-12-03-{reference,port}-filter-input-probes.json`, `2026-12-03-reference-filter-order-probes.json`,
`2026-12-03-reference-enum-value-enumeration.json`, `2026-12-03-reference-arg-edge-probes.json`,
`2026-12-03-reference-literal-arg-probes.json`, `2026-12-03-{reference,port}-value-matrix-probes.json`,
`2026-12-03-reference-isrelative-probes.json`, `2026-12-03-reference-operand-value-requirements.json`,
`2026-12-03-unauthenticated-gate.json`, `2026-12-03-wording-probes.json`.

## Residuals this evidence does not close

- **No `CoreWorkflowVersion`.** The version types and version roots (`publishCoreWorkflowVersion`,
  `deactivateCoreWorkflowVersion`, `coreWorkflowVersions`, …) have no port counterpart, so a workflow's
  version list and the editor's version switching stay unbacked.
- **HTTP status and error count on the core plane.** The reference answers request-level coercion with
  400 and reports every validation error at once; the core plane
  (`crates/server/src/query/entry/graphql.rs`) always answers 200 with the first error. Owned by the
  error-transport lane.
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
