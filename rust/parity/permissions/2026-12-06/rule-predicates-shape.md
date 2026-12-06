# `RowLevelPermissionRule.predicates` — asked the reference, it is not there (2026-12-06)

The batch item said the port refuses a subfield the reference exposes, and that the tree is therefore missing a
field. Asked the other way round: the reference was queried with a live token and it refuses the same subfield.

`probe-rule-write-surface.sh` against `http://127.0.0.1:3001/metadata` (`REF_MINT_RC=0`, `REF_TOKEN_LEN=668`, and
the same probe returned 14 and 11 fields for the sibling types, so the frame is a live answer, not a dead-token
empty list):

| type | reference fields | port tree |
| --- | --- | --- |
| `RowLevelPermissionRule` | 7 — `id, objectMetadataId, canCreateRecords, canReadRecords, canUpdateRecords, canSoftDeleteRecords, canDestroyRecords` | `selection.rs:1009-1019`, the same 7, `children=&[]` |
| `UpsertRowLevelPermissionRulesResult` | 3 — `rules!`, `predicates!`, `predicateGroups!` (all NON_NULL, siblings) | `selection.rs:336-345`, the same three with children mapped |
| `RowLevelRecordsPermissions` | 10 — incl. `predicates`, `predicateGroups`, `unreadableFields`, `uneditableFields` | `selection.rs:1296-1313`, the same 10 |
| `RowLevelPermissionPredicate` | 14 — incl. `operand: RowLevelPermissionPredicateOperand!` | `selection.rs:1040-1058`, the same 14 |
| `upsertRowLevelPermissionRules` | args `[('input','UpsertRowLevelPermissionRulesInput')]`, `REF_MUT_ROOTS=299` | `RowLevelPermissionRuleInput` carries `predicates` as an INPUT field (`:10778`) |

So the relation is one-directional on both planes: the predicate carries `rowLevelPermissionRuleId`, and the
upsert RESULT flattens `predicates` beside `rules`. There is no `RowLevelPermissionRule.predicates` to expose, and
adding one to the tree would be the divergence — it would also break the pins at `:17565` (the result's three
siblings) and `:16342` (the reference's field lists). The refusal the leg saw is the reference's own message, which
is what `PR-90` records.

## What actually made PR-86/87/88 unmeasurable

The leg's own document. `add_rule` selected the subfield INSIDE the rule:

    "{ rules{ id canReadRecords predicates{ id operand value } } } }"   # census copy, main tip :1507

A GraphQL validation failure refuses the whole operation, so the rule never persisted: `rule_sql=0 pred_sql=0`,
and the "control/narrow FAIL" readings were the unfiltered baseline. The lane copy already writes the reference's
shape — `parity/permissions/emit-permission-rows.py:1848-1852` selects `{ rules{ id canReadRecords } }` and puts
the predicates in the INPUT (`:1852`, where the reference does), proving the predicate value from SQL
(`pred_sql`) instead of from an echo that cannot exist. Measured with that shape, the writes land:

    PR_RLS … rule_sql=1 pred_sql=1 perm_write=http=200 rows=1 rule_write=http=200 rules=1 setup_landed=True
           control=0 narrow=2/3 restore=1/1 verdicts=deny:PASS control:PASS narrow:PASS restore:PASS

## The wiring change, since the PR instrument is this lane's now

`rust/tools/measure-batch-ledger.sh` resolved every family's emitter under `ROW_DIR`
(`:89 = rust/parity/coverage-census-2026-12-05`), and both PR halves were stale there: the emitter (the selection
above) and the baseline (that copy's `ledger-rows.md` holds **0** `| PR-` rows since `9ce8a789`, while
`rust/parity/permissions/ledger-rows.md` holds the 120 published rows). The tool now resolves the PR leg to the
lane copy and the lane region, with author knobs `PR_FAMILY_EMITTER` / `PR_FAMILY_LEDGER`, and prints the
resolution as `PR_LEG_SOURCE=… PR_LEG_LEDGER=…` next to `PR_LIVE_LEG_RC` so a batch log names the instrument that
scored the rows. The other families keep their existing call byte-for-byte. The live pass writes
`--json "$ROW_DIR/permissions/pr-rows.json"`, the tracked artifact the batch publishes, unchanged.

Proof of the resolution, offline pass on this tip: `PR_TALLY rows=119 CLOSED=79 OPEN=5 OPEN-PLANE=0 CEILING=34
leg_files=8 live=0`, `LEG_RC=0`, `GRAMMAR_RC=0` (`check-ledger-grammar.py` on the lane region: violations 0).
Offline scores the root-surface rows CEILING by design, and the emitter says so per row — `PR_CEILINGED PR-92:
ledger CLOSED -> measured CEILING - this run could not ask the question, which is a lost reading, not a
regression` — so a lost reading can no longer masquerade as a CLOSED row.

## The driver had the same hole

`dt-pr88-live-when-clear.sh` exported `NUDGE_PORT_ORIGIN` / `NUDGE_PORT_TOKEN_FILE` / `NUDGE_PARITY_DB` but ran
`--check --live` **without** `--ledger`, so its `PR_REGRESSION` half compared every row against the empty census
baseline: a clean log from that run meant nothing. It now passes `--ledger …/parity/permissions/ledger-rows.md`
(`bash -n` clean, re-armed as pid 15730, log `/tmp/dt-pr88-live-3.log`). The last pass that did run end-to-end
printed `LIVE_ENV origin=http://127.0.0.1:3114 parity_db=nudge_ui_parity token_present=yes`, `EMIT_RC=0`,
`PR_TALLY rows=120 CLOSED=112 OPEN=5 CEILING=2 live=1` and `PR_LIVE_TOKEN initial=alive reused=299/162`.

## For the census copy

One line, when its owner wants it (main tip `parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py:1507`):

    -                     "{ rules{ id canReadRecords predicates{ id operand value } } } }",
    +                     "{ rules{ id canReadRecords } } }",

plus `_frame_err` and the `setup_landed` gate, so a refused write prints CEILING with the refusal instead of an
enforcement verdict. Nothing in `rls.rs` is involved: the engine never saw the request.
