# 2026-12-06 - the OBJECT_FIELD_TYPES operand row: what the current tip measures

## Which rev carried the defect

`git merge-base --is-ancestor` on the two revs in play:

- `8979434a` (the move of `("RowLevelPermissionPredicate","operand",
  "RowLevelPermissionPredicateOperand!")` out of `OBJECT_FIELD_TYPES` into `SCALAR_FIELD_TYPES`) is **not**
  an ancestor of `97e98d67`, the tip measured in the coordinator's clone at 15:01Z;
- it **is** an ancestor of `origin/main` (`1b15cb12`), and this lane contains that main
  (`origin/main...HEAD` = 0/4);
- `BM118`'s harness log (`/tmp/gate-BM118-harness.log`, mtime 22:04:xx local) fails at
  `selection.rs:16378` with exactly
  `["Field \"operand\" of type \"RowLevelPermissionPredicateOperand!\" must have a selection of subfields. Did you mean \"operand { ... }\"?"]`,
  and `8979434a` is stamped 22:09 local. The batch judged a snapshot five minutes older than the fix.

Current state of the file on this tip: the row appears once, at `selection.rs:3929`, inside
`SCALAR_FIELD_TYPES` (which starts at `:3366`); the `OBJECT_FIELD_TYPES` block (`:2975` to its `];` at
`:3365`) holds **zero** `"operand"` rows.

## The pin, red before / green after (non-db, `-j 1`, lane target dir)

| leg | command | result |
| --- | --- | --- |
| green now | `cargo test -j 1 -p nudge-server --lib -- --exact metadata::api::selection::tests::the_permission_tree_rejects_fields_the_reference_does_not_expose` | `1 passed; 0 failed`, `PIN_RC=0` - operand-pin-on-tip.log |
| flip: row restored | same row re-inserted as the last entry of `OBJECT_FIELD_TYPES` | `0 passed; 1 failed`, `FLIP_RC=101`, panic `selection.rs:16379` with BM118's exact message - operand-pin-flip-restored-row.log |
| revert | `git checkout -- <file>`, `DIRTY=0` | `OPERAND_IN_OBJECT=0`, operand hit back at `:3929` only |

So the pin is not vacuous: it bites on precisely the table row the coordinator located, and the tree the
supervisor will fold already has that row in the leaf table. No product change was made in this turn.

## The `membersViaSchemaWalk` half needs different numbers

Read from the tracked two-sided contract `rust/parity/permissions/rls-schema-contract.json`
(`RowLevelPermissionPredicateOperand`), the same artifact that settles the shape:

| side | kind | inSchemaTypeList | membersViaTypeQuery | membersViaSchemaWalk |
| --- | --- | --- | --- | --- |
| reference | ENUM | true | **16** | 16 |
| port | ENUM | true | **16** | **0** |

and the walk's own control, printed by the capture to separate "this enum" from "the walk never fills
members" (`capture-rls-schema-contract.py:217-240`):

| side | typeCount | enumsTotal | enumsWithMembers | objectsTotal | objectsWithFields |
| --- | --- | --- | --- | --- | --- |
| reference | 730 | 112 | **112** | 378 | **378** |
| port | 620 | 110 | **0** | 272 | **0** |

Three consequences:

1. The reference's member count is 16, not 17, and both sides answer 16 through `__type(name:)` - the operand's
   label set is already scored two-sided and CLOSED as `PR-112` ("reference 16 labels, port 16, the sets are
   equal").
2. The empty walk is not operand-specific: the port's variable-free `__schema { types { ... } }` returns
   entries with `kind` and `name` but no `enumValues` for **any** of its 110 enums and no `fields` for **any**
   of its 272 objects, while the reference populates 112/112 and 378/378. `kind` reads ENUM on both sides, so
   the operand's kind does not read as an object anywhere in this capture.
3. That whole-plane gap already has a row and it is OPEN: `PR-101` - "a codegen that introspects through
   `__schema` sees an object type with NO fields ... it is the walk's own node map". Fixing the enum walk
   members is `PR-101`'s work, not a second operand defect, and it is not something this batch's blocker needs.

## Why the live leg is being re-measured

`boot-port.sh` does not build - it boots whatever binary is in the lane target dir. The pass that produced
today's `rows=120 CLOSED=112 ... live=1` used
`/tmp/nudge-target-permissions-parity/debug/nudge-server` dated **21:18:40 local**, i.e. before `8979434a`
(22:09 local). Its `PR_RLS ... rule_sql=1 pred_sql=1` readings are real, but they describe the pre-move
binary. `dt-pr-rr.sh` builds `-j 1` into the lane target dir first, stamps `BUILD_RC` + `bin_mtime` +
`operand_in_object`, and only then boots and asks `PR-86/87/88/89/90/122`, so the ledger's live pass and the
folded code agree.

## One wiring line this turn

`measure-batch-ledger.sh:188` copied only
`^PR_(MOVEMENT|TALLY|IDS|XCHECK|REGRESSION|ROW_NO_LONGER_EMITTED|CEILINGED|LIVE|RLS|FIELD)` from the live
leg into the published batch log, so the new `PR_PRECONDITION` lines would have been dropped on the floor and
`objective-audit.py` - which reads only published logs - would keep showing the 28 rows as unexplained lost
readings. `PRECONDITION` is now in that alternation. Measured against the captured offline stderr: the old
pattern publishes 5 `PR_*` lines, the new one publishes 40 (+34 per-row stamps and the
`PR_PRECONDITION_ROWS` summary), `bash -n` rc 0.
