
## 15:09Z local - BM072 verdicts: operand moved to the leaf registry, findManyPeople proven reference-side
BM072 FAILURE 1 reproduced (FAIL1_RC=101, selection.rs:16378). The reference artifact reads
RowLevelPermissionPredicateOperand kind ENUM with the 16 labels already in ENUM_VALUES, so the operand field
moved from OBJECT_FIELD_TYPES to SCALAR_FIELD_TYPES (selection.rs:3262 -> :3930); pin untouched.
After: SEL_RC=0, 125 passed / 0 failed for metadata::api::selection::tests. FAILURE 2 is not this tree:
the named test is absent from HEAD and origin/main (deleted by 898956949) and lives only on 3 stale lanes.
The reference /graphql answers Cannot query field "findManyPeople" on type "Query" with 116 query fields,
matching CORE_ROOT_FIELDS=3. clippy -j 1 --workspace --all-targets -D warnings CLIPPY_RC=0, FMT_RC=0.
Evidence: bm072-two-verdicts.md, operand-before-fix-red.log, operand-fix-selection-leg.log,
ref-core-findmanypeople-probe.txt. Live gate leg noted before every run; only non-db --lib legs were taken.

## 15:09Z local - merged origin/main (541979b8) and re-verified
Merge brought 0 .rs delta (git diff --name-only HEAD^1 HEAD -- "*.rs" empty), so main still owns the two lint spots.
Merged-tip legs, non-db with the db env stripped beside a live gate: FMT_RC=0 and MERGED_RC=0 with
145 passed / 0 failed across metadata::api::selection::tests + query::entry::graphql::tests::the_core*.
First merged-leg attempt printed MERGED_RC=1 with no test result line: cargo test takes ONE positional
TESTNAME, extra filters belong after "--". Fixed, not a code red.

## 22:15 local (15:15Z) - the predicates shape asked the reference, and the PR instrument rewired

The batch item had the direction inverted. Reference `/metadata` with a live token (`REF_TOKEN_LEN=668`,
`REF_MINT_RC=0`): `RowLevelPermissionRule` = 7 fields, NO `predicates`; `predicates` sit on
`UpsertRowLevelPermissionRulesResult` (`rules`/`predicates`/`predicateGroups`) and on
`RowLevelRecordsPermissions`. The port tree matches all four types, so no field is missing from it - the leg
document was the defect (census emitter `:1507` selected `predicates` inside the rule, which refuses the whole
mutation and produced `rule_sql=0`).

Wiring, now that the PR instrument belongs to this lane: `measure-batch-ledger.sh` resolves the PR leg to
`rust/parity/permissions/emit-permission-rows.py` and `ledger-rows.md` (knobs `PR_FAMILY_EMITTER` /
`PR_FAMILY_LEDGER`) and stamps `PR_LEG_SOURCE=` / `PR_LEG_LEDGER=`; other families keep their old call.
Offline proof on this tip: `rows=119 CLOSED=79 OPEN=5 CEILING=34 LEG_RC=0 GRAMMAR_RC=0`. The live driver also
lacked `--ledger`, so it judged against the empty census baseline; added and re-armed (pid 15730,
`/tmp/dt-pr88-live-3.log`). `metadata/api/graphql.rs` untouched - the auth lane owns it now.

Evidence: `rule-predicates-shape.md`, `probe-rule-write-surface.sh`, `probe-predicates-shape.sh`,
`ref-rule-write-surface.txt`, `ref-rule-tree-kinds.txt`, `pr-wiring-offline-leg.txt`.

## 22:2x local (15:2xZ) - the diagnostic pins, the 28 lost readings, and main's fold

- Flip witness for the variable-validation diagnostic landed in
  `2026-12-06/diag-flips-and-re-score.md`: base 11/0, blind `known_type` 10/1 at
  `metadata/api/graphql.rs:2354`, empty candidate list 11/4, restored 15/0, `FMT_RC=0`. All non-db: the
  canonical gate was live for the whole session (`pgrep -f 'test-workspac[e].sh'` = 2).
- My own relayed count was wrong and is corrected: `objective-audit.py` caps its LOST READINGS listing at
  twelve ids (`lost[:12]`), the family's real number is **28** (`dt-lost-readings-full.py`, identical on
  HEAD and origin/main, source log `batch-bm063/measure-ledger-bm063.log`).
