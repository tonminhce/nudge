# Lane report — meta-converge, 2026-12-03

Lane: `feature/meta-converge-2`, worktree `.worktrees/meta-converge`, base main tip `1441a87b`.
Owned file set: `rust/crates/server/src/metadata/api/**` only.

## Headline the coordinator needs first

**This branch was already merged while I kept working on it.** Batch O took it as
`f6b70383 Merge batch O lane feature/meta-converge-2 (off 1441a87b)`, so
`git merge-base main HEAD` is now my own commit `2b0d5f47` and `main` = `f20855b1`. Verified rather than
assumed:

- `git merge-base --is-ancestor 9c58e48e refs/heads/main` → true (the union projection is in).
- main's `metadata/api/service.rs` contains `or_else(|| configuration_typename(base))` (1 hit), 6
  `"workspaceId"` emissions, and main's `selection.rs` contains the `isOverridden` rows (8) and
  `("aggregateOperation", "AggregateOperations")` (1) — so all four source edits landed.
- `git diff refs/heads/main HEAD -- rust/crates/server/src/metadata/api/service.rs` → **IDENTICAL**. My
  `cargo fmt --all` collapse (`a109abfc`) is the same edit main made independently in
  `4996db01 Collapse the reformatted viewFields assertion`, so there is no residual code delta to take.
- All four pins are on main, one per file as written:
  `project_skips_member_fragments_the_union_typename_does_not_match` and
  `the_view_and_view_field_nodes_answer_the_reference_workspace_keys` in `metadata/api/service.rs`,
  `the_view_field_keys_the_reference_answers_report_their_measured_types` in `metadata/api/selection.rs`,
  and `configuration_typename_names_the_member_without_touching_the_node` in
  `metadata/api/page_layout_position.rs:64` — that last one is easy to miss in a `service.rs` grep.
  So the flip evidence in this lane describes tests main already runs, and main's
  `4996db01` fmt fix proves it compiles the test target.

What is still **not** on main is the evidence: `git diff --stat refs/heads/main HEAD -- rust/parity/meta-converge`
= 11 files, +4,689/-16, plus this session's 9 untracked artefacts (below). Landing those is a docs-only
cherry-pick of `196f0573 ce76b892 db9dff41 a109abfc` plus the current commit; nothing in
`rust/crates/**` is involved.

`git diff --stat main...HEAD` for the whole tree is not a usable merge review here — my branch point is
behind main by every other batch-O lane, so it lists their files as deletions (`-868,006` lines across
487 files, `workflow/wake.rs`, `pending_wake_up.rs`, `app_billing/credits.rs`, `front-app/auth_pages*`
and so on). That is the three-dot diff reading my stale base, not a request to delete anything.

## Legs, with the numbers the instruments printed

| leg | command | result | log |
| --- | --- | --- | --- |
| fmt (first) | `cargo fmt --all --check` | `FMT_RC=1` — one collapse in my new db test | `measures-2026-12-03/mc-legs3.log` |
| fmt (after) | `cargo fmt --all` then `--check` | `FMT_WRITE_RC=0`, `FMT_RC=0`; diff touched only `service.rs`, 1 insertion / 3 deletions | `measures-2026-12-03/mc-fmt-leg.log` |
| clippy | `cargo clippy -j 2 -p nudge-server --all-targets -- -D warnings` | `CLIPPY_RC=0`, finished in 1m 39s | `mc-clippy.log` |
| build | `cargo build -j 2 --bin nudge-server` | `BUILD_RC=0`, 110,677,344-byte debug binary, 5m 28s | `mc-build-bin.log` |
| pins (green) | `cargo test -j 2 -p nudge-server --lib -- <7 filters>` | `TEST_RC=0`, `running 7 tests`, `7 passed; 0 failed; 0 ignored; 2363 filtered out; finished in 2.00s` | `mc-green-after-fmt.log` |
| non-vacuity | `bash rust/parity/meta-converge/flip-168-207.sh` | F1–F4 each `F*_APPLIED=1`, `EDIT_DIRTY=1`, `TEST_RC=101`; each `DIRTY_AFTER_RESTORE=0`; final leg `TEST_RC=0` | `mc-flip-168-207.log` |
| #160 GIN set | `bash probe-160-gin-indexes.sh` | `ref_count=10 port_count=10`, `STANDARD_GIN_SETS_IDENTICAL=1` | `mc-160-gin.txt` |
| #136 two-sided | `probe-typename-alongside-root.py` | 8/8 cases identical (5 both-key shapes, 2 identical validation errors, 1 identical core rejection) | `mc-136-twosided.log` |
| #168 two-sided | `probe-168-view-viewfield-keys.py` | `view-flat` 11/11 both sides; `viewfield-nested` 19/19 both sides; `view-port-only` 0/5 with the same 5 messages both sides; `delta ref-only=- port-only=-` ×3 | `mc-168-twosided.log` |
| REST plane | `capture-rest-metadata-port.py` + `diff-rest-metadata-captures.py` | `surfaces compared: 20, key-order deltas: 0`; `views` row keys identical at 58, `viewFields` identical at 25 with rows 60/60 | `rest-captures-2026-12-03/dto-diff-vs-batchN-reference.txt` |

