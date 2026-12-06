# 2026-12-06 late - why PR-86/87/88 read OPEN, and what the leg now stamps

## The cause was neither of the two shapes: my own document asked for a field neither plane has

Two live passes of the enforcement leg, twelve minutes apart, same workspace, same fixture:

| pass | binary | PR_RLS tail | verdicts |
| --- | --- | --- | --- |
| 15:23Z (`live-pass-stderr.txt`) | lane tip before the merge | `denied=403(PERMISSION_DENIED) control=0 narrow=2/3 perm_write=http=200 rows=1 err=-` | deny:PASS control:PASS narrow:PASS restore:PASS |
| 15:42Z (`/tmp/dt-rr-rows-err.txt`) | merged build, booted at 15:42 | `denied=200(-) control=3 narrow=3/3 perm_write=http=200 rows=0 err=Cannot query field "id" on type "ObjectPermission"./GRAPHQL_VALIDATION_FAILED` | deny:FAIL control:FAIL narrow:FAIL restore:PASS |

`upsertObjectPermissions` was refused as a *document*, not as a permission: the mutation still selected `id`
(`emit-permission-rows.py:1839`), and the reference's `ObjectPermission` has nine fields, none of them `id`
(`ref-object-permission-type.txt`, live introspection at 16:06Z: objectMetadataId, canRead/Update/SoftDelete/
DestroyObjectRecords, unreadableFields, uneditableFields, rowLevelPermissionPredicates,
rowLevelPermissionPredicateGroups). `FieldPermission` DOES have `id`, which is why the field leg kept passing
while the RLS leg died. The port declares the same nine (`selection.rs:3778-3784` + `:3177-3186`), so the
refusal is parity-correct and there is no divergence to file here - the instrument was wrong.

Consequence: with the read-off never landing, `canReadObjectRecords` stays true, so the engine returns NO
filter at all (`rls.rs:368`, `object.operation_allowed(operation) => Ok(None)`) and all three record censuses
described an unrestricted workspace. `setup_landed` did not notice because it only counted the RULE rows
(`rule_sql=1 pred_sql=1`), which the separate `upsertRowLevelPermissionRules` mutation had genuinely written.
So PR-86/87/88 published a product-looking OPEN that was a setup failure - shape (2), but on the object
permission write, not the rule write.

## What the leg stamps now (ask 1)

The document lost `id`; persistence is proven from SQL for every write, at the moment each census runs (each
`add_rule` upsert REPLACES the role+object rule set, so a single tail count left the control census unproven):

```
PR_RLS_PERSISTED obj_perm_read_off=<n> ctrl_rules=<n> ctrl_preds=<n> allow_rules=<n> allow_preds=<n> sql_err=<...>
PR_RLS_EXCLUDED control=<live-served> narrow=<live-served> served=<ctrl>/<narrow> live=<n>
PR_RLS_CAUSE=setup_write_did_not_persist:<which row> | runtime_admits_what_the_rule_excludes | enforcement_answers
```

`setup_landed` is now the AND of all five counts, so a leg that cannot ask emits CEILING instead of OPEN.

