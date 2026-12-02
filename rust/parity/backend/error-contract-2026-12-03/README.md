# Error-contract cluster — two-sided capture, 2026-12-03

Closes the `core/error` + `metadata/error` rows of
`rust/parity/backend/api-surface-diff-2026-12-03.json` against the live reference at
`http://127.0.0.1:3001`, on both planes (`/graphql` core, `/metadata`).

| counter | before (tracked artifact, `:3000` port leg) | after (this branch rebased on `dad61f14`, `:3155` leg) |
| --- | --- | --- |
| `totals.rows` | 377 | 310 |
| `totals.bySurface["core/error"]` | 22 | absent → 0 |
| `totals.bySurface["metadata/error"]` | 16 | absent → 0 |
| `coverage.errorBattery.casesWithAnyDifference` | 11 (of 42 executed) | 0 (of 42) |
| `totals.byKind` error kinds | message 10, extensionKeys 8, code 7, subCode 4, userFriendlyMessage 4, hasData 3, http 1, httpExtension 1 | all 0 |
| `coverage.errorBattery.writeGuard` | reference 1 before / 1 after | port 1 before / 1 after, reference 1 / 1 |

`totals.rows` is **not** directly comparable: this lane removes 38 error rows and the surrounding
families move for reasons of their own — main landed the enum-value-order close (its own re-measure
says 412 rows), and the port leg points at a different instance and database state
(`rest` 118 → 85, `core/dto` 75 → 90, `workspaceDataRows` 61 → 0). The same branch measured 424 rows
before the rebase and 310 after it, with both legs showing zero error rows. After-artifacts:
`after/differ-2026-12-03.json` (pre-rebase) and `after/differ-rebased-2026-12-03.json`; the
before-artifact is the tracked `rust/parity/backend/api-surface-diff-2026-12-03.json`.

## How the evidence here was produced

| file | produced by | what it holds |
| --- | --- | --- |
| `reference/<case>__<plane>.json`, `port/<case>__<plane>.json` | `probe.py` | raw request body + HTTP status + full response body per battery case, both planes |
| `capture.json` | `probe.py` | the same envelopes side by side with the compared fields (10/10 PARITY) |
| `before/` | copy of the first run | the port side as it measured BEFORE the fixes in this lane (21 of 26 variable probes differed) |
| `variable-rules-2026-12-03.json` | `probe-variable-rules.py` | 32 probes pinning the reference's variable-definition, scalar-coercion, `__typename` and multi-root rule set on both planes (8 still differ, listed below) |
| `probe-field-locations.py` → `field-locations/` | `probe-field-locations.py` | 13 cases compared error-by-error including `locations`, `extensions`, error count and `data` keys — the #135 core-root shapes and the #136 `__typename` document |
| `expired-token-live.py` → `reference/expired-token-live.json` | background waiter | the reference's answer to a token expired by its own `exp`, recorded while valid and after expiry |
| `after/` | `rust/tools/api-surface-diff.py` | the re-measure against this branch's instance, before and after the rebase onto `dad61f14` |

The port legs run against an instance built from this branch (`:3155`,
`CARGO_TARGET_DIR=/private/tmp/nudge-error-contract-target`), never `:3000`, which serves main's
binary. Reproduce with:

```
REPO_ROOT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/error-contract \
PORT_ORIGIN=http://127.0.0.1:3155 \
PORT_TOKEN_FILE=/tmp/nudge-token-error-contract.json \
REF_TOKEN_FILE=/tmp/ref-token-errcontract-r5.json \
REF_CREDS_FILE=/tmp/nudge-ref-creds-errcontract.json \
OUT_DIR=/tmp/errcontract-measure-r5 RUN_DATE=2026-12-03 \
python3 rust/tools/api-surface-diff.py
```

Reference tokens expire in ~30 min and an expired one silently changes the error shapes — mint one
per run with `python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json <out>`.

The reference is read-only: every query in `probe.py` and `probe-variable-rules.py` is rejected by
construction (unknown roots, unused/undefined variables, null in a non-null slot, mistyped scalar
variables), `probe.py` refuses any mutation that carries arguments, and the differ's own write guard
read `people totalCount` 1 before and 1 after.

## Premise corrections found while capturing

