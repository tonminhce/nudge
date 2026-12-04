# #26 — the frontend metadata-query inventory pin (2026-12-04)

Tree: `feature/meta-converge-2` after merging main's batch-Y tip `c315292a` (merge `7726c2b1`).
All line numbers below are on that merged tree, after `cargo fmt`.

## What the instrument is

Two pieces, both tracked in `rust/parity/front-queries-26-2026-12-04/`:

- `frontend-metadata-queries.py` — the generator. It walks `rust/crates/front-app/src` and
  `rust/crates/front-core/src` for `const NAME: &str` GraphQL documents (single string literal or
  `concat!`), attributes each document to a plane by precedence (function-body > helper-call >
  nearest-site within 900 chars > struct-field, else unattributed), and writes
  `{rows, metadata}` JSON.
- `frontend-metadata-queries.json` — the corpus the Rust pin reads.

Provenance: this generator is a copy of the one on `feature/md-error-envelope` (tip `d8af725c`),
with only its output-path sentence rewritten — `grep -c md-error` on my copy is 0. That branch is
**not** an ancestor of main (`git merge-base --is-ancestor feature/md-error-envelope c315292a` → rc 1),
so the instrument existed only on an unmerged branch until now.

### Row count vs md-error's 50 — stated explicitly

Regenerated against the frontend this tree carries, the corpus is **byte-identical** to the one
`feature/md-error-envelope` commits: `md5 e09c88981091193bb165bc87ffc502a2`, 79,280 bytes, unchanged
after the flip suite (`INV_MD5_AFTER` in `out/mc-flip-26.log`).