- `emit-permission-rows.py` now prints `PR_PRECONDITION <id> reason=...` + `PR_PRECONDITION_ROWS=<n>` so a
  lost reading names its precondition (22 root-surface / 5 field-level / 1 row-level behaviour). Measured:
  34 ceilings, 26 distinct reasons. The generic `PR_CEILINGED` text stays in the census lane's shared
  `parity_row_contract.py`, which this lane does not edit.
- `origin/main` advanced to `1b15cb12` and folded the lane; the lane then merged main back clean
  (`MERGE_RC=0`, tip `d64cd4db`, 0/2), pins re-run green on the merged tip.

## 22:30 local (15:30Z) - the live pass landed: PR is 112 CLOSED / 5 OPEN / 2 CEILING, closed_to_open=0

- The waiter's 15:23:01Z pass ran off the merged build and printed
  `PR_TALLY rows=120 CLOSED=112 OPEN=5 OPEN-PLANE=0 CEILING=2 live=1` with
  `closed_to_open=0 tracked_absent=0 closed_to_ceiling=0`: the 28 lost readings are resolved, and the five
  field-level legs reported `verdicts=mask:PASS reject:PASS write:PASS label:PASS restore:PASS`.
- Only `PR-99` (reference refuses the list it declares, port answers `Role not found`) and `PR-115`
  (`WorkflowStepStatus` `__type: null` on all four sides) stay CEILING, each with its reason in the row.
- `rust/parity/permissions/ledger-rows.md` already carries this live reading; `check-ledger-grammar.py` on
  it: `inside_rows=120 bad_state=0 bad_cells=0 dups=0[] violations=0`.
- Caveats in `2026-12-06/diag-flips-and-re-score.md` (5b): the pass pre-dates the `PR_PRECONDITION` commit,
  and the driver wrapper died after `CLEAR` while its child's artifacts completed - no `LIVE_DONE` line.

## 22:40 local (15:40Z) - the batch blocker was a pre-fix snapshot; the row is already in the leaf table

- `8979434a` (the `operand` move) is not an ancestor of the tip the coordinator measured (`97e98d67`) and is
  five minutes newer than BM118's harness leg, whose red is
  `Field "operand" ... must have a selection of subfields` at `selection.rs:16378`.
- Pin witness on this tip: green `1 passed; 0 failed` (`PIN_RC=0`); restoring the row into
  `OBJECT_FIELD_TYPES` reproduces BM118's message exactly (`FLIP_RC=101`, panic at `:16379`); reverted,
  `DIRTY=0`. Details and the corrected walk numbers in `2026-12-06/operand-table-flip.md`.