1. **`expired-token` measured key rotation, not expiry.** The differ takes the reference's
   "expired" token from `REF_CREDS_FILE.accessToken`
   (`rust/tools/api-surface-diff.py:2000`), which was minted under an older signing key
   (`kid 32aded26…` versus the fresh `kid 804283cc…`). The reference answers a wrong-key token with
   `Token invalid.` (`JsonWebTokenError`) and an expired one with `Token has expired.`
   (`TokenExpiredError`) — see `packages/twenty-server/src/engine/core-modules/jwt/services/jwt-wrapper.service.ts:238`
   in the reference checkout. The port already emits `Token has expired.`, so the two rows are an
   instrument fixture problem: point `REF_CREDS_FILE` at a creds file whose `accessToken` is a
   genuinely expired token from the current key (`expired-token-live.py` records one).
2. **18 of the 38 rows are `:3000` artifacts.** `missing-required-argument:core` (5),
   `page-layout-create-bad-payload:core` (5), `page-layout-destroy-bad-payload:core` (5) and
   `unknown-field-under-connection-node:core` (3) reproduce as PARITY against this branch's own
   instance with a freshly minted token; on the stale `:3000` leg the port answered
   `User workspace not found` / `INTERNAL_SERVER_ERROR` because that instance's token pointed at a
   workspace the rebuilt database no longer has.
3. **`findManyPeople` is not a root on the reference's core `/graphql`.** The reference answers
   `Cannot query field "findManyPeople" on type "Query".` (see
   `reference/undeclared-variable__core.json`), so the core-plane error rows are about the ORDER of
   validation rules, not about that root existing.
4. **The reference `/metadata` plane executes multi-root operations.** `two-data-roots` returns
   `data` keys `["objects","fields"]` with no error at all, which contradicts the port's
   single-root contract (see Open rows).

## What the port now answers (and where)

| case | rule | implementation |
| --- | --- | --- |
| `null-in-non-null-variable:metadata` | variable coercion runs after validation, HTTP 400, `BAD_USER_INPUT`, extensions `{code, http, userFriendlyMessage}`, no `data` | `rust/crates/server/src/metadata/api/graphql.rs:461` (`variable_coercion_errors`), `rust/crates/server/src/metadata/api.rs:400` (`variable_rules_status`) |
| `non-null-wrong-type`, `int-var-number/-string/-object`, `string-var-number`, `id-var-bool`, `boolean-var-string` (metadata) | a provided non-null value is coerced against its declared scalar with graphql-js text (`Int cannot represent non-integer value: { a: 1, b: "x" }`) at 400, and that class outranks the registry's own 200 rendering of the same failure | `graphql.rs:516` (`scalar_coercion_error`), `graphql.rs:556` (`print_value`), `rust/crates/server/src/metadata/api.rs:414`/`:418` (`rules_reject_variables`, `registry_reports_variable_coercion`) applied at `api.rs:297` |
| `int-var-whole-float` (metadata) | an `Int`-declared variable carrying a whole float (`2.0`) is coerced to an integer before execution, so the reference's `data` answer is reproduced | `graphql.rs:194` (`integral_int_variable_rewrites`, applied inside `parse_request_with`) |
| `non-null-absent`, `non-null-missing` | `Variable "$n" of required type "Int!" was not provided.` at 400 | `graphql.rs:461` |
| `literal-in-variable-position:metadata`, `undeclared-variable-unknown-root` | an undeclared variable is a document error (`Variable "$n" is not defined.`) that is reported **alongside** the field error, so parsing must not abort first | `graphql.rs:149` (`parse_request_lenient`), `api.rs:447` (`validation_errors_with_variables`) |
| `typename-with-subselection`, `typename-with-argument`, `two-typenames`, `typename-with-alias`, `unused-under-typename-root` | a root `__typename` with a selection or an argument is a validation failure naming `Query.__typename`/`Mutation.__typename`, emitted before the single-root rejection | `graphql.rs:313` (`root_typename_field_errors`), ordered in `api.rs:215` |
| `typename-alongside-root-field:metadata` | a bare/aliased `__typename` at the root is metadata, not a second root; repeated keys collapse | `graphql.rs:262` (`select_metadata_root`, `is_meta_typename`) |
| `argument-validation-beats-coercion` | document validation outranks variable coercion: an `agentRuns` missing-required-argument error answers 200 even though `$n` is also un-coercible | `api.rs:297` (the coercion-class guard excludes structural messages) |
| `undeclared-variable:core`, `literal-in-variable-position:core`, `typename-alongside-root-field:core` | field-existence error first, nothing executes with a substituted null argument, and the split-request rejection carries `extensions.code` only | `rust/crates/server/src/query/entry/graphql.rs:335` (`core_validation_errors`), `:3541` (`CORE_ROOT_FIELDS`) |

