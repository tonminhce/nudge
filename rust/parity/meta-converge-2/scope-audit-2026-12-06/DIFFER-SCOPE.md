# SCOPE AUDIT: what `316c2363..HEAD` changed in `rust/tools/api-surface-diff.py`

Measured 2026-12-06 on `.worktrees/meta-converge` at `4beeba3e`, against the published
`origin/main` instrument `316c2363:rust/tools/api-surface-diff.py`.

`git diff --numstat 316c2363..HEAD -- rust/tools/` → `275 16 rust/tools/api-surface-diff.py`
and nothing else under `rust/tools/`. So `dto-field-parity.py`, `dto-field-parity-capture.py`,
`measure-batch-ledger.sh`, `gate-batch.sh`, `test-workspace.sh` are mine-unmodified: the only
instrument surface this branch touched is the differ.

Old file 7358 lines / sha256 `9bb481b70671621b`, new file 7617 lines / sha256 `a6522815aa2f1e20`.

## 1. Per-change inventory (20 hunks, grouped by function)

| # | function | hunk (new lines) | one-line summary |
| --- | --- | --- | --- |
| 1 | `build_index` | +1006,8 | new anchor `sub_code_rule` = the `metadata/api.rs` line of `_ => Self::internal(message),` (falls back to `pub fn from_auth_error`) so an `error-subCode` row cites the arm that decides the slot. |
| 2 | `build_index` | 1069 | `sub_code_rule` added to the unresolved-anchor guard tuple, so the anchor cannot silently resolve to nothing. |
| 3 | `line_for` | 1214 | the `subCode` field of an `error-*` row now anchors to `sub_code_rule` instead of the generic `error_envelope`. Row kind unchanged; the `file:line` in the ledger cell changes. |
| 4 | `fidelity_selftest` | +3073,36 | new selftest legs: the write guard must still refuse an unlisted argument-carrying mutation, must admit the two captured envelope cases, must refuse an excused root whose refusal capture is missing or swapped. |
| 5 | `fidelity_selftest` | +3226,86 | new selftest legs: `error-subCode` resolves to `sub_code_rule` and not onto the envelope writer; `envelope_field_diffs` fires both directions on a missing `subCode`; the new `userFriendlyMessageKind` slot separates object-vs-string and its control leg proves a text-only equality does not fire; `sub_code_rule_record` cells separate reference/port stamping per code and refuse a cross-code misfiling. |
| 6 | `envelope` | +5330,7 | new compared slot `userFriendlyMessageKind` ∈ `object`/`string`/`absent`/type-name. Measured reason: the reference answers `userFriendlyMessage` as an object `{id,message}` where the port answers the same text as a string; the text alone reads those as equal. |
| 7 | `ERROR_ENVELOPE_FIELDS` + `envelope_field_diffs` | +5351,12 | the ten-field comparison tuple becomes a named constant and the inline diff loop becomes a function, so the selftest can exercise it with synthetic envelopes. Same fields as before plus `userFriendlyMessageKind`. |
| 8 | `REFUSED_BEFORE_PERSISTENCE` + `refusal_proof_missing` | +5539,39 | table of the two mutation roots excused from the write guard, each with the capture that proves the reference refuses it before persisting (`resend-error-contract-2026-12-05/ref-app-token-run1-2026-12-05.txt`, `meta-converge-2/signUpInWorkspace/reference-invite-legs.json`) and the substrings that carry the proof. |
| 9 | `mutation_could_persist` | +5581,3 | the guard is now per-root: an argument-carrying mutation whose root is on that table is admitted, everything else is still refused. |
| 10 | `assert_cases_cannot_persist` | +5658,−5 / 5658,23 | the mutation loop moved after the union-condition legs, the refusal message names the remedy, and a new loop stops the run when an excused root's capture goes missing or stops showing the refusal. |
| 11 | `assert_excused_roots_are_exercised` | +5677,23 | refuses a battery in which an exemption exists but no case exercises it, so a stale table entry cannot widen the write guard unnoticed. |
| 12 | `SUB_CODE_RULE` | +5622,35 (module level, after `union_name_unknown_type`) | new per-run table: for every scored error leg, the `(code, hasSubCode)` pair on each side grouped by the code the reference answered, plus `legsCompared`/`legsAgreeing`. |
| 13 | `run_error_battery` | +5799,12 | three new metadata error legs: `invitation-refusal` (dead `appTokenId`), `invitation-cast-refusal` (non-UUID), `sign-up-gate` (well-formed address against the reference's own signup gate). |
| 14 | `run_error_battery` | +5813 | calls `assert_excused_roots_are_exercised(cases)` before submitting. |
| 15 | `run_error_battery` | +5819,4 | resets `SUB_CODE_RULE` per run so a second plane cannot inherit the first plane's legs. |
| 16 | `run_error_battery` | 5910 | the inline field loop is replaced by `sub_code_rule_record(...)` + `envelope_field_diffs(...)`; agreeing legs are recorded too, because the published figure is how often each side stamped. |
| 17 | `run_error_battery` | 5920 | the field-anchor mapping iterates `ERROR_ENVELOPE_FIELDS + ("message",)`. |
| 18 | `main` | 5035,5037 | the error summary's `byField` tally iterates the same named tuple, and the artifact gains a new top-level key `subCodeRule`. |

No new row kind was invented: `error-subCode` already existed and is only re-anchored (rows 3, 16).
`root-return-type` is NOT a differ row kind — that work is product code in `selection.rs` plus a
served-introspection pin, and it is scored by the existing `dtoFields`/`dtoTypes` columns.

## 2. Denominators: none changed, measured per function

A function-level census (`def`-body text compared between `316c2363` and `HEAD`):

- changed functions: `assert_cases_cannot_persist`, `build_index`, `envelope`, `fidelity_selftest`,
  `line_for`, `main`, `mutation_could_persist`, `run_error_battery`. The two other names my parser
  flags (`mint_expired_token`, `union_name_unknown_type`) are pure insertions of module-level
  objects (`REFUSED_BEFORE_PERSISTENCE`, `SUB_CODE_RULE`) that sit before the next `def`; neither
  function body lost or gained a line.
- added functions: `assert_excused_roots_are_exercised`, `envelope_field_diffs`,
  `refusal_proof_missing`, `sub_code_rule_record`.
- every reference-side counting function is byte-identical: `compute_coverage` (md5 `19fa754d` on
  both sides — this is what produces `dtoFields.referenceDeclared` and `dtoTypes.referenceDeclared`),
  `collect_reference_routes`, `collect_port_routes`, `rest_metadata_routes`, `route_count_trust`,
  `coverage_log_lines`, `enum_coverage_blocks`, `framing_cors_coverage`, `reference_handler_for`,
  `reference_serves_core_root`, `ref_wild_prefixes`, `ref_token_exp`, `keep_ref_token`,
  `load_ref_token_chronicle`, `save_ref_token_chronicle`, `take_expired_ref_token` — 16/16 identical.

What the branch *can* legitimately move, and how to read it:

- `error-*` rows and the error `byField` tally: 3 new legs and 1 new compared slot. A rise in that
  family is tool coverage, not port regression, and a `userFriendlyMessageKind` key in `byField` is
  new formatting, not a new failure.
- ledger `file:line` cells for `error-subCode` rows: re-anchored to `metadata/api.rs`.
- the artifact gains a `subCodeRule` section.
- `dtoFields`, `dtoTypes`, the REST/route counts, the enum tiers: no path into any of them changed.

## 3. Old-tool vs new-tool on the same tree — measured

Method (`scope-audit-2026-12-06/`, script `/tmp/mc-scope-ab.sh`, `/tmp/mc-ab-compare.py`): two symlink
farms over the *same* worktree (`rust/crates/server/src/.../selection.rs` md5 `c8a7995f7f89` in
both, reference half `dto-reference-metadata-2026-12-06.json` md5 `4cdf1756e164` in both) whose only
difference is `rust/tools/api-surface-diff.py` — `HEAD` for `new-tool`, `git show 316c2363:...` for
`old-tool`. In each farm: `dto-field-parity-capture.py --side port` (parses the source registries,
no HTTP) then `dto-field-parity.py`. `REPO_ROOT` is honoured by both runners, so the tracked
`rust/parity/dto-field-parity/` artifacts were not written. Pure Python: no cargo, no database, no
reference traffic, run while a canonical leg was live.

Result (`*-dto-rule-replay.json`, `*-instrument.txt` in this directory, both 16653 bytes):

| column | new-tool | old-tool | verdict |
| --- | --- | --- | --- |
| `dtoFields` | 4522/4522 (100.0%) | 4522/4522 (100.0%) | SAME |
| `dtoTypes` | 395/395 (100.0%) | 395/395 (100.0%) | SAME |
| `summary.differOwnFunction` | same dict | same dict | SAME |
| replay artifact leaves | 177 | 177 | 0 differing, 0 added, 0 removed |

So on this tree the two instruments agree to the leaf. Any `dtoFields`/`dtoTypes` movement between
`316c2363` and the pending fold is the port's own `selection.rs`, not the tool.

What this A/B does NOT cover, stated plainly: the full live battery
(`python3 rust/tools/api-surface-diff.py`) needs a reference token and a live port server, and the
minted reference token is expired, so `error-*`, `rest-route-*` and the emitted row counts were not
re-measured old-tool-vs-new-tool here. Those columns are the ones the §1 rows 13/16 touch, so the
error family's row count is the one place where a published movement is attributable to the tool.
`measure-batch-ledger.sh` inside BM9's canonical gate is the run that produces it; the reading to
compare against is the `subCodeRule.legsCompared`/`legsAgreeing` pair plus the `error-*` share of
`byField`, not the total.

## 4. The red pin, and what the next fold must actually carry

`git merge-base --is-ancestor` results against the folded-but-unpushed main `8ff7a39a`:
`38f3f06b` IS an ancestor, `9f00efb5` is NOT. The folded tree therefore carries my cluster *as of*
`38f3f06b` (pin present: `the_seven_auth_carriers…` = 1 hit, `with_sub_code` = 7 sites) but not the
commits after it. The whole product delta the next fold is missing:

```
4	2	rust/crates/server/src/metadata/api.rs
104	36	rust/crates/server/src/metadata/api/handlers.rs
170	1	rust/crates/server/src/metadata/api/selection.rs
```

The failing leg is leg 2 (`impersonate`). The observed frame already carried the REST service's own
refusal text, which is why the "seventh carrier still hits a stub default" reading does not fit:
the carrier reached the service, and the envelope then re-labelled the refusal. `USER_WORKSPACE_NOT_FOUND`
is not in the `USER_NOT_FOUND | WORKSPACE_NOT_FOUND` arm on the folded tree, so it falls through to
`_ => Self::internal(message),` and answers `INTERNAL_SERVER_ERROR` with no `subCode`. The fix is
product code at `rust/crates/server/src/metadata/api.rs:108-111` (add `USER_WORKSPACE_NOT_FOUND` to
that arm, add `INVALID_OTP | STEP_UP_AUTHENTICATION_REQUIRED` to the `INVALID_INPUT` arm) plus the
`step_up_refusal` per-site message override in `handlers.rs`. The assertion was not weakened, not
ignored, not deleted, and no expected value was changed.

`4beeba3e` additionally strips 33 prose comment lines from inside the test body
(`git diff --numstat` for that commit on `handlers.rs` = `0 33`; every removed line begins with `//`).
Their content, including the `canImpersonate` arming rationale, is preserved in
`CENSUS.md` §(n) with file:line anchors.