- Premise corrections from the tracked contract: the reference's operand enum is **16** members (not 17) and
  both sides answer 16 via `__type` (`PR-112` CLOSED); the port's empty `membersViaSchemaWalk` is the whole
  `__schema` node map (0/110 enums, 0/272 objects vs the reference's 112/112, 378/378) and is already scored
  OPEN as `PR-101`, not an operand-specific defect.
- The 15:23:05Z live pass booted a binary dated 21:18:40 local, i.e. pre-move. `dt-pr-rr.sh` now builds
  `-j 1` into the lane target dir, stamps `BUILD_RC`/`bin_mtime`/`operand_in_object`, then re-asks
  `PR-86/87/88/89/90/122`.

## 22:45 local (15:45Z) - the spec-meta pin is green here, and it is not a db leg at all

- `metadata::api::selection::tests::every_spec_meta_type_resolves_as_an_object_and_answers_its_own_field_list`
  (`selection.rs:19680`) is a plain `#[test]` with no `await`, pool or `test_support` call in its body
  (checked over `:19680-19760`), so it never needed Postgres: running it here with the plane healthy gives
  `1 passed; 0 failed`, `SPECMETA_RC=0` (specmeta-pin-on-tip.log). Any red another session saw on it while the
  Docker VM was down cannot have come from this leg's own dependencies.
- `measure-batch-ledger.sh:188` now forwards `PR_PRECONDITION` into the published batch log (measured: old
  pattern 5 lines vs new 40 from the same capture), otherwise the audit keeps printing 28 lost readings with no
  reason attached even after the wiring lands.
- `dt-pr-rr.sh` rebuilt the lane server (`Finished dev profile ... 1m 15s`, binary `22:35:23`, tree shows
  `operand_in_object=0 operand_in_scalar=1`). Its own `BUILD_RC=1` marker is a script bug: the
  `operand_in_object=$(... | grep -c ...)` assignment immediately above the `say` line returns 1 on a zero
  count, so `$?` at `say` time is grep's, not cargo's. The fix is to capture `build_rc=$?` right after the
  subshell; deliberately NOT edited while that process is mid-run (bash reads scripts as it executes).

## 2026-12-06 23:1x local - the enforcement leg's cause, the stamps, the marker pair

- PR-86/87/88 read OPEN because the leg's own `upsertObjectPermissions` document selected `id`, which the
  reference does not declare (`ref-object-permission-type.txt`, 9 fields) and the port does not declare
  (`selection.rs:3778-3784` + `:3177-3186`). The write never landed, `canReadObjectRecords` stayed true, and
  `rls.rs:368` returned no filter - every record census described an unrestricted workspace. Fixed the document
  and made `setup_landed` require all five persisted counts, so a leg that cannot ask emits CEILING.
- New stamps `PR_RLS_PERSISTED` / `PR_RLS_EXCLUDED` / `PR_RLS_CAUSE`, proved across three scenarios with a
  deterministic fake of the SQL/HTTP surface (`dt-rls-stamp-test.py` -> `rls-stamp-test-out.txt`,
  `DISTINCT_CAUSES=3`).
- `ledger-rows.md` wraps its 120 rows in `GENERATED permissions-rows` (:31/:154) around `census-pr-rows`
  (:32/:153) with the table header outside; `measure-batch-ledger.sh`'s `write_region` now takes the family's
  ledger as a fourth argument and the PR call site passes `$PR_LEG_LEDGER_PATH`, which is what BM120-BM124's
  `PR_BLOCK_UNMARKED=1 pairs=0/0 rows_not_written=114` was actually missing. Branch proof in
  `wr-branch-test.log`.
- No product edit yet: the enforcement path was never exercised. If the live re-measure says
  `runtime_admits_what_the_rule_excludes`, the fail-closed sites are `rls.rs:364-365`/`:164` (missing object
  permission row admits when `deny_missing` is false) and the absent `operand_supported` guard in
  `compile_predicate` (`rls.rs:545+`, compare `:1028-1030`).

## 2026-12-06 16:17Z - RR2 live pass closed the open question, no product edit

`bash rust/parity/permissions/2026-12-06/dt-pr-rr2.sh` on `c06cd24f` (port 3114, `nudge_ui_parity`, lane target
dir, `-j 1`) stamped `PR_RLS_PERSISTED obj_perm_read_off=1 ctrl_rules=1 ctrl_preds=1 allow_rules=1
allow_preds=1`, `PR_RLS_EXCLUDED control=3 narrow=1 served=0/2 live=3`, `PR_RLS_CAUSE=enforcement_answers`,
`PR_TALLY rows=120 CLOSED=112 OPEN=5 CEILING=2`. Keyed by id, the live reading and the published region agree on
every state: `STATE_DIFFS=0`. PR-86/87/88/89/90/122 all read CLOSED with real port cells (`403 PERMISSION_DENIED`
while 3 rows are live; `served=2 == marked=2 of live=3`; control `served=0 of live=3`).

Consequence for the fleet: the `PR_REGRESSION PR-86/87/88` abort condition cannot fire on this tip, and
`write_region` now writes this file (`measure-batch-ledger.sh:202`), so the next batch refreshes the region
instead of leaving last run's reading published.

Remaining open in the tier (unchanged by RR2, all of them shape rows, not enforcement): PR-100/101
(`ROOT_FIELDS` descent - meta-converge's file), PR-106/PR-120/PR-121 (unknown-type message family), PR-118
(OPEN-WORDING), plus PR-99 and PR-115 as CEILINGS. Two drifts to expect in the batch's own write, both cosmetic:
the renderer labels the two-sided cells since `65f82177`, and its row order is not numeric.

## 2026-12-06 16:35Z - rr4 reproduces on a tip with all three fixes, and the double mint is gone

`RUN_TAG=rr4` on `f3882843` stamped `minted=yes used=minted verdict=minted_countable token_fp=6b6e086e58`,
`PR_RLS_MATERIAL live_rows=4 marked_rows=2 rule_rows=2 pred_rows=2 perm_rows=1 has_material=yes`,
`PR_RLS_LEGS planned=5 judged=4 unjudged=none reason=ok`, `PR_RLS_EXCLUDED control=4 narrow=2 served=0/2 live=4`,
`PR_RLS_CAUSE=enforcement_answers`, `PR_TALLY rows=120 CLOSED=112 OPEN=5 CEILING=2`, `GRAMMAR_RC=0`. PR-86/87/88/89/90/122
CLOSED again on a bigger fixture (seeded 2->4 persons vs RR2's 1->3), so the reading is not one run's accident.

Also measured: BM126's refusal was timing, not a defect - its PR leg ran `16:16:46Z-16:17:12Z` on `TIP=9eabae2e`
and printed the pre-fix `perm_write rows=0 err=Cannot query field "id"...`, while `fe19bc61` reached main at
16:17:34Z. `grep -c PR_RLS_PERSISTED /tmp/measure-ledger-bm126.log` = 0.

Open item handed to the fold: the live stamp showed both `live_legs` and `rls_legs` minting (sibling name chained to
`-pr-pr.json`). Fixed by memoizing one mint per origin per process and stripping the `-pr` stem before re-deriving;
`dt-rls-stamp-test.py` now carries a `MEMO probes=2 mints=1` case for it.

## 2026-12-06 17:25Z - merged main, re-passed the stamp test on the merged tree, tip is fold-ready

`git merge origin/main` (main was `7685d8eb`) landed clean as `90b8a0d2`; `git merge-base --is-ancestor origin/main HEAD`
= yes, so the branch contains every published batch. `72d53d5d`/`a70a2fbd` rewrote `ledger-rows.md` and
`unvalidated-roots.json` on main, so the lane literals were re-grepped on the merged tree rather than assumed:
`PR_RLS_CAUSE=2 PR_RLS_MATERIAL=2 PR_RLS_LEGS=2 _LEG_MINTED_TOKENS=3 reuses_this_runs_own_mint=1
nothing_to_measure=2 PR_REGION_TARGET(measure)=1 rows=120 GRAMMAR=violations=0`.

`python3 2026-12-06/dt-rls-stamp-test.py` on the merged tree: `rc=0`, `DISTINCT_CAUSES=4`
(`setup_write_did_not_persist` / `nothing_to_measure` / `runtime_admits_what_the_rule_excludes` /
`enforcement_answers`), `TOKEN_LINES=4 MINTED_YES=4 USED_MINTED=4 DISTINCT_FP=4`, `MEMO probes=2 mints=1`,
0 MISMATCH. That leg is pure python with a fake `_pg`/`_http`, so it ran beside the live fleet without touching
`nudge_workspace_test` or a port.

Row states on the pushed tip: `112 CLOSED / 5 OPEN / 1 OPEN-WORDING / 2 CEILING`, and
`| PR-86 | CLOSED |`, `| PR-87 | CLOSED |`, `| PR-88 | CLOSED |` - the same three the BM126 publish refused.

Closed question from the last report, measured per commit rather than assumed. Counting rows inside the marker
boundaries (my earlier `grep -c` was the artifact - it matched a pattern containing alternation):

| commit | `census-pr-rows` rows | carrying the `reference `/`port ` label |
| --- | --- | --- |
| `b227017b` (BM127) | 120 | **22** |
| `72d53d5d` .. `7685d8eb` | 120 | 120 |

The emitter has exactly one row printer (`emit-permission-rows.py:546`) and it labels both cells unconditionally, so
a 22/120 region cannot have come out of the current instrument: BM127 spliced a row file that pre-dates the label
format (its PR-2 reference cell is a raw `{'status': '200', 'rows': 100, ...}` repr), and the very next commit
published the labelled rendering for all 120. The published ledger on current main therefore agrees with what the
instrument emits; nothing is outstanding on cell format. What is NOT settled is which step handed BM127 the stale
file - that belongs to the batch wiring, and it is a format-only question, not a state one.