Pinned by tests: `metadata::api::graphql::tests` 49, `metadata::api::tests` 23,
`metadata::api::errors::tests` 8, `query::entry::graphql::tests` 52
(`cargo test -j 2 -p nudge-server --bins -- --test-threads=1 metadata::api`). Across the whole
`metadata::` module 328 pass and one fails on this machine for an unrelated reason:
`metadata::api::events::redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation` panics with
`test-workspace.sh configures metadata token Redis: NotPresent` (`rust/crates/server/src/metadata/api/events.rs:380`),
which needs the harness-provided `TEST_REDIS_URL`.

## Round 3 — tasks #135/#136, rebased on batch D

Round 3 (`01373a1c`, `f189559e`, `bcb94399`) landed in main through the merge `36658a07`, verified with
`git merge-base --is-ancestor bcb94399 main`. The round-1/2 code (`f61ffaf4`, `336a7a49`, `4e122dc5`)
landed earlier, in batch D (`2779c372`). `metadata/api/` is untouched by either slice. The branch now
carries only documentation on top of main: main's own `1ab8623d` repaired the two
`metadata::api::service::db_tests` fixtures that made the first gate leg red (2584 passed / 2 failed on
the `334fcc6d` base, both failures inside `service.rs`, which this lane never edits), and the later
merges (`fdc0e5c4` rest-metadata-crud, `c68567f5` discovery-residuals) moved the REST rows. Main also
boxed the payload this lane added — `pub locations: Option<Box<Value>>` at
`rust/crates/server/src/metadata/api/errors.rs:26` in `c9f8712f` — because the un-boxed `GraphQlError`
breaks `cargo clippy -- -D warnings` with 386 `result_large_err` findings across every module.

| counter | before | after (this tip, `:3155` leg, `after/differ-final-2026-12-03.json`) |
| --- | --- | --- |
| `totals.rows` | 377 (tracked) / 310 (this branch on `dad61f14`) | **161** in 64 groups |
| `totals.bySurface["core/error"]`, `["metadata/error"]` | 22, 16 | both keys absent → 0 |
| `coverage.errorBattery.casesWithAnyDifference` | 11 of 42 | **0 of 42**, all eight envelope fields 0 |
| variable probes (`probe-variable-rules.py`) | 21 of 26 differed | **8 of 32** differ |
| strict error-body probe (`probe-field-locations.py`) | not measured before | **6 of 13** byte-identical, 7 gaps listed below |
| `people { totalCount }` write guard | reference 1/1 | port 1/1, reference 1/1 |
| tests | — | `query::entry::graphql` 55 passed / 0 failed; `metadata::api` 269 passed / 1 failed, and that one is the env-gated `metadata::api::events::redis_collection_tokens_are_opaque_scoped_and_rotate_on_mutation` (`events.rs:380` needs the harness `TEST_REDIS_URL`) |

`totals.rows` is **not** directly comparable: the 161 figure comes from main having meanwhile merged
the arg-order lane (124 `arg-order` rows), enum-rich-types, obj-field-naming and
discovery-residuals. Both error surfaces are 0 on the tracked before-artifact's own families, and the
remaining 161 rows are `rest` 85 (`route-missing` 47, `route-extra` 38), `core/dto` 65,
`core/Mutation`/`core/Query` 6, `metadata/dto` 3, `metadata/enum` 1, `port/metadata` 1 — none of them
an error-contract row.

## Field rejection, `locations` and multi-error order (tasks #135/#136)

`probe-field-locations.py` → `field-locations/field-locations-2026-12-03.json` (plus one body per side
under `field-locations/reference/` and `field-locations/port/`). Unlike the differ, this comparison is
strict: it walks EVERY error in the body, in order, and compares `message`, `locations` and
`extensions` per error, the error count, the top-level `data` keys and the HTTP status. The reference
leg runs against `http://127.0.0.1:3001` with a token minted for the run, the port leg against an
instance built from this branch (`:3155`), and the differ's own `assert_cases_cannot_persist` guard
runs before any request: the one case whose mutation carries arguments
(`mutation-non-null-null`) is compared from the bodies already stored in
`variable-rules-2026-12-03.json` instead of being re-sent. `people { totalCount }` read 1 before and 1
after on both sides.

