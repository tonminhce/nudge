# Why BM042 scored PR-86/87/88 as an RLS fail-open, and what the engine actually does (2026-12-06)

Forwardable to whoever owns `rust/parity/coverage-census-2026-12-05/` and `rust/tools/measure-batch-ledger.sh`.
Nothing here is a product fix request: the row-level engine is fail-closed. The instrument that judged it is not.

## What the batch measured, verbatim

`/tmp/measure-ledger-bm042.log:149-157` (the run whose block is published on `origin/main`):

    PR_LIVE origin=http://127.0.0.1:3027 answered=yes mutation_fields=299 query_fields=162 reason=ok
    PR_RLS legs=5 live=1/3 marked=2/2 denied=200(-) control=3 narrow=3/3 restore=1/1 rule_sql=0 pred_sql=0 \
           swept_persons=0 swept_perm=0 swept_rules=0 target=1->1 echo=None \
           verdicts=deny:FAIL control:FAIL narrow:FAIL restore:PASS
    PR_REGRESSION PR-86: ledger CLOSED -> measured OPEN   (x3, PR-87, PR-88)
    PR_LIVE_LEG_RC=1 / ROW_FAMILY_LIVE_REGRESSION=1

Two fields decide the reading: **`rule_sql=0` and `pred_sql=0`**. Those are SQL censuses of
`core."rowLevelPermissionRule"` / `core."rowLevelPermissionPredicate"` for the leg's own workspace, taken *after* both
`add_rule` calls. Zero means **no rule and no predicate ever existed** for that role. So `control=3` and `narrow=3/3`
are not "an unmatched predicate served everything" — they are "there was no rule to apply", i.e. the unfiltered
baseline. The publish that stopped was right to stop; the verdict it recorded is not a code verdict.

## Why the write landed nothing

The emitter the batch runs is `ROW_DIR=rust/tools/measure-batch-ledger.sh:89` ->
`rust/parity/coverage-census-2026-12-05/permissions/emit-permission-rows.py`, whose `add_rule` (main tip `:1504-1515`)
still selects the predicate list inside the mutation's payload:

    "{ rules{ id canReadRecords predicates{ id operand value } } } }"      # :1507

The port now refuses that subfield, with the reference's own message. The proof is in the SAME published block, one
row further down (`rust/UI_PARITY.md`, `PR-90`):

    | PR-90 | CEILING | the row-level-permission behaviour leg did not answer this batch: the rule mutation never
    answered, so the echo was not observed (error=Cannot query field "predicates" on type
    "RowLevelPermissionRule".) |

A GraphQL validation failure refuses the whole operation — the rules are not written either. The leg then reads the
unfiltered table and reports a bypass. That is the same mechanism this lane already fixed in its own copy of the
emitter (`rust/parity/permissions/emit-permission-rows.py`), where the stamp now reads
`perm_write=http=200 rows=1 rule_write=http=200 rules=1 setup_landed=True … rule_sql=1 pred_sql=1` and the four
verdicts are `deny:PASS control:PASS narrow:PASS restore:PASS`.

## What the engine really does with an unmatched predicate (read-path anchors)

| case | code | verdict |
|---|---|---|
| role allowed on the object | `rls.rs:368-369` `if object.operation_allowed(operation) { return Ok(None) }` | no filter, by design |
| permission payload absent | `rls.rs:361-363` -> `Ok(None)` | **the only allow-all door**; it is the loader's contract, not the predicate evaluator's |
| object not globally readable, no rules | `rls.rs:371-373` `if rules.is_empty() { return Ok(Some(unsatisfiable_filter())) }` | deny-all |
| rule whose predicates all get grouped/dropped | `rls.rs:457-491` `combine_compiled_filters(JoinOp::And, filters)` + `:822-825` empty -> `unsatisfiable_filter()` | deny-all |
| relation hop disabled / member value null / empty array value | `rls.rs:561-567`, `:579-581`, `:599-601` | deny-all |
| what "deny-all" compiles to | `rls.rs:1282-1290` a literal `FALSE` AND-clause, zero params | excludes every row |

A predicate that matches nothing is a normal `WHERE "title" = :p0` with a param no row carries: 0 rows. There is no
code path that turns an unmatched predicate into "pass everything through".

## The pin, on this lane tip

`rust/crates/server/src/query/runner/rls.rs`, test `a_row_level_rule_can_only_narrow_never_widen` (three arms, all
DB-free — the pool is `connect_lazy`, nothing acquires a connection):

1. an `IS` predicate carrying a value no row can carry (`PR-LEG-NO-SUCH-VALUE`) still renders the `"title"`
   comparison **and** carries that value as a bound param — the predicate was not dropped;
2. a rule with an empty predicate list renders exactly `(FALSE)` with zero params — absence denies, it does not widen;
3. a predicate naming a field the schema does not have returns
   `RunnerError::Code { code: "RECORD_PERMISSION_QUERY_INVALID", message: "Field metadata not found…" }` — the leg
   errors rather than serving unfiltered rows.

Flip proof (to be attached below once run): removing arm 2's `unsatisfiable_filter()` in favour of an empty filter
list must turn arm 2 red.

## The two repairs, pick one

**(a) Point the PR family at this lane's emitter.** `measure-batch-ledger.sh:193`'s spec entry
`"PR:permissions:emit-permission-rows.py"` resolves under `ROW_DIR` (the census dir). The PR rows already live in
this lane's region (`9ce8a789` moved them, and `origin/main:rust/parity/coverage-census-2026-12-05/ledger-rows.md`
now holds **0** `| PR-` rows), so the census emitter is a writer with no region left to write. One path change makes
the batch use the copy that stamps its own preconditions.

**(b) Port three edits into the census copy** (main-tip line numbers):
- insert `_frame_err(body)` (lane copy `:1638`) above `_rls_run` (`:1396`);
- in `add_rule` (`:1504-1515`) drop ` predicates{ id operand value }` from the selection and return
  `"err": _frame_err(body)` instead of building `echoed` from it;
- after `res["perm_ids"] = perm_ids` (`:1502`) add `res["perm_leg"] = {"http": flip[0], "rows": len(perm_ids), "err": _frame_err(flip[1])}`,
  then at the verdict block (`:1607` stamp, `:1683` per-leg gate) add the `setup_landed` gate: when
  `rule_sql`/`pred_sql` read 0, every live leg must emit `CEILING` with the reason naming which write refused, not
  `OPEN`.

Either way the leg should also mint its own token and probe it before asking, because a batch lives longer than the
reference's ~30-minute token: `python3 rust/tools/mint-reference-token.py /tmp/nudge-ref-creds.json
/tmp/ref-token-<lane>.json`, then a countable request (`__schema { queryType { name } }` or the object census) whose
count must be non-zero before any row is written. The live enforcement legs themselves need only the PORT token
(`NUDGE_PORT_TOKEN_FILE`, default `/tmp/nudge-token-mine.json`).

## What the next batch will print if the repair lands

`PR_RLS … perm_write=http=200 rows=1 rule_write=http=200 rules=1 setup_landed=True … verdicts=deny:PASS control:PASS
narrow:PASS restore:PASS` and no `PR_CEILINGED` lines; PR-86/87/88 read CLOSED from that pass. If instead
`setup_landed=False`, the rows read CEILING with the refused message in the reason cell, and the batch publishes a
named instrument gap rather than a false bypass.
