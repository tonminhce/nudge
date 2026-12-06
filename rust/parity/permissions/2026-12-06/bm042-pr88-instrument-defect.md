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

Flip proof, run on this tip: base `test result: ok. 19 passed; 0 failed` (`/tmp/pr88-restore.log`); rewriting
`compile_rule`'s empty case to emit a trivially-true `1 = 1` gives `FLIP_RC=101` with `18 passed; 1 failed`, and the
one FAILED leg is this pin, panicking at `rls.rs:2888` (arm 2). No sibling leg moved, so the pin is the exact witness
for the alleged allow-all. Flip log: `rust/parity/permissions/2026-12-06/rls-narrow-flip.log`.

## The `None` the coordinator read is a caller contract, and the caller denies

`row_level_rule_filter` (`rls.rs:903-936`), `row_level_group_filter` (`:938`), `row_level_predicate_filter` (`:989`)
are the SNAPSHOT evaluator used by the record-event fan-out, and they answer `Option<Value>` where `None` means
"nothing expressible". Two properties make that fail-closed rather than allow-all:

- `:915` and `:928` use `?`, so one inexpressible predicate voids the WHOLE rule - the function never returns a
  partial (weakened) filter;
- `:931-935` returns `None` for an empty filter list, and its only caller, `events/record.rs:309-318`,
  is `rules.iter().any(|rule| row_level_rule_filter(...).is_some_and(|f| record_matches_filter(...)))` -
  `None` short-circuits to *not admitted*. The sibling doors in the same function are closed too:
  `record_read_access` denies on an absent snapshot source (`record.rs:344-346`) and on an empty rule list
  (`:355-357`).

So `None` never reaches a query as "no restriction". A second pin makes that permanent:
`events::record::tests::a_row_level_rule_that_cannot_be_evaluated_admits_no_record_event` - three unevaluable rule
shapes (no predicates, `IS` with an empty value, a relation-typed predicate) each receive NO record event, with a
working `IS "Engineer"` control in the same test so the silence cannot come from delivery being broken. The existing
`subscribers_that_cannot_read_a_record_receive_no_event_for_it` (`record.rs:866`) already pins the unknown-field shape
at `:956`.

Flip proof for that pin, run on this tip (`rls-snapshot-pin.log`, `rls-snapshot-flip.log`): base
`test result: ok. 1 passed; 0 failed`. The flip replaces `row_level_rule_filter`'s `0 => None` with `0 => Some(json!({}))`,
which is exactly the semantics the coordinator read into it - `snapshot.rs:156` treats an empty filter object as
"matches every non-soft-deleted row", so the bare rule becomes allow-all. `FLIP_RC=101`, one FAILED leg, panicking at
`events/record.rs:1048` with the message `bare received an event`. No sibling leg moved.

The whole-file replace had to be scoped to the function body: the text `match filters.len() { 0 => None, 1 => filters.pop(),`
occurs TWICE on this tip (`row_level_rule_filter:931` and `row_level_group_filter`), so an unscoped anchor is ambiguous -
the first flip attempt measured `FLIP_ANCHOR_HITS=2` and refused to run (`exit 9`) rather than editing both.

## The leg now asks with a token it minted itself

`live_legs()` used to read `NUDGE_PORT_TOKEN_FILE` and trust it. A batch lives longer than the token, and a dead token
does not fail - it answers with a well-formed frame naming nothing, which is the reading that produced BM042's
`control=3`. The lane emitter now has `_ensure_live_token(origin, token_file)`: it probes the handed token with a
countable request (`__schema` root-name counts), mints a fresh one through `rust/tools/mint-port-token.py` when the
probe comes back empty, re-probes, and only then asks. The caller's file is never overwritten - a fresh token goes to a
`<stem>-pr.json` sibling. The outcome prints on every run as

`PR_LIVE_TOKEN initial=alive|dead|absent|unreadable minted=yes|no(rc=N) reused=<muts>/<qrys> reask=<muts>/<qrys> token_file=… why=<named precondition>`

`PR_LIVE_TOKEN` is deliberately prefixed with the family the batch already greps (`measure-batch-ledger.sh:175`), so no
tool edit is needed to keep the stamp in the gate log. When minting cannot succeed the leg still returns the original
path, the rows fall to `CEILING` with the reason, and the printed `why=` names which precondition failed.

Branch proof (`leg-token-proof.log`, driver `/tmp/pr-token-proof.py`, run against a booted lane port on 3115 with the
entry line stripped so `main()` never executes - `ENTRY_HITS=1 ENTRY_PRESENT_AFTER_STRIP=False`, `HELPER_DEFINED=True`):

| branch | stamp | returned path |
| --- | --- | --- |
| live token handed in | `initial=alive reused=299/162` | unchanged |
| token replaced with a bad signature | `initial=dead minted=yes reask=299/162` | `dead-pr.json` |
| no token file at all | `initial=absent minted=yes reask=299/162` | `never-written-pr.json` |
| creds that no workspace matches | `initial=absent minted=no(rc=1) … why=mint refused (rc=1, tail: workspace id not found)` | unchanged |
| origin with nothing listening | `minted=no(rc=1) … why=mint refused … Connection refused` | unchanged |

Two distinct answers between the reuse and re-mint branches is the point: one expected value could not satisfy both.
Note the port token is NOT minted by `mint-reference-token.py` - that tool speaks the reference's sign-in shape; the
port's own is `mint-port-token.py`, which resolves the workspace id from the parity database.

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

## What the repair prints - measured on the merged tip

`pr88-live-merged.log` (lane port 3114 against `nudge_ui_parity`, run after the window cleared, `--check --live`):

```
PR_LIVE origin=http://127.0.0.1:3114 answered=yes mutation_fields=299 query_fields=162 reason=ok
PR_RLS legs=5 live=1/3 marked=2/2 denied=403(PERMISSION_DENIED) control=0 narrow=2/3 restore=1/1
       rule_sql=1 pred_sql=1 perm_write=http=200 rows=1 rule_write=http=200 rules=1 setup_landed=True
       verdicts=deny:PASS control:PASS narrow:PASS restore:PASS swept_persons=0 swept_perm=0 swept_rules=0
PR_TALLY rows=120 CLOSED=112 OPEN=5 OPEN-PLANE=0 CEILING=2 leg_files=8 live=1
GRAMMAR_RC=0 … inside_rows=120 bad_state=0 bad_cells=0 dups=0[]
```

`rule_sql=1 pred_sql=1` and `perm_write=http=200 rows=1` are the difference from BM042: the writes landed, so the
control census measured a workspace that actually carries a rule. With that precondition met the no-match predicate
serves `control=0` rows out of a live table - PR-88, PR-87, PR-86, PR-90 and PR-122 all read CLOSED from this pass,
and the sweep left nothing behind. PR-86's earlier `denied=200` was the same setup gap, not a lost object-level door:
this pass reads `denied=403(PERMISSION_DENIED)`.

So the batch's `PR_REGRESSION PR-88: ledger CLOSED -> measured OPEN` was the instrument, and the fail-open the
coordinator read in the snapshot evaluator does not exist at its only caller. The product change this block needed was
zero lines of `rls.rs`; what landed is two pins (SQL path, snapshot path) and an emitter that can no longer mistake a
refused write, or a dead token, for a finding.