```
REPO_ROOT=/Users/tonminh-mac/Documents/GitHub/nudge/.worktrees/error-contract \
REF_TOKEN_FILE=/tmp/ref-token-verify-1203.json \
PORT_ORIGIN=http://127.0.0.1:3155 PORT_TOKEN_FILE=/tmp/nudge-token-3155.json \
python3 rust/parity/backend/error-contract-2026-12-03/probe-field-locations.py
```

6 of 13 cases byte-identical. #135 (core unknown root) is closed on all five of its shapes:

| case | plane | verdict |
| --- | --- | --- |
| `mutation{ updateOnePerson }` | core | PARITY — `… on type "Mutation".` + `locations [{line:1,column:11}]` |
| `query{ updateOnePerson }` | core | PARITY — `… on type "Query".` + column 8 |
| `mutation renameOp { updateOnePerson }` | core | PARITY — column 21 (a named operation shifts the column) |
| `mutation{ updateOnePerson { id } }` | core | PARITY — the location is the field NAME, not the sub-selection |
| `mutation{ createPerson }` | core | PARITY — unchanged, still `Missing required argument: "data" (object)` |
| `mutation($n:Int!){ updateOnePerson }` | core | gaps: `locations` on the second error only |
| `query{ objects(paging:{first:1}) … }` with a leading `__typename` | metadata | gaps: `data` key ORDER (see below) |
| `query{ …objects… __typename }` | metadata | PARITY |
| `query{ objects(bogusArg:1, paging:{first:$undeclaredN}) }` | metadata | gaps: error count 2≠1, `locations` |
| `query($paging:GetObjectsInput!){ objects(paging:$paging) }` | metadata | gaps: message text, `locations` |
| `query($n:Int!){ agentRuns(limit:$n) }` | metadata | gaps: `locations` only (message/HTTP/extensions match) |
| `query($unused:Int){ bogusZzz { id } }` | metadata | gaps: `locations` on the second error only |
| `mutation($data:CreateObjectsInput!){ createOneObject(data:$data) }` | metadata | gaps: error count 3≠2, `locations` |

The `mutation`/`query` half of #135 is implemented in `cannot_query_core_field`
(`rust/crates/server/src/query/entry/graphql.rs:3554`), which now takes the `FieldSelection` plus the
operation kind and attaches `.with_location(field.line, field.column)`; `GraphQlError` grew the
optional `locations` member (`rust/crates/server/src/metadata/api/errors.rs:26`) and `to_json` emits
`message` → `locations` → `extensions` in the reference's key order. Pinned by
`an_unknown_mutation_root_names_the_mutation_type_and_carries_the_field_location` and
`an_unknown_query_root_reports_the_query_type_with_its_own_location`, which assert the WHOLE error
body against the captured reference object. Non-vacuity: flipping only `OperationKind::Mutation => "Query"`
fails the mutation test and leaves the query test green; deleting only `.with_location(…)` fails both.

#136 is closed by `f61ffaf4`, which is an ancestor of main (batch D), i.e. already integrated. The
four `typename-alongside-root-field:metadata` ledger rows (`code`, `extensionKeys`, `hasData`,
`message`) all disappear once `select_metadata_root` stops counting a bare `__typename`
(`metadata/api/graphql.rs:262`, `is_meta_typename` at `:309`), and the live port now answers
`data` with no error. The strict comparison exposes one residual the differ cannot see, recorded
under Open rows.

## Open rows

* `object-type-non-null-null`, `mutation-non-null-null` (metadata): the reference reports the
  unknown variable TYPE with did-you-mean suggestions
  (`Unknown type "GetObjectsInput". Did you mean "CreateObjectInput", …`); the port reports the
  position mismatch. The type catalog and suggestion builder are private to
  `rust/crates/server/src/metadata/api/selection.rs:11435` (`known_type`), `:11470`
  (`unknown_type_error`), `:11752` (`did_you_mean`) — owned by the arg-order lane, untouched here.
* `two-data-roots`, `typename-plus-two-data-roots` (metadata): the reference executes both roots and
  returns data; the port answers `Operation "query" has more than one root field.`
  (`graphql.rs:366`). This is not only an error-envelope row: main asserts the rejection in
  `two_data_roots_are_rejected_even_with_a_typename` and
  `a_typename_with_a_selection_is_not_treated_as_metadata` (`graphql.rs` tests) and
  `select_operation_still_rejects_a_typename_sibling` pins it for the core plane. Closing it means
  multi-root execution on `/metadata` and deleting those assertions, so the reference bodies are
  recorded here instead of the tests being weakened.
