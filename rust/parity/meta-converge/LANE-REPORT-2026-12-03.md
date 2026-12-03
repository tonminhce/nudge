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
