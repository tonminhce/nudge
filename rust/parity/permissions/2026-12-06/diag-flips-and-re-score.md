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

No merge was needed - the tip is already on main's history (`BEHIND_MAIN=0`).
`git merge-tree --write-tree origin/main HEAD` rc 0 with 0 CONFLICT lines, and
`git diff --stat origin/main..HEAD -- rust/crates/server/src/metadata/api/selection.rs` reads
`1 file changed, 5 insertions(+), 5 deletions(-)` - only the
`RowLevelPermissionPredicate.operand` leaf move. Both sides survived without a union: main carries the
meta-converge reorder and `c93bb917`'s +26 diagnostic lines
(`git show origin/main:rust/crates/server/src/metadata/api/selection.rs | grep -c unknown_type_error_on` = 2).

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
`REF_MINT_RC=0`, `REF mut= 299 qry= 162`, all 12 sampled root names served, none absent). The port half is
not yet asked - nothing was listening on 3114 at 15:17Z. The armed waiter
(`dt-pr88-live-when-clear.sh`, pid 15730, heartbeat `15:20:00 HEARTBEAT polls=12 marker=present gate=2
harness=2`) boots the lane port and runs the live pass against the lane ledger via the wiring added in
`fdf8ed26`, and that pass is what converts these 28 lost readings into a fresh verdict.
