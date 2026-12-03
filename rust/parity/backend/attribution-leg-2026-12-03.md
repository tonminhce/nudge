# Row attribution in the API-surface differ — measured state 2026-12-03

Instrument: `rust/tools/api-surface-diff.py`, branch `feature/differ-fidelity`, task #187.
Driver: `rust/tools/differ-fidelity-run.sh` with `SYNC_UI_PARITY=0`, so the generated block lands in
`rust/parity/backend/api-surface-diff-<label>-ui-parity-block.md` and `rust/UI_PARITY.md` is not
written by this lane.

Runs: `2026-12-03-df-union-r7` (before, in `union-leg-2026-12-03.md`) and
`2026-12-03-df-attr-r8` (after, port :3036, tree = merge `976fe90` = branch + `origin/main@56da1ffe`,
tip `15c28017` plus this change). `run_rc=0`, rows **92**, groups **56** (was 54), measurement gaps
**0**, `union-root-unreachable` **1**, `union-field-without-leaf-pin` **2**, battery **47** cases /
**4** differing, `writeGuard {portBefore 1, portAfter 1, referenceBefore 1, referenceAfter 1}` — the
reference was not written. Artifacts: `api-surface-diff-2026-12-03-df-attr-r8.{json,-ledger.md,
-ui-parity-block.md}`.

## Why the group count moved and the row count did not

`byKind`, `bySurface`, `byFamily`, every coverage figure and the full `(case, kind)` row set are
byte-equal between r7 and r8 (`row-set identical: True`). Only `portFileLine` changed, on 16 rows, and
`group_rows` keys a group by its anchor — so 2 groups split. Rows: 92 before, 92 after.

| | r7 anchor | r8 anchor | rows |
| --- | --- | --- | --- |
| `union-name-condition:*` `error-message` | `metadata/api/errors.rs:151` | `metadata/api/page_layouts.rs:217` | 2 |
| `union-name-condition:*` `error-extensionKeys`, `error-subCode` | `metadata/api/errors.rs:151` | `metadata/api/page_layouts.rs:218` | 4 |
| `union-name-condition:*` `error-userFriendlyMessage` | `metadata/api/errors.rs:67` | `metadata/api/page_layouts.rs:219` | 2 |
| `union-real-member-condition:CommandMenuItemPayload`, `union-unknown-type-condition:CommandMenuItemPayload` — `error-code`, `error-extensionKeys`, `error-hasData`, `error-message` | `metadata/api/errors.rs:9`, `:151` | `metadata/api/selection.rs:11883` (`fn validate_selection`) | 8 |

After the change no `error-*` row cites the envelope writer: the r8 tally is `selection.rs:11883` ×8,
`page_layouts.rs:218` ×4, `:217` ×2, `:219` ×2. `page_layouts.rs:217-219` is the single
`GraphQlError::not_found(...).with_extensions(json!({"subCode": ..., "userFriendlyMessage": ...}))`
call that chooses all three values, and `errors.rs:151` is `fn to_json`, which formats every error on
the server identically — so the old anchor could not tell a reader which site picked the value the row
compares. For the two `CommandMenuItemPayload` cases the port raised no error at all (`code: null`,
empty message, `hasData: true`) where the reference rejected the document, so the divergence is the
admission, and the row now cites the gate that admitted it.

## Code

- `error_field_anchor(field, port_env, plane)` — `rust/tools/api-surface-diff.py:912`, called from the
  battery at `:3646`. Value literal first, then the code constant, then the field's writer, then the
  envelope. The pass-through rule (`code` null and no message) sends six fields to the validator.
- `value_line(value)` — `:952`. Whole-literal search over `INDEX_FILES`. The token index it complements
  is built from `_LITERALS = "([A-Za-z_][A-Za-z0-9_]{2,})"` (`:812`), which cannot index a literal with
  spaces, so `"Page layout widget not found"` had no index entry at all — measured:
  `_INDEX["lit"].get("An error occurred.") is None` while `value_line` returns
  `metadata/api/errors.rs:78`. Pinned in the selftest.
- `ANCHORS["validator"]` — `:853`, resolving to `selection.rs:11883`.

## The 6 dispatcher sites in `unparsedRouteCalls`

`rest_metadata/mod.rs` registers its routes as `.route(&base, …)`, `.route(&item, …)`,
`.route(&alt, …)`, `.route(&alt_item, …)`,
`.route(METADATA_PREFIX.trim_end_matches('/'), …)` and
`.route(&format!("{METADATA_PREFIX}{{*tail}}"), …)` — no string literals, so the literal scan parsed 0
of 6 while `rest_metadata_routes()` already resolved the family from `entities::SPECS`. The entry now
carries its own cause:

```
{"file": "rust/crates/server/src/rest_metadata/mod.rs", "sites": 6, "parsed": 0,
 "argForms": {"literal": 0, "format": 1, "identifier": 4, "other": 1},
 "resolvedBy": "30 templated paths parsed from entities::SPECS at rust/crates/server/src/rest_metadata/mod.rs:54"}
```

`route_arg_forms` is `:4359`, used at `:4417`; the `resolvedBy` join is `:3833`. The selftest fails if
any miss's forms do not sum to its site count, if the literal form count disagrees with what the scan
parsed, or if no miss is attributable to the dispatcher file.