No leg here is a canonical harness run — `test-workspace.sh` was never invoked from this worktree, per the
gate-contention rule. Targeted `--lib` filters with the `running N tests` line quoted are the ceiling of
what this lane claims.

## Open → closed, each with its artefact

- **#168-a / #168-b** → CLOSED. `reference-captures-2026-12-03/mc-168-keysets-two-sided.json` + writeup
  `view-viewfield-keys-168-2026-12-03.md`. The 2 View and 8 ViewField keys the branch adds are exactly the
  keys the reference answers, and it adds none the reference rejects.
- **#136** → CLOSED with no source change, now at the response level:
  `reference-captures-2026-12-03/mc-136-typename-two-sided.json` + `typename-beside-root-136-2026-12-03.md`.
- **#207 server half** → LANDED (in main) and pinned by
  `project_skips_member_fragments_the_union_typename_does_not_match` and
  `configuration_typename_names_the_member_without_touching_the_node`; F1/F2 name the assertions that go
  red without them (`service.rs:3827`).
- **#196** → CLOSED by measurement, not by an edit: 9 of the 10 implemented AI roots route to
  `crate::ai::dispatch` ahead of the stub catch-all; `answerToolCall` has no `/metadata` arm and the
  reference rejects it there too (`Cannot query field "answerToolCall" on type "Mutation".`).
  `AI-ROOTS-196.md` + `reference-captures-2026-12-03/mc-ref-signin-contract.json`.
- **#160** → residual 4 CLOSED as "no divergence" (`STANDARD_GIN_SETS_IDENTICAL=1`); residuals 1–3 stay
  OPEN with the landing spot named (`service.rs:2729` neighbour) in
  `search-vector-residuals-160-2026-12-03.md`.

## What stays open, and why I did not fake it

- **#154 name-keyed argument rules** for `findOneApplication` / `findClaimableApplicationRegistration`.
  Needs a payload carrying `data` **and** `errors`; `ResponsePayload::errors` forces `data: null`, so this
  is a type-shape change beyond the stub table. The scored comparison
  (`stub-roots-154-2026-12-03.md`, `measures-2026-12-03/mc-score.txt` → `roots classified: 70`) is the
  inventory: 25 byte-identical default texts, 24 `FORBIDDEN` on
  the reference fixture (not capturable read-only), 9 rejected, 6 resolver-internal failures, 4 real rows,
  2 argument rules the port lacks.
- **#160 residual 2** — the outbox publishes one event per action, but proving it against the reference
  needs a write. Under the read-only rule that leg is not capturable, so it is labelled as such rather
  than inferred.
- **#168 `workspaceId: null` on `Source::Metadata` entities** — lives in `rest_metadata/**`, outside my
  file set. The REST re-measure says the shape is clean today (0 key-order deltas) and does not address
  the null-vs-value question.
- **#168-d** — `View.overrides` and `View.applicationUniversalIdentifier` are port-only keys the reference
  rejects by name; unchanged on purpose, since removing them also changes the REST row shape.
- **#227** — `8618cab7` compiles (`CHECK_RC=0`) and is in main, but has no behavioural test and no
  two-sided capture. That is not evidence of anything; it stays OPEN.
- Two rows belong to other lanes and were only measured here: the unknown-root message omits the operation
  type (`on type "."` vs `on type "Mutation".`) → error-transport; and the reference `AuthTokenPair`
  shape (`refreshToken: AuthToken!`, no `accessToken`; `getLoginTokenFromCredentials` needs
  `email`/`password`/`origin`) → auth-transport.

## Out-of-set hunks

