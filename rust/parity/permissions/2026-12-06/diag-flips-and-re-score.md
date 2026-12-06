# 2026-12-06 late - the validation-diagnostic pins, the merge check, the family re-score

All legs on this lane's tip `fdf8ed26`, which already contains `origin/main 541979b8`
(`git merge-base --is-ancestor origin/main HEAD` rc 0). Environment probed before every cargo call:
`DOCKER_INFO_RC=0`, 5432/6379/3001 listening. A canonical gate was live the whole time
(`/tmp/nudge-harness-live` present, `pgrep -f 'gate-batc[h].sh'`=2, `pgrep -f 'test-workspac[e].sh'`=2),
so NO db_test of `nudge-server` was run: each leg below is non-db,
`env -u NUDGE_TEST_DATABASE_URL -u NUDGE_REQUIRE_REDIS_TESTS`, `-j 1`,
`CARGO_TARGET_DIR=/tmp/nudge-target-permissions-parity`, executed from `rust/`.

## (4) the pins that cover the variable-validation diagnostic

| leg | command shape | result |
| --- | --- | --- |
| base | `cargo test -j 1 -p nudge-server --lib -- unknown_type variable_type type_universe` | `running 11 tests`, `11 passed; 0 failed`, `BASE_RC=0` - diag-pins-base.log |
| flip A | `known_type` body -> `let _ = name; true` (the type check goes blind) | `10 passed; 1 failed`, `FLIP_RC=101` - diag-pins-flip.log |
| flip B | `unknown_type_error` -> `unknown_type_error_on(name, position, &[])` (suggestions dropped) | `11 passed; 4 failed`, `FLIP2B_RC=101` - diag-pins-flip2b.log |
| restored | file reverted, `git checkout --`, `WORKTREE_DIRTY=0` | `15 passed; 0 failed`, `RESTORED_RC=0`, `FMT_RC=0` - diag-pins-restored.log |

Flip A's single red leg is
`metadata::api::graphql::tests::an_undeclared_variable_type_is_named_before_the_unused_variable`,
panicking at `crates/server/src/metadata/api/graphql.rs:2354` with
`left: ["Variable \"$x\" is never used in operation \"Q\"."]` vs
`right: ["Unknown type \"DefinitelyNotAType123\".", "Variable \"$x\" is never used ..."]` -
the port emits one diagnostic where the reference emits two. That is the defect `c93bb917` fixes, and
this pin is its witness.

Flip B's first attempt read `FLIP2_RC=0` because my filter list did not include the pins that assert the
suggestion text. Mapping the failing assertion lines (18996/19035/19156/19755) to their enclosing fns and
re-running over 15 tests produced exactly four red legs:
`a_union_member_fragment_is_validated_against_that_member`,
`configuration_requires_a_member_selection`,
`command_menu_item_payload_selections_are_validated_against_the_union_members`,
`every_reference_located_metadata_error_reports_the_same_line_and_column`.

The core-plane pins stay green under flip A on purpose: they resolve variables against
`CORE_VARIABLE_TYPE_NAMES` (`query/entry/graphql.rs:510`), a separate universe from the metadata tree, so
a metadata-plane blindness cannot show up there.

## (3) merge outcome in `metadata/api/selection.rs`

Measured twice, because `origin/main` moved while this was being written.

- At the time the coordinator ruled, the lane tip `fdf8ed26` already contained `origin/main 541979b8`
  (`BEHIND_MAIN=0`, `git merge-tree --write-tree origin/main HEAD` rc 0, 0 CONFLICT), and
  `git diff --stat origin/main..HEAD -- rust/crates/server/src/metadata/api/selection.rs` read
  `1 file changed, 5 insertions(+), 5 deletions(-)` - only the `RowLevelPermissionPredicate.operand` leaf
  move. No merge was needed and no union was taken.
- Re-measured at 15:24Z: `origin/main` had advanced to `1b15cb12` and had already folded this lane
  (`git merge-base --is-ancestor HEAD origin/main` rc 0, `origin/main...HEAD` = 11/0), so the file is now
  byte-identical on both sides - `git diff --stat origin/main..HEAD -- .../selection.rs` prints NOTHING and
  `git diff --stat fdf8ed26..origin/main -- .../selection.rs` prints NOTHING, i.e. main took no competing
  hunk in that file. `unknown_type_error_on` reads 2 in main and 2 in HEAD; the operand leaf string reads 2.
- The lane then merged `origin/main` (`git merge origin/main`, explicit ref): `MERGE_RC=0`, tip `d64cd4db`,
  `origin/main...HEAD` = 0/2, and the lane's own work survived - `PR_PRECONDITION` 2 hits in
  `emit-permission-rows.py`, `PR_LEG` 9 hits in `measure-batch-ledger.sh`.
- Pins re-run on the merged tip, non-db (`-u NUDGE_TEST_DATABASE_URL -u NUDGE_REQUIRE_REDIS_TESTS`, `-j 1`,
  lane target dir): `11 passed; 0 failed` (`LEG_A_RC=0`, dt-merged-pins-a.log) and the four
  diagnostic/suggestion legs `4 passed; 0 failed` (`LEG_B_RC=0`, dt-merged-pins-b.log), `FMT_RC=0`.

Both sides' changes are present; nothing was dropped and no union edit was required.


## (5) re-score of the `PR-*` family