* `undeclared-variable-known-core-root`, `typename-plus-core-root`, `unused-variable-core`,
  `non-null-null-core` (core): every one of the four turns on the reference's core `/graphql`
  lacking `currentWorkspace` (it answers `Cannot query field "currentWorkspace" on type "Query".`
  while the port serves it, `portCoreRoots.Query` 119 vs `referenceCoreRoots.Query` 116). That is an
  op-surface row for the backend-ops-shape lane; the error envelope itself matches.
* Variable coercion on the core `/graphql` plane is unmeasured: the reference's core probes always
  failed validation first, so only the validation half of the rules is implemented there
  (`core_validation_errors` at `rust/crates/server/src/query/entry/graphql.rs:335`).
* `api-surface-diff.py` still compares only `errors[0]` and ignores `locations`/`path`, which is why
  the reference's location-bearing bodies and the port's location-less ones count as parity here.
  Instrument fidelity belongs to the differ-fidelity lane.
* **`locations` on variable-rule errors, both planes.** `unknown-root-beats-unused-variable`,
  `argument-validation-beats-coercion`, `mutation-unknown-root-with-unused-variable` and the
  unknown-argument case differ ONLY here: the reference attaches
  `locations: [{line:1,column:7}]` to `Variable "$unused" is never used.` and two locations
  (`[{column:42},{column:1}]`) to `Variable "$undeclaredN" is not defined.`, the port attaches none.
  Those errors are built in `variable_validation_errors`
  (`rust/crates/server/src/metadata/api/graphql.rs:434`), which the core plane calls too
  (`query/entry/graphql.rs:340`), and `VariableDefinition` (`metadata/api/graphql.rs:88`) records only
  `name`/`type_ref`/`has_default`/`used` — no line/column — so this cannot be closed without widening
  the parser struct. `metadata/api/` is frozen for this lane, so the mechanism (the `locations` member
  and `with_location`) is now in `errors.rs` and the field-rejection call site uses it; the variable
  nodes still need positions.
* **`data` key order for a leading `__typename` (metadata).** With
  `query{ __typename objects(…) }` the reference returns `["__typename","objects"]`, the port returns
  `["objects","__typename"]`; with the root field first both return `["objects","__typename"]`. The
  rejection is gone, so the four ledger rows close, but the sibling meta field is appended after the
  dispatched root's keys: `metadata/api.rs:388`-`:393` inserts every `root.type_names` entry into
  `data` once the handler already built the body (`type_names` is collected in
  `metadata/api/graphql.rs:262`). Emitting it at its source position means re-ordering the response
  map there, which is in the frozen half of the plane.
* **`unknown-argument-beats-undeclared-variable` (metadata) is an error-COUNT gap, not an ordering
  one, and it is exactly where the one interleave rule belongs.** The reference emits
  `Unknown argument "bogusArg" on field "Query.objects".` THEN `Variable "$undeclaredN" is not defined.`
  as one 200 body; the port emits only the variable error because the pipeline returns
  `VariableRules::Validation` as soon as it is non-empty (`metadata/api.rs:266`-`:273`), which is
  before `selection::validate` runs for a validated root (`metadata/api.rs:288`). Collecting the
  registry's document errors first, ordering them by rule priority and stable source order (the
  mechanism is already in `errors.rs::with_location`/`to_json`), and keeping coercion for clean
  documents is a change in the frozen half of the plane. The port DOES have the argument leg — see
  `mutation-non-null-null`, where it reports `Unknown argument "data" on field
  "Mutation.createOneObject".` — so nothing needs to be written, only reordered/collected.
* **The interleave rule as such needs no new implementation on the shared errors.** Where the port and
  the reference emit the same errors, they already agree on order (`mutation-non-null-null`'s two
  shared errors, `unused-and-undeclared`, `undeclared-variable-unknown-root`), which confirms the
  rule: document errors collect into one 200 body ordered by rule priority then source order
  (the reference's `mutation-non-null-null` columns are 16, 54, 38 — not sorted by position), and
  variable coercion only runs when the document is clean (`argument-validation-beats-coercion`
  answers 200 with the required-argument error although `$n` is also un-coercible, pinned at
  `metadata/api.rs:297`). What is still open for `mutation-non-null-null` and `object-type-non-null-null`
  is the missing `Unknown type … Did you mean …` leg, whose only implementation lives in
  `selection.rs:11435`/`:11470`/`:11752`, owned by the arg-order session.