None are pending in the working tree — every edit this lane made is inside
`rust/crates/server/src/metadata/api/**` or `rust/parity/meta-converge/**`. Two earlier edits were
reverted for scope reasons and are recorded in `HANDOFF.md`: the `handlers.rs:5821-5822` literal I
touched to match my own code (`9c58e48e`), and the `page_layout_widget_dto` node tagging that turned
main's `configuration`-has-no-injected-`__typename` assertion red (`collections.rs:1167-1170`).

## Items for the coordinator to route elsewhere

- cmd-menu S2/S3/S5 (frontend shell) — untouched by this lane.
- md-error H2 — owner conflict with the parked `feature/md-error-envelope`; needs an owner decision.
- md-error H5 — adding `("PageLayoutWidget","position","PageLayoutWidgetPosition")` to
  `OBJECT_FIELD_TYPES` would reject bare-leaf documents that main currently selects through the
  validation-bypassing helper. Measured, not attempted.
- The differ reads **103 rows / 59 groups** on the current tip; `rust/UI_PARITY.md` still carries an older
  block. Ledger text for this lane is in `LEDGER-ROWS.md` for you to apply — I did not touch
  `UI_PARITY.md` / `FEATURE-PARITY.md`.

## Environment left behind

- The `:3051` capture server was started by `serve-port.sh` and **killed** (`/tmp/mc-port-server.pid`;
  `pgrep -f nudge-target-meta-converge/debug/nudge-server` → 0). `:3000` and the `:3040` harness mutex
  were never taken.
