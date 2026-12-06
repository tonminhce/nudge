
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
