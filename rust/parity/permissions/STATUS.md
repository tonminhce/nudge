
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
