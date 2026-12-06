# BM072's two harness failures: one product fix, one resurrected pin (2026-12-06)

Both verdicts were taken on this lane tip. Stamps first: a canonical leg was live (`nudge-ser` on :3040,
`/tmp/nudge-harness-live` present), so every run here is a **non-db** `--lib` leg with the database env stripped
(`env -u NUDGE_TEST_DATABASE_URL -u NUDGE_REQUIRE_REDIS_TESTS`) and `-j 1` into
`CARGO_TARGET_DIR=/tmp/nudge-target-permissions-parity`. No db_test of `nudge-server` was run against
`nudge_workspace_test`.

## Failure 1 — real, fixed: the enum field was filed in the object registry

`metadata::api::selection::tests::the_permission_tree_rejects_fields_the_reference_does_not_expose` reproduced on
the tip before the change: `FAIL1_RC=101`, `test result: FAILED. 0 passed; 1 failed`, panic at
`metadata/api/selection.rs:16378` with

    ["Field \"operand\" of type \"RowLevelPermissionPredicateOperand!\" must have a selection of subfields. …"]

Cause: `("RowLevelPermissionPredicate", "operand", "RowLevelPermissionPredicateOperand!")` sat in
`OBJECT_FIELD_TYPES` (was :3262-3266). `validate_selection` (:12642) asks `object_field_type` (:12822) whenever a
field carries no subselection, and an entry in that array is the only thing that makes it answer — so a bare
`operand` was refused as if it were an object.

**Direction of the shape, measured, not assumed.** The coordinator's brief had the port declaring a leaf and the
reference exposing an OBJECT; both halves of that are inverted, and the pin is on the leaf side: it asserts the
bare `rowLevelPermissionPredicates{ operand }` selection produces **no** errors (`:16372`-`:16383`), which an
object shape can never satisfy. The tracked reference artifact agrees with the pin:

- `parity/coverage-census-2026-12-05/backend/cc-23-ref-types-kinds.json`: `{"name":
  "RowLevelPermissionPredicateOperand", "kind": "ENUM"}` (the port's own artifact reads the same kind);
- `parity/coverage-census-2026-12-05/backend/cc-enum-labels-ref.json`: `RowLevelPermissionPredicateOperand`
  kind ENUM, 16 labels — `IS, IS_NOT_NULL, IS_NOT, LESS_THAN_OR_EQUAL, GREATER_THAN_OR_EQUAL, IS_BEFORE,
  IS_AFTER, CONTAINS, DOES_NOT_CONTAIN, IS_EMPTY, IS_NOT_EMPTY, IS_RELATIVE, IS_IN_PAST, IS_IN_FUTURE, IS_TODAY,
  VECTOR_SEARCH` — and `selection.rs` `ENUM_VALUES` (:9046) already carries exactly those 16, so the enum itself
  needs no change; only its registration list was wrong.

An ENUM is a leaf type, and the file's own idiom for an enum-typed output field is `SCALAR_FIELD_TYPES` — 9
existing entries do exactly that (`MetadataEvent.type: MetadataEventAction!`, `Workspace.aiChatModelTier:
AiModelTier!`, `BillingSubscription.status: SubscriptionStatus!`, `ViewField.aggregateOperation:
AggregateOperations`, …), while a scan of `OBJECT_FIELD_TYPES` finds **0** entries whose bare type is an enum.
So the fix moves the one tuple to its sibling block (`SCALAR_FIELD_TYPES`, now :3930-3934, beside the other
`RowLevelPermissionPredicate` leaves) and touches nothing else. `validate_selection`'s scalar branch (:12695)
then gives the reference's other direction for free: `operand { … }` now reads "must not have a selection since
type … has no subfields".

Verdict after the move, pin file untouched: `SEL_RC=0`, `test result: ok. 125 passed; 0 failed` for the whole
`metadata::api::selection::tests` module (`operand-fix-selection-leg.log`); the before-red is kept as
`operand-before-fix-red.log`. Nothing was weakened, deleted, `#[ignore]`d or `#[allow]`ed. The two arrays have
exactly one consumer each (`SCALAR_FIELD_TYPES` → :12725, `OBJECT_FIELD_TYPES` → :12822), both inside
`validate_selection`, which is why a move cannot leak into introspection.

## Failure 2 — not a regression here: the pin is not on this tip or on main

`query::entry::graphql::tests::the_core_type_universe_covers_declared_input_types_not_only_scalars` does not
exist on this tip nor on `origin/main`:

- `git grep -c 'the_core_type_universe_covers_declared' <ref> -- rust/crates/server/src/query/entry/graphql.rs`
  → `origin/main` 0 hits, `HEAD` 0 hits; `origin/feature/coverage-census` 1, `origin/feature/meta-converge-2` 1,
  `origin/feature/motion-parity` 1;
- `git log -S` on the same path shows it added by `c93bb917` and **deleted by `898956949`** ("Widen the core
  variable-type universe to the reference's measured accept set"), and `898956949` is an ancestor of
  `origin/main` (`merge-base --is-ancestor` true).

So the tree BM072 compiled re-acquired a pin that main removed — the stale-side fold pattern: a branch that
forked before the deletion merges forward and restores the test, and the gate then reports the resurrected
assertion as product code. Reported panic line `query/entry/graphql.rs:1340` is product code on this tip (a
`find_many` argument list, no assertion), and the same name sits at `:13403` in the coverage-census copy — the
line refers to that tree, not to main's.

**What the resurrected assertion claimed, and what the reference actually answers.** Its body was

    assert_eq!(core_messages("query($f:FilterIs!){ findManyPeople(limit:1){ id } }", RootClassification::Core),
               ["Variable \"$f\" is never used."]);

i.e. it required the core plane to treat `findManyPeople` as served. Measured against the reference today
(anonymous core-plane request, read-only, no token write):

    REF_PROBE_CODE=200
    {"errors":[{"message":"Cannot query field \"findManyPeople\" on type \"Query\".", … "GRAPHQL_VALIDATION_FAILED"}]}
    REF_CORE_QUERY_FIELDS=116  REF_HAS_findManyPeople=False  REF_HAS_findManyCompanies=False

(`ref-core-findmanypeople-probe.sh`, output `ref-core-findmanypeople-probe.txt`). The reference names the root
unserved — byte-for-byte the message the port produces, from `CORE_ROOT_FIELDS = ["coreWorkflows",
"answerToolCall", "__typename"]` (`query/entry/graphql.rs:3987`). The port never lost `findManyPeople`; it never
had it on the core plane, and that is the reference's shape. `898956949` deleted the pin because it asserted the
opposite of the measured accept set.

The properties that pin replaced are live and green on this tip: `an_unknown_core_root_names_the_field_before_its_
undefined_variable` (:13299), `an_unknown_core_root_names_the_field_before_its_unused_variable` (:13312),
`the_core_plane_names_a_workspace_input_type_as_unknown` (:13416),
`the_core_variable_type_universe_is_the_measured_names_and_not_the_declared_schema` (:13437) and
`the_core_root_catalog_matches_the_roots_the_handler_serves` (:13552), which pins
`assert!(!core_root_field("findManyPeople"))` alongside the deliberately dropped roots.

**For the next fold:** keep main's version of `query/entry/graphql.rs` (the test stays deleted); if a lane needs
the `FilterIs` acceptance property, it belongs in the universe loop at :13437, which asserts it without claiming a
root the reference refuses.