- Kept: `/tmp/nudge-target-meta-converge` (warm cache; disk was the binding constraint at 99%, so only
  this lane's own `debug/incremental` was ever removed, and only after `pgrep` showed no user).
- Kept: the lane test DB `nudge_mc_lane_test` on postgres `:5444`, and the 0600 token files
  `/tmp/mc-ref-token.json`, `/tmp/mc-port-token.json` (reference tokens expire in ~30 min; both are
  already past that). No token value is stored in any committed artefact —
  `grep` for the first 24 characters of each token over `rust/parity/meta-converge/` returns
  `PORT_LEAKS=0 REF_LEAKS=0`.

## Follow-up, 09:20Z — the coordinator's four corrections, measured

All four coordinator points were re-verified against the live tree before acting; the ones that were
stale are marked so, with the command that decided it.

**1. Commit state.** The coordinator read `feature/meta-converge-2` at `b4f8a23e` with no origin ref;
that was measured before the prior segment's push. At the start of this segment:
`git ls-remote --heads origin 'feature/meta-converge*'` showed `feature/meta-converge-2` at
`def539ff` (the #227 + command-menu source slice), and `git rev-parse HEAD` matched it. What WAS
uncommitted was this segment's work — the empty-`inviteHash` fix, the 34-case capture, the evidence
directories `auth-roots-227/` and `cmd-menu-233/`, and both flip scripts — committed as
`83f93e21 Join the empty invite-hash messages, land the #227 and cmd-menu evidence on disk`
(38 files, +8,425/−3) and pushed; `origin/feature/meta-converge-2` = `83f93e21`. The coordinator's
out-of-band copies (`/tmp/mc-227-backup.patch`, `/tmp/mc-227-evidence.tar`) are superseded by the
pushed commit and were never used.

**2. f1 disposition.** The `PATTERN_NOT_FOUND` reading is the stale first-run log. The current
`/tmp/mc-flip-227.log` (run completed 09:03:36Z) shows f1–f6 all `FLIP_RED_RC=101` / `FLIP_GREEN_RC=0`
with `RESTORED_DIFF_LINES=0` and `FINAL_GREEN_RC=0`; f1's red names `handlers.rs:6536`
(short-hash message) and the new f6 names `handlers.rs:6568` (joined-message literal). The ledger's
inviteHash row is `CLOSED, two-sided + flip-proven`, not weaker. The 34-case re-capture on the
rebuilt binary (`public-roots-postfix.json`, built 09:04Z) moved the probe score 17/32 → 21/34 and
the remaining 13 DIFF rows are exactly the resolver-logic groups in
`auth-roots-227/PUBLIC-ROOTS-VERDICT.md` ("Still open").

One flip DID fail honestly in the H2/H5 set and is being fixed, not excused: `f4-layout-message`'s
removal pattern broke the `format!` call (`argument never used`, compile error) so the red was a
compile failure, not a failing test. The pattern now replaces the whole `format!` expression with
`"Page layout not found".to_string()`, and the re-run (log `/tmp/mc-flip-h2.log`, done 09:14:23Z)
shows five red 101s / five green 0s with f4's red now naming the echoed-id assertion at
`page_layouts.rs:1487`; the other reds name `service.rs:5529`, `page_layouts.rs:1478`,
`page_layouts.rs:1477`, `selection.rs:15955`, and `git status` on `metadata/api/` is clean.

**3. Stale anchors, re-measured on main `9d3e430f` and on this branch.** `metadata/api.rs:308`
(validated-root gate) and `:681` (allowlist) hold on both; `selection.rs:12742/:12753` is the
`only_reference_exposed_roots_are_validated` pin ON MAIN (assert `!is_validated_root("commandMenuItems")`),
flipped to positive at `:12753/:12764` on this branch; the flat front-app document is
`front-app/src/records.rs:62-64` on main (not `:43`); `metadata/api/test_support.rs:160 run()`
still bypasses `selection::validate`; the `__typename` branch inside `introspection_errors`
(`selection.rs:12494`, Subscription-gated at `:12497`) is confirmed not the #136 mechanism.
`git merge-tree --write-tree main HEAD` → rc 0, clean. The batchP freeze is noted as lifted.

**4. #136 measured, not assumed.** Response level: 8/8 two-sided identical
(`typename-beside-root-136-2026-12-03.md`, capture `reference-captures-2026-12-03/mc-136-typename-two-sided.json`).
Validator level, on tree `83f93e21`: the front-app's exact document passes `selection::validate`
(`metadata/api/selection.rs:12768`), so the STOP condition was not reached and the leaf rule was not
loosened. Verdict recorded in the addendum of that doc and ledger row
"`__typename` beside a root field | CLOSED on this tree, both levels". #233 stays WITHDRAWN (upstream
has no core-plane `commandMenuItems`; the metadata-plane root is now validated on this branch with
flip-proven table entries, `cmd-menu-233/COMMAND-MENU-VALIDATION.md`).

**Environment now:** `:3051` is RUNNING (pid 40746, binary 09:04Z, health 200 — restarted this
segment for the postfix capture); both tokens re-minted 09:07Z; `LEAK_HITS=0` re-verified with the
full token values (the earlier 24-char-prefix scan was meaningless — every HS256 JWT shares its
header prefix); `git merge-base main HEAD` = `4d11cd2c` (the headline above said `2b0d5f47`; the
branch has moved since).

## Follow-up 2, 09:40Z — the clippy question: the exact command never ran

The coordinator asked whether `cargo clippy -j 2 --workspace --all-targets -- -D warnings` was ever
run on `b927f61e`. **No.** The answer comes from the logs, in three parts:

1. No lane log contains the `-D warnings` or `--workspace` strings (`grep -l -- "-D warnings"
   /tmp/mc-*.log` and the same for `--workspace` both return nothing). The leg table's
   `-D warnings` claim is not echoed into any capture — cargo logs start at the first `Checking`
   line — so it rests on the table alone.
2. The only clippy leg the table reports with `-D warnings` (`/tmp/mc-clippy.log`, `CLIPPY_RC=0`,
   1m 39s, mtime 06:59:34Z) ran **50 minutes before** `bff1124b` (07:49:04Z) landed
   `sub_code_for_rest_only` — on the 120-byte `GraphQlError`, where `result_large_err` cannot fire.
   That rc 0 is real but describes a tree that no longer exists. The flag-bearing tree was never
   clippy'd with `-D warnings` on this branch, and `b927f61e` (docs-only) was never HEAD for any
   clippy run at all.
3. The clippy legs that DID run on the flag-bearing tree — `/tmp/mc-227-leg-c.log` (08:20Z),
   `/tmp/mc-227-leg-e.log` (08:31Z), `/tmp/mc-233-leg-a.log` (08:34Z), the CHECK_RC legs for the
   salvaged slice, #227 and the cmd-menu validation — were bare clippy/check runs without
   `-D warnings`, and each log carries **597** `result_large_err` mentions at warn level
   (rc 0 anyway). That is the same defect the coordinator measured as 586 on merged main
   (different trees, different call-site counts), so the branch carried it end-to-end and none of
   the green clippy lines had the power to see it.

`LEDGER-ROWS.md` row 192 is annotated accordingly: its `cargo clippy -p nudge-server --all-targets
rc 0` is warn-level evidence only, superseded on main by the `extensions: Box<Value>` repair
(`89d0dd71`). Nothing else in the lane's evidence chain cites clippy as its basis. Per the
coordinator's no-push rule for this batch, this section is committed locally and lands with the
post-stamp rebase.