Published-region reading of this tip (offline pass, `live=0`):
`PR_TALLY rows=119 CLOSED=79 OPEN=5 OPEN-PLANE=0 CEILING=34 leg_files=8 live=0` - rows-offline-pass.md.

Correction to a number I relayed earlier: `rust/tools/objective-audit.py` prints the LOST READINGS ids
with a hard display cap (`lost[:12]` at :172, then "... and N more" at :176). Reading the listing gave 12;
the family's real count is **28**, all `PR`: `PR-63`..`PR-84`, `PR-89`, `PR-91`..`PR-95`.
`dt-lost-readings-full.py` reproduces the audit's predicate (newest `batch-*` measure log by `batch_key`,
`^<FAM>_CEILINGED <id>:`) without the cap and gives 28 identically for `HEAD` and `origin/main`; the source
log is `rust/parity/batch-bm063/measure-ledger-bm063.log` (mtime 2026-12-06T19:07:21Z local).

Which precondition failed, per row, is now printed by this leg (precondition-stamps-offline.txt):

- 22 rows - `reference declares mutation/query X; the port's answer is unasserted this run (--live was not
  passed, so the root surface was not queried)`;
- 5 rows (`PR-91`..`PR-95`) - `the field-level permission leg did not answer this batch: --live was not
  passed, so no port was asked`;
- 1 row (`PR-89`) - `the row-level-permission behaviour leg did not answer this batch`.

The generic `<PREFIX>_CEILINGED` line comes from the census lane's shared
`rust/parity/coverage-census-2026-12-05/parity_row_contract.py:76-78`, which prints one fixed reason for
every row and cannot name the precondition without an edit to a file this lane does not own. Rather than
reach into it, `emit-permission-rows.py` now prints `PR_PRECONDITION <id> reason=<that row's own note>` and
`PR_PRECONDITION_ROWS=<n>` to the leg's stderr, i.e. into the same log the audit reads. Measured on the
offline pass: 34 ceiling rows, 26 distinct reasons - the line is per-row, not a constant.

Directions for the 28: the reference half is measured fresh today (`re-score-ref-side.txt`:
`REF_MINT_RC=0`, `REF mut= 299 qry= 162`, all 12 sampled root names served, none absent). The port half
landed four minutes later, off the merged build.

## (5b) the live pass - the 28 lost readings resolved

The armed waiter printed `15:23:01 CLEAR polls=17 - running the merged-build live pass` and the pass
artifacts completed at 15:23:05 (live-pass-rows.md, live-pass-stderr.txt):

```
PR_TALLY rows=120 CLOSED=112 OPEN=5 OPEN-PLANE=0 CEILING=2 leg_files=8 live=1
PR_MOVEMENT closed_to_open=0 open_to_closed=0 untracked_new=0 tracked_absent=0 closed_to_ceiling=0
            tracked_rows=120 measured_rows=120
PR_LIVE origin=http://127.0.0.1:3114 / PR_LIVE_TOKEN initial=alive
PR_FIELD legs=5 base=1/1 mask=2/0 ask=400('fields' parameter invalid. Unknown or unreada) clean=200
         write=403(PERMISSION_DENIED) sibling=200 read_on=2/2 write_after_read_on=403 label=2/2
         label_ask=200 label_write=403 restore=1/1 left_perm=0 swept_perms=0 swept_persons=0
         target=1->1 verdicts=mask:PASS reject:PASS write:PASS label:PASS restore:PASS
PR_RLS legs=5 live=1/3
```

So the family's live reading is **112 CLOSED / 5 OPEN / 2 CEILING over 120 rows with `closed_to_open=0`**,
and the only rows still unable to answer are the two the ledger already names with their reason:

- `PR-99` - the reference refuses the list it declares (`Row level permission predicate feature is
  disabled`) where the port answers `Role not found`, so the gates differ but this pair cannot score it as a
  parity divergence;
- `PR-115` - `WorkflowStepStatus` answers `__type: null` with no errors on all four sides, so the label set
  is not public on either plane.

The five field-level rows (`PR-91`..`PR-95`) and the row-level behaviour row (`PR-89`) answered with verdicts
instead of lost readings - that was the missing precondition. `ledger-rows.md` carries exactly this reading
(112 CLOSED / 5 OPEN / 2 CEILING / 1 OPEN-WORDING = 120 rows) and the grammar instrument reports it clean:
`bad_state=0 bad_cells=0 dups=0[] violations=0`, with the published file at `inside_rows=415 bad_state=0
dups=0[]` (ledger-grammar.txt).

Two caveats about this pass, recorded because they change what it proves:

1. It ran at 15:23:05Z, i.e. **before** `PR_PRECONDITION` was committed (`07e799f0`, 15:24Z), so its own
   stderr has no per-row precondition stamps - the generic `PR_CEILINGED` line was all it had. The stamp was
   proved afterwards on an offline pass against this live ledger: `PR_PRECONDITION_ROWS=34`, 26 distinct
   reasons (precondition-stamps-offline.txt). `--check` deliberately skips the contract decision, so that leg
   prints no `PR_MOVEMENT` line.
2. The driver logged `CLEAR` and then nothing - no `GRAMMAR_RC`, `PORT_STOPPED` or `LIVE_DONE`, and its
   process was gone by 15:28Z, while the emitter's artifacts completed normally four seconds after the
   launch. The measurement is the child's and is intact; the wrapper was killed mid-run. Nothing of mine is
   left listening on 3114 (`lsof -nP -iTCP:3114 -sTCP:LISTEN -t` empty at 15:28Z).