Proven without a port by driving `_rls_run` through a deterministic fake of the SQL/HTTP surface
(`dt-rls-stamp-test.py`, output `rls-stamp-test-out.txt`; the module ends in a bare `sys.exit(main())` so the
body is exec'd with that line stripped). Three scenarios, three different causes - the stamp is not a
constant:

| scenario | PR_RLS_CAUSE | rows |
| --- | --- | --- |
| read-off refused | `setup_write_did_not_persist:object read-off row`, `obj_perm_read_off=0` | deny/control/narrow/restore all CEILING |
| everything persists, engine serves all | `runtime_admits_what_the_rule_excludes`, `EXCLUDED control=0 narrow=0` | control/narrow OPEN |
| engine narrows correctly | `enforcement_answers`, `EXCLUDED control=3 narrow=1` | all CLOSED |

## The marker pair (ask 2)

`rust/parity/permissions/ledger-rows.md` now wraps its 120 rows in BOTH pairs: `GENERATED permissions-rows`
(BEGIN :31 / END :154, the name `supervisor-v11.sh:37` maps to this file) inside `census-pr-rows`
(BEGIN :32 / END :153, the name `measure-batch-ledger.sh:131-132` builds for the family). The table header and
separator moved outside, because `write_region` replaces the region with exactly the `^| PR-` lines it is
handed - with the header inside, the first batch write erased it (`rows_before=122 rows_now=120`).

The `PR_BLOCK_UNMARKED=1 pairs=0/0 rows_not_written=114` the fleet kept seeing (batch-bm120 log) was not a
missing pair: `write_region` was called with `$ROW_LEDGER_PATH`, the CENSUS ledger, which has no `census-pr-rows`
pair at all. The function takes the ledger as a fourth argument now and the PR call site passes
`$PR_LEG_LEDGER_PATH`, stamping `PR_REGION_TARGET=`. Exercised by loading the real function into a test shell
(`/tmp/dt-wr-test.sh`): census ledger -> `PR_BLOCK_UNMARKED=1 pairs=0/0 rows_not_written=120`; my file ->
`PR_BLOCK_UNCHANGED=1 rows=120`; a copy with one row deleted -> `PR_BLOCK_WRITTEN=1 rows_before=119
rows_now=120`. Grammar on the two-pair file: `regions=2|nested=1|inside_rows=120|bad_state=0|violations=0`
(a nested pair is legal input, `check-ledger-grammar.py:65`).

## Pre-registered next step, only if the live pass says so

If the re-measure comes back `PR_RLS_CAUSE=runtime_admits_what_the_rule_excludes`, the fail-closed change is
in the enforcement caller and the two candidate sites are already located: `compile_access` returns "no filter"
for an object with no permission row when `deny_missing` is false (`rls.rs:364-365`, and the record path calls
it with `false` at `rls.rs:164`), and `compile_predicate` (`rls.rs:545+`) never consults `operand_supported`,
unlike `row_level_predicate_filter` (`rls.rs:1028-1030`) and `row_level_rule_supported` (`rls.rs:896-899`) - so
a (field type, operand) pair the port cannot express reaches `operand_filter` instead of short-circuiting to
`unsatisfiable_filter()`. No product edit is in this commit: the enforcement path was never exercised, so
changing it now would be unmeasured. The read-only reference cannot be asked what it does with an absent
permission row (a write would be needed), which is why this is settled port-side against the pin rather than
claimed as parity.

## Two corrections found while reading the enforcement path (2026-12-06, 16:1xZ)

1. An unsupported operand does NOT silently admit rows. `compile_predicate` reaches `operand_filter`, and that
   function rejects the pair with `Err` naming the operand (`rls.rs:1381-1386`), which propagates out through
   `compile_rules` and `compile_access` to the request. So the third shape - neither "admits" nor "excludes" but
   "fails the whole read" - is what a bad (field type, operand) combination produces today. Any change there is a
   behaviour change from error-with-a-message to silent exclusion, and the reference cannot be asked which it
   does without writing a predicate to it. That belongs in a CEILING with the reason, not a product edit.
2. The one genuine silent-admit path is the absent permission row: `deny_missing` is false at `rls.rs:164`, and
   `compile_access` turns a missing `permissions.object(id)` into `Ok(None)` = no filter = every row readable
   (`rls.rs:364-365`). Flipping it to `true` is not small - every read in the crate shares that call site, so it
   has to be measured against a harness run, not asserted from the lane.

The field-list premise behind the refused flip document is now two-sided rather than one grep: the reference
declares nine `ObjectPermission` fields and no `id` (`ref-object-permission-type.txt`, live introspection at
16:06Z), and the port's registries carry the same nine - seven scalars (`selection.rs:3778-3784`) plus the two
predicate relations (`selection.rs:3177-3186`). The port's refusal of `id` is therefore parity, not divergence.

## RR2 live reading, `dt-pr-rr2.sh` on `c06cd24f` (16:17:19Z, port 3114, `nudge_ui_parity`)

The window cleared after 9 polls (`CLEAR polls=9`), the lane port answered, and the stamps separated the causes
exactly as designed:

```
PR_RLS_PERSISTED obj_perm_read_off=1 ctrl_rules=1 ctrl_preds=1 allow_rules=1 allow_preds=1 sql_err=-
PR_RLS_EXCLUDED control=3 narrow=1 served=0/2 live=3
PR_RLS_CAUSE=enforcement_answers
PR_TALLY rows=120 CLOSED=112 OPEN=5 OPEN-PLANE=0 CEILING=2 leg_files=8 live=1
```

So the setup persisted every row it wrote (the read-off row plus both rule/predicate pairs) and the engine then
excluded: the control rule excluded all three live person rows (`served=0 of live=3`), the narrow rule excluded
one (`served=2 of live=3`, marked=2). Neither of the coordinator's two named shapes was live on this tip -
`runtime_admits_what_the_rule_excludes` never printed, so no product edit went in, and the earlier refusal was
the flip document asking for `id`.

Row-level check, keyed by id rather than by line position (position compares the wrong pairs):
`STATE_DIFFS=0` across all 120 ids between this live reading and the published `ledger-rows.md` region, which is
what the refused publishes needed. Two cosmetic drifts explain why the region still reads as the old emission:
the renderer labels its two-sided cells since `65f82177` (`emit-permission-rows.py:545-546` prints
`reference <cell>` / `port <cell>`, present in 120/120 new rows and 0/120 file rows), and the emitter's row order
puts `PR-38` before `PR-37` and `PR-96` after them. A simulated write of the new rows keeps the region legal:
`regions=2|nested=1|inside_rows=120|bad_state=0|bad_cells=0|dups=0[]`, ids unique over `PR-2..PR-122`.

## BM126's refusal was a timing artifact, and the leg now self-answers the three objections

BM126's measure ran `16:16:46Z-16:17:12Z` against `TIP=9eabae2e` and printed
`perm_write=http=200 rows=0 err=Cannot query field "id" on type "ObjectPermission".` - the pre-fix flip document.
`fe19bc61` reached main in `90ee7b13` at 23:17:34 local (16:17:34Z), twenty-two seconds after that leg finished.
The same minute, RR2 measured the fixed emitter and read `perm_write rows=1 err=-`, `denied=403(PERMISSION_DENIED)`,
`control=0 narrow=2/3` - so the refusal could not have seen the fix, and no `PR_RLS_PERSISTED` line exists in
BM126's log at all (`grep -c` on the file: 0).

The three objections are still answered in code, because each one was a reasonable thing to ask a stamp to prove:

1. The enforcement legs now mint their own token instead of trusting the handed file (`emit-permission-rows.py`,
   `_ensure_live_token` called from `rls_legs`), and the stamp names what it used:
   `PR_LIVE_TOKEN initial=alive minted=yes used=minted verdict=minted_countable reask=299/162 token_file=… token_fp=<sha256/10>`.
   `token_fp` is a digest, never the secret. Reuse survives only as a labelled fallback when the mint fails
   (`used=handed verdict=minted_refused_fallback_handed_alive`).
2. `swept_*` is now printed as `preflight_swept_*`, because it is the residue sweep taken BEFORE the fixture is
   written (`:1793-1817`), so 0 is the clean-start reading; the material that makes a verdict possible is on its
   own line: `PR_RLS_MATERIAL live_rows=3 marked_rows=2 rule_rows=2 pred_rows=2 perm_rows=1 has_material=yes`.
   When it is absent the legs become CEILING, never OPEN, so the publish's CLOSED->OPEN regression cannot fire on
   an empty fixture: `PR_RLS_LEGS planned=5 judged=0 unjudged=deny/control/narrow/restore reason=no_material` and
   `PR_RLS_CAUSE=nothing_to_measure`.
3. The ambiguous `live=1/3` (which reads like a leg count but is the person census before/after seeding) is now
   `census_base/seeded=1/3`, and `PR_RLS_LEGS planned=5 judged=4 unjudged=none reason=ok` states which legs ran.

Proof without a port: `dt-rls-stamp-test.py` drives four synthetic shapes - refused write, sterile seed, admitting
engine, answering engine - and asserts each produces its own cause plus the right row states:
`DISTINCT_CAUSES=4`, `WANT=… -> OK` x4, `TOKEN_LINES=4 MINTED_YES=4 USED_MINTED=4 DISTINCT_FP=4`, and for the
sterile case every enforcement row is CEILING with no OPEN. Two facts that test had to learn the hard way: the
stub may only intercept `mint-port-token.py` (swallowing the module's own `pgrep` guard and `nudge_psql` makes the
leg look aborted and prints nothing), and the fake mint token must be a decodable JWT because `_rls_run` reads the
payload to find the acting role.

## rr4 - the first live pass on a tip that carries all three fixes (16:35:40Z, `f3882843`)

`CLEAR polls=18`, port 3114, `EMIT_RC=0`, and the run reproduced RR2's direction on a fixture of a different size:

    PR_LIVE_TOKEN initial=alive minted=yes used=minted verdict=minted_countable reask=299/162 token_fp=6b6e086e58
    PR_RLS legs_planned=5 census_base/seeded=2/4 marked=2/2 denied=403(PERMISSION_DENIED) control=0 narrow=2/4
           restore=2/2 preflight_swept_persons=0 preflight_swept_perm=0 preflight_swept_rules=0 perm_write=http=200 rows=1 err=-
    PR_RLS_MATERIAL live_rows=4 marked_rows=2 rule_rows=2 pred_rows=2 perm_rows=1 has_material=yes
    PR_RLS_LEGS planned=5 judged=4 unjudged=none reason=ok
    PR_RLS_PERSISTED obj_perm_read_off=1 ctrl_rules=1 ctrl_preds=1 allow_rules=1 allow_preds=1 sql_err=-
    PR_RLS_EXCLUDED control=4 narrow=2 served=0/2 live=4
    PR_RLS_CAUSE=enforcement_answers
    PR_TALLY rows=120 CLOSED=112 OPEN=5 OPEN-PLANE=0 CEILING=2

Two passes, same verdict: RR2 seeded 1->3 persons, rr4 seeded 2->4, and each excluded everything the control rule
should (0 of live) and exactly the marked rows for the narrow rule (2 served). `GRAMMAR_RC=0` on the same run.

The live stamp also exposed one wart in fix 1 that the offline test could not: `live_legs` and `rls_legs` each
called `_ensure_live_token`, and because the second call was handed the FIRST mint's path, its sibling name chained
(`port-token-pr-pr.json`) and a second sign-in ran. Minting is now memoized per origin for the process, the sibling
stem is stripped before re-deriving, and `dt-rls-stamp-test.py` proves both halves - `MEMO probes=2 mints=1
paths=['dt-rls-fake-token-probe-pr.json', ...]` alongside `DISTINCT_FP=4` (which needed the fake mint's payload to
vary per scenario, not on a counter the scenarios reset).