## `coverage.enumValues` placement

The enum comparison runs per plane (`enum_summary[plane]`) but was filed as a *sibling* of the planes,
which made `coverage.metadata.enumValues` read `None` and forced a special branch in the coverage log
loop. It is now written inside each plane at `:3083`, rendered by `coverage_log_lines`
(`enum values metadata: 110/110 …`, `enum values core: 21/21 …`), and the branch is gone.
`enum_coverage_blocks` (`:2497`) reads the nested shape first and falls back to the top-level key, so
`--ledger-only` on a committed capture keeps its numbers — measured on
`api-surface-diff-2026-12-03-df-union-r7.json` re-rendered into `/tmp/df-legacy/`: 54 groups, and the
`Enum declarations:` sentence still reads "`metadata` 110/110 compared enums identical (0 row(s)),
`core` 21/21".

Checked and rejected as a premise: `coverage.restRoutes` has never existed in this file's history
(`git log --all -S restRoutes` returns no commit, and no `rust/tools/` file mentions it), so the
`routeCountTrust` fields are the only REST-count evidence and no scalar branch is needed. r8 records
`referenceNamedRoutesScanned 101`, `portDeclared 94`, `referenceDeclared 101`, `probed 84`.

## Non-vacuity (mutants, same tree, server-free)

`--differ-fidelity-selftest` on the committed tool exits 0; each mutant exits 1 naming the assertion:

| mutant | result |
| --- | --- |
| validator anchor pointed at another `selection.rs` fn | `FAIL fidelity: ANCHORS.validator resolves to "fn union_members(…)", not the gate that admits a selection` |
| pass-through set narrowed by one field | `FAIL fidelity: a document the port accepted cites rust/…/errors.rs:9 for code instead of the validator` |
| `value_line` call removed from the field branch | `FAIL fidelity: message of a constructed error cites the shared envelope writer instead of the line that wrote the value` |
| `argForms` not recorded | `FAIL fidelity: rust/…/rest_metadata/mod.rs classifies 0 of its 6 \`.route(\` sites, so an unparsed count still has no cause: {}` |
| enum detail line suppressed | `FAIL fidelity: an enum block filed inside its plane renders no detail line` |
| legacy enum read dropped | `FAIL fidelity: the ledger cannot read the pre-move artifact shape, so \`--ledger-only\` on a committed capture would lose its enum numbers` |

Scripts and outputs: `/tmp/df-attr-flips.sh`, `/tmp/df-attr-flips3.sh`, `/tmp/df-attr-*-*.out`.

## Server-free gates, exit codes verbatim

`rc_pycompile=0`, `rc_fidelity=0`, `rc_route=0`, `rc_enum=0` (same four as before the change, so the
union leg and the battery guard still hold: 3 `UNION_REGISTRY` entries read before `TYPE_REGISTRY`,
9 pinned union cases, 30 dispatcher routes, 7 alias paths, 17 wildcard mounts).

## Status of the other named residuals

- The `*`-path drop is closed by the earlier rounds and stays closed on this tree: 0 census keys carry
  a raw `*` (`routeExtra`/`routeMissing` rows included), 17 reference wildcard mounts recorded, 7 alias
  paths recovered, 19 reference-declared paths sitting under their own wildcard,
  `referenceScanMissesProvedLive 0`. The route selftest pins `curly-star`, `bare-star` and
  `no-raw-star-keys` and refuses a collector that drops the catch-all.
- Live `commandMenuItems` `__typename` probe, this run: port HTTP 200 / empty message / unknown-type
  condition not raised; reference identical. The asymmetry only appears when the query asks the union
  something its members do not carry, which is what the 8 validator-anchored rows now name.
- The 15 `route-missing` and 14 `framing` rows are unchanged in content and anchor
  (`rust/crates/server/src/routes/mod.rs:32`), which is the registration table the row is about. The 8
  `/rest/sdk-client/*`-family rows are #215 (`e6dd969e` / `feature/rest-app-routes`) and are not chased
  from the instrument.

## Open rows after re-attribution (owners unchanged)

| rows | anchor | owner |
| --- | --- | --- |
| 8 accepted-document rows (`union-*:CommandMenuItemPayload`) | `metadata/api/selection.rs:11883` | `feature/union-configuration` (`e59095c6`) |
| 8 not-found envelope rows (`union-name-condition:*`) | `metadata/api/page_layouts.rs:217`, `:218`, `:219` | metadata error-contract owner |
| `union-root:CommandMenuItemPayload` | `metadata/api/selection.rs:4001` | `feature/union-configuration` |
| 2 × `union-field-without-leaf-pin` | `metadata/api/selection.rs:2825` | `feature/union-configuration` |

`rust/UI_PARITY.md` and `rust/FEATURE-PARITY.md` were not written by this lane: no `sync_ui_parity` run
targeted the repo copy (every run used `SYNC_UI_PARITY=0`), and `git status --porcelain -- rust/UI_PARITY.md`
is empty on `feature/differ-fidelity`. A ledger re-baseline with this instrument would render 92 rows /
**56** groups, and the stale hand-written `union-unvalidated (2)` / `union-absent (1)` lines listed in
`union-leg-2026-12-03.md` stay on the integrator's side.
