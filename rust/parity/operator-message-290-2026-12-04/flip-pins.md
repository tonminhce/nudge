# Flip evidence for the filter error contract (#290)

Seven one-line breaks of the production writer in `rust/crates/server/src/query/filter/model.rs`, run by
`/tmp/ci290-flips.sh` (log `ci290-flips.log`) and repeated for the last two legs by `/tmp/ci290-flips2.sh`
(`ci290-flips2.log`). Each leg filters the same four pins:

- `query::filter::model::tests::filter_tree_walk_reports_the_captured_errors` (`model.rs:1304`)
- `query::filter::model::tests::a_rejected_filter_leg_answers_the_reference_message_for_its_field_type` (`model.rs:1354`)
- `query::filter::model::tests::the_keyset_and_search_operators_stay_reachable_past_the_type_gate` (`model.rs:1441`)
- `query::filter::model::tests::filter_tree_walk_emits_the_captured_where_expressions` (control: the compile legs, which no flip below touches)

Base leg: `BASE_RC=0`, `test result: ok. 4 passed; 0 failed; 2608 filtered out`. Every flip leg answers
`_RC=101` with `_COMPILE_ERRORS=0` and `_FAILED>=1`, and each restore is byte-exact
(`RESTORE_EXACT model True`, 7 of 7 in the first driver, 1 of 1 in the second). Clean-tree legs after the
flips: `GREEN_RC=0`, `test result: ok. 4 passed; 0 failed` (both drivers).

| flip | site | literal broken | break | legs red | observed | failure identity from the log |
| --- | --- | --- | --- | --- | --- | --- |
| M1 | `model.rs:252-262` (literal at `:260`) | `operators_for_field_type(*field_type).join(", ")` | `String::new()` | 2 | `M1_RC=101`, `M1_FAILED=2` | `filter_tree_walk_reports_the_captured_errors` @ `:1351` assertion `unknown_op` — allowed list came back empty |
| M2 | `model.rs:144-146` (literal at `:145`) | `&& !is_operator_allowed_for_field_type(operator, field_type)` | `&& false` | 1 | `M2_RC=101`, `M2_FAILED=1` | `a_rejected_filter_leg…` @ `:1437` assertion `text contains message` — port fell through to the array-operand message |
| M3 | `model.rs:784` | `return Err(FilterError::FilterValueNotObject {` | `return Err(FilterError::NotOneOperator {` | 1 | `M3_RC=101`, `M3_FAILED=1` | `a_rejected_filter_leg…` @ `:1437` assertion `scalar on uuid message` |
| M4 | `model.rs:154` | `if operator == Operator::Is {` | `if false {` | 1 | `M4_RC=101`, `M4_FAILED=1` | `a_rejected_filter_leg…` @ `:1435` `bad is operand expected the filter to be refused` — the behaviour leg, not a wording leg |
| M5 | `model.rs:263-266` (literal at `:265`) | `{{ <fieldName>: {{ <operator>: <value> }} }}.` | same literal without the final period | 2 | `M5_RC=101`, `M5_FAILED=2` | `filter_tree_walk_reports_the_captured_errors` @ `:1351` assertion `unknown_field` |
| M6 | `model.rs:1052-1057` (literal at `:1055`) | `sub_field.field_type,` | `field_type,` | 1 | `M6_RC=101`, `M6_FAILED=1` | `a_rejected_filter_leg…` @ `:1437` assertion `composite text contains message` — parent type reported instead of the TEXT sub-field |
| M7 | `model.rs:123-128` (literal at `:127`) | `Operator::Search,` (exempt list) | `Operator::Is,` | 1 | `M7_RC=101`, `M7_FAILED=1` (twice, two drivers) | `the_keyset_and_search_operators_stay_reachable_past_the_type_gate` @ `:1465` `search refused: Operator "search" is not valid…` |

M1/M5 kill the pre-existing pin as well as the new one because both assert the same reference strings; that is
the intended coupling (message and pin land together). M2 and M7 are the two-directional pair: M2 proves the gate
rejects an operator outside the per-type allowlist, M7 proves the gate does not reject the operators shipped code
needs (keyset cursors and the tsvector search leg).

## Non-goals recorded while measuring

- `#290` as briefed ("route a scalar operand on a composite filter field to the composite sub-field message")
  describes a leg that already agreed two-sided before the change — the live reference reports the *unknown-field*
  message for `bodyV2` because that key is not on the seeded `person` filter. The divergence that actually
  measured real was the ten-leg operator/field message family in `legs.md`.
- The `in: []` payload keeps the port's `Expected non-empty array` wording and is not claimed as parity: no
  reference answer was captured for it.