| measure | value |
|---|---|
| GraphQL document constants found | 62 |
| rows attributed to the Metadata plane | **50** (same as md-error's 50) |
| attribution split | 31 function-body, 16 helper-call, 1 nearest-site, 2 struct-field |
| distinct roots | 42 |
| unattributed constants | 3 |

The corpus is kept in this directory rather than `rust/parity/md-error/` so the other lane's baseline
artifact is not clobbered.

## The pin

`rust/crates/server/src/metadata/api/selection.rs`, inside `mod tests` (file is 17,639 lines):

| what | file:line |
|---|---|
| `fn front_metadata_inventory` | `selection.rs:17390` |
| `fn squashed` | `selection.rs:17397` |
| `fn selection_patterns` | `selection.rs:17401` |
| `fn selection_errors` | `selection.rs:17412` |
| `fn front_root_span` | `selection.rs:17420` |
| `fn bogus_field_probe` | `selection.rs:17431` |
| `fn every_metadata_query_the_frontend_emits_meets_the_selection_validator` | `selection.rs:17453` |

Assertion sites:

- `selection.rs:17514` — the 42-root literal must equal the roots the corpus attributes to the
  Metadata plane ("the frontend's metadata-plane root inventory changed").
- `selection.rs:17516` — `rows.len() == 50` ("metadata-plane query constant count").
- `selection.rs:17542` — every `pieces` fragment must still appear, in order, in the frontend source
  file the row names ("no longer sends the inventoried piece").
- `selection.rs:17592` — each document must come back selection-clean
  ("{key} selection layer").
- `selection.rs:17611` — exactly one root bypasses the validator: `getRoles`.
- `selection.rs:17636` — the 12 rows whose invented subfield the validator never reports.

Validator anchors the pin depends on: `const TYPE_REGISTRY` `selection.rs:35`, the silent
`let Some((fields, children)) = registry(type_name) else { return; }` at `selection.rs:12178`, the
unknown-field push at `selection.rs:12194`, `fn is_validated_root` `selection.rs:13138`, and the
`ROOT_FIELDS.iter().find(...)` gate around the only `validate_selection` call in `validate` at
`selection.rs:13204`.

The control leg inserts a bogus subfield name into each document's root selection and requires
exactly one message naming it. A whole-corpus green without that leg would prove nothing, because the
validator can also stay silent.

## Measured residual — 12 rows cannot reach the subfield check

Recorded as a pinned list, not fixed here. The list goes RED when coverage improves.

| cause | rows |
|---|---|
| no root selection brace (the mutation returns a scalar) | `auth_pages/steps.rs::UPDATE_PROFILE_DOCUMENT`, `dashboard.rs::DESTROY_VIEW_MUTATION`, `records.rs::DESTROY_VIEW_MUTATION`, `records.rs::DESTROY_VIEW_SORT_MUTATION` |
| root never routed through `validate` | `settings.rs::ROLES_QUERY` (`getRoles`) |
| reaches `validate`, invented subfield never reported | `pages/onboarding.rs::SIGN_IN_MUTATION`, `records.rs::CREATE_VIEW_FILTER_GROUP_MUTATION`, `records.rs::DESTROY_VIEW_FILTER_MUTATION`, `validation_rules.rs::VALIDATION_RULES_QUERY`, `validation_rules.rs::CREATE_VALIDATION_RULE_MUTATION`, `validation_rules.rs::UPDATE_VALIDATION_RULE_MUTATION`, `validation_rules.rs::DELETE_VALIDATION_RULE_MUTATION` |

Cause of the last seven, measured: **none of the seven roots has a row in `const ROOT_FIELDS`
(:4006-:4578)**, so the `ROOT_FIELDS.iter().find(...)` guard at `selection.rs:13204` never calls
`validate_selection` for them and an invented subfield is silently accepted. Secondary: for
`createValidationRule`/`updateValidationRule`/`deleteValidationRule` the declared return type
`ValidationRule` (`selection.rs:4585`/`:4601`/`:4594`) has **no** `TYPE_REGISTRY` entry either
(scans of the `const TYPE_REGISTRY` block for the quoted name: 0 hits), so even a `ROOT_FIELDS` row
would still fall through the silent `else { return; }` at `selection.rs:12178`. `signIn`'s type
`AvailableWorkspacesAndAccessTokens` **is** in `TYPE_REGISTRY`, so `signIn` is purely the missing
`ROOT_FIELDS` row. This is an open port-side coverage gap in the validator, not a frontend bug; the
pin states it as a named residual instead of asserting a vacuous pass.

## Non-vacuity — five flips, `flip-26-front-queries.sh`

`sh rust/parity/front-queries-26-2026-12-04/flip-26-front-queries.sh`, one leg at a time,
`cargo test -j 2 -p nudge-server --lib -- every_metadata_query_the_frontend`,
`CARGO_TARGET_DIR=/tmp/nudge-target-meta-converge`, run from `<worktree>/rust`. Raw log:
`out/mc-flip-26.log`; per-leg logs in `out/`. Disk gate stamped before every leg
(avail 25.3–28.9 GiB, above the 8,000,000 KiB line throughout).

| flip | corrupts | RED | GREEN |
|---|---|---|---|
| base | — | — | `PRE_GREEN_RC=0` |
| f1 | `ROOT_FIELDS.iter().any(|(name, _)| *name == field)` → `!=` (`selection.rs:13139`) | `FLIP_RED_RC[f1]=101`, `selection.rs:17604:9`, "metadata roots the router never sends through validate" | `FLIP_GREEN_RC[f1]=0` |
| f2 | `if !fields.contains(&field.name.as_str()) {` → `if fields.contains(...)` (`selection.rs:12194`) | `FLIP_RED_RC[f2]=101`, `selection.rs:17589:13`, "…FLOW_DOCUMENT selection layer" | `FLIP_GREEN_RC[f2]=0` |
| f3 | corpus: root `gettingStartedProgress` → `gettingStartedProgressRenamed` (both groups) | `FLIP_RED_RC[f3]=101`, `selection.rs:17512:9`, "the frontend's metadata-plane root inventory changed" | `FLIP_GREEN_RC[f3]=0` |
| f4 | corpus: `ONBOARDING_STATUS_DOCUMENT` endpoint `Metadata` → `Core` | `FLIP_RED_RC[f4]=101`, `selection.rs:17516:9`, "metadata-plane query constant count" | `FLIP_GREEN_RC[f4]=0` |
| f5 | corpus: `FLOW_DOCUMENT` first piece suffixed `Zz` | `FLIP_RED_RC[f5]=101`, `selection.rs:17542:21`, "…no longer sends the inventoried piece: query CurrentUserOnboardingFlow { currentUser { onboardingStatus previousOnboardingStatus Zz" | `FLIP_GREEN_RC[f5]=0` |

`RESTORED_DIFF_LINES[f1..f5]=0` (byte-exact restore from the pre-run backup of both `selection.rs`
and the JSON). `CORRUPT_f1..f5_APPLIED=1`, `CORRUPT_f1..f5_RC=0`. `FINAL_GREEN_RC=0`.
`SEL_LINES_AFTER=17639`, `INV_MD5_AFTER=e09c88981091193bb165bc87ffc502a2`,
`FLIP_DONE=2026-12-04T03:18:59Z`.

Gate legs: `FMT_CHECK_RC=0`, `CLIPPY_RC=0`, `CLIPPY_WARNING_LINES=0`.

Marker correction, kept visible: the script's first version counted `^error` for
`RED_LEG_COMPILE_ERRORS`, which also matches cargo's `error: test failed, to rerun pass` summary and
therefore read 1 on every red leg. The discriminator is now `^error\[E|could not compile`; re-measured
over the same logs, `CORRECTED_RED_LEG_COMPILE_ERRORS[f1..f5]=0` and every red leg has a real
`test result: FAILED. 0 passed; 1 failed` line naming
`metadata::api::selection::tests::every_metadata_query_the_frontend_emits_meets_the_selection_validator`
(`test_result_lines=1`, `failed_lines=1` in each `LEG[…]` marker). The suite was re-run after
`cargo fmt` fixed one over-long `assert_eq!` at `selection.rs:17589`, so the markers above and the
committed tree agree.

`out/mc26-measure.log` is the earlier run that caught a probe-builder defect, kept as evidence:
inserting a bogus subfield by string position created a second root field, and `select_operation`
panics on `Operation "mutation" has more than one root field.` rather than returning an error. The
span-based `front_root_span` (`selection.rs:17420`) plus paren-depth `bogus_field_probe`
(`selection.rs:17431`) return `None` for scalar roots instead of inventing a multi-root document.
`out/mc26-report.log` is the throwaway 50-row leg report that produced the measured expectations
above (including the eight `UNFLAGGED messages=[…]` rows); that report test was deleted before
commit, and the committed pin holds the same expectations as assertions.

## Fold warning for whoever merges `feature/md-error-envelope`

That branch declares the **same** test and helper names in the same file —
`fn front_metadata_inventory` at its `selection.rs:16074` and
`fn every_metadata_query_the_frontend_emits_meets_the_selection_validator` at its `:16105`. Folding it
onto this branch duplicates both symbols and the crate stops compiling. Recommendation: take this
branch's copy (it adds the piece-identity leg, the control leg, the `getRoles` aggregate and the
12-row residual list) and drop theirs, then re-point their `validate-front-queries.py` at
`rust/parity/front-queries-26-2026-12-04/frontend-metadata-queries.json`.

## Open / blocked

- The two-sided live leg (`validate-front-queries.py`, reference `:3001` with the parity workspace
  `Host:` header) has not run: the reference is down. It is listed in
  `rust/parity/meta-converge/BLOCKED-ON-REFERENCE-2026-12-04.md`. No parity claim is made here for
  what the reference accepts — this pin only locks the port's own validator against the frontend's
  own documents.
- `getRoles` and the seven `ROOT_FIELDS` gaps are port-side holes with no fix attempted in #26.
